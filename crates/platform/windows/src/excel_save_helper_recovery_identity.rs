//! Complete helper/Excel process identity used by Windows recovery.
//!
//! Responsibilities:
//! - validate PID, creation FILETIME, and executable path as one immutable identity;
//! - compare image paths with Windows case and separator normalization;
//! - provide stable error builders for recovery journal/process operations.
//!
//! Boundaries:
//! - this module does not inspect, start, or terminate a process;
//! - a PID without creation time and path is never accepted as ownership evidence.
//!
//! Invariants:
//! 1. every accepted identity has a non-zero PID, non-zero FILETIME, and absolute bounded path;
//! 2. identity comparison never uses PID alone;
//! 3. all errors carry an existing `ErrorCode`.
//!
//! Related: ADR-0117 D2/D8, TASK-442.

use std::path::Path;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

pub const MAX_RECOVERY_EXECUTABLE_PATH_BYTES: usize = 32_768;

/// Complete process identity captured from Windows process APIs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessIdentity {
    pub process_id: u32,
    pub start_time_100ns: u64,
    pub executable_path: String,
}

impl ProcessIdentity {
    /// Validate the complete identity before it is used for process ownership.
    ///
    /// Returns `ToolInvalidArgs` for a zero PID/FILETIME, a relative path, or a
    /// path above the fixed UTF-8 bound. Validation is read-only and idempotent.
    pub fn validate(&self, context: &str) -> PlatformResult<()> {
        if self.process_id == 0
            || self.start_time_100ns == 0
            || !is_valid_absolute_path(&self.executable_path, MAX_RECOVERY_EXECUTABLE_PATH_BYTES)
        {
            return Err(recovery_invalid(format!(
                "{context} process identity is incomplete or exceeds its bound"
            )));
        }
        Ok(())
    }
}

/// Compare PID, creation FILETIME, and normalized executable path.
///
/// The comparison is pure and idempotent. It returns `false` on any field drift.
pub fn same_identity(left: &ProcessIdentity, right: &ProcessIdentity) -> bool {
    left.process_id == right.process_id
        && left.start_time_100ns == right.start_time_100ns
        && same_image_path(&left.executable_path, &right.executable_path)
}

/// Compare two absolute image paths with Windows separator/case normalization.
///
/// The comparison is pure and idempotent. It does not touch the filesystem.
pub fn same_image_path(left: &str, right: &str) -> bool {
    normalize_image_path(left) == normalize_image_path(right)
}

/// Build a typed invalid-argument error for recovery input.
///
/// The helper is pure and idempotent.
pub fn recovery_invalid(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}

/// Map a recovery filesystem failure to an existing stable `ErrorCode`.
///
/// Permission denied maps to `PlatformPermission`, sharing/lock contention maps
/// to `Transient`, and unknown I/O failures map to `Fatal`. The helper is pure.
pub fn recovery_io_error(context: &str, path: &Path, error: &std::io::Error) -> PlatformError {
    if matches!(error.raw_os_error(), Some(32 | 33)) {
        return PlatformError::new(
            ErrorCode::Transient,
            format!(
                "{context} hit a Windows sharing/lock violation for {}: {error}",
                path.display()
            ),
        );
    }
    let code = match error.kind() {
        std::io::ErrorKind::PermissionDenied => ErrorCode::PlatformPermission,
        std::io::ErrorKind::WouldBlock => ErrorCode::Transient,
        _ => ErrorCode::Fatal,
    };
    PlatformError::new(
        code,
        format!("{context} failed for {}: {error}", path.display()),
    )
}

fn is_valid_absolute_path(path: &str, maximum_bytes: usize) -> bool {
    !path.is_empty()
        && path.len() <= maximum_bytes
        && !path.contains('\0')
        && Path::new(path).is_absolute()
}

fn normalize_image_path(path: &str) -> String {
    path.strip_prefix(r"\\?\")
        .unwrap_or(path)
        .replace('/', "\\")
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_process_identity_comparison_requires_all_fields() {
        let expected = ProcessIdentity {
            process_id: 41,
            start_time_100ns: 4100,
            executable_path: r"C:\Office\EXCEL.EXE".to_owned(),
        };
        let mut candidate = expected.clone();
        assert!(same_identity(&expected, &candidate));
        candidate.start_time_100ns = candidate.start_time_100ns.saturating_add(1);
        assert!(!same_identity(&expected, &candidate));
        candidate = expected.clone();
        candidate.executable_path = r"c:/office/excel.exe".to_owned();
        assert!(same_identity(&expected, &candidate));
    }

    #[test]
    fn test_process_identity_validation_rejects_incomplete_values() {
        for identity in [
            ProcessIdentity {
                process_id: 0,
                start_time_100ns: 1,
                executable_path: r"C:\helper.exe".to_owned(),
            },
            ProcessIdentity {
                process_id: 1,
                start_time_100ns: 0,
                executable_path: r"C:\helper.exe".to_owned(),
            },
            ProcessIdentity {
                process_id: 1,
                start_time_100ns: 1,
                executable_path: "helper.exe".to_owned(),
            },
        ] {
            assert!(matches!(
                identity.validate("helper"),
                Err(error) if error.code() == ErrorCode::ToolInvalidArgs
            ));
        }
    }

    #[test]
    fn test_recovery_io_error_maps_windows_sharing_codes_to_transient() {
        let path = Path::new(r"C:\work\journal.json");
        for code in [32, 33] {
            let error = std::io::Error::from_raw_os_error(code);
            assert_eq!(
                recovery_io_error("read recovery journal", path, &error).code(),
                ErrorCode::Transient
            );
        }
    }
}
