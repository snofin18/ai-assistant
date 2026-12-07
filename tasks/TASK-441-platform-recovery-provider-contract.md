# TASK-441 platform recovery provider contract

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / platform recovery contract

---

## write scope

- `tasks/TASK-441-platform-recovery-provider-contract.md`
- `crates/platform/api/src/traits/recovery.rs`
- `crates/platform/api/src/traits/mod.rs`
- `crates/platform/api/src/lib.rs`
- `crates/platform/api/tests/recovery_contract.rs`
- `crates/platform/api/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

在 `assistant-platform-api` 增加 ADR-0117 冻结的 `RecoveryProvider` trait、bounded
request/receipt types 与 fake provider 合同测试；本卡不实现 Windows provider 或 Host 接线。

## In scope

- 新增应用中立的 recovery trait 与 `Startup` / `TaskEnd` mode。
- 新增 bounded request、journal receipt、issue、action 与整体 receipt 类型。
- 校验 absolute journal root、request id、timeout、8-family 上限和 receipt 上限。
- 使用纯 Rust test-local fake provider 验证成功、identity mismatch、retention 与 error mapping。
- 同步 platform-api README、Stage 2 与治理记录。

## Out of scope

- 不修改 `assistant-platform-windows`、agent-core、Host assembly、task-end 或 shutdown。
- 不实现 journal parser、process-tree termination、cleanup 或真实 recovery。
- 不新增依赖、ErrorCode、protocol schema 或模型可见 Tool。
- 不接 production `tools.json`、ToolBus、rollback、assembly 或 Excel/COM。

## 必须遵守

1. trait 保持应用中立，并沿现有 RPITIT/Send 模式，不引入 `async-trait`。
2. 类型构造必须 fail-closed，不能靠调用方自行保证 bounds。
3. issue 必须携带既有 `ErrorCode`，保留 phase 与 retained-journal 标记，禁止只返回 `String`。
4. 测试不使用 `unwrap` / `expect` / `panic!` / `#[allow]`。
5. Windows 与 Host 只能依赖 trait，不得在 core 导入平台 crate 或 shell。

## 验收

```powershell
cargo fmt --all --check
cargo test -p assistant-platform-api --test recovery_contract
cargo test -p assistant-platform-api
cargo clippy -p assistant-platform-api --all-targets -- -D warnings
cargo llvm-cov -p assistant-platform-api --tests --fail-under-lines 75
cargo run -p xtask -- check-comments
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-ledger
git diff --check
```

预期：纯 Rust contract tests 覆盖正负边界；workspace crate 行为不变；
platform-api 无平台依赖，Windows provider 与 Host wiring 仍未实现。

## DoD

- [ ] `RecoveryProvider`、request/receipt 与 issue/action 类型进入 platform-api public surface。
- [ ] request/receipt 的 bounds、absolute root、identity/retention 和 ErrorCode 映射有正负测试。
- [ ] test-local fake provider 证明 trait 可被泛型调用且返回结构化 receipt。
- [ ] `assistant-platform-api` fmt/test/clippy/coverage 与 docs/governance 门禁全绿。
- [ ] Windows adapter、Host、ToolBus、`tools.json`、rollback、assembly 与 Excel/COM 零改动。
- [x] PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0117 Accepted。
- TASK-440 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-441 platform recovery provider contract
【目标】新增应用中立 recovery trait、bounded data 与 fake provider 合同测试
【write scope】platform-api recovery 模块/types/tests/README、本卡与治理状态
【铁律】core 不直接调平台 API；无静默失败；边界输入先校验；不得扩大 production surface
【禁止】不改 Windows/Host/assembly/ToolBus/tools.json/rollback/Excel；不加依赖或 ErrorCode
【验收】fmt、recovery contract、platform-api test/clippy/coverage、comments/docs/governance gates
【依赖】ADR-0117 Accepted；TASK-440 Done
【疑问】无
```

### 2. 实际修改

- 新增 `RecoveryProvider` trait、`RecoveryMode`、bounded `RecoveryRequest` /
  `RecoveryReceipt`、journal receipt、issue 与 action 类型。
- constructor 直接校验 absolute journal root、request/task/session id、timeout、
  8-family 上限、duplicate journal、identity/action 与 remaining-file 一致性。
- 新增 6 个纯 Rust contract tests；test-local fake provider 通过 trait 泛型调用。
- platform-api README 与 traits/lib public re-export 同步。

### 3. 验收记录

- `cargo test -p assistant-platform-api --test recovery_contract`：6 passed。
- `cargo test -p assistant-platform-api`：全绿（unit 5、integration 55、doctest 1）。
- `cargo clippy -p assistant-platform-api --all-targets -- -D warnings`：exit 0
  （仅有 workspace 既有 `clippy::assert_is_empty` unknown-lint warning）。
- `cargo llvm-cov -p assistant-platform-api --tests --fail-under-lines 75`：
  line coverage **95.86%**（1330 lines / 55 missed）；`traits/recovery.rs` 100%。
- `cargo clippy --all-targets -- -D warnings`：exit 0。
- `cargo test --workspace`：exit 0（全部 unit/integration/doctest 通过）。
- `cargo test -p assistant-core arch::`：10 passed。
- `cargo deny check`：advisories / bans / licenses / sources ok。
- `verify-schemas`、`codegen --check`、`check-comments`、`card-check`、`docscan`、
  `hygiene`、`refscan`、`adr-index`、`memory-counts`、`check-ledger`、fmt、diff：
  PASSED（仅既有 warning 基线）。

### 4. DoD 核对

- [x] `RecoveryProvider`、request/receipt 与 issue/action 类型进入 platform-api public surface。
- [x] request/receipt 的 bounds、absolute root、identity/retention 和 ErrorCode 映射有正负测试。
- [x] test-local fake provider 证明 trait 可被泛型调用且返回结构化 receipt。
- [x] `assistant-platform-api` fmt/test/clippy/coverage 与 workspace/docs/governance 门禁全绿。
- [x] Windows adapter、Host、ToolBus、`tools.json`、rollback、assembly 与 Excel/COM 零改动。
- [ ] PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 无。

### 6. 新增长期记忆

- 无新增；public contract 已由 ADR-0117 Accepted 与本卡 README/记录承载。

### 7. 遗留问题与下一步

- TASK-442 负责 Windows provider adapter；本卡不实现真实 journal/process 操作。
- TASK-443 负责 Host startup/task-end/shutdown coordinator 与 assembly injection。

### 8. 外部证据

- implementation PR：#991，checks 22（21 success + 1 skipped），merge
  `a0f2c9425106b8eb7d94ff6b5cca269c9900df6a`。
- post-merge main CI：`47767432275` success（10 success + 1 skipped）。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- public type 是否足够表达 ADR-0117，同时没有泄漏 Excel 专用语义。
- constructor 是否完整 fail-closed，避免后续 provider 重做边界校验。
- test-local fake 是否真正经过 trait 泛型调用，而不是绕过 trait 直接测结构体。
