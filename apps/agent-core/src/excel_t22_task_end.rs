//! Two-phase task-end closure types for the Excel T2.2 writable workflow.
//!
//! `begin_task_end` performs helper disposition after closing the gate; the caller
//! awaits the Host recovery sweep and then calls `finish_task_end`. This split lets
//! the async Host recovery coordinator remain outside the sync helper port while
//! preserving ADR-0121 D7's release-only-after-clean-recovery rule.

use assistant_protocol::ErrorCode;

use super::files::hash_existing_workbook;
use super::handlers::ExcelT22HelperPort;
use super::model::{ExcelT22Error, ExcelT22HelperPhase, fatal, target_not_found, verify_failed};
use super::registry::{SessionPhase, SessionRecord};

/// Runtime commit/verify disposition for one writable session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExcelT22TaskDisposition {
    /// Runtime verifies the task as committed and requires `finalize_saved`.
    Committed,
    /// Runtime rolls back or verification failed and requires `rollback`.
    Rollback,
    /// Task cancelled or ended before any saved receipt exists.
    CancelUnsaved,
}

/// One active task-end transaction awaiting the recovery sweep result.
#[derive(Debug)]
pub struct ExcelT22TaskEndTicket {
    pub(crate) registry_id: u64,
    pub(crate) ticket_id: u64,
    pub(crate) task_id: String,
    pub(crate) tool_bus_session_id: String,
    pub(crate) cleanup_error: Option<ExcelT22Error>,
}

impl ExcelT22TaskEndTicket {
    #[must_use]
    pub(crate) const fn new(
        registry_id: u64,
        ticket_id: u64,
        task_id: String,
        tool_bus_session_id: String,
        cleanup_error: Option<ExcelT22Error>,
    ) -> Self {
        Self {
            registry_id,
            ticket_id,
            task_id,
            tool_bus_session_id,
            cleanup_error,
        }
    }

    /// Returns the helper-disposition error observed before the recovery sweep, if any.
    #[must_use]
    pub const fn cleanup_error(&self) -> Option<&ExcelT22Error> {
        self.cleanup_error.as_ref()
    }
}

pub fn combine_task_end_error(
    helper_error: Option<ExcelT22Error>,
    recovery_error: Option<ExcelT22Error>,
) -> ExcelT22Error {
    match (helper_error, recovery_error) {
        (Some(helper), Some(recovery)) => ExcelT22Error::new(
            recovery.code(),
            format!("helper disposition failed: {helper}; recovery sweep failed: {recovery}"),
        ),
        (Some(helper), None) => helper,
        (None, Some(recovery)) => recovery,
        (None, None) => ExcelT22Error::new(
            assistant_protocol::ErrorCode::Fatal,
            "Excel task-end finished clean without an active transaction",
        ),
    }
}

pub fn cleanup_helper_for_task_end<H>(
    helper: &mut H,
    session: &SessionRecord,
    disposition: ExcelT22TaskDisposition,
) -> Result<(), ExcelT22Error>
where
    H: ExcelT22HelperPort,
{
    if session.rollback_completed {
        shutdown_closing_helper(helper)?;
        return if disposition == ExcelT22TaskDisposition::Committed {
            Err(verify_failed(
                "cannot commit an Excel scalar save after its helper rollback already completed",
            ))
        } else {
            Ok(())
        };
    }

    match session.phase {
        SessionPhase::Saved => cleanup_saved_helper(helper, session, disposition),
        SessionPhase::Writing | SessionPhase::Incident => {
            if session.save_attempted {
                if helper.phase().is_some() {
                    helper.terminate()?;
                }
                if helper.phase().is_some() {
                    return Err(fatal(
                        "Excel helper remained active after save-attempted termination",
                    ));
                }
                return Err(verify_failed(
                    "save was attempted without a validated saved receipt; recovery evidence retained",
                ));
            }
            cleanup_unsaved_helper(helper, disposition)
        }
    }
}

fn cleanup_saved_helper<H>(
    helper: &mut H,
    session: &SessionRecord,
    disposition: ExcelT22TaskDisposition,
) -> Result<(), ExcelT22Error>
where
    H: ExcelT22HelperPort,
{
    let _receipt = session
        .receipt
        .as_ref()
        .ok_or_else(|| fatal("Excel saved session is missing its validated helper receipt"))?;
    let disposition_result = execute_saved_disposition(helper, session, disposition);
    finish_saved_cleanup(helper, disposition_result)
}

fn execute_saved_disposition<H>(
    helper: &mut H,
    session: &SessionRecord,
    disposition: ExcelT22TaskDisposition,
) -> Result<(), ExcelT22Error>
where
    H: ExcelT22HelperPort,
{
    match disposition {
        ExcelT22TaskDisposition::Committed => {
            helper.finalize_saved(&session.workbook_path)?;
            let digest = hash_existing_workbook(&session.workbook_path)?;
            let expected = session
                .post_file_digest
                .as_ref()
                .ok_or_else(|| fatal("Excel saved session is missing its post-file digest"))?;
            if digest != *expected {
                return Err(verify_failed(
                    "finalize_saved target digest differs from the validated post digest",
                ));
            }
        }
        ExcelT22TaskDisposition::Rollback | ExcelT22TaskDisposition::CancelUnsaved => {
            let current = hash_existing_workbook(&session.workbook_path)?;
            let expected_post = session
                .post_file_digest
                .as_ref()
                .ok_or_else(|| fatal("Excel saved session is missing its post-file digest"))?;
            if current != *expected_post {
                return Err(verify_failed(
                    "current workbook file digest differs from the recorded post-save baseline; rollback blocked",
                ));
            }
            helper.rollback()?;
            let digest = hash_existing_workbook(&session.workbook_path)?;
            if digest != session.pre_file_digest {
                return Err(verify_failed(
                    "helper rollback did not restore the session pre-file digest",
                ));
            }
        }
    }
    Ok(())
}

fn finish_saved_cleanup<H>(
    helper: &mut H,
    disposition_result: Result<(), ExcelT22Error>,
) -> Result<(), ExcelT22Error>
where
    H: ExcelT22HelperPort,
{
    if disposition_result.is_ok() {
        return match helper.phase() {
            Some(ExcelT22HelperPhase::Closing) => shutdown_closing_helper(helper),
            Some(_) => {
                let cleanup = helper.terminate();
                Err(match cleanup {
                    Ok(()) if helper.phase().is_none() => fatal(
                        "Excel helper did not expose Closing phase after saved disposition; helper was terminated",
                    ),
                    Ok(()) => fatal(
                        "Excel helper remained active after invalid saved-disposition cleanup",
                    ),
                    Err(error) => fatal(format!(
                        "Excel helper did not expose Closing phase after saved disposition and termination failed: {error}"
                    )),
                })
            }
            None => Err(fatal(
                "Excel helper exited without exposing the required Closing phase",
            )),
        };
    }
    let primary = disposition_result
        .err()
        .unwrap_or_else(|| fatal("Excel saved disposition failed without an error"));
    match helper.phase() {
        Some(ExcelT22HelperPhase::Closing) => Err(match shutdown_closing_helper(helper) {
            Ok(()) => primary,
            Err(cleanup) => fatal(format!(
                "{primary}; helper shutdown after disposition failure also failed: {cleanup}"
            )),
        }),
        Some(_) => {
            if let Err(cleanup) = helper.terminate() {
                return Err(fatal(format!(
                    "{primary}; helper termination after disposition failure also failed: {cleanup}"
                )));
            }
            if helper.phase().is_some() {
                return Err(fatal(format!(
                    "{primary}; helper remained active after disposition-failure termination"
                )));
            }
            Err(primary)
        }
        None => Err(primary),
    }
}

fn cleanup_unsaved_helper<H>(
    helper: &mut H,
    disposition: ExcelT22TaskDisposition,
) -> Result<(), ExcelT22Error>
where
    H: ExcelT22HelperPort,
{
    let commit_error = if disposition == ExcelT22TaskDisposition::Committed {
        Some(verify_failed(
            "cannot commit an unsaved Excel writable session",
        ))
    } else {
        None
    };
    match helper.phase() {
        Some(ExcelT22HelperPhase::Writing) => {
            helper.close()?;
            shutdown_closing_helper(helper)?;
        }
        Some(ExcelT22HelperPhase::Open | ExcelT22HelperPhase::Closing) => {
            helper.shutdown()?;
            if helper.phase().is_some() {
                return Err(fatal("Excel helper remained active after unsaved shutdown"));
            }
        }
        Some(ExcelT22HelperPhase::Saved | ExcelT22HelperPhase::Terminal) => {
            if helper.phase().is_some() {
                helper.terminate()?;
            }
            return Err(verify_failed(
                "helper phase contradicts the Host unsaved session state",
            ));
        }
        None => {
            return Err(ExcelT22Error::new(
                ErrorCode::TargetUnresponsive,
                "Excel helper was already gone before unsaved task-end cleanup",
            ));
        }
    }
    commit_error.map_or(Ok(()), Err)
}

fn shutdown_closing_helper<H>(helper: &mut H) -> Result<(), ExcelT22Error>
where
    H: ExcelT22HelperPort,
{
    if helper.phase() != Some(ExcelT22HelperPhase::Closing) {
        return Err(target_not_found(
            "Excel helper is not in the closing phase required for task-end shutdown",
        ));
    }
    helper.shutdown()?;
    if helper.phase().is_some() {
        return Err(fatal("Excel helper remained active after closing shutdown"));
    }
    Ok(())
}
