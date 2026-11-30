//! Test-only contract model checks for the Excel save helper.

use super::*;

fn valid_message<'a>(
    kind: MessageKind,
    request_id: &'a str,
    helper_identity: &'a HelperIdentity,
) -> ControlMessage<'a> {
    ControlMessage {
        kind,
        schema_version: CONTRACT_SCHEMA_VERSION,
        request_id,
        task_id: 1,
        session_id: 2,
        payload_bytes: 16,
        helper_identity,
        request_deadline_utc: 200,
        now_utc: 100,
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
fn test_control_message_bounds_are_bounded() -> PlatformResult<()> {
    let helper = valid_identity()?;
    assert!(
        valid_message(MessageKind::Heartbeat, "r-1", &helper)
            .validate()
            .is_ok()
    );
    assert!(
        valid_message(MessageKind::Heartbeat, "", &helper)
            .validate()
            .is_err()
    );
    assert!(
        valid_message(MessageKind::Heartbeat, "bad!id", &helper)
            .validate()
            .is_err()
    );
    assert!(
        ControlMessage {
            schema_version: CONTRACT_SCHEMA_VERSION + 1,
            ..valid_message(MessageKind::Heartbeat, "r-version", &helper)
        }
        .validate()
        .is_err()
    );
    assert!(
        ControlMessage {
            task_id: 0,
            ..valid_message(MessageKind::Heartbeat, "r-2", &helper)
        }
        .validate()
        .is_err()
    );
    assert!(
        ControlMessage {
            session_id: 0,
            ..valid_message(MessageKind::Heartbeat, "r-3", &helper)
        }
        .validate()
        .is_err()
    );
    assert!(
        ControlMessage {
            payload_bytes: MAX_CONTROL_PAYLOAD_BYTES + 1,
            ..valid_message(MessageKind::Heartbeat, "r-4", &helper)
        }
        .validate()
        .is_err()
    );
    assert!(
        ControlMessage {
            request_deadline_utc: 100,
            now_utc: 100,
            ..valid_message(MessageKind::Heartbeat, "r-expired", &helper)
        }
        .validate()
        .is_err()
    );
    Ok(())
}

#[test]
fn test_state_machine_happy_path() -> PlatformResult<()> {
    let helper = valid_identity()?;
    let mut machine = ContractMachine::new();
    assert_eq!(
        machine.accept(valid_message(MessageKind::StartSession, "r-1", &helper))?,
        Phase::Open
    );
    assert_eq!(
        machine.accept(valid_message(MessageKind::OpenWritable, "r-2", &helper))?,
        Phase::Writing
    );
    assert_eq!(
        machine.accept(valid_message(
            MessageKind::ExecuteScalarSave,
            "r-3",
            &helper,
        ))?,
        Phase::Saved
    );
    assert_eq!(
        machine.accept(valid_message(MessageKind::Close, "r-4", &helper))?,
        Phase::Closing
    );
    assert_eq!(
        machine.accept(valid_message(MessageKind::Shutdown, "r-5", &helper))?,
        Phase::Terminal
    );
    assert_eq!(machine.phase(), Phase::Terminal);
    let error = machine.accept(valid_message(MessageKind::Heartbeat, "r-6", &helper));
    assert!(matches!(error, Err(error) if error.code() == ErrorCode::ToolInvalidArgs));
    Ok(())
}

#[test]
fn test_state_machine_rejects_skip_and_duplicate_without_mutation() -> PlatformResult<()> {
    let helper = valid_identity()?;
    let mut machine = ContractMachine::new();
    assert!(
        machine
            .accept(valid_message(MessageKind::OpenWritable, "r-1", &helper))
            .is_err()
    );
    assert_eq!(machine.phase(), Phase::Starting);

    machine.accept(valid_message(MessageKind::StartSession, "r-2", &helper))?;
    assert!(
        machine
            .accept(valid_message(MessageKind::StartSession, "r-2", &helper))
            .is_err()
    );
    assert_eq!(machine.phase(), Phase::Open);
    assert_eq!(machine.accepted_request_ids.len(), 1);
    Ok(())
}

#[test]
fn test_request_id_window_is_bounded() -> PlatformResult<()> {
    let helper = valid_identity()?;
    let mut machine = ContractMachine::new();
    machine.accept(valid_message(MessageKind::StartSession, "r-start", &helper))?;
    for index in 0..MAX_ACCEPTED_REQUEST_IDS - 1 {
        let request_id = format!("r-{index}");
        machine.accept(valid_message(MessageKind::Heartbeat, &request_id, &helper))?;
    }
    let error = machine.accept(valid_message(MessageKind::Heartbeat, "r-overflow", &helper));
    assert!(matches!(error, Err(error) if error.code() == ErrorCode::Fatal));
    assert_eq!(machine.phase(), Phase::Open);
    Ok(())
}

#[test]
fn test_request_identity_drift_and_expiry_fail_closed() -> PlatformResult<()> {
    let helper = valid_identity()?;
    let other_helper = HelperIdentity::new(102, 203, "C:\\helper.exe", "nonce-2")?;
    let mut machine = ContractMachine::new();
    machine.accept(valid_message(MessageKind::StartSession, "r-start", &helper))?;
    assert!(
        machine
            .accept(valid_message(
                MessageKind::OpenWritable,
                "r-drift",
                &other_helper,
            ))
            .is_err()
    );
    assert_eq!(machine.phase(), Phase::Open);
    assert_eq!(machine.accepted_request_ids.len(), 1);
    assert!(
        machine
            .accept(ControlMessage {
                request_deadline_utc: 100,
                now_utc: 100,
                ..valid_message(MessageKind::OpenWritable, "r-expired", &helper)
            })
            .is_err()
    );
    assert_eq!(machine.phase(), Phase::Open);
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
        HelperIdentity::new(1, 2, "C:\\helper.exe", "x".repeat(MAX_PIPE_NONCE_BYTES + 1)).is_err()
    );
    assert!(ExcelOwnedProcessIdentity::new(0, 2, "C:\\EXCEL.EXE".to_owned()).is_err());
    assert!(ExcelOwnedProcessIdentity::new(1, 0, "C:\\EXCEL.EXE".to_owned()).is_err());
    assert!(ExcelOwnedProcessIdentity::new(1, 2, String::new()).is_err());
}

fn make_journal(phase: Phase) -> PlatformResult<JournalRecord> {
    JournalRecord::new(
        valid_identity()?,
        valid_excel()?,
        phase,
        JournalWindow {
            task_id: 1,
            session_id: 2,
            created_at_utc: 100,
            deadline_utc: 1_000,
        },
    )
}

fn observation(
    helper_identity: IdentityObservation,
    excel_identity: IdentityObservation,
    helper_liveness: LivenessObservation,
    excel_liveness: LivenessObservation,
) -> RecoveryObservation {
    RecoveryObservation {
        helper_identity,
        excel_identity,
        helper_liveness,
        excel_liveness,
    }
}

#[test]
fn test_recovery_identity_mismatch_fails_closed() -> PlatformResult<()> {
    let journal = make_journal(Phase::Saved)?;
    assert_eq!(
        recovery_action(
            &journal,
            observation(
                IdentityObservation::Mismatch,
                IdentityObservation::Matches,
                LivenessObservation::Alive,
                LivenessObservation::Alive,
            ),
            200,
        )?,
        RecoveryAction::HumanReview
    );
    assert_eq!(
        recovery_action(
            &journal,
            observation(
                IdentityObservation::Matches,
                IdentityObservation::Mismatch,
                LivenessObservation::Alive,
                LivenessObservation::Alive,
            ),
            200,
        )?,
        RecoveryAction::HumanReview
    );
    Ok(())
}

#[test]
fn test_recovery_actions_cover_alive_orphan_and_cleanup() -> PlatformResult<()> {
    let journal = make_journal(Phase::Saved)?;
    assert_eq!(
        recovery_action(
            &journal,
            observation(
                IdentityObservation::Matches,
                IdentityObservation::Matches,
                LivenessObservation::Alive,
                LivenessObservation::Alive,
            ),
            200,
        )?,
        RecoveryAction::GracefulConvergence
    );
    assert_eq!(
        recovery_action(
            &journal,
            observation(
                IdentityObservation::Matches,
                IdentityObservation::Matches,
                LivenessObservation::Exited,
                LivenessObservation::Alive,
            ),
            200,
        )?,
        RecoveryAction::TerminateOrphanedExcel
    );
    assert_eq!(
        recovery_action(
            &journal,
            observation(
                IdentityObservation::Matches,
                IdentityObservation::Matches,
                LivenessObservation::Exited,
                LivenessObservation::Exited,
            ),
            200,
        )?,
        RecoveryAction::CleanupOnly
    );
    Ok(())
}

#[test]
fn test_recovery_deadline_and_terminal_liveness_fail_closed() -> PlatformResult<()> {
    let journal = make_journal(Phase::Saved)?;
    assert_eq!(
        recovery_action(
            &journal,
            observation(
                IdentityObservation::Matches,
                IdentityObservation::Matches,
                LivenessObservation::Alive,
                LivenessObservation::Alive,
            ),
            1_000,
        )?,
        RecoveryAction::HumanReview
    );
    let terminal = make_journal(Phase::Terminal)?;
    assert_eq!(
        recovery_action(
            &terminal,
            observation(
                IdentityObservation::Matches,
                IdentityObservation::Matches,
                LivenessObservation::Alive,
                LivenessObservation::Exited,
            ),
            200,
        )?,
        RecoveryAction::HumanReview
    );
    assert_eq!(
        recovery_action(
            &terminal,
            observation(
                IdentityObservation::Matches,
                IdentityObservation::Matches,
                LivenessObservation::Exited,
                LivenessObservation::Exited,
            ),
            200,
        )?,
        RecoveryAction::CleanupOnly
    );
    Ok(())
}
