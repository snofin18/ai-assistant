# TASK-453 ADR-0120 acceptance and workflow spec alignment

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / ADR acceptance

---

## write scope

- `tasks/TASK-453-adr-0120-acceptance.md`
- `docs/adr/0120-excel-helper-scalar-save-payload.md`
- `docs/adr/README.md`
- `docs/spec/excel-t22-production-save-workflow.md`
- `docs/memory/decisions.md`
- `MEMORY.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

根据人类明确批准，将 ADR-0120 从 Draft 转为 Accepted，并把 scoped scalar-save
payload、layered receipt、shadow/readback/fingerprint 与错误投影同步到 Accepted workflow spec。

## In scope

- 正式化 ADR-0120 文件与 registry 状态，下一可用编号保持不变。
- 同步 workflow spec 的 exact request/selector/scalar/receipt 与失败投影。
- 追加 `docs/memory/decisions.md` 决策事实，更新 `MEMORY.md` 规模表。
- 同步 Stage 2、PLAN、README、LEDGER 的 Done/Review 记录。
- 明确 production helper、COM、ToolBus、`tools.json`、rollback、assembly 仍不开放。

## Out of scope

- 不实现 helper/control parser、COM runner、shadow、readback、production ToolBus、
  `tools.json`、rollback 或 assembly。
- 不启动 Excel，不读写真实工作簿，不执行 GUI/真机验收。
- 不修改公共 API、schema、ErrorCode、依赖或已有 ADR 语义。

## 必须遵守

1. ADR-0120 的 Accepted 状态必须与 `docs/adr/README.md` 同步。
2. spec 必须引用 ADR-0120 作为 exact payload/receipt SSOT，不得自行扩大 contract。
3. metadata fingerprint、range/file digest、shadow identity 不得混写。
4. 仍使用 existing ErrorCode；新增语义只描述投影优先级。
5. ADR Accepted 不等于 production implementation 已完成。

## 验收

```powershell
cargo run -p xtask -- adr-index
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- refscan
cargo run -p xtask -- hygiene
cargo run -p xtask -- memory-counts
cargo run -p xtask -- check-ledger
git diff --check
```

预期：ADR-0120 Accepted、spec 与 registry 对齐、memory 计数正确；production code/surface
保持零改动。

## DoD

- [ ] ADR-0120 正式文件状态为 Accepted，registry 同步。
- [ ] workflow spec exact payload/receipt/失败投影同步。
- [ ] decisions 与 MEMORY 规模表同步。
- [ ] Stage 2/PLAN/README/LEDGER 状态同步。
- [ ] 全部文档门禁与 PR/CI/merge/main CI 完成。

## 依赖

- 人类于 2026-12-14 明确批准 ADR-0120。
- TASK-451/TASK-452 Done。
- ADR-0113/0114/0115/0116/0117/0118 Accepted。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-453 ADR-0120 acceptance
【目标】将已批准的 scalar-save payload/receipt 契约转为 Accepted 并同步 spec
【write scope】仅：本卡、ADR-0120、registry、workflow spec、decisions/MEMORY、Stage 2、PLAN、README、LEDGER
【铁律】人类批准已明确；exact schema 以 ADR 为 SSOT；metadata/range/file 分层；production surface 仍关闭
【禁止】不实现 helper/COM/ToolBus/tools.json/rollback/assembly；不启动 Excel/真实工作簿
【验收】adr/card/doc/ref/hygiene/memory/ledger/diff gates
【依赖】TASK-451/TASK-452 Done；ADR-0113..0118 Accepted
【疑问】无；执行 acceptance 与文档同步
```

### 2. 实施摘要

- 将 ADR-0120 Draft 文件正式化，并记录人类 2026-12-14 批准。
- 将 exact request、scoped selector、scalar、bounded receipt、failure projection 同步进
  Accepted workflow spec。
- 追加 `docs/memory/decisions.md`，更新 `MEMORY.md` 的规模表。
- 同步 Stage 2、PLAN、README、LEDGER；production surfaces 保持关闭。

### 3. 验收输出

- `cargo run -q -p xtask -- adr-index` → `scanned=109 errors=0 warnings=0`，PASSED。
- `cargo run -q -p xtask -- card-check` → `scanned=356 errors=0 warnings=684`，PASSED；
  warning 均为仓库既有的记录区骨架缺失提示。
- `cargo run -q -p xtask -- docscan` → `scanned=842 errors=0 warnings=183`，PASSED；
  warning 均为仓库既有重复标题、重复节号或空节提示。
- `cargo run -q -p xtask -- refscan` → `scanned=1452 errors=0 warnings=0`，PASSED。
- `cargo run -q -p xtask -- hygiene` → `scanned=564 errors=0 warnings=291`，PASSED；
  warning 均为仓库既有规模与复杂度建议。
- `cargo run -q -p xtask -- memory-counts` → `scanned=10 errors=0 warnings=1`，PASSED；
  唯一 warning 是既有的 `docs/memory/apps/paint.md` 超过归档阈值。
- `cargo run -q -p xtask -- check-ledger` → `0 error(s), 0 warning(s)`，PASSED。
- `git diff --check` → 无输出，PASSED。
- PR #1079 checks 11/11 success；merge
  `a382f5e1ce2074a6b2d7a012ddb766b3ede661e6`；post-merge main CI `49219381094`
  success。

### 4. DoD 核对

- [x] ADR-0120 人工批准已收到。
- [x] Accepted 文件与 registry 状态已同步。
- [x] workflow spec exact schema、receipt 与 failure projection 已同步。
- [x] decisions/MEMORY 与 Stage 2/PLAN/README/LEDGER 已同步。
- [x] 全部文档门禁已通过，且无新增 error。
- [x] PR #1079 checks 11/11、merge 与 post-merge main CI `49219381094` 均完成。

### 5. 偏差

- 无；本卡是契约 acceptance，不是 production implementation。

### 6. 新增长期记忆

- ADR-0120 Accepted：scalar-save exact payload/receipt 合同进入短期事实；实现与真机验收另卡。
