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
