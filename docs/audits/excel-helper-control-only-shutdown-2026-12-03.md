# Excel helper control-only shutdown audit

日期：2026-12-03
任务：TASK-431
状态：**DRIFT-431-1**

## 结论

TASK-430 已完成 authenticated local-control carrier，但 ADR-0115 D7 的真实 helper
烟测序列不能直接由当前 control state machine 执行。该冲突必须在实现 binary
control loop 前由 ADR 裁决。

## 源码证据

1. `docs/adr/0115-local-control-payload-channel.md` D7 要求真实 helper binary 完成
   `start_session -> heartbeat -> shutdown`。
2. `docs/adr/0114-excel-save-helper-phase-identity.md:64` 规定 `terminal` 必须携带
   完整 Excel identity；同文件 `:114` 要求 null identity 的 terminal 测试全部拒绝。
3. `crates/platform/windows/src/excel_save_helper_control.rs:492` 只允许
   `Phase::Closing + Shutdown -> Phase::Terminal`。
4. `crates/platform/windows/src/excel_save_helper_contract.rs:227` 的独立 contract
   machine 同样只允许 `closing -> shutdown -> terminal`。
5. `docs/spec/excel-t22-production-save-workflow.md:106` 与 `:130` 保持相同的
   terminal identity 要求和 closing-before-terminal 顺序。

因此 `start_session` 后直接 `heartbeat -> shutdown` 会在当前 state machine 返回
`ToolInvalidArgs`；若强行进入 `terminal`，又会在 journal identity 校验处失败。

## 影响

- 不能用真实 helper binary 完成 ADR-0115 D7 step 3。
- 不能通过放宽 terminal identity 或伪造 Excel identity 绕过。
- Host supervisor 接线和 production control loop 继续关闭。

## 建议

采用 ADR-0116 Proposed：

- control-only clean shutdown 只允许在 `open`、`excel_identity=null` 且从未
  `open_writable`（含任何失败尝试）时使用；
- 不发布 terminal；helper 不删除 journal，只返回 `control_closed` 并退出；
- supervisor/recovery 只有在 clean response + helper 已退出 + null identity 后
  才清理 early journal；
- 多文件清理部分失败进入 `Incident` 并保留剩余证据；
- crash-before-clean-shutdown 继续由 recovery 对 null identity 返回 Incident；
- 实现真实 helper binary 的三步烟测前后均补齐负向测试。

## 拒绝方案

- 放宽 `terminal`：会让恢复层误判 owned Excel 状态；
- 空 object/默认 PID 冒充 identity：违反无静默失败与完整身份原则；
- 第二套无 journal 控制消息：复制 schema 并扩大控制面；
- 伪造 close/quit：把没有 Excel 的烟测装作 owned 生命周期。
- helper 自行先删 journal：删除与 response 非原子，崩溃窗口会丢失唯一恢复证据。
