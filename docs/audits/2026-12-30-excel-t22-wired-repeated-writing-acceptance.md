# Excel T2.2 wired repeated and writing-state crash acceptance

日期：2026-12-30
基线：`96533d9a885051d28325fafb820d3c352cb9ab91`（`main`，TASK-483 / round 5 回填合并后）
范围：TASK-484；补齐 TASK-482 审计中 G6 的 wired-runtime 10/10 与
`writing` 状态 crash 证据。

## 1. 结论

**G6 的本轮剩余项 PASS。**

在当前 binary-private `WindowsExcelT22WiredRuntime` 上完成并通过：

- `finalize_saved` 单次与 10/10；
- `rollback` 单次与 10/10；
- `writing` 状态 Host kill/restart；
- `writing` 状态 helper crash；
- TASK-480 既有 saved/timeout/rollback-incident 场景的最终代码回归。

最终代码状态以串行 `--ignored --test-threads=1` 运行 12/12 通过，耗时
`153.30s`。每个场景结束后 `EXCEL.EXE=0`、helper=0；源 fixture 不变；10/10
每轮使用独立工作簿副本、runtime、journal/shadow 根与证据目录。

本轮没有修改 production `AdapterKind::Excel`、production CLI/assembly、ToolBus、
`tools.json`、`rollback/recipes.json`、公共 API、protocol schema、ErrorCode、
`Cargo.toml`/`Cargo.lock` 或依赖。production surface 继续 NO-GO。

## 2. 契约依据

- `docs/spec/excel-t22-production-tool-host-client.md` §9：要求在 current wired
  runtime 上完成单次与 10/10 `finalize_saved`、单次与 10/10 `rollback`，
  `writing` 与 `saved` 的 Host kill/restart、helper crash，以及最终
  `EXCEL.EXE=0`。
- `docs/spec/excel-t22-production-save-workflow.md` §9/§10：要求真实 save/restore、
  Host/helper crash、证据保留与 production gate 前零注册。
- `docs/audits/excel-production-gate-readiness-2026-12-29.md` §4/§5/§7：G6 明确缺
  wired `finalize_saved` 10/10、`rollback` 10/10 与 `writing` 状态 Host kill/restart、
  helper crash；并给出先补 G6、再做 T2.1 elevation 与 production wiring 的顺序。

## 3. Harness 改动

### 3.1 10/10 重复入口

`apps/agent-core/src/excel_t22_runtime_acceptance_tests.rs` 将单次
`finalize_saved` / `rollback` 收敛为单轮 helper，并新增两个默认 ignored 入口：

- `test_windows_excel_t22_wired_acceptance_finalize_saved_ten_cycles`
- `test_windows_excel_t22_wired_acceptance_rollback_ten_cycles`

每轮通过 `AcceptanceWorkspace::prepare` 创建独立证据根、工作簿副本、journal/
shadow 根与新 runtime，逐轮验证：

- `finalize_saved` 保留 committed post bytes，最终 journals=0、shadows=0；
- `rollback` 精确恢复 pre bytes，最终 journals=0、shadows=0；
- 每轮结束等待 acceptance 进程归零；
- 生成 `finalize-saved-10x` / `rollback-10x` 汇总日志，逐行包含每轮证据路径与
  pre/post digest。

### 3.2 `writing` Guest 与 crash 入口

`apps/agent-core/src/excel_t22_acceptance_support.rs` 为 Guest 增加
`GuestMode::OpenAndWait` 与通用 readiness marker：

- Guest 只执行 `startup_recovery + open_writable`，此时 helper journal family 为
  `starting/open/writing`；
- Guest 写入 `guest-open.ready` 后等待 stdin，不在该状态下调用
  `write_and_save`；
- `apps/agent-core/src/excel_t22_acceptance_crash_tests.rs` 新增：
  - `test_windows_excel_t22_wired_acceptance_host_kill_writing`
  - `test_windows_excel_t22_wired_acceptance_helper_kill_writing`

Host kill 场景只终止本轮 guest Host；新 runtime 的 startup recovery 必须返回
non-clean，后续 `open_writable` 必须返回 `Fatal`，`writing` journal 保留，
workbook bytes 与源 fixture 保持不变，最终 `EXCEL.EXE=0`、helper=0。

helper crash 场景只终止从 journal 读取并再次核验的 helper identity；helper 退出后
允许 Excel 暂时存活，随后必须由新 runtime 的 recovery provider 按 journal 中的完整
Excel identity 回收，再确认 `writing` journal 保留、gate 阻塞、workbook 不变与最终
进程归零。

### 3.3 移除 PowerShell 进程探测依赖

首次真实运行 `host_kill_writing` 时，原 harness 的 `Get-CimInstance Win32_Process`
探测通过 PowerShell 启动；本机 PowerShell 再次零输出挂起，15 秒有界探测超时，
测试失败并留下本轮 Excel PID 860。确认测试前 `EXCEL.EXE=0` 后，清理该测试自有
进程树，并将 harness 改为纯项目工具：

- 从 helper 自己发布并校验的 journal family 读取 helper/Excel 完整 identity
  （PID、creation FILETIME、executable path），并在 family 内检查一致性；
- 扩展既有 test-only `assistant-test-sleeper`，增加无 PowerShell、无 GUI、无网络的
  `--probe <pid>`：通过 `OpenProcess + GetProcessTimes +
  QueryFullProcessImageNameW` 输出 creation time 与 executable path，process 不存在
  使用独立退出码 3；
- `terminate_identity` 仍先复核完整 identity，再使用 `taskkill` 与有界轮询；
  Drop 在未捕获 identity 时从 journal 回填后再清理，避免失败路径遗留孤儿。

`apps/agent-core/src/excel_t22_acceptance_support.rs` 中不再启动 PowerShell。

## 4. 真实证据

源 fixture：

- `C:\Users\fexfe\AppData\Local\Temp\task480-wired-acceptance-20261228.xlsx`
- bytes：`1573`
- SHA-256：`81423ceb7af85a55ad86c8ee606b45d756a7f75871c427cde0e1577ffbc99654`

最终证据根：

- `C:\Users\fexfe\AppData\Local\Temp\task484-evidence-20261230-final`
- 完整 12/12 串行结果：`12 passed; 0 failed; 0 ignored; finished in 153.30s`
- 最终 `tasklist` 过滤结果：`EXCEL.EXE=0`、`assistant-excel-save-helper=0`

10/10 汇总日志：

- `task484-25604-1798610728877217700-finalize-saved-10x.summary.log`
- `task484-25604-1798610800805554100-rollback-10x.summary.log`

`writing` Host kill 证据：

- 目录：`task480-25604-1798610658889431500-host-kill-writing`
- `writing_ready journals=3 shadows=0 phases=["open", "starting", "writing"]`
- Host 终止后 recovery 仍保留 3 份 journal，后续 open 返回 `Fatal`；
- 终态：`PASS host_kill_writing writing_journal_retained gate_blocked workbook_unchanged EXCEL.EXE=0 helper=0`

`writing` helper crash 证据：

- 目录：`task480-25604-1798610649801231200-helper-kill-writing`
- helper 终止后新 runtime recovery 按完整 identity 回收残留 Excel；
- 终态：`PASS helper_kill_writing writing_journal_retained gate_blocked workbook_unchanged EXCEL.EXE=0 helper=0`

既有场景回归：

- `finalize-saved`、`rollback` 单次通过；
- `finalize-saved-01` 至 `finalize-saved-10` 全部通过，每轮
  `journals=0 shadows=0 EXCEL.EXE=0 helper=0`；
- `rollback-01` 至 `rollback-10` 全部通过，每轮
  `restored=81423ceb... journals=0 shadows=0 EXCEL.EXE=0 helper=0`；
- `open_timeout`、`close_timeout`、`quit_timeout`、
  `host_kill_saved`、`helper_kill_saved`、`rollback_failure_incident` 全部通过。

失败尝试保留在 `C:\Users\fexfe\AppData\Local\Temp\task484-evidence-20261230`：

- 第一次 `host-kill-writing` 失败于 PowerShell 进程探测超时；
- 第一次 `helper-kill-writing` 失败于 harness 在 recovery 前错误要求 Excel 已归零；
- 两次失败均保留证据目录；修正 harness 后重跑通过，未伪造成功日志。

## 5. 本地验证

- `cargo fmt --all --check` -> exit 0。
- `cargo clippy -p assistant-agent-core -p assistant-platform-windows --all-targets -- -D warnings`
  -> exit 0；仅仓库既有 `clippy::assert_is_empty` unknown-lint 提示。
- `cargo test -p assistant-agent-core --lib excel_t22` -> `22 passed; 0 failed`。
- `cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime -- --nocapture --test-threads=1`
  -> `8 passed; 0 failed; 12 ignored`。
- `cargo test -p assistant-agent-core --test excel_t22_runtime_check`
  -> `2 passed; 0 failed`。
- `cargo test -p assistant-platform-windows --bin assistant-test-sleeper`
  -> `3 passed; 0 failed`。
- `cargo test --workspace -- --skip test_excel_save_helper_binary --skip test_supervisor_
  --skip test_recovery_termination_ --skip test_controlled_process_drop_`
  -> exit 0；宿主机完整未过滤测试仍由 hosted Windows CI 覆盖。
- 真实 ignored 验收最终代码 -> `12 passed; 0 failed; finished in 153.30s`。

## 6. Gate 与剩余工作

- G6 本轮缺失项：**PASS**（wired `finalize_saved` 10/10、`rollback` 10/10、
  `writing` Host kill/restart 与 helper crash）。
- TASK-480 的 saved 状态 Host/helper crash、Open/Close/Quit hang 与 incident
  证据继续保持；不再缺 `writing` 状态覆盖。
- G7 仍是 T2.1 four read Tool production elevation；G8 仍缺 production
  `AdapterKind::Excel`、helper client/recovery composition-root wiring；G9 最终
  adapter pack、rollback recipe、ToolBus、production smoke 与独立 production review
  仍关闭。
- 本审计不开放 production surface；下一步仍是 ADR-0121 D9 第 5 步 T2.1 production
  elevation。

## 7. Closeout

- 实现 PR [#1229](https://github.com/snofin18/ai-assistant/pull/1229)：最终 head
  `92b7ec1a55e68b10c65bbd698f3a7f84532bfd02`；pull_request run `52698115878`
  11/11 checks success，push run `52698108386` 10 success + 1 skipped
  (`commitlint`)，0 failed、0 pending；merge
  `46e7ba414f85c2595b5340da1feda5440f28dc90` at `2026-12-30T07:19:16Z`；
  post-merge main CI run `52701941136` attempt 1 completed success
  （10 success + 1 skipped `commitlint`，0 failed）。
- 首个实现提交 `afddece` 仅因非 Windows 平台 unused import / dead-code lint 失败；
  `92b7ec1` 用 `#[cfg(windows)]` 收敛后三平台全绿，未改运行逻辑或放宽 lint。
- 独立 Done evidence PR 同步 TASK-484 Done、本审计 closeout、agent-core README、
  Stage 2、PLAN、README 与 LEDGER；不递归记录自己的 merge hash。
- 实现 turn `shell_misuse=5`，独立回填 turn 另有 1 次只读 `shell=bash` 失败，
  本任务累计 `shell_misuse=6`；均无文件写入影响。
- 所有真实证据均位于仓库外；仓库内仅保留 test-only harness、测试专用探针模式与
  audit/governance 记录。
