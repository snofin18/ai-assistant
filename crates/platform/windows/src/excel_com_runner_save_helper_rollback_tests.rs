//! Rollback-core tests using real temporary files/shadows and a fake backend.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::*;
use crate::digest::sha256_bytes_fingerprint;
use crate::excel_save_helper_shadow::ExcelSaveHelperShadowStore;

type TestResult<T = ()> = Result<T, String>;

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);
const PRE_BYTES: &[u8] = b"TASK-464-pre-save-workbook";
const POST_BYTES: &[u8] = b"TASK-464-post-save-workbook";
const REQUEST_ID: &str = "rollback-request";

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn create(label: &str) -> TestResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "assistant-task464-core-{label}-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path)
            .map_err(|error| format!("create test root {}: {error}", path.display()))?;
        let canonical =
            fs::canonicalize(&path).map_err(|error| format!("canonicalize test root: {error}"))?;
        let text = canonical.to_string_lossy();
        let path = text
            .strip_prefix(r"\\?\")
            .map_or_else(|| canonical.clone(), PathBuf::from);
        Ok(Self { path })
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.path).is_err() && !std::thread::panicking() {
            // Best-effort cleanup after the assertion result is fixed.
        }
    }
}

struct Fixture {
    root: TestRoot,
    workbook: PathBuf,
    workbook_text: String,
    pre_digest: String,
    post_digest: String,
    shadow_id: String,
    shadow_path: PathBuf,
    fingerprint_after: String,
}

impl Fixture {
    fn request(&self) -> ExcelSaveHelperRollbackRequest<'_> {
        ExcelSaveHelperRollbackRequest {
            request_id: REQUEST_ID,
            workbook_path: &self.workbook_text,
            shadow_id: &self.shadow_id,
            pre_file_sha256: &self.pre_digest,
            post_file_sha256: &self.post_digest,
            shadow_file_sha256: &self.pre_digest,
            workbook_fingerprint_after: &self.fingerprint_after,
        }
    }
}

fn setup(label: &str) -> TestResult<(Fixture, ExcelSaveHelperShadowStore)> {
    let root = TestRoot::create(label)?;
    let workbook = root.path.join("book.xlsx");
    fs::write(&workbook, PRE_BYTES).map_err(|error| format!("write pre workbook: {error}"))?;
    let mut store = platform(ExcelSaveHelperShadowStore::open(
        root.path.join("shadows"),
        1_024,
    ))?;
    let evidence = platform(store.capture(REQUEST_ID, &workbook))?;
    let pre_digest = evidence.pre_file_sha256().to_owned();
    let shadow_id = evidence.shadow_id().to_owned();
    let shadow_path = root
        .path
        .join("shadows")
        .join(format!("{shadow_id}.shadow"));
    fs::write(&workbook, POST_BYTES).map_err(|error| format!("write post workbook: {error}"))?;
    let post_digest = sha256_bytes_fingerprint(POST_BYTES);
    let fingerprint_after = sha256_bytes_fingerprint(b"TASK-464-metadata-after");
    let workbook_text = workbook.to_string_lossy().into_owned();
    Ok((
        Fixture {
            root,
            workbook,
            workbook_text,
            pre_digest,
            post_digest,
            shadow_id,
            shadow_path,
            fingerprint_after,
        },
        store,
    ))
}

fn platform<T>(result: PlatformResult<T>) -> TestResult<T> {
    result.map_err(|error| error.to_string())
}

fn require_error<T>(result: PlatformResult<T>, context: &str) -> TestResult<PlatformError> {
    match result {
        Ok(_) => Err(format!("{context}: unexpectedly succeeded")),
        Err(error) => Ok(error),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BackendFailure {
    None,
    Identity,
    Fingerprint,
    Close,
}

struct FakeBackend {
    fingerprint: String,
    failure: BackendFailure,
    close_mutation: Option<(PathBuf, Vec<u8>)>,
    events: Vec<&'static str>,
}

impl FakeBackend {
    fn new(fingerprint: &str) -> Self {
        Self {
            fingerprint: fingerprint.to_owned(),
            failure: BackendFailure::None,
            close_mutation: None,
            events: Vec::new(),
        }
    }
}

impl ExcelSaveHelperRollbackBackend for FakeBackend {
    fn verify_owned_excel_identity(&mut self) -> PlatformResult<()> {
        self.events.push("identity");
        if self.failure == BackendFailure::Identity {
            return Err(PlatformError::new(
                ErrorCode::TargetNotFound,
                "injected rollback identity failure",
            ));
        }
        Ok(())
    }

    fn workbook_fingerprint(&mut self) -> PlatformResult<String> {
        self.events.push("fingerprint");
        if self.failure == BackendFailure::Fingerprint {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "injected rollback fingerprint failure",
            ));
        }
        Ok(self.fingerprint.clone())
    }

    fn close_for_rollback(&mut self) -> PlatformResult<()> {
        self.events.push("close");
        if self.failure == BackendFailure::Close {
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "injected rollback close failure",
            ));
        }
        if let Some((path, bytes)) = self.close_mutation.take() {
            fs::write(path, bytes)
                .map_err(|_| PlatformError::new(ErrorCode::Fatal, "inject close drift"))?;
        }
        Ok(())
    }
}

#[test]
fn test_save_helper_rollback_core_success_restores_bytes_and_cleans_shadow() -> TestResult {
    let (fixture, mut store) = setup("success")?;
    let mut backend = FakeBackend::new(&fixture.fingerprint_after);
    let request = fixture.request();
    platform(execute_save_helper_rollback(
        &request,
        &mut backend,
        &mut store,
        Duration::from_secs(1),
    ))?;
    assert_eq!(backend.events, ["identity", "fingerprint", "close"]);
    assert_eq!(
        fs::read(&fixture.workbook).map_err(|error| error.to_string())?,
        PRE_BYTES
    );
    assert_eq!(sha256_bytes_fingerprint(PRE_BYTES), fixture.pre_digest);
    assert!(!fixture.shadow_path.exists());
    assert_eq!(store.active_shadow_count(), 0);
    Ok(())
}

#[test]
fn test_save_helper_rollback_core_rejects_invalid_request_before_backend() -> TestResult {
    let (fixture, mut store) = setup("invalid")?;
    let mut request = fixture.request();
    request.shadow_file_sha256 = &fixture.post_digest;
    let mut backend = FakeBackend::new(&fixture.fingerprint_after);
    let error = require_error(
        execute_save_helper_rollback(&request, &mut backend, &mut store, Duration::from_secs(1)),
        "invalid rollback digests",
    )?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(backend.events.is_empty());
    assert_eq!(store.active_shadow_count(), 1);

    let separator = std::path::MAIN_SEPARATOR;
    let noncanonical = format!(
        "{}{separator}.{separator}book.xlsx",
        fixture.root.path.display()
    );
    let mut canonical_request = fixture.request();
    canonical_request.workbook_path = &noncanonical;
    let error = require_error(
        execute_save_helper_rollback(
            &canonical_request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        ),
        "noncanonical rollback workbook path",
    )?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(backend.events.is_empty());
    Ok(())
}

#[test]
fn test_save_helper_rollback_core_rejects_fingerprint_and_file_drift_before_close() -> TestResult {
    let (fixture, mut store) = setup("preclose-drift")?;
    let mut wrong_fingerprint = FakeBackend::new(&fixture.post_digest);
    let request = fixture.request();
    let error = require_error(
        execute_save_helper_rollback(
            &request,
            &mut wrong_fingerprint,
            &mut store,
            Duration::from_secs(1),
        ),
        "wrong rollback fingerprint",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(wrong_fingerprint.events, ["identity", "fingerprint"]);
    assert_eq!(store.active_shadow_count(), 1);

    fs::write(&fixture.workbook, b"user-drift-before-close").map_err(|error| error.to_string())?;
    let mut backend = FakeBackend::new(&fixture.fingerprint_after);
    let error = require_error(
        execute_save_helper_rollback(&request, &mut backend, &mut store, Duration::from_secs(1)),
        "pre-close file drift",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(backend.events, ["identity", "fingerprint"]);
    assert_eq!(
        fs::read(&fixture.workbook).map_err(|error| error.to_string())?,
        b"user-drift-before-close"
    );
    assert_eq!(store.active_shadow_count(), 1);
    Ok(())
}

#[test]
fn test_save_helper_rollback_core_rejects_corrupted_shadow_before_close() -> TestResult {
    let (fixture, mut store) = setup("shadow-drift")?;
    fs::write(&fixture.shadow_path, b"corrupted-shadow").map_err(|error| error.to_string())?;
    let mut backend = FakeBackend::new(&fixture.fingerprint_after);
    let request = fixture.request();
    let error = require_error(
        execute_save_helper_rollback(&request, &mut backend, &mut store, Duration::from_secs(1)),
        "corrupted rollback shadow",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(backend.events, ["identity", "fingerprint"]);
    assert_eq!(store.active_shadow_count(), 1);
    assert_eq!(
        fs::read(&fixture.workbook).map_err(|error| error.to_string())?,
        POST_BYTES
    );
    Ok(())
}

#[test]
fn test_save_helper_rollback_core_close_failure_preserves_target_and_shadow() -> TestResult {
    let (fixture, mut store) = setup("close-failure")?;
    let mut backend = FakeBackend::new(&fixture.fingerprint_after);
    backend.failure = BackendFailure::Close;
    let request = fixture.request();
    let error = require_error(
        execute_save_helper_rollback(&request, &mut backend, &mut store, Duration::from_secs(1)),
        "rollback close failure",
    )?;
    assert_eq!(error.code(), ErrorCode::TargetUnresponsive);
    assert_eq!(backend.events, ["identity", "fingerprint", "close"]);
    assert_eq!(
        fs::read(&fixture.workbook).map_err(|error| error.to_string())?,
        POST_BYTES
    );
    assert_eq!(store.active_shadow_count(), 1);
    Ok(())
}

#[test]
fn test_save_helper_rollback_core_detects_target_drift_during_close_and_preserves_shadow()
-> TestResult {
    let (fixture, mut store) = setup("close-drift")?;
    let mut backend = FakeBackend::new(&fixture.fingerprint_after);
    backend.close_mutation = Some((
        fixture.workbook.clone(),
        b"user-drift-during-close".to_vec(),
    ));
    let request = fixture.request();
    let error = require_error(
        execute_save_helper_rollback(&request, &mut backend, &mut store, Duration::from_secs(1)),
        "rollback close-window drift",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(backend.events, ["identity", "fingerprint", "close"]);
    assert_eq!(
        fs::read(&fixture.workbook).map_err(|error| error.to_string())?,
        b"user-drift-during-close"
    );
    assert_eq!(store.active_shadow_count(), 1);
    Ok(())
}

#[test]
fn test_save_helper_rollback_core_repeated_rollback_fails_after_cleanup() -> TestResult {
    let (fixture, mut store) = setup("repeat")?;
    let request = fixture.request();
    let mut first = FakeBackend::new(&fixture.fingerprint_after);
    platform(execute_save_helper_rollback(
        &request,
        &mut first,
        &mut store,
        Duration::from_secs(1),
    ))?;
    let mut second = FakeBackend::new(&fixture.fingerprint_after);
    let error = require_error(
        execute_save_helper_rollback(&request, &mut second, &mut store, Duration::from_secs(1)),
        "repeated rollback",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(second.events, ["identity", "fingerprint"]);
    assert_eq!(
        fs::read(&fixture.workbook).map_err(|error| error.to_string())?,
        PRE_BYTES
    );
    assert_eq!(store.active_shadow_count(), 0);
    assert_eq!(fixture.root.path.join("book.xlsx"), fixture.workbook);
    Ok(())
}
