//! Pure validation tests for save-helper selector and resolved-range values.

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
