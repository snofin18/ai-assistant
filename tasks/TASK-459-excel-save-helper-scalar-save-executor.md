# TASK-459 Excel save-helper scalar-save executor orchestration

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper scalar-save orchestration

---

## write scope

- `tasks/TASK-459-excel-save-helper-scalar-save-executor.md`
- `crates/platform/windows/src/excel_com_runner_save_helper.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar_save.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar_save_types.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar_save_tests.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar_save_failure_tests.rs`
- `crates/platform/windows/src/excel_save_helper_shadow.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 Accepted ADR-0120 与 workflow spec，在 private save-helper 内增加 doc-hidden 的
scalar-save executor 编排核心：通过窄 backend 端口复用 range resolution、metadata
fingerprint、shadow capture、closed scalar write/Calculate/row-major Value2+Formula readback、
独立 Save 与 stable post-save digest，返回 path-free 的 typed save receipt 证据。
本卡先用 fake backend 与真实临时 shadow store 证明顺序和失败语义，不接
`ControlSession`、helper binary、JSON response/journal 或真实 Excel COM。

## In scope

- 新增 `ExcelSaveHelperScalarSaveRequest`：校验 canonical local `.xlsx` workbook path、
  closed selector 与 closed scalar；非法输入在任何 backend 调用前返回 `ToolInvalidArgs`。
- 新增 doc-hidden `ExcelSaveHelperScalarSaveBackend` 端口：
  verify owned Excel identity、resolve selector、read metadata fingerprint、
  write scalar + Calculate + read Value2/Formula、Save、read stable post-save digest 与
  helper UTC time；不接收任意 COM member、formula、array/object cells 或 Host COM 对象。
- 新增 `ExcelSaveHelperScalarSaveReceipt` 与结构化 receipt range：
  `receipt_id`、`workbook_path`、A1/字母命名范围信息与 canonical `a1_address`、
  `rows`/`columns`/`cell_count`、`scalar_kind`、`scalar_readback_verified=true`、
  metadata fingerprint before/after、pre/post file SHA-256、`shadow_id`、
  `shadow_file_sha256`、`value2_sha256`、`formula_sha256`、`saved_at_utc`。
  所有 digest/fingerprint 必须是 `sha256:<64 lowercase hex>`；receipt 不携带单元格正文。
- 新增 `execute_save_helper_scalar_save`：严格按
  validate input -> verify identity -> resolve range -> pre metadata fingerprint ->
  shadow capture -> write/Calculate/read Value2+Formula -> scalar readback verification ->
  Save -> stable post-save file digest -> post metadata fingerprint -> retained shadow
  复验 -> timestamp -> receipt 顺序执行。
- scalar readback 校验每个 row-major cell：blank 的 Value2 与 Formula 必为空；
  boolean 精确匹配；number 为 finite 且与请求 f64 精确相等；text 的 Value2 类型与文本
  精确等于请求值。失败在 Save 前返回 `VerifyFailed`。
- canonical row-major readback digest 必须校验快照 mode、rows/columns/cell_count 与
  每个 cell 的 `(row, column)` 顺序，再对 mode/address/dimensions/type/text 的确定性材料
  计算 `sha256:<64hex>`；不得按输入顺序或字符串拼接猜测。
- fake backend 测试覆盖成功事件顺序、真实 shadow capture 发生在 write 前、A1 与
  named-range receipt、readback 正负矩阵、invalid input 零 dispatch、每个阶段错误码原样
  保留且失败后不继续 Save/读回、post digest/fingerprint/shadow 失败不产生 receipt。
- 更新 platform README、Stage 2、PLAN、README、LEDGER 的 Review 状态。

## Out of scope

- 不修改 `ControlSession`、`ScalarSaveExecutor`、`UnavailableScalarSaveExecutor`、
  `excel_save_helper_server.rs`、helper binary、phase journal JSON 或 control response；
  本卡的 typed receipt 尚未序列化为 `save_receipt` JSON，也不发布 saved journal。
- 不启动真实 Excel，不调用真实 COM，不装配 `WindowsWritableWorkbookOpen`，不执行
  rollback、cleanup 或 human-present 真机验收。
- 不新增依赖、ErrorCode、schema、公共模型接口或 `Cargo.toml`/`Cargo.lock` 改动；
  不开放 ToolBus、`tools.json` 或 production assembly。

## 必须遵守

1. ADR-0120 与 Accepted workflow spec 是执行顺序、scalar readback 与 receipt 字段的唯一
   来源。
2. 所有输入校验、request-id 校验与 `(0,3s]` post-save digest timeout 校验必须在首个
   backend 副作用前 fail-closed。
3. 失败路径不得静默吞错、不得映射成其他 ErrorCode、不得在 Save 前失败后继续 Save；
   已创建 shadow 不得自动删除。
4. metadata fingerprint、range readback digest 与 file digest 三层证据不得混写或伪造。
5. digest/fingerprint 字段只暴露 `sha256:<64 lowercase hex>`，receipt 不泄露 shadow
   物理路径或单元格全文。
6. 模块保持 private/doc-hidden，production Tool surface 零变化。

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

期望：executor 编排、receipt 形状、三类 digest、scalar readback 与所有 fail-closed
路径全绿；ripple 到既有 lib/bin 与三平台 clippy；不启动真实 Excel。

## DoD

- [x] request 在 backend 前校验 request id、canonical local `.xlsx`、selector、scalar 与
  `(0,3s]` timeout。
- [x] executor 按 ADR-0120 顺序执行，并验证 Save 前 shadow 已存在、任何失败立即停止。
- [x] scalar readback 对 blank/boolean/number/text 每个 cell 精确校验；blank/formula
  与错误类型 fail-closed。
- [x] canonical row-major Value2/Formula digest 确定性、校验形状/模式/坐标且格式为
  `sha256:<64hex>`。
- [x] typed receipt 包含全部 ADR-0120 字段，receipt id 等于 request id，不暴露 shadow
  path 或 cell 正文；post shadow 复验所需字段来自 retained shadow。
- [x] fake backend + 真实临时 shadow store 覆盖成功顺序、A1/named range、全阶段错误与
  零 dispatch 负测。
- [x] 专项、lib/bin、三平台 clippy、fmt 与治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 完成。

## 依赖

- ADR-0120 Accepted；TASK-454/TASK-456/TASK-457/TASK-458 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-459 Excel save-helper scalar-save executor orchestration
【目标】用私有 backend 端口编排 ADR-0120 scalar-save 顺序并返回 typed receipt 证据
【write scope】仅：本卡、save-helper 编排源码与测试、shadow request-id 包装、platform README、Stage 2、PLAN、README、LEDGER
【铁律】输入先校验；顺序固定不跳过；错误码原样保留；三层 digest 不混写；receipt 不泄露正文与 shadow path
【禁止】不改 ControlSession/server/binary/journal/JSON response；不启动真实 Excel；不接 COM/ToolBus/tools.json/assembly/rollback；不改依赖/ErrorCode/schema
【验收】save_helper_scalar_save 专项 + platform lib/bin + host/Linux/macOS clippy + fmt + hygiene/comments/card/doc/ref/ledger/diff
【依赖】ADR-0120 Accepted；TASK-454/456/457/458 Done
【疑问】无；real backend 装配与 human-present Excel 验收归后续卡
```

### 2. 实施摘要

- 新增 doc-hidden `ExcelSaveHelperScalarSaveRequest`、`ExcelSaveHelperScalarSaveBackend`、
  `ExcelSaveHelperSaveRange` 与 `ExcelSaveHelperScalarSaveReceipt`，严格区分 request、
  backend 端口、结构化 resolved-range evidence 与 path-free receipt；request 只保存
  `validate_workbook_path` 返回的 canonical local `.xlsx` 路径。
- `execute_save_helper_scalar_save` 在首个 backend 调用前校验 request id、`.xlsx` 路径、
  selector、scalar 与 `(0,3s]` timeout；随后依次执行 owned identity 验证、selector 解析、
  resolved metrics/aggregate bound 校验、pre metadata fingerprint、真实 shadow capture、
  closed scalar write/Calculate/Value2+Formula readback、scalar 精确校验、canonical
  row-major readback digest、独立 Save、stable post-save file digest、post metadata
  fingerprint、retained shadow 复验、helper UTC timestamp 与 typed receipt 构造。
- scalar 校验对范围中每个 cell 要求：blank 的 Value2/Formula 均空；boolean 为精确
  `true`/`false`；number 为 finite 且与请求 f64 精确相等（使用 `partial_cmp` 的精确等值
  语义，不使用容差）；text 为精确文本且 Value2 类型为 Text，同时 Formula snapshot
  必须是普通 Text 且不得呈现 `= +/-/@` 公式前缀。失败在 Save 前返回 `VerifyFailed`。
- canonical readback digest 先校验 mode、dimensions、cell count 与每个 cell 的 exact
  row-major `(row, column)` 顺序，再对 domain/mode/address/dimensions/type/length-prefixed
  text 计算 `sha256:<64 lowercase hex>`；Value2/Formula snapshot address 必须与 resolved
  canonical address 严格相等；receipt 只含 digest/count/metadata，不含 cell 正文或
  shadow 物理路径。
- Save 后通过新增 crate-private `ExcelSaveHelperShadowStore::verify_retained` 重新读取
  真实 shadow 文件并校验 digest/byte count/request binding，而不是读取内存缓存；shadow
  被删除、截断或篡改时返回 `VerifyFailed` 并保留 evidence。
- 新增真实临时 shadow store 与 fake backend 测试，覆盖成功事件顺序、shadow 先于 write、
  A1/named-range、blank/boolean/number/text、canonical path、text formula 误解释、非法
  lowercase address、Save 后 shadow 删除/篡改、invalid input 零 dispatch、range mismatch、
  aggregate bound、readback mismatch、非 row-major、bad digest shape、shadow capture
  失败及各阶段错误码保留与停止条件；shadow 在任何非人为删除失败后均保留。
- 新增 `validate_save_helper_request_id` crate-private 包装复用 TASK-457 校验；
  `ControlSession`、server、helper binary、COM backend、JSON receipt、journal 与 production
  surface 均未改动。

### 3. 验收输出

- `cargo test -p assistant-platform-windows save_helper_scalar_save` → 17 passed、
  0 failed（其余 test target 为 0 matched）；覆盖成功编排、receipt 与失败路径。
- `cargo test -p assistant-platform-windows --lib` → 315 passed、8 ignored、0 failed。
- `cargo test -p assistant-platform-windows --bin assistant-excel-save-helper` → 23 passed、
  0 failed。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；
  仅保留仓库既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings`
  → exit 0。
- `cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings`
  → exit 0。
- `cargo fmt --all --check` → PASSED。
- `cargo run -q -p xtask -- hygiene` → scanned=582，`0 error(s), 292 warning(s)`，
  PASSED；相对 291 基线新增 1 条测试文件 746 行 file-too-long 建议 warning，低于 900
  硬上限。
- `cargo run -q -p xtask -- check-comments`、`card-check`、`docscan`、`refscan`、
  `check-ledger`、`git diff --check` → PASSED。
- 独立审查首轮发现 1 P1 + 3 P2，全部修复并补负测；第二轮复审结论为
  **No findings（P0–P2）**。
- 实现 PR #1114：push run `49700982320` 与 pull_request run `49701028687` 均为
  11/11 success；PR rollup 22/22、`MERGEABLE`/`CLEAN`；merge
  `504f3c81af8e44ca711ddf61abf8b82218a0fa67`；post-merge main CI
  `49703259028` success（10 success + 1 skipped，0 failed）。

### 4. DoD 核对

- [x] request 在 backend 前校验 request id、canonical local `.xlsx`、selector、scalar 与
  `(0,3s]` timeout。
- [x] executor 按 ADR-0120 顺序执行，并验证 Save 前 shadow 已存在、任何失败立即停止。
- [x] scalar readback 对 blank/boolean/number/text 每个 cell 精确校验；blank/formula
  与错误类型 fail-closed。
- [x] canonical row-major Value2/Formula digest 确定性、校验形状/模式/坐标且格式为
  `sha256:<64hex>`。
- [x] typed receipt 包含全部 ADR-0120 字段，receipt id 等于 request id，不暴露 shadow
  path 或 cell 正文；post shadow 复验所需字段来自 retained shadow。
- [x] fake backend + 真实临时 shadow store 覆盖成功顺序、A1/named range、全阶段错误与
  零 dispatch 负测。
- [x] 专项、lib/bin、三平台 clippy、fmt 与治理门禁全绿。
- [x] PR #1114 CI、merge `504f3c8` 与 post-merge main CI `49703259028` success 均完成。

### 5. 偏差

- 产品/契约偏差：独立审查首轮报告 1 P1 + 3 P2，均已修复并补负测：Save 后真实重读 shadow；
  request 保存 canonical workbook path；text Formula 禁止公式解释；readback address 严格
  canonical。同一审查者复审确认全部关闭且无新增 P0–P2。
- 测试文件 `excel_com_runner_save_helper_scalar_save_tests.rs` 833 行，低于 gov §5.4
  900 行硬上限但高于 600 行建议值，产生 1 条既有 file-too-long warning；生产文件均已拆分
  低于 600 行。
- 工具通道偏差：本会话主线程显式 `exec_command` 的 shell 字段误填 `bash` 8 次，均由
  项目 `PreToolUse` hook 重写为 PowerShell 执行；其中 2 次发生在 Done 回填后的下一步
  只读预读，因此以 8 作为最终审计计数。
- 独立审查者 shell 字段偏差：首审 2 次、复审 0 次；均由项目 hook 重写后以 PowerShell
  执行。

### 6. 新增长期记忆

- 无；本卡的摘要口径与边界记录在任务卡、platform README 与 LEDGER。

### 7. 遗留问题

- 下一卡需要把本 orchestration core 接到 `ControlSession::ScalarSaveExecutor` 与 helper
  binary 的 shared owned-workbook backend，加入 explicit shadow root 配置、receipt JSON
  序列化、journal receipt 绑定和 response 同源；尚需真实 Excel COM 与 human-present
  单次/重复 save 验收。
- 本卡不修改 rollback、shadow cleanup、账号/权限、production recovery registration、
  ToolBus、`tools.json` 或 assembly surface。

### 8. 给审阅者的关注点

优先审阅：request/timeout 是否在任何 backend 调用前 fail-closed；ADR-0120 顺序是否完整且
Save 前不会跳过 scalar/range/shadow 校验；canonical digest 的 domain/mode/address/
dimensions/type/length-prefix 编码是否确定且拒绝非 row-major；blank 的 Formula 空值要求
和 number 精确等值语义是否符合契约；失败后是否保留 shadow、原样返回 ErrorCode 且不生成
receipt；receipt 是否不含 cell 正文或物理 shadow path。
