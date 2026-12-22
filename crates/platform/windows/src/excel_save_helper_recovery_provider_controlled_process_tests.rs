//! Controlled real process-tree fixture test for Windows recovery provider.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::*;
use crate::digest::sha256_bytes_fingerprint;

#[test]
fn test_recovery_provider_terminates_real_controlled_process_tree() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut controlled = ControlledProcess::spawn(root.fixture_root())?;
    let excel_identity = controlled.identity.clone();
    let excel_process_id = excel_identity.process_id;
    let child_process_id = controlled.child_identity.process_id;
    let missing_helper = fake_process_identity(999_999);
    let workbook = root.fixture_root().join("controlled-recovery.xlsx");
    let workbook_bytes = b"controlled recovery workbook fixture";
    fs::write(&workbook, workbook_bytes).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("write controlled recovery workbook failed: {error}"),
        )
    })?;
    let workbook_text = workbook.to_string_lossy().into_owned();
    let pre_digest = sha256_bytes_fingerprint(workbook_bytes);
    let mut files = family_files(
        &root.path,
        "controlled",
        RecoveryPhase::Closing,
        &missing_helper,
        &excel_identity,
    );
    set_family_workbook_evidence(&mut files, &workbook_text, &pre_digest, &digest('d'));
    let journal_paths = files
        .iter()
        .map(|file| file.path.clone())
        .collect::<Vec<_>>();
    for file in &files {
        let encoded = encode_recovery_journal_for_tests(&file.journal);
        fs::write(&file.path, encoded.as_bytes()).map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("write recovery journal failed: {error}"),
            )
        })?;
    }
    let request = request(&root.path, RecoveryMode::Startup, 10_000)?;
    let operations = WindowsRecoveryOperations::new(root.shadow_root().to_path_buf());
    let receipt = sweep_with_operations(&request, &operations, unix_time_seconds()?)?;
    assert!(receipt.is_clean());
    assert_eq!(receipt.terminated_process_tree_count(), 1);
    assert!(journal_paths.iter().all(|path| !path.exists()));
    controlled.reap(Duration::from_secs(5))?;
    assert_process_gone(excel_process_id)?;
    assert_process_gone(child_process_id)
}

#[test]
fn test_controlled_process_drop_terminates_descendant_after_root_exit() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut controlled = ControlledProcess::spawn(root.fixture_root())?;
    let root_process_id = controlled.identity.process_id;
    let child_process_id = controlled.child_identity.process_id;
    let root_child = controlled
        .child
        .as_mut()
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "controlled root handle missing"))?;
    root_child.kill().map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("kill controlled sleeper root failed: {error}"),
        )
    })?;
    let status = root_child.wait().map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("reap controlled sleeper root failed: {error}"),
        )
    })?;
    assert!(!status.success());
    if let Some(root_child) = controlled.child.take() {
        drop(root_child);
    }
    assert_process_gone(root_process_id)?;
    assert!(process_identity(child_process_id)?.is_some());

    drop(controlled);
    assert_process_gone(child_process_id)
}

struct ControlledProcess {
    child: Option<Child>,
    identity: ProcessIdentity,
    child_identity: ProcessIdentity,
    child_pid_path: PathBuf,
}

const SLEEPER_BINARY_NAME: &str = "assistant-test-sleeper.exe";
const SLEEPER_SLEEP_MS_ENVIRONMENT: &str = "ASSISTANT_SLEEP_MS";
const SLEEPER_CHILD_PID_FILE_ENVIRONMENT: &str = "ASSISTANT_CONTROLLED_CHILD_PID_FILE";
const SLEEPER_SLEEP_MILLIS: &str = "60000";

fn sleeper_binary_path() -> PlatformResult<PathBuf> {
    if let Some(path) = option_env!("CARGO_BIN_EXE_assistant-test-sleeper") {
        let candidate = PathBuf::from(path);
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
                "controlled-process test sleeper binary is missing near current test executable: {}",
                current.display()
            ),
        )
    })
}

fn find_sleeper_binary_near(current: &Path) -> Option<PathBuf> {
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
        if let Ok(entries) = fs::read_dir(artifact_root) {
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

#[test]
fn test_controlled_process_sleeper_discovery_finds_package_artifact_layout() -> PlatformResult<()> {
    let root = std::env::temp_dir().join(format!(
        "assistant-task462-recovery-layout-{}",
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
    fs::create_dir_all(&sleeper_out).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("create sleeper discovery fixture failed: {error}"),
        )
    })?;
    fs::create_dir_all(&test_out).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("create test discovery fixture failed: {error}"),
        )
    })?;
    fs::create_dir_all(&missing_test_out).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("create missing discovery fixture failed: {error}"),
        )
    })?;
    let expected = sleeper_out.join(SLEEPER_BINARY_NAME);
    fs::write(&expected, b"fixture").map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("write sleeper discovery fixture failed: {error}"),
        )
    })?;
    let test_executable = test_out.join("assistant_platform_windows-hash.exe");
    let missing_test_executable = missing_test_out.join("assistant_platform_windows-hash.exe");
    let discovered = find_sleeper_binary_near(&test_executable);
    let missing = find_sleeper_binary_near(&missing_test_executable);
    fs::remove_dir_all(&root).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("remove sleeper discovery fixture failed: {error}"),
        )
    })?;
    assert_eq!(discovered, Some(expected));
    assert_eq!(missing, None);
    Ok(())
}

fn controlled_process_command(pid_path: &Path) -> PlatformResult<Command> {
    use std::os::windows::process::CommandExt;

    let mut command = Command::new(sleeper_binary_path()?);
    command
        .env(SLEEPER_SLEEP_MS_ENVIRONMENT, SLEEPER_SLEEP_MILLIS)
        .env(SLEEPER_CHILD_PID_FILE_ENVIRONMENT, pid_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
    Ok(command)
}

fn full_process_identity(process_id: u32) -> PlatformResult<Option<ProcessIdentity>> {
    Ok(
        process_identity(process_id)?.map(|identity| ProcessIdentity {
            process_id: identity.process_id,
            start_time_100ns: identity.start_time_100ns,
            executable_path: identity.executable_path,
        }),
    )
}

fn wait_for_process_identity(
    process_id: u32,
    deadline: Instant,
) -> PlatformResult<ProcessIdentity> {
    loop {
        if let Some(identity) = full_process_identity(process_id)? {
            return Ok(identity);
        }
        if Instant::now() >= deadline {
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                format!("controlled process identity was not observable: {process_id}"),
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

impl ControlledProcess {
    fn spawn(fixture_root: &Path) -> PlatformResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let child_pid_path = fixture_root.join(format!("controlled-child-{sequence}.pid"));
        let child = controlled_process_command(&child_pid_path)?
            .spawn()
            .map_err(|error| {
                PlatformError::new(
                    ErrorCode::Fatal,
                    format!("spawn controlled process tree failed: {error}"),
                )
            })?;
        let process_id = child.id();
        let mut child_slot = Some(child);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut known_child_identity = None;
        let setup = (|| -> PlatformResult<(ProcessIdentity, ProcessIdentity)> {
            let identity = wait_for_process_identity(process_id, deadline)?;
            let child_process_id = read_child_process_id(&child_pid_path, deadline)?;
            if child_process_id == process_id {
                return Err(PlatformError::new(
                    ErrorCode::Fatal,
                    "controlled child pid equals its parent pid",
                ));
            }
            let child_identity = wait_for_process_identity(child_process_id, deadline)?;
            known_child_identity = Some(child_identity.clone());
            Ok((identity, child_identity))
        })();
        match setup {
            Ok((identity, child_identity)) => {
                let Some(child) = child_slot.take() else {
                    return Err(PlatformError::new(
                        ErrorCode::Fatal,
                        "controlled process child handle unexpectedly disappeared",
                    ));
                };
                Ok(Self {
                    child: Some(child),
                    identity,
                    child_identity,
                    child_pid_path,
                })
            }
            Err(error) => {
                let cleanup_deadline = Instant::now() + Duration::from_secs(5);
                let root_cleanup = child_slot.as_mut().map_or(Ok(()), |child| {
                    terminate_controlled_tree(child, process_id, cleanup_deadline)
                });
                let descendant_cleanup = known_child_identity.as_ref().map_or(Ok(()), |identity| {
                    terminate_identity_if_present(identity, cleanup_deadline)
                });
                let cleanup = match (root_cleanup, descendant_cleanup) {
                    (Ok(()), Ok(())) => Ok(()),
                    (root_result, descendant_result) => Err(PlatformError::new(
                        ErrorCode::Fatal,
                        format!(
                            "controlled-process cleanup failed: root={root_result:?}, descendant={descendant_result:?}"
                        ),
                    )),
                };
                Err(match cleanup {
                    Ok(()) => error,
                    Err(cleanup_error) => PlatformError::new(
                        ErrorCode::Fatal,
                        format!("{error}; controlled-process cleanup also failed: {cleanup_error}"),
                    ),
                })
            }
        }
    }

    fn reap(&mut self, timeout: Duration) -> PlatformResult<()> {
        let deadline = Instant::now() + timeout;
        if let Some(child) = self.child.as_mut() {
            let mut reaped = false;
            while Instant::now() < deadline {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    reaped = true;
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
            if !reaped {
                return Err(PlatformError::new(
                    ErrorCode::TargetUnresponsive,
                    "controlled process was not reaped",
                ));
            }
        }
        if let Some(child) = self.child.take() {
            drop(child);
        }
        wait_until_processes_gone(
            &[self.identity.process_id, self.child_identity.process_id],
            deadline,
        )
    }
}

impl Drop for ControlledProcess {
    fn drop(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        if terminate_identity_if_present(&self.identity, deadline).is_err() {
            // Tests also assert both PIDs disappear.
        }
        if terminate_identity_if_present(&self.child_identity, deadline).is_err() {
            // Tests also assert both PIDs disappear.
        }
        if let Some(mut child) = self.child.take() {
            if !kill_and_reap_child(&mut child, deadline) {
                // The bounded PID wait below remains best effort for a stuck OS handle.
            }
            drop(child);
        }
        if wait_until_processes_gone(
            &[self.identity.process_id, self.child_identity.process_id],
            deadline,
        )
        .is_err()
        {
            // Drop cannot return an error; tests also assert both PIDs disappear.
        }
        if fs::remove_file(&self.child_pid_path).is_err() {
            // The test root cleanup removes the remaining fixture.
        }
    }
}

fn terminate_identity_if_present(
    identity: &ProcessIdentity,
    deadline: Instant,
) -> PlatformResult<()> {
    if process_identity(identity.process_id)?.is_none() {
        return Ok(());
    }
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(PlatformError::new(
            ErrorCode::TargetUnresponsive,
            "controlled process cleanup deadline expired",
        ));
    }
    let termination = crate::excel_com_runner::terminate_verified_process_tree(identity, remaining);
    if process_identity(identity.process_id)?.is_none() {
        return Ok(());
    }
    termination?;
    Err(PlatformError::new(
        ErrorCode::Fatal,
        "controlled process identity drifted or remained live after termination",
    ))
}

fn wait_for_child_exit(child: &mut Child, deadline: Instant) -> bool {
    loop {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn kill_and_reap_child(child: &mut Child, deadline: Instant) -> bool {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return true;
    }
    if child.kill().is_err() {
        // The child may already be exiting; the bounded poll below still reaps it.
    }
    wait_for_child_exit(child, deadline)
}

fn wait_until_processes_gone(process_ids: &[u32], deadline: Instant) -> PlatformResult<()> {
    loop {
        let mut all_gone = true;
        for process_id in process_ids {
            if process_identity(*process_id)?.is_some() {
                all_gone = false;
                break;
            }
        }
        if all_gone {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                format!("controlled processes remained live: {process_ids:?}"),
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn terminate_controlled_tree(
    child: &mut Child,
    process_id: u32,
    deadline: Instant,
) -> PlatformResult<()> {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return Ok(());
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
        if let Ok(Some(_)) = child.try_wait() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(match taskkill_result {
                Ok(status) => PlatformError::new(
                    ErrorCode::TargetUnresponsive,
                    format!("controlled process-tree cleanup did not reap root: taskkill={status}"),
                ),
                Err(error) => PlatformError::new(
                    ErrorCode::Fatal,
                    format!("start controlled process-tree cleanup failed: {error}"),
                ),
            });
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn read_child_process_id(path: &Path, deadline: Instant) -> PlatformResult<u32> {
    loop {
        if let Ok(text) = fs::read_to_string(path)
            && let Ok(process_id) = text.trim().parse::<u32>()
        {
            return Ok(process_id);
        }
        if Instant::now() >= deadline {
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "controlled child pid was not observable",
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn assert_process_gone(process_id: u32) -> PlatformResult<()> {
    wait_until_processes_gone(&[process_id], Instant::now() + Duration::from_secs(5))
}
