//! Process-entry checks for the Excel save-helper binary.
//!
//! These tests exercise the standalone executable itself: authenticated
//! `NamedPipe` success, complete process identity, stable failure exit codes,
//! and CLI parsing before a pipe is opened.

#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use assistant_ipc::{
    IpcError, LocalControlRequest, LocalControlResponse, NamedPipeTransport, Transport,
    WireMessage, client_handshake, generate_session_id, local_control_excel_save_helper_capability,
};

const HELPER_BINARY: &str = env!("CARGO_BIN_EXE_assistant-excel-save-helper");
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

struct ChildGuard {
    child: Option<Child>,
}

impl ChildGuard {
    const fn new(child: Child) -> Self {
        Self { child: Some(child) }
    }

    fn process_id(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    fn finish(mut self) -> ExitStatus {
        let Some(child) = self.child.as_mut() else {
            std::process::abort();
        };
        let status = child.wait().unwrap_or_else(|_| std::process::abort());
        self.child.take();
        status
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let Some(child) = self.child.as_mut() else {
            return;
        };
        match child.try_wait() {
            Ok(Some(_)) => {}
            Ok(None) => {
                if child.kill().is_err() {
                    std::process::abort();
                }
            }
            Err(_) => std::process::abort(),
        }
        if child.wait().is_err() {
            std::process::abort();
        }
    }
}

#[derive(Debug)]
struct ObservedIdentity {
    process_id: u32,
    start_time_100ns: u64,
    executable_path: String,
}

struct TestJournalRoot {
    parent: PathBuf,
    path: PathBuf,
    shadow_path: PathBuf,
}

impl TestJournalRoot {
    fn new(session: &str) -> Self {
        let parent = std::env::temp_dir().join(format!("assistant-task463-binary-{session}"));
        let path = parent.join("journals");
        let shadow_path = parent.join("shadows");
        fs::create_dir_all(&path).unwrap_or_else(|_| std::process::abort());
        fs::create_dir_all(&shadow_path).unwrap_or_else(|_| std::process::abort());
        Self {
            parent,
            path,
            shadow_path,
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn shadow_path(&self) -> &Path {
        &self.shadow_path
    }
}

impl Drop for TestJournalRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.parent).is_err() {
            // Test cleanup is best effort after assertions complete.
        }
    }
}

fn helper_session() -> (String, String, String, TestJournalRoot) {
    let session = generate_session_id();
    assert!(session.is_ok(), "helper binary test session: {session:?}");
    let Ok(session) = session else {
        std::process::abort();
    };
    let session_text = session.as_str().to_string();
    (
        session_text.clone(),
        format!("assistant-task423-binary-{session_text}"),
        session_text.clone(),
        TestJournalRoot::new(&session_text),
    )
}

fn spawn_helper(
    pipe_name: &str,
    token_environment: &str,
    token: &str,
    host_image: &str,
    roots: &TestJournalRoot,
    timeout_ms: u64,
) -> ChildGuard {
    let child = Command::new(HELPER_BINARY)
        .arg("--pipe")
        .arg(pipe_name)
        .arg("--token-env")
        .arg(token_environment)
        .arg("--host-image")
        .arg(host_image)
        .arg("--journal-root")
        .arg(roots.path())
        .arg("--shadow-root")
        .arg(roots.shadow_path())
        .arg("--timeout-ms")
        .arg(timeout_ms.to_string())
        .env(token_environment, token)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    assert!(child.is_ok(), "helper binary spawn failed: {child:?}");
    child.map_or_else(|_| std::process::abort(), ChildGuard::new)
}

fn capture_helper_identity(child: &ChildGuard) -> ObservedIdentity {
    let process_id = child.process_id();
    assert!(process_id.is_some(), "helper binary process id unavailable");
    let process_id = process_id.unwrap_or(0);
    let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
    loop {
        let observation = powershell_process_identity(process_id);
        assert!(
            observation.is_ok(),
            "helper binary identity query failed: {observation:?}"
        );
        let Ok(observation) = observation else {
            std::process::abort();
        };
        if let Some(observation) = observation {
            return observation;
        }
        let within_deadline = Instant::now() < deadline;
        assert!(
            within_deadline,
            "helper binary identity did not become available"
        );
        if !within_deadline {
            std::process::abort();
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn control_request(
    kind: &str,
    request_id: &str,
    identity: &ObservedIdentity,
    pipe_name: &str,
) -> Result<LocalControlRequest, IpcError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| IpcError::Serialization {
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
        return Err(IpcError::UnexpectedMessage {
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
) -> Result<LocalControlResponse, IpcError> {
    transport.send(
        &WireMessage::LocalControlRequest(request.clone()),
        HANDSHAKE_TIMEOUT,
    )?;
    let response = transport.recv(HANDSHAKE_TIMEOUT)?;
    let WireMessage::LocalControlResponse(response) = response else {
        return Err(IpcError::UnexpectedMessage {
            expected: "LocalControlResponse",
            actual: response.kind(),
        });
    };
    response.validate_for_request(request)?;
    Ok(response)
}

fn response_fields(response: &LocalControlResponse) -> (&str, bool) {
    let Some(fields) = response.payload.as_value().as_object() else {
        return ("", false);
    };
    (
        fields
            .get("operation")
            .and_then(|value| value.as_str())
            .unwrap_or(""),
        fields
            .get("control_closed")
            .is_some_and(|value| value.as_bool() == Some(true)),
    )
}

fn powershell_process_identity(process_id: u32) -> Result<Option<ObservedIdentity>, String> {
    let script = format!(
        "$p = Get-Process -Id {process_id} -ErrorAction Stop; \
         [Console]::WriteLine($p.StartTime.ToFileTimeUtc()); \
         [Console]::WriteLine($p.Path)"
    );
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut lines = text.lines();
    let start_time = lines
        .next()
        .ok_or_else(|| "process identity omitted creation time".to_string())?
        .parse::<u64>()
        .map_err(|_| "process identity creation time is invalid".to_string())?;
    let executable_path = lines
        .next()
        .filter(|path| !path.is_empty())
        .ok_or_else(|| "process identity omitted executable path".to_string())?;
    Ok(Some(ObservedIdentity {
        process_id,
        start_time_100ns: start_time,
        executable_path: executable_path.to_string(),
    }))
}

fn connect_and_handshake(
    pipe_name: &str,
    token: &str,
) -> Result<assistant_ipc::ServerHello, assistant_ipc::IpcError> {
    open_session(pipe_name, token).map(|(_transport, hello)| hello)
}

fn open_session(
    pipe_name: &str,
    token: &str,
) -> Result<(NamedPipeTransport, assistant_ipc::ServerHello), assistant_ipc::IpcError> {
    let mut transport = NamedPipeTransport::client(pipe_name)?;
    transport.connect(HANDSHAKE_TIMEOUT)?;
    let capability = local_control_excel_save_helper_capability()?;
    let hello = client_handshake(&mut transport, token, vec![capability], HANDSHAKE_TIMEOUT)?;
    Ok((transport, hello))
}

fn same_image_path(expected: &str, actual: &str) -> bool {
    normalize_image_path(expected) == normalize_image_path(actual)
}

fn normalize_image_path(path: &str) -> String {
    let without_extended_prefix = path.strip_prefix(r"\\?\").unwrap_or(path);
    without_extended_prefix
        .replace('/', "\\")
        .to_ascii_lowercase()
}

#[test]
fn test_excel_save_helper_binary_completes_control_only_shutdown() {
    let (_session, pipe_name, token, journal_root) = helper_session();
    let Ok(host_image) = std::env::current_exe() else {
        std::process::abort();
    };
    let child = spawn_helper(
        &pipe_name,
        "TASK423_BINARY_TOKEN",
        &token,
        host_image.to_string_lossy().as_ref(),
        &journal_root,
        5_000,
    );
    let identity = capture_helper_identity(&child);
    assert_eq!(identity.process_id, child.process_id().unwrap_or(0));
    assert!(identity.start_time_100ns > 0);
    assert!(same_image_path(&identity.executable_path, HELPER_BINARY));

    let session = open_session(&pipe_name, &token);
    assert!(session.is_ok(), "helper binary handshake failed");
    let Ok((mut transport, _hello)) = session else {
        std::process::abort();
    };

    for (kind, request_id) in [
        ("start_session", "start"),
        ("heartbeat", "heartbeat"),
        ("shutdown", "shutdown"),
    ] {
        let request = control_request(kind, request_id, &identity, &pipe_name);
        assert!(request.is_ok(), "control request {kind}: {request:?}");
        let Ok(request) = request else {
            std::process::abort();
        };
        let response = send_control(&mut transport, &request);
        assert!(response.is_ok(), "control response {kind}: {response:?}");
        let Ok(response) = response else {
            std::process::abort();
        };
        let (operation, closed) = response_fields(&response);
        assert_eq!(
            operation,
            if kind == "shutdown" {
                "control_closed"
            } else {
                "accepted"
            }
        );
        assert_eq!(closed, kind == "shutdown");
    }

    let status = child.finish();
    assert!(status.success(), "helper binary status: {status}");
    let journals = fs::read_dir(journal_root.path()).map(|entries| {
        entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect::<Vec<_>>()
    });
    assert!(journals.is_ok(), "journal root: {journals:?}");
    let Ok(journals) = journals else {
        std::process::abort();
    };
    assert_eq!(journals.len(), 2, "journal files: {journals:?}");
    let journal_text = journals
        .iter()
        .filter_map(|path| fs::read_to_string(path).ok())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(journal_text.contains("\"phase\":\"starting\""));
    assert!(journal_text.contains("\"phase\":\"open\""));
    assert!(!journal_text.contains("\"phase\":\"terminal\""));
}

#[test]
fn test_excel_save_helper_binary_rejects_wrong_host_with_exit_four() {
    let (_session, pipe_name, token, journal_root) = helper_session();
    let Ok(host_image) = std::env::current_exe() else {
        std::process::abort();
    };
    let wrong_host = format!("{}.wrong", host_image.to_string_lossy());
    let child = spawn_helper(
        &pipe_name,
        "TASK423_BINARY_TOKEN",
        &token,
        &wrong_host,
        &journal_root,
        5_000,
    );
    let _identity = capture_helper_identity(&child);

    let handshake = connect_and_handshake(&pipe_name, &token);
    assert!(
        handshake.is_err(),
        "wrong-host binary handshake unexpectedly passed"
    );
    let status = child.finish();
    assert_eq!(status.code(), Some(4));
}

#[test]
fn test_excel_save_helper_binary_rejects_wrong_token_with_exit_five() {
    let (_session, pipe_name, token, journal_root) = helper_session();
    let Ok(host_image) = std::env::current_exe() else {
        std::process::abort();
    };
    let child = spawn_helper(
        &pipe_name,
        "TASK423_BINARY_TOKEN",
        &token,
        host_image.to_string_lossy().as_ref(),
        &journal_root,
        5_000,
    );
    let _identity = capture_helper_identity(&child);

    let wrong_token = "ffffffffffffffffffffffffffffffff";
    let handshake = connect_and_handshake(&pipe_name, wrong_token);
    assert!(
        handshake.is_err(),
        "wrong-token binary handshake unexpectedly passed"
    );
    let status = child.finish();
    assert_eq!(status.code(), Some(5));
}

#[test]
fn test_excel_save_helper_binary_accept_timeout_is_exit_five() {
    let (_session, pipe_name, token, journal_root) = helper_session();
    let Ok(host_image) = std::env::current_exe() else {
        std::process::abort();
    };
    let child = spawn_helper(
        &pipe_name,
        "TASK423_BINARY_TOKEN",
        &token,
        host_image.to_string_lossy().as_ref(),
        &journal_root,
        100,
    );
    let status = child.finish();
    assert_eq!(status.code(), Some(5));
}

#[test]
fn test_excel_save_helper_binary_rejects_unknown_argument() {
    let output = Command::new(HELPER_BINARY).arg("--run").output();
    assert!(output.is_ok(), "helper binary failed to start: {output:?}");
    let Ok(output) = output else {
        return;
    };
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn test_excel_save_helper_binary_reports_missing_token_environment() {
    let roots = TestJournalRoot::new("missing-token");
    let current_executable = std::env::current_exe();
    assert!(
        current_executable.is_ok(),
        "current executable unavailable: {current_executable:?}"
    );
    let Ok(current_executable) = current_executable else {
        return;
    };
    let output = Command::new(HELPER_BINARY)
        .arg("--pipe")
        .arg("assistant-task423-binary")
        .arg("--token-env")
        .arg("TASK423_BINARY_MISSING_TOKEN")
        .arg("--host-image")
        .arg(current_executable)
        .arg("--journal-root")
        .arg(roots.path())
        .arg("--shadow-root")
        .arg(roots.shadow_path())
        .arg("--timeout-ms")
        .arg("5000")
        .output();
    assert!(output.is_ok(), "helper binary failed to start: {output:?}");
    let Ok(output) = output else {
        return;
    };
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn test_excel_save_helper_binary_requires_distinct_shadow_root() {
    let roots = TestJournalRoot::new("shadow-root-validation");
    let Ok(current_executable) = std::env::current_exe() else {
        std::process::abort();
    };
    let missing = Command::new(HELPER_BINARY)
        .arg("--pipe")
        .arg("assistant-task463-binary")
        .arg("--token-env")
        .arg("TASK423_BINARY_TOKEN")
        .arg("--host-image")
        .arg(&current_executable)
        .arg("--journal-root")
        .arg(roots.path())
        .arg("--timeout-ms")
        .arg("5000")
        .output();
    assert!(
        matches!(missing, Ok(ref output) if output.status.code() == Some(2)),
        "missing --shadow-root was not rejected: {missing:?}"
    );
    let overlapping = Command::new(HELPER_BINARY)
        .arg("--pipe")
        .arg("assistant-task463-binary")
        .arg("--token-env")
        .arg("TASK423_BINARY_TOKEN")
        .arg("--host-image")
        .arg(&current_executable)
        .arg("--journal-root")
        .arg(roots.path())
        .arg("--shadow-root")
        .arg(roots.path())
        .arg("--timeout-ms")
        .arg("5000")
        .output();
    assert!(
        matches!(overlapping, Ok(ref output) if output.status.code() == Some(2)),
        "overlapping --shadow-root was not rejected: {overlapping:?}"
    );
}
