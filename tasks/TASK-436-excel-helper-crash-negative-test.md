# TASK-436 Excel helper crash-before-clean-shutdown negative test

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / test-only helper crash recovery

---

## write scope

- `tasks/TASK-436-excel-helper-crash-negative-test.md`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

用真实 helper 进程覆盖 crash-before-clean-shutdown：`start_session` 后直接终止 helper，
验证 starting/open journal 保留、没有 `control_closed` 时 cleanup 拒绝，并确认 recovery
仅在完整 Excel identity 匹配时选择终止 Excel，identity 缺失时进入 Incident。

## In scope

- 为真实 supervisor 进程测试建立独立、绝对、可清理的 journal root。
- 真实 helper 完成握手与 `start_session` 后，在发送 `shutdown` 前强制终止并 reap。
- 验证 journal root 中恰好保留 starting/open 两类 early journal，且不存在 terminal。
- 调用 clean-control cleanup 时显式提供 `clean_response_observed=false`，验证拒绝且文件保留。
- 验证 recovery decision：helper missing + matching Excel identity 选择 `TerminateExcel`；
  helper missing + Excel identity missing 选择 `Incident`。
- 更新 platform README、Stage 2、PLAN、README、LEDGER。

## Out of scope

- 不启动真实 Excel、COM 或工作簿。
- 不新增 production supervisor、Host、ToolBus、`tools.json`、rollback 或 assembly wiring。
- 不删除 crash journal；本卡的目标是证明 crash 证据必须保留。
- 不修改公共 API、protocol schema、ErrorCode、依赖或生产测试断言。
- 不实现保存、回滚、terminal 或 Excel 进程实际终止执行器。

## 必须遵守

1. 强制终止必须覆盖 helper 进程树并完成 reap。
2. journal 必须来自真实 helper 的 `PhaseJournalStore`，不能手工伪造。
3. 断言必须区分 clean-control cleanup 拒绝与 recovery pure decision。
4. journal root 必须是测试专用绝对目录，结束后 best-effort 清理。
5. 任何失败不得被解释为 recovery success。

## 验收

```powershell
cargo test -p assistant-platform-windows crash_before_clean_shutdown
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

预期：真实 helper crash 后 journal 保留；没有 `control_closed` 的 cleanup 返回失败；
recovery 只有 matching Excel identity 才选择 `TerminateExcel`，identity 缺失为 `Incident`。

## DoD

- [ ] 真实 helper 在 `start_session` 后被强制终止并确认进程树已 reap。
- [ ] 真实 starting/open journal 保留，terminal 不存在。
- [ ] clean response 缺失时 cleanup 拒绝且 journal 原样保留。
- [ ] matching Excel identity 选择 `TerminateExcel`，缺失 identity 选择 `Incident`。
- [ ] 未启动真实 Excel/COM，未接 production surface。
- [ ] 公共 API/schema/ErrorCode、依赖、ToolBus/tools.json/rollback/assembly 零改动。
- [ ] 全部验收命令、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0116 Accepted。
- TASK-434、TASK-435 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-436 Excel helper crash-before-clean-shutdown negative test
【目标】真实 helper crash 后保留 early journal，并验证 recovery Excel identity 门槛
【write scope】仅：本卡、supervisor recovery/export、真实 supervisor binary test、
  platform README、Stage 2、PLAN、README、LEDGER
【铁律】不可信恢复证据先校验；身份完整匹配；无静默失败；子进程终止并 reap；热点先取锁
【禁止】不启动真实 Excel/COM；不删除 crash journal；不接 production Host/ToolBus/
  tools.json/rollback/assembly；不改公共 API/schema/ErrorCode/依赖
【验收】crash 专项、platform windows、workspace、fmt/clippy、治理门禁、deny、diff check
【依赖】ADR-0116 Accepted；TASK-434/435 Done
【疑问】无
```

### 2. 实际修改

- supervisor recovery 对外暴露 test-only clean-control expectation/observation/cleanup。
- 真实 supervisor binary test 为每次 helper 运行创建独立 journal root。
- 新增真实 crash 负测：握手 + `start_session` 后直接终止 helper，不发送 `shutdown`。
- crash 后断言 starting/open 两个 journal 保留、terminal 不存在，进程树已 reap。
- `clean_response_observed=false` 时 cleanup 返回 `ToolInvalidArgs`，journal 原样保留。
- recovery decision 断言：matching Excel identity → `TerminateExcel`；缺失 identity → `Incident`。
- 更新 platform README 与 Stage 2 批次行。

### 3. 验收记录

- `cargo test -p assistant-platform-windows crash_before_clean_shutdown`：1/1 passed。
- `cargo test -p assistant-platform-windows`：216 passed / 8 ignored；helper binary 12/12；
  supervisor binary 18/18；doctest 1/1。
- `cargo test --workspace`：PASSED。
- `cargo fmt --all --check`：PASSED。
- `cargo clippy --all-targets -- -D warnings`：PASSED，仅既存 unknown-lint warning。
- `adr-index`、`memory-counts`、`check-comments`、`hygiene`、`check-ledger`、`docscan`、
  `card-check`：PASSED。
- `cargo deny check`：PASSED，advisories / bans / licenses / sources 均 ok。
- `git diff --check`：PASSED。

### 4. DoD 核对

- [x] 真实 helper 在 `start_session` 后被强制终止并确认进程树已 reap。
- [x] 真实 starting/open journal 保留，terminal 不存在。
- [x] clean response 缺失时 cleanup 拒绝且 journal 原样保留。
- [x] matching Excel identity 选择 `TerminateExcel`，缺失 identity 选择 `Incident`。
- [x] 未启动真实 Excel/COM，未接 production surface。
- [x] 公共 API/schema/ErrorCode、依赖、ToolBus/tools.json/rollback/assembly 零改动。
- [x] 全部验收命令、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 为让真实 supervisor binary test 调用已实现的 clean-control cleanup，write scope 增加
  `excel_save_helper_supervisor.rs` 的 test-only re-export；未改变 production 模块图。
- 本轮 rollout audit 确认 shell 选择偏差为 **bash=7 / cmd=0 / missing=0**；所有误填均被
  PreToolUse 重写，audit 后未再使用 bash。

### 6. 新增长期记忆

- 无。

### 7. 遗留问题与下一步

- 真实 Excel 进程终止执行器与 production supervisor/recovery 接线仍不在本卡范围。
- production Host/helper crash acceptance、save/rollback/terminal 与 Tool surface 继续关闭。

### 8. 外部证据

- implementation PR：#978，checks 22（21 success + 1 skipped），merge
  `8abed944efcb6c8bf92aab5ea896a297d30b070b`。
- post-merge main CI：`47275901607` success。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- crash 是否真实发生在 `shutdown` 之前，而不是被测试框架包装成 clean exit。
- journal 断言是否来自真实 helper 文件，而非手工 fixture。
- cleanup 拒绝后文件集合是否与 crash 后完全一致。
