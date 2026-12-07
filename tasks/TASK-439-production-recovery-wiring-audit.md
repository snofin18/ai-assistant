# TASK-439 Excel helper production recovery wiring audit

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / production recovery preflight

---

## write scope

- `tasks/TASK-439-production-recovery-wiring-audit.md`
- `docs/audits/excel-helper-production-recovery-wiring-readiness-2026-12-07.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

只读审计 Excel save helper recovery 从 test-only harness 接到 production Host 的结构性缺口，
给出 ADR-0117 的明确范围、推荐边界和实现前验收条件；本卡不修改 production API 或代码。

## In scope

- 核对 ADR-0113 / 0116 与 workflow spec 的 recovery 要求。
- 核对 `HostAssemblyInput`、`ProductionHost::release_task`、Host shutdown 和 platform trait。
- 确认 test-only supervisor/recovery 当前是否进入 library/production module graph。
- 输出 findings、两个集成方案与推荐方案。
- 输出 ADR-0117 必须冻结的字段、调用时机、错误/incident 映射与负向测试。
- 明确 production wiring 前的 stop conditions。

## Out of scope

- 不修改 `crates/**`、`apps/**`、protocol/schema、public trait、ErrorCode 或依赖。
- 不接 production Host、Helper supervisor、ToolBus、`tools.json`、rollback 或 assembly。
- 不启动 Excel、COM、工作簿或真实崩溃注入。
- 不创建或接受 ADR-0117；本卡只冻结其范围。

## 必须遵守

1. 本卡只读产品代码，不把审计结论冒充实现。
2. 所有 findings 必须引用当前文件/章节或 ADR/spec。
3. 推荐方案必须满足 core 不直接调用平台 API的铁律。
4. 未冻结 public API 与 task-end hook 前不得开始 production wiring。

## 验收

```powershell
cargo run -p xtask -- adr-index
cargo run -p xtask -- refscan
cargo run -p xtask -- card-check
cargo run -p xtask -- docscan
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-ledger
cargo fmt --all --check
git diff --check
```

预期：审计文档完整列出结构性缺口、方案对比和 ADR-0117 范围；无产品代码变化。

## DoD

- [ ] 完成 ADR-0113 / 0116 与 workflow spec recovery 要求对照。
- [ ] 完成 platform API、assembly、task-end 与 Host shutdown 缺口审计。
- [ ] 完成方案 A/B 对比并给出推荐。
- [ ] 明确 ADR-0117 的 API、调用时机、错误映射和验收矩阵。
- [ ] 产品代码、schema/API/ErrorCode、依赖与 production surface 零改动。
- [ ] 全部验收命令、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0113、ADR-0116 Accepted。
- TASK-437、TASK-438 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-439 Excel helper production recovery wiring audit
【目标】只读审计 production recovery 缺口并冻结 ADR-0117 范围
【write scope】仅：本卡、审计文档、Stage 2、PLAN、README、LEDGER
【铁律】core 不直接调平台 API；证据可追溯；无静默失败；未冻结契约不得接线
【禁止】不改 crates/apps/schema/API/ErrorCode/依赖；不接 production Host/ToolBus/
  tools.json/rollback/assembly；不启动 Excel/COM 或真实崩溃注入
【验收】adr-index/refscan/card/doc/hygiene/ledger/fmt/diff
【依赖】ADR-0113/0116 Accepted；TASK-437/438 Done
【疑问】无
```

### 2. 实际修改

- 新增 production recovery wiring readiness 审计，基线 `7e5d081`。
- 记录 F1-F6：test-only include、缺少 platform recovery trait、assembly 无 recovery 依赖、
  task-end 无 hook、Host startup/shutdown 无 sweep、真实 Host crash 验收缺失。
- 对比 platform trait + Host coordinator（A）与 core 直接调用 windows（B），推荐 A。
- 冻结 ADR-0117 必须覆盖的 10 项契约与 5 卡拆分建议。
- 明确 production wiring 的 stop conditions。

### 3. 验收记录

- `adr-index`、`refscan`、`card-check`、`docscan`、`hygiene`、`check-ledger`、
  `memory-counts`、`check-comments`、`cargo fmt --all --check`、`git diff --check`：
  全部 PASSED。

### 4. DoD 核对

- [x] 完成 ADR-0113 / 0116 与 workflow spec recovery 要求对照。
- [x] 完成 platform API、assembly、task-end 与 Host shutdown 缺口审计。
- [x] 完成方案 A/B 对比并给出推荐。
- [x] 明确 ADR-0117 的 API、调用时机、错误映射和验收矩阵。
- [x] 产品代码、schema/API/ErrorCode、依赖与 production surface 零改动。
- [x] 全部验收命令、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 无。

### 6. 新增长期记忆

- 无（审计结论先落卡与审计文档；ADR 接受后再进入 decisions）。

### 7. 遗留问题与下一步

- 下一步应先创建 ADR-0117 Proposed + spec clarification，再由人类接受。
- trait、Windows adapter、Host coordinator、真实 crash acceptance 必须分卡执行。

### 8. 外部证据

- implementation PR：#986，checks 22（21 success + 1 skipped），merge
  `b7546ff50aa90a32395322a8f58181725417fc79`。
- post-merge main CI：`47745342935` success。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- 是否认可 `release_task` 采用 additive recovery-aware 方法而不是 breaking 改签名。
- 是否认可 Host-owned coordinator 与 platform trait 的责任边界。
- 是否认可真实 Host/helper crash acceptance 继续作为 production gate。
