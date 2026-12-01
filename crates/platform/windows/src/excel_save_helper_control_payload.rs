//! Closed payload parsing for the test-only Excel save-helper control model.
//!
//! Responsibilities:
//! - parse `start_session` and `open_writable` payloads before state changes;
//! - bind workbook path and Excel process identity to the control envelope;
//! - encode/decode the private Excel identity used by phase journal tests.
//!
//! Boundaries:
//! - no process launch, IPC loop, Excel, COM, save, rollback or production API;
//! - no arbitrary payload passthrough for the two state-changing start messages;
//! - all paths and identities remain exact, local, bounded and fail-closed.

use std::collections::BTreeMap;
use std::path::{Component, Path, Prefix};

use assistant_platform_api::PlatformResult;

use crate::cdp::{JsonValue, object, string, unsigned};

use super::{
    ControlEnvelope, MAX_EXECUTABLE_PATH_BYTES, MAX_WORKBOOK_PATH_BYTES, MessageKind,
    control_invalid, exact_object, required_string, required_u64, required_value,
};

/// Complete Excel process identity bound to one writable save-helper session.
///
/// The identity contains a non-zero PID, creation FILETIME, and absolute
/// executable path. Validation is pure and idempotent; malformed identities
/// return `ToolInvalidArgs` before journal publication or state advancement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelIdentity {
    pub process_id: u32,
    pub start_time_100ns: u64,
    pub executable_path: String,
}

impl ExcelIdentity {
    fn validate(&self) -> PlatformResult<()> {
        if self.process_id == 0
            || self.start_time_100ns == 0
            || self.executable_path.is_empty()
            || self.executable_path.len() > MAX_EXECUTABLE_PATH_BYTES
            || self.executable_path.contains('\0')
            || !Path::new(&self.executable_path).is_absolute()
        {
            return Err(control_invalid(
                "Excel save helper Excel identity is incomplete or exceeds its bound",
            ));
        }
        Ok(())
    }
}

/// Validated payload variant for one closed save-helper message kind.
///
/// State-changing variants retain only already validated local paths and
/// complete Excel identity data. Parsing is pure, idempotent, and returns
/// `ToolInvalidArgs` for malformed input rather than applying defaults.
pub enum ControlPayload<'a> {
    StartSession {
        workbook_path: &'a str,
    },
    OpenWritable {
        workbook_path: &'a str,
        excel_identity: ExcelIdentity,
    },
    Other,
}

/// Parse and validate the closed payload for one control-envelope message kind.
///
/// `start_session` and `open_writable` use exact field sets and local bounded
/// paths. Other kinds accept only an exact `operation` field. The function is
/// pure and idempotent; malformed or drifted payloads return `ToolInvalidArgs`
/// without changing session state.
pub fn parse_control_payload(envelope: &ControlEnvelope) -> PlatformResult<ControlPayload<'_>> {
    match envelope.message_kind {
        MessageKind::StartSession => parse_start_session(&envelope.payload),
        MessageKind::OpenWritable => parse_open_writable(&envelope.payload),
        _ => {
            let fields = envelope
                .payload
                .as_object()
                .ok_or_else(|| control_invalid("Excel save helper payload must be an object"))?;
            require_operation(fields, envelope.message_kind)?;
            Ok(ControlPayload::Other)
        }
    }
}

fn parse_start_session(payload: &JsonValue) -> PlatformResult<ControlPayload<'_>> {
    let fields = exact_object(
        payload,
        &["operation", "workbook_path"],
        "Excel save helper start_session payload",
    )?;
    require_operation(fields, MessageKind::StartSession)?;
    let workbook_path = required_string(fields, "workbook_path")?;
    validate_workbook_path(workbook_path)?;
    Ok(ControlPayload::StartSession { workbook_path })
}

fn parse_open_writable(payload: &JsonValue) -> PlatformResult<ControlPayload<'_>> {
    let fields = exact_object(
        payload,
        &["operation", "workbook_path", "excel_identity"],
        "Excel save helper open_writable payload",
    )?;
    require_operation(fields, MessageKind::OpenWritable)?;
    let workbook_path = required_string(fields, "workbook_path")?;
    validate_workbook_path(workbook_path)?;
    let excel_identity = parse_excel_identity(required_value(fields, "excel_identity")?)?;
    Ok(ControlPayload::OpenWritable {
        workbook_path,
        excel_identity,
    })
}

fn require_operation(
    fields: &BTreeMap<String, JsonValue>,
    expected: MessageKind,
) -> PlatformResult<()> {
    let operation = required_string(fields, "operation")?;
    if operation != expected.as_str() {
        return Err(control_invalid(
            "Excel save helper payload operation does not match message kind",
        ));
    }
    Ok(())
}

fn validate_workbook_path(workbook_path: &str) -> PlatformResult<()> {
    let path = Path::new(workbook_path);
    let is_local_drive = matches!(
        path.components().next(),
        Some(Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
    );
    if workbook_path.is_empty()
        || workbook_path.len() > MAX_WORKBOOK_PATH_BYTES
        || workbook_path.contains('\0')
        || !path.is_absolute()
        || !is_local_drive
        || !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx"))
    {
        return Err(control_invalid(
            "Excel save helper workbook path is not an absolute local .xlsx path",
        ));
    }
    Ok(())
}

/// Encode one validated Excel identity for a phase journal.
///
/// The output is the exact durable object shape shared with recovery parsing.
/// The function is pure, has no side effects, and is idempotent for the same
/// identity.
pub fn encode_excel_identity(identity: &ExcelIdentity) -> JsonValue {
    object([
        ("process_id", unsigned(u64::from(identity.process_id))),
        ("start_time_100ns", unsigned(identity.start_time_100ns)),
        ("executable_path", string(identity.executable_path.clone())),
    ])
}

fn parse_excel_identity(value: &JsonValue) -> PlatformResult<ExcelIdentity> {
    let fields = exact_object(
        value,
        &["process_id", "start_time_100ns", "executable_path"],
        "Excel save helper Excel identity",
    )?;
    let identity = ExcelIdentity {
        process_id: u32::try_from(required_u64(fields, "process_id")?)
            .map_err(|_| control_invalid("Excel save helper Excel process id exceeds u32"))?,
        start_time_100ns: required_u64(fields, "start_time_100ns")?,
        executable_path: required_string(fields, "executable_path")?.to_owned(),
    };
    identity.validate()?;
    Ok(identity)
}
