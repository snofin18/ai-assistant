//! Filesystem and process operations used by the Windows recovery runtime.
//!
//! Responsibilities:
//! - load/revalidate v2 journals and observe/terminate complete process identities;
//! - read bounded workbook/shadow digests at receipt-derived paths;
//! - detect shadow-root evidence without exposing unrelated file names.
//!
//! Boundaries:
//! - never deletes shadow files, opens Excel/COM, or guesses bare-PID ownership;
//! - only removes a journal file after re-reading and matching its parsed value.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::digest::sha256_bytes_fingerprint;
use crate::excel_process::{process_identity, validate_workbook_path};
use crate::excel_save_helper_recovery_identity::{ProcessIdentity, recovery_io_error};
use crate::excel_save_helper_recovery_runtime::{
    RecoveryJournalFile, RecoveryProcessState, classify_process_identity,
    load_recovery_journal_files_for_recovery, parse_recovery_journal_for_recovery,
};
use crate::excel_save_helper_shadow::MAX_SAVE_HELPER_SHADOW_BYTES;

use super::{is_reparse_metadata, map_journal_input_error, normalize_path, recovery_verify_error};

const MAX_SHADOW_ID_BYTES: usize = 128;

/// Narrow platform operations used by the Windows recovery runtime.
///
/// Implementations observe complete process identities, read bounded workbook
/// and shadow digests, and remove only journals after revalidation. Trait
/// methods return typed errors and never provide shadow deletion.
pub trait RecoveryOperations: Send + Sync {
    fn load_journals(&self, root: &Path, now_utc: u64) -> PlatformResult<Vec<RecoveryJournalFile>>;

    fn observe_process(&self, expected: &ProcessIdentity) -> PlatformResult<RecoveryProcessState>;

    fn revalidate_journal(&self, file: &RecoveryJournalFile, now_utc: u64) -> PlatformResult<()>;

    fn terminate_excel_tree(
        &self,
        expected: &ProcessIdentity,
        timeout: Duration,
    ) -> PlatformResult<()>;

    fn remove_journal(&self, file: &RecoveryJournalFile, now_utc: u64) -> PlatformResult<()>;

    fn read_workbook_digest(&self, workbook_path: &Path) -> PlatformResult<String>;

    fn inspect_shadow(&self, shadow_id: &str) -> PlatformResult<Option<String>>;

    fn shadow_root_is_empty(&self) -> PlatformResult<bool>;
}

/// Production-local filesystem and process operations for one shadow root.
///
/// Construction performs no IO; each method observes or mutates only the
/// explicit path/identity passed to it and reports failures as typed errors.
pub struct WindowsRecoveryOperations {
    shadow_root: PathBuf,
}

impl WindowsRecoveryOperations {
    /// Bind the recovery operations to one already validated shadow root.
    ///
    /// This constructor has no side effects and is idempotent for one path.
    pub const fn new(shadow_root: PathBuf) -> Self {
        Self { shadow_root }
    }
}

impl RecoveryOperations for WindowsRecoveryOperations {
    fn load_journals(&self, root: &Path, now_utc: u64) -> PlatformResult<Vec<RecoveryJournalFile>> {
        load_recovery_journal_files_for_recovery(root, now_utc).map_err(map_journal_input_error)
    }

    fn observe_process(&self, expected: &ProcessIdentity) -> PlatformResult<RecoveryProcessState> {
        let observed = match process_identity(expected.process_id) {
            Ok(observed) => observed.map(|identity| ProcessIdentity {
                process_id: identity.process_id,
                start_time_100ns: identity.start_time_100ns,
                executable_path: identity.executable_path,
            }),
            Err(error) if error.code() == ErrorCode::PlatformPermission => {
                return Ok(RecoveryProcessState::AccessDenied);
            }
            Err(error) => return Err(error),
        };
        Ok(classify_process_identity(expected, observed.as_ref()))
    }

    fn revalidate_journal(&self, file: &RecoveryJournalFile, now_utc: u64) -> PlatformResult<()> {
        let content = fs::read(&file.path)
            .map_err(|error| recovery_io_error("re-read recovery journal", &file.path, &error))?;
        let current = parse_recovery_journal_for_recovery(&content, now_utc)
            .map_err(map_journal_input_error)?;
        if current != file.journal {
            return Err(recovery_verify_error(format!(
                "recovery journal changed before destructive action: {}",
                file.path.display()
            )));
        }
        Ok(())
    }

    fn terminate_excel_tree(
        &self,
        expected: &ProcessIdentity,
        timeout: Duration,
    ) -> PlatformResult<()> {
        crate::excel_com_runner::terminate_verified_process_tree(expected, timeout)
    }

    fn remove_journal(&self, file: &RecoveryJournalFile, now_utc: u64) -> PlatformResult<()> {
        self.revalidate_journal(file, now_utc)?;
        fs::remove_file(&file.path)
            .map_err(|error| recovery_io_error("remove recovery journal", &file.path, &error))?;
        match fs::metadata(&file.path) {
            Ok(_) => Err(PlatformError::new(
                ErrorCode::Fatal,
                format!(
                    "recovery journal remained observable after deletion: {}",
                    file.path.display()
                ),
            )),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(recovery_io_error(
                "verify recovery journal deletion",
                &file.path,
                &error,
            )),
        }
    }

    fn read_workbook_digest(&self, workbook_path: &Path) -> PlatformResult<String> {
        let validated = validate_workbook_path(workbook_path)?;
        if normalize_path(&validated) != normalize_path(workbook_path) {
            return Err(recovery_verify_error(
                "recovery workbook path changed from its canonical journal path",
            ));
        }
        let bytes = read_bounded_regular_file(
            &validated,
            MAX_SAVE_HELPER_SHADOW_BYTES,
            "read recovery workbook",
        )?;
        if bytes.is_empty() {
            return Err(recovery_verify_error(
                "recovery workbook is empty and cannot prove a receipt digest",
            ));
        }
        Ok(sha256_bytes_fingerprint(&bytes))
    }

    fn inspect_shadow(&self, shadow_id: &str) -> PlatformResult<Option<String>> {
        validate_recovery_shadow_id(shadow_id)?;
        let path = self.shadow_root.join(format!("{shadow_id}.shadow"));
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(recovery_io_error("inspect recovery shadow", &path, &error));
            }
        };
        if is_reparse_metadata(&metadata) || !metadata.is_file() {
            return Err(recovery_verify_error(format!(
                "recovery shadow is not a regular non-reparse file: {}",
                path.display()
            )));
        }
        let bytes =
            read_bounded_regular_file(&path, MAX_SAVE_HELPER_SHADOW_BYTES, "read recovery shadow")?;
        if bytes.is_empty() {
            return Err(recovery_verify_error(
                "recovery shadow is empty and cannot match a receipt digest",
            ));
        }
        Ok(Some(sha256_bytes_fingerprint(&bytes)))
    }

    fn shadow_root_is_empty(&self) -> PlatformResult<bool> {
        let mut entries = fs::read_dir(&self.shadow_root).map_err(|error| {
            recovery_io_error("inspect recovery shadow root", &self.shadow_root, &error)
        })?;
        match entries.next() {
            None => Ok(true),
            Some(Ok(_entry)) => Ok(false),
            Some(Err(error)) => Err(recovery_io_error(
                "inspect recovery shadow root entry",
                &self.shadow_root,
                &error,
            )),
        }
    }
}

fn validate_recovery_shadow_id(shadow_id: &str) -> PlatformResult<()> {
    if shadow_id.is_empty()
        || shadow_id.len() > MAX_SHADOW_ID_BYTES
        || !shadow_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(recovery_verify_error(
            "recovery shadow id is empty, over bound, or path-like",
        ));
    }
    Ok(())
}

fn read_bounded_regular_file(
    path: &Path,
    maximum_bytes: usize,
    context: &str,
) -> PlatformResult<Vec<u8>> {
    let file = File::open(path).map_err(|error| recovery_io_error(context, path, &error))?;
    let metadata = file
        .metadata()
        .map_err(|error| recovery_io_error(context, path, &error))?;
    if !metadata.is_file() {
        return Err(recovery_verify_error(format!(
            "{context} target is not a regular file: {}",
            path.display()
        )));
    }
    let maximum_bytes_u64 = u64::try_from(maximum_bytes)
        .map_err(|_| PlatformError::new(ErrorCode::Fatal, "recovery byte bound exceeds u64"))?;
    if metadata.len() > maximum_bytes_u64 {
        return Err(recovery_verify_error(format!(
            "{context} exceeds its bounded size: {}",
            path.display()
        )));
    }
    let limit = maximum_bytes_u64
        .checked_add(1)
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "recovery read limit overflowed"))?;
    let capacity = usize::try_from(metadata.len())
        .map_err(|_| PlatformError::new(ErrorCode::Fatal, "recovery file length exceeds usize"))?;
    let mut bytes = Vec::with_capacity(capacity);
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|error| recovery_io_error(context, path, &error))?;
    if bytes.len() > maximum_bytes {
        return Err(recovery_verify_error(format!(
            "{context} grew beyond its bounded size: {}",
            path.display()
        )));
    }
    Ok(bytes)
}
