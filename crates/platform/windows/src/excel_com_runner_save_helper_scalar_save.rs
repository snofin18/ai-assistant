//! Private save-helper scalar-save orchestration.
//!
//! Responsibilities:
//! - validate a closed scalar-save request before any backend side effect;
//! - execute the ADR-0120 save order through a narrow private backend port;
//! - verify scalar Value2 readback and compute canonical row-major readback digests;
//! - return a bounded typed receipt containing layered metadata/file/readback evidence.
//!
//! Boundaries:
//! - no COM pointer, shadow path, cell body, JSON rendering, journal, or Tool surface;
//! - no implicit Save; failures stop at the first unsuccessful step and preserve the shadow;
//! - this module does not wire `ControlSession`, the helper binary, or a real Excel backend.
//!
//! Invariants:
//! 1. request id, canonical local `.xlsx`, selector, scalar, and `(0, 3s]` timeout are
//!    validated before the first backend call;
//! 2. every fingerprint/digest field has `sha256:<64 lowercase hex>` shape;
//! 3. post-save success requires scalar readback, Save, stable post-save file digest,
//!    post metadata fingerprint, and retained pre-save shadow verification;
//! 4. readback cells are validated as exact row-major coordinates before hashing.

use std::cmp::Ordering;
use std::path::Path;
use std::time::Duration;

use assistant_platform_api::{ErrorCode, Fingerprint, PlatformError, PlatformResult};

use super::super::{
    ExcelCellValueType, ExcelRangeSnapshot, ExcelReadMode, ExcelRuntimeCell,
    ExcelWorksheetSelector, MAX_EXCEL_RANGE_CELLS,
};
use super::{
    ExcelHelperRangeSelector, ExcelResolvedSaveRange, ExcelSaveHelperScalar,
    ExcelSaveHelperScalarReadback, absolute_a1_address,
};
use crate::digest::sha256_bytes_fingerprint;
use crate::excel_save_helper_shadow::{
    ExcelSaveHelperShadowEvidence, ExcelSaveHelperShadowStore, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT,
    validate_save_helper_request_id,
};

#[path = "excel_com_runner_save_helper_scalar_save_receipt_json.rs"]
mod receipt_json;
#[path = "excel_com_runner_save_helper_scalar_save_types.rs"]
mod types;

pub use receipt_json::encode_excel_save_helper_save_receipt_json;
use types::invalid_request;
pub use types::{
    ExcelSaveHelperSaveRange, ExcelSaveHelperScalarSaveBackend, ExcelSaveHelperScalarSaveReceipt,
    ExcelSaveHelperScalarSaveRequest,
};

const READBACK_DIGEST_DOMAIN: &[u8] = b"ai-assistant/excel-save-helper/readback/v1\0";

struct SavePrefixEvidence {
    resolved: ExcelResolvedSaveRange,
    resolved_range: ExcelSaveHelperSaveRange,
    workbook_fingerprint_before: Fingerprint,
    shadow_id: String,
    pre_file_sha256: Fingerprint,
    shadow_file_sha256: Fingerprint,
}

struct SavePostfixEvidence {
    workbook_fingerprint_after: Fingerprint,
    post_file_sha256: Fingerprint,
    saved_at_utc: u64,
}

/// Executes one closed scalar-save request in ADR-0120 order.
///
/// Validation and timeout checks run before the first backend call. The retained
/// shadow is verified before Save and re-read after post-save evidence; failures
/// never delete it and never return a receipt.
///
/// # Errors
///
/// Returns `ToolInvalidArgs` for invalid request/timeout inputs, `VerifyFailed`
/// for range/readback/digest/shadow inconsistencies, and otherwise preserves the
/// backend's typed failure unchanged.
pub fn execute_save_helper_scalar_save<B>(
    request_id: &str,
    request: &ExcelSaveHelperScalarSaveRequest,
    backend: &mut B,
    shadows: &mut ExcelSaveHelperShadowStore,
    post_save_digest_timeout: Duration,
) -> PlatformResult<ExcelSaveHelperScalarSaveReceipt>
where
    B: ExcelSaveHelperScalarSaveBackend + ?Sized,
{
    validate_save_helper_request_id(request_id)?;
    validate_digest_timeout(post_save_digest_timeout)?;

    let prefix = capture_save_prefix(request_id, request, backend, shadows)?;
    let readback = backend.write_scalar(&prefix.resolved, request.selector(), request.scalar())?;
    let (value2_sha256, formula_sha256) =
        verify_and_hash_readback(request.scalar(), &prefix.resolved, &readback)?;

    backend.save_workbook()?;
    let postfix = capture_save_postfix(backend, shadows, &prefix, post_save_digest_timeout)?;

    Ok(ExcelSaveHelperScalarSaveReceipt {
        receipt_id: request_id.to_owned(),
        workbook_path: request.workbook_path().to_owned(),
        resolved_range: prefix.resolved_range,
        scalar_kind: scalar_kind(request.scalar()),
        scalar_readback_verified: true,
        workbook_fingerprint_before: prefix.workbook_fingerprint_before,
        workbook_fingerprint_after: postfix.workbook_fingerprint_after,
        pre_file_sha256: prefix.pre_file_sha256,
        post_file_sha256: postfix.post_file_sha256,
        shadow_id: prefix.shadow_id,
        shadow_file_sha256: prefix.shadow_file_sha256,
        value2_sha256,
        formula_sha256,
        saved_at_utc: postfix.saved_at_utc,
    })
}

fn capture_save_prefix<B>(
    request_id: &str,
    request: &ExcelSaveHelperScalarSaveRequest,
    backend: &mut B,
    shadows: &mut ExcelSaveHelperShadowStore,
) -> PlatformResult<SavePrefixEvidence>
where
    B: ExcelSaveHelperScalarSaveBackend + ?Sized,
{
    backend.verify_owned_excel_identity()?;
    let resolved = backend.resolve_range(request.selector())?;
    let resolved_range = receipt_range(request.selector(), &resolved)?;
    request.scalar().validate_for_range(resolved.cell_count())?;
    let workbook_fingerprint_before = parse_fingerprint(
        "Excel save-helper metadata fingerprint before save",
        backend.workbook_fingerprint()?,
    )?;
    let shadow = shadows.capture(request_id, Path::new(request.workbook_path()))?;
    let (pre_file_sha256, shadow_file_sha256) = shadow_fingerprints(&shadow)?;
    Ok(SavePrefixEvidence {
        resolved,
        resolved_range,
        workbook_fingerprint_before,
        shadow_id: shadow.shadow_id().to_owned(),
        pre_file_sha256,
        shadow_file_sha256,
    })
}

fn verify_and_hash_readback(
    scalar: &ExcelSaveHelperScalar,
    expected: &ExcelResolvedSaveRange,
    readback: &ExcelSaveHelperScalarReadback,
) -> PlatformResult<(Fingerprint, Fingerprint)> {
    if readback.resolved_range() != expected {
        return Err(verify_failed(
            "Excel save-helper readback resolved range differs from the expected range",
        ));
    }
    if readback.value2().address() != expected.a1_address()
        || readback.formula().address() != expected.a1_address()
    {
        return Err(verify_failed(
            "Excel save-helper readback address is not canonical",
        ));
    }
    verify_scalar_readback(scalar, readback)?;
    let value2 = canonical_readback_sha256(readback.value2(), ExcelReadMode::Value2)?;
    let formula = canonical_readback_sha256(readback.formula(), ExcelReadMode::Formula)?;
    Ok((value2, formula))
}

fn capture_save_postfix<B>(
    backend: &mut B,
    shadows: &ExcelSaveHelperShadowStore,
    prefix: &SavePrefixEvidence,
    post_save_digest_timeout: Duration,
) -> PlatformResult<SavePostfixEvidence>
where
    B: ExcelSaveHelperScalarSaveBackend + ?Sized,
{
    let post_file_sha256 = parse_fingerprint(
        "Excel save-helper stable post-save file digest",
        backend.read_stable_post_save_file_sha256(post_save_digest_timeout)?,
    )?;
    let workbook_fingerprint_after = parse_fingerprint(
        "Excel save-helper metadata fingerprint after save",
        backend.workbook_fingerprint()?,
    )?;
    let retained_shadow = shadows.verify_retained(&prefix.shadow_id)?;
    let (retained_pre, retained_shadow_digest) = shadow_fingerprints(&retained_shadow)?;
    if retained_pre != prefix.pre_file_sha256
        || retained_shadow_digest != prefix.shadow_file_sha256
        || retained_shadow_digest != prefix.pre_file_sha256
    {
        return Err(verify_failed(
            "Excel save-helper retained shadow evidence changed after Save",
        ));
    }
    let saved_at_utc = backend.unix_time_seconds()?;
    Ok(SavePostfixEvidence {
        workbook_fingerprint_after,
        post_file_sha256,
        saved_at_utc,
    })
}

fn receipt_range(
    selector: &ExcelHelperRangeSelector,
    resolved: &ExcelResolvedSaveRange,
) -> PlatformResult<ExcelSaveHelperSaveRange> {
    validate_resolved_range_metrics(resolved)?;
    match selector {
        ExcelHelperRangeSelector::A1 { worksheet, .. } => {
            a1_receipt_range(selector, worksheet, resolved)
        }
        ExcelHelperRangeSelector::NamedRange { name, scope } => {
            Ok(ExcelSaveHelperSaveRange::NamedRange {
                name: name.clone(),
                scope: scope.clone(),
                a1_address: resolved.a1_address().to_owned(),
                rows: resolved.rows(),
                columns: resolved.columns(),
                cell_count: resolved.cell_count(),
            })
        }
    }
}

fn validate_resolved_range_metrics(resolved: &ExcelResolvedSaveRange) -> PlatformResult<()> {
    let expected_cells = u64::from(resolved.rows())
        .checked_mul(u64::from(resolved.columns()))
        .ok_or_else(|| verify_failed("Excel save-helper resolved cell count overflowed"))?;
    if resolved.rows() == 0
        || resolved.columns() == 0
        || expected_cells != u64::from(resolved.cell_count())
        || resolved.cell_count() > u32::try_from(MAX_EXCEL_RANGE_CELLS).unwrap_or(u32::MAX)
    {
        return Err(verify_failed(
            "Excel save-helper resolved range metrics are inconsistent",
        ));
    }
    Ok(())
}

fn a1_receipt_range(
    selector: &ExcelHelperRangeSelector,
    worksheet: &ExcelWorksheetSelector,
    resolved: &ExcelResolvedSaveRange,
) -> PlatformResult<ExcelSaveHelperSaveRange> {
    let (rows, columns, address) = a1_selector_metrics(selector)?;
    if rows != resolved.rows() || columns != resolved.columns() || address != resolved.a1_address()
    {
        return Err(verify_failed(
            "Excel save-helper live A1 range differs from the declared selector",
        ));
    }
    if let ExcelWorksheetSelector::Name(name) = worksheet
        && name != resolved.worksheet_name()
    {
        return Err(verify_failed(
            "Excel save-helper resolved worksheet differs from the requested worksheet",
        ));
    }
    Ok(ExcelSaveHelperSaveRange::A1 {
        worksheet: worksheet.clone(),
        a1_address: resolved.a1_address().to_owned(),
        rows: resolved.rows(),
        columns: resolved.columns(),
        cell_count: resolved.cell_count(),
    })
}

fn a1_selector_metrics(selector: &ExcelHelperRangeSelector) -> PlatformResult<(u32, u32, String)> {
    let ExcelHelperRangeSelector::A1 {
        start_row,
        start_column,
        end_row,
        end_column,
        ..
    } = selector
    else {
        return Err(verify_failed(
            "Excel save-helper named selector has no A1 metrics",
        ));
    };
    let rows = end_row
        .checked_sub(*start_row)
        .and_then(|difference| difference.checked_add(1))
        .ok_or_else(|| verify_failed("Excel save-helper A1 row bounds are inconsistent"))?;
    let columns = end_column
        .checked_sub(*start_column)
        .and_then(|difference| difference.checked_add(1))
        .ok_or_else(|| verify_failed("Excel save-helper A1 column bounds are inconsistent"))?;
    Ok((rows, columns, absolute_a1_address(selector)?))
}

fn verify_scalar_readback(
    scalar: &ExcelSaveHelperScalar,
    readback: &ExcelSaveHelperScalarReadback,
) -> PlatformResult<()> {
    validate_snapshot_layout(readback.value2(), ExcelReadMode::Value2)?;
    validate_snapshot_layout(readback.formula(), ExcelReadMode::Formula)?;
    let value2_cells = readback.value2().cells();
    let formula_cells = readback.formula().cells();
    if value2_cells.len() != formula_cells.len() {
        return Err(verify_failed(
            "Excel save-helper Value2 and Formula readback lengths differ",
        ));
    }
    for (value2, formula) in value2_cells.iter().zip(formula_cells.iter()) {
        if !scalar_cell_matches(scalar, value2, formula) {
            return Err(verify_failed(
                "Excel save-helper scalar readback does not match the requested scalar",
            ));
        }
    }
    Ok(())
}

fn scalar_cell_matches(
    scalar: &ExcelSaveHelperScalar,
    value2: &ExcelRuntimeCell,
    formula: &ExcelRuntimeCell,
) -> bool {
    match scalar {
        ExcelSaveHelperScalar::Blank => is_blank_cell(value2) && is_blank_cell(formula),
        ExcelSaveHelperScalar::Boolean(expected) => is_boolean_cell(value2, *expected),
        ExcelSaveHelperScalar::Number(expected) => is_number_cell(value2, *expected),
        ExcelSaveHelperScalar::Text(expected) => is_text_cell(value2, formula, expected),
    }
}

fn is_blank_cell(cell: &ExcelRuntimeCell) -> bool {
    cell.value_type() == ExcelCellValueType::Blank && cell.value_text().is_empty()
}

fn is_boolean_cell(cell: &ExcelRuntimeCell, expected: bool) -> bool {
    cell.value_type() == ExcelCellValueType::Boolean
        && cell.value_text() == if expected { "true" } else { "false" }
}

fn is_number_cell(cell: &ExcelRuntimeCell, expected: f64) -> bool {
    cell.value_type() == ExcelCellValueType::Number
        && cell.value_text().parse::<f64>().is_ok_and(|actual| {
            actual.is_finite() && actual.partial_cmp(&expected) == Some(Ordering::Equal)
        })
}

fn is_text_cell(value2: &ExcelRuntimeCell, formula: &ExcelRuntimeCell, expected: &str) -> bool {
    value2.value_type() == ExcelCellValueType::Text
        && value2.value_text() == expected
        && formula.value_type() == ExcelCellValueType::Text
        && !looks_like_formula_property(formula.value_text())
}

fn looks_like_formula_property(text: &str) -> bool {
    text.chars()
        .find(|character| !character.is_whitespace() && !character.is_control())
        .is_some_and(|character| matches!(character, '=' | '+' | '-' | '@'))
}

fn canonical_readback_sha256(
    snapshot: &ExcelRangeSnapshot,
    mode: ExcelReadMode,
) -> PlatformResult<Fingerprint> {
    validate_snapshot_layout(snapshot, mode)?;
    let mut material = Vec::new();
    material.extend_from_slice(READBACK_DIGEST_DOMAIN);
    let mode_material: &[u8] = match mode {
        ExcelReadMode::Value2 => b"value2\0",
        ExcelReadMode::Formula => b"formula\0",
        ExcelReadMode::Text => {
            return Err(verify_failed(
                "Excel save-helper readback digest only accepts Value2 or Formula",
            ));
        }
    };
    material.extend_from_slice(mode_material);
    append_length_prefixed(&mut material, snapshot.address().as_bytes())?;
    material.extend_from_slice(&snapshot.rows().to_be_bytes());
    material.extend_from_slice(&snapshot.columns().to_be_bytes());
    for cell in snapshot.cells() {
        material.push(cell_type_tag(cell.value_type()));
        append_length_prefixed(&mut material, cell.value_text().as_bytes())?;
    }
    parse_fingerprint(
        "Excel save-helper canonical readback digest",
        sha256_bytes_fingerprint(&material),
    )
}

fn validate_snapshot_layout(
    snapshot: &ExcelRangeSnapshot,
    expected_mode: ExcelReadMode,
) -> PlatformResult<()> {
    if snapshot.mode() != expected_mode || snapshot.rows() == 0 || snapshot.columns() == 0 {
        return Err(verify_failed(
            "Excel save-helper readback mode or dimensions are invalid",
        ));
    }
    let expected = u64::from(snapshot.rows())
        .checked_mul(u64::from(snapshot.columns()))
        .ok_or_else(|| verify_failed("Excel save-helper readback cell count overflowed"))?;
    if expected != u64::try_from(snapshot.cells().len()).unwrap_or(u64::MAX) {
        return Err(verify_failed(
            "Excel save-helper readback cell count is inconsistent",
        ));
    }
    let columns = u64::from(snapshot.columns());
    for (index, cell) in snapshot.cells().iter().enumerate() {
        let index = u64::try_from(index)
            .map_err(|_| verify_failed("Excel save-helper readback index overflowed"))?;
        let row = u32::try_from(index / columns + 1)
            .map_err(|_| verify_failed("Excel save-helper readback row overflowed"))?;
        let column = u32::try_from(index % columns + 1)
            .map_err(|_| verify_failed("Excel save-helper readback column overflowed"))?;
        if cell.row() != row || cell.column() != column {
            return Err(verify_failed(
                "Excel save-helper readback is not in exact row-major order",
            ));
        }
    }
    Ok(())
}

fn append_length_prefixed(material: &mut Vec<u8>, bytes: &[u8]) -> PlatformResult<()> {
    let length = u64::try_from(bytes.len())
        .map_err(|_| verify_failed("Excel save-helper readback length overflowed"))?;
    material.extend_from_slice(&length.to_be_bytes());
    material.extend_from_slice(bytes);
    Ok(())
}

const fn cell_type_tag(value_type: ExcelCellValueType) -> u8 {
    match value_type {
        ExcelCellValueType::Blank => 0,
        ExcelCellValueType::Number => 1,
        ExcelCellValueType::Text => 2,
        ExcelCellValueType::Boolean => 3,
        ExcelCellValueType::Error => 4,
    }
}

const fn scalar_kind(scalar: &ExcelSaveHelperScalar) -> &'static str {
    match scalar {
        ExcelSaveHelperScalar::Blank => "blank",
        ExcelSaveHelperScalar::Boolean(_) => "boolean",
        ExcelSaveHelperScalar::Number(_) => "number",
        ExcelSaveHelperScalar::Text(_) => "text",
    }
}

fn shadow_fingerprints(
    evidence: &ExcelSaveHelperShadowEvidence,
) -> PlatformResult<(Fingerprint, Fingerprint)> {
    let pre = parse_fingerprint(
        "Excel save-helper pre-save file digest",
        evidence.pre_file_sha256().to_owned(),
    )?;
    let shadow = parse_fingerprint(
        "Excel save-helper shadow file digest",
        evidence.shadow_file_sha256().to_owned(),
    )?;
    if pre != shadow {
        return Err(verify_failed(
            "Excel save-helper shadow digest differs from the pre-save file digest",
        ));
    }
    Ok((pre, shadow))
}

fn validate_digest_timeout(timeout: Duration) -> PlatformResult<()> {
    if timeout.is_zero() || timeout > MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT {
        return Err(invalid_request(
            "Excel save-helper post-save digest timeout must be in (0, 3s]",
        ));
    }
    Ok(())
}

fn parse_fingerprint(context: &str, value: String) -> PlatformResult<Fingerprint> {
    Fingerprint::parse(value)
        .map_err(|_| verify_failed(format!("{context} must be sha256:<64 lowercase hex>")))
}

fn verify_failed(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::VerifyFailed, message)
}

#[cfg(test)]
#[path = "excel_com_runner_save_helper_scalar_save_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "excel_com_runner_save_helper_scalar_save_receipt_json_tests.rs"]
mod receipt_json_tests;
