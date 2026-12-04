//! Bounded recovery-journal parsing and decisions for the Excel helper supervisor.
//!
//! This module is test-only and never terminates a process itself. It accepts
//! complete helper/Excel observations and returns a fail-closed action for the
//! Host to execute after identity revalidation.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf, Prefix};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::cdp::{JsonValue, encode, object, parse, string, unsigned};

use super::{ProcessIdentity, same_image_path, supervisor_invalid, supervisor_path_io_error};

const RECOVERY_SCHEMA_VERSION: u16 = 1;
const MAX_REQUEST_ID_BYTES: usize = 64;
const MAX_PIPE_NONCE_BYTES: usize = 128;
const MAX_EXECUTABLE_PATH_BYTES: usize = 32_768;
const MAX_RESULT_SUMMARY_BYTES: usize = 256;
const MAX_RECOVERY_JOURNAL_BYTES: usize = 131_072;
const MAX_RECOVERY_JOURNALS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecoveryPhase {
    Starting,
    Open,
    Writing,
    Saved,
    Closing,
    Terminal,
}

impl RecoveryPhase {
    fn parse(raw: &str) -> PlatformResult<Self> {
        match raw {
            "starting" => Ok(Self::Starting),
            "open" => Ok(Self::Open),
            "writing" => Ok(Self::Writing),
            "saved" => Ok(Self::Saved),
            "closing" => Ok(Self::Closing),
            "terminal" => Ok(Self::Terminal),
            _ => Err(supervisor_invalid(format!(
                "unknown Excel save helper recovery phase: {raw}"
            ))),
        }
    }

    const fn allows_missing_excel_identity(self) -> bool {
        matches!(self, Self::Starting | Self::Open)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RecoveryHelperIdentity {
    process: ProcessIdentity,
    pipe_nonce: String,
}

impl RecoveryHelperIdentity {
    fn validate(&self) -> PlatformResult<()> {
        self.process.validate("helper")?;
        if self.pipe_nonce.is_empty()
            || self.pipe_nonce.len() > MAX_PIPE_NONCE_BYTES
            || !self
                .pipe_nonce
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(supervisor_invalid(
                "recovery journal helper pipe nonce is invalid",
            ));
        }
        Ok(())
    }
}

/// Bounded recovery journal read from helper-owned durable storage.
///
/// Validation checks exact schema version, request/task/session ids, the
/// phase-specific Excel identity rule, workbook path shape, and deadline.
/// Parsing and validation have no side effects and are idempotent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RecoveryJournal {
    request_id: String,
    task_id: u64,
    session_id: u64,
    helper_identity: RecoveryHelperIdentity,
    excel_identity: Option<ProcessIdentity>,
    workbook_path: String,
    phase: RecoveryPhase,
    created_at_utc: u64,
    deadline_utc: u64,
    result_summary: String,
}

impl RecoveryJournal {
    fn validate(&self, now_utc: u64) -> PlatformResult<()> {
        if self.request_id.is_empty()
            || self.request_id.len() > MAX_REQUEST_ID_BYTES
            || !self
                .request_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(supervisor_invalid("recovery journal request id is invalid"));
        }
        if self.task_id == 0 || self.session_id == 0 {
            return Err(supervisor_invalid(
                "recovery journal task and session ids must be non-zero",
            ));
        }
        self.helper_identity.validate()?;
        match (
            &self.excel_identity,
            self.phase.allows_missing_excel_identity(),
        ) {
            (Some(identity), _) => identity.validate("Excel")?,
            (None, true) => {}
            (None, false) => {
                return Err(supervisor_invalid(
                    "recovery journal Excel identity is required for this phase",
                ));
            }
        }
        if !is_valid_local_workbook_path(&self.workbook_path)
            || !Path::new(&self.workbook_path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx"))
        {
            return Err(supervisor_invalid(
                "recovery journal workbook path is not an absolute .xlsx path",
            ));
        }
        if self.created_at_utc >= self.deadline_utc || now_utc >= self.deadline_utc {
            return Err(supervisor_invalid("recovery journal deadline has expired"));
        }
        if self.result_summary.len() > MAX_RESULT_SUMMARY_BYTES {
            return Err(supervisor_invalid(
                "recovery journal result summary exceeds its bound",
            ));
        }
        Ok(())
    }
}

/// Identity-safe observation state for one recovery process.
///
/// `AccessDenied` is distinct from `IdentityMismatch` so the supervisor can
/// return an incident without attempting termination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryProcessState {
    Missing,
    Matching,
    IdentityMismatch,
    AccessDenied,
}

/// Compare an observed process with its journal identity.
///
/// This pure function has no side effects and is idempotent.
pub fn classify_process_identity(
    expected: &ProcessIdentity,
    observed: Option<&ProcessIdentity>,
) -> RecoveryProcessState {
    match observed {
        None => RecoveryProcessState::Missing,
        Some(observed)
            if observed.start_time_100ns == expected.start_time_100ns
                && same_image_path(&observed.executable_path, &expected.executable_path) =>
        {
            RecoveryProcessState::Matching
        }
        Some(_) => RecoveryProcessState::IdentityMismatch,
    }
}

/// Safe recovery decision derived from helper and Excel observations.
///
/// Decisions never mean that a process was already terminated; the caller
/// performs the action after identity revalidation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryAction {
    WaitForHelper,
    TerminateExcel,
    RemoveJournal,
    Incident,
}

/// One parsed recovery journal together with its verified source path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RecoveryJournalFile {
    pub(super) path: PathBuf,
    pub(super) journal: RecoveryJournal,
}

/// Complete identity that a clean control-only shutdown must match.
#[derive(Debug, Clone, Copy)]
pub(super) struct CleanControlExpectation<'value> {
    pub(super) start_request_id: &'value str,
    pub(super) task_id: u64,
    pub(super) session_id: u64,
    pub(super) helper_identity: &'value ProcessIdentity,
    pub(super) pipe_nonce: &'value str,
}

/// Observations required before early journal deletion is considered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CleanControlObservation {
    pub(super) clean_response_observed: bool,
    pub(super) helper_state: RecoveryProcessState,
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
pub(super) fn cleanup_clean_control_journals(
    root: &Path,
    now_utc: u64,
    expectation: &CleanControlExpectation<'_>,
    observation: CleanControlObservation,
) -> PlatformResult<Vec<PathBuf>> {
    cleanup_clean_control_journals_with_remover(root, now_utc, expectation, observation, |path| {
        fs::remove_file(path)
    })
}

fn cleanup_clean_control_journals_with_remover(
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

/// Decide a fail-closed recovery action from helper and Excel observations.
///
/// The pure function has no side effects and is idempotent. A live helper
/// always prevents Excel cleanup.
pub const fn decide_recovery_action(
    helper: RecoveryProcessState,
    excel: Option<RecoveryProcessState>,
) -> RecoveryAction {
    match (helper, excel) {
        (
            RecoveryProcessState::Matching,
            None | Some(RecoveryProcessState::Matching | RecoveryProcessState::Missing),
        ) => RecoveryAction::WaitForHelper,
        (RecoveryProcessState::Missing, None) => RecoveryAction::Incident,
        (RecoveryProcessState::Missing, Some(RecoveryProcessState::Matching)) => {
            RecoveryAction::TerminateExcel
        }
        (RecoveryProcessState::Missing, Some(RecoveryProcessState::Missing)) => {
            RecoveryAction::RemoveJournal
        }
        (
            RecoveryProcessState::Missing | RecoveryProcessState::Matching,
            Some(RecoveryProcessState::IdentityMismatch | RecoveryProcessState::AccessDenied),
        )
        | (RecoveryProcessState::IdentityMismatch | RecoveryProcessState::AccessDenied, _) => {
            RecoveryAction::Incident
        }
    }
}

/// Parse and validate one exact-field recovery journal.
///
/// Parsing rejects duplicate JSON keys through the shared bounded parser and
/// validates all identity, path, phase, and deadline fields before returning.
/// The call is read-only and idempotent.
///
/// # Errors
/// Returns `ToolInvalidArgs` for malformed, expired, or drifted journal input.
pub(super) fn parse_recovery_journal(
    input: &[u8],
    now_utc: u64,
) -> PlatformResult<RecoveryJournal> {
    validate_recovery_input(input)?;
    let value = parse(input)?;
    let fields = exact_object(
        &value,
        &[
            "schema_version",
            "request_id",
            "task_id",
            "session_id",
            "helper_identity",
            "excel_identity",
            "workbook_path",
            "phase",
            "created_at_utc",
            "deadline_utc",
            "result_summary",
        ],
        "Excel save helper recovery journal",
    )?;
    validate_recovery_schema(fields)?;
    let journal = recovery_journal_from_fields(fields)?;
    journal.validate(now_utc)?;
    Ok(journal)
}

fn validate_recovery_input(input: &[u8]) -> PlatformResult<()> {
    if input.is_empty() || input.len() > MAX_RECOVERY_JOURNAL_BYTES {
        return Err(supervisor_invalid(
            "recovery journal is empty or exceeds its bound",
        ));
    }
    Ok(())
}

fn validate_recovery_schema(fields: &BTreeMap<String, JsonValue>) -> PlatformResult<()> {
    let schema_version = u16::try_from(required_u64(fields, "schema_version")?)
        .map_err(|_| supervisor_invalid("recovery journal schema version exceeds u16"))?;
    if schema_version != RECOVERY_SCHEMA_VERSION {
        return Err(supervisor_invalid(
            "recovery journal schema version does not match",
        ));
    }
    Ok(())
}

fn recovery_journal_from_fields(
    fields: &BTreeMap<String, JsonValue>,
) -> PlatformResult<RecoveryJournal> {
    Ok(RecoveryJournal {
        request_id: required_string(fields, "request_id")?.to_owned(),
        task_id: required_u64(fields, "task_id")?,
        session_id: required_u64(fields, "session_id")?,
        helper_identity: parse_recovery_helper_identity(required_value(
            fields,
            "helper_identity",
        )?)?,
        excel_identity: parse_optional_process_identity(required_value(fields, "excel_identity")?)?,
        workbook_path: required_string(fields, "workbook_path")?.to_owned(),
        phase: RecoveryPhase::parse(required_string(fields, "phase")?)?,
        created_at_utc: required_u64(fields, "created_at_utc")?,
        deadline_utc: required_u64(fields, "deadline_utc")?,
        result_summary: required_string(fields, "result_summary")?.to_owned(),
    })
}

/// Load at most eight bounded recovery journals from one absolute root.
///
/// The call is read-only and idempotent for unchanged files.
///
/// # Errors
/// Returns `Fatal` above the file-count bound or for filesystem failures;
/// malformed journal content propagates `parse_recovery_journal` errors.
pub(super) fn load_recovery_journal_files(
    root: &Path,
    now_utc: u64,
) -> PlatformResult<Vec<RecoveryJournalFile>> {
    if !root.is_absolute() || !root.is_dir() {
        return Err(supervisor_invalid(
            "recovery journal root must be an absolute directory",
        ));
    }
    let entries = fs::read_dir(root)
        .map_err(|error| supervisor_path_io_error("read recovery journal root", root, &error))?;
    let mut journals = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            supervisor_path_io_error("read recovery journal entry", root, &error)
        })?;
        if journals.len() >= MAX_RECOVERY_JOURNALS {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "recovery journal count exceeds its fixed bound",
            ));
        }
        let path = entry.path();
        let metadata = fs::metadata(&path)
            .map_err(|error| supervisor_path_io_error("inspect recovery journal", &path, &error))?;
        if !metadata.is_file() || metadata.len() > MAX_RECOVERY_JOURNAL_BYTES as u64 {
            return Err(supervisor_invalid(format!(
                "recovery journal is not a regular bounded file: {}",
                path.display()
            )));
        }
        let content = fs::read(&path)
            .map_err(|error| supervisor_path_io_error("read recovery journal", &path, &error))?;
        journals.push(RecoveryJournalFile {
            path,
            journal: parse_recovery_journal(&content, now_utc)?,
        });
    }
    Ok(journals)
}

fn parse_process_identity(value: &JsonValue, context: &str) -> PlatformResult<ProcessIdentity> {
    let fields = exact_object(
        value,
        &["process_id", "start_time_100ns", "executable_path"],
        &format!("{context} identity"),
    )?;
    let identity = ProcessIdentity {
        process_id: u32::try_from(required_u64(fields, "process_id")?)
            .map_err(|_| supervisor_invalid(format!("{context} process id exceeds u32")))?,
        start_time_100ns: required_u64(fields, "start_time_100ns")?,
        executable_path: required_string(fields, "executable_path")?.to_owned(),
    };
    identity.validate(context)?;
    Ok(identity)
}

fn parse_recovery_helper_identity(value: &JsonValue) -> PlatformResult<RecoveryHelperIdentity> {
    let fields = exact_object(
        value,
        &[
            "process_id",
            "start_time_100ns",
            "executable_path",
            "pipe_nonce",
        ],
        "helper identity",
    )?;
    let identity = RecoveryHelperIdentity {
        process: ProcessIdentity {
            process_id: u32::try_from(required_u64(fields, "process_id")?)
                .map_err(|_| supervisor_invalid("helper process id exceeds u32"))?,
            start_time_100ns: required_u64(fields, "start_time_100ns")?,
            executable_path: required_string(fields, "executable_path")?.to_owned(),
        },
        pipe_nonce: required_string(fields, "pipe_nonce")?.to_owned(),
    };
    identity.validate()?;
    Ok(identity)
}

fn parse_optional_process_identity(value: &JsonValue) -> PlatformResult<Option<ProcessIdentity>> {
    if matches!(value, JsonValue::Null) {
        Ok(None)
    } else {
        parse_process_identity(value, "Excel").map(Some)
    }
}

fn exact_object<'value>(
    value: &'value JsonValue,
    expected: &[&str],
    context: &str,
) -> PlatformResult<&'value BTreeMap<String, JsonValue>> {
    let fields = value
        .as_object()
        .ok_or_else(|| supervisor_invalid(format!("{context} must be a JSON object")))?;
    if fields.len() != expected.len() || expected.iter().any(|field| !fields.contains_key(*field)) {
        return Err(supervisor_invalid(format!(
            "{context} does not match its exact field set"
        )));
    }
    Ok(fields)
}

fn required_value<'value>(
    fields: &'value BTreeMap<String, JsonValue>,
    field: &str,
) -> PlatformResult<&'value JsonValue> {
    fields
        .get(field)
        .ok_or_else(|| supervisor_invalid(format!("missing recovery journal field: {field}")))
}

fn required_string<'value>(
    fields: &'value BTreeMap<String, JsonValue>,
    field: &str,
) -> PlatformResult<&'value str> {
    required_value(fields, field)?.as_str().ok_or_else(|| {
        supervisor_invalid(format!("recovery journal field is not a string: {field}"))
    })
}

fn required_u64(fields: &BTreeMap<String, JsonValue>, field: &str) -> PlatformResult<u64> {
    required_value(fields, field)?.as_u64().ok_or_else(|| {
        supervisor_invalid(format!(
            "recovery journal field is not an unsigned integer: {field}"
        ))
    })
}

fn is_valid_absolute_path(path: &str, maximum_bytes: usize) -> bool {
    !path.is_empty()
        && path.len() <= maximum_bytes
        && !path.contains('\0')
        && Path::new(path).is_absolute()
}

fn is_valid_local_workbook_path(path: &str) -> bool {
    is_valid_absolute_path(path, MAX_EXECUTABLE_PATH_BYTES)
        && matches!(
            Path::new(path).components().next(),
            Some(Component::Prefix(prefix))
                if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        )
}

fn encode_recovery_journal_for_tests(journal: &RecoveryJournal) -> String {
    encode(&object([
        (
            "schema_version",
            unsigned(u64::from(RECOVERY_SCHEMA_VERSION)),
        ),
        ("request_id", string(journal.request_id.clone())),
        ("task_id", unsigned(journal.task_id)),
        ("session_id", unsigned(journal.session_id)),
        (
            "helper_identity",
            encode_recovery_helper_identity(&journal.helper_identity),
        ),
        (
            "excel_identity",
            journal
                .excel_identity
                .as_ref()
                .map_or(JsonValue::Null, encode_process_identity),
        ),
        ("workbook_path", string(journal.workbook_path.clone())),
        ("phase", string(recovery_phase_name(journal.phase))),
        ("created_at_utc", unsigned(journal.created_at_utc)),
        ("deadline_utc", unsigned(journal.deadline_utc)),
        ("result_summary", string(journal.result_summary.clone())),
    ]))
}

fn encode_recovery_helper_identity(identity: &RecoveryHelperIdentity) -> JsonValue {
    object([
        (
            "process_id",
            unsigned(u64::from(identity.process.process_id)),
        ),
        (
            "start_time_100ns",
            unsigned(identity.process.start_time_100ns),
        ),
        (
            "executable_path",
            string(identity.process.executable_path.clone()),
        ),
        ("pipe_nonce", string(identity.pipe_nonce.clone())),
    ])
}

fn encode_process_identity(identity: &ProcessIdentity) -> JsonValue {
    object([
        ("process_id", unsigned(u64::from(identity.process_id))),
        ("start_time_100ns", unsigned(identity.start_time_100ns)),
        ("executable_path", string(identity.executable_path.clone())),
    ])
}

const fn recovery_phase_name(phase: RecoveryPhase) -> &'static str {
    match phase {
        RecoveryPhase::Starting => "starting",
        RecoveryPhase::Open => "open",
        RecoveryPhase::Writing => "writing",
        RecoveryPhase::Saved => "saved",
        RecoveryPhase::Closing => "closing",
        RecoveryPhase::Terminal => "terminal",
    }
}

#[cfg(test)]
#[path = "excel_save_helper_supervisor_recovery_tests.rs"]
mod tests;
