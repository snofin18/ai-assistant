# spec: Excel T2.2 production Tool and Host helper-client

> 状态：**Accepted**（2026-12-18 人类明确批准 ADR-0121；TASK-472 正式化）
> 定位：冻结 T2.2 模型可见 Tool、Host helper client、control/journal v2、L1 双层
> shadow 与 saved 恢复语义。
> 边界：本契约生效不解除 production gate；下列实现与验收全部完成前，仍禁止填写
> `adapters/com.microsoft.excel/tools/tools.json` 或 `rollback/recipes.json`、注册
> Excel ToolBus Tool、修改 production assembly 或启动真实 Excel/COM。

## 1. 范围

本 spec 定义：

- `excel.workbook.open_writable` 与 `excel.range.write_and_save` 的 exact schema；
- Runtime L1 anchor 与 helper transaction shadow 的双层边界；
- Windows production helper launcher/client 与显式注入；
- helper control/journal schema v2 与 `finalize_saved`；
- Host startup/task-end/shutdown 的 helper/recovery 顺序；
- saved/writing 崩溃后的证据保留与 fail-closed 清理矩阵；
- production gate 与人类在场真实 crash/hang 验收。

本 spec 不定义：

- T2.1 four read Tool 的新契约（继续以 `docs/spec/excel-t21-readonly-workflow.md`
  为准）；
- T2.3 chart/export；
- 数据库 schema、UI 字段、ToolBus 传输变化或新 `ErrorCode`；
- 新的 COM capability 或通用 shell/process/COM 执行能力。

## 2. Tool surface

### 2.1 `excel.workbook.open_writable`

```json
{
  "version": "1.1",
  "name": "excel.workbook.open_writable",
  "description": "Open one explicit local .xlsx in a dedicated helper-owned writable Excel process.",
  "input": {
    "type": "object",
    "required": ["workbook_path"],
    "additionalProperties": false,
    "properties": {
      "workbook_path": { "type": "string", "minLength": 1, "maxLength": 32768 }
    }
  },
  "output": {
    "type": "object",
    "required": [
      "session_id",
      "expires_at_utc",
      "workbook",
      "session_opened",
      "fingerprint_scope",
      "fingerprint",
      "previous_fingerprint"
    ],
    "additionalProperties": false,
    "properties": {
      "session_id": { "type": "string", "minLength": 32, "maxLength": 128 },
      "expires_at_utc": { "type": "string" },
      "workbook": { "type": "object" },
      "session_opened": { "const": true },
      "fingerprint_scope": { "const": "workbook_file" },
      "fingerprint": { "type": "string" },
      "previous_fingerprint": { "type": "string" }
    }
  },
  "effect": "write",
  "reversibility": "l3_irreversible",
  "risk_level": "high",
  "requires_approval": true,
  "idempotent": false,
  "tags": ["excel", "workbook", "open", "writable"]
}
```

Envelope：

- `capabilities`: 恰为 `["com.workbook_open"]`；
- `postconditions`:
  - `value_equals`：`name=session_opened`、`value=true`、`error_code=VerifyFailed`；
  - `state_unchanged`：`fingerprint_scope=workbook_file`、`error_code=VerifyFailed`；
- `rollback/recipes.json` coverage：`no_recovery`，reason 为
  `dedicated_process_cleanup_is_task_lifecycle_owned`，
  `on_rollback_failure=publish_incident_and_require_human`。

输入/输出形状之外，必须遵守 ADR-0121 D2：

- 路径必须是已存在、canonical、本地绝对 `.xlsx`，大小 `1..=33554432` bytes；
- 拒绝既有 `EXCEL.EXE`、UNC/映射盘/reparse、未知所有权、跨 task 或并发第二 helper；
- T2.1 read-only 与 T2.2 writable 会话互斥且不可共享 opaque token；
- Host 必须在 open 前后计算同一文件 SHA-256，并作为 `previous_fingerprint` /
  `fingerprint` 返回；两者不相等时 fail-closed 并清理 helper；
- opaque token 只在成功输出与 Host 内存 registry 出现；不得进入日志、DB、审计、
  task checkpoint 或模型后续可伪造字段；
- token 绑定 ToolBus session、task、helper identity、Excel identity 与 workbook path；
  默认 TTL 15 分钟，且不得超过 task 生命周期。

### 2.2 `excel.range.write_and_save`

```json
{
  "version": "1.1",
  "name": "excel.range.write_and_save",
  "description": "Write one bounded scalar to one explicit range and save it through the helper transaction.",
  "input": {
    "type": "object",
    "required": ["session_id", "range", "scalar"],
    "additionalProperties": false,
    "properties": {
      "session_id": { "type": "string", "minLength": 32, "maxLength": 128 },
      "range": { "type": "object" },
      "scalar": { "type": "object" }
    }
  },
  "output": {
    "type": "object",
    "required": [
      "receipt_id",
      "resolved_range",
      "scalar_kind",
      "scalar_readback_verified",
      "pre_file_sha256",
      "post_file_sha256",
      "shadow_file_sha256",
      "value2_sha256",
      "formula_sha256",
      "saved_at_utc",
      "fingerprint_scope",
      "fingerprint",
      "previous_fingerprint"
    ],
    "additionalProperties": false,
    "properties": {
      "receipt_id": { "type": "string" },
      "resolved_range": { "type": "object" },
      "scalar_kind": { "type": "string" },
      "scalar_readback_verified": { "const": true },
      "pre_file_sha256": { "type": "string" },
      "post_file_sha256": { "type": "string" },
      "shadow_file_sha256": { "type": "string" },
      "value2_sha256": { "type": "string" },
      "formula_sha256": { "type": "string" },
      "saved_at_utc": { "type": "integer" },
      "fingerprint_scope": { "const": "workbook" },
      "fingerprint": { "type": "string" },
      "previous_fingerprint": { "type": "string" }
    }
  },
  "effect": "write",
  "reversibility": "l1_snapshot",
  "risk_level": "high",
  "requires_approval": true,
  "idempotent": false,
  "tags": ["excel", "range", "scalar", "save"]
}
```

Envelope：

- `capabilities`: 按 byte order 排序的
  `["com.range_write", "com.workbook_save"]`；
- `postconditions`:
  - `value_equals`：`name=scalar_readback_verified`、`value=true`、
    `error_code=VerifyFailed`；
- rollback coverage：ADR-0121 D3 固定的 L1 `shadow_copy` recipe；
- `on_rollback_failure=publish_incident_and_require_human`。

#### `range` exact union

```json
{
  "kind": "a1",
  "worksheet": { "kind": "name", "value": "Sheet1" },
  "start_row": 1,
  "start_column": 1,
  "end_row": 1,
  "end_column": 1
}
```

```json
{
  "kind": "a1",
  "worksheet": { "kind": "ordinal", "value": 1 },
  "start_row": 1,
  "start_column": 1,
  "end_row": 2,
  "end_column": 2
}
```

```json
{
  "kind": "named_range",
  "name": "SalesData",
  "scope": { "kind": "workbook" }
}
```

```json
{
  "kind": "named_range",
  "name": "SalesData",
  "scope": { "kind": "worksheet", "value": "Sheet1" }
}
```

- A1 使用 one-based inclusive bounds，最大 `XFD1048576`；
- named range name 1..=255 UTF-8 bytes；worksheet name 非空、1..=255 bytes；
- 声明范围和 COM 解析后范围都必须为 1..=4096 cells；
- 出现未知/重复字段、空范围、倒置范围、无 scope named range 或多义 name 时拒绝。

#### `scalar` exact union

```json
{ "kind": "blank" }
{ "kind": "boolean", "value": true }
{ "kind": "number", "value": 42.5 }
{ "kind": "text", "value": "bounded text" }
```

- number 必须 finite；
- text 必须非空、无 NUL、最大 256 KiB，且首非空白/不可见字符不得为 `=`、`+`、`-`
  或 `@`；
- 不接收 array/object/formula/comment/macro/chart/raw dispatch；
- payload 序列化后最大 256 KiB。

#### 输出投影

- `fingerprint` / `previous_fingerprint` 分别来自 ADR-0120 receipt 的
  `workbook_fingerprint_after` / `workbook_fingerprint_before`；
- `resolved_range` 保留 ADR-0120 的结构化 A1 / scoped named range、canonical
  `$A$1` 地址与实际 rows/columns/cell_count；
- 输出不得包含 `shadow_id`、shadow path、helper/Excel identity、PID、COM handle、
  workbook path（已在 open session 输出）或内部 control envelope；
- handler 必须把输出标为不可信 `app_content`，并限制 ToolEnvelope 序列化大小
  `<=262144` bytes。

## 3. L1 双层 shadow 与 rollback

### 3.1 两层职责

| 层 | 所有者 | 捕获点 | 用途 | 删除条件 |
|---|---|---|---|---|
| Runtime L1 anchor shadow | Host / `crates/undo` | `prepare_anchors`，`write_and_save` 前 | Adapter rollback coverage、任务回滚 | clean recovery 后由 Host 显式释放 |
| Helper transaction shadow | helper / `ExcelSaveHelperShadowStore` | ADR-0120 `execute_scalar_save` 内 | 防写入前漂移、live rollback、成功 finalize 证据 | helper `rollback` 或 `finalize_saved` 验证后删除 |

两层不得共享根、文件、ID、指纹命名或清理路径；每个 store 继续执行既有 8 active /
32 MiB 上限。

### 3.2 `write_and_save` 前置条件

调用 helper 前必须满足：

1. valid writable session，phase 允许写入，token 未过期且同 task/tool-bus；
2. 恰一个未消费的 L1 anchor 绑定同 task、step、ToolBus session、workbook path；
3. anchor pre-file digest 等于当前 workbook 文件 SHA-256；
4. helper/Excel identity 与 open response/journal 一致；
5. 没有并发写、没有用户文件变化或未处理 incident。

任一失败都不得发送 `execute_scalar_save`。

### 3.3 receipt 与 anchor 对齐

Host 收到 helper response 后必须：

1. 按 ADR-0120 校验 request id、path、selector/scalar、resolved range、bounds、
   fingerprints、stable post digest、shadow equality 与 scalar readback；
2. 确认 `receipt.pre_file_sha256 == L1 anchor pre-file digest`；
3. 记录 `receipt.post_file_sha256` 为该 step 的 rollback conflict baseline；
4. 把 receipt 的 `shadow_id` 仅保存到 Host 私有状态。

若第 2 步不一致，不得返回成功；Host 必须立即在有界 deadline 内调用 helper
`rollback`，恢复该 receipt 的 pre-save 状态；rollback 失败或复核不一致返回
incident。

### 3.4 Runtime rollback 顺序

1. 先把当前文件 digest 与记录的 post-save digest、L1 anchor 与 pre-save digest 比较；
2. 出现用户文件漂移时 fail-closed；
3. helper 仍 live 且为 `saved` 时优先调用 helper `rollback`，由 helper 验证
   receipt/fingerprint/stable digest，关闭 Excel，恢复文件并清理 helper shadow；
4. helper 已不可用时，只有在 recovery 确认 owned Excel 不存在或按 identity 清理后，
   才允许 `restore_file_shadow_copy` 从 Runtime L1 shadow 恢复；
5. 两种路径完成后都必须复核当前文件 digest 等于 L1 pre-file digest，才可报告
   `Restored`；
6. 成功后才释放 Runtime anchor/shadow；失败保留 anchor/shadow/journal 并发布 incident。

## 4. Windows helper client

### 4.1 显式配置

production composition root 必须显式提供：

```text
helper_executable
host_image
journal_root
shadow_root
launch/session timeout
```

验证规则：

- 所有路径为 canonical、本地绝对路径；
- 两个 root 均位于仓库外、非 reparse、目录形态正确、互不重叠且不与 workbook path
  重叠；
- `helper_executable` 与 `host_image` 是真实 PE 文件，不使用 PATH 搜索；
- 缺少任一值或等于 test temp/default 时 production assembly fail-closed。

### 4.2 固定 launch

```text
assistant-excel-save-helper.exe
  --pipe local-pipe-with-csprng-nonce
  --token-env <1..128-byte ascii env name>
  --host-image <canonical host executable>
  --journal-root <canonical journal root>
  --shadow-root <canonical shadow root>
  --timeout-ms <100..30000>
```

- token 值只通过上述 environment 传给 child，不出现在命令行；
- child stdio 全部 null；
- 不允许额外参数、脚本、shell、PowerShell 或任意 process spec；
- spawn 后用子进程句柄捕获 helper PID、creation FILETIME 与 executable path；
- 失败路径必须 terminate 整棵树并 reap。

### 4.3 会话与请求

- 全 Host 同时最多一个 active writable helper；每 helper 最多一个 Excel、一个
  in-flight request；
- 使用本地 `NamedPipe`、`LocalControlChannel::ExcelSaveHelperV1`、既有握手/framing；
- 每个请求唯一 `request_id`，task/session 非零，deadline 在未来且不超过 30 秒；
- `heartbeat` deadline 5 秒，`open/save/rollback/finalize/shutdown` 30 秒；
- Host 对每个 response 校验 correlation、phase、expected fields、helper identity；
- 连接/认证/身份/形状错误一律 typed fail-closed；不得重试到第二个 pipe 或 helper；
- 每次 task 结束与进程退出路径都必须清空内存 session、token 与 receipt。

### 4.4 注入边界

- concrete `ExcelSaveHelperClient` 位于 `assistant-platform-windows`，doc-hidden，
  不向 `assistant-platform-api` 增加 Excel 专用 trait；
- binary composition root 显式构造 client，并注入 `assistant-agent-core` 的私有
  writable registry/handlers；
- `assistant-agent-core` 不直接调用 `std::process::Command`、PowerShell、`taskkill`、
  `windows` 或任意 shell；
- 单元测试使用 fake client；真实进程测试使用 production client，不用手工拼 identity。

## 5. control/journal schema v2

### 5.1 Closed message kinds

1. `start_session`
2. `open_writable`
3. `execute_scalar_save`
4. `rollback`
5. `finalize_saved`
6. `heartbeat`
7. `close`
8. `shutdown`

状态机：

```text
Starting --start_session--> Open
Open --shutdown (ADR-0116 control-only)--> control_closed (no terminal journal)
Open --open_writable--> Writing
Writing --execute_scalar_save--> Saved
Writing --close(save_attempted=false)--> Closing(shadow_disposition=none)
Saved --rollback--> Closing(shadow_disposition=rolled_back)
Saved --finalize_saved--> Closing(shadow_disposition=committed)
Closing --shutdown--> Terminal(shadow_disposition=carried)
```

禁止：

- `Saved --close--> Closing`；
- `Saved --shutdown--> Terminal`；
- `Writing --close` 且 `save_attempted=true`；
- 跳过 terminal 证明删除或伪造 `rolled_back` / `committed`；
- `heartbeat` 改变 phase 或返回 save receipt；
- duplicate request id、跨 session、过期 request 或 session 外请求。

收到任何 `execute_scalar_save` 消息时，必须在校验或副作用前把 `save_attempted`
永久置为 `true`。该 latch 不可由后续请求重置；`save_attempted=true` 后只能走
rollback、terminate/recovery 或相同 session 的失败保留路径，不得 `close`。

`shutdown` 只有在 helper-owned Excel close/Quit/COM release/reap 全部成功后才能发布
`terminal`。cleanup 失败不发布 terminal 并保留 exit incident。

### 5.2 `finalize_saved`

请求 payload exact fields：

```json
{
  "operation": "finalize_saved",
  "workbook_path": "D:\\data\\book.xlsx"
}
```

执行顺序：

```text
validate phase=Saved, bound request/session/path/helper/Excel identity
  -> validate existing validated save receipt
  -> require stable current file digest == receipt.post_file_sha256
  -> validate retained helper shadow still equals receipt.shadow_file_sha256
     and shadow_file_sha256 == pre_file_sha256
  -> delete only this verified helper shadow
  -> confirm shadow absent
  -> publish closing journal with shadow_disposition=committed
  -> return accepted(phase=closing)
```

该操作不写 workbook、不调用 Save。任何一步失败均不返回 accepted，shadow 若仍存在
不得报告已清理。

### 5.3 `rollback`

保留 ADR-0120 / TASK-464/465/466 的验证顺序；成功条件额外要求：

- helper shadow 已删除并复核不存在；
- 发布 `closing` journal 时带 `shadow_disposition=rolled_back`；
- 后续 `shutdown` 发布同值 `terminal`。

### 5.4 Journal v2 exact shape

所有 phase 共有字段：

```text
schema_version=2
request_id
task_id
session_id
helper_identity { process_id, start_time_100ns, executable_path, pipe_nonce }
excel_identity (starting/open 可 null；writing/saved/closing/terminal 必须完整)
workbook_path
phase
created_at_utc
deadline_utc
result_summary
```

附加字段：

| phase | 必须附加 |
|---|---|
| `starting/open/writing` | 无 |
| `saved` | `save_receipt` = ADR-0120 D3 exact receipt |
| `closing/terminal` | `shadow_disposition` ∈ `none` / `rolled_back` / `committed` |

- `save_receipt` 必须与 envelope/request/phase/identity 同源，不允许独立伪造；
- `closing/terminal` 的 `shadow_disposition` 必须来自本次 helper 执行结果，不允许由
  Host request 提供；
- v1 journal 在 production 中 fail-closed 拒绝并保留，不得按 v2 猜测；
- 单 session 最多 8 个 phase journal、单条有界、create-new + fsync 语义不变。

## 6. Recovery contract

### 6.1 显式 roots

Windows production recovery provider 必须显式接收 canonical `journal_root` 与
`shadow_root`，并验证：

- 与 configuration 相同，且与 `RecoveryRequest::journal_root` 一致；
- 两者非 reparse、本地、disjoint、仓库外；
- 读取 shadow 时只能使用 journal receipt 给出的 `shadow_id` 计算确定路径，并复核
  regular file、大小与 SHA-256；
- 不得扫描、删除或暴露 shadow root 中的无关文件。

### 6.2 全 family 解析

读取 family 后必须验证：

- phase 连续且最多 6 个（starting/open/writing/saved/closing/terminal）；
- helper identity 全 family 一致，pipe nonce 一致；
- `excel_identity` 在 writing 起完整且一致；
- workbook path、deadline、task/session 一致；
- `saved` 有合法 `save_receipt`，receipt 的 request id/path/range/scalar/digest 与
  saved journal 一致；
- closing/terminal 的 `shadow_disposition` 与 family 中是否存在 saved phase 一致；
- 任何未知字段、缺字段、重复 phase、非连续 phase、identity drift、v1 schema 或
  digest 漂移都返回 retained incident。

### 6.3 Phase cleanup matrix

| family 最高 phase / 证据 | 进程动作 | Journal | Shadow | clean? |
|---|---|---|---|---|
| `starting/open` + authenticated control-only `control_closed` + helper 已退出 + null Excel | 无 | 删除已验证 early journal | 预期不存在 | 是 |
| `starting/open` 无 clean evidence | null identity 不 kill；若已有完整匹配 identity 则只做 identity cleanup | 保留 | 保留 | 否 |
| `writing` | helper 缺失 + 完整匹配 Excel 时可 terminate tree；否则等待/incident | 保留 | 保留 | 否 |
| `saved` | 同上 | 保留 | 保留 | 否 |
| `closing/terminal`, no saved, `none` | identity cleanup 后确认 helper/Excel 不存在 | 无意外 shadow 时删除 | 意外存在则保留 | 是/否 |
| `closing/terminal`, saved, `committed` | 同上 | 文件 digest == post digest 且 shadow 已不存在时删除 | 存在即保留 | 是/否 |
| `closing/terminal`, saved, `rolled_back` | 同上 | 文件 digest == pre digest 且 shadow 已不存在时删除 | 存在即保留 | 是/否 |
| proof/identity/digest/parse/termination 任一失败 | 停止后续 destructive action | 保留 | 保留 | 否 |

硬规则：

- provider 永远不删除 shadow；
- `writing` 与 `saved` 永不因“helper/Excel 都不存在”而自动删 journal；
- `saved` 永不自动 rollback 或自动判定成功；
- proof 声明 shadow 已删除但文件仍存在时是 incident，不得反过来删除文件；
- 任意 retained 结果使 `RecoveryReceipt::is_clean=false`，Host 不得释放 L1 anchor、
  approval 或 grant。

## 7. Host startup/task-end/shutdown

### 7.1 Startup

1. 验证 provider、journal root、shadow root、timeout 与互斥关系；
2. 执行 `RecoveryMode::Startup` sweep；
3. 非 clean 时保存 incident、保持 Excel scalar-save gate 关闭；
4. clean 后才允许创建新 writable session；
5. 同一 Host 生命周期只执行一次 startup sweep。

### 7.2 Task-end

1. 关闭本 task recovery gate，拒绝新 open/write；
2. 令 writable session token 立即失效；
3. 根据 Runtime commit/verify 结果决定并执行 `rollback` 或 `finalize_saved`：
   - 不得只根据 Tool response；
   - 未 saved 的路径不得伪造 committed；
   - `save_attempted=false` 的未保存路径才允许 `close`；`save_attempted=true` 但未
     进入 saved 时必须 terminate helper 并让 recovery 保留 `writing` 证据；
4. 对仍 live 且已完成 close/rollback/finalize 的 helper 发送 `shutdown`，30 秒内
   等待 helper 退出并 reap；已 terminate 的 helper 只 wait/reap；
5. 执行 `RecoveryMode::TaskEnd { task_id, session_id }`；
6. 只有 clean receipt 才释放 L1 anchor/shadow、approval 与 grant；
7. 非 clean 保留全部证据并返回 typed incident。

### 7.3 Shutdown/restart

- 停止接收新 task/tool；
- 拒绝新 Excel invocation；
- 对所有 live session 执行 task-end 的上半段（disposition + shutdown + reap）；
- 执行 recovery sweep；
- clean 后才关闭 ToolBus；
- Host 重启不复用旧 pipe/token/lease/receipt；必须先 clean startup sweep。

## 8. Error mapping

不新增 `ErrorCode`：

| 条件 | ErrorCode |
|---|---|
| 非法字段/路径/范围/token/过期/跨 task/跨 ToolBus | `ToolInvalidArgs` |
| workbook/session 所属文件或工作表/name 不存在；合法 session 内 owned identity 漂移 | `TargetNotFound` |
| L1 anchor 不匹配、receipt/digest/shadow/readback 不一致、proof 缺失 | `VerifyFailed` |
| 既有 Excel、Protected View、冲突/宏/外链对话框、用户取消 | `UserInteraction` |
| helper/Excel live 或 deadline/hang 超时 | `TargetUnresponsive` |
| bounded 范围内 sharing/lock 可重试失败 | `Transient` |
| 文件/进程访问拒绝 | `PlatformPermission` |
| cleanup/registry/IPC/身份结构失败 | `Fatal` |
| production 所需 helper/client/Root 未装配 | `CapabilityMissing` |

规则：

- 工具、helper、recovery 均不得吞错或用默认值继续；
- `UserInteraction` 时不得自动关对话框或伪造用户选择；
- recovery 非 clean 的 Host incident 必须保留 code、stage、phase、journal id、
  retained 状态与 evidence reference；
- cleanup 失败不得返回成功。

## 9. Production gate

本 spec 已随 ADR-0121 Accepted 生效；在以下全部完成前，production surface 保持 NO-GO：

1. helper v2 control/journal、`finalize_saved` 与 `shadow_disposition` 实现和负向测试；
2. Windows helper client/supervisor 与显式 root/identity/timeout 回收；
3. recovery provider 支持 saved receipt、shadow 校验与 D8 清理矩阵；
4. agent-core private writable registry/handlers 与 Runtime L1 anchor 绑定；
5. 当前 wired runtime 上仓库内可重复的人类在场真实 Excel 验收：
   - 单次与 10/10 `finalize_saved` 成功保存；
   - 单次与 10/10 `rollback` 精确恢复；
   - Host kill/restart、helper crash 在 `writing` 与 `saved`；
   - Open/Close/Quit hang；
   - incident、shadow/journal 保留、用户文件不被隐式覆盖与最终 `EXCEL.EXE=0`；
6. T2.1 four read Tool production elevation 与真实单次/重复收敛；
7. 独立 review no P0-P2。

最终 adapter pack 卡才允许：

- 填写 `adapters/com.microsoft.excel/tools/tools.json` 的两个 T2.2 Tool，以及已完成
  gate 的 T2.1 Tool；
- 填写上述 `excel.range.write_and_save` L1 rollback recipe 与 T2.2 open 的
  `no_recovery`；
- 在 production assembly 显式启用 `AdapterKind::Excel` 的对应 surface；
- 注册 ToolBus 并执行真实 production smoke。

在此之前，`tools.json`、`rollback/recipes.json`、ToolBus Excel surface 必须保持空。
