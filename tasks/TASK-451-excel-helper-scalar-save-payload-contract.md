# TASK-451 Excel helper scalar-save payload contract

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / governance ADR draft

---

## write scope

- `tasks/TASK-451-excel-helper-scalar-save-payload-contract.md`
- `docs/adr/0120-excel-helper-scalar-save-payload.draft.md`
- `docs/adr/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

为 `execute_scalar_save` 冻结一份 closed JSON payload 与结构化 save receipt 契约，明确
selector、scalar、边界、identity 校验、shadow/fingerprint 和失败投影，避免在 Accepted
workflow spec 之下直接猜测 production COM 输入形状。

## In scope

- 新增 Draft ADR-0120，提出精确的 `execute_scalar_save` 请求与成功/失败响应字段。
- 明确 A1 与 named-range selector、scalar 值域、4096 cells / 256 KiB 上限。
- 明确 receipt 只能来自真实保存、shadow 与 readback，不得把候选状态伪装成成功。
- 更新 ADR registry 的下一可用编号，并在 Stage 2、PLAN、README、LEDGER 记录 Review。

## Out of scope

- 不把 ADR-0120 转为 Accepted，不修改 Accepted workflow spec。
- 不修改 helper binary、control payload、COM runner、production assembly、`tools.json`、
  ToolBus、rollback recipe 或公共 API/schema/ErrorCode/依赖。
- 不启动 Excel、不读写真实工作簿、不执行 GUI 验收或 production gate。

## 必须遵守

1. ADR Draft 只定义候选契约，Accepted 前不得实现为生产行为。
2. `execute_scalar_save` 不接受 Host-supplied Excel identity、COM handle 或任意 member。
3. selector 必须是 closed A1 或 named-range；scalar 只能是 blank/boolean/number/text。
4. range 最多 4096 cells，payload 最多 256 KiB，text 不得伪装公式或包含 NUL。
5. receipt、fingerprint、file digest、shadow digest 与 readback 必须可区分“保存成功”和
   “仅完成了写入准备”。
6. 本卡失败时保留可合并的 docs WIP，不把 Draft 写成 Accepted。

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

预期：ADR-0120 以 Draft 登记，registry 下一可用编号同步；没有产品代码、Excel/COM 或
production surface 改动。

## DoD

- [ ] Draft ADR-0120 给出唯一 payload shape 与 receipt shape。
- [ ] A1/named-range、scalar、cell/payload 边界和错误投影明确。
- [ ] ADR registry 与下一可用编号一致。
- [ ] 全部文档门禁通过。
- [ ] PR/CI/merge/main CI 证据完整。

## 依赖

- ADR-0113、ADR-0114、ADR-0115、ADR-0116、ADR-0117、ADR-0118 Accepted。
- TASK-444、TASK-450 Done；production Excel surface 仍关闭。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-451 Excel helper scalar-save payload contract
【目标】冻结 execute_scalar_save 的 exact payload、receipt 与失败边界
【write scope】仅：本卡、ADR-0120 Draft、ADR registry、Stage 2、PLAN、README、LEDGER
【铁律】契约先行；不伪造 receipt；helper-owned identity；边界 fail-closed
【禁止】不转 Accepted；不改 spec/helper/COM/ToolBus/tools.json/rollback/assembly/GUI
【验收】ADR/card/doc/ref/hygiene/memory/ledger/diff gates
【依赖】ADR-0113..0118 Accepted；TASK-444/TASK-450 Done
【疑问】无；Draft ADR 等待人类裁决后再进入实现卡
```

### 2. 实施摘要

- 新增 Draft ADR-0120，提出 closed `execute_scalar_save` payload 与 receipt schema。
- 将 payload 绑定到 existing `ExcelRangeSelector` / `ExcelScalarValue` 语义，不新增任意
  COM member、数组 cells、formula scalar 或 Host-supplied identity。
- receipt 明确 pre/post fingerprint、pre/post file digest、shadow digest、range readback
  digest、cell count 与 saved phase，禁止把写入准备当成保存成功。
- 更新 ADR registry 的下一可用编号为 0121，并同步本阶段的 Review 记录。

### 3. 验收输出

- `adr-index`：109 files，0E/0W，PASSED。
- `card-check`：354 files，0E/666W，PASSED。
- `docscan`：840 files，0E/183W，PASSED。
- `refscan`：1450 files，0E/0W，PASSED。
- `hygiene`：564 files，0E/291W，PASSED。
- `memory-counts`：10 files，0E/1W（`docs/memory/apps/paint.md` 既有 archive-threshold warning），PASSED。
- `check-ledger`：0E/0W，PASSED；PLAN/LEDGER date 均为 2026-12-14。
- `git diff --check`：clean。

### 4. DoD 核对

- [x] Draft ADR-0120 定义 payload/receipt shape。
- [x] selector、scalar、cell/payload 边界与错误投影已定义。
- [x] ADR registry 下一可用编号已核验为 0121。
- [x] 全部文档门禁通过。
- [x] PR/CI/merge/main CI 证据已回填。

### 5. 偏差

- 无；本卡为 docs-only Draft，尚未进入实现。

### 6. 遗留问题与下一步

- 人类审阅并接受 ADR-0120 后，另卡实现 helper control payload、真实 COM save port、
  shadow/readback 与 production crash evidence。

### 7. 新增长期记忆

- 无；Draft 不是生效契约。

### 8. 给审阅者的关注点

- receipt 是否足以证明“保存成功”，同时不给模型返回未受限的单元格内容。
- A1 与 named-range selector 是否应与现有 private runner 类型一一映射。
- shadow/journal 是否应共享 helper 的显式 root，而不是接受 Host 路径。

### 9. Done 证据

- implementation PR：[#1075](https://github.com/snofin18/ai-assistant/pull/1075)，checks
  11/11 success，run `49187025531`。
- merge：`4f5194feabae83aa1300440f355db20a9274327f`。
- post-merge main CI：`49188555279` success。
- ADR-0120 保持 **Draft**；本卡完成的是契约提案与文档证据，不代表 ADR 已接受或
  production helper/COM 已实现。
