//! Runner-thread tests for the doc-hidden save-helper range bridge.

use super::super::*;
use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEST_WORKBOOK: AtomicU64 = AtomicU64::new(1);

struct ResolutionBackend {
    calls: Arc<AtomicU64>,
    error_code: Option<ErrorCode>,
    created: bool,
    opened: bool,
}

impl ResolutionBackend {
    fn new(calls: Arc<AtomicU64>, error_code: Option<ErrorCode>) -> Self {
        Self {
            calls,
            error_code,
            created: false,
            opened: false,
        }
    }
}

impl ExcelComBackend for ResolutionBackend {
    fn create_application(&mut self) -> PlatformResult<()> {
        if self.created {
            return Err(runner_protocol_error(
                "fake resolution backend was already created",
            ));
        }
        self.created = true;
        Ok(())
    }

    fn application_identity(&mut self) -> PlatformResult<ExcelOwnedProcessIdentity> {
        if !self.created {
            return Err(runner_protocol_error(
                "fake resolution backend was not created",
            ));
        }
        ExcelOwnedProcessIdentity::new(
            4242,
            4242,
            r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE".to_owned(),
        )
    }

    fn open_read_only(&mut self, _path: &Path) -> PlatformResult<()> {
        if !self.created || self.opened {
            return Err(runner_protocol_error(
                "fake resolution backend cannot open a workbook in its current state",
            ));
        }
        self.opened = true;
        Ok(())
    }

    fn resolve_save_helper_range(
        &mut self,
        selector: &ExcelHelperRangeSelector,
    ) -> PlatformResult<ExcelResolvedSaveRange> {
        if !self.opened {
            return Err(runner_protocol_error(
                "fake resolution backend has no open workbook",
            ));
        }
        self.calls.fetch_add(1, Ordering::Relaxed);
        if let Some(error_code) = self.error_code {
            return Err(PlatformError::new(
                error_code,
                "injected save-helper resolution failure",
            ));
        }
        match selector {
            ExcelHelperRangeSelector::A1 {
                start_row: 1,
                start_column: 1,
                end_row: 2,
                end_column: 2,
                ..
            } => ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 2, 2),
            _ => Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "unexpected selector reached the fake backend",
            )),
        }
    }

    fn verify_ownership(&self, _identity: &ExcelOwnedProcessIdentity) -> PlatformResult<()> {
        if self.created {
            Ok(())
        } else {
            Err(runner_protocol_error(
                "fake resolution backend has no owned application",
            ))
        }
    }

    fn close_workbook(&mut self) -> PlatformResult<()> {
        if !self.opened {
            return Err(runner_protocol_error(
                "fake resolution backend has no workbook to close",
            ));
        }
        self.opened = false;
        Ok(())
    }

    fn quit_application(&mut self) -> PlatformResult<()> {
        if !self.created {
            return Err(runner_protocol_error(
                "fake resolution backend has no application to quit",
            ));
        }
        self.created = false;
        Ok(())
    }
}

fn temporary_workbook() -> PlatformResult<PathBuf> {
    let sequence = NEXT_TEST_WORKBOOK.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "assistant-task456-{}-{sequence}.xlsx",
        std::process::id()
    ));
    std::fs::write(&path, b"task456 fake workbook")
        .map_err(|error| runner_protocol_error(format!("write test workbook: {error}")))?;
    Ok(path)
}

fn open_test_workbook(runner: &ExcelComRunner, path: &Path) -> PlatformResult<ExcelWorkbookHandle> {
    runner.create_application()?;
    runner.open_read_only(path)
}

fn a1_selector(
    start_row: u32,
    start_column: u32,
    end_row: u32,
    end_column: u32,
) -> ExcelHelperRangeSelector {
    ExcelHelperRangeSelector::A1 {
        worksheet: ExcelWorksheetSelector::Name("Sheet1".to_owned()),
        start_row,
        start_column,
        end_row,
        end_column,
    }
}

#[test]
fn test_runner_resolves_scoped_save_helper_range_on_worker() -> PlatformResult<()> {
    let calls = Arc::new(AtomicU64::new(0));
    let backend_calls = Arc::clone(&calls);
    let mut runner = ExcelComRunner::spawn(move || ResolutionBackend::new(backend_calls, None))?;
    let path = temporary_workbook()?;
    let workbook = open_test_workbook(&runner, &path)?;

    let resolved =
        runner.resolve_save_helper_range_for_helper(&workbook, a1_selector(1, 1, 2, 2))?;
    assert_eq!(resolved.worksheet_name(), "Sheet1");
    assert_eq!(resolved.a1_address(), "$A$1:$B$2");
    assert_eq!(resolved.rows(), 2);
    assert_eq!(resolved.columns(), 2);
    assert_eq!(resolved.cell_count(), 4);
    assert_eq!(calls.load(Ordering::Relaxed), 1);

    runner.close_workbook(&workbook)?;
    runner.shutdown()?;
    std::fs::remove_file(&path)
        .map_err(|error| runner_protocol_error(format!("remove test workbook: {error}")))?;
    Ok(())
}

#[test]
fn test_runner_rejects_invalid_selector_before_backend_dispatch() -> PlatformResult<()> {
    let calls = Arc::new(AtomicU64::new(0));
    let backend_calls = Arc::clone(&calls);
    let mut runner = ExcelComRunner::spawn(move || ResolutionBackend::new(backend_calls, None))?;
    let path = temporary_workbook()?;
    let workbook = open_test_workbook(&runner, &path)?;

    let error = runner
        .resolve_save_helper_range_for_helper(&workbook, a1_selector(1, 1, 4097, 1))
        .err()
        .ok_or_else(|| runner_protocol_error("over-bound selector was accepted"))?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(calls.load(Ordering::Relaxed), 0);

    runner.close_workbook(&workbook)?;
    runner.shutdown()?;
    std::fs::remove_file(&path)
        .map_err(|error| runner_protocol_error(format!("remove test workbook: {error}")))?;
    Ok(())
}

#[test]
fn test_runner_preserves_backend_resolution_error() -> PlatformResult<()> {
    let calls = Arc::new(AtomicU64::new(0));
    let backend_calls = Arc::clone(&calls);
    let mut runner = ExcelComRunner::spawn(move || {
        ResolutionBackend::new(backend_calls, Some(ErrorCode::TargetNotFound))
    })?;
    let path = temporary_workbook()?;
    let workbook = open_test_workbook(&runner, &path)?;

    let error = runner
        .resolve_save_helper_range_for_helper(
            &workbook,
            ExcelHelperRangeSelector::NamedRange {
                name: "Missing".to_owned(),
                scope: ExcelNamedRangeScope::Workbook,
            },
        )
        .err()
        .ok_or_else(|| runner_protocol_error("backend error was swallowed"))?;
    assert_eq!(error.code(), ErrorCode::TargetNotFound);
    assert_eq!(calls.load(Ordering::Relaxed), 1);

    runner.close_workbook(&workbook)?;
    runner.shutdown()?;
    std::fs::remove_file(&path)
        .map_err(|error| runner_protocol_error(format!("remove test workbook: {error}")))?;
    Ok(())
}

#[test]
fn test_runner_rejects_foreign_workbook_handle_before_backend() -> PlatformResult<()> {
    let own_calls = Arc::new(AtomicU64::new(0));
    let own_calls_ref = Arc::clone(&own_calls);
    let mut owner = ExcelComRunner::spawn(move || ResolutionBackend::new(own_calls_ref, None))?;
    let foreign_calls = Arc::new(AtomicU64::new(0));
    let foreign_calls_ref = Arc::clone(&foreign_calls);
    let runner = ExcelComRunner::spawn(move || ResolutionBackend::new(foreign_calls_ref, None))?;
    let path = temporary_workbook()?;
    let workbook = open_test_workbook(&owner, &path)?;

    let error = runner
        .resolve_save_helper_range_for_helper(&workbook, a1_selector(1, 1, 2, 2))
        .err()
        .ok_or_else(|| runner_protocol_error("foreign workbook handle was accepted"))?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(foreign_calls.load(Ordering::Relaxed), 0);

    owner.close_workbook(&workbook)?;
    owner.shutdown()?;
    std::fs::remove_file(&path)
        .map_err(|error| runner_protocol_error(format!("remove test workbook: {error}")))?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
enum ScalarWriteEvent {
    Write(ExcelSaveHelperScalar),
    Calculate,
    ReadValue2,
    ReadFormula,
    Save,
}

type ScalarEvents = Arc<std::sync::Mutex<Vec<ScalarWriteEvent>>>;

struct ScalarWriteBackend {
    events: ScalarEvents,
    fail_write: Option<ErrorCode>,
    fail_save: Option<ErrorCode>,
    created: bool,
    opened: bool,
}

impl ScalarWriteBackend {
    fn new(
        events: ScalarEvents,
        fail_write: Option<ErrorCode>,
        fail_save: Option<ErrorCode>,
    ) -> Self {
        Self {
            events,
            fail_write,
            fail_save,
            created: false,
            opened: false,
        }
    }
}

impl ExcelComBackend for ScalarWriteBackend {
    fn create_application(&mut self) -> PlatformResult<()> {
        self.created = true;
        Ok(())
    }

    fn application_identity(&mut self) -> PlatformResult<ExcelOwnedProcessIdentity> {
        ExcelOwnedProcessIdentity::new(
            458,
            458,
            r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE".to_owned(),
        )
    }

    fn open_writable(&mut self, _path: &Path) -> PlatformResult<()> {
        if !self.created || self.opened {
            return Err(runner_protocol_error(
                "fake scalar-write backend cannot open a workbook in its current state",
            ));
        }
        self.opened = true;
        Ok(())
    }

    fn write_save_helper_scalar(
        &mut self,
        expected: &ExcelResolvedSaveRange,
        selector: &ExcelHelperRangeSelector,
        scalar: &ExcelSaveHelperScalar,
    ) -> PlatformResult<ExcelSaveHelperScalarReadback> {
        if !self.opened {
            return Err(runner_protocol_error(
                "fake scalar-write backend has no open workbook",
            ));
        }
        let resolved = resolved_from_test_selector(selector)?;
        require_resolved_range_match(expected, &resolved)?;
        push_scalar_event(&self.events, ScalarWriteEvent::Write(scalar.clone()))?;
        if let Some(code) = self.fail_write {
            return Err(PlatformError::new(code, "injected scalar write failure"));
        }
        push_scalar_event(&self.events, ScalarWriteEvent::Calculate)?;
        let value2 = scalar_snapshot(
            ExcelReadMode::Value2,
            expected.rows(),
            expected.columns(),
            expected.a1_address(),
        )?;
        push_scalar_event(&self.events, ScalarWriteEvent::ReadValue2)?;
        let formula = scalar_snapshot(
            ExcelReadMode::Formula,
            expected.rows(),
            expected.columns(),
            expected.a1_address(),
        )?;
        push_scalar_event(&self.events, ScalarWriteEvent::ReadFormula)?;
        ExcelSaveHelperScalarReadback::new(resolved, value2, formula)
    }

    fn save_workbook_for_save_helper(&mut self) -> PlatformResult<()> {
        if !self.opened {
            return Err(runner_protocol_error(
                "fake scalar-write backend has no workbook to save",
            ));
        }
        push_scalar_event(&self.events, ScalarWriteEvent::Save)?;
        if let Some(code) = self.fail_save {
            return Err(PlatformError::new(code, "injected save failure"));
        }
        Ok(())
    }

    fn close_workbook(&mut self) -> PlatformResult<()> {
        self.opened = false;
        Ok(())
    }

    fn quit_application(&mut self) -> PlatformResult<()> {
        self.created = false;
        Ok(())
    }
}

fn scalar_snapshot(
    mode: ExcelReadMode,
    rows: u32,
    columns: u32,
    address: &str,
) -> PlatformResult<ExcelRangeSnapshot> {
    let mut cells = Vec::new();
    for row in 1..=rows {
        for column in 1..=columns {
            cells.push(ExcelRuntimeCell::new(
                row,
                column,
                ExcelCellValueType::Number,
                "1".to_owned(),
            )?);
        }
    }
    ExcelRangeSnapshot::new(address.to_owned(), rows, columns, mode, cells)
}

fn resolved_from_test_selector(
    selector: &ExcelHelperRangeSelector,
) -> PlatformResult<ExcelResolvedSaveRange> {
    match selector {
        ExcelHelperRangeSelector::A1 {
            start_row,
            start_column,
            end_row,
            end_column,
            ..
        } => {
            let rows = end_row
                .checked_sub(*start_row)
                .and_then(|difference| difference.checked_add(1))
                .ok_or_else(|| runner_protocol_error("inverted test selector rows"))?;
            let columns = end_column
                .checked_sub(*start_column)
                .and_then(|difference| difference.checked_add(1))
                .ok_or_else(|| runner_protocol_error("inverted test selector columns"))?;
            ExcelResolvedSaveRange::new(
                "Sheet1".to_owned(),
                *start_row,
                *start_column,
                rows,
                columns,
            )
        }
        ExcelHelperRangeSelector::NamedRange { .. } => {
            ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 2, 2)
        }
    }
}

fn scalar_write_runner(
    fail_write: Option<ErrorCode>,
    fail_save: Option<ErrorCode>,
) -> PlatformResult<(ExcelComRunner, ScalarEvents)> {
    let events = Arc::new(std::sync::Mutex::new(Vec::new()));
    let backend_events = Arc::clone(&events);
    let runner = ExcelComRunner::spawn(move || {
        ScalarWriteBackend::new(backend_events, fail_write, fail_save)
    })?;
    Ok((runner, events))
}

fn open_writable_test_workbook(
    runner: &ExcelComRunner,
    path: &Path,
) -> PlatformResult<ExcelWorkbookHandle> {
    runner.create_application()?;
    runner.open_writable_for_save_helper(path)
}

fn expected_two_by_two_range() -> PlatformResult<ExcelResolvedSaveRange> {
    ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 2, 2)
}

fn push_scalar_event(events: &ScalarEvents, event: ScalarWriteEvent) -> PlatformResult<()> {
    events
        .lock()
        .map_err(|_| PlatformError::new(ErrorCode::Fatal, "scalar event lock poisoned"))?
        .push(event);
    Ok(())
}

fn scalar_events(events: &ScalarEvents) -> PlatformResult<Vec<ScalarWriteEvent>> {
    events
        .lock()
        .map(|guard| guard.clone())
        .map_err(|_| PlatformError::new(ErrorCode::Fatal, "scalar event lock poisoned"))
}

fn expect_failure<T>(result: PlatformResult<T>, context: &str) -> PlatformResult<PlatformError> {
    result
        .err()
        .ok_or_else(|| runner_protocol_error(format!("{context} was accepted")))
}

fn remove_test_workbook(path: &Path) -> PlatformResult<()> {
    std::fs::remove_file(path)
        .map_err(|error| runner_protocol_error(format!("remove test workbook: {error}")))
}

#[path = "excel_com_runner_save_helper_scalar_runner_tests.rs"]
mod scalar_runner_tests;
