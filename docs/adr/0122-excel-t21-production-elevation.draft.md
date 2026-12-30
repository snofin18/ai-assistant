# ADR-0122: Excel T2.1 production elevation boundary

状态：**Draft**（2026-12-30 提案；等待人类裁决）
日期：2026-12-30
Clarifies：ADR-0108、ADR-0110、ADR-0121
Supersedes：无
Superseded by：无
关联：TASK-481、TASK-482、TASK-484、TASK-485
落点：`docs/spec/excel-t21-production-elevation.draft.md`

## 背景

ADR-0121 D9 把 Excel production gate 分为固定顺序。TASK-473 到 TASK-478 已完成
helper、recovery、writable registry 与 binary-private wired runtime；TASK-480 与
TASK-484 已补齐当前 wired runtime 的单次、10/10 与 `writing`/`saved` crash 证据。
D9 第 5 步仍要求完成 T2.1 four read Tool production elevation 与当前 runtime 的
单次/重复验收，第 6 步才允许填写 `tools.json`、rollback recipe 并注册 ToolBus。

TASK-481 的真实 COM 单次 1/1 与 10/10 已证明 T2.1 的私有语义和进程收敛，但当前
实现仍不是 production module graph：

- `apps/agent-core/src/lib.rs` 把 `excel_t21` 整体放在 `#[cfg(test)]` 下；
- `apps/agent-core/src/excel_t21_lifecycle_tests.rs` 虽然文件名和挂接位置属于测试，
  却同时承载 `cleanup_task`、`cleanup_expired_sessions`、`shutdown` 等生产调用所需的
  固有方法；
- `apps/agent-core/src/excel_t21.rs` 中的 fake runtime、测试 clock 与 token source
  运行在 test-only 模块内，尚未按 production/test 边界拆分；
- 当前模块没有供 binary composition root 使用的窄 facade，也没有生产编译路径上的
  单次/重复真实 COM 验收；
- `apps/agent-core/src/production.rs` 仍只有 `AdapterKind::Notepad` 与 `Paint`，
  `tools.json`、rollback recipe 与模型可见 ToolBus 注册均保持关闭。

TASK-482 的复审计因此把 G7 保持为 **BLOCKED**，并明确要求先冻结可进入 production
module graph / registry 的边界，再提升 `excel_t21`。本 ADR 只冻结第 5 步的边界；
它不宣告 G8/G9 完成，也不把“已编译进 production library”冒充“已可被模型调用”。

## 决策

### D1：本 ADR 只授权 production-private elevation

T2.1 elevation 的交付物是：

1. `excel_t21` 在非测试构建中参与编译；
2. 一个 doc-hidden、不可由模型直接调用的窄 facade；
3. 一个 binary-private Windows composition root 与无 Excel 的 runtime-check；
4. 在当前 production-compiled runtime 上重新完成单次 1/1 与 10/10 真实 COM 验收。

本 ADR **不**授权：

- 修改 `apps/agent-core/src/production.rs` 的 `AdapterKind` 或 production Host 分支；
- 填写 `adapters/com.microsoft.excel/tools/tools.json` 或 `rollback/recipes.json`；
- 在 production `ToolBus` 注册任何 `excel.*` Tool 或向模型暴露 T2.1 surface；
- 宣告 ADR-0108 D8 的 ownership journal、watchdog、完整 identity 回收或崩溃恢复已经完成；
- 进入 T2.2 最终 assembly、production smoke 或独立 production review。

上述项目仍属于 ADR-0121 D9 第 6 步及后续 G8/G9 卡。

### D2：production module graph 只暴露 doc-hidden 根模块

`assistant-agent-core` 根以：

```rust
#[doc(hidden)]
pub mod excel_t21;
```

在非测试构建中编译该模块，不再使用 `#[cfg(test)]` 门控整个模块。模块内部的
`handlers`、`l1`、`model`、`tool_handlers` 与 Windows-only `platform_runtime`
保持私有；不得把它们直接改成 `pub mod`。

Windows-only 代码继续由 `#[cfg(windows)]` 隔离，非 Windows 目标只编译不依赖 COM
的领域模型与测试；不得在 Linux/macOS 上引入 Windows 专用链接或启动逻辑。

根模块只允许导出下列窄、doc-hidden 的 production-private 名称：

- `ExcelT21Error`：沿用既有 `ErrorCode` 映射，不新增或改名 ErrorCode；
- `ExcelT21TokenSource`：仅供显式注入的 CSPRNG/测试 token source 使用，返回
  32..=128 bytes opaque token，错误为 `ExcelT21Error`；
- `ExcelT21ProductionRuntime`（`#[cfg(windows)]`）：非泛型 opaque facade，内部持有
  `PlatformExcelT21Runtime<ExcelComRunner>`、`ExcelT21Handlers` 与
  `ExcelT21ToolHandlerSet`，但不公开这些内部类型。

除此之外，任何 handler 内部类型、session registry、runtime trait、model 类型或
测试 double 都不得出现在库的 public API 中。不得把它们伪装成 `pub(crate)` 后让
binary 通过路径 hack 访问。

### D3：窄 facade 的语义

`ExcelT21ProductionRuntime` 只提供后续 composition root 必需的最小方法：

- `start(tool_bus_session_id, clock, token_source)`：校验非空 session id，建立单一
  T2.1 runtime、session registry 与四个 wrapper；此时只允许启动底层 dedicated
  runner 线程，不得创建 `EXCEL.EXE`；
- `tool_bus_config()`：返回与 registry 使用同一 `tool_bus_session_id` 的
  `ToolBusConfig`；不得存在两套可漂移的 session id；
- `tool_handlers()`：返回 ADR-0108 固定四个 Tool 名与对应 `ToolHandler` wrapper；
  名称与语义不得改变，也不得额外暴露第五个 Tool；
- `cleanup_task(task_id)`：按既有 T2.1 语义关闭该 task 的 active workbook/session，
  并返回 typed `Err`；失败必须保留 closing 证据；
- `shutdown()`：进入 terminal、使所有 token 失效、关闭所有 workbook 并回收 runner；
  只能成功执行一次，任何 cleanup 失败均不得降级为成功。

`start()` 必须注入时钟和 token source，不得在库内偷偷构造默认 CSPRNG、默认时钟或
全局可复用 registry。`ExcelT21ProductionRuntime` 不得实现 `Clone`，不得公开内部
handle、PID、COM 指针或原始 path 级调试字段。

显式 `shutdown()` 是正常收口路径。`Drop` 仅可执行与现有 `ExcelComRunner` worker
一致的兜底回收；不得产生交互式窗口、无限等待或孤儿 `EXCEL.EXE`。任何无法在 Drop
中报告的回收失败都必须在测试与 runtime 结构中作为缺陷处理，而不是吞掉。

### D4：lifecycle 代码必须从 test 文件迁回生产模块

新增生产文件 `apps/agent-core/src/excel_t21_lifecycle.rs`，由 `excel_t21` 非测试编译；
把当前位于 `excel_t21_lifecycle_tests.rs` 中的生产固有方法：

- `cleanup_task`
- `cleanup_expired_sessions`
- `ensure_lifecycle_running`
- `shutdown`
- `cleanup_mapping_error`
- `combine_cleanup_errors`

以及 `fail_open_after_cleanup` 等被生产 handler 调用的辅助实现迁入该文件。语义必须
与现有测试已冻结的行为一致：

1. cleanup 开始先将 lifecycle 置为 closing，使新调用和排队调用立即失败；
2. 成功关闭 workbook 后才移除 mapping；
3. 关闭失败保留 mapping/closing 证据，不能假装释放；
4. `UserInteraction` 保持可读，结构性或不可判定失败映射为 `Fatal`；
5. terminal 后的新调用显式失败，`shutdown()` 不能静默重复成功。

`excel_t21_lifecycle_tests.rs` 只保留测试 double 与 `#[test]`，不得继续承载生产方法。
`FakeRuntime`、`FakeClock`、`SequenceTokenSource`、`FixedTokenSource`、`test_context`、
`test_registry`、`arguments`、`token_from` 及同类测试辅助必须移到测试模块或置于
`#[cfg(test)]` 下。不得用 `#[allow(dead_code)]`、`#[allow(unused_imports)]` 或放宽 lint
掩盖 production/test 混用。

### D5：binary-private Windows composition root

binary crate 新增 production-private 模块（建议名 `excel_t21_windows` 与
`excel_t21_runtime`），只从 `main.rs` 内部组合，不从 Host library 导出：

- `WindowsExcelT21CompositionRoot` 负责从显式参数构造 OS-CSPRNG token source 与
  `ExcelT21ProductionRuntime`；
- `WindowsExcelT21TokenSource` 必须调用现有 platform-windows CSPRNG 生成器，产生
  32..=128 bytes opaque token；不得使用时间戳、计数器或可预测 UUID 作为 token；
- binary composition root 必须校验 `tool_bus_config().session_id()` 与注入的 session id
  完全一致，并返回恰好四个 ADR-0108 名称的 handler；
- 新增默认私有 `--excel-t21-runtime-check`（名称可按既有 binary CLI 风格微调，但
  必须在 ADR 接受后的实现卡中冻结）用于证明 production module 编译、facade 构造、
  handler 名称与 session id 绑定、空 session shutdown 成功；该检查不得启动 Excel、
  不得创建 workbook、不得输出 token 或私有路径，也不得依赖 `#[path]` 引入测试代码。

binary composition root 仍不接入 `run_production`、`AdapterKind::Excel` 或模型可见
ToolBus。它是后续 G8/G9 assembly 的唯一预期装配入口，而不是第二条独立 Host。

### D6：真实 COM 验收在 elevated runtime 上重跑

ADR 接受后的实现卡必须在 elevated、非 `#[cfg(test)]` 的 T2.1 module/facade 上重新
执行人类在场真实 Excel/COM 验收，而不得复用 TASK-481 的旧结果冒充：

1. 单次 1/1：覆盖 `excel.workbook.open`、`excel.workbook.read`、
   `excel.range.read` 的 `value2`/`formula`/`text` 与 `excel.range.summarize`；
2. 10/10：每轮使用仓库外安全 fixture 的独立副本、独立 runtime/handler/证据目录；
3. 每轮及最终确认 `EXCEL.EXE=0`，读取前后工作簿 size、mtime 与 SHA-256 不变；
4. 跨 task token 拒绝、未知/过期 token 拒绝、session 关闭后立即拒绝继续由既有
   负向测试覆盖；
5. 失败路径保留真实日志，不得把失败截断成通过；测试入口默认 ignored，普通 CI
   不得启动真实 Excel。

验收证据必须保留仓库外原始路径、逐轮摘要与最终进程表；实现卡、Stage 2、PLAN、
README 与 LEDGER 必须区分“production-compiled 路径通过”与“production Host 已注册”
两个事实层。

### D7：错误码与安全边界保持不变

本 elevation 不新增 `ErrorCode`、不改变 Tool schema、不改变 capability、不改变
`ToolBus` 信封、不新增 `unsafe` 或依赖。所有 T2.1 失败继续遵守 ADR-0108 D9：
路径/参数/session 错误映射为 `ToolInvalidArgs`，workbook/identity 漂移为
`TargetNotFound`，应用交互为 `UserInteraction`，结构性或 cleanup 失败为 `Fatal`。

模型输出中不得出现 tool_bus session id、opaque session token 以外的私有身份信息、
PID、COM 句柄或内部路径；现有四个 Tool 的投影保持不变。

### D8：D8 recovery 与最终 registration 仍是独立 gate

`ExcelT21ProductionRuntime` 的“可构造、可验收”不等于 ADR-0108 D8 已完成。当前
`PlatformExcelT21Runtime` 仅有进程内 lifecycle 与 runner 回收，不具备 production
ownership journal/watchdog 的崩溃恢复 proof。以下事项必须在后续 G8/G9 卡完成，
在此之前严禁把 T2.1 facade 交给模型可见 ToolBus：

- 为 T2.1 或共享 Excel composition root 注入 production recovery provider /
  ownership journal / watchdog，并满足 ADR-0108 D8 的失败保留与 identity 复核；
- 在 `production.rs` 显式增加 Excel adapter gate 与 recovery assembly；
- 填写 T2.1/T2.2 `tools.json` 与 rollback recipe；
- 注册四个只读 Tool（以及已批准 T2.2 Tool）并完成 production smoke、独立 review
  与 stop-condition 复核。

T2.1 与 T2.2 未来仍受 ADR-0121 D1 的“两个 surface 不得重叠、同一 Host 最多一个
专用 Excel”约束；本 elevation 不授权二者共享 session 或同时打开。

### D9：验收与停止条件

实现卡至少运行：

- 非测试构建的 `cargo check`/`cargo clippy --all-targets -- -D warnings`（Windows、
  Linux、macOS 可编译范围）；
- `cargo test -p assistant-agent-core --lib excel_t21` 与既有 wrapper/runtime 测试；
- binary-private runtime-check 的 true-binary integration；
- 人类在场默认 ignored 的真实单次 1/1 与 10/10；
- `adapter-validate` 与 Python validator 确认 `tools=0`、`recipes=0`；
- `cargo fmt --all --check`、治理门禁、`git diff --check`。

出现以下任一情况立即停止并保持 production surface 关闭：

- 直接移除 `#[cfg(test)]` 导致生产编译依赖测试文件、`#[allow(dead_code)]` 或放宽 lint；
- 把内部 `handlers`/`l1`/`model`/`platform_runtime` 全部暴露为 public；
- 未迁出 lifecycle 方法、未 gate test double，或 binary 继续 `#[path]` 引入测试实现；
- 新增 `assistant-platform-api` Excel trait、公共 `ErrorCode`、Tool schema 或依赖；
- runtime-check、真实单次或 10/10 任一失败仍有残留 `EXCEL.EXE`；
- 在 G8/G9 完成前填写 `tools.json`/rollback recipe 或注册 ToolBus。

## 备选方案

| 方案 | 结论 | 理由 |
|---|---|---|
| 直接把 `lib.rs` 的 `#[cfg(test)]` 去掉并把 `excel_t21` 全部 submodule 改 public | 否决 | 会暴露内部模型/测试 double，并把生产 lifecycle 仍留在 `_tests.rs` 中，无法通过 non-test 编译与安全审计 |
| 只把 `excel_t21` 改成 `#[cfg(test)] pub(crate)` 并在库内 `production.rs` 直接 new | 否决 | 违反 ADR-0110 的 assembly/公共注入边界要求，且会把 Windows COM 装配塞进泛型 Host 库路径 |
| 立即接入 `AdapterKind::Excel`、写入 `tools.json` 并在 production ToolBus 注册 | 否决 | 跳过 ADR-0121 D9 第 6 步与 D8 recovery proof，等于让未完成 production recovery 的 Excel Tool 暴露给模型 |
| 在 `assistant-platform-api` 新增 Excel 专用 trait | 否决 | 违反 ADR-0108/0111/0121，且将 Windows COM 细节泄漏到跨平台平台 API |

## 后果

- T2.1 的 production module graph 有唯一、窄、可审阅的 doc-hidden 入口；
- production 构建不再依赖测试文件或测试 double，生产中编译的代码与真实验收对象一致；
- T2.1 与 T2.2 继续遵循 `production-private` 实现先行的路径，模型可见 surface 仍保持
  fail-closed；
- 下一个实现卡可以在不修改 `production.rs`、Adapter 数据包或依赖的前提下完成
  elevation 与真实 COM 复验；
- G8/G9 仍需单独完成 D8 recovery 接线、最终 registry 与独立 review，不得用本 ADR
  冒充 production gate GO。

## 何时重新讨论

若需要新增第五个 T2.1 Tool、改变 session TTL/绑定模型、加入跨进程共享 Excel、
修改 ADR-0108 D8 的 journal/watchdog 要求、改变 ADR-0121 的 T2.1/T2.2 gate，或
改变 `ToolBus`/protocol schema，必须重新提交新 ADR。
