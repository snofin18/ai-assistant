//! Private save-helper file shadow and stable file digest evidence.
//!
//! Responsibilities:
//! - capture a bounded pre-save shadow under a helper-explicit local root;
//! - compute file SHA-256 fingerprints from real workbook and shadow bytes;
//! - verify shadow readback equals the pre-save digest and expose path-free evidence;
//! - read a stable post-save workbook digest within a three-second window.
//!
//! Boundaries:
//! - no Excel/COM, scalar write, Calculate, Save, readback, receipt or journal;
//! - no Host-supplied shadow path and no model-visible Tool;
//! - no automatic `Drop` cleanup and no silent deletion of published shadows.
//!
//! Invariants:
//! 1. an existing shadow root must be empty; a missing root is created one level below
//!    an existing local parent;
//! 2. active shadow count and byte budget are enforced before publication;
//! 3. successful capture proves shadow bytes equal pre-save bytes;
//! 4. stable post-save digest requires two consecutive equal bounded reads in at most
//!    three seconds.
//!
//! Related: ADR-0120, `docs/spec/excel-t22-production-save-workflow.md`, TASK-457.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::digest::sha256_bytes_fingerprint;
use crate::excel_process::validate_workbook_path;

#[path = "excel_save_helper_shadow_digest.rs"]
mod digest;
#[path = "excel_save_helper_shadow_files.rs"]
mod files;
#[path = "excel_save_helper_shadow_rollback.rs"]
mod rollback;

pub use digest::read_stable_workbook_file_sha256;
use files::{
    derive_shadow_id, invalid_arguments, same_local_path, validate_request_id, validate_shadow_id,
};
pub(crate) use rollback::ExcelSaveHelperRollbackTarget;

/// Maximum size of one workbook or save-helper shadow file.
pub const MAX_SAVE_HELPER_SHADOW_BYTES: usize = 32 * 1024 * 1024;
/// Maximum number of simultaneously retained save-helper shadows.
pub const MAX_ACTIVE_SAVE_HELPER_SHADOWS: usize = 8;
/// Maximum stable post-save digest window allowed by ADR-0120.
pub const MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT: Duration = Duration::from_secs(3);

pub(crate) fn validate_save_helper_request_id(request_id: &str) -> PlatformResult<()> {
    files::validate_request_id(request_id)
}

pub(crate) fn validate_save_helper_shadow_id(shadow_id: &str) -> PlatformResult<()> {
    files::validate_shadow_id(shadow_id)
}

/// Path-free evidence for one verified pre-save shadow.
///
/// The physical shadow path remains private to the store. Callers may use
/// `shadow_id` for journal correlation and the two digests for receipt evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelSaveHelperShadowEvidence {
    shadow_id: String,
    pre_file_sha256: String,
    shadow_file_sha256: String,
    byte_count: usize,
}

impl ExcelSaveHelperShadowEvidence {
    /// Stable 64-character lowercase hex identifier derived from the capture inputs.
    #[must_use]
    pub fn shadow_id(&self) -> &str {
        &self.shadow_id
    }

    /// SHA-256 of the workbook bytes captured before the save operation.
    #[must_use]
    pub fn pre_file_sha256(&self) -> &str {
        &self.pre_file_sha256
    }

    /// SHA-256 read back from the published shadow file.
    #[must_use]
    pub fn shadow_file_sha256(&self) -> &str {
        &self.shadow_file_sha256
    }

    /// Exact number of bytes retained in the shadow file.
    #[must_use]
    pub const fn byte_count(&self) -> usize {
        self.byte_count
    }
}

#[derive(Debug)]
struct ShadowRecord {
    request_id: String,
    workbook_path: PathBuf,
    pre_file_sha256: String,
    shadow_file_sha256: Option<String>,
    byte_count: usize,
    publish_verified: bool,
}

#[derive(Clone, Copy)]
struct CaptureContext<'a> {
    request_id: &'a str,
    canonical_workbook: &'a Path,
    pre_file_sha256: &'a str,
    byte_count: usize,
}

struct CapturePlan {
    shadow_id: String,
    request_id: String,
    workbook_path: PathBuf,
    pre_file_sha256: String,
    byte_count: usize,
    next_total_bytes: usize,
}

impl CapturePlan {
    fn evidence(&self, shadow_file_sha256: String) -> ExcelSaveHelperShadowEvidence {
        ExcelSaveHelperShadowEvidence {
            shadow_id: self.shadow_id.clone(),
            pre_file_sha256: self.pre_file_sha256.clone(),
            shadow_file_sha256,
            byte_count: self.byte_count,
        }
    }
}

/// Bounded helper-owned store for verified pre-save workbook shadows.
///
/// The store never exposes physical paths and never deletes files on `Drop`.
/// Explicit cleanup is reserved for a later rollback path that has already
/// verified the target and post-save fingerprint.
#[derive(Debug)]
pub struct ExcelSaveHelperShadowStore {
    root: PathBuf,
    max_total_bytes: usize,
    active_bytes: usize,
    shadows: BTreeMap<String, ShadowRecord>,
    requests: BTreeMap<String, String>,
}

impl ExcelSaveHelperShadowStore {
    /// Opens one helper-owned local shadow root with a bounded total byte budget.
    ///
    /// A missing root is created one level below an existing local parent.
    /// An existing root must be an empty directory so every retained file is
    /// represented by this store's active count and byte budget.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for a non-local, relative, non-empty, or
    /// out-of-range root/budget; filesystem failures preserve their mapped
    /// local permission, missing-target, or fatal category.
    pub fn open(root: impl AsRef<Path>, max_total_bytes: usize) -> PlatformResult<Self> {
        if !(1..=MAX_SAVE_HELPER_SHADOW_BYTES).contains(&max_total_bytes) {
            return Err(invalid_arguments(
                "Excel save-helper shadow byte budget is outside the 32 MiB bound",
            ));
        }
        let root = files::prepare_shadow_root(root.as_ref())?;
        Ok(Self {
            root,
            max_total_bytes,
            active_bytes: 0,
            shadows: BTreeMap::new(),
            requests: BTreeMap::new(),
        })
    }

    /// Captures one exact pre-save shadow and verifies its readback digest.
    ///
    /// Repeating the same `request_id`, canonical workbook path, and bytes is
    /// idempotent only while the retained shadow still matches. Any conflicting
    /// metadata or shadow drift fails closed without deleting the existing file.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for invalid request ids, workbook paths, empty
    /// workbooks, or roots overlapping the workbook; `TargetNotFound` for an
    /// absent workbook; `UserInteraction` for active-count/byte-budget limits;
    /// `VerifyFailed` for duplicate/digest conflicts; and mapped I/O errors.
    pub fn capture(
        &mut self,
        request_id: &str,
        workbook_path: &Path,
    ) -> PlatformResult<ExcelSaveHelperShadowEvidence> {
        self.capture_with_publisher(request_id, workbook_path, files::publish_shadow_file)
    }

    fn capture_with_publisher<Publish>(
        &mut self,
        request_id: &str,
        workbook_path: &Path,
        publish: Publish,
    ) -> PlatformResult<ExcelSaveHelperShadowEvidence>
    where
        Publish: FnOnce(&Path, &[u8]) -> Result<(), files::ShadowPublishFailure>,
    {
        validate_request_id(request_id)?;
        let canonical_workbook = validate_workbook_path(workbook_path)?;
        if canonical_workbook.starts_with(&self.root) {
            return Err(invalid_arguments(
                "Excel save-helper workbook must be outside the shadow root",
            ));
        }
        let bytes = files::read_workbook_bytes(&canonical_workbook)?;
        let pre_file_sha256 = sha256_bytes_fingerprint(&bytes);
        let shadow_id = derive_shadow_id(request_id, &canonical_workbook, &pre_file_sha256)?;

        let context = CaptureContext {
            request_id,
            canonical_workbook: &canonical_workbook,
            pre_file_sha256: &pre_file_sha256,
            byte_count: bytes.len(),
        };
        if let Some(evidence) = self.existing_request_evidence(&shadow_id, context)? {
            return Ok(evidence);
        }
        let next_total = self.reserve_new_shadow(&shadow_id, bytes.len())?;

        let plan = CapturePlan {
            shadow_id,
            request_id: request_id.to_owned(),
            workbook_path: canonical_workbook,
            pre_file_sha256,
            byte_count: bytes.len(),
            next_total_bytes: next_total,
        };
        let shadow_path = self.shadow_path(&plan.shadow_id);
        match publish(&shadow_path, &bytes) {
            Ok(()) => self.finish_published_capture(&plan, &shadow_path),
            Err(failure) => Err(self.record_failed_publish(&plan, &shadow_path, failure)),
        }
    }

    fn existing_request_evidence(
        &self,
        shadow_id: &str,
        context: CaptureContext<'_>,
    ) -> PlatformResult<Option<ExcelSaveHelperShadowEvidence>> {
        let Some(mapped_shadow_id) = self.requests.get(context.request_id) else {
            return Ok(None);
        };
        if mapped_shadow_id != shadow_id {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper request id is already bound to different shadow evidence",
            ));
        }
        let existing = self.shadows.get(shadow_id).ok_or_else(|| {
            PlatformError::new(
                ErrorCode::Fatal,
                "Excel save-helper request binding has no shadow record",
            )
        })?;
        self.verify_existing_capture(shadow_id, existing, context)
            .map(Some)
    }

    fn reserve_new_shadow(&self, shadow_id: &str, byte_count: usize) -> PlatformResult<usize> {
        if self.shadows.contains_key(shadow_id) {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper derived shadow id conflicts with an active record",
            ));
        }
        if self.shadows.len() >= MAX_ACTIVE_SAVE_HELPER_SHADOWS {
            return Err(PlatformError::new(
                ErrorCode::UserInteraction,
                "Excel save-helper active shadow count exceeds the bound",
            ));
        }
        let next_total = self
            .active_bytes
            .checked_add(byte_count)
            .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "shadow byte total overflowed"))?;
        if next_total > self.max_total_bytes {
            return Err(PlatformError::new(
                ErrorCode::UserInteraction,
                "Excel save-helper active shadow bytes exceed the configured bound",
            ));
        }
        Ok(next_total)
    }

    fn finish_published_capture(
        &mut self,
        plan: &CapturePlan,
        shadow_path: &Path,
    ) -> PlatformResult<ExcelSaveHelperShadowEvidence> {
        let readback = files::read_shadow_digest(shadow_path);
        self.record_shadow(plan, true, readback.as_ref().ok().cloned())?;

        let shadow_file_sha256 = readback?;
        if shadow_file_sha256 != plan.pre_file_sha256 {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper shadow digest differs from the pre-save workbook",
            ));
        }
        Ok(plan.evidence(shadow_file_sha256))
    }

    fn record_failed_publish(
        &mut self,
        plan: &CapturePlan,
        shadow_path: &Path,
        failure: files::ShadowPublishFailure,
    ) -> PlatformError {
        if failure.file_created {
            // Keep the original publish failure; readback only enriches retained evidence.
            let shadow_digest = files::read_shadow_digest(shadow_path).ok();
            if let Err(accounting_error) = self.record_shadow(plan, false, shadow_digest) {
                return PlatformError::new(
                    ErrorCode::Fatal,
                    format!(
                        "{}; failed shadow accounting: {}",
                        failure.error.message(),
                        accounting_error.message()
                    ),
                );
            }
        }
        failure.error
    }

    fn record_shadow(
        &mut self,
        plan: &CapturePlan,
        publish_verified: bool,
        shadow_file_sha256: Option<String>,
    ) -> PlatformResult<()> {
        if self.shadows.contains_key(&plan.shadow_id)
            || self.requests.contains_key(&plan.request_id)
        {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "Excel save-helper shadow accounting found an existing binding",
            ));
        }
        self.active_bytes = plan.next_total_bytes;
        self.shadows.insert(
            plan.shadow_id.clone(),
            ShadowRecord {
                request_id: plan.request_id.clone(),
                workbook_path: plan.workbook_path.clone(),
                pre_file_sha256: plan.pre_file_sha256.clone(),
                shadow_file_sha256,
                byte_count: plan.byte_count,
                publish_verified,
            },
        );
        self.requests
            .insert(plan.request_id.clone(), plan.shadow_id.clone());
        Ok(())
    }

    /// Returns verified path-free evidence for one active shadow identifier.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for a malformed identifier, `TargetNotFound`
    /// for an unknown identifier, and `VerifyFailed` when the recorded shadow
    /// readback was not verified against the pre-save digest.
    pub fn evidence(&self, shadow_id: &str) -> PlatformResult<ExcelSaveHelperShadowEvidence> {
        validate_shadow_id(shadow_id)?;
        let record = self.shadows.get(shadow_id).ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save-helper shadow identifier is unknown",
            )
        })?;
        if !record.publish_verified {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper shadow publication was not verified",
            ));
        }
        let shadow_file_sha256 = record.shadow_file_sha256.as_ref().ok_or_else(|| {
            PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper shadow has no verified readback digest",
            )
        })?;
        if shadow_file_sha256 != &record.pre_file_sha256 {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper shadow digest does not match its pre-save digest",
            ));
        }
        Ok(ExcelSaveHelperShadowEvidence {
            shadow_id: shadow_id.to_owned(),
            pre_file_sha256: record.pre_file_sha256.clone(),
            shadow_file_sha256: shadow_file_sha256.clone(),
            byte_count: record.byte_count,
        })
    }

    pub(crate) fn verify_retained(
        &self,
        shadow_id: &str,
    ) -> PlatformResult<ExcelSaveHelperShadowEvidence> {
        validate_shadow_id(shadow_id)?;
        let record = self.shadows.get(shadow_id).ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save-helper shadow identifier is unknown",
            )
        })?;
        let context = CaptureContext {
            request_id: &record.request_id,
            canonical_workbook: &record.workbook_path,
            pre_file_sha256: &record.pre_file_sha256,
            byte_count: record.byte_count,
        };
        self.verify_existing_capture(shadow_id, record, context)
    }

    /// Removes one shadow only after re-verifying its retained digest.
    ///
    /// Callers must already have completed a successful rollback and required
    /// target/post-fingerprint verification. A missing, unreadable, or drifted
    /// shadow returns `VerifyFailed` and remains tracked for incident evidence.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for a malformed identifier, `TargetNotFound`
    /// for an unknown identifier, `VerifyFailed` when the retained bytes no
    /// longer match, and mapped filesystem errors if deletion fails.
    pub fn cleanup_verified(&mut self, shadow_id: &str) -> PlatformResult<()> {
        validate_shadow_id(shadow_id)?;
        let (expected_digest, byte_count, request_id) = self.verified_cleanup_target(shadow_id)?;
        let shadow_path = self.shadow_path(shadow_id);
        let actual_digest = files::read_shadow_digest(&shadow_path)?;
        if actual_digest != expected_digest {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper cleanup refused because shadow bytes drifted",
            ));
        }
        files::remove_shadow_file(&shadow_path)?;
        let removed = self.shadows.remove(shadow_id).ok_or_else(|| {
            PlatformError::new(
                ErrorCode::Fatal,
                "removed shadow disappeared from the store",
            )
        })?;
        if removed.byte_count != byte_count {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "removed shadow byte count drifted from its record",
            ));
        }
        if removed.request_id != request_id {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "removed shadow request id drifted from its record",
            ));
        }
        if self.requests.remove(&request_id).as_deref() != Some(shadow_id) {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "removed shadow request binding drifted from its record",
            ));
        }
        self.active_bytes = self
            .active_bytes
            .checked_sub(removed.byte_count)
            .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "shadow byte total underflowed"))?;
        Ok(())
    }

    /// Number of shadows currently retained by this store.
    #[must_use]
    pub fn active_shadow_count(&self) -> usize {
        self.shadows.len()
    }

    /// Exact number of bytes currently retained by this store.
    #[must_use]
    pub const fn active_byte_count(&self) -> usize {
        self.active_bytes
    }

    fn verify_existing_capture(
        &self,
        shadow_id: &str,
        existing: &ShadowRecord,
        context: CaptureContext<'_>,
    ) -> PlatformResult<ExcelSaveHelperShadowEvidence> {
        if existing.request_id != context.request_id
            || !same_local_path(&existing.workbook_path, context.canonical_workbook)
            || existing.pre_file_sha256 != context.pre_file_sha256
            || existing.byte_count != context.byte_count
        {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper repeated capture conflicts with its existing record",
            ));
        }
        if !existing.publish_verified {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper existing shadow publication was not verified",
            ));
        }
        if existing.shadow_file_sha256.as_deref() != Some(context.pre_file_sha256) {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper existing shadow was not verified",
            ));
        }
        let shadow_path = self.shadow_path(shadow_id);
        let actual_digest = files::read_shadow_digest(&shadow_path)?;
        if actual_digest != context.pre_file_sha256 {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper existing shadow drifted after capture",
            ));
        }
        Ok(ExcelSaveHelperShadowEvidence {
            shadow_id: shadow_id.to_owned(),
            pre_file_sha256: context.pre_file_sha256.to_owned(),
            shadow_file_sha256: actual_digest,
            byte_count: context.byte_count,
        })
    }

    fn verified_cleanup_target(&self, shadow_id: &str) -> PlatformResult<(String, usize, String)> {
        let record = self.shadows.get(shadow_id).ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save-helper shadow identifier is unknown",
            )
        })?;
        if !record.publish_verified
            || record.shadow_file_sha256.as_deref() != Some(record.pre_file_sha256.as_str())
        {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper cleanup requires verified shadow equality",
            ));
        }
        if self.requests.get(&record.request_id).map(String::as_str) != Some(shadow_id) {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "Excel save-helper request binding does not match its shadow record",
            ));
        }
        Ok((
            record.pre_file_sha256.clone(),
            record.byte_count,
            record.request_id.clone(),
        ))
    }

    fn shadow_path(&self, shadow_id: &str) -> PathBuf {
        self.root.join(format!("{shadow_id}.shadow"))
    }
}

#[cfg(test)]
#[path = "excel_save_helper_shadow_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "excel_save_helper_shadow_rollback_tests.rs"]
mod rollback_tests;

#[cfg(test)]
#[path = "excel_save_helper_shadow_digest_tests.rs"]
mod digest_tests;
