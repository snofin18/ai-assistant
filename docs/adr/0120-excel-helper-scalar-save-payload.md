# ADR-0120: Excel helper scalar-save payload and receipt contract

状态：**Accepted**（2026-12-14 人类明确批准；TASK-453 正式化）

日期：2026-12-14
Clarifies：ADR-0113、ADR-0114、ADR-0118
Supersedes：无
Superseded by：无
相关：TASK-451；TASK-452；TASK-453；TASK-444；TASK-450
落点：`docs/spec/excel-t22-production-save-workflow.md`

## 背景

Accepted workflow spec 已规定 `execute_scalar_save` 的 phase、bounded selector/scalar、
shadow、readback、save digest 与 rollback 边界，但当前 control payload parser 对
`execute_scalar_save` 仍只接受 exact `operation` 字段。Host、helper 和真实 COM runner
之间缺少唯一、可实现的 JSON shape，直接实现会产生三种风险：

1. Host 猜测字段名，导致 production 与 private runner 语义不一致。
2. helper 把“写入准备完成”误报成“保存成功”。
3. receipt 缺少 workbook metadata、range readback、文件 digest 或 shadow digest 的
   分层证据，无法作为 rollback 门。

本 ADR 已冻结 payload/receipt 形状；它不授权 production helper/COM/Tool surface 实现。

## 决策提案

### D1: `execute_scalar_save` exact request

请求 payload 使用 exact fields：

```json
{
  "operation": "execute_scalar_save",
  "workbook_path": "C:\\work\\book.xlsx",
  "selector": {
    "kind": "a1",
    "worksheet": { "kind": "name", "value": "Sheet1" },
    "start_row": 1,
    "start_column": 1,
    "end_row": 1,
    "end_column": 1
  },
  "scalar": { "kind": "text", "value": "hello" }
}
```

`workbook_path` 必须与 `start_session` / `open_writable` 的 canonical local absolute
`.xlsx` 路径一致。不得包含 `excel_identity`、PID、COM member、handle、shadow path 或任意
命令字段。

Allowed selector variants：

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

- `named_range.name` 为 1..=255 bytes；`scope` 必填且只能是 workbook 或 worksheet。
- worksheet scope 的 `value` 必须是非空 1..=255 bytes 的精确 sheet name。
- `worksheet.kind=name|ordinal`；name 为 1..=255 bytes，ordinal 从 1 开始。
- A1 使用 one-based inclusive bounds，遵循 `MAX_EXCEL_ROW` / `MAX_EXCEL_COLUMN`。
- A1 的声明范围最多 4096 cells；named range 的实际解析结果也必须复验最多 4096 cells，
  不能只信任声明或名称长度。
- 未知字段、重复字段、空范围、倒置范围、错误 kind、歧义 named-range scope、NUL 或相对
  路径均 fail-closed。

Allowed scalar variants：

```json
{ "kind": "blank" }
{ "kind": "boolean", "value": true }
{ "kind": "number", "value": 42.5 }
{ "kind": "text", "value": "bounded text" }
```

- number 必须 finite；text 必须非空、最多 256 KiB，不得包含 NUL，不得以公式触发前缀
  伪装公式。
- payload 总长最多 256 KiB；不允许 array/object cells、formula、comment、macro、chart 或
  任意 `raw_dispatch`。

### D2: helper execution order

helper 收到合法请求后固定执行：

```text
validate exact payload and bound session
  -> verify helper identity and owned Excel identity
  -> resolve selector through a scoped name or explicit worksheet
  -> verify actual range bounds and cell_count <= 4096
  -> capture workbook metadata fingerprint and pre-save file SHA-256
  -> create bounded file shadow under the helper's explicit root
  -> write one scalar through the closed COM port
  -> recalculate
  -> read back Value2 and Formula
  -> compare the requested scalar with normalized Value2 readback
  -> save
  -> read stable post-save file SHA-256 and post workbook fingerprint
  -> verify shadow SHA-256 equals pre-save file SHA-256
  -> publish saved journal
  -> return correlated accepted response with save_receipt
```

如果 selector resolution、实际 range bound、pre-shadow、write、recalculate、readback
comparison、save、post digest、journal 或 response 任一步失败，不得返回 `accepted`；必须
保留 journal、shadow、原文件 digest 与已经产生的 incident 证据，并按 Accepted spec 的
cleanup/rollback 分类返回 typed failure。

### D3: save receipt

成功 response 的 payload 使用 exact shape：

```json
{
  "operation": "accepted",
  "phase": "saved",
  "control_closed": false,
  "save_receipt": {
    "receipt_id": "request-id",
    "workbook_path": "C:\\work\\book.xlsx",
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
    "workbook_fingerprint_before": "sha256:<64 lowercase hex>",
    "workbook_fingerprint_after": "sha256:<64 lowercase hex>",
    "pre_file_sha256": "sha256:<64 lowercase hex>",
    "post_file_sha256": "sha256:<64 lowercase hex>",
    "shadow_id": "bounded-stable-shadow-id",
    "shadow_file_sha256": "sha256:<64 lowercase hex>",
    "value2_sha256": "sha256:<64 lowercase hex>",
    "formula_sha256": "sha256:<64 lowercase hex>",
    "saved_at_utc": 1796890000
  }
}
```

- `receipt_id` 必须等于 envelope `request_id`；不得生成无法关联的新 id。
- `resolved_range` 是结构化结果，不使用带引号/相对引用的自由文本地址：
  - A1 的 `a1_address` 固定为大写绝对形式 `$A$1` / `$A$1:$B$2`，不带 sheet；
  - named range 的 `resolved_range` 必须保留输入 `name` 与 `scope`，并记录解析后的
    实际 `a1_address`、rows、columns、cell_count；
  - rows/columns/cell_count 必须与 COM 解析后的实际 range 一致，且 <=4096 cells。
- `workbook_fingerprint_before/after` 必须使用 existing `Fingerprint` 的
  `sha256:<64hex>` 形态，并来自 `fingerprint_workbook` 的 metadata canonical material；
  它们不是文件内容摘要。
- `pre_file_sha256`、`post_file_sha256`、`shadow_file_sha256` 必须来自真实文件字节；
  `shadow_file_sha256` 必须等于 `pre_file_sha256`，否则不得进入 `saved`。
- `shadow_id` 是 helper 在显式 shadow root 下生成的稳定定位符，必须与 journal 同源；
  Host 只消费 id/receipt，不提供或猜测 shadow path。
- `value2_sha256` / `formula_sha256` 对 canonical row-major readback 计算，并使用
  `sha256:<64hex>` 形态；不把未受限单元格全文塞进模型回包。
- `scalar_readback_verified=true` 的判据固定为：
  - blank：Value2 为 blank/empty，Formula 为空；
  - boolean：Value2 与请求 boolean 精确相等；
  - number：Value2 与请求 finite f64 精确相等；
  - text：Value2 与请求非空文本精确相等，且未被解释为 formula。
- `phase=saved` 只能在 Save、scalar readback、stable post-save digest、shadow equality 和
  post fingerprint 全部成功后出现。
- post-save 文件 digest 必须在 helper 控制的有界共享读取窗口内连续两次读取一致；最多
  3 秒，超时或稳定值不一致返回 `TargetUnresponsive`，不得猜测成功。
- Formula 的 locale/等价表达式不参与 scalar 正确性判断；它只作为稳定 readback evidence
  写入 digest。
- response 与 journal 的 receipt 必须同源；不得先返回成功再补 journal。

### D4: failure projection

使用 existing typed errors，不新增 ErrorCode，并按以下优先级投影：

1. malformed/unknown/duplicate/over-bound payload：`ToolInvalidArgs`。
2. target workbook/worksheet/range/name 不存在：`TargetNotFound`。
3. owned Excel identity 在已验证 session 后漂移：`TargetNotFound`（沿用现有
   `verify_ownership` 语义）；receipt/readback/fingerprint 在同一 session 内不一致：
   `VerifyFailed`。
4. Protected View、模态/文件冲突对话框、更新链接、宏警告、只读提示：`UserInteraction`。
5. bounded timeout/helper live/hang：`TargetUnresponsive`。
6. OS sharing/lock transient 且 bounded retry 内可恢复：`Transient`。
7. permission：`PlatformPermission`。
8. partial cleanup 或不可分类失败：`Fatal`。

失败不得删除 shadow/journal；只有 rollback 成功且 target/post fingerprint 重新验证通过，
才允许 cleanup 并进入 terminal。

## 备选方案

| 方案 | 结论 | 理由 |
|---|---|---|
| A: closed exact JSON + layered receipt | 推荐 | 与 existing selector/scalar 语义一致，可做 exact parser 和 negative tests |
| B: 传递私有 Rust enum 的 opaque JSON | 拒绝 | 会把实现细节暴露成不稳定协议，且无法独立验证 |
| C: 传 cell array/full workbook JSON | 拒绝 | 放大 payload、绕过 4096-cell 边界，易把模型内容写入 COM |
| D: Host 生成 COM member / raw dispatch | 拒绝 | 违反 ADR-0113 helper ownership 和 closed payload 边界 |

## 影响

- ADR Accepted 后，control payload parser 增加 `ExecuteScalarSave` exact variant。
- helper binary 增加 closed save port，真实 COM runner 只执行已解析 enum。
- workflow spec 需要同批同步 D1/D3 的 exact field names。
- journal 增加 receipt 字段或 receipt digest；recovery 仍按 phase/identity 工作。
- 不新增 crate、依赖、公共 API、ErrorCode 或模型可见 Tool。

## 验证计划

ADR Accepted 后实现卡必须先完成：

- exact payload 正负矩阵：未知/重复字段、A1、scoped named range、worksheet name/ordinal；
- scalar 正负矩阵：blank/boolean/finite number/non-empty text、NUL、formula-like、256 KiB；
- range 4096/4097 cells 与 payload 262144/262145 bytes；
- scoped named range 的 workbook/worksheet 同名负测和解析后 bounds 复验；
- scalar readback 正向与错误值/旧值/错误区/空 text 负向；
- shadow、pre/post digest、readback、save 失败均保留证据且不返回 success；
- post-save digest 稳定化、protected-view/modal `UserInteraction` 与错误映射；
- helper crash / Host kill 的 recovery 只处理完整 identity-matched Excel；
- 真实临时 `.xlsx` 单次和 10/10 重复 save/restore，最终 `EXCEL.EXE=0`。

ADR 接受后的实现边界：

- workflow spec 必须与本 ADR 的 exact shape 同步；
- implementation 仍需独立卡完成 parser/helper/real COM/shadow/readback 与真实验收；
- 在 implementation 与 production gate 完成前，production `tools.json`/ToolBus/rollback/
  assembly 继续关闭。
