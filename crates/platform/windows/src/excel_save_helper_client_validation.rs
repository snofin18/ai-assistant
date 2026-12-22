//! Shared exact JSON and typed-error helpers for the Host helper client.
//!
//! Responsibilities:
//! - read exact, bounded JSON fields through the repo-owned parser values;
//! - construct the existing typed `PlatformError` categories consistently.
//!
//! Boundaries:
//! - no transport I/O, process launch, filesystem access, or public Tool surface.

use std::collections::BTreeMap;
use std::iter::FromIterator;

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::cdp::JsonValue;

/// Convert one repository JSON value into an IPC-compatible JSON value.
///
/// The target type is inferred from the caller (for example
/// `LocalControlPayload::new`) so this module never names the IPC crate's JSON
/// implementation type. This function is pure and idempotent; it returns
/// `Fatal` for malformed or non-finite numeric values.
pub fn convert_json_value<T>(value: &JsonValue) -> PlatformResult<T>
where
    T: From<()>
        + From<bool>
        + From<i64>
        + From<u64>
        + From<f64>
        + From<String>
        + From<Vec<T>>
        + FromIterator<(String, T)>,
{
    match value {
        JsonValue::Null => Ok(T::from(())),
        JsonValue::Bool(value) => Ok(T::from(*value)),
        JsonValue::Number(raw) => {
            if let Ok(value) = raw.parse::<i64>() {
                return Ok(T::from(value));
            }
            if let Ok(value) = raw.parse::<u64>() {
                return Ok(T::from(value));
            }
            let value = raw.parse::<f64>().map_err(|error| {
                PlatformError::new(
                    ErrorCode::Fatal,
                    format!("JSON number is not representable: {error}"),
                )
            })?;
            if !value.is_finite() {
                return Err(PlatformError::new(
                    ErrorCode::Fatal,
                    "JSON number must be finite",
                ));
            }
            Ok(T::from(value))
        }
        JsonValue::String(value) => Ok(T::from(value.clone())),
        JsonValue::Array(items) => {
            let mut converted = Vec::with_capacity(items.len());
            for item in items {
                converted.push(convert_json_value(item)?);
            }
            Ok(T::from(converted))
        }
        JsonValue::Object(fields) => {
            let mut converted = Vec::with_capacity(fields.len());
            for (field, value) in fields {
                converted.push((field.clone(), convert_json_value(value)?));
            }
            Ok(converted.into_iter().collect())
        }
    }
}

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
