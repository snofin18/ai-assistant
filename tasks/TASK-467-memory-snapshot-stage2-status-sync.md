# TASK-467 MEMORY.md Stage 2 snapshot and Stage 2 plan status sync

- 状态：**Done**
- 阶段：2　子阶段：跨阶段治理　批次：Orchestrator 文档对账　依赖：TASK-395、TASK-400、TASK-466 Done；ADR-0021、ADR-0030、ADR-0039、ADR-0041、ADR-0072、ADR-0083
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-467-memory-snapshot-stage2-status-sync.md`
- `MEMORY.md`（仅 §1 当前状态快照与最近更新日期）
- `plans/stage-2-excel.md`（仅 TASK-395 状态标记、TASK-467 行与当前进度句）
- `PLAN.md`（仅当前状态块）
- `README.md`（仅状态行、`## 当前阶段`、`## 最近进展`）
- `LEDGER.md`（只追加）

## 目标

在人类明确授权的 Orchestrator 文档对账范围内，把 `MEMORY.md` §1 从过期的
2026-10-05 Stage 1 快照刷新为 Stage 2 当前稳定事实源，并修正 Stage 2 计划表中
仍写 `TASK-395 Ready/WIP` / `Ready` 的陈旧状态标记；不改产品代码、公共契约或历史记录。

## In scope

- 将 `MEMORY.md` §1 的最近更新日期与正文刷新为当前阶段稳定事实源；派生值只写查询指针。
- 仅把 `plans/stage-2-excel.md` 中 TASK-395 行的状态标记改为 Done，保留其余任务正文。
- 新增 TASK-467 计划行，并同步 Stage 2 当前进度句、`PLAN.md` 当前状态块、`README.md`
  允许的三处与 `LEDGER.md`。
- 执行 docs-only 治理门禁，提交实现 PR；合并后独立回填 Done evidence。

## Out of scope

- 不改 `crates/**`、`apps/**`、`adapters/**`、`protocol/**`、测试、依赖或 `Cargo.lock`。
- 不改 schema、公共 API、ErrorCode、ADR、spec 或 `docs/memory/*`。
- 不改 `MEMORY.md` §0 路由段、规模表、§7 归档索引或历史条目。
- 不改其他 TASK 卡正文、其他计划条目正文、历史 LEDGER 行或历史运行日证据。
- 不启动 Excel、COM、GUI，不进行人类在场验收，不开放 production `tools.json`/ToolBus。

## 必须遵守

1. `MEMORY.md` 修改仅限人类本次明确授权的 Orchestrator-only §1 快照与日期。
2. 遵守 ADR-0072：快照只保留稳定事实与事实源指针，不抄哈希、数量、测试数或覆盖率。
3. 遵守 ADR-0041：计划表只改 TASK-395 状态标记、新增 TASK-467 行和当前进度，不改其他正文。
4. 每个公共热点文件先 `guard acquire`，写完立即 `guard release`；不得使用 `--force`。
5. 每条 `exec_command` 显式使用 `shell: "powershell"`；不得伪造未执行的门禁结果。
6. 实现 PR 必须 base=main、checks>=11、pending=0、failed=0、`MERGEABLE` 且
   `mergeStateStatus=CLEAN`；合并后等待 main CI 成功，再走独立 Done backfill。

## 验收命令

```powershell
git diff --check
cargo fmt --all --check
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- memory-counts
cargo run -q -p xtask -- adr-index
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
```

预期：全部治理门禁 0 error / PASSED；只修改允许的治理文档；`MEMORY.md` §1 不再含
2026-10-05 Stage 1 快照，Stage 2 计划中不再有 `TASK-395 Ready/WIP`。

## DoD

- [ ] `MEMORY.md` §1 已刷新为 Stage 2 稳定事实源且不含过期派生值。
- [ ] Stage 2 计划中 TASK-395 状态标记已更正，任务正文其余文本未改写。
- [ ] TASK-467 计划行、PLAN、README 三处与 LEDGER 同批同步。
- [ ] 公共热点 guard 开锁/释放完整，验收门禁全绿。
- [ ] 实现 PR、CI、merge 与 Done evidence backfill 全部完成。

<!-- ══ 分界线：以上为卡片正文，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上任何一行 = 漂移触发器 ⑤。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-467 MEMORY.md Stage 2 snapshot and Stage 2 plan status sync
【目标】刷新 MEMORY.md §1 到 Stage 2 稳定事实源，并修正 Stage 2 表 TASK-395 状态标记
【write scope】仅：本卡、MEMORY.md §1、Stage 2 的 TASK-395 状态标记/TASK-467 行/进度、PLAN、README 三处、LEDGER
【铁律】仅用本次 Orchestrator 授权范围；稳定事实只写指针；不改任务正文；热点先 guard；证据诚实
【禁止】不改产品代码、测试、依赖、Cargo.lock、schema、公共 API、ADR/spec、docs/memory/*、MEMORY §0/§7 或历史记录
【验收】fmt、diff-check、hygiene、memory-counts、adr-index、check-comments、card-check、docscan、refscan、check-ledger
【依赖】TASK-395、TASK-400、TASK-466 Done；人类已明确授权刷新 MEMORY §1 与 TASK-395 状态标记
【疑问】无
```

### 2. 实际改动文件

- `tasks/TASK-467-memory-snapshot-stage2-status-sync.md`
- `MEMORY.md`（仅 §1 快照与最近更新日期）
- `plans/stage-2-excel.md`（仅 TASK-395 状态标记、当前进度句、TASK-467 行）
- `PLAN.md`（仅当前状态块）
- `README.md`（仅状态行、`## 当前阶段`、`## 最近进展`）
- `LEDGER.md`（只追加 TASK-467 `Review` 行）

### 3. 验收输出摘要

- `cargo fmt --all --check` -> exit 0。
- `git diff --check` -> exit 0。
- `cargo run -q -p xtask -- hygiene` -> 0 errors / 305 warnings / PASSED。
- `cargo run -q -p xtask -- memory-counts` -> scanned=10 / 0 errors / 1 warning / PASSED。
- `cargo run -q -p xtask -- adr-index` -> scanned=109 / 0 errors / 0 warnings / PASSED。
- `cargo run -q -p xtask -- check-comments` -> 0 errors / 80 warnings / PASSED。
- `cargo run -q -p xtask -- card-check` -> scanned=370 / 0 errors / 756 warnings / PASSED。
- `cargo run -q -p xtask -- docscan` -> scanned=873 / 0 errors / 183 warnings / PASSED。
- `cargo run -q -p xtask -- refscan` -> scanned=1520 / 0 errors / 0 warnings / PASSED。
- `cargo run -q -p xtask -- check-ledger` -> `plan_date=2026-12-18` /
  `ledger_last_date=2026-12-18` / PASSED。
- `MEMORY.md` §1 不再命中 `2026-10-05`、`127.0.0.1:30000` 或
  `尚未创建正式排期`；Stage 2 文件中 `TASK-395.*Ready|Ready.*TASK-395` 无命中。
- 新增/修改文件 CRLF=0；公共热点 guard 状态为 `NONE`。
- Done evidence：PR #1140 checks 22/22 completed（21 success + 1 skipped，0 failed）；
  push run `50202917193` success，pull_request run `50202945454` success；merge
  `c75820016d6e10287aa8c9a067441bdfd71068bf`；post-merge main CI `50204712153`
  success（10 success + 1 skipped，0 failed）。

### 4. DoD 逐条核对

- [x] `MEMORY.md` §1 已刷新为 Stage 2 稳定事实源且不含过期派生值。
- [x] Stage 2 计划中 TASK-395 状态标记已更正，任务正文其余文本未改写。
- [x] TASK-467 计划行、PLAN、README 三处与 LEDGER 同批同步。
- [x] 公共热点 guard 开锁/释放完整，验收门禁全绿。
- [x] 实现 PR、CI、merge 与 Done evidence backfill 全部完成（PR #1140 / merge
  `c7582001` / main CI `50204712153`）。

### 5. 偏差

- 产品/契约偏差：none。
- 范围说明：除表行外，同一 Stage 2 计划文件当前进度文字中的两处 TASK-395
  `Ready` 也同步为 Done；仍属获批的 TASK-395 状态标记范围，未改其他任务正文或历史记录。
- 工具通道：本轮所有 `exec_command` 均显式使用 `shell: "powershell"`，无 shell 误用。

### 6. 更合理做法

- `MEMORY.md` §1 只保留稳定边界和查询命令/文件指针，避免下一次提交后再次漂移。
- TASK-395 行只改状态词，不顺手重写描述，保持 ADR-0041 的编辑边界可审阅。

### 7. 遗留问题

- 真实 Excel/COM 人类在场验收与 production `tools.json`/ToolBus/rollback/assembly 不在本卡范围，
  继续按既有阶段边界关闭。

### 8. 新增长期记忆

- 无。

### 9. 给审阅者的关注点

- 确认 `MEMORY.md` 只改 §1 与日期，且没有手写哈希、数量、覆盖率等派生值。
- 确认 Stage 2 行只改 TASK-395 状态标记，其余正文与历史行未被改写。
- 确认无产品代码、测试、依赖、schema、公共 API 或 ADR/spec 变更。
