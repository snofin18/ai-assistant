# TASK-482 Excel production gate readiness re-audit

- 状态：**Done**
- 阶段：Stage 2 Excel production gate / read-only readiness re-audit
- 依赖：TASK-470 / TASK-472 / TASK-473 / TASK-480 / TASK-481 Done；ADR-0113 / ADR-0118 / ADR-0120 / ADR-0121 Accepted

---

## write scope

- `tasks/TASK-482-excel-production-gate-reaudit.md`
- `docs/audits/excel-production-gate-readiness-2026-12-29.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

在 TASK-470 旧审计之后完成 TASK-472、473、480、481 的情况下，对当前 `main` 做一次
只读 production gate 复审计：逐项核对 ADR-0121 D9 与 T2.2 production spec §9 的
当前证据，明确剩余阻塞、不能混用的旧证据，并给出下一张卡的顺序。

## In scope

- 核对 `production.rs` / `main.rs` 的 `AdapterKind`、production asset load 与 recovery
  assembly 入口。
- 核对 `excel_t21` 在 production module graph 中的状态，区分 TASK-481 的 test-only 真实
  COM 验收与 production elevation。
- 核对 TASK-474–478 私有 helper/client/recovery/wired runtime 与当前真实 crash/hang
  验收覆盖，按 T2.2 production spec §9 列出仍未覆盖的 wired-runtime 场景。
- 运行只读的 ignored 测试清单、Excel adapter pack 校验与文档门禁，核对
  `tools.json`、`rollback/recipes.json` 仍为空。
- 输出 G1–G9 gate 矩阵、P0–P3 findings、NO-GO/GO 结论和下一张卡建议，并同步本卡、
  Stage 2、PLAN、README、LEDGER。

## Out of scope

- 不修改任何产品、测试、Adapter JSON、`tools.json`、rollback recipe、ToolBus、
  production assembly、依赖、`Cargo.toml`/`Cargo.lock`、公共 API 或 schema。
- 不启动真实 Excel/COM/GUI，不重跑 TASK-480/481 真实验收，不把旧证据当作新执行。
- 不修改 ADR/spec 或放宽 production gate；若发现契约冲突，只记录 DRIFT/后续卡建议。
- 不填写 Excel `tools.json`/rollback recipe，不开放生产表面。

## 必须遵守

1. 只读审计产品代码与当前仓库状态，所有新建议必须明确标为后续卡。
2. 区分 TASK-469 的 direct helper 10/10、TASK-480 的 wired-runtime 单次场景和
   TASK-481 的 T2.1 read-only 验收，不能互相冒充。
3. T2.2 spec §9 的每项门禁必须逐项有 PASS / PARTIAL / BLOCKED 结论；不得用
   “已有实现”代替“production gate 已满足”。
4. 明确 production assembly 仍无 `AdapterKind::Excel`，production CLI 仍调用无 recovery
   的装配入口（若当前代码仍如此）。
5. 热点文件写前 `guard acquire`、写后 `guard release`；不新增依赖或测试断言放宽。
6. 所有 `exec_command` 显式使用 `shell="powershell"`；不得伪造命令输出。

## 验收命令

```powershell
cargo test -p assistant-agent-core --lib excel_t21_acceptance -- --list
cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime -- --list --ignored
cargo run -q -p xtask -- adapter-validate adapters/com.microsoft.excel --report-only
python adapters/com.microsoft.excel/tests/validate_adapter_pack.py
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

预期：只读清单与 adapter pack 校验真实输出；审计文档给出 G1–G9 矩阵、findings 和
NO-GO 结论；治理门禁 PASSED；产品/测试/契约/依赖零改动。

## DoD

- [ ] 审计文档逐项覆盖 ADR-0121 D9 / T2.2 spec §9 的全部 production gate。
- [ ] 明确记录当前 wired-runtime 真实验收中已覆盖与未覆盖的项，不把旧的 direct-helper
      10/10 或 T2.1 read-only 10/10 混作 T2.2 wired-runtime 10/10。
- [ ] 明确 `excel_t21` 仍为 `#[cfg(test)]`，TASK-481 不构成 production elevation。
- [ ] 明确 `production.rs` 是否仍无 `AdapterKind::Excel`、`tools.json` 与 rollback recipe
      是否仍为空，以及 `main.rs` recovery assembly 现状。
- [ ] 输出按优先级排序的后续卡建议，并保持当前 production surface NO-GO。
- [ ] 仅同步 TASK-482 卡、审计文档、Stage 2、PLAN、README、LEDGER。
- [ ] 治理门禁、git diff check、PR/CI/merge/post-merge main CI 与独立 Done evidence 完整。

<!-- 分界线：以上为卡片正文，Orchestrator 所有，Implementer 只读。
     以下由 Implementer 填写执行记录。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-482 Excel production gate readiness re-audit
【目标】对 TASK-470 之后的新证据做只读 production gate 复审计并给出下一卡顺序
【write scope】仅：TASK-482 卡、审计文档、Stage 2、PLAN、README、LEDGER
【铁律】只读产品代码；Evidence 不混用；不得把私有实现冒充 production gate；热点文件用 guard
【禁止】不改产品/测试/依赖/契约/Adapter JSON/tools.json/rollback/ToolBus/assembly；不启动 Excel
【验收】ignored 清单、adapter pack 校验、治理门禁、diff check
【依赖】TASK-470/472/473/480/481 Done；ADR-0113/0118/0120/0121 Accepted
【疑问】无
```

### 2. 实际改动

- 新增 `docs/audits/excel-production-gate-readiness-2026-12-29.md`：以
  `27bc65c3890bb5cee5311024327deb68a8450de7` 为基线，给出当前结论、契约依据、
  证据分层、G1-G9 gate 矩阵、ADR-0121 D9 实施顺序核对、P0-P3 findings、
  只读验证、后续卡顺序与 stop conditions。
- 同步 `plans/stage-2-excel.md` 的 TASK-482 Review 记录与 G16 条目、`PLAN.md`
  当前状态块、`README.md` 状态行与最近进展，以及 `LEDGER.md` Review 行。
- 未修改产品代码、测试、依赖、`Cargo.toml`/`Cargo.lock`、schema、公共 API、
  ADR/spec、Adapter JSON、`tools.json`、rollback recipe、ToolBus 或 assembly。
- 独立 Done evidence 回填只更新本卡状态/记录、审计 closeout、Stage 2、PLAN、
  README 与 `LEDGER.md`，不改实现范围。

### 3. 验收输出摘要

- `cargo test -p assistant-agent-core --lib excel_t21_acceptance -- --list`
  → `2 tests, 0 benchmarks`，列出
  `test_windows_excel_t21_real_read_acceptance_single` 与
  `test_windows_excel_t21_real_read_acceptance_ten_cycles`。
- `cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime -- --list --ignored`
  → `8 tests, 0 benchmarks`，列出
  `helper_kill_saved`、`host_kill_saved`、`rollback_failure_incident`、
  `close_timeout`、`finalize_saved`、`open_timeout`、`quit_timeout`、`rollback`；
  未发现 wired `finalize_saved`/`rollback` 10/10 或 `writing` 状态 crash 入口。
- `cargo run -q -p xtask -- adapter-validate adapters/com.microsoft.excel --report-only`
  → `scanned_files=7`、`0 error(s), 0 warning(s)`、`PASSED`。
- `python adapters/com.microsoft.excel/tests/validate_adapter_pack.py`
  → `PASSED: app_id=com.microsoft.excel targets=2 tools=0 recipes=0 interrupts=6 probe_status=provisional`。
- 只读代码核对：
  - `apps/agent-core/src/lib.rs:32-34` 仍为 `#[cfg(test)] #[path = "excel_t21.rs"] pub mod excel_t21;`；
  - `apps/agent-core/src/production.rs:85-90` 的 `AdapterKind` 只有 `Notepad`、`Paint`，
    `production.rs:422`/`:450` 仅匹配两类；
  - `apps/agent-core/src/main.rs:207` usage 仍为 `--adapter-kind notepad|paint`，
    `main.rs:379-394` 的 parser/default root 只支持两类，`main.rs:434` 仍调用
    `assemble_production_host`，未调用 `assemble_production_host_with_recovery`；
  - `adapters/com.microsoft.excel/tools/tools.json` 为 `tools: []`，
    `rollback/recipes.json` 为 `recipes: []`。
- 本地治理门禁最终结果：`hygiene` 647/0E/352W PASSED；`card-check`
  385/0E/864W PASSED；`docscan` 915/0E/183W PASSED；`refscan`
  1608/0E/0W PASSED；`check-ledger` 0E/0W PASSED；`check-comments`
  647/0E/80W PASSED；`git diff --check` PASSED。
- 实现 PR [#1216](https://github.com/snofin18/ai-assistant/pull/1216)：base `main`，
  head `b38f92c48b85282423187b8bb5f987484f7030db`，checks 22/22 completed
  （21 success + 1 skipped，0 failed），`MERGEABLE`、`mergeStateStatus=CLEAN`；
  merge `2b85a042663aa633403c39875bb249cc49cbcd83` at
  `2026-12-29T07:26:20Z`；post-merge `main` CI run `52472765113` completed
  success（10 success + 1 skipped，0 failed）。

### 4. DoD 核对

- [x] 审计文档逐项覆盖 ADR-0121 D9 / T2.2 spec §9 的全部 production gate。
- [x] 明确记录 wired-runtime 已覆盖与未覆盖项，未把 direct-helper 或 T2.1 test-only
      10/10 混作 wired runtime 10/10。
- [x] 明确 `excel_t21` 仍为 `#[cfg(test)]`，TASK-481 不构成 production elevation。
- [x] 明确 `AdapterKind::Excel`、helper client/recovery wiring 缺失，`tools.json` 与
      rollback recipe 仍为空，production CLI 仍使用无 recovery 装配入口。
- [x] 输出按优先级排序的后续卡建议，并保持当前 production surface NO-GO。
- [x] 仅同步 TASK-482 卡、审计文档、Stage 2、PLAN、README、LEDGER。
- [x] 实现 PR #1216 CI/merge/post-merge main CI 已完成；本独立 Done evidence PR
      完成最终文档回填。

### 5. 偏差

- 无契约或 write scope 漂移。
- 本 turn 最终严格 rollout 审计为 `bash=2`、`cmd=0`、`missing=0`、`unknown=0`，
  即 `shell_misuse=2`；两次均为只读命令误填 `shell="bash"`，已被 PreToolUse
  重写为 PowerShell，无文件写入影响。Review 行记录的 interim `shell_misuse=1`
  已由此 Done 记录（及 LEDGER 更正说明）完全覆盖。
- 初次写入审计报告时两处 Markdown 表格中的原始 `|` 触发 `docscan` 表格列数错误；
  已转义为 `\|` 并确认 `docscan` 通过，未放宽任何门禁。

### 6. 更合理做法

- 把“私有实现已通过”“单次 wired 验收已通过”“production gate 已完成”分成独立
  证据层，避免用旧 direct-helper 10/10 或 test-only T2.1 10/10 冒充当前 wired
  runtime 与 production assembly 的验收。
- 下一张卡应先补 G6 的 wired 10/10 与 `writing` crash 场景，再推进 T2.1 elevation，
  最后才接 production `AdapterKind::Excel`/helper client/recovery 与 adapter pack。

### 7. 遗留问题

- G6 仍缺当前 wired runtime 的 `finalize_saved` 10/10、`rollback` 10/10，以及
  `writing` 状态 Host kill/restart 与 helper crash 真实验收。
- G7 仍缺 T2.1 four read Tool production elevation 与 production runtime 收敛验收。
- G8 仍缺 production `AdapterKind::Excel`、helper client 与 recovery composition-root
  wiring，production CLI 仍走无 recovery 的 `assemble_production_host`。
- G9 的最终 adapter pack、rollback recipe、ToolBus 注册、production smoke 与独立
  review 均必须等待前序 gate 完成后另开卡；当前保持关闭。
- 实现 PR #1216、22/22 checks、merge 与 post-merge main CI 均已完成；本独立
  Done evidence PR 负责把本卡收口为 Done，production surface 继续关闭。

### 8. 新增长期记忆

无；未修改 `docs/memory/*`、`MEMORY.md` 或其他长期记忆文件。

### 9. 给审阅者的关注点

1. 核对 G6 的结论是否严格区分 TASK-480 的 8 个 wired 单次场景、TASK-469 的
   direct-helper 10/10 与 spec §9 尚缺的 wired 10/10/`writing` crash 证据。
2. 核对 G7/G8 的结论是否准确反映 `excel_t21` 仍为 `#[cfg(test)]`、production
   `AdapterKind` 只有 Notepad/Paint，以及 CLI 仍调用无 recovery 装配入口。
3. 核对本次仅新增/更新治理文档与审计报告，未触碰产品、测试、依赖、schema、
   Adapter JSON、`tools.json`、rollback recipe、ToolBus 或 assembly。
