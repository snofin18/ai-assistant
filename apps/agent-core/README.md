# assistant-agent-core

TASK-029 的 binary-layer Host 装配库。

## 职责

- 打开唯一写连接并合并 storage / audit 迁移。
- 显式注入 session、memory、model、policy、tool-bus、audit 与 platform 组件。
- 保持 `crates/core` 只作为可装配组件库，不承担装配。
- 暴露 Host 装配正向测试与缺组件负向测试。
- 提供 `RuntimeExecutor`，按 ADR-0056 单步驱动 Policy → Tool → Verify → Commit，
  并附带真实 `ToolBusInvoker` 与 `EnvelopeObservationCollector` 边界适配器。
- 提供 ADR-0058 的 `--production` 装配根：加载 Notepad Adapter 声明、注册 5 个
  Host handler、注入确定性 TaskPackage Provider，并把 RuntimeExecutor 快照接到
  `SnapshotEventSource`。`--serve-ui` 会在任务结束后进入 UI 监听循环。
- 提供 ADR-0084 / ADR-0085 的 Paint T3.1 装配分支：按显式 `AdapterKind::Paint`
  加载 Paint target 目录，注册 7 个 Paint handler，并用 `element_bounds` 读取 canvas
  物理矩形；Notepad 路径保持默认行为不变。
- 提供 UI 命令/事件适配层（`ui_ipc` + `ui_control`）：版本化命令信封、未知字段/
  未知 kind 的 fail-closed 解析、以及把 approve/deny/pause/cancel/takeover 应用到
  真实 task-engine 的处理器。
- 提供私有 `--browser-task-run`：用专用 profile launcher、真实 CDP provider 与三个
  browser tools 执行 task-package，把全部已提交步骤输出写到新的、读回校验的 JSON；
  对每个会被 Policy 要求确认的写步骤，必须重复传入 `--approve-step <step-id>`，单次批准
  只消费一次且不会扩展成任务级或持久授权；
  显式传入 `--csv-output` + `--csv-base-url` 时，只在这六步全部提交后把 T5.1 三页 DOM
  规范化为固定 60 行 CSV。该模式仍不替代真实 Edge 验收。
- TASK-395 提供 test-only 的 Excel T2.1 纯逻辑骨架：fake runtime、ToolBus-isolated
  session registry、`.xlsx`/range/read-mode parser、workbook/range/cell bounds 与四个
  handler 路径。它不会进入生产 assembly，也不代表 COM runner 或 Tool 已可用。
- TASK-401 / ADR-0111 提供 app 层可引用的窄 Windows `ExcelComRunner` 边界与真实 COM
  单工作簿 smoke；`ExcelT21Runtime` 域映射、ToolBus 注册和 `tools.json` 仍保持未接线。
- TASK-403 提供 test-only 私有 `PlatformExcelT21Runtime`：只把平台自包含 handle/snapshot
  映射到现有 Excel T2.1 领域类型，并以 fake port 验证 32 次 open/read/close 的 domain
  handle、单 workbook mapping 与单一 application 收敛。真实 COM ignored 入口仅保留给
  人类在场后续运行；生产装配与 ToolBus 仍未接线。
- TASK-404 提供 test-only 私有 `ExcelL1AnchorStore`：只从 valid `OpenedWorkbook`
  派生 ToolBus session / task / opaque workbook handle / owned process / workbook /
  worksheet identity，再把有界 `value2` 值快照、绝对 cell 坐标、调用方提供的原始字节与
  既有 `assistant-undo` `L1Snapshot + ShadowCopy` anchor 绑定。写前/写后/回滚前同时校验
  identity 与 fingerprint，并对 anchor 数、影子字节总量和 payload 使用硬上限拒绝策略。
  它不创建真实影子文件，也不执行写或回滚。
- TASK-405 提供 test-only 私有 scalar write 输入门：只接受有界 JSON
  `null|boolean|number|string`，number 经现有 `CanonicalDecimal` 规范化，公式形态字符串在
  写前拒绝；合法 scalar 再复用 TASK-404 anchor 的 single-use pre-fingerprint 检查。
  它不执行真实 range write、重算、`.Value2/.Formula` 双读、保存或恢复。
- TASK-406 提供 test-only 私有 scalar range write port：把 anchor 捕获的 canonical
  address、worksheet、维度与 cell 数绑定到写前 selector，按
  write → recalculate → `.Value2` → `.Formula` → post-fingerprint 顺序执行一次不可重试的
  fake 事务；任一端口或双读校验失败都不记录 committed 结果。真实 COM write/save、
  磁盘影子副本与 production ToolBus 仍未接线。
- TASK-413 提供 test-only 私有 Excel task-end lifecycle：首次 shutdown 以原子
  `running -> closing` 立即拒绝新 open/read/summarize，全部 token 先移入 closing；
  workbook close 成功才释放对应容量，runner 整体收敛成功后才清除剩余 closing 证据。
  platform adapter 在阻塞 runner shutdown 前发布 closing 并释放 runtime-state mutex，
  cleanup 失败时保留 workbook mapping；production ToolBus/assembly 仍未接线。
- TASK-414 提供 test-only Excel L1 文件影子副本端口：只接受仓库外绝对本地根与
  `.xlsx` 工作簿路径，以 create-new 发布有界影子文件并校验 SHA-256；恢复前要求目标文件
  digest 等于记录的 post-write 状态，恢复后复核 anchor digest。anchor 组合入口在物理
  影子发布失败时回收内存容量，并复用既有 pre/post fingerprint 冲突门。该层只操作测试
  临时文件，不启动 Excel/COM，也不代表 production T2.2 保存回滚已开放。
- TASK-415 提供 test-only Excel L1 scalar file-transaction coordinator：scalar 先校验，
  再组合 anchor、write-port 与文件影子捕获，成功返回保留 post-fingerprint 和原始文件
  digest 的待回滚 receipt。回滚同时要求 workbook post-fingerprint 与调用方确认的保存后
  文件 digest 匹配；失败保留 anchor/shadow 证据，cleanup 后才收敛。该层不保存真实工作簿。
- TASK-418 在 TASK-415 之上增加 test-only task transaction owner：同一 owner 最多持有一笔
  active transaction，closing/terminal 后拒绝新事务；committed close 释放 anchor 并清理
  owned shadow，rollback close 先用 saved-file digest 恢复后清理。它仍不启动 Excel/COM，
  不代表 production save caller 已接线。
- TASK-443 提供 Host-owned recovery coordinator：assembly 可显式注入
  `RecoveryProvider` 与仓库外 journal root，startup sweep 完成前不启动 ToolBus；
  recovery-enabled task-end 必须先得到 clean receipt 才释放 anchor/approval，
  shutdown 也提供收口 sweep。它不开放 Excel Tool、COM save 或 production assembly。
- TASK-477 在 Windows binary composition root 提供私有 `excel_t22_windows` concrete
  adapter（不进入 Host 库 API）：专用 worker 线程独占非 `Send` 的
  `ExcelSaveHelperClient` 并实现
  `ExcelT22HelperPort`，映射稳定 numeric journal ids、closed selector/scalar/receipt/
  identity/phase 与 OS CSPRNG token source；错误保留 `ErrorCode` 但不复制可能含
  PID/路径的原始 supervisor 文本。二进制根只导出
  `WindowsExcelT22CompositionRoot` 构造 facade；不注册 ToolBus、不修改 functional
  assembly。
- TASK-478 在 Windows binary-private 模块提供 `WindowsExcelT22WiredRuntime`：从显式
  `ExcelSaveHelperConfig` 先构造 `WindowsRecoveryProvider`，再组合 concrete helper
  port/token source 与 `ExcelT22WritableHandlers`；startup/task-end/shutdown 使用同一
  journal root、timeout 与 canonical 十进制 helper journal id，任一 recovery error
  或非 clean receipt 都持续阻塞后续 open/write/task-end。新增
  `--excel-t22-runtime-check` 做不启动 helper/Excel/COM 的真实二进制装配自检且不回显
  私有参数；不注册 ToolBus、不开放 production surface。

## 边界

- 不实现编排算法、策略判定、工具执行或平台 FFI。
- 不提供第二装配点，不在 `core` 内创建基础设施实现。
- 不默认补 Provider、SessionStore、MemoryRetriever 或 AppMapReader。
- 不把 UI 业务逻辑放进本 crate。

## 不变量

1. 每个必需组件都必须由调用方显式提供；缺失时返回 `host_component_missing`。
2. 数据库句柄只由本装配层持有，并通过互斥锁共享给短生命周期 adapter。
3. 装配失败必须返回带 `ErrorCode` 的结构化错误，不返回半装配 Host。
4. 工具通道必须在 tokio 运行时内启动，并在 `shutdown` 时显式关闭。
5. 成功提交必须消费 verify 的不透明 receipt；Policy deny、审批缺失、
   verification failure 与未知工具结果都不能当成成功。
6. `RuntimeExecutor::advance` 通过 `ToolInvoker` 异步调用工具；工具返回
   `ok = false` 时按信封里的 `ErrorCode` 失败，不得进入 verify。
7. `EnvelopeObservationCollector` 要求信封 `data` 带 `fingerprint`；缺失即显式
   observation 失败并升级人工，不伪造默认指纹。
8. UI 命令在解析通过前不得触达处理器；拒绝必须带稳定 `ErrorCode`
   （非法输入 → `ToolInvalidArgs`，未知任务 → `TargetNotFound`，未知审批 →
   `UserInteraction`）。
9. UI 事件只从 task snapshot 投影；committed 步骤携带真实 post fingerprint，
   未知状态不映射为成功。
10. browser task-package runner 只在所有步骤 `Committed` 后创建输出文件；任一工具、
    policy、verify 或 DOM/CSV 契约失败都不得留下成功文件。
11. CSV 只接受三页 DOM、每页 20 行和固定八列契约；UTF-8 无 BOM、CRLF、
    RFC 4180 quoting，并拒绝跨 origin、重复 URL、空字段和未知 HTML entity。
12. 私有 browser runner 的 step 批准只能绑定一个真实写步骤，并只把 Policy 的
   `AllowWithConfirmation` 转成该步骤的一次放行；未知、只读、无需确认、重复或超量批准
   全部在启动执行前失败。
13. Excel L1 anchor 只能在同一 opened workbook identity 与捕获的 pre-fingerprint 上
    准备一次写入；post-fingerprint 只能记录一次，identity/fingerprint 漂移或证据缺失时
    回滚必须 blocked。
14. Excel scalar write 只接受单一 JSON scalar；array/object、不可规范化 number、
    公式形态字符串或超过既有 range payload 上限的输入都必须在 anchor 状态变化前失败。
15. recovery-enabled Host 的 provider、journal root 与 timeout 必须显式注入；startup、
    task-end、shutdown 只有 clean receipt 才继续。task-end 失败保持 anchor/approval，
    旧的无 recovery `release_task` / `shutdown` 在该 Host 上 fail-closed。
16. Excel T2.2 writable workflow 是 production-private doc-hidden 模块：每次最多一个
    active helper/session；opaque token 绑定 task、ToolBus session、workbook、helper
    与 Excel identity；`write_and_save` 调 helper 前必须恰有一个匹配且未消费的 Runtime
    L1 anchor；模型输出不得包含 shadow id/path 或进程 identity；只有 helper disposition
    与 recovery sweep 均 clean 后才释放 anchor 与重新开放 gate。

## 已知限制

- 生产 `SessionStore` 仍等待 storage conversation/session 记录 API（PL-092）；
  当前装配接受注入的 store，测试使用 `MemorySessionStore`。
- 1a 的 Plan 来源是确定性 TaskPackage Provider；真实 LLM Provider 仍归 1c 前。
- `notepad.tab.new` 在平台 API 暴露稳定 tab count 之前显式 `CapabilityMissing`，
  不猜测成功；对应靶机/Adapter 缺口由 PL-097 跟踪。
- `notepad.file.save_as` 已接 Adapter selector 和文件 before/after observation，
  但 `notepad-like` 靶机没有跨进程对话框，真机路径仍待后续靶机扩展。
- Host 以 `WindowProvider + UiAutomationProvider` 约束的泛型平台注入具体实现；
  `WindowsPlatform` 当前未实现 `PlatformService` trait，因此不把未实现的 trait
  当作已满足的能力。装配入口在非 Windows 目标上显式失败，避免 self-check 假阳性。
- TASK-330 已能为 T5.1 三页 DOM 生成确定性的 60 行 CSV；真实 Edge 10/10、
  专用 profile 与外部 smoke 仍由 TASK-056 的人类在场会话负责。
- Excel T2.1 的四个 handler 与 platform runtime adapter 仍停留在 `#[cfg(test)]` 私有实现；
  `tools.json` 保持空。TASK-403 已用 fake port 验证私有域映射和重复 handle 收敛，
  TASK-413 已补私有 task-end closing/失败保留状态机；真实 task assembly、Host 崩溃恢复与
  production ToolBus registration 仍需后续卡。
- TASK-414 的真实文件恢复只覆盖 test-owned 临时工作簿字节；production task 的临时根选择、
  atomic replacement、异常断电恢复、真实保存后 `.Value2/.Formula` 复读与 cleanup caller
  仍未接线。
- TASK-415 的待回滚 receipt 仍是私有测试编排，调用方必须显式提供保存后文件 digest；
  production in-place save、真实 COM 写入后的文件落盘与 task-end caller 尚未接线。
- TASK-418 的 owner 仍是 test-only 资源生命周期编排；真实 production save caller、
  真实 COM 落盘、原子替换、断电恢复与 Host 崩溃 helper process 尚未实现。
- TASK-404 的影子副本是内存模型，仅证明 anchor/digest/conflict 契约；真实文件复制、
  磁盘保留、恢复写入与写入后的 `.Value2/.Formula` 校验仍需人类在场的 T2.2 实现卡。
- TASK-405 只冻结 scalar 输入门与写前 anchor 状态；真实 range write、重算、
  `.Value2/.Formula` 双读、保存和恢复仍未实现，production Excel surface 继续为空。
- TASK-406 只证明私有 write-port 状态机与 fake 双读契约；真实 COM write/save、文件
  shadow copy、写后实际语义校准与 production Excel surface 仍未实现。
- TASK-476 Done 已落地 production-private `excel_t22` writable registry、两个
  handler、Runtime L1 anchor 元数据绑定与两阶段 task-end；PR #1181 / merge
  `989f5b0` / main CI `51272070905` success。
- TASK-477 Done 已在 Windows binary composition root 提供私有 `excel_t22_windows`
  concrete helper-port adapter、OS CSPRNG token source 与
  `ExcelSaveHelperClient::terminate`；PR #1194 / merge `561a1027` / main CI
  `51541624119` success。
- TASK-478 Done 已把 concrete helper port/token source、`ExcelT22WritableHandlers` 与
  `WindowsRecoveryProvider` 组合为 binary-private wired runtime，startup/shutdown 和
  task-end 恢复失败均单调阻塞后续工作，并提供无 Excel runtime-check；独立 review
  首轮 1 P1 + 1 P2 + 1 P3 已修复并复核 No findings；PR #1206 checks 22/22 completed
  （21 success + 1 skipped，0 failed）/ merge `0c0d0c0` / main CI `52225065109`
  attempt 1 success。当前 wired runtime 真实 Excel/COM crash/hang 验收、T2.1
  production elevation、ToolBus、`tools.json`、rollback recipe、assembly 仍保持关闭。
- TASK-480 Done：为当前 wired runtime 增加仓库内、默认 ignored 的真实 Excel/COM
  crash/hang 验收模块，并修复验收暴露的两处真实缺陷：`capture_l1_anchor` 私有接线与
  helper `workbook_fingerprint` 文件摘要域误比较；同时修正 abort 路径先关 pipe/有界
  等待 helper 自清理再兜底终止，避免 Open timeout 留下 Excel 孤儿。已真实通过
  `finalize_saved`、`rollback` 及 timeout/kill/incident 共 8 个场景，最终
  `EXCEL.EXE=0`/helper=0；PR #1211 merge `22a1807f`、main CI `52428076941`
  success，Done evidence 由 PR #1212 回填。
- TASK-481 Done：新增默认 ignored 的 T2.1 四只读 Tool 真实 Excel/COM 收敛验收，
  单次 1/1 与 10/10 均通过并保留仓库外证据；同时修复真实运行暴露的相对/绝对 cell
  坐标映射缺陷并补回归测试。`excel_t21` 仍保持 `#[cfg(test)]`，production elevation
  与 `tools.json`/ToolBus/assembly 仍关闭；PR #1213 merge `926bd835`、main CI
  `52447888902` success。
- TASK-484 Done：为 `WindowsExcelT22WiredRuntime` 增加默认 ignored 的
  `finalize_saved` 10/10、`rollback` 10/10 与 `writing` 状态 Host kill/restart、
  helper crash 入口；真实 12/12 wired-runtime 验收通过并保留仓库外证据，源 fixture
  不变、最终 `EXCEL.EXE=0`/helper=0。进程 identity 探测从 PowerShell 改为 helper
  journal family + `assistant-test-sleeper --probe`，不修改 production surface、
  公共 API/schema、依赖或 Adapter JSON；PR #1229 checks 22/22 completed
  （21 success + 1 skipped，0 failed）/ merge `46e7ba41` / main CI `52701941136`
  success（10 success + 1 skipped）。

## 相关文档

- `docs/spec/core-orchestration.md`
- `docs/spec/runtime-execution.md`
- `docs/adr/0056-runtime-execution-contract.md`
- `docs/adr/0053-core-orchestration-layer-interface.md`
- `tasks/TASK-029-binary-skeleton-agent-core-desktop-ui.md`
- `tasks/TASK-103-runtime-executor-host-dispatch-verifyoutcome.md`
- `tasks/TASK-104-ui-core-ipc-approval-wiring.md`
