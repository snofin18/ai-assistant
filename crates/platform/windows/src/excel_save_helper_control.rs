//! Private control envelope and durable phase journal for the Excel save helper.
//!
//! Responsibilities:
//! - parse and encode the closed ADR-0113 control-message JSON shape;
//! - bind `start_session` to a trusted helper process identity;
//! - publish each accepted lifecycle phase with create-new file semantics;
//! - allow a bounded control-only clean shutdown before Excel is owned.
//!
//! Boundaries:
//! - Excel ownership is delegated through the narrow writable-open port;
//! - no process launch, `NamedPipe` control loop, save, or rollback;
//! - no public API or production surface;
//! - no generic operation or arbitrary COM member dispatch.
//!
//! Invariants:
//! 1. message fields are exact and bounded before state changes;
//! 2. a phase journal is durable before the in-memory phase advances;
//! 3. one session can retain at most eight phase journal files;
//! 4. a control-only shutdown never publishes `terminal` or deletes early journal.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

#[cfg(test)]
use crate::cdp::empty_object;
use crate::cdp::{JsonValue, encode, object, parse, string, unsigned};
#[cfg(test)]
use crate::excel_save_helper_server::paired_excel_save_helper_runtime as pair_runtime;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

const CONTROL_SCHEMA_VERSION: u16 = 1;
const MAX_REQUEST_ID_BYTES: usize = 64;
const MAX_PIPE_NONCE_BYTES: usize = 128;
const MAX_EXECUTABLE_PATH_BYTES: usize = 32_768;
const MAX_WORKBOOK_PATH_BYTES: usize = 32_768;
const MAX_CONTROL_PAYLOAD_BYTES: usize = 262_144;
const MAX_CONTROL_ENVELOPE_BYTES: usize = MAX_CONTROL_PAYLOAD_BYTES + 65_536;
const MAX_ACCEPTED_REQUEST_IDS: usize = 64;

#[path = "excel_save_helper_control_journal.rs"]
mod journal;
#[path = "excel_save_helper_control_payload.rs"]
pub mod payload;
#[path = "excel_save_helper_control_receipt.rs"]
mod receipt;
#[path = "excel_save_helper_control_response.rs"]
mod response;

use journal::PhaseJournalStore;
#[cfg(test)]
use journal::{MAX_ACTIVE_JOURNALS_PER_SESSION, journal_io_error};
use payload::{ControlPayload, ExecuteScalarSavePayload, parse_control_payload};
pub use payload::{ExcelIdentity, encode_excel_identity};
#[cfg(test)]
pub use receipt::validate_encoded_a1_text_2x2_receipt_for_test;
pub use receipt::{
    ValidatedNamedScope, ValidatedSaveRange, ValidatedSaveReceipt, ValidatedWorksheet,
};
pub use response::{accepted_response, accepted_response_payload};

/// Narrow port through which the helper opens its own writable workbook.
///
/// The control state machine validates and journals the operation; the port is
/// solely responsible for creating/opening Excel and returning the identity
/// observed from that owned process. Implementations must fail closed rather
/// than accepting a Host-supplied identity.
pub trait WritableWorkbookOpen {
    /// Creates or opens the helper-owned writable workbook.
    fn open_writable(&mut self, workbook_path: &Path) -> PlatformResult<ExcelIdentity>;

    /// Best-effort cleanup after a post-open failure before Writing commits.
    fn cleanup_open(&mut self) -> PlatformResult<()>;

    /// Returns whether this opener observed a cleanup failure.
    ///
    /// Implementations that perform internal cleanup must set this marker when
    /// cleanup fails so the server can return its dedicated cleanup exit code.
    fn take_cleanup_incident(&mut self) -> bool {
        false
    }
}

/// Closed execution gate for one helper-owned scalar save; implements ADR-0120
/// save/evidence ordering with real COM in the helper or fail-closed tests.
pub trait ScalarSaveExecutor {
    /// Executes and verifies one already parsed scalar-save request and returns
    /// the exact ADR-0120 D3 receipt JSON object for `request_id`.
    ///
    /// The returned string must contain one compact JSON object whose
    /// `receipt_id` equals `request_id` and whose `workbook_path` equals the
    /// bound request path. The control session validates the exact shape before
    /// publishing `saved` or returning an accepted response.
    fn execute_scalar_save(
        &mut self,
        request_id: &str,
        request: &ExecuteScalarSavePayload<'_>,
        excel_identity: &ExcelIdentity,
    ) -> PlatformResult<String>;
}

/// Combined private runtime port injected into one helper control session.
pub trait ExcelSaveHelperRuntime: WritableWorkbookOpen + ScalarSaveExecutor {}
impl<T> ExcelSaveHelperRuntime for T where T: WritableWorkbookOpen + ScalarSaveExecutor {}
/// Fail-closed executor for legacy/test entries without the real COM adapter.
#[cfg(test)]
pub struct UnavailableScalarSaveExecutor;

#[cfg(test)]
impl ScalarSaveExecutor for UnavailableScalarSaveExecutor {
    fn execute_scalar_save(
        &mut self,
        _request_id: &str,
        _request: &ExecuteScalarSavePayload<'_>,
        _excel_identity: &ExcelIdentity,
    ) -> PlatformResult<String> {
        Err(PlatformError::new(
            ErrorCode::CapabilityMissing,
            "Excel scalar-save executor is not available",
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MessageKind {
    StartSession,
    OpenWritable,
    ExecuteScalarSave,
    Rollback,
    Heartbeat,
    Close,
    Shutdown,
}

impl MessageKind {
    fn parse(raw: &str) -> PlatformResult<Self> {
        match raw {
            "start_session" => Ok(Self::StartSession),
            "open_writable" => Ok(Self::OpenWritable),
            "execute_scalar_save" => Ok(Self::ExecuteScalarSave),
            "rollback" => Ok(Self::Rollback),
            "heartbeat" => Ok(Self::Heartbeat),
            "close" => Ok(Self::Close),
            "shutdown" => Ok(Self::Shutdown),
            "run" | "exec" | "shell" | "powershell" | "macro" | "vba" | "raw_dispatch"
            | "invoke_member" => Err(PlatformError::new(
                ErrorCode::PolicyDenied,
                format!("Excel save helper rejected forbidden operation: {raw}"),
            )),
            _ => Err(control_invalid(format!(
                "unknown Excel save helper message kind: {raw}"
            ))),
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::StartSession => "start_session",
            Self::OpenWritable => "open_writable",
            Self::ExecuteScalarSave => "execute_scalar_save",
            Self::Rollback => "rollback",
            Self::Heartbeat => "heartbeat",
            Self::Close => "close",
            Self::Shutdown => "shutdown",
        }
    }
}

/// Durable Excel helper lifecycle phase.
///
/// `Starting` and `Open` may carry a null Excel identity. `Writing`, `Saved`,
/// `Closing`, and `Terminal` require a complete Excel identity. The value has
/// no side effects; phase transitions are validated by `ControlSession`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Open,
    Writing,
    Saved,
    Closing,
    Terminal,
}

impl Phase {
    const fn as_str(self) -> &'static str {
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct HelperIdentity {
    process_id: u32,
    start_time_100ns: u64,
    executable_path: String,
    pipe_nonce: String,
}

impl HelperIdentity {
    fn validate(&self) -> PlatformResult<()> {
        if self.process_id == 0
            || self.start_time_100ns == 0
            || self.executable_path.is_empty()
            || self.executable_path.len() > MAX_EXECUTABLE_PATH_BYTES
            || self.executable_path.contains('\0')
            || !Path::new(&self.executable_path).is_absolute()
            || self.pipe_nonce.is_empty()
            || self.pipe_nonce.len() > MAX_PIPE_NONCE_BYTES
            || !self
                .pipe_nonce
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(control_invalid(
                "Excel save helper identity is incomplete or exceeds its bound",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
/// Exact, bounded control message received from the authenticated helper peer.
///
/// Construction validates all fields, identity, deadline, and payload bounds.
/// Parsing is read-only; accepted messages may publish a journal only through
/// `ControlSession::accept`.
pub struct ControlEnvelope {
    schema_version: u16,
    message_kind: MessageKind,
    request_id: String,
    task_id: u64,
    session_id: u64,
    request_deadline_utc: u64,
    helper_identity: HelperIdentity,
    payload: JsonValue,
}

impl ControlEnvelope {
    pub(super) fn parse(input: &[u8], now_utc: u64) -> PlatformResult<Self> {
        if input.is_empty() || input.len() > MAX_CONTROL_ENVELOPE_BYTES {
            return Err(control_invalid(
                "Excel save helper control envelope is empty or exceeds its bound",
            ));
        }
        let value = parse(input)?;
        let fields = exact_object(
            &value,
            &[
                "schema_version",
                "message_kind",
                "request_id",
                "task_id",
                "session_id",
                "request_deadline_utc",
                "helper_identity",
                "payload",
            ],
            "Excel save helper control envelope",
        )?;
        let schema_version = u16::try_from(required_u64(fields, "schema_version")?)
            .map_err(|_| control_invalid("Excel save helper schema version exceeds u16"))?;
        let message_kind = MessageKind::parse(required_string(fields, "message_kind")?)?;
        let request_id = required_string(fields, "request_id")?.to_owned();
        let task_id = required_u64(fields, "task_id")?;
        let session_id = required_u64(fields, "session_id")?;
        let request_deadline_utc = required_u64(fields, "request_deadline_utc")?;
        let helper_identity = parse_helper_identity(required_value(fields, "helper_identity")?)?;
        let payload = required_value(fields, "payload")?.clone();
        if payload.as_object().is_none() {
            return Err(control_invalid(
                "Excel save helper control payload must be a JSON object",
            ));
        }
        let envelope = Self {
            schema_version,
            message_kind,
            request_id,
            task_id,
            session_id,
            request_deadline_utc,
            helper_identity,
            payload,
        };
        envelope.validate(now_utc)?;
        Ok(envelope)
    }

    #[cfg(test)]
    fn encode(&self) -> String {
        encode(&object([
            ("schema_version", unsigned(u64::from(self.schema_version))),
            ("message_kind", string(self.message_kind.as_str())),
            ("request_id", string(self.request_id.clone())),
            ("task_id", unsigned(self.task_id)),
            ("session_id", unsigned(self.session_id)),
            ("request_deadline_utc", unsigned(self.request_deadline_utc)),
            (
                "helper_identity",
                encode_helper_identity(&self.helper_identity),
            ),
            ("payload", self.payload.clone()),
        ]))
    }

    fn validate(&self, now_utc: u64) -> PlatformResult<()> {
        if self.schema_version != CONTROL_SCHEMA_VERSION {
            return Err(control_invalid(
                "Excel save helper schema version does not match",
            ));
        }
        if self.task_id == 0 {
            return Err(control_invalid(
                "Excel save helper task id must be non-zero",
            ));
        }
        if self.session_id == 0 {
            return Err(control_invalid(
                "Excel save helper session id must be non-zero",
            ));
        }
        if self.request_id.is_empty()
            || self.request_id.len() > MAX_REQUEST_ID_BYTES
            || !self
                .request_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(control_invalid(
                "Excel save helper request id is empty, too long, or contains invalid bytes",
            ));
        }
        if self.request_deadline_utc <= now_utc {
            return Err(control_invalid("Excel save helper request has expired"));
        }
        if encode(&self.payload).len() > MAX_CONTROL_PAYLOAD_BYTES {
            return Err(control_invalid(
                "Excel save helper control payload exceeds its bound",
            ));
        }
        self.helper_identity.validate()
    }
}

fn encode_helper_identity(identity: &HelperIdentity) -> JsonValue {
    object([
        ("process_id", unsigned(u64::from(identity.process_id))),
        ("start_time_100ns", unsigned(identity.start_time_100ns)),
        ("executable_path", string(identity.executable_path.clone())),
        ("pipe_nonce", string(identity.pipe_nonce.clone())),
    ])
}

fn parse_helper_identity(value: &JsonValue) -> PlatformResult<HelperIdentity> {
    let fields = exact_object(
        value,
        &[
            "process_id",
            "start_time_100ns",
            "executable_path",
            "pipe_nonce",
        ],
        "Excel save helper identity",
    )?;
    let process_id = u32::try_from(required_u64(fields, "process_id")?)
        .map_err(|_| control_invalid("Excel save helper process id exceeds u32"))?;
    let identity = HelperIdentity {
        process_id,
        start_time_100ns: required_u64(fields, "start_time_100ns")?,
        executable_path: required_string(fields, "executable_path")?.to_owned(),
        pipe_nonce: required_string(fields, "pipe_nonce")?.to_owned(),
    };
    identity.validate()?;
    Ok(identity)
}

struct JournalBinding<'a> {
    request_id: &'a str,
    task_id: u64,
    session_id: u64,
    helper_identity: &'a HelperIdentity,
    workbook_path: &'a str,
    excel_identity: Option<&'a ExcelIdentity>,
    deadline_utc: u64,
    save_receipt: Option<&'a ValidatedSaveReceipt>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BoundSession {
    schema_version: u16,
    task_id: u64,
    session_id: u64,
    helper_identity: HelperIdentity,
    workbook_path: String,
}

impl BoundSession {
    fn from_envelope(envelope: &ControlEnvelope, workbook_path: String) -> Self {
        Self {
            schema_version: envelope.schema_version,
            task_id: envelope.task_id,
            session_id: envelope.session_id,
            helper_identity: envelope.helper_identity.clone(),
            workbook_path,
        }
    }

    fn matches(&self, envelope: &ControlEnvelope) -> bool {
        self.schema_version == envelope.schema_version
            && self.task_id == envelope.task_id
            && self.session_id == envelope.session_id
            && self.helper_identity == envelope.helper_identity
    }
}

/// Single-helper control state and its bounded phase journal.
///
/// The trusted helper identity is fixed at construction. `accept` validates
/// one envelope before publishing any durable phase, and a control-only
/// shutdown is terminal for the in-memory loop without writing `terminal`.
pub struct ControlSession {
    phase: Phase,
    trusted_helper_identity: HelperIdentity,
    bound_session: Option<BoundSession>,
    excel_identity: Option<ExcelIdentity>,
    runtime: Box<dyn ExcelSaveHelperRuntime>,
    open_writable_attempted: bool,
    control_closed: bool,
    cleanup_incident: bool,
    accepted_request_ids: VecDeque<String>,
    last_save_receipt: Option<ValidatedSaveReceipt>,
    journal: PhaseJournalStore,
}

impl ControlSession {
    #[cfg(test)]
    fn new(
        trusted_helper_identity: HelperIdentity,
        journal: PhaseJournalStore,
        writable_open: Box<dyn WritableWorkbookOpen>,
        scalar_save: Box<dyn ScalarSaveExecutor>,
    ) -> PlatformResult<Self> {
        Self::new_with_runtime(
            trusted_helper_identity,
            journal,
            pair_runtime(writable_open, scalar_save),
        )
    }
    fn new_with_runtime(
        trusted_helper_identity: HelperIdentity,
        journal: PhaseJournalStore,
        runtime: Box<dyn ExcelSaveHelperRuntime>,
    ) -> PlatformResult<Self> {
        trusted_helper_identity.validate()?;
        Ok(Self {
            phase: Phase::Starting,
            trusted_helper_identity,
            bound_session: None,
            excel_identity: None,
            runtime,
            open_writable_attempted: false,
            control_closed: false,
            cleanup_incident: false,
            accepted_request_ids: VecDeque::new(),
            last_save_receipt: None,
            journal,
        })
    }

    /// Creates a process-owned session around the injected private runtime.
    pub fn new_for_process_with_runtime(
        pipe_nonce: String,
        journal_root: PathBuf,
        runtime: Box<dyn ExcelSaveHelperRuntime>,
    ) -> PlatformResult<Self> {
        let identity = HelperIdentity {
            process_id: std::process::id(),
            start_time_100ns: current_process_start_time_100ns()?,
            executable_path: std::env::current_exe()
                .map_err(|error| {
                    PlatformError::new(
                        ErrorCode::Fatal,
                        format!("current helper executable path is unavailable: {error}"),
                    )
                })?
                .to_string_lossy()
                .into_owned(),
            pipe_nonce,
        };
        Self::new_with_runtime(identity, PhaseJournalStore::new(journal_root)?, runtime)
    }

    fn validate_request_sequence(&self, envelope: &ControlEnvelope) -> PlatformResult<()> {
        if self.control_closed {
            return Err(control_invalid(
                "Excel save helper received a request after control-only clean shutdown",
            ));
        }
        if self
            .accepted_request_ids
            .iter()
            .any(|accepted| accepted == &envelope.request_id)
        {
            return Err(control_invalid(format!(
                "duplicate Excel save helper request id: {}",
                envelope.request_id
            )));
        }
        if self.accepted_request_ids.len() >= MAX_ACCEPTED_REQUEST_IDS {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "Excel save helper request-id window is full",
            ));
        }
        match (envelope.message_kind, self.bound_session.as_ref()) {
            (MessageKind::StartSession, None) if self.phase == Phase::Starting => {}
            (MessageKind::StartSession, _) => {
                return Err(control_invalid(
                    "Excel save helper start_session is only valid once at starting",
                ));
            }
            (_, Some(session)) if session.matches(envelope) => {}
            (_, Some(_)) => {
                return Err(control_invalid(
                    "Excel save helper request drifted from its bound session identity",
                ));
            }
            (_, None) => {
                return Err(control_invalid(
                    "Excel save helper request arrived before start_session",
                ));
            }
        }
        if envelope.helper_identity != self.trusted_helper_identity {
            return Err(control_invalid(
                "Excel save helper request identity does not match the trusted IPC peer",
            ));
        }
        Ok(())
    }

    fn resolve_journal_values(
        &self,
        envelope: &ControlEnvelope,
        payload: &ControlPayload<'_>,
    ) -> PlatformResult<(String, Option<ExcelIdentity>)> {
        match (payload, self.bound_session.as_ref()) {
            (ControlPayload::StartSession { workbook_path }, None) => {
                Ok(((*workbook_path).to_owned(), None))
            }
            (_, Some(bound)) => {
                let excel_identity = if envelope.message_kind == MessageKind::Heartbeat {
                    self.excel_identity.clone()
                } else {
                    Some(self.excel_identity.clone().ok_or_else(|| {
                        control_invalid("Excel save helper request requires a bound Excel identity")
                    })?)
                };
                Ok((bound.workbook_path.clone(), excel_identity))
            }
            (_, None) => Err(control_invalid(
                "Excel save helper request arrived before start_session",
            )),
        }
    }

    fn validate_payload_binding(&self, payload: &ControlPayload<'_>) -> PlatformResult<()> {
        let ControlPayload::ExecuteScalarSave(save) = payload else {
            return Ok(());
        };
        let bound = self.bound_session.as_ref().ok_or_else(|| {
            control_invalid("Excel save helper request arrived before start_session")
        })?;
        if bound.workbook_path != save.workbook_path {
            return Err(control_invalid(
                "Excel save helper execute_scalar_save workbook path drifted from start_session",
            ));
        }
        Ok(())
    }

    fn open_writable_path<'path>(
        &self,
        payload: &ControlPayload<'path>,
    ) -> PlatformResult<&'path str> {
        let ControlPayload::OpenWritable { workbook_path } = payload else {
            return Err(control_invalid(
                "Excel save helper open_writable payload is missing",
            ));
        };
        let bound = self.bound_session.as_ref().ok_or_else(|| {
            control_invalid("Excel save helper request arrived before start_session")
        })?;
        if bound.workbook_path != *workbook_path {
            return Err(control_invalid(
                "Excel save helper open_writable workbook path drifted from start_session",
            ));
        }
        Ok(workbook_path)
    }

    fn open_writable_for_request(
        &mut self,
        message_kind: MessageKind,
        payload: &ControlPayload<'_>,
    ) -> PlatformResult<Option<(String, ExcelIdentity)>> {
        if message_kind != MessageKind::OpenWritable {
            return Ok(None);
        }
        let workbook_path = self.open_writable_path(payload)?.to_owned();
        let excel_identity = match self.runtime.open_writable(Path::new(&workbook_path)) {
            Ok(excel_identity) => excel_identity,
            Err(error) => {
                self.cleanup_incident = self.runtime.take_cleanup_incident();
                return Err(error);
            }
        };
        if let Err(error) = excel_identity.validate() {
            return match self.runtime.cleanup_open() {
                Ok(()) => Err(error),
                Err(cleanup_error) => {
                    self.cleanup_incident = true;
                    Err(PlatformError::new(
                        ErrorCode::Fatal,
                        format!("{error}; invalid identity cleanup failed: {cleanup_error}"),
                    ))
                }
            };
        }
        Ok(Some((workbook_path, excel_identity)))
    }

    fn execute_scalar_save_for_request(
        &mut self,
        request_id: &str,
        message_kind: MessageKind,
        payload: &ControlPayload<'_>,
    ) -> PlatformResult<Option<String>> {
        if message_kind != MessageKind::ExecuteScalarSave {
            return Ok(None);
        }
        let ControlPayload::ExecuteScalarSave(request) = payload else {
            return Err(control_invalid(
                "Excel save helper execute_scalar_save payload is missing",
            ));
        };
        let excel_identity = self.excel_identity.as_ref().ok_or_else(|| {
            control_invalid("Excel save helper execute_scalar_save has no Excel identity")
        })?;
        self.runtime
            .execute_scalar_save(request_id, request, excel_identity)
            .map(Some)
    }

    pub(super) fn accept(
        &mut self,
        envelope: &ControlEnvelope,
        now_utc: u64,
    ) -> PlatformResult<Phase> {
        self.last_save_receipt = None;
        if envelope.message_kind == MessageKind::OpenWritable {
            // The attempt latch is intentionally set before payload validation:
            // a malformed attempt must still prevent a later control-only close.
            self.open_writable_attempted = true;
        }
        envelope.validate(now_utc)?;
        self.validate_request_sequence(envelope)?;

        let payload = parse_control_payload(envelope)?;
        self.validate_payload_binding(&payload)?;
        let is_control_only_shutdown = envelope.message_kind == MessageKind::Shutdown
            && self.phase == Phase::Open
            && self.excel_identity.is_none()
            && !self.open_writable_attempted;
        if is_control_only_shutdown {
            self.control_closed = true;
            self.accepted_request_ids
                .push_back(envelope.request_id.clone());
            return Ok(self.phase);
        }
        let next_phase = transition(self.phase, envelope.message_kind)?;
        let save_receipt_json = self.execute_scalar_save_for_request(
            &envelope.request_id,
            envelope.message_kind,
            &payload,
        )?;
        let phases = phases_to_publish(self.phase, envelope.message_kind, next_phase);
        let opened_writable = self.open_writable_for_request(envelope.message_kind, &payload)?;
        let (workbook_path, excel_identity) =
            if let Some((workbook_path, excel_identity)) = opened_writable.as_ref() {
                (workbook_path.clone(), Some(excel_identity.clone()))
            } else {
                self.resolve_journal_values(envelope, &payload)?
            };
        let accepted_save_receipt = receipt::validate_optional_accepted_save_receipt_json(
            save_receipt_json.as_deref(),
            &envelope.request_id,
            &payload,
            &workbook_path,
        )?;
        let binding = JournalBinding {
            request_id: &envelope.request_id,
            task_id: envelope.task_id,
            session_id: envelope.session_id,
            helper_identity: &envelope.helper_identity,
            workbook_path: &workbook_path,
            excel_identity: excel_identity.as_ref(),
            deadline_utc: envelope.request_deadline_utc,
            save_receipt: accepted_save_receipt.as_ref(),
        };
        let mut publish_error = None;
        for phase in phases {
            if let Err(error) = self.journal.publish(phase, &binding, now_utc) {
                publish_error = Some(error);
                break;
            }
        }
        if let Some(error) = publish_error {
            if opened_writable.is_some()
                && let Err(cleanup_error) = self.runtime.cleanup_open()
            {
                self.cleanup_incident = true;
                return Err(PlatformError::new(
                    ErrorCode::Fatal,
                    format!("{error}; writable-open cleanup also failed: {cleanup_error}"),
                ));
            }
            return Err(error);
        }
        if envelope.message_kind == MessageKind::StartSession {
            self.bound_session = Some(BoundSession::from_envelope(envelope, workbook_path));
        }
        if let Some((_, opened_identity)) = opened_writable {
            self.excel_identity = Some(opened_identity);
        }
        self.phase = next_phase;
        self.last_save_receipt = accepted_save_receipt;
        self.accepted_request_ids
            .push_back(envelope.request_id.clone());
        Ok(next_phase)
    }

    pub(super) const fn is_control_closed(&self) -> bool {
        self.control_closed
    }

    pub(super) fn accepted_excel_identity(
        &self,
        envelope: &ControlEnvelope,
    ) -> Option<&ExcelIdentity> {
        (envelope.message_kind == MessageKind::OpenWritable)
            .then_some(self.excel_identity.as_ref())
            .flatten()
    }

    pub(super) fn cleanup_uncommitted_open(&mut self) -> PlatformResult<()> {
        if self.phase != Phase::Writing || self.excel_identity.is_none() {
            return Ok(());
        }
        match self.runtime.cleanup_open() {
            Ok(()) => Ok(()),
            Err(error) => {
                self.cleanup_incident = true;
                Err(error)
            }
        }
    }

    pub(super) fn take_cleanup_incident(&mut self) -> bool {
        core::mem::take(&mut self.cleanup_incident)
    }

    pub(super) const fn phase_name(&self) -> &'static str {
        self.phase.as_str()
    }
}

fn phases_to_publish(current: Phase, kind: MessageKind, next: Phase) -> Vec<Phase> {
    match (current, kind) {
        (Phase::Starting, MessageKind::StartSession) => vec![Phase::Starting, Phase::Open],
        (_, MessageKind::Heartbeat) => Vec::new(),
        _ => vec![next],
    }
}

fn transition(current: Phase, kind: MessageKind) -> PlatformResult<Phase> {
    if kind == MessageKind::Heartbeat {
        return if current == Phase::Terminal {
            Err(control_invalid(
                "Excel save helper received a request after terminal",
            ))
        } else {
            Ok(current)
        };
    }
    match (current, kind) {
        (Phase::Starting, MessageKind::StartSession) => Ok(Phase::Open),
        (Phase::Open, MessageKind::OpenWritable) => Ok(Phase::Writing),
        (Phase::Writing, MessageKind::ExecuteScalarSave) => Ok(Phase::Saved),
        (Phase::Saved, MessageKind::Rollback | MessageKind::Close) => Ok(Phase::Closing),
        (Phase::Closing, MessageKind::Shutdown) => Ok(Phase::Terminal),
        (Phase::Terminal, _) => Err(control_invalid(
            "Excel save helper received a request after terminal",
        )),
        _ => Err(control_invalid(format!(
            "invalid Excel save helper transition: {current:?} -> {kind:?}"
        ))),
    }
}

fn exact_object<'value>(
    value: &'value JsonValue,
    expected: &[&str],
    context: &str,
) -> PlatformResult<&'value BTreeMap<String, JsonValue>> {
    let fields = value
        .as_object()
        .ok_or_else(|| control_invalid(format!("{context} must be a JSON object")))?;
    if fields.len() != expected.len() || expected.iter().any(|field| !fields.contains_key(*field)) {
        return Err(control_invalid(format!(
            "{context} does not match its exact field set"
        )));
    }
    Ok(fields)
}

fn required_value<'value>(
    fields: &'value BTreeMap<String, JsonValue>,
    field: &str,
) -> PlatformResult<&'value JsonValue> {
    fields
        .get(field)
        .ok_or_else(|| control_invalid(format!("missing Excel save helper field: {field}")))
}

fn required_string<'value>(
    fields: &'value BTreeMap<String, JsonValue>,
    field: &str,
) -> PlatformResult<&'value str> {
    required_value(fields, field)?
        .as_str()
        .ok_or_else(|| control_invalid(format!("Excel save helper field is not a string: {field}")))
}

fn required_u64(fields: &BTreeMap<String, JsonValue>, field: &str) -> PlatformResult<u64> {
    required_value(fields, field)?.as_u64().ok_or_else(|| {
        control_invalid(format!(
            "Excel save helper field is not an unsigned integer: {field}"
        ))
    })
}

fn control_invalid(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}

fn current_process_start_time_100ns() -> PlatformResult<u64> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: the current process pseudo-handle is valid for the duration of
    // this call and all FILETIME outputs point to distinct writable storage.
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &raw mut creation,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
    }
    .map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("current helper process creation time is unavailable: {error:?}"),
        )
    })?;
    Ok((u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime))
}

#[cfg(test)]
#[path = "excel_save_helper_control_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "excel_save_helper_control_receipt_response_tests.rs"]
mod receipt_response_tests;

#[cfg(test)]
#[path = "excel_save_helper_control_receipt_test_support.rs"]
mod receipt_test_support;
