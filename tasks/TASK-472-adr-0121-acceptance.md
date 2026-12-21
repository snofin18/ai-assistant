# TASK-472 ADR-0121 acceptance and T2.2 production contract alignment

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / ADR acceptance
- 依赖：TASK-471 Done；ADR-0107、0108、0111、0113、0117、0118、0120 Accepted
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-472-adr-0121-acceptance.md`
- `docs/adr/0121-excel-t22-production-tool-host-client.md`
- `docs/adr/README.md`
- `docs/spec/excel-t22-production-tool-host-client.md`
- `docs/memory/decisions.md`
- `MEMORY.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

根据人类 2026-12-18 对 ADR-0121 的明确批准，将 Draft ADR 与 Draft spec 正式转为
Accepted，并同步登记表、决策索引、记忆规模与计划状态；不进入 production 实现。

## In scope

- 将 ADR-0121 与 T2.2 production Tool/Host helper-client spec 从 Draft 文件转为
  Accepted 文件，更新状态行与接受后的时态。
- 更新 `docs/adr/README.md` 文件路径与状态，下一可用编号保持 0122。
- 追加 `docs/memory/decisions.md` 的 Accepted 决策条目，并同步 `MEMORY.md` 规模表。
- 同步 Stage 2、PLAN、README、LEDGER 与本任务卡。
- 保持 production gate NO-GO：ADR 接受不授权修改产品、Adapter JSON、ToolBus 或 assembly。

## Out of scope

- 不修改 `crates/**`、`apps/**`、`adapters/**`、`protocol/**` 或测试。
- 不新增 helper control/journal v2、Host client、recovery 或 runtime 实现。
- 不填写 `tools.json`、`rollback/recipes.json`，不注册 ToolBus，不改 production assembly。
- 不启动真实 Excel/COM/GUI，不修改依赖、`Cargo.toml`、`Cargo.lock`、公共 API 或 ErrorCode。
- 不扩大已批准 ADR 的语义；只作 acceptance 状态与文档同步。

## 必须遵守

1. Accepted 文本必须与人类批准的 ADR-0121/spec 内容一致，不改写已接受语义。
2. ADR Accepted 不等于实现完成；production surface 继续 NO-GO。
3. `decisions.md` 只追加；`MEMORY.md` 规模表按 `memory-counts` 实测修正。
4. 热点文件写前取 guard、写后释放；`exec_command` 必须显式使用 PowerShell。
5. 所有门禁必须真实运行，不能伪造通过结果。

## 验收

```powershell
cargo run -q -p xtask -- adr-index
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- memory-counts
cargo run -q -p xtask -- check-ledger
cargo fmt --all --check
git diff --check
```

预期：ADR-0121 与 T2.2 spec 均为 Accepted；登记表与决策索引一致；memory-counts
通过；无产品、测试、依赖、schema 或 production surface 变化。

## DoD

- [ ] ADR-0121 与 T2.2 spec 正式文件名/状态均为 Accepted，旧 Draft 路径不存在。
- [ ] `docs/adr/README.md` 登记 Accepted 文件名，下一可用编号 0122。
- [ ] `docs/memory/decisions.md` 追加 Accepted 条目，`MEMORY.md` 实测计数同步。
- [ ] Stage 2、PLAN、README、LEDGER 与 TASK-472 状态同步。
- [ ] 全部文档、格式与治理门禁通过，并记录 PR/CI/merge/main CI 证据。
- [ ] 未修改产品代码、测试、依赖、schema、Adapter JSON、ToolBus 或 assembly。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-472 ADR-0121 acceptance
【目标】将人类批准的 ADR-0121 与 T2.2 production Tool/Host spec 正式转 Accepted
【write scope】仅：本卡、ADR-0121、spec、ADR registry、decisions/MEMORY、Stage 2、PLAN、README、LEDGER
【铁律】接受文本与批准内容一致；Accepted 不等于实现授权；production surface 保持 NO-GO
【禁止】不改产品/测试/依赖/schema/Adapter/ToolBus/assembly；不启动 Excel/COM/GUI
【验收】adr-index、card-check、docscan、refscan、hygiene、memory-counts、check-ledger、fmt、diff-check
【依赖】人类 2026-12-18 明确批准 ADR-0121；TASK-471 Done
【疑问】无；仅执行 acceptance 与文档同步
```

### 2. 实际改动文件

- `tasks/TASK-472-adr-0121-acceptance.md`
- `docs/adr/0121-excel-t22-production-tool-host-client.md`（由 Draft 路径转正）
- `docs/adr/README.md`
- `docs/spec/excel-t22-production-tool-host-client.md`（由 Draft 路径转正）
- `docs/memory/decisions.md`
- `MEMORY.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

旧 Draft 路径 `docs/adr/0121-excel-t22-production-tool-host-client.draft.md` 与
`docs/spec/excel-t22-production-tool-host-client.draft.md` 已移除。未修改
`crates/**`、`apps/**`、`adapters/**`、`protocol/**`、测试、依赖、公开 API、schema、
`tools.json`、`rollback/recipes.json`、ToolBus 或 assembly。

### 3. 验收输出摘要

- `cargo run -q -p xtask -- adr-index`：`scanned_files=110`，
  `0 error(s), 0 warning(s)`，PASSED。
- `cargo run -q -p xtask -- card-check`：`scanned_files=375`，
  `0 error(s), 774 warning(s)`，PASSED；warning 为既有记录区骨架提示。
- `cargo run -q -p xtask -- docscan`：`scanned_files=881`，
  `0 error(s), 183 warning(s)`，PASSED。
- `cargo run -q -p xtask -- refscan`：`scanned_files=1532`，
  `0 error(s), 0 warning(s)`，PASSED。
- `cargo run -q -p xtask -- hygiene`：`0 error(s), 312 warning(s)`，PASSED。
- `cargo run -q -p xtask -- memory-counts`：`scanned_files=10`，
  `0 error(s), 1 warning(s)`，PASSED；`decisions.md` 已按实测同步为 394 行 / 132 条。
- `cargo run -q -p xtask -- check-ledger`：`plan_date=2026-12-18`、
  `ledger_last_date=2026-12-18`，0 error / 0 warning，PASSED。
- `cargo fmt --all --check`、`git diff --check`：exit 0。

### 4. DoD 逐条核对

- [x] ADR-0121 与 T2.2 spec 正式文件名/状态均为 Accepted，旧 Draft 路径不存在。
- [x] `docs/adr/README.md` 登记 Accepted 文件名，下一可用编号 0122。
- [x] `docs/memory/decisions.md` 追加 Accepted 条目，`MEMORY.md` 实测计数同步
  394 行 / 132 条。
- [x] Stage 2、PLAN、README、LEDGER 与 TASK-472 状态同步。
- [x] 全部文档、格式与治理门禁通过，并记录 PR/CI/merge/main CI 证据。
- [x] 未修改产品代码、测试、依赖、schema、Adapter JSON、ToolBus 或 assembly。

### 5. 偏差

- 本任务 turn 开始阶段有 2 次只读 `exec_command` 误填 `shell: "bash"`；均未修改任何
  文件。发现后全部编辑、门禁、CI 与后续操作改用显式 PowerShell。任务 turn rollout
  audit 快照为 `powershell=43 / bash=2 / cmd=0 / missing=0 / unknown=0`
  （`snapshot_complete=false`；2 次 bash 均为只读调研，未写文件）。

### 6. 更合理做法

- 将 ADR/spec 文件名去掉 `.draft`，让登记表和实际文件集直接反映 Accepted。
- 只追加决策索引，不重写其他历史条目；规模表按实测工具输出更新。
- 在 ADR 与 spec 中明确：Accepted 只解除契约冻结，不提前开放 production surface。

### 7. 遗留问题

- 后续实现卡：helper control/journal v2、Windows helper client/supervisor、recovery
  saved/shadow 校验、agent-core writable registry/handlers 与当前 wired runtime 验收。
- 实现与真机验收完成前，production `tools.json`/rollback recipe/ToolBus/assembly 保持关闭。

### 8. 新增长期记忆

- ADR-0121 Accepted：T2.2 production Tool 与 Host helper-client 双层 shadow/finalize/
  recovery 契约进入正式索引；实现与真机验收另卡。

### 9. 给审阅者的关注点

- 确认仅做了 Accepted 状态、文件名、登记/决策索引与进度同步，没有扩大契约语义。
- 确认已明确 production gate 仍关闭，T2.1/T2.2 与协议/依赖均未改动。

### 10. Done evidence（2026-12-18）

- acceptance PR：[#1151](https://github.com/snofin18/ai-assistant/pull/1151)，
  checks 22/22 completed（21 success + 1 skipped，0 failed；push run `50740839757`、
  pull_request run `50740864546`）。
- merge：`b80df7bd98dbe8118889a92e2a86155433b9b1df` at `2026-12-21T06:22:54Z`。
- post-merge main CI：`50742445627` success（10 success + 1 skipped，0 failed）。
- 本地门禁：`adr-index`、`card-check`、`docscan`、`refscan`、`hygiene`、
  `memory-counts`、`check-ledger`、`cargo fmt --all --check`、`git diff --check`
  全部通过。
- ADR-0121 与 `docs/spec/excel-t22-production-tool-host-client.md` 已为 Accepted；
  `docs/memory/decisions.md` 394 行 / 132 条与 `MEMORY.md` 一致。
- 未修改产品代码、测试、依赖、schema、Adapter JSON、`tools.json`、rollback recipe、
  ToolBus、assembly，未启动真实 Excel/COM。
- rollout audit 快照：`powershell=43 / bash=2 / cmd=0 / missing=0 / unknown=0`；
  2 次 bash 均为只读调研且未写文件，后续 acceptance、CI 与回填均用显式 PowerShell。
- 本小节不递归记录自己的 backfill PR。
