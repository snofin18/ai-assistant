# TASK-440 ADR-0117 production recovery boundary

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / production recovery contract

---

## write scope

- `tasks/TASK-440-adr-0117-production-recovery-boundary.md`
- `docs/adr/0117-production-recovery-boundary.md`
- `docs/adr/README.md`
- `docs/spec/excel-t22-production-save-workflow.md`
- `docs/memory/decisions.md`
- `MEMORY.md`
- `plans/stage-2-excel.md`
- `LEDGER.md`

## 目标

创建 ADR-0117 Proposed，冻结 Excel save helper production recovery 的 platform trait、
Host 调用时机、journal root 注入、incident 投影、清理顺序与真实崩溃验收门禁；
本卡只形成待人类批准的契约，不实现 production wiring。

## In scope

- 定义应用中立的 `RecoveryProvider` trait 边界，禁止 core 直接依赖 `windows` 或 shell。
- 冻结 startup、task-end、shutdown 的调用顺序和失败保留规则。
- 冻结 journal root、容量上限、timeout、receipt 与稳定 incident 投影。
- 在 workflow spec 增加明确标记为 Proposed、接受前不生效的恢复边界澄清。
- 拆分 TASK-441 至 TASK-444，并保持 production Tool surface 关闭。
- 更新 ADR 登记、决策记忆、阶段索引与 LEDGER。

## Out of scope

- 不修改 `crates/**`、`apps/**`、protocol/schema、public trait 实现或 ErrorCode。
- 不新增依赖，不实现 fake/Windows provider，不接 `HostAssemblyInput` 或 `ProductionHost`。
- 不在 `tools.json` 注册 Excel save，不接 ToolBus、rollback recipe 或 production assembly。
- 不启动 Excel/COM，不执行真实 Host/helper crash。
- 不把 ADR-0117 自行转为 Accepted；接受必须由人类明确批准。

## 必须遵守

1. platform trait 必须应用中立，不新增 Excel 专用公共 trait 或模型可见 Tool。
2. core/Host 不得导入 `windows` crate、调用 `std::process::Command` 或通用 shell。
3. 失败必须保留 journal、anchor、shadow 与 approval，并返回稳定 incident；不得只返回 `String`。
4. destructive recovery 前必须重新验证 helper/Excel 完整 identity，禁止只靠 PID 或路径。
5. Proposed spec 文本在接受前不得被实现当作生效契约。

## 验收

```powershell
cargo run -p xtask -- adr-index
cargo run -p xtask -- refscan
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-ledger
cargo run -p xtask -- memory-counts
cargo fmt --all --check
git diff --check
```

预期：ADR-0117 为 Proposed，spec 澄清明确未生效，登记表/决策索引/规模表一致；
产品代码、依赖、schema、API 与 production surface 零改动。

## DoD

- [ ] ADR-0117 Proposed 冻结 10 项 production recovery 契约。
- [ ] spec 明确区分 Proposed 澄清与当前生效规则。
- [ ] `RecoveryProvider` 应用中立，Host 不直接调用平台 API 或 shell。
- [ ] task-end、startup、shutdown 顺序和失败保留规则可执行、可测试。
- [ ] production ToolBus、`tools.json`、rollback 与 assembly 继续关闭。
- [ ] 全部文档门禁、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0113、ADR-0114、ADR-0116 Accepted。
- TASK-437、TASK-438、TASK-439 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-440 ADR-0117 production recovery boundary
【目标】冻结待批准的 platform recovery trait 与 Host orchestration 契约
【write scope】仅：本卡、ADR-0117、ADR 登记、workflow spec、decisions、MEMORY、Stage 2、LEDGER
【铁律】core 不直接调平台 API；无静默失败；契约先于实现；不得扩大 production surface
【禁止】不改 crates/apps/schema/API/ErrorCode/依赖；不实现 provider/assembly；
  tools.json、ToolBus、rollback 与真实 Excel/COM 继续关闭
【验收】adr-index/refscan/card-check/docscan/hygiene/check-ledger/memory-counts/fmt/diff
【依赖】ADR-0113/0114/0116 Accepted；TASK-437/438/439 Done
【疑问】无；ADR-0117 保持 Proposed，等待人类接受
```

### 2. 实际修改

- 新增 ADR-0117 Proposed，冻结应用中立的 `RecoveryProvider`、bounded request/receipt、
  显式 journal root、startup/task-end/shutdown 顺序、稳定 incident 与 Windows private rules。
- 将 `TASK-441` 至 `TASK-444` 固定为 trait/fake、Windows adapter、Host coordinator、
  真实 crash acceptance 四个后续切片。
- 在 workflow spec 加入明确标记为 Proposed、ADR 接受前不生效的恢复边界澄清。
- 更新 ADR 登记表、`docs/memory/decisions.md`、MEMORY 规模表、Stage 2 批次表和 LEDGER。

### 3. 验收记录

- `adr-index`：106 files，0 error / 0 warning，PASSED。
- `refscan`：1408 files，0 error / 0 warning，PASSED。
- `card-check`：343 files，0 error / 576 warning，PASSED（全部为既有骨架 warning）。
- `docscan`：806 files，0 error / 183 warning，PASSED（全部为既有文档 warning）。
- `hygiene`：0 error / 277 warning，PASSED（既有质量基线）。
- `check-ledger`：0 error / 0 warning，PASSED。
- `memory-counts`：0 error / 1 warning，PASSED（既有 `paint.md` 归档阈值 warning）。
- `cargo fmt --all --check`：exit 0。
- `git diff --check`：exit 0。

### 4. DoD 核对

- [x] ADR-0117 Proposed 冻结 10 项 production recovery 契约。
- [x] spec 明确区分 Proposed 澄清与当前生效规则。
- [x] `RecoveryProvider` 应用中立，Host 不直接调用平台 API 或 shell。
- [x] task-end、startup、shutdown 顺序和失败保留规则可执行、可测试。
- [x] production ToolBus、`tools.json`、rollback 与 assembly 继续关闭。
- [x] 全部文档门禁、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 当前 turn rollout 的 shell 选择仍需独立收口：截至证据写入时
  `bash=33 / cmd=0 / missing=0`；误填的 Bash 调用均由 ADR-0100
  PreToolUse hook 改写为 Windows PowerShell，未落到 WSL/bash。该事实不冒充为已解决。

### 6. 新增长期记忆

- 已向 `docs/memory/decisions.md` 追加 ADR-0117 Proposed 条目；接受前不作为生效契约。

### 7. 遗留问题与下一步

- 人类接受 ADR-0117 后再派发 TASK-441 platform trait 与 fake contract tests。
- TASK-442 至 TASK-444 依次完成 Windows adapter、Host coordinator 与真实崩溃验收。

### 8. 外部证据

- implementation PR：#988，checks 11/11 success，merge
  `68e4586d37f95e3ea3f2773c7b98c02169a0eb17`。
- post-merge main CI：`47752238408` success（10 success + 1 skipped）。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- 是否认可 `RecoveryProvider` 保持应用中立，Excel journal 语义只在 private adapter 内。
- 是否认可 additive recovery-aware task-end/shutdown 方法。
- 是否认可失败时先保留 journal/anchor/shadow/approval，成功后才清理。
