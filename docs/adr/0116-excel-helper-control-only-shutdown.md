# ADR-0116: Excel helper control-only clean shutdown

状态：**Accepted**（2026-12-03；人类批准；TASK-433）
日期：2026-12-03
Clarifies：ADR-0113、ADR-0114、ADR-0115
Supersedes：—
Superseded by：—
关联：TASK-423、TASK-424、TASK-425、TASK-427、TASK-430、TASK-431
落点：`docs/spec/excel-t22-production-save-workflow.md`（接受后更新）

## 背景

ADR-0115 D7 要求真实 helper binary 完成
`start_session -> heartbeat -> shutdown` 闭环，但现有 Accepted 契约存在交叉冲突：

- ADR-0114 D3 要求 durable `terminal` phase 必须携带完整 Excel identity；
- 当前 control state machine 只允许 `closing -> shutdown -> terminal`；
- 尚未执行 `open_writable` 的控制烟测没有、也不得伪造 Excel identity。

若直接放宽 `terminal`，恢复层会把“尚未验证 Excel”当成“无 owned Excel”；若直接
允许 `open -> terminal`，当前 journal identity 断言又会失败。两种做法都会削弱
crash recovery 的安全边界。

## 决策

新增一个受限的 **control-only clean shutdown** 分支，只用于 helper 在进入 owned
Excel 生命周期前完成控制烟测。

### D1：允许的唯一序列

```text
start_session -> heartbeat -> shutdown
```

`shutdown` 只能从 `open` phase 进入 control-only clean shutdown，且必须同时满足：

- 当前 session 从未执行 `open_writable`；
- `open_writable_attempted` latch 必须为 `false`；收到该 message kind 时在 payload
  校验和任何 journal/Excel 副作用之前立即置为 `true`，该 latch 在进程内永不重置；
- `excel_identity` 仍为 `null`；
- helper identity、task/session、workbook path、request id、deadline 和 payload
  全部通过现有 exact-field/bounded 校验；
- 本请求通过 `LocalControlRequest` 的认证、capability、方向和 request-id 关联。

任一条件不满足时继续走原有 state machine；`open` 以外的 phase 不得使用该分支。

### D2：不发布伪造 terminal

control-only clean shutdown 不发布 `terminal` journal，因为 ADR-0114 对
`terminal` 的完整 Excel identity 要求保持不变。

helper 不删除任何 journal。它返回结构化 `control_closed`，关闭 transport 并以成功
状态退出；`starting` / `open` journal 继续保留，直到 supervisor/recovery 观察到
helper 已退出且 clean response 已被 Host 接收。

supervisor/recovery 只有在以下条件全部满足后才允许清理 early journal：

- phase 仍为 `open`；
- `excel_identity` 仍为 `null`；
- 已观察到与当前 request 匹配的 `control_closed` response；
- helper 已退出且完整 identity 与 journal 匹配；
- journal 文件集合只属于该 task/session/helper identity；
- 没有 `writing`、`saved`、`closing` 或 `terminal` 记录。

多文件删除不是原子操作。清理按固定顺序执行并记录每一步；任何删除失败或部分完成后
发现剩余文件，整个动作只能返回 `Incident`，保留剩余文件与删除结果，不得报告
`RemoveJournal` 或 clean shutdown success。

### D3：异常路径

- 在 `start_session` 后、clean shutdown 前崩溃：保留 `starting/open` journal；
  recovery 按 ADR-0114 D4 对 `excel_identity=null` 返回 `Incident` 或等待 live
  helper，永不 kill Excel。
- helper 在返回 `control_closed` 前崩溃、Host 未收到 clean response，或 helper identity
  缺失：保留 journal 并返回 `Incident`，不得依据“看起来没有 Excel”删除证据。
- `open_writable` 尝试失败但没有 durable phase：进程内 latch 阻止后续 clean
  shutdown；若进程同时崩溃，recovery 仍因 early/null identity 返回 `Incident`。
- 已出现任何 Excel identity 或进入 `writing` 后：禁止 control-only 分支，只能
  走原有 save/rollback/close/terminal 状态机。
- duplicate/stale request id、deadline 过期、路径或 helper identity 漂移：
  fail-closed，不删除 journal。

### D4：response 语义

control-only clean shutdown 的 response payload 必须显式包含封闭结果
`control_closed`，不得伪造 `saved`、`rollback`、`terminal` 或 Excel success。
该 response 只是 Host 授权后续 cleanup 的证据，不等于 journal 已删除。

### D5：实现门禁

本 ADR Accepted 后才允许：

1. 同步 workflow spec 的 control-only clean shutdown 状态与 journal 清理规则；
2. 修改 test-only control state machine，加入不可重置的
   `open_writable_attempted` latch 并补齐正负测试；
3. 真实 helper binary 完成 `start_session -> heartbeat -> shutdown`；
4. supervisor/recovery 仅在 clean response + helper exited + null identity 后清理
   early journal，部分删除失败进入 Incident；
5. 注入 crash-before-clean-shutdown，验证 early journal 保留且 recovery 不 kill；
6. 保持不启动 Excel/COM、不注册 Tool、不扩大 production surface；
7. 独立 review no P0-P2。

## 拒绝方案

| 方案 | 结论 | 理由 |
|---|---|---|
| 放宽 `terminal` 接受 `excel_identity=null` | 拒绝 | 破坏 ADR-0114 对 owned Excel 的恢复判据 |
| 伪造完整 Excel identity | 拒绝 | 会诱导 recovery kill 错误进程 |
| 把 `shutdown` 改为从 `open` 直接进入 `terminal` | 拒绝 | 仍违反 terminal identity 要求 |
| 新增第二套无 journal 消息名 | 拒绝 | 复制业务 schema、扩大控制面并绕开同一 journal family |
| 用 `close` / `quit` 伪造正常 owned 生命周期 | 拒绝 | 没有 Excel 却伪造关闭阶段，证据失真 |
| helper 返回前自行删除 early journal | 拒绝 | 删除与 response 非原子，最后一个文件删除后崩溃会丢失唯一证据 |

## 影响

- 不改变公共 API、protocol schema、ErrorCode 或依赖；
- control state machine 增加一个 exact pre-owned 分支与不可重置 attempt latch；
- `terminal` 与 recovery 安全规则保持不变；
- 仅解锁真实 helper binary 的控制烟测，不解锁 production save。

## 验证

- `open + null identity + never attempted open_writable + shutdown` 允许并返回
  `control_closed`；
- helper 不得删除 journal；supervisor 只有 clean response + helper exited 后才清理；
- `open_writable` payload 校验/journal 失败后，latch 仍阻止 control-only shutdown；
- `writing/saved/closing/terminal` 永不进入 control-only 分支；
- `open + 非 null identity`、错误 phase、identity/path/deadline 漂移全部拒绝；
- clean shutdown early journal 部分删除失败返回 `Incident` 并保留剩余证据；
- crash-before-clean-shutdown 的 recovery 决策不 kill Excel；
- 真实 helper binary 完成 start/heartbeat/shutdown 闭合退出。
