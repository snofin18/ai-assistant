//! Unit tests for the production-private Excel save-helper client.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use assistant_ipc::{
    IpcError, LocalControlChannel, LocalControlPayload, LocalControlRequestId, LocalControlResponse,
};
use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::*;
use crate::cdp::{JsonValue, object, parse, string, unsigned};
use crate::excel_save_helper_client_config::normalize_path_key;
use crate::excel_save_helper_client_validation::convert_json_value;

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);

struct TestWorkspace {
    root: PathBuf,
    journal_root: PathBuf,
    shadow_root: PathBuf,
    workbook_path: PathBuf,
    helper_image: PathBuf,
}

impl TestWorkspace {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let temp_root = fs::canonicalize(std::env::temp_dir()).map_err(test_io_error)?;
        let root = temp_root.join(format!(
            "assistant-task474-client-{}-{sequence}",
            std::process::id()
        ));
        let journal_root = root.join("journals");
        let shadow_root = root.join("shadows");
        let workbook_path = root.join("book.xlsx");
        fs::create_dir_all(&journal_root).map_err(test_io_error)?;
        fs::create_dir_all(&shadow_root).map_err(test_io_error)?;
        fs::write(&workbook_path, b"task474-workbook").map_err(test_io_error)?;
        let helper_image = fs::canonicalize(std::env::current_exe().map_err(test_io_error)?)
            .map_err(test_io_error)?;
        Ok(Self {
            root,
            journal_root,
            shadow_root,
            workbook_path,
            helper_image,
        })
    }

    fn config(&self, timeout: Duration) -> PlatformResult<ExcelSaveHelperConfig> {
        ExcelSaveHelperConfig::new(
            &self.helper_image,
            &self.helper_image,
            &self.journal_root,
            &self.shadow_root,
            timeout,
        )
    }
}

impl Drop for TestWorkspace {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.root).is_err() {
            // Test root cleanup is best effort after the assertion result is fixed.
        }
    }
}

fn test_io_error(error: std::io::Error) -> PlatformError {
    let error = Box::new(error);
    PlatformError::new(ErrorCode::Fatal, format!("test fixture IO failed: {error}"))
}

fn ipc_test_error(error: IpcError) -> PlatformError {
    let error = Box::new(error);
    PlatformError::new(
        ErrorCode::Fatal,
        format!("test IPC fixture failed: {error}"),
    )
}

fn control_response(payload: &JsonValue, request_id: &str) -> PlatformResult<LocalControlResponse> {
    let payload = LocalControlPayload::new(convert_json_value(payload)?).map_err(ipc_test_error)?;
    let request_id = LocalControlRequestId::parse(request_id).map_err(ipc_test_error)?;
    Ok(LocalControlResponse::new(
        LocalControlChannel::ExcelSaveHelperV1,
        request_id,
        payload,
    ))
}

fn helper_identity() -> ProcessIdentity {
    ProcessIdentity {
        process_id: 4_474,
        start_time_100ns: 44_740,
        executable_path: r"C:\helper\assistant-excel-save-helper.exe".to_owned(),
    }
}

fn excel_identity() -> ProcessIdentity {
    ProcessIdentity {
        process_id: 4_475,
        start_time_100ns: 44_750,
        executable_path: r"C:\Office\EXCEL.EXE".to_owned(),
    }
}

fn a1_selector() -> ExcelSaveHelperSelector {
    ExcelSaveHelperSelector::A1 {
        worksheet: ExcelSaveHelperWorksheetSelector::Ordinal(1),
        start_row: 1,
        start_column: 1,
        end_row: 1,
        end_column: 1,
    }
}

fn text_scalar() -> ExcelSaveHelperScalar {
    ExcelSaveHelperScalar::Text("TASK-474".to_owned())
}

fn fingerprint(byte: &str) -> String {
    format!("sha256:{}", byte.repeat(64))
}

fn valid_receipt_payload(
    request_id: &str,
    workbook_path: &str,
    selector: &ExcelSaveHelperSelector,
) -> JsonValue {
    let resolved_range = match selector {
        ExcelSaveHelperSelector::A1 { .. } => object([
            ("kind", string("a1")),
            (
                "worksheet",
                object([("kind", string("ordinal")), ("value", unsigned(1))]),
            ),
            ("a1_address", string("$A$1")),
            ("rows", unsigned(1)),
            ("columns", unsigned(1)),
            ("cell_count", unsigned(1)),
        ]),
        ExcelSaveHelperSelector::NamedRange { .. } => object([
            ("kind", string("named_range")),
            ("name", string("Target")),
            (
                "scope",
                object([("kind", string("worksheet")), ("value", string("Sheet1"))]),
            ),
            ("a1_address", string("$A$1:$B$2")),
            ("rows", unsigned(2)),
            ("columns", unsigned(2)),
            ("cell_count", unsigned(4)),
        ]),
    };
    object([
        ("receipt_id", string(request_id)),
        ("workbook_path", string(workbook_path)),
        ("resolved_range", resolved_range),
        ("scalar_kind", string("text")),
        ("scalar_readback_verified", JsonValue::Bool(true)),
        ("workbook_fingerprint_before", string(fingerprint("a"))),
        ("workbook_fingerprint_after", string(fingerprint("b"))),
        ("pre_file_sha256", string(fingerprint("c"))),
        ("post_file_sha256", string(fingerprint("d"))),
        ("shadow_id", string("shadow-474")),
        ("shadow_file_sha256", string(fingerprint("c"))),
        ("value2_sha256", string(fingerprint("e"))),
        ("formula_sha256", string(fingerprint("f"))),
        ("saved_at_utc", unsigned(1_800_000_000)),
    ])
}

fn save_response_payload(
    request_id: &str,
    workbook_path: &str,
    selector: &ExcelSaveHelperSelector,
) -> JsonValue {
    object([
        ("operation", string("accepted")),
        ("phase", string("saved")),
        ("control_closed", JsonValue::Bool(false)),
        (
            "save_receipt",
            valid_receipt_payload(request_id, workbook_path, selector),
        ),
    ])
}

fn mutate_object(
    value: &mut JsonValue,
    mutation: impl FnOnce(&mut std::collections::BTreeMap<String, JsonValue>),
) -> PlatformResult<()> {
    let JsonValue::Object(fields) = value else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "test fixture is not a JSON object",
        ));
    };
    mutation(fields);
    Ok(())
}

#[test]
fn test_config_accepts_explicit_local_pe_and_disjoint_roots() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let config = workspace.config(Duration::from_millis(5_000))?;
    assert_eq!(
        normalize_path_key(config.helper_executable()),
        normalize_path_key(&workspace.helper_image)
    );
    assert_eq!(
        normalize_path_key(config.host_image()),
        normalize_path_key(&workspace.helper_image)
    );
    assert_eq!(
        normalize_path_key(config.journal_root()),
        normalize_path_key(&workspace.journal_root)
    );
    assert_eq!(
        normalize_path_key(config.shadow_root()),
        normalize_path_key(&workspace.shadow_root)
    );
    assert_eq!(config.timeout(), Duration::from_millis(5_000));
    Ok(())
}

#[test]
fn test_workbook_binding_accepts_disjoint_canonical_workbook() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let config = workspace.config(Duration::from_secs(5))?;
    let client = ExcelSaveHelperClient::new(config);
    let bound = client.validate_workbook_binding(&workspace.workbook_path)?;
    assert_eq!(
        normalize_path_key(&bound),
        normalize_path_key(&workspace.workbook_path)
    );
    Ok(())
}

#[test]
fn test_config_rejects_timeout_roots_non_pe_and_missing_directory() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    for timeout in [Duration::from_millis(99), Duration::from_millis(30_001)] {
        let Err(error) = workspace.config(timeout) else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "out-of-bound timeout unexpectedly passed",
            ));
        };
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }

    let nested_shadow_root = workspace.journal_root.join("nested");
    fs::create_dir(&nested_shadow_root).map_err(test_io_error)?;
    let overlap = ExcelSaveHelperConfig::new(
        &workspace.helper_image,
        &workspace.helper_image,
        &workspace.journal_root,
        &nested_shadow_root,
        Duration::from_secs(1),
    );
    let Err(overlap_error) = overlap else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "overlapping roots unexpectedly passed",
        ));
    };
    assert_eq!(overlap_error.code(), ErrorCode::ToolInvalidArgs);

    let repository_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "repository root missing"))?;
    let repository_root = fs::canonicalize(repository_root).map_err(test_io_error)?;
    let Err(repository_error) = ExcelSaveHelperConfig::new(
        &workspace.helper_image,
        &workspace.helper_image,
        &repository_root,
        &workspace.shadow_root,
        Duration::from_secs(1),
    ) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "repository journal root unexpectedly passed",
        ));
    };
    assert_eq!(repository_error.code(), ErrorCode::ToolInvalidArgs);

    let non_pe = workspace.root.join("not-pe.exe");
    fs::write(&non_pe, b"not a PE image").map_err(test_io_error)?;
    let Err(non_pe_error) = ExcelSaveHelperConfig::new(
        &non_pe,
        &workspace.helper_image,
        &workspace.journal_root,
        &workspace.shadow_root,
        Duration::from_secs(1),
    ) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "non-PE helper unexpectedly passed",
        ));
    };
    assert_eq!(non_pe_error.code(), ErrorCode::ToolInvalidArgs);

    let missing_root = workspace.root.join("missing-root");
    let Err(missing_error) = ExcelSaveHelperConfig::new(
        &workspace.helper_image,
        &workspace.helper_image,
        &missing_root,
        &workspace.shadow_root,
        Duration::from_secs(1),
    ) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "missing root unexpectedly passed",
        ));
    };
    assert_eq!(missing_error.code(), ErrorCode::CapabilityMissing);
    Ok(())
}

#[test]
fn test_generated_secrets_are_bounded_unique_hex() -> PlatformResult<()> {
    let first_nonce = random_hex(PIPE_NONCE_BYTES, "test nonce")?;
    let second_nonce = random_hex(PIPE_NONCE_BYTES, "test nonce")?;
    assert_eq!(first_nonce.len(), PIPE_NONCE_BYTES * 2);
    assert_eq!(second_nonce.len(), PIPE_NONCE_BYTES * 2);
    assert_ne!(first_nonce, second_nonce);
    assert!(first_nonce.bytes().all(|byte| byte.is_ascii_hexdigit()));

    let token = random_hex(TOKEN_BYTES, "test token")?;
    assert_eq!(token.len(), TOKEN_BYTES * 2);
    assert!((1..=128).contains(&token.len()));

    let mut request_ids = BTreeSet::new();
    for _ in 0..100 {
        let request_id = generate_request_id()?;
        assert!(request_id.len() <= 64);
        assert!(
            request_id
                .bytes()
                .all(|byte| { byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_') })
        );
        assert!(request_ids.insert(request_id));
    }
    Ok(())
}

#[test]
fn test_active_writable_helper_permit_rejects_second_owner() -> PlatformResult<()> {
    let permit = ActiveWritableHelperPermit::acquire()?;
    let Err(error) = ActiveWritableHelperPermit::acquire() else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "second active helper permit unexpectedly passed",
        ));
    };
    assert_eq!(error.code(), ErrorCode::TargetUnresponsive);
    drop(permit);
    let _reacquired = ActiveWritableHelperPermit::acquire()?;
    Ok(())
}

#[test]
fn test_start_session_rejects_workbook_overlapping_journal_before_spawn() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let config = workspace.config(Duration::from_secs(2))?;
    let mut client = ExcelSaveHelperClient::new(config);
    let overlapping_workbook = workspace.journal_root.join("overlap.xlsx");
    fs::write(&overlapping_workbook, b"overlap").map_err(test_io_error)?;
    let Err(error) = client.start_session(474, 4740, &overlapping_workbook) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "workbook overlapping journal root unexpectedly passed",
        ));
    };
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(client.phase().is_none());
    assert!(client.helper_identity().is_none());
    Ok(())
}

#[test]
fn test_control_request_encodes_exact_v2_envelope_and_deadline() -> PlatformResult<()> {
    let request_id = "req-474";
    let request = build_control_request(
        ControlRequestContext {
            helper_identity: &helper_identity(),
            pipe_nonce: "assistant-excel-helper-nonce474",
            task_id: 474,
            session_id: 474_001,
        },
        request_id,
        ControlMessageKind::StartSession,
        workbook_payload("start_session", r"C:\work\book.xlsx"),
        Duration::from_millis(250),
    )?;
    assert_eq!(request.request.request_id.as_str(), request_id);
    assert_eq!(
        request.request.channel,
        assistant_ipc::LocalControlChannel::ExcelSaveHelperV1
    );
    let payload_text = request.request.payload.as_value().to_string();
    let value = parse(payload_text.as_bytes())?;
    let fields = value
        .as_object()
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "envelope is not an object"))?;
    assert_eq!(fields.len(), 8);
    assert_eq!(
        fields.get("schema_version").and_then(JsonValue::as_u64),
        Some(2)
    );
    assert_eq!(
        fields.get("message_kind").and_then(JsonValue::as_str),
        Some("start_session")
    );
    assert_eq!(
        fields.get("request_id").and_then(JsonValue::as_str),
        Some(request_id)
    );
    assert_eq!(fields.get("task_id").and_then(JsonValue::as_u64), Some(474));
    assert_eq!(
        fields.get("session_id").and_then(JsonValue::as_u64),
        Some(474_001)
    );
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| PlatformError::new(ErrorCode::Fatal, error.to_string()))?
        .as_secs();
    let deadline = fields
        .get("request_deadline_utc")
        .and_then(JsonValue::as_u64)
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "deadline missing"))?;
    assert!(deadline > now);
    assert!(deadline <= now.saturating_add(2));
    let identity = fields
        .get("helper_identity")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "helper identity missing"))?;
    assert_eq!(
        identity.get("process_id").and_then(JsonValue::as_u64),
        Some(4_474)
    );
    assert_eq!(
        identity.get("pipe_nonce").and_then(JsonValue::as_str),
        Some("assistant-excel-helper-nonce474")
    );
    Ok(())
}

#[test]
fn test_control_request_rejects_invalid_bound_fields() -> PlatformResult<()> {
    let identity = helper_identity();
    for (request_id, task_id, session_id, nonce, payload) in [
        (
            "bad id",
            1,
            1,
            "nonce",
            workbook_payload("start_session", r"C:\work\book.xlsx"),
        ),
        (
            "req-1",
            0,
            1,
            "nonce",
            workbook_payload("start_session", r"C:\work\book.xlsx"),
        ),
        (
            "req-1",
            1,
            0,
            "nonce",
            workbook_payload("start_session", r"C:\work\book.xlsx"),
        ),
        (
            "req-1",
            1,
            1,
            "bad/nonce",
            workbook_payload("start_session", r"C:\work\book.xlsx"),
        ),
        ("req-1", 1, 1, "nonce", JsonValue::Null),
    ] {
        let Err(error) = build_control_request(
            ControlRequestContext {
                helper_identity: &identity,
                pipe_nonce: nonce,
                task_id,
                session_id,
            },
            request_id,
            ControlMessageKind::StartSession,
            payload,
            Duration::from_secs(1),
        ) else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "invalid control request unexpectedly passed",
            ));
        };
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }
    Ok(())
}

#[test]
fn test_control_response_accepts_exact_open_and_save_bindings() -> PlatformResult<()> {
    let open_payload = object([
        ("operation", string("accepted")),
        ("phase", string("writing")),
        ("control_closed", JsonValue::Bool(false)),
        (
            "excel_identity",
            object([
                ("process_id", unsigned(4_475)),
                ("start_time_100ns", unsigned(44_750)),
                ("executable_path", string(r"C:\Office\EXCEL.EXE")),
            ]),
        ),
    ]);
    let open_response = control_response(&open_payload, "req-open")?;
    let open = validate_control_response(
        &open_response,
        &ResponseExpectation {
            operation: "accepted",
            phase: ExcelSaveHelperPhase::Writing,
            control_closed: false,
            extra: ResponseExtra::OpenWritable,
        },
    )?;
    assert_eq!(open.phase, ExcelSaveHelperPhase::Writing);
    assert_eq!(open.excel_identity, Some(excel_identity()));
    assert!(open.save_receipt.is_none());

    let selector = a1_selector();
    let scalar = text_scalar();
    let workbook_path = r"C:\work\book.xlsx";
    let save_payload = save_response_payload("req-save", workbook_path, &selector);
    let save_response = control_response(&save_payload, "req-save")?;
    let saved = validate_control_response(
        &save_response,
        &ResponseExpectation {
            operation: "accepted",
            phase: ExcelSaveHelperPhase::Saved,
            control_closed: false,
            extra: ResponseExtra::SaveReceipt {
                request_id: "req-save",
                workbook_path,
                selector: &selector,
                scalar: &scalar,
            },
        },
    )?;
    let receipt = saved
        .save_receipt
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "valid receipt was dropped"))?;
    assert_eq!(receipt.receipt_id(), "req-save");
    assert_eq!(receipt.workbook_path(), workbook_path);
    assert_eq!(receipt.scalar_kind(), "text");
    assert_eq!(receipt.shadow_id(), "shadow-474");
    assert_eq!(receipt.pre_file_sha256(), fingerprint("c"));
    assert_eq!(receipt.post_file_sha256(), fingerprint("d"));
    assert_eq!(receipt.shadow_file_sha256(), fingerprint("c"));
    assert_eq!(receipt.saved_at_utc(), 1_800_000_000);
    assert!(parse(receipt.as_json().as_bytes()).is_ok());
    Ok(())
}

#[test]
fn test_control_response_accepts_named_range_save_binding() -> PlatformResult<()> {
    let selector = ExcelSaveHelperSelector::NamedRange {
        name: "Target".to_owned(),
        scope: ExcelSaveHelperNamedRangeScope::Worksheet("Sheet1".to_owned()),
    };
    let scalar = text_scalar();
    let workbook_path = r"C:\work\book.xlsx";
    let payload = save_response_payload("req-named", workbook_path, &selector);
    let response = control_response(&payload, "req-named")?;
    let parsed = validate_control_response(
        &response,
        &ResponseExpectation {
            operation: "accepted",
            phase: ExcelSaveHelperPhase::Saved,
            control_closed: false,
            extra: ResponseExtra::SaveReceipt {
                request_id: "req-named",
                workbook_path,
                selector: &selector,
                scalar: &scalar,
            },
        },
    )?;
    assert!(parsed.save_receipt.is_some());
    Ok(())
}

#[test]
fn test_control_response_rejects_phase_shape_and_identity_drift() -> PlatformResult<()> {
    let selector = a1_selector();
    let scalar = text_scalar();
    let workbook_path = r"C:\work\book.xlsx";
    let base = save_response_payload("req-save", workbook_path, &selector);

    let mut wrong_phase = base.clone();
    mutate_object(&mut wrong_phase, |fields| {
        fields.insert("phase".to_owned(), string("closing"));
    })?;
    let wrong_phase_response = control_response(&wrong_phase, "req-save")?;
    let Err(phase_error) = validate_control_response(
        &wrong_phase_response,
        &ResponseExpectation {
            operation: "accepted",
            phase: ExcelSaveHelperPhase::Saved,
            control_closed: false,
            extra: ResponseExtra::SaveReceipt {
                request_id: "req-save",
                workbook_path,
                selector: &selector,
                scalar: &scalar,
            },
        },
    ) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "wrong response phase unexpectedly passed",
        ));
    };
    assert_eq!(phase_error.code(), ErrorCode::VerifyFailed);

    let mut extra_field = base;
    mutate_object(&mut extra_field, |fields| {
        fields.insert("extra".to_owned(), JsonValue::Bool(true));
    })?;
    let extra_response = control_response(&extra_field, "req-save")?;
    let Err(extra_error) = validate_control_response(
        &extra_response,
        &ResponseExpectation {
            operation: "accepted",
            phase: ExcelSaveHelperPhase::Saved,
            control_closed: false,
            extra: ResponseExtra::SaveReceipt {
                request_id: "req-save",
                workbook_path,
                selector: &selector,
                scalar: &scalar,
            },
        },
    ) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "extra response field unexpectedly passed",
        ));
    };
    assert_eq!(extra_error.code(), ErrorCode::Fatal);

    let open_missing_identity = object([
        ("operation", string("accepted")),
        ("phase", string("writing")),
        ("control_closed", JsonValue::Bool(false)),
    ]);
    let open_missing_response = control_response(&open_missing_identity, "req-open")?;
    let Err(identity_error) = validate_control_response(
        &open_missing_response,
        &ResponseExpectation {
            operation: "accepted",
            phase: ExcelSaveHelperPhase::Writing,
            control_closed: false,
            extra: ResponseExtra::OpenWritable,
        },
    ) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "open response without identity unexpectedly passed",
        ));
    };
    assert_eq!(identity_error.code(), ErrorCode::Fatal);
    Ok(())
}

#[test]
fn test_save_receipt_rejects_binding_digest_and_range_drift() -> PlatformResult<()> {
    let selector = a1_selector();
    let scalar = text_scalar();
    let workbook_path = r"C:\work\book.xlsx";
    let base = save_response_payload("req-save", workbook_path, &selector);

    let mutations: Vec<(&str, JsonValue)> = vec![
        ("receipt_id", string("other-request")),
        ("workbook_path", string(r"C:\work\other.xlsx")),
        ("scalar_kind", string("number")),
        ("scalar_readback_verified", JsonValue::Bool(false)),
        ("shadow_file_sha256", string(fingerprint("e"))),
        ("post_file_sha256", string("not-a-fingerprint")),
    ];
    for (field, replacement) in mutations {
        let mut payload = base.clone();
        mutate_object(&mut payload, |fields| {
            if let Some(JsonValue::Object(receipt)) = fields.get_mut("save_receipt") {
                receipt.insert(field.to_owned(), replacement.clone());
            }
        })?;
        let response = control_response(&payload, "req-save")?;
        let Err(error) = validate_control_response(
            &response,
            &ResponseExpectation {
                operation: "accepted",
                phase: ExcelSaveHelperPhase::Saved,
                control_closed: false,
                extra: ResponseExtra::SaveReceipt {
                    request_id: "req-save",
                    workbook_path,
                    selector: &selector,
                    scalar: &scalar,
                },
            },
        ) else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                format!("receipt drift for {field} unexpectedly passed"),
            ));
        };
        assert_eq!(error.code(), ErrorCode::VerifyFailed, "field {field}");
    }

    let mut bad_range = base;
    mutate_object(&mut bad_range, |fields| {
        if let Some(JsonValue::Object(receipt)) = fields.get_mut("save_receipt")
            && let Some(JsonValue::Object(range)) = receipt.get_mut("resolved_range")
        {
            range.insert("rows".to_owned(), unsigned(2));
        }
    })?;
    let response = control_response(&bad_range, "req-save")?;
    let Err(error) = validate_control_response(
        &response,
        &ResponseExpectation {
            operation: "accepted",
            phase: ExcelSaveHelperPhase::Saved,
            control_closed: false,
            extra: ResponseExtra::SaveReceipt {
                request_id: "req-save",
                workbook_path,
                selector: &selector,
                scalar: &scalar,
            },
        },
    ) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "receipt range metric drift unexpectedly passed",
        ));
    };
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    Ok(())
}

#[test]
fn test_excel_t22_session_token_is_bounded_unique_and_cryptographic() -> PlatformResult<()> {
    let first = generate_excel_t22_session_token()?;
    let second = generate_excel_t22_session_token()?;
    assert!((32..=128).contains(&first.len()));
    assert!(
        first
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    );
    assert_ne!(first, second);
    Ok(())
}

#[test]
fn test_control_close_error_is_always_fatal() {
    let source = PlatformError::new(ErrorCode::PlatformPermission, "access is denied");
    let error = map_control_close_error(&source);
    assert_eq!(error.code(), ErrorCode::Fatal);
    assert!(error.message().contains("active helper pipe close failed"));
}
