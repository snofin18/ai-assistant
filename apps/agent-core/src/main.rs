//! Executable self-check and production composition roots.
//!
//! `--self-check` proves the assembly point is executable with deterministic
//! dependencies. `--production` assembles the adapter tools, task-package Plan
//! source, `RuntimeExecutor`, and UI event source for the 1a dry run.

#[cfg(windows)]
mod browser_runtime;
#[cfg(windows)]
mod browser_task_runtime;
#[cfg(windows)]
mod excel_t22_runtime;
#[cfg(windows)]
mod excel_t22_windows;
#[cfg(windows)]
pub use excel_t22_windows::WindowsExcelT22CompositionRoot;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use assistant_agent_core::{
    AdapterKind, HostAssembly, HostAssemblyError, HostAssemblyInput, ProductionConfig,
    ProductionError, StorageBlobSink, TaskControlHandler, UiServerConfig, assemble_production_host,
    serve_until_human_decision_with_events, serve_with_events,
};
use assistant_audit::Durability;
use assistant_core::{
    AppMapFileReader, AppMapReadError, CompressionError, ContextFragment, ContextSummary,
    HistoryCompressor, MemoryRetrievalError, MemoryRetrievalHit, MemoryRetriever,
};
use assistant_model_gateway::{
    CompletionEvent, CompletionRequest, CompletionStream, DurationMs, FinishReason, Message,
    ModelGatewayError, ModelId, ModelProvider, ModelResult, ModelRouter, NoJitter, Pricing,
    ProviderCapabilities, ProviderFeatures, SystemMonotonicClock, ThreadSleeper, TokenCount, Usage,
};
use assistant_platform_windows::WindowsPlatform;
use assistant_policy::RuleSet;
use assistant_storage::{Clock, MemoryQuery, SystemClock};
use assistant_tool_bus::ToolRegistry;
use serde_json::{Map, Value};

struct EmptyRetriever;

impl MemoryRetriever for EmptyRetriever {
    fn retrieve(
        &self,
        _query: &MemoryQuery,
    ) -> Result<Vec<MemoryRetrievalHit>, MemoryRetrievalError> {
        Ok(Vec::new())
    }
}

struct EmptyReader;

impl AppMapFileReader for EmptyReader {
    fn read_to_string(&self, _relative_path: &std::path::Path) -> Result<String, AppMapReadError> {
        Err(AppMapReadError::NotFound)
    }
}

struct NoopCompressor;

impl HistoryCompressor for NoopCompressor {
    fn summarize(
        &self,
        _fragments: &[ContextFragment],
    ) -> Result<ContextSummary, CompressionError> {
        Err(CompressionError::new(
            "compressor_unavailable",
            assistant_protocol::ErrorCode::CapabilityMissing,
            "self-check does not invoke context compression",
        ))
    }
}

struct NoopStream {
    step: u8,
}

impl CompletionStream for NoopStream {
    fn next_event(
        &mut self,
        _cancellation: &assistant_model_gateway::CancellationToken,
        _timeout: DurationMs,
    ) -> ModelResult<Option<CompletionEvent>> {
        let event = match self.step {
            0 => CompletionEvent::Usage(Usage::new(
                TokenCount::new(1),
                TokenCount::new(1),
                TokenCount::new(1),
            )),
            1 => CompletionEvent::Finished(FinishReason::Stop),
            _ => return Ok(None),
        };
        self.step = self.step.saturating_add(1);
        Ok(Some(event))
    }
}

struct NoopProvider {
    model_id: ModelId,
}

impl NoopProvider {
    fn new() -> Result<Self, ModelGatewayError> {
        Ok(Self {
            model_id: ModelId::new("self_check")?,
        })
    }
}

impl ModelProvider for NoopProvider {
    fn model_id(&self) -> &ModelId {
        &self.model_id
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities::new(ProviderFeatures::STREAMING, TokenCount::new(8_192))
    }

    fn pricing(&self) -> Pricing {
        Pricing::new(1, 1, 1)
    }

    fn count_tokens(&self, messages: &[Message]) -> ModelResult<TokenCount> {
        Ok(TokenCount::new(
            u64::try_from(messages.len()).unwrap_or(u64::MAX).max(1),
        ))
    }

    fn complete(
        &self,
        _request: CompletionRequest,
        _cancellation: assistant_model_gateway::CancellationToken,
    ) -> ModelResult<Box<dyn CompletionStream>> {
        Ok(Box::new(NoopStream { step: 0 }))
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    // ADR-0092 细则 3：进程级 DPI 感知必须在任何窗口创建 / DPI 查询**之前**声明。
    // 不声明会让坐标口径与窗口截图一起被 DPI 虚拟化（截图会只拿到窗口左上角一块，
    // 见 docs/memory/apps/paint.md §12.5）。
    if let Err(error) = assistant_platform_windows::enable_per_monitor_v2_dpi_awareness() {
        report_error(&format!("per-monitor-v2 DPI awareness: {error}"));
        return ExitCode::FAILURE;
    }
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    if arguments.is_empty()
        || (arguments.len() == 1
            && arguments
                .first()
                .is_some_and(|argument| argument == "--self-check"))
    {
        return match run_self_check().await {
            Ok(()) => {
                if report_ok() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(error) => {
                let _ = report_error(&error.to_string());
                ExitCode::from(2)
            }
        };
    }
    if arguments
        .first()
        .is_some_and(|argument| argument == "--production")
    {
        let rest = arguments.get(1..).unwrap_or(&[]);
        return match parse_production_options(rest) {
            Ok(options) => match Box::pin(run_production(options.config, options.serve_ui)).await {
                Ok(report) => {
                    if report_production_ok(&report) {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::FAILURE
                    }
                }
                Err(error) => {
                    let _ = report_error(&error.to_string());
                    ExitCode::from(2)
                }
            },
            Err(reason) => {
                let _ = report_error(&reason);
                ExitCode::from(2)
            }
        };
    }
    if let Some(code) = run_excel_t22_cli(&arguments).await {
        return code;
    }
    if let Some(code) = run_browser_cli(&arguments).await {
        return code;
    }
    let _ = report_error(
        "usage: assistant-agent-core [--self-check | --production \
         [--task-package <path>] --ui-peer <path> [--task-inputs <path>] [--adapter-root <path>] \
         [--adapter-kind notepad|paint] [--document-mode existing|new] [--data-root <path>] [--ui-pipe <name>] \
         [--ui-token-env <name>] [--serve-ui] | --browser-runtime-check \
         --browser edge|chrome --browser-executable <path> --browser-profile-root <absolute-path> \
         [--browser-profile-id <id>] [--browser-adapter-root <path>] \
         [--browser-session-timeout-ms <100..300000>] | --browser-task-run \
         --task-package <path> [--task-inputs <path>] --output <absolute-new-path> \
         [--csv-output <absolute-new-path> --csv-base-url <http-or-https-origin>] \
         [--approve-step <plan-step-id>]... \
         --browser edge|chrome --browser-executable <path> --browser-profile-root <absolute-path> \
         [--browser-profile-id <id>] [--browser-adapter-root <path>] \
         [--browser-session-timeout-ms <100..300000>] | --excel-t22-runtime-check \
         --helper-executable <path> --host-image <path> \
         --journal-root <absolute-path> --shadow-root <absolute-path> \
         --timeout-ms <100..30000>]",
    );
    ExitCode::from(2)
}

#[cfg(windows)]
async fn run_excel_t22_cli(arguments: &[String]) -> Option<ExitCode> {
    match arguments.first().map(String::as_str) {
        Some("--excel-t22-runtime-check") => Some(excel_t22_runtime::run_cli(arguments).await),
        _ => None,
    }
}

#[cfg(not(windows))]
async fn run_excel_t22_cli(arguments: &[String]) -> Option<ExitCode> {
    std::future::ready(()).await;
    match arguments.first().map(String::as_str) {
        Some("--excel-t22-runtime-check") => {
            let _ = report_error("Excel T2.2 runtime is supported only on Windows");
            Some(ExitCode::from(2))
        }
        _ => None,
    }
}

#[cfg(windows)]
async fn run_browser_cli(arguments: &[String]) -> Option<ExitCode> {
    match arguments.first().map(String::as_str) {
        Some("--browser-task-run") => Some(browser_task_runtime::run_cli(arguments).await),
        Some("--browser-runtime-check") => Some(browser_runtime::run_cli(arguments).await),
        _ => None,
    }
}

#[cfg(not(windows))]
async fn run_browser_cli(arguments: &[String]) -> Option<ExitCode> {
    std::future::ready(()).await;
    match arguments.first().map(String::as_str) {
        Some("--browser-task-run") => {
            let _ = report_error("browser task runner is supported only on Windows");
            Some(ExitCode::from(2))
        }
        Some("--browser-runtime-check") => {
            let _ = report_error("browser runtime is supported only on Windows");
            Some(ExitCode::from(2))
        }
        _ => None,
    }
}

struct ProductionOptions {
    config: ProductionConfig,
    serve_ui: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaintDocumentMode {
    Existing,
    New,
}

fn parse_production_options(arguments: &[String]) -> Result<ProductionOptions, String> {
    let mut adapter_kind = AdapterKind::Notepad;
    let mut adapter_root = None;
    let mut data_root = std::env::temp_dir().join(format!(
        "assistant-agent-core-production-{}",
        std::process::id()
    ));
    let mut task_package_path = None;
    let mut paint_document_mode = PaintDocumentMode::Existing;
    let mut task_inputs_path = None;
    let mut ui_pipe = "assistant-agent-core-ui".to_owned();
    let mut ui_token_environment_variable = "ASSISTANT_AGENT_CORE_UI_TOKEN".to_owned();
    let mut ui_peer = None;
    let mut serve_ui = false;
    let mut iterator = arguments.iter();
    while let Some(argument) = iterator.next() {
        match argument.as_str() {
            "--adapter-root" => {
                adapter_root = Some(PathBuf::from(next_value(&mut iterator, argument)?));
            }
            "--adapter-kind" => {
                adapter_kind = parse_adapter_kind(&next_value(&mut iterator, argument)?)?;
            }
            "--data-root" => {
                data_root = PathBuf::from(next_value(&mut iterator, argument)?);
            }
            "--document-mode" => {
                paint_document_mode =
                    parse_paint_document_mode(&next_value(&mut iterator, argument)?)?;
            }
            "--task-package" => {
                task_package_path = Some(PathBuf::from(next_value(&mut iterator, argument)?));
            }
            "--task-inputs" => {
                task_inputs_path = Some(PathBuf::from(next_value(&mut iterator, argument)?));
            }
            "--ui-pipe" => {
                ui_pipe = next_value(&mut iterator, argument)?;
            }
            "--ui-token-env" => {
                ui_token_environment_variable = next_value(&mut iterator, argument)?;
            }
            "--ui-peer" => {
                ui_peer = Some(PathBuf::from(next_value(&mut iterator, argument)?));
            }
            "--serve-ui" => {
                serve_ui = true;
            }
            _ => return Err(format!("unknown production argument `{argument}`")),
        }
    }
    let adapter_root = adapter_root.unwrap_or_else(|| default_adapter_root(adapter_kind));
    let task_package_path = match task_package_path {
        Some(path) => path,
        None => match adapter_kind {
            AdapterKind::Paint => default_paint_task_package(&adapter_root, paint_document_mode),
            AdapterKind::Notepad => {
                return Err("missing --task-package <path> for notepad".to_owned());
            }
        },
    };
    let task_inputs = match task_inputs_path {
        Some(path) => read_task_inputs(&path)?,
        None => Map::new(),
    };
    let ui_peer = ui_peer.ok_or_else(|| "missing --ui-peer <path>".to_owned())?;
    let ui_config = UiServerConfig::new(
        ui_pipe,
        ui_token_environment_variable,
        Duration::from_secs(10),
    )
    .with_allowed_peer(ui_peer);
    Ok(ProductionOptions {
        config: ProductionConfig::new(data_root, adapter_root, task_package_path, ui_config)
            .with_adapter_kind(adapter_kind)
            .with_task_inputs(task_inputs),
        serve_ui,
    })
}

fn parse_paint_document_mode(value: &str) -> Result<PaintDocumentMode, String> {
    match value {
        "existing" => Ok(PaintDocumentMode::Existing),
        "new" => Ok(PaintDocumentMode::New),
        other => Err(format!(
            "unknown document mode `{other}`; expected `existing` or `new`"
        )),
    }
}

fn default_paint_task_package(adapter_root: &Path, document_mode: PaintDocumentMode) -> PathBuf {
    let task_file = match document_mode {
        PaintDocumentMode::Existing => "t3.2.continue-existing-canvas-rectangle.json",
        PaintDocumentMode::New => "t3.1.new-canvas-rectangle-color-screenshot.json",
    };
    adapter_root.join("tasks").join(task_file)
}

fn parse_adapter_kind(value: &str) -> Result<AdapterKind, String> {
    match value {
        "notepad" => Ok(AdapterKind::Notepad),
        "paint" => Ok(AdapterKind::Paint),
        other => Err(format!(
            "unknown adapter kind `{other}`; expected `notepad` or `paint`"
        )),
    }
}

fn default_adapter_root(adapter_kind: AdapterKind) -> PathBuf {
    match adapter_kind {
        AdapterKind::Notepad => PathBuf::from("adapters/com.microsoft.notepad"),
        AdapterKind::Paint => PathBuf::from("adapters/com.microsoft.paint"),
    }
}

fn read_task_inputs(path: &Path) -> Result<Map<String, Value>, String> {
    let body = std::fs::read_to_string(path)
        .map_err(|error| format!("failed to read task inputs `{}`: {error}", path.display()))?;
    let value: Value = serde_json::from_str(&body).map_err(|error| {
        format!(
            "task inputs `{}` are not valid JSON: {error}",
            path.display()
        )
    })?;
    value
        .as_object()
        .cloned()
        .ok_or_else(|| "task inputs must be a JSON object".to_owned())
}

fn next_value(iterator: &mut std::slice::Iter<'_, String>, option: &str) -> Result<String, String> {
    iterator
        .next()
        .filter(|value| !value.starts_with("--"))
        .cloned()
        .ok_or_else(|| format!("{option} requires a value"))
}

struct ProductionReport {
    task_id: String,
    status: &'static str,
    committed_steps: usize,
}

async fn run_production(
    config: ProductionConfig,
    serve_ui: bool,
) -> Result<ProductionReport, ProductionError> {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let now_ms = clock.now_unix_ms();
    // ADR-0076：平台层把截图落盘委托给注入的写入端；数据库句柄要等装配完成才有，故先注入 sink、再 attach。
    let blob_sink = StorageBlobSink::new();
    let blob_sink_handle = blob_sink.clone();
    let host = assemble_production_host(
        config,
        WindowsPlatform::new().with_blob_sink(blob_sink.leak()),
        Arc::clone(&clock),
    )
    .await?;
    // 句柄只用于取出弱引用：立刻收窄作用域，别让这次临时强引用把数据库文件留到 shutdown 之后。
    let blob_sink_attached = {
        let database = host.database_handle();
        blob_sink_handle.attach(&database)
    };
    if !blob_sink_attached {
        return Err(ProductionError::InvalidConfiguration {
            field: "blob_sink",
            reason: "the capture blob sink was already attached".to_owned(),
        });
    }
    let plan = host.plan_task()?;
    let task_id = plan.task_id.to_string();
    let mut run = host.execute_plan(plan, now_ms).await?;
    if serve_ui && run.is_awaiting_approval() {
        run = host
            .drive_ui_approvals(run, |config, _pending, handler, events| {
                serve_until_human_decision_with_events(config, handler, events).map_err(|error| {
                    ProductionError::UiServer {
                        reason: error.to_string(),
                    }
                })
            })
            .await?;
    }
    let report = ProductionReport {
        task_id,
        status: run.final_snapshot.status.as_str(),
        committed_steps: run.snapshots.len(),
    };
    if serve_ui {
        let mut handler = TaskControlHandler::new(run.into_engine(), Arc::clone(&clock))
            .with_approvals(host.approvals())
            .with_pending(host.pending_approvals());
        let mut events = host.snapshot_event_source();
        serve_with_events(host.ui_config(), &mut handler, &mut events).map_err(|error| {
            ProductionError::UiServer {
                reason: error.to_string(),
            }
        })?;
    } else {
        let _engine = run.into_engine();
    }
    host.shutdown().await?;
    Ok(report)
}

fn report_production_ok(report: &ProductionReport) -> bool {
    let mut stdout = io::stdout().lock();
    writeln!(
        stdout,
        "assistant-agent-core production: task={} status={} committed_steps={}",
        report.task_id, report.status, report.committed_steps
    )
    .is_ok()
}

async fn run_self_check() -> Result<(), HostAssemblyError> {
    let data_root = std::env::temp_dir().join(format!(
        "assistant-agent-core-self-check-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&data_root).map_err(|error| {
        HostAssemblyError::InvalidConfiguration {
            field: "self_check_data_root",
            reason: error.to_string(),
        }
    })?;

    let provider: Arc<dyn ModelProvider> =
        Arc::new(
            NoopProvider::new().map_err(|error| HostAssemblyError::InvalidConfiguration {
                field: "self_check_provider",
                reason: error.to_string(),
            })?,
        );
    let model_id = provider.model_id().clone();
    let router =
        ModelRouter::new(model_id.clone(), Vec::new(), vec![model_id]).map_err(|error| {
            HostAssemblyError::InvalidConfiguration {
                field: "self_check_router",
                reason: error.to_string(),
            }
        })?;
    let blob_sink = StorageBlobSink::new();
    let blob_sink_handle = blob_sink.clone();
    let input = HostAssemblyInput::new(
        &data_root,
        Arc::new(SystemClock),
        WindowsPlatform::new().with_blob_sink(blob_sink.leak()),
    )
    .with_storage_session_store()
    .with_memory_retriever(Arc::new(EmptyRetriever))
    .with_app_map_reader(Arc::new(EmptyReader))
    .with_planner_provider(Arc::clone(&provider))
    .with_model_router(router)
    .with_model_providers(vec![provider])
    .with_model_runtime(
        Arc::new(SystemMonotonicClock::default()),
        Arc::new(ThreadSleeper),
        Arc::new(NoJitter),
    )
    .with_policy_rules(RuleSet::example_v0())
    .with_tool_registry(ToolRegistry::new())
    .with_history_compressor(Arc::new(NoopCompressor))
    .with_durability(Durability::Immediate);
    let host = HostAssembly::new(input).assemble().await?;
    // 句柄只用于取出弱引用：立刻收窄作用域，别让这次临时强引用把数据库文件留到 shutdown 之后。
    let blob_sink_attached = {
        let database = host.database_handle();
        blob_sink_handle.attach(&database)
    };
    if !blob_sink_attached {
        return Err(HostAssemblyError::InvalidConfiguration {
            field: "blob_sink",
            reason: "the capture blob sink was already attached".to_owned(),
        });
    }
    host.shutdown().await?;

    if let Err(error) = std::fs::remove_dir_all(&data_root)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(HostAssemblyError::InvalidConfiguration {
            field: "self_check_cleanup",
            reason: error.to_string(),
        });
    }
    Ok(())
}

fn report_ok() -> bool {
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "assistant-agent-core self-check: ok").is_ok()
}

fn report_error(error: &str) -> bool {
    let mut stderr = io::stderr().lock();
    writeln!(stderr, "assistant-agent-core failed: {error}").is_ok()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use assistant_core::{AppMapFileReader, HistoryCompressor, MemoryRetriever};
    use assistant_model_gateway::{CancellationToken, CompletionStream, DurationMs, ModelProvider};

    use super::{
        AdapterKind, EmptyReader, EmptyRetriever, NoopCompressor, NoopProvider, NoopStream,
        parse_production_options, run_self_check,
    };

    fn parse_paint(arguments: &[&str]) -> Result<super::ProductionOptions, String> {
        let arguments = arguments
            .iter()
            .map(|value| (*value).to_owned())
            .collect::<Vec<_>>();
        parse_production_options(&arguments)
    }

    #[test]
    fn test_paint_document_mode_defaults_to_existing_package()
    -> Result<(), Box<dyn std::error::Error>> {
        let options = parse_paint(&["--adapter-kind", "paint", "--ui-peer", "C:\\peer.exe"])?;
        assert_eq!(options.config.adapter_kind(), AdapterKind::Paint);
        assert!(
            options
                .config
                .task_package_path
                .ends_with("t3.2.continue-existing-canvas-rectangle.json")
        );
        Ok(())
    }

    #[test]
    fn test_paint_document_mode_new_selects_new_canvas_package()
    -> Result<(), Box<dyn std::error::Error>> {
        let options = parse_paint(&[
            "--adapter-kind",
            "paint",
            "--document-mode",
            "new",
            "--ui-peer",
            "C:\\peer.exe",
        ])?;
        assert!(
            options
                .config
                .task_package_path
                .ends_with("t3.1.new-canvas-rectangle-color-screenshot.json")
        );
        Ok(())
    }

    #[test]
    fn test_explicit_task_package_overrides_document_mode() -> Result<(), Box<dyn std::error::Error>>
    {
        let options = parse_paint(&[
            "--adapter-kind",
            "paint",
            "--document-mode",
            "new",
            "--task-package",
            "C:\\override.json",
            "--ui-peer",
            "C:\\peer.exe",
        ])?;
        assert_eq!(
            options.config.task_package_path,
            Path::new("C:\\override.json")
        );
        Ok(())
    }

    #[test]
    fn test_notepad_still_requires_an_explicit_task_package() {
        let error = parse_paint(&["--adapter-kind", "notepad", "--ui-peer", "C:\\peer.exe"])
            .err()
            .unwrap_or_default();
        assert!(error.contains("missing --task-package"));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn test_self_check_assembles_and_shuts_down() -> Result<(), super::HostAssemblyError> {
        run_self_check().await
    }

    #[cfg(not(windows))]
    #[tokio::test]
    async fn test_self_check_fails_closed_on_unsupported_platform()
    -> Result<(), Box<dyn std::error::Error>> {
        let Some(error) = run_self_check().await.err() else {
            return Err("non-Windows self-check unexpectedly succeeded".into());
        };
        assert!(matches!(
            error,
            super::HostAssemblyError::InvalidConfiguration {
                field: "platform",
                ..
            }
        ));
        Ok(())
    }

    #[test]
    fn test_self_check_helpers_are_explicit() -> Result<(), Box<dyn std::error::Error>> {
        assert!(
            EmptyRetriever
                .retrieve(&assistant_storage::MemoryQuery::new("missing"))?
                .is_empty()
        );
        assert!(matches!(
            EmptyReader.read_to_string(Path::new("missing.json")),
            Err(assistant_core::AppMapReadError::NotFound)
        ));
        assert!(NoopCompressor.summarize(&[]).is_err());

        let mut stream = NoopStream { step: 0 };
        let cancellation = CancellationToken::new();
        assert!(
            stream
                .next_event(&cancellation, DurationMs::new(1))?
                .is_some()
        );
        assert!(
            stream
                .next_event(&cancellation, DurationMs::new(1))?
                .is_some()
        );
        assert!(
            stream
                .next_event(&cancellation, DurationMs::new(1))?
                .is_none()
        );

        let provider = NoopProvider::new()?;
        assert_eq!(provider.model_id().as_str(), "self_check");
        assert_eq!(provider.count_tokens(&[])?.get(), 1);
        Ok(())
    }
}
