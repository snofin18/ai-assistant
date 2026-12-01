//! Durable phase journal for the test-only Excel save-helper control model.
//!
//! Each accepted phase is written to a unique create-new file under a
//! repository-external root. A session can retain at most eight journals.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::cdp::{JsonValue, encode, object, string, unsigned};

use super::{
    CONTROL_SCHEMA_VERSION, JournalBinding, Phase, control_invalid, encode_excel_identity,
    encode_helper_identity,
};

pub(super) const MAX_ACTIVE_JOURNALS_PER_SESSION: usize = 8;
const MAX_JOURNAL_CONTENT_BYTES: usize = 131_072;
const MAX_JOURNAL_FILE_NAME_BYTES: usize = 192;
const MAX_JOURNAL_ROOT_BYTES: usize = 1_024;
static NEXT_JOURNAL_SEQUENCE: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub(super) struct PhaseJournalStore {
    root: PathBuf,
    pub(super) published_count: usize,
}

impl PhaseJournalStore {
    pub(super) fn new(root: PathBuf) -> PlatformResult<Self> {
        validate_journal_root(&root)?;
        Ok(Self {
            root,
            published_count: 0,
        })
    }

    pub(super) fn publish(
        &mut self,
        phase: Phase,
        binding: &JournalBinding<'_>,
        created_at_utc: u64,
    ) -> PlatformResult<PathBuf> {
        if self.published_count >= MAX_ACTIVE_JOURNALS_PER_SESSION {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "Excel save helper journal count reached its per-session bound",
            ));
        }
        validate_journal_root(&self.root)?;
        let content = render_journal(phase, binding, created_at_utc)?;
        let sequence = NEXT_JOURNAL_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        if sequence == 0 {
            return Err(control_invalid(
                "Excel save helper journal sequence overflowed",
            ));
        }
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| control_invalid(format!("system clock failed: {error}")))?
            .as_nanos();
        let file_name = format!(
            "excel-save-helper-{}-{}-{sequence:016x}-{timestamp:032x}.json",
            binding.session_id,
            phase.as_str()
        );
        if file_name.len() > MAX_JOURNAL_FILE_NAME_BYTES {
            return Err(control_invalid(
                "Excel save helper journal file name exceeds its bound",
            ));
        }
        let target = self.root.join(file_name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|error| {
                journal_io_error("create Excel save helper journal", &target, &error)
            })?;
        if let Err(error) = file
            .write_all(content.as_bytes())
            .and_then(|()| file.sync_all())
        {
            return Err(journal_io_error(
                "write and sync Excel save helper journal",
                &target,
                &error,
            ));
        }
        self.published_count += 1;
        Ok(target)
    }
}

fn validate_journal_root(root: &Path) -> PlatformResult<()> {
    if !root.is_absolute() {
        return Err(control_invalid(
            "Excel save helper journal root must be absolute",
        ));
    }
    let root_text = root
        .to_str()
        .ok_or_else(|| control_invalid("Excel save helper journal root is not UTF-8"))?;
    if root_text.len() > MAX_JOURNAL_ROOT_BYTES {
        return Err(control_invalid(
            "Excel save helper journal root exceeds its bound",
        ));
    }
    let metadata = fs::metadata(root).map_err(|error| {
        journal_io_error("inspect Excel save helper journal root", root, &error)
    })?;
    if !metadata.is_dir() {
        return Err(control_invalid(
            "Excel save helper journal root is not a directory",
        ));
    }
    Ok(())
}

fn render_journal(
    phase: Phase,
    binding: &JournalBinding<'_>,
    created_at_utc: u64,
) -> PlatformResult<String> {
    let excel_identity = binding
        .excel_identity
        .map_or(JsonValue::Null, encode_excel_identity);
    let content = encode(&object([
        (
            "schema_version",
            unsigned(u64::from(CONTROL_SCHEMA_VERSION)),
        ),
        ("request_id", string(binding.request_id.to_owned())),
        ("task_id", unsigned(binding.task_id)),
        ("session_id", unsigned(binding.session_id)),
        (
            "helper_identity",
            encode_helper_identity(binding.helper_identity),
        ),
        ("excel_identity", excel_identity),
        ("workbook_path", string(binding.workbook_path.to_owned())),
        ("phase", string(phase.as_str())),
        ("created_at_utc", unsigned(created_at_utc)),
        ("deadline_utc", unsigned(binding.deadline_utc)),
        ("result_summary", string("accepted")),
    ])) + "\n";
    if content.len() > MAX_JOURNAL_CONTENT_BYTES {
        return Err(control_invalid(
            "Excel save helper journal content exceeds its bound",
        ));
    }
    Ok(content)
}

pub(super) fn journal_io_error(
    context: &str,
    path: &Path,
    error: &std::io::Error,
) -> PlatformError {
    PlatformError::new(
        ErrorCode::Fatal,
        format!("{context} failed for {}: {error}", path.display()),
    )
}
