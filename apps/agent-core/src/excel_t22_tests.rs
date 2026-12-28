//! Unit tests for the private Excel T2.2 writable registry and handlers.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use assistant_platform_api::Fingerprint;
use assistant_protocol::ErrorCode;
use assistant_storage::{BlobId, Clock};
use assistant_undo::{
    Anchor, AnchorId, AnchorKind, ContentDigest, Reversibility, ShadowCopy, ShadowCopyPath, StepId,
    TargetId,
};
use serde_json::{Map, Value, json};

use super::ExcelT22TokenSource;
use super::anchor::ExcelT22AnchorCapture;
use super::files::fingerprint_for_digest;
use super::model::{
    ExcelT22CallContext, ExcelT22Error, ExcelT22HelperPhase, ExcelT22OpenResult,
    ExcelT22ProcessIdentity, ExcelT22Scalar, ExcelT22Selector, ExcelT22ToolResult,
    ExcelT22WorksheetSelector, MAX_RANGE_PAYLOAD_BYTES, scalar_kind_name,
};
use super::receipt::ExcelT22SaveReceipt;
use super::{ExcelT22HelperPort, ExcelT22TaskDisposition, ExcelT22WritableHandlers};

type TestResult = Result<(), Box<dyn Error>>;
static NEXT_WORKBOOK: AtomicU64 = AtomicU64::new(1);
const TEST_NOW_MS: i64 = 1_800_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FakeFlag {
    FailOpen,
    DriftOnOpen,
    FailSave,
    MismatchPreDigest,
    FailRollback,
    FailFinalize,
    DriftAfterFinalize,
    FailClose,
    FailShutdown,
    FailTerminate,
}

struct FakeState {
    phase: Option<ExcelT22HelperPhase>,
    workbook_path: Option<PathBuf>,
    pre_bytes: Option<Vec<u8>>,
    calls: Vec<String>,
    flags: BTreeSet<FakeFlag>,
}

impl FakeState {
    fn has(&self, flag: FakeFlag) -> bool {
        self.flags.contains(&flag)
    }
}

#[derive(Clone)]
struct FakeControl {
    state: Arc<Mutex<FakeState>>,
}

impl FakeControl {
    fn state(&self) -> Result<MutexGuard<'_, FakeState>, ExcelT22Error> {
        self.state
            .lock()
            .map_err(|_| ExcelT22Error::new(ErrorCode::Fatal, "fake helper state is poisoned"))
    }

    fn calls(&self) -> Result<Vec<String>, ExcelT22Error> {
        Ok(self.state()?.calls.clone())
    }

    fn phase(&self) -> Result<Option<ExcelT22HelperPhase>, ExcelT22Error> {
        Ok(self.state()?.phase)
    }
}

struct FakeHelper {
    state: Arc<Mutex<FakeState>>,
}

impl FakeHelper {
    fn new() -> (Self, FakeControl) {
        let state = Arc::new(Mutex::new(FakeState {
            phase: None,
            workbook_path: None,
            pre_bytes: None,
            calls: Vec::new(),
            flags: BTreeSet::new(),
        }));
        (
            Self {
                state: Arc::clone(&state),
            },
            FakeControl { state },
        )
    }
}

struct TestClock {
    now: AtomicI64,
}

impl TestClock {
    fn new() -> Self {
        Self {
            now: AtomicI64::new(TEST_NOW_MS),
        }
    }

    fn advance(&self, milliseconds: i64) {
        self.now.fetch_add(milliseconds, Ordering::SeqCst);
    }
}

impl Clock for TestClock {
    fn now_unix_ms(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }
}

struct SequenceTokens {
    next: AtomicU64,
}

struct FixedTokens;

impl ExcelT22TokenSource for FixedTokens {
    fn next_token(&self) -> Result<String, ExcelT22Error> {
        Ok("excel-t22-fixed-session-token-00000001".to_owned())
    }
}

impl SequenceTokens {
    fn new() -> Self {
        Self {
            next: AtomicU64::new(1),
        }
    }
}

impl ExcelT22TokenSource for SequenceTokens {
    fn next_token(&self) -> Result<String, ExcelT22Error> {
        let sequence = self.next.fetch_add(1, Ordering::Relaxed);
        Ok(format!("excel-t22-session-token-{sequence:016}"))
    }
}

struct TestWorkbook {
    root: PathBuf,
    path: PathBuf,
}

impl TestWorkbook {
    fn new() -> Result<Self, Box<dyn Error>> {
        let base = fs::canonicalize(std::env::temp_dir())?;
        let sequence = NEXT_WORKBOOK.fetch_add(1, Ordering::Relaxed);
        let root = base.join(format!(
            "assistant-task476-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&root)?;
        let path = root.join("book.xlsx");
        fs::write(&path, b"task476-pre-workbook")?;
        let canonical = fs::canonicalize(&path)?;
        let canonical = canonical
            .to_string_lossy()
            .strip_prefix(r"\\?\")
            .map_or_else(|| canonical.clone(), PathBuf::from);
        Ok(Self {
            root,
            path: canonical,
        })
    }

    fn path_text(&self) -> Result<String, Box<dyn Error>> {
        self.path
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| test_error("workbook path is not UTF-8"))
    }
}

impl Drop for TestWorkbook {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.root).is_err() {
            // Best-effort temp cleanup after the test result is fixed.
        }
    }
}

fn test_error(message: &str) -> Box<dyn Error> {
    Box::new(std::io::Error::other(message.to_owned()))
}

fn fake_error(message: &str) -> ExcelT22Error {
    ExcelT22Error::new(ErrorCode::Fatal, message)
}

fn fs_error(context: &str, error: impl std::fmt::Display) -> ExcelT22Error {
    ExcelT22Error::new(ErrorCode::Fatal, format!("{context}: {error}"))
}

fn digest_bytes(bytes: &[u8]) -> Result<ContentDigest, Box<dyn Error>> {
    Ok(ContentDigest::parse(BlobId::of_content(bytes).as_str())?)
}

fn current_digest(path: &Path) -> Result<ContentDigest, Box<dyn Error>> {
    digest_bytes(&fs::read(path)?)
}

fn test_executable_path() -> String {
    if cfg!(windows) {
        r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE".to_owned()
    } else {
        "/usr/local/bin/excel".to_owned()
    }
}

fn test_helper_identity() -> Result<ExcelT22ProcessIdentity, Box<dyn Error>> {
    let path = if cfg!(windows) {
        r"C:\Program Files\assistant\assistant-excel-save-helper.exe"
    } else {
        "/usr/local/bin/assistant-excel-save-helper"
    };
    Ok(ExcelT22ProcessIdentity::new(4101, 1001, path)?)
}

fn test_excel_identity() -> Result<ExcelT22ProcessIdentity, Box<dyn Error>> {
    Ok(ExcelT22ProcessIdentity::new(
        5102,
        2002,
        test_executable_path(),
    )?)
}

fn column_label(mut column: u32) -> String {
    let mut letters = Vec::new();
    while column > 0 {
        let digit = (column - 1) % 26;
        if let Ok(value) = u8::try_from(digit) {
            letters.push(value + b'A');
        }
        column = (column - 1) / 26;
    }
    letters.reverse();
    String::from_utf8_lossy(&letters).into_owned()
}

fn resolved_range_for(selector: &ExcelT22Selector) -> Value {
    match selector {
        ExcelT22Selector::A1 {
            worksheet,
            start_row,
            start_column,
            end_row,
            end_column,
        } => {
            let worksheet = match worksheet {
                ExcelT22WorksheetSelector::Name(name) => {
                    json!({"kind": "name", "value": name})
                }
                ExcelT22WorksheetSelector::Ordinal(ordinal) => {
                    json!({"kind": "ordinal", "value": ordinal})
                }
            };
            let start = format!("${}${start_row}", column_label(*start_column));
            let end = format!("${}${end_row}", column_label(*end_column));
            let address = if start == end {
                start
            } else {
                format!("{start}:{end}")
            };
            let rows = u64::from(end_row - start_row) + 1;
            let columns = u64::from(end_column - start_column) + 1;
            json!({
                "kind": "a1",
                "worksheet": worksheet,
                "a1_address": address,
                "rows": rows,
                "columns": columns,
                "cell_count": rows * columns,
            })
        }
        ExcelT22Selector::NamedRange { name, scope } => {
            let scope = match scope {
                super::model::ExcelT22NamedRangeScope::Workbook => {
                    json!({"kind": "workbook"})
                }
                super::model::ExcelT22NamedRangeScope::Worksheet(value) => {
                    json!({"kind": "worksheet", "value": value})
                }
            };
            json!({
                "kind": "named_range",
                "name": name,
                "scope": scope,
                "a1_address": "$A$1",
                "rows": 1,
                "columns": 1,
                "cell_count": 1,
            })
        }
    }
}

impl ExcelT22HelperPort for FakeHelper {
    fn start_and_open_writable(
        &mut self,
        _task_id: &str,
        _tool_bus_session_id: &str,
        workbook_path: &Path,
    ) -> Result<ExcelT22OpenResult, ExcelT22Error> {
        let helper_identity =
            test_helper_identity().map_err(|error| fake_error(&error.to_string()))?;
        let excel_identity =
            test_excel_identity().map_err(|error| fake_error(&error.to_string()))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| fake_error("fake helper state is poisoned"))?;
        state.calls.push("start_and_open_writable".to_owned());
        if state.has(FakeFlag::FailOpen) {
            state.phase = None;
            return Err(ExcelT22Error::new(
                ErrorCode::CapabilityMissing,
                "fake helper open failed",
            ));
        }
        let bytes = fs::read(workbook_path).map_err(|error| fs_error("fake open read", error))?;
        state.pre_bytes = Some(bytes);
        state.workbook_path = Some(workbook_path.to_path_buf());
        if state.has(FakeFlag::DriftOnOpen) {
            let mut bytes =
                fs::read(workbook_path).map_err(|error| fs_error("fake drift read", error))?;
            bytes.extend_from_slice(b"-drifted");
            fs::write(workbook_path, bytes).map_err(|error| fs_error("fake drift write", error))?;
        }
        state.phase = Some(ExcelT22HelperPhase::Writing);
        drop(state);
        Ok(ExcelT22OpenResult::new(helper_identity, excel_identity))
    }

    fn execute_scalar_save(
        &mut self,
        workbook_path: &Path,
        selector: &ExcelT22Selector,
        scalar: &ExcelT22Scalar,
    ) -> Result<ExcelT22SaveReceipt, ExcelT22Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| fake_error("fake helper state is poisoned"))?;
        state.calls.push("execute_scalar_save".to_owned());
        if state.has(FakeFlag::FailSave) {
            state.phase = None;
            return Err(ExcelT22Error::new(
                ErrorCode::TargetUnresponsive,
                "fake helper save failed",
            ));
        }
        if state.phase != Some(ExcelT22HelperPhase::Writing) {
            return Err(fake_error("fake helper is not in Writing phase"));
        }
        let before = fs::read(workbook_path).map_err(|error| fs_error("fake save read", error))?;
        let pre_digest = digest_bytes(&before).map_err(|error| fake_error(&error.to_string()))?;
        let pre_fp = fingerprint_for_digest(&pre_digest)?;
        let mut after = before;
        after.extend_from_slice(b"-saved");
        fs::write(workbook_path, &after).map_err(|error| fs_error("fake save write", error))?;
        let post_digest = digest_bytes(&after).map_err(|error| fake_error(&error.to_string()))?;
        let post_fp = fingerprint_for_digest(&post_digest)?;
        // Real receipts carry a workbook-metadata fingerprint, distinct from
        // the Runtime L1 file-digest fingerprint captured in the anchor.
        let workbook_fp = Fingerprint::parse(format!("sha256:{}", "1".repeat(64)))
            .map_err(|error| fake_error(&error.to_string()))?;
        let receipt_pre = if state.has(FakeFlag::MismatchPreDigest) {
            Fingerprint::parse(format!("sha256:{}", "0".repeat(64)))
                .map_err(|error| fake_error(&error.to_string()))?
        } else {
            pre_fp
        };
        let path_text = workbook_path
            .to_str()
            .ok_or_else(|| fake_error("fake workbook path is not UTF-8"))?;
        let raw = json!({
            "receipt_id": "fake-request-1",
            "workbook_path": path_text,
            "resolved_range": resolved_range_for(selector),
            "scalar_kind": scalar_kind_name(scalar),
            "scalar_readback_verified": true,
            "workbook_fingerprint_before": workbook_fp.as_str(),
            "workbook_fingerprint_after": workbook_fp.as_str(),
            "pre_file_sha256": receipt_pre.as_str(),
            "post_file_sha256": post_fp.as_str(),
            "shadow_id": "fake-shadow-1",
            "shadow_file_sha256": receipt_pre.as_str(),
            "value2_sha256": post_fp.as_str(),
            "formula_sha256": post_fp.as_str(),
            "saved_at_utc": 1_800_000_001_u64,
        });
        state.phase = Some(ExcelT22HelperPhase::Saved);
        drop(state);
        ExcelT22SaveReceipt::from_json_str(&raw.to_string())
    }

    fn rollback(&mut self) -> Result<(), ExcelT22Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| fake_error("fake helper state is poisoned"))?;
        state.calls.push("rollback".to_owned());
        if state.has(FakeFlag::FailRollback) {
            state.phase = None;
            return Err(ExcelT22Error::new(
                ErrorCode::TargetUnresponsive,
                "fake rollback failed",
            ));
        }
        if state.phase != Some(ExcelT22HelperPhase::Saved) {
            return Err(fake_error("fake helper rollback requires Saved phase"));
        }
        let path = state
            .workbook_path
            .clone()
            .ok_or_else(|| fake_error("fake workbook path is missing"))?;
        let bytes = state
            .pre_bytes
            .clone()
            .ok_or_else(|| fake_error("fake pre bytes are missing"))?;
        fs::write(path, bytes).map_err(|error| fs_error("fake rollback write", error))?;
        state.phase = Some(ExcelT22HelperPhase::Closing);
        drop(state);
        Ok(())
    }

    fn finalize_saved(&mut self, workbook_path: &Path) -> Result<(), ExcelT22Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| fake_error("fake helper state is poisoned"))?;
        state.calls.push("finalize_saved".to_owned());
        if state.has(FakeFlag::FailFinalize) {
            state.phase = None;
            return Err(ExcelT22Error::new(
                ErrorCode::TargetUnresponsive,
                "fake finalize failed",
            ));
        }
        if state.phase != Some(ExcelT22HelperPhase::Saved) {
            return Err(fake_error("fake helper finalize requires Saved phase"));
        }
        state.phase = Some(ExcelT22HelperPhase::Closing);
        if state.has(FakeFlag::DriftAfterFinalize) {
            let mut bytes = fs::read(workbook_path)
                .map_err(|error| fs_error("fake finalize drift read", error))?;
            bytes.extend_from_slice(b"-post-finalize-drift");
            fs::write(workbook_path, bytes)
                .map_err(|error| fs_error("fake finalize drift write", error))?;
        }
        drop(state);
        Ok(())
    }

    fn close(&mut self) -> Result<(), ExcelT22Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| fake_error("fake helper state is poisoned"))?;
        state.calls.push("close".to_owned());
        if state.has(FakeFlag::FailClose) {
            state.phase = None;
            return Err(ExcelT22Error::new(
                ErrorCode::TargetUnresponsive,
                "fake close failed",
            ));
        }
        if state.phase != Some(ExcelT22HelperPhase::Writing) {
            return Err(fake_error("fake helper close requires Writing phase"));
        }
        state.phase = Some(ExcelT22HelperPhase::Closing);
        drop(state);
        Ok(())
    }

    fn shutdown(&mut self) -> Result<(), ExcelT22Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| fake_error("fake helper state is poisoned"))?;
        state.calls.push("shutdown".to_owned());
        if state.has(FakeFlag::FailShutdown) {
            state.phase = None;
            return Err(ExcelT22Error::new(
                ErrorCode::TargetUnresponsive,
                "fake shutdown failed",
            ));
        }
        if !matches!(
            state.phase,
            Some(ExcelT22HelperPhase::Open | ExcelT22HelperPhase::Closing)
        ) {
            return Err(fake_error("fake shutdown requires Open or Closing"));
        }
        state.phase = None;
        drop(state);
        Ok(())
    }

    fn terminate(&mut self) -> Result<(), ExcelT22Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| fake_error("fake helper state is poisoned"))?;
        state.calls.push("terminate".to_owned());
        if state.has(FakeFlag::FailTerminate) {
            return Err(ExcelT22Error::new(
                ErrorCode::TargetUnresponsive,
                "fake terminate failed",
            ));
        }
        state.phase = None;
        drop(state);
        Ok(())
    }

    fn phase(&self) -> Option<ExcelT22HelperPhase> {
        self.state.lock().ok().and_then(|state| state.phase)
    }
}

fn call_context() -> Result<ExcelT22CallContext, Box<dyn Error>> {
    Ok(ExcelT22CallContext::new("toolbus-1", "task-1", None)?)
}

fn object_from(value: &Value) -> Result<Map<String, Value>, Box<dyn Error>> {
    value
        .as_object()
        .cloned()
        .ok_or_else(|| test_error("test value must be an object"))
}

fn make_handler(clock: Arc<TestClock>) -> ExcelT22WritableHandlers<FakeHelper> {
    let (helper, _control) = FakeHelper::new();
    ExcelT22WritableHandlers::new(helper, clock, Arc::new(SequenceTokens::new()))
}

fn make_handler_with_control(
    clock: Arc<TestClock>,
) -> (ExcelT22WritableHandlers<FakeHelper>, FakeControl) {
    let (helper, control) = FakeHelper::new();
    (
        ExcelT22WritableHandlers::new(helper, clock, Arc::new(SequenceTokens::new())),
        control,
    )
}

fn open_arguments(workbook_path: &str) -> Result<Map<String, Value>, Box<dyn Error>> {
    object_from(&json!({ "workbook_path": workbook_path }))
}

fn write_arguments(
    session_id: &str,
    selector: &Value,
    scalar: &Value,
) -> Result<Map<String, Value>, Box<dyn Error>> {
    object_from(&json!({
        "session_id": session_id,
        "range": selector,
        "scalar": scalar,
    }))
}

fn a1_sheet1() -> Value {
    json!({
        "kind": "a1",
        "worksheet": {"kind": "name", "value": "Sheet1"},
        "start_row": 1,
        "start_column": 1,
        "end_row": 1,
        "end_column": 1,
    })
}

fn named_range_workbook() -> Value {
    json!({
        "kind": "named_range",
        "name": "SalesData",
        "scope": {"kind": "workbook"},
    })
}

fn capture_valid_anchor(
    handlers: &ExcelT22WritableHandlers<FakeHelper>,
    context: &ExcelT22CallContext,
    workbook: &TestWorkbook,
) -> Result<(), Box<dyn Error>> {
    let digest = current_digest(&workbook.path)?;
    let fingerprint = fingerprint_for_digest(&digest)?;
    let shadow = ShadowCopy::new(
        ShadowCopyPath::parse("excel-l1/task476.shadow")?,
        digest.clone(),
    );
    let anchor = Anchor::new(
        AnchorId::parse("anchor-task476")?,
        StepId::parse("step-task476")?,
        TargetId::parse("target-task476")?,
        Reversibility::L1Snapshot,
        fingerprint,
        AnchorKind::ShadowCopy {
            shadow_copy: shadow,
        },
    )?;
    let capture = ExcelT22AnchorCapture::new(
        anchor,
        context.tool_bus_session_id().to_owned(),
        context.task_id().to_owned(),
        &workbook.path,
        digest,
    )?;
    let _handle = handlers.capture_l1_anchor(capture)?;
    Ok(())
}

fn open_session(
    handlers: &ExcelT22WritableHandlers<FakeHelper>,
    context: &ExcelT22CallContext,
    workbook: &TestWorkbook,
) -> Result<String, Box<dyn Error>> {
    let path_text = workbook.path_text()?;
    let result = handlers.open_writable(context, &open_arguments(&path_text)?)?;
    let data = result
        .data()
        .as_object()
        .ok_or_else(|| test_error("open result must be an object"))?;
    let session_id = data
        .get("session_id")
        .and_then(Value::as_str)
        .ok_or_else(|| test_error("open result missing session_id"))?;
    Ok(session_id.to_owned())
}

fn keys_of(result: &ExcelT22ToolResult) -> Result<BTreeSet<&str>, Box<dyn Error>> {
    let object = result
        .data()
        .as_object()
        .ok_or_else(|| test_error("tool result is not an object"))?;
    Ok(object.keys().map(String::as_str).collect())
}

fn test_clock() -> Arc<TestClock> {
    Arc::new(TestClock::new())
}

#[test]
fn test_write_and_save_requires_single_matching_anchor_before_helper() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let token = open_session(&handlers, &context, &workbook)?;
    let args = write_arguments(
        &token,
        &a1_sheet1(),
        &json!({"kind": "text", "value": "verified"}),
    )?;
    let missing = handlers.write_and_save(&context, &args);
    assert_eq!(
        missing.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    assert!(!control.calls()?.contains(&"execute_scalar_save".to_owned()));

    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let token = open_session(&handlers, &context, &workbook)?;
    capture_valid_anchor(&handlers, &context, &workbook)?;
    capture_valid_anchor(&handlers, &context, &workbook)?;
    let args = write_arguments(
        &token,
        &a1_sheet1(),
        &json!({"kind": "text", "value": "verified"}),
    )?;
    let duplicate = handlers.write_and_save(&context, &args);
    assert_eq!(
        duplicate.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    assert!(!control.calls()?.contains(&"execute_scalar_save".to_owned()));
    Ok(())
}

#[test]
fn test_write_and_save_success_projects_receipt_without_private_identities() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let token = open_session(&handlers, &context, &workbook)?;
    capture_valid_anchor(&handlers, &context, &workbook)?;
    let args = write_arguments(
        &token,
        &a1_sheet1(),
        &json!({"kind": "text", "value": "verified"}),
    )?;
    let result = handlers.write_and_save(&context, &args)?;
    assert_eq!(
        keys_of(&result)?,
        BTreeSet::from([
            "fingerprint",
            "fingerprint_scope",
            "formula_sha256",
            "post_file_sha256",
            "pre_file_sha256",
            "previous_fingerprint",
            "receipt_id",
            "resolved_range",
            "saved_at_utc",
            "scalar_kind",
            "scalar_readback_verified",
            "shadow_file_sha256",
            "value2_sha256",
        ])
    );
    for forbidden in [
        "shadow_id",
        "workbook_path",
        "helper_identity",
        "excel_identity",
        "process_id",
        "pid",
    ] {
        assert!(
            !result
                .data()
                .as_object()
                .is_some_and(|object| object.contains_key(forbidden))
        );
    }
    assert_eq!(handlers.active_session_count()?, 1);
    assert_eq!(handlers.anchor_count()?, 1);
    assert_eq!(control.phase()?, Some(ExcelT22HelperPhase::Saved));
    assert!(control.calls()?.contains(&"execute_scalar_save".to_owned()));

    let second = handlers.write_and_save(&context, &args);
    assert_eq!(
        second.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    Ok(())
}

#[test]
fn test_write_and_save_accepts_scoped_named_range() -> TestResult {
    let clock = test_clock();
    let (handlers, _control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let token = open_session(&handlers, &context, &workbook)?;
    capture_valid_anchor(&handlers, &context, &workbook)?;
    let args = write_arguments(
        &token,
        &named_range_workbook(),
        &json!({"kind": "boolean", "value": true}),
    )?;
    let result = handlers.write_and_save(&context, &args)?;
    assert_eq!(
        result
            .data()
            .get("resolved_range")
            .and_then(|value| value.get("kind"))
            .and_then(Value::as_str),
        Some("named_range")
    );
    Ok(())
}

#[test]
fn test_write_and_save_receipt_pre_digest_mismatch_rolls_back() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let pre_bytes = fs::read(&workbook.path)?;
    let context = call_context()?;
    let token = open_session(&handlers, &context, &workbook)?;
    capture_valid_anchor(&handlers, &context, &workbook)?;
    control.state()?.flags.insert(FakeFlag::MismatchPreDigest);
    let args = write_arguments(
        &token,
        &a1_sheet1(),
        &json!({"kind": "number", "value": 42}),
    )?;
    let result = handlers.write_and_save(&context, &args);
    assert_eq!(
        result.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    assert_eq!(fs::read(&workbook.path)?, pre_bytes);
    assert_eq!(control.phase()?, Some(ExcelT22HelperPhase::Closing));
    assert!(control.calls()?.contains(&"rollback".to_owned()));
    assert_eq!(handlers.anchor_count()?, 1);
    assert_eq!(handlers.active_session_count()?, 1);
    Ok(())
}

#[test]
fn test_write_and_save_rejects_anchor_digest_drift_and_expired_token() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(Arc::clone(&clock));
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let token = open_session(&handlers, &context, &workbook)?;
    capture_valid_anchor(&handlers, &context, &workbook)?;
    fs::write(&workbook.path, b"task476-external-change")?;
    let args = write_arguments(&token, &a1_sheet1(), &json!({"kind": "blank"}))?;
    let drift = handlers.write_and_save(&context, &args);
    assert_eq!(
        drift.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    assert!(!control.calls()?.contains(&"execute_scalar_save".to_owned()));

    let clock = test_clock();
    let handlers = make_handler(Arc::clone(&clock));
    let workbook = TestWorkbook::new()?;
    let token = open_session(&handlers, &context, &workbook)?;
    clock.advance(15 * 60 * 1000 + 1);
    let expired = handlers.write_and_save(
        &context,
        &write_arguments(&token, &a1_sheet1(), &json!({"kind": "blank"}))?,
    );
    assert_eq!(
        expired.err().map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );

    let other_context = ExcelT22CallContext::new("toolbus-2", "task-1", None)?;
    let clock = test_clock();
    let handlers = make_handler(clock);
    let workbook = TestWorkbook::new()?;
    let token = open_session(&handlers, &context, &workbook)?;
    let cross = handlers.write_and_save(
        &other_context,
        &write_arguments(&token, &a1_sheet1(), &json!({"kind": "blank"}))?,
    );
    assert_eq!(
        cross.err().map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
    Ok(())
}

#[test]
fn test_anchor_capture_rejects_already_consumed_anchor() -> TestResult {
    let workbook = TestWorkbook::new()?;
    let digest = current_digest(&workbook.path)?;
    let fingerprint = fingerprint_for_digest(&digest)?;
    let shadow = ShadowCopy::new(
        ShadowCopyPath::parse("excel-l1/consumed.shadow")?,
        digest.clone(),
    );
    let mut anchor = Anchor::new(
        AnchorId::parse("anchor-consumed")?,
        StepId::parse("step-consumed")?,
        TargetId::parse("target-consumed")?,
        Reversibility::L1Snapshot,
        fingerprint.clone(),
        AnchorKind::ShadowCopy {
            shadow_copy: shadow,
        },
    )?;
    anchor.record_post_fingerprint(fingerprint)?;
    let result = ExcelT22AnchorCapture::new(anchor, "toolbus-1", "task-1", &workbook.path, digest);
    assert_eq!(
        result.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    Ok(())
}

#[cfg(windows)]
#[test]
fn test_windows_reparse_attribute_bit_is_detected() {
    assert!(super::files::attributes_have_reparse_point(0x0400));
    assert!(super::files::attributes_have_reparse_point(0x0420));
    assert!(!super::files::attributes_have_reparse_point(0x0020));
}

#[path = "excel_t22_input_tests.rs"]
mod input_tests;

#[path = "excel_t22_task_end_tests.rs"]
mod task_end_tests;
