# ADR-0118: Excel helper-owned writable open identity

状态：**Accepted（2026-12-08 人类明确批准）**　日期：2026-12-08
Clarifies：ADR-0113、ADR-0114、ADR-0115
Supersedes：ADR-0114 D3 only（ADR-0118 接受后生效）
Superseded by：—
关联：TASK-444、`DRIFT-444-1`、`PL-121`、TASK-446、TASK-447
落点：`docs/spec/excel-t22-production-save-workflow.md`

## 背景

ADR-0113 D2 规定每个 helper 最多拥有一个 Excel application，Host 不得直接持有
COM。ADR-0114 D3 与当前 workflow spec §4 却要求 `open_writable` 请求携带完整
`excel_identity`。

这形成不可实现的时序：

1. helper 尚未收到 `open_writable`，因此还没有创建 Excel；
2. Host 又不得创建或持有 Excel；
3. 因而 Host 无法在请求中提供真实 Excel identity。

当前控制面 helper 能接受客户端提供的 identity 并写 journal，但没有创建或持有
Excel。继续沿用该请求形状只能产生 Host 代建 identity 或手工 identity，二者都不能
证明 helper ownership。

## 决策

采用 **helper-owned writable open**：Host 只发送 workbook path，helper 自己创建/
打开 Excel、捕获完整 identity、持久化 `writing` journal，然后返回 identity。

### D1：`open_writable` 请求不再携带 Excel identity

请求 payload 使用 exact fields：

```json
{
  "operation": "open_writable",
  "workbook_path": "C:\\work\\book.xlsx"
}
```

- `workbook_path` 必须与 `start_session` 绑定值逐字一致；
- 请求不得包含 `excel_identity`、PID、creation FILETIME、executable path 或 COM
  member；
- 未知字段、重复键、相对路径、UNC/映射网络路径和非 `.xlsx` 后缀均 fail-closed。

### D2：只有 helper 可以创建 Excel

helper 收到合法请求后：

1. 在任何 Excel 创建前复核 helper identity、task/session、deadline、workbook path 和
   当前 phase；
2. 若发现任何既有 `EXCEL.EXE`，或无法证明不存在既有 Excel，返回 incident，
   不创建第二个实例；
3. 在自己的 STA/COM 生命周期内创建 Excel；
4. 创建/打开后从真实进程句柄捕获 PID、creation FILETIME 和 executable path；
5. Excel identity 必须由 helper 通过平台 API 观察，不得接受 Host 或测试调用方传入。

Host 不得创建 Excel、不得选择已有 Excel、不得通过 shell/PowerShell/tasklist 推断
identity。

### D3：先持久化 `writing` 再返回成功

helper 的顺序固定为：

```text
validate request
  -> create/open owned Excel
  -> capture complete Excel identity
  -> publish writing journal with complete identity
  -> enter in-memory Writing state
  -> return correlated accepted response with excel_identity
```

`writing` journal 发布失败时：

- 不得进入 `Writing`；
- 不得返回 accepted；
- 必须关闭 workbook，并在有界 deadline 内 Quit/reap 本次 owned Excel；
- cleanup 失败保留已有 journal 和进程证据，返回 incident。

### D4：响应返回 helper-owned identity

`open_writable` 的成功响应至少包含：

```json
{
  "operation": "accepted",
  "phase": "writing",
  "control_closed": false,
  "excel_identity": {
    "process_id": 1234,
    "start_time_100ns": 133000000000000000,
    "executable_path": "C:\\Program Files\\Microsoft Office\\root\\Office16\\EXCEL.EXE"
  }
}
```

- response 仍由 carrier 的 `request_id` 关联；
- Host 只消费已经持久化的 identity，不把它再回填成后续请求的授权凭据；
- response 中的 identity 必须与最先发布的 `writing` journal 完全一致；
- identity 不完整、journal 与 response 不一致或 response 发送失败时，helper 进入
  closing/incident 路径，不继续接受写操作。

### D5：失败与取消

- 请求校验失败：不创建 Excel，不发布 journal；
- 既有 Excel 或所有权不明：不创建 Excel，返回 incident；
- Excel 创建/打开失败：清理已创建资源；若 helper 已无法证明收敛，保留 journal 并
  返回 incident；
- identity 捕获失败：不得发布 `writing`，不得返回 accepted；
- journal 发布失败：关闭并 reap owned Excel；
- response 发送失败：不得把内存状态留在可写；按 disconnect/close 路径收敛；
- 任何部分失败都不得被解释为 writable-open 成功。

### D6：recovery 语义不变

- `starting/open` 仍允许 `excel_identity=null`；
- `writing/saved/closing/terminal` 仍必须包含完整 identity；
- null identity 永不触发 Excel kill；
- helper 缺失且 journal identity 完整匹配时才允许终止 Excel 进程树；
- journal cleanup 仍只在 helper/Excel 收敛、phase 与 clean-control evidence 全部满足后
  执行。

### D7：实现与 production gate

本 ADR 只有转为 Accepted 后才允许：

1. 更新 workflow spec §4 和 control payload exact schema；
2. 修改真实 helper 的 `open_writable` 处理顺序；
3. 增加 helper-owned Excel identity response 与失败清理；
4. 在临时 `.xlsx` 上执行真实 helper-owned Excel crash acceptance；
5. 恢复 TASK-444；
6. 独立 review no P0-P2。

在本 ADR 接受和上述实现完成前：

- TASK-444 保持 Blocked；
- production `tools.json`、ToolBus Excel save、rollback recipe 与 assembly 保持关闭；
- Host 代建 Excel、手工 identity、PID-only kill 与 scan-before/after 推断继续禁止。

## 考虑过的方案

| 方案 | 结论 | 理由 |
|---|---|---|
| A：helper 自己创建 Excel 并返回 identity | 采纳 | 与 ADR-0113 D2 一致；identity 来源可验证；Host 不接触 COM |
| B：Host 创建 Excel 后把 identity 交给 helper | 拒绝 | 违反 helper ownership；Host 被迫直接管理 COM；无法证明 helper 独立崩溃恢复 |
| C：测试或外部工具手工注入 identity | 拒绝 | 可伪造、无法证明真实 owned process，不能作为 production gate |
| D：只按 PID/path 或创建前后进程差集推断 | 拒绝 | PID 可复用、路径不唯一，且无法证明本 helper 创建了该实例 |

## 影响

- `open_writable` 请求 schema 将移除 `excel_identity`；
- `open_writable` response 将新增 helper-owned `excel_identity`；
- control payload、真实 helper 和 workflow spec 必须同批更新；
- journal schema、recovery provider 和 Host coordinator 的 identity 门禁保持不变；
- 不新增 ErrorCode、第三方依赖或模型可见 Tool。

## 验证

ADR 接受后至少验证：

- 请求含 `excel_identity`、缺 `workbook_path`、路径漂移或未知字段均拒绝；
- 既有 `EXCEL.EXE` 时 helper 不创建 Excel；
- helper identity 与 Excel identity 均由真实进程句柄捕获；
- `writing` journal 先于 accepted response 发布，且两者 identity 完全一致；
- create/open、identity capture、journal publish、response send 各失败点均不会返回成功；
- helper crash 后 recovery 只终止完整匹配的 Excel identity；
- 最终 `EXCEL.EXE=0`，用户文件 digest 不变；
- 独立 review no P0-P2。
