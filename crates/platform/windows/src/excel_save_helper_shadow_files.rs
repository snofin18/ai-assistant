//! Bounded filesystem helpers for the private save-helper shadow store.
//!
//! Responsibilities:
//! - validate and prepare the helper-explicit local shadow root;
//! - validate/canonicalize post-save workbook paths inside retried polling;
//! - perform bounded regular-file reads and create-new/sync shadow publication;
//! - map filesystem failures to path-free typed errors.
//!
//! Boundaries:
//! - no Excel/COM, receipt, journal, or production Tool surface.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::digest::{sha256_bytes_fingerprint, sha256_hex_bytes};

use super::MAX_SAVE_HELPER_SHADOW_BYTES;

const MAX_LOCAL_PATH_BYTES: usize = 32_768;
const MAX_REQUEST_ID_BYTES: usize = 64;
static NEXT_RESTORE_TEMP: AtomicU64 = AtomicU64::new(1);

pub(super) struct ShadowPublishFailure {
    pub(super) error: PlatformError,
    pub(super) file_created: bool,
}

pub(super) fn prepare_shadow_root(root: &Path) -> PlatformResult<PathBuf> {
    let requested_root = validate_local_absolute_path(root)?;
    let canonical_root = if requested_root.exists() {
        validate_existing_shadow_root(&requested_root)?
    } else {
        create_missing_shadow_root(&requested_root)?
    };
    require_directory(&canonical_root, "Excel save-helper shadow root")?;
    Ok(canonical_root)
}

fn validate_existing_shadow_root(root: &Path) -> PlatformResult<PathBuf> {
    let canonical = canonicalize_local_path(root)?;
    require_directory(&canonical, "Excel save-helper shadow root")?;
    require_empty_directory(&canonical)?;
    Ok(canonical)
}

fn create_missing_shadow_root(root: &Path) -> PlatformResult<PathBuf> {
    let parent = root.parent().ok_or_else(|| {
        invalid_arguments("Excel save-helper shadow root has no parent directory")
    })?;
    let canonical_parent = canonicalize_local_path(parent)?;
    require_directory(&canonical_parent, "Excel save-helper shadow parent")?;
    fs::create_dir(root)
        .map_err(|error| io_error("create Excel save-helper shadow root", &error))?;
    canonicalize_local_path(root)
}

fn require_directory(path: &Path, context: &str) -> PlatformResult<()> {
    if fs::metadata(path)
        .map_err(|error| io_error(context, &error))?
        .is_dir()
    {
        Ok(())
    } else {
        Err(invalid_arguments(format!("{context} must be a directory")))
    }
}

pub(super) fn validate_stable_workbook_path(path: &Path) -> PlatformResult<()> {
    validate_local_absolute_path(path)?;
    if !has_xlsx_extension(path) {
        return Err(invalid_arguments(
            "Excel workbook path must use the .xlsx extension",
        ));
    }
    Ok(())
}

pub(super) fn canonicalize_stable_workbook_path(path: &Path) -> PlatformResult<PathBuf> {
    let canonical = canonicalize_local_path(path)?;
    if !has_xlsx_extension(&canonical) {
        return Err(invalid_arguments(
            "canonical Excel workbook target must use the .xlsx extension",
        ));
    }
    let metadata = fs::metadata(&canonical)
        .map_err(|error| io_error("read Excel post-save workbook metadata", &error))?;
    if !metadata.is_file() {
        return Err(invalid_arguments(
            "Excel workbook path must identify a regular file",
        ));
    }
    Ok(canonical)
}

pub(super) fn read_workbook_bytes(path: &Path) -> PlatformResult<Vec<u8>> {
    let bytes = read_regular_file_bounded(path, "read Excel save-helper workbook")?;
    if bytes.is_empty() {
        return Err(invalid_arguments(
            "Excel save-helper workbook bytes must not be empty",
        ));
    }
    Ok(bytes)
}

pub(super) fn publish_shadow_file(path: &Path, bytes: &[u8]) -> Result<(), ShadowPublishFailure> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| ShadowPublishFailure {
            error: io_error("create Excel save-helper shadow", &error),
            file_created: false,
        })?;
    if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        return Err(ShadowPublishFailure {
            error: io_error("write and sync Excel save-helper shadow", &error),
            file_created: true,
        });
    }
    Ok(())
}

pub(super) fn read_shadow_digest(path: &Path) -> PlatformResult<String> {
    let bytes =
        read_regular_file_bounded(path, "read Excel save-helper shadow").map_err(|error| {
            PlatformError::new(
                ErrorCode::VerifyFailed,
                format!(
                    "Excel save-helper shadow readback failed: {}",
                    error.message()
                ),
            )
        })?;
    if bytes.is_empty() {
        return Err(PlatformError::new(
            ErrorCode::VerifyFailed,
            "Excel save-helper shadow readback was empty",
        ));
    }
    Ok(sha256_bytes_fingerprint(&bytes))
}

pub(super) fn remove_shadow_file(path: &Path) -> PlatformResult<()> {
    fs::remove_file(path).map_err(|error| io_error("remove Excel save-helper shadow", &error))
}

pub(super) fn validate_file_sha256(value: &str, context: &str) -> PlatformResult<()> {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return Err(invalid_arguments(format!(
            "{context} must use sha256:<64 lowercase hex>"
        )));
    };
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(invalid_arguments(format!(
            "{context} must use sha256:<64 lowercase hex>"
        )));
    }
    Ok(())
}

pub(super) fn restore_workbook_from_shadow(
    target: &Path,
    shadow_bytes: &[u8],
    expected_current_sha256: &str,
    expected_restored_sha256: &str,
) -> PlatformResult<()> {
    restore_workbook_from_shadow_with_hook(
        target,
        shadow_bytes,
        expected_current_sha256,
        expected_restored_sha256,
        |_| Ok(()),
    )
}

pub(super) fn restore_workbook_from_shadow_with_hook<Hook>(
    target: &Path,
    shadow_bytes: &[u8],
    expected_current_sha256: &str,
    expected_restored_sha256: &str,
    after_publish: Hook,
) -> PlatformResult<()>
where
    Hook: FnOnce(&Path) -> PlatformResult<()>,
{
    validate_file_sha256(
        expected_current_sha256,
        "Excel save-helper expected post-save file digest",
    )?;
    validate_file_sha256(
        expected_restored_sha256,
        "Excel save-helper expected restored file digest",
    )?;
    if sha256_bytes_fingerprint(shadow_bytes) != expected_restored_sha256 {
        return Err(PlatformError::new(
            ErrorCode::VerifyFailed,
            "Excel save-helper retained shadow digest changed before restore",
        ));
    }

    let temporary = restore_temporary_sibling(target, "restore-tmp")?;
    let backup = restore_temporary_sibling(target, "restore-backup")?;
    if let Err(error) = write_new_synced_file(&temporary, shadow_bytes) {
        let cleanup = cleanup_optional(&temporary);
        return Err(combine_cleanup_error(error, cleanup));
    }
    if let Err(error) = fs::rename(target, &backup) {
        let original = io_error("stage Excel save-helper restore target", &error);
        let cleanup = cleanup_optional(&temporary);
        return Err(combine_cleanup_error(original, cleanup));
    }
    if let Err(error) = verify_file_digest(&backup, expected_current_sha256, "restore backup") {
        let rollback = restore_backup_without_replacing(target, &backup);
        let cleanup = cleanup_optional(&temporary);
        return Err(combine_rollback_error(error, &rollback, &cleanup));
    }
    if let Err(error) = fs::hard_link(&temporary, target) {
        let original = io_error("publish Excel save-helper restored workbook", &error);
        let rollback = restore_backup_without_replacing(target, &backup);
        let cleanup = cleanup_optional(&temporary);
        return Err(combine_rollback_error(original, &rollback, &cleanup));
    }
    if let Err(error) = fs::remove_file(&temporary) {
        let original = io_error("remove Excel save-helper restore temporary", &error);
        let rollback =
            remove_owned_target_and_restore_backup(target, &backup, expected_restored_sha256);
        let cleanup = cleanup_optional(&temporary);
        return Err(combine_rollback_error(original, &rollback, &cleanup));
    }
    if let Err(error) = after_publish(target) {
        let rollback =
            remove_owned_target_and_restore_backup(target, &backup, expected_restored_sha256);
        return Err(combine_rollback_error(error, &rollback, &Ok(())));
    }
    if let Err(error) = sync_and_verify_restored_target(target, expected_restored_sha256) {
        let rollback =
            remove_owned_target_and_restore_backup(target, &backup, expected_restored_sha256);
        return Err(combine_rollback_error(error, &rollback, &Ok(())));
    }
    fs::remove_file(&backup)
        .map_err(|error| io_error("remove Excel save-helper restore backup", &error))
}

fn restore_temporary_sibling(destination: &Path, suffix: &str) -> PlatformResult<PathBuf> {
    let parent = destination.parent().ok_or_else(|| {
        invalid_arguments("Excel save-helper restore target has no parent directory")
    })?;
    let file_name = destination
        .file_name()
        .ok_or_else(|| invalid_arguments("Excel save-helper restore target has no file name"))?;
    let sequence = NEXT_RESTORE_TEMP.fetch_add(1, Ordering::Relaxed);
    Ok(parent.join(format!(
        ".{}.{}.{}.{suffix}",
        file_name.to_string_lossy(),
        std::process::id(),
        sequence
    )))
}

fn write_new_synced_file(path: &Path, bytes: &[u8]) -> PlatformResult<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| io_error("create Excel save-helper restore temporary", &error))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| io_error("write and sync Excel save-helper restore temporary", &error))
}

fn verify_file_digest(path: &Path, expected: &str, context: &str) -> PlatformResult<()> {
    let bytes = read_regular_file_bounded(path, context)?;
    if sha256_bytes_fingerprint(&bytes) != expected {
        return Err(PlatformError::new(
            ErrorCode::VerifyFailed,
            format!("{context} digest does not match the expected save-helper evidence"),
        ));
    }
    Ok(())
}

fn sync_and_verify_restored_target(target: &Path, expected: &str) -> PlatformResult<()> {
    OpenOptions::new()
        .write(true)
        .open(target)
        .and_then(|file| file.sync_all())
        .map_err(|error| io_error("sync Excel save-helper restored workbook", &error))?;
    verify_file_digest(target, expected, "restored Excel save-helper workbook")
}

fn restore_backup_without_replacing(target: &Path, backup: &Path) -> PlatformResult<()> {
    match fs::hard_link(backup, target) {
        Ok(()) => fs::remove_file(backup)
            .map_err(|error| io_error("remove Excel save-helper restored backup", &error)),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(PlatformError::new(
            ErrorCode::UserInteraction,
            "Excel save-helper restore target reappeared; backup retained",
        )),
        Err(_) => super::rollback::restore_backup_by_copy(target, backup),
    }
}
fn remove_owned_target_and_restore_backup(
    target: &Path,
    backup: &Path,
    expected_owned_sha256: &str,
) -> PlatformResult<()> {
    let current_bytes = read_regular_file_bounded(target, "verify Excel save-helper publish")?;
    if sha256_bytes_fingerprint(&current_bytes) != expected_owned_sha256 {
        return Err(PlatformError::new(
            ErrorCode::VerifyFailed,
            "Excel save-helper published target changed; drift and backup retained",
        ));
    }
    match fs::remove_file(target) {
        Ok(()) => {}
        Err(error) => {
            return Err(io_error(
                "remove failed Excel save-helper restored target",
                &error,
            ));
        }
    }
    restore_backup_without_replacing(target, backup)
}
fn cleanup_optional(path: &Path) -> PlatformResult<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_error(
            "remove Excel save-helper restore temporary",
            &error,
        )),
    }
}
fn combine_cleanup_error(original: PlatformError, cleanup: PlatformResult<()>) -> PlatformError {
    match cleanup {
        Ok(()) => original,
        Err(error) => PlatformError::new(
            ErrorCode::Fatal,
            format!("{original}; temporary cleanup failed: {error}"),
        ),
    }
}

fn combine_rollback_error(
    original: PlatformError,
    rollback: &PlatformResult<()>,
    cleanup: &PlatformResult<()>,
) -> PlatformError {
    if rollback.is_ok() && cleanup.is_ok() {
        return original;
    }
    if let Err(error) = rollback
        && error.code() == ErrorCode::VerifyFailed
    {
        return PlatformError::new(
            ErrorCode::VerifyFailed,
            format!("{original}; published target changed: {error}"),
        );
    }
    PlatformError::new(
        ErrorCode::Fatal,
        format!(
            "{original}; backup restore: {}; temporary cleanup: {}",
            result_text(rollback),
            result_text(cleanup)
        ),
    )
}

fn result_text(result: &PlatformResult<()>) -> String {
    match result {
        Ok(()) => "ok".to_owned(),
        Err(error) => error.to_string(),
    }
}

pub(super) fn read_regular_file_bounded(path: &Path, context: &str) -> PlatformResult<Vec<u8>> {
    let file = File::open(path).map_err(|error| io_error(context, &error))?;
    let metadata = file
        .metadata()
        .map_err(|error| io_error(&format!("{context} metadata"), &error))?;
    if !metadata.is_file() {
        return Err(invalid_arguments(format!(
            "{context} target must be a regular file"
        )));
    }
    let length = usize::try_from(metadata.len()).map_err(|_| {
        PlatformError::new(
            ErrorCode::UserInteraction,
            format!("{context} size does not fit the platform address space"),
        )
    })?;
    if length > MAX_SAVE_HELPER_SHADOW_BYTES {
        return Err(PlatformError::new(
            ErrorCode::UserInteraction,
            format!("{context} exceeds the 32 MiB save-helper shadow bound"),
        ));
    }
    let limit = u64::try_from(MAX_SAVE_HELPER_SHADOW_BYTES)
        .map_err(|_| PlatformError::new(ErrorCode::Fatal, "shadow byte bound overflowed"))?
        .checked_add(1)
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "shadow read limit overflowed"))?;
    let mut bytes = Vec::with_capacity(length);
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|error| io_error(context, &error))?;
    if bytes.len() > MAX_SAVE_HELPER_SHADOW_BYTES {
        return Err(PlatformError::new(
            ErrorCode::UserInteraction,
            format!("{context} grew beyond the 32 MiB save-helper shadow bound"),
        ));
    }
    Ok(bytes)
}

fn validate_local_absolute_path(path: &Path) -> PlatformResult<PathBuf> {
    if path.as_os_str().is_empty() || !path.is_absolute() {
        return Err(invalid_arguments(
            "Excel save-helper local path must be absolute",
        ));
    }
    let text = path.to_string_lossy();
    if text.len() > MAX_LOCAL_PATH_BYTES
        || text.contains("://")
        || text.starts_with(r"\\")
        || text.starts_with("//")
        || text.chars().any(char::is_control)
    {
        return Err(invalid_arguments(
            "Excel save-helper local path must be local and non-device",
        ));
    }
    for component in path.components() {
        match component {
            Component::CurDir | Component::ParentDir => {
                return Err(invalid_arguments(
                    "Excel save-helper local path must not contain dot components",
                ));
            }
            Component::Prefix(prefix) => {
                let prefix_text = prefix.as_os_str().to_string_lossy();
                if prefix_text.starts_with(r"\\") || prefix_text.eq_ignore_ascii_case("UNC") {
                    return Err(invalid_arguments(
                        "Excel save-helper local path must not use a UNC prefix",
                    ));
                }
            }
            Component::RootDir | Component::Normal(_) => {}
        }
    }
    Ok(path.to_path_buf())
}

fn canonicalize_local_path(path: &Path) -> PlatformResult<PathBuf> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| io_error("canonicalize Excel save-helper path", &error))?;
    let text = canonical.to_string_lossy();
    let normalized = text.strip_prefix(r"\\?\").map_or_else(
        || canonical.clone(),
        |remainder| {
            remainder.strip_prefix(r"UNC\").map_or_else(
                || PathBuf::from(remainder),
                |unc| PathBuf::from(format!(r"\\{unc}")),
            )
        },
    );
    let normalized = validate_local_absolute_path(&normalized)?;
    #[cfg(windows)]
    crate::excel_process::ensure_local_drive(&normalized)?;
    Ok(normalized)
}

fn require_empty_directory(directory: &Path) -> PlatformResult<()> {
    let mut entries = fs::read_dir(directory)
        .map_err(|error| io_error("read Excel save-helper shadow root", &error))?;
    match entries.next() {
        None => Ok(()),
        Some(Ok(_entry)) => Err(invalid_arguments(
            "existing Excel save-helper shadow root must be empty",
        )),
        Some(Err(error)) => Err(io_error("read Excel save-helper shadow root entry", &error)),
    }
}

pub(super) fn validate_request_id(request_id: &str) -> PlatformResult<()> {
    if request_id.is_empty()
        || request_id.len() > MAX_REQUEST_ID_BYTES
        || !request_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(invalid_arguments(
            "Excel save-helper request id is empty, too long, or contains invalid bytes",
        ));
    }
    Ok(())
}

pub(super) fn validate_shadow_id(shadow_id: &str) -> PlatformResult<()> {
    if shadow_id.len() != 64
        || !shadow_id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(invalid_arguments(
            "Excel save-helper shadow id must be 64 lowercase hex characters",
        ));
    }
    Ok(())
}

pub(super) fn derive_shadow_id(
    request_id: &str,
    canonical_workbook: &Path,
    pre_file_sha256: &str,
) -> PlatformResult<String> {
    let mut material = Vec::with_capacity(
        request_id.len() + canonical_workbook.as_os_str().len() + pre_file_sha256.len() + 64,
    );
    material.extend_from_slice(b"excel-save-helper-shadow/v1\0");
    append_len_prefixed(&mut material, request_id.as_bytes())?;
    append_len_prefixed(
        &mut material,
        canonical_workbook.as_os_str().as_encoded_bytes(),
    )?;
    material.extend_from_slice(pre_file_sha256.as_bytes());
    Ok(sha256_hex_bytes(&material))
}

fn append_len_prefixed(output: &mut Vec<u8>, bytes: &[u8]) -> PlatformResult<()> {
    let length = u64::try_from(bytes.len()).map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "shadow id material length overflowed")
    })?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(bytes);
    Ok(())
}

pub(super) fn same_local_path(left: &Path, right: &Path) -> bool {
    #[cfg(windows)]
    {
        left.to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        left == right
    }
}

pub(super) fn invalid_arguments(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}

fn has_xlsx_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx"))
}

pub(super) fn io_error(context: &str, error: &io::Error) -> PlatformError {
    let code = if is_transient_sharing_error(error) {
        ErrorCode::Transient
    } else {
        match error.kind() {
            io::ErrorKind::NotFound => ErrorCode::TargetNotFound,
            io::ErrorKind::PermissionDenied => ErrorCode::PlatformPermission,
            io::ErrorKind::AlreadyExists => ErrorCode::UserInteraction,
            io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock => ErrorCode::Transient,
            _ => ErrorCode::Fatal,
        }
    };
    PlatformError::new(code, format!("{context}: {error}"))
}

#[cfg(windows)]
fn is_transient_sharing_error(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(32 | 33))
}

#[cfg(not(windows))]
const fn is_transient_sharing_error(_error: &io::Error) -> bool {
    false
}
