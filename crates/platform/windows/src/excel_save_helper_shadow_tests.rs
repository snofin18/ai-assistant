//! Filesystem and pure-logic tests for save-helper shadow and digest evidence.
//!
//! Synthetic `.xlsx` bytes stand in for workbooks; no Excel or COM object is started.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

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
            "assistant-task457-{label}-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path)
            .map_err(|error| format!("create test root {}: {error}", path.display()))?;
        Ok(Self { path })
    }

    fn shadow_root(&self) -> PathBuf {
        self.path.join("shadows")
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

fn read_file(path: &Path) -> TestResult<Vec<u8>> {
    fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))
}

fn platform<T>(result: PlatformResult<T>) -> TestResult<T> {
    result.map_err(|error| error.to_string())
}

fn assert_shadow_id_shape(shadow_id: &str) {
    assert_eq!(shadow_id.len(), 64);
    assert!(
        shadow_id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    );
}

#[test]
fn test_shadow_capture_writes_exact_bytes_and_verifies_evidence() -> TestResult {
    let root = TestRoot::create("capture")?;
    let workbook = root.workbook_path("book.xlsx");
    let bytes = b"TASK-457-workbook-bytes";
    write_file(&workbook, bytes)?;

    let mut store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 1_024))?;
    let evidence = platform(store.capture("request-457", &workbook))?;
    let expected_digest = sha256_fingerprint("TASK-457-workbook-bytes");
    assert_shadow_id_shape(evidence.shadow_id());
    assert_eq!(evidence.pre_file_sha256(), expected_digest);
    assert_eq!(evidence.shadow_file_sha256(), expected_digest);
    assert_eq!(evidence.byte_count(), bytes.len());
    assert_eq!(
        platform(store.evidence(evidence.shadow_id()))?,
        evidence.clone()
    );
    assert_eq!(store.active_shadow_count(), 1);
    assert_eq!(store.active_byte_count(), bytes.len());

    let shadow_path = store.shadow_path(evidence.shadow_id());
    assert_eq!(read_file(&shadow_path)?, bytes);
    platform(store.cleanup_verified(evidence.shadow_id()))?;
    assert!(!shadow_path.exists());
    assert!(root.shadow_root().is_dir());
    assert_eq!(store.active_shadow_count(), 0);
    assert_eq!(store.active_byte_count(), 0);
    let missing = require_error!(
        store.evidence(evidence.shadow_id()),
        "cleaned shadow evidence"
    );
    assert_eq!(missing.code(), ErrorCode::TargetNotFound);
    let recaptured = platform(store.capture("request-457", &workbook))?;
    assert_eq!(recaptured.shadow_id(), evidence.shadow_id());
    platform(store.cleanup_verified(recaptured.shadow_id()))?;
    Ok(())
}

#[test]
fn test_duplicate_capture_is_idempotent_and_detects_shadow_drift() -> TestResult {
    let root = TestRoot::create("duplicate")?;
    let workbook = root.workbook_path("book.xlsx");
    write_file(&workbook, b"original")?;
    let mut store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 1_024))?;
    let first = platform(store.capture("request-1", &workbook))?;
    let second = platform(store.capture("request-1", &workbook))?;
    assert_eq!(first, second);
    assert_eq!(store.active_shadow_count(), 1);
    assert_eq!(store.active_byte_count(), b"original".len());

    let shadow_path = store.shadow_path(first.shadow_id());
    write_file(&shadow_path, b"drifted")?;
    let duplicate_error = require_error!(
        store.capture("request-1", &workbook),
        "drifted duplicate capture"
    );
    assert_eq!(duplicate_error.code(), ErrorCode::VerifyFailed);
    assert_eq!(read_file(&shadow_path)?, b"drifted");

    let cleanup_error = require_error!(
        store.cleanup_verified(first.shadow_id()),
        "drifted shadow cleanup"
    );
    assert_eq!(cleanup_error.code(), ErrorCode::VerifyFailed);
    assert!(shadow_path.exists());
    assert_eq!(store.active_shadow_count(), 1);
    Ok(())
}

#[test]
fn test_shadow_capture_rejects_empty_and_oversized_workbooks() -> TestResult {
    let root = TestRoot::create("bounds")?;
    let mut store = platform(ExcelSaveHelperShadowStore::open(
        root.shadow_root(),
        MAX_SAVE_HELPER_SHADOW_BYTES,
    ))?;

    let empty = root.workbook_path("empty.xlsx");
    write_file(&empty, b"")?;
    let empty_error = require_error!(store.capture("request-empty", &empty), "empty workbook");
    assert_eq!(empty_error.code(), ErrorCode::ToolInvalidArgs);

    let oversized = root.workbook_path("oversized.xlsx");
    let file = fs::File::create(&oversized)
        .map_err(|error| format!("create {}: {error}", oversized.display()))?;
    file.set_len(u64::try_from(MAX_SAVE_HELPER_SHADOW_BYTES).unwrap_or(u64::MAX) + 1)
        .map_err(|error| format!("set length {}: {error}", oversized.display()))?;
    let oversized_error = require_error!(
        store.capture("request-oversized", &oversized),
        "oversized workbook"
    );
    assert_eq!(oversized_error.code(), ErrorCode::UserInteraction);
    assert_eq!(store.active_shadow_count(), 0);
    Ok(())
}

#[test]
fn test_shadow_capture_rejects_invalid_request_id_and_workbook_paths() -> TestResult {
    let root = TestRoot::create("invalid-input")?;
    let workbook = root.workbook_path("book.xlsx");
    write_file(&workbook, b"bytes")?;
    let mut store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 1_024))?;

    for request_id in [
        String::new(),
        "bad/id".to_owned(),
        "a".repeat(65),
        "bad\0id".to_owned(),
    ] {
        let error = require_error!(store.capture(&request_id, &workbook), "invalid request id");
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }

    let missing = root.workbook_path("missing.xlsx");
    let missing_error = require_error!(
        store.capture("request-missing", &missing),
        "missing workbook"
    );
    assert_eq!(missing_error.code(), ErrorCode::TargetNotFound);

    let relative_error = require_error!(
        store.capture("request-relative", Path::new("book.xlsx")),
        "relative workbook"
    );
    assert_eq!(relative_error.code(), ErrorCode::ToolInvalidArgs);

    let wrong_extension = root.workbook_path("book.xls");
    write_file(&wrong_extension, b"bytes")?;
    let extension_error = require_error!(
        store.capture("request-extension", &wrong_extension),
        "wrong extension"
    );
    assert_eq!(extension_error.code(), ErrorCode::ToolInvalidArgs);

    let directory_workbook = root.workbook_path("directory.xlsx");
    fs::create_dir(&directory_workbook).map_err(|error| error.to_string())?;
    let directory_error = require_error!(
        store.capture("request-directory", &directory_workbook),
        "directory workbook"
    );
    assert_eq!(directory_error.code(), ErrorCode::ToolInvalidArgs);

    let inside_root = store.root.join("inside.xlsx");
    write_file(&inside_root, b"bytes")?;
    let inside_error = require_error!(
        store.capture("request-inside-root", &inside_root),
        "workbook inside shadow root"
    );
    assert_eq!(inside_error.code(), ErrorCode::ToolInvalidArgs);
    Ok(())
}

#[test]
fn test_shadow_store_open_validates_root_budget_and_ownership() -> TestResult {
    let root = TestRoot::create("open")?;
    let relative_error = require_error!(
        ExcelSaveHelperShadowStore::open("relative-shadows", 1_024),
        "relative shadow root"
    );
    assert_eq!(relative_error.code(), ErrorCode::ToolInvalidArgs);

    let unc_error = require_error!(
        ExcelSaveHelperShadowStore::open(r"\\server\share\shadows", 1_024),
        "UNC shadow root"
    );
    assert_eq!(unc_error.code(), ErrorCode::ToolInvalidArgs);

    let zero_budget = require_error!(
        ExcelSaveHelperShadowStore::open(root.shadow_root(), 0),
        "zero shadow budget"
    );
    assert_eq!(zero_budget.code(), ErrorCode::ToolInvalidArgs);
    let over_budget = require_error!(
        ExcelSaveHelperShadowStore::open(root.shadow_root(), MAX_SAVE_HELPER_SHADOW_BYTES + 1),
        "over shadow budget"
    );
    assert_eq!(over_budget.code(), ErrorCode::ToolInvalidArgs);

    let file_root = root.path.join("shadow-file");
    write_file(&file_root, b"not a directory")?;
    let file_root_error = require_error!(
        ExcelSaveHelperShadowStore::open(&file_root, 1_024),
        "file shadow root"
    );
    assert_eq!(file_root_error.code(), ErrorCode::ToolInvalidArgs);

    let nonempty = root.path.join("nonempty-shadows");
    fs::create_dir(&nonempty).map_err(|error| error.to_string())?;
    write_file(&nonempty.join("foreign.txt"), b"foreign")?;
    let nonempty_error = require_error!(
        ExcelSaveHelperShadowStore::open(&nonempty, 1_024),
        "non-empty shadow root"
    );
    assert_eq!(nonempty_error.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(read_file(&nonempty.join("foreign.txt"))?, b"foreign");

    let missing_parent_root = root.path.join("missing-parent").join("shadows");
    let parent_error = require_error!(
        ExcelSaveHelperShadowStore::open(&missing_parent_root, 1_024),
        "missing parent shadow root"
    );
    assert_eq!(parent_error.code(), ErrorCode::TargetNotFound);
    assert!(!missing_parent_root.exists());

    let _store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 1_024))?;
    assert!(root.shadow_root().is_dir());
    Ok(())
}

#[test]
fn test_shadow_store_enforces_active_count_and_byte_budget() -> TestResult {
    let root = TestRoot::create("active-bounds")?;
    let workbook = root.workbook_path("book.xlsx");
    write_file(&workbook, b"0123456789")?;

    let mut byte_store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 16))?;
    let first = platform(byte_store.capture("request-a", &workbook))?;
    let byte_error = require_error!(byte_store.capture("request-b", &workbook), "byte budget");
    assert_eq!(byte_error.code(), ErrorCode::UserInteraction);
    assert_eq!(byte_store.active_shadow_count(), 1);
    assert_eq!(byte_store.active_byte_count(), 10);
    platform(byte_store.cleanup_verified(first.shadow_id()))?;

    let count_root = root.path.join("count-shadows");
    let mut count_store = platform(ExcelSaveHelperShadowStore::open(
        &count_root,
        MAX_SAVE_HELPER_SHADOW_BYTES,
    ))?;
    for index in 0..MAX_ACTIVE_SAVE_HELPER_SHADOWS {
        platform(count_store.capture(&format!("request-{index}"), &workbook))?;
    }
    let count_error = require_error!(
        count_store.capture("request-overflow", &workbook),
        "active shadow count"
    );
    assert_eq!(count_error.code(), ErrorCode::UserInteraction);
    assert_eq!(
        count_store.active_shadow_count(),
        MAX_ACTIVE_SAVE_HELPER_SHADOWS
    );
    assert_eq!(
        count_store.active_byte_count(),
        MAX_ACTIVE_SAVE_HELPER_SHADOWS * 10
    );
    Ok(())
}

#[test]
fn test_shadow_capture_never_overwrites_existing_destination() -> TestResult {
    let root = TestRoot::create("no-overwrite")?;
    let workbook = root.workbook_path("book.xlsx");
    write_file(&workbook, b"original")?;
    let mut store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 1_024))?;
    let canonical = platform(validate_workbook_path(&workbook))?;
    let bytes = super::files::read_workbook_bytes(&canonical).map_err(|error| error.to_string())?;
    let digest = sha256_bytes_fingerprint(&bytes);
    let shadow_id = derive_shadow_id("request-existing", &canonical, &digest)
        .map_err(|error| error.to_string())?;
    let destination = store.shadow_path(&shadow_id);
    write_file(&destination, b"foreign-shadow")?;

    let error = require_error!(
        store.capture("request-existing", &workbook),
        "existing shadow destination"
    );
    assert_eq!(error.code(), ErrorCode::UserInteraction);
    assert!(
        !error
            .message()
            .contains(&root.shadow_root().to_string_lossy().to_string())
    );
    assert_eq!(read_file(&destination)?, b"foreign-shadow");
    assert_eq!(store.active_shadow_count(), 0);
    Ok(())
}

#[test]
fn test_failed_publish_is_accounted_and_never_verified() -> TestResult {
    let root = TestRoot::create("publish-failure")?;
    let workbook = root.workbook_path("book.xlsx");
    let bytes = b"failed-publish-bytes";
    write_file(&workbook, bytes)?;
    let mut store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 1_024))?;
    let error = require_error!(
        store.capture_with_publisher("request-failed", &workbook, |path, written| {
            if let Err(error) = fs::write(path, written) {
                return Err(super::files::ShadowPublishFailure {
                    error: PlatformError::new(
                        ErrorCode::Fatal,
                        format!("injected write failed: {error}"),
                    ),
                    file_created: true,
                });
            }
            Err(super::files::ShadowPublishFailure {
                error: PlatformError::new(ErrorCode::Fatal, "injected sync failure"),
                file_created: true,
            })
        }),
        "failed shadow publish"
    );
    assert_eq!(error.code(), ErrorCode::Fatal);
    let shadow_id = store
        .shadows
        .keys()
        .next()
        .cloned()
        .ok_or_else(|| "failed publish was not accounted".to_owned())?;
    let shadow_path = store.shadow_path(&shadow_id);
    assert_eq!(read_file(&shadow_path)?, bytes);
    assert_eq!(store.active_shadow_count(), 1);
    assert_eq!(store.active_byte_count(), bytes.len());

    let evidence_error = require_error!(store.evidence(&shadow_id), "failed publish evidence");
    assert_eq!(evidence_error.code(), ErrorCode::VerifyFailed);
    let cleanup_error =
        require_error!(store.cleanup_verified(&shadow_id), "failed publish cleanup");
    assert_eq!(cleanup_error.code(), ErrorCode::VerifyFailed);
    assert!(shadow_path.exists());
    assert_eq!(store.active_shadow_count(), 1);
    Ok(())
}

#[test]
fn test_request_id_reuse_with_changed_evidence_is_rejected() -> TestResult {
    let root = TestRoot::create("request-reuse")?;
    let workbook = root.workbook_path("book.xlsx");
    write_file(&workbook, b"original-bytes")?;
    let mut store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 1_024))?;
    let original = platform(store.capture("request-reuse", &workbook))?;
    assert_shadow_id_shape(original.shadow_id());

    write_file(&workbook, b"changed-bytes")?;
    let error = require_error!(
        store.capture("request-reuse", &workbook),
        "reused request id"
    );
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert!(
        !error
            .message()
            .contains(&root.shadow_root().to_string_lossy().to_string())
    );
    assert_eq!(store.active_shadow_count(), 1);
    assert_eq!(store.active_byte_count(), b"original-bytes".len());
    Ok(())
}

#[test]
fn test_shadow_store_drop_retains_published_shadow() -> TestResult {
    let root = TestRoot::create("drop-retention")?;
    let workbook = root.workbook_path("book.xlsx");
    write_file(&workbook, b"retain-after-drop")?;
    let (shadow_id, shadow_path) = {
        let mut store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 1_024))?;
        let evidence = platform(store.capture("request-drop", &workbook))?;
        (
            evidence.shadow_id().to_owned(),
            store.shadow_path(evidence.shadow_id()),
        )
    };
    assert_shadow_id_shape(&shadow_id);
    assert_eq!(read_file(&shadow_path)?, b"retain-after-drop");
    Ok(())
}

#[test]
fn test_cleanup_verified_rejects_invalid_and_unknown_ids() -> TestResult {
    let root = TestRoot::create("cleanup-ids")?;
    let mut store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 1_024))?;
    let invalid = require_error!(store.cleanup_verified("not-a-shadow-id"), "invalid id");
    assert_eq!(invalid.code(), ErrorCode::ToolInvalidArgs);
    let unknown_id = "0".repeat(64);
    let unknown = require_error!(store.cleanup_verified(&unknown_id), "unknown id");
    assert_eq!(unknown.code(), ErrorCode::TargetNotFound);
    Ok(())
}

#[test]
fn test_stable_digest_requires_drift_then_two_consecutive_equal_reads() -> TestResult {
    let elapsed = Rc::new(Cell::new(Duration::ZERO));
    let responses = Rc::new(RefCell::new(VecDeque::from([
        Ok("sha256:first".to_owned()),
        Ok("sha256:second".to_owned()),
        Ok("sha256:third".to_owned()),
        Ok("sha256:third".to_owned()),
    ])));
    let read_count = Rc::new(Cell::new(0_usize));
    let elapsed_for_read = Rc::clone(&elapsed);
    let elapsed_for_sleep = Rc::clone(&elapsed);
    let responses_for_read = Rc::clone(&responses);
    let read_count_for_read = Rc::clone(&read_count);

    let digest = platform(super::digest::stabilize_workbook_digest_with_timeout(
        Duration::from_millis(100),
        Duration::from_millis(10),
        move || {
            read_count_for_read.set(read_count_for_read.get() + 1);
            responses_for_read
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| Err(PlatformError::new(ErrorCode::Fatal, "no fake read")))
        },
        move |delay| elapsed_for_sleep.set(elapsed_for_sleep.get() + delay),
        move || elapsed_for_read.get(),
    ))?;
    assert_eq!(digest, "sha256:third");
    assert_eq!(read_count.get(), 4);
    assert_eq!(elapsed.get(), Duration::from_millis(30));
    Ok(())
}

#[test]
fn test_stable_digest_retries_transient_errors_then_succeeds() -> TestResult {
    let elapsed = Rc::new(Cell::new(Duration::ZERO));
    let responses = Rc::new(RefCell::new(VecDeque::from([
        Err(PlatformError::new(
            ErrorCode::TargetNotFound,
            "temporarily missing",
        )),
        Err(PlatformError::new(
            ErrorCode::PlatformPermission,
            "temporarily locked",
        )),
        Ok("sha256:stable".to_owned()),
        Ok("sha256:stable".to_owned()),
    ])));
    let elapsed_for_sleep = Rc::clone(&elapsed);
    let elapsed_for_read = Rc::clone(&elapsed);
    let responses_for_read = Rc::clone(&responses);

    let digest = platform(super::digest::stabilize_workbook_digest_with_timeout(
        Duration::from_millis(100),
        Duration::from_millis(10),
        move || {
            responses_for_read
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| Err(PlatformError::new(ErrorCode::Fatal, "no fake read")))
        },
        move |delay| elapsed_for_sleep.set(elapsed_for_sleep.get() + delay),
        move || elapsed_for_read.get(),
    ))?;
    assert_eq!(digest, "sha256:stable");
    assert_eq!(elapsed.get(), Duration::from_millis(30));
    Ok(())
}

#[test]
fn test_stable_digest_persistent_drift_times_out_as_target_unresponsive() -> TestResult {
    let elapsed = Rc::new(Cell::new(Duration::ZERO));
    let read_count = Rc::new(Cell::new(0_usize));
    let elapsed_for_sleep = Rc::clone(&elapsed);
    let elapsed_for_read = Rc::clone(&elapsed);
    let read_count_for_read = Rc::clone(&read_count);

    let error = require_error!(
        super::digest::stabilize_workbook_digest_with_timeout(
            Duration::from_millis(30),
            Duration::from_millis(10),
            move || {
                let next = read_count_for_read.get();
                read_count_for_read.set(next + 1);
                Ok(if next.is_multiple_of(2) {
                    "sha256:a".to_owned()
                } else {
                    "sha256:b".to_owned()
                })
            },
            move |delay| elapsed_for_sleep.set(elapsed_for_sleep.get() + delay),
            move || elapsed_for_read.get(),
        ),
        "persistent digest drift"
    );
    assert_eq!(error.code(), ErrorCode::TargetUnresponsive);
    assert_eq!(read_count.get(), 3);
    Ok(())
}

#[test]
fn test_stable_digest_non_retryable_error_returns_without_sleep() -> TestResult {
    let sleep_count = Rc::new(Cell::new(0_usize));
    let sleep_count_for_sleep = Rc::clone(&sleep_count);
    let error = require_error!(
        super::digest::stabilize_workbook_digest_with_timeout(
            Duration::from_millis(100),
            Duration::from_millis(10),
            || Err(PlatformError::new(ErrorCode::VerifyFailed, "bad bytes")),
            move |_delay| sleep_count_for_sleep.set(sleep_count_for_sleep.get() + 1),
            || Duration::ZERO,
        ),
        "non-retryable read error"
    );
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(sleep_count.get(), 0);
    Ok(())
}
