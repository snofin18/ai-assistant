//! Request-bound validation for the private scalar-save receipt JSON.
//!
//! Responsibilities:
//! - parse the exact ADR-0120 D3 receipt object returned by a scalar executor;
//! - bind receipt id and workbook path to the accepted control request;
//! - require request selector/scalar agreement, canonical A1 addresses, and matching metrics;
//! - validate fingerprint shapes, shadow equality, bounded names, and helper time.
//!
//! Boundaries:
//! - no receipt encoding, journal write, response rendering, or executor dispatch;
//! - no coercion of malformed or semantically mismatched executor output.

use std::collections::BTreeMap;

use assistant_platform_api::{ErrorCode, Fingerprint, PlatformError, PlatformResult};

use crate::cdp::{JsonValue, parse};

use super::payload::{
    ControlPayload, ExecuteScalarSavePayload, ScalarSaveNamedRangeScope, ScalarSaveSelector,
    ScalarSaveValue, ScalarSaveWorksheetSelector,
};

const RECEIPT_FIELDS: [&str; 14] = [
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

/// Request-bound scalar-save receipt shared by the saved journal and response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedSaveReceipt {
    receipt_id: String,
    workbook_path: String,
    resolved_range: ValidatedSaveRange,
    scalar_kind: &'static str,
    scalar_readback_verified: bool,
    workbook_fingerprint_before: String,
    workbook_fingerprint_after: String,
    pre_file_sha256: String,
    post_file_sha256: String,
    shadow_id: String,
    shadow_file_sha256: String,
    value2_sha256: String,
    formula_sha256: String,
    saved_at_utc: u64,
}

impl ValidatedSaveReceipt {
    /// Returns the accepted request identifier.
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }

    /// Returns the workbook path bound to the accepted request.
    pub fn workbook_path(&self) -> &str {
        &self.workbook_path
    }

    /// Returns the validated range shape.
    pub const fn resolved_range(&self) -> &ValidatedSaveRange {
        &self.resolved_range
    }

    /// Returns the closed scalar kind label.
    pub const fn scalar_kind(&self) -> &'static str {
        self.scalar_kind
    }

    /// Returns whether scalar readback was verified.
    pub const fn scalar_readback_verified(&self) -> bool {
        self.scalar_readback_verified
    }

    /// Returns the pre-save workbook fingerprint.
    pub fn workbook_fingerprint_before(&self) -> &str {
        &self.workbook_fingerprint_before
    }

    /// Returns the post-save workbook fingerprint.
    pub fn workbook_fingerprint_after(&self) -> &str {
        &self.workbook_fingerprint_after
    }

    /// Returns the pre-save workbook file digest.
    pub fn pre_file_sha256(&self) -> &str {
        &self.pre_file_sha256
    }

    /// Returns the post-save workbook file digest.
    pub fn post_file_sha256(&self) -> &str {
        &self.post_file_sha256
    }

    /// Returns the shadow capture identifier.
    pub fn shadow_id(&self) -> &str {
        &self.shadow_id
    }

    /// Returns the shadow capture file digest.
    pub fn shadow_file_sha256(&self) -> &str {
        &self.shadow_file_sha256
    }

    /// Returns the value2 readback digest.
    pub fn value2_sha256(&self) -> &str {
        &self.value2_sha256
    }

    /// Returns the formula readback digest.
    pub fn formula_sha256(&self) -> &str {
        &self.formula_sha256
    }

    /// Returns the UTC save timestamp in seconds.
    pub const fn saved_at_utc(&self) -> u64 {
        self.saved_at_utc
    }
}

/// Validated structured range retained in one accepted receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedSaveRange {
    A1 {
        worksheet: ValidatedWorksheet,
        a1_address: String,
        rows: u32,
        columns: u32,
        cell_count: u32,
    },
    NamedRange {
        name: String,
        scope: ValidatedNamedScope,
        a1_address: String,
        rows: u32,
        columns: u32,
        cell_count: u32,
    },
}

/// Validated worksheet selector in an A1 receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedWorksheet {
    Name(String),
    Ordinal(u32),
}

/// Validated named-range scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedNamedScope {
    Workbook,
    Worksheet(String),
}

pub(super) fn validate_optional_accepted_save_receipt_json(
    raw: Option<&str>,
    expected_request_id: &str,
    payload: &ControlPayload<'_>,
    bound_workbook_path: &str,
) -> PlatformResult<Option<ValidatedSaveReceipt>> {
    match (raw, payload) {
        (None, _) => Ok(None),
        (Some(raw), ControlPayload::ExecuteScalarSave(request)) => {
            validate_accepted_save_receipt(raw, expected_request_id, request, bound_workbook_path)
                .map(Some)
        }
        (Some(_), _) => Err(receipt_invalid(
            "Excel save-helper returned a receipt for a non-scalar-save request",
        )),
    }
}

#[cfg(test)]
/// Validates one receipt through the production control validator for a fixed
/// 2x2 Sheet1 text request.
///
/// Returns the validated JSON value. This test-only helper has no side effects
/// and is idempotent; malformed or request-mismatched receipts return
/// `VerifyFailed`.
pub fn validate_encoded_a1_text_2x2_receipt_for_test(
    raw: &str,
    request_id: &str,
    workbook_path: &str,
) -> PlatformResult<ValidatedSaveReceipt> {
    let payload = ControlPayload::ExecuteScalarSave(ExecuteScalarSavePayload {
        workbook_path,
        selector: ScalarSaveSelector::A1 {
            worksheet: ScalarSaveWorksheetSelector::Name("Sheet1"),
            start_row: 1,
            start_column: 1,
            end_row: 2,
            end_column: 2,
        },
        scalar: ScalarSaveValue::Text("TASK-461"),
    });
    validate_optional_accepted_save_receipt_json(Some(raw), request_id, &payload, workbook_path)?
        .ok_or_else(|| receipt_invalid("test receipt unexpectedly produced no validated value"))
}

fn validate_accepted_save_receipt(
    raw: &str,
    expected_request_id: &str,
    request: &ExecuteScalarSavePayload<'_>,
    bound_workbook_path: &str,
) -> PlatformResult<ValidatedSaveReceipt> {
    let value = parse(raw.as_bytes())
        .map_err(|_| receipt_invalid("Excel save-helper receipt JSON is malformed"))?;
    let fields = value
        .as_object()
        .ok_or_else(|| receipt_invalid("Excel save-helper receipt must be a JSON object"))?;
    exact_fields(fields, &RECEIPT_FIELDS, "Excel save-helper receipt")?;
    validate_identity(
        fields,
        expected_request_id,
        request.workbook_path,
        bound_workbook_path,
    )?;
    let scalar_kind = validate_scalar(fields, &request.scalar)?;
    let digests = validate_digest_fields(fields)?;
    let shadow_id = validate_shadow_id(fields)?;
    let saved_at_utc = validate_saved_at(fields)?;
    let resolved_range = validate_request_range(fields, &request.selector)?;
    Ok(ValidatedSaveReceipt {
        receipt_id: expected_request_id.to_owned(),
        workbook_path: request.workbook_path.to_owned(),
        resolved_range,
        scalar_kind,
        scalar_readback_verified: true,
        workbook_fingerprint_before: digests.workbook_fingerprint_before,
        workbook_fingerprint_after: digests.workbook_fingerprint_after,
        pre_file_sha256: digests.pre_file_sha256,
        post_file_sha256: digests.post_file_sha256,
        shadow_id,
        shadow_file_sha256: digests.shadow_file_sha256,
        value2_sha256: digests.value2_sha256,
        formula_sha256: digests.formula_sha256,
        saved_at_utc,
    })
}

fn validate_identity(
    fields: &BTreeMap<String, JsonValue>,
    expected_request_id: &str,
    request_workbook_path: &str,
    bound_workbook_path: &str,
) -> PlatformResult<()> {
    if required_string(fields, "receipt_id", "receipt")? != expected_request_id {
        return Err(receipt_invalid(
            "Excel save-helper receipt_id does not equal the accepted request_id",
        ));
    }
    if request_workbook_path != bound_workbook_path {
        return Err(receipt_invalid(
            "Excel save-helper request workbook path drifted from the bound session",
        ));
    }
    if required_string(fields, "workbook_path", "receipt")? != request_workbook_path {
        return Err(receipt_invalid(
            "Excel save-helper receipt workbook_path does not equal the request workbook",
        ));
    }
    Ok(())
}

fn validate_scalar(
    fields: &BTreeMap<String, JsonValue>,
    scalar: &ScalarSaveValue<'_>,
) -> PlatformResult<&'static str> {
    let expected = match scalar {
        ScalarSaveValue::Blank => "blank",
        ScalarSaveValue::Boolean(_) => "boolean",
        ScalarSaveValue::Number(_) => "number",
        ScalarSaveValue::Text(_) => "text",
    };
    if required_string(fields, "scalar_kind", "receipt")? != expected {
        return Err(receipt_invalid(
            "Excel save-helper receipt scalar_kind does not equal the request scalar",
        ));
    }
    if !matches!(
        fields.get("scalar_readback_verified"),
        Some(JsonValue::Bool(true))
    ) {
        return Err(receipt_invalid(
            "Excel save-helper receipt scalar_readback_verified must be true",
        ));
    }
    Ok(expected)
}

struct ReceiptDigests {
    workbook_fingerprint_before: String,
    workbook_fingerprint_after: String,
    pre_file_sha256: String,
    post_file_sha256: String,
    shadow_file_sha256: String,
    value2_sha256: String,
    formula_sha256: String,
}

fn validate_digest_fields(fields: &BTreeMap<String, JsonValue>) -> PlatformResult<ReceiptDigests> {
    for field in FINGERPRINT_FIELDS {
        validate_fingerprint(required_string(fields, field, "receipt")?)?;
    }
    let pre_file_sha256 = required_string(fields, "pre_file_sha256", "receipt")?.to_owned();
    let shadow_file_sha256 = required_string(fields, "shadow_file_sha256", "receipt")?.to_owned();
    if shadow_file_sha256 != pre_file_sha256 {
        return Err(receipt_invalid(
            "Excel save-helper receipt shadow_file_sha256 differs from pre_file_sha256",
        ));
    }
    Ok(ReceiptDigests {
        workbook_fingerprint_before: required_string(
            fields,
            "workbook_fingerprint_before",
            "receipt",
        )?
        .to_owned(),
        workbook_fingerprint_after: required_string(
            fields,
            "workbook_fingerprint_after",
            "receipt",
        )?
        .to_owned(),
        pre_file_sha256,
        post_file_sha256: required_string(fields, "post_file_sha256", "receipt")?.to_owned(),
        shadow_file_sha256,
        value2_sha256: required_string(fields, "value2_sha256", "receipt")?.to_owned(),
        formula_sha256: required_string(fields, "formula_sha256", "receipt")?.to_owned(),
    })
}

fn validate_shadow_id(fields: &BTreeMap<String, JsonValue>) -> PlatformResult<String> {
    let shadow_id = required_string(fields, "shadow_id", "receipt")?;
    if shadow_id.is_empty()
        || shadow_id.len() > MAX_SHADOW_ID_BYTES
        || !shadow_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(receipt_invalid(
            "Excel save-helper receipt shadow_id is empty, over bound, or path-like",
        ));
    }
    Ok(shadow_id.to_owned())
}

fn validate_saved_at(fields: &BTreeMap<String, JsonValue>) -> PlatformResult<u64> {
    let saved_at_utc = required_u64(fields, "saved_at_utc", "receipt")?;
    if saved_at_utc == 0 {
        return Err(receipt_invalid(
            "Excel save-helper receipt saved_at_utc must be nonzero",
        ));
    }
    Ok(saved_at_utc)
}

fn validate_request_range(
    receipt: &BTreeMap<String, JsonValue>,
    selector: &ScalarSaveSelector<'_>,
) -> PlatformResult<ValidatedSaveRange> {
    let range = required_object(receipt, "resolved_range", "receipt")?;
    match selector {
        ScalarSaveSelector::A1 {
            worksheet,
            start_row,
            start_column,
            end_row,
            end_column,
        } => validate_a1_range(
            range,
            worksheet,
            (*start_row, *start_column, *end_row, *end_column),
        ),
        ScalarSaveSelector::NamedRange { name, scope } => validate_named_range(range, name, scope),
    }
}

fn validate_a1_range(
    range: &BTreeMap<String, JsonValue>,
    worksheet: &ScalarSaveWorksheetSelector<'_>,
    bounds: (u32, u32, u32, u32),
) -> PlatformResult<ValidatedSaveRange> {
    if required_string(range, "kind", "resolved_range")? != "a1" {
        return Err(receipt_invalid(
            "Excel save-helper receipt resolved_range kind does not match A1 request",
        ));
    }
    exact_fields(
        range,
        &[
            "kind",
            "worksheet",
            "a1_address",
            "rows",
            "columns",
            "cell_count",
        ],
        "resolved_range a1",
    )?;
    let worksheet = validate_worksheet(
        required_object(range, "worksheet", "resolved_range a1")?,
        worksheet,
    )?;
    let expected_address = canonical_a1_address(bounds)?;
    let address = required_string(range, "a1_address", "resolved_range a1")?;
    if address != expected_address {
        return Err(receipt_invalid(
            "Excel save-helper receipt a1_address does not match the request selector",
        ));
    }
    let (rows, columns, cell_count) = validate_metrics_against_address(range, address)?;
    Ok(ValidatedSaveRange::A1 {
        worksheet,
        a1_address: address.to_owned(),
        rows,
        columns,
        cell_count,
    })
}

fn validate_named_range(
    range: &BTreeMap<String, JsonValue>,
    expected_name: &str,
    expected_scope: &ScalarSaveNamedRangeScope<'_>,
) -> PlatformResult<ValidatedSaveRange> {
    if required_string(range, "kind", "resolved_range")? != "named_range" {
        return Err(receipt_invalid(
            "Excel save-helper receipt resolved_range kind does not match named-range request",
        ));
    }
    exact_fields(
        range,
        &[
            "kind",
            "name",
            "scope",
            "a1_address",
            "rows",
            "columns",
            "cell_count",
        ],
        "resolved_range named_range",
    )?;
    let name = required_string(range, "name", "resolved_range named_range")?;
    validate_name(name, "named range")?;
    if name != expected_name {
        return Err(receipt_invalid(
            "Excel save-helper receipt named-range name does not match the request",
        ));
    }
    let scope = validate_scope(
        required_object(range, "scope", "resolved_range named_range")?,
        expected_scope,
    )?;
    let address = required_string(range, "a1_address", "resolved_range named_range")?;
    let (rows, columns, cell_count) = validate_metrics_against_address(range, address)?;
    Ok(ValidatedSaveRange::NamedRange {
        name: name.to_owned(),
        scope,
        a1_address: address.to_owned(),
        rows,
        columns,
        cell_count,
    })
}

fn validate_worksheet(
    fields: &BTreeMap<String, JsonValue>,
    expected: &ScalarSaveWorksheetSelector<'_>,
) -> PlatformResult<ValidatedWorksheet> {
    exact_fields(fields, &["kind", "value"], "resolved_range a1 worksheet")?;
    let kind = required_string(fields, "kind", "resolved_range a1 worksheet")?;
    match expected {
        ScalarSaveWorksheetSelector::Name(name) => {
            validate_name(name, "worksheet")?;
            if kind != "name"
                || required_string(fields, "value", "resolved_range a1 worksheet")? != *name
            {
                return Err(receipt_invalid(
                    "Excel save-helper receipt worksheet name does not match the request",
                ));
            }
            Ok(ValidatedWorksheet::Name((*name).to_owned()))
        }
        ScalarSaveWorksheetSelector::Ordinal(ordinal) => {
            if kind != "ordinal"
                || required_u64(fields, "value", "resolved_range a1 worksheet")?
                    != u64::from(*ordinal)
            {
                return Err(receipt_invalid(
                    "Excel save-helper receipt worksheet ordinal does not match the request",
                ));
            }
            Ok(ValidatedWorksheet::Ordinal(*ordinal))
        }
    }
}

fn validate_scope(
    fields: &BTreeMap<String, JsonValue>,
    expected: &ScalarSaveNamedRangeScope<'_>,
) -> PlatformResult<ValidatedNamedScope> {
    match expected {
        ScalarSaveNamedRangeScope::Workbook => {
            exact_fields(fields, &["kind"], "resolved_range named workbook scope")?;
            if required_string(fields, "kind", "resolved_range named workbook scope")? != "workbook"
            {
                return Err(receipt_invalid(
                    "Excel save-helper receipt named scope does not match workbook request",
                ));
            }
            Ok(ValidatedNamedScope::Workbook)
        }
        ScalarSaveNamedRangeScope::Worksheet(sheet) => {
            exact_fields(
                fields,
                &["kind", "value"],
                "resolved_range named worksheet scope",
            )?;
            validate_name(sheet, "named-range worksheet scope")?;
            if required_string(fields, "kind", "resolved_range named worksheet scope")?
                != "worksheet"
                || required_string(fields, "value", "resolved_range named worksheet scope")?
                    != *sheet
            {
                return Err(receipt_invalid(
                    "Excel save-helper receipt named scope does not match worksheet request",
                ));
            }
            Ok(ValidatedNamedScope::Worksheet((*sheet).to_owned()))
        }
    }
}

fn validate_metrics_against_address(
    fields: &BTreeMap<String, JsonValue>,
    address: &str,
) -> PlatformResult<(u32, u32, u32)> {
    let (expected_rows, expected_columns, expected_cells) = expected_metrics_from_address(address)?;
    if required_u64(fields, "rows", "resolved_range")? != expected_rows
        || required_u64(fields, "columns", "resolved_range")? != expected_columns
        || required_u64(fields, "cell_count", "resolved_range")? != expected_cells
    {
        return Err(receipt_invalid(
            "Excel save-helper receipt range metrics do not match its A1 address",
        ));
    }
    Ok((
        u32::try_from(expected_rows)
            .map_err(|_| receipt_invalid("Excel receipt rows exceed u32"))?,
        u32::try_from(expected_columns)
            .map_err(|_| receipt_invalid("Excel receipt columns exceed u32"))?,
        u32::try_from(expected_cells)
            .map_err(|_| receipt_invalid("Excel receipt cell count exceeds u32"))?,
    ))
}

fn expected_metrics_from_address(address: &str) -> PlatformResult<(u64, u64, u64)> {
    let (start_row, start_column, end_row, end_column) = parse_canonical_a1_range(address)?;
    let expected_rows = u64::from(
        end_row
            .checked_sub(start_row)
            .and_then(|rows| rows.checked_add(1))
            .ok_or_else(|| receipt_invalid("Excel receipt A1 rows overflowed"))?,
    );
    let expected_columns = u64::from(
        end_column
            .checked_sub(start_column)
            .and_then(|columns| columns.checked_add(1))
            .ok_or_else(|| receipt_invalid("Excel receipt A1 columns overflowed"))?,
    );
    let expected_cells = expected_rows
        .checked_mul(expected_columns)
        .ok_or_else(|| receipt_invalid("Excel receipt A1 cell count overflowed"))?;
    if expected_cells == 0 || expected_cells > MAX_RANGE_CELLS {
        return Err(receipt_invalid(
            "Excel receipt A1 range is empty or exceeds 4096 cells",
        ));
    }
    Ok((expected_rows, expected_columns, expected_cells))
}

fn canonical_a1_address(bounds: (u32, u32, u32, u32)) -> PlatformResult<String> {
    let (start_row, start_column, end_row, end_column) = bounds;
    validate_bounds(start_row, start_column, end_row, end_column)?;
    let start = format!("${}${start_row}", column_label(start_column)?);
    if start_row == end_row && start_column == end_column {
        return Ok(start);
    }
    Ok(format!("{start}:${}${end_row}", column_label(end_column)?))
}

fn validate_bounds(
    start_row: u32,
    start_column: u32,
    end_row: u32,
    end_column: u32,
) -> PlatformResult<()> {
    if start_row == 0
        || start_column == 0
        || end_row < start_row
        || end_column < start_column
        || end_row > MAX_EXCEL_ROW
        || end_column > MAX_EXCEL_COLUMN
    {
        return Err(receipt_invalid(
            "Excel request bounds are outside workbook limits or inverted",
        ));
    }
    Ok(())
}

fn parse_canonical_a1_range(address: &str) -> PlatformResult<(u32, u32, u32, u32)> {
    let mut parts = address.split(':');
    let start = parts
        .next()
        .ok_or_else(|| receipt_invalid("Excel receipt A1 address is empty"))?;
    let end = parts.next().unwrap_or(start);
    if parts.next().is_some() {
        return Err(receipt_invalid(
            "Excel receipt A1 address has more than one range separator",
        ));
    }
    let (start_row, start_column) = parse_absolute_cell(start)?;
    let (end_row, end_column) = parse_absolute_cell(end)?;
    if end_row < start_row || end_column < start_column {
        return Err(receipt_invalid(
            "Excel receipt A1 address bounds are inverted",
        ));
    }
    if start_row == end_row && start_column == end_column && address.contains(':') {
        return Err(receipt_invalid(
            "Excel receipt single-cell A1 address must not use a range separator",
        ));
    }
    Ok((start_row, start_column, end_row, end_column))
}

fn parse_absolute_cell(cell: &str) -> PlatformResult<(u32, u32)> {
    let rest = cell
        .strip_prefix('$')
        .ok_or_else(|| receipt_invalid("Excel receipt A1 cell must be absolute"))?;
    let (column, row) = rest
        .split_once('$')
        .ok_or_else(|| receipt_invalid("Excel receipt A1 cell must contain both anchors"))?;
    let column_index = parse_absolute_column(column)?;
    let row_index = parse_absolute_row(row)?;
    Ok((row_index, column_index))
}

fn parse_absolute_column(column: &str) -> PlatformResult<u32> {
    if column.is_empty() || column.len() > 3 {
        return Err(receipt_invalid(
            "Excel receipt A1 column is empty or exceeds three letters",
        ));
    }
    let mut column_index = 0_u32;
    for byte in column.bytes() {
        if !byte.is_ascii_uppercase() {
            return Err(receipt_invalid(
                "Excel receipt A1 column must use canonical uppercase letters",
            ));
        }
        column_index = column_index
            .checked_mul(26)
            .and_then(|value| value.checked_add(u32::from(byte - b'A' + 1)))
            .ok_or_else(|| receipt_invalid("Excel receipt A1 column overflowed"))?;
    }
    if !(1..=MAX_EXCEL_COLUMN).contains(&column_index) || column_label(column_index)? != column {
        return Err(receipt_invalid(
            "Excel receipt A1 column is outside workbook bounds or not canonical",
        ));
    }
    Ok(column_index)
}

fn parse_absolute_row(row: &str) -> PlatformResult<u32> {
    if row.is_empty()
        || row.len() > 7
        || row.starts_with('0')
        || !row.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(receipt_invalid(
            "Excel receipt A1 row is not canonical digits",
        ));
    }
    let row_index = row
        .parse::<u32>()
        .map_err(|_| receipt_invalid("Excel receipt A1 row is out of range"))?;
    if !(1..=MAX_EXCEL_ROW).contains(&row_index) {
        return Err(receipt_invalid(
            "Excel receipt A1 row is outside workbook bounds",
        ));
    }
    Ok(row_index)
}

fn column_label(mut column: u32) -> PlatformResult<String> {
    if !(1..=MAX_EXCEL_COLUMN).contains(&column) {
        return Err(receipt_invalid("Excel column is outside workbook bounds"));
    }
    let mut bytes = Vec::new();
    while column > 0 {
        let remainder = ((column - 1) % 26) as u8;
        bytes.push(b'A' + remainder);
        column = (column - 1) / 26;
    }
    bytes.reverse();
    String::from_utf8(bytes).map_err(|_| receipt_invalid("Excel column label is not valid UTF-8"))
}

fn validate_name(value: &str, label: &str) -> PlatformResult<()> {
    if value.is_empty() || value.len() > MAX_NAME_BYTES || value.contains('\0') {
        return Err(receipt_invalid(format!(
            "Excel save-helper receipt {label} is empty, contains NUL, or exceeds 255 bytes"
        )));
    }
    Ok(())
}

fn validate_fingerprint(value: &str) -> PlatformResult<()> {
    Fingerprint::parse(value.to_owned())
        .map(|_| ())
        .map_err(|_| receipt_invalid("Excel save-helper receipt fingerprint shape is invalid"))
}

fn exact_fields(
    fields: &BTreeMap<String, JsonValue>,
    expected: &[&str],
    context: &str,
) -> PlatformResult<()> {
    if fields.len() != expected.len() || expected.iter().any(|field| !fields.contains_key(*field)) {
        return Err(receipt_invalid(format!(
            "{context} does not match its exact field set"
        )));
    }
    Ok(())
}

fn required_object<'value>(
    fields: &'value BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<&'value BTreeMap<String, JsonValue>> {
    fields
        .get(field)
        .and_then(JsonValue::as_object)
        .ok_or_else(|| receipt_invalid(format!("{context} field is not an object: {field}")))
}

fn required_string<'value>(
    fields: &'value BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<&'value str> {
    fields
        .get(field)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| receipt_invalid(format!("{context} field is not a string: {field}")))
}

fn required_u64(
    fields: &BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<u64> {
    fields
        .get(field)
        .and_then(JsonValue::as_u64)
        .ok_or_else(|| receipt_invalid(format!("{context} field is not a u64: {field}")))
}

fn receipt_invalid(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::VerifyFailed, message)
}
