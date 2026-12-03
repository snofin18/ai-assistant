//! Standalone Excel save-helper process.
//!
//! This binary performs one authenticated `NamedPipe` handshake followed by
//! the bounded local-control smoke sequence. It does not start Excel, call COM,
//! read a workbook, or expose a tool.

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
