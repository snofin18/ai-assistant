//! Private `finalize_saved` operation for the real Excel save-helper runtime.
//!
//! Responsibilities:
//! - verify the control Excel identity against the owned COM runner/workbook;
//! - require a stable post-save file digest matching the validated receipt;
//! - validate receipt-bound shadow evidence, delete it, and confirm absence.
//!
//! Boundaries:
//! - no workbook mutation, Save, Excel close, journal, or model-visible surface;
//! - only this private binary owns the shadow store and owned COM slots.

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};
use assistant_platform_windows::excel_save_helper_shadow::read_stable_workbook_file_sha256;

use super::excel_save_helper_control::{ExcelIdentity, ValidatedSaveReceipt};
use super::{WindowsExcelSaveHelperRuntime, verify_control_excel_identity};

/// Verifies and removes one retained shadow for a committed saved transaction.
///
/// Requires the bound control Excel identity to match the owned workbook process,
/// requires the current workbook digest to equal the receipt post-file digest, and
/// validates the receipt-bound retained shadow before removing it and confirming
/// that its evidence is no longer observable. Returns `TargetNotFound` when the
/// owned workbook/runner or shadow is absent, `VerifyFailed` for digest or evidence
/// drift, and mapped filesystem errors for cleanup failures. It never modifies the
/// workbook, invokes Save, closes Excel, or publishes journal state; after a
/// successful cleanup, retrying the same receipt returns `TargetNotFound`.
pub fn execute_finalize(
    runtime: &mut WindowsExcelSaveHelperRuntime,
    excel_identity: &ExcelIdentity,
    receipt: &ValidatedSaveReceipt,
) -> PlatformResult<()> {
    let workbook = runtime.workbook.as_ref().ok_or_else(|| {
        PlatformError::new(
            ErrorCode::TargetNotFound,
            "Excel save helper has no owned workbook handle for finalize_saved",
        )
    })?;
    if runtime.runner.is_none() {
        return Err(PlatformError::new(
            ErrorCode::TargetNotFound,
            "Excel save helper has no owned COM runner for finalize_saved",
        ));
    }
    let owned = workbook.owned_process();
    let actual = (
        owned.process_id(),
        owned.start_time_100ns(),
        owned.executable_path().to_owned(),
    );
    verify_control_excel_identity(excel_identity, actual.0, actual.1, &actual.2)?;

    let current = read_stable_workbook_file_sha256(
        std::path::Path::new(receipt.workbook_path()),
        runtime.post_save_digest_timeout,
    )?;
    if current != receipt.post_file_sha256() {
        return Err(PlatformError::new(
            ErrorCode::VerifyFailed,
            "Excel save-helper finalize target differs from its post-save digest",
        ));
    }
    let evidence = runtime.shadows.evidence(receipt.shadow_id())?;
    if evidence.shadow_id() != receipt.shadow_id()
        || evidence.pre_file_sha256() != receipt.pre_file_sha256()
        || evidence.shadow_file_sha256() != receipt.shadow_file_sha256()
        || receipt.shadow_file_sha256() != receipt.pre_file_sha256()
    {
        return Err(PlatformError::new(
            ErrorCode::VerifyFailed,
            "Excel save-helper finalize shadow evidence differs from the saved receipt",
        ));
    }

    runtime.shadows.cleanup_verified(receipt.shadow_id())?;
    match runtime.shadows.evidence(receipt.shadow_id()) {
        Err(error) if error.code() == ErrorCode::TargetNotFound => Ok(()),
        Err(error) => Err(error),
        Ok(_) => Err(PlatformError::new(
            ErrorCode::Fatal,
            "Excel save-helper finalized shadow remained observable",
        )),
    }
}
