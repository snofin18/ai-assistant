//! Error and handle-binding tests for the save-helper scalar write/Save bridge.

use super::*;

type ScalarFixture = (
    ExcelComRunner,
    ScalarEvents,
    ExcelWorkbookHandle,
    std::path::PathBuf,
);

fn open_scalar_fixture(
    fail_write: Option<ErrorCode>,
    fail_save: Option<ErrorCode>,
) -> PlatformResult<ScalarFixture> {
    let (runner, events) = scalar_write_runner(fail_write, fail_save)?;
    let path = temporary_workbook()?;
    let workbook = open_writable_test_workbook(&runner, &path)?;
    Ok((runner, events, workbook, path))
}

fn close_scalar_fixture(
    mut runner: ExcelComRunner,
    workbook: &ExcelWorkbookHandle,
    path: &Path,
) -> PlatformResult<()> {
    runner.close_workbook(workbook)?;
    runner.shutdown()?;
    remove_test_workbook(path)
}

fn shutdown_scalar_runner(mut runner: ExcelComRunner, path: &Path) -> PlatformResult<()> {
    runner.shutdown()?;
    remove_test_workbook(path)
}

#[test]
fn test_runner_writes_scalar_readback_without_implicit_save() -> PlatformResult<()> {
    let (runner, events, workbook, path) = open_scalar_fixture(None, None)?;
    let expected = expected_two_by_two_range()?;
    let scalar = ExcelSaveHelperScalar::Text("TASK-458".to_owned());
    let readback = runner.write_save_helper_scalar_for_helper(
        &workbook,
        expected.clone(),
        a1_selector(1, 1, 2, 2),
        scalar.clone(),
    )?;
    assert_eq!(readback.resolved_range(), &expected);
    assert_eq!(readback.value2().mode(), ExcelReadMode::Value2);
    assert_eq!(readback.formula().mode(), ExcelReadMode::Formula);
    assert_eq!(readback.value2().rows(), 2);
    assert_eq!(readback.formula().columns(), 2);
    assert_eq!(readback.value2().cells().len(), 4);
    assert_eq!(
        scalar_events(&events)?.as_slice(),
        &[
            ScalarWriteEvent::Write(scalar.clone()),
            ScalarWriteEvent::Calculate,
            ScalarWriteEvent::ReadValue2,
            ScalarWriteEvent::ReadFormula,
        ]
    );
    runner.save_workbook_for_save_helper(&workbook)?;
    assert_eq!(
        scalar_events(&events)?.as_slice(),
        &[
            ScalarWriteEvent::Write(scalar),
            ScalarWriteEvent::Calculate,
            ScalarWriteEvent::ReadValue2,
            ScalarWriteEvent::ReadFormula,
            ScalarWriteEvent::Save,
        ]
    );
    close_scalar_fixture(runner, &workbook, &path)
}

#[test]
fn test_runner_rejects_expected_range_mismatch_before_write() -> PlatformResult<()> {
    let (runner, events, workbook, path) = open_scalar_fixture(None, None)?;
    let error = expect_failure(
        runner.write_save_helper_scalar_for_helper(
            &workbook,
            expected_two_by_two_range()?,
            a1_selector(1, 1, 2, 3),
            ExcelSaveHelperScalar::Text("TASK-458".to_owned()),
        ),
        "mismatched expected range",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert!(scalar_events(&events)?.is_empty());
    close_scalar_fixture(runner, &workbook, &path)
}

#[test]
fn test_runner_rejects_aggregate_readback_bound_before_backend() -> PlatformResult<()> {
    let (runner, events, workbook, path) = open_scalar_fixture(None, None)?;
    let error = expect_failure(
        runner.write_save_helper_scalar_for_helper(
            &workbook,
            expected_two_by_two_range()?,
            a1_selector(1, 1, 2, 2),
            ExcelSaveHelperScalar::Text("a".repeat(70_000)),
        ),
        "aggregate readback bound",
    )?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(scalar_events(&events)?.is_empty());
    close_scalar_fixture(runner, &workbook, &path)
}

#[test]
fn test_runner_rejects_invalid_scalar_and_selector_before_backend() -> PlatformResult<()> {
    let (runner, events, workbook, path) = open_scalar_fixture(None, None)?;
    let expected = expected_two_by_two_range()?;
    let scalar_error = expect_failure(
        runner.write_save_helper_scalar_for_helper(
            &workbook,
            expected.clone(),
            a1_selector(1, 1, 2, 2),
            ExcelSaveHelperScalar::Text("=A1".to_owned()),
        ),
        "formula-like scalar",
    )?;
    assert_eq!(scalar_error.code(), ErrorCode::ToolInvalidArgs);
    let selector_error = expect_failure(
        runner.write_save_helper_scalar_for_helper(
            &workbook,
            expected,
            a1_selector(1, 1, 4097, 1),
            ExcelSaveHelperScalar::Blank,
        ),
        "over-bound selector",
    )?;
    assert_eq!(selector_error.code(), ErrorCode::ToolInvalidArgs);
    assert!(scalar_events(&events)?.is_empty());
    close_scalar_fixture(runner, &workbook, &path)
}

#[test]
fn test_runner_rejects_foreign_handle_before_scalar_backend() -> PlatformResult<()> {
    let (first, first_events, first_workbook, first_path) = open_scalar_fixture(None, None)?;
    let (second, _second_events, second_workbook, second_path) = open_scalar_fixture(None, None)?;
    let error = expect_failure(
        first.write_save_helper_scalar_for_helper(
            &second_workbook,
            expected_two_by_two_range()?,
            a1_selector(1, 1, 2, 2),
            ExcelSaveHelperScalar::Boolean(true),
        ),
        "foreign workbook handle",
    )?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(scalar_events(&first_events)?.is_empty());
    close_scalar_fixture(first, &first_workbook, &first_path)?;
    second.close_workbook(&second_workbook)?;
    shutdown_scalar_runner(second, &second_path)
}

#[test]
fn test_runner_rejects_stale_handle_before_scalar_backend() -> PlatformResult<()> {
    let (runner, events, workbook, path) = open_scalar_fixture(None, None)?;
    runner.close_workbook(&workbook)?;
    let error = expect_failure(
        runner.write_save_helper_scalar_for_helper(
            &workbook,
            expected_two_by_two_range()?,
            a1_selector(1, 1, 2, 2),
            ExcelSaveHelperScalar::Boolean(true),
        ),
        "stale workbook handle",
    )?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(scalar_events(&events)?.is_empty());
    shutdown_scalar_runner(runner, &path)
}

#[test]
fn test_runner_rejects_foreign_handle_before_save_backend() -> PlatformResult<()> {
    let (first, first_events, first_workbook, first_path) = open_scalar_fixture(None, None)?;
    let (second, _second_events, second_workbook, second_path) = open_scalar_fixture(None, None)?;
    let error = expect_failure(
        first.save_workbook_for_save_helper(&second_workbook),
        "foreign workbook Save handle",
    )?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(scalar_events(&first_events)?.is_empty());
    close_scalar_fixture(first, &first_workbook, &first_path)?;
    second.close_workbook(&second_workbook)?;
    shutdown_scalar_runner(second, &second_path)
}

#[test]
fn test_runner_rejects_stale_handle_before_save_backend() -> PlatformResult<()> {
    let (runner, events, workbook, path) = open_scalar_fixture(None, None)?;
    runner.close_workbook(&workbook)?;
    let error = expect_failure(
        runner.save_workbook_for_save_helper(&workbook),
        "stale workbook Save handle",
    )?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(scalar_events(&events)?.is_empty());
    shutdown_scalar_runner(runner, &path)
}

#[test]
fn test_runner_preserves_scalar_write_error_without_save() -> PlatformResult<()> {
    let (runner, events, workbook, path) =
        open_scalar_fixture(Some(ErrorCode::TargetUnresponsive), None)?;
    let error = expect_failure(
        runner.write_save_helper_scalar_for_helper(
            &workbook,
            expected_two_by_two_range()?,
            a1_selector(1, 1, 2, 2),
            ExcelSaveHelperScalar::Number(42.0),
        ),
        "injected write failure",
    )?;
    assert_eq!(error.code(), ErrorCode::TargetUnresponsive);
    assert_eq!(
        scalar_events(&events)?.as_slice(),
        &[ScalarWriteEvent::Write(ExcelSaveHelperScalar::Number(42.0))]
    );
    close_scalar_fixture(runner, &workbook, &path)
}

#[test]
fn test_runner_preserves_save_error() -> PlatformResult<()> {
    let (runner, events, workbook, path) = open_scalar_fixture(None, Some(ErrorCode::Fatal))?;
    let error = expect_failure(
        runner.save_workbook_for_save_helper(&workbook),
        "injected save failure",
    )?;
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert_eq!(
        scalar_events(&events)?.as_slice(),
        &[ScalarWriteEvent::Save]
    );
    close_scalar_fixture(runner, &workbook, &path)
}
