//! Receipt validation rejection tests split from TASK-461 response tests.

use super::*;
use assistant_ipc::LocalControlPayload;

use super::super::payload::{
    ControlPayload, ExecuteScalarSavePayload, ScalarSaveNamedRangeScope, ScalarSaveSelector,
    ScalarSaveValue, ScalarSaveWorksheetSelector,
};
use super::super::response::AcceptedControlResponse;
use super::super::{ValidatedSaveReceipt, accepted_response_payload};

const DEFAULT_A1_NAME_RANGE: &str = r#""resolved_range":{"a1_address":"$A$1","cell_count":1,"columns":1,"kind":"a1","rows":1,"worksheet":{"kind":"name","value":"Sheet1"}}"#;

#[test]
fn test_receipt_validation_rejects_request_selector_scalar_and_path_mismatches()
-> PlatformResult<()> {
    let request_id = "task-461-save";
    let valid = valid_save_receipt_json(request_id, WORKBOOK_PATH);
    let named_receipt = replace_range(
        &valid,
        "named_range",
        (
            object([("kind", string("worksheet")), ("value", string("Sheet2"))]),
            Some("SalesRange"),
        ),
        "$A$1",
        1,
        1,
    )?;
    let mismatches = [
        (
            "receipt id mismatch",
            a1_execute(request_id),
            valid_save_receipt_json("other-request", WORKBOOK_PATH),
        ),
        (
            "workbook path mismatch",
            a1_execute(request_id),
            valid_save_receipt_json(request_id, r"C:\work\other.xlsx"),
        ),
        (
            "A1 receipt for named range request",
            execute_envelope(
                request_id,
                named_selector("SalesRange", object([("kind", string("workbook"))])),
            ),
            valid.clone(),
        ),
        (
            "named receipt for A1 request",
            a1_execute(request_id),
            named_receipt.clone(),
        ),
        (
            "worksheet mismatch",
            execute_envelope(request_id, a1_selector(worksheet_name("Sheet2"), 1, 1)),
            valid.clone(),
        ),
        (
            "named scope mismatch",
            execute_envelope(
                request_id,
                named_selector("SalesRange", object([("kind", string("workbook"))])),
            ),
            named_receipt.clone(),
        ),
        (
            "named range name mismatch",
            execute_envelope(
                request_id,
                named_selector(
                    "OtherRange",
                    object([("kind", string("worksheet")), ("value", string("Sheet2"))]),
                ),
            ),
            named_receipt,
        ),
        (
            "scalar kind mismatch",
            a1_execute(request_id),
            replace_field(&valid, "scalar_kind", string("blank"))?,
        ),
    ];
    for (label, request, receipt) in mismatches {
        assert_receipt_rejected(label, &request, receipt)?;
    }
    Ok(())
}

#[test]
fn test_receipt_validation_rejects_shape_scalar_and_digest_violations() -> PlatformResult<()> {
    let request_id = "task-461-save";
    let request = a1_execute(request_id);
    let valid = valid_save_receipt_json(request_id, WORKBOOK_PATH);
    let duplicate = valid.replacen(
        r#""scalar_kind":"text""#,
        r#""scalar_kind":"text","scalar_kind":"text""#,
        1,
    );
    let missing = mutate_receipt(&valid, |fields| {
        fields.remove("scalar_kind");
        Ok(())
    })?;
    let nested_extra = mutate_receipt(&valid, |fields| {
        let Some(JsonValue::Object(range)) = fields.get_mut("resolved_range") else {
            return Err(receipt_test_fatal("range fixture missing"));
        };
        range.insert("shadow_path".to_owned(), string(r"C:\shadow\a.xlsx"));
        Ok(())
    })?;
    let cases = vec![
        ("malformed JSON", "{".to_owned()),
        ("non-object JSON", "[]".to_owned()),
        ("duplicate key", duplicate),
        ("missing field", missing),
        ("nested extra field", nested_extra),
        (
            "extra root field",
            replace_field(&valid, "shadow_path", string(r"C:\shadow\a.xlsx"))?,
        ),
        (
            "readback false",
            replace_field(&valid, "scalar_readback_verified", JsonValue::Bool(false))?,
        ),
        (
            "uppercase fingerprint",
            replace_field(
                &valid,
                "workbook_fingerprint_before",
                string(format!("sha256:{}", "A".repeat(64))),
            )?,
        ),
        (
            "shadow digest mismatch",
            replace_field(
                &valid,
                "shadow_file_sha256",
                string(format!("sha256:{}", "b".repeat(64))),
            )?,
        ),
        (
            "invalid shadow id",
            replace_field(&valid, "shadow_id", string(r"C:\shadow\id"))?,
        ),
        (
            "zero saved time",
            replace_field(&valid, "saved_at_utc", unsigned(0))?,
        ),
    ];
    for (label, receipt) in cases {
        assert_receipt_rejected(label, &request, receipt)?;
    }
    Ok(())
}

#[test]
fn test_receipt_validation_rejects_noncanonical_address_and_metric_mismatches() -> PlatformResult<()>
{
    let request_id = "task-461-save";
    let request = a1_execute(request_id);
    let valid = valid_save_receipt_json(request_id, WORKBOOK_PATH);
    let cases = vec![
        replace_range(&valid, "a1", (worksheet_name("Sheet1"), None), "$", 1, 1)?,
        replace_range(&valid, "a1", (worksheet_name("Sheet1"), None), "$A$0", 1, 1)?,
        replace_range(&valid, "a1", (worksheet_name("Sheet1"), None), "$a$1", 1, 1)?,
        replace_range(
            &valid,
            "a1",
            (worksheet_name("Sheet1"), None),
            "$A$1:$A$1",
            1,
            1,
        )?,
        replace_range(
            &valid,
            "a1",
            (worksheet_name("Sheet1"), None),
            "$A$1:$B$2:$C$3",
            1,
            1,
        )?,
        replace_range(
            &valid,
            "a1",
            (worksheet_name("Sheet1"), None),
            "$A$1:$B$2",
            1,
            1,
        )?,
        replace_range(
            &valid,
            "a1",
            (worksheet_name("Sheet1"), None),
            "$A$1:$A$2",
            2,
            1,
        )?,
        replace_range(&valid, "a1", (worksheet_name("Sheet1"), None), "$A$1", 2, 1)?,
    ];
    for (index, receipt) in cases.into_iter().enumerate() {
        assert_receipt_rejected(&format!("address/metric case {index}"), &request, receipt)?;
    }
    Ok(())
}

fn payload_for_response() -> PlatformResult<LocalControlPayload> {
    LocalControlPayload::new(std::iter::once(("operation", "execute_scalar_save")).collect())
        .map_err(|error| PlatformError::new(ErrorCode::Fatal, error.to_string()))
}

fn validate_a1_receipt(raw: &str) -> PlatformResult<ValidatedSaveReceipt> {
    let payload = ControlPayload::ExecuteScalarSave(ExecuteScalarSavePayload {
        workbook_path: WORKBOOK_PATH,
        selector: ScalarSaveSelector::A1 {
            worksheet: ScalarSaveWorksheetSelector::Name("Sheet1"),
            start_row: 1,
            start_column: 1,
            end_row: 1,
            end_column: 1,
        },
        scalar: ScalarSaveValue::Text("TASK-461"),
    });
    super::super::receipt::validate_optional_accepted_save_receipt_json(
        Some(raw),
        "task-461-request",
        &payload,
        WORKBOOK_PATH,
    )?
    .ok_or_else(|| receipt_test_fatal("valid A1 receipt produced no typed value"))
}

fn validate_named_receipt(raw: &str) -> PlatformResult<ValidatedSaveReceipt> {
    let payload = ControlPayload::ExecuteScalarSave(ExecuteScalarSavePayload {
        workbook_path: WORKBOOK_PATH,
        selector: ScalarSaveSelector::NamedRange {
            name: "SalesRange",
            scope: ScalarSaveNamedRangeScope::Workbook,
        },
        scalar: ScalarSaveValue::Text("TASK-461"),
    });
    super::super::receipt::validate_optional_accepted_save_receipt_json(
        Some(raw),
        "task-461-request",
        &payload,
        WORKBOOK_PATH,
    )?
    .ok_or_else(|| receipt_test_fatal("valid named-range receipt produced no typed value"))
}

fn assert_a1_response(response: &LocalControlPayload) -> PlatformResult<()> {
    let response_fields = response
        .as_value()
        .as_object()
        .ok_or_else(|| receipt_test_fatal("response payload is not an object"))?;
    assert_eq!(response_fields.len(), 4);
    assert_eq!(
        response_fields
            .get("operation")
            .and_then(|value| value.as_str()),
        Some("accepted")
    );
    assert_eq!(
        response_fields
            .get("phase")
            .and_then(|value| value.as_str()),
        Some("saved")
    );
    assert!(matches!(
        response_fields.get("control_closed"),
        Some(value) if value.as_bool() == Some(false)
    ));
    let receipt_fields = response_fields
        .get("save_receipt")
        .and_then(|value| value.as_object())
        .ok_or_else(|| receipt_test_fatal("response receipt is not an object"))?;
    assert_eq!(receipt_fields.len(), 14);
    assert_eq!(
        receipt_fields
            .get("receipt_id")
            .and_then(|value| value.as_str()),
        Some("task-461-request")
    );
    assert_eq!(
        receipt_fields
            .get("workbook_path")
            .and_then(|value| value.as_str()),
        Some(WORKBOOK_PATH)
    );
    assert!(matches!(
        receipt_fields.get("scalar_readback_verified"),
        Some(value) if value.as_bool() == Some(true)
    ));
    assert_eq!(
        receipt_fields
            .get("shadow_file_sha256")
            .and_then(|value| value.as_str()),
        receipt_fields
            .get("pre_file_sha256")
            .and_then(|value| value.as_str())
    );
    let range = receipt_fields
        .get("resolved_range")
        .and_then(|value| value.as_object())
        .ok_or_else(|| receipt_test_fatal("response range is not an object"))?;
    assert_eq!(range.len(), 6);
    assert_eq!(
        range.get("kind").and_then(|value| value.as_str()),
        Some("a1")
    );
    assert_eq!(
        range.get("a1_address").and_then(|value| value.as_str()),
        Some("$A$1")
    );
    assert!(matches!(
        range.get("cell_count"),
        Some(value) if value.as_u64() == Some(1)
    ));
    assert_a1_worksheet(response)
}

fn assert_a1_worksheet(response: &LocalControlPayload) -> PlatformResult<()> {
    let range = response
        .as_value()
        .get("save_receipt")
        .and_then(|value| value.get("resolved_range"))
        .and_then(|value| value.as_object())
        .ok_or_else(|| receipt_test_fatal("response range is not an object"))?;
    let worksheet = range
        .get("worksheet")
        .and_then(|value| value.as_object())
        .ok_or_else(|| receipt_test_fatal("response worksheet is not an object"))?;
    assert_eq!(worksheet.len(), 2);
    assert_eq!(
        worksheet.get("kind").and_then(|value| value.as_str()),
        Some("name")
    );
    assert_eq!(
        worksheet.get("value").and_then(|value| value.as_str()),
        Some("Sheet1")
    );
    Ok(())
}

fn assert_named_response(response: &LocalControlPayload) -> PlatformResult<()> {
    let range = response
        .as_value()
        .get("save_receipt")
        .and_then(|value| value.get("resolved_range"))
        .and_then(|value| value.as_object())
        .ok_or_else(|| receipt_test_fatal("named response range is not an object"))?;
    assert_eq!(range.len(), 7);
    assert_eq!(
        range.get("kind").and_then(|value| value.as_str()),
        Some("named_range")
    );
    assert_eq!(
        range.get("name").and_then(|value| value.as_str()),
        Some("SalesRange")
    );
    let scope = range
        .get("scope")
        .and_then(|value| value.as_object())
        .ok_or_else(|| receipt_test_fatal("named response scope is not an object"))?;
    assert_eq!(scope.len(), 1);
    assert_eq!(
        scope.get("kind").and_then(|value| value.as_str()),
        Some("workbook")
    );
    Ok(())
}

#[test]
fn test_accepted_response_payload_renders_exact_a1_receipt() -> PlatformResult<()> {
    let raw = valid_save_receipt_json("task-461-request", WORKBOOK_PATH);
    let receipt = validate_a1_receipt(&raw)?;
    let payload = payload_for_response()?;
    let response = accepted_response_payload(
        &payload,
        AcceptedControlResponse {
            operation: "accepted",
            phase: "saved",
            control_closed: false,
            excel_identity: None,
            save_receipt: Some(&receipt),
        },
    )
    .map_err(|error| PlatformError::new(ErrorCode::Fatal, error.to_string()))?;
    assert_a1_response(&response)
}

#[test]
fn test_accepted_response_payload_renders_named_workbook_range_and_omits_absent_receipt()
-> PlatformResult<()> {
    let raw = valid_save_receipt_json("task-461-request", WORKBOOK_PATH).replace(
        r#""resolved_range":{"a1_address":"$A$1","cell_count":1,"columns":1,"kind":"a1","rows":1,"worksheet":{"kind":"name","value":"Sheet1"}}"#,
        r#""resolved_range":{"a1_address":"$A$1","cell_count":1,"columns":1,"kind":"named_range","name":"SalesRange","rows":1,"scope":{"kind":"workbook"}}"#,
    );
    let receipt = validate_named_receipt(&raw)?;
    let payload = payload_for_response()?;
    let response = accepted_response_payload(
        &payload,
        AcceptedControlResponse {
            operation: "accepted",
            phase: "saved",
            control_closed: false,
            excel_identity: None,
            save_receipt: Some(&receipt),
        },
    )
    .map_err(|error| PlatformError::new(ErrorCode::Fatal, error.to_string()))?;
    assert_named_response(&response)?;
    let response_without_receipt = accepted_response_payload(
        &payload,
        AcceptedControlResponse {
            operation: "accepted",
            phase: "open",
            control_closed: false,
            excel_identity: None,
            save_receipt: None,
        },
    )
    .map_err(|error| PlatformError::new(ErrorCode::Fatal, error.to_string()))?;
    let fields = response_without_receipt
        .as_value()
        .as_object()
        .ok_or_else(|| receipt_test_fatal("response without receipt is not an object"))?;
    assert_eq!(fields.len(), 3);
    assert!(fields.get("save_receipt").is_none());
    Ok(())
}

fn validate_receipt_for_selector(
    raw: &str,
    selector: ScalarSaveSelector<'static>,
) -> PlatformResult<ValidatedSaveReceipt> {
    let payload = ControlPayload::ExecuteScalarSave(ExecuteScalarSavePayload {
        workbook_path: WORKBOOK_PATH,
        selector,
        scalar: ScalarSaveValue::Text("TASK-461"),
    });
    super::super::receipt::validate_optional_accepted_save_receipt_json(
        Some(raw),
        "task-461-request",
        &payload,
        WORKBOOK_PATH,
    )?
    .ok_or_else(|| receipt_test_fatal("valid response receipt produced no typed value"))
}

fn response_json(response: &LocalControlPayload) -> PlatformResult<JsonValue> {
    crate::cdp::parse(response.as_value().to_string().as_bytes())
}

fn assert_saved_response_matches_journal(
    label: &str,
    receipt: &ValidatedSaveReceipt,
) -> PlatformResult<()> {
    let request_payload = payload_for_response()?;
    let response = accepted_response_payload(
        &request_payload,
        AcceptedControlResponse {
            operation: "accepted",
            phase: "saved",
            control_closed: false,
            excel_identity: None,
            save_receipt: Some(receipt),
        },
    )
    .map_err(|error| PlatformError::new(ErrorCode::Fatal, error.to_string()))?;
    let value = response_json(&response)?;
    let fields = value
        .as_object()
        .ok_or_else(|| receipt_test_fatal("response payload is not an object"))?;
    assert_eq!(fields.len(), 4, "{label}");
    assert_eq!(
        fields.get("operation").and_then(JsonValue::as_str),
        Some("accepted"),
        "{label}"
    );
    assert_eq!(
        fields.get("phase").and_then(JsonValue::as_str),
        Some("saved"),
        "{label}"
    );
    assert_eq!(
        fields.get("control_closed"),
        Some(&JsonValue::Bool(false)),
        "{label}"
    );
    assert_eq!(
        fields.get("save_receipt"),
        Some(&super::super::journal::encode_validated_save_receipt(
            receipt
        )),
        "{label}: response save_receipt must exactly equal the journal encoding"
    );
    Ok(())
}

fn assert_closed_response_without_receipt() -> PlatformResult<()> {
    let payload = payload_for_response()?;
    let closed = accepted_response_payload(
        &payload,
        AcceptedControlResponse {
            operation: "control_closed",
            phase: "open",
            control_closed: true,
            excel_identity: None,
            save_receipt: None,
        },
    )
    .map_err(|error| PlatformError::new(ErrorCode::Fatal, error.to_string()))?;
    let value = response_json(&closed)?;
    let fields = value
        .as_object()
        .ok_or_else(|| receipt_test_fatal("closed response is not an object"))?;
    assert_eq!(fields.len(), 3);
    assert_eq!(
        fields.get("operation").and_then(JsonValue::as_str),
        Some("control_closed")
    );
    assert_eq!(fields.get("control_closed"), Some(&JsonValue::Bool(true)));
    assert!(fields.get("save_receipt").is_none());
    Ok(())
}

#[test]
fn test_accepted_response_payload_save_receipt_equals_journal_encoding_for_all_range_variants()
-> PlatformResult<()> {
    let request_id = "task-461-request";
    let base = valid_save_receipt_json(request_id, WORKBOOK_PATH);
    let cases = [
        (
            "a1-name",
            base.clone(),
            ScalarSaveSelector::A1 {
                worksheet: ScalarSaveWorksheetSelector::Name("Sheet1"),
                start_row: 1,
                start_column: 1,
                end_row: 1,
                end_column: 1,
            },
        ),
        (
            "a1-ordinal",
            base.replace(
                DEFAULT_A1_NAME_RANGE,
                r#""resolved_range":{"a1_address":"$A$1","cell_count":1,"columns":1,"kind":"a1","rows":1,"worksheet":{"kind":"ordinal","value":2}}"#,
            ),
            ScalarSaveSelector::A1 {
                worksheet: ScalarSaveWorksheetSelector::Ordinal(2),
                start_row: 1,
                start_column: 1,
                end_row: 1,
                end_column: 1,
            },
        ),
        (
            "named-workbook",
            base.replace(
                DEFAULT_A1_NAME_RANGE,
                r#""resolved_range":{"a1_address":"$A$1","cell_count":1,"columns":1,"kind":"named_range","name":"SalesRange","rows":1,"scope":{"kind":"workbook"}}"#,
            ),
            ScalarSaveSelector::NamedRange {
                name: "SalesRange",
                scope: ScalarSaveNamedRangeScope::Workbook,
            },
        ),
        (
            "named-worksheet",
            base.replace(
                DEFAULT_A1_NAME_RANGE,
                r#""resolved_range":{"a1_address":"$A$1","cell_count":1,"columns":1,"kind":"named_range","name":"SalesRange","rows":1,"scope":{"kind":"worksheet","value":"Sheet2"}}"#,
            ),
            ScalarSaveSelector::NamedRange {
                name: "SalesRange",
                scope: ScalarSaveNamedRangeScope::Worksheet("Sheet2"),
            },
        ),
    ];
    for (label, raw, selector) in cases {
        let receipt = validate_receipt_for_selector(&raw, selector)?;
        assert_saved_response_matches_journal(label, &receipt)?;
    }
    assert_closed_response_without_receipt()
}
