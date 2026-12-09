//! Tests for the private save-helper writable-open runner bridge.

#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::excel_com_runner::ExcelOwnedProcessIdentity;

struct BridgeBackend {
    events: Arc<Mutex<Vec<&'static str>>>,
}

impl ExcelComBackend for BridgeBackend {
    fn create_application(&mut self) -> PlatformResult<()> {
        Ok(())
    }

    fn application_identity(&mut self) -> PlatformResult<ExcelOwnedProcessIdentity> {
        ExcelOwnedProcessIdentity::new(407, 407, r"C:\Office\EXCEL.EXE".to_owned())
    }

    fn open_writable(&mut self, _path: &Path) -> PlatformResult<()> {
        self.events
            .lock()
            .map_err(|_| PlatformError::new(ErrorCode::Fatal, "bridge event lock poisoned"))?
            .push("open-writable");
        Ok(())
    }

    fn close_workbook(&mut self) -> PlatformResult<()> {
        Ok(())
    }

    fn quit_application(&mut self) -> PlatformResult<()> {
        Ok(())
    }
}

fn temporary_workbook() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "assistant-task450-{}-{nonce}.xlsx",
        std::process::id()
    ));
    std::fs::write(&path, b"task450 workbook").expect("write temporary workbook");
    path
}

#[test]
fn test_save_helper_writable_open_bridge_uses_owned_process() {
    let workbook_path = temporary_workbook();
    let events = Arc::new(Mutex::new(Vec::new()));
    let backend = BridgeBackend {
        events: Arc::clone(&events),
    };
    let mut runner = ExcelComRunner::spawn(move || backend).expect("bridge runner");
    runner.create_application().expect("create application");
    let workbook = runner
        .open_writable_for_save_helper(&workbook_path)
        .expect("helper writable open");
    assert_eq!(workbook.owned_process().process_id(), 407);
    assert_eq!(
        events.lock().expect("bridge events").as_slice(),
        &["open-writable"]
    );
    runner.close_workbook(&workbook).expect("close workbook");
    runner.shutdown().expect("shutdown runner");
    std::fs::remove_file(workbook_path).expect("remove workbook");
}

#[test]
fn test_save_helper_writable_open_path_lease_is_fully_validated() {
    let workbook_path = temporary_workbook();
    ExcelComRunner::lease_writable_open_path_for_save_helper(&workbook_path)
        .expect("existing local xlsx");
    std::fs::remove_file(&workbook_path).expect("remove workbook");
    let missing = ExcelComRunner::lease_writable_open_path_for_save_helper(&workbook_path)
        .expect_err("missing workbook must fail");
    assert_eq!(missing.code(), ErrorCode::TargetNotFound);

    let directory = workbook_path.with_extension("directory.xlsx");
    std::fs::create_dir(&directory).expect("create xlsx directory");
    let wrong_kind = ExcelComRunner::lease_writable_open_path_for_save_helper(&directory)
        .expect_err("directory must fail");
    assert_eq!(wrong_kind.code(), ErrorCode::ToolInvalidArgs);
    std::fs::remove_dir(&directory).expect("remove directory");
}

#[test]
fn test_save_helper_writable_open_path_lease_blocks_replacement() {
    let workbook_path = temporary_workbook();
    let lease = ExcelComRunner::lease_writable_open_path_for_save_helper(&workbook_path)
        .expect("lease existing local xlsx");

    let replacement = std::fs::rename(&workbook_path, workbook_path.with_extension("moved.xlsx"));
    assert!(replacement.is_err(), "leased path must not be renamed");
    let deletion = std::fs::remove_file(&workbook_path);
    assert!(deletion.is_err(), "leased path must not be deleted");

    drop(lease);
    std::fs::remove_file(workbook_path).expect("remove workbook after lease release");
}
