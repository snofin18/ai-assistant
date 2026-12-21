//! Tests for v2 `finalize_saved`, shadow disposition, and save-attempt transitions.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::receipt_test_support::valid_save_receipt_json;
use super::rollback_runtime::validated_save_receipt_for_test;
use super::*;

static NEXT_FINALIZE_ROOT: AtomicU64 = AtomicU64::new(1);
const WORKBOOK_PATH: &str = r"C:\work\book.xlsx";

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_FINALIZE_ROOT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "assistant-task473-finalize-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("create finalize test root failed: {error}"),
            )
        })?;
        Ok(Self { path })
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.path).is_err() {
            // Best-effort cleanup after the assertion result is fixed.
        }
    }
}

fn helper_identity() -> HelperIdentity {
    HelperIdentity {
        process_id: 47_301,
        start_time_100ns: 473_010,
        executable_path: r"C:\helper\assistant-excel-save-helper.exe".to_owned(),
        pipe_nonce: "nonce-473".to_owned(),
    }
}

fn excel_identity() -> ExcelIdentity {
    ExcelIdentity {
        process_id: 47_302,
        start_time_100ns: 473_020,
        executable_path: r"C:\Office\EXCEL.EXE".to_owned(),
    }
}

fn envelope(kind: MessageKind, request_id: &str) -> ControlEnvelope {
    ControlEnvelope {
        schema_version: CONTROL_SCHEMA_VERSION,
        message_kind: kind,
        request_id: request_id.to_owned(),
        task_id: 473,
        session_id: 1,
        request_deadline_utc: u64::MAX / 2,
        helper_identity: helper_identity(),
        payload: object([("operation", string(kind.as_str()))]),
    }
}

fn start_envelope(request_id: &str) -> ControlEnvelope {
    ControlEnvelope {
        payload: object([
            ("operation", string("start_session")),
            ("workbook_path", string(WORKBOOK_PATH)),
        ]),
        ..envelope(MessageKind::StartSession, request_id)
    }
}

fn open_envelope(request_id: &str) -> ControlEnvelope {
    ControlEnvelope {
        payload: object([
            ("operation", string("open_writable")),
            ("workbook_path", string(WORKBOOK_PATH)),
        ]),
        ..envelope(MessageKind::OpenWritable, request_id)
    }
}

fn save_envelope(request_id: &str) -> ControlEnvelope {
    ControlEnvelope {
        payload: object([
            ("operation", string("execute_scalar_save")),
            ("workbook_path", string(WORKBOOK_PATH)),
            (
                "selector",
                object([
                    ("kind", string("a1")),
                    (
                        "worksheet",
                        object([("kind", string("name")), ("value", string("Sheet1"))]),
                    ),
                    ("start_row", uint(1)),
                    ("start_column", uint(1)),
                    ("end_row", uint(1)),
                    ("end_column", uint(1)),
                ]),
            ),
            (
                "scalar",
                object([("kind", string("text")), ("value", string("TASK-473"))]),
            ),
        ]),
        ..envelope(MessageKind::ExecuteScalarSave, request_id)
    }
}

fn finalize_envelope(request_id: &str) -> ControlEnvelope {
    ControlEnvelope {
        payload: object([
            ("operation", string("finalize_saved")),
            ("workbook_path", string(WORKBOOK_PATH)),
        ]),
        ..envelope(MessageKind::FinalizeSaved, request_id)
    }
}

fn uint(value: u64) -> JsonValue {
    unsigned(value)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FinalizeCall {
    excel_process_id: u32,
    receipt_id: String,
    workbook_path: String,
    shadow_id: String,
}

#[derive(Default)]
struct RuntimeState {
    finalize_calls: Vec<FinalizeCall>,
    cleanup_calls: usize,
    cleanup_incident: bool,
}

struct FinalizeRuntime {
    state: Arc<Mutex<RuntimeState>>,
    fail_finalize: bool,
    mark_incident: bool,
    fail_cleanup: bool,
}

impl FinalizeRuntime {
    fn new(
        fail_finalize: bool,
        mark_incident: bool,
        fail_cleanup: bool,
    ) -> (Self, Arc<Mutex<RuntimeState>>) {
        let state = Arc::new(Mutex::new(RuntimeState::default()));
        (
            Self {
                state: Arc::clone(&state),
                fail_finalize,
                mark_incident,
                fail_cleanup,
            },
            state,
        )
    }

    fn lock_state(&self) -> PlatformResult<std::sync::MutexGuard<'_, RuntimeState>> {
        self.state.lock().map_err(|_| {
            PlatformError::new(ErrorCode::Fatal, "finalize test state lock was poisoned")
        })
    }
}

impl WritableWorkbookOpen for FinalizeRuntime {
    fn open_writable(&mut self, _workbook_path: &Path) -> PlatformResult<ExcelIdentity> {
        Ok(excel_identity())
    }

    fn cleanup_open(&mut self) -> PlatformResult<()> {
        let mut state = self.lock_state()?;
        state.cleanup_calls += 1;
        if self.fail_cleanup {
            state.cleanup_incident = true;
            drop(state);
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "injected finalize cleanup failure",
            ));
        }
        drop(state);
        Ok(())
    }

    fn take_cleanup_incident(&mut self) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return true;
        };
        core::mem::take(&mut state.cleanup_incident)
    }
}

impl ScalarSaveExecutor for FinalizeRuntime {
    fn execute_scalar_save(
        &mut self,
        request_id: &str,
        request: &ExecuteScalarSavePayload<'_>,
        _excel_identity: &ExcelIdentity,
    ) -> PlatformResult<String> {
        Ok(valid_save_receipt_json(request_id, request.workbook_path))
    }
}

impl ExcelSaveHelperRollbackExecutor for FinalizeRuntime {
    fn execute_rollback(
        &mut self,
        _excel_identity: &ExcelIdentity,
        _receipt: &ValidatedSaveReceipt,
    ) -> PlatformResult<()> {
        Ok(())
    }

    fn execute_finalize(
        &mut self,
        excel_identity: &ExcelIdentity,
        receipt: &ValidatedSaveReceipt,
    ) -> PlatformResult<()> {
        let mut state = self.lock_state()?;
        state.finalize_calls.push(FinalizeCall {
            excel_process_id: excel_identity.process_id,
            receipt_id: receipt.receipt_id().to_owned(),
            workbook_path: receipt.workbook_path().to_owned(),
            shadow_id: receipt.shadow_id().to_owned(),
        });
        if self.fail_finalize {
            if self.mark_incident {
                state.cleanup_incident = true;
            }
            drop(state);
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "injected finalize runtime failure",
            ));
        }
        drop(state);
        Ok(())
    }
}

fn session(root: &TestRoot, runtime: FinalizeRuntime) -> PlatformResult<ControlSession> {
    ControlSession::new_with_runtime(
        helper_identity(),
        PhaseJournalStore::new(root.path.clone())?,
        Box::new(runtime),
    )
}

fn prepare_saved(session: &mut ControlSession) -> PlatformResult<()> {
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    assert_eq!(session.accept(&open_envelope("open"), 100)?, Phase::Writing);
    assert_eq!(session.accept(&save_envelope("save"), 100)?, Phase::Saved);
    Ok(())
}

fn journal_records(root: &Path) -> PlatformResult<Vec<JsonValue>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(root).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("read journal root failed: {error}"),
        )
    })? {
        let entry = entry.map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("read journal entry failed: {error}"),
            )
        })?;
        paths.push(entry.path());
    }
    paths.sort();
    let mut records = Vec::new();
    for path in paths {
        let bytes = fs::read(&path).map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("read journal failed for {}: {error}", path.display()),
            )
        })?;
        records.push(parse(&bytes)?);
    }
    Ok(records)
}

fn record_for_phase<'a>(records: &'a [JsonValue], phase: &str) -> PlatformResult<&'a JsonValue> {
    records
        .iter()
        .find(|record| record.get("phase").and_then(JsonValue::as_str) == Some(phase))
        .ok_or_else(|| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("journal phase {phase} is missing"),
            )
        })
}

fn journal_binding<'a>(
    helper_identity: &'a HelperIdentity,
    excel_identity: &'a ExcelIdentity,
    save_receipt: Option<&'a ValidatedSaveReceipt>,
    shadow_disposition: Option<ShadowDisposition>,
) -> JournalBinding<'a> {
    JournalBinding {
        request_id: "request",
        task_id: 473,
        session_id: 1,
        helper_identity,
        workbook_path: WORKBOOK_PATH,
        excel_identity: Some(excel_identity),
        deadline_utc: 1_000,
        save_receipt,
        shadow_disposition,
    }
}

#[test]
fn test_finalize_saved_reaches_terminal_with_committed_disposition() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let (runtime, state) = FinalizeRuntime::new(false, false, false);
    let mut session = session(&root, runtime)?;
    prepare_saved(&mut session)?;
    assert!(session.saved_receipt_for_rollback.is_some());

    let heartbeat = envelope(MessageKind::Heartbeat, "heartbeat");
    assert_eq!(session.accept(&heartbeat, 100)?, Phase::Saved);
    assert!(session.last_save_receipt.is_none());
    assert!(session.saved_receipt_for_rollback.is_some());

    let finalize = finalize_envelope("finalize");
    assert_eq!(session.accept(&finalize, 100)?, Phase::Closing);
    assert!(session.saved_receipt_for_rollback.is_none());
    assert_eq!(
        session.shadow_disposition,
        Some(ShadowDisposition::Committed)
    );
    let finalize_response = accepted_response(&session, &finalize);
    assert_eq!(finalize_response.operation, "accepted");
    assert_eq!(finalize_response.phase, "closing");
    assert!(finalize_response.save_receipt.is_none());

    let records = journal_records(&root.path)?;
    assert!(records.iter().all(|record| {
        record.get("schema_version").and_then(JsonValue::as_u64)
            == Some(u64::from(CONTROL_SCHEMA_VERSION))
    }));
    let saved = record_for_phase(&records, "saved")?;
    assert!(saved.get("save_receipt").is_some());
    assert!(saved.get("shadow_disposition").is_none());
    let closing = record_for_phase(&records, "closing")?;
    assert!(closing.get("save_receipt").is_none());
    assert_eq!(
        closing
            .get("shadow_disposition")
            .and_then(JsonValue::as_str),
        Some("committed")
    );

    let shutdown = envelope(MessageKind::Shutdown, "shutdown");
    assert_eq!(session.accept(&shutdown, 100)?, Phase::Terminal);
    assert!(session.is_terminal());
    let records = journal_records(&root.path)?;
    let terminal = record_for_phase(&records, "terminal")?;
    assert_eq!(
        terminal
            .get("shadow_disposition")
            .and_then(JsonValue::as_str),
        Some("committed")
    );
    let state = state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "finalize test state lock was poisoned")
    })?;
    assert_eq!(state.finalize_calls.len(), 1);
    assert_eq!(state.cleanup_calls, 1);
    let call = state
        .finalize_calls
        .first()
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "finalize call was not recorded"))?;
    assert_eq!(call.excel_process_id, 47_302);
    assert_eq!(call.receipt_id, "save");
    assert_eq!(call.workbook_path, WORKBOOK_PATH);
    assert_eq!(call.shadow_id, "task-461-shadow-id");
    drop(state);
    Ok(())
}

#[test]
fn test_finalize_failure_and_cleanup_failure_preserve_saved_evidence() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let (runtime, state) = FinalizeRuntime::new(true, true, true);
    let mut session = session(&root, runtime)?;
    prepare_saved(&mut session)?;
    let published = session.journal.published_count;

    let error = session
        .accept(&finalize_envelope("finalize-failure"), 100)
        .err()
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "finalize failure was accepted"))?;
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert!(error.message().contains("finalize cleanup also failed"));
    assert_eq!(session.phase, Phase::Saved);
    assert_eq!(session.journal.published_count, published);
    assert!(session.saved_receipt_for_rollback.is_some());
    assert!(session.take_cleanup_incident());
    assert!(!session.take_cleanup_incident());
    let state = state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "finalize test state lock was poisoned")
    })?;
    assert_eq!(state.finalize_calls.len(), 1);
    assert_eq!(state.cleanup_calls, 1);
    Ok(())
}

#[test]
fn test_finalize_journal_failure_preserves_saved_phase_without_terminal_claim() -> PlatformResult<()>
{
    let root = TestRoot::new()?;
    let (runtime, state) = FinalizeRuntime::new(false, false, false);
    let mut session = session(&root, runtime)?;
    prepare_saved(&mut session)?;
    let published = session.journal.published_count;
    session.journal.published_count = MAX_ACTIVE_JOURNALS_PER_SESSION;

    let error = session
        .accept(&finalize_envelope("finalize-journal-failure"), 100)
        .err()
        .ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "finalize journal failure was accepted")
        })?;
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert!(error.message().contains("journal count"));
    assert_eq!(session.phase, Phase::Saved);
    assert_eq!(
        session.journal.published_count,
        MAX_ACTIVE_JOURNALS_PER_SESSION
    );
    assert_eq!(session.journal.published_count, published + 4);
    assert!(session.saved_receipt_for_rollback.is_some());
    let state = state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "finalize test state lock was poisoned")
    })?;
    assert_eq!(state.finalize_calls.len(), 1);
    assert_eq!(state.cleanup_calls, 0);
    Ok(())
}

#[test]
fn test_finalize_without_receipt_and_saved_exit_transitions_fail_before_runtime()
-> PlatformResult<()> {
    let root = TestRoot::new()?;
    let (runtime, state) = FinalizeRuntime::new(false, false, false);
    let mut session = session(&root, runtime)?;
    prepare_saved(&mut session)?;
    let published = session.journal.published_count;

    for invalid in [
        envelope(MessageKind::Close, "close-after-saved"),
        envelope(MessageKind::Shutdown, "shutdown-after-saved"),
    ] {
        let error = session.accept(&invalid, 100).err().ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "invalid Saved exit was accepted")
        })?;
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
        assert_eq!(session.phase, Phase::Saved);
        assert_eq!(session.journal.published_count, published);
        assert!(session.saved_receipt_for_rollback.is_some());
    }

    session.saved_receipt_for_rollback = None;
    let error = session
        .accept(&finalize_envelope("missing-receipt"), 100)
        .err()
        .ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "missing-receipt finalize was accepted")
        })?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(session.phase, Phase::Saved);
    assert_eq!(session.journal.published_count, published);
    let state = state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "finalize test state lock was poisoned")
    })?;
    assert!(state.finalize_calls.is_empty());
    assert_eq!(state.cleanup_calls, 0);
    Ok(())
}

#[test]
fn test_close_requires_pre_save_writing_without_any_save_attempt() -> PlatformResult<()> {
    let close_root = TestRoot::new()?;
    let (runtime, close_state) = FinalizeRuntime::new(false, false, false);
    let mut close_session = session(&close_root, runtime)?;
    assert_eq!(
        close_session.accept(&start_envelope("close-start"), 100)?,
        Phase::Open
    );
    assert_eq!(
        close_session.accept(&open_envelope("close-open"), 100)?,
        Phase::Writing
    );
    assert_eq!(
        close_session.accept(&envelope(MessageKind::Close, "close"), 100)?,
        Phase::Closing
    );
    assert_eq!(
        close_session.shadow_disposition,
        Some(ShadowDisposition::None)
    );
    let records = journal_records(&close_root.path)?;
    assert_eq!(
        record_for_phase(&records, "closing")?
            .get("shadow_disposition")
            .and_then(JsonValue::as_str),
        Some("none")
    );
    assert_eq!(
        close_session.accept(&envelope(MessageKind::Shutdown, "close-shutdown"), 100)?,
        Phase::Terminal
    );
    let state = close_state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "finalize test state lock was poisoned")
    })?;
    assert_eq!(state.cleanup_calls, 1);
    drop(state);

    let latched_root = TestRoot::new()?;
    let (runtime, latched_state) = FinalizeRuntime::new(false, false, false);
    let mut latched = session(&latched_root, runtime)?;
    assert_eq!(
        latched.accept(&start_envelope("latched-start"), 100)?,
        Phase::Open
    );
    assert_eq!(
        latched.accept(&open_envelope("latched-open"), 100)?,
        Phase::Writing
    );
    let mut malformed = save_envelope("malformed-save");
    let JsonValue::Object(fields) = &mut malformed.payload else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "save fixture is not an object",
        ));
    };
    fields.insert("workbook_path".to_owned(), string(r"C:\work\other.xlsx"));
    assert!(latched.accept(&malformed, 100).is_err());
    assert!(latched.has_save_attempt());
    assert_eq!(latched.phase, Phase::Writing);
    let published = latched.journal.published_count;
    let error = latched
        .accept(&envelope(MessageKind::Close, "close-after-attempt"), 100)
        .err()
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "post-attempt close was accepted"))?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(latched.phase, Phase::Writing);
    assert_eq!(latched.journal.published_count, published);
    let state = latched_state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "finalize test state lock was poisoned")
    })?;
    assert!(state.finalize_calls.is_empty());
    assert_eq!(state.cleanup_calls, 0);
    Ok(())
}

#[test]
fn test_v2_journal_requires_receipt_and_disposition_on_exact_phases() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut store = PhaseJournalStore::new(root.path.clone())?;
    let helper = helper_identity();
    let excel = excel_identity();
    let receipt = validated_save_receipt_for_test("save", WORKBOOK_PATH)?;

    let cases = [
        (Phase::Saved, journal_binding(&helper, &excel, None, None)),
        (
            Phase::Saved,
            journal_binding(
                &helper,
                &excel,
                Some(&receipt),
                Some(ShadowDisposition::Committed),
            ),
        ),
        (Phase::Closing, journal_binding(&helper, &excel, None, None)),
        (
            Phase::Closing,
            journal_binding(
                &helper,
                &excel,
                Some(&receipt),
                Some(ShadowDisposition::RolledBack),
            ),
        ),
        (
            Phase::Terminal,
            journal_binding(&helper, &excel, None, None),
        ),
    ];
    for (phase, binding) in cases {
        let error = store.publish(phase, &binding, 100).err().ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "invalid v2 journal was published")
        })?;
        assert_eq!(error.code(), ErrorCode::Fatal);
    }
    assert_eq!(store.published_count, 0);

    let path = store.publish(
        Phase::Closing,
        &journal_binding(&helper, &excel, None, Some(ShadowDisposition::RolledBack)),
        100,
    )?;
    let record = parse(&fs::read(path).map_err(|error| {
        PlatformError::new(ErrorCode::Fatal, format!("read v2 journal failed: {error}"))
    })?)?;
    assert_eq!(
        record.get("schema_version").and_then(JsonValue::as_u64),
        Some(2)
    );
    assert_eq!(
        record.get("shadow_disposition").and_then(JsonValue::as_str),
        Some("rolled_back")
    );
    assert!(record.get("save_receipt").is_none());
    Ok(())
}
