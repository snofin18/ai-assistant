//! Rollback restore tests using synthetic workbook bytes and the real private shadow store.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use super::*;
use crate::digest::sha256_bytes_fingerprint;

type TestResult<T = ()> = Result<T, String>;

static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(1);

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn create(label: &str) -> TestResult<Self> {
        let sequence = NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "assistant-task464-{label}-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path)
            .map_err(|error| format!("create test root {}: {error}", path.display()))?;
        let canonical =
            fs::canonicalize(&path).map_err(|error| format!("canonicalize test root: {error}"))?;
        let text = canonical.to_string_lossy();
        let path = text
            .strip_prefix(r"\\?\")
            .map_or_else(|| canonical.clone(), PathBuf::from);
        Ok(Self { path })
    }

    fn shadow_root(&self) -> PathBuf {
        self.path.join("shadows")
    }

    fn workbook_path(&self) -> PathBuf {
        self.path.join("book.xlsx")
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.path).is_err() && !std::thread::panicking() {
            // Best-effort cleanup after the assertion result is fixed.
        }
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> TestResult {
    fs::write(path, bytes).map_err(|error| format!("write {}: {error}", path.display()))
}

fn read_file(path: &Path) -> TestResult<Vec<u8>> {
    fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))
}

fn platform<T>(result: PlatformResult<T>) -> TestResult<T> {
    result.map_err(|error| error.to_string())
}

fn rollback_target<'a>(
    request_id: &'a str,
    shadow_id: &'a str,
    workbook: &'a Path,
    pre: &'a str,
    shadow: &'a str,
    current: &'a str,
) -> ExcelSaveHelperRollbackTarget<'a> {
    ExcelSaveHelperRollbackTarget {
        request_id,
        shadow_id,
        workbook_path: workbook,
        pre_file_sha256: pre,
        shadow_file_sha256: shadow,
        current_file_sha256: current,
    }
}

fn setup(
    label: &str,
) -> TestResult<(
    TestRoot,
    PathBuf,
    ExcelSaveHelperShadowStore,
    ExcelSaveHelperShadowEvidence,
    String,
    String,
)> {
    let root = TestRoot::create(label)?;
    let workbook = root.workbook_path();
    let pre_bytes = b"TASK-464-pre-save-workbook";
    write_file(&workbook, pre_bytes)?;
    let mut store = platform(ExcelSaveHelperShadowStore::open(root.shadow_root(), 1_024))?;
    let evidence = platform(store.capture("rollback-request", &workbook))?;
    let pre_digest = evidence.pre_file_sha256().to_owned();
    let post_bytes = b"TASK-464-post-save-workbook";
    write_file(&workbook, post_bytes)?;
    let post_digest = sha256_bytes_fingerprint(post_bytes);
    Ok((root, workbook, store, evidence, pre_digest, post_digest))
}

#[test]
fn test_save_helper_rollback_shadow_restore_verified_replaces_post_bytes() -> TestResult {
    let (_root, workbook, mut store, evidence, pre, post) = setup("success")?;
    let shadow = evidence.shadow_file_sha256().to_owned();
    let target = rollback_target(
        "rollback-request",
        evidence.shadow_id(),
        &workbook,
        &pre,
        &shadow,
        &post,
    );
    let restored = platform(store.restore_verified(&target))?;
    assert_eq!(restored.pre_file_sha256, pre);
    assert_eq!(restored.shadow_file_sha256, pre);
    assert_eq!(read_file(&workbook)?, b"TASK-464-pre-save-workbook");
    assert_eq!(sha256_bytes_fingerprint(&read_file(&workbook)?), pre);
    assert_eq!(store.active_shadow_count(), 1);
    platform(store.cleanup_verified(evidence.shadow_id()))?;
    assert_eq!(store.active_shadow_count(), 0);
    Ok(())
}

#[test]
fn test_save_helper_rollback_shadow_restore_rejects_drift_without_overwrite() -> TestResult {
    let (_root, workbook, store, evidence, pre, post) = setup("drift")?;
    let shadow = evidence.shadow_file_sha256().to_owned();
    let drifted = b"TASK-464-user-drift";
    write_file(&workbook, drifted)?;
    let target = rollback_target(
        "rollback-request",
        evidence.shadow_id(),
        &workbook,
        &pre,
        &shadow,
        &post,
    );
    let Err(error) = store.restore_verified(&target) else {
        return Err("drifted target was overwritten".to_owned());
    };
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(read_file(&workbook)?, drifted);
    assert_eq!(store.active_shadow_count(), 1);
    Ok(())
}

#[test]
fn test_save_helper_rollback_shadow_restore_rejects_corrupted_shadow() -> TestResult {
    let (root, workbook, store, evidence, pre, post) = setup("shadow-drift")?;
    let shadow = evidence.shadow_file_sha256().to_owned();
    let shadow_path = root
        .shadow_root()
        .join(format!("{}.shadow", evidence.shadow_id()));
    write_file(&shadow_path, b"corrupted-shadow")?;
    let target = rollback_target(
        "rollback-request",
        evidence.shadow_id(),
        &workbook,
        &pre,
        &shadow,
        &post,
    );
    let Err(error) = store.restore_verified(&target) else {
        return Err("corrupted shadow was accepted".to_owned());
    };
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(read_file(&workbook)?, b"TASK-464-post-save-workbook");
    assert_eq!(store.active_shadow_count(), 1);
    Ok(())
}

#[test]
fn test_save_helper_rollback_shadow_restore_rejects_missing_shadow() -> TestResult {
    let (root, workbook, store, evidence, pre, post) = setup("missing-shadow")?;
    let shadow = evidence.shadow_file_sha256().to_owned();
    let shadow_path = root
        .shadow_root()
        .join(format!("{}.shadow", evidence.shadow_id()));
    fs::remove_file(&shadow_path).map_err(|error| error.to_string())?;
    let target = rollback_target(
        "rollback-request",
        evidence.shadow_id(),
        &workbook,
        &pre,
        &shadow,
        &post,
    );
    let Err(error) = store.restore_verified(&target) else {
        return Err("missing shadow was accepted".to_owned());
    };
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(read_file(&workbook)?, b"TASK-464-post-save-workbook");
    assert_eq!(store.active_shadow_count(), 1);
    Ok(())
}

#[test]
fn test_save_helper_rollback_shadow_restore_rejects_wrong_binding() -> TestResult {
    let (_root, workbook, store, evidence, pre, post) = setup("binding")?;
    let shadow = evidence.shadow_file_sha256().to_owned();
    let target = rollback_target(
        "other-request",
        evidence.shadow_id(),
        &workbook,
        &pre,
        &shadow,
        &post,
    );
    let Err(error) = store.restore_verified(&target) else {
        return Err("wrong request binding was accepted".to_owned());
    };
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(store.active_shadow_count(), 1);
    Ok(())
}

#[test]
fn test_save_helper_rollback_publish_drift_preserves_target_and_backup() -> TestResult {
    let (root, workbook, _store, _evidence, _pre, _post) = setup("atomic-failure")?;
    let pre_bytes = b"TASK-464-pre-save-workbook";
    let post_bytes = b"TASK-464-post-save-workbook";
    let pre_digest = sha256_bytes_fingerprint(pre_bytes);
    let post_digest = sha256_bytes_fingerprint(post_bytes);
    let error = match files::restore_workbook_from_shadow_with_hook(
        &workbook,
        pre_bytes,
        &post_digest,
        &pre_digest,
        |target| {
            fs::write(target, b"TASK-464-corrupted-publish")
                .map_err(|_| PlatformError::new(ErrorCode::Fatal, "inject corrupted publish"))
        },
    ) {
        Ok(()) => return Err("corrupted publish unexpectedly succeeded".to_owned()),
        Err(error) => error,
    };
    assert_eq!(error.code(), ErrorCode::VerifyFailed);
    assert_eq!(read_file(&workbook)?, b"TASK-464-corrupted-publish");
    let backups = fs::read_dir(&root.path)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with("restore-backup"))
        })
        .collect::<Vec<_>>();
    assert_eq!(backups.len(), 1);
    let backup = backups
        .first()
        .ok_or_else(|| "rollback backup was not retained".to_owned())?;
    assert_eq!(read_file(backup)?, post_bytes);
    Ok(())
}

#[test]
fn test_save_helper_rollback_owned_publish_failure_restores_backup() -> TestResult {
    let (root, workbook, _store, _evidence, _pre, _post) = setup("owned-failure")?;
    let pre_bytes = b"TASK-464-pre-save-workbook";
    let post_bytes = b"TASK-464-post-save-workbook";
    let pre_digest = sha256_bytes_fingerprint(pre_bytes);
    let post_digest = sha256_bytes_fingerprint(post_bytes);
    let error = match files::restore_workbook_from_shadow_with_hook(
        &workbook,
        pre_bytes,
        &post_digest,
        &pre_digest,
        |_| {
            Err(PlatformError::new(
                ErrorCode::TargetUnresponsive,
                "injected owned publish failure",
            ))
        },
    ) {
        Ok(()) => return Err("owned publish failure unexpectedly succeeded".to_owned()),
        Err(error) => error,
    };
    assert_eq!(error.code(), ErrorCode::TargetUnresponsive);
    assert_eq!(read_file(&workbook)?, post_bytes);
    let backup_count = fs::read_dir(&root.path)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .ends_with("restore-backup")
        })
        .count();
    assert_eq!(backup_count, 0);
    Ok(())
}

#[test]
fn test_save_helper_rollback_backup_copy_restore_preserves_conflict() -> TestResult {
    let root = TestRoot::create("backup-copy")?;
    let target = root.path.join("book.xlsx");
    let backup = root.path.join("book.xlsx.restore-backup");
    write_file(&backup, b"TASK-464-backup-bytes")?;
    platform(rollback::restore_backup_by_copy(&target, &backup))?;
    assert_eq!(read_file(&target)?, b"TASK-464-backup-bytes");
    assert!(!backup.exists());

    write_file(&backup, b"TASK-464-backup-bytes")?;
    write_file(&target, b"TASK-464-user-file")?;
    let Err(error) = rollback::restore_backup_by_copy(&target, &backup) else {
        return Err("backup copy overwrote a reappeared target".to_owned());
    };
    assert_eq!(error.code(), ErrorCode::UserInteraction);
    assert_eq!(read_file(&target)?, b"TASK-464-user-file");
    assert_eq!(read_file(&backup)?, b"TASK-464-backup-bytes");
    Ok(())
}
