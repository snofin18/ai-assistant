# TASK-479 Automation closeout document relocation

- 状态：**Done**
- 阶段：2　子阶段：Stage 2 automation evidence guard　批次：evidence guard
- 依赖：ADR-0054、TASK-379；PR #1205/#1206/#1207

---

## write scope

- `tasks/TASK-479-automation-closeout-doc-location.md`
- `docs/automations/2026-12-28-holiday-chain-closeout.md`（迁出）
- `docs/audits/2026-12-28-holiday-automation-chain-closeout.md`（迁入）
- `docs/automations/codex-automations-operations.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

修复 `xtask automation-rounds` 在运行日 2026-12-28 被非轮次直属文档阻断的问题：
将 holiday closeout 审计迁到 `docs/audits/`，恢复 PR #1206 合并冲突时丢失的
holiday closeout 台账行，并在自动化手册中固化 `docs/automations/` 直属文件白名单。

## In scope

- `git mv docs/automations/2026-12-28-holiday-chain-closeout.md`
  到 `docs/audits/2026-12-28-holiday-automation-chain-closeout.md`，内容不改写。
- 在 `LEDGER.md` 追加一条 append-only 更正行，恢复被 PR #1206 冲突解决覆盖的
  holiday closeout 证据；不修改任何历史行。
- 在 `docs/automations/codex-automations-operations.md` 记录直属目录白名单和人工
  审计文档的正确落点。
- 同步 `plans/stage-2-excel.md`、`PLAN.md`、`README.md` 的当前任务/最近进展。

## Out of scope

- 不放宽 `xtask/src/automation_rounds.rs` 的文件名白名单，不改任何 Rust 代码或测试。
- 不改产品代码、依赖、`Cargo.toml`/`Cargo.lock`、schema、公共 API、ToolBus、
  `tools.json`、rollback recipe 或 production surface。
- 不重写、删除或伪造历史 LEDGER、PR、CI、automation 或 JSONL 证据。
- 不操作仓库外 automation 数据库、目录、日志或调度状态。

## 必须遵守

1. `docs/automations/` 的 fail-closed 校验必须保留；本修复只纠正文件落点。
2. holiday closeout 文档以 `git mv` 迁移，保留原有审计内容与历史时间戳。
3. `LEDGER.md` 只追加；被覆盖的 closeout 记录通过带更正说明的新行恢复。
4. 每条 `exec_command` 显式使用 PowerShell；热点文档写前取 guard，写后立即释放。
5. 合并后以 `origin/main` 为输入复验 `automation-rounds --run-date 2026-12-28`。

## 验收命令

```powershell
cargo test -q -p xtask automation_rounds
cargo fmt --all --check
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

合并到 `origin/main` 后追加复验：

```powershell
cargo run -q -p xtask -- automation-rounds --run-date 2026-12-28
```

预期：`docs/automations/` 仅剩允许的固定文件和运行日产物；`automation-rounds`
不再报告 unexpected file，且输出 `verdict=PASSED`。

## DoD

- [x] holiday closeout 已迁至 `docs/audits/2026-12-28-holiday-automation-chain-closeout.md`，
      `docs/automations/` 无非法直属文件。
- [x] 被 PR #1206 覆盖的 holiday closeout 证据已通过追加式 LEDGER 更正行恢复。
- [x] automation operations 已固化直属目录白名单与 closeout 审计落点。
- [x] 定向测试、fmt、治理门禁与 `git diff --check` 全绿。
- [x] implementation PR/CI/merge、post-merge main CI 与合并后 `automation-rounds` 复验完成。

<!-- 分隔线以下由 Implementer 填写；正文区只读，状态行按 ADR-0083 更新。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-479 Automation closeout document relocation
【目标】迁移非法直属文档并恢复被合并冲突覆盖的 closeout 台账，恢复 automation-rounds 可运行性
【write scope】仅：本卡、closeout 审计迁移、automation operations、Stage 2、PLAN、README、LEDGER
【铁律】不静默失败；不放宽 fail-closed；不重写历史；只追加更正；热点文档先 guard
【禁止】不改 xtask 白名单/产品/依赖/schema/API；不操作 automation 数据库或归档证据
【验收】automation_rounds 单测 + fmt + 六项治理门禁 + diff check；合并后实跑 automation-rounds
【依赖】ADR-0054、TASK-379；PR #1205/#1206/#1207
【疑问】无
```

### 2. 实际改动

- 将 `docs/automations/2026-12-28-holiday-chain-closeout.md` 机械迁移到
  `docs/audits/2026-12-28-holiday-automation-chain-closeout.md`。
- 在 `LEDGER.md` 追加 holiday closeout 证据恢复行与 TASK-479 Review 行。
- 在 automation operations 中补充直属目录白名单说明并更新版本/变更历史。
- 同步 Stage 2、PLAN 与 README 的当前任务和最近进展。

### 3. 验收输出摘要

- `cargo test -q -p xtask automation_rounds` → `25 passed; 0 failed; 562 filtered out`。
- `cargo fmt --all --check` → exit 0。
- 直属目录白名单扫描（按 `automation-rounds` 允许形状）→ 0 个非法直属文件。
- `cargo run -q -p xtask -- hygiene` → `scanned=643 errors=0 warnings=342 PASSED`。
- `cargo run -q -p xtask -- check-comments` → `scanned=643 errors=0 warnings=80 PASSED`。
- `cargo run -q -p xtask -- card-check` → `scanned=382 errors=0 warnings=837 PASSED`。
- `cargo run -q -p xtask -- docscan` → `scanned=909 errors=0 warnings=183 PASSED`。
- `cargo run -q -p xtask -- refscan` → `scanned=1598 errors=0 warnings=0 PASSED`。
- `cargo run -q -p xtask -- check-ledger` → `plan_date=2026-12-28`、`ledger_last_date=2026-12-28`、`0 error(s), 0 warning(s) PASSED`。
- `git diff --check` → exit 0。
- 合并后 `cargo run -q -p xtask -- automation-rounds --run-date 2026-12-28` →
  `run_date=2026-12-28`、`existing_rounds_for_run_date=0`、`next_round=1`、
  `latest_human=daily:2026-12-28`、`reset_source=daily-0800`、`session_source=human`、
  `n_auto=0`、`missing_after_latest_human=0`、`missing_before_latest_human=68`、
  `verdict=PASSED`。

### 4. DoD 核对

- [x] 人工审计已迁出 `docs/automations/`；直属目录按白名单扫描无非法文件。
- [x] PR #1205 holiday closeout 台账证据已追加恢复，历史行未改写。
- [x] automation operations 已记录直属文件白名单与 `docs/audits/` 落点，版本升至 1.25。
- [x] xtask `automation_rounds` 单测、fmt、五项治理门禁、check-ledger 与 diff check 全绿。
- [x] implementation PR #1208 已合并为 `1286e7e7b6827649b78afc4c400b6d1601e345b2`；
      main CI `52241088196` success；合并后 `automation-rounds` 复验 PASSED。

### 5. 偏差

- 合并历史本身存在两处收口缺陷：PR #1205 将人工 closeout 审计放进了
  `docs/automations/`；PR #1206 冲突解决又覆盖了 PR #1205 的 LEDGER 行。本卡分别以
  文件迁移和追加式恢复修正，不放宽校验，不改写历史。
- 本轮工具调用出现 3 次 `exec_command` shell 字段误填：1 次非标准值、2 次 `bash`
  （均由 PreToolUse 重写）。均未造成仓库写入或命令静默失败；最终 `shell_misuse=3`。
- 对本轮新建 LEDGER 更正行做后置补充时曾在 guard 释放后写入一次；发现后立即重新取得
  `LEDGER.md` guard 并完成最终校验，未发现并发修改。该锁时序偏差如实保留。
- 无契约或范围偏差，无 DRIFT。

### 6. 更合理做法

- 保持 `automation-rounds` 的 fail-closed 白名单不变，把一次性人工审计放到
  `docs/audits/`，避免为了一个错误落点扩大自动化计数工具的接受面。
- 合并冲突导致台账行丢失时，通过新的 append-only 更正行恢复证据，不重写历史。

### 7. 遗留问题

- 本卡缺陷已收口。下一步仍是当前 wired runtime 的真实 Excel/COM crash/hang 验收 harness
  与人类在场执行（待派单）；production `tools.json`/ToolBus/rollback recipe/assembly 保持关闭。

### 8. 新增长期记忆

无；规则已落入自动化操作手册。

### 9. 给审阅者的关注点

1. `docs/automations/` 下是否只移除了非法 closeout 文件，未放宽任何白名单。
2. LEDGER 恢复行是否只追加、保留了原 holiday closeout 审计事实且未改写历史。
3. 合并后 `automation-rounds --run-date 2026-12-28` 是否真正返回 PASSED。

### 10. Done evidence（2026-12-28）

- 实现 PR：[#1208](https://github.com/snofin18/ai-assistant/pull/1208)，head
  `dc08b16f31181e212993a15a210d0d0048a4a598`；merge
  `1286e7e7b6827649b78afc4c400b6d1601e345b2`（`2026-12-28T06:38:42Z`，base `main`）。
- PR CI：22/22 上下文完成（21 success + 1 skipped commitlint，0 failed，0 pending）：
  push run `52234515040` success；pull_request run `52234547490` success。
- pull_request macOS job 前两次均为空 runner `CANCELLED`（`steps=0`）；按单 job 重跑，
  第 3 次拿到 runner 后成功，未改代码或门禁。
- post-merge main CI：run `52241088196` completed/success（10 success + 1 skipped，0 failed，
  0 pending，11 jobs），head 为 merge commit `1286e7e7...`。
- 合并后实跑 `cargo run -q -p xtask -- automation-rounds --run-date 2026-12-28`：
  `verdict=PASSED`、`missing_after_latest_human=0`；旧路径不存在，新审计路径存在。
- Done evidence 回填分支：`codex/task-479-done-evidence`；回填树本地门禁：
  `cargo test -q -p xtask automation_rounds` 25 passed；`cargo fmt --all --check` exit 0；
  `hygiene` 643/0E/342W；`check-comments` 643/0E/80W；`card-check` 382/0E/837W；
  `docscan` 909/0E/183W；`refscan` 1598/0E/0W；`check-ledger` 0E/0W；
  `git diff --check` exit 0。
- 本次回填只同步本卡状态/证据、Stage 2、PLAN、README 与 LEDGER；不改实现、依赖、
  schema、公共 API、ToolBus、`tools.json`、rollback recipe 或 production surface。
