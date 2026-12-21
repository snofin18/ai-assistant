# TASK-471 Excel T2.2 production Tool and Host helper-client contract

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / production Tool + Host helper-client contract
- 依赖：TASK-470 Done；ADR-0107、ADR-0108、ADR-0111、ADR-0113、ADR-0117、ADR-0118、ADR-0120 Accepted
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-471-excel-t22-production-tool-host-client-contract.md`
- `docs/adr/0121-excel-t22-production-tool-host-client.draft.md`
- `docs/spec/excel-t22-production-tool-host-client.draft.md`
- `docs/adr/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

在 TASK-470 的 NO-GO 审计之后，先产出 Draft ADR-0121 与 Draft spec，冻结 T2.2
模型可见 Tool、Host helper launcher/client、L1 双层 shadow、control/journal v2、
`finalize_saved` 与 saved/writing recovery 证据规则；本卡不实现 production 路径。

## In scope

- 冻结 `excel.workbook.open_writable` 与 `excel.range.write_and_save` 的名称、输入/
  输出、capability、effect/reversibility/risk/approval、postcondition 与 rollback
  coverage；
- 冻结 Host 显式注入的 Windows helper client 配置、固定 launch、认证 pipe、请求
  deadline、identity 校验、单 active helper 与 Drop/reap 边界；
- 冻结 Runtime L1 file-shadow anchor 与 helper transaction shadow 的职责分工和
  rollback 顺序；
- 冻结 helper control/journal v2、`finalize_saved`、`shadow_disposition` 与
  `Saved -> close` 禁止规则；
- 冻结 recovery 对 `writing`/`saved` 保留 journal/shadow、不自动覆盖用户文件、
  仅按 proof 删除 terminal family 的清理矩阵；
- 冻结 production assembly 显式注入、T2.1/T2.2 分 gate、当前 wired runtime 真实
  crash/hang 验收与最终 Adapter/ToolBus 注册顺序；
- 同批更新 ADR 登记表、Stage 2 计划、PLAN、README 与 LEDGER。

## Out of scope

- 不修改 `crates/**`、`apps/**`、`adapters/**`、`protocol/**` 或测试代码。
- 不填写 `adapters/com.microsoft.excel/tools/tools.json` 或
  `rollback/recipes.json`。
- 不新增 helper v2、`finalize_saved`、client、recovery 或 production assembly 实现。
- 不修改 `Cargo.toml`、`Cargo.lock`、公共 ErrorCode、ToolSchema 或 IPC schema。
- 不启动真实 Excel/COM/GUI；只运行无 GUI 的文档、格式与治理门禁。
- 不把 Draft ADR/spec 当成 Accepted 契约，也不开放任何 production Excel surface。

## 必须遵守

1. 契约先于实现：ADR 接受前 production `tools.json`、rollback recipe、ToolBus 与
   assembly 必须继续关闭。
2. `com.workbook_open` 只能出现在独立 writable-open Tool；不得混入 write/save
   capability，不得藏进 read 或组合 Tool。
3. 模型输出不得包含 shadow id/path、helper/Excel identity、PID、COM handle 或可
   回放的恢复凭证。
4. `saved` 崩溃不得自动 rollback、不得删除 shadow/journal，也不得向模型返回旧 receipt。
5. controller/Host 不得引入 shell、PowerShell、`taskkill`、任意 process 或 COM
   dispatch 能力。
6. 热点文件写前取 guard，写后立即释放；`exec_command` 必须显式使用 PowerShell。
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

预期：所有文档与治理门禁通过；新增 ADR 编号为 0121、下一可用编号为 0122；
production Adapter/ToolBus/assembly/代码零改动。

## DoD

- [ ] Draft ADR-0121 冻结两个 T2.2 Tool 的精确 surface、risk/approval、
  postcondition、rollback coverage 与模型输出投影。
- [ ] Draft spec 冻结 Host client 显式注入、固定 launch、pipe、deadline、identity
  与 task-end 顺序。
- [ ] Runtime L1 anchor shadow 与 helper transaction shadow 的边界、验证和 rollback
  顺序明确且不新增公开 rollback 语义。
- [ ] control/journal v2 的 `finalize_saved`、`shadow_disposition` 与状态机完整。
- [ ] recovery 清理矩阵逐 phase 冻结，明确 saved/writing 保留证据且 provider 不删除
  shadow。
- [ ] production gate 顺序、当前 wired runtime 真实 crash/hang 验收与最终注册门禁
  明确。
- [ ] ADR 登记表、Stage 2、PLAN、README 与 LEDGER 同步。
- [ ] 所有验收命令与治理门禁真实通过；未修改产品、测试、依赖、schema 或
  production surface。

<!-- ─── 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ───
     以下由 Implementer 填写。改动分界线上任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-471 Excel T2.2 production Tool and Host helper-client contract
【目标】以 Draft ADR/spec 冻结 T2.2 Tool、Host client、shadow、finalize 与 recovery 契约
【write scope】仅：本卡、Draft ADR-0121、Draft T2.2 spec、ADR 登记表、Stage 2、PLAN、README、LEDGER
【铁律】契约先行；capability 精确闭集；无静默失败；证据不得伪造；不扩大到 production
【禁止】不改代码/测试/Adapter JSON/依赖/schema；不启动真实 Excel；不开放 tools/ToolBus/assembly
【验收】adr-index、card-check、docscan、refscan、hygiene、check-ledger、fmt、diff-check
【依赖】TASK-470 Done；ADR-0107/0108/0111/0113/0117/0118/0120 Accepted
【疑问】无；全部 additive 提案均保持 Draft，等待人类裁决
```

### 2. 实际改动文件

- `tasks/TASK-471-excel-t22-production-tool-host-client-contract.md`
- `docs/adr/0121-excel-t22-production-tool-host-client.draft.md`
- `docs/spec/excel-t22-production-tool-host-client.draft.md`
- `docs/adr/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

未修改 `crates/**`、`apps/**`、`adapters/**`、`protocol/**`、测试、依赖、
`Cargo.toml`/`Cargo.lock` 或 production surface。

### 3. 验收输出摘要

- `cargo run -q -p xtask -- adr-index`：`scanned_files=110`，`0 error(s), 0 warning(s)`，
  PASSED；ADR-0121 已登记，下一可用编号为 0122。
- `cargo run -q -p xtask -- card-check`：`scanned_files=374`，
  `0 error(s), 765 warning(s)`，PASSED；warning 均为既有卡/计划记录区基线。
- `cargo run -q -p xtask -- docscan`：`scanned_files=880`，
  `0 error(s), 183 warning(s)`，PASSED；新增文档无破表。
- `cargo run -q -p xtask -- refscan`：`scanned_files=1531`，
  `0 error(s), 0 warning(s)`，PASSED。
- `cargo run -q -p xtask -- hygiene`：`scanned_files=605`，
  `0 error(s), 312 warning(s)`，PASSED；无新增结构性错误。
- `cargo run -q -p xtask -- check-ledger`：`plan_date=2026-12-18`、
  `ledger_last_date=2026-12-18`、`current_stage=阶段 2`，0 error / 0 warning，PASSED。
- `cargo fmt --all --check`：exit 0。
- `git diff --check`：exit 0。

### 4. DoD 逐条核对

- [x] Draft ADR-0121 冻结两个 T2.2 Tool 的精确 surface、risk/approval、
  postcondition、rollback coverage 与模型输出投影。
- [x] Draft spec 冻结 Host client 显式注入、固定 launch、pipe、deadline、identity
  与 task-end 顺序。
- [x] Runtime L1 anchor shadow 与 helper transaction shadow 的边界、验证和 rollback
  顺序明确且不新增公开 rollback 语义。
- [x] control/journal v2 的 `finalize_saved`、`shadow_disposition`、
  `save_attempted` latch 与状态机完整。
- [x] recovery 清理矩阵逐 phase 冻结，明确 saved/writing 保留证据且 provider 不删除
  shadow。
- [x] production gate 顺序、当前 wired runtime 真实 crash/hang 验收与最终注册门禁
  明确。
- [x] ADR 登记表、Stage 2、PLAN、README 与 LEDGER 同步。
- [x] 所有验收命令与治理门禁真实通过；未修改产品、测试、依赖、schema 或
  production surface。

### 5. 偏差

- 本实现轮早期的只读调研曾有 `exec_command` 的 `shell` 字段误填为 `bash`；这些调用
  只做读取，均未写文件。后续编辑、门禁、PR/CI 查询与回填全部改用显式 PowerShell。
  本任务 turn 的 rollout audit 快照为
  `powershell=150 / bash=17 / cmd=0 / missing=0 / unknown=0`（`snapshot_complete=false`；
  17 次 bash 均为只读调研，未写文件；后续动作均为 PowerShell，不增加 bash 计数）。

### 6. 更合理做法

- 将 helper 事务 shadow 与 Runtime L1 rollback anchor 明确分层，避免把 helper
  内部 ID 或路径泄漏成公开 rollback recipe。
- 将 saved 崩溃固定为保留证据而非自动恢复，防止 Host 崩溃后的未知提交状态被
  静默覆盖。
- 新增显式 `finalize_saved` 与持久化 `shadow_disposition`，避免 `close` 同时承担
  commit 与 rollback 两种语义。

### 7. 遗留问题

- ADR-0121 仍为 Draft，等待人类裁决；接受前不得进入实现。
- production Host helper client、recovery saved/shadow 支持、真实 current-runtime
  crash/hang 验收与 T2.1 production elevation 仍为后续卡。

### 8. 新增长期记忆

- 无。未修改 `docs/memory/*` 或 `MEMORY.md`。

### 9. 给审阅者的关注点

- 是否接受 T2.2 仅暴露 `excel.workbook.open_writable` 与
  `excel.range.write_and_save` 两个 Tool，并禁止 `Saved -> close`。
- 是否接受 Runtime L1 anchor shadow 与 helper transaction shadow 分层，以及在
  saved receipt pre-digest 与 anchor 不一致时立即 helper rollback。
- 是否接受 recovery provider 固定保留 `writing`/`saved` journal+shadow、不自动
  rollback，并要求显式 `shadow_disposition` 后才允许 terminal family 清理。

### 10. Done evidence（2026-12-18）

- implementation PR：[#1149](https://github.com/snofin18/ai-assistant/pull/1149)，
  checks 22/22 completed（21 success + 1 skipped，0 failed；push run
  `50717623883`、pull_request run `50717649982`）。
- merge：`add8ecfcff05c00ed5a9facc3dd304934dd06ca2` at `2026-12-21T03:12:34Z`。
- post-merge main CI：`50719529979` success（10 success + 1 skipped，0 failed）。
- 合并内容：Draft ADR-0121、Draft T2.2 production Tool/Host helper-client spec、
  TASK-471、ADR 登记表（下一编号 0122）、Stage 2、PLAN、README、LEDGER。
- 本地门禁：`adr-index`、`card-check`、`docscan`、`refscan`、`hygiene`、
  `check-ledger`、`cargo fmt --all --check`、`git diff --check` 全部通过。
- 未修改产品代码、测试、依赖、`Cargo.toml`/`Cargo.lock`、schema、公共 API、
  `tools.json`、rollback recipe、ToolBus 或 production assembly，未启动真实 Excel。
- rollout audit 快照：`powershell=150 / bash=17 / cmd=0 / missing=0 / unknown=0`；
  17 次 bash 全部为只读调研且未写入任何文件，后续实现、CI 与回填均使用显式 PowerShell。
- 本小节不递归记录自己的 backfill PR。
