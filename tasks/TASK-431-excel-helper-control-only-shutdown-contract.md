# TASK-431 Excel helper control-only shutdown contract

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper IPC contract reconciliation

---

## write scope

- `tasks/TASK-431-excel-helper-control-only-shutdown-contract.md`
- `docs/audits/excel-helper-control-only-shutdown-2026-12-03.md`
- `docs/adr/0116-excel-helper-control-only-shutdown.md`
- `docs/adr/README.md`
- `docs/memory/decisions.md`
- `MEMORY.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

收口 ADR-0115 D7 的真实 helper 烟测序列
`start_session -> heartbeat -> shutdown` 与 ADR-0114 D3「`terminal` 必须具有完整
Excel identity」之间的冲突；本卡只提交 Proposed ADR，不实现控制环或绕过 journal。

## In scope

- 源码级复现当前 `ControlSession` / `ContractMachine` 的 phase transition：
  `shutdown` 只允许从 `closing` 进入 `terminal`。
- 对照 ADR-0115 D7、ADR-0114 D3、workflow spec 与现有 test-only 实现，记录
  `DRIFT-431-1`。
- 新增 ADR-0116 Proposed，冻结 control-only clean shutdown 的语义、允许条件、
  `open_writable_attempted` latch、post-exit journal 清理、失败关闭和实现门禁。
- 明确 control-only clean shutdown 不得伪造 Excel identity、不得发布非法
  `terminal`、不得 kill 任何 Excel；异常退出仍保留 early journal 并要求 recovery。
- 更新 ADR 登记表、decisions、MEMORY 派生规模与 Stage 2/PLAN/README/LEDGER。

## Out of scope

- 不修改 `crates/**`、assistant-ipc、helper binary、control state machine 或 journal。
- 不修改 workflow spec；ADR-0116 Accepted 后才能同步 spec 和实施代码。
- 不启动 helper、Excel、COM 或 GUI。
- 不新增依赖、ErrorCode、公共 API/schema、ToolBus、`tools.json`、rollback 或 assembly。
- 不把 control-only smoke 冒充 production save 或 Host crash recovery。

## 必须遵守

1. 不得放宽 ADR-0114 的 `terminal` identity 要求来让烟测通过。
2. 不得用空对象、默认 PID 或占位 Excel identity 伪造完整对象。
3. control-only shutdown 只能在 helper 从未进入 owned Excel 生命周期时使用。
4. helper 不自行删除 journal；supervisor 只有 clean response + helper exited +
   null identity 后才允许清理，部分删除失败进入 Incident。
5. Proposed ADR 必须给出至少两个替代方案及拒绝理由。

## 验收

```powershell
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
cargo run -p xtask -- check-ledger
git diff --check
```

预期：冲突证据与 Proposed ADR 一致，治理门禁通过，产品代码与公共契约零改动。

## DoD

- [ ] `start_session -> heartbeat -> shutdown` 冲突有源码级复现和精确行号。
- [ ] ADR-0116 Proposed 冻结 control-only clean shutdown 的 allowed/denied 条件。
- [ ] 替代方案、拒绝理由、实现门禁和负向测试清单完整。
- [ ] 产品代码、spec、公共 API/schema/ErrorCode、依赖与 production surface 零改动。
- [ ] 治理门禁与 PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0113、ADR-0114、ADR-0115 Accepted。
- TASK-424、TASK-425、TASK-427、TASK-430 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-431 Excel helper control-only shutdown contract
【目标】收口 ADR-0115 smoke 序列与 ADR-0114 terminal identity 的冲突
【write scope】仅：本卡、审计、ADR-0116/registry、decisions/MEMORY、Stage 2、PLAN、README、LEDGER
【铁律】契约先行；不放宽身份断言；无静默失败；不伪造 journal/identity
【禁止】不改 crates/spec/API/schema/ErrorCode/依赖；不启动 helper/Excel/COM/GUI
【验收】adr-index、memory-counts、docscan、card-check、check-ledger、diff check
【依赖】ADR-0113/0114/0115 Accepted；TASK-424/425/427/430 Done
【疑问】无；默认只提交 Proposed ADR，等待人类裁决
```

### 2. 实际修改

- 新增 `docs/audits/excel-helper-control-only-shutdown-2026-12-03.md`：
  复现 ADR-0115 D7 三步烟测与 ADR-0114 terminal identity 要求之间的冲突，并引用
  control/contract state machine 的当前行号。
- 新增 ADR-0116 Proposed：
  control-only clean shutdown 只允许 `open + excel_identity=null + never
  open_writable`；`open_writable_attempted` 在任何校验/副作用前 latch；
  helper 不发布 terminal、不删除 journal，只返回 `control_closed` 后退出；
  supervisor 在 clean response + helper exited 后才清理，部分删除失败为 Incident。
- 更新 ADR 登记表、decisions、MEMORY 派生规模、Stage 2、PLAN、README 与 LEDGER。
- 未修改 `crates/**`、workflow spec、公共 API/schema/ErrorCode、依赖、ToolBus、
  `tools.json`、rollback、assembly 或 production surface。

### 3. 验收记录

- `cargo run -p xtask -- adr-index`：PASSED，105 files，0E/0W。
- `cargo run -p xtask -- memory-counts`：PASSED，0E/1W（既有 paint archive）。
- `cargo run -p xtask -- docscan`：PASSED，0E/183W。
- `cargo run -p xtask -- card-check`：PASSED，334 files，0E/495W。
- `cargo run -p xtask -- hygiene`：PASSED，556 files，0E/272W。
- `cargo run -p xtask -- check-comments`：PASSED，556 files，0E/80W。
- `cargo run -p xtask -- check-ledger`：PASSED，0E/0W。
- `git diff --check`：PASSED。
- 独立 review 首轮发现 2 P1 + 1 P2：helper-side 删除存在 crash 窗口、
  `open_writable` 失败尝试无法由瞬时 phase 判定、多文件删除非原子。ADR-0116 已改为
  attempt latch + `control_closed` + post-exit supervisor cleanup，部分删除只报
  Incident；同步修正 ADR registry/README/LEDGER 后复审 **no P0-P2**。
- 本卡 docs-only，产品代码与公共契约零 diff。

### 4. DoD 核对

- [x] `start_session -> heartbeat -> shutdown` 冲突有源码级复现和精确行号。
- [x] ADR-0116 Proposed 冻结 control-only clean shutdown 的 allowed/denied 条件。
- [x] 替代方案、拒绝理由、实现门禁和负向测试清单完整。
- [x] 产品代码、spec、公共 API/schema/ErrorCode、依赖与 production surface 零改动。
- [x] PR/CI/merge/main CI 证据完成。

### 5. 偏差

- `DRIFT-431-1`：Accepted ADR-0115 D7 的 helper 三步烟测与 Accepted ADR-0114 D3
  的 terminal identity 要求不能同时由当前状态机满足。已停止编码，提交 ADR-0116
  Proposed 等待人类裁决；ADR-0116 Accepted 前不实现 binary control loop。
- 独立 review 发现 helper-side early-journal 删除存在 crash 窗口、
  `open_writable` 失败尝试无法由瞬时 phase 判定，以及多文件删除非原子。ADR-0116
  已改为 attempt latch + `control_closed` + post-exit supervisor cleanup，
  部分删除只报 Incident；复审 no P0-P2。
- 首次修订 decisions 条目时在 guard release 后写入，发现后重新取锁、在持锁状态
  追加不可重置 latch 说明并 release；流程偏差在此记录。
- `DRIFT-431-2`：PR #956 的 `cargo deny` 曾检出 yanked
  `pin-project-lite 0.2.17`（经 `futures-util` / `tokio` / `rmcp` 进入）。
  docs-only 卡未修改锁文件；TASK-432 已将锁版本升级到 `0.2.19`，PR #957
  checks 11/11、merge `78be653`、main CI `47018724257` success，阻塞解除，
  TASK-431 PR 现可重新过门禁。

### 6. 新增长期记忆

- `docs/memory/decisions.md` 记录 ADR-0116 Proposed 与
  `open/null identity/control-only clean shutdown` 边界。

### 7. 遗留问题与下一步

- 等待人类批准 ADR-0116。
- Accepted 后实施真实 helper binary `start_session -> heartbeat -> shutdown`、
  early journal 清理和 crash-before-clean-shutdown 负向测试。
- Host supervisor 接线和 production save 继续在后。

### 8. 外部证据

- implementation PR #956：checks 11/11 success（blocked dependency 修复后重跑）。
- merge：`1218a2a90d5fe3b3f7c2c9339f9a0578b037df84`。
- post-merge main CI `47028164722` success。
- dependency unblock：TASK-432 PR #957 merge `78be653` / main CI `47018724257`
  success。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- 核对 control-only clean shutdown 是否严格限制在 `open + null identity +
  open_writable_attempted=false`。
- 核对 helper 是否完全不删 journal，cleanup 是否只在 response + exit 后发生，
  且不影响 recovery 的 null identity 安全规则。
- 核对 Proposed ADR 没有以放宽 terminal 或伪造 identity 的方式绕过冲突。
