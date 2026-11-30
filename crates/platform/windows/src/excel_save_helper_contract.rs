//! Test-only contract model for the Excel save helper.
//!
//! This module validates the closed control-message set, lifecycle order,
//! bounded request metadata, identity completeness, and recovery decisions
//! defined by ADR-0113. It intentionally creates no process, pipe, or COM
//! object and is compiled only for crate tests.

use std::collections::VecDeque;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::ExcelOwnedProcessIdentity;

const MAX_REQUEST_ID_BYTES: usize = 64;
const MAX_PIPE_NONCE_BYTES: usize = 128;
const MAX_HELPER_EXECUTABLE_PATH_BYTES: usize = 32_768;
const MAX_CONTROL_PAYLOAD_BYTES: usize = 262_144;
const MAX_ACCEPTED_REQUEST_IDS: usize = 64;
const CONTRACT_SCHEMA_VERSION: u16 = 1;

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
            _ => Err(invalid_contract(format!(
                "unknown Excel save helper message kind: {raw}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Starting,
    Open,
    Writing,
    Saved,
    Closing,
    Terminal,
}

#[derive(Debug, Clone, Copy)]
struct ControlMessage<'a> {
    kind: MessageKind,
    schema_version: u16,
    request_id: &'a str,
    task_id: u64,
    session_id: u64,
    payload_bytes: usize,
    helper_identity: &'a HelperIdentity,
    request_deadline_utc: u64,
    now_utc: u64,
}

impl ControlMessage<'_> {
    fn validate(self) -> PlatformResult<()> {
        if self.schema_version != CONTRACT_SCHEMA_VERSION {
            return Err(invalid_contract(
                "Excel save helper schema version does not match",
            ));
        }
        if self.task_id == 0 {
            return Err(invalid_contract(
                "Excel save helper task id must be non-zero",
            ));
        }
        if self.session_id == 0 {
            return Err(invalid_contract(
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
            return Err(invalid_contract(
                "Excel save helper request id is empty, too long, or contains invalid bytes",
            ));
        }
        if self.payload_bytes > MAX_CONTROL_PAYLOAD_BYTES {
            return Err(invalid_contract(
                "Excel save helper control payload exceeds its bound",
            ));
        }
        if self.request_deadline_utc <= self.now_utc {
            return Err(invalid_contract("Excel save helper request has expired"));
        }
        self.helper_identity.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BoundSession {
    schema_version: u16,
    task_id: u64,
    session_id: u64,
    helper_identity: HelperIdentity,
}

impl BoundSession {
    fn from_message(message: ControlMessage<'_>) -> Self {
        Self {
            schema_version: message.schema_version,
            task_id: message.task_id,
            session_id: message.session_id,
            helper_identity: message.helper_identity.clone(),
        }
    }

    fn matches(&self, message: ControlMessage<'_>) -> bool {
        self.schema_version == message.schema_version
            && self.task_id == message.task_id
            && self.session_id == message.session_id
            && self.helper_identity == *message.helper_identity
    }
}

struct ContractMachine {
    phase: Phase,
    bound_session: Option<BoundSession>,
    accepted_request_ids: VecDeque<String>,
}

impl ContractMachine {
    fn new() -> Self {
        Self {
            phase: Phase::Starting,
            bound_session: None,
            accepted_request_ids: VecDeque::new(),
        }
    }

    fn phase(&self) -> Phase {
        self.phase
    }

    fn accept(&mut self, message: ControlMessage<'_>) -> PlatformResult<Phase> {
        message.validate()?;
        if self
            .accepted_request_ids
            .iter()
            .any(|accepted| accepted == message.request_id)
        {
            return Err(invalid_contract(format!(
                "duplicate Excel save helper request id: {}",
                message.request_id
            )));
        }
        if self.accepted_request_ids.len() >= MAX_ACCEPTED_REQUEST_IDS {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "Excel save helper request-id window is full",
            ));
        }

        match (message.kind, self.bound_session.as_ref()) {
            (MessageKind::StartSession, None) if self.phase == Phase::Starting => {}
            (MessageKind::StartSession, _) => {
                return Err(invalid_contract(
                    "Excel save helper start_session is only valid once at starting",
                ));
            }
            (_, Some(session)) if session.matches(message) => {}
            (_, Some(_)) => {
                return Err(invalid_contract(
                    "Excel save helper request drifted from its bound session identity",
                ));
            }
            (_, None) => {
                return Err(invalid_contract(
                    "Excel save helper request arrived before start_session",
                ));
            }
        }

        let next_phase = transition(self.phase, message.kind)?;
        if message.kind == MessageKind::StartSession {
            self.bound_session = Some(BoundSession::from_message(message));
        }
        self.phase = next_phase;
        self.accepted_request_ids
            .push_back(message.request_id.to_owned());
        Ok(next_phase)
    }
}

fn transition(current: Phase, kind: MessageKind) -> PlatformResult<Phase> {
    if kind == MessageKind::Heartbeat {
        return if current == Phase::Terminal {
            Err(invalid_contract(
                "Excel save helper received a request after terminal",
            ))
        } else {
            Ok(current)
        };
    }
    let next = match (current, kind) {
        (Phase::Starting, MessageKind::StartSession) => Phase::Open,
        (Phase::Open, MessageKind::OpenWritable) => Phase::Writing,
        (Phase::Writing, MessageKind::ExecuteScalarSave) => Phase::Saved,
        (Phase::Saved, MessageKind::Rollback | MessageKind::Close) => Phase::Closing,
        (Phase::Closing, MessageKind::Shutdown) => Phase::Terminal,
        (Phase::Terminal, _) => {
            return Err(invalid_contract(
                "Excel save helper received a request after terminal",
            ));
        }
        _ => {
            return Err(invalid_contract(format!(
                "invalid Excel save helper transition: {current:?} -> {kind:?}"
            )));
        }
    };
    Ok(next)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct HelperIdentity {
    process_id: u32,
    start_time_100ns: u64,
    executable_path: String,
    pipe_nonce: String,
}

impl HelperIdentity {
    fn new(
        process_id: u32,
        start_time_100ns: u64,
        executable_path: impl Into<String>,
        pipe_nonce: impl Into<String>,
    ) -> PlatformResult<Self> {
        let executable_path = executable_path.into();
        let pipe_nonce = pipe_nonce.into();
        let identity = Self {
            process_id,
            start_time_100ns,
            executable_path,
            pipe_nonce,
        };
        identity.validate()?;
        Ok(identity)
    }

    fn validate(&self) -> PlatformResult<()> {
        if self.process_id == 0
            || self.start_time_100ns == 0
            || self.executable_path.trim().is_empty()
            || self.executable_path.len() > MAX_HELPER_EXECUTABLE_PATH_BYTES
            || self.pipe_nonce.is_empty()
            || self.pipe_nonce.len() > MAX_PIPE_NONCE_BYTES
        {
            return Err(invalid_contract(
                "Excel save helper identity is incomplete or exceeds its bound",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct JournalWindow {
    task_id: u64,
    session_id: u64,
    created_at_utc: u64,
    deadline_utc: u64,
}

impl JournalWindow {
    fn validate(&self) -> PlatformResult<()> {
        if self.task_id == 0
            || self.session_id == 0
            || self.created_at_utc == 0
            || self.deadline_utc <= self.created_at_utc
        {
            return Err(invalid_contract(
                "Excel save helper journal ids or deadline are invalid",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct JournalRecord {
    helper: HelperIdentity,
    excel: ExcelOwnedProcessIdentity,
    phase: Phase,
    window: JournalWindow,
}

impl JournalRecord {
    fn new(
        helper: HelperIdentity,
        excel: ExcelOwnedProcessIdentity,
        phase: Phase,
        window: JournalWindow,
    ) -> PlatformResult<Self> {
        window.validate()?;
        Ok(Self {
            helper,
            excel,
            phase,
            window,
        })
    }

    fn validate(&self) -> PlatformResult<()> {
        self.helper.validate()?;
        if self.excel.process_id() == 0
            || self.excel.start_time_100ns() == 0
            || self.excel.executable_path().trim().is_empty()
        {
            return Err(invalid_contract(
                "Excel save helper journal identity is incomplete",
            ));
        }
        self.window.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecoveryAction {
    GracefulConvergence,
    TerminateOrphanedExcel,
    CleanupOnly,
    HumanReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdentityObservation {
    Matches,
    Mismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LivenessObservation {
    Alive,
    Exited,
}

#[derive(Debug, Clone, Copy)]
struct RecoveryObservation {
    helper_identity: IdentityObservation,
    excel_identity: IdentityObservation,
    helper_liveness: LivenessObservation,
    excel_liveness: LivenessObservation,
}

fn recovery_action(
    journal: &JournalRecord,
    observation: RecoveryObservation,
    now_utc: u64,
) -> PlatformResult<RecoveryAction> {
    journal.validate()?;
    if now_utc >= journal.window.deadline_utc {
        return Ok(RecoveryAction::HumanReview);
    }
    if observation.helper_identity == IdentityObservation::Mismatch
        || observation.excel_identity == IdentityObservation::Mismatch
    {
        return Ok(RecoveryAction::HumanReview);
    }
    if journal.phase == Phase::Terminal {
        if observation.helper_liveness == LivenessObservation::Alive
            || observation.excel_liveness == LivenessObservation::Alive
        {
            return Ok(RecoveryAction::HumanReview);
        }
        return Ok(RecoveryAction::CleanupOnly);
    }
    if observation.helper_liveness == LivenessObservation::Exited
        && observation.excel_liveness == LivenessObservation::Exited
    {
        return Ok(RecoveryAction::CleanupOnly);
    }
    if observation.helper_liveness == LivenessObservation::Alive {
        return Ok(RecoveryAction::GracefulConvergence);
    }
    if observation.excel_liveness == LivenessObservation::Alive {
        return Ok(RecoveryAction::TerminateOrphanedExcel);
    }
    Ok(RecoveryAction::HumanReview)
}

fn invalid_contract(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}

#[cfg(test)]
#[path = "excel_save_helper_contract_tests.rs"]
mod tests;
