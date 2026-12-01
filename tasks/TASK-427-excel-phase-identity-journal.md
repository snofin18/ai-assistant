# TASK-427 Excel save-helper phase-specific identity journal

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper journal contract

---

## write scope

- `tasks/TASK-427-excel-phase-identity-journal.md`
- `docs/adr/0114-excel-save-helper-phase-identity.md`
- `docs/adr/README.md`
- `docs/spec/excel-t22-production-save-workflow.md`
- `docs/memory/decisions.md`
- `MEMORY.md`
- `docs/audits/excel-save-helper-control-recovery-contract-2026-12-01.md`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload.rs`
- `crates/platform/windows/src/excel_save_helper_control_journal.rs`
- `crates/platform/windows/src/excel_save_helper_control_tests.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

以已接受的 phase-specific identity 契约解决 `DRIFT-426-1`，使单一 helper journal
family 能在 Excel 尚未创建时安全持久化，并在恢复时严格区分“尚无 Excel identity”
与“已有但不匹配的 Excel identity”。

## In scope

- 新增 Accepted ADR-0114，明确 `request_id`、`workbook_path`、`excel_identity`
  的 phase-specific 必填规则；ADR-0113 的其他边界保持不变。
- 更新 Accepted workflow spec 的 journal 字段、状态机、恢复动作与 8 文件上限口径。
- 保持单一 journal family；不引入第二套 control/recovery schema。
- `start_session` payload 固定携带本地绝对 `.xlsx` 路径；`open_writable` payload
  固定携带同一路径与完整 Excel identity。
- control journal 全阶段写 `request_id` 与 `workbook_path`；`starting/open` 写
  `excel_identity=null`，`writing/saved/closing/terminal` 必须写完整对象。
- recovery parser 对 `null` Excel identity 仅接受 `starting/open`，其他 phase
  缺 identity、未知字段、重复键、路径漂移或 deadline 过期均 fail-closed。
- recovery 决策在 Excel identity 为 `null` 时绝不执行 Excel kill：helper 仍匹配则
  `WaitForHelper`，helper 缺失/身份不匹配/拒绝访问则 `Incident`。
- 更新专项测试、Windows crate README 与 `DRIFT-426-1` 审计结论。

## Out of scope

- 不改 `assistant-ipc`、`assistant-platform-api`、protocol schema、ErrorCode、
  `tools.json`、ToolBus、rollback recipe 或 assembly。
- 不接 production Host/helper control loop，不启动真实 helper/Excel/COM/GUI。
- 不实现 open/save/rollback/readback，不把 test-only journal 冒充 production recovery。
- 不新增第三方依赖、`#[allow]`、`unsafe` 或公共字段。

## 必须遵守

1. `excel_identity=null` 只表示 Excel 尚不可验证，不得解释为“没有 owned Excel”。
2. 无 Excel identity 时 recovery 不得 kill；helper 仍活只能等待，helper 消失必须
   incident。
3. `workbook_path` 必须是本地绝对 `.xlsx` 路径，并在 start/open 之间保持一致。
4. journal 字段始终封闭、有界、exact；不得用默认值或放宽 parser 隐藏缺字段。
5. 8 文件上限继续按 session 计数，单一 journal family，不新增第二限额。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_control
cargo test -p assistant-platform-windows excel_save_helper_supervisor
cargo test -p assistant-platform-windows --lib
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- check-comments
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-ledger
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
cargo deny check
git diff --check
```

## DoD

- [ ] ADR-0114 Accepted 与 spec 已明确 phase-specific identity matrix。
- [ ] control journal 与 recovery parser 使用同一 exact-field schema。
- [ ] `starting/open` null identity 与其余 phase required identity 均有正负测试。
- [ ] identity 缺失时 recovery 永不 kill，helper live/missing/denied 分支覆盖。
- [ ] `DRIFT-426-1` 标记 Resolved，production surface 仍关闭。
- [ ] PR/CI/merge/main CI 证据完成。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-427 Excel save-helper phase-specific identity journal
【目标】用单一 phase-specific exact schema 解决 DRIFT-426-1，并闭环 identity 缺失时的安全恢复
【write scope】仅：本卡、ADR/spec/decisions/MEMORY、control/recovery 私有模块与测试、Windows README、Stage 2、PLAN、README、LEDGER
【铁律】无静默失败；不可信输入先校验；identity 不完整不得 kill；不得扩 production Tool surface
【禁止】不改公共 API/schema/依赖；不接 production control loop；不启动 helper/Excel/COM/GUI
【验收】control/supervisor 专项 + platform lib + workspace/doctest + fmt/clippy + ADR/memory/治理门禁 + deny
【依赖】ADR-0113 Accepted；TASK-422/423/424/425/426 Done
【疑问】无
```

### 2. 实际修改

- 治理契约：新增 ADR-0114（Accepted），同步 ADR 登记表、Accepted workflow spec、
  `docs/memory/decisions.md`、`MEMORY.md`、TASK-426 审计 Resolution 与 Stage 2 /
  PLAN / README 状态。
- control journal：`start_session` 固定绑定本地绝对 `.xlsx` 路径；`open_writable`
  必须携带同一路径与完整 Excel identity；所有 phase 写 `request_id`、
  `workbook_path` 与完整四字段 `helper_identity`；仅 `starting/open` 写
  `excel_identity=null`。
- recovery parser：helper identity 改为与 control journal 相同的 PID + creation
  FILETIME + executable path + pipe nonce exact object；`starting/open` 接受
  `null` 或完整 Excel identity，其余 phase 只接受完整 object；`null` identity
  永不进入 Excel kill 分支。
- 测试：补齐 request/path/identity 漂移、四字段 helper identity、phase-specific
  Excel identity、null identity 的 helper live/missing/mismatch/access-denied
  决策矩阵，以及 8 文件硬上限。
- 文件：`tasks/TASK-427-excel-phase-identity-journal.md`、
  `docs/adr/0114-excel-save-helper-phase-identity.md`、`docs/adr/README.md`、
  `docs/spec/excel-t22-production-save-workflow.md`、
  `docs/memory/decisions.md`、`MEMORY.md`、
  `docs/audits/excel-save-helper-control-recovery-contract-2026-12-01.md`、
  `crates/platform/windows/src/excel_save_helper_control.rs`、
  `crates/platform/windows/src/excel_save_helper_control_payload.rs`、
  `crates/platform/windows/src/excel_save_helper_control_journal.rs`、
  `crates/platform/windows/src/excel_save_helper_control_tests.rs`、
  `crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs`、
  `crates/platform/windows/src/excel_save_helper_supervisor_recovery_tests.rs`、
  `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`、
  `crates/platform/windows/README.md`、`plans/stage-2-excel.md`、`PLAN.md`、
  `README.md`、`LEDGER.md`。

### 3. 验收记录

- `cargo test -p assistant-platform-windows excel_save_helper_control` → 7 passed。
- `cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary`
  → 12 passed（含 recovery 5 个单测与真实 helper 进程用例）。
- `cargo test -p assistant-platform-windows --lib` → 213 passed / 8 ignored。
- `cargo test --workspace` → 全绿，含全部 doctest。
- `cargo fmt --all --check` → PASSED。
- 宿主、`x86_64-unknown-linux-gnu`、`aarch64-apple-darwin` clippy → 均退出 0；
  仅有仓库既有 `clippy::assert_is_empty` unknown-lint 警告。
- `adr-index` → scanned=103 errors=0 warnings=0；`memory-counts` → errors=0；
  `check-comments` → errors=0 warnings=78；`hygiene` → errors=0 warnings=265；
  `docscan` → errors=0 warnings=183；`card-check` → errors=0 warnings=459。
- `verify-schemas` → 7/7 PASSED；`codegen --check` → 0 drift；
  `check-migrations` → 0 error；`cargo test -p assistant-core arch::` → 10 passed；
  `replay --suite core` → 2 steps / 0 mismatch；`cargo deny check` → advisories /
  bans / licenses / sources 全 ok。
- `git diff --check` → clean。

### 4. DoD 核对

- [x] ADR-0114 Accepted 与 spec 已明确 phase-specific identity matrix。
- [x] control journal 与 recovery parser 使用同一 exact-field schema。
- [x] `starting/open` null identity 与其余 phase required identity 均有正负测试。
- [x] identity 缺失时 recovery 永不 kill，helper live/missing/denied 分支覆盖。
- [x] `DRIFT-426-1` 标记 Resolved，production surface 仍关闭。
- [x] PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 审查中发现 `helper_identity` 仍有 `pipe_nonce` 四字段与 recovery 三字段的残余
  不一致；该问题属于本卡“同一 exact-field schema”范围，已在本实现内修正并补测，
  无需新增 DRIFT 或扩大 write scope。
- 无公共 API/schema/ErrorCode/依赖改动；未启动真实 helper、Excel、COM 或 GUI。

### 6. 新增长期记忆

- ADR-0114 与 `docs/memory/decisions.md` 已记录：单一 journal family，
  phase-specific Excel identity，`null` 不得解释为无 owned Excel，
  null identity 永不触发 Excel kill。

### 7. 遗留问题与下一步

- 下一步仅剩实现 PR、CI、merge、post-merge main CI 与独立 docs/evidence
  backfill（届时将状态改为 Done）。
- production Host/helper control loop、真实 Host/helper crash acceptance、
  Excel/COM save、ToolBus、`tools.json`、rollback 与 assembly 仍按 ADR-0113 D6
  关闭，不在本卡范围。

### 8. 外部证据

- 分支：`codex/task-427-phase-identity-journal`。
- PR #933 checks 11/11 success（review-fix head；Windows 既有 watchdog flake
  经失败 job 重跑后通过）。
- merge `b6f77347f3f7faa699cab91a6ff4cc7cc3f56f63`。
- post-merge main CI `46593980183` success（Windows 同 flake 重跑后通过）。
- strict rollout audit：`bash=9 / cmd=0 / missing=0`。

### 9. 给审阅者的关注点

- 重点检查 `starting/open` 的 `null` 是否始终被视为“Excel 未验证”而不是“无 owned
  Excel”，以及 helper missing/mismatch/access-denied 是否全部落到 incident。
- 重点检查 control/recovery 的 nested `helper_identity` 是否严格同构，尤其是
  `pipe_nonce` 缺失或非法时是否 fail-closed。
- 本卡仍为 test-only 私有契约，不应被审阅为 production control loop 已启用。

### 10. 独立审查修复（2026-12-01）

- 独立审查发现 P2：control 端对 workbook path、helper executable path、Excel
  executable path 未拒绝内嵌 NUL，而 recovery parser 会拒绝，可能产出无法恢复的
  journal。
- 已在三处 control 校验统一加入 NUL 拒绝；补 helper `pipe_nonce` journal 断言，
  以及 `IdentityMismatch/AccessDenied + null identity` 的显式 incident 测试。
- review-fix 专项 7/7 + supervisor 12/12、platform lib 213 passed / 8 ignored、
  workspace/doctest、fmt 与 host/Linux/macOS clippy 已复跑通过。
- 独立审查复核 `no P0-P2`；PR #933 最新 head checks 11/11 success，merge
  `b6f7734`，post-merge main CI `46593980183` success。
