# ADR-0120: Excel helper scalar-save payload and receipt contract

状态：**Draft**（2026-12-14，等待人类裁决）

日期：2026-12-14
Clarifies：ADR-0113、ADR-0114、ADR-0118
Supersedes：无
Superseded by：无
相关：TASK-451；TASK-444；TASK-450
落点：`docs/spec/excel-t22-production-save-workflow.md`（Accepted 前不修改）

## 背景

Accepted workflow spec 已规定 `execute_scalar_save` 的 phase、bounded selector/scalar、
shadow、readback、save digest 与 rollback 边界，但当前 control payload parser 对
`execute_scalar_save` 仍只接受 exact `operation` 字段。Host、helper 和真实 COM runner
之间缺少唯一、可实现的 JSON shape，直接实现会产生三种风险：

1. Host 猜测字段名，导致 production 与 private runner 语义不一致。
2. helper 把“写入准备完成”误报成“保存成功”。
3. receipt 缺少 pre/post fingerprint、文件 digest 或 shadow digest，无法作为 rollback 门。

本 ADR 只冻结候选 payload/receipt 形状；Accepted 前不改变 production behavior。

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
{ "kind": "named_range", "name": "SalesData" }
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

- `named_range.name` 为 1..=255 bytes，必须由 workbook metadata 或 COM resolution 验证。
- `worksheet.kind=name|ordinal`；name 为 1..=255 bytes，ordinal 从 1 开始。
- A1 使用 one-based inclusive bounds，遵循 `MAX_EXCEL_ROW` / `MAX_EXCEL_COLUMN`。
- range 最多 4096 cells；所有 arithmetic 使用 checked arithmetic。
- 未知字段、重复字段、空范围、倒置范围、错误 kind 与 NUL/相对路径均 fail-closed。

Allowed scalar variants：

```json
{ "kind": "blank" }
{ "kind": "boolean", "value": true }
{ "kind": "number", "value": 42.5 }
{ "kind": "text", "value": "bounded text" }
```

- number 必须 finite；text 最多 256 KiB，不得包含 NUL，不得以公式触发前缀伪装公式。
- payload 总长最多 256 KiB；不允许 array/object cells、formula、comment、macro、chart 或
  任意 `raw_dispatch`。

### D2: helper execution order

helper 收到合法请求后固定执行：

```text
validate exact payload and bound session
  -> verify helper identity and owned Excel identity
  -> capture pre fingerprint and pre-save file SHA-256
  -> create bounded file shadow under the helper's explicit root
  -> resolve selector and write one scalar through the closed COM port
  -> recalculate
  -> read back Value2 and Formula
  -> save
  -> read back post fingerprint, post-save file SHA-256 and shadow SHA-256
  -> publish saved journal
  -> return correlated accepted response with save_receipt
```

如果 pre-shadow、write、recalculate、readback、save、journal 或 response 任一步失败，
不得返回 `accepted`；必须保留 journal、shadow、原文件 digest 与已经产生的 incident
证据，并按 Accepted spec 的 cleanup/rollback 分类返回 typed failure。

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
    "range_address": "Sheet1!A1",
    "rows": 1,
    "columns": 1,
    "cell_count": 1,
    "scalar_kind": "text",
    "pre_fingerprint": "<64 lowercase hex>",
    "post_fingerprint": "<64 lowercase hex>",
    "pre_file_sha256": "<64 lowercase hex>",
    "post_file_sha256": "<64 lowercase hex>",
    "shadow_sha256": "<64 lowercase hex>",
    "value2_sha256": "<64 lowercase hex>",
    "formula_sha256": "<64 lowercase hex>",
    "saved_at_utc": 1796890000
  }
}
```

- `receipt_id` 必须等于 envelope `request_id`；不得生成无法关联的新 id。
- `range_address` 是 helper 解析后的 canonical address；`rows/columns/cell_count` 必须与
  bounded selector 一致。
- pre/post fingerprint 是基于选定 workbook/range readback 的 deterministic SHA-256；
  file/shadow digest 必须来自真实字节；不得把候选字符串当成 digest。
- `value2_sha256` / `formula_sha256` 对 readback 的 canonical cell sequence 计算；不把
  未受限单元格全文塞进模型回包。
- `phase=saved` 只能在 Save、readback 和 post digest 全部成功后出现。
- response 与 journal 的 receipt 必须同源；不得先返回成功再补 journal。

### D4: failure projection

使用 existing typed errors，不新增 ErrorCode：

- malformed/unknown/over-bound payload：`ToolInvalidArgs`；
- helper/Excel identity 漂移或 receipt/fingerprint mismatch：`VerifyFailed`；
- target workbook/range/name 不存在：`TargetNotFound`；
- bounded timeout/helper live/hang：`TargetUnresponsive`；
- OS sharing/lock transient：`Transient`；
- permission：`PlatformPermission`；
- partial cleanup 或不可分类失败：`Fatal`。

失败不得删除 shadow/journal；只有 rollback 成功且 target/post fingerprint 重新验证通过，
才允许 cleanup 并进入 terminal。

## 备选方案

| 方案 | 结论 | 理由 |
|---|---|---|
| A: closed exact JSON + receipt | 推荐 | 与 existing selector/scalar 语义一致，可做 exact parser 和 negative tests |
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

- exact payload 正负矩阵：未知/重复字段、A1、named range、worksheet name/ordinal；
- scalar 正负矩阵：blank/boolean/finite number/text、NUL、formula-like、256 KiB；
- range 4096/4097 cells 与 payload 262144/262145 bytes；
- shadow、pre/post digest、readback、save 失败均保留证据且不返回 success；
- helper crash / Host kill 的 recovery 只处理完整 identity-matched Excel；
- 真实临时 `.xlsx` 单次和 10/10 重复 save/restore，最终 `EXCEL.EXE=0`。

在 ADR 未接受前：

- Accepted spec 不改；
- parser/helper/COM/production `tools.json`/ToolBus/rollback/assembly 不改；
- TASK-451 仅停留在 Review/Draft。
