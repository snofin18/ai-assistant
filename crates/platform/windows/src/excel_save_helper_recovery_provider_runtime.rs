//! Windows recovery orchestration, journal proof gating, and bounded cleanup.
//!
//! Responsibilities:
//! - load and revalidate v2 journal families before destructive actions;
//! - wait for helper exit and terminate only identity-matched Excel trees;
//! - check D8 cleanup proof before deleting journals;
//! - report typed retained/partial-cleanup outcomes.
//!
//! Boundaries:
//! - never deletes or restores shadow files;
//! - never opens Excel/COM, resolves a bare PID, or schedules Host work.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use assistant_platform_api::{
    ErrorCode, PlatformError, PlatformResult, RecoveryAction as PublicRecoveryAction,
    RecoveryIssue, RecoveryJournalPhase, RecoveryJournalReceipt, RecoveryMode, RecoveryReceipt,
    RecoveryRequest,
};

use crate::excel_process::ensure_local_drive;
use crate::excel_save_helper_recovery_identity::{ProcessIdentity, recovery_io_error};
use crate::excel_save_helper_recovery_runtime::{
    RecoveryAction, RecoveryPhase, RecoveryProcessState, decide_recovery_action,
};

#[path = "excel_save_helper_recovery_provider_family.rs"]
mod family;
#[path = "excel_save_helper_recovery_provider_matrix.rs"]
mod matrix;
#[path = "excel_save_helper_recovery_provider_operations.rs"]
mod operations;

pub(super) use family::{JournalFamily, build_families};
pub(super) use operations::{RecoveryOperations, WindowsRecoveryOperations};

const MAX_RECOVERY_TIMEOUT_MS: u64 = 30_000;
const RECOVERY_POLL_INTERVAL: Duration = Duration::from_millis(20);
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

struct RecoveryOutcome {
    receipt: RecoveryJournalReceipt,
    issue: Option<RecoveryIssue>,
}

pub(super) fn sweep_with_operations(
    request: &RecoveryRequest,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
) -> PlatformResult<RecoveryReceipt> {
    validate_request_timeout(request)?;
    let journal_root = canonicalize_recovery_root(request.journal_root())?;
    let files = operations.load_journals(&journal_root, now_utc)?;
    let families = build_families(files)?;
    let selected = select_families(families, request.mode())?;
    if selected.len() > request.max_journal_families() {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "recovery family count {} exceeds request limit {}",
                selected.len(),
                request.max_journal_families()
            ),
        ));
    }

    let timeout = Duration::from_millis(request.timeout().millis());
    let deadline = Instant::now() + timeout;
    let mut receipts = Vec::new();
    let mut issues = Vec::new();
    let mut destructive_work_allowed = true;
    for family in &selected {
        let outcome = if destructive_work_allowed {
            recover_family(family, operations, now_utc, deadline)?
        } else {
            skipped_family(family)?
        };
        if outcome.issue.is_some() {
            destructive_work_allowed = false;
        }
        receipts.push(outcome.receipt);
        if let Some(issue) = outcome.issue {
            issues.push(issue);
        }
    }
    RecoveryReceipt::new(receipts, issues)
}

fn recover_family(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
    deadline: Instant,
) -> PlatformResult<RecoveryOutcome> {
    let phase = public_phase(family.phase);
    let helper_state = match wait_for_helper_exit(&family.helper_identity, operations, deadline) {
        Ok(state) => state,
        Err(error) => return retained_outcome(family, phase, error),
    };
    let excel_state = match family.excel_identity.as_ref() {
        Some(identity) => match operations.observe_process(identity) {
            Ok(state) => Some(state),
            Err(error) => return retained_outcome(family, phase, error),
        },
        None => None,
    };
    match decide_recovery_action(helper_state, excel_state) {
        RecoveryAction::WaitForHelper => retained_issue_outcome(
            family,
            phase,
            PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "Excel recovery helper remained live until the sweep deadline",
            ),
        ),
        RecoveryAction::Incident => {
            let error = incident_error(helper_state, excel_state);
            retained_issue_outcome(family, phase, error)
        }
        RecoveryAction::CheckJournalProof => {
            finish_converged_family(family, phase, false, operations, now_utc)
        }
        RecoveryAction::TerminateExcel => {
            terminate_and_finish(family, operations, now_utc, deadline)
        }
    }
}

fn finish_converged_family(
    family: &JournalFamily,
    phase: RecoveryJournalPhase,
    terminated: bool,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
) -> PlatformResult<RecoveryOutcome> {
    if let Err(error) = revalidate_family(family, operations, now_utc) {
        return retained_outcome_with_termination(family, phase, terminated, error);
    }
    if let Err(error) = matrix::verify_journal_cleanup_proof(family, operations) {
        return retained_outcome_with_termination(family, phase, terminated, error);
    }
    let action = if terminated {
        PublicRecoveryAction::TerminatedProcessTree
    } else {
        PublicRecoveryAction::RemovedJournal
    };
    finish_journal_removal(family, phase, action, terminated, operations, now_utc)
}

fn terminate_and_finish(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
    deadline: Instant,
) -> PlatformResult<RecoveryOutcome> {
    let phase = public_phase(family.phase);
    if let Err(error) = revalidate_family(family, operations, now_utc) {
        return retained_outcome(family, phase, error);
    }
    let helper_recheck = match operations.observe_process(&family.helper_identity) {
        Ok(state) => state,
        Err(error) => return retained_outcome(family, phase, error),
    };
    if helper_recheck != RecoveryProcessState::Missing {
        return retained_outcome(
            family,
            phase,
            recovery_verify_error("helper identity changed before Excel termination"),
        );
    }
    let Some(excel_identity) = family.excel_identity.as_ref() else {
        return retained_outcome(
            family,
            phase,
            PlatformError::new(
                ErrorCode::Fatal,
                "recovery termination decision lost its Excel identity",
            ),
        );
    };
    let excel_recheck = match operations.observe_process(excel_identity) {
        Ok(state) => state,
        Err(error) => return retained_outcome(family, phase, error),
    };
    if excel_recheck != RecoveryProcessState::Matching {
        return retained_outcome(
            family,
            phase,
            recovery_verify_error("Excel identity changed before recovery termination"),
        );
    }
    let timeout = deadline.saturating_duration_since(Instant::now());
    if timeout.is_zero() {
        return retained_outcome(
            family,
            phase,
            PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "recovery deadline expired before Excel termination",
            ),
        );
    }
    if let Err(error) = operations.terminate_excel_tree(excel_identity, timeout) {
        return retained_outcome(family, phase, error);
    }
    let post_termination = match operations.observe_process(excel_identity) {
        Ok(state) => state,
        Err(error) => return retained_outcome(family, phase, error),
    };
    if post_termination != RecoveryProcessState::Missing {
        return retained_outcome(
            family,
            phase,
            PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "Excel identity remained live after verified process-tree termination",
            ),
        );
    }
    finish_converged_family(family, phase, true, operations, now_utc)
}

fn wait_for_helper_exit(
    identity: &ProcessIdentity,
    operations: &dyn RecoveryOperations,
    deadline: Instant,
) -> PlatformResult<RecoveryProcessState> {
    loop {
        let state = operations.observe_process(identity)?;
        if state != RecoveryProcessState::Matching || Instant::now() >= deadline {
            return Ok(state);
        }
        std::thread::sleep(RECOVERY_POLL_INTERVAL);
    }
}

fn revalidate_family(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
) -> PlatformResult<()> {
    for file in &family.files {
        operations.revalidate_journal(file, now_utc)?;
    }
    Ok(())
}

fn finish_journal_removal(
    family: &JournalFamily,
    phase: RecoveryJournalPhase,
    action: PublicRecoveryAction,
    identity_matched: bool,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
) -> PlatformResult<RecoveryOutcome> {
    let mut removed = 0_usize;
    for file in &family.files {
        if let Err(error) = operations.remove_journal(file, now_utc) {
            let remaining = family.files.len().saturating_sub(removed);
            let failure_action = if action == PublicRecoveryAction::TerminatedProcessTree {
                PublicRecoveryAction::TerminatedProcessTree
            } else {
                PublicRecoveryAction::RetainedJournal
            };
            return Ok(RecoveryOutcome {
                receipt: RecoveryJournalReceipt::new(
                    family.journal_id(),
                    phase,
                    identity_matched,
                    failure_action,
                    remaining,
                )?,
                issue: Some(RecoveryIssue::new(phase, true, error)),
            });
        }
        removed = removed.saturating_add(1);
    }
    Ok(RecoveryOutcome {
        receipt: RecoveryJournalReceipt::new(
            family.journal_id(),
            phase,
            identity_matched,
            action,
            0,
        )?,
        issue: None,
    })
}

fn retained_outcome(
    family: &JournalFamily,
    phase: RecoveryJournalPhase,
    error: PlatformError,
) -> PlatformResult<RecoveryOutcome> {
    retained_issue_outcome(family, phase, error)
}

fn retained_outcome_with_termination(
    family: &JournalFamily,
    phase: RecoveryJournalPhase,
    terminated: bool,
    error: PlatformError,
) -> PlatformResult<RecoveryOutcome> {
    if !terminated {
        return retained_issue_outcome(family, phase, error);
    }
    Ok(RecoveryOutcome {
        receipt: RecoveryJournalReceipt::new(
            family.journal_id(),
            phase,
            true,
            PublicRecoveryAction::TerminatedProcessTree,
            family.files.len(),
        )?,
        issue: Some(RecoveryIssue::new(phase, true, error)),
    })
}

fn retained_issue_outcome(
    family: &JournalFamily,
    phase: RecoveryJournalPhase,
    error: PlatformError,
) -> PlatformResult<RecoveryOutcome> {
    Ok(RecoveryOutcome {
        receipt: RecoveryJournalReceipt::new(
            family.journal_id(),
            phase,
            false,
            PublicRecoveryAction::RetainedJournal,
            family.files.len(),
        )?,
        issue: Some(RecoveryIssue::new(phase, true, error)),
    })
}

fn skipped_family(family: &JournalFamily) -> PlatformResult<RecoveryOutcome> {
    let phase = public_phase(family.phase);
    Ok(RecoveryOutcome {
        receipt: RecoveryJournalReceipt::new(
            family.journal_id(),
            phase,
            false,
            PublicRecoveryAction::RetainedJournal,
            family.files.len(),
        )?,
        issue: Some(RecoveryIssue::new(
            phase,
            true,
            PlatformError::new(
                ErrorCode::Fatal,
                "recovery family was retained after an earlier incident",
            ),
        )),
    })
}

fn select_families(
    families: Vec<JournalFamily>,
    mode: &RecoveryMode,
) -> PlatformResult<Vec<JournalFamily>> {
    match mode {
        RecoveryMode::Startup => Ok(families),
        RecoveryMode::TaskEnd {
            task_id,
            session_id,
        } => {
            let task_id = parse_canonical_identifier("task_id", task_id)?;
            let session_id = parse_canonical_identifier("session_id", session_id)?;
            Ok(families
                .into_iter()
                .filter(|family| family.matches(task_id, session_id))
                .collect())
        }
        _ => Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            "unsupported recovery mode for the Windows provider",
        )),
    }
}

fn parse_canonical_identifier(field: &str, value: &str) -> PlatformResult<u64> {
    let parsed = value.parse::<u64>().map_err(|error| {
        PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            format!("recovery {field} must be an unsigned integer: {error}"),
        )
    })?;
    if parsed.to_string() != value {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            format!("recovery {field} must use canonical unsigned integer form"),
        ));
    }
    if parsed == 0 {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            format!("recovery {field} must be non-zero"),
        ));
    }
    Ok(parsed)
}

fn validate_request_timeout(request: &RecoveryRequest) -> PlatformResult<()> {
    if request.timeout().millis() > MAX_RECOVERY_TIMEOUT_MS {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            format!("recovery timeout exceeds {MAX_RECOVERY_TIMEOUT_MS} ms"),
        ));
    }
    Ok(())
}

fn canonicalize_recovery_root(root: &Path) -> PlatformResult<PathBuf> {
    let input_metadata = fs::symlink_metadata(root)
        .map_err(|error| recovery_io_error("inspect recovery journal root", root, &error))?;
    if is_reparse_metadata(&input_metadata) {
        return Err(recovery_verify_error(
            "recovery journal root must not be a reparse point",
        ));
    }
    let canonical = fs::canonicalize(root)
        .map_err(|error| recovery_io_error("canonicalize recovery journal root", root, &error))?;
    if !canonical.is_dir() {
        return Err(recovery_verify_error(
            "recovery journal root must identify a directory",
        ));
    }
    let metadata = fs::symlink_metadata(&canonical)
        .map_err(|error| recovery_io_error("inspect recovery journal root", &canonical, &error))?;
    if is_reparse_metadata(&metadata) {
        return Err(recovery_verify_error(
            "recovery journal root must not be a reparse point",
        ));
    }
    let canonical_text = canonical.to_string_lossy();
    if canonical_text.starts_with(r"\\?\UNC\") {
        return Err(recovery_verify_error(
            "recovery journal root must be local, not a UNC share",
        ));
    }
    let canonical = canonical_text
        .strip_prefix(r"\\?\")
        .map_or_else(|| canonical.clone(), PathBuf::from);
    ensure_local_drive(&canonical)?;
    Ok(canonical)
}

fn is_reparse_metadata(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn normalize_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\")
        .unwrap_or(&text)
        .replace('/', "\\")
        .to_ascii_lowercase()
}

fn map_journal_input_error(error: PlatformError) -> PlatformError {
    if error.code() == ErrorCode::ToolInvalidArgs {
        recovery_verify_error(error.message().to_owned())
    } else {
        error
    }
}

fn incident_error(
    helper: RecoveryProcessState,
    excel: Option<RecoveryProcessState>,
) -> PlatformError {
    if matches!(helper, RecoveryProcessState::AccessDenied)
        || matches!(excel, Some(RecoveryProcessState::AccessDenied))
    {
        return PlatformError::new(
            ErrorCode::PlatformPermission,
            "recovery process observation was access denied",
        );
    }
    if matches!(helper, RecoveryProcessState::IdentityMismatch)
        || matches!(excel, Some(RecoveryProcessState::IdentityMismatch))
    {
        return recovery_verify_error("recovery process identity did not match its journal");
    }
    PlatformError::new(
        ErrorCode::TargetUnresponsive,
        "recovery could not confirm both helper and Excel absence",
    )
}

pub(super) fn recovery_verify_error(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::VerifyFailed, message)
}

pub(super) fn unix_time_seconds() -> PlatformResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("recovery system clock is before the Unix epoch: {error}"),
            )
        })
}

const fn phase_rank(phase: RecoveryPhase) -> u8 {
    match phase {
        RecoveryPhase::Starting => 0,
        RecoveryPhase::Open => 1,
        RecoveryPhase::Writing => 2,
        RecoveryPhase::Saved => 3,
        RecoveryPhase::Closing => 4,
        RecoveryPhase::Terminal => 5,
    }
}

const fn public_phase(phase: RecoveryPhase) -> RecoveryJournalPhase {
    match phase {
        RecoveryPhase::Starting => RecoveryJournalPhase::Starting,
        RecoveryPhase::Open => RecoveryJournalPhase::Open,
        RecoveryPhase::Writing => RecoveryJournalPhase::Writing,
        RecoveryPhase::Saved => RecoveryJournalPhase::Saved,
        RecoveryPhase::Closing => RecoveryJournalPhase::Closing,
        RecoveryPhase::Terminal => RecoveryJournalPhase::Terminal,
    }
}

#[cfg(test)]
#[path = "excel_save_helper_recovery_provider_tests.rs"]
mod tests;
