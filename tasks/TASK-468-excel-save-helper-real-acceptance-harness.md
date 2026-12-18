# TASK-468 Excel save-helper real COM acceptance harness

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper real acceptance harness
- 依赖：TASK-407、TASK-409、TASK-444、TASK-450、TASK-457、TASK-459、TASK-460、TASK-461、TASK-463、TASK-464、TASK-465、TASK-466 Done；ADR-0113、ADR-0118、ADR-0120 Accepted
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-468-excel-save-helper-real-acceptance-harness.md`
- `crates/platform/windows/tests/excel_save_helper_real_acceptance.rs`（新增）
- `crates/platform/windows/tests/support/excel_save_helper_acceptance_process.rs`（新增）
- `crates/platform/windows/tests/support/excel_save_helper_acceptance_ipc.rs`（新增）
- `crates/platform/windows/tests/support/excel_save_helper_acceptance_journal.rs`（新增）
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

为真实 `assistant-excel-save-helper` 进程补齐可重复使用、默认 ignored 的人类在场验收驱动：
严格走认证 IPC 与
`start_session -> open_writable -> execute_scalar_save -> heartbeat -> rollback -> shutdown`，
并在真实临时 `.xlsx` 上核验 receipt、保存前后 digest、逐字节回滚、phase journal、shadow
清理、helper 退出与 `EXCEL.EXE=0`。本卡只交付并验证 harness；真实 Excel/COM 的执行
证据留给获得明确人类在场确认后的下一张验收卡。

## In scope

- 新增 `crates/platform/windows/tests/excel_save_helper_real_acceptance.rs`：
  - 单次与 10/10 重复两个 `#[ignore]` 验收入口；
  - 读取 `EXCEL_SAVE_HELPER_ACCEPTANCE_WORKBOOK` 指向的真实本地 `.xlsx` 只读源夹具，
    每轮复制到独立临时目录，不触碰源文件；
  - 通过 `assistant_ipc` 公共客户握手和 `LocalControlRequest/Response` 驱动真实 helper
    binary；以最小 test-only 进程控制完成 helper 身份捕获、启动和有界清理；
  - 验证 accepted phase 序列、`execute_scalar_save` 分层 receipt、稳定 post-save digest、
    `rollback` 后字节与 digest 精确恢复、终态 shadow 为空、journal 含
    `starting/open/writing/saved/closing/terminal`、helper exit 0 与最终 `EXCEL.EXE=0`；
  - 提供无真实进程依赖的协议/配置构造单测，覆盖 exact save payload 与唯一请求序列。
- 在 `crates/platform/windows/README.md` 记录人类在场运行命令、环境变量、前置
  `EXCEL.EXE=0` 条件、证据目录保留与非默认执行边界。
- 同批同步本任务卡、Stage 2 计划、`PLAN.md`、`README.md` 与 `LEDGER.md`。

## Out of scope

- 不在本卡运行 ignored 真实 GUI 验收、不启动真实 Excel/COM、不代写“已通过”的 1/1 或 10/10。
- 不修改产品代码、测试断言、依赖、`Cargo.toml`/`Cargo.lock`、schema、公共 API、ErrorCode、
  `tools.json`、ToolBus、rollback recipe、production assembly 或注册任何 Tool。
- 不修改 TASK-444 的历史 crash acceptance，不冒充 `EXCEL.EXE` 宿主收敛证据。
- 不读取或覆盖用户工作簿；不把 `open_writable` 的 Excel identity 改为由 Host 构造。

## 必须遵守

1. ignored 默认不运行；任何真实执行必须显式 `--ignored` 且有人类在场确认。
2. 每轮必须使用新的 workbook 副本、helper 进程、journal root、shadow root 和 IPC session。
3. 启动前若存在任何 `EXCEL.EXE` 必须 fail-closed；结束时必须确认 `EXCEL.EXE=0`。
4. request payload 必须匹配 Accepted ADR-0120/ADR-0118 形状，unexpected 字段或路径漂移即失败。
5. 热点文件写前先 `guard acquire`，写完立即 `guard release`；不得 `--force`。
6. `exec_command` 必须显式使用 `shell: "powershell"`；不得伪造未运行的真实验收。
7. 实现 PR 必须 base=main、checks>=11、pending=0、failed=0、`MERGEABLE` 且
   `mergeStateStatus=CLEAN`；回填 Done 时另走独立 evidence backfill PR。

## 验收命令

```powershell
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance
cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance -- --list
cargo test -p assistant-platform-windows
cargo test --workspace
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

人类在场（不在本实现槽执行）的后续运行入口：

```powershell
$env:EXCEL_SAVE_HELPER_ACCEPTANCE_WORKBOOK = '<repo-external-real-local.xlsx>'
cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance -- --ignored --nocapture --test-threads=1
```

预期：实现槽仅证明 harness 编译、列出、普通构造单测与全套仓库门禁全绿；真实
`.xlsx` 的单次/10 次验收结果不得在本卡预写，必须由后续人类在场执行产生。

## DoD

- [ ] ignored 单次与 10/10 真实 helper 验收入口已新增并在 `--list` 中可见。
- [ ] 真实执行路径完整覆盖认证 IPC、open/save/heartbeat/rollback/shutdown、receipt、digest、
  journal、shadow、helper exit 与 `EXCEL.EXE=0` 断言。
- [ ] 普通测试验证 exact save payload、请求绑定与配置失败路径，且不启动真实 Excel。
- [ ] README 写明人类在场前置条件、命令和证据目录，不伪称验收已执行。
- [ ] package/workspace、fmt、clippy、治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 与独立 Done evidence backfill 完成。

<!-- ══ 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-468 Excel save-helper real COM acceptance harness
【目标】新增默认 ignored 的真实 helper 单次/10 次 scalar-save+rollback 验收驱动并记录运行边界
【write scope】仅：本卡、新增 real acceptance test、platform README、Stage 2、PLAN、README、LEDGER
【铁律】真实证据不得预写；真实 Excel 明确留后续人类在场；不改产品/依赖/schema/公共 API/tools.json
【禁止】本卡运行 ignored 真实 GUI；不开放 production surface；不读取用户工作簿；不冒充验收通过
【验收】fmt/clippy、package/workspace test、harness --list 与非 ignored 单测、六项治理门禁、diff-check
【依赖】TASK-407/409/444/450/457/459/460/461/463/464/465/466 Done；ADR-0113/0118/0120 Accepted
【疑问】无
```

### 2. 实际改动文件

- `tasks/TASK-468-excel-save-helper-real-acceptance-harness.md`
- `crates/platform/windows/tests/excel_save_helper_real_acceptance.rs`（新增）
- `crates/platform/windows/tests/support/excel_save_helper_acceptance_process.rs`（新增）
- `crates/platform/windows/tests/support/excel_save_helper_acceptance_ipc.rs`（新增）
- `crates/platform/windows/tests/support/excel_save_helper_acceptance_journal.rs`（新增）
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

产品代码、依赖、`Cargo.toml`/`Cargo.lock`、公共 API/schema、ToolBus、`tools.json`、
rollback recipe、recovery registration 与 production assembly 均未改动；未运行 ignored
真实 Excel/COM 验收。

### 3. 验收输出摘要

- `cargo fmt --all --check`：exit 0。
- `cargo clippy --all-targets -- -D warnings`：exit 0；仅有仓库既有
  `unknown_lints: clippy::assert_is_empty` 提示，无新增 lint 错误。
- `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance`：
  `3 passed; 0 failed; 2 ignored`；两个 ignored 即人类在场单次与 10/10 真实入口。
- `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance -- --list`：
  5 个测试可见（3 个普通单测 + 2 个 ignored 真实入口）。
- `cargo test -p assistant-platform-windows`：exit 0；库测试 `378 passed; 0 failed;
  8 ignored`，helper binary `50 passed`，其余集成套件与 doctest 全部通过。
- `cargo test --workspace`：最终 `--quiet` 整轮 exit 0，全部 workspace 测试与 doctest 通过。
  首次整轮曾有一条既有 `test_recovery_provider_terminates_real_controlled_process_tree`
  冷启动 flake；该用例 exact 单跑 `1 passed`，随后完整重跑全绿。
- `cargo run -q -p xtask -- hygiene`：`0 errors; 312 warnings`，verdict PASSED。新增软警告
  包括主 harness 文件 838 行（超 600 建议线，低于 900 硬线）及 6 个校验/解析 helper
  的圈复杂度；无阻塞错误，其余为仓库既有警告。
- `cargo run -q -p xtask -- check-comments`：`0 errors`，verdict PASSED。
- `cargo run -q -p xtask -- card-check`：`0 errors`，verdict PASSED。
- `cargo run -q -p xtask -- docscan`：`0 errors`，verdict PASSED。
- `cargo run -q -p xtask -- refscan`：`0 errors, 0 warnings`，verdict PASSED。
- `cargo run -q -p xtask -- check-ledger`：`0 errors, 0 warnings`，verdict PASSED。
- 补充门禁：`verify-schemas` 7/7、`codegen --check` 0 drift、`memory-counts` 0 errors
  （仅既有 `paint.md` 归档阈值警告）、`adr-index` 0 errors、`assistant-core arch::`
  10 passed、`cargo deny check` advisories/bans/licenses/sources ok。
- 普通单测覆盖 exact `start_session` / `open_writable` / `execute_scalar_save` payload、
  request envelope binding、缺失 workbook env 与相对 evidence root 的 typed fail-closed、
  ADR-0120 receipt 全字段与 resolved range 漂移负例、phase journal 与 accepted save
  response 同源及 receipt 漂移负例；不启动 helper 或 Excel。
- 独立复核首轮指出的 P2/P3 均已修正：UNC/映射盘在 evidence 创建前校验、journal 逐字段
  绑定 helper/Excel/request/workbook/response、receipt 精确字段集与 A1 范围断言、
  `tasklist`/`taskkill`/identity probe 全部有界超时、失败路径显式终止并 reap helper 后
  等待 `EXCEL.EXE` 收敛，以及 README/LEDGER 事实同步。
- `git diff --check`：exit 0。
- `guard status`：最终 `NONE`；此前遗留的 4 把过期锁已按原 owner 释放。
- Done evidence：PR #1142 checks 22/22 completed（21 success + 1 skipped，0 failed；
  push run `50229454550` / pull_request run `50229506549`）；merge
  `d6e428cd38f19b3740a519382d3dd3b634d9ef81` at `2026-12-18T05:17:46Z`；post-merge
  main CI `50231134389` success（10 success + 1 skipped，0 failed）。

### 4. DoD 逐条核对

- [x] ignored 单次与 10/10 真实 helper 验收入口已新增并在 `--list` 中可见。
- [x] 真实执行路径完整覆盖认证 IPC、open/save/heartbeat/rollback/shutdown、receipt、digest、
  journal、shadow、helper exit 与 `EXCEL.EXE=0` 断言。
- [x] 普通测试验证 exact payload、请求绑定与配置失败路径，且不启动真实 Excel。
- [x] README 写明人类在场前置条件、命令和证据目录，不伪称验收已执行。
- [x] package/workspace、fmt、clippy、治理门禁全绿。
- [x] PR/CI/merge/post-merge main CI 与独立 Done evidence backfill 完成（PR #1142 /
  merge `d6e428c` / main CI `50231134389` success）。

### 5. 偏差

- 实现阶段曾遗留 4 把 `codex-468-harness-01` stale guard 锁；已按原 owner 显式释放，
  最终 `guard status=NONE`，未使用 `--force`。
- `exec_command` 主实现线程审计累计 `shell_misuse=9`：前序实现阶段 2 次，继续审查与补丁
  期间 7 次误填非 PowerShell shell 字段；实际命令由环境 hook/Windows PowerShell 执行，
  之后全部显式使用 PowerShell。第二次独立复核代理另自报 2 次字段误填（只读、未写入）。
  产品代码与证据链不受影响，但需向审阅者如实披露。
- 本卡仅交付并验证 harness；真实 Excel/COM、`EXCEL.EXE=0` 的实际人类在场执行证据
  按卡片契约留给独立验收卡，未伪造或预写。
- **DRIFT-468-1（已收口）**：独立复核发现卡片正文 write scope 最初只列
  `crates/platform/windows/tests/excel_save_helper_real_acceptance.rs`，但单文件硬上限为
  900 行，完整进程/IPC/receipt/journal 校验拆到同目录 3 个 test-only `#[path]` 支撑模块：
  `excel_save_helper_acceptance_process.rs`、`excel_save_helper_acceptance_ipc.rs`、
  `excel_save_helper_acceptance_journal.rs`。这不是新 crate、依赖、测试目标或产品边界，
  但文件清单超出初始卡面 write scope。人类已明确批准将这 3 个 test-only 支撑文件纳入
  TASK-468 write scope；本卡 write scope 已在提交前同步，随后继续提交、PR、CI、merge 与
  Done evidence backfill。未修改产品边界、依赖、schema 或 production surface。
- `LEDGER.md` 的 `DRIFT-468-1` 行首次写入时漏取 guard；已立即补取
  `codex-468-drift-ledger-01`、在锁内重做该行并释放，最终 `guard status=NONE`。
- 人类批准 scope 变更后更新 `LEDGER.md` 时再次漏取 guard；已立即补取
  `codex-468-scope-resolve-01`、在锁内重做 scope-resolution 行并释放。

### 6. 更合理做法

- 以最小 test-only 进程控制和公开 IPC 类型驱动真实 helper，避免新增 production API 或引入无关测试模块。
- 把“夹具交付”和“人类在场真实执行”拆成连续两卡，保证本卡可在 CI 完整验收且不伪造 GUI 结果。
- 在启动前校验本地 `.xlsx` 后缀、canonical local 路径与绝对 evidence root；缺失或漂移配置
  直接 typed fail-closed，不启动 helper/Excel。
- 清理路径对 `taskkill /T /F` 失败增加有界 `child.kill` + `try_wait` 兜底，避免
  `Child::wait()` 在异常路径上无限阻塞或丢失 `Child` 后留下孤儿。
- 证据根在创建前校验本地语法并通过最近既有祖先规范化，避免 UNC/映射盘先产生网络副作用；
  journal/receipt 由独立 test-only 支撑模块按 exact JSON 契约逐字段验收，而非搜索子串。

### 7. 遗留问题

- 真实 Excel/COM 单次与 10/10 `execute_scalar_save` + `rollback` 执行、`EXCEL.EXE=0`
  证据及后续 crash/hang 组合验收仍待人类在场的独立卡。
- production recovery registration、ToolBus、`tools.json`、rollback recipe 与 assembly 继续关闭。

### 8. 新增长期记忆

- 无；本卡为 test-only harness，未改动 `docs/memory/*`。具体人类在场命令、配置失败
  边界与证据目录契约记录在本卡、平台 README 与 LEDGER。

### 9. 给审阅者的关注点

- ignored 测试是否不会在普通 `cargo test`/CI 中启动 Excel，且环境/路径缺失均 fail-closed。
- 控制序列、payload 形状、response 相关性、exact receipt/digest/rollback、journal 同源绑定
  与 shadow 断言是否完全按 Accepted ADR-0118 / ADR-0120 执行。
- helper/Excel 失败清理是否保留证据并不留下孤儿进程；是否没有触碰 production surface。
