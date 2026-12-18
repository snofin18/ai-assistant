//! Process helpers for the human-present Excel save-helper acceptance harness.
//!
//! Responsibilities:
//! - launch the actual helper executable with the fixed local-control CLI arguments;
//! - capture its complete process identity with a bounded PowerShell probe;
//! - reap the helper process tree on timeout, failure, or Drop;
//! - inspect visible `EXCEL.EXE` processes before and after each round.
//!
//! Boundaries:
//! - test support only; no production API or `ToolBus` registration;
//! - no direct Excel COM, workbook write, save, or rollback implementation;
//! - never kills a process without its captured PID, creation time, and path.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use assistant_ipc::generate_session_id;
use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

const HELPER_BINARY: &str = env!("CARGO_BIN_EXE_assistant-excel-save-helper");
const TOKEN_ENVIRONMENT: &str = "TASK468_SAVE_HELPER_TOKEN";
const HELPER_LAUNCH_TIMEOUT: Duration = Duration::from_secs(30);
const CLEANUP_WAIT_TIMEOUT: Duration = Duration::from_secs(5);
const DROP_EXCEL_CONVERGENCE_TIMEOUT: Duration = Duration::from_secs(5);
const TASKKILL_TIMEOUT: Duration = Duration::from_secs(10);
const TASKLIST_TIMEOUT: Duration = Duration::from_secs(10);
const IDENTITY_PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Complete identity captured for one freshly spawned helper process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessIdentity {
    pub process_id: u32,
    pub start_time_100ns: u64,
    pub executable_path: String,
}

/// Owned helper child whose drop path terminates and reaps the process tree.
pub struct SupervisedHelper {
    child: Option<Child>,
    identity: ProcessIdentity,
}

impl SupervisedHelper {
    pub const fn identity(&self) -> &ProcessIdentity {
        &self.identity
    }

    pub fn wait_for_exit(&mut self, timeout: Duration) -> PlatformResult<ExitStatus> {
        let deadline = Instant::now() + timeout;
        loop {
            let status = match self.child.as_mut() {
                Some(child) => child.try_wait().map_err(|error| {
                    acceptance_error(format!(
                        "poll helper exit {}: {error}",
                        self.identity.process_id
                    ))
                })?,
                None => None,
            };
            if let Some(status) = status {
                self.child.take();
                return Ok(status);
            }
            if Instant::now() >= deadline {
                let process_id = self.identity.process_id;
                if self.child.is_none() {
                    return Err(PlatformError::new(
                        ErrorCode::TargetUnresponsive,
                        "helper child was already missing before its exit deadline",
                    ));
                }
                return match self.terminate_and_reap() {
                    Ok(()) => Err(PlatformError::new(
                        ErrorCode::TargetUnresponsive,
                        format!(
                            "helper process {process_id} did not exit within {}s and was terminated",
                            timeout.as_secs()
                        ),
                    )),
                    Err(cleanup_error) => Err(PlatformError::new(
                        ErrorCode::Fatal,
                        format!(
                            "helper process {process_id} timed out and cleanup failed: {cleanup_error}"
                        ),
                    )),
                };
            }
            thread::sleep(POLL_INTERVAL);
        }
    }

    pub fn terminate_and_reap(&mut self) -> PlatformResult<()> {
        let Some(mut child) = self.child.take() else {
            return Ok(());
        };
        match terminate_process_tree(&mut child, self.identity.process_id) {
            Ok(_) => Ok(()),
            Err(error) => {
                self.child = Some(child);
                Err(error)
            }
        }
    }
}

impl Drop for SupervisedHelper {
    fn drop(&mut self) {
        if let Err(error) = self.terminate_and_reap() {
            eprintln!("TASK-468 helper cleanup failed during Drop: {error}");
        }
        if let Err(error) = wait_for_no_excel_processes(
            DROP_EXCEL_CONVERGENCE_TIMEOUT,
            "during Drop helper cleanup fallback",
        ) {
            eprintln!("TASK-468 Excel convergence failed during Drop: {error}");
        }
    }
}

/// One launched helper with the credentials needed to connect to its pipe.
pub struct LaunchedHelper {
    pub helper: SupervisedHelper,
    token: String,
    pipe_name: String,
}

impl LaunchedHelper {
    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    pub fn token(&self) -> &str {
        &self.token
    }
}

/// Launch the actual helper binary and capture its complete identity before IPC.
pub fn launch_helper(journal_root: &Path, shadow_root: &Path) -> PlatformResult<LaunchedHelper> {
    let host_image = std::env::current_exe().map_err(|error| {
        acceptance_error(format!("current test executable unavailable: {error}"))
    })?;
    let token = generate_session_id()
        .map_err(|error| acceptance_error(format!("generate acceptance token: {error}")))?
        .as_str()
        .to_owned();
    let pipe_name = format!("assistant-task468-{}-{token}", std::process::id());
    let mut command = Command::new(HELPER_BINARY);
    command
        .arg("--pipe")
        .arg(&pipe_name)
        .arg("--token-env")
        .arg(TOKEN_ENVIRONMENT)
        .arg("--host-image")
        .arg(&host_image)
        .arg("--journal-root")
        .arg(journal_root)
        .arg("--shadow-root")
        .arg(shadow_root)
        .arg("--timeout-ms")
        .arg("30000")
        .env(TOKEN_ENVIRONMENT, &token)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|error| acceptance_error(format!("spawn real save helper: {error}")))?;
    let process_id = child.id();
    let identity = match capture_helper_identity(&mut child, process_id, HELPER_LAUNCH_TIMEOUT) {
        Ok(identity) => identity,
        Err(error) => return Err(cleanup_launch_failure(&mut child, process_id, error)),
    };
    Ok(LaunchedHelper {
        helper: SupervisedHelper {
            child: Some(child),
            identity,
        },
        token,
        pipe_name,
    })
}

fn capture_helper_identity(
    child: &mut Child,
    process_id: u32,
    timeout: Duration,
) -> PlatformResult<ProcessIdentity> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|error| acceptance_error(format!("poll helper startup: {error}")))?
        {
            return Err(acceptance_error(format!(
                "helper exited before identity capture: {status}"
            )));
        }
        if let Some(identity) = probe_helper_identity(process_id)? {
            if !same_image_path(&identity.executable_path, HELPER_BINARY) {
                return Err(acceptance_error(format!(
                    "helper executable identity {} does not match {HELPER_BINARY}",
                    identity.executable_path
                )));
            }
            return Ok(identity);
        }
        if Instant::now() >= deadline {
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "helper identity was not observable before its deadline",
            ));
        }
        thread::sleep(POLL_INTERVAL);
    }
}

fn cleanup_launch_failure(
    child: &mut Child,
    process_id: u32,
    error: PlatformError,
) -> PlatformError {
    match terminate_process_tree(child, process_id) {
        Ok(_) => error,
        Err(cleanup_error) => PlatformError::new(
            ErrorCode::Fatal,
            format!("{error}; helper cleanup also failed: {cleanup_error}"),
        ),
    }
}

fn terminate_process_tree(child: &mut Child, process_id: u32) -> PlatformResult<ExitStatus> {
    if let Some(status) = child
        .try_wait()
        .map_err(|error| acceptance_error(format!("poll helper before cleanup: {error}")))?
    {
        return Ok(status);
    }
    let process_id_text = process_id.to_string();
    match run_bounded_command(
        "taskkill.exe",
        &["/PID", process_id_text.as_str(), "/T", "/F"],
        false,
        TASKKILL_TIMEOUT,
        "terminate helper process tree",
    ) {
        Ok(output) if output.status.success() => wait_for_child_exit(child, process_id),
        Ok(output) => terminate_after_taskkill_failure(
            child,
            process_id,
            &format!("taskkill exited with {}", output.status),
        ),
        Err(error) => terminate_after_taskkill_failure(
            child,
            process_id,
            &format!("bounded taskkill failed: {error}"),
        ),
    }
}

fn terminate_after_taskkill_failure(
    child: &mut Child,
    process_id: u32,
    cause: &str,
) -> PlatformResult<ExitStatus> {
    if let Some(status) = child
        .try_wait()
        .map_err(|error| acceptance_error(format!("poll helper after taskkill: {error}")))?
    {
        return Ok(status);
    }
    let kill_result = child.kill();
    let wait_result = wait_for_child_exit(child, process_id);
    match (kill_result, wait_result) {
        (Ok(()), Ok(status)) => Err(acceptance_error(format!(
            "{cause} for helper process {process_id}; fallback child.kill reaped {status}, but tree termination is unverified"
        ))),
        (kill_result, wait_result) => Err(acceptance_error(format!(
            "{cause} for helper process {process_id}; fallback kill={kill_result:?}; fallback wait={wait_result:?}"
        ))),
    }
}

fn wait_for_child_exit(child: &mut Child, process_id: u32) -> PlatformResult<ExitStatus> {
    let deadline = Instant::now() + CLEANUP_WAIT_TIMEOUT;
    loop {
        if let Some(status) = child.try_wait().map_err(|error| {
            acceptance_error(format!("reap helper process {process_id}: {error}"))
        })? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                format!(
                    "helper process {process_id} did not converge within {}s after termination",
                    CLEANUP_WAIT_TIMEOUT.as_secs()
                ),
            ));
        }
        thread::sleep(POLL_INTERVAL);
    }
}

struct CommandOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
}

fn run_bounded_command(
    program: &str,
    args: &[&str],
    capture_stdout: bool,
    timeout: Duration,
    context: &str,
) -> PlatformResult<CommandOutput> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(if capture_stdout {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|error| acceptance_error(format!("spawn {context}: {error}")))?;
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|error| acceptance_error(format!("poll {context}: {error}")))?
        {
            let mut stdout = Vec::new();
            if capture_stdout && let Some(mut stream) = child.stdout.take() {
                stream
                    .read_to_end(&mut stdout)
                    .map_err(|error| acceptance_error(format!("read {context} output: {error}")))?;
            }
            return Ok(CommandOutput { status, stdout });
        }
        if Instant::now() >= deadline {
            let process_id = child.id();
            let cleanup = terminate_command_child(&mut child, process_id);
            return Err(PlatformError::new(
                if cleanup.is_ok() {
                    ErrorCode::TargetUnresponsive
                } else {
                    ErrorCode::Fatal
                },
                format!(
                    "{context} timed out after {}s; cleanup={cleanup:?}",
                    timeout.as_secs()
                ),
            ));
        }
        thread::sleep(POLL_INTERVAL);
    }
}

fn terminate_command_child(child: &mut Child, process_id: u32) -> PlatformResult<ExitStatus> {
    let kill_result = child.kill();
    wait_for_child_exit(child, process_id).map_err(|wait_error| {
        acceptance_error(format!(
            "terminate timed-out command {process_id} failed: kill={kill_result:?}; wait={wait_error}"
        ))
    })
}

fn same_image_path(first: &str, second: &str) -> bool {
    normalize_image_path(first) == normalize_image_path(second)
}

/// Validate one helper-reported Excel executable path.
pub fn validate_excel_executable_path(executable_path: &str) -> PlatformResult<()> {
    let executable = Path::new(executable_path);
    if !executable.is_absolute() {
        return Err(acceptance_error(
            "excel_identity executable_path is not absolute",
        ));
    }
    if !executable
        .file_name()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case("EXCEL.EXE"))
    {
        return Err(acceptance_error(
            "excel_identity executable_path is not EXCEL.EXE",
        ));
    }
    Ok(())
}

fn normalize_image_path(path: &str) -> String {
    path.strip_prefix(r"\\?\")
        .unwrap_or(path)
        .replace('/', "\\")
        .to_ascii_lowercase()
}

fn probe_helper_identity(process_id: u32) -> PlatformResult<Option<ProcessIdentity>> {
    let script = format!(
        "$p = Get-Process -Id {process_id} -ErrorAction Stop; \
         [Console]::WriteLine($p.StartTime.ToFileTimeUtc()); \
         [Console]::WriteLine($p.Path)"
    );
    let output = run_bounded_command(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", &script],
        true,
        IDENTITY_PROBE_TIMEOUT,
        "probe helper identity",
    )?;
    if !output.status.success() {
        return Ok(None);
    }
    parse_helper_identity(process_id, &output.stdout)
}

fn parse_helper_identity(
    process_id: u32,
    stdout: &[u8],
) -> PlatformResult<Option<ProcessIdentity>> {
    let text = String::from_utf8_lossy(stdout);
    let mut lines = text.lines();
    let start_time_100ns = lines
        .next()
        .and_then(|line| line.trim().parse::<u64>().ok())
        .filter(|value| *value != 0)
        .ok_or_else(|| acceptance_error("helper identity probe omitted creation time"))?;
    let executable_path = lines
        .next()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| acceptance_error("helper identity probe omitted executable path"))?
        .to_owned();
    Ok(Some(ProcessIdentity {
        process_id,
        start_time_100ns,
        executable_path,
    }))
}

/// Return all visible `EXCEL.EXE` process ids.
pub fn excel_process_ids() -> PlatformResult<Vec<u32>> {
    let output = run_bounded_command(
        "tasklist.exe",
        &["/FI", "IMAGENAME eq EXCEL.EXE", "/FO", "CSV", "/NH"],
        true,
        TASKLIST_TIMEOUT,
        "inspect EXCEL.EXE processes",
    )?;
    if !output.status.success() {
        return Err(acceptance_error(format!(
            "tasklist exited with status {}",
            output.status
        )));
    }
    let mut process_ids = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let line = line.trim();
        let Some(remainder) = line.strip_prefix("\"EXCEL.EXE\",\"") else {
            continue;
        };
        let Some((process_id_text, _)) = remainder.split_once('"') else {
            return Err(acceptance_error(format!(
                "tasklist returned malformed EXCEL.EXE row: {line}"
            )));
        };
        let process_id = process_id_text.parse::<u32>().map_err(|error| {
            acceptance_error(format!("tasklist returned invalid EXCEL.EXE pid: {error}"))
        })?;
        process_ids.push(process_id);
    }
    Ok(process_ids)
}

/// Fail closed when any Excel process exists.
pub fn ensure_no_excel_processes(context: &str) -> PlatformResult<()> {
    let process_ids = excel_process_ids()?;
    if process_ids.is_empty() {
        return Ok(());
    }
    Err(PlatformError::new(
        ErrorCode::UserInteraction,
        format!("{context}: EXCEL.EXE must be closed before acceptance, found {process_ids:?}"),
    ))
}

/// Wait within a hard deadline for all Excel processes to exit.
pub fn wait_for_no_excel_processes(timeout: Duration, context: &str) -> PlatformResult<()> {
    let deadline = Instant::now() + timeout;
    loop {
        let process_ids = excel_process_ids()?;
        if process_ids.is_empty() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(PlatformError::new(
                ErrorCode::UserInteraction,
                format!("{context}: EXCEL.EXE did not converge, remaining {process_ids:?}"),
            ));
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// Build an explicit fatal acceptance error.
pub fn acceptance_error(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::Fatal, message)
}
