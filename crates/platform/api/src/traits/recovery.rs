//! 应用中立的恢复 provider 契约（ADR-0117）。
//!
//! 职责：给 Host 提供 bounded recovery request/receipt 与 trait 形状，使 core/Host
//! 不必依赖 Windows、Excel journal 或 shell。
//!
//! 边界：本模块只定义纯数据类型与 trait，不读取 journal、不观察进程、不执行删除。
//!
//! 不变量：
//! 1. journal root 必须为绝对路径；
//! 2. 单次恢复最多处理 [`MAX_RECOVERY_JOURNAL_FAMILIES`] 个 journal family；
//! 3. identity 未匹配时禁止声明已终止进程树；
//! 4. receipt 只有在没有 issue 且没有 retained journal 时才可 clean。
//!
//! 相关：ADR-0117、`docs/spec/excel-t22-production-save-workflow.md` §2/§8、
//! `tasks/TASK-441-platform-recovery-provider-contract.md`。

use std::future::Future;
use std::path::PathBuf;

use assistant_protocol::ErrorCode;

use crate::error::{PlatformError, PlatformResult};
use crate::traits::Timeout;

/// 单次恢复允许处理的最大 journal family 数。
pub const MAX_RECOVERY_JOURNAL_FAMILIES: usize = 8;

const MAX_RECOVERY_IDENTIFIER_BYTES: usize = 128;
const MAX_RECOVERY_REQUEST_ID_BYTES: usize = 64;

/// 恢复调用入口。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RecoveryMode {
    /// Host 启动时扫描 journal root。
    Startup,
    /// task-end 时恢复指定 task/session。
    TaskEnd {
        /// task id。
        task_id: String,
        /// session id。
        session_id: String,
    },
}

/// 一次恢复扫描请求。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RecoveryRequest {
    mode: RecoveryMode,
    journal_root: PathBuf,
    request_id: String,
    timeout: Timeout,
    max_journal_families: usize,
}

impl RecoveryRequest {
    /// 构造并校验恢复请求。
    ///
    /// # Errors
    /// absolute root、identifier、request id、timeout 或 family 上限无效时返回
    /// `ToolInvalidArgs`。
    pub fn new(
        mode: RecoveryMode,
        journal_root: PathBuf,
        request_id: String,
        timeout: Timeout,
        max_journal_families: usize,
    ) -> PlatformResult<Self> {
        if journal_root.as_os_str().is_empty() || !journal_root.is_absolute() {
            return Err(invalid_argument(
                "recovery journal_root must be a non-empty absolute path",
            ));
        }
        validate_request_id(&request_id)?;
        if timeout.millis() == 0 {
            return Err(invalid_argument("recovery timeout must be non-zero"));
        }
        if !(1..=MAX_RECOVERY_JOURNAL_FAMILIES).contains(&max_journal_families) {
            return Err(invalid_argument(
                "recovery max_journal_families must be between 1 and 8",
            ));
        }
        match &mode {
            RecoveryMode::Startup => {}
            RecoveryMode::TaskEnd {
                task_id,
                session_id,
            } => {
                validate_identifier("task_id", task_id)?;
                validate_identifier("session_id", session_id)?;
            }
        }
        Ok(Self {
            mode,
            journal_root,
            request_id,
            timeout,
            max_journal_families,
        })
    }

    /// 调用入口。
    #[must_use]
    pub const fn mode(&self) -> &RecoveryMode {
        &self.mode
    }

    /// journal root 的调用方输入。
    #[must_use]
    pub fn journal_root(&self) -> &std::path::Path {
        &self.journal_root
    }

    /// 请求关联 id。
    #[must_use]
    pub fn request_id(&self) -> &str {
        &self.request_id
    }

    /// 本次恢复超时。
    #[must_use]
    pub const fn timeout(&self) -> Timeout {
        self.timeout
    }

    /// 本次最多处理的 journal family 数。
    #[must_use]
    pub const fn max_journal_families(&self) -> usize {
        self.max_journal_families
    }
}

/// journal 的稳定恢复阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RecoveryJournalPhase {
    /// helper session 正在建立。
    Starting,
    /// helper 已打开控制通道。
    Open,
    /// 已进入可写阶段。
    Writing,
    /// 保存结果已发布。
    Saved,
    /// 正在关闭。
    Closing,
    /// 已到 terminal phase。
    Terminal,
}

/// provider 对一个 journal family 采取的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RecoveryAction {
    /// 只观察，没有执行破坏动作。
    Observed,
    /// 等待 helper 在 timeout 内退出。
    WaitedForExit,
    /// 在完整 identity 匹配后终止进程树。
    TerminatedProcessTree,
    /// 已删除该 journal family。
    RemovedJournal,
    /// 保留 journal 供人工处理。
    RetainedJournal,
}

/// 单个 journal family 的恢复结果。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RecoveryJournalReceipt {
    journal_id: String,
    phase: RecoveryJournalPhase,
    identity_matched: bool,
    action: RecoveryAction,
    remaining_files: usize,
}

impl RecoveryJournalReceipt {
    /// 构造并校验单个 journal 恢复结果。
    ///
    /// # Errors
    /// journal id、remaining file 上限，或 identity/action 组合无效时返回
    /// `ToolInvalidArgs`。
    pub fn new(
        journal_id: String,
        phase: RecoveryJournalPhase,
        identity_matched: bool,
        action: RecoveryAction,
        remaining_files: usize,
    ) -> PlatformResult<Self> {
        validate_identifier("journal_id", &journal_id)?;
        if remaining_files > MAX_RECOVERY_JOURNAL_FAMILIES {
            return Err(invalid_argument(
                "recovery remaining_files exceeds journal family bound",
            ));
        }
        if action == RecoveryAction::TerminatedProcessTree && !identity_matched {
            return Err(invalid_argument(
                "recovery cannot terminate a process tree without identity match",
            ));
        }
        if action == RecoveryAction::RemovedJournal && remaining_files != 0 {
            return Err(invalid_argument(
                "removed recovery journal must report zero remaining files",
            ));
        }
        if action == RecoveryAction::RetainedJournal && remaining_files == 0 {
            return Err(invalid_argument(
                "retained recovery journal must report remaining files",
            ));
        }
        Ok(Self {
            journal_id,
            phase,
            identity_matched,
            action,
            remaining_files,
        })
    }

    /// journal id。
    #[must_use]
    pub fn journal_id(&self) -> &str {
        &self.journal_id
    }

    /// 观察到的 phase。
    #[must_use]
    pub const fn phase(&self) -> RecoveryJournalPhase {
        self.phase
    }

    /// helper/Excel identity 是否完整匹配。
    #[must_use]
    pub const fn identity_matched(&self) -> bool {
        self.identity_matched
    }

    /// provider 实际采取的动作。
    #[must_use]
    pub const fn action(&self) -> RecoveryAction {
        self.action
    }

    /// 动作完成后该 family 的剩余文件数。
    #[must_use]
    pub const fn remaining_files(&self) -> usize {
        self.remaining_files
    }
}

/// 结构化恢复问题。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RecoveryIssue {
    phase: RecoveryJournalPhase,
    retained_journal: bool,
    error: PlatformError,
}

impl RecoveryIssue {
    /// 构造结构化 issue。
    #[must_use]
    pub const fn new(
        phase: RecoveryJournalPhase,
        retained_journal: bool,
        error: PlatformError,
    ) -> Self {
        Self {
            phase,
            retained_journal,
            error,
        }
    }

    /// 发生问题的 phase。
    #[must_use]
    pub const fn phase(&self) -> RecoveryJournalPhase {
        self.phase
    }

    /// 是否保留 journal。
    #[must_use]
    pub const fn retained_journal(&self) -> bool {
        self.retained_journal
    }

    /// 稳定错误。
    #[must_use]
    pub const fn error(&self) -> &PlatformError {
        &self.error
    }

    /// 稳定错误码。
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        self.error.code()
    }
}

/// 一次恢复扫描的整体 receipt。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RecoveryReceipt {
    journals: Vec<RecoveryJournalReceipt>,
    issues: Vec<RecoveryIssue>,
}

impl RecoveryReceipt {
    /// 构造并校验整体 receipt。
    ///
    /// # Errors
    /// journal/issue 超过 8 条，或 journal id 重复时返回 `ToolInvalidArgs`。
    pub fn new(
        journals: Vec<RecoveryJournalReceipt>,
        issues: Vec<RecoveryIssue>,
    ) -> PlatformResult<Self> {
        if journals.len() > MAX_RECOVERY_JOURNAL_FAMILIES
            || issues.len() > MAX_RECOVERY_JOURNAL_FAMILIES
        {
            return Err(invalid_argument(
                "recovery receipt exceeds bounded journal count",
            ));
        }
        for (index, journal) in journals.iter().enumerate() {
            if journals
                .iter()
                .skip(index.saturating_add(1))
                .any(|candidate| candidate.journal_id == journal.journal_id)
            {
                return Err(invalid_argument(
                    "recovery receipt contains duplicate journal id",
                ));
            }
        }
        Ok(Self { journals, issues })
    }

    /// journal family 结果。
    #[must_use]
    pub fn journals(&self) -> &[RecoveryJournalReceipt] {
        &self.journals
    }

    /// 结构化恢复问题。
    #[must_use]
    pub fn issues(&self) -> &[RecoveryIssue] {
        &self.issues
    }

    /// 是否无 issue 且没有 retained journal。
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
            && self
                .journals
                .iter()
                .all(|journal| journal.action != RecoveryAction::RetainedJournal)
    }

    /// receipt 中保留的 journal 数。
    #[must_use]
    pub fn retained_journal_count(&self) -> usize {
        self.journals
            .iter()
            .filter(|journal| journal.action == RecoveryAction::RetainedJournal)
            .count()
    }

    /// receipt 中声明终止的进程树数。
    #[must_use]
    pub fn terminated_process_tree_count(&self) -> usize {
        self.journals
            .iter()
            .filter(|journal| journal.action == RecoveryAction::TerminatedProcessTree)
            .count()
    }
}

/// 应用中立的恢复能力。
pub trait RecoveryProvider: Send + Sync {
    /// 按 request 执行一次 bounded recovery sweep。
    ///
    /// # Errors
    /// provider 无法完成扫描、identity 验证、bounded termination 或 cleanup 时返回
    /// 带既有 `ErrorCode` 的 [`PlatformError`]。
    fn sweep(
        &self,
        request: RecoveryRequest,
    ) -> impl Future<Output = PlatformResult<RecoveryReceipt>> + Send;
}

fn validate_request_id(request_id: &str) -> PlatformResult<()> {
    if request_id.is_empty()
        || request_id.len() > MAX_RECOVERY_REQUEST_ID_BYTES
        || !request_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(invalid_argument(
            "recovery request_id must be 1..=64 ASCII alphanumeric, '-' or '_'",
        ));
    }
    Ok(())
}

fn validate_identifier(field: &str, value: &str) -> PlatformResult<()> {
    if value.trim().is_empty()
        || value.len() > MAX_RECOVERY_IDENTIFIER_BYTES
        || value.chars().any(char::is_control)
    {
        return Err(invalid_argument(format!(
            "recovery {field} must be non-empty, bounded and control-free"
        )));
    }
    Ok(())
}

fn invalid_argument(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}
