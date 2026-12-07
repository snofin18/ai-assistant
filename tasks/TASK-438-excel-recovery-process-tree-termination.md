# TASK-438 Excel recovery process-tree termination

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / test-only recovery tree termination

---

## write scope

- `tasks/TASK-438-excel-recovery-process-tree-termination.md`
- `crates/platform/windows/src/excel_save_helper_supervisor.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

把 TASK-437 的 identity-matched root termination 扩展为受控进程树终止：完整 identity
匹配后使用 `taskkill /T /F` 终止根和后代，并以真实双进程树验证根与已知子 PID 都收敛。

## In scope

- 保持 `TerminateExcel` decision gate 和同一 .NET `Process` 对象身份重验。
- 身份匹配后使用 `taskkill /T /F` 终止整棵受控树。
- 根进程 WaitForExit 有 5000 ms 上限；taskkill 非零且根仍存活时显式失败。
- 真实测试启动带已知子 PID 的 PowerShell/cmd 双进程树。
- 成功路径验证根和已知后代都消失。
- stale identity 与 helper-live 路径验证根和后代都保持运行。
- 更新 platform README、Stage 2、PLAN、README、LEDGER。

## Out of scope

- 不启动真实 Excel、COM 或工作簿。
- 不接 production Host、supervisor loop、ToolBus、`tools.json`、rollback 或 assembly。
- 不新增通用 process-kill 工具或公共 API。
- 不修改 protocol schema、ErrorCode、依赖或生产测试断言。
- 不删除 journal。

## 必须遵守

1. tree termination 只能在完整 identity 匹配后发生。
2. taskkill 必须针对已验证且仍存活的根 PID，使用 `/T /F`。
3. 根 WaitForExit 与 taskkill 执行都必须有界。
4. 失败路径必须保留明确错误，测试 harness 必须最终 kill/reap 根树。
5. 本卡仍为 test-only，不放宽 `unsafe_code`，不形成 production surface。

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

预期：matching controlled tree 的根与已知子进程都被终止；stale/live-helper 路径下两者
继续运行；所有失败路径都能有界清理测试进程树。

## DoD

- [ ] identity gate 与同一 Process 对象重验保持不变。
- [ ] matching tree 使用 `taskkill /T /F` 终止。
- [ ] 根与已知子 PID 在成功路径都消失。
- [ ] stale identity 与 helper-live 路径下根和子进程都保持运行。
- [ ] taskkill/WaitForExit 有界，失败路径显式报错。
- [ ] 公共 API/schema/ErrorCode、依赖、Excel/COM/Tool surface 零改动。
- [ ] 全部验收命令、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0116 Accepted。
- TASK-436、TASK-437 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-438 Excel recovery process-tree termination
【目标】identity 匹配后 taskkill /T /F 终止根与后代，并验证真实双进程树收敛
【write scope】仅：本卡、supervisor recovery termination、真实 supervisor binary test、
  platform README、Stage 2、PLAN、README、LEDGER
【铁律】不可信身份先校验；无静默失败；树终止有界；子进程必须 reap；热点先取锁
【禁止】不启动真实 Excel/COM；不接 production Host/ToolBus/tools.json/rollback/assembly；
  不新增通用 process-kill 工具/公共 API；不改 schema/ErrorCode/依赖
【验收】recovery termination 专项、platform windows、workspace、fmt/clippy、治理门禁、
  deny、diff check
【依赖】ADR-0116 Accepted；TASK-436/437 Done
【疑问】无
```

### 2. 实际修改

- TASK-437 identity gate 与同一 .NET Process 对象 StartTime/MainModule path 重验保持不变。
- 身份匹配后由固定 PowerShell harness 调用 `taskkill /T /F` 终止根和后代。
- 根 WaitForExit 保持 5000 ms；taskkill 非零时显式返回 Fatal。
- 测试 controlled tree 使用 PowerShell 根进程启动已知 cmd/ping 子进程，并把子 PID 写入测试临时目录。
- 成功路径断言根与已知子 PID 都消失；stale/live-helper 路径断言两者都保持运行。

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

- [x] identity gate 与同一 Process 对象重验保持不变。
- [x] matching tree 使用 `taskkill /T /F` 终止。
- [x] 根与已知子 PID 在成功路径都消失。
- [x] stale identity 与 helper-live 路径下根和子进程都保持运行。
- [x] taskkill/WaitForExit 有界，失败路径显式报错。
- [x] 公共 API/schema/ErrorCode、依赖、Excel/COM/Tool surface 零改动。
- [x] 全部验收命令、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- integration-test crate 继承 `unsafe_code=deny`，因此树终止继续使用固定 PowerShell
  harness，而不是新增 Windows FFI 或放宽 lint。根 PID 在 taskkill 时仍存活且已完成身份重验。

### 6. 新增长期记忆

- 无。

### 7. 遗留问题与下一步

- production supervisor/recovery wiring 仍需后续卡。
- production Host/helper crash acceptance、save/rollback/terminal 与 Tool surface 继续关闭。

### 8. 外部证据

- implementation PR：#984，checks 22（21 success + 1 skipped；Windows helper identity
  flake 经失败 job 重跑后通过），merge
  `950bbb8be346cc3b2f84f306e22d2a0f6276c770`。
- post-merge main CI：`47736916059` success。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- identity 验证是否发生在 taskkill 之前，且根 PID 在 taskkill 时仍存活。
- taskkill 失败是否显式报错，而不是伪装为根退出成功。
- 成功与拒绝路径是否分别验证根和已知子 PID 的状态。
