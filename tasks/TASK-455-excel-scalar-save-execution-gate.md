# TASK-455 Excel save-helper scalar-save execution gate

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper execution gate

---

## write scope

- `tasks/TASK-455-excel-scalar-save-execution-gate.md`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_execution_gate_tests.rs`
- `crates/platform/windows/src/excel_save_helper_control_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

修正 `execute_scalar_save` 在没有真实 executor 时仍推进到 `saved` 的 fail-open 风险：只有显式
`ScalarSaveExecutor` 返回成功后才允许发布 `saved`，实际 helper 暂时注入不可用 executor 并返回
`CapabilityMissing`。

## In scope

- 增加 private `ScalarSaveExecutor` 端口及其成功/失败契约。
- 增加 `UnavailableScalarSaveExecutor`，实际 helper 在 COM/save executor 未装配时 fail-closed。
- 在执行成功前保持 `writing` phase，不发布 `saved` journal、不加入 request-id 窗口。
- 测试 fake success 仅在 executor 返回成功后推进；错误和 unavailable 均零推进。
- 更新 platform README、Stage 2、PLAN、README、LEDGER 的 Review 状态。

## Out of scope

- 不实现真实 COM selector resolution、scalar write、Calculate、Value2/Formula readback 或 Save。
- 不创建 shadow、file/metadata/readback digest、receipt、rollback 或 recovery action。
- 不接 ToolBus、`tools.json`、production assembly，不启动 Excel/真实工作簿。
- 不新增依赖、公共 API、IPC/schema 版本或 ErrorCode。

## 必须遵守

1. executor 返回 `Ok` 前必须已按 ADR-0120 完成 save、readback、稳定 digest、shadow equality
   和 post fingerprint；当前占位实现只能返回 `CapabilityMissing`。
2. executor error 不得推进 phase、不得发布 `saved` journal、不得吞错或转成 success。
3. payload 和 session/path 校验继续先于 executor。
4. 本卡不得宣称真实 scalar save 已实现。
5. deterministic tests 不得启动 Excel，也不得执行真实工作簿 IO。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_control
cargo test -p assistant-platform-windows --lib
cargo test -p assistant-platform-windows --bin assistant-excel-save-helper
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo fmt --all --check
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

期望：unavailable/error 路径保持 `writing` 和 journal 不变；fake success 路径可进入 `saved`；
production surface 零变化。

## DoD

- [ ] `ControlSession` 由显式 scalar-save executor 控制 Saved 门。
- [ ] 实际 helper 未装配 executor 时返回 `CapabilityMissing` 且不推进。
- [ ] executor error 不发布 `saved` journal、不消耗 request-id。
- [ ] fake success 只在 executor 成功后推进。
- [ ] 专项、lib/bin、clippy、fmt 与治理门禁全绿。
- [ ] PR/CI/merge/main CI 完成。

## 依赖

- TASK-454 Done；ADR-0120 Accepted。
- TASK-450 Done helper-owned writable open。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-455 Excel save-helper scalar-save execution gate
【目标】没有真实 executor 时 fail-closed，禁止 execute_scalar_save 伪 Saved
【write scope】仅：本卡、control 源码/测试、platform README、Stage 2、PLAN、README、LEDGER
【铁律】无静默失败；executor Ok 前不得保存/发布；校验先于副作用；production surface 关闭
【禁止】不写真实 COM/save/shadow/digest/receipt/rollback；不改 ToolBus/tools.json/assembly
【验收】control 专项 + lib/bin + clippy/fmt + hygiene/comments/card/doc/ledger/diff
【依赖】TASK-454 Done；ADR-0120 Accepted；TASK-450 Done
【疑问】无；当前 executor 明确 unavailable，真实实现另卡
```

### 2. 实施摘要

- `ControlSession` 新增 private `ScalarSaveExecutor`；`ExecuteScalarSave` 只有在 executor
  返回成功后才会计算并发布 `saved` phase。
- 实际 helper 的 `new_for_process` 注入 `UnavailableScalarSaveExecutor`，所有合法请求明确返回
  `CapabilityMissing`，不推进 phase、不发布 journal、不消费 request id。
- fake success executor 保留成功路径测试；failing executor 覆盖 `VerifyFailed` 等失败的零推进。
- 将 unavailable/error gate 测试拆到独立子模块，使原 control 测试文件回落至 900 行硬上限内。

### 3. 验收输出

- `cargo test -p assistant-platform-windows excel_save_helper_control` → lib 21 passed、bin
  21 passed，0 failed。
- `cargo test -p assistant-platform-windows --lib` → 258 passed、8 ignored、0 failed。
- `cargo test -p assistant-platform-windows --bin assistant-excel-save-helper` → 23 passed，
  0 failed。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；仅保留
  仓库既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo fmt --all --check` → PASSED。
- `cargo run -q -p xtask -- hygiene` → `0 error(s), 291 warning(s)`，PASSED；本卡未新增 warning。
- `cargo run -q -p xtask -- check-comments` → `0 error(s), 80 warning(s)`，PASSED。
- `cargo run -q -p xtask -- card-check` → `0 error(s), 702 warning(s)`，PASSED。
- `cargo run -q -p xtask -- docscan` → `0 error(s), 183 warning(s)`，PASSED。
- `cargo run -q -p xtask -- check-ledger` → `0 error(s), 0 warning(s)`，PASSED。
- `git diff --check` → 无输出，PASSED。
- PR #1083 checks 11/11 success；merge
  `43222584a6fc4036fa0457d2c46dd3f59270117e`；post-merge main CI `49236333370`
  success。

### 4. DoD 核对

- [x] `ControlSession` 由显式 scalar-save executor 控制 Saved 门。
- [x] 实际 helper 未装配 executor 时返回 `CapabilityMissing` 且不推进。
- [x] executor error 不发布 `saved` journal、不消耗 request-id。
- [x] fake success 只在 executor 成功后推进。
- [x] 专项、lib/bin、clippy、fmt 与治理门禁全绿。
- [x] PR #1083 checks 11/11、merge 与 post-merge main CI `49236333370` 均完成。

### 5. 偏差

- none。本卡只增加 fail-closed execution gate，不实现真实 save。

### 6. 新增长期记忆

- 无；边界已记录在 platform README、本卡与 LEDGER。

### 7. 遗留问题

真实 selector resolution/COM save/readback/digest/shadow/receipt 仍归后续实现卡。

### 8. 给审阅者的关注点

优先审阅保存相位是否只在 executor 成功后推进，以及 unavailable/error 是否保持 phase、
journal 和 request-id 窗口不变。
