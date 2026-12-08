# TASK-447 ADR-0118 acceptance and workflow spec alignment

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / governance acceptance

---

## write scope

- `tasks/TASK-447-adr-0118-acceptance.md`
- `docs/adr/0118-excel-helper-owned-open-identity.md`
- `docs/adr/README.md`
- `docs/spec/excel-t22-production-save-workflow.md`
- `docs/memory/decisions.md`
- `MEMORY.md`
- `tasks/TASK-444-excel-host-helper-real-crash-acceptance.md`
- `tasks/TASK-446-excel-helper-owned-open-identity-contract.md`
- `docs/PARKING_LOT.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按人类 2026-12-08 的明确批准，把 ADR-0118 从 Draft 转为 Accepted，并同步 Excel
T2.2 workflow spec：`open_writable` 只携带 workbook path，由 helper 创建 Excel、
捕获完整 identity、先持久化 `writing` journal，再返回带 identity 的 accepted response。

## In scope

- ADR-0118 转 Accepted，移除非 Draft 文件名后缀。
- ADR registry 与 decisions 记录批准事实。
- 更新 workflow spec §4 与状态机，冻结 helper-owned identity 时序。
- 关闭 `PL-121`，并把 `DRIFT-444-1` 标记为已裁决。
- TASK-444 保持 Blocked，等待真实 helper 实现与人类在场验收。
- 同步 Stage 2、PLAN、README 与 LEDGER。

## Out of scope

- 不实现 helper-owned Excel create/open 或 identity response。
- 不修改 control payload、helper binary、COM runner 或 recovery provider。
- 不启动 helper、Excel、COM 或 GUI。
- 不开放 production `tools.json`、ToolBus Excel save、rollback 或 assembly。
- 不把 spec Accepted 冒充真实 Host/helper crash acceptance。

## 必须遵守

1. helper 是 Excel identity 的唯一捕获与持有者。
2. `open_writable` 请求不得接受 Host-supplied identity。
3. `writing` journal 必须先于成功 response 持久化。
4. identity capture、journal publish 或 response send 失败均不得返回成功。
5. TASK-444 在 helper 实现与真实验收完成前保持 Blocked。
6. 不新增 ErrorCode、依赖、公共 Tool schema 或生产注册。

## 验收

```powershell
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- refscan
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-ledger
git diff --check
```

预期：ADR-0118 Accepted、registry next-number 0119、spec 与 ADR 一致、`PL-121`
闭环、`DRIFT-444-1` Resolved；TASK-444 仍 Blocked，production surface 仍关闭。

## DoD

- [ ] ADR-0118 文件、registry、decisions 均为 Accepted。
- [ ] workflow spec 的 `open_writable` 请求/响应与 journal 顺序已同步。
- [ ] `PL-121` 闭环，TASK-444 / TASK-446 追加裁决记录。
- [ ] TASK-444 仍 Blocked，生产面未开放。
- [ ] 全部门禁、PR/CI/merge/main CI 证据完成。

## 依赖

- TASK-446 Done。
- ADR-0113、ADR-0114、ADR-0117 Accepted。
- 人类 2026-12-08 明确批准 ADR-0118。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-447 ADR-0118 acceptance and workflow spec alignment
【目标】批准 ADR-0118 并冻结 helper-owned open_writable identity 时序
【write scope】仅：本卡、ADR/registry/spec/decisions/MEMORY、TASK-444/446 追加记录、PARKING、Stage 2、PLAN、README、LEDGER
【铁律】契约先行；identity 只由 helper 捕获；writing 成功后才响应；不得提前实现
【禁止】不改 helper/control/COM/recovery 代码；不启动 Excel/COM；不开放 production surface
【验收】ADR/memory/card/doc/ref/hygiene/ledger/diff gates
【依赖】TASK-446 Done；ADR-0113/0114/0117 Accepted；人类批准 ADR-0118
【疑问】无
```

### 2. 实际修改

- ADR-0118 转 Accepted，文件从 `.draft.md` 更名为 `.md`。
- ADR registry 与 decisions 记录人类批准。
- workflow spec 移除 Host-supplied identity，改成 helper-owned create/open、identity
  capture、`writing` journal、accepted response 的固定顺序。
- `PL-121` 与 `DRIFT-444-1` 标记裁决赛结；TASK-444 保持 Blocked。

### 3. 验收记录

- `adr-index`：107 files，0E/0W，PASSED。
- `memory-counts`：10 files，0E/1W（既有 paint archive 警告），PASSED。
- `refscan`：1429 files，0E/0W，PASSED。
- `check-ledger`：0E/0W，PASSED。
- `card-check`：350 files，0E/630W，PASSED。
- `docscan`：820 files，0E/183W，PASSED。
- `hygiene`：563 files，0E/286W，PASSED。
- `git diff --check` clean。
- implementation PR #1006 checks 11/11 success。
- merge `14b9c4c686e55a778332a2be194a12b905ba6e70`。
- post-merge main CI run `48012403614` success。

### 4. DoD 核对

- [x] ADR-0118 文件、registry、decisions 均为 Accepted。
- [x] workflow spec 的 `open_writable` 请求/响应与 journal 顺序已同步。
- [x] `PL-121` 闭环，TASK-444 / TASK-446 追加裁决记录。
- [x] TASK-444 仍 Blocked，生产面未开放。
- [x] 全部门禁、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 严格 shell 审计快照：`bash=15 / cmd=0 / missing=0 / unknown=1`。其中包含
  文件读取、Git 查询和一次无效 shell alias；这些偏差不影响验收内容，也没有把
  未执行命令写成通过。

### 6. 新增长期记忆

- ADR-0118 Accepted 与 helper-owned open identity 契约写入 `docs/memory/decisions.md`。

### 7. 遗留问题与下一步

- 下一张实现卡：真实 helper 创建/打开 Excel、捕获 identity、发布 `writing` 后返回
  identity；随后恢复 TASK-444 的人类在场 crash acceptance。

### 8. 外部证据

- 当前 branch：`codex/task-447-adr-0118-acceptance`。
- implementation PR：#1006；checks 11/11 success。
- merge commit：`14b9c4c686e55a778332a2be194a12b905ba6e70`。
- post-merge main CI：`48012403614` success。
- Done evidence PR 在本次记录提交后创建；本行不递归记录自身证据 PR。

### 9. 给审阅者的关注点

- spec 是否仍允许任何 Host-supplied identity 旁路。
- `writing` journal 是否严格先于 accepted response。
- TASK-444 是否仍为 Blocked，production surface 是否仍关闭。
