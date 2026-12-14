# TASK-454 Excel save-helper scalar-save payload parser

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper control payload

---

## write scope

- `tasks/TASK-454-excel-scalar-save-payload-parser.md`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload.rs`
- `crates/platform/windows/src/excel_save_helper_control_payload_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 Accepted ADR-0120，为 Excel save-helper 的 `execute_scalar_save` 增加 exact typed payload
parser 与 session 绑定校验；只验证并传递不可信输入，不执行 COM、save、shadow 或 receipt。

## In scope

- 解析 exact `operation/workbook_path/selector/scalar` 字段，不再让
  `execute_scalar_save` 落入 `ControlPayload::Other`。
- 支持 named-range workbook/worksheet scope 与 A1 worksheet name/ordinal。
- 校验 1-based inclusive Excel bounds、4096-cell、255-byte names、scalar 类型、finite number、
  非空 bounded text、NUL 与公式伪装。
- 在相位转换和 journal 发布前校验 payload workbook path 与 bound session 逐字一致。
- 增加正向、边界和负向测试，证明 malformed/drifted payload 不推进状态、不发布 journal。
- 更新 platform README 与 Stage 2/PLAN/README/LEDGER 状态。

## Out of scope

- 不实现 selector/name 的真实 COM 解析，不验证 named range 的实际 bounds/cell count。
- 不实现 scalar 写入、`Calculate`、`Value2/Formula` readback、Save、shadow、fingerprint、
  file digest、journal receipt 或 rollback。
- 不启动 Excel/真实工作簿，不接 production control loop、ToolBus、`tools.json`、rollback 或
  assembly。
- 不新增依赖、ErrorCode、公共 API、IPC/schema 版本或 production Tool。

## 必须遵守

1. ADR-0120 与 Accepted workflow spec 是唯一 schema 来源，不自行扩展字段或默认值。
2. payload 必须 exact；未知、缺失、重复（JSON parser 已拒绝）、错误 kind 或越界均
   `ToolInvalidArgs`。
3. 所有校验必须发生在相位转换、journal 发布和任何后续副作用之前。
4. `workbook_path` 必须与 `start_session` 绑定的 canonical local absolute `.xlsx` 路径一致。
5. named-range 的实际 bounds 留到 COM 实现卡；本卡不得宣称已解析真实范围。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_control
cargo test -p assistant-platform-windows --lib
cargo test -p assistant-platform-windows --bin assistant-excel-save-helper
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo fmt --all --check
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-comments
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- check-ledger
git diff --check
```

期望：专项矩阵覆盖 A1/named-range/scalar/session drift，全部通过；malformed/drifted payload
保持原 phase 和 journal 不变；production surface 零变化。

## DoD

- [ ] `execute_scalar_save` 使用 exact typed `ControlPayload` variant。
- [ ] A1 与 named-range scope 的字段、bounds、name 和 cell 上限均 fail-closed。
- [ ] blank/boolean/finite-number/non-empty-bounded-text scalar 均按 ADR-0120 校验。
- [ ] payload workbook path 在状态推进前绑定 session。
- [ ] malformed/drifted payload 不推进 phase、不新增 journal。
- [ ] README/Stage 2/PLAN/README/LEDGER 同步真实状态。
- [ ] 本地门禁、PR/CI、merge 与 post-merge main CI 完成。

## 依赖

- ADR-0120 Accepted；TASK-453 Done。
- ADR-0113/0114/0115/0116/0117/0118 Accepted。
- TASK-434/435/436/437/438/442/443/444/450 已完成真实 helper-owned open 与 recovery 基础。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-454 Excel save-helper scalar-save payload parser
【目标】把 Accepted ADR-0120 的 execute_scalar_save 输入落成 exact typed parser 与 session 绑定
【write scope】仅：本卡、platform helper control 三个源码/测试文件、platform README、Stage 2、PLAN、README、LEDGER
【铁律】不可信 payload 先 exact 校验；校验先于状态与副作用；named-range 实际 bounds 留给 COM；零 production surface
【禁止】不写 COM/Excel/Save/shadow/fingerprint/receipt/rollback；不改 ToolBus/tools.json/assembly；不加依赖/API/schema
【验收】helper control 专项 + lib/bin + clippy/fmt + hygiene/comments/card/doc/ledger/diff
【依赖】ADR-0120 Accepted；TASK-453 Done；ADR-0113..0118 Accepted
【疑问】无；按 Accepted schema 实现纯 parser，不宣称真实 range/COM 已完成
```

### 2. 实施摘要

- `ControlPayload` 新增 `ExecuteScalarSave` typed variant，并定义 closed selector/scalar 子类型。
- 支持 named-range workbook/worksheet scope 与 A1 worksheet name/ordinal；A1 校验 1-based
  Excel bounds、非倒置区间和 4096-cell 上限。
- scalar 只接受 blank、boolean、finite number、非空且不超过 256 KiB 的 text；text 拒绝 NUL
  和带 default-ignorable/空白前缀的 `= + - @` 公式伪装。
- `ControlSession::accept` 在相位转换和 journal 发布前，将 payload `workbook_path` 与
  `start_session` bound path 逐字校验；失败保持原 phase/journal。
- 新增外置 payload 专项测试文件，避免继续扩大 844 行的既有 control 测试文件。

### 3. 验收输出

- `cargo test -p assistant-platform-windows excel_save_helper_control` → lib 19 passed、bin
  19 passed，0 failed。
- `cargo test -p assistant-platform-windows --lib` → 256 passed、8 ignored、0 failed。
- `cargo test -p assistant-platform-windows --bin assistant-excel-save-helper` → 21 passed，
  0 failed。
- `cargo test --workspace` → exit 0，全部 package/doc-test 0 failed；其中 xtask 587 passed。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；仅保留
  仓库既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo fmt --all --check` → PASSED。
- `cargo run -q -p xtask -- hygiene` → `0 error(s), 291 warning(s)`，PASSED；本卡未新增 warning。
- `cargo run -q -p xtask -- check-comments` → `0 error(s), 80 warning(s)`，PASSED。
- `cargo run -q -p xtask -- card-check` → `0 error(s), 693 warning(s)`，PASSED。
- `cargo run -q -p xtask -- docscan` → `0 error(s), 183 warning(s)`，PASSED。
- `cargo run -q -p xtask -- check-ledger` → `0 error(s), 0 warning(s)`，PASSED。
- `git diff --check` → 无输出，PASSED。
- PR #1081 checks 11/11 success；merge
  `d53738ad6f1ebc6e82d0452ce794d9b27cf65145`；post-merge main CI `49227996082`
  success。

### 4. DoD 核对

- [x] `execute_scalar_save` 使用 exact typed `ControlPayload` variant。
- [x] A1 与 named-range scope 的字段、bounds、name 和 cell 上限均 fail-closed。
- [x] blank/boolean/finite-number/non-empty-bounded-text scalar 均按 ADR-0120 校验。
- [x] payload workbook path 在状态推进前绑定 session。
- [x] malformed/drifted payload 不推进 phase、不新增 journal。
- [x] README/Stage 2/PLAN/README/LEDGER 已同步 Review 状态。
- [x] PR #1081 checks 11/11、merge 与 post-merge main CI `49227996082` 均完成。

### 5. 偏差

- none。本卡是 private control payload parser，不是 COM/save 实现。

### 6. 新增长期记忆

- 无；实现边界已记录在 platform README、本卡与 LEDGER，未产生跨模块长期事实。

### 7. 遗留问题

named-range 实际 COM bounds 复验、shadow/receipt/file digest 与真实 save 仍归后续实现卡。

### 8. 给审阅者的关注点

优先审阅 exact field one-of、1-based/cell-count 边界、formula-like text 判定，以及失败时
phase/journal 是否保持不变。
