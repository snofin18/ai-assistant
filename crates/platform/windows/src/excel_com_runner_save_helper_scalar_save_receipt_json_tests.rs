//! Exact-shape tests for ADR-0120 scalar-save receipt JSON rendering.

use assistant_platform_api::{Fingerprint, PlatformResult};
use std::collections::BTreeMap;

use super::{ExcelSaveHelperSaveRange, ExcelSaveHelperScalarSaveReceipt};
use crate::cdp::{JsonValue, parse};
use crate::excel_com_runner::{ExcelNamedRangeScope, ExcelWorksheetSelector};

fn fingerprint(hex_digit: char) -> PlatformResult<Fingerprint> {
    Fingerprint::parse(format!("sha256:{}", hex_digit.to_string().repeat(64)))
}

fn receipt(
    resolved_range: ExcelSaveHelperSaveRange,
) -> PlatformResult<ExcelSaveHelperScalarSaveReceipt> {
    let pre = fingerprint('a')?;
    Ok(ExcelSaveHelperScalarSaveReceipt {
        receipt_id: "task-461-request".to_owned(),
        workbook_path: r"C:\work\task-461.xlsx".to_owned(),
        resolved_range,
        scalar_kind: "text",
        scalar_readback_verified: true,
        workbook_fingerprint_before: fingerprint('b')?,
        workbook_fingerprint_after: fingerprint('c')?,
        pre_file_sha256: pre.clone(),
        post_file_sha256: fingerprint('d')?,
        shadow_id: "task-461-shadow-id".to_owned(),
        shadow_file_sha256: pre,
        value2_sha256: fingerprint('e')?,
        formula_sha256: fingerprint('f')?,
        saved_at_utc: 1_796_890_000,
    })
}

fn parse_encoded(receipt: &ExcelSaveHelperScalarSaveReceipt) -> PlatformResult<JsonValue> {
    parse(super::encode_excel_save_helper_save_receipt_json(receipt).as_bytes())
}

fn exact_fields(object: &BTreeMap<String, JsonValue>, fields: &[&str]) -> PlatformResult<()> {
    if object.len() != fields.len() || fields.iter().any(|field| !object.contains_key(*field)) {
        return Err(assistant_platform_api::PlatformError::new(
            assistant_platform_api::ErrorCode::VerifyFailed,
            "receipt JSON object fields are not exact",
        ));
    }
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_receipt_json_a1_name_exact_shape_and_determinism()
-> PlatformResult<()> {
    let receipt = receipt(ExcelSaveHelperSaveRange::A1 {
        worksheet: ExcelWorksheetSelector::Name("Sheet1".to_owned()),
        a1_address: "$A$1:$B$2".to_owned(),
        rows: 2,
        columns: 2,
        cell_count: 4,
    })?;
    let encoded = super::encode_excel_save_helper_save_receipt_json(&receipt);
    assert_eq!(
        encoded,
        super::encode_excel_save_helper_save_receipt_json(&receipt)
    );
    #[cfg(windows)]
    assert_validated_a1_text_2x2(&encoded)?;
    assert!(!encoded.contains("shadow_path"));
    assert!(!encoded.contains("cell_body"));

    let value = parse_encoded(&receipt)?;
    let root = value.as_object().ok_or_else(|| {
        assistant_platform_api::PlatformError::new(
            assistant_platform_api::ErrorCode::VerifyFailed,
            "receipt root is not an object",
        )
    })?;
    exact_fields(
        root,
        &[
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
        ],
    )?;
    assert_eq!(
        root.get("receipt_id").and_then(JsonValue::as_str),
        Some("task-461-request")
    );
    assert_eq!(
        root.get("workbook_path").and_then(JsonValue::as_str),
        Some(r"C:\work\task-461.xlsx")
    );
    assert_eq!(
        root.get("scalar_kind").and_then(JsonValue::as_str),
        Some("text")
    );
    assert_eq!(
        root.get("scalar_readback_verified"),
        Some(&JsonValue::Bool(true))
    );
    assert_eq!(
        root.get("saved_at_utc").and_then(JsonValue::as_u64),
        Some(1_796_890_000)
    );
    assert_eq!(root.get("shadow_file_sha256"), root.get("pre_file_sha256"));
    assert_a1_name_range(&value)
}

#[cfg(windows)]
fn assert_validated_a1_text_2x2(encoded: &str) -> PlatformResult<()> {
    let validated =
        crate::excel_save_helper_control::validate_encoded_a1_text_2x2_receipt_for_test(
            encoded,
            "task-461-request",
            r"C:\work\task-461.xlsx",
        )?;
    assert_eq!(validated.receipt_id(), "task-461-request");
    assert_eq!(validated.workbook_path(), r"C:\work\task-461.xlsx");
    assert_eq!(validated.scalar_kind(), "text");
    assert!(validated.scalar_readback_verified());
    assert_eq!(validated.saved_at_utc(), 1_796_890_000);
    let crate::excel_save_helper_control::ValidatedSaveRange::A1 { a1_address, .. } =
        validated.resolved_range()
    else {
        return Err(assistant_platform_api::PlatformError::new(
            assistant_platform_api::ErrorCode::VerifyFailed,
            "validated 2x2 receipt was not an A1 range",
        ));
    };
    assert_eq!(a1_address, "$A$1:$B$2");
    assert_eq!(validated.shadow_file_sha256(), validated.pre_file_sha256());
    Ok(())
}

fn assert_a1_name_range(value: &JsonValue) -> PlatformResult<()> {
    let range = value
        .get("resolved_range")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| {
            assistant_platform_api::PlatformError::new(
                assistant_platform_api::ErrorCode::VerifyFailed,
                "resolved_range is missing",
            )
        })?;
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
    )?;
    assert_eq!(range.get("kind").and_then(JsonValue::as_str), Some("a1"));
    assert_eq!(
        range.get("a1_address").and_then(JsonValue::as_str),
        Some("$A$1:$B$2")
    );
    assert_eq!(range.get("rows").and_then(JsonValue::as_u64), Some(2));
    assert_eq!(range.get("columns").and_then(JsonValue::as_u64), Some(2));
    assert_eq!(range.get("cell_count").and_then(JsonValue::as_u64), Some(4));
    let worksheet = range
        .get("worksheet")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| {
            assistant_platform_api::PlatformError::new(
                assistant_platform_api::ErrorCode::VerifyFailed,
                "worksheet is missing",
            )
        })?;
    exact_fields(worksheet, &["kind", "value"])?;
    assert_eq!(
        worksheet.get("kind").and_then(JsonValue::as_str),
        Some("name")
    );
    assert_eq!(
        worksheet.get("value").and_then(JsonValue::as_str),
        Some("Sheet1")
    );
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_receipt_json_a1_ordinal_exact_shape() -> PlatformResult<()> {
    let receipt = receipt(ExcelSaveHelperSaveRange::A1 {
        worksheet: ExcelWorksheetSelector::Ordinal(2),
        a1_address: "$C$3".to_owned(),
        rows: 1,
        columns: 1,
        cell_count: 1,
    })?;
    let value = parse_encoded(&receipt)?;
    let range = value
        .get("resolved_range")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| {
            assistant_platform_api::PlatformError::new(
                assistant_platform_api::ErrorCode::VerifyFailed,
                "resolved_range is missing",
            )
        })?;
    let worksheet = range
        .get("worksheet")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| {
            assistant_platform_api::PlatformError::new(
                assistant_platform_api::ErrorCode::VerifyFailed,
                "worksheet is missing",
            )
        })?;
    assert_eq!(worksheet.len(), 2);
    assert_eq!(
        worksheet.get("kind").and_then(JsonValue::as_str),
        Some("ordinal")
    );
    assert_eq!(worksheet.get("value").and_then(JsonValue::as_u64), Some(2));
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_receipt_json_named_worksheet_scope_exact_shape()
-> PlatformResult<()> {
    let receipt = receipt(ExcelSaveHelperSaveRange::NamedRange {
        name: "SalesRange".to_owned(),
        scope: ExcelNamedRangeScope::Worksheet("Sheet2".to_owned()),
        a1_address: "$A$1:$D$4".to_owned(),
        rows: 4,
        columns: 4,
        cell_count: 16,
    })?;
    let value = parse_encoded(&receipt)?;
    let range = value
        .get("resolved_range")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| {
            assistant_platform_api::PlatformError::new(
                assistant_platform_api::ErrorCode::VerifyFailed,
                "resolved_range is missing",
            )
        })?;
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
    )?;
    assert_eq!(
        range.get("kind").and_then(JsonValue::as_str),
        Some("named_range")
    );
    assert_eq!(
        range.get("name").and_then(JsonValue::as_str),
        Some("SalesRange")
    );
    assert_eq!(
        range.get("a1_address").and_then(JsonValue::as_str),
        Some("$A$1:$D$4")
    );
    assert_eq!(
        range.get("cell_count").and_then(JsonValue::as_u64),
        Some(16)
    );
    let scope = range
        .get("scope")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| {
            assistant_platform_api::PlatformError::new(
                assistant_platform_api::ErrorCode::VerifyFailed,
                "scope is missing",
            )
        })?;
    exact_fields(scope, &["kind", "value"])?;
    assert_eq!(
        scope.get("kind").and_then(JsonValue::as_str),
        Some("worksheet")
    );
    assert_eq!(
        scope.get("value").and_then(JsonValue::as_str),
        Some("Sheet2")
    );
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_receipt_json_named_workbook_scope_exact_shape() -> PlatformResult<()>
{
    let receipt = receipt(ExcelSaveHelperSaveRange::NamedRange {
        name: "SalesRange".to_owned(),
        scope: ExcelNamedRangeScope::Workbook,
        a1_address: "$A$1".to_owned(),
        rows: 1,
        columns: 1,
        cell_count: 1,
    })?;
    let value = parse_encoded(&receipt)?;
    let scope = value
        .get("resolved_range")
        .and_then(|range| range.get("scope"))
        .and_then(JsonValue::as_object)
        .ok_or_else(|| {
            assistant_platform_api::PlatformError::new(
                assistant_platform_api::ErrorCode::VerifyFailed,
                "scope is missing",
            )
        })?;
    exact_fields(scope, &["kind"])?;
    assert_eq!(
        scope.get("kind").and_then(JsonValue::as_str),
        Some("workbook")
    );
    Ok(())
}
