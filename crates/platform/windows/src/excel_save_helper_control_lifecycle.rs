//! Closed message and phase transition model for the Excel save-helper v2 control surface.
//!
//! Responsibilities:
//! - parse the closed, bounded control message-kind set;
//! - enforce `save_attempted` and `Saved -> close` restrictions;
//! - carry the shadow-disposition proof from `Saved` through `Closing` and `Terminal`.
//!
//! Boundaries:
//! - no payload parsing, filesystem I/O, journal publication, IPC, or runtime action;
//! - no additional generic operation, raw dispatch, or COM surface.
//!
//! Invariants:
//! 1. `Saved` can leave only through `rollback` or `finalize_saved`;
//! 2. `Writing -> close` is legal only when no scalar-save message was attempted;
//! 3. `Closing -> Terminal` carries exactly one non-`none` disposition.

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::{Phase, control_invalid};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MessageKind {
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
    pub(super) fn parse(raw: &str) -> PlatformResult<Self> {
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
            _ => Err(control_invalid(format!(
                "unknown Excel save helper message kind: {raw}"
            ))),
        }
    }

    pub(super) const fn as_str(self) -> &'static str {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShadowDisposition {
    None,
    RolledBack,
    Committed,
}

impl ShadowDisposition {
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::RolledBack => "rolled_back",
            Self::Committed => "committed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PhaseTransition {
    pub(super) next_phase: Phase,
    pub(super) journal_disposition: Option<ShadowDisposition>,
}

const fn transitioned(next_phase: Phase) -> PhaseTransition {
    PhaseTransition {
        next_phase,
        journal_disposition: None,
    }
}

const fn closing(disposition: ShadowDisposition) -> PhaseTransition {
    PhaseTransition {
        next_phase: Phase::Closing,
        journal_disposition: Some(disposition),
    }
}

pub(super) fn transition(
    current: Phase,
    kind: MessageKind,
    save_attempted: bool,
    current_disposition: Option<ShadowDisposition>,
) -> PlatformResult<PhaseTransition> {
    if kind == MessageKind::Heartbeat {
        if current == Phase::Terminal {
            return Err(control_invalid(
                "Excel save helper received a request after terminal",
            ));
        }
        return Ok(PhaseTransition {
            next_phase: current,
            journal_disposition: current_disposition,
        });
    }
    let result = match (current, kind) {
        (Phase::Starting, MessageKind::StartSession) => transitioned(Phase::Open),
        (Phase::Open, MessageKind::OpenWritable) => transitioned(Phase::Writing),
        (Phase::Writing, MessageKind::ExecuteScalarSave) => transitioned(Phase::Saved),
        (Phase::Writing, MessageKind::Close) if !save_attempted => closing(ShadowDisposition::None),
        (Phase::Saved, MessageKind::Rollback) => closing(ShadowDisposition::RolledBack),
        (Phase::Saved, MessageKind::FinalizeSaved) => closing(ShadowDisposition::Committed),
        (Phase::Closing, MessageKind::Shutdown) => {
            let disposition = current_disposition.ok_or_else(|| {
                PlatformError::new(
                    ErrorCode::Fatal,
                    "Excel save helper closing phase lost its shadow disposition",
                )
            })?;
            PhaseTransition {
                next_phase: Phase::Terminal,
                journal_disposition: Some(disposition),
            }
        }
        (Phase::Terminal, _) => {
            return Err(control_invalid(
                "Excel save helper received a request after terminal",
            ));
        }
        _ => {
            return Err(control_invalid(format!(
                "invalid Excel save helper transition: {current:?} -> {kind:?}"
            )));
        }
    };
    Ok(result)
}

pub(super) fn phases_to_publish(current: Phase, kind: MessageKind, next: Phase) -> Vec<Phase> {
    match (current, kind) {
        (Phase::Starting, MessageKind::StartSession) => vec![Phase::Starting, Phase::Open],
        (_, MessageKind::Heartbeat) => Vec::new(),
        _ => vec![next],
    }
}
