# Excel helper production recovery wiring readiness

日期：2026-12-07
基线：`7e5d08150a746127e898e883e285f5a44bc72212`
性质：只读审计；不构成 ADR 决策或 production wiring 授权

## 1. 结论

TASK-437 / TASK-438 已证明 test-only recovery 的 identity gate、clean-control cleanup
和受控进程树终止，但 production wiring 仍被四个结构性缺口阻塞：

1. `excel_save_helper_supervisor` 没有进入 platform library 或 production module graph；
2. platform API 没有 recovery trait，core/Host 不能通过合法边界调用恢复能力；
3. `HostAssemblyInput` 没有 recovery provider 或 journal root；
4. `ProductionHost::release_task` 是自然 task-end 入口，但没有 recovery 参数、启动恢复调用
   或结构化 incident 投影。

因此下一步必须先完成 ADR-0117 并冻结 public boundary；当前不得直接接线。

## 2. 契约要求

ADR-0113 D1/D2/D4/D6 要求：

- Host 崩溃后仍能按 journal 与完整 helper/Excel identity 恢复；
- 只有 helper 已退出且 Excel identity 完整匹配时才允许终止；
- 失败必须返回 incident 并保留 journal；
- production gate 依赖真实 Host/helper crash 证据。

ADR-0116 D2/D4/D5 进一步要求：

- clean control-only shutdown 只删除 matching early journal；
- helper 不伪造 terminal，也不自行删除 journal；
- supervisor/recovery 必须等待 clean response、helper exited、identity match 和阶段满足。

Evidence:

- `docs/adr/0113-excel-t22-production-save-helper.md`
- `docs/adr/0116-excel-helper-control-only-shutdown.md`
- `docs/spec/excel-t22-production-save-workflow.md` §2.2、§5.1、§8

## 3. 代码现状

### F1：supervisor 是 integration-test include

`crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs` 通过 `#[path = ...]`
直接 include `src/excel_save_helper_supervisor.rs`。`crates/platform/windows/src/lib.rs`
没有导出该模块，因此 production library 不可调用。

### F2：platform API 没有 recovery boundary

`crates/platform/api/src/traits/` 当前只有 session、window、ui 三组 trait。没有：

- journal discovery / validation；
- helper/Excel identity observation；
- identity-matched process-tree termination；
- clean-control journal cleanup；
- structured recovery receipt/incident。

core/Host 若直接引用 `windows` crate 或 `taskkill` 会违反铁律 7。

### F3：Host assembly 没有 recovery dependency

`apps/agent-core/src/assembly.rs` 的 `HostAssemblyInput` 只有 platform、storage、planner、
model、policy、tool registry 等依赖，没有 recovery provider、journal root 或 Host
startup recovery phase。

### F4：task-end 没有 recovery hook

`apps/agent-core/src/production.rs::ProductionHost::release_task` 只释放 rollback anchor
和 approvals，返回 `Result<(), String>`。它没有：

- task/session clean-control observation；
- journal scope；
- recovery provider invocation；
- stable `ErrorCode` / incident projection；
- “先保留证据、后释放 anchor/approval”的失败顺序。

### F5：Host startup/shutdown 没有 recovery sweep

`assemble_production_host` 只组装运行时和 ToolBus；`ProductionHost::shutdown` 只关闭
ToolBus。没有启动时 recovery sweep，也没有 Host exit 前 recovery coordination。

### F6：真实 Host/helper crash 验收尚不存在

TASK-436 验证的是 helper crash 的 test-only supervisor；没有真实 Host process kill、
Host restart 后 journal sweep、helper orphan + Excel orphan 的 production assembly 证据。

## 4. 方案对比

### 方案 A：narrow platform trait + Host-owned coordinator（推荐）

在 `assistant-platform-api` 增加封闭 recovery provider trait，Windows 实现 identity、
process-tree 和 early-journal 操作；agent-core 只负责调用时机、错误投影和 incident。

优点：

- 符合铁律 7，core 不直接调用平台 API；
- 保留 platform/private process 语义，不把 PID/taskkill 暴露成 Tool；
- 可复用 TASK-437/438 的 identity gate 与 bounded tree termination；
- 可用 fake provider 测 Host 编排，用 Windows provider 测真实进程。

代价：需要 ADR、platform trait 和 additive Host API。

### 方案 B：agent-core 直接调用 platform-windows

实现看似更短，但会让 core 依赖具体 Windows 模块/命令，违反铁律 7，并破坏跨平台编译。
不采用。

## 5. ADR-0117 必须冻结

1. `assistant-platform-api` 的 recovery trait 名称、同步/异步语义、输入输出和错误边界。
2. journal root 由 `ProductionConfig` 还是 assembly input 注入，以及单 Host 上限。
3. Host startup recovery sweep 的调用位置。
4. 正常 task-end、clean control-only shutdown、helper crash、Host crash/restart 四条入口。
5. `release_task` 兼容策略：保留原方法并新增 recovery-aware additive 方法，或记录 breaking
   migration；默认优先 additive。
6. recovery receipt / incident 的稳定投影，禁止只返回 `String`。
7. journal 清理、anchor/shadow/approval 释放和 ToolBus shutdown 的顺序。
8. Windows provider 的 identity revalidation、tree termination timeout 和 partial failure。
9. fake provider 正负测试、真实 helper crash、Host process kill/restart、`EXCEL.EXE=0` 验收。
10. production `tools.json`、ToolBus Excel save registration 与 rollback recipe 继续关闭。

## 6. 推荐实现拆分

- TASK-440：ADR-0117 Proposed + spec clarification（docs-only）。
- TASK-441：platform recovery trait + fake provider contract tests。
- TASK-442：Windows provider adapter（复用 TASK-437/438 语义）。
- TASK-443：Host startup/task-end coordinator + assembly injection。
- TASK-444：真实 Host/helper crash acceptance；仅在人类在场范围执行。

## 7. Stop Conditions

出现以下任一情况必须停止 production wiring：

- trait 需要 core 导入 `windows` 或 `std::process::Command`；
- task-end 只能通过通用 shell/PowerShell 工具完成；
- recovery failure 只能返回 `String`，没有稳定 incident；
- journal 删除早于 helper/Excel identity 与进程状态确认；
- 需要改 schema/ErrorCode/依赖却无 ADR；
- 没有真实 Host crash/restart 与 helper orphan 证据。
