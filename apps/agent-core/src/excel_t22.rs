//! Production-private Excel T2.2 writable session workflow.
//!
//! Responsibilities:
//! - validate exact `open_writable` and `write_and_save` model inputs;
//! - own the bounded in-memory writable session registry and opaque token lifecycle;
//! - bind helper save receipts to Runtime L1 anchors and private file digests;
//! - enforce the two-phase task-end helper disposition and recovery-clean release gate.
//!
//! Boundaries:
//! - this module is doc-hidden production-private surface, not registered in `ToolBus`;
//! - it does not write `tools.json`, alter production assembly, or launch Excel/COM;
//! - concrete Windows helper/process code is injected through [`ExcelT22HelperPort`];
//! - the module never exposes helper identity, Excel identity, shadow id, or PID in tool output.
//!
//! Invariants:
//! 1. at most one active writable session exists in one handler instance;
//! 2. an opaque token is bound to task, ToolBus session, workbook path, and both identities;
//! 3. `write_and_save` requires exactly one matching unconsumed Runtime L1 anchor before helper IPC;
//! 4. a Runtime L1 anchor is released only after helper disposition and recovery are both clean;
//! 5. every failure is explicit and uses an existing protocol [`assistant_protocol::ErrorCode`].
//!
//! Related documents: ADR-0121, `docs/spec/excel-t22-production-tool-host-client.md`,
//! TASK-476.

#[path = "excel_t22_anchor.rs"]
mod anchor;
#[path = "excel_t22_files.rs"]
mod files;
#[path = "excel_t22_handlers.rs"]
mod handlers;
#[path = "excel_t22_model.rs"]
mod model;
#[path = "excel_t22_receipt.rs"]
mod receipt;
#[path = "excel_t22_registry.rs"]
mod registry;
#[path = "excel_t22_task_end.rs"]
mod task_end;

pub use anchor::{ExcelT22AnchorCapture, ExcelT22AnchorHandle};
pub use handlers::{ExcelT22HelperPort, ExcelT22WritableHandlers};
pub use model::{
    ExcelT22CallContext, ExcelT22Error, ExcelT22HelperPhase, ExcelT22NamedRangeScope,
    ExcelT22OpenResult, ExcelT22ProcessIdentity, ExcelT22Scalar, ExcelT22Selector,
    ExcelT22ToolResult, ExcelT22WorksheetSelector, MAX_EXCEL_COLUMN, MAX_EXCEL_ROW,
    MAX_RANGE_CELLS, MAX_RANGE_PAYLOAD_BYTES, MAX_SESSION_TTL_MS, MAX_WORKBOOK_BYTES,
    TOOL_RANGE_WRITE_AND_SAVE, TOOL_WORKBOOK_OPEN_WRITABLE,
};
pub use receipt::ExcelT22SaveReceipt;
pub use registry::ExcelT22TokenSource;
pub use task_end::{ExcelT22TaskDisposition, ExcelT22TaskEndTicket};

#[cfg(test)]
#[path = "excel_t22_tests.rs"]
mod tests;
