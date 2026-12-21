# TASK-473 Excel save-helper v2 control/journal and finalize_saved

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper control/journal v2
- 依赖：ADR-0121 Accepted；TASK-471/TASK-472 Done；ADR-0113/0116/0120 Accepted
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-473-excel-save-helper-v2-finalize-control-journal.md`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_lifecycle.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload.rs`
- `crates/platform/windows/src/excel_save_helper_control_journal.rs`
- `crates/platform/windows/src/excel_save_helper_control_rollback.rs`
- `crates/platform/windows/src/excel_save_helper_binary_finalize.rs`
- `crates/platform/windows/src/excel_save_helper_control_finalize_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_rollback_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_receipt_response_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_execution_gate_tests.rs`
- `crates/platform/windows/src/excel_save_helper_contract.rs`
- `crates/platform/windows/src/bin/assistant-excel-save-helper.rs`
- `crates/platform/windows/tests/excel_save_helper_binary.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/tests/excel_save_helper_real_acceptance.rs`
- `crates/platform/windows/tests/support/excel_save_helper_acceptance_ipc.rs`
- `crates/platform/windows/tests/support/excel_save_helper_acceptance_journal.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按已接受 ADR-0121 D6/D7 实现 helper control/journal schema v2：新增
`finalize_saved`、`shadow_disposition`、`save_attempted` latch 和
`Saved -> rollback|finalize_saved -> Shutdown -> Terminal` 收口，并让真实
`WindowsExcelSaveHelperRuntime` 在验证 post digest/retained shadow 后清理 shadow。

## In scope

- 将 helper control envelope/journal schema version 从 1 升为 2。
- 新增 closed `finalize_saved` message 与 exact
  `{"operation":"finalize_saved","workbook_path":"<bound canonical path>"}` payload。
- 新增 `ShadowDisposition::{None,RolledBack,Committed}`，仅 closing/terminal journal
  发布 `shadow_disposition`；禁止 `Saved -> close`。
- 新增 `save_attempted` 不可重置 latch；任何 `execute_scalar_save` 消息在验证/副作用前
  置 true，之后 `Writing -> close` fail-closed。
- 新增 private finalize runtime 动作：验证 control/owned Excel identity、稳定当前
  workbook digest 等于 receipt post digest、retained shadow evidence 与 receipt
  pre/shadow digest 一致、已验证删除 shadow 并确认不再存在。
- 更新 real helper binary、control/runtime 测试、binary/control socket 夹具和 acceptance
  journal validator 到 v2。
- 更新 `crates/platform/windows/README.md` 与 Stage 2/PLAN/README/LEDGER。

## Out of scope

- 不实现 Windows production helper supervisor/client、Host injection 或 production
  `AdapterKind::Excel`。
- 不更新 recovery provider 的 v2 saved-shadow disposition 清理矩阵；该实现归下一张卡。
- 不实现 `excel.workbook.open_writable` / `excel.range.write_and_save` Tool 或
  production session registry。
- 不填写 `adapters/com.microsoft.excel/tools/tools.json` 或 `rollback/recipes.json`，
  不注册 ToolBus，不改 assembly 或启动真实 Excel/COM/GUI。
- 不改 `Cargo.toml`、`Cargo.lock`、公共 API、protocol schema、ErrorCode 或依赖。

## 必须遵守

1. `execute_scalar_save` 仍在成功证据全部验证后才发布 `saved`；失败保持 `writing` 与证据。
2. `finalize_saved` 只允许 `Saved -> Closing`；验证/删除/journal 失败不得返回 accepted。
3. 任何 `Saved -> close`、`Saved -> shutdown`、在失败/漂移后伪造
   `rolled_back|committed` 的路径都必须 fail-closed。
4. `rollback` 与 `finalize_saved` 成功均只能在 shadow 已验证删除后发布 closing proof；
   `shutdown` 只能在 Excel cleanup 成功后发布 terminal 并继承 disposition。
5. 私有 runtime 不得暴露 COM handle、shadow path 或新增通用操作；不新增依赖。
6. 热点文件写前 guard acquire、写完 release；每条 `exec_command` 显式 PowerShell。
7. 测试不得放宽已有断言；更新 v2 期望必须保留原有 fail-closed 语义。

## 验收命令

```powershell
cargo fmt --all --check
cargo test -p assistant-platform-windows --lib save_helper
cargo test -p assistant-platform-windows --test excel_save_helper_binary
cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary
cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance
cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance --no-run
cargo test --workspace --no-run
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

预期：所有本地测试与治理门禁通过；v2 journal 在 `Saved` 带 receipt、
`Closing/Terminal` 带 `shadow_disposition`，旧 `Saved -> close` 被拒绝；真实
binary 测试和非 ignored 验收支持测试通过；production surface 保持关闭。

## DoD

- [ ] control/journal schema version=2，closed message set 含 `finalize_saved`。
- [ ] `finalize_saved` exact payload/state/runtime/response/journal 全链路实现，失败保留证据。
- [ ] `ShadowDisposition` 与 `save_attempted` latch 接入状态机；禁止
  `Saved -> close` 和已尝试保存后的 `Writing -> close`。
- [ ] 真实 Windows runtime 完成 post digest + shadow evidence 复验、清理与不存在确认。
- [ ] 现有 control/runtime/binary/acceptance 测试迁移到 v2，新增 finalize/close/rollout
  负向测试全部通过。
- [ ] README/Stage 2/PLAN/README/LEDGER 同步，production gate 继续 NO-GO。
- [ ] 本地门禁、PR/CI/merge/main CI 证据完成，无依赖或 public schema 改动。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-473 Excel save-helper v2 control/journal and finalize_saved
【目标】实现 ADR-0121 D6/D7 的 helper schema v2、finalize_saved、disposition 与 latch
【write scope】仅：helper control/journal/runtime 私有模块、相关测试与平台 README、Stage 2/PLAN/README/LEDGER
【铁律】契约先行；失败无静默；证据先于阶段；不放宽断言；无新依赖/公共 API
【禁止】不接 production Host/client/recovery/ToolBus/Adapter/assembly；不启动真实 Excel/COM
【验收】fmt、平台 save_helper 测试、binary/supervisor/real-acceptance 测试、workspace no-run、clippy、治理门禁
【依赖】ADR-0121 Accepted；TASK-471/TASK-472 Done
【疑问】无；按 D9 第 1 步实现，recovery provider v2 留到下一张卡
```

### 2. 实际改动文件

全部改动均在本卡 write scope 内：

- `crates/platform/windows/README.md`
- `crates/platform/windows/src/bin/assistant-excel-save-helper.rs`
- `crates/platform/windows/src/excel_save_helper_binary_finalize.rs`
- `crates/platform/windows/src/excel_save_helper_contract.rs`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_execution_gate_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_finalize_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_journal.rs`
- `crates/platform/windows/src/excel_save_helper_control_lifecycle.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_receipt_response_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_rollback.rs`
- `crates/platform/windows/src/excel_save_helper_control_rollback_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_binary.rs`
- `crates/platform/windows/tests/excel_save_helper_real_acceptance.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/tests/support/excel_save_helper_acceptance_ipc.rs`
- `crates/platform/windows/tests/support/excel_save_helper_acceptance_journal.rs`
- `tasks/TASK-473-excel-save-helper-v2-finalize-control-journal.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

### 3. 验收输出摘要

- `cargo fmt --all --check` → exit 0。
- `cargo test -p assistant-platform-windows --lib save_helper` → 185 passed，0 failed。
- `cargo test -p assistant-platform-windows --test excel_save_helper_binary` → 7 passed，0 failed。
- `cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary` → 26 passed，0 failed。
- `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance` → 4 passed，0 failed，2 ignored（真实 Excel/COM 人类在场项）。
- `cargo test --workspace --no-run` → exit 0。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；仅仓库既有 `unknown_lints` 名称提示，未新增任务代码告警。
- `cargo run -q -p xtask -- hygiene` → 608 scanned，0 error，PASSED。
- `cargo run -q -p xtask -- card-check` → 376 scanned，0 error，PASSED。
- `cargo run -q -p xtask -- docscan` → 882 scanned，0 error，PASSED。
- `cargo run -q -p xtask -- refscan` → 1536 scanned，0 error，0 warning，PASSED。
- `cargo run -q -p xtask -- check-ledger` → 0 error，0 warning，PASSED。
- `cargo run -q -p xtask -- check-comments` → 608 scanned，0 error，80 条既有 warning，
  PASSED（PR 首次 CI 发现 `SessionFlags` 插入导致 `ControlSession` 文档脱离以及
  `execute_finalize` 缺公共项文档，已补回/补齐且未改逻辑）。
- `git diff --check` → exit 0。

### 4. DoD 逐条核对

- [x] `CONTROL_SCHEMA_VERSION=2`，closed message set 含 `finalize_saved`，contract fixture 同步。
- [x] `finalize_saved` exact payload、`Saved -> Closing(committed)`、accepted response、runtime 清理与
  v2 journal 全链路实现；runtime/cleanup/journal 失败均显式返回且不发布 terminal。
- [x] `ShadowDisposition` 与 `save_attempted` 永久 latch 接入；`Saved -> close`、保存后
  `Writing -> close` 和非法 shutdown 均在 runtime 前拒绝。
- [x] 真实 Windows runtime 验证 owned Excel identity 与稳定 post digest，复核 receipt/shadow
  digest，调用 `cleanup_verified` 后再次拒绝已不存在的 shadow evidence。
- [x] 既有控制/契约/binary/acceptance 测试迁移到 v2；新增 finalize 成功、失败/cleanup 失败、
  journal 失败、缺 receipt、非法退出与 `closing/terminal` disposition 正负测试。
- [x] 平台 README、Stage 2、PLAN、README、LEDGER 已同步；production Host/Client/recovery、
  ToolBus、`tools.json`、rollback recipe 与 assembly 保持关闭。
- [x] 实现 PR / CI / merge / post-merge main CI 证据已记录于第 10 节。

### 5. 偏差

none；未放宽既有断言或门禁。实现期间修复了 `validate_payload_binding` 对握手消息过早要求
bound session 的回归，并按 clippy 结果将四个会话标志收敛为有界 `SessionFlags` 位图，未新增
`#[allow]`、依赖、公共 API 或 schema。

过程偏差：任务 turn rollout shell audit 快照为
`powershell=222 / bash=9 / cmd=0 / missing=0 / unknown=1`
（`snapshot_complete=false`，读取期间 rollout 增长；使用 `-AllowGrowth`）。不将非 PowerShell
调用归零或视为合规；此后所有文件写入、验证、PR/CI、合并与 Done 回填操作均使用
`apply_patch` 或显式 PowerShell。

### 6. 更合理做法

- 将 schema 状态机从接近 900 行的 `excel_save_helper_control.rs` 拆到独立私有
  lifecycle 模块，控制单文件上限并让新增转换集中可测。
- v2 只改 helper 私有契约与测试；recovery provider 的 saved-shadow 策略由下一张卡在
  同一契约下实现，避免两张卡同时改变 helper 控制面与 Host 恢复语义。
- 将四个 sticky 会话标志收敛为 `SessionFlags` 位图，保持 latch 语义的同时满足 clippy
  `struct_excessive_bools` 门禁，未引入额外抽象层或依赖。

### 7. 遗留问题

- Windows production helper supervisor/client、显式 root 注入、recovery provider
  的 v2/save_receipt/shadow 校验与 Host wiring 仍待下一张卡。
- production `tools.json`、rollback recipe、ToolBus 与 assembly 继续关闭。

### 8. 新增长期记忆

无；本卡仅在私有 helper 控制面实现 ADR-0121 D6/D7，相关约束已固化在模块文档、测试与
平台 README，不新增跨卡长期记忆条目。

### 9. 给审阅者的关注点

- `finalize_saved` 是否只会在 receipt、稳定 post digest、shadow evidence 均匹配后删除
  shadow，并仅在 closing journal 发布成功后推进。
- `save_attempted` 是否在任何验证/副作用前置位，且 `Saved -> close` 在 runtime 调用前拒绝。
- v2 journal 的 `shadow_disposition` 是否只在 closing/terminal 出现，并严格来自本次
  rollback/finalize 成功路径。
- finalize 的清理顺序遵循 ADR-0121 D6（先验证并删除 shadow，再发布 closing journal）；
  若 journal 发布失败则保持 `Saved` 且不返回 accepted，后续不得伪造 terminal 或 committed。
- `SessionFlags` 位图是否保持 `save_attempted` / cleanup incident 的 sticky 语义，且所有
  拒绝路径在 runtime 副作用之前完成。

### 10. Done evidence（2026-12-18）

- 实现 PR：[#1153](https://github.com/snofin18/ai-assistant/pull/1153)，checks 22/22
  completed（21 success + 1 skipped，0 failed；push run `50753771912`、pull_request run
  `50753778004`）；合并前为 `MERGEABLE` / `CLEAN`。
- merge：`9b9381cec366b5aaeb147a2dd57e24f84f99e254` at `2026-12-21T08:00:09Z`；
  实现分支已删除。
- post-merge main CI：`50756003889` success（created `2026-12-21T08:00:12Z`，updated
  `2026-12-21T08:14:15Z`）。
- 本地门禁：`cargo fmt --all --check`、`cargo clippy -p assistant-platform-windows
  --all-targets -- -D warnings`、185 个库内 `save_helper` 测试、7 个 binary 测试、26 个
  supervisor 测试、4 个非 ignored acceptance 测试（2 个真实 Excel 测试保持 ignored）、
  workspace no-run、`hygiene`、`check-comments`、`card-check`、`docscan`、`refscan`、
  `check-ledger` 与 `git diff --check` 全部通过。
- PR 首次 push CI 发现 `check-comments` 两处文档缺失后，在独立提交 `530f396` 补回
  `ControlSession` 文档注释并补齐 `execute_finalize` 公共项文档；未改变逻辑或放宽门禁。
- rollout shell audit 快照：`powershell=222 / bash=9 / cmd=0 / missing=0 / unknown=1`
  （`snapshot_complete=false`，`-AllowGrowth`）；快照后的验证、PR/CI、合并与回填均显式
  PowerShell。
- 未修改 production Host/client/recovery、ToolBus、`tools.json`、rollback recipe、
  assembly、依赖、`Cargo.toml`/`Cargo.lock`、公共 API/schema、Adapter JSON 或运行真实
  Excel/COM。
- 本小节不递归记录自己的 Done evidence 回填 PR。
