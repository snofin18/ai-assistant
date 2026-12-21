//! Tests for the private Excel save-helper control envelope and phase journal.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::*;

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "assistant-task424-tests-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path)
            .map_err(|error| journal_io_error("create test journal root", &path, &error))?;
        Ok(Self { path })
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.path).is_err() {
            // Test cleanup remains best effort after assertions complete.
        }
    }
}

fn helper_identity() -> HelperIdentity {
    HelperIdentity {
        process_id: 41,
        start_time_100ns: 4_100,
        executable_path: r"C:\helper\assistant-excel-save-helper.exe".to_owned(),
        pipe_nonce: "nonce-41".to_owned(),
    }
}

fn excel_identity() -> ExcelIdentity {
    ExcelIdentity {
        process_id: 43,
        start_time_100ns: 4_300,
        executable_path: r"C:\Office\EXCEL.EXE".to_owned(),
    }
}

const WORKBOOK_PATH: &str = r"C:\work\book.xlsx";

fn envelope(kind: MessageKind, request_id: &str) -> ControlEnvelope {
    ControlEnvelope {
        schema_version: CONTROL_SCHEMA_VERSION,
        message_kind: kind,
        request_id: request_id.to_owned(),
        task_id: 7,
        session_id: 9,
        request_deadline_utc: 2_000,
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

fn execute_scalar_save_envelope(request_id: &str) -> ControlEnvelope {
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
                    ("start_row", unsigned(1)),
                    ("start_column", unsigned(1)),
                    ("end_row", unsigned(1)),
                    ("end_column", unsigned(1)),
                ]),
            ),
            (
                "scalar",
                object([("kind", string("text")), ("value", string("TASK-454"))]),
            ),
        ]),
        ..envelope(MessageKind::ExecuteScalarSave, request_id)
    }
}

#[derive(Default)]
struct FakeOpenState {
    opened_paths: Vec<PathBuf>,
    cleanup_calls: usize,
}

struct FakeWritableOpen {
    state: Arc<Mutex<FakeOpenState>>,
    fail: bool,
    cleanup_fails: bool,
    cleanup_incident: bool,
}

impl WritableWorkbookOpen for FakeWritableOpen {
    fn open_writable(&mut self, workbook_path: &Path) -> PlatformResult<ExcelIdentity> {
        self.state
            .lock()
            .map_err(|_| control_invalid("fake writable-open state is poisoned"))?
            .opened_paths
            .push(workbook_path.to_path_buf());
        if self.fail {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "injected writable-open failure",
            ));
        }
        Ok(excel_identity())
    }

    fn cleanup_open(&mut self) -> PlatformResult<()> {
        self.state
            .lock()
            .map_err(|_| control_invalid("fake writable-open state is poisoned"))?
            .cleanup_calls += 1;
        if self.cleanup_fails {
            self.cleanup_incident = true;
            Err(PlatformError::new(
                ErrorCode::Fatal,
                "injected writable-open cleanup failure",
            ))
        } else {
            Ok(())
        }
    }

    fn take_cleanup_incident(&mut self) -> bool {
        core::mem::take(&mut self.cleanup_incident)
    }
}

#[derive(Default)]
struct FakeScalarSaveState {
    requests: Vec<(String, u32)>,
}

struct FakeScalarSaveExecutor {
    state: Arc<Mutex<FakeScalarSaveState>>,
}

impl FakeScalarSaveExecutor {
    fn success() -> Self {
        Self {
            state: Arc::new(Mutex::new(FakeScalarSaveState::default())),
        }
    }
}

impl ScalarSaveExecutor for FakeScalarSaveExecutor {
    fn execute_scalar_save(
        &mut self,
        request_id: &str,
        request: &ExecuteScalarSavePayload<'_>,
        excel_identity: &ExcelIdentity,
    ) -> PlatformResult<String> {
        self.state
            .lock()
            .map_err(|_| control_invalid("fake scalar-save state is poisoned"))?
            .requests
            .push((request.workbook_path.to_owned(), excel_identity.process_id));
        Ok(super::receipt_test_support::valid_save_receipt_json(
            request_id,
            request.workbook_path,
        ))
    }
}

fn journal_binding<'a>(
    envelope: &'a ControlEnvelope,
    workbook_path: &'a str,
    identity: Option<&'a ExcelIdentity>,
) -> JournalBinding<'a> {
    JournalBinding {
        request_id: &envelope.request_id,
        task_id: envelope.task_id,
        session_id: envelope.session_id,
        helper_identity: &envelope.helper_identity,
        workbook_path,
        excel_identity: identity,
        deadline_utc: envelope.request_deadline_utc,
        save_receipt: None,
        shadow_disposition: None,
    }
}

fn session(root: &Path) -> PlatformResult<ControlSession> {
    session_with_opener(root, false).map(|(session, _)| session)
}

fn session_with_opener(
    root: &Path,
    fail: bool,
) -> PlatformResult<(ControlSession, Arc<Mutex<FakeOpenState>>)> {
    let state = Arc::new(Mutex::new(FakeOpenState::default()));
    ControlSession::new(
        helper_identity(),
        PhaseJournalStore::new(root.to_path_buf())?,
        Box::new(FakeWritableOpen {
            state: Arc::clone(&state),
            fail,
            cleanup_fails: false,
            cleanup_incident: false,
        }),
        Box::new(FakeScalarSaveExecutor::success()),
    )
    .map(|session| (session, state))
}

fn journal_files(root: &Path) -> PlatformResult<Vec<PathBuf>> {
    let mut paths = Vec::new();
    let entries = fs::read_dir(root)
        .map_err(|error| journal_io_error("read test journal root", root, &error))?;
    for entry in entries {
        let entry =
            entry.map_err(|error| journal_io_error("read test journal entry", root, &error))?;
        paths.push(entry.path());
    }
    paths.sort();
    Ok(paths)
}

fn phase_names(root: &Path) -> PlatformResult<BTreeSet<String>> {
    let mut phases = BTreeSet::new();
    for path in journal_files(root)? {
        let content = fs::read(&path)
            .map_err(|error| journal_io_error("read test journal", &path, &error))?;
        let value = parse(&content)?;
        let phase = value
            .get("phase")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| control_invalid("journal phase is missing"))?;
        phases.insert(phase.to_owned());
    }
    Ok(phases)
}

#[test]
fn test_control_envelope_round_trip_and_closed_message_set() -> PlatformResult<()> {
    let kinds = [
        MessageKind::StartSession,
        MessageKind::OpenWritable,
        MessageKind::ExecuteScalarSave,
        MessageKind::Rollback,
        MessageKind::FinalizeSaved,
        MessageKind::Heartbeat,
        MessageKind::Close,
        MessageKind::Shutdown,
    ];
    for kind in kinds {
        let encoded = envelope(kind, kind.as_str()).encode();
        let parsed = ControlEnvelope::parse(encoded.as_bytes(), 100)?;
        assert_eq!(parsed.message_kind, kind);
        assert_eq!(parsed.helper_identity, helper_identity());
    }
    let valid = envelope(MessageKind::Heartbeat, "forbidden").encode();
    for forbidden in [
        "run",
        "exec",
        "shell",
        "powershell",
        "macro",
        "vba",
        "raw_dispatch",
        "invoke_member",
    ] {
        let changed = valid.replace("\"heartbeat\"", &format!("\"{forbidden}\""));
        assert!(matches!(
            ControlEnvelope::parse(changed.as_bytes(), 100),
            Err(error) if error.code() == ErrorCode::PolicyDenied
        ));
    }
    let unknown = valid.replace("\"heartbeat\"", "\"unknown\"");
    assert!(matches!(
        ControlEnvelope::parse(unknown.as_bytes(), 100),
        Err(error) if error.code() == ErrorCode::ToolInvalidArgs
    ));
    Ok(())
}

#[test]
fn test_control_envelope_fields_and_payload_are_exact_and_bounded() -> PlatformResult<()> {
    let mut extra = envelope(MessageKind::Heartbeat, "extra").encode();
    extra.truncate(
        extra
            .rfind('}')
            .ok_or_else(|| control_invalid("missing JSON terminator"))?,
    );
    extra.push_str(",\"unexpected\":1}");
    assert!(ControlEnvelope::parse(extra.as_bytes(), 100).is_err());

    let missing = envelope(MessageKind::Heartbeat, "missing")
        .encode()
        .replace(",\"request_id\":\"missing\"", "");
    assert!(ControlEnvelope::parse(missing.as_bytes(), 100).is_err());

    let invalid_cases = vec![
        ControlEnvelope {
            schema_version: CONTROL_SCHEMA_VERSION + 1,
            ..envelope(MessageKind::Heartbeat, "schema")
        },
        ControlEnvelope {
            task_id: 0,
            ..envelope(MessageKind::Heartbeat, "task")
        },
        ControlEnvelope {
            session_id: 0,
            ..envelope(MessageKind::Heartbeat, "session")
        },
        ControlEnvelope {
            request_id: String::new(),
            ..envelope(MessageKind::Heartbeat, "request")
        },
        ControlEnvelope {
            request_id: "bad!id".to_owned(),
            ..envelope(MessageKind::Heartbeat, "request")
        },
        ControlEnvelope {
            request_deadline_utc: 100,
            ..envelope(MessageKind::Heartbeat, "deadline")
        },
        ControlEnvelope {
            helper_identity: HelperIdentity {
                process_id: 0,
                ..helper_identity()
            },
            ..envelope(MessageKind::Heartbeat, "identity")
        },
        ControlEnvelope {
            helper_identity: HelperIdentity {
                executable_path: "C:\\helper\\bad\0.exe".to_owned(),
                ..helper_identity()
            },
            ..envelope(MessageKind::Heartbeat, "identity-nul")
        },
    ];
    for invalid in invalid_cases {
        assert!(invalid.validate(100).is_err());
    }

    let empty_payload_size = encode(&empty_object()).len();
    let exact_padding = MAX_CONTROL_PAYLOAD_BYTES
        .checked_sub(encode(&object([("blob", string(""))])).len())
        .ok_or_else(|| control_invalid("payload overhead exceeds bound"))?;
    let exact_payload = object([("blob", string("x".repeat(exact_padding)))]);
    assert_eq!(encode(&exact_payload).len(), MAX_CONTROL_PAYLOAD_BYTES);
    let exact = ControlEnvelope {
        payload: exact_payload,
        ..envelope(MessageKind::Heartbeat, "payload-max")
    };
    assert!(exact.validate(100).is_ok());
    let parsed = ControlEnvelope::parse(exact.encode().as_bytes(), 100);
    assert!(parsed.is_ok());

    let oversized = ControlEnvelope {
        payload: object([("blob", string("x".repeat(MAX_CONTROL_PAYLOAD_BYTES)))]),
        ..envelope(MessageKind::Heartbeat, "payload-over")
    };
    assert!(oversized.validate(100).is_err());
    assert!(empty_payload_size < MAX_CONTROL_PAYLOAD_BYTES);
    Ok(())
}

#[test]
fn test_start_session_binds_trusted_identity_and_rejects_drift() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut session = session(&root.path)?;
    let start = start_envelope("start");
    assert_eq!(session.accept(&start, 100)?, Phase::Open);
    assert_eq!(session.accepted_request_ids.len(), 1);

    let drifted_helper = HelperIdentity {
        process_id: 42,
        ..helper_identity()
    };
    let drifted = [
        ControlEnvelope {
            schema_version: CONTROL_SCHEMA_VERSION + 1,
            ..envelope(MessageKind::OpenWritable, "schema")
        },
        ControlEnvelope {
            task_id: 8,
            ..envelope(MessageKind::OpenWritable, "task")
        },
        ControlEnvelope {
            session_id: 10,
            ..envelope(MessageKind::OpenWritable, "session")
        },
        ControlEnvelope {
            helper_identity: drifted_helper,
            ..open_envelope("helper")
        },
        start_envelope("restart"),
        start_envelope("start"),
    ];
    for invalid in drifted {
        assert!(session.accept(&invalid, 100).is_err());
        assert_eq!(session.phase, Phase::Open);
        assert_eq!(session.accepted_request_ids.len(), 1);
    }
    assert_eq!(session.accept(&open_envelope("open"), 100)?, Phase::Writing);
    assert_eq!(session.excel_identity.as_ref(), Some(&excel_identity()));
    Ok(())
}

#[test]
fn test_start_session_rejects_missing_remote_and_nul_paths() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut session = session(&root.path)?;
    let missing_path = ControlEnvelope {
        payload: object([("operation", string("start_session"))]),
        ..start_envelope("missing-path")
    };
    assert!(session.accept(&missing_path, 100).is_err());
    assert_eq!(session.phase, Phase::Starting);
    let remote_path = ControlEnvelope {
        payload: object([
            ("operation", string("start_session")),
            ("workbook_path", string(r"\\server\share\book.xlsx")),
        ]),
        ..start_envelope("remote-path")
    };
    assert!(session.accept(&remote_path, 100).is_err());
    assert_eq!(session.phase, Phase::Starting);
    let nul_path = ControlEnvelope {
        payload: object([
            ("operation", string("start_session")),
            ("workbook_path", string("C:\\work\\bad\0.xlsx")),
        ]),
        ..start_envelope("nul-path")
    };
    assert!(session.accept(&nul_path, 100).is_err());
    assert_eq!(session.phase, Phase::Starting);
    Ok(())
}

#[test]
fn test_payload_path_is_bound_and_host_identity_is_rejected() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let (mut session, open_state) = session_with_opener(&root.path, false)?;

    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    assert_eq!(
        session.accept(&envelope(MessageKind::Heartbeat, "heartbeat"), 100)?,
        Phase::Open
    );
    let missing_open_path = ControlEnvelope {
        payload: object([("operation", string("open_writable"))]),
        ..envelope(MessageKind::OpenWritable, "missing-open-path")
    };
    assert!(session.accept(&missing_open_path, 100).is_err());
    assert_eq!(session.phase, Phase::Open);
    let host_identity = ControlEnvelope {
        payload: object([
            ("operation", string("open_writable")),
            ("workbook_path", string(WORKBOOK_PATH)),
            ("excel_identity", encode_excel_identity(&excel_identity())),
        ]),
        ..envelope(MessageKind::OpenWritable, "host-identity")
    };
    assert!(session.accept(&host_identity, 100).is_err());
    assert_eq!(session.phase, Phase::Open);
    assert!(
        open_state
            .lock()
            .map_err(|_| control_invalid("fake writable-open state is poisoned"))?
            .opened_paths
            .is_empty()
    );

    let drifted_path = ControlEnvelope {
        payload: object([
            ("operation", string("open_writable")),
            ("workbook_path", string(r"C:\work\other.xlsx")),
        ]),
        ..envelope(MessageKind::OpenWritable, "drifted-path")
    };
    assert!(session.accept(&drifted_path, 100).is_err());
    assert_eq!(session.phase, Phase::Open);
    assert!(session.excel_identity.is_none());
    assert!(
        open_state
            .lock()
            .map_err(|_| control_invalid("fake writable-open state is poisoned"))?
            .opened_paths
            .is_empty()
    );

    let open = open_envelope("open");
    assert_eq!(session.accept(&open, 100)?, Phase::Writing);
    assert_eq!(
        session.accepted_excel_identity(&open),
        Some(&excel_identity())
    );
    assert_eq!(
        open_state
            .lock()
            .map_err(|_| control_invalid("fake writable-open state is poisoned"))?
            .opened_paths,
        vec![PathBuf::from(WORKBOOK_PATH)]
    );
    assert_eq!(
        session
            .bound_session
            .as_ref()
            .map(|bound| bound.workbook_path.as_str()),
        Some(WORKBOOK_PATH)
    );
    Ok(())
}

#[test]
fn test_execute_scalar_save_binds_workbook_before_advancing_phase() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut session = session(&root.path)?;
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    assert_eq!(session.accept(&open_envelope("open"), 100)?, Phase::Writing);
    let before = phase_names(&root.path)?;

    let mut drifted = execute_scalar_save_envelope("save-drift");
    let JsonValue::Object(fields) = &mut drifted.payload else {
        return Err(control_invalid(
            "execute_scalar_save fixture is not an object",
        ));
    };
    fields.insert("workbook_path".to_owned(), string(r"C:\work\other.xlsx"));
    let error = session
        .accept(&drifted, 100)
        .err()
        .ok_or_else(|| control_invalid("drifted execute_scalar_save path was accepted"))?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(session.phase, Phase::Writing);
    assert!(session.has_save_attempt());
    assert_eq!(phase_names(&root.path)?, before);

    assert_eq!(
        session.accept(&execute_scalar_save_envelope("save-valid"), 100)?,
        Phase::Saved
    );
    Ok(())
}

#[test]
fn test_phase_journal_uses_ordered_create_new_files_for_pre_save_close() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut session = session(&root.path)?;
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    assert_eq!(session.accept(&open_envelope("open"), 100)?, Phase::Writing);
    assert_eq!(
        session.accept(&envelope(MessageKind::Close, "close"), 100)?,
        Phase::Closing
    );
    assert_eq!(
        session.accept(&envelope(MessageKind::Shutdown, "shutdown"), 100)?,
        Phase::Terminal
    );
    let files = journal_files(&root.path)?;
    assert_eq!(files.len(), 5);
    let phases = phase_names(&root.path)?;
    let expected = ["starting", "open", "writing", "closing", "terminal"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(phases, expected);
    assert!(session.journal.published_count <= MAX_ACTIVE_JOURNALS_PER_SESSION);

    let mut records = Vec::new();
    for path in journal_files(&root.path)? {
        records.push(parse(&fs::read(&path).map_err(|error| {
            journal_io_error("read phase journal for identity check", &path, &error)
        })?)?);
    }
    let starting = records
        .iter()
        .find(|record| record.get("phase").and_then(JsonValue::as_str) == Some("starting"))
        .ok_or_else(|| control_invalid("starting journal is missing"))?;
    let writing = records
        .iter()
        .find(|record| record.get("phase").and_then(JsonValue::as_str) == Some("writing"))
        .ok_or_else(|| control_invalid("writing journal is missing"))?;
    assert!(records.iter().all(|record| {
        record.get("schema_version").and_then(JsonValue::as_u64)
            == Some(u64::from(CONTROL_SCHEMA_VERSION))
    }));
    assert_eq!(
        starting.get("request_id").and_then(JsonValue::as_str),
        Some("start")
    );
    assert_eq!(
        starting.get("workbook_path").and_then(JsonValue::as_str),
        Some(WORKBOOK_PATH)
    );
    let helper_identity = starting
        .get("helper_identity")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| control_invalid("starting journal helper identity is missing"))?;
    assert_eq!(
        helper_identity
            .get("pipe_nonce")
            .and_then(JsonValue::as_str),
        Some("nonce-41")
    );
    assert_eq!(starting.get("excel_identity"), Some(&JsonValue::Null));
    assert_eq!(
        writing.get("excel_identity"),
        Some(&encode_excel_identity(&excel_identity()))
    );
    for phase in ["closing", "terminal"] {
        let record = records
            .iter()
            .find(|record| record.get("phase").and_then(JsonValue::as_str) == Some(phase))
            .ok_or_else(|| control_invalid("close-path journal phase is missing"))?;
        assert_eq!(
            record.get("shadow_disposition").and_then(JsonValue::as_str),
            Some("none")
        );
    }
    Ok(())
}

#[test]
fn test_control_only_shutdown_allows_open_null_identity_without_terminal() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut session = session(&root.path)?;
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    let before = phase_names(&root.path)?;
    assert_eq!(
        session.accept(&envelope(MessageKind::Shutdown, "shutdown"), 100)?,
        Phase::Open
    );
    assert!(session.is_control_closed());
    assert_eq!(session.phase, Phase::Open);
    assert!(session.excel_identity.is_none());
    assert_eq!(phase_names(&root.path)?, before);
    assert!(
        session
            .accept(&envelope(MessageKind::Heartbeat, "after-close"), 100)
            .is_err()
    );
    Ok(())
}

#[test]
fn test_open_writable_attempt_latches_before_payload_validation() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut session = session(&root.path)?;
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    let malformed = ControlEnvelope {
        payload: object([("operation", string("open_writable"))]),
        ..open_envelope("bad-open")
    };
    assert!(session.accept(&malformed, 100).is_err());
    assert!(session.has_open_writable_attempt());
    assert_eq!(session.phase, Phase::Open);
    let before = phase_names(&root.path)?;
    assert!(
        session
            .accept(
                &envelope(MessageKind::Shutdown, "shutdown-after-attempt"),
                100
            )
            .is_err()
    );
    assert!(!session.is_control_closed());
    assert_eq!(session.phase, Phase::Open);
    assert_eq!(phase_names(&root.path)?, before);
    Ok(())
}

#[test]
fn test_writable_open_failure_does_not_publish_writing_or_advance() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let (mut session, open_state) = session_with_opener(&root.path, true)?;
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    let before = phase_names(&root.path)?;
    let error = session
        .accept(&open_envelope("open-failure"), 100)
        .err()
        .ok_or_else(|| control_invalid("injected writable-open failure was accepted"))?;
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert_eq!(session.phase, Phase::Open);
    assert!(session.excel_identity.is_none());
    assert_eq!(phase_names(&root.path)?, before);
    let state = open_state
        .lock()
        .map_err(|_| control_invalid("fake writable-open state is poisoned"))?;
    assert_eq!(state.opened_paths, vec![PathBuf::from(WORKBOOK_PATH)]);
    assert_eq!(state.cleanup_calls, 0);
    Ok(())
}

#[test]
fn test_writing_journal_failure_cleans_up_opened_workbook_without_advancing() -> PlatformResult<()>
{
    let root = TestRoot::new()?;
    let (mut session, open_state) = session_with_opener(&root.path, false)?;
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    fs::remove_dir_all(&root.path)
        .map_err(|error| journal_io_error("remove journal root before open", &root.path, &error))?;

    let error = session
        .accept(&open_envelope("journal-failure"), 100)
        .err()
        .ok_or_else(|| control_invalid("writing journal failure was accepted"))?;
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert_eq!(session.phase, Phase::Open);
    assert!(session.excel_identity.is_none());
    let state = open_state
        .lock()
        .map_err(|_| control_invalid("fake writable-open state is poisoned"))?;
    assert_eq!(state.opened_paths, vec![PathBuf::from(WORKBOOK_PATH)]);
    assert_eq!(state.cleanup_calls, 1);
    Ok(())
}

#[test]
fn test_writing_journal_and_cleanup_failures_mark_cleanup_incident() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let state = Arc::new(Mutex::new(FakeOpenState::default()));
    let mut session = ControlSession::new(
        helper_identity(),
        PhaseJournalStore::new(root.path.clone())?,
        Box::new(FakeWritableOpen {
            state: Arc::clone(&state),
            fail: false,
            cleanup_fails: true,
            cleanup_incident: false,
        }),
        Box::new(FakeScalarSaveExecutor::success()),
    )?;
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    fs::remove_dir_all(&root.path)
        .map_err(|error| journal_io_error("remove journal root before open", &root.path, &error))?;

    let error = session
        .accept(&open_envelope("journal-cleanup-failure"), 100)
        .err()
        .ok_or_else(|| control_invalid("journal cleanup failure was accepted"))?;
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert!(session.take_cleanup_incident());
    assert!(!session.take_cleanup_incident());
    Ok(())
}

#[test]
fn test_opener_internal_cleanup_failure_marks_cleanup_incident() -> PlatformResult<()> {
    struct InternalCleanupFailure {
        cleanup_incident: bool,
    }

    impl WritableWorkbookOpen for InternalCleanupFailure {
        fn open_writable(&mut self, _workbook_path: &Path) -> PlatformResult<ExcelIdentity> {
            self.cleanup_incident = true;
            Err(PlatformError::new(
                ErrorCode::Fatal,
                "open failed after cleanup also failed",
            ))
        }

        fn cleanup_open(&mut self) -> PlatformResult<()> {
            Ok(())
        }

        fn take_cleanup_incident(&mut self) -> bool {
            core::mem::take(&mut self.cleanup_incident)
        }
    }

    let root = TestRoot::new()?;
    let mut session = ControlSession::new(
        helper_identity(),
        PhaseJournalStore::new(root.path.clone())?,
        Box::new(InternalCleanupFailure {
            cleanup_incident: false,
        }),
        Box::new(FakeScalarSaveExecutor::success()),
    )?;
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    assert!(
        session
            .accept(&open_envelope("internal-cleanup-failure"), 100)
            .is_err()
    );
    assert!(session.take_cleanup_incident());
    Ok(())
}

#[test]
fn test_control_only_shutdown_rejects_non_null_excel_identity() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut session = session(&root.path)?;
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    session.excel_identity = Some(excel_identity());
    assert!(
        session
            .accept(
                &envelope(MessageKind::Shutdown, "shutdown-with-identity"),
                100
            )
            .is_err()
    );
    assert!(!session.is_control_closed());
    assert_eq!(session.phase, Phase::Open);
    Ok(())
}

#[test]
fn test_invalid_transition_and_journal_failure_do_not_advance() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut session = session(&root.path)?;
    assert!(
        session
            .accept(&envelope(MessageKind::Shutdown, "skip"), 100)
            .is_err()
    );
    assert_eq!(session.phase, Phase::Starting);
    assert!(session.accepted_request_ids.is_empty());

    fs::remove_dir(&root.path)
        .map_err(|error| journal_io_error("remove test journal root", &root.path, &error))?;
    let failure = session.accept(&start_envelope("start"), 100);
    assert!(matches!(
        failure,
        Err(error) if error.code() == ErrorCode::Fatal
    ));
    assert_eq!(session.phase, Phase::Starting);
    assert!(session.accepted_request_ids.is_empty());
    assert!(session.bound_session.is_none());
    Ok(())
}

#[test]
fn test_phase_journal_limit_is_hard_and_fail_closed() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut journal = PhaseJournalStore::new(root.path.clone())?;
    for index in 0..MAX_ACTIVE_JOURNALS_PER_SESSION {
        let id = format!("journal-{index}");
        let request = open_envelope(&id);
        let identity = excel_identity();
        let binding = journal_binding(&request, WORKBOOK_PATH, Some(&identity));
        journal.publish(Phase::Open, &binding, 100)?;
    }
    let overflow_request = open_envelope("overflow");
    let overflow_identity = excel_identity();
    let overflow_binding =
        journal_binding(&overflow_request, WORKBOOK_PATH, Some(&overflow_identity));
    let overflow = journal.publish(Phase::Open, &overflow_binding, 100);
    assert!(matches!(
        overflow,
        Err(error) if error.code() == ErrorCode::Fatal
    ));
    assert_eq!(journal.published_count, MAX_ACTIVE_JOURNALS_PER_SESSION);
    assert_eq!(
        journal_files(&root.path)?.len(),
        MAX_ACTIVE_JOURNALS_PER_SESSION
    );
    Ok(())
}

#[path = "excel_save_helper_control_execution_gate_tests.rs"]
mod execution_gate_tests;
