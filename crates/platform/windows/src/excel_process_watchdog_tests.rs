//! Tests for the platform-private Excel process watchdog.
//!
//! Responsibilities:
//! - prove arm/disarm and stale-identity behavior with a scripted backend;
//! - prove Windows verified termination on a controlled, non-GUI process tree.
//!
//! Boundaries:
//! - fake tests never create Excel or COM;
//! - the Windows test spawns only a hidden, short-lived helper process tree.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use assistant_platform_api::ErrorCode;

use super::*;
#[cfg(windows)]
use crate::excel_process::{process_identity, process_tree_snapshot};

pub(super) struct NoopWatchdogBackend;

impl ExcelProcessWatchdogBackend for NoopWatchdogBackend {
    fn capture_verified_tree(
        &mut self,
        _identity: &ExcelOwnedProcessIdentity,
        _timeout: Duration,
    ) -> PlatformResult<()> {
        // STUB(TASK-412): fake runner tests never own an OS process.
        Ok(())
    }

    fn wait_for_identity_exit(
        &mut self,
        _identity: &ExcelOwnedProcessIdentity,
        _timeout: Duration,
    ) -> PlatformResult<bool> {
        Ok(true)
    }

    fn terminate_verified_tree(
        &mut self,
        _identity: &ExcelOwnedProcessIdentity,
        _timeout: Duration,
    ) -> PlatformResult<ExcelProcessTerminationReport> {
        Ok(ExcelProcessTerminationReport::new(false, false, 0, true))
    }
}

struct ScriptedBackend {
    state: Arc<Mutex<ScriptedState>>,
}

struct ScriptedState {
    wait_result: bool,
    termination_report: ExcelProcessTerminationReport,
    capture_failures_remaining: usize,
    events: Vec<&'static str>,
}

impl ScriptedBackend {
    fn new(
        wait_result: bool,
        termination_report: ExcelProcessTerminationReport,
    ) -> (Self, Arc<Mutex<ScriptedState>>) {
        let state = Arc::new(Mutex::new(ScriptedState {
            wait_result,
            termination_report,
            capture_failures_remaining: 0,
            events: Vec::new(),
        }));
        (
            Self {
                state: Arc::clone(&state),
            },
            state,
        )
    }
}

impl ExcelProcessWatchdogBackend for ScriptedBackend {
    fn capture_verified_tree(
        &mut self,
        _identity: &ExcelOwnedProcessIdentity,
        _timeout: Duration,
    ) -> PlatformResult<()> {
        let mut state = self.state.lock().expect("scripted state");
        if state.capture_failures_remaining > 0 {
            state.capture_failures_remaining -= 1;
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "injected capture failure",
            ));
        }
        if state.events.last().copied() != Some("capture") {
            state.events.push("capture");
        }
        drop(state);
        Ok(())
    }

    fn wait_for_identity_exit(
        &mut self,
        _identity: &ExcelOwnedProcessIdentity,
        _timeout: Duration,
    ) -> PlatformResult<bool> {
        let mut state = self.state.lock().expect("scripted state");
        state.events.push("wait");
        Ok(state.wait_result)
    }

    fn terminate_verified_tree(
        &mut self,
        _identity: &ExcelOwnedProcessIdentity,
        _timeout: Duration,
    ) -> PlatformResult<ExcelProcessTerminationReport> {
        let mut state = self.state.lock().expect("scripted state");
        state.events.push("terminate");
        Ok(state.termination_report)
    }
}

fn identity(process_id: u32) -> ExcelOwnedProcessIdentity {
    ExcelOwnedProcessIdentity::new(
        process_id,
        u64::from(process_id) * 10,
        r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE".to_owned(),
    )
    .expect("test identity")
}

#[test]
fn test_watchdog_arms_and_disarms_after_graceful_exit() {
    let (backend, state) = ScriptedBackend::new(
        true,
        ExcelProcessTerminationReport::new(false, false, 0, true),
    );
    let (mut watchdog, controller) =
        ExcelProcessWatchdog::start_with_backend(Box::new(backend)).expect("watchdog");
    let owned = identity(41);
    controller.arm(&owned, Duration::from_secs(1)).expect("arm");
    let report = controller
        .converge_and_disarm(
            &owned,
            Duration::from_millis(10),
            Duration::from_millis(10),
            Duration::from_secs(1),
        )
        .expect("graceful convergence");
    assert!(report.converged());
    assert!(!report.termination_attempted());
    watchdog
        .shutdown(Duration::from_secs(1))
        .expect("watchdog shutdown");
    assert_eq!(
        state.lock().expect("scripted state").events,
        ["capture", "wait"]
    );
}

#[test]
fn test_watchdog_rejects_stale_identity_without_termination() {
    let (backend, state) = ScriptedBackend::new(
        false,
        ExcelProcessTerminationReport::new(true, true, 1, true),
    );
    let (mut watchdog, controller) =
        ExcelProcessWatchdog::start_with_backend(Box::new(backend)).expect("watchdog");
    let armed = identity(41);
    controller.arm(&armed, Duration::from_secs(1)).expect("arm");
    let foreign = identity(42);
    let error = controller
        .force_terminate(&foreign, Duration::from_millis(10), Duration::from_secs(1))
        .expect_err("stale identity");
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert_eq!(state.lock().expect("scripted state").events, ["capture"]);
    let active = controller
        .force_terminate(&armed, Duration::from_millis(10), Duration::from_secs(1))
        .expect("armed termination");
    assert!(active.converged());
    watchdog
        .shutdown(Duration::from_secs(1))
        .expect("watchdog shutdown");
}

#[test]
fn test_watchdog_force_terminates_when_graceful_wait_expires() {
    let (backend, state) = ScriptedBackend::new(
        false,
        ExcelProcessTerminationReport::new(true, true, 2, true),
    );
    let (mut watchdog, controller) =
        ExcelProcessWatchdog::start_with_backend(Box::new(backend)).expect("watchdog");
    let owned = identity(51);
    controller.arm(&owned, Duration::from_secs(1)).expect("arm");
    let report = controller
        .converge_and_disarm(
            &owned,
            Duration::from_millis(10),
            Duration::from_millis(10),
            Duration::from_secs(1),
        )
        .expect("forced convergence");
    assert!(report.termination_attempted());
    assert_eq!(report.terminated_process_count(), 2);
    watchdog
        .shutdown(Duration::from_secs(1))
        .expect("watchdog shutdown");
    assert_eq!(
        state.lock().expect("scripted state").events,
        ["capture", "wait", "terminate"]
    );
}

#[test]
fn test_watchdog_retains_armed_identity_when_termination_does_not_converge() {
    let (backend, _state) = ScriptedBackend::new(
        false,
        ExcelProcessTerminationReport::new(true, true, 1, false),
    );
    let (mut watchdog, controller) =
        ExcelProcessWatchdog::start_with_backend(Box::new(backend)).expect("watchdog");
    let owned = identity(61);
    controller.arm(&owned, Duration::from_secs(1)).expect("arm");
    let error = controller
        .force_terminate(&owned, Duration::from_millis(10), Duration::from_secs(1))
        .expect_err("non-converged termination");
    assert_eq!(error.code(), ErrorCode::Fatal);
    let shutdown = watchdog
        .shutdown(Duration::from_secs(1))
        .expect_err("armed watchdog must not shut down silently");
    assert_eq!(shutdown.code(), ErrorCode::Fatal);
}

#[test]
fn test_watchdog_capture_error_remains_sticky_after_disarm() {
    let (backend, state) = ScriptedBackend::new(
        false,
        ExcelProcessTerminationReport::new(true, true, 1, true),
    );
    state
        .lock()
        .expect("scripted state")
        .capture_failures_remaining = 1;
    let (mut watchdog, controller) =
        ExcelProcessWatchdog::start_with_backend(Box::new(backend)).expect("watchdog");
    let owned = identity(71);
    let arm_error = controller
        .arm(&owned, Duration::from_secs(1))
        .expect_err("capture failure must fail arm");
    assert_eq!(arm_error.code(), ErrorCode::Fatal);
    let converge_error = controller
        .converge_and_disarm(
            &owned,
            Duration::from_millis(10),
            Duration::from_millis(10),
            Duration::from_secs(1),
        )
        .expect_err("monitor failure must fail convergence");
    assert_eq!(converge_error.code(), ErrorCode::Fatal);
    let shutdown = watchdog
        .shutdown(Duration::from_secs(1))
        .expect_err("monitor failure must remain visible");
    assert_eq!(shutdown.code(), ErrorCode::Fatal);
}

#[test]
fn test_watchdog_response_timeout_is_explicit_and_bounded() {
    let (sender, receiver) = std::sync::mpsc::sync_channel::<PlatformResult<()>>(1);
    let error = receive_watchdog_response(&receiver, Duration::from_millis(10))
        .expect_err("missing response");
    assert_eq!(error.code(), ErrorCode::TargetUnresponsive);
    drop(sender);
}

#[test]
fn test_watchdog_thread_reap_deadline_is_bounded() {
    let (mut watchdog, controller) = ExcelProcessWatchdog::start_for_tests().expect("watchdog");
    let error = watchdog
        .reap_thread(Duration::from_millis(1))
        .expect_err("idle watchdog must not reap before its thread exits");
    assert_eq!(error.code(), ErrorCode::Fatal);
    drop(controller);
    drop(watchdog);
}

#[cfg(windows)]
const SLEEPER_BINARY_NAME: &str = "assistant-test-sleeper.exe";
#[cfg(windows)]
const SLEEPER_SLEEP_MILLIS: &str = "60000";

#[cfg(windows)]
fn sleeper_binary_path() -> PlatformResult<std::path::PathBuf> {
    if let Some(path) = option_env!("CARGO_BIN_EXE_assistant-test-sleeper") {
        let candidate = std::path::PathBuf::from(path);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    let current = std::env::current_exe()
        .map_err(|error| PlatformError::new(ErrorCode::Fatal, error.to_string()))?;
    find_sleeper_binary_near(&current).ok_or_else(|| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "watchdog test sleeper binary is missing near current test executable: {}",
                current.display()
            ),
        )
    })
}

#[cfg(windows)]
fn find_sleeper_binary_near(current: &std::path::Path) -> Option<std::path::PathBuf> {
    const MAX_SEARCHED_ANCESTORS: usize = 6;
    const MAX_SEARCHED_ARTIFACT_DIRS: usize = 64;

    let mut search_directory = current.parent();
    for _ in 0..MAX_SEARCHED_ANCESTORS {
        let directory = search_directory?;
        for candidate in [
            directory.join(SLEEPER_BINARY_NAME),
            directory.join("deps").join(SLEEPER_BINARY_NAME),
            directory.join("out").join(SLEEPER_BINARY_NAME),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let artifact_root = directory.join("build").join("assistant-platform-windows");
        if let Ok(entries) = std::fs::read_dir(artifact_root) {
            for entry in entries.flatten().take(MAX_SEARCHED_ARTIFACT_DIRS) {
                let artifact_directory = entry.path();
                for candidate in [
                    artifact_directory.join("out").join(SLEEPER_BINARY_NAME),
                    artifact_directory.join(SLEEPER_BINARY_NAME),
                ] {
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
        search_directory = directory.parent();
    }
    None
}

#[cfg(windows)]
#[test]
fn test_watchdog_sleeper_discovery_finds_package_artifact_layout() -> PlatformResult<()> {
    let root = std::env::temp_dir().join(format!(
        "assistant-task462-watchdog-layout-{}",
        std::process::id()
    ));
    let artifact_root = root.join("build").join("assistant-platform-windows");
    let sleeper_out = artifact_root.join("sleeper-hash").join("out");
    let test_out = artifact_root.join("test-hash").join("out");
    let missing_test_out = root
        .join("missing")
        .join("a")
        .join("b")
        .join("c")
        .join("d")
        .join("e");
    std::fs::create_dir_all(&sleeper_out).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("create sleeper discovery fixture failed: {error}"),
        )
    })?;
    std::fs::create_dir_all(&test_out).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("create test discovery fixture failed: {error}"),
        )
    })?;
    std::fs::create_dir_all(&missing_test_out).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("create missing discovery fixture failed: {error}"),
        )
    })?;
    let expected = sleeper_out.join(SLEEPER_BINARY_NAME);
    std::fs::write(&expected, b"fixture").map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("write sleeper discovery fixture failed: {error}"),
        )
    })?;
    let test_executable = test_out.join("assistant_platform_windows-hash.exe");
    let missing_test_executable = missing_test_out.join("assistant_platform_windows-hash.exe");
    let discovered = find_sleeper_binary_near(&test_executable);
    let missing = find_sleeper_binary_near(&missing_test_executable);
    std::fs::remove_dir_all(&root).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("remove sleeper discovery fixture failed: {error}"),
        )
    })?;
    assert_eq!(discovered, Some(expected));
    assert_eq!(missing, None);
    Ok(())
}

#[cfg(windows)]
fn wait_until_process_gone(process_id: u32, deadline: std::time::Instant) -> bool {
    loop {
        if matches!(process_identity(process_id), Ok(None)) {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(windows)]
fn wait_until_processes_gone(process_ids: &[u32], deadline: std::time::Instant) -> bool {
    process_ids
        .iter()
        .all(|process_id| wait_until_process_gone(*process_id, deadline))
}

#[cfg(windows)]
fn wait_for_child_exit(child: &mut std::process::Child, deadline: std::time::Instant) -> bool {
    loop {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(windows)]
fn kill_and_reap_child(child: &mut std::process::Child, deadline: std::time::Instant) -> bool {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return true;
    }
    if child.kill().is_err() {
        // The child may already be exiting; the bounded poll below still reaps it.
    }
    wait_for_child_exit(child, deadline)
}

#[cfg(windows)]
fn wait_for_owned_identity(
    process_id: u32,
    deadline: std::time::Instant,
) -> PlatformResult<ExcelOwnedProcessIdentity> {
    loop {
        if let Some(observed) = process_identity(process_id)? {
            let image_matches = std::path::Path::new(&observed.executable_path)
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(SLEEPER_BINARY_NAME));
            if !image_matches {
                return Err(PlatformError::new(
                    ErrorCode::Fatal,
                    "controlled process image does not match the project sleeper",
                ));
            }
            return ExcelOwnedProcessIdentity::new(
                observed.process_id,
                observed.start_time_100ns,
                observed.executable_path,
            );
        }
        if std::time::Instant::now() >= deadline {
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                format!("controlled sleeper process was not observable: {process_id}"),
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(windows)]
fn terminate_owned_process_tree(
    identity: &ExcelOwnedProcessIdentity,
    deadline: std::time::Instant,
) -> PlatformResult<()> {
    if process_identity(identity.process_id())?.is_none() {
        return Ok(());
    }
    let remaining = deadline.saturating_duration_since(std::time::Instant::now());
    if remaining.is_zero() {
        return Err(PlatformError::new(
            ErrorCode::TargetUnresponsive,
            "controlled process cleanup deadline expired",
        ));
    }
    let mut backend = super::super::process_watchdog_windows::WindowsProcessTreeBackend::new();
    let report = backend.terminate_verified_tree(identity, remaining)?;
    if !report.converged() {
        return Err(PlatformError::new(
            ErrorCode::TargetUnresponsive,
            "controlled process tree did not converge before cleanup deadline",
        ));
    }
    if process_identity(identity.process_id())?.is_some() {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "controlled process identity drifted before cleanup",
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn taskkill_controlled_tree(process_id: u32) -> PlatformResult<()> {
    if process_identity(process_id)?.is_none() {
        return Ok(());
    }
    let status = std::process::Command::new("taskkill.exe")
        .args(["/PID", &process_id.to_string(), "/T", "/F"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|error| PlatformError::new(ErrorCode::Fatal, error.to_string()))?;
    if !status.success() && process_identity(process_id)?.is_some() {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            format!("controlled process tree termination failed for {process_id}: {status}"),
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn record_cleanup_error(first_error: &mut Option<PlatformError>, result: PlatformResult<()>) {
    if let Err(error) = result
        && first_error.is_none()
    {
        *first_error = Some(error);
    }
}

#[cfg(windows)]
fn cleanup_controlled_processes(
    child: &mut Option<std::process::Child>,
    root_identity: Option<&ExcelOwnedProcessIdentity>,
    descendant_identity: Option<&ExcelOwnedProcessIdentity>,
    root_process_id: u32,
    deadline: std::time::Instant,
) -> PlatformResult<()> {
    let mut first_error = None;
    if let Some(identity) = root_identity {
        record_cleanup_error(
            &mut first_error,
            terminate_owned_process_tree(identity, deadline),
        );
    } else {
        record_cleanup_error(&mut first_error, taskkill_controlled_tree(root_process_id));
    }
    if let Some(identity) = descendant_identity {
        record_cleanup_error(
            &mut first_error,
            terminate_owned_process_tree(identity, deadline),
        );
    }
    if let Some(mut handle) = child.take() {
        if !kill_and_reap_child(&mut handle, deadline) {
            record_cleanup_error(
                &mut first_error,
                Err(PlatformError::new(
                    ErrorCode::TargetUnresponsive,
                    "controlled sleeper root was not reaped before cleanup deadline",
                )),
            );
        }
        drop(handle);
    }
    let mut process_ids = vec![root_process_id];
    if let Some(identity) = descendant_identity {
        process_ids.push(identity.process_id());
    }
    if !wait_until_processes_gone(&process_ids, deadline) {
        record_cleanup_error(
            &mut first_error,
            Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                format!("controlled process ids remained live: {process_ids:?}"),
            )),
        );
    }
    first_error.map_or(Ok(()), Err)
}

#[cfg(windows)]
struct ControlledChildTree {
    child: Option<std::process::Child>,
    identity: ExcelOwnedProcessIdentity,
    descendant_identity: Option<ExcelOwnedProcessIdentity>,
}

#[cfg(windows)]
impl ControlledChildTree {
    fn spawn() -> PlatformResult<Self> {
        use std::os::windows::process::CommandExt;
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;

        // The project-owned sleeper remains alive while its direct child runs,
        // preserving real parent/child semantics without any external tool.
        let mut command = std::process::Command::new(sleeper_binary_path()?);
        command.env("ASSISTANT_SLEEP_MS", SLEEPER_SLEEP_MILLIS);
        command.stdin(std::process::Stdio::null());
        command.stdout(std::process::Stdio::null());
        command.stderr(std::process::Stdio::null());
        command.creation_flags(CREATE_NO_WINDOW.0);
        let child = command
            .spawn()
            .map_err(|error| PlatformError::new(ErrorCode::Fatal, error.to_string()))?;
        let process_id = child.id();
        let mut child = Some(child);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let identity = match wait_for_owned_identity(process_id, deadline) {
            Ok(identity) => identity,
            Err(error) => {
                let cleanup =
                    cleanup_controlled_processes(&mut child, None, None, process_id, deadline);
                return Err(match cleanup {
                    Ok(()) => error,
                    Err(cleanup_error) => PlatformError::new(
                        ErrorCode::Fatal,
                        format!("{error}; controlled-process cleanup also failed: {cleanup_error}"),
                    ),
                });
            }
        };
        let Some(child) = child.take() else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "controlled sleeper child handle unexpectedly disappeared",
            ));
        };
        Ok(Self {
            child: Some(child),
            identity,
            descendant_identity: None,
        })
    }

    fn wait_for_descendant(&mut self) -> PlatformResult<()> {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let entries = process_tree_snapshot()?;
            let descendant_process_id = entries.iter().find_map(|entry| {
                (entry.parent_process_id == self.identity.process_id()
                    && entry.process_name.eq_ignore_ascii_case(SLEEPER_BINARY_NAME))
                .then_some(entry.process_id)
            });
            if let Some(descendant_process_id) = descendant_process_id {
                let descendant_identity = wait_for_owned_identity(descendant_process_id, deadline)?;
                self.descendant_identity = Some(descendant_identity);
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                return Err(PlatformError::new(
                    ErrorCode::TargetUnresponsive,
                    "controlled child tree did not produce a descendant",
                ));
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

#[cfg(windows)]
impl Drop for ControlledChildTree {
    fn drop(&mut self) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        if cleanup_controlled_processes(
            &mut self.child,
            Some(&self.identity),
            self.descendant_identity.as_ref(),
            self.identity.process_id(),
            deadline,
        )
        .is_err()
        {
            // Tests also assert the target PIDs disappear.
        }
    }
}

#[cfg(windows)]
#[test]
fn test_windows_watchdog_refuses_stale_root_identity_without_killing() {
    let current_process_id = std::process::id();
    let current = process_identity(current_process_id)
        .expect("capture current process")
        .expect("test process is live");
    let stale = ExcelOwnedProcessIdentity::new(
        current.process_id,
        current.start_time_100ns.saturating_add(1),
        current.executable_path,
    )
    .expect("stale identity");
    let mut backend = super::super::process_watchdog_windows::WindowsProcessTreeBackend::new();
    let report = backend
        .terminate_verified_tree(&stale, Duration::from_millis(10))
        .expect("identity mismatch is convergence, not a kill");
    assert!(!report.root_was_alive());
    assert!(!report.termination_attempted());
    assert_eq!(report.terminated_process_count(), 0);
    assert!(report.converged());
    assert!(
        process_identity(current_process_id)
            .expect("query current process")
            .is_some()
    );
}

#[cfg(windows)]
#[test]
fn test_windows_watchdog_terminates_and_reaps_controlled_process_tree() -> PlatformResult<()> {
    let mut tree = ControlledChildTree::spawn()?;
    tree.wait_for_descendant()?;
    let mut backend = super::super::process_watchdog_windows::WindowsProcessTreeBackend::new();
    let report = backend
        .terminate_verified_tree(&tree.identity, Duration::from_secs(10))
        .expect("verified process-tree termination");
    assert!(report.root_was_alive());
    assert!(report.termination_attempted());
    assert!(report.terminated_process_count() >= 2);
    assert!(report.converged());
    let descendant_process_id = tree
        .descendant_identity
        .as_ref()
        .expect("captured descendant")
        .process_id();
    let mut child = tree.child.take().expect("controlled child");
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    assert!(wait_for_child_exit(&mut child, deadline));
    drop(child);
    assert!(
        wait_until_process_gone(tree.identity.process_id(), deadline),
        "root process remained live"
    );
    assert!(
        wait_until_process_gone(descendant_process_id, deadline),
        "descendant process remained live"
    );
    Ok(())
}

#[cfg(windows)]
#[test]
fn test_windows_watchdog_detects_descendant_after_root_exit() -> PlatformResult<()> {
    let mut tree = ControlledChildTree::spawn()?;
    tree.wait_for_descendant()?;
    let mut backend = super::super::process_watchdog_windows::WindowsProcessTreeBackend::new();
    backend
        .capture_verified_tree(&tree.identity, Duration::from_secs(1))
        .expect("capture controlled tree");

    let mut root = tree.child.take().expect("controlled root");
    root.kill().expect("kill root only");
    assert!(!root.wait().expect("reap root").success());
    drop(root);

    let exited = backend
        .wait_for_identity_exit(&tree.identity, Duration::from_millis(50))
        .expect("wait for tracked tree");
    assert!(
        !exited,
        "a live descendant must prevent graceful convergence"
    );
    let report = backend
        .terminate_verified_tree(&tree.identity, Duration::from_secs(10))
        .expect("terminate tracked descendant");
    assert!(!report.root_was_alive());
    assert!(report.termination_attempted());
    assert!(report.terminated_process_count() >= 1);
    assert!(report.converged());
    let descendant_process_id = tree
        .descendant_identity
        .as_ref()
        .expect("captured descendant")
        .process_id();
    assert!(
        wait_until_process_gone(
            descendant_process_id,
            std::time::Instant::now() + Duration::from_secs(5)
        ),
        "descendant process remained live after root-exit termination"
    );
    Ok(())
}

#[cfg(windows)]
#[test]
fn test_windows_watchdog_drop_reaps_descendant_after_root_exit() -> PlatformResult<()> {
    let mut tree = ControlledChildTree::spawn()?;
    tree.wait_for_descendant()?;
    let root_process_id = tree.identity.process_id();
    let descendant_process_id = tree
        .descendant_identity
        .as_ref()
        .expect("captured descendant")
        .process_id();
    let root = tree.child.as_mut().expect("controlled root");
    root.kill().map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("kill watchdog sleeper root failed: {error}"),
        )
    })?;
    assert!(!root.wait().expect("reap watchdog sleeper root").success());
    if let Some(root) = tree.child.take() {
        drop(root);
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    assert!(wait_until_process_gone(root_process_id, deadline));
    assert!(process_identity(descendant_process_id)?.is_some());

    drop(tree);
    assert!(wait_until_process_gone(
        descendant_process_id,
        std::time::Instant::now() + Duration::from_secs(5)
    ));
    Ok(())
}
