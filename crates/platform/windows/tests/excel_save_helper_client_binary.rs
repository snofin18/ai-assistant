//! Real-binary integration tests for the production Excel save-helper client.
//!
//! These tests launch the project-owned helper executable and exercise only
//! control-only sessions through a real authenticated `NamedPipe`. They never
//! create Excel, call COM, or touch a real workbook application.

#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};
use assistant_platform_windows::excel_save_helper_client::{
    ExcelSaveHelperClient, ExcelSaveHelperConfig, ExcelSaveHelperPhase,
};

const HELPER_BINARY: &str = env!("CARGO_BIN_EXE_assistant-excel-save-helper");
const CONTROL_ONLY_TIMEOUT: Duration = Duration::from_secs(5);
static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);
static TEST_LOCK: Mutex<()> = Mutex::new(());

struct TestWorkspace {
    root: PathBuf,
    journal_root: PathBuf,
    shadow_root: PathBuf,
    workbook_path: PathBuf,
}

impl TestWorkspace {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let temp_root = fs::canonicalize(std::env::temp_dir()).map_err(test_io_error)?;
        let root = temp_root.join(format!(
            "assistant-task474-binary-{}-{sequence}",
            std::process::id()
        ));
        let journal_root = root.join("journals");
        let shadow_root = root.join("shadows");
        let workbook_path = root.join("control-only.xlsx");
        fs::create_dir_all(&journal_root).map_err(test_io_error)?;
        fs::create_dir_all(&shadow_root).map_err(test_io_error)?;
        fs::write(&workbook_path, b"task474-control-only-workbook").map_err(test_io_error)?;
        Ok(Self {
            root,
            journal_root,
            shadow_root,
            workbook_path,
        })
    }

    fn config(&self) -> PlatformResult<ExcelSaveHelperConfig> {
        let host_image = std::env::current_exe().map_err(test_io_error)?;
        ExcelSaveHelperConfig::new(
            Path::new(HELPER_BINARY),
            &host_image,
            &self.journal_root,
            &self.shadow_root,
            CONTROL_ONLY_TIMEOUT,
        )
    }
}

impl Drop for TestWorkspace {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.root).is_err() {
            // Test cleanup remains best effort after the assertion result is fixed.
        }
    }
}

fn test_io_error(error: std::io::Error) -> PlatformError {
    let error = Box::new(error);
    PlatformError::new(ErrorCode::Fatal, format!("test fixture IO failed: {error}"))
}

fn test_lock() -> PlatformResult<MutexGuard<'static, ()>> {
    TEST_LOCK
        .lock()
        .map_err(|_| PlatformError::new(ErrorCode::Fatal, "test mutex was poisoned"))
}

fn directory_entry_count(path: &Path) -> PlatformResult<usize> {
    let entries = fs::read_dir(path).map_err(test_io_error)?;
    let mut count = 0_usize;
    for entry in entries {
        entry.map_err(test_io_error)?;
        count = count.saturating_add(1);
    }
    Ok(count)
}

fn assert_process_gone(process_id: u32) -> PlatformResult<()> {
    if assistant_ipc::peer_process_image_path(process_id).is_ok() {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            format!("helper process {process_id} remained after client cleanup"),
        ));
    }
    Ok(())
}

#[test]
fn test_client_runs_real_control_only_session_and_reaps_helper() -> PlatformResult<()> {
    let _guard = test_lock()?;
    let workspace = TestWorkspace::new()?;
    let mut client = ExcelSaveHelperClient::new(workspace.config()?);
    assert_eq!(
        client.start_session(474, 474_001, &workspace.workbook_path)?,
        ExcelSaveHelperPhase::Open
    );
    let helper_pid = client
        .helper_identity()
        .map(|identity| identity.process_id)
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "helper identity was not captured"))?;
    assert_eq!(client.phase(), Some(ExcelSaveHelperPhase::Open));
    assert_eq!(client.heartbeat()?, ExcelSaveHelperPhase::Open);
    let shutdown = client.shutdown()?;
    assert_eq!(shutdown.phase(), ExcelSaveHelperPhase::Open);
    assert!(shutdown.control_closed());
    assert!(client.phase().is_none());
    assert!(client.helper_identity().is_none());
    assert!(client.excel_identity().is_none());
    assert_process_gone(helper_pid)?;
    assert_eq!(directory_entry_count(&workspace.journal_root)?, 2);
    assert_eq!(directory_entry_count(&workspace.shadow_root)?, 0);
    Ok(())
}

#[test]
fn test_second_client_is_rejected_before_a_second_helper_spawns() -> PlatformResult<()> {
    let _guard = test_lock()?;
    let workspace = TestWorkspace::new()?;
    let mut first = ExcelSaveHelperClient::new(workspace.config()?);
    assert_eq!(
        first.start_session(474, 474_002, &workspace.workbook_path)?,
        ExcelSaveHelperPhase::Open
    );
    let journal_count = directory_entry_count(&workspace.journal_root)?;
    let mut second = ExcelSaveHelperClient::new(workspace.config()?);
    let Err(error) = second.start_session(474, 474_003, &workspace.workbook_path) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "second active helper client unexpectedly launched",
        ));
    };
    assert_eq!(error.code(), ErrorCode::TargetUnresponsive);
    assert_eq!(
        directory_entry_count(&workspace.journal_root)?,
        journal_count
    );
    let shutdown = first.shutdown()?;
    assert!(shutdown.control_closed());
    Ok(())
}

#[test]
fn test_client_drop_terminates_and_reaps_real_helper() -> PlatformResult<()> {
    let _guard = test_lock()?;
    let workspace = TestWorkspace::new()?;
    let mut client = ExcelSaveHelperClient::new(workspace.config()?);
    assert_eq!(
        client.start_session(474, 474_004, &workspace.workbook_path)?,
        ExcelSaveHelperPhase::Open
    );
    let helper_pid = client
        .helper_identity()
        .map(|identity| identity.process_id)
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "helper identity was not captured"))?;
    drop(client);
    assert_process_gone(helper_pid)?;
    assert_eq!(directory_entry_count(&workspace.journal_root)?, 2);
    Ok(())
}

#[test]
fn test_client_terminate_reaps_helper_and_preserves_early_journals() -> PlatformResult<()> {
    let _guard = test_lock()?;
    let workspace = TestWorkspace::new()?;
    let mut client = ExcelSaveHelperClient::new(workspace.config()?);
    assert_eq!(
        client.start_session(477, 477_001, &workspace.workbook_path)?,
        ExcelSaveHelperPhase::Open
    );
    let helper_pid = client
        .helper_identity()
        .map(|identity| identity.process_id)
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "helper identity was not captured"))?;
    client.terminate()?;
    assert!(client.phase().is_none());
    assert!(client.helper_identity().is_none());
    assert!(client.excel_identity().is_none());
    assert_process_gone(helper_pid)?;
    assert_eq!(directory_entry_count(&workspace.journal_root)?, 2);
    let Err(second) = client.terminate() else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "second terminate unexpectedly succeeded",
        ));
    };
    assert_eq!(second.code(), ErrorCode::ToolInvalidArgs);

    let mut replacement = ExcelSaveHelperClient::new(workspace.config()?);
    assert_eq!(
        replacement.start_session(477, 477_002, &workspace.workbook_path)?,
        ExcelSaveHelperPhase::Open
    );
    let replacement_pid = replacement
        .helper_identity()
        .map(|identity| identity.process_id)
        .ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "replacement helper identity missing")
        })?;
    let shutdown = replacement.shutdown()?;
    assert!(shutdown.control_closed());
    assert_process_gone(replacement_pid)?;
    Ok(())
}
