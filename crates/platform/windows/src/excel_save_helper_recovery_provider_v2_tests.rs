//! Tests for TASK-475 v2 recovery parsing, root configuration, and D8 matrix.

use crate::cdp::{JsonValue, encode, object, parse, string};

use super::*;

fn first_journal(receipt: &RecoveryReceipt) -> PlatformResult<&RecoveryJournalReceipt> {
    receipt.journals().first().ok_or_else(|| {
        PlatformError::new(ErrorCode::Fatal, "recovery receipt contained no journal")
    })
}

fn without_field(raw: &str, field: &str) -> PlatformResult<String> {
    let value = parse(raw.as_bytes())?;
    let mut fields = value.as_object().cloned().ok_or_else(|| {
        PlatformError::new(
            ErrorCode::Fatal,
            "encoded recovery journal was not an object",
        )
    })?;
    if fields.remove(field).is_none() {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            format!("encoded recovery journal did not contain {field}"),
        ));
    }
    Ok(encode(&object(fields)))
}

fn with_field(raw: &str, field: &str, value: JsonValue) -> PlatformResult<String> {
    let parsed = parse(raw.as_bytes())?;
    let mut fields = parsed.as_object().cloned().ok_or_else(|| {
        PlatformError::new(
            ErrorCode::Fatal,
            "encoded recovery journal was not an object",
        )
    })?;
    fields.insert(field.to_owned(), value);
    Ok(encode(&object(fields)))
}

#[test]
fn test_recovery_provider_retains_writing_and_saved_journals() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(201);
    let excel = fake_process_identity(202);
    let operations = FakeOperations::new(family_files(
        &root.path,
        "writing-retain",
        RecoveryPhase::Writing,
        &helper,
        &excel,
    ));
    operations.set_process(helper.process_id, FakeProcess::Missing)?;
    operations.set_process(excel.process_id, FakeProcess::Missing)?;
    let receipt = sweep(
        &request(&root.path, RecoveryMode::Startup, 2_000)?,
        &operations,
    )?;
    assert!(!receipt.is_clean());
    assert_eq!(operations.removals()?, 0);
    assert_eq!(
        first_journal(&receipt)?.action(),
        PublicRecoveryAction::RetainedJournal
    );
    assert_eq!(
        receipt.issues().first().map(RecoveryIssue::code),
        Some(ErrorCode::VerifyFailed)
    );

    for shadow in [Some(digest('a')), Some(digest('9')), None] {
        let root = TestRoot::new()?;
        let operations = FakeOperations::new(family_files(
            &root.path,
            "saved-retain",
            RecoveryPhase::Saved,
            &helper,
            &excel,
        ));
        operations.set_shadow_digest(shadow)?;
        operations.set_process(helper.process_id, FakeProcess::Missing)?;
        operations.set_process(excel.process_id, FakeProcess::Missing)?;
        let receipt = sweep(
            &request(&root.path, RecoveryMode::Startup, 2_000)?,
            &operations,
        )?;
        assert!(!receipt.is_clean());
        assert_eq!(operations.removals()?, 0);
        assert_eq!(first_journal(&receipt)?.remaining_files(), 4);
        assert_eq!(
            receipt.issues().first().map(RecoveryIssue::code),
            Some(ErrorCode::VerifyFailed)
        );
    }
    Ok(())
}

#[test]
fn test_recovery_provider_terminates_orphan_excel_for_writing_then_retains() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(205);
    let excel = fake_process_identity(206);
    let operations = FakeOperations::new(family_files(
        &root.path,
        "writing-terminate",
        RecoveryPhase::Writing,
        &helper,
        &excel,
    ));
    operations.set_process(helper.process_id, FakeProcess::Missing)?;
    operations.set_process(excel.process_id, FakeProcess::Matching(excel))?;
    let receipt = sweep(
        &request(&root.path, RecoveryMode::Startup, 2_000)?,
        &operations,
    )?;
    assert!(!receipt.is_clean());
    assert_eq!(receipt.terminated_process_tree_count(), 1);
    let journal = first_journal(&receipt)?;
    assert_eq!(
        journal.action(),
        PublicRecoveryAction::TerminatedProcessTree
    );
    assert_eq!(journal.remaining_files(), 3);
    assert_eq!(operations.removals()?, 0);
    assert_eq!(
        receipt.issues().first().map(RecoveryIssue::code),
        Some(ErrorCode::VerifyFailed)
    );
    Ok(())
}

#[test]
fn test_recovery_provider_retains_saved_after_excel_termination() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(211);
    let excel = fake_process_identity(212);
    let operations = FakeOperations::new(family_files(
        &root.path,
        "saved-terminate",
        RecoveryPhase::Saved,
        &helper,
        &excel,
    ));
    operations.set_shadow_digest(Some(digest('a')))?;
    operations.set_process(helper.process_id, FakeProcess::Missing)?;
    operations.set_process(excel.process_id, FakeProcess::Matching(excel))?;

    let receipt = sweep(
        &request(&root.path, RecoveryMode::Startup, 2_000)?,
        &operations,
    )?;
    assert!(!receipt.is_clean());
    assert_eq!(receipt.terminated_process_tree_count(), 1);
    let journal = first_journal(&receipt)?;
    assert_eq!(
        journal.action(),
        PublicRecoveryAction::TerminatedProcessTree
    );
    assert!(journal.identity_matched());
    assert_eq!(journal.remaining_files(), 4);
    assert_eq!(operations.removals()?, 0);
    assert_eq!(
        receipt.issues().first().map(RecoveryIssue::code),
        Some(ErrorCode::VerifyFailed)
    );
    Ok(())
}

#[test]
fn test_recovery_provider_cleans_unsaved_closing_or_terminal_only_with_empty_shadow_root()
-> PlatformResult<()> {
    for latest in [RecoveryPhase::Closing, RecoveryPhase::Terminal] {
        for empty in [true, false] {
            let root = TestRoot::new()?;
            let helper = fake_process_identity(221);
            let excel = fake_process_identity(222);
            let mut files = family_files(&root.path, "unsaved-close", latest, &helper, &excel);
            files.retain(|file| file.journal.phase != RecoveryPhase::Saved);
            for file in &mut files {
                if matches!(
                    file.journal.phase,
                    RecoveryPhase::Closing | RecoveryPhase::Terminal
                ) {
                    file.journal.shadow_disposition = Some(RecoveryShadowDisposition::None);
                }
            }
            let operations = FakeOperations::new(files);
            operations.set_shadow_root_empty(empty)?;
            operations.set_process(helper.process_id, FakeProcess::Missing)?;
            operations.set_process(excel.process_id, FakeProcess::Missing)?;
            let receipt = sweep(
                &request(&root.path, RecoveryMode::Startup, 2_000)?,
                &operations,
            )?;
            if empty {
                assert!(receipt.is_clean());
                let expected = if latest == RecoveryPhase::Closing {
                    4
                } else {
                    5
                };
                assert_eq!(operations.removals()?, expected);
            } else {
                assert!(!receipt.is_clean());
                assert_eq!(operations.removals()?, 0);
                assert_eq!(
                    receipt.issues().first().map(RecoveryIssue::code),
                    Some(ErrorCode::VerifyFailed)
                );
            }
        }
    }
    Ok(())
}

fn set_final_disposition(
    files: &mut [RecoveryJournalFile],
    disposition: RecoveryShadowDisposition,
) {
    for file in files {
        if matches!(
            file.journal.phase,
            RecoveryPhase::Closing | RecoveryPhase::Terminal
        ) {
            file.journal.shadow_disposition = Some(disposition);
        }
    }
}

#[test]
fn test_recovery_provider_cleans_committed_only_with_post_digest_and_no_shadow()
-> PlatformResult<()> {
    for latest in [RecoveryPhase::Closing, RecoveryPhase::Terminal] {
        for (workbook_digest, shadow, should_clean, expected_code) in [
            (Some(digest('d')), None, true, None),
            (
                Some(digest('a')),
                None,
                false,
                Some(ErrorCode::VerifyFailed),
            ),
            (
                Some(digest('d')),
                Some(digest('a')),
                false,
                Some(ErrorCode::VerifyFailed),
            ),
            (None, None, false, Some(ErrorCode::TargetNotFound)),
        ] {
            let root = TestRoot::new()?;
            let helper = fake_process_identity(231);
            let excel = fake_process_identity(232);
            let mut files = family_files(&root.path, "committed", latest, &helper, &excel);
            set_final_disposition(&mut files, RecoveryShadowDisposition::Committed);
            let operations = FakeOperations::new(files);
            operations.set_workbook_digest(workbook_digest)?;
            operations.set_shadow_digest(shadow)?;
            operations.set_process(helper.process_id, FakeProcess::Missing)?;
            operations.set_process(excel.process_id, FakeProcess::Missing)?;
            let receipt = sweep(
                &request(&root.path, RecoveryMode::Startup, 2_000)?,
                &operations,
            )?;
            assert_eq!(receipt.is_clean(), should_clean);
            assert_eq!(
                receipt.issues().first().map(RecoveryIssue::code),
                expected_code
            );
            if should_clean {
                let expected = if latest == RecoveryPhase::Closing {
                    5
                } else {
                    6
                };
                assert_eq!(operations.removals()?, expected);
            } else {
                assert_eq!(operations.removals()?, 0);
            }
        }
    }
    Ok(())
}

#[test]
fn test_recovery_provider_cleans_rolled_back_only_with_pre_digest_and_no_shadow()
-> PlatformResult<()> {
    for latest in [RecoveryPhase::Closing, RecoveryPhase::Terminal] {
        for (workbook_digest, shadow, should_clean) in [
            (Some(digest('a')), None, true),
            (Some(digest('d')), None, false),
            (Some(digest('a')), Some(digest('a')), false),
        ] {
            let root = TestRoot::new()?;
            let helper = fake_process_identity(241);
            let excel = fake_process_identity(242);
            let operations = FakeOperations::new(family_files(
                &root.path,
                "rolled-back",
                latest,
                &helper,
                &excel,
            ));
            operations.set_workbook_digest(workbook_digest)?;
            operations.set_shadow_digest(shadow)?;
            operations.set_process(helper.process_id, FakeProcess::Missing)?;
            operations.set_process(excel.process_id, FakeProcess::Missing)?;
            let receipt = sweep(
                &request(&root.path, RecoveryMode::Startup, 2_000)?,
                &operations,
            )?;
            assert_eq!(receipt.is_clean(), should_clean);
            if should_clean {
                let expected = if latest == RecoveryPhase::Closing {
                    5
                } else {
                    6
                };
                assert_eq!(operations.removals()?, expected);
            } else {
                assert_eq!(operations.removals()?, 0);
                assert_eq!(
                    receipt.issues().first().map(RecoveryIssue::code),
                    Some(ErrorCode::VerifyFailed)
                );
            }
        }
    }
    Ok(())
}

#[test]
fn test_recovery_provider_termination_failure_retains_and_stops_later_actions() -> PlatformResult<()>
{
    let root = TestRoot::new()?;
    let helper = fake_process_identity(245);
    let excel = fake_process_identity(246);
    let mut files = family_files(
        &root.path,
        "termination-failure",
        RecoveryPhase::Closing,
        &helper,
        &excel,
    );
    let mut later = family_files(
        &root.path,
        "termination-later",
        RecoveryPhase::Closing,
        &helper,
        &excel,
    );
    for file in &mut later {
        file.journal.session_id = 10;
    }
    files.extend(later);
    let operations = FakeOperations::new(files);
    operations.fail_termination()?;
    operations.set_process(helper.process_id, FakeProcess::Missing)?;
    operations.set_process(excel.process_id, FakeProcess::Matching(excel))?;
    let receipt = sweep(
        &request(&root.path, RecoveryMode::Startup, 2_000)?,
        &operations,
    )?;
    assert!(!receipt.is_clean());
    assert_eq!(receipt.journals().len(), 2);
    assert_eq!(operations.removals()?, 0);
    assert_eq!(
        receipt.issues().first().map(RecoveryIssue::code),
        Some(ErrorCode::Fatal)
    );
    assert_eq!(
        receipt.issues().get(1).map(RecoveryIssue::code),
        Some(ErrorCode::Fatal)
    );
    Ok(())
}

#[test]
fn test_recovery_provider_retains_early_family_without_clean_control_proof() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(251);
    let excel = fake_process_identity(252);
    let mut files = family_files(
        &root.path,
        "early",
        RecoveryPhase::Starting,
        &helper,
        &excel,
    );
    if let Some(file) = files.first_mut() {
        file.journal.excel_identity = Some(excel.clone());
    }
    let operations = FakeOperations::new(files);
    operations.set_process(helper.process_id, FakeProcess::Missing)?;
    operations.set_process(excel.process_id, FakeProcess::Matching(excel))?;
    let receipt = sweep(
        &request(&root.path, RecoveryMode::Startup, 2_000)?,
        &operations,
    )?;
    assert!(!receipt.is_clean());
    assert_eq!(receipt.terminated_process_tree_count(), 1);
    assert_eq!(
        first_journal(&receipt)?.action(),
        PublicRecoveryAction::TerminatedProcessTree
    );
    assert_eq!(operations.removals()?, 0);
    assert_eq!(
        receipt.issues().first().map(RecoveryIssue::code),
        Some(ErrorCode::VerifyFailed)
    );
    Ok(())
}

#[test]
fn test_recovery_provider_stops_later_destructive_actions_after_incident() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(261);
    let excel = fake_process_identity(262);
    let mut files = family_files(
        &root.path,
        "incident-first",
        RecoveryPhase::Saved,
        &helper,
        &excel,
    );
    let mut later = family_files(
        &root.path,
        "incident-later",
        RecoveryPhase::Closing,
        &helper,
        &excel,
    );
    for file in &mut later {
        file.journal.session_id = 10;
    }
    files.extend(later);
    let operations = FakeOperations::new(files);
    operations.set_shadow_digest(None)?;
    operations.set_process(helper.process_id, FakeProcess::Missing)?;
    operations.set_process(excel.process_id, FakeProcess::Missing)?;
    let receipt = sweep(
        &request(&root.path, RecoveryMode::Startup, 2_000)?,
        &operations,
    )?;
    assert!(!receipt.is_clean());
    assert_eq!(receipt.journals().len(), 2);
    assert_eq!(operations.removals()?, 0);
    assert_eq!(
        receipt
            .journals()
            .first()
            .map(RecoveryJournalReceipt::action),
        Some(PublicRecoveryAction::RetainedJournal)
    );
    assert_eq!(
        receipt
            .journals()
            .get(1)
            .map(RecoveryJournalReceipt::action),
        Some(PublicRecoveryAction::RetainedJournal)
    );
    assert_eq!(
        receipt.issues().get(1).map(RecoveryIssue::code),
        Some(ErrorCode::Fatal)
    );
    Ok(())
}

#[test]
fn test_recovery_v2_parser_requires_phase_specific_exact_fields() -> PlatformResult<()> {
    let helper = fake_process_identity(271);
    let excel = fake_process_identity(272);
    let saved = encode_recovery_journal_for_tests(&journal(
        "save",
        RecoveryPhase::Saved,
        helper.clone(),
        Some(excel.clone()),
    ));
    assert!(parse_recovery_journal_for_recovery(saved.as_bytes(), 100).is_ok());
    assert!(
        parse_recovery_journal_for_recovery(without_field(&saved, "save_receipt")?.as_bytes(), 100)
            .is_err()
    );
    assert!(
        parse_recovery_journal_for_recovery(
            with_field(&saved, "shadow_disposition", string("committed"))?.as_bytes(),
            100
        )
        .is_err()
    );
    assert!(
        parse_recovery_journal_for_recovery(
            saved
                .replace("\"schema_version\":2", "\"schema_version\":1")
                .as_bytes(),
            100
        )
        .is_err()
    );

    let closing = encode_recovery_journal_for_tests(&journal(
        "close",
        RecoveryPhase::Closing,
        helper.clone(),
        Some(excel.clone()),
    ));
    assert!(parse_recovery_journal_for_recovery(closing.as_bytes(), 100).is_ok());
    assert!(
        parse_recovery_journal_for_recovery(
            without_field(&closing, "shadow_disposition")?.as_bytes(),
            100
        )
        .is_err()
    );
    assert!(
        parse_recovery_journal_for_recovery(
            with_field(&closing, "save_receipt", JsonValue::Null)?.as_bytes(),
            100
        )
        .is_err()
    );

    let writing = encode_recovery_journal_for_tests(&journal(
        "write",
        RecoveryPhase::Writing,
        helper,
        Some(excel),
    ));
    assert!(parse_recovery_journal_for_recovery(writing.as_bytes(), 100).is_ok());
    assert!(
        parse_recovery_journal_for_recovery(
            with_field(&writing, "shadow_disposition", string("none"))?.as_bytes(),
            100
        )
        .is_err()
    );

    let mut invalid_deadline = journal(
        "invalid-deadline",
        RecoveryPhase::Writing,
        fake_process_identity(273),
        Some(fake_process_identity(274)),
    );
    invalid_deadline.deadline_utc = invalid_deadline.created_at_utc;
    let invalid_deadline = encode_recovery_journal_for_tests(&invalid_deadline);
    assert!(parse_recovery_journal_for_recovery(invalid_deadline.as_bytes(), 100).is_err());
    Ok(())
}
