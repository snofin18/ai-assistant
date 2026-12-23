//! Value types, constants, and exact input parsing for the Excel T2.2 writable workflow.
//!
//! Boundaries: this file performs no helper IPC, filesystem mutation, Excel/COM access,
//! process creation, or `ToolBus` registration.

use std::fmt;
use std::path::Path;

use assistant_protocol::ErrorCode;
use serde_json::{Map, Value};

/// Model-visible writable-open tool name.
pub const TOOL_WORKBOOK_OPEN_WRITABLE: &str = "excel.workbook.open_writable";
/// Model-visible scalar save tool name.
pub const TOOL_RANGE_WRITE_AND_SAVE: &str = "excel.range.write_and_save";
/// Maximum accepted workbook file size in bytes.
pub const MAX_WORKBOOK_BYTES: u64 = 33_554_432;
/// Maximum writable-session lifetime in milliseconds.
pub const MAX_SESSION_TTL_MS: i64 = 15 * 60 * 1000;
/// Maximum scalar-save range cell count.
pub const MAX_RANGE_CELLS: u64 = 4096;
/// Maximum serialized scalar-save payload size.
pub const MAX_RANGE_PAYLOAD_BYTES: usize = 256 * 1024;
/// Maximum Excel worksheet row number.
pub const MAX_EXCEL_ROW: u32 = 1_048_576;
/// Maximum Excel worksheet column number.
pub const MAX_EXCEL_COLUMN: u32 = 16_384;

pub const MAX_WORKBOOK_PATH_BYTES: usize = 32_768;
pub const MAX_PROCESS_PATH_BYTES: usize = 32_768;
pub const MAX_SELECTOR_NAME_BYTES: usize = 255;
pub const MIN_SESSION_TOKEN_BYTES: usize = 32;
pub const MAX_SESSION_TOKEN_BYTES: usize = 128;
pub const MAX_IDENTITY_TEXT_BYTES: usize = 256;

/// Typed failure using only existing protocol error categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelT22Error {
    code: ErrorCode,
    message: String,
}

impl ExcelT22Error {
    /// Creates a typed Excel T2.2 error with a non-empty message.
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        let message = message.into();
        if message.trim().is_empty() {
            return Self {
                code,
                message: format!("Excel T2.2 operation failed with {code:?}"),
            };
        }
        Self { code, message }
    }

    /// Returns the existing protocol error category.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        self.code
    }

    /// Returns the bounded diagnostic message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ExcelT22Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for ExcelT22Error {}

/// Result of one pure Excel T2.2 handler invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelT22ToolResult {
    data: Value,
    untrusted: bool,
}

impl ExcelT22ToolResult {
    #[must_use]
    pub(crate) const fn new(data: Value, untrusted: bool) -> Self {
        Self { data, untrusted }
    }

    /// Returns the exact model-visible JSON projection.
    #[must_use]
    pub const fn data(&self) -> &Value {
        &self.data
    }

    /// Returns whether the projection contains untrusted application-derived content.
    #[must_use]
    pub const fn is_untrusted(&self) -> bool {
        self.untrusted
    }

    /// Consumes the result into its payload and provenance flag.
    #[must_use]
    pub fn into_parts(self) -> (Value, bool) {
        (self.data, self.untrusted)
    }
}

/// Private call identity injected by the Host assembly/runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelT22CallContext {
    tool_bus_session_id: String,
    task_id: String,
    task_expires_at_unix_ms: Option<i64>,
}

impl ExcelT22CallContext {
    /// Creates a private call binding with optional fixed task expiry.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` when either identifier is empty, oversized, or
    /// contains control characters, or when the fixed task expiry is non-positive.
    pub fn new(
        tool_bus_session_id: impl Into<String>,
        task_id: impl Into<String>,
        task_expires_at_unix_ms: Option<i64>,
    ) -> Result<Self, ExcelT22Error> {
        let tool_bus_session_id = validate_identity_text(tool_bus_session_id.into())?;
        let task_id = validate_identity_text(task_id.into())?;
        if task_expires_at_unix_ms.is_some_and(|expiry| expiry <= 0) {
            return Err(invalid_arguments(
                "task_expires_at_unix_ms must be positive when supplied",
            ));
        }
        Ok(Self {
            tool_bus_session_id,
            task_id,
            task_expires_at_unix_ms,
        })
    }

    #[must_use]
    pub(crate) fn tool_bus_session_id(&self) -> &str {
        &self.tool_bus_session_id
    }

    #[must_use]
    pub(crate) fn task_id(&self) -> &str {
        &self.task_id
    }

    #[must_use]
    pub(crate) const fn task_expires_at_unix_ms(&self) -> Option<i64> {
        self.task_expires_at_unix_ms
    }
}

/// Complete helper or Excel process identity retained only in Host-private state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelT22ProcessIdentity {
    process_id: u32,
    start_time_100ns: u64,
    executable_path: String,
}

impl ExcelT22ProcessIdentity {
    /// Validates a complete process identity captured by the injected helper adapter.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` when PID/start time are zero or the executable
    /// path is empty, oversized, relative, UNC/network-shaped, URL-shaped, or
    /// contains control characters.
    pub fn new(
        process_id: u32,
        start_time_100ns: u64,
        executable_path: impl Into<String>,
    ) -> Result<Self, ExcelT22Error> {
        let executable_path = executable_path.into();
        let path = Path::new(&executable_path);
        if process_id == 0
            || start_time_100ns == 0
            || executable_path.is_empty()
            || executable_path.len() > MAX_PROCESS_PATH_BYTES
            || executable_path.chars().any(char::is_control)
            || executable_path.contains("://")
            || executable_path.starts_with("\\\\")
            || executable_path.starts_with("//")
            || !path.is_absolute()
        {
            return Err(invalid_arguments(
                "Excel helper/Excel process identity is incomplete or non-local",
            ));
        }
        Ok(Self {
            process_id,
            start_time_100ns,
            executable_path,
        })
    }

    #[must_use]
    pub(crate) const fn process_id(&self) -> u32 {
        self.process_id
    }

    #[must_use]
    pub(crate) const fn start_time_100ns(&self) -> u64 {
        self.start_time_100ns
    }

    #[must_use]
    pub(crate) fn executable_path(&self) -> &str {
        &self.executable_path
    }
}

/// Result of starting one helper and opening a writable workbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelT22OpenResult {
    helper_identity: ExcelT22ProcessIdentity,
    excel_identity: ExcelT22ProcessIdentity,
}

impl ExcelT22OpenResult {
    /// Creates a validated open result for the Host-private registry.
    #[must_use]
    pub const fn new(
        helper_identity: ExcelT22ProcessIdentity,
        excel_identity: ExcelT22ProcessIdentity,
    ) -> Self {
        Self {
            helper_identity,
            excel_identity,
        }
    }

    #[must_use]
    pub(crate) const fn helper_identity(&self) -> &ExcelT22ProcessIdentity {
        &self.helper_identity
    }

    #[must_use]
    pub(crate) const fn excel_identity(&self) -> &ExcelT22ProcessIdentity {
        &self.excel_identity
    }

    pub(crate) fn validate_distinct_identities(&self) -> Result<(), ExcelT22Error> {
        if self.helper_identity == self.excel_identity
            || self.helper_identity.process_id() == self.excel_identity.process_id()
            || self.helper_identity.start_time_100ns() == 0
            || self.excel_identity.start_time_100ns() == 0
            || self.helper_identity.executable_path().is_empty()
            || self.excel_identity.executable_path().is_empty()
        {
            return Err(verify_failed(
                "Excel helper and Excel identities must be complete and distinct",
            ));
        }
        Ok(())
    }
}

/// Closed helper lifecycle phase mirrored by the injected port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExcelT22HelperPhase {
    /// Helper control session is established with no workbook open.
    Open,
    /// Helper owns one writable Excel workbook.
    Writing,
    /// Helper retained one validated save receipt and shadow.
    Saved,
    /// Helper closed the workbook or verified shadow disposition.
    Closing,
    /// Helper cleanup completed and the process was reaped.
    Terminal,
}

/// Exact worksheet selector accepted by T2.2 `write_and_save`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExcelT22WorksheetSelector {
    /// Exact non-empty worksheet name.
    Name(String),
    /// One-based worksheet ordinal.
    Ordinal(u32),
}

/// Exact named-range scope accepted by T2.2 `write_and_save`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExcelT22NamedRangeScope {
    /// Workbook-scoped named range.
    Workbook,
    /// Worksheet-scoped named range with exact worksheet name.
    Worksheet(String),
}

/// Closed A1 or scoped named-range selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExcelT22Selector {
    /// One-based inclusive A1 bounds.
    A1 {
        /// Target worksheet.
        worksheet: ExcelT22WorksheetSelector,
        /// Inclusive first row.
        start_row: u32,
        /// Inclusive first column.
        start_column: u32,
        /// Inclusive final row.
        end_row: u32,
        /// Inclusive final column.
        end_column: u32,
    },
    /// Named range with explicit scope.
    NamedRange {
        /// Exact name.
        name: String,
        /// Explicit workbook or worksheet scope.
        scope: ExcelT22NamedRangeScope,
    },
}

/// Closed scalar value accepted by T2.2 `write_and_save`.
#[derive(Debug, Clone, PartialEq)]
pub enum ExcelT22Scalar {
    /// Clear the target cells.
    Blank,
    /// Boolean scalar.
    Boolean(bool),
    /// Finite numeric scalar.
    Number(f64),
    /// Bounded non-formula text scalar.
    Text(String),
}

pub fn invalid_arguments(message: impl Into<String>) -> ExcelT22Error {
    ExcelT22Error::new(ErrorCode::ToolInvalidArgs, message)
}

pub fn verify_failed(message: impl Into<String>) -> ExcelT22Error {
    ExcelT22Error::new(ErrorCode::VerifyFailed, message)
}

pub fn fatal(message: impl Into<String>) -> ExcelT22Error {
    ExcelT22Error::new(ErrorCode::Fatal, message)
}

pub fn target_not_found(message: impl Into<String>) -> ExcelT22Error {
    ExcelT22Error::new(ErrorCode::TargetNotFound, message)
}

fn validate_identity_text(value: String) -> Result<String, ExcelT22Error> {
    if value.trim().is_empty()
        || value.len() > MAX_IDENTITY_TEXT_BYTES
        || value.chars().any(char::is_control)
    {
        return Err(invalid_arguments(
            "task_id and tool_bus_session_id must be bounded non-empty text",
        ));
    }
    Ok(value)
}

pub fn reject_unknown_fields(
    object: &Map<String, Value>,
    allowed: &[&str],
    shape: &str,
) -> Result<(), ExcelT22Error> {
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(invalid_arguments(format!(
            "{shape} contains unknown field `{key}`"
        )));
    }
    if allowed.iter().any(|key| !object.contains_key(*key)) {
        let missing = allowed
            .iter()
            .find(|key| !object.contains_key(**key))
            .copied()
            .unwrap_or("required");
        return Err(invalid_arguments(format!(
            "{shape} is missing required field `{missing}`"
        )));
    }
    Ok(())
}

pub fn required_string<'a>(
    object: &'a Map<String, Value>,
    field: &str,
    shape: &str,
    maximum_bytes: usize,
) -> Result<&'a str, ExcelT22Error> {
    let value = object
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_arguments(format!("{shape}.{field} must be a string")))?;
    if value.is_empty()
        || value.len() > maximum_bytes
        || value.chars().any(char::is_control)
        || value.contains('\0')
    {
        return Err(invalid_arguments(format!(
            "{shape}.{field} must be 1..={maximum_bytes} bytes without control characters"
        )));
    }
    Ok(value)
}

pub fn parse_selector(value: &Value) -> Result<ExcelT22Selector, ExcelT22Error> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid_arguments("range must be a JSON object"))?;
    let kind = required_string(object, "kind", "range", 32)?;
    match kind {
        "a1" => parse_a1_selector(object),
        "named_range" => parse_named_range_selector(object),
        _ => Err(invalid_arguments(
            "range.kind must be `a1` or `named_range`",
        )),
    }
}

fn parse_a1_selector(object: &Map<String, Value>) -> Result<ExcelT22Selector, ExcelT22Error> {
    reject_unknown_fields(
        object,
        &[
            "kind",
            "worksheet",
            "start_row",
            "start_column",
            "end_row",
            "end_column",
        ],
        "range.a1",
    )?;
    let worksheet = object
        .get("worksheet")
        .ok_or_else(|| invalid_arguments("range.worksheet is required"))
        .and_then(parse_worksheet_selector)?;
    let start_row = required_u32(object, "start_row", "range.a1")?;
    let start_column = required_u32(object, "start_column", "range.a1")?;
    let end_row = required_u32(object, "end_row", "range.a1")?;
    let end_column = required_u32(object, "end_column", "range.a1")?;
    validate_a1_bounds(start_row, start_column, end_row, end_column)?;
    Ok(ExcelT22Selector::A1 {
        worksheet,
        start_row,
        start_column,
        end_row,
        end_column,
    })
}

fn parse_worksheet_selector(value: &Value) -> Result<ExcelT22WorksheetSelector, ExcelT22Error> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid_arguments("range.worksheet must be a JSON object"))?;
    reject_unknown_fields(object, &["kind", "value"], "range.worksheet")?;
    match required_string(object, "kind", "range.worksheet", 16)? {
        "name" => Ok(ExcelT22WorksheetSelector::Name(
            required_string(object, "value", "range.worksheet", MAX_SELECTOR_NAME_BYTES)?
                .to_owned(),
        )),
        "ordinal" => {
            let ordinal = required_u32(object, "value", "range.worksheet")?;
            if ordinal == 0 || ordinal > MAX_EXCEL_COLUMN {
                return Err(invalid_arguments(
                    "range.worksheet ordinal must be within Excel worksheet bounds",
                ));
            }
            Ok(ExcelT22WorksheetSelector::Ordinal(ordinal))
        }
        _ => Err(invalid_arguments(
            "range.worksheet.kind must be `name` or `ordinal`",
        )),
    }
}

fn parse_named_range_selector(
    object: &Map<String, Value>,
) -> Result<ExcelT22Selector, ExcelT22Error> {
    reject_unknown_fields(object, &["kind", "name", "scope"], "range.named_range")?;
    let name =
        required_string(object, "name", "range.named_range", MAX_SELECTOR_NAME_BYTES)?.to_owned();
    let scope = object
        .get("scope")
        .ok_or_else(|| invalid_arguments("range.scope is required"))
        .and_then(parse_named_range_scope)?;
    Ok(ExcelT22Selector::NamedRange { name, scope })
}

fn parse_named_range_scope(value: &Value) -> Result<ExcelT22NamedRangeScope, ExcelT22Error> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid_arguments("range.scope must be a JSON object"))?;
    let kind = required_string(object, "kind", "range.scope", 16)?;
    match kind {
        "workbook" => {
            reject_unknown_fields(object, &["kind"], "range.scope.workbook")?;
            Ok(ExcelT22NamedRangeScope::Workbook)
        }
        "worksheet" => {
            reject_unknown_fields(object, &["kind", "value"], "range.scope.worksheet")?;
            Ok(ExcelT22NamedRangeScope::Worksheet(
                required_string(
                    object,
                    "value",
                    "range.scope.worksheet",
                    MAX_SELECTOR_NAME_BYTES,
                )?
                .to_owned(),
            ))
        }
        _ => Err(invalid_arguments(
            "range.scope.kind must be `workbook` or `worksheet`",
        )),
    }
}

pub fn parse_scalar(value: &Value) -> Result<ExcelT22Scalar, ExcelT22Error> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid_arguments("scalar must be a JSON object"))?;
    let kind = required_string(object, "kind", "scalar", 16)?;
    match kind {
        "blank" => {
            reject_unknown_fields(object, &["kind"], "scalar.blank")?;
            Ok(ExcelT22Scalar::Blank)
        }
        "boolean" => {
            reject_unknown_fields(object, &["kind", "value"], "scalar.boolean")?;
            let value = object
                .get("value")
                .and_then(Value::as_bool)
                .ok_or_else(|| invalid_arguments("scalar.boolean.value must be a boolean"))?;
            Ok(ExcelT22Scalar::Boolean(value))
        }
        "number" => {
            reject_unknown_fields(object, &["kind", "value"], "scalar.number")?;
            let value = object
                .get("value")
                .and_then(Value::as_f64)
                .ok_or_else(|| invalid_arguments("scalar.number.value must be a number"))?;
            if !value.is_finite() {
                return Err(invalid_arguments("scalar.number.value must be finite"));
            }
            Ok(ExcelT22Scalar::Number(value))
        }
        "text" => {
            reject_unknown_fields(object, &["kind", "value"], "scalar.text")?;
            let text = object
                .get("value")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid_arguments("scalar.text.value must be a string"))?;
            if text.is_empty()
                || text.len() > MAX_RANGE_PAYLOAD_BYTES
                || text.contains('\0')
                || has_formula_prefix(text)
            {
                return Err(invalid_arguments(
                    "scalar.text must be non-empty, non-NUL, non-formula, and <=256 KiB",
                ));
            }
            Ok(ExcelT22Scalar::Text(text.to_owned()))
        }
        _ => Err(invalid_arguments(
            "scalar.kind must be `blank`, `boolean`, `number`, or `text`",
        )),
    }
}

fn required_u32(
    object: &Map<String, Value>,
    field: &str,
    shape: &str,
) -> Result<u32, ExcelT22Error> {
    let value = object.get(field).and_then(Value::as_u64).ok_or_else(|| {
        invalid_arguments(format!("{shape}.{field} must be a non-negative integer"))
    })?;
    u32::try_from(value).map_err(|_| invalid_arguments(format!("{shape}.{field} does not fit u32")))
}

pub fn validate_a1_bounds(
    start_row: u32,
    start_column: u32,
    end_row: u32,
    end_column: u32,
) -> Result<(), ExcelT22Error> {
    if start_row == 0
        || start_row > MAX_EXCEL_ROW
        || end_row == 0
        || end_row > MAX_EXCEL_ROW
        || start_column == 0
        || start_column > MAX_EXCEL_COLUMN
        || end_column == 0
        || end_column > MAX_EXCEL_COLUMN
        || end_row < start_row
        || end_column < start_column
    {
        return Err(invalid_arguments(
            "A1 range bounds are empty, inverted, or outside Excel limits",
        ));
    }
    let rows = u64::from(end_row - start_row) + 1;
    let columns = u64::from(end_column - start_column) + 1;
    if rows
        .checked_mul(columns)
        .is_none_or(|cells| cells > MAX_RANGE_CELLS)
    {
        return Err(invalid_arguments(format!(
            "A1 range exceeds the {MAX_RANGE_CELLS}-cell bound"
        )));
    }
    Ok(())
}

pub const fn scalar_kind_name(scalar: &ExcelT22Scalar) -> &'static str {
    match scalar {
        ExcelT22Scalar::Blank => "blank",
        ExcelT22Scalar::Boolean(_) => "boolean",
        ExcelT22Scalar::Number(_) => "number",
        ExcelT22Scalar::Text(_) => "text",
    }
}

pub fn validate_session_token(token: &str) -> Result<(), ExcelT22Error> {
    if token.len() < MIN_SESSION_TOKEN_BYTES
        || token.len() > MAX_SESSION_TOKEN_BYTES
        || !token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(invalid_arguments(
            "session_id must be 32..=128 opaque ASCII token bytes",
        ));
    }
    Ok(())
}

fn has_formula_prefix(value: &str) -> bool {
    matches!(
        value
            .trim_start_matches(is_ignored_formula_prefix)
            .chars()
            .next(),
        Some('=' | '+' | '-' | '@')
    )
}

fn is_ignored_formula_prefix(value: char) -> bool {
    value.is_whitespace() || value.is_control() || is_default_ignorable(value)
}

const fn is_default_ignorable(value: char) -> bool {
    matches!(
        value,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFF8}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

pub fn format_unix_ms_utc(unix_ms: i64) -> Result<String, ExcelT22Error> {
    let seconds = unix_ms.div_euclid(1000);
    let days = seconds.div_euclid(86_400);
    let seconds_of_day = seconds.rem_euclid(86_400);
    let hour = seconds_of_day / 3600;
    let minute = (seconds_of_day % 3600) / 60;
    let second = seconds_of_day % 60;
    let (year, month, day) = civil_from_days(days)?;
    Ok(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

fn civil_from_days(days_since_epoch: i64) -> Result<(i64, i64, i64), ExcelT22Error> {
    let shifted = days_since_epoch
        .checked_add(719_468)
        .ok_or_else(|| fatal("UTC day conversion overflowed"))?;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    Ok((year, month, day))
}
