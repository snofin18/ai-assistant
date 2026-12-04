# TASK-435 Excel helper clean-control journal cleanup

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / test-only supervisor recovery

---

## write scope

- `tasks/TASK-435-excel-helper-clean-journal-cleanup.md`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery_tests.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

在 test-only supervisor recovery 中实现 ADR-0116 的 post-exit early-journal cleanup：
只有已观察到与当前请求匹配的 `control_closed`、helper 完整身份已退出、journal 仍为
`starting/open` 且 `excel_identity=null` 时，才删除该 task/session/helper 的早期
journal；任何身份漂移、阶段推进、额外文件或删除失败都必须 fail-closed。

## In scope

- 为 recovery journal 保留受验证的源文件路径，不改变现有 journal JSON schema。
- 新增 test-only cleanup observation，显式携带 `control_closed` 已收到与 helper 进程状态。
- 将 journal 与当前 task/session/request/helper identity/pipe nonce 做完整匹配。
- 仅允许 `starting` / `open` + `excel_identity=null` 的 early journal 进入清理集合。
- 只删除 recovery root 直接包含、已解析且全部满足条件的固定数量 journal 文件。
- 删除后逐文件确认不存在；部分失败返回 `Fatal`，列出已删除与剩余文件，不声称成功。
- 覆盖 eligible cleanup、clean response 缺失、helper 仍存活/身份漂移、foreign journal、
  非 early phase、非 null Excel identity、删除部分失败与数量边界。
- 同步 platform README、Stage 2、PLAN、README、LEDGER。

## Out of scope

- 不实现 crash-before-clean-shutdown 的真实进程负测；该测试留给下一张卡。
- 不把 test-only supervisor/recovery 接入 production Host、ToolBus、`tools.json` 或 assembly。
- 不启动 Excel、COM 或工作簿，不实现 save/rollback/terminal。
- 不删除 journal root 目录，不递归删除，不新增 journal schema 字段。
- 不修改公共 API、protocol schema、ErrorCode、依赖或 rollback。

## 必须遵守

1. `control_closed`、helper missing、phase、Excel identity 与全部身份字段必须同时满足。
2. 活 helper、身份不匹配、访问失败、deadline 过期或 malformed journal 一律 `Incident` 语义。
3. 清理范围只能是当前 task/session/request/helper identity 对应的直接子文件。
4. 任何部分删除后失败都必须保留可审计的剩余文件列表，不得返回 clean success。
5. 删除必须逐文件执行并有固定数量上限；禁止目录递归删除。
6. 本卡仅实现 test-only 行为，不改变生产路径或安全边界。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_supervisor_recovery
cargo test -p assistant-platform-windows
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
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

预期：符合条件的 early journal 全部被逐文件删除并验证不存在；任一条件不满足或删除
部分失败时返回失败且保留剩余文件证据；Excel/COM、production Tool surface 与公共
契约零改动。

## DoD

- [ ] clean-control cleanup observation 与 eligible 判据显式实现。
- [ ] 所有身份、phase、null Excel identity 与数量边界均有正负测试。
- [ ] 成功路径逐文件删除并确认不存在。
- [ ] 部分删除失败返回 `Fatal`，保留并报告剩余文件。
- [ ] crash-before-clean-shutdown 负测仍明确留给下一张卡。
- [ ] 公共 API/schema/ErrorCode、依赖、Excel/COM/Tool surface 零改动。
- [ ] 全部验收命令、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0116 Accepted。
- TASK-431、TASK-433、TASK-434 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-435 Excel helper clean-control journal cleanup
【目标】clean control_closed + helper exited 后安全删除 matching starting/open journals
【write scope】仅：本卡、supervisor recovery 与其测试、platform README、Stage 2、
  PLAN、README、LEDGER
【铁律】不可信 journal 先校验；身份完整匹配；无静默失败；删除有界；热点文件先取锁
【禁止】不做 crash-before-clean-shutdown 负测；不接 production Host/ToolBus/tools.json；
  不启动 Excel/COM；不递归删除；不改公共 API/schema/ErrorCode/依赖/rollback
【验收】cleanup 专项、platform windows、workspace、fmt/clippy、ADR/memory/comment/
  hygiene/doc/card/ledger/deny、diff check
【依赖】ADR-0116 Accepted；TASK-431/433/434 Done
【疑问】无
```

### 2. 实际修改

- recovery loader 现在保留每个已解析 journal 的验证源路径。
- 新增 clean-control cleanup expectation/observation 与逐文件删除执行器。
- 只允许恰好一个 `starting` 和一个 `open` journal，且 request/task/session/helper/pipe
  identity 全部匹配、`excel_identity=null`。
- 缺少匹配 `control_closed`、helper 未完全退出、foreign identity、阶段推进或 early
  Excel identity 时 fail-closed，文件保持原样。
- 删除逐文件执行并在结束后重新检查路径不存在；部分删除返回 `Fatal`，消息同时报告
  已删除与剩余文件。
- 更新 platform README 与 Stage 2 批次行；crash-before-clean-shutdown 负测仍留给后续卡。

### 3. 验收记录

- `cargo test -p assistant-platform-windows clean_control_cleanup`：5/5 passed。
- `cargo test -p assistant-platform-windows`：216 passed / 8 ignored；binary 12/12；
  supervisor binary 17/17；doctest 1/1。
- `cargo test --workspace`：PASSED。
- `cargo fmt --all --check`：PASSED。
- `cargo clippy --all-targets -- -D warnings`：PASSED，仅既存 unknown-lint warning。
- `adr-index`、`memory-counts`、`check-comments`、`hygiene`、`check-ledger`、`docscan`、
  `card-check`：PASSED。
- `cargo deny check`：PASSED，advisories / bans / licenses / sources 均 ok。
- `git diff --check`：PASSED。

### 4. DoD 核对

- [x] clean-control cleanup observation 与 eligible 判据显式实现。
- [x] 身份、phase、null Excel identity、foreign journal 与数量边界均有正负测试。
- [x] 成功路径逐文件删除并确认不存在。
- [x] 部分删除失败返回 `Fatal`，保留并报告剩余文件。
- [x] crash-before-clean-shutdown 负测仍明确留给下一张卡。
- [x] 公共 API/schema/ErrorCode、依赖、Excel/COM/Tool surface 零改动。
- [x] 全部验收命令、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- `excel_save_helper_supervisor_recovery.rs` 增至 717 行，超过 600 行建议上限但低于
  900 行硬上限；新增逻辑与现有 recovery parser 紧耦合，本卡不拆分模块。
- 本轮 rollout audit（活动快照）确认 shell 选择偏差为 **bash=22 / cmd=0 / missing=0**；
  audit 后不再提交 bash 选择，且所有误填均被 PreToolUse 重写。

### 6. 新增长期记忆

- 无。

### 7. 遗留问题与下一步

- crash-before-clean-shutdown 真实进程负测：验证 early journal 保留且 recovery 在完整
  Excel identity 匹配时才终止 Excel。
- 仍不接 production Host/recovery、ToolBus、`tools.json`、rollback 或 assembly。

### 8. 外部证据

- implementation PR：#974，checks 22（21 success + 1 skipped），merge
  `e61f62fb9bdd91e87af760fe4f3db28276a1eb0e`。
- post-merge main CI：`47255590283` success。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- exact-two-journal 规则是否覆盖真实 `start_session` 产生的 starting/open 两文件。
- clean response、helper missing 与 identity matching 是否都在删除前完成。
- partial deletion 是否始终返回 `Fatal` 且能定位已删除与剩余文件。
