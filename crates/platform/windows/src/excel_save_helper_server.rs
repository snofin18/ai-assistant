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
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::excel_save_helper_control::{ControlEnvelope, ControlSession, WritableWorkbookOpen};
use assistant_ipc::{
    IpcError, LocalControlChannel, LocalControlPayload, LocalControlResponse, NamedPipeTransport,
    Transport, WireMessage, generate_session_id, local_control_excel_save_helper_capability,
    local_control_excel_save_helper_is_negotiated, peer_process_image_path, server_handshake,
    validate_authentication_token,
};

const MAX_PIPE_NAME_BYTES: usize = 200;
const MAX_TOKEN_ENV_NAME_BYTES: usize = 128;
const MAX_HOST_IMAGE_BYTES: usize = 32_768;
const MAX_JOURNAL_ROOT_BYTES: usize = 1_024;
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
        timeout: Duration,
    ) -> Result<Self, HelperServerError> {
        validate_pipe_name(&pipe_name)?;
        validate_token_environment_variable(&token_environment_variable)?;
        validate_host_image(&allowed_host_image)?;
        validate_journal_root(&journal_root)?;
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
            timeout,
        })
    }
}

/// Run the helper with an injected writable-open implementation.
pub fn run_from_cli_with_writable_open(
    arguments: impl IntoIterator<Item = OsString>,
    writable_open: Box<dyn WritableWorkbookOpen>,
) -> Result<(), HelperServerError> {
    let options = parse_arguments(arguments)?;
    let token = read_token(&options.token_environment_variable)?;
    serve_once_with_writable_open(&options, &token, writable_open)
}

/// Parse the fixed helper command line.
pub fn parse_arguments(
    arguments: impl IntoIterator<Item = OsString>,
) -> Result<HelperOptions, HelperServerError> {
    let mut pipe_name = None;
    let mut token_environment_variable = None;
    let mut allowed_host_image = None;
    let mut journal_root = None;
    let mut timeout = None;
    let mut arguments = arguments.into_iter();

    while let Some(argument) = arguments.next() {
        let parsed = parse_argument(&argument, &mut arguments)?;
        apply_argument(
            parsed,
            &mut pipe_name,
            &mut token_environment_variable,
            &mut allowed_host_image,
            &mut journal_root,
            &mut timeout,
        )?;
    }

    HelperOptions::new(
        take_required(pipe_name)?,
        take_required(token_environment_variable)?,
        take_required(allowed_host_image)?,
        take_required(journal_root)?,
        take_required(timeout)?,
    )
}

enum HelperArgument {
    Pipe(String),
    TokenEnvironment(String),
    HostImage(String),
    JournalRoot(String),
    Timeout(Duration),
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
        "--timeout-ms" => Ok(HelperArgument::Timeout(parse_timeout(&next_utf8_value(
            arguments,
            "--timeout-ms",
        )?)?)),
        _ => Err(HelperServerError::InvalidArguments),
    }
}

fn apply_argument(
    argument: HelperArgument,
    pipe_name: &mut Option<String>,
    token_environment_variable: &mut Option<String>,
    allowed_host_image: &mut Option<String>,
    journal_root: &mut Option<PathBuf>,
    timeout: &mut Option<Duration>,
) -> Result<(), HelperServerError> {
    match argument {
        HelperArgument::Pipe(value) => set_slot(pipe_name, value),
        HelperArgument::TokenEnvironment(value) => set_slot(token_environment_variable, value),
        HelperArgument::HostImage(value) => set_slot(allowed_host_image, value),
        HelperArgument::JournalRoot(value) => set_slot(journal_root, PathBuf::from(value)),
        HelperArgument::Timeout(value) => set_slot(timeout, value),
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
pub fn serve_once_with_writable_open(
    options: &HelperOptions,
    token: &str,
    writable_open: Box<dyn WritableWorkbookOpen>,
) -> Result<(), HelperServerError> {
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

    let mut control = ControlSession::new_for_process(
        options.pipe_name.clone(),
        options.journal_root.clone(),
        writable_open,
    )
    .map_err(|_| HelperServerError::Ipc)?;
    serve_control_loop(&mut transport, options, &mut control)
}

fn serve_control_loop<T: Transport>(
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
            let mut response_value = request.payload.as_value().clone();
            let fields = response_value
                .as_object_mut()
                .ok_or(HelperServerError::Ipc)?;
            fields.clear();
            let operation = if control.is_control_closed() {
                "control_closed"
            } else {
                "accepted"
            };
            fields.insert("operation".to_owned(), operation.into());
            fields.insert("phase".to_owned(), control.phase_name().into());
            fields.insert(
                "control_closed".to_owned(),
                control.is_control_closed().into(),
            );
            if let Some(excel_identity) = control.accepted_excel_identity(&envelope) {
                let mut identity_value = request.payload.as_value().clone();
                let identity_fields = identity_value
                    .as_object_mut()
                    .ok_or(HelperServerError::Ipc)?;
                identity_fields.clear();
                identity_fields.insert("process_id".to_owned(), excel_identity.process_id.into());
                identity_fields.insert(
                    "start_time_100ns".to_owned(),
                    excel_identity.start_time_100ns.into(),
                );
                identity_fields.insert(
                    "executable_path".to_owned(),
                    excel_identity.executable_path.clone().into(),
                );
                fields.insert("excel_identity".to_owned(), identity_value);
            }
            let response_payload =
                LocalControlPayload::new(response_value).map_err(HelperServerError::from)?;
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
        if control.is_control_closed() {
            // `DisconnectNamedPipe` discards unread bytes. Give a local client
            // one bounded drain window before returning and closing the server
            // side; the response is already fully written to the pipe.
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
