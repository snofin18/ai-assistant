# TASK-443 Host recovery coordinator

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / Host recovery coordinator

---

## write scope

- `tasks/TASK-443-host-recovery-coordinator.md`
- `apps/agent-core/src/recovery.rs`
- `apps/agent-core/src/error.rs`
- `apps/agent-core/src/assembly.rs`
- `apps/agent-core/src/production.rs`
- `apps/agent-core/src/lib.rs`
- `apps/agent-core/tests/assembly_contract.rs`
- `apps/agent-core/tests/production_root.rs`
- `apps/agent-core/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

把 ADR-0117 的 `RecoveryProvider` 接入 Host assembly：startup sweep 先于 ToolBus，
recovery-aware task-end 只有 clean receipt 后才释放 anchor/approval，shutdown 提
交前执行 Host-wide sweep；不开放 production Excel Tool 或 COM save。

## In scope

- 新增 crate-private type-erased provider dependency 与稳定 `RecoveryIncident`。
- `HostAssemblyInput` 显式注入 provider、journal root 与 timeout。
- `HostAssembly::assemble` 在 ToolBus 启动前执行 startup sweep。
- `HostComponents` 保存 startup receipt/依赖，并提供 recovery-aware task-end/shutdown。
- `ProductionHost` 增加 additive recovery-aware assembly/task-end/shutdown API。
- task recovery gate 在 execution/recovery/release 间 fail-closed。
- fake provider 覆盖 request mapping、clean/unclean/error、gates 和调用顺序。

## Out of scope

- 不修改 platform API、Windows provider、protocol/schema、ErrorCode 或依赖。
- 不注册 ToolBus Excel save，不修改 `tools.json`、rollback recipe 或 assembly production Excel。
- 不启动 Excel/COM，不执行真实 Host/helper crash acceptance。
- 不把 fake provider 证据冒充 TASK-444 真实验收。

## 必须遵守

1. core/Host 不导入 `windows`、`std::process::Command` 或 shell。
2. provider 与 absolute journal root 必须显式成对注入；缺失或非法时 fail-closed。
3. startup/task-end/shutdown 只有在 receipt clean 后才允许继续。
4. recovery-enabled Host 上旧 `release_task`/`shutdown` 必须拒绝绕过 recovery。
5. task-end failure 保留 anchor/approval，gate 保持关闭，不允许新 execution。
6. 测试不得使用真实工作簿或放宽既有断言。

## 验收

```powershell
cargo fmt --all --check
cargo test -p assistant-agent-core recovery
cargo test -p assistant-agent-core --test assembly_contract recovery
cargo test -p assistant-agent-core --test production_root production_task_end_recovery
cargo test -p assistant-agent-core
cargo clippy -p assistant-agent-core --all-targets -- -D warnings
cargo test --workspace
cargo test -p assistant-core arch::
cargo deny check
cargo run -p xtask -- verify-schemas
cargo run -p xtask -- codegen --check
cargo run -p xtask -- check-comments
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- refscan
cargo run -p xtask -- hygiene
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- check-ledger
git diff --check
```

预期：Host recovery 编排正负测试通过；旧 production API 保持兼容；
ToolBus、`tools.json`、rollback、assembly Excel、COM 与真实崩溃面零开放。

## DoD

- [ ] Host 可显式注入 provider/root/timeout，startup sweep 先于 ToolBus。
- [ ] task-end 只有 clean receipt 后才释放 anchor/approval，失败保持资源。
- [ ] shutdown 执行 recovery sweep；旧绕过方法 fail-closed。
- [ ] 稳定 incident 保留既有 ErrorCode、stage 与 unclean receipt。
- [ ] recovery gate 覆盖 active execution、recovery、release 的互斥。
- [ ] 专项、agent-core、workspace、deny、docs/governance 门禁全绿。
- [x] PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0117 Accepted。
- TASK-441 Done。
- TASK-442 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-443 Host recovery coordinator
【目标】Host startup/task-end/shutdown 调用 RecoveryProvider，保持资源与 production gate
【write scope】agent-core recovery/error/assembly/production/lib/tests/README、本卡与治理状态
【铁律】core 不碰平台；无静默失败；clean receipt 后释放；active execution 与 recovery 互斥
【禁止】不改 platform API/Windows/protocol/schema/ErrorCode/依赖；不接 Excel Tool/COM/rollback
【验收】专项/agent-core/workspace/clippy/deny/schema/docs/governance gates
【依赖】ADR-0117 Accepted；TASK-441/442 Done
【疑问】无
```

### 2. 实际修改

- 新增 crate-private erased recovery dependency、`RecoveryIncident`、stage 与一次性 gate。
- `HostAssemblyInput` 支持显式 provider/root/timeout；assembly 先 sweep，再开 DB/ToolBus。
- `HostComponents` 暴露 startup receipt，新增 recovery-aware task-end/shutdown。
- `ProductionHost` 增加 additive recovery-aware assembly、task-end 与 shutdown。
- recovery Host 上旧 `release_task`/`shutdown` 拒绝绕过；task execution 由 RAII gate 标记。
- fake provider 补充 request 顺序、clean/unclean/error、gate 与 production task-end 测试。

### 3. 验收记录

- `cargo test -p assistant-agent-core recovery`：4 passed。
- `assembly_contract recovery`：2 passed（relative root fail-closed、startup+shutdown clean sweep）。
- `production_root production_task_end_recovery`：1 passed（startup → task-end → shutdown 顺序、
  clean task-end 后才释放、重复 task-end fail-closed）。
- `cargo test -p assistant-agent-core`：221 passed / 1 ignored（另有 61 binary tests）。
- `cargo test --workspace`：全部 unit/integration/doctest 通过。
- `cargo clippy -p assistant-agent-core --all-targets -- -D warnings`：exit 0；
  仅既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo test -p assistant-core arch::`：10 passed。
- `cargo deny check`：advisories / bans / licenses / sources ok。
- `verify-schemas`、`codegen --check`、`check-comments`、`card-check`、`docscan`、
  `refscan`、`hygiene`、`adr-index`、`memory-counts`、`check-ledger`：PASSED。
- `cargo run -p xtask -- replay --suite core`：2 steps / 5 changes / 0 mismatch。
- `cargo fmt --all --check`、`git diff --check`：PASSED。

### 4. DoD 核对

- [x] Host 可显式注入 provider/root/timeout，startup sweep 先于 ToolBus。
- [x] task-end 只有 clean receipt 后才释放 anchor/approval，失败保持资源。
- [x] shutdown 执行 recovery sweep；旧绕过方法 fail-closed。
- [x] 稳定 incident 保留既有 ErrorCode、stage 与 unclean receipt。
- [x] recovery gate 覆盖 active execution、recovery、release 的互斥。
- [x] 专项、agent-core、workspace、deny、docs/governance 门禁全绿。
- [ ] PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 无。

### 6. 新增长期记忆

- 无新增；Host/provider 边界由 ADR-0117 与本卡记录承载。

### 7. 遗留问题与下一步

- TASK-444 负责真实 Host kill/restart、helper crash、`EXCEL.EXE=0` 人工在场验收。
- production `tools.json`、ToolBus Excel surface、rollback 与 assembly registration 继续关闭。

### 8. 外部证据

- implementation PR：#1000，checks 22（21 success + 1 skipped），merge
  `0ce15f9f91c889c5432a50c9cc46b7653d4be72c`。
- post-merge main CI：`47978874289` success（10 success + 1 skipped）。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- 旧 API 的 fail-closed 是否足以阻止 recovery Host 绕过。
- gate 是否能在 active execution 时拒绝 recovery/release。
- startup/task-end/shutdown 是否始终先 clean receipt、后资源释放。
