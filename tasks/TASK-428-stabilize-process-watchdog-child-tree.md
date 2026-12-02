# TASK-428 Stabilize process-watchdog controlled child tree

- 状态：**Review**
- 阶段：Stage 2 Excel T2.2 / test-only process lifecycle hardening

---

## write scope

- `tasks/TASK-428-stabilize-process-watchdog-child-tree.md`
- `crates/platform/windows/src/excel_process_watchdog_tests.rs`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

消除 `excel_process_watchdog` 两个真实 Windows 测试中
`controlled child tree did not produce a descendant` 的 CI flake，使合法的
docs-only PR 不再因该测试反复重跑。

## In scope

- 只调整 `#[cfg(windows)] ControlledChildTree` 的测试子进程构造。
- 用确定性的 `cmd.exe /C ping.exe` 父子树替换
  `powershell.exe + Start-Process`。
- 保持现有测试语义：root 与 descendant 的完整 identity、root-only kill、
  descendant 存活检测、verified tree termination 与最终收敛断言不变。
- 运行高频循环、platform lib、workspace、fmt、clippy 与治理门禁。

## Out of scope

- 不改 production watchdog、termination backend、ErrorCode、公共 API 或 schema。
- 不降低断言、不增加 `#[ignore]`、不使用固定 sleep 替代真实进程树证据。
- 不修改 Excel/COM runner、journal、helper、ToolBus、`tools.json`、
  rollback、assembly 或 production surface。
- 不启动 Excel、COM 或真实 GUI。

## 必须遵守

1. 子进程树必须真实存在 root + descendant 两层。
2. test helper 失败时必须清理 root tree，不能遗留 `cmd.exe`/`ping.exe`。
3. 不得放宽 `terminated_process_count >= 2`、`converged` 或 identity 断言。
4. 只改 test-only 文件与治理记录。

## 验收

```powershell
cargo test -p assistant-platform-windows --lib excel_com_runner::process_watchdog::tests::test_windows_watchdog_terminates_and_reaps_controlled_process_tree -- --exact
cargo test -p assistant-platform-windows --lib excel_com_runner::process_watchdog::tests::test_windows_watchdog_detects_descendant_after_root_exit -- --exact
1..50 | ForEach-Object { cargo test -p assistant-platform-windows --lib process_watchdog::tests::test_windows_watchdog_ -- --test-threads=4 --quiet; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE } }
cargo test -p assistant-platform-windows --lib
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo run -p xtask -- check-ledger
cargo run -p xtask -- docscan
git diff --check
```

预期：两个真实进程测试单独通过，50 轮并发循环 50/50 通过，其余门禁不回归。

## DoD

- [ ] 子进程树不再依赖 PowerShell `Start-Process`。
- [ ] root + descendant identity 与现有恢复决策断言保持不变。
- [ ] 两个真实进程测试循环 50/50 通过。
- [ ] platform lib、workspace、fmt、clippy 与治理门禁通过。
- [ ] PR/CI/merge/main CI 证据完成。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-428 Stabilize process-watchdog controlled child tree
【目标】消除 process-watchdog 子进程树未出现的既有 CI flake
【write scope】仅：本卡、excel_process_watchdog_tests.rs、Stage 2、PLAN、README、LEDGER
【铁律】不得放宽断言；真实进程树；失败清理；test-only 边界
【禁止】不改 production watchdog/公共 API/schema/依赖；不启动 Excel/COM/GUI
【验收】两个真实进程测试 + 50 轮循环 + platform lib + workspace + fmt/clippy + 治理门禁
【依赖】TASK-417 Done；PR #947/#949 已提供同一 flake 的重复 CI 证据
【疑问】无；默认选择 cmd.exe + ping.exe 的真实父子树
```

### 2. 实际修改

- `crates/platform/windows/src/excel_process_watchdog_tests.rs`：
  `ControlledChildTree::spawn` 从 `powershell.exe + Start-Process ping.exe` 改为
  `cmd.exe /D /Q /C "ping.exe -n 60 127.0.0.1 >nul"`。`cmd.exe` 在 `ping.exe`
  运行期间保持为 root，`ping.exe` 是稳定可观测的直接后代；继续使用
  `CREATE_NO_WINDOW`、完整 root identity、现有断言和 `Drop` 进程树清理。
- 未修改 production watchdog、termination backend、ErrorCode、公共 API、schema、
  依赖、Excel/COM runner、journal、helper、ToolBus、`tools.json`、rollback、
  assembly 或 production surface。

### 3. 验收记录

- 两个精确用例分别运行：各 **1 passed / 0 failed**。
- `process_watchdog::tests::test_windows_watchdog_` 并发循环：
  **50/50 rounds passed**，每轮 3 passed / 0 failed。
- `cargo test -p assistant-platform-windows --lib`：
  **213 passed / 8 ignored / 0 failed**。
- `cargo test --workspace`：**PASSED**，包含全部单元、集成与 doctest。
- `cargo fmt --all --check`：**PASSED**。
- `cargo clippy --all-targets -- -D warnings`：**PASSED**；仅有仓库既有
  `clippy::assert_is_empty` unknown-lint warning。
- `cargo run -p xtask -- check-ledger`：PASSED，0 error / 0 warning。
- `cargo run -p xtask -- docscan`：PASSED，0 error / 183 warning。
- `cargo run -p xtask -- hygiene`：PASSED，0 error / 267 warning。
- `cargo run -p xtask -- card-check`：PASSED，0 error / warning（既有卡片骨架告警）。
- `git diff --check`：提交前复跑。

### 4. DoD 核对

- [x] 子进程树不再依赖 PowerShell `Start-Process`。
- [x] root + descendant identity 与现有恢复决策断言保持不变。
- [x] 两个真实进程测试循环 50/50 通过。
- [x] platform lib、workspace、fmt、clippy 与治理门禁通过。
- [ ] PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 无产品、范围或断言偏差。
- 执行记录：五条只读检查命令误用了 `shell: "bash"`（5 次）；命令成功且
  未修改仓库，随后全部命令恢复显式 `shell: "powershell"`。最终 rollout audit
  必须保留精确计数，不得抹去。

### 6. 新增长期记忆

无（test-only 修复；未发现超出本卡范围的新长期事实，且本次 write scope 不含
`docs/memory/*`）。

### 7. 遗留问题与下一步

- 本卡只消除测试进程树构造竞态，不改变 production watchdog 的收敛语义。
- 独立 evidence PR 需要回填 implementation PR、checks、merge、post-merge main CI，
  并将本卡从 `Review` 转为 `Done`。

### 8. 外部证据

- implementation PR / checks / merge：pending。
- post-merge main CI：pending。

### 9. 给审阅者的关注点

- 核对 `cmd.exe /C ping.exe` 是否始终提供 root + direct descendant 两层树。
- 核对 `terminated_process_count >= 2`、root-only kill 和 descendant 存活断言均未弱化。
- 核对失败与 `Drop` 路径仍执行完整 identity 验证的进程树清理，不遗留
  `cmd.exe` / `ping.exe`。
