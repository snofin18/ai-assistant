//! Exact JSON rendering for the private scalar-save typed receipt.
//!
//! Responsibilities:
//! - encode ADR-0120 D3 receipt fields without adding or renaming keys;
//! - preserve structured A1 and named-range resolution evidence;
//! - keep all fingerprints, counts, scalar kind, and helper time path-free.
//!
//! Boundaries:
//! - no shadow path, cell body, journal, response, or control-session state;
//! - no receipt construction, synchronous digest verification, or Tool surface.
//!
//! Related: ADR-0120 D3, workflow spec §6.3, TASK-461.

use super::{ExcelSaveHelperSaveRange, ExcelSaveHelperScalarSaveReceipt};
use crate::cdp::{JsonValue, encode, object, string, unsigned};
use crate::excel_com_runner::{ExcelNamedRangeScope, ExcelWorksheetSelector};

/// Encodes one verified scalar-save receipt as the ADR-0120 D3 exact JSON object.
///
/// The returned compact JSON is deterministic for the same receipt. It contains
/// only receipt metadata and digests; callers must not add fields or wrap values
/// inside the receipt object when sharing it between journal and response.
#[doc(hidden)]
#[must_use]
pub fn encode_excel_save_helper_save_receipt_json(
    receipt: &ExcelSaveHelperScalarSaveReceipt,
) -> String {
    encode(&object([
        ("receipt_id", string(receipt.receipt_id().to_owned())),
        ("workbook_path", string(receipt.workbook_path().to_owned())),
        (
            "resolved_range",
            encode_resolved_range(receipt.resolved_range()),
        ),
        ("scalar_kind", string(receipt.scalar_kind().to_owned())),
        (
            "scalar_readback_verified",
            JsonValue::Bool(receipt.scalar_readback_verified()),
        ),
        (
            "workbook_fingerprint_before",
            fingerprint_value(receipt.workbook_fingerprint_before()),
        ),
        (
            "workbook_fingerprint_after",
            fingerprint_value(receipt.workbook_fingerprint_after()),
        ),
        (
            "pre_file_sha256",
            fingerprint_value(receipt.pre_file_sha256()),
        ),
        (
            "post_file_sha256",
            fingerprint_value(receipt.post_file_sha256()),
        ),
        ("shadow_id", string(receipt.shadow_id().to_owned())),
        (
            "shadow_file_sha256",
            fingerprint_value(receipt.shadow_file_sha256()),
        ),
        ("value2_sha256", fingerprint_value(receipt.value2_sha256())),
        (
            "formula_sha256",
            fingerprint_value(receipt.formula_sha256()),
        ),
        ("saved_at_utc", unsigned(receipt.saved_at_utc())),
    ]))
}

fn encode_resolved_range(range: &ExcelSaveHelperSaveRange) -> JsonValue {
    match range {
        ExcelSaveHelperSaveRange::A1 {
            worksheet,
            a1_address,
            rows,
            columns,
            cell_count,
        } => object([
            ("kind", string("a1")),
            ("worksheet", encode_worksheet_selector(worksheet)),
            ("a1_address", string(a1_address.clone())),
            ("rows", unsigned(u64::from(*rows))),
            ("columns", unsigned(u64::from(*columns))),
            ("cell_count", unsigned(u64::from(*cell_count))),
        ]),
        ExcelSaveHelperSaveRange::NamedRange {
            name,
            scope,
            a1_address,
            rows,
            columns,
            cell_count,
        } => object([
            ("kind", string("named_range")),
            ("name", string(name.clone())),
            ("scope", encode_named_scope(scope)),
            ("a1_address", string(a1_address.clone())),
            ("rows", unsigned(u64::from(*rows))),
            ("columns", unsigned(u64::from(*columns))),
            ("cell_count", unsigned(u64::from(*cell_count))),
        ]),
    }
}

fn encode_worksheet_selector(selector: &ExcelWorksheetSelector) -> JsonValue {
    match selector {
        ExcelWorksheetSelector::Name(name) => {
            object([("kind", string("name")), ("value", string(name.clone()))])
        }
        ExcelWorksheetSelector::Ordinal(ordinal) => object([
            ("kind", string("ordinal")),
            ("value", unsigned(u64::from(*ordinal))),
        ]),
    }
}

fn encode_named_scope(scope: &ExcelNamedRangeScope) -> JsonValue {
    match scope {
        ExcelNamedRangeScope::Workbook => object([("kind", string("workbook"))]),
        ExcelNamedRangeScope::Worksheet(sheet) => object([
            ("kind", string("worksheet")),
            ("value", string(sheet.clone())),
        ]),
    }
}

fn fingerprint_value(value: &str) -> JsonValue {
    string(value.to_owned())
}
