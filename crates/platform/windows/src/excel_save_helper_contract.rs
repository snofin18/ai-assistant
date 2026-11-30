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
const MAX_CONTROL_PAYLOAD_BYTES: usize = 65_536;
const MAX_ACCEPTED_REQUEST_IDS: usize = 64;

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
    request_id: &'a str,
    task_id: u64,
    session_id: u64,
    payload_bytes: usize,
}

impl ControlMessage<'_> {
    fn validate(self) -> PlatformResult<()> {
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
        Ok(())
    }
}

struct ContractMachine {
    phase: Phase,
    accepted_request_ids: VecDeque<String>,
}

impl ContractMachine {
    fn new() -> Self {
        Self {
            phase: Phase::Starting,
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

        let next_phase = transition(self.phase, message.kind)?;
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

#[derive(Debug, Clone)]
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

#[derive(Debug, Clone)]
struct JournalRecord {
    helper: HelperIdentity,
    excel: ExcelOwnedProcessIdentity,
    phase: Phase,
    task_id: u64,
    session_id: u64,
}

impl JournalRecord {
    fn new(
        helper: HelperIdentity,
        excel: ExcelOwnedProcessIdentity,
        phase: Phase,
        task_id: u64,
        session_id: u64,
    ) -> PlatformResult<Self> {
        if task_id == 0 || session_id == 0 {
            return Err(invalid_contract(
                "Excel save helper journal task/session ids must be non-zero",
            ));
        }
        Ok(Self {
            helper,
            excel,
            phase,
            task_id,
            session_id,
        })
    }

    fn validate(&self) -> PlatformResult<()> {
        self.helper.validate()?;
        if self.excel.process_id() == 0
            || self.excel.start_time_100ns() == 0
            || self.excel.executable_path().trim().is_empty()
            || self.task_id == 0
            || self.session_id == 0
        {
            return Err(invalid_contract(
                "Excel save helper journal identity is incomplete",
            ));
        }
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
) -> PlatformResult<RecoveryAction> {
    journal.validate()?;
    if observation.helper_identity == IdentityObservation::Mismatch
        || observation.excel_identity == IdentityObservation::Mismatch
    {
        return Ok(RecoveryAction::HumanReview);
    }
    if journal.phase == Phase::Terminal
        || (observation.helper_liveness == LivenessObservation::Exited
            && observation.excel_liveness == LivenessObservation::Exited)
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
mod tests {
    use super::*;

    fn valid_message(kind: MessageKind, request_id: &str) -> ControlMessage<'_> {
        ControlMessage {
            kind,
            request_id,
            task_id: 1,
            session_id: 2,
            payload_bytes: 16,
        }
    }

    fn valid_identity() -> PlatformResult<HelperIdentity> {
        HelperIdentity::new(101, 202, "C:\\helper.exe", "nonce-1")
    }

    fn valid_excel() -> PlatformResult<ExcelOwnedProcessIdentity> {
        ExcelOwnedProcessIdentity::new(303, 404, "C:\\EXCEL.EXE".to_owned())
    }

    #[test]
    fn test_message_set_is_closed() {
        for raw in [
            "start_session",
            "open_writable",
            "execute_scalar_save",
            "rollback",
            "heartbeat",
            "close",
            "shutdown",
        ] {
            assert!(MessageKind::parse(raw).is_ok(), "valid kind: {raw}");
        }
        for raw in [
            "run",
            "exec",
            "shell",
            "powershell",
            "macro",
            "vba",
            "raw_dispatch",
            "invoke_member",
        ] {
            let error = MessageKind::parse(raw).err();
            assert!(
                matches!(error, Some(error) if error.code() == ErrorCode::PolicyDenied),
                "forbidden kind: {raw}"
            );
        }
        let error = MessageKind::parse("unknown").err();
        assert!(matches!(
            error,
            Some(error) if error.code() == ErrorCode::ToolInvalidArgs
        ));
    }

    #[test]
    fn test_control_message_bounds_are_bounded() {
        assert!(
            valid_message(MessageKind::Heartbeat, "r-1")
                .validate()
                .is_ok()
        );
        assert!(
            valid_message(MessageKind::Heartbeat, "")
                .validate()
                .is_err()
        );
        assert!(
            valid_message(MessageKind::Heartbeat, "bad!id")
                .validate()
                .is_err()
        );
        assert!(
            ControlMessage {
                task_id: 0,
                ..valid_message(MessageKind::Heartbeat, "r-2")
            }
            .validate()
            .is_err()
        );
        assert!(
            ControlMessage {
                session_id: 0,
                ..valid_message(MessageKind::Heartbeat, "r-3")
            }
            .validate()
            .is_err()
        );
        assert!(
            ControlMessage {
                payload_bytes: MAX_CONTROL_PAYLOAD_BYTES + 1,
                ..valid_message(MessageKind::Heartbeat, "r-4")
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn test_state_machine_happy_path() -> PlatformResult<()> {
        let mut machine = ContractMachine::new();
        assert_eq!(
            machine.accept(valid_message(MessageKind::StartSession, "r-1"))?,
            Phase::Open
        );
        assert_eq!(
            machine.accept(valid_message(MessageKind::OpenWritable, "r-2"))?,
            Phase::Writing
        );
        assert_eq!(
            machine.accept(valid_message(MessageKind::ExecuteScalarSave, "r-3"))?,
            Phase::Saved
        );
        assert_eq!(
            machine.accept(valid_message(MessageKind::Close, "r-4"))?,
            Phase::Closing
        );
        assert_eq!(
            machine.accept(valid_message(MessageKind::Shutdown, "r-5"))?,
            Phase::Terminal
        );
        assert_eq!(machine.phase(), Phase::Terminal);
        let error = machine.accept(valid_message(MessageKind::Heartbeat, "r-6"));
        assert!(matches!(error, Err(error) if error.code() == ErrorCode::ToolInvalidArgs));
        Ok(())
    }

    #[test]
    fn test_state_machine_rejects_skip_and_duplicate_without_mutation() -> PlatformResult<()> {
        let mut machine = ContractMachine::new();
        assert!(
            machine
                .accept(valid_message(MessageKind::OpenWritable, "r-1"))
                .is_err()
        );
        assert_eq!(machine.phase(), Phase::Starting);

        machine.accept(valid_message(MessageKind::StartSession, "r-2"))?;
        assert!(
            machine
                .accept(valid_message(MessageKind::StartSession, "r-2"))
                .is_err()
        );
        assert_eq!(machine.phase(), Phase::Open);
        assert_eq!(machine.accepted_request_ids.len(), 1);
        Ok(())
    }

    #[test]
    fn test_request_id_window_is_bounded() -> PlatformResult<()> {
        let mut machine = ContractMachine::new();
        for index in 0..MAX_ACCEPTED_REQUEST_IDS {
            let request_id = format!("r-{index}");
            machine.accept(ControlMessage {
                kind: MessageKind::Heartbeat,
                request_id: &request_id,
                task_id: 1,
                session_id: 2,
                payload_bytes: 0,
            })?;
        }
        let error = machine.accept(valid_message(MessageKind::Heartbeat, "r-overflow"));
        assert!(matches!(error, Err(error) if error.code() == ErrorCode::Fatal));
        assert_eq!(machine.phase(), Phase::Starting);
        Ok(())
    }

    #[test]
    fn test_identity_requires_complete_bounded_parts() {
        assert!(HelperIdentity::new(1, 2, "C:\\helper.exe", "nonce").is_ok());
        assert!(HelperIdentity::new(0, 2, "C:\\helper.exe", "nonce").is_err());
        assert!(HelperIdentity::new(1, 0, "C:\\helper.exe", "nonce").is_err());
        assert!(HelperIdentity::new(1, 2, "", "nonce").is_err());
        assert!(
            HelperIdentity::new(
                1,
                2,
                "x".repeat(MAX_HELPER_EXECUTABLE_PATH_BYTES + 1),
                "nonce"
            )
            .is_err()
        );
        assert!(HelperIdentity::new(1, 2, "C:\\helper.exe", "").is_err());
        assert!(
            HelperIdentity::new(1, 2, "C:\\helper.exe", "x".repeat(MAX_PIPE_NONCE_BYTES + 1))
                .is_err()
        );
        assert!(ExcelOwnedProcessIdentity::new(0, 2, "C:\\EXCEL.EXE".to_owned()).is_err());
        assert!(ExcelOwnedProcessIdentity::new(1, 0, "C:\\EXCEL.EXE".to_owned()).is_err());
        assert!(ExcelOwnedProcessIdentity::new(1, 2, String::new()).is_err());
    }

    #[test]
    fn test_recovery_requires_identity_match_and_prefers_human_on_unknown() -> PlatformResult<()> {
        let journal = JournalRecord::new(valid_identity()?, valid_excel()?, Phase::Saved, 1, 2)?;
        assert_eq!(
            recovery_action(
                &journal,
                RecoveryObservation {
                    helper_identity: IdentityObservation::Matches,
                    excel_identity: IdentityObservation::Matches,
                    helper_liveness: LivenessObservation::Alive,
                    excel_liveness: LivenessObservation::Alive,
                }
            )?,
            RecoveryAction::GracefulConvergence
        );
        assert_eq!(
            recovery_action(
                &journal,
                RecoveryObservation {
                    helper_identity: IdentityObservation::Matches,
                    excel_identity: IdentityObservation::Matches,
                    helper_liveness: LivenessObservation::Exited,
                    excel_liveness: LivenessObservation::Alive,
                }
            )?,
            RecoveryAction::TerminateOrphanedExcel
        );
        assert_eq!(
            recovery_action(
                &journal,
                RecoveryObservation {
                    helper_identity: IdentityObservation::Mismatch,
                    excel_identity: IdentityObservation::Matches,
                    helper_liveness: LivenessObservation::Exited,
                    excel_liveness: LivenessObservation::Alive,
                }
            )?,
            RecoveryAction::HumanReview
        );
        assert_eq!(
            recovery_action(
                &journal,
                RecoveryObservation {
                    helper_identity: IdentityObservation::Matches,
                    excel_identity: IdentityObservation::Mismatch,
                    helper_liveness: LivenessObservation::Alive,
                    excel_liveness: LivenessObservation::Alive,
                }
            )?,
            RecoveryAction::HumanReview
        );
        assert_eq!(
            recovery_action(
                &journal,
                RecoveryObservation {
                    helper_identity: IdentityObservation::Matches,
                    excel_identity: IdentityObservation::Matches,
                    helper_liveness: LivenessObservation::Exited,
                    excel_liveness: LivenessObservation::Exited,
                }
            )?,
            RecoveryAction::CleanupOnly
        );
        Ok(())
    }
}
