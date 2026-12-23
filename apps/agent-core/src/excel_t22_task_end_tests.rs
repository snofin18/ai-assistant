//! Task-end and recovery-gate tests for the private Excel T2.2 writable handlers.

use std::fs;

use assistant_protocol::ErrorCode;
use serde_json::json;

use super::*;

fn prepare_saved_session(
    handlers: &ExcelT22WritableHandlers<FakeHelper>,
    context: &ExcelT22CallContext,
    workbook: &TestWorkbook,
) -> Result<(String, Vec<u8>), Box<dyn Error>> {
    let original = fs::read(&workbook.path)?;
    let token = open_session(handlers, context, workbook)?;
    capture_valid_anchor(handlers, context, workbook)?;
    let args = write_arguments(
        &token,
        &a1_sheet1(),
        &json!({"kind": "text", "value": "saved"}),
    )?;
    let _result = handlers.write_and_save(context, &args)?;
    Ok((token, original))
}

#[test]
fn test_task_end_committed_finalizes_and_releases_anchor() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let (_token, _original) = prepare_saved_session(&handlers, &context, &workbook)?;
    let ticket = handlers.begin_task_end(&context, ExcelT22TaskDisposition::Committed)?;
    assert!(ticket.cleanup_error().is_none());
    let calls = control.calls()?;
    assert!(calls.contains(&"finalize_saved".to_owned()));
    assert!(calls.contains(&"shutdown".to_owned()));
    assert!(!calls.contains(&"rollback".to_owned()));
    assert_eq!(control.phase()?, None);
    assert!(!handlers.gate_is_running()?);

    handlers.finish_task_end(ticket, Ok(()))?;
    assert_eq!(handlers.anchor_count()?, 0);
    assert_eq!(handlers.active_session_count()?, 0);
    assert!(handlers.gate_is_running()?);
    let _new_token = open_session(&handlers, &context, &workbook)?;
    Ok(())
}

#[test]
fn test_task_end_rollback_restores_file_and_clean_releases_anchor() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let (_token, original) = prepare_saved_session(&handlers, &context, &workbook)?;
    let ticket = handlers.begin_task_end(&context, ExcelT22TaskDisposition::Rollback)?;
    assert!(ticket.cleanup_error().is_none());
    assert_eq!(fs::read(&workbook.path)?, original);
    assert!(control.calls()?.contains(&"rollback".to_owned()));
    assert!(control.calls()?.contains(&"shutdown".to_owned()));
    handlers.finish_task_end(ticket, Ok(()))?;
    assert_eq!(handlers.anchor_count()?, 0);
    assert!(handlers.gate_is_running()?);
    Ok(())
}

#[test]
fn test_task_end_cancel_unsaved_closes_without_commit() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let _token = open_session(&handlers, &context, &workbook)?;
    capture_valid_anchor(&handlers, &context, &workbook)?;
    let ticket = handlers.begin_task_end(&context, ExcelT22TaskDisposition::CancelUnsaved)?;
    assert!(ticket.cleanup_error().is_none());
    let calls = control.calls()?;
    assert!(calls.contains(&"close".to_owned()));
    assert!(calls.contains(&"shutdown".to_owned()));
    assert!(!calls.contains(&"finalize_saved".to_owned()));
    handlers.finish_task_end(ticket, Ok(()))?;
    assert_eq!(handlers.anchor_count()?, 0);
    assert!(handlers.gate_is_running()?);
    Ok(())
}

#[test]
fn test_task_end_save_attempted_without_receipt_terminates_and_blocks() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let token = open_session(&handlers, &context, &workbook)?;
    capture_valid_anchor(&handlers, &context, &workbook)?;
    control.state()?.flags.insert(FakeFlag::FailSave);
    let result = handlers.write_and_save(
        &context,
        &write_arguments(&token, &a1_sheet1(), &json!({"kind": "blank"}))?,
    );
    assert_eq!(
        result.err().map(|error| error.code()),
        Some(ErrorCode::TargetUnresponsive)
    );

    let ticket = handlers.begin_task_end(&context, ExcelT22TaskDisposition::CancelUnsaved)?;
    assert!(ticket.cleanup_error().is_some());
    let finish = handlers.finish_task_end(ticket, Ok(()));
    assert_eq!(
        finish.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    assert!(!handlers.gate_is_running()?);
    assert_eq!(handlers.anchor_count()?, 1);
    let blocked = handlers.open_writable(&context, &open_arguments(&workbook.path_text()?)?);
    assert_eq!(
        blocked.err().map(|error| error.code()),
        Some(ErrorCode::Fatal)
    );
    Ok(())
}

#[test]
fn test_task_end_recovery_non_clean_retains_anchor_and_blocks() -> TestResult {
    let clock = test_clock();
    let (handlers, _control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let _prepared = prepare_saved_session(&handlers, &context, &workbook)?;
    let ticket = handlers.begin_task_end(&context, ExcelT22TaskDisposition::Committed)?;
    assert!(ticket.cleanup_error().is_none());
    let recovery_error = ExcelT22Error::new(
        ErrorCode::VerifyFailed,
        "recovery retained journal evidence",
    );
    let finish = handlers.finish_task_end(ticket, Err(recovery_error));
    assert_eq!(
        finish.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    assert!(!handlers.gate_is_running()?);
    assert_eq!(handlers.anchor_count()?, 1);
    let blocked = handlers.open_writable(&context, &open_arguments(&workbook.path_text()?)?);
    assert_eq!(
        blocked.err().map(|error| error.code()),
        Some(ErrorCode::Fatal)
    );
    Ok(())
}

#[test]
fn test_task_end_helper_cleanup_failure_blocks_even_with_clean_recovery() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let _prepared = prepare_saved_session(&handlers, &context, &workbook)?;
    control.state()?.flags.insert(FakeFlag::FailFinalize);
    let ticket = handlers.begin_task_end(&context, ExcelT22TaskDisposition::Committed)?;
    assert!(ticket.cleanup_error().is_some());
    let finish = handlers.finish_task_end(ticket, Ok(()));
    assert_eq!(
        finish.err().map(|error| error.code()),
        Some(ErrorCode::TargetUnresponsive)
    );
    assert!(!handlers.gate_is_running()?);
    assert_eq!(handlers.anchor_count()?, 1);
    assert!(control.calls()?.contains(&"finalize_saved".to_owned()));
    Ok(())
}

#[test]
fn test_task_end_wrong_task_does_not_close_existing_session() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let _token = open_session(&handlers, &context, &workbook)?;
    let other = ExcelT22CallContext::new("toolbus-1", "task-2", None)?;
    let result = handlers.begin_task_end(&other, ExcelT22TaskDisposition::CancelUnsaved);
    assert_eq!(
        result.err().map(|error| error.code()),
        Some(ErrorCode::TargetNotFound)
    );
    assert!(handlers.gate_is_running()?);
    assert_eq!(handlers.active_session_count()?, 1);
    assert_eq!(control.calls()?, vec!["start_and_open_writable".to_owned()]);
    Ok(())
}

#[test]
fn test_task_end_dropped_ticket_keeps_gate_and_anchor_fail_closed() -> TestResult {
    let clock = test_clock();
    let (handlers, _control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let _token = open_session(&handlers, &context, &workbook)?;
    capture_valid_anchor(&handlers, &context, &workbook)?;
    let ticket = handlers.begin_task_end(&context, ExcelT22TaskDisposition::CancelUnsaved)?;
    assert!(ticket.cleanup_error().is_none());
    drop(ticket);
    assert!(!handlers.gate_is_running()?);
    assert_eq!(handlers.anchor_count()?, 1);
    let blocked = handlers.open_writable(&context, &open_arguments(&workbook.path_text()?)?);
    assert_eq!(
        blocked.err().map(|error| error.code()),
        Some(ErrorCode::Fatal)
    );
    Ok(())
}

#[test]
fn test_task_end_rollback_blocks_on_user_drift_and_reaps_helper() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let _prepared = prepare_saved_session(&handlers, &context, &workbook)?;
    let user_bytes = b"task476-user-external-change";
    fs::write(&workbook.path, user_bytes)?;
    let ticket = handlers.begin_task_end(&context, ExcelT22TaskDisposition::Rollback)?;
    assert_eq!(
        ticket.cleanup_error().map(ExcelT22Error::code),
        Some(ErrorCode::VerifyFailed)
    );
    let calls = control.calls()?;
    assert!(!calls.contains(&"rollback".to_owned()));
    assert!(calls.contains(&"terminate".to_owned()));
    assert_eq!(control.phase()?, None);
    assert_eq!(fs::read(&workbook.path)?, user_bytes);
    let finish = handlers.finish_task_end(ticket, Ok(()));
    assert_eq!(
        finish.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    assert!(!handlers.gate_is_running()?);
    assert_eq!(handlers.anchor_count()?, 1);
    Ok(())
}

#[test]
fn test_task_end_finalize_post_digest_failure_still_reaps_helper() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(clock);
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let _prepared = prepare_saved_session(&handlers, &context, &workbook)?;
    control.state()?.flags.insert(FakeFlag::DriftAfterFinalize);
    let ticket = handlers.begin_task_end(&context, ExcelT22TaskDisposition::Committed)?;
    assert_eq!(
        ticket.cleanup_error().map(ExcelT22Error::code),
        Some(ErrorCode::VerifyFailed)
    );
    let calls = control.calls()?;
    assert!(calls.contains(&"finalize_saved".to_owned()));
    assert!(calls.contains(&"shutdown".to_owned()));
    assert_eq!(control.phase()?, None);
    let finish = handlers.finish_task_end(ticket, Ok(()));
    assert_eq!(
        finish.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    assert!(!handlers.gate_is_running()?);
    assert_eq!(handlers.anchor_count()?, 1);
    Ok(())
}

#[test]
fn test_task_end_duplicate_token_is_rejected_without_spawning_second_helper() -> TestResult {
    let clock = test_clock();
    let (helper, control) = FakeHelper::new();
    let handlers = ExcelT22WritableHandlers::new(helper, clock, Arc::new(FixedTokens));
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let _token = open_session(&handlers, &context, &workbook)?;
    let ticket = handlers.begin_task_end(&context, ExcelT22TaskDisposition::CancelUnsaved)?;
    assert!(ticket.cleanup_error().is_none());
    handlers.finish_task_end(ticket, Ok(()))?;
    let calls_before = control.calls()?;
    let second = handlers.open_writable(&context, &open_arguments(&workbook.path_text()?)?);
    assert_eq!(
        second.err().map(|error| error.code()),
        Some(ErrorCode::Fatal)
    );
    assert_eq!(control.calls()?, calls_before);
    assert!(handlers.gate_is_running()?);
    Ok(())
}
