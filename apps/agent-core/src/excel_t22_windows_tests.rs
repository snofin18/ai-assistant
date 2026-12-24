//! Unit tests for the Windows concrete Excel T2.2 helper-port adapter.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use assistant_platform_api::PlatformError;
use assistant_platform_windows::excel_save_helper_client::{
    ExcelSaveHelperConfig, ExcelSaveHelperNamedRangeScope, ExcelSaveHelperPhase,
    ExcelSaveHelperProcessIdentity, ExcelSaveHelperScalar, ExcelSaveHelperSelector,
    ExcelSaveHelperWorksheetSelector,
};
use assistant_protocol::ErrorCode;

use super::*;

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);

struct TestPortFixture {
    root: PathBuf,
    config: ExcelSaveHelperConfig,
    workbook_path: PathBuf,
}

impl TestPortFixture {
    fn new() -> Result<Self, String> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let temp_root = fs::canonicalize(std::env::temp_dir())
            .map_err(|error| format!("failed to canonicalize temp root: {error}"))?;
        let root = temp_root.join(format!(
            "assistant-task477-agent-core-{}-{sequence}",
            std::process::id()
        ));
        let journal_root = root.join("journals");
        let shadow_root = root.join("shadows");
        let workbook_path = root.join("workbook.xlsx");
        fs::create_dir_all(&journal_root)
            .map_err(|error| format!("failed to create journal root: {error}"))?;
        fs::create_dir_all(&shadow_root)
            .map_err(|error| format!("failed to create shadow root: {error}"))?;
        fs::write(&workbook_path, b"task477-port-fixture")
            .map_err(|error| format!("failed to create workbook fixture: {error}"))?;
        let current_exe = std::env::current_exe()
            .map_err(|error| format!("failed to locate current test executable: {error}"))?;
        let config = ExcelSaveHelperConfig::new(
            &current_exe,
            &current_exe,
            &journal_root,
            &shadow_root,
            Duration::from_secs(1),
        )
        .map_err(|error| error.to_string())?;
        Ok(Self {
            root,
            config,
            workbook_path,
        })
    }
}

impl Drop for TestPortFixture {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.root).is_err() {
            // Cleanup remains best effort after the assertion result is fixed.
        }
    }
}

fn require_send<T: Send>(value: T) -> T {
    value
}

fn require_send_sync<T: Send + Sync>(value: T) -> T {
    value
}

fn new_boxed_port(fixture: &TestPortFixture) -> Result<Box<dyn ExcelT22HelperPort>, String> {
    let port = require_send(
        WindowsExcelT22CompositionRoot::helper_port(fixture.config.clone())
            .map_err(|error| error.to_string())?,
    );
    Ok(Box::new(port))
}

#[test]
fn test_windows_port_worker_rejects_invalid_identity_and_launch_failure() -> Result<(), String> {
    let token_source = require_send_sync(WindowsExcelT22CompositionRoot::token_source());
    assert_eq!(
        token_source.next_token().map(|token| token.len() >= 32),
        Ok(true)
    );

    let fixture = TestPortFixture::new()?;
    let mut boxed = new_boxed_port(&fixture)?;
    assert_eq!(boxed.phase(), None);

    let Err(empty_identity) =
        boxed.start_and_open_writable("   ", "session-1", &fixture.workbook_path)
    else {
        return Err("blank task id unexpectedly reached helper launch".to_owned());
    };
    assert_eq!(empty_identity.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(boxed.phase(), None);

    let control_identity = "task\n477";
    let Err(control_error) =
        boxed.start_and_open_writable(control_identity, "session-1", &fixture.workbook_path)
    else {
        return Err("control-character task id unexpectedly reached helper launch".to_owned());
    };
    assert_eq!(control_error.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(boxed.phase(), None);

    let oversized_identity = "t".repeat(257);
    let Err(oversized_error) =
        boxed.start_and_open_writable(&oversized_identity, "session-1", &fixture.workbook_path)
    else {
        return Err("oversized task id unexpectedly reached helper launch".to_owned());
    };
    assert_eq!(oversized_error.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(boxed.phase(), None);

    let Err(launch_error) =
        boxed.start_and_open_writable("task-477", "session-477", &fixture.workbook_path)
    else {
        return Err(
            "non-helper test executable unexpectedly completed a helper handshake".to_owned(),
        );
    };
    assert!(matches!(
        launch_error.code(),
        ErrorCode::ToolInvalidArgs | ErrorCode::TargetUnresponsive
    ));
    assert_eq!(boxed.phase(), None);
    drop(boxed);

    let replacement = WindowsExcelT22CompositionRoot::helper_port(fixture.config.clone())
        .map_err(|error| error.to_string())?;
    assert_eq!(replacement.phase(), None);
    Ok(())
}

#[test]
fn test_windows_port_worker_dispatches_sessionless_commands_and_drops() -> Result<(), String> {
    let fixture = TestPortFixture::new()?;
    let mut boxed = new_boxed_port(&fixture)?;
    let selector = ExcelT22Selector::A1 {
        worksheet: ExcelT22WorksheetSelector::Ordinal(1),
        start_row: 1,
        start_column: 1,
        end_row: 1,
        end_column: 1,
    };
    let Err(save_error) =
        boxed.execute_scalar_save(&fixture.workbook_path, &selector, &ExcelT22Scalar::Blank)
    else {
        return Err("sessionless scalar save unexpectedly succeeded".to_owned());
    };
    assert_eq!(save_error.code(), ErrorCode::ToolInvalidArgs);
    let Err(rollback_error) = boxed.rollback() else {
        return Err("sessionless rollback unexpectedly succeeded".to_owned());
    };
    assert_eq!(rollback_error.code(), ErrorCode::ToolInvalidArgs);
    let Err(finalize_error) = boxed.finalize_saved(&fixture.workbook_path) else {
        return Err("sessionless finalize unexpectedly succeeded".to_owned());
    };
    assert_eq!(finalize_error.code(), ErrorCode::ToolInvalidArgs);
    let Err(close_error) = boxed.close() else {
        return Err("sessionless close unexpectedly succeeded".to_owned());
    };
    assert_eq!(close_error.code(), ErrorCode::ToolInvalidArgs);
    let Err(shutdown_error) = boxed.shutdown() else {
        return Err("sessionless shutdown unexpectedly succeeded".to_owned());
    };
    assert_eq!(shutdown_error.code(), ErrorCode::ToolInvalidArgs);
    let Err(terminate_error) = boxed.terminate() else {
        return Err("sessionless terminate unexpectedly succeeded".to_owned());
    };
    assert_eq!(terminate_error.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(boxed.phase(), None);
    drop(boxed);
    Ok(())
}

#[test]
fn test_helper_journal_ids_are_deterministic_nonzero_and_domain_separated() {
    let first = WindowsExcelT22CompositionRoot::journal_ids("task-1", "toolbus-1");
    assert_eq!(
        first,
        (2_121_312_252_140_669_764, 2_817_378_308_791_949_740)
    );
    assert_eq!(
        first,
        WindowsExcelT22CompositionRoot::journal_ids("task-1", "toolbus-1")
    );
    assert_ne!(first.0, 0);
    assert_ne!(first.1, 0);
    assert_ne!(first.0, first.1);
    assert_ne!(
        first,
        WindowsExcelT22CompositionRoot::journal_ids("task-2", "toolbus-1")
    );
    assert_ne!(
        first,
        WindowsExcelT22CompositionRoot::journal_ids("task-1", "toolbus-2")
    );
    let maximum = WindowsExcelT22CompositionRoot::journal_ids(&"t".repeat(256), &"s".repeat(256));
    assert_ne!(maximum.0, 0);
    assert_ne!(maximum.1, 0);
    assert_ne!(maximum.0, maximum.1);
}

#[test]
fn test_map_selector_preserves_all_closed_variants() {
    let a1 = ExcelT22Selector::A1 {
        worksheet: ExcelT22WorksheetSelector::Name("Sheet1".to_owned()),
        start_row: 1,
        start_column: 2,
        end_row: 3,
        end_column: 4,
    };
    assert_eq!(
        map_selector(&a1),
        ExcelSaveHelperSelector::A1 {
            worksheet: ExcelSaveHelperWorksheetSelector::Name("Sheet1".to_owned()),
            start_row: 1,
            start_column: 2,
            end_row: 3,
            end_column: 4,
        }
    );
    let ordinal = ExcelT22Selector::A1 {
        worksheet: ExcelT22WorksheetSelector::Ordinal(2),
        start_row: 5,
        start_column: 6,
        end_row: 5,
        end_column: 6,
    };
    assert_eq!(
        map_selector(&ordinal),
        ExcelSaveHelperSelector::A1 {
            worksheet: ExcelSaveHelperWorksheetSelector::Ordinal(2),
            start_row: 5,
            start_column: 6,
            end_row: 5,
            end_column: 6,
        }
    );
    let workbook_name = ExcelT22Selector::NamedRange {
        name: "SalesData".to_owned(),
        scope: ExcelT22NamedRangeScope::Workbook,
    };
    assert_eq!(
        map_selector(&workbook_name),
        ExcelSaveHelperSelector::NamedRange {
            name: "SalesData".to_owned(),
            scope: ExcelSaveHelperNamedRangeScope::Workbook,
        }
    );
    let worksheet_name = ExcelT22Selector::NamedRange {
        name: "SalesData".to_owned(),
        scope: ExcelT22NamedRangeScope::Worksheet("Sheet1".to_owned()),
    };
    assert_eq!(
        map_selector(&worksheet_name),
        ExcelSaveHelperSelector::NamedRange {
            name: "SalesData".to_owned(),
            scope: ExcelSaveHelperNamedRangeScope::Worksheet("Sheet1".to_owned()),
        }
    );
}

#[test]
fn test_map_scalar_preserves_all_closed_variants() {
    assert_eq!(
        map_scalar(&ExcelT22Scalar::Blank),
        ExcelSaveHelperScalar::Blank
    );
    assert_eq!(
        map_scalar(&ExcelT22Scalar::Boolean(true)),
        ExcelSaveHelperScalar::Boolean(true)
    );
    assert_eq!(
        map_scalar(&ExcelT22Scalar::Number(42.5)),
        ExcelSaveHelperScalar::Number(42.5)
    );
    assert_eq!(
        map_scalar(&ExcelT22Scalar::Text("verified".to_owned())),
        ExcelSaveHelperScalar::Text("verified".to_owned())
    );
}

#[test]
fn test_map_phase_covers_every_public_client_phase() {
    assert_eq!(
        map_phase(ExcelSaveHelperPhase::Starting),
        ExcelT22HelperPhase::Open
    );
    assert_eq!(
        map_phase(ExcelSaveHelperPhase::Open),
        ExcelT22HelperPhase::Open
    );
    assert_eq!(
        map_phase(ExcelSaveHelperPhase::Writing),
        ExcelT22HelperPhase::Writing
    );
    assert_eq!(
        map_phase(ExcelSaveHelperPhase::Saved),
        ExcelT22HelperPhase::Saved
    );
    assert_eq!(
        map_phase(ExcelSaveHelperPhase::Closing),
        ExcelT22HelperPhase::Closing
    );
    assert_eq!(
        map_phase(ExcelSaveHelperPhase::Terminal),
        ExcelT22HelperPhase::Terminal
    );
}

#[test]
fn test_map_identity_preserves_complete_identity_and_rejects_invalid() -> Result<(), String> {
    let identity = ExcelSaveHelperProcessIdentity {
        process_id: 477,
        start_time_100ns: 477_001,
        executable_path: r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE".to_owned(),
    };
    let mapped = map_identity(&identity).map_err(|error| error.to_string())?;
    let expected = ExcelT22ProcessIdentity::new(
        477,
        477_001,
        r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE",
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(mapped, expected);

    let invalid = ExcelSaveHelperProcessIdentity {
        process_id: 0,
        start_time_100ns: 477_001,
        executable_path: "relative.exe".to_owned(),
    };
    assert_eq!(
        map_identity(&invalid).err().map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
    Ok(())
}

#[test]
fn test_map_platform_error_preserves_code_and_sanitizes_private_details() {
    let source = PlatformError::new(
        ErrorCode::VerifyFailed,
        r"helper pid 477 failed under C:\private\assistant-excel-save-helper.exe",
    );
    let error = map_platform_error("Excel helper scalar save", &source);
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(error.message(), "Excel helper scalar save failed");
    assert!(!error.message().contains("477"));
    assert!(!error.message().contains(r"C:\private"));
}

#[test]
fn test_combine_open_cleanup_failure_always_returns_fatal() {
    let primary = ExcelT22Error::new(ErrorCode::ToolInvalidArgs, "open input failed");
    let cleanup = ExcelT22Error::new(ErrorCode::TargetUnresponsive, "termination timed out");
    let combined = combine_open_cleanup_failure(&primary, &cleanup);
    assert_eq!(combined.code(), ErrorCode::Fatal);
    assert!(combined.message().contains("open input failed"));
    assert!(combined.message().contains("termination timed out"));
}

#[test]
fn test_windows_token_source_generates_bounded_unique_tokens() -> Result<(), String> {
    let source = WindowsExcelT22CompositionRoot::token_source();
    let first = source.next_token().map_err(|error| error.to_string())?;
    let second = source.next_token().map_err(|error| error.to_string())?;
    assert!((32..=128).contains(&first.len()));
    assert!(
        first
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    );
    assert_ne!(first, second);
    Ok(())
}

#[test]
fn test_ensure_closing_rejects_unexpected_phase() {
    assert_eq!(
        ensure_closing(ExcelSaveHelperPhase::Closing, "rollback"),
        Ok(())
    );
    assert_eq!(
        ensure_closing(ExcelSaveHelperPhase::Saved, "rollback")
            .err()
            .map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
}
