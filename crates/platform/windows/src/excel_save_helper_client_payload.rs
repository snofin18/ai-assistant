//! Closed scalar-save request types and JSON encoding for the Host helper client.
//!
//! Responsibilities:
//! - expose validated A1/named-range selectors and finite/scalar request shapes;
//! - encode exact ADR-0120 operation payloads and canonical A1 addresses;
//! - reject invalid names, bounds, cell counts, and formula-like text before IPC.
//!
//! Boundaries:
//! - no transport I/O, process launch, Excel/COM, or receipt validation.

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::cdp::{JsonValue, object, string, unsigned};
use crate::excel_save_helper_client_validation::invalid_request;

/// Maximum UTF-8 byte length accepted for a worksheet or named-range name.
pub const MAX_SELECTOR_NAME_BYTES: usize = 255;
const MAX_SCALAR_TEXT_BYTES: usize = 262_144;
/// Maximum cell count allowed for one scalar save.
pub const MAX_RANGE_CELLS: u64 = 4_096;
/// Maximum Excel worksheet row number.
pub const MAX_EXCEL_ROW: u32 = 1_048_576;
/// Maximum Excel worksheet column number.
pub const MAX_EXCEL_COLUMN: u32 = 16_384;

/// Closed worksheet selector for one T2.2 scalar save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExcelSaveHelperWorksheetSelector {
    /// Exact worksheet name.
    Name(String),
    /// One-based worksheet ordinal.
    Ordinal(u32),
}

/// Closed named-range scope for one T2.2 scalar save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExcelSaveHelperNamedRangeScope {
    /// Workbook-scoped named range.
    Workbook,
    /// Worksheet-scoped named range with an exact worksheet name.
    Worksheet(String),
}

/// Closed A1 or named-range selector for one T2.2 scalar save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExcelSaveHelperSelector {
    /// Explicit worksheet and one-based inclusive bounds.
    A1 {
        /// Target worksheet.
        worksheet: ExcelSaveHelperWorksheetSelector,
        /// Inclusive first row.
        start_row: u32,
        /// Inclusive first column.
        start_column: u32,
        /// Inclusive final row.
        end_row: u32,
        /// Inclusive final column.
        end_column: u32,
    },
    /// Explicit workbook or worksheet-scoped named range.
    NamedRange {
        /// Exact Excel name.
        name: String,
        /// Required name scope.
        scope: ExcelSaveHelperNamedRangeScope,
    },
}

/// Closed scalar value accepted by the T2.2 scalar-save operation.
#[derive(Debug, Clone, PartialEq)]
pub enum ExcelSaveHelperScalar {
    /// Clear the target cell.
    Blank,
    /// Boolean scalar.
    Boolean(bool),
    /// Finite numeric scalar.
    Number(f64),
    /// Non-formula text scalar within the ADR-0120 bound.
    Text(String),
}

/// Return the closed receipt scalar-kind label for one validated scalar.
pub const fn scalar_kind_name(scalar: &ExcelSaveHelperScalar) -> &'static str {
    match scalar {
        ExcelSaveHelperScalar::Blank => "blank",
        ExcelSaveHelperScalar::Boolean(_) => "boolean",
        ExcelSaveHelperScalar::Number(_) => "number",
        ExcelSaveHelperScalar::Text(_) => "text",
    }
}

/// Build the exact operation plus canonical workbook-path payload object.
///
/// This function is pure and idempotent.
pub fn workbook_payload(operation: &str, workbook_path: &str) -> JsonValue {
    object([
        ("operation", string(operation)),
        ("workbook_path", string(workbook_path)),
    ])
}

/// Build the exact operation-only payload object for rollback/close/shutdown/heartbeat.
///
/// This function is pure and idempotent.
pub fn operation_only_payload(operation: &str) -> JsonValue {
    object([("operation", string(operation))])
}

/// Encode one exact scalar-save request payload.
///
/// Returns `ToolInvalidArgs` when the selector or scalar violates ADR-0120
/// bounds; this function has no side effects and is idempotent.
pub fn scalar_save_payload(
    workbook_path: &str,
    selector: &ExcelSaveHelperSelector,
    scalar: &ExcelSaveHelperScalar,
) -> PlatformResult<JsonValue> {
    Ok(object([
        ("operation", string("execute_scalar_save")),
        ("workbook_path", string(workbook_path)),
        ("selector", encode_selector(selector)?),
        ("scalar", encode_scalar(scalar)?),
    ]))
}

fn encode_selector(selector: &ExcelSaveHelperSelector) -> PlatformResult<JsonValue> {
    match selector {
        ExcelSaveHelperSelector::A1 {
            worksheet,
            start_row,
            start_column,
            end_row,
            end_column,
        } => {
            validate_a1_bounds(*start_row, *start_column, *end_row, *end_column)?;
            Ok(object([
                ("kind", string("a1")),
                ("worksheet", encode_worksheet(worksheet)?),
                ("start_row", unsigned(u64::from(*start_row))),
                ("start_column", unsigned(u64::from(*start_column))),
                ("end_row", unsigned(u64::from(*end_row))),
                ("end_column", unsigned(u64::from(*end_column))),
            ]))
        }
        ExcelSaveHelperSelector::NamedRange { name, scope } => {
            validate_name(name, "named range")?;
            Ok(object([
                ("kind", string("named_range")),
                ("name", string(name)),
                ("scope", encode_scope(scope)?),
            ]))
        }
    }
}

fn encode_worksheet(worksheet: &ExcelSaveHelperWorksheetSelector) -> PlatformResult<JsonValue> {
    match worksheet {
        ExcelSaveHelperWorksheetSelector::Name(name) => {
            validate_name(name, "worksheet name")?;
            Ok(object([("kind", string("name")), ("value", string(name))]))
        }
        ExcelSaveHelperWorksheetSelector::Ordinal(ordinal) => {
            if *ordinal == 0 {
                return Err(invalid_request(
                    "worksheet ordinal must be a positive integer",
                ));
            }
            Ok(object([
                ("kind", string("ordinal")),
                ("value", unsigned(u64::from(*ordinal))),
            ]))
        }
    }
}

fn encode_scope(scope: &ExcelSaveHelperNamedRangeScope) -> PlatformResult<JsonValue> {
    match scope {
        ExcelSaveHelperNamedRangeScope::Workbook => Ok(object([("kind", string("workbook"))])),
        ExcelSaveHelperNamedRangeScope::Worksheet(name) => {
            validate_name(name, "named-range worksheet")?;
            Ok(object([
                ("kind", string("worksheet")),
                ("value", string(name)),
            ]))
        }
    }
}

fn encode_scalar(scalar: &ExcelSaveHelperScalar) -> PlatformResult<JsonValue> {
    match scalar {
        ExcelSaveHelperScalar::Blank => Ok(object([("kind", string("blank"))])),
        ExcelSaveHelperScalar::Boolean(value) => Ok(object([
            ("kind", string("boolean")),
            ("value", JsonValue::Bool(*value)),
        ])),
        ExcelSaveHelperScalar::Number(value) => {
            if !value.is_finite() {
                return Err(invalid_request(
                    "numeric scalar must be finite before helper dispatch",
                ));
            }
            Ok(object([
                ("kind", string("number")),
                ("value", JsonValue::Number(value.to_string())),
            ]))
        }
        ExcelSaveHelperScalar::Text(value) => {
            if value.is_empty()
                || value.len() > MAX_SCALAR_TEXT_BYTES
                || value.contains('\0')
                || looks_like_formula(value)
            {
                return Err(invalid_request(
                    "text scalar is empty, NUL/formula-like, or exceeds its bound",
                ));
            }
            Ok(object([("kind", string("text")), ("value", string(value))]))
        }
    }
}

/// Validate one one-based A1 selector and its 4096-cell scalar-save bound.
///
/// Returns `ToolInvalidArgs` for inverted, out-of-Excel, or oversized ranges;
/// this function is pure and idempotent.
pub fn validate_a1_bounds(
    start_row: u32,
    start_column: u32,
    end_row: u32,
    end_column: u32,
) -> PlatformResult<()> {
    if start_row == 0
        || start_row > MAX_EXCEL_ROW
        || end_row == 0
        || end_row > MAX_EXCEL_ROW
        || start_column == 0
        || start_column > MAX_EXCEL_COLUMN
        || end_column == 0
        || end_column > MAX_EXCEL_COLUMN
        || end_row < start_row
        || end_column < start_column
    {
        return Err(invalid_request(
            "A1 selector bounds are empty, inverted, or outside Excel limits",
        ));
    }
    let rows = u64::from(end_row - start_row) + 1;
    let columns = u64::from(end_column - start_column) + 1;
    if rows
        .checked_mul(columns)
        .is_none_or(|cells| cells > MAX_RANGE_CELLS)
    {
        return Err(invalid_request(
            "A1 selector exceeds the 4096-cell scalar-save bound",
        ));
    }
    Ok(())
}

/// Render one validated A1 range as its canonical absolute `$A$1` form.
///
/// Returns `ToolInvalidArgs` for invalid bounds; this function is pure and
/// idempotent.
pub fn canonical_a1_address(
    start_row: u32,
    start_column: u32,
    end_row: u32,
    end_column: u32,
) -> PlatformResult<String> {
    validate_a1_bounds(start_row, start_column, end_row, end_column)?;
    let start = format!("${}${start_row}", column_label(start_column)?);
    if start_row == end_row && start_column == end_column {
        return Ok(start);
    }
    Ok(format!("{start}:${}${end_row}", column_label(end_column)?))
}

/// Convert a one-based Excel column number to canonical uppercase letters.
///
/// Returns `ToolInvalidArgs` outside the workbook column bound; this function
/// is pure and idempotent.
pub fn column_label(column: u32) -> PlatformResult<String> {
    if !(1..=MAX_EXCEL_COLUMN).contains(&column) {
        return Err(invalid_request(
            "A1 column is outside the Excel workbook bound",
        ));
    }
    let mut remaining = column;
    let mut bytes = Vec::new();
    while remaining > 0 {
        let offset = (remaining - 1) % 26;
        let byte = u8::try_from(offset)
            .ok()
            .and_then(|value| value.checked_add(b'A'))
            .ok_or_else(|| invalid_request("A1 column label overflowed"))?;
        bytes.push(byte);
        remaining = (remaining - 1) / 26;
    }
    bytes.reverse();
    String::from_utf8(bytes)
        .map_err(|_| PlatformError::new(ErrorCode::Fatal, "A1 column label is not UTF-8"))
}

/// Validate a bounded non-empty worksheet or named-range name.
///
/// Returns `ToolInvalidArgs` for empty, over-bound, or NUL-containing values;
/// this function is pure and idempotent.
pub fn validate_name(value: &str, context: &str) -> PlatformResult<()> {
    if value.is_empty() || value.len() > MAX_SELECTOR_NAME_BYTES || value.contains('\0') {
        return Err(invalid_request(format!(
            "{context} is empty, too long, or contains NUL"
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
