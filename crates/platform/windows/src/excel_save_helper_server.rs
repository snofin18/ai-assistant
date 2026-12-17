//! Private Excel save-helper process handshake server.
//!
//! Responsibilities:
//! - parse a fixed, bounded helper command line;
//! - create one local `NamedPipe` and accept one peer;
//! - validate the peer image before starting the authenticated handshake;
//! - reuse `assistant-ipc` framing, version, token, and deadline checks.
//!
//! Boundaries:
//! - writable Excel ownership is delegated to an injected private opener;
//! - no workbook read/shadow/save/rollback or model-visible tool surface;
//! - no generic command execution and no second IPC framing implementation.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(test)]
use crate::excel_save_helper_control::payload::ExecuteScalarSavePayload;
use crate::excel_save_helper_control::{
    ControlEnvelope, ControlSession, ExcelSaveHelperRuntime, accepted_response,
    accepted_response_payload,
};
#[cfg(test)]
use crate::excel_save_helper_control::{
    ExcelIdentity, ExcelSaveHelperRollbackExecutor, ScalarSaveExecutor,
    UnavailableRollbackExecutor, UnavailableScalarSaveExecutor, ValidatedSaveReceipt,
    WritableWorkbookOpen,
};
use assistant_ipc::{
    IpcError, LocalControlChannel, LocalControlResponse, NamedPipeTransport, Transport,
    WireMessage, generate_session_id, local_control_excel_save_helper_capability,
    local_control_excel_save_helper_is_negotiated, peer_process_image_path, server_handshake,
    validate_authentication_token,
};
#[cfg(test)]
use assistant_platform_api::PlatformResult;
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
#[cfg(windows)]
use windows::core::PCWSTR;

const MAX_PIPE_NAME_BYTES: usize = 200;
const MAX_TOKEN_ENV_NAME_BYTES: usize = 128;
const MAX_HOST_IMAGE_BYTES: usize = 32_768;
const MAX_JOURNAL_ROOT_BYTES: usize = 1_024;
const MAX_SHADOW_ROOT_BYTES: usize = 1_024;
const DRIVE_REMOTE: u32 = 4;
const MIN_TIMEOUT_MS: u64 = 100;
const MAX_TIMEOUT_MS: u64 = 30_000;
const CONTROL_CLOSED_DRAIN: Duration = Duration::from_millis(250);

/// Stable process exit codes for the helper executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelperExitCode {
    Success = 0,
    InvalidArguments = 2,
    TokenEnvironment = 3,
    PeerIdentity = 4,
    Ipc = 5,
    CleanupIncident = 6,
}

impl HelperExitCode {
    /// Convert the code to a process exit status.
    pub const fn status(self) -> u8 {
        self as u8
    }
}

/// Failure before the helper can complete its one accepted handshake.
#[derive(Debug)]
pub enum HelperServerError {
    InvalidArguments,
    TokenEnvironment,
    InvalidAuthenticationToken,
    PeerIdentityRejected,
    Ipc,
    CleanupIncident,
}

impl HelperServerError {
    /// Map a helper failure to a stable machine-readable exit code.
    pub const fn exit_code(&self) -> HelperExitCode {
        match self {
            Self::InvalidArguments => HelperExitCode::InvalidArguments,
            Self::TokenEnvironment | Self::InvalidAuthenticationToken => {
                HelperExitCode::TokenEnvironment
            }
            Self::PeerIdentityRejected => HelperExitCode::PeerIdentity,
            Self::Ipc => HelperExitCode::Ipc,
            Self::CleanupIncident => HelperExitCode::CleanupIncident,
        }
    }
}

impl From<IpcError> for HelperServerError {
    fn from(_error: IpcError) -> Self {
        Self::Ipc
    }
}

/// Validated helper process options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelperOptions {
    pub pipe_name: String,
    pub token_environment_variable: String,
    pub allowed_host_image: String,
    pub journal_root: PathBuf,
    pub shadow_root: PathBuf,
    pub timeout: Duration,
}

impl HelperOptions {
    /// Validate and construct the fixed helper configuration.
    ///
    /// This function has no side effects and is idempotent for identical inputs.
    ///
    /// # Errors
    /// Returns [`HelperServerError::InvalidArguments`] when the pipe component,
    /// token environment name, Host image path, or timeout is outside its bound.
    pub fn new(
        pipe_name: String,
        token_environment_variable: String,
        allowed_host_image: String,
        journal_root: PathBuf,
        shadow_root: PathBuf,
        timeout: Duration,
    ) -> Result<Self, HelperServerError> {
        validate_pipe_name(&pipe_name)?;
        validate_token_environment_variable(&token_environment_variable)?;
        validate_host_image(&allowed_host_image)?;
        validate_journal_root(&journal_root)?;
        validate_shadow_root(&shadow_root)?;
        ensure_roots_are_disjoint(&journal_root, &shadow_root)?;
        if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS)
            .contains(&u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX))
        {
            return Err(HelperServerError::InvalidArguments);
        }
        Ok(Self {
            pipe_name,
            token_environment_variable,
            allowed_host_image,
            journal_root,
            shadow_root,
            timeout,
        })
    }
}

#[cfg(test)]
type PairedExcelSaveHelperRuntime = (
    Box<dyn WritableWorkbookOpen>,
    Box<dyn ScalarSaveExecutor>,
    Box<dyn ExcelSaveHelperRollbackExecutor>,
);

#[cfg(test)]
impl WritableWorkbookOpen for PairedExcelSaveHelperRuntime {
    fn open_writable(&mut self, workbook_path: &Path) -> PlatformResult<ExcelIdentity> {
        self.0.open_writable(workbook_path)
    }

    fn cleanup_open(&mut self) -> PlatformResult<()> {
        self.0.cleanup_open()
    }

    fn take_cleanup_incident(&mut self) -> bool {
        self.0.take_cleanup_incident()
    }
}

#[cfg(test)]
impl ScalarSaveExecutor for PairedExcelSaveHelperRuntime {
    fn execute_scalar_save(
        &mut self,
        request_id: &str,
        request: &ExecuteScalarSavePayload<'_>,
        excel_identity: &ExcelIdentity,
    ) -> PlatformResult<String> {
        self.1
            .execute_scalar_save(request_id, request, excel_identity)
    }
}

#[cfg(test)]
impl ExcelSaveHelperRollbackExecutor for PairedExcelSaveHelperRuntime {
    fn execute_rollback(
        &mut self,
        excel_identity: &ExcelIdentity,
        receipt: &ValidatedSaveReceipt,
    ) -> PlatformResult<()> {
        self.2.execute_rollback(excel_identity, receipt)
    }
}

#[cfg(test)]
/// Pairs test-only open, scalar-save, and unavailable rollback ports behind one runtime.
pub fn paired_excel_save_helper_runtime(
    writable_open: Box<dyn WritableWorkbookOpen>,
    scalar_save: Box<dyn ScalarSaveExecutor>,
) -> Box<dyn ExcelSaveHelperRuntime> {
    Box::new((
        writable_open,
        scalar_save,
        Box::new(UnavailableRollbackExecutor) as Box<dyn ExcelSaveHelperRollbackExecutor>,
    ))
}

#[cfg(test)]
impl ControlSession {
    /// Test-only compatibility constructor retaining the unavailable executor.
    pub fn new_for_process(
        pipe_nonce: String,
        journal_root: PathBuf,
        writable_open: Box<dyn WritableWorkbookOpen>,
    ) -> PlatformResult<Self> {
        Self::new_for_process_with_runtime(
            pipe_nonce,
            journal_root,
            paired_excel_save_helper_runtime(
                writable_open,
                Box::new(UnavailableScalarSaveExecutor),
            ),
        )
    }
}

/// Run the helper with an injected writable-open implementation.
#[cfg(test)]
pub fn run_from_cli_with_writable_open(
    arguments: impl IntoIterator<Item = OsString>,
    writable_open: Box<dyn WritableWorkbookOpen>,
) -> Result<(), HelperServerError> {
    run_from_cli_with_runtime(arguments, |_| {
        Ok(paired_excel_save_helper_runtime(
            writable_open,
            Box::new(UnavailableScalarSaveExecutor),
        ))
    })
}

/// Run the helper with an injected combined runtime built after CLI validation.
pub fn run_from_cli_with_runtime<Build>(
    arguments: impl IntoIterator<Item = OsString>,
    build_runtime: Build,
) -> Result<(), HelperServerError>
where
    Build: FnOnce(&HelperOptions) -> Result<Box<dyn ExcelSaveHelperRuntime>, HelperServerError>,
{
    let options = parse_arguments(arguments)?;
    let token = read_token(&options.token_environment_variable)?;
    let runtime = build_runtime(&options)?;
    serve_once_with_runtime(&options, &token, runtime)
}

/// Parse the fixed helper command line.
pub fn parse_arguments(
    arguments: impl IntoIterator<Item = OsString>,
) -> Result<HelperOptions, HelperServerError> {
    let mut slots = HelperArgumentSlots::default();
    let mut arguments = arguments.into_iter();

    while let Some(argument) = arguments.next() {
        let parsed = parse_argument(&argument, &mut arguments)?;
        slots.apply(parsed)?;
    }

    slots.into_options()
}

enum HelperArgument {
    Pipe(String),
    TokenEnvironment(String),
    HostImage(String),
    JournalRoot(String),
    ShadowRoot(String),
    Timeout(Duration),
}

#[derive(Default)]
struct HelperArgumentSlots {
    pipe_name: Option<String>,
    token_environment_variable: Option<String>,
    allowed_host_image: Option<String>,
    journal_root: Option<PathBuf>,
    shadow_root: Option<PathBuf>,
    timeout: Option<Duration>,
}

impl HelperArgumentSlots {
    fn apply(&mut self, argument: HelperArgument) -> Result<(), HelperServerError> {
        match argument {
            HelperArgument::Pipe(value) => set_slot(&mut self.pipe_name, value),
            HelperArgument::TokenEnvironment(value) => {
                set_slot(&mut self.token_environment_variable, value)
            }
            HelperArgument::HostImage(value) => set_slot(&mut self.allowed_host_image, value),
            HelperArgument::JournalRoot(value) => {
                set_slot(&mut self.journal_root, PathBuf::from(value))
            }
            HelperArgument::ShadowRoot(value) => {
                set_slot(&mut self.shadow_root, PathBuf::from(value))
            }
            HelperArgument::Timeout(value) => set_slot(&mut self.timeout, value),
        }
    }

    fn into_options(self) -> Result<HelperOptions, HelperServerError> {
        HelperOptions::new(
            take_required(self.pipe_name)?,
            take_required(self.token_environment_variable)?,
            take_required(self.allowed_host_image)?,
            take_required(self.journal_root)?,
            take_required(self.shadow_root)?,
            take_required(self.timeout)?,
        )
    }
}

fn parse_argument(
    argument: &OsString,
    arguments: &mut impl Iterator<Item = OsString>,
) -> Result<HelperArgument, HelperServerError> {
    let flag = argument
        .to_str()
        .ok_or(HelperServerError::InvalidArguments)?;
    match flag {
        "--pipe" => Ok(HelperArgument::Pipe(next_utf8_value(arguments, "--pipe")?)),
        "--token-env" => Ok(HelperArgument::TokenEnvironment(next_utf8_value(
            arguments,
            "--token-env",
        )?)),
        "--host-image" => Ok(HelperArgument::HostImage(next_utf8_value(
            arguments,
            "--host-image",
        )?)),
        "--journal-root" => Ok(HelperArgument::JournalRoot(next_utf8_value(
            arguments,
            "--journal-root",
        )?)),
        "--shadow-root" => Ok(HelperArgument::ShadowRoot(next_utf8_value(
            arguments,
            "--shadow-root",
        )?)),
        "--timeout-ms" => Ok(HelperArgument::Timeout(parse_timeout(&next_utf8_value(
            arguments,
            "--timeout-ms",
        )?)?)),
        _ => Err(HelperServerError::InvalidArguments),
    }
}

fn set_slot<T>(slot: &mut Option<T>, value: T) -> Result<(), HelperServerError> {
    if slot.replace(value).is_some() {
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(())
}

fn take_required<T>(value: Option<T>) -> Result<T, HelperServerError> {
    value.ok_or(HelperServerError::InvalidArguments)
}

/// Serve one handshake with an injected writable-open implementation.
#[cfg(test)]
pub fn serve_once_with_writable_open(
    options: &HelperOptions,
    token: &str,
    writable_open: Box<dyn WritableWorkbookOpen>,
) -> Result<(), HelperServerError> {
    serve_authenticated_session(options, token, || {
        ControlSession::new_for_process(
            options.pipe_name.clone(),
            options.journal_root.clone(),
            writable_open,
        )
    })
}

/// Serve one authenticated local-control session with the injected combined runtime.
pub fn serve_once_with_runtime(
    options: &HelperOptions,
    token: &str,
    runtime: Box<dyn ExcelSaveHelperRuntime>,
) -> Result<(), HelperServerError> {
    serve_authenticated_session(options, token, || {
        ControlSession::new_for_process_with_runtime(
            options.pipe_name.clone(),
            options.journal_root.clone(),
            runtime,
        )
    })
}

fn serve_authenticated_session<Build>(
    options: &HelperOptions,
    token: &str,
    build_control: Build,
) -> Result<(), HelperServerError>
where
    Build: FnOnce() -> Result<ControlSession, assistant_platform_api::PlatformError>,
{
    validate_authentication_token(token)
        .map_err(|_| HelperServerError::InvalidAuthenticationToken)?;

    let mut transport = NamedPipeTransport::server(&options.pipe_name)?;
    transport.accept(options.timeout)?;
    let peer_process_id = transport.peer_process_id()?;
    let peer_image = peer_process_image_path(peer_process_id)?;
    if !image_paths_match(&options.allowed_host_image, &peer_image) {
        return Err(HelperServerError::PeerIdentityRejected);
    }
    let session_id = generate_session_id()?;
    let capability =
        local_control_excel_save_helper_capability().map_err(HelperServerError::from)?;
    server_handshake(
        &mut transport,
        token,
        vec![capability],
        &session_id,
        options.timeout,
    )
    .and_then(|handshake| {
        if local_control_excel_save_helper_is_negotiated(
            &handshake.client_hello.capabilities,
            &handshake.server_hello.capabilities,
        ) {
            Ok(())
        } else {
            Err(IpcError::UnexpectedMessage {
                expected: "local_control.excel_save_helper_v1 capability",
                actual: "non-negotiated handshake",
            })
        }
    })?;

    let mut control = build_control().map_err(|_| HelperServerError::Ipc)?;
    serve_control_loop(&mut transport, options, &mut control)
}

/// Serves correlated control messages until control-only close or terminal completion.
///
/// # Errors
/// Returns an error on transport/protocol failure or cleanup incident; terminal and
/// control-only paths drain and close the supplied transport before succeeding.
pub fn serve_control_loop<T: Transport>(
    transport: &mut T,
    options: &HelperOptions,
    control: &mut ControlSession,
) -> Result<(), HelperServerError> {
    loop {
        let message = transport.recv(options.timeout)?;
        let WireMessage::LocalControlRequest(request) = message else {
            return Err(HelperServerError::Ipc);
        };
        if request.channel != LocalControlChannel::ExcelSaveHelperV1 {
            return Err(HelperServerError::Ipc);
        }
        let now_utc = unix_seconds()?;
        let envelope_bytes = request.payload.as_value().to_string();
        let envelope = ControlEnvelope::parse(envelope_bytes.as_bytes(), now_utc)
            .map_err(|_| HelperServerError::Ipc)?;
        if control.accept(&envelope, now_utc).is_err() {
            return Err(if control.take_cleanup_incident() {
                HelperServerError::CleanupIncident
            } else {
                HelperServerError::Ipc
            });
        }

        let response_result = (|| {
            let response_payload =
                accepted_response_payload(&request.payload, accepted_response(control, &envelope))
                    .map_err(HelperServerError::from)?;
            let response =
                LocalControlResponse::new(request.channel, request.request_id, response_payload);
            transport
                .send(
                    &WireMessage::LocalControlResponse(response),
                    options.timeout,
                )
                .map_err(HelperServerError::from)
        })();
        if let Err(error) = response_result {
            if control.cleanup_uncommitted_open().is_err() {
                return Err(HelperServerError::CleanupIncident);
            }
            return Err(error);
        }
        if control.is_control_closed() || control.is_terminal() {
            // `DisconnectNamedPipe` discards unread bytes. Give a local client
            // one bounded drain window before returning and closing the server
            // side; the control-only or terminal response is already written.
            std::thread::sleep(CONTROL_CLOSED_DRAIN);
            transport.close()?;
            return Ok(());
        }
    }
}

fn unix_seconds() -> Result<u64, HelperServerError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| HelperServerError::Ipc)
}

fn next_utf8_value(
    arguments: &mut impl Iterator<Item = OsString>,
    _flag: &'static str,
) -> Result<String, HelperServerError> {
    let value = arguments
        .next()
        .ok_or(HelperServerError::InvalidArguments)?;
    let value = value.to_str().ok_or(HelperServerError::InvalidArguments)?;
    if value.is_empty() {
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(value.to_string())
}

fn parse_timeout(value: &str) -> Result<Duration, HelperServerError> {
    let timeout_ms = value
        .parse::<u64>()
        .map_err(|_| HelperServerError::InvalidArguments)?;
    if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(Duration::from_millis(timeout_ms))
}

fn validate_pipe_name(pipe_name: &str) -> Result<(), HelperServerError> {
    if pipe_name.is_empty()
        || pipe_name.len() > MAX_PIPE_NAME_BYTES
        || pipe_name.contains(['\\', '/', '\0'])
        || pipe_name.chars().any(char::is_whitespace)
    {
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(())
}

fn validate_token_environment_variable(name: &str) -> Result<(), HelperServerError> {
    if name.is_empty()
        || name.len() > MAX_TOKEN_ENV_NAME_BYTES
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(())
}

fn validate_host_image(path: &str) -> Result<(), HelperServerError> {
    if path.is_empty()
        || path.len() > MAX_HOST_IMAGE_BYTES
        || path.contains('\0')
        || !Path::new(path).is_absolute()
    {
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(())
}

fn validate_journal_root(path: &Path) -> Result<(), HelperServerError> {
    let text = path.to_str().ok_or(HelperServerError::InvalidArguments)?;
    if text.is_empty()
        || text.len() > MAX_JOURNAL_ROOT_BYTES
        || !path.is_absolute()
        || !path.is_dir()
    {
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(())
}

fn validate_shadow_root(path: &Path) -> Result<(), HelperServerError> {
    validate_shadow_root_syntax(path)?;

    let text = path.to_str().ok_or(HelperServerError::InvalidArguments)?;
    validate_shadow_root_drive_type(shadow_root_drive_type(text)?)?;

    let canonical = canonical_root_identity(path)?;
    let canonical = normalize_canonical_shadow_root_target(&canonical)?;
    let canonical_text = canonical
        .to_str()
        .ok_or(HelperServerError::InvalidArguments)?;
    validate_shadow_root_syntax(&canonical)?;
    validate_shadow_root_drive_type(shadow_root_drive_type(canonical_text)?)
}

fn validate_shadow_root_syntax(path: &Path) -> Result<(), HelperServerError> {
    let text = path.to_str().ok_or(HelperServerError::InvalidArguments)?;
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
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(())
}

/// Normalizes a canonical shadow target to a local drive path or fails closed.
pub fn normalize_canonical_shadow_root_target(path: &Path) -> Result<PathBuf, HelperServerError> {
    let text = path.to_str().ok_or(HelperServerError::InvalidArguments)?;
    let normalized = if let Some(remainder) = text.strip_prefix(r"\\?\") {
        if remainder.starts_with(r"UNC\")
            || remainder.starts_with(r"\\")
            || remainder.starts_with("//")
        {
            return Err(HelperServerError::InvalidArguments);
        }
        PathBuf::from(remainder)
    } else if text.starts_with(r"\\") || text.starts_with("//") {
        return Err(HelperServerError::InvalidArguments);
    } else {
        path.to_path_buf()
    };
    Ok(normalized)
}

fn shadow_root_drive_type(text: &str) -> Result<u32, HelperServerError> {
    let bytes = text.as_bytes();
    let [drive, b':', separator, ..] = bytes else {
        return Err(HelperServerError::InvalidArguments);
    };
    if !drive.is_ascii_alphabetic() || !matches!(*separator, b'\\' | b'/') {
        return Err(HelperServerError::InvalidArguments);
    }
    let drive_prefix = text.get(..2).ok_or(HelperServerError::InvalidArguments)?;
    let root = format!("{drive_prefix}\\");
    let mut wide: Vec<u16> = root.encode_utf16().collect();
    wide.push(0);
    // SAFETY: wide is NUL-terminated and remains alive for this synchronous call.
    Ok(unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) })
}

/// Rejects mapped network drives from shadow-root validation.
pub const fn validate_shadow_root_drive_type(drive_type: u32) -> Result<(), HelperServerError> {
    if drive_type == DRIVE_REMOTE {
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(())
}

/// Verifies that journal and shadow roots are disjoint after canonicalization.
pub fn ensure_roots_are_disjoint(
    journal_root: &Path,
    shadow_root: &Path,
) -> Result<(), HelperServerError> {
    if paths_overlap(journal_root, shadow_root)? {
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(())
}

fn paths_overlap(first: &Path, second: &Path) -> Result<bool, HelperServerError> {
    let first = canonical_root_identity(first)?;
    let second = canonical_root_identity(second)?;
    let first = normalize_path(&first)?;
    let second = normalize_path(&second)?;
    Ok(first == second || is_descendant(&first, &second) || is_descendant(&second, &first))
}

fn canonical_root_identity(path: &Path) -> Result<PathBuf, HelperServerError> {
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
                    .ok_or(HelperServerError::InvalidArguments)?
                    .to_os_string();
                missing_components.push(name);
                current = current
                    .parent()
                    .ok_or(HelperServerError::InvalidArguments)?
                    .to_path_buf();
            }
            Err(_) => return Err(HelperServerError::InvalidArguments),
        }
    }
}

fn normalize_path(path: &Path) -> Result<String, HelperServerError> {
    let text = path.to_str().ok_or(HelperServerError::InvalidArguments)?;
    let normalized = text
        .strip_prefix(r"\\?\")
        .unwrap_or(text)
        .replace('/', "\\")
        .to_ascii_lowercase();
    Ok(normalized.trim_end_matches('\\').to_owned())
}

fn is_descendant(candidate: &str, root: &str) -> bool {
    candidate.len() > root.len()
        && candidate.starts_with(root)
        && candidate.as_bytes().get(root.len()) == Some(&b'\\')
}

fn read_token(environment_variable: &str) -> Result<String, HelperServerError> {
    let token =
        std::env::var(environment_variable).map_err(|_| HelperServerError::TokenEnvironment)?;
    validate_authentication_token(&token)
        .map_err(|_| HelperServerError::InvalidAuthenticationToken)?;
    Ok(token)
}

fn image_paths_match(expected: &str, actual: &str) -> bool {
    normalize_image_path(expected) == normalize_image_path(actual)
}

fn normalize_image_path(path: &str) -> String {
    let without_extended_prefix = path.strip_prefix(r"\\?\").unwrap_or(path);
    without_extended_prefix
        .replace('/', "\\")
        .to_ascii_lowercase()
}
