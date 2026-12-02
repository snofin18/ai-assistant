# TASK-429 Excel helper local-control channel compatibility audit

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper IPC contract

---

## write scope

- `tasks/TASK-429-excel-helper-local-control-channel-audit.md`
- `docs/audits/excel-save-helper-local-control-channel-2026-12-02.md`
- `docs/adr/0115-local-control-payload-channel.md`
- `docs/adr/README.md`
- `docs/memory/decisions.md`
- `MEMORY.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

审计 `assistant-ipc` 是否能在不混淆 Tool/UI 语义的前提下承载 Excel save-helper
的封闭控制消息，并以 Proposed ADR 冻结后续实现所需的本地控制载荷通道。

## In scope

- 核对 `NamedPipeTransport`、`WireMessage`、`RequestMessage`、`ResponseMessage`
  与 UI 专属消息的实际 wire contract。
- 形成兼容性矩阵，明确哪些层可直接复用、哪些能力当前缺失。
- 新增 ADR-0115 Proposed，冻结认证后的本地控制请求/响应通道、封闭 channel、
  correlation、payload 上限、错误与实现门禁。
- 记录为何继续使用 ToolEnvelope、UI 信封、`Transport::send_raw` 或第二套
  platform-private framing 都不合适。
- 保持公共 IPC API、protocol schema、ErrorCode、依赖与 production Tool surface
  不变。

## Out of scope

- 不实现 `assistant-ipc` 新消息、transport 方法或 Excel helper control loop。
- 不修改 `crates/ipc`、`crates/platform/windows`、schema、ErrorCode 或 Cargo 依赖。
- 不启动 helper、Excel、COM 或 GUI，不实现 save/rollback/readback。
- 不注册 `tools.json`、ToolBus Tool、rollback recipe 或 production assembly。
- 不把 Proposed ADR 冒充 Accepted；ADR-0115 接受前不得开始实现。

## 必须遵守

1. 传输帧、CRC、尺寸上限、一次性 token 与对端镜像白名单可复用；不得另造第二套。
2. helper 控制 JSON 不得塞入 `ToolEnvelope` 或 UI 信封来规避 schema 设计。
3. channel 必须是封闭服务标识，不能是任意字符串或通用 JSON 隧道。
4. Proposed ADR 必须列出替代方案、拒绝理由、接受后的实现门禁和负向验收。
5. 本卡只改文档；公共 API/schema/ErrorCode/依赖/production surface 零改动。

## 验收

```powershell
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
cargo run -p xtask -- check-ledger
git diff --check
```

预期：审计与 Proposed ADR 一致，治理门禁通过；没有产品代码或公共契约改动。

## DoD

- [x] `assistant-ipc` 当前 compatibility/incompatibility 有源码级矩阵。
- [x] ADR-0115 Proposed 冻结封闭 local-control channel 与明确实现门禁。
- [x] 替代方案与拒绝理由完整，尤其不得复用 ToolEnvelope / UI 信封。
- [x] 产品代码、公共 API/schema/ErrorCode、依赖与 production surface 零改动。
- [x] 治理门禁与 PR/CI/merge/main CI 证据完成。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-429 Excel helper local-control channel compatibility audit
【目标】审计现有 IPC 并提交 ADR-0115 Proposed，不实现公共 API
【write scope】仅：本卡、IPC 审计、ADR-0115/registry/decisions、Stage 2、PLAN、README、LEDGER
【铁律】契约先行；不得混用 Tool/UI 语义；无公共 API 改动；生产 surface 保持关闭
【禁止】不改 crates/**、schema、ErrorCode、依赖；不启动 helper/Excel/COM/GUI；不实现 control loop
【验收】adr-index、memory-counts、docscan、card-check、check-ledger、diff check
【依赖】ADR-0113/0114 Accepted；TASK-423/424/425/427/428 Done
【疑问】无；默认只提交 Proposed ADR，等待人类接受后再实现
```

### 2. 实际修改

- 新增 `docs/audits/excel-save-helper-local-control-channel-2026-12-02.md`：
  对 `NamedPipeTransport`、`WireMessage`、`RequestMessage`、UI 信封和 helper
  现有 test-only control schema 做源码级兼容矩阵。
- 新增 ADR-0115 Proposed：冻结认证后经
  `local_control.excel_save_helper.v1` capability 协商启用的封闭
  `LocalControlRequest` / `LocalControlResponse`、首个唯一 channel
  `excel_save_helper_v1`、唯一 request-id/UTF-8 JSON object/256 KiB 边界、
  顶层 exact fields、方向规则与实现门禁。
- 回填 ADR 登记表、`docs/memory/decisions.md` 与 `MEMORY.md` 派生规模。
- 同步 Stage 2、PLAN、README 与 LEDGER Review 行。
- 未修改 `crates/**`、protocol schema、ErrorCode、依赖、ToolBus、`tools.json`、
  rollback、assembly 或 production surface。

### 3. 验收记录

- `cargo run -p xtask -- adr-index`：PASSED，104 files，0 error / 0 warning。
- `cargo run -p xtask -- memory-counts`：PASSED，0 error / 1 warning；
  warning 为既有 `docs/memory/apps/paint.md` 超归档阈值。
- `cargo run -p xtask -- docscan`：PASSED，0 error / 183 warning。
- `cargo run -p xtask -- card-check`：PASSED，0 error / 477 warning。
- `cargo run -p xtask -- check-ledger`：PASSED，0 error / 0 warning。
- `git diff --check`：PASSED。
- 产品代码与公共契约零 diff；本卡为 docs-only。
- implementation PR #952：checks **11/11 success**，0 failed / 0 pending。
- merge：`ecc04e74df7b238e4a6eb012aa62c862875c4525`。
- post-merge main CI `46807650957`：attempt 1 Windows `cargo test` 命中既有
  `excel_save_helper_binary` identity-capture flake；`gh run rerun --failed`
  attempt 2 **success**。

### 4. DoD 核对

- [x] `assistant-ipc` 当前 compatibility/incompatibility 有源码级矩阵。
- [x] ADR-0115 Proposed 冻结封闭 local-control channel 与明确实现门禁。
- [x] 替代方案与拒绝理由完整，尤其不得复用 ToolEnvelope / UI 信封。
- [x] 产品代码、公共 API/schema/ErrorCode、依赖与 production surface 零改动。
- [x] PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 无产品、范围或公共契约偏差。
- Proposed ADR 是当前明确的人工闸门；ADR-0115 Accepted 前不得继续实现
  `assistant-ipc` 或 Host/helper control loop。
- evidence 阶段首次重新获取 4 个热点文件锁时，检测到上一轮 owner
  `codex-task429-evidence-01a234d7` 的残留锁，等待 30s 后 exit 5 并按规则回滚；
  随后按原 owner 正常 release 并由 `codex-task429-done-01a2354e` 重新获取。
  `LEDGER.md` 已追加独立通报行。
- shell 审计：TASK-429 implementation turn `bash=28 cmd=0 missing=0`，evidence
  turn `bash=1 cmd=0 missing=0`；独立 review agent 另报 `bash=4`。

### 6. 新增长期记忆

- ADR-0115 Proposed 与 `docs/memory/decisions.md` 已记录：helper 控制通道不得复用
  ToolEnvelope/UI 信封、不得 expose raw transport、不得形成通用 JSON 隧道；
  `MEMORY.md` 的 decisions 规模同步为 360 行 / 123 条。

### 7. 遗留问题与下一步

- implementation PR 合并后另开 docs/evidence PR 回填 PR/CI/merge/main CI。
- 等待人类决定 ADR-0115：Accepted 后才能派发 `assistant-ipc` local-control
  实现卡；拒绝或要求改方案时保持 IPC、helper loop 与 production surface 关闭。
- `excel_save_helper_binary` identity-capture flake 在 main CI attempt 1 复现、
  attempt 2 通过；TASK-429 不扩 scope，若后续再次命中应另开 test-only 稳定化卡。

### 8. 外部证据

- implementation PR：`https://github.com/snofin18/ai-assistant/pull/952`
- PR checks：11/11 success
- merge：`ecc04e74df7b238e4a6eb012aa62c862875c4525`
- post-merge main CI：`46807650957` attempt 1 failure（helper identity flake）→
  attempt 2 success
- 本证据 PR 的 merge/main CI 不递归写回本卡。

### 9. 给审阅者的关注点

- 核对 helper 私有控制 JSON 是否确实不能安全复用 `RequestMessage` /
  `ToolEnvelope` 或 UI 信封。
- 核对 ADR-0115 的 capability 协商、channel 是否封闭、request-id 是否唯一，
  以及 payload 上限是否落在 carrier，而 Excel
  identity/phase/schema 是否仍由 helper 业务层持有。
- 核对 ADR Accepted 前的实现门禁、方向规则、request-id mismatch 与负向测试清单
  是否足以阻止通用 JSON 隧道。
- 核对 main CI attempt 1 的失败已被如实保留，未用 attempt 2 success 掩盖。

### 10. 独立审查修复

- P2：新增 wire variant 若只依赖同一协议版本，旧 Peer 会在首条控制消息才失败。
  ADR 现在要求通过既有 hello capabilities 协商
  `local_control.excel_save_helper.v1`；缺失/单边/不匹配时不得发送或接受
  local-control，且不提升 `IPC_PROTOCOL_VERSION` 来隐式广播新变体。
- P2：carrier `correlation_id` 与 helper `request_id` 关系不清。ADR 现改为唯一
  `request_id`：最多 64 bytes、ASCII 字母数字及 `-_`；helper payload 不得再带
  第二个 request id，journal 直接从 carrier 绑定。
- P3：补齐顶层 `deny_unknown_fields` 等价语义及对应负向测试清单。
- P3：修正 NamedPipe 实例上限/remote-client 拒绝的审计证据行号。
