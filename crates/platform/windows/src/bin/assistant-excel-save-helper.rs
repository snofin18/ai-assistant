//! Standalone Excel save-helper process.
//!
//! This binary performs one authenticated `NamedPipe` handshake followed by
//! the bounded local-control sequence. `open_writable` starts one helper-owned
//! Excel through the private runner bridge; no model-visible tool is exposed.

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

use std::process::ExitCode;

#[cfg(windows)]
use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};
#[cfg(windows)]
use assistant_platform_windows::excel_com_runner::{ExcelComRunner, ExcelWorkbookHandle};
#[cfg(windows)]
use excel_save_helper_control::{ExcelIdentity, WritableWorkbookOpen};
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
struct WindowsWritableWorkbookOpen {
    runner: Option<ExcelComRunner>,
    workbook: Option<ExcelWorkbookHandle>,
    mutex: Option<HelperOpenMutex>,
    process_job: Option<ExcelKillOnCloseJob>,
    cleanup_incident: bool,
}

#[cfg(windows)]
impl WindowsWritableWorkbookOpen {
    const fn new() -> Self {
        Self {
            runner: None,
            workbook: None,
            mutex: None,
            process_job: None,
            cleanup_incident: false,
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
impl WritableWorkbookOpen for WindowsWritableWorkbookOpen {
    fn open_writable(&mut self, workbook_path: &std::path::Path) -> PlatformResult<ExcelIdentity> {
        if self.runner.is_some() || self.workbook.is_some() {
            return Err(PlatformError::new(
                ErrorCode::Fatal,
                "Excel save helper already owns a writable-open attempt",
            ));
        }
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
impl Drop for WindowsWritableWorkbookOpen {
    fn drop(&mut self) {
        if self.cleanup_open().is_err() {
            // Drop is the final best-effort cleanup path.
        }
    }
}

#[cfg(windows)]
fn main() -> ExitCode {
    match excel_save_helper_server::run_from_cli_with_writable_open(
        std::env::args_os().skip(1),
        Box::new(WindowsWritableWorkbookOpen::new()),
    ) {
        Ok(()) => ExitCode::from(excel_save_helper_server::HelperExitCode::Success.status()),
        Err(error) => ExitCode::from(error.exit_code().status()),
    }
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    ExitCode::from(78)
}
