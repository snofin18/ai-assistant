//! Tests for the private save-helper scalar-save orchestration core.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::digest::sha256_bytes_fingerprint;
use crate::excel_com_runner::ExcelNamedRangeScope;
use crate::excel_com_runner::ExcelRuntimeCell;
use crate::excel_process::validate_workbook_path;

use super::*;

const TEST_WORKBOOK_BYTES: &[u8] = b"PK\x03\x04TASK-459-workbook";
const TEXT_VALUE2_DIGEST: &str =
    "sha256:5857c5eaad258222b69df9986f2efb1c0643119b9270dcc54c492653089007c8";
const TEXT_FORMULA_DIGEST: &str =
    "sha256:b31572e9639f2bc9c390bdb2d68f3f78c5efd962360b3d553beddeeae8aa78e0";
static NEXT_WORKSPACE: AtomicU64 = AtomicU64::new(1);

struct TestWorkspace {
    root: PathBuf,
    workbook: PathBuf,
    shadow_root: PathBuf,
}

impl TestWorkspace {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_WORKSPACE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "ai-assistant-task459-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(&root).map_err(|error| test_io(&error))?;
        let workbook = root.join("book.xlsx");
        fs::write(&workbook, TEST_WORKBOOK_BYTES).map_err(|error| test_io(&error))?;
        let shadow_root = root.join("shadows");
        Ok(Self {
            root,
            workbook,
            shadow_root,
        })
    }

    fn workbook_path(&self) -> PlatformResult<String> {
        self.workbook
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| test_error("test workbook path is not UTF-8"))
    }

    fn shadow_store(&self) -> PlatformResult<ExcelSaveHelperShadowStore> {
        ExcelSaveHelperShadowStore::open(&self.shadow_root, 1_048_576)
    }
}

impl Drop for TestWorkspace {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.root).is_err() {
            // Test cleanup is best-effort; the assertion paths already passed.
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    VerifyOwned,
    Resolve,
    FingerprintBefore,
    Write,
    Save,
    PostDigest,
    FingerprintAfter,
    Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailureStep {
    Verify,
    Resolve,
    FingerprintBefore,
    Write,
    Save,
    PostDigest,
    FingerprintAfter,
    Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShadowMutation {
    None,
    Remove,
    Corrupt,
}

struct FakeBackend {
    events: Vec<Event>,
    fail_at: Option<FailureStep>,
    fail_code: ErrorCode,
    resolved: ExcelResolvedSaveRange,
    readback: ExcelSaveHelperScalarReadback,
    fingerprint_before: String,
    fingerprint_after: String,
    post_digest: String,
    now: u64,
    shadow_root: PathBuf,
    fingerprint_calls: u8,
    shadow_files_at_write: Option<usize>,
    shadow_mutation: ShadowMutation,
    observed_timeout: Option<Duration>,
}

impl FakeBackend {
    fn new(
        workspace: &TestWorkspace,
        resolved: ExcelResolvedSaveRange,
        readback: ExcelSaveHelperScalarReadback,
    ) -> Self {
        Self {
            events: Vec::new(),
            fail_at: None,
            fail_code: ErrorCode::TargetUnresponsive,
            resolved,
            readback,
            fingerprint_before: fingerprint('1'),
            fingerprint_after: fingerprint('2'),
            post_digest: fingerprint('3'),
            now: 1_796_890_000,
            shadow_root: workspace.shadow_root.clone(),
            fingerprint_calls: 0,
            shadow_files_at_write: None,
            shadow_mutation: ShadowMutation::None,
            observed_timeout: None,
        }
    }

    fn failing(mut self, step: FailureStep, code: ErrorCode) -> Self {
        self.fail_at = Some(step);
        self.fail_code = code;
        self
    }

    fn mutating_shadow_after_save(mut self, mutation: ShadowMutation) -> Self {
        self.shadow_mutation = mutation;
        self
    }

    fn record(&mut self, event: Event) -> PlatformResult<()> {
        self.events.push(event);
        let should_fail = matches!(
            (event, self.fail_at),
            (Event::VerifyOwned, Some(FailureStep::Verify))
                | (Event::Resolve, Some(FailureStep::Resolve))
                | (
                    Event::FingerprintBefore,
                    Some(FailureStep::FingerprintBefore)
                )
                | (Event::Write, Some(FailureStep::Write))
                | (Event::Save, Some(FailureStep::Save))
                | (Event::PostDigest, Some(FailureStep::PostDigest))
                | (Event::FingerprintAfter, Some(FailureStep::FingerprintAfter))
                | (Event::Timestamp, Some(FailureStep::Timestamp))
        );
        if should_fail {
            return Err(PlatformError::new(
                self.fail_code,
                "injected scalar-save backend failure",
            ));
        }
        Ok(())
    }
}

impl ExcelSaveHelperScalarSaveBackend for FakeBackend {
    fn verify_owned_excel_identity(&mut self) -> PlatformResult<()> {
        self.record(Event::VerifyOwned)
    }

    fn resolve_range(
        &mut self,
        _selector: &ExcelHelperRangeSelector,
    ) -> PlatformResult<ExcelResolvedSaveRange> {
        self.record(Event::Resolve)?;
        Ok(self.resolved.clone())
    }

    fn workbook_fingerprint(&mut self) -> PlatformResult<String> {
        let (event, value) = if self.fingerprint_calls == 0 {
            (Event::FingerprintBefore, self.fingerprint_before.clone())
        } else {
            (Event::FingerprintAfter, self.fingerprint_after.clone())
        };
        self.fingerprint_calls = self.fingerprint_calls.saturating_add(1);
        self.record(event)?;
        Ok(value)
    }

    fn write_scalar(
        &mut self,
        _expected: &ExcelResolvedSaveRange,
        _selector: &ExcelHelperRangeSelector,
        _scalar: &ExcelSaveHelperScalar,
    ) -> PlatformResult<ExcelSaveHelperScalarReadback> {
        self.shadow_files_at_write = Some(shadow_file_count(&self.shadow_root)?);
        self.record(Event::Write)?;
        Ok(self.readback.clone())
    }

    fn save_workbook(&mut self) -> PlatformResult<()> {
        self.record(Event::Save)?;
        match self.shadow_mutation {
            ShadowMutation::None => Ok(()),
            ShadowMutation::Remove => {
                let path = first_shadow_path(&self.shadow_root)?
                    .ok_or_else(|| test_error("Save mutation found no shadow file"))?;
                fs::remove_file(path).map_err(|error| test_io(&error))
            }
            ShadowMutation::Corrupt => {
                let path = first_shadow_path(&self.shadow_root)?
                    .ok_or_else(|| test_error("Save mutation found no shadow file"))?;
                fs::write(path, b"tampered shadow").map_err(|error| test_io(&error))
            }
        }
    }

    fn read_stable_post_save_file_sha256(&mut self, timeout: Duration) -> PlatformResult<String> {
        self.observed_timeout = Some(timeout);
        self.record(Event::PostDigest)?;
        Ok(self.post_digest.clone())
    }

    fn unix_time_seconds(&mut self) -> PlatformResult<u64> {
        self.record(Event::Timestamp)?;
        Ok(self.now)
    }
}

fn test_error(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::Fatal, message)
}

fn test_io(error: &std::io::Error) -> PlatformError {
    PlatformError::new(
        ErrorCode::Fatal,
        format!("test workspace I/O failed: {error}"),
    )
}

fn fingerprint(character: char) -> String {
    format!("sha256:{}", character.to_string().repeat(64))
}

fn a1_selector(
    start_row: u32,
    start_column: u32,
    end_row: u32,
    end_column: u32,
) -> ExcelHelperRangeSelector {
    ExcelHelperRangeSelector::A1 {
        worksheet: ExcelWorksheetSelector::Name("Sheet1".to_owned()),
        start_row,
        start_column,
        end_row,
        end_column,
    }
}

fn named_selector() -> ExcelHelperRangeSelector {
    ExcelHelperRangeSelector::NamedRange {
        name: "FlagValue".to_owned(),
        scope: ExcelNamedRangeScope::Worksheet("Sheet1".to_owned()),
    }
}

fn snapshot(
    mode: ExcelReadMode,
    address: &str,
    rows: u32,
    columns: u32,
    values: &[(ExcelCellValueType, &str)],
) -> PlatformResult<ExcelRangeSnapshot> {
    if columns == 0 || rows == 0 {
        return Err(test_error("test snapshot dimensions must be positive"));
    }
    let mut cells = Vec::with_capacity(values.len());
    for (index, (value_type, text)) in values.iter().enumerate() {
        let index = u32::try_from(index).map_err(|_| test_error("test snapshot overflow"))?;
        let row = index / columns + 1;
        let column = index % columns + 1;
        cells.push(ExcelRuntimeCell::new(
            row,
            column,
            *value_type,
            (*text).to_owned(),
        )?);
    }
    ExcelRangeSnapshot::new(address.to_owned(), rows, columns, mode, cells)
}

fn readback(
    resolved: ExcelResolvedSaveRange,
    value2_values: &[(ExcelCellValueType, &str)],
    formula_values: &[(ExcelCellValueType, &str)],
) -> PlatformResult<ExcelSaveHelperScalarReadback> {
    let address = resolved.a1_address().to_owned();
    let value2 = snapshot(
        ExcelReadMode::Value2,
        &address,
        resolved.rows(),
        resolved.columns(),
        value2_values,
    )?;
    let formula = snapshot(
        ExcelReadMode::Formula,
        &address,
        resolved.rows(),
        resolved.columns(),
        formula_values,
    )?;
    ExcelSaveHelperScalarReadback::new(resolved, value2, formula)
}

fn text_readback(
    resolved: ExcelResolvedSaveRange,
) -> PlatformResult<ExcelSaveHelperScalarReadback> {
    let values = [
        (ExcelCellValueType::Text, "TASK-459"),
        (ExcelCellValueType::Text, "TASK-459"),
    ];
    readback(resolved, &values, &values)
}

fn shadow_file_count(root: &Path) -> PlatformResult<usize> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(test_io(&error)),
    };
    let mut count = 0_usize;
    for entry in entries {
        let entry = entry.map_err(|error| test_io(&error))?;
        if entry
            .path()
            .extension()
            .is_some_and(|extension| extension == "shadow")
        {
            count = count.saturating_add(1);
        }
    }
    Ok(count)
}

fn first_shadow_path(root: &Path) -> PlatformResult<Option<PathBuf>> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(test_io(&error)),
    };
    for entry in entries {
        let entry = entry.map_err(|error| test_io(&error))?;
        if entry
            .path()
            .extension()
            .is_some_and(|extension| extension == "shadow")
        {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}

fn failure_error(error: Option<PlatformError>, context: &str) -> PlatformResult<PlatformError> {
    error.ok_or_else(|| test_error(context))
}

#[test]
fn test_save_helper_scalar_save_request_stores_canonical_workbook_path() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let expected = validate_workbook_path(&workspace.workbook)?
        .to_str()
        .ok_or_else(|| test_error("canonical test workbook path is not UTF-8"))?
        .to_owned();
    #[cfg(windows)]
    let (alias, should_differ) = (expected.replace('\\', "/"), true);
    #[cfg(unix)]
    let (alias, should_differ) = {
        let link = workspace.root.join("alias.xlsx");
        std::os::unix::fs::symlink(&workspace.workbook, &link).map_err(|error| test_io(&error))?;
        (
            link.to_str()
                .ok_or_else(|| test_error("alias test workbook path is not UTF-8"))?
                .to_owned(),
            true,
        )
    };
    #[cfg(not(any(windows, unix)))]
    let (alias, should_differ) = (expected.clone(), false);
    if should_differ {
        assert_ne!(alias, expected);
    }
    let request = ExcelSaveHelperScalarSaveRequest::new(
        alias,
        a1_selector(1, 1, 1, 1),
        ExcelSaveHelperScalar::Blank,
    )?;
    assert_eq!(request.workbook_path(), expected);
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_text_pipeline_order_and_receipt() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let mut backend = FakeBackend::new(&workspace, resolved.clone(), text_readback(resolved)?);
    let mut store = workspace.shadow_store()?;
    let timeout = Duration::from_secs(2);
    let receipt = execute_save_helper_scalar_save(
        "request-459",
        &request,
        &mut backend,
        &mut store,
        timeout,
    )?;

    assert_eq!(
        backend.events.as_slice(),
        &[
            Event::VerifyOwned,
            Event::Resolve,
            Event::FingerprintBefore,
            Event::Write,
            Event::Save,
            Event::PostDigest,
            Event::FingerprintAfter,
            Event::Timestamp,
        ]
    );
    assert_eq!(backend.shadow_files_at_write, Some(1));
    assert_eq!(backend.observed_timeout, Some(timeout));
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 1);
    assert_eq!(receipt.receipt_id(), "request-459");
    assert_eq!(receipt.workbook_path(), request.workbook_path());
    assert_eq!(receipt.scalar_kind(), "text");
    assert!(receipt.scalar_readback_verified());
    assert_eq!(receipt.saved_at_utc(), backend.now);
    assert_eq!(
        receipt.workbook_fingerprint_before(),
        backend.fingerprint_before
    );
    assert_eq!(
        receipt.workbook_fingerprint_after(),
        backend.fingerprint_after
    );
    assert_eq!(receipt.pre_file_sha256(), receipt.shadow_file_sha256());
    assert_eq!(
        receipt.pre_file_sha256(),
        sha256_bytes_fingerprint(TEST_WORKBOOK_BYTES)
    );
    assert_eq!(receipt.post_file_sha256(), backend.post_digest);
    assert_eq!(receipt.value2_sha256(), TEXT_VALUE2_DIGEST);
    assert_eq!(receipt.formula_sha256(), TEXT_FORMULA_DIGEST);
    assert_eq!(receipt.resolved_range().a1_address(), "$A$1:$B$1");
    assert_eq!(receipt.resolved_range().rows(), 1);
    assert_eq!(receipt.resolved_range().columns(), 2);
    assert_eq!(receipt.resolved_range().cell_count(), 2);
    match receipt.resolved_range() {
        ExcelSaveHelperSaveRange::A1 { worksheet, .. } => {
            assert_eq!(
                worksheet,
                &ExcelWorksheetSelector::Name("Sheet1".to_owned())
            );
        }
        ExcelSaveHelperSaveRange::NamedRange { .. } => {
            return Err(test_error("A1 request produced a named-range receipt"));
        }
    }
    Ok(())
}

fn assert_scalar_variant_success(
    scalar: ExcelSaveHelperScalar,
    expected_kind: &str,
    value2_values: &[(ExcelCellValueType, &str)],
    formula_values: &[(ExcelCellValueType, &str)],
    request_id: &str,
) -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 1)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        named_selector(),
        scalar,
    )?;
    let mut backend = FakeBackend::new(
        &workspace,
        resolved.clone(),
        readback(resolved, value2_values, formula_values)?,
    );
    let mut store = workspace.shadow_store()?;
    let receipt = execute_save_helper_scalar_save(
        request_id,
        &request,
        &mut backend,
        &mut store,
        Duration::from_secs(1),
    )?;
    assert_eq!(receipt.scalar_kind(), expected_kind);
    assert!(receipt.scalar_readback_verified());
    match receipt.resolved_range() {
        ExcelSaveHelperSaveRange::NamedRange { name, scope, .. } => {
            assert_eq!(name, "FlagValue");
            assert_eq!(scope, &ExcelNamedRangeScope::Worksheet("Sheet1".to_owned()));
        }
        ExcelSaveHelperSaveRange::A1 { .. } => {
            return Err(test_error("named request produced an A1 receipt"));
        }
    }
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_named_range_and_scalar_variants() -> PlatformResult<()> {
    let blank = [(ExcelCellValueType::Blank, "")];
    assert_scalar_variant_success(
        ExcelSaveHelperScalar::Blank,
        "blank",
        &blank,
        &blank,
        "named-blank",
    )?;
    let boolean = [(ExcelCellValueType::Boolean, "true")];
    assert_scalar_variant_success(
        ExcelSaveHelperScalar::Boolean(true),
        "boolean",
        &boolean,
        &boolean,
        "named-boolean",
    )?;
    let number = [(ExcelCellValueType::Number, "42.5")];
    assert_scalar_variant_success(
        ExcelSaveHelperScalar::Number(42.5),
        "number",
        &number,
        &number,
        "named-number",
    )?;
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_invalid_inputs_before_backend() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let path = workspace.workbook_path()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        path.clone(),
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let mut backend = FakeBackend::new(&workspace, resolved.clone(), text_readback(resolved)?);
    let mut store = workspace.shadow_store()?;
    for (request_id, timeout) in [
        ("", Duration::from_secs(1)),
        ("bad id", Duration::from_secs(1)),
        ("valid", Duration::ZERO),
        ("valid", Duration::from_millis(3_001)),
    ] {
        let error = failure_error(
            execute_save_helper_scalar_save(
                request_id,
                &request,
                &mut backend,
                &mut store,
                timeout,
            )
            .err(),
            "invalid executor input was accepted",
        )?;
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }
    assert!(backend.events.is_empty());
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 0);

    let relative_error = failure_error(
        ExcelSaveHelperScalarSaveRequest::new(
            "relative/book.xlsx",
            a1_selector(1, 1, 1, 1),
            ExcelSaveHelperScalar::Blank,
        )
        .err(),
        "relative workbook path was accepted",
    )?;
    assert_eq!(relative_error.code(), ErrorCode::ToolInvalidArgs);
    let non_xlsx_error = failure_error(
        ExcelSaveHelperScalarSaveRequest::new(
            workspace
                .root
                .join("book.xls")
                .to_string_lossy()
                .into_owned(),
            a1_selector(1, 1, 1, 1),
            ExcelSaveHelperScalar::Blank,
        )
        .err(),
        "non-xlsx workbook path was accepted",
    )?;
    assert_eq!(non_xlsx_error.code(), ErrorCode::ToolInvalidArgs);
    let selector_error = failure_error(
        ExcelSaveHelperScalarSaveRequest::new(
            path.clone(),
            a1_selector(0, 1, 1, 1),
            ExcelSaveHelperScalar::Blank,
        )
        .err(),
        "invalid selector was accepted",
    )?;
    assert_eq!(selector_error.code(), ErrorCode::ToolInvalidArgs);
    let scalar_error = failure_error(
        ExcelSaveHelperScalarSaveRequest::new(
            path,
            a1_selector(1, 1, 1, 1),
            ExcelSaveHelperScalar::Text("=A1".to_owned()),
        )
        .err(),
        "formula-like scalar was accepted",
    )?;
    assert_eq!(scalar_error.code(), ErrorCode::ToolInvalidArgs);
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_range_mismatch() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 1)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let single_value = [(ExcelCellValueType::Text, "TASK-459")];
    let mut backend = FakeBackend::new(
        &workspace,
        resolved.clone(),
        readback(resolved, &single_value, &single_value)?,
    );
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "range-mismatch",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "A1 range mismatch was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(
        backend.events.as_slice(),
        &[Event::VerifyOwned, Event::Resolve]
    );
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 0);
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_aggregate_bound() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 2, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 2, 2),
        ExcelSaveHelperScalar::Text("a".repeat(70_000)),
    )?;
    let values = [
        (ExcelCellValueType::Text, "a"),
        (ExcelCellValueType::Text, "a"),
        (ExcelCellValueType::Text, "a"),
        (ExcelCellValueType::Text, "a"),
    ];
    let mut backend = FakeBackend::new(
        &workspace,
        resolved.clone(),
        readback(resolved, &values, &values)?,
    );
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "aggregate-over-bound",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "aggregate readback over-bound was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert_eq!(
        backend.events.as_slice(),
        &[Event::VerifyOwned, Event::Resolve]
    );
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 0);
    Ok(())
}

fn assert_readback_rejected(
    scalar: ExcelSaveHelperScalar,
    resolved: ExcelResolvedSaveRange,
    value2_values: &[(ExcelCellValueType, &str)],
    formula_values: &[(ExcelCellValueType, &str)],
) -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let selector = a1_selector(1, 1, resolved.end_row(), resolved.end_column());
    let request =
        ExcelSaveHelperScalarSaveRequest::new(workspace.workbook_path()?, selector, scalar)?;
    let mut backend = FakeBackend::new(
        &workspace,
        resolved.clone(),
        readback(resolved, value2_values, formula_values)?,
    );
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "readback-mismatch",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "mismatched scalar readback was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert!(!backend.events.contains(&Event::Save));
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 1);
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_readback_mismatches_before_save() -> PlatformResult<()> {
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 1)?;
    assert_readback_rejected(
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
        resolved.clone(),
        &[(ExcelCellValueType::Text, "TASK-460")],
        &[(ExcelCellValueType::Text, "TASK-460")],
    )?;
    assert_readback_rejected(
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
        resolved.clone(),
        &[(ExcelCellValueType::Text, "TASK-459")],
        &[(ExcelCellValueType::Text, "=\"TASK-459\"")],
    )?;
    assert_readback_rejected(
        ExcelSaveHelperScalar::Blank,
        resolved.clone(),
        &[(ExcelCellValueType::Blank, "")],
        &[(ExcelCellValueType::Text, "stale")],
    )?;
    assert_readback_rejected(
        ExcelSaveHelperScalar::Boolean(true),
        resolved.clone(),
        &[(ExcelCellValueType::Text, "true")],
        &[(ExcelCellValueType::Text, "true")],
    )?;
    assert_readback_rejected(
        ExcelSaveHelperScalar::Number(42.5),
        resolved,
        &[(ExcelCellValueType::Number, "42.0")],
        &[(ExcelCellValueType::Number, "42.0")],
    )?;
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_non_row_major_readback_before_save() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let reversed_cells = vec![
        ExcelRuntimeCell::new(1, 2, ExcelCellValueType::Text, "TASK-459".to_owned())?,
        ExcelRuntimeCell::new(1, 1, ExcelCellValueType::Text, "TASK-459".to_owned())?,
    ];
    let value2 = ExcelRangeSnapshot::new(
        "$A$1:$B$1".to_owned(),
        1,
        2,
        ExcelReadMode::Value2,
        reversed_cells,
    )?;
    let formula = snapshot(
        ExcelReadMode::Formula,
        "$A$1:$B$1",
        1,
        2,
        &[
            (ExcelCellValueType::Text, "TASK-459"),
            (ExcelCellValueType::Text, "TASK-459"),
        ],
    )?;
    let readback = ExcelSaveHelperScalarReadback::new(resolved.clone(), value2, formula)?;
    let mut backend = FakeBackend::new(&workspace, resolved, readback);
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "reordered-readback",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "non-row-major readback was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert!(!backend.events.contains(&Event::Save));
    Ok(())
}

#[path = "excel_com_runner_save_helper_scalar_save_failure_tests.rs"]
mod failure_tests;
