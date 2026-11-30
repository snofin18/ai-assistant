# TASK-424 Excel T2.2 helper control envelope and phase journal

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper control protocol

---

## write scope

- `tasks/TASK-424-excel-helper-control-journal.md`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_journal.rs`
- `crates/platform/windows/src/excel_save_helper_control_tests.rs`
- `crates/platform/windows/src/cdp/mod.rs`
- `crates/platform/windows/src/lib.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`
- `docs/automations/2026-11-30-round-1.md`

## 目标

基于 ADR-0113、TASK-422 与 TASK-423，补齐 helper 的私有 JSON control-message
envelope、start-session 受信身份绑定和真实 create-new phase journal 语义；不启动
Excel/COM，不开放 production Tool surface。

## In scope

- 定义 schema v1 的封闭 control envelope：schema、request、task/session、七类消息、payload、
  helper identity 与 deadline。
- 解析与编码使用仓库已有、有界且拒绝重复键的私有 JSON 实现，不新增协议或依赖。
- start-session 必须与受信 helper PID、creation FILETIME、executable path、pipe nonce
  完全匹配；后续请求不得漂移 schema/task/session/helper identity。
- 六相位状态机成功后才消费 request id；任何校验或 journal 写入失败不得部分推进。
- 在仓库外测试 root 中按 phase 发布唯一、create-new、fsync 的 journal 文件；每 session
  最多 8 个活动文件，记录 task/session/helper identity、phase、deadline 与结果摘要。
- 覆盖非法字段、未知 kind、禁止 operation、超限 payload、重复 request、身份漂移、
  journal 冲突与上限。
- 同步 Windows crate README、Stage 2、PLAN、README 与 LEDGER。

## Out of scope

- 不把私有无依赖 envelope 接入 production NamedPipe 控制循环；现有 binary 仍只完成
  认证握手并退出。
- 不实现 Host launch/recovery supervisor、真实进程启动/终止、COM save、Excel open、
  rollback、文件 shadow、ToolBus、`tools.json` 或 assembly。
- 不修改 `assistant-ipc`、`assistant-platform-api`、protocol schema、ErrorCode、公共 API、
  Cargo 依赖、unsafe 或 lint。
- 不启动真实 Excel/COM/GUI，不读写用户工作簿。

## 必须遵守

1. 消息集合封闭；通用 `run` / `exec` / shell / PowerShell / macro / VBA / raw COM
   invoke 全部显式拒绝。
2. 请求内 helper identity 是待校验输入，不能代替服务端通过 IPC 取得的受信 identity。
3. JSON 拒绝未知/缺失字段、重复键、超限深度/payload 和非零/有界之外 id。
4. journal 只使用 create-new；写入失败保留错误，不删除或覆盖其他证据。
5. 资源上限与淘汰语义明确：达到 8 个活动 journal 后拒绝新发布。
6. test-only/private 证据不得写成 production helper、Host recovery 或 save 已完成。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_control
cargo test -p assistant-platform-windows --lib
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo run -p xtask -- verify-schemas
cargo run -p xtask -- codegen --check
cargo run -p xtask -- check-comments
cargo run -p xtask -- check-ledger
cargo run -p xtask -- hygiene
cargo run -p xtask -- memory-counts
cargo run -p xtask -- adr-index
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
cargo run -p xtask -- refscan
cargo deny check
git diff --check
```

## DoD

- [ ] 七个合法 kind、禁止 operation、精确字段集合与 256 KiB 边界均有测试。
- [ ] start-session 受信 identity 绑定完整，后续 schema/task/session/helper 漂移均拒绝。
- [ ] 状态机失败不推进相位、不消费 request id；成功请求写入对应 phase journal。
- [ ] journal 使用 create-new、fsync、唯一文件名，并锁定每 session 8 文件硬上限。
- [ ] 不启动 Excel/COM/GUI；public API、protocol schema、依赖和 production surface 零变化。
- [ ] PR/CI/merge/main CI 证据完成。

<!-- ══ 分界线：以上是卡片正文，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上任何正文行 = 漂移触发器 ⑤；
     状态行仅按 ADR-0083 与产生该状态的提交同批更新。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-424 Excel T2.2 helper control envelope + phase journal
【目标】补齐封闭控制消息、start-session 受信身份绑定与有界真实 journal 文件语义
【write scope】仅本卡、Windows helper control/私有测试、lib/README、Stage 2、PLAN、README、LEDGER、round 1
【铁律】输入先校验；无静默失败；完整 identity；资源硬有界；production surface 不扩
【禁止】不启动 Excel/COM/GUI；不接 production control loop；不改公共 API/schema/依赖
【验收】专项 + platform lib + workspace/doctest + fmt/clippy + 全 xtask 门禁 + deny + diff check
【依赖】ADR-0113 Accepted；TASK-422/423 Done
【疑问】无；Host launch/recovery 保持后续卡
```

### 2. 实际改动文件

- 新增 `#[cfg(all(test, windows))]` 私有 `excel_save_helper_control`，定义 schema v1
  exact-field control envelope、七个封闭 message kind、256 KiB payload 与 helper identity
  边界。
- start-session 将 message 内 helper identity 与受信 IPC peer identity 比对；后续
  schema/task/session/helper identity 漂移均拒绝，失败不推进状态或消费 request id。
- 新增私有 phase journal：`starting/open/writing/saved/closing/terminal` 在状态提交前
  以唯一 create-new 文件、write + fsync 发布；每 session 最多 8 个活动 journal。
- 将 control core、journal、tests 拆为 473 / 162 / 333 行，均低于 600 行软阈值。
- Windows crate README 记录该切片仍为 test-only；未修改 binary、公共 API、protocol
  schema、依赖或 production Tool surface。

### 3. 验收输出摘要

- `cargo test -p assistant-platform-windows excel_save_helper_control`：
  PASSED，6 passed / 0 failed。
- `cargo test -p assistant-platform-windows --lib`：
  PASSED，212 passed / 0 failed / 8 ignored。
- `cargo test --workspace`：PASSED，workspace tests 与 doctests 全绿。
- `cargo llvm-cov --workspace --fail-under-lines 75`：PASSED，workspace line 77.88%。
- `cargo run -p xtask -- verify-schemas` / `codegen --check` /
  `check-migrations` / `replay --suite core`：PASSED。
- `cargo test -p assistant-core arch::`：PASSED。
- `cargo deny check`：PASSED，advisories / bans / licenses / sources 全绿。
- `cargo fmt --all --check`：PASSED。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings`：PASSED。
- `cargo clippy --all-targets -- -D warnings`：PASSED。
- `cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows
  --all-targets -- -D warnings`：PASSED。
- `cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows
  --all-targets -- -D warnings`：PASSED。
- 上述 clippy 仅保留仓库既有 `clippy::assert_is_empty` unknown-lint warning。
- `xtask check-comments / hygiene / docscan / card-check / check-ledger / refscan /
  memory-counts / adr-index`：均为 0 error、verdict PASSED。
- `pnpm lint` / `pnpm typecheck` / `pnpm test`（`apps/desktop-ui`）：PASSED，
  Node 90 passed、Vitest 5 passed。
- PR #907 checks 11/11 success；merge `5c465a39c07ebc782a39037011df825f107a7557`；
  post-merge main CI `46392690152` success。

### 4. DoD 逐条核对

- [x] 七个合法 kind、禁止 operation、精确字段集合与 256 KiB 边界均有测试。
- [x] start-session 受信 identity 绑定完整，后续 schema/task/session/helper 漂移均拒绝。
- [x] 状态机失败不推进相位、不消费 request id；成功请求写入对应 phase journal。
- [x] journal 使用 create-new、fsync、唯一文件名，并锁定每 session 8 文件硬上限。
- [x] 不启动 Excel/COM/GUI；public API、protocol schema、依赖和 production surface 零变化。
- [x] PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 单卡 staged diff 为 12 files / 1248 insertions。用户本轮明确要求补齐 control
  envelope、start-session identity、phase/journal writes 这一连续私有切片，因此保留
  单一卡交付；代码按 473 / 162 / 333 行拆分且无公共 surface。Host integration 仍未
  纳入，不把该 overage 解释为完整 production 实现。

### 6. 更合理做法

- 无。保持私有 envelope/journal 与 production control loop 分离，避免在协议、依赖或
  Tool surface 尚未批准时把测试证据提升为生产能力。

### 7. 遗留问题

- 后续卡仍需接入 production control loop、Host launch/recovery supervisor 与真实
  Host/helper crash acceptance；本卡不把这些 test-only 结果冒充 production。

### 8. 新增长期记忆

无。

### 9. 给审阅者的关注点

- 核对所有 control 输入先校验，消息内 helper identity 不会替代受信 IPC identity。
- 核对 journal 先成功发布再提交状态，且 create-new/上限失败时状态与 request id 不推进。
- 核对公共 API、schema、依赖、production binary 行为与 Excel/COM surface 零扩大。
