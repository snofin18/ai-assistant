//! Human-present real Excel/COM acceptance for the four Excel T2.1 read-only handlers.
//!
//! Responsibilities:
//! - exercise `excel.workbook.open`, `workbook.read`, `range.read`, and `range.summarize`
//!   through `ExcelT21Handlers` over the real Windows `ExcelComRunner`;
//! - use an explicit repository-external fixture and evidence root;
//! - verify token isolation, unchanged workbook bytes/mtime, and per-cycle process cleanup.
//!
//! Boundaries:
//! - test-only, default ignored, and absent from normal CI;
//! - does not register production `ToolBus` tools or modify `tools.json`/assembly.

use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use assistant_platform_windows::excel_com_runner::ExcelComRunner;
use assistant_protocol::ErrorCode;
use assistant_storage::BlobId;
use serde_json::{Value, json};

use super::super::PlatformExcelT21Runtime;
use crate::excel_t21::{
    ExcelCallContext, ExcelT21Handlers, arguments, test_context, test_registry, token_from,
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
type RealExcelRuntime = PlatformExcelT21Runtime<ExcelComRunner>;
type RealExcelHandlers = ExcelT21Handlers<RealExcelRuntime>;

const WORKBOOK_ENV: &str = "EXCEL_T21_ACCEPTANCE_WORKBOOK";
const EVIDENCE_ENV: &str = "EXCEL_T21_ACCEPTANCE_EVIDENCE_DIR";
const PROCESS_CONVERGENCE_TIMEOUT: Duration = Duration::from_secs(30);

fn test_error(message: impl Into<String>) -> Box<dyn Error> {
    Box::new(std::io::Error::other(message.into()))
}

fn io_error(context: &str, path: &Path, error: &std::io::Error) -> Box<dyn Error> {
    test_error(format!("{context} failed for {}: {error}", path.display()))
}

fn sha256_hex(bytes: &[u8]) -> String {
    BlobId::of_content(bytes).as_str().to_owned()
}

fn normalized_local_path(path: &Path, context: &str) -> TestResult<PathBuf> {
    let canonical =
        fs::canonicalize(path).map_err(|error| io_error("canonicalize", path, &error))?;
    let text = canonical
        .to_str()
        .ok_or_else(|| test_error(format!("{context} is not UTF-8")))?;
    if text.starts_with(r"\\?\UNC\") {
        return Err(test_error(format!("{context} must be a local path")));
    }
    Ok(PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text)))
}

struct AcceptanceWorkspace {
    source_workbook: PathBuf,
    source_bytes: Vec<u8>,
    evidence_root: PathBuf,
    log_path: PathBuf,
}

impl AcceptanceWorkspace {
    fn prepare(label: &str) -> TestResult<Self> {
        let source_value = std::env::var_os(WORKBOOK_ENV)
            .ok_or_else(|| test_error(format!("{WORKBOOK_ENV} is required")))?;
        let source_workbook =
            normalized_local_path(&PathBuf::from(source_value), "acceptance source workbook")?;
        if source_workbook
            .extension()
            .and_then(|value| value.to_str())
            .is_none_or(|value| !value.eq_ignore_ascii_case("xlsx"))
        {
            return Err(test_error("acceptance source workbook must be .xlsx"));
        }
        if !source_workbook.is_file() {
            return Err(test_error("acceptance source workbook must be a file"));
        }
        let source_bytes = fs::read(&source_workbook)
            .map_err(|error| io_error("read source workbook", &source_workbook, &error))?;

        let evidence_value = std::env::var_os(EVIDENCE_ENV)
            .ok_or_else(|| test_error(format!("{EVIDENCE_ENV} is required")))?;
        let evidence_base = PathBuf::from(evidence_value);
        if !evidence_base.is_absolute() {
            return Err(test_error("acceptance evidence base must be absolute"));
        }
        fs::create_dir_all(&evidence_base)
            .map_err(|error| io_error("create evidence base", &evidence_base, &error))?;
        let evidence_base = normalized_local_path(&evidence_base, "acceptance evidence base")?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| test_error(format!("system clock failed: {error}")))?
            .as_nanos();
        let evidence_root =
            evidence_base.join(format!("task481-{}-{nonce}-{label}", std::process::id()));
        fs::create_dir(&evidence_root)
            .map_err(|error| io_error("create acceptance evidence root", &evidence_root, &error))?;
        let log_path = evidence_root.join("acceptance.log");
        let workspace = Self {
            source_workbook,
            source_bytes,
            evidence_root,
            log_path,
        };
        workspace.append_log(&format!(
            "start label={label} source={} bytes={} sha256={}",
            workspace.source_workbook.display(),
            workspace.source_bytes.len(),
            sha256_hex(&workspace.source_bytes)
        ))?;
        Ok(workspace)
    }

    fn append_log(&self, line: &str) -> TestResult {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
            .map_err(|error| io_error("open acceptance log", &self.log_path, &error))?;
        writeln!(file, "{line}")
            .map_err(|error| io_error("write acceptance log", &self.log_path, &error))
    }

    fn ensure_source_unchanged(&self) -> TestResult {
        let bytes = fs::read(&self.source_workbook)
            .map_err(|error| io_error("read source workbook", &self.source_workbook, &error))?;
        if bytes != self.source_bytes {
            return Err(test_error("source fixture bytes changed during acceptance"));
        }
        Ok(())
    }
}

struct ShutdownGuard {
    handlers: Arc<RealExcelHandlers>,
    armed: bool,
}

impl ShutdownGuard {
    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for ShutdownGuard {
    fn drop(&mut self) {
        if self.armed {
            let _cleanup = self.handlers.shutdown();
        }
    }
}

struct CycleInput {
    workbook: PathBuf,
    workbook_text: String,
    before_bytes: Vec<u8>,
    before_len: u64,
    before_modified: SystemTime,
    before_digest: String,
}

fn prepare_cycle_workbook(workspace: &AcceptanceWorkspace, cycle: usize) -> TestResult<CycleInput> {
    let run_dir = workspace.evidence_root.join(format!("run-{cycle:02}"));
    fs::create_dir(&run_dir).map_err(|error| io_error("create run directory", &run_dir, &error))?;
    let workbook = run_dir.join("workbook.xlsx");
    fs::copy(&workspace.source_workbook, &workbook)
        .map_err(|error| io_error("copy acceptance workbook", &workbook, &error))?;
    let workbook = normalized_local_path(&workbook, "acceptance workbook")?;
    let workbook_text = workbook
        .to_str()
        .ok_or_else(|| test_error("acceptance workbook path is not UTF-8"))?
        .to_owned();
    let before_bytes =
        fs::read(&workbook).map_err(|error| io_error("read workbook before", &workbook, &error))?;
    let before_metadata = fs::metadata(&workbook)
        .map_err(|error| io_error("read metadata before", &workbook, &error))?;
    let before_modified = before_metadata
        .modified()
        .map_err(|error| test_error(format!("read workbook mtime before: {error}")))?;
    Ok(CycleInput {
        before_digest: sha256_hex(&before_bytes),
        before_bytes,
        before_len: before_metadata.len(),
        before_modified,
        workbook,
        workbook_text,
    })
}

fn open_handler_session(
    handlers: &RealExcelHandlers,
    call: &ExcelCallContext,
    workbook_text: &str,
) -> TestResult<(String, usize)> {
    let opened = handlers.open(
        call,
        &arguments(json!({
            "workbook_path": workbook_text,
            "read_only": true
        }))?,
    )?;
    let token = token_from(&opened)?.to_owned();
    let opened_worksheets = opened
        .data
        .get("worksheets")
        .and_then(Value::as_array)
        .ok_or_else(|| test_error("open output omitted worksheets"))?;
    if opened_worksheets.is_empty() {
        return Err(test_error("open output returned no worksheets"));
    }
    let metadata = handlers.workbook_read(call, &arguments(json!({ "session_id": token }))?)?;
    if metadata
        .data
        .pointer("/workbook/read_only")
        .and_then(Value::as_bool)
        != Some(true)
    {
        return Err(test_error("workbook.read did not report read_only=true"));
    }
    Ok((token, opened_worksheets.len()))
}

fn read_value_range(
    handlers: &RealExcelHandlers,
    call: &ExcelCallContext,
    token: &str,
) -> TestResult<usize> {
    let value_read = handlers.range_read(
        call,
        &arguments(json!({
            "session_id": token,
            "range": {"kind": "named_range", "name": "SalesData"},
            "mode": "value2"
        }))?,
    )?;
    let value_cells = value_read
        .data
        .get("cells")
        .and_then(Value::as_array)
        .ok_or_else(|| test_error("range.read output omitted cells"))?;
    if value_cells.len() != 4 {
        return Err(test_error(format!(
            "SalesData value2 returned {} cells, expected 4",
            value_cells.len()
        )));
    }
    Ok(value_cells.len())
}

fn read_formula_cell(
    handlers: &RealExcelHandlers,
    call: &ExcelCallContext,
    token: &str,
) -> TestResult {
    let formula_read = handlers.range_read(
        call,
        &arguments(json!({
            "session_id": token,
            "range": {
                "kind": "a1",
                "worksheet": {"kind": "name", "value": "Sheet1"},
                "range": "A2"
            },
            "mode": "formula"
        }))?,
    )?;
    let formula_cell = formula_read
        .data
        .get("cells")
        .and_then(Value::as_array)
        .and_then(|cells| cells.first())
        .ok_or_else(|| test_error("formula range.read returned no cell"))?;
    let formula_text = formula_cell
        .get("value_text")
        .and_then(Value::as_str)
        .ok_or_else(|| test_error("formula range.read omitted value_text"))?;
    if !formula_text.contains("A1") || !formula_text.contains("B1") {
        return Err(test_error(format!(
            "formula range.read returned unexpected formula `{formula_text}`"
        )));
    }
    Ok(())
}

fn read_text_cell(
    handlers: &RealExcelHandlers,
    call: &ExcelCallContext,
    token: &str,
) -> TestResult {
    let text_read = handlers.range_read(
        call,
        &arguments(json!({
            "session_id": token,
            "range": {
                "kind": "a1",
                "worksheet": {"kind": "name", "value": "Sheet1"},
                "range": "B2"
            },
            "mode": "text"
        }))?,
    )?;
    let text_cell = text_read
        .data
        .get("cells")
        .and_then(Value::as_array)
        .and_then(|cells| cells.first())
        .ok_or_else(|| test_error("text range.read returned no cell"))?;
    if text_cell.get("value_text").and_then(Value::as_str) != Some("hello") {
        return Err(test_error("text range.read did not return `hello`"));
    }
    Ok(())
}

fn summarize_sales_data(
    handlers: &RealExcelHandlers,
    call: &ExcelCallContext,
    token: &str,
) -> TestResult {
    let summary = handlers.summarize(
        call,
        &arguments(json!({
            "session_id": token,
            "range": {"kind": "named_range", "name": "SalesData"},
            "mode": "value2"
        }))?,
    )?;
    for (field, expected) in [
        ("count", json!(4)),
        ("non_numeric_count", json!(1)),
        ("sum", json!("10")),
        ("min", json!("2")),
        ("max", json!("5")),
    ] {
        if summary.data.get(field) != Some(&expected) {
            return Err(test_error(format!(
                "range.summarize {field} mismatch: got {:?}, expected {expected}",
                summary.data.get(field)
            )));
        }
    }
    Ok(())
}

fn ensure_cross_task_rejected(
    handlers: &RealExcelHandlers,
    bus_id: &str,
    token: &str,
) -> TestResult {
    let foreign_call = test_context(bus_id, "task481-foreign-task")?;
    let cross_task = handlers
        .workbook_read(&foreign_call, &arguments(json!({ "session_id": token }))?)
        .err()
        .ok_or_else(|| test_error("cross-task workbook.read unexpectedly succeeded"))?;
    if cross_task.code() != ErrorCode::ToolInvalidArgs {
        return Err(test_error(format!(
            "cross-task workbook.read returned {:?}, expected ToolInvalidArgs",
            cross_task.code()
        )));
    }
    Ok(())
}

fn verify_cycle_workbook(input: &CycleInput, cycle: usize) -> TestResult<(u64, String)> {
    let after_bytes = fs::read(&input.workbook)
        .map_err(|error| io_error("read workbook after", &input.workbook, &error))?;
    let after_metadata = fs::metadata(&input.workbook)
        .map_err(|error| io_error("read metadata after", &input.workbook, &error))?;
    let after_modified = after_metadata
        .modified()
        .map_err(|error| test_error(format!("read workbook mtime after: {error}")))?;
    let after_digest = sha256_hex(&after_bytes);
    if after_bytes != input.before_bytes {
        return Err(test_error(format!(
            "cycle {cycle:02} changed workbook bytes: before={} after={after_digest}",
            input.before_digest
        )));
    }
    if after_metadata.len() != input.before_len || after_modified != input.before_modified {
        return Err(test_error(format!(
            "cycle {cycle:02} changed workbook size or mtime"
        )));
    }
    Ok((after_metadata.len(), after_digest))
}

fn run_cycle(workspace: &AcceptanceWorkspace, cycle: usize) -> TestResult {
    ensure_no_excel()?;
    let input = prepare_cycle_workbook(workspace, cycle)?;
    let bus_id = format!("task481-bus-{cycle:02}");
    let task_id = format!("task481-task-{cycle:02}");
    let started = Instant::now();
    let runtime = PlatformExcelT21Runtime::<ExcelComRunner>::start()
        .map_err(|error| test_error(format!("start real Excel runner: {error}")))?;
    let (sessions, _clock, _tokens) = test_registry(&bus_id)?;
    let handlers = Arc::new(ExcelT21Handlers::new(Arc::new(runtime), sessions));
    let mut shutdown_guard = ShutdownGuard {
        handlers: Arc::clone(&handlers),
        armed: true,
    };
    let call = test_context(&bus_id, &task_id)?;
    let (token, opened_worksheets) = open_handler_session(&handlers, &call, &input.workbook_text)?;
    let range_cells = read_value_range(&handlers, &call, &token)?;
    read_formula_cell(&handlers, &call, &token)?;
    read_text_cell(&handlers, &call, &token)?;
    summarize_sales_data(&handlers, &call, &token)?;
    ensure_cross_task_rejected(&handlers, &bus_id, &token)?;
    handlers
        .shutdown()
        .map_err(|error| test_error(format!("real Excel task-end shutdown failed: {error}")))?;
    shutdown_guard.disarm();
    drop(shutdown_guard);
    drop(handlers);
    wait_for_no_excel(PROCESS_CONVERGENCE_TIMEOUT)?;
    let (bytes, digest) = verify_cycle_workbook(&input, cycle)?;
    workspace.append_log(&format!(
        "cycle={cycle:02} workbook={} bytes={bytes} sha256={digest} mtime_unchanged=true open_worksheets={opened_worksheets} range_cells={range_cells} summary_sum=10 final_excel_exe=0 elapsed_ms={}",
        input.workbook.display(),
        started.elapsed().as_millis()
    ))
}

fn run_acceptance(label: &str, cycles: usize) -> TestResult {
    let workspace = AcceptanceWorkspace::prepare(label)?;
    ensure_no_excel()?;
    let started = Instant::now();
    for cycle in 1..=cycles {
        run_cycle(&workspace, cycle)?;
    }
    wait_for_no_excel(PROCESS_CONVERGENCE_TIMEOUT)?;
    workspace.ensure_source_unchanged()?;
    workspace.append_log(&format!(
        "PASS label={label} cycles={cycles} final_excel_exe=0 source_unchanged=true elapsed_ms={}",
        started.elapsed().as_millis()
    ))
}

fn excel_process_ids() -> TestResult<Vec<u32>> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new("tasklist.exe")
        .args(["/FI", "IMAGENAME eq EXCEL.EXE", "/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| test_error(format!("run tasklist.exe: {error}")))?;
    if !output.status.success() {
        return Err(test_error(format!(
            "tasklist.exe exited with {}",
            output.status
        )));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut ids = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("\"EXCEL.EXE\",") {
            continue;
        }
        let pid_text = trimmed
            .split(',')
            .nth(1)
            .ok_or_else(|| test_error("tasklist output omitted EXCEL.EXE pid"))?
            .trim_matches('"');
        let pid = pid_text
            .parse::<u32>()
            .map_err(|error| test_error(format!("invalid EXCEL.EXE pid `{pid_text}`: {error}")))?;
        ids.push(pid);
    }
    Ok(ids)
}

fn ensure_no_excel() -> TestResult {
    let ids = excel_process_ids()?;
    if !ids.is_empty() {
        return Err(test_error(format!(
            "EXCEL.EXE must be closed before acceptance; found {ids:?}"
        )));
    }
    Ok(())
}

fn wait_for_no_excel(timeout: Duration) -> TestResult {
    let deadline = Instant::now() + timeout;
    loop {
        let ids = excel_process_ids()?;
        if ids.is_empty() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(test_error(format!(
                "EXCEL.EXE did not converge within {}s; found {ids:?}",
                timeout.as_secs()
            )));
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "TASK-481 human-present real Excel COM T2.1 read-only acceptance"]
fn test_windows_excel_t21_real_read_acceptance_single() -> TestResult {
    run_acceptance("single", 1)
}

#[test]
#[ignore = "TASK-481 human-present real Excel COM T2.1 read-only acceptance"]
fn test_windows_excel_t21_real_read_acceptance_ten_cycles() -> TestResult {
    run_acceptance("ten", 10)
}
