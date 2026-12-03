//! Process-entry integration tests for the Excel save-helper Host supervisor.
//!
//! These tests launch the real helper binary, capture its complete process
//! identity, complete one authenticated IPC handshake or bounded timeout, and
//! verify that no helper process remains.

#![cfg(windows)]

use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use assistant_ipc::{
    LocalControlRequest, LocalControlResponse, NamedPipeTransport, Transport, WireMessage,
    client_handshake, generate_session_id, local_control_excel_save_helper_capability,
};
use assistant_platform_api::PlatformResult;

#[allow(dead_code)]
#[path = "../src/cdp/json.rs"]
mod json;

mod cdp {
    pub use crate::json::*;
}

#[path = "../src/excel_save_helper_supervisor.rs"]
mod supervisor;

use supervisor::{
    HelperLaunchRequest, ProcessIdentity, RecoveryAction, RecoveryProcessState,
    decide_recovery_action, launch_helper,
};

const HELPER_BINARY: &str = env!("CARGO_BIN_EXE_assistant-excel-save-helper");
const TOKEN_ENVIRONMENT: &str = "TASK425_HELPER_TOKEN";
const IDENTITY_TIMEOUT: Duration = Duration::from_secs(5);

fn helper_request(pipe_name: &str, timeout: Duration) -> PlatformResult<HelperLaunchRequest> {
    let host_image = std::env::current_exe()
        .map_err(|error| supervisor::supervisor_io_error("locate Host image", 0, &error))?;
    HelperLaunchRequest::new(
        PathBuf::from(HELPER_BINARY),
        pipe_name.to_owned(),
        TOKEN_ENVIRONMENT.to_owned(),
        host_image,
        std::env::temp_dir(),
        timeout,
    )
}

fn probe_process_identity(process_id: u32) -> PlatformResult<Option<ProcessIdentity>> {
    let script = format!(
        "$p = Get-Process -Id {process_id} -ErrorAction Stop; \
         [Console]::WriteLine($p.StartTime.ToFileTimeUtc()); \
         [Console]::WriteLine($p.Path)"
    );
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|error| {
            supervisor::supervisor_io_error("probe helper identity", process_id, &error)
        })?;
    if !output.status.success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut lines = text.lines();
    let start_time_100ns = lines
        .next()
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| {
            supervisor::supervisor_invalid("helper identity omitted creation filetime")
        })?;
    let executable_path = lines
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| supervisor::supervisor_invalid("helper identity omitted executable path"))?;
    Ok(Some(ProcessIdentity {
        process_id,
        start_time_100ns,
        executable_path: executable_path.to_owned(),
    }))
}

fn new_session() -> PlatformResult<(String, String)> {
    let session = generate_session_id().map_err(|error| {
        supervisor::supervisor_invalid(format!("session generation failed: {error}"))
    })?;
    let session_text = session.as_str().to_owned();
    let pipe_name = format!("assistant-task425-supervisor-{session_text}");
    Ok((session_text, pipe_name))
}

fn connect_and_handshake(
    pipe_name: &str,
    token: &str,
) -> Result<(NamedPipeTransport, assistant_ipc::ServerHello), assistant_ipc::IpcError> {
    let mut transport = NamedPipeTransport::client(pipe_name)?;
    transport.connect(IDENTITY_TIMEOUT)?;
    let capability = match local_control_excel_save_helper_capability() {
        Ok(capability) => capability,
        Err(error) => {
            return Err(assistant_ipc::IpcError::Serialization {
                message: error.to_string(),
            });
        }
    };
    let hello = client_handshake(&mut transport, token, vec![capability], IDENTITY_TIMEOUT)?;
    Ok((transport, hello))
}

fn control_request(
    kind: &str,
    request_id: &str,
    identity: &ProcessIdentity,
    pipe_name: &str,
) -> Result<LocalControlRequest, assistant_ipc::IpcError> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| assistant_ipc::IpcError::Serialization {
            message: error.to_string(),
        })?
        .as_secs();
    let operation_payload = if kind == "start_session" {
        r#"{"operation":"start_session","workbook_path":"C:\\work\\book.xlsx"}"#.to_owned()
    } else {
        format!(r#"{{"operation":{}}}"#, json_string(kind))
    };
    let wire_json = format!(
        r#"{{"LocalControlRequest":{{"channel":"excel_save_helper_v1","request_id":{},"payload":{{"schema_version":1,"message_kind":{},"request_id":{},"task_id":7,"session_id":9,"request_deadline_utc":{},"helper_identity":{{"process_id":{},"start_time_100ns":{},"executable_path":{},"pipe_nonce":{}}},"payload":{}}}}}}}"#,
        json_string(request_id),
        json_string(kind),
        json_string(request_id),
        now + 300,
        identity.process_id,
        identity.start_time_100ns,
        json_string(&identity.executable_path),
        json_string(pipe_name),
        operation_payload
    );
    let message = WireMessage::from_json(wire_json.as_bytes())?;
    let WireMessage::LocalControlRequest(request) = message else {
        return Err(assistant_ipc::IpcError::UnexpectedMessage {
            expected: "LocalControlRequest",
            actual: message.kind(),
        });
    };
    Ok(request)
}

fn json_string(value: &str) -> String {
    let mut escaped = String::from("\"");
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            character => escaped.push(character),
        }
    }
    escaped.push('"');
    escaped
}

fn send_control(
    transport: &mut NamedPipeTransport,
    request: &LocalControlRequest,
) -> Result<LocalControlResponse, assistant_ipc::IpcError> {
    transport.send(
        &WireMessage::LocalControlRequest(request.clone()),
        IDENTITY_TIMEOUT,
    )?;
    let response = transport.recv(IDENTITY_TIMEOUT)?;
    let WireMessage::LocalControlResponse(response) = response else {
        return Err(assistant_ipc::IpcError::UnexpectedMessage {
            expected: "LocalControlResponse",
            actual: response.kind(),
        });
    };
    response.validate_for_request(request)?;
    Ok(response)
}

fn assert_process_gone(process_id: u32) -> PlatformResult<()> {
    let deadline = Instant::now() + IDENTITY_TIMEOUT;
    loop {
        if probe_process_identity(process_id)?.is_none() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(supervisor::supervisor_invalid(format!(
                "helper process remained live after cleanup: {process_id}"
            )));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn test_supervisor_launches_identity_bound_helper_and_completes_handshake() -> PlatformResult<()> {
    let (session, pipe_name) = new_session()?;
    let token = session;
    let request = helper_request(&pipe_name, Duration::from_secs(5))?;
    let mut helper = launch_helper(&request, &token, probe_process_identity)?;
    let process_id = helper.identity().process_id;
    assert!(process_id > 0);
    assert!(helper.identity().start_time_100ns > 0);

    let session = connect_and_handshake(&pipe_name, &token);
    assert!(session.is_ok(), "helper handshake failed");
    let Ok((mut transport, _hello)) = session else {
        return Err(supervisor::supervisor_invalid("helper session unavailable"));
    };
    for (kind, request_id) in [
        ("start_session", "start"),
        ("heartbeat", "heartbeat"),
        ("shutdown", "shutdown"),
    ] {
        let request =
            control_request(kind, request_id, helper.identity(), &pipe_name).map_err(|error| {
                supervisor::supervisor_invalid(format!("control request {kind} failed: {error}"))
            })?;
        let response = send_control(&mut transport, &request).map_err(|error| {
            supervisor::supervisor_invalid(format!("control response {kind} failed: {error}"))
        })?;
        let operation = response
            .payload
            .as_value()
            .get("operation")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        assert_eq!(
            operation,
            if kind == "shutdown" {
                "control_closed"
            } else {
                "accepted"
            }
        );
    }
    let status = helper.wait_for_exit(IDENTITY_TIMEOUT)?;
    assert!(status.success(), "helper status: {status}");
    assert_process_gone(process_id)
}

#[test]
fn test_supervisor_observes_bounded_helper_timeout_and_reaps() -> PlatformResult<()> {
    let (session, pipe_name) = new_session()?;
    let request = helper_request(&pipe_name, Duration::from_secs(2))?;
    let mut helper = launch_helper(&request, &session, probe_process_identity)?;
    let process_id = helper.identity().process_id;
    let status = helper.wait_for_exit(IDENTITY_TIMEOUT)?;
    assert_eq!(status.code(), Some(5));
    assert_process_gone(process_id)
}

#[test]
fn test_supervisor_explicit_termination_leaves_no_helper_process() -> PlatformResult<()> {
    let (session, pipe_name) = new_session()?;
    let request = helper_request(&pipe_name, Duration::from_secs(30))?;
    let mut helper = launch_helper(&request, &session, probe_process_identity)?;
    let process_id = helper.identity().process_id;
    let status = helper.terminate()?;
    assert!(
        !status.success(),
        "terminated helper unexpectedly succeeded"
    );
    assert_process_gone(process_id)
}

#[test]
fn test_supervisor_recovery_never_cleans_excel_while_helper_is_live() {
    assert_eq!(
        decide_recovery_action(
            RecoveryProcessState::Matching,
            Some(RecoveryProcessState::Matching)
        ),
        RecoveryAction::WaitForHelper
    );
    assert_eq!(
        decide_recovery_action(
            RecoveryProcessState::Missing,
            Some(RecoveryProcessState::Matching)
        ),
        RecoveryAction::TerminateExcel
    );
}
