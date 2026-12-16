//! Private `ExcelComRunner` adapter for the TASK-459 scalar-save orchestrator.
//!
//! Responsibilities:
//! - bind one scalar-save request to an existing owned workbook handle;
//! - translate the narrow orchestrator backend port into existing runner bridges;
//! - read post-save file evidence from the handle's canonical workbook path;
//! - obtain helper UTC time without exposing paths or backend internals.
//!
//! Boundaries:
//! - no COM pointer, worker creation, shadow policy, JSON, journal, or Tool surface;
//! - no request validation bypass and no path rebinding;
//! - no implicit Save and no automatic shadow cleanup.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::{
    ExcelComRunner, ExcelHelperRangeSelector, ExcelResolvedSaveRange, ExcelSaveHelperScalar,
    ExcelSaveHelperScalarReadback, ExcelSaveHelperScalarSaveBackend,
    ExcelSaveHelperScalarSaveReceipt, ExcelSaveHelperScalarSaveRequest, ExcelWorkbookHandle,
    execute_save_helper_scalar_save,
};
use crate::excel_save_helper_shadow::{
    ExcelSaveHelperShadowStore, read_stable_workbook_file_sha256,
};

/// Doc-hidden adapter that maps the scalar-save backend port to one owned runner handle.
///
/// The type does not own the runner, workbook handle, or shadow store. Callers must keep
/// all three alive for the duration of one execution and supply a request whose canonical
/// workbook path already matches the owned handle.
#[doc(hidden)]
pub struct ExcelComRunnerSaveHelperScalarSaveBackend<'a> {
    runner: &'a ExcelComRunner,
    workbook: &'a ExcelWorkbookHandle,
    expected_workbook_path: &'a str,
}

impl<'a> ExcelComRunnerSaveHelperScalarSaveBackend<'a> {
    pub(super) const fn new(
        runner: &'a ExcelComRunner,
        workbook: &'a ExcelWorkbookHandle,
        expected_workbook_path: &'a str,
    ) -> Self {
        Self {
            runner,
            workbook,
            expected_workbook_path,
        }
    }

    fn verify_path_binding(&self) -> PlatformResult<()> {
        let actual = self.workbook.canonical_path().to_str().ok_or_else(|| {
            backend_verify_failed(
                "owned Excel workbook handle path is not UTF-8 and cannot match the request",
            )
        })?;
        if actual != self.expected_workbook_path {
            return Err(backend_verify_failed(
                "owned Excel workbook handle path does not match the scalar-save request",
            ));
        }
        Ok(())
    }
}

impl ExcelSaveHelperScalarSaveBackend for ExcelComRunnerSaveHelperScalarSaveBackend<'_> {
    fn verify_owned_excel_identity(&mut self) -> PlatformResult<()> {
        self.verify_path_binding()?;
        self.runner.verify_ownership(self.workbook)
    }

    fn resolve_range(
        &mut self,
        selector: &ExcelHelperRangeSelector,
    ) -> PlatformResult<ExcelResolvedSaveRange> {
        self.runner
            .resolve_save_helper_range_for_helper(self.workbook, selector.clone())
    }

    fn workbook_fingerprint(&mut self) -> PlatformResult<String> {
        self.runner.fingerprint_workbook(self.workbook)
    }

    fn write_scalar(
        &mut self,
        expected: &ExcelResolvedSaveRange,
        selector: &ExcelHelperRangeSelector,
        scalar: &ExcelSaveHelperScalar,
    ) -> PlatformResult<ExcelSaveHelperScalarReadback> {
        self.runner.write_save_helper_scalar_for_helper(
            self.workbook,
            expected.clone(),
            selector.clone(),
            scalar.clone(),
        )
    }

    fn save_workbook(&mut self) -> PlatformResult<()> {
        self.runner.save_workbook_for_save_helper(self.workbook)
    }

    fn read_stable_post_save_file_sha256(&mut self, timeout: Duration) -> PlatformResult<String> {
        read_stable_workbook_file_sha256(self.workbook.canonical_path(), timeout)
    }

    fn unix_time_seconds(&mut self) -> PlatformResult<u64> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .map_err(|error| {
                PlatformError::new(
                    ErrorCode::Fatal,
                    format!("Excel save-helper UTC clock is unavailable: {error}"),
                )
            })
    }
}

impl ExcelComRunner {
    /// Executes one scalar-save request against an owned runner workbook handle.
    ///
    /// Request id, timeout, selector/scalar, and request-to-handle canonical path binding
    /// are checked before the first runner command. The caller owns the explicit shadow
    /// store; failures preserve its retained evidence and never return a receipt.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for invalid request/timeout inputs, `VerifyFailed` for
    /// request/handle path mismatch, and preserves runner backend failures unchanged.
    #[doc(hidden)]
    pub fn execute_save_helper_scalar_save_for_helper(
        &self,
        request_id: &str,
        request: &ExcelSaveHelperScalarSaveRequest,
        workbook: &ExcelWorkbookHandle,
        shadows: &mut ExcelSaveHelperShadowStore,
        post_save_digest_timeout: Duration,
    ) -> PlatformResult<ExcelSaveHelperScalarSaveReceipt> {
        let mut backend =
            ExcelComRunnerSaveHelperScalarSaveBackend::new(self, workbook, request.workbook_path());
        execute_save_helper_scalar_save(
            request_id,
            request,
            &mut backend,
            shadows,
            post_save_digest_timeout,
        )
    }
}

fn backend_verify_failed(message: impl Into<String>) -> PlatformError {
    PlatformError::new(ErrorCode::VerifyFailed, message)
}
