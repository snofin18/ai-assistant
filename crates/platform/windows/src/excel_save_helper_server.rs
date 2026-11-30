//! Private Excel save-helper process handshake server.
//!
//! Responsibilities:
//! - parse a fixed, bounded helper command line;
//! - create one local `NamedPipe` and accept one peer;
//! - validate the peer image before starting the authenticated handshake;
//! - reuse `assistant-ipc` framing, version, token, and deadline checks.
//!
//! Boundaries:
//! - no Excel, COM, workbook, journal, shadow, save, rollback, or tool surface;
//! - no generic command execution and no second IPC framing implementation.

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use assistant_ipc::{
    IpcError, NamedPipeTransport, Transport, generate_session_id, peer_process_image_path,
    server_handshake, validate_authentication_token,
};

const MAX_PIPE_NAME_BYTES: usize = 200;
const MAX_TOKEN_ENV_NAME_BYTES: usize = 128;
const MAX_HOST_IMAGE_BYTES: usize = 32_768;
const MIN_TIMEOUT_MS: u64 = 100;
const MAX_TIMEOUT_MS: u64 = 30_000;

/// Stable process exit codes for the helper executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelperExitCode {
    Success = 0,
    InvalidArguments = 2,
    TokenEnvironment = 3,
    PeerIdentity = 4,
    Ipc = 5,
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
        timeout: Duration,
    ) -> Result<Self, HelperServerError> {
        validate_pipe_name(&pipe_name)?;
        validate_token_environment_variable(&token_environment_variable)?;
        validate_host_image(&allowed_host_image)?;
        if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS)
            .contains(&u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX))
        {
            return Err(HelperServerError::InvalidArguments);
        }
        Ok(Self {
            pipe_name,
            token_environment_variable,
            allowed_host_image,
            timeout,
        })
    }
}

/// Run the helper from command-line arguments.
pub fn run_from_cli(
    arguments: impl IntoIterator<Item = OsString>,
) -> Result<(), HelperServerError> {
    let options = parse_arguments(arguments)?;
    let token = read_token(&options.token_environment_variable)?;
    serve_once(&options, &token)
}

/// Parse the fixed helper command line.
pub fn parse_arguments(
    arguments: impl IntoIterator<Item = OsString>,
) -> Result<HelperOptions, HelperServerError> {
    let mut pipe_name = None;
    let mut token_environment_variable = None;
    let mut allowed_host_image = None;
    let mut timeout = None;
    let mut arguments = arguments.into_iter();

    while let Some(argument) = arguments.next() {
        let parsed = parse_argument(&argument, &mut arguments)?;
        apply_argument(
            parsed,
            &mut pipe_name,
            &mut token_environment_variable,
            &mut allowed_host_image,
            &mut timeout,
        )?;
    }

    HelperOptions::new(
        take_required(pipe_name)?,
        take_required(token_environment_variable)?,
        take_required(allowed_host_image)?,
        take_required(timeout)?,
    )
}

enum HelperArgument {
    Pipe(String),
    TokenEnvironment(String),
    HostImage(String),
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
    timeout: &mut Option<Duration>,
) -> Result<(), HelperServerError> {
    match argument {
        HelperArgument::Pipe(value) => set_slot(pipe_name, value),
        HelperArgument::TokenEnvironment(value) => set_slot(token_environment_variable, value),
        HelperArgument::HostImage(value) => set_slot(allowed_host_image, value),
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

/// Serve one real `assistant-ipc` handshake.
pub fn serve_once(options: &HelperOptions, token: &str) -> Result<(), HelperServerError> {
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
    server_handshake(
        &mut transport,
        token,
        Vec::new(),
        &session_id,
        options.timeout,
    )?;
    Ok(())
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
