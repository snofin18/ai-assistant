# ADR-0114: Excel save-helper phase-specific identity journal

状态：**Accepted**（2026-12-01 人类要求按优化项裁决 `DRIFT-426-1`）
日期：2026-12-01
Clarifies：ADR-0113
Supersedes：—
Superseded by：—
关联：TASK-424、TASK-425、TASK-426、TASK-427
落点：`docs/spec/excel-t22-production-save-workflow.md`

## 背景

TASK-424 的 control journal 在 `starting/open` 阶段发布 phase，但此时 helper
尚未创建或完成验证 Excel，无法提供完整 Excel identity。TASK-425 的 recovery
parser 却要求 `excel_identity` 与 `workbook_path` 在所有 phase 都存在，导致两份
test-only contract 无法直接组合。该冲突登记为 `DRIFT-426-1`。

直接放宽 parser 会把“尚未验证 Excel”误当成“没有 Excel”，恢复时可能漏掉真实
owned process；拆成两套 journal 又会让同一 session 的状态、上限和恢复顺序需要
双写协调。

## 决策

采用**单一 journal family + phase-specific exact requiredness**。

### D1：保留单一 journal schema

control 与 recovery 使用同一份 durable journal schema。每个 session 仍只有一个
journal family，最多 8 个活动文件；不新增第二套 journal、双写或独立限额。

### D2：固定字段集合

每条 journal 都必须包含：

```text
schema_version
request_id
task_id
session_id
helper_identity
excel_identity
workbook_path
phase
created_at_utc
deadline_utc
result_summary
```

- `request_id` 必须有界、ASCII 标识符格式合法，并进入 durable schema；
- `workbook_path` 在所有 phase 必填，必须是本地绝对 `.xlsx` 路径；
- `helper_identity` 在所有 phase 必须有完整 helper PID、creation FILETIME、
  executable path 与 pipe nonce 的受信绑定；
- `excel_identity` 使用同一个字段承载 object 或 `null`，不通过缺字段表达状态。

### D3：phase-specific Excel identity

| phase | `excel_identity` |
|---|---|
| `starting` | 允许 `null` 或完整 object |
| `open` | 允许 `null` 或完整 object |
| `writing` | 必须为完整 object |
| `saved` | 必须为完整 object |
| `closing` | 必须为完整 object |
| `terminal` | 必须为完整 object |

`starting/open` 的 `null` 只表示“Excel 尚未完成身份验证”，不表示“没有 owned
Excel”。`open_writable` 成功时必须携带与 `start_session` 相同的 workbook path
和完整 Excel identity；只有成功持久化 `writing` phase 后才进入可写状态。

### D4：恢复动作

- `excel_identity=null` 时永远不得终止任何 Excel 进程；
- helper 仍匹配时返回 `WaitForHelper`，不得清理 journal 或 Excel；
- helper 缺失、身份不匹配或访问拒绝时返回 `Incident`，保留 journal 交人工处理；
- 只有 `excel_identity` 非空且 helper 已退出、Excel 完整 identity 匹配时，才允许
  `TerminateExcel`；
- helper 与 Excel 都确认不存在时才允许 `RemoveJournal`。

### D5：上限与错误

- UTF-8、字段、路径、request id、payload 与 8 文件上限继续保持硬边界；
- 未知字段、重复键、未知 phase、`starting/open` 以外出现 `null` Excel identity、
  路径漂移、deadline 过期或 identity 缺字段一律 fail-closed；
- 不得用默认 PID、默认路径、空对象或“尚未实现”占位值掩盖缺字段。

### D6：production gate 不变

本 ADR 只解决私有 journal contract。production Host/helper control loop、真实
Host/helper crash acceptance、Excel/COM save、ToolBus、`tools.json`、rollback
recipe 与 assembly 仍按 ADR-0113 D6 保持关闭，需独立实现卡和人类在场验收。

## 拒绝方案

- **双 journal family**：需要双写、双时限和跨文件事务，失败路径不可证明原子；
- **延后到 Excel identity 可用后再写 journal**：Create/Open 前 Host/helper crash
  将没有 durable 证据；
- **放宽 recovery parser 接受缺字段**：无法区分旧 schema、损坏记录与合法早期
  phase；
- **用 null 表示没有 Excel**：会诱导 recovery 删除 journal 或跳过真实 owned
  process 检查。

## 影响

- `starting/open` 可以安全记录“Excel identity 尚未可得”；
- recovery 明确区分 missing identity 与 identity mismatch；
- request id、workbook path 与 phase 可在同一 journal 中关联；
- 不改变公共 API、protocol schema、ErrorCode、依赖或 production Tool surface。

## 验证

TASK-427 必须先通过 test-only control/recovery 正负测试：

- `starting/open` 的 null identity 可 round-trip；
- `writing/saved/closing/terminal` 的 null identity 全部拒绝；
- request id / workbook path 缺失、漂移或超界全部拒绝；
- null identity 在 helper live/missing/mismatch/access-denied 路径均不产生 Excel
  kill；
- `cargo fmt`、`cargo clippy`、workspace/doctest、Linux/macOS target clippy、
  xtask 门禁与 `cargo deny` 全绿。
