# TASK-477 Excel T2.2 Windows concrete helper-port adapter

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / Windows concrete helper-port adapter
- 依赖：ADR-0121 Accepted；TASK-472 / TASK-473 / TASK-474 / TASK-475 / TASK-476 Done
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-477-excel-t22-windows-helper-port.md`
- `apps/agent-core/src/main.rs`
- `apps/agent-core/src/excel_t22_windows.rs`
- `apps/agent-core/src/excel_t22_windows_tests.rs`
- `apps/agent-core/README.md`
- `crates/platform/windows/src/excel_save_helper_client.rs`
- `crates/platform/windows/src/excel_save_helper_client_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_client_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 ADR-0121 D5/D7/D9，在 Windows **binary composition root** 私有模块中落地 concrete
`ExcelSaveHelperClient -> ExcelT22HelperPort` 适配器：由单 worker 线程持有非 `Send`
的 Windows pipe client，不增加 `unsafe impl Send`，不把 concrete target adapter 或
Windows client 依赖暴露进 Host 库 API；提供稳定 numeric journal id 映射、OS CSPRNG
token source、显式 helper terminate 与 fail-closed 生命周期，同时保持 functional
assembly 接线、ToolBus、`tools.json`、rollback recipe 与真实 Excel/COM 验收关闭。

## In scope

- 在 binary composition root（`main.rs`）以 `#[cfg(windows)] mod excel_t22_windows`
  挂载真正私有模块，仅在二进制根 re-export `WindowsExcelT22CompositionRoot` 显式
  构造 facade；它只实现 Host 库已有 `ExcelT22HelperPort`，不进入
  `assistant_agent_core` 库 API，不注册 `ToolBus`。
- `WindowsExcelT22HelperPort::new(ExcelSaveHelperConfig)` 启动专用 worker 线程并在其中
  构造、独占 `ExcelSaveHelperClient`；端口本身保持 `Send`，不触碰 `unsafe impl Send`。
- `helper_journal_ids(task_id, tool_bus_session_id)` 将两个 Host string id 确定性映射为
  非零、域分离的 `u64` helper journal id；后续 TaskEnd 必须以相同十进制字符串形式
  过滤 journal family。
- 校验 task/session 文本边界，映射 closed
  selector/scalar/receipt/identity/phase shape；所有底层错误保留既有 `ErrorCode`，
  但模型可见消息只使用固定阶段文本，不复制可能含 PID/路径/身份的原始 supervisor 文本。
- `start_and_open_writable` 仅在 helper 仍 active 时执行失败清理；`open_writable`
  自身已成功终止时不得再次 `terminate()` 覆盖主错误；成功返回 helper/Excel 完整私有
  identity。
- `rollback` / `finalize_saved` / `close` 仅在 client 返回 `Closing` 时成功；
  `shutdown` 必须确认 client phase 已清空；Drop 向 worker 发 Exit 并 join，worker 内
  `ExcelSaveHelperClient::Drop` 负责终止并 reap 自有 helper 树。
- 新增 Windows `WindowsExcelT22TokenSource`，调用 production-private
  `generate_excel_t22_session_token()` 生成 32-byte OS CSPRNG 的 64 字符小写 hex token。
- 在 `ExcelSaveHelperClient` 增加值域清晰的 `terminate()`：同步终止并 reap 自有 helper
  树，保留 durable early journals，仅在终止与 pipe close 都成功后清空 session 与全 Host
  active-helper permit；失败时保留所有权并返回 typed `Fatal`。
- 增加定向测试：封闭 selector/scalar/phase/identity/error 映射、journal id 域分离与
  固定黄金向量/非零、token 长度/字符/唯一性、端口 `Send`/worker 生命周期、非法
  task/session 不启动 helper、worker 启动失败 typed fail-closed、open 清理失败必须
  `Fatal`、`terminate()` 保留 journals 且释放 permit。
- 更新 `apps/agent-core/README.md`、`crates/platform/windows/README.md`、
  `plans/stage-2-excel.md`、`PLAN.md`、`README.md`、`LEDGER.md`。

## Out of scope

- 不改 `main.rs` 中 production/functional assembly、`AdapterKind`、ToolBus 注册、
  `adapters/com.microsoft.excel/tools/tools.json` 或 `rollback/recipes.json`。
- 不在本卡接线 binary composition root，不实现当前 wired runtime 的真实
  Excel/COM 单次/10 次验收；该阶段留在后续卡。
- 不修改 `assistant-platform-api` trait、protocol schema、ErrorCode、公共 Tool
  schema、依赖、`Cargo.toml` 或 `Cargo.lock`。
- 不新增 `unsafe`、`#[allow]`、新 crate、新目录或公共 API；不启动真实 Excel/COM/GUI。

## 必须遵守

1. ADR-0121 D5/D7/D9 是唯一契约；任何不确定状态 fail-closed，不吞错误。
2. 非 `Send` Windows pipe handle 只能由 worker 线程独占，不使用 `unsafe impl Send`。
3. 模型可见错误不得携带 helper/Excel identity、PID、私有路径或原始 supervisor 文本；
   错误分类仍保留既有 `ErrorCode`。
4. helper terminate 不得删除 durable journal；只有完整终止成功后才清空 session 与
   process-wide active-helper permit。
5. 不改变 TASK-476 的 writable registry、handler、task-end 或 recovery 语义，不放宽断言。
6. 每条 `exec_command` 显式 PowerShell；热点文档写前 guard acquire，写完立即 release。

## 验收命令

```powershell
cargo fmt --all --check
cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_windows
cargo test -p assistant-agent-core --lib
cargo test -p assistant-agent-core --no-run
cargo clippy -p assistant-agent-core --all-targets -- -D warnings
cargo test -p assistant-platform-windows --lib save_helper_client
cargo test -p assistant-platform-windows --lib save_helper_supervisor
cargo test -p assistant-platform-windows --test excel_save_helper_client_binary -- --test-threads=1
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo test -p assistant-core arch::
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-comments
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- refscan
cargo run -p xtask -- check-ledger
git diff --check
```

预期：定向与 crate 回归、真实 helper binary terminate/control-only 测试、clippy、
架构边界与治理门禁全部通过；无真实 Excel/COM、无 production surface 改动。

## DoD

- [x] Windows binary composition-root 私有 worker-confined concrete adapter 完成，
      不进入 Host 库 API；端口为 `Send`，无 `unsafe impl Send`，不泄漏原始 PID/路径错误。
- [x] stable non-zero domain-separated journal ids、OS CSPRNG token source 与封闭
      selector/scalar/receipt/identity/phase 映射完成并有定向测试。
- [x] `start_and_open_writable` 失败清理不重复 terminate；rollback/finalize/close/
      shutdown 阶段断言与 Drop fail-closed 生命周期完成。
- [x] `ExcelSaveHelperClient::terminate` 终止并 reap helper、保留 early journals、
      成功后释放 permit，真实 binary 测试覆盖并可再次启动 helper。
- [x] 定向测试、crate 回归、fmt/clippy/arch/治理门禁与 `git diff --check` 全绿。
- [x] 独立 review 首轮 1 P1 + 3 P2 + 1 P3、复审 2 P2 与最终复核 1 P2 全部修复；
      确认轮 No findings（P0-P2）。
- [x] 实现 PR / CI / merge / post-merge main CI 完成；Done evidence 已由独立回填 PR
      翻转本卡并补全证据。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-477 Excel T2.2 Windows concrete helper-port adapter
【目标】以 worker-confined、无 unsafe 的 Windows concrete client 适配 ExcelT22HelperPort
【write scope】仅：agent-core binary composition-root adapter/测试/README、platform-windows client/token/terminate/测试/README、Stage 2/PLAN/README/LEDGER
【铁律】契约先行；不可信输入复核；无静默失败；非 Send 句柄线程独占；资源终止并 reap；私有身份不泄漏
【禁止】不改 assembly/ToolBus/tools.json/rollback recipe/依赖/公共 API/schema；不启动真实 Excel/COM
【验收】fmt、agent-core 定向与 lib、no-run、clippy、Windows client/supervisor/real binary、arch、治理门禁、diff check
【依赖】ADR-0121 Accepted；TASK-472/473/474/475/476 Done
【疑问】无；按 ADR-0121 D9 第 4 步之前单独完成 Windows concrete adapter，binary composition root 留后续卡
```

### 2. 实际改动文件

实现与文档均在本卡 write scope 内：

- `apps/agent-core/src/main.rs`
- `apps/agent-core/src/excel_t22_windows.rs`
- `apps/agent-core/src/excel_t22_windows_tests.rs`
- `apps/agent-core/README.md`
- `crates/platform/windows/src/excel_save_helper_client.rs`
- `crates/platform/windows/src/excel_save_helper_client_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_client_binary.rs`
- `crates/platform/windows/README.md`
- `tasks/TASK-477-excel-t22-windows-helper-port.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

### 3. 验收输出摘要

- `cargo fmt --all --check` → exit 0。
- `cargo test -q -p assistant-agent-core --bin assistant-agent-core excel_t22_windows`
  → `11 passed; 0 failed`。
- `cargo test -q -p assistant-agent-core --lib` → `243 passed; 0 failed; 1 ignored`。
- `cargo test -q -p assistant-agent-core --no-run` → 全部 unit/integration/bin 可编译。
- `cargo clippy -q -p assistant-agent-core --all-targets -- -D warnings` → exit 0；
  仅仓库既有 `unknown_lints` 诊断，无任务代码告警。
- `cargo test -q -p assistant-platform-windows --lib save_helper_client` → `14 passed`。
- `cargo test -q -p assistant-platform-windows --lib save_helper_supervisor` → `5 passed`。
- `cargo test -q -p assistant-platform-windows --test excel_save_helper_client_binary -- --test-threads=1`
  → `4 passed; 0 failed`（真实 helper control-only，不启动 Excel/COM）。
- `cargo clippy -q -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；
  仅仓库既有 `unknown_lints` 诊断。
- `cargo test -q -p assistant-core arch::` → `10 passed; 0 failed`。
- `cargo run -q -p xtask -- hygiene` → `scanned=640 errors=0 warnings=342 PASSED`；
  本卡新增源码文件无 hygiene 警告。
- `check-comments` → `scanned=640 errors=0 warnings=80 PASSED`。
- `card-check` → `scanned=380 errors=0 warnings=819 PASSED`。
- `docscan` → `scanned=902 errors=0 warnings=183 PASSED`。
- `refscan` → `scanned=1588 errors=0 warnings=0 PASSED`。
- `check-ledger` → `0 error(s), 0 warning(s) PASSED`；`git diff --check` → exit 0。

### 4. DoD 逐条核对

- [x] Windows binary composition-root 的 worker-confined 适配器以专用线程独占
      `ExcelSaveHelperClient`，端口只保存 channel 与 join handle，满足 `Send` 且无
      `unsafe`；底层错误映射保留 `ErrorCode` 并剥离可能含 PID/路径的原始文本。
- [x] journal id、token source、selector/scalar/phase/identity/receipt/error 映射均有
      定向测试；`TaskEnd` 的十进制字符串过滤约定写入 binary composition-root 文档。
- [x] open 失败仅在 client 仍 active 时显式 terminate；rollback/finalize/close/
      shutdown 阶段检查与 Drop worker join 完成。
- [x] `ExcelSaveHelperClient::terminate` 通过真实 helper binary 测试：reap、early
      journals 保留、session 清空、permit 释放后可重新启动；第二次终止返回
      `ToolInvalidArgs`。
- [x] 定向/crate/真实 binary/clippy/arch/fmt 与全部治理门禁通过。
- [x] 独立 review 首轮 1 P1 + 3 P2 + 1 P3、复审 2 P2 与最终复核 1 P2 已处理；
      确认轮 No findings（P0-P2）。
- [x] 实现 PR / CI / merge / main CI 与 Done evidence 回填完成。

### 5. 偏差

无契约或范围偏差。独立 review 首轮发现 1 P1 + 3 P2 + 1 P3，复审 P0/P1 清零、
仍有 2 P2；均已处理：

1. concrete adapter 已从 `assistant-agent-core` 库 API 移入 Windows binary composition
   root（`main.rs` 挂载），Host 库只保留 TASK-476 的窄端口；
2. open-result cleanup 失败固定映射为 `Fatal`，不再沿用 primary 的非 `Fatal` 错误码；
3. `HelperSession.helper` 改为 `Option<SupervisedHelper>`，helper 已 reap 后仅继续重试
   pipe close，不会因重复 `terminate()` 触发伪“child already reaped”；
4. 增加 fixed journal-id 黄金向量/边界、cleanup 合并 `Fatal`、worker 启动失败 typed
   path、257-byte 拒绝、无会话命令分发、`Send` 与 Drop/recreate 检查；需要真实 Excel
   的完整 adapter StartAndOpen/save 正向路径留给后续 wired-runtime 人类在场验收，不把
   test exe 冒充真实 helper；
5. 保留 `ExcelSaveHelperClient` 真实 helper control-only binary 的 start/heartbeat/
   shutdown/terminate/Drop 与 permit 释放验证。
6. 最终复核发现 `terminate()` 在 helper 已 reap 后透传 pipe-close 的
   `PlatformPermission`；现由 `close_control_pipe` 固定包装为 `Fatal`，并新增
   permission 输入映射测试，保持 session/permit 所有权的原失败语义不变。

复审补充：模块改为真正私有 `mod excel_t22_windows`，二进制根仅导出
`WindowsExcelT22CompositionRoot` facade（`helper_port`/`token_source`/`journal_ids`），
不再以 `pub mod` 压 dead-code，Host 库 API 零变化；worker 测试新增 257-byte 输入拒绝、
全部无会话命令分发与 Drop/recreate，仍不为不可注入的线程 spawn 失败引入新抽象。

工程实现过程中还修正了两处边界：open 后清理仅在 client phase 仍存在时执行，避免二次
终止覆盖主错误；平台底层错误消息改为固定阶段文本，避免 PID/路径进入模型可见错误。

过程偏差：本会话只读探索阶段有 13 次 `exec_command` 误填 `shell=bash`，均由项目 hook
改写为显式 PowerShell 并成功；未用于文件写入，所有编辑、构建测试、治理门禁与后续
PR/CI 操作均使用显式 `shell=powershell`。

### 6. 更合理做法

- 在 Windows binary composition root 用单 worker 线程隔离 `NamedPipeTransport` 的
  `HANDLE`，既不把 concrete adapter 暴露进 Host 库 API，也避免 `unsafe impl Send`。
- 把 stable journal id 与 token source 放在 concrete Windows 边界，保持 TASK-476
  的领域层只依赖窄 port，后续 composition root 只需显式构造并注入。
- 将平台错误压成固定阶段文本，既保留 `ErrorCode` 供策略/诊断分支使用，又不泄漏
  私有进程身份。

### 7. 遗留问题

- binary composition root 后续仍需把已验证 `ExcelSaveHelperConfig` 实参接到
  `WindowsExcelT22HelperPort`/`WindowsExcelT22TokenSource` 及 recovery provider。
- TaskEnd 调用方需使用同一 `helper_journal_ids` 十进制映射，不匹配时不得清理旧 evidence。
- 当前 wired runtime 的真实 Excel/COM 单次/10 次 finalize/rollback、crash/hang 验收，
  以及 T2.1 production elevation、`tools.json`/rollback recipe/ToolBus/assembly 仍关闭。
- 独立确认轮已返回 No findings（P0-P2）；实现 PR/CI/merge/main CI 与 Done evidence
  已收口，见 §10。

### 8. 新增长期记忆

无；约束由 ADR-0121、模块文档、API 文档与测试固化。

### 9. 给审阅者的关注点

1. worker 线程 Drop/Exit/join 是否能覆盖所有 `ExcelSaveHelperClient` 的 Drop reap 语义，
   且不会产生 `unsafe impl Send` 或孤儿 helper。
2. `start_and_open` 失败清理是否只终止仍活跃的 helper，保留主错误与 typed cleanup 合并。
3. `terminate()` 是否只在终止+pipe close 均成功后清空 session/permit，并保留 durable
   early journals；错误文本是否仍可能泄漏 PID/路径。

### 10. Done evidence（2026-12-24）

- 实现 PR：[#1194](https://github.com/snofin18/ai-assistant/pull/1194)，head
  `4e6c0847cc7d3dccfc68d3e774eae83f141666ef`；push run `51531508236` 与
  pull_request run `51531755112` 合计 22 个上下文完成（21 success + 1 skipped，
  0 failed）。两次 macOS job 初次为空 runner 队列取消（`runnerName=null`、
  `steps=[]`），按 job 重跑后均 SUCCESS。
- 独立 review：首轮 1 P1 + 3 P2 + 1 P3，复审 P0/P1 清零但仍 2 P2，最终复核再发现
  1 P2；全部修复后独立确认轮 No findings（P0-P2）。
- Merge：`561a1027aa99baeb8e1debea4051b95ef35e6dcb`（`2026-12-24T08:03:32Z`）。
- Post-merge main CI：run `51541624119` attempt 1 success（10 success + 1 skipped，
  0 failed）。
- Done evidence 回填分支：`codex/task-477-done-evidence`，仅同步本卡、
  `apps/agent-core/README.md`、`plans/stage-2-excel.md`、`PLAN.md`、`README.md`
  与 `LEDGER.md`，不改实现、依赖、契约或 production surface。
- 回填树本地门禁：`cargo fmt --all --check`；agent-core binary adapter 11 passed；
  agent-core lib 243 passed / 1 ignored；`cargo test -p assistant-agent-core --no-run`；
  agent-core clippy `-D warnings`（exit 0，仅既有 `unknown_lints` 提示）；
  platform client lib 14 passed；platform supervisor lib 5 passed；真实 helper client
  binary 4 passed；platform clippy `-D warnings`；`assistant-core` arch 10 passed；
  hygiene 640/0E/342W；check-comments 640/0E/80W；card-check 380/0E/819W；
  docscan 902/0E/183W；refscan 1588/0E/0W；check-ledger 0E/0W；
  `git diff --check` 全通过。
