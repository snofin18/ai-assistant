# TASK-478 Excel T2.2 Windows wired composition root

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / Windows wired composition root
- 依赖：ADR-0121 Accepted；TASK-473 / TASK-474 / TASK-475 / TASK-476 / TASK-477 Done
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-478-excel-t22-windows-wired-runtime.md`
- `apps/agent-core/src/main.rs`
- `apps/agent-core/src/excel_t22_runtime.rs`
- `apps/agent-core/src/excel_t22_runtime_tests.rs`
- `apps/agent-core/tests/excel_t22_runtime_check.rs`
- `apps/agent-core/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 ADR-0121 D5/D7/D8/D9，在 Windows binary composition root 私有模块中显式组合
`ExcelSaveHelperConfig`、`WindowsExcelT22CompositionRoot` 产出的 concrete helper port
与 token source、`ExcelT22WritableHandlers` 及 `WindowsRecoveryProvider`，并让
startup/task-end recovery 使用同一 journal root、timeout 与十进制 helper journal id；
同时提供不启动 Excel 的私有 `--excel-t22-runtime-check` 自检入口。本卡不开放真实
Excel/COM 验收或 production surface。

## In scope

- 新增 Windows binary-private `excel_t22_runtime` 模块，封装一个
  `WindowsExcelT22WiredRuntime`：
  - 从显式 `ExcelSaveHelperConfig` 先构造 `WindowsRecoveryProvider`，再通过
    `WindowsExcelT22CompositionRoot::helper_port` 与 `token_source` 构造
    `ExcelT22WritableHandlers`;
  - 暴露私有 wrapper 调用 `open_writable` / `write_and_save` /
    `complete_task_end`；
  - startup/shutdown 使用 `RecoveryMode::Startup`，task-end 使用
    `RecoveryMode::TaskEnd`，其中 task/session 字符串必须来自同一
    `WindowsExcelT22WiredCall` 并通过 `journal_ids` 映射为 canonical 十进制字符串；
  - provider 返回非 clean receipt 或错误时必须保持 handler gate blocked，不得释放
    anchor 或把恢复失败分成成功。
- 新增 `--excel-t22-runtime-check` 私有 CLI：显式解析 helper/host PE、canonical
  journal/shadow roots 与 timeout，构造 wired runtime，执行一次 startup recovery 和
  一次空参数 `open_writable`/`write_and_save` typed 拒绝探针和一次无活动 session 的
  `CancelUnsaved` task-end；全程不启动 helper、Excel 或 COM。
- 新增定向测试覆盖：
  - wired runtime 构造与显式 roots/timeout 透传；
  - startup recovery clean、无活动 session task-end clean；
  - task-end request 的 task/session decimal mapping；
  - malformed journal 导致 task-end 失败并阻塞 handler gate；
  - CLI 参数重复/缺失/未知/越界 fail-closed；
  - 真实二进制 `--excel-t22-runtime-check` integration 自检。
- 更新 `apps/agent-core/README.md`、`plans/stage-2-excel.md`、`PLAN.md`、`README.md`、
  `LEDGER.md`。

## Out of scope

- 不实现仓库内真实 Excel/COM crash/hang 验收 harness 或执行真实验收；该工作留给后续卡。
- 不向 `ProductionHost` / `AdapterKind` 注册 Excel，不注册 ToolBus，不修改
  `adapters/com.microsoft.excel/tools/tools.json`、`rollback/recipes.json` 或
  production assembly。
- 不修改 `assistant_agent_core` 库 API、`assistant_platform_api` trait、protocol schema、
  ErrorCode、依赖、`Cargo.toml` 或 `Cargo.lock`。
- 不新增 `unsafe`、`#[allow]`、shell、PowerShell、taskkill、COM 或进程 API 到 Host
  库/领域层。

## 必须遵守

1. ADR-0121 D5/D7/D8/D9 是唯一契约；任何不确定状态 fail-closed，不静默降级。
2. concrete Windows 依赖只允许出现在 binary composition root；Host 库 API 不变。
3. `WindowsRecoveryProvider` 必须先于 helper worker 创造成败明确地完成构造；不能留下
   半装配 runtime。
4. handler gate 在 task-end 期间关闭，只有 helper disposition 与 provider recovery
   都 clean 才能重新开放；provider 错误或非 clean receipt 均保留 blocked。
5. 错误不携带 helper/Excel identity、PID 或私有路径；保留既有 `ErrorCode`。
6. 每条 `exec_command` 显式 PowerShell；热点文档写前 `guard acquire`，写后立即 release。

## 验收命令

```powershell
cargo fmt --all --check
cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime
cargo test -p assistant-agent-core --test excel_t22_runtime_check
cargo test -p assistant-agent-core --lib
cargo test -p assistant-agent-core --no-run
cargo clippy -p assistant-agent-core --all-targets -- -D warnings
cargo test -p assistant-core arch::
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-comments
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- refscan
cargo run -p xtask -- check-ledger
git diff --check
```

预期：wired composition root 与私有 runtime-check 全绿；不启动 helper/Excel/COM；
production `tools.json`/ToolBus/rollback recipe/assembly 保持关闭。

## DoD

- [x] `WindowsExcelT22WiredRuntime` 显式组合 concrete helper port/token source、handlers
      与 `WindowsRecoveryProvider`，且 Host 库 API 不变。
- [x] startup/task-end recovery 使用同一 journal root/timeout 与 canonical decimal
      task/session mapping；非 clean 或 provider error 使 handler gate 保持 blocked。
- [x] `--excel-t22-runtime-check` 完成无 helper/Excel/COM 的装配自检，参数校验
      fail-closed，真实二进制 integration 测试通过。
- [x] 定向、crate 回归、no-run、fmt/clippy、arch、治理门禁与 `git diff --check` 全绿。
- [x] 独立 review 首轮 1 P1 + 1 P2 + 1 P3 全部修复，复核 No findings（P0-P3）。
- [x] implementation PR/CI/merge/main CI 与 Done evidence 回填完成。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-478 Excel T2.2 Windows wired composition root
【目标】在 Windows binary composition root 显式注入 helper/token/handlers/recovery，并打通 task-end 的 canonical journal id 恢复链路
【write scope】仅：TASK-478 卡、apps/agent-core 的私有 wired runtime/测试、agent-core README、Stage 2/PLAN/README/LEDGER
【铁律】无静默失败；显式注入；不可信输入复核；recovery 非 clean 不释放；不扩公共 API
【禁止】不改 ToolBus、tools.json、rollback recipe、production assembly、依赖、schema、unsafe；本卡不启动真实 Excel/COM
【验收】fmt、wired runtime 定向与 CLI 自检、agent-core lib/no-run/clippy、arch、治理门禁、diff check
【依赖】ADR-0121 Accepted；TASK-473/474/475/476/477 Done
【疑问】无
```

### 2. 实际改动文件

全部改动均在 write scope 内：

- `apps/agent-core/src/main.rs`
- `apps/agent-core/src/excel_t22_runtime.rs`
- `apps/agent-core/src/excel_t22_runtime_tests.rs`
- `apps/agent-core/tests/excel_t22_runtime_check.rs`
- `apps/agent-core/README.md`
- `tasks/TASK-478-excel-t22-windows-wired-runtime.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

### 3. 验收输出摘要

- `cargo fmt --all --check` → exit 0。
- `cargo test -q -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime`
  → `7 passed; 0 failed`。
- `cargo test -q -p assistant-agent-core --test excel_t22_runtime_check`
  → `2 passed; 0 failed`；真实二进制执行
  `startup_journals=0 handler_probes=2 task_end=clean shutdown_journals=0`，未启动
  helper、Excel 或 COM；另一用例确认 malformed CLI 不回显私有路径。
- `cargo test -q -p assistant-agent-core --lib` → `243 passed; 0 failed; 1 ignored`。
- `cargo test -q -p assistant-agent-core --no-run` → exit 0。
- `cargo clippy -q -p assistant-agent-core --all-targets -- -D warnings` → exit 0
  （仅有仓库既有 `unknown_lints` 诊断）。
- `cargo test -q -p assistant-core arch::` → `10 passed; 0 failed`。
- `cargo test -q -p assistant-platform-windows --lib save_helper` → `220 passed;
  0 failed; 208 filtered`。
- `hygiene` → `scanned=643 errors=0 warnings=342 PASSED`（与基线 warning 数一致）。
- `check-comments` → `scanned=643 errors=0 warnings=80 PASSED`。
- `card-check` → `0 error(s), 828 warning(s) PASSED`。
- `docscan` → `0 error(s), 183 warning(s) PASSED`。
- `refscan` → `0 error(s), 0 warning(s) PASSED`。
- `check-ledger` → `0 error(s), 0 warning(s) PASSED`。
- `git diff --check` → exit 0。

### 4. DoD 逐条核对

- [x] `WindowsExcelT22WiredRuntime` 在同一显式配置上先构造 recovery provider、再构造
      worker-confined helper port/token source 与 handlers；startup/shutdown 任一恢复失败
      后单调阻塞全部后续 open/write/task-end；Host 库 API 未改。
- [x] startup/shutdown 使用同一 journal root/timeout，task-end 使用同一 call binding
      映射出的 canonical 十进制 task/session；provider 错误和保留 journal 均使 handler
      gate 保持 blocked。
- [x] `--excel-t22-runtime-check` 显式解析 PE、roots 与 timeout，运行 startup、空参数
      handlers 的 typed 拒绝探针、空 session task-end 和 shutdown；真实二进制
      integration 证明全程不启动 helper/Excel/COM。
- [x] 定向、crate lib/no-run、fmt/clippy、arch、平台 save_helper 回归与治理门禁全绿。
- [x] 独立 review 首轮 1 P1 + 1 P2 + 1 P3 全部修复并复核 No findings（P0-P3）。
- [x] implementation PR/CI/merge 与 Done evidence backfill 完成。

### 5. 偏差

无契约或范围偏差。两项实现事实已按现有边界保留：

1. malformed recovery journal 经现有 `cdp::json` 解析路径保持
   `ErrorCode::Transient`；wired runtime 不改写该既有 code，只将其投影为固定
   `task-end recovery failed` 文本并使 gate blocked。
2. runtime-check 需要真实 PE 以满足 `ExcelSaveHelperConfig::new` 的显式 image 校验，
   但只构造 worker-confined client，不发送 helper 命令；两个 handler 探针均为空参数，
   在 helper 调用前以 `ToolInvalidArgs` 拒绝。

独立 review 首轮发现 1 P1 + 1 P2 + 1 P3，均已修复：

1. P1：startup/shutdown recovery 失败原先只返回错误，未阻止后续 handler 入口；现以单调
   `recovery_blocked` latch 在 wrapper 边界阻塞 open/write/task-end，并增加 startup
   失败回归测试。
2. P2：malformed CLI 参数错误可回显调用方路径/选项；现全部改为固定文本，并增加真实
   二进制私有参数不回显 integration 测试。
3. P3：stderr 写入失败被丢弃；现显式转换为非成功退出码。

### 6. 更合理做法

- 将 recovery provider 先于 helper worker 构造，使显式 roots 校验失败时不会留下线程。
- 在同一 binary-private `WindowsExcelT22WiredCall` 中保留已验证的 raw task/session
  文本，用它们生成 helper journal id，避免从 handler 私有字段二次解析。
- runtime-check 用空参数 handler 探针验证装配路径，无需伪造 workbook、anchor、receipt
  或身份，也不触碰真实 Excel/COM。

### 7. 遗留问题

- 当前 wired runtime 上的仓库内可重复、默认 ignored 的真实 Excel/COM crash/hang
  验收 harness 尚未实现；下一步应在该 runtime 上覆盖 `finalize_saved`/`rollback`、
  Host kill/restart、helper crash、Open/Close/Quit hang、incident 与 `EXCEL.EXE=0`。
- T2.1 four read Tool production elevation、T2.2 ToolBus registration、`tools.json`、
  rollback recipe 与 production assembly 仍保持关闭。
- 独立 review 已完成并确认 No findings（P0-P3）；implementation PR/CI/merge 与
  Done evidence 已收口，见 §10。

### 8. 新增长期记忆

无。

### 9. 给审阅者的关注点

1. provider 错误、非 clean receipt、ticket cleanup error 是否都能让 handler gate 保持
   blocked，且不会误释放 anchor。
2. task-end recovery 是否始终使用同一 call binding 的 `journal_ids` 十进制映射；
   startup/shutdown/request id 是否满足 provider 的 canonical 校验。
3. runtime-check 是否可能间接触发 helper/Excel/COM，或把私有路径/PID/identity 写入
   输出；当前实现仅输出 recovery 计数和 `task_end=clean`。

### 10. Done evidence（2026-12-28）

- 实现 PR：[#1206](https://github.com/snofin18/ai-assistant/pull/1206)，head
  `c16c66e0bb14a9b84e437b8a4cb44f71be196ec4`；push run `52216506948` attempt 3
  success（10 success + 1 skipped commitlint，0 failed），pull_request run
  `52216544723` attempt 4 success（11 success + 0 skipped，0 failed），合计
  22 个上下文完成（21 success + 1 skipped，0 failed）。
- 首轮 push Windows `check` 出现已知冷启动 flake
  `excel_save_helper_binary` 三例 `helper binary identity did not become available`，
  该 job 重跑后全过；两个 run 的 macOS job 均因空 runner
  `runnerName=null` / `steps=[]` 被取消，按 job 重跑后均 SUCCESS。
- 独立 review：首轮 1 P1 + 1 P2 + 1 P3，全部修复后复核
  No findings（P0-P3）。
- Merge：`0c0d0c02439e48e05dd55c7bbb29928e2421d6f1`
  （`2026-12-28T04:33:52Z`）。
- Post-merge main CI：run `52225065109` attempt 1 success
  （10 success + 1 skipped commitlint，0 failed）。
- Done evidence 回填分支：`codex/task-478-done-evidence`，仅同步本卡、
  `apps/agent-core/README.md`、`plans/stage-2-excel.md`、`PLAN.md`、`README.md`
  与 `LEDGER.md`，不改实现、依赖、契约或 production surface。
- 回填树本地门禁：`cargo fmt --all --check`；wired runtime 7 passed；真实二进制
  integration 2 passed；agent-core lib 243 passed / 1 ignored；no-run；clippy
  `-D warnings`（exit 0，仅既有 `unknown_lints`）；arch；platform `save_helper`
  220 passed；hygiene 643/0E/342W；check-comments 643/0E/80W；card-check
  0E/828W；docscan 0E/183W；refscan 0E/0W；check-ledger 0E/0W；`git diff --check`
  全通过。
