//! Process-entry integration tests for the Excel save-helper Host supervisor.
//!
//! These tests launch the real helper binary, capture its complete process
//! identity, complete one authenticated IPC handshake or bounded timeout, and
//! verify that no helper process remains.

#![cfg(windows)]

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use assistant_ipc::{
    LocalControlRequest, LocalControlResponse, NamedPipeTransport, Transport, WireMessage,
    client_handshake, generate_session_id, local_control_excel_save_helper_capability,
};
use assistant_platform_api::{PlatformError, PlatformResult};

#[allow(dead_code)]
#[path = "../src/cdp/json.rs"]
mod json;

mod cdp {
    pub use crate::json::*;
}

#[path = "../src/excel_save_helper_recovery_identity.rs"]
mod excel_save_helper_recovery_identity;
mod excel_save_helper_recovery_runtime {
    pub use crate::excel_save_helper_recovery_identity::{
        ProcessIdentity, recovery_invalid as supervisor_invalid,
        recovery_io_error as supervisor_path_io_error, same_image_path,
    };

    #[path = "../../src/excel_save_helper_supervisor_recovery.rs"]
    mod implementation;

    pub use implementation::{
        CleanControlExpectation, CleanControlObservation, RecoveryAction, RecoveryProcessState,
        cleanup_clean_control_journals, decide_recovery_action,
    };
}
#[path = "../src/excel_save_helper_supervisor.rs"]
mod supervisor;

use excel_save_helper_recovery_runtime::{
    CleanControlExpectation, CleanControlObservation, ProcessIdentity as RecoveryProcessIdentity,
    RecoveryAction, RecoveryProcessState, cleanup_clean_control_journals, decide_recovery_action,
};
use supervisor::{
    HelperLaunchRequest, HelperLaunchRoots, ProcessIdentity, launch_helper,
    terminate_recovery_excel,
};

const HELPER_BINARY: &str = env!("CARGO_BIN_EXE_assistant-excel-save-helper");
const SLEEPER_BINARY: &str = env!("CARGO_BIN_EXE_assistant-test-sleeper");
const TOKEN_ENVIRONMENT: &str = "TASK425_HELPER_TOKEN";
const SLEEPER_SLEEP_MS_ENVIRONMENT: &str = "ASSISTANT_SLEEP_MS";
const SLEEPER_CHILD_PID_FILE_ENVIRONMENT: &str = "ASSISTANT_CONTROLLED_CHILD_PID_FILE";
const SLEEPER_SLEEP_MILLIS: &str = "60000";
const IDENTITY_TIMEOUT: Duration = Duration::from_secs(5);
static NEXT_JOURNAL_ROOT: AtomicU64 = AtomicU64::new(1);

struct TestJournalRoot {
    parent: PathBuf,
    path: PathBuf,
    shadow_path: PathBuf,
}

struct ControlledProcess {
    child: Option<Child>,
    identity: ProcessIdentity,
    descendant_identity: ProcessIdentity,
}

impl ControlledProcess {
    fn spawn(root: &Path) -> PlatformResult<Self> {
        let child_pid_path = root.join("controlled-child.pid");
        let mut command = Command::new(SLEEPER_BINARY);
        command
            .env(SLEEPER_SLEEP_MS_ENVIRONMENT, SLEEPER_SLEEP_MILLIS)
            .env(SLEEPER_CHILD_PID_FILE_ENVIRONMENT, &child_pid_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
        let mut child = command.spawn().map_err(|error| {
            supervisor::supervisor_io_error("spawn controlled process", 0, &error)
        })?;
        let process_id = child.id();
        let deadline = Instant::now() + IDENTITY_TIMEOUT;
        let mut descendant_identity = None;
        let setup = wait_for_controlled_identity(process_id, deadline).and_then(|identity| {
            let process_id = read_controlled_child_pid(&child_pid_path, deadline)?;
            let child_identity = probe_process_identity(process_id)?.ok_or_else(|| {
                supervisor::supervisor_invalid("controlled child identity was not observable")
            })?;
            descendant_identity = Some(child_identity.clone());
            Ok((identity, child_identity))
        });
        match setup {
            Ok((identity, descendant_identity)) => Ok(Self {
                child: Some(child),
                identity,
                descendant_identity,
            }),
            Err(error) => Err(cleanup_spawn_failure(
                &mut child,
                process_id,
                descendant_identity.as_ref(),
                Instant::now() + IDENTITY_TIMEOUT,
                error,
            )),
        }
    }

    fn wait_for_exit(&mut self, timeout: Duration) -> PlatformResult<ExitStatus> {
        let child = self
            .child
            .as_mut()
            .ok_or_else(|| supervisor::supervisor_invalid("controlled process already reaped"))?;
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = child.try_wait().map_err(|error| {
                supervisor::supervisor_io_error(
                    "poll controlled process exit",
                    self.identity.process_id,
                    &error,
                )
            })? {
                self.child.take();
                return Ok(status);
            }
            if Instant::now() >= deadline {
                return Err(supervisor::supervisor_invalid(
                    "controlled process did not exit before its deadline",
                ));
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn is_running(&mut self) -> PlatformResult<bool> {
        let child = self
            .child
            .as_mut()
            .ok_or_else(|| supervisor::supervisor_invalid("controlled process already reaped"))?;
        child
            .try_wait()
            .map(|status| status.is_none())
            .map_err(|error| {
                supervisor::supervisor_io_error(
                    "poll controlled process state",
                    self.identity.process_id,
                    &error,
                )
            })
    }

    fn terminate(&mut self) -> PlatformResult<ExitStatus> {
        let child = self
            .child
            .as_mut()
            .ok_or_else(|| supervisor::supervisor_invalid("controlled process already reaped"))?;
        let deadline = Instant::now() + IDENTITY_TIMEOUT;
        let status = terminate_controlled_process(child, self.identity.process_id, deadline)?;
        self.child.take();
        Ok(status)
    }
}

fn wait_for_controlled_identity(
    process_id: u32,
    deadline: Instant,
) -> PlatformResult<ProcessIdentity> {
    loop {
        if let Some(identity) = probe_process_identity(process_id)? {
            return Ok(identity);
        }
        if Instant::now() >= deadline {
            return Err(supervisor::supervisor_invalid(
                "controlled process identity was not observable before its deadline",
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn cleanup_spawn_failure(
    child: &mut Child,
    process_id: u32,
    descendant_identity: Option<&ProcessIdentity>,
    deadline: Instant,
    error: PlatformError,
) -> PlatformError {
    let root_result = terminate_controlled_process(child, process_id, deadline);
    let descendant_result = descendant_identity.map_or(Ok(()), |identity| {
        terminate_controlled_identity(identity, deadline)
    });
    match (root_result, descendant_result) {
        (Ok(_), Ok(())) => error,
        (root_result, descendant_result) => supervisor::supervisor_invalid(format!(
            "{error}; cleanup failures: root={root_result:?}, descendant={descendant_result:?}"
        )),
    }
}

fn read_controlled_child_pid(path: &Path, deadline: Instant) -> PlatformResult<u32> {
    loop {
        if let Ok(text) = fs::read_to_string(path) {
            let text = text.trim();
            if !text.is_empty() {
                return text.parse::<u32>().map_err(|error| {
                    supervisor::supervisor_invalid(format!(
                        "controlled child pid is invalid: {error}"
                    ))
                });
            }
        }
        if Instant::now() >= deadline {
            return Err(supervisor::supervisor_invalid(
                "controlled child pid was not observable before its deadline",
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

impl Drop for ControlledProcess {
    fn drop(&mut self) {
        let deadline = Instant::now() + IDENTITY_TIMEOUT;
        let root_running = self
            .child
            .as_mut()
            .is_some_and(|child| !matches!(child.try_wait(), Ok(Some(_))));
        if root_running
            && let Some(child) = self.child.as_mut()
            && terminate_controlled_process(child, self.identity.process_id, deadline).is_err()
        {
            // The known descendant identity below still provides a cleanup fallback.
        }
        if let Some(child) = self.child.take() {
            drop(child);
        }
        if Instant::now() < deadline
            && terminate_controlled_identity(&self.descendant_identity, deadline).is_err()
        {
            // Tests also assert both PIDs disappear.
        }
    }
}

fn terminate_controlled_identity(
    identity: &ProcessIdentity,
    deadline: Instant,
) -> PlatformResult<()> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(supervisor::supervisor_invalid(
            "controlled process cleanup deadline expired",
        ));
    }
    let timeout_millis = u64::try_from(remaining.as_millis())
        .unwrap_or(u64::MAX)
        .clamp(1, 5_000);
    let status = Command::new(SLEEPER_BINARY)
        .arg("--terminate")
        .arg(identity.process_id.to_string())
        .arg(identity.start_time_100ns.to_string())
        .arg(timeout_millis.to_string())
        .arg(&identity.executable_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| {
            supervisor::supervisor_io_error(
                "start identity-matched sleeper termination",
                identity.process_id,
                &error,
            )
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(supervisor::supervisor_invalid(format!(
            "identity-matched sleeper termination failed for pid {}: {status}",
            identity.process_id
        )))
    }
}

fn terminate_controlled_process(
    child: &mut Child,
    process_id: u32,
    deadline: Instant,
) -> PlatformResult<ExitStatus> {
    if let Ok(Some(status)) = child.try_wait() {
        return Ok(status);
    }
    let taskkill_result = Command::new("taskkill.exe")
        .args(["/PID", &process_id.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let taskkill_succeeded = matches!(&taskkill_result, Ok(status) if status.success());
    if !taskkill_succeeded && child.kill().is_err() {
        // The child may already have exited; the bounded poll below still reaps it.
    }
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err(match taskkill_result {
                Ok(status) => supervisor::supervisor_invalid(format!(
                    "controlled process-tree reap exceeded its deadline; taskkill={status}"
                )),
                Err(error) => supervisor::supervisor_io_error(
                    "start controlled process-tree termination",
                    process_id,
                    &error,
                ),
            });
        }
        thread::sleep(Duration::from_millis(20));
    }
}

impl TestJournalRoot {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_JOURNAL_ROOT.fetch_add(1, Ordering::Relaxed);
        let parent = std::env::temp_dir().join(format!(
            "assistant-task463-helper-fixture-{}-{sequence}",
            std::process::id()
        ));
        let path = parent.join("journals");
        let shadow_path = parent.join("shadows");
        fs::create_dir_all(&path).map_err(|error| {
            supervisor::supervisor_io_error("create test journal root", 0, &error)
        })?;
        fs::create_dir_all(&shadow_path).map_err(|error| {
            supervisor::supervisor_io_error("create test shadow root", 0, &error)
        })?;
        Ok(Self {
            parent,
            path,
            shadow_path,
        })
    }

    fn fixture_root(&self) -> &Path {
        &self.parent
    }
}

impl Drop for TestJournalRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.parent).is_err() {
            // Test cleanup remains best effort after assertions complete.
        }
    }
}

fn helper_request(
    pipe_name: &str,
    timeout: Duration,
    root: &TestJournalRoot,
) -> PlatformResult<HelperLaunchRequest> {
    let host_image = std::env::current_exe()
        .map_err(|error| supervisor::supervisor_io_error("locate Host image", 0, &error))?;
    HelperLaunchRequest::new(
        PathBuf::from(HELPER_BINARY),
        pipe_name.to_owned(),
        TOKEN_ENVIRONMENT.to_owned(),
        host_image,
        HelperLaunchRoots::new(root.path.clone(), root.shadow_path.clone()),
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
        r#"{{"LocalControlRequest":{{"channel":"excel_save_helper_v1","request_id":{},"payload":{{"schema_version":2,"message_kind":{},"request_id":{},"task_id":7,"session_id":9,"request_deadline_utc":{},"helper_identity":{{"process_id":{},"start_time_100ns":{},"executable_path":{},"pipe_nonce":{}}},"payload":{}}}}}}}"#,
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

fn unix_time_seconds() -> PlatformResult<u64> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| supervisor::supervisor_invalid(format!("system clock failed: {error}")))
}

fn journal_file_names(root: &Path) -> PlatformResult<Vec<String>> {
    let entries = fs::read_dir(root)
        .map_err(|error| supervisor::supervisor_io_error("read helper journal root", 0, &error))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            supervisor::supervisor_io_error("read helper journal entry", 0, &error)
        })?;
        if entry
            .path()
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
        {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

fn assert_process_gone(process_id: u32) -> PlatformResult<()> {
    wait_for_controlled_processes_gone(&[process_id], Instant::now() + IDENTITY_TIMEOUT)
}

fn recovery_process_identity(identity: &ProcessIdentity) -> RecoveryProcessIdentity {
    RecoveryProcessIdentity {
        process_id: identity.process_id,
        start_time_100ns: identity.start_time_100ns,
        executable_path: identity.executable_path.clone(),
    }
}

fn wait_for_controlled_processes_gone(
    process_ids: &[u32],
    deadline: Instant,
) -> PlatformResult<()> {
    loop {
        let mut all_gone = true;
        for process_id in process_ids {
            if probe_process_identity(*process_id)?.is_some() {
                all_gone = false;
                break;
            }
        }
        if all_gone {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(supervisor::supervisor_invalid(format!(
                "controlled processes remained live after cleanup: {process_ids:?}"
            )));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn test_supervisor_launches_identity_bound_helper_and_completes_handshake() -> PlatformResult<()> {
    let (session, pipe_name) = new_session()?;
    let token = session;
    let journal_root = TestJournalRoot::new()?;
    let request = helper_request(&pipe_name, Duration::from_secs(5), &journal_root)?;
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
    let journal_root = TestJournalRoot::new()?;
    let request = helper_request(&pipe_name, Duration::from_secs(2), &journal_root)?;
    let mut helper = launch_helper(&request, &session, probe_process_identity)?;
    let process_id = helper.identity().process_id;
    let status = helper.wait_for_exit(IDENTITY_TIMEOUT)?;
    assert_eq!(status.code(), Some(5));
    assert_process_gone(process_id)
}

#[test]
fn test_supervisor_explicit_termination_leaves_no_helper_process() -> PlatformResult<()> {
    let (session, pipe_name) = new_session()?;
    let journal_root = TestJournalRoot::new()?;
    let request = helper_request(&pipe_name, Duration::from_secs(30), &journal_root)?;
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
fn test_supervisor_crash_before_clean_shutdown_retains_early_journals() -> PlatformResult<()> {
    let (session, pipe_name) = new_session()?;
    let journal_root = TestJournalRoot::new()?;
    let request = helper_request(&pipe_name, Duration::from_secs(30), &journal_root)?;
    let mut helper = launch_helper(&request, &session, probe_process_identity)?;
    let helper_identity = helper.identity().clone();
    let process_id = helper.identity().process_id;
    let (mut transport, _hello) = connect_and_handshake(&pipe_name, &session)
        .map_err(|error| supervisor::supervisor_invalid(format!("handshake failed: {error}")))?;

    let start = control_request("start_session", "start", &helper_identity, &pipe_name).map_err(
        |error| supervisor::supervisor_invalid(format!("start request failed: {error}")),
    )?;
    let response = send_control(&mut transport, &start).map_err(|error| {
        supervisor::supervisor_invalid(format!("start response failed: {error}"))
    })?;
    assert_eq!(
        response
            .payload
            .as_value()
            .get("operation")
            .and_then(|value| value.as_str()),
        Some("accepted")
    );

    let journals_before = journal_file_names(&journal_root.path)?;
    assert_eq!(journals_before.len(), 2);
    assert!(
        journals_before
            .iter()
            .any(|name| name.contains("-starting-"))
    );
    assert!(journals_before.iter().any(|name| name.contains("-open-")));
    assert!(
        !journals_before
            .iter()
            .any(|name| name.contains("-terminal-"))
    );

    let status = helper.terminate()?;
    assert!(
        !status.success(),
        "crash simulation unexpectedly reported clean helper exit"
    );
    assert_process_gone(process_id)?;
    assert_eq!(journal_file_names(&journal_root.path)?, journals_before);

    let recovery_helper_identity = recovery_process_identity(&helper_identity);
    let expectation = CleanControlExpectation {
        start_request_id: "start",
        task_id: 7,
        session_id: 9,
        helper_identity: &recovery_helper_identity,
        pipe_nonce: &pipe_name,
    };
    let Err(error) = cleanup_clean_control_journals(
        &journal_root.path,
        unix_time_seconds()?,
        &expectation,
        CleanControlObservation {
            clean_response_observed: false,
            helper_state: RecoveryProcessState::Missing,
        },
    ) else {
        return Err(supervisor::supervisor_invalid(
            "crash journal was unexpectedly cleaned without control_closed",
        ));
    };
    assert_eq!(
        error.code(),
        assistant_platform_api::ErrorCode::ToolInvalidArgs
    );
    assert_eq!(journal_file_names(&journal_root.path)?, journals_before);

    assert_eq!(
        decide_recovery_action(
            RecoveryProcessState::Missing,
            Some(RecoveryProcessState::Matching)
        ),
        RecoveryAction::TerminateExcel
    );
    assert_eq!(
        decide_recovery_action(RecoveryProcessState::Missing, None),
        RecoveryAction::Incident
    );
    Ok(())
}

#[test]
fn test_recovery_termination_executes_only_identity_matched_process() -> PlatformResult<()> {
    let root = TestJournalRoot::new()?;
    let mut process = ControlledProcess::spawn(root.fixture_root())?;
    let process_id = process.identity.process_id;
    let descendant_process_id = process.descendant_identity.process_id;
    terminate_recovery_excel(
        &process.identity,
        RecoveryProcessState::Missing,
        RecoveryProcessState::Matching,
    )?;
    let status = process.wait_for_exit(IDENTITY_TIMEOUT)?;
    assert!(
        !status.success(),
        "identity-matched controlled process unexpectedly exited cleanly"
    );
    assert_process_gone(process_id)?;
    assert_process_gone(descendant_process_id)
}

#[test]
fn test_recovery_termination_rejects_stale_identity_and_live_helper() -> PlatformResult<()> {
    let root = TestJournalRoot::new()?;
    let mut process = ControlledProcess::spawn(root.fixture_root())?;
    let process_id = process.identity.process_id;
    let descendant_process_id = process.descendant_identity.process_id;
    let mut stale_identity = process.identity.clone();
    stale_identity.start_time_100ns = stale_identity.start_time_100ns.saturating_add(1);

    let Err(stale_error) = terminate_recovery_excel(
        &stale_identity,
        RecoveryProcessState::Missing,
        RecoveryProcessState::Matching,
    ) else {
        return Err(supervisor::supervisor_invalid(
            "stale recovery identity unexpectedly terminated the process",
        ));
    };
    assert_eq!(stale_error.code(), assistant_platform_api::ErrorCode::Fatal);
    assert!(process.is_running()?);
    assert!(probe_process_identity(descendant_process_id)?.is_some());

    let Err(live_error) = terminate_recovery_excel(
        &process.identity,
        RecoveryProcessState::Matching,
        RecoveryProcessState::Matching,
    ) else {
        return Err(supervisor::supervisor_invalid(
            "live-helper recovery decision unexpectedly terminated Excel",
        ));
    };
    assert_eq!(
        live_error.code(),
        assistant_platform_api::ErrorCode::ToolInvalidArgs
    );
    assert!(process.is_running()?);
    assert!(probe_process_identity(descendant_process_id)?.is_some());

    let status = process.terminate()?;
    assert!(
        !status.success(),
        "controlled process cleanup unexpectedly reported a clean exit"
    );
    assert_process_gone(process_id)?;
    assert_process_gone(descendant_process_id)
}

#[test]
fn test_controlled_process_drop_terminates_descendant_after_root_exit() -> PlatformResult<()> {
    let root = TestJournalRoot::new()?;
    let mut process = ControlledProcess::spawn(root.fixture_root())?;
    let root_process_id = process.identity.process_id;
    let descendant_process_id = process.descendant_identity.process_id;
    let root_child = process
        .child
        .as_mut()
        .ok_or_else(|| supervisor::supervisor_invalid("controlled root handle missing"))?;
    root_child.kill().map_err(|error| {
        supervisor::supervisor_io_error("kill controlled sleeper root", root_process_id, &error)
    })?;
    let status = root_child.wait().map_err(|error| {
        supervisor::supervisor_io_error("reap controlled sleeper root", root_process_id, &error)
    })?;
    assert!(!status.success());
    if let Some(root_child) = process.child.take() {
        drop(root_child);
    }
    assert_process_gone(root_process_id)?;
    assert!(probe_process_identity(descendant_process_id)?.is_some());

    drop(process);
    assert_process_gone(descendant_process_id)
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
