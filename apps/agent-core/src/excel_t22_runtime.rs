//! Binary-private wired runtime for the Windows Excel T2.2 workflow.
//!
//! Responsibilities:
//! - explicitly compose the concrete helper port, token source, writable handlers,
//!   and `WindowsRecoveryProvider` from one validated helper configuration;
//! - keep startup, task-end, and shutdown recovery on the same journal root, timeout,
//!   and canonical decimal helper journal ids;
//! - provide a private no-Excel runtime check that proves the composition without
//!   launching the helper or Excel.
//!
//! Boundaries:
//! - no `ToolBus` registration, adapter JSON, rollback recipe, production assembly,
//!   Excel/COM, or public library API change;
//! - the concrete Windows implementation never moves into the Host library crate.
//!
//! Invariants:
//! 1. the recovery provider is constructed before the helper worker;
//! 2. task-end recovery uses the exact decimal ids derived from the same call binding;
//! 3. any recovery error or retained journal keeps the handler gate blocked.

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use assistant_agent_core::excel_t22::{
    ExcelT22AnchorCapture, ExcelT22AnchorHandle, ExcelT22CallContext, ExcelT22Error,
    ExcelT22TaskDisposition, ExcelT22TokenSource, ExcelT22ToolResult, ExcelT22WritableHandlers,
};
use assistant_platform_api::{
    ErrorCode, Fingerprint, MAX_RECOVERY_JOURNAL_FAMILIES, PlatformError, RecoveryIssue,
    RecoveryMode, RecoveryProvider, RecoveryReceipt, RecoveryRequest, Timeout,
};
use assistant_platform_windows::WindowsRecoveryProvider;
use assistant_platform_windows::excel_save_helper_client::ExcelSaveHelperConfig;
use assistant_storage::SystemClock;
use assistant_undo::{
    Anchor, AnchorId, AnchorKind, ContentDigest, Reversibility, ShadowCopy, ShadowCopyPath, StepId,
    TargetId,
};
use serde_json::{Map, Value};

use crate::excel_t22_windows::{WindowsExcelT22CompositionRoot, WindowsExcelT22HelperPort};

const MIN_HELPER_TIMEOUT_MS: u64 = 100;
const MAX_HELPER_TIMEOUT_MS: u64 = 30_000;
const RUNTIME_CHECK_DIGEST: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

/// Validated task/ToolBus identities retained for both handlers and recovery.
pub struct WindowsExcelT22WiredCall {
    context: ExcelT22CallContext,
    task_id: String,
    tool_bus_session_id: String,
}

impl WindowsExcelT22WiredCall {
    /// Creates one call binding whose raw ids can be deterministically mapped to journals.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for blank, oversized, or control-bearing ids and for a
    /// non-positive fixed task expiry.
    pub fn new(
        task_id: impl Into<String>,
        tool_bus_session_id: impl Into<String>,
        task_expires_at_unix_ms: Option<i64>,
    ) -> Result<Self, ExcelT22Error> {
        let task_id = task_id.into();
        let tool_bus_session_id = tool_bus_session_id.into();
        let context = ExcelT22CallContext::new(
            tool_bus_session_id.clone(),
            task_id.clone(),
            task_expires_at_unix_ms,
        )?;
        Ok(Self {
            context,
            task_id,
            tool_bus_session_id,
        })
    }

    const fn context(&self) -> &ExcelT22CallContext {
        &self.context
    }

    fn task_id(&self) -> &str {
        &self.task_id
    }

    fn tool_bus_session_id(&self) -> &str {
        &self.tool_bus_session_id
    }
}

/// One explicitly wired Windows Excel T2.2 runtime.
///
/// The concrete helper client remains confined to its worker thread inside
/// [`WindowsExcelT22HelperPort`]. Recovery uses the exact configured roots and timeout;
/// task-end maps the Host string ids through `WindowsExcelT22CompositionRoot::journal_ids`.
pub struct WindowsExcelT22WiredRuntime {
    handlers: ExcelT22WritableHandlers<WindowsExcelT22HelperPort>,
    recovery: WindowsRecoveryProvider,
    journal_root: PathBuf,
    recovery_timeout: Timeout,
    // Startup/shutdown sweeps run outside task-end, so their failures must
    // monotonically close every future handler entry at this wrapper boundary.
    recovery_blocked: AtomicBool,
    next_recovery_request: AtomicU64,
}

impl WindowsExcelT22WiredRuntime {
    /// Builds one wired runtime from an explicit validated helper configuration.
    ///
    /// # Errors
    ///
    /// Returns the provider's typed error when explicit roots cannot be revalidated, or
    /// `Fatal` when the helper worker thread cannot be spawned.
    pub fn new(config: ExcelSaveHelperConfig) -> Result<Self, ExcelT22Error> {
        let recovery = WindowsRecoveryProvider::new(config.journal_root(), config.shadow_root())
            .map_err(|error| {
                map_platform_error("Excel T2.2 recovery provider construction", &error)
            })?;
        let journal_root = recovery.journal_root().to_path_buf();
        let timeout_milliseconds = u64::try_from(config.timeout().as_millis()).map_err(|_| {
            ExcelT22Error::new(
                ErrorCode::ToolInvalidArgs,
                "Excel T2.2 helper timeout does not fit the recovery bound",
            )
        })?;
        let recovery_timeout = Timeout::from_millis(timeout_milliseconds);
        let helper = WindowsExcelT22CompositionRoot::helper_port(config)?;
        let token_source: Arc<dyn ExcelT22TokenSource> =
            Arc::new(WindowsExcelT22CompositionRoot::token_source());
        let handlers = ExcelT22WritableHandlers::new(helper, Arc::new(SystemClock), token_source);
        Ok(Self {
            handlers,
            recovery,
            journal_root,
            recovery_timeout,
            recovery_blocked: AtomicBool::new(false),
            next_recovery_request: AtomicU64::new(1),
        })
    }

    /// Routes one `excel.workbook.open_writable` call through the wired handlers.
    ///
    /// # Errors
    ///
    /// Returns the handler's typed input, helper, digest, or identity failure.
    pub fn open_writable(
        &self,
        call: &WindowsExcelT22WiredCall,
        arguments: &Map<String, Value>,
    ) -> Result<ExcelT22ToolResult, ExcelT22Error> {
        self.ensure_recovery_gate_available()?;
        self.handlers.open_writable(call.context(), arguments)
    }

    /// Captures one Runtime L1 anchor binding before `write_and_save`.
    ///
    /// # Errors
    ///
    /// Returns `Fatal` when an earlier recovery sweep blocked this runtime, or the
    /// handler's typed anchor validation/capacity error.
    pub fn capture_l1_anchor(
        &self,
        capture: ExcelT22AnchorCapture,
    ) -> Result<ExcelT22AnchorHandle, ExcelT22Error> {
        self.ensure_recovery_gate_available()?;
        self.handlers.capture_l1_anchor(capture)
    }

    /// Routes one `excel.range.write_and_save` call through the wired handlers.
    ///
    /// # Errors
    ///
    /// Returns the handler's typed input, anchor, helper, receipt, or digest failure.
    pub fn write_and_save(
        &self,
        call: &WindowsExcelT22WiredCall,
        arguments: &Map<String, Value>,
    ) -> Result<ExcelT22ToolResult, ExcelT22Error> {
        self.ensure_recovery_gate_available()?;
        self.handlers.write_and_save(call.context(), arguments)
    }

    /// Performs the startup recovery sweep on the configured journal root.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the provider fails or retains any journal evidence.
    pub async fn startup_recovery(&self) -> Result<RecoveryReceipt, ExcelT22Error> {
        self.sweep_startup_stage("startup").await
    }

    /// Performs the shutdown recovery sweep on the configured journal root.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the provider fails or retains any journal evidence.
    pub async fn shutdown_recovery(&self) -> Result<RecoveryReceipt, ExcelT22Error> {
        self.sweep_startup_stage("shutdown").await
    }

    /// Closes the handler gate, maps the helper journal ids, sweeps, and releases only clean.
    ///
    /// # Errors
    ///
    /// Returns the handler or provider failure and leaves the gate blocked whenever helper
    /// disposition or recovery is not clean.
    pub async fn complete_task_end(
        &self,
        call: &WindowsExcelT22WiredCall,
        disposition: ExcelT22TaskDisposition,
    ) -> Result<(), ExcelT22Error> {
        self.ensure_recovery_gate_available()?;
        let ticket = self.handlers.begin_task_end(call.context(), disposition)?;
        let recovery = match self.task_end_request(call) {
            Ok(request) => self.sweep_request(request, "task-end").await.map(|_| ()),
            Err(error) => Err(error),
        };
        self.handlers.finish_task_end(ticket, recovery)
    }

    async fn sweep_startup_stage(
        &self,
        stage: &'static str,
    ) -> Result<RecoveryReceipt, ExcelT22Error> {
        let result = match self.recovery_request(RecoveryMode::Startup, stage) {
            Ok(request) => self.sweep_request(request, stage).await,
            Err(error) => Err(error),
        };
        if result.is_err() {
            self.recovery_blocked.store(true, Ordering::Release);
        }
        result
    }

    fn recovery_request(
        &self,
        mode: RecoveryMode,
        stage: &'static str,
    ) -> Result<RecoveryRequest, ExcelT22Error> {
        let sequence = self.next_recovery_request.fetch_add(1, Ordering::Relaxed);
        let request_id = format!("excel-t22-{}-{sequence}-{stage}", std::process::id());
        RecoveryRequest::new(
            mode,
            self.journal_root.clone(),
            request_id,
            self.recovery_timeout,
            MAX_RECOVERY_JOURNAL_FAMILIES,
        )
        .map_err(|error| {
            ExcelT22Error::new(
                error.code(),
                format!("Excel T2.2 {stage} recovery request is invalid"),
            )
        })
    }

    fn task_end_request(
        &self,
        call: &WindowsExcelT22WiredCall,
    ) -> Result<RecoveryRequest, ExcelT22Error> {
        let (task_id, session_id) =
            WindowsExcelT22CompositionRoot::journal_ids(call.task_id(), call.tool_bus_session_id());
        self.recovery_request(
            RecoveryMode::TaskEnd {
                task_id: task_id.to_string(),
                session_id: session_id.to_string(),
            },
            "task-end",
        )
    }

    async fn sweep_request(
        &self,
        request: RecoveryRequest,
        stage: &'static str,
    ) -> Result<RecoveryReceipt, ExcelT22Error> {
        let receipt = self.recovery.sweep(request).await.map_err(|error| {
            ExcelT22Error::new(error.code(), format!("Excel T2.2 {stage} recovery failed"))
        })?;
        if receipt.is_clean() {
            Ok(receipt)
        } else {
            let code = receipt
                .issues()
                .first()
                .map_or(ErrorCode::VerifyFailed, RecoveryIssue::code);
            Err(ExcelT22Error::new(
                code,
                format!("Excel T2.2 {stage} recovery retained journal evidence"),
            ))
        }
    }

    fn ensure_recovery_gate_available(&self) -> Result<(), ExcelT22Error> {
        if self.recovery_blocked.load(Ordering::Acquire) {
            return Err(ExcelT22Error::new(
                ErrorCode::Fatal,
                "Excel T2.2 runtime gate is blocked by an unresolved recovery incident",
            ));
        }
        Ok(())
    }
}

struct RuntimeCheckOptions {
    helper_executable: PathBuf,
    host_image: PathBuf,
    journal_root: PathBuf,
    shadow_root: PathBuf,
    timeout: Duration,
}

struct RuntimeCheckReport {
    startup_journals: usize,
    handler_probes: usize,
    shutdown_journals: usize,
}

/// Runs the private `--excel-t22-runtime-check` mode.
pub async fn run_cli(arguments: &[String]) -> ExitCode {
    let rest = arguments.get(1..).unwrap_or(&[]);
    match run_runtime_check(rest).await {
        Ok(report) => {
            let mut stdout = io::stdout().lock();
            if writeln!(
                stdout,
                "assistant-agent-core excel-t22-runtime-check: startup_journals={} handler_probes={} task_end=clean shutdown_journals={}",
                report.startup_journals, report.handler_probes, report.shutdown_journals
            )
            .is_ok()
            {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            let write_result = writeln!(
                io::stderr().lock(),
                "excel-t22-runtime-check failed: {error}"
            );
            if write_result.is_ok() {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

async fn run_runtime_check(arguments: &[String]) -> Result<RuntimeCheckReport, String> {
    let options = parse_runtime_check_options(arguments)?;
    let config = ExcelSaveHelperConfig::new(
        &options.helper_executable,
        &options.host_image,
        &options.journal_root,
        &options.shadow_root,
        options.timeout,
    )
    .map_err(|error| format!("configuration rejected with {:?}", error.code()))?;
    let runtime = WindowsExcelT22WiredRuntime::new(config)
        .map_err(|error| format!("runtime construction failed with {:?}", error.code()))?;
    let startup = runtime
        .startup_recovery()
        .await
        .map_err(|error| format!("startup recovery failed with {:?}", error.code()))?;
    let call = WindowsExcelT22WiredCall::new(
        "excel-t22-runtime-check-task",
        "excel-t22-runtime-check-session",
        None,
    )
    .map_err(|error| format!("call binding failed with {:?}", error.code()))?;
    let anchor_capture = runtime_check_anchor_capture(&call)
        .map_err(|error| format!("anchor binding failed with {:?}", error.code()))?;
    let _anchor = runtime
        .capture_l1_anchor(anchor_capture)
        .map_err(|error| format!("anchor capture failed with {:?}", error.code()))?;
    let empty_arguments = Map::new();
    let _ = runtime
        .open_writable(&call, &empty_arguments)
        .err()
        .filter(|error| error.code() == ErrorCode::ToolInvalidArgs)
        .ok_or_else(|| "open-writable probe did not fail closed with ToolInvalidArgs".to_owned())?;
    let _ = runtime
        .write_and_save(&call, &empty_arguments)
        .err()
        .filter(|error| error.code() == ErrorCode::ToolInvalidArgs)
        .ok_or_else(|| {
            "write-and-save probe did not fail closed with ToolInvalidArgs".to_owned()
        })?;
    runtime
        .complete_task_end(&call, ExcelT22TaskDisposition::CancelUnsaved)
        .await
        .map_err(|error| format!("task-end failed with {:?}", error.code()))?;
    let shutdown = runtime
        .shutdown_recovery()
        .await
        .map_err(|error| format!("shutdown recovery failed with {:?}", error.code()))?;
    Ok(RuntimeCheckReport {
        startup_journals: startup.journals().len(),
        handler_probes: 2,
        shutdown_journals: shutdown.journals().len(),
    })
}

fn runtime_check_anchor_capture(
    call: &WindowsExcelT22WiredCall,
) -> Result<ExcelT22AnchorCapture, ExcelT22Error> {
    let invalid = |detail: &str| ExcelT22Error::new(ErrorCode::Fatal, detail);
    let digest =
        ContentDigest::parse(RUNTIME_CHECK_DIGEST).map_err(|_| invalid("anchor digest invalid"))?;
    let fingerprint = Fingerprint::parse(format!("{}{RUNTIME_CHECK_DIGEST}", Fingerprint::PREFIX))
        .map_err(|_| invalid("anchor fingerprint invalid"))?;
    let shadow_path = ShadowCopyPath::parse("excel-l1/runtime-check.shadow")
        .map_err(|_| invalid("anchor shadow path invalid"))?;
    let shadow = ShadowCopy::new(shadow_path, digest.clone());
    let anchor = Anchor::new(
        AnchorId::parse("anchor-runtime-check").map_err(|_| invalid("anchor id invalid"))?,
        StepId::parse("step-runtime-check").map_err(|_| invalid("step id invalid"))?,
        TargetId::parse("target-runtime-check").map_err(|_| invalid("target id invalid"))?,
        Reversibility::L1Snapshot,
        fingerprint,
        AnchorKind::ShadowCopy {
            shadow_copy: shadow,
        },
    )
    .map_err(|_| invalid("anchor construction invalid"))?;
    ExcelT22AnchorCapture::new(
        anchor,
        call.tool_bus_session_id().to_owned(),
        call.task_id().to_owned(),
        r"C:\task480-runtime-check.xlsx",
        digest,
    )
}

#[derive(Default)]
struct RuntimeCheckArguments {
    helper_executable: Option<PathBuf>,
    host_image: Option<PathBuf>,
    journal_root: Option<PathBuf>,
    shadow_root: Option<PathBuf>,
    timeout_ms: Option<u64>,
}

impl RuntimeCheckArguments {
    fn set(&mut self, option: &str, value: &str) -> Result<(), String> {
        match option {
            "--helper-executable" => set_once(&mut self.helper_executable, PathBuf::from(value)),
            "--host-image" => set_once(&mut self.host_image, PathBuf::from(value)),
            "--journal-root" => set_once(&mut self.journal_root, PathBuf::from(value)),
            "--shadow-root" => set_once(&mut self.shadow_root, PathBuf::from(value)),
            "--timeout-ms" => {
                let timeout_ms = value.parse::<u64>().map_err(|_| {
                    "--timeout-ms requires an unsigned integer between 100 and 30000".to_owned()
                })?;
                set_once(&mut self.timeout_ms, timeout_ms)
            }
            _ => Err("unknown excel-t22-runtime-check argument".to_owned()),
        }
    }

    fn finish(self) -> Result<RuntimeCheckOptions, String> {
        let helper_executable = self
            .helper_executable
            .ok_or_else(|| "missing --helper-executable <path>".to_owned())?;
        let host_image = self
            .host_image
            .ok_or_else(|| "missing --host-image <path>".to_owned())?;
        let journal_root = self
            .journal_root
            .ok_or_else(|| "missing --journal-root <absolute-path>".to_owned())?;
        let shadow_root = self
            .shadow_root
            .ok_or_else(|| "missing --shadow-root <absolute-path>".to_owned())?;
        let timeout_ms = self
            .timeout_ms
            .ok_or_else(|| "missing --timeout-ms <100..30000>".to_owned())?;
        if !(MIN_HELPER_TIMEOUT_MS..=MAX_HELPER_TIMEOUT_MS).contains(&timeout_ms) {
            return Err("--timeout-ms must be 100..=30000".to_owned());
        }
        Ok(RuntimeCheckOptions {
            helper_executable,
            host_image,
            journal_root,
            shadow_root,
            timeout: Duration::from_millis(timeout_ms),
        })
    }
}

fn parse_runtime_check_options(arguments: &[String]) -> Result<RuntimeCheckOptions, String> {
    let mut parsed = RuntimeCheckArguments::default();
    let mut iterator = arguments.iter();
    while let Some(argument) = iterator.next() {
        let value = next_cli_value(&mut iterator)?;
        parsed.set(argument, value)?;
    }
    parsed.finish()
}

fn next_cli_value<'arguments>(
    iterator: &mut std::slice::Iter<'arguments, String>,
) -> Result<&'arguments str, String> {
    iterator
        .next()
        .filter(|value| !value.starts_with("--"))
        .map(String::as_str)
        .ok_or_else(|| "excel-t22-runtime-check option requires a value".to_owned())
}

fn set_once<T>(slot: &mut Option<T>, value: T) -> Result<(), String> {
    if slot.is_some() {
        return Err("duplicate excel-t22-runtime-check argument".to_owned());
    }
    *slot = Some(value);
    Ok(())
}

fn map_platform_error(operation: &str, error: &PlatformError) -> ExcelT22Error {
    ExcelT22Error::new(error.code(), format!("{operation} failed"))
}

#[cfg(test)]
#[path = "excel_t22_runtime_tests.rs"]
mod tests;
