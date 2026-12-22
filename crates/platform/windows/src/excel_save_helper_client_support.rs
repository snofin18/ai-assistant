//! Secret generation and complete helper identity checks for the Host client.
//!
//! Responsibilities:
//! - generate CSPRNG request ids, pipe nonces, and helper authentication tokens;
//! - re-observe the captured helper process identity around each request;
//! - convert platform process identities into the supervisor launch identity.
//!
//! Boundaries:
//! - no process launch/termination, Excel, COM, or Token logging;
//! - generated secrets are returned only to the caller and never formatted into errors.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

#[cfg(windows)]
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::excel_save_helper_client_validation::invalid_request;
use crate::excel_save_helper_supervisor::ProcessIdentity;

pub const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(5);
pub const TOKEN_ENVIRONMENT_VARIABLE: &str = "ASSISTANT_EXCEL_SAVE_HELPER_TOKEN";
pub const PIPE_PREFIX: &str = "assistant-excel-helper-";
pub const PIPE_NONCE_BYTES: usize = 16;
pub const TOKEN_BYTES: usize = 32;
const REQUEST_NONCE_BYTES: usize = 16;

/// Validate that task and session ids are both non-zero.
///
/// Returns `ToolInvalidArgs` for zero identifiers; this function is pure and
/// idempotent.
pub fn validate_session_ids(task_id: u64, session_id: u64) -> PlatformResult<()> {
    if task_id == 0 || session_id == 0 {
        return Err(invalid_request(
            "Excel save-helper task and session ids must be non-zero",
        ));
    }
    Ok(())
}

/// Generate one unique bounded request id through the OS CSPRNG.
///
/// Returns `Fatal` when CSPRNG generation fails; the result is ASCII and never
/// reused intentionally by this function.
pub fn generate_request_id() -> PlatformResult<String> {
    Ok(format!(
        "req-{}",
        random_hex(REQUEST_NONCE_BYTES, "helper request id")?
    ))
}

/// Generate a lowercase hexadecimal secret from the OS CSPRNG.
///
/// Returns `ToolInvalidArgs` for a zero byte count and `Fatal` for CSPRNG or
/// formatting failure; the generated value is never written to errors.
pub fn random_hex(byte_count: usize, context: &str) -> PlatformResult<String> {
    if byte_count == 0 {
        return Err(invalid_request(format!(
            "{context} byte count must be non-zero"
        )));
    }
    let mut bytes = vec![0_u8; byte_count];
    // SAFETY: `bytes` is a uniquely owned mutable slice that remains valid for
    // the duration of this synchronous OS RNG call.
    let status = unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status.0 < 0 {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "BCryptGenRandom failed while generating {context}: NTSTATUS {:#x}",
                status.0
            ),
        ));
    }
    let mut output = String::with_capacity(byte_count.saturating_mul(2));
    for byte in bytes {
        write!(&mut output, "{byte:02x}").map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("format {context} failed: {error}"),
            )
        })?;
    }
    Ok(output)
}

/// Re-observe and verify the complete helper PID/FILETIME/path identity.
///
/// This read-only check returns `Fatal` when the process is missing, cannot be
/// queried, or its identity has drifted; it never terminates a process.
pub fn ensure_helper_identity(expected: &ProcessIdentity) -> PlatformResult<()> {
    let observed = crate::excel_process::process_identity(expected.process_id)
        .map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("helper identity recheck failed: {error}"),
            )
        })?
        .ok_or_else(|| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!(
                    "owned helper process {} is no longer alive",
                    expected.process_id
                ),
            )
        })?;
    if observed.start_time_100ns != expected.start_time_100ns
        || !same_image_path(&observed.executable_path, &expected.executable_path)
    {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "owned helper process {} identity drifted",
                expected.process_id
            ),
        ));
    }
    Ok(())
}

/// Convert a platform process identity into the supervisor launch identity.
///
/// This function is pure and idempotent.
pub fn to_supervised_identity(
    identity: crate::excel_process::ExcelProcessIdentity,
) -> ProcessIdentity {
    ProcessIdentity {
        process_id: identity.process_id,
        start_time_100ns: identity.start_time_100ns,
        executable_path: identity.executable_path,
    }
}

/// Return the non-zero remaining duration until one absolute deadline.
///
/// Returns `TargetUnresponsive` when the deadline has already elapsed; this
/// function has no side effects.
pub fn remaining_timeout(deadline: Instant, context: &str) -> PlatformResult<Duration> {
    let now = Instant::now();
    if now >= deadline {
        return Err(PlatformError::new(
            ErrorCode::TargetUnresponsive,
            format!("{context} exceeded the request deadline"),
        ));
    }
    Ok(deadline.saturating_duration_since(now))
}

fn same_image_path(left: &str, right: &str) -> bool {
    normalize_image_path(left) == normalize_image_path(right)
}

fn normalize_image_path(path: &str) -> String {
    path.strip_prefix(r"\\?\")
        .unwrap_or(path)
        .replace('/', "\\")
        .to_ascii_lowercase()
}
