//! Explicit production configuration and path validation for the Host helper client.
//!
//! Responsibilities:
//! - validate helper/host PE images, local journal/shadow roots, and timeout bounds;
//! - reject reparse points, repository-resident roots, and overlapping root trees;
//! - expose normalized overlap helpers for workbook binding checks.
//!
//! Boundaries:
//! - no process launch, IPC, helper invocation, or workbook open;
//! - no PATH lookup, default roots, or test-temp fallback.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

const MIN_TIMEOUT_MS: u64 = 100;
const MAX_TIMEOUT_MS: u64 = 30_000;
const MAX_ROOT_BYTES: usize = 1_024;
const MAX_EXECUTABLE_BYTES: usize = 32_768;
/// Maximum UTF-8 byte length accepted for one canonical workbook path.
pub const MAX_WORKBOOK_PATH_BYTES: usize = 32_768;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

/// Explicit production configuration for one Excel save-helper client.
///
/// Paths are canonical local paths. Journal and shadow roots must already exist,
/// be non-reparse directories outside the source repository, and not overlap.
#[derive(Debug, Clone)]
pub struct ExcelSaveHelperConfig {
    helper_executable: PathBuf,
    host_image: PathBuf,
    journal_root: PathBuf,
    shadow_root: PathBuf,
    timeout: Duration,
}

impl ExcelSaveHelperConfig {
    /// Construct and validate the explicit helper client configuration.
    ///
    /// # Errors
    /// Returns `ToolInvalidArgs` for non-canonical, local-drive, PE, overlap,
    /// reparse, repository-location, or timeout violations; returns
    /// `CapabilityMissing` when an explicitly configured executable or root is
    /// absent; and maps access denied to `PlatformPermission`.
    pub fn new(
        helper_executable: &Path,
        host_image: &Path,
        journal_root: &Path,
        shadow_root: &Path,
        timeout: Duration,
    ) -> PlatformResult<Self> {
        validate_timeout(timeout)?;
        let helper_executable = validate_local_pe_file(helper_executable, "helper executable")?;
        let host_image = validate_local_pe_file(host_image, "host image")?;
        let (journal_root, shadow_root) =
            validate_explicit_helper_roots(journal_root, shadow_root)?;
        Ok(Self {
            helper_executable,
            host_image,
            journal_root,
            shadow_root,
            timeout,
        })
    }

    /// Return the canonical helper executable path.
    #[must_use]
    pub fn helper_executable(&self) -> &Path {
        &self.helper_executable
    }

    /// Return the canonical Host image allowed by the helper peer check.
    #[must_use]
    pub fn host_image(&self) -> &Path {
        &self.host_image
    }

    /// Return the canonical journal root.
    #[must_use]
    pub fn journal_root(&self) -> &Path {
        &self.journal_root
    }

    /// Return the canonical shadow root.
    #[must_use]
    pub fn shadow_root(&self) -> &Path {
        &self.shadow_root
    }

    /// Return the validated launch/session timeout.
    #[must_use]
    pub const fn timeout(&self) -> Duration {
        self.timeout
    }
}

/// Validate the explicit journal and shadow roots shared by Helper and recovery.
///
/// Both roots must already be canonical, existing, local, non-reparse
/// directories outside the source repository and disjoint from one another.
///
/// # Errors
///
/// Returns `ToolInvalidArgs` for noncanonical, overlapping, reparse, or
/// repository-resident paths, `CapabilityMissing` when either root is absent,
/// and `PlatformPermission` when access is denied.
pub fn validate_explicit_helper_roots(
    journal_root: &Path,
    shadow_root: &Path,
) -> PlatformResult<(PathBuf, PathBuf)> {
    let journal_root = validate_local_directory(journal_root, "journal root")?;
    let shadow_root = validate_local_directory(shadow_root, "shadow root")?;
    if paths_overlap(&journal_root, &shadow_root) {
        return Err(invalid_config(
            "Excel helper journal and shadow roots must not overlap",
        ));
    }
    let repository_root = repository_root_key();
    for root in [&journal_root, &shadow_root] {
        if repository_root
            .as_deref()
            .is_some_and(|repository| paths_overlap_keys(&normalize_path_key(root), repository))
        {
            return Err(invalid_config(
                "Excel helper journal and shadow roots must be outside the repository",
            ));
        }
    }
    Ok((journal_root, shadow_root))
}

/// Validate that one helper launch/session timeout is within 100..=30000 ms.
///
/// This function is pure and idempotent. It returns `ToolInvalidArgs` when the
/// timeout is outside the fixed contract bound.
pub fn validate_timeout(timeout: Duration) -> PlatformResult<()> {
    let timeout_ms = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);
    if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            "Excel save-helper timeout must be 100..=30000 ms",
        ));
    }
    Ok(())
}

fn validate_local_pe_file(path: &Path, context: &str) -> PlatformResult<PathBuf> {
    let input = normalize_local_input_path(path, MAX_EXECUTABLE_BYTES, context)?;
    reject_reparse_components(&input, context)?;
    let metadata =
        fs::symlink_metadata(&input).map_err(|error| map_path_error(context, &input, &error))?;
    if metadata_is_reparse(&metadata) || !metadata.is_file() {
        return Err(invalid_config(format!(
            "{context} must be a regular non-reparse file"
        )));
    }
    let canonical = canonicalize_local_path(&input, context)?;
    let mut file =
        File::open(&canonical).map_err(|error| map_path_error(context, &canonical, &error))?;
    if !is_pe_file(&mut file, metadata.len())
        .map_err(|error| map_path_error(context, &canonical, &error))?
    {
        return Err(invalid_config(format!(
            "{context} is not a real PE executable image"
        )));
    }
    Ok(canonical)
}

fn validate_local_directory(path: &Path, context: &str) -> PlatformResult<PathBuf> {
    let input = normalize_local_input_path(path, MAX_ROOT_BYTES, context)?;
    if input.parent().is_none() {
        return Err(invalid_config(format!(
            "{context} must not be a drive root"
        )));
    }
    reject_reparse_components(&input, context)?;
    let metadata =
        fs::symlink_metadata(&input).map_err(|error| map_path_error(context, &input, &error))?;
    if metadata_is_reparse(&metadata) || !metadata.is_dir() {
        return Err(invalid_config(format!(
            "{context} must be an existing non-reparse directory"
        )));
    }
    let canonical = canonicalize_local_path(&input, context)?;
    let canonical_metadata = fs::symlink_metadata(&canonical)
        .map_err(|error| map_path_error(context, &canonical, &error))?;
    if metadata_is_reparse(&canonical_metadata) || !canonical_metadata.is_dir() {
        return Err(invalid_config(format!(
            "{context} canonical target must be a non-reparse directory"
        )));
    }
    Ok(canonical)
}

fn normalize_local_input_path(
    path: &Path,
    maximum_bytes: usize,
    context: &str,
) -> PlatformResult<PathBuf> {
    let text = path
        .to_str()
        .ok_or_else(|| invalid_config(format!("{context} path is not UTF-8")))?;
    let stripped = if let Some(remainder) = text.strip_prefix(r"\\?\") {
        let bytes = remainder.as_bytes();
        if bytes.get(1) != Some(&b':') || bytes.get(2) != Some(&b'\\') {
            return Err(invalid_config(format!(
                "{context} must be a local absolute path"
            )));
        }
        PathBuf::from(remainder)
    } else {
        path.to_path_buf()
    };
    let stripped_text = stripped
        .to_str()
        .ok_or_else(|| invalid_config(format!("{context} path is not UTF-8")))?;
    let local_drive = matches!(
        stripped.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_))
    );
    let ambiguous_segment = stripped_text.split('\\').any(|segment| {
        segment.is_empty()
            || segment == "."
            || segment == ".."
            || segment.ends_with('.')
            || segment.ends_with(' ')
    });
    if stripped_text.is_empty()
        || stripped_text.len() > maximum_bytes
        || stripped_text.chars().any(char::is_control)
        || stripped_text.contains('/')
        || stripped_text.contains("://")
        || !stripped.is_absolute()
        || !local_drive
        || ambiguous_segment
    {
        return Err(invalid_config(format!(
            "{context} must be a bounded canonical local absolute path"
        )));
    }
    Ok(stripped)
}

fn canonicalize_local_path(path: &Path, context: &str) -> PlatformResult<PathBuf> {
    let canonical =
        fs::canonicalize(path).map_err(|error| map_path_error(context, path, &error))?;
    let canonical = strip_verbatim_canonical(&canonical, context)?;
    crate::excel_process::ensure_local_drive(&canonical)?;
    reject_reparse_components(&canonical, context)?;
    if normalize_path_key(&canonical) != normalize_path_key(path) {
        return Err(invalid_config(format!(
            "{context} must already be canonical"
        )));
    }
    Ok(canonical)
}

fn strip_verbatim_canonical(path: &Path, context: &str) -> PlatformResult<PathBuf> {
    let text = path
        .to_str()
        .ok_or_else(|| invalid_config(format!("{context} canonical path is not UTF-8")))?;
    if let Some(remainder) = text.strip_prefix(r"\\?\") {
        let bytes = remainder.as_bytes();
        if bytes.get(1) != Some(&b':') || bytes.get(2) != Some(&b'\\') {
            return Err(invalid_config(format!(
                "{context} canonical target must remain a local drive path"
            )));
        }
        return Ok(PathBuf::from(remainder));
    }
    if text.starts_with(r"\\") || text.starts_with("//") {
        return Err(invalid_config(format!(
            "{context} must be a local drive path"
        )));
    }
    Ok(path.to_path_buf())
}

fn reject_reparse_components(path: &Path, context: &str) -> PlatformResult<()> {
    for ancestor in path.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(metadata) if metadata_is_reparse(&metadata) => {
                return Err(invalid_config(format!(
                    "{context} path contains a reparse point"
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(map_path_error(context, ancestor, &error)),
        }
    }
    Ok(())
}

fn metadata_is_reparse(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn is_pe_file(file: &mut File, file_length: u64) -> std::io::Result<bool> {
    if file_length < 64 {
        return Ok(false);
    }
    let mut dos_header = [0_u8; 64];
    file.read_exact(&mut dos_header)?;
    if dos_header.get(0..2) != Some(b"MZ".as_slice()) {
        return Ok(false);
    }
    let Some(offset_bytes) = dos_header
        .get(60..64)
        .and_then(|slice| <[u8; 4]>::try_from(slice).ok())
    else {
        return Ok(false);
    };
    let pe_offset = u32::from_le_bytes(offset_bytes);
    if pe_offset < 64 || u64::from(pe_offset).saturating_add(4) > file_length {
        return Ok(false);
    }
    file.seek(SeekFrom::Start(u64::from(pe_offset)))?;
    let mut signature = [0_u8; 4];
    file.read_exact(&mut signature)?;
    Ok(signature == *b"PE\0\0")
}

fn map_path_error(context: &str, path: &Path, error: &std::io::Error) -> PlatformError {
    let code = match error.kind() {
        std::io::ErrorKind::NotFound => ErrorCode::CapabilityMissing,
        std::io::ErrorKind::PermissionDenied => ErrorCode::PlatformPermission,
        _ => ErrorCode::Fatal,
    };
    PlatformError::new(
        code,
        format!("{context} failed for {}: {error}", path.display()),
    )
}

fn repository_root_key() -> Option<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.ancestors().nth(3)?;
    let canonical = fs::canonicalize(root).map_or_else(
        |_| root.to_path_buf(),
        |path| strip_verbatim_canonical(&path, "repository root").unwrap_or(path),
    );
    Some(normalize_path_key(&canonical))
}

/// Return whether two normalized local paths are equal or one contains the other.
///
/// This function is pure and idempotent; it performs lexical comparison after
/// canonical-path normalization and does not touch the filesystem.
pub fn paths_overlap(first: &Path, second: &Path) -> bool {
    paths_overlap_keys(&normalize_path_key(first), &normalize_path_key(second))
}

fn paths_overlap_keys(first: &str, second: &str) -> bool {
    first == second || is_path_descendant(first, second) || is_path_descendant(second, first)
}

/// Normalize a local path for case-insensitive overlap comparisons.
///
/// This function is pure and idempotent; it strips the verbatim prefix,
/// normalizes separators and case, and removes a trailing separator.
pub fn normalize_path_key(path: &Path) -> String {
    let text = path.to_string_lossy();
    let stripped = text.strip_prefix(r"\\?\").unwrap_or(&text);
    stripped
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn is_path_descendant(candidate: &str, root: &str) -> bool {
    candidate.len() > root.len()
        && candidate.starts_with(root)
        && candidate.as_bytes().get(root.len()) == Some(&b'\\')
}

fn invalid_config(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}
