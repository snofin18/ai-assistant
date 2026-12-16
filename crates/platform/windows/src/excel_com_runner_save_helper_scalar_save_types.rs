//! Closed request, backend port, and receipt types for save-helper scalar saves.
//!
//! Responsibilities:
//! - validate closed scalar-save requests before backend dispatch;
//! - expose the narrow private backend port and typed receipt accessors;
//! - enforce ADR-0120 fingerprint shapes and bound receipt metadata.
//!
//! Boundaries:
//! - no COM call, shadow store, digest computation, journal, JSON rendering, or Tool surface.

use std::path::Path;
use std::time::Duration;

use assistant_platform_api::{ErrorCode, Fingerprint, PlatformError, PlatformResult};

use super::super::super::{ExcelNamedRangeScope, ExcelWorksheetSelector};
use super::super::{
    ExcelHelperRangeSelector, ExcelResolvedSaveRange, ExcelSaveHelperScalar,
    ExcelSaveHelperScalarReadback,
};
use crate::excel_process::validate_workbook_path;

const MAX_WORKBOOK_PATH_BYTES: usize = 32_768;

/// Closed request consumed by the private scalar-save executor.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
pub struct ExcelSaveHelperScalarSaveRequest {
    pub(super) workbook_path: String,
    pub(super) selector: ExcelHelperRangeSelector,
    pub(super) scalar: ExcelSaveHelperScalar,
}

impl ExcelSaveHelperScalarSaveRequest {
    /// Validates and constructs one closed scalar-save request.
    ///
    /// The workbook path must identify an existing canonical local `.xlsx` file.
    /// The original validated path string is retained for the correlated receipt.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for an invalid path, selector, or scalar;
    /// workbook-path validation errors keep their typed classification.
    pub fn new(
        workbook_path: impl Into<String>,
        selector: ExcelHelperRangeSelector,
        scalar: ExcelSaveHelperScalar,
    ) -> PlatformResult<Self> {
        let workbook_path = workbook_path.into();
        if workbook_path.is_empty()
            || workbook_path.len() > MAX_WORKBOOK_PATH_BYTES
            || workbook_path.contains('\0')
        {
            return Err(invalid_request(
                "Excel save-helper request workbook path is empty, NUL, or over bound",
            ));
        }
        let canonical = validate_workbook_path(Path::new(&workbook_path))?
            .to_str()
            .map(str::to_owned);
        let workbook_path = canonical.ok_or_else(|| {
            invalid_request("Excel save-helper canonical workbook path is not UTF-8")
        })?;
        if workbook_path.len() > MAX_WORKBOOK_PATH_BYTES {
            return Err(invalid_request(
                "Excel save-helper canonical workbook path exceeds its bound",
            ));
        }
        selector.validate()?;
        scalar.validate()?;
        Ok(Self {
            workbook_path,
            selector,
            scalar,
        })
    }

    /// Exact request workbook path retained for receipt correlation.
    #[must_use]
    pub fn workbook_path(&self) -> &str {
        &self.workbook_path
    }

    /// Closed selector for the requested range.
    #[must_use]
    pub const fn selector(&self) -> &ExcelHelperRangeSelector {
        &self.selector
    }

    /// Closed scalar value to write.
    #[must_use]
    pub const fn scalar(&self) -> &ExcelSaveHelperScalar {
        &self.scalar
    }
}

/// Narrow private backend port used by the scalar-save orchestrator.
///
/// Implementations own the bound helper session and owned Excel identity. Every
/// method must fail closed; `save_workbook` is intentionally separate from the
/// write/readback call.
#[doc(hidden)]
pub trait ExcelSaveHelperScalarSaveBackend {
    /// Verifies the helper's owned Excel identity before any range operation.
    fn verify_owned_excel_identity(&mut self) -> PlatformResult<()>;

    /// Resolves the exact scoped selector against the live owned workbook.
    fn resolve_range(
        &mut self,
        selector: &ExcelHelperRangeSelector,
    ) -> PlatformResult<ExcelResolvedSaveRange>;

    /// Returns the metadata fingerprint for the currently owned workbook.
    fn workbook_fingerprint(&mut self) -> PlatformResult<String>;

    /// Writes the closed scalar, recalculates, and returns Value2/Formula readbacks.
    fn write_scalar(
        &mut self,
        expected: &ExcelResolvedSaveRange,
        selector: &ExcelHelperRangeSelector,
        scalar: &ExcelSaveHelperScalar,
    ) -> PlatformResult<ExcelSaveHelperScalarReadback>;

    /// Saves the currently owned workbook.
    fn save_workbook(&mut self) -> PlatformResult<()>;

    /// Reads a stable post-save file SHA-256 within the supplied bounded window.
    fn read_stable_post_save_file_sha256(&mut self, timeout: Duration) -> PlatformResult<String>;

    /// Returns the helper's current UTC timestamp in seconds.
    fn unix_time_seconds(&mut self) -> PlatformResult<u64>;
}

/// Structured resolved range evidence stored in one scalar-save receipt.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExcelSaveHelperSaveRange {
    /// Explicit A1 selector with its resolved canonical metrics.
    A1 {
        /// Worksheet selector exactly as requested.
        worksheet: ExcelWorksheetSelector,
        /// Canonical uppercase absolute A1 address without a sheet prefix.
        a1_address: String,
        /// Actual resolved row count.
        rows: u32,
        /// Actual resolved column count.
        columns: u32,
        /// Actual resolved cell count, bounded to 4096.
        cell_count: u32,
    },
    /// Named-range selector with its original scope and resolved metrics.
    NamedRange {
        /// Named-range name exactly as requested.
        name: String,
        /// Workbook or worksheet scope exactly as requested.
        scope: ExcelNamedRangeScope,
        /// Canonical uppercase absolute A1 address without a sheet prefix.
        a1_address: String,
        /// Actual resolved row count.
        rows: u32,
        /// Actual resolved column count.
        columns: u32,
        /// Actual resolved cell count, bounded to 4096.
        cell_count: u32,
    },
}

impl ExcelSaveHelperSaveRange {
    /// Canonical uppercase absolute A1 address without a sheet prefix.
    #[must_use]
    pub fn a1_address(&self) -> &str {
        match self {
            Self::A1 { a1_address, .. } | Self::NamedRange { a1_address, .. } => a1_address,
        }
    }

    /// Actual resolved row count.
    #[must_use]
    pub const fn rows(&self) -> u32 {
        match self {
            Self::A1 { rows, .. } | Self::NamedRange { rows, .. } => *rows,
        }
    }

    /// Actual resolved column count.
    #[must_use]
    pub const fn columns(&self) -> u32 {
        match self {
            Self::A1 { columns, .. } | Self::NamedRange { columns, .. } => *columns,
        }
    }

    /// Actual resolved cell count, bounded to 4096.
    #[must_use]
    pub const fn cell_count(&self) -> u32 {
        match self {
            Self::A1 { cell_count, .. } | Self::NamedRange { cell_count, .. } => *cell_count,
        }
    }
}

/// Bounded typed receipt emitted only after every ADR-0120 save step succeeds.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelSaveHelperScalarSaveReceipt {
    pub(super) receipt_id: String,
    pub(super) workbook_path: String,
    pub(super) resolved_range: ExcelSaveHelperSaveRange,
    pub(super) scalar_kind: &'static str,
    pub(super) scalar_readback_verified: bool,
    pub(super) workbook_fingerprint_before: Fingerprint,
    pub(super) workbook_fingerprint_after: Fingerprint,
    pub(super) pre_file_sha256: Fingerprint,
    pub(super) post_file_sha256: Fingerprint,
    pub(super) shadow_id: String,
    pub(super) shadow_file_sha256: Fingerprint,
    pub(super) value2_sha256: Fingerprint,
    pub(super) formula_sha256: Fingerprint,
    pub(super) saved_at_utc: u64,
}

impl ExcelSaveHelperScalarSaveReceipt {
    /// Correlated request identifier.
    #[must_use]
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }

    /// Workbook path retained from the validated request.
    #[must_use]
    pub fn workbook_path(&self) -> &str {
        &self.workbook_path
    }

    /// Structured resolved range evidence.
    #[must_use]
    pub const fn resolved_range(&self) -> &ExcelSaveHelperSaveRange {
        &self.resolved_range
    }

    /// Closed scalar kind: `blank`, `boolean`, `number`, or `text`.
    #[must_use]
    pub const fn scalar_kind(&self) -> &'static str {
        self.scalar_kind
    }

    /// True after exact normalized Value2 readback verification.
    #[must_use]
    pub const fn scalar_readback_verified(&self) -> bool {
        self.scalar_readback_verified
    }

    /// Workbook metadata fingerprint before the scalar write.
    #[must_use]
    pub fn workbook_fingerprint_before(&self) -> &str {
        self.workbook_fingerprint_before.as_str()
    }

    /// Workbook metadata fingerprint after Save and readback verification.
    #[must_use]
    pub fn workbook_fingerprint_after(&self) -> &str {
        self.workbook_fingerprint_after.as_str()
    }

    /// Pre-save workbook file SHA-256.
    #[must_use]
    pub fn pre_file_sha256(&self) -> &str {
        self.pre_file_sha256.as_str()
    }

    /// Stable post-save workbook file SHA-256.
    #[must_use]
    pub fn post_file_sha256(&self) -> &str {
        self.post_file_sha256.as_str()
    }

    /// Stable shadow identifier retained under the helper-owned root.
    #[must_use]
    pub fn shadow_id(&self) -> &str {
        &self.shadow_id
    }

    /// SHA-256 read back from the retained shadow file.
    #[must_use]
    pub fn shadow_file_sha256(&self) -> &str {
        self.shadow_file_sha256.as_str()
    }

    /// Canonical row-major Value2 readback digest.
    #[must_use]
    pub fn value2_sha256(&self) -> &str {
        self.value2_sha256.as_str()
    }

    /// Canonical row-major Formula readback digest.
    #[must_use]
    pub fn formula_sha256(&self) -> &str {
        self.formula_sha256.as_str()
    }

    /// Save completion time encoded by the helper clock.
    #[must_use]
    pub const fn saved_at_utc(&self) -> u64 {
        self.saved_at_utc
    }
}

pub(super) fn invalid_request(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::ToolInvalidArgs, message)
}
