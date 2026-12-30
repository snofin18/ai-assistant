//! Human-present acceptance tests for the Windows Excel T2.2 wired runtime.
//!
//! Responsibilities:
//! - exercise real `finalize_saved` and `rollback` through the binary-private wired runtime;
//! - cover bounded Open/Close/Quit timeout paths with real helper/Excel processes;
//! - provide the self-test guest actor used by Host-kill and helper-kill acceptance;
//! - preserve per-scenario evidence under an explicit repository-external directory.
//!
//! Boundaries:
//! - all real scenarios are default ignored and require explicit human-present execution;
//! - no production `tools.json`, `ToolBus`, rollback recipe, or public API is changed.

use std::error::Error;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use assistant_agent_core::excel_t22::{
    ExcelT22AnchorCapture, ExcelT22TaskDisposition, ExcelT22ToolResult,
};
use assistant_platform_api::{ErrorCode, Fingerprint};
use assistant_storage::BlobId;
use assistant_undo::{
    Anchor, AnchorId, AnchorKind, ContentDigest, Reversibility, ShadowCopy, ShadowCopyPath, StepId,
    TargetId,
};
use serde_json::{Map, Value, json};

use super::super::{WindowsExcelT22WiredCall, WindowsExcelT22WiredRuntime};

#[path = "excel_t22_acceptance_support.rs"]
mod support;

#[path = "excel_t22_acceptance_crash_tests.rs"]
mod crash;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const DEFAULT_TIMEOUT_MS: u64 = 30_000;
const DEFAULT_OPEN_TIMEOUT_MS: u64 = 300;
const DEFAULT_CLOSE_TIMEOUT_MS: u64 = 2_000;
const DEFAULT_QUIT_TIMEOUT_MS: u64 = 2_000;
const GUEST_START_TIMEOUT: Duration = Duration::from_secs(180);
const CONVERGENCE_TIMEOUT: Duration = Duration::from_secs(45);

struct SaveObservation {
    pre_bytes: Vec<u8>,
    post_bytes: Vec<u8>,
    pre_sha256: String,
    post_sha256: String,
}

fn timeout_from_environment(name: &str, default_ms: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(default_ms)
}

fn object(value: &Value) -> TestResult<Map<String, Value>> {
    value
        .as_object()
        .cloned()
        .ok_or_else(|| support::test_error("acceptance arguments were not a JSON object"))
}

fn open_arguments(workspace: &support::AcceptanceWorkspace) -> TestResult<Map<String, Value>> {
    let workbook = workspace
        .workbook
        .to_str()
        .ok_or_else(|| support::test_error("working workbook path is not UTF-8"))?;
    object(&json!({ "workbook_path": workbook }))
}

fn write_arguments(session_id: &str, scalar_text: &str) -> TestResult<Map<String, Value>> {
    object(&json!({
        "session_id": session_id,
        "range": {
            "kind": "a1",
            "worksheet": {"kind": "name", "value": "Sheet1"},
            "start_row": 1,
            "start_column": 1,
            "end_row": 1,
            "end_column": 1,
        },
        "scalar": {"kind": "text", "value": scalar_text},
    }))
}

fn session_id(result: &ExcelT22ToolResult) -> TestResult<String> {
    result
        .data()
        .get("session_id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| support::test_error("open_writable result omitted session_id"))
}

fn capture_anchor(
    runtime: &WindowsExcelT22WiredRuntime,
    call: &WindowsExcelT22WiredCall,
    workspace: &support::AcceptanceWorkspace,
    suffix: &str,
) -> TestResult<()> {
    let bytes = workspace.workbook_bytes()?;
    let digest = ContentDigest::parse(BlobId::of_content(&bytes).as_str())?;
    let fingerprint = Fingerprint::parse(format!("{}{}", Fingerprint::PREFIX, digest.as_str()))?;
    let shadow_path = ShadowCopyPath::parse(format!("excel-l1/task480-{suffix}.shadow"))?;
    let shadow = ShadowCopy::new(shadow_path, digest.clone());
    let anchor = Anchor::new(
        AnchorId::parse(format!("anchor-task480-{suffix}"))?,
        StepId::parse(format!("step-task480-{suffix}"))?,
        TargetId::parse(format!("target-task480-{suffix}"))?,
        Reversibility::L1Snapshot,
        fingerprint,
        AnchorKind::ShadowCopy {
            shadow_copy: shadow,
        },
    )?;
    let capture = ExcelT22AnchorCapture::new(
        anchor,
        call.tool_bus_session_id().to_owned(),
        call.task_id().to_owned(),
        &workspace.workbook,
        digest,
    )?;
    let _handle = runtime.capture_l1_anchor(capture)?;
    Ok(())
}

fn open_and_save(
    runtime: &WindowsExcelT22WiredRuntime,
    call: &WindowsExcelT22WiredCall,
    workspace: &support::AcceptanceWorkspace,
    suffix: &str,
) -> TestResult<SaveObservation> {
    let pre_bytes = workspace.workbook_bytes()?;
    let pre_sha256 = support::sha256_hex(&pre_bytes);
    let started = Instant::now();
    let opened = runtime.open_writable(call, &open_arguments(workspace)?)?;
    let session_id = session_id(&opened)?;
    capture_anchor(runtime, call, workspace, suffix)?;
    let scalar_text = format!("TASK-480-{suffix}");
    let saved = runtime.write_and_save(call, &write_arguments(&session_id, &scalar_text)?)?;
    let post_field = saved
        .data()
        .get("post_file_sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| support::test_error("write_and_save result omitted post_file_sha256"))?;
    let post_bytes = workspace.workbook_bytes()?;
    let post_sha256 = support::sha256_hex(&post_bytes);
    if post_bytes == pre_bytes {
        return Err(support::test_error(
            "real wired write_and_save left workbook bytes unchanged",
        ));
    }
    workspace.append_log(&format!(
        "step={suffix} open_save_elapsed_ms={} pre_sha256={pre_sha256} post_sha256={post_sha256} receipt_post={post_field}",
        started.elapsed().as_millis()
    ))?;
    Ok(SaveObservation {
        pre_bytes,
        post_bytes,
        pre_sha256,
        post_sha256,
    })
}

fn record_state(workspace: &support::AcceptanceWorkspace, prefix: &str) -> TestResult<Vec<String>> {
    let phases = workspace.journal_phases()?;
    let journals = workspace.journal_file_count()?;
    let shadows = workspace.shadow_entry_count()?;
    workspace.append_log(&format!(
        "{prefix} journals={journals} shadows={shadows} phases={phases:?}"
    ))?;
    Ok(phases)
}

fn require_phase(phases: &[String], required: &str) -> TestResult<()> {
    if phases.iter().any(|phase| phase == required) {
        Ok(())
    } else {
        Err(support::test_error(format!(
            "journal phases {phases:?} omitted required phase {required}"
        )))
    }
}

fn require_saved_state(workspace: &support::AcceptanceWorkspace) -> TestResult<()> {
    let phases = record_state(workspace, "saved_state")?;
    for phase in ["starting", "open", "writing", "saved"] {
        require_phase(&phases, phase)?;
    }
    if workspace.shadow_entry_count()? == 0 {
        return Err(support::test_error(
            "saved acceptance state has no retained helper shadow",
        ));
    }
    Ok(())
}

fn cleanup_after_runtime(
    workspace: &support::AcceptanceWorkspace,
    context: &str,
) -> TestResult<()> {
    support::wait_for_no_acceptance_processes(CONVERGENCE_TIMEOUT, context)?;
    workspace.ensure_source_unchanged()
}

async fn run_finalize_saved_once(label: &str) -> TestResult<String> {
    let workspace = support::AcceptanceWorkspace::prepare(label)?;
    support::ensure_no_acceptance_processes("before finalize_saved")?;
    let runtime = WindowsExcelT22WiredRuntime::new(workspace.config(DEFAULT_TIMEOUT_MS)?)?;
    let startup = runtime.startup_recovery().await?;
    if !startup.is_clean() || !startup.journals().is_empty() {
        return Err(support::test_error(
            "finalize startup recovery was not clean",
        ));
    }
    let call = WindowsExcelT22WiredCall::new("task480-finalize", "session480-finalize", None)?;
    let observation = open_and_save(&runtime, &call, &workspace, "finalize")?;
    require_saved_state(&workspace)?;
    let started = Instant::now();
    runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::Committed)
        .await?;
    workspace.append_log(&format!(
        "finalize task_end_elapsed_ms={}",
        started.elapsed().as_millis()
    ))?;
    let shutdown = runtime.shutdown_recovery().await?;
    if !shutdown.is_clean() {
        return Err(support::test_error(
            "finalize shutdown recovery was not clean",
        ));
    }
    drop(runtime);
    cleanup_after_runtime(&workspace, "after finalize_saved")?;
    if workspace.workbook_bytes()? != observation.post_bytes {
        return Err(support::test_error(
            "finalize_saved did not preserve committed workbook bytes",
        ));
    }
    if workspace.journal_file_count()? != 0 || workspace.shadow_entry_count()? != 0 {
        return Err(support::test_error(
            "finalize_saved left journals or shadows after clean recovery",
        ));
    }
    let summary = format!(
        "PASS label={label} evidence={} pre={} post={} journals=0 shadows=0 EXCEL.EXE=0 helper=0",
        workspace.evidence_root.display(),
        observation.pre_sha256,
        observation.post_sha256
    );
    workspace.append_log(&summary)?;
    Ok(summary)
}

async fn run_finalize_saved() -> TestResult {
    run_finalize_saved_once("finalize-saved").await.map(|_| ())
}

async fn run_finalize_saved_ten_cycles() -> TestResult {
    let mut summaries = Vec::new();
    for cycle in 1..=10 {
        let label = format!("finalize-saved-{cycle:02}");
        summaries.push(run_finalize_saved_once(&label).await?);
    }
    summaries.push("PASS finalize_saved_ten_cycles cycles=10".to_owned());
    let _summary_path = support::write_acceptance_summary("finalize-saved-10x", &summaries)?;
    Ok(())
}

async fn run_rollback_once(label: &str) -> TestResult<String> {
    let workspace = support::AcceptanceWorkspace::prepare(label)?;
    support::ensure_no_acceptance_processes("before rollback")?;
    let runtime = WindowsExcelT22WiredRuntime::new(workspace.config(DEFAULT_TIMEOUT_MS)?)?;
    let startup = runtime.startup_recovery().await?;
    if !startup.is_clean() {
        return Err(support::test_error(
            "rollback startup recovery was not clean",
        ));
    }
    let call = WindowsExcelT22WiredCall::new("task480-rollback", "session480-rollback", None)?;
    let observation = open_and_save(&runtime, &call, &workspace, "rollback")?;
    require_saved_state(&workspace)?;
    let started = Instant::now();
    runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::Rollback)
        .await?;
    workspace.append_log(&format!(
        "rollback task_end_elapsed_ms={}",
        started.elapsed().as_millis()
    ))?;
    let shutdown = runtime.shutdown_recovery().await?;
    if !shutdown.is_clean() {
        return Err(support::test_error(
            "rollback shutdown recovery was not clean",
        ));
    }
    drop(runtime);
    cleanup_after_runtime(&workspace, "after rollback")?;
    if workspace.workbook_bytes()? != observation.pre_bytes {
        return Err(support::test_error(
            "rollback did not restore exact pre-save workbook bytes",
        ));
    }
    if workspace.journal_file_count()? != 0 || workspace.shadow_entry_count()? != 0 {
        return Err(support::test_error(
            "rollback left journals or shadows after clean recovery",
        ));
    }
    let summary = format!(
        "PASS label={label} evidence={} pre={} restored={} journals=0 shadows=0 EXCEL.EXE=0 helper=0",
        workspace.evidence_root.display(),
        observation.pre_sha256,
        observation.pre_sha256
    );
    workspace.append_log(&summary)?;
    Ok(summary)
}

async fn run_rollback() -> TestResult {
    run_rollback_once("rollback").await.map(|_| ())
}

async fn run_rollback_ten_cycles() -> TestResult {
    let mut summaries = Vec::new();
    for cycle in 1..=10 {
        let label = format!("rollback-{cycle:02}");
        summaries.push(run_rollback_once(&label).await?);
    }
    summaries.push("PASS rollback_ten_cycles cycles=10".to_owned());
    let _summary_path = support::write_acceptance_summary("rollback-10x", &summaries)?;
    Ok(())
}

async fn run_open_timeout() -> TestResult {
    let workspace = support::AcceptanceWorkspace::prepare("open-timeout")?;
    support::ensure_no_acceptance_processes("before open timeout")?;
    let timeout_ms = timeout_from_environment("TASK480_OPEN_TIMEOUT_MS", DEFAULT_OPEN_TIMEOUT_MS);
    let runtime = WindowsExcelT22WiredRuntime::new(workspace.config(timeout_ms)?)?;
    runtime.startup_recovery().await?;
    let call =
        WindowsExcelT22WiredCall::new("task480-open-timeout", "session480-open-timeout", None)?;
    let started = Instant::now();
    let result = runtime.open_writable(&call, &open_arguments(&workspace)?);
    let elapsed_ms = started.elapsed().as_millis();
    let Err(error) = result else {
        drop(runtime);
        cleanup_after_runtime(&workspace, "after unexpected open success")?;
        return Err(support::test_error(format!(
            "open timeout ({timeout_ms} ms) did not expire; elapsed_ms={elapsed_ms}"
        )));
    };
    workspace.append_log(&format!(
        "open_timeout elapsed_ms={elapsed_ms} timeout_ms={timeout_ms} code={:?} message={}",
        error.code(),
        error.message()
    ))?;
    drop(runtime);
    cleanup_after_runtime(&workspace, "after open timeout")?;
    if error.code() != ErrorCode::TargetUnresponsive {
        return Err(support::test_error(format!(
            "open timeout returned {:?}, expected TargetUnresponsive",
            error.code()
        )));
    }
    let phases = record_state(&workspace, "open_timeout_state")?;
    if workspace.journal_file_count()? == 0 || phases.is_empty() {
        return Err(support::test_error(
            "open timeout did not retain any early journal evidence",
        ));
    }
    let recovery = WindowsExcelT22WiredRuntime::new(workspace.config(DEFAULT_TIMEOUT_MS)?)?;
    if recovery.startup_recovery().await.is_ok() {
        return Err(support::test_error(
            "open timeout startup recovery unexpectedly returned clean",
        ));
    }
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
    record_state(&workspace, "open_timeout_recovery")?;
    if workspace.journal_file_count()? == 0 {
        return Err(support::test_error(
            "open timeout recovery deleted fail-closed journal evidence",
        ));
    }
    drop(recovery);
    cleanup_after_runtime(&workspace, "after open timeout recovery")?;
    workspace.append_log(&format!(
        "PASS open_timeout code=TargetUnresponsive timeout_ms={timeout_ms} journals_retained EXCEL.EXE=0 helper=0"
    ))
}

async fn warm_excel_cancel(
    workspace: &support::AcceptanceWorkspace,
    label: &str,
) -> TestResult<()> {
    let runtime = WindowsExcelT22WiredRuntime::new(workspace.config(DEFAULT_TIMEOUT_MS)?)?;
    runtime.startup_recovery().await?;
    let call = WindowsExcelT22WiredCall::new(
        format!("task480-{label}-warm"),
        format!("session480-{label}-warm"),
        None,
    )?;
    runtime.open_writable(&call, &open_arguments(workspace)?)?;
    let started = Instant::now();
    runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::CancelUnsaved)
        .await?;
    workspace.append_log(&format!(
        "step={label}-warm open_cancel_elapsed_ms={}",
        started.elapsed().as_millis()
    ))?;
    drop(runtime);
    cleanup_after_runtime(workspace, &format!("after {label} warm-up"))
}

async fn run_close_timeout() -> TestResult {
    let workspace = support::AcceptanceWorkspace::prepare("close-timeout")?;
    support::ensure_no_acceptance_processes("before close timeout")?;
    warm_excel_cancel(&workspace, "close").await?;
    let timeout_ms = timeout_from_environment("TASK480_CLOSE_TIMEOUT_MS", DEFAULT_CLOSE_TIMEOUT_MS);
    let runtime = WindowsExcelT22WiredRuntime::new(workspace.config(timeout_ms)?)?;
    runtime.startup_recovery().await?;
    let call =
        WindowsExcelT22WiredCall::new("task480-close-timeout", "session480-close-timeout", None)?;
    runtime.open_writable(&call, &open_arguments(&workspace)?)?;
    let started = Instant::now();
    let result = runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::CancelUnsaved)
        .await;
    let elapsed_ms = started.elapsed().as_millis();
    let Err(error) = result else {
        drop(runtime);
        cleanup_after_runtime(&workspace, "after close completed")?;
        return Err(support::test_error(format!(
            "close timeout ({timeout_ms} ms) did not expire; elapsed_ms={elapsed_ms}"
        )));
    };
    workspace.append_log(&format!(
        "close_timeout elapsed_ms={elapsed_ms} timeout_ms={timeout_ms} code={:?} message={}",
        error.code(),
        error.message()
    ))?;
    drop(runtime);
    cleanup_after_runtime(&workspace, "after close timeout")?;
    if error.code() != ErrorCode::TargetUnresponsive {
        return Err(support::test_error(format!(
            "close timeout returned {:?}, expected TargetUnresponsive",
            error.code()
        )));
    }
    record_state(&workspace, "close_timeout_state")?;
    verify_optional_recovery(&workspace, "close_timeout").await?;
    if workspace.workbook_bytes()? != workspace.source_bytes {
        return Err(support::test_error(
            "close timeout mutated the unsaved workbook bytes",
        ));
    }
    workspace.append_log(&format!(
        "PASS close_timeout code=TargetUnresponsive timeout_ms={timeout_ms} EXCEL.EXE=0 helper=0"
    ))
}

async fn run_quit_timeout() -> TestResult {
    let workspace = support::AcceptanceWorkspace::prepare("quit-timeout")?;
    support::ensure_no_acceptance_processes("before quit timeout")?;
    warm_excel_cancel(&workspace, "quit").await?;
    let timeout_ms = timeout_from_environment("TASK480_QUIT_TIMEOUT_MS", DEFAULT_QUIT_TIMEOUT_MS);
    let runtime = WindowsExcelT22WiredRuntime::new(workspace.config(timeout_ms)?)?;
    runtime.startup_recovery().await?;
    let call =
        WindowsExcelT22WiredCall::new("task480-quit-timeout", "session480-quit-timeout", None)?;
    let observation = open_and_save(&runtime, &call, &workspace, "quit-timeout")?;
    require_saved_state(&workspace)?;
    let started = Instant::now();
    let result = runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::Committed)
        .await;
    let elapsed_ms = started.elapsed().as_millis();
    let Err(error) = result else {
        drop(runtime);
        cleanup_after_runtime(&workspace, "after quit completed")?;
        return Err(support::test_error(format!(
            "quit timeout ({timeout_ms} ms) did not expire; elapsed_ms={elapsed_ms}"
        )));
    };
    workspace.append_log(&format!(
        "quit_timeout elapsed_ms={elapsed_ms} timeout_ms={timeout_ms} code={:?} message={}",
        error.code(),
        error.message()
    ))?;
    drop(runtime);
    cleanup_after_runtime(&workspace, "after quit timeout")?;
    if error.code() != ErrorCode::TargetUnresponsive {
        return Err(support::test_error(format!(
            "quit timeout returned {:?}, expected TargetUnresponsive",
            error.code()
        )));
    }
    if workspace.shadow_entry_count()? != 0 {
        return Err(support::test_error(
            "quit timeout retained shadow; finalize_saved did not complete before shutdown",
        ));
    }
    if workspace.workbook_bytes()? != observation.post_bytes {
        return Err(support::test_error(
            "quit timeout did not preserve committed post-save workbook bytes",
        ));
    }
    record_state(&workspace, "quit_timeout_state")?;
    verify_optional_recovery(&workspace, "quit_timeout").await?;
    workspace.append_log(&format!(
        "PASS quit_timeout code=TargetUnresponsive timeout_ms={timeout_ms} finalize_saved=completed EXCEL.EXE=0 helper=0"
    ))
}

async fn verify_optional_recovery(
    workspace: &support::AcceptanceWorkspace,
    label: &str,
) -> TestResult<()> {
    let retained = workspace.journal_file_count()? > 0;
    let recovery = WindowsExcelT22WiredRuntime::new(workspace.config(DEFAULT_TIMEOUT_MS)?)?;
    let result = recovery.startup_recovery().await;
    match (retained, result) {
        (true, Err(_)) => {
            let call = WindowsExcelT22WiredCall::new(
                format!("task480-{label}-blocked"),
                format!("session480-{label}-blocked"),
                None,
            )?;
            let blocked = recovery
                .open_writable(&call, &Map::new())
                .err()
                .ok_or_else(|| {
                    support::test_error("non-clean recovery gate accepted open_writable")
                })?;
            if blocked.code() != ErrorCode::Fatal {
                return Err(support::test_error(
                    "non-clean recovery gate did not return Fatal",
                ));
            }
            workspace.append_log(&format!(
                "{label}_recovery retained_journals=true gate=blocked"
            ))?;
        }
        (true, Ok(_)) => {
            return Err(support::test_error(format!(
                "{label} retained journals but recovery returned clean"
            )));
        }
        (false, Ok(receipt)) if receipt.is_clean() => {
            workspace.append_log(&format!(
                "{label}_recovery retained_journals=false receipt=clean"
            ))?;
        }
        (false, Err(error)) => {
            return Err(support::test_error(format!(
                "{label} had no journals but recovery failed with {:?}",
                error.code()
            )));
        }
        (false, Ok(_)) => {
            return Err(support::test_error(format!(
                "{label} recovery returned a non-clean receipt with no journals"
            )));
        }
    }
    drop(recovery);
    cleanup_after_runtime(workspace, &format!("after {label} recovery"))
}

async fn run_guest(config: support::GuestConfig) -> TestResult {
    let marker_path = config.marker_path.clone();
    let timeout_ms = config.timeout_ms;
    let mode = config.mode;
    let workspace = config.into_workspace()?;
    let runtime = WindowsExcelT22WiredRuntime::new(workspace.config(timeout_ms)?)?;
    runtime.startup_recovery().await?;
    let call = WindowsExcelT22WiredCall::new("task480-guest", "session480-guest", None)?;
    match mode {
        support::GuestMode::SaveAndWait => {
            open_and_save(&runtime, &call, &workspace, "guest")?;
            write_ready_marker(&marker_path, b"saved\n")?;
        }
        support::GuestMode::OpenAndWait => {
            runtime.open_writable(&call, &open_arguments(&workspace)?)?;
            write_ready_marker(&marker_path, b"writing\n")?;
        }
    }
    let mut line = String::new();
    let _bytes = std::io::stdin().read_line(&mut line)?;
    drop(runtime);
    Ok(())
}

fn write_ready_marker(path: &Path, content: &[u8]) -> TestResult<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| support::test_error(format!("create readiness marker: {error}")))?;
    file.write_all(content)?;
    file.sync_all()?;
    Ok(())
}

#[ignore = "TASK-480 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_finalize_saved() -> TestResult {
    run_finalize_saved().await
}

#[ignore = "TASK-480 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_rollback() -> TestResult {
    run_rollback().await
}

#[ignore = "TASK-484 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_finalize_saved_ten_cycles() -> TestResult {
    run_finalize_saved_ten_cycles().await
}

#[ignore = "TASK-484 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_rollback_ten_cycles() -> TestResult {
    run_rollback_ten_cycles().await
}

#[ignore = "TASK-480 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_open_timeout() -> TestResult {
    run_open_timeout().await
}

#[ignore = "TASK-480 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_close_timeout() -> TestResult {
    run_close_timeout().await
}

#[ignore = "TASK-480 human-present real Excel/COM wired-runtime acceptance"]
#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_quit_timeout() -> TestResult {
    run_quit_timeout().await
}

#[tokio::test]
async fn test_windows_excel_t22_wired_acceptance_guest() -> TestResult {
    let Some(config) = support::GuestConfig::from_environment()? else {
        return Ok(());
    };
    run_guest(config).await
}
