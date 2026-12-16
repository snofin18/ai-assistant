# TASK-461 Excel save-helper receipt JSON and journal/response binding

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper receipt JSON and control response

---

## write scope

- `tasks/TASK-461-excel-save-helper-receipt-json-response.md`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar_save_receipt_json.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar_save_receipt_json_tests.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar_save.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper.rs`
- `crates/platform/windows/src/cdp/mod.rs`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_receipt.rs`
- `crates/platform/windows/src/excel_save_helper_control_response.rs`
- `crates/platform/windows/src/excel_save_helper_control_receipt_response_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_receipt_response_validation_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_receipt_test_support.rs`
- `crates/platform/windows/src/excel_save_helper_control_journal.rs`
- `crates/platform/windows/src/excel_save_helper_server.rs`
- `crates/platform/windows/src/excel_save_helper_control_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_execution_gate_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 ADR-0120 D3 与 workflow spec §6.3，为 `ExcelSaveHelperScalarSaveReceipt` 增加
doc-hidden exact JSON 编码，并把 `ScalarSaveExecutor` 返回的唯一 receipt JSON 绑定到
`ControlSession`、`saved` phase journal 与 `accepted` response：response 与 journal 必须
使用同一份 receipt，receipt id 必须等于 envelope request id；本卡不接真实 COM backend、
helper CLI 或 shadow-root 配置。

## In scope

- 新增 doc-hidden `encode_excel_save_helper_save_receipt_json`：
  - 输出 ADR-0120 D3 exact receipt object，不增加额外字段；
  - A1 `resolved_range` 含 `kind=a1`、结构化 `worksheet`、canonical `a1_address`、
    `rows`、`columns`、`cell_count`；
  - named range `resolved_range` 含 `kind=named_range`、原样 `name`、结构化 `scope`
    （workbook 或 worksheet/value）、canonical `a1_address` 与实际 metrics；
  - 输出全部 7 个 `sha256:<64 lowercase hex>` 字段、`scalar_kind`、
    `scalar_readback_verified`、`shadow_id` 与 `saved_at_utc`；
  - 不输出 shadow 物理路径、cell 正文或额外字段。
- `cdp/mod.rs` 仅将既有纯 JSON 构造 `pub(crate)` helper 的可见性从 test-only 扩到
  Windows 生产目标；不改 JSON 行为、公共 API或依赖。
- `ScalarSaveExecutor` 改为接收 `request_id` 并返回 receipt JSON string；`Unavailable`
  仍返回 `CapabilityMissing`。
- `ControlSession::accept` 在 `execute_scalar_save` 成功后解析并校验 receipt exact shape，
  要求 `receipt_id == envelope.request_id`、`workbook_path` 等于 bound path、
  `scalar_readback_verified=true`、所有 fingerprint 形态有效、
  `shadow_file_sha256 == pre_file_sha256` 与 metrics 一致；错误返回 `VerifyFailed`。
- `saved` phase journal 写入同一份校验后 `save_receipt`；其他 phase journal 不携带
  `save_receipt`。response 组装抽取为 `ControlSession` 私有 helper，并仅对
  `execute_scalar_save` 成功响应插入同一份 `save_receipt`；journal/response 共用 clone
  自同一个已校验 `JsonValue`。
- 使用 typed receipt fixture + fake `ScalarSaveExecutor` 覆盖 A1/named-range JSON exact
  形状、determinism、无泄露；控制层覆盖 saved journal 与 response receipt 字节/结构
  同源、错误 receipt id/workbook path/fingerprint/metrics同意时 `VerifyFailed` 且不推进
  phase/不发布 journal、非 saved phase 不带 receipt。
- 更新 platform README、Stage 2、PLAN、README、LEDGER 的 Review 状态。

## Out of scope

- 不修改 `WindowsWritableWorkbookOpen`、helper binary、`HelperOptions`/CLI、shadow-root
  参数或 `ControlSession::new_for_process` 的真实 executor 注入；`UnavailableScalarSaveExecutor`
  仍为 production helper 默认实现。
- 不启动真实 Excel，不调用真实 COM，不进行 human-present 验收，不实现 rollback/cleanup。
- 不修改 `ExcelSaveHelperScalarSaveReceipt` 字段/顺序/receipt 构造、TASK-459/460
  orchestration 顺序或 backend adapter。
- 不新增 ErrorCode、schema、依赖、公共模型接口、ToolBus、`tools.json`、assembly、
  rollback、`Cargo.toml` 或 `Cargo.lock` 改动。

## 必须遵守

1. ADR-0120 D3 与 workflow spec §6.3 是 receipt JSON、`saved` journal 和 response 的唯
   一契约。
2. response 与 journal 必须同源：只编码 typed receipt 一次，校验一次，再把同一
   `JsonValue` 写入 journal 与 response；不得分别拼装。
3. `receipt_id` 必须等于 envelope `request_id`；不一致、形态错、fingerprint 无效或
   `shadow_file_sha256 != pre_file_sha256` 必须 `VerifyFailed`，不得发布 saved journal
   或返回 accepted response。
4. `save_receipt` 只出现在 `saved` phase journal 与成功 `execute_scalar_save` response；
   其他 phase/控制关闭响应不得携带。
5. 模块保持 doc-hidden/private，production Tool surface 与真实 helper COM 行为零变化。

## 验收

```powershell
cargo test -p assistant-platform-windows save_helper_scalar_save
cargo test -p assistant-platform-windows excel_save_helper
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

期望：typed receipt JSON exact 形状、fake executor 同源 journal/response、错误绑定负测及
既有 control/helper 测试全绿；不启动真实 Excel。

## DoD

- [x] receipt JSON encoder 覆盖 A1/named range exact 形状且无额外字段、cell 正文或 shadow 路径。
- [x] `ScalarSaveExecutor` 接收 request id 并返回 receipt JSON；unavailable executor 行为不变。
- [x] `ControlSession` 在推进 Phase 前校验 receipt 绑定/形态/指纹/metrics，失败为 `VerifyFailed`。
- [x] `saved` journal 与 execute_scalar_save accepted response 使用同一份 receipt；其他 phase 不带。
- [x] typed receipt + fake executor 正负测试完整，既有 control/journal/server 测试通过。
- [x] 专项、lib/bin、三平台 clippy、fmt 与治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 完成。

## 依赖

- ADR-0120 Accepted；TASK-459/TASK-460 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-461 Excel save-helper receipt JSON and journal/response binding
【目标】把 typed scalar-save receipt 精确编码并让 same validated JSON 同时驱动 saved journal 与 accepted response
【write scope】仅：本卡、receipt JSON encoder/tests、control receipt/response/journal/server 与 tests、cdp(crate) helper 可见性、platform README、Stage 2、PLAN、README、LEDGER
【铁律】请求 id/路径/selector/scalar 错绑 fail-closed；exact fields 与 canonical A1/metrics；失败不推进 phase、不写 saved journal；其他 phase 不泄露 receipt；不伪造/不放宽门禁
【禁止】不接真实 COM/ControlSession production executor/helper CLI shadow-root；不改 ToolBus/tools.json/assembly/rollback/依赖/schema/ErrorCode；不启动真实 Excel
【验收】save_helper_scalar_save + excel_save_helper + platform lib/bin + 三平台 clippy + fmt/hygiene/comments/card/doc/ref/ledger/diff
【依赖】ADR-0120 Accepted；TASK-459/TASK-460 Done
【疑问】无；真实 helper 运行时接线与 human-present Excel 验收归下一卡
```

### 2. 实施摘要

- 新增 doc-hidden `encode_excel_save_helper_save_receipt_json`，输出 ADR-0120 D3 exact
  14-field receipt object；A1/ordinal 与 named-range/worksheet/workbook scope 使用结构化
  JSON，全部 7 个 digest 字段保持 `sha256:<64 lowercase hex>`，不输出 shadow path、cell
  正文或额外字段。
- `cdp/mod.rs` 仅把既有 `encode/object/string/unsigned` `pub(crate)` helper 从 test-only
  扩到 Windows 生产目标；无公共 API、行为或依赖变化。
- `ScalarSaveExecutor::execute_scalar_save` 增加 `request_id` 参数并改为返回 receipt JSON
  string；`UnavailableScalarSaveExecutor` 仍返回 `CapabilityMissing`。
- control receipt validator 接收 `expected_request_id + &ControlPayload + bound path`：
  校验 exact root/嵌套字段、真实 request workbook path、request scalar kind、7 个
  fingerprint、shadow/pre equality、shadow id、saved time；按请求 selector 重建并逐字
  比较 canonical A1 地址，解析 `$A$1`/`$A$1:$B$2` 反算 rows/columns/cell_count，拒绝
  非 canonical/单格冒号/多分隔符/零值/越界/>4096 cells，并绑定 A1 worksheet name/ordinal、
  named-range name/scope 与 1..=255 无 NUL 名称。
- receipt 校验失败统一返回 `VerifyFailed`，发生在 journal publish 与 phase 更新前；
  `accept` 入口清空旧 `last_save_receipt`，失败不推进 phase、不发布 saved journal、不保留
  receipt。
- 校验通过后保存单一 typed `ValidatedSaveReceipt`；`saved` phase journal 与 accepted
  response 都由该 typed 源确定性渲染，并以 journal fixture 等价与真实
  `assistant-ipc` payload exact 测试锁住字段。`DRIFT-461-1` 记录为遵守更高优先级
  `handle_discipline` 禁词门禁而放弃 self-authored single-`JsonValue` / wire JSON
  roundtrip；其他 phase 与 control-closed response 不携带 receipt。
- 新增请求错绑、malformed/non-object/重复键、根/嵌套字段、fingerprint/shadow/metrics、
  非 canonical 地址、selector/scalar/path、named+ordinal roundtrip、saved 后
  Heartbeat/Close/Rollback 不泄露旧 receipt、typed encoder→control validator roundtrip，
  以及真实 `LocalControlPayload` A1 name/ordinal、named workbook/worksheet、无 receipt
  的 journal/response 全字段等价测试。

### 3. 验收输出

- `cargo test -p assistant-platform-windows save_helper_scalar_save` → 29 passed、0 failed。
- `cargo test -p assistant-platform-windows excel_save_helper` → lib 87 passed，helper bin
  32 passed，binary integration 6 passed，0 failed。
- `cargo test -p assistant-platform-windows --lib` → 338 passed、8 ignored、0 failed。
- `cargo test -p assistant-platform-windows --bin assistant-excel-save-helper` → 34 passed、
  0 failed。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings`、Linux/macOS
  target clippy → exit 0；仅仓库既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo fmt --all --check`、`hygiene` → scanned=592，`0 error(s), 292 warning(s)`，
  PASSED；warning 与 TASK-460 基线持平，无新增 warning。
- `check-comments` → scanned=592，`0 error(s), 80 warning(s)`，PASSED；
  `card-check` → scanned=364，`0 error(s), 756 warning(s)`，PASSED；
  `docscan` → scanned_files=861，`0 error(s), 183 warning(s)`，PASSED；
  `refscan` → scanned_files=1499，`0 error(s), 0 warning(s)`，PASSED；
  `check-ledger` → `0 error(s), 0 warning(s)`，PASSED；`git diff --check` → PASSED。
- 独立复审首轮发现两个 P3（payload 与 journal 全字段等价覆盖不足；DRIFT 模板字段
  不完整），均已修复；复核结论 **No findings（P0–P3）**。前一轮 P1/P2/P3 修复保持。
- PR #1118 checks 22/22 completed（push run `49739366010`、pull_request run
  `49739375648`：21 success + 1 skipped，0 failed）；merge
  `506fe5b8a99ccb5b9d2e260ad80ece932b106186`；post-merge main CI `49741545699`
  success（10 success + 1 skipped，0 failed）。

### 4. DoD 核对

- [x] receipt JSON encoder 覆盖 A1/named range exact 形状且无额外字段、cell 正文或 shadow 路径。
- [x] `ScalarSaveExecutor` 接收 request id 并返回 receipt JSON；unavailable executor 行为不变。
- [x] `ControlSession` 在推进 Phase 前校验 receipt 绑定/形态/指纹/metrics，失败为 `VerifyFailed`。
- [x] `saved` journal 与 execute_scalar_save accepted response 由同一 typed receipt 确定性渲染；其他 phase 不带。
- [x] typed receipt + fake executor 正负测试完整，既有 control/journal/server 测试通过。
- [x] 专项、lib/bin、三平台 clippy、fmt 与治理门禁全绿。
- [x] PR #1118 CI、merge `506fe5b` 与 post-merge main CI `49741545699` success 均完成。

### 5. 偏差

```text
DRIFT-461-1
触发器：#8（任务卡自拟规则与更高优先级 AGENTS/handle_discipline 门禁矛盾）
现象：本卡 §必须遵守 2 自拟“只编码一次并共享同一 JsonValue”；把该值送入 assistant-ipc 需经 WireMessage::from_json 之类的 wire roundtrip，而 platform src 的 handle_discipline 门禁禁止这类 token，CI 失败
影响：不能同时满足自拟 shared-JsonValue 与 AGENTS.md/门禁；若不收敛只能改公共 IPC API 或放宽门禁，均超出本卡范围
我的建议：按 AGENTS.md 优先级保持门禁不变，改为单一 typed ValidatedSaveReceipt 作为唯一校验来源，journal 与 response 从同一 typed 源确定性渲染，并用全字段等价与真实 assistant-ipc payload 测试锁定
已停止的工作：原 WireMessage::from_json wire roundtrip 实现；已改用结构构造 LocalControlPayload
需要人类裁决：否（按 AGENTS.md 优先级直接收敛，不放宽门禁、不改公共 API）
```
- 产品/契约偏差：除 `DRIFT-461-1` 外 none。前一轮独立审查 P1/P2/P3 修复保留；本轮
  独立复审首轮两个 P3 已修复，复核 No findings（P0–P3）。
- 内部可见性：`cdp/mod.rs` 仅扩展现有纯 JSON `pub(crate)` helper 到 Windows 生产目标，
  未扩大 crate/public API；control/server 私有模块内 `pub` 也不对外导出。
- 工具通道偏差：本任务主线程显式 `exec_command` 的 shell 字段误填 `bash` 17 次，均由
  项目 `PreToolUse` hook 重写为 PowerShell 执行；Done 回填与最终收尾均显式使用
  `powershell`，最终计数为 17。
- 独立审查者 shell 字段偏差：本轮初审与复核均 0 次，全部显式 `powershell`。
- response payload 测试直接经 `assistant-ipc::LocalControlPayload::new` 与集合推导构造
  真实 payload，未新增可序列化类型、未引入禁词，也未增加卡外源文件。

### 6. 新增长期记忆

- 无；本卡契约、实现边界与审查处理记录在任务卡、platform README 与 LEDGER。

### 7. 遗留问题

- 下一卡需把 TASK-460 real COM adapter 与 `ExcelSaveHelperShadowStore` 接入 helper 私有
  runtime，让 `WindowsWritableWorkbookOpen` 与 `ScalarSaveExecutor` 共享同一 open runner/
  handle，并为 `HelperOptions`/helper binary 增加显式 shadow-root 配置，替换
  `UnavailableScalarSaveExecutor`；之后再进行 human-present 真实 Excel 单次/重复 save 验收。
- 本卡仍不实现 rollback、shadow cleanup、production recovery registration、ToolBus、
  `tools.json` 或 assembly，也未启动真实 Excel。

### 8. 给审阅者的关注点

优先审阅：receipt encoder exact shape 与 validator 是否真正同构；validator 是否绑定
envelope request_id、request path、selector、scalar、worksheet/scope 和 canonical A1
address/metrics；失败是否在 journal/phase 前；journal/response 是否都由同一 typed
`ValidatedSaveReceipt` 确定性渲染且全字段等价；`DRIFT-461-1` 是否合理解决
`handle_discipline` 冲突且未放宽门禁；新增 payload 全字段等价测试是否覆盖 A1
name/ordinal、named workbook/worksheet 与无 receipt 分支。
