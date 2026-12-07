# ADR-0117: Excel helper production recovery boundary

状态：**Accepted**（2026-12-07 人类明确批准；TASK-440 / TASK-441）
日期：2026-12-07
Clarifies：ADR-0111、ADR-0113、ADR-0114、ADR-0116
Supersedes：—
Superseded by：—
关联：TASK-437、TASK-438、TASK-439、TASK-440
落点：`docs/spec/excel-t22-production-save-workflow.md`

## 背景

TASK-437 / TASK-438 已证明 identity gate 与受控进程树终止可以在 test-only recovery 中使用，
TASK-439 又确认 production wiring 缺少六个结构件：

- supervisor/recovery 未进入 platform production module graph；
- `assistant-platform-api` 没有 recovery trait；
- `HostAssemblyInput` 没有 recovery dependency 与 journal root；
- `ProductionHost::release_task` 没有 recovery hook 或稳定 incident；
- Host startup/shutdown 没有 recovery sweep；
- 没有真实 Host/helper crash 与 Host restart 验收。

若 agent-core 直接调用 `windows`、`taskkill` 或通用 shell，会违反平台边界和铁律 7；
若 task-end 先生成 incident 字符串再释放 anchor/approval，会丢失恢复证据。因此必须先由
ADR 冻结 platform/provider 与 Host/coordinator 的责任边界，再允许 TASK-441 至 TASK-444 实现。

本 ADR 已由人类于 2026-12-07 明确接受。spec 的 recovery boundary 澄清现已生效；
trait、Windows provider、Host coordinator 与真实验收仍必须按 D9 拆卡执行。

## 决策

采用 **应用中立的 recovery provider + Host-owned coordinator**。platform 只执行 journal
验证、identity observation、bounded process-tree termination 与 journal cleanup；Host
只决定调用时机、门禁顺序、稳定错误投影和 anchor/approval 生命周期。

### D1：公共 trait 保持应用中立

`assistant-platform-api` 新增 additive trait `RecoveryProvider`，不得命名为 Excel 专用 trait，
不得把 COM、workbook、ToolEnvelope、UI 信封或模型可见 Tool 类型带入平台层。

```text
pub trait RecoveryProvider: Send + Sync {
    fn sweep(
        &self,
        request: RecoveryRequest,
    ) -> impl Future<Output = PlatformResult<RecoveryReceipt>> + Send;
}
```

约束：

- trait 使用 RPITIT，与现有 platform trait 一致；不引入第三方依赖；
- `RecoveryRequest` / `RecoveryReceipt` 是应用中立的 bounded data，不携带进程句柄；
- Excel save-helper journal 的解析与阶段语义只存在于 Windows private adapter；
- Host 只依赖 trait；禁止 agent-core 导入 `windows` 或调用 `std::process::Command`。

### D2：请求、receipt 与 incident 形状

`RecoveryRequest` 至少包含：

- `mode`：`Startup` 或 `TaskEnd { task_id, session_id }`；
- canonical absolute `journal_root`；
- 唯一 `request_id`；
- bounded `timeout`；
- 单次最多处理 8 个 active journal family 的硬上限。

`RecoveryReceipt` 至少包含：

- 实际扫描、等待、终止、删除和保留的 journal / process 数量；
- 每个 journal 的 phase、identity 是否完整匹配、采取动作与剩余文件数；
- 任何失败对应的既有 `ErrorCode`、evidence reference 和 retained evidence；
- `is_clean`，只有无 incident 且无 retained journal 时才可为 `true`。

不新增 ErrorCode。稳定映射固定为：

| 失败 | ErrorCode |
|---|---|
| journal 损坏、字段不完整、identity 与 phase 矛盾 | `VerifyFailed` |
| OS 拒绝读取/终止/删除 | `PlatformPermission` |
| helper/Excel 在 deadline 内仍存活或无法确认 | `TargetUnresponsive` |
| 可安全重试的瞬时文件共享失败 | `Transient` |
| provider 内部不变量破坏、未知 receipt 状态 | `Fatal` |

Host 的 `RecoveryIncident` 必须保留 code、stage、phase、journal identity digest、
retained-journal 标志与 evidence reference；禁止只返回 `String`。

### D3：journal root 显式注入

journal root 由 production composition root 显式构造，不允许 Host、模型、UI 或 IPC
提供任意路径。assembly input 使用显式 recovery dependency：

- provider 与 canonical journal root 必须成对注入；
- 不允许隐藏默认路径或用临时目录兜底；
- 缺少 recovery dependency 的生产 assembly 必须 fail-closed；
- 测试可使用 fake provider，但必须显式标记为 test-only；
- root 必须是仓库外、绝对、本地、无 reparse/symlink escape 的目录；
- startup sweep 最多处理 8 个 journal family，超限直接返回 incident。

具体配置结构可由 TASK-441 / TASK-443 在不改变本 ADR 语义的前提下定义。

### D4：Host startup 调用位置

在 assembly 配置校验完成、创建新的 Excel task/session 之前，Host 必须执行一次
recovery sweep。顺序固定为：

1. 校验 provider、journal root 与 timeout；
2. 调 `RecoveryProvider::sweep(Startup)`；
3. 若 receipt 不 clean，记录 incident 并保持 Excel production gate 关闭；
4. 只有 clean receipt 才允许创建新 session / 启动 ToolBus Excel surface；
5. `ToolBus` 的既有非 Excel surface 是否可启动由 TASK-443 明确，但不得借此开放 Excel。

一次 Host 进程生命周期最多执行一次 startup sweep；重复调用必须幂等返回同一结论或显式拒绝。

### D5：task-end 采用 additive recovery-aware 方法

保留现有 `release_task` 兼容面，新增 recovery-aware additive 方法，由坐标器接收
task/session、journal root、clean-control evidence 与 timeout。

成功顺序固定为：

1. 关闭该 task 的 recovery gate，拒绝新 helper/write；
2. 调 `RecoveryProvider::sweep(TaskEnd)`；
3. 校验 receipt clean、journal 已收敛、helper/Excel identity 已确认；
4. 之后才允许释放 anchor、shadow、approval 与 grant；
5. 返回结构化 receipt。

失败顺序固定为：

1. 保留 journal、anchor、shadow、approval 与 grant；
2. 将 provider failure 投影为 `RecoveryIncident`；
3. 返回 typed error；
4. 该 task 的 recovery gate 保持关闭；不得降级为普通 `release_task`。

### D6：Host shutdown 与重启

新增 additive recovery-aware shutdown 方法。Host 进入 `shutting_down` 后：

1. 停止接受新 task/tool invocation；
2. 等待既有 invocation 有界收敛；
3. 对 recovery scope 执行一次 sweep；
4. clean 后关闭 `ToolBus`；
5. 非 clean 时保留 journal 并返回 incident；不得冒充 clean shutdown。

Host restart 不复用旧 pipe、token、lease 或 rollback receipt；必须先完成 startup sweep，
再由新 session 获取新的 receipt。

### D7：清理与释放顺序不可交换

- journal 删除只发生在 identity、process exit、phase 与 clean-control 证据全部满足后；
- 多文件 journal cleanup 不是原子操作；部分失败立即停止后续 destructive action；
- task-end 的 anchor/approval release 永远晚于 clean recovery receipt；
- ToolBus Excel registration 永远晚于 recovery gate open；
- 任何“先释放 anchor、后报告 recovery incident”的实现都视为 defect。

### D8：Windows provider 的私有恢复规则

Windows private adapter 复用 TASK-437 / TASK-438 的 identity gate 与 process-tree 终止语义：

- 每个 destructive action 前重新观察 PID、creation FILETIME、executable path 与 journal phase；
- 只有 helper 已退出且 Excel identity 完整匹配时才终止匹配进程树；
- `excel_identity=null` 永不触发 Excel kill；
- 只允许一次 bounded termination attempt；超时、访问拒绝或身份漂移返回 incident；
- 终止后必须 wait/reap；partial tree failure 保留 journal 并返回 incident；
- `taskkill /T /F` 等平台实现只能存在于 Windows platform private module，
  不得成为通用 Host/Tool/shell 能力。

### D9：测试与实现顺序

后续固定拆分为：

- TASK-441：trait + fake provider contract tests；
- TASK-442：Windows provider adapter，复用 TASK-437 / TASK-438；
- TASK-443：Host startup/task-end/shutdown coordinator 与 assembly injection；
- TASK-444：真实 Host kill/restart、helper crash、`EXCEL.EXE=0` 验收；仅人类在场执行。

至少覆盖：

- clean journal 收敛；
- malformed/incomplete journal；
- null Excel identity；
- stale/live helper；
- matching Excel process tree；
- timeout / access denied；
- partial journal cleanup；
- task-end failure 不释放 anchor/shadow/approval；
- startup overflow 超过 8 journals；
- shutdown 与 ToolBus 顺序；
- 真实 Host/helper crash 与 restart identity revalidation。

### D10：production gate 保持关闭

在 ADR-0117 被明确接受且 TASK-441 至 TASK-444 全部完成前：

- production `tools.json` 继续为空；
- ToolBus 不注册 Excel save；
- rollback recipe 与 production assembly 不开放 Excel save；
- 不得用 fake/provider 单测替代真实 Host/helper crash acceptance；
- 不得把 internal recovery receipt 暴露给模型为可回滚凭证。

## 拒绝方案

| 方案 | 结论 | 理由 |
|---|---|---|
| agent-core 直接导入 `windows` 或执行 `taskkill` | 拒绝 | 违反铁律 7，破坏跨平台与可测试边界 |
| 在 platform API 新增 Excel 专用 trait | 拒绝 | 违反 ADR-0111 的应用中立约束 |
| 通过通用 shell/PowerShell Tool 恢复 | 拒绝 | 扩大模型可见 surface，无法保证 identity gate |
| 只返回 `String` incident | 拒绝 | 无法稳定分派，容易丢失 journal 证据 |
| 先释放 anchor/approval，再尝试 recovery | 拒绝 | 恢复失败后无法保留完整证据链 |
| 裸 PID 或仅路径终止进程 | 拒绝 | 会误杀复用 PID 或同名进程 |
| 用 fake crash 冒充真实 Host crash acceptance | 拒绝 | 无法证明 pipe、journal、进程树和重启行为 |

## 影响

- `assistant-platform-api` 将增加一个应用中立的 additive recovery trait 与 data types；
- `HostAssemblyInput` / `ProductionHost` 将增加显式 recovery dependency 与 additive hook；
- Windows platform 增加 production-private provider，但不增加模型可见 Tool；
- ADR 接受前不产生任何产品代码或 public API 变更；
- production Excel save 继续 NO-GO，直到真实崩溃验收完成。

## 验证

ADR 接受阶段验证：

- ADR 登记表编号、状态与文件一致；
- workflow spec 的澄清改为 Accepted 生效契约；
- decisions 索引同时保留 Proposed 历史并追加 Accepted 裁决；
- 文档门禁全绿，产品代码与依赖零改动；
- TASK-441 在 Accepted 落地后才开始实现。

后续 D9 的 test matrix 与 D10 的真实 crash gate 按 TASK-441 至 TASK-444 验收。
