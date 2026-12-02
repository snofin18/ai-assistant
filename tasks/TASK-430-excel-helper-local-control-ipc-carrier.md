# TASK-430 Excel helper local-control IPC carrier

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper IPC carrier

---

## write scope

- `tasks/TASK-430-excel-helper-local-control-ipc-carrier.md`
- `docs/adr/0115-local-control-payload-channel.md`
- `docs/adr/README.md`
- `docs/spec/ipc-protocol.md`
- `docs/memory/decisions.md`
- `MEMORY.md`
- `crates/ipc/src/local_control.rs`
- `crates/ipc/src/local_control_tests.rs`
- `crates/ipc/src/lib.rs`
- `crates/ipc/src/handshake.rs`
- `crates/ipc/src/transport.rs`
- `crates/ipc/src/windows_transport.rs`
- `crates/ipc/tests/local_control_contract.rs`
- `crates/ipc/README.md`
- `protocol/capability-matrix/capability-1.0.json`
- `protocol/adapter-catalog/adapter-catalog-1.0.json`
- `crates/protocol/src/generated/capability.rs`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

在 `assistant-ipc` 的既有认证 NamedPipe 传输上落地 ADR-0115 的封闭
local-control request/response carrier；本卡只交付 wire 类型、能力协商、
方向与关联校验，不实现 Host/helper control loop。

## In scope

- 将 ADR-0115 转为 Accepted，并把 capability ID 规范为两段式
  `local_control.excel_save_helper_v1`。
- 新增 `LocalControlChannel`、`LocalControlRequest`、`LocalControlResponse`
  及严格构造/解析校验。
- 通过既有 hello capability 列表协商 local-control；缺失、单侧、未知或
  版本不匹配时不启用。
- 在 Windows NamedPipe 发送/接收边界强制 request client→server、
  response server→client、必须完成握手且能力已协商。
- 强制 response 的 channel 与 `request_id` 匹配对应 request。
- 更新 IPC spec、capability catalog、generated catalog 与 crate 文档。
- 补齐 round-trip、exact fields、边界、方向、capability 和关联负向测试。

## Out of scope

- 不实现 Excel helper business schema、dispatcher、control loop 或 Host supervisor。
- 不启动 helper、Excel、COM 或 GUI。
- 不新增 `Transport::send_raw` / `recv_raw`、通用 JSON tunnel 或第二套 transport。
- 不复用 `RequestMessage` / `ToolEnvelope` / UI 信封。
- 不注册 ToolBus、`tools.json`、rollback recipe 或 production assembly。
- 不新增依赖、crate、ErrorCode 或改变既有 Tool/UI 信封语义。

## 必须遵守

1. local-control 只能在成功 `ServerHello` 后使用，且 capability 必须双边匹配。
2. 顶层字段闭集为 `channel`、`request_id`、`payload`；关闭未知字段。
3. `request_id` 非空、≤64 bytes、仅 ASCII 字母数字及 `-_`。
4. payload 必须是 UTF-8 JSON object，序列化后 ≤256 KiB。
5. request 只允许 client→server，response 只允许 server→client。
6. response channel 和 `request_id` 必须匹配对应 request。
7. ADR、spec、catalog、代码和测试必须使用同一 capability ID。

## 验收

```powershell
cargo test -p assistant-ipc
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo run -p xtask -- verify-schemas
cargo run -p xtask -- codegen --check
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- check-comments
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-ledger
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
cargo deny check
git diff --check
```

预期：全部通过；负向测试真实覆盖未知/缺失字段、未知 channel、非法
`request_id`、payload 非 object、payload 超限、错误方向、能力缺失/单侧/
版本不匹配、未握手先发和 response mismatch。

## DoD

- [ ] ADR-0115 已转 Accepted，capability ID 与 schema 规则一致。
- [ ] `LocalControlRequest/Response` 在 `assistant-ipc` 可严格 round-trip。
- [ ] capability 缺失、单侧、未知、版本不匹配时 local-control 不启用。
- [ ] NamedPipe 在握手前、错误方向和未协商能力时拒绝 local-control。
- [ ] request/response `request_id` 关联在发送/接收边界强制校验。
- [ ] exact fields、request id 与 payload 上限均有正负测试。
- [ ] 未新增 raw transport、通用 dispatcher、依赖、ErrorCode 或 production surface。
- [ ] 全部验收命令、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0113 Accepted；ADR-0115 已获人类批准。
- TASK-423 认证 helper handshake、TASK-424/427 helper journal、
  TASK-425 supervisor、TASK-429 local-control audit 均 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-430 Excel helper local-control IPC carrier
【目标】接受 ADR-0115 并实现封闭 local-control 编译/传输载体
【write scope】仅：本卡、ADR-0115/registry、IPC spec、decisions/MEMORY、
  crates/ipc carrier/握手/Windows 方向校验与测试、capability catalog/生成物、
  Stage 2、PLAN、README、LEDGER
【铁律】契约先行；不可信输入先校验；无静默失败；公共 API/schema 变更须有 ADR；
  不放宽断言；热点文件先取 guard
【禁止】不做 raw transport/通用 tunnel/dispatcher；不启动 helper/Excel/COM/GUI；
  不注册 ToolBus/tools.json/rollback/assembly
【验收】assistant-ipc 专项、workspace、fmt/clippy、schema/codegen、治理门禁、
  cargo deny、diff check
【依赖】ADR-0113 Accepted；TASK-423/424/425/427/429 Done；ADR-0115 人类已批准
【疑问】无；三段式 capability ID 与 schema 冲突，按已批准语义修正为两段式
```

### 2. 实际修改

- ADR-0115 转 Accepted；capability ID 机械修正为 schema 允许的两段式
  `local_control.excel_save_helper_v1`（behavior version `1.0.0`）。
- `assistant-ipc` 新增封闭 `LocalControlChannel::ExcelSaveHelperV1`、
  `LocalControlRequest/Response`、严格 `LocalControlRequestId` 与
  `LocalControlPayload`。
- `WireMessage` 加法式增加 `LocalControlRequest/Response`；不复用 Tool/UI 信封。
- `Transport` 增加默认 no-op 的 `record_authenticated_handshake`；真实
  `NamedPipeTransport` 只在 client/server handshake 完成版本、token、session
  校验后记录能力 readiness。
- NamedPipe 连接级 tracker 强制 request client→server、response server→client、
  双边 capability、response correlation 和最多 16 个 pending request。
- capability catalog、generated adapter catalog、IPC spec、decisions、Stage 2、
  PLAN、README、LEDGER 已同步；未改依赖、ErrorCode、ToolBus、`tools.json`、
  rollback、assembly 或 production Tool surface。

### 3. 验收记录

- `cargo test -p assistant-ipc`：PASSED；38 unit、19 coverage contract、
  3 Windows local-control integration、2 architecture、6 Windows failure contract、
  1 doctest。
- `cargo test --workspace`：PASSED；workspace 与 doctest 全绿。
- `cargo fmt --all --check`：PASSED。
- `cargo clippy --all-targets -- -D warnings`：exit 0；仅既存
  `clippy::assert_is_empty` unknown-lint warning。
- `cargo clippy --target x86_64-unknown-linux-gnu -p assistant-ipc --all-targets --
  -D warnings` 与 `--target aarch64-apple-darwin`：PASSED。
- `cargo llvm-cov --workspace --fail-under-lines 75`：PASSED；line coverage
  `78.33%`。
- `cargo run -p xtask -- verify-schemas`：PASSED，7 schema，0 error。
- `cargo run -p xtask -- codegen --check`：PASSED，0 drift / 0 error。
- `cargo run -p xtask -- check-migrations`：PASSED，5 files / 5 registry。
- `cargo run -p xtask -- adr-index`：PASSED，104 files，0E/0W。
- `cargo run -p xtask -- memory-counts`：PASSED，0E/1W（既有 paint archive）。
- `cargo run -p xtask -- check-comments`：PASSED，0E/80W。
- `cargo run -p xtask -- hygiene`：PASSED，556 files，0E/272W；新增 5 条为
  `Transport` trait 方法被既有 bare-stub 规则误报，均为 warning。
- `cargo run -p xtask -- check-ledger`：PASSED，0E/0W。
- `cargo run -p xtask -- docscan`：PASSED，786 files，0E/183W。
- `cargo run -p xtask -- card-check`：PASSED，333 files，0E/486W。
- `cargo deny check`：PASSED；advisories / bans / licenses / sources all ok。
- `cargo run -p xtask -- replay --suite core`：PASSED，2 steps / 5 changes /
  0 mismatch。
- `pnpm --dir apps/desktop-ui lint`、`typecheck`、`test`：PASSED；
  90 Node tests + 5 Vitest。
- `git diff --check`：PASSED。
- 独立 review 首轮发现 1 P2：raw hello 在 handshake 校验完成前可留下 capability
  readiness。已改为显式 `record_authenticated_handshake`，并新增非法 `session_id`
  真实 NamedPipe 回归；复审结论 **no P0-P2**。

### 4. DoD 核对

- [x] ADR-0115 已转 Accepted，capability ID 与 schema 规则一致。
- [x] `LocalControlRequest/Response` 在 `assistant-ipc` 可严格 round-trip。
- [x] capability 缺失、单侧、未知、版本不匹配时 local-control 不启用。
- [x] NamedPipe 在握手前、错误方向和未协商能力时拒绝 local-control。
- [x] request/response `request_id` 关联在发送/接收边界强制校验。
- [x] exact fields、request id 与 payload 上限均有正负测试。
- [x] 未新增 raw transport、通用 dispatcher、依赖、ErrorCode 或 production surface。
- [x] PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 首次同步 hot files 时已在 `guard release` 后完成 `docs/adr/README.md` /
  `docs/memory/decisions.md` 写入；发现后按 ADR-0028 重新取锁并在持锁状态继续，
  LEDGER 已追加流程偏差。
- 本卡生产 carrier、外置测试、Windows integration、ADR/spec/status 合计超过
  400 行单卡预算；原因是 ADR-0115 要求 production carrier 与完整负向矩阵同批
  冻结，拆开会留下未证明的 local-control 安全边界。保持一张卡交付以避免半开的
  协议面。
- PR #954 首轮 Ubuntu/macOS CI 在 clippy 阶段命中 non-Windows `dead_code`：
  NamedPipe tracker 只在 Windows 构造。已把 tracker/角色/上限及对应白盒测试
  `cfg(windows)` 化，并在本机 Linux/macOS target clippy 复验通过。
- shell 选择偏差：严格 rollout audit（`-LastTurns 1 -AllowGrowth`）记录当前
  implementation turn `bash=14`、`cmd=0`、`missing=0`；其中 12 条为读文件/
  门禁/行数检查或 `LEDGER` guard acquisition，2 条为两次 `adr-index`。最终
  evidence 阶段会再次审计并回填精确值。

### 6. 新增长期记忆

- `docs/memory/decisions.md` 记录 ADR-0115 Accepted、两段式 capability 修正、
  local-control carrier 边界与 explicit validated-handshake readiness。

### 7. 遗留问题与下一步

- 下一卡实现真实 helper binary 的 `start_session -> heartbeat -> shutdown`
  local-control 闭环，仍不得启动 Excel/COM。
- 后续 Host supervisor 卡完成启动、连接、握手、控制、等待退出与有界回收。
- `excel_save_helper_binary` identity-capture flake 若再次命中 main CI，另开
  test-only 稳定化卡；不得混入本 IPC carrier。

### 8. 外部证据

- implementation PR：[#954](https://github.com/snofin18/ai-assistant/pull/954)
- PR checks：11/11 success（0 failed / 0 pending）
- merge：`c76ef8293d9f40b69d6d8bdd8dea17a42049740d`
- post-merge main CI：`46837405492` success
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- 核对 capability readiness 是否只由完全验证后的 handshake 回调建立。
- 核对 NamedPipe tracker 是否同时封闭方向、capability、pending bound 与 correlation。
- 核对 `LocalControlPayload` 的 object/UTF-8/256 KiB 与 request-id 字符集是否没有
  因 serde 路径产生旁路。
- 核对未复用 ToolEnvelope/UI 信封、未新增 raw transport/dispatcher、未开放 Excel
  或 production Tool surface。
