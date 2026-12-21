//! Contract tests for the exact ADR-0120 scalar-save control payload.

use assistant_platform_api::ErrorCode;

use crate::cdp::{JsonValue, object, string, unsigned};

use super::super::{CONTROL_SCHEMA_VERSION, HelperIdentity};
use super::*;

const WORKBOOK_PATH: &str = r"C:\work\book.xlsx";

fn helper_identity() -> HelperIdentity {
    HelperIdentity {
        process_id: 51,
        start_time_100ns: 5_100,
        executable_path: r"C:\helper\assistant-excel-save-helper.exe".to_owned(),
        pipe_nonce: "nonce-51".to_owned(),
    }
}

fn control_envelope(payload: JsonValue) -> ControlEnvelope {
    ControlEnvelope {
        schema_version: CONTROL_SCHEMA_VERSION,
        message_kind: MessageKind::ExecuteScalarSave,
        request_id: "save-payload".to_owned(),
        task_id: 7,
        session_id: 9,
        request_deadline_utc: 2_000,
        helper_identity: helper_identity(),
        payload,
    }
}

fn a1_selector(
    worksheet: JsonValue,
    start_row: u64,
    start_column: u64,
    end_row: u64,
    end_column: u64,
) -> JsonValue {
    object([
        ("kind", string("a1")),
        ("worksheet", worksheet),
        ("start_row", unsigned(start_row)),
        ("start_column", unsigned(start_column)),
        ("end_row", unsigned(end_row)),
        ("end_column", unsigned(end_column)),
    ])
}

fn named_range_selector(name: &str, scope: JsonValue) -> JsonValue {
    object([
        ("kind", string("named_range")),
        ("name", string(name)),
        ("scope", scope),
    ])
}

fn scalar_payload(scalar: JsonValue) -> JsonValue {
    object([
        ("operation", string("execute_scalar_save")),
        ("workbook_path", string(WORKBOOK_PATH)),
        (
            "selector",
            a1_selector(
                object([("kind", string("name")), ("value", string("Sheet1"))]),
                1,
                1,
                1,
                1,
            ),
        ),
        ("scalar", scalar),
    ])
}

#[test]
fn test_execute_scalar_save_accepts_closed_selector_and_scalar_variants() -> PlatformResult<()> {
    let worksheet_name = object([("kind", string("name")), ("value", string("Sheet1"))]);
    let worksheet_ordinal = object([("kind", string("ordinal")), ("value", unsigned(1))]);
    let workbook_scope = object([("kind", string("workbook"))]);
    let worksheet_scope = object([("kind", string("worksheet")), ("value", string("Sheet1"))]);
    let selectors = [
        a1_selector(worksheet_name, 1, 1, 64, 64),
        a1_selector(
            worksheet_ordinal,
            MAX_EXCEL_ROW,
            MAX_EXCEL_COLUMN,
            MAX_EXCEL_ROW,
            MAX_EXCEL_COLUMN,
        ),
        named_range_selector("SalesData", workbook_scope),
        named_range_selector("SheetLocal", worksheet_scope),
    ];
    for selector in selectors {
        let envelope = control_envelope(object([
            ("operation", string("execute_scalar_save")),
            ("workbook_path", string(WORKBOOK_PATH)),
            ("selector", selector),
            ("scalar", object([("kind", string("blank"))])),
        ]));
        let parsed = parse_control_payload(&envelope)?;
        assert!(matches!(parsed, ControlPayload::ExecuteScalarSave(_)));
    }

    let scalars = [
        object([("kind", string("blank"))]),
        object([
            ("kind", string("boolean")),
            ("value", JsonValue::Bool(true)),
        ]),
        object([
            ("kind", string("number")),
            ("value", JsonValue::Number("-1.25e2".to_owned())),
        ]),
        object([
            ("kind", string("text")),
            ("value", string("bounded literal text")),
        ]),
    ];
    for scalar in scalars {
        let envelope = control_envelope(scalar_payload(scalar));
        let parsed = parse_control_payload(&envelope)?;
        let ControlPayload::ExecuteScalarSave(parsed) = parsed else {
            return Err(control_invalid("scalar-save payload was not typed"));
        };
        assert_eq!(parsed.workbook_path, WORKBOOK_PATH);
    }
    Ok(())
}

#[test]
fn test_execute_scalar_save_rejects_selector_boundary_violations() -> PlatformResult<()> {
    let worksheet = object([("kind", string("name")), ("value", string("Sheet1"))]);
    let invalid_payloads = [
        object([
            ("operation", string("execute_scalar_save")),
            ("workbook_path", string(WORKBOOK_PATH)),
            ("selector", a1_selector(worksheet.clone(), 0, 1, 1, 1)),
            ("scalar", object([("kind", string("blank"))])),
        ]),
        object([
            ("operation", string("execute_scalar_save")),
            ("workbook_path", string(WORKBOOK_PATH)),
            ("selector", a1_selector(worksheet.clone(), 2, 1, 1, 1)),
            ("scalar", object([("kind", string("blank"))])),
        ]),
        object([
            ("operation", string("execute_scalar_save")),
            ("workbook_path", string(WORKBOOK_PATH)),
            ("selector", a1_selector(worksheet, 1, 1, 4097, 1)),
            ("scalar", object([("kind", string("blank"))])),
        ]),
        object([
            ("operation", string("execute_scalar_save")),
            ("workbook_path", string(WORKBOOK_PATH)),
            (
                "selector",
                named_range_selector(
                    &"n".repeat(MAX_SELECTOR_NAME_BYTES + 1),
                    object([("kind", string("workbook"))]),
                ),
            ),
            ("scalar", object([("kind", string("blank"))])),
        ]),
        object([
            ("operation", string("execute_scalar_save")),
            ("workbook_path", string(WORKBOOK_PATH)),
            (
                "selector",
                named_range_selector("SalesData", object([("kind", string("worksheet"))])),
            ),
            ("scalar", object([("kind", string("blank"))])),
        ]),
        object([
            ("operation", string("execute_scalar_save")),
            ("workbook_path", string(WORKBOOK_PATH)),
            (
                "selector",
                a1_selector(
                    object([("kind", string("ordinal")), ("value", unsigned(0))]),
                    1,
                    1,
                    1,
                    1,
                ),
            ),
            ("scalar", object([("kind", string("blank"))])),
        ]),
        object([
            ("operation", string("execute_scalar_save")),
            ("workbook_path", string(WORKBOOK_PATH)),
            ("selector", object([("kind", string("fixed_range"))])),
            ("scalar", object([("kind", string("blank"))])),
        ]),
    ];
    for payload in invalid_payloads {
        let envelope = control_envelope(payload);
        let error = parse_control_payload(&envelope)
            .err()
            .ok_or_else(|| control_invalid("invalid selector payload was accepted"))?;
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }
    Ok(())
}

#[test]
fn test_execute_scalar_save_rejects_scalar_and_exact_field_violations() -> PlatformResult<()> {
    let invalid_scalars = [
        object([("kind", string("boolean")), ("value", string("true"))]),
        object([
            ("kind", string("number")),
            ("value", JsonValue::Number("1e309".to_owned())),
        ]),
        object([("kind", string("text")), ("value", string(""))]),
        object([("kind", string("text")), ("value", string("left\0right"))]),
        object([("kind", string("text")), ("value", string("=A1"))]),
        object([("kind", string("text")), ("value", string("\u{200B}+1"))]),
        object([
            ("kind", string("text")),
            ("value", string("a".repeat(MAX_SCALAR_SAVE_TEXT_BYTES + 1))),
        ]),
        object([("kind", string("array"))]),
        object([("kind", string("blank")), ("unexpected", string("field"))]),
    ];
    for scalar in invalid_scalars {
        let envelope = control_envelope(scalar_payload(scalar));
        let error = parse_control_payload(&envelope)
            .err()
            .ok_or_else(|| control_invalid("invalid scalar payload was accepted"))?;
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }

    let mut extra_field = scalar_payload(object([("kind", string("blank"))]));
    let JsonValue::Object(fields) = &mut extra_field else {
        return Err(control_invalid("payload fixture is not an object"));
    };
    fields.insert("excel_identity".to_owned(), string("host-supplied"));
    let error = parse_control_payload(&control_envelope(extra_field))
        .err()
        .ok_or_else(|| control_invalid("extra execute_scalar_save field was accepted"))?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    Ok(())
}

#[test]
fn test_rollback_payload_requires_exact_operation_and_rejects_extra_fields() {
    let mut envelope = control_envelope(object([("operation", string("rollback"))]));
    envelope.message_kind = MessageKind::Rollback;
    assert!(matches!(
        parse_control_payload(&envelope),
        Ok(ControlPayload::Rollback)
    ));

    for payload in [
        object(Vec::<(String, JsonValue)>::new()),
        object([("operation", string("close"))]),
        object([
            ("operation", string("rollback")),
            ("shadow_id", string("host-supplied")),
        ]),
    ] {
        let mut invalid = control_envelope(payload);
        invalid.message_kind = MessageKind::Rollback;
        let error = parse_control_payload(&invalid)
            .err()
            .unwrap_or_else(|| control_invalid("malformed rollback payload was accepted"));
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }
}

#[test]
fn test_finalize_saved_payload_is_exact_and_path_bound() -> PlatformResult<()> {
    let mut valid = control_envelope(object([
        ("operation", string("finalize_saved")),
        ("workbook_path", string(WORKBOOK_PATH)),
    ]));
    valid.message_kind = MessageKind::FinalizeSaved;
    let parsed = parse_control_payload(&valid)?;
    assert!(matches!(
        parsed,
        ControlPayload::FinalizeSaved { workbook_path } if workbook_path == WORKBOOK_PATH
    ));

    for payload in [
        object([
            ("operation", string("finalize_saved")),
            ("workbook_path", string(WORKBOOK_PATH)),
            ("shadow_id", string("host-supplied")),
        ]),
        object([
            ("operation", string("finalize_saved")),
            ("workbook_path", string(r"\\server\share\book.xlsx")),
        ]),
        object([
            ("operation", string("finalize_saved")),
            ("workbook_path", string(r"C:\work\book.xlsm")),
        ]),
        object([("operation", string("finalize_saved"))]),
        object([
            ("operation", string("rollback")),
            ("workbook_path", string(WORKBOOK_PATH)),
        ]),
    ] {
        let mut invalid = control_envelope(payload);
        invalid.message_kind = MessageKind::FinalizeSaved;
        let error = parse_control_payload(&invalid)
            .err()
            .ok_or_else(|| control_invalid("malformed finalize_saved payload was accepted"))?;
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }
    Ok(())
}
