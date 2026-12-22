//! Unit tests for the Excel save-helper Host launch request.

use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformResult};

use super::*;
use crate::excel_save_helper_recovery_runtime::{
    CleanControlExpectation, CleanControlObservation, ProcessIdentity as RecoveryProcessIdentity,
    RecoveryAction, RecoveryProcessState, cleanup_clean_control_journals, decide_recovery_action,
};

fn launch_request() -> PlatformResult<HelperLaunchRequest> {
    HelperLaunchRequest::new(
        PathBuf::from(r"C:\helper\assistant-excel-save-helper.exe"),
        "assistant-task425-pipe".to_owned(),
        "TASK425_HELPER_TOKEN".to_owned(),
        PathBuf::from(r"C:\Host\assistant-host.exe"),
        HelperLaunchRoots::new(PathBuf::from(r"C:\journal"), PathBuf::from(r"C:\shadow")),
        Duration::from_millis(5_000),
    )
}

#[test]
fn test_helper_launch_request_uses_fixed_arguments_and_bounds() -> PlatformResult<()> {
    let request = launch_request()?;
    let arguments = request.arguments();
    assert_eq!(arguments.len(), 12);
    for (index, expected) in [
        (0, "--pipe"),
        (1, "assistant-task425-pipe"),
        (6, "--journal-root"),
        (7, r"C:\journal"),
        (8, "--shadow-root"),
        (9, r"C:\shadow"),
        (10, "--timeout-ms"),
        (11, "5000"),
    ] {
        assert_eq!(
            arguments.get(index).and_then(|value| value.to_str()),
            Some(expected)
        );
    }
    assert!(
        request
            .command("short")
            .is_err_and(|error| error.code() == ErrorCode::ToolInvalidArgs)
    );
    Ok(())
}

#[test]
fn test_helper_launch_request_rejects_invalid_inputs() {
    let request = |pipe: &str, token: &str, shadow: &str, timeout_ms: u64| {
        HelperLaunchRequest::new(
            PathBuf::from(r"C:\helper\bad.exe"),
            pipe.to_owned(),
            token.to_owned(),
            PathBuf::from(r"C:\Host\host.exe"),
            HelperLaunchRoots::new(PathBuf::from(r"C:\journal"), PathBuf::from(shadow)),
            Duration::from_millis(timeout_ms),
        )
    };
    assert!(request("bad/pipe", "TASK425_TOKEN", r"C:\shadow", 5_000).is_err());
    assert!(request("pipe", "bad-name", r"C:\shadow", 5_000).is_err());
    assert!(request("pipe", "TASK425_TOKEN", r"C:\shadow", 99).is_err());
    for shadow in [
        "relative-shadow",
        r"\\server\share\shadow",
        r"C:\shadow.",
        r"C:\journal\.\shadow",
    ] {
        assert!(
            request("pipe", "TASK425_TOKEN", shadow, 5_000).is_err(),
            "invalid shadow root was accepted: {shadow}"
        );
    }
}

#[test]
fn test_helper_launch_request_rejects_overlapping_roots_with_path_aliases() {
    let request = |journal: &str, shadow: &str| {
        HelperLaunchRequest::new(
            PathBuf::from(r"C:\helper\assistant-excel-save-helper.exe"),
            "assistant-task425-pipe".to_owned(),
            "TASK425_HELPER_TOKEN".to_owned(),
            PathBuf::from(r"C:\Host\assistant-host.exe"),
            HelperLaunchRoots::new(PathBuf::from(journal), PathBuf::from(shadow)),
            Duration::from_millis(5_000),
        )
    };

    assert!(request(r"C:\journal", r"C:\journal").is_err());
    assert!(request(r"C:\journal", r"C:\journal\shadow").is_err());
    assert!(request(r"C:\journal\child", r"C:\journal").is_err());
    assert!(request(r"C:\journal", r"\\?\C:\journal").is_err());
    assert!(request(r"C:\journal", r"\\?\C:\shadow").is_err());
    assert!(request(r"C:\journal", r"C:\journal\.\shadow").is_err());
    assert!(request(r"C:\journal", r"C://shadow").is_err());
    assert!(request(r"C:\journal", r"C:/Journal").is_err());
    assert!(request(r"C:\journal", r"C:\journal-other").is_ok());
}

#[test]
fn test_helper_launch_request_rejects_mapped_remote_shadow_drive() {
    assert!(validate_shadow_root_drive_type(DRIVE_REMOTE).is_err());
    assert!(validate_shadow_root_drive_type(3).is_ok());
    assert!(
        normalize_canonical_shadow_root_target(Path::new(r"\\?\UNC\server\share\shadow")).is_err()
    );
    assert_eq!(
        normalize_canonical_shadow_root_target(Path::new(r"\\?\C:\shadow")).ok(),
        Some(PathBuf::from(r"C:\shadow"))
    );
}

#[test]
fn test_supervisor_test_only_recovery_helpers_fail_closed() {
    let helper_identity = ProcessIdentity {
        process_id: 4_741,
        start_time_100ns: 47_410,
        executable_path: r"C:\helper\assistant-excel-save-helper.exe".to_owned(),
    };
    let recovery_helper_identity = RecoveryProcessIdentity {
        process_id: 4_741,
        start_time_100ns: 47_410,
        executable_path: r"C:\helper\assistant-excel-save-helper.exe".to_owned(),
    };
    assert_eq!(
        decide_recovery_action(
            RecoveryProcessState::Missing,
            Some(RecoveryProcessState::Missing)
        ),
        RecoveryAction::CheckJournalProof
    );
    let expectation = CleanControlExpectation {
        start_request_id: "start-474",
        task_id: 474,
        session_id: 474,
        helper_identity: &recovery_helper_identity,
        pipe_nonce: "assistant-task474-pipe",
    };
    let observation = CleanControlObservation {
        clean_response_observed: false,
        helper_state: RecoveryProcessState::Missing,
    };
    let cleanup_error = cleanup_clean_control_journals(
        Path::new(r"C:\nonexistent-task474-root"),
        1,
        &expectation,
        observation,
    )
    .err();
    assert_eq!(
        cleanup_error.map(|error| error.code()),
        Some(assistant_platform_api::ErrorCode::ToolInvalidArgs)
    );

    let termination_error = terminate_recovery_excel(
        &helper_identity,
        RecoveryProcessState::Matching,
        RecoveryProcessState::Matching,
    )
    .err();
    assert_eq!(
        termination_error.map(|error| error.code()),
        Some(assistant_platform_api::ErrorCode::ToolInvalidArgs)
    );
}
