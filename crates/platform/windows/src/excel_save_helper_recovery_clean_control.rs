//! Test-only cleanup of authenticated control-only early journals.
//!
//! Responsibilities:
//! - require explicit `control_closed` observation and complete helper exit;
//! - remove only one validated `starting` + `open` v2 journal pair;
//! - fail closed on foreign, later-phase, or partial cleanup.
//!
//! Boundaries:
//! - compiled only in tests; production recovery sweeps retain early journals
//!   when no authenticated clean-control evidence is supplied.

use std::fs;
use std::path::{Path, PathBuf};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::{
    MAX_REQUEST_ID_BYTES, ProcessIdentity, RecoveryHelperIdentity, RecoveryJournalFile,
    RecoveryPhase, RecoveryProcessState, load_recovery_journal_files, same_image_path,
    supervisor_invalid,
};

/// Complete identity that a clean control-only shutdown must match.
#[derive(Debug, Clone, Copy)]
pub struct CleanControlExpectation<'value> {
    pub start_request_id: &'value str,
    pub task_id: u64,
    pub session_id: u64,
    pub helper_identity: &'value ProcessIdentity,
    pub pipe_nonce: &'value str,
}

/// Observations required before early journal deletion is considered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CleanControlObservation {
    pub clean_response_observed: bool,
    pub helper_state: RecoveryProcessState,
}

/// Remove exactly two matching early journals after a validated clean close.
///
/// This test-only function performs one final identity and phase check over the
/// loaded files, removes only direct journal files, and verifies each path is
/// absent. It never deletes the root directory or recurses.
///
/// # Errors
/// Returns `ToolInvalidArgs` when the clean response is absent, the helper is
/// not fully exited, or any journal identity/shape drifts. Returns `Fatal` when
/// deletion is partial or a removed file remains observable.
pub fn cleanup_clean_control_journals(
    root: &Path,
    now_utc: u64,
    expectation: &CleanControlExpectation<'_>,
    observation: CleanControlObservation,
) -> PlatformResult<Vec<PathBuf>> {
    cleanup_clean_control_journals_with_remover(root, now_utc, expectation, observation, |path| {
        fs::remove_file(path)
    })
}

pub(super) fn cleanup_clean_control_journals_with_remover(
    root: &Path,
    now_utc: u64,
    expectation: &CleanControlExpectation<'_>,
    observation: CleanControlObservation,
    mut remove_file: impl FnMut(&Path) -> std::io::Result<()>,
) -> PlatformResult<Vec<PathBuf>> {
    validate_clean_control_observation(observation)?;
    validate_clean_control_expectation(expectation)?;
    let journals = load_recovery_journal_files(root, now_utc)?;
    validate_clean_control_journal_set(&journals, expectation)?;

    let mut removed = Vec::new();
    for journal in &journals {
        if let Err(error) = remove_file(&journal.path) {
            let remaining = remaining_journal_paths(&journals);
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                format!(
                    "clean-control journal cleanup was partial: removed={}; remaining={}; error={error}",
                    format_paths(&removed),
                    format_paths(&remaining)
                ),
            ));
        }
        removed.push(journal.path.clone());
    }

    let remaining = remaining_journal_paths(&journals);
    if !remaining.is_empty() {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "clean-control journal cleanup did not remove every verified file: removed={}; remaining={}",
                format_paths(&removed),
                format_paths(&remaining)
            ),
        ));
    }
    Ok(removed)
}

fn validate_clean_control_observation(observation: CleanControlObservation) -> PlatformResult<()> {
    if !observation.clean_response_observed {
        return Err(supervisor_invalid(
            "clean-control journal cleanup requires an observed control_closed response",
        ));
    }
    if observation.helper_state != RecoveryProcessState::Missing {
        return Err(supervisor_invalid(
            "clean-control journal cleanup requires a fully exited helper identity",
        ));
    }
    Ok(())
}

fn validate_clean_control_expectation(
    expectation: &CleanControlExpectation<'_>,
) -> PlatformResult<()> {
    if expectation.start_request_id.is_empty()
        || expectation.start_request_id.len() > MAX_REQUEST_ID_BYTES
        || !expectation
            .start_request_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(supervisor_invalid(
            "clean-control start request id is invalid",
        ));
    }
    if expectation.task_id == 0 || expectation.session_id == 0 {
        return Err(supervisor_invalid(
            "clean-control task and session ids must be non-zero",
        ));
    }
    RecoveryHelperIdentity {
        process: expectation.helper_identity.clone(),
        pipe_nonce: expectation.pipe_nonce.to_owned(),
    }
    .validate()
}

fn validate_clean_control_journal_set(
    journals: &[RecoveryJournalFile],
    expectation: &CleanControlExpectation<'_>,
) -> PlatformResult<()> {
    let starting_count = journals
        .iter()
        .filter(|record| record.journal.phase == RecoveryPhase::Starting)
        .count();
    let open_count = journals
        .iter()
        .filter(|record| record.journal.phase == RecoveryPhase::Open)
        .count();
    if journals.len() != 2 || starting_count != 1 || open_count != 1 {
        return Err(supervisor_invalid(
            "clean-control cleanup requires exactly one starting and one open journal",
        ));
    }

    for record in journals {
        let journal = &record.journal;
        if journal.request_id != expectation.start_request_id {
            return Err(supervisor_invalid(
                "clean-control journal request id does not match the observed session",
            ));
        }
        if journal.task_id != expectation.task_id || journal.session_id != expectation.session_id {
            return Err(supervisor_invalid(
                "clean-control journal task or session id does not match the observed session",
            ));
        }
        if journal.helper_identity.pipe_nonce != expectation.pipe_nonce {
            return Err(supervisor_invalid(
                "clean-control journal helper pipe nonce does not match the observed session",
            ));
        }
        if journal.helper_identity.process.process_id != expectation.helper_identity.process_id
            || journal.helper_identity.process.start_time_100ns
                != expectation.helper_identity.start_time_100ns
            || !same_image_path(
                &journal.helper_identity.process.executable_path,
                &expectation.helper_identity.executable_path,
            )
        {
            return Err(supervisor_invalid(
                "clean-control journal helper identity does not match the observed session",
            ));
        }
        if journal.excel_identity.is_some()
            || !matches!(journal.phase, RecoveryPhase::Starting | RecoveryPhase::Open)
        {
            return Err(supervisor_invalid(
                "clean-control cleanup only permits early journals with null Excel identity",
            ));
        }
    }
    Ok(())
}

fn remaining_journal_paths(journals: &[RecoveryJournalFile]) -> Vec<PathBuf> {
    journals
        .iter()
        .filter(|record| record.path.exists())
        .map(|record| record.path.clone())
        .collect()
}

fn format_paths(paths: &[PathBuf]) -> String {
    if paths.is_empty() {
        return "[]".to_owned();
    }
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}
