# TASK-480 Excel T2.2 wired runtime real crash/hang acceptance

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / human-present wired-runtime crash acceptance
- 依赖：ADR-0121 Accepted；TASK-468 / TASK-469 / TASK-478 / TASK-479 Done

---

## write scope

- `tasks/TASK-480-excel-t22-wired-crash-acceptance.md`
- `apps/agent-core/src/excel_t22_anchor.rs`
- `apps/agent-core/src/excel_t22_handlers.rs`
- `apps/agent-core/src/excel_t22_runtime.rs`
- `apps/agent-core/src/excel_t22_runtime_tests.rs`
- `apps/agent-core/src/excel_t22_runtime_acceptance_tests.rs`
- `apps/agent-core/src/excel_t22_acceptance_support.rs`
- `apps/agent-core/src/excel_t22_acceptance_crash_tests.rs`
- `apps/agent-core/src/excel_t22_tests.rs`
- `crates/platform/windows/src/excel_save_helper_client.rs`
- `apps/agent-core/README.md`
- `crates/platform/windows/README.md`
- `docs/audits/2026-12-28-excel-t22-wired-runtime-crash-acceptance.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

为 TASK-478 的 `WindowsExcelT22WiredRuntime` 建立仓库内可重复、默认 ignored 的真实
Excel/COM crash/hang 验收入口，修复验收暴露的真实接线与清理缺陷，并在人类在场条件下
执行已授权的场景；剩余人类在场场景按用户要求暂停至下一次人类指令。

## In scope

- 在 binary-private wired runtime 暴露 `capture_l1_anchor`，并让无 Excel 的
  `--excel-t22-runtime-check` 覆盖 anchor capture/release 接线。
- 修复 handler 对 helper `workbook_fingerprint_before` 与 Runtime L1 file-digest
  fingerprint 的跨域误比较；按 ADR-0121 D4 以 file digest、receipt、shadow equality
  和 typed binding 为准。
- 修复 aborted in-flight helper 的清理顺序：先关闭 control pipe 让 helper 完成当前请求并
  执行有界 `cleanup_open`，15 秒 grace 后才兜底终止 helper tree，避免 Open timeout
  留下无身份 journal 可恢复的 Excel 孤儿。
- 新增默认 ignored 的真实验收场景：`finalize_saved`、`rollback`、`open_timeout`、
  `close_timeout`、`quit_timeout`、`host_kill_saved`、`helper_kill_saved`、
  `rollback_failure_incident`，并实现 self-spawn guest actor、完整进程身份记录与
  Drop 兜底清理。
- 执行当前可用的真实场景并保存仓库外证据；更新任务卡、审计、Stage 2、PLAN、README、
  crate README 与 LEDGER。

## Out of scope

- 不修改 ADR/spec、公共库 API、protocol schema、ErrorCode、ToolBus、`tools.json`、
  rollback recipe、production assembly 或依赖。
- 不使用 fake journal、手工 Excel identity、裸 PID 猜测或外部系统工具冒充真实
  Excel/COM 验收。
- 不覆盖用户工作簿；每个场景只使用仓库外显式 `.xlsx` fixture 的临时副本。
- 不在人类在场暂停后擅自运行剩余的 `helper_kill_saved` 或
  `rollback_failure_incident`。

## 必须遵守

1. 每个真实场景前确认 `EXCEL.EXE=0` 与 helper=0；场景结束后必须收敛到同一状态。
2. 进程终止只能针对本测试进程拥有的 Child 或由完整 PID/creation FILETIME/path
   验证的身份。
3. failure/incident 路径不得删除 shadow 或 saved/writing journal 证据。
4. 真实场景保持默认 ignored；普通 CI 只运行非 ignored 契约与清理测试。
5. 每条 `exec_command` 显式使用 PowerShell；热点文档写前取 guard，写后立即释放。

## 验收命令

```powershell
cargo fmt --all --check
cargo test -p assistant-agent-core --lib excel_t22
cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime
cargo test -p assistant-agent-core --test excel_t22_runtime_check
cargo test -p assistant-platform-windows --lib save_helper
cargo test -p assistant-platform-windows --test excel_save_helper_client_binary
cargo clippy -p assistant-agent-core -p assistant-platform-windows --all-targets -- -D warnings
```

真实场景入口（默认 ignored，需显式提供仓库外 fixture 与证据目录）：

```powershell
cargo build -p assistant-platform-windows --bin assistant-excel-save-helper
$env:TASK480_ACCEPTANCE_WORKBOOK = '<repo-external-fixture.xlsx>'
$env:TASK480_ACCEPTANCE_EVIDENCE_DIR = '<repo-external-evidence-dir>'
cargo test -p assistant-agent-core --bin assistant-agent-core `
  excel_t22_runtime::tests::acceptance::test_windows_excel_t22_wired_acceptance_finalize_saved `
  -- --exact --ignored --nocapture --test-threads=1
```

## DoD

- [x] 仓库内存在 8 个默认 ignored 的真实 wired-runtime crash/hang 验收场景和 guest actor。
- [x] 修复跨域 workbook fingerprint 误比较；真实 `finalize_saved` 与 `rollback` 通过。
- [x] 修复 Open timeout 后立即杀 helper 导致 Excel 孤儿的清理顺序；真实 Open timeout
      通过且 `EXCEL.EXE=0`。
- [x] 真实 `close_timeout`、`quit_timeout` 与 `host_kill_saved` 通过并保留证据。
- [x] 非 ignored 单测、runtime-check、client binary、save_helper 回归与 clippy 通过。
- [ ] 真实 `helper_kill_saved` 与 `rollback_failure_incident` 场景执行通过；当前按用户
      指令暂停，等待下一次人类在场指令。
- [ ] 8/8 真实验收全部完成后，才允许把本卡收口为 Done 并继续 production gate。

<!-- 分隔线以下由 Implementer 填写；正文区只读，状态行按 ADR-0083 更新。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-480 Excel T2.2 wired runtime real crash/hang acceptance
【目标】建立当前 wired runtime 的仓库内真实验收 harness，修复实测缺陷并执行可用场景
【write scope】仅：TASK-480 卡、agent-core 私有 wired runtime/测试、Windows helper client、crate README、审计与进度/台账
【铁律】真实 helper/Excel；不使用 fake/裸 PID；失败保留证据；不扩公共 API/依赖/schema；进程必须回收
【禁止】不改 ADR/spec、ToolBus、tools.json、rollback recipe、production assembly；不运行用户工作簿
【验收】定向单测/回归/clippy；真实 finalize、rollback、Open/Close/Quit timeout、Host kill 已执行；余下两项暂停
【依赖】ADR-0121；TASK-468/469/478/479 Done
【疑问】无
```

### 2. 实际改动

- `WindowsExcelT22WiredRuntime` 增加私有 `capture_l1_anchor` 并提供无 Excel anchor
  capture/release runtime-check 探针。
- `ExcelT22WritableHandlers::finalize_save` 只比较 receipt 与 anchor 的 file digest；
  fake helper 改为真实 helper 的独立 workbook-metadata fingerprint 域，保留全部
  digest/shadow/receipt 负向测试。
- `ExcelSaveHelperClient` 中止会话时先关闭 control pipe，再给 in-flight helper 15 秒
  有界 grace 完成 `cleanup_open`，仍不退出才兜底终止 helper tree。
- 新增 `excel_t22_runtime_acceptance_tests.rs`、`excel_t22_acceptance_support.rs`、
  `excel_t22_acceptance_crash_tests.rs`，包含 8 个 ignored 场景、guest actor、
  fixture/evidence 管理、进程身份探测与 RAII 清理。
- `OwnedGuest::close_stdin_and_wait` 立即 `drop(child.stdin.take())`，确保 guest
  在 host-kill/helper-kill 场景收到 EOF；修复前绑定会让父进程持有写端直到 45 秒
  超时，guest 无法及时退出。
- `rollback_failure_incident` 在注入离线文件 drift 前，只终止已按 PID、创建时间和
  可执行路径核验的测试自有 `EXCEL.EXE`，避免 Windows 独占锁阻止离线用户修改模拟。
- 更新 `apps/agent-core/README.md`、`crates/platform/windows/README.md`、Stage 2、
  PLAN、README、LEDGER，并新增审计文档。

### 3. 验收输出摘要

- `cargo test -p assistant-agent-core --lib excel_t22` → `22 passed; 0 failed`。
- `cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime` →
  `8 passed; 0 failed; 8 ignored`（ignored 即 8 个真实人类在场场景）。
- `cargo test -p assistant-agent-core --test excel_t22_runtime_check` → `2 passed`。
- `cargo test -p assistant-platform-windows --lib save_helper` → `220 passed; 0 failed`。
- `cargo test -p assistant-platform-windows --test excel_save_helper_client_binary`
  → `4 passed; 0 failed`。
- `cargo clippy -p assistant-agent-core -p assistant-platform-windows --all-targets -- -D warnings`
  → exit 0（仅既有 `clippy::assert_is_empty` unknown-lint 提示）。
- `hygiene` → `scanned=646 errors=0 warnings=352 PASSED`；`check-comments`
  → `646/0E/80W PASSED`；`card-check` → `383/0E/846W PASSED`；`docscan`
  → `911/0E/183W PASSED`；`refscan` → `1603/0E/0W PASSED`；`check-ledger`
  → `0E/0W PASSED`；`git diff --check` → exit 0。
- 真实场景（证据根：`C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261228`）：
  - `finalize_saved`：初始跨域 fingerprint 误判后回滚恢复；修复后通过，`open+save=874 ms`、
    `task_end=2878 ms`、`journals=0 shadows=0 EXCEL.EXE=0 helper=0`。
  - `rollback`：通过，`journals=0 shadows=0 EXCEL.EXE=0 helper=0`，恢复源 digest
    `81423ceb...`。
  - `open_timeout`（300 ms）：初始暴露锁在 helper 死亡后的 Excel 孤儿 PID `31060`，
    人工核验路径/时间后清理；修复 abort 顺序后通过，返回 `TargetUnresponsive`，
    `journals=3`（starting/open/writing）、`shadows=0`、`EXCEL.EXE=0 helper=0`。
  - `close_timeout`（2000 ms）：通过，返回 `TargetUnresponsive`，
    `journals=0 shadows=0 EXCEL.EXE=0 helper=0`，recovery clean。
  - `quit_timeout`（2000 ms）：通过，`finalize_saved` 已完成（shadow=0，post-save
    文件保留），shutdown timeout 后 recovery clean、`EXCEL.EXE=0 helper=0`。
  - `host_kill_saved`：通过，4 份 journal + 1 份 shadow 保留，startup recovery 返回
    non-clean 并阻塞 gate，`EXCEL.EXE=0 helper=0`。
  - `helper_kill_saved`：修复 guest stdin 写端持有问题后通过；4 份 journal +
    1 份 shadow 保留，startup recovery 返回 non-clean 并阻塞 gate，
    `EXCEL.EXE=0 helper=0`。
  - `rollback_failure_incident`：修复离线 drift 注入方式后通过；返回
    `VerifyFailed`，4 份 journal + 1 份 shadow 保留，gate blocked，
    drifted 文件未被覆盖，`EXCEL.EXE=0 helper=0`。
- 最终代码在 `2026-12-29` 以单次串行 ignored 运行复核 8/8：`8 passed; 0 failed;
  0 ignored; finished in 43.40s`，最终 `EXCEL.EXE=0 helper=0`。证据根：
  `C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261229-final`。
- 实现修复 PR [#1211](https://github.com/snofin18/ai-assistant/pull/1211)：
  base `main`，head `54684e8f0cd0ea36b5c735c49d0a4b1a589cf574`，
  checks 22/22 completed（21 success + 1 skipped，0 failed），
  `MERGEABLE`、`mergeStateStatus=CLEAN`；merge
  `22a1807f6e68ce33eb21075b74076ae3b3231a9d` at `2026-12-29T01:48:46Z`；
  post-merge `main` CI run `52428076941` 完成成功（10 success + 1 skipped，
  0 failed）。

### 4. DoD 核对

- [x] 8 个默认 ignored 验收场景与 guest actor 已落地。
- [x] 跨域 fingerprint 误比较、`capture_l1_anchor` 接线和 open-timeout 孤儿清理缺陷已修复。
- [x] 8 个真实场景全部通过并保留可复核证据。
- [x] 非 ignored 测试与 clippy 通过。
- [x] `helper_kill_saved` 与 `rollback_failure_incident` 已在人类在场会话执行通过。
- [x] 实现修复 PR #1211 已通过 22/22 检查并合并，post-merge `main` CI 成功。

### 5. 偏差

- 用户曾在 `2026-12-28` 暂停人类在场验收；`2026-12-29` 恢复后完成余下两项与最终
  8/8 复核，本卡在实现修复 PR #1211 合并及 post-merge main CI 成功后进入 Done。
- 初次 `finalize_saved` 暴露 TASK-476 的跨域 fingerprint 比较缺陷；真实 helper
  receipt 的 workbook metadata fingerprint 与 L1 file-digest fingerprint 不同域，
  已按 ADR-0121 D4 修正并保留 fail-closed 负测。
- 初次 `open_timeout` 暴露 helper 被立即强杀后 Excel 孤儿 PID `31060`；已核验
  `EXCEL.EXE` 路径与启动时间后仅终止该孤儿进程，并修复 abort 清理顺序后重跑通过。
- `helper_kill_saved` 初次运行因 `let _closed = child.stdin.take()` 延长 stdin
  写端生命周期，guest 收不到 EOF，父进程在 45 秒边界先超时；改为立即
  `drop(child.stdin.take())` 后通过。
- `rollback_failure_incident` 初次运行因 Excel 独占锁导致直接 `fs::write` 返回
  `os error 32`；改为先按完整身份核验并关闭测试自有 Excel 再注入离线 drift 后通过。
- 本轮工具调用存在 shell 元数据偏差：当前验收 turn 的严格 rollout 审计为
  `bash=19`（`shell_misuse=19`）；前一轮 TASK-479 审计复核为 `bash=4 + unknown("shell")=1`
  （应计 5，而非先前记录的 3），本轮在 LEDGER 追加更正。
- 2026-12-29 的人类在场验收与收口 turn 有 2 次误填 `shell="bash"`，均被 PreToolUse
  hook 重写为 PowerShell；该 turn `shell_misuse=2`，未影响结果或工作树。

### 6. 更合理做法

- 真实验收必须覆盖文件摘要域与 helper metadata 域的真实差异，不能只靠同域 fake。
- helper 任何 in-flight 请求失败都必须先给进程内清理机会；立即 `taskkill /T` 对
  不在 helper Job Object 内的 COM 启动 Excel 不可靠。
- Host kill、helper crash 与 rollback failure 使用全新临时工作簿副本和独立
  journal/shadow 根，失败时保留证据而不自动覆盖用户工作簿。

### 7. 遗留问题

- 8/8 真实验收与实现修复 PR #1211 / CI / merge / post-merge main CI 均已完成；本
  docs-only PR 独立回填 Done evidence。production `tools.json`、ToolBus、
  rollback recipe、assembly 继续关闭，留给后续生产接线卡。

### 8. 新增长期记忆

无；事实与剩余项记录在本卡和 `docs/audits/2026-12-28-excel-t22-wired-runtime-crash-acceptance.md`。

### 9. 给审阅者的关注点

1. `terminate_session` 的 pipe-close 后 15 秒 grace 是否能同时避免 open timeout Excel
   孤儿与长时间阻塞，且不改变正常 shutdown 路径。
2. `workbook_fingerprint` 跨域比较移除后，receipt binding 的 file digest、shadow
   equality、range/scalar 校验是否仍完整 fail-closed。
3. Harness 的 guest actor 与进程身份清理只触碰本轮自建 helper/Excel；
   `helper_kill_saved` 与 `rollback_failure_incident` 均已真实执行并通过。
