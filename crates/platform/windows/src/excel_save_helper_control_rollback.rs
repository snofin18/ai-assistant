//! Private rollback runtime wiring for the Excel save-helper control session.
//!
//! Responsibilities:
//! - define the narrow rollback executor port used by `ControlSession`;
//! - preserve one validated saved receipt across heartbeat/control requests;
//! - invoke rollback/finalize only for an accepted `Saved` transaction and propagate
//!   runtime incidents;
//! - require runtime cleanup to succeed before publishing `terminal`.
//!
//! Boundaries:
//! - no payload parsing, journal writes, response rendering, COM objects, or Tool surface;
//! - no retry, receipt fabrication, or success after a typed backend/file failure.

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::{
    ControlSession, ExcelIdentity, JournalBinding, MessageKind, Phase, SessionFlags,
    ValidatedSaveReceipt,
};

#[cfg(test)]
use super::{HelperIdentity, PhaseJournalStore, ScalarSaveExecutor, WritableWorkbookOpen};
#[cfg(test)]
use crate::excel_save_helper_server::paired_excel_save_helper_runtime as pair_runtime;

/// Narrow runtime port that performs one validated saved receipt rollback.
pub trait ExcelSaveHelperRollbackExecutor {
    /// Executes one verified rollback for the accepted saved transaction.
    ///
    /// The implementation must verify the control Excel identity against its owned broker
    /// before invoking the rollback core, and must leave file/shadow evidence intact on
    /// every typed failure. It may set the runtime cleanup incident when Excel could not
    /// be closed or shut down.
    fn execute_rollback(
        &mut self,
        excel_identity: &ExcelIdentity,
        receipt: &ValidatedSaveReceipt,
    ) -> PlatformResult<()>;

    /// Finalizes one committed saved transaction by verifying the stable post-save file,
    /// retaining and deleting the receipt-bound shadow, and confirming it is absent.
    ///
    /// Legacy/test runtimes that do not own a shadow store inherit this fail-closed default.
    fn execute_finalize(
        &mut self,
        _excel_identity: &ExcelIdentity,
        _receipt: &ValidatedSaveReceipt,
    ) -> PlatformResult<()> {
        Err(PlatformError::new(
            ErrorCode::CapabilityMissing,
            "Excel save helper finalize executor is not wired",
        ))
    }
}

/// Fail-closed rollback port for legacy/test sessions without a real executor.
#[cfg(test)]
pub struct UnavailableRollbackExecutor;

#[cfg(test)]
impl ExcelSaveHelperRollbackExecutor for UnavailableRollbackExecutor {
    fn execute_rollback(
        &mut self,
        _excel_identity: &ExcelIdentity,
        _receipt: &ValidatedSaveReceipt,
    ) -> PlatformResult<()> {
        Err(PlatformError::new(
            ErrorCode::CapabilityMissing,
            "Excel save helper rollback executor is not wired",
        ))
    }
}

impl ControlSession {
    #[cfg(test)]
    pub(super) fn new(
        trusted_helper_identity: HelperIdentity,
        journal: PhaseJournalStore,
        writable_open: Box<dyn WritableWorkbookOpen>,
        scalar_save: Box<dyn ScalarSaveExecutor>,
    ) -> PlatformResult<Self> {
        Self::new_with_runtime(
            trusted_helper_identity,
            journal,
            pair_runtime(writable_open, scalar_save),
        )
    }

    pub(super) fn execute_rollback_for_request(
        &mut self,
        message_kind: MessageKind,
    ) -> PlatformResult<()> {
        if message_kind != MessageKind::Rollback {
            return Ok(());
        }
        let receipt = self.saved_receipt_for_rollback.as_ref().ok_or_else(|| {
            PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save helper rollback has no validated saved receipt",
            )
        })?;
        let excel_identity = self.excel_identity.as_ref().ok_or_else(|| {
            PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save helper rollback has no owned Excel identity",
            )
        })?;
        match self.runtime.execute_rollback(excel_identity, receipt) {
            Ok(()) => Ok(()),
            Err(error) => self.cleanup_after_saved_action_failure(error, "rollback"),
        }
    }

    pub(super) fn execute_finalize_for_request(
        &mut self,
        message_kind: MessageKind,
    ) -> PlatformResult<()> {
        if message_kind != MessageKind::FinalizeSaved {
            return Ok(());
        }
        let result = {
            let receipt = self.saved_receipt_for_rollback.as_ref().ok_or_else(|| {
                PlatformError::new(
                    ErrorCode::VerifyFailed,
                    "Excel save helper finalize has no validated saved receipt",
                )
            })?;
            let excel_identity = self.excel_identity.as_ref().ok_or_else(|| {
                PlatformError::new(
                    ErrorCode::VerifyFailed,
                    "Excel save helper finalize has no owned Excel identity",
                )
            })?;
            self.runtime.execute_finalize(excel_identity, receipt)
        };
        match result {
            Ok(()) => Ok(()),
            Err(error) => self.cleanup_after_saved_action_failure(error, "finalize"),
        }
    }

    fn cleanup_after_saved_action_failure(
        &mut self,
        error: PlatformError,
        action: &str,
    ) -> PlatformResult<()> {
        if self.runtime.take_cleanup_incident() {
            self.flags.insert(SessionFlags::CLEANUP_INCIDENT);
        }
        match self.runtime.cleanup_open() {
            Ok(()) => Err(error),
            Err(cleanup_error) => {
                self.flags.insert(SessionFlags::CLEANUP_INCIDENT);
                Err(PlatformError::new(
                    ErrorCode::Fatal,
                    format!("{error}; {action} cleanup also failed: {cleanup_error}"),
                ))
            }
        }
    }

    pub(super) fn publish_phases_with_cleanup(
        &mut self,
        phases: Vec<Phase>,
        binding: &JournalBinding<'_>,
        now_utc: u64,
        opened_writable: bool,
    ) -> PlatformResult<()> {
        let mut publish_error = None;
        for phase in phases {
            if let Err(error) = self.journal.publish(phase, binding, now_utc) {
                publish_error = Some(error);
                break;
            }
        }
        if let Some(error) = publish_error {
            if opened_writable && let Err(cleanup_error) = self.runtime.cleanup_open() {
                self.flags.insert(SessionFlags::CLEANUP_INCIDENT);
                return Err(PlatformError::new(
                    ErrorCode::Fatal,
                    format!("{error}; writable-open cleanup also failed: {cleanup_error}"),
                ));
            }
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn prepare_terminal_cleanup(&mut self, next_phase: Phase) -> PlatformResult<()> {
        if next_phase != Phase::Terminal {
            return Ok(());
        }
        match self.runtime.cleanup_open() {
            Ok(()) => Ok(()),
            Err(error) => {
                self.flags.insert(SessionFlags::CLEANUP_INCIDENT);
                Err(error)
            }
        }
    }

    pub(super) fn track_saved_receipt(
        &mut self,
        next_phase: Phase,
        receipt: Option<&ValidatedSaveReceipt>,
    ) {
        if next_phase == Phase::Saved {
            if let Some(receipt) = receipt {
                self.saved_receipt_for_rollback = Some(receipt.clone());
            }
        } else if matches!(next_phase, Phase::Closing | Phase::Terminal) {
            self.saved_receipt_for_rollback = None;
        }
    }

    /// Returns whether this session has committed the terminal phase.
    pub const fn is_terminal(&self) -> bool {
        matches!(self.phase, Phase::Terminal)
    }

    /// Returns whether a control-only clean shutdown closed this session.
    pub const fn is_control_closed(&self) -> bool {
        self.flags.contains(SessionFlags::CONTROL_CLOSED)
    }

    /// Takes the sticky cleanup incident flag and resets it to false.
    pub const fn take_cleanup_incident(&mut self) -> bool {
        self.flags.take(SessionFlags::CLEANUP_INCIDENT)
    }
}

#[cfg(test)]
/// Builds one validated receipt for the fixed 1x1 control fixture without side effects.
pub fn validated_save_receipt_for_test(
    request_id: &str,
    workbook_path: &str,
) -> PlatformResult<ValidatedSaveReceipt> {
    use super::payload::{
        ControlPayload, ExecuteScalarSavePayload, ScalarSaveSelector, ScalarSaveValue,
        ScalarSaveWorksheetSelector,
    };

    let raw = super::receipt_test_support::valid_save_receipt_json(request_id, workbook_path);
    let payload = ControlPayload::ExecuteScalarSave(ExecuteScalarSavePayload {
        workbook_path,
        selector: ScalarSaveSelector::A1 {
            worksheet: ScalarSaveWorksheetSelector::Name("Sheet1"),
            start_row: 1,
            start_column: 1,
            end_row: 1,
            end_column: 1,
        },
        scalar: ScalarSaveValue::Text("TASK-461"),
    });
    super::receipt::validate_optional_accepted_save_receipt_json(
        Some(&raw),
        request_id,
        &payload,
        workbook_path,
    )?
    .ok_or_else(|| {
        PlatformError::new(
            ErrorCode::VerifyFailed,
            "test save receipt unexpectedly produced no validated value",
        )
    })
}

#[cfg(test)]
#[path = "excel_save_helper_control_rollback_tests.rs"]
mod tests;
