//! Private shadow-store verification and restore operations for helper rollback.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::digest::sha256_bytes_fingerprint;

use super::files::{self, io_error, read_regular_file_bounded};
use super::{
    ExcelSaveHelperShadowEvidence, ExcelSaveHelperShadowStore, ShadowRecord, invalid_arguments,
    same_local_path, validate_request_id, validate_shadow_id, validate_workbook_path,
};

/// Borrowed private rollback evidence checked against one retained shadow.
pub struct ExcelSaveHelperRollbackTarget<'a> {
    /// Saved request identifier bound to the shadow.
    pub request_id: &'a str,
    /// Retained shadow identifier.
    pub shadow_id: &'a str,
    /// Canonical local workbook path.
    pub workbook_path: &'a Path,
    /// Pre-save file digest expected after restoration.
    pub pre_file_sha256: &'a str,
    /// Retained shadow digest expected to equal the pre-save digest.
    pub shadow_file_sha256: &'a str,
    /// Post-save file digest expected before restoration.
    pub current_file_sha256: &'a str,
}

impl ExcelSaveHelperShadowStore {
    pub(crate) fn verify_rollback_target(
        &self,
        target: &ExcelSaveHelperRollbackTarget<'_>,
    ) -> PlatformResult<ExcelSaveHelperShadowEvidence> {
        validate_rollback_inputs(target)?;
        let record = self.shadows.get(target.shadow_id).ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save-helper rollback shadow identifier is unknown",
            )
        })?;
        if !rollback_record_matches(self, record, target) {
            return Err(verify_failed(
                "Excel save-helper rollback evidence does not match its retained shadow",
            ));
        }
        let shadow_digest = files::read_shadow_digest(&self.shadow_path(target.shadow_id))?;
        if shadow_digest != target.shadow_file_sha256 {
            return Err(verify_failed(
                "Excel save-helper rollback shadow bytes changed after save",
            ));
        }
        let current_bytes = files::read_workbook_bytes(target.workbook_path)?;
        if sha256_bytes_fingerprint(&current_bytes) != target.current_file_sha256 {
            return Err(verify_failed(
                "Excel save-helper rollback target differs from its post-save digest",
            ));
        }
        Ok(ExcelSaveHelperShadowEvidence {
            shadow_id: target.shadow_id.to_owned(),
            pre_file_sha256: target.pre_file_sha256.to_owned(),
            shadow_file_sha256: shadow_digest,
            byte_count: record.byte_count,
        })
    }

    pub(crate) fn restore_verified(
        &self,
        target: &ExcelSaveHelperRollbackTarget<'_>,
    ) -> PlatformResult<ExcelSaveHelperShadowEvidence> {
        let evidence = self.verify_rollback_target(target)?;
        let shadow_bytes = read_rollback_shadow_bytes(&self.shadow_path(target.shadow_id))?;
        if sha256_bytes_fingerprint(&shadow_bytes) != target.pre_file_sha256 {
            return Err(verify_failed(
                "Excel save-helper rollback shadow digest changed before restore",
            ));
        }
        files::restore_workbook_from_shadow(
            target.workbook_path,
            &shadow_bytes,
            target.current_file_sha256,
            target.pre_file_sha256,
        )?;
        Ok(evidence)
    }
}

pub(super) fn restore_backup_by_copy(target: &Path, backup: &Path) -> PlatformResult<()> {
    let bytes = read_regular_file_bounded(backup, "read Excel save-helper restore backup")?;
    let mut file = match OpenOptions::new().write(true).create_new(true).open(target) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(PlatformError::new(
                ErrorCode::UserInteraction,
                "Excel save-helper restore target reappeared; backup retained",
            ));
        }
        Err(error) => {
            return Err(io_error(
                "recreate Excel save-helper target from backup",
                &error,
            ));
        }
    };
    if let Err(error) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let original = io_error("restore Excel save-helper backup bytes", &error);
        let cleanup = match fs::remove_file(target) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(io_error(
                "remove partial Excel save-helper restored target",
                &error,
            )),
        };
        if let Err(cleanup_error) = cleanup {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                format!("{original}; cleanup failed: {cleanup_error}"),
            ));
        }
        return Err(original);
    }
    drop(file);
    fs::remove_file(backup)
        .map_err(|error| io_error("remove Excel save-helper copy-restored backup", &error))
}

fn validate_rollback_inputs(target: &ExcelSaveHelperRollbackTarget<'_>) -> PlatformResult<()> {
    validate_request_id(target.request_id)?;
    validate_shadow_id(target.shadow_id)?;
    for (value, context) in [
        (
            target.pre_file_sha256,
            "Excel save-helper rollback pre-file digest",
        ),
        (
            target.shadow_file_sha256,
            "Excel save-helper rollback shadow-file digest",
        ),
        (
            target.current_file_sha256,
            "Excel save-helper rollback current-file digest",
        ),
    ] {
        files::validate_file_sha256(value, context)?;
    }
    if target.shadow_file_sha256 != target.pre_file_sha256 {
        return Err(verify_failed(
            "Excel save-helper rollback shadow digest differs from pre-file digest",
        ));
    }
    let canonical = validate_workbook_path(target.workbook_path)?;
    if canonical.as_os_str() != target.workbook_path.as_os_str() {
        return Err(invalid_arguments(
            "Excel save-helper rollback workbook path must already be canonical",
        ));
    }
    Ok(())
}

fn rollback_record_matches(
    store: &ExcelSaveHelperShadowStore,
    record: &ShadowRecord,
    target: &ExcelSaveHelperRollbackTarget<'_>,
) -> bool {
    record.publish_verified
        && record.request_id == target.request_id
        && record.pre_file_sha256 == target.pre_file_sha256
        && record.shadow_file_sha256.as_deref() == Some(target.shadow_file_sha256)
        && store.requests.get(target.request_id).map(String::as_str) == Some(target.shadow_id)
        && same_local_path(&record.workbook_path, target.workbook_path)
}

fn read_rollback_shadow_bytes(path: &Path) -> PlatformResult<Vec<u8>> {
    let bytes = files::read_regular_file_bounded(path, "read Excel save-helper rollback shadow")
        .map_err(|error| {
            PlatformError::new(
                ErrorCode::VerifyFailed,
                format!(
                    "Excel save-helper rollback shadow readback failed: {}",
                    error.message()
                ),
            )
        })?;
    if bytes.is_empty() {
        return Err(verify_failed(
            "Excel save-helper rollback shadow readback was empty",
        ));
    }
    Ok(bytes)
}

fn verify_failed(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::VerifyFailed, message)
}
