//! `RecoveryProvider` 的公开 API 合同测试。
//!
//! 边界：只构造纯值与 ready future；不读取 journal、不观察进程、不删除文件。
//!
//! 不变量：request/receipt 的 bounds 与 identity/action 组合必须 fail-closed；
//! fake provider 必须通过 trait 泛型调用并返回结构化 receipt。

mod common;

use std::future::Future;
use std::path::PathBuf;
use std::task::{Context, Poll, Waker};

use assistant_platform_api::{
    ErrorCode, MAX_RECOVERY_JOURNAL_FAMILIES, PlatformError, PlatformResult, RecoveryAction,
    RecoveryIssue, RecoveryJournalPhase, RecoveryJournalReceipt, RecoveryMode, RecoveryProvider,
    RecoveryReceipt, RecoveryRequest, Timeout,
};
use common::ok_or_fail;

fn poll_once<F: Future>(future: F) -> Option<F::Output> {
    let mut context = Context::from_waker(Waker::noop());
    let mut future = std::pin::pin!(future);
    match future.as_mut().poll(&mut context) {
        Poll::Ready(output) => Some(output),
        Poll::Pending => None,
    }
}

fn root() -> PathBuf {
    std::env::temp_dir().join("assistant-platform-api-task-441")
}

fn startup_request() -> RecoveryRequest {
    ok_or_fail(
        RecoveryRequest::new(
            RecoveryMode::Startup,
            root(),
            "request-441".to_string(),
            Timeout::from_millis(2500),
            MAX_RECOVERY_JOURNAL_FAMILIES,
        ),
        "valid startup request",
    )
}

fn journal(
    journal_id: &str,
    identity_matched: bool,
    action: RecoveryAction,
    remaining_files: usize,
) -> RecoveryJournalReceipt {
    ok_or_fail(
        RecoveryJournalReceipt::new(
            journal_id.to_string(),
            RecoveryJournalPhase::Open,
            identity_matched,
            action,
            remaining_files,
        ),
        "valid journal receipt",
    )
}

fn assert_invalid_argument<T: std::fmt::Debug>(result: PlatformResult<T>) {
    assert_eq!(
        result.err().map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
}

#[derive(Clone)]
struct FakeProvider {
    receipt: RecoveryReceipt,
}

impl RecoveryProvider for FakeProvider {
    fn sweep(
        &self,
        request: RecoveryRequest,
    ) -> impl Future<Output = PlatformResult<RecoveryReceipt>> + Send {
        let receipt = self.receipt.clone();
        async move {
            let _request_id = request.request_id().to_string();
            Ok(receipt)
        }
    }
}

fn run_provider<P: RecoveryProvider>(
    provider: &P,
    request: RecoveryRequest,
) -> PlatformResult<RecoveryReceipt> {
    let output = poll_once(provider.sweep(request));
    assert!(output.is_some(), "fake recovery provider must be ready");
    let Some(result) = output else {
        unreachable!("`assert!` 已保证 output 是 Some")
    };
    result
}

#[test]
fn test_recovery_request_validates_bounds_and_exposes_values() {
    let request = startup_request();
    assert_eq!(request.mode(), &RecoveryMode::Startup);
    assert_eq!(request.journal_root(), root());
    assert_eq!(request.request_id(), "request-441");
    assert_eq!(request.timeout(), Timeout::from_millis(2500));
    assert_eq!(
        request.max_journal_families(),
        MAX_RECOVERY_JOURNAL_FAMILIES
    );

    let task_end = ok_or_fail(
        RecoveryRequest::new(
            RecoveryMode::TaskEnd {
                task_id: "task-441".to_string(),
                session_id: "session-441".to_string(),
            },
            root(),
            "request_441".to_string(),
            Timeout::from_millis(1),
            1,
        ),
        "valid task-end request",
    );
    assert!(matches!(
        task_end.mode(),
        RecoveryMode::TaskEnd {
            task_id,
            session_id
        } if task_id == "task-441" && session_id == "session-441"
    ));
}

#[test]
fn test_recovery_request_rejects_invalid_inputs() {
    let cases = [
        (
            RecoveryMode::Startup,
            PathBuf::from("relative"),
            "request".to_string(),
            Timeout::from_millis(1),
            1,
        ),
        (
            RecoveryMode::Startup,
            root(),
            "bad request".to_string(),
            Timeout::from_millis(1),
            1,
        ),
        (
            RecoveryMode::Startup,
            root(),
            "request".to_string(),
            Timeout::from_millis(0),
            1,
        ),
        (
            RecoveryMode::Startup,
            root(),
            "request".to_string(),
            Timeout::from_millis(1),
            0,
        ),
        (
            RecoveryMode::Startup,
            root(),
            "request".to_string(),
            Timeout::from_millis(1),
            MAX_RECOVERY_JOURNAL_FAMILIES.saturating_add(1),
        ),
        (
            RecoveryMode::TaskEnd {
                task_id: String::new(),
                session_id: "session".to_string(),
            },
            root(),
            "request".to_string(),
            Timeout::from_millis(1),
            1,
        ),
        (
            RecoveryMode::TaskEnd {
                task_id: "task".to_string(),
                session_id: "bad\nsession".to_string(),
            },
            root(),
            "request".to_string(),
            Timeout::from_millis(1),
            1,
        ),
    ];

    for (mode, journal_root, request_id, timeout, max_journal_families) in cases {
        assert_invalid_argument(RecoveryRequest::new(
            mode,
            journal_root,
            request_id,
            timeout,
            max_journal_families,
        ));
    }
}

#[test]
fn test_journal_receipt_rejects_inconsistent_actions() {
    assert_invalid_argument(RecoveryJournalReceipt::new(
        String::new(),
        RecoveryJournalPhase::Open,
        true,
        RecoveryAction::Observed,
        0,
    ));
    assert_invalid_argument(RecoveryJournalReceipt::new(
        "journal".to_string(),
        RecoveryJournalPhase::Open,
        true,
        RecoveryAction::Observed,
        MAX_RECOVERY_JOURNAL_FAMILIES.saturating_add(1),
    ));
    assert_invalid_argument(RecoveryJournalReceipt::new(
        "journal".to_string(),
        RecoveryJournalPhase::Open,
        false,
        RecoveryAction::TerminatedProcessTree,
        0,
    ));
    assert_invalid_argument(RecoveryJournalReceipt::new(
        "journal".to_string(),
        RecoveryJournalPhase::Open,
        true,
        RecoveryAction::RemovedJournal,
        1,
    ));
    assert_invalid_argument(RecoveryJournalReceipt::new(
        "journal".to_string(),
        RecoveryJournalPhase::Open,
        true,
        RecoveryAction::RetainedJournal,
        0,
    ));

    let receipt = journal("journal-1", true, RecoveryAction::TerminatedProcessTree, 1);
    assert_eq!(receipt.journal_id(), "journal-1");
    assert_eq!(receipt.phase(), RecoveryJournalPhase::Open);
    assert!(receipt.identity_matched());
    assert_eq!(receipt.action(), RecoveryAction::TerminatedProcessTree);
    assert_eq!(receipt.remaining_files(), 1);
}

#[test]
fn test_recovery_receipt_computes_clean_and_counts() {
    let clean = ok_or_fail(
        RecoveryReceipt::new(
            vec![
                journal("journal-1", true, RecoveryAction::RemovedJournal, 0),
                journal("journal-2", true, RecoveryAction::TerminatedProcessTree, 1),
            ],
            Vec::new(),
        ),
        "clean receipt",
    );
    assert!(clean.is_clean());
    assert_eq!(clean.retained_journal_count(), 0);
    assert_eq!(clean.terminated_process_tree_count(), 1);
    assert_eq!(clean.journals().len(), 2);
    assert!(clean.issues().is_empty());

    let issue = RecoveryIssue::new(
        RecoveryJournalPhase::Writing,
        true,
        PlatformError::new(ErrorCode::VerifyFailed, "identity mismatch"),
    );
    assert_eq!(issue.phase(), RecoveryJournalPhase::Writing);
    assert!(issue.retained_journal());
    assert_eq!(issue.code(), ErrorCode::VerifyFailed);
    assert_eq!(issue.error().message(), "identity mismatch");

    let retained = ok_or_fail(
        RecoveryReceipt::new(
            vec![journal(
                "journal-3",
                false,
                RecoveryAction::RetainedJournal,
                2,
            )],
            vec![issue],
        ),
        "retained receipt",
    );
    assert!(!retained.is_clean());
    assert_eq!(retained.retained_journal_count(), 1);
    assert_eq!(retained.terminated_process_tree_count(), 0);
    assert_eq!(retained.issues().len(), 1);
}

#[test]
fn test_recovery_receipt_rejects_bound_and_duplicate_violations() {
    let duplicate = journal("journal-1", true, RecoveryAction::Observed, 1);
    assert_invalid_argument(RecoveryReceipt::new(
        vec![duplicate.clone(), duplicate],
        Vec::new(),
    ));

    let mut journals = Vec::new();
    for index in 0..=MAX_RECOVERY_JOURNAL_FAMILIES {
        journals.push(journal(
            &format!("journal-{index}"),
            true,
            RecoveryAction::Observed,
            1,
        ));
    }
    assert_invalid_argument(RecoveryReceipt::new(journals, Vec::new()));

    let issue = RecoveryIssue::new(
        RecoveryJournalPhase::Open,
        true,
        PlatformError::new(ErrorCode::Transient, "retry"),
    );
    let issues = std::iter::repeat_n(issue, MAX_RECOVERY_JOURNAL_FAMILIES.saturating_add(1))
        .collect::<Vec<_>>();
    assert_invalid_argument(RecoveryReceipt::new(Vec::new(), issues));
}

#[test]
fn test_fake_provider_is_called_through_generic_trait() {
    let receipt = ok_or_fail(
        RecoveryReceipt::new(
            vec![journal(
                "journal-1",
                true,
                RecoveryAction::RemovedJournal,
                0,
            )],
            Vec::new(),
        ),
        "fake provider receipt",
    );
    let provider = FakeProvider {
        receipt: receipt.clone(),
    };
    let actual = ok_or_fail(
        run_provider(&provider, startup_request()),
        "generic provider call",
    );
    assert_eq!(actual, receipt);
}
