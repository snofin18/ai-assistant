# TASK-426 Excel save-helper control/recovery journal contract conflict

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper contract integration audit

---

## write scope

- `tasks/TASK-426-excel-helper-control-recovery-contract.md`
- `docs/audits/excel-save-helper-control-recovery-contract-2026-12-01.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`
- `docs/automations/2026-11-30-round-3.md`
- `docs/automations/2026-11-30-report.md`

## 目标

审计 TASK-424 的 control phase journal 与 TASK-425 的 recovery journal parser 是否构成
同一份 ADR-0113 契约，并在发现字段/相位身份冲突时停止产品代码实现、留下可裁决的
DRIFT 与最小修复选项。

## In scope

- 逐字段比较 ADR-0113、Accepted workflow spec、TASK-424 control journal 与 TASK-425
  recovery parser。
- 核对 six-phase 状态机的相位含义与 journal 发布时机。
- 记录 `DRIFT-426-1`：当前 control journal 不含 `excel_identity` / `workbook_path`，
  而 recovery parser exact-field 要求两者，且 `starting/open` 阶段尚无 Excel identity。
- 评估至少三种修复方向及取舍，给出推荐但不在本卡修改 Accepted ADR/spec。
- 明确本卡只完成冲突审计，不把 TASK-424/425 的 test-only 证据提升为 production control loop。

## Out of scope

- 不修改 `crates/**`、`assistant-ipc`、protocol schema、ErrorCode、公共 API 或依赖。
- 不修改 ADR-0113 或 `docs/spec/excel-t22-production-save-workflow.md`；如需改契约，
  必须另开 ADR/spec 裁决卡。
- 不接入 production Host/helper control loop，不启动 helper/Excel/COM/GUI。
- 不实现 save/open/rollback、ToolBus、`tools.json`、rollback recipe 或 assembly。

## 必须遵守

1. 以 Accepted ADR/spec 为裁决源；发现 source 与 spec 矛盾时停码并记录 DRIFT。
2. 不通过放宽 exact-field、删字段或把缺失 identity 当默认值来让解析器“兼容”。
3. `starting/open` 阶段是否允许 Excel identity 缺失属于契约决策，不得由实现猜测。
4. 所有结论必须引用可复查的源码字段、状态转换或 spec 字段。

## 验收

```powershell
(Select-String -LiteralPath 'crates/platform/windows/src/excel_save_helper_control_journal.rs' -Pattern '"excel_identity"').Count
(Select-String -LiteralPath 'crates/platform/windows/src/excel_save_helper_control_journal.rs' -Pattern '"workbook_path"').Count
(Select-String -LiteralPath 'crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs' -Pattern '"excel_identity"').Count
(Select-String -LiteralPath 'crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs' -Pattern '"workbook_path"').Count
cargo fmt --all --check
cargo test --workspace
cargo run -p xtask -- hygiene
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- check-ledger
cargo run -p xtask -- memory-counts
cargo run -p xtask -- adr-index
cargo deny check
git diff --check
```

期望：前两项为 `0`，后两项大于 `0`；审计文件明确记录 exact-field 不兼容与相位身份缺口；
所有门禁通过；PR checks 至少 11、pending=0、failed=0、`MERGEABLE`、`CLEAN`。

## DoD

- [ ] 四个字段计数与 source/spec 引用可复核。
- [ ] 冲突矩阵覆盖 `helper_identity`、`excel_identity`、`workbook_path`、phase 与 deadline。
- [ ] 至少评估三种修复方向，并说明为何本卡不直接改 spec/parser。
- [ ] `DRIFT-426-1` 写入审计文件与 LEDGER，后续卡可据此派单。
- [ ] 产品代码、公共 API/schema/依赖与 production surface 零变化。
- [x] PR/CI/merge/main CI 证据完成。

<!-- ══ 分界线：以上是卡片正文，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上任何正文行 = 漂移触发器 ⑤；
     状态行仅按 ADR-0083 与产生该状态的提交同批更新。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-426 Excel helper control/recovery journal 契约冲突审计
【目标】确认 control journal 与 recovery parser 是否使用同一 exact-field/phase 契约
【write scope】仅本卡、审计、Stage 2、PLAN、README、LEDGER、round 3、run-day report
【铁律】契约先行；spec/ADR 冲突停码；无静默失败；身份 fail-closed；不扩大公共 surface
【禁止】不改代码/API/schema/依赖；不启动 helper/Excel/COM/GUI；不开放 production surface
【验收】字段计数 + workspace/xtask/deny + diff check + PR CI
【依赖】ADR-0113 Accepted；TASK-422/423/424/425 Done
【疑问】starting/open 阶段身份缺失是否允许，交给后续 ADR/spec 裁决
```

### 2. 实际改动文件

- `tasks/TASK-426-excel-helper-control-recovery-contract.md`
- `docs/audits/excel-save-helper-control-recovery-contract-2026-12-01.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`
- `docs/automations/2026-11-30-round-3.md`
- `docs/automations/2026-11-30-report.md`

产品代码、ADR/spec、公共 API/schema、ErrorCode、依赖与 production surface 均未修改。

### 3. 验收输出摘要

- 字段计数：control journal `excel_identity=0`、`workbook_path=0`；recovery parser
  两项均 `=3`。
- `cargo fmt --all --check`：PASSED。
- `cargo test --workspace`：PASSED，workspace tests 与 doctests 全绿。
- `cargo clippy --all-targets -- -D warnings`：PASSED；仅保留既有
  `clippy::assert_is_empty` unknown-lint warning。
- Linux / macOS target clippy（`assistant-platform-windows`）：PASSED。
- `cargo test -p assistant-core arch::`：PASSED，10 passed。
- `cargo run -p xtask -- verify-schemas`：7 schemas，0 error，PASSED。
- `codegen --check`：0 drift / 0 error，PASSED。
- `check-migrations`：5 files / 5 registry entries，PASSED。
- `check-comments`：scanned 552，0 error / 78 warning，PASSED。
- `check-ledger`：0 error / 0 warning，PASSED。
- `hygiene`：scanned 552，0 error / 264 warning，PASSED。
- `memory-counts`：scanned 10，0 error / 1 warning，PASSED。
- `adr-index`：scanned 102，0 error / 0 warning，PASSED。
- `docscan`：scanned 773，0 error / 183 warning，PASSED。
- `card-check`：scanned 329，0 error / 450 warning，PASSED。
- `refscan`：scanned 1371，0 error / 0 warning，PASSED。
- `replay --suite core`：2 steps / 5 changes / 0 mismatch，PASSED。
- `cargo deny check`：advisories / bans / licenses / sources 全绿。
- `cargo llvm-cov --workspace --fail-under-lines 75`：PASSED，77.89%。
- desktop-ui `pnpm lint` / `typecheck` / `test`：PASSED，Node 90 passed，
  Vitest 5 passed。
- `git diff --check`：PASSED。
- PR #923 checks 11/11 success；merge `c9d7fa14fd4ef58f76a2e7b797f5bf1bdc2d6e63`；
  post-merge main CI `46518750687` 最终 success。main CI attempt 1 的 Windows 两条既有
  process-watchdog 用例未产生 descendant，failed-job rerun 后 success；macOS 两次因
  runner acquisition `runner_id=0` 取消，最终 rerun success。

### 4. DoD 逐条核对

- [x] 四个字段计数与 source/spec 引用可复核。
- [x] 冲突矩阵覆盖 `helper_identity`、`excel_identity`、`workbook_path`、phase 与 deadline。
- [x] 至少评估三种修复方向，并说明为何本卡不直接改 spec/parser。
- [x] `DRIFT-426-1` 写入审计文件与 LEDGER，后续卡可据此派单。
- [x] 产品代码、公共 API/schema/依赖与 production surface 零变化。
- [ ] PR/CI/merge/main CI 证据完成。

### 5. 偏差

无产品代码偏差。本轮选择创建 TASK-426 并停在契约审计，而不是把 TASK-424 的 journal
直接接到 TASK-425 parser；直接接线会要求实现层自行决定空 Excel identity 语义。

### 6. 更合理做法

先由 Accepted ADR/spec 冻结 phase-specific exact fields，再把 control journal、recovery
parser、Host supervisor 和真实 binary control loop 作为一张连续实现卡接入。

### 7. 遗留问题

`DRIFT-426-1` 仍未裁决。production control loop、真实 Host/helper crash acceptance、
COM save、ToolBus、`tools.json`、rollback 与 assembly 保持关闭。

### 8. 新增长期记忆

本卡把 `DRIFT-426-1` 留在审计与 LEDGER；未改 `docs/memory/*`，避免在本卡 write scope
之外追加长期记忆。最终 rollout audit：`bash=32`、`cmd=0`、`missing=0`
（依次更正 interim `14` / `16` / `17` / `19` / `20` / `21` / `22` / `24` / `25` / `26` / `27` / `28` / `29` / `31`）。

### 9. 给审阅者的关注点

- 核对 TASK-424 journal 与 TASK-425 parser 的 exact-field 差异是否被准确记录。
- 核对 `starting/open` 无 Excel identity 的相位语义是否确实需要 ADR/spec 裁决。
- 核对本 PR 没有任何产品代码、公共接口、协议 schema、依赖或 production surface 变更。
