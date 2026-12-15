//! Windows COM implementation of the private save-helper scalar write and Save bridge.
//!
//! Every operation runs on the dedicated Excel STA worker. The only property
//! put is `Range.Value2` with a closed scalar; Save is exposed as a separate
//! command so callers can verify scalar readback before committing the file.
//!
//! Boundaries:
//! - no shadow, digest, receipt, journal, executor, or production Tool surface;
//! - no arbitrary COM member names or formulas.

use super::super::save_helper::{
    ExcelHelperRangeSelector, ExcelResolvedSaveRange, ExcelSaveHelperScalar,
    ExcelSaveHelperScalarReadback, require_resolved_range_match,
};
use super::{
    ComVariant, ExcelReadMode, PlatformResult, WindowsExcelComBackend,
    invoke_method_with_arguments, put_value2_scalar_property, runner_protocol_error,
    variant_from_bool, variant_from_string,
};

pub(super) fn write_save_helper_scalar(
    backend: &WindowsExcelComBackend,
    expected: &ExcelResolvedSaveRange,
    selector: &ExcelHelperRangeSelector,
    scalar: &ExcelSaveHelperScalar,
) -> PlatformResult<ExcelSaveHelperScalarReadback> {
    scalar.validate()?;
    let (range, resolved) =
        super::save_helper::resolve_save_helper_range_dispatch(backend, selector)?;
    require_resolved_range_match(expected, &resolved)?;
    scalar.validate_for_range(resolved.cell_count())?;
    put_value2_scalar_property(&range, variant_from_scalar(scalar))?;
    let application = backend.application.as_ref().ok_or_else(|| {
        runner_protocol_error("Windows Excel backend has no application for Calculate")
    })?;
    invoke_method_with_arguments(application, "Calculate", Vec::new())?;
    let value2 = super::range::read_range_snapshot(&range, ExcelReadMode::Value2)?;
    let formula = super::range::read_range_snapshot(&range, ExcelReadMode::Formula)?;
    ExcelSaveHelperScalarReadback::new(resolved, value2, formula)
}

pub(super) fn save_workbook_for_save_helper(
    backend: &WindowsExcelComBackend,
) -> PlatformResult<()> {
    let workbook = backend
        .workbook
        .as_ref()
        .ok_or_else(|| runner_protocol_error("Windows Excel backend has no open workbook"))?;
    invoke_method_with_arguments(workbook, "Save", Vec::new())
}

fn variant_from_scalar(scalar: &ExcelSaveHelperScalar) -> ComVariant {
    match scalar {
        ExcelSaveHelperScalar::Blank => ComVariant::default(),
        ExcelSaveHelperScalar::Boolean(value) => variant_from_bool(*value),
        ExcelSaveHelperScalar::Number(value) => ComVariant::from(*value),
        ExcelSaveHelperScalar::Text(value) => variant_from_string(value),
    }
}
