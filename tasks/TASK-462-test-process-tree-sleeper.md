# TASK-462 Test process-tree sleeper fixture

- 状态：**Done**
- 阶段：Stage 2 Excel / Windows platform test-process fixture hardening

---

## write scope

- `tasks/TASK-462-test-process-tree-sleeper.md`
- `crates/platform/windows/src/bin/assistant-test-sleeper.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_controlled_process_tests.rs`
- `crates/platform/windows/src/excel_process_watchdog_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

用纯 Rust、项目自有的测试 sleeper 二进制替换三处“外部系统命令当 sleep”的真实
父子进程树夹具，消除 `ping.exe` 启动阶段 `0xc0000142` 模态错误框造成的测试挂死，
同时保留真实父子树、身份校验、5 秒界限、PID 文件发布与全树回收语义。

## In scope

- 新增小型测试专用二进制 `assistant-test-sleeper`：
  - 根进程以当前可执行文件启动一个直接子进程；
  - 根进程在子进程运行期间保持存活；
  - 可选将直接子进程 PID 写入 `ASSISTANT_CONTROLLED_CHILD_PID_FILE`；
  - 子进程仅执行纯 Rust `thread::sleep`，无 GUI、网络、shell 或外部工具；
  - 输入/启动/发布/等待失败返回显式 `Err`，进程退出码非零，不等待用户输入。
- 将三处测试夹具切换到该二进制：
  - `excel_save_helper_recovery_provider_tests.rs`；
  - `excel_process_watchdog_tests.rs`；
  - `excel_save_helper_supervisor_binary.rs`。
- 后代识别仅匹配项目自有 sleeper 映像名，不再匹配 `PING.EXE` 等外部进程名。
- 三处 `Drop` 兜底终止整棵树并等待根/后代 PID 真正消失；测试断言同步覆盖。
- 更新 platform README 与 Stage 2/PLAN/README/LEDGER 的 Review 状态。

## Out of scope

- 不新增/修改任何 crate 依赖，不改 `Cargo.toml` 依赖段。
- 不改生产 `excel_process_watchdog_windows.rs`、`excel_save_helper_recovery_provider.rs`、
  helper server/control、COM、Excel 或公共 API/schema。
- 不改注册表、系统 ErrorMode、计划任务或宿主进程启动配置。
- 不保留 PowerShell/cmd 中间层，不使用 `timeout.exe`、`choice.exe` 或其他外部 sleep。
- 不启动真实 Excel、不进行人类在场验收。

## 必须遵守

1. 不得用任何系统工具充当 sleep；测试进程树由项目自有二进制自生子进程构成。
2. 后代进程身份只认该项目 sleeper 映像名，不依赖 `ping.exe` 等外部系统进程名。
3. 失败为显式 typed `Err`/非零退出，任何路径不得产生交互式窗口或等待用户输入。
4. 根进程在子进程运行期间保持存活，真实父子关系与既有测试语义不变。
5. `Drop` 必须终止整棵树并等待 PID 消失，不得留下孤儿。
6. 5 秒 identity/cleanup 界限、stale identity 不误杀、PID 文件发布机制保持不变。

## 验收

```powershell
cargo test -p assistant-platform-windows test_recovery_provider_terminates_real_controlled_process_tree
cargo test -p assistant-platform-windows test_windows_watchdog_
cargo test -p assistant-platform-windows recovery_termination_
cargo test -p assistant-platform-windows
cargo fmt --all --check
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

额外运行证据：

- 相关用例单线程与并发各 50 轮全部通过。
- System 日志无新增 `Application Popup` 事件 26。
- 运行后无残留 `PING.EXE` 或 `assistant-test-sleeper` 进程。
- 本次改动范围内不存在 `ping.exe`、`PING.EXE`、`Start-Process cmd.exe`，也不再用
  `127.0.0.1` 作为测试 sleep。

## DoD

- [x] 测试专用 sleeper 二进制实现父/子真实进程树、PID 文件发布与显式失败。
- [x] 三处夹具均移除系统 sleep 工具与 PowerShell 中间层，仅识别项目 sleeper 映像名。
- [x] 三处 `Drop` 均兜底整树终止并等待 PID 消失，无孤儿。
- [x] stale identity、5 秒界限、PID 发布与全树终止语义不变。
- [x] 单线程/并发各 50 轮、System 日志、残留进程、三平台 clippy 与治理门禁全绿。
- [x] PR/CI/merge/post-merge main CI 完成。

## 依赖

- TASK-428、TASK-437、TASK-438、TASK-461 均已完成。

<!-- ══ 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上的任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-462 Test process-tree sleeper fixture
【目标】用项目自有纯 Rust sleeper 替换 ping.exe 进程树测试夹具，消除 0xc0000142 模态框挂死
【write scope】仅：本卡、assistant-test-sleeper bin、三个测试文件、platform README、Stage 2、PLAN、README、LEDGER
【铁律】不新增依赖；真实父子树；显式 typed Err；5 秒界限与 stale identity 语义不变；Drop 整树终止并等 PID 消失
【禁止】禁止 ping/timeout/PowerShell sleep、PowerShell 中间层、外部进程名识别、注册表、真实 Excel/COM/生产 watchdog 改动
【验收】三处相关测试单线程/并发各 50 轮、System 无新增 Application Popup 26、无残留进程、来源 grep、三平台 clippy、fmt 与治理门禁
【依赖】TASK-428/437/438/461 Done
【疑问】无
```

### 2. 实际改动文件

- `tasks/TASK-462-test-process-tree-sleeper.md`
- `crates/platform/windows/src/bin/assistant-test-sleeper.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_provider_controlled_process_tests.rs`
- `crates/platform/windows/src/excel_process_watchdog_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`、`PLAN.md`、`README.md`、`LEDGER.md`

`Cargo.toml`、依赖、生产 watchdog/recovery/helper/COM 与公共 API/schema 均未改动；
sleeper 由 Cargo 自动发现为 bin target。

### 3. 验收输出摘要

- 新增测试专用 `assistant-test-sleeper`：根进程自启一个直接子进程，根在子进程运行期间
  保持存活，可选同目录临时文件 + 原子 rename 发布子 PID；stdin/stdout/stderr 全为
  null 且 Windows `CREATE_NO_WINDOW`。非法时长/取当前 exe/spawn/PID 写/等待失败均为
  显式 `SleeperError`、exit 2；失败清理先尝试 kill，再在同一 5 秒 deadline 内轮询
  子进程退出。
- recovery-provider、watchdog、supervisor-binary 三处夹具均移除 PowerShell/cmd/ping
  与外部 sleep 工具，只按项目 sleeper 映像名识别后代；三处保存后代完整 identity，
  `Drop` 在根已退出时仍按 identity 终止后代，并用同一 5 秒 deadline 回收根 handle
  与根/后代 PID，不再追加第二个 5 秒窗口。
- recovery controlled-process 夹具与测试移到同模块子文件，保持私有测试访问且避免
  900 行硬限；PID 读端只解析原子发布的完整文本。
- 独立复审首轮/次轮发现的问题（根退出后后代清理、spawn 失败泄漏、双 5 秒窗口、
  sleeper 错误清理跳过、PID 非原子发布、记录区非固定 9 节、handle 清理非
  kill-first、recovery spawn 失败丢失后代 identity、测试根被 PID 文件污染）已修复。
- 最终修复后复验：`cargo test -p assistant-platform-windows` 全绿（库 342 passed /
  8 ignored、helper 34 passed、sleeper 2 passed、supervisor 23 passed，其余集成测试与
  doctest 全绿）；`cargo test --workspace` 与 workspace clippy 全绿；
  4 组定向用例在 `--test-threads=1` 与 `--test-threads=8` 下各 50 轮（共 400 轮）
  全部通过；System `Application Popup` 事件 26 保持基线 5→5；运行后无残留
  `PING.EXE`/`assistant-test-sleeper` 进程及夹具临时文件。三平台 clippy、fmt、
  `git diff --check` 与六项治理门禁均通过。
- 独立复审最终轮确认 P0–P3 No findings：清理路径只使用预先捕获的完整 identity，
  不再按裸 PID 二次解析；`--terminate` 在任何 OS 调用前拒绝 0 PID、0 start、空/
  相对路径并 exit 2（4 个非法 CLI 输入实跑与 2 个 bin 单测）。
- CI 首轮 Windows 失败定位为 Cargo 包产物布局差异：单测可执行文件位于
  `target/.../build/<package>/<hash>/out`，旧 `parent().parent()` 找不到同一布局中的
  sleeper。现已改为最多 6 层 current-exe 祖先的有界查找（含 `deps`/`out`/包产物目录，
  单目录最多 64 项），并新增 watchdog 与 recovery 两条布局回归测试（sleeper 位于
  sibling hash 的 `out`，缺失返回 `None`）；找不到仍返回显式 `Fatal`，不搜索工作
  目录或任意路径。
- Done evidence：PR #1120 checks 22/22 completed（21 success + 1 skipped，0 failed）
  on push run `49773982560` and pull_request run `49773996237`；merge
  `c49630dbc740f2ec4760ae97356b080cce376eee`；post-merge main CI `49779847058`
  success（10 success + 1 skipped，0 failed）。

### 4. DoD 逐条核对

- [x] 测试专用 sleeper 二进制实现父/子真实进程树、PID 文件发布与显式失败。
- [x] 三处夹具均移除系统 sleep 工具与 PowerShell 中间层，仅识别项目 sleeper 映像名。
- [x] 三处 `Drop` 均兜底整树终止并等待 PID 消失，无孤儿；新增根先退出的 Drop 正测。
- [x] stale identity、5 秒界限、PID 发布与全树终止语义不变。
- [x] 最终修复后的单线程/并发各 50 轮、System 日志与残留进程复验。
- [x] PR/CI/merge/post-merge main CI 完成（实现 PR #1120 + 本 Done backfill PR）。

### 5. 偏差

- 产品/契约偏差：none。独立复审发现的 P1/P2/P3 已全部修复并最终复核 No findings。
- 工具通道偏差：最终主线程 `shell_misuse=19`（全部由项目 hook 重写为 Windows
  PowerShell；其余 exec_command 均显式使用 PowerShell）。
- 独立审查者 shell 字段偏差：累计 3（首轮 2、次轮 1、最终轮 0），均由 hook 重写。

### 6. 更合理做法

- 将 recovery controlled-process 专用夹具移到同模块私有子文件，降低主测试文件长度而
  不改变测试模块路径的私有访问边界。
- 后代完整 identity 在 PID 发布后立即捕获并随 fixture 保存，使 `Drop` 在根已消失时
  仍能按 creation time + executable path 终止孤儿后代，而不是只轮询 PID。
- 清理统一使用单个 5 秒 deadline：根/后代终止、根 handle 有界轮询、PID 消失轮询
  共享同一预算，避免 5+5 秒串行等待或无界 `wait()`。
- handle 回收先立即 `kill` 再在同一 deadline 内 `try_wait`；recovery spawn 半途
  失败时保留已读到的 child PID/identity 并清理；测试根拆成外层夹具目录与
  `journals` 子目录，PID 文件不进入 recovery 扫描根。
- 清理不接受“刚从裸 PID 查出”的 identity：只有 spawn 后已预先捕获的完整 identity
  才能作为终止目标；没有该 identity 时仅通过仍持有根 handle 的树终止路径清理，避免
  PID 复用误杀。

### 7. 遗留问题

- 无生产遗留。测试执行提示：`cargo test -p assistant-platform-windows <filter>` 会构建
  同包 bin；在干净 target 上单独使用 `--lib` 不构建 sleeper，目标用例应使用包级验收
  命令。
- CI 观察项（非本卡产物）：pull_request Windows 首跑命中既有
  `crates/platform/windows/tests/excel_save_helper_binary.rs` PowerShell 进程身份探针
  冷启动超过 5 秒的抖动；仅重跑失败 job 后通过，未改该既有测试。建议另卡移除该
  PowerShell 身份探针，避免 CI 偶发超时。

### 8. 新增长期记忆

- 无；本卡证据记录在任务卡、platform README 与 LEDGER。

### 9. 给审阅者的关注点

优先审阅：三处 `Drop` 是否在根前退出的场景按已保存后代 identity 终止并等 PID
消失；spawn 失败是否进入清理且不泄漏；所有清理是否共享 5 秒 deadline 且无阻塞
`wait()`；sleeper 失败清理与 PID 原子发布；是否移除全部 PowerShell/cmd/ping 与
系统 sleep 工具；是否未改依赖、生产代码、公共 API/schema 或启动真实 Excel/COM。
