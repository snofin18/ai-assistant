# Excel production gate readiness re-audit

日期：2026-12-29
基线：`27bc65c3890bb5cee5311024327deb68a8450de7`（`main`，PR #1215 合并后）
范围：TASK-482 只读 production gate 复审计；本报告取代 TASK-470 的 2026-12-18 旧基线，
不构成 production wiring、Tool surface 或 Adapter pack 授权。

## 1. 结论

**当前仍为 NO-GO。**

`adapters/com.microsoft.excel/tools/tools.json`、`rollback/recipes.json`、Excel ToolBus
注册、production `AdapterKind::Excel` 与 Host recovery assembly 必须继续关闭。

TASK-470 之后已经完成的关键工作：

- ADR-0121 与 T2.2 production spec 已由 TASK-472 转为 Accepted；
- TASK-473 完成私有 helper v2 control/journal、`finalize_saved` 与
  `shadow_disposition`；
- TASK-474 完成 production-private `ExcelSaveHelperClient` 与 supervisor；
- TASK-475 完成显式 roots 的 `WindowsRecoveryProvider` v2 与 D8 清理矩阵；
- TASK-476 完成 agent-core private writable registry、两个 handler、Runtime L1
  anchor 与两阶段 task-end；
- TASK-477/478 完成 Windows concrete helper-port 与 binary-private
  `WindowsExcelT22WiredRuntime`；
- TASK-480 在 wired runtime 上通过 8 个真实 Excel/COM 单次场景，并修复跨域
  fingerprint、abort 清理顺序、helper-kill stdin EOF 与离线 drift 注入缺陷；
- TASK-481 在 test-only T2.1 路径上通过四只读 Tool 的真实单次 1/1 与 10/10，
  并修复相对/绝对 cell 坐标映射与 shape 校验。

但这些进展仍不等于 production gate 已完成。当前阻塞为：

1. 当前 wired runtime 尚未提交 spec §9 要求的 `finalize_saved` 10/10、
   `rollback` 10/10，以及 `writing` 阶段的 Host kill/restart 与 helper crash 证据；
2. T2.1 四只读 Tool 仍是 `#[cfg(test)]`，TASK-481 不构成 production elevation；
3. production Host 仍无 `AdapterKind::Excel`、Excel helper client 与 recovery
   composition-root wiring，production CLI 仍调用无 recovery 的装配入口；
4. 最终 adapter pack、ToolBus 与 rollback recipe 尚未解禁，只能在全部前置 gate 与
   独立 review 完成后另开卡。

## 2. 契约依据

- `docs/adr/0121-excel-t22-production-tool-host-client.md` D9：
  固定实施顺序为 helper v2、Windows client/supervisor 与 recovery、agent-core
  private writable registry/handlers、当前 wired runtime 真实验收、T2.1 production
  elevation、最后填写 `tools.json`/`rollback/recipes.json` 并注册 ToolBus。
- `docs/spec/excel-t22-production-tool-host-client.md` §9：
  明确要求当前 wired runtime 上的单次与 10/10 `finalize_saved`、单次与 10/10
  `rollback`、`writing` 与 `saved` 状态的 Host kill/restart 与 helper crash、
  Open/Close/Quit hang、incident 证据保留、用户文件不被隐式覆盖、最终
  `EXCEL.EXE=0`、T2.1 production elevation 与独立 review no P0-P2。
- `docs/spec/excel-t22-production-save-workflow.md` §9/§10：
  再次要求真实单次与 10/10 save/restore、Host/helper crash、Open/Close/Quit hang、
  `EXCEL.EXE=0` 与完整日志证据；production gate 前 `tools.json`、ToolBus、
  rollback recipe 与 assembly 零注册。

## 3. 证据分层

| 证据 | 已证明内容 | 可以计入的 gate | 不能替代的内容 |
|---|---|---|---|
| TASK-468/469 direct helper acceptance | 直接启动 `assistant-excel-save-helper` 的真实单次与 10/10 scalar save/rollback | helper 本体与正常 save/restore 证据 | 当前 Host wired runtime；不能替代 TASK-480 的 wired 10/10 |
| TASK-480 wired runtime acceptance | 当前 `WindowsExcelT22WiredRuntime` 的 8 个真实单次场景：`finalize_saved`、`rollback`、`open_timeout`、`close_timeout`、`quit_timeout`、`host_kill_saved`、`helper_kill_saved`、`rollback_failure_incident` | G6 的部分单次成功、saved 状态 crash/recovery、timeout/incident/进程收敛证据 | 尚未覆盖的 wired 10/10 与 `writing` 状态 crash；不能把 TASK-469 的 direct-helper 10/10 移用过来 |
| TASK-481 T2.1 real COM acceptance | 当前 test-only T2.1 四只读 Tool 的真实单次 1/1 与 10/10；文件 mtime/SHA-256 不变、最终 `EXCEL.EXE=0` | T2.1 私有实现的真实验收证据 | production module graph、production registry、production assembly 或 Excel ToolBus 注册；不能替代 production elevation |
| 当前 production surface | `tools.json` 与 `rollback/recipes.json` 为空；adapter validator 0 工具、0 recipe | Only closure compliance | 任何 production readiness；保持关闭是正确状态 |

## 4. G1-G9 Gate 矩阵

| Gate | 要求 | 当前证据 | 结论 |
|---|---|---|---|
| G1 | ADR-0121 / production spec Accepted，且 D9 顺序明确 | TASK-472 Accepted；ADR-0121 D9 与 spec §9 已冻结；TASK-473-478 已完成前 3 步私有实现 | **PASS** |
| G2 | Helper v2 control/journal、`finalize_saved`、`shadow_disposition` 与负测 | TASK-473 已完成；`Saved -> rollback\|finalize_saved` 固定，`Saved -> close` 禁止 | **PASS（私有实现）** |
| G3 | Windows helper client/supervisor、显式 roots/identity/timeout 回收 | TASK-474 已完成；production-private doc-hidden client、单 active helper、单 in-flight、固定失败回收 | **PASS（私有实现）** |
| G4 | Recovery provider v2、saved receipt/shadow 校验与 D8 清理矩阵 | TASK-475 已完成；显式 canonical journal/shadow roots，`writing/saved` 保留证据，provider 不删除 shadow | **PASS（私有实现）** |
| G5 | agent-core private writable registry/handlers、Runtime L1 anchor 与 task-end | TASK-476 已完成；单 active writable session、opaque token、receipt 校验、两阶段 task-end | **PASS（私有实现）** |
| G6 | 当前 wired runtime 上完成 spec §9 真实 Excel/COM 验收 | TASK-480 已完成 8/8 单次场景，包含单次 `finalize_saved`、单次 `rollback`、Open/Close/Quit timeout、Host kill saved、helper kill saved 与 rollback failure incident；但无 `finalize_saved` 10/10、无 `rollback` 10/10，且无 `writing` 状态 Host kill/restart 或 helper crash | **BLOCKED / PARTIAL** |
| G7 | T2.1 four read Tool production elevation 与当前 runtime 单次/重复收敛 | `apps/agent-core/src/lib.rs:32-34` 仍为 `#[cfg(test)] pub mod excel_t21`；`AdapterKind` 与 production registry 无 Excel；TASK-481 真实单次/10/10 只在 test-only 路径上通过 | **BLOCKED** |
| G8 | production assembly / composition root 启用 Excel helper client 与 recovery | `apps/agent-core/src/production.rs:85-90` 的 `AdapterKind` 只有 `Notepad`、`Paint`；`production.rs:422`/`:450` 仅匹配两类；`main.rs:207` usage 仍为 `notepad\|paint`，`main.rs:379-394` 的 parser/default root 只支持两类，`main.rs:434` 仍调用 `assemble_production_host`，未调用已存在的 `assemble_production_host_with_recovery` | **BLOCKED** |
| G9 | 最终 adapter pack、rollback recipe、ToolBus、production smoke 与独立 review | `adapters/com.microsoft.excel/tools/tools.json` 为 `tools: []`，`rollback/recipes.json` 为 `recipes: []`；adapter validator 通过但报告 `tools=0 recipes=0`；production composition root 与最终 adapter pack 尚不存在，独立 review 不能开始 | **BLOCKED（关闭态 PASS）** |

### 4.1 ADR-0121 D9 实施顺序核对

| D9 步骤 | 要求 | 当前状态 |
|---|---|---|
| 1 | v2 helper control/journal、`finalize_saved`、`shadow_disposition` | **PASS**（TASK-473） |
| 2 | Windows production helper client/supervisor、显式 roots 与 recovery | **PASS（私有实现）**（TASK-474/475） |
| 3 | agent-core private writable registry/handlers、Runtime L1 anchor 与 task-end | **PASS（私有实现）**（TASK-476/477/478） |
| 4 | 当前 wired runtime 的仓库内真实 crash/hang 验收 | **PARTIAL / BLOCKED**（TASK-480 8 个单次场景；缺 wired 10/10 与 `writing` crash） |
| 5 | T2.1 four read Tool production elevation 与当前 runtime 单次/重复验收 | **BLOCKED**（`excel_t21` 仍 test-only；TASK-481 不是 elevation） |
| 6 | 填写 `tools.json`、`rollback/recipes.json`、注册 ToolBus 与 production smoke | **BLOCKED**（必须等 G1-G8 全部满足；当前保持空） |

## 5. Findings

### P0

无。未发现与 ADR-0121/spec 直接冲突的 production 放行动作；production surface 当前处于正确关闭态。

### P1

**F1：production Host 仍没有 Excel helper client / recovery wiring。**

- `AdapterKind` 只有 `Notepad` 与 `Paint`；
- `load_production_assets` 的 match 没有 Excel 分支；
- production CLI 仍调用 `assemble_production_host`，而
  `assemble_production_host_with_recovery` 只在库 API 中存在，未被 `run_production`
  使用；
- `excel_t22_runtime` 目前是 binary-private 的 wired runtime/验收路径，不是
  production `AdapterKind::Excel` 装配。

影响：即使填入 `tools.json`，production Host 也没有路径启动/认证/控制 Excel
helper、执行 recovery 或按 task-end disposition 收口。

**F2：当前 wired runtime 真实验收仍缺 spec §9 的重复与 `writing` 崩溃覆盖。**

- TASK-480 的 8 个入口均为单次场景；没有 wired 路径的 `finalize_saved` 10/10 或
  `rollback` 10/10；
- `host_kill_saved` 与 `helper_kill_saved` 只覆盖 `saved` 状态，没有覆盖
  `writing` 状态下的 Host kill/restart 与 helper crash；
- TASK-469 的 direct-helper 10/10 与 TASK-481 的 T2.1 10/10 都不能替代上述证据。

影响：无法证明所有 gate 所需的重复成功率和 `writing` 失败证据；production
assembly 必须继续 NO-GO。

**F3：T2.1 production elevation 尚未实现。**

- `apps/agent-core/src/lib.rs:32-34` 的 `excel_t21` 仍整体位于 `#[cfg(test)]`；
- TASK-481 的真实单次 1/1 与 10/10 是对私有 test-only 模块的验收；
- 当前 production module graph、adapter registry 与 assembly 没有四只读 Tool 的
  production 入口。

影响：T2.1 不能进入 `tools.json` 或 ToolBus；“真实 10/10 通过”不能被写成
production 已开放。

### P2

**F4：最终 adapter pack 与 ToolBus 仍按契约关闭。**

- Excel `tools.json` 为 `tools: []`；
- Excel `rollback/recipes.json` 为 `recipes: []`；
- `adapter-validate` 与 Python pack validator 均通过，但报告 `tools=0 recipes=0`；
- 没有模型可见 `excel.*` Tool 或 ToolBus 注册。

影响：这是当前正确 stop state，不是缺陷；后续卡不得提前用空/占位 Tool 代替实现和验收。

**F5：production composition root 与最终 adapter pack 还没有独立 review 对象。**

- TASK-473-478 的私有实现卡已有 review 记录；
- 由于 production `AdapterKind::Excel`、helper client/recovery wiring 与最终 pack
  尚未实现，production 级独立 review 尚不能成立；
- 私有实现 review 不能替代最终 production gate review。

影响：G9 不能判定为完成。

### P3

**F6：TASK-470 的 2026-12-18 审计已不是当前基线。**

- TASK-470 之后新增了 ADR-0121、helper v2/client/recovery、wired runtime、
  TASK-480 与 TASK-481 证据；
- 但 production gate 结论仍为 NO-GO，阻塞项已从“缺契约与实现”收敛为
  “缺 wired 10/10/`writing` 验收、T2.1 elevation、production wiring 与最终
  adapter pack”。

影响：后续决策应引用本报告，不得继续把 TASK-470 的旧证据清单当成当前状态。

## 6. 只读验证

本次审计未启动真实 Excel/COM，未修改产品、测试、依赖、schema、Adapter JSON、
`tools.json`、rollback recipe、ToolBus 或 assembly。

实际命令与输出：

- `cargo test -p assistant-agent-core --lib excel_t21_acceptance -- --list`
  -> `2 tests, 0 benchmarks`，列出
  `test_windows_excel_t21_real_read_acceptance_single` 与
  `test_windows_excel_t21_real_read_acceptance_ten_cycles`。
- `cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime -- --list --ignored`
  -> `8 tests, 0 benchmarks`，列出
  `helper_kill_saved`、`host_kill_saved`、`rollback_failure_incident`、
  `close_timeout`、`finalize_saved`、`open_timeout`、`quit_timeout`、`rollback`；
  没有 `finalize_saved` 10/10、`rollback` 10/10 或 `writing` crash 入口。
- `cargo run -q -p xtask -- adapter-validate adapters/com.microsoft.excel --report-only`
  -> `scanned_files=7`、`0 error(s), 0 warning(s)`、`PASSED`。
- `python adapters/com.microsoft.excel/tests/validate_adapter_pack.py`
  -> `PASSED: app_id=com.microsoft.excel targets=2 tools=0 recipes=0 interrupts=6 probe_status=provisional`。

## 7. 下一张卡顺序建议

以下均为后续卡建议，本次审计不创建或执行它们：

1. **先补齐当前 wired runtime 的 spec §9 真实验收**：增加仓库内默认 ignored 的
   wired-runtime `finalize_saved` 10/10、`rollback` 10/10，以及 `writing` 状态
   Host kill/restart 与 helper crash 场景；保留 `EXCEL.EXE=0`、journal/shadow
   incident、用户文件不被隐式覆盖证据；不修改 production surface。
2. **再做 T2.1 four read Tool production elevation**：先冻结可进入 production
   module graph / registry 的边界，再把 `excel_t21` 从 `#[cfg(test)]` 提升并完成
   当前 runtime 单次/重复收敛验收；在此之前保持 T2.1 Tool 不在 `tools.json`。
3. **再做 production composition root wiring**：新增 `AdapterKind::Excel`、
   production-private helper client 与 `WindowsRecoveryProvider` 显式注入，修正
   production CLI 的无 recovery 装配入口；继续保持 `tools.json`、rollback recipe、
   ToolBus 为空。
4. **独立 review production wiring**：覆盖 AdapterKind、client/recovery 注入、
   startup/task-end/shutdown、错误映射与资源回收，要求 no P0-P2。
5. **最后才做最终 adapter pack / ToolBus 卡**：填写 T2.1/T2.2 的
   `tools.json`、`rollback/recipes.json`，启用 `AdapterKind::Excel` 对应 surface，
   注册 ToolBus，并完成真实 production smoke。

## 8. Stop Conditions

- 在 G6 未满足 wired 10/10 与 `writing` 崩溃证据前，不得进入 production assembly
  放行或填写最终 adapter pack。
- 在 G7 未完成 T2.1 production elevation 前，不得把 TASK-481 的 test-only 10/10
  写成 production 验收。
- 在 G8 未完成 `AdapterKind::Excel`、helper client 与 recovery wiring 前，不得让
  production CLI 启动 Excel helper 或注册模型可见 `excel.*` Tool。
- 任何情况下都不得用 TASK-469 direct-helper 证据、TASK-444 旧证据、
  `target/task444-harness` 或 test-only `#[path]` supervisor 冒充当前 wired runtime
  的 production gate 证据。

## 9. Closeout evidence

- TASK-482 实现 PR [#1216](https://github.com/snofin18/ai-assistant/pull/1216)：
  base `main`，head `b38f92c48b85282423187b8bb5f987484f7030db`；checks
  22/22 completed（21 success + 1 skipped，0 failed），`MERGEABLE`、
  `mergeStateStatus=CLEAN`。
- merge `2b85a042663aa633403c39875bb249cc49cbcd83` at
  `2026-12-29T07:26:20Z`；post-merge `main` CI run `52472765113` completed
  success（10 success + 1 skipped，0 failed）。
- 复审计结论保持 **NO-GO**；本 closeout 只完成治理文档回填，不改变 G6/G7/G8/G9
  的阻塞状态，也不授权修改 `tools.json`、rollback recipe、ToolBus、Adapter
  JSON、production assembly 或产品代码。
