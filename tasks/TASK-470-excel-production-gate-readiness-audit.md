# TASK-470 Excel production gate readiness audit

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / production gate readiness
- 依赖：TASK-444、TASK-469 Done；ADR-0113、ADR-0118、ADR-0120 Accepted
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-470-excel-production-gate-readiness-audit.md`
- `docs/audits/excel-production-gate-readiness-2026-12-18.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

只读核对 ADR-0113 D6、ADR-0118 D7、ADR-0120、workflow spec §10、
ADR-0108 D10 与 ADR-0110 的 production gate，逐项映射当前 `main` 的代码、
测试、Accepted 契约和真实 Excel/COM 证据，判定现在是否允许填写 production
`tools.json`、rollback recipe、production assembly 或注册 Excel ToolBus Tool。

## In scope

- 对照 ADR-0113 D6 / ADR-0118 D7 / ADR-0120 / workflow spec §10 的 T2.2 helper
  production gate。
- 对照 ADR-0108 D10 / ADR-0110 / T2.1 workflow spec §11 的 read-only Tool gate。
- 核对当前 `main` 的 helper runtime、IPC、journal、rollback、recovery provider、
  Host assembly、Adapter registry 与 `tools.json`/rollback recipe 现状。
- 重跑 helper/IPC/T2.1 定向测试与 Excel adapter validators，记录真实输出摘要。
- 核对 TASK-469 单次 1/1 与 10/10 真实验收证据，以及 TASK-444 的 Host/helper
  crash 与 Open/Close/Quit hang 证据是否覆盖当前 runtime。
- 输出逐项 `PASS` / `BLOCKED` / `CONTRACT_GAP` 矩阵、推荐的下一张最小卡顺序与
  production surface stop conditions。
- 同批同步任务卡、Stage 2 计划、`PLAN.md`、`README.md` 与 `LEDGER.md`。

## Out of scope

- 不修改 `crates/**`、`apps/**`、`adapters/**`、`protocol/**` 或测试代码。
- 不填写 `adapters/com.microsoft.excel/tools/tools.json` 或 `rollback/recipes.json`。
- 不修改 ADR/spec、公共 API/trait、ErrorCode、schema 或依赖。
- 不新增 production Host helper launcher/client、assembly 分支或 ToolBus 注册。
- 不启动真实 Excel/COM/GUI；本卡只消费既有真实证据并运行无 GUI 测试。

## 必须遵守

1. 审计只读产品代码和契约，不把审计结论冒充实现或 production gate 通过。
2. 任一 gate 判据缺少当前实现、可复核证据或明确契约时，必须标为 `BLOCKED` /
   `CONTRACT_GAP`，不得用旧 harness、fake test 或计划文字补齐。
3. 真实证据必须区分 TASK-444 的 helper-open crash 证据与当前 TASK-463/466
   scalar-save/rollback runtime。
4. 热点文件写前先 `guard acquire`，写完立即 `guard release`；不得 `--force`。
5. `exec_command` 必须显式使用 `shell: "powershell"`；不得伪造测试输出。
6. 当前 production `tools.json`、ToolBus、rollback 与 assembly 继续关闭，直到本卡
   给出明确 GO 并另开获授权的实现卡。

## 验收命令

```powershell
cargo test -p assistant-platform-windows --lib excel_save_helper
cargo test -p assistant-platform-windows --test excel_save_helper_binary
cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary
cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance
cargo test -p assistant-ipc local_control
cargo test -p assistant-agent-core excel_t21
cargo run -q -p xtask -- adapter-validate adapters/com.microsoft.excel --report-only
python adapters/com.microsoft.excel/tests/validate_adapter_pack.py
cargo run -q -p xtask -- adr-index
cargo fmt --all --check
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

预期：所有无 GUI 测试与治理门禁通过；审计文档逐条给出证据与结论，production
surface 保持关闭，除非所有 gate 均有当前实现与可复核证据。

## DoD

- [ ] 审计文档完整覆盖 ADR-0113 D6、ADR-0118 D7、ADR-0120、spec §10、
  ADR-0108 D10 与 ADR-0110。
- [ ] 当前 helper runtime、IPC/journal、rollback、recovery、Host assembly、
  Adapter registry、`tools.json` 与 rollback recipe 现状逐项核对。
- [ ] TASK-469 与 TASK-444 证据被分别核对，并明确是否覆盖当前 runtime。
- [ ] 每条 gate 判据给出 `PASS` / `BLOCKED` / `CONTRACT_GAP`，附文件/章节证据。
- [ ] 给出明确 GO/NO-GO 结论、下一张最小卡建议与 stop conditions。
- [ ] 无产品、测试、依赖、契约或 production surface 改动。
- [ ] 所有验收命令、治理门禁、PR/CI/merge/main CI 证据完成。

<!-- ══ 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-470 Excel production gate readiness audit
【目标】只读审计 T2.1/T2.2 production gate，判断是否可开放 tools.json/ToolBus/rollback/assembly
【write scope】仅：本卡、审计文档、Stage 2 计划、PLAN.md、README.md、LEDGER.md
【铁律】契约先行；D6 未满足不得开放 production surface；无静默失败；不改产品/测试/依赖/schema
【禁止】不写 tools.json/rollback recipes、不接 production assembly/ToolBus、不启动 Excel/COM
【验收】helper/IPC/T2.1 定向测试 + Excel adapter validators + 全套治理门禁
【依赖】TASK-444 / TASK-469 Done；ADR-0113 / ADR-0118 / ADR-0120 Accepted
【疑问】无
```

### 2. 实际改动文件

- `tasks/TASK-470-excel-production-gate-readiness-audit.md`
- `docs/audits/excel-production-gate-readiness-2026-12-18.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

未修改 `crates/**`、`apps/**`、`adapters/**`、`protocol/**`、测试、依赖、
`Cargo.toml`/`Cargo.lock`、ADR/spec 或任何 production surface。

### 3. 验收输出摘要

- 定向测试：
  - `cargo test -p assistant-platform-windows --lib save_helper` →
    `178 passed; 0 failed; 0 ignored`；
  - `cargo test -p assistant-platform-windows --test excel_save_helper_binary` →
    `7 passed; 0 failed`；
  - `cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary` →
    `26 passed; 0 failed`；
  - `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance` →
    `3 passed; 0 failed; 2 ignored`；
  - `cargo test -p assistant-ipc --lib local_control` → `13 passed; 0 failed`；
  - `cargo test -p assistant-agent-core --lib excel_t21` →
    `116 passed; 0 failed; 1 ignored`。
- `cargo run -q -p xtask -- adapter-validate adapters/com.microsoft.excel --report-only`
  → 7 files、`0 error(s), 0 warning(s)`、PASSED。
- `python adapters/com.microsoft.excel/tests/validate_adapter_pack.py` →
  `PASSED: ... targets=2 tools=0 recipes=0 interrupts=6 probe_status=provisional`。
- `cargo fmt --all --check` → exit 0。
- `adr-index`、`hygiene`、`card-check`、`docscan`、`refscan`、`check-ledger`
  → 全部 exit 0 / PASSED（`hygiene` 0 errors；其余现有 warnings 不变）。
- Done evidence：PR #1147 checks 22/22 completed（21 success + 1 skipped，
  0 failed）on push run `50702422476` and pull_request run `50702449791`；merge
  `9153897095c155f22e73004e1d4993bcd8d05051` at `2026-12-21T00:55:32Z`；
  post-merge main CI `50704040114` success（10 success + 1 skipped，0 failed）。
- 代码/契约事实：
  - `adapters/com.microsoft.excel/tools/tools.json` 为 `tools: []`；
    `rollback/recipes.json` 为 `recipes: []`。
  - `apps/agent-core/src/production.rs:85` 的 `AdapterKind` 只有 Notepad / Paint；
    `apps/agent-core/src/main.rs:402` 仍调用非 recovery 的
    `assemble_production_host`。
  - `apps/agent-core/src` 没有启动或控制 `assistant-excel-save-helper`；
    supervisor 只由 `tests/excel_save_helper_supervisor_binary.rs:31` 的
    `#[path]` include，未进入 platform library graph。
  - `apps/agent-core/src/lib.rs:32-34` 将 `excel_t21` 置于 `#[cfg(test)]`。
  - TASK-444 真实 crash/hang 证据日期为 2026-12-10、merge `b06da09`，早于
    TASK-463 merge `d66b326` 与 TASK-466 merge `b34cdfc`（均为 2026-12-17）；
    其 harness 仅在 `target/task444-harness`，且覆盖 helper-owned open / writing 阶段。
  - TASK-469 的真实入口仅覆盖当前 runtime 的正常单次与 10/10 save/restore，
    不覆盖 Host kill、helper crash、Open/Close/Quit hang。
- 审计结论：production gate **NO-GO**；`tools.json`、ToolBus、rollback recipe、
  production assembly 必须继续关闭。详见
  `docs/audits/excel-production-gate-readiness-2026-12-18.md`。

### 4. DoD 逐条核对

- [x] 审计文档完整覆盖 ADR-0113 D6、ADR-0118 D7、ADR-0120、spec §10、
  ADR-0108 D10 与 ADR-0110。
- [x] 当前 helper runtime、IPC/journal、rollback、recovery、Host assembly、
  Adapter registry、`tools.json` 与 rollback recipe 现状逐项核对。
- [x] TASK-469 与 TASK-444 证据被分别核对，并明确当前 runtime 的 crash/hang
  验收仍缺失。
- [x] 每条 gate 判据给出 `PASS` / `BLOCKED` / `CONTRACT_GAP`，附文件/章节证据。
- [x] 给出明确 NO-GO 结论、下一张契约卡建议与 stop conditions。
- [x] 无产品、测试、依赖、契约或 production surface 改动。
- [x] 所有验收命令、治理门禁、PR/CI/merge/main CI 证据完成（PR #1147 /
  merge `9153897` / main CI `50704040114` success）。

### 5. 偏差

- 本卡执行期间 `tools/audit-rollout-shell.ps1` 机器统计本轮
  `powershell=74 / bash=6 / cmd=0 / missing=0 / unknown=0`；6 次 `bash` 均为只读
  搜索/读取命令误填 `shell`，未写入仓库，之后均改用显式 PowerShell。最终计数以
  本轮完成后的 rollout 复核为准。
- 审计明确发现 production gate 仍被实现与契约缺口阻塞；这是本卡的预期审计输出，
  不构成越权实现失败，也不开放 production surface。

### 6. 更合理做法

- 先补 T2.2 production Tool / Host helper-client 的 Accepted ADR/spec，再实现
  production Host helper launcher/client 与 recovery wiring；在最终 wired runtime 上
  重新执行人类在场 crash/hang 验收，之后才填写 `tools.json`、rollback recipe 与注册
  ToolBus。
- 将 T2.1 四只读 Tool 的 test-only 提升、AdapterKind 接入、真机验收与 T2.2
  production 注册拆成独立卡，避免把不同契约与实现风险混在单张卡。
- 复用现有 `RecoveryProvider` / `WindowsRecoveryProvider` 与 recovery-aware
  Host assembly，不新增第二套恢复 trait 或通用 shell/PowerShell 隧道。

### 7. 遗留问题

- production Host 没有启动/控制 `assistant-excel-save-helper` 的路径；
  `AdapterKind` 缺 Excel，supervisor 仍是 test-only include。
- TASK-444 的 crash/hang 证据早于当前 TASK-463/466 runtime；需在 wired runtime
  上重新执行真实 crash/hang 验收。
- T2.2 model-visible Tool / rollback recipe / ToolBus envelope 未定义。
- T2.1 `excel_t21` 仍是 `#[cfg(test)]`，缺 production registry 与当前四 Tool 的
  真机单次/重复收敛验收。
- `tools.json` 与 `rollback/recipes.json` 继续为空；production surface 保持 NO-GO。

### 8. 新增长期记忆

- 无。

### 9. 给审阅者的关注点

- 是否认可 NO-GO：缺 production Host caller、当前 T2.2 runtime crash/hang 验收、
  T2.2 Tool 契约与 T2.1 production elevation。
- 是否认可下一步先做 ADR/spec 契约卡，而不是直接填写 `tools.json`。
- 是否认可复用既有 `RecoveryProvider` / recovery-aware Host assembly，而不是新造边界。
