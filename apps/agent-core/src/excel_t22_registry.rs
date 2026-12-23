//! Bounded in-memory registry for one Excel T2.2 writable session.
//!
//! Boundaries: no helper IPC, filesystem I/O, Excel/COM, or model-visible Tool registration.
//! The registry holds opaque session tokens and private identities only in memory.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use assistant_protocol::ErrorCode;
use assistant_storage::Clock;
use assistant_undo::ContentDigest;

use super::model::{
    ExcelT22CallContext, ExcelT22Error, ExcelT22OpenResult, ExcelT22ProcessIdentity,
    MAX_SESSION_TTL_MS, fatal, invalid_arguments, target_not_found, validate_session_token,
    verify_failed,
};
use super::receipt::ExcelT22SaveReceipt;

static NEXT_REGISTRY_ID: AtomicU64 = AtomicU64::new(1);
const MAX_ISSUED_TOKENS: usize = 4096;

/// Explicit CSPRNG token source injected into the writable registry.
pub trait ExcelT22TokenSource: Send + Sync {
    /// Generates one opaque 32..=128 byte ASCII token.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the OS random source or token formatting fails.
    fn next_token(&self) -> Result<String, ExcelT22Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    Writing,
    Saved,
    Incident,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GateState {
    Running,
    Closing,
    Blocked,
}

#[derive(Debug, Clone)]
pub struct SessionRecord {
    pub token: String,
    pub tool_bus_session_id: String,
    pub task_id: String,
    pub helper_identity: ExcelT22ProcessIdentity,
    pub excel_identity: ExcelT22ProcessIdentity,
    pub workbook_path: PathBuf,
    pub pre_file_digest: ContentDigest,
    pub expires_at_unix_ms: i64,
    pub phase: SessionPhase,
    pub save_attempted: bool,
    pub rollback_completed: bool,
    pub in_flight: bool,
    pub receipt: Option<ExcelT22SaveReceipt>,
    pub post_file_digest: Option<ContentDigest>,
}

impl SessionRecord {
    fn validate_private_identities(&self) -> Result<(), ExcelT22Error> {
        if self.helper_identity == self.excel_identity
            || self.helper_identity.executable_path().is_empty()
            || self.excel_identity.executable_path().is_empty()
        {
            return Err(verify_failed(
                "Excel writable session private helper/Excel identity binding is invalid",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct ClosingRecord {
    ticket_id: u64,
    session: Option<SessionRecord>,
}

#[derive(Debug)]
pub struct RegisteredOpen {
    pub token: String,
    pub expires_at_unix_ms: i64,
}

pub struct SessionRegistry {
    registry_id: u64,
    clock: Arc<dyn Clock>,
    token_source: Arc<dyn ExcelT22TokenSource>,
    gate: GateState,
    active: Option<SessionRecord>,
    closing: Option<ClosingRecord>,
    retained_incident: Option<SessionRecord>,
    next_ticket_id: u64,
    seen_tokens: BTreeSet<String>,
}

impl SessionRegistry {
    pub fn new(clock: Arc<dyn Clock>, token_source: Arc<dyn ExcelT22TokenSource>) -> Self {
        Self {
            registry_id: NEXT_REGISTRY_ID.fetch_add(1, Ordering::Relaxed),
            clock,
            token_source,
            gate: GateState::Running,
            active: None,
            closing: None,
            retained_incident: None,
            next_ticket_id: 0,
            seen_tokens: BTreeSet::new(),
        }
    }

    pub const fn registry_id(&self) -> u64 {
        self.registry_id
    }

    pub fn ensure_running(&self) -> Result<(), ExcelT22Error> {
        match self.gate {
            GateState::Running => Ok(()),
            GateState::Closing => Err(fatal(
                "Excel writable task-end cleanup is already in progress",
            )),
            GateState::Blocked => Err(fatal(
                "Excel writable gate is blocked by an unresolved cleanup incident",
            )),
        }
    }

    pub fn ensure_can_open(&self) -> Result<(), ExcelT22Error> {
        self.ensure_running()?;
        if self.active.is_some() || self.closing.is_some() || self.retained_incident.is_some() {
            return Err(ExcelT22Error::new(
                ErrorCode::TargetUnresponsive,
                "this Host already owns an active or unresolved Excel writable session",
            ));
        }
        Ok(())
    }

    pub fn claim_fresh_token(&mut self) -> Result<String, ExcelT22Error> {
        let token = self.token_source.next_token()?;
        validate_session_token(&token)?;
        if self.seen_tokens.contains(&token) {
            return Err(fatal(
                "Excel writable token source reused a previously issued token",
            ));
        }
        if self.seen_tokens.len() >= MAX_ISSUED_TOKENS {
            return Err(fatal(
                "Excel writable issued-token history reached its capacity; restart the Host",
            ));
        }
        self.seen_tokens.insert(token.clone());
        Ok(token)
    }

    pub fn register_open(
        &mut self,
        call: &ExcelT22CallContext,
        token: String,
        workbook_path: PathBuf,
        pre_file_digest: ContentDigest,
        opened: &ExcelT22OpenResult,
    ) -> Result<RegisteredOpen, ExcelT22Error> {
        self.ensure_can_open()?;
        let now = self.clock.now_unix_ms();
        if call
            .task_expires_at_unix_ms()
            .is_some_and(|expiry| expiry <= now)
        {
            return Err(invalid_arguments(
                "Excel writable session cannot open after the task expiry",
            ));
        }
        let mut expires_at_unix_ms = now
            .checked_add(MAX_SESSION_TTL_MS)
            .ok_or_else(|| fatal("Excel writable session expiry overflowed"))?;
        if let Some(task_expiry) = call.task_expires_at_unix_ms() {
            expires_at_unix_ms = expires_at_unix_ms.min(task_expiry);
        }
        if expires_at_unix_ms <= now {
            return Err(invalid_arguments(
                "Excel writable session expiry must be in the future",
            ));
        }
        validate_session_token(&token)?;
        self.active = Some(SessionRecord {
            token: token.clone(),
            tool_bus_session_id: call.tool_bus_session_id().to_owned(),
            task_id: call.task_id().to_owned(),
            helper_identity: opened.helper_identity().clone(),
            excel_identity: opened.excel_identity().clone(),
            workbook_path,
            pre_file_digest,
            expires_at_unix_ms,
            phase: SessionPhase::Writing,
            save_attempted: false,
            rollback_completed: false,
            in_flight: false,
            receipt: None,
            post_file_digest: None,
        });
        Ok(RegisteredOpen {
            token,
            expires_at_unix_ms,
        })
    }

    pub fn abort_open(
        &mut self,
        call: &ExcelT22CallContext,
        token: &str,
    ) -> Result<(), ExcelT22Error> {
        let matches = self.active.as_ref().is_some_and(|record| {
            record.token == token
                && record.task_id == call.task_id()
                && record.tool_bus_session_id == call.tool_bus_session_id()
        });
        if !matches {
            return Err(fatal(
                "Excel writable open session disappeared before abort cleanup",
            ));
        }
        self.active = None;
        Ok(())
    }

    pub fn lookup_for_write(
        &self,
        call: &ExcelT22CallContext,
        token: &str,
    ) -> Result<SessionRecord, ExcelT22Error> {
        self.ensure_running()?;
        validate_session_token(token)?;
        let record = self
            .active
            .as_ref()
            .ok_or_else(|| invalid_arguments("Excel writable session is unknown or expired"))?;
        if record.token != token {
            return Err(invalid_arguments(
                "Excel writable session is unknown or expired",
            ));
        }
        if record.tool_bus_session_id != call.tool_bus_session_id()
            || record.task_id != call.task_id()
        {
            return Err(invalid_arguments(
                "Excel writable session is not valid for this task and ToolBus session",
            ));
        }
        if record.expires_at_unix_ms <= self.clock.now_unix_ms() {
            return Err(invalid_arguments("Excel writable session has expired"));
        }
        if record.phase != SessionPhase::Writing {
            return Err(verify_failed(
                "Excel writable session is not accepting a new scalar-save request",
            ));
        }
        if record.in_flight {
            return Err(ExcelT22Error::new(
                ErrorCode::TargetUnresponsive,
                "Excel writable session already has one in-flight request",
            ));
        }
        record.validate_private_identities()?;
        Ok(record.clone())
    }

    pub fn begin_save_attempt(
        &mut self,
        call: &ExcelT22CallContext,
        token: &str,
    ) -> Result<(), ExcelT22Error> {
        self.lookup_for_write(call, token)?;
        let record = self
            .active
            .as_mut()
            .ok_or_else(|| fatal("Excel writable session vanished before save"))?;
        record.save_attempted = true;
        record.in_flight = true;
        Ok(())
    }

    pub fn finish_save_success(
        &mut self,
        call: &ExcelT22CallContext,
        token: &str,
        receipt: ExcelT22SaveReceipt,
        post_file_digest: ContentDigest,
    ) -> Result<(), ExcelT22Error> {
        let record = self.matching_active_mut(call, token)?;
        if !record.in_flight {
            return Err(fatal(
                "Excel writable session had no in-flight save to complete",
            ));
        }
        record.in_flight = false;
        record.save_attempted = true;
        record.phase = SessionPhase::Saved;
        record.receipt = Some(receipt);
        record.post_file_digest = Some(post_file_digest);
        Ok(())
    }

    pub fn finish_save_failure(
        &mut self,
        call: &ExcelT22CallContext,
        token: &str,
    ) -> Result<(), ExcelT22Error> {
        let record = self.matching_active_mut(call, token)?;
        record.in_flight = false;
        record.phase = SessionPhase::Incident;
        Ok(())
    }

    pub fn finish_save_rolled_back(
        &mut self,
        call: &ExcelT22CallContext,
        token: &str,
    ) -> Result<(), ExcelT22Error> {
        let record = self.matching_active_mut(call, token)?;
        record.in_flight = false;
        record.save_attempted = true;
        record.rollback_completed = true;
        record.phase = SessionPhase::Incident;
        Ok(())
    }

    pub fn validate_closing_ticket(&self, ticket_id: u64) -> Result<(), ExcelT22Error> {
        let closing = self
            .closing
            .as_ref()
            .ok_or_else(|| fatal("Excel writable task-end ticket is no longer active"))?;
        if self.gate != GateState::Closing || closing.ticket_id != ticket_id {
            return Err(fatal(
                "Excel writable task-end ticket does not match the active closing state",
            ));
        }
        Ok(())
    }

    fn matching_active_mut(
        &mut self,
        call: &ExcelT22CallContext,
        token: &str,
    ) -> Result<&mut SessionRecord, ExcelT22Error> {
        let record = self
            .active
            .as_mut()
            .ok_or_else(|| invalid_arguments("Excel writable session is unknown or expired"))?;
        if record.token != token
            || record.tool_bus_session_id != call.tool_bus_session_id()
            || record.task_id != call.task_id()
        {
            return Err(invalid_arguments(
                "Excel writable session binding does not match",
            ));
        }
        Ok(record)
    }

    pub fn validate_task_end_call(&self, call: &ExcelT22CallContext) -> Result<(), ExcelT22Error> {
        self.ensure_running()?;
        if let Some(record) = &self.active
            && (record.task_id != call.task_id()
                || record.tool_bus_session_id != call.tool_bus_session_id())
        {
            return Err(target_not_found(
                "active Excel writable session belongs to a different task",
            ));
        }
        Ok(())
    }

    pub fn begin_task_end(
        &mut self,
        call: &ExcelT22CallContext,
    ) -> Result<(u64, Option<SessionRecord>), ExcelT22Error> {
        self.validate_task_end_call(call)?;
        if self.closing.is_some() {
            return Err(fatal("Excel writable task-end is already in progress"));
        }
        let ticket_id = self
            .next_ticket_id
            .checked_add(1)
            .ok_or_else(|| fatal("Excel writable task-end ticket overflowed"))?;
        self.next_ticket_id = ticket_id;
        let session = self.active.take();
        self.closing = Some(ClosingRecord {
            ticket_id,
            session: session.clone(),
        });
        self.gate = GateState::Closing;
        Ok((ticket_id, session))
    }

    pub fn finish_clean(&mut self, ticket_id: u64) -> Result<(), ExcelT22Error> {
        let closing = self
            .closing
            .as_ref()
            .ok_or_else(|| fatal("Excel writable task-end ticket is no longer active"))?;
        if self.gate != GateState::Closing || closing.ticket_id != ticket_id {
            return Err(fatal(
                "Excel writable task-end ticket does not match the active closing state",
            ));
        }
        self.closing = None;
        self.gate = GateState::Running;
        Ok(())
    }

    pub fn finish_unclean(&mut self, ticket_id: u64) -> Result<(), ExcelT22Error> {
        let closing = self
            .closing
            .take()
            .ok_or_else(|| fatal("Excel writable task-end ticket is no longer active"))?;
        if self.gate != GateState::Closing || closing.ticket_id != ticket_id {
            self.closing = Some(closing);
            return Err(fatal(
                "Excel writable task-end ticket does not match the active closing state",
            ));
        }
        if closing.session.is_some() {
            self.retained_incident = closing.session;
        }
        self.gate = GateState::Blocked;
        Ok(())
    }

    #[cfg(test)]
    pub fn active_count(&self) -> usize {
        usize::from(self.active.is_some())
    }

    #[cfg(test)]
    pub fn is_gate_running(&self) -> bool {
        self.gate == GateState::Running
    }
}
