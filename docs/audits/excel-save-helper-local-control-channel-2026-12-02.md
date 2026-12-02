# Excel save-helper local-control channel compatibility audit

日期：2026-12-02
基线：`13d6e623369ab715d5d44767dfcb4f0d764c94f6`
任务：TASK-429
结论：现有认证与 framing 可复用，`WireMessage` 载荷层不兼容；需要 **ADR-0115
Proposed** 增加封闭的本地控制请求/响应消息，接受后才可实现。

## 1. 审计对象

- `crates/ipc/src/handshake.rs`
- `crates/ipc/src/transport.rs`
- `crates/ipc/src/windows_transport.rs`
- `crates/platform/windows/src/excel_save_helper_server.rs`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- ADR-0057、ADR-0113、ADR-0114 与 Accepted workflow spec

## 2. 源码级事实

| 事实 | 证据 | 影响 |
|---|---|---|
| NamedPipe 是双向、单实例、拒绝远程客户端的本地传输 | `windows_transport.rs:68-79`（实例上限与 `PIPE_REJECT_REMOTE_CLIENTS`） | 可继续作为 helper transport |
| `Transport::send/recv` 只接受/返回 `WireMessage` | `transport.rs:11-35` | 不能直接发送 helper 的私有 JSON envelope |
| `WireMessage` 是封闭枚举，当前只有 Hello/Heartbeat/Request/Response/Audit/UI 三类消息 | `handshake.rs:129-151` | 没有 helper local-control 变体 |
| `RequestMessage` 强绑定 `tool_invoke: ToolEnvelope` | `handshake.rs:72-98` | 用于 helper 控制会把工具语义带入进程控制 |
| UI request/response/event 是 ADR-0057 的专属语义 | `handshake.rs:145-150`、ADR-0057 | 同样不能复用 |
| helper binary 目前只做一次认证握手后退出 | `excel_save_helper_server.rs:212-234` | 尚无请求/响应控制循环 |
| helper 的 control envelope 已有封闭业务 schema，但仍是 test-only | `excel_save_helper_control.rs:1-16` | 业务层可复用，缺少通用且不混淆语义的 wire carrier |

## 3. 兼容性矩阵

| 能力 | 当前状态 | 决定 |
|---|---|---|
| Magic / 长度 / CRC32 framing | 已有 | 直接复用 |
| 一次性 token + peer image 白名单 | 已有真实进程测试 | 直接复用 |
| 本机 NamedPipe、拒绝远程客户端 | 已有 | 直接复用 |
| `WireMessage` 封闭版本与写读 | 已有 | 保留 |
| helper 私有控制 JSON | 业务 schema 已存在，但无 wire variant | 新增封闭 local-control carrier |
| Host 控制客户端 | supervisor 只负责 launch/identity/reap | 后续实现卡补齐 |
| helper 请求循环 | 当前握手后退出 | 后续实现卡补齐 |

## 4. 被否决的捷径

### 4.1 复用 `RequestMessage` / `ToolEnvelope`

会把 helper lifetime、journal、save/rollback 等进程控制语义塞入模型工具信封，
迫使 Tool schema、handler 校验和 helper 控制共同演进；ADR-0057 已经对 UI 命令
拒绝过同类做法。

### 4.2 复用 UI 信封

`UiRequest` / `UiResponse` / `UiEvent` 属于桌面 UI 命令与单向事件，不是 Host 对
受监督子进程的控制协议。

### 4.3 给 `Transport` 增加任意 `send_raw` / `recv_raw`

会把未验证的任意字节暴露到公共 trait，所有 transport 实现都要承担泛化风险，也让
channel/version/correlation/size 约束失去共同落点。

### 4.4 在 `platform-windows` 另造第二套 framing

违反 ADR-0113“复用或对齐既有 IPC；不兼容先改 ADR”的要求，并重复 magic、CRC、
超时和断连语义。

### 4.5 任意 JSON 隧道

任意 channel 或任意 command 会把 helper 协议退化成通用 IPC shell，违反
AGENTS §7 和 ADR-0113 D3。

## 5. 建议

提交 `ADR-0115 Proposed: Authenticated local-control payload channel`：

- 在现有认证握手后增加封闭的 `LocalControlRequest` / `LocalControlResponse`；
- 使用既有 hello capabilities 协商 `local_control.excel_save_helper.v1`；
- channel 使用 closed enum，首个唯一值 `excel_save_helper_v1`；
- carrier 只校验 request id、channel、UTF-8、16 MiB frame 内的 256 KiB payload
  上限、顶层 exact fields 与消息方向；
- helper 业务层继续校验自己的 exact control schema、task/session/helper identity、
  TTL 与 phase；
- 不改变 `RequestMessage` / `ResponseMessage` / UI 信封，不新增通用 raw transport；
- ADR-0115 Accepted 且实现卡通过正负测试后，才允许 Host/helper control loop。

## 6. 验证边界

本审计没有运行 helper、Excel、COM 或 GUI；没有修改 `crates/**`、protocol schema、
ErrorCode、依赖、ToolBus、`tools.json`、rollback 或 assembly。TASK-429 的 DoD 是
审计与 Proposed ADR，不是 IPC 实现完成。
