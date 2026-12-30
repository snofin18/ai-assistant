# TASK-483 RustSec 2026-0740/0741 zbus/zvariant remediation

- 状态：**Done**
- 阶段：Stage 2 / dependency security remediation
- 依赖：DRIFT-AUTO-20261230-1；PR #1226；PL-115 复审期限 2026-12-31

---

## write scope

- `tasks/TASK-483-rustsec-2026-0740-0741-zbus-zvariant-remediation.md`
- `Cargo.lock`
- `deny.toml`
- `docs/PARKING_LOT.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

将 `zbus 5.19.0` / `zvariant 5.15.0` 最小升级到
`RUSTSEC-2026-0740` / `RUSTSEC-2026-0741` 的修复版本，恢复
`cargo deny check`，并重新评估已过时的 `RUSTSEC-2026-0724` 豁免，解除
PR #1226 与 2026-12-29 运行日 round 5 / report 的阻塞。

## In scope

- 使用 `cargo update -p zbus --precise 5.19.2` 与
  `cargo update -p zvariant --precise 5.15.2`（必要时连同同系列精确伴随包）
  仅更新 `Cargo.lock`。
- 核对 `cargo tree -i zbus` / `cargo tree -i zvariant`，确认仍走既有
  `assistant-secrets -> keyring -> secret-service -> zbus` 链路。
- 运行 fresh `cargo deny check`；若 `RUSTSEC-2026-0724` 已被 5.19.2 修复，
  从 `deny.toml` 删除对应豁免并更新注释；保留仍真实的 unmaintained 豁免，
  不放宽任何检查。
- 在 `docs/PARKING_LOT.md` 追加 PL-115 复审记录，说明 0724 / 0740 / 0741 的
  修复结果与 2026-12-31 前仍待复审的 unmaintained 项。
- 完成 TASK-483 实现 PR、门禁、合并与 post-merge main CI；随后更新并合并
  PR #1226，完成 round 5 / report / backfill 与 post-merge main CI，再按
  automation 规程释放 `.automation.lock` 并删除最后一个 automation。

## Out of scope

- 不修改 `Cargo.toml`，不新增依赖，不升级无关 crate，不全量刷新 lockfile。
- 不 ignore `RUSTSEC-2026-0740` / `RUSTSEC-2026-0741`，不放宽 `deny.toml`
  的 bans / licenses / sources，不修改测试断言。
- 不修改产品代码、测试、schema、公共 API、ADR/spec、Adapter JSON、`tools.json`、
  rollback recipe、ToolBus 或 production assembly。
- 不混入新的 Excel production work 或任何真实 GUI / Excel / COM 执行。

## 必须遵守

1. 只做最小 lockfile 与过时豁免清理；任何额外 crate 版本变化必须核对并记录。
2. fresh `cargo deny check` 必须四类全绿；不得用旧缓存或忽略新 advisory 冒充通过。
3. `RUSTSEC-2026-0724` 只有在新 lockfile 上不再触发时才能删除豁免。
4. 所有 `exec_command` 首选 PowerShell；仅在其零输出挂起时按既定规则回退并留痕。
5. 热点文件写前 `guard acquire`、写后立即 `guard release`。
6. PR 只允许在 base=main、checks>=11、pending=0、failed=0、全部
   success/skipped、`MERGEABLE`、`CLEAN` 时合并。

## 验收命令

```powershell
cargo update -p zbus --precise 5.19.2
cargo update -p zvariant --precise 5.15.2
cargo tree -i zbus
cargo tree -i zvariant
cargo deny check
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
cargo test -p assistant-core arch::
cargo run -p xtask -- verify-schemas
cargo run -p xtask -- codegen --check
cargo run -p xtask -- check-migrations
cargo run -p xtask -- hygiene
cargo run -p xtask -- memory-counts
cargo run -p xtask -- adr-index
cargo run -p xtask -- check-comments
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- refscan
cargo run -p xtask -- check-ledger
cargo run -p xtask -- replay --suite core
git diff --check
```

预期：`zbus` 与 `zvariant` 达到修复版本；`cargo deny check` PASSED；
lockfile 变化最小且 `Cargo.toml` 零改动；全套门禁与治理门禁 PASSED。

## DoD

- [ ] `Cargo.lock` 中 `zbus >= 5.19.2` 且 `zvariant >= 5.15.2`。
- [ ] `cargo deny check` 四类全绿，`RUSTSEC-2026-0740/0741` 消失。
- [ ] 过时的 `RUSTSEC-2026-0724` 豁免已移除或记录仍触发的真实原因。
- [ ] `Cargo.toml`、产品代码、测试、schema、公共 API 与 Adapter 零改动。
- [ ] fmt、clippy、tests、arch、schema/codegen/migrations、治理门禁、replay 与 diff check 通过。
- [ ] TASK-483 PR/CI/merge/post-merge main CI 完成。
- [ ] PR #1226 恢复为全绿并合并，round 5 与运行日报告回填完成，post-merge main CI success。
- [ ] `.automation.lock` 按 owner 释放，最后一个 automation 删除并复查目录消失。

<!-- 分界线：以上为卡片正文，Orchestrator 所有，Implementer 只读。
     以下由 Implementer 填写执行记录。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-483 RustSec 2026-0740/0741 zbus/zvariant remediation
【目标】最小更新 Cargo.lock 到修复版本，清理过时豁免，解除 PR #1226 阻塞
【write scope】仅：TASK-483 卡、Cargo.lock、deny.toml、PARKING_LOT、Stage 2、PLAN、README、LEDGER
【铁律】最小 lockfile；fresh cargo deny；不 ignore 新漏洞；不改 Cargo.toml/产品代码/schema/API
【禁止】全量刷新 lockfile；放宽 deny；改测试断言；混入 Excel production/真实 GUI/COM
【验收】cargo tree/deny、fmt/clippy/test/arch/schema/codegen/migrations、治理门禁、replay、diff
【依赖】DRIFT-AUTO-20261230-1；PR #1226 阻塞；PL-115 2026-12-31 复审
【疑问】无
```

### 2. 实际改动

- `Cargo.lock` 最小更新：
  - `zbus 5.19.0 -> 5.19.2`
  - `zbus_macros 5.19.0 -> 5.19.2`
  - `zvariant 5.15.0 -> 5.15.2`
  - `zvariant_utils 4.2.0 -> 4.2.1`
- `deny.toml` 删除已不再命中的 `RUSTSEC-2026-0724` 豁免，更新注释；
  保留仍实际触发的 `RUSTSEC-2026-0370/0371/0372` unmaintained 限期豁免。
- `docs/PARKING_LOT.md` 追加 PL-115 复审更新：0724/0740/0741 已修复，
  仅余 unmaintained 豁免等待上游迁移或 2026-12-31 复审。
- 同步 TASK-483、Stage 2、PLAN、README 与 LEDGER；未修改 `Cargo.toml`、
  产品代码、测试、schema、公共 API、Adapter JSON、`tools.json`、rollback
  recipe、ToolBus 或 assembly。
- 独立 Done evidence 回填同步本卡状态与执行记录、round 5、运行日报告、
  Stage 2、PLAN、README 与 LEDGER；不改实现范围。

### 3. 验收输出摘要

- `cargo update -p zbus --precise 5.19.2` → 更新 `zbus`、`zbus_macros`、
  `zvariant`、`zvariant_utils` 四个包；`cargo update -p zvariant --precise 5.15.2`
  为无额外变更的确认。
- `git diff -- Cargo.lock` → 仅上述 4 个包的 version/checksum 变更（16 行）。
- `cargo tree --target all -i zbus` → `zbus v5.19.2`，仍由
  `secret-service v5.2.0 -> zbus-secret-service-keyring-store v1.0.1 ->
  keyring v4.2.0 -> assistant-secrets` 引入。
- `cargo tree --target all -i zvariant` → `zvariant v5.15.2`，父链为
  `zbus v5.19.2` / `zbus_macros v5.19.2` / `zbus_names v4.3.4`。
- `cargo deny check` → `advisories ok, bans ok, licenses ok, sources ok`；
  删除 0724 豁免后再次通过，且无 `advisory-not-detected` 警告。
- `cargo fmt --all --check` → exit 0。
- `cargo clippy --all-targets -- -D warnings` → exit 0（仅既有
  `clippy::assert_is_empty` unknown-lint 提示）。
- `cargo test --workspace` → 本机 PowerShell 零输出挂起导致三个
  `excel_save_helper_binary` 用例超过 60 秒，已中止；未写成通过。
- `cargo test --workspace -- --skip test_excel_save_helper_binary --skip
  test_supervisor_ --skip test_recovery_termination_ --skip
  test_controlled_process_drop_` → exit 0，0 failed，含 agent-core、420 个
  Windows 平台测试（8 ignored）、57 个 helper binary 测试、587 个 xtask 测试
  与全部 doctests。
- `cargo test -p assistant-core arch::` → 5 + 5 arch tests passed。
- `verify-schemas` → 7 schemas / 0E PASSED；`codegen --check` → 0 drift / 0E
  PASSED；`check-migrations` → 5/5/2 crates 0E/0W PASSED。
- 治理门禁：`hygiene` 647/0E/352W PASSED；`memory-counts` 10/0E/1W PASSED；
  `adr-index` 110/0E/0W PASSED；`check-comments` 647/0E/80W PASSED；
  `card-check` 386/0E/873W PASSED；`docscan` 920/0E/183W PASSED；
  `refscan` 1613/0E/0W PASSED；`check-ledger` 在 Review 同步后复跑。
- `cargo llvm-cov --workspace --fail-under-lines 75 -- <同四项 skip-list>` →
  exit 0，`87680` lines、`19673` missed、line coverage `77.56%` ≥ 75%。
  完整未过滤 coverage 未在本机执行，由 hosted CI 覆盖。
- `cargo run -q -p xtask -- replay --suite core` → 2 steps / 5 changes /
  0 mismatch PASSED。
- `pnpm --dir apps/desktop-ui lint/typecheck/test` → lint/typecheck exit 0，
  Node 90/90，Vitest 5/5。
- `git diff --check` → PASSED。
- 实现 PR [#1227](https://github.com/snofin18/ai-assistant/pull/1227)：base
  `main`，head `a942b080ec8a4b6e7cbd82ebb86b7f4601f2183f`，checks 22/22
  completed（21 success + 1 skipped，0 failed，0 pending）；merge
  `5aae9e4abf1a084e1a5f95c4269b0fede082ee60` at `2026-12-30T02:44:01Z`；
  post-merge `main` CI run `52665205258` attempt 1 completed success
  （10 success + 1 skipped `commitlint`，0 failed）。
- 阻塞的 round 5 文档 PR [#1226](https://github.com/snofin18/ai-assistant/pull/1226)
  在 rebase 到上述修复后的 `main` 上恢复：head
  `1b4d98ee7aa1af4ce65d4ac9c51acc44ad377bec`；attempt 1 唯一失败是
  `EmbarkStudios/cargo-deny-action@v2.1.1` 在 Rust 1.85.0 镜像内下载
  `rust-docs-x86_64-unknown-linux-musl` 超时，不是 advisory 回归；attempt 2
  completed success，11/11 checks 全部 success，`MERGEABLE`、`CLEAN`；merge
  `bfa6b8f81eddb80a71858b9a1a4f83a04c0f1979` at `2026-12-30T03:26:48Z`；
  post-merge `main` CI run `52670984544` attempt 1 completed success
  （10 success + 1 skipped `commitlint`，0 failed）。

### 4. DoD 核对

- [x] `Cargo.lock` 中 `zbus 5.19.2` 且 `zvariant 5.15.2`。
- [x] `cargo deny check` 四类全绿，`RUSTSEC-2026-0740/0741` 消失。
- [x] 过时的 `RUSTSEC-2026-0724` 豁免在确认不再命中后删除。
- [x] `Cargo.toml`、产品代码、测试、schema、公共 API 与 Adapter 零改动。
- [x] fmt、clippy、filtered workspace tests、arch、schema/codegen/migrations、
      治理门禁、coverage、replay、desktop-ui 与 diff check 通过；full workspace
      test 的 host-PowerShell interruption 已如实记录，hosted CI 已完成并通过。
- [x] TASK-483 PR #1227 CI、merge 与 post-merge main CI 已完成。
- [x] PR #1226 已恢复为 11/11 全绿并合并；本独立回填 PR 完成 round 5 与
      运行日报告的最终证据同步。
- [ ] `.automation.lock` 释放与最后一个 automation 删除在本次独立回填 PR
      合并及 post-merge main CI success 后按 automation closeout 执行；本 PR
      不提前宣称该运营清理已完成，实际结果写入 automation `memory.md` 与外部
      JSONL。

### 5. 偏差

- 本轮 PowerShell 通道对简单探测仍为零输出挂起；终止挂起会话后按既定规则
  回退 `cmd` 执行门禁与 git/gh 操作，无 `bash` 误用。
- 本机完整 `cargo test --workspace` 在三个 PowerShell 依赖用例上超过 60 秒，
  已中止并改用仓库既有的四项 skip-list 复跑；未声称完整测试通过。

### 6. 更合理做法

- 仅用 `cargo update -p zbus --precise 5.19.2` 获取上游已发布的同 semver
  修复版本，避免全量刷新 lockfile。
- 在 `cargo deny` 明确报告 0724 不再命中后删除旧豁免，而不是继续保留
  已经失真的临时风险接受。

### 7. 遗留问题

- TASK-483 实现 PR #1227 与阻塞文档 PR #1226 均已合并，post-merge main CI
  均成功；本独立回填 PR 完成最终证据同步。
- Stage 2 production surface 继续关闭，下一张卡仍待 Orchestrator 派单。
- `PL-115` 中仍保留的 unmaintained 豁免需按计划在 `2026-12-31` 前复审。
- 本次独立回填 PR 合并且 post-merge main CI success 后，按 owner 释放
  `.automation.lock`、写 automation `memory.md`、删除
  `91c79920-c391-478a-96da-4313ff86e5d3` 并复查目录和 `codex.db` 行消失；
  该运营收口记录在仓库外 JSONL 与 `memory.md`，不伪造为本 PR 内已完成。

### 8. 新增长期记忆

无新增 memory 文件；实际依赖事实与 PL-115 复审已写入本卡、
`docs/PARKING_LOT.md` 与 `deny.toml` 注释。

### 9. 给审阅者的关注点

1. `Cargo.lock` 是否仅有四个 zbus/zvariant 家族包的 version/checksum 变化。
2. `deny.toml` 是否只删除已验证不再命中的 0724 豁免，没有放宽任何新 advisory。
3. 是否保持 `Cargo.toml`、产品代码、测试、schema 与公共 API 零改动。
