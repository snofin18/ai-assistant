# TASK-466 Excel save-helper rollback runtime wiring

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper rollback runtime wiring

---

## write scope

- `tasks/TASK-466-excel-save-helper-rollback-runtime-wiring.md`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_rollback.rs`
- `crates/platform/windows/src/excel_save_helper_control_rollback_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_receipt_response_tests.rs`
- `crates/platform/windows/src/excel_save_helper_server.rs`
- `crates/platform/windows/src/bin/assistant-excel-save-helper.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

把 TASK-464/465 的私有 rollback core 与 COM backend 真正接入
`ControlSession`、`WindowsExcelSaveHelperRuntime` 和 helper binary：接受 exact
`{"operation":"rollback"}`，保留已保存 receipt 供 rollback 使用，调用真实 rollback
executor，并在成功时沿 `saved -> closing -> shutdown -> terminal` 推进；任何失败都保留
phase/journal/shadow 证据，terminal cleanup 失败不得返回 success。

## In scope

- 在 `excel_save_helper_control.rs`/新私有子模块中：
  - 新增 `ExcelSaveHelperRollbackExecutor` 窄端口，接收已验证 `ValidatedSaveReceipt` 与
    `ExcelIdentity` 并执行一次 rollback；
  - 合并进 `ExcelSaveHelperRuntime`，测试配对 runtime 在未注入 rollback executor 时保留
    `CapabilityMissing` fail-closed；
  - 保留 `last_save_receipt` 只用于当前 save response，新增独立 saved-receipt 槽供后续
    rollback 使用；heartbeat 不丢失该 receipt，closing/terminal 后清空；
  - `rollback` 仅在 `Saved` 阶段、receipt 与 Excel identity 均存在时调用 runtime；
    runtime 失败不推进 phase、不发布 journal，并取走 runtime cleanup incident；
  - `shutdown` 从 `Closing` 进入 `Terminal` 前调用 runtime 清理；fail 时错误返回并把
    cleanup incident 置位，不发布 `terminal`；成功后 helper control loop 结束。
- `excel_save_helper_control_payload.rs` 接受 exact rollback operation object，拒绝缺失/
  错误 operation 或任何附加字段（不接收 Host 侧 shadow/path/receipt 重述）。
- `excel_save_helper_server.rs` 在发送 terminal response 后做有界 drain、关闭 transport
  并成功退出；保持 control-only shutdown 的 `control_closed` 语义不变。
- `assistant-excel-save-helper` 的真实 `WindowsExcelSaveHelperRuntime` 实现
  `ExcelSaveHelperRollbackExecutor`：验证 control Excel identity 与 owned workbook，
  由 `ValidatedSaveReceipt` 组装 `ExcelSaveHelperRollbackRequest`，调用
  `ExcelComRunnerSaveHelperRollbackBackend` + `execute_save_helper_rollback`；仅在 backend
  真正消费 runner 后释放/保留 job 与 mutex，传播 cleanup incident。
- 新增测试覆盖：
  - exact rollback payload 解析正负例；
  - saved receipt 跨 heartbeat 保留、rollback 成功收到正确 receipt/identity、发布 closing、
    清空 receipt，随后 shutdown→terminal 调用清理并结束；
  - rollback runtime 失败保持 `Saved`、journal 不变、receipt 不丢、cleanup incident 可被
    取走；
  - 缺失 saved receipt 时 fail-closed；
  - terminal cleanup 失败保持 `Closing`、不发布 `terminal`、置 cleanup incident；
  - 真实 helper runtime 在未 open 时 rollback 返回 typed `TargetNotFound`，不启动真实
    Excel/COM。
- 更新 platform README、Stage 2、PLAN、README、LEDGER。

## Out of scope

- 不启动真实 Excel/COM，不进行人类在场单次/10/10 save-restore 验收。
- 不修改 TASK-464 shadow restore 算法、TASK-465 COM backend 行为或稳定公共 API/schema/
  ErrorCode；不改 `Cargo.toml`/`Cargo.lock`，不新增依赖。
- 不开放 ToolBus、`tools.json`、rollback recipe、recovery registration 或 assembly。
- 不创建 model-visible `excel.*` Tool，不把测试/unit 证据冒充真实 Excel 验收。

## 必须遵守

1. `rollback` 只能消费同一 session 中成功保存的 `ValidatedSaveReceipt`；heartbeat 不得
   丢失它，失败不得清空它，成功或进入 closing/terminal 后才清空。
2. rollback runtime 失败在 phase/journal 变更前返回，保留所有证据；cleanup incident
   与 typed error 都不得静默吞掉。
3. `shutdown` 必须成功完成 runtime cleanup 才能发布 `terminal`；失败保持 `Closing`。
4. terminal response 发送后才关闭 transport；control-only shutdown 仍返回
   `control_closed` 且不发布 terminal。
5. 不把 COM 指针或路径暴露给 Host，不新增可变 payload 字段，不放宽断言。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_control
cargo test -p assistant-platform-windows excel_save_helper_binary
cargo test -p assistant-platform-windows -- --test-threads=1
cargo test --workspace
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings
cargo fmt --all --check
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

期望：rollback control payload/runtime 全链与失败路径全绿；真实 helper binary 在未 open
时 fail-closed；不改依赖、稳定公共 API/schema 或 production surface，也不启动真实 Excel。

## DoD

- [ ] exact rollback payload + saved receipt 跨 heartbeat 保留/成功清空。
- [ ] `ControlSession` 调用窄 rollback executor，失败不推进且传播 cleanup incident。
- [ ] `Closing -> Shutdown -> Terminal` 清理成功才发布 terminal，失败保留 closing。
- [ ] 真实 `WindowsExcelSaveHelperRuntime` 接线 COM rollback backend，未 open 时 typed fail-closed。
- [ ] rollback/terminal server loop、package/workspace、三平台 clippy、fmt 与六项治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 完成。

## 依赖

- ADR-0113、ADR-0120、workflow spec §7/§9 Accepted；TASK-464、TASK-465 Done。

<!-- ══ 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上的任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-466 Excel save-helper rollback runtime wiring
【目标】把 rollback core/COM backend 接入 ControlSession、真实 runtime 与 helper binary，打通 closing/terminal 清理
【write scope】仅：任务卡、control 主模块/新 rollback 子模块与测试、payload 与测试、receipt response 测试、server、helper binary、platform README、Stage 2、PLAN、README、LEDGER
【铁律】rollback 失败不推进 phase/journal 且保留 receipt；heartbeat 不丢 saved receipt；terminal cleanup 成功才发布 terminal
【禁止】不启动真实 Excel、不改依赖/公共 API/schema/production surface
【验收】control/binary 专项、package/workspace、三平台 clippy、fmt 与六项治理门禁
【依赖】TASK-464/465 Done；ADR-0113/0120 与 workflow spec §7/§9 Accepted
【疑问】无
```

### 2. 实际改动文件

- `tasks/TASK-466-excel-save-helper-rollback-runtime-wiring.md`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_rollback.rs`
- `crates/platform/windows/src/excel_save_helper_control_rollback_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload_tests.rs`
- `crates/platform/windows/src/excel_save_helper_server.rs`
- `crates/platform/windows/src/bin/assistant-excel-save-helper.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`、`PLAN.md`、`README.md`、`LEDGER.md`

`Cargo.toml`、`Cargo.lock`、依赖、稳定公共 API/schema/ErrorCode、shadow restore 算法、
ToolBus、`tools.json`、rollback recipe、recovery registration 与 assembly 均未改动；未启动
真实 Excel/COM。

### 3. 验收输出摘要

- `ControlPayload` 新增 exact `Rollback` 变体：只接受 `{"operation":"rollback"}`，缺失/
  错误 operation 或附加 shadow/path/receipt 字段均 `ToolInvalidArgs` fail-closed。
- 新增私有 `ExcelSaveHelperRollbackExecutor` 端口并合入 `ExcelSaveHelperRuntime`；
  `ControlSession` 独立保存成功 `ValidatedSaveReceipt` 供 rollback 使用，heartbeat 清空
  response-only receipt 但保留 rollback receipt；closing/terminal 成功提交后才清空。
- rollback runtime 失败不推进 phase、不发布 journal；保留 receipt 并显式调用
  `runtime.cleanup_open()`，cleanup 再失败时返回含双错误的 `Fatal` 并置 cleanup incident，
  server 映射为 `CleanupIncident` 退出码。
- `shutdown` 从 `Closing` 进入 `Terminal` 前必须完成 runtime cleanup；失败保持
  `Closing`、不发布 `terminal`。`serve_control_loop` 在发送 terminal response 后有界 drain、
  关闭 transport 并成功退出；control-only shutdown 的 `control_closed` 语义不变。
- 真实 `WindowsExcelSaveHelperRuntime` 实现 rollback 端口：校验 control/owned identity，
  由 `ValidatedSaveReceipt` 组装 rollback request，调用
  `ExcelComRunnerSaveHelperRollbackBackend` 与 `execute_save_helper_rollback`；仅在 backend
  消费 runner 后保留 process job 到进程退出并清空 job/mutex。
- 新增 8 项 rollback runtime 测试（含 heartbeat、失败、cleanup 失败、closing journal 失败、
  missing receipt、terminal cleanup 失败、真实 server loop terminal 退出、receipt fixture）
  和 binary 未 open fail-closed 测试；专项
  `cargo test -p assistant-platform-windows excel_save_helper_control -- --test-threads=1`：
  lib 42 passed、helper binary 42 passed。
- package 单线程测试全绿：lib 386 tests（378 passed / 8 ignored），helper binary 50，
  sleeper 2，CDP 12，helper 集成 7，supervisor 集成 26，handle_discipline 7，synthetic
  input 4，palette 1 ignored，doctest 通过；`cargo test -q --workspace` 全绿。
- host、Linux 与 macOS target clippy 通过（仅既有 `clippy::assert_is_empty` unknown-lint
  warning）；`cargo fmt --all --check`、`git diff --check` 与六项 governance gate 全绿。
- Done evidence：PR #1128 checks 22/22 completed（21 success + 1 skipped，0 failed）；
  push run `50006764706` success（10 success + 1 skipped），pull_request run
  `50006800472` success（11 success）；merge
  `b34cdfc2e9749470a2cd485ce1e4b88984891105`；post-merge main CI `50017040248`
  success（10 success + 1 skipped，0 failed）。该 run 首轮与 macOS job-only rerun 均在
  15 分钟排队后被基础设施 `cancelled`（runner 未启动、steps 为空）；完整 run rerun
  后全绿，未改代码或 CI 配置。
- 独立只读复审首轮报 3 项：P1 rollback 成功先清 receipt 早于 closing journal 提交；P2
  rollback 失败后 server 退出前显式 cleanup 失败可能丢失；P3 缺 terminal server-exit
  覆盖。均已修复并补回归，复核返回 `No findings（P0-P3）`；`handle_discipline` 首轮也拦截了
  测试中的 `WireMessage::from_json` 字样，已改为 `LocalControlRequest::new` +
  `LocalControlPayload` 直接构造并通过。

### 4. DoD 逐条核对

- [x] exact rollback payload + saved receipt 跨 heartbeat 保留/成功清空。
- [x] `ControlSession` 调用窄 rollback executor，失败不推进且传播 cleanup incident。
- [x] `Closing -> Shutdown -> Terminal` 清理成功才发布 terminal，失败保留 closing。
- [x] 真实 `WindowsExcelSaveHelperRuntime` 接线 COM rollback backend，未 open 时 typed fail-closed。
- [x] rollback/terminal server loop、package/workspace、三平台 clippy、fmt 与六项治理门禁全绿。
- [x] PR/CI/merge/post-merge main CI 完成（PR #1128 / merge `b34cdfc2` / main CI
  `50017040248`）。

### 5. 偏差

- 产品/契约偏差：none。复审 3 项 findings 已全部修复；最终复核 `No findings（P0-P3）`。
- 工具通道偏差：本轮主线程最终 `shell_misuse=17`（实现阶段 14 次，Done 收口
  只读/准备阶段 3 次 `exec_command` 误填 `bash` 字段），均由项目 hook/执行通道落到
  PowerShell；其余 `exec_command` 均显式 `powershell`。
- 本卡未启动真实 Excel/COM：真实人类在场 save/restore 验收与 production surface 仍归后续。

### 6. 更合理做法

- 把 rollback runtime、receipt 生命周期、terminal cleanup 与测试构造放进新私有子模块，
  同时移动 test-only 构造器与生命周期访问器，保持 `excel_save_helper_control.rs` 低于
  900 行硬上限。
- rollback receipt 只在 `closing` journal 成功发布并提交 phase 后清空，确保内存状态与
  持久化证据在任何 journal I/O 失败下仍一致。
- rollback runtime 失败由 `ControlSession` 显式关闭 owned Excel；cleanup 再失败时合并
  原始错误与 cleanup 错误为 `Fatal` 并置 incident，不把错误留给无返回值的 Drop。
- server terminal 测试用直接构造 `LocalControlRequest` 的 fake `Transport`，覆盖真实
  `serve_control_loop` 的终端 drain/close/exit 分支且不触碰 `handle_discipline` 禁词。

### 7. 遗留问题

- 真实 Excel 单次与 10/10 save/restore、crash/hang 人类在场验收仍需后续独立卡；真实
  `WindowsExcelSaveHelperRuntime` 的完整 rollback happy path 只能在真实 COM 环境验收。
- production recovery wiring、ToolBus、`tools.json`、rollback recipe 与 assembly 继续关闭。

### 8. 新增长期记忆

- 无；本卡证据与复审修复记录在任务卡、platform README 与 LEDGER。

### 9. 给审阅者的关注点

- 重点核对 receipt 跨 heartbeat 保留与 closing journal 成功后才清空；rollback 失败不推进
  phase/journal；失败后 cleanup 与 incident/Fatal 映射；terminal cleanup 失败不发布
  terminal；真实 runtime 对 runner/workbook/mutex/job 的消费顺序；server terminal
  response 后关闭 transport。是否未扩大稳定公共 API/schema/依赖或 production surface。
