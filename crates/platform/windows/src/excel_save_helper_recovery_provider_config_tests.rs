//! Explicit-root and request-binding tests for `WindowsRecoveryProvider`.

use std::fs;
use std::future::Future;
use std::path::Path;
use std::task::{Context, Poll, Waker};

use assistant_platform_api::{RecoveryProvider, Timeout};

use crate::digest::sha256_bytes_fingerprint;
use crate::excel_save_helper_recovery_provider::WindowsRecoveryProvider;

use super::*;

fn provider_sweep(
    provider: &WindowsRecoveryProvider,
    request: RecoveryRequest,
) -> PlatformResult<RecoveryReceipt> {
    let waker = Waker::noop();
    let mut context = Context::from_waker(waker);
    let mut future = Box::pin(RecoveryProvider::sweep(provider, request));
    match future.as_mut().poll(&mut context) {
        Poll::Ready(result) => result,
        Poll::Pending => Err(PlatformError::new(
            ErrorCode::Fatal,
            "Windows recovery provider future unexpectedly pending",
        )),
    }
}

#[test]
fn test_windows_recovery_provider_requires_explicit_canonical_roots() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let provider = WindowsRecoveryProvider::new(&root.path, &root.shadow_path)?;
    assert_eq!(provider.journal_root(), root.path.as_path());
    assert_eq!(provider.shadow_root(), root.shadow_path.as_path());

    let overlap = WindowsRecoveryProvider::new(&root.path, &root.path).err();
    assert_eq!(
        overlap.map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );

    let repository_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "repository root missing"))?;
    let repository_root = canonical_test_path(repository_root)?;
    let repository = WindowsRecoveryProvider::new(&repository_root, &root.shadow_path).err();
    assert_eq!(
        repository.map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );

    let missing = root.fixture_root().join("missing");
    let absent = WindowsRecoveryProvider::new(&root.path, &missing).err();
    assert_eq!(
        absent.map(|error| error.code()),
        Some(ErrorCode::CapabilityMissing)
    );
    Ok(())
}

#[test]
fn test_windows_recovery_provider_rejects_request_root_mismatch() -> PlatformResult<()> {
    let root = TestRoot::new()?;
    let provider = WindowsRecoveryProvider::new(&root.path, &root.shadow_path)?;
    let matching = RecoveryRequest::new(
        RecoveryMode::Startup,
        root.path.clone(),
        "provider-empty".to_owned(),
        Timeout::from_millis(2_000),
        8,
    )?;
    let receipt = provider_sweep(&provider, matching)?;
    assert!(receipt.is_clean());
    assert!(receipt.journals().is_empty());

    let other = TestRoot::new()?;
    let mismatch = RecoveryRequest::new(
        RecoveryMode::Startup,
        other.path.clone(),
        "provider-mismatch".to_owned(),
        Timeout::from_millis(2_000),
        8,
    )?;
    let error = provider_sweep(&provider, mismatch).err().ok_or_else(|| {
        PlatformError::new(
            ErrorCode::Fatal,
            "mismatched provider root unexpectedly passed",
        )
    })?;
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    Ok(())
}

#[test]
fn test_windows_recovery_provider_retains_existing_shadow_without_deleting_it() -> PlatformResult<()>
{
    let root = TestRoot::new()?;
    let helper = fake_process_identity(u32::MAX - 500);
    let excel = fake_process_identity(u32::MAX - 501);
    let workbook = root.fixture_root().join("shadow-retained.xlsx");
    let workbook_bytes = b"recovery shadow retention workbook fixture";
    fs::write(&workbook, workbook_bytes).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("write shadow-retention workbook failed: {error}"),
        )
    })?;
    let workbook_text = workbook.to_string_lossy().into_owned();
    let pre_digest = sha256_bytes_fingerprint(workbook_bytes);
    let mut files = family_files(
        &root.path,
        "shadow-retained",
        RecoveryPhase::Closing,
        &helper,
        &excel,
    );
    set_family_workbook_evidence(&mut files, &workbook_text, &pre_digest, &digest('d'));
    let shadow_path = root.shadow_path.join(format!("{}.shadow", shadow_id()));
    fs::write(&shadow_path, workbook_bytes).map_err(|error| {
        PlatformError::new(
            ErrorCode::Fatal,
            format!("write retained shadow fixture failed: {error}"),
        )
    })?;
    let mut journal_paths = Vec::new();
    for file in &files {
        journal_paths.push(file.path.clone());
        let encoded = encode_recovery_journal_for_tests(&file.journal);
        fs::write(&file.path, encoded.as_bytes()).map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("write retained recovery journal failed: {error}"),
            )
        })?;
    }
    let provider = WindowsRecoveryProvider::new(&root.path, &root.shadow_path)?;
    let request = RecoveryRequest::new(
        RecoveryMode::Startup,
        root.path.clone(),
        "retain-shadow".to_owned(),
        Timeout::from_millis(2_000),
        8,
    )?;
    let receipt = provider_sweep(&provider, request)?;
    assert!(!receipt.is_clean());
    assert_eq!(
        receipt.issues().first().map(RecoveryIssue::code),
        Some(ErrorCode::VerifyFailed)
    );
    assert_eq!(
        receipt
            .journals()
            .first()
            .ok_or_else(|| PlatformError::new(ErrorCode::Fatal, "missing retained receipt"))?
            .remaining_files(),
        5
    );
    assert!(journal_paths.iter().all(|path| path.exists()));
    assert!(shadow_path.is_file());
    assert_eq!(
        fs::read(&shadow_path).map_err(|error| {
            PlatformError::new(
                ErrorCode::Fatal,
                format!("read retained shadow failed: {error}"),
            )
        })?,
        workbook_bytes
    );
    Ok(())
}
