# TASK-446 Excel helper-owned open identity contract

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / governance ADR draft

---

## write scope

- `tasks/TASK-446-excel-helper-owned-open-identity-contract.md`
- `docs/adr/0118-excel-helper-owned-open-identity.draft.md`
- `docs/adr/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

以 Draft ADR-0118 解决 `DRIFT-444-1`：`open_writable` 的 Excel identity 必须由
helper 自己创建并捕获，Host 请求只能携带 workbook path，helper 只有在持久化完整
`writing` journal 后才返回 identity；ADR 接受前不改变现有 Accepted 契约。

## In scope

- 新增 Draft ADR-0118，比较 Host 注入 identity、helper-owned identity 与手工 identity。
- 明确 `open_writable` 请求、响应、identity 捕获、journal 发布和失败清理顺序。
- 把 ADR-0118 登记到 ADR registry，并推进下一个可用编号。
- 同步 Stage 2、PLAN、README 与 LEDGER 的 Review 状态。

## Out of scope

- 不把 ADR-0118 标为 Accepted。
- 不修改 ADR-0113 / ADR-0114 / ADR-0115 / ADR-0116 / ADR-0117 的现有语义。
- 不修改 Accepted workflow spec、control payload、helper binary 或 recovery provider。
- 不启动 helper、Excel、COM 或 GUI；不开放 production Tool surface。

## 必须遵守

1. Draft 只描述待人工接受的变更，不能提前产生实现效力。
2. Host 不得创建 Excel 后把 identity 交给 helper 冒充 ownership。
3. 手工构造 identity 不得进入 production 或任何真实 crash acceptance。
4. `writing` journal 必须先持久化完整 identity，helper 才能返回 writable-open 成功。
5. Host 代建、路径复用、PID-only 和 scan-before/after 推断均不得成为 ownership 判据。
6. ADR 接受前 TASK-444 保持 Blocked。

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

预期：ADR-0118 仅以 Draft 登记，下一可用编号为 0119；TASK-444 与 `PL-121` 保持
Blocked/Open，直到人类接受 ADR。

## DoD

- [ ] Draft ADR-0118 明确 helper-owned Excel identity 的请求、响应和 journal 顺序。
- [ ] 至少比较三种方案，并明确拒绝 Host 代建与手工 identity。
- [ ] ADR registry 与下一个可用编号一致。
- [ ] TASK-444 / `PL-121` 在 ADR 接受前保持未完成。
- [x] 全部治理门禁、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0113、ADR-0114、ADR-0115、ADR-0116、ADR-0117 Accepted。
- TASK-444 Blocked；`DRIFT-444-1` / `PL-121` Open。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-446 Excel helper-owned open identity contract
【目标】用 Draft ADR-0118 解决 Host-supplied 与 helper-owned Excel identity 冲突
【write scope】仅：本卡、ADR-0118/registry、Stage 2、PLAN、README、LEDGER
【铁律】契约先行；Draft 不生效；helper identity 自捕获；不得伪造 acceptance
【禁止】不改 Accepted ADR/spec/产品代码；不启动 Excel/COM/GUI；不开放 production surface
【验收】ADR/card/doc/ref/hygiene/memory/ledger/diff gates
【依赖】ADR-0113..0117 Accepted；TASK-444 Blocked；DRIFT-444-1 / PL-121 Open
【疑问】无；接受与否留给人类对 ADR-0118 的明确裁决
```

### 2. 实际修改

- 新增 Draft ADR-0118，提议 `open_writable` 只接收 workbook path，由 helper 自己
  创建/打开 Excel、捕获完整 identity、持久化 `writing` 后再返回成功响应。
- 在 ADR registry 登记 Draft 0118，并把下一个可用编号推进为 0119。
- 同步 Stage 2、PLAN、README 与 LEDGER 的 Review 状态。

### 3. 验收记录

- `adr-index`：107 files，0E/0W，PASSED。
- `card-check`：349 files，0E/621W，PASSED。
- `docscan`：819 files，0E/183W，PASSED。
- `refscan`：1428 files，0E/0W，PASSED。
- `hygiene`：563 files，0E/286W，PASSED。
- `memory-counts`：10 files，0E/1W（既有 paint archive 警告），PASSED。
- `check-ledger`：0E/0W，PASSED；`git diff --check` clean。
- PR #1004 checks 11/11 success；post-merge main CI `48003934054` success。

### 4. DoD 核对

- [x] Draft ADR-0118 明确 helper-owned Excel identity 的请求、响应和 journal 顺序。
- [x] 至少比较三种方案，并明确拒绝 Host 代建与手工 identity。
- [x] ADR registry 与下一个可用编号一致。
- [x] TASK-444 / `PL-121` 在 ADR 接受前保持未完成。
- [ ] 全部治理门禁、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 无；本轮为 docs-only，ADR 仍为 Draft。

### 6. 新增长期记忆

- 无；ADR 接受前不写成长效决策事实。

### 7. 遗留问题与下一步

- 人类审查并接受/修改/否决 ADR-0118。
- 接受后更新 workflow spec，再实现 helper-owned Excel open 和 identity response。

### 8. 外部证据

- 当前 branch：`codex/task-446-helper-owned-open-identity`。
- implementation PR：[#1004](https://github.com/snofin18/ai-assistant/pull/1004)，
  checks 11/11 success。
- merge：`6d644d4007b7419369e7a455be9dca84ceea1ab2`。
- post-merge main CI：`48003934054` success。
- ADR-0118 仍为 **Draft**；本卡完成的是“写出可裁决方案”，不是接受方案。

### 9. 给审阅者的关注点

- `open_writable` 请求是否应完全移除 Host-supplied `excel_identity`。
- helper 是否必须在返回成功前持久化完整 `writing` journal。
- Host 代建、PID-only、scan 差集或手工 identity 是否全部保持禁用。

### 10. 后续裁决记录（2026-12-08）

- 人类明确批准 ADR-0118。
- TASK-447 已将 ADR 文件从 `.draft.md` 更名为正式 `.md`，registry 状态改为
  **Accepted**，并同步 workflow spec 与 decisions。
- 本卡是 Draft 起草交付，ADR 的实际接受由 TASK-447 承接；TASK-444 仍保持 Blocked。
