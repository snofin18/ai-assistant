//! Fail-closed tests for the scalar-save executor gate.

use super::*;

struct FailingScalarSaveExecutor {
    error_code: ErrorCode,
}

impl ScalarSaveExecutor for FailingScalarSaveExecutor {
    fn execute_scalar_save(
        &mut self,
        _request_id: &str,
        _request: &ExecuteScalarSavePayload<'_>,
        _excel_identity: &ExcelIdentity,
    ) -> PlatformResult<String> {
        Err(PlatformError::new(
            self.error_code,
            "injected scalar-save executor failure",
        ))
    }
}

fn session_with_scalar_save(
    root: &Path,
    scalar_save: Box<dyn ScalarSaveExecutor>,
) -> PlatformResult<ControlSession> {
    let state = Arc::new(Mutex::new(FakeOpenState::default()));
    ControlSession::new(
        helper_identity(),
        PhaseJournalStore::new(root.to_path_buf())?,
        Box::new(FakeWritableOpen {
            state,
            fail: false,
            cleanup_fails: false,
            cleanup_incident: false,
        }),
        scalar_save,
    )
}

fn assert_executor_failure_does_not_advance(
    error_code: ErrorCode,
    executor: Box<dyn ScalarSaveExecutor>,
    request_id: &str,
) -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let mut session = session_with_scalar_save(&root.path, executor)?;
    assert_eq!(session.accept(&start_envelope("start"), 100)?, Phase::Open);
    assert_eq!(session.accept(&open_envelope("open"), 100)?, Phase::Writing);
    let before = phase_names(&root.path)?;
    let accepted_before = session.accepted_request_ids.len();

    let error = session
        .accept(&execute_scalar_save_envelope(request_id), 100)
        .err()
        .ok_or_else(|| control_invalid("scalar-save executor failure was accepted"))?;
    assert_eq!(error.code(), error_code);
    assert_eq!(session.phase, Phase::Writing);
    assert!(session.has_save_attempt());
    assert_eq!(session.accepted_request_ids.len(), accepted_before);
    assert_eq!(phase_names(&root.path)?, before);
    Ok(())
}

#[test]
fn test_unavailable_scalar_save_executor_stays_writing_without_saved_journal() -> PlatformResult<()>
{
    assert_executor_failure_does_not_advance(
        ErrorCode::CapabilityMissing,
        Box::new(UnavailableScalarSaveExecutor),
        "save-unavailable",
    )
}

#[test]
fn test_scalar_save_executor_error_does_not_advance_or_consume_request_id() -> PlatformResult<()> {
    assert_executor_failure_does_not_advance(
        ErrorCode::VerifyFailed,
        Box::new(FailingScalarSaveExecutor {
            error_code: ErrorCode::VerifyFailed,
        }),
        "save-failure",
    )
}
