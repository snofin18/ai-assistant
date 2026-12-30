# spec: Excel T2.1 production elevation

> 状态：Draft（提案；等待 ADR-0122 批准）
> 上位：`docs/adr/0122-excel-t21-production-elevation.draft.md`
> 关系：Clarifies `docs/adr/0108-excel-t21-readonly-tool-contract.md`、
> `docs/adr/0110-excel-t21-implementation-order.md` 与
> `docs/adr/0121-excel-t22-production-tool-host-client.md` 的 T2.1 边界。

## 1. 目的与范围

本 spec 冻结 T2.1 只读 Tool 从 test-only 实现提升到 production-private module graph
的最小边界，以及在该 elevated runtime 上重跑真实 Excel/COM 验收的交付要求。

本 spec 不改变 ADR-0108 的四个 Tool 契约，不新增 Tool/ErrorCode/schema，不填写
`tools.json` 或 rollback recipe，不修改 `AdapterKind`，不注册 production ToolBus。

## 2. 基线事实（TASK-481/482/484 后）

- `excel_t21` 四 handler、session registry、domain runtime 与真实 COM 映射已通过
  TASK-481 的单次 1/1 与 10/10，但二者仍是在 test-only module graph 上运行。
- `apps/agent-core/src/lib.rs` 当前以 `#[cfg(test)] pub mod excel_t21` 编译该模块。
- `apps/agent-core/src/excel_t21_lifecycle_tests.rs` 当前同时存放生产固有方法与测试；
  生产编译路径不能依赖该测试文件。
- `apps/agent-core/src/excel_t21.rs` 当前包含未按 `#[cfg(test)]` 拆分的 fake runtime、
  测试 clock/token source 与辅助构造函数。
- `AdapterKind::Excel`、production Excel ToolBus 注册、`tools.json` 与
  `rollback/recipes.json` 仍未开放；TASK-484 已完成 T2.2 wired crash/10/10 证据，
  T2.1 elevation 是 ADR-0121 D9 第 5 步。

## 3. production module graph

### 3.1 根模块

`assistant-agent-core` 根以 doc-hidden 公共模块编译：

```rust
#[doc(hidden)]
pub mod excel_t21;
```

`excel_t21` 的 domain/runtime/lifecycle 代码必须在非 test profile 编译；Windows-only
`platform_runtime` 继续受 `#[cfg(windows)]` 约束。非 Windows 目标不得编译 COM/runner
代码，也不得因模块提升引入新的平台依赖。

### 3.2 内部模块与导出闭集

以下子模块保持私有（不在根模块外 `pub mod`）：

- `handlers`
- `l1`
- `model`
- `tool_handlers`
- `platform_runtime`（Windows-only）

根模块只导出：

- `ExcelT21Error`
- `ExcelT21TokenSource`
- `#[cfg(windows)] ExcelT21ProductionRuntime`

`ExcelT21TokenSource` 必须实现 `Send + Sync`，方法签名为：

```text
fn next_token(&self) -> Result<String, ExcelT21Error>
```

返回值必须为 32..=128 bytes 的不可预测 opaque token；生产 source 必须使用 OS
CSPRNG，测试 source 只允许在 `#[cfg(test)]` 内使用。

### 3.3 `ExcelT21ProductionRuntime` facade

Windows-only 的非泛型 opaque facade 必须提供且只提供下列语义面：

```text
ExcelT21ProductionRuntime::start(
    tool_bus_session_id,
    clock,
    token_source
) -> Result<ExcelT21ProductionRuntime, ExcelT21Error>

tool_bus_config(&self) -> ToolBusConfig
tool_handlers(&self) -> [(&'static str, Arc<dyn ToolHandler>); 4]
cleanup_task(&self, task_id: &str) -> Result<(), ExcelT21Error>
shutdown(&self) -> Result<(), ExcelT21Error>
```

- `start` 校验 `tool_bus_session_id` 非空，构造同一 registry 与 runner；不得创建 Excel
  进程，不得回退到默认 token source 或全局 registry。
- `tool_bus_config().session_id()` 必须与 `start` 注入的 id 逐字相等。
- `tool_handlers()` 必须恰好返回 ADR-0108 的四个名称：
  `excel.workbook.open`、`excel.workbook.read`、`excel.range.read`、
  `excel.range.summarize`；顺序和 wrapper 语义与现有
  `ExcelT21ToolHandlerSet::tool_handlers` 一致。
- `cleanup_task` 与 `shutdown` 的 closing/terminal、错误保留与幂等失败语义由第 4 节
  冻结；不得通过 facade 暴露裸 handle/PID/COM 对象。
- `ExcelT21ProductionRuntime` 不得实现 `Clone`，不得暴露内部 `ExcelT21Runtime` 或
  `SessionRegistry`。

## 4. lifecycle 与资源收敛

生产代码新增 `excel_t21_lifecycle.rs`，必须在非测试构建中编译。下列方法及其错误
映射从测试文件迁入并保持行为不变：

- `cleanup_task`
- `cleanup_expired_sessions`
- `ensure_lifecycle_running`
- `shutdown`
- `cleanup_mapping_error`
- `combine_cleanup_errors`
- `fail_open_after_cleanup`

行为硬约束：

1. `shutdown` 先将 lifecycle 置为 closing；新调用（含已排队 read/open）必须立即返回
   typed error，而不是等待阻塞 cleanup 完成。
2. close 成功后才移除 session/workbook mapping；close 失败时保留 closing 证据。
3. 只有所有 workbook close 与 runner shutdown 成功并完成 bounded reap 后，才允许
   terminal 收敛。
4. `UserInteraction` 保留其 ErrorCode；结构性失败或混合 cleanup 失败映射为 `Fatal`，
   并把真实失败文本合并，不得吞掉。
5. `shutdown` 只能成功一次；重复调用及 cleanup 后新调用必须失败。
6. 任何路径都不得留下本轮 owned `EXCEL.EXE`、worker 线程或未回收的 runner。

`excel_t21_lifecycle_tests.rs` 只保留 test double 与 `#[test]`；所有 fake/controlled
runtime、`FakeClock`、`SequenceTokenSource`、`FixedTokenSource`、`test_context`、
`test_registry`、`arguments`、`token_from` 等必须在 `#[cfg(test)]` 下。不得用
`#[allow(dead_code)]` 或放宽 lint 掩盖 production/test 混用。

## 5. binary-private Windows composition root

binary crate 新增内部模块（建议 `excel_t21_windows.rs` 与 `excel_t21_runtime.rs`），
只由 `main.rs` 内部引用，不加入 `assistant-agent-core` 的公共 API：

- `WindowsExcelT21CompositionRoot` 从显式 tool_bus session id、storage clock 与
  `WindowsExcelT21TokenSource` 构造 `ExcelT21ProductionRuntime`；
- `WindowsExcelT21TokenSource` 调用现有 `assistant-platform-windows` CSPRNG helper，
  生成满足 T2.1 spec 长度与不可预测性要求的 token；
- composition root 校验 handler 列表与 `ToolBusConfig` session id 一致；
- 新增无 Excel 的 `--excel-t21-runtime-check`（实现卡必须冻结准确 flag）：
  - 构造 production facade；
  - 核对四个 handler 名称和 session id 一致性；
  - 对空状态调用有界 cleanup/shutdown；
  - 不创建 Excel、workbook 或 helper，不回显 token/私有路径/原始 OS 错误。

该 composition root 不加入 `run_production`，不增加 `AdapterKind::Excel`，不创建
production ToolBus。

## 6. 真实 COM 验收

ADR-0122 接受后的实现卡必须在 elevated 的非 `#[cfg(test)]` module/facade 上重跑
人类在场验收：

### 6.1 单次

- 外部仓库安全 `.xlsx` fixture 的独立副本；
- 依次覆盖四个 Tool：open、workbook read、range read（`value2`、`formula`、`text`）
  与 summarize；
- 跨 task token 被拒绝，未知/过期 token 被拒绝；
- 会话关闭后不能复用 handle/token，shutdown 后不能继续读取；
- 源 fixture/工作副本读取前后 size、mtime、SHA-256 不变；
- 最终 `EXCEL.EXE=0`。

### 6.2 重复

- 10 轮，每轮独立工作簿副本、独立 composition root/runtime、独立证据目录；
- 每轮四个 Tool 成功路径与至少一个负向 session 路径；
- 每轮记录 `run-01`..`run-10` 的工作簿 digest/mtime、session 收敛与
  `EXCEL.EXE=0`；
- 最终确认所有轮次均收敛，源 fixture digest 不变；
- 失败轮必须保留实际错误与残留进程证据；不得用放宽断言换绿。

所有真实入口默认 `#[ignore]`，普通 CI 不启动 Excel/COM。

## 7. Production gate 与明确不开放项

本 elevation 完成并验收通过后，G7 才可从 BLOCKED 转为完成 evidence；但在后续
G8/G9 卡完成前必须保持：

- `apps/agent-core/src/production.rs` 无 `AdapterKind::Excel`；
- `main.rs` 的 `run_production` 不调用 T2.1 facade；
- `adapters/com.microsoft.excel/tools/tools.json` 为空（validator `tools=0`）；
- `adapters/com.microsoft.excel/rollback/recipes.json` 为空（validator `recipes=0`）；
- 模型可见 ToolBus 不注册任何 `excel.*` Tool；
- ADR-0108 D8 ownership journal/watchdog/recovery 仍由后续 production assembly 卡
  显式接线；不得在本卡中以“模块已编译”代替 D8 证据。

## 8. 验收命令与期望

实现卡至少运行：

```powershell
cargo fmt --all --check
cargo clippy -p assistant-agent-core --all-targets -- -D warnings
cargo test -p assistant-agent-core --lib excel_t21
cargo test -p assistant-agent-core --bin assistant-agent-core excel_t21_runtime
$env:EXCEL_T21_ACCEPTANCE_WORKBOOK = '<repo-external-fixture.xlsx>'
cargo test -p assistant-agent-core excel_t21_acceptance::single -- --ignored --nocapture --test-threads=1
cargo test -p assistant-agent-core excel_t21_acceptance::ten -- --ignored --nocapture --test-threads=1
cargo run -q -p xtask -- adapter-validate adapters/com.microsoft.excel --report-only
python adapters/com.microsoft.excel/tests/validate_adapter_pack.py
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

其中 ignored 真实入口的精确测试名由实现卡冻结，但必须覆盖下文 DoD；所有门禁必须
真实执行，不得以跳过测试或改轻断言代替。

## 9. DoD

- [ ] `excel_t21` 在非测试 profile 编译，子模块保持私有，根导出闭集仅为
      `ExcelT21Error`、`ExcelT21TokenSource` 与 Windows-only
      `ExcelT21ProductionRuntime`。
- [ ] lifecycle 生产方法位于非测试模块，测试文件仅保留测试 double 与 `#[test]`。
- [ ] `ExcelT21ProductionRuntime` 的 session id、四个 handler、cleanup/shutdown
      语义与 typed 错误已由 fake/contract 测试覆盖。
- [ ] binary-private composition root 与无 Excel runtime-check 通过，且不接入
      production Host/AdapterKind/ToolBus。
- [ ] 当前 elevated runtime 的真实单次 1/1 与 10/10 通过，源 fixture 不变且每轮/
      最终 `EXCEL.EXE=0`，完整仓库外证据可追溯。
- [ ] `tools.json` 与 rollback recipe 仍为空，非测试 clippy、fmt、治理门禁全绿，
      未新增依赖、公共 `platform-api` trait、schema 或 ErrorCode。
- [ ] G8/G9 关闭态在文档与 PR 中明确，未被本卡误报为 production GO。
