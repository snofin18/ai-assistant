//! Configured Windows implementation of the application-neutral recovery provider.
//!
//! Responsibilities:
//! - require explicit canonical, local, non-reparse, repository-external
//!   disjoint journal and shadow roots;
//! - reject a `RecoveryRequest` whose journal root differs from configuration;
//! - delegate bounded journal parsing, identity checks, proof validation, and
//!   journal cleanup to the private recovery runtime.
//!
//! Boundaries:
//! - does not decide Host startup/task-end timing;
//! - never deletes shadow files, invokes COM, or exposes Host internals;
//! - no default roots, test-temp fallback, or shell/process-name lookup.

use std::future::Future;
use std::path::{Path, PathBuf};

use assistant_platform_api::{
    ErrorCode, PlatformError, PlatformResult, RecoveryProvider, RecoveryReceipt, RecoveryRequest,
};

use crate::excel_save_helper_client_config::{normalize_path_key, validate_explicit_helper_roots};

#[path = "excel_save_helper_recovery_provider_runtime.rs"]
mod runtime;

use runtime::{WindowsRecoveryOperations, sweep_with_operations, unix_time_seconds};

/// Configured Windows recovery provider for one journal/shadow root pair.
///
/// Both roots are fixed at construction and revalidated on every sweep.
#[derive(Debug, Clone)]
pub struct WindowsRecoveryProvider {
    journal_root: PathBuf,
    shadow_root: PathBuf,
}

impl WindowsRecoveryProvider {
    /// Construct a provider with explicit canonical journal and shadow roots.
    ///
    /// Both roots must already be canonical, existing, local, non-reparse
    /// directories outside the source repository and disjoint from one another.
    ///
    /// # Errors
    ///
    /// Returns `ToolInvalidArgs` for noncanonical, overlapping, reparse, or
    /// repository-resident roots, `CapabilityMissing` when either root is
    /// absent, and `PlatformPermission` when access is denied.
    pub fn new(journal_root: &Path, shadow_root: &Path) -> PlatformResult<Self> {
        let (journal_root, shadow_root) =
            validate_explicit_helper_roots(journal_root, shadow_root)?;
        Ok(Self {
            journal_root,
            shadow_root,
        })
    }

    /// Return the validated canonical journal root.
    #[must_use]
    pub fn journal_root(&self) -> &Path {
        &self.journal_root
    }

    /// Return the validated canonical shadow root.
    #[must_use]
    pub fn shadow_root(&self) -> &Path {
        &self.shadow_root
    }

    fn validate_configured_roots(&self) -> PlatformResult<()> {
        let (journal_root, shadow_root) =
            validate_explicit_helper_roots(&self.journal_root, &self.shadow_root)?;
        if normalize_path_key(&journal_root) != normalize_path_key(&self.journal_root)
            || normalize_path_key(&shadow_root) != normalize_path_key(&self.shadow_root)
        {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "recovery root configuration changed after provider construction",
            ));
        }
        Ok(())
    }

    fn validate_request_root(&self, request_root: &Path) -> PlatformResult<()> {
        if normalize_path_key(request_root) != normalize_path_key(&self.journal_root) {
            return Err(PlatformError::new(
                ErrorCode::VerifyFailed,
                "recovery request journal_root does not match configured journal_root",
            ));
        }
        Ok(())
    }
}

impl RecoveryProvider for WindowsRecoveryProvider {
    fn sweep(
        &self,
        request: RecoveryRequest,
    ) -> impl Future<Output = PlatformResult<RecoveryReceipt>> + Send {
        let result = (|| {
            self.validate_configured_roots()?;
            self.validate_request_root(request.journal_root())?;
            let now_utc = unix_time_seconds()?;
            let operations = WindowsRecoveryOperations::new(self.shadow_root.clone());
            sweep_with_operations(&request, &operations, now_utc)
        })();
        std::future::ready(result)
    }
}
