//! Bounded recovery-journal parsing and decisions for the Excel helper supervisor.
//!
//! The module is shared by the test-only launch supervisor and the production
//! Windows recovery provider. It never terminates a process itself; it accepts
//! complete helper/Excel observations and returns a fail-closed action after
//! identity and journal validation.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf, Prefix};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::cdp::{JsonValue, parse};
#[cfg(test)]
use crate::cdp::{encode, object, string, unsigned};

#[path = "excel_save_helper_recovery_receipt.rs"]
mod receipt;
pub use receipt::RecoverySaveReceipt;
#[cfg(test)]
use receipt::encode_recovery_save_receipt_for_tests;
#[cfg(test)]
pub use receipt::{RecoveryResolvedRange, RecoveryWorksheet};

use super::{ProcessIdentity, same_image_path, supervisor_invalid, supervisor_path_io_error};

const RECOVERY_SCHEMA_VERSION: u16 = 2;
const MAX_REQUEST_ID_BYTES: usize = 64;
const MAX_PIPE_NONCE_BYTES: usize = 128;
const MAX_EXECUTABLE_PATH_BYTES: usize = 32_768;
const MAX_RESULT_SUMMARY_BYTES: usize = 256;
const MAX_RECOVERY_JOURNAL_BYTES: usize = 131_072;
const MAX_RECOVERY_JOURNALS: usize = 8;
const MAX_RECOVERY_FAMILY_FILES: usize = MAX_RECOVERY_JOURNALS * 6;
const BASE_JOURNAL_FIELDS: [&str; 11] = [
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
];
const SAVED_JOURNAL_FIELDS: [&str; 12] = [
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
    "save_receipt",
];
const CLOSING_JOURNAL_FIELDS: [&str; 12] = [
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
    "shadow_disposition",
];

/// Stable phase stored in one bounded Excel save-helper journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryPhase {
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

/// Complete helper process identity plus its local-control pipe nonce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryHelperIdentity {
    pub process: ProcessIdentity,
    pub pipe_nonce: String,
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

/// Shadow disposition proven by a closing or terminal v2 journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryShadowDisposition {
    None,
    RolledBack,
    Committed,
}

impl RecoveryShadowDisposition {
    fn parse(raw: &str) -> PlatformResult<Self> {
        match raw {
            "none" => Ok(Self::None),
            "rolled_back" => Ok(Self::RolledBack),
            "committed" => Ok(Self::Committed),
            _ => Err(supervisor_invalid(format!(
                "unknown recovery shadow disposition: {raw}"
            ))),
        }
    }

    #[cfg(test)]
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::RolledBack => "rolled_back",
            Self::Committed => "committed",
        }
    }
}

/// Bounded recovery journal read from helper-owned durable storage.
///
/// Validation checks exact schema version, request/task/session ids, the
/// phase-specific Excel identity/evidence rules, workbook path shape, and deadline.
/// Parsing and validation have no side effects and are idempotent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryJournal {
    pub request_id: String,
    pub task_id: u64,
    pub session_id: u64,
    pub helper_identity: RecoveryHelperIdentity,
    pub excel_identity: Option<ProcessIdentity>,
    pub workbook_path: String,
    pub phase: RecoveryPhase,
    pub created_at_utc: u64,
    pub deadline_utc: u64,
    pub result_summary: String,
    pub save_receipt: Option<RecoverySaveReceipt>,
    pub shadow_disposition: Option<RecoveryShadowDisposition>,
}

impl RecoveryJournal {
    fn validate(&self, now_utc: u64, allow_expired: bool) -> PlatformResult<()> {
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
        if self.created_at_utc >= self.deadline_utc {
            return Err(supervisor_invalid(
                "recovery journal deadline precedes its creation time",
            ));
        }
        if !allow_expired && now_utc >= self.deadline_utc {
            return Err(supervisor_invalid("recovery journal deadline has expired"));
        }
        if self.result_summary.len() > MAX_RESULT_SUMMARY_BYTES {
            return Err(supervisor_invalid(
                "recovery journal result summary exceeds its bound",
            ));
        }
        self.validate_evidence_shape()?;
        Ok(())
    }

    pub(crate) fn validate_evidence_shape(&self) -> PlatformResult<()> {
        match self.phase {
            RecoveryPhase::Saved => {
                if self.shadow_disposition.is_some() {
                    return Err(supervisor_invalid(
                        "recovery saved journal forbids shadow_disposition",
                    ));
                }
                let receipt = self.save_receipt.as_ref().ok_or_else(|| {
                    supervisor_invalid("recovery saved journal requires save_receipt")
                })?;
                if receipt.receipt_id != self.request_id {
                    return Err(supervisor_invalid(
                        "recovery saved journal receipt id drifted",
                    ));
                }
                if receipt.workbook_path != self.workbook_path {
                    return Err(supervisor_invalid(
                        "recovery saved journal receipt workbook path drifted",
                    ));
                }
                if receipt.shadow_file_sha256 != receipt.pre_file_sha256 {
                    return Err(supervisor_invalid(
                        "recovery saved journal receipt shadow digest drifted",
                    ));
                }
            }
            RecoveryPhase::Closing | RecoveryPhase::Terminal => {
                if self.save_receipt.is_some() {
                    return Err(supervisor_invalid(
                        "recovery closing/terminal journal forbids save_receipt",
                    ));
                }
                if self.shadow_disposition.is_none() {
                    return Err(supervisor_invalid(
                        "recovery closing/terminal journal requires shadow_disposition",
                    ));
                }
            }
            RecoveryPhase::Starting | RecoveryPhase::Open | RecoveryPhase::Writing => {
                if self.save_receipt.is_some() || self.shadow_disposition.is_some() {
                    return Err(supervisor_invalid(
                        "recovery early/writing journal forbids receipt or shadow_disposition",
                    ));
                }
            }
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
    CheckJournalProof,
    Incident,
}

/// One parsed recovery journal together with its verified source path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryJournalFile {
    pub path: PathBuf,
    pub journal: RecoveryJournal,
}

#[cfg(test)]
#[path = "excel_save_helper_recovery_clean_control.rs"]
mod clean_control;

#[cfg(test)]
pub use clean_control::{
    CleanControlExpectation, CleanControlObservation, cleanup_clean_control_journals,
};

#[cfg(test)]
use clean_control::cleanup_clean_control_journals_with_remover;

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
            RecoveryAction::CheckJournalProof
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
#[cfg(test)]
pub fn parse_recovery_journal(input: &[u8], now_utc: u64) -> PlatformResult<RecoveryJournal> {
    parse_recovery_journal_with_policy(input, now_utc, false)
}

/// Parse one journal for an actual startup/task-end recovery sweep.
///
/// An expired session deadline remains actionable; the caller's request timeout
/// still bounds observation and destructive work. Malformed input returns
/// `ToolInvalidArgs`, which the production provider maps to `VerifyFailed`. The
/// call is read-only and idempotent.
pub fn parse_recovery_journal_for_recovery(
    input: &[u8],
    now_utc: u64,
) -> PlatformResult<RecoveryJournal> {
    parse_recovery_journal_with_policy(input, now_utc, true)
}

fn parse_recovery_journal_with_policy(
    input: &[u8],
    now_utc: u64,
    allow_expired: bool,
) -> PlatformResult<RecoveryJournal> {
    validate_recovery_input(input)?;
    let value = parse(input)?;
    let preview = value
        .as_object()
        .ok_or_else(|| supervisor_invalid("recovery journal must be a JSON object"))?;
    let phase = RecoveryPhase::parse(required_string(preview, "phase")?)?;
    let fields = exact_object(
        &value,
        expected_journal_fields(phase),
        "Excel save helper recovery journal",
    )?;
    validate_recovery_schema(fields)?;
    let journal = recovery_journal_from_fields(fields, phase)?;
    journal.validate(now_utc, allow_expired)?;
    Ok(journal)
}

const fn expected_journal_fields(phase: RecoveryPhase) -> &'static [&'static str] {
    match phase {
        RecoveryPhase::Starting | RecoveryPhase::Open | RecoveryPhase::Writing => {
            &BASE_JOURNAL_FIELDS
        }
        RecoveryPhase::Saved => &SAVED_JOURNAL_FIELDS,
        RecoveryPhase::Closing | RecoveryPhase::Terminal => &CLOSING_JOURNAL_FIELDS,
    }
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
    phase: RecoveryPhase,
) -> PlatformResult<RecoveryJournal> {
    let request_id = required_string(fields, "request_id")?.to_owned();
    let workbook_path = required_string(fields, "workbook_path")?.to_owned();
    let save_receipt = match phase {
        RecoveryPhase::Saved => Some(receipt::parse_recovery_save_receipt(
            required_value(fields, "save_receipt")?,
            &request_id,
            &workbook_path,
        )?),
        _ => None,
    };
    let shadow_disposition = match phase {
        RecoveryPhase::Closing | RecoveryPhase::Terminal => Some(RecoveryShadowDisposition::parse(
            required_string(fields, "shadow_disposition")?,
        )?),
        _ => None,
    };
    Ok(RecoveryJournal {
        request_id,
        task_id: required_u64(fields, "task_id")?,
        session_id: required_u64(fields, "session_id")?,
        helper_identity: parse_recovery_helper_identity(required_value(
            fields,
            "helper_identity",
        )?)?,
        excel_identity: parse_optional_process_identity(required_value(fields, "excel_identity")?)?,
        workbook_path,
        phase,
        created_at_utc: required_u64(fields, "created_at_utc")?,
        deadline_utc: required_u64(fields, "deadline_utc")?,
        result_summary: required_string(fields, "result_summary")?.to_owned(),
        save_receipt,
        shadow_disposition,
    })
}

/// Load at most eight bounded recovery journals from one absolute root.
///
/// The call is read-only and idempotent for unchanged files.
///
/// # Errors
/// Returns `Fatal` above the file-count bound or for filesystem failures;
/// malformed journal content propagates `parse_recovery_journal` errors.
#[cfg(test)]
pub fn load_recovery_journal_files(
    root: &Path,
    now_utc: u64,
) -> PlatformResult<Vec<RecoveryJournalFile>> {
    load_recovery_journal_files_with_policy(root, now_utc, false, MAX_RECOVERY_JOURNALS)
}

/// Load bounded journals while allowing already-expired session deadlines.
///
/// The root must already be an absolute directory. Files above the size/count
/// bounds or malformed journals fail closed. The call is read-only and idempotent
/// for unchanged files.
pub fn load_recovery_journal_files_for_recovery(
    root: &Path,
    now_utc: u64,
) -> PlatformResult<Vec<RecoveryJournalFile>> {
    load_recovery_journal_files_with_policy(root, now_utc, true, MAX_RECOVERY_FAMILY_FILES)
}

fn load_recovery_journal_files_with_policy(
    root: &Path,
    now_utc: u64,
    allow_expired: bool,
    max_files: usize,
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
        if journals.len() >= max_files {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                format!("recovery journal file count exceeds its fixed bound of {max_files}"),
            ));
        }
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| supervisor_path_io_error("inspect recovery journal", &path, &error))?;
        if is_reparse_metadata(&metadata)
            || !metadata.is_file()
            || metadata.len() > MAX_RECOVERY_JOURNAL_BYTES as u64
        {
            return Err(supervisor_invalid(format!(
                "recovery journal is not a regular non-reparse bounded file: {}",
                path.display()
            )));
        }
        let content = fs::read(&path)
            .map_err(|error| supervisor_path_io_error("read recovery journal", &path, &error))?;
        journals.push(RecoveryJournalFile {
            path,
            journal: parse_recovery_journal_with_policy(&content, now_utc, allow_expired)?,
        });
    }
    Ok(journals)
}

fn is_reparse_metadata(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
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
        && !Path::new(path)
            .components()
            .any(|component| matches!(component, Component::CurDir | Component::ParentDir))
        && matches!(
            Path::new(path).components().next(),
            Some(Component::Prefix(prefix))
                if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        )
}

/// Encode a bounded journal fixture for recovery tests.
///
/// This is a pure test helper and has no production side effects.
#[cfg(test)]
pub fn encode_recovery_journal_for_tests(journal: &RecoveryJournal) -> String {
    let mut entries = vec![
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
    ];
    match journal.phase {
        RecoveryPhase::Saved => entries.push((
            "save_receipt",
            journal
                .save_receipt
                .as_ref()
                .map_or(JsonValue::Null, encode_recovery_save_receipt_for_tests),
        )),
        RecoveryPhase::Closing | RecoveryPhase::Terminal => entries.push((
            "shadow_disposition",
            journal
                .shadow_disposition
                .map_or(JsonValue::Null, |value| string(value.as_str())),
        )),
        RecoveryPhase::Starting | RecoveryPhase::Open | RecoveryPhase::Writing => {}
    }
    encode(&object(entries))
}

#[cfg(test)]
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

#[cfg(test)]
fn encode_process_identity(identity: &ProcessIdentity) -> JsonValue {
    object([
        ("process_id", unsigned(u64::from(identity.process_id))),
        ("start_time_100ns", unsigned(identity.start_time_100ns)),
        ("executable_path", string(identity.executable_path.clone())),
    ])
}

#[cfg(test)]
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
