//! Windows COM row-major range readback helpers for the Excel runner.
//!
//! Responsibilities:
//! - read bounded range dimensions and cells on the dedicated STA worker;
//! - keep Value2/Formula/Text property reads closed and typed;
//! - reject unsupported VARIANTs and non-finite numbers without coercion.
//!
//! Boundaries:
//! - no selector resolution, workbook save, shadow, receipt, or Tool surface.

use super::super::{ExcelCellValueType, ExcelRuntimeCell, MAX_EXCEL_RANGE_CELLS};
use super::{
    ComVariant, ErrorCode, ExcelRangeSnapshot, ExcelReadMode, PlatformError, PlatformResult,
    convert_dispatch_result, get_dispatch_property, get_i4_property, get_string_property,
    invoke_dispatch, runner_protocol_error, variant_from_i4,
};
use windows::Win32::System::Com::IDispatch;

pub(super) fn read_range_snapshot(
    range: &IDispatch,
    mode: ExcelReadMode,
) -> PlatformResult<ExcelRangeSnapshot> {
    let address = get_string_property(range, "Address")?;
    let (rows, columns) = range_dimensions(range)?;
    let cells = read_range_cells(range, rows, columns, mode)?;
    ExcelRangeSnapshot::new(address, rows, columns, mode, cells)
}

fn range_dimensions(range: &IDispatch) -> PlatformResult<(u32, u32)> {
    let rows_dispatch = get_dispatch_property(range, "Rows")?;
    let columns_dispatch = get_dispatch_property(range, "Columns")?;
    let rows = u32::try_from(get_i4_property(&rows_dispatch, "Count")?)
        .map_err(|_| runner_protocol_error("Excel range row count is invalid"))?;
    let columns = u32::try_from(get_i4_property(&columns_dispatch, "Count")?)
        .map_err(|_| runner_protocol_error("Excel range column count is invalid"))?;
    let cell_count = u64::from(rows)
        .checked_mul(u64::from(columns))
        .ok_or_else(|| runner_protocol_error("Excel range cell count overflowed"))?;
    if rows == 0
        || columns == 0
        || cell_count > u64::try_from(MAX_EXCEL_RANGE_CELLS).unwrap_or(u64::MAX)
    {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            format!("Excel range has {cell_count} cells; maximum is {MAX_EXCEL_RANGE_CELLS}"),
        ));
    }
    Ok((rows, columns))
}

fn read_range_cells(
    range: &IDispatch,
    rows: u32,
    columns: u32,
    mode: ExcelReadMode,
) -> PlatformResult<Vec<ExcelRuntimeCell>> {
    let cell_count = u64::from(rows)
        .checked_mul(u64::from(columns))
        .ok_or_else(|| runner_protocol_error("Excel range cell count overflowed"))?;
    let mut cells = Vec::with_capacity(usize::try_from(cell_count).unwrap_or(0));
    for row in 1..=rows {
        for column in 1..=columns {
            let cell = get_dispatch_property_with_two_i4_arguments(
                range,
                "Cells",
                i32::try_from(row)
                    .map_err(|_| runner_protocol_error("range row does not fit i32"))?,
                i32::try_from(column)
                    .map_err(|_| runner_protocol_error("range column does not fit i32"))?,
            )?;
            let (value_type, value_text) = read_cell_value(&cell, mode)?;
            cells.push(ExcelRuntimeCell::new(row, column, value_type, value_text)?);
        }
    }
    Ok(cells)
}

fn get_dispatch_property_with_two_i4_arguments(
    dispatch: &IDispatch,
    property_name: &str,
    first: i32,
    second: i32,
) -> PlatformResult<IDispatch> {
    // Excel marks `Range.Cells` and collection `Item` inconsistently as
    // property-get or method. Both flags let the server choose the declared
    // member kind without changing argument order.
    let result = invoke_dispatch(
        dispatch,
        property_name,
        windows::Win32::System::Com::DISPATCH_PROPERTYGET
            | windows::Win32::System::Com::DISPATCH_METHOD,
        vec![variant_from_i4(first), variant_from_i4(second)],
        true,
    )?;
    convert_dispatch_result(result, property_name)
}

fn get_variant_property(dispatch: &IDispatch, property_name: &str) -> PlatformResult<ComVariant> {
    invoke_dispatch(
        dispatch,
        property_name,
        windows::Win32::System::Com::DISPATCH_PROPERTYGET,
        Vec::new(),
        true,
    )?
    .ok_or_else(|| {
        runner_protocol_error(format!("Excel property {property_name} returned no value"))
    })
}

fn read_cell_value(
    dispatch: &IDispatch,
    mode: ExcelReadMode,
) -> PlatformResult<(ExcelCellValueType, String)> {
    use windows::Win32::System::Variant::{
        VT_BOOL, VT_BSTR, VT_EMPTY, VT_ERROR, VT_I4, VT_NULL, VT_R8, VariantClear,
    };

    let mut variant = get_variant_property(dispatch, mode.property_name())?;
    // SAFETY: Invoke initialized the VARIANT; fields are read only after checking
    // the tag, and VariantClear runs exactly once below.
    let result = unsafe {
        let inner = &variant.Anonymous.Anonymous;
        match inner.vt {
            VT_EMPTY | VT_NULL => Ok((ExcelCellValueType::Blank, String::new())),
            VT_R8 => {
                let value = inner.Anonymous.dblVal;
                if value.is_finite() {
                    Ok((ExcelCellValueType::Number, value.to_string()))
                } else {
                    Err(runner_protocol_error(
                        "Excel Value2 returned a non-finite number",
                    ))
                }
            }
            VT_I4 => Ok((ExcelCellValueType::Number, inner.Anonymous.lVal.to_string())),
            VT_BOOL => Ok((
                ExcelCellValueType::Boolean,
                if inner.Anonymous.boolVal.0 == 0 {
                    "false".to_owned()
                } else {
                    "true".to_owned()
                },
            )),
            VT_BSTR => {
                let text = inner.Anonymous.bstrVal.to_string();
                if text.is_empty() {
                    Ok((ExcelCellValueType::Blank, text))
                } else {
                    Ok((ExcelCellValueType::Text, text))
                }
            }
            VT_ERROR => Ok((
                ExcelCellValueType::Error,
                excel_error_text(inner.Anonymous.scode)?,
            )),
            _ => Err(runner_protocol_error(format!(
                "Excel cell value used unsupported VARIANT type {}",
                inner.vt.0
            ))),
        }
    };
    // SAFETY: paired with the successful Invoke above.
    unsafe { VariantClear(&raw mut variant) }
        .map_err(|error| crate::error::error_from_hresult(error.code().0, "VariantClear(cell)"))?;
    result
}

fn excel_error_text(scode: i32) -> PlatformResult<String> {
    let code = u32::from_ne_bytes(scode.to_ne_bytes()) & 0xFFFF;
    let text = match code {
        2000 => "#NULL!",
        2007 => "#DIV/0!",
        2015 => "#VALUE!",
        2023 => "#REF!",
        2029 => "#NAME?",
        2036 => "#NUM!",
        2042 => "#N/A",
        _ => {
            return Err(runner_protocol_error(format!(
                "Excel cell returned unknown error code {scode:#010x}"
            )));
        }
    };
    Ok(text.to_owned())
}
