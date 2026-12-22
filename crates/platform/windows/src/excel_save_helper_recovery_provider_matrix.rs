//! Non-destructive ADR-0121 D8 cleanup-proof checks for recovery families.
//!
//! Responsibilities:
//! - decide whether a converged family's journals may be removed;
//! - retain `starting/open` without authenticated clean-control evidence;
//! - always retain `writing` and `saved` journals and their shadow evidence;
//! - verify closing/terminal disposition against shadow absence and workbook digest.
//!
//! Boundaries:
//! - never deletes, restores, or mutates any file;
//! - never scans or exposes unrelated shadow-root entries;
//! - no process observation or termination; runtime owns destructive actions.

use std::path::Path;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::{JournalFamily, RecoveryOperations};
use crate::excel_save_helper_recovery_runtime::{RecoveryPhase, RecoveryShadowDisposition};

pub(super) fn verify_journal_cleanup_proof(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
) -> PlatformResult<()> {
    match family.phase {
        RecoveryPhase::Starting | RecoveryPhase::Open => Err(verify_error(
            "starting/open recovery family has no authenticated control_closed evidence",
        )),
        RecoveryPhase::Writing => Err(verify_error(
            "writing recovery family is retained with its possible shadow evidence",
        )),
        RecoveryPhase::Saved => verify_saved_retained(family, operations),
        RecoveryPhase::Closing | RecoveryPhase::Terminal => {
            verify_closing_or_terminal(family, operations)
        }
    }
}

fn verify_saved_retained(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
) -> PlatformResult<()> {
    let receipt = family.saved_receipt().ok_or_else(|| {
        PlatformError::new(
            ErrorCode::Fatal,
            "saved recovery family lost its validated save_receipt",
        )
    })?;
    match operations.inspect_shadow(&receipt.shadow_id)? {
        Some(digest) if digest == receipt.shadow_file_sha256 => Err(verify_error(
            "saved recovery family is retained for explicit rollback or finalize",
        )),
        Some(_) => Err(verify_error(
            "saved recovery family shadow digest drifted and was retained",
        )),
        None => Err(verify_error(
            "saved recovery family shadow is missing and the journal was retained",
        )),
    }
}

fn verify_closing_or_terminal(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
) -> PlatformResult<()> {
    let disposition = family.final_shadow_disposition().ok_or_else(|| {
        PlatformError::new(
            ErrorCode::Fatal,
            "closing/terminal recovery family lost its shadow disposition",
        )
    })?;
    match disposition {
        RecoveryShadowDisposition::None => verify_unsaved_cleanup(family, operations),
        RecoveryShadowDisposition::RolledBack | RecoveryShadowDisposition::Committed => {
            verify_saved_cleanup(family, operations, disposition)
        }
    }
}

fn verify_unsaved_cleanup(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
) -> PlatformResult<()> {
    if family.saved_receipt().is_some() {
        return Err(verify_error(
            "saved recovery family cannot be cleaned with shadow_disposition=none",
        ));
    }
    if !operations.shadow_root_is_empty()? {
        return Err(verify_error(
            "recovery shadow root contains unexpected evidence and was retained",
        ));
    }
    Ok(())
}

fn verify_saved_cleanup(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
    disposition: RecoveryShadowDisposition,
) -> PlatformResult<()> {
    let receipt = family.saved_receipt().ok_or_else(|| {
        PlatformError::new(
            ErrorCode::Fatal,
            "saved closing/terminal recovery family lost its save_receipt",
        )
    })?;
    if operations.inspect_shadow(&receipt.shadow_id)?.is_some() {
        return Err(verify_error(
            "recovery shadow remains despite a clean closing/terminal disposition",
        ));
    }
    let current_digest = operations.read_workbook_digest(Path::new(&receipt.workbook_path))?;
    let expected_digest = match disposition {
        RecoveryShadowDisposition::RolledBack => receipt.pre_file_sha256.as_str(),
        RecoveryShadowDisposition::Committed => receipt.post_file_sha256.as_str(),
        RecoveryShadowDisposition::None => {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "saved cleanup received an unsaved shadow disposition",
            ));
        }
    };
    if current_digest != expected_digest {
        return Err(verify_error(
            "recovery workbook digest does not match the closing/terminal disposition",
        ));
    }
    Ok(())
}

fn verify_error(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::VerifyFailed, message)
}
