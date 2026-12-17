//! Closed selector, scalar, and readback types for the private save helper.
//!
//! Responsibilities:
//! - validate scoped named-range and A1 selectors before any COM dispatch;
//! - represent one canonical single-rectangle resolved range;
//! - validate closed ADR-0120 scalars and expose the private write/readback/Save bridge;
//! - enforce Excel bounds, shape/mode consistency, and the ADR-0120 4096-cell limit.
//!
//! Boundaries:
//! - no COM object, shadow, digest, receipt, journal, executor, or Tool exposure;
//! - no arbitrary COM member names; Save is only a separate closed command;
//! - no sheet-qualified or relative A1 address;
//! - no acceptance of a declared range without later actual COM bounds checks.

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::api::column_name;
use super::{
    ExcelComBackend, ExcelComRunner, ExcelNamedRangeScope, ExcelWorkbookHandle,
    ExcelWorksheetSelector, MAX_EXCEL_COLUMN, MAX_EXCEL_RANGE_CELLS, MAX_EXCEL_ROW, ResponseSender,
    RunnerCommand, RunnerResponse, RunnerState, RunnerValue, runner_protocol_error,
};

#[path = "excel_com_runner_save_helper_scalar.rs"]
mod scalar;

#[path = "excel_com_runner_save_helper_rollback.rs"]
mod rollback;
#[path = "excel_com_runner_save_helper_scalar_save.rs"]
mod scalar_save;
#[path = "excel_com_runner_save_helper_scalar_save_backend.rs"]
mod scalar_save_backend;

pub use rollback::{
    ExcelComRunnerSaveHelperRollbackBackend, ExcelSaveHelperRollbackBackend,
    ExcelSaveHelperRollbackRequest, execute_save_helper_rollback,
};
pub use scalar::{ExcelSaveHelperScalar, ExcelSaveHelperScalarReadback};
pub use scalar_save::{
    ExcelSaveHelperSaveRange, ExcelSaveHelperScalarSaveBackend, ExcelSaveHelperScalarSaveReceipt,
    ExcelSaveHelperScalarSaveRequest, encode_excel_save_helper_save_receipt_json,
    execute_save_helper_scalar_save,
};
pub use scalar_save_backend::ExcelComRunnerSaveHelperScalarSaveBackend;

/// Closed range selector accepted by the private save-helper runner bridge.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExcelHelperRangeSelector {
    /// Named range with a mandatory workbook or worksheet scope.
    NamedRange {
        name: String,
        scope: ExcelNamedRangeScope,
    },
    /// Explicit worksheet and one-based inclusive A1 bounds.
    A1 {
        worksheet: ExcelWorksheetSelector,
        start_row: u32,
        start_column: u32,
        end_row: u32,
        end_column: u32,
    },
}

impl ExcelHelperRangeSelector {
    pub(super) fn validate(&self) -> PlatformResult<()> {
        match self {
            Self::NamedRange { name, scope } => {
                validate_name(name, "named range")?;
                if let ExcelNamedRangeScope::Worksheet(worksheet) = scope {
                    validate_name(worksheet, "worksheet")?;
                }
                Ok(())
            }
            Self::A1 {
                worksheet,
                start_row,
                start_column,
                end_row,
                end_column,
            } => {
                match worksheet {
                    ExcelWorksheetSelector::Name(name) => validate_name(name, "worksheet")?,
                    ExcelWorksheetSelector::Ordinal(0) => {
                        return Err(invalid_selector(
                            "Excel helper worksheet ordinal must be one-based",
                        ));
                    }
                    ExcelWorksheetSelector::Ordinal(_) => {}
                }
                validate_a1_bounds(*start_row, *start_column, *end_row, *end_column)
            }
        }
    }
}

/// Worker-thread command carrying one already parsed save-helper selector.
pub(super) struct ResolveSaveHelperRangeCommand {
    pub(super) runner_id: u64,
    pub(super) session_id: u64,
    pub(super) selector: ExcelHelperRangeSelector,
    pub(super) response: ResponseSender,
}

/// Worker-thread command carrying one closed save-helper scalar write.
pub(super) struct WriteSaveHelperScalarCommand {
    pub(super) runner_id: u64,
    pub(super) session_id: u64,
    pub(super) expected: ExcelResolvedSaveRange,
    pub(super) selector: ExcelHelperRangeSelector,
    pub(super) scalar: ExcelSaveHelperScalar,
    pub(super) response: ResponseSender,
}

/// Worker-thread command carrying the separate closed Save request.
pub(super) struct SaveWorkbookForSaveHelperCommand {
    pub(super) runner_id: u64,
    pub(super) session_id: u64,
    pub(super) response: ResponseSender,
}

/// Closed save-helper worker command set.
pub(super) enum SaveHelperCommand {
    Resolve(ResolveSaveHelperRangeCommand),
    Write(WriteSaveHelperScalarCommand),
    Save(SaveWorkbookForSaveHelperCommand),
}

impl ExcelComRunner {
    /// Resolves one scoped save-helper range without writing or saving.
    ///
    /// The bridge is intentionally hidden from generated documentation and is
    /// consumed only by the private Excel save-helper. Invalid selectors fail
    /// before queue dispatch; backend errors preserve their existing ErrorCode.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for an invalid selector or stale workbook
    /// handle, `TargetNotFound` for an absent target, and the backend's typed
    /// failure for COM resolution errors.
    #[doc(hidden)]
    pub fn resolve_save_helper_range_for_helper(
        &self,
        workbook: &ExcelWorkbookHandle,
        selector: ExcelHelperRangeSelector,
    ) -> PlatformResult<ExcelResolvedSaveRange> {
        selector.validate()?;
        let runner_id = workbook.runner_id;
        let session_id = workbook.session_id;
        match self.dispatch(|response| {
            RunnerCommand::SaveHelper(SaveHelperCommand::Resolve(ResolveSaveHelperRangeCommand {
                runner_id,
                session_id,
                selector,
                response,
            }))
        })? {
            RunnerValue::ResolvedSaveRange(resolved) => Ok(resolved),
            _ => Err(runner_protocol_error(
                "Excel COM runner returned no resolved save-helper range",
            )),
        }
    }

    /// Writes one closed scalar to the expected resolved range and returns both readbacks.
    ///
    /// The worker re-resolves the selector and requires exact equality with
    /// `expected` before writing `Range.Value2`, recalculating, and reading
    /// `Value2` plus `Formula`. It deliberately does not call `Save`.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for invalid scalar/selector or stale/foreign
    /// handles, `VerifyFailed` when the live range differs from `expected` or
    /// readback shape/mode is inconsistent, and the backend's typed failure.
    #[doc(hidden)]
    pub fn write_save_helper_scalar_for_helper(
        &self,
        workbook: &ExcelWorkbookHandle,
        expected: ExcelResolvedSaveRange,
        selector: ExcelHelperRangeSelector,
        scalar: ExcelSaveHelperScalar,
    ) -> PlatformResult<ExcelSaveHelperScalarReadback> {
        selector.validate()?;
        scalar.validate_for_range(expected.cell_count())?;
        let runner_id = workbook.runner_id;
        let session_id = workbook.session_id;
        match self.dispatch(|response| {
            RunnerCommand::SaveHelper(SaveHelperCommand::Write(WriteSaveHelperScalarCommand {
                runner_id,
                session_id,
                expected,
                selector,
                scalar,
                response,
            }))
        })? {
            RunnerValue::SaveHelperReadback(readback) => Ok(readback),
            _ => Err(runner_protocol_error(
                "Excel COM runner returned no save-helper scalar readback",
            )),
        }
    }

    /// Saves the open helper-owned workbook without accepting any other operation.
    ///
    /// Callers must only invoke this after scalar readback verification and
    /// pre-save evidence capture have succeeded.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for a stale/foreign handle and preserves the
    /// backend's typed Save failure.
    #[doc(hidden)]
    pub fn save_workbook_for_save_helper(
        &self,
        workbook: &ExcelWorkbookHandle,
    ) -> PlatformResult<()> {
        let runner_id = workbook.runner_id;
        let session_id = workbook.session_id;
        match self.dispatch(|response| {
            RunnerCommand::SaveHelper(SaveHelperCommand::Save(SaveWorkbookForSaveHelperCommand {
                runner_id,
                session_id,
                response,
            }))
        })? {
            RunnerValue::Unit => Ok(()),
            _ => Err(runner_protocol_error(
                "Excel COM runner returned an unexpected save-helper Save response",
            )),
        }
    }
}

pub(super) fn execute_save_helper_command<B>(
    state: &RunnerState,
    backend: &mut B,
    command: SaveHelperCommand,
) -> (ResponseSender, RunnerResponse, bool)
where
    B: ExcelComBackend,
{
    match command {
        SaveHelperCommand::Resolve(command) => {
            execute_resolve_save_helper_range_command(state, backend, command)
        }
        SaveHelperCommand::Write(command) => {
            execute_write_save_helper_scalar_command(state, backend, command)
        }
        SaveHelperCommand::Save(command) => {
            execute_save_workbook_for_save_helper_command(state, backend, command)
        }
    }
}

pub(super) fn execute_resolve_save_helper_range_command<B>(
    state: &RunnerState,
    backend: &mut B,
    command: ResolveSaveHelperRangeCommand,
) -> (ResponseSender, RunnerResponse, bool)
where
    B: ExcelComBackend,
{
    (
        command.response,
        state.resolve_save_helper_range(
            backend,
            command.runner_id,
            command.session_id,
            &command.selector,
        ),
        false,
    )
}

pub(super) fn execute_write_save_helper_scalar_command<B>(
    state: &RunnerState,
    backend: &mut B,
    command: WriteSaveHelperScalarCommand,
) -> (ResponseSender, RunnerResponse, bool)
where
    B: ExcelComBackend,
{
    let result = (|| {
        state.workbook_for(command.runner_id, command.session_id)?;
        backend
            .write_save_helper_scalar(&command.expected, &command.selector, &command.scalar)
            .map(RunnerValue::SaveHelperReadback)
    })();
    (command.response, result, false)
}

pub(super) fn execute_save_workbook_for_save_helper_command<B>(
    state: &RunnerState,
    backend: &mut B,
    command: SaveWorkbookForSaveHelperCommand,
) -> (ResponseSender, RunnerResponse, bool)
where
    B: ExcelComBackend,
{
    (
        command.response,
        state.save_workbook_for_save_helper(backend, command.runner_id, command.session_id),
        false,
    )
}

/// Canonical single-rectangle range resolved from the live owned workbook.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelResolvedSaveRange {
    worksheet_name: String,
    a1_address: String,
    start_row: u32,
    start_column: u32,
    end_row: u32,
    end_column: u32,
    rows: u32,
    columns: u32,
    cell_count: u32,
}

impl ExcelResolvedSaveRange {
    pub(super) fn new(
        worksheet_name: String,
        start_row: u32,
        start_column: u32,
        rows: u32,
        columns: u32,
    ) -> PlatformResult<Self> {
        validate_name(&worksheet_name, "resolved worksheet")?;
        if rows == 0 || columns == 0 {
            return Err(invalid_selector(
                "Excel resolved range rows and columns must be positive",
            ));
        }
        let end_row = start_row
            .checked_add(rows - 1)
            .ok_or_else(|| invalid_selector("Excel resolved end row overflowed"))?;
        let end_column = start_column
            .checked_add(columns - 1)
            .ok_or_else(|| invalid_selector("Excel resolved end column overflowed"))?;
        validate_a1_bounds(start_row, start_column, end_row, end_column)?;
        let cell_count = rows
            .checked_mul(columns)
            .ok_or_else(|| invalid_selector("Excel resolved cell count overflowed"))?;
        if cell_count > u32::try_from(MAX_EXCEL_RANGE_CELLS).unwrap_or(u32::MAX) {
            return Err(invalid_selector("Excel resolved range exceeds 4096 cells"));
        }
        let a1_address = absolute_a1_range_address(start_row, start_column, end_row, end_column)?;
        Ok(Self {
            worksheet_name,
            a1_address,
            start_row,
            start_column,
            end_row,
            end_column,
            rows,
            columns,
            cell_count,
        })
    }

    /// Exact worksheet name that owns the resolved single-area range.
    #[must_use]
    pub fn worksheet_name(&self) -> &str {
        &self.worksheet_name
    }

    /// Canonical uppercase absolute A1 address without a sheet prefix.
    #[must_use]
    pub fn a1_address(&self) -> &str {
        &self.a1_address
    }

    /// One-based first row returned by the live COM range.
    #[must_use]
    pub const fn start_row(&self) -> u32 {
        self.start_row
    }

    /// One-based first column returned by the live COM range.
    #[must_use]
    pub const fn start_column(&self) -> u32 {
        self.start_column
    }

    /// One-based inclusive final row.
    #[must_use]
    pub const fn end_row(&self) -> u32 {
        self.end_row
    }

    /// One-based inclusive final column.
    #[must_use]
    pub const fn end_column(&self) -> u32 {
        self.end_column
    }

    /// Actual resolved row count.
    #[must_use]
    pub const fn rows(&self) -> u32 {
        self.rows
    }

    /// Actual resolved column count.
    #[must_use]
    pub const fn columns(&self) -> u32 {
        self.columns
    }

    /// Actual resolved cell count, bounded to 4096.
    #[must_use]
    pub const fn cell_count(&self) -> u32 {
        self.cell_count
    }
}

pub(super) fn require_resolved_range_match(
    expected: &ExcelResolvedSaveRange,
    actual: &ExcelResolvedSaveRange,
) -> PlatformResult<()> {
    if expected == actual {
        Ok(())
    } else {
        Err(PlatformError::new(
            ErrorCode::VerifyFailed,
            "Excel save-helper live resolved range differs from the expected range",
        ))
    }
}

pub(super) fn absolute_a1_address(selector: &ExcelHelperRangeSelector) -> PlatformResult<String> {
    let ExcelHelperRangeSelector::A1 {
        start_row,
        start_column,
        end_row,
        end_column,
        ..
    } = selector
    else {
        return Err(invalid_selector(
            "Excel helper named range does not have a declared A1 address",
        ));
    };
    absolute_a1_range_address(*start_row, *start_column, *end_row, *end_column)
}

fn absolute_a1_range_address(
    start_row: u32,
    start_column: u32,
    end_row: u32,
    end_column: u32,
) -> PlatformResult<String> {
    let start = format!("${}${}", column_name(start_column)?, start_row);
    let end = format!("${}${}", column_name(end_column)?, end_row);
    Ok(if start_row == end_row && start_column == end_column {
        start
    } else {
        format!("{start}:{end}")
    })
}

fn validate_name(value: &str, context: &str) -> PlatformResult<()> {
    if value.is_empty() || value.len() > 255 || value.contains('\0') {
        return Err(invalid_selector(format!(
            "Excel helper {context} name is empty, too long, or contains NUL"
        )));
    }
    Ok(())
}

fn validate_a1_bounds(
    start_row: u32,
    start_column: u32,
    end_row: u32,
    end_column: u32,
) -> PlatformResult<()> {
    if !(1..=MAX_EXCEL_ROW).contains(&start_row)
        || !(1..=MAX_EXCEL_ROW).contains(&end_row)
        || !(1..=MAX_EXCEL_COLUMN).contains(&start_column)
        || !(1..=MAX_EXCEL_COLUMN).contains(&end_column)
        || end_row < start_row
        || end_column < start_column
    {
        return Err(invalid_selector(
            "Excel helper A1 range is outside workbook bounds or inverted",
        ));
    }
    let rows = u64::from(end_row - start_row + 1);
    let columns = u64::from(end_column - start_column + 1);
    if rows
        .checked_mul(columns)
        .is_none_or(|cells| cells > u64::try_from(MAX_EXCEL_RANGE_CELLS).unwrap_or(u64::MAX))
    {
        return Err(invalid_selector(
            "Excel helper A1 selector exceeds 4096 cells",
        ));
    }
    Ok(())
}

fn invalid_selector(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}

#[cfg(test)]
#[path = "excel_com_runner_save_helper_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "excel_com_runner_save_helper_runner_tests.rs"]
mod runner_tests;

#[cfg(test)]
#[path = "excel_com_runner_save_helper_scalar_save_backend_tests.rs"]
mod scalar_save_backend_tests;

#[cfg(test)]
#[path = "excel_com_runner_save_helper_rollback_backend_tests.rs"]
mod rollback_backend_tests;
