# TASK-448 Automation model inheritance from creator session

- 状态：**Done**
- 阶段：Cross-stage automation governance

---

## write scope

- `tasks/TASK-448-automation-model-inheritance.md`
- `docs/adr/0119-automation-model-inheritance.md`
- `docs/adr/README.md`
- `docs/automation-charter.md`
- `docs/automations/codex-automations-operations.md`
- `docs/memory/decisions.md`
- `docs/memory/facts.md`
- `MEMORY.md`
- `LEDGER.md`
- `PLAN.md`
- `README.md`
- `plans/stage-2-excel.md`

## 目标

把“automation 使用建立它的会话当前模型”固化为 Accepted 规则，并同步可执行创建流程。

## In scope

- ADR-0119 Accepted。
- 创建流程要求读取当前 thread 的 `model` 原值。
- `automation_update` 必须显式传入该值，建后核对持久化结果。
- 当前会话无法读取模型时 fail-closed。
- 同步 charter、operations manual、decisions/facts、MEMORY 与状态文件。

## Out of scope

- 不修改应用默认模型或 `~/.codex/config.toml`。
- 不创建、更新或删除任何现有 automation。
- 不修改 `automation_update` 工具 schema。
- 不调查或修复 upstream `429`。
- 不追溯重写历史 automation 的 model。

## 必须遵守

1. 模型来源只能是创建 automation 的当前人类 thread 元数据。
2. 不允许省略 `model` 并使用应用默认值。
3. 不允许用 config、provider fallback、历史示例或猜测替代。
4. 持久化后的 `model` 必须与创建前捕获值逐字一致。
5. 读取失败或不一致必须 fail-closed。
6. 不在文档中写秘密或 provider 凭据。

## 验收

```powershell
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- refscan
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-ledger
git diff --check
```

预期：ADR-0119 Accepted、next-number 0120；charter/manual 明确要求继承当前
`thread.model`；memory 计数与实际一致；既有 automation 不被修改。

## DoD

- [ ] ADR-0119、registry、decisions 均为 Accepted/已登记。
- [ ] charter 与 operations manual 写明三步流程和 fail-closed 条件。
- [ ] facts 记录当前 thread model 的机器可读来源。
- [ ] 所有门禁、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0029、ADR-0046 Accepted。
- 人类 2026-12-09 明确要求模型继承创建会话。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-448 Automation model inheritance
【目标】automation 的 model 必须继承建立它的当前人类 thread
【write scope】仅：本卡、ADR-0119/README、charter、operations、decisions/facts、MEMORY、LEDGER、PLAN、README、Stage 2
【铁律】契约先行；不可信输入先校验；创建后 postcondition；不静默回退；不改工具 schema
【禁止】不改应用默认模型/config；不创建/改/删 automation；不修复 429；不追溯历史
【验收】ADR/memory/card/doc/ref/hygiene/ledger/diff gates
【依赖】ADR-0029/0046 Accepted；人类 2026-12-09 明确要求
【疑问】无
```

### 2. 实际修改

- 新增 ADR-0119，并同步 registry/decisions。
- 当前 thread 元数据示例为 `ccs-qianwenai/deepseek-v4.1-flash-1017`。
- charter 与 operations manual 增加“读取当前 thread model、显式传入、建后核对”流程。
- 旧“从 config.toml 取 model”规范被替换。
- 未修改任何现有 automation，也未修改应用默认模型。

### 3. 验收记录

- `adr-index`：108 files，0E/0W，PASSED。
- `memory-counts`：10 files，0E/1W（既有 paint archive 警告），PASSED。
- `card-check`：351 files，0E/639W，PASSED。
- `docscan`：822 files，0E/183W，PASSED。
- `refscan`：1431 files，0E/0W，PASSED。
- `hygiene`：563 files，0E/286W，PASSED。
- `check-ledger`：0E/0W，PASSED。
- `git diff --check` clean。
- implementation PR：#1009。
- TASK-449 合并后重新运行 `cargo deny check`：PASSED；此前的 yanked
  `serde_derive 1.0.229` 阻塞已解除。
- rebased 到包含 TASK-449 的 main 后，`fmt`、`adr-index`、`memory-counts`、
  `card-check`、`docscan`、`refscan`、`hygiene`、`check-ledger`、
  `verify-schemas`、`codegen --check` 均 PASSED。
- implementation PR #1009 checks 11/11 success；merge
  `271f37b1b6c60e7b9cbea0b79235d91f8369df48`；post-merge main CI
  `48217939661` success（10 success + 1 skipped）。

### 4. DoD 核对

- [x] ADR-0119、registry、decisions 已完成。
- [x] charter 与 operations manual 已写明三步流程和 fail-closed 条件。
- [x] facts 已记录机器可读来源。
- [x] 全部门禁、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 最终严格 audit：`bash=48 / cmd=0 / missing=0 / unknown=0`。其中绝大多数是
  只读查询、差异检查或状态读取；有一次 `commit --amend` + `push` 发布命令误用
  Bash。没有把产品门禁、真实 GUI 或未执行内容写成通过；audit 后改用 PowerShell。

### 6. 新增长期记忆

- ADR-0119 Accepted；当前 thread model 是 automation model 的唯一创建来源。

### 7. 遗留问题与下一步

- 合并后，新建 automation 时必须执行建后持久化核对。
- 后续批次创建时先读取当前 thread 的完整 `model`，同一批次所有槽位共用该
  快照，并逐字核对 `automation.toml` / `codex.db`。
- 下一张为 helper-owned Excel `open_writable` 实现卡；TASK-444 继续保持
  Blocked，直到实现与人类在场 crash acceptance 完成。

### 8. 外部证据

- implementation PR：#1009。
- TASK-449 / PR #1010 已解除 `PL-122`；本分支随后重跑 `cargo deny` 与全部
  docs/governance gates。
- implementation PR #1009 checks 11/11 success；merge
  `271f37b1b6c60e7b9cbea0b79235d91f8369df48`；post-merge main CI
  `48217939661` success。
- 本 Done evidence PR 只追加状态与证据，不递归记录自身 merge hash。

### 9. 给审阅者的关注点

- 是否仍存在从 config/default/历史值取 model 的旁路。
- 创建后是否逐字比较持久化 `model`。
- 读取失败时是否 fail-closed 而不是继续创建。
