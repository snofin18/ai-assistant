# TASK-452 ADR-0120 review fixes

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / Draft ADR correction

---

## write scope

- `tasks/TASK-452-adr-0120-review-fixes.md`
- `docs/adr/0120-excel-helper-scalar-save-payload.draft.md`
- `docs/adr/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

修正 ADR-0120 Draft 的独立审查 P1/P2，使 scalar-save payload、named-range
scope、readback、shadow 与 fingerprint 语义可唯一实现，再送人类裁决。

## In scope

- 将 workbook metadata fingerprint、range Value2/Formula digest、文件 digest 与 shadow
  digest 明确拆开。
- Named range 必须带 workbook/worksheet scope，并在 COM resolution 后检查实际 bounds。
- `phase=saved` 前强制 scalar readback 校验、shadow digest 与 pre-file digest 绑定。
- 冻结结构化 resolved range，避免 range address 的引号/绝对引用歧义。
- 明确空 text、Formula 归一化、Save 后 digest 稳定化与 `UserInteraction` 错误投影。
- 同步 ADR registry、Stage 2、PLAN、README、LEDGER 的 Review 状态。

## Out of scope

- 不把 ADR-0120 转为 Accepted。
- 不修改 Accepted workflow spec、helper/control/COM runner、production assembly、
  `tools.json`、ToolBus、rollback、公共 API/schema/ErrorCode 或依赖。
- 不启动 Excel、不访问 GUI、不读写真实工作簿。

## 必须遵守

1. fingerprint 字段必须沿用 `Fingerprint` 的 `sha256:<64 lowercase hex>` 形态；其他文件名
   明确为 digest，不得混淆 metadata、range 与 file 三类证据。
2. named range 必须指定 workbook 或 worksheet scope；解析后必须重验实际 rows/columns/
   cell count。
3. `saved` 只能在 Save、稳定 readback、请求 scalar 校验、shadow digest 等门通过后出现。
4. 失败仍使用 existing ErrorCode，并补充 `UserInteraction` 条件优先级。
5. ADR 未 Accepted 前不得开始 implementation card。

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

预期：ADR-0120 仍为 Draft，但审查 P1/P2 已消解；registry 与状态文档一致；无产品代码
或 production surface 改动。

## DoD

- [ ] ADR-0120 的 metadata/range/file digest 语义唯一。
- [ ] named-range scope 与 resolved cell count 门明确。
- [ ] saved receipt 能证明请求 scalar、readback 与 shadow 恢复证据。
- [ ] resolved range、空 text、Formula 与稳定化规则明确。
- [ ] ADR registry 与状态文档同步。
- [ ] 全部文档门禁和 PR/CI/merge/main CI 完成。

## 依赖

- TASK-451 Done。
- ADR-0113、ADR-0114、ADR-0115、ADR-0116、ADR-0117、ADR-0118 Accepted。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-452 ADR-0120 review fixes
【目标】消解独立审查 P1/P2，使 Draft scalar-save 契约可唯一实现
【write scope】仅：本卡、ADR-0120 Draft、ADR registry、Stage 2、PLAN、README、LEDGER
【铁律】Draft 不冒充 Accepted；fingerprint 必须可解释；saved 只认真实 save/readback；证据 fail-closed
【禁止】不改 spec/helper/COM/ToolBus/tools.json/rollback/assembly；不启动 Excel/真正工作簿
【验收】adr/card/doc/ref/hygiene/memory/ledger/diff gates
【依赖】TASK-451 Done；ADR-0113..0118 Accepted
【疑问】无；修正后再等待人类裁决
```

### 2. 审查输入

独立只读审查确认 P0=0，并提出：

- P1：`pre_fingerprint` / `post_fingerprint` 未区分 workbook metadata fingerprint 与
  range/file digest，且未沿用 `sha256:` 形态。
- P1：named range 未表达 workbook/worksheet scope，未要求 COM resolution 后复验 bounds。
- P1：receipt 缺少请求 scalar 与 readback 的确定性比较，以及 shadow 可恢复绑定。
- P2：`range_address` canonical 形式、空 text、Formula locale 归一化和
  `UserInteraction` 错误投影未冻结。

### 3. 修正摘要

- 将 receipt 拆为 `workbook_fingerprint_before/after`、`range_readback`、
  `pre_file_sha256`、`post_file_sha256`、`shadow_file_sha256` 与 `shadow_id`。
- Named range selector 增加必填 `scope`（workbook 或 worksheet），并要求解析后重验实际
  range bounds/cell count。
- 增加 scalar readback 校验：blank/boolean/number/text 的 Value2 与文本映射必须匹配；
  空 text 拒绝，Formula 只作为稳定 readback evidence，不参与 locale 无关比较。
- 增加 structured resolved range，避免 sheet quoting/绝对引用字符串歧义。
- 增加 Save 后文件 digest 的有界稳定化，以及 `UserInteraction` 条件优先级。

### 4. 验收输出

- `adr-index`：109 files，0E/0W，PASSED。
- `card-check`：355 files，0E/675W，PASSED。
- `docscan`：841 files，0E/183W，PASSED。
- `refscan`：1451 files，0E/0W，PASSED。
- `hygiene`：564 files，0E/291W，PASSED。
- `memory-counts`：10 files，0E/1W（既有 `paint.md` archive-threshold warning），PASSED。
- `check-ledger`：0E/0W，PASSED；PLAN 与 LEDGER 均为 2026-12-14。
- `git diff --check`：clean。

### 5. DoD 核对

- [x] ADR-0120 的 metadata/range/file digest 语义已拆开。
- [x] named-range scope 与 resolved cell count 门已定义。
- [x] saved receipt 已绑定 scalar readback 与 shadow 恢复证据。
- [x] resolved range、空 text、Formula 与稳定化规则已定义。
- [x] ADR registry 与状态文档已通过门禁核验。
- [x] PR/CI/merge/main CI 已回填。

### 6. 偏差

- 无；本卡只修改 Draft 与文档证据。

### 7. 新增长期记忆

- 无；Draft 修正不构成 Accepted 长期事实。

### 8. Done 证据

- implementation PR：[#1077](https://github.com/snofin18/ai-assistant/pull/1077)，checks
  11/11 success。
- merge：`ecffd7aa6560710ee71e56230ff8f03071e9f305`。
- post-merge main CI：`49202244697` success。
- ADR-0120 仍为 **Draft**；本卡完成的是独立审查修正，不代表 ADR 已接受或 helper/COM
  已实现。
