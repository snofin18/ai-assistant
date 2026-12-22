//! Exact scalar-save receipt and resolved-range validation for the Host helper client.
//!
//! Responsibilities:
//! - validate the closed ADR-0120 receipt shape and response bindings;
//! - bind receipt request id, workbook path, scalar kind, and digests to one request;
//! - validate canonical A1 addresses and metrics for A1 or named-range receipts.
//!
//! Boundaries:
//! - no IPC, process launch, Excel/COM, filesystem access, or journal writes.

use std::collections::BTreeMap;

use assistant_platform_api::{Fingerprint, PlatformResult};

use crate::cdp::{JsonValue, encode};
use crate::excel_save_helper_client_payload::{
    ExcelSaveHelperNamedRangeScope, ExcelSaveHelperScalar, ExcelSaveHelperSelector,
    ExcelSaveHelperWorksheetSelector, MAX_EXCEL_COLUMN, MAX_EXCEL_ROW, MAX_RANGE_CELLS,
    canonical_a1_address, column_label, scalar_kind_name,
};
use crate::excel_save_helper_client_validation::{
    exact_fields, required_bool, required_string, required_u64, required_value, verify_error,
};

const MAX_SHADOW_ID_BYTES: usize = 128;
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

/// Validated scalar-save receipt returned by the helper for one exact request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelSaveHelperSaveReceipt {
    raw_json: String,
    receipt_id: String,
    workbook_path: String,
    scalar_kind: String,
    shadow_id: String,
    pre_file_sha256: String,
    post_file_sha256: String,
    shadow_file_sha256: String,
    saved_at_utc: u64,
}

impl ExcelSaveHelperSaveReceipt {
    /// Return the compact JSON object received from the helper.
    #[must_use]
    pub fn as_json(&self) -> &str {
        &self.raw_json
    }

    /// Return the request id bound into this receipt.
    #[must_use]
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }

    /// Return the canonical workbook path bound into this receipt.
    #[must_use]
    pub fn workbook_path(&self) -> &str {
        &self.workbook_path
    }

    /// Return the closed scalar kind label.
    #[must_use]
    pub fn scalar_kind(&self) -> &str {
        &self.scalar_kind
    }

    /// Return the retained shadow identifier from the receipt.
    #[must_use]
    pub fn shadow_id(&self) -> &str {
        &self.shadow_id
    }

    /// Return the pre-save workbook fingerprint.
    #[must_use]
    pub fn pre_file_sha256(&self) -> &str {
        &self.pre_file_sha256
    }

    /// Return the post-save workbook fingerprint.
    #[must_use]
    pub fn post_file_sha256(&self) -> &str {
        &self.post_file_sha256
    }

    /// Return the retained helper shadow fingerprint.
    #[must_use]
    pub fn shadow_file_sha256(&self) -> &str {
        &self.shadow_file_sha256
    }

    /// Return the UTC timestamp recorded by the helper.
    #[must_use]
    pub const fn saved_at_utc(&self) -> u64 {
        self.saved_at_utc
    }
}

/// Validate one helper save receipt against its exact request and bound workbook.
///
/// Checks the closed field set, request/workbook/scalar bindings, readback flag,
/// fingerprints, shadow equality, timestamp, and A1 or named-range resolution.
/// It has no side effects and is idempotent. Returns `Fatal` for shape errors,
/// `VerifyFailed` for verification drift, and preserves fingerprint parse errors.
pub fn parse_save_receipt(
    value: &JsonValue,
    expected_request_id: &str,
    expected_workbook_path: &str,
    selector: &ExcelSaveHelperSelector,
    scalar: &ExcelSaveHelperScalar,
) -> PlatformResult<ExcelSaveHelperSaveReceipt> {
    let fields = exact_fields(value, &SAVE_RECEIPT_FIELDS, "helper save_receipt")?;
    let receipt_id = required_string(fields, "receipt_id", "save_receipt")?;
    if receipt_id != expected_request_id {
        return Err(verify_error(
            "helper receipt_id does not match the accepted request id",
        ));
    }
    let workbook_path = required_string(fields, "workbook_path", "save_receipt")?;
    if workbook_path != expected_workbook_path {
        return Err(verify_error(
            "helper receipt workbook_path does not match the bound session",
        ));
    }
    let scalar_kind = required_string(fields, "scalar_kind", "save_receipt")?;
    if scalar_kind != scalar_kind_name(scalar) {
        return Err(verify_error(
            "helper receipt scalar_kind does not match the request",
        ));
    }
    if !required_bool(fields, "scalar_readback_verified", "save_receipt")? {
        return Err(verify_error(
            "helper receipt did not verify scalar readback",
        ));
    }
    for field in [
        "workbook_fingerprint_before",
        "workbook_fingerprint_after",
        "pre_file_sha256",
        "post_file_sha256",
        "shadow_file_sha256",
        "value2_sha256",
        "formula_sha256",
    ] {
        Fingerprint::parse(required_string(fields, field, "save_receipt")?)?;
    }
    let pre_file_sha256 = required_string(fields, "pre_file_sha256", "save_receipt")?.to_owned();
    let post_file_sha256 = required_string(fields, "post_file_sha256", "save_receipt")?.to_owned();
    let shadow_file_sha256 =
        required_string(fields, "shadow_file_sha256", "save_receipt")?.to_owned();
    if shadow_file_sha256 != pre_file_sha256 {
        return Err(verify_error(
            "helper receipt shadow digest does not equal the pre-save digest",
        ));
    }
    let shadow_id = required_string(fields, "shadow_id", "save_receipt")?;
    if shadow_id.is_empty()
        || shadow_id.len() > MAX_SHADOW_ID_BYTES
        || !shadow_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(verify_error("helper receipt shadow_id is invalid"));
    }
    let saved_at_utc = required_u64(fields, "saved_at_utc", "save_receipt")?;
    if saved_at_utc == 0 {
        return Err(verify_error("helper receipt saved_at_utc must be non-zero"));
    }
    validate_resolved_range(
        required_value(fields, "resolved_range", "save_receipt")?,
        selector,
    )?;
    Ok(ExcelSaveHelperSaveReceipt {
        raw_json: encode(value),
        receipt_id: receipt_id.to_owned(),
        workbook_path: workbook_path.to_owned(),
        scalar_kind: scalar_kind.to_owned(),
        shadow_id: shadow_id.to_owned(),
        pre_file_sha256,
        post_file_sha256,
        shadow_file_sha256,
        saved_at_utc,
    })
}

fn validate_resolved_range(
    value: &JsonValue,
    selector: &ExcelSaveHelperSelector,
) -> PlatformResult<()> {
    match selector {
        ExcelSaveHelperSelector::A1 {
            worksheet,
            start_row,
            start_column,
            end_row,
            end_column,
        } => {
            let range = exact_fields(
                value,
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
            if required_string(range, "kind", "resolved_range")? != "a1" {
                return Err(verify_error(
                    "helper resolved_range kind does not match the A1 request",
                ));
            }
            validate_response_worksheet(
                required_value(range, "worksheet", "resolved_range")?,
                worksheet,
            )?;
            let expected_address =
                canonical_a1_address(*start_row, *start_column, *end_row, *end_column)?;
            let address = required_string(range, "a1_address", "resolved_range")?;
            if address != expected_address {
                return Err(verify_error(
                    "helper resolved_range A1 address does not match the request",
                ));
            }
            validate_range_metrics(range, address)
        }
        ExcelSaveHelperSelector::NamedRange { name, scope } => {
            let range = exact_fields(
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
                "helper resolved_range",
            )?;
            if required_string(range, "kind", "resolved_range")? != "named_range" {
                return Err(verify_error(
                    "helper resolved_range kind does not match the named-range request",
                ));
            }
            if required_string(range, "name", "resolved_range")? != name {
                return Err(verify_error(
                    "helper resolved_range name does not match the request",
                ));
            }
            validate_response_scope(required_value(range, "scope", "resolved_range")?, scope)?;
            let address = required_string(range, "a1_address", "resolved_range")?;
            validate_range_metrics(range, address)
        }
    }
}

fn validate_response_worksheet(
    value: &JsonValue,
    expected: &ExcelSaveHelperWorksheetSelector,
) -> PlatformResult<()> {
    let fields = exact_fields(value, &["kind", "value"], "helper resolved_range worksheet")?;
    let kind = required_string(fields, "kind", "resolved worksheet")?;
    match expected {
        ExcelSaveHelperWorksheetSelector::Name(name) => {
            if kind != "name" || required_string(fields, "value", "resolved worksheet")? != name {
                return Err(verify_error(
                    "helper resolved worksheet name does not match the request",
                ));
            }
        }
        ExcelSaveHelperWorksheetSelector::Ordinal(ordinal) => {
            if kind != "ordinal"
                || required_u64(fields, "value", "resolved worksheet")? != u64::from(*ordinal)
            {
                return Err(verify_error(
                    "helper resolved worksheet ordinal does not match the request",
                ));
            }
        }
    }
    Ok(())
}

fn validate_response_scope(
    value: &JsonValue,
    expected: &ExcelSaveHelperNamedRangeScope,
) -> PlatformResult<()> {
    match expected {
        ExcelSaveHelperNamedRangeScope::Workbook => {
            let fields = exact_fields(value, &["kind"], "helper resolved_range scope")?;
            if required_string(fields, "kind", "resolved scope")? != "workbook" {
                return Err(verify_error(
                    "helper resolved named-range scope does not match workbook scope",
                ));
            }
        }
        ExcelSaveHelperNamedRangeScope::Worksheet(name) => {
            let fields = exact_fields(value, &["kind", "value"], "helper resolved_range scope")?;
            if required_string(fields, "kind", "resolved scope")? != "worksheet"
                || required_string(fields, "value", "resolved scope")? != name
            {
                return Err(verify_error(
                    "helper resolved named-range scope does not match the worksheet request",
                ));
            }
        }
    }
    Ok(())
}

fn validate_range_metrics(
    fields: &BTreeMap<String, JsonValue>,
    address: &str,
) -> PlatformResult<()> {
    let metrics = expected_metrics_from_address(address)?;
    if required_u64(fields, "rows", "resolved_range")? != metrics.0
        || required_u64(fields, "columns", "resolved_range")? != metrics.1
        || required_u64(fields, "cell_count", "resolved_range")? != metrics.2
    {
        return Err(verify_error(
            "helper resolved_range metrics do not match its A1 address",
        ));
    }
    Ok(())
}

fn expected_metrics_from_address(address: &str) -> PlatformResult<(u64, u64, u64)> {
    let (start_row, start_column, end_row, end_column) = parse_canonical_a1_range(address)?;
    let rows = u64::from(
        end_row
            .checked_sub(start_row)
            .and_then(|value| value.checked_add(1))
            .ok_or_else(|| verify_error("helper A1 row count overflowed"))?,
    );
    let columns = u64::from(
        end_column
            .checked_sub(start_column)
            .and_then(|value| value.checked_add(1))
            .ok_or_else(|| verify_error("helper A1 column count overflowed"))?,
    );
    let cells = rows
        .checked_mul(columns)
        .ok_or_else(|| verify_error("helper A1 cell count overflowed"))?;
    if cells == 0 || cells > MAX_RANGE_CELLS {
        return Err(verify_error(
            "helper A1 range is empty or exceeds 4096 cells",
        ));
    }
    Ok((rows, columns, cells))
}

fn parse_canonical_a1_range(address: &str) -> PlatformResult<(u32, u32, u32, u32)> {
    let mut parts = address.split(':');
    let start = parts
        .next()
        .ok_or_else(|| verify_error("helper A1 address is empty"))?;
    let end = parts.next().unwrap_or(start);
    if parts.next().is_some() {
        return Err(verify_error(
            "helper A1 address has more than one range separator",
        ));
    }
    let (start_row, start_column) = parse_absolute_cell(start)?;
    let (end_row, end_column) = parse_absolute_cell(end)?;
    if end_row < start_row || end_column < start_column {
        return Err(verify_error("helper A1 address bounds are inverted"));
    }
    if start_row == end_row && start_column == end_column && address.contains(':') {
        return Err(verify_error(
            "helper single-cell A1 address must not contain a range separator",
        ));
    }
    Ok((start_row, start_column, end_row, end_column))
}

fn parse_absolute_cell(cell: &str) -> PlatformResult<(u32, u32)> {
    let rest = cell
        .strip_prefix('$')
        .ok_or_else(|| verify_error("helper A1 cell must be absolute"))?;
    let (column, row) = rest
        .split_once('$')
        .ok_or_else(|| verify_error("helper A1 cell must contain both anchors"))?;
    Ok((parse_absolute_row(row)?, parse_absolute_column(column)?))
}

fn parse_absolute_column(column: &str) -> PlatformResult<u32> {
    if column.is_empty() || column.len() > 3 {
        return Err(verify_error(
            "helper A1 column is empty or exceeds three letters",
        ));
    }
    let mut value = 0_u32;
    for byte in column.bytes() {
        if !byte.is_ascii_uppercase() {
            return Err(verify_error(
                "helper A1 column must use canonical uppercase letters",
            ));
        }
        value = value
            .checked_mul(26)
            .and_then(|index| index.checked_add(u32::from(byte - b'A' + 1)))
            .ok_or_else(|| verify_error("helper A1 column overflowed"))?;
    }
    if !(1..=MAX_EXCEL_COLUMN).contains(&value) || column_label(value)? != column {
        return Err(verify_error(
            "helper A1 column is outside workbook bounds or not canonical",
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
        return Err(verify_error("helper A1 row is not canonical digits"));
    }
    let value = row
        .parse::<u32>()
        .map_err(|_| verify_error("helper A1 row is out of range"))?;
    if !(1..=MAX_EXCEL_ROW).contains(&value) {
        return Err(verify_error("helper A1 row is outside workbook bounds"));
    }
    Ok(value)
}
