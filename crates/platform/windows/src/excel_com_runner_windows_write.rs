//! Windows-only implementation of the test-only Excel write calibration.
//!
//! Every method here executes on the dedicated Excel STA worker. The only
//! property put is the closed scalar assignment to `Range.Value2`; arbitrary
//! member names, formulas, and COM values are not accepted.

use super::super::{ExcelScalarValue, ExcelWriteAcceptanceRequest};
use super::{
    ComVariant, ErrorCode, ExcelRangeSelector, ExcelWorksheetSelector, PlatformError,
    PlatformResult, WindowsExcelComBackend, get_dispatch_property,
    get_dispatch_property_with_i4_argument, get_dispatch_property_with_string_argument,
    invoke_method_with_arguments, put_value2_scalar_property, runner_protocol_error,
    variant_from_bool, variant_from_string,
};

impl WindowsExcelComBackend {
    pub(super) fn execute_write_acceptance_request(
        &mut self,
        request: &ExcelWriteAcceptanceRequest,
    ) -> PlatformResult<()> {
        match request {
            ExcelWriteAcceptanceRequest::OpenWritable { path } => self.open_workbook(path, false),
            ExcelWriteAcceptanceRequest::WriteScalar {
                selector, scalar, ..
            } => {
                scalar.validate()?;
                let range = self.resolve_range(selector)?;
                put_value2_scalar_property(&range, variant_from_scalar(scalar))
            }
            ExcelWriteAcceptanceRequest::Recalculate { .. } => {
                let application = self.application.as_ref().ok_or_else(|| {
                    runner_protocol_error("Windows Excel backend has no application")
                })?;
                invoke_method_with_arguments(application, "Calculate", Vec::new())
            }
            ExcelWriteAcceptanceRequest::Save { .. } => {
                let workbook = self.workbook.as_ref().ok_or_else(|| {
                    runner_protocol_error("Windows Excel backend has no open workbook")
                })?;
                invoke_method_with_arguments(workbook, "Save", Vec::new())
            }
        }
    }

    fn resolve_range(
        &self,
        selector: &ExcelRangeSelector,
    ) -> PlatformResult<windows::Win32::System::Com::IDispatch> {
        let application = self
            .application
            .as_ref()
            .ok_or_else(|| runner_protocol_error("Windows Excel backend has no application"))?;
        let workbook = self
            .workbook
            .as_ref()
            .ok_or_else(|| runner_protocol_error("Windows Excel backend has no open workbook"))?;
        match selector {
            ExcelRangeSelector::NamedRange(name) => {
                get_dispatch_property_with_string_argument(application, "Range", name)
            }
            ExcelRangeSelector::A1 { worksheet, .. } => {
                let worksheets = get_dispatch_property(workbook, "Worksheets")?;
                let worksheet = match worksheet {
                    ExcelWorksheetSelector::Name(name) => {
                        get_dispatch_property_with_string_argument(&worksheets, "Item", name)?
                    }
                    ExcelWorksheetSelector::Ordinal(ordinal) => {
                        let ordinal = i32::try_from(*ordinal).map_err(|_| {
                            PlatformError::new(
                                ErrorCode::ToolInvalidArgs,
                                "worksheet ordinal does not fit i32",
                            )
                        })?;
                        get_dispatch_property_with_i4_argument(&worksheets, "Item", ordinal)?
                    }
                };
                let address = super::super::api::range_address(selector)?;
                get_dispatch_property_with_string_argument(&worksheet, "Range", &address)
            }
        }
    }
}

fn variant_from_scalar(scalar: &ExcelScalarValue) -> ComVariant {
    match scalar {
        ExcelScalarValue::Blank => ComVariant::default(),
        ExcelScalarValue::Boolean(value) => variant_from_bool(*value),
        ExcelScalarValue::Number(value) => ComVariant::from(*value),
        ExcelScalarValue::Text(value) => variant_from_string(value),
    }
}
