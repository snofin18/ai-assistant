//! Windows integration contract for the ADR-0115 local-control carrier.
//!
//! These tests use only loopback `NamedPipes` and protocol types. They do not start
//! Excel, COM, a helper business loop, or any production Tool surface.

#![cfg(windows)]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use assistant_ipc::{
    IpcError, LOCAL_CONTROL_EXCEL_SAVE_HELPER_V1, LocalControlChannel, LocalControlPayload,
    LocalControlRequest, LocalControlRequestId, LocalControlResponse, NamedPipeTransport,
    ServerHello, Transport, WireMessage, client_handshake, generate_session_id,
    local_control_excel_save_helper_capability, server_handshake,
};
use assistant_protocol::Capability;
use serde_json::json;

const TIMEOUT: Duration = Duration::from_secs(5);
const TOKEN: &str = "0123456789abcdef0123456789abcdef";
static NEXT_PIPE_ID: AtomicU64 = AtomicU64::new(1);

fn unique_pipe_name() -> String {
    let sequence = NEXT_PIPE_ID.fetch_add(1, Ordering::Relaxed);
    format!(
        "assistant-ipc-local-control-{}-{sequence}",
        std::process::id()
    )
}

fn capability() -> Capability {
    local_control_excel_save_helper_capability().expect("helper capability descriptor")
}

fn request() -> LocalControlRequest {
    let request_id = LocalControlRequestId::parse("req_1").expect("request id");
    let payload = LocalControlPayload::new(json!({"message_kind": "heartbeat"})).expect("payload");
    LocalControlRequest::new(LocalControlChannel::ExcelSaveHelperV1, request_id, payload)
}

#[test]
fn test_named_pipe_local_control_round_trip_after_capability_negotiation() {
    let capability = capability();
    assert_eq!(capability.id, LOCAL_CONTROL_EXCEL_SAVE_HELPER_V1);
    let pipe_name = unique_pipe_name();
    let server_pipe_name = pipe_name.clone();
    let server_capability = capability.clone();
    let (close_sender, close_receiver) = mpsc::channel();

    let server_thread = thread::spawn(move || {
        let mut transport =
            NamedPipeTransport::server(&server_pipe_name).expect("create server pipe");
        transport.accept(TIMEOUT).expect("accept client");
        let session_id = generate_session_id().expect("session id");
        server_handshake(
            &mut transport,
            TOKEN,
            vec![server_capability],
            &session_id,
            TIMEOUT,
        )
        .expect("server handshake");

        let message = transport.recv(TIMEOUT).expect("receive request");
        let WireMessage::LocalControlRequest(request) = message else {
            panic!("expected LocalControlRequest");
        };
        let response = LocalControlResponse::new(
            request.channel,
            request.request_id,
            LocalControlPayload::new(json!({"message_kind": "shutdown", "accepted": true}))
                .expect("response payload"),
        );
        transport
            .send(&WireMessage::LocalControlResponse(response), TIMEOUT)
            .expect("send response");
        close_receiver
            .recv_timeout(TIMEOUT)
            .expect("wait for client close");
        transport.close().expect("server close");
    });

    let mut transport = NamedPipeTransport::client(&pipe_name).expect("create client");
    transport.connect(TIMEOUT).expect("connect");
    client_handshake(&mut transport, TOKEN, vec![capability], TIMEOUT).expect("client handshake");
    let request = request();
    transport
        .send(&WireMessage::LocalControlRequest(request.clone()), TIMEOUT)
        .expect("send request");
    let message = transport.recv(TIMEOUT).expect("receive response");
    let WireMessage::LocalControlResponse(response) = message else {
        panic!("expected LocalControlResponse");
    };
    response
        .validate_for_request(&request)
        .expect("response correlation");
    close_sender.send(()).expect("release server");
    transport.close().expect("client close");
    server_thread.join().expect("server thread");
}

#[test]
fn test_named_pipe_rejects_local_control_without_capability_negotiation() {
    let pipe_name = unique_pipe_name();
    let server_pipe_name = pipe_name.clone();
    let (close_sender, close_receiver) = mpsc::channel();

    let server_thread = thread::spawn(move || {
        let mut transport =
            NamedPipeTransport::server(&server_pipe_name).expect("create server pipe");
        transport.accept(TIMEOUT).expect("accept client");
        let session_id = generate_session_id().expect("session id");
        server_handshake(&mut transport, TOKEN, Vec::new(), &session_id, TIMEOUT)
            .expect("server handshake");
        close_receiver
            .recv_timeout(TIMEOUT)
            .expect("wait for client close");
        transport.close().expect("server close");
    });

    let mut transport = NamedPipeTransport::client(&pipe_name).expect("create client");
    transport.connect(TIMEOUT).expect("connect");
    client_handshake(&mut transport, TOKEN, Vec::new(), TIMEOUT).expect("client handshake");
    assert!(matches!(
        transport.send(&WireMessage::LocalControlRequest(request()), TIMEOUT),
        Err(IpcError::UnexpectedMessage { .. })
    ));
    close_sender.send(()).expect("release server");
    transport.close().expect("client close");
    server_thread.join().expect("server thread");
}

#[test]
fn test_invalid_server_hello_does_not_enable_local_control() {
    let capability = capability();
    let server_capability = capability.clone();
    let pipe_name = unique_pipe_name();
    let server_pipe_name = pipe_name.clone();
    let (close_sender, close_receiver) = mpsc::channel();

    let server_thread = thread::spawn(move || {
        let mut transport =
            NamedPipeTransport::server(&server_pipe_name).expect("create server pipe");
        transport.accept(TIMEOUT).expect("accept client");
        let hello = transport.recv(TIMEOUT).expect("receive client hello");
        assert!(matches!(hello, WireMessage::ClientHello(_)));
        transport
            .send(
                &WireMessage::ServerHello(ServerHello {
                    version: assistant_ipc::IPC_PROTOCOL_VERSION,
                    capabilities: vec![server_capability],
                    session_id: "not-a-session-id".to_string(),
                }),
                TIMEOUT,
            )
            .expect("send invalid server hello");
        close_receiver
            .recv_timeout(TIMEOUT)
            .expect("wait for client close");
        transport.close().expect("server close");
    });

    let mut transport = NamedPipeTransport::client(&pipe_name).expect("create client");
    transport.connect(TIMEOUT).expect("connect");
    let error = client_handshake(&mut transport, TOKEN, vec![capability], TIMEOUT)
        .expect_err("invalid session id must fail");
    assert!(matches!(error, IpcError::Serialization { .. }));
    assert!(matches!(
        transport.send(&WireMessage::LocalControlRequest(request()), TIMEOUT),
        Err(IpcError::UnexpectedMessage { .. })
    ));
    close_sender.send(()).expect("release server");
    transport.close().expect("client close");
    server_thread.join().expect("server thread");
}
