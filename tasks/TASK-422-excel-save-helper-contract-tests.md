# TASK-422 Excel T2.2 save-helper contract model

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper contract test

---

## write scope

- `tasks/TASK-422-excel-save-helper-contract-tests.md`
- `crates/platform/windows/src/excel_save_helper_contract.rs`
- `crates/platform/windows/src/excel_com_runner.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

在不启动 helper 进程、不创建 NamedPipe、不接触 COM 的前提下，用 test-only
封闭契约模型验证 ADR-0113 的消息边界、相位状态机、请求去重和有界身份恢复判定。

## In scope

- 新增 `#[cfg(test)]` 私有模块，定义七个封闭消息 kind：`start_session`、
  `open_writable`、`execute_scalar_save`、`rollback`、`heartbeat`、`close`、`shutdown`。
- 拒绝 `run`、`exec`、`shell`、`powershell`、`macro`、`vba`、`raw_dispatch`、
  `invoke_member` 及未知 operation。
- 固定 `starting -> open -> writing -> saved -> closing -> terminal` 转换，并拒绝跳步、
  重复 request id、terminal 后新请求、空 task/session 和超限 payload。
- 验证 helper/Excel 必须同时具备 PID、creation FILETIME、executable path；helper 额外
  验证 pipe nonce。
- 为 Host/helper crash 恢复提供纯函数决策：helper 存活时请求 graceful convergence；
  helper 已退出且 Excel identity 仍匹配时才允许回收；身份不匹配交人工。
- 同步 Windows crate README、Stage 2、PLAN、README 与 LEDGER。

## Out of scope

- 不实现 helper process、子进程启动/终止、NamedPipe、认证 transport、COM save、
  rollback、assembly 或 `tools.json`/ToolBus registration。
- 不修改 `assistant-platform-api`、protocol schema、ErrorCode、公共 API 或依赖。
- 不启动真实 Excel/COM/GUI，不读写工作簿。
- 不把 test-only contract model 宣称为 production helper 已实现。

## 必须遵守

1. 模块必须只在 `#[cfg(test)]` 编译，不增加 production surface。
2. 消息 kind 是封闭枚举；未知或通用执行类 operation 必须显式失败。
3. request id、payload、task/session、identity 和 pipe nonce 全部有界。
4. 状态机失败不得部分推进，也不得消费失败请求的 request id。
5. 身份不完整或恢复观察不完整时不得终止 Excel，必须交给人工并保留证据语义。
6. 不新增依赖、`#[allow]`、`unsafe`，不改测试断言规避缺陷。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_contract
cargo test -p assistant-platform-windows --lib
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo run -p xtask -- check-ledger
cargo run -p xtask -- hygiene
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
git diff --check
```

## DoD

- [ ] 七个合法 kind 与禁止 operation 负向测试通过。
- [ ] 六相位状态机、跳步拒绝、重复 request id 与 terminal 拒绝通过。
- [ ] payload/request/task/session/identity/pipe nonce 边界测试通过。
- [ ] Host/helper crash recovery 在身份匹配与不匹配时均 fail-closed。
- [ ] 仅改 test-only 代码与治理文档；production Excel surface 仍为空。
- [x] PR/CI/merge/main CI 证据完成。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-422 Excel T2.2 save-helper contract model
【目标】test-only 验证 ADR-0113 的封闭消息、相位、identity 与恢复判定
【write scope】仅本卡、excel_save_helper_contract.rs、excel_com_runner.rs、Windows README、Stage 2、PLAN、README、LEDGER
【铁律】无静默失败；身份完整才可恢复；test-only；不扩 production surface
【禁止】不实现 helper/IPC/COM/ToolBus/tools.json/rollback/assembly；不启动真实 Excel/GUI
【验收】专项测试 + platform lib + fmt/clippy + check-ledger/hygiene/docscan/card-check + diff check
【依赖】ADR-0113 Accepted；TASK-411/412/415/418/419/421；TASK-422 本卡
【疑问】无；frozen contract 已 Accepted
```

### 2. 实际修改

- 新增 `crates/platform/windows/src/excel_com_runner.rs` 的 `#[cfg(test)]` 私有
  `excel_save_helper_contract` 模块入口；未增加 production surface。
- 新增 test-only contract model：七个封闭消息 kind、禁止 operation 拒绝、请求
  schema/request/TTL/task/session/payload 边界、start-session 绑定的 helper identity、
  六相位状态机、request id 去重窗口、helper/Excel identity、journal deadline 与恢复
  决策。
- 测试保持在同文件 `#[cfg(test)]` 模块内，使用 5 个表驱动用例覆盖全部关键负向路径；
  文件收敛到 584 行，低于 `hygiene` 的 600 行软上限。
- `crates/platform/windows/README.md` 记录该模型仍不实现 helper/IPC/COM save。

### 3. 验收记录

- `cargo test -p assistant-platform-windows excel_save_helper_contract --lib`：
  PASSED，5 passed / 0 failed / 0 ignored。
- `cargo test -p assistant-platform-windows --lib`：
  PASSED，201 passed / 0 failed / 8 ignored。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings`：
  PASSED；仅保留既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo clippy --all-targets -- -D warnings`：PASSED；保留既有 unknown-lint warning。
- `cargo test --workspace`：PASSED；所有 workspace tests 与 doctests 通过。
- `cargo fmt --all --check`：PASSED。
- `cargo run -p xtask -- check-ledger`：PASSED，0 error。
- `cargo run -p xtask -- hygiene`：PASSED，0 error，262 个既有 warning。
- `cargo run -p xtask -- docscan`：PASSED，0 error，175 个既有 warning。
- `cargo run -p xtask -- card-check`：PASSED，0 error，441 个既有 warning。
- `git diff --check`：PASSED。

### 4. DoD 核对

- [x] 七个合法 kind 与禁止 operation 负向测试通过。
- [x] 六相位状态机、跳步拒绝、重复 request id 与 terminal 拒绝通过。
- [x] payload/request/task/session/identity/pipe nonce 边界测试通过。
- [x] Host/helper crash recovery 在身份匹配与不匹配时均 fail-closed。
- [x] 仅改 test-only 代码与治理文档；production Excel surface 仍为空。
- [ ] PR/CI/merge/main CI 证据完成。

### 5. 偏差

独立 review 首轮发现 2 个 P1（请求未绑定已建立 session identity/schema/TTL；
terminal 与 live liveness 矛盾仍返回 CleanupOnly）和 2 个 P2（journal 缺 deadline；
payload 上限 64 KiB 与 Accepted spec 的 256 KiB 不一致）。已全部修复：

- `start_session` 固定 schema/task/session/helper identity，后续请求必须完全匹配；
- 每个请求校验 schema version、deadline 和 256 KiB payload 上限；当前时间由受信
  `accept(..., now_utc)` 参数传入，不读取不可信消息自带时间；
- journal 增加 created/deadline，过期记录返回 `HumanReview`；
- terminal 阶段只要 helper 或 Excel 仍存活就返回 `HumanReview`，不清理证据；
- 专项测试收敛为 5 个表驱动用例，仍覆盖 7 个合法 kind、禁止 operation、请求与
  identity 边界、六相位状态机、request-id 窗口、journal deadline 和 recovery 分支。

实现中保持测试在 `excel_save_helper_contract.rs` 的 `#[cfg(test)]` 模块内，以
`#[rustfmt::skip]` 保留受控紧凑排版；文件 584 行，没有扩大公共 API、schema、依赖或
production surface。二次 review 又发现并修复 2 个 P2：TTL 曾读取消息自带时间，以及
测试未锁住 schema/task/session 漂移、262144 payload 精确上限和 terminal
Excel-only-live 分支。三次 review 又补上经 `accept` 的过期请求状态不推进断言，并用
字面值 `262_144/262_145` 锁定 payload；最终文件 584 行。

### 6. 新增长期记忆

无。

### 7. 遗留问题与下一步

- 下一张卡才允许实现 helper process、NamedPipe transport、COM writable save 和
  crash recovery supervisor；本卡不把这些 test-only 模型冒充 production。

### 8. 外部证据

- PR #903 checks 22（21 success + 1 skipped），最终独立 review no P0-P2；
  merge `986ce783e00edeb9daab496b7b5127e5c3aaff89`。
- post-merge main CI `46364477471` success；Windows、Ubuntu、macOS、cargo deny 与
  desktop-ui 全部通过。

### 9. 给审阅者的关注点

- 核对本卡完全 test-only，没有产生 helper 或 production Tool surface。
- 核对状态机失败不会部分推进或消费 request id。
- 核对 recovery 只有在完整 identity 匹配时才允许终止 Excel。
