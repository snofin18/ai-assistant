//! Bounded local workbook path validation and SHA-256 observation.
//!
//! Boundaries: filesystem reads are limited to one explicit `.xlsx` of at most 32 MiB;
//! no workbook parsing, shadow creation, restore, Excel, COM, or process access occurs here.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use assistant_platform_api::Fingerprint;
use assistant_protocol::ErrorCode;
use assistant_storage::BlobId;
use assistant_undo::ContentDigest;

use super::model::{
    ExcelT22Error, MAX_WORKBOOK_BYTES, MAX_WORKBOOK_PATH_BYTES, fatal, invalid_arguments,
};

pub struct ValidatedWorkbookFile {
    pub canonical_path: PathBuf,
    pub file_digest: ContentDigest,
    pub fingerprint: Fingerprint,
}

pub fn validate_workbook_file(workbook_path: &str) -> Result<ValidatedWorkbookFile, ExcelT22Error> {
    let requested = validate_workbook_path_text(workbook_path)?;
    validate_no_reparse_chain(&requested, "workbook_path")?;
    let metadata = fs::symlink_metadata(&requested)
        .map_err(|error| map_workbook_io_error("read workbook metadata", &requested, &error))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid_arguments(
            "workbook_path must name one regular non-reparse file",
        ));
    }
    if metadata.len() == 0 || metadata.len() > MAX_WORKBOOK_BYTES {
        return Err(invalid_arguments(format!(
            "workbook size must be within 1..={MAX_WORKBOOK_BYTES} bytes"
        )));
    }
    let canonical = fs::canonicalize(&requested)
        .map_err(|error| map_workbook_io_error("canonicalize workbook", &requested, &error))?;
    let canonical = strip_verbatim_drive_prefix(&canonical)?;
    if !paths_match(&requested, &canonical) {
        return Err(invalid_arguments(
            "workbook_path must already be canonical and non-reparse",
        ));
    }
    let canonical_metadata = fs::symlink_metadata(&canonical).map_err(|error| {
        map_workbook_io_error("read canonical workbook metadata", &canonical, &error)
    })?;
    if canonical_metadata.file_type().is_symlink()
        || !canonical_metadata.is_file()
        || canonical_metadata.len() != metadata.len()
    {
        return Err(invalid_arguments(
            "canonical workbook target changed during validation",
        ));
    }
    let digest = read_and_hash_file(&canonical, canonical_metadata.len())?;
    let fingerprint = fingerprint_for_digest(&digest)?;
    Ok(ValidatedWorkbookFile {
        canonical_path: canonical,
        file_digest: digest,
        fingerprint,
    })
}

pub fn hash_existing_workbook(path: &Path) -> Result<ContentDigest, ExcelT22Error> {
    validate_no_reparse_chain(path, "bound workbook")?;
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| map_workbook_io_error("read workbook metadata", path, &error))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid_arguments(
            "bound workbook must remain one regular non-reparse file",
        ));
    }
    if metadata.len() == 0 || metadata.len() > MAX_WORKBOOK_BYTES {
        return Err(invalid_arguments(format!(
            "workbook size must remain within 1..={MAX_WORKBOOK_BYTES} bytes"
        )));
    }
    read_and_hash_file(path, metadata.len())
}

pub fn fingerprint_for_digest(digest: &ContentDigest) -> Result<Fingerprint, ExcelT22Error> {
    Fingerprint::parse(format!("{}{}", Fingerprint::PREFIX, digest.as_str()))
        .map_err(|error| fatal(format!("workbook file fingerprint is invalid: {error}")))
}

pub fn content_digest_from_fingerprint(
    fingerprint: &Fingerprint,
) -> Result<ContentDigest, ExcelT22Error> {
    ContentDigest::parse(fingerprint.digest())
        .map_err(|error| fatal(format!("receipt file digest is invalid: {error}")))
}

fn validate_workbook_path_text(workbook_path: &str) -> Result<PathBuf, ExcelT22Error> {
    if workbook_path.is_empty()
        || workbook_path.len() > MAX_WORKBOOK_PATH_BYTES
        || workbook_path.chars().any(char::is_control)
        || workbook_path.contains("://")
    {
        return Err(invalid_arguments(
            "workbook_path must be 1..=32768 bytes without control characters or URLs",
        ));
    }
    let stripped = strip_verbatim_text_prefix(workbook_path)?;
    if stripped.starts_with("\\\\") || stripped.starts_with("//") {
        return Err(invalid_arguments(
            "workbook_path must not be a UNC or network path",
        ));
    }
    let path = PathBuf::from(&stripped);
    if !path.is_absolute() {
        return Err(invalid_arguments(
            "workbook_path must be a local absolute path",
        ));
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let has_drive = matches!(
            path.components().next(),
            Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_))
        );
        if !has_drive || stripped.contains('/') {
            return Err(invalid_arguments(
                "workbook_path must use one local drive letter and backslash separators",
            ));
        }
    }
    if path.components().any(|component| {
        matches!(
            component,
            std::path::Component::ParentDir | std::path::Component::CurDir
        )
    }) {
        return Err(invalid_arguments(
            "workbook_path must not contain `.` or `..` segments",
        ));
    }
    let is_xlsx = path
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx"));
    if !is_xlsx {
        return Err(invalid_arguments("workbook_path must end with .xlsx"));
    }
    Ok(path)
}

fn strip_verbatim_text_prefix(input: &str) -> Result<String, ExcelT22Error> {
    let Some(remainder) = input.strip_prefix(r"\\?\") else {
        return Ok(input.to_owned());
    };
    let bytes = remainder.as_bytes();
    if bytes.get(1) != Some(&b':') || bytes.get(2) != Some(&b'\\') {
        return Err(invalid_arguments(
            "verbatim workbook paths must use a local drive prefix",
        ));
    }
    Ok(remainder.to_owned())
}

fn strip_verbatim_drive_prefix(path: &Path) -> Result<PathBuf, ExcelT22Error> {
    let Some(text) = path.to_str() else {
        return Err(invalid_arguments("workbook_path must be UTF-8"));
    };
    strip_verbatim_text_prefix(text).map(PathBuf::from)
}

fn paths_match(requested: &Path, canonical: &Path) -> bool {
    #[cfg(windows)]
    {
        normalize_windows_path(requested) == normalize_windows_path(canonical)
    }
    #[cfg(not(windows))]
    {
        requested == canonical
    }
}

fn validate_no_reparse_chain(path: &Path, context: &str) -> Result<(), ExcelT22Error> {
    #[cfg(windows)]
    {
        for ancestor in path
            .ancestors()
            .filter(|candidate| !candidate.as_os_str().is_empty())
        {
            let metadata = fs::symlink_metadata(ancestor).map_err(|error| {
                map_workbook_io_error("read workbook ancestor metadata", ancestor, &error)
            })?;
            if metadata.file_type().is_symlink() || metadata_is_reparse(&metadata) {
                return Err(invalid_arguments(format!(
                    "{context} must not contain symlink or reparse-point components"
                )));
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| map_workbook_io_error("read workbook metadata", path, &error))?;
        if metadata.file_type().is_symlink() {
            return Err(invalid_arguments(format!(
                "{context} must not be a symlink"
            )));
        }
        Ok(())
    }
}

#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

#[cfg(windows)]
fn metadata_is_reparse(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    attributes_have_reparse_point(metadata.file_attributes())
}

#[cfg(windows)]
pub(super) const fn attributes_have_reparse_point(attributes: u32) -> bool {
    attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(windows)]
fn normalize_windows_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .to_lowercase()
        .trim_end_matches('\\')
        .to_owned()
}

fn read_and_hash_file(path: &Path, metadata_len: u64) -> Result<ContentDigest, ExcelT22Error> {
    let file =
        File::open(path).map_err(|error| map_workbook_io_error("open workbook", path, &error))?;
    let capacity = usize::try_from(metadata_len)
        .map_err(|_| fatal("workbook size does not fit memory capacity"))?;
    let mut bytes = Vec::with_capacity(capacity);
    file.take(MAX_WORKBOOK_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| map_workbook_io_error("read workbook bytes", path, &error))?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_WORKBOOK_BYTES {
        return Err(invalid_arguments(
            "workbook content exceeded its validation bound",
        ));
    }
    let blob_id = BlobId::of_content(&bytes);
    ContentDigest::parse(blob_id.as_str())
        .map_err(|error| fatal(format!("workbook content digest is invalid: {error}")))
}

fn map_workbook_io_error(context: &str, path: &Path, error: &io::Error) -> ExcelT22Error {
    let code = match error.kind() {
        io::ErrorKind::NotFound => ErrorCode::TargetNotFound,
        io::ErrorKind::PermissionDenied => ErrorCode::PlatformPermission,
        _ => ErrorCode::Fatal,
    };
    ExcelT22Error::new(
        code,
        format!("{context} failed for `{}`: {error}", path.display()),
    )
}
