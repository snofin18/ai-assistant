# TASK-475 Excel save-helper recovery provider v2 and D8 cleanup matrix

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / Windows recovery provider v2
- 依赖：ADR-0121 Accepted；TASK-474 Done；ADR-0117/0120 Accepted
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-475-excel-save-helper-recovery-provider-v2.md`
- `crates/platform/windows/src/excel_save_helper_recovery_provider.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_runtime.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_operations.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_family.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_matrix.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_config_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_v2_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_controlled_process_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_receipt.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_receipt_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_clean_control.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_runtime.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery_tests.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_tests.rs`
- `crates/platform/windows/src/excel_save_helper_client_config.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 ADR-0121 D8 把 Windows recovery provider 升到 helper journal schema v2：
显式注入 canonical `journal_root` / `shadow_root`，exact 解析 saved receipt 与
closing/terminal `shadow_disposition`，并按 D8 清理矩阵只删除已经证明安全收敛的
journal；provider 永远不删除 shadow、不自动 rollback `saved`，证据不足或漂移时
保留证据并返回 incident。

## In scope

- `WindowsRecoveryProvider` 改为由显式 `journal_root` / `shadow_root` 构造；两个 root
  必须为已存在、canonical、本地、非 reparse、仓库外且互不重叠的目录；每次 sweep
  重新校验，`RecoveryRequest::journal_root` 必须与配置一致。
- recovery journal parser 升至 schema_version=2，按 phase exact 校验：
  `starting/open/writing` 仅公共字段；`saved` 必须带 exact ADR-0120 `save_receipt`；
  `closing/terminal` 必须带 `shadow_disposition=none|rolled_back|committed`。
- 新增 bounded、request/workbook 同源的 save receipt 解析与 A1/named-range/range metrics
  校验；校验 receipt id、path、scalar kind/readback、fingerprint/digest、shadow id 与
  shadow_file_sha256 == pre_file_sha256。
- family 级校验 phase sequence、helper/pipe/Excel identity、workbook path、
  各 journal 自身时间边界、Saved 与 closing/terminal disposition 一致性；v1 继续拒绝。
- D8 清理矩阵：`starting/open` 无 clean-control 证明时保留；`writing` / `saved` 保留
  journal 与 shadow；`closing/terminal + none` 仅在 shadow root 无意外文件时清理；
  `committed` 仅在当前 workbook digest == post 且该 receipt shadow 已不存在时清理；
  `rolled_back` 仅在当前 workbook digest == pre 且该 receipt shadow 已不存在时清理。
- 每次 destructive action 前重新读取并复核 journal；仅 helper 已退出且完整 Excel
  identity 匹配时可终止进程树；termination/proof/identity/digest 失败保留证据并停止
  后续 family 的 destructive action。provider 不删除、不恢复任何 shadow。
- 保留既有 test-only authenticated clean-control early-journal cleanup，并迁移到 v2
  parser；更新/新增 parser、provider matrix、configuration 与真实 controlled process
  测试。
- 更新平台 README、Stage 2、PLAN、README、LEDGER。

## Out of scope

- 不实现 Host writable-session registry、两个 T2.2 handler、Runtime L1 anchor 绑定或
  task-end 调用顺序；这些仍归后续 agent-core 卡。
- 不实现 helper/client 新行为，不改 `ExcelSaveHelperClient`、control payload/state
  machine、`finalize_saved` 或 v2 journal 生产端。
- 不实现 recovery 自动 rollback、shadow 清理或文件恢复；provider 永远不删除 shadow。
- 不改 `assistant-platform-api` 的 `RecoveryProvider` / `RecoveryRequest` /
  `RecoveryReceipt` / `RecoveryAction` 公共形状，不改 protocol schema/ErrorCode/依赖。
- 不填写 `adapters/com.microsoft.excel/tools/tools.json` 或 `rollback/recipes.json`，
  不注册 ToolBus，不改 production assembly，不启动真实 Excel/COM/GUI。

## 必须遵守

1. ADR-0121 D8 是唯一契约；不得以“helper 已退出”推断 `writing/saved` 事务可删除。
2. 所有 destructive action 前重新读取 journal 并验证 identity；任何失败显式 typed error。
3. provider 永远不删除 shadow；只按 receipt `shadow_id` 计算确定路径读取、不扫描无关文件，
   不暴露物理 shadow 路径。
4. `excel_identity=null` 永不触发进程终止；helper 仍存活时只等待，超时保留 journal。
5. 不放宽既有断言、不新增依赖、不加 `#[allow]`、不改公共 trait/schema。
6. 每条 `exec_command` 显式 PowerShell；热点文档写前 guard acquire、写完立即 release。

## 验收命令

```powershell
cargo fmt --all --check
cargo test -p assistant-platform-windows --lib save_helper_recovery
cargo test -p assistant-platform-windows --lib save_helper
cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary -- --test-threads=1
cargo test -p assistant-platform-windows --test excel_save_helper_binary -- --test-threads=1
cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance
cargo test --workspace --no-run
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

预期：v2 parser/配置/矩阵正负测试与既有 helper/supervisor/acceptance 测试通过；
provider 在 helper/process 缺失或 identity 漂移时不会误删 `writing/saved` journal 或
shadow；真实 Excel/COM 仍不启动，production surface 保持关闭。

## DoD

- [ ] `WindowsRecoveryProvider` 显式接收并复核 canonical local non-reparse 仓库外
      disjoint journal/shadow roots，request root 与配置不一致时 fail-closed。
- [ ] journal parser 只接受 schema v2 的 phase-specific exact shape，saved receipt 与
      closing/terminal disposition 全部校验，v1/缺字段/额外字段/drift 拒绝。
- [ ] family 校验 phase sequence、helper/pipe/Excel identity、path、时间边界及 saved ↔
      disposition 一致性。
- [ ] D8 矩阵逐行实现：early 无 clean proof 保留，writing/saved 保留 journal+shadow，
      closing/terminal 仅在对应 digest/shadow proof 满足后删除 journal；provider 从不
      删除 shadow。
- [ ] 每次 destructive action 前重新校验 journal；identity、termination、proof、partial
      cleanup 失败都返回 non-clean receipt 并保留证据。
- [ ] 配置、parser/receipt、D8 清理矩阵、controlled process tree 与 clean-control cleanup
      测试全绿；既有断言未放宽。
- [ ] README/Stage 2/PLAN/README/LEDGER 同步；production ToolBus/assembly/真实 Excel 仍关闭。
- [x] 本地门禁、PR/CI/merge/main CI 证据完成后回填独立 Done evidence PR。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-475 Excel save-helper recovery provider v2 and D8 cleanup matrix
【目标】实现 ADR-0121 D8 的显式 roots、v2 journal/receipt 与 recovery 清理矩阵
【write scope】仅：Windows recovery provider/parser/config 复用与相关测试、平台 README、Stage 2/PLAN/README/LEDGER
【铁律】契约先行；输入校验；无静默失败；destructive 前重读验证；provider 不删 shadow
【禁止】不接 Host registry/handlers/anchor 或 assembly；不改公共 RecoveryProvider trait/schema/依赖；不运行真实 Excel/COM
【验收】fmt、recovery/save_helper 单测、supervisor/helper/acceptance 测试、workspace no-run、clippy、治理门禁
【依赖】ADR-0121 Accepted；TASK-474 Done（PR #1168 / merge 371c05d / main CI 50971777554 success）
【疑问】无；按 D8 将无 clean-control 证明的 starting/open 保守保留，test-only 显式 clean 证据路径保留 v2 cleanup
```

### 2. 实际改动文件

全部改动均在本卡 write scope 内：

- `crates/platform/windows/src/excel_save_helper_recovery_provider.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_runtime.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_operations.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_family.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_matrix.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_config_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_v2_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_controlled_process_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_receipt.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_receipt_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_clean_control.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_runtime.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery_tests.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_tests.rs`
- `crates/platform/windows/src/excel_save_helper_client_config.rs`
- `crates/platform/windows/README.md`
- `tasks/TASK-475-excel-save-helper-recovery-provider-v2.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

### 3. 验收输出摘要

- `cargo fmt --all --check` → exit 0。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；
  仅仓库既有 `unknown_lints` 提示，无任务代码告警。
- `cargo test -p assistant-platform-windows --lib save_helper_recovery` → `45 passed`，
  0 failed。
- `cargo test -p assistant-platform-windows --lib save_helper` → `218 passed`，
  0 failed。
- `cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary -- --test-threads=1`
  → `33 passed`，0 failed。
- `cargo test -p assistant-platform-windows --test excel_save_helper_client_binary -- --test-threads=1`
  → `3 passed`，0 failed。
- `cargo test -p assistant-platform-windows --test excel_save_helper_binary -- --test-threads=1`
  → `7 passed`，0 failed。
- `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance`
  → `4 passed; 0 failed; 2 ignored`（真实 Excel/COM 人类在场项保持 ignored）。
- `cargo test --workspace --no-run` → exit 0。
- `cargo test -p assistant-platform-windows --test handle_discipline` → `7 passed`，
  0 failed。
- `cargo run -q -p xtask -- hygiene` → scanned=627, errors=0, warnings=330, PASSED。
- `cargo run -q -p xtask -- check-comments` → scanned=627, errors=0, warnings=80, PASSED。
- `cargo run -q -p xtask -- card-check` → scanned=378, errors=0, warnings=801, PASSED。
- `cargo run -q -p xtask -- docscan` → scanned=889, errors=0, warnings=183, PASSED。
- `cargo run -q -p xtask -- refscan` → scanned=1562, errors=0, warnings=0, PASSED。
- `cargo run -q -p xtask -- check-ledger` → 0 error / 0 warning, PASSED。
- `git diff --check` → exit 0。

### 4. DoD 逐条核对

- [x] `WindowsRecoveryProvider` 显式接收并复核 canonical local non-reparse 仓库外
      disjoint journal/shadow roots，request root 与配置不一致时 fail-closed。
- [x] journal parser 只接受 schema v2 的 phase-specific exact shape，saved receipt 与
      closing/terminal disposition 全部校验，v1/缺字段/额外字段/drift 拒绝。
- [x] family 校验 phase sequence、helper/pipe/Excel identity、path、每 journal 时间边界
      及 saved ↔ disposition 一致性。
- [x] D8 矩阵逐行实现：early 无 clean proof 保留，writing/saved 保留 journal+shadow，
      closing/terminal 仅在对应 digest/shadow proof 满足后删除 journal；provider 从不
      删除 shadow。
- [x] 每次 destructive action 前重新校验 journal；identity、termination、proof、partial
      cleanup 失败都返回 non-clean receipt 并保留证据。
- [x] 配置、parser/receipt、D8 清理矩阵、controlled process tree 与 clean-control cleanup
      测试全绿；既有断言未放宽。
- [x] README/Stage 2/PLAN/README/LEDGER 同步；production ToolBus/assembly/真实 Excel 仍关闭。
- [ ] 本地门禁、PR/CI/merge/main CI 证据完成后回填独立 Done evidence PR。

### 5. 偏差

已观察到 spec §6.2 的“deadline 一致”不能解释为跨请求同一值：
helper v2 每个 phase journal 的 `deadline_utc` 来自该请求自身的 `request_deadline_utc`，
真实多请求 session 会得到不同 deadline；本卡按每个 journal 自身 `created_at_utc <
deadline_utc` 校验并保留该差异，不修改 helper 生产端。真实 controlled-process fixture
写入不同 deadline 的 v2 family 并由真实 provider 解析成功，固定该契约解释。

过程偏差：本 turn rollout shell audit 快照（最终门禁后）记录
`exec_command=177 / powershell=152 / bash=25 / cmd=0 / missing=0`；项目 PreToolUse
hook 将误填 `bash` 的命令重写为显式 PowerShell EncodedCommand，但字段误用仍按 25
次如实登记，不归零。所有手工文件编辑均使用 `apply_patch`，最终门禁、提交、PR/CI
操作均使用显式 PowerShell；后续快照若新增只会是 PowerShell 字段。

### 6. 更合理做法

- 复用 `ExcelSaveHelperConfig` 的 canonical local directory / 仓库外 / disjoint 校验，
  避免 recovery 与 client 两套 root 规则漂移。
- 把 save receipt 解析与 canonical A1/name metrics 校验拆成独立 recovery 模块
  `excel_save_helper_recovery_receipt.rs`，并把 test-only clean-control cleanup 拆出，
  保持 parser 与 receipt 模块低于 600 行软上限。
- 将 provider 实现拆为入口配置、runtime 编排、operations、family 与 D8 matrix：
  evidence/proof 保持只读，所有 destructive action 仅在 operations/runtime。
- 将 config tests 与 matrix tests 拆成独立测试文件，避免单个新测试文件越过 600 行。

### 7. 遗留问题

- provider 在无 authenticated control-only clean evidence 时保留 starting/open；
  test-only 显式 clean-control cleanup 已迁移到 v2，生产 Host 何时提供/消费该证据仍由
  后续 Host wiring 卡决定。
- T2.2 Host registry/handlers、Runtime L1 anchor、production ToolBus/`tools.json`、
  rollback recipe、assembly 与真实 Excel/COM 验收仍保持关闭。

### 8. 新增长期记忆

无；D8 清理矩阵、v2 exact journal/receipt 解析、显式 roots 与“provider 永不删除
shadow”均已固化在 ADR-0121/spec、平台 README、模块文档与负向测试，不新增跨卡记忆条目。

### 9. 给审阅者的关注点

- `WindowsRecoveryProvider::new` 现在显式要求 journal/shadow roots 并每次 sweep
  复核；生产 Host assembly 后续必须按新构造器注入，旧的零参构造已移除。
- `writing/saved` 即使 helper/Excel 都已消失也保留 journal 与 shadow；只有
  `closing/terminal` 的 `none`/`rolled_back`/`committed` proof 完整通过后才删除 journal。
- provider 从不删除 shadow：saved 路径只读复核 shadow digest；closing/terminal 发现
  shadow 仍存在时保留 journal 并 incident；clean-control early journal 继续只由
  test-only explicit evidence 路径删除。

### 10. Done evidence（2026-12-22）

- 实现 PR：[#1170](https://github.com/snofin18/ai-assistant/pull/1170)，head
  `82ac567c51a652bbd8bf46265c707143a39c3455`；checks 11/11 success（CI run
  `50996683357`）。
- Merge：`62cab99d90ea26fc6071a54634e7562241119026`（`2026-12-22T07:18:23Z`）。
- Post-merge main CI：run `50998785297` attempt 2 success（10 success + 1 skipped，
  0 failed）；attempt 1 的 `check (macos-latest)` 在 runner 排队约 15 分钟后被 GitHub
  取消（`steps=0`、空 `runner_name`），failed-job rerun attempt 2 正常跑完并成功，
  未修改代码或放宽门禁。
- Done evidence 回填分支：`codex/task-475-done-evidence`，仅同步本卡、
  `plans/stage-2-excel.md`、`PLAN.md`、`README.md` 与 `LEDGER.md`，不改实现、依赖或公共契约。
- 回填树本地门禁：`cargo fmt --all --check`、`cargo clippy -p assistant-platform-windows
  --all-targets -- -D warnings`（exit 0，仅既有 `unknown_lints` 提示）、recovery 45 passed、
  lib `save_helper` 218 passed、supervisor binary 33 passed、client binary 3 passed、
  helper binary 7 passed、acceptance 4 passed/2 ignored、`handle_discipline` 7 passed、
  `cargo test --workspace --no-run`、`hygiene` scanned=627/errors=0/warnings=330、
  `check-comments` scanned=627/errors=0/warnings=80、`card-check` scanned=378/errors=0/warnings=801、
  `docscan` scanned=889/errors=0/warnings=183、`refscan` scanned=1562/errors=0/warnings=0、
  `check-ledger` 0 error/0 warning、`git diff --check` 全通过；回填 turn 所有命令均为显式 PowerShell。
