# ADR-0115: Authenticated local-control payload channel

状态：**Accepted**（2026-12-02 人类明确批准；TASK-429 / TASK-430）
日期：2026-12-02
Clarifies：ADR-0057、ADR-0113
Supersedes：—
Superseded by：—
关联：TASK-423、TASK-424、TASK-425、TASK-427、TASK-428、TASK-429、TASK-430
落点：`docs/spec/ipc-protocol.md`

> 接受时机械修正：capability catalog 的 ID 契约只允许两段式
> `<layer>.<capability>`，因此本 ADR 的
> `local_control.excel_save_helper.v1` 统一写为
> `local_control.excel_save_helper_v1`；版本仍由 capability descriptor 的
> `1.0.0` 表达，协议语义不变。

## 背景

ADR-0113 要求 Excel save helper 复用或对齐既有 Host/Agent IPC 的认证握手与 framing，
并禁止在既有接口不兼容时临时发明第二套 transport。TASK-429 审计确认 NamedPipe、
magic/长度/CRC32、一次性 token 与对端镜像白名单均可复用，但 `WireMessage` 目前只有
工具形状、UI 形状、heartbeat 和审计消息，没有可承载 helper 私有控制 JSON 的封闭
载荷。

直接复用 `RequestMessage` 会把 helper 生命周期与 `ToolEnvelope` 语义绑定；复用 UI
信封会混淆桌面 UI 与受监督子进程控制；给 `Transport` 增加任意 raw bytes 又会绕过
共同的消息方向、channel 与尺寸校验。

## 决策

在 `assistant-ipc` 的既有认证握手之后，增加**封闭的本地控制请求/响应载荷通道**。

### D1：保留 transport，能力协商后才启用 local-control

- 继续使用本机 NamedPipe、拒绝远程客户端；
- 继续使用一次性 token、对端进程镜像白名单、magic/长度/CRC32 framing 与超时；
- local-control 消息只能出现在成功 `ServerHello` 之后；
- 双方必须通过既有 `ClientHello.capabilities` / `ServerHello.capabilities` 协商
  capability `local_control.excel_save_helper_v1`；
- capability 缺失、只在一侧出现或不匹配时，握手本身仍可成功供旧消息使用，
  但任一方不得发送/接受 local-control 消息；
- 不提升 `IPC_PROTOCOL_VERSION` 来隐式广播新 wire variant；能力是否可用由显式
  capability 决定，避免旧 Peer 在第一条控制请求时才遇到 serde 反序列化失败。

### D2：新增独立 wire messages

新增两个消息变体：

```text
LocalControlRequest {
  channel,
  request_id,
  payload
}

LocalControlResponse {
  channel,
  request_id,
  payload
}
```

- 请求只允许 client -> server；
- 响应只允许 server -> client；
- 顶层 exact fields 只允许上述三项；未知字段、重复键和缺失字段均拒绝；
- 任一方向出现相反消息、无 capability/握手先发、或 response `request_id`
  不匹配请求均 fail-closed。

### D3：channel 是封闭服务标识

首个且唯一允许的 channel：

```text
excel_save_helper_v1
```

channel 必须用代码 enum 与 serde 固定值表达，不能接受客户端任意字符串。新增
channel 需要新的 ADR 增量或 superseding decision。

### D4：carrier 只承担通用边界

`assistant-ipc` 只负责：

- channel 是否属于 closed enum；
- `request_id` 非空、最多 64 bytes，仅 ASCII 字母数字及 `-_`；
- payload 必须是 UTF-8 JSON object；
- payload <= 256 KiB，且外层 frame 继续受 16 MiB 硬上限；
- 请求/响应方向与 `request_id` 匹配。

Excel helper 业务层继续负责：

- `schema_version`、`message_kind` 闭集；
- task/session/helper identity、TTL、phase 与 exact payload schema；
- path、scalar、cell 数、formula/macro/shell/COM-name 禁令；
- journal 与结构化错误。

`assistant-ipc` 不解释 Excel 私有字段，也不提供 dispatcher。carrier 的
`request_id` 是唯一请求身份；helper payload 不得再携带第二个 `request_id`，
journal 直接从 carrier 绑定该值。若未来需要兼容带内 ID，必须显式规定
carrier 与 payload 必须逐字相等并加入漂移负向测试。

### D5：禁止通用隧道

- payload 不能选择任意 handler；
- 不接受 `run`、`exec`、`shell`、`powershell`、`macro`、`vba`、
  `raw_dispatch`、`invoke_member` 或任意 COM member；
- 不新增 `Transport::send_raw` / `recv_raw`；
- 不改变 `RequestMessage`、`ResponseMessage` 或 UI 信封。

### D6：错误与版本

- 未知 channel、错误方向、空/超界 `request_id`、非 UTF-8/object payload、
  超 256 KiB payload 均拒绝；
- `LocalControlRequest/Response` 顶层必须使用 `deny_unknown_fields` 等价语义；
- 不使用 payload 内的“默认 action”或跳过未知字段来保持兼容；
- 新 channel 或 payload 语义变化必须显式升级 channel，不复用旧名。

### D7：实现门禁

本 ADR 只有转为 Accepted 后才允许实现：

1. 更新 `docs/spec/ipc-protocol.md` 与 capability catalog，冻结
   `local_control.excel_save_helper_v1`、wire messages、方向与负向判据；
2. 为 `assistant-ipc` 增加 round-trip、未知/缺失字段、缺失 capability、
   未知 channel、错误方向、超界 request id、坏 UTF-8、无握手先发与
   request-id mismatch 测试；
3. 真实 helper binary 完成一次 `start_session -> heartbeat -> shutdown` 闭环；
4. Host supervisor 启动 helper、连接、握手、控制、等待退出并回收；
5. 仍不启动 Excel/COM，不注册 Tool，不实现 save/rollback；
6. 独立 review no P0-P2。

真实 Excel/COM save、Host/helper crash、Open/Close/Quit hang 与最终
`EXCEL.EXE=0` 仍按 ADR-0113 D6 由后续人类在场验收卡把关。

## 拒绝方案

| 方案 | 结论 | 理由 |
|---|---|---|
| 复用 `RequestMessage` / `ToolEnvelope` | 拒绝 | 把进程控制绑定到模型工具语义 |
| 复用 UI request/response/event | 拒绝 | UI 命令与受监督 helper 生命周期不是同一协议 |
| `Transport::send_raw` / `recv_raw` | 拒绝 | 公共 trait 暴露任意字节，丢失统一校验落点 |
| platform-private 第二套 framing | 拒绝 | 违反 ADR-0113，重复 magic/CRC/超时/断连 |
| 任意 JSON channel / dispatcher | 拒绝 | 形成通用 IPC shell 与不可枚举控制面 |

## 影响

- `assistant-ipc` 将加法式增加两个 wire message 变体与封闭 channel；
- capability catalog 将加法式增加 `local_control.excel_save_helper_v1`；
- `RequestMessage` / `ResponseMessage` / UI 信封保持原语义；
- Excel helper 业务 schema 保持独立，不进入 protocol crate；
- 不新增第三方依赖，不新增 ErrorCode，不开放 production Excel Tool。

## 验证

接受后至少验证：

- `LocalControlRequest/Response` serde round-trip 与 exact fields；
- capability 仅单侧出现、缺失或未知时不启用 local-control；
- 未知 channel、错误方向、空/超界 request id、非 UTF-8/object payload 与
  超 256 KiB 全部拒绝；
- 顶层未知字段、未握手先发、request-id mismatch 与断连显式失败；
- 真实 helper child process 完成 start/heartbeat/shutdown 并有界 reap；
- 不发生 ToolEnvelope/UI 语义复用，不出现 generic raw transport。
