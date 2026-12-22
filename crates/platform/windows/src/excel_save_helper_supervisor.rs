//! Production-private Host launch supervisor for the Excel save helper.
//!
//! Responsibilities:
//! - validate the fixed helper launch request and pass the token only by environment;
//! - capture the helper PID, creation FILETIME, and executable path after spawn;
//! - terminate and reap a child when identity capture or explicit waiting fails;
//! - keep legacy recovery journal/debug helpers test-only.
//!
//! Boundaries:
//! - no Excel, COM, workbook, save, rollback, `ToolBus`, or production registration;
//! - no generic command execution and no reuse of a PID without its complete identity;
//! - no public API or protocol-schema change.
//!
//! Invariants:
//! 1. every spawned helper is either observed with complete identity or reaped;
//! 2. recovery never terminates Excel while the helper remains live;
//! 3. identity mismatch, access failure, expired deadline, or malformed journal is incident-only.

use std::ffi::OsString;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf, Prefix};
#[cfg(test)]
use std::process::Output;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(test)]
use crate::excel_save_helper_recovery_runtime::{
    RecoveryAction, RecoveryProcessState, decide_recovery_action,
};
use assistant_ipc::validate_authentication_token;
use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
#[cfg(windows)]
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
#[cfg(windows)]
use windows::core::PCWSTR;

const MIN_HELPER_TIMEOUT_MS: u64 = 100;
const MAX_HELPER_TIMEOUT_MS: u64 = 30_000;
const MAX_PIPE_NAME_BYTES: usize = 200;
const MAX_TOKEN_ENVIRONMENT_BYTES: usize = 128;
const MAX_EXECUTABLE_PATH_BYTES: usize = 32_768;
const MAX_SHADOW_ROOT_BYTES: usize = 1_024;
const DRIVE_REMOTE: u32 = 4;
const IDENTITY_POLL_INTERVAL: Duration = Duration::from_millis(20);
#[cfg(all(test, windows))]
const RECOVERY_TERMINATION_PID_ENVIRONMENT: &str = "ASSISTANT_RECOVERY_EXCEL_PID";
#[cfg(all(test, windows))]
const RECOVERY_TERMINATION_START_ENVIRONMENT: &str = "ASSISTANT_RECOVERY_EXCEL_START";
#[cfg(all(test, windows))]
const RECOVERY_TERMINATION_PATH_ENVIRONMENT: &str = "ASSISTANT_RECOVERY_EXCEL_PATH";
#[cfg(all(test, windows))]
const RECOVERY_TERMINATION_MAX_DIAGNOSTIC_BYTES: usize = 8_192;
#[cfg(all(test, windows))]
const RECOVERY_TERMINATION_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
try {
    $pidValue = [uint32]$env:ASSISTANT_RECOVERY_EXCEL_PID
    $expectedStart = [uint64]$env:ASSISTANT_RECOVERY_EXCEL_START
    $expectedPath = $env:ASSISTANT_RECOVERY_EXCEL_PATH
    $process = [System.Diagnostics.Process]::GetProcessById([int]$pidValue)
    $actualStart = [uint64]$process.StartTime.ToFileTimeUtc()
    $actualPath = $process.MainModule.FileName
    if ($actualStart -ne $expectedStart) {
        [Console]::Error.WriteLine('recovery process creation time changed')
        exit 21
    }
    if (-not [string]::Equals($actualPath, $expectedPath, [System.StringComparison]::OrdinalIgnoreCase)) {
        [Console]::Error.WriteLine('recovery process executable path changed')
        exit 22
    }
    $taskkill = Start-Process -FilePath taskkill.exe `
        -ArgumentList @('/PID', [string]$pidValue, '/T', '/F') `
        -Wait -PassThru -WindowStyle Hidden
    if (-not $process.WaitForExit(5000)) {
        [Console]::Error.WriteLine('recovery process did not exit within 5000 ms')
        exit 23
    }
    if ($taskkill.ExitCode -ne 0) {
        [Console]::Error.WriteLine("taskkill failed with exit code $($taskkill.ExitCode)")
        exit 24
    }
    exit 0
}
catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 20
}
"#;

/// Complete process identity captured for helper or Excel ownership checks.
///
/// A single PID is never sufficient: recovery also requires the creation
/// FILETIME and executable path to match. Constructing this value has no side
/// effects and the value is immutable in normal use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessIdentity {
    /// Non-zero operating-system process identifier.
    pub process_id: u32,
    /// Process creation FILETIME in 100 ns units.
    pub start_time_100ns: u64,
    /// Absolute executable image path captured from the live process handle.
    pub executable_path: String,
}

impl ProcessIdentity {
    pub(crate) fn validate(&self, context: &str) -> PlatformResult<()> {
        if self.process_id == 0
            || self.start_time_100ns == 0
            || !is_valid_absolute_path(&self.executable_path, MAX_EXECUTABLE_PATH_BYTES)
        {
            return Err(supervisor_invalid(format!(
                "{context} process identity is incomplete or exceeds its bound"
            )));
        }
        Ok(())
    }
}

/// Bound helper journal and shadow roots for one fixed launch request.
#[derive(Debug, Clone)]
pub struct HelperLaunchRoots {
    pub journal_root: PathBuf,
    pub shadow_root: PathBuf,
}

impl HelperLaunchRoots {
    /// Construct the paired roots for one helper launch.
    #[must_use]
    pub const fn new(journal_root: PathBuf, shadow_root: PathBuf) -> Self {
        Self {
            journal_root,
            shadow_root,
        }
    }
}

/// Validated fixed launch request for one Excel save-helper process.
///
/// The request contains no token; the caller supplies it only through the
/// configured child-process environment. Validation has no side effects and is
/// idempotent.
#[derive(Debug, Clone)]
pub struct HelperLaunchRequest {
    pub helper_executable: PathBuf,
    pub pipe_name: String,
    pub token_environment_variable: String,
    pub host_image: PathBuf,
    pub roots: HelperLaunchRoots,
    pub timeout: Duration,
}

impl HelperLaunchRequest {
    /// Validate and construct one fixed helper launch request.
    ///
    /// # Errors
    /// Returns `ToolInvalidArgs` when a path, pipe name, environment name, or
    /// timeout is outside ADR-0113 bounds.
    pub fn new(
        helper_executable: PathBuf,
        pipe_name: String,
        token_environment_variable: String,
        host_image: PathBuf,
        roots: HelperLaunchRoots,
        timeout: Duration,
    ) -> PlatformResult<Self> {
        let request = Self {
            helper_executable,
            pipe_name,
            token_environment_variable,
            host_image,
            roots,
            timeout,
        };
        request.validate()?;
        Ok(request)
    }

    fn validate(&self) -> PlatformResult<()> {
        validate_executable_path(&self.helper_executable, "helper executable")?;
        validate_executable_path(&self.host_image, "Host image")?;
        validate_executable_path(&self.roots.journal_root, "journal root")?;
        validate_shadow_root(&self.roots.shadow_root)?;
        if roots_overlap(&self.roots.journal_root, &self.roots.shadow_root)? {
            return Err(supervisor_invalid(
                "helper launch journal and shadow roots must not overlap",
            ));
        }
        validate_pipe_name(&self.pipe_name)?;
        validate_token_environment_variable(&self.token_environment_variable)?;
        let timeout_ms = u64::try_from(self.timeout.as_millis()).unwrap_or(u64::MAX);
        if !(MIN_HELPER_TIMEOUT_MS..=MAX_HELPER_TIMEOUT_MS).contains(&timeout_ms) {
            return Err(supervisor_invalid(
                "helper launch timeout is outside its fixed bound",
            ));
        }
        Ok(())
    }

    fn arguments(&self) -> Vec<OsString> {
        vec![
            OsString::from("--pipe"),
            OsString::from(&self.pipe_name),
            OsString::from("--token-env"),
            OsString::from(&self.token_environment_variable),
            OsString::from("--host-image"),
            self.host_image.as_os_str().to_owned(),
            OsString::from("--journal-root"),
            self.roots.journal_root.as_os_str().to_owned(),
            OsString::from("--shadow-root"),
            self.roots.shadow_root.as_os_str().to_owned(),
            OsString::from("--timeout-ms"),
            OsString::from(self.timeout.as_millis().to_string()),
        ]
    }

    fn command(&self, token: &str) -> PlatformResult<Command> {
        validate_authentication_token(token)
            .map_err(|error| supervisor_invalid(format!("helper token is invalid: {error}")))?;
        self.validate()?;
        let mut command = Command::new(&self.helper_executable);
        command
            .args(self.arguments())
            .env(&self.token_environment_variable, token)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW.0);
        Ok(command)
    }
}

/// Live helper child bound to its complete captured process identity.
///
/// Dropping a still-live value attempts full process-tree termination and
/// aborts the test process if cleanup cannot be reaped. Explicit termination
/// APIs should be preferred when an error can be reported.
#[derive(Debug)]
pub struct SupervisedHelper {
    child: Option<Child>,
    identity: ProcessIdentity,
}

impl SupervisedHelper {
    /// Return the immutable identity captured immediately after spawn.
    ///
    /// This accessor has no side effects and is idempotent.
    pub const fn identity(&self) -> &ProcessIdentity {
        &self.identity
    }

    /// Wait for helper exit within a hard deadline.
    ///
    /// If the deadline expires, the helper process tree is terminated and
    /// reaped. Repeating the call after a successful reap returns
    /// `ToolInvalidArgs` because the child has already been consumed.
    ///
    /// # Errors
    /// Returns `TargetUnresponsive` when termination does not converge and
    /// `Fatal` for polling, taskkill, or reap failures.
    pub fn wait_for_exit(&mut self, timeout: Duration) -> PlatformResult<ExitStatus> {
        let child = self
            .child
            .as_mut()
            .ok_or_else(|| supervisor_invalid("helper child was already reaped"))?;
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = child.try_wait().map_err(|error| {
                supervisor_io_error("poll helper process exit", self.identity.process_id, &error)
            })? {
                self.child.take();
                return Ok(status);
            }
            if Instant::now() >= deadline {
                let status = terminate_process_tree(child, self.identity.process_id)?;
                self.child.take();
                return Ok(status);
            }
            thread::sleep(IDENTITY_POLL_INTERVAL);
        }
    }

    /// Terminate and reap the helper process tree.
    ///
    /// The call has the side effect of terminating the child tree. It is not
    /// idempotent after the child has already been reaped.
    ///
    /// # Errors
    /// Returns `TargetUnresponsive` when reap does not converge and `Fatal`
    /// for process polling, taskkill, or wait failures.
    pub fn terminate(&mut self) -> PlatformResult<ExitStatus> {
        let child = self
            .child
            .as_mut()
            .ok_or_else(|| supervisor_invalid("helper child was already reaped"))?;
        let status = terminate_process_tree(child, self.identity.process_id)?;
        self.child.take();
        Ok(status)
    }
}

impl Drop for SupervisedHelper {
    fn drop(&mut self) {
        let Some(child) = self.child.as_mut() else {
            return;
        };
        if terminate_process_tree(child, self.identity.process_id).is_err() {
            std::process::abort();
        }
    }
}

/// Terminate a recovery-owned Excel process only after identity revalidation.
///
/// The recovery decision must be `TerminateExcel` (helper missing and Excel
/// matching). On Windows the implementation opens one process handle with
/// query, terminate, and synchronize access, reads creation time and image path
/// from that same handle, rejects any drift, then terminates and waits for the
/// object to signal. This function has an intentional termination side effect
/// and is not idempotent after a successful call.
///
/// # Errors
/// Returns `ToolInvalidArgs` for any non-termination recovery decision and
/// `Fatal` for access, identity, termination, or bounded-wait failures.
#[cfg(test)]
pub fn terminate_recovery_excel(
    expected: &ProcessIdentity,
    helper_state: RecoveryProcessState,
    excel_state: RecoveryProcessState,
) -> PlatformResult<()> {
    if decide_recovery_action(helper_state, Some(excel_state)) != RecoveryAction::TerminateExcel {
        return Err(supervisor_invalid(
            "recovery termination requires a missing helper and matching Excel identity",
        ));
    }
    expected.validate("Excel")?;
    #[cfg(windows)]
    {
        terminate_identity_matched_windows_process(expected)
    }
    #[cfg(not(windows))]
    {
        Err(PlatformError::new(
            ErrorCode::CapabilityMissing,
            "recovery process termination is available only on Windows",
        ))
    }
}

#[cfg(all(test, windows))]
fn terminate_identity_matched_windows_process(expected: &ProcessIdentity) -> PlatformResult<()> {
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            RECOVERY_TERMINATION_SCRIPT,
        ])
        .env(
            RECOVERY_TERMINATION_PID_ENVIRONMENT,
            expected.process_id.to_string(),
        )
        .env(
            RECOVERY_TERMINATION_START_ENVIRONMENT,
            expected.start_time_100ns.to_string(),
        )
        .env(
            RECOVERY_TERMINATION_PATH_ENVIRONMENT,
            &expected.executable_path,
        )
        .stdin(Stdio::null())
        .output()
        .map_err(|error| {
            supervisor_io_error(
                "start identity-matched recovery termination",
                expected.process_id,
                &error,
            )
        })?;
    map_recovery_termination_output(expected, &output)
}

#[cfg(all(test, windows))]
fn map_recovery_termination_output(
    expected: &ProcessIdentity,
    output: &Output,
) -> PlatformResult<()> {
    if output.stdout.len().saturating_add(output.stderr.len())
        > RECOVERY_TERMINATION_MAX_DIAGNOSTIC_BYTES
    {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "recovery termination diagnostics exceeded their fixed bound",
        ));
    }
    match output.status.code() {
        Some(0) => Ok(()),
        Some(21 | 22) => Err(PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "recovery Excel identity changed before termination for pid {}: {}",
                expected.process_id,
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        )),
        Some(23) => Err(PlatformError::new(
            ErrorCode::TargetUnresponsive,
            format!(
                "recovery Excel did not terminate within 5000 ms: pid={}",
                expected.process_id
            ),
        )),
        Some(24) => Err(PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "recovery Excel process-tree termination failed for pid {}: {}",
                expected.process_id,
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        )),
        status => Err(PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "identity-matched recovery termination failed for pid {} with status {status:?}: {}",
                expected.process_id,
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        )),
    }
}

/// Launch one helper and capture its complete identity within the request deadline.
///
/// The probe is injected so tests can use a bounded production identity query
/// or an equivalent failure-diagnostic probe. On any error after spawn, the
/// child tree is terminated and reaped before the original error is returned.
///
/// # Errors
/// Returns `Fatal` for spawn, identity, or cleanup failures and
/// `TargetUnresponsive` when identity is not observable before the deadline.
pub fn launch_helper(
    request: &HelperLaunchRequest,
    token: &str,
    mut probe_identity: impl FnMut(u32) -> PlatformResult<Option<ProcessIdentity>>,
) -> PlatformResult<SupervisedHelper> {
    let mut command = request.command(token)?;
    let mut child = command.spawn().map_err(|error| {
        supervisor_io_error("spawn Excel save helper", std::process::id(), &error)
    })?;
    let process_id = child.id();
    let deadline = Instant::now() + request.timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Err(supervisor_invalid(format!(
                    "helper exited before identity capture with status {status}"
                )));
            }
            Ok(None) => {}
            Err(error) => {
                return terminate_after_error(
                    &mut child,
                    process_id,
                    supervisor_io_error("poll helper during identity capture", process_id, &error),
                );
            }
        }
        match probe_identity(process_id) {
            Ok(Some(identity)) => {
                if let Err(error) = identity.validate("helper") {
                    return terminate_after_error(&mut child, process_id, error);
                }
                if !same_image_path(
                    &identity.executable_path,
                    &request.helper_executable.to_string_lossy(),
                ) {
                    return terminate_after_error(
                        &mut child,
                        process_id,
                        PlatformError::new(
                            ErrorCode::Fatal,
                            "helper executable identity does not match the launch request",
                        ),
                    );
                }
                return Ok(SupervisedHelper {
                    child: Some(child),
                    identity,
                });
            }
            Ok(None) => {}
            Err(error) => {
                return terminate_after_error(&mut child, process_id, error);
            }
        }
        if Instant::now() >= deadline {
            return terminate_after_error(
                &mut child,
                process_id,
                PlatformError::new(
                    ErrorCode::TargetUnresponsive,
                    "helper process identity was not observable before its deadline",
                ),
            );
        }
        thread::sleep(IDENTITY_POLL_INTERVAL);
    }
}

fn terminate_after_error<T>(
    child: &mut Child,
    process_id: u32,
    original_error: PlatformError,
) -> PlatformResult<T> {
    if let Err(cleanup_error) = terminate_process_tree(child, process_id) {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            format!("{original_error}; helper cleanup also failed: {cleanup_error}"),
        ));
    }
    Err(original_error)
}

fn terminate_process_tree(child: &mut Child, process_id: u32) -> PlatformResult<ExitStatus> {
    if let Some(status) = child.try_wait().map_err(|error| {
        supervisor_io_error("poll helper before termination", process_id, &error)
    })? {
        return Ok(status);
    }
    let taskkill = Command::new("taskkill.exe")
        .args(["/PID", &process_id.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match taskkill {
        Ok(status) => {
            if let Some(exit_status) = child.try_wait().map_err(|error| {
                supervisor_io_error("poll helper after taskkill", process_id, &error)
            })? {
                return Ok(exit_status);
            }
            if !status.success() {
                return Err(PlatformError::new(
                    ErrorCode::Fatal,
                    format!("taskkill failed for helper process {process_id} with status {status}"),
                ));
            }
        }
        Err(error) => {
            if let Some(exit_status) = child.try_wait().map_err(|poll_error| {
                supervisor_io_error(
                    "poll helper after taskkill failure",
                    process_id,
                    &poll_error,
                )
            })? {
                return Ok(exit_status);
            }
            return Err(supervisor_io_error(
                "start helper process-tree termination",
                process_id,
                &error,
            ));
        }
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = child.try_wait().map_err(|error| {
            supervisor_io_error("reap terminated helper process tree", process_id, &error)
        })? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                format!("helper process-tree reap exceeded its deadline: {process_id}"),
            ));
        }
        thread::sleep(IDENTITY_POLL_INTERVAL);
    }
}

fn validate_executable_path(path: &Path, context: &str) -> PlatformResult<()> {
    let path_text = path
        .to_str()
        .ok_or_else(|| supervisor_invalid(format!("{context} path is not UTF-8")))?;
    if !is_valid_absolute_path(path_text, MAX_EXECUTABLE_PATH_BYTES) {
        return Err(supervisor_invalid(format!(
            "{context} path is not an absolute bounded path"
        )));
    }
    Ok(())
}

fn validate_shadow_root(path: &Path) -> PlatformResult<()> {
    validate_shadow_root_syntax(path)?;

    let text = path
        .to_str()
        .ok_or_else(|| supervisor_invalid("shadow root path is not UTF-8"))?;
    validate_shadow_root_drive_type(shadow_root_drive_type(text)?)?;

    let canonical = canonical_root_identity(path)?;
    let canonical = normalize_canonical_shadow_root_target(&canonical)?;
    validate_shadow_root_syntax(&canonical)?;
    let canonical_text = canonical
        .to_str()
        .ok_or_else(|| supervisor_invalid("resolved shadow root path is not UTF-8"))?;
    validate_shadow_root_drive_type(shadow_root_drive_type(canonical_text)?)
}

fn validate_shadow_root_syntax(path: &Path) -> PlatformResult<()> {
    let text = path
        .to_str()
        .ok_or_else(|| supervisor_invalid("shadow root path is not UTF-8"))?;
    let local_drive_prefix = matches!(
        path.components().next(),
        Some(Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::Disk(_))
    );
    let has_ambiguous_segment = text.split(['\\', '/']).any(|segment| {
        segment == "." || segment == ".." || segment.ends_with('.') || segment.ends_with(' ')
    });
    if text.is_empty()
        || text.len() > MAX_SHADOW_ROOT_BYTES
        || text.chars().any(char::is_control)
        || text.contains("://")
        || text.starts_with(r"\\")
        || text.starts_with("//")
        || !path.is_absolute()
        || !local_drive_prefix
        || has_ambiguous_segment
    {
        return Err(supervisor_invalid(
            "shadow root must be a bounded local absolute path without ambiguous components",
        ));
    }
    Ok(())
}

fn normalize_canonical_shadow_root_target(path: &Path) -> PlatformResult<PathBuf> {
    let text = path
        .to_str()
        .ok_or_else(|| supervisor_invalid("resolved shadow root path is not UTF-8"))?;
    if let Some(remainder) = text.strip_prefix(r"\\?\") {
        if remainder.starts_with(r"UNC\")
            || remainder.starts_with(r"\\")
            || remainder.starts_with("//")
        {
            return Err(supervisor_invalid(
                "resolved shadow root must remain on a local drive",
            ));
        }
        return Ok(PathBuf::from(remainder));
    }
    if text.starts_with(r"\\") || text.starts_with("//") {
        return Err(supervisor_invalid(
            "resolved shadow root must remain on a local drive",
        ));
    }
    Ok(path.to_path_buf())
}

#[allow(unsafe_code)]
fn shadow_root_drive_type(text: &str) -> PlatformResult<u32> {
    let bytes = text.as_bytes();
    let [drive, b':', separator, ..] = bytes else {
        return Err(supervisor_invalid(
            "shadow root must start with a local drive root",
        ));
    };
    if !drive.is_ascii_alphabetic() || !matches!(*separator, b'\\' | b'/') {
        return Err(supervisor_invalid(
            "shadow root must start with a local drive root",
        ));
    }
    let drive_prefix = text
        .get(..2)
        .ok_or_else(|| supervisor_invalid("shadow root drive prefix is not valid UTF-8"))?;
    let root = format!("{drive_prefix}\\");
    let mut wide: Vec<u16> = root.encode_utf16().collect();
    wide.push(0);
    // SAFETY: wide is NUL-terminated and remains alive for this synchronous call.
    Ok(unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) })
}

fn validate_shadow_root_drive_type(drive_type: u32) -> PlatformResult<()> {
    if drive_type == DRIVE_REMOTE {
        return Err(supervisor_invalid(
            "shadow root must not use a mapped network drive",
        ));
    }
    Ok(())
}

fn roots_overlap(first: &Path, second: &Path) -> PlatformResult<bool> {
    let first = canonical_root_identity(first)?;
    let second = canonical_root_identity(second)?;
    let first = normalize_root_path(&first)?;
    let second = normalize_root_path(&second)?;
    Ok(first == second
        || is_path_descendant(&first, &second)
        || is_path_descendant(&second, &first))
}

fn canonical_root_identity(path: &Path) -> PlatformResult<PathBuf> {
    let mut current = path.to_path_buf();
    let mut missing_components = Vec::new();
    loop {
        match std::fs::canonicalize(&current) {
            Ok(mut canonical) => {
                for component in missing_components.iter().rev() {
                    canonical.push(component);
                }
                return Ok(canonical);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let name = current
                    .file_name()
                    .ok_or_else(|| supervisor_invalid("root path has no existing ancestor"))?
                    .to_os_string();
                missing_components.push(name);
                current = current
                    .parent()
                    .ok_or_else(|| supervisor_invalid("root path has no existing ancestor"))?
                    .to_path_buf();
            }
            Err(_) => {
                return Err(supervisor_invalid(
                    "root path could not be resolved for overlap validation",
                ));
            }
        }
    }
}

fn normalize_root_path(path: &Path) -> PlatformResult<String> {
    let text = path
        .to_str()
        .ok_or_else(|| supervisor_invalid("resolved root path is not UTF-8"))?;
    let normalized = text
        .strip_prefix(r"\\?\")
        .unwrap_or(text)
        .replace('/', "\\")
        .to_ascii_lowercase();
    Ok(normalized.trim_end_matches('\\').to_owned())
}

fn is_path_descendant(candidate: &str, root: &str) -> bool {
    candidate.len() > root.len()
        && candidate.starts_with(root)
        && candidate.as_bytes().get(root.len()) == Some(&b'\\')
}

fn validate_pipe_name(pipe_name: &str) -> PlatformResult<()> {
    if pipe_name.is_empty()
        || pipe_name.len() > MAX_PIPE_NAME_BYTES
        || pipe_name.contains(['\\', '/', '\0'])
        || pipe_name.chars().any(char::is_whitespace)
    {
        return Err(supervisor_invalid(
            "helper pipe name is empty, too long, or contains invalid bytes",
        ));
    }
    Ok(())
}

fn validate_token_environment_variable(name: &str) -> PlatformResult<()> {
    if name.is_empty()
        || name.len() > MAX_TOKEN_ENVIRONMENT_BYTES
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(supervisor_invalid(
            "helper token environment variable is invalid",
        ));
    }
    Ok(())
}

fn is_valid_absolute_path(path: &str, maximum_bytes: usize) -> bool {
    !path.is_empty()
        && path.len() <= maximum_bytes
        && !path.contains('\0')
        && Path::new(path).is_absolute()
}

fn same_image_path(expected: &str, actual: &str) -> bool {
    normalize_image_path(expected) == normalize_image_path(actual)
}

fn normalize_image_path(path: &str) -> String {
    path.strip_prefix(r"\\?\")
        .unwrap_or(path)
        .replace('/', "\\")
        .to_ascii_lowercase()
}

/// Build a typed invalid-argument error for the test-only supervisor.
///
/// The helper is pure and idempotent.
pub fn supervisor_invalid(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}

/// Build a typed fatal error for supervisor process I/O.
///
/// The helper is pure and idempotent.
pub fn supervisor_io_error(
    context: &str,
    process_id: u32,
    error: &std::io::Error,
) -> PlatformError {
    PlatformError::new(
        ErrorCode::Fatal,
        format!("{context} failed for process {process_id}: {error}"),
    )
}

#[cfg(test)]
#[path = "excel_save_helper_supervisor_tests.rs"]
mod tests;
