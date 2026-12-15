//! Closed VARIANT constructors and collection helpers for Excel COM.

use std::mem::ManuallyDrop;

use super::{
    ComVariant, ErrorCode, PlatformError, PlatformResult, get_i4_property, member_dispatch_id,
    runner_protocol_error,
};

pub(super) fn variant_from_string(value: &str) -> ComVariant {
    use windows::Win32::System::Variant::VARIANT;
    use windows::core::BSTR;

    VARIANT::from(BSTR::from(value))
}

pub(super) fn variant_from_i4(value: i32) -> ComVariant {
    windows::Win32::System::Variant::VARIANT::from(value)
}

pub(super) fn variant_from_bool(value: bool) -> ComVariant {
    windows::Win32::System::Variant::VARIANT::from(value)
}

pub(super) fn put_value2_scalar_property(
    dispatch: &windows::Win32::System::Com::IDispatch,
    value: ComVariant,
) -> PlatformResult<()> {
    use windows::Win32::System::Com::{DISPATCH_PROPERTYPUT, DISPPARAMS};
    use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
    use windows::Win32::System::Variant::VariantClear;

    let dispatch_id = member_dispatch_id(dispatch, "Value2")?;
    // VARIANT owns a Drop implementation. Suppress it while the explicit
    // VariantClear below enforces exactly one cleanup on success and failure.
    let mut value = ManuallyDrop::new(value);
    let mut named_argument = DISPID_PROPERTYPUT;
    let parameters = DISPPARAMS {
        rgvarg: &raw mut *value,
        rgdispidNamedArgs: &raw mut named_argument,
        cArgs: 1,
        cNamedArgs: 1,
    };
    // SAFETY: the dispatch id, value, and named DISPID live for the synchronous
    // Invoke call. No result VARIANT is requested.
    let invoke_result = unsafe {
        dispatch.Invoke(
            dispatch_id,
            &windows::core::GUID::zeroed(),
            0,
            DISPATCH_PROPERTYPUT,
            &raw const parameters,
            None,
            None,
            None,
        )
    };
    // SAFETY: the VARIANT was initialized above and is cleared exactly once.
    let clear_result = unsafe { VariantClear(&raw mut *value) };
    match (invoke_result, clear_result) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) => Err(crate::error::error_from_hresult(
            error.code().0,
            "IDispatch.Invoke(Value2=scalar)",
        )),
        (Ok(()), Err(error)) => Err(crate::error::error_from_hresult(
            error.code().0,
            "VariantClear(scalar property put)",
        )),
        (Err(invoke_error), Err(clear_error)) => Err(PlatformError::new(
            ErrorCode::Fatal,
            format!(
                "IDispatch.Invoke(Value2=scalar) failed: {invoke_error}; VariantClear also failed: {clear_error}"
            ),
        )),
    }
}

pub(super) fn collection_count(
    dispatch: &windows::Win32::System::Com::IDispatch,
    collection_name: &str,
) -> PlatformResult<usize> {
    let count = get_i4_property(dispatch, "Count")?;
    usize::try_from(count).map_err(|_| {
        runner_protocol_error(format!("Excel {collection_name}.Count did not fit usize"))
    })
}
