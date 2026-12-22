//! Shared recovery parser runtime for Windows helper journals.
//!
//! This wrapper maps the shared identity/error helpers onto the existing journal
//! parser so production recovery and the test-only supervisor use one bounded
//! schema. It performs no IO or destructive action itself.

pub use crate::excel_save_helper_recovery_identity::{
    ProcessIdentity, recovery_invalid as supervisor_invalid,
    recovery_io_error as supervisor_path_io_error, same_image_path,
};

#[path = "excel_save_helper_supervisor_recovery.rs"]
mod implementation;

#[cfg(test)]
pub use implementation::{
    CleanControlExpectation, CleanControlObservation, RecoveryHelperIdentity,
    cleanup_clean_control_journals, encode_recovery_journal_for_tests,
};
pub use implementation::{
    RecoveryAction, RecoveryJournal, RecoveryJournalFile, RecoveryPhase, RecoveryProcessState,
    RecoverySaveReceipt, RecoveryShadowDisposition, classify_process_identity,
    decide_recovery_action, load_recovery_journal_files_for_recovery,
    parse_recovery_journal_for_recovery,
};
#[cfg(test)]
pub use implementation::{RecoveryResolvedRange, RecoveryWorksheet};
