//! Fake-COM and real temporary-shadow tests for the TASK-460 runner backend adapter.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::super::*;
use super::*;
use crate::excel_save_helper_shadow::{ExcelSaveHelperShadowStore, MAX_SAVE_HELPER_SHADOW_BYTES};

static NEXT_WORKSPACE: AtomicU64 = AtomicU64::new(1);
const PRE_SAVE_BYTES: &[u8] = b"TASK-460 pre-save workbook bytes";
const POST_SAVE_BYTES: &[u8] = b"TASK-460 post-save workbook bytes";
const SECRET_CELL_TEXT: &str = "TASK-460-secret-cell-text";

type SharedEvents = Arc<Mutex<Vec<&'static str>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BackendPoint {
    VerifyOwnership,
    ResolveRange,
    Fingerprint,
    WriteScalar,
    SaveWorkbook,
}

#[derive(Clone, Copy)]
enum SaveBehavior {
    ReplaceFile,
    DeleteFile,
}

struct FakeScalarSaveComBackend {
    events: SharedEvents,
    injected_failure: Option<(BackendPoint, ErrorCode)>,
    save_behavior: SaveBehavior,
    opened_path: Option<PathBuf>,
    saved: bool,
}

impl FakeScalarSaveComBackend {
    fn new(
        events: SharedEvents,
        injected_failure: Option<(BackendPoint, ErrorCode)>,
        save_behavior: SaveBehavior,
    ) -> Self {
        Self {
            events,
            injected_failure,
            save_behavior,
            opened_path: None,
            saved: false,
        }
    }

    fn record(&self, event: &'static str) -> PlatformResult<()> {
        self.events
            .lock()
            .map_err(|_| test_fatal("fake COM event lock was poisoned"))?
            .push(event);
        Ok(())
    }

    fn fail_if_injected(&self, point: BackendPoint) -> PlatformResult<()> {
        if let Some((injected_point, code)) = self.injected_failure
            && injected_point == point
        {
            return Err(PlatformError::new(
                code,
                format!("TASK-460 injected backend failure at {point:?}"),
            ));
        }
        Ok(())
    }

    fn opened_path(&self) -> PlatformResult<&Path> {
        self.opened_path
            .as_deref()
            .ok_or_else(|| test_fatal("fake COM backend has no open workbook path"))
    }
}

impl ExcelComBackend for FakeScalarSaveComBackend {
    fn create_application(&mut self) -> PlatformResult<()> {
        self.record("create")
    }

    fn application_identity(&mut self) -> PlatformResult<ExcelOwnedProcessIdentity> {
        self.record("identity")?;
        ExcelOwnedProcessIdentity::new(
            4242,
            4242,
            r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE".to_owned(),
        )
    }

    fn quit_application(&mut self) -> PlatformResult<()> {
        self.record("quit")
    }

    fn open_writable(&mut self, path: &Path) -> PlatformResult<()> {
        self.record("open")?;
        self.opened_path = Some(path.to_path_buf());
        Ok(())
    }

    fn close_workbook(&mut self) -> PlatformResult<()> {
        self.record("close")?;
        self.opened_path = None;
        Ok(())
    }

    fn read_workbook(&mut self, path: &Path) -> PlatformResult<ExcelWorkbookSnapshot> {
        self.record("fingerprint")?;
        self.fail_if_injected(BackendPoint::Fingerprint)?;
        let worksheet = ExcelWorksheetInfo::new("Sheet1".to_owned(), 1, Some("$A$1".to_owned()))?;
        let calculation = ExcelCalculationInfo::new(
            "manual".to_owned(),
            if self.saved { "saved" } else { "ready" }.to_owned(),
        );
        ExcelWorkbookSnapshot::new(
            path.to_string_lossy().into_owned(),
            true,
            vec![worksheet],
            Vec::new(),
            calculation,
        )
    }

    fn resolve_save_helper_range(
        &mut self,
        _selector: &ExcelHelperRangeSelector,
    ) -> PlatformResult<ExcelResolvedSaveRange> {
        self.record("resolve")?;
        self.fail_if_injected(BackendPoint::ResolveRange)?;
        let _ = self.opened_path()?;
        ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 1)
    }

    fn write_save_helper_scalar(
        &mut self,
        expected: &ExcelResolvedSaveRange,
        _selector: &ExcelHelperRangeSelector,
        scalar: &ExcelSaveHelperScalar,
    ) -> PlatformResult<ExcelSaveHelperScalarReadback> {
        self.record("write")?;
        self.fail_if_injected(BackendPoint::WriteScalar)?;
        let value = match scalar {
            ExcelSaveHelperScalar::Text(value) => value.clone(),
            _ => {
                return Err(PlatformError::new(
                    ErrorCode::VerifyFailed,
                    "fake COM backend only supports text scalar fixtures",
                ));
            }
        };
        let value2 = ExcelRangeSnapshot::new(
            expected.a1_address().to_owned(),
            expected.rows(),
            expected.columns(),
            ExcelReadMode::Value2,
            vec![ExcelRuntimeCell::new(
                1,
                1,
                ExcelCellValueType::Text,
                value.clone(),
            )?],
        )?;
        let formula = ExcelRangeSnapshot::new(
            expected.a1_address().to_owned(),
            expected.rows(),
            expected.columns(),
            ExcelReadMode::Formula,
            vec![ExcelRuntimeCell::new(
                1,
                1,
                ExcelCellValueType::Text,
                value,
            )?],
        )?;
        ExcelSaveHelperScalarReadback::new(expected.clone(), value2, formula)
    }

    fn save_workbook_for_save_helper(&mut self) -> PlatformResult<()> {
        self.record("save")?;
        self.fail_if_injected(BackendPoint::SaveWorkbook)?;
        let path = self.opened_path()?.to_path_buf();
        match self.save_behavior {
            SaveBehavior::ReplaceFile => std::fs::write(&path, POST_SAVE_BYTES)
                .map_err(|error| test_fatal(format!("fake COM Save write failed: {error}")))?,
            SaveBehavior::DeleteFile => std::fs::remove_file(&path)
                .map_err(|error| test_fatal(format!("fake COM Save delete failed: {error}")))?,
        }
        self.saved = true;
        Ok(())
    }

    fn verify_ownership(&self, _identity: &ExcelOwnedProcessIdentity) -> PlatformResult<()> {
        self.record("verify")?;
        self.fail_if_injected(BackendPoint::VerifyOwnership)
    }
}

struct RunnerWorkspace {
    parent: PathBuf,
    workbook_path: PathBuf,
    other_workbook_path: PathBuf,
    shadow_root: PathBuf,
}

impl RunnerWorkspace {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_WORKSPACE.fetch_add(1, Ordering::Relaxed);
        let parent = std::env::temp_dir().join(format!(
            "assistant-task460-{}-{sequence}",
            std::process::id()
        ));
        std::fs::create_dir_all(&parent)
            .map_err(|error| test_fatal(format!("create TASK-460 temp root failed: {error}")))?;
        let workbook_path = parent.join("workbook.xlsx");
        let other_workbook_path = parent.join("other-workbook.xlsx");
        let shadow_root = parent.join("shadows");
        std::fs::write(&workbook_path, PRE_SAVE_BYTES).map_err(|error| {
            test_fatal(format!("write TASK-460 pre-save workbook failed: {error}"))
        })?;
        std::fs::write(&other_workbook_path, PRE_SAVE_BYTES).map_err(|error| {
            test_fatal(format!("write TASK-460 other workbook failed: {error}"))
        })?;
        Ok(Self {
            parent,
            workbook_path,
            other_workbook_path,
            shadow_root,
        })
    }

    fn open_runner(
        &self,
        failure: Option<(BackendPoint, ErrorCode)>,
        save_behavior: SaveBehavior,
    ) -> PlatformResult<(ExcelComRunner, SharedEvents, ExcelWorkbookHandle)> {
        let events: SharedEvents = Arc::new(Mutex::new(Vec::new()));
        let backend_events = Arc::clone(&events);
        let runner = ExcelComRunner::spawn(move || {
            FakeScalarSaveComBackend::new(backend_events, failure, save_behavior)
        })?;
        runner.create_application()?;
        let workbook = runner.open_writable_for_save_helper(&self.workbook_path)?;
        clear_events(&events)?;
        Ok((runner, events, workbook))
    }

    fn shadow_store(&self) -> PlatformResult<ExcelSaveHelperShadowStore> {
        ExcelSaveHelperShadowStore::open(&self.shadow_root, MAX_SAVE_HELPER_SHADOW_BYTES)
    }

    fn cleanup(self, mut runners: Vec<ExcelComRunner>) -> PlatformResult<()> {
        for runner in &mut runners {
            runner.shutdown()?;
        }
        std::fs::remove_dir_all(&self.parent)
            .map_err(|error| test_fatal(format!("remove TASK-460 temp root failed: {error}")))
    }
}

fn text_request(workbook_path: &Path) -> PlatformResult<ExcelSaveHelperScalarSaveRequest> {
    ExcelSaveHelperScalarSaveRequest::new(
        workbook_path.to_string_lossy().into_owned(),
        ExcelHelperRangeSelector::A1 {
            worksheet: ExcelWorksheetSelector::Name("Sheet1".to_owned()),
            start_row: 1,
            start_column: 1,
            end_row: 1,
            end_column: 1,
        },
        ExcelSaveHelperScalar::Text(SECRET_CELL_TEXT.to_owned()),
    )
}

fn clear_events(events: &SharedEvents) -> PlatformResult<()> {
    events
        .lock()
        .map_err(|_| test_fatal("fake COM event lock was poisoned"))?
        .clear();
    Ok(())
}

fn event_names(events: &SharedEvents) -> PlatformResult<Vec<&'static str>> {
    events
        .lock()
        .map(|events| events.clone())
        .map_err(|_| test_fatal("fake COM event lock was poisoned"))
}

fn shadow_file_count(root: &Path) -> PlatformResult<usize> {
    let entries = std::fs::read_dir(root)
        .map_err(|error| test_fatal(format!("read TASK-460 shadow root failed: {error}")))?;
    let mut count = 0;
    for entry in entries {
        entry.map_err(|error| test_fatal(format!("read TASK-460 shadow entry failed: {error}")))?;
        count += 1;
    }
    Ok(count)
}

fn expect_failure<T>(result: PlatformResult<T>, label: &str) -> PlatformResult<PlatformError> {
    result
        .err()
        .ok_or_else(|| test_fatal(format!("{label} unexpectedly succeeded")))
}

fn test_fatal(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::Fatal, message)
}

#[test]
fn test_save_helper_scalar_save_runner_backend_executes_adr_order() -> PlatformResult<()> {
    let workspace = RunnerWorkspace::new()?;
    let (runner, events, workbook) = workspace.open_runner(None, SaveBehavior::ReplaceFile)?;
    let request = text_request(&workspace.workbook_path)?;
    let mut shadows = workspace.shadow_store()?;

    let receipt = runner.execute_save_helper_scalar_save_for_helper(
        "task-460-success",
        &request,
        &workbook,
        &mut shadows,
        Duration::from_millis(250),
    )?;

    assert_eq!(
        event_names(&events)?.as_slice(),
        &[
            "verify",
            "resolve",
            "fingerprint",
            "write",
            "save",
            "fingerprint"
        ]
    );
    assert_eq!(receipt.receipt_id(), "task-460-success");
    assert_eq!(
        receipt.workbook_path(),
        workbook.canonical_path().to_string_lossy()
    );
    assert_eq!(receipt.resolved_range().a1_address(), "$A$1");
    assert_eq!(receipt.resolved_range().rows(), 1);
    assert_eq!(receipt.resolved_range().columns(), 1);
    assert_eq!(receipt.resolved_range().cell_count(), 1);
    assert_eq!(receipt.scalar_kind(), "text");
    assert!(receipt.scalar_readback_verified());
    assert_ne!(
        receipt.workbook_fingerprint_before(),
        receipt.workbook_fingerprint_after()
    );
    assert_eq!(
        receipt.pre_file_sha256(),
        crate::digest::sha256_bytes_fingerprint(PRE_SAVE_BYTES)
    );
    assert_eq!(
        receipt.post_file_sha256(),
        crate::digest::sha256_bytes_fingerprint(POST_SAVE_BYTES)
    );
    assert_eq!(receipt.shadow_file_sha256(), receipt.pre_file_sha256());
    assert!(!receipt.shadow_id().is_empty());
    assert!(receipt.value2_sha256().starts_with("sha256:"));
    assert!(receipt.formula_sha256().starts_with("sha256:"));
    assert!(receipt.saved_at_utc() > 0);
    let debug_output = format!("{receipt:?}");
    assert!(
        !debug_output.contains(SECRET_CELL_TEXT),
        "receipt must not leak cell body"
    );
    assert!(
        !debug_output.contains(workspace.shadow_root.to_string_lossy().as_ref()),
        "receipt must not leak the physical shadow root"
    );
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 1);

    workspace.cleanup(vec![runner])
}

#[test]
fn test_save_helper_scalar_save_runner_backend_rejects_path_mismatch() -> PlatformResult<()> {
    let workspace = RunnerWorkspace::new()?;
    let (runner, events, workbook) = workspace.open_runner(None, SaveBehavior::ReplaceFile)?;
    let other_request = text_request(&workspace.other_workbook_path)?;
    let mut shadows = workspace.shadow_store()?;

    let error = expect_failure(
        runner.execute_save_helper_scalar_save_for_helper(
            "task-460-path-mismatch",
            &other_request,
            &workbook,
            &mut shadows,
            Duration::from_millis(250),
        ),
        "request/handle path mismatch",
    )?;

    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert!(event_names(&events)?.is_empty());
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 0);
    workspace.cleanup(vec![runner])
}

#[test]
fn test_save_helper_scalar_save_runner_backend_rejects_foreign_handle() -> PlatformResult<()> {
    let workspace = RunnerWorkspace::new()?;
    let (primary_runner, _primary_events, primary_workbook) =
        workspace.open_runner(None, SaveBehavior::ReplaceFile)?;
    let (foreign_runner, foreign_events, _foreign_workbook) =
        workspace.open_runner(None, SaveBehavior::ReplaceFile)?;
    let request = text_request(&workspace.workbook_path)?;
    let mut shadows = workspace.shadow_store()?;

    let error = expect_failure(
        foreign_runner.execute_save_helper_scalar_save_for_helper(
            "task-460-foreign-handle",
            &request,
            &primary_workbook,
            &mut shadows,
            Duration::from_millis(250),
        ),
        "foreign workbook handle",
    )?;

    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(event_names(&foreign_events)?.is_empty());
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 0);
    workspace.cleanup(vec![primary_runner, foreign_runner])
}

#[test]
fn test_save_helper_scalar_save_runner_backend_rejects_stale_handle() -> PlatformResult<()> {
    let workspace = RunnerWorkspace::new()?;
    let (runner, events, workbook) = workspace.open_runner(None, SaveBehavior::ReplaceFile)?;
    let request = text_request(&workspace.workbook_path)?;
    let mut shadows = workspace.shadow_store()?;
    runner.close_workbook(&workbook)?;
    clear_events(&events)?;

    let error = expect_failure(
        runner.execute_save_helper_scalar_save_for_helper(
            "task-460-stale-handle",
            &request,
            &workbook,
            &mut shadows,
            Duration::from_millis(250),
        ),
        "stale workbook handle",
    )?;

    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(event_names(&events)?.is_empty());
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 0);
    workspace.cleanup(vec![runner])
}

#[test]
fn test_save_helper_scalar_save_runner_backend_rejects_invalid_request_timeout()
-> PlatformResult<()> {
    let workspace = RunnerWorkspace::new()?;
    let (runner, events, workbook) = workspace.open_runner(None, SaveBehavior::ReplaceFile)?;
    let request = text_request(&workspace.workbook_path)?;
    let mut shadows = workspace.shadow_store()?;

    let request_error = expect_failure(
        runner.execute_save_helper_scalar_save_for_helper(
            "",
            &request,
            &workbook,
            &mut shadows,
            Duration::from_millis(250),
        ),
        "empty request id",
    )?;
    let timeout_error = expect_failure(
        runner.execute_save_helper_scalar_save_for_helper(
            "task-460-zero-timeout",
            &request,
            &workbook,
            &mut shadows,
            Duration::ZERO,
        ),
        "zero timeout",
    )?;

    assert_eq!(request_error.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(timeout_error.code(), ErrorCode::ToolInvalidArgs);
    assert!(event_names(&events)?.is_empty());
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 0);
    workspace.cleanup(vec![runner])
}

#[test]
fn test_save_helper_scalar_save_runner_backend_preserves_write_failure() -> PlatformResult<()> {
    let workspace = RunnerWorkspace::new()?;
    let (runner, events, workbook) = workspace.open_runner(
        Some((BackendPoint::WriteScalar, ErrorCode::VerifyFailed)),
        SaveBehavior::ReplaceFile,
    )?;
    let request = text_request(&workspace.workbook_path)?;
    let mut shadows = workspace.shadow_store()?;

    let error = expect_failure(
        runner.execute_save_helper_scalar_save_for_helper(
            "task-460-write-failure",
            &request,
            &workbook,
            &mut shadows,
            Duration::from_millis(250),
        ),
        "injected write failure",
    )?;

    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(
        event_names(&events)?.as_slice(),
        &["verify", "resolve", "fingerprint", "write"]
    );
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 1);
    assert_eq!(
        std::fs::read(&workspace.workbook_path).map_err(|error| {
            test_fatal(format!("read post-failure workbook failed: {error}"))
        })?,
        PRE_SAVE_BYTES
    );
    workspace.cleanup(vec![runner])
}

#[test]
fn test_save_helper_scalar_save_runner_backend_preserves_save_failure() -> PlatformResult<()> {
    let workspace = RunnerWorkspace::new()?;
    let (runner, events, workbook) = workspace.open_runner(
        Some((BackendPoint::SaveWorkbook, ErrorCode::PlatformPermission)),
        SaveBehavior::ReplaceFile,
    )?;
    let request = text_request(&workspace.workbook_path)?;
    let mut shadows = workspace.shadow_store()?;

    let error = expect_failure(
        runner.execute_save_helper_scalar_save_for_helper(
            "task-460-save-failure",
            &request,
            &workbook,
            &mut shadows,
            Duration::from_millis(250),
        ),
        "injected Save failure",
    )?;

    assert_eq!(error.code(), ErrorCode::PlatformPermission);
    assert_eq!(
        event_names(&events)?.as_slice(),
        &["verify", "resolve", "fingerprint", "write", "save"]
    );
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 1);
    workspace.cleanup(vec![runner])
}

#[test]
fn test_save_helper_scalar_save_runner_backend_post_digest_failure() -> PlatformResult<()> {
    let workspace = RunnerWorkspace::new()?;
    let (runner, events, workbook) = workspace.open_runner(None, SaveBehavior::DeleteFile)?;
    let request = text_request(&workspace.workbook_path)?;
    let mut shadows = workspace.shadow_store()?;

    let error = expect_failure(
        runner.execute_save_helper_scalar_save_for_helper(
            "task-460-post-digest-failure",
            &request,
            &workbook,
            &mut shadows,
            Duration::from_millis(60),
        ),
        "missing post-save workbook",
    )?;

    assert_eq!(error.code(), ErrorCode::TargetUnresponsive);
    assert_eq!(
        event_names(&events)?.as_slice(),
        &["verify", "resolve", "fingerprint", "write", "save"]
    );
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 1);
    assert!(!workspace.workbook_path.exists());
    workspace.cleanup(vec![runner])
}
