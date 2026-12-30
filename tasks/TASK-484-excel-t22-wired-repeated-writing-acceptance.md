# TASK-484 Excel T2.2 wired repeated and writing-state crash acceptance

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / wired-runtime repeated and writing-state crash acceptance
- 依赖：TASK-478 / TASK-480 Done；ADR-0121 Accepted；
  `docs/spec/excel-t22-production-tool-host-client.md` §9

---

## write scope

- `tasks/TASK-484-excel-t22-wired-repeated-writing-acceptance.md`
- `apps/agent-core/src/excel_t22_runtime_acceptance_tests.rs`
- `apps/agent-core/src/excel_t22_acceptance_crash_tests.rs`
- `apps/agent-core/src/excel_t22_acceptance_support.rs`
- `apps/agent-core/src/excel_t22_runtime.rs`
- `apps/agent-core/src/excel_t22_runtime_tests.rs`
- `apps/agent-core/README.md`
- `crates/platform/windows/src/bin/assistant-test-sleeper.rs`
- `crates/platform/windows/README.md`
- `docs/audits/2026-12-30-excel-t22-wired-repeated-writing-acceptance.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

补齐 TASK-482 审计中 G6 的剩余 wired-runtime 真实验收：在当前
`WindowsExcelT22WiredRuntime` 上完成 `finalize_saved` 10/10、`rollback` 10/10、
`writing` 状态 Host kill/restart 与 helper crash，保留仓库外证据并确认每轮/最终
`EXCEL.EXE=0`、helper=0、用户文件不被隐式覆盖、journal/shadow 证据按契约保留。

## In scope

- 在现有默认 ignored wired-runtime acceptance 模块中增加：
  - `finalize_saved` 10 轮入口，每轮使用独立工作簿副本、runtime、证据子目录与日志；
  - `rollback` 10 轮入口，每轮精确恢复源文件并确认无 journal/shadow 残留；
  - `writing` 状态 Host kill/restart 场景：Guest 完成 writable open 后停在
    `writing` 状态，父测试仅终止已核验的 Host，再以新 runtime 启动恢复，确认
    journal 保留、gate 阻塞、文件未被隐式覆盖且进程收敛；
  - `writing` 状态 helper crash 场景：同一 `writing` 状态下仅终止已按完整身份核验
    的 helper，确认 Guest 有界退出、新 runtime 恢复 fail-closed、证据保留且最终
    `EXCEL.EXE=0`/helper=0。
- 扩展现有测试专用 Guest/fixture/support 能力，支持 `open_and_wait` 模式、通用
  readiness marker、独立轮次日志和可追溯汇总日志；不得进入普通 CI 或 production 路径。
- 将 wired acceptance 的进程 identity 探测从 PowerShell 移到项目自有
  `assistant-test-sleeper --probe` 与 helper journal family 完整 identity，避免
  PowerShell 零输出挂起导致真实验收失败或遗留进程。
- 如真实运行暴露当前 binary-private wired runtime 的验收接线缺陷，只修复该私有
  wired-runtime/test-only harness 并补回归；若缺陷位于更底层共享/公共边界且超出本卡
  write scope，停止并记录 DRIFT。
- 人类在场执行已有单次 `finalize_saved`/`rollback` 与新增 10/10、writing crash
  入口，保存完整仓库外证据；同步审计、卡、agent-core README、Stage 2、PLAN、
  README、LEDGER，并完成 PR/CI/merge/post-merge main CI 与独立 Done evidence。

## Out of scope

- 不修改 production `AdapterKind::Excel`、production CLI/assembly、ToolBus、
  `tools.json`、`rollback/recipes.json`、Adapter JSON、公共 API、protocol schema、
  ErrorCode、`Cargo.toml`/`Cargo.lock` 或依赖。
- 不修改 helper control/journal v2 协议、recovery provider 清理矩阵或平台 runner
  公共边界；不扩大可写工作簿范围，不接触用户真实工作簿。
- 不把 TASK-469 direct-helper 10/10、TASK-480 的 saved 单次证据或 TASK-481
  test-only T2.1 10/10 冒充本卡缺少的证据。
- 不修改既有 TASK-480 已通过的 saved/timeout/incident 断言，不放宽任何测试判据。

## 必须遵守

1. 每个真实场景前确认 `EXCEL.EXE=0` 与 helper=0；结束后必须收敛到同一状态。
2. 只使用仓库外显式 `.xlsx` fixture 的临时副本和仓库外证据目录；源 fixture 全程不变。
3. 每轮独立创建 runtime/handler/workbook/evidence；任一失败都保留证据并返回 typed `Err`。
4. 进程终止只能针对本测试拥有的 Child 或完整 PID/creation FILETIME/path 核验通过的身份。
5. `writing` 崩溃证据必须保留 `writing` journal、阻止后续 open/write，且不得自动保存、
   覆盖或删除 shadow/journal；`EXCEL.EXE` 与 helper 最终均为 0。
6. 新增真实入口保持默认 ignored，普通 CI 不启动真实 Excel/COM。
7. 不新增依赖、不新增 `unsafe`、不放宽 lint、不修改公共接口/schema。
8. 热点文件写前 `guard acquire`、写后立即 `guard release`；`exec_command` 首选
   PowerShell，零输出挂起时按既有主机规则留证并回退 `cmd`。

## 验收命令

```powershell
cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime -- --list --ignored
cargo test -p assistant-agent-core --lib excel_t22
cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime -- --nocapture --test-threads=1
cargo test -p assistant-agent-core --test excel_t22_runtime_check
cargo fmt --all --check
cargo clippy -p assistant-agent-core --all-targets -- -D warnings
cargo test -p assistant-agent-core --lib excel_t22
cargo test --workspace -- --skip test_excel_save_helper_binary --skip test_supervisor_ --skip test_recovery_termination_ --skip test_controlled_process_drop_
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

真实 ignored 入口需显式设置仓库外 fixture/evidence 环境变量，串行执行：

```powershell
$env:TASK480_ACCEPTANCE_WORKBOOK = '<repo-external-fixture.xlsx>'
$env:TASK480_ACCEPTANCE_EVIDENCE_DIR = '<repo-external-evidence-dir>'
cargo test -p assistant-agent-core --bin assistant-agent-core `
  excel_t22_runtime::tests::acceptance::test_windows_excel_t22_wired_acceptance_finalize_saved_ten_cycles `
  -- --exact --ignored --nocapture --test-threads=1
```

预期：`finalize_saved` 10/10 与 `rollback` 10/10 全部通过；`writing` Host kill 与
helper crash 均保留 journal、gate 阻塞、文件不漂移、最终 `EXCEL.EXE=0` helper=0；
非 ignored 回归与全部治理门禁 PASSED。

## DoD

- [ ] 新增默认 ignored 的 `finalize_saved` 10/10 与 `rollback` 10/10 入口及每轮独立证据。
- [ ] 新增默认 ignored 的 `writing` 状态 Host kill/restart 与 helper crash 入口。
- [ ] 人类在场真实执行单次、10/10 与两项 writing crash；所有场景通过且保留仓库外证据。
- [ ] 每轮及最终 `EXCEL.EXE=0`、helper=0；源 fixture 不变；失败路径保留 journal/shadow。
- [ ] 非 ignored 专项、runtime-check、fmt/clippy、workspace 与治理门禁通过。
- [ ] 未修改 production surface、公共 API/schema、依赖或 Adapter JSON。
- [ ] 独立 review、PR/CI/merge、post-merge main CI 与独立 Done evidence 完整。

<!-- 分界线：以上为卡片正文，Orchestrator 所有，Implementer 只读。
     以下由 Implementer 填写执行记录。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-484 Excel T2.2 wired repeated and writing-state crash acceptance
【目标】补齐 G6 的 wired-runtime 10/10、writing Host/helper crash 真实验收与进程探测稳定性
【write scope】仅：TASK-484、wired acceptance test/support/crash/runtime 文件、test sleeper probe、crate README、审计、Stage 2、PLAN、README、LEDGER
【铁律】真实 Excel/helper；journal/shadow 证据保留；完整 identity 才可终止；源 fixture 不变；不改 production surface/API/schema/依赖
【禁止】不改 AdapterKind/CLI assembly/ToolBus/tools.json/rollback recipe/Adapter JSON；不把旧证据冒充新执行
【验收】非 ignored 回归/clippy/fmt/workspace/治理门禁；最终代码真实 ignored 12/12 串行通过
【依赖】TASK-478/480 Done；ADR-0121 Accepted；spec §9；TASK-482 审计 G6 建议
【疑问】无
```

### 2. 实际改动

- `apps/agent-core/src/excel_t22_runtime_acceptance_tests.rs`：
  - 新增默认 ignored 的 `finalize_saved` 10/10 与 `rollback` 10/10 入口；
  - 将单轮执行抽为可复用函数，每轮创建独立 workbook/runtime/journal/shadow/evidence；
  - 逐轮日志记录 evidence 路径、pre/post digest 与 `EXCEL.EXE=0 helper=0`；
  - 汇总写入 `finalize-saved-10x` / `rollback-10x` summary log。
- `apps/agent-core/src/excel_t22_acceptance_support.rs`：
  - 增加 `GuestMode::OpenAndWait`、通用 readiness marker 与 `spawn_guest_with_mode`；
  - 从 helper journal family 读取并校验一致的 helper/Excel 完整 identity；
  - 移除 acceptance support 中全部 PowerShell 进程探测，改为
    `assistant-test-sleeper --probe <pid>`；
  - `OwnedGuest::Drop` 在 identity 尚未捕获时从 journal 回填后清理；
  - 增加仓库外 10 轮汇总日志写入。
- `apps/agent-core/src/excel_t22_acceptance_crash_tests.rs`：
  - 新增 `writing` 状态 Host kill/restart 与 helper crash 两个默认 ignored 入口；
  - Host kill 场景通过 `child.kill` 终止本轮 Host，验证 recovery gate blocked 与 workbook 不变；
  - helper crash 场景从 journal identity 核验后只终止 helper，再由新 runtime recovery
    按 Excel identity 回收残留 Excel，最后断言 `EXCEL.EXE=0`/helper=0。
- `crates/platform/windows/src/bin/assistant-test-sleeper.rs`：
  - 增加 test-only `--probe <pid>`，以 `OpenProcess + GetProcessTimes +
    QueryFullProcessImageNameW` 返回 creation FILETIME 与 executable path；
  - 进程不存在使用独立退出码 3，不弹窗、不联网、不调用 PowerShell/外部 sleep 工具；
  - `--terminate` 共享完整 identity 读取逻辑，终止前仍逐字段校验。
- `crates/platform/windows/README.md` 与 `apps/agent-core/README.md` 记录上述
  test-only 变化；新增 `docs/audits/2026-12-30-excel-t22-wired-repeated-writing-acceptance.md`。
- 同步 TASK-484、Stage 2 G18、PLAN、README、LEDGER。
- 未修改 production `AdapterKind::Excel`、production CLI/assembly、ToolBus、
  `tools.json`、rollback recipe、Adapter JSON、公共 API/schema、依赖或 `Cargo.toml`/
  `Cargo.lock`。
- 独立 Done evidence 回填只同步本卡状态/记录、审计 closeout、agent-core README、
  Stage 2、PLAN、README 与 LEDGER，不改实现范围。

### 3. 验收输出摘要

- `cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime -- --list --ignored`
  -> `12 tests, 0 benchmarks`。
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
  -> exit 0，0 failed；本机 PowerShell 依赖项使用既有 skip-list，完整未过滤由 hosted CI 覆盖。
- 最终代码真实 Excel/COM ignored 验收：
  `cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime::tests::acceptance -- --ignored --nocapture --test-threads=1`
  -> `12 passed; 0 failed; 0 ignored; finished in 153.30s`。
- 最终证据根：`C:\Users\fexfe\AppData\Local\Temp\task484-evidence-20261230-final`。
  - `finalize-saved-10x` 与 `rollback-10x` summary 各 10 轮全部 PASS；
  - Host kill writing：`writing` journal 3 份保留、recovery gate blocked、workbook 不变；
  - helper kill writing：新 runtime recovery 回收残留 Excel，`writing` journal 保留；
  - 12/12 结束后 `tasklist` 无 `EXCEL.EXE` 与 helper；
  - 源 fixture `1573` bytes，SHA-256
    `81423ceb7af85a55ad86c8ee606b45d756a7f75871c427cde0e1577ffbc99654` 全程不变。
- 首次失败证据保留在 `C:\Users\fexfe\AppData\Local\Temp\task484-evidence-20261230`：
  - 首次 `host-kill-writing` 因 PowerShell 进程探测零输出挂起、15 秒超时失败；确认测试前
    无 Excel 后清理测试自有 Excel PID 860，再改用 sleeper probe + journal identity；
  - 首次 `helper-kill-writing` 因 harness 在 recovery 前错误要求 Excel 已归零失败；
    修正为先由新 runtime recovery 按 identity 回收，再断言归零；
  - 两次修正后最终 12/12 通过，未覆盖失败证据。
- 治理门禁：`verify-schemas` 7/0E PASSED；`codegen --check` 0 drift/0E；
  `check-migrations` 5 files/5 entries/2 crates PASSED；`hygiene` 647/0E/352W；
  `memory-counts` 10/0E/1W；`adr-index` 110/0E/0W；`check-comments` 647/0E/80W；
  `card-check` 387/0E/882W；`check-ledger` plan_date=ledger_last_date=2026-12-30
  /0E/0W；`docscan` 924/0E/183W；`refscan` 1617/0E/0W；`git diff --check` PASSED。
- 实现 PR [#1229](https://github.com/snofin18/ai-assistant/pull/1229)：最终 head
  `92b7ec1a55e68b10c65bbd698f3a7f84532bfd02`；pull_request run `52698115878`
  11/11 checks success，push run `52698108386` 10 success + 1 skipped
  (`commitlint`)，0 failed、0 pending；merge
  `46e7ba414f85c2595b5340da1feda5440f28dc90` at `2026-12-30T07:19:16Z`；
  post-merge main CI run `52701941136` attempt 1 completed success
  （10 success + 1 skipped `commitlint`，0 failed）。

### 4. DoD 核对

- [x] 新增默认 ignored 的 `finalize_saved` 10/10 与 `rollback` 10/10 入口及每轮独立证据。
- [x] 新增默认 ignored 的 `writing` 状态 Host kill/restart 与 helper crash 入口。
- [x] 人类在场真实执行单次、10/10 与两项 writing crash；最终代码 12/12 通过并保留仓库外证据。
- [x] 每轮及最终 `EXCEL.EXE=0`、helper=0；源 fixture 不变；失败路径保留 journal/shadow。
- [x] 非 ignored 专项、runtime-check、fmt/clippy、workspace（宿主既定 skip-list）与治理门禁通过。
- [x] 未修改 production surface、公共 API/schema、依赖或 Adapter JSON。
- [x] 独立 review、实现 PR #1229 CI/merge、post-merge main CI 已完成；本独立
      Done evidence PR 完成最终文档回填。

### 5. 偏差

- 首次 `host_kill_writing` 暴露 test-only harness 的 PowerShell identity 探测在宿主机
  零输出挂起；已改为 helper journal + 项目自有 `assistant-test-sleeper --probe`，未放宽
  identity 校验。失败遗留的测试自有 Excel PID 860 已确认归属后清理。
- 首次 `helper_kill_writing` 的 harness 顺序错误地把“helper 已死”等同于“Excel 已退出”；
  已改为由新 runtime recovery 按 journal 中的完整 Excel identity 回收后再断言归零。
- 本轮有 5 次只读 `exec_command` 误填 `shell="bash"`（文件读取/搜索/状态检查失败，无写入影响），
  因此实现 turn 最终 `shell_misuse=5`。其余命令在 PowerShell 零输出挂起后按既定主机规则
  使用 `cmd`，并在记录中区分。
- PR #1229 首个提交 `afddece` 曾因非 Windows 平台的 `unused imports` /
  `ProcessNotFound` dead-code 告警在 Ubuntu/macOS clippy 失败；提交 `92b7ec1` 为仅
  Windows 使用的 import/变体增加 `#[cfg(windows)]` 后，最终 head 的 Ubuntu、macOS、
  Windows CI 全绿，未改运行逻辑或放宽 lint。
- 独立 Done evidence turn 另有 1 次只读 `shell="bash"` 的 `gh` 查询因 WSL 中找不到
  `gh` 失败（无写入影响）；本任务累计 `shell_misuse=6`，Review 行保留实现 turn 的
  按 turn 计数 `5`。

### 6. 更合理做法

- 重复验收不应复用同一 runtime/工作簿/证据根；每轮独立创建可把 cleanup 与状态泄漏直接
  暴露为失败，同时让 summary 日志可逐轮追溯。
- `writing` crash 的 Excel 清理属于 recovery provider 职责，测试不能在新 runtime
  recovery 前先要求进程归零，否则会掩盖或误判正确的 identity cleanup 路径。
- acceptance harness 不应依赖宿主机 PowerShell 做确保安全的 identity 探测；
  复用项目自有 test-only binary 与 helper journal 完整 identity 更确定、可离线复现。

### 7. 遗留问题

- TASK-484 实现 PR #1229、CI、merge 与 post-merge main CI 已完成；本独立 Done evidence
  PR 负责最终回填。
- G7 T2.1 four read Tool production elevation、G8 production `AdapterKind::Excel`/
  helper client/recovery assembly wiring、G9 最终 adapter pack/ToolBus/rollback recipe/
  production smoke/独立 review 仍关闭。
- `PL-115` 中仍保留的 unmaintained 豁免仍须在 `2026-12-31` 前复审。

### 8. 新增长期记忆

无；未修改 `docs/memory/*` 或 `MEMORY.md`。测试-only probe 与验收事实记录在本卡、
`apps/agent-core/README.md`、`crates/platform/windows/README.md` 与审计文档。

### 9. 给审阅者的关注点

1. 核对 10/10 每轮是否确实独立创建工作簿副本/runtime/证据根，且逐轮无 journal/shadow
   残留与文件 digest 漂移。
2. 核对 `writing` helper crash 是否由新 runtime recovery 按完整 identity 回收 Excel，
   并保留 `writing` journal、阻塞 gate、保持 workbook 不变。
3. 核对 `assistant-test-sleeper --probe` 是否保持 test-only、无 PowerShell/GUI/网络依赖，
   且进程缺失/身份漂移仍 fail-closed；核对未改 production surface、公共 API/schema/依赖。
