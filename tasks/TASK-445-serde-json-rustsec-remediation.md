# TASK-445 serde_json RustSec remediation

- 状态：**Done**
- 阶段：Stage 2 / dependency security remediation

---

## write scope

- `Cargo.lock`
- `tasks/TASK-445-serde-json-rustsec-remediation.md`
- `docs/DEPENDENCIES.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

将传递依赖 `serde_json` 从受 RUSTSEC-2026-0649 / RUSTSEC-2026-0650 影响的
`1.0.151` 最小升级到 `1.0.157`，解除 TASK-442 与 2026-12-07 automation
证据链共同的 `cargo deny` 阻塞。

## In scope

- `cargo update -p serde_json --precise 1.0.157`
- 核对 `Cargo.lock` 仅发生 `serde_json` version/checksum 变化
- 验证既有 `serde_json` 使用方与传递依赖链保持稳定
- 验证 `cargo deny check` advisories / bans / licenses / sources 全部通过
- 更新依赖登记与任务/阶段状态

## Out of scope

- 不修改任何 `Cargo.toml`
- 不新增依赖、不放宽 deny、不添加 advisory waiver
- 不修改产品代码、测试断言、schema、ErrorCode、平台 trait 或 Host
- 不混入 TASK-442 的 recovery adapter 代码或 evidence

## 必须遵守

1. 只允许锁文件版本修复；若 `--precise 1.0.157` 改动其他包，停止并记录 DRIFT。
2. 禁止全量刷新 lockfile，禁止删除或重建 `Cargo.lock`。
3. `cargo deny` 失败时必须查真实 advisory，不得绕过固定门禁。
4. 所有命令显式使用 PowerShell。
5. 合并门禁为 base=main、checks>=11、pending=0、failed=0、
   `MERGEABLE`、`CLEAN`，且 post-merge main CI 成功。

## 验收

```powershell
cargo update -p serde_json --precise 1.0.157
cargo tree -i serde_json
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

## DoD

- [ ] `serde_json` 锁版本为 `1.0.157`，传递依赖链未意外改变。
- [ ] `Cargo.lock` 之外没有依赖声明变化，未放宽 deny。
- [ ] `cargo deny check` 全绿，两条 RustSec advisory 消失。
- [ ] fmt、clippy、workspace tests、arch、schema/codegen、文档门禁和 replay 全绿。
- [x] PR 合并并记录 merge / checks / post-merge main CI。

## 依赖

- TASK-442 PR #993 与 automation blocked PR #994-#997 均被该 advisory 阻塞。
- 人类已明确授权本次最小 `serde_json` remediation。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-445 serde_json RustSec remediation
【目标】仅更新 Cargo.lock 到 serde_json 1.0.157，解除固定 cargo deny 阻塞
【write scope】Cargo.lock、docs/DEPENDENCIES、本卡、Stage 2、PLAN、README、LEDGER
【铁律】依赖变更最小化；不放宽门禁；不改 Cargo.toml；无静默失败
【禁止】不全量刷新 lockfile；不改产品代码/schema/API/ErrorCode；不混入 TASK-442
【验收】cargo tree/deny + fmt/clippy/workspace/arch/schema/codegen/文档门禁/replay
【依赖】人类明确授权；TASK-442 与 2026-12-07 automation evidence blocked
【疑问】无
```

### 2. 实际修改

- `Cargo.lock`：`serde_json` `1.0.151 -> 1.0.157`，仅 version 与 checksum 两行变化。
- `docs/DEPENDENCIES.md`：同步 lockfile 实测版本与本次安全补丁授权日期。
- 本卡、Stage 2、PLAN、README、LEDGER：记录阻塞、修复结果与后续重跑动作。
- 未修改任何 `Cargo.toml`、产品代码、测试断言、schema/API/ErrorCode、Host、
  ToolBus、`tools.json`、rollback 或 assembly。

### 3. 验收记录

- `cargo update -p serde_json --precise 1.0.157`：PASSED；
  `Updating serde_json v1.0.151 -> v1.0.157`，65 unchanged dependencies behind latest。
- `git diff -- Cargo.lock`：仅 version/checksum 两行。
- `cargo tree -i serde_json`：`v1.0.157`，既有 protocol/audit/ipc/tool-bus/agent-core
  使用方与 rmcp/schemars 传递链保持一致。
- `cargo deny check advisories` 与完整 `cargo deny check`：PASSED，
  advisories / bans / licenses / sources 全 ok。
- `cargo fmt --all --check`、`cargo clippy --all-targets -- -D warnings`：PASSED；
  仅既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo test --workspace`：PASSED，workspace tests + doctests 全绿。
- `cargo test -p assistant-core arch::`：PASSED。
- `verify-schemas`、`codegen --check`、`hygiene`、`memory-counts`、`adr-index`、
  `refscan`、`docscan`、`card-check`、`check-ledger`、`check-comments`：PASSED。
- `cargo run -p xtask -- replay --suite core`：PASSED，2 steps / 5 changes / 0 mismatch。
- `git diff --check`：PASSED。

### 4. DoD 核对

- [x] `serde_json` 锁版本为 `1.0.157`，传递依赖链未意外改变。
- [x] `Cargo.lock` 之外没有依赖声明变化，未放宽 deny。
- [x] `cargo deny check` 全绿，两条 RustSec advisory 消失。
- [x] fmt、clippy、workspace tests、arch、schema/codegen、文档门禁和 replay 全绿。
- [ ] PR 合并并记录 merge / checks / post-merge main CI。

### 5. 偏差

- 无。

### 6. 新增长期记忆

- 无新增；advisory 与授权修复已写入 task/DEPENDENCIES/LEDGER。

### 7. 遗留问题与下一步

- 本卡已完成；PR #993 已恢复并合并。2026-12-07 的重复 round 文件、锁和
  5 个 automation 由独立 closeout PR 收口。

### 8. 外部证据

- implementation PR：#998，checks 22（21 success + 1 skipped），merge
  `0b466fbd7809f891aab983c38cc7f07646d07099`。
- post-merge main CI：`47959151017` success（10 success + 1 skipped）。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- `Cargo.lock` 是否只变化 serde_json version/checksum。
- `cargo deny` 是否四条检查全绿且没有 waiver。
- 是否保持 Cargo.toml、产品代码与 schema 零改动。
