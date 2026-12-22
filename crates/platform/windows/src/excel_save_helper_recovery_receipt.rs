//! Exact ADR-0120 save-receipt parsing for Windows recovery journals.
//!
//! Responsibilities:
//! - parse the closed 14-field save receipt stored in one `saved` journal;
//! - bind receipt id and workbook path to that journal;
//! - validate scalar readback, fingerprints, shadow equality, and timestamp;
//! - validate canonical A1 or scoped named-range resolution and metrics.
//!
//! Boundaries:
//! - no filesystem access, shadow deletion, workbook modification, or IPC;
//! - no original request selector is inferred from the receipt.

use std::collections::BTreeMap;

use assistant_platform_api::{Fingerprint, PlatformError, PlatformResult};

use crate::cdp::JsonValue;
use crate::excel_save_helper_recovery_identity::recovery_invalid;

const SAVE_RECEIPT_FIELDS: [&str; 14] = [
    "receipt_id",
    "workbook_path",
    "resolved_range",
    "scalar_kind",
    "scalar_readback_verified",
    "workbook_fingerprint_before",
    "workbook_fingerprint_after",
    "pre_file_sha256",
    "post_file_sha256",
    "shadow_id",
    "shadow_file_sha256",
    "value2_sha256",
    "formula_sha256",
    "saved_at_utc",
];
const FINGERPRINT_FIELDS: [&str; 7] = [
    "workbook_fingerprint_before",
    "workbook_fingerprint_after",
    "pre_file_sha256",
    "post_file_sha256",
    "shadow_file_sha256",
    "value2_sha256",
    "formula_sha256",
];
const MAX_RANGE_CELLS: u64 = 4_096;
const MAX_EXCEL_ROW: u32 = 1_048_576;
const MAX_EXCEL_COLUMN: u32 = 16_384;
const MAX_NAME_BYTES: usize = 255;
const MAX_SHADOW_ID_BYTES: usize = 128;

/// Validated scalar-save receipt parsed from a recovery journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoverySaveReceipt {
    pub receipt_id: String,
    pub workbook_path: String,
    pub resolved_range: RecoveryResolvedRange,
    pub scalar_kind: String,
    pub scalar_readback_verified: bool,
    pub workbook_fingerprint_before: String,
    pub workbook_fingerprint_after: String,
    pub pre_file_sha256: String,
    pub post_file_sha256: String,
    pub shadow_id: String,
    pub shadow_file_sha256: String,
    pub value2_sha256: String,
    pub formula_sha256: String,
    pub saved_at_utc: u64,
}

/// Validated range recorded in a recovery save receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryResolvedRange {
    A1 {
        worksheet: RecoveryWorksheet,
        a1_address: String,
        rows: u32,
        columns: u32,
        cell_count: u32,
    },
    NamedRange {
        name: String,
        scope: RecoveryNamedScope,
        a1_address: String,
        rows: u32,
        columns: u32,
        cell_count: u32,
    },
}

/// Worksheet selector recorded with a resolved A1 range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryWorksheet {
    Name(String),
    Ordinal(u32),
}

/// Scope recorded with a resolved named range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryNamedScope {
    Workbook,
    Worksheet(String),
}

pub(super) fn parse_recovery_save_receipt(
    value: &JsonValue,
    expected_request_id: &str,
    expected_workbook_path: &str,
) -> PlatformResult<RecoverySaveReceipt> {
    let fields = exact_object(value, &SAVE_RECEIPT_FIELDS, "recovery save_receipt")?;
    let receipt_id = required_string(fields, "receipt_id", "recovery save_receipt")?.to_owned();
    if receipt_id != expected_request_id {
        return Err(invalid(
            "recovery save_receipt receipt_id does not match the journal request_id",
        ));
    }
    let workbook_path =
        required_string(fields, "workbook_path", "recovery save_receipt")?.to_owned();
    if workbook_path != expected_workbook_path {
        return Err(invalid(
            "recovery save_receipt workbook_path does not match the journal",
        ));
    }
    let scalar_kind = parse_scalar_kind(fields)?;
    validate_fingerprints(fields)?;
    let pre_file_sha256 =
        required_string(fields, "pre_file_sha256", "recovery save_receipt")?.to_owned();
    let post_file_sha256 =
        required_string(fields, "post_file_sha256", "recovery save_receipt")?.to_owned();
    let shadow_file_sha256 =
        required_string(fields, "shadow_file_sha256", "recovery save_receipt")?.to_owned();
    if shadow_file_sha256 != pre_file_sha256 {
        return Err(invalid(
            "recovery save_receipt shadow_file_sha256 must equal pre_file_sha256",
        ));
    }
    let shadow_id = required_string(fields, "shadow_id", "recovery save_receipt")?.to_owned();
    validate_shadow_id(&shadow_id)?;
    let saved_at_utc = required_u64(fields, "saved_at_utc", "recovery save_receipt")?;
    if saved_at_utc == 0 {
        return Err(invalid(
            "recovery save_receipt saved_at_utc must be non-zero",
        ));
    }
    let resolved_range = parse_resolved_range(required_value(
        fields,
        "resolved_range",
        "recovery save_receipt",
    )?)?;
    Ok(RecoverySaveReceipt {
        receipt_id,
        workbook_path,
        resolved_range,
        scalar_kind,
        scalar_readback_verified: true,
        workbook_fingerprint_before: required_string(
            fields,
            "workbook_fingerprint_before",
            "recovery save_receipt",
        )?
        .to_owned(),
        workbook_fingerprint_after: required_string(
            fields,
            "workbook_fingerprint_after",
            "recovery save_receipt",
        )?
        .to_owned(),
        pre_file_sha256,
        post_file_sha256,
        shadow_id,
        shadow_file_sha256,
        value2_sha256: required_string(fields, "value2_sha256", "recovery save_receipt")?
            .to_owned(),
        formula_sha256: required_string(fields, "formula_sha256", "recovery save_receipt")?
            .to_owned(),
        saved_at_utc,
    })
}

fn parse_scalar_kind(fields: &BTreeMap<String, JsonValue>) -> PlatformResult<String> {
    let scalar_kind = required_string(fields, "scalar_kind", "recovery save_receipt")?.to_owned();
    if !matches!(
        scalar_kind.as_str(),
        "blank" | "boolean" | "number" | "text"
    ) {
        return Err(invalid(
            "recovery save_receipt scalar_kind is not a closed ADR-0120 value",
        ));
    }
    if !required_bool(fields, "scalar_readback_verified", "recovery save_receipt")? {
        return Err(invalid(
            "recovery save_receipt scalar_readback_verified must be true",
        ));
    }
    Ok(scalar_kind)
}

fn validate_fingerprints(fields: &BTreeMap<String, JsonValue>) -> PlatformResult<()> {
    for field in FINGERPRINT_FIELDS {
        let raw = required_string(fields, field, "recovery save_receipt")?;
        Fingerprint::parse(raw.to_owned()).map_err(|_| {
            invalid(format!(
                "recovery save_receipt field is not a valid sha256 fingerprint: {field}"
            ))
        })?;
    }
    Ok(())
}

fn parse_resolved_range(value: &JsonValue) -> PlatformResult<RecoveryResolvedRange> {
    let fields = value
        .as_object()
        .ok_or_else(|| invalid("recovery resolved_range must be an object"))?;
    match required_string(fields, "kind", "recovery resolved_range")? {
        "a1" => {
            let fields = exact_object(
                value,
                &[
                    "kind",
                    "worksheet",
                    "a1_address",
                    "rows",
                    "columns",
                    "cell_count",
                ],
                "recovery resolved_range a1",
            )?;
            let worksheet = parse_worksheet(required_value(
                fields,
                "worksheet",
                "recovery resolved_range a1",
            )?)?;
            let address = required_string(fields, "a1_address", "recovery resolved_range a1")?;
            let (rows, columns, cell_count) = validate_metrics(fields, address)?;
            Ok(RecoveryResolvedRange::A1 {
                worksheet,
                a1_address: address.to_owned(),
                rows,
                columns,
                cell_count,
            })
        }
        "named_range" => {
            let fields = exact_object(
                value,
                &[
                    "kind",
                    "name",
                    "scope",
                    "a1_address",
                    "rows",
                    "columns",
                    "cell_count",
                ],
                "recovery resolved_range named_range",
            )?;
            let name = required_string(fields, "name", "recovery resolved_range named_range")?;
            validate_name(name, "named range")?;
            let scope = parse_scope(required_value(
                fields,
                "scope",
                "recovery resolved_range named_range",
            )?)?;
            let address =
                required_string(fields, "a1_address", "recovery resolved_range named_range")?;
            let (rows, columns, cell_count) = validate_metrics(fields, address)?;
            Ok(RecoveryResolvedRange::NamedRange {
                name: name.to_owned(),
                scope,
                a1_address: address.to_owned(),
                rows,
                columns,
                cell_count,
            })
        }
        _ => Err(invalid(
            "recovery resolved_range kind must be a1 or named_range",
        )),
    }
}

fn parse_worksheet(value: &JsonValue) -> PlatformResult<RecoveryWorksheet> {
    let fields = value
        .as_object()
        .ok_or_else(|| invalid("recovery resolved_range worksheet must be an object"))?;
    match required_string(fields, "kind", "recovery resolved_range worksheet")? {
        "name" => {
            let fields = exact_object(
                value,
                &["kind", "value"],
                "recovery resolved_range worksheet",
            )?;
            let name = required_string(fields, "value", "recovery resolved_range worksheet")?;
            validate_name(name, "worksheet")?;
            Ok(RecoveryWorksheet::Name(name.to_owned()))
        }
        "ordinal" => {
            let fields = exact_object(
                value,
                &["kind", "value"],
                "recovery resolved_range worksheet",
            )?;
            let ordinal = required_u64(fields, "value", "recovery resolved_range worksheet")?;
            let ordinal = u32::try_from(ordinal)
                .map_err(|_| invalid("recovery worksheet ordinal exceeds u32"))?;
            if ordinal == 0 {
                return Err(invalid(
                    "recovery worksheet ordinal must be one-based and non-zero",
                ));
            }
            Ok(RecoveryWorksheet::Ordinal(ordinal))
        }
        _ => Err(invalid(
            "recovery resolved_range worksheet kind must be name or ordinal",
        )),
    }
}

fn parse_scope(value: &JsonValue) -> PlatformResult<RecoveryNamedScope> {
    let fields = value
        .as_object()
        .ok_or_else(|| invalid("recovery resolved_range scope must be an object"))?;
    match required_string(fields, "kind", "recovery resolved_range scope")? {
        "workbook" => {
            exact_object(value, &["kind"], "recovery resolved_range scope")?;
            Ok(RecoveryNamedScope::Workbook)
        }
        "worksheet" => {
            let fields = exact_object(value, &["kind", "value"], "recovery resolved_range scope")?;
            let worksheet = required_string(fields, "value", "recovery resolved_range scope")?;
            validate_name(worksheet, "named-range worksheet scope")?;
            Ok(RecoveryNamedScope::Worksheet(worksheet.to_owned()))
        }
        _ => Err(invalid(
            "recovery resolved_range scope kind must be workbook or worksheet",
        )),
    }
}

fn validate_metrics(
    fields: &BTreeMap<String, JsonValue>,
    address: &str,
) -> PlatformResult<(u32, u32, u32)> {
    let (start_row, start_column, end_row, end_column) = parse_canonical_a1_range(address)?;
    let rows = u64::from(
        end_row
            .checked_sub(start_row)
            .and_then(|value| value.checked_add(1))
            .ok_or_else(|| invalid("recovery A1 row count overflowed"))?,
    );
    let columns = u64::from(
        end_column
            .checked_sub(start_column)
            .and_then(|value| value.checked_add(1))
            .ok_or_else(|| invalid("recovery A1 column count overflowed"))?,
    );
    let cells = rows
        .checked_mul(columns)
        .ok_or_else(|| invalid("recovery A1 cell count overflowed"))?;
    if cells == 0 || cells > MAX_RANGE_CELLS {
        return Err(invalid(
            "recovery resolved_range cell count is outside 1..=4096",
        ));
    }
    if required_u64(fields, "rows", "recovery resolved_range")? != rows
        || required_u64(fields, "columns", "recovery resolved_range")? != columns
        || required_u64(fields, "cell_count", "recovery resolved_range")? != cells
    {
        return Err(invalid(
            "recovery resolved_range metrics do not match its A1 address",
        ));
    }
    Ok((
        u32::try_from(rows).map_err(|_| invalid("recovery row count exceeds u32"))?,
        u32::try_from(columns).map_err(|_| invalid("recovery column count exceeds u32"))?,
        u32::try_from(cells).map_err(|_| invalid("recovery cell count exceeds u32"))?,
    ))
}

fn parse_canonical_a1_range(address: &str) -> PlatformResult<(u32, u32, u32, u32)> {
    let mut parts = address.split(':');
    let start = parts
        .next()
        .ok_or_else(|| invalid("recovery A1 address is empty"))?;
    let end = parts.next().unwrap_or(start);
    if parts.next().is_some() {
        return Err(invalid(
            "recovery A1 address has more than one range separator",
        ));
    }
    let (start_row, start_column) = parse_absolute_cell(start)?;
    let (end_row, end_column) = parse_absolute_cell(end)?;
    if end_row < start_row || end_column < start_column {
        return Err(invalid("recovery A1 address bounds are inverted"));
    }
    if start_row == end_row && start_column == end_column && address.contains(':') {
        return Err(invalid(
            "recovery single-cell A1 address must not use a range separator",
        ));
    }
    Ok((start_row, start_column, end_row, end_column))
}

fn parse_absolute_cell(cell: &str) -> PlatformResult<(u32, u32)> {
    let rest = cell
        .strip_prefix('$')
        .ok_or_else(|| invalid("recovery A1 cell must be absolute"))?;
    let (column, row) = rest
        .split_once('$')
        .ok_or_else(|| invalid("recovery A1 cell must contain both anchors"))?;
    Ok((parse_absolute_row(row)?, parse_absolute_column(column)?))
}

fn parse_absolute_column(column: &str) -> PlatformResult<u32> {
    if column.is_empty() || column.len() > 3 {
        return Err(invalid(
            "recovery A1 column is empty or exceeds three letters",
        ));
    }
    let mut value = 0_u32;
    for byte in column.bytes() {
        if !byte.is_ascii_uppercase() {
            return Err(invalid(
                "recovery A1 column must use canonical uppercase letters",
            ));
        }
        value = value
            .checked_mul(26)
            .and_then(|current| current.checked_add(u32::from(byte - b'A' + 1)))
            .ok_or_else(|| invalid("recovery A1 column overflowed"))?;
    }
    if !(1..=MAX_EXCEL_COLUMN).contains(&value) || column_label(value)? != column {
        return Err(invalid(
            "recovery A1 column is outside workbook bounds or not canonical",
        ));
    }
    Ok(value)
}

fn parse_absolute_row(row: &str) -> PlatformResult<u32> {
    if row.is_empty()
        || row.len() > 7
        || row.starts_with('0')
        || !row.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(invalid("recovery A1 row is not canonical digits"));
    }
    let value = row
        .parse::<u32>()
        .map_err(|_| invalid("recovery A1 row is out of range"))?;
    if !(1..=MAX_EXCEL_ROW).contains(&value) {
        return Err(invalid("recovery A1 row is outside workbook bounds"));
    }
    Ok(value)
}

fn column_label(mut column: u32) -> PlatformResult<String> {
    if !(1..=MAX_EXCEL_COLUMN).contains(&column) {
        return Err(invalid("recovery A1 column is outside workbook bounds"));
    }
    let mut bytes = Vec::new();
    while column > 0 {
        let remainder = (column - 1) % 26;
        let offset = u8::try_from(remainder)
            .map_err(|_| invalid("recovery A1 column remainder exceeds u8"))?;
        bytes.push(b'A' + offset);
        column = (column - 1) / 26;
    }
    bytes.reverse();
    String::from_utf8(bytes).map_err(|_| invalid("recovery A1 column is not valid UTF-8"))
}

fn validate_name(value: &str, label: &str) -> PlatformResult<()> {
    if value.is_empty() || value.len() > MAX_NAME_BYTES || value.contains('\0') {
        return Err(invalid(format!(
            "recovery {label} is empty, contains NUL, or exceeds 255 bytes"
        )));
    }
    Ok(())
}

fn validate_shadow_id(shadow_id: &str) -> PlatformResult<()> {
    if shadow_id.is_empty()
        || shadow_id.len() > MAX_SHADOW_ID_BYTES
        || !shadow_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(invalid(
            "recovery save_receipt shadow_id is empty, over bound, or path-like",
        ));
    }
    Ok(())
}

fn exact_object<'value>(
    value: &'value JsonValue,
    expected: &[&str],
    context: &str,
) -> PlatformResult<&'value BTreeMap<String, JsonValue>> {
    let fields = value
        .as_object()
        .ok_or_else(|| invalid(format!("{context} must be a JSON object")))?;
    if fields.len() != expected.len() || expected.iter().any(|field| !fields.contains_key(*field)) {
        return Err(invalid(format!(
            "{context} does not match its exact field set"
        )));
    }
    Ok(fields)
}

fn required_value<'value>(
    fields: &'value BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<&'value JsonValue> {
    fields
        .get(field)
        .ok_or_else(|| invalid(format!("{context} is missing field: {field}")))
}

fn required_string<'value>(
    fields: &'value BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<&'value str> {
    required_value(fields, field, context)?
        .as_str()
        .ok_or_else(|| invalid(format!("{context} field is not a string: {field}")))
}

fn required_u64(
    fields: &BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<u64> {
    required_value(fields, field, context)?
        .as_u64()
        .ok_or_else(|| {
            invalid(format!(
                "{context} field is not an unsigned integer: {field}"
            ))
        })
}

fn required_bool(
    fields: &BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<bool> {
    match required_value(fields, field, context)? {
        JsonValue::Bool(value) => Ok(*value),
        _ => Err(invalid(format!(
            "{context} field is not a boolean: {field}"
        ))),
    }
}

fn invalid(message: impl Into<String>) -> PlatformError {
    recovery_invalid(message)
}

#[cfg(test)]
#[path = "excel_save_helper_recovery_receipt_tests.rs"]
mod tests;

#[cfg(test)]
pub(super) use tests::encode_recovery_save_receipt_for_tests;
