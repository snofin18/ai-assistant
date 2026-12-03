# TASK-432 pin-project-lite yanked remediation

- 状态：**Done**
- 阶段：Stage 2 / dependency security remediation

---

## write scope

- `Cargo.lock`
- `tasks/TASK-432-pin-project-lite-yanked-remediation.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

将传递依赖 `pin-project-lite` 从已 yanked 的 `0.2.17` 最小升级到
`0.2.19`，解除 `cargo deny` 的 `error[yanked]`，使 TASK-431 PR #956 可以重新
过门禁。

## In scope

- `cargo update -p pin-project-lite --precise 0.2.19`
- 核对 `Cargo.lock` 只发生该包 version/checksum 变化
- 验证 `pin-project-lite` 的现有传递依赖链保持稳定
- 验证 `cargo deny check` advisories / bans / licenses / sources 全部通过
- 同步任务卡、Stage 2、PLAN、README 与 LEDGER

## Out of scope

- 不修改任何 `Cargo.toml`
- 不新增依赖、不放宽 `cargo deny`、不添加 advisory waiver
- 不修改产品代码、测试断言、Tool/DB/UI IPC schema、ErrorCode 或平台 trait
- 不修改 TASK-431 的 ADR/spec/契约内容
- 不混入 PR #956 的卡状态或 Proposed ADR 变更

## 必须遵守

1. 只允许锁文件版本修复；若 `--precise 0.2.19` 改动其他包，停止并记录 DRIFT。
2. 禁止 `cargo update` 全量刷新，禁止删除或重建 `Cargo.lock`。
3. `cargo deny` 失败时必须查真实 advisory，不得用 ignore、allow 或降低门禁绕过。
4. 所有命令显式使用 PowerShell。
5. 合并门禁为 base=main、checks>=11、pending=0、failed=0、
   `MERGEABLE`、`CLEAN`，且 post-merge main CI 成功。

## 验收

```powershell
cargo update -p pin-project-lite --precise 0.2.19
cargo tree --target all -i pin-project-lite
cargo deny check
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
cargo test -p assistant-core arch::
cargo run -p xtask -- verify-schemas
cargo run -p xtask -- codegen --check
cargo run -p xtask -- hygiene
cargo run -p xtask -- memory-counts
cargo run -p xtask -- adr-index
cargo run -p xtask -- refscan
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
cargo run -p xtask -- check-ledger
cargo run -p xtask -- check-comments
cargo run -p xtask -- replay --suite core
git diff --check
```

预期：`pin-project-lite v0.2.19`；`Cargo.lock` 仅该包 version/checksum 变化；
`cargo deny` 四类检查全绿；其他门禁保持通过。

## DoD

- [ ] `pin-project-lite` 锁版本为 `0.2.19`，传递依赖链未意外改变。
- [ ] `Cargo.lock` 之外没有依赖声明变化，未放宽 deny。
- [ ] `cargo deny check` 全绿，yanked 错误消失。
- [ ] fmt、clippy、workspace tests、arch、schema/codegen、文档门禁和 replay 全绿。
- [ ] PR 合并并记录 merge / checks / post-merge main CI。

## 依赖

- TASK-431 PR #956 当前被 `pin-project-lite 0.2.17` yanked 阻塞。
- crates.io 最新可下载版本为 `0.2.19`。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-432 pin-project-lite yanked remediation
【目标】仅更新 Cargo.lock 到 pin-project-lite 0.2.19，解除 cargo deny yanked 失败
【write scope】Cargo.lock、本卡、plans/stage-2-excel.md、PLAN.md、README.md、LEDGER.md
【铁律】依赖变更最小化；不放宽门禁；不改 Cargo.toml；无静默失败
【禁止】不全量刷新 lockfile；不改产品代码/schema/API/ErrorCode；不混入 TASK-431 契约内容
【验收】cargo tree/deny + fmt/clippy/workspace/arch/schema/codegen/文档门禁/replay
【依赖】TASK-431 PR #956 open；0.2.19 已由 cargo info 确认可下载
【疑问】无
```

### 2. 实际修改

- `Cargo.lock`：`pin-project-lite` `0.2.17 -> 0.2.19`，仅 version 与 checksum
  两行变化；其余 58 个依赖保持 unchanged。
- 本卡、Stage 2、PLAN、README、LEDGER：记录 yanked blocker、修复结果与后续
  TASK-431 PR 重跑动作。
- 未改任何 `Cargo.toml`、产品代码、测试断言、schema/API/ErrorCode、TASK-431
  契约或 production surface。

### 3. 验收记录

- 基线：`cargo deny check` exit 1，`error[yanked] pin-project-lite 0.2.17`。
- `cargo update -p pin-project-lite --precise 0.2.19`：PASSED；
  `Updating pin-project-lite v0.2.17 -> v0.2.19`，58 unchanged dependencies。
- `git diff -- Cargo.lock`：仅 version/checksum 两行。
- `cargo tree --target all -i pin-project-lite`：`v0.2.19`；现有
  `zbus` / `futures-util` / `tokio` / `rmcp` 传递链保持。
- `cargo deny check`：PASSED，advisories / bans / licenses / sources all ok。
- `cargo fmt --all --check`、`cargo clippy --all-targets -- -D warnings`：PASSED；
  仅既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo test --workspace`：PASSED，workspace tests + doctests 全绿。
- `cargo test -p assistant-core arch::`：PASSED，arch 5 + 5 cases。
- `verify-schemas`、`codegen --check`、`hygiene`、`memory-counts`、`adr-index`、
  `refscan`、`docscan`、`card-check`、`check-ledger`、`check-comments`：
  全部 PASSED。
- `cargo run -p xtask -- replay --suite core`：PASSED，2 steps / 5 changes /
  0 mismatch。
- `git diff --check`：PASSED。
- 独立 review 复核 `Cargo.lock`、`cargo tree --locked`、`cargo deny` 与 write
  scope：**no P0-P2**。

### 4. DoD 核对

- [x] `pin-project-lite` 锁版本为 `0.2.19`，传递依赖链未意外改变。
- [x] `Cargo.lock` 之外没有依赖声明变化，未放宽 deny。
- [x] `cargo deny check` 全绿，yanked 错误消失。
- [x] fmt、clippy、workspace tests、arch、schema/codegen、文档门禁和 replay 全绿。
- [x] PR 合并并记录 merge / checks / post-merge main CI。

### 5. 偏差

- 首次直接向 `LEDGER.md` 追加 CJK 行时，PowerShell 命令文本编码把该行写成乱码；
  已在下一次 guard 持锁状态用机械方式删除错误尾行，并从 UTF-8 临时文件重新追加，
  `git diff --check` 通过。无产品文件或历史 LEDGER 行被改写。
- 首版 Stage 2 行在 main 分支引用了尚未合并的 TASK-431，导致
  `card-check/number-missing-file`。已改为只引用 blocked docs PR #956，避免
  TASK-432 分支依赖未合并卡号；产品代码与 lockfile 不变。
- 独立 review 对当前未提交工作区结论 no P0-P2；lockfile 未出现额外变化。

### 6. 新增长期记忆

- 无新增长期条目；版本修复与传递链证据记录在本卡和 LEDGER。

### 7. 遗留问题与下一步

- TASK-432 合并并确认 post-merge main CI 成功后，重跑 TASK-431 PR #956；
  TASK-431 仍需 ADR-0116 人工批准。

### 8. 外部证据

- implementation PR #957：checks 11/11 success；Windows
  `excel_save_helper_binary` 前两次命中既有 identity-capture flake，第三次重跑
  成功；最终 0 failed / 0 pending。
- merge：`78be653e009c28f8719624fe7e5dda3dabb529fb`。
- post-merge main CI `47018724257` success。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- 核对 `Cargo.lock` 是否只有 `pin-project-lite` version/checksum 两行变化。
- 核对 `cargo deny` 未新增 ignore/waiver，传递链没有意外改变。
- 核对本卡没有修改 TASK-431 的 ADR/spec/contract 内容。
