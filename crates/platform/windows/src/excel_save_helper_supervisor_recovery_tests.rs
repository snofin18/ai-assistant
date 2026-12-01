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

    let wrong_schema = encoded.replace("\"schema_version\":1", "\"schema_version\":2");
    assert!(parse_recovery_journal(wrong_schema.as_bytes(), 100).is_err());

    let bad_workbook = encoded.replace(r"C:\\work\\book.xlsx", r"C:\\work\\book.txt");
    assert!(parse_recovery_journal(bad_workbook.as_bytes(), 100).is_err());
    let remote_workbook = encoded.replace(r"C:\\work\\book.xlsx", r"\\\\server\\share\\book.xlsx");
    assert!(parse_recovery_journal(remote_workbook.as_bytes(), 100).is_err());

    let bad_request = encoded.replace("\"request_id\":\"open\"", "\"request_id\":\"bad!id\"");
    assert!(parse_recovery_journal(bad_request.as_bytes(), 100).is_err());

    let bad_pipe_nonce =
        encoded.replace("\"pipe_nonce\":\"nonce-41\"", "\"pipe_nonce\":\"bad!id\"");
    assert!(parse_recovery_journal(bad_pipe_nonce.as_bytes(), 100).is_err());
}

#[test]
fn test_recovery_decision_matrix_fails_closed() {
    use RecoveryAction::{Incident, RemoveJournal, TerminateExcel, WaitForHelper};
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
        RemoveJournal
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
        let encoded = encode_recovery_journal_for_tests(&journal);
        assert_eq!(parse_recovery_journal(encoded.as_bytes(), 100)?, journal);
    }
    for phase in [
        RecoveryPhase::Writing,
        RecoveryPhase::Saved,
        RecoveryPhase::Closing,
        RecoveryPhase::Terminal,
    ] {
        journal.phase = phase;
        journal.excel_identity = None;
        let encoded = encode_recovery_journal_for_tests(&journal);
        assert!(parse_recovery_journal(encoded.as_bytes(), 100).is_err());
    }
    Ok(())
}

#[test]
fn test_recovery_journal_root_is_hard_bounded() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let encoded = encode_recovery_journal_for_tests(&recovery_journal());
    for index in 0..=MAX_RECOVERY_JOURNALS {
        write_journal(&root.path, index, encoded.as_bytes())?;
    }
    let Err(error) = load_recovery_journals(&root.path, 100) else {
        return Err(supervisor_invalid(
            "journal root above its fixed bound unexpectedly passed",
        ));
    };
    assert_eq!(error.code(), ErrorCode::Fatal);
    Ok(())
}

fn supervisor_path_io_error(context: &str, path: &Path, error: &std::io::Error) -> PlatformError {
    PlatformError::new(
        ErrorCode::Fatal,
        format!("{context} failed for {}: {error}", path.display()),
    )
}
