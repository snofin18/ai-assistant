# ADR-0119: Automation model inherits the creator session model

状态：**Accepted（2026-12-09 人类明确要求）**　日期：2026-12-09
Clarifies：ADR-0029、ADR-0046
Supersedes：—
Superseded by：—
关联：TASK-448
落点：`docs/automation-charter.md` §11.13、`docs/automations/codex-automations-operations.md` §4.1.e

## 背景

`automation_update(mode = "create")` 要求显式提供 `model`。旧操作手册把
`~/.codex/config.toml` 的 `model` 当作填值来源，这会把“建立 automation 的人类会话”
与实际执行 automation 的模型解耦；历史示例中的普通 slug、应用默认值和配置默认值
也都可能在模型路由变化后指向错误目标。

2026-12-09 人类明确要求：**每次建立 automation 时，必须使用建立它们的会话当前
使用的模型，而不是应用默认模型、配置默认模型或历史硬编码。**

当前 thread 元数据可以直接给出完整机器值。例如本次创建规则的会话返回
`ccs-qianwenai/deepseek-v4.1-flash-1017`。这是该会话当时的模型标识，不能被无条件
写进其他会话作为固定常量。

## 决策

**Automation 的 `model` 必须从创建它的当前人类 thread 元数据原样继承。**

### D1：唯一允许的来源

创建 automation 前，执行者必须读取**当前会话/thread** 的模型元数据，例如调用
`read_thread(includeTurns = false)` 并读取返回的 `thread.model`。

该值就是本次创建的唯一模型来源，必须原样保留 provider qualification、版本后缀和
大小写，不得截断成“更常见的模型名”。

### D2：创建调用必须显式传入

调用 `automation_update(mode = "create")` 时：

1. `model` 必须显式等于 D1 捕获的字符串；
2. 不得省略 `model` 让应用选择默认值；
3. 不得从 `~/.codex/config.toml`、provider fallback、历史 automation 或文档示例
   推断模型；
4. 不得把普通 slug、别名或个人习惯写法替代完整 thread model。

### D3：读取失败即 fail-closed

如果当前 thread 模型为空、读取失败、返回多个互相冲突的值，或执行者无法证明该值
属于**建立 automation 的会话**，则不得创建 automation。必须记录失败原因并请求
人类处理，不得猜测或回退默认模型。

### D4：建后必须核对

创建成功后必须读取持久化结果，例如：

- `~/.codex/automations/<id>/automation.toml` 的 `model`；
- 或 `$CODEX_HOME/sqlite/codex.db` 的 `automations.model`。

持久化值必须与 D1 捕获值逐字相等。不一致时不得保留该 automation；必须执行
受控 update 或 delete 后重建，并把差异记录为 drift。

### D5：批次使用同一会话快照

同一人类消息建立一个批次时，所有槽位必须使用同一个 D1 捕获值。不得在批次中途
重新猜模型，也不得因为历史槽位使用过别的值而混用。

### D6：更新与重建

- 仅修改 prompt / schedule 的 update 应保留该 automation 建立时的 `model`，除非
  人类明确要求换模型。
- delete + recreate、因不一致而重建、或新建替代 automation 时，使用**当前执行会话**
  的 `thread.model`，因为此时该会话就是新的建立者。
- 本 ADR 不追溯改写既有 automation；迁移需要人类明确指令。

### D7：不推断故障因果

本 ADR 只规定模型选择来源。2026-12-08 五个槽位的 upstream `429` 与错误模型值
是否因果相关尚未验证；不得把本规则写成已经解决该 429 问题。

## 考虑过的选项

| 选项 | 结论 | 理由 |
|---|---|---|
| A. 从创建会话的 `thread.model` 原样继承 | **采纳** | automation 与建立它的人类会话保持同一模型路由；可机器读取、可建后逐字核对 |
| B. 使用应用或 `config.toml` 默认模型 | 拒绝 | 默认值会漂移，且可能与当前会话实际路由不同 |
| C. 继续硬编码历史 slug / 文档示例 | 拒绝 | alias、provider qualification 和版本后缀可能变化，无法证明与创建会话一致 |
| D. 允许猜测并在失败后重试 | 拒绝 | 违反 fail-closed；会把模型选择错误伪装成普通运行失败 |

## 影响

- 新建 automation 的创建流程必须增加“读取当前 thread model → 显式传入 → 建后核对”
  三步。
- 批次创建时，所有 automation 的 `model` 应完全相同。
- 操作手册中的旧“从 config.toml 取 model”口径失效。
- 不新增依赖、不改 `automation_update` 工具 schema、不改应用默认模型配置。

## 验证

- 建立一个测试或真实 automation 时，创建前记录当前 `thread.model`。
- 检查 `automation_update` 参数中的 `model` 与记录值逐字相等。
- 检查持久化 `automation.toml` / `codex.db` 的 `model` 与记录值逐字相等。
- 故意无法读取 thread model 时，创建流程必须停止而不是 fallback。
- 批次所有槽位的 `model` 必须一致。
