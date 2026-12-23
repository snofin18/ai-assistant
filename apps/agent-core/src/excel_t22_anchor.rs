//! Bounded Runtime L1 anchor binding for Excel T2.2 scalar-save handlers.
//!
//! Responsibilities:
//! - retain existing `assistant_undo::Anchor` metadata with task/ToolBus/workbook binding;
//! - enforce exactly one unconsumed anchor with matching pre-file digest before helper IPC;
//! - record the post file digest and retain anchors until clean task-end recovery releases them.
//!
//! Boundaries:
//! - no physical shadow creation/restore, filesystem mutation, COM, or model-visible Tool.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use assistant_platform_api::Fingerprint;
use assistant_undo::{Anchor, ContentDigest};

use super::model::{ExcelT22CallContext, ExcelT22Error, fatal, verify_failed};

const MAX_EXCEL_T22_ANCHORS: usize = 64;

/// Opaque handle for one active Runtime L1 anchor binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExcelT22AnchorHandle(u64);

/// Explicit Runtime L1 metadata captured before one `write_and_save` step.
#[derive(Debug)]
pub struct ExcelT22AnchorCapture {
    anchor: Anchor,
    tool_bus_session_id: String,
    task_id: String,
    workbook_path: PathBuf,
    pre_file_digest: ContentDigest,
}

impl ExcelT22AnchorCapture {
    /// Binds an existing `assistant_undo::Anchor` to one task/session/workbook and pre digest.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for invalid binding text, non-absolute or non-`.xlsx`
    /// workbook paths, or an anchor whose shadow-copy digest differs from the pre digest.
    pub fn new(
        anchor: Anchor,
        tool_bus_session_id: impl Into<String>,
        task_id: impl Into<String>,
        workbook_path: impl AsRef<Path>,
        pre_file_digest: ContentDigest,
    ) -> Result<Self, ExcelT22Error> {
        let tool_bus_session_id =
            validate_binding_text(tool_bus_session_id.into(), "tool_bus_session_id")?;
        let task_id = validate_binding_text(task_id.into(), "task_id")?;
        let workbook_path = workbook_path.as_ref().to_path_buf();
        if !workbook_path.is_absolute()
            || workbook_path
                .to_string_lossy()
                .chars()
                .any(char::is_control)
            || workbook_path.to_string_lossy().contains("://")
            || !workbook_path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx"))
        {
            return Err(super::model::invalid_arguments(
                "Excel L1 anchor workbook_path must be an absolute .xlsx path",
            ));
        }
        let shadow_copy = anchor
            .shadow_copy()
            .ok_or_else(|| verify_failed("Excel L1 anchor must contain a shadow-copy proof"))?;
        if anchor.post_fingerprint().is_some() {
            return Err(verify_failed(
                "Excel L1 anchor must be unconsumed and must not already contain a post fingerprint",
            ));
        }
        if shadow_copy.expected_digest != pre_file_digest {
            return Err(verify_failed(
                "Excel L1 anchor shadow digest differs from the captured pre-file digest",
            ));
        }
        Ok(Self {
            anchor,
            tool_bus_session_id,
            task_id,
            workbook_path,
            pre_file_digest,
        })
    }
}

fn validate_binding_text(value: String, field: &str) -> Result<String, ExcelT22Error> {
    if value.trim().is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
        return Err(super::model::invalid_arguments(format!(
            "Excel L1 anchor {field} must be bounded non-empty text"
        )));
    }
    Ok(value)
}

#[derive(Debug)]
struct AnchorRecord {
    anchor: Anchor,
    tool_bus_session_id: String,
    task_id: String,
    workbook_path: PathBuf,
    pre_file_digest: ContentDigest,
    post_file_digest: Option<ContentDigest>,
    prepared: bool,
}

pub struct AnchorPrecheck {
    pub handle: ExcelT22AnchorHandle,
    pub pre_file_digest: ContentDigest,
    pub pre_fingerprint: Fingerprint,
}

#[derive(Debug)]
pub struct AnchorStore {
    next_handle: u64,
    anchors: BTreeMap<u64, AnchorRecord>,
}

impl AnchorStore {
    pub const fn new() -> Self {
        Self {
            next_handle: 0,
            anchors: BTreeMap::new(),
        }
    }

    pub fn capture(
        &mut self,
        capture: ExcelT22AnchorCapture,
    ) -> Result<ExcelT22AnchorHandle, ExcelT22Error> {
        if self.anchors.len() >= MAX_EXCEL_T22_ANCHORS {
            return Err(ExcelT22Error::new(
                assistant_protocol::ErrorCode::UserInteraction,
                "Excel L1 anchor store is full",
            ));
        }
        let next_handle = self
            .next_handle
            .checked_add(1)
            .ok_or_else(|| fatal("Excel L1 anchor handle overflowed"))?;
        self.next_handle = next_handle;
        self.anchors.insert(
            next_handle,
            AnchorRecord {
                anchor: capture.anchor,
                tool_bus_session_id: capture.tool_bus_session_id,
                task_id: capture.task_id,
                workbook_path: capture.workbook_path,
                pre_file_digest: capture.pre_file_digest,
                post_file_digest: None,
                prepared: false,
            },
        );
        Ok(ExcelT22AnchorHandle(next_handle))
    }

    pub fn precheck_write(
        &self,
        call: &ExcelT22CallContext,
        workbook_path: &Path,
        current_file_digest: &ContentDigest,
    ) -> Result<AnchorPrecheck, ExcelT22Error> {
        let matching = self
            .anchors
            .iter()
            .filter(|(_, record)| {
                record.task_id == call.task_id()
                    && record.tool_bus_session_id == call.tool_bus_session_id()
                    && record.workbook_path == workbook_path
            })
            .collect::<Vec<_>>();
        if matching.len() != 1 {
            return Err(verify_failed(format!(
                "Excel range write_and_save requires exactly one matching L1 anchor, found {}",
                matching.len()
            )));
        }
        let (handle, record) = matching
            .first()
            .ok_or_else(|| verify_failed("Excel L1 anchor lookup disappeared"))?;
        if record.prepared
            || record.post_file_digest.is_some()
            || record.anchor.post_fingerprint().is_some()
        {
            return Err(verify_failed(
                "Excel L1 anchor was already consumed by an earlier write attempt",
            ));
        }
        if &record.pre_file_digest != current_file_digest {
            return Err(verify_failed(
                "Excel L1 anchor pre-file digest differs from the current workbook file",
            ));
        }
        Ok(AnchorPrecheck {
            handle: ExcelT22AnchorHandle(**handle),
            pre_file_digest: record.pre_file_digest.clone(),
            pre_fingerprint: record.anchor.pre_fingerprint().clone(),
        })
    }

    pub fn prepare_write(&mut self, handle: ExcelT22AnchorHandle) -> Result<(), ExcelT22Error> {
        let record = self
            .anchors
            .get_mut(&handle.0)
            .ok_or_else(|| verify_failed("Excel L1 anchor handle is unknown"))?;
        if record.prepared || record.post_file_digest.is_some() {
            return Err(verify_failed(
                "Excel L1 anchor was already consumed by a write attempt",
            ));
        }
        record.prepared = true;
        Ok(())
    }

    pub fn record_post(
        &mut self,
        handle: ExcelT22AnchorHandle,
        post_file_digest: ContentDigest,
        observed_post_fingerprint: Fingerprint,
    ) -> Result<(), ExcelT22Error> {
        let record = self
            .anchors
            .get_mut(&handle.0)
            .ok_or_else(|| verify_failed("Excel L1 anchor handle is unknown"))?;
        if !record.prepared {
            return Err(verify_failed(
                "Excel L1 anchor cannot record post digest before write preparation",
            ));
        }
        if record.post_file_digest.is_some() {
            return Err(verify_failed(
                "Excel L1 anchor already recorded a post-file digest",
            ));
        }
        record
            .anchor
            .record_post_fingerprint(observed_post_fingerprint)
            .map_err(|error| fatal(format!("Excel L1 anchor post fingerprint failed: {error}")))?;
        record.post_file_digest = Some(post_file_digest);
        Ok(())
    }

    pub fn release_for_task(&mut self, task_id: &str, tool_bus_session_id: &str) -> usize {
        let handles = self
            .anchors
            .iter()
            .filter(|(_, record)| {
                record.task_id == task_id && record.tool_bus_session_id == tool_bus_session_id
            })
            .map(|(handle, _)| *handle)
            .collect::<Vec<_>>();
        let released = handles.len();
        for handle in handles {
            self.anchors.remove(&handle);
        }
        released
    }

    #[cfg(test)]
    pub fn active_count(&self) -> usize {
        self.anchors.len()
    }
}
