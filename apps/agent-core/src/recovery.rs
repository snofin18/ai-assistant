//! Host-owned recovery coordination for the application-neutral provider.
//!
//! Responsibilities:
//! - erase the RPITIT provider behind a private object-safe adapter;
//! - construct bounded startup, task-end, and shutdown requests;
//! - project failed provider results into stable [`RecoveryIncident`] values;
//! - enforce the one-way task recovery gate.
//!
//! Boundaries:
//! - no journal parsing, process observation, termination, or file deletion;
//! - no direct dependency on `windows` or `std::process::Command`;
//! - no `ToolBus`, Tool schema, or production Excel registration.
//!
//! Related: ADR-0117, `docs/spec/excel-t22-production-save-workflow.md` section 8,
//! `tasks/TASK-443-host-recovery-coordinator.md`.

use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use assistant_platform_api::{
    ErrorCode, MAX_RECOVERY_JOURNAL_FAMILIES, PlatformError, PlatformResult, RecoveryMode,
    RecoveryProvider, RecoveryReceipt, RecoveryRequest, Timeout,
};

/// Host recovery phase projected into stable errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RecoveryStage {
    /// Sweep performed before ToolBus/session startup.
    Startup,
    /// Per-task sweep performed immediately before task resource release.
    TaskEnd,
    /// Host-wide sweep performed during shutdown.
    Shutdown,
}

impl RecoveryStage {
    const fn request_prefix(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::TaskEnd => "task-end",
            Self::Shutdown => "shutdown",
        }
    }
}

impl fmt::Display for RecoveryStage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.request_prefix())
    }
}

/// Stable recovery failure carrying the existing protocol error category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryIncident {
    stage: RecoveryStage,
    code: ErrorCode,
    message: String,
    receipt: Option<RecoveryReceipt>,
}

impl RecoveryIncident {
    fn from_provider_error(stage: RecoveryStage, error: &PlatformError) -> Self {
        Self {
            stage,
            code: error.code(),
            message: error.message().to_owned(),
            receipt: None,
        }
    }

    fn from_unclean_receipt(stage: RecoveryStage, receipt: RecoveryReceipt) -> Self {
        let first_issue = receipt.issues().first();
        let code = first_issue.map_or(
            ErrorCode::VerifyFailed,
            assistant_platform_api::RecoveryIssue::code,
        );
        let message = first_issue.map_or_else(
            || "recovery receipt retained journal evidence".to_owned(),
            |issue| issue.error().message().to_owned(),
        );
        Self {
            stage,
            code,
            message,
            receipt: Some(receipt),
        }
    }

    /// Recovery phase that failed.
    #[must_use]
    pub const fn stage(&self) -> RecoveryStage {
        self.stage
    }

    /// Existing protocol error category.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        self.code
    }

    /// Human-readable failure detail.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Non-clean receipt retained for diagnostics.
    #[must_use]
    pub const fn receipt(&self) -> Option<&RecoveryReceipt> {
        self.receipt.as_ref()
    }
}

impl fmt::Display for RecoveryIncident {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "recovery {} failed ({:?}): {}",
            self.stage, self.code, self.message
        )
    }
}

impl std::error::Error for RecoveryIncident {}

trait ErasedRecoveryProvider: Send + Sync {
    fn sweep<'a>(
        &'a self,
        request: RecoveryRequest,
    ) -> Pin<Box<dyn Future<Output = PlatformResult<RecoveryReceipt>> + Send + 'a>>;
}

impl<T> ErasedRecoveryProvider for T
where
    T: RecoveryProvider + 'static,
{
    fn sweep<'a>(
        &'a self,
        request: RecoveryRequest,
    ) -> Pin<Box<dyn Future<Output = PlatformResult<RecoveryReceipt>> + Send + 'a>> {
        Box::pin(<T as RecoveryProvider>::sweep(self, request))
    }
}

/// Explicit provider and journal-root injection for one Host.
#[derive(Clone)]
pub struct RecoveryDependency {
    provider: Arc<dyn ErasedRecoveryProvider>,
    journal_root: PathBuf,
    timeout: Timeout,
    next_request: Arc<AtomicU64>,
}

impl RecoveryDependency {
    pub(crate) fn new<R>(provider: Arc<R>, journal_root: PathBuf, timeout: Timeout) -> Self
    where
        R: RecoveryProvider + 'static,
    {
        Self {
            provider,
            journal_root,
            timeout,
            next_request: Arc::new(AtomicU64::new(1)),
        }
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.journal_root.as_os_str().is_empty() || !self.journal_root.is_absolute() {
            return Err("recovery journal root must be a non-empty absolute path".to_owned());
        }
        if self.timeout.millis() == 0 {
            return Err("recovery timeout must be non-zero".to_owned());
        }
        Ok(())
    }

    pub(crate) async fn startup(&self) -> Result<RecoveryReceipt, RecoveryIncident> {
        self.sweep(RecoveryMode::Startup, RecoveryStage::Startup)
            .await
    }

    pub(crate) async fn task_end(
        &self,
        task_id: String,
        session_id: String,
    ) -> Result<RecoveryReceipt, RecoveryIncident> {
        self.sweep(
            RecoveryMode::TaskEnd {
                task_id,
                session_id,
            },
            RecoveryStage::TaskEnd,
        )
        .await
    }

    pub(crate) async fn shutdown(&self) -> Result<RecoveryReceipt, RecoveryIncident> {
        self.sweep(RecoveryMode::Startup, RecoveryStage::Shutdown)
            .await
    }

    async fn sweep(
        &self,
        mode: RecoveryMode,
        stage: RecoveryStage,
    ) -> Result<RecoveryReceipt, RecoveryIncident> {
        let sequence = self.next_request.fetch_add(1, Ordering::Relaxed);
        let request_id = format!("host-{}-{sequence}", stage.request_prefix());
        let request = RecoveryRequest::new(
            mode,
            self.journal_root.clone(),
            request_id,
            self.timeout,
            MAX_RECOVERY_JOURNAL_FAMILIES,
        )
        .map_err(|error| RecoveryIncident::from_provider_error(stage, &error))?;
        let receipt = self
            .provider
            .sweep(request)
            .await
            .map_err(|error| RecoveryIncident::from_provider_error(stage, &error))?;
        if receipt.is_clean() {
            Ok(receipt)
        } else {
            Err(RecoveryIncident::from_unclean_receipt(stage, receipt))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TaskRecoveryGateState {
    Open,
    Recovering,
    Released,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TaskRecoveryGateInner {
    state: TaskRecoveryGateState,
    active_executions: u8,
}

/// One-way gate preventing new task work once recovery begins.
pub struct TaskRecoveryGate {
    inner: Mutex<TaskRecoveryGateInner>,
}

impl TaskRecoveryGate {
    pub(crate) const fn new() -> Self {
        Self {
            inner: Mutex::new(TaskRecoveryGateInner {
                state: TaskRecoveryGateState::Open,
                active_executions: 0,
            }),
        }
    }

    pub(crate) fn begin_execution(&self) -> Result<TaskExecutionGuard<'_>, String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "task recovery gate lock poisoned".to_owned())?;
        if inner.state != TaskRecoveryGateState::Open {
            return Err(format!(
                "task recovery gate is {:?}; execution cannot begin",
                inner.state
            ));
        }
        if inner.active_executions != 0 {
            return Err("task recovery gate already has an active execution".to_owned());
        }
        inner.active_executions = 1;
        drop(inner);
        Ok(TaskExecutionGuard { gate: self })
    }

    pub(crate) fn begin_recovery(&self) -> Result<(), String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "task recovery gate lock poisoned".to_owned())?;
        if inner.state != TaskRecoveryGateState::Open {
            return Err(format!(
                "task recovery gate is {:?}; recovery cannot begin",
                inner.state
            ));
        }
        if inner.active_executions != 0 {
            return Err("task execution is still active; recovery cannot begin".to_owned());
        }
        inner.state = TaskRecoveryGateState::Recovering;
        drop(inner);
        Ok(())
    }

    pub(crate) fn mark_released(&self) -> Result<(), String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "task recovery gate lock poisoned".to_owned())?;
        if inner.state == TaskRecoveryGateState::Released {
            return Err("task recovery gate is already released".to_owned());
        }
        if inner.active_executions != 0 {
            return Err("task execution is still active; release cannot complete".to_owned());
        }
        inner.state = TaskRecoveryGateState::Released;
        drop(inner);
        Ok(())
    }

    fn finish_execution(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.active_executions = 0;
        }
    }
}

/// RAII marker that keeps a task execution inside the recovery gate.
pub struct TaskExecutionGuard<'a> {
    gate: &'a TaskRecoveryGate,
}

impl Drop for TaskExecutionGuard<'_> {
    fn drop(&mut self) {
        self.gate.finish_execution();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeProvider {
        result: PlatformResult<RecoveryReceipt>,
        requests: Arc<Mutex<Vec<RecoveryRequest>>>,
    }

    impl RecoveryProvider for FakeProvider {
        fn sweep(
            &self,
            request: RecoveryRequest,
        ) -> impl Future<Output = PlatformResult<RecoveryReceipt>> + Send {
            let result = self.result.clone();
            let requests = Arc::clone(&self.requests);
            async move {
                if let Ok(mut calls) = requests.lock() {
                    calls.push(request);
                }
                result
            }
        }
    }

    fn clean_receipt() -> RecoveryReceipt {
        let result = RecoveryReceipt::new(Vec::new(), Vec::new());
        assert!(result.is_ok(), "clean receipt must construct");
        let Ok(receipt) = result else {
            unreachable!("assert above guarantees clean receipt")
        };
        receipt
    }

    fn dirty_receipt() -> RecoveryReceipt {
        let issue = assistant_platform_api::RecoveryIssue::new(
            assistant_platform_api::RecoveryJournalPhase::Writing,
            true,
            PlatformError::new(ErrorCode::VerifyFailed, "journal retained"),
        );
        let result = RecoveryReceipt::new(Vec::new(), vec![issue]);
        assert!(result.is_ok(), "dirty receipt must construct");
        let Ok(receipt) = result else {
            unreachable!("assert above guarantees dirty receipt")
        };
        receipt
    }

    fn recovery_dependency(
        result: PlatformResult<RecoveryReceipt>,
    ) -> (RecoveryDependency, Arc<Mutex<Vec<RecoveryRequest>>>) {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let provider = Arc::new(FakeProvider {
            result,
            requests: Arc::clone(&requests),
        });
        (
            RecoveryDependency::new(
                provider,
                std::env::temp_dir().join("agent-core-recovery"),
                Timeout::from_millis(1_000),
            ),
            requests,
        )
    }

    #[test]
    fn test_task_recovery_gate_is_one_way() {
        let gate = TaskRecoveryGate::new();
        let result = gate.begin_execution();
        assert!(result.is_ok());
        let Ok(execution) = result else {
            unreachable!("assert above guarantees execution guard")
        };
        assert!(gate.begin_recovery().is_err());
        drop(execution);
        assert!(gate.begin_recovery().is_ok());
        assert!(gate.begin_execution().is_err());
        assert!(gate.begin_recovery().is_err());
        assert!(gate.mark_released().is_ok());
        assert!(gate.begin_execution().is_err());
        assert!(gate.mark_released().is_err());
    }

    #[tokio::test]
    async fn test_startup_and_task_end_requests_are_clean_and_traceable() {
        let (recovery, requests) = recovery_dependency(Ok(clean_receipt()));
        assert!(recovery.startup().await.is_ok());
        assert!(
            recovery
                .task_end("task-443".to_owned(), "session-443".to_owned())
                .await
                .is_ok()
        );
        let Ok(calls) = requests.lock() else {
            unreachable!("test request recorder poisoned")
        };
        assert_eq!(calls.len(), 2);
        assert!(matches!(
            calls.first().map(RecoveryRequest::mode),
            Some(RecoveryMode::Startup)
        ));
        assert!(matches!(
            calls.get(1).map(RecoveryRequest::mode),
            Some(RecoveryMode::TaskEnd { task_id, session_id })
                if task_id == "task-443" && session_id == "session-443"
        ));
        assert_eq!(
            calls.first().map(RecoveryRequest::request_id),
            Some("host-startup-1")
        );
        assert_eq!(
            calls.get(1).map(RecoveryRequest::request_id),
            Some("host-task-end-2")
        );
    }

    #[tokio::test]
    async fn test_unclean_receipt_preserves_stage_code_and_evidence() {
        let (recovery, _requests) = recovery_dependency(Ok(dirty_receipt()));
        let error = recovery
            .task_end("task".to_owned(), "session".to_owned())
            .await;
        let Err(incident) = error else {
            unreachable!("dirty receipt must fail closed")
        };
        assert_eq!(incident.stage(), RecoveryStage::TaskEnd);
        assert_eq!(incident.code(), ErrorCode::VerifyFailed);
        assert!(incident.receipt().is_some());
    }

    #[tokio::test]
    async fn test_provider_error_maps_without_fabricating_receipt() {
        let provider_error = PlatformError::new(ErrorCode::PlatformPermission, "access denied");
        let (recovery, _requests) = recovery_dependency(Err(provider_error));
        let error = recovery.shutdown().await;
        let Err(incident) = error else {
            unreachable!("provider error must fail closed")
        };
        assert_eq!(incident.stage(), RecoveryStage::Shutdown);
        assert_eq!(incident.code(), ErrorCode::PlatformPermission);
        assert!(incident.receipt().is_none());
    }
}
