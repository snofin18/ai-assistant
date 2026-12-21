//! Human-present real Excel acceptance harness for the save-helper binary.
//!
//! Responsibilities:
//! - launch the real helper binary through its fixed local-control CLI;
//! - drive `start_session -> open_writable -> execute_scalar_save -> heartbeat
//!   -> rollback -> shutdown` over authenticated local-control IPC;
//! - verify the save receipt, stable file digests, exact byte restore, journal
//!   phases, shadow cleanup, helper exit, and zero `EXCEL.EXE` processes;
//! - preserve each round's workbook copy, journals, shadows, and acceptance log.
//!
//! Boundaries:
//! - the real scenarios are ignored and require a human-present explicit run;
//! - no production API, registry, `ToolBus`, `tools.json`, dependency, or schema change;
//! - no user workbook is opened; each round copies the explicit fixture first.
//!
//! Invariants:
//! 1. `EXCEL.EXE` must be empty before and after every acceptance round;
//! 2. each round uses a fresh helper, workbook copy, journal root, and shadow root;
//! 3. rollback restores the exact original bytes after the save changes the digest;
//! 4. failures return typed errors and a live helper child is terminated and reaped.

#![cfg(windows)]
#![allow(clippy::print_stderr)]

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};
use assistant_platform_windows::excel_save_helper_shadow::{
    MAX_SAVE_HELPER_SHADOW_BYTES, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT,
    read_stable_workbook_file_sha256,
};

#[path = "support/excel_save_helper_acceptance_process.rs"]
mod helper_process;

#[path = "support/excel_save_helper_acceptance_ipc.rs"]
mod ipc;

#[path = "support/excel_save_helper_acceptance_journal.rs"]
mod journal;

const WORKBOOK_ENVIRONMENT: &str = "EXCEL_SAVE_HELPER_ACCEPTANCE_WORKBOOK";
const EVIDENCE_ROOT_ENVIRONMENT: &str = "EXCEL_SAVE_HELPER_ACCEPTANCE_EVIDENCE_DIR";
const EXCEL_CONVERGENCE_TIMEOUT: Duration = Duration::from_secs(45);
const HELPER_EXIT_TIMEOUT: Duration = Duration::from_secs(45);

struct AcceptanceConfiguration {
    source_workbook: PathBuf,
    source_bytes: Vec<u8>,
    source_digest: String,
    evidence_root: PathBuf,
}

struct RoundPaths {
    journal_root: PathBuf,
    shadow_root: PathBuf,
    workbook: PathBuf,
    workbook_text: String,
    pre_digest: String,
}

impl AcceptanceConfiguration {
    fn from_environment() -> PlatformResult<Self> {
        let source_workbook =
            workbook_path_from_environment(std::env::var_os(WORKBOOK_ENVIRONMENT))?;
        let source_workbook = canonical_local_path(&source_workbook, "acceptance source workbook")?;
        if !source_workbook
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("xlsx"))
        {
            return Err(acceptance_error(
                "acceptance source workbook must use the .xlsx extension",
            ));
        }
        let metadata = fs::metadata(&source_workbook).map_err(|error| {
            acceptance_io_error(
                "read acceptance source workbook metadata",
                &source_workbook,
                &error,
            )
        })?;
        if !metadata.is_file() {
            return Err(acceptance_error(
                "acceptance source workbook must be one regular file",
            ));
        }
        let maximum_bytes = u64::try_from(MAX_SAVE_HELPER_SHADOW_BYTES)
            .map_err(|_| acceptance_error("acceptance workbook byte bound overflowed"))?;
        if metadata.len() > maximum_bytes {
            return Err(acceptance_error(
                "acceptance source workbook exceeds the 32 MiB save-helper shadow bound",
            ));
        }
        let source_bytes = fs::read(&source_workbook).map_err(|error| {
            acceptance_io_error("read acceptance source workbook", &source_workbook, &error)
        })?;
        let source_digest =
            read_stable_workbook_file_sha256(&source_workbook, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT)?;
        let evidence_root = create_evidence_root()?;
        Ok(Self {
            source_workbook,
            source_bytes,
            source_digest,
            evidence_root,
        })
    }
}

fn workbook_path_from_environment(value: Option<OsString>) -> PlatformResult<PathBuf> {
    value.map(PathBuf::from).ok_or_else(|| {
        acceptance_error(format!(
            "{WORKBOOK_ENVIRONMENT} must point to one existing local .xlsx fixture"
        ))
    })
}

fn evidence_base_from_environment(value: Option<OsString>) -> PlatformResult<PathBuf> {
    let base = value.map_or_else(std::env::temp_dir, PathBuf::from);
    validate_local_path_syntax(&base, "acceptance evidence directory")?;
    validate_existing_ancestor_local(&base, "acceptance evidence directory")?;
    Ok(base)
}

fn create_evidence_root() -> PlatformResult<PathBuf> {
    let base = evidence_base_from_environment(std::env::var_os(EVIDENCE_ROOT_ENVIRONMENT))?;
    fs::create_dir_all(&base).map_err(|error| {
        acceptance_io_error("create acceptance evidence base directory", &base, &error)
    })?;
    let base = canonical_local_path(&base, "acceptance evidence base directory")?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| acceptance_error(format!("system clock failed: {error}")))?
        .as_nanos();
    let root = base.join(format!("task468-{}-{nonce}", std::process::id()));
    fs::create_dir(&root)
        .map_err(|error| acceptance_io_error("create acceptance evidence root", &root, &error))?;
    Ok(root)
}

fn canonical_local_path(path: &Path, context: &str) -> PlatformResult<PathBuf> {
    validate_local_path_syntax(path, context)?;
    let canonical = fs::canonicalize(path)
        .map_err(|error| acceptance_io_error("canonicalize", path, &error))?;
    let text = canonical
        .to_str()
        .ok_or_else(|| acceptance_error(format!("{context} is not valid UTF-8")))?;
    let normalized = text.strip_prefix(r"\\?\UNC\").map_or_else(
        || PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text)),
        |unc| PathBuf::from(format!(r"\\{unc}")),
    );
    validate_local_path_syntax(&normalized, context)?;
    Ok(normalized)
}

fn validate_local_path_syntax(path: &Path, context: &str) -> PlatformResult<()> {
    let Some(text) = path.to_str() else {
        return Err(acceptance_error(format!("{context} is not valid UTF-8")));
    };
    if path.as_os_str().is_empty()
        || !path.is_absolute()
        || text.len() > 32_768
        || text.contains("://")
        || text.chars().any(char::is_control)
    {
        return Err(acceptance_error(format!(
            "{context} must be an absolute, bounded local path"
        )));
    }
    for component in path.components() {
        match component {
            Component::CurDir | Component::ParentDir => {
                return Err(acceptance_error(format!(
                    "{context} must not contain dot components"
                )));
            }
            Component::Prefix(prefix) => match prefix.kind() {
                Prefix::UNC(_, _)
                | Prefix::VerbatimUNC(_, _)
                | Prefix::DeviceNS(_)
                | Prefix::Verbatim(_) => {
                    return Err(acceptance_error(format!(
                        "{context} must remain on a local disk path"
                    )));
                }
                Prefix::Disk(_) | Prefix::VerbatimDisk(_) => {}
            },
            Component::RootDir | Component::Normal(_) => {}
        }
    }
    Ok(())
}

fn validate_existing_ancestor_local(path: &Path, context: &str) -> PlatformResult<()> {
    let mut ancestor = path.to_path_buf();
    loop {
        match fs::metadata(&ancestor) {
            Ok(_) => {
                canonical_local_path(&ancestor, context)?;
                return Ok(());
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if !ancestor.pop() {
                    return Err(acceptance_error(format!(
                        "{context} has no existing local ancestor"
                    )));
                }
            }
            Err(error) => {
                return Err(acceptance_io_error(
                    "inspect existing path ancestor",
                    &ancestor,
                    &error,
                ));
            }
        }
    }
}

fn prepare_round(
    configuration: &AcceptanceConfiguration,
    run: usize,
) -> PlatformResult<RoundPaths> {
    let run_root = configuration.evidence_root.join(format!("run-{run:02}"));
    let journal_root = run_root.join("journals");
    let shadow_root = run_root.join("shadows");
    for path in [&journal_root, &shadow_root] {
        fs::create_dir_all(path).map_err(|error| {
            acceptance_io_error("create acceptance round directory", path, &error)
        })?;
        if directory_entry_count(path, "acceptance round directory")? != 0 {
            return Err(acceptance_error(format!(
                "acceptance round directory was not empty: {}",
                path.display()
            )));
        }
    }
    let workbook = run_root.join("workbook.xlsx");
    fs::copy(&configuration.source_workbook, &workbook)
        .map_err(|error| acceptance_io_error("copy acceptance workbook", &workbook, &error))?;
    let workbook = canonical_local_path(&workbook, "acceptance working workbook")?;
    let workbook_text = workbook
        .to_str()
        .ok_or_else(|| acceptance_error("acceptance workbook path is not valid UTF-8"))?
        .to_owned();
    let pre_digest =
        read_stable_workbook_file_sha256(&workbook, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT)?;
    if pre_digest != configuration.source_digest {
        return Err(acceptance_error(format!(
            "working workbook digest {pre_digest} differs from source digest {}",
            configuration.source_digest
        )));
    }
    Ok(RoundPaths {
        journal_root,
        shadow_root,
        workbook,
        workbook_text,
        pre_digest,
    })
}

fn run_real_acceptance(repetitions: usize) -> PlatformResult<()> {
    let configuration = AcceptanceConfiguration::from_environment()?;
    eprintln!(
        "TASK-468 acceptance source={} evidence_root={}",
        configuration.source_workbook.display(),
        configuration.evidence_root.display()
    );
    for run in 1..=repetitions {
        helper_process::ensure_no_excel_processes("before acceptance round")?;
        run_real_acceptance_round(&configuration, run)?;
    }
    Ok(())
}

fn run_real_acceptance_round(
    configuration: &AcceptanceConfiguration,
    run: usize,
) -> PlatformResult<()> {
    let paths = prepare_round(configuration, run)?;
    let mut launched = helper_process::launch_helper(&paths.journal_root, &paths.shadow_root)?;
    let result = run_launched_acceptance_round(configuration, &paths, &mut launched, run);
    if let Err(error) = result {
        return match cleanup_failed_acceptance_round(&mut launched) {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(PlatformError::new(
                ErrorCode::Fatal,
                format!("{error}; failed-round cleanup also failed: {cleanup_error}"),
            )),
        };
    }
    Ok(())
}

fn run_launched_acceptance_round(
    configuration: &AcceptanceConfiguration,
    paths: &RoundPaths,
    launched: &mut helper_process::LaunchedHelper,
    run: usize,
) -> PlatformResult<()> {
    let helper_identity = launched.helper.identity().clone();
    let mut transport = ipc::open_control_session(launched)?;
    let scalar_text = format!("TASK-468-run-{run:02}");
    let (excel_identity, post_digest, save_response) = perform_open_and_save(
        &mut transport,
        launched.pipe_name(),
        &helper_identity,
        &paths.workbook_text,
        &scalar_text,
        &paths.pre_digest,
    )?;
    perform_heartbeat_rollback_shutdown(&mut transport, launched.pipe_name(), &helper_identity)?;
    drop(transport);
    let exit_status = launched.helper.wait_for_exit(HELPER_EXIT_TIMEOUT)?;
    if !exit_status.success() {
        return Err(acceptance_error(format!(
            "real save helper exited unsuccessfully: {exit_status}"
        )));
    }
    helper_process::wait_for_no_excel_processes(
        EXCEL_CONVERGENCE_TIMEOUT,
        "after acceptance round",
    )?;
    verify_restored_round(configuration, paths, &post_digest)?;
    verify_journal_phases(
        &paths.journal_root,
        &helper_identity,
        launched.pipe_name(),
        &excel_identity,
        &paths.workbook_text,
        &save_response,
    )?;
    let summary = format!(
        "run={run:02} workbook={} helper_pid={} excel_pid={} pre_digest={} post_digest={post_digest} restored_digest={} journal_phases=6 shadows=0 EXCEL.EXE=0 helper_exit=0",
        paths.workbook.display(),
        helper_identity.process_id,
        excel_identity.process_id,
        paths.pre_digest,
        configuration.source_digest,
    );
    append_round_log(&configuration.evidence_root, &summary)?;
    eprintln!("TASK-468 {summary}");
    Ok(())
}

fn cleanup_failed_acceptance_round(
    launched: &mut helper_process::LaunchedHelper,
) -> PlatformResult<()> {
    let helper_cleanup = launched.helper.terminate_and_reap();
    let excel_cleanup = helper_process::wait_for_no_excel_processes(
        EXCEL_CONVERGENCE_TIMEOUT,
        "after failed acceptance round",
    );
    match (helper_cleanup, excel_cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
        (Err(helper_error), Err(excel_error)) => Err(PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "failed-round helper cleanup failed: {helper_error}; Excel convergence failed: {excel_error}"
            ),
        )),
    }
}

fn perform_open_and_save(
    transport: &mut assistant_ipc::NamedPipeTransport,
    pipe_name: &str,
    helper_identity: &helper_process::ProcessIdentity,
    workbook_text: &str,
    scalar_text: &str,
    pre_digest: &str,
) -> PlatformResult<(
    helper_process::ProcessIdentity,
    String,
    assistant_ipc::LocalControlResponse,
)> {
    let start_payload = ipc::workbook_path_payload("start_session", workbook_text);
    let start = ipc::send_round_request(
        transport,
        "start_session",
        "start-session",
        helper_identity,
        pipe_name,
        &start_payload,
    )?;
    ipc::require_accepted_phase(&start, "open")?;

    let open_payload = ipc::workbook_path_payload("open_writable", workbook_text);
    let open = ipc::send_round_request(
        transport,
        "open_writable",
        "open-writable",
        helper_identity,
        pipe_name,
        &open_payload,
    )?;
    ipc::require_accepted_phase(&open, "writing")?;
    let excel_identity = ipc::parse_excel_identity(&open)?;
    if !helper_process::excel_process_ids()?.contains(&excel_identity.process_id) {
        return Err(acceptance_error(
            "open_writable returned an Excel process id that is not visible",
        ));
    }

    let save_payload = ipc::scalar_save_payload(workbook_text, scalar_text);
    let save = ipc::send_round_request(
        transport,
        "execute_scalar_save",
        "execute-scalar-save",
        helper_identity,
        pipe_name,
        &save_payload,
    )?;
    ipc::require_accepted_phase(&save, "saved")?;
    let post_digest = read_stable_workbook_file_sha256(
        Path::new(workbook_text),
        MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT,
    )?;
    ipc::validate_save_receipt(&save, workbook_text, pre_digest, &post_digest)?;
    if post_digest == pre_digest {
        return Err(acceptance_error(
            "real save unexpectedly left the workbook file digest unchanged",
        ));
    }
    Ok((excel_identity, post_digest, save))
}

fn perform_heartbeat_rollback_shutdown(
    transport: &mut assistant_ipc::NamedPipeTransport,
    pipe_name: &str,
    helper_identity: &helper_process::ProcessIdentity,
) -> PlatformResult<()> {
    let heartbeat = ipc::send_round_request(
        transport,
        "heartbeat",
        "heartbeat-after-save",
        helper_identity,
        pipe_name,
        r#"{"operation":"heartbeat"}"#,
    )?;
    ipc::require_accepted_phase(&heartbeat, "saved")?;
    if heartbeat.payload.as_value().get("save_receipt").is_some() {
        return Err(acceptance_error(
            "heartbeat response must not expose the saved receipt",
        ));
    }
    let rollback = ipc::send_round_request(
        transport,
        "rollback",
        "rollback",
        helper_identity,
        pipe_name,
        r#"{"operation":"rollback"}"#,
    )?;
    ipc::require_accepted_phase(&rollback, "closing")?;
    let shutdown = ipc::send_round_request(
        transport,
        "shutdown",
        "shutdown",
        helper_identity,
        pipe_name,
        r#"{"operation":"shutdown"}"#,
    )?;
    ipc::require_accepted_phase(&shutdown, "terminal")
}

fn verify_restored_round(
    configuration: &AcceptanceConfiguration,
    paths: &RoundPaths,
    post_digest: &str,
) -> PlatformResult<()> {
    let restored_bytes = fs::read(&paths.workbook).map_err(|error| {
        acceptance_io_error("read restored acceptance workbook", &paths.workbook, &error)
    })?;
    if restored_bytes != configuration.source_bytes {
        return Err(acceptance_error(
            "rollback did not restore the exact original workbook bytes",
        ));
    }
    let restored_digest =
        read_stable_workbook_file_sha256(&paths.workbook, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT)?;
    if restored_digest != configuration.source_digest {
        return Err(acceptance_error(format!(
            "restored digest {restored_digest} differs from source digest {}",
            configuration.source_digest
        )));
    }
    if post_digest == restored_digest.as_str() {
        return Err(acceptance_error(
            "save and rollback digests unexpectedly remained identical",
        ));
    }
    let source_after = fs::read(&configuration.source_workbook).map_err(|error| {
        acceptance_io_error(
            "read acceptance source after round",
            &configuration.source_workbook,
            &error,
        )
    })?;
    if source_after != configuration.source_bytes {
        return Err(acceptance_error(
            "acceptance source workbook was modified during the round",
        ));
    }
    let remaining_shadows = directory_entry_count(&paths.shadow_root, "acceptance shadow root")?;
    if remaining_shadows != 0 {
        return Err(acceptance_error(format!(
            "rollback left {remaining_shadows} shadow entries behind"
        )));
    }
    Ok(())
}

fn verify_journal_phases(
    journal_root: &Path,
    helper_identity: &helper_process::ProcessIdentity,
    pipe_name: &str,
    excel_identity: &helper_process::ProcessIdentity,
    workbook_text: &str,
    save_response: &assistant_ipc::LocalControlResponse,
) -> PlatformResult<()> {
    let expectation = journal::JournalExpectation {
        helper_identity,
        pipe_name,
        excel_identity,
        workbook_text,
        save_response,
    };
    let mut phases = BTreeSet::new();
    let mut count = 0_usize;
    let entries = fs::read_dir(journal_root).map_err(|error| {
        acceptance_io_error("read acceptance journal root", journal_root, &error)
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            acceptance_io_error("read acceptance journal entry", journal_root, &error)
        })?;
        let path = entry.path();
        let content = fs::read_to_string(&path)
            .map_err(|error| acceptance_io_error("read acceptance journal", &path, &error))?;
        phases.insert(journal::validate_journal_document(&content, &expectation)?);
        count += 1;
    }
    if count != 6 || phases.len() != 6 {
        return Err(acceptance_error(format!(
            "expected six unique phase journals, found {count} entries and {} phases",
            phases.len()
        )));
    }
    for phase in [
        "starting", "open", "writing", "saved", "closing", "terminal",
    ] {
        if !phases.contains(phase) {
            return Err(acceptance_error(format!(
                "acceptance journal is missing phase {phase}"
            )));
        }
    }
    Ok(())
}

fn directory_entry_count(root: &Path, context: &str) -> PlatformResult<usize> {
    let entries = fs::read_dir(root)
        .map_err(|error| acceptance_io_error("read acceptance directory", root, &error))?;
    let mut count = 0_usize;
    for entry in entries {
        entry.map_err(|error| acceptance_io_error(context, root, &error))?;
        count += 1;
    }
    Ok(count)
}

fn append_round_log(evidence_root: &Path, line: &str) -> PlatformResult<()> {
    let log_path = evidence_root.join("acceptance.log");
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|error| acceptance_io_error("open acceptance log", &log_path, &error))?;
    writeln!(file, "{line}")
        .map_err(|error| acceptance_io_error("write acceptance log", &log_path, &error))?;
    file.sync_all()
        .map_err(|error| acceptance_io_error("sync acceptance log", &log_path, &error))?;
    Ok(())
}

fn acceptance_error(message: impl Into<String>) -> PlatformError {
    helper_process::acceptance_error(message)
}

fn acceptance_io_error(context: &str, path: &Path, error: &std::io::Error) -> PlatformError {
    acceptance_error(format!("{context} failed for {}: {error}", path.display()))
}

#[test]
fn test_save_helper_acceptance_payloads_are_exact_and_bounded() -> PlatformResult<()> {
    let workbook = r"C:\work\book.xlsx";
    if ipc::workbook_path_payload("start_session", workbook)
        != r#"{"operation":"start_session","workbook_path":"C:\\work\\book.xlsx"}"#
    {
        return Err(acceptance_error("start_session payload shape drifted"));
    }
    if ipc::workbook_path_payload("open_writable", workbook)
        != r#"{"operation":"open_writable","workbook_path":"C:\\work\\book.xlsx"}"#
    {
        return Err(acceptance_error("open_writable payload shape drifted"));
    }
    let payload = ipc::scalar_save_payload(workbook, "TASK-468");
    let expected = r#"{"operation":"execute_scalar_save","workbook_path":"C:\\work\\book.xlsx","selector":{"kind":"a1","worksheet":{"kind":"ordinal","value":1},"start_row":1,"start_column":1,"end_row":1,"end_column":1},"scalar":{"kind":"text","value":"TASK-468"}}"#;
    if payload != expected {
        return Err(acceptance_error("scalar save payload shape drifted"));
    }
    let identity = helper_process::ProcessIdentity {
        process_id: 4242,
        start_time_100ns: 17,
        executable_path: r"C:\Program Files\Assistant\assistant-excel-save-helper.exe".to_owned(),
    };
    let request = ipc::build_control_request(
        "execute_scalar_save",
        "execute-scalar-save",
        &identity,
        "assistant-task468-pipe",
        &payload,
    )
    .map_err(|error| acceptance_error(format!("control request construction failed: {error}")))?;
    let envelope = request
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("control request payload is not an object"))?;
    if envelope
        .get("message_kind")
        .and_then(|value| value.as_str())
        != Some("execute_scalar_save")
        || envelope.get("request_id").and_then(|value| value.as_str())
            != Some("execute-scalar-save")
        || !envelope.contains_key("task_id")
        || !envelope.contains_key("session_id")
    {
        return Err(acceptance_error("control request envelope binding drifted"));
    }
    let inner = envelope
        .get("payload")
        .and_then(|value| value.as_object())
        .ok_or_else(|| acceptance_error("control request nested payload is not an object"))?;
    if inner.get("operation").and_then(|value| value.as_str()) != Some("execute_scalar_save")
        || inner.get("workbook_path").and_then(|value| value.as_str()) != Some(workbook)
    {
        return Err(acceptance_error(
            "control request nested operation or workbook path drifted",
        ));
    }
    Ok(())
}

#[test]
fn test_save_helper_acceptance_configuration_fails_closed() -> PlatformResult<()> {
    let missing_workbook = workbook_path_from_environment(None)
        .err()
        .filter(|error| error.code() == ErrorCode::Fatal)
        .ok_or_else(|| {
            acceptance_error("missing workbook configuration did not fail closed as Fatal")
        })?;
    if missing_workbook.message().is_empty() {
        return Err(acceptance_error(
            "missing workbook configuration omitted its diagnostic",
        ));
    }
    let relative_evidence =
        evidence_base_from_environment(Some(std::ffi::OsString::from(r"relative\evidence")))
            .err()
            .filter(|error| error.code() == ErrorCode::Fatal)
            .ok_or_else(|| {
                acceptance_error("relative evidence configuration did not fail closed as Fatal")
            })?;
    if relative_evidence.message().is_empty() {
        return Err(acceptance_error(
            "relative evidence configuration omitted its diagnostic",
        ));
    }
    let unc_evidence =
        evidence_base_from_environment(Some(OsString::from(r"\\server\share\evidence")))
            .err()
            .filter(|error| error.code() == ErrorCode::Fatal)
            .ok_or_else(|| {
                acceptance_error("UNC evidence configuration did not fail closed as Fatal")
            })?;
    if unc_evidence.message().is_empty() {
        return Err(acceptance_error(
            "UNC evidence configuration omitted its diagnostic",
        ));
    }
    Ok(())
}

const FIXTURE_WORKBOOK: &str = r"C:\work\book.xlsx";

struct SavedResponseFixture {
    response: assistant_ipc::LocalControlResponse,
    wire_json: String,
    receipt_json: String,
    pre_digest: String,
    post_digest: String,
}

fn parse_control_response(wire_json: &str) -> PlatformResult<assistant_ipc::LocalControlResponse> {
    let message = assistant_ipc::WireMessage::from_json(wire_json.as_bytes())
        .map_err(|error| acceptance_error(format!("parse fixture control response: {error}")))?;
    let assistant_ipc::WireMessage::LocalControlResponse(response) = message else {
        return Err(acceptance_error(
            "fixture control response decoded to the wrong message kind",
        ));
    };
    Ok(response)
}

fn saved_response_fixture() -> PlatformResult<SavedResponseFixture> {
    let pre_digest = format!("sha256:{}", "a".repeat(64));
    let post_digest = format!("sha256:{}", "b".repeat(64));
    let receipt_json = format!(
        r#"{{"receipt_id":"execute-scalar-save","workbook_path":"C:\\work\\book.xlsx","resolved_range":{{"kind":"a1","worksheet":{{"kind":"ordinal","value":1}},"a1_address":"$A$1","rows":1,"columns":1,"cell_count":1}},"scalar_kind":"text","scalar_readback_verified":true,"workbook_fingerprint_before":"sha256:{}","workbook_fingerprint_after":"sha256:{}","pre_file_sha256":"{pre_digest}","post_file_sha256":"{post_digest}","shadow_id":"shadow-001","shadow_file_sha256":"{pre_digest}","value2_sha256":"sha256:{}","formula_sha256":"sha256:{}","saved_at_utc":1796890000}}"#,
        "c".repeat(64),
        "d".repeat(64),
        "e".repeat(64),
        "f".repeat(64),
    );
    let wire_json = format!(
        r#"{{"LocalControlResponse":{{"channel":"excel_save_helper_v1","request_id":"execute-scalar-save","payload":{{"operation":"accepted","phase":"saved","control_closed":false,"save_receipt":{receipt_json}}}}}}}"#
    );
    let response = parse_control_response(&wire_json)?;
    Ok(SavedResponseFixture {
        response,
        wire_json,
        receipt_json,
        pre_digest,
        post_digest,
    })
}

#[test]
fn test_save_helper_acceptance_receipt_and_journal_binding_are_exact() -> PlatformResult<()> {
    let fixture = saved_response_fixture()?;
    ipc::validate_save_receipt(
        &fixture.response,
        FIXTURE_WORKBOOK,
        &fixture.pre_digest,
        &fixture.post_digest,
    )?;
    let drifted_range = fixture
        .wire_json
        .replace(r#""cell_count":1"#, r#""cell_count":2"#);
    let drifted_range_response = parse_control_response(&drifted_range)?;
    if ipc::validate_save_receipt(
        &drifted_range_response,
        FIXTURE_WORKBOOK,
        &fixture.pre_digest,
        &fixture.post_digest,
    )
    .is_ok()
    {
        return Err(acceptance_error(
            "save receipt validation accepted a drifted resolved_range",
        ));
    }
    let extra_field = fixture.wire_json.replace(
        r#""saved_at_utc":1796890000"#,
        r#""saved_at_utc":1796890000,"extra":true"#,
    );
    let extra_field_response = parse_control_response(&extra_field)?;
    if ipc::validate_save_receipt(
        &extra_field_response,
        FIXTURE_WORKBOOK,
        &fixture.pre_digest,
        &fixture.post_digest,
    )
    .is_ok()
    {
        return Err(acceptance_error(
            "save receipt validation accepted an extra receipt field",
        ));
    }
    let helper_identity = helper_process::ProcessIdentity {
        process_id: 4242,
        start_time_100ns: 17,
        executable_path: r"C:\Program Files\Assistant\assistant-excel-save-helper.exe".to_owned(),
    };
    let excel_identity = helper_process::ProcessIdentity {
        process_id: 5252,
        start_time_100ns: 19,
        executable_path: r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE".to_owned(),
    };
    let pipe_name = "assistant-task468-pipe";
    let journal = format!(
        r#"{{"schema_version":2,"request_id":"execute-scalar-save","task_id":468,"session_id":468,"helper_identity":{{"process_id":4242,"start_time_100ns":17,"executable_path":"C:\\Program Files\\Assistant\\assistant-excel-save-helper.exe","pipe_nonce":"{pipe_name}"}},"excel_identity":{{"process_id":5252,"start_time_100ns":19,"executable_path":"C:\\Program Files\\Microsoft Office\\root\\Office16\\EXCEL.EXE"}},"workbook_path":"C:\\work\\book.xlsx","phase":"saved","created_at_utc":1796889700,"deadline_utc":1796890000,"result_summary":"accepted","save_receipt":{}}}"#,
        fixture.receipt_json
    );
    let expectation = journal::JournalExpectation {
        helper_identity: &helper_identity,
        pipe_name,
        excel_identity: &excel_identity,
        workbook_text: FIXTURE_WORKBOOK,
        save_response: &fixture.response,
    };
    if journal::validate_journal_document(&journal, &expectation)? != "saved" {
        return Err(acceptance_error(
            "saved journal validation returned another phase",
        ));
    }
    let drifted_journal = journal.replace(
        r#""scalar_readback_verified":true"#,
        r#""scalar_readback_verified":false"#,
    );
    if journal::validate_journal_document(&drifted_journal, &expectation).is_ok() {
        return Err(acceptance_error(
            "journal validation accepted a receipt that differs from the save response",
        ));
    }

    Ok(())
}

#[test]
fn test_save_helper_acceptance_v2_closing_and_terminal_disposition_are_exact() -> PlatformResult<()>
{
    let fixture = saved_response_fixture()?;
    let helper_identity = helper_process::ProcessIdentity {
        process_id: 4242,
        start_time_100ns: 17,
        executable_path: r"C:\Program Files\Assistant\assistant-excel-save-helper.exe".to_owned(),
    };
    let excel_identity = helper_process::ProcessIdentity {
        process_id: 5252,
        start_time_100ns: 19,
        executable_path: r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE".to_owned(),
    };
    let pipe_name = "assistant-task468-pipe";
    let closing = format!(
        r#"{{"schema_version":2,"request_id":"rollback","task_id":468,"session_id":468,"helper_identity":{{"process_id":4242,"start_time_100ns":17,"executable_path":"C:\\Program Files\\Assistant\\assistant-excel-save-helper.exe","pipe_nonce":"{pipe_name}"}},"excel_identity":{{"process_id":5252,"start_time_100ns":19,"executable_path":"C:\\Program Files\\Microsoft Office\\root\\Office16\\EXCEL.EXE"}},"workbook_path":"C:\\work\\book.xlsx","phase":"closing","created_at_utc":1796889700,"deadline_utc":1796890000,"result_summary":"accepted","shadow_disposition":"rolled_back"}}"#
    );
    let expectation = journal::JournalExpectation {
        helper_identity: &helper_identity,
        pipe_name,
        excel_identity: &excel_identity,
        workbook_text: FIXTURE_WORKBOOK,
        save_response: &fixture.response,
    };
    if journal::validate_journal_document(&closing, &expectation)? != "closing" {
        return Err(acceptance_error(
            "closing journal validation returned another phase",
        ));
    }
    let terminal = closing
        .replace(r#""request_id":"rollback""#, r#""request_id":"shutdown""#)
        .replace(r#""phase":"closing""#, r#""phase":"terminal""#);
    if journal::validate_journal_document(&terminal, &expectation)? != "terminal" {
        return Err(acceptance_error(
            "terminal journal validation returned another phase",
        ));
    }
    let missing_disposition = closing.replace(r#","shadow_disposition":"rolled_back""#, "");
    if journal::validate_journal_document(&missing_disposition, &expectation).is_ok() {
        return Err(acceptance_error(
            "closing journal validation accepted a missing disposition",
        ));
    }
    let drifted_disposition = closing.replace(
        r#""shadow_disposition":"rolled_back""#,
        r#""shadow_disposition":"committed""#,
    );
    if journal::validate_journal_document(&drifted_disposition, &expectation).is_ok() {
        return Err(acceptance_error(
            "closing journal validation accepted a drifted disposition",
        ));
    }
    Ok(())
}

#[test]
#[ignore = "TASK-468 human-present real Excel single save/restore acceptance"]
fn test_excel_save_helper_real_scalar_save_rollback_single() -> PlatformResult<()> {
    run_real_acceptance(1)
}

#[test]
#[ignore = "TASK-468 human-present real Excel 10/10 repeated save/restore acceptance"]
fn test_excel_save_helper_real_scalar_save_rollback_ten_times() -> PlatformResult<()> {
    run_real_acceptance(10)
}
