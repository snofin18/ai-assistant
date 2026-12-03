//! Unit tests for the Excel save-helper Host launch request.

use std::path::PathBuf;
use std::time::Duration;

use assistant_platform_api::{ErrorCode, PlatformResult};

use super::*;

fn launch_request() -> PlatformResult<HelperLaunchRequest> {
    HelperLaunchRequest::new(
        PathBuf::from(r"C:\helper\assistant-excel-save-helper.exe"),
        "assistant-task425-pipe".to_owned(),
        "TASK425_HELPER_TOKEN".to_owned(),
        PathBuf::from(r"C:\Host\assistant-host.exe"),
        PathBuf::from(r"C:\journal"),
        Duration::from_millis(5_000),
    )
}

#[test]
fn test_helper_launch_request_uses_fixed_arguments_and_bounds() -> PlatformResult<()> {
    let request = launch_request()?;
    let arguments = request.arguments();
    assert_eq!(arguments.len(), 10);
    assert_eq!(
        arguments.first().and_then(|value| value.to_str()),
        Some("--pipe")
    );
    assert_eq!(
        arguments.get(1).and_then(|value| value.to_str()),
        Some("assistant-task425-pipe")
    );
    assert_eq!(
        arguments.get(6).and_then(|value| value.to_str()),
        Some("--journal-root")
    );
    assert_eq!(
        arguments.get(7).and_then(|value| value.to_str()),
        Some(r"C:\journal")
    );
    assert_eq!(
        arguments.last().and_then(|value| value.to_str()),
        Some("5000")
    );

    assert!(
        HelperLaunchRequest::new(
            PathBuf::from(r"C:\helper\bad.exe"),
            "bad/pipe".to_owned(),
            "TASK425_TOKEN".to_owned(),
            PathBuf::from(r"C:\Host\host.exe"),
            PathBuf::from(r"C:\journal"),
            Duration::from_millis(5_000),
        )
        .is_err()
    );
    assert!(
        HelperLaunchRequest::new(
            PathBuf::from(r"C:\helper\bad.exe"),
            "pipe".to_owned(),
            "bad-name".to_owned(),
            PathBuf::from(r"C:\Host\host.exe"),
            PathBuf::from(r"C:\journal"),
            Duration::from_millis(5_000),
        )
        .is_err()
    );
    assert!(
        HelperLaunchRequest::new(
            PathBuf::from(r"C:\helper\bad.exe"),
            "pipe".to_owned(),
            "TASK425_TOKEN".to_owned(),
            PathBuf::from(r"C:\Host\host.exe"),
            PathBuf::from(r"C:\journal"),
            Duration::from_millis(99),
        )
        .is_err()
    );
    assert!(
        request
            .command("short")
            .is_err_and(|error| error.code() == ErrorCode::ToolInvalidArgs)
    );
    Ok(())
}
