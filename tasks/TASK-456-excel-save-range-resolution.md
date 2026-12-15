# TASK-456 Excel helper scoped scalar-save range resolution

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper range resolution

---

## write scope

- `tasks/TASK-456-excel-save-range-resolution.md`
- `crates/platform/windows/src/excel_com_runner.rs`
- `crates/platform/windows/src/excel_com_runner_api.rs`
- `crates/platform/windows/src/excel_com_runner_dispatch.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_tests.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_runner_tests.rs`
- `crates/platform/windows/src/excel_com_runner_state.rs`
- `crates/platform/windows/src/excel_com_runner_windows.rs`
- `crates/platform/windows/src/excel_com_runner_windows_save_helper.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 Accepted ADR-0120，为 save-helper 增加 doc-hidden 的 scoped range resolution bridge：
在已打开的 owned workbook 上通过 COM 解析 A1 或 workbook/worksheet-scoped named range，
返回 canonical worksheet、绝对 A1 地址、实际 bounds 与 cell count，并强制单矩形与
`<=4096` cells。该卡不写入、不保存。

## In scope

- 新增 closed `ExcelHelperRangeSelector`：A1 与带必填 scope 的 named range。
- 新增 `ExcelResolvedSaveRange`：worksheet name、`$A$1` / `$A$1:$B$2`、start/end、
  rows/columns/cell_count，并在构造时复核 Excel 边界与 4096-cell 上限。
- `ExcelComRunner` 增加 `#[doc(hidden)]` 私有桥方法，并校验 handle/session。
- Windows backend 通过 workbook Names/Range 解析 selector：
  - exact scope/name 必须唯一；
  - multi-area range fail-closed；
  - 实际 COM rows/columns 决定 bounds，不只信任声明；
  - over-bound 或 shape drift 返回 existing typed ErrorCode。
- fake backend 覆盖 bridge 传递、invalid selector 零 dispatch、handle 绑定和结构化 result。
- 更新 platform README 与 Stage 2/PLAN/README/LEDGER 的 Review 状态。

## Out of scope

- 不写 `Range.Value2`，不 Calculate，不读回 Value2/Formula，不 Save。
- 不创建 shadow，不计算 workbook/file/readback digest 或 receipt，不实现 rollback/recovery。
- 不替换 `UnavailableScalarSaveExecutor`，不接 production control loop、ToolBus、`tools.json`
  或 assembly；不启动真实 Excel。
- 不新增依赖、ErrorCode、schema 版本或模型可见 Tool。

## 必须遵守

1. ADR-0120 与 Accepted workflow spec 是 selector/result 的唯一语义来源。
2. named range 必须按 exact name + exact workbook/worksheet scope 唯一解析；歧义 fail-closed。
3. COM 返回的 range 必须是单矩形，实际 bounds/cell_count 复验 `<=4096`，不得信任名称长度。
4. A1 address 固定为大写绝对 `$A$1` / `$A$1:$B$2`，不带 sheet。
5. bridge 保持 `#[doc(hidden)]`、不创建模型可见 Tool，不改变 T2.1 只读语义。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_com_runner
cargo test -p assistant-platform-windows --lib
cargo test -p assistant-platform-windows --bin assistant-excel-save-helper
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo fmt --all --check
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

期望：纯逻辑/fake runner 全绿；invalid 或 stale handle 在 backend 前 fail-closed；真实 COM 代码
只编译不启动 Excel；production Tool surface 零变化。

## DoD

- [ ] closed scoped selector 与结构化 resolved range 类型可按 ADR-0120 表达。
- [ ] runner bridge 校验 handle/session 并在 invalid selector 时零 backend dispatch。
- [ ] Windows backend 对 A1/named range 做 single-area、exact-scope、actual 4096-cell 校验。
- [ ] canonical `$A$1` / `$A$1:$B$2` 和 actual rows/columns/cell_count 有单测。
- [ ] 不写值、不保存、不创建 shadow/receipt，不开放 production surface。
- [ ] 专项、lib/bin、clippy、fmt 与治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 完成。

## 依赖

- ADR-0120 Accepted；TASK-454/TASK-455 Done。
- TASK-401/450 Done ExcelComRunner / helper-owned writable open。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-456 Excel helper scoped scalar-save range resolution
【目标】为 save-helper 提供 doc-hidden COM range resolution bridge，暂不写入或保存
【write scope】仅：本卡、ExcelComRunner/state/Windows fake+COM resolver 源与测试、platform README、Stage 2、PLAN、README、LEDGER
【铁律】输入先校验；scope 必填；实际 COM bounds 复验；single-area/≤4096；不静默失败
【禁止】不写 Value2、不 Calculate/Save、不做 shadow/digest/receipt/rollback；不启动真实 Excel；不改 ToolBus/tools.json/assembly
【验收】runner 专项 + platform lib/bin + clippy/fmt + hygiene/comments/card/doc/ref/ledger/diff
【依赖】ADR-0120 Accepted；TASK-454/455 Done；TASK-401/450 Done
【疑问】无；doc-hidden bridge 仅服务后续 private executor，不开放模型 Tool
```

### 2. 实施摘要

- 新增 private `excel_com_runner::save_helper` 模块，定义 closed `ExcelHelperRangeSelector`
  与 canonical `ExcelResolvedSaveRange`；支持 A1 与带必填 scope 的 named range。
- 在 `ExcelComRunner` 增加 `#[doc(hidden)]` bridge 与 worker command；selector 在入队前校验，
  handle 的 runner/session 身份在 backend 前校验。
- Windows backend 对 A1 解析 worksheet + Range；对 named range 遍历有界 Names，按 exact
  name + exact workbook/worksheet scope 唯一匹配后读取 `RefersToRange`。
- 实际 COM 结果必须为 single rectangular area；以 `Row`、`Column`、`Rows.Count`、
  `Columns.Count` 计算实际 bounds/cell_count，并由 `ExcelResolvedSaveRange` 强制 `<=4096`。
- canonical A1 固定为 `$A$1` / `$A$1:$B$2`，不带 sheet；A1 COM bounds 与声明不一致返回
  `VerifyFailed`。
- 为满足 600/900 文件与函数行数门禁，把既有 worker command dispatch 迁入现有
  `excel_com_runner_dispatch.rs`，并把 named-range scope parser 迁入新 Windows save-helper
  子模块；原路径/行为保持不变。

### 3. 验收输出

- `cargo test -p assistant-platform-windows excel_com_runner` → 64 passed、3 ignored、
  0 failed；新增 pure/fake bridge 测试全部通过，真实 COM 测试保持 ignored。
- `cargo test -p assistant-platform-windows --lib` → 265 passed、8 ignored、0 failed。
- `cargo test -p assistant-platform-windows --bin assistant-excel-save-helper` → 23 passed，
  0 failed。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；仅保留
  仓库既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo fmt --all --check` → PASSED。
- `cargo run -q -p xtask -- hygiene` → `0 error(s), 291 warning(s)`，PASSED；本卡未新增 warning。
- `cargo run -q -p xtask -- check-comments` → `0 error(s), 80 warning(s)`，PASSED。
- `cargo run -q -p xtask -- card-check` → `0 error(s), 711 warning(s)`，PASSED。
- `cargo run -q -p xtask -- docscan` → `0 error(s), 183 warning(s)`，PASSED。
- `cargo run -q -p xtask -- refscan` → `0 error(s), 0 warning(s)`，PASSED。
- `cargo run -q -p xtask -- check-ledger` → `0 error(s), 0 warning(s)`，PASSED。
- `git diff --check` → 无输出，PASSED。
- PR #1098 checks 11/11 success；merge
  `2b213f40a5bb6e6fd47d54e3bb6fff5a3e927a6d`；post-merge main CI `49443624756`
  success。

### 4. DoD 核对

- [x] closed scoped selector 与结构化 resolved range 类型按 ADR-0120 表达。
- [x] runner bridge 校验 handle/session，并在 invalid selector 时零 backend dispatch。
- [x] Windows backend 对 A1/named range 做 single-area、exact-scope、actual 4096-cell 校验。
- [x] canonical `$A$1` / `$A$1:$B$2` 和 actual rows/columns/cell_count 有单测。
- [x] 不写值、不保存、不创建 shadow/receipt，不开放 production surface。
- [x] 专项、lib/bin、clippy、fmt 与治理门禁全绿。
- [x] PR #1098 checks 11/11、merge 与 post-merge main CI `49443624756` 均完成。

### 5. 偏差

- none。为满足既有文件/函数规模门禁，移动了 dispatcher 与 scope parser 的归属模块，均在
  本卡 write scope 内且公共路径/行为保持一致。

### 6. 新增长期记忆

- 无；边界已记录在 platform README、本卡与 LEDGER。

### 7. 遗留问题

真实 scalar write、Calculate、Value2/Formula readback、Save、shadow/digest/receipt 与真机验收仍归后续卡。

### 8. 给审阅者的关注点

优先审阅 scoped name 唯一性、single-area/actual bounds 复验、4096-cell 上限，以及
invalid/stale handle 是否在 backend 调用前失败。
