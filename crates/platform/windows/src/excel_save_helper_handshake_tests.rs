//! Real-process `NamedPipe` handshake tests for the Excel save helper skeleton.
//!
//! The parent test launches this test executable as a helper child, captures its
//! complete process identity through the existing safe platform helper, and
//! drives `assistant-ipc` over a real local `NamedPipe`. No Excel, COM, workbook,
//! or GUI resource is touched.

#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use assistant_ipc::{
    IpcError, NamedPipeTransport, ServerHello, Transport, client_handshake, generate_session_id,
    local_control_excel_save_helper_capability,
};
use assistant_platform_api::{ErrorCode, PlatformError, PlatformResult};

use crate::excel_process::{ExcelProcessIdentity, process_identity};
use crate::excel_save_helper_control::{ExcelIdentity, WritableWorkbookOpen};
use crate::excel_save_helper_server::{
    HelperExitCode, HelperOptions, HelperServerError, normalize_canonical_shadow_root_target,
    parse_arguments, run_from_cli_with_writable_open, serve_once_with_writable_open,
    validate_shadow_root_drive_type,
};

const CHILD_MODE_ENVIRONMENT: &str = "TASK423_HELPER_MODE";
const CHILD_PIPE_ENVIRONMENT: &str = "TASK423_HELPER_PIPE";
const CHILD_HOST_IMAGE_ENVIRONMENT: &str = "TASK423_HELPER_HOST_IMAGE";
const CHILD_JOURNAL_ROOT_ENVIRONMENT: &str = "TASK434_HELPER_JOURNAL_ROOT";
const CHILD_SHADOW_ROOT_ENVIRONMENT: &str = "TASK463_HELPER_SHADOW_ROOT";
const CHILD_TIMEOUT_ENVIRONMENT: &str = "TASK423_HELPER_TIMEOUT_MS";
const CHILD_TOKEN_ENVIRONMENT: &str = "TASK423_HELPER_TOKEN";
const CHILD_TEST_NAME: &str = "excel_save_helper_handshake_tests::helper_process_entrypoint";
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

struct ControlOnlyWritableOpen;

impl WritableWorkbookOpen for ControlOnlyWritableOpen {
    fn open_writable(&mut self, _workbook_path: &Path) -> PlatformResult<ExcelIdentity> {
        Err(PlatformError::new(
            ErrorCode::CapabilityMissing,
            "handshake test helper does not own Excel",
        ))
    }

    fn cleanup_open(&mut self) -> PlatformResult<()> {
        // STUB(TASK-450): this fake opener never creates Excel.
        Ok(())
    }
}

fn run_from_cli(
    arguments: impl IntoIterator<Item = std::ffi::OsString>,
) -> Result<(), HelperServerError> {
    run_from_cli_with_writable_open(arguments, Box::new(ControlOnlyWritableOpen))
}

fn serve_once(options: &HelperOptions, token: &str) -> Result<(), HelperServerError> {
    serve_once_with_writable_open(options, token, Box::new(ControlOnlyWritableOpen))
}

struct HelperConfiguration {
    pipe_name: String,
    token: String,
    allowed_host_image: String,
    journal_root: TestJournalRoot,
    shadow_root: TestJournalRoot,
}

struct TestJournalRoot {
    path: PathBuf,
}

impl TestJournalRoot {
    fn new(session: &str) -> Self {
        Self::new_with_kind("journal", session)
    }

    fn shadow(session: &str) -> Self {
        Self::new_with_kind("shadow", session)
    }

    fn new_with_kind(kind: &str, session: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("assistant-task434-handshake-{kind}-{session}"));
        fs::create_dir_all(&path).unwrap_or_else(|_| std::process::abort());
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestJournalRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct ChildGuard {
    child: Option<Child>,
}

impl ChildGuard {
    const fn new(child: Child) -> Self {
        Self { child: Some(child) }
    }

    fn process_id(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    fn finish(mut self) -> ExitStatus {
        let Some(child) = self.child.as_mut() else {
            std::process::abort();
        };
        let status = child.wait().unwrap_or_else(|_| std::process::abort());
        self.child.take();
        status
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let Some(child) = self.child.as_mut() else {
            return;
        };
        match child.try_wait() {
            Ok(Some(_)) => {}
            Ok(None) => {
                if child.kill().is_err() {
                    std::process::abort();
                }
            }
            Err(_) => std::process::abort(),
        }
        if child.wait().is_err() {
            std::process::abort();
        }
    }
}

#[test]
fn helper_process_entrypoint() {
    let Ok(mode) = std::env::var(CHILD_MODE_ENVIRONMENT) else {
        return;
    };
    if mode != "1" {
        return;
    }

    let options = options_from_environment();
    assert!(options.is_ok(), "helper test options: {options:?}");
    let Ok(options) = options else {
        return;
    };
    let token = std::env::var(CHILD_TOKEN_ENVIRONMENT);
    assert!(token.is_ok(), "helper test token missing");
    let Ok(token) = token else {
        return;
    };
    let outcome = serve_once(&options, &token);
    assert!(outcome.is_ok(), "helper handshake outcome: {outcome:?}");
}

#[test]
fn test_excel_save_helper_handshake_arguments_are_bounded() {
    assert_eq!(HelperExitCode::Success.status(), 0);
    assert_eq!(
        HelperServerError::CleanupIncident.exit_code(),
        HelperExitCode::CleanupIncident
    );
    assert_eq!(HelperExitCode::CleanupIncident.status(), 6);

    let unknown = run_from_cli(vec![std::ffi::OsString::from("--run")]);
    assert!(matches!(unknown, Err(HelperServerError::InvalidArguments)));
    if let Err(error) = unknown {
        assert_eq!(error.exit_code(), HelperExitCode::InvalidArguments);
    }

    let duplicate = run_from_cli(vec![
        std::ffi::OsString::from("--pipe"),
        std::ffi::OsString::from("first"),
        std::ffi::OsString::from("--pipe"),
        std::ffi::OsString::from("second"),
    ]);
    assert!(matches!(
        duplicate,
        Err(HelperServerError::InvalidArguments)
    ));

    let invalid_pipe = run_from_cli(vec![
        std::ffi::OsString::from("--pipe"),
        std::ffi::OsString::from("two words"),
    ]);
    assert!(matches!(
        invalid_pipe,
        Err(HelperServerError::InvalidArguments)
    ));

    let invalid_timeout = run_from_cli(vec![
        std::ffi::OsString::from("--timeout-ms"),
        std::ffi::OsString::from("30001"),
    ]);
    assert!(matches!(
        invalid_timeout,
        Err(HelperServerError::InvalidArguments)
    ));

    let missing_token = run_from_cli(vec![
        std::ffi::OsString::from("--pipe"),
        std::ffi::OsString::from("assistant-task423-valid"),
        std::ffi::OsString::from("--token-env"),
        std::ffi::OsString::from("TASK423_DEFINITELY_MISSING_TOKEN"),
        std::ffi::OsString::from("--host-image"),
        std::ffi::OsString::from(r"C:\host.exe"),
        std::ffi::OsString::from("--journal-root"),
        std::ffi::OsString::from(std::env::temp_dir()),
        std::ffi::OsString::from("--shadow-root"),
        std::ffi::OsString::from(r"C:\shadow-root"),
        std::ffi::OsString::from("--timeout-ms"),
        std::ffi::OsString::from("5000"),
    ]);
    assert!(matches!(
        missing_token,
        Err(HelperServerError::TokenEnvironment)
    ));
}

#[test]
fn test_excel_save_helper_handshake_arguments_reject_invalid_values() {
    let invalid_cases = [
        ("--pipe", r"..\escape".to_string()),
        ("--pipe", r"\\server\pipe".to_string()),
        ("--pipe", "a".repeat(201)),
        ("--token-env", "bad-name".to_string()),
        ("--token-env", "a".repeat(129)),
        ("--host-image", "relative.exe".to_string()),
        ("--host-image", format!(r"C:\{}", "a".repeat(32_768))),
        ("--shadow-root", "relative-shadow".to_string()),
        ("--shadow-root", r"\\server\share".to_string()),
        ("--shadow-root", format!(r"C:\{}", "a".repeat(1_024))),
        ("--shadow-root", r"C:\parent\..\shadow".to_string()),
        ("--shadow-root", r"C:\journal\.\shadow".to_string()),
        ("--shadow-root", r"C://shadow".to_string()),
        ("--shadow-root", r"\\?\C:\shadow".to_string()),
        ("--shadow-root", r"C:\shadow.".to_string()),
        ("--shadow-root", r"C:\shadow ".to_string()),
        ("--timeout-ms", "99".to_string()),
        ("--timeout-ms", "30001".to_string()),
        ("--timeout-ms", "not-a-number".to_string()),
    ];
    for (flag, value) in invalid_cases {
        let arguments = replace_argument(flag, &value);
        assert!(
            parse_arguments(arguments).is_err(),
            "invalid helper argument was accepted: {flag}={value}"
        );
    }
    let overlapping_root = std::env::temp_dir().to_string_lossy().into_owned();
    assert!(matches!(
        parse_arguments(replace_argument("--shadow-root", &overlapping_root)),
        Err(HelperServerError::InvalidArguments)
    ));
}

#[test]
fn test_excel_save_helper_handshake_rejects_aliased_or_overlapping_shadow_roots() {
    let fixture = TestJournalRoot::new(&format!("roots-{}", std::process::id()));
    let journal = fixture.path().join("journal");
    let shadow = fixture.path().join("shadow");
    fs::create_dir_all(&journal).unwrap_or_else(|_| std::process::abort());
    fs::create_dir_all(&shadow).unwrap_or_else(|_| std::process::abort());

    let options = |journal_root: &Path, shadow_root: &Path| {
        HelperOptions::new(
            "assistant-task463-roots".to_owned(),
            "TASK463_TOKEN".to_owned(),
            r"C:\host.exe".to_owned(),
            journal_root.to_path_buf(),
            shadow_root.to_path_buf(),
            Duration::from_secs(1),
        )
    };

    let parent_alias = journal.join("..").join("shadow");
    assert!(matches!(
        options(&parent_alias, &shadow),
        Err(HelperServerError::InvalidArguments)
    ));

    let canonical_shadow = fs::canonicalize(&shadow).unwrap_or_else(|_| std::process::abort());
    let verbatim_shadow = if canonical_shadow.to_string_lossy().starts_with(r"\\?\") {
        canonical_shadow
    } else {
        PathBuf::from(format!(r"\\?\{}", canonical_shadow.to_string_lossy()))
    };
    assert!(matches!(
        options(&shadow, &verbatim_shadow),
        Err(HelperServerError::InvalidArguments)
    ));
    let disjoint_verbatim = PathBuf::from(format!(
        r"\\?\{}",
        fixture.path().join("verbatim-shadow").display()
    ));
    assert!(matches!(
        options(&journal, &disjoint_verbatim),
        Err(HelperServerError::InvalidArguments)
    ));

    let dotted_shadow = PathBuf::from(format!(r"{}\.\nested-shadow", fixture.path().display()));
    assert!(matches!(
        options(&journal, &dotted_shadow),
        Err(HelperServerError::InvalidArguments)
    ));

    let nested_shadow = journal.join("nested-shadow");
    assert!(matches!(
        options(&journal, &nested_shadow),
        Err(HelperServerError::InvalidArguments)
    ));

    let ambiguous_shadow = fixture.path().join("shadow.");
    assert!(matches!(
        options(&journal, &ambiguous_shadow),
        Err(HelperServerError::InvalidArguments)
    ));

    let disjoint_shadow = fixture.path().join("disjoint-shadow");
    assert!(options(&journal, &disjoint_shadow).is_ok());
}

#[test]
fn test_excel_save_helper_handshake_rejects_mapped_remote_shadow_drive() {
    assert!(matches!(
        validate_shadow_root_drive_type(4),
        Err(HelperServerError::InvalidArguments)
    ));
    assert!(validate_shadow_root_drive_type(3).is_ok());
    assert!(matches!(
        normalize_canonical_shadow_root_target(Path::new(r"\\?\UNC\server\share\shadow")),
        Err(HelperServerError::InvalidArguments)
    ));
    assert_eq!(
        normalize_canonical_shadow_root_target(Path::new(r"\\?\C:\shadow")).ok(),
        Some(PathBuf::from(r"C:\shadow"))
    );
}

fn replace_argument(flag: &str, value: &str) -> Vec<std::ffi::OsString> {
    let mut arguments = vec![
        std::ffi::OsString::from("--pipe"),
        std::ffi::OsString::from("assistant-task423-valid"),
        std::ffi::OsString::from("--token-env"),
        std::ffi::OsString::from("TASK423_TOKEN"),
        std::ffi::OsString::from("--host-image"),
        std::ffi::OsString::from(r"C:\host.exe"),
        std::ffi::OsString::from("--journal-root"),
        std::ffi::OsString::from(std::env::temp_dir()),
        std::ffi::OsString::from("--shadow-root"),
        std::ffi::OsString::from(r"C:\shadow-root"),
        std::ffi::OsString::from("--timeout-ms"),
        std::ffi::OsString::from("5000"),
    ];
    let mut replace_next = false;
    for argument in &mut arguments {
        if replace_next {
            *argument = std::ffi::OsString::from(value);
            return arguments;
        }
        if argument == flag {
            replace_next = true;
        }
    }
    arguments
}

#[test]
fn test_excel_save_helper_real_process_handshake_succeeds() {
    let configuration = helper_configuration();
    let child = spawn_helper(&configuration);
    let identity = capture_child_identity(&child);
    assert_eq!(identity.process_id, child.process_id().unwrap_or(0));
    assert!(identity.start_time_100ns > 0);
    assert!(image_paths_match(
        &identity.executable_path,
        &configuration.allowed_host_image
    ));

    let handshake = connect_and_handshake(&configuration);
    assert!(handshake.is_ok(), "client handshake failed");
    let Ok(server_hello) = handshake else {
        std::process::abort();
    };
    assert_eq!(server_hello.version, assistant_ipc::IPC_PROTOCOL_VERSION);
    assert!(
        server_hello.capabilities.iter().any(|capability| {
            capability.id == assistant_ipc::LOCAL_CONTROL_EXCEL_SAVE_HELPER_V1
        })
    );
    assert!(assistant_ipc::SessionId::parse(server_hello.session_id).is_ok());

    drop(child);
}

#[test]
fn test_excel_save_helper_rejects_wrong_host_before_handshake() {
    let mut configuration = helper_configuration();
    configuration.allowed_host_image = format!("{}.not-the-host", configuration.allowed_host_image);
    let child = spawn_helper(&configuration);
    let identity = capture_child_identity(&child);
    assert!(identity.start_time_100ns > 0);

    let handshake = connect_and_handshake(&configuration);
    assert!(
        handshake.is_err(),
        "wrong-host handshake unexpectedly passed"
    );

    let status = child.finish();
    assert!(
        !status.success(),
        "wrong-host helper unexpectedly succeeded"
    );
}

#[test]
fn test_excel_save_helper_rejects_wrong_token() {
    let configuration = helper_configuration();
    let child = spawn_helper(&configuration);
    let identity = capture_child_identity(&child);
    assert!(identity.start_time_100ns > 0);

    let wrong_token = "ffffffffffffffffffffffffffffffff";
    let handshake = client_handshake_for(&configuration.pipe_name, wrong_token);
    assert!(
        handshake.is_err(),
        "wrong-token handshake unexpectedly passed"
    );

    let status = child.finish();
    assert!(
        !status.success(),
        "wrong-token helper unexpectedly succeeded"
    );
}

fn helper_configuration() -> HelperConfiguration {
    let session = generate_session_id();
    assert!(session.is_ok(), "helper session generation failed");
    let Ok(session) = session else {
        std::process::abort();
    };
    let current_executable = std::env::current_exe();
    assert!(current_executable.is_ok(), "current executable unavailable");
    let Ok(current_executable) = current_executable else {
        std::process::abort();
    };
    HelperConfiguration {
        pipe_name: format!("assistant-task423-{session}"),
        token: session.to_string(),
        allowed_host_image: current_executable.to_string_lossy().into_owned(),
        journal_root: TestJournalRoot::new(session.as_str()),
        shadow_root: TestJournalRoot::shadow(session.as_str()),
    }
}

fn options_from_environment() -> Result<HelperOptions, HelperServerError> {
    let pipe_name = environment_value(CHILD_PIPE_ENVIRONMENT)?;
    let allowed_host_image = environment_value(CHILD_HOST_IMAGE_ENVIRONMENT)?;
    let journal_root = environment_value(CHILD_JOURNAL_ROOT_ENVIRONMENT)?;
    let shadow_root = environment_value(CHILD_SHADOW_ROOT_ENVIRONMENT)?;
    let timeout_ms = environment_value(CHILD_TIMEOUT_ENVIRONMENT)?;
    let timeout = timeout_ms
        .parse::<u64>()
        .map_err(|_| HelperServerError::InvalidArguments)?;
    HelperOptions::new(
        pipe_name,
        CHILD_TOKEN_ENVIRONMENT.to_string(),
        allowed_host_image,
        PathBuf::from(journal_root),
        PathBuf::from(shadow_root),
        Duration::from_millis(timeout),
    )
}

fn environment_value(name: &'static str) -> Result<String, HelperServerError> {
    let value = std::env::var(name).map_err(|_| HelperServerError::InvalidArguments)?;
    if value.is_empty() {
        return Err(HelperServerError::InvalidArguments);
    }
    Ok(value)
}

fn spawn_helper(configuration: &HelperConfiguration) -> ChildGuard {
    let current_executable = std::env::current_exe();
    assert!(current_executable.is_ok(), "current executable unavailable");
    let Ok(current_executable) = current_executable else {
        std::process::abort();
    };
    let child = Command::new(current_executable)
        .arg("--exact")
        .arg(CHILD_TEST_NAME)
        .env(CHILD_MODE_ENVIRONMENT, "1")
        .env(CHILD_PIPE_ENVIRONMENT, &configuration.pipe_name)
        .env(
            CHILD_HOST_IMAGE_ENVIRONMENT,
            &configuration.allowed_host_image,
        )
        .env(
            CHILD_JOURNAL_ROOT_ENVIRONMENT,
            configuration.journal_root.path(),
        )
        .env(
            CHILD_SHADOW_ROOT_ENVIRONMENT,
            configuration.shadow_root.path(),
        )
        .env(CHILD_TIMEOUT_ENVIRONMENT, "5000")
        .env(CHILD_TOKEN_ENVIRONMENT, &configuration.token)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    assert!(child.is_ok(), "helper process spawn failed");
    child.map_or_else(|_| std::process::abort(), ChildGuard::new)
}

fn capture_child_identity(child: &ChildGuard) -> ExcelProcessIdentity {
    let process_id = child.process_id();
    assert!(process_id.is_some(), "helper process id is unavailable");
    let process_id = process_id.unwrap_or(0);
    let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
    loop {
        let identity = process_identity(process_id);
        assert!(
            identity.is_ok(),
            "helper identity query failed: {identity:?}"
        );
        let Ok(identity) = identity else {
            std::process::abort();
        };
        if let Some(identity) = identity {
            return identity;
        }
        let within_deadline = Instant::now() < deadline;
        assert!(within_deadline, "helper identity did not become available");
        if !within_deadline {
            std::process::abort();
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn connect_and_handshake(configuration: &HelperConfiguration) -> Result<ServerHello, IpcError> {
    client_handshake_for(&configuration.pipe_name, &configuration.token)
}

fn client_handshake_for(pipe_name: &str, token: &str) -> Result<ServerHello, IpcError> {
    let mut transport = NamedPipeTransport::client(pipe_name)?;
    transport.connect(HANDSHAKE_TIMEOUT)?;
    let capability =
        local_control_excel_save_helper_capability().unwrap_or_else(|_| std::process::abort());
    client_handshake(&mut transport, token, vec![capability], HANDSHAKE_TIMEOUT)
}

fn image_paths_match(expected: &str, actual: &str) -> bool {
    normalize_image_path(expected) == normalize_image_path(actual)
}

fn normalize_image_path(path: &str) -> String {
    let without_extended_prefix = path.strip_prefix(r"\\?\").unwrap_or(path);
    without_extended_prefix
        .replace('/', "\\")
        .to_ascii_lowercase()
}
