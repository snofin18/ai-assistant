# TASK-442 Windows recovery provider adapter

- 状态：**Review**
- 阶段：Stage 2 Excel T2.2 / Windows recovery provider

---

## write scope

- `tasks/TASK-442-windows-recovery-provider-adapter.md`
- `crates/platform/windows/src/lib.rs`
- `crates/platform/windows/src/cdp/mod.rs`
- `crates/platform/windows/src/excel_com_runner.rs`
- `crates/platform/windows/src/excel_process_watchdog.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_identity.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_runtime.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_tests.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery_tests.rs`
- `crates/platform/windows/README.md`
- `docs/automations/2026-12-07-round-1.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

在 Windows platform private 模块实现 ADR-0117 的 `RecoveryProvider`，以有界
journal family、完整 helper/Excel identity 和单次 bounded action 完成恢复，不接
Host 调用时机或 production Excel surface。

## In scope

- 新增 Windows private `WindowsRecoveryProvider` 并实现 `assistant-platform-api::RecoveryProvider`。
- 复用既有 ADR-0113/0114 journal parser 与 recovery decision，补齐 startup/task-end
  过滤、expired-deadline recovery mode、family grouping 和稳定 receipt。
- 将既有 bounded JSON parser 的 `parse`/`JsonValue` 保持 crate-private 并供 Windows
  recovery runtime 在 production 构建复用。
- 通过现有 `excel_process` identity API 和 TASK-437/438 的 identity-gated process-tree
  终止语义，禁止裸 PID 或路径匹配终止。
- 覆盖 clean journal、malformed/expired journal、null Excel identity、live helper、
matching Excel tree、identity drift、access-denied mapping、partial cleanup、8-family
上限和 timeout。
- 使用 hidden controlled process tree 验证真实 Windows 终止语义；不启动 Excel/COM。
- 同步 Windows crate README、Stage 2 与治理记录。

## Out of scope

- 不修改 `assistant-platform-api`、agent-core、Host assembly、task-end、startup 或 shutdown。
- 不实现 Host coordinator、production journal root 配置或 production recovery gate。
- 不注册 ToolBus、不修改 production `tools.json`、rollback、assembly 或 protocol schema。
- 不启动真实 Excel、不操作真实工作簿、不执行真实 Host/helper crash acceptance。
- 不新增依赖、ErrorCode、模型可见 Tool 或通用 shell/process Tool。

## 必须遵守

1. provider 只能在 Windows platform private crate 内实现，Host/core 仍只依赖 trait。
2. journal 输入不可信；root、文件数、大小、字段、phase、identity 与 deadline 均先校验。
3. destructive action 前重新观察完整 PID + creation FILETIME + executable path。
4. helper 仍匹配时不得终止 Excel；`excel_identity=null` 永不触发 Excel kill。
5. 失败保留 journal 并返回既有 `ErrorCode`；部分删除不得报告 clean。
6. 测试不得放宽既有断言；不得使用 `unwrap` / `expect` / `panic!` / 新增 `#[allow]`。

## 验收

```powershell
cargo fmt --all --check
cargo test -p assistant-platform-windows recovery_provider
cargo test -p assistant-platform-windows excel_save_helper
cargo test -p assistant-platform-windows
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings
cargo test --workspace
cargo test -p assistant-core arch::
cargo deny check
cargo run -p xtask -- verify-schemas
cargo run -p xtask -- codegen --check
cargo run -p xtask -- check-comments
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- refscan
cargo run -p xtask -- hygiene
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- check-ledger
git diff --check
```

预期：provider 专项覆盖正负边界；现有 supervisor/recovery 行为不回归；
Host、ToolBus、`tools.json`、rollback、assembly、schema 与 Excel/COM 零改动。

## DoD

- [ ] `WindowsRecoveryProvider` 在 Windows private module 实现 `RecoveryProvider`。
- [ ] Startup/TaskEnd、8-family、expired journal、null identity 与 family 一致性 fail-closed。
- [ ] matching Excel tree 仅在 helper 已退出且身份重验后终止，并产生可验证 receipt。
- [ ] malformed/access-denied/timeout/partial cleanup 均返回稳定 ErrorCode 且保留证据。
- [ ] 真实 hidden controlled process-tree 测试证明根与后代收敛。
- [ ] Windows/workspace/docs/governance 门禁全绿，production surface 零改动。
- [ ] PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0117 Accepted。
- TASK-441 Done（platform recovery provider contract）。

<!-- ══ 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上的任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-442 Windows recovery provider adapter
【目标】Windows private `RecoveryProvider` + bounded journal/identity/process-tree recovery
【write scope】Windows recovery identity/provider/tests/README、本卡、round 1 与治理状态
【铁律】无静默失败；不可信 journal 先校验；core 不碰平台；destructive 前重验完整身份
【禁止】不接 Host/assembly/ToolBus/tools.json/rollback，不启动真实 Excel/GUI，不裸 PID kill
【验收】recovery 专项、platform/workspace tests/clippy/deny、docs/governance gates、独立 review
【依赖】ADR-0117 Accepted；TASK-441 Done
【疑问】无；repository-external root 构造留给 TASK-443，本轮校验绝对/本地/非 reparse
```

### 2. 实际改动文件

- `tasks/TASK-442-windows-recovery-provider-adapter.md`
- `crates/platform/windows/src/lib.rs`
- `crates/platform/windows/src/cdp/mod.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_identity.rs`（新增）
- `crates/platform/windows/src/excel_save_helper_recovery_provider.rs`（新增）
- `crates/platform/windows/src/excel_save_helper_recovery_provider_tests.rs`（新增）
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery_tests.rs`
- `crates/platform/windows/src/excel_com_runner.rs`
- `crates/platform/windows/src/excel_process_watchdog.rs`
- `crates/platform/windows/README.md`
- `docs/automations/2026-12-07-round-1.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `LEDGER.md`

以上文件均在 write scope 内。未修改 `Cargo.toml`、`Cargo.lock`、
`assistant-platform-api`、agent-core、Host assembly、ToolBus、`tools.json`、
rollback、protocol schema 或 Excel/COM 生产面。

### 3. 验收输出摘要

- `cargo test -p assistant-platform-windows recovery_provider`：12 passed。
- `cargo test -p assistant-platform-windows recovery`：30 passed（provider/recovery runtime）。
- `cargo test -p assistant-platform-windows`：243 passed / 8 ignored，doctest 1 passed。
- `cargo test --workspace`：在 `c6b4b9a` 最终重跑 exit 0，全部
  unit/integration/doctest 通过。
- `cargo test -p assistant-core arch::`：10 passed。
- `cargo fmt --all --check`、`git diff --check`：PASSED。
- host `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings`、
  Linux 与 macOS target clippy：在 `c6b4b9a` 最终重跑 PASSED，均仅有同一既有
  `clippy::assert_is_empty` unknown-lint warning。
- `cargo llvm-cov --workspace --fail-under-lines 75`：在 `c6b4b9a` 最终重跑 PASSED，
  workspace line coverage **78.41%**。
- `verify-schemas`、`codegen --check`、`check-comments`、`card-check`、`docscan`、
  `refscan`、`hygiene`、`adr-index`、`memory-counts`、`check-ledger`：PASSED
  （保留仓库既有 warning 基线）。
- `cargo deny check`：**FAILED**，`serde_json 1.0.151` 命中
  `RUSTSEC-2026-0649` / `RUSTSEC-2026-0650`，要求升级到 `>=1.0.157`。
- TASK-445 已获人类授权并在 PR #998 中仅更新 `Cargo.lock` 到
  `serde_json 1.0.157`；merge `0b466fb`，post-merge main CI `47959151017`
  success。TASK-442 分支已合入该 main，待本轮完整重跑后更新最终 head/CI。
- implementation PR [#993](https://github.com/snofin18/ai-assistant/pull/993)
  draft，base `main`，head `c6b4b9aec536c71e15876993aefa4d3c7b834862`，
  `MERGEABLE` / `UNSTABLE`。push run `47798593984` 与 pull run `47798603226`
  均为 10 success + 1 failure，唯一失败项为 `cargo deny`。
- 独立 review 三轮：首轮 3 P1 + 3 P2、复审 3 P1、终审 no findings；
  所有 finding 已修复并补充测试。

### 4. DoD 逐条核对

- [x] `WindowsRecoveryProvider` 在 Windows private module 实现 `RecoveryProvider`。
- [x] Startup/TaskEnd、8-family、expired journal、null identity 与 family 一致性 fail-closed。
- [x] matching Excel tree 仅在 helper 已退出且身份重验后终止，并产生可验证 receipt。
- [x] malformed/access-denied/timeout/partial cleanup 均映射既有 ErrorCode 且保留证据。
- [x] 真实 hidden controlled process-tree 测试证明根与后代收敛。
- [ ] Windows/workspace/docs/governance 门禁全绿：除 `cargo deny` advisory 外全绿。
- [ ] PR/CI/merge/main CI 证据完成：PR #993 draft 已创建并核对两条 CI run；
  因固定 merge gate 的 `cargo deny` 失败，merge/main CI 未执行且不得报成功。

### 5. 偏差

DRIFT-442-1
状态：已通过 TASK-445 最小 lockfile remediation 解除，等待 TASK-442 更新后重新跑门禁。

- 触发器：#5（write scope）+ 依赖安全门禁。
- 现象：`cargo deny check` 在未修改 `Cargo.lock` 的基线上命中
  `RUSTSEC-2026-0649` / `RUSTSEC-2026-0650`；当前 `serde_json=1.0.151`，
  advisory 要求 `>=1.0.157`。
- 影响：固定 merge gate 的 `cargo deny` 为 failed，不能 merge 或报告 Done。
- 我的建议：另开最小依赖修复卡，仅更新 `Cargo.lock` 到 `serde_json >=1.0.157`，
  重跑 `cargo deny` / workspace tests / clippy；不得增加 advisory ignore。
- 已停止的工作：未改 `Cargo.toml` / `Cargo.lock`，未 waive advisory，未 merge，
  未自删 automation。
- 需要人类裁决：是；恢复后重跑本卡全部门禁即可继续 evidence backfill。

### 6. 更合理做法

- 复用既有 ADR-0113/0114 journal parser，但增加 recovery-only expired-deadline policy，
  避免启动恢复被普通 session deadline 误判为 malformed。
- recovery loader 使用 `8 families × 6 phases = 48 files` 的文件上限；family 上限仍由
  `RecoveryRequest` 与 provider grouping 强制为 8。
- 以 test-local operations 注入覆盖矩阵，再用 hidden PowerShell/cmd/ping 进程树验证
  Windows identity-gated termination；不启动 Excel/COM。
- provider 不启动 taskkill/PowerShell；termination 复用已有 Windows watchdog backend 的
  direct handle / `TerminateProcess` / bounded wait，且 root 未参与本次终止时 fail-closed。

### 7. 遗留问题

- `serde_json` advisory 修复后才能完成 merge gate。
- TASK-443 仍负责 Host startup/task-end/shutdown coordinator、journal root 注入与 recovery gate。
- TASK-444 仍负责真实 Host kill/restart、helper crash、`EXCEL.EXE=0` 人工在场验收。
- provider/测试文件超过 600 行软阈值（773/837），hygiene 为 warning；public surface 未扩到 Host/Tool。

### 8. 新增长期记忆

无。依赖 advisory 是当前 lock-state 阻塞事件，已记录在 DRIFT/LEDGER/round evidence；
恢复卡落盘后再决定是否追加长期 FACT。

### 9. 给审阅者的关注点

- 重点复核 recovery-only expired deadline、family grouping 与“先收敛身份再 destructive action”的顺序。
- 重点复核 helper live / `excel_identity=null` / identity drift 是否始终保留 journal。
- `Cargo.lock` 未改；不要把 provider 单测当作 TASK-444 的真实 Host crash acceptance。
