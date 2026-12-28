# Codex 原生 scheduled tasks（automations）操作手册

> 状态：Active　版本：**1.25**　日期：**2026-12-28**　变更历史见 §9
> 上位：**ADR-0029**（自动化的投递机制改回 Codex 官方 scheduled tasks，Supersedes ADR-0018 的「Windows 任务计划程序 + `codex exec`」方案）、`docs/automation-charter.md` §11
> **用途**：把「Codex 桌面应用的 scheduled tasks / automations 怎么建、怎么改、怎么删、怎么跑、怎么暂停、怎么停」写成可以照着做的操作手册，并且**逐条标明证据强度** —— 哪些是官方写明的、哪些是本机实测的、哪些其实谁都不知道。
> **适用范围**：本机（Windows + Codex 桌面应用 + 第三方 Responses 兼容端点）。**不覆盖** ChatGPT Work 云端任务；**不覆盖** `codex exec` CLI 路径（那是 ADR-0018 的旧方案，只在 §1 门禁不通过时作为回落手段出现）。
> **本手册不是授权**：读完它不等于可以创建 automation。动手前必须先过 §2 的门禁。
> **适用范围（ADR-0050 / ADR-0052，2026-09-26）**：automation 可在**每天任何时间**运行（**不限于某个时段**）。全文一律用**时间中性**的说法：**自动化**、**运行日**、**阶段报告**；历史记录（§8.2 基线表、§9 变更历史、ADR / LEDGER / 任务卡）里的旧词保留不改。
> **改名（ADR-0051，2026-09-26）**：本文件所在目录由 **`docs/nightly/`** 改为 **`docs/automations/`**；正文里的章程路径 / 锁名 / 分支名同步换新（`docs/overnight-automation-charter.md` → `docs/automation-charter.md`、`.nightly.lock` → `.automation.lock`、`nightly/<date>` → `automation/<date>`）。**历史记录**（§8.2 基线表、§9 本表既有行、ADR / LEDGER / 任务卡）仍用旧名，不回溯改写。

> **2026-11-27 硬门禁：每个 automation prompt 必须携带 round 文件交付条款。**
> 2026-11-26 的五个真实槽位都完成了业务任务，但没有任何
> `docs/automations/<run-date>-round-<N>.md`。因此从本版起，创建 automation 时
> 必须把下面这段逐字放进 `automation.toml` 的 `prompt`；建后读取
> `~/.codex/automations/<id>/automation.toml` 核对，缺失则 update 或删除重建，
> 不得保留缺少该段的 `ACTIVE` automation。该要求不改变 ADR-0054，只补齐其执行链。
>
> ```text
> 【本轮硬交付物：round 文件】
> 1. 按 ADR-0088 计算 run-date，并运行
>    cargo run -p xtask -- automation-rounds --run-date <run-date>。
> 2. 必须创建 docs/automations/<run-date>-round-<N>.md；路径占用则顺延，禁止覆盖。
> 3. round 文件必须通过 PR 合并到 origin/main，并在 final 审计中记录：
>    round_file / round_pr / round_merge / round_main_ci。
> 4. 只有 origin/main 已包含 round 文件及合并证据后才允许执行 self_delete。
> 5. 若无法落地 round 文件，必须记录 skipped/failed 原因并保留 automation，禁止静默自删。
> ```
>
> **槽位重叠建议**：近期 2026-11-25 / 2026-11-26 两天的可计算槽位中，最大
> runtime 为 169.8 分钟，最大 planned-to-final 为 202.7 分钟；2.5 小时间隔已经出现
> 00:30 与 03:00 槽位重叠。新建五槽批次建议使用 **3 小时 30 分间隔**，例如
> `17:15 -> 20:45 -> 00:15 -> 03:45 -> 07:15`。这只是运行建议，不改变
> ADR-0046 的 2 小时已决下限；`.automation.lock` 仍是硬互斥判据。

---

## 1. 证据分级图例与术语对齐

每一条操作性结论后面都带下列标签之一。**没有标签的句子 = 组织性说明或推论，不是事实断言。**

| 标签 | 含义 | 能不能当结论用 |
|---|---|---|
| `[官方]` | 官方文档页《Scheduled tasks》写明。本机副本：`C:\Users\fexfe\AppData\Local\Temp\cx_automations.md`（14671 字节，2026-09-18 抓取；文档索引见 `https://learn.chatgpt.com/llms.txt`，页面 URL 后加 `.md` 即得 Markdown 版） | 能。但副本在临时目录、会随清理丢失 → 复核时重新抓 |
| `[实测·探针]` | 本机**真的下发过**工具调用或命令，并观察到返回（2026-09-17 与 2026-09-18 两轮） | 能 |
| `[实测·声明]` | 本机 `automation_update` 工具的自述文本、或 CLI `--help` 的自述；**未实际下发验证** | 能当线索，**不能当已验证行为**；首次真跑时必须复核 |
| `[未验证]` | 官方未文档化 + 本机未验证（含「从字段名推测」） | **不能**。写出来只为登记缺口，不得据此行动 |

**术语对齐**（三套词指同一件事，别混用）：官方文档叫 **scheduled task**；Codex 桌面应用的工具与磁盘目录叫 **automation**（`automation_update`、`~/.codex/automations/`）；本项目章程 §11 沿用旧词 **heartbeat** 指「挂回既有 thread 的那一类」。本手册统一用 **automation**，必要时标注它对应官方的哪一类。

> 一个必须先说清的命名事实：官方页通篇用 "scheduled tasks"，全文**没有出现** `cron`、`heartbeat`、`notification`、`delete`、"run now" 这些词（2026-09-18 对副本做过全文检索）`[实测·探针]`。`cron` / `heartbeat` 是**本机工具侧**的判别式取值。所以「官方怎么描述 cron」这类问题没有答案 —— 官方只区分 **standalone** 与 **in-a-chat** 两类。

> **本手册 `[实测·探针]` 的覆盖面（诚实声明）**：只覆盖四件事 —— 「schema 探明（判别式取值与必填字段）」、「`mode = "view"` 的返回」、「`~/.codex/automations/` 的磁盘现状」、「`codex --help` 的子命令列表」。**不覆盖任何「创建成功之后的运行行为」**，那部分全部是 §8 的待验项。这是 ADR-0029 D2「本轮只调研落档、不做端到端调试」的直接后果。

---

## 2. ✅ 启用前置门禁（GATE-0）：**已通过（2026-09-24）** —— 先证明端点吞得下 automation 的投递方式

**一句话：在「端点兼容性实测通过」之前，禁止创建任何真实 automation —— cron 与 heartbeat 都禁。**

> **状态（2026-09-24）**：✅ **GATE-0 已通过**（执行人 = 本项目 agent，人类已授权本次调试时段）。
> GATE-0.1 ~ GATE-0.4 四条全部实测成立；结论、证据与「哪些断言**没有**测」见 **§8.2 基线表 2026-09-24 行**与 §8.3。
> 机制**已可用**，但**当前 automation 数 = 0**（2026-09-25 建的两个已于当日按人类指示**全部删除**；更早建的两个**常驻** automation 也已删除。**更正（2026-09-25）**：那两个任务**确实是「一次性」** —— `COUNT=1` **被调度器采纳**，当时看到的「每天执行」来自 UI 把该规则显示成「每日」，见 §4.1.a 末「更正块」）
> **状态（2026-09-26 当日复核）**：人类 2026-09-25 指令建立的三个一次性任务（`ai-assistant-one-shot-{0000,0300,0600}` → TASK-024 / 025 / 026）**已各触发一次并全部完成**（00:00:13 / 03:00:16 / 06:00:19，+08；三者 `next_run_at` 均已清空、无第二次触发），三张卡已合并进 `main`（PR #41~#44）。
> ⚠ **跑完不会自动删除** —— 应用**没有**「跑完自删」内置选项（asar 全文检索 0 命中，见 §4.4 / §8.2），任务条目会一直留在 Scheduled 列表里（保持 `ACTIVE`，只是不再触发）→ 已由 agent 显式 `mode = "delete"` 清空，**当前 automation 数 = 0**（磁盘只剩 `.run-jitter-salt`）。**「让 run 自己删掉自己」的配方见 `#### 4.1.b`。**
> （磁盘复核：本机回到只剩 `.run-jitter-salt` 的基线）。人类同日给出的**正确形态**（**ADR-0046**）= **人类指令驱动的「一次性」任务**：
> 建立需人类指令；**不同自动化之间间隔 ≥ 2 小时（默认 2 小时）**；**同时存在的多个 automation 的开始时刻必须互斥**；**任务内容按实际进度现场决定**（prompt 不写死卡号）；
> **任何时间**均可提出。→ 「一次性任务」的建法已写进 §4.1 节末子块（`#### 4.1.a`）：**写法 = `RRULE` 加 `COUNT=1`，且必须同时给 `BYHOUR` / `BYMINUTE`（已本机端到端实测确认）**；跑完之后的清理走 `#### 4.1.b`（完成后自删）。见 §9 v1.2 ~ v1.9。
> 下文的四条「为什么」是 2026-09-17 的原始实测记录（**只追加原则，保留不改**）；
> 其中 E1 的投递形态已在 2026-09-24 改变 —— 见**下文四条之后的更新块**。

为什么（ADR-0018 的实测结论，在被新实测推翻之前仍然成立）：

- automation **不把 prompt 当 user message 投递**，而是注入一条合成的工具执行结果
  `FunctionCallOutput { id: None, call_id: None, name: "automation_update", namespace: "codex_app" }` `[实测·探针]`（2026-09-17）
- 本机使用第三方 Responses 兼容端点（阿里云百炼 compatible-mode，`model = qwen3.8-max`；连接串与令牌在本机 `~/.codex/config.toml` 的 `[model_providers.custom]`，**本手册不复制其中任何值**），它对请求体做严格校验 → **400 拒绝** `[实测·探针]`
- 首轮投递时 Codex 还会临时生成非法 id `at_<uuid>`（该端点要求 `msg_` 前缀），而这个 id **从不落盘** → 「等长补丁修 rollout」的办法无效 `[实测·探针]`
- **heartbeat 的额外毒性**：毒项沉入长驻 thread，加上 `disable_response_storage = true` 每轮重放全量历史 → 该 thread **此后每次提问都失败**，等于永久报废（新开 thread 正常）`[实测·探针]`。ADR-0018 已经为此付过一个 thread 的代价。

> **2026-09-24 更新（GATE-0 实测，推翻 E1 的形态）**：automation 现在把 prompt 当作**正常 user message** 投递
> （`role = "user"`、`msg_…` 前缀的合法 id，正文前缀为 `Automation: <name>` / `Automation ID:` /
> `Automation memory:` / `Last run:`），**不再注入 `call_id: None` 的合成 `function_call_output`** `[实测·探针]`。
> 后果：① 端点 400 的根因**消失**；② 「毒项沉入长驻会话」的失效模式**未复现**（heartbeat 探针跑完后同一 thread 仍能正常回答）。
> **上面的旧条目按只追加原则原样保留** —— 它们仍是回退方案（ADR-0018）的历史依据，也是「为什么当初要设这道门禁」的记录。
> 本机端点与模型同期也换了（阿里云百炼 `qwen3.8-max` → `opencode_go` / `deepseek-v4.1-flash`），见 §8.2。

门禁规则：

| # | 规则 | 理由 |
|---|---|---|
| GATE-0.1 | 端点兼容性未实测通过前，不创建任何真实 automation | 上面四条 |
| GATE-0.2 | 兼容性验证**只允许挂在专门新建的废弃 thread 上**，该 thread 标题**必须以 `nightly-probe-` 开头**（挂 automation 前人工核对前缀；**不要**用 `mode = "view"` 判断，理由见 §4.8），且**两种形态都要验**：先用一次性 heartbeat 做最小验证，再用一个 standalone（cron）探针跑完整链路 | heartbeat 是最小可验证单位，但**生产形态是 standalone / cron**（ADR-0029 D1：heartbeat 不作为自动化主方案）。ADR-0018 记录两者的失败症状并不同（heartbeat 缺 `call_id`；cron 首轮生成 `at_<uuid>`）→ 只验一种会漏判 |
| GATE-0.3 | **绝不在主线工作 thread 上验证** | 主线 thread 一旦中毒，人类的交互一并废掉 —— 这是四个候选方案里唯一会污染主线工作的失效模式 |
| GATE-0.4 | 验证跑完必须做 §8 的 D8 清理：删掉探针 automation、处置 probe thread、确认 `~/.codex/automations/` 回到只剩 `.run-jitter-salt` | 不留半状态（AGENTS.md 铁律 1：无静默失败，也不留静默残留） |
| GATE-0.5 | 验证结论（通过/不通过 + rollout 证据）回填本手册 §8.2 基线表与 ADR-0029 的「生效前提」 | 否则下个会话的 agent 会重蹈覆辙（铁律 10：契约先行） |
| GATE-0.6 | **一主一备**：同一时刻只允许一种自动化机制处于 Active。启用回退方案（ADR-0018 的 CLI + 任务计划程序）之前，必须先暂停或删除 automation | 两套调度同时跑会抢 `.automation.lock`、产生无法归因的混合改动（章程 §11.2 的理由）。ADR-0029 D4 把 ADR-0018 定为**回退方案**，不是并行方案 |

**判定「兼容性通过」的硬标准（三条全中才算过）**：

1. 触发后目标 thread 出现**真实的模型回复**（不是 2.6 秒零产出失败）；
2. 触发后在同一 thread 再手工发一条消息，**仍能正常回答**（证明没中毒）；
3. 该会话 rollout 里的合成项要么带合法 `call_id`，要么根本不出现 `at_` 前缀 id。

**2026-09-24 实测结果：三条全中**（cron 2 个 + heartbeat 5 个 `function_call_output` **全部**带合法 `call_id`，
`at_` 前缀 id **0 个**，无 400）→ **GATE-0 通过**。

**不通过怎么办**：回落到 ADR-0018 的路径（Windows 任务计划程序 + `codex exec`，验收清单见 `docs/automations/scheduler-acceptance-test.md`），或直接暂停自动化、回到纯人工推进。ADR-0029 D4 已把 ADR-0018 定为「Superseded 但**保留**」的回退方案，那份清单不删除；启用它之前先按 GATE-0.6 停掉 automation。**不要试图改 rollout 来「修毒项」** —— 首轮投递的 `at_` id 从不落盘，无从修补 `[实测·探针]`。

---

## 3. 概念与两种任务类型对照

| 维度 | **standalone**（本机 `kind = "cron"`） | **in-chat**（本机 `kind = "heartbeat"`） |
|---|---|---|
| 每次运行是否新开 chat | **是**，每次 run 开一个全新 chat，结果报进 **Scheduled** 视图 `[官方]` | **否**，回到既有 chat `[官方]` |
| 是否复用上下文 | 不复用（每次从 prompt 重新开始）`[官方]` | **复用该 chat 的既有上下文** `[官方]` |
| 周期粒度 | 自定义节奏用 custom schedule 控件；高级排期改 RFC 5545 RRULE，官方例：`RRULE:FREQ=MONTHLY;BYMONTHDAY=1;BYHOUR=9;BYMINUTE=0` `[官方]` | **可用分钟级间隔**做主动跟进循环，也可日/周排期 `[官方]` |
| 作用域 | 项目级；**同一个任务可以覆盖多个项目** `[官方]` | thread 级（挂在当前本地 thread 上）`[实测·声明]` |
| 运行位置（Git 仓库） | 二选一：跑在 **local project**（会改你正在编辑的文件，官方明确警告）或 **专用 background worktree**（隔离改动）；两者都在后台跑。非版本控制项目直接跑在项目目录 `[官方]` | 跟随所挂 thread 的 checkout（本机未见独立选项）`[未验证]` |
| 适用场景 | 每次运行应当独立、或希望每个 run 在 **Scheduled** 里单独成条 `[官方]` | 盯长任务直到结束、按固定节奏看某个连接源、按节奏推进 review loop、跑用插件的技能流程、延续长期 research/triage chat 而不丢上下文 `[官方]` |
| 本项目风险 | worktree 会堆积（官方要求归档不再需要的 run）`[官方]`；报告可能落在 worktree 里而主 checkout 看不到（§6 第 7 行） | **毒项永久损坏所挂 thread** `[实测·探针]` → 主线 thread 永久禁挂（GATE-0.3） |
| prompt 写法要求 | 每次都要自足（没有历史可依赖） | 官方要求「耐久」：写清每次运行做什么、怎么判断有没有值得报告的事、什么时候该停下或问人 `[官方]` |

**共同点（两类都适用）**：需要本地文件时，机器必须开机且桌面应用在运行，且所选项目在触发时刻仍在磁盘上 `[官方]`；无人值守运行，使用你的**默认沙箱设置** `[官方]`；组织策略允许时用 `approval_policy = "never"`，若管理端 `requirements.toml` 禁止，则回落到所选权限模式的批准行为 `[官方]`；可以用插件与技能，prompt 里写 `$skill-name` 可显式触发某个技能 `[官方]`；模型与 reasoning effort 可留默认也可显式指定 `[官方]`。

---

## 4. 操作逐条手册

### 4.0 三条通用规则（先读，能省掉大部分踩坑）

1. **优先用自然语言请 Codex 建/改，不要手拼字段。** 官方就是这么设计的：在 chat 里描述「做什么、什么时候跑、每次是回到当前 chat 还是新开 chat」，Codex 会起草 prompt、选目的地，并在范围或节奏变化时更新它 `[官方]`。本机理由更硬：`automation_update` 对外声明的 schema 是**空的**（`properties: {}`）`[实测·探针]`，手拼字段极易撞上只回一句 `Failed to create automation.` 且不指明字段的报错 `[实测·探针]`。
2. **不要手写 raw automation 指令，也不要把 raw RRULE 当交付甩给用户。** 工具声明明确禁止这两件事 `[实测·声明]`。本手册里出现的 RRULE 字符串只是**文档说明**；实际创建一律走 `automation_update` 或应用内 UI。
3. **首次实验优先用 `suggested_create` 而不是 `create`。** 工具声明列出了这个 mode 但没解释语义 `[实测·声明]`；从命名推测是「先渲染一张待人类确认的卡片」`[未验证]`。若推测成立，字段写错也不会真建出 automation，正好配合 GATE-0。**用之前必须先按 §8 的 D3 验证它的语义。**

### 4.1 建立（standalone / `kind = "cron"`）—— **本项目只允许「一次性」形态**（见节末 `4.1.a` 子块）

**走 UI / 自然语言** `[官方]`：在 chat 里描述工作与周期让 Codex 创建；或用 custom schedule 控件；高级排期直接编辑 RRULE。Git 仓库里要选 local project 还是 background worktree（取舍见 §3 表）。

**走 `automation_update` 工具** `[实测]`：`mode = "create"` + `kind = "cron"`，并且**八个字段一个都不能少**（缺任一 → 只回 `Failed to create automation.`，不指明是哪个）：

| 字段 | 说明与本项目取值建议 | 证据 |
|---|---|---|
| `name` | 人类可读、可 grep 的名字，例：`ai-assistant-automation-2330` | 必填 `[实测·探针]`（2026-09-17 探明，记录于 `docs/memory/pitfalls.md`） |
| `prompt` | 每次运行重放的指令。**用户可见**，写成连贯散文；**通知偏好不要写进来**（用 `notificationPolicy`） | 必填 `[实测·探针]`；写法要求 `[实测·声明]` |
| `rrule` | RFC 5545 递推规则。本项目「排期时刻（示例 23:30 / 02:30）」怎么写见 §6 第 12 行 | 字段必填 `[实测·探针]`；RRULE 语法 `[官方]` |
| `status` | **取值 = `ACTIVE` / `PAUSED`**（2026-09-24 实测） | 字段必填 `[实测·探针]`；取值 `[实测·探针]`（2026-09-24） |
| `projectId` | 用 `list_projects` 查本项目的 id；顺带确认 `isGitRepository`。⚠ **必须用 legacy project id** —— 本机 `ai-assistant` = `5b628eec-9ca4-4768-8891-c7744a9dab5e`；app-server id（`01a0a80a-d1e7-7551-9d27-6518a58b78ed`）会被拒且只回 `Failed to create automation.` | 必填 `[实测·探针]`；查法 `[实测·声明]`；legacy 口径 `[实测·探针]`（2026-09-24） |
| `model` | **必须继承创建 automation 的当前人类 thread 的 `model` 原值**。创建前读取 thread 元数据，创建时显式传入，创建后逐字核对持久化结果；禁止应用默认、`config.toml` 默认、provider fallback、历史示例或猜测。详见 §4.1.e / ADR-0119 | 必填 `[实测·探针]`；当前 thread model 可读取 `[实测]`（2026-12-09）；继承规则 `[Accepted]` |
| `reasoningEffort` | 显式给，避免默认值随版本漂移 | 必填 `[实测·探针]` |
| `executionEnvironment` | `"local"`（对应官方的「跑在本地项目或 worktree」）。**本机实测只接受 `"local"`** —— 经工具选 worktree 的写法未找到 | 必填 `[实测·探针]`；取值 `[实测·探针]`（2026-09-24） |

**仍然是 `[未验证]` 的字段**（不要猜着填）：`notificationPolicy` 的确切取值集、时区、单次运行时长上限、并发实例策略、失败重试策略。
**2026-09-24 已探明**（从上面这份「未验证」清单里移出）：`status` = `ACTIVE` / `PAUSED`；
`executionEnvironment` 只接受 `"local"`；`projectId` 必须用 **legacy id**。`destination` **不是**必填（2026-09-17 记的「八字段」口径成立）。

> **探 schema 的办法**（下次补字段时用）：故意只传 `kind`，让校验器把缺失字段一次性全列出来 `[实测·探针]`。这比逐个猜快得多 —— 2026-09-17 那次就是因为不知道这招，把「缺字段」误判成「cron 需要 ChatGPT 鉴权、本环境不可用」，白烧一晚。

**创建后自检**（不要依赖 `mode = "view"`，理由见 §4.8）：

```powershell
Get-ChildItem -Force -Recurse "$env:USERPROFILE\.codex\automations"
```

期望出现 `<id>\automation.toml`（本轮基线：该目录下只有 `.run-jitter-salt`，见 §5）。

#### 4.1.a 本项目只允许的建立形态：人类指令驱动的「一次性」任务（做法 `[未验证]`）

> **依据 = ADR-0046**（人类 2026-09-25 完整规格）：本项目建的 automation **必须是一次性的**，
> 且**建立前必须有人类指令**（agent 不得自行建立，含探针）。

**已知 / 未验证**：

| 项 | 状态 |
|---|---|
| 「建立需人类指令」 | ✅ 规则已定（ADR-0046 A1）；本机习惯 = 由人类在 chat 里给指令，agent 调 `automation_update` |
| 「一次性」的**具体写法** | ✅ **`[已实测·已确认]`（2026-09-25 **更正**；原先的 ❌ `[已否定]` 结论**被推翻**，见本小节末「更正块」）** —— 写法 = 「RRULE 加 `COUNT=1`」**成立**，**但必须同时给 `BYHOUR` 与 `BYMINUTE`**：`rrule = "RRULE:FREQ=DAILY;COUNT=1;BYHOUR=13;BYMINUTE=30"` 能被工具接受并逐字落盘，但**调度器不采纳 `COUNT=1`** —— 两个任务跑完后**仍是 ACTIVE、未被消费**，且人类在 UI 看到的节奏是**每天**，即**事实上是每日重复任务**。**结论（2026-09-25 更正）**：`COUNT=1` + `BYHOUR` + `BYMINUTE` **就是**本项目的「一次性」写法（本机端到端实测：跑一次后 `next_run_at` 清空且不再重算）。**判据修正**：判定一次性要看 `next_run_at` 是否被清空 / 有没有第二个 run —— **不能**看 UI 的 Repeat 文案（UI 没有「单次」档，只会显示成「每日」），也**不能**看 `status`（跑完仍 `ACTIVE` 是设计如此）。**第二重保护 = 完成后自删**（配方见 **`#### 4.1.b`**）：让 run 的**最后一步**调 `automation_update(mode="delete", id=<本任务 id>)` 删掉自己（该动作在 2026-09-24 GATE-0.4 上实测可行）；相关登记 = **PL-081（更正行）/ PL-084 / PL-085** |
| 「不同自动化之间间隔 ≥ 2 h（默认 2 h）；同时存在多个 automation 时开始时刻必须互斥（严禁同一时刻两个）」 | ✅ 规则已定；**由人类给时刻时核对**，agent 只负责发现冲突并提示 |
| 验证判据 | **必须实测**：建立后核对磁盘 `automation.toml` 的 `rrule`，并观察**第二次触发不发生**；结论回填本表（ADR-0046 D2 / 验证方式 1） |

**建完自检（与本节上文同）**：

```powershell
Get-ChildItem -Force -Recurse "$env:USERPROFILE\.codex\automations"
```

期望出现 `<id>\automation.toml`；**并额外把该文件的 `rrule` 抄进当轮报告**，作为「一次性」的第一手证据。

> **2026-09-25 实测（本轮建立的两个一次性任务）**：`automation_update` 两次均返回 `{"automationId": "...", "mode": "create", "status": "ACTIVE"}`；
> 磁盘上出现 `~/.codex/automations/ai-assistant-one-shot-1330/automation.toml`（3837 字节）与 `...-1630/automation.toml`，
> `rrule` 逐字为 `RRULE:FREQ=DAILY;COUNT=1;BYHOUR=13;BYMINUTE=30` / `...;BYHOUR=16;BYMINUTE=30`；
> 落盘字段另有 `kind = "cron"` / `status = "ACTIVE"` / `execution_environment = "local"` / `model` / `reasoning_effort` / `notification_policy` /
> `target = { type = "project", project_id = "..." }` / `cwds = ["D:\\csart\\ai-assistant"]` —— **cron 不需要 `destination`**（与 facts.md 的必填口径一致）。
> **2026-09-25 更正**：当时的判据（人类在 UI 看到「每天」+ 跑完仍 `ACTIVE`）**不足以否证**，结论见下面的**更正块**。两个任务已按人类指示删除（磁盘复核 `~/.codex/automations/` 只剩 `.run-jitter-salt`），**因果与当时记录相反**：它们是货真价实的一次性任务，只是 UI 会把它显示成「每日」。

> **更正块（2026-09-25；`[supersedes:2026-09-25]` 上面那个 ❌ `[已否定]` 与「当日闭环」段）**：
> 上面两条结论**被推翻** —— `COUNT=1` **被调度器采纳**，「第二次触发不发生」**已被本机端到端实测确认**。
> **实测**（探针 `probe-count1-20260925`，`rrule = "FREQ=DAILY;INTERVAL=1;COUNT=1;BYHOUR=22;BYMINUTE=17"`，`ACTIVE`）：
> 建成时 `next_run_at = 2026-09-25 22:17:00` → **实际 22:17:11 触发** → 随后 `next_run_at` = **null**、
> `last_run_at = 22:17:11`、`status` 仍 `ACTIVE`；表 `automation_runs` **只有 1 行**、该 id 的 rollout **只有 1 个**。
> **为什么上次会误判**：① 应用 UI 的 Repeat 控件**没有「单次」档**（只有 hourly / daily / weekdays / weekly /
> custom / monthly / interval 七档），`COUNT=1` 的每日规则**只能显示成「每日」**；② 跑完仍 `ACTIVE` 是**设计如此**
> （一次性任务不转状态，只是把 `next_run_at` 清空）。**判据修正**：看 `next_run_at` 是否清空 / 有没有第二个 run，
> **不要**看 UI 的 Repeat 文案，也**不要**看 `status`（首次证据应取 `~/.codex/sqlite/codex-dev.db` 表
> `automations` 的 `next_run_at` / `last_run_at` 与表 `automation_runs` 的行数）。
> **两条硬性使用约束**：ⓐ `COUNT=1` **必须同时给 `BYHOUR` + `BYMINUTE`** —— 缺了它下次运行时刻直接算成 `null`
> （如 `FREQ=DAILY;COUNT=1` 会**永不触发且不报错**）；ⓑ **不要用 `COUNT≠1` 或 `UNTIL`** —— 它们会掉出「本地钟表」
> 快路径，`BYHOUR` 被按 **UTC** 解释（实测 `BYHOUR=9` → 17:00(+08)、`BYHOUR=14` → 22:00）。
> **仍未验证**：在 UI 里**编辑并保存**这样一条任务会不会把 `COUNT=1` 抹掉（表单重建 RRULE）→ **PL-085**；
> 在验证前，一次性任务**只在工具侧建立与删除**，不要在 UI 里改它的排期。
> 证据全文：`docs/memory/facts.md` 2026-09-25 的 `[supersedes]` 条、`docs/PARKING_LOT.md` PL-081 更正行。

> **2026-10-14 实测更正：`BYHOUR` 走的是「本地钟表」，不是 UTC。** 本条**推翻**上面的
> 「ⓑ 不要用 `COUNT≠1` 或 `UNTIL` —— 它们会掉出「本地钟表」快路径，`BYHOUR` 被按 UTC 解释」
> 里隐含的「`COUNT=1` 也要按 UTC 写」读法：那条 UTC 观察来自**掉出本地钟表快路径**的规则形状，
> **不适用于** `RRULE:FREQ=DAILY;COUNT=1;BYHOUR=H;BYMINUTE=M`。
>
> 实测（2026-10-14 16:17 +08 建 5 个一次性 automation，建完直接读 `%USERPROFILE%\.codex\sqlite\codex-dev.db`
> 的 `automations.rrule` / `next_run_at`）：
>
> - 先按旧口径写 `BYHOUR=9;BYMINUTE=0`（意图 = 本地 17:00）→ `next_run_at` = **2026-10-15 09:00 +08**（被当成**本地** 9 点，落到次日）。
> - 改成 `BYHOUR=17;BYMINUTE=0` → `next_run_at` = **2026-10-14 17:00 +08**（✅ 就是本地 17:00）。
> - 最终 5 个槽位按**本地墙钟**直写：`BYHOUR=17`（17:00）、`19`（19:30）、`22`（22:00）、`0`（00:30）、`3`（03:00），
>   实测 `next_run_at` 依次为 2026-10-14 17:00 / 19:30 / 22:00 + 2026-10-15 00:30 / 03:00（+08），**相邻间隔均 2.5 h**。
>
> 操作口径：**`BYHOUR` 直接填你想要的本时刻小时，不要做 -8 时区换算**（本机 Asia/Shanghai，UTC+8）；
> 判据仍是 `automations.next_run_at`（epoch ms → +08），不看 UI 文案、也不看 `status`。
> 本条的「已确认」范围仅限 `FREQ=DAILY;COUNT=1` + `BYHOUR`/`BYMINUTE`；带 `BYMONTHDAY` 等其它 BY* 的形状仍未复测。

> **2026-10-15 建立记录（人类指令：5 个槽位，首个 17:00，2.5 h 间隔）**：按同一形态建 5 个一次性 automation
> `ai-assistant-task-round-2026{1015-1700,1015-1930,1015-2200,1016-0030,1016-0300}`。
> `rrule` 逐字（本地墙钟直写，**未做时区换算**）：`FREQ=DAILY;COUNT=1;BYHOUR=<17|19|22|0|3>;BYMINUTE=<0|30|0|30|0>`。
> 建后读 `%USERPROFILE%\.codex\sqlite\codex-dev.db` 的 `automations.next_run_at`（epoch ms → +08）依次为
> **2026-10-15 17:00 / 19:30 / 22:00 + 2026-10-16 00:30 / 03:00**，相邻间隔均 2.5 h；`status=ACTIVE`、
> `kind=cron`、`execution_environment=local`、`model=deepseek-v4.1-flash`、`reasoning_effort=high`、
> `project_id=5b628eec-9ca4-4768-8891-c7744a9dab5e`、`notification_policy=failed_runs_only`。
> prompt 与上一批同格式；**建后硬核对已做**：5 份 `automation.toml` 的 prompt 均含 `.automation.lock` 获取/跳过/陈旧接管/释放、
> 运行日归属（00:00-07:59 归前一天）、`git fetch` + `git ls-tree` 轮次序号与 `N_auto` 闸门（>5 只补报告）、轮次文件禁止覆盖、
> 阶段报告触发、先落地再自删、仓库外持久日志路径与事件清单、`shell: "powershell"` 环境硬要求、真机 GUI 禁区、`checks>=11` 合并门禁。

#### 4.1.c-1 `shell: "powershell"` —— **逐条显式声明**，不得依赖默认值

> **2026-10-17 补强（实测驱动，见 `docs/memory/pitfalls.md` 2026-10-17 条）**：本机 `exec_command`
> 的**默认 shell 是 bash**，而 `cargo` / `rg` / `gh` 只装在 PowerShell 侧。误用默认 shell 的命令
> 会**在解析阶段整段不执行**（exit 127 或语法错误），既没有项目错误、也没有任何输出 ——
> 最坏情况是被读成「命令跑了但没结果」。
>
> **实测复发率**：2026-10-17 的 08:20 轮自记 3 次；同日人类会话单轮又复发 4 次以上。
> 说明**只写「环境硬要求」不足以约束**，所以本条的写法升格为：
>
> - **Windows 下默认、优先使用 PowerShell** —— 本机 `exec_command` 的默认值恰好相反（**WSL bash**：`HOME=/root`、仓库在 `/mnt/d/...`），所以这是"必须显式覆盖反向默认"的场景，而不是可选偏好；跨的是**操作系统边界**，不是 PATH 没配；
> - **每一条** `exec_command` 都必须显式带 `shell: "powershell"`，**不存在**「这条很简单所以省掉」的例外；
> - **回退路径（2026-10-18 补）**：PowerShell 自身也会挂 —— 同日人类会话实测 `Get-Date` 都不返回；`2026-10-18-0620` 轮记录 powershell / pwsh / bash / tty 四种壳探测全部零输出约 2 分钟，只有 `cmd` 可用。因此**能力探测失败或 2 分钟内零输出 → 立即回退 `shell: "cmd"`**，并把「PS 挂了」作为机制性事件写进外部日志，**不要**把零输出读成"跑完了没结果"。
> - 多行脚本 / here-string / 管道一律同此，不得依赖默认值；
> - 开工时**先做一次能力探测**（例如 `$PSVersionTable` 或 `Get-Command cargo`），
>   让壳选错这件事在第一分钟就可见，而不是在收尾时才发现某段从未执行；
> - **根因未除**：这是宿主默认 shell 的配置问题，prompt 约束只能降低概率。
>   根治要么改宿主默认 shell，要么由宿主侧在解析失败时给出显式告警 —— 前者已列入待办。

#### 4.1.b 完成后自删（第二重保护）—— 让 run 自己删掉自己

> **背景（2026-09-26 当日复核）**：应用**没有**内置的「跑完即删」开关。asar 解包（`%LOCALAPPDATA%\Temp\asar_engine`，35 个文件）
> 全文检索 `deleteAfter` / `delete_after` / `autoDelete` / `oneShot` / `removeAfterRun` **0 命中**；调度引擎只暴露
> `onDeleteAutomation` 回调钩子（`src-DldfpmrL.js`）。→ 跑完的一次性任务**不会自己消失**：条目保持 `ACTIVE`、留在 Scheduled 列表里，
> 只有 `next_run_at` 被清空（= 不再触发）。**必须显式删除**，否则列表会逐夜堆积。

**配方**：建任务时把「**本 run 的最后一步 = 删除自己**」写进 prompt，并**把 id 直接写死在 prompt 里**：

```text
……（正文任务）……
最后一步：调用 automation_update(mode="delete", id="ai-assistant-one-shot-XXXX") 删除本任务自身；
然后核对 Get-ChildItem -Force -Recurse "$env:USERPROFILE\.codex\automations" 应回到只剩 .run-jitter-salt。
```

**证据强度**：

| 断言 | 强度 |
|---|---|
| run 能删掉自己（`mode = "delete"` 传自身 id 成功） | ✅ `[实测·探针]`（2026-09-24 GATE-0.4 的心跳 run 就是这样自删的；见 §4.4 / §8.2） |
| run 内**可知**自己的 id | ✅ `[实测·探针]` —— 投递的 user message 正文自带 `Automation ID:` 前缀（§8.2）；**且** id 是本项目建任务时自己选定的（由 `name` 派生），可直接写进 prompt，不依赖运行时读取 |
| 应用有「跑完自删」内置选项 | ✅ **无**（asar 全文检索 0 命中，见上） |
| **把自删放在第一步**是否影响本轮继续执行 | ❌ `[未验证]` —— GATE-0.4 那次自删发生在**最后**。**未验证前一律用「最后一步」** |

**为什么自删也要放在「最后一步」而不是「第一步」**：调度路径是 `Os()`（`nextRunAt <= now` 且是一次性 → `null`）
→ 持久化 `Pr(id, null)` → `await ks({...})` **才**真正开 run（`main-*.js`）—— 即 **`next_run_at` 在 run 启动之前就被清空**，
所以**端点故障 = 这一次直接丢失、不会重排**（没有失败重试自愈）。把自删放在最后一步，**失败的 run 就会留下任务条目** ——
这正好是**想要的**信号（遗留条目 = 需要人工看一眼）；放在第一步反而会在「任务其实没跑成」时把证据删掉。

> **仍必须遵守**：建立仍需人类指令（ADR-0046 A1）。本配方只把「跑完谁来删」从人工改成 run 自己，
> **不改变**「人类指令驱动 + 一次性」的形态；**也不**替代阶段人工/agent 复核（`next_run_at` 是否为 null、有无遗留条目）。

> **⚠ 自删的**前置条件**（ADR-0054 D1 / D2，2026-09-26）—— **先落地，再自删**：自删**之前**必须确认本轮的留痕已经在 `main` 上。
> 若本轮**产生了任何留痕**（任务卡执行记录 / `LEDGER.md` 行 / `docs/PARKING_LOT.md` 行 / `docs/memory/*` 条目 / 轮次产物 / 阶段报告）
> 却**没有**可合并的 PR → **必须先开一个 docs-only PR**（按 ADR-0046 A6 的判据合并）**再**自删。
> **唯一例外** = 本轮**完全没产生留痕**（判据 = `git status` 干净 **且** 本轮未写任何 `docs/**` / `tasks/**` / `LEDGER.md`）；
> §11.2 的 `-skipped.md` **本身就是留痕**，故**不**适用例外。**不确定时一律按「先落地」处理。**
> **反例（2026-09-26 真实发生）**：14:15 那次一次性自动化把 `DRIFT-206-1` 的全部证据提交在**未 push 的本地分支**
> 后就自删 → `main` 上既看不到卡片记录也看不到 `LEDGER.md` 行，下一个会话只能重新撞墙。

#### 4.1.c 「prompt 固定块」：每轮必须写进 prompt 的三件事（`.automation.lock` + 轮次产物 + 本地持久日志）

> **依据 = 章程 §11.2（G8 两层互斥锁）/ §11.3（运行日与轮次产物）/ §11.4（阶段报告）/ **§11.12（先落地，再自删）**；本子块由 ADR-0049 追加，**ADR-0054** 修订。**

**背景（2026-09-26 复核）**：2026-09-25 ~ 2026-09-26 实际跑完的 **7 个一次性 automation**（TASK-019 / 021 / 022 / 024 / 025 / 026 / 027）**全部成功**（各 1 turn），
但**没有一个**创建过 `.automation.lock`，也**没有一个**产出 `docs/automations/<运行日日期>-round-*.md` 或阶段报告 —— 因为**建任务时写进 prompt 的正文里没有这两步**。
章程 §11.2 把 `.automation.lock` 定为**必需判据**，所以这是「章程 ↔ 实际 prompt」的缺口（登记 = `docs/PARKING_LOT.md` **PL-087**）。

**因此：每个 automation 的 prompt 必须含下列两个固定块（可照抄）**：

```text
【开工第一步 —— 仓库级互斥锁（章程 §11.2 / G8）】
1. 先看 .automation.lock：不存在 → 建（写清 owner / 起始时间 / 本任务 id）；
   存在且 < 3 小时 → 视为别人在跑：本轮**不动产品代码、不创建 round**，只追加 docs/automations/<运行日日期>-skipped.md
   并在 JSONL 记录锁证据；该留痕仍须走 docs-only PR 合并后自删；
   存在且 ≥ 3 小时（陈旧）→ 把旧锁内容抄进本轮报告后再接管。
2. 顺序落盘：先建锁，再改仓库；**结束前必删自己的锁**（失败也要在报告里写明锁是否残留）。

【收尾 —— 轮次产物 + 阶段报告（章程 §11.3 / §11.4）】
3. 先按 §11.3 计算运行日：本地 **00:00~07:59 → 归属前一天、08:00~23:59 → 归属当日**；再 `git fetch` 后运行
   `cargo run -p xtask -- automation-rounds --run-date <运行日>`。该命令只读取已解析的
   `origin/main` commit 快照（仅缺失 `origin/main` 时才回退本地 `main`），不得改数工作区；
   以命令输出的
   `n_auto` / `next_round` / `latest_human` / `reset_source` / `session_source` / 缺失机制项判断闸门（`N_auto > N`，现行
   `N=⌊2000/400⌋=5`）；命令 FAILED 时不得手数兜底 —— 若超限，本 run
   **只补/校阶段报告，不写代码**；否则写 docs/automations/<运行日日期>-round-<N>.md
   （该路径已存在则**顺延**，**禁止覆盖**），记：本轮做了什么、依据哪些文件、验收结果、遗留；
4. 若本轮是运行日最后一次（人类指定，或按轮数 / 最后时刻判定）→ 另写 docs/automations/<运行日日期>-report.md。

【本地持久日志 —— 仓库外取证（automation 自删后仍可回溯）】
5. 开工后在 `%USERPROFILE%\.codex\automations-logs\<运行日日期>\<automation-id>.jsonl`
   建立本地日志；至少追加 `start` / `gates` / `work` / `pr` / `ci` / `merge` /
   `lock_release` / `self_delete` 事件。日志不得写入仓库、不得写入凭据。
6. 实际生成 `docs/automations/<运行日日期>-round-<N>.md` 的轮次，最终审计必须证明该文件
   已通过 PR 进入 `origin/main`：JSONL 的 `final_audit` 至少记录 round path、PR 号与 merge commit；
   只存在工作区、本地分支或永久 JSONL 不算落地。锁冲突的 `-skipped` 分支记录
   `decision=skipped`、锁证据、skipped path、skipped PR 与 skipped merge，并显式写 `round_file=absent`；
   skipped 留痕同样必须进入 `origin/main`，不得用 `no_pr_no_merge` 例外绕过。
7. 自删前确认本地日志已写入并保留。Codex automation 条目仍必须在最后一步删除；
   仓库外日志**不随 automation 删除**，用于补齐自删后的取证缺口。
```

> **建后硬核对（2026-09-28 复发修复）**：automation 创建成功后，不得直接等触发。必须立刻读取 `~/.codex/automations/<id>/automation.toml`，逐项确认 prompt 已包含上列固定块：
> ① `.automation.lock` 的获取、跳过 / 陈旧接管与释放；② 运行日归属规则（00:00~07:59 归前一天、08:00~23:59 归当日）；③ `git fetch` 后运行 `xtask automation-rounds --run-date <运行日>`，由工具从固定 main 快照计算 `next_round` 与 `N_auto`；禁止再用 `git ls-tree` 手工计数。以 `N_auto`（自每日 08:00、最新人类 prompt 水位、历史 human round 的最晚边界以来 automation 轮次数）判断 `N_auto > N`（现行 5）时只补报告不写代码；命令 FAILED 时先修正缺失机制字段，不能手数兜底；④ 轮次文件禁止覆盖；⑤ 阶段报告触发条件；⑥ 先落地、再自删（round 或 skipped 留痕都必须有 PR/merge evidence）；⑦ 仓库外持久日志路径与事件清单。
> **任一项缺失 → 立刻 `mode = "update"` 修正，或删除后重建；不得保留一个缺少固定块的 `ACTIVE` automation。** 反例（2026-09-27 运行日）：round-1 有轮次产物，round-2 / round-3 的 prompt 没带固定块，结果两轮都完成了产品工作却没有轮次记录；2026-09-28 已按 ADR-0054 的留痕原则 docs-only 回填。以后“建完就核对”是唯一可靠的收口点。

> **`docs/automations/` 直属文件白名单（2026-12-28）**：`xtask automation-rounds` 对运行日快照中的直属文件 fail-closed，只接受 `<YYYY-MM-DD>-round-<N>.md`、`<YYYY-MM-DD>-report.md`、`<YYYY-MM-DD>-report-run1415.md`、`<YYYY-MM-DD>-skipped.md`、固定手册/验收文件与两条历史例外。人工收口/审计报告必须放在 `docs/audits/`（例如 `2026-12-28-holiday-automation-chain-closeout.md`），不得以 `-closeout.md` 等其他名称写入 `docs/automations/`；否则整个 `automation-rounds` 命令会拒绝运行。

> **人类会话自动 reset（2026-10-29，supersedes 2026-10-26 手工留痕口径；ADR-0099）**：
> reset 取三个边界的最晚值：① 本地每日 08:00 对应的新运行日 `round 0`；② 项目级
> `UserPromptSubmit` hook 在**每次人类 prompt** 写入的 prompt 水位；③ 历史
> `机制=human` 轮次。项目 hook 配置在 `.codex/hooks.json`，Windows 入口为
> `.codex/hooks/user-prompt-reset.ps1`，实际调用
> `cargo run --quiet -p xtask -- automation-reset`。该命令通过 `CODEX_SESSION_ID` 定位当前
> rollout，只有 `thread_source=automation` 才按 automation；其他明确来源把仓库外单文件
> `$CODEX_HOME/automations/human-session-reset.v1` 更新到当前 round 顺序末尾，随后输出
> `reset_source=human-session`。人类会话启动时 `automation-rounds` 仍幂等更新同一水位作为
> 兜底；每日 08:00 在没有 prompt 时也可独立生效，输出 `reset_source=daily-0800`。
> 项目 hook **首次使用需在 Codex 完成一次持久 trust**；trust 后每条人类消息自动执行，不需要
> 手工通知。会话来源缺失、rollout 重复或水位损坏时必须显式失败，不得自行假设 reset。

> **Windows shell 强制 guard（ADR-0100）**：所有命令仍应显式
> `shell: "powershell"`。项目 `PreToolUse` hook 额外把每个 Bash 工具调用改写为
> `powershell.exe -NoLogo -NoProfile -NonInteractive -OutputFormat Text -ExecutionPolicy Bypass
> -EncodedCommand <UTF-16LE Base64>`，因此 `shell` 误填不会把命令原文交给 WSL/bash。
> Windows hook 从 `git rev-parse --show-toplevel` 定位脚本；首次启用同样需要 `/hooks` trust。
> 该 guard 不能修复外层 bash 在启动前已被 sandbox 拒绝的宿主错误，此类失败必须显式留痕。

> **OpenAI 官方文档代理回退（ADR-0100）**：访问 `developers.openai.com` /
> `platform.openai.com` / `learn.chatgpt.com` 时先直连；失败后使用 `HTTPS_PROXY` /
> `HTTP_PROXY`，再回退 `http://127.0.0.1:30000`，有界退避重试。可直接运行
> `tools/fetch-openai-doc.ps1 -Url <URL>`；stdout 是正文，stderr 记录 transport / status /
> bytes。只有 HTTP 2xx 且正文非空才可视为访问成功。

> **与 `#### 4.1.b` 自删的顺序**：自删仍是**整个 run 的最后一步**；`.automation.lock` 的**释放**排在自删**之前**（先放锁，再自删）。
> **`[未验证]`**：把「自删」与「放锁」都放在最后一步是否会被中途失败打断 —— 失败时留下条目 + 残留锁正是「需要人工看一眼」的信号（与 §4.1.b 同一口径）。

#### 4.1.d PowerShell 挂起：持续跟踪与排查（2026-10-16 建立）

**背景**：自动化多次报告「PowerShell 探针 > 90 s 零输出」（round 3 的 `gh pr view` / `git fetch` /
`git ls-tree`；round 4 / 5 同为探针挂起），历史 profile 注释里也记过一次「ConsoleHost 卡在 banner、
无 `PS>`」。挂起**条件触发**：2026-10-16 的复现尝试（12 × `git status` + 12 × `git ls-tree` +
`gh pr view`，各带 20 s 超时）**未复现**（最大 793 ms、0 超时）。

**持续跟踪（本次落地）**：`tools/ps-watch.ps1`

- 每 3 s 采样所有 `pwsh` / `powershell` 进程（PID / 启动时间 / 总 CPU / 线程 / 句柄 / 工作集），逐条追加
  JSONL 到 `%USERPROFILE%\.codex\ps-watch\<yyyy-MM-dd>.jsonl`（**仓库外**，任务自删/重启后仍在）。
- 同一 PID 的总 CPU 连续 20 次采样（≈60 s）不前进 → **先按命令行分类，再决定记什么**（2026-10-18 修）：
  命令行含 `Start-Sleep` → 记 `waiting`（主动等待）；否则才记 `stall`，带**命令行**、线程数与每线程
  `ThreadState/WaitReason`。
  **为什么必须先分类**：2026-10-16 全天的 13 条 `stall` 事后逐条核对，**13/13 命令行都含 `Start-Sleep`** ——
  "总 CPU 不前进"对「sleep」和「真挂起」是完全同一个信号，不分流这个计数就没法当证据用。
  修后实测：人造一个 `Start-Sleep -Seconds 40` 进程，看门狗记 `waiting=3 / stall=0`。
- 常驻启动（分离 + 隐藏）：`Start-Process pwsh -WindowStyle Hidden -ArgumentList '-NoProfile','-NonInteractive','-File','%USERPROFILE%\.codex\tools\ps-watch.ps1'`。
  agent 每次 `exec_command(shell: "powershell")` 都会拉起 pwsh 进程，因此**每次使用都被采样跟踪**。
- **开机自启（2026-10-18 落地）**：计划任务 `codex-ps-watch`，`AtLogOn` 触发、隐藏窗口、`ExecutionTimeLimit=0`（不限时长）、
  `MultipleInstances=IgnoreNew`；执行体用**系统安装的** `C:\Program Files\PowerShell\7\pwsh.exe`
  而不是 Codex 运行时缓存里的那份（缓存目录会随应用升级变动，任务会静默失效）。
  脚本部署副本固定在 `%USERPROFILE%\.codex\tools\ps-watch.ps1`（仓库里的 `tools/ps-watch.ps1` 是源，改动后要重新拷贝）。
  **注意**：重启后不再需要人工拉起；若某天发现日志断档，第一件事是 `Get-ScheduledTask -TaskName codex-ps-watch` 看状态。

**2026-10-16 取证快照** `[实测·探针]`：

- agent 的 `powershell` 壳是 **Codex 自带运行时** `…\.cache\codex-runtimes\codex-primary-runtime\dependencies\native\powershell\pwsh.exe`（PS **7.6.5** Core），**不是**系统安装的 PowerShell；`powershell.exe` 仍是 5.1。
- `PSModulePath` 含一个**空条目**（`…\powershell\Modules;;C:\Program Files\WindowsPowerShell\Modules;…`）：
  同一台机器上 `Get-Module -ListAvailable` 由 654 ms 变 **861 ms**（+32%）—— **能解释慢，不足以解释挂起**。
- 用户 profile（`Documents\PowerShell\Microsoft.PowerShell_profile.ps1`）只设 UTF-8 编码 + 定义三个代理函数，**无阻塞调用**；
  冷启动实测 NoProfile 185–215 ms、带 profile 222–243 ms。
- Store 版 PowerShell **已卸载**（`Get-AppxPackage Microsoft.PowerShell*` 为空）→ 之前怀疑的 WindowsApps 模块路径污染**不是现状**。
- Defender 实时保护 **开**；排除项需管理员，**未取证**。
- 环境里**没有** `GIT_TERMINAL_PROMPT` / `GCM_INTERACTION`；`git` 走本机代理 `http://127.0.0.1:10808`，
  而当日实测该代理**会出现 TLS 握手超时**（`gh` 与 `git ls-remote` 都撞到过）。

**待验怀疑（按可能性排序，全部 `[未验证]`）**：

1. **网络/代理阻塞**：`git fetch|push`、`gh *` 经 10808 时上游卡住 → 零输出长时间挂起（当日已实测到 TLS 超时）。
   **缓解**：网络类命令前设 `$env:GIT_TERMINAL_PROMPT='0'` + `$env:GCM_INTERACTION='never'`（避免落到**阻塞式凭据提示**），
   并给网络命令加显式超时（`Start-Process … -PassThru` + `WaitForExit(ms)`）。
2. **控制台编码 / PSReadLine 渲染**：就是 profile 注释记录过的历史形态（GB2312 + CJK 历史）。当前 profile 已设 UTF-8；再遇先看 `[Console]::OutputEncoding`。
3. **签名 / CRL 校验**：模块或脚本签名验证触网取 CRL，网络被拦时按 TCP 超时等待 —— `stall` 事件里的 `WaitReason` 可作线索。
4. **文件系统 / Defender 实时扫描**：仓库与 `.cache` 的排除项未取证。
5. **空 `PSModulePath` 条目**：只解释 ~200 ms，**不解释**挂起。

**下一次挂起时的动作**：① 先**不要 kill**；② 在另一个（未挂起的）壳里 `Get-Content %USERPROFILE%\.codex\ps-watch\<date>.jsonl -Tail 40`
看 `stall` 事件的 `command_line` 与 `thread_states`；③ 必要时 `Get-Process -Id <pid> | Select-Object -ExpandProperty Threads | Select-Object Id,ThreadState,WaitReason`；
④ 结论写进当轮 round 文件的偏差段，并把新事实回填本小节。

**JSONL 取证口径（2026-10-16 补）**：仓库外日志**每行一个 JSON 对象**，**不得**把整行再转义一层。
反例：`ai-assistant-task-round-20261016-0300.jsonl` 曾写成 `{\"ts\":\"…\"}`（整行引号被转义），裸
`ConvertFrom-Json` 直接失败；已按「整行 `\"` → `"` 后解析」归一化，原始字节保留为
`…-0300.jsonl.original-double-escaped.bak`。写日志用 `ConvertTo-Json -Compress` 直接 `Add-Content`，
**不要**经过会转义引号的 shell 层。

#### 4.1.e model 继承创建会话（ADR-0119）

创建任何 `kind="cron"` automation 前，执行以下流程：

1. 读取**当前人类 thread** 的元数据，例如 `read_thread(includeTurns=false)`；
2. 记录 `thread.model` 完整原值。不要 strip provider prefix，不要把版本后缀降级成
   plain slug；
3. 调用 `automation_update(mode="create")` 时把该值显式传给 `model`；
4. 创建后读取 `~/.codex/automations/<id>/automation.toml` 或 `codex.db`，逐字比较
   `model == thread.model`；
5. 读取失败、来源冲突、为空或不一致 → 不保留该 automation，记录 drift 后停止。

同一批次的所有槽位使用同一个创建时快照。只改 prompt / schedule 的 update 保留原
`model`；delete + recreate 使用当前执行会话的 `model`。该规则来自 ADR-0119，
不得用 `~/.codex/config.toml` 的模型值替代。

### 4.2 建立（in-chat / `kind = "heartbeat"`）

**走 UI / 自然语言** `[官方]`：在既有 chat 里说明「按什么节奏回到这个 chat 做什么」。官方对 in-chat 的 prompt 有额外要求：必须**耐久** —— 写清每次运行做什么、怎么判断有没有值得报告的事、什么时候该停下或问人 `[官方]`。这条与章程「仅失败时通知」直接相关（§6 第 6 行）。

**走工具** `[实测·声明]`：`mode = "create"` + `kind = "heartbeat"`。heartbeat 是「挂在**当前本地 thread** 上的主动跟进」，也是循环性请求的默认形态；工具声明还要求：除非用户明确要「每次一个新任务」，否则不要拿 cron 去变通实现 thread heartbeat。

**具体字段名（2026-09-24 已探明）** `[实测·探针]`：`mode = "create"` + `kind = "heartbeat"` + **`targetThreadId`**（挂载目标 thread）+ **`rrule`**（节奏）；
落盘到 `automation.toml` 时字段名是 **`target_thread_id`**；**其余字段可省**（这与 cron 的「八个必填」相反，是本手册里最容易踩的差异）。
另有两条已确知：`kind` 的判别式取值是 `cron` / `heartbeat` `[实测·探针]`；**一个 thread 只允许一个 heartbeat** `[实测·探针]`
（2026-09-16 记录于 `docs/memory/facts.md`；注意同一条里「cron 创建失败」的记载已被 2026-09-17 的探针推翻，别一起采信）。

⚠ **本项目额外禁令**：① **GATE-0 的验证**绝不许挂在主线工作 thread 上（GATE-0.3，与门禁是否已过无关）；
② 自动化主方案**永久不用** heartbeat（章程 §11.1）—— 理由是**上下文累积漂移**，与 2026-09-24 已推翻的「中毒」不是同一件事，
所以「GATE-0 已通过」**不等于**「可以在主线 thread 上挂 heartbeat」。

**本项目定位（ADR-0029 D1）**：自动化主方案是 **standalone（cron）**；heartbeat **不作为自动化主方案** —— 它复用既有 chat 的上下文，一旦端点问题复现就是「毒项沉入长驻会话」的完整重演。heartbeat 在本项目只有一个合法用途：**GATE-0 的最小探针**（§2、§8 的 D1）。

### 4.3 修改

| 路径 | 做法 | 证据 |
|---|---|---|
| UI / 自然语言 | 在 chat 里说「把这个任务的节奏/范围改成 X」，Codex 会更新它；官方明写它能在 scope 或 cadence 变化时更新任务。技能也能创建或更新 scheduled task | `[官方]` |
| 工具 | `mode = "update"`（或 `suggested_update`），带 **resolved id + 全部更新后字段**；未要求改的字段要**原样保留** | `[实测·声明]` |
| 通知策略 | 「别通知我 / 静音」→ `notificationPolicy = failed_runs_only`；「取消静音」→ `notificationPolicy = null`。**不要写进 prompt** | `[实测·声明]`；官方页无 notification 一词 `[官方未写]` |

**`update` 是全量替换语义**：漏字段就可能把既有配置抹掉，或换来一句不指字段名的失败。所以改之前先抄全量字段 —— 读磁盘 `automation.toml`（§5）。`mode = "view"` **不返回字段值**给 agent `[实测·探针]`，指望不上。`suggested_update` 的语义同样 `[未验证]`。

**本项目纪律**：一次只改一个字段，改完立刻按 §4.1 的自检确认落盘，并在 LEDGER 追加一行（改排期属于「影响自动化行为」的变更，必须可归因）。

### 4.4 删除

- **工具** `[实测·探针]`：`mode = "delete"` + `id`（string，必填）。这是少数几个**报错会说清缺什么**的地方 —— 缺 `id` 时校验器明确回「`id` 必填（string）」。
- **UI**：官方页**没有**给逐步点击路径，全文甚至没有出现 "delete" 一词 `[官方未写]` → 具体步骤 `[未验证]`。**Scheduled** 视图里可编辑、暂停、归档（见 §4.7）；「删除」是否等同「归档」，未知。
- **删除后自检**：`Get-ChildItem -Force -Recurse "$env:USERPROFILE\.codex\automations"` 应回到只剩 `.run-jitter-salt`；被删任务关联的 worktree / 分支是否一并清理 `[未验证]`（官方只说 worktree 会堆积、要归档 run，没说删除任务会回收 worktree）→ 删完顺手 `git worktree list` 核对。
- **2026-09-24 实测** `[实测·探针]`：删除后目录**确实**回到只剩 `.run-jitter-salt`，`git worktree list` 无新增；且 **automation 自己（心跳 run）也能调 `mode = "delete"` 把自己删掉**（GATE-0.4 的清理就是这样完成的）。
- **2026-09-26 复核** `[实测·探针]`：应用**没有**「跑完自删」内置选项（asar 全文检索 `deleteAfter` / `delete_after` / `autoDelete` / `oneShot` / `removeAfterRun` **0 命中**，只有 `onDeleteAutomation` 回调钩子）→ 跑完的一次性任务**不会自己消失**，**必须显式删除**。三个一次性任务（`-0000` / `-0300` / `-0600`）跑完后**确实**由 agent 逐个 `mode = "delete"` 清掉，`~/.codex/automations/` 与 `codex-dev.db` 的 `automations` / `automation_runs` 两表**双双回到 0 行**。让 run 自己删的配方见 `#### 4.1.b`。

### 4.5 立即运行（run now）

**结论：没有这个能力。** 两条都查过：

- 官方页全文没有 "run now" / "immediate" 这类手动触发说明 `[官方未写]`；
- `automation_update` 的 `mode` 判别式只有 `view` / `create` / `suggested_create` / `update` / `suggested_update` / `delete`，**没有 run 或 trigger** `[实测·探针]`。

可用的替代（按推荐顺序）：

1. **在普通 chat 里手工把同一个 prompt 跑一遍** `[官方]`。官方本来就要求排期前先这么测：确认 prompt 清晰且范围正确、模型/reasoning/工具行为符合预期、产出可审。这也是本项目**唯一被批准**的「立即运行」。
2. **建一个近时刻触发的排期**当一次性任务 —— 但「不带 RRULE 的单次任务」是否被支持 `[未验证]`（RFC 5545 里单次事件靠 DTSTART 而不是 RRULE）；而且它有约 +2 分钟抖动（§5），本来就不适合「立刻」。
3. **只是想立刻开个同样的活儿**：用 Codex 的 thread 工具新建 thread 或往既有 thread 发消息。那是普通会话，**不是 automation run，不进 Scheduled 视图**，也不受本手册 §2 门禁约束（因为它不走 automation 的投递路径）。

### 4.6 暂停

- **UI** `[官方]`：侧边栏 **Scheduled** 视图有 All / Active / Paused 三个分组（官方页附有该视图的示意图说明），说明暂停控件存在；但官方**没有写逐步点击路径** → 具体步骤 `[未验证]`。
- **工具**：没有 `pause` 模式 `[实测·探针]`。走 `mode = "update"` 改 `status` 字段（`status` 是 cron 必填项 `[实测·探针]`），**取值 = `ACTIVE` / `PAUSED`** `[实测·探针]`（2026-09-24）。
  ⚠ 「暂停 / 恢复」这条路径本身**仍未端到端实测**（§8 的 D7 没跑）→ 正式排期启用前补测。
- **本项目约定**：自动化 一旦连续两次运行 0 产出（章程 §11.5 的上报条件），**先暂停再排查**，不要边跑边改 —— 边跑边改会让你分不清「失败是旧配置造成的还是新配置造成的」。

### 4.7 恢复 / 停止 / 归档

「停止」这个词在本项目里必须拆成三件不同的事，别混：

| 动作 | 语义 | 做法 | 证据 |
|---|---|---|---|
| **暂停 → 恢复** | 任务还在，只是不触发；恢复后继续按原排期跑 | 恢复的官方步骤未写；推测是 §4.6 的反向操作 | `[未验证]` |
| **归档** | 把 run 或 thread 收起来。官方明确要求：worktree 模式下频繁排期会堆积大量 worktree，**不再需要的 run 要归档**，且**除非打算保留它的 worktree，否则不要 pin run** | 归档 run：在 **Scheduled** 视图操作（步骤未写）。归档 thread：用 Codex 的 `set_thread_archived` 工具，**不要**在 automation prompt 里写「跑完把自己归档」这类指令 | 归档 run 的必要性 `[官方]`；视图步骤 `[未验证]`；`set_thread_archived` `[实测·声明]` |
| **删除** | 彻底没了 | §4.4 | `[实测·探针]` |

### 4.8 查看（以及为什么 agent 不能靠它自检）

- **工具** `[实测·探针]`：`mode = "view"` + `id` → 返回 `Rendered automation card in the app.`。三个要点：① 它是**按 id 查单个**，不是列表；② 给一个**不存在的 id 会渲染一张空卡而不报错**；③ 它只渲染 UI，**不把字段值返回给 agent**。
- 第 ② 点直接违反本项目铁律 1「无静默失败」的精神。它是 Codex 侧行为、我们改不了，只能防：**任何「automation 是否存在」的判断都不许用 view 的结果**，一律看磁盘（§5）。
- **找 id**：读 `$CODEX_HOME/automations/*/automation.toml`，按 `name` 或 `prompt` 匹配 `[实测·声明]`。
- **UI** `[官方]`：侧边栏 **Scheduled** 视图就是收件箱 —— 有发现的 run 会出现在那里，需要人注意时有未读标记；可查看 active / paused / completed 任务与 recent runs。

### 4.9 Rollout shell misuse 审计（严格 UTF-8、按 turn）

- 工具：`tools/audit-rollout-shell.ps1`。只读；不修改 rollout、thread history 或水位。
- 脚本要求 **PowerShell 7 / `pwsh`**。PowerShell 5.1 会由 `#requires` 明确拒绝，不静默降级。
- 活跃 rollout 必须用 `FileShare.ReadWrite | Delete` 打开；`File.ReadAllBytes()` 的默认共享模式
  会把“Codex 正在写”误报成“文件损坏”。
- 必须用严格 UTF-8 decoder，不能依赖 `Get-Content` / `ConvertFrom-Json` 的默认输入编码；
  UTF-16/UTF-32 BOM 与非法字节必须失败，UTF-8 BOM 才允许。
- JSON 先用 `System.Text.Json.JsonDocument` 严格解析；`ConvertFrom-Json` 只在严格校验通过后
  做对象投影，因此注释、尾逗号、单引号和 `NaN` 都会被拒绝。
- `turn_context.payload.turn_id` 是逻辑 turn 边界；同一 `turn_id` 可能出现多个上下文段，
  工具必须先按 turn id 合并，再统计。
- `[实测]` 2026-11-26 活跃 rollout：`292,070,878` bytes、`109,905` 行、严格 UTF-8 与 JSON
  `0` error；默认编码/共享模式的失败是审计方法错误，不是 rollout 损坏。
- 默认要求读取期间文件不增长；活跃 turn 若需要诊断快照，必须显式加 `-AllowGrowth`。
  输出会带 `snapshot_complete=false`、`is_latest_turn=true`、`turn_complete=false`，
  不得把该当前 turn 当作最终精确计数。已完成 turn 只有在存在后续 turn 时才标 `turn_complete=true`。
- 首个 `turn_context` 前的 `exec_command`、坏 JSON、非法 UTF-8、超长单行、超量 turn/command
  证据均 fail-closed；不输出“看起来精确但漏项”的总数。

```powershell
pwsh -NoProfile -File tools/audit-rollout-shell.ps1 -SelfTest
pwsh -NoProfile -File tools/audit-rollout-shell.ps1 `
  -RolloutPath '<rollout.jsonl>' -LastTurns 2 -IncludeCommands -AllowGrowth -Format Json
pwsh -NoProfile -File tools/audit-rollout-shell.ps1 `
  -RolloutPath '<rollout.jsonl>' -TurnId '<turn-id>' -IncludeCommands
```

输出按 turn 给出 `powershell` / `bash` / `cmd` / `missing` / `unknown` 计数；`bash` 命令
带物理行号。非法 UTF-8、坏 JSON、无 `turn_context` 或重复 ID 无法唯一定位时必须非零失败。

---

## 5. 磁盘形态（能看，但**不许手改**）

| 路径 | 内容 | 证据 |
|---|---|---|
| `~/.codex/automations/` | automation 的落盘根目录（即 `$CODEX_HOME/automations`） | 路径来自工具声明 `[实测·声明]`；目录存在 `[实测·探针]`（本轮） |
| `~/.codex/automations/<id>/automation.toml` | 单个 automation 的定义文件。找 id、以及 §4.3 要求的「改前抄全量字段」都读它 | 路径 `[实测·声明]`；**内部 schema 已可观察** `[实测·探针]`（2026-09-24）—— 含 `target = { type = "project", project_id = "<legacy id>" }`、heartbeat 的 `target_thread_id` 等；字段名与取值见 §8.2 |
| `~/.codex/automations/.run-jitter-salt` | 一个 UUID（本机 37 字节），用于给触发时刻加随机抖动 | `[实测·探针]`（本轮 `Get-ChildItem -Force` 确认它是该目录下**唯一**条目） |
| `~/.codex/automations/<id>/memory.md` | automation 的**跨轮记忆**文件（自动创建，agent 每轮可读写）。与仓库内的 `docs/memory/*` 是两回事，**不得**拿它承载项目结论 | `[实测·探针]`（2026-09-24） |

**触发抖动 ≈ +2 分钟** `[实测·探针]`：2026-09-17 的 cron 探针约定 11:16 / 11:24，实际 11:17:54 / 11:25:54 触发。抖动由上面那个 salt 决定；**是否可配置、算法是什么，官方未写** `[未验证]`。

**2026-09-24 复测（数值已变，与上面那次不矛盾 —— salt 换了）** `[实测·探针]`：cron 约定 17:40:00 → 实际 **17:40:46（+46 s）**；
heartbeat 约定 18:04:23 → 实际 **18:04:24（约 +1 s）**。→ 计划时刻仍应**避开 00:00 与整点边界至少 10 分钟**（章程 §11.3）。

**本项目纪律：不得靠手改这些文件来管理 automation。** 三条理由：

1. **不可审计**：手改不留痕。出问题时无法回答「这个排期是谁、什么时候、为什么改的」，而 AGENTS.md 铁律 1 与 gov 的台账义务都要求变更可归因。
2. **易与 app 状态失步**：桌面应用在内存里持有 automation 状态，手改磁盘可能与它不一致；下一次应用写入会**静默覆盖**你的手改，且不会有任何报错。
3. **绕过锁协议**：ADR-0028 要求文件改写走「带等待、超时放弃、放弃必通报」的锁；这些文件在仓库外，`xtask guard` 覆盖不到 → 手改等于开一条无锁旁路。

要改就走 §4 的工具或 UI 路径。（同理，`~/.codex/config.toml` 在本手册里只被**引用**、从不被复制 —— 尤其 `[model_providers.custom]` 的连接串与令牌。这是 AGENTS.md §7 的密钥红线，本项目未来要开源。）

---

## 6. 与本项目自动化章程的映射

现行章程 = `docs/automation-charter.md` §11（**v1.23**，2026-10-29；机制 = Codex 原生 scheduled tasks；**排期形态 = ADR-0046 的「人类指令驱动的一次性任务」**）。ADR-0029 把机制从 ADR-0018 的 CLI 路径换回 Codex automation，下表据此逐条对表。下表的「机制缺口」= automation 表达不了、必须靠 prompt 纪律或人类审查兜住的部分。

| # | 章程要求（出处） | 在 automation 机制下怎么表达 | 结论 |
|---|---|---|---|
| 1 | 「运行日日期」：00:00–07:59 开始的运行归属上一运行日、08:00–23:59 归属当日（§11.3） | 机制没有「运行日」概念 → 把归属规则写进 prompt，由 agent 自己算日期 | ⚠ 可表达但脆弱：+2 分钟抖动（§5）会把贴近 08:00 的触发推过日界。**建议**计划时刻距 08:00 至少 10 分钟（ADR-0046 D5 起为建议、非硬规定） |
| 2 | 无人值守轮数上限 `N` 由 §6 派生（现行 5）、每次调度运行 ≤2 轮（§11.3） | 只运行 `xtask automation-rounds --run-date <date>`，以其 `next_round` 派生下一轮号（现有最大 round + 1），同时派生 `N_auto` 与最近 human reset；禁止手数文件 | ✅ 已机器化（ADR-0089；缺失机制字段按 automation fail-closed） |
| 3 | `.automation.lock` 互斥（§11.2 / 门禁 G8） | 只能由 prompt 指示 agent 获取与释放 | ❌ **机制缺口**：没有包装脚本的 `try/finally`，agent 中途失败或被 kill 时**锁不会释放**。缓解：保留章程的「3 小时陈旧锁」规则；获取锁优先用 ADR-0028 的 `xtask guard acquire`（自带等待/超时/放弃通报），但 guard 是**文件级**，仓库级互斥仍需 `.automation.lock` |
| 4 | 只在 `automation/<date>` 分支提交（§0 底线 1） | **local 模式**：要 agent 自己 `git switch -c automation/<date>`（prompt 指令，无强制；官方警告 local 模式会改你正在编辑的文件 `[官方]`）。**worktree 模式**：隔离好，但分支名由 Codex 决定、能否指定 `[未验证]` | ❌ **机制缺口**：无法机器强制分支名。缓解：阶段报告 §① 必须抄 `git log` 的分支与提交清单，人类核对 |
| 5 | 不合并 main（§0 底线 1） | prompt 禁令 | ❌ 无机器强制。而且官方说组织策略允许时 automation 用 `approval_policy = "never"` `[官方]` → 无人值守时**不会向任何人确认**。缓解：自动化白名单只留文档/测试类可逆工作（章程 §2），沙箱取最窄（官方也是这么建议的 `[官方]`） |
| 6 | 仅失败时通知（§11.6 旧依赖） | `notificationPolicy = failed_runs_only`；取消静音设为 `null` `[实测·声明]` | ⚠ 语义与章程要求**高度吻合**，但官方页全文没有 notification 一词 `[官方未写]` → 启用前必须实测「成功运行是否真的静默」（§8 D4） |
| 7 | 阶段报告落 `docs/automations/<运行日日期>-report.md`（§11.4） | prompt 表达；需要沙箱允许写工作区 | ⚠ **worktree 模式下报告落在 worktree 里，主 checkout 看不到** → 人类打开仓库找不到报告。缓解：自动化 用 **local 模式**，或规定人类从该 run 的 worktree/分支把报告取回 |
| 8 | 失败可见性三层信号：退出码 / 日志 / 报告（§11.6） | automation 路径**没有退出码**；官方给的是 **Scheduled** 视图里的 run 记录与未读标记 `[官方]` | ❌ **机制缺口**：没有机器可读的成功/失败判据。缓解：人类每天先看 Scheduled 的未读标记；报告 §① 由 agent 自述结果与门禁状态；细粒度失败原因是否落盘 `[未验证]` |
| 9 | 前置门禁 G1–G7（`cargo fmt` / `clippy` / `test` 全绿才开工，§1） | prompt 引用章程 §1，由 agent 自己跑 | ⚠ 沙箱坑：官方说 **workspace-write 下需要联网的工具调用会失败** `[官方]`。若 crates 未预先 fetch，`cargo test` 会因拉依赖而失败 → 自动化开工前必须**由人类先预热依赖**，或按官方说法用 rules 放行特定命令 `[官方]` |
| 10 | 运行前提：关机/睡眠不补跑（§11.7 ①） | 官方只要求「需要本地文件时保持电脑开机、应用运行，且项目在触发时刻仍在磁盘上」`[官方]` | ⚠ 错过之后是否补跑 `[未验证]`。章程的取舍是「跳过也无害」，两种行为都能接受，但要**实测记录**（§8 D6） |
| 11 | 硬超时 90 分钟（§11.7 ④、ADR-0018 风险表） | 没有对应字段 | ❌ **机制缺口**：无法设运行时长上限。缓解：prompt 写时间预算 + 章程 G7「当前时间 < 05:00」自检 + 人类确认没有卡死进程 |
| 12 | 排期形态：**人类指令驱动的一次性任务**（建立需人类指令；不同自动化之间**间隔 ≥ 2 h（默认 2 h）**；同时存在的多个 automation 开始时刻必须互斥；任务内容按实际进度现场决定）（ADR-0046 / 章程 §11.11） | 每个时刻**各建一个** automation，不用多时刻 RRULE（出问题时可以只暂停 / 只删除一个）；「一次性」的**具体写法** `[已实测·已确认]`（写法 = RRULE 加 `COUNT=1`，且必须同时给 `BYHOUR` / `BYMINUTE`，见 §4.1.a） | ✅ **一次性语义已实测**（本机端到端：计划时刻触发一次后 `next_run_at` 清空、无第二次触发；判据 = 不看 UI 文案、也不看 `status`）；`[未验证]` = RRULE 按哪个时区展开（本机 Asia/Shanghai） |
| 13 | 不操作真实应用；资金/发送/对外发布类永久禁止自动化（章程 §2、AGENTS.md 铁律 6） | prompt 禁令 + 沙箱最窄 | ✅ 与官方建议一致：「从能让任务成功的最窄访问开始，只在必要时才给网络或更大文件访问」`[官方]` |
| 14 | 每轮重锚（重读 AGENTS.md / PLAN.md / 任务卡） | prompt 里要求；而 standalone 每次 run 新开 chat `[官方]`，天然没有上下文累积漂移 | ✅ 这一点比 ADR-0018 的 CLI 路径更省事：机制本身就保证了「每次全新会话」 |

**小结**：14 条里 **4 条 ✅、5 条 ⚠、5 条 ❌**（#3 锁释放、#4 分支强制、#5 不合并 main、#8 机器可读结果、#11 时长上限）。这 5 条是 ADR-0029 相对 ADR-0018 的**净损失**，必须由「prompt 纪律 + 阶段人工核对」承接；承接不了的就是 §7 里的 OPEN 项。作为交换，换回来的是：应用内可见性（Scheduled 收件箱与未读标记）、`notificationPolicy` 的可能性、以及「每次 run 天然新会话」。

---

## 7. 已知机制缺口与风险清单

| # | 缺口 / 风险 | 影响 | 证据 | 缓解或处置 |
|---|---|---|---|---|
| R1 | 端点 400 拒绝 automation 注入的合成工具结果项 | automation 完全不可用；heartbeat 还会永久毒死所挂 thread | `[实测·探针]`（ADR-0018） | **→ 2026-09-24：根因已消失** —— 投递形态改为正常 user message，合成项不再出现（§2 更新块 / §8.2）。本条**保留**为历史记录与回退方案（ADR-0018）的依据；GATE-0 仍是「换端点 / 升级 Codex 后必须重跑」的门禁 |
| R2 | 触发有随机抖动（2026-09-17 记 ≈ +2 分钟；**2026-09-24 复测 cron +46 s、heartbeat 约 +1 s**） | 定时不准；贴近午夜会把「运行日日期」算错 | `[实测·探针]` | 计划时刻避开 00:00 与整点边界至少 10 分钟；日期归属规则写进 prompt（§6 第 1 行） |
| R3 | 创建失败只回 `Failed to create automation.`，不指明字段 | 排错成本高；曾因此误判「cron 需 ChatGPT 鉴权、本环境不可用」，白烧一晚 | `[实测·探针]` | 按 §4.1 的八个必填字段一次给全；仍失败就用「只传 `kind`」让校验器把缺失项全列出来 |
| R4 | `mode = "view"` 对不存在的 id 渲染空卡而不报错 | agent 自检会被骗，以为 automation 还在 | `[实测·探针]` | 存在性判断一律看磁盘 `automation.toml`，不看 view（§4.8） |
| R5 | 没有机器可读的「上次运行结果」（无退出码） | 失败可能无声无息；章程 §11.6 的第①层信号消失 | `[官方]` 只提供 Scheduled 视图与未读标记；细节 `[未验证]` | 人类每天先看 Scheduled 未读；报告 §① 强制自述结果；**登记为 OPEN**（`docs/memory/open.md`） |
| R6 | worktree 堆积 | 磁盘占用与分支噪音 | `[官方]` | 自动化用 local 模式，或按官方要求定期归档不再需要的 run、且不 pin run |
| R7 | heartbeat 污染长驻 thread | 主线工作会话永久报废，人类交互一并受牵连 | `[实测·探针]` | 主线 thread 永久禁挂；验证只用废弃 probe thread（GATE-0.2 / GATE-0.3） |
| R8 | `notificationPolicy` 与 `failed_runs_only` 官方未文档化 | 「仅失败时通知」可能不成立 → 要么每次运行两条噪音通知，要么反过来失败也不通知 | `[实测·声明]`；官方页无此词 `[官方未写]` | §8 D4 实测；不成立就退回「只有文件、没有推送」（章程 §11.6 的现状） |
| R9 | `update` 是全量替换语义 | 漏一个字段就可能抹掉既有配置 | `[实测·声明]` | 改前先抄 `automation.toml` 全量字段；一次只改一个字段并立刻自检 |
| R10 | 无运行时长上限、无并发实例策略 | 一次卡死可能占住本次运行和 `.automation.lock` | `[未验证]`（未见对应字段） | prompt 写时间预算 + 陈旧锁规则 + 人工检查（§6 第 3、11 行） |
| R11 | 组织策略允许时 automation 用 `approval_policy = "never"` | 无人值守时不会向任何人确认，与 AGENTS.md 铁律 6 直接冲突 | `[官方]` | 自动化白名单只留可逆的文档/测试类工作；沙箱取最窄；真实应用与资金/发送类永久排除 |
| R12 | 官方模型退役时间线（GPT-5.5 → 2026-10-14；GPT-5.4 / 5.4-mini → 2026-08-31） | 若 `model` 填了将退役的官方模型，任务会在退役后失效 | `[官方]` | 本机走第三方端点、`model` 必填且显式 → 不受该时间线影响；但**每次升级 Codex 后重跑 §8** |
| R13 | CLI 侧没有 automation 子命令 | 无法用脚本或 CI 管理 automation，不能纳入 `xtask` 门禁 | `[实测·探针]`（本轮 `codex --help`，`codex-cli 0.154.0-alpha.6.2` 的子命令列表里没有任何 automation 相关项） | 接受现实：automation 只能在应用内管理，因此天然不可 CI 化 → 台账义务落到本手册与 LEDGER |
| R14 | ~~heartbeat 的具体字段未探明~~ **→ 2026-09-24 已探明**：`kind = "heartbeat"` + `targetThreadId` + `rrule`（落盘 `target_thread_id`） | 原风险：手拼必失败，且失败不指字段 | `[实测·探针]`（2026-09-24） | 按 §4.2 的字段清单给全；仍优先用自然语言让 Codex 自己组装（§4.0 规则 1） |
| R15 | **沙箱开关不在 `config.toml`**：应用 UI 的权限模式（`~/.codex/.codex-global-state.json` → `permission-selection-by-host-id:local`）覆盖 `sandbox_mode` | 以为改了 `config.toml` 就收紧了沙箱 → **实际仍是 full access**（静默地不安全）；且 automation 用「你的默认沙箱设置」，所以自动化也照此 | `[实测·探针]`（2026-09-24：改 `config.toml` 后新建的 run 仍报 `sandbox=dangerFullAccess`，工作区外写入成功） | **收紧沙箱必须去应用 UI 改权限模式**（config.toml 不够）；改完用「工作区外写入应失败」做**负向验证**。另注：`workspace-write` 下需要联网的工具调用会失败（§6 第 9 行）→ 先 `cargo fetch` 预热 |

---

## 8. 验证清单（**2026-09-24 已执行** —— 结论见 §8.2 / §8.3）

> 断言对象换成 Codex automation；格式沿用 `docs/automations/scheduler-acceptance-test.md`。按 ADR-0029 D4，那份清单**不删除**，改挂「已被取代（当前非主方案），保留为回退方案验收清单」横幅 —— 该标注由主会话执行，**不在本手册的 write scope 内**。
> **谁执行：必须人类在场** —— 首次要现场记录字段名与触发时刻，异常时要能立刻停。**GATE-0 通过前不得建正式排期。**
> **2026-09-24 执行记录**：人类授权调试时段，由本项目 agent 执行；触发时刻与字段名已落进 §8.2 基线表。

### 8.0 前置条件

| # | 条件 | 检查方式 | 期望 |
|---|---|---|---|
| P1 | Codex 版本已记录 | `codex --version` | 记入 §8.2 基线；**版本变了就重跑本清单**（R12 / R13） |
| P2 | 能拿到本项目 projectId | 调 `list_projects` | 非空，且 `isGitRepository` 为真 |
| P3 | 磁盘现状快照 | `Get-ChildItem -Force -Recurse "$env:USERPROFILE\.codex\automations"` | 只有 `.run-jitter-salt`（本轮基线） |
| P4 | 已准备一个**废弃 probe thread** | 新建、标题以 `nightly-probe-` 开头 | 存在，且确认它不是任何在用的工作 thread |
| P5 | 工作区干净、无残留锁 | `git status --porcelain`；`Test-Path .automation.lock` | 空输出；`False` |

### 8.1 断言

| # | 断言 | 判定方法 | 期望 |
|---|---|---|---|
| D1 | **端点兼容性（GATE-0 核心）**：一次性 heartbeat 挂在 probe thread 上能真实产出 | 触发后看 probe thread 是否有模型回复；随后在同一 thread 手工再发一条消息 | 两次都正常；**没有** 400、没有「2.6 秒零产出」 |
| D1b | **cron 全链路**（ADR-0029 D3 的原文要求）：automation 触发 → 端点接受合成项 → 模型正常回复 → 产物落盘 | 建一个 standalone 探针任务（近时刻触发），观察新开的 chat 是否有真实回复、约定的产物文件是否落盘 | 四步全部成立。**门禁要 D1 与 D1b 都过才算通过**（两者失败症状不同，见 GATE-0.2） |
| D2 | automation 定义真的落盘，且字段名可抄录 | 同 P3 的命令 | 出现 `<id>\automation.toml`；把**字段名与取值抄进本手册 §5**，将相应 `[未验证]` 升级为 `[实测·探针]` |
| D3 | `suggested_create` / `suggested_update` 的真实语义 | 用 `suggested_create` 建一个探针任务，观察是否只渲染待确认卡片而不真建 | 记录实际行为：§4.0 规则 3 的推测要么被证实、要么被推翻 |
| D4 | `notificationPolicy = failed_runs_only` 是否真的只在失败时通知 | 让一次运行成功、一次故意失败，观察应用内通知 | 成功静默、失败有通知；不成立 → 按 R8 处置 |
| D5 | standalone 是否每次新开 chat、产出落在哪 | 触发一次 cron 探针，分别检查主 checkout 与各 worktree | 记录：新 chat 的 id、文件落在主 checkout 还是 worktree、分支名是什么 → 决定 §6 第 4、7 行怎么落地 |
| D6 | 抖动量与「错过是否补跑」 | 连续 3 次记录「约定时刻 vs 实际触发时刻」；再把时刻设到过去、让机器睡 5 分钟后唤醒 | 抖动量回填 §5；补跑行为回填 §6 第 10 行 |
| D7 | 暂停 / 恢复 / 删除三条路径都可用 | 依次操作，每次都复查磁盘与 Scheduled 视图 | 暂停后不触发；恢复后触发；删除后 `automation.toml` 消失、目录回到 P3 基线 |
| D8 | **清理**：不留任何探针残留 | 删除所有探针 automation、处置 probe thread、`git worktree list` 无残留 | 全部回到基线；probe thread 若已中毒则**直接删除**，不要试图修 rollout（`at_` id 从不落盘，无从修补） |

### 8.2 基线（首跑时填；**只追加，不改写既有行**）

| 项 | 值 | 首次观察日期 |
|---|---|---|
| `codex --version` | `codex-cli 0.154.0-alpha.6.2` | 2026-09-18 |
| `~/.codex/automations/` 内容 | 仅 `.run-jitter-salt`（37 字节，内容是一个 UUID） | 2026-09-18 |
| `automation_update` 的对外 schema | 空（`properties: {}`） | 2026-09-17 |
| `mode` 判别式取值 | `view` / `create` / `suggested_create` / `update` / `suggested_update` / `delete` | 2026-09-17 |
| `kind` 判别式取值 | `cron` / `heartbeat` | 2026-09-17 |
| 触发抖动 | 约 +2 分钟（约定 11:16 → 实际 11:17:54；约定 11:24 → 实际 11:25:54） | 2026-09-17 |
| `mode = "view"` 的返回 | `Rendered automation card in the app.`（不存在的 id 也返回同一句） | 2026-09-18 |
| 本机 automation 定义文件数量 | 0 | 2026-09-18 |
| `codex --version` | `codex-cli 0.155.0-alpha.16.3`（2026-09-18 记的 `0.154.0-alpha.6.2` 已过时） | 2026-09-24 |
| 桌面应用版本 | `26.917.51856` | 2026-09-24 |
| 端点 / 模型 | 端点 `opencode_go`，`model = deepseek-v4.1-flash`（**已不是** 2026-09-17 记的阿里云百炼 `qwen3.8-max`） | 2026-09-24 |
| **投递形态** | prompt 以**正常 user message** 投递（`role = "user"`、`msg_…` id、正文前缀 `Automation: <name>` / `Automation ID:` / `Automation memory:` / `Last run:`）；**不再**注入 `call_id: None` 的合成 `function_call_output` | 2026-09-24 |
| 触发抖动（cron / standalone） | **+46 s**（约定 17:40:00 → 实际 17:40:46） | 2026-09-24 |
| 触发抖动（heartbeat） | **约 +1 s**（约定 18:04:23 → 实际 18:04:24） | 2026-09-24 |
| cron 必填字段（实测） | 8 个：`kind` / `name` / `prompt` / `rrule` / `status` / `projectId` / `model` / `reasoningEffort` / `executionEnvironment`（`destination` **不需要**） | 2026-09-24 |
| `projectId` 取值口径 | **必须用 legacy project id**（本项目 `ai-assistant` = `5b628eec-9ca4-4768-8891-c7744a9dab5e`）；app-server id（`01a0a80a-d1e7-7551-9d27-6518a58b78ed`）会被拒，只回 `Failed to create automation.` | 2026-09-24 |
| `executionEnvironment` 取值 | 只接受 `"local"` | 2026-09-24 |
| `status` 取值 | `ACTIVE` / `PAUSED` | 2026-09-24 |
| heartbeat 必填字段（实测） | `kind = "heartbeat"` + `targetThreadId` + `rrule`（落盘字段名 `target_thread_id`）；其余字段可省 | 2026-09-24 |
| `automation.toml` 内部 schema | 可观察（原 `[未验证]`）：含 `target = { type = "project", project_id = "<legacy id>" }` 等 | 2026-09-24 |
| 运行位置（cron + local 模式） | 每次 run 开**全新 chat**；产物落在 **`cwd = D:\csart\ai-assistant`（主 checkout，非 worktree）** | 2026-09-24 |
| automation 跨轮记忆 | `~/.codex/automations/<id>/memory.md` 自动创建，agent 每轮可读写 | 2026-09-24 |
| 心跳 agent 能否删掉自己 | **能**（实测调 `automation_update(mode = "delete")` 成功） | 2026-09-24 |
| `::inbox-item` 指令 | `::inbox-item{title="…" summary="…"}` → 把「有发现」推进 Scheduled 收件箱（章程 §11.6 依赖的未读通道） | 2026-09-24 |
| `model_context_window` | 实际 **950000**（≠ `config.toml` 里写的 1000000） | 2026-09-24 |
| 沙箱开关的**实际位置** | **应用 UI 的权限模式**（`~/.codex/.codex-global-state.json` → `permission-selection-by-host-id:local`）**覆盖** `config.toml` 的 `sandbox_mode`；只改 `config.toml` **不生效**（实测：改后新建的 run 仍报 `sandbox=dangerFullAccess`，且工作区外写入成功） | 2026-09-24 |
| 应用是否有「跑完自删」内置选项 | **无** —— asar 解包（35 文件）全文检索 `deleteAfter` / `delete_after` / `autoDelete` / `oneShot` / `removeAfterRun` **0 命中**；调度引擎只有 `onDeleteAutomation` 回调钩子（`src-DldfpmrL.js`） | 2026-09-26 |
| 「一次性」是不是调度引擎的一等概念 | **是** —— `jB(rrule)` 解析 RRULE 后判定「恰好 1 条 rrule + `count === 1` + 无 rdate / exrule / exdate」（`src-DldfpmrL.js`） | 2026-09-26 |
| `next_run_at` 与 run 的先后顺序 | **先清空、后启动** —— `Os()`（`nextRunAt <= now` 且是一次性 → `null`）→ 持久化 `Pr(id, null)` → `await ks({...})` 才开 run（`main-*.js`）→ 端点故障时**这一次直接丢失、不重排**，任务条目留在列表里 | 2026-09-26 |
| 跑完的一次性任务会不会自己消失 | **不会** —— 条目保持 `ACTIVE`、留在 Scheduled 列表，只有 `next_run_at` 变 `null` | 2026-09-26 |
| 三个一次性任务（`-0000` / `-0300` / `-0600`）实跑 | 各触发**一次**并全部完成：00:00:13 / 03:00:16 / 06:00:19（+08）；三者 `next_run_at` 均清空、`automation_runs` 各 1 行、无第二次触发；跑完由 agent 显式删除 | 2026-09-26 |

### 8.3 判定与后续

- **全绿** → ① 把 §2 的 GATE-0 标为已通过 + 日期 + 执行人；② ADR-0029 的「生效前提」标为已满足；③ 章程 §11 按 §6 的映射表重写（改章程需 ADR，ADR-0029 即该授权）；④ 才可创建**正式**的自动化排期；⑤ `LEDGER.md` 追加一行；⑥ 把 D2–D6 的实测结论回填本手册，替换相应的 `[未验证]` 标签。
- **任一项失败** → 不建正式排期；失败项与证据记入 `docs/PARKING_LOT.md`；判断是回落到 ADR-0018 的 CLI 路径，还是触发「连续失败即暂停自动化、回到纯人工推进」的同类条款。

**2026-09-24 执行结果：全绿**（证据 = §8.2 的 2026-09-24 行）。已按上面的「全绿」分支执行：

1. §2 的 GATE-0 已标为**已通过（2026-09-24）**；
2. ADR-0029 的「生效前提」标为已满足（依据其「验证方式」7①）；
3. 章程状态字段回填 → `docs/overnight-automation-charter.md` **v1.5**（§11.1「主方案」现状 + §11.9 当前状态；
   授权来源 = ADR-0029「验证方式」7① 与 **ADR-0041 D5**）；
4. **未创建任何正式排期** —— 人类 2026-09-24 指示「何时排期另行说明」；
5. `LEDGER.md` 已追加一行；
6. D2 / D5 / D6（部分）的实测结论已回填本手册 §4.1 / §4.2 / §5 / §8.2。

**诚实标注：本轮没有测的断言** —— D3（`suggested_create` 语义）、D4（`notificationPolicy = failed_runs_only`
是否真的只在失败时通知）、D7（暂停 / 恢复路径）、D6 的「错过触发是否补跑」→ **仍为 `[未验证]`**。
正式排期启用前应补测这几条（它们不影响「机制可用」这个结论，但影响「失败可见性」的可靠性）。

---

## 9. 变更历史

| 版本 | 日期 | 变更 | 依据 |
|---|---|---|---|
| 1.25 | 2026-12-28 | **补充 `docs/automations/` 直属文件白名单与 closeout 审计落点**：明确仅轮次/报告/skipped/固定文件合法，人工 closeout 审计必须落 `docs/audits/`，不得放宽 fail-closed 校验；版本 1.24 → 1.25 | TASK-479：PR #1205 的 holiday closeout 落在 `docs/automations/` 导致 `automation-rounds --run-date 2026-12-28` 报 unexpected file；迁移到 `docs/audits/` 并恢复被 PR #1206 冲突覆盖的 LEDGER 记录 |
| 1.24 | 2026-12-09 | 新增 §4.1.e：创建 automation 前读取当前人类 thread 的 `model` 原值，显式传给 `automation_update`，建后逐字核对；禁止默认/配置/历史/猜测，失败即 fail-closed | 人类 2026-12-09 明确要求；ADR-0119 / TASK-448 |
| 1.23 | 2026-11-27 | **round 文件交付硬门禁 + 五槽间隔建议**：创建 automation 时必须把 `round_file / round_pr / round_merge / round_main_ci` 与“未落地 round 禁止自删”写进 prompt；建后逐字核对 `automation.toml`。根据近期十个槽位的 169.8 分钟最大 runtime 与 202.7 分钟最大 planned-to-final，建议五槽默认间隔改为 3h30，并给出 `17:15 / 20:45 / 00:15 / 03:45 / 07:15` 示例；不改变 ADR-0046 的 2h 下限 | 2026-11-26 五个槽位业务完成但 round 文件全部缺失；2026-11-25 22:00 与 2026-11-27 00:30 等槽位已出现 2.5h 间隔重叠；TASK-416 |
| 1.0 | 2026-09-18 | 初稿：证据分级图例与术语对齐、GATE-0 端点兼容性门禁、两类任务对照、八类操作的逐条做法（建立 cron / 建立 heartbeat / 修改 / 删除 / 立即运行 / 暂停 / 恢复与归档 / 查看）、磁盘形态与「不许手改」纪律、章程 14 条映射（4 ✅ / 6 ⚠ / 4 ❌）、14 条风险、验证清单 P1–P5 与 D1–D8 | ADR-0029；官方文档副本 `cx_automations.md`（2026-09-18 抓取）；ADR-0018 及其 2026-09-17 探针实测；`docs/overnight-automation-charter.md` §11（v1.3）；本轮 `codex --help` 与 `~/.codex/automations/` 目录实测；`docs/memory/facts.md`、`pitfalls.md`、`rejected.md` 的 2026-09-16 / 09-17 条目 |
| 1.1 | 2026-09-24 | **GATE-0 执行结果回填**：§2 标为**已通过（2026-09-24）** + 追加「投递形态已变」的更新块 + 硬标准三条全中的结论；§4.1 `status` / `projectId`（legacy id）/ `executionEnvironment` 三个字段从 `[未验证]` 升级为 `[实测·探针]`；§4.2 heartbeat 字段清单（`targetThreadId` + `rrule`）从 `[未验证]` 升级为 `[实测·探针]`，并把「额外禁令」写准（验证禁挂主线 / 夜间永久不用）；§4.4 删除路径补实测确认；§4.6 `status` 取值 = `ACTIVE` / `PAUSED`；§5 `automation.toml` schema 与 `memory.md` 补实测、抖动补 2026-09-24 复测值；§6 章程版本引用 v1.3 → v1.5；§7 R1（端点 400）标为「根因已消失」、R2 补复测值、R14 升级为已探明、**新增 R15（沙箱开关在应用 UI）**；§8 标为已执行 + §8.2 追加 18 行基线 + §8.3 写「全绿」分支的执行记录与**未测断言清单** | ADR-0029「验证方式」7①（GATE-0 实测通过 → 状态改 ✅、断言结果落基线）；人类 2026-09-24 授权调试时段并指示「何时排期另行说明」 |
| 1.2 | 2026-09-25 | **正式排期回填**：§2 的「尚未排期 —— 正式排期由人类另行说明后再创建（2026-09-24 指示）」→「**已排期（2026-09-25）**」并写明 automation 名与参数；文件头版本 1.0 → **1.2**（1.1 行写于 2026-09-24 但当时漏改文件头，属既有漂移，随本次一并追平）；§1~§8 其余内容一字未改 | 人类 chat 2026-09-25 授权「允许你进行夜间自动化做 task-019，020 和 021」；ADR-0029「验证方式」7①（GATE-0 通过即可建正式排期）；`~/.codex/automations/ai-assistant-nightly-task-chain/automation.toml` 实测落盘 |
| 1.3 | 2026-09-25 | **补建第二个单时刻 automation**：§2 状态行由「单个 02:30」改为「02:30 + 23:30 两个」，与 §6 第 12 行的建议口径（建两个可独立暂停的单时刻任务）和章程 §11.3（每夜两次）对齐；文件头版本 1.2 → **1.3**。§1 / §3~§8 一字未改 | 人类 chat 2026-09-25 复核请求（「自动化只跑了 019」）；首夜实测证据（02:30 计划 → 02:32:24 实际触发 → 03:22:25 完成，抖动 +2m24s）已记入 `LEDGER.md`；**ADR-0041 D5**（状态字段回填授权） |
| 1.4 | 2026-09-25 | **排期全部撤回**：§2 状态行由「已排期（02:30 + 23:30 两个常驻 automation）」改为「**当前未排期**（已按人类指示删除全部 automation）+ 正确形态 = 人类每晚上手动建立**一次性**任务（一晚 3 个 / 间隔 3 小时 / 按实际进度决定卡号）」，并显式指出 §4.1 尚未记录一次性任务的建法；文件头版本 1.3 → **1.4**。§1 / §3~§8 一字未改 | 人类 chat 2026-09-25 指示删除全部 automation 并说明正确形态；`automation_update(mode=delete)` × 2 + `~/.codex/automations/` 磁盘复核；**ADR-0041 D5** |
| 1.5 | 2026-09-25 | **§2 状态行改写 + §4.1 节末新增「一次性任务」子块（`#### 4.1.a`）**：§2 由「已排期（两个常驻 automation）」改为「**当前 automation 数 = 0**（已按人类指示删除）+ 正确形态 = 人类指令驱动的一次性任务（ADR-0046）」，并显式标注「**一次性写法 `[未验证]`**」；§4.1 标题补「**本项目只允许「一次性」形态**」并在节末新增子块，记录①「建立需人类指令」②「一次性写法」（`COUNT=1` / `UNTIL` 候选，未验证）③「间隔 ≥ 2.5 h（默认 3 h）」④「验证判据 = 磁盘核对 `rrule` + 观察第二次触发不发生」；文件头版本 1.4 → **1.5**。**章节编号保持 §4.0~§4.8 不变**（新内容放进 §4.1 的子块，不新开 §4.x —— 否则 §4.2 等既有交叉引用会断）；**§6 映射表**因**逐字引用**被 ADR-0046 改写的章程口径而同步 —— 表头版本行 v1.5 → **v1.9**、第 1 行「距 00:00 至少 10 分钟」由硬规定改**建议**、第 12 行由「每夜两次 23:30 + 02:30」改为「人类指令驱动的一次性任务 + 间隔 ≥ 2.5 h」，14 行的小结计数（4 ✅ / 6 ⚠ / 4 ❌）**不变**。§1 / §3 / §4.2~§4.8 / §5 / §7 / §8 正文一字未改 | 人类 chat 2026-09-25 完整 7 条规格；**ADR-0046**（D9 显式授权修订 §4.1 并新增一次性建法）；`~/.codex/automations/` 磁盘复核 |
| 1.6 | 2026-09-25 | **一次性写法回填（ADR-0046 D2）+ §2 状态行同步**：§4.1.a 的「「一次性」的具体写法」由 `[未验证]` 改为 **`[部分验证]`**（写法 = RRULE 加 `COUNT=1` + `BYHOUR`/`BYMINUTE`，已实测落盘；「第二次触发不发生」仍未观察 → PL-081），并在该子块末尾追加 2026-09-25 的实测证据块（两个 automation 的 id / `rrule` 逐字 / 落盘字段 / `cwds`）；§2 状态行的「**当前 automation 数 = 0**」改为「**= 2**（均为一次性）」；文件头版本 1.5 → **1.6**。§1 / §3 / §4.0~§4.8 其余 / §5~§8 一字未改 | 人类 chat 2026-09-25 指令建立两个自动化（13:30 → TASK-021 / 16:30 → TASK-022）；`automation_update(mode=create)` × 2 + `~/.codex/automations/` 磁盘复核；**ADR-0046 D2**（下次建立时当场实测并回填本手册） |
| 1.7 | 2026-09-25 | **「一次性」写法实测被否定 + 状态行同步**：§4.1.a 的「「一次性」的具体写法」由 `[部分验证]` 改为 ❌ **`[已否定]`** —— `COUNT=1` 被工具接受并逐字落盘、但**调度器不采纳**（两个任务跑完仍 ACTIVE 未被消费 + 人类 UI 观察为「每天」），并写明「应用会**静默降级**为每日，所以判据必须是跑完核对而非创建成功」，给出候选替代机制（**run 第一步自删**，`[未验证]`）；§4.1.a 末尾的「诚实边界」段落改写为**当日闭环**结论；§2 状态行的「automation 数 = 2」改为「**= 0**（两个已删）」；文件头版本 1.6 → **1.7**。§1 / §3 / §4.0~§4.8 其余 / §5~§8 一字未改 | 人类 chat 2026-09-25「两个自动化你建成了非一次性的，是每天执行的了。这违反了当初的规定」；`automation_update(mode=delete)` × 2 + 磁盘复核；**ADR-0046 D2**（验证判据）+ **ADR-0041 D5** |
| 1.8 | 2026-09-25 | **「一次性」写法更正（结论反转）**：§4.1.a 的「具体写法」由 ❌ `[已否定]` 改为 ✅ **`[已实测·已确认]`** —— `RRULE` 加 `COUNT=1` + `BYHOUR`/`BYMINUTE` **就是**可用的「一次性」写法（本机端到端：计划 22:17:00 → 22:17:11 触发一次 → `next_run_at` 清空、`automation_runs` 仅 1 行）；§4.1.a 末尾新增**更正块**（含「为什么上次误判」= UI 无单次档 + 跑完仍 ACTIVE 是设计如此，判据修正，以及两条硬性使用约束）；§2 状态行的「否证」段与 §4.1.a 的「当日闭环」段同步改写；文件头版本 1.7 → **1.8**。§1 / §3 / §4.0~§4.8 其余 / §5~§8 一字未改 | 2026-09-25 深夜本机端到端实测（`probe-count1-20260925` → `~/.codex/sqlite/codex-dev.db` 的 `automations` / `automation_runs`）+ 应用自带调度引擎源码（asar 解包）；**PL-081 更正行 / PL-084 更新 / PL-085 新提** |
| 1.9 | 2026-09-26 | **新增 `#### 4.1.b`「完成后自删（第二重保护）」配方 + §4.4 补实测 + §8.2 追加 5 行基线 + §2 状态行同步**：把 2026-09-25 深夜只当「可选机制」提过的「run 自删」写成可照做的配方（自删写进 prompt 的**最后一步** + **id 直接写死**），并标清证据强度（run 能删自己 = `[实测·探针]`；把自删放**第一步**是否影响本轮执行 = `[未验证]`）；§4.4 补「应用**没有**内置跑完自删开关（asar 全文检索 0 命中）→ 必须显式删除」；§8.2 追加 5 行（无内置自删 / 一次性是一等概念 / `next_run_at` 先清空后启动 / 跑完不自动消失 / 三个一次性任务实跑记录）；§2 状态行补 2026-09-26 晨间复核块，并把 2026-09-24 状态行里过期的「具体写法 `[未验证]`」改成已实测口径；§4.1.a 只改「第二重保护」那一句（指向 `#### 4.1.b`）；文件头版本 1.8 → **1.9**。§1 / §3 / §4.0 / §4.2 / §4.3 / §4.5~§4.7 / §5~§7 一字未改 | 人类 chat 2026-09-26「三个自动化还是没有删除。需要完成后及时删除。找找有什么办法可以实现完成后自动删除」；本机实测（`codex-dev.db` 的 `automations` / `automation_runs` 双双 0 行 + `~/.codex/automations/` 只剩 `.run-jitter-salt`）+ asar 解包源码；**ADR-0046 D2**（验证判据回填）；**PL-084** |
| 1.10 | 2026-09-26 | **最小间隔 2.5 h → 2 h（ADR-0049）+ 新增 `#### 4.1.c`「prompt 固定块」**：§4.1 顶部引文、§4.1.a 的规则行、§6 映射表第 12 行的数值由 2.5 h 改为 **2 h（默认 3 h 不变）**，并**修正该行两处过期标记**（`[未验证]` → `[已实测·已确认]`、`⚠ 机制未验证` → `✅ 一次性语义已实测`）+ 同步 §6 小结计数 4✅/6⚠/4❌ → **5✅/5⚠/4❌**；**新增 §4.1.c**，把章程 §11.2 的 `.nightly.lock` 获取 / 释放与 §11.3 / §11.4 的 `docs/nightly/<当夜日期>-round-*.md` / 晨间报告写成**可照抄的 prompt 固定块** —— 起因 = 2026-09-26 复核发现 7 个一次性 run **全部成功但无一建锁、无一写轮次产物**（prompt 正文里没有这两步；登记 PL-087）；并写明与 `#### 4.1.b` 自删的顺序（先放锁、再自删）；文件头版本 1.9 → **1.10**。§1 / §3 / §4.0 / §4.2~§4.8 / §5~§8 正文一字未改 | 人类 chat 2026-09-26「如果运行时间小于 2.5 小时，那么要给一个新的最小运行间隔时间」+「检查自动化整个流程是否运转正常」；7 个一次性 run 的一手时长与「无锁 / 无轮次产物」复核；**ADR-0049**（授权修订 §4.1 并新增 §4.1.c）；**PL-087** |
| 1.11 | 2026-09-26 | **时间中性化 + 默认间隔 2 h + 开始时刻互斥（ADR-0050）**：① 文件头新增**适用范围**声明（automation 适用于**每天任何时间**；「当夜」= **运行日**、「晨间报告」= **阶段报告**；路径 / 目录 / 锁名属历史命名 → PL-089）；② §4.1 顶部引文、§4.1.a 的规则行、§6 映射表第 12 行的**默认值 3 h → 2 h**（下限仍 2 h），并写入**开始时刻互斥**（同时存在 ≥ 2 个 automation 时严禁同一时刻开始 / 同时运行）；③ §4.1.c 的产物名由 `<当夜日期>` 改为 `<运行日日期>`；文件头版本 1.10 → **1.11**。§1 / §3 / §4.0 / §4.1.b / §4.2~§4.8 / §5 / §7 / §8 正文一字未改 | 人类 chat 2026-09-26 三点指令；**ADR-0050**（授权修订 §4.1 / §4.1.a / §4.1.c / §6） |
| 1.12 | 2026-09-26 | **去夜间化改名（ADR-0051）**：目录 `docs/nightly/` → **`docs/automations/`**；正文里章程路径 / 锁名 / 分支名换新；文件头加改名注记。§8.2 基线表、§9 本表既有行保留旧名，不回改 | 人类 2026-09-26「PL-089 可以改名」；**ADR-0051** |
| 1.13 | 2026-09-26 | **全量措辞去夜间化（ADR-0052）**：§1~§8 的 `夜间 / 每夜 / 当夜 / 晨间 / 整夜` 全量换成 `自动化 / 每次运行 / 运行日 / 阶段报告 / 本次运行`；文件头适用范围声明改为「一律时间中性」。§8.2 基线表、§9 变更历史既有行、数字预算不动 | 人类 2026-09-26「做「全量措辞」扫」；**ADR-0052** |
| 1.14 | 2026-09-26 | **「先落地，再自删」+ 轮次编号取 `main`（ADR-0054）**：§4.1.b 新增自删的**前置条件**（本轮产生留痕却没可合并 PR → 必须先开 docs-only PR 再自删；唯一例外 = 完全没产生留痕；`-skipped.md` 不属例外）；§4.1.c 的固定块把轮次编号的取数改为 **`main`**（`git ls-tree`，禁止数工作区；路径已占用则顺延、禁止覆盖）；§4.1.c 依据行补 §11.12 | 2026-09-26 两个一次性自动化暴露：① 14:15 轮把 DRIFT-206-1 证据留在未 push 的本地分支后自删；② 同日两轮都写 `round-1`，前一轮记录被覆盖 |
| 1.15 | 2026-09-28 | **新增建后硬核对，防止固定块只写在手册却漏进 prompt**：在 §4.1.c 的固定块后要求创建成功后立即读取 `automation.toml`，逐项核对锁、运行日、`git ls-tree` 轮次编号、禁止覆盖、阶段报告与先落地后自删；任一缺失必须 update 或重建，不得保留缺固定块的 ACTIVE automation。**反例** = 2026-09-27 运行日 round-2 / round-3 完成产品工作但漏写轮次产物，已 docs-only 回填。 | 人类 2026-09-28 复核要求；ADR-0054；2026-09-27 运行日实际缺失证据 |
| 1.16 | 2026-10-13 | **prompt 固定块补运行日 / N>3 / 仓库外持久日志**：§4.1.c 从“两件事”改为“三件事”，明确要求先按 §11.3 归运行日、N>3 只补报告不写代码，并在 `%USERPROFILE%\.codex\automations-logs\<run-date>\<automation-id>.jsonl` 留下 start / gates / work / PR / CI / merge / lock_release / self_delete 事件；建后硬核对新增第 ⑦ 项。Codex automation 条目仍必须自删，仓库外日志不删。 | 用户 2026-10-13 裁决；`docs/audits/automation-26-audit-2026-10-13.md`；26 轮审计发现 N>3 漂移与自删后取证缺口 |
| 1.17 | 2026-10-14 | **§4.1.a 追加「`BYHOUR` 走本地钟表」实测更正块**：旧文里「`BYHOUR` 被按 UTC 解释」的观察只适用于**掉出本地钟表快路径**的规则形状，**不适用于** `FREQ=DAILY;COUNT=1` + `BYHOUR`/`BYMINUTE`。2026-10-14 建 5 个一次性 automation 时当场实测：`BYHOUR=9`（意图本地 17:00）落到 `next_run_at` = 2026-10-15 09:00 +08，改成 `BYHOUR=17` 后 = 2026-10-14 17:00 +08；5 槽位按本地墙钟直写后 `next_run_at` = 17:00 / 19:30 / 22:00（10-14）+ 00:30 / 03:00（10-15），相邻间隔均 2.5 h。口径改为「`BYHOUR` 直接填本地小时，不做 -8 换算」。文件头版本 1.16 → **1.17**。§1 / §3 / §4.0 / §4.1.b~§4.1.c / §4.2~§8 正文一字未改 | 人类 2026-10-14 指令建 5 个一次性自动化（本地 17:00 起、间隔 2.5 h）；`automation_update(mode=create)` × 5 + `mode=update` × 5 + `~/.codex/automations/*/automation.toml` 与 `codex-dev.db` 的 `automations` 表实测；**ADR-0046 D2**（下次建立时当场实测并回填本手册） |
| 1.18 | 2026-10-29 | **human reset 改为会话自动水位（ADR-0099）**：`automation-rounds` 从 `CODEX_SESSION_ID` rollout 的 `thread_source` 自动区分 human / automation；人类会话写仓库外单文件 `$CODEX_HOME/automations/human-session-reset.v1`，automation 从该水位后累计。§4.1.c 固定块、建后硬核对与 2026-10-26 人工留痕段同步改写；历史 `机制=human` 轮次继续兼容但不再要求手工创建 | 用户 2026-10-29 明确裁决「N_auto 计算错误，每次人类会话都应该重置，而不是需要手工通知重置」；TASK-341 |
| 1.19 | 2026-10-29 | **补齐每日 08:00 与每次 prompt reset**：§4.1.c 固定块、建后硬核对和 reset 说明改为每日 08:00、`UserPromptSubmit` hook 每条人类消息水位、历史 human round 三者的最晚值；记录 `.codex/hooks.json` / `.codex/hooks/user-prompt-reset.ps1` 与首次持久 trust 要求。1.18 的会话级描述保留为历史节点 | 用户 2026-10-29 最终确认「每天早上8点 N_auto 自动重置」且「和我有对话就自动重置，并不仅限于新开会话」；ADR-0099 / TASK-341 |
| 1.20 | 2026-10-29 | **PowerShell 强制 guard + OpenAI 文档代理回退**：记录 `PreToolUse` 对所有 Bash 工具调用的显式 PowerShell `-EncodedCommand` 重写、Git 根路径解析与 trust 边界；官方文档直连失败时按环境代理 → 本机代理有界回退，并新增 `tools/fetch-openai-doc.ps1` | 用户 2026-10-29 要求彻底解决频繁误用 bash，并允许 OpenAI 页面直连失败后尝试代理；ADR-0100 / TASK-342 |
| 1.21 | 2026-11-17 | **main-only 轮次来源收口**：固定 main commit 后只读 `docs/automations/` 直属文件；工具成为 `next_round` / `N_auto` 唯一来源；Git 子进程清空大小写不敏感的 `GIT_*`、禁用 lazy fetch、有界读取并 30 秒超时；round 与 skipped 留痕都必须有 PR/merge evidence | TASK-379 独立 review 发现旧 `git ls-tree` 手数、skipped 自删冲突与 Git 子进程边界后修订 |
| 1.22 | 2026-11-26 | **新增 rollout shell misuse 严格审计入口**：§4.9 记录活跃 rollout 的共享只读打开、严格 UTF-8 流式解码、`System.Text.Json` 严格校验、按 `turn_id` 合并上下文与 bash 命令定位；新增 `tools/audit-rollout-shell.ps1`、pwsh 7 selftest 与 PowerShell 5.1 明确拒绝 | TASK-408 根因复核：默认 `Get-Content` 编码、`ReadAllBytes` 共享模式与宽松 JSON 会共同造成误判 |
