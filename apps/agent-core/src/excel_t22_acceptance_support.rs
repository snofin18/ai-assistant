//! Shared support for the TASK-480/TASK-484 human-present wired-runtime acceptance.
//!
//! Responsibilities:
//! - resolve the explicit workbook fixture, helper image, and repository-external evidence roots;
//! - run bounded process probes and record complete process identities;
//! - launch the self-test guest actor and guarantee owned-process cleanup;
//! - inspect workbook bytes, journal phases, and shadow-root entries for evidence logs.
//!
//! Boundaries:
//! - test-only module compiled only through `excel_t22_runtime_tests.rs`;
//! - never runs from the production binary path and never edits the source fixture.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use assistant_platform_windows::excel_save_helper_client::ExcelSaveHelperConfig;
use assistant_platform_windows::excel_save_helper_shadow::MAX_SAVE_HELPER_SHADOW_BYTES;
use assistant_storage::BlobId;
use serde_json::Value;

pub type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

const WORKBOOK_ENV: &str = "TASK480_ACCEPTANCE_WORKBOOK";
const EVIDENCE_ENV: &str = "TASK480_ACCEPTANCE_EVIDENCE_DIR";
const HELPER_ENV: &str = "TASK480_ACCEPTANCE_HELPER";
const GUEST_MODE_ENV: &str = "TASK480_GUEST_MODE";
const GUEST_HELPER_ENV: &str = "TASK480_GUEST_HELPER";
const GUEST_HOST_ENV: &str = "TASK480_GUEST_HOST_IMAGE";
const GUEST_JOURNAL_ENV: &str = "TASK480_GUEST_JOURNAL_ROOT";
const GUEST_SHADOW_ENV: &str = "TASK480_GUEST_SHADOW_ROOT";
const GUEST_WORKBOOK_ENV: &str = "TASK480_GUEST_WORKBOOK";
const GUEST_TIMEOUT_ENV: &str = "TASK480_GUEST_TIMEOUT_MS";
const GUEST_MARKER_ENV: &str = "TASK480_GUEST_SAVED_MARKER";
const GUEST_TEST_NAME: &str =
    "excel_t22_runtime::tests::acceptance::test_windows_excel_t22_wired_acceptance_guest";
const HELPER_IMAGE: &str = "assistant-excel-save-helper.exe";
const EXCEL_IMAGE: &str = "EXCEL.EXE";
const TEST_SLEEPER_IMAGE: &str = "assistant-test-sleeper.exe";
const PROCESS_NOT_FOUND_EXIT_CODE: i32 = 3;
const PROCESS_POLL_INTERVAL: Duration = Duration::from_millis(50);
const PROCESS_PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const PROCESS_TERMINATION_TIMEOUT: Duration = Duration::from_secs(15);
const PROCESS_CONVERGENCE_TIMEOUT: Duration = Duration::from_secs(45);

pub fn test_error(message: impl Into<String>) -> Box<dyn std::error::Error> {
    Box::new(std::io::Error::other(message.into()))
}

fn io_error(context: &str, path: &Path, error: &std::io::Error) -> Box<dyn std::error::Error> {
    test_error(format!("{context} failed for {}: {error}", path.display()))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    BlobId::of_content(bytes).as_str().to_owned()
}

pub struct AcceptanceWorkspace {
    pub journal_root: PathBuf,
    pub shadow_root: PathBuf,
    pub workbook: PathBuf,
    pub helper_executable: PathBuf,
    pub host_image: PathBuf,
    pub evidence_root: PathBuf,
    pub source_workbook: PathBuf,
    pub source_bytes: Vec<u8>,
    pub log_path: PathBuf,
}

impl AcceptanceWorkspace {
    pub fn prepare(label: &str) -> TestResult<Self> {
        let source_workbook = source_workbook_from_environment()?;
        let source_bytes = fs::read(&source_workbook)
            .map_err(|error| io_error("read source workbook", &source_workbook, &error))?;
        let source_metadata = fs::metadata(&source_workbook)
            .map_err(|error| io_error("read source metadata", &source_workbook, &error))?;
        if source_metadata.len() > u64::try_from(MAX_SAVE_HELPER_SHADOW_BYTES).unwrap_or(u64::MAX) {
            return Err(test_error(
                "source workbook exceeds the 32 MiB shadow bound",
            ));
        }
        let evidence_root = create_evidence_root(label)?;
        let journal_root = evidence_root.join("journals");
        let shadow_root = evidence_root.join("shadows");
        for path in [&journal_root, &shadow_root] {
            fs::create_dir(path)
                .map_err(|error| io_error("create evidence directory", path, &error))?;
        }
        let workbook = evidence_root.join("workbook.xlsx");
        fs::copy(&source_workbook, &workbook)
            .map_err(|error| io_error("copy acceptance workbook", &workbook, &error))?;
        let workbook = normalized_local_path(&workbook, "acceptance workbook")?;
        let host_image = normalized_local_path(&current_executable()?, "host image")?;
        let helper_executable = helper_executable_path(&host_image)?;
        let workspace = Self {
            journal_root: normalized_local_path(&journal_root, "journal root")?,
            shadow_root: normalized_local_path(&shadow_root, "shadow root")?,
            workbook,
            helper_executable,
            host_image,
            evidence_root: normalized_local_path(&evidence_root, "evidence root")?,
            source_workbook,
            source_bytes,
            log_path: evidence_root.join("acceptance.log"),
        };
        workspace.append_log(&format!(
            "scenario={label} source={} source_bytes={} source_sha256={} workbook={} journal_root={} shadow_root={} helper={} host={}",
            workspace.source_workbook.display(),
            workspace.source_bytes.len(),
            sha256_hex(&workspace.source_bytes),
            workspace.workbook.display(),
            workspace.journal_root.display(),
            workspace.shadow_root.display(),
            workspace.helper_executable.display(),
            workspace.host_image.display(),
        ))?;
        Ok(workspace)
    }

    pub fn config(&self, timeout_ms: u64) -> TestResult<ExcelSaveHelperConfig> {
        Ok(ExcelSaveHelperConfig::new(
            &self.helper_executable,
            &self.host_image,
            &self.journal_root,
            &self.shadow_root,
            Duration::from_millis(timeout_ms),
        )?)
    }

    pub fn append_log(&self, line: &str) -> TestResult<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
            .map_err(|error| io_error("open acceptance log", &self.log_path, &error))?;
        writeln!(file, "{line}")
            .map_err(|error| io_error("write acceptance log", &self.log_path, &error))?;
        file.sync_all()
            .map_err(|error| io_error("sync acceptance log", &self.log_path, &error))
    }

    pub fn workbook_bytes(&self) -> TestResult<Vec<u8>> {
        fs::read(&self.workbook)
            .map_err(|error| io_error("read working workbook", &self.workbook, &error))
    }

    pub fn journal_phases(&self) -> TestResult<Vec<String>> {
        let mut phases = Vec::new();
        for entry in fs::read_dir(&self.journal_root)
            .map_err(|error| io_error("read journal root", &self.journal_root, &error))?
        {
            let entry = entry.map_err(|error| {
                io_error("read journal directory entry", &self.journal_root, &error)
            })?;
            if !entry.path().is_file() {
                continue;
            }
            let text = fs::read_to_string(entry.path())
                .map_err(|error| io_error("read journal file", &entry.path(), &error))?;
            let value = serde_json::from_str::<Value>(&text).map_err(|error| {
                test_error(format!("parse journal {}: {error}", entry.path().display()))
            })?;
            let phase = value
                .get("phase")
                .and_then(Value::as_str)
                .ok_or_else(|| test_error("journal omitted phase"))?;
            phases.push(phase.to_owned());
        }
        phases.sort();
        phases.dedup();
        Ok(phases)
    }

    pub fn journal_file_count(&self) -> TestResult<usize> {
        directory_entry_count(&self.journal_root, "journal root")
    }

    pub fn shadow_entry_count(&self) -> TestResult<usize> {
        directory_entry_count(&self.shadow_root, "shadow root")
    }

    pub fn ensure_source_unchanged(&self) -> TestResult<()> {
        let current = fs::read(&self.source_workbook).map_err(|error| {
            io_error(
                "read source workbook after acceptance",
                &self.source_workbook,
                &error,
            )
        })?;
        if current != self.source_bytes {
            return Err(test_error("source workbook changed during acceptance"));
        }
        Ok(())
    }
}

pub struct GuestConfig {
    pub helper_executable: PathBuf,
    pub host_image: PathBuf,
    pub journal_root: PathBuf,
    pub shadow_root: PathBuf,
    pub workbook: PathBuf,
    pub timeout_ms: u64,
    pub marker_path: PathBuf,
    pub mode: GuestMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestMode {
    SaveAndWait,
    OpenAndWait,
}

impl GuestConfig {
    pub fn from_environment() -> TestResult<Option<Self>> {
        let Some(mode) = std::env::var_os(GUEST_MODE_ENV) else {
            return Ok(None);
        };
        let mode = match mode.to_string_lossy().as_ref() {
            "save_and_wait" => GuestMode::SaveAndWait,
            "open_and_wait" => GuestMode::OpenAndWait,
            _ => return Err(test_error("unknown TASK-480/TASK-484 guest mode")),
        };
        let timeout_ms = required_env(GUEST_TIMEOUT_ENV)?
            .parse::<u64>()
            .map_err(|_| test_error("TASK-480 guest timeout is not an integer"))?;
        Ok(Some(Self {
            helper_executable: normalized_local_path(
                &PathBuf::from(required_env(GUEST_HELPER_ENV)?),
                "guest helper executable",
            )?,
            host_image: normalized_local_path(
                &PathBuf::from(required_env(GUEST_HOST_ENV)?),
                "guest host image",
            )?,
            journal_root: normalized_local_path(
                &PathBuf::from(required_env(GUEST_JOURNAL_ENV)?),
                "guest journal root",
            )?,
            shadow_root: normalized_local_path(
                &PathBuf::from(required_env(GUEST_SHADOW_ENV)?),
                "guest shadow root",
            )?,
            workbook: normalized_local_path(
                &PathBuf::from(required_env(GUEST_WORKBOOK_ENV)?),
                "guest workbook",
            )?,
            timeout_ms,
            marker_path: PathBuf::from(required_env(GUEST_MARKER_ENV)?),
            mode,
        }))
    }

    pub fn into_workspace(self) -> TestResult<AcceptanceWorkspace> {
        let source_bytes = fs::read(&self.workbook)
            .map_err(|error| io_error("read guest workbook", &self.workbook, &error))?;
        let evidence_root = self
            .marker_path
            .parent()
            .ok_or_else(|| test_error("guest marker has no parent"))?
            .to_path_buf();
        Ok(AcceptanceWorkspace {
            source_workbook: self.workbook.clone(),
            source_bytes,
            log_path: evidence_root.join("acceptance.log"),
            journal_root: self.journal_root,
            shadow_root: self.shadow_root,
            workbook: self.workbook,
            helper_executable: self.helper_executable,
            host_image: self.host_image,
            evidence_root,
        })
    }
}

pub struct OwnedGuest {
    child: Option<Child>,
    pub host_pid: u32,
    pub marker_path: PathBuf,
    journal_root: PathBuf,
    pub helper_identity: Option<ProcessIdentity>,
    pub excel_identity: Option<ProcessIdentity>,
    stdout_log: PathBuf,
    stderr_log: PathBuf,
}

impl OwnedGuest {
    pub fn wait_for_marker(&mut self, timeout: Duration) -> TestResult<()> {
        let deadline = Instant::now() + timeout;
        loop {
            if self.marker_path.exists() {
                return Ok(());
            }
            if let Some(child) = self.child.as_mut()
                && let Some(status) = child.try_wait()?
            {
                return Err(test_error(format!(
                    "guest exited before readiness marker: status={status}; stdout={}; stderr={}",
                    read_log(&self.stdout_log),
                    read_log(&self.stderr_log)
                )));
            }
            if Instant::now() >= deadline {
                return Err(test_error(format!(
                    "guest readiness marker timed out after {}s; stdout={}; stderr={}",
                    timeout.as_secs(),
                    read_log(&self.stdout_log),
                    read_log(&self.stderr_log)
                )));
            }
            thread::sleep(PROCESS_POLL_INTERVAL);
        }
    }

    pub fn wait_for_saved(&mut self, timeout: Duration) -> TestResult<()> {
        self.wait_for_marker(timeout)
    }

    pub fn capture_live_identities(&mut self) -> TestResult<()> {
        let (helper, excel) = read_journal_identities(&self.journal_root)?;
        self.helper_identity = Some(helper);
        self.excel_identity = Some(excel);
        Ok(())
    }

    pub fn kill_host_only(&mut self) -> TestResult<()> {
        let Some(mut child) = self.child.take() else {
            return Ok(());
        };
        let kill_result = child.kill();
        let status = wait_child_exit(&mut child, PROCESS_CONVERGENCE_TIMEOUT)?;
        if kill_result.is_err() && status.success() {
            return Err(test_error(
                "guest host reported exit without a requested kill",
            ));
        }
        Ok(())
    }

    pub fn close_stdin_and_wait(&mut self, timeout: Duration) -> TestResult<ExitStatus> {
        let Some(child) = self.child.as_mut() else {
            return Err(test_error("guest child is not owned"));
        };
        drop(child.stdin.take());
        let status = wait_child_exit(child, timeout)?;
        self.child = None;
        Ok(status)
    }
}

impl Drop for OwnedGuest {
    fn drop(&mut self) {
        if (self.helper_identity.is_none() || self.excel_identity.is_none())
            && let Ok((helper, excel)) = read_journal_identities(&self.journal_root)
        {
            self.helper_identity.get_or_insert(helper);
            self.excel_identity.get_or_insert(excel);
        }
        if let Some(mut child) = self.child.take() {
            let _ = taskkill(self.host_pid, true);
            let _ = wait_child_exit(&mut child, PROCESS_CONVERGENCE_TIMEOUT);
        }
        for identity in [self.helper_identity.as_ref(), self.excel_identity.as_ref()]
            .into_iter()
            .flatten()
        {
            let _ = terminate_identity(identity, true, PROCESS_TERMINATION_TIMEOUT);
        }
    }
}

pub fn spawn_guest(workspace: &AcceptanceWorkspace, timeout_ms: u64) -> TestResult<OwnedGuest> {
    spawn_guest_with_mode(workspace, timeout_ms, "save_and_wait", "guest-saved.ready")
}

pub fn spawn_guest_with_mode(
    workspace: &AcceptanceWorkspace,
    timeout_ms: u64,
    mode: &str,
    marker_name: &str,
) -> TestResult<OwnedGuest> {
    let marker_path = workspace.evidence_root.join(marker_name);
    if marker_path.exists() {
        return Err(test_error("guest marker already exists"));
    }
    let stdout_log = workspace.evidence_root.join("guest.stdout.log");
    let stderr_log = workspace.evidence_root.join("guest.stderr.log");
    let stdout = File::create(&stdout_log)
        .map_err(|error| io_error("create guest stdout log", &stdout_log, &error))?;
    let stderr = File::create(&stderr_log)
        .map_err(|error| io_error("create guest stderr log", &stderr_log, &error))?;
    let mut command = Command::new(&workspace.host_image);
    command
        .arg(GUEST_TEST_NAME)
        .arg("--exact")
        .arg("--nocapture")
        .arg("--test-threads=1")
        .env(GUEST_MODE_ENV, mode)
        .env(GUEST_HELPER_ENV, &workspace.helper_executable)
        .env(GUEST_HOST_ENV, &workspace.host_image)
        .env(GUEST_JOURNAL_ENV, &workspace.journal_root)
        .env(GUEST_SHADOW_ENV, &workspace.shadow_root)
        .env(GUEST_WORKBOOK_ENV, &workspace.workbook)
        .env(GUEST_TIMEOUT_ENV, timeout_ms.to_string())
        .env(GUEST_MARKER_ENV, &marker_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    let child = command
        .spawn()
        .map_err(|error| test_error(format!("spawn TASK-480 guest: {error}")))?;
    Ok(OwnedGuest {
        host_pid: child.id(),
        child: Some(child),
        marker_path,
        journal_root: workspace.journal_root.clone(),
        helper_identity: None,
        excel_identity: None,
        stdout_log,
        stderr_log,
    })
}

pub fn write_acceptance_summary(label: &str, lines: &[String]) -> TestResult<PathBuf> {
    let base = std::env::var_os(EVIDENCE_ENV).map_or_else(std::env::temp_dir, PathBuf::from);
    let base = normalized_or_created_directory(&base, "evidence base")?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| test_error(format!("system clock failed: {error}")))?
        .as_nanos();
    let path = base.join(format!(
        "task484-{}-{nonce}-{label}.summary.log",
        std::process::id()
    ));
    let mut file = File::create(&path)
        .map_err(|error| io_error("create acceptance summary", &path, &error))?;
    for line in lines {
        writeln!(file, "{line}")
            .map_err(|error| io_error("write acceptance summary", &path, &error))?;
    }
    file.sync_all()
        .map_err(|error| io_error("sync acceptance summary", &path, &error))?;
    Ok(path)
}

pub fn ensure_no_acceptance_processes(context: &str) -> TestResult<()> {
    for image in [EXCEL_IMAGE, HELPER_IMAGE] {
        let ids = process_ids(image)?;
        if !ids.is_empty() {
            return Err(test_error(format!(
                "{context}: {image} must be closed before acceptance, found {ids:?}"
            )));
        }
    }
    Ok(())
}

pub fn wait_for_no_acceptance_processes(timeout: Duration, context: &str) -> TestResult<()> {
    let deadline = Instant::now() + timeout;
    loop {
        let excel = process_ids(EXCEL_IMAGE)?;
        let helper = process_ids(HELPER_IMAGE)?;
        if excel.is_empty() && helper.is_empty() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(test_error(format!(
                "{context}: processes did not converge, EXCEL.EXE={excel:?}, helper={helper:?}"
            )));
        }
        thread::sleep(PROCESS_POLL_INTERVAL);
    }
}

pub fn process_ids(image_name: &str) -> TestResult<Vec<u32>> {
    let filter = format!("IMAGENAME eq {image_name}");
    let output = run_bounded_tool(
        "tasklist.exe",
        &["/FI", filter.as_str(), "/FO", "CSV", "/NH"],
        true,
        PROCESS_PROBE_TIMEOUT,
        "inspect process image",
    )?;
    if !output.status.success() {
        return Err(test_error(format!(
            "tasklist failed for {image_name}: {}",
            output.status
        )));
    }
    let prefix = format!("\"{image_name}\",\"");
    let mut ids = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Some(rest) = line.trim().strip_prefix(&prefix) else {
            continue;
        };
        let Some((pid_text, _)) = rest.split_once('"') else {
            return Err(test_error("tasklist returned malformed process row"));
        };
        let pid = pid_text
            .parse::<u32>()
            .map_err(|error| test_error(format!("invalid tasklist pid: {error}")))?;
        ids.push(pid);
    }
    Ok(ids)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessIdentity {
    pub process_id: u32,
    pub start_time_100ns: u64,
    pub executable_path: String,
}

pub fn read_journal_identities(
    journal_root: &Path,
) -> TestResult<(ProcessIdentity, ProcessIdentity)> {
    let mut helper = None;
    let mut excel = None;
    for entry in fs::read_dir(journal_root)
        .map_err(|error| io_error("read journal root", journal_root, &error))?
    {
        let entry = entry
            .map_err(|error| io_error("read journal directory entry", journal_root, &error))?;
        if !entry.path().is_file() {
            continue;
        }
        let text = fs::read_to_string(entry.path())
            .map_err(|error| io_error("read journal file", &entry.path(), &error))?;
        let value = serde_json::from_str::<Value>(&text).map_err(|error| {
            test_error(format!("parse journal {}: {error}", entry.path().display()))
        })?;
        if let Some(identity) = parse_identity_field(&value, "helper_identity")? {
            merge_identity(&mut helper, identity, "helper")?;
        }
        if let Some(identity) = parse_identity_field(&value, "excel_identity")? {
            merge_identity(&mut excel, identity, "Excel")?;
        }
    }
    let helper = helper.ok_or_else(|| test_error("journal family omitted helper identity"))?;
    let excel = excel.ok_or_else(|| test_error("journal family omitted Excel identity"))?;
    Ok((helper, excel))
}

fn parse_identity_field(value: &Value, field: &str) -> TestResult<Option<ProcessIdentity>> {
    let Some(identity) = value.get(field) else {
        return Ok(None);
    };
    if identity.is_null() {
        return Ok(None);
    }
    let process_id = identity
        .get("process_id")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value != 0)
        .ok_or_else(|| test_error(format!("journal {field} has an invalid process id")))?;
    let start_time_100ns = identity
        .get("start_time_100ns")
        .and_then(Value::as_u64)
        .filter(|value| *value != 0)
        .ok_or_else(|| test_error(format!("journal {field} has an invalid creation time")))?;
    let executable_path = identity
        .get("executable_path")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty() && Path::new(value).is_absolute())
        .ok_or_else(|| test_error(format!("journal {field} has an invalid executable path")))?
        .to_owned();
    Ok(Some(ProcessIdentity {
        process_id,
        start_time_100ns,
        executable_path,
    }))
}

fn merge_identity(
    slot: &mut Option<ProcessIdentity>,
    identity: ProcessIdentity,
    label: &str,
) -> TestResult<()> {
    if let Some(existing) = slot {
        if *existing != identity {
            return Err(test_error(format!(
                "journal family contains inconsistent {label} identity"
            )));
        }
    } else {
        *slot = Some(identity);
    }
    Ok(())
}

pub fn probe_process_identity(process_id: u32) -> TestResult<Option<ProcessIdentity>> {
    let probe = test_sleeper_executable_path()?;
    let probe_text = probe.to_string_lossy();
    let process_id_text = process_id.to_string();
    let output = run_bounded_tool(
        &probe_text,
        &["--probe", process_id_text.as_str()],
        true,
        PROCESS_PROBE_TIMEOUT,
        "probe process identity",
    )?;
    if output.status.code() == Some(PROCESS_NOT_FOUND_EXIT_CODE) {
        return Ok(None);
    }
    if !output.status.success() {
        return Err(test_error(format!(
            "process identity probe failed for pid {process_id}: {}",
            output.status
        )));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut lines = text.lines();
    let start_time_100ns = lines
        .next()
        .and_then(|line| line.trim().parse::<u64>().ok())
        .filter(|value| *value != 0)
        .ok_or_else(|| test_error("process identity probe omitted creation time"))?;
    let executable_path = lines
        .next()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| test_error("process identity probe omitted executable path"))?
        .to_owned();
    if lines.next().is_some() {
        return Err(test_error(
            "process identity probe returned unexpected trailing output",
        ));
    }
    Ok(Some(ProcessIdentity {
        process_id,
        start_time_100ns,
        executable_path,
    }))
}

pub fn terminate_identity(
    identity: &ProcessIdentity,
    tree: bool,
    timeout: Duration,
) -> TestResult<()> {
    let Some(current) = probe_process_identity(identity.process_id)? else {
        return Ok(());
    };
    if current.start_time_100ns != identity.start_time_100ns
        || !same_image_path(&current.executable_path, &identity.executable_path)
    {
        return Err(test_error(format!(
            "process identity changed for pid {}; refusing to terminate",
            identity.process_id
        )));
    }
    taskkill(identity.process_id, tree)?;
    let deadline = Instant::now() + timeout;
    loop {
        if probe_process_identity(identity.process_id)?.is_none() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(test_error(format!(
                "process {} did not exit after termination",
                identity.process_id
            )));
        }
        thread::sleep(PROCESS_POLL_INTERVAL);
    }
}

fn taskkill(process_id: u32, tree: bool) -> TestResult<()> {
    let pid_text = process_id.to_string();
    let args = if tree {
        vec!["/PID", pid_text.as_str(), "/T", "/F"]
    } else {
        vec!["/PID", pid_text.as_str(), "/F"]
    };
    let output = run_bounded_tool(
        "taskkill.exe",
        &args,
        false,
        PROCESS_TERMINATION_TIMEOUT,
        "terminate process",
    )?;
    if output.status.success() || probe_process_identity(process_id)?.is_none() {
        return Ok(());
    }
    Err(test_error(format!(
        "taskkill failed for pid {process_id}: {}",
        output.status
    )))
}

pub fn wait_child_exit(child: &mut Child, timeout: Duration) -> TestResult<ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err(test_error(format!(
                "child pid {} did not exit within {}s",
                child.id(),
                timeout.as_secs()
            )));
        }
        thread::sleep(PROCESS_POLL_INTERVAL);
    }
}

struct ToolOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
}

fn run_bounded_tool(
    program: &str,
    args: &[&str],
    capture_stdout: bool,
    timeout: Duration,
    context: &str,
) -> TestResult<ToolOutput> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(if capture_stdout {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|error| test_error(format!("spawn {context}: {error}")))?;
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            let mut stdout = Vec::new();
            if capture_stdout && let Some(mut pipe) = child.stdout.take() {
                pipe.read_to_end(&mut stdout)?;
            }
            return Ok(ToolOutput { status, stdout });
        }
        if Instant::now() >= deadline {
            let kill = child.kill();
            let wait = child.wait();
            return Err(test_error(format!(
                "{context} timed out after {}s; kill={kill:?}; wait={wait:?}",
                timeout.as_secs()
            )));
        }
        thread::sleep(PROCESS_POLL_INTERVAL);
    }
}

fn source_workbook_from_environment() -> TestResult<PathBuf> {
    let value = std::env::var_os(WORKBOOK_ENV).ok_or_else(|| {
        test_error(format!(
            "{WORKBOOK_ENV} must point to one local .xlsx fixture"
        ))
    })?;
    let path = normalized_local_path(&PathBuf::from(value), "acceptance source workbook")?;
    if path
        .extension()
        .and_then(|value| value.to_str())
        .is_none_or(|value| !value.eq_ignore_ascii_case("xlsx"))
    {
        return Err(test_error("acceptance source workbook must use .xlsx"));
    }
    if !path.is_file() {
        return Err(test_error(
            "acceptance source workbook must be one regular file",
        ));
    }
    Ok(path)
}

fn create_evidence_root(label: &str) -> TestResult<PathBuf> {
    let base = std::env::var_os(EVIDENCE_ENV).map_or_else(std::env::temp_dir, PathBuf::from);
    let base = normalized_or_created_directory(&base, "evidence base")?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| test_error(format!("system clock failed: {error}")))?
        .as_nanos();
    let root = base.join(format!("task480-{}-{nonce}-{label}", std::process::id()));
    fs::create_dir(&root).map_err(|error| io_error("create evidence root", &root, &error))?;
    Ok(root)
}

fn helper_executable_path(host_image: &Path) -> TestResult<PathBuf> {
    if let Some(value) = std::env::var_os(HELPER_ENV) {
        return normalized_local_path(&PathBuf::from(value), "helper executable");
    }
    let debug_dir = host_image
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| test_error("host image has no target/debug ancestor"))?;
    let helper = debug_dir.join(HELPER_IMAGE);
    if !helper.is_file() {
        return Err(test_error(format!(
            "missing helper executable {}; build it or set {HELPER_ENV}",
            helper.display()
        )));
    }
    normalized_local_path(&helper, "helper executable")
}

fn test_sleeper_executable_path() -> TestResult<PathBuf> {
    let host_image = normalized_local_path(&current_executable()?, "host image")?;
    let debug_dir = host_image
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| test_error("host image has no target/debug ancestor"))?;
    let probe = debug_dir.join(TEST_SLEEPER_IMAGE);
    if !probe.is_file() {
        return Err(test_error(format!(
            "missing test process probe {}; build assistant-test-sleeper",
            probe.display()
        )));
    }
    normalized_local_path(&probe, "test process probe")
}

fn normalized_or_created_directory(path: &Path, context: &str) -> TestResult<PathBuf> {
    if !path.is_absolute() {
        return Err(test_error(format!("{context} must be absolute")));
    }
    fs::create_dir_all(path).map_err(|error| io_error("create directory", path, &error))?;
    normalized_local_path(path, context)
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

fn current_executable() -> TestResult<PathBuf> {
    std::env::current_exe()
        .map_err(|error| test_error(format!("current executable failed: {error}")))
}

fn directory_entry_count(root: &Path, context: &str) -> TestResult<usize> {
    fs::read_dir(root)
        .map_err(|error| io_error("read directory", root, &error))?
        .try_fold(0_usize, |count, entry| {
            entry
                .map(|_| count.saturating_add(1))
                .map_err(|error| io_error(context, root, &error))
        })
}

fn required_env(name: &str) -> TestResult<String> {
    std::env::var(name).map_err(|_| test_error(format!("missing environment variable {name}")))
}

fn read_log(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| format!("<unreadable: {error}>"))
}

fn same_image_path(first: &str, second: &str) -> bool {
    normalize_image_path(first) == normalize_image_path(second)
}

fn normalize_image_path(path: &str) -> String {
    path.strip_prefix(r"\\?\")
        .unwrap_or(path)
        .replace('/', "\\")
        .to_ascii_lowercase()
}
