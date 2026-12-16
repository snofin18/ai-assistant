# TASK-460 Excel save-helper COM runner scalar-save backend

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper COM backend adapter

---

## write scope

- `tasks/TASK-460-excel-save-helper-com-runner-backend.md`
- `crates/platform/windows/src/excel_com_runner_save_helper.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar_save_backend.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar_save_backend_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

为 TASK-459 的 `ExcelSaveHelperScalarSaveBackend` 增加 doc-hidden 的
`ExcelComRunner` adapter 与一个绑定 `ExcelWorkbookHandle` 的高层执行入口：复用现有
owned identity 校验、scoped range resolution、metadata fingerprint、closed scalar
write/Calculate/Value2+Formula readback、独立 Save 与 stable post-save file digest，
按 ADR-0120 顺序返回 path-free typed receipt。本卡仍不接 `ControlSession`、helper
binary、JSON/journal 或真实 Excel 启动。

## In scope

- 新增 doc-hidden `ExcelComRunnerSaveHelperScalarSaveBackend`：持有 `&ExcelComRunner`、
  `&ExcelWorkbookHandle` 与请求 canonical workbook path；逐项实现
  `ExcelSaveHelperScalarSaveBackend`：
  - `verify_owned_excel_identity` 先要求 handle canonical path 等于请求 canonical path，
    再调用 `ExcelComRunner::verify_ownership`；
  - `resolve_range` 调用现有 `resolve_save_helper_range_for_helper`；
  - `workbook_fingerprint` 调用现有 `fingerprint_workbook`；
  - `write_scalar` 调用现有 `write_save_helper_scalar_for_helper`；
  - `save_workbook` 调用现有 `save_workbook_for_save_helper`；
  - `read_stable_post_save_file_sha256` 对 handle 的 canonical path 调用现有
    `read_stable_workbook_file_sha256`；
  - `unix_time_seconds` 返回系统 UTC seconds，时钟倒退/错误显式失败。
- 新增 doc-hidden `ExcelComRunner::execute_save_helper_scalar_save_for_helper`：
  - 接收 request id、`ExcelSaveHelperScalarSaveRequest`、owned `ExcelWorkbookHandle`、
    调用方持有的 `ExcelSaveHelperShadowStore` 与 `(0,3s]` timeout；
  - 通过 TASK-459 `execute_save_helper_scalar_save` 执行完整顺序；
  - request id、timeout、request/handle path 绑定均在任何 runner 命令前 fail-closed；
  - 不返回或泄露 shadow 物理路径，不自动删除 shadow。
- 使用 fake `ExcelComBackend` 与真实临时 workbook/shadow 文件覆盖：
  - 成功顺序覆盖 verify ownership -> resolve -> metadata fingerprint -> shadow capture
    -> scalar write/readback -> Save -> stable post-save digest -> post fingerprint ->
    retained shadow re-read -> UTC timestamp；
  - canonical path 不一致、stale/foreign handle、runner backend failure 在任何后续步骤前
    停止并保留原 ErrorCode；
  - Save 前失败不调用 Save，shadow 保留；post-save digest 失败不返回 receipt；
  - 返回 receipt 与现有 TASK-459 字段一致且不泄露 shadow path 或 cell 正文。
- 更新 platform README、Stage 2、PLAN、README、LEDGER 的 Review 状态。

## Out of scope

- 不修改 `ControlSession`、`ScalarSaveExecutor`、`UnavailableScalarSaveExecutor`、
  `excel_save_helper_server.rs`、helper binary、CLI 参数、`HelperOptions`、JSON response、
  phase journal 或 production assembly。
- 不新增 shadow-root CLI/配置接入；shadow store 继续由调用方显式持有。
- 不启动真实 Excel，不进行 human-present COM 验收，不实现 rollback/cleanup。
- 不修改 TASK-459 orchestration 顺序、receipt 字段、ErrorCode、schema、公共 API、
  ToolBus、`tools.json`、依赖或 `Cargo.toml`/`Cargo.lock`。

## 必须遵守

1. ADR-0120 与 Accepted workflow spec 是唯一执行顺序与证据契约。
2. request/handle canonical path 绑定和 `(0,3s]` timeout 必须在首个 runner 命令前校验；
   不匹配返回 `VerifyFailed`，非法 request/timeout 保持 `ToolInvalidArgs`。
3. runner 的所有现有桥接命令只能在 worker 上执行；adapter 不保存 COM 指针、不绕过 worker。
4. 失败不得映射成其他 ErrorCode、不得在 Save 前失败后继续 Save、不得自动删除 shadow，
   不得在 post-save digest/fingerprint/shadow 失败时返回 receipt。
5. 模块保持 private/doc-hidden，production Tool surface 零变化。

## 验收

```powershell
cargo test -p assistant-platform-windows save_helper_scalar_save
cargo test -p assistant-platform-windows --lib
cargo test -p assistant-platform-windows --bin assistant-excel-save-helper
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

期望：adapter 与高层入口通过 fake COM backend + 真实临时 shadow 测试；既有 lib/bin、
三平台 clippy、fmt 与治理门禁全绿；不启动真实 Excel。

## DoD

- [x] adapter 完整实现 `ExcelSaveHelperScalarSaveBackend`，每个方法只复用现有窄 runner 命令。
- [x] 请求 id、timeout、request/handle canonical path 均在首个 runner 命令前 fail-closed。
- [x] 成功路径按 ADR-0120 顺序产生 typed receipt，receipt 不含 shadow path 或 cell 正文。
- [x] Save 前失败不 Save，失败保留原 ErrorCode 与 shadow，post 证据失败不返回 receipt。
- [x] fake COM backend + 真实临时 workbook/shadow 负测和顺序测试完整。
- [x] 专项、lib/bin、三平台 clippy、fmt 与治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 完成。

## 依赖

- ADR-0120 Accepted；TASK-456/TASK-457/TASK-458/TASK-459 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-460 Excel save-helper COM runner scalar-save backend
【目标】用 doc-hidden adapter 把 TASK-459 scalar-save orchestration 接到现有 ExcelComRunner 窄桥
【write scope】仅：本卡、save_helper adapter/测试与 mod 接线、platform README、Stage 2、PLAN、README、LEDGER
【铁律】request/timeout/path 首个 runner 命令前 fail-closed；错误码保持；失败不 Save、不生成 receipt、不删 shadow；receipt 不泄露正文或 shadow path
【禁止】不改 ControlSession/server/binary/CLI/shadow-root 配置/JSON/journal/rollback/依赖/schema/公共 API/production surface；不启动真实 Excel
【验收】save_helper_scalar_save 专项 + platform lib/bin + host/Linux/macOS clippy + fmt + hygiene/comments/card/doc/ref/ledger/diff
【依赖】ADR-0120 Accepted；TASK-456/457/458/459 Done
【疑问】无；ControlSession/JSON/journal 与真机验收归后续卡
```

### 2. 实施摘要

- 新增 doc-hidden `ExcelComRunnerSaveHelperScalarSaveBackend`，完整实现
  `ExcelSaveHelperScalarSaveBackend` 七个方法：owned identity、scoped range resolution、
  metadata fingerprint、closed scalar write/readback、独立 Save、handle canonical path 上的
  stable post-save digest 与系统 UTC seconds。
- `verify_owned_excel_identity` 先要求 owned handle 的 canonical path 与 request 保留的
  canonical path 精确一致，再调用 `ExcelComRunner::verify_ownership`；不一致返回
  `VerifyFailed` 且不发生任何 runner dispatch。
- 新增 doc-hidden `ExcelComRunner::execute_save_helper_scalar_save_for_helper`，继续通过
  TASK-459 `execute_save_helper_scalar_save` 校验 request id、timeout、selector/scalar、
  路径绑定与 ADR-0120 顺序；调用方显式持有 `ExcelSaveHelperShadowStore`，adapter 不保存
  COM 指针、不绕过 worker、不接触 shadow 物理路径。
- 使用 fake `ExcelComBackend` 与真实临时 workbook/shadow 文件新增 8 个入口级测试，覆盖
  成功顺序、canonical path mismatch、stale/foreign handle、空 request id/零 timeout、
  write 失败不 Save、Save 失败无 post 证据、post-save digest 超时/缺失，以及 receipt
  Debug 不泄露 cell 正文或物理 shadow root；成功事件顺序为
  `verify -> resolve -> fingerprint -> write -> save -> fingerprint`。
- 未修改 `ControlSession`、`ScalarSaveExecutor`、server、helper binary、CLI、JSON/journal、
  rollback 或 production surface。

### 3. 验收输出

- `cargo test -p assistant-platform-windows save_helper_scalar_save` → 25 passed、0 failed。
- `cargo test -p assistant-platform-windows --lib` → 323 passed、8 ignored、0 failed。
- `cargo test -p assistant-platform-windows --bin assistant-excel-save-helper` → 23 passed、
  0 failed。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；仅
  仓库既有 `clippy::assert_is_empty` unknown-lint warning。
- Linux/macOS target clippy → exit 0。
- `cargo fmt --all --check`、`git diff --check` → PASSED。
- `hygiene` → scanned=585，`0 error(s), 292 warning(s)`，PASSED；相对 TASK-459 基线未新增
  warning。`check-comments` → scanned=585，`0 error(s), 80 warning(s)`，PASSED。
- `card-check` → scanned=363，`0 error(s), 747 warning(s)`，PASSED；`docscan` →
  scanned_files=860，`0 error(s), 183 warning(s)`，PASSED；`refscan` →
  scanned_files=1491，`0 error(s), 0 warning(s)`，PASSED；`check-ledger` →
  `0 error(s), 0 warning(s)`，PASSED。
- 实现 PR #1116：push run `49712060373` 与 pull_request run `49712088431` 合计
  22/22 checks success；merge
  `8cf39b9ecfee8ad6cf980b08de5ce086939d9779`；post-merge main CI
  `49713884153` success。
- 独立审查首轮仅 2 个 P3 测试缺口（入口级 stale handle、receipt Debug 显式断言不含
  shadow root）；全部补齐后复审结论为 **No findings（P0–P3）**。

### 4. DoD 核对

- [x] adapter 完整实现 `ExcelSaveHelperScalarSaveBackend`，每个方法只复用现有窄 runner 命令。
- [x] 请求 id、timeout、request/handle canonical path 均在首个 runner 命令前 fail-closed。
- [x] 成功路径按 ADR-0120 顺序产生 typed receipt，receipt 不含 shadow path 或 cell 正文。
- [x] Save 前失败不 Save，失败保留原 ErrorCode 与 shadow，post 证据失败不返回 receipt。
- [x] fake COM backend + 真实临时 workbook/shadow 负测和顺序测试完整。
- [x] 专项、lib/bin、三平台 clippy、fmt 与治理门禁全绿。
- [x] PR #1116 CI、merge `8cf39b9` 与 post-merge main CI `49713884153` success 均完成。

### 5. 偏差

- 产品/契约偏差：none。独立审查首轮 2 个 P3 均为测试覆盖缺口，已补齐并复审确认无
  P0–P3。
- 工具通道偏差：本任务主线程显式 `exec_command` 的 shell 字段误填 `bash` 11 次，均由
  项目 `PreToolUse` hook 重写为 PowerShell 执行；Done 回填与最终收尾均显式使用
  `powershell`，最终计数为 11。
- 独立审查者 shell 字段偏差：首审 1 次（只读查询）、复审 0 次；均由项目 hook 重写为
  PowerShell。

### 6. 新增长期记忆

- 无；本任务边界与证据记录在任务卡、platform README 与 LEDGER。

### 7. 遗留问题

- 下一卡需把该 adapter 接到 `ControlSession::ScalarSaveExecutor`，为 helper 增加显式
  shadow-root 配置与调用方持有的 shadow store，并实现 receipt JSON、saved journal 与
  accepted response 同源。
- 真实 Excel COM scalar-save/human-present 验收仍须在 control loop、JSON/journal 完成且
  仍受 production gate 约束时单独执行；本卡未启动真实 Excel。

### 8. 给审阅者的关注点

优先审阅：request/handle canonical path 是否在首个 runner 命令前 fail-closed；adapter 是否
只复用现有 worker 桥而不持有 COM 指针；错误码是否原样保持且失败不继续 Save；post-save
digest 是否只读取 owned handle canonical path；receipt 是否不含 cell 正文或 shadow root；
fake COM 测试是否真正覆盖 stale/foreign handle 与 Save 前后失败阶段。
