//! Unit tests for the binary-private Windows Excel T2.2 wired runtime.

use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use assistant_platform_api::{ErrorCode, RecoveryMode};
use assistant_platform_windows::excel_save_helper_client::ExcelSaveHelperConfig;
use serde_json::Map;

use super::{
    WindowsExcelT22CompositionRoot, WindowsExcelT22WiredCall, WindowsExcelT22WiredRuntime,
    parse_runtime_check_options,
};
use assistant_agent_core::excel_t22::ExcelT22TaskDisposition;

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);

struct TestWorkspace {
    root: PathBuf,
    journal_root: PathBuf,
    shadow_root: PathBuf,
    current_exe: PathBuf,
}

impl TestWorkspace {
    fn new() -> Result<Self, Box<dyn Error>> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let temp_root = fs::canonicalize(std::env::temp_dir())?;
        let root = temp_root.join(format!(
            "assistant-task478-runtime-{}-{sequence}",
            std::process::id()
        ));
        let journal_root = root.join("journals");
        let shadow_root = root.join("shadows");
        fs::create_dir_all(&journal_root)?;
        fs::create_dir_all(&shadow_root)?;
        let current_exe = fs::canonicalize(std::env::current_exe()?)?;
        Ok(Self {
            root,
            journal_root,
            shadow_root,
            current_exe,
        })
    }

    fn config(&self) -> Result<ExcelSaveHelperConfig, Box<dyn Error>> {
        Ok(ExcelSaveHelperConfig::new(
            &self.current_exe,
            &self.current_exe,
            &self.journal_root,
            &self.shadow_root,
            Duration::from_secs(1),
        )?)
    }

    fn runtime(&self) -> Result<WindowsExcelT22WiredRuntime, Box<dyn Error>> {
        Ok(WindowsExcelT22WiredRuntime::new(self.config()?)?)
    }
}

impl Drop for TestWorkspace {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.root).is_err() {
            // Test cleanup remains best effort after the assertion result is fixed.
        }
    }
}

fn test_error(message: &str) -> Box<dyn Error> {
    Box::new(std::io::Error::other(message.to_owned()))
}

#[tokio::test]
async fn test_wired_runtime_startup_and_empty_task_end_are_clean() -> Result<(), Box<dyn Error>> {
    let workspace = TestWorkspace::new()?;
    let runtime = workspace.runtime()?;
    let startup = runtime.startup_recovery().await?;
    assert!(startup.is_clean());
    assert!(startup.journals().is_empty());

    let call = WindowsExcelT22WiredCall::new("task-478-clean", "toolbus-478-clean", None)?;
    runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::CancelUnsaved)
        .await?;
    let shutdown = runtime.shutdown_recovery().await?;
    assert!(shutdown.is_clean());
    Ok(())
}

#[test]
fn test_wired_runtime_task_end_request_uses_decimal_domain_mapping() -> Result<(), Box<dyn Error>> {
    let workspace = TestWorkspace::new()?;
    let runtime = workspace.runtime()?;
    let call = WindowsExcelT22WiredCall::new("task-478-map", "toolbus-478-map", None)?;
    let request = runtime.task_end_request(&call)?;
    let expected = WindowsExcelT22CompositionRoot::journal_ids("task-478-map", "toolbus-478-map");
    match request.mode() {
        RecoveryMode::TaskEnd {
            task_id,
            session_id,
        } => {
            assert_eq!(task_id, &expected.0.to_string());
            assert_eq!(session_id, &expected.1.to_string());
        }
        _ => return Err(test_error("task-end request used the wrong recovery mode")),
    }
    Ok(())
}

#[tokio::test]
async fn test_wired_runtime_recovery_failure_blocks_handler_gate() -> Result<(), Box<dyn Error>> {
    let workspace = TestWorkspace::new()?;
    fs::write(workspace.journal_root.join("malformed.json"), b"not-json")?;
    let runtime = workspace.runtime()?;
    let call = WindowsExcelT22WiredCall::new("task-478-blocked", "toolbus-478-blocked", None)?;

    let error = runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::CancelUnsaved)
        .await
        .err()
        .ok_or_else(|| test_error("malformed journal unexpectedly allowed clean task-end"))?;
    assert_eq!(error.code(), ErrorCode::Transient);
    assert_eq!(error.message(), "Excel T2.2 task-end recovery failed");

    let blocked = runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::CancelUnsaved)
        .await
        .err()
        .ok_or_else(|| test_error("blocked gate unexpectedly accepted another task-end"))?;
    assert_eq!(blocked.code(), ErrorCode::Fatal);
    Ok(())
}

#[tokio::test]
async fn test_wired_runtime_startup_failure_blocks_all_new_work() -> Result<(), Box<dyn Error>> {
    let workspace = TestWorkspace::new()?;
    fs::write(workspace.journal_root.join("malformed.json"), b"not-json")?;
    let runtime = workspace.runtime()?;
    let call = WindowsExcelT22WiredCall::new("task-478-startup", "toolbus-478-startup", None)?;

    let startup_error = runtime
        .startup_recovery()
        .await
        .err()
        .ok_or_else(|| test_error("malformed journal unexpectedly allowed clean startup"))?;
    assert_eq!(startup_error.code(), ErrorCode::Transient);

    let open_error = runtime
        .open_writable(&call, &Map::new())
        .err()
        .ok_or_else(|| test_error("blocked runtime unexpectedly accepted open-writable"))?;
    assert_eq!(open_error.code(), ErrorCode::Fatal);
    let write_error = runtime
        .write_and_save(&call, &Map::new())
        .err()
        .ok_or_else(|| test_error("blocked runtime unexpectedly accepted write-and-save"))?;
    assert_eq!(write_error.code(), ErrorCode::Fatal);
    let task_end_error = runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::CancelUnsaved)
        .await
        .err()
        .ok_or_else(|| test_error("blocked runtime unexpectedly accepted task-end"))?;
    assert_eq!(task_end_error.code(), ErrorCode::Fatal);
    Ok(())
}

#[test]
fn test_runtime_check_options_reject_missing_duplicate_and_invalid_arguments() {
    let base = [
        "--helper-executable",
        "C:\\helper.exe",
        "--host-image",
        "C:\\host.exe",
        "--journal-root",
        "D:\\journals",
        "--shadow-root",
        "D:\\shadows",
        "--timeout-ms",
        "10000",
    ];
    let parsed = parse_runtime_check_options(
        &base
            .iter()
            .map(|value| (*value).to_owned())
            .collect::<Vec<_>>(),
    );
    assert!(parsed.is_ok());

    let missing = ["--helper-executable", "C:\\helper.exe"];
    assert!(
        parse_runtime_check_options(
            &missing
                .iter()
                .map(|value| (*value).to_owned())
                .collect::<Vec<_>>()
        )
        .is_err()
    );

    let unknown = [base.as_slice(), &["--unknown", "value"]].concat();
    assert!(
        parse_runtime_check_options(
            &unknown
                .iter()
                .map(|value| (*value).to_owned())
                .collect::<Vec<_>>()
        )
        .is_err()
    );
}

#[test]
fn test_runtime_check_options_reject_duplicate_and_out_of_range_timeout() {
    let duplicate = [
        "--helper-executable",
        "C:\\helper.exe",
        "--helper-executable",
        "C:\\helper.exe",
        "--host-image",
        "C:\\host.exe",
        "--journal-root",
        "D:\\journals",
        "--shadow-root",
        "D:\\shadows",
        "--timeout-ms",
        "10000",
    ];
    assert!(
        parse_runtime_check_options(
            &duplicate
                .iter()
                .map(|value| (*value).to_owned())
                .collect::<Vec<_>>()
        )
        .is_err()
    );

    let too_small = [
        "--helper-executable",
        "C:\\helper.exe",
        "--host-image",
        "C:\\host.exe",
        "--journal-root",
        "D:\\journals",
        "--shadow-root",
        "D:\\shadows",
        "--timeout-ms",
        "99",
    ];
    assert!(
        parse_runtime_check_options(
            &too_small
                .iter()
                .map(|value| (*value).to_owned())
                .collect::<Vec<_>>()
        )
        .is_err()
    );
}

#[test]
fn test_runtime_check_requires_explicit_pe_images_for_both_roles() -> Result<(), Box<dyn Error>> {
    let workspace = TestWorkspace::new()?;
    let arguments = vec![
        "--helper-executable".to_owned(),
        workspace.current_exe.to_string_lossy().into_owned(),
        "--host-image".to_owned(),
        workspace.current_exe.to_string_lossy().into_owned(),
        "--journal-root".to_owned(),
        workspace.journal_root.to_string_lossy().into_owned(),
        "--shadow-root".to_owned(),
        workspace.shadow_root.to_string_lossy().into_owned(),
        "--timeout-ms".to_owned(),
        "10000".to_owned(),
    ];
    let parsed = parse_runtime_check_options(&arguments)?;
    assert_eq!(parsed.helper_executable, parsed.host_image);
    assert!(parsed.journal_root.is_absolute());
    Ok(())
}

#[path = "excel_t22_runtime_acceptance_tests.rs"]
mod acceptance;
