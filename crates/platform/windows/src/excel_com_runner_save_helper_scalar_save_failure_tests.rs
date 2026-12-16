//! Failure-path tests for save-helper scalar-save orchestration.

use std::fs;
use std::time::Duration;

use super::*;

fn assert_failure_stops(
    step: FailureStep,
    last_event: Event,
    save_expected: bool,
    shadow_expected: bool,
) -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let mut backend = FakeBackend::new(&workspace, resolved.clone(), text_readback(resolved)?)
        .failing(step, ErrorCode::TargetUnresponsive);
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "failure-step",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "injected backend failure was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::TargetUnresponsive);
    assert_eq!(backend.events.last(), Some(&last_event));
    assert_eq!(backend.events.contains(&Event::Save), save_expected);
    assert_eq!(
        shadow_file_count(&workspace.shadow_root)?,
        usize::from(shadow_expected)
    );
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_preserves_backend_errors_and_stops() -> PlatformResult<()> {
    for (step, last_event, save_expected, shadow_expected) in [
        (FailureStep::Verify, Event::VerifyOwned, false, false),
        (FailureStep::Resolve, Event::Resolve, false, false),
        (
            FailureStep::FingerprintBefore,
            Event::FingerprintBefore,
            false,
            false,
        ),
        (FailureStep::Write, Event::Write, false, true),
        (FailureStep::Save, Event::Save, true, true),
        (FailureStep::PostDigest, Event::PostDigest, true, true),
        (
            FailureStep::FingerprintAfter,
            Event::FingerprintAfter,
            true,
            true,
        ),
        (FailureStep::Timestamp, Event::Timestamp, true, true),
    ] {
        assert_failure_stops(step, last_event, save_expected, shadow_expected)?;
    }
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_preserves_shadow_capture_failure() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    fs::remove_file(&workspace.workbook).map_err(|error| test_io(&error))?;
    let mut backend = FakeBackend::new(&workspace, resolved.clone(), text_readback(resolved)?);
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "missing-workbook",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "missing workbook shadow capture was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::TargetNotFound);
    assert_eq!(
        backend.events.as_slice(),
        &[Event::VerifyOwned, Event::Resolve, Event::FingerprintBefore]
    );
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 0);
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_removed_shadow_after_save() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let mut backend = FakeBackend::new(&workspace, resolved.clone(), text_readback(resolved)?)
        .mutating_shadow_after_save(ShadowMutation::Remove);
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "removed-shadow",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "removed retained shadow was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert!(backend.events.contains(&Event::Save));
    assert!(!backend.events.contains(&Event::Timestamp));
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 0);
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_corrupted_shadow_after_save() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let mut backend = FakeBackend::new(&workspace, resolved.clone(), text_readback(resolved)?)
        .mutating_shadow_after_save(ShadowMutation::Corrupt);
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "corrupted-shadow",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "corrupted retained shadow was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert!(backend.events.contains(&Event::Save));
    assert!(!backend.events.contains(&Event::Timestamp));
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 1);
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_noncanonical_readback_address() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 1)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 1),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let value_cells = [(ExcelCellValueType::Text, "TASK-459")];
    let value2 = snapshot(ExcelReadMode::Value2, "$a$1", 1, 1, &value_cells)?;
    let formula = snapshot(ExcelReadMode::Formula, "$a$1", 1, 1, &value_cells)?;
    let readback = ExcelSaveHelperScalarReadback::new(resolved.clone(), value2, formula)?;
    let mut backend = FakeBackend::new(&workspace, resolved, readback);
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "noncanonical-address",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "noncanonical readback address was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert!(!backend.events.contains(&Event::Save));
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_bad_pre_save_fingerprint() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let mut backend = FakeBackend::new(&workspace, resolved.clone(), text_readback(resolved)?);
    backend.fingerprint_before = "not-a-fingerprint".to_owned();
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "bad-before-fingerprint",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "invalid pre-save fingerprint was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 0);
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_bad_post_digest_and_keeps_shadow() -> PlatformResult<()> {
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let mut backend = FakeBackend::new(&workspace, resolved.clone(), text_readback(resolved)?);
    backend.post_digest = "not-a-digest".to_owned();
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "bad-post-digest",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "invalid post-save digest was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 1);
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_rejects_bad_post_fingerprint_and_keeps_shadow() -> PlatformResult<()>
{
    let workspace = TestWorkspace::new()?;
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let request = ExcelSaveHelperScalarSaveRequest::new(
        workspace.workbook_path()?,
        a1_selector(1, 1, 1, 2),
        ExcelSaveHelperScalar::Text("TASK-459".to_owned()),
    )?;
    let mut backend = FakeBackend::new(&workspace, resolved.clone(), text_readback(resolved)?);
    backend.fingerprint_after = "not-a-fingerprint".to_owned();
    let mut store = workspace.shadow_store()?;
    let error = failure_error(
        execute_save_helper_scalar_save(
            "bad-after-fingerprint",
            &request,
            &mut backend,
            &mut store,
            Duration::from_secs(1),
        )
        .err(),
        "invalid post-save fingerprint was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(shadow_file_count(&workspace.shadow_root)?, 1);
    Ok(())
}

#[test]
fn test_save_helper_scalar_save_requires_valid_snapshot_shape() -> PlatformResult<()> {
    let bad_snapshot = snapshot(
        ExcelReadMode::Formula,
        "$A$1:$A$2",
        2,
        1,
        &[
            (ExcelCellValueType::Text, "TASK-459"),
            (ExcelCellValueType::Text, "TASK-459"),
        ],
    )?;
    let error = failure_error(
        canonical_readback_sha256(&bad_snapshot, ExcelReadMode::Value2).err(),
        "wrong readback mode was accepted",
    )?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    Ok(())
}
