# TASK-458 Excel save-helper scalar write and Save bridge

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper scalar write bridge

---

## write scope

- `tasks/TASK-458-excel-save-helper-scalar-write-bridge.md`
- `crates/platform/windows/src/excel_com_runner.rs`
- `crates/platform/windows/src/excel_com_runner_dispatch.rs`
- `crates/platform/windows/src/excel_com_runner_state.rs`
- `crates/platform/windows/src/excel_com_runner_windows.rs`
- `crates/platform/windows/src/excel_com_runner_windows_range.rs`
- `crates/platform/windows/src/excel_com_runner_windows_save_helper.rs`
- `crates/platform/windows/src/excel_com_runner_windows_save_helper_write.rs`
- `crates/platform/windows/src/excel_com_runner_windows_variants.rs`
- `crates/platform/windows/src/excel_com_runner_windows_write.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_tests.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_runner_tests.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_scalar_runner_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 Accepted ADR-0120，为 private Excel save-helper 增加 doc-hidden 的 closed scalar 写入桥：
验证 owned workbook handle、closed scalar 与 expected resolved range，在 COM worker 内解析
精确 selector 并复核 resolved range，写入 `Range.Value2`、调用 `Application.Calculate`、
row-major 回读 `Value2` 与 `Formula`。另提供独立 Save bridge，由后续 executor 在 scalar
readback 校验通过后调用。本卡不创建 shadow、不计算 digest、不发布 receipt/journal。

## In scope

- 新增 `ExcelSaveHelperScalar`：blank、boolean、finite number、非空且不超过 256 KiB 的
  non-formula text；任何 NUL、公式前缀（含空白/control/Default_Ignorable 前缀）或非法数值
  在入队前返回 `ToolInvalidArgs`。
- 新增 `ExcelSaveHelperScalarReadback`：持有 exact `ExcelResolvedSaveRange`、Value2 与
  Formula 两个 row-major `ExcelRangeSnapshot`，构造时复验 mode、rows、columns、cell count
  与 address 一致性；不一致返回 `VerifyFailed`。
- `ExcelComRunner` 增加 `#[doc(hidden)]` bridge：
  - `write_save_helper_scalar_for_helper`：校验 handle/session 与输入后在 worker 上执行
    resolve → expected range equality → Value2 write → Calculate → Value2 readback →
    Formula readback；不调用 Save。
  - `save_workbook_for_save_helper`：校验 handle/session 后只调用窄 `Workbook.Save`。
- Windows backend 复用 TASK-456 的 exact scoped/A1 resolver，并保留 single-area、actual
  bounds 与 `<=4096` cells 校验；selector 再次解析结果必须与 expected range 完全相等。
- 抽取共享的 closed scalar property-put helper 供 test-only write calibration 与本桥复用；
  不增加任意 COM member/property 名称入口。
- fake backend 测试覆盖 closed command 顺序、expected range mismatch、invalid scalar、
  invalid selector、stale/foreign handle 零 dispatch、readback shape/mode/address 校验、
  Save 错误保留与 Save 不由 write 命令隐式调用。
- 更新 platform README、Stage 2、PLAN、README、LEDGER 的 Review 状态。

## Out of scope

- 不创建 shadow、不读取/计算 file SHA-256、不计算 workbook metadata fingerprint、
  value2/formula digest、receipt 或 journal。
- 不写 `ToolBus`、`tools.json`、production assembly 或模型可见 Tool。
- 不替换 `UnavailableScalarSaveExecutor`；不实现 executor 编排、rollback、control-loop
  response 或 production recovery registration。
- 不启动真实 Excel，不操作用户工作簿；Windows COM 路径只编译并由 fake runner 覆盖协议。
- 不新增依赖、ErrorCode、schema、公共模型接口或 `Cargo.toml`/`Cargo.lock` 改动。

## 必须遵守

1. ADR-0120 与 Accepted workflow spec 是 scalar、写入顺序与 readback 语义的唯一来源。
2. 写入前必须验证 handle/session、scalar 与 selector；expected resolved range 必须与 COM
   再次解析结果精确相等，否则在写 Value2 前返回 `VerifyFailed`。
3. 只允许对已解析 `Range.Value2` 写入 closed scalar；不得接受 COM member/property 名称、
   formula、array/object cells 或 Host-supplied COM 对象。
4. `write` 命令不得隐式 Save；Save 必须是独立命令，供后续 executor 在 readback 验证后调用。
5. readback 必须同时返回 Value2 与 Formula，并复验两者 mode、形状与 resolved range 一致。
6. 模块保持 `#[doc(hidden)]`，production Tool surface 零变化；backend error code 原样保留。

## 验收

```powershell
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

期望：closed scalar/readback 与 fake runner 全绿；invalid input、expected range mismatch 与
stale/foreign handle 均在副作用前 fail-closed；Save 仅由独立命令调用；Windows COM 代码只编译
不启动 Excel。

## DoD

- [x] closed scalar 类型与 ADR-0120 文本/数值边界一致，非法输入在入队前失败。
- [x] `write_save_helper_scalar_for_helper` 完成 resolve 复验、Value2 write、Calculate 与
  Value2/Formula 双读回，且不调用 Save。
- [x] `save_workbook_for_save_helper` 只执行窄 Save，失败保留 backend error code。
- [x] readback 构造强制 Value2/Formula 的 mode、shape、address 与 resolved range 一致。
- [x] Windows backend 复验 selector resolved range 完全相等后才写 Value2。
- [x] stale/foreign handle 与 invalid selector/scalar 在 backend 前 fail-closed。
- [x] 专项、lib/bin、三平台 clippy、fmt 与治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 完成。

## 依赖

- ADR-0120 Accepted；TASK-454/TASK-456/TASK-457 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-458 Excel save-helper scalar write and Save bridge
【目标】为 private save-helper 增加 doc-hidden closed scalar 写入、Calculate、Value2/Formula 回读与独立 Save bridge
【write scope】仅：本卡、ExcelComRunner save-helper/state/dispatch/Windows 后端与测试、platform README、Stage 2、PLAN、README、LEDGER
【铁律】输入先校验；selector/expected resolved range 精确绑定；标量只在 worker 内写 Value2；回读 shape/mode 复验；backend error 原码保留
【禁止】不创建 shadow、不计算 file/metadata/readback digest、不写 receipt/journal、不装配 ScalarSaveExecutor；不启动真实 Excel；不开放 ToolBus/tools.json/assembly
【验收】save-helper scalar 专项 + platform lib/bin + host/Linux/macOS clippy + fmt + hygiene/card/doc/ref/ledger/diff 门禁
【依赖】ADR-0120 Accepted；TASK-454/456/457 Done
【疑问】无；写入桥在 Save 前返回 Value2/Formula，供后续 executor 先校验 scalar 再调用独立 Save
```

### 2. 实施摘要

- 新增 doc-hidden `ExcelSaveHelperScalar`（blank、boolean、finite number、非空 bounded
  non-formula text）与 `ExcelSaveHelperScalarReadback`。文本在入队前校验 NUL、公式触发前缀
  （含空白/control/Default_Ignorable 前缀）与 256 KiB 上限；`validate_for_range` 以 checked
  multiply 校验文本聚合 readback 不超过 `MAX_EXCEL_RANGE_BYTES`（256 KiB）。
- `ExcelComRunner` 新增 doc-hidden `write_save_helper_scalar_for_helper` 与
  `save_workbook_for_save_helper`；save-helper worker 命令按 `Resolve` / `Write` / `Save`
  分组，降低 dispatcher 复杂度。
- `write_save_helper_scalar_for_helper` 在入队前校验 selector、scalar 与 expected cell count，
  worker 再校验 owned workbook handle/session；Windows backend 重新解析 exact selector，
  要求 live resolved range 与 expected 完全相等，并在写入前再次校验聚合 readback 边界。
  随后硬编码写入 `Range.Value2`、调用 `Application.Calculate`、row-major 回读 `Value2` 与
  `Formula`，不隐式调用 Save。
- Windows 后端抽取共享 range 读取 helpers，并把 property-put 收敛为
  `put_value2_scalar_property`，不接受任意 COM member/property 名称；test-only write
  calibration 同步复用该 helper。
- `ExcelSaveHelperScalarReadback` 构造时强制 Value2/Formula 的 mode、rows/columns、
  cell count 与 canonical address 一致，否则返回 `VerifyFailed`。独立 Save 命令只校验
  handle/session 后调用窄 `Workbook.Save`，并原样保留 backend error code。
- fake backend 测试覆盖完整 `Write -> Calculate -> ReadValue2 -> ReadFormula` 事件顺序、
  write 不隐式 Save、expected range mismatch、聚合 readback 超限、invalid scalar/selector、
  Write 与 Save 两条命令的 stale/foreign handle 零 backend dispatch、Save 错误保留与
  readback shape/mode/address 负测。
- 同步 platform README、Stage 2、PLAN、README、LEDGER 的 Review 状态；未创建 shadow、
  未计算 digest/fingerprint、未写 receipt/journal、未装配 executor，也未开放 ToolBus/
  `tools.json`/assembly。

### 3. 验收输出

- `cargo test -p assistant-platform-windows excel_save_helper` → lib 76 passed，helper bin
  21 passed，integration 6 passed，0 failed。
- `cargo test -p assistant-platform-windows --lib` → 298 passed、8 ignored、0 failed。
- `cargo test -p assistant-platform-windows --bin assistant-excel-save-helper` → 23 passed、
  0 failed。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；仅保留
  仓库既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings`
  → exit 0。
- `cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings`
  → exit 0。
- `cargo fmt --all --check` → PASSED。
- `cargo run -q -p xtask -- hygiene` → scanned=579，`0 error(s), 291 warning(s)`，PASSED；
  与基线 warning 数持平，本卡未新增 warning。
- `cargo run -q -p xtask -- check-comments` → scanned=579，`0 error(s), 80 warning(s)`，
  PASSED。
- `cargo run -q -p xtask -- card-check` → scanned=361，`0 error(s), 729 warning(s)`，
  PASSED；warning 为仓库既有卡片记录区骨架基线。
- `cargo run -q -p xtask -- docscan` → scanned_files=853，`0 error(s), 183 warning(s)`，
  PASSED。
- `cargo run -q -p xtask -- refscan` → scanned_files=1478，`0 error(s), 0 warning(s)`，
  PASSED。
- `cargo run -q -p xtask -- check-ledger` → `0 error(s), 0 warning(s)`，PASSED。
- `git diff --check` → 无输出，PASSED。
- 独立审查首轮发现 1 P1 + 3 P2：聚合 readback 写前边界、property-put 接受任意名称、
  runner 测试覆盖缺口、任务卡状态不一致；前三项已修复。第二轮复审确认代码、契约与测试无
  P0–P2，唯一剩余卡片状态 P2 已由本提交统一为 Review。
- PR #1102 checks 11/11 success（push run `49478605213` 与 pull_request run `49478665202`
  均为 11/11，PR 汇总 22/22）；merge `97239c80219551f2db7a29d55bc926974dd2213b`；
  post-merge main CI `49480787982` 首轮因 macOS runner 编译期 `.d` 写入 `os error 22`
  失败，failed-job rerun attempt 2 success（10 success + 1 skipped，0 failed）。

### 4. DoD 核对

- [x] closed scalar 类型与 ADR-0120 文本/数值边界一致，非法输入在入队前失败。
- [x] `write_save_helper_scalar_for_helper` 完成 resolve 复验、Value2 write、Calculate 与
  Value2/Formula 双读回，且不调用 Save。
- [x] `save_workbook_for_save_helper` 只执行窄 Save，失败保留 backend error code。
- [x] readback 构造强制 Value2/Formula 的 mode、shape、address 与 resolved range 一致。
- [x] Windows backend 复验 selector resolved range 完全相等后才写 Value2。
- [x] stale/foreign handle 与 invalid selector/scalar 在 backend 前 fail-closed。
- [x] 专项、lib/bin、三平台 clippy、fmt 与治理门禁全绿。
- [x] PR #1102 checks 11/11（push 与 pull_request）、merge `97239c8` 与 post-merge main CI
  `49480787982` attempt 2 success 均完成。

### 5. 偏差

- 产品/契约偏差：none。独立审查首轮 1 P1 + 3 P2 已全部按范围内修复；第二轮复审仅剩任务卡
  状态不一致，实现 PR #1102 内统一为 `Review` 后关闭；Done backfill 固化最终证据。
- 工具通道偏差：本会话主线程显式 `exec_command` 的 shell 字段误填 `bash` 共 16 次；项目
  `PreToolUse` hook 将命令重写为 PowerShell 执行，未在 bash/WSL 中执行命令。最后 1 次发生在
  backfill 合并后的 guard-status 收尾查询；本节以 16 次为最终口径。该偏差不能宣称已彻底解决。
- 独立审查者 shell 字段偏差：0 次；首轮、第二轮与最终确认均显式使用 `powershell`。

### 6. 新增长期记忆

- 无；本卡边界与证据记录在任务卡、platform README 与 LEDGER。

### 7. 遗留问题

- 真实 `ScalarSaveExecutor` 装配、workbook metadata fingerprint、receipt/journal 联动、
  rollback restore、control-loop response、人类在场真实 Excel 写入/Save 验收与
  production 恢复注册仍归后续卡；本卡未启动真实 Excel。
- Windows COM 路径在本机编译并通过 fake runner 协议测试，但未进行真实 Excel COM 写入
  验收；后续真实执行卡需覆盖真实 `EXCEL.EXE` 收敛与失败路径。

### 8. 给审阅者的关注点

优先审阅：closed scalar 与聚合 readback 256 KiB 边界是否在入队/写入前 fail-closed；
expected resolved range 与 live COM 再次解析结果是否精确绑定后才写 `Value2`；property-put
是否唯一硬编码 `Value2`；readback 是否强制 Value2/Formula 的 mode、shape、cell count 与
canonical address 一致；write 是否绝不隐式 Save；以及 Write/Save 两条命令的 stale/foreign
handle 与 backend error code 是否原样保留。
