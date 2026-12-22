//! Recovery journal family grouping and cross-journal consistency validation.
//!
//! Responsibilities:
//! - group parsed journals by `(task_id, session_id)`;
//! - require contiguous phase order and uniform helper/pipe/Excel identity;
//! - enforce saved receipt and closing/terminal disposition consistency.
//!
//! Boundaries:
//! - no filesystem or process actions;
//! - no Host selection or journal deletion.

use std::collections::BTreeMap;
use std::path::Path;

use assistant_platform_api::PlatformResult;

use crate::excel_save_helper_recovery_identity::{ProcessIdentity, same_identity};
use crate::excel_save_helper_recovery_runtime::{
    RecoveryJournal, RecoveryJournalFile, RecoveryPhase, RecoverySaveReceipt,
    RecoveryShadowDisposition,
};

use super::{map_journal_input_error, normalize_path, phase_rank, recovery_verify_error};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct FamilyKey {
    task: u64,
    session: u64,
}

#[derive(Debug)]
/// One task/session journal family grouped by key and checked across phases.
///
/// The value is pure data; validation is idempotent and performs no IO.
pub struct JournalFamily {
    key: FamilyKey,
    pub(super) phase: RecoveryPhase,
    pub(super) helper_identity: ProcessIdentity,
    pub(super) excel_identity: Option<ProcessIdentity>,
    pub(super) workbook_path: String,
    pub(super) pipe_nonce: String,
    pub(super) files: Vec<RecoveryJournalFile>,
}

impl JournalFamily {
    fn new(file: RecoveryJournalFile) -> Self {
        Self {
            key: FamilyKey {
                task: file.journal.task_id,
                session: file.journal.session_id,
            },
            phase: file.journal.phase,
            helper_identity: file.journal.helper_identity.process.clone(),
            excel_identity: file.journal.excel_identity.clone(),
            workbook_path: file.journal.workbook_path.clone(),
            pipe_nonce: file.journal.helper_identity.pipe_nonce.clone(),
            files: vec![file],
        }
    }

    fn add(&mut self, file: RecoveryJournalFile) -> PlatformResult<()> {
        let journal = &file.journal;
        if !same_identity(&self.helper_identity, &journal.helper_identity.process) {
            return Err(recovery_verify_error(
                "recovery journal family contains helper identity drift",
            ));
        }
        if normalize_path(Path::new(&self.workbook_path))
            != normalize_path(Path::new(&journal.workbook_path))
        {
            return Err(recovery_verify_error(
                "recovery journal family contains workbook path drift",
            ));
        }
        if self.pipe_nonce != journal.helper_identity.pipe_nonce {
            return Err(recovery_verify_error(
                "recovery journal family contains helper pipe nonce drift",
            ));
        }
        if self
            .files
            .iter()
            .any(|existing| existing.journal.phase == journal.phase)
        {
            return Err(recovery_verify_error(
                "recovery journal family contains a duplicate phase",
            ));
        }
        if let Some(identity) = journal.excel_identity.as_ref() {
            if self
                .excel_identity
                .as_ref()
                .is_some_and(|existing| !same_identity(existing, identity))
            {
                return Err(recovery_verify_error(
                    "recovery journal family contains Excel identity drift",
                ));
            }
            self.excel_identity = Some(identity.clone());
        }
        if phase_rank(journal.phase) > phase_rank(self.phase) {
            self.phase = journal.phase;
        }
        self.files.push(file);
        Ok(())
    }

    fn validate_phase_sequence(&self) -> PlatformResult<()> {
        let ordered = self.ordered_files()?;
        let mut previous_excel: Option<&ProcessIdentity> = None;
        let mut saved_seen = false;
        let mut disposition: Option<RecoveryShadowDisposition> = None;
        for file in ordered {
            let journal = &file.journal;
            journal
                .validate_evidence_shape()
                .map_err(map_journal_input_error)?;
            if matches!(
                journal.phase,
                RecoveryPhase::Writing
                    | RecoveryPhase::Saved
                    | RecoveryPhase::Closing
                    | RecoveryPhase::Terminal
            ) && journal.excel_identity.is_none()
            {
                return Err(recovery_verify_error(
                    "recovery journal family omitted Excel identity for an owned phase",
                ));
            }
            if let Some(identity) = journal.excel_identity.as_ref() {
                if previous_excel.is_some_and(|existing| !same_identity(existing, identity)) {
                    return Err(recovery_verify_error(
                        "recovery journal family contains ordered Excel identity drift",
                    ));
                }
                previous_excel = Some(identity);
            } else if previous_excel.is_some() {
                return Err(recovery_verify_error(
                    "recovery journal family regressed its Excel identity to null",
                ));
            }
            if journal.phase == RecoveryPhase::Saved {
                saved_seen = true;
            }
            validate_final_disposition(journal, saved_seen, &mut disposition)?;
        }
        Ok(())
    }

    fn ordered_files(&self) -> PlatformResult<Vec<&RecoveryJournalFile>> {
        let mut ordered = self.files.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|file| phase_rank(file.journal.phase));
        let ranks = ordered
            .iter()
            .map(|file| phase_rank(file.journal.phase))
            .collect::<Vec<_>>();
        if !matches!(
            ranks.as_slice(),
            [0] | [0, 1]
                | [0, 1, 2]
                | [0, 1, 2, 3 | 4]
                | [0, 1, 2, 3, 4]
                | [0, 1, 2, 4, 5]
                | [0, 1, 2, 3, 4, 5]
        ) {
            return Err(recovery_verify_error(
                "recovery journal family contains an invalid or non-contiguous phase sequence",
            ));
        }
        Ok(ordered)
    }

    pub(super) fn saved_receipt(&self) -> Option<&RecoverySaveReceipt> {
        self.files
            .iter()
            .find_map(|file| file.journal.save_receipt.as_ref())
    }

    pub(super) fn final_shadow_disposition(&self) -> Option<RecoveryShadowDisposition> {
        self.files
            .iter()
            .find_map(|file| file.journal.shadow_disposition)
    }

    pub(super) fn journal_id(&self) -> String {
        format!("{}-{}", self.key.task, self.key.session)
    }

    pub(super) const fn matches(&self, task: u64, session: u64) -> bool {
        self.key.task == task && self.key.session == session
    }
}

fn validate_final_disposition(
    journal: &RecoveryJournal,
    saved_seen: bool,
    disposition: &mut Option<RecoveryShadowDisposition>,
) -> PlatformResult<()> {
    if !matches!(
        journal.phase,
        RecoveryPhase::Closing | RecoveryPhase::Terminal
    ) {
        return Ok(());
    }
    let current = journal.shadow_disposition.ok_or_else(|| {
        recovery_verify_error("recovery closing/terminal journal omitted shadow disposition")
    })?;
    if disposition.is_some_and(|existing| existing != current) {
        return Err(recovery_verify_error(
            "recovery closing/terminal disposition drifted within the family",
        ));
    }
    *disposition = Some(current);
    if saved_seen && current == RecoveryShadowDisposition::None {
        return Err(recovery_verify_error(
            "saved recovery family cannot claim shadow_disposition=none",
        ));
    }
    if !saved_seen && current != RecoveryShadowDisposition::None {
        return Err(recovery_verify_error(
            "unsaved recovery family cannot claim a rolled_back or committed disposition",
        ));
    }
    Ok(())
}

/// Group parsed recovery journals by task/session and validate each family.
///
/// This pure helper has no side effects and is idempotent for the same input.
///
/// # Errors
///
/// Returns `VerifyFailed` for identity, path, phase-sequence, or evidence drift,
/// and `Fatal` when an internal phase ordinal cannot be represented.
pub fn build_families(files: Vec<RecoveryJournalFile>) -> PlatformResult<Vec<JournalFamily>> {
    let mut families = BTreeMap::<FamilyKey, JournalFamily>::new();
    for file in files {
        let key = FamilyKey {
            task: file.journal.task_id,
            session: file.journal.session_id,
        };
        if let Some(family) = families.get_mut(&key) {
            family.add(file)?;
        } else {
            families.insert(key, JournalFamily::new(file));
        }
    }
    let families = families.into_values().collect::<Vec<_>>();
    for family in &families {
        family.validate_phase_sequence()?;
    }
    Ok(families)
}
