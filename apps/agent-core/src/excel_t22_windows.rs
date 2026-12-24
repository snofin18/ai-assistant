//! Binary composition-root adapter for the private Excel T2.2 workflow.
//!
//! Responsibilities:
//! - adapt the production-private `ExcelSaveHelperClient` to `ExcelT22HelperPort`;
//! - own the non-`Send` Windows pipe handle on one dedicated worker thread;
//! - map the closed selector, scalar, receipt, identity, phase, and error shapes;
//! - provide the Windows CSPRNG session-token source and stable numeric journal ids.
//!
//! Boundaries:
//! - compiled only into the Windows binary composition root, never the Host library;
//! - it does not register `ToolBus`, fill `tools.json`,
//!   modify rollback recipes, or enable production Excel assembly;
//! - it never exposes helper/Excel identity, shadow ids, or process ids to model output;
//! - all process and IPC work stays inside the doc-hidden `ExcelSaveHelperClient`.
//!
//! Invariants:
//! 1. one port owns one worker thread and one helper client for its whole lifetime;
//! 2. string task/ToolBus ids map deterministically to non-zero helper journal ids;
//! 3. every helper error preserves its existing protocol `ErrorCode`;
//! 4. open/result conversion failures terminate the helper before returning an error;
//! 5. dropping the port exits the worker and lets the client's Drop reap its helper.
//!
//! Related documents: ADR-0121 D2/D5/D9,
//! `docs/spec/excel-t22-production-tool-host-client.md`, TASK-477.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use assistant_platform_api::PlatformError;
use assistant_platform_windows::excel_save_helper_client::{
    ExcelSaveHelperClient, ExcelSaveHelperConfig, ExcelSaveHelperNamedRangeScope,
    ExcelSaveHelperPhase, ExcelSaveHelperProcessIdentity, ExcelSaveHelperSaveReceipt,
    ExcelSaveHelperScalar, ExcelSaveHelperSelector, ExcelSaveHelperWorksheetSelector,
    generate_excel_t22_session_token,
};
use assistant_protocol::ErrorCode;

use assistant_agent_core::excel_t22::{
    ExcelT22Error, ExcelT22HelperPhase, ExcelT22HelperPort, ExcelT22NamedRangeScope,
    ExcelT22OpenResult, ExcelT22ProcessIdentity, ExcelT22SaveReceipt, ExcelT22Scalar,
    ExcelT22Selector, ExcelT22TokenSource, ExcelT22WorksheetSelector,
};

const MAX_CALL_IDENTITY_BYTES: usize = 256;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const TASK_ID_DOMAIN: u8 = b't';
const SESSION_ID_DOMAIN: u8 = b's';

type Reply<T> = Sender<Result<T, ExcelT22Error>>;

enum HelperCommand {
    StartAndOpen {
        task_id: String,
        tool_bus_session_id: String,
        workbook_path: PathBuf,
        reply: Reply<ExcelT22OpenResult>,
    },
    ExecuteScalarSave {
        workbook_path: PathBuf,
        selector: ExcelSaveHelperSelector,
        scalar: ExcelSaveHelperScalar,
        reply: Reply<ExcelT22SaveReceipt>,
    },
    Rollback {
        reply: Reply<()>,
    },
    FinalizeSaved {
        workbook_path: PathBuf,
        reply: Reply<()>,
    },
    Close {
        reply: Reply<()>,
    },
    Shutdown {
        reply: Reply<()>,
    },
    Terminate {
        reply: Reply<()>,
    },
    Phase {
        reply: Sender<Option<ExcelT22HelperPhase>>,
    },
    Exit,
}

/// Explicit binary composition-root constructor for the Windows T2.2 components.
///
/// This facade is exported only from the binary crate root, never from the
/// `assistant_agent_core` library API. Production wiring must supply one
/// validated [`ExcelSaveHelperConfig`] and inject the returned port and token
/// source together.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsExcelT22CompositionRoot;

impl WindowsExcelT22CompositionRoot {
    /// Constructs one worker-confined concrete helper port from explicit config.
    ///
    /// # Errors
    ///
    /// Returns `Fatal` when the dedicated worker thread cannot be spawned.
    pub fn helper_port(
        config: ExcelSaveHelperConfig,
    ) -> Result<WindowsExcelT22HelperPort, ExcelT22Error> {
        WindowsExcelT22HelperPort::new(config)
    }

    /// Returns the Windows OS-CSPRNG token source for the writable registry.
    #[must_use]
    pub const fn token_source() -> WindowsExcelT22TokenSource {
        WindowsExcelT22TokenSource
    }

    /// Maps one Host call identity to the non-zero numeric ids used by helper journals.
    ///
    /// Recovery `TaskEnd` must format these same two ids as decimal strings when it
    /// filters the helper journal family for the same task and `ToolBus` session.
    #[must_use]
    pub fn journal_ids(task_id: &str, tool_bus_session_id: &str) -> (u64, u64) {
        helper_journal_ids(task_id, tool_bus_session_id)
    }
}

/// Maps one Host call identity to the non-zero numeric ids used by helper journals.
///
/// Recovery `TaskEnd` must format these same two ids as decimal strings when it
/// filters the helper journal family for the same task and `ToolBus` session.
#[must_use]
fn helper_journal_ids(task_id: &str, tool_bus_session_id: &str) -> (u64, u64) {
    (
        stable_journal_id(TASK_ID_DOMAIN, task_id),
        stable_journal_id(SESSION_ID_DOMAIN, tool_bus_session_id),
    )
}

/// Concrete Windows adapter over one thread-confined production helper client.
pub struct WindowsExcelT22HelperPort {
    sender: Sender<HelperCommand>,
    worker: Option<JoinHandle<()>>,
}

impl WindowsExcelT22HelperPort {
    /// Builds one explicit client configuration on a dedicated worker thread.
    ///
    /// `ExcelSaveHelperClient` contains Windows pipe handles that are not `Send`;
    /// constructing and owning it on this single worker thread keeps those handles
    /// thread-confined without adding an `unsafe impl Send`.
    ///
    /// # Errors
    ///
    /// Returns `Fatal` when the worker thread cannot be spawned.
    fn new(config: ExcelSaveHelperConfig) -> Result<Self, ExcelT22Error> {
        let (sender, receiver) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("excel-t22-helper".to_owned())
            .spawn(move || run_worker(&receiver, &config))
            .map_err(|error| {
                ExcelT22Error::new(
                    ErrorCode::Fatal,
                    format!("failed to spawn Excel T2.2 helper worker thread: {error}"),
                )
            })?;
        Ok(Self {
            sender,
            worker: Some(worker),
        })
    }

    fn request<T>(
        &self,
        command: impl FnOnce(Reply<T>) -> HelperCommand,
    ) -> Result<T, ExcelT22Error> {
        let (sender, receiver) = mpsc::channel();
        self.sender
            .send(command(sender))
            .map_err(|_| worker_disconnected())?;
        receiver
            .recv()
            .map_err(|_| worker_terminated_before_reply())?
    }

    fn query_phase(&self) -> Option<ExcelT22HelperPhase> {
        let (sender, receiver) = mpsc::channel();
        if self
            .sender
            .send(HelperCommand::Phase { reply: sender })
            .is_err()
        {
            return None;
        }
        receiver.recv().ok().flatten()
    }
}

impl ExcelT22HelperPort for WindowsExcelT22HelperPort {
    fn start_and_open_writable(
        &mut self,
        task_id: &str,
        tool_bus_session_id: &str,
        workbook_path: &Path,
    ) -> Result<ExcelT22OpenResult, ExcelT22Error> {
        self.request(|reply| HelperCommand::StartAndOpen {
            task_id: task_id.to_owned(),
            tool_bus_session_id: tool_bus_session_id.to_owned(),
            workbook_path: workbook_path.to_path_buf(),
            reply,
        })
    }

    fn execute_scalar_save(
        &mut self,
        workbook_path: &Path,
        selector: &ExcelT22Selector,
        scalar: &ExcelT22Scalar,
    ) -> Result<ExcelT22SaveReceipt, ExcelT22Error> {
        self.request(|reply| HelperCommand::ExecuteScalarSave {
            workbook_path: workbook_path.to_path_buf(),
            selector: map_selector(selector),
            scalar: map_scalar(scalar),
            reply,
        })
    }

    fn rollback(&mut self) -> Result<(), ExcelT22Error> {
        self.request(|reply| HelperCommand::Rollback { reply })
    }

    fn finalize_saved(&mut self, workbook_path: &Path) -> Result<(), ExcelT22Error> {
        self.request(|reply| HelperCommand::FinalizeSaved {
            workbook_path: workbook_path.to_path_buf(),
            reply,
        })
    }

    fn close(&mut self) -> Result<(), ExcelT22Error> {
        self.request(|reply| HelperCommand::Close { reply })
    }

    fn shutdown(&mut self) -> Result<(), ExcelT22Error> {
        self.request(|reply| HelperCommand::Shutdown { reply })
    }

    fn terminate(&mut self) -> Result<(), ExcelT22Error> {
        self.request(|reply| HelperCommand::Terminate { reply })
    }

    fn phase(&self) -> Option<ExcelT22HelperPhase> {
        self.query_phase()
    }
}

impl Drop for WindowsExcelT22HelperPort {
    fn drop(&mut self) {
        let Some(worker) = self.worker.take() else {
            return;
        };
        if self.sender.send(HelperCommand::Exit).is_err() {
            // A disconnected channel may still join cleanly; it only aborts below on panic.
        }
        if worker.join().is_err() {
            std::process::abort();
        }
    }
}

/// Windows OS-CSPRNG token source for the private Excel T2.2 registry.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsExcelT22TokenSource;

impl ExcelT22TokenSource for WindowsExcelT22TokenSource {
    fn next_token(&self) -> Result<String, ExcelT22Error> {
        generate_excel_t22_session_token()
            .map_err(|error| map_platform_error("Excel T2.2 session token generation", &error))
    }
}

fn run_worker(receiver: &Receiver<HelperCommand>, config: &ExcelSaveHelperConfig) {
    let mut client = ExcelSaveHelperClient::new(config.clone());
    while let Ok(command) = receiver.recv() {
        match command {
            HelperCommand::StartAndOpen {
                task_id,
                tool_bus_session_id,
                workbook_path,
                reply,
            } => send_reply(
                &reply,
                start_and_open(&mut client, &task_id, &tool_bus_session_id, &workbook_path),
            ),
            HelperCommand::ExecuteScalarSave {
                workbook_path,
                selector,
                scalar,
                reply,
            } => send_reply(
                &reply,
                execute_scalar_save(&mut client, &workbook_path, &selector, &scalar),
            ),
            HelperCommand::Rollback { reply } => send_reply(&reply, rollback(&mut client)),
            HelperCommand::FinalizeSaved {
                workbook_path,
                reply,
            } => send_reply(&reply, finalize_saved(&mut client, &workbook_path)),
            HelperCommand::Close { reply } => send_reply(&reply, close(&mut client)),
            HelperCommand::Shutdown { reply } => send_reply(&reply, shutdown(&mut client)),
            HelperCommand::Terminate { reply } => send_reply(&reply, terminate(&mut client)),
            HelperCommand::Phase { reply } => {
                if reply.send(client.phase().map(map_phase)).is_err() {
                    // The caller dropped its phase query; the worker remains healthy.
                }
            }
            HelperCommand::Exit => break,
        }
    }
}

fn start_and_open(
    client: &mut ExcelSaveHelperClient,
    task_id: &str,
    tool_bus_session_id: &str,
    workbook_path: &Path,
) -> Result<ExcelT22OpenResult, ExcelT22Error> {
    validate_call_identity(task_id, "task_id")?;
    validate_call_identity(tool_bus_session_id, "tool_bus_session_id")?;
    let (helper_task_id, helper_session_id) = helper_journal_ids(task_id, tool_bus_session_id);
    client
        .start_session(helper_task_id, helper_session_id, workbook_path)
        .map_err(|error| map_platform_error("Excel helper session start", &error))?;
    match open_and_map_identities(client, workbook_path) {
        Ok(result) => Ok(result),
        Err(primary) => cleanup_failed_open(client, primary),
    }
}

fn open_and_map_identities(
    client: &mut ExcelSaveHelperClient,
    workbook_path: &Path,
) -> Result<ExcelT22OpenResult, ExcelT22Error> {
    client
        .open_writable(workbook_path)
        .map_err(|error| map_platform_error("Excel helper writable open", &error))?;
    let helper_identity = client.helper_identity().ok_or_else(|| {
        ExcelT22Error::new(
            ErrorCode::Fatal,
            "Excel helper identity was not captured after open_writable",
        )
    })?;
    let excel_identity = client.excel_identity().ok_or_else(|| {
        ExcelT22Error::new(
            ErrorCode::Fatal,
            "Excel process identity was not captured after open_writable",
        )
    })?;
    Ok(ExcelT22OpenResult::new(
        map_identity(helper_identity)?,
        map_identity(excel_identity)?,
    ))
}

fn cleanup_failed_open(
    client: &mut ExcelSaveHelperClient,
    primary: ExcelT22Error,
) -> Result<ExcelT22OpenResult, ExcelT22Error> {
    if client.phase().is_none() {
        return Err(primary);
    }
    match client.terminate() {
        Ok(()) => Err(primary),
        Err(cleanup) => Err(combine_open_cleanup_failure(
            &primary,
            &map_platform_error("Excel helper open cleanup", &cleanup),
        )),
    }
}

fn combine_open_cleanup_failure(primary: &ExcelT22Error, cleanup: &ExcelT22Error) -> ExcelT22Error {
    ExcelT22Error::new(
        ErrorCode::Fatal,
        format!("{primary}; open-result cleanup also failed: {cleanup}"),
    )
}

fn execute_scalar_save(
    client: &mut ExcelSaveHelperClient,
    workbook_path: &Path,
    selector: &ExcelSaveHelperSelector,
    scalar: &ExcelSaveHelperScalar,
) -> Result<ExcelT22SaveReceipt, ExcelT22Error> {
    let receipt = client
        .execute_scalar_save(workbook_path, selector, scalar)
        .map_err(|error| map_platform_error("Excel helper scalar save", &error))?;
    map_receipt(&receipt)
}

fn rollback(client: &mut ExcelSaveHelperClient) -> Result<(), ExcelT22Error> {
    let phase = client
        .rollback()
        .map_err(|error| map_platform_error("Excel helper rollback", &error))?;
    ensure_closing(phase, "rollback")
}

fn finalize_saved(
    client: &mut ExcelSaveHelperClient,
    workbook_path: &Path,
) -> Result<(), ExcelT22Error> {
    let phase = client
        .finalize_saved(workbook_path)
        .map_err(|error| map_platform_error("Excel helper finalize_saved", &error))?;
    ensure_closing(phase, "finalize_saved")
}

fn close(client: &mut ExcelSaveHelperClient) -> Result<(), ExcelT22Error> {
    let phase = client
        .close()
        .map_err(|error| map_platform_error("Excel helper close", &error))?;
    ensure_closing(phase, "close")
}

fn shutdown(client: &mut ExcelSaveHelperClient) -> Result<(), ExcelT22Error> {
    client
        .shutdown()
        .map_err(|error| map_platform_error("Excel helper shutdown", &error))?;
    if client.phase().is_some() {
        return Err(ExcelT22Error::new(
            ErrorCode::Fatal,
            "Excel helper remained active after shutdown",
        ));
    }
    Ok(())
}

fn terminate(client: &mut ExcelSaveHelperClient) -> Result<(), ExcelT22Error> {
    client
        .terminate()
        .map_err(|error| map_platform_error("Excel helper termination", &error))
}

fn send_reply<T>(reply: &Reply<T>, result: Result<T, ExcelT22Error>) {
    if reply.send(result).is_err() {
        // The caller dropped its request; the worker remains available for later commands.
    }
}

fn validate_call_identity(value: &str, field: &str) -> Result<(), ExcelT22Error> {
    if value.trim().is_empty()
        || value.len() > MAX_CALL_IDENTITY_BYTES
        || value.chars().any(char::is_control)
    {
        return Err(ExcelT22Error::new(
            ErrorCode::ToolInvalidArgs,
            format!("{field} must be bounded non-empty text"),
        ));
    }
    Ok(())
}

fn stable_journal_id(domain: u8, value: &str) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in std::iter::once(domain).chain(value.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    if hash == 0 { 1 } else { hash }
}

fn map_platform_error(operation: &str, error: &PlatformError) -> ExcelT22Error {
    ExcelT22Error::new(error.code(), format!("{operation} failed"))
}

fn map_identity(
    identity: &ExcelSaveHelperProcessIdentity,
) -> Result<ExcelT22ProcessIdentity, ExcelT22Error> {
    ExcelT22ProcessIdentity::new(
        identity.process_id,
        identity.start_time_100ns,
        identity.executable_path.clone(),
    )
}

const fn map_phase(phase: ExcelSaveHelperPhase) -> ExcelT22HelperPhase {
    match phase {
        // `phase()` only returns bound client sessions; Starting is never exposed.
        ExcelSaveHelperPhase::Starting | ExcelSaveHelperPhase::Open => ExcelT22HelperPhase::Open,
        ExcelSaveHelperPhase::Writing => ExcelT22HelperPhase::Writing,
        ExcelSaveHelperPhase::Saved => ExcelT22HelperPhase::Saved,
        ExcelSaveHelperPhase::Closing => ExcelT22HelperPhase::Closing,
        ExcelSaveHelperPhase::Terminal => ExcelT22HelperPhase::Terminal,
    }
}

fn map_selector(selector: &ExcelT22Selector) -> ExcelSaveHelperSelector {
    match selector {
        ExcelT22Selector::A1 {
            worksheet,
            start_row,
            start_column,
            end_row,
            end_column,
        } => ExcelSaveHelperSelector::A1 {
            worksheet: match worksheet {
                ExcelT22WorksheetSelector::Name(name) => {
                    ExcelSaveHelperWorksheetSelector::Name(name.clone())
                }
                ExcelT22WorksheetSelector::Ordinal(ordinal) => {
                    ExcelSaveHelperWorksheetSelector::Ordinal(*ordinal)
                }
            },
            start_row: *start_row,
            start_column: *start_column,
            end_row: *end_row,
            end_column: *end_column,
        },
        ExcelT22Selector::NamedRange { name, scope } => ExcelSaveHelperSelector::NamedRange {
            name: name.clone(),
            scope: match scope {
                ExcelT22NamedRangeScope::Workbook => ExcelSaveHelperNamedRangeScope::Workbook,
                ExcelT22NamedRangeScope::Worksheet(sheet) => {
                    ExcelSaveHelperNamedRangeScope::Worksheet(sheet.clone())
                }
            },
        },
    }
}

fn map_scalar(scalar: &ExcelT22Scalar) -> ExcelSaveHelperScalar {
    match scalar {
        ExcelT22Scalar::Blank => ExcelSaveHelperScalar::Blank,
        ExcelT22Scalar::Boolean(value) => ExcelSaveHelperScalar::Boolean(*value),
        ExcelT22Scalar::Number(value) => ExcelSaveHelperScalar::Number(*value),
        ExcelT22Scalar::Text(value) => ExcelSaveHelperScalar::Text(value.clone()),
    }
}

fn map_receipt(receipt: &ExcelSaveHelperSaveReceipt) -> Result<ExcelT22SaveReceipt, ExcelT22Error> {
    ExcelT22SaveReceipt::from_json_str(receipt.as_json())
}

fn ensure_closing(phase: ExcelSaveHelperPhase, operation: &str) -> Result<(), ExcelT22Error> {
    if phase == ExcelSaveHelperPhase::Closing {
        Ok(())
    } else {
        Err(ExcelT22Error::new(
            ErrorCode::VerifyFailed,
            format!("{operation} returned unexpected helper phase {phase:?}"),
        ))
    }
}

fn worker_disconnected() -> ExcelT22Error {
    ExcelT22Error::new(
        ErrorCode::Fatal,
        "Excel helper worker channel is disconnected",
    )
}

fn worker_terminated_before_reply() -> ExcelT22Error {
    ExcelT22Error::new(
        ErrorCode::Fatal,
        "Excel helper worker terminated before replying",
    )
}

#[cfg(test)]
#[path = "excel_t22_windows_tests.rs"]
mod tests;
