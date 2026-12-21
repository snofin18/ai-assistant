# ADR-0121: Excel T2.2 production Tool and Host helper-client contract

状态：**Accepted**（2026-12-18 人类明确批准；TASK-472 正式化）

日期：2026-12-18
Clarifies：ADR-0107、ADR-0108、ADR-0111、ADR-0113、ADR-0117、ADR-0118、ADR-0120
Supersedes：无
Superseded by：无
相关：TASK-470、TASK-471、TASK-472
落点：`docs/spec/excel-t22-production-tool-host-client.md`

## 背景

TASK-470 的只读审计确认 Excel production gate 仍为 **NO-GO**。私有 helper、IPC、
journal、scalar save、rollback 与真实单次/10 次 save/restore 已经存在，但生产
链路仍缺四个契约件：

1. 没有 T2.2 的模型可见 Tool、ToolBus 输入/输出、capability、postcondition 与
   rollback coverage；
2. 没有 Host 启动、认证、控制、超时回收 `assistant-excel-save-helper` 的 production
   client，也没有把它注入 production assembly 的边界；
3. 当前 recovery journal parser 的 exact fields 不包含 `save_receipt`，因此真实
   `saved` journal 无法被 production recovery 解析；provider 也没有显式 shadow root，
   且 helper 退出、Excel 不存在时会直接删除任意 phase 的 journal，可能把 `saved`
   事务的 shadow 变成无归属残留；
4. `Saved -> close -> Closing -> Terminal` 没有记录 shadow 是被回滚还是被提交清理，
   也没有提交清理路径；成功保存后直接 `close` 会留下 helper shadow，既无法复核，
   也阻塞后续 helper 打开非空 shadow root。

本 ADR 已冻结上述 production 契约。Accepted 不授权直接修改产品代码、测试、Adapter JSON、
ToolBus 注册、rollback recipe、schema 或启动真实 Excel/COM；这些实现仍由后续卡完成。

## 决策

一句话：**T2.2 固定为独立 writable-open Tool 加一次原子 `write_and_save` Tool；
Host 通过显式注入的 Windows client 驱动 helper；成功保存必须有
`finalize_saved` 收口；恢复对 `writing/saved` 证据 fail-closed 保留，绝不自动覆盖
用户文件。**

### D1：Adapter 与 Tool surface

未来 production assembly 使用一个 `AdapterKind::Excel`，但只读面与写面是两个
显式 gate，不得由 `tools.json` 是否存在隐式推断：

- `ReadOnly`：T2.1 四个 Tool，继续由 ADR-0108 / ADR-0110 把关；
- `ScalarSave`：本 ADR 定义的两个 T2.2 Tool。

两个 surface 的 Excel 会话不得重叠；由于 open 规则拒绝任何既有 `EXCEL.EXE`，
同一 Host 任一时刻最多存在一个专用 Excel，跨 surface 也不能共享 session。

T2.2 只增加以下两个模型可见 Tool：

| Tool | Effect | Reversibility | Risk | Approval | Idempotent | Capabilities |
|---|---|---|---|---|---|---|
| `excel.workbook.open_writable` | write | `l3_irreversible` | high | true | false | 仅 `com.workbook_open` |
| `excel.range.write_and_save` | write | `l1_snapshot` | high | true | false | `com.range_write`、`com.workbook_save` |

硬约束：

- 在 T2.2 中，`excel.workbook.open_writable` 的 capabilities 恰为一项，且不得混入
  read/write/save capability；它只创建专用 helper-owned Excel 并返回 opaque session，
  不修改 workbook 单元格；该约束不改变 T2.1 `excel.workbook.open` 的既有契约；
- `excel.range.write_and_save` 必须在一次 helper `execute_scalar_save` 事务内完成
  scalar write、recalculate、readback、Save 与 receipt；不得拆成可独立成功的裸
  `range.write` 和裸 `workbook.save`；
- 不新增 `excel.workbook.close`、`excel.workbook.save`、`excel.range.write`、
  `excel.helper.*`、通用 COM/dispatch/script 或 rollback Tool；
- 两个 Tool 必须 `requires_approval=true`；Stage 2 的 `allow_unattended=false` 不变；
- `write_and_save` 不得声明 `l0_undo_stack`，不得声明 Excel Undo 栈恢复。

### D2：`excel.workbook.open_writable`

输入 exact fields：

```json
{
  "workbook_path": "D:\\data\\book.xlsx"
}
```

- 只接受已存在的本地绝对 `.xlsx` 文件；大小必须在 `1..=33554432` bytes；
- 拒绝 UNC、映射网络盘、URL、reparse/symlink escape、相对路径、`.`/`..`、控制字符、
  非 `.xlsx` 与不存在/不可读文件；
- 若已有任何 `EXCEL.EXE`、helper 或未知所有权的 save session，fail-closed，不附着、
  不复用、不终止用户进程；
- Host 只能经显式注入的 helper client 启动 helper；helper 通过已接受的
  `start_session -> open_writable` 自己创建 Excel、捕获完整 identity、先持久化
  `writing` journal，再返回 correlated response；
- Host 必须把 helper 返回的完整 `excel_identity` 保存在私有 session registry，
  不得把它放入模型输出、日志、审计、DB 或后续请求授权字段。

成功输出 exact fields：

```json
{
  "session_id": "opaque-task-scoped-token",
  "expires_at_utc": "2026-12-18T15:15:00Z",
  "workbook": {
    "identity_kind": "full_path",
    "identity_value": "D:\\data\\book.xlsx",
    "read_only": false
  },
  "session_opened": true,
  "fingerprint_scope": "workbook_file",
  "fingerprint": "sha256:<64 lowercase hex>",
  "previous_fingerprint": "sha256:<64 lowercase hex>"
}
```

- `session_id` 是 32..=128 bytes 的 CSPRNG opaque token，只出现在成功 Tool 输出与
  Host 内存 registry；不得可推测为 PID、HWND、路径、COM handle 或可预测 token；
- token 绑定 `(tool_bus_session_id, task_id, helper_identity, excel_identity, workbook_path)`；
  跨 task、跨 ToolBus、过期、格式非法或未知一律失败；TTL 默认 15 分钟且不得越过 task；
- `fingerprint` / `previous_fingerprint` 是 Host 在 open 前后对同一 workbook 文件计算的
  有界 SHA-256，必须相等；它们只作无内容变化的运行时观测，不是文件 shadow 证据；
- postcondition 固定包含 `value_equals(name=session_opened, value=true)` 与
  `state_unchanged(fingerprint_scope=workbook_file)`；handler 返回前必须独立复核
  helper/Excel identity、workbook path、open 前后相等的文件 digest 与该布尔值；
- rollback coverage 固定 `no_recovery`，reason 说明专用进程清理由 task runtime 的
  显式 finalize/rollback + recovery 生命周期完成，模型没有 close Tool；
  `on_rollback_failure=publish_incident_and_require_human`。

### D3：`excel.range.write_and_save`

输入 exact fields：

```json
{
  "session_id": "opaque-task-scoped-token",
  "range": {
    "kind": "a1",
    "worksheet": { "kind": "name", "value": "Sheet1" },
    "start_row": 1,
    "start_column": 1,
    "end_row": 1,
    "end_column": 1
  },
  "scalar": { "kind": "text", "value": "verified" }
}
```

- `range` 只允许 ADR-0120 已接受的两个 variant：
  - `a1`：worksheet name 或 one-based ordinal，加 one-based **包含边界**的
    `start_row/start_column/end_row/end_column`；
  - `named_range`：1..=255-byte name，且必须显式带 `scope.kind=workbook` 或
    `scope.kind=worksheet` + 精确 sheet name；
- `scalar` 只允许 `blank`、`boolean`、finite `number`、非空 bounded `text`；
  text 最大 256 KiB，拒绝 NUL 与 `=`/`+`/`-`/`@` 公式触发前缀；不接收 array/object、
  formula、comment、macro、chart、raw dispatch 或 COM member；
- 声明范围和 COM 解析后的实际范围均必须为 `1..=4096` cells，payload 总长不得超过
  256 KiB；失败不得截断或部分成功；
- 不得接收 `workbook_path`、`excel_identity`、PID、shadow path/id、anchor id、
  COM handle、公式或任意脚本字段；这些全部由 Host 私有状态绑定。

成功输出 exact fields：

```json
{
  "receipt_id": "same-as-control-request-id",
  "resolved_range": {
    "kind": "a1",
    "worksheet": { "kind": "name", "value": "Sheet1" },
    "a1_address": "$A$1",
    "rows": 1,
    "columns": 1,
    "cell_count": 1
  },
  "scalar_kind": "text",
  "scalar_readback_verified": true,
  "pre_file_sha256": "sha256:<64 lowercase hex>",
  "post_file_sha256": "sha256:<64 lowercase hex>",
  "shadow_file_sha256": "sha256:<64 lowercase hex>",
  "value2_sha256": "sha256:<64 lowercase hex>",
  "formula_sha256": "sha256:<64 lowercase hex>",
  "saved_at_utc": 1796890000,
  "fingerprint_scope": "workbook",
  "fingerprint": "sha256:<64 lowercase hex>",
  "previous_fingerprint": "sha256:<64 lowercase hex>"
}
```

- 输出是 ADR-0120 receipt 的模型可见投影；`fingerprint` / `previous_fingerprint` 分别等于
  receipt 的 `workbook_fingerprint_after` / `workbook_fingerprint_before`；
- **不得暴露** `shadow_id`、shadow path、helper/Excel identity、PID、COM handle、
  内部 request envelope 或任何可被模型回放的恢复凭证；Host 私有保存完整 receipt 与
  `shadow_id` 供 rollback/finalize/recovery 使用；
- `resolved_range`、sheet/name 与 digest 字段均按不可信 `app_content` 返回，并受
  256 KiB ToolEnvelope 输出上限约束；
- postcondition 至少包含 `value_equals(name="scalar_readback_verified", value=true)`，
  使现有 `EnvelopeObservationCollector` 可直接验证；同值写入不要求
  `state_changed` 为真，但 Host 仍须复核 ADR-0120 的完整 receipt、稳定 post digest、
  shadow equality 与 post fingerprint；
- rollback coverage 恰为 `l1_snapshot` 的 `shadow_copy`：

```json
{
  "tool": "excel.range.write_and_save",
  "coverage": "recipe",
  "anchor_strategy": [
    {
      "level": "l1",
      "mechanism": "shadow_copy",
      "capture": {
        "kind": "file_shadow_copy",
        "source": "builtin:filesystem.shadow_copy",
        "observations": ["file_digest", "workbook_fingerprint"]
      },
      "restore": {
        "kind": "restore_file_shadow_copy"
      },
      "post_verify": {
        "kind": "capture_equals",
        "observation": "file_digest"
      }
    }
  ],
  "on_rollback_failure": "publish_incident_and_require_human"
}
```

### D4：双层 shadow，但只有一个公开回滚 contract

T2.2 同时存在两份边界清晰的 shadow：

1. **Runtime L1 anchor shadow**：`prepare_anchors` 在 `write_and_save` 执行前，按
   `builtin:filesystem.shadow_copy` 捕获；它属于 `crates/undo` 的公开 L1 anchor/
   rollback recipe，绑定 task/step/workbook path 与 pre-file digest，任务结束前不能
   提前释放；
2. **Helper transaction shadow**：ADR-0120 在 `execute_scalar_save` 内捕获，证明
   pre-file digest/version 在 COM write 前未漂移，并支持 helper 自身验证、live
   rollback 与 `finalize_saved` 清理。

二者不得共用路径、store、ID 或生命周期。Runtime L1 anchor 是 Adapter rollback
coverage 的唯一公开语义；helper shadow 不进入 rollback recipe，也不进入模型输出。

`write_and_save` handler 在调用 helper 前必须：

- 找到同一 task/tool-bus session/workbook path 恰一个未消费 L1 anchor；
- 验证 anchor pre-file digest 等于当前 workbook 文件 digest；
- 验证 session 仍处于 helper `open`/可写状态且 token 未过期。

Anchor 缺失、重复、路径/任务不匹配或当前 digest 漂移时，不得调用
`execute_scalar_save`。

若 helper receipt 的 `pre_file_sha256` 与 L1 anchor 不一致，Host 不得返回成功：
必须立即在 deadline 内发起 helper rollback，恢复并复核该 receipt 的 pre-save 状态；
rollback 或复核失败保留全部证据并返回 incident。

正常运行时 rollback：

1. helper 仍 live 且处于 `saved`：优先经 helper `rollback` 恢复并删 helper shadow；
2. helper 不可用：只有在 recovery 已确认 owned Excel 不存在或已按 identity 回收后，
   才允许用 Runtime L1 shadow 走 `restore_file_shadow_copy`；
3. 目标当前 digest 与记录的 post digest 不一致时 fail-closed，不覆盖用户修改；
4. 恢复后必须复核文件 digest 等于 L1 anchor 的 pre digest，成功后才允许释放 anchor。

### D5：Host helper launcher/client 与显式注入

`assistant-platform-windows` 增加 production-private、doc-hidden 的自包含
`ExcelSaveHelperClient`；它复用现有 validated `HelperLaunchRequest`、
`LocalControlClient` 与 supervisor identity 规则，不另写 shell/IPC/JSON 实现。

固定 launch contract：

- 只接受显式配置的 `helper_executable`、`host_image`、`journal_root`、`shadow_root`、
  launch/session timeout；所有路径必须 canonical 本地绝对路径；
- `journal_root` 与 `shadow_root` 必须相互 disjoint、非 reparse、仓库外、不可与
  workbook path 重叠；
- 使用固定 CLI：`--pipe`、`--token-env`、`--host-image`、`--journal-root`、
  `--shadow-root`、`--timeout-ms`；不得接受额外参数或任意命令；
- pipe 名必须包含 CSPRNG nonce，并使用本地 `NamedPipe` 与已认证
  `local_control.excel_save_helper_v1` capability；
- authentication token 仅走 child environment，1..=128 bytes、CSPRNG 生成，不进入
  命令行、日志、Tool/UI 输出或 journal；
- spawn 后必须从真实子进程句柄捕获 helper PID、creation FILETIME 与 executable path；
  捕获失败必须 terminate/reap；
- child `stdin/stdout/stderr` 均接到 null，不得弹交互式控制台。

Client 行为：

- 每个 task 最多一个 helper、一个 Excel、一条 authenticated pipe、一个 in-flight
  request；全 Host 同时最多一个 active writable helper，第二路在 spawn 前显式拒绝；
- 每次调用都带唯一 request id 与不超过 `100..=30000 ms` 的绝对 deadline；
- `open_writable`、`execute_scalar_save`、`rollback`、`finalize_saved` 与 `shutdown`
  默认 deadline 均为 30 秒，`heartbeat` 为 5 秒；3 秒稳定文件 digest 窗口不变；
- 每个成功响应必须与 request id、task/session、helper identity、phase 与预期
  response shape 关联；任何漂移都返回 typed failure；
- client 只能把 API 顶层错误映射到既有 `ErrorCode`，不得把 pipe/认证错误降级成
  可重试成功；
- `Drop` 只能有界 terminate/reap 自己的 helper 进程树，不得按 PID 重新解析或触碰
  用户 Excel；若 helper 已退出而 Excel 状态未知，留给 recovery provider 依据 journal
  identity 处理，不靠 Drop 猜测。

边界：

- `assistant-platform-api` 不新增 Excel 专用 trait（ADR-0111）；
- Windows concrete client 由 binary composition root 显式构造并注入
  `assistant-agent-core` 已有的 assembly 点；agent-core 领域层只依赖自己拥有的窄端口，
  不调用 `std::process::Command`、PowerShell、`taskkill` 或 `windows`；
- 任何新增 assembly 参数必须显式、fail-closed，不得存在自动发现 helper 路径、
  默认 journal/shadow 根或 PATH 回退。

### D6：helper control/journal schema v2

由于 production 必须表达成功提交与 shadow 处置，helper 的 runtime control/journal
schema 从私有 v1 升为 **v2**；ADR-0120 的 `execute_scalar_save` payload 与 receipt
字段不变。v1 只保留 test-only，production client 必须拒绝 v1 helper。

v2 closed message kinds：

- `start_session`
- `open_writable`
- `execute_scalar_save`
- `rollback`
- `finalize_saved`（新增）
- `heartbeat`
- `close`
- `shutdown`

`finalize_saved` 只允许从 `Saved` 进入 `Closing`，用于“任务已提交但不再回滚”的正常
成功路径。顺序固定：

```text
verify bound saved receipt and complete helper/Excel identity
  -> verify stable current workbook file digest == receipt.post_file_sha256
  -> verify retained helper shadow digest == receipt.shadow_file_sha256
     and shadow_file_sha256 == pre_file_sha256
  -> delete only that verified helper shadow
  -> verify shadow is absent
  -> publish closing journal with shadow_disposition=committed
  -> return correlated accepted response
```

`finalize_saved` 不修改 workbook、不触发 Save、不关闭 Excel；任一验证、删除或 journal
发布失败都不得返回 accepted。

`rollback` 保持 ADR-0120 已有的 verify/close/reverify/restore/cleanup 顺序；成功删
helper shadow 后发布 `closing`，其 `shadow_disposition` 必须为 `rolled_back`。

新的持久化证明：

- `saved` journal 必须包含并可通过 exact parser 校验完整的 ADR-0120 `save_receipt`；
- `closing` 与 `terminal` journal 必须包含：

```json
{ "shadow_disposition": "none|rolled_back|committed" }
```

- `none` 只允许用于从未产生 saved receipt 的关闭路径；
- `rolled_back` / `committed` 只有在对应 shadow 已被验证删除后才能发布；
- `terminal` 必须继承同一 `shadow_disposition`，且只在 helper-owned Excel cleanup
  成功后发布；
- `Saved -> close` 被禁止；任何代码路径不得用 `close` 代替 `rollback` 或
  `finalize_saved`。`close` 只能用于 `writing` 且 `save_attempted=false` 的清理路径，
  必须发布 `closing(shadow_disposition=none)`，不得声明成功保存。收到任何
  `execute_scalar_save` 消息时，必须在校验或副作用前把 `save_attempted` 永久置为
  `true`；一旦保存曾尝试，`close` fail-closed，交给 rollback/recovery 处理。

### D7：Host session 与 task-end 收口顺序

`write_and_save` 成功返回后，helper 保持 `saved`，直到 Runtime 的验证与任务结果明确；
handler 不得自行宣布任务已提交。

task-end 时 Host 固定执行：

1. 关闭该 task 的 Excel recovery gate，拒绝新 open/write；
2. 依据 `RuntimeExecutor` 的 committed/verify 结果决定 disposition，绝不依据 Tool
   返回字面量推断：
   - 无 saved receipt 且 `save_attempted=false`：`close`，不产生保存结果；
   - 无 saved receipt 但 `save_attempted=true`：不得 `close`；有界 terminate helper，
     由 recovery 保留 `writing` journal 与可能的 shadow；
   - saved 且 task 不要求回滚：调用 `finalize_saved`；
   - saved 且需回滚或验证失败：调用 `rollback`；
3. 对仍 live 且已完成 close/rollback/finalize 的 helper 发送 `shutdown`，有界等待
   helper 退出并 reap；已被 terminate 的 helper 只做 wait/reap；
4. 调用 recovery provider 的 `TaskEnd { task_id, session_id }` sweep；
5. 只有 clean recovery receipt 才可释放 Runtime L1 anchor/shadow、approval 与 grant；
6. recovery 非 clean 时保持 Excel gate 关闭、保留 anchor/shadow/journal/incident，
   不得降级为普通 `release_task`。

runtime/线程/状态形状不变。`pending`、失败、取消、超时、Host crash 都不得伪装成
`committed`。

### D8：recovery provider 与 phase 规则

Windows private recovery provider 必须显式注入 canonical `journal_root` 与
`shadow_root`；`RecoveryRequest::journal_root` 必须与配置值一致，否则 fail-closed。
`RecoveryProvider` 的公共 trait/request/receipt 形状不因 Excel 特殊化；provider 仍是
应用中立的平台实现，Host 仍只消费通用 receipt。

恢复前必须：

- exact 解析整个 journal family，包括 `save_receipt` 与 `shadow_disposition`；
- 验证 phase sequence、helper identity、phase-specific Excel identity、workbook path、
  deadline、receipt 同源与 shadow id/digest；
- 在任何 destructive action 前重新读取并复核 journal；
- 只有 helper 已退出且 Excel identity 完整匹配时才允许 identity-matched process-tree
  termination；`excel_identity=null` 永不触发 kill；
- 终止后确认 Excel identity 不存在；termination 失败或身份漂移立即停止后续
  destructive action。

清理矩阵：

| 观察到的 family | Excel 处置 | Journal | Shadow |
|---|---|---|---|
| `starting/open` + 已验证 control-only clean evidence + helper 已退出 + 无 Excel identity | 不触碰 | 可删除 early journals | 不得存在 |
| `starting/open`，无 control-only clean evidence | 无完整 identity 则不 kill；有匹配 identity 时只做 identity-matched 清理 | 保留并 incident | 不得静默删除 |
| `writing`（无 saved receipt） | helper 缺失且 identity 匹配时可回收 Excel | **保留并 incident** | **保留**；不假定未生成 |
| `saved` | 可按 identity 回收匹配 Excel | **保留并 incident** | **保留**；不自动 rollback |
| `closing/terminal`，无 saved receipt 且 `shadow_disposition=none` | 按 identity 收敛后 | 无额外 shadow 证据时可删除 | 若意外存在 shadow，保留并 incident |
| `closing/terminal`，有 saved receipt 且 `shadow_disposition=committed` | 按 identity 收敛后 | 文件 digest 等于 post digest 且 shadow 已不存在时可删除 | 不存在；若仍存在则保留并 incident |
| `closing/terminal`，有 saved receipt 且 `shadow_disposition=rolled_back` | 按 identity 收敛后 | 文件 digest 等于 pre digest 且 shadow 已不存在时可删除 | 不存在；若仍存在则保留并 incident |
| proof 缺失、shadow 存在性/摘要不符、文件 digest 漂移、解析失败或部分清理 | 只执行已证明安全的 identity cleanup | 保留 | 保留 |

Recovery provider **从不删除 shadow 文件**。shadow 只允许由 live helper 的
`rollback` / `finalize_saved` 在完整 receipt、target 与 digest 校验后删除。

saved 状态恢复不自动 rollback，也不把旧 receipt 暴露给模型；provider 返回
`RetainedJournal` 且 receipt 非 clean，由 Host/人类显式处理。

### D9：production assembly 与实施顺序

production assembly 在实现与验收完成前继续 NO-GO。固定实施顺序：

1. 实现 v2 helper control/journal、`finalize_saved`、`shadow_disposition` 与失败清理；
2. 实现 Windows production helper supervisor/client、显式 root 注入和 recovery 的
   saved/shadow 校验；
3. 实现 agent-core private writable session registry、两个 handler、Runtime L1
   anchor 绑定与 task-end 收口，但仍不填写 `tools.json`、不注册 ToolBus；
4. 在**当前 wired runtime** 上提交仓库内可重复、默认 ignored 的人类在场真实
   Excel/COM crash/hang 验收；必须覆盖 `finalize_saved` 成功保存与 `rollback`；
5. 完成 T2.1 four read Tool production elevation 与当前 runtime 单次/重复验收；
6. 最后才填写 `adapters/com.microsoft.excel/tools/tools.json`、
   `rollback/recipes.json` 并注册 ToolBus。

生产 Host 的 recovery provider 也必须由 composition root 显式构造；不得把旧
`target/task444-harness`、TASK-444 的早期证据或 test-only `#[path]` supervisor 冒充
步骤 4。

### D10：stop conditions

出现任一情况必须停止并保持 production surface 关闭：

- 本 ADR 被撤销或取代，或其 Accepted 语义与 spec 不一致；
- helper control/journal v2 无法 exact round-trip，或 recovery 不能解析 saved receipt；
- saved/closing/terminal 的 shadow disposition 缺失或与实际文件不一致；
- 任何路径在未验证 receipt/target/shadow 前删除 shadow、删除 saved journal 或自动
  metadata 覆盖用户文件；
- Host 在 assembly 或 handler 中直接调用 shell、PowerShell、`taskkill`、任意 COM
  member 或通用 process API；
- recovery 非 clean 时释放 anchor/shadow/approval/grant，或继续开放 Excel gate；
- 任一真实运行结束后残留 `EXCEL.EXE`、helper 或 ownership job，或用户文件 digest
  与声明的成功/回滚结果不一致；
- 没有当前 wired runtime 的真实 crash/hang 证据，却填写 `tools.json`、rollback
  recipe 或注册 ToolBus。

## 备选方案

| 方案 | 结论 | 理由 |
|---|---|---|
| A：两个 Tool + Host client + v2 finalization/recovery 契约 | 推荐 | 与现有 open/save/rollback/recovery 边界一致，可机器验证且不自动覆盖文件 |
| B：单 Tool 内部隐式 open + write + save | 拒绝 | 违反 ADR-0107 对 `com.workbook_open` 必须独占专用 open Tool 的约束 |
| C：写 Tool 和 save Tool 分离 | 拒绝 | 会暴露写后未保存的中间状态，无法用一个事务 receipt 证明 post-save 结果 |
| D：saved crash 自动 rollback | 拒绝 | Host 崩溃时无法知道任务是否已当成功交付；自动覆盖违反 fail-closed/人工裁决边界 |
| E：成功保存后用 `close` 代替 finalize | 拒绝 | 无 shadow cleanup 证明，且会让 `Saved -> Closing` 语义与 rollback 不可区分 |

## 影响

- 将 `docs/spec/excel-t22-production-tool-host-client.md` 从 Draft 转 Accepted；
  不修改现有 Accepted workflow spec；
- 后续实现卡改 helper v2、Windows client、recovery provider、agent-core private
  registry/handlers 与 production assembly；
- 后续 production gate 卡才允许修改 `tools.json`、`rollback/recipes.json` 与 ToolBus；
- 不新增第三方依赖、crate、`ErrorCode` 或公共 protocol schema；不向
  `assistant-platform-api` 增加 Excel 专用 trait。

## 验证计划

随后实现卡至少验证：

- 两个 Tool 的 exact input/output/capability/risk/approval/postcondition 与
  rollback coverage；
- 缺省/重复/污染字段、公式前缀、4096/4097 cells、256 KiB/256 KiB+1、scoped name；
- 无 anchor、重复 anchor、anchor pre-digest 漂移、helper receipt pre-digest 漂移时
  不误报成功；
- `finalize_saved` 成功、target digest 漂移、shadow digest 漂移、删除失败、journal
  发布失败；
- `Saved -> close` 拒绝，`Saved -> rollback/finalize -> shutdown -> terminal` 正路径；
- recovery 逐行覆盖 D8 清理矩阵，确认 saved/writing 保留证据、不自动 restore、不删除
  shadow；
- 当前 wired runtime 的真实 Excel 单次与 10 次 finalize/rollback、Host kill、
  helper crash、Open/Close/Quit hang、incident 与 `EXCEL.EXE=0`；
- T2.1 四个只读 Tool 的真机单次与重复收敛先于最终 production 注册。

## 何时重新讨论

支持多 workbook/session、并发 writable helper、Save As、公式写入、结构修改、
宏/脚本、任意 COM dispatch、自动恢复覆盖用户文件、模型可见 rollback/close Tool、
在 `assistant-platform-api` 增加 Excel 专用 trait，或改变 `tool-schema` /
`ErrorCode` 时，必须新 ADR。
