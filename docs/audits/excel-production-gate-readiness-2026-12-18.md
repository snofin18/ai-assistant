# Excel production gate readiness

日期：2026-12-18
基线：`92d14b1af7a3efce940194ba1cf5b64a8a215579`
范围：TASK-470 只读审计；不构成 production wiring 或 Tool surface 授权

## 1. 结论

**当前仍为 NO-GO**：不得填写 `adapters/com.microsoft.excel/tools/tools.json`、
编写 production rollback recipe、把 Excel 接入 production assembly，或向 ToolBus
注册任何 `excel.*` Tool。

已满足的是 T2.2 helper 本体与保存/恢复路径的私有实现和真实验收：

- helper 单次 1/1 与 10/10 真实 Excel/COM `execute_scalar_save` + `rollback`
  已在 TASK-469 由人类在场完成；
- helper fake/journal/IPC、receipt、shadow、rollback、recovery provider 的定向测试
  在当前 `main` 全部通过；
- `WindowsRecoveryProvider`、通用 `RecoveryProvider` 与 recovery-aware Host
  assembly API 已存在。

但仍缺三项结构性前置：

1. **没有 production Excel Host 路径**：`AdapterKind` 只有 Notepad / Paint；
   `apps/agent-core/src` 没有任何地方启动或控制 `assistant-excel-save-helper`；
   helper supervisor 没有进入 platform library module graph。
2. **当前 runtime 没有真实 crash/hang 验收**：TASK-444 的 Host kill / helper crash
   证据早于 TASK-463 runtime wiring 与 TASK-466 rollback runtime wiring，且交付 harness
   只存在于 `target/task444-harness`；TASK-469 只覆盖正常单次/10 次 save/restore。
3. **T2.2 的模型可见 Tool 契约尚不存在**：ADR-0120 只定义 helper control payload
   与 receipt，workflow spec 明确不定义具体 Tool JSON、rollback recipe、ToolBus
   envelope 或 UI 字段；不能从 helper IPC 直接推导 production `tools.json`。

此外，T2.1 的四个只读 Tool 仍为 `#[cfg(test)]` 模块，没有 production Adapter
registry / assembly 分支，也没有通过当前 T2.1 四 Tool 的真机单次与重复收敛验收。

因此下一步应先是契约与 production wiring 卡，而不是直接填写 `tools.json`。

## 2. 契约依据

- `docs/adr/0113-excel-t22-production-save-helper.md` D6（第 68-84 行）：
  production `tools.json`、ToolBus、rollback recipe 与 assembly 在五项 gate 全满足前
  必须保持关闭。
- `docs/adr/0118-excel-helper-owned-open-identity.md` D6/D7（第 116-139 行）：
  helper-owned identity、recovery 语义与 production gate 不变。
- `docs/adr/0120-excel-helper-scalar-save-payload.md`（第 239-248 行）：
  helper crash / Host kill 只处理完整 identity-matched Excel，implementation 与
  production gate 前 production surface 保持关闭。
- `docs/spec/excel-t22-production-save-workflow.md` §1（第 1-18 行）与 §10
  （第 366-375 行）：spec 不定义具体 Tool JSON / rollback recipe / ToolBus envelope；
  只有实现卡、真实崩溃验收、digest/process/incident 证据和独立 review 全完成后，
  才允许另开 production assembly 卡。
- `docs/adr/0108-excel-t21-readonly-tool-contract.md` D10（第 206-214 行）、
  `docs/adr/0110-excel-t21-implementation-order.md`（第 22-41 行）与
  `docs/spec/excel-t21-readonly-workflow.md` §11（第 289-325 行）：
  T2.1 四 Tool 必须先通过真实 COM 单次与重复收敛，才可填写 `tools.json` 与注册
  ToolBus。

## 3. Gate 矩阵

| Gate | 要求 | 当前证据 | 结论 |
|---|---|---|---|
| G1 | ADR/spec Accepted 且实现卡同步 | ADR-0113、0118、0120 与 T2.2 workflow spec 均为 Accepted；TASK-454-466、468、469 Done | **PASS** |
| G2 | helper fake/journal/IPC 负向测试全绿 | `cargo test -p assistant-platform-windows --lib save_helper` = 178 passed；helper binary 7 passed；supervisor binary 26 passed；non-ignored real-acceptance harness 3 passed / 2 ignored；`assistant-ipc local_control` 13 passed | **PASS** |
| G3a | 人类在场真实 COM save/restore（单次 + 10/10） | TASK-469：单次 1/1、10/10；每轮 6 journals、0 shadows、post-save digest 变化、rollback 恢复源 digest、helper exit 0、`EXCEL.EXE=0`；PR #1145 merge `6298b28` | **PASS** |
| G3b | 当前 runtime 的 Host crash、helper crash、Open/Close/Quit hang | TASK-444（merge `b06da09`，2026-12-10）早于 TASK-463（`d66b326`，2026-12-17）与 TASK-466（`b34cdfc`，2026-12-17）；当时 harness 仅在 `target/task444-harness`，且记录的是 helper-owned open / writing 阶段，不是当前 scalar-save/rollback runtime | **BLOCKED** |
| G4 | `EXCEL.EXE=0`、digest、shadow、incident 可复核 | 正常 save/rollback 路径由 TASK-469 覆盖；当前 runtime 的 crash/hang 后 shadow/journal/incident 证据缺失 | **PARTIAL / BLOCKED** |
| G5 | 独立 review no P0-P2 | TASK-463-466、468 的私有实现复审均为 No findings（P0-P3 范围内）；production assembly / Host caller 尚未实现，无法 review | **PASS（私有） / BLOCKED（production）** |
| G6 | production Host 可启动/控制 helper 并接入 recovery | `apps/agent-core/src` 无 `assistant-excel-save-helper` / `WindowsExcelSaveHelperRuntime` 引用；`crates/platform/windows/src/lib.rs` 不导出 `excel_save_helper_supervisor`，该模块只由集成测试 `#[path]` include；`apps/agent-core/src/main.rs:402` 仍调用非 recovery 的 `assemble_production_host` | **BLOCKED** |
| G7 | T2.2 production Tool / rollback / assembly 契约 | T2.2 spec 明确不定义 Tool JSON、rollback recipe、ToolBus envelope；ADR-0120 只冻结 helper control IPC 与 receipt | **CONTRACT_GAP** |
| G8 | T2.1 四只读 Tool production gate | `apps/agent-core/src/lib.rs:32-34` 将 `excel_t21` 整体置于 `#[cfg(test)]`；`AdapterKind` 只有 Notepad/Paint；`excel_t21` 定向测试 116 passed / 1 ignored；没有当前四 Tool 的 production registry 与真机验收 | **BLOCKED** |
| G9 | production surface 保持关闭 | `adapters/com.microsoft.excel/tools/tools.json` 为 `tools: []`，`rollback/recipes.json` 为 `recipes: []`；adapter validator 报告 `tools=0 recipes=0` | **PASS** |

## 4. Findings

### F1（P1）：production Host 没有 Excel save-helper caller

- `apps/agent-core/src/production.rs:85` 的 `AdapterKind` 只有 `Notepad` 与 `Paint`；
  `load_production_assets` 的匹配（`production.rs:422`、`:450`）没有 Excel 分支。
- `apps/agent-core/src` 中搜索不到 `assistant-excel-save-helper` 或
  `WindowsExcelSaveHelperRuntime`。
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs:31` 通过
  `#[path = "../src/excel_save_helper_supervisor.rs"]` 直接 include supervisor；
  `crates/platform/windows/src/lib.rs` 没有导出该模块，production library 不可调用
  `launch_helper`。
- 当前 helper binary 的 runtime 是真实实现
  （`crates/platform/windows/src/bin/assistant-excel-save-helper.rs:211`、
  `:329`、`:368`、`:547`），但只有测试 harness 会启动它。

影响：即使现在填写 `tools.json`，production Host 也没有路径创建 helper 会话、发送
closed control payload、消费 receipt 或触发 task-end recovery。

### F2（P1）：TASK-444 crash/hang 证据不覆盖当前 runtime

- TASK-444 人类在场记录日期为 2026-12-10（`tasks/TASK-444-...md` §11、§13），merge
  `b06da09`；证据显示 helper-owned open 与 `starting/open/writing` journal。
- TASK-463 runtime wiring 于 2026-12-17 merge `d66b326`；TASK-466 rollback runtime
  wiring 于 2026-12-17 merge `b34cdfc`，新增当前 helper binary 的
  open/save/rollback 组合与 rollback terminal 清理路径。
- TASK-444 明记验收 harness 只在 ignored `target/task444-harness`，不在当前仓库；
  当前可重复的真实入口只有 TASK-468/469 的
  `excel_save_helper_real_acceptance.rs`，其 ignored 场景覆盖正常 save/restore。
- TASK-469 通过的 ignored 入口
  （`crates/platform/windows/tests/excel_save_helper_real_acceptance.rs:830`、`:836`）
  不注入 Host kill、helper crash、Open/Close/Quit hang。

影响：不能证明当前 scalar-save/rollback runtime 在 Host 中断、helper 崩溃或
Open/Close/Quit hang 时仍会保留正确 shadow/journal 并完成 identity-matched recovery。

### F3（P1）：T2.2 model-visible Tool 契约缺失

- `docs/spec/excel-t22-production-save-workflow.md:18` 明确写“不定义具体 Tool JSON、
  rollback recipe、ToolBus envelope、数据库 schema 或 UI 字段”。
- ADR-0120 D1/D3 只固定 helper `execute_scalar_save` control payload 与 receipt，
  没有定义模型可见 Tool 名、输入 schema 投影、effect/reversibility/risk/approval、
  rollback coverage 或 ToolBus envelope。
- `adapters/com.microsoft.excel/tools/tools.json` 与 `rollback/recipes.json` 均为空。

影响：直接添加 `tools.json` 会由实现者临时发明公共 Tool/rollback 契约，违反
“契约先行”和漂移触发器 ③/⑩。

### F4（P1）：T2.1 四只读 Tool 仍为 test-only

- `apps/agent-core/src/lib.rs:32-34`：`#[cfg(test)] pub mod excel_t21;`，production
  library graph 不包含 `excel_t21` 或 `excel_t21_tool_handlers`。
- `apps/agent-core/src/production.rs` 没有 `AdapterKind::Excel`，也没有 T2.1
  registry builder；`adapters/com.microsoft.excel/tools/tools.json` 仍为空。
- `cargo test -p assistant-agent-core --lib excel_t21` 为 `116 passed; 0 failed;
  1 ignored`；唯一 ignored 项是需人类选择真实 `.xlsx` 的 private runner cycle 用例。
- 已有 TASK-401/402 真实只读 COM surface 证据与 TASK-403 private mapping，但没有
  当前四个 T2.1 Tool 在 production registry 上的真机单次与重复收敛验收。

影响：T2.1 与 T2.2 都不能进入 production ToolBus；不能只补一个 Excel `tools.json`
而跳过实现与真机 gate。

### F5（P2）：recovery 公共边界已可用，但 production CLI 未启用

- `crates/platform/api/src/lib.rs` 已导出 `RecoveryProvider`；
  `crates/platform/windows/src/lib.rs:79-86` 导出 `WindowsRecoveryProvider`。
- `apps/agent-core/src/production.rs` 提供 `assemble_production_host_with_recovery`
  与 `ProductionHost::release_task_with_recovery`。
- 但 `apps/agent-core/src/main.rs:402` 的 production entrypoint 仍调用
  `assemble_production_host`（无 recovery provider），`rg` 显示
  `assemble_production_host_with_recovery` 只在 integration tests 中使用。

影响：已有 recovery 组件不等于 production Host 启用 recovery；不能把 TASK-443/444
的 API/测试证据当作当前 CLI 已接线。

## 5. 当前测试与验证

本审计在当前 `main` 的同源码树上执行（分支只新增治理文档）：

- `cargo test -p assistant-platform-windows --lib save_helper`：
  `178 passed; 0 failed; 0 ignored`。
- `cargo test -p assistant-platform-windows --test excel_save_helper_binary`：
  `7 passed; 0 failed`。
- `cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary`：
  `26 passed; 0 failed`。
- `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance`：
  `3 passed; 0 failed; 2 ignored`。
- `cargo test -p assistant-ipc --lib local_control`：
  `13 passed; 0 failed`。
- `cargo test -p assistant-agent-core --lib excel_t21`：
  `116 passed; 0 failed; 1 ignored`。
- `cargo run -q -p xtask -- adapter-validate adapters/com.microsoft.excel --report-only`：
  `7` files、`0 error(s), 0 warning(s)`、PASSED。
- `python adapters/com.microsoft.excel/tests/validate_adapter_pack.py`：
  `PASSED: app_id=com.microsoft.excel targets=2 tools=0 recipes=0 interrupts=6
  probe_status=provisional`。
- `cargo fmt --all --check`：exit 0。

这些结果证明 helper 与私有 T2.1 逻辑稳定；**不**证明 production assembly 可开放。

## 6. 推荐下一步

### 第 1 张卡（契约，先做）：Excel T2.2 production Tool + Host helper-client 契约

只写 ADR/spec，不改 production 代码。至少冻结：

- 模型可见 Excel T2.2 Tool 的名称、输入/输出投影、effect/reversibility/risk/approval
  与 `none_readonly` / L1 语义；
- rollback recipe / anchor 与 receipt 的公开形状，避免从 helper control JSON 直接
  暴露 receipt/shadow path；
- production Host 启动 helper、认证 NamedPipe、closed request client、timeout、
  task-end recovery 调用顺序与稳定的 incident/typed error 投影；
- T2.1 四只读 Tool 与 T2.2 save Tool 是否同属一个 `AdapterKind::Excel`，以及
  `tools.json`、task package 与 `rollback/recipes.json` 的最终组成；
- 明确“true crash/hang acceptance 必须在最终 wired runtime 上重跑”。

### 第 2 张卡（实现）：production Host helper client + recovery wiring

在契约 Accepted 后，增加 production `AdapterKind::Excel` / helper launcher /
closed IPC client / `WindowsRecoveryProvider` assembly 路径；仍不写生产
`tools.json`，直到测试和人类在场验收完成。

### 第 3 张卡（人类在场）：当前 wired runtime 的真实 crash/hang 验收

必须覆盖：Host kill（saved 状态有 shadow/journal）、helper crash（saved 状态或
writing 状态）、Open/Close/Quit hang、rollback/cleanup 失败 incident、最终
`EXCEL.EXE=0`、源文件 digest 与 shadow/journal 证据、无孤儿 helper/Excel。
验收 harness 必须是仓库内可重复入口，不得只在 `target/`。

### 第 4 张卡（T2.1 收口）：四只读 Tool production elevation

将 `excel_t21` 从 `#[cfg(test)]` 提升为 production 模块，提供 Excel adapter
registry/assembly 分支，并在人类在场对四个 Tool 完成单次与重复收敛、session /
handle / cleanup 证据后再填写其 `tools.json` 与 rollback recipe。

只有以上 gate 全部通过并完成独立 review 后，才可另开 production adapter pack /
ToolBus registration 卡。

## 7. Stop Conditions

- production `tools.json` 仍为 `[]`，`rollback/recipes.json` 仍为 `[]`。
- 不得在没有 T2.2 Tool 契约时自定义 Tool 名、approval 或 rollback recipe。
- 不得把 TASK-444 的旧 open-phase crash 证据当成当前 TASK-463/466 runtime 的验收。
- 不得把 `target/task444-harness` 或 ignored 手工测试当成可重复 CI 证据。
- 不得在 `apps/agent-core/src` 引入直接 shell/PowerShell/COM 调用；Host 只能经
  closed helper IPC 和 `RecoveryProvider` 边界行动。
- 不得在 recovery provider 缺失时开放 production assembly。
