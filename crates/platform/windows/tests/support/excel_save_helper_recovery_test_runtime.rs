//! Test-only wrapper exposing the bounded recovery parser to standalone integration tests.

pub use crate::excel_save_helper_recovery_identity::{
    ProcessIdentity, recovery_invalid as supervisor_invalid,
    recovery_io_error as supervisor_path_io_error, same_image_path,
};

#[path = "../../src/excel_save_helper_supervisor_recovery.rs"]
mod implementation;

pub use implementation::{
    CleanControlExpectation, CleanControlObservation, RecoveryAction, RecoveryProcessState,
    cleanup_clean_control_journals, decide_recovery_action,
};
