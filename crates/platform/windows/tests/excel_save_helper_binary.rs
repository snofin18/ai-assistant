//! Process-entry checks for the Excel save-helper binary.
//!
//! These tests exercise the standalone executable itself: authenticated
//! `NamedPipe` success, complete process identity, stable failure exit codes,
//! and CLI parsing before a pipe is opened.

#![cfg(windows)]

use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use assistant_ipc::{NamedPipeTransport, Transport, client_handshake, generate_session_id};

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

fn helper_session() -> (String, String, String) {
    let session = generate_session_id();
    assert!(session.is_ok(), "helper binary test session: {session:?}");
    let Ok(session) = session else {
        std::process::abort();
    };
    let session_text = session.as_str().to_string();
    (
        session_text.clone(),
        format!("assistant-task423-binary-{session_text}"),
        session_text,
    )
}

fn spawn_helper(
    pipe_name: &str,
    token_environment: &str,
    token: &str,
    host_image: &str,
    timeout_ms: u64,
) -> ChildGuard {
    let child = Command::new(HELPER_BINARY)
        .arg("--pipe")
        .arg(pipe_name)
        .arg("--token-env")
        .arg(token_environment)
        .arg("--host-image")
        .arg(host_image)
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
    let mut transport = NamedPipeTransport::client(pipe_name)?;
    transport.connect(HANDSHAKE_TIMEOUT)?;
    client_handshake(&mut transport, token, Vec::new(), HANDSHAKE_TIMEOUT)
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
fn test_excel_save_helper_binary_completes_authenticated_handshake() {
    let (_session, pipe_name, token) = helper_session();
    let Ok(host_image) = std::env::current_exe() else {
        std::process::abort();
    };
    let child = spawn_helper(
        &pipe_name,
        "TASK423_BINARY_TOKEN",
        &token,
        host_image.to_string_lossy().as_ref(),
        5_000,
    );
    let identity = capture_helper_identity(&child);
    assert_eq!(identity.process_id, child.process_id().unwrap_or(0));
    assert!(identity.start_time_100ns > 0);
    assert!(same_image_path(&identity.executable_path, HELPER_BINARY));

    let handshake = connect_and_handshake(&pipe_name, &token);
    assert!(handshake.is_ok(), "helper binary handshake: {handshake:?}");

    let status = child.finish();
    assert!(status.success(), "helper binary status: {status}");
}

#[test]
fn test_excel_save_helper_binary_rejects_wrong_host_with_exit_four() {
    let (_session, pipe_name, token) = helper_session();
    let Ok(host_image) = std::env::current_exe() else {
        std::process::abort();
    };
    let wrong_host = format!("{}.wrong", host_image.to_string_lossy());
    let child = spawn_helper(
        &pipe_name,
        "TASK423_BINARY_TOKEN",
        &token,
        &wrong_host,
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
    let (_session, pipe_name, token) = helper_session();
    let Ok(host_image) = std::env::current_exe() else {
        std::process::abort();
    };
    let child = spawn_helper(
        &pipe_name,
        "TASK423_BINARY_TOKEN",
        &token,
        host_image.to_string_lossy().as_ref(),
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
    let (_session, pipe_name, token) = helper_session();
    let Ok(host_image) = std::env::current_exe() else {
        std::process::abort();
    };
    let child = spawn_helper(
        &pipe_name,
        "TASK423_BINARY_TOKEN",
        &token,
        host_image.to_string_lossy().as_ref(),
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
        .arg("--timeout-ms")
        .arg("5000")
        .output();
    assert!(output.is_ok(), "helper binary failed to start: {output:?}");
    let Ok(output) = output else {
        return;
    };
    assert_eq!(output.status.code(), Some(3));
}
