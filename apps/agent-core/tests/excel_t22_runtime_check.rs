//! Integration check for the private no-Excel Excel T2.2 runtime composition.

#![cfg(windows)]

use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn new() -> Result<Self, Box<dyn Error>> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let temp_root = fs::canonicalize(std::env::temp_dir())?;
        let path = temp_root.join(format!(
            "assistant-task478-runtime-check-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path)?;
        Ok(Self { path })
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.path).is_err() {
            // Test cleanup remains best effort after the assertion result is fixed.
        }
    }
}

#[test]
fn test_agent_core_excel_t22_runtime_check_wires_without_starting_excel()
-> Result<(), Box<dyn Error>> {
    let root = TestRoot::new()?;
    let journal_root = root.path.join("journals");
    let shadow_root = root.path.join("shadows");
    fs::create_dir(&journal_root)?;
    fs::create_dir(&shadow_root)?;
    let image = fs::canonicalize(env!("CARGO_BIN_EXE_assistant-agent-core"))?;
    let output = Command::new(&image)
        .arg("--excel-t22-runtime-check")
        .arg("--helper-executable")
        .arg(&image)
        .arg("--host-image")
        .arg(&image)
        .arg("--journal-root")
        .arg(&journal_root)
        .arg("--shadow-root")
        .arg(&shadow_root)
        .arg("--timeout-ms")
        .arg("10000")
        .output()?;
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("startup_journals=0 handler_probes=2 task_end=clean shutdown_journals=0")
    );
    Ok(())
}

#[test]
fn test_agent_core_excel_t22_runtime_check_errors_do_not_echo_private_arguments()
-> Result<(), Box<dyn Error>> {
    let image = fs::canonicalize(env!("CARGO_BIN_EXE_assistant-agent-core"))?;
    let output = Command::new(&image)
        .arg("--excel-t22-runtime-check")
        .arg("--helper-executable")
        .arg(r"C:\private\helper.exe")
        .arg("--unknown")
        .arg(r"C:\secret\private.xlsx")
        .output()?;
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown excel-t22-runtime-check argument"));
    assert!(!stderr.contains("helper.exe"));
    assert!(!stderr.contains("private.xlsx"));
    Ok(())
}
