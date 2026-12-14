# spec: Excel T2.2 production save helper workflow

> 状态：**Accepted**（2026-11-30，TASK-421；2026-12-08 人类批准 ADR-0118 对 `open_writable` helper-owned identity 的澄清；依赖 ADR-0113 / ADR-0118 / ADR-0120 Accepted）
> 定位：production save helper process 的已接受实现契约，不代表 helper 已实现。
> 禁止在实现卡、真实崩溃验收和 production gate 完成前填写 production `tools.json`、ToolBus 或 assembly。

## 1. 范围

定义 Excel T2.2 production scalar save 的 helper process 边界：

- Host 与 helper 的进程生命周期；
- 有界、认证的本地 IPC；
- helper / Excel / journal identity；
- open、scalar write、recalculate、save、readback、rollback、cleanup；
- Host crash 与 helper crash 的 fail-closed 恢复；
- 人类在场验收和 production gate。

不定义具体 Tool JSON、rollback recipe、ToolBus envelope、数据库 schema 或 UI 字段。

## 2. 角色

### Host

- 产生 task/session 身份和审批结果；
- 启动 helper 并建立 pipe 连接；
- 发送封闭控制消息；
- 消费结构化 save result；
- 不直接接触 COM 指针或 shell。

### Excel save helper

- 独占一个 Excel application；
- 在 helper STA 线程执行 COM；
- 维护有界 journal、文件 shadow 和 save/rollback 状态；
- 在 Host 断连后按 grace deadline 自行收敛；
- 不提供通用命令执行或任意 COM 调用。

### Recovery supervisor

- 在 Host 启动或 task-end 时读取 journal；
- 只处理完整身份匹配的 helper / Excel；
- 失败保留 incident 和 journal，交人工处理。

> **ADR-0117 Accepted recovery boundary。** recovery wiring 必须在
> `assistant-platform-api` 的 `RecoveryProvider` 后执行：platform provider 负责 journal、
> identity、bounded process-tree termination 与 cleanup，Host 只负责 startup/task-end/shutdown
> 的调用时机、门禁顺序和结构化 incident。journal root 必须显式注入且有界；task-end 只有在
> clean recovery receipt 后才可释放 anchor/shadow/approval。该边界已随 ADR-0117 Accepted
> 生效；production `tools.json`、ToolBus、rollback 与 assembly 仍须等待 TASK-441 至
> TASK-444 和 production gate 完成。

## 3. IPC

Transport：

- Windows 本机 NamedPipe；
- pipe 名包含随机 nonce，拒绝 UNC/远程路径；
- 握手复用 `crates/ipc` 的 framing 和认证风格；若既有接口不兼容，必须先改 ADR，
  不得在实现中临时发明第二套 transport。

Message envelope：

- `schema_version`；
- `request_id`；
- `task_id` / `session_id`；
- `message_kind` 闭集；
- 有界 payload；
- 不可序列化的 COM/handle 字段一律拒绝。

允许的 message kind：

1. `start_session`
2. `open_writable`
3. `execute_scalar_save`
4. `rollback`
5. `heartbeat`
6. `close`
7. `shutdown`

拒绝通用 `run`、`exec`、`shell`、`powershell`、`macro`、`vba`、`raw_dispatch`、
`invoke_member` 及任意 COM name。

## 4. Identity 与 journal

journal 至少记录：

```text
schema_version
request_id
task_id
session_id
helper_identity
  process_id
  start_time_100ns
  executable_path
  pipe_nonce
excel_identity
  process_id
  start_time_100ns
  executable_path
workbook_path
phase
created_at_utc
deadline_utc
result_summary
```

`request_id` 与 `workbook_path` 在所有 phase 必填。`excel_identity` 使用同一字段
承载完整 object 或 `null`：

| phase | `excel_identity` |
|---|---|
| `starting` / `open` | 允许 `null` 或完整 object |
| `writing` / `saved` / `closing` / `terminal` | 必须完整 object |

`null` 只表示 Excel 尚未完成身份验证，不表示没有 owned Excel。

`open_writable` 请求只携带与 `start_session` 相同的本地绝对 `workbook_path`，
不得携带 `excel_identity`、PID、creation FILETIME、executable path 或 COM member。
helper 必须：

1. 在任何 Excel 创建前复核 helper identity、task/session、deadline、path 和 phase；
2. 拒绝任何既有或所有权不明的 `EXCEL.EXE`；
3. 由 helper 自己创建/打开 Excel；
4. 从真实进程句柄捕获完整 Excel identity；
5. 先成功发布完整 `writing` journal；
6. 再返回 correlated `accepted` response，并携带同一 `excel_identity`。

Host 不得创建 Excel、选择既有 Excel、手工注入 identity，或用 PID-only / 进程差集推断
ownership。`writing` journal 发布失败、identity 捕获失败或 response 发送失败时不得
进入可写状态；helper 必须关闭并有界 reap 本次 owned Excel，cleanup 失败保留证据并
返回 incident。

成功 response 的 identity 必须与最先发布的 `writing` journal 完全一致。Host 只消费
该响应，不把 identity 作为后续请求的授权凭据。

硬边界：

- 仓库外单 root；
- 单一 journal family；最多 8 个 active journal / session；
- 单条记录有固定 UTF-8/字段上限；
- 新建使用 create-new，原子发布；
- 身份缺失、未知 phase、重复唯一键、路径逃逸、`starting/open` 之外的 null
  Excel identity 或权限不足均 fail-closed；
- 不得把 token、完整文件内容或 COM 指针写入 journal。

## 5. 状态机

```text
starting
  -> open
  -> writing
  -> saved
  -> closing
  -> terminal
```

`starting/open` 可在 Excel 尚未创建或完成身份验证时发布 journal。进入 `writing`
前，`open_writable` 必须由 helper 创建 Excel、捕获完整 identity，并成功持久化
`writing` journal；随后 helper 才返回带 identity 的成功 response。

### 5.1 Control-only clean shutdown

helper 在尚未拥有 Excel 时，可以完成一次 control-only clean shutdown：

```text
start_session -> heartbeat -> shutdown
```

该分支只允许同时满足以下条件：

- 当前 phase 为 `open`；
- `excel_identity` 为 `null`；
- 当前进程从未收到过 `open_writable`；
- `open_writable_attempted` latch 为 `false`；
- `shutdown` payload、helper identity、request id 与 deadline 均通过校验。

收到任何 `open_writable` message kind 时，必须在 payload 校验、journal 发布和
identity 变更之前将 `open_writable_attempted` 永久置为 `true`；进程内不得重置。
control-only shutdown 不发布 `terminal` journal、不删除已有 `starting/open` journal，
只返回显式的 `control_closed` 结果并退出 helper。supervisor/recovery 只有在收到
匹配的 clean response、helper 已退出且 identity 匹配后，才允许清理 early journal；
部分删除失败必须返回 `Incident` 并保留剩余证据。

失败分支：

- `starting` 失败：不创建 Excel，不发布 journal 成功标记；
- `open` 失败：不写入用户文件，验证并清理已创建资源；
- `writing` 失败：保留 anchor/shadow/journal，禁止重试同一 session；
- `saved` 但 readback/fingerprint/digest 失败：不返回成功，进入 incident；
- rollback 失败：保留所有证据，要求人工处理；
- cleanup 失败：不得返回 terminal success。

## 6. Save 请求

Host 只能发送有界结构化请求：

- task/session/helper identity；
- workbook path（本地绝对 `.xlsx`）；
- A1 / named range selector；
- scalar only：boolean / finite number / bounded non-formula text / blank；
- 最大 4096 cells；
- 最大 256 KiB payload；
- 不允许 array/object/formula/comment/macro/chart。

helper 必须：

1. 校验消息和路径；
2. 验证 helper/Excel identity；
3. 捕获 pre-fingerprint 和原文件 digest；
4. 发布有界文件 shadow；
5. 写入、重算、读回 `value2` 与 `formula`；
6. 调用 Save；
7. 返回 post-save digest、post-fingerprint 和结构化 receipt；
8. 在失败路径保留 shadow/journal 证据。

### 6.1 ADR-0120 exact `execute_scalar_save` payload

本节以 ADR-0120 为 exact schema SSOT。请求 payload 只允许：

- `operation` = `execute_scalar_save`；
- `workbook_path`，必须与 `start_session` / `open_writable` 的 canonical local
  absolute `.xlsx` 路径逐字一致；
- `selector`，且只能为以下两种 one-of：
  - `kind=named_range`，字段为 `name` 与必填 `scope`；`scope.kind=workbook`，或
    `scope.kind=worksheet` 且 `scope.value` 为精确 worksheet name；
  - `kind=a1`，字段为 `worksheet`、`start_row`、`start_column`、`end_row`、
    `end_column`；`worksheet.kind=name|ordinal`，ordinal 从 1 开始。
- `scalar`，且只能为 `blank`、`boolean`、finite `number` 或 non-empty bounded
  `text`；text 不得含 NUL、不得伪装公式、最大 256 KiB。

selector 的声明范围与实际 COM 解析结果都必须满足 1..=4096 cells。named range 解析后
必须把实际 rows/columns/cell_count 写入 receipt；声明名与 scope 不能唯一解析时
fail-closed。payload 总长最大 256 KiB，禁止 array/object cells、formula、comment、macro、
chart、COM member、raw dispatch、Host-supplied Excel identity 或 shadow path。

### 6.2 execution order and layered evidence

helper 必须按以下顺序执行：

```text
validate exact payload and bound session
  -> verify helper and owned Excel identity
  -> resolve scoped selector and actual bounds
  -> capture workbook metadata fingerprint and pre-file SHA-256
  -> create bounded file shadow under the helper's explicit root
  -> write scalar through closed COM port
  -> recalculate
  -> read back Value2 and Formula
  -> verify requested scalar against normalized Value2
  -> save
  -> read stable post-file SHA-256 and workbook metadata fingerprint
  -> verify shadow SHA-256 equals pre-file SHA-256
  -> publish saved journal and correlated receipt
```

三层证据不得混写：

- `workbook_fingerprint_before/after`：existing `Fingerprint` 的
  `sha256:<64 lowercase hex>`，来自 `fingerprint_workbook` metadata canonical material；
- `value2_sha256` / `formula_sha256`：range row-major canonical readback digest；
- `pre_file_sha256` / `post_file_sha256` / `shadow_file_sha256`：真实文件字节 digest。

`shadow_file_sha256` 必须等于 `pre_file_sha256`。`shadow_id` 必须与 journal 同源，Host
不得提供 shadow path。post-save 文件 digest 在 3 秒内连续两次读取一致才算稳定；超时或
漂移返回 `TargetUnresponsive`。

`scalar_readback_verified=true` 的判据：

- blank：Value2 为 blank/empty，Formula 为空；
- boolean：Value2 与请求 boolean 精确相等；
- number：Value2 与请求 finite f64 精确相等；
- text：Value2 与请求 non-empty text 精确相等且未解释为 formula。

Formula 的 locale/等价表达式不参与 scalar 正确性门；它只作为稳定 readback digest 证据。
只有 Save、scalar readback、稳定 post-save digest、shadow equality 和 post fingerprint
全部成功后，helper 才能发布 `saved` journal 或返回 `phase=saved`。

### 6.3 successful receipt

成功 response 的 `save_receipt` 至少包含：

- `receipt_id`（必须等于 envelope `request_id`）；
- `workbook_path`；
- structured `resolved_range`：A1 的 `a1_address` 固定为大写绝对 `$A$1` /
  `$A$1:$B$2`（不带 sheet）；named range 保留 `name`/`scope` 并记录实际 bounds；
- 实际 `rows`、`columns`、`cell_count`；
- `scalar_kind` 与 `scalar_readback_verified=true`；
- `workbook_fingerprint_before/after`；
- `pre_file_sha256`、`post_file_sha256`、`shadow_id`、`shadow_file_sha256`；
- `value2_sha256`、`formula_sha256`、`saved_at_utc`。

response 与 journal 的 receipt 必须同源；不得先返回 success 再补 journal。

### 6.4 failure projection

使用 existing ErrorCode，优先级如下：

1. malformed/unknown/duplicate/over-bound payload → `ToolInvalidArgs`；
2. target workbook/worksheet/range/name 不存在 → `TargetNotFound`；
3. 已绑定 session 的 owned Excel identity 漂移 → `TargetNotFound`；同 session 内
   receipt/readback/fingerprint 不一致 → `VerifyFailed`；
4. Protected View、模态/文件冲突对话框、更新链接、宏警告、只读提示 → `UserInteraction`；
5. bounded timeout/helper live/hang → `TargetUnresponsive`；
6. bounded retry 内可恢复的 sharing/lock 冲突 → `Transient`；
7. permission → `PlatformPermission`；
8. partial cleanup 或不可分类失败 → `Fatal`。

失败不得删除 shadow/journal；只有 rollback 成功且 target/post fingerprint 重新验证通过，
才允许 cleanup 并进入 terminal。

## 7. Rollback

- 只能使用已成功保存并绑定 receipt 的 transaction；
- 必须同时验证 post-fingerprint 与 post-save file digest；
- restore 前重新验证目标路径、目标文件 digest 和 shadow digest；
- restore 失败不得删除 journal/shadow；
- 成功后执行有界 cleanup，只有 cleanup 成功才进入 terminal；
- 重复 rollback、未知 receipt、用户文件 drift 和证据缺失均 fail-closed。

## 8. Crash recovery

### Host crash

helper 检测 pipe/heartbeat disconnect 后：

1. 停止接受新请求；
2. 按 journal 和 task phase 保留证据；
3. 在 grace deadline 内尝试保存/rollback/close/quit；
4. 只对完整身份匹配的进程执行终止；
5. 收敛后删除 journal，失败保留并发布 incident。

### Helper crash

Recovery supervisor：

1. 读取 journal；
2. 验证 helper 完整身份与 phase-specific Excel identity；
3. Excel identity 为 `null` 时不得 kill；helper 仍匹配则等待，否则返回 incident；
4. 若 helper 已退出但 Excel identity 非空且仍匹配，只处理匹配的 Excel 进程树；
5. 若身份不完整或访问拒绝，不 kill，返回 incident；
6. 只有 helper/Excel 均确认不存在时才删除 journal。

### Host restart

- 不假定旧 session 有效；
- 不把旧 pipe/token 复用；
- 先做 journal recovery，再允许新 session；
- 恢复过程中不得把旧 receipt 送给模型为“仍可回滚”。

## 9. 人类在场验收

实现卡至少需要：

- 真实 `.xlsx` 单次 scalar save + save/restore digest；
- 10/10 重复 save/restore；
- Host kill 后 helper/journal 收敛；
- helper kill 后 supervisor 收敛或显式 incident；
- Open/Close/Quit hang；
- 最终 `EXCEL.EXE=0`；
- 用户文件未被隐式覆盖；
- 完整日志、journal、PR/CI/main CI 证据。

## 10. Production gate

本 spec 已 Accepted；在 production gate 完成前：

- production `tools.json` 保持空；
- ToolBus、rollback recipe、assembly 零注册；
- 不得创建模型可见 `excel.*` Tool；
- 不得用 fake/unit/test-only 证据替代真实 crash acceptance。

ADR-0113 和本 spec 已 Accepted；只有实现卡、真实崩溃验收、digest/process/incident
证据与独立 review 全部完成后，才允许另开 production assembly 卡。
