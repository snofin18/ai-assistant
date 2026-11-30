# TASK-421 Excel T2.2 production save helper contract

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / contract proposal

---

## write scope

- `tasks/TASK-421-excel-production-save-helper-contract.md`
- `docs/adr/0113-excel-t22-production-save-helper.md`
- `docs/spec/excel-t22-production-save-workflow.md`
- `docs/adr/README.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

把 TASK-420 推荐的独立 helper process 方案落成 Proposed ADR 与 Draft spec，
明确 Host 崩溃恢复、IPC 认证、Excel ownership、保存/回滚状态机和 production gate。

本卡只提出契约，不把 helper process 或 production Tool surface 说成已实现。

## In scope

- 新建 ADR-0113 Proposed 文件，选择 helper process 作为 production save 的长期边界。
- 新建 T2.2 production save helper workflow Draft spec。
- 回填 ADR 编号登记表和下一可用编号。
- 记录实现前门禁、拒绝方案、身份链和崩溃恢复顺序。
- 同步 `PLAN.md`、`README.md`、`LEDGER.md`。

## Out of scope

- 不实现 helper process、IPC handler、Excel COM 保存、rollback、assembly 或 ToolBus。
- 不填写 `tools.json`，不注册模型可见 `excel.*` Tool。
- 不修改产品代码、公共 API、schema、ErrorCode、依赖或现有 ADR 正文。
- 不启动真实 Excel/COM/GUI，不执行用户工作簿保存或恢复。

## 必须遵守

1. ADR 状态保持 `Proposed`，spec 状态保持 `Draft`，未批准前 fail-closed。
2. helper 必须拥有并可验证 Excel 与自身的完整进程身份，不得只靠裸 PID。
3. IPC 必须本地、认证、有界，不允许通用 COM / shell / macro / raw dispatch。
4. Host 崩溃恢复必须先验证 journal 与身份，再决定终止或交给人工。
5. 只有 helper contract test 与人类在场崩溃验收全部通过后，才允许另开 production assembly 卡。

## 验收

```powershell
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- check-ledger
cargo run -p xtask -- hygiene
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
git diff --check
```

预期：ADR/spec 明确 helper 边界和 NO-GO 门禁；登记表编号连续。

## DoD

- [x] ADR-0113 文件为 Proposed，且不改写既有 ADR 正文。
- [x] Draft spec 定义 helper 进程、IPC、identity、journal、save/rollback 和 crash recovery。
- [x] ADR 登记表回填 0113，并更新下一个可用编号。
- [x] 明确 production `tools.json` / ToolBus / assembly / rollback 仍未开放。
- [x] 文档门禁、PR/CI/merge/main CI 证据完成。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-421 Excel T2.2 production save helper contract
【目标】将 helper process 方案落成 Proposed ADR 与 Draft spec
【write scope】仅本卡、ADR-0113、Draft spec、ADR 登记表、PLAN/README/LEDGER
【铁律】contract-first；身份完整才可终止；未批准 fail-closed；不伪造实现
【禁止】不实现 helper/IPC/COM/ToolBus/tools.json/assembly/rollback；不启动真实应用
【验收】adr-index + memory-counts + check-ledger + hygiene/docscan/card-check + diff check
【依赖】TASK-420 Done；ADR-0108/0110/0111；TASK-407/409/415/418/419
【疑问】无；Proposed/Draft 保持待批准状态
```

### 2. 实际修改

- 新增 ADR-0113 Proposed 与 Draft spec，定义 helper process、IPC、identity、journal、
  save/rollback、Host crash recovery 和 production gate。
- 回填 ADR 登记表并把下一个可用编号更新为 0114。

### 3. 验收记录

- `cargo run -p xtask -- adr-index`：PASSED，102 files，0 error。
- `cargo run -p xtask -- memory-counts`：PASSED，0 error。
- `cargo run -p xtask -- check-ledger`：PASSED，0 error。
- `cargo run -p xtask -- hygiene`：PASSED，0 error。
- `cargo run -p xtask -- docscan`：PASSED，0 error。
- `cargo run -p xtask -- card-check`：PASSED，0 error。
- `git diff --check`：PASSED，无 whitespace error。

### 4. DoD 核对

- ADR-0113 保持 Proposed，既有 ADR 正文未改写。
- Draft spec 已定义 helper、IPC、完整 identity、bounded journal、save/rollback 与崩溃恢复。
- ADR 登记表已回填 0113，下一可用编号为 0114。
- production `tools.json` / ToolBus / assembly / rollback 明确保持未开放。
- PR、CI、merge 与 post-merge main CI 证据已回填。

### 5. 偏差

无契约冲突。独立 review P2 指出阶段计划缺少 TASK-421 完成标记；已按 AGENTS §11.1/§11.3
同步 `plans/stage-2-excel.md` 的当前进度句与批次表行。

### 6. 新增长期记忆

无。

### 7. 遗留问题与下一步

- ADR-0113 仍需人类批准并转为 Accepted；Draft spec 随之转 Accepted。
- 在批准前不实现 helper process、production save caller 或 Tool 注册。

### 8. 外部证据

- PR #900：21 success + 1 skipped，最终 CLEAN。
- merge commit：`f843486c9f6d263abea83175d35f5ec3c2b6cc7e`。
- post-merge main CI：`46338736861` success。
- 独立 review：首轮 P2（阶段计划缺 TASK-421），修复后 no P0-P2。

### 9. 给审阅者的关注点

- 核对 Proposed ADR 没有被当作已批准 production 契约。
- 核对 helper 身份、IPC 认证和 Host 崩溃恢复顺序不可被绕过。
- 核对 spec 的 NO-GO 门禁与 TASK-420 审计一致。
