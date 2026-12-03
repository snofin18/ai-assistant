# TASK-433 Excel helper control-only shutdown state

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper control state

---

## write scope

- `tasks/TASK-433-excel-helper-control-only-shutdown-state.md`
- `docs/adr/0116-excel-helper-control-only-shutdown.md`
- `docs/adr/README.md`
- `docs/spec/excel-t22-production-save-workflow.md`
- `docs/memory/decisions.md`
- `MEMORY.md`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

接受 ADR-0116，并把 control-only clean shutdown 冻结为 test-only 状态机行为：
仅允许 `open + excel_identity=null + open_writable_attempted=false` 的
`start_session -> heartbeat -> shutdown`，不发布伪造 `terminal`，不删除 journal。

## In scope

- 将 ADR-0116 转为 Accepted，并同步 ADR registry、workflow spec 与 decisions。
- 在 test-only `ControlSession` 增加进程内不可重置的 `open_writable_attempted` latch。
- 收到 `open_writable` message kind 时，在任何 payload 校验、journal 发布或 identity
  变更前置 latch。
- 增加 control-only clean shutdown 分支：返回成功关闭信号，但 phase 不进入
  `terminal`，不发布 terminal journal，不删除已有 early journal。
- 后续任何请求在 control-only clean shutdown 后 fail-closed。
- 补齐 allowed、latch 后拒绝、identity/phase 拒绝、无 journal 副作用和重复请求测试。
- 同步 platform README、Stage 2、PLAN、README、MEMORY 与 LEDGER。

## Out of scope

- 不接真实 helper binary 的 local-control loop，不修改 `assistant-excel-save-helper`。
- 不修改 Host supervisor、recovery cleanup 或 crash-before-clean-shutdown 进程测试。
- 不启动 helper、Excel、COM 或 GUI。
- 不修改公共 API、protocol schema、ErrorCode、依赖、ToolBus、`tools.json`、
  rollback、assembly 或 production Tool surface。

## 必须遵守

1. `terminal` 的完整 Excel identity 要求保持不变量，不得通过 null identity 放宽。
2. `open_writable_attempted` 在首次收到该 message kind 后永久为 true，进程内不得重置。
3. control-only shutdown 不得发布 terminal journal，也不得删除 starting/open journal。
4. 已存在 Excel identity、非 `open` phase、错误 payload、identity/path/deadline 漂移均拒绝。
5. 测试必须证明失败尝试不会推进 phase、写 journal 或留下可继续使用的 session。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_control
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

预期：全部通过；control-only 分支只产生内存关闭信号和既有 early journal，
不产生 terminal journal，不触碰真实进程或 Excel。

## DoD

- [ ] ADR-0116 Accepted，registry、workflow spec 与 decisions 一致。
- [ ] `open_writable_attempted` 在 message kind 收到时立即 latch，失败后不复位。
- [ ] 合法 control-only shutdown 返回显式关闭信号且不发布 terminal。
- [ ] identity 非空、错误 phase、latch 已置位和后续请求全部 fail-closed。
- [ ] 无 journal 删除、真实 helper、Excel/COM、公共 API/schema/依赖变更。
- [x] 全部验收命令、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0116 已获人类明确批准。
- TASK-424、TASK-427、TASK-430、TASK-431、TASK-432 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-433 Excel helper control-only shutdown state
【目标】接受 ADR-0116，并落地 test-only latch 与 control-only clean shutdown
【write scope】仅：本卡、ADR-0116/registry、workflow spec、decisions/MEMORY、
  platform windows control 状态机/测试/README、Stage 2、PLAN、README、LEDGER
【铁律】契约先行；不可信输入先校验；无静默失败；身份缺失 fail-closed；
  热点文件先取锁
【禁止】不接真实 helper/supervisor/Excel/COM/GUI；不改公共 API/schema/
  ErrorCode/依赖/ToolBus/tools.json/rollback/assembly
【验收】platform windows 专项、workspace、fmt/clippy、ADR/memory/comment/
  hygiene/ledger/doc/card、deny、diff check
【依赖】ADR-0116 已批准；TASK-424/427/430/431/432 Done
【疑问】无
```

### 2. 实际修改

- ADR-0116 转为 Accepted，并同步 ADR registry、workflow spec 与 decisions。
- `ControlSession` 新增 `open_writable_attempted` 与 `control_closed` 状态。
- 收到 `open_writable` message kind 时在 payload 校验之前立即 latch；
  malformed 尝试也不会被后续 control-only shutdown 绕过。
- 仅 `open + excel_identity=null + never open_writable` 返回显式
  control-only 关闭信号；phase 不进入 `terminal`，不发布
  terminal journal，不删除 early journal。
- 关闭后的任何请求继续 fail-closed。
- 同步 platform README、Stage 2、PLAN、README、MEMORY 与 LEDGER。

### 3. 验收记录

- `cargo test -p assistant-platform-windows excel_save_helper_control`：PASSED，10/10。
- `cargo test -p assistant-platform-windows`：PASSED，216 passed / 8 ignored。
- `cargo test --workspace`：PASSED，全 workspace 与 doctest 全绿。
- `cargo fmt --all --check`：PASSED。
- `cargo clippy --all-targets -- -D warnings`：PASSED，仅既存
  `clippy::assert_is_empty` unknown-lint warning。
- `cargo run -p xtask -- adr-index`：PASSED，105 files，0E/0W。
- `cargo run -p xtask -- memory-counts`：PASSED，0E/1W（既存 paint archive）。
- `check-comments`：PASSED，556 files，0E/80W。
- `hygiene`：PASSED，556 files，0E/272W。
- `docscan`、`card-check`、`cargo deny check`、`git diff --check`：PASSED。
- `check-ledger`将在 Review 状态与 LEDGER 同步后复跑。

### 4. DoD 核对

- [x] ADR-0116 Accepted，registry、workflow spec 与 decisions 一致。
- [x] `open_writable_attempted` 在 message kind 收到时立即 latch，失败后不复位。
- [x] 合法 control-only shutdown 返回显式关闭信号且不发布 terminal。
- [x] identity 非空、错误 phase、latch 已置位和后续请求全部 fail-closed。
- [x] 无 journal 删除、真实 helper、Excel/COM、公共 API/schema/依赖变更。
- [ ] 全部验收命令、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 本轮有 9 次 `exec_command` 误填 `shell: "bash"`；
  项目 PreToolUse hook 已将它们重写为 Windows PowerShell，但这仍是本轮实现流程偏差。
- ADR 状态行的 CJK 上下文使 `apply_patch` 匹配失败，已改用
  UTF-8 文件 API 完成精确替换，并用 diff 逐行复核。

### 6. 新增长期记忆

- `docs/memory/decisions.md` 记录 ADR-0116 Accepted、attempt latch、
  control-only `control_closed` 与不发布 terminal 的边界。

### 7. 遗留问题与下一步

- 下一卡实现真实 `assistant-excel-save-helper`
  `start_session -> heartbeat -> shutdown` local-control loop。
- 同一后续卡完成 supervisor/recovery 在 clean response + helper exited
  后的 early-journal cleanup，以及 crash-before-clean-shutdown 负测。
- 仍不启动 Excel/COM，不开放 production Tool surface。

### 8. 外部证据

- implementation PR：#960，checks 22（21 success + 1 skipped），merge `59bc83b5b64bca9f87b313620fb8279e2975ff57`。
- post-merge main CI：`47045042852` success。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- 核对 latch 是否在 payload 校验和任何 journal 副作用之前置位，且不会重置。
- 核对 control-only 分支是否严格限制在 `open + null identity`。
- 核对 terminal journal、journal 删除、真实 helper 与 supervisor 均未被提前引入。
