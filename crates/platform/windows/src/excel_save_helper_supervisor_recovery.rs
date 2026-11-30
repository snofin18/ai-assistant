//! Bounded recovery-journal parsing and decisions for the Excel helper supervisor.
//!
//! This module is test-only and never terminates a process itself. It accepts
//! complete helper/Excel observations and returns a fail-closed action for the
//! Host to execute after identity revalidation.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::cdp::{JsonValue, encode, object, parse, string, unsigned};

use super::{ProcessIdentity, same_image_path, supervisor_invalid, supervisor_path_io_error};

const RECOVERY_SCHEMA_VERSION: u16 = 1;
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
}

/// Bounded recovery journal read from helper-owned durable storage.
///
/// Validation checks exact schema version, complete helper and Excel
/// identities, task/session ids, workbook path shape, and deadline. Parsing and
/// validation have no side effects and are idempotent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RecoveryJournal {
    task_id: u64,
    session_id: u64,
    helper_identity: ProcessIdentity,
    excel_identity: ProcessIdentity,
    workbook_path: String,
    phase: RecoveryPhase,
    created_at_utc: u64,
    deadline_utc: u64,
    result_summary: String,
}

impl RecoveryJournal {
    fn validate(&self, now_utc: u64) -> PlatformResult<()> {
        if self.task_id == 0 || self.session_id == 0 {
            return Err(supervisor_invalid(
                "recovery journal task and session ids must be non-zero",
            ));
        }
        self.helper_identity.validate("helper")?;
        self.excel_identity.validate("Excel")?;
        if !is_valid_absolute_path(&self.workbook_path, MAX_EXECUTABLE_PATH_BYTES)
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

/// Decide a fail-closed recovery action from helper and Excel observations.
///
/// The pure function has no side effects and is idempotent. A live helper
/// always prevents Excel cleanup.
pub const fn decide_recovery_action(
    helper: RecoveryProcessState,
    excel: RecoveryProcessState,
) -> RecoveryAction {
    match (helper, excel) {
        (
            RecoveryProcessState::Matching,
            RecoveryProcessState::Matching | RecoveryProcessState::Missing,
        ) => RecoveryAction::WaitForHelper,
        (RecoveryProcessState::Missing, RecoveryProcessState::Matching) => {
            RecoveryAction::TerminateExcel
        }
        (RecoveryProcessState::Missing, RecoveryProcessState::Missing) => {
            RecoveryAction::RemoveJournal
        }
        (
            RecoveryProcessState::Missing | RecoveryProcessState::Matching,
            RecoveryProcessState::IdentityMismatch | RecoveryProcessState::AccessDenied,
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
        task_id: required_u64(fields, "task_id")?,
        session_id: required_u64(fields, "session_id")?,
        helper_identity: parse_process_identity(
            required_value(fields, "helper_identity")?,
            "helper",
        )?,
        excel_identity: parse_process_identity(required_value(fields, "excel_identity")?, "Excel")?,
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
pub(super) fn load_recovery_journals(
    root: &Path,
    now_utc: u64,
) -> PlatformResult<Vec<RecoveryJournal>> {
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
        journals.push(parse_recovery_journal(&content, now_utc)?);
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

fn encode_recovery_journal_for_tests(journal: &RecoveryJournal) -> String {
    encode(&object([
        (
            "schema_version",
            unsigned(u64::from(RECOVERY_SCHEMA_VERSION)),
        ),
        ("task_id", unsigned(journal.task_id)),
        ("session_id", unsigned(journal.session_id)),
        (
            "helper_identity",
            encode_process_identity(&journal.helper_identity),
        ),
        (
            "excel_identity",
            encode_process_identity(&journal.excel_identity),
        ),
        ("workbook_path", string(journal.workbook_path.clone())),
        ("phase", string(recovery_phase_name(journal.phase))),
        ("created_at_utc", unsigned(journal.created_at_utc)),
        ("deadline_utc", unsigned(journal.deadline_utc)),
        ("result_summary", string(journal.result_summary.clone())),
    ]))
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
