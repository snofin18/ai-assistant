//! Exact ADR-0120 save-receipt parsing and Host-side binding validation.
//!
//! The helper receipt is untrusted input. This module validates its closed shape,
//! request/workbook/scalar binding, digest/shadow equality, and resolved range before
//! the handler can publish any model-visible projection.

use assistant_platform_api::Fingerprint;
use assistant_undo::ContentDigest;
use serde_json::{Map, Value};

use super::files::content_digest_from_fingerprint;
use super::model::{
    ExcelT22Error, ExcelT22NamedRangeScope, ExcelT22Scalar, ExcelT22Selector,
    ExcelT22WorksheetSelector, MAX_EXCEL_COLUMN, MAX_EXCEL_ROW, MAX_RANGE_CELLS, fatal,
    scalar_kind_name, validate_a1_bounds, verify_failed,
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

/// Validated helper save receipt retained only in Host-private state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelT22SaveReceipt {
    pub(crate) receipt_id: String,
    pub(crate) workbook_path: String,
    pub(crate) resolved_range: Value,
    pub(crate) scalar_kind: String,
    pub(crate) scalar_readback_verified: bool,
    pub(crate) workbook_fingerprint_before: String,
    pub(crate) workbook_fingerprint_after: String,
    pub(crate) pre_file_sha256: String,
    pub(crate) post_file_sha256: String,
    pub(crate) shadow_id: String,
    pub(crate) shadow_file_sha256: String,
    pub(crate) value2_sha256: String,
    pub(crate) formula_sha256: String,
    pub(crate) saved_at_utc: u64,
}

pub struct ValidatedReceiptBinding {
    pub workbook_fingerprint_before: Fingerprint,
    pub workbook_fingerprint_after: Fingerprint,
    pub pre_file_digest: ContentDigest,
    pub post_file_digest: ContentDigest,
}

impl ExcelT22SaveReceipt {
    /// Parses a helper receipt JSON string with the exact ADR-0120 field set.
    ///
    /// # Errors
    ///
    /// Returns `Fatal` for malformed JSON, wrong field types, unknown fields, or
    /// missing fields; returns `VerifyFailed` for an invalid shadow identifier or
    /// zero timestamp.
    pub fn from_json_str(raw: &str) -> Result<Self, ExcelT22Error> {
        let value: Value = serde_json::from_str(raw)
            .map_err(|error| fatal(format!("helper save_receipt JSON is malformed: {error}")))?;
        let object = value
            .as_object()
            .ok_or_else(|| fatal("helper save_receipt must be a JSON object"))?;
        exact_fields(object, &RECEIPT_FIELDS, "helper save_receipt")?;
        let receipt_id = string_field(object, "receipt_id", "helper save_receipt")?;
        let workbook_path = string_field(object, "workbook_path", "helper save_receipt")?;
        let scalar_kind = string_field(object, "scalar_kind", "helper save_receipt")?;
        let scalar_readback_verified = object
            .get("scalar_readback_verified")
            .and_then(Value::as_bool)
            .ok_or_else(|| {
                fatal("helper save_receipt.scalar_readback_verified must be a boolean")
            })?;
        let workbook_fingerprint_before =
            string_field(object, "workbook_fingerprint_before", "helper save_receipt")?;
        let workbook_fingerprint_after =
            string_field(object, "workbook_fingerprint_after", "helper save_receipt")?;
        let pre_file_sha256 = string_field(object, "pre_file_sha256", "helper save_receipt")?;
        let post_file_sha256 = string_field(object, "post_file_sha256", "helper save_receipt")?;
        let shadow_id = string_field(object, "shadow_id", "helper save_receipt")?;
        let shadow_file_sha256 = string_field(object, "shadow_file_sha256", "helper save_receipt")?;
        let value2_sha256 = string_field(object, "value2_sha256", "helper save_receipt")?;
        let formula_sha256 = string_field(object, "formula_sha256", "helper save_receipt")?;
        let saved_at_utc = object
            .get("saved_at_utc")
            .and_then(Value::as_u64)
            .ok_or_else(|| fatal("helper save_receipt.saved_at_utc must be an integer"))?;
        if saved_at_utc == 0 {
            return Err(verify_failed(
                "helper save_receipt.saved_at_utc must be non-zero",
            ));
        }
        validate_shadow_id(&shadow_id)?;
        let resolved_range = object
            .get("resolved_range")
            .filter(|value| value.is_object())
            .cloned()
            .ok_or_else(|| fatal("helper save_receipt.resolved_range must be an object"))?;
        Ok(Self {
            receipt_id,
            workbook_path,
            resolved_range,
            scalar_kind,
            scalar_readback_verified,
            workbook_fingerprint_before,
            workbook_fingerprint_after,
            pre_file_sha256,
            post_file_sha256,
            shadow_id,
            shadow_file_sha256,
            value2_sha256,
            formula_sha256,
            saved_at_utc,
        })
    }

    pub fn validate_binding(
        &self,
        expected_workbook_path: &str,
        selector: &ExcelT22Selector,
        scalar: &ExcelT22Scalar,
    ) -> Result<ValidatedReceiptBinding, ExcelT22Error> {
        if !receipt_id_is_valid(&self.receipt_id) {
            return Err(verify_failed("helper receipt_id is empty or oversized"));
        }
        if !workbook_paths_match(&self.workbook_path, expected_workbook_path) {
            return Err(verify_failed(
                "helper receipt workbook_path differs from the bound session workbook",
            ));
        }
        if self.scalar_kind != scalar_kind_name(scalar) {
            return Err(verify_failed(
                "helper receipt scalar_kind differs from the requested scalar",
            ));
        }
        if !self.scalar_readback_verified {
            return Err(verify_failed(
                "helper receipt did not verify scalar readback",
            ));
        }
        let workbook_fingerprint_before = parse_receipt_fingerprint(
            "workbook_fingerprint_before",
            &self.workbook_fingerprint_before,
        )?;
        let workbook_fingerprint_after = parse_receipt_fingerprint(
            "workbook_fingerprint_after",
            &self.workbook_fingerprint_after,
        )?;
        let pre_file = parse_receipt_fingerprint("pre_file_sha256", &self.pre_file_sha256)?;
        let post_file = parse_receipt_fingerprint("post_file_sha256", &self.post_file_sha256)?;
        let shadow_file =
            parse_receipt_fingerprint("shadow_file_sha256", &self.shadow_file_sha256)?;
        let _value2 = parse_receipt_fingerprint("value2_sha256", &self.value2_sha256)?;
        let _formula = parse_receipt_fingerprint("formula_sha256", &self.formula_sha256)?;
        if shadow_file != pre_file {
            return Err(verify_failed(
                "helper receipt shadow digest differs from pre-save digest",
            ));
        }
        validate_resolved_range(&self.resolved_range, selector)?;
        Ok(ValidatedReceiptBinding {
            workbook_fingerprint_before,
            workbook_fingerprint_after,
            pre_file_digest: content_digest_from_fingerprint(&pre_file)?,
            post_file_digest: content_digest_from_fingerprint(&post_file)?,
        })
    }
}

fn exact_fields(
    object: &Map<String, Value>,
    expected: &[&str],
    shape: &str,
) -> Result<(), ExcelT22Error> {
    if let Some(extra) = object.keys().find(|key| !expected.contains(&key.as_str())) {
        return Err(fatal(format!("{shape} contains unknown field `{extra}`")));
    }
    if let Some(missing) = expected.iter().find(|key| !object.contains_key(**key)) {
        return Err(fatal(format!("{shape} is missing field `{missing}`")));
    }
    Ok(())
}

fn string_field(
    object: &Map<String, Value>,
    field: &str,
    shape: &str,
) -> Result<String, ExcelT22Error> {
    let value = object
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| fatal(format!("{shape}.{field} must be a string")))?;
    if value.is_empty() || value.len() > 32_768 {
        return Err(fatal(format!(
            "{shape}.{field} must be non-empty and bounded"
        )));
    }
    Ok(value.to_owned())
}

fn receipt_id_is_valid(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && !value.chars().any(char::is_control)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn validate_shadow_id(value: &str) -> Result<(), ExcelT22Error> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(verify_failed("helper receipt shadow_id is invalid"));
    }
    Ok(())
}

fn parse_receipt_fingerprint(field: &str, value: &str) -> Result<Fingerprint, ExcelT22Error> {
    Fingerprint::parse(value.to_owned())
        .map_err(|error| verify_failed(format!("helper receipt {field} is invalid: {error}")))
}

fn workbook_paths_match(actual: &str, expected: &str) -> bool {
    #[cfg(windows)]
    {
        actual
            .replace('/', "\\")
            .eq_ignore_ascii_case(&expected.replace('/', "\\"))
    }
    #[cfg(not(windows))]
    {
        actual == expected
    }
}

fn validate_resolved_range(
    value: &Value,
    selector: &ExcelT22Selector,
) -> Result<(), ExcelT22Error> {
    let object = value
        .as_object()
        .ok_or_else(|| verify_failed("helper resolved_range must be an object"))?;
    match selector {
        ExcelT22Selector::A1 {
            worksheet,
            start_row,
            start_column,
            end_row,
            end_column,
        } => validate_a1_resolved_range(
            object,
            worksheet,
            (*start_row, *start_column, *end_row, *end_column),
        ),
        ExcelT22Selector::NamedRange { name, scope } => {
            validate_named_range_resolved_range(object, name, scope)
        }
    }
}

fn validate_a1_resolved_range(
    object: &Map<String, Value>,
    worksheet: &ExcelT22WorksheetSelector,
    bounds: (u32, u32, u32, u32),
) -> Result<(), ExcelT22Error> {
    exact_fields(
        object,
        &[
            "kind",
            "worksheet",
            "a1_address",
            "rows",
            "columns",
            "cell_count",
        ],
        "helper resolved_range",
    )?;
    if object.get("kind").and_then(Value::as_str) != Some("a1") {
        return Err(verify_failed(
            "helper resolved_range.kind differs from the A1 request",
        ));
    }
    validate_worksheet_value(
        object
            .get("worksheet")
            .ok_or_else(|| verify_failed("helper resolved_range.worksheet is missing"))?,
        worksheet,
    )?;
    let (start_row, start_column, end_row, end_column) = bounds;
    let expected_address = canonical_a1_address(start_row, start_column, end_row, end_column)?;
    if object.get("a1_address").and_then(Value::as_str) != Some(expected_address.as_str()) {
        return Err(verify_failed(
            "helper resolved_range.a1_address differs from the request",
        ));
    }
    let rows = u64::from(end_row - start_row) + 1;
    let columns = u64::from(end_column - start_column) + 1;
    validate_range_metrics(object, rows, columns, rows * columns)
}

fn validate_named_range_resolved_range(
    object: &Map<String, Value>,
    name: &str,
    scope: &ExcelT22NamedRangeScope,
) -> Result<(), ExcelT22Error> {
    exact_fields(
        object,
        &[
            "kind",
            "name",
            "scope",
            "a1_address",
            "rows",
            "columns",
            "cell_count",
        ],
        "helper resolved_range",
    )?;
    if object.get("kind").and_then(Value::as_str) != Some("named_range") {
        return Err(verify_failed(
            "helper resolved_range.kind differs from the named-range request",
        ));
    }
    if object.get("name").and_then(Value::as_str) != Some(name) {
        return Err(verify_failed(
            "helper resolved_range.name differs from the request",
        ));
    }
    validate_scope_value(
        object
            .get("scope")
            .ok_or_else(|| verify_failed("helper resolved_range.scope is missing"))?,
        scope,
    )?;
    let address = object
        .get("a1_address")
        .and_then(Value::as_str)
        .ok_or_else(|| verify_failed("helper resolved_range.a1_address must be a string"))?;
    let (start_row, start_column, end_row, end_column) = parse_canonical_a1_range(address)?;
    validate_a1_bounds(start_row, start_column, end_row, end_column).map_err(|error| {
        verify_failed(format!("helper resolved_range address is invalid: {error}"))
    })?;
    let rows = u64::from(end_row - start_row) + 1;
    let columns = u64::from(end_column - start_column) + 1;
    validate_range_metrics(object, rows, columns, rows * columns)
}

fn validate_range_metrics(
    object: &Map<String, Value>,
    rows: u64,
    columns: u64,
    cells: u64,
) -> Result<(), ExcelT22Error> {
    if object.get("rows").and_then(Value::as_u64) != Some(rows)
        || object.get("columns").and_then(Value::as_u64) != Some(columns)
        || object.get("cell_count").and_then(Value::as_u64) != Some(cells)
        || cells == 0
        || cells > MAX_RANGE_CELLS
    {
        return Err(verify_failed(
            "helper resolved_range metrics differ from its canonical address",
        ));
    }
    Ok(())
}

fn validate_worksheet_value(
    value: &Value,
    expected: &ExcelT22WorksheetSelector,
) -> Result<(), ExcelT22Error> {
    let object = value
        .as_object()
        .ok_or_else(|| verify_failed("helper resolved_range.worksheet must be an object"))?;
    exact_fields(
        object,
        &["kind", "value"],
        "helper resolved_range.worksheet",
    )
    .map_err(|_| verify_failed("helper resolved_range.worksheet shape is invalid"))?;
    match expected {
        ExcelT22WorksheetSelector::Name(name) => {
            if object.get("kind").and_then(Value::as_str) != Some("name")
                || object.get("value").and_then(Value::as_str) != Some(name.as_str())
            {
                return Err(verify_failed(
                    "helper resolved_range worksheet differs from the request",
                ));
            }
        }
        ExcelT22WorksheetSelector::Ordinal(ordinal) => {
            if object.get("kind").and_then(Value::as_str) != Some("ordinal")
                || object.get("value").and_then(Value::as_u64) != Some(u64::from(*ordinal))
            {
                return Err(verify_failed(
                    "helper resolved_range worksheet ordinal differs from the request",
                ));
            }
        }
    }
    Ok(())
}

fn validate_scope_value(
    value: &Value,
    expected: &ExcelT22NamedRangeScope,
) -> Result<(), ExcelT22Error> {
    let object = value
        .as_object()
        .ok_or_else(|| verify_failed("helper resolved_range.scope must be an object"))?;
    match expected {
        ExcelT22NamedRangeScope::Workbook => {
            exact_fields(object, &["kind"], "helper resolved_range.scope")
                .map_err(|_| verify_failed("helper resolved_range.scope shape is invalid"))?;
            if object.get("kind").and_then(Value::as_str) != Some("workbook") {
                return Err(verify_failed(
                    "helper resolved_range scope differs from workbook scope",
                ));
            }
        }
        ExcelT22NamedRangeScope::Worksheet(name) => {
            exact_fields(object, &["kind", "value"], "helper resolved_range.scope")
                .map_err(|_| verify_failed("helper resolved_range.scope shape is invalid"))?;
            if object.get("kind").and_then(Value::as_str) != Some("worksheet")
                || object.get("value").and_then(Value::as_str) != Some(name.as_str())
            {
                return Err(verify_failed(
                    "helper resolved_range scope differs from worksheet scope",
                ));
            }
        }
    }
    Ok(())
}

fn canonical_a1_address(
    start_row: u32,
    start_column: u32,
    end_row: u32,
    end_column: u32,
) -> Result<String, ExcelT22Error> {
    validate_a1_bounds(start_row, start_column, end_row, end_column)?;
    let start = format!("${}${start_row}", column_label(start_column)?);
    if start_row == end_row && start_column == end_column {
        return Ok(start);
    }
    let end = format!("${}${end_row}", column_label(end_column)?);
    Ok(format!("{start}:{end}"))
}

fn column_label(mut column: u32) -> Result<String, ExcelT22Error> {
    if column == 0 || column > MAX_EXCEL_COLUMN {
        return Err(verify_failed("A1 column is outside Excel bounds"));
    }
    let mut letters = Vec::new();
    while column > 0 {
        let digit = (column - 1) % 26;
        let letter = u8::try_from(digit)
            .ok()
            .and_then(|value| value.checked_add(b'A'))
            .ok_or_else(|| verify_failed("A1 column conversion failed"))?;
        letters.push(letter);
        column = (column - 1) / 26;
    }
    letters.reverse();
    String::from_utf8(letters).map_err(|_| verify_failed("A1 column label is invalid"))
}

fn parse_canonical_a1_range(address: &str) -> Result<(u32, u32, u32, u32), ExcelT22Error> {
    if address.is_empty() || address.len() > 32 {
        return Err(verify_failed(
            "resolved range A1 address is empty or oversized",
        ));
    }
    if let Some((left, right)) = address.split_once(':') {
        let (start_row, start_column) = parse_canonical_a1_cell(left)?;
        let (end_row, end_column) = parse_canonical_a1_cell(right)?;
        if end_row < start_row || end_column < start_column {
            return Err(verify_failed("resolved range A1 address is inverted"));
        }
        Ok((start_row, start_column, end_row, end_column))
    } else {
        let (row, column) = parse_canonical_a1_cell(address)?;
        Ok((row, column, row, column))
    }
}

fn parse_canonical_a1_cell(text: &str) -> Result<(u32, u32), ExcelT22Error> {
    let Some(body) = text.strip_prefix('$') else {
        return Err(verify_failed("A1 cell must start with an absolute `$`"));
    };
    let Some((column_text, row_text)) = body.split_once('$') else {
        return Err(verify_failed("A1 cell missing absolute row marker"));
    };
    if column_text.is_empty()
        || column_text.len() > 3
        || !column_text.bytes().all(|byte| byte.is_ascii_uppercase())
        || row_text.is_empty()
        || !row_text.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(verify_failed("A1 cell canonical shape is invalid"));
    }
    let mut column = 0_u32;
    for byte in column_text.bytes() {
        column = column
            .checked_mul(26)
            .and_then(|value| value.checked_add(u32::from(byte - b'A') + 1))
            .ok_or_else(|| verify_failed("A1 column overflowed"))?;
    }
    let row = row_text
        .parse::<u32>()
        .map_err(|_| verify_failed("A1 row is invalid"))?;
    if column == 0 || column > MAX_EXCEL_COLUMN || row == 0 || row > MAX_EXCEL_ROW {
        return Err(verify_failed("A1 cell is outside Excel bounds"));
    }
    Ok((row, column))
}
