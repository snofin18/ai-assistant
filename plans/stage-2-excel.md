# 阶段 2 — Excel L1 COM + Adapter 规范化

> TASK-444 已 **Done**：helper-owned Excel create/open 由 TASK-450 落地；人类在场的 Host kill/restart、helper crash orphan、Open/Close/Quit timeout、identity-matched recovery 与 digest 证据已由 PR #1050 / main CI `48498006316` 完成。
> TASK-446 已 **Done**：Draft ADR-0118 已提出并由 PR #1004 合并；它要求 helper 自己创建 Excel、持久化 `writing` journal 后返回 identity。ADR 接受前不修改 Accepted spec/control payload，也不恢复 TASK-444。
> TASK-447 **Done**：人类已批准 ADR-0118；ADR 已转 Accepted、同步 workflow spec，并关闭 `PL-121` / `DRIFT-444-1`。TASK-444 已由 TASK-450 解除实现阻塞并完成真实验收，PR #1050 / main CI `48498006316` 后 Done。
> TASK-449 **Done**：`serde` / `serde_core` / `serde_derive` 升至 `1.0.230`，fresh `cargo deny` 与 post-merge main CI 均通过。
> TASK-448 **Done**：ADR-0119 Accepted，要求 automation 的 model 继承建立它的当前人类 thread，禁止应用默认、配置默认、历史值或猜测；PR #1009 / main CI `48217939661` 已完成。
> TASK-450 **Done**：`open_writable` 已改为 helper-owned；request 只带 workbook path，helper 自己创建 Excel、捕获 identity、先写 `writing` journal 再返回同值 identity。PR #1020 checks 11/11，merge `81874e5`，main CI `48258373633` success。
> 周期 6~8 周　状态：**InProgress（2026-12-29）**；Stage 1 已完成；TASK-395 / TASK-396 / TASK-397 / TASK-398 / TASK-399 / TASK-400 / TASK-401 / TASK-402 / TASK-403 / TASK-404 / TASK-405 / TASK-406 / TASK-407 / TASK-408 / TASK-409 / TASK-410 / TASK-411 / TASK-412 / TASK-413 / TASK-414 / TASK-415 / TASK-421 / TASK-422 / TASK-423 / TASK-424 / TASK-425 / TASK-426 / TASK-427 / TASK-428 / TASK-429 / TASK-430 / TASK-431 / TASK-432 已完成；TASK-433 / TASK-434 / TASK-435 / TASK-436 / TASK-437 / TASK-438 / TASK-439 / TASK-440 / TASK-441 / TASK-445 / TASK-442 / TASK-443 / TASK-444 / TASK-450 / TASK-451 / TASK-452 / TASK-453 / TASK-454 / TASK-455 / TASK-456 / TASK-457 / TASK-458 / TASK-459 / TASK-460 / TASK-461 / TASK-462 / TASK-463 / TASK-464 / TASK-465 / TASK-466 / TASK-474 / TASK-475 / TASK-476 / TASK-477 / TASK-478 / TASK-479 / TASK-480 / TASK-481 已完成；ADR-0113/0114/0115/0116/0117/0120/0121 Accepted；production control loop、COM save 与 Tool surface 继续关闭。
> TASK-467 Done：Orchestrator 文档对账——刷新 `MEMORY.md` §1 到 Stage 2 稳定事实源，并更正本表 `TASK-395` 的完成状态标记；PR #1140 / merge `c7582001` / main CI `50204712153` success，仅治理文档。
> TASK-468 Done：新增默认 ignored 的真实 `assistant-excel-save-helper` 单次/10 次 scalar-save + rollback 验收驱动，普通测试覆盖 exact payload、配置失败与 receipt/journal 同源绑定；PR #1142 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `d6e428c` / main CI `50231134389` success，不启动真实 Excel/COM，不改 production surface。
> TASK-469 Done：人类在场真实执行 `assistant-excel-save-helper` 单次 1/1 与 10/10，仓库外安全 fixture 为 4900 bytes，所有 run 均为 6 journals、0 shadows、恢复源 digest、`EXCEL.EXE=0`；PR #1145 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `6298b28` / main CI `50246701887` success，不改产品/测试/依赖/schema。
> TASK-470 Done：只读 production gate readiness 审计完成；当前 NO-GO，缺 production Host helper caller/recovery wiring、当前 runtime crash/hang 真实验收、T2.2 Tool 契约与 T2.1 production elevation；`tools.json`/rollback recipes 保持空，PR #1147 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `9153897` / main CI `50704040114` success，不改产品/测试/依赖/契约。
> TASK-471 Done：Draft ADR-0121 与 Draft spec 冻结 T2.2 `open_writable` + `write_and_save` Tool、Host helper client 显式注入、Runtime L1/helper 双层 shadow、control/journal v2 `finalize_saved`/`shadow_disposition`、`save_attempted` latch 与 saved/writing recovery 保留矩阵；PR #1149 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `add8ecf` / main CI `50719529979` success，不改产品/测试/依赖/Adapter JSON/production surface。
> TASK-472 Done：人类明确批准 ADR-0121；ADR 与 T2.2 production Tool/Host helper-client spec 已正式转为 Accepted，ADR 登记表/决策索引/MEMORY 计数及 Stage 2/PLAN/README/LEDGER 同步；PR #1151 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `b80df7b` / main CI `50742445627` success；production `tools.json`/rollback recipe/ToolBus/assembly 与实现仍关闭。
> TASK-473 Done：按 ADR-0121 D6/D7 将私有 helper control/journal 升到 schema v2，新增 exact `finalize_saved`、`ShadowDisposition`、`save_attempted` latch 与 `Saved -> rollback|finalize_saved` 收口；真实 Windows runtime 在 post digest 与 retained shadow evidence 复验后清理 shadow，closing/terminal journal 记录 disposition；PR #1153 checks 22/22 completed（21 success + 1 skipped，0 failed，push `50753771912` / pull_request `50753778004`）/ merge `9b9381c` / main CI `50756003889` success；production Host/client/recovery、ToolBus、`tools.json`、rollback recipe 与 assembly 仍关闭。
> TASK-474 Done：按 ADR-0121 D5 / D9 第 2 步前半新增 production-private、doc-hidden 的 `ExcelSaveHelperClient` 与 library-private supervisor；显式校验 PE、canonical/仓库外/非 reparse/disjoint roots 与 timeout，固定 helper CLI，CSPRNG pipe nonce/环境 token、完整 helper identity、全 Host 单 active helper、单 in-flight request、response/receipt/range 校验及失败/Drop 固定回收已实现；真实 helper control-only 二进制测试、lib save_helper 202、client 3、supervisor 30、binary 7、acceptance 4（2 ignored）、workspace no-run、fmt/clippy 与治理门禁通过；PR #1168 checks 11/11 success（run `50969886025`）/ merge `371c05d` / main CI `50971777554` success（10 success + 1 skipped）；recovery v2、Host registry/ToolBus/`tools.json`/rollback/assembly 与真实 Excel/COM 继续关闭。
> TASK-475 Done：按 ADR-0121 D8 实现 Windows recovery provider 显式 canonical journal/shadow roots、schema v2 phase-specific journal/save_receipt/shadow_disposition 解析与 D8 清理矩阵；provider 永不删除 shadow，无 clean-control 证明的 `starting/open` 与全部 `writing/saved` 保留证据，只有验证后的 `closing/terminal` 可清理 journal；`WindowsRecoveryProvider::new` 改为显式 roots。recovery 45、lib save_helper 218、supervisor binary 33、client binary 3、helper binary 7、acceptance 4（2 ignored）与 workspace no-run 通过；PR #1170 checks 11/11 success（run `50996683357`）/ merge `62cab99d90ea26fc6071a54634e7562241119026` / main CI `50998785297` attempt 2 success（10 success + 1 skipped）；production Host/ToolBus/assembly 继续关闭。
> TASK-476 Done：按 ADR-0121 D2/D3/D4/D7 新增 production-private doc-hidden `assistant-agent-core::excel_t22`：单 active writable registry、opaque CSPRNG token source 注入与 15 分钟/task 边界、exact `open_writable`/`write_and_save` 输入解析、workbook SHA-256 前后复核、固定模型投影、Runtime L1 anchor 唯一绑定与 pre/post digest 对齐、receipt 独立校验、receipt pre-digest 不一致自动 rollback，以及 helper disposition + recovery clean 两阶段 task-end 收口；22 个定向测试、agent-core 243 passed/1 ignored、no-run、fmt、clippy 与 arch 通过；独立 review 首轮 3 P1 + 3 P2 全部修复，复审 No findings（P0-P3）；PR #1181 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `989f5b0f4d59e8a88596ca84b0419afdcec12cc1` / main CI `51272070905` attempt 1 success（10 success + 1 skipped）；concrete helper adapter、binary assembly、ToolBus、`tools.json`、rollback recipe、assembly 与真实 Excel/COM 继续关闭。
> TASK-477 Done：按 ADR-0121 D5/D7/D9 在 Windows binary composition root 新增私有 `excel_t22_windows` concrete helper-port adapter（不进入 Host 库 API），二进制根仅导出 `WindowsExcelT22CompositionRoot` 构造 facade；专用 worker 线程独占非 `Send` 的 `ExcelSaveHelperClient`，提供稳定 non-zero/domain-separated numeric journal ids、OS CSPRNG token source、closed selector/scalar/receipt/identity/phase 映射、固定阶段错误文本与 worker Drop join；`ExcelSaveHelperClient::terminate` 分阶段终止/reap 自有 helper、保留 durable early journals、所有终止/pipe-close 失败固定 `Fatal`，且仅在成功后释放全 Host permit。独立 review 首轮 1 P1 + 3 P2 + 1 P3、复审 2 P2 与最终复核 1 P2 均已修复并确认 No findings（P0-P2）。11 个 binary 定向测试、agent-core lib 243 passed/1 ignored、Windows client 14 / supervisor 5 / real binary 4、fmt/clippy 与 arch 通过；PR #1194 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `561a1027aa99baeb8e1debea4051b95ef35e6dcb` / main CI `51541624119` attempt 1 success（10 success + 1 skipped）。functional assembly 接线、当前 wired runtime 真实 Excel/COM 验收、ToolBus、`tools.json`、rollback recipe、assembly 与 production surface 继续关闭。
> TASK-478 Done：按 ADR-0121 D5/D7/D8/D9 在 Windows binary-private 模块新增 `WindowsExcelT22WiredRuntime`，从同一显式 `ExcelSaveHelperConfig` 先构造 `WindowsRecoveryProvider`，再组合 `WindowsExcelT22CompositionRoot` 的 concrete helper port/token source 与 `ExcelT22WritableHandlers`；startup/task-end/shutdown 使用同一 journal root/timeout，task-end 通过 `journal_ids` 映射 canonical 十进制 task/session。startup/shutdown 或 task-end 任一 provider error/非 clean receipt 都会持续阻塞后续 open/write/task-end。新增私有 `--excel-t22-runtime-check` 与真实二进制 integration 自检，不启动 helper/Excel/COM，错误不回显私有参数；7 个 wired runtime 定向测试、2 个 runtime-check integration、agent-core lib 243 passed/1 ignored、fmt/clippy/arch 通过；独立 review 首轮 1 P1 + 1 P2 + 1 P3 全部修复并复核 No findings；PR #1206 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `0c0d0c02439e48e05dd55c7bbb29928e2421d6f1` / main CI `52225065109` attempt 1 success。真实 Excel/COM crash/hang 验收与 ToolBus/`tools.json`/rollback recipe/assembly 继续关闭。
> TASK-479 Done：将 PR #1205 误落在 `docs/automations/` 的 holiday closeout 审计迁到 `docs/audits/2026-12-28-holiday-automation-chain-closeout.md`，恢复 PR #1206 冲突覆盖的 holiday LEDGER 行，并在 automation operations 固化直属文件白名单；不放宽 `automation-rounds`，不改产品/依赖/schema；PR #1208（22/22 contexts，21 success + 1 skipped）/ merge `1286e7e7` / main CI `52241088196` success；合并后 `automation-rounds --run-date 2026-12-28` PASSED。
> **TASK-480 Done（2026-12-29 Excel T2.2 wired runtime real crash/hang acceptance）**：8/8 人类在场真实 Excel/COM 场景全部通过（43.40s，最终 `EXCEL.EXE=0`、helper=0），修复 `capture_l1_anchor` 接线、跨域 fingerprint、abort 清理顺序、helper-kill guest stdin 写端持有和离线 drift 注入；PR #1211 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `22a1807f` / main CI `52428076941` success（10 success + 1 skipped，0 failed）；production surface 继续关闭。
> TASK-481 Done：新增默认 ignored 的 Excel T2.1 四只读 Tool 真实 Excel/COM 单次与 10/10 收敛验收；单次 1/1（4.30s）与 10/10（45.28s）均通过并保留仓库外证据；修复相对/绝对 cell 坐标映射与 shape 校验并补回归；PR #1213 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `926bd835` / main CI `52447888902` success（10 success + 1 skipped）；未改 production elevation、`tools.json`、ToolBus、assembly、公共 API/schema/依赖。
> 2026-11-23 automation 运行日已由 PR #817 收口；TASK-397 的 typed `HandlerFailure`
> 错误桥已由 PR #819 merge `2c412d5` / main CI `45305239489` success 合入；TASK-395 随后已由 TASK-397/398/399 证据与 TASK-400 closeout 收口为 Done。
> TASK-372 真实 Excel
> COM preflight 已通过并以 **GO** 进入 Adapter 契约正式化；TASK-373 六件套就绪审计 Done，
> PR #736 / main CI `43839388347` 已回填；TASK-374 已把六项缺口收敛为可裁决 ADR/spec 决策包
> 并完成 PR #738 / main CI `43863545233`；TASK-375 已完成 Excel COM
> ownership/watchdog 生命周期回归，PR #740 / main CI `43894628610` 已回填。TASK-376 的
> D1-D6 已由人类于 2026-11-17 一次性批准，ADR-0104 与三份 spec 已合入；下一步是
> protocol schema 1.1 + 通用只读 validator，而不是直接创建 Excel pack 或改运行时。
> TASK-377 已完成运行日报告，
> PR #744 / main CI `43942329504` 已回填。TASK-378 已补齐 2026-11-16 五份 automation
> 轮次证据，并把机器结果从 `0 / 1 / 0` 修正为 `5 / 6 / *`；同时登记
> `automation-rounds` 读取工作区而非 `origin/main` 的 ADR-0054 D3 实现偏差。TASK-379
> 已把计数源改为 main commit 快照并补五类 git 状态测试；TASK-379 已完成，PR #751 merge `fa87cae6`，main CI `44030156733` success。TASK-380 已完成 ToolSchema 1.1、`AdapterToolEnvelopeV1` 生成类型与 1.0/1.1 fail-closed 门禁，PR #753 merge `06a7fa9`，main CI `44048983726` success；通用只读 validator 仍待后续卡。
> TASK-381 已完成 validator 实施前提只读审计，PR #755 merge `bbefb97`，post-merge main
> CI `44057360138` success。D2 projection 生成算法与 omission report、D3/D4 既有运行时语义
> 到 binder JSON 的 mapping、D5 recipe JSON 联合和 D6 action/human/resume 字段仍需
> Accepted 细化；`DRIFT-381-1` 只阻塞 validator 产品代码，不影响本次审计收口。下一步先补
> ADR/spec clarification，再派发 validator implementation。
> TASK-382 已完成 rmcp/chrono 依赖修复：固定 `rmcp 3.11.0` contributor commit
> `a95b8045`，移除 chrono 且未新增 advisory ignore；PR #758 merge `6679141` / main CI
> `44219594025` success。PR #757 已基于新 main 重跑，checks 21 success + 1 skipped，
> merge `67deedf` / main CI `44221880362` success。
> TASK-383 已关闭 `DRIFT-381-1`：ADR-0105 与 `docs/spec/adapter-bundle.md` 冻结 canonical
> JSON、projection manifest、selector typed union、共享 catalog、rollback anchor 与 interrupt
> action/resume 联合；PR #760 merge `2ae5a19` / main CI `44231680015` success。本卡不实现
> validator、不迁移现有 pack。
> TASK-385 已建立 Verify postcondition machine registry：
> `crates/verify/src/postcondition-registry-1.0.json` 固定 11 个 Adapter-supported kind，
> 每个 kind 均由现有 `parse_postconditions` 样例验收；`visual_assert` 以非空 reason 显式排除。
> PR #762 merge `4f92ed8` / main CI `44256975571` success；registry 合并后由后续
> validator implementation 卡改为唯一 catalog 输入。
> TASK-384 已完成 **Done**：`adapter-validate --report-only`、generated
> `adapter-catalog-1.0.json` 与 D1-D6 负向矩阵已补强，xtask `574/574`、workspace tests /
> Clippy 全绿；TASK-385 合并后 catalog 改为直接消费 Verify registry，三种 constraints
> 已进入 generated catalog 与 validator，`DRIFT-384-1` 关闭；PR #764 merge `6860901` /
> main CI `44285258665` success。
> TASK-387 已完成 **Done**：ADR-0106 增加 rollback-only `close_created_target`，validator
> 已封闭 target kind、empty 条件、write/L2 metadata、tab/new tags 与 whole-window
> fingerprint；PR #777 merge `a23a344` / main CI `44476000127` success，用于解除后续
> Notepad `tab.new` 的假 L1 recovery 阻塞。
> TASK-388 已完成 **Done**：修复 interrupt match 可选字段被误当成必填的 validator
> 偏差；PR #779 merge `9d6d558` / main CI `44490394734` success，下游 Notepad pack
> 重基后已 7 files / 0 error 通过。
> TASK-386 / TASK-389 / TASK-390 已完成 **Done**：Notepad 六件套迁移到 bundle v1，
> structured selector policy 与 ToolSchema 1.1 `none_readonly` 已进入生产运行时；
> PR #795 merge `29fb10b` / main CI `44664709243` success。
> TASK-391 已完成 **Done**：Windows COM apartment ownership guard 与 `ComApartment<T>`
> 同生命周期绑定落地，UIA 线程本地复用；5 类 apartment 测试、反向模型与 !Send 约束通过。
> PR #797 checks 11/11 success，merge `092c79a` / main CI `44695688650` success。
> TASK-392 已完成 **Done**：首个 `com.microsoft.excel` safety shell bundle 已落地，
> 以 `XLMAIN/#32770` 两个 provisional selector 和六类 human-only interrupt 冻结安全边界；
> tools/rollback 保持空数组并锁定 capability ADR 阻塞。PR #799 checks 11/11 success，
> merge `92024e8` / main CI `45101893667` success。
> TASK-393 已完成 **Done**：ADR-0107 冻结七个 experimental `com.*` capability、风险下限与
> T2.1-T2.3 消费边界；共享 validator 强制 open sole-capability 与四类 write floor。
> PR #802 checks 11/11 success，merge `c23e76b` / main CI `45115059165` success。
> TASK-394 已完成 **Done**：ADR-0108 冻结 T2.1 四个 Tool、ToolBus-isolated opaque session、
> 4096 cells / 256 KiB bounds、独立 watchdog 与 task-end cleanup；实现前 tools.json 保持空，
> 真实 COM/GUI 未执行。PR #806 checks 11/11 success，merge `614062a` / main CI `45133625235` success。
> TASK-397 已完成 **Done**：ADR-0109 以 typed `HandlerFailure` 承载既有 `ErrorCode`，
> 13 类 code round-trip 与 ToolBus error envelope 测试通过；PR #819 merge `2c412d5` /
> main CI `45305239489` success，不建立第二套错误桥。
> TASK-398 已完成 **Done**：四个 Excel T2.1 pure handler 已包装为私有 `ToolHandler`，
> session identity 从 registry 派生，13 类错误无损映射，四成功路径与 typed failure 均经
> in-process ToolBus 验证；PR #821 merge `0d96d8e` / main CI `45316595521` success。
> `tools.json` 与 production assembly 仍为零改动。
> TASK-395 已完成 **Done**：test-only fake runtime、session registry、path/range/read-mode
> parser、四个纯逻辑 handler 与 22 个负向测试已落地；`DRIFT-395-1` 已由 ADR-0109 / TASK-397
> 解除。`tools.json` 仍为空；按 ADR-0110，下一步先完成 private COM runner、真实 COM/GUI 与人类
> 在场 `.xlsx` 验收仍待后续。round 3 的 `DRIFT-395-2` 已由 TASK-396 运行日收口，保留历史记录。
> TASK-403 已完成 **Done**：test-only `ExcelT21Runtime` 私有映射到 `ExcelComRunner`，
> fake port 验证重复 open/read/close 的 handle/worker 收敛；PR #858 checks 22
>（21 success + 1 skipped），merge `9bb006a` / main CI `45597702500` success；
> 本轮未运行真实 COM，生产 tools/ToolBus 继续为空。
> TASK-404 已完成 **Done**：test-only `ExcelL1AnchorStore` 从 opened workbook 派生
> ToolBus session / task / owned process / workbook / worksheet identity，绑定有界
> `value2` 值快照、内存 workbook 影子副本与既有 `L1Snapshot + ShadowCopy` anchor；
> 覆盖绝对 cell 坐标及写前/写后/回滚前 identity + fingerprint 漂移，专项 26 passed。
> PR #861 merge `0435419` / main CI `45641443101` success；真实文件复制/恢复、
> 真实写入与 production 注册仍未开放。
> TASK-405 已完成 **Done**：test-only 私有 scalar write 输入门直接解析原始 JSON 词法，
> 保留 number 精度并拒绝 array/object、公式/Default_Ignorable 前缀、256 KiB 超界输入；
> 合法 scalar 再复用 TASK-404 的 pre-fingerprint single-use 写前准备。PR #865 checks
> 22（21 success + 1 skipped），merge `a5c5534` / main CI `45665526687` success；
> 真实写入/保存/恢复与 production 注册仍未开放。
> TASK-406 已完成 **Done**：test-only 私有 scalar range write port 绑定 anchor canonical
> address/worksheet/dimensions，固定 write → recalculate → Value2 → Formula →
> post-fingerprint，任一端口或双读失败均不记录 post 且禁止同 anchor 重试。PR #867
> checks 22（21 success + 1 skipped），merge `0426cd6` / main CI `45687778120` success；
> 真实写入/保存/恢复与 production 注册仍未开放。
> TASK-407 已完成 **Done**：新增 `#[cfg(test)]` writable open、`Range.Value2` scalar
> property put、`Application.Calculate` 与 `Workbook.Save`；真实 COM 临时副本验收已完成
> 单/双 cell 写入、`.Value2/.Formula` raw 校准、保存 digest 变化、shadow restore 与
> `EXCEL.EXE=0`。PR #870 merge `fc024e4` / main CI `45743239854` success；production
> `tools.json`、ToolBus、rollback、assembly 与公共 API 仍零改动。
> TASK-408 已完成 **Done**：新增 `tools/audit-rollout-shell.ps1`，用
> `FileShare.ReadWrite | Delete` + 严格 UTF-8 流式读取活跃 rollout，按逻辑 `turn_id`
> 合并多段 `turn_context` 并统计 `exec_command` shell。实测上一 TASK-407 turn 为
> PowerShell 194 / bash 54 / cmd 0；PR #872 merge `b8afc7a` / main CI
> `45753779989` success。
> TASK-409 已完成 **Done**：真实 Excel COM 连续 10/10 使用新 runner、进程、session
> 与工作簿副本；每轮 Save 后 digest 改变，shadow restore 回源 digest，源 fixture
> 不变，旧 handle 拒绝，最终 `EXCEL.EXE=0`。after-write failure injection 回收
> owned Excel；after-open 20 秒 watchdog 以 journal + Job 成员相关性复核 handle
> 后终止，Job 成员 6 → 0。PR #874 merge `b18603c` / main CI
> `45773046164` success；production `tools.json`、ToolBus、rollback、assembly、
> schema、公共 API 与依赖仍零改动。
> TASK-410 已完成 **Done**：只读对照 ADR-0108 D8/D9、current production
> `ExcelComRunner` 与 TASK-409 harness，识别 durable journal、独立 watchdog、
> unbounded join、cleanup 错误映射、verified termination、production task-end caller、
> ownership creation race 与 closing 状态顺序缺口。PR #876 merge `e6a6696` / main CI
> `45783616793` success；production 代码与 Tool surface 仍零改动。

## In scope

- `platform/windows` 内建立最小、可审计的 COM 生命周期与调用边界。
- 正式化 `adapter.toml`、App Map、selector、tool、rollback、interrupts 的声明式契约。
- 交付 `com.microsoft.excel` Adapter 数据包，接入 T2.1/T2.2/T2.3。
- Excel 写入一律按 L1（值快照 + 文件影子副本）建模，禁止声明为 L0。
- Protected View、文件占用/只读、AutoSave/OneDrive、模态对话框前置探测。
- 命名区域优先于 A1 引用；断言明确使用 `.Value2` / `.Formula` / `.Text`。
- COM 对象、Excel 进程与临时文件必须具备成功/失败路径回收证据。

## Out of scope

- Word / PowerPoint / Outlook；宏运行、VBA 注入、外部链接执行。
- 通用 `run_shell` / `run_powershell` / 通用 COM 任意调用工具。
- `DisplayAlerts=false` 或任何静默覆盖确认属性。
- 真实业务工作簿、云端 OneDrive/SharePoint 写入、无人值守 L3 操作。
- 在 Stage 2 preflight 完成前新增 COM 依赖、平台模块或公共 schema。

## 批次表

| 批次 | 卡号 | 合作方 | 卡片文件 | 状态 |
|---|---|---|---|---|
| 0 | **TASK-372 ✅** | 环境/架构 | `tasks/TASK-372-excel-com-preflight.md` | Done（COM preflight passed；PR #734 checks 11/11；main CI `43825737477` success） |
| 1a | **TASK-373 ✅** | 架构/治理 | `tasks/TASK-373-adapter-contract-readiness-audit.md` | Done（PR #736 checks 11/11；merge `2fab59f`；main CI `43839388347` success） |
| 1a.1 | **TASK-374 ✅** | 架构/治理 | `tasks/TASK-374-adapter-contract-adr-decision.md` | Done（PR #738 checks 11/11；merge `7e5805c`；main CI `43863545233` success） |
| 1a.2 | **TASK-375 ✅** | Windows platform/eval | `tasks/TASK-375-excel-com-lifecycle-failure-evidence.md` | Done（PR #740 checks 11/11；merge `c5cb52f`；main CI `43894628610` success；5 场景 ownership/watchdog 回归） |
| 1 gate | **TASK-376 ✅** | 架构/治理 | `tasks/TASK-376-adapter-contract-adr-spec-landing.md` | Done（D1-D6 已获人类批准；PR #749 checks 21 success + 1 skipped；merge `f29ae61`；main CI `44015728457` success） |
| 2b evidence | **TASK-377 ✅** | automation/治理 | `tasks/TASK-377-automation-run-day-report-2026-11-16.md` | Done（PR #744 checks 11/11；merge `9b2b9d8`；main CI `43942329504` success；运行日报告） |
| 2b evidence | **TASK-378 ✅** | automation/治理 | `tasks/TASK-378-automation-round-evidence-backfill-2026-11-16.md` | Done（PR #747 checks 21 success + 1 skipped；merge `bccc7c9`；main CI `43997916273` success；round 1~5 已补齐，计数来源偏差已登记） |
| 2b evidence | **TASK-379 ✅** | automation/治理 | `tasks/TASK-379-automation-rounds-main-only-source.md` | Done（PR #751 checks 21 success + 1 skipped；merge `fa87cae6`；main CI `44030156733` success；main-only 快照 + 有界 Git 清理） |
| Adapter schema | **TASK-380 ✅** | protocol/治理 | `tasks/TASK-380-protocol-tool-schema-1-1.md` | Done（PR #753 checks 21 success + 1 skipped；merge `06a7fa9`；main CI `44048983726` success；validator 后续） |
| 1 preflight | **TASK-381 ✅** | 架构/治理 | `tasks/TASK-381-adapter-bundle-validator-readiness.md` | Done（审计完成；PR #755 merge `bbefb97`，main CI `44057360138` success；`DRIFT-381-1` 阻塞下游 validator，下一步补 Accepted ADR/spec） |
| dependency gate | **TASK-382 ✅** | 依赖/治理 | `tasks/TASK-382-rmcp-chrono-rustsec-remediation.md` | Done（固定 `rmcp` commit `a95b8045`；chrono 已移除；PR #758 merge `6679141`；PR #757 merge `67deedf`；main CI `44221880362` success） |
| validator contract | **TASK-383 ✅** | 契约/架构 | `tasks/TASK-383-adapter-validator-machine-profile.md` | Done（ADR-0105 + `docs/spec/adapter-bundle.md` 冻结 D2-D6；PR #760 merge `2ae5a19`；main CI `44231680015` success） |
| registry prerequisite | **TASK-385 ✅** | Verify/治理 | `tasks/TASK-385-verify-postcondition-registry.md` | Done（machine registry + parser 同步测试；PR #762 merge `4f92ed8`；main CI `44256975571` success） |
| validator implementation | **TASK-384 ✅** | xtask/治理 | `tasks/TASK-384-adapter-validate-report-only.md` | Done（catalog 从 Verify registry 生成并携带 constraints；51 个 adapter 测试全绿；PR #764 merge `6860901`；main CI `44285258665` success） |
| rollback builtin | **TASK-387 ✅** | Adapter contract | `tasks/TASK-387-rollback-created-tab-builtin.md` | Done（ADR-0106 + validator 正负矩阵；不新增模型可见 Tool；PR #777 merge `a23a344`；main CI `44476000127` success） |
| interrupt contract repair | **TASK-388 ✅** | xtask/契约 | `tasks/TASK-388-interrupt-optional-match-fields.md` | Done（可选 match 字段 union + 空白字段拒绝测试；PR #779 merge `9d6d558`；main CI `44490394734` success；下游 Notepad pack 0 error） |
| runtime policy repair | **TASK-389 ✅** | agent-core/契约 | `tasks/TASK-389-runtime-selector-on-not-found.md` | Done（structured `on_not_found` + legacy string 兼容；PR #794 merge `9658bf0`；main CI `44658088616` success） |
| Notepad bundle convergence | **TASK-386 ✅** | Adapter/系统 | `tasks/TASK-386-notepad-adapter-bundle.md` | Done（pack v1；PR #795 merge `29fb10b`；main CI `44664709243` success） |
| runtime ToolSchema repair | **TASK-390 ✅** | tool-bus/agent-core | `tasks/TASK-390-runtime-tool-schema-1-1.md` | Done（ToolSchema 1.1 + `none_readonly` 深 runtime；PR #795 merge `29fb10b`；main CI `44664709243` success） |
| COM apartment guard | **TASK-391 ✅** | Windows platform | `tasks/TASK-391-com-apartment-guard.md` | Done（`ComApartment<T>` 将值与 guard 绑定；UIA 线程本地复用；`S_OK`/`S_FALSE`/错误/panic 配平、反模型与 !Send；PR #797 merge `092c79a`；main CI `44695688650` success） |
| 1 | 待派单 | 架构/治理 | dispatch 时创建 | 未开始（通用只读 Adapter bundle validator） |
| 2 | 待派单 | Windows platform | dispatch 时创建 | 未开始（COM apartment/生命周期/回收与负向测试） |
| 3 | **TASK-392 ✅** | Excel Adapter | `tasks/TASK-392-excel-adapter-safety-pack.md` | Done（safety shell bundle + Protected View/AutoSave/interrupts；2 shell targets / 6 interrupts；COM tools 等待 capability ADR；PR #799 merge `92024e8`；main CI `45101893667` success） |
| 3a | **TASK-393 ✅** | 架构/治理 | `tasks/TASK-393-excel-com-capability-vocabulary.md` | Done（七个 experimental `com.*` capability ADR；open sole-capability + 四类 write floor；PR #802 merge `c23e76b`；main CI `45115059165` success） |
| 3b | **TASK-394 ✅** | Excel T2.1 contract | `tasks/TASK-394-excel-t21-readonly-tool-contract.md` | Done（四 Tool、ToolBus-isolated session、4096 cells / 256 KiB、ownership/watchdog/cleanup；PR #806 merge `614062a`；main CI `45133625235` success） |
| 4 | **TASK-395 ✅** | Excel T2.1 | `tasks/TASK-395-excel-t21-fake-runtime-session-handlers.md` | Done：fake runtime/session/parser/纯逻辑 handlers + 22 tests 已落地；两轮 review 5 P1 + 4 P2 已修复；`DRIFT-395-1` 已由 ADR-0109 / TASK-397 解除 |
| 4b evidence | **TASK-396 ✅** | automation/治理 | `tasks/TASK-396-automation-run-day-report-2026-11-23.md` | Done（round 3 + 2026-11-23 运行日报告；PR #817 merge `ed1c177`；main CI `45249757927` success；未改产品代码或 `tools.json`） |
| 4c bridge | **TASK-397 ✅** | ToolBus/治理 | `tasks/TASK-397-toolbus-handler-error-bridge.md` | Done（ADR-0109 typed `HandlerFailure`；13 类 ErrorCode round-trip；PR #819 merge `2c412d5`；main CI `45305239489` success） |
| 4d wrappers | **TASK-398 ✅** | Excel/ToolBus | `tasks/TASK-398-excel-t21-toolbus-handler-wrappers.md` | Done（四 wrapper + registry-derived session id + 13-code mapping；PR #821 merge `0d96d8e`；main CI `45316595521` success；production/tools.json 零改动） |
| 4e runner prototype | **TASK-399 ✅** | Windows platform | `tasks/TASK-399-excel-t21-com-runner-prototype.md` | Done（ADR-0110 gate 顺序；test-only dedicated worker + capacity-1 FIFO + bounded shutdown/cleanup + Windows IDispatch 编译后端；8/8 runner tests；PR #823 merge `b27ff85` / main CI `45338066396` success；tools.json/rollback/ToolBus 零改动） |
| 4f evidence | **TASK-400 ✅** | automation/治理 | `tasks/TASK-400-task395-closeout-round-evidence.md` | Done（TASK-395 closeout + 2026-11-24 round 1 evidence；PR #825 merge `d72ed16` / main CI `45366856008` success；docs-only） |
| 4g injection + smoke | **TASK-401 ✅** | Windows platform / agent-core boundary | `tasks/TASK-401-excel-t21-runner-injection-boundary.md` | Done（ADR-0111 窄公共 runner handle；真实 COM 单 `.xlsx` open/read/close 通过，digest 不变且 `EXCEL.EXE=0`；production tools/ToolBus 零注册；PR #851 merge `c629434` / main CI `45533518843` success） |
| 4h read surface | **TASK-402 ✅** | Windows platform | `tasks/TASK-402-excel-t21-read-surface.md` | Done（ADR-0112、完整只读 metadata/range/fingerprint/ownership；专项 14 passed / 1 ignored，真实 COM 1 passed、digest 不变且 `EXCEL.EXE=0`；PR #853 merge `d958b52` / main CI `45559864439` success） |
| 4i private mapping | **TASK-403 ✅** | agent-core / Windows runner | `tasks/TASK-403-excel-t21-platform-runtime-mapping.md` | Done（test-only private adapter；fake port 10 passed / 1 ignored；独立 review no P0-P2 findings；PR #858 merge `9bb006a` / main CI `45597702500` success；真实 COM 尚未执行；生产 tools/ToolBus 保持空） |
| 5 | 待派单 | Undo/L1 | dispatch 时创建 | 未开始（文件影子副本 + 值快照 + 冲突检测） |
| 5a L1 anchor | **TASK-404 ✅** | agent-core / L1 | `tasks/TASK-404-excel-t22-l1-anchor-preparation.md` | Done（opened-workbook identity + absolute cells + value snapshot + in-memory shadow copy + identity/fingerprint conflict；专项 26 passed，最终 review no P0-P2；PR #861 merge `0435419` / main CI `45641443101` success；真实文件副本/恢复与 production 注册未开放） |
| 6a scalar input gate | **TASK-405 ✅** | agent-core / L1 | `tasks/TASK-405-excel-t22-scalar-write-input-gate.md` | Done（test-only 原始 JSON scalar 词法、公式/Default_Ignorable 前缀拒绝、256 KiB 边界与 pre-fingerprint 写前准备；专项 7 passed；最终 review no P0-P2；PR #865 merge `a5c5534` / main CI `45665526687` success） |
| 6b private write port | **TASK-406 ✅** | agent-core / L1 | `tasks/TASK-406-excel-t22-private-write-port.md` | Done（anchor-bound selector/address/dimensions + single-use write/recalculate/Value2/Formula/post-fingerprint；专项 12 passed，最终 review no P0-P2；PR #867 merge `0426cd6` / main CI `45687778120` success；production Excel surface 仍为空） |
| 6c real write calibration | **TASK-407 ✅** | Windows platform / Excel COM | `tasks/TASK-407-excel-t22-real-com-write-acceptance.md` | Done（test-only writable open + scalar property put + Calculate + Save；真实 COM 单/双 cell 写入、Value2/Formula 双读、save/restore digest、EXCEL.EXE=0、review no P0-P2；PR #870 checks 11/11，merge `fc024e4` / main CI `45743239854` success） |
| evidence guard | **TASK-408 ✅** | automation/evidence | `tasks/TASK-408-rollout-shell-audit-strict-utf8.md` | Done（严格 UTF-8/共享读取/按 turn shell 审计；TASK-407 turn 精确 bash=54，复审 no P0-P2；PR #872 checks 11/11，merge `b8afc7a` / main CI `45753779989` success） |
| 6d repeated write convergence | **TASK-409 ✅** | Windows platform / Excel COM | `tasks/TASK-409-excel-t22-repeated-write-convergence.md` | Done（test-only 10/10 真实 COM 重复写入、逐轮 digest/stale handle/process convergence、after-write failure injection、after-open watchdog；review no P0-P2；PR #874 checks 22（21 success + 1 skipped），merge `b18603c` / main CI `45773046164` success） |
| 6e production cleanup audit | **TASK-410 ✅** | Windows platform / lifecycle | `tasks/TASK-410-excel-t22-production-cleanup-boundary-audit.md` | Done（ADR-0108 D8/D9 对照审计；durable journal/watchdog/unbounded join/cleanup 错误映射/verified termination/task-end caller/creation race/closing 状态缺口；review no P0-P2；PR #876 merge `e6a6696` / main CI `45783616793` success） |
| 6f ownership journal | **TASK-411 ✅** | Windows platform / lifecycle | `tasks/TASK-411-excel-t22-platform-private-ownership-journal.md` | Done（platform-private journal schema v1、MoveFileExW no-replace 原子发布、8-file 上限、session 级 opening/closing 收敛、cleanup 失败保留与 D9 映射；专项 182 passed / 8 ignored，host+Linux/macOS clippy、全量测试与 doctest 全绿；独立 review no P0-P2；PR #878 checks 22（21 success + 1 skipped），merge `1862df8` / main CI `45798133151` success；production Excel surface 仍为空） |
| 6g watchdog | **TASK-412 ✅** | Windows platform / lifecycle | `tasks/TASK-412-excel-t22-platform-private-watchdog.md` | Done（process-internal watchdog、arm 即 capture + 50 ms tracked-tree refresh、完整 identity 后 verified process-tree termination、256 handles / 8 snapshots 上限、snapshot-time FILETIME ceiling、sticky monitor error、bounded startup quarantine、三层 deadline；专项 196 passed / 8 ignored，workspace tests/doctest、host/Linux/macOS Clippy 与全量门禁全绿；独立 review no P0-P2；PR #880 checks 22（21 success + 1 skipped），merge `0571dce` / main CI `45823476783` success） |
| 4j task-end shutdown | **TASK-413 ✅** | agent-core / lifecycle | `tasks/TASK-413-excel-t21-private-task-end-shutdown.md` | Done（私有 running/closing/terminal、open 与 session 注册同锁线性化、全部 session 先 closing、runner 独立 mutex 与失败 mapping 保留；专项 6 passed，Excel 域 88 passed / 1 ignored，workspace/doctest、Clippy 与全量门禁全绿；review no P0-P2；PR #882 checks 22（21 success + 1 skipped），merge `58ceb69` / main CI `45845203826` attempt 2 success） |
| 6h file shadow | **TASK-414 ✅** | agent-core / L1 | `tasks/TASK-414-excel-t22-l1-file-shadow-copy-port.md` | Done（test-only filesystem shadow-copy port、repo-external owned root、create-new + SHA-256、staged target conflict gate、no-replace hard-link restore 与 evidence retention；专项 13 passed，Excel 域 103 passed / 1 ignored，workspace/doctest、Clippy 与全量门禁全绿；独立 review no P0-P2；PR #884 checks 22（21 success + 1 skipped），merge `8f2bb74` / main CI `45870164073` success；production Excel surface 仍为空） |
| 6i scalar file transaction | **TASK-415 ✅** | agent-core / L1 | `tasks/TASK-415-excel-t22-l1-scalar-file-transaction-coordinator.md` | Done（test-only scalar file-transaction coordinator、捕获前输入门、anchor+write-port+file-shadow 组合、借用 receipt 的 post-fingerprint + saved-file digest 双门回滚、失败证据保留与 cleanup；专项 7 passed，Excel 域 110 passed / 1 ignored，workspace/doctest、Clippy、77.96% coverage 与全量门禁全绿；独立 review no P0-P2；PR #887 checks 22（21 success + 1 skipped），merge `e91ecdf` / main CI `45884850506` success；production Excel surface 仍为空） |
| 6j production save helper contract | **TASK-421 ✅** | Excel T2.2 / ADR + spec | `tasks/TASK-421-excel-production-save-helper-contract.md` | Done（ADR-0113 Proposed + Draft workflow spec；helper process、认证 IPC、完整 identity、bounded journal、save/rollback、Host/helper crash recovery、production gate；PR #900 merge `f843486` / main CI `46338736861` success；ADR/spec 待批准，helper/IPC/COM save/ToolBus/tools.json/rollback/assembly 未实现） |
| 6k ADR acceptance | **ADR-0113 Accepted** | Excel T2.2 / ADR + spec | `docs/adr/0113-excel-t22-production-save-helper.md` | Accepted（2026-11-30 人类明确批准；workflow spec 同步 Accepted；helper/IPC/COM save/ToolBus/tools.json/rollback/assembly 仍未实现，真实崩溃验收与 production gate 继续关闭） |
| 6l helper contract model | **TASK-422 ✅** | Windows platform / test-only contract | `tasks/TASK-422-excel-save-helper-contract-tests.md` | Done：七个封闭消息、请求边界、六相位状态机、identity 与 recovery 判定；二/三次 review 修复 TTL 受信时钟，补齐身份漂移、`accept` 过期状态不推进、字面值 256 KiB 边界和 terminal live 回归；专项 5 passed、platform lib 201 passed / 8 ignored、workspace/doctest、fmt/clippy 与治理门禁全绿，文件 584 行；PR #903 checks 22（21 success + 1 skipped），merge `986ce78` / main CI `46364477471` success；不实现 helper/IPC/COM/ToolBus/tools.json/rollback/assembly |
| 6m helper process handshake | **TASK-423 ✅** | Windows platform / helper process + IPC | `tasks/TASK-423-excel-helper-ipc-handshake.md` | Done：独立 `assistant-excel-save-helper` binary 复用 `assistant-ipc` NamedPipe/framing/token，完成真实握手；5 个库内真实进程用例 + 6 个 binary 用例覆盖错误 Host/token、10 组参数边界、accept timeout、4/5 稳定退出码及实际 binary PID/creation FILETIME/path 捕获；platform lib 206 passed / 8 ignored，workspace/doctest、fmt/clippy 与 Linux/macOS target clippy 通过；PR #905 checks 22（21 success + 1 skipped），merge `9a719f8` / main CI `46377225721` success；不实现控制消息/COM/journal/ToolBus/tools.json/rollback/assembly |
| 6n helper control journal | **TASK-424 ✅** | Windows platform / helper control contract | `tasks/TASK-424-excel-helper-control-journal.md` | Done：schema v1 封闭 control envelope、start-session 受信身份绑定与 create-new phase journal 已过 6 个专项测试及全量门禁；PR #907 checks 11/11 success，merge `5c465a3`，main CI `46392690152` success；仍不接 production control loop、Host launch/recovery、COM save 或 Tool surface |
| 6o Host launch/recovery | **TASK-425 ✅** | Windows platform / helper Host supervisor | `tasks/TASK-425-excel-save-helper-host-supervisor.md` | Done: test-only Host launch, complete helper identity, bounded reap, and journal recovery decision; PR #915 checks 11/11, merge `b13b74d`, main CI `46454516318` success; no Excel/COM or production surface |
| 6p contract audit | **TASK-426 ✅** | Windows platform / contract audit | `tasks/TASK-426-excel-helper-control-recovery-contract.md` | Done：确认 TASK-424 phase journal 缺 `excel_identity` / `workbook_path`，与 TASK-425 exact-field recovery parser 不兼容；PR #923 merge `c9d7fa1` / main CI `46518750687` success；`DRIFT-426-1` 仍等待 ADR/spec 裁决 |
| 6q phase identity journal | **TASK-427 ✅** | Windows platform / helper journal | `tasks/TASK-427-excel-phase-identity-journal.md` | Done：ADR-0114 解决 `DRIFT-426-1`；单一 journal family、`request_id` / `workbook_path` 全阶段必填、`excel_identity` 仅在 `starting/open` 可为 `null`，其余 phase 必须完整；null identity 恢复永不 kill，helper live 等待、否则 incident；不接 production control loop 或 Tool surface |
| 6r watchdog test stability | **TASK-428 ✅** | Windows platform / test-only lifecycle hardening | `tasks/TASK-428-stabilize-process-watchdog-child-tree.md` | Done：`ControlledChildTree` 改为 `cmd.exe /D /Q /C "ping.exe -n 60 127.0.0.1 >nul"` 的真实直接父子树，消除 PowerShell `Start-Process` 派生竞态；两个精确用例与 50/50 并发循环通过，platform lib 213 passed / 8 ignored、workspace/doctest、fmt/clippy 与治理门禁通过；独立 review no P0-P2；PR #950 checks 11/11，merge `fc9a4de` / main CI `46796652524` success；不改 production watchdog、公共 API/schema/依赖或 production surface |
| 6s helper control channel | **TASK-429 ✅** | IPC contract / helper control | `tasks/TASK-429-excel-helper-local-control-channel-audit.md` | Done：源码级审计确认 NamedPipe/认证/framing 可复用，但 `WireMessage` 无 helper 私有控制载荷；ADR-0115 Proposed 经 `local_control.excel_save_helper.v1` capability 协商后启用封闭 `LocalControlRequest/Response`、唯一初始 channel `excel_save_helper_v1`、唯一 request-id/UTF-8 object/256 KiB 边界；独立 review 2 P2 已修复，PR #952 checks 11/11，merge `ecc04e7`，main CI `46807650957` attempt 2 success（attempt 1 helper identity flake）；ADR Accepted 前不实现 IPC/control loop |
| 6t local-control carrier | **TASK-430 ✅** | IPC carrier / helper control | `tasks/TASK-430-excel-helper-local-control-ipc-carrier.md` | Done：ADR-0115 Accepted；新增封闭 `LocalControlRequest/Response`、两段式 capability `local_control.excel_save_helper_v1`、1..=64 bytes request id、UTF-8 object/256 KiB、验证后握手能力门、方向与 pending correlation；PR #954 checks 11/11，merge `c76ef82`，main CI `46837405492` success；不接 helper control loop 或 production surface |
| 6u dependency gate | **TASK-432 ✅** | dependency security / lockfile | `tasks/TASK-432-pin-project-lite-yanked-remediation.md` | Done：`pin-project-lite` `0.2.17 -> 0.2.19`，PR #957 checks 11/11，merge `78be653`，main CI `47018724257` success；解除 blocked docs PR #956 的 cargo deny yanked 阻塞 |
| 6v control-only shutdown contract | **TASK-431 ✅** | Excel T2.2 / helper IPC contract | `tasks/TASK-431-excel-helper-control-only-shutdown-contract.md` | Done：记录 `DRIFT-431-1`；ADR-0116 Proposed 收口三步烟测与 terminal identity 冲突；PR #956 checks 11/11，merge `1218a2a`，main CI `47028164722` success；不实现控制环或修改 spec/code |
| 6w control-only shutdown state | **TASK-433 ✅** | Windows platform / test-only state | `tasks/TASK-433-excel-helper-control-only-shutdown-state.md` | Done：ADR-0116 Accepted；test-only `ControlSession` 新增不可重置 `open_writable_attempted` latch、control-only shutdown 分支与 3 个专项测试；10/10 专项通过，不发布 terminal、不删除 journal；PR #960 checks 22（21 success + 1 skipped），merge `59bc83b` / main CI `47045042852` success；真实 helper loop/supervisor cleanup 留给后续卡 |
| 6x real helper local-control loop | **TASK-434 ✅** | Windows platform / real helper control | `tasks/TASK-434-excel-helper-local-control-loop.md` | Done：真实 helper 完成 capability 协商、自身身份捕获、`start_session -> heartbeat -> shutdown`、关联 `control_closed` 与 early journal 保留；binary 6/6、supervisor 12/12、platform 216 passed / 8 ignored；PR #963 checks 22、merge `7a10442` / main CI `47064415933` success；真实 supervisor cleanup/crash 负测留给后续卡 |
| 6y clean-control journal cleanup | **TASK-435 ✅** | Windows platform / test-only recovery | `tasks/TASK-435-excel-helper-clean-journal-cleanup.md` | Done：仅 clean response + helper exited + null identity + exact starting/open pair 可逐文件删除；foreign/later/partial failure fail-closed；cleanup 专项 5/5、platform 216 passed / 8 ignored、supervisor binary 17/17；PR #974 checks 22（21 success + 1 skipped），merge `e61f62f` / main CI `47255590283` success；crash-before-clean-shutdown 负测留给后续卡 |
| 6z crash-before-clean-shutdown negative test | **TASK-436 ✅** | Windows platform / real helper crash | `tasks/TASK-436-excel-helper-crash-negative-test.md` | Done：真实 helper 在 start_session 后强制终止并 reap；starting/open journal 保留且 terminal 不存在；无 control_closed 时 cleanup 拒绝；matching Excel identity 才选择 TerminateExcel；crash 专项 1/1、platform 216 passed / 8 ignored、supervisor 18/18；PR #978 checks 22（21 success + 1 skipped），merge `8abed94` / main CI `47275901607` success |
| 7a recovery termination executor | **TASK-437 ✅** | Windows platform / test-only recovery | `tasks/TASK-437-excel-recovery-termination-executor.md` | Done：仅 TerminateExcel decision；同一 .NET Process 对象重验 creation/path 后 Kill + WaitForExit；matching 成功、stale/live-helper 拒绝；controlled process cleanup 全路径 reap；专项 2/2、platform 216 passed / 8 ignored、supervisor 20/20；PR #981 checks 22（21 success + 1 skipped），merge `c369d6c` / main CI `47290102959` success |
| 7b recovery process-tree termination | **TASK-438 ✅** | Windows platform / test-only recovery | `tasks/TASK-438-excel-recovery-process-tree-termination.md` | Done：identity 匹配后 `taskkill /T /F`；真实双进程树验证根与已知子 PID 收敛；stale/live-helper 路径两者保持运行；专项 2/2、platform 216 passed / 8 ignored、supervisor 20/20；PR #984 checks 22（21 success + 1 skipped；identity flake 重跑成功），merge `950bbb8` / main CI `47736916059` success |
| 7c production recovery wiring audit | **TASK-439 ✅** | architecture / Host recovery | `tasks/TASK-439-production-recovery-wiring-audit.md` | Done：只读确认 test-only include、缺 platform recovery trait、assembly 无 provider、release_task 无 hook、startup/shutdown 无 sweep；推荐 narrow platform trait + Host coordinator；冻结 ADR-0117 范围与 5 卡拆分；PR #986 checks 22（21 success + 1 skipped），merge `b7546ff` / main CI `47745342935` success |
| 7d production recovery boundary | **TASK-440 ✅** | architecture / recovery contract | `tasks/TASK-440-adr-0117-production-recovery-boundary.md` | Done：ADR-0117 Proposed；应用中立的 `RecoveryProvider` + Host coordinator、显式 journal root、task-end/shutdown 顺序、稳定 incident 与五卡拆分；PR #988 checks 11/11，merge `68e4586` / main CI `47752238408` success；接受前不改代码或开放 production surface |
| 7e platform recovery provider contract | **TASK-441 ✅** | platform API / recovery contract | `tasks/TASK-441-platform-recovery-provider-contract.md` | Done：新增应用中立 trait、bounded request/receipt、issue/action 与 fake contract tests；recovery 专项 6/6、coverage 95.86%；PR #991 checks 22（21 success + 1 skipped），merge `a0f2c94` / main CI `47767432275` success；不接 Windows/Host/ToolBus/assembly |
| 7f dependency security remediation | **TASK-445 ✅** | dependency security / lockfile | `tasks/TASK-445-serde-json-rustsec-remediation.md` | Done：serde_json 1.0.151 -> 1.0.157；PR #998 checks 22（21 success + 1 skipped），merge `0b466fb` / main CI `47959151017` success；不动 Cargo.toml、产品代码或 advisory policy |
| 7g Windows recovery provider adapter | **TASK-442 ✅** | Windows platform / recovery | `tasks/TASK-442-windows-recovery-provider-adapter.md` | Done：Windows private `WindowsRecoveryProvider`、family/TaskEnd/expired-deadline recovery、direct identity-gated process-tree termination；provider 12/12，platform 252 passed / 8 ignored，workspace/deny/coverage/governance 全绿；PR #993 checks 22（21 success + 1 skipped），merge `524da38` / main CI `47965698162` success |
| 7h Host recovery coordinator | **TASK-443 ✅** | Host assembly / recovery | `tasks/TASK-443-host-recovery-coordinator.md` | Done：显式 provider/root/timeout；startup 先于 ToolBus；task-end clean 后释放；shutdown sweep；旧 API fail-closed；fake provider gate 测试；PR #1000 checks 22（21 success + 1 skipped），merge `0ce15f9` / main CI `47978874289` success |
| 7i real Host/helper crash acceptance | **TASK-444 ✅** | Excel T2.2 / human-present acceptance | `tasks/TASK-444-excel-host-helper-real-crash-acceptance.md` | Done：helper-owned Excel 真实 open/journal/identity 已通过；Host kill/restart 清理 Writing family，helper crash 后 Excel orphan 由 `identity_matched=true` 的 `TerminatedProcessTree` 收敛；Open incident 与 Close/Quit timeout 均有界并最终 `EXCEL.EXE=0`；workbook digest 不变；PR #1050 checks 11/11，merge `b06da09` / main CI `48498006316` success |
| 7j helper-owned open identity contract | **TASK-446 ✅** | Excel T2.2 / governance | `tasks/TASK-446-excel-helper-owned-open-identity-contract.md` | Done：Draft ADR-0118 提议 `open_writable` 请求只带 workbook path；helper 创建 Excel、捕获完整 identity、先发布 `writing` journal 再返回响应；拒绝 Host 代建、手工 identity、PID-only 与 scan 差集；PR #1004 checks 11/11，merge `6d644d4` / main CI `48003934054` success；ADR 仍 Draft，TASK-444 保持 Blocked |
| 7k ADR-0118 acceptance | **TASK-447 ✅** | Excel T2.2 / governance | `tasks/TASK-447-adr-0118-acceptance.md` | Done：ADR-0118 转 Accepted；`open_writable` 请求只带 workbook path，helper 捕获完整 identity、先发布 `writing` 再返回 response；sync workflow spec/decisions/MEMORY；PR #1006 checks 11/11，merge `14b9c4c` / main CI `48012403614` success；`PL-121` 闭环，TASK-444 仍 Blocked |
| 7m serde_derive yanked remediation | **TASK-449 ✅** | Dependency governance | `tasks/TASK-449-serde-derive-yanked-remediation.md` | Done：`serde` / `serde_core` / `serde_derive` 1.0.229 → 1.0.230；PR #1010 checks 11/11，merge `3eab1de` / main CI `48209368878` success；不修改版本范围、产品代码、断言或安全策略 |
| 7l automation model inheritance | **TASK-448 ✅** | Automation governance | `tasks/TASK-448-automation-model-inheritance.md` | Done：ADR-0119 Accepted；创建 automation 前读取当前人类 thread 的 `model` 原值，显式传入并建后逐字核对；禁止默认/配置/历史/猜测，失败即 fail-closed；PR #1009 checks 11/11，merge `271f37b` / main CI `48217939661` success |
| 7n helper-owned writable open | **TASK-450 ✅** | Windows platform / Excel helper | `tasks/TASK-450-excel-helper-owned-writable-open.md` | Review：request 只带 workbook path；helper 先校验路径，再以跨进程 mutex + kill-on-close job 保护 runner，创建 Excel、捕获完整 identity、先写 `writing` journal 再返回同值响应；fake opener 覆盖失败清理，真实 crash acceptance 仍归 TASK-444 |
| 7o scalar-save payload contract | **TASK-451 ✅** | Excel T2.2 / governance ADR draft | `tasks/TASK-451-excel-helper-scalar-save-payload-contract.md` | Done：Draft ADR-0120 冻结 `execute_scalar_save` 的 exact A1/named-range selector、scalar、4096-cell/256 KiB 边界与 save receipt；PR #1075 checks 11/11，merge `4f5194f` / main CI `49188555279` success；等待人类接受 ADR 后再进入实现 |
| 7p ADR-0120 review fixes | **TASK-452 ✅** | Excel T2.2 / governance ADR correction | `tasks/TASK-452-adr-0120-review-fixes.md` | Done：修正 metadata/range/file digest 分层、named-range scope、cell bound 复验、scalar readback、shadow equality、structured range 与 UserInteraction 映射；PR #1077 checks 11/11，merge `ecffd7a` / main CI `49202244697` success；ADR-0120 仍为 Draft，等待人类裁决 |
| 7q ADR-0120 acceptance | **TASK-453 ✅** | Excel T2.2 / ADR acceptance | `tasks/TASK-453-adr-0120-acceptance.md` | Done：ADR-0120 已获人类批准并转 Accepted；workflow spec 已同步 scoped scalar-save payload、layered receipt、shadow/readback/fingerprint 与失败投影；PR #1079 checks 11/11，merge `a382f5e` / main CI `49219381094` success；production helper/COM/ToolBus/tools.json/rollback/assembly 仍关闭 |
| 7r execute_scalar_save payload parser | **TASK-454 ✅** | Excel T2.2 / helper control | `tasks/TASK-454-excel-scalar-save-payload-parser.md` | Done：exact A1/named-range selector、scalar、session path 绑定与 fail-closed 测试已实现；PR #1081 checks 11/11，merge `d53738a` / main CI `49227996082` success；不解析真实 named range、不执行 COM/save/shadow/receipt |
| 7s scalar-save execution gate | **TASK-455 ✅** | Excel T2.2 / helper execution | `tasks/TASK-455-excel-scalar-save-execution-gate.md` | Done：`ScalarSaveExecutor` 门已实现；实际 helper 的 unavailable executor 返回 `CapabilityMissing`，不推进 phase/journal；PR #1083 checks 11/11，merge `4322258` / main CI `49236333370` success；真实 COM/save/readback/digest/shadow/receipt 仍未实现 |
| 7t save-helper range resolution | **TASK-456 ✅** | Excel T2.2 / helper runner | `tasks/TASK-456-excel-save-range-resolution.md` | Done：doc-hidden runner bridge 已实现 scoped named-range/A1 COM resolution、single-area 与 actual `<=4096` cells 校验；PR #1098 checks 11/11，merge `2b213f4` / main CI `49443624756` success；不写 Value2、不 Save、不做 shadow/digest/receipt |
| 7u save-helper shadow and digest | **TASK-457 ✅** | Excel T2.2 / helper filesystem evidence | `tasks/TASK-457-excel-save-helper-shadow-digest.md` | Done：doc-hidden store 捕获有界 shadow、验证 `shadow_file_sha256 == pre_file_sha256`、强制 8 active/字节预算、失败发布计数且不 verified、request-id 证据绑定与路径无关错误，并实现 3 秒内连续两次一致的稳定 file digest；PR #1100 checks 11/11，merge `2653659` / main CI `49460741737` success；不接 COM/Save/receipt/journal/rollback 或 production surface |
| 7v save-helper scalar write/Save bridge | **TASK-458 ✅** | Excel T2.2 / helper runner write | `tasks/TASK-458-excel-save-helper-scalar-write-bridge.md` | Done：doc-hidden closed scalar/readback bridge 已实现 Value2 write、Calculate、Value2/Formula 双读回与独立 Save；exact resolved-range 绑定、stale/foreign handle、invalid selector/scalar 均 fail-closed；PR #1102 checks 11/11（push 与 pull_request），merge `97239c8` / main CI `49480787982` attempt 2 success；不创建 shadow/digest/receipt/journal、不装配 executor 或 production surface |
| 7w save-helper scalar-save executor orchestration | **TASK-459 ✅** | Excel T2.2 / helper orchestration | `tasks/TASK-459-excel-save-helper-scalar-save-executor.md` | Done：doc-hidden backend 端口按 ADR-0120 顺序编排 identity/range/fingerprint/shadow/write/readback/Save/post digest 与 retained shadow 复验，返回 path-free typed receipt；canonical row-major digest、scalar 精确校验与失败保留 shadow 均有测试；PR #1114 checks 11/11（push `49700982320` 与 pull_request `49701028687`），merge `504f3c8` / main CI `49703259028` success；未接 ControlSession/server/binary/COM/JSON/journal 或 production surface |
| 7x save-helper COM runner scalar-save backend | **TASK-460 ✅** | Excel T2.2 / helper COM adapter | `tasks/TASK-460-excel-save-helper-com-runner-backend.md` | Done：doc-hidden COM runner adapter 完整映射 TASK-459 backend 端口，request/handle canonical path 在首个 runner 命令前绑定；fake COM + 真实临时 workbook/shadow 8 项入口测试覆盖顺序、stale/foreign handle、invalid input、write/Save/post-digest 失败与 receipt 不泄露正文/shadow root；PR #1116 checks 22/22（runs `49712060373`、`49712088431`），merge `8cf39b9` / main CI `49713884153` success；未接 ControlSession/server/binary/CLI/JSON/journal、真实 Excel 或 production surface |
| 7y save-helper receipt JSON and journal/response binding | **TASK-461 ✅** | Excel T2.2 / helper receipt and response | `tasks/TASK-461-excel-save-helper-receipt-json-response.md` | Done：doc-hidden exact receipt JSON encoder；request-bound validator 校验 id/path/selector/scalar、canonical A1+metrics、worksheet/scope、fingerprint/shadow；单一 typed `ValidatedSaveReceipt` 驱动 saved journal 与 accepted response 的确定性渲染，真实 `assistant-ipc` payload 全字段等价测试覆盖 A1 name/ordinal、named workbook/worksheet 与无 receipt；`DRIFT-461-1` 记录因 `handle_discipline` 禁词而从自拟 single-JsonValue 收敛为 typed source；独立复审复核 No findings（P0–P3）；PR #1118 checks 22/22 completed（runs `49739366010` / `49739375648`；21 success + 1 skipped），merge `506fe5b` / main CI `49741545699` success；未接真实 executor/CLI/shadow-root/production surface |
| 7z Windows process-tree sleeper fixture | **TASK-462 ✅** | Windows platform / test-process fixture | `tasks/TASK-462-test-process-tree-sleeper.md` | Done：新增纯 Rust `assistant-test-sleeper`，根/直接子进程真实树、可选 PID 文件、显式失败；三处 recovery/watchdog/supervisor 夹具移除 PowerShell/cmd/ping，后代只认项目 sleeper 映像；Drop 兜底终止整树并等 PID 消失；清理只使用预先捕获的完整 identity，不按裸 PID 二次解析；有界 current-exe/package artifact 发现覆盖 `deps` 与 `build/<package>/<hash>/out` 布局；4 组定向用例单线程/8 线程各 50 轮（400 轮）、System `Application Popup` 26 无新增、无残留进程/临时夹具、三平台 clippy/全量测试通过；PR #1120 checks 22/22 completed（21 success + 1 skipped；runs `49773982560` / `49773996237`），merge `c49630d` / main CI `49779847058` success；不改依赖、生产代码、schema 或公共 API |
| 7aa save-helper runtime wiring | **TASK-463 ✅** | Windows platform / Excel helper runtime | `tasks/TASK-463-excel-save-helper-runtime-wiring.md` | Done：`ExcelSaveHelperRuntime` 让 real helper 的 open/save 共享同一 runner/workbook/mutex/job/shadow store；非 canonical 路径、identity 漂移、未 open 均在 COM 前 typed fail-closed；CLI/supervisor 的 `--shadow-root` 做 raw+canonical 本地/映射盘/reparse/UNC/overlap 校验并复查；package 345 passed/8 ignored、workspace、三平台 clippy、fmt、六项治理门禁全绿；独立复审最终 No findings（P0–P3）；PR #1122 checks 22/22 completed（21 success + 1 skipped；push `49953219263` / pull_request `49953252989`），merge `d66b326` / main CI `49955390076` success（10 success + 1 skipped）；不改依赖、公共 API/schema、production surface 或启动真实 Excel |
| 7ab save-helper rollback core | **TASK-464 ✅** | Excel T2.2 / helper rollback core | `tasks/TASK-464-excel-save-helper-rollback-core.md` | Done：shadow store 校验 request/canonical path/digest/shadow 绑定并原子恢复 pre bytes；publish 后删除前复验 owned digest，用户漂移保留 target/backup/shadow；hard-link 不可用时 create-new copy fallback；doc-hidden rollback core 固定 identity/fingerprint/stable digest/verify/close/reverify/restore/cleanup 顺序；rollback payload 未接线返回 CapabilityMissing 且不推进 phase/journal；专项 15 passed、package 362/8 ignored、workspace、三平台 clippy、fmt 与治理门禁通过；独立复审最终 No findings（P0–P3）；PR #1124 final checks 22/22 completed（21 success + 1 skipped；push `49972511039` / pull_request `49972517520`），merge `601fb2d` / main CI `49974329572` success（10 success + 1 skipped）；不改依赖、公共 API/schema、helper runtime/binary/ControlSession、production surface 或启动真实 Excel/COM |
| 7ac save-helper COM rollback backend | **TASK-465 ✅** | Excel T2.2 / helper COM rollback backend | `tasks/TASK-465-excel-save-helper-rollback-com-backend.md` | Done：doc-hidden `ExcelComRunnerSaveHelperRollbackBackend` 绑定现有 runner/workbook slots 与 canonical path；前置 path/ownership/fingerprint 失败不消费 slots；close 总是尝试 shutdown，保留主 typed error、双失败 Fatal 并置 cleanup incident；真实临时 workbook/shadow + fake COM 8 项后端测试覆盖成功恢复、path/槽位/ownership/fingerprint/close/quit 失败与证据保留；专项 23 passed、package 370 passed/8 ignored、workspace、三平台 clippy、fmt 与六项治理门禁通过；PR #1126 checks 22/22 completed（21 success + 1 skipped；push `49990994104` 首轮既有 binary identity flake 经 job-only rerun 成功 / pull_request `49991023261`），merge `3634ea3` / main CI `49993871978` success（10 success + 1 skipped）；不改依赖、公共 API/schema、ControlSession/runtime/binary、production surface 或启动真实 Excel/COM |
| 7ad save-helper rollback runtime wiring | **TASK-466 ✅** | Excel T2.2 / helper rollback runtime | `tasks/TASK-466-excel-save-helper-rollback-runtime-wiring.md` | Done：exact rollback payload；saved receipt 跨 heartbeat 保留并在 closing/terminal journal 成功后清空；rollback 失败不推进且显式 cleanup/incident；Closing→Shutdown→Terminal 清理成功才发布 terminal；真实 helper runtime 用 ValidatedSaveReceipt 驱动 rollback core/backend，server 终端 drain/close；专测 42+42、package 378/8 ignored、workspace、三平台 clippy、fmt 与治理门禁通过；独立复审 P1/P2/P3 修复后 No findings；PR #1128 checks 22/22 completed（21 success + 1 skipped，0 failed；push `50006764706` / pull_request `50006800472`），merge `b34cdfc2` / main CI `50017040248` success（10 success + 1 skipped）；未启动真实 Excel/COM |
| G1 Orchestrator snapshot/status sync | **TASK-467 ✅** | Orchestrator / governance | `tasks/TASK-467-memory-snapshot-stage2-status-sync.md` | Done：刷新 `MEMORY.md` §1 到 Stage 2 稳定事实源指针；更正本表 `TASK-395` 完成状态标记；PR #1140 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `c7582001` / main CI `50204712153` success；仅治理文档，不改产品、测试、依赖或契约 |
| G2 real helper acceptance harness | **TASK-468 ✅** | Excel T2.2 / Windows test harness | `tasks/TASK-468-excel-save-helper-real-acceptance-harness.md` | Done：新增默认 ignored 的单次与 10/10 真实 helper scalar-save + rollback 验收驱动，核验认证 IPC、exact receipt、观测 digest、字节恢复、六个 journal 的 helper/Excel/request/response 同源绑定、shadow 清理与 `EXCEL.EXE=0`；普通测试覆盖 exact payload、配置失败与 receipt/journal drift，不启动真实 Excel；PR #1142 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `d6e428c` / main CI `50231134389` success |
| G3 real helper acceptance execution | **TASK-469 ✅** | Excel T2.2 / human-present real acceptance | `tasks/TASK-469-excel-save-helper-real-acceptance-execution.md` | Done：人类在场真实执行单次 1/1 与 10/10；仓库外 fixture 4900 bytes，每个 run 6 journals、0 shadows、恢复源 digest、helper exit 0、最终 `EXCEL.EXE=0`；本地 fmt/clippy/package/workspace/治理门禁通过；PR #1145 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `6298b28` / main CI `50246701887` success |
| G4 production gate readiness audit | **TASK-470 ✅** | Excel T2.2 / production gate | `tasks/TASK-470-excel-production-gate-readiness-audit.md` | Done：production gate 审计结论 NO-GO；helper 私有测试与 TASK-469 正常 save/restore 通过，但缺 production Host caller/recovery CLI wiring、当前 runtime crash/hang 证据、T2.2 Tool 契约与 T2.1 production elevation；PR #1147 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `9153897` / main CI `50704040114` success |
| G5 T2.2 production Tool and Host contract | **TASK-471 ✅** | Excel T2.2 / production contract | `tasks/TASK-471-excel-t22-production-tool-host-client-contract.md` | Done：Draft ADR-0121 + Draft spec 冻结 `excel.workbook.open_writable` / `excel.range.write_and_save`、Host helper client 显式注入、Runtime L1 + helper 双层 shadow、control/journal v2 `finalize_saved`/`shadow_disposition`、`save_attempted` latch 与 saved/writing 保留证据 recovery 矩阵；PR #1149 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `add8ecf` / main CI `50719529979` success；不改产品、测试、依赖、Adapter JSON 或 production surface |
| G6 ADR-0121 acceptance | **TASK-472 ✅** | Excel T2.2 / ADR acceptance | `tasks/TASK-472-adr-0121-acceptance.md` | Done：人类明确批准 ADR-0121；ADR/spec 已转 Accepted，registry、decisions/MEMORY、Stage 2、PLAN、README、LEDGER 同步；PR #1151 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `b80df7b` / main CI `50742445627` success；不进入实现，production surfaces 继续关闭 |
| G7 helper v2 finalize control journal | **TASK-473 ✅** | Excel T2.2 / helper control and journal v2 | `tasks/TASK-473-excel-save-helper-v2-finalize-control-journal.md` | Done：实现私有 helper control/journal schema v2、exact `finalize_saved`、`ShadowDisposition`、`save_attempted` latch、禁止 `Saved -> close`，真实 runtime 验证 post digest 与 shadow evidence 后删除并确认证据消失；PR #1153 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `9b9381c` / main CI `50756003889` success；production surfaces 继续关闭 |
| G8 production helper client and supervisor | **TASK-474 ✅** | Excel T2.2 / Host helper client | `tasks/TASK-474-excel-save-helper-production-client.md` | Done：新增 production-private doc-hidden `ExcelSaveHelperClient` 与 library-private supervisor；显式 PE/root/timeout 校验、CSPRNG pipe/token、完整 helper identity、单 active helper、单 in-flight、exact response/receipt/range 校验与失败/Drop 回收；lib save_helper 202 passed、client binary 3、supervisor 30、helper binary 7、acceptance 4（2 ignored）、workspace no-run、fmt/clippy 与治理门禁通过；PR #1168 checks 11/11 success（run `50969886025`）/ merge `371c05d` / main CI `50971777554` success（10 success + 1 skipped）；recovery v2、Host registry、ToolBus、`tools.json`、rollback recipe、assembly 与真实 Excel/COM 继续关闭 |
| G9 recovery provider v2 and D8 cleanup matrix | **TASK-475 ✅** | Excel T2.2 / Windows recovery provider | `tasks/TASK-475-excel-save-helper-recovery-provider-v2.md` | Done：显式 canonical journal/shadow roots、v2 journal/receipt/disposition exact 解析、D8 证据保留与 closing/terminal 清理矩阵；provider 永不删除 shadow；recovery 45 / lib save_helper 218 / supervisor 33 / client 3 / helper 7 / acceptance 4（2 ignored）/ workspace no-run 通过；PR #1170 checks 11/11 success（run `50996683357`）/ merge `62cab99d90ea26fc6071a54634e7562241119026` / main CI `50998785297` attempt 2 success（10 success + 1 skipped）；production Host/ToolBus/assembly 继续关闭 |
| G10 agent-core writable registry and handlers | **TASK-476 ✅** | Excel T2.2 / agent-core | `tasks/TASK-476-excel-t22-agent-core-writable-registry.md` | Done：新增 doc-hidden `excel_t22` registry、两个 handler、bounded Runtime L1 anchor 元数据绑定与两阶段 task-end；22 个定向测试、agent-core 243 passed/1 ignored、no-run、fmt、clippy 与 arch 通过；独立 review 首轮 3 P1 + 3 P2 全部修复，复审 No findings（P0-P3）；PR #1181 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `989f5b0` / main CI `51272070905` attempt 1 success（10 success + 1 skipped）；未接 concrete helper adapter、assembly、ToolBus、`tools.json`、rollback recipe 或真实 Excel/COM |
| G11 Windows concrete helper-port adapter | **TASK-477 ✅** | Excel T2.2 / Windows adapter | `tasks/TASK-477-excel-t22-windows-helper-port.md` | Done：Windows binary composition-root 私有 worker-confined `ExcelT22HelperPort` + `WindowsExcelT22CompositionRoot` facade、稳定 numeric journal ids、OS CSPRNG token source、错误脱敏与分阶段 `terminate`；review 1 P1 + 3 P2 + 1 P3、复审 2 P2 与最终复核 1 P2 已修复并确认 No findings；11 个 binary 定向测试、agent-core lib 243 passed/1 ignored、client lib 14 / client binary 4、fmt/clippy/arch 通过；PR #1194 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `561a1027` / main CI `51541624119` attempt 1 success；未接 functional assembly、ToolBus、`tools.json`、rollback recipe 或真实 Excel/COM |
| G12 Windows wired composition root | **TASK-478 ✅** | Excel T2.2 / agent-core Windows binary | `tasks/TASK-478-excel-t22-windows-wired-runtime.md` | Done：binary-private `WindowsExcelT22WiredRuntime` 显式组合 concrete helper port/token source、`ExcelT22WritableHandlers` 与 `WindowsRecoveryProvider`；startup/task-end/shutdown 统一 roots/timeout 与 canonical decimal journal ids；任一 recovery error/非 clean receipt 持续阻塞后续 open/write/task-end；新增无 Excel `--excel-t22-runtime-check` 且错误不回显私有参数；独立 review 首轮 1 P1 + 1 P2 + 1 P3 全部修复并复核 No findings；7 个定向测试、2 个 true-binary integration、agent-core lib 243 passed/1 ignored、fmt/clippy/arch 通过；PR #1206 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `0c0d0c0` / main CI `52225065109` attempt 1 success；未接真实 Excel/COM 验收、ToolBus、`tools.json`、rollback recipe 或 production assembly |
| G13 automation closeout document relocation | **TASK-479 ✅** | Stage 2 automation evidence guard | `tasks/TASK-479-automation-closeout-doc-location.md` | Done：迁移 holiday closeout 到 `docs/audits/`，恢复 PR #1206 冲突覆盖的 holiday LEDGER 行，并在 automation operations 固化直属文件白名单；不改 xtask 白名单、产品/依赖/schema/API；PR #1208 / merge `1286e7e7` / main CI `52241088196` success；合并后 `automation-rounds --run-date 2026-12-28` PASSED |
| G14 Excel wired runtime real crash/hang acceptance | **TASK-480 ✅** | Excel T2.2 / human-present wired crash acceptance | `tasks/TASK-480-excel-t22-wired-crash-acceptance.md` | Done：8/8 真实 Excel/COM 场景通过（43.40s，最终 `EXCEL.EXE=0`/helper=0）；修复跨域 fingerprint、abort 清理顺序、helper-kill guest stdin 写端持有与离线 drift 注入；PR #1211 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `22a1807f` / main CI `52428076941` success（10 success + 1 skipped）；未改生产源码/公共 API/依赖/schema/ToolBus/`tools.json`/rollback/assembly |
| G15 Excel T2.1 four read Tool real COM convergence acceptance | **TASK-481 ✅** | Excel T2.1 / human-present read convergence | `tasks/TASK-481-excel-t21-real-read-acceptance.md` | Done：单次 1/1（4.30s）与 10/10（45.28s）真实 Excel/COM 通过；每轮 mtime/SHA-256 不变且 `EXCEL.EXE=0`；修复相对/绝对 cell 坐标映射并补回归；PR #1213 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `926bd835` / main CI `52447888902` success（10 success + 1 skipped）；未改 production elevation、`tools.json`、ToolBus、assembly、公共 API/schema/依赖 |
| 6 | 待派单 | Excel T2.2 | dispatch 时创建 | 未开始（写入/重算/.Value2 校验/保存） |
| 7 | 待派单 | Excel T2.3 | dispatch 时创建 | 未开始（图表生成/PNG 导出/不覆盖） |

## 关键契约

### Excel 可逆性

- 单元格/区域写入：L1。
- 结构性改动：L1 + 反向脚本。
- 保存：保存前影子副本。
- 另存为/导出：L2，新产物进入受控影子目录。
- 任何 COM/VBA 程序化修改都不得声明可由 Excel undo 栈恢复。

### 身份与选择

- TargetDescriptor 至少包含 workbook + worksheet 身份。
- 优先命名区域；A1 字符串只作显式后备。
- 公式断言必须固定读取口径：`value2`、`formula` 或 `text`。

### 中断

- Protected View、只读/占用、AutoSave 冲突、另存为/覆盖、更新链接、宏警告均注册为 interrupt。
- “启用编辑”、覆盖、外链更新、宏执行只允许人工白名单动作，不提供静默继续。

## DoD

- T2.1/T2.2/T2.3 各自重复运行成功率 ≥85%，失败必须保留真实证据。
- COM 写入 100% 具备 L1 恢复路径，0 次把程序化修改标成 Excel undo 可恢复。
- 成功、异常、取消三条路径后 `EXCEL.EXE` 与临时工作簿均收敛。
- 新增普通 T1 应用的声明式 Adapter 边际成本 ≤3 人日。
- `cargo fmt/clippy/test`、arch、schema/codegen、deny、文档门禁与真机验收全绿。

## 阶段出口

- Adapter 六件套 schema 与 owner 边界由 ADR/spec 冻结。
- Excel Adapter 与 COM runner 不使用应用专用公共 trait。
- L1 回滚在真实保存前后可重复验证，冲突显式升级人工。
- 形成 Stage 2 审计报告后才能切换 Stage 3。
