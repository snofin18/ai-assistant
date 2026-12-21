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
const CONTRACT_SCHEMA_VERSION: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MessageKind {
    StartSession,
    OpenWritable,
    ExecuteScalarSave,
    Rollback,
    FinalizeSaved,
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
            "finalize_saved" => Ok(Self::FinalizeSaved),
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
}

impl ControlMessage<'_> {
    fn validate(self, now_utc: u64) -> PlatformResult<()> {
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
        if self.request_deadline_utc <= now_utc {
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
    save_attempted: bool,
    accepted_request_ids: VecDeque<String>,
}

impl ContractMachine {
    fn new() -> Self {
        Self {
            phase: Phase::Starting,
            bound_session: None,
            save_attempted: false,
            accepted_request_ids: VecDeque::new(),
        }
    }

    fn phase(&self) -> Phase {
        self.phase
    }

    fn accept(&mut self, message: ControlMessage<'_>, now_utc: u64) -> PlatformResult<Phase> {
        if message.kind == MessageKind::ExecuteScalarSave {
            self.save_attempted = true;
        }
        message.validate(now_utc)?;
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

        let next_phase = transition(self.phase, message.kind, self.save_attempted)?;
        if message.kind == MessageKind::StartSession {
            self.bound_session = Some(BoundSession::from_message(message));
        }
        self.phase = next_phase;
        self.accepted_request_ids
            .push_back(message.request_id.to_owned());
        Ok(next_phase)
    }
}

fn transition(current: Phase, kind: MessageKind, save_attempted: bool) -> PlatformResult<Phase> {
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
        (Phase::Writing, MessageKind::Close) if !save_attempted => Phase::Closing,
        (Phase::Saved, MessageKind::Rollback | MessageKind::FinalizeSaved) => Phase::Closing,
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
        return Ok(if matches!(journal.phase, Phase::Writing | Phase::Saved) {
            RecoveryAction::HumanReview
        } else {
            RecoveryAction::CleanupOnly
        });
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
#[rustfmt::skip]
mod tests {
    use super::*;
    use IdentityObservation::{Matches, Mismatch};
    use LivenessObservation::{Alive, Exited};
    use MessageKind::{
        Close, ExecuteScalarSave, FinalizeSaved, Heartbeat, OpenWritable, Rollback, Shutdown,
        StartSession,
    };
    use Phase::{Closing, Open, Saved, Starting, Terminal, Writing};
    use RecoveryAction::{CleanupOnly, GracefulConvergence, HumanReview, TerminateOrphanedExcel};

    const HELPER_PATH: &str = "C:\\helper.exe";
    const EXCEL_PATH: &str = "C:\\EXCEL.EXE";
    const NOW_UTC: u64 = 100;

    fn make_helper(process_id: u32) -> PlatformResult<HelperIdentity> {
        HelperIdentity::new(process_id, u64::from(process_id), HELPER_PATH, format!("nonce-{process_id}"))
    }

    fn message<'a>(kind: MessageKind, id: &'a str, helper: &'a HelperIdentity) -> ControlMessage<'a> {
        ControlMessage {
            kind, schema_version: CONTRACT_SCHEMA_VERSION, request_id: id, task_id: 1,
            session_id: 2, payload_bytes: 16, helper_identity: helper,
            request_deadline_utc: 200,
        }
    }

    fn journal(phase: Phase) -> PlatformResult<JournalRecord> {
        JournalRecord::new(
            make_helper(1)?,
            ExcelOwnedProcessIdentity::new(3, 30, EXCEL_PATH.to_owned())?,
            phase,
            JournalWindow { task_id: 1, session_id: 2, created_at_utc: 100, deadline_utc: 1_000 },
        )
    }

    fn recovery(phase: Phase, helper_identity: IdentityObservation, excel_identity: IdentityObservation,
                helper_liveness: LivenessObservation, excel_liveness: LivenessObservation) -> PlatformResult<RecoveryAction> {
        recovery_action(
            &journal(phase)?,
            RecoveryObservation { helper_identity, excel_identity, helper_liveness, excel_liveness },
            200,
        )
    }

    #[test]
    fn test_closed_message_set_and_control_bounds() -> PlatformResult<()> {
        for kind in ["start_session", "open_writable", "execute_scalar_save", "rollback",
                     "finalize_saved", "heartbeat", "close", "shutdown"] {
            assert!(MessageKind::parse(kind).is_ok());
        }
        for kind in ["run", "exec", "shell", "powershell", "macro", "vba", "raw_dispatch",
                     "invoke_member"] {
            assert!(matches!(MessageKind::parse(kind),
                Err(error) if error.code() == ErrorCode::PolicyDenied));
        }
        assert!(matches!(MessageKind::parse("unknown"),
            Err(error) if error.code() == ErrorCode::ToolInvalidArgs));
        let helper = make_helper(1)?;
        assert_eq!(MAX_CONTROL_PAYLOAD_BYTES, 262_144);
        assert!(message(Heartbeat, "r-1", &helper).validate(NOW_UTC).is_ok());
        assert!(ControlMessage { payload_bytes: 262_144,
            ..message(Heartbeat, "max-payload", &helper) }.validate(NOW_UTC).is_ok());
        assert!(message(Heartbeat, "trusted-now", &helper).validate(200).is_err());
        for item in [
            ControlMessage { schema_version: CONTRACT_SCHEMA_VERSION + 1, ..message(Heartbeat, "schema", &helper) },
            ControlMessage { task_id: 0, ..message(Heartbeat, "task", &helper) },
            ControlMessage { session_id: 0, ..message(Heartbeat, "session", &helper) },
            ControlMessage { request_id: "", ..message(Heartbeat, "empty", &helper) },
            ControlMessage { request_id: "bad!id", ..message(Heartbeat, "bytes", &helper) },
            ControlMessage { payload_bytes: 262_145, ..message(Heartbeat, "payload", &helper) },
            ControlMessage { request_deadline_utc: 100, ..message(Heartbeat, "deadline", &helper) },
        ] {
            assert!(item.validate(NOW_UTC).is_err());
        }
        let long_id = "x".repeat(MAX_REQUEST_ID_BYTES + 1);
        assert!(message(Heartbeat, &long_id, &helper).validate(NOW_UTC).is_err());
        assert!(make_helper(0).is_err());
        assert!(HelperIdentity::new(1, 0, HELPER_PATH, "nonce").is_err());
        assert!(HelperIdentity::new(1, 2, "", "nonce").is_err());
        assert!(HelperIdentity::new(1, 2, HELPER_PATH, "").is_err());
        assert!(HelperIdentity::new(1, 2, "x".repeat(MAX_HELPER_EXECUTABLE_PATH_BYTES + 1), "nonce").is_err());
        assert!(HelperIdentity::new(1, 2, HELPER_PATH, "x".repeat(MAX_PIPE_NONCE_BYTES + 1)).is_err());
        Ok(())
    }

    #[test]
    fn test_state_machine_accepts_ordered_paths_and_fails_closed() -> PlatformResult<()> {
        let helper = make_helper(1)?;
        for (kinds, phases) in [
            (&[StartSession, OpenWritable, ExecuteScalarSave, FinalizeSaved, Shutdown][..], &[Open, Writing, Saved, Closing, Terminal][..]),
            (&[StartSession, OpenWritable, ExecuteScalarSave, Rollback, Shutdown][..], &[Open, Writing, Saved, Closing, Terminal][..]),
            (&[StartSession, OpenWritable, Close, Shutdown][..], &[Open, Writing, Closing, Terminal][..]),
        ] {
            let mut machine = ContractMachine::new();
            for (index, (kind, phase)) in kinds.iter().zip(phases.iter()).enumerate() {
                let id = format!("r-{index}");
                assert_eq!(machine.accept(message(*kind, &id, &helper), NOW_UTC)?, *phase);
            }
            assert!(machine.accept(message(Heartbeat, "after", &helper), NOW_UTC).is_err());
        }

        let mut machine = ContractMachine::new();
        assert!(machine.accept(message(OpenWritable, "skip", &helper), NOW_UTC).is_err());
        assert_eq!(machine.phase(), Starting);
        machine.accept(message(StartSession, "start", &helper), NOW_UTC)?;
        let drifted = make_helper(2)?;
        for drift in [
            message(StartSession, "start", &helper),
            message(StartSession, "restart", &helper),
            message(OpenWritable, "drift", &drifted),
            ControlMessage { schema_version: CONTRACT_SCHEMA_VERSION + 1,
                ..message(OpenWritable, "schema-drift", &helper) },
            ControlMessage { task_id: 3, ..message(OpenWritable, "task-drift", &helper) },
            ControlMessage { session_id: 3, ..message(OpenWritable, "session-drift", &helper) },
            ControlMessage { request_deadline_utc: NOW_UTC,
                ..message(OpenWritable, "expired", &helper) },
        ] {
            assert!(machine.accept(drift, NOW_UTC).is_err());
        }
        assert_eq!(machine.phase(), Open);
        assert_eq!(machine.accepted_request_ids.len(), 1);
        machine.accept(message(OpenWritable, "open", &helper), NOW_UTC)?;
        machine.accept(message(ExecuteScalarSave, "write", &helper), NOW_UTC)?;
        assert!(machine.accept(message(Shutdown, "skip-close", &helper), NOW_UTC).is_err());
        assert!(machine.accept(message(Close, "close-after-saved", &helper), NOW_UTC).is_err());
        assert_eq!(machine.phase(), Saved);
        assert_eq!(machine.accepted_request_ids.len(), 3);
        Ok(())
    }

    #[test]
    fn test_request_window_is_bounded_and_does_not_advance() -> PlatformResult<()> {
        let helper = make_helper(1)?;
        let mut machine = ContractMachine::new();
        machine.accept(message(StartSession, "start", &helper), NOW_UTC)?;
        for index in 0..MAX_ACCEPTED_REQUEST_IDS - 1 {
            let id = format!("r-{index}");
            machine.accept(message(Heartbeat, &id, &helper), NOW_UTC)?;
        }
        let error = machine.accept(message(Heartbeat, "overflow", &helper), NOW_UTC);
        assert!(matches!(error, Err(error) if error.code() == ErrorCode::Fatal));
        assert_eq!(machine.phase(), Open);
        Ok(())
    }

    #[test]
    fn test_identity_and_journal_require_complete_bounded_parts() -> PlatformResult<()> {
        assert!(ExcelOwnedProcessIdentity::new(0, 2, EXCEL_PATH.to_owned()).is_err());
        assert!(ExcelOwnedProcessIdentity::new(1, 0, EXCEL_PATH.to_owned()).is_err());
        assert!(ExcelOwnedProcessIdentity::new(1, 2, String::new()).is_err());
        let invalid_window = JournalWindow { task_id: 1, session_id: 2, created_at_utc: 100, deadline_utc: 100 };
        assert!(JournalRecord::new(make_helper(1)?,
            ExcelOwnedProcessIdentity::new(3, 30, EXCEL_PATH.to_owned())?, Saved, invalid_window).is_err());
        Ok(())
    }

    #[test]
    fn test_recovery_actions_cover_live_orphan_cleanup_and_human_review() -> PlatformResult<()> {
        assert_eq!(recovery(Saved, Matches, Matches, Alive, Alive)?, GracefulConvergence);
        assert_eq!(recovery(Saved, Matches, Matches, Exited, Alive)?, TerminateOrphanedExcel);
        assert_eq!(recovery(Saved, Matches, Matches, Exited, Exited)?, HumanReview);
        assert_eq!(recovery(Saved, Mismatch, Matches, Alive, Alive)?, HumanReview);
        assert_eq!(recovery(Saved, Matches, Mismatch, Alive, Alive)?, HumanReview);
        assert_eq!(recovery_action(&journal(Saved)?,
            RecoveryObservation { helper_identity: Matches, excel_identity: Matches,
                                  helper_liveness: Alive, excel_liveness: Alive }, 1_000)?, HumanReview);
        assert_eq!(recovery(Terminal, Matches, Matches, Alive, Exited)?, HumanReview);
        assert_eq!(recovery(Terminal, Matches, Matches, Exited, Alive)?, HumanReview);
        assert_eq!(recovery(Terminal, Matches, Matches, Exited, Exited)?, CleanupOnly);
        Ok(())
    }
}
