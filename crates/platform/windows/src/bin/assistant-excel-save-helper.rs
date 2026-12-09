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
struct WindowsWritableWorkbookOpen {
    runner: Option<ExcelComRunner>,
    workbook: Option<ExcelWorkbookHandle>,
}

#[cfg(windows)]
impl WindowsWritableWorkbookOpen {
    const fn new() -> Self {
        Self {
            runner: None,
            workbook: None,
        }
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
        let mut runner = ExcelComRunner::start()?;
        let opened = (|| {
            runner.create_application()?;
            let workbook = runner.open_writable_for_save_helper(workbook_path)?;
            let identity = workbook.owned_process().clone();
            Ok::<_, PlatformError>((workbook, identity))
        })();
        let (workbook, identity) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                return match runner.shutdown() {
                    Ok(()) => Err(error),
                    Err(cleanup_error) => Err(PlatformError::new(
                        ErrorCode::Fatal,
                        format!("{error}; writable-open cleanup failed: {cleanup_error}"),
                    )),
                };
            }
        };
        self.runner = Some(runner);
        self.workbook = Some(workbook);
        Ok(ExcelIdentity {
            process_id: identity.process_id(),
            start_time_100ns: identity.start_time_100ns(),
            executable_path: identity.executable_path().to_owned(),
        })
    }

    fn cleanup_open(&mut self) -> PlatformResult<()> {
        let Some(mut runner) = self.runner.take() else {
            return Ok(());
        };
        let close_result = self
            .workbook
            .take()
            .map_or(Ok(()), |workbook| runner.close_workbook(&workbook));
        let shutdown_result = runner.shutdown();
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
}

#[cfg(windows)]
impl Drop for WindowsWritableWorkbookOpen {
    fn drop(&mut self) {
        let _ = self.cleanup_open();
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
