//! Excel T2.2 writable-open and scalar-save handlers over an injected helper port.
//!
//! Responsibilities:
//! - validate exact model input, bounded paths/ranges/scalars, and helper responses;
//! - serialize helper operations while keeping registry/anchor state fail-closed;
//! - retain only fixed model projections while private identities/receipts stay in Host memory;
//! - expose the two-phase task-end gate around helper disposition and recovery sweep.
//!
//! Boundaries:
//! - no `ToolBus` registration, `tools.json`, production assembly, shell, COM, or process creation.

use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use assistant_platform_api::Fingerprint;
use assistant_protocol::ErrorCode;
use assistant_storage::Clock;
use assistant_undo::ContentDigest;
use serde_json::{Map, Value, json};

use super::anchor::{AnchorPrecheck, AnchorStore, ExcelT22AnchorCapture, ExcelT22AnchorHandle};
use super::files::{
    ValidatedWorkbookFile, fingerprint_for_digest, hash_existing_workbook, validate_workbook_file,
};
use super::model::{
    ExcelT22CallContext, ExcelT22Error, ExcelT22HelperPhase, ExcelT22OpenResult, ExcelT22Scalar,
    ExcelT22Selector, ExcelT22ToolResult, MAX_RANGE_PAYLOAD_BYTES, MAX_SESSION_TOKEN_BYTES,
    MAX_WORKBOOK_PATH_BYTES, TOOL_RANGE_WRITE_AND_SAVE, TOOL_WORKBOOK_OPEN_WRITABLE, fatal,
    format_unix_ms_utc, invalid_arguments, parse_scalar, parse_selector, reject_unknown_fields,
    required_string, validate_session_token, verify_failed,
};
use super::receipt::ExcelT22SaveReceipt;
use super::registry::{ExcelT22TokenSource, RegisteredOpen, SessionRecord, SessionRegistry};
use super::task_end::{
    ExcelT22TaskDisposition, ExcelT22TaskEndTicket, cleanup_helper_for_task_end,
};

const LIFECYCLE_RUNNING: u8 = 0;
const LIFECYCLE_CLOSING: u8 = 1;
const LIFECYCLE_BLOCKED: u8 = 2;

/// Narrow helper boundary explicitly injected into the private T2.2 handlers.
pub trait ExcelT22HelperPort: Send {
    /// Starts one authenticated helper and opens one helper-owned writable workbook.
    ///
    /// # Errors
    ///
    /// Returns a typed platform error on validation, launch, handshake, identity,
    /// or response failure; the adapter must clean up any spawned helper.
    fn start_and_open_writable(
        &mut self,
        task_id: &str,
        tool_bus_session_id: &str,
        workbook_path: &Path,
    ) -> Result<ExcelT22OpenResult, ExcelT22Error>;

    /// Executes one bounded scalar-save transaction through the helper.
    ///
    /// # Errors
    ///
    /// Returns a typed error on phase, payload, request, or response failure.
    fn execute_scalar_save(
        &mut self,
        workbook_path: &Path,
        selector: &ExcelT22Selector,
        scalar: &ExcelT22Scalar,
    ) -> Result<ExcelT22SaveReceipt, ExcelT22Error>;

    /// Rolls back the retained saved receipt and verified helper shadow.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the helper is not saved or rollback verification fails.
    fn rollback(&mut self) -> Result<(), ExcelT22Error>;

    /// Finalizes a saved transaction after verified shadow deletion.
    ///
    /// # Errors
    ///
    /// Returns a typed error on phase, digest, shadow, or response failure.
    fn finalize_saved(&mut self, workbook_path: &Path) -> Result<(), ExcelT22Error>;

    /// Closes an unsaved `Writing` session without claiming a save.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the helper is not in a closable unsaved phase.
    fn close(&mut self) -> Result<(), ExcelT22Error>;

    /// Shuts down a live helper and waits for bounded reaping.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the helper does not converge to terminal state.
    fn shutdown(&mut self) -> Result<(), ExcelT22Error>;

    /// Terminates and reaps the owned helper tree without deleting journal evidence.
    ///
    /// # Errors
    ///
    /// Returns a typed error when termination or reaping fails.
    fn terminate(&mut self) -> Result<(), ExcelT22Error>;

    /// Returns the current helper lifecycle phase, or `None` after reap.
    fn phase(&self) -> Option<ExcelT22HelperPhase>;
}

struct ParsedWriteInput {
    token: String,
    selector: ExcelT22Selector,
    scalar: ExcelT22Scalar,
}

struct PreparedSave {
    session: SessionRecord,
    precheck: AnchorPrecheck,
    receipt: ExcelT22SaveReceipt,
}

/// Private Excel T2.2 writable handler set over one injected helper port.
pub struct ExcelT22WritableHandlers<H>
where
    H: ExcelT22HelperPort,
{
    helper: Mutex<H>,
    operation_gate: Mutex<()>,
    sessions: Mutex<SessionRegistry>,
    anchors: Mutex<AnchorStore>,
    lifecycle: AtomicU8,
}

impl<H> ExcelT22WritableHandlers<H>
where
    H: ExcelT22HelperPort,
{
    /// Creates one private handler set with explicit clock and token source injection.
    #[must_use]
    pub fn new(
        helper: H,
        clock: Arc<dyn Clock>,
        token_source: Arc<dyn ExcelT22TokenSource>,
    ) -> Self {
        Self {
            helper: Mutex::new(helper),
            operation_gate: Mutex::new(()),
            sessions: Mutex::new(SessionRegistry::new(clock, token_source)),
            anchors: Mutex::new(AnchorStore::new()),
            lifecycle: AtomicU8::new(LIFECYCLE_RUNNING),
        }
    }

    /// Captures one Runtime L1 anchor binding before its scalar-save step.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the lifecycle is closing/blocked, the anchor
    /// shape/binding is invalid, or the bounded store is full.
    pub fn capture_l1_anchor(
        &self,
        capture: ExcelT22AnchorCapture,
    ) -> Result<ExcelT22AnchorHandle, ExcelT22Error> {
        self.ensure_running("capture L1 anchor")?;
        lock_mutex(&self.anchors, "Excel L1 anchor store")?.capture(capture)
    }

    /// Handles `excel.workbook.open_writable` without registering it in `ToolBus`.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for malformed input/path/token, `TargetNotFound`
    /// for a missing workbook, `VerifyFailed` for digest/identity drift, and
    /// existing platform/helper errors mapped by the injected adapter.
    pub fn open_writable(
        &self,
        call: &ExcelT22CallContext,
        arguments: &Map<String, Value>,
    ) -> Result<ExcelT22ToolResult, ExcelT22Error> {
        self.ensure_running(TOOL_WORKBOOK_OPEN_WRITABLE)?;
        reject_unknown_fields(arguments, &["workbook_path"], TOOL_WORKBOOK_OPEN_WRITABLE)?;
        let workbook_path_text = required_string(
            arguments,
            "workbook_path",
            TOOL_WORKBOOK_OPEN_WRITABLE,
            MAX_WORKBOOK_PATH_BYTES,
        )?
        .to_owned();
        let validated = validate_workbook_file(&workbook_path_text)?;
        let operation_guard = lock_mutex(&self.operation_gate, "Excel writable operation gate")?;
        self.ensure_running(TOOL_WORKBOOK_OPEN_WRITABLE)?;
        let token = {
            let mut sessions = lock_mutex(&self.sessions, "Excel writable session registry")?;
            sessions.ensure_can_open()?;
            sessions.claim_fresh_token()?
        };
        let (open_result, post_fingerprint) = self.open_helper_and_recheck(call, &validated)?;
        let registration_result = {
            let mut sessions = lock_mutex(&self.sessions, "Excel writable session registry")?;
            sessions.register_open(
                call,
                token,
                validated.canonical_path.clone(),
                validated.file_digest.clone(),
                &open_result,
            )
        };
        let registered = match registration_result {
            Ok(registered) => registered,
            Err(error) => {
                let cleanup = self.cleanup_helper_after_abort();
                return Err(combine_cleanup_error(error, cleanup));
            }
        };
        let projection = match build_open_projection(&validated, &registered, &post_fingerprint) {
            Ok(projection) => projection,
            Err(error) => {
                let registry_cleanup =
                    lock_mutex(&self.sessions, "Excel writable session registry")
                        .and_then(|mut sessions| sessions.abort_open(call, &registered.token));
                let error = match registry_cleanup {
                    Ok(()) => error,
                    Err(cleanup) => fatal(format!(
                        "{error}; failed to remove unreturned Excel session: {cleanup}"
                    )),
                };
                let cleanup = self.cleanup_helper_after_abort();
                drop(operation_guard);
                return Err(combine_cleanup_error(error, cleanup));
            }
        };
        drop(operation_guard);
        Ok(projection)
    }

    /// Handles `excel.range.write_and_save` without registering it in `ToolBus`.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for malformed/oversized input or unknown/expired
    /// tokens, `VerifyFailed` for missing/ambiguous L1 anchors or receipt/digest
    /// drift, and mapped helper errors after preserving recovery evidence.
    pub fn write_and_save(
        &self,
        call: &ExcelT22CallContext,
        arguments: &Map<String, Value>,
    ) -> Result<ExcelT22ToolResult, ExcelT22Error> {
        self.ensure_running(TOOL_RANGE_WRITE_AND_SAVE)?;
        let request = parse_write_input(arguments)?;
        let operation_guard = lock_mutex(&self.operation_gate, "Excel writable operation gate")?;
        self.ensure_running(TOOL_RANGE_WRITE_AND_SAVE)?;
        let prepared = self.execute_scalar_save_with_precheck(call, &request)?;
        let projection = self.finalize_save(call, &request, prepared)?;
        self.ensure_running(TOOL_RANGE_WRITE_AND_SAVE)?;
        drop(operation_guard);
        Ok(ExcelT22ToolResult::new(projection, true))
    }

    fn open_helper_and_recheck(
        &self,
        call: &ExcelT22CallContext,
        validated: &ValidatedWorkbookFile,
    ) -> Result<(ExcelT22OpenResult, Fingerprint), ExcelT22Error> {
        let open_result = {
            let mut helper = lock_mutex(&self.helper, "Excel helper port")?;
            helper.start_and_open_writable(
                call.task_id(),
                call.tool_bus_session_id(),
                &validated.canonical_path,
            )?
        };
        if let Err(error) = open_result.validate_distinct_identities() {
            let cleanup = self.cleanup_helper_after_abort();
            return Err(combine_cleanup_error(error, cleanup));
        }
        if let Err(error) = self.ensure_running(TOOL_WORKBOOK_OPEN_WRITABLE) {
            let cleanup = self.cleanup_helper_after_abort();
            return Err(combine_cleanup_error(error, cleanup));
        }
        let post_digest = match hash_existing_workbook(&validated.canonical_path) {
            Ok(digest) => digest,
            Err(error) => {
                let cleanup = self.cleanup_helper_after_abort();
                return Err(combine_cleanup_error(error, cleanup));
            }
        };
        if post_digest != validated.file_digest {
            let cleanup = self.cleanup_helper_after_abort();
            return Err(combine_cleanup_error(
                verify_failed("workbook file digest changed during writable open"),
                cleanup,
            ));
        }
        let post_fingerprint = fingerprint_for_digest(&post_digest)?;
        Ok((open_result, post_fingerprint))
    }

    fn execute_scalar_save_with_precheck(
        &self,
        call: &ExcelT22CallContext,
        request: &ParsedWriteInput,
    ) -> Result<PreparedSave, ExcelT22Error> {
        let session = lock_mutex(&self.sessions, "Excel writable session registry")?
            .lookup_for_write(call, &request.token)?;
        let current_digest = hash_existing_workbook(&session.workbook_path)?;
        let precheck = lock_mutex(&self.anchors, "Excel L1 anchor store")?.precheck_write(
            call,
            &session.workbook_path,
            &current_digest,
        )?;
        lock_mutex(&self.anchors, "Excel L1 anchor store")?.prepare_write(precheck.handle)?;
        lock_mutex(&self.sessions, "Excel writable session registry")?
            .begin_save_attempt(call, &request.token)?;
        let receipt_result = {
            let mut helper = lock_mutex(&self.helper, "Excel helper port")?;
            helper.execute_scalar_save(&session.workbook_path, &request.selector, &request.scalar)
        };
        let receipt = match receipt_result {
            Ok(receipt) => receipt,
            Err(error) => {
                return Err(self.finish_failed_save(call, &request.token, error));
            }
        };
        Ok(PreparedSave {
            session,
            precheck,
            receipt,
        })
    }

    fn finalize_save(
        &self,
        call: &ExcelT22CallContext,
        request: &ParsedWriteInput,
        prepared: PreparedSave,
    ) -> Result<Value, ExcelT22Error> {
        let PreparedSave {
            session,
            precheck,
            receipt,
        } = prepared;
        let workbook_path_text = session
            .workbook_path
            .to_str()
            .ok_or_else(|| invalid_arguments("bound workbook_path must remain UTF-8"))?;
        let binding = match receipt.validate_binding(
            workbook_path_text,
            &request.selector,
            &request.scalar,
        ) {
            Ok(binding) => binding,
            Err(error) => {
                let failure = self.finish_failed_save(call, &request.token, error);
                return Err(failure);
            }
        };
        if binding.pre_file_digest != precheck.pre_file_digest
            || !binding
                .workbook_fingerprint_before
                .eq(&precheck.pre_fingerprint)
        {
            return Err(self.handle_pre_digest_mismatch(
                call,
                &request.token,
                &session,
                &precheck.pre_file_digest,
            ));
        }
        let current_post_digest = match hash_existing_workbook(&session.workbook_path) {
            Ok(digest) => digest,
            Err(error) => {
                let failure = self.finish_failed_save(call, &request.token, error);
                return Err(failure);
            }
        };
        if current_post_digest != binding.post_file_digest {
            let failure = self.finish_failed_save(
                call,
                &request.token,
                verify_failed("saved workbook file digest differs from the helper receipt"),
            );
            return Err(failure);
        }
        let projection = build_save_projection(&receipt, &binding);
        if let Err(error) = enforce_result_payload_bound(&projection) {
            let failure = self.finish_failed_save(call, &request.token, error);
            return Err(failure);
        }
        let anchor_result = lock_mutex(&self.anchors, "Excel L1 anchor store")?.record_post(
            precheck.handle,
            binding.post_file_digest.clone(),
            binding.workbook_fingerprint_after.clone(),
        );
        if let Err(error) = anchor_result {
            let failure = self.finish_failed_save(call, &request.token, error);
            return Err(failure);
        }
        let session_result = lock_mutex(&self.sessions, "Excel writable session registry")?
            .finish_save_success(call, &request.token, receipt, binding.post_file_digest);
        if let Err(error) = session_result {
            let failure = self.finish_failed_save(call, &request.token, error);
            return Err(failure);
        }
        Ok(projection)
    }

    /// Starts task-end: closes the gate, invalidates the token, and runs helper disposition.
    ///
    /// # Errors
    ///
    /// Returns a typed error only for invalid/stale task-end preconditions or
    /// poisoned synchronization. Helper disposition failures are retained in the
    /// returned ticket so the caller can still run the recovery sweep.
    pub fn begin_task_end(
        &self,
        call: &ExcelT22CallContext,
        disposition: ExcelT22TaskDisposition,
    ) -> Result<ExcelT22TaskEndTicket, ExcelT22Error> {
        lock_mutex(&self.sessions, "Excel writable session registry")?
            .validate_task_end_call(call)?;
        if self
            .lifecycle
            .compare_exchange(
                LIFECYCLE_RUNNING,
                LIFECYCLE_CLOSING,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_err()
        {
            return Err(fatal("Excel writable gate is already closing or blocked"));
        }
        let operation_guard = lock_mutex(&self.operation_gate, "Excel writable operation gate")?;
        let (registry_id, ticket_id, session) = {
            let mut sessions = lock_mutex(&self.sessions, "Excel writable session registry")?;
            let registry_id = sessions.registry_id();
            match sessions.begin_task_end(call) {
                Ok((ticket_id, session)) => (registry_id, ticket_id, session),
                Err(error) => {
                    self.lifecycle.store(LIFECYCLE_RUNNING, Ordering::Release);
                    return Err(error);
                }
            }
        };
        let cleanup_result = match session.as_ref() {
            Some(record) => {
                let mut helper = lock_mutex(&self.helper, "Excel helper port")?;
                cleanup_helper_for_task_end(&mut *helper, record, disposition)
            }
            None => Ok(()),
        };
        drop(operation_guard);
        Ok(ExcelT22TaskEndTicket::new(
            registry_id,
            ticket_id,
            call.task_id().to_owned(),
            call.tool_bus_session_id().to_owned(),
            cleanup_result.err(),
        ))
    }

    /// Completes task-end using the caller's recovery sweep result.
    ///
    /// # Errors
    ///
    /// Returns the combined helper/recovery error and leaves the gate blocked
    /// with anchors retained. Clean disposition and clean recovery release anchors
    /// for the task and reopen the gate.
    pub fn finish_task_end(
        &self,
        ticket: ExcelT22TaskEndTicket,
        recovery_result: Result<(), ExcelT22Error>,
    ) -> Result<(), ExcelT22Error> {
        let mut sessions = lock_mutex(&self.sessions, "Excel writable session registry")?;
        if sessions.registry_id() != ticket.registry_id {
            return Err(fatal(
                "Excel writable task-end ticket belongs to a different handler instance",
            ));
        }
        let recovery_error = recovery_result.err();
        if ticket.cleanup_error.is_none() && recovery_error.is_none() {
            if let Err(error) = sessions.validate_closing_ticket(ticket.ticket_id) {
                self.lifecycle.store(LIFECYCLE_BLOCKED, Ordering::Release);
                return Err(error);
            }
            if let Err(error) =
                lock_mutex(&self.anchors, "Excel L1 anchor store").map(|mut anchors| {
                    let _released =
                        anchors.release_for_task(&ticket.task_id, &ticket.tool_bus_session_id);
                })
            {
                let failure = sessions.finish_unclean(ticket.ticket_id).err();
                self.lifecycle.store(LIFECYCLE_BLOCKED, Ordering::Release);
                return Err(failure.unwrap_or(error));
            }
            if let Err(error) = sessions.finish_clean(ticket.ticket_id) {
                self.lifecycle.store(LIFECYCLE_BLOCKED, Ordering::Release);
                return Err(error);
            }
            self.lifecycle.store(LIFECYCLE_RUNNING, Ordering::Release);
            return Ok(());
        }
        let failure = super::task_end::combine_task_end_error(ticket.cleanup_error, recovery_error);
        if let Err(registry_error) = sessions.finish_unclean(ticket.ticket_id) {
            self.lifecycle.store(LIFECYCLE_BLOCKED, Ordering::Release);
            return Err(fatal(format!(
                "{failure}; registry task-end state also failed: {registry_error}"
            )));
        }
        drop(sessions);
        self.lifecycle.store(LIFECYCLE_BLOCKED, Ordering::Release);
        Err(failure)
    }

    #[cfg(test)]
    pub(crate) fn anchor_count(&self) -> Result<usize, ExcelT22Error> {
        Ok(lock_mutex(&self.anchors, "Excel L1 anchor store")?.active_count())
    }

    #[cfg(test)]
    pub(crate) fn active_session_count(&self) -> Result<usize, ExcelT22Error> {
        Ok(lock_mutex(&self.sessions, "Excel writable session registry")?.active_count())
    }

    #[cfg(test)]
    pub(crate) fn gate_is_running(&self) -> Result<bool, ExcelT22Error> {
        Ok(lock_mutex(&self.sessions, "Excel writable session registry")?.is_gate_running())
    }

    fn ensure_running(&self, tool: &str) -> Result<(), ExcelT22Error> {
        match self.lifecycle.load(Ordering::Acquire) {
            LIFECYCLE_RUNNING => Ok(()),
            LIFECYCLE_CLOSING => Err(fatal(format!(
                "{tool}: Excel writable task-end cleanup is in progress"
            ))),
            _ => Err(fatal(format!(
                "{tool}: Excel writable gate is blocked by an unresolved incident"
            ))),
        }
    }

    fn cleanup_helper_after_abort(&self) -> Result<(), ExcelT22Error> {
        let mut helper = lock_mutex(&self.helper, "Excel helper port")?;
        match helper.phase() {
            None => Ok(()),
            Some(ExcelT22HelperPhase::Open | ExcelT22HelperPhase::Closing) => helper.shutdown(),
            Some(ExcelT22HelperPhase::Writing) => {
                helper.close()?;
                helper.shutdown()
            }
            Some(ExcelT22HelperPhase::Saved | ExcelT22HelperPhase::Terminal) => {
                helper.terminate()?;
                if helper.phase().is_some() {
                    Err(fatal("Excel helper remained active after termination"))
                } else {
                    Ok(())
                }
            }
        }
    }

    fn finish_failed_save(
        &self,
        call: &ExcelT22CallContext,
        token: &str,
        primary: ExcelT22Error,
    ) -> ExcelT22Error {
        let registry_result = lock_mutex(&self.sessions, "Excel writable session registry")
            .and_then(|mut sessions| sessions.finish_save_failure(call, token));
        match registry_result {
            Ok(()) => primary,
            Err(error) => fatal(format!(
                "{primary}; failed to mark Excel writable session incident: {error}"
            )),
        }
    }

    fn handle_pre_digest_mismatch(
        &self,
        call: &ExcelT22CallContext,
        token: &str,
        session: &SessionRecord,
        pre_file_digest: &ContentDigest,
    ) -> ExcelT22Error {
        let rollback_result =
            lock_mutex(&self.helper, "Excel helper port").and_then(|mut helper| helper.rollback());
        let rollback_error = match rollback_result {
            Ok(()) => match hash_existing_workbook(&session.workbook_path) {
                Ok(digest) if digest == *pre_file_digest => None,
                Ok(_) => Some(verify_failed(
                    "helper rollback did not restore the L1 pre-file digest",
                )),
                Err(error) => Some(error),
            },
            Err(error) => Some(error),
        };
        rollback_error.map_or_else(
            || {
                let registry_result =
                    lock_mutex(&self.sessions, "Excel writable session registry").and_then(
                        |mut sessions| sessions.finish_save_rolled_back(call, token),
                    );
                match registry_result {
                    Ok(()) => verify_failed(
                        "helper receipt pre-file digest differed from the L1 anchor; rollback restored the file",
                    ),
                    Err(error) => fatal(format!(
                        "helper receipt pre-file digest rollback succeeded but session evidence update failed: {error}"
                    )),
                }
            },
            |error| {
                self.finish_failed_save(
                    call,
                    token,
                    fatal(format!(
                        "helper receipt pre-file digest differed from the L1 anchor; rollback/reverify failed: {error}"
                    )),
                )
            },
        )
    }
}

fn parse_write_input(arguments: &Map<String, Value>) -> Result<ParsedWriteInput, ExcelT22Error> {
    reject_unknown_fields(
        arguments,
        &["session_id", "range", "scalar"],
        TOOL_RANGE_WRITE_AND_SAVE,
    )?;
    let token = required_string(
        arguments,
        "session_id",
        TOOL_RANGE_WRITE_AND_SAVE,
        MAX_SESSION_TOKEN_BYTES,
    )?
    .to_owned();
    validate_session_token(&token)?;
    let selector = arguments
        .get("range")
        .ok_or_else(|| invalid_arguments("range is required"))
        .and_then(parse_selector)?;
    let scalar = arguments
        .get("scalar")
        .ok_or_else(|| invalid_arguments("scalar is required"))
        .and_then(parse_scalar)?;
    enforce_payload_bound(arguments)?;
    Ok(ParsedWriteInput {
        token,
        selector,
        scalar,
    })
}

fn build_open_projection(
    validated: &ValidatedWorkbookFile,
    registered: &RegisteredOpen,
    post_fingerprint: &Fingerprint,
) -> Result<ExcelT22ToolResult, ExcelT22Error> {
    let expires_at_utc = format_unix_ms_utc(registered.expires_at_unix_ms)?;
    let identity_value = validated
        .canonical_path
        .to_str()
        .ok_or_else(|| invalid_arguments("workbook_path must remain UTF-8"))?
        .to_owned();
    let data = json!({
        "session_id": registered.token,
        "expires_at_utc": expires_at_utc,
        "workbook": {
            "identity_kind": "full_path",
            "identity_value": identity_value,
            "read_only": false,
        },
        "session_opened": true,
        "fingerprint_scope": "workbook_file",
        "fingerprint": post_fingerprint.as_str(),
        "previous_fingerprint": validated.fingerprint.as_str(),
    });
    Ok(ExcelT22ToolResult::new(data, true))
}

fn build_save_projection(
    receipt: &ExcelT22SaveReceipt,
    binding: &super::receipt::ValidatedReceiptBinding,
) -> Value {
    json!({
        "receipt_id": receipt.receipt_id.clone(),
        "resolved_range": receipt.resolved_range.clone(),
        "scalar_kind": receipt.scalar_kind.clone(),
        "scalar_readback_verified": true,
        "pre_file_sha256": receipt.pre_file_sha256.clone(),
        "post_file_sha256": receipt.post_file_sha256.clone(),
        "shadow_file_sha256": receipt.shadow_file_sha256.clone(),
        "value2_sha256": receipt.value2_sha256.clone(),
        "formula_sha256": receipt.formula_sha256.clone(),
        "saved_at_utc": receipt.saved_at_utc,
        "fingerprint_scope": "workbook",
        "fingerprint": binding.workbook_fingerprint_after.as_str(),
        "previous_fingerprint": binding.workbook_fingerprint_before.as_str(),
    })
}

fn enforce_payload_bound(arguments: &Map<String, Value>) -> Result<(), ExcelT22Error> {
    let bytes = serde_json::to_vec(&Value::Object(arguments.clone())).map_err(|error| {
        fatal(format!(
            "Excel scalar-save payload serialization failed: {error}"
        ))
    })?;
    if bytes.len() > MAX_RANGE_PAYLOAD_BYTES {
        return Err(invalid_arguments(format!(
            "Excel scalar-save payload is {} bytes; maximum is {MAX_RANGE_PAYLOAD_BYTES}",
            bytes.len()
        )));
    }
    Ok(())
}

fn enforce_result_payload_bound(data: &Value) -> Result<(), ExcelT22Error> {
    let bytes = serde_json::to_vec(data).map_err(|error| {
        fatal(format!(
            "Excel save projection serialization failed: {error}"
        ))
    })?;
    if bytes.len() > MAX_RANGE_PAYLOAD_BYTES {
        return Err(verify_failed(format!(
            "Excel save projection is {} bytes; maximum is {MAX_RANGE_PAYLOAD_BYTES}",
            bytes.len()
        )));
    }
    Ok(())
}

fn combine_cleanup_error(
    primary: ExcelT22Error,
    cleanup: Result<(), ExcelT22Error>,
) -> ExcelT22Error {
    match cleanup {
        Ok(()) => primary,
        Err(cleanup) => fatal(format!("{primary}; helper cleanup failed: {cleanup}")),
    }
}

fn lock_mutex<'a, T>(
    mutex: &'a Mutex<T>,
    context: &str,
) -> Result<MutexGuard<'a, T>, ExcelT22Error> {
    mutex
        .lock()
        .map_err(|_| ExcelT22Error::new(ErrorCode::Fatal, format!("{context} mutex is poisoned")))
}
