//! Local-control IPC helpers for the human-present Excel save-helper acceptance harness.
//!
//! Responsibilities:
//! - negotiate the authenticated capability against the launched helper;
//! - build exact helper envelopes, operation payloads, and correlated requests;
//! - validate accepted phases, Excel identity, and layered save-receipt fields.
//!
//! Boundaries:
//! - test support only; no production API, `ToolBus`, or `tools.json` change;
//! - no Excel COM, workbook write, save, rollback, or process cleanup implementation.

use std::time::{SystemTime, UNIX_EPOCH};

use assistant_ipc::{
    IpcError, LocalControlRequest, LocalControlResponse, NamedPipeTransport, Transport,
    WireMessage, client_handshake, local_control_excel_save_helper_capability,
};
use assistant_platform_api::PlatformResult;

use crate::helper_process::{
    LaunchedHelper, ProcessIdentity, acceptance_error, validate_excel_executable_path,
};

const CONTROL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
pub const TASK_ID: u64 = 468;
pub const SESSION_ID: u64 = 468;
const REQUEST_TTL_SECONDS: u64 = 300;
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
const A1_RANGE_FIELDS: [&str; 6] = [
    "kind",
    "worksheet",
    "a1_address",
    "rows",
    "columns",
    "cell_count",
];
/// Connect to the launched helper and complete the authenticated capability handshake.
pub fn open_control_session(launched: &LaunchedHelper) -> PlatformResult<NamedPipeTransport> {
    let mut transport = NamedPipeTransport::client(launched.pipe_name())
        .map_err(|error| acceptance_error(format!("create helper IPC client: {error}")))?;
    transport
        .connect(CONTROL_TIMEOUT)
        .map_err(|error| acceptance_error(format!("connect helper IPC: {error}")))?;
    let capability = local_control_excel_save_helper_capability()
        .map_err(|error| acceptance_error(format!("build helper capability: {error}")))?;
    let hello = client_handshake(
        &mut transport,
        launched.token(),
        vec![capability],
        CONTROL_TIMEOUT,
    )
    .map_err(|error| acceptance_error(format!("helper IPC handshake: {error}")))?;
    if hello.session_id.is_empty() {
        return Err(acceptance_error(
            "helper handshake returned an empty session id",
        ));
    }
    Ok(transport)
}

/// Send one exact helper control request and validate its correlated response.
pub fn send_round_request(
    transport: &mut NamedPipeTransport,
    message_kind: &str,
    request_id: &str,
    helper_identity: &ProcessIdentity,
    pipe_name: &str,
    operation_payload: &str,
) -> PlatformResult<LocalControlResponse> {
    let request = build_control_request(
        message_kind,
        request_id,
        helper_identity,
        pipe_name,
        operation_payload,
    )
    .map_err(|error| acceptance_error(format!("build {message_kind} request: {error}")))?;
    transport
        .send(
            &WireMessage::LocalControlRequest(request.clone()),
            CONTROL_TIMEOUT,
        )
        .map_err(|error| acceptance_error(format!("send {message_kind}: {error}")))?;
    let message = transport
        .recv(CONTROL_TIMEOUT)
        .map_err(|error| acceptance_error(format!("receive {message_kind} response: {error}")))?;
    let WireMessage::LocalControlResponse(response) = message else {
        return Err(acceptance_error(format!(
            "{message_kind} received unexpected message kind {}",
            message.kind()
        )));
    };
    response
        .validate_for_request(&request)
        .map_err(|error| acceptance_error(format!("validate {message_kind} response: {error}")))?;
    Ok(response)
}

/// Build one exact authenticated helper control request.
pub fn build_control_request(
    message_kind: &str,
    request_id: &str,
    helper_identity: &ProcessIdentity,
    pipe_name: &str,
    operation_payload: &str,
) -> Result<LocalControlRequest, IpcError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| IpcError::Serialization {
            message: error.to_string(),
        })?
        .as_secs();
    let envelope = format!(
        r#"{{"schema_version":2,"message_kind":{},"request_id":{},"task_id":{TASK_ID},"session_id":{SESSION_ID},"request_deadline_utc":{},"helper_identity":{{"process_id":{},"start_time_100ns":{},"executable_path":{},"pipe_nonce":{}}},"payload":{operation_payload}}}"#,
        json_string(message_kind),
        json_string(request_id),
        now.saturating_add(REQUEST_TTL_SECONDS),
        helper_identity.process_id,
        helper_identity.start_time_100ns,
        json_string(&helper_identity.executable_path),
        json_string(pipe_name),
    );
    let wire_json = format!(
        r#"{{"LocalControlRequest":{{"channel":"excel_save_helper_v1","request_id":{},"payload":{envelope}}}}}"#,
        json_string(request_id),
    );
    let message = WireMessage::from_json(wire_json.as_bytes())?;
    let WireMessage::LocalControlRequest(request) = message else {
        return Err(IpcError::Serialization {
            message: "constructed control message was not LocalControlRequest".to_owned(),
        });
    };
    Ok(request)
}

/// Build an exact workbook-path operation payload.
pub fn workbook_path_payload(operation: &str, workbook_path: &str) -> String {
    format!(
        r#"{{"operation":{},"workbook_path":{}}}"#,
        json_string(operation),
        json_string(workbook_path),
    )
}

/// Build the exact ADR-0120 A1 text scalar-save operation payload.
pub fn scalar_save_payload(workbook_path: &str, scalar_text: &str) -> String {
    format!(
        r#"{{"operation":"execute_scalar_save","workbook_path":{},"selector":{{"kind":"a1","worksheet":{{"kind":"ordinal","value":1}},"start_row":1,"start_column":1,"end_row":1,"end_column":1}},"scalar":{{"kind":"text","value":{}}}}}"#,
        json_string(workbook_path),
        json_string(scalar_text),
    )
}

fn json_string(value: &str) -> String {
    let mut escaped = String::from("\"");
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str(r"\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str(r"\n"),
            '\r' => escaped.push_str(r"\r"),
            '\t' => escaped.push_str(r"\t"),
            character if character.is_control() => {
                escaped.push_str("\\u");
                let code = u32::from(character);
                for shift in [12_u32, 8, 4, 0] {
                    let digit = (code >> shift) & 0xf;
                    escaped.push(char::from_digit(digit, 16).unwrap_or('0'));
                }
            }
            character => escaped.push(character),
        }
    }
    escaped.push('"');
    escaped
}

/// Read one top-level string response field.
pub fn response_string<'a>(
    response: &'a LocalControlResponse,
    field: &str,
) -> PlatformResult<&'a str> {
    let fields = response
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("control response payload is not an object"))?;
    fields
        .get(field)
        .and_then(|value| value.as_str())
        .ok_or_else(|| {
            acceptance_error(format!("control response is missing string field {field}"))
        })
}

/// Read one top-level boolean response field.
pub fn response_bool(response: &LocalControlResponse, field: &str) -> PlatformResult<bool> {
    let fields = response
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("control response payload is not an object"))?;
    let value = fields.get(field).ok_or_else(|| {
        acceptance_error(format!("control response is missing boolean field {field}"))
    })?;
    value
        .as_bool()
        .ok_or_else(|| acceptance_error(format!("control response field {field} is not boolean")))
}

/// Read one string field from the accepted save receipt.
pub fn save_receipt_string<'a>(
    response: &'a LocalControlResponse,
    field: &str,
) -> PlatformResult<&'a str> {
    let fields = response
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("control response payload is not an object"))?;
    let receipt = fields
        .get("save_receipt")
        .and_then(|value| value.as_object())
        .ok_or_else(|| acceptance_error("control response omitted save_receipt"))?;
    receipt
        .get(field)
        .and_then(|value| value.as_str())
        .ok_or_else(|| acceptance_error(format!("save receipt is missing string field {field}")))
}

/// Read one boolean field from the accepted save receipt.
pub fn save_receipt_bool(response: &LocalControlResponse, field: &str) -> PlatformResult<bool> {
    let fields = response
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("control response payload is not an object"))?;
    let receipt = fields
        .get("save_receipt")
        .and_then(|value| value.as_object())
        .ok_or_else(|| acceptance_error("control response omitted save_receipt"))?;
    let value = receipt.get(field).ok_or_else(|| {
        acceptance_error(format!("save receipt is missing boolean field {field}"))
    })?;
    value
        .as_bool()
        .ok_or_else(|| acceptance_error(format!("save receipt field {field} is not boolean")))
}

/// Validate an accepted normal response for the expected phase.
pub fn require_accepted_phase(
    response: &LocalControlResponse,
    expected_phase: &str,
) -> PlatformResult<()> {
    if response_string(response, "operation")? != "accepted" {
        return Err(acceptance_error(format!(
            "helper returned non-accepted operation for expected phase {expected_phase}"
        )));
    }
    if response_string(response, "phase")? != expected_phase {
        return Err(acceptance_error(format!(
            "helper returned phase {} instead of {expected_phase}",
            response_string(response, "phase")?
        )));
    }
    if response_bool(response, "control_closed")? {
        return Err(acceptance_error(
            "normal save/rollback sequence unexpectedly closed control-only",
        ));
    }
    Ok(())
}

/// Parse and validate the helper-reported Excel identity from `open_writable`.
pub fn parse_excel_identity(response: &LocalControlResponse) -> PlatformResult<ProcessIdentity> {
    let identity = response
        .payload
        .as_value()
        .as_object()
        .and_then(|fields| fields.get("excel_identity"))
        .and_then(|value| value.as_object())
        .ok_or_else(|| acceptance_error("open_writable response omitted excel_identity"))?;
    let process_id = parse_excel_process_id(response)?;
    let start_time_100ns = parse_excel_start_time(response)?;
    let executable_path = identity
        .get("executable_path")
        .and_then(|value| value.as_str())
        .ok_or_else(|| acceptance_error("excel_identity executable_path is missing"))?
        .to_owned();
    validate_excel_executable_path(&executable_path)?;
    Ok(ProcessIdentity {
        process_id,
        start_time_100ns,
        executable_path,
    })
}

fn parse_excel_process_id(response: &LocalControlResponse) -> PlatformResult<u32> {
    let value = response
        .payload
        .as_value()
        .as_object()
        .and_then(|fields| fields.get("excel_identity"))
        .and_then(|value| value.as_object())
        .and_then(|identity| identity.get("process_id"))
        .ok_or_else(|| acceptance_error("excel_identity process_id is missing"))?;
    let process_u64 = value
        .as_u64()
        .ok_or_else(|| acceptance_error("excel_identity process_id is not unsigned"))?;
    u32::try_from(process_u64)
        .ok()
        .filter(|value| *value != 0)
        .ok_or_else(|| acceptance_error("excel_identity process_id is invalid"))
}

fn parse_excel_start_time(response: &LocalControlResponse) -> PlatformResult<u64> {
    let value = response
        .payload
        .as_value()
        .as_object()
        .and_then(|fields| fields.get("excel_identity"))
        .and_then(|value| value.as_object())
        .and_then(|identity| identity.get("start_time_100ns"))
        .ok_or_else(|| acceptance_error("excel_identity start_time_100ns is missing"))?;
    value
        .as_u64()
        .filter(|value| *value != 0)
        .ok_or_else(|| acceptance_error("excel_identity start_time_100ns is invalid"))
}

/// Validate a saved response receipt against the expected session and pre-save evidence.
pub fn validate_save_receipt(
    response: &LocalControlResponse,
    workbook_text: &str,
    pre_digest: &str,
    observed_post_digest: &str,
) -> PlatformResult<()> {
    validate_save_receipt_shape(response)?;
    validate_save_receipt_binding(response, workbook_text)?;
    validate_save_receipt_digests(response, pre_digest, observed_post_digest)?;
    validate_save_receipt_range(response)
}

fn validate_save_receipt_shape(response: &LocalControlResponse) -> PlatformResult<()> {
    let fields = response
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("control response payload is not an object"))?;
    let receipt = fields
        .get("save_receipt")
        .and_then(|value| value.as_object())
        .ok_or_else(|| acceptance_error("control response omitted save_receipt"))?;
    if receipt.len() != SAVE_RECEIPT_FIELDS.len()
        || SAVE_RECEIPT_FIELDS
            .iter()
            .any(|field| !receipt.contains_key(*field))
    {
        return Err(acceptance_error(
            "save receipt fields drifted from the exact ADR-0120 shape",
        ));
    }
    Ok(())
}

fn validate_save_receipt_binding(
    response: &LocalControlResponse,
    workbook_text: &str,
) -> PlatformResult<()> {
    if save_receipt_string(response, "receipt_id")? != "execute-scalar-save" {
        return Err(acceptance_error("save receipt id drifted from request id"));
    }
    if save_receipt_string(response, "workbook_path")? != workbook_text {
        return Err(acceptance_error(
            "save receipt workbook_path drifted from the session",
        ));
    }
    if save_receipt_string(response, "scalar_kind")? != "text" {
        return Err(acceptance_error("save receipt scalar_kind is not text"));
    }
    if !save_receipt_bool(response, "scalar_readback_verified")? {
        return Err(acceptance_error(
            "save receipt did not verify scalar readback",
        ));
    }
    let shadow_id = save_receipt_string(response, "shadow_id")?;
    if shadow_id.is_empty()
        || shadow_id.len() > 128
        || !shadow_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(acceptance_error("save receipt shadow_id is invalid"));
    }
    if save_receipt_u64(response, "saved_at_utc")? == 0 {
        return Err(acceptance_error("save receipt saved_at_utc is zero"));
    }
    Ok(())
}

fn validate_save_receipt_digests(
    response: &LocalControlResponse,
    pre_digest: &str,
    observed_post_digest: &str,
) -> PlatformResult<()> {
    ensure_sha256_fingerprint(pre_digest, "observed pre-save digest")?;
    ensure_sha256_fingerprint(observed_post_digest, "observed post-save digest")?;
    let pre = save_receipt_string(response, "pre_file_sha256")?;
    if pre != pre_digest {
        return Err(acceptance_error(
            "save receipt pre_file_sha256 differs from pre-save digest",
        ));
    }
    let shadow = save_receipt_string(response, "shadow_file_sha256")?;
    if shadow != pre_digest {
        return Err(acceptance_error(
            "save receipt shadow_file_sha256 differs from pre-save digest",
        ));
    }
    let post = save_receipt_string(response, "post_file_sha256")?;
    if post != observed_post_digest {
        return Err(acceptance_error(format!(
            "receipt post digest {post} differs from observed file digest {observed_post_digest}"
        )));
    }
    if post == pre {
        return Err(acceptance_error(
            "save receipt post_file_sha256 did not change from pre_file_sha256",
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
        ensure_sha256_fingerprint(save_receipt_string(response, field)?, field)?;
    }
    Ok(())
}

fn validate_save_receipt_range(response: &LocalControlResponse) -> PlatformResult<()> {
    let fields = response
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("control response payload is not an object"))?;
    let receipt = fields
        .get("save_receipt")
        .and_then(|value| value.as_object())
        .ok_or_else(|| acceptance_error("control response omitted save_receipt"))?;
    let range = receipt
        .get("resolved_range")
        .and_then(|value| value.as_object())
        .ok_or_else(|| acceptance_error("save receipt resolved_range is not an object"))?;
    let worksheet = range
        .get("worksheet")
        .and_then(|value| value.as_object())
        .ok_or_else(|| acceptance_error("save receipt resolved_range omitted worksheet"))?;
    let kind = range
        .get("kind")
        .ok_or_else(|| acceptance_error("save receipt range omitted kind"))?
        .as_str()
        .ok_or_else(|| acceptance_error("save receipt range kind is not a string"))?;
    let address = range
        .get("a1_address")
        .ok_or_else(|| acceptance_error("save receipt range omitted a1_address"))?
        .as_str()
        .ok_or_else(|| acceptance_error("save receipt range a1_address is not a string"))?;
    let rows = range
        .get("rows")
        .ok_or_else(|| acceptance_error("save receipt range omitted rows"))?
        .as_u64()
        .ok_or_else(|| acceptance_error("save receipt range rows is not unsigned"))?;
    let columns = range
        .get("columns")
        .ok_or_else(|| acceptance_error("save receipt range omitted columns"))?
        .as_u64()
        .ok_or_else(|| acceptance_error("save receipt range columns is not unsigned"))?;
    let cell_count = range
        .get("cell_count")
        .ok_or_else(|| acceptance_error("save receipt range omitted cell_count"))?
        .as_u64()
        .ok_or_else(|| acceptance_error("save receipt range cell_count is not unsigned"))?;
    let worksheet_kind = worksheet
        .get("kind")
        .ok_or_else(|| acceptance_error("save receipt worksheet omitted kind"))?
        .as_str()
        .ok_or_else(|| acceptance_error("save receipt worksheet kind is not a string"))?;
    let worksheet_ordinal = worksheet
        .get("value")
        .ok_or_else(|| acceptance_error("save receipt worksheet omitted value"))?
        .as_u64()
        .ok_or_else(|| acceptance_error("save receipt worksheet ordinal is not unsigned"))?;
    if range.len() != A1_RANGE_FIELDS.len()
        || !A1_RANGE_FIELDS
            .iter()
            .all(|field| range.contains_key(*field))
        || worksheet.len() != 2
        || kind != "a1"
        || address != "$A$1"
        || rows != 1
        || columns != 1
        || cell_count != 1
        || worksheet_kind != "ordinal"
        || worksheet_ordinal != 1
    {
        return Err(acceptance_error(
            "save receipt resolved_range is not the exact requested A1 cell",
        ));
    }
    Ok(())
}

fn save_receipt_u64(response: &LocalControlResponse, field: &str) -> PlatformResult<u64> {
    let fields = response
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("control response payload is not an object"))?;
    let receipt = fields
        .get("save_receipt")
        .and_then(|value| value.as_object())
        .ok_or_else(|| acceptance_error("control response omitted save_receipt"))?;
    let value = receipt
        .get(field)
        .ok_or_else(|| acceptance_error(format!("save receipt omitted {field}")))?;
    value
        .as_u64()
        .ok_or_else(|| acceptance_error(format!("save receipt {field} is not unsigned")))
}

fn ensure_sha256_fingerprint(value: &str, field: &str) -> PlatformResult<()> {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return Err(acceptance_error(format!(
            "save receipt {field} is not a sha256 fingerprint"
        )));
    };
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(acceptance_error(format!(
            "save receipt {field} has malformed sha256 hex"
        )));
    }
    Ok(())
}
