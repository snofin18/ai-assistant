//! Excel save-helper process: one authenticated `NamedPipe` handshake, bounded local-control
//! sequence, and helper-owned Excel open through the private runner; no tool is exposed.

#![allow(unsafe_code)]

#[cfg(windows)]
#[allow(dead_code)]
#[path = "../cdp/json.rs"]
mod json;
#[cfg(windows)]
mod cdp {
    pub use crate::json::*;
}
#[cfg(windows)]
#[path = "../excel_save_helper_control.rs"]
mod excel_save_helper_control;
#[cfg(windows)]
#[path = "../excel_save_helper_server.rs"]
mod excel_save_helper_server;
#[cfg(windows)]
#[path = "../excel_save_helper_binary_finalize.rs"]
mod finalize_runtime;

use std::process::ExitCode;

#[cfg(windows)]
use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};
#[cfg(windows)]
use assistant_platform_windows::excel_com_runner::save_helper::{
    ExcelComRunnerSaveHelperRollbackBackend, ExcelHelperRangeSelector,
    ExcelSaveHelperRollbackRequest, ExcelSaveHelperScalar, ExcelSaveHelperScalarSaveRequest,
    encode_excel_save_helper_save_receipt_json, execute_save_helper_rollback,
};
#[cfg(windows)]
use assistant_platform_windows::excel_com_runner::{
    ExcelComRunner, ExcelNamedRangeScope, ExcelWorkbookHandle, ExcelWorksheetSelector,
};
#[cfg(windows)]
use assistant_platform_windows::excel_save_helper_shadow::{
    ExcelSaveHelperShadowStore, MAX_SAVE_HELPER_SHADOW_BYTES, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT,
};
#[cfg(windows)]
use excel_save_helper_control::payload::{
    ExecuteScalarSavePayload, ScalarSaveNamedRangeScope, ScalarSaveSelector, ScalarSaveValue,
    ScalarSaveWorksheetSelector,
};
#[cfg(windows)]
use excel_save_helper_control::{
    ExcelIdentity, ExcelSaveHelperRollbackExecutor, ExcelSaveHelperRuntime, ScalarSaveExecutor,
    ValidatedSaveReceipt, WritableWorkbookOpen,
};
#[cfg(windows)]
use std::time::Duration;
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
#[cfg(windows)]
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, ReleaseMutex, WaitForSingleObject,
};
#[cfg(windows)]
use windows::core::{PCWSTR, w};

#[cfg(windows)]
struct HelperOpenMutex {
    handle: HANDLE,
}

#[cfg(windows)]
impl HelperOpenMutex {
    fn acquire() -> PlatformResult<Self> {
        // SAFETY: the static NUL-terminated name is valid for the duration of
        // the call and the returned handle is owned by this guard.
        let handle = unsafe {
            CreateMutexW(
                None,
                false,
                w!("Local\\ai-assistant-excel-save-helper-owner-v1"),
            )
        }
        .map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("create helper ownership mutex failed: {error}"),
            )
        })?;
        // SAFETY: the mutex handle was returned by CreateMutexW and remains
        // valid until this guard is dropped.
        let wait = unsafe { WaitForSingleObject(handle, 0) };
        if wait != WAIT_OBJECT_0 && wait != WAIT_ABANDONED {
            // SAFETY: this guard owns the handle and no other code uses it.
            unsafe {
                if CloseHandle(handle).is_err() {
                    // Preserve the primary ownership error; process teardown
                    // will close the kernel handle even if this call failed.
                }
            }
            return Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "another Excel save helper owns the writable-open mutex",
            ));
        }
        Ok(Self { handle })
    }
}

#[cfg(windows)]
impl Drop for HelperOpenMutex {
    fn drop(&mut self) {
        // SAFETY: the handle is uniquely owned by this guard.
        unsafe {
            if ReleaseMutex(self.handle).is_err() || CloseHandle(self.handle).is_err() {
                // Drop has no return channel; the OS closes the handle on exit.
            }
        }
    }
}

#[cfg(windows)]
struct ExcelKillOnCloseJob {
    handle: HANDLE,
    keep_open_until_process_exit: bool,
}

#[cfg(windows)]
impl ExcelKillOnCloseJob {
    fn create() -> PlatformResult<Self> {
        // SAFETY: the job has no name and is owned by this guard.
        let handle = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("create Excel ownership job failed: {error}"),
            )
        })?;
        let mut information = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        information.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let information_size =
            u32::try_from(core::mem::size_of_val(&information)).map_err(|_| {
                PlatformError::new(ErrorCode::Fatal, "Excel job information size exceeds u32")
            })?;
        // SAFETY: the information pointer and size refer to the initialized
        // stack value for this synchronous call.
        if let Err(error) = unsafe {
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&raw const information).cast(),
                information_size,
            )
        } {
            // SAFETY: this guard owns the newly created handle.
            unsafe {
                if CloseHandle(handle).is_err() {
                    // Preserve the primary job-configuration error.
                }
            }
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                format!("configure Excel ownership job failed: {error}"),
            ));
        }
        Ok(Self {
            handle,
            keep_open_until_process_exit: false,
        })
    }

    fn assign_current_process(&self) -> PlatformResult<()> {
        // SAFETY: GetCurrentProcess returns a process-local pseudo-handle that
        // must not be closed. Assigning the helper before Excel creation makes
        // every child Excel process inherit the kill-on-close job.
        unsafe { AssignProcessToJobObject(self.handle, GetCurrentProcess()) }.map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("assign helper to kill-on-close job failed: {error}"),
            )
        })
    }

    const fn retain_until_process_exit(&mut self) {
        // Closing a kill-on-close job while this process is a member also
        // terminates the helper. Leaving the final kernel handle to process
        // teardown preserves the returned error code and still kills any Excel
        // process that survived cleanup.
        self.keep_open_until_process_exit = true;
    }
}

#[cfg(windows)]
impl Drop for ExcelKillOnCloseJob {
    fn drop(&mut self) {
        if self.keep_open_until_process_exit {
            return;
        }
        // SAFETY: the handle is uniquely owned by this guard. Closing it with
        // KILL_ON_JOB_CLOSE terminates any Excel still assigned after a crash.
        unsafe {
            if CloseHandle(self.handle).is_err() {
                // Drop has no return channel; OS teardown closes the handle.
            }
        }
    }
}

#[cfg(windows)]
struct WindowsExcelSaveHelperRuntime {
    runner: Option<ExcelComRunner>,
    workbook: Option<ExcelWorkbookHandle>,
    mutex: Option<HelperOpenMutex>,
    process_job: Option<ExcelKillOnCloseJob>,
    cleanup_incident: bool,
    shadows: ExcelSaveHelperShadowStore,
    post_save_digest_timeout: Duration,
}

#[cfg(windows)]
impl WindowsExcelSaveHelperRuntime {
    const fn new(shadows: ExcelSaveHelperShadowStore, post_save_digest_timeout: Duration) -> Self {
        Self {
            runner: None,
            workbook: None,
            mutex: None,
            process_job: None,
            cleanup_incident: false,
            shadows,
            post_save_digest_timeout,
        }
    }

    fn try_open(&mut self, workbook_path: &std::path::Path) -> PlatformResult<ExcelIdentity> {
        self.mutex = Some(HelperOpenMutex::acquire()?);
        self.process_job = Some(ExcelKillOnCloseJob::create()?);
        self.process_job
            .as_ref()
            .ok_or_else(|| {
                PlatformError::new(ErrorCode::Fatal, "writable-open job was not installed")
            })?
            .assign_current_process()?;
        self.runner = Some(ExcelComRunner::start()?);
        let runner = self.runner.as_ref().ok_or_else(|| {
            PlatformError::new(ErrorCode::Fatal, "writable-open runner was not installed")
        })?;
        runner.create_application()?;
        let workbook = runner.open_writable_for_save_helper(workbook_path)?;
        let identity = workbook.owned_process();
        let excel_identity = ExcelIdentity {
            process_id: identity.process_id(),
            start_time_100ns: identity.start_time_100ns(),
            executable_path: identity.executable_path().to_owned(),
        };
        self.workbook = Some(workbook);
        Ok(excel_identity)
    }
}

#[cfg(windows)]
impl WritableWorkbookOpen for WindowsExcelSaveHelperRuntime {
    fn open_writable(&mut self, workbook_path: &std::path::Path) -> PlatformResult<ExcelIdentity> {
        if self.runner.is_some() || self.workbook.is_some() {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "Excel save helper already owns a writable-open attempt",
            ));
        }
        validate_canonical_helper_workbook_path(workbook_path)?;
        let path_lease = ExcelComRunner::lease_writable_open_path_for_save_helper(workbook_path)?;
        match self.try_open(workbook_path) {
            Ok(identity) => {
                drop(path_lease);
                Ok(identity)
            }
            Err(error) => match self.cleanup_open() {
                Ok(()) => {
                    drop(path_lease);
                    Err(error)
                }
                Err(cleanup_error) => {
                    self.cleanup_incident = true;
                    drop(path_lease);
                    Err(PlatformError::new(
                        ErrorCode::Fatal,
                        format!("{error}; writable-open cleanup failed: {cleanup_error}"),
                    ))
                }
            },
        }
    }

    fn cleanup_open(&mut self) -> PlatformResult<()> {
        let (close_result, shutdown_result) = if let Some(mut runner) = self.runner.take() {
            let close_result = self
                .workbook
                .take()
                .map_or(Ok(()), |workbook| runner.close_workbook(&workbook));
            let shutdown_result = runner.shutdown();
            (close_result, shutdown_result)
        } else {
            self.workbook = None;
            (Ok(()), Ok(()))
        };
        if let Some(process_job) = self.process_job.as_mut() {
            process_job.retain_until_process_exit();
        }
        self.process_job = None;
        self.mutex = None;
        match (close_result, shutdown_result) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
            (Err(close_error), Err(shutdown_error)) => Err(PlatformError::new(
                ErrorCode::Fatal,
                format!(
                    "writable-open close failed: {close_error}; shutdown also failed: {shutdown_error}"
                ),
            )),
        }
    }

    fn take_cleanup_incident(&mut self) -> bool {
        core::mem::take(&mut self.cleanup_incident)
    }
}

#[cfg(windows)]
impl ScalarSaveExecutor for WindowsExcelSaveHelperRuntime {
    fn execute_scalar_save(
        &mut self,
        request_id: &str,
        request: &ExecuteScalarSavePayload<'_>,
        excel_identity: &ExcelIdentity,
    ) -> PlatformResult<String> {
        let request = translate_scalar_save_request(request)?;
        let runner = self.runner.as_ref().ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save helper has no owned COM runner for scalar save",
            )
        })?;
        let workbook = self.workbook.as_ref().ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save helper has no owned workbook handle for scalar save",
            )
        })?;
        let owned = workbook.owned_process();
        verify_control_excel_identity(
            excel_identity,
            owned.process_id(),
            owned.start_time_100ns(),
            owned.executable_path(),
        )?;
        let receipt = runner.execute_save_helper_scalar_save_for_helper(
            request_id,
            &request,
            workbook,
            &mut self.shadows,
            self.post_save_digest_timeout,
        )?;
        Ok(encode_excel_save_helper_save_receipt_json(&receipt))
    }
}

#[cfg(windows)]
impl ExcelSaveHelperRollbackExecutor for WindowsExcelSaveHelperRuntime {
    fn execute_rollback(
        &mut self,
        excel_identity: &ExcelIdentity,
        receipt: &ValidatedSaveReceipt,
    ) -> PlatformResult<()> {
        let workbook = self.workbook.as_ref().ok_or_else(|| {
            PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save helper has no owned workbook handle for rollback",
            )
        })?;
        if self.runner.is_none() {
            return Err(PlatformError::new(
                ErrorCode::TargetNotFound,
                "Excel save helper has no owned COM runner for rollback",
            ));
        }
        let owned = workbook.owned_process();
        verify_control_excel_identity(
            excel_identity,
            owned.process_id(),
            owned.start_time_100ns(),
            owned.executable_path(),
        )?;
        let request = ExcelSaveHelperRollbackRequest {
            request_id: receipt.receipt_id(),
            workbook_path: receipt.workbook_path(),
            shadow_id: receipt.shadow_id(),
            pre_file_sha256: receipt.pre_file_sha256(),
            post_file_sha256: receipt.post_file_sha256(),
            shadow_file_sha256: receipt.shadow_file_sha256(),
            workbook_fingerprint_after: receipt.workbook_fingerprint_after(),
        };
        let Self {
            runner,
            workbook,
            mutex,
            process_job,
            cleanup_incident,
            shadows,
            post_save_digest_timeout,
        } = self;
        let (result, backend_incident) = {
            let mut backend = ExcelComRunnerSaveHelperRollbackBackend::new(
                runner,
                workbook,
                request.workbook_path,
            );
            let result = execute_save_helper_rollback(
                &request,
                &mut backend,
                shadows,
                *post_save_digest_timeout,
            );
            (result, backend.take_cleanup_incident())
        };
        *cleanup_incident |= backend_incident;
        if runner.is_none() {
            if let Some(job) = process_job.as_mut() {
                job.retain_until_process_exit();
            }
            *process_job = None;
            *mutex = None;
        }
        result
    }

    fn execute_finalize(
        &mut self,
        excel_identity: &ExcelIdentity,
        receipt: &ValidatedSaveReceipt,
    ) -> PlatformResult<()> {
        finalize_runtime::execute_finalize(self, excel_identity, receipt)
    }
}

#[cfg(windows)]
fn translate_scalar_save_request(
    request: &ExecuteScalarSavePayload<'_>,
) -> PlatformResult<ExcelSaveHelperScalarSaveRequest> {
    let selector = match &request.selector {
        ScalarSaveSelector::NamedRange { name, scope } => ExcelHelperRangeSelector::NamedRange {
            name: (*name).to_owned(),
            scope: match scope {
                ScalarSaveNamedRangeScope::Workbook => ExcelNamedRangeScope::Workbook,
                ScalarSaveNamedRangeScope::Worksheet(value) => {
                    ExcelNamedRangeScope::Worksheet((*value).to_owned())
                }
            },
        },
        ScalarSaveSelector::A1 {
            worksheet,
            start_row,
            start_column,
            end_row,
            end_column,
        } => ExcelHelperRangeSelector::A1 {
            worksheet: match worksheet {
                ScalarSaveWorksheetSelector::Name(value) => {
                    ExcelWorksheetSelector::Name((*value).to_owned())
                }
                ScalarSaveWorksheetSelector::Ordinal(value) => {
                    ExcelWorksheetSelector::Ordinal(*value)
                }
            },
            start_row: *start_row,
            start_column: *start_column,
            end_row: *end_row,
            end_column: *end_column,
        },
    };
    let scalar = match &request.scalar {
        ScalarSaveValue::Blank => ExcelSaveHelperScalar::Blank,
        ScalarSaveValue::Boolean(value) => ExcelSaveHelperScalar::Boolean(*value),
        ScalarSaveValue::Number(value) => ExcelSaveHelperScalar::Number(*value),
        ScalarSaveValue::Text(value) => ExcelSaveHelperScalar::Text((*value).to_owned()),
    };
    let translated =
        ExcelSaveHelperScalarSaveRequest::new(request.workbook_path.to_owned(), selector, scalar)?;
    if translated.workbook_path() != request.workbook_path {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            "Excel save-helper workbook path must already be canonical",
        ));
    }
    Ok(translated)
}

#[cfg(windows)]
fn validate_canonical_helper_workbook_path(path: &std::path::Path) -> PlatformResult<()> {
    let canonical = std::fs::canonicalize(path).map_err(|error| {
        let code = match error.kind() {
            std::io::ErrorKind::NotFound => ErrorCode::TargetNotFound,
            std::io::ErrorKind::PermissionDenied => ErrorCode::PlatformPermission,
            _ => ErrorCode::ToolInvalidArgs,
        };
        PlatformError::new(
            code,
            format!("canonicalize Excel save-helper workbook path failed: {error}"),
        )
    })?;
    let canonical_text = canonical.to_string_lossy();
    let canonical = canonical_text
        .strip_prefix(r"\\?\")
        .map_or_else(|| canonical.clone(), std::path::PathBuf::from);
    if canonical.as_os_str() != path.as_os_str() {
        return Err(PlatformError::new(
            ErrorCode::ToolInvalidArgs,
            "Excel save-helper workbook path must already be canonical",
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn verify_control_excel_identity(
    expected: &ExcelIdentity,
    actual_process_id: u32,
    actual_start_time_100ns: u64,
    actual_executable_path: &str,
) -> PlatformResult<()> {
    if expected.process_id != actual_process_id
        || expected.start_time_100ns != actual_start_time_100ns
        || !expected
            .executable_path
            .eq_ignore_ascii_case(actual_executable_path)
    {
        return Err(PlatformError::new(
            ErrorCode::TargetNotFound,
            "Excel save helper control Excel identity drifted from owned process",
        ));
    }
    Ok(())
}

#[cfg(windows)]
impl Drop for WindowsExcelSaveHelperRuntime {
    fn drop(&mut self) {
        if self.cleanup_open().is_err() {
            // Drop is the final best-effort cleanup path.
        }
    }
}

#[cfg(windows)]
fn main() -> ExitCode {
    match excel_save_helper_server::run_from_cli_with_runtime(
        std::env::args_os().skip(1),
        |options| {
            let shadows = ExcelSaveHelperShadowStore::open(
                &options.shadow_root,
                MAX_SAVE_HELPER_SHADOW_BYTES,
            )
            .map_err(|error| match error.code() {
                ErrorCode::ToolInvalidArgs => {
                    excel_save_helper_server::HelperServerError::InvalidArguments
                }
                _ => excel_save_helper_server::HelperServerError::CleanupIncident,
            })?;
            excel_save_helper_server::ensure_roots_are_disjoint(
                &options.journal_root,
                &options.shadow_root,
            )
            .map_err(|_| excel_save_helper_server::HelperServerError::InvalidArguments)?;
            let runtime: Box<dyn ExcelSaveHelperRuntime> = Box::new(
                WindowsExcelSaveHelperRuntime::new(shadows, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT),
            );
            Ok(runtime)
        },
    ) {
        Ok(()) => ExitCode::from(excel_save_helper_server::HelperExitCode::Success.status()),
        Err(error) => ExitCode::from(error.exit_code().status()),
    }
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    ExitCode::from(78)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);

    struct TestRoot {
        path: PathBuf,
    }

    impl TestRoot {
        fn new() -> PlatformResult<Self> {
            let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "assistant-task463-runtime-{}-{sequence}",
                std::process::id()
            ));
            fs::create_dir(&path).map_err(|error| {
                PlatformError::new(
                    ErrorCode::Fatal,
                    format!("create runtime test root failed: {error}"),
                )
            })?;
            Ok(Self { path })
        }

        fn workbook_path(&self) -> PlatformResult<PathBuf> {
            let path = self.path.join("workbook.xlsx");
            fs::write(&path, b"task463-workbook").map_err(|error| {
                PlatformError::new(
                    ErrorCode::Fatal,
                    format!("write runtime test workbook failed: {error}"),
                )
            })?;
            let canonical = fs::canonicalize(&path).map_err(|error| {
                PlatformError::new(
                    ErrorCode::Fatal,
                    format!("canonicalize runtime test workbook failed: {error}"),
                )
            })?;
            let canonical_text = canonical.to_string_lossy();
            Ok(canonical_text
                .strip_prefix(r"\\?\")
                .map_or_else(|| canonical.clone(), PathBuf::from))
        }
    }

    impl Drop for TestRoot {
        fn drop(&mut self) {
            if fs::remove_dir_all(&self.path).is_err() {
                // Test root cleanup is best effort after the assertion result is fixed.
            }
        }
    }

    fn test_identity() -> ExcelIdentity {
        ExcelIdentity {
            process_id: 7,
            start_time_100ns: 11,
            executable_path: r"C:\Program Files\Microsoft Office\EXCEL.EXE".to_owned(),
        }
    }

    #[test]
    fn test_runtime_translates_a1_and_named_range_scalar_requests() -> PlatformResult<()> {
        let root = TestRoot::new()?;
        let workbook = root.workbook_path()?;
        let workbook_text = workbook.to_string_lossy().into_owned();

        let a1 = ExecuteScalarSavePayload {
            workbook_path: &workbook_text,
            selector: ScalarSaveSelector::A1 {
                worksheet: ScalarSaveWorksheetSelector::Ordinal(2),
                start_row: 1,
                start_column: 2,
                end_row: 3,
                end_column: 2,
            },
            scalar: ScalarSaveValue::Number(42.5),
        };
        let translated_a1 = translate_scalar_save_request(&a1)?;
        assert_eq!(translated_a1.workbook_path(), workbook_text);
        assert!(matches!(
            translated_a1.selector(),
            ExcelHelperRangeSelector::A1 {
                worksheet: ExcelWorksheetSelector::Ordinal(2),
                start_row: 1,
                start_column: 2,
                end_row: 3,
                end_column: 2,
            }
        ));
        assert!(matches!(
            translated_a1.scalar(),
            ExcelSaveHelperScalar::Number(value) if (*value - 42.5).abs() < 1.0e-9
        ));

        let named = ExecuteScalarSavePayload {
            workbook_path: &workbook_text,
            selector: ScalarSaveSelector::NamedRange {
                name: "InputCell",
                scope: ScalarSaveNamedRangeScope::Worksheet("Sheet 1"),
            },
            scalar: ScalarSaveValue::Text("verified"),
        };
        let translated_named = translate_scalar_save_request(&named)?;
        assert!(matches!(
            translated_named.selector(),
            ExcelHelperRangeSelector::NamedRange {
                name,
                scope: ExcelNamedRangeScope::Worksheet(sheet),
            } if name == "InputCell" && sheet == "Sheet 1"
        ));
        assert!(matches!(
            translated_named.scalar(),
            ExcelSaveHelperScalar::Text(value) if value == "verified"
        ));
        Ok(())
    }

    #[test]
    fn test_runtime_control_identity_drift_is_target_not_found() -> PlatformResult<()> {
        let expected = test_identity();
        if verify_control_excel_identity(
            &expected,
            expected.process_id,
            expected.start_time_100ns,
            &expected.executable_path.to_ascii_lowercase(),
        )
        .is_err()
        {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "matching control identity was rejected",
            ));
        }
        let error = match verify_control_excel_identity(
            &expected,
            expected.process_id,
            expected.start_time_100ns.saturating_add(1),
            &expected.executable_path,
        ) {
            Ok(()) => {
                return Err(PlatformError::new(
                    ErrorCode::Fatal,
                    "stale control identity unexpectedly passed",
                ));
            }
            Err(error) => error,
        };
        assert_eq!(error.code(), ErrorCode::TargetNotFound);
        Ok(())
    }

    #[test]
    fn test_runtime_scalar_save_without_open_fails_before_com() -> PlatformResult<()> {
        let root = TestRoot::new()?;
        let shadow_root = root.path.join("shadows");
        let shadows = ExcelSaveHelperShadowStore::open(&shadow_root, MAX_SAVE_HELPER_SHADOW_BYTES)?;
        let mut runtime =
            WindowsExcelSaveHelperRuntime::new(shadows, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT);
        let workbook_text = root.workbook_path()?.to_string_lossy().into_owned();
        let request = ExecuteScalarSavePayload {
            workbook_path: &workbook_text,
            selector: ScalarSaveSelector::A1 {
                worksheet: ScalarSaveWorksheetSelector::Ordinal(1),
                start_row: 1,
                start_column: 1,
                end_row: 1,
                end_column: 1,
            },
            scalar: ScalarSaveValue::Blank,
        };
        let Err(error) = runtime.execute_scalar_save("task463-no-open", &request, &test_identity())
        else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "unopened runtime unexpectedly accepted scalar save",
            ));
        };
        assert_eq!(error.code(), ErrorCode::TargetNotFound);
        assert!(error.message().contains("no owned COM runner"));
        Ok(())
    }

    #[test]
    fn test_runtime_rollback_without_open_fails_before_core() -> PlatformResult<()> {
        let root = TestRoot::new()?;
        let shadow_root = root.path.join("shadows");
        let shadows = ExcelSaveHelperShadowStore::open(&shadow_root, MAX_SAVE_HELPER_SHADOW_BYTES)?;
        let mut runtime =
            WindowsExcelSaveHelperRuntime::new(shadows, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT);
        let workbook_text = root.workbook_path()?.to_string_lossy().into_owned();
        let receipt = excel_save_helper_control::rollback_runtime::validated_save_receipt_for_test(
            "task466-rollback",
            &workbook_text,
        )?;
        let Err(error) = runtime.execute_rollback(&test_identity(), &receipt) else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "unopened runtime unexpectedly accepted rollback",
            ));
        };
        assert_eq!(error.code(), ErrorCode::TargetNotFound);
        assert!(error.message().contains("no owned workbook handle"));
        Ok(())
    }

    #[test]
    fn test_runtime_rejects_noncanonical_workbook_paths_before_com() -> PlatformResult<()> {
        let root = TestRoot::new()?;
        let shadow_root = root.path.join("shadows");
        let shadows = ExcelSaveHelperShadowStore::open(&shadow_root, MAX_SAVE_HELPER_SHADOW_BYTES)?;
        let mut runtime =
            WindowsExcelSaveHelperRuntime::new(shadows, MAX_STABLE_WORKBOOK_DIGEST_TIMEOUT);
        let canonical = root.workbook_path()?;
        let noncanonical = canonical.to_string_lossy().replace('\\', "/");

        let Err(open_error) = runtime.open_writable(Path::new(&noncanonical)) else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "noncanonical workbook path unexpectedly opened",
            ));
        };
        assert_eq!(open_error.code(), ErrorCode::ToolInvalidArgs);
        assert!(runtime.runner.is_none());
        assert!(runtime.workbook.is_none());

        let request = ExecuteScalarSavePayload {
            workbook_path: &noncanonical,
            selector: ScalarSaveSelector::A1 {
                worksheet: ScalarSaveWorksheetSelector::Ordinal(1),
                start_row: 1,
                start_column: 1,
                end_row: 1,
                end_column: 1,
            },
            scalar: ScalarSaveValue::Blank,
        };
        let Err(save_error) =
            runtime.execute_scalar_save("task463-noncanonical", &request, &test_identity())
        else {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "noncanonical scalar-save path unexpectedly passed",
            ));
        };
        assert_eq!(save_error.code(), ErrorCode::ToolInvalidArgs);
        Ok(())
    }

    struct LegacyWritableOpen;

    impl WritableWorkbookOpen for LegacyWritableOpen {
        fn open_writable(&mut self, _workbook_path: &Path) -> PlatformResult<ExcelIdentity> {
            Err(PlatformError::new(
                ErrorCode::CapabilityMissing,
                "legacy test opener does not own Excel",
            ))
        }

        fn cleanup_open(&mut self) -> PlatformResult<()> {
            Ok(())
        }
    }

    #[test]
    fn test_legacy_writable_open_entrypoint_remains_fail_closed() -> PlatformResult<()> {
        let invalid = excel_save_helper_server::run_from_cli_with_writable_open(
            vec![OsString::from("--run")],
            Box::new(LegacyWritableOpen),
        );
        assert!(matches!(
            invalid,
            Err(excel_save_helper_server::HelperServerError::InvalidArguments)
        ));

        let root = TestRoot::new()?;
        let journal_root = root.path.join("journals");
        fs::create_dir(&journal_root).map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("create legacy journal root failed: {error}"),
            )
        })?;
        let shadow_root = root.path.join("shadows");
        let options = excel_save_helper_server::HelperOptions::new(
            "assistant-task463-legacy".to_owned(),
            "TASK463_TOKEN".to_owned(),
            r"C:\host.exe".to_owned(),
            journal_root,
            shadow_root,
            Duration::from_secs(1),
        )
        .map_err(|_| PlatformError::new(ErrorCode::Fatal, "legacy helper options were invalid"))?;
        let outcome = excel_save_helper_server::serve_once_with_writable_open(
            &options,
            "invalid-token",
            Box::new(LegacyWritableOpen),
        );
        assert!(matches!(
            outcome,
            Err(excel_save_helper_server::HelperServerError::InvalidAuthenticationToken)
        ));
        Ok(())
    }
}
