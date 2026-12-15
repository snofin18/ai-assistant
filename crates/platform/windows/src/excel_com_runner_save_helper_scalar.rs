//! Closed scalar and readback values for the private Excel save helper.
//!
//! Responsibilities:
//! - enforce ADR-0120 scalar bounds before COM dispatch;
//! - validate Value2/Formula readback mode, shape, and address consistency.
//!
//! Boundaries:
//! - no COM calls, workbook writes, shadow, digest, receipt, or Tool surface.

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::super::{ExcelRangeSnapshot, ExcelReadMode, MAX_EXCEL_RANGE_BYTES};
use super::ExcelResolvedSaveRange;

pub(super) const MAX_SAVE_HELPER_SCALAR_TEXT_BYTES: usize = 262_144;

/// Closed scalar value accepted by the private save-helper write bridge.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
pub enum ExcelSaveHelperScalar {
    /// Clear the resolved range with an empty VALUE.
    Blank,
    /// Assign a boolean literal.
    Boolean(bool),
    /// Assign a finite IEEE-754 number.
    Number(f64),
    /// Assign non-empty bounded literal text; formula-looking text is rejected.
    Text(String),
}

impl ExcelSaveHelperScalar {
    pub(crate) fn validate(&self) -> PlatformResult<()> {
        match self {
            Self::Number(value) if !value.is_finite() => Err(invalid_scalar(
                "Excel save-helper scalar number must be finite",
            )),
            Self::Text(value)
                if value.is_empty()
                    || value.len() > MAX_SAVE_HELPER_SCALAR_TEXT_BYTES
                    || value.contains('\0')
                    || looks_like_formula(value) =>
            {
                Err(invalid_scalar(
                    "Excel save-helper text scalar is empty, NUL/formula-like, or exceeds 256 KiB",
                ))
            }
            Self::Blank | Self::Boolean(_) | Self::Number(_) | Self::Text(_) => Ok(()),
        }
    }

    pub(crate) fn validate_for_range(&self, cell_count: u32) -> PlatformResult<()> {
        self.validate()?;
        if cell_count == 0 {
            return Err(invalid_scalar(
                "Excel save-helper scalar target cell count must be positive",
            ));
        }
        if let Self::Text(value) = self {
            let cell_count = usize::try_from(cell_count).map_err(|_| {
                invalid_scalar("Excel save-helper scalar cell count does not fit usize")
            })?;
            let readback_bytes = value.len().checked_mul(cell_count).ok_or_else(|| {
                invalid_scalar("Excel save-helper scalar aggregate readback size overflowed")
            })?;
            if readback_bytes > MAX_EXCEL_RANGE_BYTES {
                return Err(invalid_scalar(
                    "Excel save-helper scalar aggregate readback exceeds 256 KiB",
                ));
            }
        }
        Ok(())
    }
}

/// Closed Value2/Formula readback for one save-helper scalar write.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelSaveHelperScalarReadback {
    resolved_range: ExcelResolvedSaveRange,
    value2: ExcelRangeSnapshot,
    formula: ExcelRangeSnapshot,
}

impl ExcelSaveHelperScalarReadback {
    pub(crate) fn new(
        resolved_range: ExcelResolvedSaveRange,
        value2: ExcelRangeSnapshot,
        formula: ExcelRangeSnapshot,
    ) -> PlatformResult<Self> {
        if value2.mode() != ExcelReadMode::Value2
            || formula.mode() != ExcelReadMode::Formula
            || value2.rows() != resolved_range.rows()
            || value2.columns() != resolved_range.columns()
            || formula.rows() != resolved_range.rows()
            || formula.columns() != resolved_range.columns()
            || value2.address() != formula.address()
            || !value2
                .address()
                .eq_ignore_ascii_case(resolved_range.a1_address())
        {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "Excel save-helper readback shape, mode, or address is inconsistent",
            ));
        }
        Ok(Self {
            resolved_range,
            value2,
            formula,
        })
    }

    /// Resolved single-rectangle range that was written and read back.
    #[must_use]
    pub const fn resolved_range(&self) -> &ExcelResolvedSaveRange {
        &self.resolved_range
    }

    /// Row-major `.Value2` snapshot for the resolved range.
    #[must_use]
    pub const fn value2(&self) -> &ExcelRangeSnapshot {
        &self.value2
    }

    /// Row-major `.Formula` snapshot for the resolved range.
    #[must_use]
    pub const fn formula(&self) -> &ExcelRangeSnapshot {
        &self.formula
    }
}

pub(super) fn invalid_scalar(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}

fn looks_like_formula(value: &str) -> bool {
    value
        .chars()
        .find(|character| {
            !is_default_ignorable(*character)
                && !character.is_whitespace()
                && !character.is_control()
        })
        .is_some_and(|character| matches!(character, '=' | '+' | '-' | '@'))
}

const fn is_default_ignorable(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFF8}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}
