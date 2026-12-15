//! Closed selector and resolved-range types for the private save helper.
//!
//! Responsibilities:
//! - validate scoped named-range and A1 selectors before any COM dispatch;
//! - represent one canonical single-rectangle resolved range;
//! - enforce Excel bounds and the ADR-0120 4096-cell limit.
//!
//! Boundaries:
//! - no COM object, workbook write, save, shadow, receipt, or Tool exposure;
//! - no sheet-qualified or relative A1 address;
//! - no acceptance of a declared range without later actual COM bounds checks.

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::api::column_name;
use super::{
    ExcelComBackend, ExcelComRunner, ExcelNamedRangeScope, ExcelWorkbookHandle,
    ExcelWorksheetSelector, MAX_EXCEL_COLUMN, MAX_EXCEL_RANGE_CELLS, MAX_EXCEL_ROW, ResponseSender,
    RunnerCommand, RunnerResponse, RunnerState, RunnerValue, runner_protocol_error,
};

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
            RunnerCommand::ResolveSaveHelperRange(ResolveSaveHelperRangeCommand {
                runner_id,
                session_id,
                selector,
                response,
            })
        })? {
            RunnerValue::ResolvedSaveRange(resolved) => Ok(resolved),
            _ => Err(runner_protocol_error(
                "Excel COM runner returned no resolved save-helper range",
            )),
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
