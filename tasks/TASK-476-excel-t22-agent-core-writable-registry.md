# TASK-476 Excel T2.2 agent-core writable registry and handlers

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / agent-core private writable workflow
- 依赖：ADR-0121 Accepted；TASK-472 / TASK-473 / TASK-474 / TASK-475 Done
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-476-excel-t22-agent-core-writable-registry.md`
- `apps/agent-core/src/lib.rs`
- `apps/agent-core/src/excel_t22.rs`
- `apps/agent-core/src/excel_t22_model.rs`
- `apps/agent-core/src/excel_t22_files.rs`
- `apps/agent-core/src/excel_t22_receipt.rs`
- `apps/agent-core/src/excel_t22_registry.rs`
- `apps/agent-core/src/excel_t22_anchor.rs`
- `apps/agent-core/src/excel_t22_handlers.rs`
- `apps/agent-core/src/excel_t22_task_end.rs`
- `apps/agent-core/src/excel_t22_tests.rs`
- `apps/agent-core/src/excel_t22_input_tests.rs`
- `apps/agent-core/src/excel_t22_task_end_tests.rs`
- `apps/agent-core/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 ADR-0121 D2/D3/D4/D7 在 `assistant-agent-core` 落地
production-private、可显式注入 helper client 的 T2.2 writable registry、
两个纯 handler、Runtime L1 anchor 绑定和两阶段 task-end 收口；仍不填写
`tools.json`、不注册 ToolBus、不改 production assembly。

## In scope

- 在 `assistant-agent-core` 新增私有 doc-hidden `excel_t22` 模块，定义窄 helper
  port（显式注入），不直接调用 shell、PowerShell、COM、`windows` 或任意进程 API。
- 实现 Host 单 active writable session 的有界内存 registry：
  opaque CSPRNG token source 注入、32..=128 bytes token、15 分钟 TTL 且不超过
  task 期限、绑定 `(tool_bus_session_id, task_id, helper_identity,
  excel_identity, workbook_path)`，phase `Writing/Saved/Closing/Incident`，
  task-end 立即失效 token，poison/重复 token/容量/跨 task/跨 ToolBus 一律
  typed fail-closed。
- 实现 `excel.workbook.open_writable` handler：exact input 仅
  `workbook_path`；canonical 本地绝对 `.xlsx`、1..=33554432 bytes、拒绝相对/
  UNC/URL/reparse escape；经显式 helper port `start_session -> open_writable`
  创建 helper-owned Excel；Host 计算 open 前后文件 SHA-256 并要求相等；
  校验 helper/Excel 完整 identity；成功输出固定 projection，identity 只留在
  Host 私有 registry，失败清理 helper。
- 实现 `excel.range.write_and_save` handler：exact input 仅
  `session_id` / `range` / `scalar`；解析 ADR-0120 的 A1 与 scoped
  named-range union、blank/boolean/finite-number/non-formula bounded text；
  4096 cells / 256 KiB 边界；调用 helper 前要求恰一个未消费且
  task/ToolBus/workbook/digest 匹配的 Runtime L1 anchor；校验 helper receipt
  request/path/range/scalar/readback/digest/shadow equality 与当前 post digest；
  输出固定模型投影且绝不包含 `shadow_id`、shadow path、helper/Excel identity
  或 PID；receipt pre digest 与 anchor 不一致时立即调用 helper rollback 并保留
  证据。
- 实现 bounded `ExcelT22AnchorStore`：保存现有 `assistant_undo::Anchor` 与
  pre/post file digest，至多 64 active anchors；只有 task-end 的 recovery
  clean 结果才允许释放 anchor，任何失败保留 anchor/incident。
- 实现两阶段 task-end 收口：`begin_task_end` 关闭 gate、立即失效 token，
  按 `Committed / Rollback / CancelUnsaved` 与 session 状态执行
  `finalize_saved` / `rollback` / `close` / `terminate`，在合适路径调用
  `shutdown`；调用方完成异步 recovery sweep 后由 `finish_task_end` 接收结果，
  仅 helper disposition 与 recovery 均 clean 时释放 anchor 并重新开放 gate；
  非 clean 保持 Blocked 与全部证据。未完成收口直接 Drop ticket 也保持
  fail-closed。
- 定向测试覆盖：open 成功/非法路径/重复 open/post-open drift；
  write 成功/anchor 缺失/重复/digest drift/receipt mismatch rollback/输入
  公式前缀与边界/token TTL/跨 task/跨 ToolBus/不支持 phase；
  task-end committed/rollback/cancel/未保存但 save_attempted/recovery non-clean；
  helper/registry/anchor 失败路径。
- 更新 agent-core README、Stage 2、PLAN、README、LEDGER。

## Out of scope

- 不填写 `adapters/com.microsoft.excel/tools/tools.json` 或
  `rollback/recipes.json`，不注册 ToolBus，不改 production assembly、生产
  CLI、`ProductionHost` 或启动真实 Excel/COM/GUI。
- 不实现 Windows concrete helper adapter 到窄 port 的映射，不修改
  `crates/platform/windows` 的 `ExcelSaveHelperClient` /
  `WindowsRecoveryProvider`，不修改 `assistant-platform-api` trait。
- 不新增依赖、crate、protocol schema、Tool schema、ErrorCode、公共 trait、
  `#[allow]` 或 `unsafe`；不改 `Cargo.toml` / `Cargo.lock`。
- 不实现真实文件 shadow restore 或 auto-rollback；Runtime L1 anchor 的物理
  capture/restore 继续由既有 Runtime rollback executor 与后续 wired-runtime
  卡负责；本卡只绑定/校验/保留/释放 anchor 元数据与 digest。

## 必须遵守

1. ADR-0121 D2/D3/D4/D7 与 Accepted spec 是唯一契约；任何不确定性 fail-closed。
2. 模型输入、helper response、receipt、文件 digest 均为不可信输入，独立复核后才发布成功。
3. Host 私有 identity、`shadow_id`、helper PID 与内部 receipt 永不进入模型输出或日志。
4. 每次 `exec_command` 显式 PowerShell；热点文档写前 guard acquire，写完立即 release。
5. 实现后必须由独立 reviewer 复核 P0-P2 再进入 Done evidence 回填。

## 验收命令

```powershell
cargo fmt --all --check
cargo test -p assistant-agent-core excel_t22
cargo test -p assistant-agent-core --lib
cargo test -p assistant-agent-core --no-run
cargo clippy -p assistant-agent-core --all-targets -- -D warnings
cargo test -p assistant-core arch::
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-comments
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- refscan
cargo run -p xtask -- check-ledger
git diff --check
```

预期：所有定向与 crate 测试通过，跨 task/ToolBus/token/TTL/anchor/receipt/
task-end 负向路径返回既有 typed `ErrorCode`，production surface 与
`tools.json`/ToolBus/assembly 保持不动。

## DoD

- [x] 私有 doc-hidden helper port 与 session registry 完成；单 active、TTL、
      token 校验、跨 task/ToolBus 隔离与 task-end token 失效有测试。
- [x] `open_writable` 完成 exact input/path/file digest/identity 校验、私有
      identity 保留与失败 helper 清理；固定输出 projection 不含私有字段。
- [x] `write_and_save` 完成 exact range/scalar/256 KiB/4096 cells 校验、
      Runtime L1 anchor 唯一绑定与 digest 对齐、receipt 独立校验、模型投影与
      pre-digest mismatch rollback 路径。
- [x] bounded anchor store 只保存元数据/digest，clean recovery 后释放；
      non-clean 保留且 gate 保持 Blocked。
- [x] 两阶段 task-end 完整覆盖 committed/rollback/cancel/save_attempted/
      non-clean recovery 与 fail-closed Drop ticket。
- [x] 定向测试、crate 测试、fmt/clippy/arch/治理门禁与 `git diff --check` 全绿；
      独立 review 首轮 3 P1 + 3 P2 修复后复审 No findings（P0-P3）。
- [x] 阶段文档与 LEDGER 同步；独立 Done evidence PR 回填后翻 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-476 Excel T2.2 agent-core writable registry and handlers
【目标】实现 ADR-0121 私有 writable registry、两个 handler、L1 anchor 绑定与 task-end 收口
【write scope】仅：agent-core excel_t22 私有模块与测试、agent-core README、Stage 2/PLAN/README/LEDGER
【铁律】契约先行；不可信输入复核；无静默失败；私有身份不泄露；clean recovery 前不释放 anchor
【禁止】不注册 ToolBus/tools.json/assembly；不改 platform-windows/platform-api/protocol/依赖；不启动真实 Excel/COM
【验收】fmt、excel_t22 定向测试、agent-core 测试、clippy、arch、治理门禁、diff check
【依赖】ADR-0121 Accepted；TASK-472/473/474/475 Done
【疑问】无
```

### 2. 实际改动文件

全部改动均在本卡 write scope 内：

- `apps/agent-core/src/lib.rs`
- `apps/agent-core/src/excel_t22.rs`
- `apps/agent-core/src/excel_t22_model.rs`
- `apps/agent-core/src/excel_t22_files.rs`
- `apps/agent-core/src/excel_t22_receipt.rs`
- `apps/agent-core/src/excel_t22_registry.rs`
- `apps/agent-core/src/excel_t22_anchor.rs`
- `apps/agent-core/src/excel_t22_handlers.rs`
- `apps/agent-core/src/excel_t22_task_end.rs`
- `apps/agent-core/src/excel_t22_tests.rs`
- `apps/agent-core/src/excel_t22_input_tests.rs`
- `apps/agent-core/src/excel_t22_task_end_tests.rs`
- `apps/agent-core/README.md`
- `tasks/TASK-476-excel-t22-agent-core-writable-registry.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

### 3. 验收输出摘要

- `cargo fmt --all --check` → exit 0。
- `cargo test -p assistant-agent-core --lib excel_t22` → 22 passed，0 failed。
- `cargo test -p assistant-agent-core --lib` → 243 passed，0 failed，1 ignored。
- `cargo test -p assistant-agent-core --no-run` → 全部 unit/integration/bin 测试产物编译成功。
- `cargo clippy -p assistant-agent-core --all-targets -- -D warnings` → exit 0（仅仓库既有 `unknown_lints` 诊断）。
- `cargo test -p assistant-core arch::` → 10 passed，0 failed。
- `hygiene` → 0 errors，341 warnings，PASSED（本卡新增 11 条长度/复杂度 warning，无 error）。
- `check-comments` → 0 errors，80 warnings，PASSED。
- `card-check` → scanned=379，0 errors，810 warnings，PASSED。
- `docscan` → scanned=895，0 errors，183 warnings，PASSED。
- `refscan` → scanned=1579，0 errors，0 warnings，PASSED。
- `check-ledger` → ledger_last_date=2026-12-23，current_stage=阶段 2，0 errors，0 warnings，PASSED。
- `git diff --check` → exit 0。

### 4. DoD 逐条核对

- 私有 helper port / registry：完成；fake helper 覆盖单 active、TTL、token、跨 task/ToolBus 与 task-end token 失效。
- `open_writable`：完成 exact input、路径/大小/SHA-256、identity 不泄露、post-open drift 清理。
- `write_and_save`：完成 exact selector/scalar/256 KiB/4096-cell 校验、唯一 L1 anchor/digest 对齐、receipt 投影校验、pre-digest mismatch rollback。
- bounded anchor store：完成；clean recovery 后才释放，non-clean/recovery 失败保留 anchor 并 Blocked。
- 两阶段 task-end：完成 committed/rollback/cancel/save_attempted/non-clean/cleanup failure/drop ticket 路径。
- 本地门禁：完成；独立 review 首轮 3 P1 + 3 P2 全部修复，复审 No findings
  （P0-P3）；Done evidence 见 §10。

### 5. 偏差

无。新增 doc-hidden `assistant-agent-core::excel_t22` 是 ADR-0121 D9 第 3 步与
TASK-476 卡面明确授权的 production-private 边界；未修改公共 trait、protocol/schema、
ErrorCode、依赖、`Cargo.toml`/`Cargo.lock`、platform-windows 或 production assembly。

独立 review 发现 3 个 P1 + 3 个 P2，已全部修复并新增回归测试：TaskEndTicket
字段/构造器收回 crate 私有；Windows 增加 `FILE_ATTRIBUTE_REPARSE_POINT` 与祖先链
拒绝；finalize/rollback 成功后的 digest 失败仍强制 shutdown/reap；rollback 前增加
Host 侧 post-digest 冲突门；issued-token 历史改为有界且重复即 fail-closed，并在
helper spawn 前检查；已带 post fingerprint 的 Anchor 在 capture/precheck 阶段拒绝。

### 6. 更合理做法

保持窄 helper port 与显式 clock/token source 注入，避免 agent-core 直接依赖
Windows 进程/COM；concrete `ExcelSaveHelperClient` adapter 留在后续 composition-root
接线卡，可独立测试并保持 production surface 继续关闭。

### 7. 遗留问题

- Windows concrete `ExcelSaveHelperClient` → `ExcelT22HelperPort` adapter 尚未接线。
- binary composition root 显式构造/注入、当前 wired runtime 真实验收、T2.1 production elevation 与 T2.2 `tools.json`/ToolBus/assembly 仍未开放。
- 独立 review 已完成；Done evidence 记录见 §10。

### 8. 新增长期记忆

无新增长期记忆条目。

### 9. 给审阅者的关注点

1. 私有 identity、shadow id/path 与内部 receipt 是否可能通过任何输出/错误路径泄露。
2. `write_and_save` 的单 anchor 绑定、receipt pre/post digest、shadow equality、rollback 路径是否全部 fail-closed。
3. 两阶段 task-end 的 gate 关闭、token 失效、helper disposition 与 recovery clean 释放顺序，以及 drop ticket/non-clean 保留语义。

### 10. Done evidence（2026-12-23）

- 实现 PR：[#1181](https://github.com/snofin18/ai-assistant/pull/1181)，head
  `c7a466e365bb7ad7eab5ee633c4a96110ca83ce3`；push run `51268032190` 与
  pull_request run `51268036882` 共 22 个上下文完成（21 success + 1 skipped，
  0 failed）。
- 独立 review：首轮发现 3 个 P1 + 3 个 P2，全部修复并新增回归测试；复审结论
  No findings（P0-P3）。
- Merge：`989f5b0f4d59e8a88596ca84b0419afdcec12cc1`（`2026-12-23T07:04:07Z`）。
- Post-merge main CI：run `51272070905` attempt 1 success（10 success + 1 skipped，
  0 failed）。
- Done evidence 回填分支：`codex/task-476-done-evidence`，仅同步本卡、
  `apps/agent-core/README.md`、`plans/stage-2-excel.md`、`PLAN.md`、`README.md`
  与 `LEDGER.md`，不改实现、依赖、契约或 production surface。
- 回填树本地门禁：`cargo fmt --all --check`、`cargo test -p assistant-agent-core
  --lib excel_t22`（22 passed）、`cargo test -p assistant-agent-core --lib`
  （243 passed / 1 ignored）、`cargo test -p assistant-agent-core --no-run`、
  `cargo clippy -p assistant-agent-core --all-targets -- -D warnings`（exit 0，仅
  既有 `unknown_lints` 提示）、`cargo test -p assistant-core arch::`（10 passed）、
  `hygiene`（0 errors / 341 warnings）、`check-comments`（0 errors / 80 warnings）、
  `card-check`（379 scanned / 0 errors / 810 warnings）、`docscan`（895 scanned /
  0 errors / 183 warnings）、`refscan`（1579 scanned / 0 errors / 0 warnings）、
  `check-ledger`（0 errors / 0 warnings）与 `git diff --check` 全通过；回填 turn
  所有命令均为显式 PowerShell。
