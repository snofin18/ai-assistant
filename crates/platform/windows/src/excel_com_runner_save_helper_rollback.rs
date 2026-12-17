//! Private rollback core and COM runner adapter for the Excel save-helper transaction.
//!
//! Responsibilities:
//! - validate receipt-bound rollback evidence before any backend action;
//! - verify post-save metadata/stable file digest and retained shadow before closing Excel;
//! - revalidate after close, restore shadow bytes with verified backup replacement, then
//!   cleanup the shadow only after the restored digest matches the pre-save digest.
//! - map the narrow rollback backend onto owned `ExcelComRunner` and workbook slots.
//!
//! Boundaries:
//! - no workbook open/save, process ownership creation, control loop, journal, or JSON wire
//!   shape;
//! - no user-file overwrite after drift, no silent shadow deletion, no Tool surface;
//! - adapter never restores files or cleans shadows; the core remains the sole owner.

use std::path::Path;
use std::time::Duration;

use assistant_platform_api::{ErrorCode, Fingerprint, PlatformError, PlatformResult};

use crate::excel_process::validate_workbook_path;
use crate::excel_save_helper_shadow::{
    ExcelSaveHelperRollbackTarget, ExcelSaveHelperShadowStore, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT,
    read_stable_workbook_file_sha256, validate_save_helper_request_id,
    validate_save_helper_shadow_id,
};

use super::super::{ExcelComRunner, ExcelWorkbookHandle};

/// Private rollback request derived from one validated save receipt.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExcelSaveHelperRollbackRequest<'a> {
    /// Request identifier bound to the saved transaction.
    pub request_id: &'a str,
    /// Canonical local `.xlsx` path bound to the saved transaction.
    pub workbook_path: &'a str,
    /// Retained shadow identifier bound to the request.
    pub shadow_id: &'a str,
    /// File digest captured before Save.
    pub pre_file_sha256: &'a str,
    /// Stable file digest observed after Save.
    pub post_file_sha256: &'a str,
    /// Digest read back from the retained shadow.
    pub shadow_file_sha256: &'a str,
    /// Metadata fingerprint observed after Save.
    pub workbook_fingerprint_after: &'a str,
}

/// Narrow private backend required by rollback before restoring file bytes.
#[doc(hidden)]
pub trait ExcelSaveHelperRollbackBackend {
    /// Revalidates the owned Excel identity before rollback evidence is trusted.
    fn verify_owned_excel_identity(&mut self) -> PlatformResult<()>;

    /// Returns the current workbook metadata fingerprint for post-fingerprint comparison.
    fn workbook_fingerprint(&mut self) -> PlatformResult<String>;

    /// Closes the owned workbook and Excel so the restored file can be replaced safely.
    fn close_for_rollback(&mut self) -> PlatformResult<()>;
}

/// Private COM runner backend for one rollback attempt over already-owned slots.
///
/// The backend never creates ownership. It validates the existing runner/workbook pair,
/// reads metadata through the runner, and consumes both slots only after path binding has
/// passed and close has begun. Pre-close failures leave both slots intact.
#[doc(hidden)]
pub struct ExcelComRunnerSaveHelperRollbackBackend<'a> {
    runner: &'a mut Option<ExcelComRunner>,
    workbook: &'a mut Option<ExcelWorkbookHandle>,
    expected_workbook_path: &'a str,
    cleanup_incident: bool,
}

impl<'a> ExcelComRunnerSaveHelperRollbackBackend<'a> {
    /// Binds one rollback attempt to the currently owned runner/workbook slots.
    #[doc(hidden)]
    pub const fn new(
        runner: &'a mut Option<ExcelComRunner>,
        workbook: &'a mut Option<ExcelWorkbookHandle>,
        expected_workbook_path: &'a str,
    ) -> Self {
        Self {
            runner,
            workbook,
            expected_workbook_path,
            cleanup_incident: false,
        }
    }

    /// Takes whether a close/shutdown attempt failed and may have left Excel alive.
    #[doc(hidden)]
    pub const fn take_cleanup_incident(&mut self) -> bool {
        core::mem::replace(&mut self.cleanup_incident, false)
    }

    fn owned_slots(&self) -> PlatformResult<(&ExcelComRunner, &ExcelWorkbookHandle)> {
        let runner = self.runner.as_ref().ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save-helper rollback backend has no owned COM runner",
            )
        })?;
        let workbook = self.workbook.as_ref().ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save-helper rollback backend has no owned workbook handle",
            )
        })?;
        Ok((runner, workbook))
    }

    fn verify_path_binding(&self) -> PlatformResult<(&ExcelComRunner, &ExcelWorkbookHandle)> {
        let (runner, workbook) = self.owned_slots()?;
        let actual_path = workbook.canonical_path().to_str().ok_or_else(|| {
            backend_verify_failed(
                "owned Excel workbook handle path is not UTF-8 and cannot match rollback",
            )
        })?;
        if actual_path != self.expected_workbook_path {
            return Err(backend_verify_failed(
                "owned Excel workbook handle path does not match the rollback request",
            ));
        }
        Ok((runner, workbook))
    }
}

impl ExcelSaveHelperRollbackBackend for ExcelComRunnerSaveHelperRollbackBackend<'_> {
    fn verify_owned_excel_identity(&mut self) -> PlatformResult<()> {
        let (runner, workbook) = self.verify_path_binding()?;
        runner.verify_ownership(workbook)
    }

    fn workbook_fingerprint(&mut self) -> PlatformResult<String> {
        let (runner, workbook) = self.verify_path_binding()?;
        runner.fingerprint_workbook(workbook)
    }

    fn close_for_rollback(&mut self) -> PlatformResult<()> {
        self.verify_path_binding()?;
        let mut runner = self.runner.take().ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save-helper rollback backend lost its owned COM runner before close",
            )
        })?;
        let workbook = self.workbook.take().ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save-helper rollback backend lost its owned workbook before close",
            )
        })?;
        let close_result = runner.close_workbook(&workbook);
        let shutdown_result = runner.shutdown();
        let result = match (close_result, shutdown_result) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
            (Err(close_error), Err(shutdown_error)) => Err(PlatformError::new(
                ErrorCode::Fatal,
                format!(
                    "Excel save-helper rollback close failed: {close_error}; shutdown also failed: {shutdown_error}"
                ),
            )),
        };
        if result.is_err() {
            self.cleanup_incident = true;
        }
        result
    }
}

/// Executes one verified save-helper rollback in the fixed rollback evidence order.
///
/// Validation and the stable post-save digest check happen before the first backend call.
/// The backend closes the workbook before restoration; any drift or failure preserves the
/// retained shadow and returns a typed error.
///
/// # Errors
///
/// Returns `ToolInvalidArgs` for malformed request evidence or timeout, `VerifyFailed` for
/// fingerprint/digest/shadow mismatches, and preserves backend or filesystem errors.
#[doc(hidden)]
pub fn execute_save_helper_rollback<B>(
    request: &ExcelSaveHelperRollbackRequest<'_>,
    backend: &mut B,
    shadows: &mut ExcelSaveHelperShadowStore,
    digest_timeout: Duration,
) -> PlatformResult<()>
where
    B: ExcelSaveHelperRollbackBackend + ?Sized,
{
    validate_rollback_request(request)?;
    if digest_timeout.is_zero() || digest_timeout > MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT {
        return Err(invalid_rollback(
            "Excel save-helper rollback digest timeout must be in (0, 3s]",
        ));
    }

    backend.verify_owned_excel_identity()?;
    let current_fingerprint = backend.workbook_fingerprint()?;
    if current_fingerprint != request.workbook_fingerprint_after {
        return Err(verify_failed(
            "Excel save-helper rollback workbook fingerprint differs from the saved receipt",
        ));
    }
    let before_close =
        read_stable_workbook_file_sha256(Path::new(request.workbook_path), digest_timeout)?;
    if before_close != request.post_file_sha256 {
        return Err(verify_failed(
            "Excel save-helper rollback target differs from its post-save digest",
        ));
    }
    let target = ExcelSaveHelperRollbackTarget {
        request_id: request.request_id,
        shadow_id: request.shadow_id,
        workbook_path: Path::new(request.workbook_path),
        pre_file_sha256: request.pre_file_sha256,
        shadow_file_sha256: request.shadow_file_sha256,
        current_file_sha256: request.post_file_sha256,
    };
    shadows.verify_rollback_target(&target)?;

    backend.close_for_rollback()?;
    let after_close =
        read_stable_workbook_file_sha256(Path::new(request.workbook_path), digest_timeout)?;
    if after_close != request.post_file_sha256 {
        return Err(verify_failed(
            "Excel save-helper rollback target changed while Excel was closing",
        ));
    }
    shadows.restore_verified(&target)?;
    shadows.cleanup_verified(request.shadow_id)?;
    Ok(())
}

fn validate_rollback_request(request: &ExcelSaveHelperRollbackRequest<'_>) -> PlatformResult<()> {
    validate_save_helper_request_id(request.request_id)?;
    validate_save_helper_shadow_id(request.shadow_id)?;
    let path = Path::new(request.workbook_path);
    let canonical = validate_workbook_path(path)?;
    if canonical.as_os_str() != path.as_os_str() {
        return Err(invalid_rollback(
            "Excel save-helper rollback workbook path must already be canonical",
        ));
    }
    validate_digest(request.pre_file_sha256, "pre-file digest")?;
    validate_digest(request.post_file_sha256, "post-file digest")?;
    validate_digest(request.shadow_file_sha256, "shadow-file digest")?;
    validate_digest(
        request.workbook_fingerprint_after,
        "post-save metadata fingerprint",
    )?;
    if request.shadow_file_sha256 != request.pre_file_sha256 {
        return Err(invalid_rollback(
            "Excel save-helper rollback file digests are inconsistent",
        ));
    }
    Ok(())
}

fn validate_digest(value: &str, context: &str) -> PlatformResult<()> {
    Fingerprint::parse(value.to_owned())
        .map(|_| ())
        .map_err(|_| invalid_rollback(format!("{context} must be sha256:<64 lowercase hex>")))
}

fn invalid_rollback(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}

fn verify_failed(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::VerifyFailed, message)
}

fn backend_verify_failed(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::VerifyFailed, message)
}

#[cfg(test)]
#[path = "excel_com_runner_save_helper_rollback_tests.rs"]
mod tests;
