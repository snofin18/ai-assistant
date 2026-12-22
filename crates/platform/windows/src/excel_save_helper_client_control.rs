//! Authenticated local-control transport and exact response dispatch for the Host client.
//!
//! Responsibilities:
//! - encode the fixed v2 control envelope with helper identity, request id, and deadline;
//! - perform at most one in-flight request over one authenticated `NamedPipe`;
//! - validate correlated top-level phases, operation fields, and Excel identity.
//!
//! Boundaries:
//! - no process launch, root validation, Excel/COM, or public Tool surface;
//! - no retry onto a second pipe/helper and no fallback for malformed responses.

use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use assistant_ipc::{
    IpcError, LocalControlRequest, LocalControlResponse, NamedPipeTransport, Transport,
    WireMessage, client_handshake, local_control_excel_save_helper_capability,
    local_control_excel_save_helper_is_negotiated,
};
use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::cdp::{JsonValue, encode, object, parse, string, unsigned};
use crate::excel_save_helper_client_payload::{ExcelSaveHelperScalar, ExcelSaveHelperSelector};
use crate::excel_save_helper_client_receipt::{ExcelSaveHelperSaveReceipt, parse_save_receipt};
use crate::excel_save_helper_client_validation::{
    exact_fields, invalid_request, invalid_response, required_bool, required_string, required_u64,
    required_value, verify_error,
};
use crate::excel_save_helper_supervisor::ProcessIdentity;

const CONTROL_SCHEMA_VERSION: u64 = 2;
const MAX_REQUEST_ID_BYTES: usize = 64;
const MAX_PIPE_NONCE_BYTES: usize = 128;
const MAX_EXECUTABLE_PATH_BYTES: usize = 32_768;
const MAX_CONTROL_PAYLOAD_BYTES: usize = 262_144;
const MAX_CONTROL_ENVELOPE_BYTES: usize = MAX_CONTROL_PAYLOAD_BYTES + 65_536;
const MAX_TIMEOUT_MS: u64 = 30_000;

/// Stable helper lifecycle phase returned by the authenticated control channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExcelSaveHelperPhase {
    /// Helper control session is being established.
    Starting,
    /// Control session is bound and no Excel workbook is open yet.
    Open,
    /// Helper owns a writable Excel workbook and may accept a scalar save.
    Writing,
    /// One scalar save completed and its receipt is retained.
    Saved,
    /// The verified shadow was deleted through rollback or finalize.
    Closing,
    /// Helper-owned Excel cleanup completed and the helper is exiting.
    Terminal,
}

impl ExcelSaveHelperPhase {
    fn parse(value: &str) -> PlatformResult<Self> {
        match value {
            "starting" => Ok(Self::Starting),
            "open" => Ok(Self::Open),
            "writing" => Ok(Self::Writing),
            "saved" => Ok(Self::Saved),
            "closing" => Ok(Self::Closing),
            "terminal" => Ok(Self::Terminal),
            _ => Err(invalid_response(format!(
                "helper response phase is unknown: {value}"
            ))),
        }
    }

    /// Return the stable lowercase journal/response phase label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Open => "open",
            Self::Writing => "writing",
            Self::Saved => "saved",
            Self::Closing => "closing",
            Self::Terminal => "terminal",
        }
    }
}

/// Closed v2 helper control message kinds accepted by the Host client.
#[derive(Clone, Copy)]
pub enum ControlMessageKind {
    StartSession,
    OpenWritable,
    ExecuteScalarSave,
    Rollback,
    FinalizeSaved,
    Heartbeat,
    Close,
    Shutdown,
}

impl ControlMessageKind {
    /// Return the stable lowercase wire label for this message kind.
    pub const fn label(self) -> &'static str {
        match self {
            Self::StartSession => "start_session",
            Self::OpenWritable => "open_writable",
            Self::ExecuteScalarSave => "execute_scalar_save",
            Self::Rollback => "rollback",
            Self::FinalizeSaved => "finalize_saved",
            Self::Heartbeat => "heartbeat",
            Self::Close => "close",
            Self::Shutdown => "shutdown",
        }
    }
}

/// One encoded local-control request plus its absolute client deadline.
pub struct ControlRequestEnvelope {
    /// Validated authenticated local-control request ready for `NamedPipeTransport`.
    pub request: LocalControlRequest,
    /// Absolute monotonic deadline shared by send, receive, and response checks.
    pub deadline: Instant,
}

/// Operation-specific extra fields required by one helper response.
pub enum ResponseExtra<'value> {
    /// No operation-specific extra field is allowed.
    None,
    /// `open_writable` must return one complete Excel identity.
    OpenWritable,
    /// `execute_scalar_save` must return one request-bound save receipt.
    SaveReceipt {
        /// Request id expected in `receipt_id`.
        request_id: &'value str,
        /// Canonical workbook path expected in the receipt.
        workbook_path: &'value str,
        /// Selector bound into `resolved_range`.
        selector: &'value ExcelSaveHelperSelector,
        /// Scalar value bound into `scalar_kind`.
        scalar: &'value ExcelSaveHelperScalar,
    },
}

/// Expected operation, phase, control state, and extra fields for one response.
pub struct ResponseExpectation<'value> {
    /// Exact `operation` string required in the response payload.
    pub operation: &'static str,
    /// Exact lifecycle phase required after the accepted transition.
    pub phase: ExcelSaveHelperPhase,
    /// Exact expected `control_closed` flag.
    pub control_closed: bool,
    /// Operation-specific response fields that must be present or absent.
    pub extra: ResponseExtra<'value>,
}

/// Validated top-level control response returned to the client lifecycle.
pub struct ParsedControlResponse {
    /// Validated lifecycle phase reported by the helper.
    pub phase: ExcelSaveHelperPhase,
    /// Whether the helper closed control-only on this response.
    pub control_closed: bool,
    /// Complete Excel identity returned only by `open_writable`.
    pub excel_identity: Option<ProcessIdentity>,
    /// Validated save receipt returned only by `execute_scalar_save`.
    pub save_receipt: Option<ExcelSaveHelperSaveReceipt>,
}

/// One authenticated local-control connection with a single in-flight request slot.
pub struct LocalControlClient {
    transport: NamedPipeTransport,
    in_flight: bool,
}

impl LocalControlClient {
    /// Connect to one helper pipe and complete the authenticated capability handshake.
    ///
    /// Returns mapped `PlatformError` values for transport, authentication,
    /// timeout, or capability negotiation failure. This has connection side
    /// effects and must be called once per helper launch.
    pub fn connect_and_handshake(
        pipe_name: &str,
        token: &str,
        timeout: Duration,
    ) -> PlatformResult<Self> {
        let mut transport = NamedPipeTransport::client(pipe_name)
            .map_err(|error| map_ipc_error("create helper pipe client", &error))?;
        transport
            .connect(timeout)
            .map_err(|error| map_ipc_error("connect helper pipe", &error))?;
        let capability = local_control_excel_save_helper_capability()
            .map_err(|error| map_ipc_error("build helper capability", &error))?;
        let requested = vec![capability];
        let hello = client_handshake(&mut transport, token, requested.clone(), timeout)
            .map_err(|error| map_ipc_error("authenticate helper pipe", &error))?;
        if !local_control_excel_save_helper_is_negotiated(&requested, &hello.capabilities) {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "helper handshake did not negotiate the authenticated Excel helper capability",
            ));
        }
        Ok(Self {
            transport,
            in_flight: false,
        })
    }

    /// Send one correlated local-control request and receive its validated response.
    ///
    /// Rejects a second concurrent in-flight call, enforces the absolute deadline,
    /// and maps timeout/disconnect/transport/correlation failures to typed errors.
    /// The method consumes one response and has no retry behavior.
    pub fn request(
        &mut self,
        request: &LocalControlRequest,
        deadline: Instant,
    ) -> PlatformResult<LocalControlResponse> {
        if self.in_flight {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "Excel save-helper client already has an in-flight request",
            ));
        }
        self.in_flight = true;
        let result = self.send_and_receive(request, deadline);
        self.in_flight = false;
        result
    }

    /// Close the authenticated pipe with explicit failure reporting.
    ///
    /// This has transport side effects and is not needed after an already
    /// disconnected transport except as idempotent best-effort cleanup.
    pub fn close(&mut self) -> PlatformResult<()> {
        self.transport
            .close()
            .map_err(|error| map_ipc_error("close helper pipe", &error))
    }

    fn send_and_receive(
        &mut self,
        request: &LocalControlRequest,
        deadline: Instant,
    ) -> PlatformResult<LocalControlResponse> {
        let send_timeout = remaining_timeout(deadline, "send helper request")?;
        self.transport
            .send(
                &WireMessage::LocalControlRequest(request.clone()),
                send_timeout,
            )
            .map_err(|error| map_ipc_error("send helper request", &error))?;
        let receive_timeout = remaining_timeout(deadline, "receive helper response")?;
        let message = self
            .transport
            .recv(receive_timeout)
            .map_err(|error| map_ipc_error("receive helper response", &error))?;
        let WireMessage::LocalControlResponse(response) = message else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                format!(
                    "helper returned unexpected IPC message kind {}",
                    message.kind()
                ),
            ));
        };
        response
            .validate_for_request(request)
            .map_err(|error| map_ipc_error("validate helper response correlation", &error))?;
        if Instant::now() > deadline {
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "helper response arrived after its absolute deadline",
            ));
        }
        Ok(response)
    }
}

#[derive(Clone, Copy)]
/// Immutable identity/session context bound into one outgoing control envelope.
pub struct ControlRequestContext<'value> {
    /// Captured complete helper identity.
    pub helper_identity: &'value ProcessIdentity,
    /// Pipe nonce value expected by the helper control session.
    pub pipe_nonce: &'value str,
    /// Non-zero task identifier.
    pub task_id: u64,
    /// Non-zero session identifier.
    pub session_id: u64,
}

/// Build one exact authenticated local-control request with a unique id and deadline.
///
/// Returns `ToolInvalidArgs` for invalid identity/id/payload/timeout context and
/// `Fatal` for deadline/clock or wire-encoding failures. This function is pure
/// apart from reading the system clock.
pub fn build_control_request(
    context: ControlRequestContext<'_>,
    request_id: &str,
    kind: ControlMessageKind,
    payload: JsonValue,
    timeout: Duration,
) -> PlatformResult<ControlRequestEnvelope> {
    validate_control_request_context(&context, request_id, timeout)?;
    let (deadline, request_deadline_utc) = deadline_from_timeout(timeout)?;
    let envelope =
        build_control_envelope(&context, request_id, kind, payload, request_deadline_utc)?;
    let request = decode_local_control_request(&envelope, request_id)?;
    Ok(ControlRequestEnvelope { request, deadline })
}

fn validate_control_request_context(
    context: &ControlRequestContext<'_>,
    request_id: &str,
    timeout: Duration,
) -> PlatformResult<()> {
    context
        .helper_identity
        .validate("helper")
        .map_err(|error| invalid_request(error.message().to_owned()))?;
    if context.pipe_nonce.is_empty()
        || context.pipe_nonce.len() > MAX_PIPE_NONCE_BYTES
        || !context
            .pipe_nonce
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(invalid_request("helper pipe nonce is invalid"));
    }
    validate_request_id(request_id)?;
    if context.task_id == 0 || context.session_id == 0 {
        return Err(invalid_request(
            "helper task and session ids must be non-zero",
        ));
    }
    let timeout_ms = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);
    if timeout_ms == 0 || timeout_ms > MAX_TIMEOUT_MS {
        return Err(invalid_request(
            "helper request timeout is outside its fixed bound",
        ));
    }
    Ok(())
}

fn deadline_from_timeout(timeout: Duration) -> PlatformResult<(Instant, u64)> {
    let timeout_ms = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);
    let now_utc = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("system clock is before the Unix epoch: {error}"),
            )
        })?
        .as_secs();
    let deadline_seconds = timeout_ms.saturating_add(999) / 1_000;
    let request_deadline_utc = now_utc
        .checked_add(deadline_seconds)
        .filter(|deadline| *deadline > now_utc)
        .ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "helper request deadline overflowed")
        })?;
    Ok((Instant::now() + timeout, request_deadline_utc))
}

fn build_control_envelope(
    context: &ControlRequestContext<'_>,
    request_id: &str,
    kind: ControlMessageKind,
    payload: JsonValue,
    request_deadline_utc: u64,
) -> PlatformResult<JsonValue> {
    if payload.as_object().is_none() {
        return Err(invalid_request(
            "helper control payload must be a JSON object",
        ));
    }
    if encode(&payload).len() > MAX_CONTROL_PAYLOAD_BYTES {
        return Err(invalid_request(
            "helper control payload exceeds its fixed bound",
        ));
    }
    let envelope = object([
        ("schema_version", unsigned(CONTROL_SCHEMA_VERSION)),
        ("message_kind", string(kind.label())),
        ("request_id", string(request_id)),
        ("task_id", unsigned(context.task_id)),
        ("session_id", unsigned(context.session_id)),
        ("request_deadline_utc", unsigned(request_deadline_utc)),
        (
            "helper_identity",
            object([
                (
                    "process_id",
                    unsigned(u64::from(context.helper_identity.process_id)),
                ),
                (
                    "start_time_100ns",
                    unsigned(context.helper_identity.start_time_100ns),
                ),
                (
                    "executable_path",
                    string(context.helper_identity.executable_path.clone()),
                ),
                ("pipe_nonce", string(context.pipe_nonce)),
            ]),
        ),
        ("payload", payload),
    ]);
    if encode(&envelope).len() > MAX_CONTROL_ENVELOPE_BYTES {
        return Err(invalid_request(
            "helper control envelope exceeds its fixed bound",
        ));
    }
    Ok(envelope)
}

fn decode_local_control_request(
    envelope: &JsonValue,
    request_id: &str,
) -> PlatformResult<LocalControlRequest> {
    let request_id_json = encode(&string(request_id));
    let envelope_json = encode(envelope);
    let wire_json = format!(
        r#"{{"LocalControlRequest":{{"channel":"excel_save_helper_v1","request_id":{request_id_json},"payload":{envelope_json}}}}}"#
    );
    let message = WireMessage::from_json(wire_json.as_bytes())
        .map_err(|error| map_ipc_error("build helper control request", &error))?;
    let WireMessage::LocalControlRequest(request) = message else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "constructed helper control message was not LocalControlRequest",
        ));
    };
    Ok(request)
}

/// Validate one correlated helper response against its expected transition.
///
/// Enforces exact top-level fields, operation/phase/control flags, optional Excel
/// identity, and request-bound save receipt. Returns `Fatal` for malformed shapes
/// and `VerifyFailed` for semantic response drift; it has no side effects.
pub fn validate_control_response(
    response: &LocalControlResponse,
    expectation: &ResponseExpectation<'_>,
) -> PlatformResult<ParsedControlResponse> {
    let payload_text = response.payload.as_value().to_string();
    let payload = parse(payload_text.as_bytes())?;
    let fields = payload
        .as_object()
        .ok_or_else(|| invalid_response("helper response payload is not an object"))?;
    validate_response_fields(fields, &expectation.extra)?;
    let operation = required_string(fields, "operation", "helper response")?;
    if operation != expectation.operation {
        return Err(verify_error(format!(
            "helper response operation {operation} did not match expected {}",
            expectation.operation
        )));
    }
    let phase = ExcelSaveHelperPhase::parse(required_string(fields, "phase", "helper response")?)?;
    if phase != expectation.phase {
        return Err(verify_error(format!(
            "helper response phase {} did not match expected {}",
            phase.label(),
            expectation.phase.label()
        )));
    }
    let control_closed = required_bool(fields, "control_closed", "helper response")?;
    if control_closed != expectation.control_closed {
        return Err(verify_error(
            "helper response control_closed flag drifted from the expected transition",
        ));
    }
    match &expectation.extra {
        ResponseExtra::None => Ok(ParsedControlResponse {
            phase,
            control_closed,
            excel_identity: None,
            save_receipt: None,
        }),
        ResponseExtra::OpenWritable => {
            let identity =
                parse_excel_identity(required_value(fields, "excel_identity", "helper response")?)?;
            Ok(ParsedControlResponse {
                phase,
                control_closed,
                excel_identity: Some(identity),
                save_receipt: None,
            })
        }
        ResponseExtra::SaveReceipt {
            request_id,
            workbook_path,
            selector,
            scalar,
        } => {
            let receipt = parse_save_receipt(
                required_value(fields, "save_receipt", "helper response")?,
                request_id,
                workbook_path,
                selector,
                scalar,
            )?;
            Ok(ParsedControlResponse {
                phase,
                control_closed,
                excel_identity: None,
                save_receipt: Some(receipt),
            })
        }
    }
}

fn validate_response_fields(
    fields: &BTreeMap<String, JsonValue>,
    extra: &ResponseExtra<'_>,
) -> PlatformResult<()> {
    let expected_count = match extra {
        ResponseExtra::None => 3,
        ResponseExtra::OpenWritable | ResponseExtra::SaveReceipt { .. } => 4,
    };
    if fields.len() != expected_count
        || !fields.contains_key("operation")
        || !fields.contains_key("phase")
        || !fields.contains_key("control_closed")
    {
        return Err(invalid_response(
            "helper response does not match its exact field set",
        ));
    }
    match extra {
        ResponseExtra::None => {
            if fields.contains_key("excel_identity") || fields.contains_key("save_receipt") {
                return Err(invalid_response(
                    "helper response included an unexpected operation-specific field",
                ));
            }
        }
        ResponseExtra::OpenWritable => {
            if !fields.contains_key("excel_identity") || fields.contains_key("save_receipt") {
                return Err(invalid_response(
                    "open_writable response must contain only excel_identity as its extra field",
                ));
            }
        }
        ResponseExtra::SaveReceipt { .. } => {
            if !fields.contains_key("save_receipt") || fields.contains_key("excel_identity") {
                return Err(invalid_response(
                    "execute_scalar_save response must contain only save_receipt as its extra field",
                ));
            }
        }
    }
    Ok(())
}

fn parse_excel_identity(value: &JsonValue) -> PlatformResult<ProcessIdentity> {
    let fields = exact_fields(
        value,
        &["process_id", "start_time_100ns", "executable_path"],
        "helper response Excel identity",
    )?;
    let process_id = u32::try_from(required_u64(fields, "process_id", "Excel identity")?)
        .map_err(|_| invalid_response("Excel process id exceeds u32"))?;
    let identity = ProcessIdentity {
        process_id,
        start_time_100ns: required_u64(fields, "start_time_100ns", "Excel identity")?,
        executable_path: required_string(fields, "executable_path", "Excel identity")?.to_owned(),
    };
    if identity.process_id == 0
        || identity.start_time_100ns == 0
        || identity.executable_path.is_empty()
        || identity.executable_path.len() > MAX_EXECUTABLE_PATH_BYTES
        || identity.executable_path.contains('\0')
        || !std::path::Path::new(&identity.executable_path).is_absolute()
    {
        return Err(invalid_response(
            "helper response Excel identity is incomplete or exceeds its bound",
        ));
    }
    Ok(identity)
}

fn validate_request_id(request_id: &str) -> PlatformResult<()> {
    if request_id.is_empty()
        || request_id.len() > MAX_REQUEST_ID_BYTES
        || !request_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(invalid_request(
            "helper request id is empty, too long, or contains invalid bytes",
        ));
    }
    Ok(())
}

fn remaining_timeout(deadline: Instant, operation: &'static str) -> PlatformResult<Duration> {
    let now = Instant::now();
    if now >= deadline {
        return Err(PlatformError::new(
            ErrorCode::TargetUnresponsive,
            format!("Excel save-helper {operation} exceeded its absolute deadline"),
        ));
    }
    Ok(deadline.saturating_duration_since(now))
}

fn map_ipc_error(context: &str, error: &IpcError) -> PlatformError {
    let code = match error {
        IpcError::Timeout { .. } | IpcError::Disconnected { .. } => ErrorCode::TargetUnresponsive,
        IpcError::UnsupportedPlatform => ErrorCode::CapabilityMissing,
        IpcError::ChecksumMismatch { .. } => ErrorCode::VerifyFailed,
        IpcError::Transport { message }
            if message.to_ascii_lowercase().contains("access is denied")
                || message.to_ascii_lowercase().contains("permission denied") =>
        {
            ErrorCode::PlatformPermission
        }
        _ => ErrorCode::Fatal,
    };
    PlatformError::new(code, format!("{context} failed: {error}"))
}
