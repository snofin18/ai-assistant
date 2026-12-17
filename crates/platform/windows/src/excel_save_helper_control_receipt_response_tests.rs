//! Request-bound receipt, journal sharing, and response tests for TASK-461.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::receipt_test_support::valid_save_receipt_json;
use super::*;

static NEXT_RECEIPT_ROOT: AtomicU64 = AtomicU64::new(1);
const WORKBOOK_PATH: &str = r"C:\work\task-461.xlsx";

struct ReceiptTestRoot {
    path: PathBuf,
}

impl ReceiptTestRoot {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_RECEIPT_ROOT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "assistant-task461-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path)
            .map_err(|error| journal_io_error("create task-461 journal root", &path, &error))?;
        Ok(Self { path })
    }
}

impl Drop for ReceiptTestRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.path).is_err() {
            // Test cleanup remains best effort after assertions complete.
        }
    }
}

fn helper_identity() -> HelperIdentity {
    HelperIdentity {
        process_id: 51,
        start_time_100ns: 5_100,
        executable_path: r"C:\helper\assistant-excel-save-helper.exe".to_owned(),
        pipe_nonce: "nonce-51".to_owned(),
    }
}

fn excel_identity() -> ExcelIdentity {
    ExcelIdentity {
        process_id: 53,
        start_time_100ns: 5_300,
        executable_path: r"C:\Office\EXCEL.EXE".to_owned(),
    }
}

fn envelope(kind: MessageKind, request_id: &str) -> ControlEnvelope {
    ControlEnvelope {
        schema_version: CONTROL_SCHEMA_VERSION,
        message_kind: kind,
        request_id: request_id.to_owned(),
        task_id: 61,
        session_id: 62,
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

fn worksheet_name(name: &str) -> JsonValue {
    object([("kind", string("name")), ("value", string(name))])
}

fn worksheet_ordinal(ordinal: u32) -> JsonValue {
    object([
        ("kind", string("ordinal")),
        ("value", unsigned(u64::from(ordinal))),
    ])
}

fn a1_selector(worksheet: JsonValue, start_row: u32, end_row: u32) -> JsonValue {
    object([
        ("kind", string("a1")),
        ("worksheet", worksheet),
        ("start_row", unsigned(u64::from(start_row))),
        ("start_column", unsigned(1)),
        ("end_row", unsigned(u64::from(end_row))),
        ("end_column", unsigned(1)),
    ])
}

fn named_selector(name: &str, scope: JsonValue) -> JsonValue {
    object([
        ("kind", string("named_range")),
        ("name", string(name)),
        ("scope", scope),
    ])
}

fn execute_envelope(request_id: &str, selector: JsonValue) -> ControlEnvelope {
    ControlEnvelope {
        payload: object([
            ("operation", string("execute_scalar_save")),
            ("workbook_path", string(WORKBOOK_PATH)),
            ("selector", selector),
            (
                "scalar",
                object([("kind", string("text")), ("value", string("TASK-461"))]),
            ),
        ]),
        ..envelope(MessageKind::ExecuteScalarSave, request_id)
    }
}

fn a1_execute(request_id: &str) -> ControlEnvelope {
    execute_envelope(request_id, a1_selector(worksheet_name("Sheet1"), 1, 1))
}

fn mutate_receipt(
    receipt: &str,
    mutation: impl FnOnce(&mut BTreeMap<String, JsonValue>) -> PlatformResult<()>,
) -> PlatformResult<String> {
    let mut value = parse(receipt.as_bytes())?;
    let JsonValue::Object(fields) = &mut value else {
        return Err(receipt_test_fatal("receipt fixture is not an object"));
    };
    mutation(fields)?;
    Ok(encode(&value))
}

fn replace_field(receipt: &str, field: &str, value: JsonValue) -> PlatformResult<String> {
    mutate_receipt(receipt, |fields| {
        fields.insert(field.to_owned(), value);
        Ok(())
    })
}

fn replace_range(
    receipt: &str,
    kind: &str,
    worksheet_or_scope: (JsonValue, Option<&str>),
    address: &str,
    rows: u64,
    columns: u64,
) -> PlatformResult<String> {
    mutate_receipt(receipt, |fields| {
        let range = match kind {
            "a1" => object([
                ("kind", string("a1")),
                ("worksheet", worksheet_or_scope.0),
                ("a1_address", string(address)),
                ("rows", unsigned(rows)),
                ("columns", unsigned(columns)),
                ("cell_count", unsigned(rows * columns)),
            ]),
            "named_range" => object([
                ("kind", string("named_range")),
                ("name", string(worksheet_or_scope.1.unwrap_or_default())),
                ("scope", worksheet_or_scope.0),
                ("a1_address", string(address)),
                ("rows", unsigned(rows)),
                ("columns", unsigned(columns)),
                ("cell_count", unsigned(rows * columns)),
            ]),
            _ => return Err(receipt_test_fatal("unknown test range kind")),
        };
        fields.insert("resolved_range".to_owned(), range);
        Ok(())
    })
}

struct ReceiptWritableOpen;

impl WritableWorkbookOpen for ReceiptWritableOpen {
    fn open_writable(&mut self, _workbook_path: &Path) -> PlatformResult<ExcelIdentity> {
        Ok(excel_identity())
    }

    // STUB(TASK-461): test opener owns no OS handle, so cleanup has no effect.
    fn cleanup_open(&mut self) -> PlatformResult<()> {
        Ok(())
    }
}

struct FixedReceiptExecutor {
    receipt: String,
    calls: Arc<Mutex<Vec<String>>>,
}

impl ScalarSaveExecutor for FixedReceiptExecutor {
    fn execute_scalar_save(
        &mut self,
        request_id: &str,
        _request: &ExecuteScalarSavePayload<'_>,
        _excel_identity: &ExcelIdentity,
    ) -> PlatformResult<String> {
        self.calls
            .lock()
            .map_err(|_| receipt_test_fatal("receipt executor calls lock was poisoned"))?
            .push(request_id.to_owned());
        Ok(self.receipt.clone())
    }
}

fn session_with_receipt(
    root: &Path,
    receipt: String,
) -> PlatformResult<(ControlSession, Arc<Mutex<Vec<String>>>)> {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let session = ControlSession::new(
        helper_identity(),
        PhaseJournalStore::new(root.to_path_buf())?,
        Box::new(ReceiptWritableOpen),
        Box::new(FixedReceiptExecutor {
            receipt,
            calls: Arc::clone(&calls),
        }),
    )?;
    Ok((session, calls))
}

fn prepare_writing(session: &mut ControlSession) -> PlatformResult<()> {
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    assert_eq!(session.accept(&open_envelope("open"), 100)?, Phase::Writing);
    Ok(())
}

fn journal_records(root: &Path) -> PlatformResult<Vec<JsonValue>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(root)
        .map_err(|error| journal_io_error("read task-461 journal root", root, &error))?
    {
        let entry =
            entry.map_err(|error| journal_io_error("read task-461 journal entry", root, &error))?;
        paths.push(entry.path());
    }
    paths.sort();
    let mut records = Vec::new();
    for path in paths {
        let bytes = fs::read(&path)
            .map_err(|error| journal_io_error("read task-461 journal", &path, &error))?;
        records.push(parse(&bytes)?);
    }
    Ok(records)
}

fn saved_journal_receipt(root: &Path) -> PlatformResult<JsonValue> {
    let records = journal_records(root)?;
    let saved = records
        .iter()
        .find(|record| record.get("phase").and_then(JsonValue::as_str) == Some("saved"))
        .ok_or_else(|| receipt_test_fatal("saved journal record is missing"))?;
    let receipt = saved
        .get("save_receipt")
        .ok_or_else(|| receipt_test_fatal("saved journal has no save_receipt"))?
        .clone();
    for record in records
        .iter()
        .filter(|record| record.get("phase").and_then(JsonValue::as_str) != Some("saved"))
    {
        assert!(
            record.get("save_receipt").is_none(),
            "non-saved journal phase must not carry save_receipt"
        );
    }
    Ok(receipt)
}

fn receipt_test_fatal(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::Fatal, message)
}

fn assert_receipt_rejected(
    label: &str,
    request: &ControlEnvelope,
    raw_receipt: String,
) -> PlatformResult<()> {
    let root = ReceiptTestRoot::new()?;
    let (mut session, calls) = session_with_receipt(&root.path, raw_receipt)?;
    prepare_writing(&mut session)?;
    let before = journal_records(&root.path)?.len();
    let error = session
        .accept(request, 100)
        .err()
        .ok_or_else(|| receipt_test_fatal(format!("{label} was accepted")))?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed, "{label}");
    assert_eq!(session.phase, Phase::Writing, "{label}");
    assert_eq!(session.last_save_receipt, None, "{label}");
    assert_eq!(journal_records(&root.path)?.len(), before, "{label}");
    assert_eq!(
        calls
            .lock()
            .map_err(|_| receipt_test_fatal("receipt executor calls lock was poisoned"))?
            .len(),
        1,
        "{label}"
    );
    Ok(())
}

#[test]
fn test_shared_receipt_fixture_passes_a1_text_control_validation() -> PlatformResult<()> {
    let raw = valid_save_receipt_json("task-461-request", r"C:\work\task-461.xlsx");
    let receipt = replace_range(
        &raw,
        "a1",
        (worksheet_name("Sheet1"), None),
        "$A$1:$B$2",
        2,
        2,
    )?;
    let validated = super::validate_encoded_a1_text_2x2_receipt_for_test(
        &receipt,
        "task-461-request",
        r"C:\work\task-461.xlsx",
    )?;
    assert_eq!(validated.receipt_id(), "task-461-request");
    assert_eq!(validated.workbook_path(), r"C:\work\task-461.xlsx");
    assert!(matches!(
        validated.resolved_range(),
        ValidatedSaveRange::A1 { a1_address, .. } if a1_address == "$A$1:$B$2"
    ));
    assert_eq!(
        super::journal::encode_validated_save_receipt(&validated),
        parse(receipt.as_bytes())?
    );
    Ok(())
}

#[test]
fn test_saved_journal_and_accepted_response_clone_same_receipt() -> PlatformResult<()> {
    let root = ReceiptTestRoot::new()?;
    let request_id = "task-461-save";
    let raw_receipt = valid_save_receipt_json(request_id, WORKBOOK_PATH);
    let expected_receipt = parse(raw_receipt.as_bytes())?;
    let (mut session, calls) = session_with_receipt(&root.path, raw_receipt)?;
    prepare_writing(&mut session)?;
    let execute = a1_execute(request_id);
    assert_eq!(session.accept(&execute, 100)?, Phase::Saved);
    assert_eq!(
        calls
            .lock()
            .map_err(|_| receipt_test_fatal("receipt executor calls lock was poisoned"))?
            .as_slice(),
        &[request_id.to_owned()]
    );

    let journal_receipt = saved_journal_receipt(&root.path)?;
    assert_eq!(journal_receipt, expected_receipt);
    let stored_receipt = session
        .last_save_receipt
        .as_ref()
        .ok_or_else(|| receipt_test_fatal("session has no stored save receipt"))?;
    assert_eq!(
        super::journal::encode_validated_save_receipt(stored_receipt),
        journal_receipt
    );
    let response = accepted_response(&session, &execute);
    assert_eq!(response.operation, "accepted");
    assert_eq!(response.phase, "saved");
    assert!(!response.control_closed);
    assert!(response.excel_identity.is_none());
    let response_receipt = response
        .save_receipt
        .ok_or_else(|| receipt_test_fatal("accepted response has no save receipt"))?;
    assert_eq!(response_receipt, stored_receipt);
    assert_eq!(
        super::journal::encode_validated_save_receipt(response_receipt),
        journal_receipt,
        "response and saved journal must render the same validated receipt"
    );
    Ok(())
}

#[test]
fn test_receipt_validation_and_response_cover_named_and_ordinal_ranges() -> PlatformResult<()> {
    let request_id = "task-461-variant";
    let valid = valid_save_receipt_json(request_id, WORKBOOK_PATH);
    let named_valid = replace_range(
        &valid,
        "named_range",
        (
            object([("kind", string("worksheet")), ("value", string("Sheet2"))]),
            Some("SalesRange"),
        ),
        "$A$1:$B$2",
        2,
        2,
    )?;
    let ordinal_valid = replace_range(&valid, "a1", (worksheet_ordinal(2), None), "$A$1", 1, 1)?;
    let cases = [
        (
            a1_selector(worksheet_ordinal(2), 1, 1),
            ordinal_valid,
            "ordinal",
        ),
        (
            named_selector(
                "SalesRange",
                object([("kind", string("worksheet")), ("value", string("Sheet2"))]),
            ),
            named_valid,
            "named",
        ),
    ];
    for (selector, raw_receipt, label) in cases {
        let root = ReceiptTestRoot::new()?;
        let expected = parse(raw_receipt.as_bytes())?;
        let (mut session, _calls) = session_with_receipt(&root.path, raw_receipt)?;
        prepare_writing(&mut session)?;
        let execute = execute_envelope(request_id, selector);
        assert_eq!(session.accept(&execute, 100)?, Phase::Saved, "{label}");
        let journal_receipt = saved_journal_receipt(&root.path)?;
        assert_eq!(journal_receipt, expected, "{label}");
        let response = accepted_response(&session, &execute);
        let response_receipt = response
            .save_receipt
            .ok_or_else(|| receipt_test_fatal("accepted response has no save receipt"))?;
        assert_eq!(
            super::journal::encode_validated_save_receipt(response_receipt),
            journal_receipt,
            "{label}"
        );
    }
    Ok(())
}

#[test]
fn test_after_saved_receipt_is_cleared_and_not_leaked_to_later_responses() -> PlatformResult<()> {
    for kind in [MessageKind::Heartbeat, MessageKind::Close] {
        let root = ReceiptTestRoot::new()?;
        let request_id = "task-461-save";
        let (mut session, _calls) = session_with_receipt(
            &root.path,
            valid_save_receipt_json(request_id, WORKBOOK_PATH),
        )?;
        prepare_writing(&mut session)?;
        let execute = a1_execute(request_id);
        assert_eq!(session.accept(&execute, 100)?, Phase::Saved);
        let before = journal_records(&root.path)?.len();
        let later = envelope(kind, "after-saved");
        let expected_phase = if kind == MessageKind::Heartbeat {
            Phase::Saved
        } else {
            Phase::Closing
        };
        assert_eq!(session.accept(&later, 100)?, expected_phase);
        assert_eq!(session.last_save_receipt, None);
        let records = journal_records(&root.path)?;
        assert_eq!(
            records.len(),
            before + usize::from(kind != MessageKind::Heartbeat)
        );
        for record in records.iter().skip(before) {
            assert!(record.get("save_receipt").is_none());
        }
        let response = accepted_response(&session, &later);
        assert!(response.save_receipt.is_none());
        assert_eq!(response.operation, "accepted");
        assert!(!response.control_closed);
    }
    Ok(())
}

#[test]
fn test_unwired_rollback_is_rejected_without_advancing_phase_or_journal() -> PlatformResult<()> {
    let root = ReceiptTestRoot::new()?;
    let request_id = "task-464-save";
    let (mut session, _calls) = session_with_receipt(
        &root.path,
        valid_save_receipt_json(request_id, WORKBOOK_PATH),
    )?;
    prepare_writing(&mut session)?;
    assert_eq!(session.accept(&a1_execute(request_id), 100)?, Phase::Saved);
    let before = journal_records(&root.path)?.len();
    let error = session
        .accept(&envelope(MessageKind::Rollback, "rollback"), 100)
        .err()
        .ok_or_else(|| receipt_test_fatal("unwired rollback was accepted"))?;
    assert_eq!(error.code(), ErrorCode::CapabilityMissing);
    assert_eq!(session.phase, Phase::Saved);
    assert_eq!(journal_records(&root.path)?.len(), before);
    Ok(())
}

#[test]
fn test_other_and_control_closed_responses_omit_save_receipt() -> PlatformResult<()> {
    let root = ReceiptTestRoot::new()?;
    let (mut session, _calls) = session_with_receipt(
        &root.path,
        valid_save_receipt_json("task-461-save", WORKBOOK_PATH),
    )?;
    let start = start_envelope("start");
    assert_eq!(session.accept(&start, 100)?, Phase::Open);
    let start_response = accepted_response(&session, &start);
    assert_eq!(start_response.operation, "accepted");
    assert_eq!(start_response.phase, "open");
    assert!(!start_response.control_closed);
    assert!(start_response.excel_identity.is_none());
    assert!(start_response.save_receipt.is_none());

    let open = open_envelope("open");
    assert_eq!(session.accept(&open, 100)?, Phase::Writing);
    let open_response = accepted_response(&session, &open);
    assert_eq!(open_response.operation, "accepted");
    assert_eq!(open_response.phase, "writing");
    assert!(!open_response.control_closed);
    assert!(open_response.save_receipt.is_none());
    assert_eq!(
        open_response
            .excel_identity
            .map(|identity| identity.process_id),
        Some(53)
    );

    let shutdown_root = ReceiptTestRoot::new()?;
    let (mut shutdown_session, _shutdown_calls) = session_with_receipt(
        &shutdown_root.path,
        valid_save_receipt_json("task-461-save", WORKBOOK_PATH),
    )?;
    assert_eq!(
        shutdown_session.accept(&start_envelope("start"), 100)?,
        Phase::Open
    );
    let shutdown = envelope(MessageKind::Shutdown, "shutdown");
    assert_eq!(shutdown_session.accept(&shutdown, 100)?, Phase::Open);
    let shutdown_response = accepted_response(&shutdown_session, &shutdown);
    assert_eq!(shutdown_response.operation, "control_closed");
    assert_eq!(shutdown_response.phase, "open");
    assert!(shutdown_response.control_closed);
    assert!(shutdown_response.excel_identity.is_none());
    assert!(shutdown_response.save_receipt.is_none());
    Ok(())
}
#[path = "excel_save_helper_control_receipt_response_validation_tests.rs"]
mod validation_tests;
