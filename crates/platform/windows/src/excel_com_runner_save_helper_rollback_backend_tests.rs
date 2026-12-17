//! COM runner rollback-backend tests with real temporary files, shadows, and fake COM.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::super::*;
use super::*;
use crate::digest::sha256_bytes_fingerprint;
use crate::excel_save_helper_shadow::ExcelSaveHelperShadowStore;

type TestResult<T = ()> = Result<T, String>;
type SharedEvents = Arc<Mutex<Vec<&'static str>>>;

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);
const PRE_BYTES: &[u8] = b"TASK-465-pre-save-workbook";
const POST_BYTES: &[u8] = b"TASK-465-post-save-workbook";
const REQUEST_ID: &str = "task465-rollback";
const EXCEL_PROCESS_ID: u32 = 4_652;
const EXCEL_START_TIME: u64 = 46_520;
const EXCEL_PATH: &str = r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE";

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn create(label: &str) -> TestResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "assistant-task465-rollback-backend-{label}-{}-{sequence}",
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

#[derive(Debug, Clone, Copy, Default)]
struct FailurePlan {
    fail_ownership: bool,
    fail_fingerprint: bool,
    close_failures_remaining: usize,
    quit_failures_remaining: usize,
}

struct FakeRollbackComBackend {
    events: SharedEvents,
    failure: FailurePlan,
    created: bool,
    opened: bool,
}

impl FakeRollbackComBackend {
    const fn new(events: SharedEvents, failure: FailurePlan) -> Self {
        Self {
            events,
            failure,
            created: false,
            opened: false,
        }
    }

    fn record(&self, event: &'static str) -> PlatformResult<()> {
        self.events
            .lock()
            .map_err(|_| {
                PlatformError::new(
                    ErrorCode::Fatal,
                    "fake rollback COM event lock was poisoned",
                )
            })?
            .push(event);
        Ok(())
    }
}

impl ExcelComBackend for FakeRollbackComBackend {
    fn create_application(&mut self) -> PlatformResult<()> {
        self.record("create")?;
        self.created = true;
        Ok(())
    }

    fn application_identity(&mut self) -> PlatformResult<ExcelOwnedProcessIdentity> {
        self.record("identity")?;
        ExcelOwnedProcessIdentity::new(EXCEL_PROCESS_ID, EXCEL_START_TIME, EXCEL_PATH.to_owned())
    }

    fn quit_application(&mut self) -> PlatformResult<()> {
        self.record("quit")?;
        if self.failure.quit_failures_remaining > 0 {
            self.failure.quit_failures_remaining -= 1;
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "injected rollback Excel quit failure",
            ));
        }
        self.created = false;
        Ok(())
    }

    fn open_writable(&mut self, _path: &Path) -> PlatformResult<()> {
        self.record("open")?;
        self.opened = true;
        Ok(())
    }

    fn close_workbook(&mut self) -> PlatformResult<()> {
        self.record("close")?;
        if self.failure.close_failures_remaining > 0 {
            self.failure.close_failures_remaining -= 1;
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "injected rollback workbook close failure",
            ));
        }
        if !self.opened {
            return Err(PlatformError::new(
                ErrorCode::ToolInvalidArgs,
                "fake rollback COM backend has no open workbook to close",
            ));
        }
        self.opened = false;
        Ok(())
    }

    fn read_workbook(&mut self, path: &Path) -> PlatformResult<ExcelWorkbookSnapshot> {
        self.record("fingerprint")?;
        if self.failure.fail_fingerprint {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "injected rollback metadata fingerprint failure",
            ));
        }
        let worksheet = ExcelWorksheetInfo::new("Sheet1".to_owned(), 1, Some("$A$1".to_owned()))?;
        let calculation = ExcelCalculationInfo::new("manual".to_owned(), "ready".to_owned());
        ExcelWorkbookSnapshot::new(
            path.to_string_lossy().into_owned(),
            true,
            vec![worksheet],
            Vec::new(),
            calculation,
        )
    }

    fn verify_ownership(&self, _identity: &ExcelOwnedProcessIdentity) -> PlatformResult<()> {
        self.record("verify")?;
        if self.failure.fail_ownership {
            return Err(PlatformError::new(
                ErrorCode::TargetNotFound,
                "injected rollback ownership failure",
            ));
        }
        if !self.created {
            return Err(PlatformError::new(
                ErrorCode::TargetNotFound,
                "fake rollback COM backend has no owned application",
            ));
        }
        Ok(())
    }
}

struct Fixture {
    runner_slot: Option<ExcelComRunner>,
    workbook_slot: Option<ExcelWorkbookHandle>,
    store: ExcelSaveHelperShadowStore,
    events: SharedEvents,
    root: TestRoot,
    workbook_text: String,
    pre_digest: String,
    post_digest: String,
    shadow_id: String,
    shadow_path: PathBuf,
    fingerprint_after: String,
}

impl Fixture {
    fn setup(label: &str, failure: FailurePlan) -> TestResult<Self> {
        let root = TestRoot::create(label)?;
        let workbook = root.path.join("book.xlsx");
        fs::write(&workbook, PRE_BYTES)
            .map_err(|error| format!("write pre-save workbook: {error}"))?;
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
        fs::write(&workbook, POST_BYTES)
            .map_err(|error| format!("write post-save workbook: {error}"))?;
        let post_digest = sha256_bytes_fingerprint(POST_BYTES);
        let workbook_text = workbook.to_string_lossy().into_owned();
        let events = Arc::new(Mutex::new(Vec::new()));
        let backend_events = Arc::clone(&events);
        let runner = platform(ExcelComRunner::spawn(move || {
            FakeRollbackComBackend::new(backend_events, failure)
        }))?;
        platform(runner.create_application())?;
        let workbook_handle = platform(runner.open_writable_for_save_helper(&workbook))?;
        let fingerprint_after = if failure.fail_fingerprint {
            sha256_bytes_fingerprint(b"TASK-465-injected-fingerprint")
        } else {
            platform(runner.fingerprint_workbook(&workbook_handle))?
        };
        events
            .lock()
            .map_err(|_| "fake rollback COM event lock was poisoned".to_owned())?
            .clear();
        Ok(Self {
            runner_slot: Some(runner),
            workbook_slot: Some(workbook_handle),
            store,
            events,
            root,
            workbook_text,
            pre_digest,
            post_digest,
            shadow_id,
            shadow_path,
            fingerprint_after,
        })
    }

    fn execute_with_expected_path(
        &mut self,
        expected_workbook_path: &str,
    ) -> (PlatformResult<()>, bool) {
        let request_id = REQUEST_ID.to_owned();
        let workbook_path = self.workbook_text.clone();
        let pre_digest = self.pre_digest.clone();
        let post_digest = self.post_digest.clone();
        let shadow_id = self.shadow_id.clone();
        let fingerprint_after = self.fingerprint_after.clone();
        let request = ExcelSaveHelperRollbackRequest {
            request_id: &request_id,
            workbook_path: &workbook_path,
            shadow_id: &shadow_id,
            pre_file_sha256: &pre_digest,
            post_file_sha256: &post_digest,
            shadow_file_sha256: &pre_digest,
            workbook_fingerprint_after: &fingerprint_after,
        };
        let mut backend = ExcelComRunnerSaveHelperRollbackBackend::new(
            &mut self.runner_slot,
            &mut self.workbook_slot,
            expected_workbook_path,
        );
        let result = execute_save_helper_rollback(
            &request,
            &mut backend,
            &mut self.store,
            Duration::from_millis(500),
        );
        let incident = backend.take_cleanup_incident();
        (result, incident)
    }

    fn execute(&mut self) -> (PlatformResult<()>, bool) {
        let expected = self.workbook_text.clone();
        self.execute_with_expected_path(&expected)
    }

    fn recorded_events(&self) -> TestResult<Vec<&'static str>> {
        self.events
            .lock()
            .map(|events| events.clone())
            .map_err(|_| "fake rollback COM event lock was poisoned".to_owned())
    }

    fn assert_file_unchanged(&self) -> TestResult<()> {
        let actual = fs::read(self.root.path.join("book.xlsx"))
            .map_err(|error| format!("read rollback workbook: {error}"))?;
        if actual != POST_BYTES {
            return Err("failed rollback unexpectedly changed workbook bytes".to_owned());
        }
        if !self.shadow_path.exists() {
            return Err("failed rollback unexpectedly deleted its shadow".to_owned());
        }
        Ok(())
    }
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

#[test]
fn test_save_helper_rollback_com_backend_success_restores_bytes_and_consumes_slots()
-> TestResult<()> {
    let mut fixture = Fixture::setup("success", FailurePlan::default())?;
    let (result, incident) = fixture.execute();
    platform(result)?;
    if incident {
        return Err("successful COM rollback unexpectedly reported a cleanup incident".to_owned());
    }
    if fixture.runner_slot.is_some() || fixture.workbook_slot.is_some() {
        return Err("successful COM rollback left runner/workbook slots occupied".to_owned());
    }
    let bytes = fs::read(fixture.root.path.join("book.xlsx"))
        .map_err(|error| format!("read restored workbook: {error}"))?;
    if bytes != PRE_BYTES {
        return Err("COM rollback backend did not restore pre-save bytes".to_owned());
    }
    if fixture.shadow_path.exists() {
        return Err("verified rollback left its cleaned shadow behind".to_owned());
    }
    let events = fixture.recorded_events()?;
    if events != ["verify", "fingerprint", "close", "quit"] {
        return Err(format!("unexpected COM rollback event order: {events:?}"));
    }
    Ok(())
}

#[test]
fn test_save_helper_rollback_com_backend_path_mismatch_fails_before_com_and_keeps_slots()
-> TestResult<()> {
    let mut fixture = Fixture::setup("path-mismatch", FailurePlan::default())?;
    let wrong_path = fixture
        .root
        .path
        .join("other.xlsx")
        .to_string_lossy()
        .into_owned();
    let (result, incident) = fixture.execute_with_expected_path(&wrong_path);
    let error = require_error(result, "rollback path mismatch")?;
    if error.code() != ErrorCode::VerifyFailed || incident {
        return Err(format!(
            "path mismatch returned unexpected error/incident: {:?} {incident}",
            error.code()
        ));
    }
    if fixture.runner_slot.is_none() || fixture.workbook_slot.is_none() {
        return Err("path mismatch consumed runner/workbook slots".to_owned());
    }
    if !fixture.recorded_events()?.is_empty() {
        return Err("path mismatch reached the COM worker".to_owned());
    }
    fixture.assert_file_unchanged()
}

#[test]
fn test_save_helper_rollback_com_backend_missing_slots_is_target_not_found() -> TestResult<()> {
    let mut runner_slot = None;
    let mut workbook_slot = None;
    let mut backend = ExcelComRunnerSaveHelperRollbackBackend::new(
        &mut runner_slot,
        &mut workbook_slot,
        r"C:\work\missing.xlsx",
    );
    let error = require_error(
        backend.verify_owned_excel_identity(),
        "backend with missing slots",
    )?;
    if error.code() != ErrorCode::TargetNotFound || backend.take_cleanup_incident() {
        return Err("missing-slot backend returned an unexpected error/incident".to_owned());
    }
    Ok(())
}

#[test]
fn test_save_helper_rollback_com_backend_ownership_failure_preserves_error_and_slots()
-> TestResult<()> {
    let mut fixture = Fixture::setup(
        "ownership-failure",
        FailurePlan {
            fail_ownership: true,
            ..FailurePlan::default()
        },
    )?;
    let (result, incident) = fixture.execute();
    let error = require_error(result, "rollback ownership failure")?;
    if error.code() != ErrorCode::TargetNotFound || incident {
        return Err("ownership failure did not preserve its typed result".to_owned());
    }
    if fixture.runner_slot.is_none() || fixture.workbook_slot.is_none() {
        return Err("ownership failure consumed runner/workbook slots".to_owned());
    }
    if fixture.recorded_events()? != ["verify"] {
        return Err("ownership failure dispatched an extra COM command".to_owned());
    }
    fixture.assert_file_unchanged()
}

#[test]
fn test_save_helper_rollback_com_backend_fingerprint_failure_preserves_error_and_slots()
-> TestResult<()> {
    let mut fixture = Fixture::setup(
        "fingerprint-failure",
        FailurePlan {
            fail_fingerprint: true,
            ..FailurePlan::default()
        },
    )?;
    let (result, incident) = fixture.execute();
    let error = require_error(result, "rollback fingerprint failure")?;
    if error.code() != ErrorCode::VerifyFailed || incident {
        return Err("fingerprint failure did not preserve its typed result".to_owned());
    }
    if fixture.runner_slot.is_none() || fixture.workbook_slot.is_none() {
        return Err("fingerprint failure consumed runner/workbook slots".to_owned());
    }
    if fixture.recorded_events()? != ["verify", "fingerprint"] {
        return Err("fingerprint failure reached close/shutdown unexpectedly".to_owned());
    }
    fixture.assert_file_unchanged()
}

#[test]
fn test_save_helper_rollback_com_backend_close_failure_runs_shutdown_and_sets_incident()
-> TestResult<()> {
    let mut fixture = Fixture::setup(
        "close-failure",
        FailurePlan {
            close_failures_remaining: 1,
            ..FailurePlan::default()
        },
    )?;
    let (result, incident) = fixture.execute();
    let error = require_error(result, "rollback close failure")?;
    if error.code() != ErrorCode::TargetUnresponsive || !incident {
        return Err("close failure did not preserve its error and cleanup incident".to_owned());
    }
    if fixture.runner_slot.is_some() || fixture.workbook_slot.is_some() {
        return Err("close failure left runner/workbook slots occupied".to_owned());
    }
    let events = fixture.recorded_events()?;
    if events != ["verify", "fingerprint", "close", "close", "quit"] {
        return Err(format!(
            "close failure did not still run shutdown: {events:?}"
        ));
    }
    fixture.assert_file_unchanged()
}

#[test]
fn test_save_helper_rollback_com_backend_double_close_failure_returns_fatal() -> TestResult<()> {
    let mut fixture = Fixture::setup(
        "double-close-failure",
        FailurePlan {
            close_failures_remaining: 2,
            ..FailurePlan::default()
        },
    )?;
    let (result, incident) = fixture.execute();
    let error = require_error(result, "rollback double-close failure")?;
    if error.code() != ErrorCode::Fatal || !incident {
        return Err("double-close failure did not return Fatal with incident".to_owned());
    }
    if fixture.runner_slot.is_some() || fixture.workbook_slot.is_some() {
        return Err("double-close failure left runner/workbook slots occupied".to_owned());
    }
    fixture.assert_file_unchanged()
}

#[test]
fn test_save_helper_rollback_com_backend_quit_failure_returns_fatal_and_sets_incident()
-> TestResult<()> {
    let mut fixture = Fixture::setup(
        "quit-failure",
        FailurePlan {
            quit_failures_remaining: 1,
            ..FailurePlan::default()
        },
    )?;
    let (result, incident) = fixture.execute();
    let error = require_error(result, "rollback quit failure")?;
    if error.code() != ErrorCode::Fatal || !incident {
        return Err("quit failure did not return Fatal with incident".to_owned());
    }
    if fixture.runner_slot.is_some() || fixture.workbook_slot.is_some() {
        return Err("quit failure left runner/workbook slots occupied".to_owned());
    }
    if fixture.recorded_events()? != ["verify", "fingerprint", "close", "quit"] {
        return Err("quit failure did not preserve COM command order".to_owned());
    }
    fixture.assert_file_unchanged()
}
