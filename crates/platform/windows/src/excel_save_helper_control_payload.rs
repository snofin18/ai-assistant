//! Closed payload parsing for the test-only Excel save-helper control model.
//!
//! Responsibilities:
//! - parse `start_session`, `open_writable`, `execute_scalar_save`, `rollback`, and
//!   `finalize_saved` payloads before state changes;
//! - bind the workbook path to the control envelope;
//! - encode the private Excel identity used by phase journals and responses.
//!
//! Boundaries:
//! - no process launch, IPC loop, Excel, COM, save, rollback or production API;
//! - no arbitrary payload passthrough for state-changing messages;
//! - all paths and identities remain exact, local, bounded and fail-closed.

use std::collections::BTreeMap;
use std::path::{Component, Path, Prefix};

use assistant_platform_api::PlatformResult;

use crate::cdp::{JsonValue, object, string, unsigned};

use super::{
    ControlEnvelope, MAX_EXECUTABLE_PATH_BYTES, MAX_WORKBOOK_PATH_BYTES, MessageKind,
    control_invalid, exact_object, required_string, required_value,
};

const MAX_SCALAR_SAVE_CELLS: u64 = 4096;
const MAX_SCALAR_SAVE_TEXT_BYTES: usize = 262_144;
const MAX_EXCEL_ROW: u64 = 1_048_576;
const MAX_EXCEL_COLUMN: u64 = 16_384;
const MAX_SELECTOR_NAME_BYTES: usize = 255;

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
    pub(super) fn validate(&self) -> PlatformResult<()> {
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
    StartSession { workbook_path: &'a str },
    OpenWritable { workbook_path: &'a str },
    ExecuteScalarSave(ExecuteScalarSavePayload<'a>),
    Rollback,
    FinalizeSaved { workbook_path: &'a str },
    Other,
}

/// Exact ADR-0120 request for the later helper-owned scalar save implementation.
///
/// This value only proves that the untrusted fields are closed and syntactically valid.
/// It does not resolve the selector, create a shadow, call COM, or prove a save.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecuteScalarSavePayload<'a> {
    pub workbook_path: &'a str,
    pub selector: ScalarSaveSelector<'a>,
    pub scalar: ScalarSaveValue<'a>,
}

/// Closed selector variants for `execute_scalar_save`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScalarSaveSelector<'a> {
    /// Workbook- or worksheet-scoped named range.
    NamedRange {
        name: &'a str,
        scope: ScalarSaveNamedRangeScope<'a>,
    },
    /// Explicit worksheet and one-based inclusive bounds.
    A1 {
        worksheet: ScalarSaveWorksheetSelector<'a>,
        start_row: u32,
        start_column: u32,
        end_row: u32,
        end_column: u32,
    },
}

/// Exact worksheet selector embedded in an A1 range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScalarSaveWorksheetSelector<'a> {
    /// Exact worksheet name.
    Name(&'a str),
    /// One-based worksheet ordinal.
    Ordinal(u32),
}

/// Required scope for a named-range selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScalarSaveNamedRangeScope<'a> {
    /// Workbook-scoped name.
    Workbook,
    /// Worksheet-scoped name with an exact worksheet name.
    Worksheet(&'a str),
}

/// Closed scalar variants accepted by `execute_scalar_save`.
#[derive(Debug, Clone, PartialEq)]
pub enum ScalarSaveValue<'a> {
    Blank,
    Boolean(bool),
    Number(f64),
    Text(&'a str),
}

/// Parse and validate the closed payload for one control-envelope message kind.
///
/// Start and save operations use exact field sets. Remaining lifecycle messages
/// still require their matching `operation`. The function is pure and idempotent;
/// malformed payloads return `ToolInvalidArgs` without changing session state.
pub fn parse_control_payload(envelope: &ControlEnvelope) -> PlatformResult<ControlPayload<'_>> {
    match envelope.message_kind {
        MessageKind::StartSession => parse_start_session(&envelope.payload),
        MessageKind::OpenWritable => parse_open_writable(&envelope.payload),
        MessageKind::ExecuteScalarSave => parse_execute_scalar_save(&envelope.payload),
        MessageKind::Rollback => parse_rollback(&envelope.payload),
        MessageKind::FinalizeSaved => parse_finalize_saved(&envelope.payload),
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

fn parse_rollback(payload: &JsonValue) -> PlatformResult<ControlPayload<'_>> {
    let fields = exact_object(
        payload,
        &["operation"],
        "Excel save helper rollback payload",
    )?;
    require_operation(fields, MessageKind::Rollback)?;
    Ok(ControlPayload::Rollback)
}

fn parse_finalize_saved(payload: &JsonValue) -> PlatformResult<ControlPayload<'_>> {
    let fields = exact_object(
        payload,
        &["operation", "workbook_path"],
        "Excel save helper finalize_saved payload",
    )?;
    require_operation(fields, MessageKind::FinalizeSaved)?;
    let workbook_path = required_string(fields, "workbook_path")?;
    validate_workbook_path(workbook_path)?;
    Ok(ControlPayload::FinalizeSaved { workbook_path })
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
        &["operation", "workbook_path"],
        "Excel save helper open_writable payload",
    )?;
    require_operation(fields, MessageKind::OpenWritable)?;
    let workbook_path = required_string(fields, "workbook_path")?;
    validate_workbook_path(workbook_path)?;
    Ok(ControlPayload::OpenWritable { workbook_path })
}

fn parse_execute_scalar_save(payload: &JsonValue) -> PlatformResult<ControlPayload<'_>> {
    let fields = exact_object(
        payload,
        &["operation", "workbook_path", "selector", "scalar"],
        "Excel save helper execute_scalar_save payload",
    )?;
    require_operation(fields, MessageKind::ExecuteScalarSave)?;
    let workbook_path = required_string(fields, "workbook_path")?;
    validate_workbook_path(workbook_path)?;
    let selector = parse_selector(required_value(fields, "selector")?)?;
    let scalar = parse_scalar(required_value(fields, "scalar")?)?;
    Ok(ControlPayload::ExecuteScalarSave(
        ExecuteScalarSavePayload {
            workbook_path,
            selector,
            scalar,
        },
    ))
}

fn parse_selector(value: &JsonValue) -> PlatformResult<ScalarSaveSelector<'_>> {
    let kind = required_string(selector_fields(value)?, "kind")?;
    match kind {
        "named_range" => parse_named_range_selector(value),
        "a1" => parse_a1_selector(value),
        _ => Err(control_invalid(
            "Excel save helper selector kind must be named_range or a1",
        )),
    }
}

fn parse_named_range_selector(value: &JsonValue) -> PlatformResult<ScalarSaveSelector<'_>> {
    let fields = exact_object(
        value,
        &["kind", "name", "scope"],
        "Excel save helper named_range selector",
    )?;
    require_string_equals(fields, "kind", "named_range", "selector kind")?;
    let name = required_string(fields, "name")?;
    validate_selector_name(name, "named-range name")?;
    let scope = parse_named_range_scope(required_value(fields, "scope")?)?;
    Ok(ScalarSaveSelector::NamedRange { name, scope })
}

fn parse_named_range_scope(value: &JsonValue) -> PlatformResult<ScalarSaveNamedRangeScope<'_>> {
    let fields = value
        .as_object()
        .ok_or_else(|| control_invalid("Excel save helper named-range scope must be an object"))?;
    let kind = required_string(fields, "kind")?;
    match kind {
        "workbook" => {
            exact_object(
                value,
                &["kind"],
                "Excel save helper workbook named-range scope",
            )?;
            Ok(ScalarSaveNamedRangeScope::Workbook)
        }
        "worksheet" => {
            let fields = exact_object(
                value,
                &["kind", "value"],
                "Excel save helper worksheet named-range scope",
            )?;
            let worksheet = required_string(fields, "value")?;
            validate_selector_name(worksheet, "worksheet name")?;
            Ok(ScalarSaveNamedRangeScope::Worksheet(worksheet))
        }
        _ => Err(control_invalid(
            "Excel save helper named-range scope kind must be workbook or worksheet",
        )),
    }
}

fn parse_a1_selector(value: &JsonValue) -> PlatformResult<ScalarSaveSelector<'_>> {
    let fields = exact_object(
        value,
        &[
            "kind",
            "worksheet",
            "start_row",
            "start_column",
            "end_row",
            "end_column",
        ],
        "Excel save helper a1 selector",
    )?;
    require_string_equals(fields, "kind", "a1", "selector kind")?;
    let worksheet = parse_worksheet(required_value(fields, "worksheet")?)?;
    let start_row = required_bounded_positive(fields, "start_row", MAX_EXCEL_ROW)?;
    let start_column = required_bounded_positive(fields, "start_column", MAX_EXCEL_COLUMN)?;
    let end_row = required_bounded_positive(fields, "end_row", MAX_EXCEL_ROW)?;
    let end_column = required_bounded_positive(fields, "end_column", MAX_EXCEL_COLUMN)?;
    if end_row < start_row || end_column < start_column {
        return Err(control_invalid(
            "Excel save helper A1 range is empty or inverted",
        ));
    }
    let rows = u64::from(end_row - start_row + 1);
    let columns = u64::from(end_column - start_column + 1);
    if rows
        .checked_mul(columns)
        .is_none_or(|cells| cells > MAX_SCALAR_SAVE_CELLS)
    {
        return Err(control_invalid(
            "Excel save helper A1 selector exceeds 4096 cells",
        ));
    }
    Ok(ScalarSaveSelector::A1 {
        worksheet,
        start_row,
        start_column,
        end_row,
        end_column,
    })
}

fn parse_worksheet(value: &JsonValue) -> PlatformResult<ScalarSaveWorksheetSelector<'_>> {
    let fields = value
        .as_object()
        .ok_or_else(|| control_invalid("Excel save helper worksheet selector must be an object"))?;
    match required_string(fields, "kind")? {
        "name" => {
            let fields = exact_object(
                value,
                &["kind", "value"],
                "Excel save helper worksheet-name selector",
            )?;
            let name = required_string(fields, "value")?;
            validate_selector_name(name, "worksheet name")?;
            Ok(ScalarSaveWorksheetSelector::Name(name))
        }
        "ordinal" => {
            let fields = exact_object(
                value,
                &["kind", "value"],
                "Excel save helper worksheet-ordinal selector",
            )?;
            let ordinal = required_bounded_positive(fields, "value", u64::from(u32::MAX))?;
            Ok(ScalarSaveWorksheetSelector::Ordinal(ordinal))
        }
        _ => Err(control_invalid(
            "Excel save helper worksheet kind must be name or ordinal",
        )),
    }
}

fn parse_scalar(value: &JsonValue) -> PlatformResult<ScalarSaveValue<'_>> {
    let fields = scalar_fields(value)?;
    match required_string(fields, "kind")? {
        "blank" => parse_blank_scalar(value),
        "boolean" => parse_boolean_scalar(value),
        "number" => parse_number_scalar(value),
        "text" => parse_text_scalar(value),
        _ => Err(control_invalid(
            "Excel save helper scalar kind must be blank, boolean, number or text",
        )),
    }
}

fn scalar_fields(value: &JsonValue) -> PlatformResult<&BTreeMap<String, JsonValue>> {
    value
        .as_object()
        .ok_or_else(|| control_invalid("Excel save helper scalar must be an object"))
}

fn parse_blank_scalar(value: &JsonValue) -> PlatformResult<ScalarSaveValue<'_>> {
    exact_object(value, &["kind"], "Excel save helper blank scalar")?;
    Ok(ScalarSaveValue::Blank)
}

fn parse_boolean_scalar(value: &JsonValue) -> PlatformResult<ScalarSaveValue<'_>> {
    let fields = exact_object(
        value,
        &["kind", "value"],
        "Excel save helper boolean scalar",
    )?;
    let JsonValue::Bool(boolean) = required_value(fields, "value")? else {
        return Err(control_invalid(
            "Excel save helper boolean scalar value must be a boolean",
        ));
    };
    Ok(ScalarSaveValue::Boolean(*boolean))
}

fn parse_number_scalar(value: &JsonValue) -> PlatformResult<ScalarSaveValue<'_>> {
    let fields = exact_object(value, &["kind", "value"], "Excel save helper number scalar")?;
    let JsonValue::Number(raw) = required_value(fields, "value")? else {
        return Err(control_invalid(
            "Excel save helper number scalar value must be a number",
        ));
    };
    let number = raw
        .parse::<f64>()
        .map_err(|_| control_invalid("Excel save helper number scalar is not representable"))?;
    if !number.is_finite() {
        return Err(control_invalid(
            "Excel save helper number scalar must be finite",
        ));
    }
    Ok(ScalarSaveValue::Number(number))
}

fn parse_text_scalar(value: &JsonValue) -> PlatformResult<ScalarSaveValue<'_>> {
    let fields = exact_object(value, &["kind", "value"], "Excel save helper text scalar")?;
    let text = required_string(fields, "value")?;
    if text.is_empty()
        || text.len() > MAX_SCALAR_SAVE_TEXT_BYTES
        || text.contains('\0')
        || looks_like_formula(text)
    {
        return Err(control_invalid(
            "Excel save helper text scalar is empty, NUL/formula-like, or exceeds 256 KiB",
        ));
    }
    Ok(ScalarSaveValue::Text(text))
}

fn selector_fields(value: &JsonValue) -> PlatformResult<&BTreeMap<String, JsonValue>> {
    value
        .as_object()
        .ok_or_else(|| control_invalid("Excel save helper selector must be an object"))
}

fn require_string_equals(
    fields: &BTreeMap<String, JsonValue>,
    field: &str,
    expected: &str,
    context: &str,
) -> PlatformResult<()> {
    if required_string(fields, field)? == expected {
        Ok(())
    } else {
        Err(control_invalid(format!(
            "Excel save helper {context} must be {expected}"
        )))
    }
}

fn required_bounded_positive(
    fields: &BTreeMap<String, JsonValue>,
    field: &str,
    maximum: u64,
) -> PlatformResult<u32> {
    let value = required_value(fields, field)?
        .as_u64()
        .ok_or_else(|| control_invalid(format!("Excel save helper field is not u64: {field}")))?;
    if value == 0 || value > maximum {
        return Err(control_invalid(format!(
            "Excel save helper field is outside its positive bound: {field}"
        )));
    }
    u32::try_from(value)
        .map_err(|_| control_invalid(format!("Excel save helper field exceeds u32: {field}")))
}

fn validate_selector_name(value: &str, context: &str) -> PlatformResult<()> {
    if value.is_empty() || value.len() > MAX_SELECTOR_NAME_BYTES || value.contains('\0') {
        return Err(control_invalid(format!(
            "Excel save helper {context} is empty, too long, or contains NUL"
        )));
    }
    Ok(())
}

fn looks_like_formula(value: &str) -> bool {
    value
        .chars()
        .find(|character| {
            !is_default_ignorable(*character)
                && !character.is_whitespace()
                && !character.is_control()
        })
        .is_some_and(|character| matches!(character, '=' | '+' | '-' | '@'))
}

const fn is_default_ignorable(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFF8}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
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

#[cfg(test)]
#[path = "excel_save_helper_control_payload_tests.rs"]
mod tests;
