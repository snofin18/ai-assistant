//! Crash and rollback-incident acceptance scenarios for the wired Excel T2.2 runtime.
//!
//! Responsibilities:
//! - kill the real Host actor after a saved wired transaction and verify retained evidence;
//! - kill the real helper process and verify identity-matched recovery plus retained evidence;
//! - inject digest drift before rollback and verify the fail-closed incident path.
//!
//! Boundaries:
//! - default ignored, human-present scenarios;
//! - cleanup only touches processes spawned by this harness or their verified descendants.

use std::error::Error;
use std::fs;
use std::time::Duration;

use assistant_agent_core::excel_t22::{ExcelT22Error, ExcelT22TaskDisposition};
use assistant_platform_api::ErrorCode;
use serde_json::Map;

use super::super::{WindowsExcelT22WiredCall, WindowsExcelT22WiredRuntime};
use super::support::{self, AcceptanceWorkspace, OwnedGuest};
use super::{
    CONVERGENCE_TIMEOUT, DEFAULT_TIMEOUT_MS, GUEST_START_TIMEOUT, TestResult,
    cleanup_after_runtime, open_and_save, record_state, require_phase, require_saved_state,
};

fn spawn_saved_guest(workspace: &AcceptanceWorkspace) -> Result<OwnedGuest, Box<dyn Error>> {
    let mut guest = support::spawn_guest(workspace, DEFAULT_TIMEOUT_MS)?;
    guest.wait_for_saved(GUEST_START_TIMEOUT)?;
    require_saved_state(workspace)?;
    guest.capture_live_identities()?;
    let helper = guest
        .helper_identity
        .as_ref()
        .ok_or_else(|| support::test_error("guest helper identity was not captured"))?;
    let excel = guest
        .excel_identity
        .as_ref()
        .ok_or_else(|| support::test_error("guest Excel identity was not captured"))?;
    workspace.append_log(&format!(
        "guest_ready host_pid={} helper_pid={} helper_start={} excel_pid={} excel_start={}",
        guest.host_pid,
        helper.process_id,
        helper.start_time_100ns,
        excel.process_id,
        excel.start_time_100ns
    ))?;
    Ok(guest)
}

fn spawn_writing_guest(workspace: &AcceptanceWorkspace) -> Result<OwnedGuest, Box<dyn Error>> {
    let mut guest = support::spawn_guest_with_mode(
        workspace,
        DEFAULT_TIMEOUT_MS,
        "open_and_wait",
        "guest-open.ready",
    )?;
    guest.wait_for_marker(GUEST_START_TIMEOUT)?;
    let phases = record_state(workspace, "writing_ready")?;
    require_phase(&phases, "writing")?;
    if phases.iter().any(|phase| phase == "saved") {
        return Err(support::test_error(
            "writing-state guest unexpectedly reached saved before crash",
        ));
    }
    guest.capture_live_identities()?;
    let helper = guest
        .helper_identity
        .as_ref()
        .ok_or_else(|| support::test_error("writing guest helper identity was not captured"))?;
    let excel = guest
        .excel_identity
        .as_ref()
        .ok_or_else(|| support::test_error("writing guest Excel identity was not captured"))?;
    workspace.append_log(&format!(
        "writing_ready host_pid={} helper_pid={} helper_start={} excel_pid={} excel_start={} phases={phases:?}",
        guest.host_pid,
        helper.process_id,
        helper.start_time_100ns,
        excel.process_id,
        excel.start_time_100ns
    ))?;
    Ok(guest)
}

async fn create_recovery_runtime(workspace: &AcceptanceWorkspace, label: &str) -> TestResult {
    let recovery = WindowsExcelT22WiredRuntime::new(workspace.config(DEFAULT_TIMEOUT_MS)?)?;
    let result = recovery.startup_recovery().await;
    if result.is_ok() {
        return Err(support::test_error(format!(
            "{label} startup recovery unexpectedly returned clean"
        )));
    }
    let call = WindowsExcelT22WiredCall::new(
        format!("task480-{label}-blocked"),
        format!("session480-{label}-blocked"),
        None,
    )?;
    let blocked = recovery
        .open_writable(&call, &Map::new())
        .err()
        .ok_or_else(|| support::test_error("blocked recovery gate accepted open_writable"))?;
    if blocked.code() != ErrorCode::Fatal {
        return Err(support::test_error(format!(
            "blocked recovery gate returned {:?}, expected Fatal",
            blocked.code()
        )));
    }
    let phases = record_state(workspace, &format!("{label}_recovery"))?;
    require_phase(&phases, "saved")?;
    if workspace.journal_file_count()? == 0 || workspace.shadow_entry_count()? == 0 {
        return Err(support::test_error(format!(
            "{label} recovery discarded saved journal or shadow evidence"
        )));
    }
    drop(recovery);
    cleanup_after_runtime(workspace, &format!("after {label} recovery"))?;
    Ok(())
}

async fn create_writing_recovery_runtime(
    workspace: &AcceptanceWorkspace,
    label: &str,
) -> TestResult {
    let recovery = WindowsExcelT22WiredRuntime::new(workspace.config(DEFAULT_TIMEOUT_MS)?)?;
    if recovery.startup_recovery().await.is_ok() {
        return Err(support::test_error(format!(
            "{label} writing startup recovery unexpectedly returned clean"
        )));
    }
    let call = WindowsExcelT22WiredCall::new(
        format!("task484-{label}-blocked"),
        format!("session484-{label}-blocked"),
        None,
    )?;
    let blocked = recovery
        .open_writable(&call, &Map::new())
        .err()
        .ok_or_else(|| support::test_error("writing recovery gate accepted open_writable"))?;
    if blocked.code() != ErrorCode::Fatal {
        return Err(support::test_error(format!(
            "writing recovery gate returned {:?}, expected Fatal",
            blocked.code()
        )));
    }
    let phases = record_state(workspace, &format!("{label}_writing_recovery"))?;
    require_phase(&phases, "writing")?;
    if phases.iter().any(|phase| phase == "saved") {
        return Err(support::test_error(format!(
            "{label} writing recovery unexpectedly observed a saved journal"
        )));
    }
    if workspace.journal_file_count()? == 0 {
        return Err(support::test_error(format!(
            "{label} writing recovery discarded retained journal evidence"
        )));
    }
    drop(recovery);
    cleanup_after_runtime(workspace, &format!("after {label} writing recovery"))?;
    Ok(())
}

async fn run_host_kill_saved() -> TestResult {
    let workspace = AcceptanceWorkspace::prepare("host-kill-saved")?;
    support::ensure_no_acceptance_processes("before host kill")?;
    let mut guest = spawn_saved_guest(&workspace)?;
    guest.kill_host_only()?;
    workspace.append_log("host_kill host_process_terminated=true")?;
    support::wait_for_no_acceptance_processes(
        CONVERGENCE_TIMEOUT,
        "after host kill before recovery",
    )?;
    require_saved_state(&workspace)?;
    create_recovery_runtime(&workspace, "host_kill").await?;
    if workspace.workbook_bytes()? == workspace.source_bytes {
        return Err(support::test_error(
            "host kill lost the saved workbook mutation before evidence capture",
        ));
    }
    workspace.append_log(
        "PASS host_kill_saved saved_journal_retained shadow_retained gate_blocked EXCEL.EXE=0 helper=0",
    )
}

async fn run_helper_kill_saved() -> TestResult {
    let workspace = AcceptanceWorkspace::prepare("helper-kill-saved")?;
    support::ensure_no_acceptance_processes("before helper kill")?;
    let mut guest = spawn_saved_guest(&workspace)?;
    let helper = guest
        .helper_identity
        .clone()
        .ok_or_else(|| support::test_error("helper identity missing before kill"))?;
    support::terminate_identity(&helper, false, Duration::from_secs(15))?;
    workspace.append_log("helper_kill helper_process_terminated=true")?;
    let status = guest.close_stdin_and_wait(CONVERGENCE_TIMEOUT)?;
    if !status.success() {
        return Err(support::test_error(format!(
            "Host actor exited unsuccessfully after helper kill: {status}"
        )));
    }
    create_recovery_runtime(&workspace, "helper_kill").await?;
    if workspace.workbook_bytes()? == workspace.source_bytes {
        return Err(support::test_error(
            "helper kill lost the saved workbook mutation before evidence capture",
        ));
    }
    workspace.append_log(
        "PASS helper_kill_saved saved_journal_retained shadow_retained gate_blocked EXCEL.EXE=0 helper=0",
    )
}

async fn run_host_kill_writing() -> TestResult {
    let workspace = AcceptanceWorkspace::prepare("host-kill-writing")?;
    support::ensure_no_acceptance_processes("before host kill writing")?;
    let mut guest = spawn_writing_guest(&workspace)?;
    guest.kill_host_only()?;
    workspace.append_log("host_kill_writing host_process_terminated=true")?;
    support::wait_for_no_acceptance_processes(
        CONVERGENCE_TIMEOUT,
        "after host kill writing before recovery",
    )?;
    if workspace.workbook_bytes()? != workspace.source_bytes {
        return Err(support::test_error(
            "host kill in writing state changed workbook bytes",
        ));
    }
    create_writing_recovery_runtime(&workspace, "host_kill_writing").await?;
    if workspace.workbook_bytes()? != workspace.source_bytes {
        return Err(support::test_error(
            "host kill writing recovery changed the workbook bytes",
        ));
    }
    workspace.append_log(
        "PASS host_kill_writing writing_journal_retained gate_blocked workbook_unchanged EXCEL.EXE=0 helper=0",
    )
}

async fn run_helper_kill_writing() -> TestResult {
    let workspace = AcceptanceWorkspace::prepare("helper-kill-writing")?;
    support::ensure_no_acceptance_processes("before helper kill writing")?;
    let mut guest = spawn_writing_guest(&workspace)?;
    let helper = guest
        .helper_identity
        .clone()
        .ok_or_else(|| support::test_error("helper identity missing before writing kill"))?;
    support::terminate_identity(&helper, false, Duration::from_secs(15))?;
    workspace.append_log("helper_kill_writing helper_process_terminated=true")?;
    let status = guest.close_stdin_and_wait(CONVERGENCE_TIMEOUT)?;
    if !status.success() {
        return Err(support::test_error(format!(
            "Host actor exited unsuccessfully after writing helper kill: {status}"
        )));
    }
    if workspace.workbook_bytes()? != workspace.source_bytes {
        return Err(support::test_error(
            "helper kill in writing state changed workbook bytes",
        ));
    }
    // The helper may die before its job object closes; the new runtime must terminate
    // the remaining Excel process only from the complete identity retained in the
    // writing journal, then fail closed because the journal evidence remains.
    create_writing_recovery_runtime(&workspace, "helper_kill_writing").await?;
    if workspace.workbook_bytes()? != workspace.source_bytes {
        return Err(support::test_error(
            "helper kill writing recovery changed the workbook bytes",
        ));
    }
    workspace.append_log(
        "PASS helper_kill_writing writing_journal_retained gate_blocked workbook_unchanged EXCEL.EXE=0 helper=0",
    )
}

async fn run_rollback_failure_incident() -> TestResult {
    let workspace = AcceptanceWorkspace::prepare("rollback-failure")?;
    support::ensure_no_acceptance_processes("before rollback failure")?;
    let runtime = WindowsExcelT22WiredRuntime::new(workspace.config(DEFAULT_TIMEOUT_MS)?)?;
    runtime.startup_recovery().await?;
    let call = WindowsExcelT22WiredCall::new(
        "task480-rollback-failure",
        "session480-rollback-failure",
        None,
    )?;
    let observation = open_and_save(&runtime, &call, &workspace, "rollback-failure")?;
    require_saved_state(&workspace)?;
    // Excel keeps the open workbook locked; close only this verified harness-owned
    // process so the test can simulate an offline user file modification.
    let (_helper, excel) = support::read_journal_identities(&workspace.journal_root)?;
    support::terminate_identity(&excel, false, Duration::from_secs(15))?;
    workspace.append_log(&format!(
        "rollback_failure excel_terminated_for_file_drift pid={}",
        excel.process_id
    ))?;
    fs::write(&workspace.workbook, &observation.pre_bytes).map_err(|error| {
        support::test_error(format!("inject workbook drift before rollback: {error}"))
    })?;
    workspace.append_log("rollback_failure workbook_drift_injected=true")?;
    let error: ExcelT22Error = runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::Rollback)
        .await
        .err()
        .ok_or_else(|| {
            support::test_error("rollback with workbook drift unexpectedly returned clean")
        })?;
    workspace.append_log(&format!(
        "rollback_failure code={:?} message={}",
        error.code(),
        error.message()
    ))?;
    drop(runtime);
    cleanup_after_runtime(&workspace, "after rollback failure incident")?;
    if error.code() != ErrorCode::VerifyFailed {
        return Err(support::test_error(format!(
            "rollback failure returned {:?}, expected VerifyFailed",
            error.code()
        )));
    }
    let phases = record_state(&workspace, "rollback_failure_state")?;
    require_phase(&phases, "saved")?;
    if workspace.shadow_entry_count()? == 0 {
        return Err(support::test_error(
            "rollback failure did not retain helper shadow evidence",
        ));
    }
    create_recovery_runtime(&workspace, "rollback_failure").await?;
    if workspace.workbook_bytes()? != observation.pre_bytes {
        return Err(support::test_error(
            "rollback failure incident overwrote the drifted workbook",
        ));
    }
    workspace.append_log(
        "PASS rollback_failure_incident VerifyFailed saved_journal_retained shadow_retained gate_blocked EXCEL.EXE=0 helper=0",
    )
}

#[ignore = "TASK-480 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_host_kill_saved() -> TestResult {
    run_host_kill_saved().await
}

#[ignore = "TASK-480 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_helper_kill_saved() -> TestResult {
    run_helper_kill_saved().await
}

#[ignore = "TASK-480 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_rollback_failure_incident() -> TestResult {
    run_rollback_failure_incident().await
}

#[ignore = "TASK-484 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_host_kill_writing() -> TestResult {
    run_host_kill_writing().await
}

#[ignore = "TASK-484 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_helper_kill_writing() -> TestResult {
    run_helper_kill_writing().await
}
