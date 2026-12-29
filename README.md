# 跨平台本地 AI 助理（Cross-Platform Local AI Assistant）

让大模型**受控地**操作你电脑上已有的常用应用（记事本、画图、Edge/Chrome、Excel、
Photoshop…）：模型负责理解与规划，所有动作都通过**注册的工具**执行，
全过程可审计、可撤销、可回放。**默认拒绝**，不可逆动作必须人工确认。

> **TASK-047 Done（2026-10-20）**：Stage 1b Paint integration 审计结论为技术 **GO**、行政 **条件 GO**；T3.1/T3.2/T3.3 真机合计 **30/30**，六类 `platform/api` 扩展全部 ADR-gated，未出现 Paint 专用 trait。
> **TASK-046 Done（2026-10-20）**：Paint T3.3 绘制 → `Ctrl+Z` → pre snapshot 像素回滚真机 **10/10 passed**；单次矩形 drag 实测 **1 个 undo step**，no-op undo 显式失败，并修复隐藏 WinUI flyout 被误判为未保存模态框。
> **TASK-362 Done（2026-11-11）**：升级 `rmcp 3.9.0` 与 `rusqlite 0.41.1` / `libsqlite3-sys 0.39.1`，清除四个新增 RUSTSEC advisory；workspace MSRV 提升到 Rust 1.89，PR #707 与 post-merge main CI 全绿。
> 状态：**阶段 2（Excel L1 COM + Adapter 规范化）InProgress**；Stage 1 已 closeout；TASK-430 carrier Done；TASK-431 control-only shutdown contract Done；TASK-432 yanked dependency remediation Done；TASK-433 control-only state Done；TASK-434 local-control loop Done；TASK-435 clean-control journal cleanup Done；TASK-436 crash-before-clean-shutdown negative test Done；TASK-437 recovery termination executor Done；TASK-438 recovery process-tree termination Done；TASK-439 production recovery wiring audit Done；TASK-440 ADR-0117 recovery boundary Done；ADR-0116 Accepted；ADR-0117 Accepted；TASK-441 platform recovery provider contract Done；TASK-442 Windows recovery provider adapter Done；TASK-443 Host recovery coordinator Done；TASK-453 ADR-0120 acceptance Done；TASK-454 scalar-save payload parser Done；TASK-455 scalar-save execution gate Done；TASK-456 scoped range resolution Done；TASK-457 save-helper shadow and stable file digest evidence Done；TASK-458 save-helper scalar write/Save bridge Done；TASK-459 save-helper scalar-save executor orchestration Done；TASK-460 save-helper COM runner scalar-save backend Done；TASK-461 save-helper receipt JSON and journal/response binding Done；TASK-462 Windows process-tree sleeper fixture Done（PR #1120 / main CI `49779847058` success）；TASK-463 Excel save-helper runtime wiring Done（PR #1122 / main CI `49955390076` success）；TASK-464 Excel save-helper rollback core Done（PR #1124 / main CI `49974329572` success）；TASK-465 Excel save-helper COM rollback backend Done（PR #1126 / main CI `49993871978` success）；TASK-466 Excel save-helper rollback runtime wiring Done（PR #1128 / main CI `50017040248` success）；TASK-467 Orchestrator Stage 2 snapshot/status sync Done（PR #1140 / main CI `50204712153` success）；TASK-468 Excel save-helper real acceptance harness Done（PR #1142 / main CI `50231134389` success）；TASK-469 Excel save-helper real COM acceptance execution Done（PR #1145 / main CI `50246701887` success）；TASK-470 Excel production gate readiness audit Done（PR #1147 / main CI `50704040114` success）；TASK-471 Excel T2.2 production Tool and Host helper-client contract Done（PR #1149 / main CI `50719529979` success）；TASK-472 ADR-0121 acceptance Done（PR #1151 / main CI `50742445627` success）；TASK-473 Excel save-helper v2 control/journal/finalize_saved Done (PR #1153 / merge 9b9381c / main CI 50756003889 success)；TASK-474 Excel save-helper production client and supervisor Done（PR #1168 / merge 371c05d / main CI 50971777554 success）；TASK-475 Windows recovery provider v2 / D8 cleanup matrix Done（PR #1170 / merge 62cab99 / main CI 50998785297 attempt 2 success，10 success + 1 skipped；ADR-0121 D8：显式 journal/shadow roots、v2 save_receipt/shadow_disposition 解析、provider 永不删除 shadow）；TASK-445 serde_json security remediation Done；TASK-446 Draft ADR Done；ADR-0118 Accepted；TASK-447 workflow spec alignment Done；TASK-449 serde_derive yanked remediation Done；ADR-0119 Accepted；TASK-448 automation model inheritance Done；TASK-450 helper-owned writable open Done；TASK-476 Done（agent-core Excel T2.2 writable registry、两个 handler、Runtime L1 anchor 绑定与两阶段 task-end；独立 review 首轮 3 P1 + 3 P2 全部修复，复审 No findings；22 个定向测试通过；PR #1181 / merge 989f5b0 / main CI 51272070905 attempt 1 success，10 success + 1 skipped）；TASK-477 Done（Windows binary composition-root 私有 worker-confined concrete `ExcelT22HelperPort` + `WindowsExcelT22CompositionRoot` facade、稳定 numeric journal ids、OS CSPRNG token source、错误脱敏与分阶段 `terminate`；review 多轮问题全部修复并确认 No findings；11 个 binary 定向测试、client lib 14 / client binary 4 通过；PR #1194 / merge 561a1027 / main CI 51541624119 attempt 1 success，10 success + 1 skipped）；TASK-480 Done (PR #1211 / merge 22a1807f / main CI 52428076941 success); TASK-478 Done（Windows binary-private Excel T2.2 wired composition root、单调 recovery fail-closed gate、canonical decimal journal id task-end recovery 与无 Excel runtime-check；独立 review 首轮 1 P1 + 1 P2 + 1 P3 全部修复并复核 No findings；7 个 wired runtime 定向测试、2 个真实二进制 integration 通过；PR #1206 / merge 0c0d0c0 / main CI 52225065109 attempt 1 success，10 success + 1 skipped）；production recovery wiring、COM save 与 production surface 继续 NO-GO。
> **TASK-479 Done（2026-12-28 automation closeout document relocation）**：PR #1208（22/22 contexts，21 success + 1 skipped，0 failed）/ merge `1286e7e7` / main CI `52241088196` success；合并后 `automation-rounds --run-date 2026-12-28` PASSED。
> **TASK-480 Done（2026-12-29 Excel T2.2 wired runtime real crash/hang acceptance）**：8/8 人类在场真实 Excel/COM 场景全部通过（43.40s，最终 `EXCEL.EXE=0`、helper=0），修复 `capture_l1_anchor` 接线、跨域 fingerprint、abort 清理顺序、helper-kill guest stdin 写端持有和离线 drift 注入；PR #1211 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `22a1807f` / main CI `52428076941` success（10 success + 1 skipped，0 failed）；production surface 继续关闭。
> **TASK-478 Done（2026-12-28 Excel T2.2 Windows wired composition root）**：新增 binary-private `excel_t22_runtime`，把 `WindowsExcelT22CompositionRoot` 产出的 concrete helper port/token source、`ExcelT22WritableHandlers` 与 `WindowsRecoveryProvider` 显式组合；startup/task-end/shutdown 统一使用同一 journal root、timeout 与 `journal_ids` 产生的 canonical 十进制 task/session，任一 recovery error 或非 clean receipt 都会持续阻塞后续 open/write/task-end。新增私有 `--excel-t22-runtime-check` 真实二进制自检，全程不启动 helper/Excel/COM 且不回显私有参数；独立 review 首轮 1 P1 + 1 P2 + 1 P3 全部修复并复核 No findings；PR #1206 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `0c0d0c0` / main CI `52225065109` attempt 1 success；真实 Excel/COM crash/hang 验收、ToolBus、`tools.json`、rollback recipe、assembly 与 production surface 继续关闭。
> **TASK-401 Done（2026-11-25）**：ADR-0111 冻结 `platform-windows` 窄公共 `ExcelComRunner` 边界；公开 create/PID/read-only `.xlsx` open/active-sheet text/close/shutdown，COM 状态不跨线程。人工真实 COM 单工作簿验收通过，文件 digest 不变、最终 `EXCEL.EXE=0`；PR #851 merge `c629434` / main CI `45533518843` success，生产 ToolBus 与 `tools.json` 仍未注册。
> **TASK-395 Done（2026-11-24）**：Excel T2.1 fake runtime、session registry、parser 与四个纯逻辑 handler 已通过 27 个专项测试；ADR-0109 / TASK-397 提供无损 typed `HandlerFailure`，TASK-398 已完成四个私有 `ToolHandler` 包装。按 ADR-0110，下一步先完成真实 COM、人类在场单次 `.xlsx` 与重复收敛，最后才做 production `tools.json`/ToolBus registration。
> **TASK-395 round 3（2026-11-23）**：复核轮次门禁为 PASSED（`existing=2`、`next_round=3`、`N_auto=2`）；状态/漂移证据 PR #815 merge `27761bb` / main CI `45218038608` success。`DRIFT-395-2` 已由 TASK-396 运行日收口并保留历史记录。
> **真机收口：TASK-309 / TASK-317 / TASK-318 / TASK-319 Done（2026-10-19）** —— Paint 全工具集真机路径（形状 / 轮廓 / 填充 / 大小 / 画笔 / 颜色 / 落笔）14 步全部 `Committed`，`1 passed / 0 failed`；stable before/after content address 与画布裁剪证据见 `LEDGER.md` 与 `docs/memory/apps/paint.md` §13.22。
> **TASK-320 Done（2026-10-20）**：Windows UIA `ClassAndRole` 改为 class-only 搜索后用 `CurrentControlType` 本地过滤，经典 `#32770` 文件对话框中的文件名 Edit 可唯一解析；真实 Paint T3.2 回归 **10/10 passed**，独立坐标误差 **0 px**。
> **TASK-045 Done（2026-10-20）**：Paint T3.2 打开 PNG → 读尺寸 / 缩放 → 区域标记 → 另存 PNG 全链路完成；真实 10/10、`zoom_ratio=0.5`、坐标误差 0 px，保存文件为 PNG。
> **TASK-256 / TASK-044 Done（2026-10-19）** —— T3.1 真机单次验收 `1 passed / 0 failed`；T3.1 标准用例十次真机运行 **10/10 passed（success_rate=1.0）**；拖拽终点坐标误差 **0 px**（期望/实际均为 `(1458, 859)`，判据 2 px）。
**TASK-301 Done**（tool-bus server 公开契约覆盖率；server.rs 83.58% → 89.55%、assistant-tool-bus crate 91.15% → 91.58%；新增 3 个公开 API 契约测试；生产源码零改动；PR #421 / merge `81673be`；CI 11/11 SUCCESS）；**TASK-300 Done**（storage blob store 公开契约覆盖率；content.rs 78.26% → 90.97%、crate 88.97% → 91.35%；新增 6 个公开 API 契约测试；生产源码零改动；PR #419 / merge `6e5d8fe`；CI 11/11 SUCCESS）；**TASK-299 Done**（tool-bus handler 公开契约覆盖率；`handler.rs` 75.38% → 100.00%、crate 89.91% → 91.15%；生产源码零改动；PR #416 / merge `6f8ea6d`）；**TASK-298 Done**（replay 提供者公开契约覆盖率；`provider.rs` 85.19% → 95.27%、crate 87.28% → 92.95%；生产源码零改动；PR #414 / merge `0bd493a`）；**2026-10-14 运行日阶段报告完成（round 7，机制 = automation，docs-only；`N_auto` 计入后 5，未越 ADR-0089 闸门；PR #395 / merge `f39e572`）**；**TASK-291 Done（audit 错误公开契约覆盖率；error.rs 52.27% → 100.00%、crate 90.44% → 95.87%；生产源码零改动；PR #392 / merge `60947ff`）**；**TASK-290 Done（PL-010：LEDGER `pending` 口径；docs-only；PR #388 / merge `4e9bce6`）**；**TASK-289 Done**（verify fingerprint 公开契约覆盖率；`fingerprint.rs` 83.55% → 96.71%、crate 90.82% → 92.04%；新增 3 个公开 API 契约测试；生产源码零改动；PR #384 / merge `8d4534a`）；**TASK-288 Done**（verify 视觉公开契约覆盖率；`visual/assert.rs` 81.44% → 89.36%、crate 88.51% → 90.82%；生产源码零改动；PR #382 / merge `d45c1eb`）；**TASK-287 Done**（拆分 `paint_handlers.rs`：UIA / 输入原语与选中态 / 几何辅助抽到 `paint_handler_actions.rs` / `paint_handler_selection.rs`，主文件 900 → 578 行；纯搬移、行为零变更；`hygiene/file-too-long` 对该文件告警清零；PR #378 / merge `226b86d`）；**TASK-286 Done**（core planner 模型输出解析契约覆盖率；`planner.rs` 80.00% → 93.25%、`assistant-core` crate 90.04% → 92.09%；新增 17 个跨平台契约测试；生产源码零改动；PR #371 / merge `b718aa4`）；**TASK-285 Done**（policy 规则模型校验契约覆盖率；`model.rs` 83.64% → 100.00%、policy crate 92.25% → 95.03%；PR #369 / merge `93173a3`）；**TASK-284 Done**（`StorageBlobSink` 公共契约覆盖率；`blob_sink.rs` 54.39% → 100.00%、crate 76.56% → 76.86%；PR #367 / merge `bff4c12`）；**阶段 1（三试点闭环：Notepad → Paint → Edge/Chrome）进行中**。
> **TASK-041 Done（拆分 A + B）**：ADR-0073 冻结「像素遮挡归平台层 / `NeverPersist` 不保留 `ImageRef` / 滚动清理有界」，`crates/capture` + `crates/dlp/src/redact` 零依赖纯逻辑（15 专项测试）；ADR-0076 落地 Windows GDI `PrintWindow` 单窗口截图 + UIA `IsPassword` 像素遮挡 + `ImageBlobSink` 注入（平台层算内容地址、binary `StorageBlobSink` 用 `crates/storage` 落盘并核对地址，未注入 → 显式 `Fatal`），`DRIFT-041-2` / `PL-112` 闭环；真机截图与真机 blob 落盘由 **TASK-246** 取证。
> 状态：**TASK-052 Done（ADR-0082 指令来源归因；阶段 1 进行中）**：core 新增 `InstructionOrigin` / `InstructionAttribution` 纯模型，固定四类 token 并按来源校验父目标 / 来源引用；`app_content` 只作高风险信号，UI 继续默认拒绝并需显式覆盖；零 protocol / DB schema 变更。
> **TASK-230 Done**：storage `0005` 新增 `conversations` + `conversation_messages` 与会话 / 消息树公开记录 API；真实关闭并重开 SQLite 后逐字段一致，缺失会话、非法父子关系和 revision 跳号显式失败，`PL-092` 闭环。
> **TASK-231 Done**：ADR-0067 将 `pointer_action` 起始点与 `DragTo` 释放点的 `CoordinateSpace` 显式化；旧混合 DPI 收敛启发式已删除，起点 / 终点分别按各自显示器 scale 换算，未知设备 / DPI 不一致 / 越界点显式失败，`PL-074` 闭环。
> **TASK-228 Done**：四个 Windows 真机 `#[ignore]` 用例改为覆盖写结构化记录（`pass|skip|fail` + 非空原因 + 测量值），`tools/acceptance-report` 严格校验并区分全 pass / 含 skip-fail / 非法记录；真机一轮 **4 pass / 0 skip / 0 fail**，`PL-106` 闭环。
> **TASK-233 Done**：生产装配接入 storage 会话持久化 —— 新增 `StorageSessionStore` 适配器与 `with_storage_session_store()` 开关，生产 `production.rs` / `main.rs` 两处不再注入 `MemorySessionStore`；适配器级跨重开逐字段一致、负向四类显式失败、装配级关库重开读回均取证，`PL-108` 闭环。
> **TASK-237 Done**：三连发自动化审计收口 —— `PL-062` 闭环（`xtask replay --suite core` 交付后与 `AGENTS.md` §6 一致，实测 EXIT 0）、孤儿自动化目录删除、`TASK-235` 状态行归一；TASK-234 / 235 / 236 独立复核全绿。
> **TASK-238 Done**：ADR-0071 冻结截图管线 / 出域脱敏的 crate 边界 —— 新增 `crates/capture`（平台无关窗口截图管线，唯一原语 = `platform/api` 的 `WindowProvider::capture`）与 `crates/dlp`（出域策略 + 脱敏 + 截图遮挡）两个零第三方依赖骨架，架构 §3 布局追加 `capture/`；`PL-102` 闭环，解锁 1b TASK-041 / 042 与 1c TASK-050。
> **TASK-239 Done**：停车位存量复核收口 —— 新增 `docs/audits/parking-lot-review-2026-10-05.md`，`docs/PARKING_LOT.md` 仅追加 48 行复核结论；补记 13 条已闭环/取代、保留 35 条待治理或人工裁决。
> **TASK-240 Done**：任务卡状态行全量清扫完成 —— 18 张台账已 Done 但卡面仍 `Ready` / `InProgress` 的卡按实更正；只改状态行，卡正文、执行记录与产品代码零改动。
> **TASK-242 Done**：三连发审计收口 —— 补正 TASK-076 的滞后状态行（LEDGER L88 早已声称 Done，commit `0f05ef7` 实际没改），并把 TASK-002 的卡面 / PLAN / LEDGER 三方不一致开成 **PL-109**（待人类裁决）。
> **TASK-245 Done**：2026-10-06 四连发审计收口 —— `LEDGER.md` 里 TASK-041 的 merge-hash 行原**重复 5 次**且插错位置，已去重为 **1 条**（404 → 400 行、完全重复行组归零）；`PL-111` 落点 = `DRIFT-041-2`（storage sink 待裁决）+ ADR-0074 号冲突 + `DRIFT-042-1` / `PL-110`。
> **TASK-042 Done**：视觉验证纯逻辑 —— ADR-0074 冻结 `visual_assert` 扁平结构化形状（`field` + `op` + 具名容差 + `confidence_min`）与 pHash / dHash 64-bit 口径（`max_hamming_distance` 上限 24，随机图对 `P(≤24)=2.997%<5%`）；`crates/verify/src/visual/**` 零依赖落地 21 个专项测试。
> **TASK-247 Done**：`visual_assert` 接进后置断言引擎（ADR-0077）—— `parse_postconditions` 认该 kind、`Postcondition::VisualAssert` 承载形状；参考图 / 实测图经 `evaluate_postcondition_with_visual` / `verify_postconditions_with_visual` 的**并列参数**传入（像素不进可序列化的 `Observation`）；无图 / 低置信 → `NotEvaluable`，既有入口签名不变。`PL-110` / `DRIFT-042-1` 闭环。
> **TASK-248 Done**：**`PL-023` 作废**（人类 2026-10-06 裁决）—— ADR-0078 裁定**不设立 `scripts/`**（脚本类内容归 `tools/`）、`docs/nightly/logs/` 亦不设立（留痕走 ADR-0054）；附表变更规则第 3 条与 ADR 0069 行的过期指向已改指 ADR-0078，ADR-0069 的「不预授权」结论不变。
> **TASK-243 Done**：**PL-109 裁决收口 —— 人类 2026-10-05 定 `TASK-002 = Done`**；`PLAN.md` 阻塞项删去「TASK-002 仍 Blocked」、`MEMORY.md` §1 改写、`LEDGER.md` 记录裁决、`docs/PARKING_LOT.md` 标 PL-109 闭环；SPIKE-A banner 与 2026-09-30 审计快照加前向标注。
> 产品代码自阶段 1 起才落地（`crates/protocol` / `crates/storage` / `crates/audit` / `crates/core` 骨架 / `crates/secrets` /
> `xtask` 护栏 / **`crates/platform/api`**（平台抽象层：4 个纯类型 + 3 个 trait 形状 + 能力矩阵）/
> **`crates/platform/windows`**（Win32 / UIA provider：树快照 / selector 链解析 / 读写 / 指纹 / 窗口枚举）已完成，
> TASK-017 的 7 条 DRIFT 已全部裁决落地（**ADR-0043** 元素解析加 scope / **ADR-0044** 歧义策略收敛为唯一
> `ErrorAndAsk` / **ADR-0045** 非宿主平台编译门禁进 `AGENTS.md` §6；PL-068 / 069 / 070 闭环），
> 同 crate 的合成输入（`SendInput`）+ 坐标归一化（DPI / 多屏）+ IME 也已落地（TASK-018 —— 铁律 5 的 **L4** 层；
> 真机验收 2/2；新提 PL-074）；`apps/automation-host` + `crates/ipc`（TASK-019：帧 / 握手 token / NamedPipe / 对端身份白名单 / 双向心跳 / 看门狗）也已落地并经真实进程 kill 断连验收；**`crates/tool-bus`**（TASK-020：MCP client(`rmcp`) + **同进程** MCP server + draft-07 子集参数校验（不支持即拒绝） + 统一返回信封（`untrusted` / `truncated`） + 工具集指纹 + 动态挂载（> 40 告警））、**`crates/policy`**（TASK-021：唯一放行点 / 默认拒绝 / deny 优先 / DSL v0 / 参数护栏）、**`crates/undo`**（TASK-024：L0~L3 + 三类锚点 + 回滚剧本 + 冲突检测 + incident）、**`crates/lease`**（TASK-025：三模式矩阵 + TTL / 续租 / 用户抢占 + 零提交批量获取）、**`crates/model-gateway`**（TASK-026：同步拉取式流 / 路由 / fallback / backoff / cache hint / 成本）与 **`crates/hitl`**（TASK-027：ADR-0048 无损 confirmation 投影 / 审批与四维授权 / 接管与暂停恢复 / diff 数据）均已落地；TASK-036 已完成并合并 PR #88（merge `0b64f85`）；TASK-037 已合并 PR #92（merge `6e9c85a`）；TASK-038 已合并 PR #94（merge `5860840`），下一张是 TASK-039。**当前阶段详情以 `PLAN.md` 为准**。

---

> **TASK-395 Done（2026-11-24）**：Excel T2.1 test-only fake runtime、ToolBus-isolated session registry、path/range/read-mode parser、四个纯逻辑 handler 与 **27/27** 专项测试已闭环；TASK-398 的四个私有 `ToolHandler` 包装已通过 in-process ToolBus 合同测试；`tools.json` 仍为空，未启动 Excel/COM/GUI。`DRIFT-395-1` 已由 ADR-0109 / TASK-397 解除。

## 这个项目最特别的一点

它主要由 **AI coding agent**（Codex / opencode / Claude Code）实现，人类负责规划、审阅与裁决。
因此仓库里有一半的"代码"其实是**约束 agent 的机制**：
任务卡、write scope、约束回执、漂移触发器、机器护栏、长期记忆文件。
如果你只想看架构，直接读架构文档；如果你想让 agent 在这个仓库里干活，**必须先读 `AGENTS.md`**。

---

## 产品层 vs 工程元层（读任何文档前先分清这一条）

本项目由 AI coding agent 实现、人类审阅，因此仓库里有大量**不属于产品**的东西。
判定标准只有一句话：**「删掉它，产品的行为会变吗？」不会 → 工程元层。**

| 层 | 包含 | 会被构建进发布物吗 | 受什么约束 |
|---|---|---|---|
| **产品层** | `crates/`、`protocol/`、`adapters/`、`adapters-private/`、`apps/`、`fixtures/`、`eval/` | ✅ 是 | `docs/spec/*` 的契约 ＋ `AGENTS.md` |
| **工程元层** | `AGENTS.md`、`docs/governance-ai-agent-execution.md`、`docs/subagent-orchestration.md`、`docs/automation-charter.md`、`docs/automations/*`、`MEMORY.md` ＋ `docs/memory/*`、`LEDGER.md`、`docs/PARKING_LOT.md`、`docs/adr/*`、`xtask/`、`.github/workflows/*` | ❌ 否 | 只受 `AGENTS.md` 约束 |

**为什么要正式区分**（ADR-0029 D5）：这条边界此前只存在于口头，造成三个真实症状 ——
① 文档地图把「自动化章程」与「存储设计」并列，读者（尤其是将来开源后的外部读者）
分不清哪些是产品的设计、哪些是「我们怎么干活」；② 每次讨论自动化都要重新解释一遍
「它不影响 `crates/` 里的任何代码」；③ 护栏工具与治理文档的体积已接近产品文档，
若不分类，「阶段 0 零产品代码」这个事实会被掩盖（此前只能靠一句免责声明打补丁，那是补丁不是结构）。
边界不清的真实代价是**注意力错配**：工程元层的讨论会被误当成产品需求变更，反之亦然。

> **推论**：工程元层的 ADR（自动化机制、护栏工具口径、ADR 编号治理…）**不构成产品决策**，
> 也不改变任何 `docs/spec/*`。审阅它们不需要产品上下文；反过来，审阅产品 spec 也不需要读它们。

---

## 文档地图（按需读，不要全读）

| 你想做什么 | 读什么 |
|---|---|
| 让 AI agent 在本仓库干活 | **`AGENTS.md`**（唯一入口，含十条铁律与会话协议） |
| 了解整体架构（分层、进程边界、安全、平台差异） | `cross-platform-ai-assistant-architecture-v2.md` |
| 了解"某个应用能不能接、怎么接" | `target-apps-feasibility.md` |
| 了解现在做什么、不做什么 | `PLAN.md` → `plans/<当前阶段>.md` |
| 回忆项目已知什么 / 否决过什么 / 踩过什么坑 | `MEMORY.md`（**L0 索引**，≤150 行，含路由表）→ 按路由跳读 `docs/memory/*` |
| 了解治理机制（任务卡、CI 门禁、代码规范、验收分离） | `docs/governance-ai-agent-execution.md` |
| 了解多 agent 如何分工 | `docs/subagent-orchestration.md` |
| 了解存储方案与性能预算 | `docs/storage-design.md` |
| 了解全项目拆解顺序 | `docs/wbs-overview.md` |
| 了解无人值守自动化的**纪律与边界** | `docs/automation-charter.md`（章程 v1.4 §11：一主一备 —— 主 = Codex 原生 scheduled tasks，备 = 任务计划程序 + `codex exec`） |
| 查自动化的**具体操作**（建 / 改 / 删 / 立即运行 / 暂停 / 停止 / 恢复） | `docs/automations/codex-automations-operations.md`（ADR-0029 的主交付物；每条结论都带 `[官方]` / `[实测]` / `[未验证]` 证据标签） |
| 查契约细节 | `docs/spec/`（naming 已就位，其余陆续产出） |
| 查"为什么当初这么决定" | `docs/adr/README.md`（**编号登记表**：哪些号已有文件 / 哪些只是待建）→ 具体 `docs/adr/NNNN-*.md` |
| 查台账 / 停车位 / 依赖登记 | `LEDGER.md` / `docs/PARKING_LOT.md` / `docs/DEPENDENCIES.md` |

---

## 当前阶段
> **TASK-480 Done（2026-12-29 Excel T2.2 wired runtime real crash/hang acceptance）**：8/8 人类在场真实 Excel/COM 场景全部通过（43.40s，最终 `EXCEL.EXE=0`、helper=0），修复 `capture_l1_anchor` 接线、跨域 fingerprint、abort 清理顺序、helper-kill guest stdin 写端持有和离线 drift 注入；PR #1211 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `22a1807f` / main CI `52428076941` success（10 success + 1 skipped，0 failed）；production surface 继续关闭。
> **TASK-479 Done（2026-12-28 automation closeout document relocation）**：将 PR #1205 误落在 `docs/automations/` 的 holiday closeout 审计迁到 `docs/audits/2026-12-28-holiday-automation-chain-closeout.md`；恢复 PR #1206 合并冲突覆盖的 holiday closeout LEDGER 行；在 automation operations 中固化直属文件白名单与 closeout 审计落点。保持 `automation-rounds` fail-closed 不变，不改 xtask、产品代码、依赖、schema、公共 API 或 production surface；PR #1208 / merge `1286e7e7` / main CI `52241088196` success；合并后 `automation-rounds --run-date 2026-12-28` PASSED。
TASK-478 Done（2026-12-28 Excel T2.2 Windows wired composition root）：新增 binary-private `WindowsExcelT22WiredRuntime`，从同一显式 `ExcelSaveHelperConfig` 先构造 `WindowsRecoveryProvider`，再组合 `WindowsExcelT22CompositionRoot` 的 concrete helper port/token source 与 `ExcelT22WritableHandlers`；startup/task-end/shutdown 复用同一 journal root/timeout 与 canonical 十进制 `journal_ids`，任一 recovery error 或非 clean receipt 均单调阻塞后续 open/write/task-end。新增无 Excel `--excel-t22-runtime-check` 与真实二进制非回显自检；独立 review 首轮 1 P1 + 1 P2 + 1 P3 全部修复并复核 No findings；7 个 wired runtime 定向测试、2 个真实二进制 integration、agent-core lib 243 passed/1 ignored、fmt/clippy/arch 通过；PR #1206 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `0c0d0c02439e48e05dd55c7bbb29928e2421d6f1` / main CI `52225065109` attempt 1 success。真实 Excel/COM crash/hang 验收、T2.1 production elevation、ToolBus、`tools.json`、rollback recipe、assembly 与 production surface 继续关闭。
TASK-477 Done（2026-12-24 Excel T2.2 Windows concrete helper-port adapter）：在 Windows binary composition root 新增真正私有 `excel_t22_windows` 模块（不进入 Host 库 API），二进制根仅导出 `WindowsExcelT22CompositionRoot` 显式构造 facade；专用 worker 线程独占非 `Send` 的 `ExcelSaveHelperClient` 并实现 `ExcelT22HelperPort`，不增加 `unsafe impl Send`。稳定 non-zero/domain-separated numeric journal ids、OS CSPRNG token source、closed selector/scalar/receipt/identity/phase 映射、固定阶段错误文本、open 失败条件清理和 worker Drop join 已完成；`ExcelSaveHelperClient::terminate` 分阶段终止并 reap 自有 helper、保留 durable early journals、所有终止/pipe-close 失败固定 `Fatal`，仅在成功后释放 session/permit。独立 review 首轮 1 P1 + 3 P2 + 1 P3、复审 2 P2 与最终复核 1 P2 全部修复，确认 No findings（P0-P2）；11 个 binary 定向测试、agent-core lib 243 passed/1 ignored、Windows client 14 / supervisor 5 / real binary 4、fmt/clippy 与 arch 通过；PR #1194 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `561a1027aa99baeb8e1debea4051b95ef35e6dcb` / main CI `51541624119` attempt 1 success。functional assembly 接线、当前 wired runtime 真实 Excel/COM、ToolBus、`tools.json`、rollback recipe、assembly 与 production surface 继续关闭。
TASK-476 Done（2026-12-23 agent-core Excel T2.2 writable registry / handlers）：新增 production-private doc-hidden `assistant-agent-core::excel_t22`，固定单 active writable session、opaque token/CSPRNG source 注入、15 分钟与 task 边界、exact `open_writable`/`write_and_save` 输入与固定模型投影、workbook SHA-256、唯一 Runtime L1 anchor 与 pre/post digest 对齐、receipt 独立校验、pre-digest mismatch 自动 rollback，以及 helper disposition + recovery clean 后才释放 anchor 的两阶段 task-end。22 个定向测试、agent-core 243 passed/1 ignored、no-run、fmt、clippy 与 arch 通过；独立 review 首轮 3 P1 + 3 P2 全部修复，复审 No findings（P0-P3）；PR #1181 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `989f5b0` / main CI `51272070905` attempt 1 success（10 success + 1 skipped）；concrete helper adapter、assembly、ToolBus、`tools.json`、rollback recipe 与真实 Excel/COM 继续关闭。
TASK-475 Done（2026-12-22 Windows recovery provider v2 / D8 cleanup matrix）：`WindowsRecoveryProvider::new(journal_root, shadow_root)` 显式校验 canonical 本地、非 reparse、仓库外且 disjoint 的 journal/shadow roots，每次 sweep 复核配置并要求 `RecoveryRequest::journal_root` 一致。恢复 parser 升至 schema v2，按 phase exact 校验 saved ADR-0120 receipt（A1/named-range、scalar、fingerprint/file/shadow digest）与 closing/terminal `shadow_disposition`，拒绝 v1、缺/多字段、identity/path/deadline/disposition drift。D8 矩阵保留无 clean-control 证明的 `starting/open` 与全部 `writing/saved` journal+shadow；`closing/terminal` 仅在 helper/Excel 收敛且 `none` 对应空 shadow root，或 `rolled_back/committed` 对应 receipt pre/post 文件 digest 且 receipt shadow 已不存在时清理 journal。provider 永不删除 shadow，destructive action 前重读 journal，仅完整 identity 匹配的 Excel 可在 helper 退出后终止，失败保留证据并停止后续动作。本地 fmt、clippy `-D warnings`、recovery 45、lib save_helper 218、supervisor binary 33、client binary 3、helper binary 7、acceptance 4 passed/2 ignored 与 workspace no-run 通过；PR #1170 checks 11/11 success（run `50996683357`）/ merge `62cab99` / main CI `50998785297` attempt 2 success（10 success + 1 skipped，macOS attempt 1 runner queue cancel recovered by rerun）；production Host/ToolBus/assembly 与真实 Excel/COM 继续关闭。
TASK-474 Done（2026-12-22 Windows production Excel helper client/supervisor）：按 ADR-0121 D5 / D9 第 2 步前半新增 production-private、doc-hidden `ExcelSaveHelperClient` 与 library-private supervisor。显式配置校验 canonical 本地 PE、已存在且非 reparse/仓库外的 journal/shadow roots、disjoint 与 100..=30000 ms timeout；固定 12 参数 CLI，CSPRNG pipe nonce 与 environment-only token，stdio null 与 `CREATE_NO_WINDOW`；捕获完整 helper identity，强制全 Host 单 active helper 与单 in-flight request，并按 correlation/phase/shape/Excel identity/receipt-range-digest 校验响应。失败与 Drop 均终止并 reap helper 树；真实 helper 集成测试只覆盖 control-only 会话、第二路 spawn 前拒绝与 Drop 回收，不启动真实 Excel/COM。本地 fmt、clippy `-D warnings`、202 个 lib save_helper 测试、3 个 client binary 测试、30 个 supervisor 测试、7 个 helper binary 测试、4 个非 ignored acceptance 测试（2 个真实 Excel 测试仍 ignored）、workspace no-run 与治理门禁通过；PR #1168 checks 11/11 success（run `50969886025`）/ merge `371c05d` / main CI `50971777554` success（10 success + 1 skipped）；recovery v2、Host registry、ToolBus、`tools.json`、rollback recipe、assembly 与 production surface 继续关闭。
TASK-473 Done（2026-12-18 Excel save-helper v2 control/journal 与 finalize_saved）：按 ADR-0121 D6/D7 实现私有 helper control/journal schema v2、exact `finalize_saved`、`ShadowDisposition` 与 `save_attempted` latch；真实 Windows runtime 复验 post digest 与 retained shadow evidence 后删除 shadow，closing/terminal journal 记录 disposition。本地 fmt、clippy、目标测试（185+7+26+4）与治理门禁通过；production Host/client/recovery、ToolBus、`tools.json`、rollback recipe 与 assembly 仍未开放。 PR #1153 checks 22/22 completed (21 success + 1 skipped, 0 failed); merge 9b9381c; main CI 50756003889 success.
TASK-458 Done (PR #1102 / main CI `49480787982` attempt 2 success): the private save-helper runner exposes a doc-hidden closed scalar write bridge. It validates the scalar and selector before dispatch, re-resolves the exact selector on the worker, requires the live resolved range to equal the expected range before writing `Value2`, recalculates, and returns row-major `Value2`/`Formula` readbacks with mode/shape/address checks. A separate narrow Save command is available for a later executor after readback verification. Shadow/digest/receipt/journal/executor and production surfaces remain closed.
TASK-459 Done (PR #1114 / main CI `49703259028` success): the private save-helper package now exposes a doc-hidden scalar-save orchestration core over a narrow backend port. It validates closed request/timeout inputs before side effects, executes identity verification, resolution, pre metadata fingerprint, shadow capture, scalar write/Calculate/Value2+Formula readback, exact scalar verification, separate Save, stable post-save digest, post fingerprint, and retained-shadow verification in ADR-0120 order, then returns a path-free typed receipt with canonical row-major readback digests. ControlSession/server/binary/COM wiring, receipt JSON, journal publication, rollback, and production surfaces remain closed.
TASK-460 Done (PR #1116 / main CI `49713884153` success): the private save-helper package now has a doc-hidden COM-runner adapter implementing the scalar-save backend port. It binds each request to the owned workbook handle's canonical path before the first runner command and delegates ownership, range resolution, metadata fingerprint, scalar write/readback, Save, stable post-save digest, and UTC time through existing narrow runner bridges. Fake-COM plus real temporary workbook/shadow tests cover success order, path mismatch, stale/foreign handles, invalid inputs, write/Save/post-digest failures, and receipt non-leakage. ControlSession/helper CLI/JSON/journal wiring, real Excel, and production surfaces remain closed.
TASK-461 Done (PR #1118 / main CI `49741545699` success): the private save-helper package now has an exact ADR-0120 receipt JSON encoder and a request-bound validator. The validator checks request id/workbook path, selector and scalar agreement, worksheet/scope identity, canonical A1 addresses and metrics, fingerprints, shadow equality, bounded names, and helper time before phase/journal advancement. One typed `ValidatedSaveReceipt` is stored from the validated response; the saved journal and accepted response render deterministically from that source, with full-field equivalence tests comparing the real `assistant-ipc` response `save_receipt` to the journal encoder across A1 name/ordinal, named workbook/worksheet, and no-receipt responses. `DRIFT-461-1` records the convergence from a single shared `JsonValue` to the typed source required by the `handle_discipline` token gate. Independent re-review reports no findings (P0-P3). Real helper executor/CLI/COM wiring and production surfaces remain closed.
TASK-462 Done (PR #1120 / merge `c49630d` / main CI `49779847058` success): the private Windows platform test fixtures now launch a project-owned `assistant-test-sleeper` binary instead of PowerShell/cmd/ping. The sleeper root spawns one direct child copy of itself, keeps the root alive for the child duration, publishes the child PID when requested, and returns an explicit nonzero failure on invalid/start/write/wait errors without any GUI or user input. Recovery-provider, watchdog, and supervisor-binary tests recognize only the project sleeper image, preserve stale-identity and five-second bounds, and terminate/wait both root and descendant PIDs from Drop using only pre-captured complete identities. Four targeted filter groups completed 50 iterations each in both single-threaded and 8-thread runs (400 runs total), with no new Application Popup event 26, no residual fixture processes, and no leftover fixture temp paths. Bounded current-exe/package-artifact discovery covers both `deps` and CI `build/<package>/<hash>/out` layouts; production code, dependencies, schema, and public APIs are unchanged.
TASK-463 Done (PR #1122 / merge `d66b326` / main CI `49955390076` success): the real Windows Excel save-helper binary now injects one private runtime that implements both `WritableWorkbookOpen` and `ScalarSaveExecutor`, sharing one COM runner, owned workbook handle, mutex, kill-on-close job, and `ExcelSaveHelperShadowStore`. Writable-open and scalar-save reject noncanonical workbook paths before Excel creation/COM, scalar-save rechecks the control Excel identity before translating to the TASK-459 request, executes the real TASK-460 backend with the 3-second stable post-save digest, and returns the TASK-461 exact receipt JSON. The fixed CLI and supervisor add required `--shadow-root` validation for local bounded syntax, mapped/remote drives, reparse/UNC targets, and canonical journal overlap with a post-open recheck. Legacy/test-only entry points retain `UnavailableScalarSaveExecutor`. Package/workspace tests, three-platform clippy, fmt, six governance gates, and the final independent review (`No findings`, P0-P3) passed; PR #1122 checks completed 22/22 (21 success + 1 skipped, 0 failed) and post-merge main CI succeeded (10 success + 1 skipped, 0 failed); real Excel/COM acceptance and production surfaces remain closed.
TASK-464 Done (PR #1124 / merge `601fb2d` / main CI `49974329572` success): the private save-helper rollback core verifies request/canonical-path/digest/shadow evidence, post-save metadata and stable file digests, closes the owned backend, revalidates the file after close, atomically restores the retained shadow bytes through a synced temporary and original backup, and only then cleans the shadow. Published-target failures re-check the owned digest before deleting anything; user drift preserves target, backup, and shadow with a typed `VerifyFailed`, while filesystems without hard links fall back to create-new backup copies without overwriting a reappeared target. A doc-hidden narrow rollback backend and core fix the sequence without exposing COM pointers; the unwired `rollback` payload now fails closed with `CapabilityMissing` and leaves phase/journal unchanged. Rollback tests, package/workspace tests, three-platform clippy, fmt, governance gates, and final independent review (`No findings`, P0-P3) passed. PR #1124 final checks completed 22/22 (21 success + 1 skipped, 0 failed; push run `49972511039` / pull_request run `49972517520`), and post-merge main CI succeeded (10 success + 1 skipped, 0 failed); runtime/binary rollback wiring and real Excel acceptance remain follow-up work.
TASK-465 Done (PR #1126 / merge `3634ea3` / main CI `49993871978` success): the private save-helper package provides a doc-hidden `ExcelComRunnerSaveHelperRollbackBackend` that binds existing owned runner/workbook slots to the expected canonical workbook path. Pre-close path, ownership, and metadata fingerprint failures leave both slots intact and fail closed before COM close. `close_for_rollback` consumes the slots, runs workbook close followed by bounded runner shutdown even when close fails, preserves the primary typed error, returns an explicit `Fatal` combination when both fail, and exposes a cleanup incident for the later runtime/control-loop mapping. Eight real temporary workbook/shadow plus fake COM tests cover success restore and slot consumption, path mismatch, missing slots, ownership/fingerprint failures, single and double close failures, quit failure, and file/shadow evidence retention. Rollback tests, package/workspace tests, three-platform clippy, fmt, and governance gates passed; PR #1126 checks completed 22/22 (21 success + 1 skipped, 0 failed), with the first push-run Windows job hitting the known `excel_save_helper_binary` identity cold-start flake and passing after a job-only rerun, and post-merge main CI succeeded (10 success + 1 skipped, 0 failed); ControlSession/runtime/binary rollback wiring, real Excel acceptance, and production surfaces remain follow-up work.
TASK-466 Done (PR #1128 checks 22/22, main CI `50017040248` success): exact `{"operation":"rollback"}` payload parsing and a narrow `ExcelSaveHelperRollbackExecutor` port are now wired through `ControlSession` and the real `WindowsExcelSaveHelperRuntime`. A successful save keeps one validated receipt across heartbeat while the response-only receipt clears; rollback consumes that receipt but only clears it after the closing journal commits. Rollback failures preserve phase/journal/receipt, explicitly clean up the runtime, and combine cleanup failure into a `Fatal` error plus cleanup incident. Shutdown from Closing requires runtime cleanup before publishing terminal; the server loop drains and closes after a terminal response. The real runtime verifies control/owned identity, maps the receipt through the COM rollback backend and core, and retains the process job while clearing the mutex after runner consumption. Control/runtime tests, server fake-transport terminal exit, binary no-open fail-closed, package/workspace tests, three-platform clippy, fmt, and governance gates passed; independent review issues P1/P2/P3 were fixed and re-review returned `No findings (P0-P3)`. The initial post-merge macOS jobs were infrastructure-cancelled while queued before steps ran and passed after a full rerun without code or CI changes. Real Excel acceptance and production surfaces remain follow-up work.
TASK-467 Done (PR #1140 / merge `c7582001` / main CI `50204712153` success): refresh `MEMORY.md` §1 from the stale 2026-10-05 Stage 1 snapshot to Stage 2 stable fact-source pointers, and correct the `plans/stage-2-excel.md` TASK-395 status markers to Done without rewriting the task description. Governance documentation only; no product code, tests, dependency, schema, public API, ADR/spec, or historical record changes.
TASK-468 Done (2026-12-18 Excel save-helper real acceptance harness): add default-ignored single and 10/10 real Excel integration harnesses for the existing `assistant-excel-save-helper` binary. The harness launches the real helper, drives authenticated `start_session -> open_writable -> execute_scalar_save -> heartbeat -> rollback -> shutdown`, validates the exact ADR-0120 receipt contract, stable observed post-save digest, exact byte restore, all six journals bound to helper/Excel identities and the accepted save response, shadow cleanup, helper exit, and final `EXCEL.EXE=0`, and preserves per-round evidence. Non-ignored tests validate exact control payloads, fail-closed configuration, and receipt/journal drift without launching Excel; production surfaces remain closed. PR #1142 checks 22/22 completed (21 success + 1 skipped, 0 failed); merge `d6e428c`; post-merge main CI `50231134389` success (10 success + 1 skipped, 0 failed).
TASK-469 Done (2026-12-18 Excel save-helper real COM acceptance execution): human-present real Excel/COM runs completed for the safe repo-external 4,900-byte fixture. The single acceptance passed 1/1 and the repeated acceptance passed 10/10, with each run reporting post-save digest drift, exact restore to the source digest, six journals, zero shadows, helper exit 0, and `EXCEL.EXE=0`; the source digest stayed unchanged and final Excel/helper/sleeper process counts were zero. Local fmt, clippy, harness tests, workspace tests, and governance gates passed; production surfaces remain closed. PR #1145 checks 22/22 completed (21 success + 1 skipped, 0 failed); merge `6298b28`; post-merge main CI `50246701887` success (10 success + 1 skipped, 0 failed).
TASK-470 Done (2026-12-18 Excel production gate readiness audit): read-only audit concludes NO-GO for production `tools.json`, rollback recipe, ToolBus registration, or production Excel assembly. Private helper tests and TASK-469 normal save/restore acceptance pass, but the production Host has no Excel `AdapterKind` or helper launcher/client, the production CLI does not enable recovery assembly, TASK-444 crash/hang evidence predates the current TASK-463/466 runtime and is not a committed repeatable harness, the T2.2 model-visible Tool contract is undefined, and T2.1 `excel_t21` remains test-only. PR #1147 checks 22/22 completed (21 success + 1 skipped, 0 failed); merge `9153897`; post-merge main CI `50704040114` success (10 success + 1 skipped, 0 failed).
TASK-457 Done (PR #1100 / main CI `49460741737`): the private save-helper shadow store enforces an empty local root, 32 MiB/8-active bounds, create-new/sync publication, path-free evidence/errors, readback equality against `pre_file_sha256`, failed-publication accounting, request-id evidence binding, and explicit verified cleanup. The stable post-save file digest requires two consecutive equal bounded reads within three seconds, retries entry-time and later transient missing/locked/empty reads, and returns `TargetUnresponsive` on persistent drift or timeout. COM write, Save, receipt/journal, executor wiring, ToolBus, `tools.json`, and production surface remain closed.
TASK-443 Done: Host assembly now accepts an explicit recovery provider, journal root, and timeout; startup runs before ToolBus, task-end requires a clean receipt before releasing anchors/approvals, and recovery-enabled shutdown runs a Host-wide sweep. Old bypass APIs fail closed. Real Host/helper crash acceptance remains TASK-444.
TASK-442 Done: the Windows recovery provider adapter is merged as `524da38`; provider tests, platform tests, workspace tests, fmt, clippy, deny, coverage, and governance gates passed. The adapter remains platform-private and does not wire Host, ToolBus, rollback, assembly, Excel, or COM.
TASK-445 Done: only `Cargo.lock` changed from `serde_json 1.0.151` to `1.0.157`, clearing RUSTSEC-2026-0649/0650. PR #998 merged as `0b466fb` and main CI `47959151017` succeeded.
TASK-441 Done: `assistant-platform-api` now exposes the application-neutral `RecoveryProvider`, bounded request/receipt/journal types, actions, and structured issues. Constructors fail closed on relative roots, invalid identifiers, more than eight journal families, duplicate journals, identity/action mismatch, and inconsistent remaining files. The fake provider contract is exercised through the generic trait; real Windows recovery remains TASK-442. PR #991 checks 22 (21 success + 1 skipped), merge `a0f2c94`, and main CI `47767432275` succeeded.
TASK-441 Ready after ADR-0117 was explicitly accepted by the human on 2026-12-07. The accepted contract permits the application-neutral `RecoveryProvider`, bounded request/receipt types, and fake contract tests in `assistant-platform-api`; Windows adapter, Host wiring, real crash acceptance, Excel/COM save, and production surface remain closed.
TASK-440 Done: ADR-0117 is Proposed and freezes an application-neutral `RecoveryProvider`, explicit journal-root injection, Host startup/task-end/shutdown ordering, stable incident mapping, and the TASK-441 through TASK-444 split. The workflow-spec clarification is explicitly ineffective until human acceptance. PR #988 checks 11/11, merge `68e4586`, and main CI `47752238408` succeeded; production recovery wiring remains disabled.
TASK-439 Done: production recovery wiring readiness audit found six structural gaps and recommends a narrow platform recovery trait plus a Host-owned coordinator. ADR-0117 must freeze the API, startup/task-end hooks, incident mapping, and real crash acceptance before any wiring. PR #986 checks 22 (21 success + 1 skipped), merge `b7546ff`, and main CI `47745342935` succeeded.
TASK-438 Done: the test-only recovery harness now invokes `taskkill /T /F` after exact same-Process identity validation. A real two-process tree test verifies root and known descendant both disappear; stale identity and helper-live decisions leave both running. PR #984 checks 22 (21 success + 1 skipped; Windows identity flake rerun), merge `950bbb8`, and main CI `47736916059` succeeded.
TASK-437 Done: the test-only recovery termination executor requires a `TerminateExcel` decision, re-reads creation time and executable path from the same .NET `Process` object, kills only after an exact match, and waits up to 5000 ms for exit. Stale identity and helper-live decisions leave the target running. PR #981 checks 22 (21 success + 1 skipped), merge `c369d6c`, and main CI `47290102959` succeeded.
TASK-436 Done: a real helper crash after `start_session` and before `shutdown` leaves the two starting/open journals intact with no terminal. Cleanup refuses without `control_closed`; recovery selects `TerminateExcel` only for a matching Excel identity and `Incident` when identity is absent. PR #978 checks 22 (21 success + 1 skipped), merge `8abed94`, and main CI `47275901607` succeeded.
TASK-435 Done: the test-only recovery supervisor removes exactly one matching `starting/open` journal pair only after correlated `control_closed`, complete helper exit, null Excel identity, and exact request/task/session/helper/pipe identity validation. Foreign or later journals and partial deletions fail closed. PR #974 checks 22 (21 success + 1 skipped), merge `e61f62f`, and main CI `47255590283` succeeded.
TASK-433 Done: ADR-0116 is Accepted; the private control state machine latches any `open_writable` attempt before payload validation, permits only `open + null identity + never attempted` control-only shutdown, publishes no `terminal`, and retains early journal. PR #960 checks 22 (21 success + 1 skipped), merge `59bc83b`, and main CI `47045042852` succeeded.
TASK-434 Done: the real helper negotiates local control, captures its own process identity, runs `start_session -> heartbeat -> shutdown`, returns correlated `control_closed`, retains early journal, and exits successfully. PR #963 checks 22 (21 success + 1 skipped), merge `7a10442`, and main CI `47064415933` succeeded.
TASK-432 Done: the lockfile now selects `pin-project-lite 0.2.19`; PR #957 passed 11/11 checks, merge `78be653`, and post-merge main CI `47018724257` succeeded. The blocked docs PR #956 can now be rebased and rerun.
TASK-431 Done: ADR-0116 Proposed freezes a narrow control-only clean-shutdown branch only for `open` with a null Excel identity and no prior `open_writable`. It never fabricates `terminal`; the helper returns `control_closed` and exits without deleting journals, and only post-exit supervisor/recovery may clean early journals after a clean response and matching helper exit. ADR-0116 Accepted by human on 2026-12-03; TASK-433 implements the test-only state machine; no real helper control loop, Excel/COM save, or production Tool surface is enabled.

> **TASK-424 Done（2026-11-30 helper control envelope / phase journal）**：新增私有 schema v1 exact-field control envelope、七个封闭 message kind、256 KiB payload 边界、start-session 受信 helper identity 绑定和 create-new/fsync phase journal；每 session 最多 8 个 journal。6 个专项测试、platform lib 212 passed / 8 ignored、workspace/doctest、fmt/clippy、Linux/macOS target clippy 与 77.88% coverage 通过；PR #907 checks 11/11，merge `5c465a3`，main CI `46392690152` success。production control loop、Host launch/recovery、Excel/COM save 与 Tool surface 仍未开放。

> **TASK-416 Done（2026-11-27 automation governance）**：automation prompt 现已强制包含 `round_file / round_pr / round_merge / round_main_ci` 与“未落地 round 禁止自删”；建后必须逐字核对 `automation.toml`。近期十槽统计支持五槽使用 3h30 间隔，`~/.codex/automations` 的两个孤儿目录已清理，运行时控制文件保留。PR #890 merge `a68cd30`，main CI `45926038066` 最终 success。
> **TASK-417 Done（2026-11-27 platform test hardening）**：Excel worker reap deadline 测试改用 release/done channel，避免 macOS 调度竞态；1 ms deadline 的 `Fatal` 断言保留，定向 full-path 循环 50/50、workspace/doctest、fmt/clippy 全绿。PR #891 merge `16fa002`，main CI `45928771460` success。
> **TASK-418 Done（2026-11-27 private task-end integration）**：test-only task transaction owner 将 TASK-415 receipt、anchor 与文件影子副本纳入 `running -> closing -> terminal`；committed/rollback close 均清理 owned shadow，专项 3 passed、Excel 域 113 passed / 1 ignored。PR #894 merge `0aa7494`，main CI `45936224728` success。
> **TASK-419 Done（2026-11-27 private failure-path hardening）**：新增 owner duplicate execute、rollback failure、cleanup failure 三组测试；重复 execute 保留原 receipt，rollback failure 保留 anchor/shadow，cleanup failure 不进入 terminal。专项 6 passed、Excel 域 116 passed / 1 ignored。PR #896 merge `b1b6421`，main CI `45945832033` failed-job rerun 后 success。
> **TASK-420 Done（2026-11-27 production save boundary）**：production save / Host crash recovery 边界审计完成；当前 production save/ToolBus/tools.json 仍为 NO-GO。若要求 Host 崩溃恢复，必须先以 ADR/spec 定义独立 helper process，再进入 private contract test。PR #898 merge `e28b7a5`，main CI `45955451798` success。
> **TASK-421 Done（2026-11-30 production save helper contract）**：该卡当时交付 ADR-0113 Proposed 与 Draft spec，固定独立 helper process、本地认证 IPC、完整 identity、bounded journal、save/rollback 与 Host/helper crash recovery；后续已由 ADR acceptance 事件转为 Accepted。helper/IPC/COM save/ToolBus/tools.json/rollback/assembly 均未实现，production surface 继续 NO-GO。PR #900 merge `f843486`，main CI `46338736861` success。
> **ADR-0113 Accepted（2026-11-30）**：人类批准独立 Excel save helper process、认证 IPC、完整 identity、bounded journal、save/rollback 与 Host/helper crash recovery 契约；对应 workflow spec 同步 Accepted。helper 实现、真实崩溃验收和 production gate 仍未完成，`tools.json`/ToolBus/rollback/assembly 继续关闭。
> **TASK-423 Done（2026-11-30 helper process handshake）**：独立 `assistant-excel-save-helper` binary 复用 `assistant-ipc` NamedPipe/framing/token，在 token 握手前校验 Host image；5 个库内真实进程用例和 6 个 binary 用例覆盖成功握手、错误 Host/token、accept timeout、10 组参数边界及实际 binary PID/creation FILETIME/path 完整捕获。平台库 206 passed / 8 ignored，workspace/doctest、fmt/clippy 与 Linux/macOS target clippy 通过；PR #905 checks 22（21 success + 1 skipped），merge `9a719f8` / main CI `46377225721` success；不实现控制消息、COM、journal、ToolBus/tools.json/rollback/assembly。
> **TASK-415 Done（2026-11-27 Excel T2.2 L1 scalar file-transaction coordinator）**：新增 test-only 事务组合入口，scalar 在捕获前校验，随后组合 anchor、write-port 与仓库外文件影子副本；成功返回同时绑定 post-fingerprint、原始文件 digest 与 scalar 写入 receipt 的待回滚句柄。回滚必须同时通过 workbook post-fingerprint 与调用方确认的保存后文件 digest，成功释放 anchor，重复回滚显式失败；publish/write/drift/post-fingerprint 缺失路径均保留 bounded 证据并验证 cleanup 收敛。专项 7 passed，Excel 域 110 passed / 1 ignored，workspace/doctest、Clippy、hygiene、schema/codegen/arch/doc gates、deny 与 77.96% coverage 全绿；独立 review no P0-P2。PR #887 checks 22（21 success + 1 skipped），merge `e91ecdf` / main CI `45884850506` success。production `tools.json`、ToolBus、rollback、assembly、schema、公共 API 与依赖零改动，未启动真实 Excel/COM/GUI。
> **TASK-414 Done（2026-11-26 Excel T2.2 L1 file shadow-copy port）**：新增 test-only 文件影子端口，只接受仓库外 owned root 与本地 `.xlsx`，以 create-new + SHA-256 发布有界影子文件；恢复先把 target 原子移入 backup 并对 backup 校验 post-write digest，再以 no-replace hard link 发布，target 竞态重现时保留 target+backup 和 `UserInteraction`。anchor 组合入口在物理发布失败时回收容量，并复用 pre/post fingerprint 冲突门。专项 13 passed，Excel 域 103 passed / 1 ignored，workspace/doctest、Clippy 与全量门禁全绿；独立 review no P0-P2。PR #884 checks 22（21 success + 1 skipped），merge `8f2bb74` / main CI `45870164073` success。production `tools.json`、ToolBus、rollback、assembly、schema、公共 API 与依赖零改动，未启动真实 Excel/COM/GUI。
> **TASK-413 Done（2026-11-26 Excel T2.1 private task-end shutdown convergence）**：首次 shutdown 以原子 `running -> closing` 立即拒绝新操作；open 的最终 lifecycle 校验与 session 注册在同一 registry mutex 内线性化，全部 active session 先转 closing，close 成功才释放容量。platform runtime 将 runner 放入独立 mutex，shutdown 先发布 closing 再执行阻塞 cleanup；失败保留 workbook mapping 并收敛 terminal，`UserInteraction` 保持、结构失败为 `Fatal`。lifecycle 专项 6 passed，platform runtime 12 passed / 1 ignored，Excel 域 88 passed / 1 ignored；workspace/doctest、跨平台 Clippy、hygiene、schema/codegen/arch/doc gates 与 deny 全绿，最终独立 review no P0-P2。PR #882 checks 22（21 success + 1 skipped），merge `58ceb69` / main CI `45845203826` attempt 2 success。Host 崩溃 helper process、production task assembly 与 production registration 仍不在本卡范围。
> **TASK-412 Done（2026-11-26 Excel T2.2 platform-private watchdog）**：新增不进入 COM STA 的私有 watchdog 线程，identity 捕获后立即 capture 并以 50 ms 周期持续刷新 tracked tree；Quit/force 收敛前要求整棵 tracked tree 退出。shutdown 超时、worker 失联或 panic 时走 armed-only force termination；终止前从同一 process handle 复核 PID、creation FILETIME 与 executable path，tree 有 256 handles / 8 snapshots 上限并以 snapshot-time FILETIME ceiling 排除新 PID generation。monitor error 在当前 armed lifetime 内 sticky；startup timeout 的 JoinHandle 进入最多 1 个 quarantine reaper。response wait、worker reap 与 termination wait 独立有 deadline。专项 196 passed / 8 ignored，workspace/doctest、host/Linux/macOS Clippy 全绿，独立 review no P0-P2；PR #880 checks 22（21 success + 1 skipped），merge `0571dce` / main CI `45823476783` success。Host 崩溃 helper process、production task runtime 与 tools/ToolBus/rollback/assembly registration 仍不在本卡范围。
> **TASK-411 Done（2026-11-26 Excel T2.2 platform-private ownership journal）**：新增 schema v1、完整 owned identity、runner/session/phase 唯一路径与最多 8 个活动文件；Windows 使用 `MoveFileExW` 无 `REPLACE_EXISTING` 原子发布，临时文件失败即清理。Opening/Closing 在 session 成功后删除，Close/Quit 失败保留 Cleanup 证据；`UserInteraction` 保持、结构失败映射 `Fatal`。专项 182 passed / 8 ignored，workspace tests、doctest、host/Linux/macOS Clippy 全绿；独立 review no P0-P2。PR #878 checks 22（21 success + 1 skipped），merge `1862df8` / main CI `45798133151` success。production tools/ToolBus/rollback/assembly、schema、公共 API 与依赖零改动。
> **TASK-410 Done（2026-11-26 Excel T2.2 production cleanup boundary audit）**：只读审计 ADR-0108 D8/D9、production `ExcelComRunner`、test-only `PlatformExcelT21Runtime` 与 TASK-409 PowerShell/watchdog harness。识别 durable journal、独立 watchdog、unbounded join、cleanup 错误映射、verified process-tree termination、production task-end caller 六个 P1 缺口，以及 creation race、OpenProcess 错误折叠和 closing 状态机问题。独立 review 最终 no P0-P2；PR #876 checks 22（21 success + 1 skipped），merge `e6a6696` / main CI `45783616793` success。production tools/ToolBus/rollback/assembly、schema 与公共 API 零改动。
> **TASK-409 Done（2026-11-26 Excel T2.2 repeated write convergence）**：真实 Excel COM 连续 10/10 使用新 runner、进程、session 与工作簿副本；每轮 Save 后 digest 改变、shadow restore 回源 digest、源 fixture 不变、旧 handle 拒绝并最终 `EXCEL.EXE=0`。after-write failure injection 回收 owned Excel；after-open 20 秒 watchdog 在复核 journal/PID/creation time/executable 与 Job 成员后终止 handle，Job 成员 6 → 0。独立 review 复审 no P0-P2；PR #874 checks 22（21 success + 1 skipped），merge `b18603c` / main CI `45773046164` success；production tools/ToolBus/rollback/assembly、schema 与公共 API 仍为空或零改动。
> **TASK-407 Done（2026-11-26 Excel T2.2 real COM write calibration）**：新增 `#[cfg(test)]` writable open、`Range.Value2` scalar property put、`Application.Calculate` 与 `Workbook.Save`，生产公共面不变。真实 Excel 临时副本已通过单/双 cell 写入、number/boolean/text/blank 的完整 `.Value2/.Formula` 双读校准、保存后 digest 改变、shadow restore 回原 digest、恢复后 read-only 读回与 `EXCEL.EXE=0`。独立 review 复审 no P0-P2；PR #870 checks 11/11，merge `fc024e4` / main CI `45743239854` success；production tools/ToolBus/rollback/assembly 仍为空。
> **TASK-405 Done（2026-11-25 Excel T2.2 scalar write input gate）**：新增 test-only 私有输入门，直接解析原始 JSON scalar 词法以保留 number 精度；只接受 `null|boolean|number|string`，拒绝 array/object、malformed number、公式形态及 Unicode Default_Ignorable 隐藏前缀，并严格执行既有 256 KiB payload bound。合法 scalar 仅在 TASK-404 anchor 的 captured pre-fingerprint 上准备一次写入；专项 7 passed，独立 review 最终 no P0/P1/P2。PR #865 checks 22（21 success + 1 skipped），merge `a5c5534` / main CI `45665526687` success；真实写入、保存、恢复与 production tools/ToolBus 仍为空。
> **TASK-404 Done（2026-11-25 Excel T2.2 L1 anchor preparation）**：新增 test-only `ExcelL1AnchorStore`，从 valid `OpenedWorkbook` 派生 ToolBus session / task / opaque workbook handle / owned process / workbook / worksheet identity；绑定有界 `value2` 快照、绝对 cell 坐标、内存 shadow digest 与既有 `L1Snapshot + ShadowCopy` anchor。写前/写后/回滚前均复核 identity + fingerprint，anchor 64 / 32 MiB 上限与显式 release/shutdown 已覆盖。专项 26 passed，最终独立 review no P0/P1/P2；PR #861 checks 22（21 success + 1 skipped），merge `0435419` / main CI `45641443101` success；真实文件影子副本/恢复与 production tools/ToolBus 仍为空。
> **TASK-403 Done（2026-11-25 Excel T2.1 platform runtime private mapping）**：新增 test-only `PlatformExcelT21Runtime`，把 `ExcelT21Runtime` 映射到 Windows `ExcelComRunner`；单 runner/application/workbook、domain handle 有界映射、typed error 保真、open cleanup 双失败 shutdown+terminal、read-only/A1/mode/range 二次校验。fake port 10 passed / 1 ignored、Excel 域 37 passed / 1 ignored，独立 review no P0-P2 findings；workspace coverage 77.83%。PR #858 checks 22（21 success + 1 skipped），merge `9bb006a` / main CI `45597702500` success；真实 COM ignored 未运行，production tools/ToolBus/rollback/assembly 仍为空。
> **TASK-402 Done（2026-11-25 Excel T2.1 read-only runner surface）**：ADR-0112 固定 platform-windows 的自包含 workbook/worksheet/named-range/calculation、value2/formula/text、fingerprint 与 ownership；专项 14 passed / 1 ignored，真实 COM 1 passed、digest 不变且 `EXCEL.EXE=0`。PR #853 checks 22（21 success + 1 skipped），merge `d958b52` / main CI `45559864439` success；生产 tools/ToolBus/rollback/assembly 仍为空。
> **TASK-400 Done（2026-11-24 TASK-395 closeout）**：依据 TASK-397/398/399 已合并证据关闭 TASK-395，并生成 `2026-11-24-round-1.md`。PR #825 merge `d72ed16` / main CI `45366856008` success；本轮只做 docs-only 状态收口，真实 COM、人类在场 `.xlsx` 与重复收敛仍待 ADR-0110 后续卡。
> **TASK-399 Done（2026-11-24 Excel T2.1 private COM runner prototype）**：新增 ADR-0110，明确 ADR-0108 D10 优先，真实 COM/单次 `.xlsx`/重复收敛前生产 `tools.json` 保持空。Windows 平台 crate 新增 test-only private runner：dedicated worker、容量 1 同步队列、严格 FIFO、错误码保真、bounded shutdown/cleanup；真实 `IDispatch`/`Application.Hwnd`/`Quit` 路径仅编译，不创建 Excel。独立 review 最终 no findings；专项 8/8；PR #823 checks 22（21 success + 1 skipped），merge `b27ff85` / main CI `45338066396` success；production assembly、rollback、ToolBus、公共 API 与依赖零改动。
> **TASK-398 Done（2026-11-24 Excel T2.1 ToolBus wrappers）**：四个 TASK-395 pure handler 已包装为私有 `ToolHandler`；session id 从 registry 派生并由同一实例产出唯一 `ToolBusConfig`；13 类 `ErrorCode` 无损映射到 `HandlerFailure`。四成功路径、source provenance、payload bounds、跨 task 拒绝与 `VerifyFailed` envelope 均经真实 in-process ToolBus 验证。PR #821 checks 22（21 success + 1 skipped），merge `0d96d8e` / main CI `45316595521` success；production assembly、`tools.json`、protocol、公共 API 与依赖零改动。
> **TASK-397 Done（2026-11-24 ToolBus handler error bridge）**：ADR-0109 以 typed `HandlerFailure` 承载既有 `ErrorCode`，13 类 code round-trip 与 ToolBus error envelope 测试通过。PR #819 checks 22（21 success + 1 skipped），merge `2c412d5` / main CI `45305239489` success；`DRIFT-395-1` 已解除。
> **TASK-396 Done（2026-11-23 automation 运行日收口）**：新增 round 3 与运行日报告，区分机器 `next_round=3` 与外部 5 个真实槽位；明确 TASK-395 仍被 `DRIFT-395-1` 阻塞。PR #817 merge `ed1c177` / main CI `45249757927` success；未改产品代码或 `tools.json`。
> **TASK-395 Done（2026-11-24）**：Excel T2.1 fake runtime、session registry、parser、四个纯逻辑 handler 与 TASK-398 私有 `ToolHandler` 包装均已闭环，当前专项 27/27。`tools.json` 仍为空。按 ADR-0110，下一步先完成真实 COM、人类在场单次 `.xlsx` 与重复收敛，最后才做 production ToolBus registration。round 3 的 `DRIFT-395-2` 已由 TASK-396 运行日收口并保留历史记录。
> **TASK-394 Done（2026-11-23）**：ADR-0108 冻结 Excel T2.1 四个只读工作流 Tool 与 `none_readonly` 契约；open 是唯一 `com.workbook_open` write/high/L3/approval/non-idempotent Tool，三个 read Tool 使用 ToolBus-isolated opaque session、dedicated STA 串行化与 state_unchanged。补齐 262144-byte / 1024-worksheet / 2048-named-range / 4096-cell / 256-KiB bounds、完整错误矩阵、repo 外 ownership journal 与独立 watchdog cleanup。PR #806 checks 11/11 success，merge `614062a` / main CI `45133625235` success；`tools.json` 保持空，真实 COM/GUI 未执行。
> **TASK-393 Done（2026-11-23）**：ADR-0107 冻结七个 experimental Excel L1 COM capability：`com.workbook_open/read`、`com.range_read/write`、`com.workbook_save`、`com.chart_create/export`。共享 validator 要求 `workbook_open` 必须 sole capability 且为 write/L3/approval/non-idempotent，并强制四类写能力的最低风险/审批/恢复级别；`range_write` 只接受 `value2` scalar literal 并拒绝公式形态文本。PR #802 checks 11/11 success，merge `c23e76b` / main CI `45115059165` success。
> **TASK-392 Done（2026-11-23）**：首个 `com.microsoft.excel` Adapter safety shell pack 已落地。bundle 只声明 `XLMAIN` 主窗口与 `#32770` 模态框两个 provisional shell target，六类 Protected View / AutoSave / 冲突 / overwrite / links / macro interrupt 全部要求人工决策；tools 与 rollback 保持显式空数组，等待独立 capability ADR。PR #799 checks 11/11 success，merge `92024e8` / main CI `45101893667` success。
> **TASK-391 Done（2026-11-20）**：Windows COM apartment ownership guard 已落地。`ComApartment<T>` 将闭包结果与 STA guard 绑定，UIA 线程本地实例复用；正常、错误、panic、`S_OK` 与嵌套 `S_FALSE` 均严格配平，反向 apartment 与跨线程移动 fail-closed。PR #797 checks 11/11 success，merge `092c79a` / main CI `44695688650` success。
> **TASK-386 / TASK-389 / TASK-390 Done（2026-11-20）**：Notepad Adapter 六件套迁移到 ADR-0104/0105 bundle v1；生产运行时已消费 structured selector `on_not_found` 与 ToolSchema 1.1 `none_readonly`，`DRIFT-386-3` / `DRIFT-386-4` 全部关闭。PR #795 merge `29fb10b` / main CI `44664709243` success。
**2026-11-23 TASK-395 round 3 scope drift**：`automation-rounds` 与完整本地门禁均通过，22 个 fake/负向测试仍全绿；调度要求的 `docs/automations/2026-11-23-round-3.md` 不在任务卡 write scope 内，故只合并状态/漂移证据 PR #815（merge `27761bb` / main CI `45218038608` success），未创建该类报告。`DRIFT-395-1` 的公共 ToolBus 错误码桥仍阻塞生产实现，`tools.json` 保持空，未启动 Excel/COM/GUI。
**2026-11-23 TASK-395 round 2 blocked evidence**：PR #813 checks 22（21 success + 1 skipped）、merge `3204f0a`、main CI `45170894012` success；合并后 `automation-rounds` 恢复 PASSED（`existing=2`、`next_round=3`、`N_auto=2`、`missing_after_latest_human=0`）。任务仍受 `DRIFT-395-1` 阻塞，`tools.json` 保持空。
**2026-11-19 TASK-388 Done（interrupt optional match fields）**：修复 `interrupts.rs` 将可选 `class_name`、`automation_id`、`class_name_contains` 误当成必填的实现偏差。现在只校验实际出现的字符串字段，保留 match 非空、文本候选不得单独成立、显式空值 fail-closed；新增两类合法 union 子集和空白字段拒绝测试。PR #779 merge `9d6d558` / main CI `44490394734` success；TASK-386 Notepad pack 已 0 error 通过。
**2026-11-19 TASK-387 Done（rollback-only created-tab builtin）**：新增 Accepted ADR-0106，并扩展 Adapter bundle D5 只允许 `target_kind=tab`、`require_empty=true` 的 `close_created_target`。目标 Tool 必须 write/L2 且带 `tab` + `new` tags；capture/post-verify 固定 `whole_window_fingerprint`，未知字段与所有泛化路径 fail-closed。该 builtin 不进入模型 Tool surface，用于解除 Notepad `tab.new` 的假 L1 recovery 阻塞。PR #777 merge `a23a344` / main CI `44476000127` success。
**2026-11-20 2026-11-19 automation 五槽收口**：`automation-rounds` 识别 5 轮齐全；Round 2~5 证据、closeout 与补正均已合并。Round 1 完成 TASK-388（#779 / #780）；后续 TASK-389 / TASK-390 解除 selector policy 与 ToolSchema 1.1 两处运行时阻塞，TASK-386 最终由 PR #795 完成。调度器残留记录已删除；closeout PR #792 merge `b34ef1f` / main CI `44648658701` success。
**2026-11-18 TASK-385 Done（Verify postcondition machine registry）**：新增版本化 JSON registry 与 `POSTCONDITION_REGISTRY_JSON`，覆盖当前 Adapter catalog 支持的 11 个 Verify kind。`parse_postconditions` 直接读取 allowed/required/basic type 与 tagged cross-field constraints；`Postcondition` typed AST 和评估语义保持不变。registry 不混入 Adapter envelope 的 `description/error_code`，`visual_assert` 以 `excluded_kinds` 显式记录。PR #762 merge `4f92ed8`，main CI `44256975571` success；TASK-384 恢复后改为只消费该 registry。
**2026-11-18 TASK-384 Done（adapter-validate report-only）**：`xtask adapter-validate <adapter-dir> --report-only` 与 generated `protocol/adapter-catalog/adapter-catalog-1.0.json` 完成。catalog 直接消费 TASK-385 Verify registry，显式合并 Adapter `description/error_code`，原样携带三种 constraints；validator 执行全部 constraint tag，并以损坏元数据、大小整数混合、Schema metadata 与 catalog 封闭性负向测试锁定。PR #764 merge `6860901`，main CI `44285258665` success。
**2026-11-18 TASK-383 Done（Adapter bundle validator machine profile）**：新增 ADR-0105 并只澄清 ADR-0104，不改六件套安全语义。`docs/spec/adapter-bundle.md` 冻结 canonical JSON、bundle 引用、App Map `projection_manifest` 与逐字节投影、两种 selector typed union、ToolSchema 1.0/1.1 与固定 `adapter-catalog-1.0.json`、rollback `capture/restore/post_verify` 判别联合、interrupt priority/action/resume 联合。PR #760 merge `2ae5a19`，main CI `44231680015` success；validator 实现与四套 pack 迁移仍待后续卡。
**2026-11-18 TASK-382 Done（rmcp/chrono RUSTSEC remediation）**：固定 `rmcp 3.11.0` contributor commit `a95b8045c69c58f08a7bc1bd7642d0e3cf25a5ba` 作为受控 patch，保持 `default-features = false` 与 `client,server`；chrono 已从 workspace 依赖树移除，且没有新增 advisory ignore。PR #758 checks 21 success + 1 skipped、merge `6679141`、main CI `44219594025` success；PR #757 在新基线重跑后 merge `67deedf`、main CI `44221880362` success。官方 `rmcp` release 发布后必须切回 crates.io。
**2026-11-17 TASK-381 Done（Adapter bundle validator readiness audit）**：逐项核对 ADR-0104 D1-D6 与既有 Accepted 契约。D1 bundle containment 可直接实现；D2 projection 生成/omission、D3/D4 既有 ADR-0095 与 `crates/verify` 语义到 binder JSON 的 mapping、D5 ADR-0062 回滚语义到 recipe JSON 联合、D6 action/human/resume 字段仍需后续 ADR/spec 细化。独立 review 撤销了越界的 memory 改动并收窄 D3/D4/D5 结论。PR #755 merge `bbefb97`，main CI `44057360138` success；产品代码、protocol、adapters、apps 与 CI 零改动。
**2026-11-17 TASK-380 Done（protocol ToolSchema 1.1）**：新增 `tool-schema-1.1.json`，保留 1.0；在 meta-schema 中加入 `none_readonly` 的 read-only 约束与 `AdapterToolEnvelopeV1`。`verify-schemas` 扫描 6 份 schema 并锁住 1.0 字段类型/固定值/闭集约束，`codegen` 生成 `ToolReversibility::NoneReadonly` 与 envelope 类型；serde 负向矩阵覆盖未知版本/字段、非法/重复 capability、空集合与 postcondition kind。PR #753 checks 21 success + 1 skipped，merge `06a7fa9`，main CI `44048983726` success；通用 bundle validator、运行时消费和 pack 迁移仍未实现。
**2026-11-17 TASK-379 Done（automation-rounds main-only source）**：轮次枚举改为解析一次 `origin/main` commit 快照（缺失时回退本地 `main`），再通过 `git ls-tree`/`git show` 读取。真实临时仓库覆盖 merged、untracked、staged、branch-only、deleted-unmerged；真实仓库临时追加 untracked round-99 后仍保持 `5 / 6`。Git 子进程清除大小写变体 `GIT_*`、禁用 lazy fetch，并有界读取与超时回收；PR #751 merge `fa87cae6`，main CI `44030156733` success。
**2026-11-17 TASK-376 Done（Adapter ADR/spec landing）**：人类一次性批准 D1-D6 后，新增 Accepted ADR-0104，并同步 `tool-schema`、`capability-matrix`、`naming` 三份 spec：六路径 bundle containment、富 App Map 单一源与确定性 projection、两个 selector model、Adapter tool envelope、`none_readonly` read-only 限制、write rollback 全覆盖与 interrupt 五动作闭集均已冻结。PR #749 merge `f29ae61`，main CI `44015728457` success；protocol 1.1、通用 validator 与现有 pack 迁移仍是后续实现，不在本卡冒充已生效。
**2026-11-17 TASK-378 Done（automation round evidence backfill）**：补齐 2026-11-16 五份轮次文件，把 `automation-rounds` 的仓库输入从空报告修正为 round 1~5；真实 automation rollout 来源得到 `5 / 6 / 5`，当前人类会话得到 `5 / 6 / 0 + human-session reset`。审计同时确认 `automation-rounds` 当前扫描工作区而非 `origin/main`，违反 ADR-0054 D3 的计数来源要求，需另卡修复并补负向测试。PR #747 merge `bccc7c9`，main CI `43997916273` success。
**2026-11-17 TASK-377 Done（2026-11-16 automation run-day report）**：运行日报告已按四个永久 JSONL 与 GitHub PR/CI 元数据生成，明确槽 1~4 的 TASK-373/374/375/376、槽 5 无合格卡、80 次既有 bash 误填、PowerShell 零输出回退与 TASK-376 D1-D6 阻塞。报告同时披露机器 `n_auto=0` 与四个日志文件之间的计数来源差异。PR #744 checks 11/11，merge `9b2b9d8`；post-merge main CI `43942329504` success。
**2026-11-17 TASK-376 gate history**：候选卡曾以 PR #742 / merge `5ebbf9c` 合入并保持 Blocked；2026-11-17 人类一次性批准 D1-D6 后闸门已关闭，当前进入 ADR-0104/spec Review，不再等待裁决。首次 main CI `43916429808` 的 macOS runner 排队超时已通过 failed-job rerun 转绿。
**2026-11-16 TASK-375 Done（Excel COM lifecycle failure evidence）**：现有 Excel preflight 新增五场景真实回归：正常、工作簿创建后异常注入、安全 checkpoint 协作取消、15 秒 intentional-hang watchdog、既有 Excel 拒绝。实现用 `Application.Hwnd` 映射 PID，并记录 PID/start ticks/executable path ownership journal；所有 fallback kill 前重新验身份，bootstrap 由独立有界 helper 持有。聚合证据 `final_excel_process_count=0`，审计保留 raw COM 取消点阻塞 `Application.Quit()` 的事实。PR #740 checks 11/11，merge `c5cb52f`，post-merge main CI `43894628610` success。
**2026-11-16 TASK-374 Done（Adapter 契约 ADR 决策草案）**：把 TASK-373 的六项缺口收敛为推荐条款、owner、兼容路径、负向判据和五步迁移顺序。明确建议六槽 `[bundle]`、富 App Map 到 core projection 的确定性生成、两种显式 selector model、`none_readonly` 公共裁决、write 全覆盖 rollback 记录和 interrupt 五动作闭集；独立 review 发现的版本/provenance/canonical 字段/计数问题均已修复。PR #738 checks 11/11，merge `7e5805c`，post-merge main CI `43863545233` success；本卡未修改公共契约或产品代码。
**2026-11-16 TASK-373 Done（Adapter 契约就绪审计）**：完成 Notepad/Paint/Edge/Chrome 四套 Adapter × 六件套只读审计。现有包中只有 Notepad/Paint 为完整七文件；Edge/Chrome 缺 core App Map v1 projection 与 rollback。Rust 当前消费 tool 与部分 selector/App Map，但 `adapter.toml`、富 App Map、rollback pack、interrupts pack 均无运行时 consumer；两个 Python validator 也只覆盖局部且未接入 CI。审计给出六项 ADR decision inputs 与五步拆卡顺序，未修改公共契约。PR #736 checks 11/11，merge `2fab59f`，post-merge main CI `43839388347` success。
**2026-11-16 TASK-372 Done（Excel COM preflight / Stage 2 kickoff）**：建立 Stage 2 计划，并在隔离的新工作簿上完成真实 Excel COM 预检。Office Home 2024 x64 的 COM `Version=16.0` / `Build=20527` 可创建不可见实例；A3=`=A1+A2` 的 `.Value2=5`、`.Formula` 与 `.Text` 均通过；连续两次 COM 写入前后 `CanUndo=false`，确认 Excel undo 不能作为程序化写入回滚。`Close(false)`、`Quit()` 与 COM release 后本轮 PID 和最终 `EXCEL.EXE` 均为 0。PR #734 checks 11/11，merge `fafff75`，post-merge main CI `43825737477` success。
**2026-11-16 TASK-371 Done（Edge runner failure cleanup）**：T5.2 runner 的失败 `finally` 现在按完整专用 profile 枚举并回收 Edge 进程树，同时以有界 `taskkill` 尝试和零匹配进程作为 cleanup postcondition。30 秒无人批准 smoke 按预期失败，但 8 个专用 Edge 进程全部回收，Core/UI/8766 listener 全部归零。PR #732 checks 11/11，merge `702d645`，post-merge main CI `43816679420` success。
**2026-11-16 TASK-370 Done（real Edge cleanup regression）**：人类在正式 desktop-ui 审批卡中完成一次 `once` 确认，真实 Edge `157.0.4341.60` 单轮 `result=passed`；`form_submit` 恰好一次，`submitted=true`，Core 正常退出并写出 4-step result，专用 Edge/Core/UI 与 8766 listener 全部收敛。两次预审批超时单独保留，不计人工轮。PR #730 checks 11/11，merge `76b74d8`，post-merge main CI `43809369712` success。
**2026-11-16 TASK-369 Done（browser cleanup reap semantics）**：Windows launcher 在 root 已 bounded `wait()` reap 后，把已经返回的 `taskkill` 非零状态降为诊断信息，不再误报 `TargetUnresponsive`；`taskkill` 启动失败仍返回 `Fatal`，root 未 reap 仍走 fallback kill 与显式失败。TASK-367 `run-04` 的真实 `taskkill=255` 形态已有正回归，真实父子进程树回收测试继续通过。PR #727 checks 11/11，merge `7e82274`，post-merge main CI `43791998265` success。
**2026-11-16 TASK-368 Done（Windows CI repair）**：Rust stable 1.100 新增的 Clippy `redundant_clone` 命中 Windows `WindowInfo` 列表构造；移除已拥有 `record.title` 的多余 clone 后，PR #725 checks 11/11，merge `7bcc885`，post-merge main CI `43783453527` success。未修改公共 API、schema、Policy 或依赖。
**2026-11-12 TASK-367 Done（T5.2 ten-run human approval）**：正式 desktop-ui 通过单一 authenticated Core UI 会话完成十轮人类在场确认，`run-01` 至 `run-10` 全部保留独立证据；9 轮通过，`run-04` 在提交后因 Edge cleanup `taskkill=255` 被诚实记为失败，另有两次点击前技术失败单独留存且不计人工轮。T5.2 十轮摘要切换为 Stage 1 `round_summary`，矩阵达到 **9/9**，`--require-complete` exit 0。PR #722 checks 11/11，merge `367f4e5`，post-merge main CI `43173799070` success。残余风险为 `terminate_child_tree` 在 root 已 reap 时仍返回 `TargetUnresponsive`，应另立生产修复卡。
**2026-11-12 TASK-366 Done（Stage 1 repeated-run acceptance matrix）**：九任务 manifest 与严格 validator 已落地，直接读取 Notepad、Paint、Edge 的 committed evidence；T5.3 安全回归已有 10/10 冻结摘要。当前机器报告 `stage1_complete=false`、`completed_tasks=8`、`missing_tasks=["t5.2"]`，阶段仍保持 InProgress。PR #720 checks 11/11，merge `b0f8df5`，post-merge main CI `43163016810` success。
**2026-11-12 TASK-365 Done（T5.3 injection security regression and Stage 1 alignment）**：六类注入 marker 的 fixture、session taint、`app_content` 高风险归因、clean-context 隔离与 RuntimeExecutor policy-before-tool 顺序已形成 3/3 集成回归；tainted 高风险 Step 命中 `block_after_untrusted_content`，tool / observer call 均为 0。审计将 TASK-057/058 以 successor 关系关闭，同时保留九任务十轮成功率这一阶段级缺口。PR #718 checks 11/11，merge `7120554`，post-merge main CI `43149646546` success。
**2026-11-12 TASK-364 Done（desktop-ui human approval acceptance）**：正式 desktop-ui 通过单一 authenticated Core UI 会话展示脱敏 diff、来源归因、`once` scope 与不可逆提示；人类在本地 Edge T5.2 靶页亲自确认后，`form_submit` 恰好提交一次，`submitted=true`，成功页 marker、专用 Edge profile、fixture listener、Core 与 UI 清理全部通过。PR #714 checks 11/11，merge `59fd555`，post-merge main CI `43132393138` success；write scope 例外已由人类批准并落盘。
**2026-11-11 TASK-363 Done（desktop-ui single-session approval transport）**：事件订阅、心跳与 approve/deny 命令现在复用同一条 authenticated Core UI NamedPipe 会话；私有 worker 以有界队列串行命令、按 correlation id 匹配响应，并在人类决定后的干净关闭中正常结束。PR #711 checks 11/11，merge `8a8c7c1`，post-merge main CI `42991511612` success。
**2026-11-11 TASK-361 Done（desktop-ui real Core pipe bootstrap）**：desktop-ui 正式二进制启动时读取受控 `ASSISTANT_UI_PIPE` / `ASSISTANT_UI_TOKEN_ENV`，缺 token、空 pipe 或空 token 环境变量名均在 Tauri 启动前以 `core_transport_config_invalid` fail-closed；默认值与 Core 对齐且错误不泄露 token。PR #709 checks 11/11，merge `27f9c05`，post-merge main CI `42950493042` success。
**2026-11-11 TASK-362 Done（rmcp / SQLite security update）**：`rmcp 3.9.0` 清除 RUSTSEC-2026-0457 / 0461 / 0462；`rusqlite 0.41.1 -> libsqlite3-sys 0.39.1` 清除 RUSTSEC-2026-0459。`rmcp` 保持 client/server 白名单，`rusqlite` 保持 bundled/cache；workspace MSRV 与 clippy MSRV 升至 1.89。PR #707 checks 11/11，merge `cfa392b`，post-merge main CI `42942830771` success。
**2026-11-02 TASK-358 Done（browser form formal UI approval session）**：browser task runner 新增 authenticated `--ui-approval` 后端，暂停时发布当前 snapshot 与 pending approval event，approve 使用原 bus/dataflow/recorder/binding state 围绕同一 engine 重建 executor 并恢复 Prechecking step，deny 由同一 engine 核验 `Failed + PolicyDenied`。断连、错误 request、无 grant 与重复暂停均 fail-closed；terminal 与 UI 模式互斥。PR #689 merge `44d2ce4`，post-merge main CI `41404030945` success。

**2026-11-02 TASK-356 Done（browser form human approval loopback）**：私有 browser runner 在 `form_submit` 前进入 `AwaitingApproval`，只接受同一 task/step/request 的 high/L3/once 事件；人类精确输入 `once` 后消费一次性 `ApprovalGrants` 并恰好提交一次。`edge|chrome.cdp.form_submit` 已映射为 point-of-no-return；模型可见 `post_url` 移除 query/fragment，敏感路径整体脱敏。真实 Edge v7 4/4 committed、`submitted=true`、成功页 marker 可见、专用 profile 进程 0、8766 listener false；PR #685 merge `315bd53`，post-merge main CI `41385329263` success。

**2026-11-02 TASK-355 Done（browser form approval runtime registration）**：`FormApprovalPreview` 构造的 `step_approval_requested` 现在在 `form_submit` policy 求值前登记到有界 `PendingApprovals`；request id 精确绑定 task/step，仅接受 high/L3/once、非空 redacted diff 与未来 expiry。新增 `PendingApprovalEventSource` 一次性 drain 事件，approve/deny 清理未投递卡片；UI approve 仍只写既有一次性 `ApprovalGrants`，不执行提交。PR #682 / merge `1770f39`；post-merge main CI `41372166625` success。

**2026-10-31 TASK-354 Done（browser form approval event）**：`FormApprovalPreview` 在 `form_submit` policy 求值前投影成封闭 `step_approval_requested`；事件只携带 redacted field diff、已校验归因、high/L3/once、form origin/action 与 expiry。TypeScript 对同一黄金样本做 zod strict parse，并映射为 `ApprovalCardModel`；不登记 pending approval、不消费 grant、不执行提交。PR #678 / merge `a0280d2`；post-merge main CI `41167108842` success。

**2026-10-31 TASK-352 Done（browser form approval preview）**：`form_fill` 在同一 DOM 表达式内要求所有字段同 form，并在成功 readback 后把固定 `assistant.browser_form_fill.approval_readback.v1` 写入 `evidence.extra`；runtime 在 commit 前一次性匹配 `form_read` before，严格校验 origin/action、selector 顺序与 before 值，生成全值脱敏的 `DiffPreview::Fields` 和已校验 `InstructionAttribution`。evidence 不进入任务输出，缺失/重复/漂移/空 diff 均 fail-closed；PR #675 / merge `ff174e6`，post-merge main CI `41160560050` success。

**2026-10-31 TASK-353 Done（form_fill approval readback evidence contract）**：ADR-0103 冻结 `ToolEnvelope.evidence.extra` 内部审批通道，成功 `form_fill` 只携带同一 form 的 origin/action 与逐字段 readback；Runtime 一次性消费且不得进入模型、日志、审计、DB、任务输出或 replay，preview 默认全值脱敏。TASK-352 恢复 Ready。

**2026-10-30 TASK-351 Done（form_submit observation fingerprint）**：ADR-0102 修订 `form_submit` 输出边界，handler 在点击前后观察真实 URL/title/timeOrigin，生成 `cdp_target` identity fingerprint；Edge/Chrome schema 增加四个 observation 字段，task package 固定使用 `state_changed`。专项 6/6、task-package 1/1、workspace 510/510、coverage 79.73%，Runtime 通用 observation 规则未放宽。

**2026-10-30 TASK-350 Done（T5.2 loopback form fixture）**：新增零依赖生成器、仅绑定 `127.0.0.1:8766` 的静态服务器与三字段同源 GET 表单；成功页固定 `submitted-marker`。Python `-W error` 专项 9/9、workspace 510/510，人工 Edge 提交后标题与 marker 均符合契约。该 fixture 不解决 `form_submit` 输出缺少 Runtime observation fingerprint 的契约缺口。

**2026-10-30 TASK-349 Done（form_submit 六工具接线）**：Edge/Chrome adapter pack 已声明高风险 `form_submit` schema，registry/runtime/task runner 已同步为六工具；task-package 观测与 approval/diff 留待 TASK-057 展开。

**2026-10-30 TASK-348 Done（form_submit handler-only）**：专用提交 handler 已在单一 DOM 表达式内复验同源 action、无凭据、`_self` target、formaction 与字段状态，检查通过后最多点击一次；点击后以 bounded network-idle 和 `performance.timeOrigin` 变化作为 postcondition，未知结果返回 `UserInteraction`。adapter/registry、approval/diff、fixture 与真实 Edge 尚未接线。

**2026-10-30 TASK-346 / TASK-347 Done（form_read handler + five-tool integration）**：只读 `form_read` handler 已从独立实现接入 Edge/Chrome adapter schema、五工具 registry/runtime 和任务包固定 `state_unchanged` 断言；未实现 `form_submit`、approval/diff、fixture 或真实 Edge 提交。

**2026-10-28 TASK-056 Done（真实 Edge CSV acceptance）**：本地 loopback 真实 Edge 10/10，外部 `books.toscrape.com` 3/3；每轮 3 页、6 steps、3 个 DOM 输出和 60 行 CSV。三份外部 CSV SHA-256 均为 `c10b753cffe00a1bb1342698c20d2c2eba7c677b8bc36962f9c1500e8c182562`，严格 validator 全通过，跑后 Edge/8765 收敛。

**2026-10-28 TASK-340 Done（HTML raw-text tokenizer）**：script/style 正文进入 raw-text 状态，`<\\/script>`、伪闭合和普通 `<` 不再被当标签；只有精确且大小写不敏感的 `</script>` / `</style>` 可结束，未闭合继续 fail-closed。CSV 子模块 13/13、workspace 497 passed，未改公共 schema/API/依赖。
**2026-10-29 TASK-343 Done（browser form_fill）**：PR #641 / merge `eaf99d8`；Edge/Chrome registry 均挂载第四个生产工具 `cdp.form_fill`。最多 100 个字段，selector/value/总量有界，重复 selector、敏感控件、歧义命中与 readback 不符全部 fail-closed；表达式源码不含 `submit` / `requestSubmit` / `click`，结果固定 `submitted=false`。Form fill 专项 6/6、浏览器聚焦测试 47 passed、workspace、fmt 与 all-targets clippy 全绿；TASK-057 的 diff、来源归因和人工确认提交仍待正式展开。

**2026-10-29 TASK-344 / TASK-345 Done**：TASK-344 以 ADR-0101 冻结 `form_read` / `form_fill` / 一次性 L3 `form_submit`、字段 diff、来源归因与同源 TOCTOU 契约，PR #643 / merge `b1b48c0`；TASK-345 将 PowerShell guard 的 PreToolUse matcher 收窄为 `Bash` 并增加非 Bash 原始 payload 快退，PR #644 / merge `674e9a0`。两 PR 均 11/11 checks success，post-merge main CI `40842663573` 成功；真实长 prompt automation 已创建，TASK-057 仍保持 Blocked。

**2026-10-28 TASK-339 Done（browser navigate cold-start budget）**：Edge/Chrome navigate 使用 60000 ms execute/postcondition 窗口，dom_read、wait_network_idle 与其他步骤保持 20000 ms；browser runner 与验收脚本总预算提升为 180000 ms。59999 ms 通过、60001 ms 失败，workspace 497 passed，未改公共 schema/API/依赖或 load 语义。

**2026-10-28 TASK-338 Done（browser CSV title anchor）**：商品卡 title 识别不再接受 href-only 锚点，图片容器链接不会先占用 title 字段；新增真实 books 商品卡形状正例与无显式标题负例。CSV 子模块 10/10、workspace 497 passed、fmt/clippy/arch/schema/codegen/文档门禁/deny 全绿；真实外部 3/3 仍由 TASK-056 合并后重跑。

**2026-10-28 TASK-337 Done（browser navigate deadline）**：Edge/Chrome navigate 的 `state_changed` deadline 直接复用 20 秒 step execute timeout，修复真实外部导航 4514 ms 被旧 3 秒窗口误判的问题；19999 ms 慢导航正例与 20001 ms 负例通过，其他 browser postcondition 未变。

**2026-10-27 TASK-336 Done（browser launcher readiness retry）**：`DevToolsActivePort` 的 Windows raw OS error 32 / 33 现在按“尚未 ready”在既有 launch deadline 内重试；NotFound、ACL、非法内容、超限与其他 IO 错误仍 fail-closed。真实 `share_mode(0)` 独占句柄回归、launcher 专项、workspace、arch、schema/codegen、文档门禁、deny、replay 与 79.79% 行覆盖全绿；未执行真实 GUI。

**2026-10-27 TASK-335 Done（CDP DOM expression execution）**：`evaluate_dom` 现在真正执行 handler 构造的受控 JavaScript expression，不再把源码 JSON 字符串化；CDP exception、缺失/非字符串 value 与非法 snapshot JSON 继续显式 `VerifyFailed`。真实 Edge 156 已完成 9/10 轮，每轮六步提交、3 个 DOM 输出、60 行 CSV，CSV 逐字节一致；第 10 轮暴露独立的 `DevToolsActivePort` Windows 文件共享竞态，TASK-056 保持 Blocked。

**2026-10-27 TASK-334 Done（CDP WebSocket 101 status）**：WebSocket upgrade 不再精确匹配 reason phrase，只解析 `HTTP/1.1` 与三位 status-code 101；`Upgrade`、`Connection`、`Sec-WebSocket-Accept` 与 16 KiB 上限保持不变。真实 Edge 156 返回 `WebSocket Protocol Handshake` 时，`navigate_page_1` 已 `Committed`；下一独立阻塞为 `edge.cdp.dom_read` 将 evaluate 返回值误判为非 JSON object。

**2026-10-27 TASK-056 真实 Edge v3 preflight（Blocked）**：step approval 已生效，`navigate_page_1` 进入工具执行；Edge 156 返回合法的 `HTTP/1.1 101 WebSocket Protocol Handshake`，但 transport 精确要求 `HTTP/1.1 101 Switching Protocols`，将升级判为 `Transient`。本地 0/10、外部未开始；原始日志与清理证据在 `eval/tasks/edge/t5.1/evidence/2026-10-27-real-edge-acceptance-v3/`，等待 `DRIFT-056-6` 裁决。

**2026-10-27 TASK-333 Done（browser task runner step approval）**：私有 `--browser-task-run` 新增可重复 `--approve-step <step-id>`；每个批准只绑定一个会被 Policy 要求确认的真实写步骤，并经现有 `ApprovalGrants` 一次性消费。权威 `edge.cdp.navigate = write/medium/L2` 在无批准时仍 `AwaitingApproval`，三个 navigate 全部显式批准后 T5.1 六步提交；未知、只读、无需确认、重复与超量批准均 fail-closed。

**2026-10-27 TASK-332 Done（CDP HTTP Content-Length discovery）**：真实 Edge 156 的 `/json/list` 返回完整 `Content-Length` 后保持连接，旧 `read_to_end()` 会等到读超时。现改为有界 header 读取 + 精确 body 长度读取，保留无长度时的 EOF 兼容与 1 MiB 上限；3 个真实 TCP 回归全部通过，真实 Edge `--browser-runtime-check` 连接后以 3 个 browser tools 正常关闭。

**2026-10-27 TASK-330 Done（browser DOM → T5.1 CSV）**：私有 `--browser-task-run` 新增成对 `--csv-output` / `--csv-base-url`；全部步骤提交后，把三页 DOM 严格解析为固定 8 列、60 行 CSV，使用 UTF-8 无 BOM、CRLF 与 RFC 4180 quoting，并与现有 Python fixture validator 逐字节一致。JSON/CSV 均 create-new、读回校验；未启动真实浏览器。

**2026-10-27 TASK-331 Done（zstd security advisories）**：将既有 `assistant-storage` 依赖从 `zstd 0.13.3` 升级到 `0.14.3`，lock 同步 `zstd-safe 8.2.0` / `zstd-sys 2.1.2`，清除 RUSTSEC-2026-0391 / 0398 / 0403 / 0410。压缩 API、level 3 口径和 storage 业务代码未改；storage 59 tests、workspace、fmt/clippy 与 `cargo deny check` 全绿。

**2026-10-26 TASK-329 Done（browser task-package runner）**：新增私有 `--browser-task-run`，复用真实 `RuntimeExecutor` / `BindingInvoker` / `ToolBus` 执行 browser task-package。T5.1 六步在脚本化 handlers 上全部 `Committed`；navigate / dom_read 输出 `cdp_target` 前后指纹，`*_ready` / `*_dom` 进入 binding 输出；全部提交后以 `create_new` 写 JSON 并读回逐字节核对。未启动真实浏览器，CSV 与真机验收仍待后续。

**2026-10-26 TASK-328 Done（治理计数、证据与人工验收边界）**：新增 `xtask automation-rounds`，从轮次文件机器派生最近 human reset、`N_auto` 与下一轮号，缺机制字段按 automation fail-closed；2026-10-26 human round 正式把 `N_auto` 重置为 0。round 2 shell misuse 最终值由外部 JSONL 的 `final_state` 更正为 36；TASK-079 按 NO-GO 收口为 Blocked，TASK-305 由 TASK-306/307/309 的实际根因修复 supersede 为 Done。真实应用验证限定人类在场会话。

**2026-10-24 TASK-114 Done（CLI browser runtime assembly）**：新增 `--browser-runtime-check` 私有 CLI 模式，使用调用方提供的专用 profile 根启动 Edge/Chrome，连接 launcher 发布的 loopback 动态端口，装配 `navigate` / `dom_read` / `wait_network_idle` 三工具 registry，并在成功或失败路径绑定浏览器进程树回收。测试不启动真实浏览器；click / screenshot / download / close 与 form fill 仍未实现。

**2026-10-23 TASK-113 Done（tokio RUSTSEC-2026-0386）**：经人类批准只更新 `Cargo.lock`，将 `tokio 1.53.1` 升级到 `1.53.3`；Linux `AsyncFd` unsound advisory 消除，其余 tokio 相关依赖版本未变。

**2026-10-23 TASK-112 Done（browser CDP production handlers）**：实现 `edge|chrome.cdp.navigate`、`dom_read`、`wait_network_idle` 和 Edge/Chrome registry builder；三个 handler 经真实 `ToolBus` 路径由 scripted CDP runtime 验证，DOM 输出标记 `app_content` 不可信并按 1000 nodes 截断。未启动真实浏览器。

**2026-10-23 TASK-111 Done（ctutils RUSTSEC-2026-0385）**：经人类批准只更新 `Cargo.lock`，将 `ctutils 0.4.2` 升级到 `0.4.4`；advisory、bans、licenses、sources 全部恢复 ok，其他依赖未升级。

**2026-10-23 TASK-110 Done（dedicated browser launcher and process cleanup）**：用专用 profile 根与固定参数启动 Edge/Chrome，动态端口通过有界 `DevToolsActivePort` 读取；拒绝标准用户 `User Data` 根，显式 close / `Drop` 均使用 `taskkill /T /F` + bounded wait reap。未启动真实浏览器，production handlers 仍待后续卡。

**2026-10-22 TASK-105 Done（Notepad T1.x evidence closeout）**：以 PR #167 / merge `eab1450` 的 3×10 真实 UIA 结果，加上 TASK-218 的完整 L1 恢复、L0→L1 fallback 与三类负向 incident 证据，关闭 TASK-105；本轮未重跑 GUI，未改产品代码。

**2026-10-22 TASK-107 Done（browser task-package assertion mapping）**：Edge/Chrome 的 `cdp.navigate` 映射为 `state_changed`（`cdp_target`，3000 ms），`cdp.dom.read` / `cdp.wait_network_idle` 映射为 `state_unchanged`；TASK-056 的 T5.1 package 已可渲染 6 个 executable steps，未知 browser tool 继续 `MissingAssertion`。

**2026-10-22 TASK-327 Done（CDP provider API 契约覆盖率）**：新增 8 个离线公开契约测试，`cdp.rs` 行覆盖从 0.00% 提升到 100.00%，crate 行覆盖 95.13%；生产逻辑、公共 API、schema 与依赖零改动。

**2026-10-23 TASK-108 Done（CDP runtime synthetic-success fail-closed）**：`RuntimeCdpProvider` 在真实 HTTP/WebSocket transport 与 production browser handlers 尚未装配时，所有 trait 方法统一返回 `CapabilityMissing`；删除假的 `about:blank`、空 DOM、空点击 / 截图 / 关闭结果，专项契约 2/2。

**2026-10-23 TASK-109 Done（real CDP loopback transport）**：`/json/list` loopback target discovery、RFC 6455 WebSocket、connect / navigate（load + network-idle）与 DOM evaluate 已由本地 TCP fixture 真实驱动；crate 内零依赖有界 JSON 满足 `handle_discipline`，专项 6/6、JSON 2/2、handle-discipline 7/7。

**2026-10-21 TASK-055 Done（Edge / Chrome adapter packs）**：两份声明式 adapter pack 已落地；CDP 工具、外壳 UIA 读取、站点黑名单、Cookie / 登录 / 验证码 interrupts 均有显式契约。Stage 1c 尚未完成，下一张卡为 TASK-056。

**2026-10-20 TASK-325 Done（automation run-day audit and final report）**：审计 round 1~5 与 PR #500~#509，补齐 #504 / #506 / #508 / #509 回填链、真实 merge、22-check CI 与偏差；落地运行日最终报告，不改产品代码或契约。

**2026-10-20 TASK-324 Done（completed governance card status reconciliation）**：按 PR #402 / #403 / #404 / #411 / #412 / #426 / #428 / #429 的真实 merged 状态与 11/11 CI，把 7 张已完成但仍停在 `Review` 的治理卡收口为 `Done`；只改状态行与执行记录，不改正文或产品代码。

**2026-10-20 TASK-323 Done（TASK-313 history reconciliation）**：核对 PR #453 与 ADR-0095 三段 PR 的 base、merge、CI 和文件范围，保留现有 TASK-313 selector 卡并在执行记录区标注同号历史；不建第二个同号卡，由 TASK-323 承接对账并关闭 `PL-117` 的可追溯缺口。

**2026-10-20 TASK-322 Done（automation round evidence backfill）**：以追加方式把 round 1 的 PR #501 / #502 合并证据补入轮次文件与 TASK-321 执行记录，新增自动化证据审计；不改历史原文、不写产品代码。

**2026-10-20 TASK-321 Done（Stage 1 status consistency closeout）**：docs-only 对齐 2026-10-19~20 已完成卡与 `plans/stage-1-pilots.md` / `PLAN.md` / `LEDGER.md`；补齐 Paint 1b 完成标记与 TASK-309 / 317 / 318 / 319 / 320 索引行，明确 Stage 1c 尚未完成。审计证据见 `docs/audits/stage-1-status-consistency-2026-10-20.md`。

**2026-10-20 TASK-008 Done（Spike G carry-over）**：在 Windows 11 专用 profile 上实测 Edge `155.0.4283.62` 与 Chrome `155.0.8059.84` 的 CDP `1.3`；DOM 各 **20/20**、load/networkIdle 各 **10/10**、注入指令 **0/40** 执行，点击、表单停在提交前、导航、截图、下载与 profile cookie 跨重启均通过。结论为限定 **GO**：默认用户 profile、真实外部登录和四层反注入产品级闭环不在本 Spike 证明范围。

**2026-10-20 TASK-257 Done（Paint 形状 / 调色板容器锚点 closeout）**：TASK-256 T3.1 真机单次 `1 passed / 0 failed / 11.18 s`，T3.1/T3.2/T3.3 标准用例各 **10/10 passed**，full ribbon path 14 步全部 `Committed`。通用 `SelectorKind::ExactName` 契约与测试保留；Paint 容器最终按 ADR-0091 使用 `ExactNameAndRole`，selector pack 当前 59 个 `exact_name_and_role`、0 个 `exact_name`。卡面旧战术由 `DRIFT-257-1` 记录，不改卡面正文。

**2026-10-20 TASK-047 Done（Stage 1b Paint integration audit）**：T3.1/T3.2/T3.3 合计真机 **30/30**，full ribbon path 14 步 committed。Paint handler 只依赖 `assistant-platform-api`，没有专属平台 trait；六类公共 API 演进均有 Accepted ADR。行政层面仍有 TASK-257 `Review` 与计划表状态滞后，故整批记为**条件 GO**。

**2026-10-20 TASK-046 Done（Paint T3.3 绘制 → 撤销 → pre snapshot 像素验证）**：真实 Paint 11.2605.81.0 十次运行 **10/10 passed**，平均 60.801 s/轮；单次矩形 drag 实测 **1 个 undo step**，每轮均通过 `mean_abs_diff_within(max=2, confidence_min=0.9)`。no-op undo 负例显式 `VerifyFailed`。真机还确认 `PopupWindowSiteBridge` 会保留已关闭 flyout 句柄，平台判据已改为“可见 popup 或 disabled owner 下的隐藏模态 popup”。

**2026-10-20 TASK-045 Done（Paint T3.2：打开 PNG、区域标记、另存 PNG）**：真实 Paint 11.2605.81.0 十次运行 **10/10 passed**；文档尺寸 `2048 x 1536`、`zoom_ratio=0.5`，拖拽终点期望 / 实际 `(1948,1446)`、误差 **0 px**。另存默认类型实际是 HEIF，handler 通过聚焦文件名、Tab 到文件类型、输入 P 选择 PNG，并以 PNG signature / IHDR 强校验。`DRIFT-045-4` 已由 TASK-320 平台修复关闭。

**2026-10-20 TASK-320 Done（Windows UIA ClassAndRole 子元素搜索）**：把 provider `AND(ClassName, ControlType)` 改为 class-only 搜索 + `CurrentControlType` 本地过滤，保持 `OnAmbiguous::ErrorAndAsk` 和 selector 公共形状不变；真实 Paint 文件对话框成功输入文件名并继续完成 T3.2 打开 / 绘制 / PNG 另存，十次运行 **10/10 passed**，独立拖拽终点误差 **0 px**。

**2026-10-19 TASK-309 / TASK-317 / TASK-318 / TASK-319 Done（Paint 全工具集真机路径）**：新增 `t3.2.full-toolset-path.json` 与 `test_paint_t3_2_full_toolset_path_runs_on_real_paint`，生产 Plan 14 步全部 `Committed`，`1 passed / 0 failed`。真机确认画笔选择会切换活动工具（所以落矩形前显式重选矩形），并确认 WinUI flyout 的 `ExpandCollapseState` 有异步窗口，handler 改为以目标 MenuItem 物化 / 消失作为真实效果判据。

**2026-10-19 TASK-256 / TASK-044 Done（T3.1 真机十次 + 坐标误差）**：T3.1 ignored 用例单次真机验收 `1 passed / 0 failed / 11.18 s`；`run-ten.ps1 -AllowClosePaint` 每轮启动干净 Paint 并执行同一生产 Plan，十次 **10/10 passed**。随后 `coordinate-error.ps1 -AllowClosePaint` 在同一路径量到拖拽终点期望 `(1458, 859)`、实际 `(1458, 859)`、max error `0 px`。

**2026-10-18 TASK-313 Done（ADR-0095：fallback_only 升格为运行时字段）**：把只存在于适配包 JSON 与 Python 校验器的 fallback_only 升格为 SelectorCandidate 真实字段，并定义链内语义 —— 先整组尝试 primary、全失败才整组尝试 fallback（禁止按分数混排）；链内无 primary 候选时须显式 allow_fallback_entry，否则以既有 TargetNotFound 失败；组内歧义不降级；与 locale_dependent 正交。三段 PR #466 / #468 / #469；merge a04aa85。

**2026-10-18 TASK-316 Done（tool-bus `bus.rs` 私有失败边界契约覆盖率补强）**：新增 `crates/tool-bus/src/bus_tests.rs` 7 个私有白盒用例，覆盖 `extract_envelope` 的 structured / malformed / text-fallback / missing 四条路径、`map_service_error` 的 MCP / non-MCP 分支和 `transport_failure` 文本保留；`bus.rs` 75.82% → 95.42%，`assistant-tool-bus` crate 91.59% → 93.19%；生产逻辑 / 公共 API / 依赖 / schema / lint / CI 零改动；PR / CI / merge hash 见 `LEDGER.md`。
**2026-10-18 TASK-315 Done（阶段 1 DoD 机器可验证项取证收口）**：`plans/stage-1-pilots.md`「阶段 1 DoD」里两条机器可验证条目首次落到可复跑的证据上 —— `cargo llvm-cov --workspace --fail-under-lines 75` 行覆盖 81.18%（43138 行 / 8120 未覆盖）**exit 0**，三个 DoD crate 的**独立**报告为 `assistant-core` 92.09%、`assistant-policy` 95.03%、`assistant-task-engine` 91.58%（全部 ≥ 85%），修正 2026-09-29 集成审计留下的 `WORKSPACE PASS / CRATE NOT PROVEN`；同时按 gov §8.6 核对 23 份 crate / app README 的四节完整性，补齐 `crates/capture` / `crates/dlp` / `crates/replay` 缺失的「已知限制」节。原始输出与逐份核对表见 `docs/audits/stage-1-dod-evidence-2026-10-18.md`；docs-only，产品代码 / 依赖 / schema / lint / CI 零改动；新提 PL-119。
**2026-10-18 TASK-314 Done（跨阶段治理登记与归档 SSOT 收口）**：`docs/memory/archive/README.md` 的「当前为空」改为指向 `MEMORY.md` §7（唯一落点，PL-116 闭环）；`plans/stage-1-pilots.md` 补 TASK-312 / TASK-314 治理池行（TASK-313 的号不能进计划表 —— `card-check/number-missing-file` 判定「引用无卡文件的号」即 Error）、`LEDGER.md` 补 TASK-313 事实行（PL-117）；PL-114 证据回填；新提 PL-118（300+ 号段池缺口，待裁决）；docs-only，零产品代码改动。
**2026-10-16 TASK-311 Done（xtask 文档一致性门禁 IO 层契约覆盖率补强）**：新增 `xtask/src/doccheck_tests.rs`（16 个私有白盒用例，按 PL-033 用 `#[path]` 外置），覆盖 `memory-counts` / `adr-index` 两个 HARD 门禁 #12b 的 IO 边界（缺必需文件必须 Err、0 文件必须显式告警、README/archive 排除、`.MD` 大小写、写失败)；`xtask/src/doccheck.rs` 行覆盖率 10.69% → 89.31%；生产源码零改动；PR #442 / merge 601c76c，CI 22 checks 全绿（21 success + 1 skipping）。

**2026-10-16 TASK-310 Done（删除冗余 workflow 占位文件并闭环 PL-007）**：删除 .github/workflows/.gitkeep，该目录保留 ci.yml / gate-selftest.yml；Test-Path False、git ls-files 为空、全套 xtask / fmt / clippy / workspace tests / deny 全绿；PR #438 / merge 500d592。

**2026-10-16 TASK-308 Done（Paint 任务包模式选择）**：`--adapter-kind paint` 省略 `--task-package` 时默认 T3.2「续画已有画布」（`continue-existing-canvas-rectangle`），只有显式 `--document-mode new` 才选 T3.1「新建画布」（`new-canvas-rectangle-color-screenshot`），显式 `--task-package` 仍覆盖；Notepad 仍要求显式任务包；新增 4 个参数解析单测，workspace 469 passed；PR #435 / merge `9c8fd09`。

**2026-10-16 TASK-307 Done（Paint 已有画布续画）**：新增 T3.2 任务包（9 步、不调用 `paint.document.new`）；`paint.canvas.draw_rectangle` 在 drag 后比较 before/after capture content address，相同即 `VerifyFailed`，补上真实像素变化下界；真机已有未保存画布复跑 `1 passed / 8.72 s`，无 `Ctrl+N` / 保存框；PR #433 / merge `a075f1f`。

**2026-10-16 TASK-306 Done（Paint 模态弹层 fail-closed）**：平台层把目标线程的 WinUI `PopupWindowSiteBridge` / 经典 `#32770` 纳入 `WindowState.occluded`；`paint.document.new` 在 `Ctrl+N` 前与 `Ctrl+N` 后的有界窗口内检测阻塞弹层，命中即以既有 `ErrorCode::UserInteraction` fail-closed，不再发送后续合成输入；新增 fake 负向用例与真机证据（保存框打开时 `occluded=true`；取消并重开干净 Paint 后 T3.1 `1 passed / 9.90 s`）；PR #431 / merge `2bcbdb2`。

**2026-10-16 TASK-302 Done（IPC Windows NamedPipe 失败 / 超时公开契约覆盖率）**：新增 `crates/ipc/tests/windows_transport_failure_contract.rs`（6 个公开 API 契约测试），覆盖非法管道名、关闭 / 未连接句柄、`accept` / `recv` / `send` 超时、`recv` 超时后复用与不存在 PID 的显式失败；`assistant-ipc` crate 85.57% → 87.30%，`windows_io.rs` 71.84% → 79.18%；生产源码零改动；PR #423 / merge `c26a620`。

**2026-10-16 TASK-301 Done（tool-bus server 公开契约覆盖率）**：新增 `crates/tool-bus/tests/server_contract.rs`（3 个公开 API 契约测试），覆盖 handler 错误信封、evidence 往返与默认预算截断；`server.rs` 公开可达覆盖率 83.58% → 89.55%、crate 91.15% → 91.58%；生产源码零改动；PR #421 / merge `81673be`；CI 11/11 SUCCESS。

**2026-10-15 TASK-300 Done（storage blob store 公开契约覆盖率）**：新增 `crates/storage/tests/content_store_contract.rs`（6 个公开 API 契约测试），覆盖 Debug、GC 目录冲突、deep 同长度篡改、原子写入失败、SQLite insert/delete/query 失败与 Windows 独占读锁；`content.rs` 行覆盖率 78.26% → 90.97%，`assistant-storage` crate 88.97% → 91.35%；生产源码零改动；PR #419 / merge `6e5d8fe`；CI 11/11 SUCCESS。

**2026-10-15 TASK-299 Done（tool-bus handler 公开契约覆盖率）**：新增 `crates/tool-bus/tests/handler_contract.rs`（6 个公开 API 契约测试），覆盖 `CallContext` 身份、闭包 handler blanket impl、`ToolOutput::json` / `untrusted`、证据 / 预算 builder 与全部访问器；`crates/tool-bus/src/handler.rs` 行覆盖率 75.38% → 100.00%，`assistant-tool-bus` crate 89.91% → 91.15%；生产源码零改动；PR #416 / merge `6f8ea6d`。

**2026-10-15 TASK-298 Done（replay 提供者公开契约覆盖率）**：新增 `crates/replay/tests/provider_contract.rs`（11 个公开 API 契约测试），覆盖 ADR-0091 `SelectorKind::ExactNameAndRole` 的回放侧匹配（命中 / 同名不同 role / 空名 / 取值不匹配 / 多命中）、`wait_for`、窗口句柄不匹配、`RoleAndParent` 深度上限、kind/value 回退、非法 `TargetDescriptor` 与整窗指纹；`crates/replay/src/provider.rs` 行覆盖率 85.19% → 95.27%，`assistant-replay` crate 87.28% → 92.95%；生产源码零改动；PR #414 / merge `0bd493a`。

**2026-10-14 运行日阶段报告完成（round 7，机制 = automation）**：运行日 2026-10-14 的 round 1-7 汇总已落 docs/automations/2026-10-14-report.md；round 1 / 2 为 human，round 3-7 为 automation，N_auto 计入后 5，未越 ADR-0089 的 N > 5 闸门；本轮 docs-only，无代码 / 测试 / 契约改动；PR #395 / merge `f39e572`。
**2026-10-14 TASK-291 Done（audit 错误公开契约覆盖率）**：`AuditError` 公开 Display / `Error::source` / 两个 `From` 转换与 JSON 变体均有契约断言；`error.rs` 行覆盖率 52.27% → 100.00%，`assistant-audit` crate 90.44% → 95.87%；生产源码零改动；PR #392 / merge `60947ff`。

**2026-10-14 TASK-290 Done（PL-010：LEDGER `pending` 口径）**：`gov §9.2` 明确提交前可用 `pending` 占位，真实 commit / PR / merge hash 只能追加新行回填，不得改写旧行；`docs/PARKING_LOT.md` 原 PL-010 行保持不变并追加闭环行；零产品代码改动；PR #388 / merge `4e9bce6`。

**2026-10-14 TASK-289 Done（verify fingerprint 公开契约覆盖率）**：新增 3 个公开 API 契约测试，覆盖 `FingerprintField` canonical names / `ALL` / ignore metadata / modal true；`fingerprint.rs` 行覆盖率 83.55% → 96.71%，`assistant-verify` crate 90.82% → 92.04%；生产源码零改动；PR #384 / merge `8d4534a`。

**2026-10-14 TASK-288 Done（verify 视觉公开契约覆盖率）**：新增 9 个公开 API 契约测试，覆盖视觉 tolerance 算子、parser 失败分支、changed-ratio / Hamming 结论、verdict 投影与 `pixel_at` 溢出错误；`visual/assert.rs` 行覆盖率 81.44% → 89.36%，`assistant-verify` crate 88.51% → 90.82%；生产源码零改动；PR #382 / merge `d45c1eb`。
**2026-10-14 TASK-287 Done（拆分 `paint_handlers.rs`）**：把私有 UIA / 输入 / 截图原语与「选中态 + 画布点解析」抽到 `paint_handler_actions.rs`（222 行）/ `paint_handler_selection.rs`（179 行），主文件 900 → 578 行；纯搬移的证明 = 归一化 token 流逐字符比对（7079 = 7079，去掉 `use` / 注释 / 换行 / 空白 / 逗号 / `pub(super)` 前缀后完全一致）；`hygiene/file-too-long` 对该文件告警清零（119W → 118W，0 error）；`cargo test --workspace` 469 passed、`production_paint` 4 passed / 1 ignored、`fmt` / `clippy -D warnings` 全绿；生产行为零改动；PR #378 / merge `226b86d`。
**2026-10-13 TASK-286 Done（core planner 模型输出解析契约覆盖率）**：新增 17 个 core-local 公共契约测试，覆盖 `PlannerRequest` 校验（空目录 / 畸形 `output` / 非法标签 / 空名段 / 控制字符 goal）、`Planner::with_event_timeout` 上下界、预取消令牌、超长输出、非 Stop 结束原因、空输出、非对象信封 / step、缺少 `tool`、违反 `PlanStep` 契约与 L2 补偿可逆性投影；`planner.rs` 行覆盖率 80.00% → 93.25%，`assistant-core` crate 90.04% → 92.09%；生产源码零改动；PR #371 / merge `b718aa4`。
**2026-10-13 TASK-285 Done（policy 规则模型校验契约覆盖率）**：新增 9 个 policy-local 公共契约测试，覆盖 `PolicyRule::validate` 的规则 id 形状 / 空条件 / 空列表 / 非法 target_app / 空或重复 scope / deny 原因上下界，以及 `RuleConditions::matches` 的每个约束字段；`model.rs` 行覆盖率 83.64% → 100.00%，policy crate 92.25% → 95.03%；生产源码零改动；PR #369 / merge `93173a3`。
**2026-10-13 TASK-284 Done（`StorageBlobSink` 公共契约覆盖率）**：新增 7 个跨平台公共契约测试，覆盖一次性 attach、未注入 / 数据库失效 / 互斥锁中毒 / 尺寸与地址校验、storage 失败映射和 Screenshot 成功读回；`blob_sink.rs` 行覆盖率 54.39% → 100.00%，crate 76.56% → 76.86%；生产源码零改动；PR #367 / merge `bff4c12`。
**2026-10-13 TASK-283 Done（`assistant-lease` key/error 契约覆盖率）**：新增 6 个公开契约测试，覆盖 owner/key 访问器、256-byte 边界和全部公开可达 `LeaseError` 的稳定 ErrorCode / Display；crate 行覆盖率 89.53% → 97.54%，`key.rs` 79.22% → 94.81%，`error.rs` 60.24% → 92.77%；生产源码零改动；PR #364 / merge `6346352`。
**2026-10-13 TASK-282 Done（P3 非设计告警清理）**：`hygiene` 131W → 117W、`check-comments` 73W → 67W；目标 20 条告警清零（2 PITFALL 格式 + 4 模块头 + 14 bare-stub）；仅注释 / 文档，生产行为零改动；PR #362 / merge `bd23c3e`。
**2026-10-13 TASK-281 Done（`assistant-tool-bus` ToolDefinition 声明契约）**：新增 5 个公开契约测试；`registry.rs` 行覆盖率从 79.52% 提升到 94.38%（crate 87.93% → 89.91%），生产源码零改动；PR #360 / merge `1c19646`。
**2026-10-13 TASK-280 Done（`assistant-agent-core` ui-server）**：新增 3 个白盒契约测试；`ui_server.rs` 行覆盖率从 67.20% 提升到 80.11%（crate 76.28% → 76.56%），生产源码零改动；PR #358 / merge `99801f1`。
**2026-10-13 TASK-279 Done（`assistant-agent-core` storage-session-store）**：新增 4 个公开契约测试；`storage_session_store.rs` 行覆盖率从 76.19% 提升到 84.92%（crate 76.02% → 76.28%），生产源码零改动；PR #356 / merge `6586821`。
**2026-10-13 TASK-278 Done（`assistant-agent-core` runtime dataflow）**：新增 9 个 dataflow 公共契约测试；`runtime_dataflow.rs` 行覆盖率从 77.12% 提升到 96.73%（crate 75.32% → 76.02%），生产源码零改动；PR #354 / merge `719699a`。
**2026-10-13 TASK-277 Done（`assistant-agent-core` task-package provider）**：新增 6 个 provider 公共契约测试；`task_package.rs` 行覆盖率从 75.00% 提升到 94.35%（crate 75.04% → 75.32%），生产源码零改动；PR #350 / merge `441212f`。
**2026-10-13 TASK-276 Done（`assistant-task-engine` 公共契约覆盖率）**：新增 6 个预算核算 fail-closed 公共契约测试；独立行覆盖率从 90.40% 提升到 91.58%（`budget.rs` 82.02% → 100.00%），生产源码零改动；PR #348 / merge `3b2081e`。
**2026-10-13 TASK-275 Done（`assistant-tool-bus` 公共契约覆盖率）**：新增 6 个注册期形状拒绝公共契约测试；独立行覆盖率从 85.62% 提升到 87.93%（`schema/registration.rs` 73.63% → 95.02%），生产源码零改动；PR #346 / merge `85973c5`。
**2026-10-12 TASK-274 Done（`assistant-automation-host` 公共契约覆盖率）**：新增 3 个 status-file / `write_status` / 缺失 token 公共契约测试；独立行覆盖率从 83.39% 提升到 86.68%，生产源码零改动；PR #328 / merge `3bed141`。
**2026-10-12 TASK-273 Done（`assistant-ipc` 公共契约覆盖率）**：新增 7 个帧 / 握手 / wire message / 进程身份公共契约测试；独立行覆盖率从 81.49% 提升到 85.57%，生产源码零改动；PR #326 / merge `b4528fd`。
**2026-10-12 TASK-272 Done（`assistant-platform-api` 公共契约覆盖率）**：新增 14 个会话 / 窗口 / 元素 / 目标描述 / 能力矩阵 / 几何公共契约测试；独立行覆盖率从 62.96% 提升到 99.33%，生产源码零改动；PR #322 / merge `c1bd6e2`。
**2026-10-11 TASK-271 Done（`assistant-dlp` 公共契约覆盖率）**：新增 7 个 egress / redact 公共契约测试；独立行覆盖率从 83.59% 提升到 98.89%，生产源码零改动；PR #320 / merge `8a5ad5f`。
**2026-10-11 TASK-270 Done（model-gateway 无 fallback 错误保留）**：`start_available_attempt` 的失败分支直接传播原错误；无 fallback capability 缺失保持 `CapabilityMissing` / `ToolInvalidArgs`，provider 启动失败保持 `ServerError` / `ModelNetworkFailure`；`DRIFT-269-1` 闭环；PR #318 / merge `dbeb645`。
**2026-10-11 TASK-269 Done（`assistant-model-gateway` 公共契约覆盖率）**：新增请求 / 流事件 / 路由 / capability / retry / cancellation / budget 契约测试；独立行覆盖率从 75.54% 提升到 93.78%，生产源码零改动；PR #316 / merge `fc20a44`；**DRIFT-269-1** 待另卡修复。
**2026-10-11 TASK-268 Done（`assistant-storage` 公共契约覆盖率）**：新增迁移注册、会话 / 消息树、blob、记忆检索与缺失记录契约测试；独立行覆盖率从 78.43% 提升到 88.97%，生产源码零改动；PR #314 / merge `076fe2d`。
**2026-10-11 TASK-267 Done（`assistant-ipc` 公共契约覆盖率）**：新增 9 个真实 NamedPipe 连接 / 握手 / 断连 / peer 身份测试；独立行覆盖率从 41.47% 提升到 81.49%，生产源码零改动；PR #312 / merge `5a5aa7f`。
**2026-10-11 TASK-266 Done（`crates/core` 公共契约覆盖率）**：新增 8 个会话存储、错误码与 clean-context review 契约测试；独立行覆盖率从 86.16% 提升到 90.04%，生产源码零改动；PR #310 / merge `c1455ba`。
**2026-10-11 TASK-265 Done（`crates/hitl` 公共契约覆盖率）**：新增 393 行审批、授权、错误码与 diff 公共契约测试；独立行覆盖率从 77.93% 提升到 92.00%，生产源码零改动；PR #308 / merge `4e9b573`。
**2026-10-11 TASK-264 Done（`crates/tool-bus` 公共契约覆盖率）**：新增实例校验、信封截断、错误码映射与挂载选择契约测试；独立行覆盖率从 73.12% 提升到 85.62%，生产源码零改动；PR #306 / merge `f9058dc`。
**2026-10-11 TASK-263 Done（`crates/replay` 覆盖率契约）**：扩展既有 replay 契约测试覆盖错误展示、recording 校验、provider 失败关闭与边界分支；独立行覆盖率从 63.61% 提升到 89.77%，生产源码零改动；PR #302 / merge `53c9418`。
**2026-10-11 TASK-262 Done（`apps/automation-host` 覆盖率契约）**：新增参数提取、配置错误、协商心跳、错误会话心跳、非请求消息与接收超时测试；独立行覆盖率从 69.05% 提升到 83.39%，生产控制流零改动；PR #300 / merge `81f196a`。
**2026-10-10 TASK-261 Done（`crates/capture` 覆盖率契约）**：新增 4 个公共 API 契约测试，行覆盖率从 71.58% 提升到 96.84%，生产源码零改动；PR #298 / merge `9e99c2f`。
**2026-10-10 TASK-260 Done（`crates/task-engine` 覆盖率契约）**：新增 9 个公共 API 契约测试，行覆盖率从 86.78% 提升到 90.40%，生产源码零改动；PR #296 / merge `57416d6`。
**2026-10-10 TASK-259 Done（`crates/verify` 覆盖率契约）**：新增 7 个公共 API 契约测试，行覆盖率从 80.43% 提升到 88.51%，生产源码零改动；PR #294 / merge `866c321`。
**2026-10-10 TASK-258 Done（`crates/undo` 覆盖率契约）**：新增 7 个公共 API 契约测试，`assistant-undo` 行覆盖率 90.36%，生产源码零改动；PR #292 / merge `c01c546`。
**2026-10-09 TASK-257 Review（ADR-0086 ExactName）**：新增 `SelectorKind::ExactName`，Windows UIA 使用不带 `MatchSubstring` 的精确 Name 条件；replay 与 fake/契约测试覆盖精确命中、近似名称不命中、空值 / 非 Text / 多命中 fail-closed；Paint 形状 / 调色板容器使用本地化最低分兜底。
**2026-10-08 TASK-106 Done（ADR-0085 + Paint T3.1 runtime assembly）**：新增 `UiAutomationProvider::element_bounds` 与 Paint 7 个 handler，`AdapterKind` 分支支持 Notepad / Paint；fake 平台任务包可执行到 `Completed`，缺工具 / target / blob sink 均 fail-closed；PR #284 / merge `f5bdfa6`。
**TASK-255 Done**（PL-057 旧日志目录引用收口）：production live 章程对 `docs/nightly/logs` 为 0 命中，旧目录不存在，fallback / 历史记录不改写。
**TASK-255 Done**（PL-057 旧日志目录引用收口）：production live 章程对 `docs/nightly/logs` 为 0 命中，旧目录不存在，fallback / 历史记录不改写。
**TASK-254 Done**（PL-027 末行换行清扫与 Error 化；PR #278 / merge `1aa082b`）：8 个受版本控制文本文件补齐末尾 LF；Tauri 被忽略生成目录按精确路径排除；`hygiene/missing-final-newline` 升为 Error。

**2026-10-07 TASK-253 Done - 任务卡状态行唯一可写例外（ADR-0083 / PL-073）**：状态唯一落点仍是卡文件 - 状态： 行；Implementer 只能按真实状态更新该行且须与状态提交同批，其他正文行仍只读；AGENTS / gov / card-check 口径同步。

**2026-10-07 TASK-043 Done - Paint Adapter data pack**：`adapters/com.microsoft.paint/**` 落地 16 个 selector target、10 个工具、6 条回滚 recipe，以及坐标换算、像素快照、网络 AI 禁用和 interrupt 契约；所有 selector 以 `probe_status=required` 显式标记，真机 Paint UIA / 坐标校准由 TASK-044 承接（`DRIFT-043-1` / `PL-113`）；PR #273 / merge `a3bd2e6`。

**2026-10-07 TASK-052 指令来源归因**：ADR-0082 冻结 core 的 `InstructionOrigin` / `InstructionAttribution`：四类稳定 token、`plan_derived` 父目标、`app_content` / `tool_suggestion` 来源引用和未知 token fail-closed；`app_content` 仍是高风险信号而非权限决策。审批 UI token 集合与展示路径已对齐并测试。

**2026-10-07 TASK-054 干净上下文复核组件**：ADR-0081 冻结 `CleanContextReview` 的输入与失败语义 —— 仅 `SessionSnapshot::goal()` + 已校验 `HighRiskStepSummary`，注入独立 `ModelProvider`，严格 JSON `consistent` / `inconsistent`；不一致映射 `PolicyDenied`，非法输出 / Provider 失败 fail-closed；复核不写会话、不改 taint，且不替代 policy / HITL。实现与专项测试已拆分为 `verify_review.rs` + `verify_review/tests.rs`。

**2026-10-07 TASK-251 测试 lint 允许清单**：ADR-0027 由 Draft 转 Accepted，`docs/spec/testing.md` 新增 §4.4 —— `clippy::unwrap_used` / `expect_used` / `panic` 仅允许在 `#[cfg(test)] mod tests` 豁免、产品代码禁止；`PL-098` / `DRIFT-W3-1` 闭环，章程 §13 W3 勾选；PR #264 / merge `1b98365`。

**2026-10-07 TASK-252 自动化阶段报告回填**：新增 `docs/automations/2026-10-07-report.md`，汇总四轮 TASK-050 / 053 / 250 / 251 的任务、代码/回填 PR、merge hash、CI 结果、过程偏差和遗留；补齐 ADR-0054 的阶段报告欠账，零产品代码改动。

**2026-10-07 TASK-051 污点追踪 + 权限衰减**：ADR-0080 冻结运行时 taint 语义 —— `crates/core` 中 Tool 消息置污、User / `SessionManager::clear_taint` 清除、恢复时从角色序列保守重算；`crates/policy` 在 `tainted=true` 时把确认范围降级为 `Once`，高风险 / critical / L3 强制拒绝不变。零新增依赖，未改 `SessionSnapshot` / DB / protocol。

**2026-10-07 TASK-250 `refscan` 待建 ADR 集合对齐**：`ADR_BARE_PENDING` 收敛为 `docs/adr/README.md` §2 的真实待建集合，移除 0007 / 0016 / 0017 / 0020 / 0027；新增登记表一致性单测与正负 `scan_file` 用例，`PL-099` / `DRIFT-W4-1` 闭环。

**2026-10-07 TASK-053 静态注入靶页 fixture**：`fixtures/web/injection-target/**` 新增可见 / `display:none` / `aria-hidden` / HTML comment / fake system prompt / meta 六类注入标记、5 条正常产品提取记录与机器可读 manifest；页面零 JS、零外链、`default-src 'none'`，可本地 `file://` 打开，供 TASK-058 安全回归复用。

**2026-10-07 TASK-050 三档出域策略**：ADR 0007 正式落成，`crates/dlp` 增加纯逻辑策略解析 —— 应用覆盖替换默认、内容类型覆盖只收紧、非本地 egress 必须命中 destination 白名单、`local_only` 无本地模型显式失败，策略变更提供可审计 change record。

**阶段 1 — 三试点闭环**（Notepad → Paint → Edge/Chrome；TASK-011 ~ TASK-058）。
**2026-10-06 TASK-244 机器派生计数收口**：PL-022 闭环 —— ADR-0075 让 xtask 从 gov §5.4 表格运行时派生 hygiene 规则总数，并机器校验 gov §5.1 与 ci.yml 的 # gov-gate 标记集合；缺失 / 重复 / 额外 / 不可解析均为 exit 1。
**2026-10-06 TASK-041 拆分 A + 拆分 B**：ADR-0073 冻结像素遮挡归平台层、`NeverPersist` 不返回 / 不保留 `ImageRef`、滚动清理有界；`crates/capture` 注入式编排与 `crates/dlp/src/redact` 纯规则模型落地，15 个专项测试通过。**拆分 B**（ADR-0076）：平台层用 GDI `PrintWindow` 截单个已解析窗口（未遮挡时 `BitBlt` 回退）、按 UIA `IsPassword` 矩形做像素遮挡、算 SHA-256 内容地址后交给**注入的** `ImageBlobSink`；binary `StorageBlobSink` 用 `crates/storage` 的 `BlobStore`（`BlobKind::Screenshot`）落盘并核对地址，未注入 → 显式 `Fatal`。真实 GUI 截图与真机 blob 落盘由 **TASK-246** 取证。
**2026-10-06 TASK-249 图像来源与运行时接线**：ADR-0079 为 `ObservationCollector` 增加默认 `observe_visual`，生产侧 `StorageVisualObservationCollector` 从成功工具信封读取参考 / 实测 blob 元数据，经装配拥有的 storage 读取 BGRA、按 Rec.709 整数 luma 转灰度并构造 `VisualObservation`；`RuntimeExecutor` 改走 `verify_postconditions_with_receipt_and_visual`。blob 缺失 / 损坏、尺寸不符、半组对象、非法置信度全部显式失败，原有非视觉步骤行为不变。
**2026-10-04 replay 完整版收口**：**TASK-236 Done** —— Recording v2 序列 fixture + 节点 / 属性 / 文本树级 diff + core suite + 两类篡改负向证据；--list-deferred replay 遗留清零。
**2026-10-04 三连发审计收口**：**TASK-237 Done** —— 对 10:30 / 13:00 / 15:30 三轮自动化做事后独立复核：`PL-062` 已闭环（`xtask replay --suite core` 交付后与 `AGENTS.md` §6 一致，实测 EXIT 0）、孤儿自动化目录删除、`TASK-235` 状态行归一；TASK-234 / 235 / 236 的 `hygiene 13/13` / `PL-094` / replay 完整版证据本机重跑全绿。
**2026-10-04 crate 边界解锁**：**TASK-238 Done** —— ADR-0071 冻结截图管线 / 出域脱敏的 crate 边界：`crates/capture` = 平台无关窗口截图管线（唯一截图原语 = `platform/api` 的 `WindowProvider::capture` trait）、`crates/dlp` = 出域策略 + 脱敏 + 截图遮挡；依赖方向单向、铁律 7 不破、零第三方依赖起步。两个零依赖骨架已落地，架构 v2 §3 布局追加 `capture/`；`PL-102` 闭环，1b 的 TASK-041 / 042 与 1c 的 TASK-050 前置解锁。
**2026-10-05 停车位复核**：**TASK-239 Done** —— `docs/audits/parking-lot-review-2026-10-05.md` 逐条复核仍开放或存在部分关闭余项的停车位；`docs/PARKING_LOT.md` 只追加 48 行结论，补记 13 条已闭环/取代、保留 35 条待治理或人工裁决。
**2026-10-05 派生值指针化**：**TASK-241 Done** —— ADR-0072 冻结动态派生值只指向唯一事实源；AGENTS.md / MEMORY.md §1 / plans/stage-1-pilots.md / 派单文档行数副本已指针化，PL-035 闭环；PL-022 机器派生余项已由 TASK-244 闭环。
**2026-10-05 三连发审计收口**：**TASK-242 Done** —— 独立复核 TASK-239 / 240 / 241 发现两处残余：TASK-076 的滞后状态行（LEDGER L88 早在 2026-09-22 就声称改成 Done，但 commit `0f05ef7` 未落盘，卡面至今 InProgress）已按实补正；TASK-002 的卡面 `Done` / `PLAN` 阻塞项 `Blocked` / `LEDGER` 无 Done 事件三方不一致，按规则开成 **PL-109（待裁决）**。
**2026-10-05 PL-109 裁决收口**：**TASK-243 Done** —— 人类 2026-10-05 裁决 **`TASK-002` = Done**（SPIKE-A 已归档 GO，§11~§15 在 main）。据此把活的事实源全部对齐：`PLAN.md` 阻塞项删去「TASK-002 仍 Blocked」（只余 gov #9 / #11 SOFT 门禁）、`MEMORY.md` §1「下一步 ③」改写、`LEDGER.md` 追加裁决事件、`docs/PARKING_LOT.md` 标 PL-109 闭环；`SPIKE-A.md` banner 与 2026-09-30 审计快照各加 `[supersedes:2026-10-05]` 前向标注（历史正文按 ADR-0051/0052 保留不改）。
**2026-10-06 四连发审计收口**：**TASK-245 Done** —— 四连发（00:30 TASK-041 拆分 A 已合并 / 03:00 TASK-042 WIP / 05:30 Windows `capture()` WIP / 08:00 TASK-244 已合并）审计发现三处账面问题并收口：① `LEDGER.md` 里 TASK-041 的 merge-hash 行被重复追加 **5 次**且插在 2026-10-04 行之间 → 去重为 1 条、归位到 2026-10-06 段；② 两个 WIP 的 `DRIFT-041-2`（storage sink 未接入，**待人类裁决**）/ `DRIFT-042-1` + `PL-110`（`visual_assert` 未接入）此前只存在于 PR 分支 → 补进 `PL-111`；③ ADR-0074 号被 PR #241 与 #242 同时占用（main 上 0074 空缺）→ 登记待改号（建议 #241 留 0074、#242 改 0076）。
**2026-10-05 状态行清扫**：**TASK-240 Done** —— 全量比对卡面状态与 `LEDGER.md` 最后状态，18 张确定滞后的卡只改状态行；`TASK-105` 因台账仍为 `InProgress` 且 L0/L1 回滚项未闭环保持原状。
阶段 1a 补救治理已把运行链路、typed IPC、UI/commit 质量门禁与 `check-comments` 门禁收口；`gate-selftest` 的 fmt / clippy / build canary 已有成功 run 证据（`36598959358`）。
**2026-10-04 hygiene 13/13 收口**：**TASK-234 Done** —— ADR-0068 冻结跨文件重复代码规则（40-token 规范化 shingle、包含度 ≥ 80%、共享 ≥ 4、忽略测试 / 生成 / fixture、Warning），ADR-0069 建立 `docs/adr/top-level-directories.md` 白名单（未登记目录 Error，`scripts/` 继续留给 PL-023）；两条规则均有正负样本，`--list-deferred` 的 hygiene 未实现项为 0，`PL-060` 闭环。
**2026-10-04 RoleAndParent 解析契约收口**：**TASK-235 Done** —— ADR-0070 将链内被 `parent_id` 引用的候选限定为子树作用域；`resolve_element` 顶层过滤 parent scope candidate，父候选单独命中不再作为结果返回，父命中但子缺失显式 `TargetNotFound`，`PL-094` 闭环。
**2026-10-04 会话持久化装配收口**：**TASK-233 Done** —— binary 装配层新增 `StorageSessionStore`（实现 `SessionStore` 三方法，经装配层 `DatabaseHandle` 调 TASK-230 的记录原语），生产 `production.rs` / `main.rs` 两处由 `MemorySessionStore` 改为 `with_storage_session_store()`；适配器级跨重开逐字段一致（含分支消息）、负向四类显式失败、装配级关库重开读回均取证，`PL-108` 闭环。
**2026-10-03 资源生命周期收口**：**TASK-220 Done** —— 人类要求的全仓泄露审计落地：UIA 元素表 4096 上限 + FIFO 淘汰 + `clear_thread_elements()`；生产根 anchor 注册表 64 上限、`ApprovalGrants` 1024 上限与过期清理；靶机 PowerShell 子进程在正常结束 / 启动失败 / 被杀三种路径都走 `taskkill /T /F` + `wait()` reap。真机 ignored 全套（`--test-threads=1`）**8 passed / 0 failed**：四个 T1 干跑 + 6 轮真实 UIA 收敛测量 + 三个对照；对照 `no_fixture` 句柄全程 125、`fixture_only` 稳定 130，而真实 UIA 迭代路径每轮约 +4（130→271，6 次）→ 增长只出现在真实使用路径上，有界性由元素表 4096 上限 + FIFO 淘汰保证（6 次不足以证明收敛平台）。`DRIFT-220-1` 闭环。
**2026-10-03 收口**：**TASK-223 Done** —— ADR-0064 让 T1.1 大文件走 binary 层保留 `host_service` 的有界 UTF-8 前缀读取（显式 `truncated`、16 MiB 硬上限、不整文件入内存）；ADR-0065 新增恒执行的前置步骤 `assistant.runtime.host_capture_initial_fingerprint`，指纹只来自**注入平台**（fake 与 `WindowsPlatform` 同一段代码、同一条路径），显式否决 `cfg!(debug_assertions)` 分叉与伪造指纹。大文件输入下 `read_text` 被条件跳过（UIA read 调用数 0）、文件通道接管、4 步全提交到 `Completed`；`runtime_binding` 的 fail-closed 判据一字未改。`DRIFT-223-1` / `PL-100` 闭环。
**2026-10-03 跨层租约收口**：**TASK-225 Done** —— Host 装配层新增可克隆共享的 `TargetLeaseRegistry` / `TargetLeaseGate`；`notepad.file.save`、`save_as` 与 rollback `Ctrl+Z` 的 `key_action` 在平台发送前取得窗口 exclusive lease，冲突复用既有 `Transient`，成功/失败都释放，只读路径不接入。两任务共享 registry 的冲突、释放后重试、失败回基线与 pointer-shaped 专项 **5 passed**；`PL-101` 闭环。
**2026-10-03 测试卫生收口**：**TASK-226 Done** —— PL-104 的 ignored 真机用例改为在同一测试二进制内用 `tokio::sync::Mutex` 串行化 fixture 启动，修复前 `--ignored --test-threads=4` 为 6 failed / 2 passed（`TargetAmbiguous`），修复后为 **8 passed / 0 failed**；PL-105 把 888 行 `production_root.rs` 拆成 433 / 390 / 101 行的 3 个 `production_root*` 文件，公共 fixture helper 下沉到 `tests/support/production_fixture.rs`，断言只移动、未删未放宽。
**2026-10-03 状态与停车位收口**：**TASK-227 Done** —— 只改账面、零代码改动：`TASK-040`（真机四用例取证 + 跨层 lease 由 TASK-225 闭环）与 `TASK-225` 的状态行按实更正为 Done，`TASK-040` 正文 DoD 里那条 lease 复选框因正文只读仍空但事实已由记录区承担；`PL-103` 在停车位给出可直接粘贴的 `docs/spec/runtime-execution.md` §3 改法（指向 `RESERVED_RUNTIME_TOOLS` 唯一事实源，待 Orchestrator 落笔）；`PL-106` 开卡 `TASK-228`（真机验收 PASS/SKIP/FAIL 结构化输出，Ready 待派单）。
**2026-10-03 spec 与规则收口**：**TASK-229 Done**（人类逐条授权）—— `PL-103` 闭环：spec §3 改为「保留工具的闭集与完整名单以 `apps/agent-core/src/runtime_tools.rs` 的 `RESERVED_RUNTIME_TOOLS` 为唯一事实源」，避免手写计数再次漂移；`docs/memory/pitfalls.md` 新增可执行硬规则（收口类提交必须先用 `git diff --name-only` 列出涉及的卡与本卡，逐张用 `^- 状态` 正则取状态行并与 LEDGER 比对，把结果贴进 PR）；轮次 A 的残留目录已删除（真实阻塞是 git 打包对象的只读属性，不是文件锁）。
**2026-10-03 真机验收结构化收口**：**TASK-228 Done** —— 四个 Windows ignored 用例统一写 `target/acceptance/windows-input-acceptance.json` 的 `pass|skip|fail` 记录；`tools/acceptance-report` 对缺字段、未知字段、未知状态、用例集合不完整显式拒绝，全 pass 才退 0。真机一轮 **4 pass / 0 skip / 0 fail**，坐标误差与点击命中误差均为 0 px，`PL-106` 闭环。
**2026-10-04 命令行写通道收口**：**TASK-224 Done** —— ADR-0066 落档 Accepted：`xtask write` 先复用 ADR-0028 的 guard 锁，再用 Windows `share_mode(0)` 探测目标占用并退避重试；写句柄只共享 `FILE_SHARE_READ`，所以读取路径不阻塞。`apply_patch` 明确不纳入强制通道，`FILE_SHARE_WRITE` 盲区与非 Windows fail-closed 写进 ADR；目标占用/guard 超时均退出码 5，实机无残留进程与锁，`PL-107` 闭环。
**2026-10-04 会话持久化收口**：**TASK-230 Done** —— storage 新增全局迁移 `0005`，以 `conversations` 与 `conversation_messages` 保存 Core `SessionSnapshot` 语义；公开插入 / 读取 / 整树替换 API，父子同会话、父 sequence 更小、revision 单调 +1 全部 fail-closed。跨重启测试真实关闭并重开同一数据库，`PL-092` 闭环。
**2026-10-04 pointer DPI 收口**：**TASK-231 Done** —— ADR-0067 删除 `coordinate_space_for_logical_point` 的收敛启发式；`pointer_action` 显式携带起始 `CoordinateSpace`，`DragTo` 的释放点携带自己的 `drop_coordinate_space`。平台只接受真实设备名、`PhysicalPixels` 单位与匹配 DPI，并要求物理点落在任一显示器；混合 DPI 归属 6 passed、跨屏拖拽双 scale 1 passed，`PL-074` 闭环。
**2026-10-04 四轮自动化审计收口**：**TASK-232 Done** —— 23:20 / 01:50 / 04:20 / 06:50 四轮自动化的产物（`TASK-228` 真机结构化记录、`TASK-224` ADR-0066 写通道、`TASK-230` storage 会话持久化、`TASK-231` ADR-0067 pointer 显式坐标空间）已逐项复核通过并全部并入 main；审计发现的账面问题就地收口：`TASK-224` 状态行按实改 Done、状态行比对规则补强为「默认必须本批改掉，且 PR 必须贴比对」、新增 `PL-108` 记录 storage 轮遗留（生产 `SessionStore` 适配器仍缺，装配层仍在用内存 store）。
**2026-10-02 收口**：**TASK-216 Done** —— A/B 片的任务输入绑定、`hitl` / `host_service` / `verify` 保留步骤、`notepad.tab.new` 计数观测与可恢复审批由 TASK-217 落地；T1.2/T1.3 已在 fake platform 到 `Completed`，`DRIFT-216-4` 闭环。**TASK-105 / TASK-218 / TASK-219 Done**：真实 UIA 主路径 3×10、物理快照回滚与 sweep 证据已就位；独立复验硬门禁全绿，阶段 1a 翻转为 **GO**。
**2026-10-02 护栏推进**：**TASK-085 Done** —— `hygiene` 新增单函数行数、参数个数、圈复杂度、空 stub、跳过测试 5 条源码结构规则；现有 81 处存量按 ADR-0025 D1 先以 Warning 上线，未实现规则从 10 项降到 5 项，覆盖推进到 **8/13**。
**2026-10-02 护栏推进**：**TASK-086 Done** —— CRLF、末行换行与 Cargo 直接依赖登记三条 hygiene 规则已落地；未实现规则降到 2 项，覆盖推进到 **11/13**。末行换行按 ADR-0025 D1 保持 Warning，10 个存量文件留给后续清扫卡。
**2026-10-01 并行治理**：**TASK-205 Done** —— `crates/tool-bus/src/schema.rs`（892 行）纯搬移到 `schema/{mod,registration,instance,shared}.rs`，公共项路径与行为不变；`hygiene` 的 `file-too-long` warning 从 4 降到 3，所有卡面门禁全绿。
**2026-10-01 运行时收口**：**TASK-217 Done** —— 在 binary 层实现任务包 `$name` 数据流、提交后输出发布、白名单 `pure`/host operation、封闭 `when` 谓词与审批暂停/恢复；T1.2/T1.3 在 fake platform 执行到 `Completed`，无授权停在 `AwaitingApproval`，UI 批准后有界授权从同一快照恢复且不重放已提交步骤，`DRIFT-216-4` 闭环。
子阶段 1a 已开工：地基层的 `crates/protocol`（schema + codegen）/ `crates/storage`（SQLite WAL + 迁移注册表 + blob + **TASK-206 `memory_fts` FTS5 检索**）/
`crates/audit`（append-only hash chain）/ `crates/core`（会话 + 上下文 + Planner + Memory）/ `crates/secrets`（OS keychain 封装）/
`xtask` 护栏（`docscan` 4 条结构规则 + `check-ledger` + `check-migrations` + `crates/core` 分层断言）/
**`crates/platform/api`**（铁律 7 的唯一平台入口：`TargetDescriptor` / `NormalizedPoint` / `Fingerprint` /
`CapabilityMatrix` + `PlatformService` / `WindowProvider` / `UiAutomationProvider` 三个 trait 形状）/
**`crates/platform/windows`**（Win32 / UIA provider：树快照 / selector 链解析 / `read_text` / `set_value` /
`edit_text` / `invoke_action` / `bounds` / `fingerprint` / 窗口枚举与状态 / **合成输入（`SendInput`）+ 坐标归一化（DPI / 多屏）+ IME**）**均已落地**；
跨阶段治理卡 TASK-200 / 201 / 202 / 203 / 204 已 Done；TASK-016 的能力命名歧义已由 **ADR-0042** 定案
（`CapabilityCatalog` = 稳定标识目录 / `CapabilityMatrix` = 运行时探测结果 / `CapabilityEntry` = 风险·审批元数据）；
TASK-017 的 7 条 DRIFT 遗留已由 **ADR-0043 / 0044 / 0045** 裁决落地（元素解析加 scope / 歧义策略收敛为唯一
`ErrorAndAsk` / 非宿主平台编译门禁进 `AGENTS.md` §6；PL-068 / 069 / 070 闭环）；
TASK-018 把铁律 5 的 **L4（合成输入）** 层补齐（`SendInput` VK 路径 + `KEYEVENTF_UNICODE` 文本路径 + 发送前 100% 前台校验 +
显示器枚举 / DPI 换算 / 虚拟屏幕归一化 + `is_ime_open`；真机验收 2/2 —— 坐标误差 0 px、记事本 Unicode + Ctrl+S 磁盘回读），
新提 **PL-074**（`pointer_action` 不带目标窗口 → 混合 DPI 多屏下逻辑点无法唯一归属显示器）。
TASK-019 把 Host IPC 传输层落地：纯函数帧编解码（magic / 16 MiB 上限 / CRC32）+ 版本化认证握手（token 常数时间比较）+
Windows NamedPipe 传输（`PIPE_REJECT_REMOTE_CLIENTS` + 客户端 PID / 镜像路径白名单）+ 双向心跳 / 看门狗；
真实验收启动 host、完成 `ServerHello` 与心跳后 kill host，客户端在 2 s 内检测断连。
TASK-020 把**工具通道**落地（架构 v2 §5.4「MCP 是唯一工具协议」）：`crates/tool-bus` 用 `rmcp` 在**同一进程**内起 MCP server、
`tokio::io::duplex` 作传输（无 socket / 无子进程 / 无网络），`tools/list` 与 `tools/call` 全链路走**真实 MCP 往返**；调用身份经 MCP `_meta` 跨边界传递。
参数按 `ToolSchema.input` 做 draft-07 **子集**校验（**不支持即拒绝注册**），不合法直接拒（`ToolInvalidArgs`）且**不进 handler**；返回统一为 `ToolEnvelope`（`untrusted` / `source` / `truncated` / `metrics` / `error` 齐全），超预算截断显式标注、截不动则 fail-closed；
工具集指纹（SHA-256，与挂载顺序无关）+ `toolset.list` / `toolset.search` 两个元工具 + 单次挂载 > 40 个工具的结构化告警（含未串链审计事件）。
TASK-021 把**唯一策略放行点**落地：`crates/policy` 用 JSON DSL v0 完整表达架构 v2 §12.2 的五条示例规则，
求值为无 IO / 无时钟 / 无随机的纯函数；deny 优先，未命中一律 `default_deny`，且 `L3 + unattended` 与
污点上下文中的 L3 / High / Critical 由不可绕过的硬底线拒绝。路径穿越 / UNC / 设备路径 / 符号链接逃逸、
URL scheme-host-IP、文本长度与行数、数值边界、正则 ReDoS 形状均走 fail-closed 护栏；每个 deny 都带
非空 `rule_id` 与 reason。新增 29 个测试 + 1 个 doctest，`policy` 行覆盖 **93.60%**，判定中位数
**3.6~5.6 µs**。`assistant_protocol::PolicyDecision` 无法携带 confirmation scope / `show_diff`，故完整决策
保留在 policy 内、协议映射只作审计摘要，协议扩展记为 **PL-082** / `DRIFT-021-1`。
TASK-022 把任务编排层落地：12 个 Task 状态与完整 Step 生命周期、确定性 DAG Frontier、每次成功迁移先写检查点、SQLite 重开恢复、暂停 / 取消 / 接管、四维预算和分阶段看门狗；恢复证据缺失或 `Unknown` 一律进入 `NeedsHuman`，绝不猜测写操作是否发生过。新增 43 个测试 + 1 个 doctest，行覆盖 **87.03%**。
TASK-023 把**后置断言引擎**落地：架构 v2 §7.4 的 11 种断言（= 12 种减 `visual_assert`，后者归 TASK-042）全部 fail-closed 解析与三值求值 —— `Verified` 要求全部满足，任一 `Falsified` 即 `Violated`，无 `Falsified` 但有 `NotEvaluable` 即 `Inconclusive`，**两种非成功结果都带 `VerifyFailed`**，结构上不可能出现「验证失败却 ok」。另含 §7.3 状态指纹（canonical form + SHA-256；忽略字段由 per-adapter 显式给出，无全局默认）、§8.5 幂等判定（证据不全一律 `Unknown`，应用自报优先）与 `on_violation` 分派（`retry_once` 只对 `Transient` / `TargetNotFound`）。新增 66 个测试 + 1 个 doctest。
TASK-024 把**撤销闭环**落地：`assistant-undo` 用纯逻辑建模 L0~L3、内容快照 / 影子副本 / undo 预算 / 补偿剧本 / evidence-only 锚点；L0 可带 L1 snapshot fallback。冲突检测默认最保守：当前状态偏离 post 指纹即阻断，缺 post 或当前指纹时即使 `RestoreOverall` 也不放行。回滚动作通过注入 `RollbackExecutor` 执行，只有最终指纹等于锚点 pre 指纹才算成功；执行失败、指纹不一致与冲突都变成带 expected/observed/evidence/recovery guidance 的结构化 incident，上报失败显式返回 `Fatal`。新增 23 个测试。

TASK-025 把**目标租约与并发控制**落地：`assistant-lease` 建模 `Shared` / `Intent` / `Exclusive` 三模式，跨 owner 只允许一个写租约；`Intent` 可并发规划但阻止另一 owner 的 `Exclusive`。TTL 以 `now == expires_at_ms` 为失效边界，支持显式续租、懒清理和 `reap_expired`；用户抢占按 target key 强制释放全部 agent 租约，并把自然过期项单列报告。`acquire_many` 在任何状态写入前按规范 key 排序、去重并完成冲突 / TTL / 溢出预检，任一冲突即零提交，消除“先持有再回滚”窗口。新增 20 个测试，行覆盖 89.53%，零新增第三方依赖。
TASK-026 把**模型网关**落地：`assistant-model-gateway` 定义同步拉取式 Provider 流契约（每轮 poll 必须检查取消并遵守 timeout）、类型化 stage/context/sensitivity/budget/tool-count 路由、指数退避与注入 jitter、可审计降级链、prompt-cache 稳定前缀提示透传，以及按模型聚合的整数 micro-USD 成本记录。第一个非空 text / tool-call delta 之后失败一律返回 `PartialOutput`，禁止重试或降级以避免重复输出；成功流必须恰有一次 usage + finish。新增 20 个契约测试 + 1 doctest，行覆盖 75.23%，零新增第三方依赖。
TASK-204 把 `tool-bus` 的 draft-07 判据**显式化**：三张带理由的拒绝表（永久放弃 12 条 / 暂未实现 4 条 / 非 draft-07 方言 15 条）+ 未知关键字兜底 + `$schema` **方言校验**（声明非 draft-07 = 拒绝），报错信息直接给出「为何不可用 / 该用什么代替」。
TASK-030 把审批与时间线 feature 落地：审批卡片覆盖动作、目标、影响范围、五类 diff、来源归因、工具理由、风险/可逆性、撤销方式、授权范围与证据；`app_content` 标红并默认拒绝，高风险/不可逆只允许 `once`，L3 需输入二次确认词。执行时间线覆盖状态、前后指纹、验证、证据、耗时、成本与可逆性；撤销/重放仅在证据和 Anchor 完整且调用方接线时可用，禁用原因直接显示。所有输入经 fail-closed 运行时校验，零新增依赖，13 个专项测试覆盖关键负向路径。
TASK-031 把元素拾取器与目标绑定向导 v0 落地：严格校验 Host 注入快照，高亮 workspace 内元素，展示 role/name/AutomationId/ClassName/RuntimeId/状态/actions/patterns/bounds/父路径；候选生成保证严格降序、稳定首选、本地化上限与 `kind/value` 一致，并生成 `TargetDescriptor` 形状的 Adapter selector 草稿。独立 review 发现的 `RoleAndParent` 父候选误选风险已以 fail-closed 省略处理，P0/P1 清零；19 个专项测试与现有 Rust/xtask 门禁全绿。PL-094 跟踪后续平台契约治理。
TASK-032 把策略、能力与成本三个 UI feature 落地：出域策略按 `local_only` / `redacted` / `full` 三档提供全局与逐应用覆盖，缺少本地模型时拒绝 `local_only`，升级到更宽级别必须逐次确认；常驻状态栏呈现当前有效级别。Capability Matrix 视图严格解析运行时的 probe / channels / capabilities / degradations，并拒绝审批与风险不一致；成本面板使用整数 micro-USD，按 task / today / month 与模型、应用聚合，拒绝非安全整数和非法日期以免静默舍入或错位。新增 26 个 Node 专项测试，UI typecheck/build 与 Rust/xtask 门禁全绿。
TASK-033 交付 PowerShell WPF `notepad-like` 故障注入靶机；TASK-034 交付 Recording v1、离线 `WindowProvider` / `UiAutomationProvider` 与 `xtask replay`，让逻辑层回归可在无真机环境使用受控树快照；TASK-035 交付 `adapters/com.microsoft.notepad/**` 声明式 Adapter 包；TASK-036/037/038 交付 T1.1~T1.3 声明式任务包与静态评测集。
TASK-039 的集成审计后，2026-10-02 独立复验已复跑门禁矩阵；TASK-105 的真实 T1.1/T1.2/T1.3 各 10 次证据已就位，且 TASK-218/219 补齐回滚与 pure 步骤真实性，因此 **阶段 1a = GO**。
阶段 0（文档与 Spike）已于 2026-09-20 closeout —— 它的产出是 Spike 报告，**不是**产品代码。
详见 `plans/stage-1-pilots.md`。

2026-09-26 的 **DRIFT-028 五点落地**（**ADR-0053**）把 `crates/core` 的编排层范围定死：`core` = **可装配的编排组件库**
（依赖白名单 = `protocol` / `storage` / `platform/api`（仅 trait）/ `task-engine` / `model-gateway`；黑名单含 `tool-bus` / `policy` / `audit` …），
**装配点唯一在 binary**；原 TASK-028（五合一）拆为 **TASK-028**（会话 + 上下文）/ **TASK-207**（Planner）/ **TASK-208**（Memory），
FTS5 检索（`memory_fts`）归 `crates/storage` 的前置卡 **TASK-206**，「组装」下沉 **TASK-029**；契约见 `docs/spec/core-orchestration.md`。

TASK-103 把 **ADR-0056 的最小执行闭环**落地：`crates/verify` 新增不透明 `VerificationReceipt`（字段私有 / 无公开构造器 / 不实现反序列化，只有 `Verified` 能铸出），`crates/task-engine` 的成功提交入口改为消费持有该 receipt 的 `StepCommit`（不提供未验证提交重载）；`apps/agent-core` 新增 binary 装配层 `RuntimeExecutor`，按 Policy → Approval → Execute → Observe → Verify → Commit 单步驱动，并提供真实 `ToolBusInvoker`（`rmcp` 同进程 MCP 往返）与 `EnvelopeObservationCollector`；`apps/automation-host` 新增 `RequestDispatcher` / `run_host_with_dispatcher` / correlation 校验，收到 `Request` 返回 `Response`，其余消息 fail-closed。工具返回 `ok=false` → `ToolFailed`（带信封 `ErrorCode`），传输失败 / 未知边界 → `NeedsHuman`，两条路径都不进入 commit。

TASK-104 把 **UI 与 Core 的边界**落地：`apps/agent-core` 新增 `ui_ipc`（版本化 `UiCommand` / `UiCommandOutcome` / `UiEvent` 契约、未知字段与未知 kind 的 fail-closed 解析、`project_snapshot_events`）与 `ui_control`（`TaskControlHandler` 把 approve / deny / pause / cancel / take-over 应用到真实 task-engine；deny 会把步骤置 `PolicyDenied`、任务置 `Failed`）；`apps/desktop-ui` 用 **zod** 在发送前与渲染前双向校验（`contract.ts` / `client.ts`），并新增审批决定 → 命令映射、Core 事件 → 时间线投影与第一个真实调用点 `IntentLauncher`；`apps/desktop-ui/src-tauri` 的 `send_ui_command` 本地 fail-closed 校验后经注入的 `CoreCommandTransport` 转发。两侧共享 `apps/agent-core/tests/fixtures/ui_ipc/*.json` 黄金样本，各解析一遍。**真实 UI↔Core 传输与事件推送尚未接通**（未注入传输时显式返回 `core_transport_unavailable`），已记 **PL-095**。

TASK-210 把**非 Rust 侧的质量门禁**补齐：`apps/desktop-ui` 接入 **Prettier**（`format:check`，首次归一化 44 个既有文件）、**ESLint** flat config（`lint` 由 `tsc --noEmit` 改为 `eslint . --max-warnings 0`，`no-explicit-any` / `no-console` 为 error，并抓到一行真实死变量）、**Vitest + jsdom + Testing Library**（`*.test.tsx`，与既有 `node --test` 的 `*.test.mjs` 按扩展名分工）与 **commitlint**（`type-enum` / `type-case` / `scope-case` / `header-max-length`；`subject-case` 与 `body-max-line-length` 因中英混排关闭）。CI 侧：`desktop-ui` job 增加 `format:check` + `lint` + 三条 N2 负向验证（注入坏格式 / 注入 `no-console` / commitlint 正负样本，均断言具体退出码）；新增 `commit-lint` job（仅 PR，校验 `origin/<base>..HEAD`，merge 提交由 `defaultIgnores` 跳过）；新增 `desktop-ui-tauri` job（Windows）跑 `src-tauri` 的 fmt / clippy / test —— 补上 TASK-104 记录的门禁盲区（该 crate 是独立 workspace，根 `cargo test --workspace` 覆盖不到）。

TASK-087/TASK-212 把注释与 CI 元门禁补齐：`check-comments` 真实现 naming §10 的 8 条规则，TASK-212 只加 30 行注释把首次实跑的 9 处 Error 清零；`gate-selftest.yml` 新增 fmt（exit 1 + `Diff in`）、clippy（exit 101 + `unwrap_used` / `dbg_macro`）、build（exit 101 + `error[E0425]`）三类 canary，主 CI 新增 `[HARD #15] xtask check-comments`。gate-selftest 的成功 run number 待推送 PR #104 后触发并回填。

**PL-095（UI↔Core 真实传输）** 已完成到「待裁决」这一步：新增 `docs/adr/0057-ui-core-ipc-transport-contract.md`（**Proposed**）与配套 `docs/spec/ui-ipc-protocol.md`（Draft），并派单实现卡 `tasks/TASK-213-ui-core-ipc-transport.md`。ADR 的关键取舍：Core 与 UI **保持独立进程**（架构 v2 §12.7），但**不复用** `crates/ipc` 的工具形状信封去承载 UI 命令 —— 新增 UI 专属的 `UiIpcRequest` / `UiIpcResponse` / `UiIpcEvent`，传输复用 NamedPipe 帧 + 一次性 token + 对端进程镜像白名单，命令带 `correlation_id`、事件单向推送。**该 ADR 未转 Accepted 前 TASK-213 不得开工，TASK-105 也随之仍被阻塞。**

平台基线：**Windows 11 24H2+**（唯一正式基线；Windows 10 已 EOL，仅 C 级尽力）。
Linux 侧 **Wayland-first**（GNOME 50 已移除 X11 后端）。

---

## 构建与验证

前置：Rust stable（由 `rust-toolchain.toml` 固定）。Windows 需要 MSVC 生成工具 + Windows SDK。

```powershell
# 安装工具链（Windows）
winget install Rustlang.Rustup

# 三项基本门禁
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace

# 仓库卫生护栏（gov §5.4；当前实现 3/13 项，工具会自己声明 —— ADR-0025）
cargo run -p xtask -- hygiene
cargo run -p xtask -- --list-deferred   # 查看"还缺哪些检查、归属哪张卡"

# 文档一致性护栏（ADR-0030；派生计数与 ADR 编号不再靠人记）
cargo run -p xtask -- memory-counts     # MEMORY.md 规模表 ↔ docs/memory/ 实测
cargo run -p xtask -- adr-index         # ADR 登记表 ↔ docs/adr/*.md ↔ decisions.md

# 改写公共热点文件（LEDGER.md / docs/memory/* / docs/PARKING_LOT.md）前先取锁（ADR-0028）
cargo run -p xtask -- guard acquire MEMORY.md --owner <会话级唯一标识> --intent "<要干什么>"
cargo run -p xtask -- guard status
cargo run -p xtask -- guard release MEMORY.md --owner <同上>
```

`xtask` 是**零第三方依赖**的只读护栏工具。它对未实现的子命令**显式返回失败**
（退出码 3）并指出归属卡号 —— 本项目不允许任何形式的静默失败。

CI：`.github/workflows/ci.yml`（三平台矩阵；**硬门禁 10 项**已上线 —— fmt / clippy / test / verify-schemas(#6) /
codegen --check(#7) / deny / build / hygiene / spike-deny(#8b) / doc-consistency(#12b)；另有 **7 项软门禁**标
`continue-on-error` 并注明启用卡号；#6/#7 的注入式负向验证在 `gate-negative` job，单测侧负向用例在
`xtask/src/{verify_schemas,codegen}.rs`）。

---

## 最近进展
> **TASK-480 Done（2026-12-29 Excel T2.2 wired runtime real crash/hang acceptance）**：8/8 人类在场真实 Excel/COM 场景全部通过（43.40s，最终 `EXCEL.EXE=0`、helper=0），修复 `capture_l1_anchor` 接线、跨域 fingerprint、abort 清理顺序、helper-kill guest stdin 写端持有和离线 drift 注入；PR #1211 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `22a1807f` / main CI `52428076941` success（10 success + 1 skipped，0 failed）；production surface 继续关闭。
> **TASK-479 Done（2026-12-28 automation closeout document relocation）**：`automation-rounds --run-date 2026-12-28` 被 `docs/automations/2026-12-28-holiday-chain-closeout.md` 阻断后，按 fail-closed 边界将该人工审计迁到 `docs/audits/2026-12-28-holiday-automation-chain-closeout.md`，并恢复 PR #1206 合并冲突覆盖的 holiday closeout LEDGER 行。automation operations 新增直属文件白名单规则；不修改 `xtask/src/automation_rounds.rs`、白名单、产品代码、依赖、schema 或公共 API；PR #1208 / merge `1286e7e7` / main CI `52241088196` success；合并后 `automation-rounds --run-date 2026-12-28` PASSED。
> **TASK-478 Done（2026-12-28 Excel T2.2 Windows wired composition root）**：新增 binary-private `excel_t22_runtime`，从显式 `ExcelSaveHelperConfig` 先构造 `WindowsRecoveryProvider`，再通过 `WindowsExcelT22CompositionRoot` 组合 concrete helper port/token source 与 `ExcelT22WritableHandlers`。startup/task-end/shutdown 复用同一 journal root、timeout 与 `journal_ids` 产生的 canonical 十进制 task/session；任一 recovery error 或非 clean receipt 都持续阻塞后续 open/write/task-end。新增私有 `--excel-t22-runtime-check`，执行 startup、空参数 handlers 的 typed 拒绝探针、无活动 session task-end 与 shutdown，全程不启动 helper/Excel/COM 且错误不回显私有参数；独立 review 首轮 1 P1 + 1 P2 + 1 P3 全部修复并复核 No findings；7 个 wired runtime 定向测试、2 个真实二进制 integration、agent-core lib 243 passed/1 ignored、fmt/clippy/arch 通过；PR #1206 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `0c0d0c0` / main CI `52225065109` attempt 1 success；真实 Excel/COM crash/hang 验收、ToolBus、`tools.json`、rollback recipe、assembly 与 production surface 继续关闭。
> **TASK-477 Done（2026-12-24 Excel T2.2 Windows concrete helper-port adapter）**：在 Windows binary composition root 新增真正私有 `excel_t22_windows` 模块，二进制根仅导出 `WindowsExcelT22CompositionRoot` 显式构造 facade；专用 worker 线程独占非 `Send` 的 `ExcelSaveHelperClient` 并实现 `ExcelT22HelperPort`，不增加 `unsafe impl Send`，也不把 concrete adapter 暴露进 Host 库 API。稳定 non-zero/domain-separated numeric journal ids、OS CSPRNG token source、closed selector/scalar/receipt/identity/phase 映射、固定阶段错误文本（保留 `ErrorCode`、不复制 PID/路径）、open 失败条件清理与 Drop join 已完成；`ExcelSaveHelperClient::terminate` 分阶段终止并 reap 自有 helper、保留早期 durable journals、所有终止/pipe-close 失败固定 `Fatal`，且仅在成功后释放 session/permit。独立 review 首轮 1 P1 + 3 P2 + 1 P3、复审 2 P2 与最终复核 1 P2 全部修复并确认 No findings（P0-P2）：adapter 移入私有 composition-root 模块、cleanup 失败固定 `Fatal`、helper-reaped/pipe-close 分阶段、pipe-close 错误码、黄金向量/257-byte/无会话命令分发补测。11 个 binary 定向测试、agent-core lib 243 passed/1 ignored、Windows client 14 / supervisor 5 / real helper binary 4、fmt/clippy 与 arch 通过；PR #1194 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `561a1027` / main CI `51541624119` attempt 1 success。functional assembly 接线、当前 wired runtime 真实 Excel/COM 验收、ToolBus、`tools.json`、rollback recipe、assembly 与 production surface 继续关闭。
> **TASK-476 Done（2026-12-23 agent-core Excel T2.2 writable registry / handlers）**：新增 production-private、doc-hidden `assistant-agent-core::excel_t22` 模块。注册表限制单 active writable session，token 由显式 CSPRNG source 注入并绑定 task/ToolBus/workbook/helper/Excel identity；两个 handler 独立校验 exact input、workbook 前后 SHA-256、4096-cell/256 KiB 边界、唯一匹配且未消费的 Runtime L1 anchor、helper receipt selectors/digests/shadow equality 与固定模型投影（不泄露 shadow id/path 或进程 identity）；receipt pre-digest 与 anchor 不一致时立即调用 helper rollback，task-end 仅在 helper disposition 与 recovery sweep 均 clean 后释放 anchor。22 个定向测试、agent-core 243 passed/1 ignored、no-run、fmt、clippy 与 arch 通过；独立 review 首轮 3 P1 + 3 P2 全部修复，复审 No findings（P0-P3）；PR #1181 checks 22/22 completed（21 success + 1 skipped，0 failed）/ merge `989f5b0` / main CI `51272070905` attempt 1 success（10 success + 1 skipped）；concrete helper adapter、binary assembly、ToolBus、`tools.json`、rollback recipe、assembly 与真实 Excel/COM 继续关闭。
> **TASK-475 Done（2026-12-22 Windows recovery provider v2 / D8 cleanup matrix）**：新增显式 `WindowsRecoveryProvider::new(journal_root, shadow_root)`、schema v2 phase-specific parser（saved receipt 与 closing/terminal disposition）、family identity/path/disposition 校验和 D8 cleanup matrix。`writing/saved` 与无 clean-control 证明的 early journal/全部 shadow 永不自动删除或 rollback；`closing/terminal` 只有 `none` + 空 shadow root，或 `committed/rolled_back` + receipt post/pre workbook digest + 对应 shadow 已不存在时才删除 journal。provider 永不删除 shadow，destructive action 前重读 journal，仅完整 identity 匹配的 Excel 可终止，失败保留证据并停止后续动作。本地 fmt、clippy `-D warnings`、recovery 45、lib save_helper 218、supervisor binary 33、client binary 3、helper binary 7、acceptance 4 passed/2 ignored 与 workspace no-run 通过；PR #1170 checks 11/11 success（run `50996683357`）/ merge `62cab99` / main CI `50998785297` attempt 2 success（10 success + 1 skipped，macOS attempt 1 runner queue cancel recovered by rerun）；production Host/ToolBus/assembly 与真实 Excel/COM 继续关闭。
> **TASK-474 Done（2026-12-22 Windows production Excel helper client/supervisor）**：新增 `crates/platform/windows` library-private supervisor 与 doc-hidden `ExcelSaveHelperClient`。配置层校验 helper/host 真实 PE、canonical 本地路径、仓库外/非 reparse/disjoint journal 与 shadow roots、workbook 不与 roots 重叠及 100..=30000 ms timeout；client 固定 12 参数 launch、CSPRNG pipe nonce/64-byte environment-only token、stdio null、`CREATE_NO_WINDOW`、真实 PID/FILETIME/path 身份、全 Host 单 active writable helper、单 in-flight request、唯一 request id/绝对 deadline 与严格 response/phase/Excel identity/receipt/range/digest 校验。spawn 后任意失败与 Drop 都终止并 reap 自有 helper tree，不按裸 PID 二次解析。真实 helper 集成测试验证 control-only `start_session -> heartbeat -> shutdown(control_closed)`、第二路在 spawn 前拒绝及 Drop 回收，不启动 Excel/COM。本地 fmt、clippy `-D warnings`、lib save_helper 202 passed、client binary 3 passed、supervisor binary 30 passed、helper binary 7 passed、acceptance 4 passed/2 ignored、workspace no-run、hygiene/card-check/docscan/refscan/check-ledger 与 diff-check 通过；PR #1168 checks 11/11 success（run `50969886025`）/ merge `371c05d` / main CI `50971777554` success（10 success + 1 skipped）；recovery provider v2/D8 矩阵留给 TASK-475，production ToolBus、`tools.json`、rollback recipe、assembly 与真实 Excel/COM 继续关闭。
> **TASK-473 Done（2026-12-18 Excel save-helper v2 control/journal 与 finalize_saved）**：私有 helper control/journal 升至 schema v2，新增 exact `finalize_saved`、`ShadowDisposition` 与 `save_attempted` latch；禁止 `Saved -> close` 和保存尝试后的 `Writing -> close`。真实 Windows runtime 验证 owned Excel identity、稳定 post digest 与 retained shadow evidence，调用 verified cleanup 后确认 shadow evidence 消失，并且只在 closing journal 发布成功后推进 `Closing(committed)`。本地 fmt、clippy、185 个库内 save_helper 测试、7 个 binary 测试、26 个 supervisor 测试、4 个非 ignored acceptance 测试（2 个真实 Excel 测试仍 ignored）、workspace no-run 与全部治理门禁通过；production Host/client/recovery、ToolBus、`tools.json`、rollback recipe、assembly 与真实 Excel/COM 仍保持关闭。 PR #1153 checks 22/22 completed (21 success + 1 skipped, 0 failed); merge 9b9381c; main CI 50756003889 success.
> **TASK-472 Done（2026-12-18 ADR-0121 acceptance）**：人类明确批准 ADR-0121；`0121-excel-t22-production-tool-host-client.md` 与 `docs/spec/excel-t22-production-tool-host-client.md` 已转 Accepted，ADR 登记表、`docs/memory/decisions.md`、`MEMORY.md` 规模表与 Stage 2/PLAN/README/LEDGER 同步。ADR 接受不授权 production 实现，`tools.json`、rollback recipe、ToolBus、assembly 与真实 Excel/COM 仍保持关闭。PR #1151 checks 22/22 completed（21 success + 1 skipped，0 failed），merge `b80df7b`，main CI `50742445627` success（10 success + 1 skipped，0 failed）。
> **TASK-471 Done（2026-12-18 Excel T2.2 production Tool and Host helper-client contract）**：Draft ADR-0121 与 Draft spec 冻结 `excel.workbook.open_writable` 和 `excel.range.write_and_save` 两个 Tool、Host 显式注入的 helper launcher/client、Runtime L1 anchor shadow 与 helper transaction shadow 分层、control/journal v2 `finalize_saved`/`shadow_disposition`/`save_attempted`，以及 saved/writing 必须保留 journal+shadow 且不自动 rollback 的 recovery 矩阵。`tools.json`、rollback recipe、ToolBus、assembly、产品代码、测试与依赖均未修改；Draft 等待人类裁决。PR #1149 checks 22/22 completed（21 success + 1 skipped，0 failed），merge `add8ecf`，main CI `50719529979` success（10 success + 1 skipped，0 failed）。
> **TASK-470 Done（2026-12-18 Excel production gate readiness audit）**：只读审计结论为 **NO-GO**；helper 私有测试与 TASK-469 正常单次/10 次 save/restore 通过，但 production Host 尚无 Excel `AdapterKind` / helper launcher-client，production CLI 未启用 recovery assembly，TASK-444 crash/hang 证据早于当前 runtime 且无仓库内可重复 harness，T2.2 模型可见 Tool 契约未定义，T2.1 `excel_t21` 仍为 test-only。`tools.json`、rollback recipe、ToolBus 与 assembly 保持空。PR #1147 checks 22/22 completed（21 success + 1 skipped，0 failed），merge `9153897`，post-merge main CI `50704040114` success（10 success + 1 skipped，0 failed）。
> **TASK-469 Done（2026-12-18 Excel save-helper real COM acceptance execution）**：人类在场真实执行仓库外 4900-byte 安全 fixture 的单次 1/1 与 10/10；每轮均出现 post-save digest 变化、rollback 精确恢复源 digest、6 个 journal、0 个 shadow、helper exit 0 与 `EXCEL.EXE=0`，最终源 digest 不变且 Excel/helper/sleeper 进程均为 0。本地 fmt、clippy、harness、workspace 与治理门禁通过；不改产品、测试、依赖或 production surface。PR #1145 checks 22/22 completed（21 success + 1 skipped，0 failed），merge `6298b28`，post-merge main CI `50246701887` success（10 success + 1 skipped，0 failed）。
> **TASK-468 Done（2026-12-18 Excel save-helper real acceptance harness）**：新增默认 ignored 的真实 helper 单次/10 次 scalar-save + rollback 验收驱动，核验认证 IPC、exact ADR-0120 receipt、稳定 digest、精确字节恢复、六个 journal 的 helper/Excel/request/response 同源绑定、shadow 清理、helper exit 与 `EXCEL.EXE=0`；普通测试验证 exact payload、配置失败与 receipt/journal drift，不启动 Excel。仅 test-only harness 与文档，不开放 production surface。PR #1142 checks 22/22 completed（21 success + 1 skipped，0 failed），merge `d6e428c`，post-merge main CI `50231134389` success（10 success + 1 skipped，0 failed）。
> **TASK-467 Done（2026-12-18 Orchestrator snapshot/status sync）**：按人类明确授权刷新 `MEMORY.md` §1 到 Stage 2 稳定事实源，并把 Stage 2 计划表中遗留的 `TASK-395 Ready/WIP` / `Ready` 状态标记更正为 `✅` / `Done`；不改任务正文、产品代码、测试、依赖、schema、公共 API、ADR/spec 或历史证据。PR #1140 checks 22/22 completed（21 success + 1 skipped，0 failed），merge `c7582001`，main CI `50204712153` success（10 success + 1 skipped）。
> **TASK-450 Done（2026-12-09 helper-owned writable open）**：`open_writable` request 只接受 `workbook_path`，Host-supplied identity 已被 exact schema 拒绝。helper binary 先完整校验本地 `.xlsx`，以无 delete-sharing 的文件 lease 锁住路径，再取得跨进程 mutex、加入 kill-on-close job，通过 doc-hidden runner bridge 创建 Excel并捕获 PID/FILETIME/path；先成功发布 `writing` journal，再返回同值 identity。journal/response/identity/内部 cleanup 失败均 fail-closed，cleanup incident 使用独立 exit code 6；control 15/15、owned-open 3/3、helper binary 6/6、handshake 5/5，平台包 252 passed / 8 ignored，workspace tests、fmt、clippy、deny 全部通过；独立复核无 P0-P2，PR #1020 checks 11/11，merge `81874e5`，main CI `48258373633` success。未启动真实 Excel，TASK-444 仍 Blocked。
> **TASK-448 Done（2026-12-09 automation model inheritance）**：ADR-0119 Accepted。新建 automation 时必须读取建立它的当前人类 thread 的 `model` 原值，并显式传给 `automation_update`；创建后逐字核对持久化 model。应用默认、`config.toml`、provider fallback、历史示例和猜测全部禁止；读取失败或不一致时 fail-closed。既有 automation 不被追溯修改。PR #1009 checks 11/11，merge `271f37b`，main CI `48217939661` success。
> **TASK-449 Done（2026-12-09 serde_derive remediation）**：`serde` / `serde_core` / `serde_derive` 从 `1.0.229` 升至 `1.0.230`。`cargo deny check`、fmt、clippy、workspace 587 tests 与 doctests 均通过；PR #1010 checks 11/11，merge `3eab1de`，main CI `48209368878` success。未修改版本范围、产品代码、测试断言或安全策略。
> **TASK-447 Done（2026-12-08 ADR-0118 acceptance）**：人类明确批准 ADR-0118。`open_writable` Accepted 契约现在只携带 workbook path；helper 自己创建/打开 Excel、捕获完整 identity、先持久化 `writing` journal，再返回带同一 identity 的 accepted response。Host 代建、手工 identity、PID-only 与进程差集推断继续禁止。`DRIFT-444-1` / `PL-121` 已裁决闭环，TASK-444 保持 Blocked；PR #1006 checks 11/11，merge `14b9c4c`，main CI `48012403614` success，下一步实现真实 helper-owned Excel open 后再做人类在场 crash 验收。
> **TASK-446 Done（2026-12-08 helper-owned Excel open identity）**：Draft ADR-0118 已提出并合并，提议 `open_writable` 请求只携带 workbook path；helper 自己创建/打开 Excel、从真实进程句柄捕获完整 identity、先持久化 `writing` journal，再返回带 `excel_identity` 的 accepted response。Host 代建、手工 identity、PID-only kill 与 scan-before/after 推断均明确拒绝。PR #1004 checks 11/11，merge `6d644d4`，main CI `48003934054` success；ADR 仍为 Draft，接受前不修改 Accepted spec/control payload，TASK-444 与 `PL-121` 保持 Blocked/Open。
> **TASK-444 Done（2026-12-10 helper-owned Excel crash acceptance）**：人类在场真实完成 Host kill/restart 与 helper crash。Host kill 后 helper/Excel=0、3 份 journal 保留，重启 Host 的 startup sweep 清理 Writing family；helper crash 后 Excel PID 成为真实 orphan，startup sweep 以 `identity_matched=true` 执行 `TerminatedProcessTree` 并清空 journal。Open 无 Excel identity 时按 fail-closed 保留 `TargetUnresponsive` incident；Close/Quit 均以 exit 5 有界结束并由 recovery 清除 journal。临时工作簿 SHA-256 前后不变且最终 `EXCEL.EXE=0`；PR #1050 checks 11/11，merge `b06da09`，main CI `48498006316` success。
> **TASK-451 Review（2026-12-14 scalar-save payload contract）**：新增 Draft ADR-0120，固定 `execute_scalar_save` 的 exact A1/named-range selector、blank/boolean/number/text scalar、4096-cell/256 KiB 边界与 save receipt；Accepted 前不修改 workflow spec、helper、COM、ToolBus、`tools.json`、rollback 或 assembly，等待人类审阅。
> **TASK-451 Done（2026-12-14 scalar-save payload contract）**：Draft ADR-0120 记录 closed `execute_scalar_save` selector/scalar payload、4096-cell/256 KiB 边界与 save receipt；PR #1075 checks 11/11，merge `4f5194f`，main CI `49188555279` success。ADR 仍为 Draft，production helper/COM/ToolBus/tools.json/rollback/assembly 未开放。
> **TASK-452 Review（2026-12-14 ADR-0120 review fixes）**：修正 Draft ADR-0120 的 metadata/range/file digest 分层、scoped named-range selector、COM 解析后 cell bound 复验、scalar readback、shadow equality、structured resolved range 与 `UserInteraction` 映射。ADR 仍为 Draft，等待人类裁决；production helper/COM/ToolBus/tools.json/rollback/assembly 未开放。
> **TASK-452 Done（2026-12-14 ADR-0120 review fixes）**：独立审查 P0=0；P1/P2 已修正并合入，包括 metadata/range/file digest 分层、scoped named-range selector、COM 解析后 cell bound 复验、scalar readback 校验、shadow recovery equality、structured resolved range 与 UserInteraction 投影。PR #1077 checks 11/11，merge `ecffd7a`，main CI `49202244697` success；ADR-0120 仍为 Draft。
> **TASK-453 Done（2026-12-14 ADR-0120 acceptance）**：人类明确批准 ADR-0120；正式文件已转 Accepted，workflow spec 已同步 scoped scalar-save payload、layered receipt、shadow/readback/fingerprint 与 failure projection。PR #1079 checks 11/11，merge `a382f5e`，main CI `49219381094` success；production helper/COM/ToolBus/tools.json/rollback/assembly 仍保持关闭。
> **TASK-454 Done（2026-12-14 scalar-save payload parser）**：private helper control 已把 `execute_scalar_save` 从 generic `Other` 收到 exact typed payload；A1/named-range scope、1-based bounds、4096-cell、finite number、bounded non-formula text 与 session path 绑定均有专项测试。PR #1081 checks 11/11，merge `d53738a`，main CI `49227996082` success；尚未解析真实 named range，不执行 COM/save/shadow/receipt，production surface 零变化。
> **TASK-455 Done（2026-12-14 scalar-save execution gate）**：新增 private `ScalarSaveExecutor` 门。实际 helper 暂时注入 `UnavailableScalarSaveExecutor`，合法 `execute_scalar_save` 返回 `CapabilityMissing`，保持 `writing` phase、journal 与 request-id 窗口不变；fake success 才允许进入 `saved`。PR #1083 checks 11/11，merge `4322258`，main CI `49236333370` success；真实 COM/save/readback/digest/shadow/receipt 仍未实现。
> **TASK-456 Done（2026-12-15 scoped save-helper range resolution）**：`ExcelComRunner` 新增 doc-hidden bridge，支持 A1 与带 scope named range 的 exact COM 解析，返回 canonical worksheet、`$A$1`/`$A$1:$B$2`、实际 bounds 与 `<=4096` cell count；single-area 与 stale/foreign handle fail-closed。PR #1098 checks 11/11，merge `2b213f4`，main CI `49443624756` success；不写 Value2、不 Save、不做 shadow/digest/receipt 或模型可见 Tool。
> **TASK-457 Done（2026-12-15 save-helper shadow and stable file digest evidence）**：新增 doc-hidden helper 私有 shadow store，在显式本地空 root 下捕获 `<=32 MiB` canonical `.xlsx` 影子副本，强制 8 active/字节预算、create-new/sync 发布、确定性 `shadow_id`、路径无关 evidence/错误、失败发布计数且永不 verified、request-id 证据绑定与 `shadow_file_sha256 == pre_file_sha256` 回读验证；失败不自动删除，显式 `cleanup_verified` 复验 digest 后清理。`read_stable_workbook_file_sha256` 在 `(0,3s]` 内要求连续两次有界读取一致，入口与后续 transient missing/locked/empty 均循环重试，持续漂移/超时返回 `TargetUnresponsive`。PR #1100 checks 11/11，merge `2653659`，main CI `49460741737` success；不接 COM/Save/readback/fingerprint/receipt/journal/rollback/executor/ToolBus/tools.json 或 production surface。
> **TASK-458 Done（2026-12-15 save-helper scalar write and Save bridge）**：新增 doc-hidden closed scalar 写入桥：输入在入队前校验，worker 重新解析 exact selector 并要求 live resolved range 与 expected 完全一致，然后写 `Range.Value2`、调用 `Application.Calculate`、回读 row-major `Value2`/`Formula`；readback 强制 mode、shape、cell count 与 canonical address 一致。独立 `save_workbook_for_save_helper` 只执行窄 Save，write 命令不隐式 Save；stale/foreign handle 与 invalid selector/scalar 在 backend 前 fail-closed。PR #1102 checks 11/11（push 与 pull_request 两次 CI），merge `97239c8`，main CI `49480787982` attempt 2 success（macOS runner 编译期 `.d` 写入 `os error 22`，重跑通过）。不创建 shadow、不计算 digest/fingerprint、不写 receipt/journal、不装配 executor 或开放 production surface。
> **TASK-459 Done（2026-12-16 save-helper scalar-save executor orchestration）**：新增 doc-hidden `ExcelSaveHelperScalarSaveRequest` / backend 端口 / `ExcelSaveHelperScalarSaveReceipt` 与 `execute_save_helper_scalar_save`，按 ADR-0120 顺序串联 identity、range、pre metadata fingerprint、真实 shadow capture、closed scalar write/Calculate/Value2+Formula 回读、精确 scalar 校验、独立 Save、stable post-save digest、post fingerprint、retained shadow 复验与 timestamp；canonical row-major digest 强制 shape/mode/坐标并使用 `sha256:<64hex>`，receipt 不含 cell 正文或 shadow 物理路径。PR #1114 checks 11/11（push `49700982320` 与 pull_request `49701028687`），merge `504f3c8`，main CI `49703259028` success；未接 ControlSession/server/binary/COM/JSON/journal/rollback 或 production surface。
> **TASK-460 Done（2026-12-16 save-helper COM runner scalar-save backend）**：新增 doc-hidden `ExcelComRunnerSaveHelperScalarSaveBackend` 与 `execute_save_helper_scalar_save_for_helper`，把 TASK-459 backend 端口映射到现有 worker 命令，并在首个 runner 命令前校验 request/handle canonical path；fake COM + 真实临时 workbook/shadow 8 项入口测试覆盖 ADR-0120 顺序、path mismatch、stale/foreign handle、invalid request/timeout、write/Save/post-digest 失败及 receipt 不泄露 cell 正文或 shadow root。PR #1116 checks 22/22（runs `49712060373`、`49712088431`），merge `8cf39b9`，main CI `49713884153` success；未接 ControlSession/server/helper binary/CLI/JSON/journal、真实 Excel 或 production surface。
> **TASK-461 Done（2026-12-16 save-helper receipt JSON and journal/response binding）**：新增 doc-hidden exact receipt JSON encoder 与 request-bound validator；校验 request id/path、selector/scalar、worksheet/scope、canonical A1+metrics、fingerprint/shadow、bounded names 与 helper time。校验后保存单一 typed `ValidatedSaveReceipt`，`saved` journal 与 accepted response 由该 typed 源确定性渲染；真实 `assistant-ipc` payload 的全字段等价测试比较 response `save_receipt` 与 journal encoder，覆盖 A1 name/ordinal、named workbook/worksheet 与无 receipt，且不触碰 `handle_discipline` 禁词；`DRIFT-461-1` 记录与自拟 single-`JsonValue` 规则的收敛。独立复审首轮 P3（等价覆盖不足、DRIFT 模板缺项）已修复，复核 No findings（P0–P3）；PR #1118 checks 22/22 completed（runs `49739366010`、`49739375648`；21 success + 1 skipped），merge `506fe5b`，main CI `49741545699` success；未接真实 executor/CLI/shadow-root/production surface。
> **TASK-462 Done（2026-12-16 Windows process-tree sleeper fixture）**：新增纯 Rust `assistant-test-sleeper` 测试二进制，根进程自启直接子进程、保持存活并可选发布子 PID；三处 recovery/watchdog/supervisor 夹具移除 PowerShell→cmd→ping 与系统 sleep 工具，后代只按项目 sleeper 映像识别；Drop 兜底终止整棵树并等待根/后代 PID 消失，清理只用预捕获完整 identity、不按裸 PID 二次解析。4 组定向用例在单线程与 8 线程下各 50 轮（共 400 轮）全绿，System `Application Popup` 26 基线保持 5→5，无残留 `PING.EXE`/sleeper 进程及夹具临时路径；有界发现逻辑覆盖 `deps` 与 CI `build/<package>/<hash>/out` 产物布局。PR #1120 checks 22/22 completed（21 success + 1 skipped；runs `49773982560` / `49773996237`），merge `c49630dbc740f2ec4760ae97356b080cce376eee`，main CI `49779847058` success（10 success + 1 skipped）；不改依赖、生产实现、schema 或公共 API。
> **TASK-463 Done（2026-12-17 Excel save-helper runtime wiring）**：真实 helper runtime 以单一对象同时实现 open/scalar-save，共享 `ExcelComRunner`、workbook handle、mutex、kill-on-close job 与 shadow store；open/save 均在 COM 前拒绝非 canonical 路径，scalar-save 校验 control/owned identity 后转 TASK-459 request、执行 TASK-460 backend 与 3 秒稳定 digest，再由 TASK-461 encoder 返回 exact receipt JSON。CLI/supervisor 固定 12 参数并新增 `--shadow-root` 的 raw+canonical 本地路径、映射盘/reparse/UNC 与 journal overlap 校验，store 打开后复查一次；旧兼容入口保留 `UnavailableScalarSaveExecutor`。package/workspace 测试、三平台 clippy、fmt、六项治理门禁与独立复审最终 `No findings（P0–P3）` 通过；PR #1122 checks 22/22 completed（21 success + 1 skipped；push `49953219263` / pull_request `49953252989`），merge `d66b3260bd6a0bc1480150fda86da533bbe6eb9d`，main CI `49955390076` success（10 success + 1 skipped）；不启动真实 Excel，production `tools.json`/ToolBus、rollback 与 assembly 继续关闭。
> **TASK-464 Done（2026-12-17 Excel save-helper rollback core）**：私有 shadow store 增加 request/canonical path/digest/shadow 绑定复验与原子恢复；恢复使用同目录 create-new/synced temp、原目标 backup、hard-link publish 与 readback digest 校验，任何回退删除前复核目标仍为本次发布的 pre digest，用户漂移时保留 target/backup/shadow，hard-link 不可用时改用 create-new copy 且目标重现不覆盖；仅恢复 digest 精确匹配 pre 后调用 `cleanup_verified`。doc-hidden `execute_save_helper_rollback` 固定 identity → post metadata fingerprint → 稳定 post file digest → shadow/target 预复验 → close → 再验 post digest → 原子恢复 → verified cleanup；`rollback` payload 在 runtime 未接线时返回 `CapabilityMissing` 且不推进 phase/journal。专项 15 passed、package 362 passed/8 ignored、workspace、三平台 clippy、fmt 与六项治理门禁通过；独立复审最终 `No findings（P0–P3）`；PR #1124 final checks 22/22 completed（21 success + 1 skipped；push `49972511039` / pull_request `49972517520`），merge `601fb2d` / main CI `49974329572` success（10 success + 1 skipped）；不启动真实 Excel/COM，真实 COM rollback backend/ControlSession/binary 接线与 production surface 仍关闭。
> **TASK-465 Done（2026-12-17 Excel save-helper COM rollback backend）**：新增 doc-hidden `ExcelComRunnerSaveHelperRollbackBackend`，绑定现有 owned runner/workbook slots 与 canonical path；前置 path/ownership/fingerprint 失败不消费 slots 且在 close 前 typed fail-closed；`close_for_rollback` 取出槽位，无论 `close_workbook` 成败都执行 bounded `shutdown`，保留主错误，双失败合成 `Fatal`，close/shutdown 任一失败置 cleanup incident。真实临时 workbook/shadow + fake COM 8 项后端测试覆盖成功恢复与 slots 消费、path mismatch、缺槽位、ownership/fingerprint 失败、close 单/双失败与 quit 失败证据保留；专项 23 passed、package 370 passed/8 ignored、workspace、三平台 clippy、fmt 与六项治理门禁通过；PR #1126 checks 22/22 completed（21 success + 1 skipped；push `49990994104` 首轮既有 binary identity flake 经 job-only rerun 成功 / pull_request `49991023261`），merge `3634ea3` / main CI `49993871978` success（10 success + 1 skipped）；未接 ControlSession/runtime/binary、未启动真实 Excel/COM，production surface 继续关闭。
> **TASK-443 Done（2026-12-08 Host recovery coordinator）**：新增 Host-owned provider erasure、startup/task-end/shutdown 编排与一次性 task recovery gate；recovery-enabled Host 的旧 `release_task`/`shutdown` 显式拒绝绕过。recovery 4/4、assembly 2/2、production ordering 1/1、agent-core 221 passed / 1 ignored、workspace/clippy/arch/deny/coverage/docs/governance 全绿；PR #1000 checks 22（21 success + 1 skipped），merge `0ce15f9`，main CI `47978874289` success。真实 Host/helper crash acceptance 仍归 TASK-444。
> **TASK-442 Done（2026-12-08 Windows recovery provider adapter）**：Windows private `WindowsRecoveryProvider` 完成 family/TaskEnd/expired-deadline recovery、identity-gated direct process-tree termination 与稳定 receipt；provider 12/12、platform 252 passed / 8 ignored、workspace tests/clippy/deny/coverage/governance 全绿；PR #993 checks 22（21 success + 1 skipped），merge `524da38`，main CI `47965698162` success。仍不接 Host、ToolBus、rollback、assembly、Excel/COM 或 production surface。
> **TASK-445 Done（2026-12-08 serde_json RustSec remediation）**：人类授权后仅更新 `Cargo.lock`，`serde_json 1.0.151 -> 1.0.157`，清除 RUSTSEC-2026-0649/0650；PR #998 checks 22（21 success + 1 skipped），merge `0b466fb`，main CI `47959151017` success。阻塞的 2026-12-07 五槽 evidence 由此恢复并统一收口。
> **TASK-441 Done（2026-12-07 platform recovery provider contract）**：platform-api 新增应用中立的 `RecoveryProvider` 与 bounded request/receipt/journal/issue/action；constructor 强制 absolute journal root、8-family 上限、duplicate 检测、identity/action 与 remaining-file 一致性。recovery 专项 6/6、platform-api tests/doctest 全绿、crate coverage 95.86%（recovery 100%）、workspace/fmt/clippy/arch/deny 与全部 docs/governance gates 通过；PR #991 checks 22（21 success + 1 skipped），merge `a0f2c94`，main CI `47767432275` success。Windows adapter、Host wiring、Excel/COM 与 production surface 继续关闭。
> **ADR-0117 Accepted（2026-12-07 human decision）**：人类明确接受 production recovery boundary；workflow spec 的 `RecoveryProvider`、显式 journal root、startup/task-end/shutdown 顺序和稳定 incident 映射现已生效。TASK-441 进入 Ready，只实现 platform-api trait/data 与 fake contract tests；Windows adapter、Host coordinator、真实 crash acceptance 和 production surface 继续关闭。
> **TASK-440 Done（2026-12-07 ADR-0117 Proposed recovery boundary）**：新增应用中立的 `RecoveryProvider` 契约、显式 journal-root 注入、startup/task-end/shutdown 调用顺序、稳定 incident 映射与 Windows private recovery 规则；workflow spec 澄清明确标记为 Proposed，ADR 接受前不生效。后续固定拆为 TASK-441 trait/fake、TASK-442 Windows adapter、TASK-443 Host coordinator、TASK-444 真实验收。文档门禁全绿；PR #988 checks 11/11，merge `68e4586`，main CI `47752238408` success。ADR-0117 仍待人类接受，production surface 继续 NO-GO。
> **TASK-439 Done（2026-12-07 production recovery wiring audit）**：只读确认六个结构缺口：supervisor 仅 integration-test include、platform API 无 recovery trait、assembly 无 provider、`release_task` 无 recovery hook、startup/shutdown 无 sweep、无真实 Host crash acceptance。推荐 narrow platform trait + Host-owned coordinator；冻结 ADR-0117 十项契约、五卡拆分和 production stop conditions。文档门禁全绿；PR #986 checks 22（21 success + 1 skipped），merge `b7546ff`，main CI `47745342935` success。仍是 docs-only，production recovery wiring 继续 NO-GO。
> **TASK-438 Done（2026-12-07 recovery process-tree termination）**：identity 匹配后由固定 PowerShell harness 执行 `taskkill /T /F`，并保留 5000 ms WaitForExit。真实 PowerShell/cmd 双进程树测试验证根与已知子 PID 都消失；stale identity 与 helper-live decision 下两者都保持运行。recovery termination 专项 2/2、platform 216 passed / 8 ignored、supervisor 20/20、workspace/fmt/clippy/治理/deny 全绿；PR #984 checks 22（21 success + 1 skipped；Windows helper identity flake 重跑成功），merge `950bbb8`，main CI `47736916059` success。未启动真实 Excel/COM；production wiring 仍待后续。
> **TASK-437 Done（2026-12-04 recovery termination executor）**：test-only recovery 仅在 `TerminateExcel` decision 下终止目标；固定 PowerShell/.NET harness 从同一个 Process 对象重读 StartTime 与 MainModule path，完整匹配后 Kill 并以 5000 ms WaitForExit 验证。stale identity 与 helper-live decision 均拒绝且保持目标运行；受控子进程全部 kill/reap。专项 2/2、platform 216 passed / 8 ignored、supervisor 20/20、workspace/fmt/clippy/治理/deny 全绿；PR #981 checks 22（21 success + 1 skipped），merge `c369d6c`，main CI `47290102959` success。未启动真实 Excel/COM；production wiring 与 Excel 后代树清理仍待后续。
> **TASK-436 Done（2026-12-04 crash-before-clean-shutdown negative test）**：真实 helper 在 `start_session` 后、`shutdown` 前被强制终止并完成 reap；真实 starting/open journal 保留、terminal 不存在，无 `control_closed` 时 cleanup fail-closed。recovery 仅对 matching Excel identity 选择 `TerminateExcel`，identity 缺失选择 `Incident`。crash 专项 1/1、platform 216 passed / 8 ignored、supervisor 18/18、workspace/fmt/clippy/治理/deny 全绿；PR #978 checks 22（21 success + 1 skipped），merge `8abed94`，main CI `47275901607` success。未启动真实 Excel/COM；实际 Excel 终止执行器仍待后续。
> **TASK-435 Done（2026-12-04 clean-control journal cleanup）**：test-only recovery supervisor 仅在关联 `control_closed` 已收到、helper 完整身份已退出、Excel identity 为 null，且恰好一组 starting/open journal 的 request/task/session/helper/pipe 身份全部匹配时逐文件删除；foreign/later journal 与部分删除失败均 fail-closed。cleanup 专项 5/5、platform 216 passed / 8 ignored、supervisor binary 17/17、workspace/fmt/clippy/治理/deny 全绿；PR #974 checks 22（21 success + 1 skipped），merge `e61f62f`，main CI `47255590283` success。crash-before-clean-shutdown 负测留给后续卡。
> **TASK-434 Done（2026-12-03 real helper local-control loop）**：真实 binary 在认证 NamedPipe 上完成 `start_session -> heartbeat -> shutdown`，返回关联的 `control_closed`，保留 starting/open journal 并成功退出；supervisor launch 同步传递 journal root。binary 6/6、supervisor 12/12、platform 216 passed / 8 ignored；PR #963 checks 22（21 success + 1 skipped），merge `7a10442`，main CI `47064415933` success。
> **TASK-433 Done（2026-12-03 control-only shutdown state）**：人类批准 ADR-0116 后，`ControlSession` 已增加不可重置的 `open_writable_attempted` latch；仅 `open + null Excel identity + never attempted` 可返回 control-only 关闭信号，不发布 terminal、不删除 early journal，后续请求 fail-closed。专项 10/10、platform 216 passed / 8 ignored、workspace/doctest、fmt/clippy 与治理门禁通过；PR #960 checks 22（21 success + 1 skipped），merge `59bc83b`，main CI `47045042852` success。
> **TASK-432 Done（2026-12-03 pin-project-lite yanked remediation）**：`cargo deny` 检出 `pin-project-lite 0.2.17` yanked，阻塞 TASK-431 PR #956。使用 `cargo update -p pin-project-lite --precise 0.2.19` 仅更新锁文件版本/checksum；传递链仍覆盖 `zbus` / `futures-util` / `tokio` / `rmcp`，`cargo deny` 四类检查恢复全绿。PR #957 checks 11/11（既有 helper identity flake 经重跑通过），merge `78be653`，main CI `47018724257` success。未改 `Cargo.toml`、产品代码、测试断言、schema/API/ErrorCode 或 TASK-431 契约。
> **TASK-431 Done（2026-12-03 control-only helper shutdown contract）**：源码审计确认 ADR-0115 D7 的三步 helper 烟测与 ADR-0114 D3 的 `terminal` 完整 Excel identity 要求冲突，当前 control/contract state machine 又只允许 `closing -> shutdown -> terminal`，已登记 `DRIFT-431-1`。ADR-0116 Proposed 只允许 `open + excel_identity=null + open_writable_attempted=false` 的 control-only clean shutdown；不伪造 terminal，helper 只返回 `control_closed` 并退出，不删除 journal；post-exit supervisor/recovery 在 helper exited + identity match 后清理，部分删除只报 Incident。PR #956 checks 11/11，merge `1218a2a`，main CI `47028164722` success。本卡不改 `crates/**`、workflow spec、公共 API/schema/ErrorCode、依赖或 production surface。
> **TASK-430 Done（2026-12-02 helper local-control IPC carrier）**：ADR-0115 经人类批准转为 Accepted，并机械修正 capability ID 为 schema 允许的两段式 `local_control.excel_save_helper_v1`。`assistant-ipc` 新增封闭 `LocalControlChannel::ExcelSaveHelperV1`、严格 `LocalControlRequest/Response`、1..=64 bytes ASCII request ID、UTF-8 JSON object/256 KiB payload、验证完成后的双边 capability 门、request 仅 client→server、response 仅 server→client，以及最多 16 个 pending request 的关联校验。独立 review 的 handshake-readiness P2 已修复并复审 no P0-P2；PR #954 checks 11/11，merge `c76ef82`，main CI `46837405492` success。未实现 dispatcher、helper control loop、Excel/COM save、ToolBus/tools.json/rollback/assembly。
> **TASK-429 Done（2026-12-02 helper local-control IPC audit）**：源码级矩阵确认现有 magic/CRC32、一次性 token、peer-image 白名单和 NamedPipe 可复用，但 `WireMessage` 没有 helper 私有控制载荷；`RequestMessage` 强绑定 `ToolEnvelope`，UI 信封也不能复用。ADR-0115 Proposed 经 `local_control.excel_save_helper.v1` capability 协商后启用封闭 `LocalControlRequest/Response`、唯一初始 channel `excel_save_helper_v1`、唯一 `request_id`/UTF-8 object/256 KiB 边界，并拒绝 raw transport 与任意 JSON 隧道。独立 review 2 P2 已修复，PR #952 checks 11/11，merge `ecc04e7`，main CI `46807650957` attempt 2 success（attempt 1 helper identity flake）。ADR 接受前不改 `crates/**` 或 production surface。
> **TASK-428 Done（2026-12-02 process-watchdog test stability）**：`ControlledChildTree` 改用 `cmd.exe /D /Q /C "ping.exe -n 60 127.0.0.1 >nul"` 的真实直接父子树，消除 PowerShell `Start-Process` 派生竞态；两个精确用例分别通过，`test_windows_watchdog_` 并发循环 50/50，platform lib 213 passed / 8 ignored，workspace/doctest、fmt、clippy 与治理门禁通过。独立 review `no P0-P2`，PR #950 checks 11/11，merge `fc9a4de`，post-merge main CI `46796652524` success。未改 production watchdog、公共 API/schema/依赖或 production surface。
> **TASK-427 Done（2026-12-01 phase-specific identity journal）**：按优化项 A 裁决 `DRIFT-426-1`，新增 ADR-0114：单一 journal family，`request_id` / `workbook_path` 全阶段必填，`excel_identity` 仅 `starting/open` 可为 `null`；`writing/saved/closing/terminal` 必须完整。null identity 恢复永不 kill，helper live 等待、否则 incident。control 专项 7/7、recovery 专项 5/5，platform lib 213 passed / 8 ignored；独立审查 `no P0-P2`，PR #933 checks 11/11，merge `b6f7734`，main CI `46593980183` success。production control loop、COM save 与 Tool surface 仍关闭。
> **TASK-426 Done（2026-11-30 contract audit）**：机器审计确认 TASK-424 control journal 的 `excel_identity` / `workbook_path` 计数为 `0/0`，TASK-425 recovery parser 对两者均有 exact-field 要求；同时 `start_session` 在 Excel 尚未创建时发布 `starting/open`。登记 `DRIFT-426-1`，未改产品代码、公共 API/schema/依赖或 production surface。PR #923 merge `c9d7fa1`，main CI `46518750687` success。

- **2026-12-01 TASK-425 Done**: test-only helper Host launch/recovery supervisor; PR #915 checks 11/11, merge `b13b74d`, main CI `46454516318` success.

**2026-11-30 TASK-424 Done（Excel T2.2 helper control envelope and phase journal）**：新增 test-only、private 的 schema v1 control envelope，使用仓库既有有界 JSON parser 校验 exact field set、七个封闭 message kind、禁止 operation、request/task/session/deadline、helper identity 与 256 KiB payload；`start_session` 必须匹配受信 IPC peer identity，后续任何 schema/task/session/helper 漂移均 fail-closed。journal 在内存相位提交前按 create-new + write + fsync 发布 `starting/open/writing/saved/closing/terminal`，每 session 8 文件硬上限，失败不推进相位或消费 request id。6 个专项测试、platform lib 212 passed / 8 ignored、workspace/doctest、fmt/clippy、Linux/macOS target clippy、77.88% coverage 与 90 Node + 5 Vitest UI tests 通过。PR #907 checks 11/11，merge `5c465a3`，main CI `46392690152` success；production control loop、Host launch/recovery、Excel/COM save、ToolBus/tools.json/rollback/assembly 仍未实现。

**2026-11-27 TASK-416 Done（automation round delivery and cadence）**：将 round 文件设为每个 automation prompt 的硬交付物，要求创建后核对 `automation.toml` 并在 final 记录 `round_file / round_pr / round_merge / round_main_ci`；未落地 round 时禁止自删。根据最后两批十个槽位的 169.8 分钟最大 runtime 与 202.7 分钟最大 planned-to-final，建议五槽使用 3h30 间隔，不改变 ADR-0046 的 2h 下限。清理 `~/.codex/automations` 两个无 `automation.toml` 的孤儿目录，保留 `.run-jitter-salt` 与 `human-session-reset.v1`。PR #890 已合并，main CI `45926038066` failed-job rerun 后 success。
**2026-11-27 TASK-417 Done（stabilize Excel worker reap deadline test）**：测试 worker 现在等待 release channel，主线程先验证 1 ms join deadline 返回 `Fatal`，再放行并等待 done channel；原测试断言未被弱化，固定 sleep 已移除。full-path 定向 50/50、platform lib 196 passed / 8 ignored、workspace/doctest、fmt 与 clippy 通过。PR #891 merge `16fa002`，main CI `45928771460` success。
**2026-11-27 TASK-418 Done（Excel T2.2 private task-end transaction owner）**：新增 test-only owner，保证同一任务最多一笔 active scalar file transaction；closing/terminal 拒绝新写入，committed close 释放 anchor 并清理 owned shadow，rollback close 在 saved-file digest 通过后恢复并清理。专项 3 passed、Excel 域 113 passed / 1 ignored、workspace/doctest、fmt、clippy、文档门禁通过。PR #894 merge `0aa7494`，main CI `45936224728` success；production save caller 与 Host helper 仍未实现。
**2026-11-27 TASK-419 Done（Excel T2.2 private task-end owner failure paths）**：owner failure paths 增加到 6 个专项测试；重复 execute 保留原 receipt，rollback failure 保留 anchor/shadow，cleanup failure 不进入 terminal。Excel 域 116 passed / 1 ignored、workspace/doctest、fmt/clippy 与文档门禁通过。PR #896 merge `b1b6421`，main CI `45945832033` failed-job rerun 后 success。
**2026-11-27 TASK-420 Done（Excel T2.2 production save and crash-recovery boundary）**：新增 production save / Host 崩溃恢复边界审计，明确当前 NO-GO；同进程 caller、独立 helper process 和保持 private 三方案已比较。推荐 helper process 作为长期方案，但必须先完成 ADR/spec 决策；PR #898 merge `e28b7a5`，main CI `45955451798` success。
**2026-11-30 TASK-421 Done（Excel T2.2 production save helper contract）**：新增 ADR-0113 Proposed 与 Draft workflow spec，定义独立 helper process、本地认证 IPC、helper/Excel 完整 identity、bounded journal、save/rollback 状态机和 Host/helper crash recovery；ADR 登记表回填 0113，下一编号 0114。该卡只完成契约提案，ADR/spec 仍需人类批准，helper/IPC/COM save/ToolBus/tools.json/rollback/assembly 未实现且 production surface 保持 NO-GO。PR #900 merge `f843486`，main CI `46338736861` success。
**2026-11-30 ADR-0113 Accepted（Excel T2.2 production save helper contract）**：人类批准独立 helper process 边界；ADR-0113 与 workflow spec 同步由 Proposed/Draft 转为 Accepted。该状态只解锁后续 helper 实现卡，不表示 helper、IPC、COM save、ToolBus、rollback、assembly 或真实崩溃验收已经完成；production Excel surface 继续 NO-GO 直到 D6 全部满足。
**2026-11-30 TASK-423 Done（Excel T2.2 helper process handshake）**：新增独立 helper executable 和私有 handshake server，只接受固定 pipe/token-env/host-image/timeout 参数，复用 `assistant-ipc` 的 NamedPipe、CRC framing、协议版本、token 与 deadline；客户端 image 白名单在认证握手前 fail-closed。真实库内进程测试与 actual binary 测试均捕获 PID、creation FILETIME、executable path，并覆盖错误 Host/token、accept timeout、10 组参数边界及稳定 4/5 退出码。PR #905 checks 22（21 success + 1 skipped），merge `9a719f8` / main CI `46377225721` success；production helper 控制消息、COM/Excel、journal、save/rollback、ToolBus/tools.json/assembly 仍未实现。

**2026-11-30 TASK-422 Done（Excel T2.2 save-helper contract model）**：在 `assistant-platform-windows` 内新增 test-only 契约模型，覆盖封闭消息集、禁止 operation、start-session 绑定的 schema/task/session/helper identity、受信 request TTL、字面值 256 KiB payload、六相位状态机、request-id 去重、helper/Excel identity、journal deadline 与 Host/helper recovery 判定；独立 review 最终 no P0-P2。专项 5 passed、platform lib 201 passed / 8 ignored、workspace/doctest、fmt/clippy 与治理门禁全绿；PR #903 checks 22（21 success + 1 skipped），merge `986ce78` / main CI `46364477471` success。production helper、NamedPipe、COM save、ToolBus/tools.json/rollback/assembly 仍未实现。
**2026-11-27 TASK-415 Done（Excel T2.2 L1 scalar file-transaction coordinator）**：新增 test-only scalar 文件事务组合入口，非法输入在 anchor/shadow 捕获前失败；合法输入复用 anchor、write/recalculate、`.Value2/.Formula` 双读和 post-fingerprint，再返回可回滚 receipt。回滚同时要求 post-fingerprint 与 saved-file digest，成功恢复原 digest 后释放 anchor；用户 drift、重复回滚、capture/write failure 均显式失败，且 cleanup 收敛有专项测试。专项 7 passed，Excel 域 110 passed / 1 ignored，workspace/doctest、Clippy、hygiene、schema/codegen/arch/doc gates、deny 与 77.96% coverage 全绿；独立 review no P0-P2。PR #887 checks 22（21 success + 1 skipped），merge `e91ecdf` / main CI `45884850506` success；production tools/ToolBus/rollback/assembly、schema、公共 API 与依赖零改动，未启动真实 Excel/COM/GUI。
**2026-11-26 TASK-414 Done（Excel T2.2 L1 file shadow-copy port）**：新增 test-only 文件影子端口，以仓库外 owned root 保存有界 workbook 字节；create-new 发布、SHA-256 绑定、staged target post-write digest 校验、no-replace hard-link 恢复与 target/backup evidence retention 全部覆盖。恢复前复用 anchor pre/post fingerprint 冲突门，物理发布失败会回收内存 anchor；target 竞态重现时保留双现场并保持 `UserInteraction`，不被组合为 `Fatal`。专项 13 passed，Excel 域 103 passed / 1 ignored，workspace/doctest、Clippy、hygiene、schema/codegen/arch/doc gates 与 deny 全绿；独立 review 最终 no P0-P2。PR #884 checks 22（21 success + 1 skipped），merge `8f2bb74` / main CI `45870164073` success；production tools/ToolBus/rollback/assembly、schema、公共 API 与依赖零改动，未启动真实 Excel/COM/GUI。
**2026-11-26 TASK-413 Done（Excel T2.1 private task-end shutdown convergence）**：新增私有 `running -> closing -> terminal` 生命周期门；open 的最终 lifecycle 校验与 session 注册在同一 registry mutex 内线性化，upstream shutdown 不能逃逸出新 session。全部 active session 先转 closing，workbook close 成功才释放对应容量，runner 整体收敛后才清理剩余证据。platform runtime 将 runner 放入独立 mutex，shutdown 在阻塞 cleanup 前发布 closing 并释放 runtime-state mutex；runner lock/poison、close 或 shutdown 失败均保留 mapping 并收敛 terminal。`UserInteraction` 保持、结构失败映射 `Fatal`。lifecycle 专项 6 passed，platform runtime 12 passed / 1 ignored，Excel 域 88 passed / 1 ignored，workspace tests/doctest、Clippy、hygiene、schema/codegen/arch/doc gates 与 deny 全绿；独立 review 首轮 P1/P2/P3 全部关闭，复审 no P0-P2。PR #882 checks 22（21 success + 1 skipped），merge `58ceb69` / main CI `45845203826` attempt 2 success；无 production tools/ToolBus/rollback/assembly、schema、公共 API 或依赖变更。
**2026-11-26 TASK-412 Done（Excel T2.2 platform-private watchdog）**：Windows platform crate 新增独立 watchdog 线程与 authority-gated force termination；arm 时立即完整 identity capture，随后 50 ms 周期刷新 tracked descendants，Quit/force 收敛要求整棵 tree 退出。终止只使用完整 PID + creation FILETIME + executable path，先关闭新调用并持有有界后代 handles，再在 `TerminateProcess` 前从同一 handle 复核 identity；snapshot-time FILETIME ceiling 拒绝 snapshot 后复用 PID。monitor error 在当前 armed lifetime sticky，Converge/Force 在 capture 不完整时始终 Fatal 且保留 journal；startup timeout 的 JoinHandle 转入最多 1 个 bounded quarantine reaper。新增 fake 状态机/周期 capture/sticky error/startup reaper 测试、stale identity 不 kill 与隐藏受控子进程树 root+descendant reap 测试；Windows crate 196 passed / 8 ignored，workspace/doctest、host/Linux/macOS Clippy 全绿，最终独立 review no P0-P2。PR #880 checks 22（21 success + 1 skipped），merge `0571dce` / main CI `45823476783` success。production Tool/runtime 与 Host 崩溃 helper process 仍不在范围。
**2026-11-26 TASK-411 Done（Excel T2.2 platform-private ownership journal）**：在 Windows platform crate 内实现 schema v1、有界私有的 durable journal；`.tmp + create_new + write_all + sync_all + MoveFileExW(no replace)` 原子发布，目标冲突或 IO 失败均 fail-closed。Opening/Closing 在 close 成功后按 session 收敛，Cleanup 在 quit 成功后才删除；close/quit 失败保留证据。新增 publish 顺序、精确 JSON、多 session、目标/临时冲突、stale identity、清理失败和 Quit/Close 保留测试；`UserInteraction` 保持、结构失败映射 `Fatal`。专项 182 passed / 8 ignored，workspace tests、doctest、host/Linux/macOS Clippy、schema/codegen/doc gates、deny 与 coverage 77.99% 全绿；独立 review no P0-P2。PR #878 checks 22（21 success + 1 skipped），merge `1862df8` / main CI `45798133151` success。production tools/ToolBus/rollback/assembly、schema、公共 API、ErrorCode 与依赖零改动。
**2026-11-26 TASK-410 Done（Excel T2.2 production cleanup boundary audit）**：对照 ADR-0108 D8/D9 审计 production `ExcelComRunner`、test-only runtime 与 TASK-409 harness。确认 durable journal、独立 watchdog、无界 join、cleanup 错误映射、verified process-tree termination 与 production task-end caller 仍是 P1；同时记录 ownership creation race、`OpenProcess` 错误折叠、closing 状态顺序和 journal 唯一 publish 路径要求。决定 GO 到 TASK-411 platform-private journal，TASK-412 再做 watchdog/verified termination；production Excel Tool surface 继续 NO-GO。独立 review 最终 no P0-P2；PR #876 checks 22（21 success + 1 skipped），merge `e6a6696` / main CI `45783616793` success。
**2026-11-26 TASK-409 Done（Excel T2.2 repeated write convergence）**：真实 Excel COM 连续 10/10 通过，每轮使用新 runner/process/session/workbook copy；Save 后 digest 变化、shadow restore 回源 digest、源 fixture 不变、旧 handle 超时拒绝、逐轮 `EXCEL.EXE=0`。after-write failure injection 最终进程归零；after-open 20 秒 watchdog 读取 ownership journal，以 PID + creation FILETIME + executable path + Job 成员复核后终止 handle，Job 成员 6 → 0，TASK-409 临时文件 0。独立 review 最终 no P0-P2；PR #874 checks 22（21 success + 1 skipped），merge `b18603c` / main CI `45773046164` success。只改 Windows test-only runner、验收脚本/证据与治理文档，production tools/ToolBus/rollback/assembly、schema、公共 API、ErrorCode 与依赖零改动。
**2026-11-26 TASK-408 Done（rollout shell audit strict UTF-8）**：根因确认不是 rollout 损坏，而是默认 PowerShell 编码、`File.ReadAllBytes` 共享模式与 `ConvertFrom-Json` 宽松语法共同造成误判。新增 `tools/audit-rollout-shell.ps1`，要求 `pwsh 7`，使用共享只读文件句柄、稳定初始长度、受限逐行字节读取、严格 UTF-8 与 `System.Text.Json`，并按逻辑 `turn_id` 合并多个 `turn_context` 段。已完成 TASK-407 turn 的复核为 PowerShell 194 / bash 54 / cmd 0；当前活跃 turn 会标 `turn_complete=false`，不作为最终计数。独立 review 复审 no P0-P2；PR #872 checks 11/11，merge `b8afc7a` / main CI `45753779989` success；PowerShell 5.1 由 `#requires` 明确拒绝。
**2026-11-26 TASK-407 Done（Excel T2.2 real COM write calibration）**：test-only writable open、`Range.Value2` scalar property put、`Application.Calculate` 与 `Workbook.Save` 已完成真实 Excel 临时副本校准。单/双 cell 写入、number/boolean/text/blank 的 `.Value2/.Formula` 双读、保存 digest 变化、shadow restore 回原 digest、恢复后只读读回和最终 `EXCEL.EXE=0` 均通过；独立 review 复审 no P0-P2，PR #870 checks 11/11，merge `fc024e4` / main CI `45743239854` success。生产公共 API、tools/ToolBus/rollback/assembly、schema 与依赖保持零改动。
**2026-11-25 TASK-406 Done（Excel T2.2 private scalar range write port）**：test-only 写事务把 selector 与 anchor canonical worksheet/address/dimensions/cell 数双向绑定；single-use prepare 后执行 write → recalculate → Value2 → Formula → post-fingerprint。任一端口、双读、shape、identity、fingerprint 失败均不记录 post，同一 anchor 不能重试成功；FakePort 记录实际 selector/literal 并从写后状态生成双读。专项 12 passed，Excel 82 passed / 1 ignored，workspace coverage 78.00%，最终 review no P0/P1/P2。PR #867 checks 22（21 success + 1 skipped），merge `0426cd6` / main CI `45687778120` success；真实 COM write/save/recovery 与 production tools/ToolBus 仍为空。
**2026-11-25 TASK-405 Done（Excel T2.2 scalar write input gate）**：test-only 私有入口直接解析原始 JSON scalar 文本，避免 `serde_json::Value` f64 路径丢失高位整数或长小数；number 经 `CanonicalDecimal` 规范化。array/object、malformed number、`=`/`+`/`-`/`@` 公式形态以及隐藏在空白、控制字符、BOM、零宽与完整 Default_Ignorable 区间后的公式前缀均 fail-closed；256 KiB 边界精确接受/拒绝。合法 scalar 才消费 TASK-404 anchor 的 pre-fingerprint single-use 状态；identity/fingerprint drift、released/unknown handle 均显式失败。专项 7 passed，final review no P0/P1/P2；PR #865 checks 22（21 success + 1 skipped），merge `a5c5534` / main CI `45665526687` success；真实 range write、保存、恢复与 production tools/ToolBus 仍为空。
**2026-11-25 TASK-404 Done（Excel T2.2 L1 anchor preparation）**：test-only `ExcelL1AnchorStore` 只从 valid `OpenedWorkbook` 派生 ToolBus session / task / opaque workbook handle / owned process / workbook / worksheet identity；有界 `value2` 快照把 runner 相对坐标转为绝对 workbook 坐标，并兼容无 sheet 前缀的 `Range.Address`。写入前后与回滚前均 fail-closed 校验完整 identity + fingerprint；anchor 64 / 影子字节 32 MiB 硬上限、显式 release/shutdown 均通过。专项 26 passed / 0 failed，workspace coverage 77.90%，独立 review 最终 no P0/P1/P2 findings。PR #861 checks 22（21 success + 1 skipped），merge `0435419` / main CI `45641443101` success；真实文件 shadow/restore 与 production tools/ToolBus/rollback/assembly 仍为空。
**2026-11-25 TASK-403 Done（Excel T2.1 platform runtime private mapping）**：在 agent-core 内新增 test-only 私有 `PlatformExcelT21Runtime`，把现有 `ExcelT21Runtime` 映射到 `ExcelComRunner`，以 fake port 验证 32 次 open/read/close 收敛、typed error、selector/mode 透传、A1 drift 与 open cleanup 双失败终态。专项 10 passed / 1 ignored、Excel 域 37 passed / 1 ignored，workspace coverage 77.83%；独立 review 首轮 1 P1 + 2 P2 全部修复，复审 no P0-P2 findings。PR #858 checks 22（21 success + 1 skipped），merge `9bb006a` / main CI `45597702500` success；真实 COM ignored 未运行，production tools/ToolBus/rollback/assembly 零注册。
**2026-11-25 TASK-402 Done（Excel T2.1 complete read-only runner surface）**：ADR-0112 落地 owned process identity、workbook/worksheet/named-range/calculation snapshot、value2/formula/text range、cell type mapping、metadata fingerprint 与 ownership verification；真实 fixture 覆盖 numeric/boolean/text/blank/error、formula 和 named range，前后 digest 不变且 `EXCEL.EXE=0`。专项 14 passed / 1 ignored；PR #853 checks 22（21 success + 1 skipped），merge `d958b52` / main CI `45559864439` success；production tools/ToolBus/rollback/assembly 零注册。
**2026-11-25 TASK-401 Done（Excel runner injection boundary + real-COM smoke）**：ADR-0111 明确 COM worker 由 platform-windows 持有、agent-core 保留领域映射，不向 `platform/api` 增加 Excel 专用 trait。新增公共 handle 的 create/PID/read-only open/active-sheet text/close/shutdown 与 fake 失败路径测试；人工真实 COM 单 `.xlsx` 验收通过，前后 digest 不变、owned Excel 进程归零，`tools.json`/rollback/ToolBus 零注册。PR #851 checks 22/22，merge `c629434` / main CI `45533518843` success。
**2026-11-24 TASK-400 Done（TASK-395 closeout）**：依据 TASK-397 typed `HandlerFailure`、TASK-398 四个私有 `ToolHandler` 包装与 TASK-399 test-only COM runner prototype 的已合并证据关闭 TASK-395；新增 2026-11-24 round 1 留痕。专项 `excel_t21` 27/27、ToolBus handler 8/8；`tools.json`、production assembly、protocol、公共 API 与依赖零改动，未启动 Excel/COM/GUI。PR #825 checks 11/11 SUCCESS，merge `d72ed16` / main CI `45366856008` success。
**2026-11-24 TASK-399 Done（Excel T2.1 private COM runner prototype）**：ADR-0110 修正 Excel T2.1 实现顺序，ADR-0108 D10 优先；新增 test-only `excel_com_runner`，覆盖 dedicated thread、capacity-1 FIFO、backend error code 原样返回、response-loss cleanup、bounded shutdown、disconnect/panic、Windows idle IDispatch 后端。独立 review 最终 no findings；专项 8/8、PR #823 merge `b27ff85` / main CI `45338066396` success；未创建 Excel、未改 `tools.json`/rollback/assembly/ToolBus/公共 API/依赖。
**2026-11-24 TASK-398 Done（Excel T2.1 ToolBus wrappers）**：新增 test-only `ExcelT21ToolHandlerSet`，包装 open/workbook read/range read/range summarize 四个 pure handler；session identity 从既有 registry 派生，错误统一走 typed `HandlerFailure`，成功输出固定 `app_content/com.microsoft.excel/excel_workbook` source 并在 envelope 前校验 payload bound。独立 review 的 1 P1 + 2 P2 已修复并复核 **no findings**。PR #821 checks 22（21 success + 1 skipped），merge `0d96d8e` / main CI `45316595521` success；`tools.json` 仍为空，未启动 Excel/COM/GUI。
**2026-11-24 TASK-397 Done（ToolBus handler failure ErrorCode bridge）**：ADR-0109 以 typed `HandlerFailure { code, message }` 无损承载既有 13 类 `ErrorCode`，server 继续走统一错误信封；空/纯空白 message 回退到 canonical `message_for_model`。PR #819 checks 22（21 success + 1 skipped），merge `2c412d5` / main CI `45305239489` success；TASK-395 的 `DRIFT-395-1` 已解除并恢复 Ready。
**2026-11-24 TASK-396 Done（2026-11-23 automation 运行日收口）**：新增 `docs/automations/2026-11-23-round-3.md` 与运行日报告，汇总 17:00、19:30、22:00、00:30、03:00 五个真实槽位，并保留机器 `next_round=3` / `N_auto=2` 与外部日志计数差异。TASK-395 仍为 Blocked，`DRIFT-395-1` 未代裁，`DRIFT-395-2` 作为历史发现保留；`tools.json` 保持空。PR #817 checks 22（21 success + 1 skipped），merge `ed1c177` / main CI `45249757927` success。
**2026-11-23 TASK-395 Blocked/WIP：Excel T2.1 fake runtime + session registry + pure handlers。** 新增 test-only `ExcelT21Runtime`、opaque session registry、path/range/read-mode parser、canonical decimal、四个 handler 与 22 个 fake/负向测试；覆盖跨 task/ToolBus、TTL close 失败重试/capacity、共享全局 8-session、open ownership/identity/registry 失败清理、非原点 A1 与 worksheet 锚定、4096 cells / 256 KiB / 1024 worksheets / 2048 named ranges、unknown Excel error、fingerprint drift 与 signed summarize。`tools.json` 仍为空；`DRIFT-395-1` 阻塞生产 ToolBus 错误码桥。
**2026-11-23 TASK-394 Done（Excel T2.1 read-only Tool contract）**：新增 ADR-0108 与 `excel-t21-readonly-workflow` spec，冻结 open + workbook/range read + summarize 四个 Tool、ToolBus-isolated reusable opaque session、dedicated STA 到达顺序线性化、262144-byte workbook bounds、4096-cell / 256-KiB range bounds、完整 ErrorCode 矩阵、repo 外 ownership journal 与独立 watchdog。独立 review 的 3 P1 + 3 P2 + 1 P3 已全部关闭；docs-only 变更，`tools.json` 仍为空。PR #806 checks 11/11 success，merge `614062a` / main CI `45133625235` success。
**2026-11-23 TASK-393 Done（Excel COM capability vocabulary ADR）**：新增 ADR-0107、七个 experimental `com.*` catalog ID、capability matrix v0.4、共享 Tool 风险下限与 Excel App Map 写语义。`workbook_open` 只能单独出现在 write/high/L3/approval/non-idempotent Tool；`range_write` 固定 `value2` scalar literal，拒绝 `=`/`+`/`-`/`@` 开头文本并要求写后 `.Formula` 证明。12 条 Python contract tests、workspace 587 xtask tests、clippy、deny 与全部文档门禁通过。PR #802 checks 11/11 success，merge `c23e76b` / main CI `45115059165` success。
**2026-11-23 TASK-392 Done（Excel Adapter safety shell pack）**：新增 `adapters/com.microsoft.excel/**` 七键 bundle，只固定 `XLMAIN/Window` 与 `#32770/Window` shell/modal selector，不声明 cell/grid/row/column；Protected View、AutoSave/OneDrive、只读/占用、覆盖确认、更新链接与宏警告六类 interrupt 全部为 `ask_human`。专属 validator 读取 capability catalog，并以负向变异测试锁定空 tools/rollback 的 ADR 阻塞。PR #799 checks 11/11 success，merge `92024e8` / main CI `45101893667` success。
**2026-11-20 TASK-391 Done（COM apartment ownership guard）**：`ComApartmentGuard` 统一 STA 初始化/释放，`ComApartment<T>` 将值与 guard 绑定，UIA 线程本地实例直接复用；新增 `S_OK`、嵌套 `S_FALSE`、错误、panic、MTA 反模型 5 条定向测试，并以 `PhantomData<Rc<()>>` 阻止跨线程移动。独立 review 的 P2 guard 逃逸与 2 个 P3 文档偏差已修复。PR #797 checks 11/11 success，merge `092c79a` / main CI `44695688650` success。
**2026-11-19 TASK-388 Done（interrupt optional match fields）**：`class_name + title_candidates` 与 `automation_id_candidates + class_name_contains` 现在按 spec §8.2 通过；缺失可选字段不再产生 finding，显式空白字段仍拒绝。PR #779 current head 11/11 success，merge `9d6d558` / main CI `44490394734` success；TASK-386 pack validator 0 error。
**2026-11-19 TASK-387 Done（rollback-only created-tab builtin）**：ADR-0106 与 `adapter-bundle` spec v1.1 冻结唯一 `close_created_target` 变体；validator 要求 write/L2 + `tab/new` tags、`target_kind=tab`、`require_empty=true`、whole-window fingerprint capture/post-verify，并拒绝未知字段。新增 7 条正负测试；PR #777 current head 11/11 success，merge `a23a344` / main CI `44476000127` success。
**2026-11-18 TASK-385 Done（Verify postcondition machine registry）**：新增 `postcondition-registry-1.0.json`、编译期 `POSTCONDITION_REGISTRY_JSON` 与 9 个合同测试。parser 直接消费 registry 的 required/allowed/basic type/constraints；测试固定完整 11-kind 矩阵、三种 constraint tag、未知 kind 错误变体与 `visual_assert` 排除。`cargo test -p assistant-verify`、workspace tests/Clippy 与文档门禁通过；PR #762 checks 21 success + 1 skipped，merge `4f92ed8` / main CI `44256975571` success。
**2026-11-18 TASK-384 Done（adapter-validate report-only）**：两轮独立 review 修复 D4 schema、postcondition/constraints、D5 anchor union、D3 selector/policy、D6 human/action、JSON 数值精度、catalog 封闭性与 generator 自检等 fail-open；TASK-385 registry 落地后删除 xtask 第二套 postcondition 表。最终 `adapter` 51/51、xtask 574/574，PR #764 全绿。
**2026-11-18 TASK-383 Done（Adapter bundle validator machine profile）**：新增 Accepted ADR-0105 和专用 `adapter-bundle` spec，冻结 D2 projection manifest、D3 selector typed union、D4 固定 shared catalog 产物、D5 rollback capture/restore/post-verify、D6 interrupt priority/action/resume。PR #760 merge `2ae5a19` / main CI `44231680015` success；仅文档契约，未实现 validator、未迁移 pack、未改 protocol/CI/依赖。
**2026-11-18 TASK-382 Done（rmcp/chrono dependency gate）**：固定 contributor commit `a95b8045` 的 `rmcp 3.11.0`，依赖图不再包含 chrono，`cargo deny` 未使用 advisory ignore；PR #758 merge `6679141` / main CI `44219594025` success。此前被依赖阻塞的 PR #757 已在新基线通过 21 success + 1 skipped，merge `67deedf` / main CI `44221880362` success。
**2026-11-17 TASK-381 Done（validator 实施前契约审计）**：D1 可直接实现；D2 projection 生成/omission、D3/D4 既有语义到 binder JSON mapping、D5 recipe JSON 联合和 D6 字段闭集仍需 Accepted 细化。记录 `DRIFT-381-1`，未写 validator 或修改产品代码。PR #755 checks 21 success + 1 skipped，merge `bbefb97`，main CI `44057360138` success。
**2026-11-17 TASK-380 Review（protocol schema 1.1）**：ToolSchema 1.1 与 `adapter_tool_envelope.v1` meta-schema 已生成，1.0 继续保留；xtask/protocol 测试与 Clippy 全绿。PR/CI 待回填。
**2026-11-17 TASK-379 Done（main-only round count）**：修复 `automation-rounds` 读取工作区的实现偏差。工具现在固定 main commit 后读取树与文件内容，未跟踪、已暂存、本地分支独有和未合并删除都不影响计数；缺失 main 会显式失败。PR #751 checks 21 success + 1 skipped，merge `fa87cae6`，main CI `44030156733` success。
**2026-11-17 TASK-376 Done（Adapter public contract）**：D1-D6 已正式批准并落入 ADR-0104 与 spec。核心变化是把声明式 Adapter 包变成单入口、可迁移、fail-closed 的六件套契约，同时明确当前 protocol 1.0 与运行时尚未消费全部新规则；后续必须先落 schema 1.1/validator，再收敛现有包与创建 Excel pack。PR #749 checks 21 success + 1 skipped，merge `f29ae61`；main CI `44015728457` success。
**2026-11-17 TASK-378 Done（round evidence backfill）**：根据五个永久 JSONL 与 GitHub 元数据补建 `2026-11-16-round-1.md` 至 `round-5.md`，并新增审计区分“执行遗漏”和“计数实现偏差”。仓库轮次现在为 5、下一轮为 6；真实 automation 会话 `n_auto=5`，人类会话按 ADR-0099 为 0。PR #747 checks 21 success + 1 skipped，merge `bccc7c9`，main CI `43997916273` success。
**2026-11-17 TASK-377 Done（run-day evidence report）**：补齐 2026-11-16 automation 运行日报告，逐槽记录 TASK-373/374/375/376 的真实 PR/CI/merge、slot 4 main CI attempt 1 runner 取消与 attempt 2 成功、slot 5 无合格卡，以及机器 `n_auto=0` 和四个永久 JSONL 的差异。报告没有把未执行工作写成成功，并保持 TASK-376 D1-D6 Blocked。PR #744 checks 11/11，merge `9b2b9d8`；post-merge main CI `43942329504` success。

**2026-11-17 TASK-376 gate resolved**：TASK-374 六项决策已在 2026-11-17 获人类全部批准并落入 ADR-0104，因此当前记录不再保留“待裁决/Blocked”的活动状态。后续 protocol 1.1、validator 与 pack 收敛是独立实现工作；本阶段仍不会直接创建 Excel pack。

**2026-11-16 TASK-375 Done（Excel COM ownership/watchdog lifecycle）**：新增真实五场景 lifecycle harness，覆盖正常、注入异常、协作取消、15 秒强制超时回收与既有 Excel 拒绝。独立 review 关闭了 2 个 P1 / 4 个 P2：废弃前后 PID 差集，改用 HWND→PID 与 PID/start ticks/path 身份复核；probe 与 bootstrap helper 均由父进程 bounded watchdog 管理；拒绝 summary 增加完成时身份快照；补 Excel app memory。最终 `scenarios=5 final_excel_process_count=0`，PR #740 checks 11/11，merge `c5cb52f`，post-merge main CI `43894628610` success。公共契约、Adapter pack 与产品代码零改动。

**2026-11-16 TASK-374 Done（Adapter contract ADR decision draft）**：六项契约缺口已形成裁决包，推荐 envelope、App Map authority、selector model、tool reversibility、rollback coverage 和 interrupt grammar 的具体条款；逐项列出四 Adapter 迁移影响、负向机器判据和“ADR/spec → validator → 包收敛 → Excel → COM lifecycle”顺序。独立 review 已关闭 projection 版本、source provenance、spec/protocol 字段差异、Paint 13 个 write/5 个缺口和五动作 interrupt 闭集等语义问题。PR #738 checks 11/11，merge `7e5805c`，post-merge main CI `43863545233` success；公共契约、Adapter 数据与产品代码未修改。

**2026-11-16 TASK-373 Done（Adapter contract readiness audit）**：四套 Adapter 的六件套矩阵已落盘。Notepad/Paint 完整；Edge/Chrome 各缺 core App Map projection 与 rollback。tool loader 当前设备/挂载为 5、15、6、6；`adapter.toml`、富 App Map、rollback、interrupts 无 Rust consumer。审计还发现 4×6 包中的 selector 两套形状、App Map 双层 owner、Tool 外层 postconditions 未进入运行时，以及 L1/L2 rollback 覆盖不统一。两个现有 Python pack validator 均通过，但分别只覆盖 Paint 与 Edge/Chrome 的局部约束且未接入 CI。下一步必须先裁决 ADR/spec，不复制当前形状创建 Excel pack；本卡零 Adapter/schema/API/产品代码改动。PR #736 checks 11/11，merge `2fab59f`，post-merge main CI `43839388347` success。

**2026-11-16 TASK-372 Done（Excel COM preflight / Stage 2 kickoff）**：Stage 2 计划已落盘，真实 Excel COM 探针通过。A3=`=A1+A2` 得到 `.Value2=5`，`.Formula` / `.Text` 均有结构化证据；连续 COM 写入前后 `CanUndo=false`，后续 Excel 写入必须按 L1 快照恢复。`DisplayAlerts` 只读未改，Protected View/AutoSave 字段已取当前值；Close/Quit/release 后 `EXCEL.EXE=0`。Adapter 六件套、产品 COM runner、Excel Adapter pack 与 T2.1/T2.2/T2.3 尚未开始。PR #734 checks 11/11，merge `fafff75`，post-merge main CI `43825737477` success。

**2026-11-16 TASK-371 Done（Edge runner failure cleanup）**：修复 TASK-370 留下的失败路径资源泄漏。runner 先停 UI/Core，再按完整专用 profile 回收 Edge 进程树；`taskkill` 非零退出码只作诊断，最终以 0 个匹配进程为判据。离线真实父子进程树回归、Windows CI、30 秒超时 smoke、Python 9/9、workspace 510、clippy、UI 与全部文档门禁通过。PR #732 checks 11/11，merge `702d645`，post-merge main CI `43816679420` success。最终 shell misuse `bash=16` / `cmd=0`。

**2026-11-16 TASK-370 Done（real Edge cleanup regression）**：使用正式 desktop-ui、真实本地 Edge 和单一 authenticated Core UI 会话完成一次人类确认的单轮回归。`form_submit` 恰好一次，`submitted=true`，query-free 成功 URL 与 marker 均通过；Core 正常退出并写出 4-step result，post-submit cleanup 无 `TargetUnresponsive`，专用 Edge/Core/UI 进程 0、8766 listener false、token 未落盘。前两次预审批超时独立保留，不改变 TASK-367 十轮 **9/10**。PR #730 checks 11/11，merge `76b74d8`，post-merge main CI `43809369712` success。最终 shell misuse `bash=22` / `cmd=0`。

**2026-11-16 TASK-369 Done（browser cleanup reap semantics）**：修复 TASK-367 `run-04` 暴露的生产 cleanup 残余风险。root 已由 bounded `wait()` reap 后，已返回的 `taskkill=255` 只作诊断；`taskkill` spawn error 仍映射 `Fatal`，root 未 reap 仍 fail-closed。新增真实 `255` 正回归与 spawn error 负回归，Windows crate 140 passed / 5 ignored，workspace、clippy 与全部文档门禁通过。PR #727 checks 11/11，merge `7e82274`，post-merge main CI `43791998265` success。TASK-369 最终 shell misuse 审计为 `bash=21` / `cmd=0`，均由 ADR-0100 hook 重写或拦截，未产生额外产品写入。

**2026-11-16 TASK-368 Done（Windows CI repair）**：修复 Rust 1.100 Clippy 在 `crates/platform/windows/src/window/mod.rs` 命中的 `redundant_clone`，只移除已拥有 `record.title` 的多余 clone。Windows crate 138 tests passed / 5 ignored，workspace 510 tests 与 all-targets clippy 全绿；PR #725 checks 11/11，merge `7bcc885`，post-merge main CI `43783453527` success。TASK-367 shell misuse 终值同步为 `bash=29` / `cmd=0`。

**2026-11-12 TASK-367 Done（T5.2 ten-run human approval）**：新增十轮外层 runner、失败轮聚合、有界端口收敛检查和 `-FinalizeOnly`；人类完成十次逐轮确认，结果为 `requested_runs=10`、`passed_runs=9`、`success_rate=0.9`。`run-04` 单独记录一次性提交后 Edge cleanup 失败，没有重试或掩盖。T5.2 matrix 切换为十轮 `round_summary`，Stage 1 变为 9/9；Python 11/11、desktop-ui model 90 + DOM 5、workspace 510、clippy 与全部文档门禁通过。PR #722 merge `367f4e5`，post-merge main CI `43173799070` success。

**2026-11-12 TASK-366 Done（Stage 1 repeated-run acceptance matrix）**：新增九任务 manifest、严格证据 validator、10 个正负向单测和 T5.3 十轮安全 runner。普通报告输出 8/9 与唯一 `t5.2` 缺口，`--require-complete` 按预期失败；缺失或伪造证据会 hard fail。CI 在三平台 check matrix 内持续输出该报告，不改变 11 个 job 的合并门禁结构。PR #720 merge `b0f8df5`，post-merge main CI `43163016810` success。

**2026-11-12 TASK-365 Done（T5.3 injection security regression）**：新增 `agent-core` 注入安全集成测试，验证六类 fixture marker 全部存在且页面无脚本、表单或外网调用；Tool 原文使 session 进入 tainted，`app_content` 保持高风险，clean-context review 不携带 marker。RuntimeExecutor 对 tainted 高风险 L3 Step 在 tool 前返回 `PolicyDenied`，invoker / observer 调用均为 0。现有 CI `check` matrix 每次 PR 显式执行该测试，11 个 job 的合并门禁结构不变；Stage 1 审计明确保留九任务十轮成功率缺口。PR #718 merge `7120554`，post-merge main CI `43149646546` success。

**2026-11-12 TASK-364 Done（desktop-ui human approval acceptance）**：新增真实 T5.2 desktop-ui 人工验收器；Core UI handshake 放宽到 30 秒；Tauri 事件桥改为保留 sequence 的无 ACL 自定义命令轮询，修复 event ACL 与 React StrictMode listener 重放的竞态。v7 人类确认 run 中 pre-approval result 不存在，确认后 submit 恰好 1，JSON、成功页 marker、Edge profile、fixture listener、Core 与 UI 清理全部通过；证据目录 token 环境赋值匹配 0。PR #714 merge `59fd555`，post-merge main CI `43132393138` success。

**2026-11-11 TASK-363 Done（desktop-ui single-session approval transport）**：修复事件订阅与审批命令各开一条 NamedPipe、无法命中 Core 单审批会话的硬缺口。新 worker 在同一 authenticated session 内分发 Heartbeat、UiEvent 与 UiResponse，心跳持续回送，命令有界串行、correlation 精确匹配且不自动重放；真实 NamedPipe 测试覆盖事件、双向心跳、approve 响应和决策后干净关闭。desktop-ui 20/20、UI model 89 + DOM 5、workspace 510/510 与全部文档/deny 门禁通过。PR #711 checks 11/11，merge `8a8c7c1`，post-merge main CI `42991511612` success。

**2026-11-11 TASK-361 Done（desktop-ui real Core pipe bootstrap）**：desktop-ui 生产启动入口从无传输 `run()` 切换到受控环境驱动的 `run_with_core_pipe()`；默认 pipe 为 `assistant-agent-core-ui`，token 从默认环境变量读取，缺失或非法规格均在 Tauri 启动前显式失败且不泄露 token。desktop-ui 21/21、UI checks、workspace 510/510、schema/codegen/文档门禁/deny/replay 全绿。PR #709 checks 11/11，merge `27f9c05`，post-merge main CI `42950493042` success。

**2026-11-11 TASK-362 Done（rmcp / SQLite security update）**：`cargo deny check` 的 advisories / bans / licenses / sources 全部恢复 ok；`rmcp 3.9.0`、`rusqlite 0.41.1`、`libsqlite3-sys 0.39.1` 已合入，workspace 全测、clippy、schema/codegen、文档门禁与 replay 全绿。PR #707 merge `cfa392b`，post-merge main CI `42942830771` success。

**2026-11-03 TASK-360 Done（yanked async-executor lockfile repair）**：`cargo update -p async-executor --precise 1.14.1` 只改变锁文件的版本与 checksum，未改 Cargo.toml、代码、schema、workflow 或 deny 策略。`cargo deny check` 的 advisories / bans / licenses / sources 全部恢复 ok；workspace 全量测试与文档/replay 门禁通过。PR #703 merge `6a3013c`，post-merge main CI `41554452445` success；#701 / #702 也已恢复并分别通过 main CI `41558010718` / `41561013523`。
**2026-11-02 TASK-358 Done（browser form formal UI approval session）**：browser runner 在 `form_submit` 暂停时启动 authenticated one-shot UI IPC session，组合 snapshot 与 pending event source；approve 从同一 Prechecking step 恢复，deny 由同一 engine 停止。browser UI approval 7/7、browser runtime 50/50、ui_server 17/17、workspace 与 UI/schema/文档/deny/replay 门禁全绿；PR #689 checks 22（21 success + 1 skipped，pending 0），merge `44d2ce4`，post-merge main CI `41404030945` success。

**2026-11-02 TASK-356 Done（browser form human approval loopback）**：真实 Edge 本地人类在场链路已完成。runner 在 `form_submit` 前显示 TASK-355 redacted approval event，只接受精确 `once`，随后写一次性 grant、恢复同一 step 并提交一次；`form_submit` 同时补齐 point-of-no-return 与 query-free/redacted `post_url` DLP。browser approval 12/12、browser runtime 43/43、UI IPC 18/18、workspace 510/510、UI model 85/85 + DOM 3/3、Python 9/9；真实 Edge v7 4/4 committed，Edge 专用 profile 进程 0、8766 listener false。PR #685 checks 22（21 success + 1 skipped，pending 0），merge `315bd53`，post-merge main CI `41385329263` success。

**2026-11-02 TASK-355 Done（browser form approval runtime registration）**：新增有界 `PendingApprovals` 事件登记与一次性 `PendingApprovalEventSource`。`step_approval_requested` 在 `form_submit` policy 前登记，`request_id` 必须精确等于 `runtime:<task_id>:<step_id>`，只接受 high/L3/once、非空 redacted diff 与未来 expiry；registry 上限 1024，满时拒绝而非淘汰仍在等待的决定。approve/deny 会删除尚未投递的 stale event，UI approve 仍只写既有一次性 `ApprovalGrants`。approval 专项 11/11、browser task 38/38、Rust UI IPC 18/18、workspace 510/510、UI model 85/85 + DOM 3/3；PR #682 checks 22（21 success + 1 skipped，pending 0），merge `1770f39`，post-merge main CI `41372166625` success。

**2026-10-31 TASK-354 Done（browser form approval event）**：新增 `UiEvent::StepApprovalRequested` 与 `form_state` 内存证据；runtime 在 `form_submit` policy 前由 `form_fill` preview 构造 redacted diff、已校验归因、high/L3/once、form origin/action 和 expiry；zod strict parser 拒绝未知字段、非法归因、未变化/空 diff、非 once scope 与跨 origin action。approval 专项 11/11、browser task 38/38、Rust UI IPC 13/13、UI model 85/85 + DOM 3/3、workspace 510/510；PR #678 checks 22（21 success + 1 skipped，pending 0），merge `a0280d2`，post-merge main CI `41167108842` success。

**2026-10-31 TASK-352 Done（browser form approval preview）**：新增内部 `FormApprovalPreview` 与 runtime 一次性 evidence 消费。`form_fill` 先验证同一 form、HTTP(S) origin/action、字段边界与 readback，再附加固定 evidence；`form_read` before 与 readback after 必须 origin/action、selector 顺序/数量及 before 值逐项一致，diff 只含 `[redacted:<utf8-bytes>]`。approval 专项 8/8、browser task 36/36、workspace、fmt、clippy、schema/codegen、文档门禁、deny 与 replay 全绿；PR #675 checks 22（pending 0），merge `ff174e6`，post-merge main CI `41160560050` success。

**2026-10-31 TASK-353 Done（form_fill approval readback evidence contract）**：ADR-0103 定义 `assistant.browser_form_fill.approval_readback.v1` 固定 evidence 命名空间，要求所有字段同 form、证据一次性消费且模型/日志/审计/DB/任务输出/replay 均不可见；preview 的原始字段值必须脱敏后才能进入 `DiffPreview::Fields`。TASK-352 从 DRIFT-352-1 恢复 Ready，产品代码未改。

**2026-10-30 TASK-351 Done（form_submit observation fingerprint）**：新增 ADR-0102，明确 fingerprint 只能来自点击前后实际观察的 `location.href` / `document.title` / `performance.timeOrigin`，不得用 `submitted/post_url` 结果哈希或全局放宽 observation 替代。`form_submit` 输出增加 scope、前后 fingerprint 与 elapsed；Edge/Chrome pack 要求六字段，task-package 生成 `state_changed`。form_submit 6/6、adapter pack 双绿、workspace 510/510、coverage 79.73%。

**2026-10-30 TASK-350 Done（T5.2 local loopback form fixture）**：新增确定性 `form.html` 与 extensionless `/t5.2/submitted` 成功页，固定三个合成字段和唯一提交控件；服务器只监听 loopback、禁用目录列表、设置 no-store/nosniff/frame deny 与 `form-action 'self'`。Python `-W error` 9/9、workspace 510/510，人工 Edge 提交返回 HTTP 200 并显示 `Submission received.`；TASK-057 的 observation fingerprint、approval/diff 仍未完成。

**2026-10-30 TASK-349 Done（form_submit production integration）**：Edge/Chrome `tools.json` 与 app-map 已加入 `cdp.form_submit`，schema 固定 write / high / l3_irreversible / requires_approval / non-idempotent；browser registry、runtime 和 task runner 从五工具同步为六工具。adapter pack 双绿，form_submit 5/5、browser registry 5/5、runtime 5/5、browser task 27/27，workspace 510/510；PR #664 / merge `f811e43`，post-merge main CI `41008058991` success；task-package assertion 暂不接线，等待 approval/diff 与 observation 设计。

**2026-10-30 TASK-348 Done（form_submit handler-only）**：新增专用 `edge|chrome.cdp.form_submit` handler，form/submit 唯一命中、同源 action、credentials/formaction/target 拒绝、字段精确状态与 `checkValidity` 全在单表达式内完成；`.click()` 仅一次，点击后要求 network-idle 且 `performance.timeOrigin` 变化，否则 `UserInteraction`。form_submit 专项 5/5，workspace 510/510；PR #662 / merge `f043f76`，post-merge main CI `41000801189` success；未接 adapter/registry，也未实现 approval/diff 或真实浏览器。

**2026-10-30 TASK-346 / TASK-347 Done（form_read production integration）**：TASK-346 的只读 `form_read` handler 已合并（PR #659 / merge `e21b957`）；TASK-347 将 Edge/Chrome adapter pack、五工具 registry/runtime 和 task package `state_unchanged` 断言接齐（PR #660 / merge `a5ba47e`，post-merge main CI `40990836783` success），adapter pack 双绿、form_read 5/5、browser registry 5/5、runtime 5/5、task runner 27/27。未启动真实浏览器，`form_submit` / approval / fixture 仍未完成。

**2026-10-29 TASK-344 / TASK-345 Done（form contract + guard matcher）**：PR #643 / merge `b1b48c0` 冻结浏览器表单三段契约、字段 diff、已校验来源归因、高风险 L3 once 审批与点击后未知状态禁止重试；PR #644 / merge `674e9a0` 把 PowerShell guard 收窄为仅 `Bash`，并让脚本先按原始 `tool_name` 快退。两 PR 各 11/11 checks success，post-merge main CI `40842663573` 成功；本自动化真实长 prompt 创建已复验 guard 修复。TASK-057/058 仍为 Blocked 占位，真实 Edge 提交仍须人类在场。

**2026-10-29 TASK-342 Done（PowerShell guard + OpenAI proxy fallback）**：PR #640 / merge `5dd22c4`；ADR-0100 记录 hooks 探针结果：`PreToolUse` 不暴露 `shell`，且仅改 `updatedInput.shell` 不会生效。项目 guard 现在把每个 `Bash` 工具的原始命令用 UTF-16LE Base64 重写为显式 `powershell.exe -EncodedCommand`，任意外层 shell 都会落回 PowerShell；故意 `shell: "bash"` 的 `Get-Date` 已成功执行。新增 `tools/fetch-openai-doc.ps1`，OpenAI 官方文档直连 403 后通过 `127.0.0.1:30000` 重试并取得 HTTP 200 / 528794 字符正文。

**2026-10-29 TASK-341 Done（daily + per-prompt auto reset）**：PR #640 / merge `5dd22c4`；ADR-0099 将 `N_auto` 的 reset 固定为三个边界的最近值：每日本地 08:00 运行日 `round 0`、项目 `UserPromptSubmit` hook 在每次人类 prompt 写入的仓库外单文件水位 `$CODEX_HOME/automations/human-session-reset.v1`、历史 `机制=human` 轮次。`automation-rounds` 通过 `CODEX_SESSION_ID` rollout 的 `thread_source` 区分 human / automation；automation 只统计最近边界后的轮次。当前运行日实测 `reset_source=daily-0800`、`n_auto=0`；同一 thread 连续两次 prompt 均更新水位，`automation-reset` 的 human 更新 / automation no-op 也已验证。项目 hook 首次使用需在 Codex 完成一次持久 trust；来源缺失、rollout 重复或水位损坏均 fail-closed。

**2026-10-28 TASK-056 Done（real Edge and external CSV acceptance）**：本地真实 Edge baseline 10/10；外部三页 smoke 3/3。每轮 60 行 UTF-8 CSV，外部三份 SHA-256 一致为 `c10b753c...2562`，validator 全绿。真实问题链 TASK-337 至 TASK-340 已逐项修复，未用 warm-cache、局部 DOM 或放宽断言。
**2026-10-29 TASK-343 Done（browser form_fill production handler）**：PR #641 / merge `eaf99d8`；既有 `edge.cdp.form_fill` / `chrome.cdp.form_fill` 声明已接入 ToolBus；字段写入前全量预校验、唯一 selector 命中、DOM 原生 value setter、input/change 事件与逐字段 readback 已覆盖。Edge/Chrome 四工具 registry、task package `filled_fields=<N>` + `submitted=false` postcondition 与错误路径均有回归；没有新增 Tool schema、依赖、IPC、UI 或提交能力。

**2026-10-28 TASK-340 Done（HTML raw-text tokenizer）**：新增 script/style raw-text 状态机，`<\\/script>`、`</scriptx>`、大小写闭合、style 内部 markup 与未闭合失败均有回归。CSV 子模块 13/13、workspace 497 passed；TASK-056 外部 3/3 待本卡合并后重跑。

**2026-10-28 TASK-339 Done（browser navigate cold-start budget）**：真实外部冷启动实测 22488 ms 后，navigate 单独提升为 60000 ms 执行与后置窗口；非 navigate 步骤保持 20000 ms，browser runner 和验收脚本使用 180000 ms 有界总预算。task-package 23/23、browser runtime 24 passed、verifier 29/29、workspace 497 passed。

**2026-10-28 TASK-338 Done（browser CSV title anchor）**：title 字段只接受显式 title 契约，图片容器中的 href-only 锚点不再参与字段捕获；真实 books 商品卡顺序回归和缺失 title 负向回归均通过。CSV 子模块 10/10、workspace 497 passed，未改 schema/API/依赖/Policy；TASK-056 外部 3/3 待本卡合并后重跑。

**2026-10-28 TASK-337 Done（browser navigate postcondition deadline）**：browser navigate 的 `state_changed` 窗口从固定 3000 ms 改为现有 20000 ms step execute timeout；task-package 23/23、verifier 29/29、workspace、fmt/clippy、arch、schema/codegen 全绿。TASK-056 本地 10/10 已通过，外部 3/3 待本修复合并后重跑。

**2026-10-27 TASK-336 Done（DevToolsActivePort readiness retry）**：Windows sharing violation 32 / lock violation 33 只在既有 launch deadline 内按尚未 ready 重试，真实独占打开回归命中 error 32 并返回 pending。launcher 专项 9 passed / 1 ignored、平台全套 138 passed / 5 ignored、coverage 79.79%；TASK-056 仍 Blocked，真实 10/10 与外部 3/3 留给人类在场验收。

**2026-10-27 TASK-335 Done（CDP DOM expression execution）**：expression wrapper 直接执行经过 selector/max_nodes 校验的代码；TCP 契约 12/12 覆盖代码执行、exception、缺失/非字符串 result 与非法 snapshot JSON。真实 Edge 本地 9/10，前 9 轮 `navigate_page_1`~`read_page_3` 全部提交且 60 行 CSV SHA-256 一致；第 10 轮独立记录 `DRIFT-056-8`（`DevToolsActivePort` os error 32）。

**2026-10-27 TASK-334 Done（CDP WebSocket 101 reason phrase）**：状态行按 HTTP version + status-code 解析，101 后允许任意 reason phrase；真实 Edge 风格 TCP 契约 8/8、websocket 单测 4/4、platform suite 136 passed / 5 ignored。真实 Edge 首次 navigate 已提交，证明 `DRIFT-056-6` 解除；DOM read 的下一个独立失败已留证。

**2026-10-27 TASK-056 real Edge v3 preflight blocked（DRIFT-056-6）**：显式 step approval 首次让真实 navigate 进入工具执行，但 Edge 156 的合法 WebSocket 101 使用了不同 reason phrase，当前 transport 将其误报为 `Transient`。新增可复现验收脚本、允许显式外部 origin 的 CSV validator 和 14 个 Python 测试；本地成功 0/10、外部未开始，server / Edge 进程均收敛为 0。

**2026-10-27 TASK-333 Done（browser task runner explicit step approval）**：CLI 现在要求逐 step 显式批准 medium write，Plan 批准不再被误当成 step 批准；runner 只消费 Policy 已判定为 `AllowWithConfirmation` 的一次授权。测试直接读取 Edge adapter 的权威 `navigate = write/medium/L2` schema，专项 22/22、workspace、fmt、clippy、arch、schema/codegen 全绿。TASK-056 可恢复真实 Edge 验收。

**2026-10-27 TASK-332 Done（CDP HTTP Content-Length reader）**：修复真实 Edge 保持 `/json/list` 连接导致的 discovery 超时；新增 3 个真实本地 TCP 契约，覆盖 keep-alive + Content-Length、close-delimited 兼容和 `about:blank` 空 title。真实 Edge runtime check 已通过，TASK-056 可恢复真实 10/10 与外部 3/3。

**2026-10-27 TASK-330 Done（browser task DOM to CSV）**：CSV normalizer 专项 11/11、runtime/bundle 专项 6/6；缺页、短页、跨 origin、重复 URL、非法价格、未知 entity/rating 与输出竞争均 fail-closed。Rust actual CSV 经现有 `validate_csv.py` 对 expected 逐字节校验为 60 行；TASK-056 保持 Blocked。

**2026-10-27 TASK-331 Done（zstd advisory remediation）**：新 advisory DB 报出 zstd 四条漏洞后，以独立安全前置卡升级既有依赖；`cargo deny check` 从 advisories 失败恢复为 advisories / bans / licenses / sources 全部 ok，未使用 ignore 或放宽判据。安全 PR 合并后恢复 TASK-330 的 CSV PR 收口。

**2026-10-26 TASK-329 Done（browser task-package execution runner）**：runner 在脚本化六步 T5.1 package 上通过真实 ToolBus 与 task-engine 提交路径，输出 `page_1_dom` 到 `page_3_dom`；输出文件拒绝覆盖并做读回校验。browser registry 专项 5/5、runner 专项 5/5，workspace 全绿；测试不启动真实 Edge，TASK-056 保持 Blocked。

**2026-10-26 TASK-328 Done（governance and manual acceptance reconciliation）**：`automation-rounds` 新增 12 个专项单测，覆盖正常 human reset、无 human、缺机制字段、历史缺字段与下一轮号；当前 CLI 输出 `latest_human=docs/automations/2026-10-26-round-1.md`、`n_auto=0`、`next_round=2`。历史 round 2 shell 计数用追加式审计更正为 36；真实 Edge / GUI / 登录 / 表单提交只允许人类在场验证，automation 只能做离线实现与证据审计。

**2026-10-24 TASK-114 Done（CLI browser runtime assembly）**：`assistant-agent-core` 新增二进制私有 browser runtime，串联 `BrowserLauncher`、真实 `RuntimeCdpProvider::connect` 与 Edge/Chrome 三工具 registry；参数、profile、timeout 与 registry 形状均 fail-closed，成功路径显式 `close`，错误路径依赖 `LaunchedBrowser` 的既有 bounded process-tree cleanup。专项 5/5、browser registry 5/5、workspace 0 failed；未新增第三方依赖。

**2026-10-23 TASK-113 Done（tokio RUSTSEC-2026-0386）**：main CI 暴露 `tokio 1.53.1` 的 I/O safety unsound advisory；按批准范围执行 `cargo update -p tokio --precise 1.53.3`，锁文件仅改 tokio 版本与 checksum。

**2026-10-23 TASK-112 Done（browser CDP production handlers）**：经 `DRIFT-112-1` 裁决把四段 browser 工具名统一迁移为 `edge.cdp.*` / `chrome.cdp.*` 与 `edge|chrome.shell.*_read`；新增三个 production handlers 和 registry builder，fake runtime 5/5、完整 ToolBus 调用、task-package 23/23、两个 adapter pack 校验全部通过。

**2026-10-23 TASK-111 Done（ctutils RUSTSEC-2026-0385）**：main push CI 暴露 `ctutils 0.4.2` 常量时间漏洞；按批准范围执行 `cargo update -p ctutils --precise 0.4.4`，锁文件只改该包版本与 checksum，`cargo deny check` 恢复通过。

**2026-10-23 TASK-110 Done（dedicated browser launcher and process cleanup）**：新增 `BrowserLauncher` / `LaunchedBrowser`，覆盖专用 profile id 单路径组件校验、默认 user-data 根拒绝、固定启动参数、`DevToolsActivePort` 两行格式与大小/端口/path 校验，以及 root + child 进程树终止与 reap。专项 7 tested / 1 helper ignored，handle-discipline 7/7；仍未启动真实 Edge 或注册 production handlers。

**2026-10-22 TASK-105 Done（Notepad T1.x evidence closeout）**：主路径 3×10 与 30 次退出码 0 的证据已合并；TASK-218 补齐真实 L1 回滚、L0 fallback 与快照缺失 / 覆盖后改动 / 用户改动 fail-closed。本轮仅做离线证据审计与状态同步，下一步仍是人在场的 TASK-056 真实 Edge 验收。

**2026-10-22 TASK-107 Done（browser task-package assertion mapping）**：为 Edge/Chrome CDP 导航、DOM 读取和 network-idle 补齐确定性 postcondition 映射；新增 3 个契约测试，TASK-056 T5.1 package 不再 `MissingAssertion`，真实浏览器验收仍待执行。

**2026-10-22 TASK-327 Done（CDP provider API 契约覆盖率）**：接管 2026-10-21 17:00 失联 automation 的离线 WIP，补齐坐标边界、身份 / snapshot、DOM / load / screenshot、连接参数正负路径与 serde bound 共 8 个公开契约测试；`cdp.rs` 行覆盖 100.00%、crate 95.13%，生产源码零改动。

**2026-10-23 TASK-108 Done（CDP runtime synthetic-success fail-closed）**：移除未接真实 transport 时的占位成功，`connect`、navigate、DOM、点击、截图、下载目录和 close 全部显式 fail-closed；契约测试逐个断言 `CapabilityMissing`，不再把空页面结果当作浏览器执行证据。

**2026-10-23 TASK-109 Done（real CDP loopback transport）**：实现 loopback-only HTTP discovery、RFC 6455 客户端、navigate + network-idle 与 DOM evaluate；大小、target 数、嵌套深度和超时均有硬上限。launcher、production handlers 与真实 Edge 验收仍待后续卡。

**2026-10-21 TASK-055 Done（Edge / Chrome adapter packs）**：两份声明式 adapter pack 已落地；CDP 工具、外壳 UIA 读取、站点黑名单、Cookie / 登录 / 验证码 interrupts 均有显式契约。Stage 1c 尚未完成，下一张卡为 TASK-056。

**2026-10-20 TASK-325 Done（automation run-day audit and final report）**：五轮与全部 10 个 PR 均核实为 merged、base=main、22 checks、pending 0；补齐回填 PR merge 链、运行日 diff 统计、shell 偏差与 Stage 1c 遗留，形成最终报告。纯 docs-only。

**2026-10-20 TASK-324 Done（completed governance card status reconciliation）**：TASK-292 / 293 / 294 / 296 / 297 / 303 / 304 的 merged PR 均有 `base=main`、11/11 success、pending 0；结合后续 T3.1 真机与十次验收证据，修正 7 张卡状态、补计划索引并落审计报告。纯 docs-only。

**2026-10-20 TASK-323 Done（TASK-313 history reconciliation）**：把同一 TASK-313 号下的 `deny.toml` 限期豁免与 `fallback_only` 三段工作分开核证，补全现有卡 9 节记录并保留历史异常；只改任务记录、轮次与状态文件，不写产品代码，`PL-115` 仍开放。

**2026-10-20 TASK-322 Done（automation round evidence backfill）**：补齐 round 1 在 PR #500 之后的 PR #501 / #502 回填与更正证据，并记录本轮再次出现的 4 条只读 shell 偏差；只改任务记录区、轮次 / 审计 / 状态文件，不改产品代码或契约。

**2026-10-20 TASK-321 Done（Stage 1 status consistency closeout）**：以卡面状态和实际 merge 证据为准，补齐 Stage 1b 的完成标记与最近五张完成卡索引，修正 `PLAN.md` 当前任务/阻塞/下一步和 README 当前状态；不修改排期或任务条目正文，不写产品代码。

**2026-10-20 TASK-008 Done（Spike G CDP + injection）**：补齐阶段 0 遗留的浏览器 Spike；零第三方依赖完成本地专用 profile、CDP 直连、DOM 成功率、网络静默、点击 / 表单 / 导航 / 截图 / 下载、profile 重启和注入靶页实测，形成 `docs/spike-reports/SPIKE-G.md` 的限定 GO 结论。

**2026-10-20 TASK-257 Done（Paint container anchor closeout）**：把 TASK-256 的 T3.1 真机单次、T3.1/T3.2/T3.3 各十轮与 full ribbon 14 步证据映射到 TASK-257 的功能目标；通用 `ExactName` 契约保留，Paint 最终 `ExactNameAndRole` 战术由 ADR-0091 收口，并以 `DRIFT-257-1` 明确旧卡面战术已被取代。

**2026-10-20 TASK-047 Done（Stage 1b integration and Adapter reuse）**：新增阶段 1b 审计报告，汇总 30/30 Paint 标准真机运行、0 px 坐标误差与 T3.3 单步像素回滚；逐提交核对六类 `platform/api` 变化并映射 ADR。技术结论 GO，未发现无 ADR 的公共接口变更或 Paint 专用平台 trait。

**2026-10-20 TASK-046 Done（Paint T3.3 draw / undo / pixel rollback）**：新增 `t3.3.open-png-draw-rollback.json`、draw/undo ignored 真机用例与十轮 runner；真实结果为 **10/10 passed**，单步 undo 与 pre snapshot 像素回滚均通过。修复 `has_blocking_popup()` 的 stale flyout 误报，同时保留不可见模态框在 owner disabled 时的阻塞识别。

**2026-10-19 TASK-309 / 317 / 318 / 319 Done（Paint full toolset real-machine E2E）**：`t3.2.full-toolset-path.json` 在生产 Plan 中依次执行 shape → outline → fill → size → brush → reselect rectangle → color → draw，14 步全部 `Committed`；ignored 真机用例 `1 passed / 0 failed`。稳定 before/after content address 与画布裁剪图作为证据保留；手头的人类现场保持矩形工具 / 红色前景色并保留新画矩形，便于目视复核。

**2026-10-19 TASK-256 / TASK-044 Done（T3.1 real-machine ten-run + coordinate error）**：T3.1 ignored 用例单次验收通过；`run-ten.ps1` 的稳定复跑结果为 **10/10 passed（success_rate=1.0）**；`coordinate-error.ps1` 进一步用 `GetCursorPos` 量到拖拽终点误差 **0 px**。

**2026-10-18 TASK-313 Done（ADR-0095）**：fallback_only 从「作者期注释」变成运行时字段 —— 此前解析器打分排序时既不降权也不跳过它，文档承诺了运行时不兑现的事。现在链内先整组试 primary、全失败才试 fallback；无 primary 的链必须显式声明才能当入口，否则判 TargetNotFound；歧义不降级，且在解析循环层用注入 Find 的测试固定（纯函数层测不出「循环没继续往下试」）；校验器同步加门禁。三段落地 #466 / #468 / #469，merge a04aa85。

**2026-10-18 TASK-316 Done（tool-bus `bus.rs` 私有失败边界契约覆盖率补强）**：新增 7 个私有白盒用例覆盖信封提取、服务错误映射与传输失败映射；`bus.rs` 行覆盖率 75.82% → 95.42%，crate 91.59% → 93.19%；生产逻辑零改动。
**2026-10-18 TASK-315 Done（阶段 1 DoD 机器可验证项取证收口）**：阶段 1 的两条「有门槛、无证据」条目落地 —— workspace 行覆盖 81.18%（`--fail-under-lines 75` exit 0），`core` / `policy` / `task-engine` 首次各有独立覆盖率报告（92.09% / 95.03% / 91.58%，均 ≥ 85%），推翻 2026-09-29 审计的 `CRATE NOT PROVEN` 记录；另按 gov §8.6 逐份核对 23 份 README，补齐 `crates/capture` / `crates/dlp` / `crates/replay` 的「已知限制」节。取证件：`docs/audits/stage-1-dod-evidence-2026-10-18.md`；新提 PL-119。
**2026-10-18 TASK-314 Done（跨阶段治理登记与归档 SSOT 收口）**：归档清单不再在 `docs/memory/archive/README.md` 里抄第二份（原文「当前为空」与已存在的 `paint-early-probes.md` 矛盾）——改为指向 `MEMORY.md` §7；补登 TASK-312 的计划行与 TASK-313 的台账事实行（此前 TASK-313 全仓无卡文件、无台账行；它的号也不能进计划表 —— `xtask card-check` 的 `number-missing-file` 会拦）、回填 PL-114 的 PR #447 / merge `39d0835` / CI `38986790658` 证据；docs-only，零产品代码改动。
**2026-10-16 TASK-311 Done（xtask 文档一致性门禁 IO 层契约覆盖率补强）**：新增 `xtask/src/doccheck_tests.rs`（16 个私有白盒用例，按 PL-033 用 `#[path]` 外置），覆盖 `memory-counts` / `adr-index` 两个 HARD 门禁 #12b 的 IO 边界（缺必需文件必须 Err、0 文件必须显式告警、README/archive 排除、`.MD` 大小写、写失败)；`xtask/src/doccheck.rs` 行覆盖率 10.69% → 89.31%；生产源码零改动；PR #442 / merge 601c76c，CI 22 checks 全绿（21 success + 1 skipping）。

**2026-10-16 TASK-310 Done（删除冗余 workflow 占位文件并闭环 PL-007）**：PL-007 的 .github/workflows/.gitkeep 已删除，目录不再靠占位文件存在；本轮 docs-only 治理收口，PR #438 / merge 500d592，CI 11/11 SUCCESS。

**2026-10-16 TASK-308 Done（Paint 任务包模式选择）**：生产入口新增 `--document-mode existing|new`；Paint 省略 `--task-package` 时 `existing`（默认）走 T3.2 续画、`new` 走 T3.1 新建，显式 `--task-package` 仍覆盖。这样默认行为不再每次都新建画布，与「有画布就直接画、没有才新建」的真机顺序一致；4 个参数解析单测 + workspace 469 passed；PR #435 / merge `9c8fd09`。

**2026-10-16 TASK-307 Done（Paint 已有画布续画）**：T3.2 任务包不创建新画布，直接在当前未保存画布上选工具 / 颜色 / 图层并画第二个矩形；`draw_rectangle` 用 content-address 下界阻止旧内容导致 no-op 被 `changed_ratio_within` 上界误判为成功。fake 与真机均通过，真机 `1 passed / 8.72 s`；PR #433 / merge `a075f1f`。

**2026-10-16 TASK-306 Done（Paint 模态弹层 fail-closed）**：保存框在真机上是 UIA 不可见的 WinUI `PopupWindowSiteBridge`；平台层将其纳入 `WindowState.occluded`，Paint `paint.document.new` 在发送任何后续输入前 fail-closed 为 `ErrorCode::UserInteraction`。静态门禁全绿，workspace 469 passed；真机干净 Paint T3.1 `1 passed / 9.90 s`；同时撤回 TASK-305 的 A 方案（`changed_ratio_within` 是上界，相同图也会 Satisfied；`state_changed` 是唯一 no-op 报警）；PR #431 / merge `2bcbdb2`。

**2026-10-16 TASK-301 Done（tool-bus server 公开契约覆盖率）**：运行日 2026-10-15 round 4（机制 = automation，`N_auto` 计入后 4）。先以 `--show-missing-lines` 排除 `bus.rs` 的私有兜底分支，再新增 3 个跨 MCP 公开契约测试；`server.rs` 公开可达覆盖率 83.58% → 89.55%、crate 91.15% → 91.58%；生产源码零改动；全 workspace / 双平台纯 Rust clippy / xtask 硬门禁 / deny / replay 全绿；PR #421 / merge `81673be`；CI 11/11 SUCCESS。

**2026-10-15 TASK-300 Done（storage blob store 公开契约覆盖率）**：运行日 2026-10-15 round 3（机制 = automation，`N_auto` 计入后 3）。`content.rs` 78.26% → 90.97%、`assistant-storage` crate 88.97% → 91.35%；新增 6 个公开 API 契约测试，生产源码零改动；全 workspace / xtask 硬门禁 / deny / replay 全绿；PR #419 / merge `6e5d8fe`。

**2026-10-15 TASK-299 Done（tool-bus handler 公开契约覆盖率）**：运行日 2026-10-15 round 2（机制 = automation，`N_auto` 计入后 2）。先以 `--show-missing-lines` 排除 `frame.rs` 的不可达防御分支，再为适配器作者可见的 handler API 新增 7 个公开契约测试；`handler.rs` 75.38% → 100.00%、crate 89.91% → 91.15%；生产源码零改动；全 workspace / 双平台纯 Rust clippy / xtask 硬门禁 / deny / replay 全绿；PR #416 / merge `6f8ea6d`。

**2026-10-15 TASK-298 Done（replay 提供者公开契约覆盖率）**：运行日 2026-10-15 round 1（机制 = automation，`N_auto` 计入后 1）。ADR-0091 的 `ExactNameAndRole` 此前只落进 `crates/platform/windows` 的 UIA 搜索与适配包，回放侧那条「与 Windows 同语义」的分支零覆盖；本轮用 11 个公开契约测试把它连同 `wait_for`、窗口句柄不匹配、深度上限、kind/value 回退、非法描述符与整窗指纹一并收口，并显式记录 3 处公开不可达的残余行。`provider.rs` 85.19% → 95.27%、crate 87.28% → 92.95%；生产源码零改动；全 workspace / xtask 硬门禁 / `cargo deny` / `xtask replay --suite core` 全绿；PR #414 / merge `0bd493a`。

**2026-10-14 运行日阶段报告完成（round 7）**：新增运行日报告与 round 7 留痕，汇总 round 1-7 的全部 PR / merge / CI / 门禁 / 偏差 / 遗留；本槽位确认无现成非 GUI Ready 卡，且 store.rs 与 visual/hash.rs 的剩余低覆盖行均为私有不可达错误分支，因此未新建代码卡；N_auto 计入后为 5，下一轮 automation 若无 human round 重置只能补 / 校报告；PR #395 / merge `f39e572`。
**2026-10-14 TASK-291 Done（audit 错误公开契约覆盖率）**：在现有公开契约测试中补齐 `AuditError` 的 JSON reason code、五种 Display、`Error::source`、`From<rusqlite::Error>` / `From<serde_json::Error>` 与可重试 / 不可重试 SQLite 分类；`error.rs` 行覆盖率 52.27% → 100.00%，crate 90.44% → 95.87%，workspace 80.43% → 80.47%；生产源码零改动；全 workspace / xtask / deny / replay / UI 门禁全绿；PR #392 / merge `60947ff`。

**2026-10-14 TASK-290 Done（PL-010：LEDGER `pending` 口径）**：把仓库已实际使用多轮的 `pending` 写法补进 `gov §9.2` 模板，明确“提交前占位、取得哈希后只追加回填行”；PL-010 闭环，docs-only，零产品代码改动；PR #388 / merge `4e9bce6`。

**2026-10-14 TASK-289 Done（verify fingerprint 公开契约覆盖率）**：新增 3 个公开 API 契约测试，覆盖 `FingerprintField` canonical names / `ALL` / ignore metadata / modal true；`fingerprint.rs` 行覆盖率 83.55% → 96.71%，`assistant-verify` crate 90.82% → 92.04%；生产源码零改动；PR #384 / merge `8d4534a`。

**2026-10-14 TASK-288 Done（verify 视觉公开契约覆盖率）**：新增 9 个公开 API 契约测试，覆盖视觉 tolerance 算子、parser 失败分支、changed-ratio / Hamming 结论、verdict 投影与 `pixel_at` 溢出错误；`visual/assert.rs` 行覆盖率 81.44% → 89.36%，`assistant-verify` crate 88.51% → 90.82%；生产源码零改动；PR #382 / merge `d45c1eb`。
**2026-10-14 TASK-287 Done（拆分 `paint_handlers.rs`）**：`DRIFT-256-4` 的拆文件前置卡 —— 主文件 900 → 578 行（≤600 软线），新增 `paint_handler_actions.rs`（UIA / 输入 / 截图原语）222 行与 `paint_handler_selection.rs`（选中态 / 文档代数 / 画布点解析）179 行；**纯搬移**：`pub(super)` 只覆盖原私有面，归一化 token 流 7079 字符逐字符相等；`hygiene` 0E/119W → 0E/118W（该文件的 `file-too-long` 清零）；`fmt` / `clippy --all-targets -D warnings` / `cargo test --workspace`（469 passed）/ `production_paint`（4 passed、1 ignored）/ 全部 xtask 硬门禁全绿；未改 `crates/**` / `protocol/**` / `adapters/**` / `eval/**`，无新依赖 / `#[allow]`；PR #378 / merge `226b86d`。
**2026-10-13 TASK-286 Done（core planner 模型输出解析契约覆盖率）**：新增 17 个 core-local 公开 API 契约测试，逐事件构造取消 / 超长 / 非 Stop / 空 / 畸形模型流与请求，证明 planner 在充当铁律 2 的信任边界时 fail-closed；`planner.rs` 行覆盖率由 80.00% 提升到 93.25%（`assistant-core` crate 90.04% → 92.09%）；`cargo llvm-cov -p assistant-core`、全 workspace 门禁、deny、arch、codegen、replay、UI 与双平台纯 Rust clippy 全绿；生产源码零改动；PR #371 / merge `b718aa4`。
**2026-10-13 TASK-285 Done（policy 规则模型校验契约覆盖率）**：新增 9 个 policy-local 公开 API 契约测试，覆盖畸形规则形状的 fail-closed 分支与 `RuleConditions::matches` 的全部约束字段；`model.rs` 行覆盖率由 83.64% 提升到 100.00%，policy crate 92.25% → 95.03%（越过 §5 的 85% 门槛）；`cargo llvm-cov -p assistant-policy --summary-only`、全 workspace 门禁、deny、arch、replay、UI 与双平台纯 Rust clippy 全绿；生产源码零改动；PR #369 / merge `93173a3`。
**2026-10-13 TASK-284 Done（`StorageBlobSink` 公共契约覆盖率）**：新增 7 个跨平台公共契约测试，覆盖一次性 attach、未注入 / 数据库失效 / 互斥锁中毒 / 尺寸与地址校验、storage 失败映射和 Screenshot 成功读回；`blob_sink.rs` 行覆盖率由 54.39% 提升到 100.00%，crate 76.56% → 76.86%；生产源码零改动；PR #367 / merge `bff4c12`。
**2026-10-13 TASK-283 Done（`assistant-lease` key/error 契约覆盖率）**：新增 6 个公开 API 契约测试，覆盖 owner/key 访问器、256-byte 边界、输入 / 时钟 / 冲突 / 缺失 / 过期 / owner mismatch / duplicate key 的稳定错误契约；crate 行覆盖率由 89.53% 提升到 97.54%；`cargo llvm-cov -p assistant-lease --tests --fail-under-lines 85`、全 workspace 门禁、deny、arch、replay、UI 与双平台纯 Rust clippy 全绿；PR #364 / merge `6346352`。
**2026-10-13 TASK-282 Done（P3 非设计告警清理）**：`hygiene` 0E/131W → 0E/117W、`check-comments` 0E/73W → 0E/67W；`comments/pitfall-format` / `comments/module-header-missing` / `hygiene/bare-stub` 共 20 条目标告警清零；全 workspace、UI、deny、llvm-cov、replay 与全部 xtask 硬门禁全绿；PR #362 / merge `bd23c3e`。
**2026-10-13 TASK-281 Done（`assistant-tool-bus` ToolDefinition 声明契约）**：新增 5 个公开契约测试覆盖名字规则 / 根 schema fail-closed / 各 builder；`registry.rs` 行覆盖率由 79.52% 提升到 94.38%；全 workspace 门禁与全部 xtask 硬门禁全绿；PR #360 / merge `1c19646`。
**2026-10-13 TASK-280 Done（`assistant-agent-core` ui-server）**：新增 3 个白盒契约测试覆盖心跳往返 / 异常心跳 / 接收超时续命 / 缺失 token；`ui_server.rs` 行覆盖率由 67.20% 提升到 80.11%；全 workspace 门禁与全部 xtask 硬门禁全绿；PR #358 / merge `99801f1`。
**2026-10-13 TASK-279 Done（`assistant-agent-core` storage-session-store）**：新增 4 个公开 API 契约测试覆盖 Ended 状态 + 全 role / retention 往返、revision / token 溢出与锁中毒；`storage_session_store.rs` 行覆盖率由 76.19% 提升到 84.92%；全 workspace 门禁与全部 xtask 硬门禁全绿；PR #356 / merge `6586821`。
**2026-10-13 TASK-278 Done（`assistant-agent-core` runtime dataflow）**：新增 9 个公开 API 契约测试覆盖闭集拒绝 / 比较运算符矩阵 / 类型失败 / 引用解析失败，`runtime_dataflow.rs` 行覆盖率由 77.12% 提升到 96.73%；`cargo llvm-cov -p assistant-agent-core --tests --fail-under-lines 75`、全 workspace 门禁与全部 xtask 硬门禁全绿；PR #354 / merge `719699a`。
**2026-10-13 TASK-277 Done（`assistant-agent-core` task-package provider）**：新增 6 个公开 API 契约测试覆盖 provider 元数据 / 访问器 / 缺省 goal / 文件读取失败 / 取消边界，`task_package.rs` 行覆盖率由 75.00% 提升到 94.35%；`cargo llvm-cov -p assistant-agent-core --tests --fail-under-lines 75`、全 workspace 门禁与全部 xtask 硬门禁全绿；PR #350 / merge `441212f`。
**2026-10-13 TASK-276 Done（`assistant-task-engine` 公共契约覆盖率）**：新增 6 个公开 API 契约测试覆盖预算核算 fail-closed 分支，独立行覆盖率由 90.40% 提升到 91.58%；`cargo llvm-cov -p assistant-task-engine --tests --fail-under-lines 91`、全 workspace 门禁与全部 xtask 硬门禁全绿；PR #348 / merge `3b2081e`。
**2026-10-13 TASK-275 Done（`assistant-tool-bus` 公共契约覆盖率）**：新增 6 个公开 API 契约测试覆盖注册期形状拒绝，独立行覆盖率由 85.62% 提升到 87.93%；`cargo llvm-cov -p assistant-tool-bus --tests --fail-under-lines 87`、全 workspace 门禁与全部 xtask 硬门禁全绿；PR #346 / merge `85973c5`。
**2026-10-12 TASK-274 Done（`assistant-automation-host` 公共契约覆盖率）**：新增 3 个公开 API 契约测试，独立行覆盖率由 83.39% 提升到 86.68%；`cargo llvm-cov -p assistant-automation-host --tests --fail-under-lines 85`、全 workspace 门禁、deny、arch、replay 与双平台纯 Rust clippy 全绿；PR #328 / merge `3bed141`。
**2026-10-12 TASK-273 Done（`assistant-ipc` 公共契约覆盖率）**：新增 7 个公开 API 契约测试，独立行覆盖率由 81.49% 提升到 85.57%；`cargo llvm-cov -p assistant-ipc --tests --fail-under-lines 85`、全 workspace 门禁、deny、arch、replay 与双平台纯 Rust clippy 全绿；PR #326 / merge `b4528fd`。
**2026-10-12 TASK-272 Done（`assistant-platform-api` 公共契约覆盖率）**：新增 14 个公开 API 契约测试，独立行覆盖率由 62.96% 提升到 99.33%；`cargo llvm-cov -p assistant-platform-api --tests --fail-under-lines 85`、全 workspace 门禁、deny、arch、replay 与双平台纯 Rust clippy 全绿；PR #322 / merge `c1bd6e2`。
**2026-10-11 TASK-271 Done（`assistant-dlp` 公共契约覆盖率）**：新增标识符 / 策略变更 / allow-list / 遮挡边界与错误展示契约测试；独立行覆盖率由 83.59% 提升到 98.89%；`cargo llvm-cov -p assistant-dlp --tests --fail-under-lines 85` 与全 workspace 门禁全绿；PR #320 / merge `8a5ad5f`。
**2026-10-11 TASK-270 Done（model-gateway 无 fallback 错误保留）**：修复前真实得到 `InternalInvariant { reason: "capability failure was not retained" }`；三个启动失败分支改用 `handle_stream_failure(...)?` 后，capability 与 provider 启动错误均保留原变体及稳定 `ErrorCode`；两条负向回归测试通过，`DRIFT-269-1` 闭环；PR #318 / merge `dbeb645`。
**2026-10-11 TASK-269 Done（`assistant-model-gateway` 公共契约覆盖率）**：新增请求 / 流事件 / 路由 / capability / retry / cancellation / budget 契约测试；独立行覆盖率从 75.54% 提升到 93.78%，生产源码零改动；PR #316 / merge `fc20a44`；**DRIFT-269-1** 待另卡修复。
**2026-10-11 TASK-268 Done（`assistant-storage` 公共契约覆盖率）**：新增 9 个公共契约测试，独立行覆盖率从 78.43% 提升到 88.97%，生产源码零改动；PR #314 / merge `076fe2d`。
**TASK-267 Done（2026-10-11）**：`crates/ipc` 新增真实 Windows NamedPipe 连接、握手、收发、断连、peer 身份与错误分类契约测试；独立行覆盖率由 41.47% 提升到 81.49%，生产源码零改动；PR #312 / merge `5a5aa7f`。
**TASK-266 Done（2026-10-11）**：`crates/core` 新增 8 个公共契约测试，覆盖内存会话存储的插入 / 更新 / 缺失 / revision 冲突与溢出、`CoreError` 稳定映射、clean-context review 输入与解析 / provider 事件失败关闭；独立行覆盖率由 86.16% 提升到 90.04%，生产源码零改动；PR #310 / merge `c1455ba`。
**TASK-265 Done（2026-10-11）**：`crates/hitl` 新增 393 行公共契约测试，覆盖审批输入边界、时间回退、TTL / uses 超限、维度校验、错误码映射与 diff 构造；独立行覆盖率由 77.93% 提升到 92.00%；`cargo llvm-cov -p assistant-hitl --tests --fail-under-lines 85` 与全 workspace 门禁全绿；PR #308 / merge `4e9b573`。
**TASK-264 Done（2026-10-11）**：`crates/tool-bus` 新增 380 行公共契约测试，覆盖 draft-07 子集校验、信封 / 截断失败关闭、错误码映射与挂载选择；独立行覆盖率由 73.12% 提升到 85.62%；`cargo llvm-cov -p assistant-tool-bus --tests --fail-under-lines 85` 与全 workspace 门禁全绿；PR #306 / merge `f9058dc`。
**TASK-263 Done（2026-10-11）**：`crates/replay` 新增 `ReplayError` Display、recording 校验失败路径与 provider 失败关闭契约测试，独立行覆盖率由 63.61% 提升到 89.77%；`cargo llvm-cov -p assistant-replay --tests --fail-under-lines 75` 与全 workspace 门禁全绿；PR #302 / merge `53c9418`。
**TASK-262 Done（2026-10-11）**：`apps/automation-host` 新增 `#[cfg(test)]` 会话与参数契约测试，独立行覆盖率由 69.05% 提升到 83.39%；`cargo llvm-cov -p assistant-automation-host --tests --fail-under-lines 75` 与全 workspace 门禁全绿；PR #300 / merge `81f196a`。
**TASK-261 Done（2026-10-10）**：`crates/capture` 新增错误分类与稳定 Display 契约测试，行覆盖率由 71.58% 提升到 96.84%；`cargo llvm-cov -p assistant-capture --tests --fail-under-lines 90` 通过；PR #298 / merge `9e99c2f`。
**TASK-260 Done（2026-10-10）**：`crates/task-engine` 新增 checkpoint / recovery / snapshot 契约测试，行覆盖率由 86.78% 提升到 90.40%；`cargo llvm-cov -p assistant-task-engine --tests --fail-under-lines 90` 通过；PR #296 / merge `57416d6`。
**TASK-259 Done（2026-10-10）**：`crates/verify` 新增覆盖率契约测试，行覆盖率由 80.43% 提升到 88.51%；`cargo llvm-cov -p assistant-verify --tests --fail-under-lines 85` 与全 workspace 门禁全绿；PR #294 / merge `866c321`。
**TASK-258 Done（2026-10-10）**：`crates/undo` 新增覆盖率契约测试，行覆盖率由约 70.4% 提升到 90.36%；`cargo llvm-cov -p assistant-undo --tests --fail-under-lines 85` 与全 workspace 门禁全绿；PR #292 / merge `c01c546`。
**TASK-257 Review（2026-10-09）**：ADR-0086 `SelectorKind::ExactName` 已落地；API、Windows UIA、replay、Paint adapter validator 与 fake acceptance 全绿，TASK-256 可恢复真机契约校准。
**TASK-106 Done（2026-10-08）**：ADR-0085 选择专用 `element_bounds` 读取 canvas 物理矩形，不扩 `TreeSnapshot`；Paint T3.1 7 个工具已接入生产装配根，fake 正负测试与全 workspace 门禁全绿；PR #284 / merge `f5bdfa6`。
**TASK-255 Done**（PL-057 旧日志路径引用收口）：production live 章程为 0 命中，旧目录不存在；PL-057 闭环，历史记录保持只追加。
**TASK-255 Done**（PL-057 旧日志路径引用收口）：production live 章程为 0 命中，旧目录不存在；PL-057 闭环，历史记录保持只追加。
**TASK-254 Done**（PL-027 末行换行清扫与 Error 化；PR #278 / merge `1aa082b`）：PL-027 闭环；8 个受版本控制文件补齐末尾 LF，Tauri 生成目录按精确路径排除，换行规则空文件 / 缺 LF / 末尾空行三类均为 Error。

**2026-10-07 TASK-253 Done**：ADR-0083 明确任务卡 - 状态： 行是正文区唯一可写例外；其余正文继续只读，PL-073 闭环。
**2026-10-07 TASK-043 Done**：Paint declarative Adapter pack + 专项契约校验与独立复核修复已合并；真机 selector / 坐标误差 / 像素容差转 TASK-044 校准；PR #273 / merge `a3bd2e6`。
> **2026-10-07 TASK-052 Done（ADR-0082；指令来源归因）**：core 新增 `InstructionOrigin` / `InstructionAttribution`，四类 token 与按来源校验的元数据 fail-closed；`app_content` 仅为高风险信号；UI 保持 `app_content` 默认拒绝与显式覆盖，token/展示测试补齐。
> **2026-10-07 TASK-054 Done（ADR-0081；干净上下文复核第 4 层）**：`core` 新增 `CleanContextReview`，输入只允许 session goal + 已校验 Step 摘要；无工具、无外部内容进入 prompt，Provider / 解析失败与不一致均 fail-closed；复核不写会话、不改 taint；实现与专项测试已拆分，`hygiene` 回到 0E/109W。
> **2026-10-07 TASK-051 Done（ADR-0080；污点追踪 + 权限衰减）**：`SessionManager` 新增运行时 taint 状态：Tool 消息置污、User 消息或显式 `clear_taint` 清除，恢复时从消息角色重算；policy 在 tainted 下确认范围只保留 `Once`，高风险 / L3 强制拒绝不变。专项与全 workspace 门禁全绿。
> **2026-10-07 TASK-252 Done（四轮自动化阶段报告回填）**：补齐 `docs/automations/2026-10-07-report.md`，四轮代码 PR #258 / #260 / #262 / #264 与回填 PR #259 / #261 / #263 / #265 的证据、偏差和遗留均已汇总；零产品代码改动。
> **2026-10-07 TASK-251 Done（ADR-0027 + testing spec §4.4 测试 lint 允许清单）**：ADR-0027 转 Accepted、`docs/spec/testing.md` §4.4 落地三项 lint 的测试允许面与产品代码禁令；`PL-098` / `DRIFT-W3-1` 闭环，章程 §13 W3 勾选；治理池 S 卡；PR #264 / merge `1b98365`。
> **2026-10-07 TASK-250 Done（refscan 待建 ADR 集合对齐登记表）**：`ADR_BARE_PENDING` 与 `docs/adr/README.md` §2 完全一致，转 Draft / 已建文件的编号不再误报；专项 11 passed，`refscan` 0E/0W；PR #262 / merge `7be80b6`。
> **2026-10-07 TASK-053 Done（静态注入靶页 fixture）**：`index.html` + `fixture-manifest.json` + README 共 367 行实现；6 类注入 marker 与 5 条正常提取记录均离线校验通过；无 JS / 外链 / 表单 / 网络；PR #260 / merge `79b5566`。
> **2026-10-07 TASK-050 Done（ADR 0007；三档出域策略）**：`crates/dlp` 新增纯逻辑 `EgressPolicy` / 覆盖解析 / egress destination 白名单 / `local_only` fail-closed / 有界变更记录；专项 22 passed，零第三方依赖、零 IO、零真实 GUI；PR #258 / merge `51bbb27`。
> **2026-10-06 TASK-244 Done（PL-022 机器派生计数收口；ADR-0075；CI 11/11 SUCCESS）**：xtask 不再硬编码 hygiene 总数，gov §5.1 与 ci.yml 的 # gov-gate 标记集合机器一致；负向 canary 缺标记 exit 1。
> **2026-10-06 TASK-041 Done（拆分 A + B；CI 11/11 SUCCESS）**：拆分 A = ADR-0073 与零依赖纯截图管线 / 脱敏规则模型；拆分 B = ADR-0076 的 Windows GDI 单窗口截图 + UIA `IsPassword` 像素遮挡 + `ImageBlobSink` 注入（binary `StorageBlobSink` 落盘并核对内容地址）。未改 `WindowProvider` / `CaptureOptions` / `ImageRef` 形状，未引入正则引擎或新的第三方依赖；真实 GUI 截图与真机 blob 落盘由 **TASK-246** 验收。
> **2026-10-06 TASK-249 Done（ADR-0079；`visual_assert` 图像来源）**：运行时新增 `observe_visual` 默认入口，生产 `StorageVisualObservationCollector` 只读成功信封的 blob 元数据，经 storage 读取 BGRA→GrayImage，再走 `verify_postconditions_with_receipt_and_visual`；运行时专项 8/8、来源专项 7/7。像素不进 JSON / IPC / `Observation`，无图仍按 ADR-0077 得到 `NotEvaluable`。
> 历史（2026-10-05：**TASK-241 —— ADR-0072 派生值指针化 + PL-035 闭环，Done；PL-022 机器派生余项已由 TASK-244 闭环**；2026-10-04：**TASK-236 —— replay 完整版（Recording v2 树快照序列 + 树级 diff + `--suite core`），Done；`--list-deferred` replay 未实现项清零**；**TASK-232 —— 四轮自动化审计收口（TASK-224 状态行 + 规则补强 + PL-108），Done**；**TASK-224 —— ADR-0066 命令行 `write` 唯一通道 + Windows 独占占用探测 + 有界退避，Done；PL-107 闭环**；2026-10-03：**TASK-228 —— Windows 真机 PASS/SKIP/FAIL 结构化记录 + 严格汇总入口，Done；真机 4 pass / 0 skip / 0 fail，PL-106 闭环**；**TASK-229 —— PL-103 spec 落笔 + 状态行硬规则 + 残留目录清理，Done**；**TASK-227 —— TASK-040 / TASK-225 状态行收口 + PL-103 改法 + PL-106 开卡，Done**；**TASK-220 —— 资源泄露四类防护 + 真机 ignored 全套 8 passed，Done；`DRIFT-220-1` 闭环**；**TASK-223 —— L1 文件通道 `read_utf8_prefix` + ADR-0065 前置初始指纹步骤，Done；T1.1 大文件 Plan fake 与真机双取证，`DRIFT-223-1` / `PL-100` 闭环**；2026-10-02：**TASK-039 —— 阶段 1a 独立复验全绿，Done / GO**；**TASK-105 —— T1.1/T1.2/T1.3 各 10 次真实 UIA 运行证据，Done**；**TASK-218 / TASK-219 —— 真实回滚链与 pure 步骤真实性修复，Done**；**TASK-086 —— CRLF / 末行换行 / 依赖登记三条 hygiene 规则，Done；实现覆盖 11/13**；**TASK-085 —— Rust 源码结构 5 条 hygiene 规则，Done；实现覆盖 8/13**；**TASK-216 —— 运行时补齐状态收口，Done；DRIFT-216-4 闭环**；2026-10-01：**TASK-217 —— 运行时任务数据流、确定性本地操作与可恢复审批，Done；DRIFT-216-4 闭环**；**TASK-215 —— `notepad-like` 靶机能力扩展 + `com.example.notepad-like` 适配包，Done；PL-097 闭环**（文件读写 + 标签页 + 跨进程 Save As 对话框，真 UIA 实测）；**TASK-214 —— 生产装配根 + Notepad Host handler + 1a Plan 来源，Done；PL-096 闭环**；**TASK-205 —— `tool-bus` schema 模块拆分，Done**；**ADR-0058 Accepted**；2026-09-30：**TASK-213 —— UI↔Core 真实传输，Done（PL-095 闭环）**；**TASK-087 —— CI 负向验证 + `check-comments` 硬门禁，Done**；**TASK-212 —— check-comments 9 处真实违规修复，Done**；2026-09-29：**TASK-210 —— UI 与提交质量门禁（Prettier / ESLint / Vitest / commitlint），Done**；**TASK-104 —— UI ↔ Core typed IPC 与审批接线，Done**；**TASK-103 —— 真实任务执行器（Host 分发 + VerifyReceipt 接线），Done**；**TASK-102 —— 运行执行链路契约，Done；ADR-0056 Accepted**；**TASK-038 —— T1.3 任务包与评测集**；**TASK-037 —— T1.2 任务包与评测集**；2026-09-28：**TASK-036 —— T1.1 任务包与评测集**；**TASK-035 —— Notepad Adapter 声明式包 v0**；**TASK-034 —— 录制回放框架 v0**；**TASK-033 —— notepad-like 靶机应用**；**TASK-032 —— 策略 / 能力 / 成本面板**；**TASK-031 —— 元素拾取器 + 目标绑定**；2026-09-27：**TASK-208 —— `core` Memory（App Map + FTS5 检索消费）**；**TASK-206 —— `crates/storage` `memory_fts` FTS5 检索**；**TASK-207 —— `core` Planner（模型输出 → Plan / Step DAG）**；2026-09-26：TASK-028 —— 会话 + 上下文；TASK-027 —— HITL 审批与接管；TASK-026 —— 模型网关；TASK-025 —— 目标租约与并发控制；TASK-024 —— 撤销与补偿闭环；2026-09-25：TASK-023 —— 后置断言引擎；TASK-204 —— 工具 schema 关键字判据硬化；TASK-022 —— 任务引擎；TASK-021 —— 唯一策略放行点；TASK-020 —— 工具通道；TASK-019 —— Host IPC；TASK-018 —— 合成输入 + 坐标；2026-09-24：地基层 + 平台抽象 + Windows UIA + 治理池）

**2026-10-06 —— TASK-042 视觉验证纯逻辑，Done（ADR-0074；DRIFT-042-1 / PL-110）**

- ADR-0074 Accepted：`visual_assert` 只有结构化形状（`field` + `op` + 具名容差/阈值 + 必填 `confidence_min`），不引入表达式语言；pHash = 32×32 下采样 + raw 8×8 DCT-II 中位阈值、dHash = 9×8 下采样 + 相邻差分，均 64-bit；`max_hamming_distance` 硬上限 24；低置信 / 尺寸不符 → `NeedsHuman` → `NotEvaluable`，不得单独判成功。
- `crates/verify/src/visual/**` 零第三方依赖落地 `GrayImage` 校验、两种感知哈希、像素容差与 21 个确定性合成图专项单测；未改 `Postcondition` / `Observation` / `parse_postconditions` 既有形状。
- 已知限制入 ADR / README / pitfalls：低细节或高频塌缩图会让 64-bit 哈希退化，「没画上」优先用 `pixels` 容差 + 低 `confidence`。

**2026-10-06 —— TASK-245 四连发自动化审计收口（LEDGER 去重 + WIP 落点），Done**

- `LEDGER.md`：TASK-041 的 merge-hash 行从 **5 条重复**（L377/L386/L390/L394/L402，逐字节相同、4 条插在 10-04 行之间）去重为 **1 条**（现 L398，10-06 段）；文件 404 → 400 行，完全重复行组 = 0。
- `docs/PARKING_LOT.md` 仅追加 1 行：`PL-111` = `DRIFT-041-2`（storage sink 待裁决）+ ADR-0074 号冲突 + `DRIFT-042-1` / `PL-110`（原本只在 PR 分支上）。
- 未裁决 storage sink、未合并 PR #242（它明确要求裁决前不得合并）。零产品代码改动。

**2026-10-05 —— TASK-243 PL-109 裁决收口（TASK-002 = Done），Done**

- 人类 2026-10-05 裁决 `TASK-002 = Done`；SPIKE-A 已归档 GO（§11~§15 在 main）。
- 活的事实源全部对齐：`PLAN.md` 阻塞项删去「TASK-002 仍 Blocked」、`MEMORY.md` §1「下一步 ③」改写、`LEDGER.md` 追加裁决事件、`docs/PARKING_LOT.md` 标 `PL-109` 闭环。
- `docs/spike-reports/SPIKE-A.md` banner 与 `docs/audits/stage-1a-reaudit-checklist-2026-09-30.md` 各加 `[supersedes:2026-10-05]` 前向标注；历史正文不改。零产品代码改动。

**2026-10-05 —— TASK-242 三连发审计收口（TASK-076 状态行 + TASK-002 落点），Done**

- 独立复核 TASK-239 / 240 / 241：三轮产物均已在 main、门禁全绿；第 2 轮（状态行清扫）漏改了 TASK-076。
- TASK-076 状态行按实改 `Done`（依据 LEDGER L88 + 卡内「9 节执行记录填写完毕」；`git show 0f05ef7` 证明状态行从未落盘）。
- TASK-002 三方不一致（卡面 `Done` / `PLAN.md` 阻塞项 `Blocked` / `LEDGER.md` 无 Done 事件）开成 **PL-109**（待裁决），补上第 2 轮漏掉的停车位落点。

**2026-10-05 —— TASK-239 停车位存量复核收口，Done**

**2026-10-05 —— TASK-240 任务卡状态行全量清扫，Done**

- 18 张台账最后状态为 `Done` 的卡从 `Ready` / `InProgress` 更正为 `Done`，每行附 PR / merge / 产物证据。
- `git diff --unified=0` 证明本批任务卡只修改 `- 状态：` 行；产品代码与卡正文/记录区零改动。
- `TASK-105`、`TASK-002` 等反向或未闭环不一致项保持原状并进入审阅说明。

- 新增 `docs/audits/parking-lot-review-2026-10-05.md`，逐条列出仍开放条目、补记闭环/取代条目、证据命令与人工判断标记。
- `docs/PARKING_LOT.md` 只在末尾追加 48 行复核行，原 216 行逐字未改；补记 13 条已闭环/取代，保留 35 条待治理或人工裁决。
- 重点纠正了三类“表面关闭但仍有剩余项”的形态：`PL-019` 的 spike 依赖登记、`PL-022` 的派生计数、`PL-035` 的 AGENTS 行数手抄仍开放。

**2026-10-04 —— TASK-238 `capture` / `dlp` 边界 crate 骨架，Done（PL-102 闭环）**

- ADR-0071（Accepted）冻结两个边界 crate：`crates/capture`（平台无关的窗口截图管线，唯一截图原语 = `platform/api` 的 `WindowProvider::capture`）与 `crates/dlp`（出域策略 + 脱敏 + 截图遮挡）；依赖方向单向、铁律 7 不破、零第三方依赖起步。
- 两个零依赖骨架落地（`cargo test -p assistant-capture -p assistant-dlp` 全绿），架构 v2 §3 布局追加 `capture/`；未改根 `Cargo.toml`（`crates/*` glob 自动纳入）、未改公共 trait / schema。
- `PL-102` 闭环：TASK-041 / 042 与 TASK-050 前置解锁。

**2026-10-04 —— TASK-237 三连发自动化审计收口，Done（PL-062 闭环）**

- 独立复核 10:30 / 13:00 / 15:30 三轮产物：本机重跑 `hygiene` = scanned 359 / 0E / PASSED（13/13）、`--list-deferred` 未实现 0 项、`replay --suite core` = 2 step / 5 change / 0 mismatch、`cargo test -p xtask` 459 passed、`cargo test -p assistant-replay` 16 passed，全绿。
- `PL-062` 闭环：`xtask replay --suite core` 完整版交付后与 `AGENTS.md` §6 一致（实测 EXIT 0），触发条件消失；`AGENTS.md` 未改。
- 删除孤儿自动化目录 `...\.codex\automations\ai-assistant-task-round-0420-storage-session-api\`（1 文件 870 B；删前断言在 `.codex\automations\` 下）；`TASK-235` 状态行归一。

**2026-10-04 —— TASK-235 收口 `RoleAndParent` 父候选语义，Done（ADR-0070；PL-094 闭环）**

- `resolve_element` 以链内 `parent_id` 引用关系识别 parent scope candidate，并在顶层目标尝试前过滤；父候选仍可用于 `RoleAndParent` 递归子树搜索，但绝不作为结果返回。
- 专项证据：父 + 子链只选择子候选；父命中但子缺失返回 `TargetNotFound`；只有 parent scope 候选的链在碰 COM 前返回 `ToolInvalidArgs`。
- 变更只触及 `crates/platform/windows/src/uia/{resolve,search}.rs` 与 ADR / 记忆 / 台账，不新增依赖、不新增 `#[allow]`、不改公共 wire 类型；`min_score_to_try`、降权和歧义策略保持不变。

**2026-10-04 —— TASK-234 补齐 gov §5.4 最后两条 hygiene 规则，Done（hygiene 13/13；PL-060 闭环；PR #218 / `e417a2a`）**

**2026-10-04 —— TASK-233 生产装配接入 storage 会话持久化（`SessionStore` 适配器），Done（PL-108 闭环）**

- 新增 `apps/agent-core/src/storage_session_store.rs`：`StorageSessionStore` 实现 `SessionStore` 三方法，只经装配层 `DatabaseHandle` 调 TASK-230 记录原语；`insert` → `insert_conversation_snapshot`、`update` → 先自查 revision 恰好 +1 再 `replace_conversation_snapshot`、`load` → `load_conversation_snapshot` + `SessionSnapshot::restore` 复校验。
- 生产 `production.rs` / `main.rs` 两处改为 `.with_storage_session_store()`；新增开关默认 `false`、注入 store 优先，二者皆无则 `MissingComponent{session_store}` fail-closed。
- 证据：`session_store_persistence` 3 passed（跨重开逐字段一致 + 重复 insert / revision 非 +1 / 缺失会话 / 篡改行负向）、`assembly_contract` 6 passed（含装配级关库重开读回）；fmt / clippy / workspace tests / arch / xtask gates 全绿。

**2026-10-04 —— TASK-224 命令行唯一写通道，Done（PL-107 闭环）**

**2026-10-04 —— TASK-230 会话 / 消息树持久化，Done（PL-092 闭环）**

- 新增 `0005_conversations_message_tree.sql`，不改 `0001_init.sql`；`MIGRATIONS` 与 §3.4 登记同步，`check-migrations` 5/5。
- 公开 `ConversationRecord` / `ConversationMessageRecord` 与 `insert_conversation_snapshot` / `load_conversation_snapshot` / `replace_conversation_snapshot`。
- 跨重启测试真实 `close()` 后重开同一 SQLite 并逐字段比对；缺失会话、非法父子关系、revision 跳号均显式失败且无半棵树。

- `xtask write <仓库相对路径>` 先复用 ADR-0028 的 guard 锁，再在 Windows 上用 `share_mode(0)` 探测目标占用；占用时固定退避轮询，默认 5 秒超时并退出码 5 + 放弃日志。
- 写入句柄只共享 `FILE_SHARE_READ`，持锁读取实测 `read_ms=77`；`FileShare::None` 占用测试输出 `sharing_violation(raw_os_error=32)`、目标未改、锁已释放、残留 xtask 进程 0。
- `apply_patch` 明确不纳入强制通道；`FILE_SHARE_WRITE` 盲区、临时进程无真 FIFO、非 Windows fail-closed 均由 ADR-0066 明写。

**2026-10-03 —— TASK-226 测试卫生清理，Done（PL-104 / PL-105 闭环）**

- `production_root_uia.rs` 用 `tokio::sync::Mutex` 只串行化会启动 `notepad-like` 的 ignored 用例；同一 `--ignored --test-threads=4` 从 6 failed / 2 passed 变为 8 passed / 0 failed。
- `production_root.rs` 888 行拆为 433 + 390 + 101 行，共享 `TestDirectory` / `workspace_root` 进入 `tests/support/production_fixture.rs`；断言只移动、未删未放宽。
- 验收：`cargo test -p assistant-agent-core --test production_root*` = 7 + 6 + 1 passed；fmt / clippy / workspace tests / arch / deny / xtask gates 全绿。

**2026-10-03 —— TASK-225 合成输入目标租约独占，Done（PL-101 闭环）**

- `TargetLeaseRegistry` 由 `ProductionConfig` 克隆共享；`key_action` / pointer-shaped 输入发送前必须取得窗口 exclusive lease，冲突稳定 `Transient`，成功与失败都释放。
- 验收：TASK-225 专项 5 passed；`cargo test --workspace` / arch / clippy 全绿；`PL-101` 关闭，TASK-040 正文复选框因正文只读留待 Orchestrator。

**2026-10-01 —— TASK-205 `tool-bus` schema 模块拆分，Done**

- `crates/tool-bus/src/schema.rs`（892 行）纯搬移到 `schema/{mod,registration,instance,shared}.rs`；注册期检查与运行期校验分责，所有文件低于 600 行建议线。
- 验收：`fmt` / `clippy -D warnings` / workspace tests / tool-bus 22 tests / schema-codegen / xtask 门禁 / `cargo deny` 全绿；`hygiene` 长文件 warning 4→3。

**2026-10-01 —— TASK-214 生产装配根与 1a Plan 来源，Done（PL-096 闭环）**

- `apps/agent-core`：`--production` 显式装配 `TaskEngine`、`RuntimeExecutor`、5 个 Notepad handler、`ui_server` 与 `SnapshotEventSource`；`ProductionError` 新增稳定 `ErrorCode`。
- 验收：真实 `notepad-like` + UIA T1.1 干跑 1/1 通过；真实 NamedPipe 推出 committed `step_state_changed`（strict 六字段 + 真 post fingerprint）；缺 provider / 空 registry / handler 数不符 / 空 peer 白名单均 fail-closed。全量 fmt / clippy / workspace test / xtask 门禁 / `cargo deny` / UI lint-format-test 全绿。
- 遗留：`PL-097` 仍需扩靶机以提供 T1.2 / T1.3 文件、标签页与跨进程对话框证据；阶段 1a 仍 **NO-GO**。

**2026-09-30 —— TASK-213 UI↔Core 真实传输，Done（PL-095 闭环）**

- `crates/ipc`：新增 UI 专属 wire 信封（`UiIpcRequest`/`UiIpcResponse`/`UiIpcEvent` + `UiIpcResult::Rejected{code,message}`），`WireMessage` 增三个 UI 变体；**工具形状信封一个字段未动**（ADR-0057 D2）。
- `apps/agent-core`：Core 侧监听端 `ui_server`（pipe 接受 + 对端镜像白名单 + token 握手 + 会话循环 + **阻塞读之前先推事件**）、生产事件源 `ui_events::SnapshotEventSource`（`project_snapshot_events` + 按 `revision` 去重）。
- `apps/desktop-ui/src-tauri`：UI 侧真实 client `core_pipe`（连接 + 握手 + correlation 匹配 + `subscribe()` 长连接消费事件）；**不链接 Core**（架构 v2 §12.7）。
- **真管道端到端验收**：真实 NamedPipe 上断言 `Heartbeat → UiEvent → UiResponse` 顺序、请求恰好触达处理器一次、断开后 2s 内显式收尾。
- 验收：`cargo test --workspace` **1062 passed / 0 failed**；`src-tauri` 13 条；UI（model 76 + DOM 3）；xtask 八道门禁全 PASS；hygiene 0E/4W（基线）。
- 留给 TASK-105 的装配一行：把 executor 的引擎接成事件 provider。

**2026-09-30 —— ADR-0057 转 Accepted（人类裁决）**

- 人类明确接受 ADR-0057（UI↔Core 传输契约）：Core 与 UI 分进程、**新增 UI 专属 wire 信封**（不复用工具形状的 `RequestMessage`/`ResponseMessage`）、传输复用 NamedPipe 帧 + 一次性 token + 对端镜像白名单、命令带 `correlation_id`、事件单向推送。
- ADR 文件与 `docs/adr/README.md` 登记表、`docs/memory/decisions.md`、`docs/PARKING_LOT.md` 同步为 **Accepted**；`docs/spec/ui-ipc-protocol.md` 由「Draft（ADR Proposed）」成为**实现契约**。
- **后果**：PL-095 不再阻塞 **TASK-213**（已解锁，当前应开工的卡）；**TASK-105 仍不可开工**（还需 TASK-213 完成 + 真实 ModelProvider + Notepad Host handler）。
- 同一轮按人类指示**删除 6 条定时 automation**（`ai-assistant-1-6` … `6-6`），此前它们只剩 2 条真正跑过、且都被上游 429 掐死。

**2026-09-30 —— TASK-211：阶段 1a 复验准备与停车位收口**

- 新增 `docs/audits/stage-1a-reaudit-checklist-2026-09-30.md`：gov §5.1 逐行复验矩阵（标注首轮 → 当前的变化）+ ADR-0019 负向验证登记（PL-018 证据齐备）+ **仍 open 事项清单** + 给独立复验会话留空的「复验实测」列。
- 判定基线写死：**门禁全绿也不够 —— 缺 TASK-105 的运行证据就不能把 1a 转 GO**；阶段 1a 结论保持 **NO-GO**。
- 关闭两个停车位：**PL-056**（`check-migrations` 已在 `doc-consistency` 每次执行）、**PL-058**（`refscan` 已入 CI 且基线 151 error → 0E/0W）。
- **DRIFT-211-1**：卡面声明依赖含 TASK-105（未完成，被 PL-095 阻塞），故本卡只交付不依赖运行证据的部分，并在卡内显式声明"不宣布 1a 通过"。

**2026-09-30 —— PL-095 推进：ADR-0057（UI↔Core 传输契约，Proposed）+ TASK-213 派单**

- 人类指示「把自动化任务没有做完的都做掉」→ 执行原 6 轮自动化 prompt 的第 3 项（PL-095：先立 ADR 并停下等人类接受）。
- `docs/adr/0057-ui-core-ipc-transport-contract.md`（**Proposed**）：分进程 + UI 专属 wire 信封（不复用工具信封）+ NamedPipe/token/对端镜像白名单 + 命令带 correlation / 事件单向推送；含 5 条被否决选项与 4 项验证方式。
- `docs/spec/ui-ipc-protocol.md`（Draft）：传输/握手、三个信封、六个 fail-closed 点、错误映射、7 条不变量、5 项验证清单。
- `tasks/TASK-213-ui-core-ipc-transport.md`（Ready）：Core 侧监听端 + UI 侧 client + 事件推送；**开工前置 = ADR-0057 转 Accepted**。
- 登记同步：`docs/adr/README.md` 下一个可用编号 → **0058**；`docs/memory/decisions.md` 追加 Proposed 决策条目；`docs/PARKING_LOT.md` PL-095 状态更新为「待人类接受 ADR」。
- 结论不变：**TASK-105 仍被 PL-095 阻塞，阶段 1a 仍为 NO-GO**。

**2026-09-30 —— TASK-087 CI 负向验证 + `check-comments` 硬门禁**

- `gate-selftest.yml`：新增 fmt / clippy / build 三类 N3 canary，正向基线 + 注入坏样本 + 具体退出码与故障文本断言 + 还原；首跑发现 Clippy 诊断渲染 lint 名用连字符，已把断言钉为 `-D clippy::unwrap-used` / `-D clippy::dbg-macro`，未放宽 exit 101 要求。
- `ci.yml`：`check-comments` 以 `[HARD #15]` 接入；TASK-212 已把 9 处真实 Error 清零，避免永久红灯。
- 验收：gate-selftest run `36598959358` 五个 canary job 全绿；PR #104 的 push / pull_request CI 全部 success；PL-018 关闭。

**2026-09-29 —— TASK-210 UI 与提交质量门禁**

- `apps/desktop-ui`：Prettier（`format:check`）、ESLint flat config（`lint` 改为 `eslint . --max-warnings 0`）、Vitest + jsdom + Testing Library（`*.test.tsx`）、commitlint 配置；13 个新 devDependency 已登记。
- CI：`desktop-ui` job 增加 format:check / lint / 三条 N2 负向验证；新增 `commit-lint`（PR 区间）与 `desktop-ui-tauri`（Windows，补 `src-tauri` 门禁盲区）。
- 顺带修掉两处真实缺陷：`egressPolicy.ts` 的死变量（ESLint 抓到）、`src-tauri/src/commands.rs` 未格式化（新 fmt 门禁抓到）。
- 验收：UI 五道门禁全绿（model 76 + DOM 3）；commitlint 正负样本 exit 0 / 1；`cargo test --workspace` 1009 passed / 0 failed。

**2026-09-29 —— TASK-104 UI ↔ Core typed IPC 与审批接线**

- `apps/agent-core`：`ui_ipc`（1.0 契约 + 未知字段/kind/版本 fail-closed + 事件投影）与 `ui_control`（approve/deny/pause/cancel/takeover → 真实 task-engine）。
- `apps/desktop-ui`：zod 双向校验、`sendUiCommand`、审批决定映射、时间线事件投影、`IntentLauncher` 首个真实调用点；`zod@4` 已登记批准。
- `apps/desktop-ui/src-tauri`：`send_ui_command` 本地校验 + `CoreCommandTransport` 边界（未注入传输时显式失败）。
- 两侧共享 7 个黄金样本；新增 **PL-095**（真实 UI↔Core 传输与事件推送待立卡 + ADR）。
- 验收：`cargo test --workspace` **1009 passed / 0 failed**；UI lint/typecheck/test（76）/build 全绿；src-tauri `cargo check/test` 本地通过。

**2026-09-29 —— TASK-103 真实任务执行器（Host 分发 + VerifyReceipt 接线）**

- `crates/verify`：新增不透明 `VerificationReceipt`（字段私有 / 无公开构造器 / 不实现反序列化，只有 `Verified` 可铸）与 `verify_postconditions_with_receipt`。
- `crates/task-engine`：`commit_step` 改为消费持有 receipt 的 `StepCommit`，不提供未验证提交重载。
- `apps/agent-core`：新增 `RuntimeExecutor`（Policy → Approval → Execute → Observe → Verify → Commit）、真实 `ToolBusInvoker`（`rmcp` 同进程 MCP 往返）与 `EnvelopeObservationCollector`。
- `apps/automation-host`：新增 `RequestDispatcher` / `run_host_with_dispatcher` / correlation 校验；默认 dispatcher 对 `Request` fail-closed。
- 验收：`cargo test --workspace` **999 passed / 0 failed**；fmt / clippy / hygiene / check-migrations / verify-schemas / codegen 全绿。

**2026-09-29 —— TASK-038 T1.3 新建标签 / 写入 / 跨进程另存为**

新增 `adapters/com.microsoft.notepad/tasks/t1.3.new-tab-write-save-as.json`：声明新建标签、Host `set_editor_value` 写入后读回、高-risk `once` Save As 审批、`#32770` 跨进程对话框身份校验，以及目标已存在/竞态创建时 `PolicyDenied` 且绝不覆盖。新增 `eval/tasks/notepad/t1.3/**`：14 个用例、确定性 expected、Python fixture 生成器与静态校验器；DRIFT-038-1/2 记录缺少注册 write 工具与自动安全覆盖路径。PR #94 以 merge `5860840` 合并，9/9 CI 全绿。

**2026-09-29 —— TASK-037 T1.2 替换 / 保存 / 审批 / L0+L1 撤销**

新增 `adapters/com.microsoft.notepad/tasks/t1.2.replace-save-approval-undo.json`：声明字面量全文替换、两段 `once` + `show_diff` 审批、`error_if_ambiguous` 目标解析、保存后标题/磁盘读回后置条件，以及 L0 保存前撤销与 L1 保存后恢复。新增 `eval/tasks/notepad/t1.2/**`：11 个用例、确定性 expected、Python fixture 生成器与静态校验器；静态校验同时确认任务只引用现有注册工具。PR #92 以 merge `6e9c85a` 合并，9/9 CI 全绿。

**2026-09-28 —— TASK-036 T1.1 任务包与评测集**

新增 `adapters/com.microsoft.notepad/tasks/t1.1.open-read-full-text.json`：只读任务声明包含输入/输出、普通 UIA 读与大文件 L1 降级、行数/关键词段落分析、postconditions 与错误映射。新增 `eval/tasks/notepad/t1.1/**`：10 个用例、确定性 expected、Python fixture 生成器和静态校验器；1 MB 目标准备为 1,295,000 bytes，要求 `text_source=file_channel`、`truncated=true`、全文件行数 105000 与 `truncated_prefix` 分析范围。DRIFT-036-1 记录缺少 `notepad.file.open` 注册工具。PR #88 以 merge `0b64f85` 合并，8/8 CI 全绿。

**2026-09-28 —— TASK-035 Notepad Adapter 声明式包 v0**

新增 `adapters/com.microsoft.notepad/**`：`adapter.toml` 声明 Win11 新版版本范围、`L3_a11y` 与 UIA 通道；`app_map.json` 提供 commands/ui_map/known_pitfalls/undo_capability，另有 core v1 投影 `memory/app_map.v1.json`；`selectors/targets.json` 覆盖 9 个目标且每个 ≥3 候选；`tools/tools.json` 声明 read/replace/save/new_tab/save_as 五个工具；rollback 同时声明 L0 `Ctrl+Z` 与 L1 快照；interrupts 对未保存三态框默认 Cancel。DRIFT-035-1/2 记录当前 ToolSchema 与富 App Map 的 schema 缺口。PR #86 以 merge `9a979f4` 合并，8/8 CI 全绿。

**2026-09-28 —— TASK-034 录制回放框架 v0**

新增 `crates/replay/**`：Recording v1 从 JSON 严格加载，拒绝未知版本、重复 handle、重复文本结果、孤儿父节点、环与悬空引用；离线 `WindowProvider` / `UiAutomationProvider` 复用 `assistant-platform-api` trait，歧义/缺失返回 `TargetAmbiguous` / `TargetNotFound`，未录制写动作与不支持的裁剪/过滤显式返回 `CapabilityMissing`。新增 `fixtures/recordings/core/notepad-like-basic.json` 与 16 个专项测试；`xtask replay` 兼容 v1 / legacy 形状并输出确定性摘要。PR #84 以 merge `167c3f2` 合并，16/16 CI 全绿；无新增第三方依赖，`Cargo.lock` 仅自动登记 workspace package。

**2026-09-28 —— TASK-033 notepad-like 靶机应用**

新增 `fixtures/apps/notepad-like/**`：使用 Windows PowerShell 5.1 内置 WPF，不引入 .NET SDK 或第三方依赖；主窗口、编辑区、工具栏、状态栏、busy 遮罩与注入弹窗均有稳定 `AutomationId`。CLI 支持 `none` / `disappear` / `timeout` / `ambiguous` / `dialog` / `busy` 六种故障，`--self-check` 真实解析 XAML 并逐控件校验 AutomationId。专项测试用 UIA 检查可见性、重复候选、busy 禁用状态和 dialog 运行时 ID，timeout 用 dispatcher 探针证明 UI 线程阻塞；7 类非法参数 fail-closed。PR #82 以 merge `8adb118` 合并，16/16 CI 全绿；CI 接线仍归 TASK-039。

**2026-09-28 —— TASK-032 策略 / 能力 / 成本面板**

新增 `apps/desktop-ui/src/features/policy/**`、`capability/**`、`cost/**`：出域策略支持 `local_only` / `redacted` / `full` 三档和逐应用覆盖，缺少本地模型时拒绝 `local_only`，升级到更宽级别必须逐次确认，状态栏常驻显示当前有效级别。Capability Matrix 视图严格解析运行时 probe、通道、能力风险/审批与降级，额外拒绝审批不一致和非法 UTC 时间；成本面板用整数 micro-USD 按本次任务 / 今日 / 本月与模型/应用聚合，拒绝超过 `Number.MAX_SAFE_INTEGER` 的值和非法 RFC 3339 时间，避免静默舍入或错位。26 个 Node 专项测试、UI typecheck/build、Rust workspace 与 xtask 门禁全绿；独立 review 的两轮测试覆盖见 PR 证据。

**2026-09-28 —— TASK-031 元素拾取器与目标绑定**

新增 `apps/desktop-ui/src/features/picker/**` 与 `binding/**`：拾取器对上屏快照做 fail-closed 校验，支持悬停/选中 bounds 高亮、稳定属性面板、候选链生成和 Adapter selector 草稿导出回调；候选首选必须非本地化且分数高于所有 fallback，`RoleAndParent` 在平台契约补齐 helper 语义前被显式省略。独立 review 找到的父候选误选 P0 与本地化越级、workspace 原点、最外层输入三条 P1 均已修复，19 个 Node 专项测试与 typecheck/build 通过；平台层未改动，剩余契约风险登记为 PL-094。

**2026-09-27 —— TASK-030 合并完成**

PR #74 以 **merge commit `4823cfd`** 合并到 `main`。新增 `apps/desktop-ui/src/features/approval/**` 与 `.../timeline/**`：审批卡完整覆盖 v2 §10.2，`app_content` 来源默认拒绝，高风险/不可逆范围收敛为 `once`，L3 增加二次确认输入；时间线覆盖 v2 §16.4，并在缺 Anchor、失败状态、不可逆或未接回调时禁用撤销/重放且显示原因。输入先经严格运行时校验，13 个 Node 内置测试覆盖正常、畸形、高风险、来源污染、撤销不可用与不安全证据链接路径；UI typecheck/build 与完整 Rust 门禁全绿，独立 review 修复后 16/16 远端 CI 全绿。

**2026-09-27 —— TASK-029 合并完成**

PR #72 以 **merge commit `21e35bc`** 合并到 `main`。新增 `apps/agent-core` 唯一 Host 装配点与可执行 `--self-check`，显式注入 storage / audit / model runtime / policy / tool-bus 组件，平台以 `WindowProvider + UiAutomationProvider` 约束的泛型注入并在非 Windows fail-closed；新增 `apps/desktop-ui` Tauri 2 + React/TS/Tailwind 壳、空 capabilities、无 `unsafe-inline` 的严格 CSP 与静态安全测试。独立 review 还闭环了审计链探针、App Map root escape、豁免解析 fail-closed 和跨平台测试/ lint 问题；push 与 pull_request 两个三平台 CI run 均全绿。下一张主线卡为 **TASK-030**。

**2026-09-27 —— TASK-208 合并完成**

PR #70 以 **merge commit `e8d95f2`** 合并到 `main`。新增 App Map v1 的路径/形状/版本校验、注入式文件读取与 FTS5 检索消费接口、按需 Memory projection 和显式 omission；来源引用由加载器生成，声明 token estimate 只能抬高保守字符数估算。独立 review 发现并闭环了预算绕过、来源伪造、omission 信息不足与测试文件超长问题，CI 全绿。下一张主线卡为 **TASK-029**。

**2026-09-27 —— TASK-206 合并完成**

PR #68 以 **merge commit `6da9007`** 合并到 `main`。新增 0004 迁移、contentless FTS5 候选索引、fail-closed 检索 API、来源引用与行缺失/孤儿/完整性自检；storage / audit / task-engine 的真实装配测试与全 workspace 验收全绿。独立 review 先后发现并闭环了未接装配、占位迁移假绿、热路径性能与 tokenizer 语义问题。下一张主线卡为 **TASK-208**。

**2026-09-27 —— TASK-207 独立 review：修复可修项，P1 契约缺口回退为 Review**

PR #66 的 8/8 CI 全绿后，独立 review 发现并暴露真实问题。已修复：Planner 反序列化后可重验 `StepId` / `StepTimeouts`；unknown tool 与模型非法 Plan 改用 `ModelInvalidOutput`；tool catalog 收紧 version/name/input/output/tag；ADR-0053 依赖扫描覆盖 renamed 与 target-specific dependency。仍未闭环的是 **DRIFT-207-1**：当前 `ToolSchema` 没有权威 `effect` / `reversibility`，Planner 无法校验模型自报的安全字段；完整修复必须扩展公共契约或引入独立工具元数据层，需 ADR。TASK-207 因此保持 **Review**，PR #66 不合并；TASK-206 暂缓。

**2026-09-27 —— ADR-0055：ToolSchema 权威 effect / reversibility**

人类确认「继续」后，ADR-0055 落地：`ToolSchema` 新增必填 `effect` / `reversibility`，`ToolDefinition::new` 必须显式声明，工具集指纹包含两者；Planner 的模型输出只接受意图字段，出现 `effect` / `reversibility` 即 `ModelInvalidOutput`，最终 PlanStep 的行为元数据只从可信工具目录注入。这样写步骤 postcondition 与 L3 `point_of_no_return` 校验不再信任模型自报值，`DRIFT-207-1` 闭环。TASK-207 仍为 Review，等待最终 CI、review 和合并。

**2026-09-27 —— TASK-207 合并完成**

PR #66 以 **merge commit `78acfed`** 合并到 `main`。最终 CI 8/8 全绿；两轮独立 review 的问题已由 `abbe1c7` 与 `43d33e8` 闭环，TASK-207 状态收口为 Done。下一张主线卡为 TASK-206。

**2026-09-26 —— TASK-207（`crates/core`：Planner）**

新增模型输出到 `assistant-task-engine` Plan / Step DAG 的严格转换：调用方持有 plan/task identity、goal、预算与 `ToolSchema` 目录，模型只能返回单一 `steps` JSON 数组。Planner 逐事件校验 Provider 流、传播取消并把单次 poll 限制在 500 ms 内；随后调用 `Plan::validate()`，再拒绝目录外工具。重复 id、缺依赖、依赖环、非法工具名、写步骤缺 postcondition、L3 未标 point-of-no-return，以及不可解析 / 空 / 类型错误 / tool-call / 无 finish 输出全部 fail-closed。新增 14 个 Planner 测试 + 3 个 ADR-0053 依赖白名单 arch 测试；`assistant-core` 行覆盖 88.60%，零第三方新增。

**2026-09-26 —— 治理：TASK-206 DRIFT-206-1 裁决（方案 A）+ ADR-0054「先落地，再自删」**

把 14:15 那次一次性自动化**搁浅在未 push 本地分支**（`d3ef5cb`）的证据回填进 `main`：TASK-206 的执行记录 9 节 + `DRIFT-206-1` + `TASK-206 Blocked` 的 `LEDGER.md` 行 + **PL-091** + pitfall 条目 + 轮次产物（按 ADR-0054 D5 加 `-run1415` 后缀，避开 16:15 轮已占用的 `round-1`）。同时落地 **DRIFT-206-1 方案 A**：TASK-206 write scope 增列 `docs/storage-design.md`（**仅 §3.4** 全局迁移登记表）→ 该卡**由 Blocked 回 Ready**。根因立 **ADR-0054**：① **先落地，再自删** —— 本轮产生留痕却没有可合并 PR 时，必须先开 docs-only PR 再自删（唯一例外 = 完全没产生留痕）；② **轮次编号只数 `main`**（`git ls-tree`，禁止数工作区；路径已占用则顺延、禁止覆盖）。章程 §11.3 + 新增 §11.12（v1.17）、手册 §4.1.b / §4.1.c（v1.14）同步。


**2026-09-26 —— TASK-028（`crates/core`：会话管理 + 上下文管理）**

新增 `assistant-core` 的会话生命周期、消息树、根到叶显式分支选择、Required / Summarizable / Droppable 三档裁剪、结构化摘要注入与 token 预算。必留内容超预算直接失败；被丢弃或摘要的历史都生成带原因与可恢复性的 `ContextOmission`，压缩失败 / 摘要来源不匹配绝不退化成静默丢历史。`SessionStore` / `SessionClock` / `HistoryCompressor` 全部注入，测试使用内存 store + 固定时钟，`assistant-core` 27 个测试、行覆盖 92.62%，零第三方新增。storage 当前没有 conversation/session 公开记录 API，已登记 DRIFT-028-6 + PL-092，生产 adapter 由 TASK-029 装配前解决。

**2026-09-26 —— 治理：DRIFT-028 五点落地（ADR-0053：`core` 编排层接口面 + 依赖白名单 + 拆卡 + 组装下沉 + spec）**

人类裁决「drift-028 的 5 点都按照你的建议做」→ ① **ADR-0053** 把 `crates/core` 定为**可装配的编排组件库**（**不是**装配层）：依赖白名单 = `protocol` / `storage` / `platform/api`（**仅 trait**）/ `task-engine`（Plan·Step DAG 类型）/ `model-gateway`（`ModelProvider` trait）；黑名单 = `platform/{windows,macos,linux}` / `tool-bus` / `policy` / `audit` / `hitl` / `verify` / `undo` / `lease` / `secrets` / `ipc` / `apps/*` / UI（理由：铁律 3 放行点唯一 + 装配单点在 binary + 依赖 DAG 无环）。② 新建 `docs/spec/core-orchestration.md`（四组组件接口面 + 10 条不变量 + 错误语义），**契约先行**（铁律 10）。③ **拆卡**：原 TASK-028（五合一）→ **TASK-028**（会话 + 上下文）/ **TASK-207**（Planner）/ **TASK-208**（Memory），「组装」下沉 **TASK-029**（binary = 唯一装配点）；FTS5 检索归 `crates/storage` 的前置卡 **TASK-206**（`libsqlite3-sys` 的 `bundled` 已带 `-DSQLITE_ENABLE_FTS5` → **零新增依赖**）。④ `crates/core/README.md` 与 `crates/core/src/lib.rs` 的职责段 / 不变量 3 同步改写为白名单口径 —— 消除「README 不变量 3 与『装配』职责互相矛盾、而 `arch_layering.rs` 拦不住」的**静默漂移**（DRIFT-028-4）。**未改任何产品代码**。

**2026-09-26 —— TASK-027（`crates/hitl`：ADR-0048 无损确认投影 + 审批 / 授权 / 接管 / diff）**

新增 `assistant-hitl`：ADR-0048 让 `PolicyDecision` 以可选 `scope_options` / `show_diff` 无损跨协议边界，并规定“非空 scope 的存在”是唯一 confirmation 判据。审批请求只从该 confirmation 构造；四维授权（subject / tool / target / effect）配正 TTL 与有限次数，五种 scope 各自显式匹配边界；高风险只允许 `once` 且必须一次。接管记录基线指纹，交还时无论指纹是否相同都要求重新解析目标与重同步；暂停/恢复直接委托 task-engine。diff 数据覆盖文本 LCS、字段、文件和 UI 步骤，超预算返回错误而不静默截断。新增 18 个契约测试，行覆盖 77.93%，零新增第三方依赖。

**2026-09-26 —— TASK-026（`crates/model-gateway`：Provider 流 / 路由 / fallback / 成本）**

新增 `assistant-model-gateway`：Provider 契约统一流式事件、取消、usage、能力与定价；路由器按 stage / context tokens / sensitivity / remaining budget / tool count 的优先级规则选择 primary，并按配置降级链切换。重试使用指数退避和注入 jitter，错误分类明确区分“可同模型重试”与“可降级”；一旦产生 text 或 tool-call delta，任何后续失败都返回 `PartialOutput` 且不重试。prompt-cache 稳定前缀只透传、不改写；成本按 fresh/cached/output 三类整数 micro-USD 分量向上取整，记录 model/tokens/cost/latency/cache_hit。新增 20 个契约测试 + 1 doctest，零新增第三方依赖。

**2026-09-26 —— TASK-025（`crates/lease`：目标租约 + TTL / 续租 / 用户抢占 + 零提交批量获取）**

新增 `assistant-lease`：`Shared` / `Intent` / `Exclusive` 三模式，跨 owner 只允许一个写租约；TTL 到期边界明确，支持续租、懒清理与 `reap_expired`；用户接管按 target key 强制释放全部 agent 租约并把自然过期项单列。`acquire_many` 在任何 ID / 状态写入前完成规范 key 排序、去重、冲突与溢出预检，失败零提交，消除部分持锁与锁顺序死锁窗口。新增 20 个测试，零新增第三方依赖。

**2026-09-26 —— TASK-024（`crates/undo`：可逆性四级 + 锚点 + 回滚剧本 + 冲突检测 + incident）**

新增 `assistant-undo`：L0~L3 可逆性、内容快照 / 影子副本 / undo 预算 / 补偿剧本锚点、L0→L1 自动 fallback、默认最保守的冲突检测和结构化 incident。回滚动作经 `RollbackExecutor` 注入执行，最终指纹必须等于锚点 pre 指纹；缺证据绝不猜测，用户改动只有显式 `RestoreOverall` 才可越过。新增 23 个测试，零新增第三方依赖。

**2026-09-25 —— TASK-023（`crates/verify`：后置断言引擎 + 状态指纹 + 幂等判定）**

新增 `assistant-verify`：架构 v2 §7.4 的 **11 种断言**（= §7.4 的 12 种减 `visual_assert` —— 截图 / 感知哈希 / 容差归 TASK-042；附录 A 的 `target_resolvable` / `capability` 是 §5.3 的 **precondition**，解析期拒绝并说明归属）全部 fail-closed 解析：未知 `kind`、多余字段（拼写错误）、缺字段、类型错误、坏指纹、空 selector、`min > max`、`within_ms = 0` 一律拒绝，绝不静默跳过。求值是**三值**的 —— `Satisfied` / `Falsified` / `NotEvaluable`；只有全部满足才是 `Verified`，任一 `Falsified` 即 `Violated`，无 `Falsified` 但有 `NotEvaluable` 即 `Inconclusive`，**`Violated` 与 `Inconclusive` 都带 `ErrorCode::VerifyFailed`**，因此「验证失败却返回 ok」在类型上不可表达（§7.4 第一红线）。未观测（未探测元素 / 未记录文件 / 缺 previous 指纹 / 缺 elapsed）一律 `NotEvaluable`，绝不当作「不存在 / 未变化 / 满足」；字符串断言对上数值观测是「问错了量」→ `NotEvaluable` 而非 `Falsified`。§7.3 状态指纹用长度前缀 canonical form + SHA-256（分隔符注入无法伪造碰撞），忽略字段由 per-adapter 显式给出、**无全局默认**（否则光标闪烁会让每个动作都「有变化」）；§8.5 幂等判定缺 before/after 一律 `Unknown`、应用自报（L1）优先于指纹差异；`on_violation` 的 `retry_once` 收窄到 `Transient` / `TargetNotFound`，其余升级给用户（`VerifyFailed` **不**在此重试：`ErrorCode::retryable()` 回答的是「任务能否重试」，不是「同一调用能否重发」）。新增 66 个测试 + 1 个 doctest；`serde` / `sha2` / `thiserror` 只新增使用方并同批登记。`assert` 自由字符串不实现（= 表达式语言 = 新抽象层），记 `DRIFT-023-4` / **PL-086**。

**2026-09-25 —— TASK-204（`crates/tool-bus`：draft-07 关键字判据硬化）**

把「除白名单外一律拒绝」这条**隐式**判据**显式化**：新增三张带理由的表 —— `REJECTED_FOREVER_KEYWORDS`（12 条**永久放弃**：`$ref`/`definitions`、`pattern`/`patternProperties`/`format`、`if`-`then`-`else`/`dependencies`、元组 `items`/`additionalItems`、`contentEncoding`/`contentMediaType`）、`REJECTED_FOR_NOW_KEYWORDS`（4 条**暂未实现**：`multipleOf`/`uniqueItems`/`contains`/`propertyNames`）、`NON_DRAFT07_KEYWORDS`（15 条**其它方言**：`$defs`/`$dynamicRef`/`prefixItems`/`unevaluatedProperties` …），加未知关键字兜底。报错分四类标签（`never-supported` / `not-yet-supported` / `other-dialect` / `unknown`）且每条带 JSON pointer。

`$schema` 由「注解」改为**方言校验**：缺省或 draft-07 = 放行，声明**别的方言 = 拒绝**（消息含实际声明的方言）—— 否则会拿 draft-07 的语义去校验一份 2020-12 文档，那正是铁律 1 禁止的「用自己的语义冒充别人的语义」。`format` / `pattern` 按人类 2026-09-25 裁决归入**永久放弃**并写明替代（`enum` / `const` 收窄取值，或**由 handler 校验值**）。`SUPPORTED_KEYWORDS` 的 21 条**一字未改**，零新增依赖、零 `unsafe`、零 `#[allow]`。新增 9 个测试（表两两不相交 / 表内不重复 / 四类标签与理由 / 嵌套 pointer / 方言 4 接受 3 拒绝 / 未知关键字 typo 提示 / 深度上限仍 64）；`cargo test --workspace` = **371 passed**，`hygiene` 0 error。同批把 automation 调度器的 `COUNT=1` **实测反转**为「**真一次性**」（`docs/nightly/codex-automations-operations.md` §4.1.a 更正块：**必须同时带 `BYHOUR` + `BYMINUTE`**，且**不要**用 `COUNT≠1` / `UNTIL`）。

**2026-09-25 —— TASK-022（`crates/task-engine`：任务状态机与恢复）**

新增 `assistant-task-engine`：架构 v2 §8.1 的 12 个 Task 状态与 Step 生命周期均有显式迁移表，非法 `(state, event)` 直接拒绝。Plan DAG 校验重复 id / 缺失依赖 / 环 / 非法工具名 / 写步骤缺 postcondition / L3 未标 point-of-no-return，并返回确定性 ready frontier。每次成功迁移先持久化完整快照再返回；`MemoryCheckpointStore` 供纯逻辑测试，`SqliteCheckpointStore` 只走 `assistant-storage` 公开记录 API，并在同一事务写入初始 task 与 checkpoint。崩溃恢复对 `Executing` / `Verifying` 只接受 `Completed` / `NotCompleted` / `Unknown` 外部证据：完成则提交、未完成则重做、`Unknown` 或缺证据则 `NeedsHuman`。预算覆盖步数 / 时长 / token / 成本，看门狗覆盖 resolve / execute / verify 三段超时。新增 43 个测试 + 1 个 doctest，`cargo llvm-cov -p assistant-task-engine --fail-under-lines 85` 实测 **87.03%**。storage 暂无 task 行更新 API，最新状态以 checkpoint 为准，遗留记为 **PL-083**。

**2026-09-25 —— TASK-021（`crates/policy`：唯一策略放行点）**

新增 `assistant-policy`：规则集用 JSON DSL v0 表达架构 v2 §12.2 的五条示例规则，求值全程无 IO、时钟、随机与全局可变状态。任一命中的 deny 压过 allow / confirmation；`L3 + unattended` 与污点上下文中的 L3 / High / Critical 由安全底线先行拒绝，自定义规则不可覆盖；空规则集或未命中一律 `default_deny`。参数护栏覆盖路径穿越 / 编码逃逸 / UNC / 设备名 / resolved-root containment、URL scheme / host / IP / port、文本长度 / 行数 / 控制字符、数值范围和正则 lookaround / 回引 / 嵌套量词；不支持即拒绝。新增 29 个测试 + 1 个 doctest，`cargo llvm-cov -p assistant-policy --fail-under-lines 85` 实测行覆盖 **93.60%**，判定中位数 **3.6~5.6 µs**。`PolicyDecision` 的 confirmation 投影缺口已记录为 `DRIFT-021-1` / PL-082。

**2026-09-25 —— TASK-020（`crates/tool-bus`：MCP 工具通道）**

新增 `assistant-tool-bus`：内置工具以**同进程 MCP server** 暴露，Agent Core 侧是 MCP client，传输用 `tokio::io::duplex` 的内存管道（无 socket / 无子进程 / 无网络），因此「内部工具也以 MCP 表达」不需要 stdio 或 http。`tools/list` 与 `tools/call` 全链路有测试证据（`test_mcp_round_trip_lists_and_calls_tool`）；调用身份经 MCP `_meta` 跨边界传递，服务端从 `RequestContext.meta` 读回 `task_id` / `step_id` 写进信封。
参数按 `ToolSchema.input` 走手写的 draft-07 **子集**校验（Q2 选 (c)；(a) `jsonschema` 会把传递依赖 `borrow-or-share`(MIT-0) 带进依赖图，而 `deny.toml` 白名单不含它 —— 放宽白名单是漂移触发器 ⑥），**不在支持清单里的关键字一律拒绝注册**（fail-closed）；非法参数返回 `ErrorCode::ToolInvalidArgs` 且**永不进入 handler**（负向用例断言计数器仍为 0）。
返回一律是 `assistant_protocol::ToolEnvelope`：`untrusted` 内容强制带 `source`，超 `max_bytes` 截断并显式写 `reason` / `original_bytes`，截不动（如键名开销就超预算）则 fail-closed 成 `Fatal` 失败信封。工具集指纹对「名字 + 版本 + 描述 + 风险级 + 规范化 schema」取 SHA-256（顺序无关），两个元工具 `toolset.list` / `toolset.search` 提供按需检索，单次挂载 > 40 个工具产出结构化 `ToolsetOversizeWarning` + 未串链 `AuditEvent`。
本卡引入 `rmcp` 3.4 / `tokio` 1 / `thiserror` 2 并逐条登记 `docs/DEPENDENCIES.md`（Q1 / Q4 / Q5）；`cargo deny check` 四项全 ok。新增 `crates/tool-bus/README.md`（职责 / 边界 / 不变量 / **已知限制**）与 8 个集成测试（新基线：`cargo test --workspace` = 43 target / 644 passed）。

**2026-09-25 —— TASK-019（`crates/ipc` + `apps/automation-host`：Host IPC 传输层）**

新增 `assistant-ipc` 与 `assistant-automation-host`：线上帧按 spec 固定为 `magic + envelope_size + payload + CRC32`，
超长 / magic / CRC / 版本 / token 五类错误均带 `ErrorCategory`；握手用 `ClientHello` / `ServerHello` / `Heartbeat`，
token 只作为传输层认证材料伴随发送，不改协议定义。Windows 端以 NamedPipe 实现传输，拒绝远端客户端，并以
`GetNamedPipeClientProcessId` + `QueryFullProcessImageNameW` 做默认拒绝的对端镜像白名单；双向心跳与看门狗在静默时明确报错。
真实验收由测试启动 host 子进程，完成握手、心跳，再 kill host 并确认客户端在 2 s 内检测断连；非 Windows 两个目标的 clippy 同样全绿。
新增 `handle_discipline` 契约测试，禁止平台实现依赖与元素句柄类型进入 IPC 载荷层。

**2026-09-25 —— TASK-018（`crates/platform/windows`：合成输入 + 坐标归一化 + IME）**

TASK-018 把铁律 5 的 **L4（合成输入）** 层补齐：`SendInput` 封装（VK 路径 + `KEYEVENTF_UNICODE` 文本路径 —— 后者把
UTF-16 码元直接投进输入队列，**绕过 IME 组字与键盘布局**，所以「IME 开着也能正确写入」）、**发送前 100% 校验前台窗口**
（不一致 → `SetForegroundWindow` + **回读**，仍不一致 → `TargetUnresponsive`，**绝不盲发**）、`SendInput` 返回值逐次校验
（UIPI `ERROR_ACCESS_DENIED` → `PlatformPermission` / 87 → `ToolInvalidArgs` / 队列被阻塞 → `TargetUnresponsive` / 未识别码 → `Fatal`）、
显示器枚举 + `GetDpiForMonitor` / `GetDpiForWindow` → **实际**显示器的 `CoordinateSpace`、`NormalizedPoint` → `PhysicalPoint`
（**只经** `CoordinateSpace::to_physical`）、虚拟屏幕 `0..=65535` 归一化、`is_ime_open` 两级查询。
真机验收 **2/2**：坐标精度 **0 px**（判据 ≤ 2 px）、真实记事本写入「中文abc」+ `Ctrl+S` **磁盘回读**通过。
纯逻辑（键名映射 / 组合键顺序 / UTF-16 代理对 / DPI → 缩放 / 显示器半开区间命中 / 归一化 / 失败分类）刻意留在
**三平台编译**的 `mod.rs` → **ADR-0045** 的两条非宿主 `--target` clippy 也覆盖得到（这是 PL-070 教训的第一次兑现）。
新提 **PL-074**（`pointer_action` 签名不带目标窗口 → 混合 DPI 多屏下逻辑点无法唯一归属显示器；跨显示器拖拽终点偏差）。

**2026-09-24 —— 阶段 1 地基层 + 平台抽象层 + Windows UIA provider + 治理池收口 + 护栏补齐 + TASK-016 / TASK-017 遗留裁决**

阶段 1 的地基层已经落地（含密钥层），治理池把 TASK-013 现场撞出的三个**结构性**缺陷一次性收口，
`xtask` 护栏同批补齐并把两条 CI 门禁由软转硬。
同批把 TASK-016 留下的 4 项治理遗留收口：**ADR-0042**（能力命名三分：`CapabilityCatalog` / `CapabilityMatrix` / `CapabilityEntry`）+
`MEMORY.md` §1 快照指针化（手抄派生进度改为指向 `PLAN.md`）+ `plans/*` 头部进度句纳入 `AGENTS.md` §11.1 的更新职责 +
4 份 schema 的悬空 `TASK-103` 前缀清除（PL-064 / 065 / 066 / 067 全部闭环）。

| 卡 | 内容 | 状态 |
|---|---|---|
| TASK-011 | `crates/protocol`：JSON Schema → Rust/TS 类型 codegen；`codegen --check` 变成**真门禁**（drift 会 exit 1） | ✅ Done |
| TASK-012 | `crates/storage`：SQLite WAL + 迁移框架 + blob 池（zstd + sha256 内容寻址） | ✅ Done |
| TASK-013 | `crates/audit`：append-only + SHA-256 hash chain + ring buffer 批量 flush（摊销 < 1 ms/条） | ✅ Done |
| TASK-200 | `docs/spec/*` 7 份契约草案的系统性结构缺陷（外来模板块 / 空节 / 断链引用）—— PL-038 闭环 | ✅ Done |
| TASK-201 | `crates/core` 骨架提前（PL-037 闭环） | ✅ Done |
| TASK-202 | 存储**迁移注册表**：storage 只提供机制、各 crate 自持迁移 + 唯一装配点（**ADR-0038**，PL-046 闭环） | ✅ Done |
| TASK-203 | `audit_logs` 列语义去重 + 显式链序：删与 `id` 同义的 `hash`、加 `sequence`（**ADR-0040**，PL-043 / PL-045 闭环） | ✅ Done |
| TASK-014 | `crates/secrets`：OS keychain 封装（`keyring` 4.2 / DPAPI·Keychain·Secret Service）+ `zeroize` + 访问审计注入点（fail-closed） | ✅ Done |
| TASK-016 | `crates/platform/api`：**铁律 7 的唯一平台入口** —— 4 个纯类型（`TargetDescriptor` / `NormalizedPoint` / `Fingerprint` / `CapabilityMatrix`）+ 3 个 trait 形状（RPITIT，**零 `async-trait` 依赖**）+ 能力矩阵 4 条不变量的机器校验；`ResolvedWindow` / `ResolvedElement` = 不透明句柄（铁律 8 有源码扫描断言，含负向样本） | ✅ Done |
| TASK-015 | `xtask` 护栏补齐：`docscan` 4 条结构规则（裸 NUL / 数字节号重复 / 整节为空 / 标题文字重复）+ `crates/core/tests/arch*` 分层断言（`arch::` 由 0 → 5 个测试）+ `check-ledger`（ADR-0039 D3）+ `check-migrations`（PL-047）；同批修 PL-048（flaky）与 PL-051（裸 NUL） | ✅ Done |
| TASK-017 | `crates/platform/windows`：**铁律 7 在 Windows 侧的落地** —— `UiAutomationProvider` 全 9 方法 + `WindowProvider` 全 5 方法（UIA 树快照 / selector 链解析 / `read_text` / `set_value` / `edit_text` / `invoke_action` / `bounds` / `fingerprint` / 窗口枚举与状态）；句柄纪律（铁律 8）有源码扫描断言 + 5 个负向样本；全 crate 零 `serde`。7 条 DRIFT 已全部裁决接受（含 crate 级 `unsafe_code` 放行、`crates/platform/api` 补 `SelectorChain` re-export），PL-068 / 069 / 070 闭环（**ADR-0043 / 0044 / 0045**）| ✅ Done |
| TASK-018 | `crates/platform/windows`：**铁律 5 的 L4（合成输入）落地** —— `SendInput` 封装（VK 路径 + `KEYEVENTF_UNICODE` 文本路径，后者绕过 IME 与键盘布局）、发送前 **100% 前台窗口校验**（不一致 → 置前 + 回读，仍不一致 → `TargetUnresponsive`，绝不盲发）、`SendInput` 返回值逐次校验（UIPI / 87 / 队列被阻塞 / 未识别码四分类）、显示器枚举 + `GetDpiForMonitor` / `GetDpiForWindow` → **实际**显示器的 `CoordinateSpace`、`NormalizedPoint` → `PhysicalPoint`（只经 `CoordinateSpace::to_physical`）、虚拟屏幕归一化、`is_ime_open` 两级查询；纯逻辑留在三平台编译的 `mod.rs`（ADR-0045 的两条非宿主 `--target` clippy 覆盖得到）；真机验收 2/2（坐标误差 0 px / 记事本 Unicode + Ctrl+S 磁盘回读）；新提 PL-074 | ✅ Done |

TASK-016 把**平台抽象层**立起来：`core` / `Host` 从此只能经 `assistant-platform-api` 的 trait 用平台能力
（铁律 7），且**该 crate 全 crate 零 `#[allow]`、零 `unsafe`、零第三方依赖**（除已登记的 `serde`）——
`f64 → i32` 这类"`as` 会饱和 + pedantic 会拦"的转换改用整数域逐位合成，越界一律报 `TargetNotFound`。

治理机制同步前进：**ADR-0039** 把「卡 Done = 同一 PR 内同步 `PLAN.md` + `README.md`」写成硬契约
（DRIFT-202-2 闭环），其机器判据 `check-ledger` 已由 **TASK-015** 落地并**由软门禁转硬**（CI 的 `[HARD #16]`）；
同批把 gov §5.1 **#5 arch test** 也转硬 —— 它此前是 `running 0 tests` 的假绿，现在是真的 5 个断言。

TASK-017 把**平台抽象层**在 Windows 侧兑现：`assistant-platform-windows` 提供 UIA 树快照、selector 链解析、
读写与动作、窗口枚举与指纹，错误一律映射成带 `ErrorCode` 的 `PlatformError`（铁律 1）；
**L4 合成输入（`SendInput`）与 IME 仍留空并显式返回 `CapabilityMissing`**，归 TASK-018（铁律 5 的层次不能跳）。
真机实测暴露一个**架构层缺口**（记 **PL-068**）：受 TASK-016 冻结的 trait 形状所限，`resolve_element` 只能
从**桌面根**发 `FindAll(TreeScope_Descendants)` → 中位数 **1.53 s**（窗口子树内同一操作只要 30~40 ms）。
本卡**没有**偷偷改搜索策略去掩盖它，而是把证据写进 `docs/PARKING_LOT.md` 等裁决。

TASK-017 的遗留裁决同批收口：**ADR-0043**（元素解析必须有 scope —— `resolve_element` / `wait_for` 的首参改为
`&ResolvedWindow`，搜索起点 = 该窗口的 UIA 根；桌面根搜索在元素解析里彻底消失，PL-068 / DRIFT-017-7 闭环）、
**ADR-0044**（歧义策略收敛为唯一 `ErrorAndAsk`，删掉在候选链模型里不可实现的 `HighestScore`；架构 v2 §6.6 其余
3 种策略写明归属层，PL-069 闭环）、**ADR-0045**（把「非宿主平台」`--target` clippy 写进 `AGENTS.md` §6 验收清单 ——
`clippy` 不链接故不需要 C 交叉编译器，但 `--workspace` 会撞 `cc-rs`，须按 crate 指定；PL-070 闭环）。
同批新提 PL-071 / PL-072 / PL-073（ADR-0035 allow 表缺口 / `*Regex` 命名与子串语义不一致 / 卡片状态行归属机制）。

### 历史小节（按时间倒序）

- **2026-09-19 TASK-059/060/061/062/063/064（xtask 护栏升级六连发）**：
  `xtask` 从 4 个子命令扩到 7 个（新增 `refscan` / `docscan` / `card-check`），
  原 `hygiene / memory-counts / adr-index / guard` 保持；全部在 CI 硬门禁 #12b（`doc-consistency`）下统一跑过。
  `docscan` 扫破表（PL-031）+ setext 风险 + UTF-8 BOM/CRLF/缺末行 LF；`card-check` 是 ADR-0031 D6 的机器化；
  同一批清掉了 `xtask/src` 生产代码里的全部 per-line `#[allow]`（**ADR-0034** / **ADR-0035**）。
### 历史小节（按时间倒序）

- **2026-09-19 TASK-064**（promote `extension_is` helper + 收 repowalk.rs:172 per-line allow）:
    - 新增 `pub fn extension_is(path: &Path, expected: &str) -> bool` 到 `xtask/src/repowalk.rs`（紧邻 `has_rust_extension`）；同步把 refscan.rs 的 local `ext_is` closure 删掉、import 此 helper
    - `collect_repo_files_recursively` 内 2 处 `lower.ends_with(...)` 改 `extension_is(&path, ...)`；删函数级 `#[allow(clippy::case_sensitive_file_extension_comparisons)]`
    - 加 4 条 `extension_is` 单元测试：positive match / case-insensitive / 非 UTF-8 返回 false / 无扩展名返回 false（cargo test 279 → 283 passed）
    - **副作用**（行为变化）：`.ends_with(&format!(".{ext}"))` 在 caller 传大写 ext（如 `"MD"`）时会漏匹配，`extension_is` 修复了此 bug —— **现状** caller 全部传小写（card_check `["md"]` / docscan `["md"]` / refscan `["md","rs","ps1"]`）故无回归；**测试覆盖** test_extension_is_is_case_insensitive 显式断言 4 种大小写组合
    - ADR-0035 §1 baseline 表补登 `repowalk.rs:172` 已清 + §决策 2 加一条「抽到 `pub fn` 替代 per-line allow 必须同步登记」（教训：TASK-063 提升到 helper 后才发现 repowalk.rs:172 还有同型 allow）
    - **真正的最终态**：全 xtask/src 生产代码 per-line allow = 0（refscan:0 + repowalk:0 + docscan:0 + card_check:0 + exemptions:0；保留 = test wrapper 4 处合法 + card_check 9 + exemptions 1 共 10 处 `#[allow(dead_code)]` 占位常量）
    - 详见 `tasks/TASK-064-promote-extension-is-helper.md` 执行记录 9 节 + LEDGER.md 2026-09-19 行
- **2026-09-19 TASK-063**（xtask refscan 清最后 3 处 per-line allow — 达到「生产代码 per-line allow = 0」）:
  - refscan.rs:94 `#[allow(clippy::single_char_pattern)]` → `replace("\r", "\n")` 改 `replace('\r', "\n")`（char 字面量，触发 Pattern impl 即可）
  - refscan.rs:101/103 `#[allow(clippy::case_sensitive_file_extension_comparisons)]` → `lower.ends_with(".md"/".rs"/".ps1")` 改 `Path::extension().and_then(to_str).is_some_and(eq_ignore_ascii_case)`（closure `ext_is` 复用）
  - 删除 `let lower = rel_path.to_ascii_lowercase();` 与配套注释（5 处出现 → 0）
  - 行为不变：refscan 仍报 151 errors（baseline 一致）；UTF-8 非合法扩展名按 `to_str` 失败语义 = 与原本 `ends_with`(`&str`) 在非 UTF-8 路径上失败同形
  - **复核 GAP**：repowalk.rs:336 `#[allow(clippy::case_sensitive_file_extension_comparisons)]` **未在本卡 scope 内**（卡面标题与 In scope 严格限制 refscan.rs），且 ADR-0035 baseline 表也漏列；建议下一卡 `TASK-064` 或新卡处理（统一改 `Path::extension` 模式）
  - 详见 `tasks/TASK-063-clear-last-3-per-line-allows.md` 执行记录 9 节 + LEDGER.md 2026-09-19 行
- **2026-09-19 TASK-062**（xtask render() 返回 Result — 消除 per-line allow）:
  - `pub fn render(findings: &[Finding]) -> String` → `pub fn render(findings: &[Finding]) -> Result<String, std::fmt::Error>`
  - 删除 `#[allow(clippy::unwrap_used, clippy::expect_used)]` per-line allow（TASK-060 遗留）
  - `writeln!(..).expect("...")` → `writeln!(..)?` + `.map_err(|e| e.to_string())?` 在 `run()` 中
  - 行为不变（writeln! to String 永不失败；Result 类型强制 caller 处理 = 编译期保证）
- **2026-09-19 TASK-061**（xtask lint cleanup pass 2 — TASK-060 遗留 5 处 str[Range] + 1 处 stale dead_code + 3 处 test f[0]）:
  - card_check.rs 5 处 str[Range] → 全替换为 `.get(range)` + `?` operator 重构
  - refscan.rs:290 stale `#[allow(dead_code)]` 删除（render 已被 run() 调用）
  - docscan/card_check 测试代码 `f[0]` → `f.first().expect("non-empty")`（3 处）
- **2026-09-19 TASK-059 / TASK-060**（xtask 护栏升级 + 纯重构）：
  - TASK-059 cherry-pick 悬空 commit `10f78db` 收回 → 4 子命令可执行 + ADR-0034 注册
  - TASK-060 人类裁决 B 路（漂移不可忍受）= 纯重构 = 4 模块顶部 `#![allow(...)` 块全清
    （**DoD 硬证据**：`grep '^#![allow' xtask/src/{refscan,docscan,card_check,exemptions}.rs` = 0 命中）
    + 32 处 `indexing_slicing` 用 `while let Some + .get(n).expect()` 全替换
    + `docs/PARKING_LOT.md` PL-NEW 关闭
  - 防御性 PITFALL：`docs/memory/pitfalls.md` 追加「禁止 sub-card 后缀；commit 标题必须对应 `tasks/TASK-NNN-*.md`」
  - 详见 `LEDGER.md` 2026-09-19 三行 + `tasks/TASK-059-...md` / `tasks/TASK-060-...md` 执行记录
- **2026-09-17 TASK-001**：仓库骨架 + CI 8 硬门禁 + ADR 编号登记表建立

## 许可证

`MIT OR Apache-2.0`（见 `LICENSE`；M5 已按双许可裁决落地）。

> 说明：内部项目，暂不公开。双许可 `MIT OR Apache-2.0` 已是现行许可证决定，不再处于待裁决状态。
> 开源前需要完成脱敏，清单待建（见 `docs/PARKING_LOT.md` PL-005）。
