# ADR-0113: Excel T2.2 production save helper-process boundary

状态：**Accepted**（2026-11-30 人类明确批准；TASK-421）
日期：2026-11-30
Clarifies：ADR-0108、ADR-0110、ADR-0111
Supersedes：—
Superseded by：—
关联：TASK-407、TASK-409、TASK-415、TASK-418、TASK-419、TASK-420、TASK-421
落点：`docs/spec/excel-t22-production-save-workflow.md`

## 背景

TASK-407 / TASK-409 已证明真实 COM 的单次与重复写入校准；TASK-415 / TASK-418 /
TASK-419 已证明 private L1 scalar file transaction、task-end owner 和失败证据保留。
这些证据仍不足以开放 production Excel save Tool：

- 同进程 worker 无法在 Host 整体崩溃后继续验证或收敛 owned Excel；
- production save 需要把 Excel Save、文件 digest、shadow restore 与 task-end 串成一条链；
- 当前没有 helper process 的 IPC、认证、发现、回收和崩溃注入契约；
- production `tools.json`、ToolBus、rollback 和 assembly 必须继续为空。

## 决策

采用 **独立 Excel save helper process** 作为长期 production 方案，先用 Proposed/Draft
契约完成决策，再另行派发实现卡。

### D1：Host 崩溃恢复是 production 目标

helper 必须在 Host 进程异常退出后继续持有有界的会话状态，按 journal 与身份验证
回收 owned Excel；不得把同进程 thread watchdog 冒充 Host 崩溃恢复。

### D2：进程与所有权边界

- 每个 Excel save task 最多一个 helper，helper 最多拥有一个 Excel application。
- helper 的身份至少包含：helper PID、creation FILETIME、executable path、pipe nonce。
- Excel 的身份至少包含：PID、creation FILETIME、executable path。
- 只有 helper 与 Excel 的完整身份都匹配 journal 时，才允许终止进程树。
- COM 指针、IDispatch、STA guard 和 element/handle 不跨进程；跨进程只传有界控制消息。

### D3：IPC 契约

- 使用本机专用 NamedPipe，pipe 名带随机 nonce；不接受远程 pipe 名。
- 复用或对齐既有 Host/Agent IPC 的认证握手与 framing；不得新造无语义 JSON 隧道。
- 控制消息有界、封闭、带 request id；拒绝 shell、PowerShell、宏、VBA、通用
  `run`、`invoke`、`raw_dispatch`、任意 COM member/name。
- 至少支持：start session、open writable、execute scalar save、rollback、
  heartbeat/status、close/shutdown。
- 每个请求必须校验 task/session/helper identity、TTL、phase 和 payload bounds。

### D4：journal 与恢复

- journal 仓库外有界存储，包含 helper identity、Excel identity、workbook path、
  task/session、phase、deadline 和结果摘要。
- helper 在 Open / Save / Rollback / Close / Quit 前后发布明确 phase。
- Host 崩溃后，后续 Host 启动或 recovery supervisor 必须读取 journal；
  身份不完整、过期 key、重复记录或未知 phase 一律 fail-closed。
- 只有证实 helper 已退出且 Excel 仍匹配完整身份时，才允许回收 Excel；
  回收失败返回结构化 incident 并保留 journal，不得静默删除。

### D5：save/rollback 状态机

- `starting -> open -> writing -> saved -> closing -> terminal`；
- 任何输入或身份错误发生在写入前时不得创建 Excel 或 shadow；
- save 失败、digest 漂移、rollback 前置条件不满足或 cleanup 失败必须保留证据；
- 成功保存必须有 post-save digest、post-fingerprint 和受控 cleanup；
- 模型只看到结构化成功/失败，不接触 helper IPC、文件句柄或 COM 对象。

### D6：production gate

在这些条件全部满足前，禁止 production `tools.json`、ToolBus registration、rollback
recipe 和 assembly：

1. ADR/spec Accepted，且实现卡与 spec 同步；
2. helper fake/journal/IPC negative tests 全绿；
3. 人类在场真实 COM 保存/恢复、Host crash、helper crash、Open/Close/Quit hang 证据；
4. `EXCEL.EXE=0`、文件 digest、shadow 证据和 incident 边界可复核；
5. 独立 review no P0-P2。

## 影响

- Windows platform 增加独立进程 identity、pipe、journal 和 cleanup 语义；
- agent-core 只做领域状态机与 save transaction 编排；
- production Tool surface 仍需后续单独卡；
- 需要真实 Host/child 崩溃验收，不能仅靠 fake unit tests。

## 拒绝方案

- 只用同进程 watchdog，却宣称 Host 崩溃可恢复；
- 通过通用 shell、PowerShell、VBA、宏或任意 COM invoke 操作 Excel；
- 只靠裸 PID 或只靠路径终止 Excel；
- 把 test-only owner 或 TASK-407/409 harness 冒充 production save caller；
- 在 helper identity、IPC 认证和 journal 恢复尚未验收时注册模型可见 Tool。

## 验证

ADR 的生效前提和门禁由 `docs/spec/excel-t22-production-save-workflow.md` 固定。
本 ADR 已接受为长期 production save 边界，但实现仍需独立卡、真实崩溃验收和
production gate；本 ADR 不直接授权 production `tools.json`、ToolBus 或 assembly 注册。
