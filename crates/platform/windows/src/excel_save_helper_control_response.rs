//! Accepted response plan and payload rendering for the private Excel save-helper control loop.
//!
//! Responsibilities:
//! - expose correlated operation/phase/control-closed status for one accepted request;
//! - include owned Excel identity only for `open_writable`;
//! - include the single validated scalar-save receipt only for successful `execute_scalar_save`.
//!
//! Boundaries:
//! - no transport I/O, journal writes, or receipt validation;
//! - no `serde_json` type names or public API expansion beyond `assistant-ipc`;
//! - no extra request payload fields in the response plan.

use assistant_ipc::{IpcError, LocalControlPayload};

use super::{ControlEnvelope, ControlSession, ExcelIdentity, MessageKind, ValidatedSaveReceipt};
use super::{ValidatedNamedScope, ValidatedSaveRange, ValidatedWorksheet};

/// Borrowed fields rendered into one accepted helper response.
#[derive(Debug, Clone, Copy)]
pub struct AcceptedControlResponse<'a> {
    pub operation: &'static str,
    pub phase: &'static str,
    pub control_closed: bool,
    pub excel_identity: Option<&'a ExcelIdentity>,
    pub save_receipt: Option<&'a ValidatedSaveReceipt>,
}

/// Builds the accepted-response plan without serializing or mutating session state.
pub fn accepted_response<'a>(
    control: &'a ControlSession,
    envelope: &ControlEnvelope,
) -> AcceptedControlResponse<'a> {
    let control_closed = control.is_control_closed();
    AcceptedControlResponse {
        operation: if control_closed {
            "control_closed"
        } else {
            "accepted"
        },
        phase: control.phase_name(),
        control_closed,
        excel_identity: control.accepted_excel_identity(envelope),
        save_receipt: (envelope.message_kind == MessageKind::ExecuteScalarSave)
            .then_some(control.last_save_receipt.as_ref())
            .flatten(),
    }
}

/// Renders one accepted-response plan into the validated local-control payload shape.
///
/// The input plan borrows at most one validated receipt; this function never
/// parses or revalidates receipt JSON. It is pure and idempotent with respect
/// to the supplied plan.
///
/// # Errors
/// Returns [`IpcError`] when the borrowed request payload cannot serve as the
/// structural template or when the rendered object exceeds the IPC payload
/// bound.
pub fn accepted_response_payload(
    request_payload: &LocalControlPayload,
    accepted: AcceptedControlResponse<'_>,
) -> Result<LocalControlPayload, IpcError> {
    let mut response_value = empty_control_payload(request_payload)?.as_value().clone();
    let fields = response_value
        .as_object_mut()
        .ok_or_else(|| template_error("accepted control response template is not an object"))?;
    fields.insert("operation".to_owned(), accepted.operation.into());
    fields.insert("phase".to_owned(), accepted.phase.into());
    fields.insert("control_closed".to_owned(), accepted.control_closed.into());
    if let Some(excel_identity) = accepted.excel_identity {
        let identity = build_excel_identity_payload(request_payload, excel_identity)?;
        fields.insert("excel_identity".to_owned(), identity.as_value().clone());
    }
    if let Some(save_receipt) = accepted.save_receipt {
        let receipt = build_save_receipt_payload(request_payload, save_receipt)?;
        fields.insert("save_receipt".to_owned(), receipt.as_value().clone());
    }
    LocalControlPayload::new(response_value)
}

fn empty_control_payload(
    request_payload: &LocalControlPayload,
) -> Result<LocalControlPayload, IpcError> {
    let mut value = request_payload.as_value().clone();
    value
        .as_object_mut()
        .ok_or_else(|| template_error("request control payload template is not an object"))?
        .clear();
    LocalControlPayload::new(value)
}

fn build_excel_identity_payload(
    request_payload: &LocalControlPayload,
    excel_identity: &ExcelIdentity,
) -> Result<LocalControlPayload, IpcError> {
    let mut value = empty_control_payload(request_payload)?.as_value().clone();
    let fields = value
        .as_object_mut()
        .ok_or_else(|| template_error("excel identity template is not an object"))?;
    fields.insert(
        "process_id".to_owned(),
        u64::from(excel_identity.process_id).into(),
    );
    fields.insert(
        "start_time_100ns".to_owned(),
        excel_identity.start_time_100ns.into(),
    );
    fields.insert(
        "executable_path".to_owned(),
        excel_identity.executable_path.clone().into(),
    );
    LocalControlPayload::new(value)
}

fn build_save_receipt_payload(
    request_payload: &LocalControlPayload,
    receipt: &ValidatedSaveReceipt,
) -> Result<LocalControlPayload, IpcError> {
    let mut value = empty_control_payload(request_payload)?.as_value().clone();
    let fields = value
        .as_object_mut()
        .ok_or_else(|| template_error("save receipt template is not an object"))?;
    for (field, field_value) in [
        ("receipt_id", receipt.receipt_id()),
        ("workbook_path", receipt.workbook_path()),
        ("scalar_kind", receipt.scalar_kind()),
        (
            "workbook_fingerprint_before",
            receipt.workbook_fingerprint_before(),
        ),
        (
            "workbook_fingerprint_after",
            receipt.workbook_fingerprint_after(),
        ),
        ("pre_file_sha256", receipt.pre_file_sha256()),
        ("post_file_sha256", receipt.post_file_sha256()),
        ("shadow_id", receipt.shadow_id()),
        ("shadow_file_sha256", receipt.shadow_file_sha256()),
        ("value2_sha256", receipt.value2_sha256()),
        ("formula_sha256", receipt.formula_sha256()),
    ] {
        fields.insert(field.to_owned(), field_value.to_owned().into());
    }
    fields.insert(
        "scalar_readback_verified".to_owned(),
        receipt.scalar_readback_verified().into(),
    );
    fields.insert("saved_at_utc".to_owned(), receipt.saved_at_utc().into());
    let range = build_save_range_payload(request_payload, receipt.resolved_range())?;
    fields.insert("resolved_range".to_owned(), range.as_value().clone());
    LocalControlPayload::new(value)
}

fn build_save_range_payload(
    request_payload: &LocalControlPayload,
    range: &ValidatedSaveRange,
) -> Result<LocalControlPayload, IpcError> {
    let mut value = empty_control_payload(request_payload)?.as_value().clone();
    let fields = value
        .as_object_mut()
        .ok_or_else(|| template_error("save range template is not an object"))?;
    match range {
        ValidatedSaveRange::A1 {
            worksheet,
            a1_address,
            rows,
            columns,
            cell_count,
        } => {
            fields.insert("kind".to_owned(), "a1".into());
            let worksheet = build_worksheet_payload(request_payload, worksheet)?;
            fields.insert("worksheet".to_owned(), worksheet.as_value().clone());
            fields.insert("a1_address".to_owned(), a1_address.clone().into());
            fields.insert("rows".to_owned(), u64::from(*rows).into());
            fields.insert("columns".to_owned(), u64::from(*columns).into());
            fields.insert("cell_count".to_owned(), u64::from(*cell_count).into());
        }
        ValidatedSaveRange::NamedRange {
            name,
            scope,
            a1_address,
            rows,
            columns,
            cell_count,
        } => {
            fields.insert("kind".to_owned(), "named_range".into());
            fields.insert("name".to_owned(), name.clone().into());
            let scope = build_scope_payload(request_payload, scope)?;
            fields.insert("scope".to_owned(), scope.as_value().clone());
            fields.insert("a1_address".to_owned(), a1_address.clone().into());
            fields.insert("rows".to_owned(), u64::from(*rows).into());
            fields.insert("columns".to_owned(), u64::from(*columns).into());
            fields.insert("cell_count".to_owned(), u64::from(*cell_count).into());
        }
    }
    LocalControlPayload::new(value)
}

fn build_worksheet_payload(
    request_payload: &LocalControlPayload,
    worksheet: &ValidatedWorksheet,
) -> Result<LocalControlPayload, IpcError> {
    let mut value = empty_control_payload(request_payload)?.as_value().clone();
    let fields = value
        .as_object_mut()
        .ok_or_else(|| template_error("worksheet template is not an object"))?;
    match worksheet {
        ValidatedWorksheet::Name(name) => {
            fields.insert("kind".to_owned(), "name".into());
            fields.insert("value".to_owned(), name.clone().into());
        }
        ValidatedWorksheet::Ordinal(ordinal) => {
            fields.insert("kind".to_owned(), "ordinal".into());
            fields.insert("value".to_owned(), u64::from(*ordinal).into());
        }
    }
    LocalControlPayload::new(value)
}

fn build_scope_payload(
    request_payload: &LocalControlPayload,
    scope: &ValidatedNamedScope,
) -> Result<LocalControlPayload, IpcError> {
    let mut value = empty_control_payload(request_payload)?.as_value().clone();
    let fields = value
        .as_object_mut()
        .ok_or_else(|| template_error("scope template is not an object"))?;
    match scope {
        ValidatedNamedScope::Workbook => {
            fields.insert("kind".to_owned(), "workbook".into());
        }
        ValidatedNamedScope::Worksheet(sheet) => {
            fields.insert("kind".to_owned(), "worksheet".into());
            fields.insert("value".to_owned(), sheet.clone().into());
        }
    }
    LocalControlPayload::new(value)
}

fn template_error(message: &'static str) -> IpcError {
    IpcError::Serialization {
        message: message.to_owned(),
    }
}
