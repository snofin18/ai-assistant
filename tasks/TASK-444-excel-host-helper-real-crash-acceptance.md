# TASK-444 Excel Host/helper real crash acceptance

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / human-present real crash acceptance

---

## write scope

- `tasks/TASK-444-excel-host-helper-real-crash-acceptance.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`
- `docs/PARKING_LOT.md`

## 目标

人类在场执行真实 Host kill/restart 与真实 helper crash，证明 Host restart 的 startup
recovery sweep 能按 journal 和完整 identity 收敛 helper/Excel orphan，最终
`EXCEL.EXE=0`，用户文件未被隐式覆盖，并保留 Open/Close/Quit hang、journal、
incident 和完整验收证据。

## In scope

- 执行前确认当前没有任何 `EXCEL.EXE`；发现既有 Excel 时 fail-closed，不触碰用户工作簿。
- 仅使用 helper 自己创建并持有 Excel application 的真实路径。
- 真实终止 Host，确认 helper/journal 状态，再重启 Host 并观察 startup recovery sweep。
- 真实终止 helper，确认 recovery 只在 helper 已退出且 Excel identity 完整匹配时终止 Excel。
- 覆盖 Open、Close、Quit hang 的有界失败或 incident 证据。
- 对验收前后文件 digest、journal、进程身份、incident 和最终 `EXCEL.EXE=0` 留下证据。

## Out of scope

- 不用 fake journal、手工拼装 Excel identity、test-only supervisor 或控制面 helper 冒充
  helper-owned Excel crash acceptance。
- 不操作用户真实工作簿；只允许人类明确指定的仓库外临时 `.xlsx`。
- 不开放 production `tools.json`、ToolBus Excel save、rollback recipe 或 assembly Excel。
- 不修改 ADR-0113、ADR-0114、ADR-0115、ADR-0116、ADR-0117 的已接受语义。
- 不新增第三方依赖、crate、ErrorCode、协议 schema 或公共 API。

## 必须遵守

1. 任何既有 `EXCEL.EXE` 都视为所有权不明，立即停止。
2. helper 必须独占并实际创建/持有 Excel；Host 不得代建 Excel 后把 identity 交给 helper 冒充 ownership。
3. journal 必须来自真实 helper 的真实进程路径，不得手写或改写。
4. 只有 helper 已退出且 journal 中完整 Excel identity 仍匹配时才允许进程树终止。
5. 任何身份缺失、漂移、权限拒绝、超时或部分清理都保留 journal 并返回 incident。
6. 验收失败不得被解释为 recovery success；不得为了通过而放宽断言。

## 验收

```powershell
Get-Process -Name EXCEL -ErrorAction SilentlyContinue
cargo test -p assistant-platform-windows --test excel_save_helper_binary test_excel_save_helper_binary_completes_control_only_shutdown -- --exact --nocapture
cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary test_supervisor_crash_before_clean_shutdown_retains_early_journals -- --exact --nocapture
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo deny check
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- check-ledger
git diff --check
```

预期：只有真实 helper 自有 Excel 路径完成后，才能记录 Host kill/restart、helper crash、
Open/Close/Quit hang、incident、文件 digest 不变和最终 `EXCEL.EXE=0` 的真实证据。

## DoD

- [ ] 执行前与执行后均有真实 `EXCEL.EXE` 采样，最终为 0。
- [ ] Host kill 后重启执行 startup recovery sweep，helper/Excel orphan 按 identity 收敛。
- [ ] helper crash 后 journal 保留，recovery 只在完整 identity 匹配时终止 Excel。
- [ ] Open、Close、Quit hang 均有有界失败或 incident 证据。
- [ ] 用户工作簿未被隐式覆盖，文件 digest 与 shadow/journal 证据可复核。
- [ ] 未使用 fake journal、手工 identity 或 test-only supervisor 冒充真实验收。
- [ ] production `tools.json`、ToolBus、rollback、assembly 与 COM save 保持关闭。
- [ ] 全部验收命令、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0113、ADR-0117 Accepted。
- TASK-436、TASK-442、TASK-443 Done。
- 缺失前置：helper-owned Excel open 契约与实现，当前由 `DRIFT-444-1` 阻塞。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-444 Excel Host/helper real crash acceptance
【目标】人类在场验证真实 Host kill/restart、helper crash、orphan 收敛与 EXCEL.EXE=0
【write scope】仅：本卡、Stage 2、PLAN、README、LEDGER、PARKING_LOT
【铁律】既有 Excel 即停；只认 helper 自有 Excel；identity 完整匹配才终止；证据不得伪造
【禁止】不操作用户工作簿；不开放 production surface；不手写 journal/identity；不放宽断言
【验收】真实进程/digest/journal 证据 + 专项/workspace/fmt/clippy/deny/治理门禁
【依赖】ADR-0113/0117 Accepted；TASK-436/442/443 Done；前置契约当前缺失
【疑问】helper-owned Excel open 的身份由谁产生；默认建议见 DRIFT-444-1 选项 A
```

### 2. 已执行的真实基线

- 执行前 `Get-Process -Name EXCEL -ErrorAction SilentlyContinue` 无输出，确认没有既有
  `EXCEL.EXE`。
- 真实 helper binary control-only loop：
  `cargo test -p assistant-platform-windows --test excel_save_helper_binary test_excel_save_helper_binary_completes_control_only_shutdown -- --exact --nocapture`
  -> `1 passed; 0 failed; 5 filtered out`。
- 真实 helper crash-before-clean-shutdown：
  `cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary test_supervisor_crash_before_clean_shutdown_retains_early_journals -- --exact --nocapture`
  -> `1 passed; 0 failed; 21 filtered out`。
- 上述证据只证明控制面 helper 和 early journal 行为，不证明 helper 持有真实 Excel，
  因此不能代替本卡的 Excel orphan 验收。
- `cargo fmt --all --check` -> exit 0。
- `cargo clippy --all-targets -- -D warnings` -> exit 0；仅有仓库既有
  `clippy::assert_is_empty` unknown-lint warning。
- `cargo test --workspace` -> exit 0；workspace 单元/集成测试和 doctest 全部通过。
- `cargo deny check` -> exit 0；advisories / bans / licenses / sources 均 ok。
- `card-check` 0E/612W、`docscan` 0E/183W、`check-ledger` 0E/0W、`refscan`
  0E/0W、`hygiene` 0E/286W、`adr-index` 0E/0W、`memory-counts` 0E/1W，均为 PASSED。

### 3. DRIFT-444-1：helper-owned Excel open 契约冲突

- 现象：`docs/spec/excel-t22-production-save-workflow.md` §4 和 ADR-0114 D3 要求
  `open_writable` 请求携带完整 `excel_identity`；ADR-0113 D2 又规定每个 helper
  最多拥有一个 Excel application，Host 不得直接接触 COM。
- 当前实现：`ControlSession::accept` 接受客户端提供的 Excel identity 并发布
  `writing` journal；`assistant-excel-save-helper` 的 server loop 不创建 Excel、不调用
  COM，只执行控制状态机。`excel_com_runner_write.rs` 的真实 writable COM 路径仍是
  `#[cfg(test)]` 验收代码。
- 影响：Host 在 helper 尚未创建 Excel 时不可能知道真实 Excel identity。若继续按当前
  payload 验收，只能是 Host 代建 Excel 后把 identity 交给 helper，违反 helper ownership；
  或是手工构造 identity，违反证据真实性。
- 已停工作：未启动 Excel，未生成 journal，未执行 Host kill/restart，未把控制面 helper
  测试冒充本卡通过。

建议选项：

- **A（推荐）**：新增 Accepted ADR/spec 澄清。`open_writable` 请求只带 workbook path；
  helper 自己创建/打开 Excel，捕获完整 identity，先持久化 `writing`，再在响应中返回
  identity。Host 只消费响应，不提供 identity。
- **B（不推荐）**：Host 创建 Excel 后把 identity 交给 helper。该方案违反 ADR-0113 D2
  的 helper ownership，并扩大 Host 的 COM 责任。
- **C（不推荐）**：允许手工/journal 外部注入 identity 做验收。该方案无法证明真实
  helper ownership，不能作为 production gate 证据。

### 4. DoD 核对

- [x] 执行前真实采样并确认 `EXCEL.EXE=0`。
- [x] 真实 helper control-only 与 crash-before-clean-shutdown 基线测试通过。
- [ ] Host kill/restart、startup recovery sweep 与 Excel orphan 收敛未执行。
- [ ] Open、Close、Quit hang 未执行。
- [ ] 用户文件 digest 与完整 incident/journal 证据未取得。
- [x] 未使用 fake journal、手工 identity 或 test-only supervisor 冒充真实验收。
- [x] production `tools.json`、ToolBus、rollback、assembly 与 COM save 保持关闭。
- [x] 本地 fmt/clippy/workspace/deny 与 docs/governance gates 通过。
- [x] PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 本轮为人类在场的验收准备，未执行需要 helper-owned Excel 的真实 crash。
- Strict rollout audit（`-LastTurns 1 -AllowGrowth`）：主工作 turn 为
  `powershell=146 / bash=13 / cmd=0 / missing=0 / unknown=0`；evidence
  修订前的 continuation 为 `powershell=6 / bash=1 / cmd=0 / missing=0 /
  unknown=0`。两段相关 turn 合计 `bash=14`，不把该偏差解释为已消除。

### 6. 新增长期记忆

- 无。契约冲突先由 `DRIFT-444-1` 和 `PL-121` 承接；Accepted ADR 前不得写成长效实现事实。

### 7. 遗留问题与下一步

- 人类先裁决 `DRIFT-444-1`。推荐采用选项 A，并以独立 governance card 将 ADR/spec
  澄清转为 Accepted。
- Accepted 后先实现真实 helper-owned Excel open/identity response，再回到 TASK-444
  执行人类在场 Host kill/restart、helper crash、hang 与 `EXCEL.EXE=0` 验收。

### 8. 外部证据

- 当前 branch：`codex/task-444-real-crash-acceptance`。
- implementation / evidence PR：[#1002](https://github.com/snofin18/ai-assistant/pull/1002)，
  checks 11/11 success。
- merge：`4f17e97bdd1fb31cc212482211b434821f10de80`。
- post-merge main CI：`47994297938` success。
- 本卡继续保持 **Blocked**；merged PR 只交付真实阻塞证据，不代表 helper-owned Excel
  crash acceptance 已完成。

### 9. 给审阅者的关注点

- 是否同意 `open_writable` 的 Excel identity 必须由 helper 产生并在响应中返回。
- 是否确认 Host 代建 Excel 或外部注入 identity 均不得作为 production gate 证据。
- 在 ADR/spec 接受前，TASK-444 必须保持 Blocked，不能以控制面 helper 测试代替验收。

### 10. DRIFT-444-1 Resolved（2026-12-08）

- 人类明确批准 ADR-0118；TASK-447 已把 `open_writable` 改为 helper-owned identity
  的 Accepted 契约。
- `DRIFT-444-1` 的契约冲突已裁决，`PL-121` 可闭环。
- 本卡继续保持 **Blocked**：下一步必须先实现真实 helper-owned Excel create/open、
  identity capture、`writing` journal 与 identity response，再执行人类在场的 Host
  kill/restart、helper crash、hang、digest 与最终 `EXCEL.EXE=0` 验收。

### 11. 人类在场真实验收（2026-12-10）

- 人类明确确认在场并授权仓库外临时工作簿
  `C:\Users\fexfe\AppData\Local\Temp\task444-human-acceptance.xlsx`。
- fixture：4,879 bytes；生成前后均确认 `EXCEL.EXE=0`；SHA-256
  `e1eea64f4b8027b2cc7050a4f8ac36395fa4e2ff5ec3b204a488252dfcfc939c`。
- 验收 harness 仅存在于 ignored `target/task444-harness`。它调用 production
  `assemble_production_host_with_recovery`、真实 `WindowsPlatform`、
  `WindowsRecoveryProvider` 和真实 `assistant-excel-save-helper.exe`；没有提交测试代码，
  没有手写 journal、手工 Excel identity、fake journal 或 test-only supervisor。

Host kill/restart：

- run：`target/task444-runs/host-kill-20261210-152453`。
- helper-owned open 成功，journal phases 为 `starting` / `open` / `writing`；live Host
  PID `20812`、helper PID `17852`、Excel PID `20968`，journal 中 Excel
  PID/FILETIME/path 与 live process 一致。
- 强制终止 Host 后 helper=0、Excel=0，3 份 journal 保留。
- 新 Host assembly 的 startup sweep 对 `Writing` family 执行 `RemovedJournal`，
  `remaining_files=0`、issues 为空；最终 journal=0、`EXCEL.EXE=0`。

helper crash：

- run：`target/task444-runs/helper-crash-20261210-152514`。
- Host PID `12008`、helper PID `9136`、Excel PID `33360`；崩溃前 journal Excel
  identity 与 live Excel FILETIME 完整匹配。
- 强制终止 helper 后 helper=0，Excel PID `33360` 成为真实 orphan，3 份 journal 保留。
- 终止旧 Host 后重启 execution Host；startup sweep 返回
  `phase=Writing, identity_matched=true, action=TerminatedProcessTree,
  remaining_files=0`、issues 为空；最终 journal=0、`EXCEL.EXE=0`。

Open/Close/Quit 有界失败：

- Open：`target/task444-runs/open-timeout-20261210-153037`；helper timeout 1,500 ms，
  实测约 2.1 s 后 exit code 5，保留 `starting` / `open` 2 份 journal，Excel=0。
  startup sweep 因 Open phase 没有 Excel identity，按 fail-closed 规则返回
  `TargetUnresponsive` + `RetainedJournal` incident；没有猜测删除 journal。
- Close：`target/task444-runs/close-timeout-20261210-153006`；真实 helper-owned Excel
  进入 `Closing`，helper exit code 5，实测 7,793 ms；Excel=0，startup sweep 对
  `Closing` family 执行 `RemovedJournal`，最终 journal=0。
- Quit：`target/task444-runs/quit-timeout-20261210-153014`；真实 helper-owned Excel
  进入 `Terminal`，helper exit code 5，实测 5,091 ms；Excel=0，startup sweep 对
  `Terminal` family 执行 `RemovedJournal`，最终 journal=0。
- 专项 timeout/reap 与 cleanup incident 用例：
  `test_excel_save_helper_binary_accept_timeout_is_exit_five`、
  `test_supervisor_observes_bounded_helper_timeout_and_reaps`、
  `test_writing_journal_and_cleanup_failures_mark_cleanup_incident`、
  `test_opener_internal_cleanup_failure_marks_cleanup_incident` 均 `1 passed / 0 failed`。

最终采样：

- 工作簿 SHA-256 仍为
  `e1eea64f4b8027b2cc7050a4f8ac36395fa4e2ff5ec3b204a488252dfcfc939c`，没有被隐式覆盖。
- 所有验收 run 结束后 `EXCEL.EXE=0`、`assistant-excel-save-helper=0`。
- 未改 production `tools.json`、ToolBus、rollback、assembly Excel 或 COM save；
  上述 surface 继续保持关闭。

### 12. Review 状态

- 本节的真实进程、journal、identity、recovery action、timeout 与 digest 证据已满足
  DoD；本 PR 先把任务卡推进到 **Review** 并记录实现/证据。
- merge hash、post-merge CI 与最终 Done 状态留给独立 evidence backfill PR 完成，
  避免把尚未发生的合并结果写成已通过。

### 13. Done evidence（2026-12-10）

- evidence PR：[#1050](https://github.com/snofin18/ai-assistant/pull/1050)，checks
  11/11 success。
- merge：`b06da09dd68880cb60ce4a563e411528be252679`。
- post-merge main CI：`48498006316` success。
- PR #1050 已真实执行并记录 Host kill/restart、helper crash + orphan recovery、
  Open/Close/Quit timeout、workbook digest 不变和最终 `EXCEL.EXE=0`。
- production `tools.json`、ToolBus、rollback、assembly Excel 与 COM save 保持关闭。
