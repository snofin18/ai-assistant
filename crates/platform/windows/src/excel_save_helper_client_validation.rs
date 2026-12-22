//! Shared exact JSON and typed-error helpers for the Host helper client.
//!
//! Responsibilities:
//! - read exact, bounded JSON fields through the repo-owned parser values;
//! - construct the existing typed `PlatformError` categories consistently.
//!
//! Boundaries:
//! - no transport I/O, process launch, filesystem access, or public Tool surface.

use std::collections::BTreeMap;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::cdp::JsonValue;

/// Validate that `value` is an object with exactly the requested fields.
///
/// Returns `Fatal` when the shape is not an object or the field set differs;
/// this function is pure and idempotent.
pub fn exact_fields<'value>(
    value: &'value JsonValue,
    expected: &[&str],
    context: &str,
) -> PlatformResult<&'value BTreeMap<String, JsonValue>> {
    let fields = value
        .as_object()
        .ok_or_else(|| invalid_response(format!("{context} must be a JSON object")))?;
    if fields.len() != expected.len() || expected.iter().any(|field| !fields.contains_key(*field)) {
        return Err(invalid_response(format!(
            "{context} does not match its exact field set"
        )));
    }
    Ok(fields)
}

/// Read one required field from an already-validated exact JSON object.
///
/// Returns `Fatal` when the field is absent; this function is pure and idempotent.
pub fn required_value<'value>(
    fields: &'value BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<&'value JsonValue> {
    fields
        .get(field)
        .ok_or_else(|| invalid_response(format!("{context} omitted field {field}")))
}

/// Read one required string field from an already-validated exact JSON object.
///
/// Returns `Fatal` when the field is absent or not a string; this function is
/// pure and idempotent.
pub fn required_string<'value>(
    fields: &'value BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<&'value str> {
    required_value(fields, field, context)?
        .as_str()
        .ok_or_else(|| invalid_response(format!("{context} field {field} is not a string")))
}

/// Read one required boolean field from an already-validated exact JSON object.
///
/// Returns `Fatal` when the field is absent or not boolean; this function is
/// pure and idempotent.
pub fn required_bool(
    fields: &BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<bool> {
    let JsonValue::Bool(value) = required_value(fields, field, context)? else {
        return Err(invalid_response(format!(
            "{context} field {field} is not a boolean"
        )));
    };
    Ok(*value)
}

/// Read one required unsigned integer field from an already-validated exact JSON object.
///
/// Returns `Fatal` when the field is absent or not an unsigned integer; this
/// function is pure and idempotent.
pub fn required_u64(
    fields: &BTreeMap<String, JsonValue>,
    field: &str,
    context: &str,
) -> PlatformResult<u64> {
    required_value(fields, field, context)?
        .as_u64()
        .ok_or_else(|| invalid_response(format!("{context} field {field} is not a u64")))
}

/// Construct one typed `ToolInvalidArgs` client error.
///
/// This function is pure and idempotent.
pub fn invalid_request(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}

/// Construct one typed `Fatal` malformed-response error.
///
/// This function is pure and idempotent.
pub fn invalid_response(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::Fatal, message)
}

/// Construct one typed `VerifyFailed` response-drift error.
///
/// This function is pure and idempotent.
pub fn verify_error(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::VerifyFailed, message)
}
