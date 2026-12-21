//! Phase-journal validation for the human-present Excel save-helper acceptance harness.
//!
//! Responsibilities:
//! - parse each helper journal through the existing `assistant-ipc` JSON contract;
//! - bind phase, request id, helper identity, Excel identity, workbook path, and timestamps;
//! - require the saved journal receipt to equal the accepted save response exactly.
//!
//! Boundaries:
//! - test support only; never writes or modifies journal files;
//! - no dependency or production API change; all parsing uses existing IPC types.

use assistant_ipc::{LocalControlResponse, WireMessage};
use assistant_platform_api::PlatformResult;

use crate::helper_process::{ProcessIdentity, acceptance_error, validate_excel_executable_path};
use crate::ipc::{SESSION_ID, TASK_ID};

const JOURNAL_FIELDS: [&str; 11] = [
    "schema_version",
    "request_id",
    "task_id",
    "session_id",
    "helper_identity",
    "excel_identity",
    "workbook_path",
    "phase",
    "created_at_utc",
    "deadline_utc",
    "result_summary",
];

/// Expected identities and accepted save response for one real helper round.
pub struct JournalExpectation<'a> {
    pub helper_identity: &'a ProcessIdentity,
    pub pipe_name: &'a str,
    pub excel_identity: &'a ProcessIdentity,
    pub workbook_text: &'a str,
    pub save_response: &'a LocalControlResponse,
}

/// Parse and fully validate one phase journal against the round that produced it.
pub fn validate_journal_document(
    content: &str,
    expected: &JournalExpectation<'_>,
) -> PlatformResult<String> {
    let response = parse_journal_document(content)?;
    let fields = response
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("acceptance journal is not a JSON object"))?;
    let phase = fields
        .get("phase")
        .ok_or_else(|| acceptance_error("acceptance journal omitted its phase"))?
        .as_str()
        .ok_or_else(|| acceptance_error("acceptance journal phase is not a string"))?;
    let expected_request_id = match phase {
        "starting" | "open" => "start-session",
        "writing" => "open-writable",
        "saved" => "execute-scalar-save",
        "closing" => "rollback",
        "terminal" => "shutdown",
        _ => {
            return Err(acceptance_error(format!(
                "acceptance journal contains unknown phase {phase}"
            )));
        }
    };
    let extra_field = match phase {
        "saved" => Some("save_receipt"),
        "closing" | "terminal" => Some("shadow_disposition"),
        _ => None,
    };
    if fields.len() != JOURNAL_FIELDS.len() + usize::from(extra_field.is_some())
        || !JOURNAL_FIELDS
            .iter()
            .all(|field| fields.contains_key(*field))
        || extra_field.is_some_and(|field| !fields.contains_key(field))
    {
        return Err(acceptance_error(format!(
            "acceptance journal fields drifted for phase {phase}"
        )));
    }
    validate_journal_header(&response, phase, expected_request_id, expected)?;
    validate_journal_identities(&response, phase, expected)?;
    if phase == "saved" {
        if !journal_save_receipt_matches(&response, expected.save_response)? {
            return Err(acceptance_error(
                "saved journal receipt differs from the accepted save response",
            ));
        }
    } else if fields.contains_key("save_receipt") {
        return Err(acceptance_error(format!(
            "non-saved journal phase {phase} unexpectedly carries save_receipt"
        )));
    }
    if matches!(phase, "closing" | "terminal")
        && journal_string(&response, "shadow_disposition")? != "rolled_back"
    {
        return Err(acceptance_error(format!(
            "acceptance journal shadow_disposition drifted for phase {phase}"
        )));
    }
    Ok(phase.to_owned())
}

fn journal_u64(response: &LocalControlResponse, field: &str) -> PlatformResult<u64> {
    let fields = response
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("acceptance journal is not a JSON object"))?;
    let value = fields
        .get(field)
        .ok_or_else(|| acceptance_error(format!("acceptance journal omitted {field}")))?;
    value
        .as_u64()
        .ok_or_else(|| acceptance_error(format!("acceptance journal {field} is not unsigned")))
}

fn journal_string<'a>(response: &'a LocalControlResponse, field: &str) -> PlatformResult<&'a str> {
    let fields = response
        .payload
        .as_value()
        .as_object()
        .ok_or_else(|| acceptance_error("acceptance journal is not a JSON object"))?;
    let value = fields
        .get(field)
        .ok_or_else(|| acceptance_error(format!("acceptance journal omitted {field}")))?;
    value
        .as_str()
        .ok_or_else(|| acceptance_error(format!("acceptance journal {field} is not a string")))
}

fn validate_journal_header(
    response: &LocalControlResponse,
    phase: &str,
    expected_request_id: &str,
    expected: &JournalExpectation<'_>,
) -> PlatformResult<()> {
    if journal_u64(response, "schema_version")? != 2
        || journal_u64(response, "task_id")? != TASK_ID
        || journal_u64(response, "session_id")? != SESSION_ID
        || journal_string(response, "request_id")? != expected_request_id
        || journal_string(response, "workbook_path")? != expected.workbook_text
        || journal_string(response, "result_summary")? != "accepted"
    {
        return Err(acceptance_error(format!(
            "acceptance journal binding drifted for phase {phase}"
        )));
    }
    let created_at_utc = journal_u64(response, "created_at_utc")?;
    let deadline_utc = journal_u64(response, "deadline_utc")?;
    if created_at_utc == 0 || deadline_utc <= created_at_utc {
        return Err(acceptance_error(format!(
            "acceptance journal timestamps are invalid for phase {phase}"
        )));
    }
    Ok(())
}

fn parse_journal_document(content: &str) -> PlatformResult<LocalControlResponse> {
    if content.is_empty() {
        return Err(acceptance_error("acceptance journal is empty"));
    }
    let wire_json = format!(
        r#"{{"LocalControlResponse":{{"channel":"excel_save_helper_v1","request_id":"journal-check","payload":{content}}}}}"#
    );
    let message = WireMessage::from_json(wire_json.as_bytes())
        .map_err(|error| acceptance_error(format!("parse acceptance journal: {error}")))?;
    let WireMessage::LocalControlResponse(response) = message else {
        return Err(acceptance_error(
            "acceptance journal parser did not produce a control payload",
        ));
    };
    Ok(response)
}

struct JournalHelperIdentity {
    identity: ProcessIdentity,
    pipe_nonce: String,
}

fn validate_journal_identities(
    response: &LocalControlResponse,
    phase: &str,
    expected: &JournalExpectation<'_>,
) -> PlatformResult<()> {
    let helper = parse_journal_helper_identity(response)?;
    if helper.identity != *expected.helper_identity || helper.pipe_nonce != expected.pipe_name {
        return Err(acceptance_error(format!(
            "acceptance journal helper identity drifted for phase {phase}"
        )));
    }
    let excel = parse_journal_excel_identity(response)?;
    let should_have_excel = !matches!(phase, "starting" | "open");
    if should_have_excel {
        if excel.as_ref() != Some(expected.excel_identity) {
            return Err(acceptance_error(format!(
                "acceptance journal Excel identity drifted for phase {phase}"
            )));
        }
    } else if excel.is_some() {
        return Err(acceptance_error(format!(
            "acceptance journal phase {phase} unexpectedly carries Excel identity"
        )));
    }
    Ok(())
}

fn parse_journal_helper_identity(
    response: &LocalControlResponse,
) -> PlatformResult<JournalHelperIdentity> {
    let identity = response
        .payload
        .as_value()
        .as_object()
        .and_then(|fields| fields.get("helper_identity"))
        .and_then(|value| value.as_object())
        .ok_or_else(|| acceptance_error("acceptance journal omitted helper_identity"))?;
    if identity.len() != 4 {
        return Err(acceptance_error(
            "acceptance journal helper_identity fields drifted",
        ));
    }
    let process_value = identity
        .get("process_id")
        .ok_or_else(|| acceptance_error("acceptance journal helper process_id is missing"))?;
    let process_u64 = process_value
        .as_u64()
        .ok_or_else(|| acceptance_error("acceptance journal helper process_id is not unsigned"))?;
    let process_id = u32::try_from(process_u64)
        .ok()
        .filter(|value| *value != 0)
        .ok_or_else(|| acceptance_error("acceptance journal helper process_id is invalid"))?;
    let start_value = identity
        .get("start_time_100ns")
        .ok_or_else(|| acceptance_error("acceptance journal helper start time is missing"))?;
    let start_time_100ns = start_value
        .as_u64()
        .filter(|value| *value != 0)
        .ok_or_else(|| acceptance_error("acceptance journal helper start time is invalid"))?;
    let executable_value = identity
        .get("executable_path")
        .ok_or_else(|| acceptance_error("acceptance journal helper executable path is missing"))?;
    let executable_path = executable_value
        .as_str()
        .filter(|value| !value.is_empty() && std::path::Path::new(value).is_absolute())
        .ok_or_else(|| acceptance_error("acceptance journal helper executable path is invalid"))?
        .to_owned();
    let pipe_value = identity
        .get("pipe_nonce")
        .ok_or_else(|| acceptance_error("acceptance journal pipe nonce is missing"))?;
    let pipe_nonce = pipe_value
        .as_str()
        .filter(|value| {
            !value.is_empty()
                && value.len() <= 128
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
        .ok_or_else(|| acceptance_error("acceptance journal pipe nonce is invalid"))?
        .to_owned();
    Ok(JournalHelperIdentity {
        identity: ProcessIdentity {
            process_id,
            start_time_100ns,
            executable_path,
        },
        pipe_nonce,
    })
}

fn parse_journal_excel_identity(
    response: &LocalControlResponse,
) -> PlatformResult<Option<ProcessIdentity>> {
    let value = response
        .payload
        .as_value()
        .as_object()
        .and_then(|fields| fields.get("excel_identity"))
        .ok_or_else(|| acceptance_error("acceptance journal omitted excel_identity"))?;
    if value.is_null() {
        return Ok(None);
    }
    let identity = value
        .as_object()
        .ok_or_else(|| acceptance_error("acceptance journal excel_identity is not an object"))?;
    if identity.len() != 3 {
        return Err(acceptance_error(
            "acceptance journal excel_identity fields drifted",
        ));
    }
    let process_value = identity
        .get("process_id")
        .ok_or_else(|| acceptance_error("acceptance journal Excel process_id is missing"))?;
    let process_u64 = process_value
        .as_u64()
        .ok_or_else(|| acceptance_error("acceptance journal Excel process_id is not unsigned"))?;
    let process_id = u32::try_from(process_u64)
        .ok()
        .filter(|value| *value != 0)
        .ok_or_else(|| acceptance_error("acceptance journal Excel process_id is invalid"))?;
    let start_value = identity
        .get("start_time_100ns")
        .ok_or_else(|| acceptance_error("acceptance journal Excel start time is missing"))?;
    let start_time_100ns = start_value
        .as_u64()
        .filter(|value| *value != 0)
        .ok_or_else(|| acceptance_error("acceptance journal Excel start time is invalid"))?;
    let executable_value = identity
        .get("executable_path")
        .ok_or_else(|| acceptance_error("acceptance journal Excel executable path is missing"))?;
    let executable_path = executable_value
        .as_str()
        .ok_or_else(|| acceptance_error("acceptance journal Excel executable path is not text"))?
        .to_owned();
    validate_excel_executable_path(&executable_path)?;
    Ok(Some(ProcessIdentity {
        process_id,
        start_time_100ns,
        executable_path,
    }))
}

fn journal_save_receipt_matches(
    journal: &LocalControlResponse,
    save_response: &LocalControlResponse,
) -> PlatformResult<bool> {
    let journal_receipt = journal
        .payload
        .as_value()
        .as_object()
        .and_then(|fields| fields.get("save_receipt"))
        .ok_or_else(|| acceptance_error("saved journal omitted save_receipt"))?;
    let response_receipt = save_response
        .payload
        .as_value()
        .as_object()
        .and_then(|fields| fields.get("save_receipt"))
        .ok_or_else(|| acceptance_error("save response omitted save_receipt"))?;
    Ok(journal_receipt == response_receipt)
}
