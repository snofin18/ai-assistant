# TASK-465 Excel save-helper COM rollback backend

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper COM rollback backend

---

## write scope

- `tasks/TASK-465-excel-save-helper-rollback-com-backend.md`
- `crates/platform/windows/src/excel_com_runner_save_helper.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_rollback.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_rollback_backend_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 Accepted workflow spec §7 与 TASK-464 留下的接入点，为私有 rollback core 提供真实
`ExcelComRunner` 适配器：在现有 owned runner/workbook slots 上实现
`ExcelSaveHelperRollbackBackend`，校验 workbook path 与 runner ownership，读取 post-save
metadata fingerprint，并在 close 阶段关闭 owned workbook、关闭并回收 runner，同时保留
可观察的 cleanup incident，供下一张控制环接线卡映射为 typed failure。

## In scope

- 在 `assistant-platform-windows` 的 doc-hidden save-helper 模块新增
  `ExcelComRunnerSaveHelperRollbackBackend`，由调用方注入 `&mut Option<ExcelComRunner>`、
  `&mut Option<ExcelWorkbookHandle>` 与期望 canonical workbook path：
  - `verify_owned_excel_identity`：缺少 runner/workbook 时 typed `TargetNotFound`；handle
    canonical path 与期望路径不逐字一致时 `VerifyFailed`；路径绑定通过后调用
    `ExcelComRunner::verify_ownership`，保留其 typed error；
  - `workbook_fingerprint`：先复核槽位与路径绑定，再调用
    `ExcelComRunner::fingerprint_workbook`；
  - `close_for_rollback`：先复核槽位与路径绑定，再取出 runner/workbook；无论
    `close_workbook` 是否失败都调用 `shutdown`，保留主错误并在双失败时返回显式
    `Fatal` 合成错误；close/shutdown 任一失败都把 cleanup incident 置位；
  - 暴露只读/取走 cleanup incident 的私有接口，供后续 runtime 接线映射失败退出。
- 新增真实临时 workbook/shadow + `ExcelComRunner::spawn` fake COM backend 测试，覆盖：
  - success：按 `verify_ownership -> fingerprint -> close_workbook -> shutdown` 顺序调用，
    move 后两个 slots 均为 `None`，核心恢复 pre bytes 并清理 verified shadow，incident
    为 false；
  - path mismatch、缺少 runner/workbook 均在 COM 调用前 typed fail-closed，slots 不变；
  - ownership/fingerprint 失败保留 typed error，且在 close 前返回；
  - close 失败仍执行 shutdown，保留 close typed error 并置 cleanup incident，目标文件与
    shadow 保留；
  - shutdown/quit 失败保留 typed error 并置 cleanup incident，slots 被消费且不返回
    rollback success。
- 更新 platform README、Stage 2 表、PLAN/README/LEDGER 的实现状态。

## Out of scope

- 不修改 `ControlSession`、`ExcelSaveHelperRuntime`、rollback trait/payload、response、
  server 或 helper binary；`rollback` payload 在控制环未接线时仍保持显式 fail-closed。
- 不把 `ValidatedSaveReceipt` 接入 runtime，不实现 control-loop rollback→closing→
  shutdown/terminal 路径；该接线归下一张卡。
- 不启动真实 Excel/COM，不进行人类在场 save/restore 验收。
- 不修改 `Cargo.toml`/`Cargo.lock`、依赖、稳定公共 API/schema/ErrorCode、ToolBus、
  `tools.json`、rollback recipe、recovery registration 或 assembly。
- 不改变 TASK-464 core 的恢复、回退、证据保留与 cleanup 语义。

## 必须遵守

1. backend 只负责 closed COM runner 的 ownership/fingerprint/close/shutdown 映射；
   文件 restore、backup 回退、shadow 校验与 cleanup 仍由 TASK-464 core 独占。
2. 任何前置校验失败不得消费 runner/workbook slot，不得触发 close/shutdown。
3. close 阶段必须尽最大努力执行 shutdown；双失败返回显式合成错误，不得静默吞掉
   任一失败。
4. 发生 close/shutdown 失败时必须置 cleanup incident，供上层映射为
   `CleanupIncident`；backend 不返回 rollback success。
5. 不启动真实 Excel，不引入 interactively blocking 路径，不放宽任何断言。

## 验收

```powershell
cargo test -p assistant-platform-windows save_helper_rollback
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

期望：适配器通过真实 runner 命令顺序与 typed failure 回归；所有路径均不启动真实 Excel，
不修改控制环/public/production surface，专项、package/workspace、三平台 clippy、fmt 与
六项治理门禁全绿。

## DoD

- [ ] doc-hidden COM rollback backend 实现现有 `ExcelSaveHelperRollbackBackend`，校验 path/ownership 并读取 fingerprint。
- [ ] close 阶段关闭 workbook、shutdown runner；close/shutdown 双路径保留主错误与 cleanup incident。
- [ ] 真实临时 workbook/shadow + fake COM 测试覆盖成功顺序、前置失败不消费、close/shutdown 失败与证据保留。
- [ ] package/workspace 测试、三平台 clippy、fmt 与六项治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 完成。

## 依赖

- ADR-0113、ADR-0120、workflow spec §7 Accepted；TASK-464 Done。

<!-- ══ 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上的任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-465 Excel save-helper COM rollback backend
【目标】为 TASK-464 rollback core 提供真实 ExcelComRunner 的私有 backend 适配器
【write scope】仅：任务卡、excel_com_runner_save_helper.rs、rollback 模块与新增 backend 测试、platform README、Stage 2、PLAN、README、LEDGER
【铁律】只映射 ownership/fingerprint/close/shutdown；前置失败不消费槽位；close/shutdown 失败保留主错误并置 cleanup incident；不碰真实 Excel
【禁止】不接 ControlSession/runtime/binary，不改依赖/公共 API/schema/production surface
【验收】rollback 专项、package/workspace、三平台 clippy、fmt 与六项治理门禁
【依赖】TASK-464 Done；ADR-0113/0120 与 workflow spec §7 Accepted
【疑问】无
```

### 2. 实际改动文件

- `tasks/TASK-465-excel-save-helper-rollback-com-backend.md`
- `crates/platform/windows/src/excel_com_runner_save_helper.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_rollback.rs`
- `crates/platform/windows/src/excel_com_runner_save_helper_rollback_backend_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`、`PLAN.md`、`README.md`、`LEDGER.md`

`Cargo.toml`、`Cargo.lock`、依赖、稳定公共 API/schema/ErrorCode、`ControlSession`、
`ExcelSaveHelperRuntime`、helper binary、server、shadow core 恢复逻辑、ToolBus、
`tools.json`、rollback recipe、recovery registration 与 assembly 均未改动；未启动真实
Excel/COM。

### 3. 验收输出摘要

- `ExcelComRunnerSaveHelperRollbackBackend` 绑定现有 `&mut Option<ExcelComRunner>` 与
  `&mut Option<ExcelWorkbookHandle>`：缺槽位返回 `TargetNotFound`；handle canonical path
  不逐字匹配期望路径返回 `VerifyFailed`；路径通过后再调用 `verify_ownership` 或
  `fingerprint_workbook`；前置失败不消费槽位。
- `close_for_rollback` 在 path 绑定通过后取出 runner/workbook，执行
  `close_workbook` 后无论成功与否都调用 `shutdown`；单失败保留原始 typed error，双失败
  返回 `Fatal` 合成错误；任一 close/shutdown 失败通过 `take_cleanup_incident` 暴露，
  供后续 runtime 接线映射失败退出。
- 新增真实临时 workbook/shadow + `ExcelComRunner::spawn` fake COM 8 项 backend 测试：
  success 顺序 `verify_ownership -> fingerprint -> close -> quit` 且恢复 pre bytes/清理
  shadow/消费 slots；path mismatch 在 COM 前失败；缺槽位、ownership/fingerprint 失败
  不消费 slots；close 失败仍执行 shutdown 并保留主错误与 incident；close 双失败返回
  `Fatal`；quit 失败保留 incident；所有失败路径目标文件与 shadow 均保留。
- `cargo test -p assistant-platform-windows save_helper_rollback -- --test-threads=1`：
  23 passed（15 核心 + 8 COM backend）。
- package 单线程测试全绿：lib 370 passed / 8 ignored，helper binary 41，sleeper 2，CDP
  12，helper 集成 7，supervisor 集成 26，handle discipline 7，synthetic input 4，
  palette 1 ignored，doctest 通过；`cargo test -q --workspace` 全绿。
- host、Linux 与 macOS target clippy 通过（仅既有 `clippy::assert_is_empty`
  unknown-lint warning）；`cargo fmt --all --check` 与 `git diff --check` 通过。
- Done evidence：实现 PR #1126 checks 22/22 completed（21 success + 1 skipped，
  0 failed）；push run `49990994104` 首轮 Windows job 命中既有
  `excel_save_helper_binary` identity 冷启动 flake，job-only rerun 成功；
pull_request run `49991023261` 全绿；merge
`3634ea315615f3d44a4b8c8ab341a8dadf32355c`；post-merge main CI `49993871978`
success（10 success + 1 skipped，0 failed）。

### 4. DoD 逐条核对

- [x] doc-hidden COM rollback backend 实现现有 `ExcelSaveHelperRollbackBackend`，校验 path/ownership 并读取 fingerprint。
- [x] close 阶段关闭 workbook、shutdown runner；close/shutdown 双路径保留主错误与 cleanup incident。
- [x] 真实临时 workbook/shadow + fake COM 测试覆盖成功顺序、前置失败不消费、close/shutdown 失败与证据保留。
- [x] package/workspace 测试、三平台 clippy、fmt 与六项治理门禁全绿。
- [x] PR/CI/merge/post-merge main CI 完成（PR #1126 / merge `3634ea3` / main CI
  `49993871978`）。

### 5. 偏差

- 产品/契约偏差：none。
- 工具通道偏差：本轮主线程 `shell_misuse=8`（8 次 `exec_command` 误填 `bash` 字段），
  均由项目 hook/执行通道落到 PowerShell；其余 `exec_command` 均显式 `powershell`。
- 本卡未启动真实 Excel/COM：真实控制环/runtime 接线与人类在场验收归后续卡。

### 6. 更合理做法

- 让 backend 在构造时借用 runner/workbook 槽位，路径绑定与 ownership/fingerprint
  失败时保留槽位，只有进入 close 阶段才 move 出资源，避免失败后丢失所有权。
- close 阶段始终尝试 `shutdown`，区分“close 失败但 shutdown 成功”与双失败，分别保留
  原始错误和显式 `Fatal` 合成错误，并统一置 cleanup incident。
- 后端测试单独成文件并直接复用 `ExcelComRunner::spawn` + fake COM 与真实临时
  workbook/shadow，避免把真实 COM 类行为塞进 TASK-464 文件稳定性核心测试。

### 7. 遗留问题

- 下一卡把 `ExcelSaveHelperRollbackExecutor` 接到
  `WindowsExcelSaveHelperRuntime`、`ControlSession`、server/binary：从
  `ValidatedSaveReceipt` 构造 rollback request，保留 saved receipt 供 rollback 使用，
  验证 rollback payload/queue/phase/journal 与 rollback→closing→shutdown/terminal
  清理路径。
- 真实 Excel 单次与 10/10 save/restore、crash/hang 人类在场验收与 production surface
  继续关闭。

### 8. 新增长期记忆

- 无；本卡证据与复审修正记录在任务卡、platform README 与 LEDGER。

### 9. 给审阅者的关注点

- 重点核对前置 path/ownership/fingerprint 失败是否保留 runner/workbook 槽位且不触发
  close/shutdown；close 失败是否仍执行 shutdown；双失败是否返回显式 `Fatal`；
  close/shutdown 任一失败是否都置 cleanup incident；backend 是否完全不触碰目标文件
  恢复与 shadow cleanup；是否未扩大稳定公共 API、控制环或 production surface。
