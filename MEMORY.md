# MEMORY.md — 项目长期记忆（**L0 索引层**）

> **本文件只是索引**（ADR-0021），硬上限 **150 行**。全部具体条目在 `docs/memory/`。
> **用途**：让任何新会话的 agent（或新加入的人）在 **2 分钟内**知道"该去哪个文件找什么"，
> 而不是每次全量读入 200+ 行、其中真正相关的只有 2~5 条。
> **超过 150 行 = 有内容该下沉到 L1/L2 了，不要提高上限**（ADR-0021 明确否决过"提到 600 行"）。

## 四种记录文件的分工（不可混用）

| 文件 | 记录什么 | 时间性 | 写法 |
|---|---|---|---|
| **`MEMORY.md` + `docs/memory/*`** | **认知**：已知事实、已否决方案、踩过的坑、应用档案 | 长期有效 | 条目式，带日期与来源；**只追加** |
| `LEDGER.md` | **事件**：哪张卡、哪个 commit、验收结果 | 流水 | 只追加，一行一事件 |
| `PLAN.md` + `plans/*` | **意图**：现在做什么、不做什么 | 当前阶段 | 可覆写，带变更历史 |
| `docs/adr/*` | **决策理由**：为什么这么定 | 永久 | 只增不改，可被新 ADR 取代 |

## 读取路由（★ 按这张表读，**不要全读**；详版见 `docs/memory/README.md`）

| 你要做什么 | 读什么 | 读多少 |
|---|---|---|
| 任何工作开始前 | 本文件 | 全量（≤150 行） |
| **动手前防止重复辩论** | `docs/memory/rejected.md` | **全量**（最短的一个） |
| 接某个应用（如记事本） | `docs/memory/apps/<app>.md` + `target-apps-feasibility.md` §3 | 全量 |
| 查某类事实 / 坑 | `docs/memory/facts.md` 或 `pitfalls.md` | **先 grep，再读命中节** |
| 查"为什么这么定" | `docs/memory/decisions.md` → `docs/adr/NNNN-*.md` | 索引 → 单条 ADR |
| 查"还有什么没定" | `docs/memory/open.md` | 全量 |

## 各文件当前规模（Orchestrator 每次归档/大改后更新本表）

| 文件 | 行数 | 条目数 | 读法 |
|---|---|---|---|
| `facts.md` | 309 | 253 | 按主题分节；**grep 优先**，不必全读 |
| `pitfalls.md` | 317 | 206 | 按主题分节；**grep 优先**，不必全读 |
| `rejected.md` | 60 | 40 | ★ **动手前全量读**（防止同一方案被反复重新提出） |
| `decisions.md` | 390 | 131 | 索引 → `docs/adr/NNNN-*.md` |
| `open.md` | 57 | 26 | `[OPEN]` 待实测/裁决 ＋ `[ASSUMPTION]` **不得当结论用** |
| `apps/notepad.md` | 343 | 0 | 接记事本时**全量读**；8 个固定小节 |
| `apps/paint.md` | 479 | 0 | Read fully when working on Paint; 8 fixed sections plus the current TASK-309 ControlView + ExpandCollapse probe tables (§13.8–§13.23; §11.2/§12 shape-pattern conclusion superseded by §13.9; §13.13's "must select a shape first" is amended by §13.19 for the outline/fill expand case and by §13.21 for the size flyout; sizes are Size1/Size3/Size5/Size8 by aid because Size1 is named 大小, and ADR-0098 exposes them as `paint.size.select` with a pixel-width vocabulary; §13.22 records the full-toolset real-machine path, brush selection switching the active tool, WinUI async expand state, and the TASK-044 T3.1 ten-run 10/10 plus 0 px drag endpoint; §13.24 records TASK-046 T3.3 10/10 one-step undo and stale PopupWindowSiteBridge detection; §13.23 records the TASK-045 T3.2 common-dialog Edit fix dependency, zoom combo direct-child index 12 for 50%, stable capture requirement, Save As default-HEIF pitfall with Tab+P PNG selection, and fingerprint-before-capture timing). Early TASK-044 / TASK-106 / TASK-256 / TASK-294 probe and runtime notes plus the static toolset inventory are archived in `docs/memory/archive/paint-early-probes.md`; selectors remain provisional before real-machine calibration. |
| `apps/excel.md` | 140 | 0 | 接 Excel Adapter/COM 时**全量读**；8 个固定小节，含本机 Office build、`Value2/Formula/Text`、真实 scalar property put/Formula 校准、TASK-409 test-only 10/10 重复写入与 watchdog 证据、`CanUndo=false` 与 COM 生命周期 |
| win32-input-research.md | 193 | 0 | 接 Notepad Adapter + 任何 Win32 输入操作时**全量读**（SendInput / keybd_event / SendKeys / AttachThreadInput / BlockInput / SetForegroundWindow / WindowPattern.Close / UIPI / 推荐 pipeline） |


> **迁移核对（ADR-0021 验证方式 2）—— 历史快照：下面三个数字是「迁移当时值」，不随后续追加变化**：
> 2026-09-18 从单体 `MEMORY.md` 逐条复制到 L1。**L1 当前条目数与各文件行数由 `cargo run -p xtask -- memory-counts` 机器校验**（ADR-0030 D1/D2）—— 禁止在本文件手写派生合计数字（PL-022 根因）
> （≥155，差额为当日新增）→ **零丢失**；当日后续又新增 **7** 条（EOL 补测 ×2、编码假阳性与路径不一致 ×2、
> ADR-0025 与 §10.1 决策 ×2、ADR 编号冲突 N8 ×1）。核对已记入 `LEDGER.md`。
> **当前规模只看上面那张表** —— 它是唯一落点，由 `cargo run -p xtask -- memory-counts` 机器校验；
> 本文件正文**禁止**再出现会随追加漂移的合计数字（规则 `memory/derived-total-in-prose`，ADR-0030 D2）。
> **归档触发**：任一文件 **> 400 行** → 按主题拆入 `docs/memory/archive/`（**按体积不按时间**）；
> 该触发也已机器化（规则 `memory/archive-threshold`，Warning 级）—— 此前它因行数手写过期而**永远不会被触发**。

## 条目格式（单行、可 grep）

```text
- [YYYY-MM-DD][标签][src:来源] 一句话结论 → 因此怎么做
标签：FACT 已验证事实 ｜ DECISION 决策(指向 ADR) ｜ REJECTED 已否决方案(含理由)
      PITFALL 踩坑 ｜ OPEN 未决 ｜ ASSUMPTION 假设(待验证)
更正：不删原条目，追加新条目并在其中写 [supersedes:YYYY-MM-DD]
```

## 更新职责

- **Implementer**：完成任务卡时若产生新 FACT / PITFALL / REJECTED，**必须**追加到对应 L1 文件
  （应用专属的进 `apps/<app>.md`）—— 这是 DoD 的一部分。
- **Orchestrator**：阶段末更新 §1 快照、维护上面的「规模」表、按体积归档、核对路由是否失效。
- **禁止**：删除或改写他人条目（更正用新条目 + `[supersedes:日期]` 标注）。
- **禁止**：把项目结论写进 `~/.codex/memories/`（不版本化、不跨 agent、无法开源 → ADR-0021 已否决）。

---

## §1 项目当前状态快照（可覆写，最近更新：**2026-12-18**）

```text
阶段        ：**阶段 2（Excel L1 COM + Adapter 规范化）InProgress**
              当前阶段与逐卡进度以 `PLAN.md`、`plans/stage-2-excel.md`、`LEDGER.md` 为准；阶段 1 已 closeout
git         ：同步状态看 `git status --short --branch`；当前提交看 `git log -1 origin/main`（不在快照抄哈希）
提交身份    ：snofin18 (via Codex) <snofin@gmail.com>
GitHub 代理 ：以 `git config --global --get-regexp '^(http|https)\..*proxy$'` 输出为准
事实源      ：架构、spec、ADR、任务卡、阶段计划、LEDGER 与长期记忆分别以各自目录和索引为准；
              本快照不抄清单、条数、测试数或覆盖率
代码与工具链：Rust workspace；依赖和工具链以 `Cargo.toml`、`docs/DEPENDENCIES.md` 及门禁输出为准
平台基线    ：Windows 11 24H2/25H2；本机实测和验收证据见 `docs/memory/facts.md`、`docs/memory/apps/<app>.md` 与验收记录
阶段顺序    ：Notepad → Paint → Edge/Chrome（阶段 1）→ Excel（阶段 2）→ Photoshop（阶段 3）
当前边界    ：Excel helper 契约已 Accepted；真实 Excel/COM 人类在场验收、production `tools.json`、
              ToolBus、rollback recipe 与 assembly 仍由后续独立卡开放
执行方式    ：AI coding agent 实现，人类规划+审阅+裁决；一卡一文件（ADR-0031），
              会话与并行约束见 `AGENTS.md` §3
```

---

## §7 归档索引

| 归档文件 | 来源 | 主题 | 登记说明 |
|---|---|---|---|
| `docs/memory/archive/paint-early-probes.md` | `docs/memory/apps/paint.md` | Paint 早期探针、运行时装配、KeyTip 实测与静态工具集清单 | 2026-10-17 TASK-309：将 §9–§12 与 §13.1–§13.7 按主题迁出，主档案由 709 行降至 299 行；原处保留指针。归档规则见 `docs/memory/archive/README.md`。 |
