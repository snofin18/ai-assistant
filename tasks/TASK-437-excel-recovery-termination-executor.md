# TASK-437 Excel recovery identity-matched termination executor

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / test-only recovery termination

---

## write scope

- `tasks/TASK-437-excel-recovery-termination-executor.md`
- `crates/platform/windows/src/excel_save_helper_supervisor.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

在 test-only recovery supervisor 中增加 identity-matched process termination executor：
只有 helper missing 且 Excel identity matching 时才允许终止；打开目标进程句柄后必须先从
同一句柄重新核验 PID creation FILETIME 与 executable path，再调用终止并等待对象结束。

## In scope

- 新增 recovery termination API，先调用既有 recovery decision，只接受 `TerminateExcel`。
- 使用固定 PowerShell harness 获取单一 .NET `Process` 对象。
- 在终止前从同一对象重新读取 creation FILETIME 与 executable path，并与期望 identity 完整匹配。
- mismatch、access denied、进程缺失或等待超时均 fail-closed，不得降级为按 PID 直接 kill。
- 终止后使用同步等待验证目标对象已结束。
- 真实进程测试使用受控 `cmd.exe` 子进程验证成功终止和 stale identity 拒绝。
- 更新 platform README、Stage 2、PLAN、README、LEDGER。

## Out of scope

- 不启动真实 Excel、COM 或工作簿。
- 不接 production Host、supervisor loop、ToolBus、`tools.json`、rollback 或 assembly。
- 不实现 Excel 后代进程树清理；后续 production recovery 必须复用有界 watchdog 语义。
- 不修改公共 API、protocol schema、ErrorCode、依赖或生产测试断言。
- 不删除任何 crash journal。

## 必须遵守

1. decision 必须是 `TerminateExcel`，helper live 或其他 decision 一律拒绝。
2. 身份核验必须基于实际终止的同一个 .NET `Process` 对象，不能先查 PID 再另开对象。
3. PID、creation FILETIME、executable path 任一不匹配都不得调用终止。
4. access denied、目标消失、终止失败或等待超时均返回显式 `PlatformError`。
5. 测试子进程必须被终止或 reap，失败路径不得泄漏进程。
6. 本卡仍保持 test-only，不形成 production surface。

## 验收

```powershell
cargo test -p assistant-platform-windows recovery_termination
cargo test -p assistant-platform-windows
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- check-comments
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-ledger
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
cargo deny check
git diff --check
```

预期：matching controlled process 被终止并确认消失；stale identity 与 helper-live decision
被拒绝且目标进程保持运行；Excel/COM 与 production Tool surface 零改动。

## DoD

- [ ] recovery termination API 只接受 `TerminateExcel` decision。
- [ ] 同一 handle 上完成 creation FILETIME 与 executable path 重验。
- [ ] matching controlled process 被终止且同步等待结束。
- [ ] stale identity 与 helper-live decision 不终止目标。
- [ ] 测试子进程所有路径均 kill/reap，无线程或进程泄漏。
- [ ] 公共 API/schema/ErrorCode、依赖、Excel/COM/Tool surface 零改动。
- [ ] 全部验收命令、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0116 Accepted。
- TASK-434、TASK-435、TASK-436 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-437 Excel recovery identity-matched termination executor
【目标】仅 matching helper-missing + Excel-matching 时安全终止并等待进程结束
【write scope】仅：本卡、supervisor termination、真实 supervisor binary test、
  platform README、Stage 2、PLAN、README、LEDGER
【铁律】不可信身份先校验；无静默失败；终止前完整匹配；子进程必须 reap；热点先取锁
【禁止】不启动真实 Excel/COM；不接 production Host/ToolBus/tools.json/rollback/assembly；
  不实现后代进程树清理；不改公共 API/schema/ErrorCode/依赖
【验收】recovery termination 专项、platform windows、workspace、fmt/clippy、治理门禁、
  deny、diff check
【依赖】ADR-0116 Accepted；TASK-434/435/436 Done
【疑问】无
```

### 2. 实际修改

- 新增 `terminate_recovery_excel`：只有 `TerminateExcel` decision 才允许继续。
- 固定 PowerShell/.NET harness 对单一 `Process` 对象读取 StartTime 与 MainModule path，
  完整匹配后才调用 Kill，并以 5000 ms WaitForExit 验证结束。
- stale creation time、path drift、helper live、access/process errors 均显式失败。
- 真实受控进程测试覆盖成功终止、stale identity 拒绝和 helper-live 拒绝。
- 所有测试子进程均有 taskkill + bounded reap 清理路径。

### 3. 验收记录

- `cargo test -p assistant-platform-windows recovery_termination`：2/2 passed。
- `cargo test -p assistant-platform-windows`：216 passed / 8 ignored；helper binary 12/12；
  supervisor binary 20/20；doctest 1/1。
- `cargo test --workspace`：PASSED。
- `cargo fmt --all --check`：PASSED。
- `cargo clippy --all-targets -- -D warnings`：PASSED，仅既存 unknown-lint warning。
- `adr-index`、`memory-counts`、`check-comments`、`hygiene`、`check-ledger`、`docscan`、
  `card-check`：PASSED。
- `cargo deny check`：PASSED，advisories / bans / licenses / sources 均 ok。
- `git diff --check`：PASSED。

### 4. DoD 核对

- [x] recovery termination API 只接受 `TerminateExcel` decision。
- [x] 同一 .NET Process 对象上完成 creation FILETIME 与 executable path 重验。
- [x] matching controlled process 被终止且同步等待结束。
- [x] stale identity 与 helper-live decision 不终止目标。
- [x] 测试子进程所有路径均 kill/reap，无线程或进程泄漏。
- [x] 公共 API/schema/ErrorCode、依赖、Excel/COM/Tool surface 零改动。
- [x] 全部验收命令、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- integration-test crate 继承 workspace `unsafe_code=deny`，因此没有直接调用 Windows FFI；
  改为固定、无用户拼接的 PowerShell/.NET Process harness。身份读取与 Kill 使用同一个
  Process 对象，未放宽 lint，也未新增 production 依赖。
- 本轮 rollout audit 确认 shell 选择偏差为 **bash=12 / cmd=0 / missing=0**；所有误填均被
  PreToolUse 重写，audit 后未再使用 bash。

### 6. 新增长期记忆

- 无。

### 7. 遗留问题与下一步

- production supervisor/recovery 接线与 Excel 后代进程树清理仍需后续卡。
- production Host/helper crash acceptance、save/rollback/terminal 与 Tool surface 继续关闭。

### 8. 外部证据

- implementation PR：#981，checks 22（21 success + 1 skipped），merge
  `c369d6c3fd71a949d6112fd60fb7368df69c9a7e`。
- post-merge main CI：`47290102959` success。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- decision gate 是否先于任何终止副作用。
- identity 与 Kill 是否确实使用同一个 Process 对象。
- stale/live-helper 路径是否在目标仍存活时返回失败，且测试最终能 reap。
