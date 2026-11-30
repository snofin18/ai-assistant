//! Standalone Excel save-helper process.
//!
//! This binary currently performs only the authenticated one-connection
//! `NamedPipe` handshake. It does not start Excel, call COM, read a workbook, or
//! expose a tool.

#[cfg(windows)]
#[path = "../excel_save_helper_server.rs"]
mod excel_save_helper_server;

use std::process::ExitCode;

#[cfg(windows)]
fn main() -> ExitCode {
    match excel_save_helper_server::run_from_cli(std::env::args_os().skip(1)) {
        Ok(()) => ExitCode::from(excel_save_helper_server::HelperExitCode::Success.status()),
        Err(error) => ExitCode::from(error.exit_code().status()),
    }
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    ExitCode::from(78)
}
