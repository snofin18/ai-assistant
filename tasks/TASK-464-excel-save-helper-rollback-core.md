# TASK-464 Excel save-helper rollback core

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper rollback core

---

## write scope

- `tasks/TASK-464-excel-save-helper-rollback-core.md`
- `crates/platform/windows/src/excel_save_helper_shadow.rs`
- `crates/platform/windows/src/excel_save_helper_shadow_files.rs`
- `crates/platform/windows/src/excel_save_helper_shadow_rollback.rs`
- `crates/platform/windows/src/excel_save_helper_shadow_rollback_tests.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_rollback.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_rollback_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_receipt_response_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 Accepted workflow spec §7 落地 Excel save-helper 私有 rollback 核心：对已保存
receipt 的后置 metadata fingerprint、稳定 post-save 文件 digest 与 retained shadow
证据做复验，关闭 owned workbook 后以带备份的原子替换恢复 pre-save 文件字节，验证
恢复 digest，再执行 verified shadow cleanup。真实 COM/runtime 接线与真实 Excel 验收
留给后续卡；本卡同时把尚未接线的 `rollback` payload 改为显式 fail-closed，禁止当前
状态机在未恢复文件时返回 accepted。

## In scope

- 在 `ExcelSaveHelperShadowStore` 增加私有 rollback 校验/恢复/清理接口：
  - 在关闭 Excel 前校验 request id、canonical workbook path、shadow id、request 绑定、
    `pre_file_sha256 == shadow_file_sha256`、retained shadow 真实字节 digest，以及当前
    目标文件 digest 等于 receipt 的 `post_file_sha256`；
  - 关闭 owned workbook 后再次读取稳定目标文件 digest，防止关闭窗口内用户文件漂移；
  - 用同目录 create-new/synced 临时文件、目标备份、create-new publish、sync/readback
    digest 复验执行恢复；任一步失败优先恢复目标备份并保留 shadow/journal 证据；
  - 仅恢复字节 digest 等于 `pre_file_sha256` 后调用既有 `cleanup_verified(shadow_id)`；
    cleanup 失败返回 typed `Err`，不进入 terminal。
- 在 `excel_com_runner::save_helper` 下增加 doc-hidden rollback 集成面：
  - `ExcelSaveHelperRollbackRequest` 在首个 backend 调用前校验 request id、canonical
    local `.xlsx`、`sha256:<64 lowercase hex>` metadata/file digest、shadow id 与
    `shadow == pre`；
  - `ExcelSaveHelperRollbackBackend` 只暴露 `verify_owned_excel_identity`、
    `workbook_fingerprint` 与 `close_for_rollback`；
  - `execute_save_helper_rollback` 固定顺序：identity → post metadata fingerprint →
    稳定 post file digest → shadow/target 预复验 → close workbook/Excel → 稳定目标
    digest 复验 → 原子恢复并复验 pre digest → verified shadow cleanup；任何失败不返回
    success、不删除 shadow。
- `excel_save_helper_control_payload` 对 `rollback` 显式返回 `CapabilityMissing`，阻止
  当前 helper 在无 rollback executor 时仅做 `Saved -> Closing` 状态迁移并返回 accepted；
  `close`/`shutdown` 与 save/open 语义不变；保留 Heartbeat/Close 的 receipt 清理覆盖，
  并把 Rollback 拆成独立 fail-closed 测试。
- 新增真实临时文件 + shadow store + fake backend 测试，覆盖成功顺序、post fingerprint/
  file drift、shadow 篡改/缺失、close 失败、关闭窗口内目标漂移、重复 rollback、
  atomic restore 失败回退目标备份，以及 payload fail-closed；不启动真实 Excel/COM。
- 更新 platform README、Stage 2、PLAN、README、LEDGER 的 Review 状态。

## Out of scope

- 不在本卡修改 `ControlSession` 字段/状态机、helper binary runtime、server、supervisor、
  handshake 或真实 `ExcelSaveHelperRollbackBackend` COM 实现；这些接线归下一张卡。
- 不启动真实 Excel/COM/GUI，不执行人类在场单次或 10/10 重复 save/rollback 验收。
- 不开放 ToolBus、production `tools.json`、rollback recipe、production recovery
  registration 或 assembly；不改 `Cargo.toml`/`Cargo.lock`、不新增依赖。
- 不改稳定公共 API、protocol/schema、ErrorCode、TASK-459/460/461/463 的既有语义。

## 必须遵守

1. 任何校验或 backend 失败不得删除 shadow、不得覆盖用户漂移后的文件、不得返回成功。
2. restore 前必须验证当前文件 digest == `post_file_sha256` 且 shadow 真实 digest ==
   `pre_file_sha256`；关闭 Excel 后必须再次验证当前文件 digest。
3. 恢复必须通过同目录临时文件 + 目标备份完成；发布或 readback 失败必须尝试恢复备份，
   且保留 shadow evidence，不能留下半写文件。
4. 只有恢复字节 digest 精确等于 `pre_file_sha256` 后才允许 `cleanup_verified`；cleanup
   失败是 typed failure，不进入 closing/terminal 成功分支。
5. 测试不得调用真实 Excel/COM，不放宽断言、不加依赖、不改公共 ErrorCode/schema。

## 验收

```powershell
cargo test -p assistant-platform-windows save_helper_rollback
cargo test -p assistant-platform-windows excel_save_helper
cargo test -p assistant-platform-windows -- --test-threads=1
cargo test --workspace
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings
cargo fmt --all --check
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

期望：rollback 成功路径恢复原始字节并清理 shadow；所有漂移/篡改/失败路径显式失败且
保留证据；`rollback` payload 在未接线时返回 `CapabilityMissing`；不改依赖、稳定公共
API/schema、production surface，也不启动真实 Excel。

## DoD

- [ ] shadow store 校验 retained shadow、目标 post digest、request/path 绑定并原子恢复 pre bytes。
- [ ] rollback core 按固定顺序接入窄 backend，错误不返回成功且保留 shadow/journal 证据。
- [ ] restore 失败回退目标备份；cleanup 仅在恢复 digest 精确匹配后执行。
- [ ] `rollback` payload 在无 executor 时明确 `CapabilityMissing`，不再静默推进 phase。
- [ ] 新真实临时文件/fake backend 测试、package/workspace、三平台 clippy、fmt 与治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 完成。

## 依赖

- ADR-0113、ADR-0120、workflow spec §7 Accepted；TASK-457/459/460/461/463 Done。

<!-- ══ 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上的任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-464 Excel save-helper rollback core
【目标】补齐私有 shadow 复验/原子恢复/清理核心与 rollback 窄 backend
【write scope】仅：本卡、shadow store/files/rollback、doc-hidden rollback core/tests、control payload/tests、platform README、Stage 2、PLAN、README、LEDGER
【铁律】先复验再关闭/恢复；用户漂移零覆盖；失败保留 shadow；cleanup 仅在 pre digest 精确恢复后；不启动真实 Excel/COM
【禁止】不改 ControlSession/runtime/binary/server/supervisor、真实 COM adapter、依赖、稳定公共 API/schema/ErrorCode 或 production surface
【验收】rollback 专项、package/workspace、三平台 clippy、fmt 与六项治理门禁
【依赖】ADR-0113/0120 + workflow spec §7 Accepted；TASK-457/459/460/461/463 Done
【疑问】无；本卡先以 CapabilityMissing 阻止未接线 rollback 假成功
```

### 2. 实际改动文件

- `tasks/TASK-464-excel-save-helper-rollback-core.md`
- `crates/platform/windows/src/excel_save_helper_shadow.rs`
- `crates/platform/windows/src/excel_save_helper_shadow_files.rs`
- `crates/platform/windows/src/excel_save_helper_shadow_rollback.rs`
- `crates/platform/windows/src/excel_save_helper_shadow_rollback_tests.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_rollback.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_rollback_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_receipt_response_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`、`PLAN.md`、`README.md`、`LEDGER.md`

`Cargo.toml`、`Cargo.lock`、依赖、稳定公共 API/schema/ErrorCode、ControlSession 状态机、
helper binary/runtime、server/supervisor、真实 COM adapter、ToolBus、`tools.json`、
rollback recipe、recovery registration 与 assembly 均未改动；未启动真实 Excel/COM。

### 3. 验收输出摘要

- shadow store 增加私有 `verify_rollback_target` / `restore_verified`：校验 request id、
  canonical workbook path、shadow/request 绑定、`shadow_file_sha256 == pre_file_sha256`、
  retained shadow 真实 digest、当前目标文件 digest == `post_file_sha256`，并拒绝未知或
  已漂移 shadow。
- 文件恢复使用同目录 create-new/synced 临时文件 + 原目标 backup + hard-link publish；
  publish 后 sync/readback 校验 `pre_file_sha256`。若发布目标被外部替换，删除前再次
  验证 digest；不匹配时保留用户漂移目标、backup 与 shadow 并返回 `VerifyFailed`，
  不删除漂移文件。hard-link 不可用时用 create-new/synced copy 恢复 backup；目标重现时
  `UserInteraction` 保留 backup。仅恢复 digest 精确匹配 pre 后才 `cleanup_verified`。
- 新增 doc-hidden `ExcelSaveHelperRollbackRequest`、窄
  `ExcelSaveHelperRollbackBackend` 与 `execute_save_helper_rollback`，在任何 backend
  调用前校验 request/path/3 层 digest/`sha256:<64hex>`/shadow==pre；固定顺序为
  owned identity → post metadata fingerprint → 稳定 post file digest → shadow/target
  预复验 → backend close → close 后稳定 post digest 复验 → 原子恢复 → verified cleanup。
- `rollback` payload 在无 executor 时显式返回 `CapabilityMissing`；既有 receipt 清理
  测试拆分为 Heartbeat/Close 覆盖与独立 rollback fail-closed 测试，确认 phase 仍为
  `Saved` 且 journal 数不变。
- 专项 `cargo test -p assistant-platform-windows save_helper_rollback -- --test-threads=1`：
  15 passed；payload/control rollback fail-closed 用例在 lib 与 helper binary 均通过。
- package 单线程测试全绿：lib 362 passed / 8 ignored，helper binary 41，sleeper 2，
  CDP 12，helper 集成 7，supervisor 集成 26，doctest 等全绿；`cargo test --workspace`
  全绿。host、Linux 与 macOS target clippy 通过（仅既有 unknown-lint warning）。
- 独立只读复审首轮报 2 个 P3（shadow 缺失/canonical path 负测、复杂度与行数 warning），
  修复后追加 P2（publish 后目标漂移时回退会误删目标）；已改为先验证 owned digest
  再允许删除并补目标漂移/owned failure/backup copy 回归，最终复核
  **No findings（P0–P3）**。
- Done evidence：实现 PR #1124 final checks 22/22 completed（21 success + 1 skipped，
  0 failed；push run `49972511039`、pull_request run `49972517520`），merge
  `601fb2d2349f249e5fe3152e4548002ee7fb8f86`；post-merge main CI `49974329572`
  success（10 success + 1 skipped，0 failed）。PR 首轮 Linux 非 canonical 路径与次轮 Windows
  8.3 短临时路径夹具假设分别由测试专用提交 `0363dc8` / `9179b98` 修正，产品实现未变。

### 4. DoD 逐条核对

- [x] shadow store 校验 retained shadow、目标 post digest、request/path 绑定并原子恢复 pre bytes。
- [x] rollback core 按固定顺序接入窄 backend，错误不返回成功且保留 shadow/journal 证据。
- [x] restore 失败仅在目标仍等于本次发布 pre digest 时回退；用户漂移/重现目标不被覆盖，
  backup copy fallback 保留冲突。
- [x] `rollback` payload 在无 executor 时明确 `CapabilityMissing`，phase/journal 不推进。
- [x] 新真实临时文件/fake backend 测试、package/workspace、三平台 clippy、fmt 与治理门禁全绿。
- [x] PR/CI/merge/post-merge main CI 完成（PR #1124 / merge `601fb2d` / main CI
  `49974329572`）。

### 5. 偏差

- 产品/契约偏差：none。复审发现的 P2/P3 均已修复，最终 No findings（P0–P3）。
- 工具通道偏差：本实现轮主线程 `shell_misuse=8`（均为 `bash` 字段），统一由项目
  hook/执行通道落到 PowerShell；其余 `exec_command` 均显式 `powershell`。
- 本卡未启动真实 Excel/COM：runtime/COM adapter 接线与人类在场验收归后续卡。

### 6. 更合理做法

- 把 rollback 校验与恢复放在 shadow store 私有子模块，保持原模块低于 600 行并复用
  store 的 request/path/shadow 绑定事实源。
- rollback 采用窄 backend 端口，先完成 identity/fingerprint/digest/shadow 复验再允许
  context 关闭，避免把 COM 指针或文件路径暴露给上层。
- 恢复采用同目录 synced temp、backup 与 hard-link publish；任何删除动作都先证明目标
  仍等于本次发布的 pre digest，用户漂移时保留 target 与 backup；非 hard-link 文件系统
  使用 create-new copy 回退。
- 在 runtime 未接线前让 `rollback` payload 返回 `CapabilityMissing`，并更新原有
  receipt 清理测试以反映真实 fail-closed 语义。

### 7. 遗留问题

- 下一卡需实现真实 `ExcelSaveHelperRollbackBackend`（verify identity/fingerprint、
  close workbook/runner），并把 `execute_save_helper_rollback` 与 `ValidatedSaveReceipt`
  接入 `ExcelSaveHelperRuntime`/`ControlSession`/`helper binary` 的 rollback→closing→
  shutdown/terminal 路径。
- 真实 Excel 单次与 10/10 save/restore、crash/hang 人类在场验收与 production surface 仍
  保持关闭。

### 8. 新增长期记忆

- 无；本卡证据记录在任务卡、platform README 与 LEDGER。

### 9. 给审阅者的关注点

- 重点审阅：任何 backend/文件系统失败是否都不返回 success 且保留 shadow；用户文件
  drift/重现在任何回退分支都不会被覆盖或删除；backup restore 在 hard-link 不可用
  时仍保住原文件；pre/post digest、metadata fingerprint、request/path/shadow 绑定
  是否完整；cleanup 是否只在 restored pre digest 精确匹配后发生；`rollback` payload
  未接线时是否 phase/journal 不变且显式 `CapabilityMissing`。
