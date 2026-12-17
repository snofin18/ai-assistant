//! Runtime-wiring tests for Excel save-helper rollback and terminal cleanup.

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use assistant_ipc::{
    IpcError, IpcResult, LocalControlChannel, LocalControlPayload, LocalControlRequest,
    LocalControlRequestId, Transport, WireMessage,
};
use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::cdp::{object, string};
use crate::excel_save_helper_server::{HelperOptions, serve_control_loop};

use super::super::receipt_test_support::valid_save_receipt_json;
use super::super::*;
use super::{ExcelSaveHelperRollbackExecutor, validated_save_receipt_for_test};

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);
const WORKBOOK_PATH: &str = r"C:\work\book.xlsx";

macro_rules! scalar_value {
    ($literal:expr) => {{
        LocalControlPayload::new(std::iter::once(("value", $literal)).collect())
            .map_err(|error| {
                PlatformError::new(
                    ErrorCode::Fatal,
                    format!("terminal loop scalar payload was rejected: {error}"),
                )
            })?
            .as_value()
            .get("value")
            .cloned()
            .ok_or_else(|| {
                PlatformError::new(ErrorCode::Fatal, "terminal loop scalar value was missing")
            })?
    }};
}

macro_rules! object_payload {
    ($($key:literal => $value:expr),+ $(,)?) => {{
        let entries = vec![$(($key, $value)),+];
        LocalControlPayload::new(entries.into_iter().collect()).map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("terminal loop object payload was rejected: {error}"),
            )
        })?
    }};
}

macro_rules! object_value {
    ($($key:literal => $value:expr),+ $(,)?) => {{
        object_payload!($($key => $value),+).as_value().clone()
    }};
}

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "assistant-task466-rollback-control-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("create rollback control test root: {error}"),
            )
        })?;
        Ok(Self { path })
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.path).is_err() && !std::thread::panicking() {
            // Best-effort cleanup after the assertion result is fixed.
        }
    }
}

fn helper_identity() -> HelperIdentity {
    HelperIdentity {
        process_id: 46_601,
        start_time_100ns: 466_010,
        executable_path: r"C:\helper\assistant-excel-save-helper.exe".to_owned(),
        pipe_nonce: "nonce-466".to_owned(),
    }
}

fn excel_identity() -> ExcelIdentity {
    ExcelIdentity {
        process_id: 46_602,
        start_time_100ns: 466_020,
        executable_path: r"C:\Office\EXCEL.EXE".to_owned(),
    }
}

fn envelope(kind: MessageKind, request_id: &str) -> ControlEnvelope {
    ControlEnvelope {
        schema_version: CONTROL_SCHEMA_VERSION,
        message_kind: kind,
        request_id: request_id.to_owned(),
        task_id: 466,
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
                    ("start_row", crate::cdp::unsigned(1)),
                    ("start_column", crate::cdp::unsigned(1)),
                    ("end_row", crate::cdp::unsigned(1)),
                    ("end_column", crate::cdp::unsigned(1)),
                ]),
            ),
            (
                "scalar",
                object([("kind", string("text")), ("value", string("TASK-461"))]),
            ),
        ]),
        ..envelope(MessageKind::ExecuteScalarSave, request_id)
    }
}

fn rollback_envelope(request_id: &str) -> ControlEnvelope {
    ControlEnvelope {
        payload: object([("operation", string("rollback"))]),
        ..envelope(MessageKind::Rollback, request_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RollbackCall {
    excel_process_id: u32,
    receipt_id: String,
    shadow_id: String,
    post_file_sha256: String,
    workbook_fingerprint_after: String,
}

#[derive(Default)]
struct RollbackRuntimeState {
    opened_paths: Vec<PathBuf>,
    rollback_calls: Vec<RollbackCall>,
    cleanup_calls: usize,
    cleanup_incident: bool,
}

struct RollbackRuntime {
    state: Arc<Mutex<RollbackRuntimeState>>,
    fail_rollback: bool,
    mark_incident_on_rollback_failure: bool,
    fail_cleanup: bool,
}

impl RollbackRuntime {
    fn new(
        fail_rollback: bool,
        mark_incident_on_rollback_failure: bool,
        fail_cleanup: bool,
    ) -> (Self, Arc<Mutex<RollbackRuntimeState>>) {
        let state = Arc::new(Mutex::new(RollbackRuntimeState::default()));
        (
            Self {
                state: Arc::clone(&state),
                fail_rollback,
                mark_incident_on_rollback_failure,
                fail_cleanup,
            },
            state,
        )
    }

    fn lock_state(&self) -> PlatformResult<std::sync::MutexGuard<'_, RollbackRuntimeState>> {
        self.state.lock().map_err(|_| {
            PlatformError::new(
                ErrorCode::Fatal,
                "fake rollback runtime state lock was poisoned",
            )
        })
    }
}

impl WritableWorkbookOpen for RollbackRuntime {
    fn open_writable(&mut self, workbook_path: &Path) -> PlatformResult<ExcelIdentity> {
        self.lock_state()?
            .opened_paths
            .push(workbook_path.to_path_buf());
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
                "injected rollback runtime cleanup failure",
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

impl ScalarSaveExecutor for RollbackRuntime {
    fn execute_scalar_save(
        &mut self,
        request_id: &str,
        request: &ExecuteScalarSavePayload<'_>,
        _excel_identity: &ExcelIdentity,
    ) -> PlatformResult<String> {
        Ok(valid_save_receipt_json(request_id, request.workbook_path))
    }
}

impl ExcelSaveHelperRollbackExecutor for RollbackRuntime {
    fn execute_rollback(
        &mut self,
        excel_identity: &ExcelIdentity,
        receipt: &ValidatedSaveReceipt,
    ) -> PlatformResult<()> {
        let mut state = self.lock_state()?;
        state.rollback_calls.push(RollbackCall {
            excel_process_id: excel_identity.process_id,
            receipt_id: receipt.receipt_id().to_owned(),
            shadow_id: receipt.shadow_id().to_owned(),
            post_file_sha256: receipt.post_file_sha256().to_owned(),
            workbook_fingerprint_after: receipt.workbook_fingerprint_after().to_owned(),
        });
        if self.fail_rollback {
            if self.mark_incident_on_rollback_failure {
                state.cleanup_incident = true;
            }
            drop(state);
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "injected rollback runtime failure",
            ));
        }
        drop(state);
        Ok(())
    }
}

fn session(root: &TestRoot, runtime: RollbackRuntime) -> PlatformResult<ControlSession> {
    ControlSession::new_with_runtime(
        helper_identity(),
        PhaseJournalStore::new(root.path.clone())?,
        Box::new(runtime),
    )
}

fn prepare_saved(session: &mut ControlSession) -> PlatformResult<()> {
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    assert_eq!(session.accept(&open_envelope("open"), 100)?, Phase::Writing);
    assert_eq!(
        session.accept(&save_envelope("save-request"), 100)?,
        Phase::Saved
    );
    Ok(())
}

#[test]
fn test_rollback_after_heartbeat_uses_saved_receipt_and_reaches_terminal() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let (runtime, state) = RollbackRuntime::new(false, false, false);
    let mut session = session(&root, runtime)?;
    prepare_saved(&mut session)?;
    assert!(session.saved_receipt_for_rollback.is_some());

    let heartbeat = envelope(MessageKind::Heartbeat, "heartbeat");
    assert_eq!(session.accept(&heartbeat, 100)?, Phase::Saved);
    assert!(session.last_save_receipt.is_none());
    assert!(session.saved_receipt_for_rollback.is_some());

    let rollback = rollback_envelope("rollback-request");
    assert_eq!(session.accept(&rollback, 100)?, Phase::Closing);
    assert!(session.saved_receipt_for_rollback.is_none());
    {
        let state = state.lock().map_err(|_| {
            PlatformError::new(ErrorCode::Fatal, "rollback test state lock was poisoned")
        })?;
        assert_eq!(state.rollback_calls.len(), 1);
        let call = state.rollback_calls.first().ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "rollback call was not recorded")
        })?;
        assert_eq!(call.excel_process_id, 46_602);
        assert_eq!(call.receipt_id, "save-request");
        assert_eq!(call.shadow_id, "task-461-shadow-id");
        assert_eq!(call.post_file_sha256, format!("sha256:{}", "d".repeat(64)));
        assert_eq!(
            call.workbook_fingerprint_after,
            format!("sha256:{}", "c".repeat(64))
        );
        drop(state);
    }

    let shutdown = envelope(MessageKind::Shutdown, "shutdown");
    assert_eq!(session.accept(&shutdown, 100)?, Phase::Terminal);
    assert!(session.is_terminal());
    {
        let state = state.lock().map_err(|_| {
            PlatformError::new(ErrorCode::Fatal, "rollback test state lock was poisoned")
        })?;
        assert_eq!(state.cleanup_calls, 1);
    }
    let response = accepted_response(&session, &shutdown);
    assert_eq!(response.operation, "accepted");
    assert_eq!(response.phase, "terminal");
    assert!(response.save_receipt.is_none());
    assert!(!response.control_closed);
    let published = session.journal.published_count;
    assert!(
        session
            .accept(&envelope(MessageKind::Heartbeat, "after-terminal"), 100)
            .is_err()
    );
    assert_eq!(session.journal.published_count, published);
    Ok(())
}

#[test]
fn test_rollback_failure_preserves_saved_phase_journal_receipt_and_incident() -> PlatformResult<()>
{
    let root = TestRoot::new()?;
    let (runtime, state) = RollbackRuntime::new(true, true, false);
    let mut session = session(&root, runtime)?;
    prepare_saved(&mut session)?;
    let published = session.journal.published_count;

    let error = session
        .accept(&rollback_envelope("rollback-failure"), 100)
        .err()
        .ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "rollback runtime failure was accepted")
        })?;
    assert_eq!(error.code(), ErrorCode::TargetUnresponsive);
    assert_eq!(session.phase, Phase::Saved);
    assert_eq!(session.journal.published_count, published);
    assert!(session.saved_receipt_for_rollback.is_some());
    assert!(session.take_cleanup_incident());
    assert!(!session.take_cleanup_incident());
    let state = state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "rollback test state lock was poisoned")
    })?;
    assert_eq!(state.rollback_calls.len(), 1);
    assert_eq!(state.cleanup_calls, 1);
    drop(state);
    Ok(())
}

#[test]
fn test_rollback_failure_cleanup_failure_is_explicit_and_marks_incident() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let (runtime, state) = RollbackRuntime::new(true, false, true);
    let mut session = session(&root, runtime)?;
    prepare_saved(&mut session)?;
    let published = session.journal.published_count;

    let error = session
        .accept(&rollback_envelope("rollback-cleanup-failure"), 100)
        .err()
        .ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "rollback cleanup failure was accepted")
        })?;
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert!(error.message().contains("rollback cleanup also failed"));
    assert_eq!(session.phase, Phase::Saved);
    assert_eq!(session.journal.published_count, published);
    assert!(session.saved_receipt_for_rollback.is_some());
    assert!(session.take_cleanup_incident());
    assert!(!session.take_cleanup_incident());
    let state = state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "rollback test state lock was poisoned")
    })?;
    assert_eq!(state.rollback_calls.len(), 1);
    assert_eq!(state.cleanup_calls, 1);
    drop(state);
    Ok(())
}

#[test]
fn test_rollback_journal_failure_keeps_phase_receipt_and_recorded_rollback() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let (runtime, state) = RollbackRuntime::new(false, false, false);
    let mut session = session(&root, runtime)?;
    prepare_saved(&mut session)?;
    let published = session.journal.published_count;
    fs::remove_dir_all(&root.path).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("remove rollback closing journal root: {error}"),
        )
    })?;

    let error = session
        .accept(&rollback_envelope("rollback-closing-journal-failure"), 100)
        .err()
        .ok_or_else(|| {
            PlatformError::new(
                ErrorCode::Fatal,
                "rollback closing journal failure was accepted",
            )
        })?;
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert_eq!(session.phase, Phase::Saved);
    assert_eq!(session.journal.published_count, published);
    assert!(session.saved_receipt_for_rollback.is_some());
    assert!(!session.take_cleanup_incident());
    let state = state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "rollback test state lock was poisoned")
    })?;
    assert_eq!(state.rollback_calls.len(), 1);
    assert_eq!(state.cleanup_calls, 0);
    drop(state);
    Ok(())
}

#[test]
fn test_rollback_without_saved_receipt_fails_closed_without_journal_advance() -> PlatformResult<()>
{
    let root = TestRoot::new()?;
    let (runtime, state) = RollbackRuntime::new(false, false, false);
    let mut session = session(&root, runtime)?;
    prepare_saved(&mut session)?;
    session.saved_receipt_for_rollback = None;
    let published = session.journal.published_count;

    let error = session
        .accept(&rollback_envelope("rollback-missing-receipt"), 100)
        .err()
        .ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "missing-receipt rollback was accepted")
        })?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(session.phase, Phase::Saved);
    assert_eq!(session.journal.published_count, published);
    let state = state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "rollback test state lock was poisoned")
    })?;
    assert!(state.rollback_calls.is_empty());
    drop(state);
    Ok(())
}

#[test]
fn test_terminal_cleanup_failure_keeps_closing_and_does_not_publish_terminal() -> PlatformResult<()>
{
    let root = TestRoot::new()?;
    let (runtime, state) = RollbackRuntime::new(false, false, true);
    let mut session = session(&root, runtime)?;
    prepare_saved(&mut session)?;
    assert_eq!(
        session.accept(&rollback_envelope("rollback-success"), 100)?,
        Phase::Closing
    );
    let published = session.journal.published_count;

    let error = session
        .accept(
            &envelope(MessageKind::Shutdown, "shutdown-cleanup-failure"),
            100,
        )
        .err()
        .ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "terminal cleanup failure was accepted")
        })?;
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert_eq!(session.phase, Phase::Closing);
    assert_eq!(session.journal.published_count, published);
    assert!(!session.is_terminal());
    assert!(session.take_cleanup_incident());
    let state = state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "rollback test state lock was poisoned")
    })?;
    assert_eq!(state.cleanup_calls, 1);
    drop(state);
    Ok(())
}

#[test]
fn test_validated_save_receipt_for_test_matches_control_fixture() -> PlatformResult<()> {
    let receipt = validated_save_receipt_for_test("task466-fixture", WORKBOOK_PATH)?;
    assert_eq!(receipt.receipt_id(), "task466-fixture");
    assert_eq!(receipt.workbook_path(), WORKBOOK_PATH);
    assert_eq!(receipt.shadow_id(), "task-461-shadow-id");
    Ok(())
}

struct TerminalLoopTransport {
    incoming: VecDeque<WireMessage>,
    sent: Vec<WireMessage>,
    closed: bool,
}

impl TerminalLoopTransport {
    fn new(incoming: Vec<WireMessage>) -> Self {
        Self {
            incoming: incoming.into(),
            sent: Vec::new(),
            closed: false,
        }
    }
}

impl Transport for TerminalLoopTransport {
    fn connect(&mut self, _timeout: Duration) -> IpcResult<()> {
        Ok(())
    }

    fn accept(&mut self, _timeout: Duration) -> IpcResult<()> {
        Ok(())
    }

    fn send(&mut self, message: &WireMessage, _timeout: Duration) -> IpcResult<()> {
        self.sent.push(message.clone());
        Ok(())
    }

    fn recv(&mut self, _timeout: Duration) -> IpcResult<WireMessage> {
        self.incoming
            .pop_front()
            .ok_or_else(|| IpcError::Disconnected {
                message: "terminal loop transport drained".to_owned(),
            })
    }

    fn close(&mut self) -> IpcResult<()> {
        self.closed = true;
        Ok(())
    }

    fn peer_process_id(&self) -> IpcResult<u32> {
        Ok(1)
    }
}

fn local_control_wire(
    request_id: &str,
    message_kind: &str,
    payload: &LocalControlPayload,
    helper_identity: &LocalControlPayload,
) -> PlatformResult<WireMessage> {
    let envelope = object_payload!(
        "schema_version" => scalar_value!(1_u64),
        "message_kind" => scalar_value!(message_kind),
        "request_id" => scalar_value!(request_id),
        "task_id" => scalar_value!(466_u64),
        "session_id" => scalar_value!(1_u64),
        "request_deadline_utc" => scalar_value!(u64::MAX / 2),
        "helper_identity" => helper_identity.as_value().clone(),
        "payload" => payload.as_value().clone(),
    );
    let correlation = LocalControlRequestId::parse(request_id).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("terminal loop request id was rejected: {error}"),
        )
    })?;
    Ok(WireMessage::LocalControlRequest(LocalControlRequest::new(
        LocalControlChannel::ExcelSaveHelperV1,
        correlation,
        envelope,
    )))
}

fn terminal_loop_helper_identity() -> PlatformResult<LocalControlPayload> {
    Ok(object_payload!(
        "process_id" => scalar_value!(46_601_u64),
        "start_time_100ns" => scalar_value!(466_010_u64),
        "executable_path" => scalar_value!(r"C:\helper\assistant-excel-save-helper.exe"),
        "pipe_nonce" => scalar_value!("nonce-466"),
    ))
}

fn terminal_loop_save_payload() -> PlatformResult<LocalControlPayload> {
    let selector = object_value!(
        "kind" => scalar_value!("a1"),
        "worksheet" => object_value!(
            "kind" => scalar_value!("name"),
            "value" => scalar_value!("Sheet1"),
        ),
        "start_row" => scalar_value!(1_u64),
        "start_column" => scalar_value!(1_u64),
        "end_row" => scalar_value!(1_u64),
        "end_column" => scalar_value!(1_u64),
    );
    let scalar = object_value!(
        "kind" => scalar_value!("text"),
        "value" => scalar_value!("TASK-461"),
    );
    Ok(object_payload!(
        "operation" => scalar_value!("execute_scalar_save"),
        "workbook_path" => scalar_value!(WORKBOOK_PATH),
        "selector" => selector,
        "scalar" => scalar,
    ))
}

fn terminal_loop_incoming_messages(
    helper_identity: &LocalControlPayload,
) -> PlatformResult<Vec<WireMessage>> {
    Ok(vec![
        local_control_wire(
            "start",
            "start_session",
            &object_payload!(
                "operation" => scalar_value!("start_session"),
                "workbook_path" => scalar_value!(WORKBOOK_PATH),
            ),
            helper_identity,
        )?,
        local_control_wire(
            "open",
            "open_writable",
            &object_payload!(
                "operation" => scalar_value!("open_writable"),
                "workbook_path" => scalar_value!(WORKBOOK_PATH),
            ),
            helper_identity,
        )?,
        local_control_wire(
            "save-request",
            "execute_scalar_save",
            &terminal_loop_save_payload()?,
            helper_identity,
        )?,
        local_control_wire(
            "rollback-request",
            "rollback",
            &object_payload!("operation" => scalar_value!("rollback")),
            helper_identity,
        )?,
        local_control_wire(
            "shutdown",
            "shutdown",
            &object_payload!("operation" => scalar_value!("shutdown")),
            helper_identity,
        )?,
    ])
}

#[test]
fn test_server_loop_closes_transport_after_rollback_terminal() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let (runtime, state) = RollbackRuntime::new(false, false, false);
    let mut session = session(&root, runtime)?;
    let helper_identity = terminal_loop_helper_identity()?;
    let incoming = terminal_loop_incoming_messages(&helper_identity)?;
    let mut transport = TerminalLoopTransport::new(incoming);
    let options = HelperOptions {
        pipe_name: "task466-terminal-loop".to_owned(),
        token_environment_variable: "TASK466_TOKEN".to_owned(),
        allowed_host_image: r"C:\host\assistant.exe".to_owned(),
        journal_root: root.path.clone(),
        shadow_root: root.path.join("shadows"),
        timeout: Duration::from_millis(100),
    };

    if let Err(error) = serve_control_loop(&mut transport, &options, &mut session) {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            format!("terminal control loop failed: {error:?}"),
        ));
    }
    assert!(transport.closed);
    assert_eq!(transport.sent.len(), 5);
    let Some(WireMessage::LocalControlResponse(response)) = transport.sent.last() else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "terminal control loop sent no local-control response",
        ));
    };
    let fields = response.payload.as_value();
    assert_eq!(
        fields.get("operation").and_then(|value| value.as_str()),
        Some("accepted")
    );
    assert_eq!(
        fields.get("phase").and_then(|value| value.as_str()),
        Some("terminal")
    );
    assert!(fields.get("save_receipt").is_none());
    assert!(session.is_terminal());
    let state = state.lock().map_err(|_| {
        PlatformError::new(ErrorCode::Fatal, "rollback test state lock was poisoned")
    })?;
    assert_eq!(state.rollback_calls.len(), 1);
    assert_eq!(state.cleanup_calls, 1);
    drop(state);
    Ok(())
}
