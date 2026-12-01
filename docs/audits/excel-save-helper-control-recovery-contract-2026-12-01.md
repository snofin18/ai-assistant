# Excel save-helper control/recovery journal contract audit

状态：**Resolved**（`DRIFT-426-1` 已由 ADR-0114 / TASK-427 裁决）
日期：2026-11-30 automation run-date（2026-12-01 05:00 slot）
关联：ADR-0113、ADR-0114、TASK-422、TASK-423、TASK-424、TASK-425、TASK-426、TASK-427

## 1. 结论

TASK-424 的 control phase journal 与 TASK-425 的 recovery journal parser 当前不是同一份
exact-field schema：

- TASK-424 每个 phase 文件写 `helper_identity`，但不写 `excel_identity` 和
  `workbook_path`。
- TASK-425 recovery parser 的 exact field 集要求 `helper_identity`、`excel_identity` 和
  `workbook_path` 三项全部存在。
- TASK-424 在 `start_session` 请求成功后同时发布 `starting` 与 `open` 两个 phase 文件；
  此时源码模型尚未产生可验证的 Excel identity 或 workbook path。
- Accepted workflow spec 的 journal 字段表包含完整 helper/Excel identity 与
  `workbook_path`，并规定身份缺失 fail-closed。

因此，把 TASK-424 产出的 journal 直接交给 TASK-425 parser 会因 exact-field 缺失失败；
如果为了兼容而放宽 parser，又会让 recovery 在无法核验 Excel 所有权时继续决策，违反
ADR-0113 D2/D4 与 spec §4。本轮按契约冲突停止产品代码实现。

## 2. 机器证据

当前源码符号：

| 证据 | TASK-424 control journal | TASK-425 recovery parser |
|---|---|---|
| exact fields | `schema_version`, `request_id`, `task_id`, `session_id`, `helper_identity`, `phase`, `created_at_utc`, `deadline_utc`, `result_summary` | `schema_version`, `task_id`, `session_id`, `helper_identity`, `excel_identity`, `workbook_path`, `phase`, `created_at_utc`, `deadline_utc`, `result_summary` |
| Excel identity | 缺失 | 必需且逐项校验 |
| workbook path | 缺失 | 必需，绝对 `.xlsx` |
| request id | 每个 phase 文件携带 | recovery parser 不接受该字段 |
| 上限 | 每 session 8 个 phase 文件 | 每 root 最多 8 个 recovery journal |

字段计数命令：

```powershell
(Select-String -LiteralPath 'crates/platform/windows/src/excel_save_helper_control_journal.rs' -Pattern '"excel_identity"').Count
(Select-String -LiteralPath 'crates/platform/windows/src/excel_save_helper_control_journal.rs' -Pattern '"workbook_path"').Count
(Select-String -LiteralPath 'crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs' -Pattern '"excel_identity"').Count
(Select-String -LiteralPath 'crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs' -Pattern '"workbook_path"').Count
```

期望依次为 `0 / 0 / >0 / >0`。

## 3. 相位语义冲突

Accepted spec §5 的相位链是：

```text
starting -> open -> writing -> saved -> closing -> terminal
```

TASK-424 当前转换为：

```text
start_session: starting -> open
open_writable: open -> writing
execute_scalar_save: writing -> saved
rollback | close: saved -> closing
shutdown: closing -> terminal
```

该测试模型把 `open_writable` 的语义映射为 `writing`，并在尚无 Excel identity 时发布
`starting` 和 `open`。它足以验证消息闭集与状态推进，但不能证明 journal 在
Open / Save / Rollback / Close / Quit 前后具备 recovery 所需的身份完整性。

## 4. 修复选项

### A. phase-specific journal schema

定义每种 phase 的 exact field 集：`starting` 允许 Excel identity 为空，`open` 起要求
完整 Excel identity 与 workbook path；recovery 对空 Excel identity 只返回 incident，
不 kill。

优点：能忠实表达创建前崩溃；缺点：需要明确 `option`/null 语义，并更新 spec exact schema。

### B. 两份 journal

将 control journal 与 recovery journal 明确分成两类文件：前者记录请求相位，后者只在
Excel identity 完整后发布恢复快照。

优点：职责清晰；缺点：增加文件族与关联键，必须重新定义 8 文件上限的归属和清理顺序。

### C. 延后 phase journal

`starting` 只保留内存态或一次性 session record；首次 `open_writable` 获得完整 helper/Excel
identity 和 workbook path 后才发布 recovery journal。

优点：recovery 文件始终身份完整；缺点：Create/Open 前 Host/helper crash 没有持久痕迹，
与 ADR-0113 D4 的“Open 前后发布明确 phase”存在张力。

## 5. 推荐

优先裁决选项 A：保留每次状态转换的可审计性，同时把“Excel 尚未创建”表达为合法的
phase-specific 状态，而不是空字符串、假 PID 或 parser 默认值。无论选择哪项，都应在
Accepted ADR/spec 中明确：

1. 哪些 phase 允许 Excel identity 缺失；
2. recovery 对缺失 identity 的固定动作；
3. control journal 与 recovery journal 是否同文件；
4. request id 是否属于 durable journal schema；
5. 8 文件上限按 session 还是按 journal family 计算。

## 6. DRIFT-426-1

- 现象：control journal 与 recovery parser 的 exact field 集不一致；`starting/open`
  阶段没有可验证 Excel identity，但 Accepted spec 要求身份完整后 fail-closed。
- 影响：当前 TASK-424 文件无法被 TASK-425 parser 直接消费，production control loop
  无法在不改契约的情况下安全接线。
- 建议：先按选项 A 修订 ADR/spec，再派发唯一实现卡，统一 schema、相位、上限和恢复动作。
- 已停工作：未修改任何产品代码、IPC、spec、ADR、公共 API 或依赖。

## 7. Resolution（2026-12-01）

- 人类要求按优化项裁决，选择方案 A：单一 journal family +
  phase-specific exact requiredness。
- ADR-0114 Accepted：`request_id` 与 `workbook_path` 全 phase 必填；
  `excel_identity` 仅 `starting/open` 可为 `null`，其余 phase 必须为完整 object。
- `null` identity 永远不触发 Excel kill；helper 仍匹配时等待，否则 incident。
- TASK-427 负责同步 private control journal、recovery parser、负向测试与证据回填。
- `DRIFT-426-1` 标记 **Resolved**；production surface 仍按 ADR-0113 D6 关闭。
