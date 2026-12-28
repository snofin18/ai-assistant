//! Production-private Host client for the authenticated Excel save helper.
//!
//! Responsibilities:
//! - validate explicit helper/host images, journal/shadow roots, timeout, and workbook binding;
//! - spawn the fixed v2 helper CLI with a CSPRNG pipe nonce and environment-only token;
//! - enforce one process-wide active writable helper and one in-flight request per session;
//! - validate correlated phases/responses and terminate/reap owned helper trees on every failure.
//!
//! Boundaries:
//! - no Excel/COM, workbook modification, recovery sweep, Host registry, or ToolBus registration;
//! - no shell, PATH lookup, arbitrary arguments, default roots, or environment token logging;
//! - doc-hidden concrete client for later explicit composition-root injection.
//!
//! Invariants:
//! 1. a helper is spawned only after the process-wide active-helper permit is acquired;
//! 2. the token exists only in the child environment and local handshake memory;
//! 3. every request uses a unique id and 100..=30000 ms absolute deadline;
//! 4. any failure after spawn terminates and reaps only the helper tree owned by this client.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::cdp::JsonValue;
use crate::excel_save_helper_client_config::{MAX_WORKBOOK_PATH_BYTES, paths_overlap};
use crate::excel_save_helper_client_support::{
    HEARTBEAT_TIMEOUT, PIPE_NONCE_BYTES, PIPE_PREFIX, TOKEN_BYTES, TOKEN_ENVIRONMENT_VARIABLE,
    ensure_helper_identity, generate_request_id, random_hex, remaining_timeout,
    to_supervised_identity, validate_session_ids,
};
use crate::excel_save_helper_client_validation::{invalid_request, invalid_response};
use crate::excel_save_helper_supervisor::{
    HelperLaunchRequest, HelperLaunchRoots, ProcessIdentity, SupervisedHelper, launch_helper,
};

use crate::excel_save_helper_client_control::{
    ControlMessageKind, ControlRequestContext, LocalControlClient, ParsedControlResponse,
    ResponseExpectation, ResponseExtra, build_control_request, validate_control_response,
};
use crate::excel_save_helper_client_payload::{
    operation_only_payload, scalar_save_payload, workbook_payload,
};

pub use crate::excel_save_helper_client_config::ExcelSaveHelperConfig;
pub use crate::excel_save_helper_client_control::ExcelSaveHelperPhase;
pub use crate::excel_save_helper_client_payload::{
    ExcelSaveHelperNamedRangeScope, ExcelSaveHelperScalar, ExcelSaveHelperSelector,
    ExcelSaveHelperWorksheetSelector,
};
pub use crate::excel_save_helper_client_receipt::ExcelSaveHelperSaveReceipt;
pub use crate::excel_save_helper_supervisor::ProcessIdentity as ExcelSaveHelperProcessIdentity;

static ACTIVE_WRITABLE_HELPER: AtomicBool = AtomicBool::new(false);
const EXCEL_T22_SESSION_TOKEN_BYTES: usize = 32;
const ABORT_REAP_TIMEOUT: Duration = Duration::from_secs(15);

/// Generates one bounded opaque CSPRNG token for an Excel T2.2 writable session.
///
/// The result is 64 lowercase ASCII hexadecimal characters, satisfying the
/// registry's 32..=128 byte opaque-token bound, and comes only from the OS CSPRNG.
///
/// # Errors
///
/// Returns `Fatal` when random generation or hexadecimal encoding fails.
pub fn generate_excel_t22_session_token() -> PlatformResult<String> {
    random_hex(
        EXCEL_T22_SESSION_TOKEN_BYTES,
        "Excel T2.2 writable session token",
    )
}

/// Result of the final helper shutdown request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExcelSaveHelperShutdown {
    phase: ExcelSaveHelperPhase,
    control_closed: bool,
}

impl ExcelSaveHelperShutdown {
    /// Return the final lifecycle phase reported by the helper.
    #[must_use]
    pub const fn phase(self) -> ExcelSaveHelperPhase {
        self.phase
    }

    /// Return whether this was the control-only shutdown permitted in `Open`.
    #[must_use]
    pub const fn control_closed(self) -> bool {
        self.control_closed
    }
}

#[derive(Debug)]
struct ActiveWritableHelperPermit;

impl ActiveWritableHelperPermit {
    fn acquire() -> PlatformResult<Self> {
        ACTIVE_WRITABLE_HELPER
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| {
                PlatformError::new(
                    ErrorCode::TargetUnresponsive,
                    "another Excel save helper is already active in this Host process",
                )
            })
    }
}

impl Drop for ActiveWritableHelperPermit {
    fn drop(&mut self) {
        ACTIVE_WRITABLE_HELPER.store(false, Ordering::Release);
    }
}

struct HelperSession {
    helper: Option<SupervisedHelper>,
    control: LocalControlClient,
    helper_identity: ProcessIdentity,
    pipe_nonce: String,
    task_id: u64,
    session_id: u64,
    workbook_path: PathBuf,
    phase: ExcelSaveHelperPhase,
    excel_identity: Option<ProcessIdentity>,
}

struct StartSessionBinding<'value> {
    task_id: u64,
    session_id: u64,
    workbook_text: &'value str,
    helper_identity: &'value ProcessIdentity,
    pipe_name: &'value str,
    timeout: Duration,
}

/// Production-private client for one authenticated Excel save-helper session.
pub struct ExcelSaveHelperClient {
    config: ExcelSaveHelperConfig,
    active_permit: Option<ActiveWritableHelperPermit>,
    session: Option<HelperSession>,
}

impl ExcelSaveHelperClient {
    /// Construct a client from an explicit validated configuration.
    ///
    /// This does not spawn a helper or acquire the process-wide active-helper permit.
    #[must_use]
    pub const fn new(config: ExcelSaveHelperConfig) -> Self {
        Self {
            config,
            active_permit: None,
            session: None,
        }
    }

    /// Return the currently active lifecycle phase, if a helper is owned.
    #[must_use]
    pub fn phase(&self) -> Option<ExcelSaveHelperPhase> {
        self.session.as_ref().map(|session| session.phase)
    }

    /// Return the captured complete helper process identity while a helper is owned.
    #[must_use]
    pub fn helper_identity(&self) -> Option<&ExcelSaveHelperProcessIdentity> {
        self.session
            .as_ref()
            .map(|session| &session.helper_identity)
    }

    /// Return the helper-reported Excel identity after a successful writable open.
    #[must_use]
    pub fn excel_identity(&self) -> Option<&ExcelSaveHelperProcessIdentity> {
        self.session
            .as_ref()
            .and_then(|session| session.excel_identity.as_ref())
    }

    /// Launch one helper, authenticate its local pipe, and bind a session.
    ///
    /// # Errors
    /// Rejects a second active helper before spawn, invalid task/session or
    /// workbook bindings, launch/handshake failures, and response drift. Any
    /// failure after spawn terminates and reaps the launched helper tree.
    pub fn start_session(
        &mut self,
        task_id: u64,
        session_id: u64,
        workbook_path: &Path,
    ) -> PlatformResult<ExcelSaveHelperPhase> {
        self.ensure_can_launch_helper()?;
        validate_session_ids(task_id, session_id)?;
        let workbook_path = self.validate_workbook_binding(workbook_path)?;
        let workbook_text = workbook_path
            .to_str()
            .ok_or_else(|| invalid_request("Excel workbook path must be UTF-8"))?
            .to_owned();
        let permit = ActiveWritableHelperPermit::acquire()?;
        let (mut helper, mut control, helper_identity, pipe_name) =
            self.launch_helper_resources()?;
        let binding = StartSessionBinding {
            task_id,
            session_id,
            workbook_text: &workbook_text,
            helper_identity: &helper_identity,
            pipe_name: &pipe_name,
            timeout: self.config.timeout(),
        };
        let parsed = match bind_initial_session(&mut control, &binding) {
            Ok(parsed) => parsed,
            Err(error) => {
                let cleanup = terminate_helper_and_close(&mut helper, &mut control);
                return cleanup_after_error(error, cleanup);
            }
        };
        self.active_permit = Some(permit);
        self.session = Some(HelperSession {
            helper: Some(helper),
            control,
            helper_identity,
            pipe_nonce: pipe_name,
            task_id,
            session_id,
            workbook_path,
            phase: parsed.phase,
            excel_identity: None,
        });
        Ok(parsed.phase)
    }

    fn ensure_can_launch_helper(&self) -> PlatformResult<()> {
        if self.session.is_some() || self.active_permit.is_some() {
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "Excel save-helper client already owns an active helper",
            ));
        }
        Ok(())
    }

    fn launch_helper_resources(
        &self,
    ) -> PlatformResult<(
        SupervisedHelper,
        LocalControlClient,
        ProcessIdentity,
        String,
    )> {
        let nonce = random_hex(PIPE_NONCE_BYTES, "helper pipe nonce")?;
        let pipe_name = format!("{PIPE_PREFIX}{nonce}");
        let token = random_hex(TOKEN_BYTES, "helper authentication token")?;
        let request = HelperLaunchRequest::new(
            self.config.helper_executable().to_path_buf(),
            pipe_name.clone(),
            TOKEN_ENVIRONMENT_VARIABLE.to_owned(),
            self.config.host_image().to_path_buf(),
            HelperLaunchRoots::new(
                self.config.journal_root().to_path_buf(),
                self.config.shadow_root().to_path_buf(),
            ),
            self.config.timeout(),
        )?;
        let mut helper = launch_helper(&request, &token, |process_id| {
            crate::excel_process::process_identity(process_id)
                .map(|observed| observed.map(to_supervised_identity))
        })?;
        let helper_identity = helper.identity().clone();
        match LocalControlClient::connect_and_handshake(&pipe_name, &token, self.config.timeout()) {
            Ok(control) => Ok((helper, control, helper_identity, pipe_name)),
            Err(error) => cleanup_launched_helper(&mut helper, error),
        }
    }

    /// Open one helper-owned writable workbook from the bound `Open` phase.
    ///
    /// # Errors
    /// Rejects a non-`Open` phase, workbook drift, timeout, or any response
    /// shape/phase/identity drift; an active session is terminated and reaped.
    pub fn open_writable(
        &mut self,
        workbook_path: &Path,
    ) -> PlatformResult<ExcelSaveHelperProcessIdentity> {
        let workbook = self.validated_session_workbook(workbook_path)?;
        self.require_phase(ExcelSaveHelperPhase::Open)?;
        let payload = workbook_payload("open_writable", &workbook);
        let outcome = self.execute_session_request(SessionRequestSpec {
            kind: ControlMessageKind::OpenWritable,
            payload,
            timeout: self.config.timeout(),
            expected_operation: "accepted",
            expected_phase: ExcelSaveHelperPhase::Writing,
            expected_control_closed: false,
            extra_spec: ResponseExtraSpec::OpenWritable,
            require_helper_after: true,
        })?;
        let Some(identity) = outcome.response.excel_identity else {
            return self.abort_session_with(invalid_response(
                "open_writable response omitted a validated Excel identity",
            ));
        };
        let session = self
            .session
            .as_mut()
            .ok_or_else(|| invalid_response("helper session vanished after open_writable"))?;
        session.excel_identity = Some(identity.clone());
        session.phase = ExcelSaveHelperPhase::Writing;
        Ok(identity)
    }

    /// Execute one exact scalar-save request from the bound `Writing` phase.
    ///
    /// # Errors
    /// Rejects workbook, selector, scalar, phase, deadline, or receipt drift.
    /// Any failure after the request begin terminates and reaps the helper.
    pub fn execute_scalar_save(
        &mut self,
        workbook_path: &Path,
        selector: &ExcelSaveHelperSelector,
        scalar: &ExcelSaveHelperScalar,
    ) -> PlatformResult<ExcelSaveHelperSaveReceipt> {
        let workbook = self.validated_session_workbook(workbook_path)?;
        self.require_phase(ExcelSaveHelperPhase::Writing)?;
        let payload = scalar_save_payload(&workbook, selector, scalar)?;
        let outcome = self.execute_session_request(SessionRequestSpec {
            kind: ControlMessageKind::ExecuteScalarSave,
            payload,
            timeout: self.config.timeout(),
            expected_operation: "accepted",
            expected_phase: ExcelSaveHelperPhase::Saved,
            expected_control_closed: false,
            extra_spec: ResponseExtraSpec::SaveReceipt { selector, scalar },
            require_helper_after: true,
        })?;
        let Some(receipt) = outcome.response.save_receipt else {
            return self.abort_session_with(invalid_response(
                "execute_scalar_save response omitted a validated receipt",
            ));
        };
        self.require_active_session_mut()?.phase = ExcelSaveHelperPhase::Saved;
        Ok(receipt)
    }

    /// Roll back the retained saved receipt and verified helper shadow.
    ///
    /// # Errors
    /// Rejects a non-`Saved` phase or any response drift; any failure terminates
    /// and reaps the helper while leaving durable recovery evidence intact.
    pub fn rollback(&mut self) -> PlatformResult<ExcelSaveHelperPhase> {
        self.require_phase(ExcelSaveHelperPhase::Saved)?;
        let payload = operation_only_payload("rollback");
        let outcome = self.execute_session_request(SessionRequestSpec {
            kind: ControlMessageKind::Rollback,
            payload,
            timeout: self.config.timeout(),
            expected_operation: "accepted",
            expected_phase: ExcelSaveHelperPhase::Closing,
            expected_control_closed: false,
            extra_spec: ResponseExtraSpec::None,
            require_helper_after: true,
        })?;
        self.require_active_session_mut()?.phase = ExcelSaveHelperPhase::Closing;
        Ok(outcome.response.phase)
    }

    /// Finalize the retained saved receipt after verified shadow deletion.
    ///
    /// # Errors
    /// Rejects workbook or phase drift, timeout, or response mismatch; any
    /// failure terminates and reaps the helper and preserves recovery evidence.
    pub fn finalize_saved(&mut self, workbook_path: &Path) -> PlatformResult<ExcelSaveHelperPhase> {
        let workbook = self.validated_session_workbook(workbook_path)?;
        self.require_phase(ExcelSaveHelperPhase::Saved)?;
        let payload = workbook_payload("finalize_saved", &workbook);
        let outcome = self.execute_session_request(SessionRequestSpec {
            kind: ControlMessageKind::FinalizeSaved,
            payload,
            timeout: self.config.timeout(),
            expected_operation: "accepted",
            expected_phase: ExcelSaveHelperPhase::Closing,
            expected_control_closed: false,
            extra_spec: ResponseExtraSpec::None,
            require_helper_after: true,
        })?;
        self.require_active_session_mut()?.phase = ExcelSaveHelperPhase::Closing;
        Ok(outcome.response.phase)
    }

    /// Send one bounded heartbeat with a five-second default deadline.
    ///
    /// # Errors
    /// Rejects timeout or any phase/response drift; any failure terminates and
    /// reaps the helper rather than retrying another helper.
    pub fn heartbeat(&mut self) -> PlatformResult<ExcelSaveHelperPhase> {
        let phase = self
            .phase()
            .ok_or_else(|| invalid_request("no Excel save helper session is active"))?;
        let timeout = self.config.timeout().min(HEARTBEAT_TIMEOUT);
        let payload = operation_only_payload("heartbeat");
        let outcome = self.execute_session_request(SessionRequestSpec {
            kind: ControlMessageKind::Heartbeat,
            payload,
            timeout,
            expected_operation: "accepted",
            expected_phase: phase,
            expected_control_closed: false,
            extra_spec: ResponseExtraSpec::None,
            require_helper_after: true,
        })?;
        Ok(outcome.response.phase)
    }

    /// Close an unsaved `Writing` session without claiming a save occurred.
    ///
    /// # Errors
    /// Rejects any phase other than `Writing` or any response drift.
    pub fn close(&mut self) -> PlatformResult<ExcelSaveHelperPhase> {
        self.require_phase(ExcelSaveHelperPhase::Writing)?;
        let payload = operation_only_payload("close");
        let outcome = self.execute_session_request(SessionRequestSpec {
            kind: ControlMessageKind::Close,
            payload,
            timeout: self.config.timeout(),
            expected_operation: "accepted",
            expected_phase: ExcelSaveHelperPhase::Closing,
            expected_control_closed: false,
            extra_spec: ResponseExtraSpec::None,
            require_helper_after: true,
        })?;
        self.require_active_session_mut()?.phase = ExcelSaveHelperPhase::Closing;
        Ok(outcome.response.phase)
    }

    /// Send the final shutdown request, wait for helper exit, and reap it.
    ///
    /// `Open` performs the ADR-0116 control-only shutdown and reports
    /// `control_closed=true`; `Closing` performs the terminal shutdown.
    ///
    /// # Errors
    /// Rejects unsupported phases, response drift, non-zero helper exit, or
    /// bounded cleanup failure. The helper tree is terminated/reaped on error.
    pub fn shutdown(&mut self) -> PlatformResult<ExcelSaveHelperShutdown> {
        let phase = self
            .phase()
            .ok_or_else(|| invalid_request("no Excel save helper session is active"))?;
        let (operation, expected_phase, control_closed) = match phase {
            ExcelSaveHelperPhase::Open => ("control_closed", ExcelSaveHelperPhase::Open, true),
            ExcelSaveHelperPhase::Closing => ("accepted", ExcelSaveHelperPhase::Terminal, false),
            _ => {
                return Err(invalid_request(format!(
                    "Excel save-helper shutdown is invalid from {}",
                    phase.label()
                )));
            }
        };
        let payload = operation_only_payload("shutdown");
        let outcome = self.execute_session_request(SessionRequestSpec {
            kind: ControlMessageKind::Shutdown,
            payload,
            timeout: self.config.timeout(),
            expected_operation: operation,
            expected_phase,
            expected_control_closed: control_closed,
            extra_spec: ResponseExtraSpec::None,
            require_helper_after: false,
        })?;
        let remaining = remaining_timeout(outcome.deadline, "wait for helper exit");
        let wait_result = remaining.and_then(|timeout| {
            let session = self
                .session
                .as_mut()
                .ok_or_else(|| invalid_response("helper session vanished during shutdown"))?;
            session
                .helper
                .as_mut()
                .ok_or_else(|| invalid_response("helper was already reaped during shutdown"))?
                .wait_for_exit(timeout)
        });
        let Some(mut session) = self.session.take() else {
            return Err(invalid_response("helper session vanished during shutdown"));
        };
        match wait_result {
            Ok(status) if status.success() => {
                let close_result = session.control.close();
                self.active_permit.take();
                close_result.map_err(|error| {
                    PlatformError::new(
                        ErrorCode::Fatal,
                        format!("helper exited but pipe close failed: {error}"),
                    )
                })?;
                Ok(ExcelSaveHelperShutdown {
                    phase: outcome.response.phase,
                    control_closed: outcome.response.control_closed,
                })
            }
            Ok(status) => {
                let primary = PlatformError::new(
                    ErrorCode::TargetUnresponsive,
                    format!("helper shutdown exited with non-success status {status}"),
                );
                let close_result = session.control.close();
                self.active_permit.take();
                cleanup_after_error(primary, close_result)
            }
            Err(error) => {
                let cleanup = terminate_session(&mut session);
                cleanup_after_error(error, cleanup)
            }
        }
    }

    /// Terminate and reap the owned helper tree without deleting durable journals.
    ///
    /// This explicit task-end path is used when a save attempt has no validated
    /// saved receipt; it never claims rollback or finalization success. Returns
    /// `ToolInvalidArgs` when no active helper session is owned. On termination or
    /// pipe-close failure the session and process-wide permit remain owned so no
    /// cleanup success is reported.
    ///
    /// The abort path closes the control pipe first and gives the helper one
    /// bounded grace window to observe the broken pipe and clean up an owned COM
    /// Excel process before falling back to helper-tree termination. This avoids
    /// leaving an open-phase Excel orphan when Excel is launched outside the
    /// helper's Job Object.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` without an active session and `Fatal` when the
    /// owned helper tree cannot be terminated/reaped or its pipe cannot close.
    pub fn terminate(&mut self) -> PlatformResult<()> {
        let Some(session) = self.session.as_mut() else {
            return Err(invalid_request("no Excel save helper session is active"));
        };
        terminate_session(session)?;
        self.session = None;
        self.active_permit.take();
        Ok(())
    }

    fn validate_workbook_binding(&self, workbook_path: &Path) -> PlatformResult<PathBuf> {
        let canonical = crate::excel_process::validate_workbook_path(workbook_path)?;
        let text = canonical
            .to_str()
            .ok_or_else(|| invalid_request("Excel workbook path must be UTF-8"))?;
        if text.len() > MAX_WORKBOOK_PATH_BYTES || text.contains('\0') {
            return Err(invalid_request(
                "Excel workbook path exceeds its bound or contains NUL",
            ));
        }
        if paths_overlap(&canonical, self.config.journal_root())
            || paths_overlap(&canonical, self.config.shadow_root())
        {
            return Err(invalid_request(
                "Excel workbook path must not overlap helper journal or shadow roots",
            ));
        }
        Ok(canonical)
    }

    fn validated_session_workbook(&self, workbook_path: &Path) -> PlatformResult<String> {
        let session = self
            .session
            .as_ref()
            .ok_or_else(|| invalid_request("no Excel save helper session is active"))?;
        let canonical = self.validate_workbook_binding(workbook_path)?;
        if canonical != session.workbook_path {
            return Err(invalid_request(
                "Excel workbook path drifted from the bound helper session",
            ));
        }
        canonical
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| invalid_request("Excel workbook path must be UTF-8"))
    }

    fn require_phase(&self, expected: ExcelSaveHelperPhase) -> PlatformResult<()> {
        let actual = self
            .phase()
            .ok_or_else(|| invalid_request("no Excel save helper session is active"))?;
        if actual != expected {
            return Err(invalid_request(format!(
                "Excel save-helper phase {} is invalid for an operation requiring {}",
                actual.label(),
                expected.label()
            )));
        }
        Ok(())
    }

    fn require_active_session_mut(&mut self) -> PlatformResult<&mut HelperSession> {
        self.session
            .as_mut()
            .ok_or_else(|| invalid_request("no Excel save helper session is active"))
    }

    fn execute_session_request(
        &mut self,
        request: SessionRequestSpec<'_>,
    ) -> PlatformResult<SessionRequestOutcome> {
        match self.try_execute_session_request(request) {
            Ok(outcome) => Ok(outcome),
            Err(error) => self.abort_session_with(error),
        }
    }

    fn try_execute_session_request(
        &mut self,
        request: SessionRequestSpec<'_>,
    ) -> PlatformResult<SessionRequestOutcome> {
        let SessionRequestSpec {
            kind,
            payload,
            timeout,
            expected_operation,
            expected_phase,
            expected_control_closed,
            extra_spec,
            require_helper_after,
        } = request;
        let session = self
            .session
            .as_mut()
            .ok_or_else(|| invalid_request("no Excel save helper session is active"))?;
        ensure_helper_identity(&session.helper_identity)?;
        let workbook_text = session
            .workbook_path
            .to_str()
            .ok_or_else(|| invalid_request("bound workbook path must be UTF-8"))?
            .to_owned();
        let request_id = generate_request_id()?;
        let request = build_control_request(
            ControlRequestContext {
                helper_identity: &session.helper_identity,
                pipe_nonce: &session.pipe_nonce,
                task_id: session.task_id,
                session_id: session.session_id,
            },
            &request_id,
            kind,
            payload,
            timeout,
        )?;
        let response = session
            .control
            .request(&request.request, request.deadline)?;
        let extra = match extra_spec {
            ResponseExtraSpec::None => ResponseExtra::None,
            ResponseExtraSpec::OpenWritable => ResponseExtra::OpenWritable,
            ResponseExtraSpec::SaveReceipt { selector, scalar } => ResponseExtra::SaveReceipt {
                request_id: &request_id,
                workbook_path: &workbook_text,
                selector,
                scalar,
            },
        };
        let expectation = ResponseExpectation {
            operation: expected_operation,
            phase: expected_phase,
            control_closed: expected_control_closed,
            extra,
        };
        let parsed = validate_control_response(&response, &expectation)?;
        if require_helper_after {
            ensure_helper_identity(&session.helper_identity)?;
        }
        Ok(SessionRequestOutcome {
            response: parsed,
            deadline: request.deadline,
        })
    }

    fn abort_session_with<T>(&mut self, primary: PlatformError) -> PlatformResult<T> {
        let Some(mut session) = self.session.take() else {
            return Err(primary);
        };
        let cleanup = terminate_session(&mut session);
        if cleanup.is_ok() {
            self.active_permit.take();
        }
        cleanup_after_error(primary, cleanup)
    }
}

impl Drop for ExcelSaveHelperClient {
    fn drop(&mut self) {
        let Some(mut session) = self.session.take() else {
            return;
        };
        if terminate_session(&mut session).is_err() {
            std::process::abort();
        }
    }
}

#[derive(Clone, Copy)]
enum ResponseExtraSpec<'value> {
    None,
    OpenWritable,
    SaveReceipt {
        selector: &'value ExcelSaveHelperSelector,
        scalar: &'value ExcelSaveHelperScalar,
    },
}

struct SessionRequestOutcome {
    response: ParsedControlResponse,
    deadline: Instant,
}

struct SessionRequestSpec<'value> {
    kind: ControlMessageKind,
    payload: JsonValue,
    timeout: Duration,
    expected_operation: &'static str,
    expected_phase: ExcelSaveHelperPhase,
    expected_control_closed: bool,
    extra_spec: ResponseExtraSpec<'value>,
    require_helper_after: bool,
}

fn cleanup_launched_helper<T>(
    helper: &mut SupervisedHelper,
    primary: PlatformError,
) -> PlatformResult<T> {
    let cleanup = helper.terminate().map(|_| ()).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("helper launch cleanup failed: {error}"),
        )
    });
    cleanup_after_error(primary, cleanup)
}

fn bind_initial_session(
    control: &mut LocalControlClient,
    binding: &StartSessionBinding<'_>,
) -> PlatformResult<ParsedControlResponse> {
    ensure_helper_identity(binding.helper_identity)?;
    let request_id = generate_request_id()?;
    let request = build_control_request(
        ControlRequestContext {
            helper_identity: binding.helper_identity,
            pipe_nonce: binding.pipe_name,
            task_id: binding.task_id,
            session_id: binding.session_id,
        },
        &request_id,
        ControlMessageKind::StartSession,
        workbook_payload("start_session", binding.workbook_text),
        binding.timeout,
    )?;
    let response = control.request(&request.request, request.deadline)?;
    let expectation = ResponseExpectation {
        operation: "accepted",
        phase: ExcelSaveHelperPhase::Open,
        control_closed: false,
        extra: ResponseExtra::None,
    };
    let parsed = validate_control_response(&response, &expectation)?;
    ensure_helper_identity(binding.helper_identity)?;
    Ok(parsed)
}

fn terminate_helper_and_close(
    helper: &mut SupervisedHelper,
    control: &mut LocalControlClient,
) -> PlatformResult<()> {
    helper.terminate().map(|_| ()).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("helper termination failed after launch error: {error}"),
        )
    })?;
    control.close()
}

fn terminate_session(session: &mut HelperSession) -> PlatformResult<()> {
    // Closing the control peer first lets an in-flight helper finish its current
    // request, observe the broken response pipe, and run its own bounded cleanup
    // (including a COM-launched Excel process that is not inside its Job Object).
    // `wait_for_exit` falls back to an owned tree termination only after the
    // bounded grace window expires.
    let pipe_result = close_control_pipe(&mut session.control);
    let helper_result = session.helper.as_mut().map_or(Ok(()), |helper| {
        helper
            .wait_for_exit(ABORT_REAP_TIMEOUT)
            .map(|_| ())
            .map_err(|error| {
                PlatformError::new(
                    ErrorCode::Fatal,
                    format!("active helper graceful reap failed: {error}"),
                )
            })
    });
    if helper_result.is_ok() {
        session.helper = None;
    }
    match (helper_result, pipe_result) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(helper_error), Ok(())) | (Ok(()), Err(helper_error)) => Err(helper_error),
        (Err(helper_error), Err(pipe_error)) => Err(PlatformError::new(
            ErrorCode::Fatal,
            format!("{helper_error}; {pipe_error}"),
        )),
    }
}

fn close_control_pipe(control: &mut LocalControlClient) -> PlatformResult<()> {
    control
        .close()
        .map_err(|error| map_control_close_error(&error))
}

fn map_control_close_error(error: &PlatformError) -> PlatformError {
    PlatformError::new(
        ErrorCode::Fatal,
        format!("active helper pipe close failed: {error}"),
    )
}

fn cleanup_after_error<T>(
    primary: PlatformError,
    cleanup: PlatformResult<()>,
) -> PlatformResult<T> {
    match cleanup {
        Ok(()) => Err(primary),
        Err(cleanup_error) => Err(PlatformError::new(
            ErrorCode::Fatal,
            format!("{primary}; cleanup also failed: {cleanup_error}"),
        )),
    }
}

#[cfg(test)]
#[path = "excel_save_helper_client_tests.rs"]
mod tests;
