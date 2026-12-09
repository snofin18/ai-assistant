# TASK-450 Excel helper-owned writable open

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / private helper implementation

---

## write scope

- `tasks/TASK-450-excel-helper-owned-writable-open.md`
- `crates/platform/windows/src/excel_save_helper_control_payload.rs`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_tests.rs`
- `crates/platform/windows/src/excel_save_helper_handshake_tests.rs`
- `crates/platform/windows/src/excel_save_helper_server.rs`
- `crates/platform/windows/tests/excel_save_helper_binary.rs`
- `crates/platform/windows/src/excel_com_runner.rs`
- `crates/platform/windows/src/excel_com_runner_api.rs`
- `crates/platform/windows/src/excel_com_runner_state.rs`
- `crates/platform/windows/src/excel_com_runner_windows.rs`
- `crates/platform/windows/src/excel_com_runner_write.rs`
- `crates/platform/windows/src/excel_com_runner_write_tests.rs`
- `crates/platform/windows/src/excel_com_runner_write_owned_open_tests.rs`
- `crates/platform/windows/src/bin/assistant-excel-save-helper.rs`
- `crates/platform/windows/Cargo.toml`
- `crates/platform/windows/Cargo.toml`
- `plans/stage-2-excel.md`
- `docs/memory/facts.md`
- `MEMORY.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 Accepted ADR-0118 / workflow spec，把 private Excel save helper 的
`open_writable` 改成 helper-owned：请求只带 `workbook_path`，helper 创建并持有
Excel、捕获完整 identity、先持久化 `writing` journal，再在 accepted response 中
返回同一 identity。

## In scope

- 收紧 `open_writable` request exact schema，移除 `excel_identity`。
- 在既有 `ExcelComRunner` 内提供窄的 helper 专用 writable open bridge。
- bridge 使用 `#[doc(hidden)]`，仅供 private helper binary 调用，不进入 Tool/schema。
- helper 自己调用 runner create/open，捕获 PID、creation FILETIME、executable path。
- helper 在任何 Excel 创建前复核 session、deadline、path、phase 与既有 Excel。
- `writing` journal 成功后才进入 Writing 并返回带 identity 的 accepted response。
- identity capture、journal publish 或 response send 失败均 fail-closed，并执行有界清理。
- fake opener 覆盖成功、失败与 cleanup；真实 control-only helper 回归保持通过。
- 同步 Stage 2 / PLAN / README / LEDGER。

## Out of scope

- 不执行 TASK-444 的人类在场 Host kill/restart、helper crash、hang 或最终
  `EXCEL.EXE=0` 验收。
- 不开放 production `tools.json`、ToolBus Excel save、rollback recipe 或 assembly。
- 不新增 Tool、公共协议 schema、ErrorCode、crate 或第三方依赖；除 doc-hidden
  private binary bridge 外不扩大公共 Rust API。
- 不修改 ADR-0113/0114/0115/0116/0117/0118 的 Accepted 语义。
- 不实现 Save / Recalculate / Rollback 的 production helper 路径。

## 必须遵守

1. request 含 `excel_identity`、未知字段、路径漂移或缺失路径时不得创建 Excel。
2. 任何既有或所有权不明的 `EXCEL.EXE` 均 fail-closed。
3. identity 只能来自 helper 自己持有 Excel 的真实进程句柄。
4. `writing` journal 必须先于 accepted response 成功落盘。
5. response identity 必须与 `writing` journal 逐字一致。
6. 失败不得返回 accepted，也不得把部分结果写成成功。
7. 不把 COM 指针、token 或文件内容写入 journal / response。
8. production Tool surface 保持关闭。
9. 新增的公共 Rust 项只能是 doc-hidden helper bridge，不得形成模型可见能力。

## 验收

```powershell
cargo test -p assistant-platform-windows --lib excel_save_helper_control
cargo test -p assistant-platform-windows --test excel_save_helper_binary
cargo test -p assistant-platform-windows excel_com_runner_write
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo deny check
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- check-ledger
git diff --check
```

预期：writable open 的 private control 与 runner 测试全绿；helper binary 的
control-only 回归不变；不启动真实 Excel、不执行 TASK-444 真机验收。

## DoD

- [ ] `open_writable` request 只接受 `operation` + `workbook_path` exact fields。
- [ ] helper 通过既有 runner 自己创建/打开 Excel并捕获完整 identity。
- [ ] `writing` journal 成功后才返回 accepted，response identity 与 journal 一致。
- [ ] opener、identity、journal、response 失败路径均 fail-closed 并有专项测试。
- [ ] 既有 control-only shutdown 与 helper binary 回归保持通过。
- [ ] 未开放 ToolBus / tools.json / rollback / assembly / production save。
- [ ] 全部验收命令、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0113 / ADR-0118 Accepted。
- TASK-401、TASK-409、TASK-427、TASK-434、TASK-443、TASK-447 Done。
- TASK-444 在 helper 实现与人类在场真实验收完成前继续保持 Blocked。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-450 Excel helper-owned writable open
【目标】helper 自己创建 Excel、捕获 identity、先写 writing journal 再返回响应
【write scope】仅：本卡、helper control/server/tests、runner narrow bridge、Stage 2/PLAN/README/LEDGER
【铁律】默认拒绝；postcondition；无静默失败；公共 Tool surface 保持关闭；bridge doc-hidden
【禁止】不跑 TASK-444 真机验收；不开放 ToolBus/tools.json；不新增依赖/schema/ErrorCode
【验收】专项 control/binary/runner + workspace/fmt/clippy/deny + 文档门禁
【依赖】ADR-0113/0118 Accepted；TASK-401/409/427/434/443/447 Done
【疑问】无；采用既有 ExcelComRunner 作为 helper-owned Excel 唯一创建通道
```

### 2. 实际修改

- `open_writable` payload 改为 exact `operation` + `workbook_path`；Host-supplied
  `excel_identity` 现在被未知字段校验拒绝。
- `ControlSession` 通过私有 `WritableWorkbookOpen` port 在 journal 前创建/打开 Excel，
  校验 helper-owned identity，再把同一 identity 写入 `writing` journal 和 accepted response。
- `writing` journal、identity 校验或 response 构建/发送失败时不会进入成功状态；已打开
  workbook 进入 cleanup 路径。
- `ExcelComRunner` 新增 doc-hidden
  `open_writable_for_save_helper` private-binary bridge，复用既有 STA worker、ownership
  journal、watchdog、identity capture 与失败清理。
- helper binary 使用真实 `WindowsWritableWorkbookOpen`；测试注入 fake opener，不启动 Excel。
- writable helper 使用跨进程命名 mutex + Windows kill-on-close job：helper 自己先加入
  job，再创建 Excel，因此 helper 崩溃时其 Excel 子进程由 OS 一并终止。
- workbook path 在 runner start 前执行完整 canonical/local/regular-file 校验，并取得
  不带 delete-sharing 的只读文件 lease；lease 跨 runner start、Excel create/open 持有，
  阻止校验后的改名、删除和路径替换。
- kill-on-close job 在 cleanup 时不主动关闭 handle，而是保留到 helper 进程退出；这样
  OS 仍会终止残留 Excel，同时不会在 Rust 返回前把 helper 自己杀死并伪装为 exit 0。
- response 构建/发送失败或控制状态机内部 cleanup 失败都会留下显式 incident 标记，
  最终返回独立 exit code 6，不再被统一映射成 IPC exit code 5。
- 既有 control-only shutdown、handshake、runner read/write acceptance 行为保持。

### 3. 验收记录

- `cargo test -p assistant-platform-windows --lib owned_open_tests -- --nocapture`
  -> 3 passed / 0 failed；包含 path lease 阻止 rename/delete 的 Windows 回归。
- `cargo test -p assistant-platform-windows --lib excel_save_helper_control::tests -- --nocapture`
  -> 15 passed / 0 failed；包含 opener 内部 cleanup 与控制状态机 cleanup incident 回归。
- `cargo test -p assistant-platform-windows --test excel_save_helper_binary -- --nocapture`
  -> 6 passed / 0 failed。
- `cargo test -p assistant-platform-windows --lib excel_save_helper_handshake_tests -- --nocapture`
  -> 5 passed / 0 failed。
- `cargo test -p assistant-platform-windows` -> 252 passed / 0 failed / 8 ignored；
  helper binary 6/6、supervisor binary 22/22 与全部契约测试通过。
- `cargo test --workspace` -> 全 workspace 与 doctests 通过。
- `cargo fmt --all --check` -> exit 0。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` -> exit 0；
  仅有仓库既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo clippy --all-targets -- -D warnings` -> exit 0；仅保留同一仓库既有提示。
- `cargo deny check` -> advisories / bans / licenses / sources 全部 ok。
- `Get-Process -Name EXCEL` -> 无结果；本轮未启动真实 Excel。
- `git diff --check` -> clean。

### 4. DoD 核对

- [x] `open_writable` request 只接受 `operation` + `workbook_path` exact fields。
- [x] helper 通过既有 runner 自己创建/打开 Excel并捕获完整 identity。
- [x] `writing` journal 成功后才返回 accepted，response 使用同一 identity。
- [x] opener、identity、journal、response 失败路径均 fail-closed 并有专项测试。
- [x] 既有 control-only shutdown 与 helper binary 回归保持通过。
- [x] 未开放 ToolBus / tools.json / rollback / assembly / production save。
- [x] PR/CI/merge/main CI 证据已完成。

### 5. 偏差

- 无功能偏差。
- 独立 review 首轮发现“创建前路径校验不足”和“response cleanup 失败被吞”；第二轮又发现
  kill-on-close job 自终止、accept 内部 cleanup 映射与路径 lease TOCTOU。均已修复，
  第二轮复核结论为“未发现 P0-P2 问题”。
- 本轮严格 rollout 审计为 `bash=52 / cmd=0 / missing=0 / unknown=0`；后续仍需逐调用显式使用
  `shell: "powershell"`。

### 6. 新增长期记忆

- Excel helper binary 的 writable open 必须通过 doc-hidden runner bridge 复用既有 STA
  worker；Host 不再提供 Excel identity。

### 7. 遗留问题与下一步

- 下一步恢复 TASK-444，执行人类在场的 helper-owned Excel、Host kill/restart、hang、
  digest 与最终 `EXCEL.EXE=0` 验收。
- production ToolBus / tools.json / save / rollback / assembly 继续保持关闭。

### 8. 外部证据

- implementation PR：#1020。
- 独立 review：首轮 3 个 P1 + 1 个 P2，第二轮 3 个 P0-P2；全部修复后复核无 P0-P2。
- PR checks：11/11 success。
- merge：`81874e5b7b83f5d3b0ff3387933e33ff445e4104`。
- post-merge main CI：`48258373633` success。

### 9. 给审阅者的关注点

- doc-hidden bridge 是否保持 binary-only 用途，没有形成模型可见能力。
- path lease 是否始终覆盖 runner start、Excel create/open，且不阻止 Excel 正常读写。
- helper 是否在保留 kill-on-close job handle 的同时可靠返回 cleanup exit code 6。
- `writing` journal 是否严格先于 response。
- response send 失败后是否仍执行 helper-owned workbook cleanup。
