//! Stable post-save workbook file digest polling for the private save helper.
//!
//! Responsibilities:
//! - require two consecutive equal bounded file reads within at most three seconds;
//! - retry transient missing/locked/empty reads without extending the deadline;
//! - map persistent drift/timeout to `TargetUnresponsive`.
//!
//! Boundaries:
//! - no Excel/COM, save, readback, receipt, or production Tool surface.

use std::path::Path;
use std::time::{Duration, Instant};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::digest::sha256_bytes_fingerprint;

use super::MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT;
use super::files::{
    canonicalize_stable_workbook_path, invalid_arguments, read_regular_file_bounded,
    validate_stable_workbook_path,
};

const STABLE_WORKBOOK_DIGEST_POLL_INTERVAL: Duration = Duration::from_millis(25);

/// Reads a stable post-save workbook file SHA-256 within a bounded time window.
///
/// The result is returned only after two consecutive bounded reads produce the
/// same `sha256:<64 lowercase hex>` fingerprint. Transient missing/locked/empty
/// reads reset the consecutive pair and are retried until the timeout expires.
///
/// # Errors
///
/// Returns `ToolInvalidArgs` for a timeout outside `(0, 3s]` or a syntactically
/// invalid/remote/non-`.xlsx` path, an immediately non-retryable file/validation
/// error, and `TargetUnresponsive` when entry-time or later transient
/// missing/locked/empty reads do not stabilize before the deadline.
pub fn read_stable_workbook_file_sha256(path: &Path, timeout: Duration) -> PlatformResult<String> {
    validate_stable_timeout(timeout)?;
    validate_stable_workbook_path(path)?;
    let started = Instant::now();
    stabilize_workbook_digest_with_timeout(
        timeout,
        STABLE_WORKBOOK_DIGEST_POLL_INTERVAL,
        || {
            let canonical = canonicalize_stable_workbook_path(path)?;
            read_stable_digest_once(&canonical)
        },
        std::thread::sleep,
        || started.elapsed(),
    )
}

pub(super) fn stabilize_workbook_digest_with_timeout<ReadDigest, Sleep, Elapsed>(
    timeout: Duration,
    poll_interval: Duration,
    mut read_digest: ReadDigest,
    mut sleep: Sleep,
    mut elapsed: Elapsed,
) -> PlatformResult<String>
where
    ReadDigest: FnMut() -> PlatformResult<String>,
    Sleep: FnMut(Duration),
    Elapsed: FnMut() -> Duration,
{
    let mut previous_digest: Option<String> = None;
    let mut last_retryable_error: Option<PlatformError> = None;
    let mut is_initial_read = true;
    loop {
        if !is_initial_read && elapsed() >= timeout {
            return Err(stable_timeout_error(timeout, last_retryable_error.as_ref()));
        }
        is_initial_read = false;
        match read_digest() {
            Ok(digest) => {
                if elapsed() > timeout {
                    return Err(stable_timeout_error(timeout, None));
                }
                last_retryable_error = None;
                if previous_digest.as_deref() == Some(digest.as_str()) {
                    return Ok(digest);
                }
                previous_digest = Some(digest);
            }
            Err(error) if is_retryable_digest_read_error(error.code()) => {
                previous_digest = None;
                last_retryable_error = Some(error);
                if elapsed() > timeout {
                    return Err(stable_timeout_error(timeout, last_retryable_error.as_ref()));
                }
            }
            Err(error) => return Err(error),
        }
        let now = elapsed();
        if now >= timeout {
            return Err(stable_timeout_error(timeout, last_retryable_error.as_ref()));
        }
        let remaining = timeout.saturating_sub(now);
        sleep(poll_interval.min(remaining));
    }
}

fn read_stable_digest_once(path: &Path) -> PlatformResult<String> {
    let bytes = read_regular_file_bounded(path, "read Excel post-save workbook")?;
    if bytes.is_empty() {
        return Err(PlatformError::new(
            ErrorCode::Transient,
            "Excel post-save workbook is temporarily empty",
        ));
    }
    Ok(sha256_bytes_fingerprint(&bytes))
}

fn validate_stable_timeout(timeout: Duration) -> PlatformResult<()> {
    if timeout.is_zero() || timeout > MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT {
        return Err(invalid_arguments(
            "Excel stable workbook digest timeout must be within (0, 3s]",
        ));
    }
    Ok(())
}

const fn is_retryable_digest_read_error(code: ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::TargetNotFound
            | ErrorCode::TargetUnresponsive
            | ErrorCode::PlatformPermission
            | ErrorCode::Transient
    )
}

fn stable_timeout_error(timeout: Duration, last_error: Option<&PlatformError>) -> PlatformError {
    let detail = last_error.map_or_else(
        || "consecutive reads did not match".to_owned(),
        |error| format!("last retryable read error: {}", error.message()),
    );
    PlatformError::new(
        ErrorCode::TargetUnresponsive,
        format!(
            "Excel post-save file digest did not stabilize within {timeout:?} (max 3 seconds): {detail}"
        ),
    )
}
