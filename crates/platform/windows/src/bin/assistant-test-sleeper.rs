//! Test-only sleeper process for Windows process-tree fixtures.
//!
//! Responsibilities:
//! - act as a root process that spawns one direct child copy of itself;
//! - publish the child PID when the calling fixture requests it;
//! - keep the root alive while the child sleeps, then reap the child.
//! - provide a bounded process-identity probe/verified terminate mode for real-process
//!   acceptance harnesses that must not depend on PowerShell.
//!
//! Boundaries:
//! - test fixture only; no product API, GUI window, network, shell, COM, or Excel;
//! - no external system process is invoked to provide a sleep or child process.

#![allow(unsafe_code)]

use std::env;
use std::ffi::OsString;
#[cfg(windows)]
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
#[cfg(windows)]
use std::str::FromStr;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use windows::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_PARAMETER, FILETIME, HANDLE, STILL_ACTIVE, WAIT_OBJECT_0,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
#[cfg(windows)]
use windows::core::PWSTR;

const CHILD_MARKER_ENVIRONMENT: &str = "ASSISTANT_SLEEPER_CHILD";
const SLEEP_MILLIS_ENVIRONMENT: &str = "ASSISTANT_SLEEP_MS";
const CHILD_PID_FILE_ENVIRONMENT: &str = "ASSISTANT_CONTROLLED_CHILD_PID_FILE";
const DEFAULT_SLEEP_MILLIS: u64 = 60_000;
const MAX_SLEEP_MILLIS: u64 = 300_000;
const FAILURE_EXIT_CODE: u8 = 2;
#[cfg(windows)]
const PROCESS_NOT_FOUND_EXIT_CODE: u8 = 3;
const CHILD_CLEANUP_TIMEOUT: Duration = Duration::from_secs(5);
const CHILD_CLEANUP_POLL: Duration = Duration::from_millis(20);
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const MAX_PROCESS_PATH_UNITS: usize = 32_768;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SleeperError {
    InvalidArguments,
    InvalidSleepDuration,
    CurrentExecutableUnavailable,
    ChildSpawnFailed,
    ChildPidWriteFailed,
    ChildWaitFailed,
    ChildTerminationFailed,
    ChildExitedWithFailure,
    #[cfg(windows)]
    ProcessNotFound,
    #[cfg(windows)]
    ProcessOpenFailed,
    #[cfg(windows)]
    ProcessIdentityFailed,
    #[cfg(windows)]
    ProcessIdentityMismatch,
    #[cfg(windows)]
    ProcessTerminationFailed,
    #[cfg(windows)]
    ProcessTerminationTimeout,
}

fn run() -> Result<(), SleeperError> {
    let mut arguments = env::args_os();
    let _program = arguments.next();
    if let Some(mode) = arguments.next() {
        return if mode == "--terminate" {
            run_terminate_mode(arguments)
        } else if mode == "--probe" {
            run_probe_mode(arguments)
        } else {
            Err(SleeperError::InvalidArguments)
        };
    }
    run_sleeper()
}

#[cfg(windows)]
fn run_probe_mode(arguments: impl Iterator<Item = OsString>) -> Result<(), SleeperError> {
    let mut arguments = arguments;
    let process_id = parse_argument::<u32>(arguments.next())?;
    if arguments.next().is_some() {
        return Err(SleeperError::InvalidArguments);
    }
    validate_probe_process_id(process_id)?;
    // SAFETY: access is a closed rights mask and the returned handle is owned by
    // OwnedProcessHandle for exactly one CloseHandle call.
    let process = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }
    {
        Ok(handle) => OwnedProcessHandle(handle),
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => {
            return Err(SleeperError::ProcessNotFound);
        }
        Err(_) => return Err(SleeperError::ProcessOpenFailed),
    };
    let Some((start_time_100ns, executable_path)) = read_active_identity(&process)? else {
        return Err(SleeperError::ProcessNotFound);
    };
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{start_time_100ns}")
        .and_then(|()| writeln!(stdout, "{executable_path}"))
        .map_err(|_| SleeperError::ProcessIdentityFailed)
}

#[cfg(not(windows))]
fn run_probe_mode(_arguments: impl Iterator<Item = OsString>) -> Result<(), SleeperError> {
    Err(SleeperError::InvalidArguments)
}

#[cfg(windows)]
const fn validate_probe_process_id(process_id: u32) -> Result<(), SleeperError> {
    if process_id == 0 {
        Err(SleeperError::InvalidArguments)
    } else {
        Ok(())
    }
}

fn run_sleeper() -> Result<(), SleeperError> {
    let duration = sleep_duration_from_environment()?;
    if env::var_os(CHILD_MARKER_ENVIRONMENT).is_some() {
        thread::sleep(duration);
        return Ok(());
    }
    run_root(duration)
}

#[cfg(windows)]
fn run_terminate_mode(arguments: impl Iterator<Item = OsString>) -> Result<(), SleeperError> {
    let mut arguments = arguments;
    let process_id = parse_argument::<u32>(arguments.next())?;
    let start_time_100ns = parse_argument::<u64>(arguments.next())?;
    let timeout_millis = parse_argument::<u64>(arguments.next())?;
    let executable_path = arguments
        .next()
        .and_then(|value| value.into_string().ok())
        .ok_or(SleeperError::InvalidArguments)?;
    if arguments.next().is_some() || timeout_millis == 0 || timeout_millis > 5_000 {
        return Err(SleeperError::InvalidArguments);
    }
    validate_terminate_identity(process_id, start_time_100ns, &executable_path)?;
    terminate_matching_process(
        process_id,
        start_time_100ns,
        &executable_path,
        timeout_millis,
    )
}

#[cfg(not(windows))]
fn run_terminate_mode(_arguments: impl Iterator<Item = OsString>) -> Result<(), SleeperError> {
    Err(SleeperError::InvalidArguments)
}

#[cfg(windows)]
fn parse_argument<T: FromStr>(argument: Option<OsString>) -> Result<T, SleeperError> {
    argument
        .and_then(|value| value.into_string().ok())
        .and_then(|value| value.parse().ok())
        .ok_or(SleeperError::InvalidArguments)
}

#[cfg(windows)]
fn validate_terminate_identity(
    process_id: u32,
    start_time_100ns: u64,
    executable_path: &str,
) -> Result<(), SleeperError> {
    if process_id == 0
        || start_time_100ns == 0
        || executable_path.is_empty()
        || executable_path.contains('\0')
        || !Path::new(executable_path).is_absolute()
    {
        return Err(SleeperError::InvalidArguments);
    }
    Ok(())
}

#[cfg(windows)]
struct OwnedProcessHandle(HANDLE);

#[cfg(windows)]
impl Drop for OwnedProcessHandle {
    fn drop(&mut self) {
        // SAFETY: this guard uniquely owns the process handle returned by OpenProcess.
        if unsafe { CloseHandle(self.0) }.is_err() {
            // Process teardown still closes the kernel handle if explicit cleanup fails.
        }
    }
}

#[cfg(windows)]
fn terminate_matching_process(
    process_id: u32,
    expected_start_time_100ns: u64,
    expected_executable_path: &str,
    timeout_millis: u64,
) -> Result<(), SleeperError> {
    // SAFETY: access is a closed rights mask and the returned handle is owned by
    // OwnedProcessHandle for exactly one CloseHandle call.
    let process = match unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
            false,
            process_id,
        )
    } {
        Ok(handle) => OwnedProcessHandle(handle),
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
        Err(_) => return Err(SleeperError::ProcessOpenFailed),
    };
    let Some((start_time_100ns, executable_path)) = read_active_identity(&process)? else {
        return Ok(());
    };
    if start_time_100ns != expected_start_time_100ns {
        return Err(SleeperError::ProcessIdentityMismatch);
    }
    if !executable_path.eq_ignore_ascii_case(expected_executable_path) {
        return Err(SleeperError::ProcessIdentityMismatch);
    }
    // SAFETY: the handle was identity-verified from the same live object and
    // was opened with PROCESS_TERMINATE.
    if unsafe { TerminateProcess(process.0, 1) }.is_err() {
        return Err(SleeperError::ProcessTerminationFailed);
    }
    let timeout_millis =
        u32::try_from(timeout_millis).map_err(|_| SleeperError::InvalidArguments)?;
    // SAFETY: the handle remains live and was opened with PROCESS_SYNCHRONIZE.
    if unsafe { WaitForSingleObject(process.0, timeout_millis) } != WAIT_OBJECT_0 {
        return Err(SleeperError::ProcessTerminationTimeout);
    }
    Ok(())
}

#[cfg(windows)]
fn read_active_identity(
    process: &OwnedProcessHandle,
) -> Result<Option<(u64, String)>, SleeperError> {
    let mut exit_code = 0_u32;
    // SAFETY: the process handle is live and exit_code points to live writable storage.
    if unsafe { GetExitCodeProcess(process.0, &raw mut exit_code) }.is_err() {
        return Err(SleeperError::ProcessIdentityFailed);
    }
    if exit_code != u32::try_from(STILL_ACTIVE.0).unwrap_or(u32::MAX) {
        return Ok(None);
    }
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: all FILETIME outputs point to distinct live stack values and the
    // process handle grants query access.
    if unsafe {
        GetProcessTimes(
            process.0,
            &raw mut creation,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
    }
    .is_err()
    {
        return Err(SleeperError::ProcessIdentityFailed);
    }
    let start_time_100ns =
        (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
    let mut path_buffer = vec![0_u16; MAX_PROCESS_PATH_UNITS];
    let mut path_length =
        u32::try_from(path_buffer.len()).map_err(|_| SleeperError::ProcessIdentityFailed)?;
    // SAFETY: the process handle is live, path_buffer is writable, and its
    // capacity is passed through a live u32 out-parameter.
    if unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_FORMAT(0),
            PWSTR(path_buffer.as_mut_ptr()),
            &raw mut path_length,
        )
    }
    .is_err()
    {
        return Err(SleeperError::ProcessIdentityFailed);
    }
    let path_length =
        usize::try_from(path_length).map_err(|_| SleeperError::ProcessIdentityFailed)?;
    let executable_path = String::from_utf16_lossy(
        path_buffer
            .get(..path_length)
            .ok_or(SleeperError::ProcessIdentityFailed)?,
    );
    Ok(Some((start_time_100ns, executable_path)))
}

fn sleep_duration_from_environment() -> Result<Duration, SleeperError> {
    let sleep_millis = match env::var(SLEEP_MILLIS_ENVIRONMENT) {
        Ok(raw) => raw
            .parse::<u64>()
            .map_err(|_| SleeperError::InvalidSleepDuration)?,
        Err(env::VarError::NotPresent) => DEFAULT_SLEEP_MILLIS,
        Err(env::VarError::NotUnicode(_)) => return Err(SleeperError::InvalidSleepDuration),
    };
    if sleep_millis == 0 || sleep_millis > MAX_SLEEP_MILLIS {
        return Err(SleeperError::InvalidSleepDuration);
    }
    Ok(Duration::from_millis(sleep_millis))
}

fn run_root(duration: Duration) -> Result<(), SleeperError> {
    let executable = env::current_exe().map_err(|_| SleeperError::CurrentExecutableUnavailable)?;
    let mut command = hidden_command(&executable);
    command
        .env(CHILD_MARKER_ENVIRONMENT, "1")
        .env(SLEEP_MILLIS_ENVIRONMENT, duration.as_millis().to_string());
    let mut child = command
        .spawn()
        .map_err(|_| SleeperError::ChildSpawnFailed)?;

    if let Some(pid_path) = child_pid_file_path()
        && write_child_pid(&pid_path, child.id()).is_err()
    {
        return Err(match terminate_and_reap(&mut child) {
            Ok(()) => SleeperError::ChildPidWriteFailed,
            Err(error) => error,
        });
    }

    thread::sleep(duration);
    let Ok(status) = child.wait() else {
        return Err(match terminate_and_reap(&mut child) {
            Ok(()) => SleeperError::ChildWaitFailed,
            Err(error) => error,
        });
    };
    if status.success() {
        Ok(())
    } else {
        Err(SleeperError::ChildExitedWithFailure)
    }
}

fn hidden_command(executable: &Path) -> Command {
    let mut command = Command::new(executable);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    hide_console(&mut command);
    command
}

#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    command.creation_flags(CREATE_NO_WINDOW);
}

fn child_pid_file_path() -> Option<PathBuf> {
    env::var_os(CHILD_PID_FILE_ENVIRONMENT).map(PathBuf::from)
}

fn write_child_pid(path: &Path, process_id: u32) -> Result<(), SleeperError> {
    let mut temporary_name = path.as_os_str().to_os_string();
    temporary_name.push(format!(".{}.tmp", std::process::id()));
    let temporary_path = PathBuf::from(temporary_name);
    if std::fs::write(&temporary_path, format!("{process_id}\n")).is_err() {
        if std::fs::remove_file(&temporary_path).is_err() {
            // The temporary file is already absent or the caller sees the primary failure.
        }
        return Err(SleeperError::ChildPidWriteFailed);
    }
    if std::fs::rename(&temporary_path, path).is_err() {
        if std::fs::remove_file(&temporary_path).is_err() {
            // Preserve the publication failure; test cleanup removes the fixture root.
        }
        return Err(SleeperError::ChildPidWriteFailed);
    }
    Ok(())
}

fn terminate_and_reap(child: &mut Child) -> Result<(), SleeperError> {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return Ok(());
    }
    if child.kill().is_err() {
        // The child may already have exited; bounded polling below still reaps it.
    }
    let deadline = Instant::now() + CHILD_CLEANUP_TIMEOUT;
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(SleeperError::ChildTerminationFailed);
        }
        thread::sleep(CHILD_CLEANUP_POLL);
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        #[cfg(windows)]
        Err(SleeperError::ProcessNotFound) => ExitCode::from(PROCESS_NOT_FOUND_EXIT_CODE),
        Err(_) => ExitCode::from(FAILURE_EXIT_CODE),
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn test_terminate_validation_rejects_invalid_identity_inputs() {
        assert_eq!(
            validate_terminate_identity(0, 1, r"C:\test\assistant-test-sleeper.exe"),
            Err(SleeperError::InvalidArguments)
        );
        assert_eq!(
            validate_terminate_identity(1, 0, r"C:\test\assistant-test-sleeper.exe"),
            Err(SleeperError::InvalidArguments)
        );
        assert_eq!(
            validate_terminate_identity(1, 1, ""),
            Err(SleeperError::InvalidArguments)
        );
        assert_eq!(
            validate_terminate_identity(1, 1, "assistant-test-sleeper.exe"),
            Err(SleeperError::InvalidArguments)
        );
    }

    #[test]
    fn test_terminate_validation_accepts_complete_identity() {
        assert_eq!(
            validate_terminate_identity(1, 1, r"C:\test\assistant-test-sleeper.exe"),
            Ok(())
        );
    }

    #[test]
    fn test_probe_validation_rejects_zero_and_accepts_positive_pid() {
        assert_eq!(
            validate_probe_process_id(0),
            Err(SleeperError::InvalidArguments)
        );
        assert_eq!(validate_probe_process_id(1), Ok(()));
    }
}
