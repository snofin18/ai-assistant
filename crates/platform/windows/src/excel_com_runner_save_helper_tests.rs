//! Pure validation tests for save-helper selector, scalar, readback, and resolved-range values.

use super::super::{ExcelCellValueType, ExcelRangeSnapshot, ExcelReadMode, ExcelRuntimeCell};
use super::scalar::{MAX_SAVE_HELPER_SCALAR_TEXT_BYTES, invalid_scalar};
use super::*;

#[test]
fn test_save_helper_selector_canonical_addresses_and_exact_bounds() -> PlatformResult<()> {
    let selector = ExcelHelperRangeSelector::A1 {
        worksheet: ExcelWorksheetSelector::Name("Sheet1".to_owned()),
        start_row: 1,
        start_column: 1,
        end_row: 2,
        end_column: 2,
    };
    selector.validate()?;
    assert_eq!(absolute_a1_address(&selector)?, "$A$1:$B$2");

    let single = ExcelHelperRangeSelector::A1 {
        worksheet: ExcelWorksheetSelector::Ordinal(1),
        start_row: MAX_EXCEL_ROW,
        start_column: MAX_EXCEL_COLUMN,
        end_row: MAX_EXCEL_ROW,
        end_column: MAX_EXCEL_COLUMN,
    };
    single.validate()?;
    assert_eq!(absolute_a1_address(&single)?, "$XFD$1048576");
    Ok(())
}

#[test]
fn test_save_helper_selector_rejects_invalid_names_bounds_and_cell_limit() -> PlatformResult<()> {
    let invalid = [
        ExcelHelperRangeSelector::NamedRange {
            name: String::new(),
            scope: ExcelNamedRangeScope::Workbook,
        },
        ExcelHelperRangeSelector::NamedRange {
            name: "SalesData".to_owned(),
            scope: ExcelNamedRangeScope::Worksheet(String::new()),
        },
        ExcelHelperRangeSelector::A1 {
            worksheet: ExcelWorksheetSelector::Ordinal(0),
            start_row: 1,
            start_column: 1,
            end_row: 1,
            end_column: 1,
        },
        ExcelHelperRangeSelector::A1 {
            worksheet: ExcelWorksheetSelector::Name("Sheet1".to_owned()),
            start_row: 2,
            start_column: 1,
            end_row: 1,
            end_column: 1,
        },
        ExcelHelperRangeSelector::A1 {
            worksheet: ExcelWorksheetSelector::Name("Sheet1".to_owned()),
            start_row: 1,
            start_column: 1,
            end_row: 4097,
            end_column: 1,
        },
    ];
    for selector in invalid {
        let error = selector
            .validate()
            .err()
            .ok_or_else(|| invalid_selector("invalid selector was accepted"))?;
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }
    Ok(())
}

#[test]
fn test_resolved_save_range_derives_canonical_metrics_and_rejects_over_bound() -> PlatformResult<()>
{
    let maximum = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 64, 64)?;
    assert_eq!(maximum.a1_address(), "$A$1:$BL$64");
    assert_eq!(maximum.end_row(), 64);
    assert_eq!(maximum.end_column(), 64);
    assert_eq!(maximum.cell_count(), 4096);

    let invalid = [
        ExcelResolvedSaveRange::new(String::new(), 1, 1, 1, 1),
        ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 0, 1),
        ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 4097, 1),
        ExcelResolvedSaveRange::new("Sheet1".to_owned(), MAX_EXCEL_ROW, 1, 2, 1),
    ];
    for result in invalid {
        let error = result
            .err()
            .ok_or_else(|| invalid_selector("invalid resolved range was accepted"))?;
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }
    Ok(())
}

#[test]
fn test_save_helper_expected_resolved_range_requires_exact_match() -> PlatformResult<()> {
    let expected = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 2, 2)?;
    require_resolved_range_match(&expected, &expected.clone())?;
    let changed = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 1, 2)?;
    let error = require_resolved_range_match(&expected, &changed)
        .err()
        .ok_or_else(|| invalid_selector("mismatched resolved range was accepted"))?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    Ok(())
}

fn snapshot(
    mode: ExcelReadMode,
    rows: u32,
    columns: u32,
    address: &str,
) -> PlatformResult<ExcelRangeSnapshot> {
    let mut cells = Vec::new();
    for row in 1..=rows {
        for column in 1..=columns {
            cells.push(ExcelRuntimeCell::new(
                row,
                column,
                ExcelCellValueType::Number,
                "1".to_owned(),
            )?);
        }
    }
    ExcelRangeSnapshot::new(address.to_owned(), rows, columns, mode, cells)
}

#[test]
fn test_save_helper_scalar_accepts_closed_values_and_rejects_invalid_values() -> PlatformResult<()>
{
    for scalar in [
        ExcelSaveHelperScalar::Blank,
        ExcelSaveHelperScalar::Boolean(true),
        ExcelSaveHelperScalar::Number(-1.25),
        ExcelSaveHelperScalar::Text("TASK-458".to_owned()),
        ExcelSaveHelperScalar::Text("a".repeat(MAX_SAVE_HELPER_SCALAR_TEXT_BYTES)),
    ] {
        scalar.validate()?;
    }
    let invalid = [
        ExcelSaveHelperScalar::Number(f64::NAN),
        ExcelSaveHelperScalar::Number(f64::INFINITY),
        ExcelSaveHelperScalar::Text(String::new()),
        ExcelSaveHelperScalar::Text("left\0right".to_owned()),
        ExcelSaveHelperScalar::Text("=SUM(A1:A2)".to_owned()),
        ExcelSaveHelperScalar::Text("\u{200B}+1".to_owned()),
        ExcelSaveHelperScalar::Text("a".repeat(MAX_SAVE_HELPER_SCALAR_TEXT_BYTES + 1)),
    ];
    for scalar in invalid {
        let error = scalar
            .validate()
            .err()
            .ok_or_else(|| invalid_scalar("invalid scalar was accepted"))?;
        assert_eq!(error.code(), ErrorCode::ToolInvalidArgs);
    }
    Ok(())
}

#[test]
fn test_save_helper_scalar_validates_aggregate_range_readback_bound() -> PlatformResult<()> {
    let cell_count = 4;
    let exact_bound =
        ExcelSaveHelperScalar::Text("a".repeat(MAX_SAVE_HELPER_SCALAR_TEXT_BYTES / cell_count));
    exact_bound.validate_for_range(4)?;
    ExcelSaveHelperScalar::Text("a".repeat(MAX_SAVE_HELPER_SCALAR_TEXT_BYTES))
        .validate_for_range(1)?;
    let over_bound =
        ExcelSaveHelperScalar::Text("a".repeat(MAX_SAVE_HELPER_SCALAR_TEXT_BYTES / cell_count + 1))
            .validate_for_range(4)
            .err()
            .ok_or_else(|| invalid_scalar("aggregate readback over-bound scalar was accepted"))?;
    assert_eq!(over_bound.code(), ErrorCode::ToolInvalidArgs);
    Ok(())
}

#[test]
fn test_save_helper_readback_validates_mode_shape_and_address() -> PlatformResult<()> {
    let resolved = ExcelResolvedSaveRange::new("Sheet1".to_owned(), 1, 1, 2, 2)?;
    let value2 = snapshot(ExcelReadMode::Value2, 2, 2, "$A$1:$B$2")?;
    let formula = snapshot(ExcelReadMode::Formula, 2, 2, "$A$1:$B$2")?;
    let readback =
        ExcelSaveHelperScalarReadback::new(resolved.clone(), value2.clone(), formula.clone())?;
    assert_eq!(readback.resolved_range(), &resolved);
    assert_eq!(readback.value2(), &value2);
    assert_eq!(readback.formula(), &formula);

    let invalid = [
        ExcelSaveHelperScalarReadback::new(resolved.clone(), formula.clone(), formula.clone()),
        ExcelSaveHelperScalarReadback::new(resolved.clone(), value2.clone(), value2.clone()),
        ExcelSaveHelperScalarReadback::new(
            resolved.clone(),
            snapshot(ExcelReadMode::Value2, 1, 2, "$A$1:$B$1")?,
            formula,
        ),
        ExcelSaveHelperScalarReadback::new(
            resolved.clone(),
            value2,
            snapshot(ExcelReadMode::Formula, 2, 2, "$C$1:$D$2")?,
        ),
        ExcelSaveHelperScalarReadback::new(
            resolved,
            snapshot(ExcelReadMode::Value2, 2, 2, "$C$1:$D$2")?,
            snapshot(ExcelReadMode::Formula, 2, 2, "$C$1:$D$2")?,
        ),
    ];
    for result in invalid {
        let error = result
            .err()
            .ok_or_else(|| invalid_selector("invalid readback was accepted"))?;
        assert_eq!(error.code(), ErrorCode::VerifyFailed);
    }
    Ok(())
}
