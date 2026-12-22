//! Unit tests for Excel save-helper recovery journal parsing and decisions.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::*;

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "assistant-task425-recovery-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).map_err(|error| {
            supervisor_path_io_error("create recovery test root", &path, &error)
        })?;
        Ok(Self { path })
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.path).is_err() {
            // Test cleanup remains best effort after assertions complete.
        }
    }
}

fn process_identity(process_id: u32, executable_path: &str) -> ProcessIdentity {
    ProcessIdentity {
        process_id,
        start_time_100ns: u64::from(process_id) * 100,
        executable_path: executable_path.to_owned(),
    }
}

fn recovery_journal() -> RecoveryJournal {
    RecoveryJournal {
        request_id: "open".to_owned(),
        task_id: 7,
        session_id: 9,
        helper_identity: RecoveryHelperIdentity {
            process: process_identity(41, r"C:\helper\assistant-excel-save-helper.exe"),
            pipe_nonce: "nonce-41".to_owned(),
        },
        excel_identity: Some(process_identity(43, r"C:\Office\EXCEL.EXE")),
        workbook_path: r"C:\work\book.xlsx".to_owned(),
        phase: RecoveryPhase::Writing,
        created_at_utc: 100,
        deadline_utc: 200,
        result_summary: "accepted".to_owned(),
        save_receipt: None,
        shadow_disposition: None,
    }
}

fn clean_control_journal(phase: RecoveryPhase) -> RecoveryJournal {
    RecoveryJournal {
        request_id: "start".to_owned(),
        task_id: 7,
        session_id: 9,
        helper_identity: RecoveryHelperIdentity {
            process: process_identity(41, r"C:\helper\assistant-excel-save-helper.exe"),
            pipe_nonce: "nonce-41".to_owned(),
        },
        excel_identity: None,
        workbook_path: r"C:\work\book.xlsx".to_owned(),
        phase,
        created_at_utc: 100,
        deadline_utc: 200,
        result_summary: "accepted".to_owned(),
        save_receipt: None,
        shadow_disposition: None,
    }
}

fn clean_control_expectation(helper: &ProcessIdentity) -> CleanControlExpectation<'_> {
    CleanControlExpectation {
        start_request_id: "start",
        task_id: 7,
        session_id: 9,
        helper_identity: helper,
        pipe_nonce: "nonce-41",
    }
}

fn write_journal(root: &Path, index: usize, content: &[u8]) -> PlatformResult<()> {
    let path = root.join(format!("journal-{index}.json"));
    fs::write(&path, content)
        .map_err(|error| supervisor_path_io_error("write test recovery journal", &path, &error))
}

#[test]
fn test_recovery_journal_round_trip_and_exact_bounds() -> PlatformResult<()> {
    let journal = recovery_journal();
    let encoded = encode_recovery_journal_for_tests(&journal);
    assert_eq!(parse_recovery_journal(encoded.as_bytes(), 100)?, journal);

    let extra = encoded.replace(
        "\"result_summary\":\"accepted\"",
        "\"result_summary\":\"accepted\",\"unexpected\":1",
    );
    assert!(parse_recovery_journal(extra.as_bytes(), 100).is_err());

    let missing = encoded.replace("\"task_id\":7,", "");
    assert!(parse_recovery_journal(missing.as_bytes(), 100).is_err());

    let missing_workbook = encoded.replace(",\"workbook_path\":\"C:\\\\work\\\\book.xlsx\"", "");
    assert!(parse_recovery_journal(missing_workbook.as_bytes(), 100).is_err());

    let missing_pipe_nonce = encoded.replace("\"pipe_nonce\":\"nonce-41\",", "");
    assert!(parse_recovery_journal(missing_pipe_nonce.as_bytes(), 100).is_err());

    let missing_request = encoded.replace("\"request_id\":\"open\",", "");
    assert!(parse_recovery_journal(missing_request.as_bytes(), 100).is_err());

    let duplicate = encoded.replace("\"task_id\":7,", "\"task_id\":7,\"task_id\":7,");
    assert!(parse_recovery_journal(duplicate.as_bytes(), 100).is_err());

    let invalid_phase = encoded.replace("\"writing\"", "\"unknown\"");
    assert!(parse_recovery_journal(invalid_phase.as_bytes(), 100).is_err());

    assert!(parse_recovery_journal(encoded.as_bytes(), 200).is_err());
    Ok(())
}

#[test]
fn test_recovery_journal_rejects_identity_and_schema_drift() {
    let journal = recovery_journal();
    let encoded = encode_recovery_journal_for_tests(&journal);

    let expected_helper = process_identity(41, r"C:\helper\assistant-excel-save-helper.exe");
    let mut observed_helper = expected_helper.clone();
    observed_helper.start_time_100ns += 1;
    assert_eq!(
        classify_process_identity(&expected_helper, Some(&observed_helper)),
        RecoveryProcessState::IdentityMismatch
    );
    assert_eq!(
        classify_process_identity(&expected_helper, None),
        RecoveryProcessState::Missing
    );
    assert_eq!(
        classify_process_identity(&expected_helper, Some(&expected_helper)),
        RecoveryProcessState::Matching
    );

    let wrong_schema = encoded.replace("\"schema_version\":2", "\"schema_version\":1");
    assert!(parse_recovery_journal(wrong_schema.as_bytes(), 100).is_err());

    let bad_workbook = encoded.replace(r"C:\\work\\book.xlsx", r"C:\\work\\book.txt");
    assert!(parse_recovery_journal(bad_workbook.as_bytes(), 100).is_err());
    let remote_workbook = encoded.replace(r"C:\\work\\book.xlsx", r"\\\\server\\share\\book.xlsx");
    assert!(parse_recovery_journal(remote_workbook.as_bytes(), 100).is_err());
    let parent_workbook = encoded.replace(r"C:\\work\\book.xlsx", r"C:\\work\\..\\book.xlsx");
    assert!(parse_recovery_journal(parent_workbook.as_bytes(), 100).is_err());

    let bad_request = encoded.replace("\"request_id\":\"open\"", "\"request_id\":\"bad!id\"");
    assert!(parse_recovery_journal(bad_request.as_bytes(), 100).is_err());

    let bad_pipe_nonce =
        encoded.replace("\"pipe_nonce\":\"nonce-41\"", "\"pipe_nonce\":\"bad!id\"");
    assert!(parse_recovery_journal(bad_pipe_nonce.as_bytes(), 100).is_err());
}

#[test]
fn test_recovery_decision_matrix_fails_closed() {
    use RecoveryAction::{CheckJournalProof, Incident, TerminateExcel, WaitForHelper};
    use RecoveryProcessState::{AccessDenied, IdentityMismatch, Matching, Missing};

    assert_eq!(
        decide_recovery_action(Matching, Some(Matching)),
        WaitForHelper
    );
    assert_eq!(
        decide_recovery_action(Matching, Some(Missing)),
        WaitForHelper
    );
    assert_eq!(decide_recovery_action(Matching, None), WaitForHelper);
    assert_eq!(
        decide_recovery_action(Missing, Some(Matching)),
        TerminateExcel
    );
    assert_eq!(
        decide_recovery_action(Missing, Some(Missing)),
        CheckJournalProof
    );
    assert_eq!(decide_recovery_action(Missing, None), Incident);
    assert_eq!(
        decide_recovery_action(Missing, Some(IdentityMismatch)),
        Incident
    );
    assert_eq!(
        decide_recovery_action(Missing, Some(AccessDenied)),
        Incident
    );
    assert_eq!(decide_recovery_action(IdentityMismatch, None), Incident);
    assert_eq!(decide_recovery_action(AccessDenied, None), Incident);
    assert_eq!(
        decide_recovery_action(IdentityMismatch, Some(Matching)),
        Incident
    );
    assert_eq!(
        decide_recovery_action(AccessDenied, Some(Matching)),
        Incident
    );
    assert_eq!(
        decide_recovery_action(Matching, Some(IdentityMismatch)),
        Incident
    );
}

#[test]
fn test_recovery_journal_phase_specific_excel_identity() -> PlatformResult<()> {
    let mut journal = recovery_journal();
    for phase in [RecoveryPhase::Starting, RecoveryPhase::Open] {
        journal.phase = phase;
        journal.excel_identity = None;
        journal.save_receipt = None;
        journal.shadow_disposition = None;
        let encoded = encode_recovery_journal_for_tests(&journal);
        assert_eq!(parse_recovery_journal(encoded.as_bytes(), 100)?, journal);
    }
    for phase in [RecoveryPhase::Writing, RecoveryPhase::Saved] {
        journal.phase = phase;
        journal.excel_identity = None;
        journal.save_receipt = (phase == RecoveryPhase::Saved).then(recovery_test_receipt);
        journal.shadow_disposition = None;
        let encoded = encode_recovery_journal_for_tests(&journal);
        assert!(parse_recovery_journal(encoded.as_bytes(), 100).is_err());
    }
    for phase in [RecoveryPhase::Closing, RecoveryPhase::Terminal] {
        journal.phase = phase;
        journal.excel_identity = None;
        journal.save_receipt = None;
        journal.shadow_disposition = Some(RecoveryShadowDisposition::None);
        let encoded = encode_recovery_journal_for_tests(&journal);
        assert!(parse_recovery_journal(encoded.as_bytes(), 100).is_err());
    }
    Ok(())
}

fn recovery_test_receipt() -> RecoverySaveReceipt {
    let digest = |byte: char| format!("sha256:{}", byte.to_string().repeat(64));
    RecoverySaveReceipt {
        receipt_id: "open".to_owned(),
        workbook_path: r"C:\work\book.xlsx".to_owned(),
        resolved_range: RecoveryResolvedRange::A1 {
            worksheet: RecoveryWorksheet::Name("Sheet1".to_owned()),
            a1_address: "$A$1".to_owned(),
            rows: 1,
            columns: 1,
            cell_count: 1,
        },
        scalar_kind: "text".to_owned(),
        scalar_readback_verified: true,
        workbook_fingerprint_before: digest('b'),
        workbook_fingerprint_after: digest('c'),
        pre_file_sha256: digest('a'),
        post_file_sha256: digest('d'),
        shadow_id: "a".repeat(64),
        shadow_file_sha256: digest('a'),
        value2_sha256: digest('e'),
        formula_sha256: digest('f'),
        saved_at_utc: 1_796_890_000,
    }
}

#[test]
fn test_clean_control_cleanup_removes_only_verified_early_journals() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = process_identity(41, r"C:\helper\assistant-excel-save-helper.exe");
    let expectation = clean_control_expectation(&helper);
    for (index, phase) in [RecoveryPhase::Starting, RecoveryPhase::Open]
        .into_iter()
        .enumerate()
    {
        let journal = clean_control_journal(phase);
        let encoded = encode_recovery_journal_for_tests(&journal);
        write_journal(&root.path, index, encoded.as_bytes())?;
    }

    let removed = cleanup_clean_control_journals(
        &root.path,
        100,
        &expectation,
        CleanControlObservation {
            clean_response_observed: true,
            helper_state: RecoveryProcessState::Missing,
        },
    )?;

    assert_eq!(removed.len(), 2);
    assert!(removed.iter().all(|path| !path.exists()));
    assert!(root.path.is_dir());
    Ok(())
}

#[test]
fn test_clean_control_cleanup_requires_clean_response_and_helper_exit() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = process_identity(41, r"C:\helper\assistant-excel-save-helper.exe");
    let expectation = clean_control_expectation(&helper);
    for (index, phase) in [RecoveryPhase::Starting, RecoveryPhase::Open]
        .into_iter()
        .enumerate()
    {
        let journal = clean_control_journal(phase);
        let encoded = encode_recovery_journal_for_tests(&journal);
        write_journal(&root.path, index, encoded.as_bytes())?;
    }

    for observation in [
        CleanControlObservation {
            clean_response_observed: false,
            helper_state: RecoveryProcessState::Missing,
        },
        CleanControlObservation {
            clean_response_observed: true,
            helper_state: RecoveryProcessState::Matching,
        },
    ] {
        let Err(error) = cleanup_clean_control_journals(&root.path, 100, &expectation, observation)
        else {
            return Err(supervisor_invalid(
                "unsafe clean-control cleanup unexpectedly succeeded",
            ));
        };
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
        assert!(root.path.join("journal-0.json").is_file());
        assert!(root.path.join("journal-1.json").is_file());
    }
    Ok(())
}

#[test]
fn test_clean_control_cleanup_rejects_foreign_or_later_journals() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = process_identity(41, r"C:\helper\assistant-excel-save-helper.exe");
    let expectation = clean_control_expectation(&helper);
    for (index, phase) in [RecoveryPhase::Starting, RecoveryPhase::Open]
        .into_iter()
        .enumerate()
    {
        let journal = clean_control_journal(phase);
        let encoded = encode_recovery_journal_for_tests(&journal);
        write_journal(&root.path, index, encoded.as_bytes())?;
    }
    let mut foreign = clean_control_journal(RecoveryPhase::Open);
    foreign.session_id = 10;
    let foreign = encode_recovery_journal_for_tests(&foreign);
    write_journal(&root.path, 2, foreign.as_bytes())?;

    let observation = CleanControlObservation {
        clean_response_observed: true,
        helper_state: RecoveryProcessState::Missing,
    };
    let Err(error) = cleanup_clean_control_journals(&root.path, 100, &expectation, observation)
    else {
        return Err(supervisor_invalid(
            "foreign clean-control journal unexpectedly passed",
        ));
    };
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(root.path.join("journal-0.json").is_file());
    assert!(root.path.join("journal-1.json").is_file());
    assert!(root.path.join("journal-2.json").is_file());

    write_journal(&root.path, 2, b"")?;
    fs::remove_file(root.path.join("journal-0.json")).map_err(|error| {
        supervisor_path_io_error(
            "remove early journal before later-phase test",
            &root.path.join("journal-0.json"),
            &error,
        )
    })?;
    let later = recovery_journal();
    let later = encode_recovery_journal_for_tests(&later);
    write_journal(&root.path, 2, later.as_bytes())?;
    let Err(error) = cleanup_clean_control_journals(&root.path, 100, &expectation, observation)
    else {
        return Err(supervisor_invalid(
            "later clean-control journal unexpectedly passed",
        ));
    };
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(root.path.join("journal-1.json").is_file());
    assert!(root.path.join("journal-2.json").is_file());
    Ok(())
}

#[test]
fn test_clean_control_cleanup_reports_partial_deletion() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = process_identity(41, r"C:\helper\assistant-excel-save-helper.exe");
    let expectation = clean_control_expectation(&helper);
    for (index, phase) in [RecoveryPhase::Starting, RecoveryPhase::Open]
        .into_iter()
        .enumerate()
    {
        let journal = clean_control_journal(phase);
        let encoded = encode_recovery_journal_for_tests(&journal);
        write_journal(&root.path, index, encoded.as_bytes())?;
    }
    let first = root.path.join("journal-0.json");
    let second = root.path.join("journal-1.json");

    let Err(error) = cleanup_clean_control_journals_with_remover(
        &root.path,
        100,
        &expectation,
        CleanControlObservation {
            clean_response_observed: true,
            helper_state: RecoveryProcessState::Missing,
        },
        |path| {
            if path.ends_with("journal-0.json") {
                fs::remove_file(path)
            } else {
                Err(std::io::Error::other("injected cleanup failure"))
            }
        },
    ) else {
        return Err(supervisor_invalid(
            "partial clean-control cleanup unexpectedly succeeded",
        ));
    };

    assert_eq!(error.code(), ErrorCode::Fatal);
    assert!(!first.exists());
    assert!(second.is_file());
    assert!(
        error
            .to_string()
            .contains("clean-control journal cleanup was partial")
    );
    assert!(error.to_string().contains("journal-0.json"));
    assert!(error.to_string().contains("journal-1.json"));
    Ok(())
}

#[test]
fn test_clean_control_cleanup_rejects_early_excel_identity() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = process_identity(41, r"C:\helper\assistant-excel-save-helper.exe");
    let expectation = clean_control_expectation(&helper);
    for (index, phase) in [RecoveryPhase::Starting, RecoveryPhase::Open]
        .into_iter()
        .enumerate()
    {
        let mut journal = clean_control_journal(phase);
        if phase == RecoveryPhase::Open {
            journal.excel_identity = Some(process_identity(43, r"C:\Office\EXCEL.EXE"));
        }
        let encoded = encode_recovery_journal_for_tests(&journal);
        write_journal(&root.path, index, encoded.as_bytes())?;
    }

    let Err(error) = cleanup_clean_control_journals(
        &root.path,
        100,
        &expectation,
        CleanControlObservation {
            clean_response_observed: true,
            helper_state: RecoveryProcessState::Missing,
        },
    ) else {
        return Err(supervisor_invalid(
            "early journal with Excel identity unexpectedly passed cleanup",
        ));
    };
    assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    assert!(root.path.join("journal-0.json").is_file());
    assert!(root.path.join("journal-1.json").is_file());
    Ok(())
}

#[test]
fn test_recovery_journal_root_is_hard_bounded() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let encoded = encode_recovery_journal_for_tests(&recovery_journal());
    for index in 0..=MAX_RECOVERY_JOURNALS {
        write_journal(&root.path, index, encoded.as_bytes())?;
    }
    let Err(error) = load_recovery_journal_files(&root.path, 100) else {
        return Err(supervisor_invalid(
            "journal root above its fixed bound unexpectedly passed",
        ));
    };
    assert_eq!(error.code(), ErrorCode::Fatal);
    Ok(())
}

#[test]
fn test_recovery_mode_accepts_expired_journal_for_startup_sweep() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let encoded = encode_recovery_journal_for_tests(&recovery_journal());
    write_journal(&root.path, 0, encoded.as_bytes())?;

    assert!(parse_recovery_journal_for_recovery(encoded.as_bytes(), 200).is_ok());
    assert_eq!(
        load_recovery_journal_files_for_recovery(&root.path, 200)?.len(),
        1
    );
    Ok(())
}

#[test]
fn test_recovery_loader_allows_multiple_files_per_family_within_bound() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let encoded = encode_recovery_journal_for_tests(&recovery_journal());
    for index in 0..9 {
        write_journal(&root.path, index, encoded.as_bytes())?;
    }

    assert_eq!(
        load_recovery_journal_files_for_recovery(&root.path, 100)?.len(),
        9
    );
    Ok(())
}

fn supervisor_path_io_error(context: &str, path: &Path, error: &std::io::Error) -> PlatformError {
    PlatformError::new(
        ErrorCode::Fatal,
        format!("{context} failed for {}: {error}", path.display()),
    )
}
