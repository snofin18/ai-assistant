//! Windows recovery provider tests.
//!
//! Responsibilities:
//! - exercise family grouping, identity gates, timeout, retention, and cleanup;
//! - verify the real Windows process backend against a hidden controlled tree;
//! - keep all fixtures bounded and outside real Excel/COM.
//!
//! Boundaries:
//! - fake tests never start a process;
//! - the real test starts only the hidden project-owned sleeper tree and never Excel.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use assistant_platform_api::{
    ErrorCode, PlatformError, PlatformResult, RecoveryAction as PublicRecoveryAction, RecoveryMode,
    RecoveryRequest, Timeout,
};

use super::*;
use crate::excel_save_helper_recovery_runtime::{
    RecoveryHelperIdentity, RecoveryJournal, encode_recovery_journal_for_tests,
    parse_recovery_journal_for_recovery,
};

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);

struct TestRoot {
    parent_root: PathBuf,
    path: PathBuf,
}

impl TestRoot {
    fn new() -> PlatformResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let parent_root = std::env::temp_dir().join(format!(
            "assistant-task442-recovery-{}-{sequence}",
            std::process::id()
        ));
        let path = parent_root.join("journals");
        fs::create_dir_all(&path).map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("create recovery test root failed: {error}"),
            )
        })?;
        Ok(Self { parent_root, path })
    }

    fn fixture_root(&self) -> &Path {
        &self.parent_root
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.parent_root).is_err() {
            // Test roots are best-effort cleanup after the assertion result is fixed.
        }
    }
}

#[derive(Debug, Clone)]
enum FakeProcess {
    Missing,
    Matching(ProcessIdentity),
    AccessDenied,
}

struct FakeOperations {
    files: Vec<RecoveryJournalFile>,
    processes: Mutex<BTreeMap<u32, FakeProcess>>,
    fail_remove_at: Mutex<Option<usize>>,
    removals: Mutex<usize>,
}

impl FakeOperations {
    fn new(files: Vec<RecoveryJournalFile>) -> Self {
        Self {
            files,
            processes: Mutex::new(BTreeMap::new()),
            fail_remove_at: Mutex::new(None),
            removals: Mutex::new(0),
        }
    }

    fn set_process(&self, process_id: u32, process: FakeProcess) -> PlatformResult<()> {
        lock(&self.processes)?.insert(process_id, process);
        Ok(())
    }

    fn fail_remove_at(&self, index: usize) -> PlatformResult<()> {
        *lock(&self.fail_remove_at)? = Some(index);
        Ok(())
    }

    fn removals(&self) -> PlatformResult<usize> {
        Ok(*lock(&self.removals)?)
    }
}

impl RecoveryOperations for FakeOperations {
    fn load_journals(
        &self,
        _root: &Path,
        _now_utc: u64,
    ) -> PlatformResult<Vec<RecoveryJournalFile>> {
        Ok(self.files.clone())
    }

    fn observe_process(&self, expected: &ProcessIdentity) -> PlatformResult<RecoveryProcessState> {
        let process = lock(&self.processes)?
            .get(&expected.process_id)
            .cloned()
            .unwrap_or(FakeProcess::Missing);
        Ok(match process {
            FakeProcess::Missing => RecoveryProcessState::Missing,
            FakeProcess::Matching(observed) => classify_process_identity(expected, Some(&observed)),
            FakeProcess::AccessDenied => RecoveryProcessState::AccessDenied,
        })
    }

    fn revalidate_journal(&self, _file: &RecoveryJournalFile, _now_utc: u64) -> PlatformResult<()> {
        // STUB(TASK-442): fake tests exercise orchestration; the real controlled
        // process test covers provider file revalidation and termination together.
        Ok(())
    }

    fn terminate_excel_tree(
        &self,
        expected: &ProcessIdentity,
        _timeout: Duration,
    ) -> PlatformResult<()> {
        lock(&self.processes)?.insert(expected.process_id, FakeProcess::Missing);
        Ok(())
    }

    fn remove_journal(&self, _file: &RecoveryJournalFile, _now_utc: u64) -> PlatformResult<()> {
        let removal_index = *lock(&self.removals)?;
        let should_fail = lock(&self.fail_remove_at)?.is_some_and(|index| index == removal_index);
        if should_fail {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "injected recovery journal cleanup failure",
            ));
        }
        let mut removals = lock(&self.removals)?;
        *removals = removals.saturating_add(1);
        drop(removals);
        Ok(())
    }
}

fn lock<T>(value: &Mutex<T>) -> PlatformResult<MutexGuard<'_, T>> {
    value
        .lock()
        .map_err(|_| PlatformError::new(ErrorCode::Fatal, "recovery test mutex was poisoned"))
}

fn fake_process_identity(process_id: u32) -> ProcessIdentity {
    ProcessIdentity {
        process_id,
        start_time_100ns: u64::from(process_id) * 100,
        executable_path: format!(r"C:\test\process-{process_id}.exe"),
    }
}

fn journal(
    request_id: &str,
    phase: RecoveryPhase,
    helper: ProcessIdentity,
    excel: Option<ProcessIdentity>,
) -> RecoveryJournal {
    RecoveryJournal {
        request_id: request_id.to_owned(),
        task_id: 7,
        session_id: 9,
        helper_identity: RecoveryHelperIdentity {
            process: helper,
            pipe_nonce: "nonce-441".to_owned(),
        },
        excel_identity: excel,
        workbook_path: r"C:\work\book.xlsx".to_owned(),
        phase,
        created_at_utc: 1,
        deadline_utc: 10_000_000_000,
        result_summary: "accepted".to_owned(),
    }
}

fn journal_file(root: &Path, name: &str, journal: RecoveryJournal) -> RecoveryJournalFile {
    RecoveryJournalFile {
        path: root.join(name),
        journal,
    }
}

fn family_files(
    root: &Path,
    request_id: &str,
    latest_phase: RecoveryPhase,
    helper: &ProcessIdentity,
    excel: &ProcessIdentity,
) -> Vec<RecoveryJournalFile> {
    let latest_rank = phase_rank(latest_phase);
    [
        RecoveryPhase::Starting,
        RecoveryPhase::Open,
        RecoveryPhase::Writing,
        RecoveryPhase::Saved,
        RecoveryPhase::Closing,
        RecoveryPhase::Terminal,
    ]
    .into_iter()
    .enumerate()
    .filter(|(index, _phase)| u8::try_from(*index).is_ok_and(|rank| rank <= latest_rank))
    .map(|(index, phase)| {
        let excel_identity =
            (phase_rank(phase) >= phase_rank(RecoveryPhase::Writing)).then(|| excel.to_owned());
        journal_file(
            root,
            &format!("{request_id}-{index}.json"),
            journal(
                &format!("{request_id}-{index}"),
                phase,
                helper.to_owned(),
                excel_identity,
            ),
        )
    })
    .collect()
}

fn request(root: &Path, mode: RecoveryMode, timeout_ms: u64) -> PlatformResult<RecoveryRequest> {
    RecoveryRequest::new(
        mode,
        root.to_path_buf(),
        format!("request-{}", NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed)),
        Timeout::from_millis(timeout_ms),
        8,
    )
}

fn sweep(
    request: &RecoveryRequest,
    operations: &FakeOperations,
) -> PlatformResult<RecoveryReceipt> {
    sweep_with_operations(request, operations, unix_time_seconds()?)
}

#[test]
fn test_recovery_provider_removes_converged_journal() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(41);
    let excel = fake_process_identity(43);
    let operations = FakeOperations::new(family_files(
        &root.path,
        "write",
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
    assert!(receipt.is_clean());
    assert_eq!(receipt.journals().len(), 1);
    assert_eq!(
        receipt
            .journals()
            .first()
            .map(RecoveryJournalReceipt::action),
        Some(PublicRecoveryAction::RemovedJournal)
    );
    assert_eq!(operations.removals()?, 3);
    Ok(())
}

#[test]
fn test_recovery_provider_waits_without_killing_live_helper() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(51);
    let excel = fake_process_identity(53);
    let operations = FakeOperations::new(family_files(
        &root.path,
        "save",
        RecoveryPhase::Saved,
        &helper,
        &excel,
    ));
    operations.set_process(helper.process_id, FakeProcess::Matching(helper))?;
    operations.set_process(excel.process_id, FakeProcess::Matching(excel))?;

    let receipt = sweep(&request(&root.path, RecoveryMode::Startup, 1)?, &operations)?;
    assert!(!receipt.is_clean());
    assert_eq!(operations.removals()?, 0);
    assert_eq!(
        receipt.issues().first().map(RecoveryIssue::code),
        Some(ErrorCode::TargetUnresponsive)
    );
    Ok(())
}

#[test]
fn test_recovery_provider_null_excel_identity_never_kills() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(61);
    let operations = FakeOperations::new(family_files(
        &root.path,
        "open",
        RecoveryPhase::Open,
        &helper,
        &fake_process_identity(62),
    ));
    operations.set_process(helper.process_id, FakeProcess::Missing)?;

    let receipt = sweep(
        &request(&root.path, RecoveryMode::Startup, 2_000)?,
        &operations,
    )?;
    assert!(!receipt.is_clean());
    assert_eq!(operations.removals()?, 0);
    assert_eq!(
        receipt.issues().first().map(RecoveryIssue::code),
        Some(ErrorCode::TargetUnresponsive)
    );
    Ok(())
}

#[test]
fn test_recovery_provider_terminates_only_matching_excel_tree() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(71);
    let excel = fake_process_identity(73);
    let operations = FakeOperations::new(family_files(
        &root.path,
        "close",
        RecoveryPhase::Closing,
        &helper,
        &excel,
    ));
    operations.set_process(helper.process_id, FakeProcess::Missing)?;
    operations.set_process(excel.process_id, FakeProcess::Matching(excel))?;

    let receipt = sweep(
        &request(&root.path, RecoveryMode::Startup, 2_000)?,
        &operations,
    )?;
    assert!(receipt.is_clean());
    assert_eq!(receipt.terminated_process_tree_count(), 1);
    assert_eq!(operations.removals()?, 5);
    Ok(())
}

#[test]
fn test_recovery_provider_rejects_identity_and_access_incidents() -> PlatformResult<()> {
    for (process_id, fake_process, expected_code) in [
        (
            81,
            FakeProcess::Matching(ProcessIdentity {
                process_id: 81,
                start_time_100ns: 8_101,
                executable_path: r"C:\test\process-81.exe".to_owned(),
            }),
            ErrorCode::VerifyFailed,
        ),
        (83, FakeProcess::AccessDenied, ErrorCode::PlatformPermission),
    ] {
        let root = TestRoot::new()?;
        let helper = fake_process_identity(80);
        let excel = fake_process_identity(process_id);
        let operations = FakeOperations::new(family_files(
            &root.path,
            "close",
            RecoveryPhase::Closing,
            &helper,
            &excel,
        ));
        operations.set_process(helper.process_id, FakeProcess::Missing)?;
        operations.set_process(process_id, fake_process)?;
        let receipt = sweep(
            &request(&root.path, RecoveryMode::Startup, 2_000)?,
            &operations,
        )?;
        assert!(!receipt.is_clean());
        assert_eq!(
            receipt.issues().first().map(RecoveryIssue::code),
            Some(expected_code)
        );
    }
    Ok(())
}

#[test]
fn test_recovery_provider_reports_partial_cleanup_without_clean_receipt() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(91);
    let excel = fake_process_identity(93);
    let operations = FakeOperations::new(family_files(
        &root.path,
        "partial",
        RecoveryPhase::Saved,
        &helper,
        &excel,
    ));
    operations.set_process(helper.process_id, FakeProcess::Missing)?;
    operations.set_process(excel.process_id, FakeProcess::Missing)?;
    operations.fail_remove_at(1)?;

    let receipt = sweep(
        &request(&root.path, RecoveryMode::Startup, 2_000)?,
        &operations,
    )?;
    assert!(!receipt.is_clean());
    assert_eq!(
        receipt.issues().first().map(RecoveryIssue::code),
        Some(ErrorCode::Fatal)
    );
    assert_eq!(
        receipt
            .journals()
            .first()
            .map(RecoveryJournalReceipt::remaining_files),
        Some(3)
    );
    Ok(())
}

#[test]
fn test_recovery_provider_task_end_filters_other_sessions() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let helper = fake_process_identity(95);
    let excel = fake_process_identity(97);
    let mut files = family_files(
        &root.path,
        "matching",
        RecoveryPhase::Writing,
        &helper,
        &excel,
    );
    let mut outside = family_files(
        &root.path,
        "outside",
        RecoveryPhase::Writing,
        &fake_process_identity(98),
        &fake_process_identity(99),
    );
    for file in &mut outside {
        file.journal.session_id = 10;
    }
    files.extend(outside);
    let operations = FakeOperations::new(files);
    operations.set_process(helper.process_id, FakeProcess::Missing)?;
    operations.set_process(excel.process_id, FakeProcess::Missing)?;
    let receipt = sweep(
        &request(
            &root.path,
            RecoveryMode::TaskEnd {
                task_id: "7".to_owned(),
                session_id: "9".to_owned(),
            },
            2_000,
        )?,
        &operations,
    )?;
    assert!(receipt.is_clean());
    assert_eq!(receipt.journals().len(), 1);
    assert_eq!(operations.removals()?, 3);
    Ok(())
}

#[test]
fn test_recovery_provider_rejects_noncanonical_task_end_identifiers() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let operations = FakeOperations::new(Vec::new());
    for (task_id, session_id) in [
        ("task-442".to_owned(), "9".to_owned()),
        ("0".to_owned(), "9".to_owned()),
        ("007".to_owned(), "9".to_owned()),
        ("7".to_owned(), "0".to_owned()),
        ("7".to_owned(), "09".to_owned()),
    ] {
        let Err(error) = sweep(
            &request(
                &root.path,
                RecoveryMode::TaskEnd {
                    task_id,
                    session_id,
                },
                2_000,
            )?,
            &operations,
        ) else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "noncanonical TaskEnd identifier unexpectedly passed",
            ));
        };
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }
    Ok(())
}

#[test]
fn test_recovery_provider_rejects_family_drift_before_actions() -> PlatformResult<()> {
    for mutation in ["workbook", "nonce", "deadline", "phase-gap"] {
        let root = TestRoot::new()?;
        let helper = fake_process_identity(104);
        let excel = fake_process_identity(105);
        let mut files = family_files(
            &root.path,
            "family-drift",
            RecoveryPhase::Writing,
            &helper,
            &excel,
        );
        match mutation {
            "workbook" => {
                if let Some(file) = files.last_mut() {
                    file.journal.workbook_path = r"C:\work\other.xlsx".to_owned();
                }
            }
            "nonce" => {
                if let Some(file) = files.last_mut() {
                    file.journal.helper_identity.pipe_nonce = "other-nonce".to_owned();
                }
            }
            "deadline" => {
                if let Some(file) = files.last_mut() {
                    file.journal.deadline_utc = file.journal.deadline_utc.saturating_add(1);
                }
            }
            "phase-gap" => {
                files.remove(0);
            }
            _ => {}
        }
        let operations = FakeOperations::new(files);
        let Err(error) = sweep(
            &request(&root.path, RecoveryMode::Startup, 2_000)?,
            &operations,
        ) else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                format!("family drift {mutation} unexpectedly passed"),
            ));
        };
        assert_eq!(error.code(), ErrorCode::VerifyFailed);
        assert_eq!(operations.removals()?, 0);
    }
    Ok(())
}

#[test]
fn test_recovery_provider_bounds_timeout_and_family_count() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let operations = FakeOperations::new(Vec::new());
    let Err(timeout_error) = sweep(
        &request(
            &root.path,
            RecoveryMode::Startup,
            MAX_RECOVERY_TIMEOUT_MS + 1,
        )?,
        &operations,
    ) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "oversized recovery timeout unexpectedly passed",
        ));
    };
    assert_eq!(timeout_error.code(), ErrorCode::ToolInvalidArgs);

    let helper = fake_process_identity(101);
    let excel = fake_process_identity(103);
    let files = (0_u64..9)
        .flat_map(|index| {
            let mut files = family_files(
                &root.path,
                &format!("request-{index}"),
                RecoveryPhase::Writing,
                &helper,
                &excel,
            );
            for file in &mut files {
                file.journal.task_id = 1_000_u64.saturating_add(index);
                file.journal.session_id = 2_000_u64.saturating_add(index);
            }
            files
        })
        .collect();
    let operations = FakeOperations::new(files);
    let Err(limit_error) = sweep(
        &request(&root.path, RecoveryMode::Startup, 2_000)?,
        &operations,
    ) else {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            "oversized recovery family count unexpectedly passed",
        ));
    };
    assert_eq!(limit_error.code(), ErrorCode::Fatal);
    Ok(())
}

#[test]
fn test_recovery_parser_accepts_expired_journal_only_in_recovery_mode() {
    let journal = journal(
        "expired",
        RecoveryPhase::Writing,
        fake_process_identity(111),
        Some(fake_process_identity(113)),
    );
    let encoded = encode_recovery_journal_for_tests(&journal);
    assert!(parse_recovery_journal_for_recovery(encoded.as_bytes(), 20_000_000_000).is_ok());
}

#[cfg(windows)]
#[path = "excel_save_helper_recovery_provider_controlled_process_tests.rs"]
mod controlled_process_tests;
