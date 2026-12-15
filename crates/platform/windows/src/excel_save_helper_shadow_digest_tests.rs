//! Real-file tests for stable post-save workbook digest polling.
//!
//! Synthetic `.xlsx` bytes stand in for workbooks; no Excel or COM object is started.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformResult};

use super::*;
use crate::digest::sha256_fingerprint;

type TestResult<T = ()> = Result<T, String>;

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);

macro_rules! require_error {
    ($expression:expr, $context:expr) => {
        match $expression {
            Ok(_) => return Err(format!("{}: unexpectedly succeeded", $context)),
            Err(error) => error,
        }
    };
}

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn create(label: &str) -> TestResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "assistant-task457-digest-{label}-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path)
            .map_err(|error| format!("create test root {}: {error}", path.display()))?;
        Ok(Self { path })
    }

    fn workbook_path(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.path).is_err() && !std::thread::panicking() {
            // Best-effort cleanup after the test has already produced its result.
        }
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> TestResult {
    fs::write(path, bytes).map_err(|error| format!("write {}: {error}", path.display()))
}

fn platform<T>(result: PlatformResult<T>) -> TestResult<T> {
    result.map_err(|error| error.to_string())
}

#[test]
fn test_stable_workbook_digest_reads_real_file_and_validates_timeout() -> TestResult {
    let root = TestRoot::create("stable-file")?;
    let workbook = root.workbook_path("stable.xlsx");
    write_file(&workbook, b"stable-workbook-bytes")?;
    let digest = platform(read_stable_workbook_file_sha256(
        &workbook,
        Duration::from_millis(500),
    ))?;
    assert_eq!(digest, sha256_fingerprint("stable-workbook-bytes"));

    let zero = require_error!(
        read_stable_workbook_file_sha256(&workbook, Duration::ZERO),
        "zero timeout"
    );
    assert_eq!(zero.code(), ErrorCode::ToolInvalidArgs);
    let over = require_error!(
        read_stable_workbook_file_sha256(
            &workbook,
            MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT + Duration::from_nanos(1),
        ),
        "over timeout"
    );
    assert_eq!(over.code(), ErrorCode::ToolInvalidArgs);
    let missing = require_error!(
        read_stable_workbook_file_sha256(
            &root.workbook_path("missing.xlsx"),
            Duration::from_millis(75),
        ),
        "missing stable workbook"
    );
    assert_eq!(missing.code(), ErrorCode::TargetUnresponsive);
    let relative = require_error!(
        read_stable_workbook_file_sha256(Path::new("relative.xlsx"), Duration::from_millis(75)),
        "relative stable workbook"
    );
    assert_eq!(relative.code(), ErrorCode::ToolInvalidArgs);
    let wrong_extension = root.workbook_path("book.xls");
    write_file(&wrong_extension, b"wrong extension")?;
    let extension = require_error!(
        read_stable_workbook_file_sha256(&wrong_extension, Duration::from_millis(75)),
        "wrong extension stable workbook"
    );
    assert_eq!(extension.code(), ErrorCode::ToolInvalidArgs);
    Ok(())
}

#[test]
fn test_stable_workbook_digest_retries_entry_time_missing_file() -> TestResult {
    let root = TestRoot::create("stable-entry-retry")?;
    let workbook = root.workbook_path("late.xlsx");
    let writer_path = workbook.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        fs::write(&writer_path, b"late-workbook")
    });
    let result = read_stable_workbook_file_sha256(&workbook, Duration::from_millis(2_000));
    let write_result = writer
        .join()
        .map_err(|_| "late workbook writer thread panicked".to_owned())?
        .map_err(|error| format!("write late workbook: {error}"));
    write_result?;
    assert_eq!(platform(result)?, sha256_fingerprint("late-workbook"));
    Ok(())
}

#[cfg(windows)]
#[test]
fn test_stable_workbook_digest_accepts_windows_forward_slash_path() -> TestResult {
    let root = TestRoot::create("stable-forward-slash")?;
    let workbook = root.workbook_path("forward.xlsx");
    write_file(&workbook, b"forward-slash-workbook")?;
    let forward_slash = workbook.to_string_lossy().replace('\\', "/");
    let digest = platform(read_stable_workbook_file_sha256(
        Path::new(&forward_slash),
        Duration::from_millis(500),
    ))?;
    assert_eq!(digest, sha256_fingerprint("forward-slash-workbook"));
    Ok(())
}
