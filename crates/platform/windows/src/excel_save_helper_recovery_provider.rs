//! Windows implementation of the application-neutral recovery provider.
//!
//! Responsibilities:
//! - validate one explicit journal root and group bounded journal files by family;
//! - observe complete helper/Excel identity before every destructive action;
//! - wait for helper exit, terminate only a verified Excel process tree, and remove
//!   evidence only after helper/Excel convergence;
//! - project failures as bounded `RecoveryReceipt` issues with existing `ErrorCode`s.
//!
//! Boundaries:
//! - this module is production-private and does not decide Host invocation timing;
//! - it does not call COM, open a workbook, register a Tool, or expose handles;
//! - it never accepts a PID, path, or journal root that has not been fully validated.
//!
//! Invariants:
//! 1. helper live => no Excel termination;
//! 2. `excel_identity=null` never triggers process termination;
//! 3. every journal is re-read and compared immediately before destructive work;
//! 4. a failure retains the journal and prevents later destructive work in the sweep.
//!
//! Related: ADR-0117 D1/D2/D7/D8, TASK-441, TASK-442.

use std::collections::BTreeMap;
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use assistant_platform_api::{
    ErrorCode, PlatformError, PlatformResult, RecoveryAction as PublicRecoveryAction,
    RecoveryIssue, RecoveryJournalPhase, RecoveryJournalReceipt, RecoveryMode, RecoveryProvider,
    RecoveryReceipt, RecoveryRequest,
};

use crate::excel_process::{ensure_local_drive, process_identity};
use crate::excel_save_helper_recovery_identity::{
    ProcessIdentity, recovery_io_error, same_identity,
};
use crate::excel_save_helper_recovery_runtime::{
    RecoveryAction, RecoveryJournalFile, RecoveryPhase, RecoveryProcessState,
    classify_process_identity, decide_recovery_action, load_recovery_journal_files_for_recovery,
    parse_recovery_journal_for_recovery,
};

const MAX_RECOVERY_TIMEOUT_MS: u64 = 30_000;
const RECOVERY_POLL_INTERVAL: Duration = Duration::from_millis(20);
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

/// Production Windows recovery provider.
///
/// The provider has no configuration of its own. Every sweep receives an explicit
/// canonical journal root and bounded timeout from `RecoveryRequest`.
#[derive(Debug, Default)]
pub struct WindowsRecoveryProvider;

impl WindowsRecoveryProvider {
    /// Construct the Windows provider.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl RecoveryProvider for WindowsRecoveryProvider {
    fn sweep(
        &self,
        request: RecoveryRequest,
    ) -> impl Future<Output = PlatformResult<RecoveryReceipt>> + Send {
        let result = unix_time_seconds().and_then(|now_utc| {
            let operations = WindowsRecoveryOperations;
            sweep_with_operations(&request, &operations, now_utc)
        });
        std::future::ready(result)
    }
}

trait RecoveryOperations: Send + Sync {
    fn load_journals(&self, root: &Path, now_utc: u64) -> PlatformResult<Vec<RecoveryJournalFile>>;

    fn observe_process(&self, expected: &ProcessIdentity) -> PlatformResult<RecoveryProcessState>;

    fn revalidate_journal(&self, file: &RecoveryJournalFile, now_utc: u64) -> PlatformResult<()>;

    fn terminate_excel_tree(
        &self,
        expected: &ProcessIdentity,
        timeout: Duration,
    ) -> PlatformResult<()>;

    fn remove_journal(&self, file: &RecoveryJournalFile, now_utc: u64) -> PlatformResult<()>;
}

struct WindowsRecoveryOperations;

impl RecoveryOperations for WindowsRecoveryOperations {
    fn load_journals(&self, root: &Path, now_utc: u64) -> PlatformResult<Vec<RecoveryJournalFile>> {
        load_recovery_journal_files_for_recovery(root, now_utc).map_err(map_journal_input_error)
    }

    fn observe_process(&self, expected: &ProcessIdentity) -> PlatformResult<RecoveryProcessState> {
        let observed = match process_identity(expected.process_id) {
            Ok(observed) => observed.map(|identity| ProcessIdentity {
                process_id: identity.process_id,
                start_time_100ns: identity.start_time_100ns,
                executable_path: identity.executable_path,
            }),
            Err(error) if error.code() == ErrorCode::PlatformPermission => {
                return Ok(RecoveryProcessState::AccessDenied);
            }
            Err(error) => return Err(error),
        };
        Ok(classify_process_identity(expected, observed.as_ref()))
    }

    fn revalidate_journal(&self, file: &RecoveryJournalFile, now_utc: u64) -> PlatformResult<()> {
        let content = fs::read(&file.path)
            .map_err(|error| recovery_io_error("re-read recovery journal", &file.path, &error))?;
        let current = parse_recovery_journal_for_recovery(&content, now_utc)
            .map_err(map_journal_input_error)?;
        if current != file.journal {
            return Err(recovery_verify_error(format!(
                "recovery journal changed before destructive action: {}",
                file.path.display()
            )));
        }
        Ok(())
    }

    fn terminate_excel_tree(
        &self,
        expected: &ProcessIdentity,
        timeout: Duration,
    ) -> PlatformResult<()> {
        crate::excel_com_runner::terminate_verified_process_tree(expected, timeout)
    }

    fn remove_journal(&self, file: &RecoveryJournalFile, now_utc: u64) -> PlatformResult<()> {
        self.revalidate_journal(file, now_utc)?;
        fs::remove_file(&file.path)
            .map_err(|error| recovery_io_error("remove recovery journal", &file.path, &error))?;
        match fs::metadata(&file.path) {
            Ok(_) => Err(PlatformError::new(
                ErrorCode::Fatal,
                format!(
                    "recovery journal remained observable after deletion: {}",
                    file.path.display()
                ),
            )),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(recovery_io_error(
                "verify recovery journal deletion",
                &file.path,
                &error,
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct FamilyKey {
    task: u64,
    session: u64,
}

#[derive(Debug)]
struct JournalFamily {
    key: FamilyKey,
    phase: RecoveryPhase,
    helper_identity: ProcessIdentity,
    excel_identity: Option<ProcessIdentity>,
    workbook_path: String,
    pipe_nonce: String,
    deadline_utc: u64,
    files: Vec<RecoveryJournalFile>,
}

impl JournalFamily {
    fn new(file: RecoveryJournalFile) -> Self {
        Self {
            key: FamilyKey {
                task: file.journal.task_id,
                session: file.journal.session_id,
            },
            phase: file.journal.phase,
            helper_identity: file.journal.helper_identity.process.clone(),
            excel_identity: file.journal.excel_identity.clone(),
            workbook_path: file.journal.workbook_path.clone(),
            pipe_nonce: file.journal.helper_identity.pipe_nonce.clone(),
            deadline_utc: file.journal.deadline_utc,
            files: vec![file],
        }
    }

    fn add(&mut self, file: RecoveryJournalFile) -> PlatformResult<()> {
        let journal = &file.journal;
        if !same_identity(&self.helper_identity, &journal.helper_identity.process) {
            return Err(recovery_verify_error(
                "recovery journal family contains helper identity drift",
            ));
        }
        if normalize_path(Path::new(&self.workbook_path))
            != normalize_path(Path::new(&journal.workbook_path))
        {
            return Err(recovery_verify_error(
                "recovery journal family contains workbook path drift",
            ));
        }
        if self.pipe_nonce != journal.helper_identity.pipe_nonce {
            return Err(recovery_verify_error(
                "recovery journal family contains helper pipe nonce drift",
            ));
        }
        if self.deadline_utc != journal.deadline_utc {
            return Err(recovery_verify_error(
                "recovery journal family contains deadline drift",
            ));
        }
        if self
            .files
            .iter()
            .any(|existing| existing.journal.phase == journal.phase)
        {
            return Err(recovery_verify_error(
                "recovery journal family contains a duplicate phase",
            ));
        }
        if let Some(identity) = journal.excel_identity.as_ref() {
            if self
                .excel_identity
                .as_ref()
                .is_some_and(|existing| !same_identity(existing, identity))
            {
                return Err(recovery_verify_error(
                    "recovery journal family contains Excel identity drift",
                ));
            }
            self.excel_identity = Some(identity.clone());
        }
        if phase_rank(journal.phase) > phase_rank(self.phase) {
            self.phase = journal.phase;
        }
        self.files.push(file);
        Ok(())
    }

    fn validate_phase_sequence(&self) -> PlatformResult<()> {
        let mut ranks = self
            .files
            .iter()
            .map(|file| phase_rank(file.journal.phase))
            .collect::<Vec<_>>();
        ranks.sort_unstable();
        for (index, rank) in ranks.iter().enumerate() {
            let expected = u8::try_from(index).map_err(|_| {
                PlatformError::new(ErrorCode::Fatal, "recovery family phase ordinal exceeds u8")
            })?;
            if *rank != expected {
                return Err(recovery_verify_error(
                    "recovery journal family contains a non-contiguous phase sequence",
                ));
            }
        }
        Ok(())
    }

    fn journal_id(&self) -> String {
        format!("{}-{}", self.key.task, self.key.session)
    }
}

struct RecoveryOutcome {
    receipt: RecoveryJournalReceipt,
    issue: Option<RecoveryIssue>,
}

fn sweep_with_operations(
    request: &RecoveryRequest,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
) -> PlatformResult<RecoveryReceipt> {
    validate_request_timeout(request)?;
    let journal_root = canonicalize_recovery_root(request.journal_root())?;
    let files = operations.load_journals(&journal_root, now_utc)?;
    let families = build_families(files)?;
    let selected = select_families(families, request.mode())?;
    if selected.len() > request.max_journal_families() {
        return Err(PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "recovery family count {} exceeds request limit {}",
                selected.len(),
                request.max_journal_families()
            ),
        ));
    }

    let timeout = Duration::from_millis(request.timeout().millis());
    let deadline = Instant::now() + timeout;
    let mut receipts = Vec::new();
    let mut issues = Vec::new();
    let mut destructive_work_allowed = true;
    for family in &selected {
        let outcome = if destructive_work_allowed {
            recover_family(family, operations, now_utc, deadline)?
        } else {
            skipped_family(family)?
        };
        if outcome.issue.is_some() {
            destructive_work_allowed = false;
        }
        receipts.push(outcome.receipt);
        if let Some(issue) = outcome.issue {
            issues.push(issue);
        }
    }
    RecoveryReceipt::new(receipts, issues)
}

fn recover_family(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
    deadline: Instant,
) -> PlatformResult<RecoveryOutcome> {
    let phase = public_phase(family.phase);
    let helper_state = match wait_for_helper_exit(&family.helper_identity, operations, deadline) {
        Ok(state) => state,
        Err(error) => {
            return retained_outcome(family, phase, error);
        }
    };
    let excel_state = match family.excel_identity.as_ref() {
        Some(identity) => match operations.observe_process(identity) {
            Ok(state) => Some(state),
            Err(error) => {
                return retained_outcome(family, phase, error);
            }
        },
        None => None,
    };
    let action = decide_recovery_action(helper_state, excel_state);
    match action {
        RecoveryAction::WaitForHelper => retained_issue_outcome(
            family,
            phase,
            PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "Excel recovery helper remained live until the sweep deadline",
            ),
        ),
        RecoveryAction::Incident => {
            let error = incident_error(helper_state, excel_state);
            retained_issue_outcome(family, phase, error)
        }
        RecoveryAction::RemoveJournal => {
            if let Err(error) = revalidate_family(family, operations, now_utc) {
                return retained_issue_outcome(family, phase, error);
            }
            finish_journal_removal(
                family,
                phase,
                PublicRecoveryAction::RemovedJournal,
                false,
                operations,
                now_utc,
            )
        }
        RecoveryAction::TerminateExcel => {
            terminate_and_remove_excel(family, operations, now_utc, deadline)
        }
    }
}

fn terminate_and_remove_excel(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
    deadline: Instant,
) -> PlatformResult<RecoveryOutcome> {
    let phase = public_phase(family.phase);
    if let Err(error) = revalidate_family(family, operations, now_utc) {
        return retained_issue_outcome(family, phase, error);
    }
    let helper_recheck = match operations.observe_process(&family.helper_identity) {
        Ok(state) => state,
        Err(error) => return retained_issue_outcome(family, phase, error),
    };
    if helper_recheck != RecoveryProcessState::Missing {
        return retained_issue_outcome(
            family,
            phase,
            recovery_verify_error("helper identity changed before Excel termination"),
        );
    }
    let Some(excel_identity) = family.excel_identity.as_ref() else {
        return retained_issue_outcome(
            family,
            phase,
            PlatformError::new(
                ErrorCode::Fatal,
                "recovery termination decision lost its Excel identity",
            ),
        );
    };
    let excel_recheck = match operations.observe_process(excel_identity) {
        Ok(state) => state,
        Err(error) => return retained_issue_outcome(family, phase, error),
    };
    if excel_recheck != RecoveryProcessState::Matching {
        return retained_issue_outcome(
            family,
            phase,
            recovery_verify_error("Excel identity changed before recovery termination"),
        );
    }
    let timeout = deadline.saturating_duration_since(Instant::now());
    if timeout.is_zero() {
        return retained_issue_outcome(
            family,
            phase,
            PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "recovery deadline expired before Excel termination",
            ),
        );
    }
    if let Err(error) = operations.terminate_excel_tree(excel_identity, timeout) {
        return retained_issue_outcome(family, phase, error);
    }
    let post_termination = match operations.observe_process(excel_identity) {
        Ok(state) => state,
        Err(error) => return retained_issue_outcome(family, phase, error),
    };
    if post_termination != RecoveryProcessState::Missing {
        return retained_issue_outcome(
            family,
            phase,
            PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "Excel identity remained live after verified process-tree termination",
            ),
        );
    }
    finish_journal_removal(
        family,
        phase,
        PublicRecoveryAction::TerminatedProcessTree,
        true,
        operations,
        now_utc,
    )
}

fn wait_for_helper_exit(
    identity: &ProcessIdentity,
    operations: &dyn RecoveryOperations,
    deadline: Instant,
) -> PlatformResult<RecoveryProcessState> {
    loop {
        let state = operations.observe_process(identity)?;
        if state != RecoveryProcessState::Matching || Instant::now() >= deadline {
            return Ok(state);
        }
        std::thread::sleep(RECOVERY_POLL_INTERVAL);
    }
}

fn revalidate_family(
    family: &JournalFamily,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
) -> PlatformResult<()> {
    for file in &family.files {
        operations.revalidate_journal(file, now_utc)?;
    }
    Ok(())
}

fn finish_journal_removal(
    family: &JournalFamily,
    phase: RecoveryJournalPhase,
    action: PublicRecoveryAction,
    identity_matched: bool,
    operations: &dyn RecoveryOperations,
    now_utc: u64,
) -> PlatformResult<RecoveryOutcome> {
    let mut removed = 0_usize;
    for file in &family.files {
        if let Err(error) = operations.remove_journal(file, now_utc) {
            let remaining = family.files.len().saturating_sub(removed);
            let failure_action = if action == PublicRecoveryAction::TerminatedProcessTree {
                PublicRecoveryAction::TerminatedProcessTree
            } else {
                PublicRecoveryAction::RetainedJournal
            };
            let receipt = RecoveryJournalReceipt::new(
                family.journal_id(),
                phase,
                identity_matched,
                failure_action,
                remaining,
            )?;
            return Ok(RecoveryOutcome {
                receipt,
                issue: Some(RecoveryIssue::new(phase, true, error)),
            });
        }
        removed = removed.saturating_add(1);
    }
    Ok(RecoveryOutcome {
        receipt: RecoveryJournalReceipt::new(
            family.journal_id(),
            phase,
            identity_matched,
            action,
            0,
        )?,
        issue: None,
    })
}

fn retained_outcome(
    family: &JournalFamily,
    phase: RecoveryJournalPhase,
    error: PlatformError,
) -> PlatformResult<RecoveryOutcome> {
    retained_issue_outcome(family, phase, error)
}

fn retained_issue_outcome(
    family: &JournalFamily,
    phase: RecoveryJournalPhase,
    error: PlatformError,
) -> PlatformResult<RecoveryOutcome> {
    Ok(RecoveryOutcome {
        receipt: RecoveryJournalReceipt::new(
            family.journal_id(),
            phase,
            false,
            PublicRecoveryAction::RetainedJournal,
            family.files.len(),
        )?,
        issue: Some(RecoveryIssue::new(phase, true, error)),
    })
}

fn skipped_family(family: &JournalFamily) -> PlatformResult<RecoveryOutcome> {
    let phase = public_phase(family.phase);
    Ok(RecoveryOutcome {
        receipt: RecoveryJournalReceipt::new(
            family.journal_id(),
            phase,
            false,
            PublicRecoveryAction::RetainedJournal,
            family.files.len(),
        )?,
        issue: Some(RecoveryIssue::new(
            phase,
            true,
            PlatformError::new(
                ErrorCode::Fatal,
                "recovery family was retained after an earlier incident",
            ),
        )),
    })
}

fn build_families(files: Vec<RecoveryJournalFile>) -> PlatformResult<Vec<JournalFamily>> {
    let mut families = BTreeMap::<FamilyKey, JournalFamily>::new();
    for file in files {
        let key = FamilyKey {
            task: file.journal.task_id,
            session: file.journal.session_id,
        };
        if let Some(family) = families.get_mut(&key) {
            family.add(file)?;
        } else {
            families.insert(key, JournalFamily::new(file));
        }
    }
    let families = families.into_values().collect::<Vec<_>>();
    for family in &families {
        family.validate_phase_sequence()?;
    }
    Ok(families)
}

fn select_families(
    families: Vec<JournalFamily>,
    mode: &RecoveryMode,
) -> PlatformResult<Vec<JournalFamily>> {
    match mode {
        RecoveryMode::Startup => Ok(families),
        RecoveryMode::TaskEnd {
            task_id,
            session_id,
        } => {
            let task_id = parse_canonical_identifier("task_id", task_id)?;
            let session_id = parse_canonical_identifier("session_id", session_id)?;
            Ok(families
                .into_iter()
                .filter(|family| family.key.task == task_id && family.key.session == session_id)
                .collect())
        }
        _ => Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            "unsupported recovery mode for the Windows provider",
        )),
    }
}

fn parse_canonical_identifier(field: &str, value: &str) -> PlatformResult<u64> {
    let parsed = value.parse::<u64>().map_err(|error| {
        PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            format!("recovery {field} must be an unsigned integer: {error}"),
        )
    })?;
    if parsed.to_string() != value {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            format!("recovery {field} must use canonical unsigned integer form"),
        ));
    }
    if parsed == 0 {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            format!("recovery {field} must be non-zero"),
        ));
    }
    Ok(parsed)
}

fn validate_request_timeout(request: &RecoveryRequest) -> PlatformResult<()> {
    if request.timeout().millis() > MAX_RECOVERY_TIMEOUT_MS {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            format!("recovery timeout exceeds {MAX_RECOVERY_TIMEOUT_MS} ms"),
        ));
    }
    Ok(())
}

fn canonicalize_recovery_root(root: &Path) -> PlatformResult<PathBuf> {
    let input_metadata = fs::symlink_metadata(root)
        .map_err(|error| recovery_io_error("inspect recovery journal root", root, &error))?;
    if is_reparse_metadata(&input_metadata) {
        return Err(recovery_verify_error(
            "recovery journal root must not be a reparse point",
        ));
    }
    let canonical = fs::canonicalize(root)
        .map_err(|error| recovery_io_error("canonicalize recovery journal root", root, &error))?;
    if !canonical.is_dir() {
        return Err(recovery_verify_error(
            "recovery journal root must identify a directory",
        ));
    }
    let metadata = fs::symlink_metadata(&canonical)
        .map_err(|error| recovery_io_error("inspect recovery journal root", &canonical, &error))?;
    if is_reparse_metadata(&metadata) {
        return Err(recovery_verify_error(
            "recovery journal root must not be a reparse point",
        ));
    }
    let canonical_text = canonical.to_string_lossy();
    if canonical_text.starts_with(r"\\?\UNC\") {
        return Err(recovery_verify_error(
            "recovery journal root must be local, not a UNC share",
        ));
    }
    let canonical = canonical_text
        .strip_prefix(r"\\?\")
        .map_or_else(|| canonical.clone(), PathBuf::from);
    ensure_local_drive(&canonical)?;
    Ok(canonical)
}

fn is_reparse_metadata(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn normalize_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\")
        .unwrap_or(&text)
        .replace('/', "\\")
        .to_ascii_lowercase()
}

fn map_journal_input_error(error: PlatformError) -> PlatformError {
    if error.code() == ErrorCode::ToolInvalidArgs {
        recovery_verify_error(error.message().to_owned())
    } else {
        error
    }
}

fn incident_error(
    helper: RecoveryProcessState,
    excel: Option<RecoveryProcessState>,
) -> PlatformError {
    if matches!(helper, RecoveryProcessState::AccessDenied)
        || matches!(excel, Some(RecoveryProcessState::AccessDenied))
    {
        return PlatformError::new(
            ErrorCode::PlatformPermission,
            "recovery process observation was access denied",
        );
    }
    if matches!(helper, RecoveryProcessState::IdentityMismatch)
        || matches!(excel, Some(RecoveryProcessState::IdentityMismatch))
    {
        return recovery_verify_error("recovery process identity did not match its journal");
    }
    PlatformError::new(
        ErrorCode::TargetUnresponsive,
        "recovery could not confirm both helper and Excel absence",
    )
}

fn recovery_verify_error(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::VerifyFailed, message)
}

fn unix_time_seconds() -> PlatformResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("recovery system clock is before the Unix epoch: {error}"),
            )
        })
}

const fn phase_rank(phase: RecoveryPhase) -> u8 {
    match phase {
        RecoveryPhase::Starting => 0,
        RecoveryPhase::Open => 1,
        RecoveryPhase::Writing => 2,
        RecoveryPhase::Saved => 3,
        RecoveryPhase::Closing => 4,
        RecoveryPhase::Terminal => 5,
    }
}

const fn public_phase(phase: RecoveryPhase) -> RecoveryJournalPhase {
    match phase {
        RecoveryPhase::Starting => RecoveryJournalPhase::Starting,
        RecoveryPhase::Open => RecoveryJournalPhase::Open,
        RecoveryPhase::Writing => RecoveryJournalPhase::Writing,
        RecoveryPhase::Saved => RecoveryJournalPhase::Saved,
        RecoveryPhase::Closing => RecoveryJournalPhase::Closing,
        RecoveryPhase::Terminal => RecoveryJournalPhase::Terminal,
    }
}

#[cfg(test)]
#[path = "excel_save_helper_recovery_provider_tests.rs"]
mod tests;
