//! Unit contracts for the closed authenticated local-control carrier.
//!
//! The tests stay in-process, never open OS resources other than Windows pipe
//! contract tests in the sibling integration file, and do not exercise Excel.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use assistant_protocol::CapabilityStability;
use serde_json::json;

use super::*;
use crate::WireMessage;

fn capability() -> Capability {
    let result = local_control_excel_save_helper_capability();
    let Ok(capability) = result else {
        unreachable!("generated capability contract must accept the helper descriptor");
    };
    capability
}

fn request(request_id: &str) -> LocalControlRequest {
    let Ok(request_id) = LocalControlRequestId::parse(request_id) else {
        unreachable!("test request id must be valid");
    };
    let Ok(payload) = LocalControlPayload::new(json!({"message_kind": "heartbeat"})) else {
        unreachable!("test payload must be valid");
    };
    LocalControlRequest::new(LocalControlChannel::ExcelSaveHelperV1, request_id, payload)
}

fn response(request_id: &str) -> LocalControlResponse {
    let Ok(request_id) = LocalControlRequestId::parse(request_id) else {
        unreachable!("test request id must be valid");
    };
    let Ok(payload) = LocalControlPayload::new(json!({"message_kind": "heartbeat"})) else {
        unreachable!("test payload must be valid");
    };
    LocalControlResponse::new(LocalControlChannel::ExcelSaveHelperV1, request_id, payload)
}

#[cfg(windows)]
fn established_client_state() -> LocalControlTransportState {
    let capability = capability();
    let mut state = LocalControlTransportState::client();
    state
        .complete_authenticated_handshake(
            std::slice::from_ref(&capability),
            std::slice::from_ref(&capability),
        )
        .expect("client handshake completes");
    state
}

#[cfg(windows)]
fn established_server_state() -> LocalControlTransportState {
    let capability = capability();
    let mut state = LocalControlTransportState::server();
    state
        .complete_authenticated_handshake(
            std::slice::from_ref(&capability),
            std::slice::from_ref(&capability),
        )
        .expect("server handshake completes");
    state
}

fn payload_with_encoded_size(target_size: usize) -> Value {
    let base = serde_json::to_vec(&json!({"data": ""}))
        .expect("base payload serializes")
        .len();
    assert!(target_size >= base);
    json!({"data": "x".repeat(target_size - base)})
}

#[test]
fn test_local_control_request_response_round_trip_and_matching() {
    let request = request("req_1");
    let matching_response = response("req_1");
    matching_response
        .validate_for_request(&request)
        .expect("matching response");

    let wire = WireMessage::LocalControlRequest(request.clone());
    let encoded = wire.to_json().expect("request serializes");
    assert_eq!(
        WireMessage::from_json(&encoded).expect("request decodes"),
        wire
    );

    let wire = WireMessage::LocalControlResponse(matching_response);
    let encoded = wire.to_json().expect("response serializes");
    assert_eq!(
        WireMessage::from_json(&encoded).expect("response decodes"),
        wire
    );

    let mismatch = response("req_2");
    assert!(matches!(
        mismatch.validate_for_request(&request),
        Err(IpcError::Serialization { .. })
    ));
}

#[test]
fn test_local_control_rejects_unknown_missing_and_duplicate_top_level_fields() {
    let unknown = br#"{"LocalControlRequest":{"channel":"excel_save_helper_v1","request_id":"req_1","payload":{},"extra":true}}"#;
    let missing =
        br#"{"LocalControlResponse":{"channel":"excel_save_helper_v1","request_id":"req_1"}}"#;
    let duplicate = br#"{"LocalControlRequest":{"channel":"excel_save_helper_v1","request_id":"req_1","request_id":"req_2","payload":{}}}"#;

    assert!(matches!(
        WireMessage::from_json(unknown),
        Err(IpcError::Serialization { .. })
    ));
    assert!(matches!(
        WireMessage::from_json(missing),
        Err(IpcError::Serialization { .. })
    ));
    assert!(matches!(
        WireMessage::from_json(duplicate),
        Err(IpcError::Serialization { .. })
    ));
}

#[test]
fn test_local_control_rejects_unknown_channel() {
    let unknown =
        br#"{"LocalControlRequest":{"channel":"other_channel","request_id":"req_1","payload":{}}}"#;
    assert!(matches!(
        WireMessage::from_json(unknown),
        Err(IpcError::Serialization { .. })
    ));
}

#[test]
fn test_local_control_request_id_boundaries() {
    assert!(LocalControlRequestId::parse("a").is_ok());
    assert!(LocalControlRequestId::parse("A-z_09").is_ok());
    assert!(LocalControlRequestId::parse("a".repeat(64)).is_ok());
    for invalid in [
        String::new(),
        "a".repeat(65),
        "has space".to_string(),
        "has/slash".to_string(),
        "é".to_string(),
    ] {
        assert!(matches!(
            LocalControlRequestId::parse(invalid),
            Err(IpcError::Serialization { .. })
        ));
    }
}

#[test]
fn test_local_control_payload_requires_object_and_bounded_size() {
    assert!(LocalControlPayload::new(json!({"ok": true})).is_ok());
    assert!(matches!(
        LocalControlPayload::new(json!([])),
        Err(IpcError::Serialization { .. })
    ));
    assert!(matches!(
        LocalControlPayload::new(Value::String("not-object".to_string())),
        Err(IpcError::Serialization { .. })
    ));

    let exact = payload_with_encoded_size(MAX_LOCAL_CONTROL_PAYLOAD_BYTES);
    let encoded = serde_json::to_vec(&exact).expect("exact payload serializes");
    assert_eq!(encoded.len(), MAX_LOCAL_CONTROL_PAYLOAD_BYTES);
    assert!(LocalControlPayload::new(exact).is_ok());

    let oversized = payload_with_encoded_size(MAX_LOCAL_CONTROL_PAYLOAD_BYTES + 1);
    assert!(matches!(
        LocalControlPayload::new(oversized),
        Err(IpcError::Serialization { .. })
    ));
}

#[test]
fn test_local_control_rejects_invalid_utf8_json() {
    let invalid = [b'{', 0xff, b'}'];
    assert!(matches!(
        WireMessage::from_json(&invalid),
        Err(IpcError::Serialization { .. })
    ));
}

#[test]
fn test_local_control_capability_negotiation_fails_closed() {
    let exact = capability();
    assert!(local_control_excel_save_helper_is_negotiated(
        std::slice::from_ref(&exact),
        std::slice::from_ref(&exact)
    ));
    assert!(!local_control_excel_save_helper_is_negotiated(
        &[],
        std::slice::from_ref(&exact)
    ));
    assert!(!local_control_excel_save_helper_is_negotiated(
        std::slice::from_ref(&exact),
        &[]
    ));

    let mut wrong_version = exact.clone();
    wrong_version.version = Some("2.0.0".to_string());
    assert!(!local_control_excel_save_helper_is_negotiated(
        std::slice::from_ref(&exact),
        &[wrong_version]
    ));

    let mut wrong_stability = exact.clone();
    wrong_stability.stability = Some(CapabilityStability::Stable);
    assert!(!local_control_excel_save_helper_is_negotiated(
        std::slice::from_ref(&exact),
        &[wrong_stability]
    ));

    assert!(!local_control_excel_save_helper_is_negotiated(
        std::slice::from_ref(&exact),
        &[exact.clone(), exact.clone()]
    ));
}

#[test]
#[cfg(windows)]
fn test_local_control_transport_requires_handshake_and_capability() {
    let request = WireMessage::LocalControlRequest(request("req_1"));
    let client = LocalControlTransportState::client();
    assert!(matches!(
        client.check_outbound(&request),
        Err(IpcError::UnexpectedMessage { .. })
    ));

    let server = LocalControlTransportState::server();
    assert!(matches!(
        server.check_inbound(&request),
        Err(IpcError::UnexpectedMessage { .. })
    ));

    let capability = capability();
    let mut missing_server_capability = LocalControlTransportState::client();
    missing_server_capability
        .complete_authenticated_handshake(&[capability], &[])
        .expect("client handshake completes");
    assert!(matches!(
        missing_server_capability.check_outbound(&request),
        Err(IpcError::UnexpectedMessage { .. })
    ));

    let established = established_client_state();
    assert!(established.check_outbound(&request).is_ok());
}

#[test]
#[cfg(windows)]
fn test_local_control_transport_enforces_direction() {
    let client = established_client_state();
    let server = established_server_state();
    let request = WireMessage::LocalControlRequest(request("req_1"));
    let response = WireMessage::LocalControlResponse(response("req_1"));

    assert!(matches!(
        client.check_inbound(&request),
        Err(IpcError::UnexpectedMessage { .. })
    ));
    assert!(matches!(
        client.check_outbound(&response),
        Err(IpcError::UnexpectedMessage { .. })
    ));
    assert!(matches!(
        server.check_outbound(&request),
        Err(IpcError::UnexpectedMessage { .. })
    ));
    assert!(matches!(
        server.check_inbound(&response),
        Err(IpcError::UnexpectedMessage { .. })
    ));
}

#[test]
#[cfg(windows)]
fn test_local_control_transport_requires_matching_pending_request() {
    let mut client = established_client_state();
    let request = WireMessage::LocalControlRequest(request("req_1"));
    client.check_outbound(&request).expect("request direction");
    client.commit_outbound(&request);

    let mismatch = WireMessage::LocalControlResponse(response("req_2"));
    assert!(matches!(
        client.check_inbound(&mismatch),
        Err(IpcError::Serialization { .. })
    ));

    let matching = WireMessage::LocalControlResponse(response("req_1"));
    client.check_inbound(&matching).expect("matching response");
    client.commit_inbound(&matching);
    assert!(matches!(
        client.check_inbound(&matching),
        Err(IpcError::Serialization { .. })
    ));
}

#[test]
#[cfg(windows)]
fn test_local_control_transport_rejects_duplicate_pending_request_id() {
    let mut client = established_client_state();
    let request = WireMessage::LocalControlRequest(request("req_1"));
    client.commit_outbound(&request);
    assert!(matches!(
        client.check_outbound(&request),
        Err(IpcError::Serialization { .. })
    ));
}

#[test]
#[cfg(windows)]
fn test_local_control_transport_bounds_pending_request_ids() {
    let mut client = established_client_state();
    for index in 0..MAX_PENDING_LOCAL_CONTROL_REQUESTS {
        let request = WireMessage::LocalControlRequest(request(&format!("req_{index}")));
        assert!(client.check_outbound(&request).is_ok());
        client.commit_outbound(&request);
    }
    let overflow = WireMessage::LocalControlRequest(request("req_overflow"));
    assert!(matches!(
        client.check_outbound(&overflow),
        Err(IpcError::Serialization { .. })
    ));
}

#[test]
#[cfg(windows)]
fn test_local_control_transport_rejects_repeated_handshake_marker() {
    let capability = capability();
    let mut state = LocalControlTransportState::client();
    state
        .complete_authenticated_handshake(
            std::slice::from_ref(&capability),
            std::slice::from_ref(&capability),
        )
        .expect("first handshake completes");
    assert!(matches!(
        state.complete_authenticated_handshake(
            std::slice::from_ref(&capability),
            std::slice::from_ref(&capability)
        ),
        Err(IpcError::UnexpectedMessage { .. })
    ));
}
