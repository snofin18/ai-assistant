# TASK-485 Excel T2.1 production elevation contract

- 状态：**Done**
- 阶段：Stage 2 Excel T2.1 / production elevation boundary contract
- 依赖：TASK-481、TASK-482、TASK-484 Done；ADR-0108、ADR-0110、ADR-0111、ADR-0112、ADR-0121 Accepted
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-485-excel-t21-production-elevation-contract.md`
- `docs/adr/0122-excel-t21-production-elevation.draft.md`
- `docs/spec/excel-t21-production-elevation.draft.md`
- `docs/adr/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

在 TASK-482 复审计与 TASK-484 G6 收口之后，先产出 Draft ADR-0122 与 Draft spec，
冻结 Excel T2.1 four read Tool 进入 production module graph 的窄边界、lifecycle
迁移规则、binary-private composition root、当前 runtime 真实单次/重复验收与
G8/G9 关闭态；本卡不实现 production elevation。

## In scope

- 冻结 `excel_t21` 从 `#[cfg(test)]` 提升为 doc-hidden production-private module 的
  module graph 与 public export 闭集；
- 冻结 `ExcelT21ProductionRuntime` 窄 facade 的构造、同源 ToolBus session id、
  四 handler、task-end cleanup 与 shutdown 语义；
- 明确当前位于 `excel_t21_lifecycle_tests.rs` 的生产方法必须迁回非测试文件，fake/
  controlled runtime 与测试辅助必须 gate 在测试下；
- 冻结 binary-private Windows composition root、OS CSPRNG token source 接线与无
  Excel runtime-check 的验收边界；
- 冻结在 production-compiled runtime 上重新执行单次 1/1、10/10 真实 Excel/COM
  验收的证据与默认 ignored 规则；
- 明确 T2.1 elevation 不宣告 ADR-0108 D8 recovery 完成，不接入 `AdapterKind::Excel`，
  不填写 `tools.json`/rollback recipe，不注册 production ToolBus；
- 同批更新 ADR 登记表、Stage 2 计划、PLAN、README 与 LEDGER。

## Out of scope

- 不修改 `crates/**`、`apps/**`、`adapters/**`、`protocol/**` 或测试代码；
- 不修改 `apps/agent-core/src/lib.rs`、`excel_t21*`、`main.rs` 或 `production.rs`；
- 不填写 `adapters/com.microsoft.excel/tools/tools.json` 或
  `adapters/com.microsoft.excel/rollback/recipes.json`；
- 不实现 facade、lifecycle 迁移、binary composition root 或 runtime-check；
- 不新增 `assistant-platform-api` Excel trait、`ErrorCode`、Tool schema 或依赖；
- 不启动真实 Excel/COM/GUI；只运行无 GUI 的文档、格式与治理门禁；
- 不把 Draft ADR-0122/spec 当成 Accepted 契约，也不开放任何 production Excel surface。

## 必须遵守

1. 契约先于实现：ADR-0122 接受前 `excel_t21` 提升、facade 与 runtime-check 都不得
   进入代码；`tools.json`、rollback recipe、ToolBus 与 `AdapterKind::Excel` 继续关闭。
2. 新 public surface 只能是 doc-hidden 的窄 facade；不得把内部 submodule、model、
   session registry、runtime trait 或测试 double 暴露给 binary/外部。
3. lifecycle 语义必须保留：closing 先于阻塞 cleanup、失败保留证据、terminal 后
   拒绝新调用、cleanup 失败映射 `Fatal`/保留 `UserInteraction`。
4. 禁止用 `#[allow(dead_code)]`、放宽 lint 或 `#[path]` 引入测试实现来掩盖真实
   production caller 缺失。
5. T2.1 elevation 不能省略 ADR-0108 D8；D8 recovery、G8 assembly、G9 注册仍为后续
   独立卡并保持 NO-GO。
6. 热点文件写前取 guard，写后立即释放；所有 `exec_command` 必须显式使用
   PowerShell（仅在 PowerShell 启动/通信失败时按主机规则回退并记录）。
7. 任何未运行的门禁不得写成已通过；Draft 只代表待人类裁决。

## 验收命令

```powershell
cargo run -q -p xtask -- adr-index
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-ledger
cargo fmt --all --check
git diff --check
```

预期：所有文档与治理门禁通过；新增 ADR 编号为 0122、下一可用编号为 0123；
production Adapter/ToolBus/assembly/代码零改动。

## DoD

- [ ] Draft ADR-0122 冻结 `excel_t21` production module graph、私有子模块与
  `ExcelT21Error`/`ExcelT21TokenSource`/`ExcelT21ProductionRuntime` 窄导出闭集。
- [ ] 冻结 lifecycle 生产方法从 `excel_t21_lifecycle_tests.rs` 迁回非测试模块，
  fake/test helper 全部 gate，且不得新增 lint allow。
- [ ] 冻结 binary-private Windows composition root、OS CSPRNG token source 与无 Excel
  runtime-check；`ToolBusConfig` 与 registry session id 必须同源。
- [ ] 冻结当前 elevated runtime 上单次 1/1 与 10/10 真实 Excel/COM 验收、fixture
  不变与 `EXCEL.EXE=0` 证据要求，入口默认 ignored。
- [ ] 明确 `tools.json`、rollback recipe、`AdapterKind::Excel`、ToolBus 注册与
  ADR-0108 D8 recovery 均保持关闭，G8/G9 未被提前宣告完成。
- [ ] ADR 登记表、Stage 2、PLAN、README 与 LEDGER 同步。
- [ ] 所有验收命令与治理门禁真实通过；未修改产品、测试、依赖、schema 或
  production surface。

<!-- ─── 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ───
     以下由 Implementer 填写。改动分界线上任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-485 Excel T2.1 production elevation contract
【目标】以 Draft ADR/spec 冻结 T2.1 module graph、窄 facade、lifecycle 与真实验收边界
【write scope】仅：本卡、Draft ADR-0122、Draft T2.1 elevation spec、ADR 登记表、Stage 2、PLAN、README、LEDGER
【铁律】契约先行；production-private；关闭态保持；证据诚实；不提前开放模型可见 Tool
【禁止】不改代码/测试/Adapter JSON/依赖/schema；不启动 Excel；不接入 AdapterKind/ToolBus
【验收】adr-index、card-check、docscan、refscan、hygiene、check-ledger、fmt、diff-check
【依赖】TASK-481/482/484 Done；ADR-0108/0110/0111/0112/0121 Accepted
【疑问】无；Draft 等待人类裁决后再进入实现
```

### 2. 实际改动文件

- `tasks/TASK-485-excel-t21-production-elevation-contract.md`
- `docs/adr/0122-excel-t21-production-elevation.draft.md`
- `docs/spec/excel-t21-production-elevation.draft.md`
- `docs/adr/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

未修改 `crates/**`、`apps/**`、`adapters/**`、`protocol/**`、测试、依赖、
`Cargo.toml`/`Cargo.lock` 或 production surface。

- 独立 Done evidence 回填只同步本卡状态/记录、Stage 2、PLAN、README 与 LEDGER，
  不改实现范围。

### 3. 验收输出摘要

- `cargo run -q -p xtask -- adr-index`：
  `scanned_files=111`，`0 error(s), 0 warning(s)`，PASSED；ADR-0122 Draft 已登记，
  下一可用编号为 0123。
- `cargo run -q -p xtask -- card-check`：
  `scanned_files=388`，`0 error(s), 891 warning(s)`，PASSED。
- `cargo run -q -p xtask -- docscan`：
  `scanned_files=927`，`0 error(s), 183 warning(s)`，PASSED；新增文档无破表。
- `cargo run -q -p xtask -- refscan`：
  `scanned_files=1620`，`0 error(s), 0 warning(s)`，PASSED。
- `cargo run -q -p xtask -- hygiene`：
  `scanned_files=647`，`0 error(s), 352 warning(s)`，PASSED；13/13 已实现规则。
- `cargo run -q -p xtask -- check-ledger`：
  `plan_date=2026-12-30`、`ledger_last_date=2026-12-30`、`current_stage=阶段 2`，
  `0 error(s), 0 warning(s)`，PASSED。
- `cargo fmt --all --check`：exit 0。
- `git diff --check`：exit 0。
- 实现 PR [#1231](https://github.com/snofin18/ai-assistant/pull/1231)：base `main`，
  head `66b95335d8bee2ef7d736593cdb1bf7ac12648ee`，checks 22/22 completed
  （21 success + 1 skipped，0 failed）；push run `52721262620` attempt 2 success
  （10 success + 1 skipped `commitlint`；attempt 1 的 macOS 空 runner `steps=[]`
  经 job-only rerun 恢复），pull_request run `52721388545` attempt 1 success
  （11/11 success）；`mergeable=MERGEABLE`、`mergeStateStatus=CLEAN`。
- merge：`347e43ff02420b26c19e14b4bd342877c414f2e6` at
  `2026-12-30T09:54:49Z`；post-merge main CI `52725533198` success
  （10 success + 1 skipped `commitlint`，0 failed）。

### 4. DoD 逐条核对

- [x] Draft ADR-0122 冻结 `excel_t21` production module graph、私有子模块与
  `ExcelT21Error`/`ExcelT21TokenSource`/`ExcelT21ProductionRuntime` 窄导出闭集。
- [x] 冻结 lifecycle 生产方法从 `excel_t21_lifecycle_tests.rs` 迁回非测试模块，
  fake/test helper 全部 gate，且不得新增 lint allow。
- [x] 冻结 binary-private Windows composition root、OS CSPRNG token source 与无 Excel
  runtime-check；`ToolBusConfig` 与 registry session id 必须同源。
- [x] 冻结当前 elevated runtime 上单次 1/1 与 10/10 真实 Excel/COM 验收、fixture
  不变与 `EXCEL.EXE=0` 证据要求，入口默认 ignored。
- [x] 明确 `tools.json`、rollback recipe、`AdapterKind::Excel`、ToolBus 注册与
  ADR-0108 D8 recovery 均保持关闭，G8/G9 未被提前宣告完成。
- [x] ADR 登记表、Stage 2、PLAN、README 与 LEDGER 同步。
- [x] 所有验收命令与治理门禁真实通过；未修改产品、测试、依赖、schema 或
  production surface。

### 5. 偏差

本任务早期有 6 次只读 `exec_command` 误填 `shell="bash"`；这些调用均因找不到
`rg` 或命令未执行而失败，没有写入任何文件。后续全部有效命令改用 `cmd`
（PowerShell 通道出现零输出挂起后按主机规则回退），任务最终记录
`shell_misuse=6`；PowerShell 通道回退单独记录，不计作 `shell="bash"` 误填。

### 6. 更合理做法

- 先冻结 module graph 与窄导出，再实现 elevation，避免“去掉 `#[cfg(test)]` 就能上线”
  的误判。
- 把 lifecycle 从测试文件迁回生产模块，并显式 gate fake/test double，能让真实验收
  对象与生产编译代码一致，同时不扩大公共 API。
- 保持 D8 recovery 与 G8/G9 注册为独立 gate，避免 production-compiled 被误写成
  production-ready。

### 7. 遗留问题

- ADR-0122 仍为 Draft，等待人类裁决；接受前不得进入 elevation 实现。
- elevation 实现与当前 runtime 真实单次/重复复验仍为后续卡。
- G8 production `AdapterKind::Excel`/recovery wiring 与 G9 最终 adapter pack/ToolBus
  注册继续关闭。

### 8. 新增长期记忆

- 无。未修改 `docs/memory/*` 或 `MEMORY.md`。

### 9. 给审阅者的关注点

- 是否接受 `excel_t21` 作为 doc-hidden production-private module，仅导出
  `ExcelT21Error`、`ExcelT21TokenSource` 与 Windows-only
  `ExcelT21ProductionRuntime`。
- 是否接受把 lifecycle 从测试文件迁回非测试模块，并将 fake/test clock/token helper
  全部 gate 到 `#[cfg(test)]`。
- 是否接受本 elevation 仍不接入 `AdapterKind::Excel`/ToolBus/`tools.json`，并把
  ADR-0108 D8 recovery 作为后续 G8/G9 硬 gate。

### 10. Done evidence（2026-12-30）

- implementation PR：[#1231](https://github.com/snofin18/ai-assistant/pull/1231)，
  checks 22/22 completed（21 success + 1 skipped，0 failed；push run
  `52721262620` attempt 2、pull_request run `52721388545` attempt 1）。
- merge：`347e43ff02420b26c19e14b4bd342877c414f2e6` at
  `2026-12-30T09:54:49Z`。
- post-merge main CI：`52725533198` success（10 success + 1 skipped `commitlint`，
  0 failed）。
- 合并内容：Draft ADR-0122、Draft T2.1 production elevation spec、TASK-485、ADR 登记表
  （下一编号 0123）、Stage 2、PLAN、README、LEDGER。
- 本地门禁：`adr-index` 111/0E/0W、`card-check` 388/0E/891W、`docscan`
  927/0E/183W、`refscan` 1620/0E/0W、`hygiene` 647/0E/352W、
  `check-ledger` 0E/0W、`cargo fmt --all --check` 与 `git diff --check` 全部通过。
- 未修改产品代码、测试、依赖、`Cargo.toml`/`Cargo.lock`、schema、公共 API、
  Adapter JSON、`tools.json`、rollback recipe、ToolBus 或 production assembly，
  未启动真实 Excel/COM。
- 本任务累计 6 次只读 `shell="bash"` 误用，均失败且无写入；PowerShell 零输出挂起按
  主机规则回退 `cmd`，不计作 `shell="bash"` 误填。
- 本小节不递归记录自己的 backfill PR。
