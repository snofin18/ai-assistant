//! Windows COM resolution for the private save-helper range bridge.
//!
//! Every lookup runs on the dedicated Excel STA worker. Named ranges are
//! resolved from the workbook Names collection by exact name and scope only;
//! the live `RefersToRange` object supplies actual single-area bounds.

use super::super::save_helper::{
    ExcelHelperRangeSelector, ExcelResolvedSaveRange, absolute_a1_address,
};
use super::super::{ExcelNamedRangeScope, ExcelWorksheetSelector, MAX_EXCEL_NAMED_RANGES};
use super::{
    ErrorCode, PlatformError, PlatformResult, WindowsExcelComBackend, collection_count,
    get_dispatch_property, get_dispatch_property_with_i4_argument,
    get_dispatch_property_with_string_argument, get_i4_property, get_string_property,
    runner_protocol_error,
};
use windows::Win32::System::Com::IDispatch;

pub(in crate::excel_com_runner) fn parse_named_range_scope(
    qualified_name: &str,
) -> PlatformResult<(ExcelNamedRangeScope, String)> {
    if let Some((scope_name, range_name)) = qualified_name.split_once('!') {
        let scope_name = scope_name.trim().trim_matches('\'');
        let range_name = range_name.trim();
        if scope_name.is_empty() || range_name.is_empty() {
            return Err(runner_protocol_error(
                "Excel named range has an invalid worksheet-qualified name",
            ));
        }
        Ok((
            ExcelNamedRangeScope::Worksheet(scope_name.to_owned()),
            range_name.to_owned(),
        ))
    } else if qualified_name.trim().is_empty() {
        Err(runner_protocol_error("Excel named range has an empty name"))
    } else {
        Ok((
            ExcelNamedRangeScope::Workbook,
            qualified_name.trim().to_owned(),
        ))
    }
}

pub(super) fn resolve_save_helper_range(
    backend: &WindowsExcelComBackend,
    selector: &ExcelHelperRangeSelector,
) -> PlatformResult<ExcelResolvedSaveRange> {
    resolve_save_helper_range_dispatch(backend, selector).map(|(_range, resolved)| resolved)
}

pub(super) fn resolve_save_helper_range_dispatch(
    backend: &WindowsExcelComBackend,
    selector: &ExcelHelperRangeSelector,
) -> PlatformResult<(IDispatch, ExcelResolvedSaveRange)> {
    let workbook = backend
        .workbook
        .as_ref()
        .ok_or_else(|| runner_protocol_error("Windows Excel backend has no open workbook"))?;
    match selector {
        ExcelHelperRangeSelector::A1 { .. } => resolve_a1(workbook, selector),
        ExcelHelperRangeSelector::NamedRange { name, scope } => {
            resolve_named_range(workbook, name, scope)
        }
    }
}

fn resolve_a1(
    workbook: &IDispatch,
    selector: &ExcelHelperRangeSelector,
) -> PlatformResult<(IDispatch, ExcelResolvedSaveRange)> {
    let ExcelHelperRangeSelector::A1 {
        worksheet,
        start_row,
        start_column,
        end_row,
        end_column,
    } = selector
    else {
        return Err(runner_protocol_error(
            "save-helper A1 resolver received a non-A1 selector",
        ));
    };
    let worksheets = get_dispatch_property(workbook, "Worksheets")?;
    let worksheet = match worksheet {
        ExcelWorksheetSelector::Name(name) => {
            get_dispatch_property_with_string_argument(&worksheets, "Item", name)?
        }
        ExcelWorksheetSelector::Ordinal(ordinal) => {
            let ordinal = i32::try_from(*ordinal).map_err(|_| {
                PlatformError::new(
                    ErrorCode::ToolInvalidArgs,
                    "Excel helper worksheet ordinal does not fit i32",
                )
            })?;
            get_dispatch_property_with_i4_argument(&worksheets, "Item", ordinal)?
        }
    };
    let address = absolute_a1_address(selector)?;
    let range = get_dispatch_property_with_string_argument(&worksheet, "Range", &address)?;
    let resolved = resolve_range_metrics(&range)?;
    if resolved.start_row() != *start_row
        || resolved.start_column() != *start_column
        || resolved.end_row() != *end_row
        || resolved.end_column() != *end_column
    {
        return Err(PlatformError::new(
            ErrorCode::VerifyFailed,
            "Excel resolved A1 bounds differ from the declared selector",
        ));
    }
    Ok((range, resolved))
}

fn resolve_named_range(
    workbook: &IDispatch,
    requested_name: &str,
    requested_scope: &ExcelNamedRangeScope,
) -> PlatformResult<(IDispatch, ExcelResolvedSaveRange)> {
    let range = find_named_range_target(workbook, requested_name, requested_scope)?;
    let resolved = resolve_range_metrics(&range)?;
    Ok((range, resolved))
}

fn find_named_range_target(
    workbook: &IDispatch,
    requested_name: &str,
    requested_scope: &ExcelNamedRangeScope,
) -> PlatformResult<IDispatch> {
    let names = get_dispatch_property(workbook, "Names")?;
    let count = collection_count(&names, "Names")?;
    if count > MAX_EXCEL_NAMED_RANGES {
        return Err(PlatformError::new(
            ErrorCode::UserInteraction,
            format!(
                "Excel workbook named range count is {count}; maximum is {MAX_EXCEL_NAMED_RANGES}"
            ),
        ));
    }
    let mut matched: Option<IDispatch> = None;
    for ordinal in 1..=count {
        let ordinal = i32::try_from(ordinal)
            .map_err(|_| runner_protocol_error("Excel name ordinal does not fit i32"))?;
        let definition = get_dispatch_property_with_i4_argument(&names, "Item", ordinal)?;
        let qualified_name = get_string_property(&definition, "Name")?;
        let (scope, name) = parse_named_range_scope(&qualified_name)?;
        if name == requested_name && scope == *requested_scope {
            if matched.is_some() {
                return Err(PlatformError::new(
                    ErrorCode::VerifyFailed,
                    "Excel named range resolution matched more than one scoped definition",
                ));
            }
            matched = Some(definition);
        }
    }
    let definition = matched.ok_or_else(|| {
        PlatformError::new(
            ErrorCode::TargetNotFound,
            "Excel named range was not found with the requested scope",
        )
    })?;
    get_dispatch_property(&definition, "RefersToRange")
}

fn resolve_range_metrics(range: &IDispatch) -> PlatformResult<ExcelResolvedSaveRange> {
    ensure_single_area(range)?;
    let worksheet_name = resolved_worksheet_name(range)?;
    let start_row = positive_u32(get_i4_property(range, "Row")?, "range row")?;
    let start_column = positive_u32(get_i4_property(range, "Column")?, "range column")?;
    let rows = range_dimension(range, "Rows")?;
    let columns = range_dimension(range, "Columns")?;
    ExcelResolvedSaveRange::new(worksheet_name, start_row, start_column, rows, columns)
}

fn ensure_single_area(range: &IDispatch) -> PlatformResult<()> {
    let areas = get_dispatch_property(range, "Areas")?;
    if collection_count(&areas, "Areas")? != 1 {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            "Excel save-helper resolved range must be one rectangular area",
        ));
    }
    Ok(())
}

fn resolved_worksheet_name(range: &IDispatch) -> PlatformResult<String> {
    let worksheet = get_dispatch_property(range, "Worksheet")?;
    get_string_property(&worksheet, "Name")
}

fn range_dimension(range: &IDispatch, collection_name: &str) -> PlatformResult<u32> {
    let dimension = get_dispatch_property(range, collection_name)?;
    let count = i32::try_from(collection_count(&dimension, collection_name)?)
        .map_err(|_| runner_protocol_error("Excel range dimension count does not fit i32"))?;
    positive_u32(count, "range dimension")
}

fn positive_u32(value: i32, field: &str) -> PlatformResult<u32> {
    if value <= 0 {
        return Err(runner_protocol_error(format!(
            "Excel {field} is not positive"
        )));
    }
    u32::try_from(value)
        .map_err(|_| runner_protocol_error(format!("Excel {field} does not fit u32")))
}
