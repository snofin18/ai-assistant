# decisions.md — 已决策索引（DECISION）

> 标签 `[DECISION]` = 已定案的决策，**详情一律在 ADR / v2 对应章节**，本文件只做索引。
> 改决策 = 新 ADR + 在此追加一行（不删旧行）。

---

> **本文件是 `MEMORY.md` 分层结构（ADR-0021）的 L1 层之一。**
> 写入规则见 `MEMORY.md`「条目格式」与「更新职责」；路由规则见 `docs/memory/README.md`。
> **只追加，不改写他人条目**；更正用新条目 + `[supersedes:日期]` 标注。
> 应用专属的条目**不进本文件**，进 `docs/memory/apps/<app>.md`。

- [2026-09-16][DECISION][ADR:待建 0001] 核心语言 **Rust**；UI 用 **Tauri 2 + React/TS**；工具协议 **MCP-first（`rmcp`）**，内部工具同样以 MCP 表达。
- [2026-09-16][DECISION][ADR:待建 0002] **API 优先**为纲领原则一：L1 应用接口 > L2 命令 > L3 无障碍 > L4 合成输入 > L5 视觉。
- [2026-09-16][DECISION][ADR:待建 0003] **Linux Wayland-first**，X11 仅作 XWayland 兼容通道；按合成器家族分流；只承诺支持矩阵内组合。
- [2026-09-16][DECISION][ADR:待建 0004] **element/句柄不跨进程**：Host 边界切在"定位之后"，对外只传可序列化 descriptor。
- [2026-09-16][DECISION][ADR:待建 0005] **可逆性四级模型（L0~L3）**；撤销快捷键必须由 Adapter 显式声明；不可逆动作后置。
- [2026-09-16][DECISION][ADR:待建 0006] **无人值守暂不支持但三处预留**（类型/契约/能力 + UI 占位），未来仅白名单应用。
- [2026-09-16][DECISION][ADR:待建 0007] **出域策略用户可选三档**（`local_only`/`redacted`/`full`）+ 逐应用与逐内容类型覆盖；默认 `redacted`；降级不静默。
- [2026-09-16][DECISION][ADR:待建 0008] **股票类软件只读 + 解读 + 图形展示**；`TradingGate` 恒拒绝并预留，未来只经厂商官方接口开放。
- [2026-09-16][DECISION][ADR:待建 0009] 平台基线 **Windows 11 24H2+**；Win10 仅对跨版本一致目标提供 C 级尽力支持。
- [2026-09-16][DECISION][ADR:待建 0010] 版本支持：**Office 2019+**（2016 技术可用不承诺）；**Photoshop 最低 2021(v22)**（2020 无 UXP，列尽力而为）。
- [2026-09-16][DECISION][ADR:待建 0011] 试点顺序 **Notepad → Paint → Edge/Chrome**（阶段 1）→ Excel（2）→ Photoshop（3）；理由：零许可零登录依赖、三种通道覆盖、安全底座提前。
- [2026-09-16][DECISION][ADR:待建 0012] 存储四层：**内存热缓存 / SQLite(WAL) / 内容寻址 blob(zstd+去重) / 冷归档**；只有 Core 写库。
- [2026-09-16][DECISION][ADR:待建 0013] 分发：**当前内部使用，但按开源规范建设**（建议 `MIT OR Apache-2.0`），`adapters/` 与 `adapters-private/` 从第一天分开。
- [2026-09-16][DECISION][ADR:待建 0014] 执行模式：**AI agent 实现 + 人类裁决**；防漂移靠 SSOT 分层、任务卡 write scope、约束回执、14 项 CI 门禁、验收分离。
- [2026-09-16][DECISION][ADR:待建 0015] 命名要求"一眼可懂"+ **受控词汇表**；注释密度偏高，公共 API 100% 文档注释，坑用 `PITFALL(app=…)` 结构化标签。
- [2026-09-16][DECISION][ADR:待建 0016] **全仓库统一 LF**：`.gitattributes` 设 `* text=auto eol=lf` + 显式二进制标记，`rustfmt.toml` 设 `newline_style = "Unix"`。理由见 §4 的对应 REJECTED 条目。
- [2026-09-16][DECISION][ADR:待建 0017] **未实现项必须显式登记 + 显式失败**：xtask 未实现的子命令以退出码 3 失败并打印归属卡号；`hygiene` 每次运行都声明"11 项只实现 3 项"；CI 有 `deferred-inventory` job 专门验证"未实现子命令仍然失败"。理由：一条"因为没写所以返回 0"的门禁比没有这条门禁更危险（制造虚假安全感）。
- [2026-09-16][DECISION][ADR:待建 0018] 夜间自动化用 **heartbeat**（每日 23:30 与 02:30 唤醒当前 thread）：每夜 ≤3 轮、每次唤醒 ≤2 轮、`.nightly.lock` 互斥、只在 `nightly/<date>` 分支提交、不合并 main、不操作真实应用、仅失败时通知、晨间报告落 `docs/nightly/<date>-report.md`。详见 `docs/overnight-automation-charter.md` §11。
- [2026-09-16][DECISION][ADR:待建 0019] **`#[allow]` 的唯一合法位置**是 `#[cfg(test)] mod tests` 上的 `clippy::unwrap_used` / `expect_used` / `panic`（gov §5.2 授权：测试失败就该炸）。产品代码里加 allow = 放宽护栏 = 漂移触发器，夜间自动化一律禁止。需写进 `docs/spec/testing.md`。
- [2026-09-16][DECISION][ADR:待建 0020] TASK-001 先落 **MIT 单许可**（而非 gov 建议的 `MIT OR Apache-2.0`）：内部阶段不需要双许可复杂度，且该决定**可逆**（追加 Apache-2.0 是加法）。M5 仍待人类在阶段 0 结束前正式确认。
- [2026-09-16][DECISION][ADR:待建 0018 补充] 夜间工作的**选取顺序是三级回退**：① `tasks/` 下 Ready 任务卡 → ② 章程 §13「当前夜间工作单」（人类白天维护，夜间只能执行不能改写）→ ③ 白名单 P2~P8。理由：阶段 0 的 10 张卡**没有一张是夜间安全的**（Spike 全都要真机 GUI 或新增依赖，而黑名单两者都禁止），若坚持"必须有 Ready 卡"，夜间自动化会永久空转。首批工作单 W1（rustscan 函数扫描器）/ W2（hygiene 函数级 3 条规则）/ W3（testing spec 草案）/ W4（ADR 0016~0020 草稿）已写入章程 §13。

---

---

## 2026-09-18 追加（ADR-0021 ~ ADR-0025，均 Accepted）

- [2026-09-18][DECISION][src:ADR-0021] **长期记忆分层**：`MEMORY.md` 降级为 L0 索引（≤150 行），全部具体条目移入 `docs/memory/{facts,pitfalls,rejected,decisions,open}.md`；新增 L2 应用档案 `docs/memory/apps/<app>.md`（8 个固定小节）；L3 `archive/` **按体积（>400 行）而非按时间**触发。读取路由表见 `docs/memory/README.md`。（人类指示 #11）
- [2026-09-18][DECISION][src:ADR-0022] **Windows 目标身份与 UIA selector 稳定性**：禁用启动 PID 定位、禁用 `MainWindowHandle`；启动走 **AUMID + `IApplicationActivationManager::ActivateApplication`**，属主 PID 只从 `GetWindowThreadProcessId` 取；selector = **有序候选链 + `app_version_range` + 状态指纹**；本地化禁令扩到 5 项；`RuntimeId` 仅会话内有效；DPI 用**物理像素 + Per-Monitor V2**；会话恢复 / TeachingTip / 标签拖撕 需显式处理。（人类指示 #1 #5）
- [2026-09-18][DECISION][src:ADR-0023] **文本 EOL 归一化契约**：规范形 = **LF**；归一化顺序**铁律** `replace("\r\n","\n").replace("\r","\n")`（不可颠倒）；出口按**每应用习惯表**（`text_conventions`）；postcondition 必须用规范形比较，且原始长度差必须能被 EOL 计数**完全解释**；Adapter 绑定期必须自检一次。→ 记事本的实例见 `apps/notepad.md` §4。（人类指示 #2）
- [2026-09-18][DECISION][src:ADR-0024 D1 + **D1a 实证修正**] **Rust 侧 UIA 一律用 `windows` crate 的 COM 绑定**，否决 `uiautomation` crate。**D1a 关键修正：feature 名是 `Win32_UI_Accessibility`，不是 `Win32_UI_UIAutomation`（后者不存在）**，且必须同时开 `Win32_System_Ole`（`VARIANT` 被双重 gate）。实证载体 `spikes/spike-a-notepad/src/bin/uia_dep_proof.rs`，E1~E6 全 PASS。（人类指示 #6）
- [2026-09-18][DECISION][src:ADR-0024 D2] **PL-019 关闭**：`spikes/` 单独一道 **`spike-deny`** 硬门禁（gov §5.1 **#8b**），枚举 `spikes/*/Cargo.toml` 逐个跑 `cargo deny check licenses sources`；**只查这两项**（免联网）；无 manifest 时必须**显式打印「无」再 exit 0**（铁律 1）。canary 在 `gate-selftest.yml`，ADR-0019 登记表已补 #8b 行。fmt/clippy/test 对 spikes 的豁免是**有意的**。（人类指示 #7）
- [2026-09-18][DECISION][src:ADR-0024 D3] **控件普查工具 = `inspect.exe` + 自写 UIA 树导出**，否决补装 Accessibility Insights（输出不可 diff / 不可计时 / 不可重复）。官方 `winapp ui inspect` 列为候选，试用归 TASK-003。（人类指示 #8）
- [2026-09-18][DECISION][src:ADR-0024 D4] **仓库内 `.ps1` 一律纯 ASCII**：PS 5.1 按 GBK 解码无 BOM 脚本会导致行号错乱 + `` `r `` 被吞。中文说明一律放 `.md`。（`pwsh` 7 保留为逃生口，已否决作为默认。）
- [2026-09-18][DECISION][src:ADR-0018 状态变更] **夜间自动化的投递机制 = Windows 任务计划程序 + `codex exec`**，**放弃** Codex automation（heartbeat / cron 两条路都已被探针否决：投递机制产生畸形 `function_call_output`，缺 `call_id`）。章程 §11 据此重写，验收测试见 `docs/nightly/scheduler-acceptance-test.md`。（人类指示 #10 + 2026-09-17 探针结论）
- [2026-09-18][DECISION][src:ADR-0025] **仓库卫生规则总数 = 13**（gov §5.4 表格行数即唯一事实源）：原 11 项 + 「禁 CRLF」（**Error**）+ 「必须以单个 `\n` 结尾」（**先 Warning，清扫完 15 个既有文件后升 Error**）。PL-001 / PL-011 / PL-020 **三条一并关闭**；「hygiene 12 项」= 笔误，「CI 14 项门禁」= 过时表述。**CI 口径同时定案**：gov §5.1 = **17 行清单** ↔ **16 个 CI 步骤（7 硬 + 9 软）**；主编号**永不重排**，新增门禁用子编号（`#8b`）。⚠️ 本文件里 2026-09-16 的两条旧 DECISION（「14 项 CI 门禁」与「11 项只实现 3 项」）**按原样保留**，以本条为准。（人类指示 #12）
- [2026-09-18][DECISION][src:人类指示 #9 + rollout 取证] **任务卡会话由人类手工新建，不由 agent 调 `create_thread` 派生**（至少在上游 openai/codex#36315 关闭前）。已落成 `docs/subagent-orchestration.md` **§10.1**（v1.0 → **v1.1**）与 §10 表新行。**勿混淆**：`spawn_agent`（subagent）**仍可用且仍是主路径**，受限的只是「在 Codex 应用里新建人类可见的独立任务」这一条路径。

## 2026-09-18 追加（ADR-0026 D2：编号 0019 → 0027）

- [2026-09-18][DECISION][ADR:待建 0027][supersedes:2026-09-16 的 [ADR:待建 0019] 条目] **`#[allow]` 的唯一合法位置**是 `#[cfg(test)] mod tests` 上的 `clippy::unwrap_used` / `expect_used` / `panic`（gov §5.2 授权：测试失败就该炸）。产品代码里加 allow = 放宽护栏 = 漂移触发器，夜间自动化一律禁止。需写进 `docs/spec/testing.md`。**改号理由**：0019 号已被 `docs/adr/0019-hard-gate-negative-verification.md`（硬门禁负向验证）占用，两条完全不同的决策静默共号；ADR-0026 D2 把这条**尚未建文件的待建号**改为 0027（改预留号代价≈0，改已建文件号要同步十余处引用）。原 2026-09-16 条目按「只追加不改写」的规矩**保留原样**，以本条为准；0019 号在 `docs/adr/README.md` §3 登记为**已退役**（专指硬门禁负向验证，永不再分配给本条决策）。今后同类事故由 `cargo run -p xtask -- adr-index` 的 `adr/number-collision` 与 `adr/retired-number-reallocated` 两条规则机器拦截（ADR-0030 D3）。

## 2026-09-18 追加（ADR-0028 / ADR-0029 / ADR-0030，均 Accepted）

- [2026-09-18][DECISION][src:ADR-0028] **文件改写互斥锁 = `xtask guard`**（协作式、按**仓库相对路径**为粒度、锁文件放 `target/locks/`，不入库）。要点：① 原子原语用 `OpenOptions::create_new(true)`（POSIX `O_CREAT|O_EXCL` / Windows `CREATE_NEW`，两平台语义一致，不需要第三方锁库）；② 锁记录是**行式 `key=value`**（不是 JSON —— xtask 零第三方依赖，手写 JSON 解析器的转义坑比行式格式多），且**必须带人类可读字段**（`owner` / `pid` / `task` / `intent` / ISO 时间），因为超时放弃时等待方要能说出「谁、什么时候、为了什么」拿着锁；③ 默认 `--timeout 30` 秒、退避轮询 100 ms，超时即**放弃**并四件事通报 —— 退出码 **5**、机器可读 `-- guard-result: ABANDONED …` 行、`target/locks/abandonments.log` 追加、**在 `LEDGER.md` 追加一行**（前三件工具做，第四件是 `AGENTS.md` 的协议义务；缺第四件就只是「日志」不是「通报」）；④ 陈旧锁是**纯时间判据**（`--stale-after` 默认 900 s，接管必须打印被接管者的完整记录），**刻意不做 PID 存活探测**（要第三方依赖，且 PID 复用会误判成「还活着」→ 永久死锁）；⑤ 多文件**先按路径排序再逐个获取**，任一失败即**回滚全部已获取的锁**（死锁避免）；⑥ 时钟回拨时判「等待」而非「陈旧」并标注 clock anomaly。`xtask` 的「只读」不变量按 D8 **受限放宽**：只读**仓库内容**，唯一例外是 `target/locks/`。**已知弱点**：协作式锁无法技术强制 → 靠 `AGENTS.md` 义务 + review agent + `memory-counts`/`adr-index` 事后发现「条目数变少」三层兜住。（人类指示 #1 的追加硬性要求）
- [2026-09-18][DECISION][src:ADR-0029 D1/D2/D3/D4] **夜间自动化的目标机制改回 Codex 原生 scheduled tasks**，首选形态 = **standalone（cron 类）**（每次 run 开全新 chat，天然避免「毒项沉入长驻会话」与上下文累积漂移）；**heartbeat 永久不作为夜间主方案**（只在 GATE-0 里作为最小可验证单位用一次）。ADR-0018（Windows 任务计划程序 + `codex exec`）状态改为 `Accepted → Superseded by ADR-0029`，但**保留为回退方案**（它是本机唯一被证据支持可运行的路径；`docs/nightly/scheduler-acceptance-test.md` 不删除、只加横幅，章程 §11.8 的 10 条 `codex exec` 实测全部保留并加归属声明）。**一主一备，同一时刻只允许一种 Active**（否决双轨并行：「两个都是主方案」= 没有主方案）。**本轮范围 = 只调研落档，不做端到端调试**：交付操作手册 `docs/nightly/codex-automations-operations.md`（建/改/删/立即运行/暂停/停止/恢复逐条写法，每条结论带 `[官方]`/`[实测]`/`[未验证]` 标签）+ 其 §8 验收清单 + 章程 §11 重写为 **v1.4**。**启用前置门禁 GATE-0**：必须在标题以 `nightly-probe-` 开头的**新建废弃 thread** 上实测全链路成功，**绝不在主线工作 thread 上实验**（毒项会永久损坏它，损失不可逆），且**不得**用 `automation_update` 的 `mode = "view"` 判断存在性（它对不存在的 id 也渲染空卡 → 存在性只认磁盘 `automation.toml`）。**本轮没有创建、修改或删除任何真实 automation**。（人类指示 #2）
  - [supersedes:2026-09-24] → **ADR-0029 的「生效前提」已满足**：D3 的启用前置门禁 **GATE-0 于 2026-09-24 实测通过**（cron + heartbeat 两种形态；未触碰主线 thread；探针已清理）。关键新事实：**automation 的投递形态已变为正常 user message** → ADR-0018 的 E1 根因（`call_id: None` 的合成 `function_call_output`）**消失**、毒项失效模式未复现。→ ADR-0029 从「方向已定、未启用」转为「**已启用（尚未排期）**」；章程 §11 状态字段回填为 **v1.5**；证据 = `docs/nightly/codex-automations-operations.md` §2 / §8.2（18 行新基线）与 `docs/memory/facts.md` 2026-09-24 条目。**D1~D6 一字未改**。人类 2026-09-24 指示：**何时排期另行说明**。
- [2026-09-18][DECISION][src:ADR-0029 D5] **「产品层 / 工程元层」的边界正式落档到 `README.md`**。判定标准一句话：**「删掉它，产品的行为会变吗？」不会 → 工程元层**。产品层 = `crates/`、`protocol/`、`adapters/`、`adapters-private/`、`apps/`、`fixtures/`、`eval/`（会被构建进发布物，受 `docs/spec/*` + `AGENTS.md` 约束）；工程元层 = `AGENTS.md`、gov、`subagent-orchestration.md`、夜间章程与 `docs/nightly/*`、`MEMORY.md` + `docs/memory/*`、`LEDGER.md`、`docs/PARKING_LOT.md`、`docs/adr/*`、`xtask/`、`.github/workflows/*`（不进产品构建，只受 `AGENTS.md` 约束）。**推论**：工程元层的 ADR（夜间机制、护栏口径、编号治理…）**不构成产品决策**，也不改变任何 spec；审阅它们不需要产品上下文。（回答人类 Q1「夜间自动化、memory 分层是项目之外的辅助设计环节吧？」= **是**；此前这条边界只存在于口头，已造成三个真实症状，见 ADR-0029 诉求 B）
- [2026-09-18][DECISION][src:ADR-0030] **「记忆规模计数」与「ADR 编号登记表」由手工维护改为机器校验**：`xtask memory-counts`（**8** 条规则）+ `xtask adr-index`（**11** 条规则），CI 新增硬门禁 **#12b** `doc-consistency`（gov §5.1 用**子编号**，沿用 `#8b` 先例；gov §10 口径改为「18 行清单 ↔ 17 步骤（8 硬 + 9 软）」）。动机是**同一根因已造成两次真实事故**（第二次就发生在刚修完第一次之后）：同一个派生事实手写多处就必然漂移，靠人工核对等于把护栏建在注意力上。**D2 是重点：消除重复书写比校验重复书写更重要** —— 删掉 `MEMORY.md` 正文里「L1 现合计 207 条」这个派生合计（规则 `memory/derived-total-in-prose` 禁止「现合计」字样复发），迁移核对块的 **155 / 200 / 7** 三个数字**保留但显式标注为历史快照**（它们是历史事实，不随后续追加变化）。**D3 引入退役清单**（`docs/adr/README.md` §3 的 `已退役编号：` 行）：`decisions.md` 只追加，0019 的原始待建条目会永远留着，不排除退役号就会永久红灯。**表结构解析不到必须报错而不是静默当作一致**（`memory/scale-table-unparsable`、`adr/registry-section-missing`，铁律 1）。**D4 刻意不实现**裸引用检查 → 拆出 **PL-032**。（人类指示 #4「修复，避免今后再发生」）
- [2026-09-18][DECISION][src:ADR-0026 人类确认] **ADR-0026 由 `Proposed` 转为 `Accepted`**，D2 / D4 随之执行：① `docs/memory/decisions.md` 追加 `[ADR:待建 0027]` 条目（`#[allow]` 的唯一合法位置 = `#[cfg(test)] mod tests`），原 `[ADR:待建 0019]` 条目按「只追加不改写」保留原样；② 章程 §13 W4 的 write scope 改为 **0016 / 0017 / 0020 / 0027** 四个号（逐个列出，**禁止写编号范围形式**）、「禁止」项改为「新建 **0028 及以后**的编号」+「不得复用已退役编号 0019」、验收改为 **4 个文件** 并新增 `xtask adr-index` 须 0 Error、write scope 额外含 `docs/adr/README.md`（仅回填 —— ADR-0030 之后「新建后必回填」是机器强制的）；③ `docs/adr/README.md` §3 登记 **已退役编号：0019**，**下一个可用编号 = 0031**；④ `docs/memory/open.md` **N8 关闭**。
- [2026-09-18][DECISION][src:本轮实施，PL-033 记录口径矛盾] **单文件行数超限的处置方式 = 用 `#[path]` 把私有单测外置，而不是提高阈值、也不是放宽 lint**。四个模块（`adr_index` / `adr_registry` / `guard` / `guard_runner`）的 `#[cfg(test)] mod tests` 外置到同名 `*_tests.rs`。外置**不改变可见性语义**（仍是父模块的私有子模块，`use super::*` 照旧能访问私有项），因此白盒测试能力完全不受影响。**为什么不改阈值**：gov 里存在两套互相矛盾的口径（§5.4「>600 警告 / >900 失败」vs 另一处「≤400 软 / 600 硬」，`AGENTS.md §5.3` 抄的是后者），改任一边都是「放宽护栏」= 漂移触发器；拆文件能让**两种口径同时满足**，把矛盾消解在事实上而不需要裁决。矛盾本身记为 **PL-033**（需 ADR 裁决）。

## 2026-09-18 追加（ADR-0031，Accepted）

- [2026-09-18][DECISION][src:ADR-0031] **任务卡改为「一卡一文件」**：卡片正文与执行记录同在 `tasks/TASK-NNN-<slug>.md`，文件内用一条 HTML 注释**分界线**把「正文区（Orchestrator 所有，Implementer **只读**）」与「执行记录区（Implementer 所有，固定 9 节，骨架见 gov §3.4）」分开；`plans/<阶段>.md` 退回**阶段索引** —— 只留阶段级 In/Out scope、阶段 DoD、卡号索引与批次/并行建议，**不放卡片正文**。七条子决策里最需要记住的五点：① **D2 状态只有一个落点**（卡片文件的 `- 状态：` 行），`plans` 的索引表**刻意不设「状态」列** —— 与 ADR-0030 同源，同一事实手写两处必然漂移，而状态是每次会话都要改的高频值；② **D3 分界线用 HTML 注释而不是三个连字符** —— 后者在 Markdown 里会把上一行变成 setext 标题，本项目已为此设了扫描判据；③ **D5 write scope 默认项**：`tasks/TASK-NNN-*.md`（**仅本卡号那一个文件**）的记录区默认在每张卡的 scope 内、正文区不在，于是并行 agent 天然不重叠（一人一卡一文件）；④ **D6 四条机器判据已写死**（正文区 diff 非空 → Error；状态非 `Ready` 的卡必须有文件；记录区缺 9 节 → Warning，`Ready` 豁免；`plans/*.md` 出现卡片正文形态的二级 TASK 标题 → Error 防形态回退），**实现归 PL-002 的 `card-check`，本轮不写代码**；⑤ **D7 `<slug>` 与分支名 `task/TASK-0NN-<slug>` 用同一个 slug**，阶段末归档到 `docs/history/tasks-stage-N/`（按体积/阶段归档，不按时间删）。**已诚实记录的退步**：正文与记录同文件 = 执行者技术上能改自己的考核标准，靠「分界线注释 + D6 判据 ① + review agent 检查项」三层兜；但真正拦住粉饰的是**验收命令的机器输出**，不是文件隔离（这一点在「正文留 `plans`」的方案下也一样）。**已执行的迁移**：stage-0 的 10 张卡正文从 `plans/stage-0-spikes.md`（385 → 83 行）逐字节搬到 10 个卡片文件，**零丢失核对通过**（原 253 行非空正文与新文件正文区逐行同序一致，两套独立实现各核对一次）。**采纳理由的关键**：这不是新发明，而是把三处**已经存在但从未写明**的假定落成规矩（gov §3.2 模板本身是文件级 H1 形态、`AGENTS.md` §1 已按 `tasks/` 独立文件路由、§8 那句「不可改 In/Out scope」只在一卡一文件下才逐字自洽）；且 stage-1 的 48 张卡正文**还没写**，现在是唯一一次零迁移成本的定型时机。（人类裁决 DRIFT-001-3：「先做 DRIFT-001-3，按你说的一卡一文件做，把 0031 号 ADR 写出来」）

## 2026-09-18 追加（ADR-0032，Accepted）

- [2026-09-18][DECISION][src:ADR-0032 D1] **文档护栏规则的豁免清单 = 唯一机器可读 SSOT**：物理文件 `docs/adr/0032-doc-rule-exemption-registry.md`（与本 ADR 配套），每条豁免 5 列（ID / 规则 / 位置 / 理由 / 移除触发）。机器规则的 xtask 实现**仅读这张表**，不在源码里 hardcode。本 ADR 只规定机制，**不实现机器规则的豁免读入逻辑**；读入逻辑归 PL-002 / PL-015。
- [2026-09-18][DECISION][src:ADR-0032 D2/D4] **豁免清单的添加 / 移除流程**：① 添加 = 追加一行 + 在 `decisions.md` 留一条 `[DECISION][src:ADR-0032] 豁免 E-NNN`（与 ADR-0028 加锁记录的规矩一致）；② 移除 = 行尾加 `[supersedes:YYYY-MM-DD]`、**不删原行**（与 `decisions.md` 与 `open.md` 的 `[supersedes]` 规矩一致）；豁免本身是派生事实的二次派生（机器规则重复才能跳过），所以也需要被机器检查。
- [2026-09-18][DECISION][src:ADR-0032 D5] **“永不”豁免的处置**：豁免表里“移除触发”写「**永不**」的条目 = 该文件是“只追加”类（LEDGER、PARKING_LOT、长期记忆类 ADR 正文）= 这些违规会**永远**留在仓库里。这不是 bug 是事实（只追加文件的语义就是不能改）；XTASK 该在打印豁免时把“永不”**显式标红 / 标 [PERMANENT]** 供人类季度审视“这些豁免还合理吗”。

## 2026-09-18 追加（ADR-0033，Accepted）

- [2026-09-18][DECISION][src:ADR-0033 D1] **单文件行数口径不改、两套阈值各管一摊**：**写作规范 400/600**仍在 gov §6.2 (Rust) 「模块规模」行作为提醒性上限；**CI 门禆 600/900** 仍由 `xtask/src/hygiene.rs` `FILE_LINES_WARN` / `FILE_LINES_ERROR` 实装 = gov §5.4 「file-too-long」。两套不冲突，是常见的「建议 vs 强制」双层护栏：作者先按 400/600 拆，工具按 600/900 拦超标。
- [2026-09-18][DECISION][src:ADR-0033 D2/D3/D4] **口径不动、只加标注**：§5.4 表行末尾加「(CI 门禆；作者上限见 §6.2)」、§6.2 (Rust) 「模块规模」行末尾加「(写作规范，不是 CI 门禆)」、`AGENTS.md §5.3` 同步加标注。阈值数字本身**一个都未动**；改的是**阈值的角色说明**。
- [2026-09-18][DECISION][src:ADR-0033 D1 隐含推辑] **§6.2 (Rust) 不拆到新节、原位置保留、只加同行说明**：§6.2 是**Rust 语言专项规范**的一部分（诺多语言不共享「写作规范」这个概念）；独立成节会造成「谁才是写作规范」的难以回答问题。**少改动 = 少拖雲**（本就是 PL-017 裁决重复提醒的同一件事）。

## 2026-09-18 追加（ADR-0033，Accepted）

- [2026-09-18][DECISION][src:ADR-0033 D1] **单文件行数口径不改、两套阈值各管一摊**：**写作规范 400/600**仍在 gov §6.2 (Rust) 「模块规模」行作为提醒性上限；**CI 门禆 600/900** 仍由 `xtask/src/hygiene.rs` `FILE_LINES_WARN` / `FILE_LINES_ERROR` 实装 = gov §5.4 「file-too-long」。两套不冲突，是常见的「建议 vs 强制」双层护栏：作者先按 400/600 拆，工具按 600/900 拦超标。
- [2026-09-18][DECISION][src:ADR-0033 D2/D3/D4] **口径不动、只加标注**：§5.4 表行末尾加「(CI 门禆；作者上限见 §6.2)」、§6.2 (Rust) 「模块规模」行末尾加「(写作规范，不是 CI 门禆)」、`AGENTS.md §5.3` 同步加标注。阈值数字本身**一个都未动**；改的是**阈值的角色说明**。
- [2026-09-18][DECISION][src:ADR-0033 D3 隐含推輛] **§6.2 (Rust) 不拆到新节、原位置保留、只加同行说明**：§6.2 是**Rust 语言专项规范**的一部分（诺多语言不共享「写作规范」这个概念）；独立成节会造成「谁才是写作规范」的难以回答问题。**少改动 = 少拖雲**（本就是 PL-017 裁决重复提醒的同一件事）。

## 2026-09-18 追加（M5：MIT OR Apache-2.0 落地）

- [2026-09-18][DECISION][src:M5 裁决实施] **仓库许可证为 MIT OR Apache-2.0 双许可证**：**`LICENSE`** 重写为双许可证（MIT 全文 + Apache-2.0 全文，顶部明确“事人可任选一」、顶部 1 行干净指向合规源）；**`NOTICE`** 新增（10 行，Apache-2.0 §4(d) 硬要求“Derivative Works 必须在 NOTICE 里带起归属”）。选型论据：Rust 生态中 tokio / serde / hyper 都走这个双许可证，**“推荐不强制、但留出专利授权选项”**是经典 dual 模式。**不改 `deny.toml`**：其 `licenses.allow` 表列表中已包含了 `"MIT"` + `"Apache-2.0"`（ADR-0025 D1 机械化的“许可证名单”顶多余走上路子，而不是“项目用哪个就列哪个”）。上线后、仅需要在第一个引入的第三方依赖里选择 `MIT` 或 `Apache-2.0` 作为其许可证名即可。
- [2026-09-18][DECISION][src:M5 隐含推輛] **`NOTICE` 文件是 Apache-2.0 §4(d) 的硬要求“必须带”项—— 不是选项**：未来任何派生工作只要分发 `LICENSE` 中的任伀部分子集，必须同时携带 `NOTICE` 文件。这是 Apache-2.0 的硬约束——**不是 MIT 要求的、也不是选择性的**，是选了 Apache-2.0 那一叶就能报走的。


## 2026-09-20 追加（更正：line 75-79 + 81-85 重复 ADR-0033 DECISION）

- [2026-09-20][DECISION][src:TASK-069 audit cleanup] **decisions.md line 75-79 与 line 81-85 内容逐字重复**（两个 `## 2026-09-18 追加（ADR-0033，Accepted）` 段 + 重复 3 条 DECISION 条目）。**根因**：2026-09-18 batch 追加时复制粘贴失误。**处置**：按 MEMORY.md "只追加不改写" 规则，**新增此更正行**而非删原行；原 line 75-79 + line 81-85 全部保留（事实记录 = 当时确实写了两遍）。**xtask card-check 不报**（双 DECISION block 不在 card-check 判据 ①②③④ 范围内；判据 ⑤「编号唯一性」= ADR 编号唯一性，与 DECISION block 重复不同 = 不报）。**本卡实质修改**：0（仅追加更正行）。
- [2026-09-24][DECISION][src:ADR-0038] **存储迁移注册表**：`crates/storage` 不再拥有「全部表的迁移清单」，改为**只提供机制**（`Migration` / `MigrationSet` / `MigrationSetError` + `Database::open(paths, clock, &MigrationSet)`）；每个**拥有表**的 crate 用 `include_str!` 内嵌自己的迁移 SQL 并公开 `pub const MIGRATIONS: &[Migration]`（`crates/storage/migrations/0001_init.sql` → `assistant_storage::MIGRATIONS`；`crates/audit/migrations/0002_audit_logs.sql` → `assistant_audit::MIGRATIONS`）；应用侧在**唯一装配点**合并后开库（本轮 = `crates/audit/tests/common/mod.rs`，正式落点 = Host 装配 TASK-019~028）。**加一张表 = 只改自己那个 crate**（TASK-013 的 DRIFT-013-1 根因 **PL-046** 据此闭环）。**D5 = 删 `pub const SCHEMA_VERSION`**（注册表下它必然说谎），替代 = `MigrationSet::expected_version()`；这是**删公共 API**（漂移 ⑫），由本 ADR 授权。**D4** = 版本号分配以 `docs/storage-design.md` §3.4 登记表为 SSOT，装配时 `register()` 拦重号、`validate()` 拦缺号；「xtask 扫描迁移文件名」这条机器化护栏**本轮不做**（要动 gov §5.4 规则计数 + ADR-0025/0030 口径，属 TASK-015 地盘）→ 记 **PL-047**。落地卡 = `tasks/TASK-202-storage-migration-registry.md`。

## 2026-09-24 追加（ADR-0039 / ADR-0040，Accepted）

- [2026-09-24][DECISION][src:ADR-0039] **任务结束时的状态同步契约**：**每张卡 Done 时，必须在同一 PR 内同步 `PLAN.md` 的「当前状态」块 4 行 + `README.md` 的三处（状态行 / `## 当前阶段` / `## 最近进展`）**，**无阶段变化也必须改日期并追加「最近进展」**（沉默跳过 = 违反铁律 1）。**D4** = `PLAN.md` 仍是 Orchestrator 所有，但 Implementer **被授权**在卡 Done 时代写「当前状态」块（其余段落仍只读）；**D5** = `README.md` 的可写面从「仅状态行」扩到三处。**D3** = 可机器校验的部分（① `PLAN.md` 更新日期不得早于 `LEDGER.md` 末行日期；② `README.md` 必须有 `> 状态：` 行且含当前阶段名）归 **TASK-015** 的 `check-ledger`，先 Warning。**明确不做自动写回**（ADR-0030 选项 1 已否决：掩盖作者意图）。**根因** = DRIFT-202-2：`PLAN.md` 长期停在 TASK-012 开工前，因为 §11.1 的表里**没有它**、且它被标为 Orchestrator-only → **无人可写的文件必然腐化**。
- [2026-09-24][DECISION][src:ADR-0040] **`audit_logs` 列语义去重 + 显式链序**：列集合由 `(id, prev_hash, …, hash)` 改为 `(sequence, id, prev_hash, ts, actor, task_id, step_id, event_type, detail_json)`。**D2** = `sequence INTEGER PRIMARY KEY AUTOINCREMENT` 是显式链序（单调 + 永不复用已用号），链尾查询与读取顺序都按它 → **PL-043 闭环**（`VACUUM` 再也不能影响链序）；**D3** = `id TEXT NOT NULL UNIQUE` = 本条 `self_hash`，删掉与它完全同义的 `hash` 列 → **PL-045 闭环**；**D4** = 迁移 `0003_audit_logs_semantics` **重建表**（create new → `INSERT ... SELECT ORDER BY rowid` → `DROP` → `RENAME` → 重建索引与两个 append-only 触发器），**`0002` 一字不改**（checksum 记账）；**D6** = 本 ADR 授权更新**架构 v2 §15.1 line 2594** 的 `audit_logs(...)` 列清单（改 DB schema 属漂移 ③ + 改架构已决事项 ④，本 ADR 即授权）。**选项 4（UUIDv7 代理键）被否决**：引 `uuid` 依赖（漂移 ①）且时间有序 ≠ 链有序。落地卡 = `tasks/TASK-203-audit-log-column-semantics.md`。

## 2026-09-24 追加（ADR-0041，Accepted）

- [2026-09-24][DECISION][src:ADR-0041] **计划文件的「可写面」= 只允许改「完成状态」与「当前进度」**：人类 2026-09-24 chat 澄清「禁止改 plan.md」的确切含义 —— **禁止**改原有 plan 的**排期**与**各点要做的内容**；**必须**实时更新「是否完成」的状态（做完的在条目前打勾，按该文件既有定义，未必是真的 `✅`），且**打勾不得改动该条目的正文**；若有「当前状态 / 当前进度」块，该块内容也必须跟着进度**实时更新**。**D1** = 允许写：完成标记 / 「当前进度」块 / 新增任务行；**D2** = 禁止写：排期与周期、批次顺序、条目正文（名称、write scope、验收要点、依赖、预估）、已在跑的排期时刻；**D3** = 标记只加在**行首**，要改正文走 DRIFT + 人类裁决；**D4** = 状态更新与产生该状态的提交**同批**（延续 ADR-0039 D1/D2 的「同一 PR 内」）；**D5** = 本 ADR 授权修订 `AGENTS.md` §8 write scope 表 + §11 + `docs/overnight-automation-charter.md` §3 第 3 条。**根因** = 章程 §3 黑名单禁止夜间 agent 改 `PLAN.md` / `plans/*`，与 ADR-0039 D1/D2 冲突 → 夜间 agent 做完卡到「同步进度」必撞黑名单 → **「按计划自动逐卡推进」在机制上无法完成**（本次调查实测）。**选项 1（维持全只读）与选项 2（全可写）均否决**：前者把正常工作挡死，后者等于让执行者改考核标准。

## 2026-09-24 追加（ADR-0042，Accepted）

- [2026-09-24][DECISION][src:ADR-0042] **能力命名三分**：**`CapabilityCatalog`** = 稳定能力标识目录（`protocol/capability-matrix/capability-1.0.json`，schema `title` 改名）；**`CapabilityMatrix`** = **运行时探测结果**（架构 v2 §13.1.2，Rust `assistant_platform_api::CapabilityMatrix`，**保留原义、现存引用一处不改**）；**`CapabilityEntry`** = 单条能力的风险/审批元数据（策略引擎输入，TASK-021）。**D4** = 目录名 `protocol/capability-matrix/` **不改**（codegen 与 `verify-schemas` 的硬编码路径）。**D5** = 授权改 schema `title` + spec 名称澄清段。**根因** = PL-064：同一个名字在 schema / spec / 代码三处指两件事，读契约的人会把「目录」当「探测结果」。**选项 1（靠上下文区分）与选项 2（改 Rust 类型名）均否决**：前者已被 PL-064 证明会造成误读，后者要动 SSOT 且「矩阵」对探测结果更贴切。落地实测：codegen 的 `render_capability()` 不读 `title`、`verify_schemas` 不校验 `title` → 零代码影响。

## 2026-09-24 追加（ADR-0043 / ADR-0044 / ADR-0045，Accepted）

- [2026-09-24][DECISION][src:ADR-0043] **元素解析必须有 scope（父窗口）**：`UiAutomationProvider` 的 `resolve_element` / `wait_for` 首参加 `&ResolvedWindow`，搜索起点 = 该窗口的 UIA 根元素（`ElementFromHandle`），**禁止**从桌面根搜元素。**根因** = PL-068：TASK-016 冻结的 trait 形状没有 scope 参数 → TASK-017 只能对桌面根发 `FindAll(TreeScope_Descendants)`，2026-09-24 真机实测**中位数 1.53 s**（对照窗口子树内 1.2~1.5 ms，约 **1000×**），且违反 ADR-0022 E6 引用的官方要求（桌面上找顶层窗口必须 `Children`，`Descendants` 可能栈溢出）→ **DRIFT-017-7** 同批裁决。**选项 2（新增并行方法 `resolve_element_in`）与选项 4（把 scope 放进 `SelectorChain`）均否决**：前者制造两条入口、调用方会选错；后者把线程本地句柄塞进可学习可回写的候选数据。**D5** = 本 ADR 授权更新架构 v2 §13.1.1 两行签名 + §6.2 一句；ADR-0022 不改（E6 仍成立）。
- [2026-09-24][DECISION][src:ADR-0044] **歧义策略收敛为平台层唯一一种 fail-closed 语义**：`OnAmbiguous` 只保留 `ErrorAndAsk`，**删除** `HighestScore`。**根因** = PL-069：`HighestScore` 的语义是「取最高分候选」，但候选链的 `score` 属于**候选**（§6.2）而非命中元素 → 每个候选的命中分数恒等 → 它**永远**走 `Ambiguous`（声明了却只能报错）；且它根本不是架构 v2 §6.6 的 4 种策略之一。**归属层写清**：`require_unique` = 调用方把 `TargetAmbiguous` 直接判失败（Host / task-engine，TASK-019 / 022）；`first_by_order` = **本层不实现**（§6.6 要求「取第一个」**并且**在审计里标记，而平台层没有审计通道 → 先实现会变成静默猜，违反铁律 1）；`disambiguate_by` = Adapter 用更强的候选链（`RoleAndParent` 已实现）表达。**选项 1（保留并文档化为「等价报歧义」）与选项 3（4 种全搬进枚举）均否决**。
- [2026-09-24][DECISION][src:ADR-0045] **`#[cfg]` 分叉代码必须有「非宿主平台」编译门禁**：在 Windows 开发机上对**无 C 依赖**的 crate 跑 `cargo clippy --target x86_64-unknown-linux-gnu -p <crate> --all-targets -- -D warnings`（与 `aarch64-apple-darwin`），写进 `AGENTS.md` §6。**根因** = PL-070：`crates/platform/windows/src/unsupported.rs` 是 `#[cfg(not(windows))]`，**Windows 上从不编译**，而本地门禁全在 Windows → 结构上覆盖不到；CI run **35815168167**（`cf44b49`）= **6/8**（ubuntu + macos 红，根因 = 20 个无 `.await` 的 `async fn` + 1 处 `doc_markdown`），而**同一次提交 Windows 本地全绿**。**可行性实测**：`clippy` / `check` **不链接** → 不需要 C 交叉编译器；`--workspace` 会因 `zstd-sys` / `libsqlite3-sys` 的 `cc-rs` 失败（exit 101）→ 门禁**按 crate** 指定。**选项 1（只靠 CI）与选项 2（`#[cfg(test)]` 编译冒烟）均否决**：前者已真实翻车一次；后者会让两个同名 `WindowsPlatform` 同时编译（`E0428`）。

## 2026-09-25 追加（ADR-0046，Accepted）

- [2026-09-25][DECISION][src:ADR-0046] **自主自动化的形态 = 人类指令驱动的「一次性」任务**：`automation_update` 的创建**必须先有人类指令**（含探针）且必须是**一次性**（`[未验证]`：RRULE `COUNT=1` / `UNTIL` 或工具另有语义，下次建立时实测）；**不同自动化之间间隔 ≥ 2.5 小时（默认 3 小时）**以杜绝并发（本地模式多轮共用同一工作树；`.nightly.lock` 互斥锁仍是必需的第二重保护）；**任务内容按实际进度现场决定**，prompt **不得**写死卡号清单（改由 `PLAN.md` 当前状态块 + `plans/*` 进度句 + `tasks/` 状态行 + `LEDGER.md` 末 10 行推导，agent 可提建议）；人类可在**任何时间**提出（「当夜」概念仅保留用于产物命名与轮次计数）。**授权**：执行中的漂移按最优解自决（须遵守规则、裁决必须落盘）+ 授权 git 合并（CI 全绿 且 `mergeable_state = clean` 且 base = `main`）。**升级协议**：无法决定 / 无最优解 / 重大错误无法解决 → 先记录，可跳过则跳过并继续，不可跳过则停止、返回失败、告知详情（禁止伪装完成）。**背景** = PL-076 / PL-077：本 agent 2026-09-25 同一天两次建错 automation，根因是把章程 §11.1/§11.3 的既有设计当需求落地而没先确认「人类希望怎么建」。

## 2026-09-25 追加（ADR-0047，Accepted）

- [2026-09-25][DECISION][src:ADR-0047] **后置断言永久没有自由字符串字段 `assert`**：架构 v2 附录 A 的 `#/$defs/assertion` 原有 `"assert": { "type": "string" }`，支持它等于引入一门**表达式语言**（lexer / parser / evaluator / scope）= 新抽象层，且**模型无法枚举可写形式**（与 §7.4 反对 `if`-`then`-`else` 同一条理由）→ **否决**。**替代**：结构化 `field` + `op` + `value`（`state_assert`）与各 kind 专用字段（`name` / `min` / `max` / `selector` / `path` / `expect` / `key` / `within_ms` / `fingerprint_scope`），**未知字段一律解析期拒绝**（实现 = `crates/verify` / TASK-023）。**同步改动**：附录 A 删 `assert` 并补齐实现真正接受的字段 + 对象级 `description` 注记；§5.2 示例、§7.4 类型表、§11 撤销剧本示例改为结构化写法（顺带删掉附录 A 从未声明、实现也会拒绝的 `optional_if_absent`）；`docs/memory/rejected.md` 登记；**PL-086 闭环**。**根因** = PL-086 / `DRIFT-023-4`：附录 A 声明了 `assert` 而 TASK-023 不实现，读文档的人（TASK-028 的 Planner、未来的 Adapter 作者）会以为可用。

## 2026-09-26 追加（ADR-0048，Accepted）

- [2026-09-26][DECISION][src:ADR-0048] **策略决策的确认投影必须无损**：既有审计协议 `PolicyDecision` 增加两个**可选**字段 `scope_options`（五个稳定字符串：`once` / `this_step_pattern` / `this_task` / `this_app_session` / `persistent`）与 `show_diff`。**唯一确认判据** = `allow = true` 且 `scope_options` 非空；此时 `show_diff` 必须存在。`allow = false` 时两者必须缺席；`allow = true` 且两者缺席 = 无条件允许。schema 顶层版本保持 `1.0`（向后兼容），不新增 `requires_confirmation` 同义布尔。policy 的富 `Decision` 仍是求值结果，但 `to_protocol_decision()` 不再丢字段；高风险只允许 `once` 的硬约束由 TASK-027 `hitl` fail-closed 执行。**根因** = PL-082 / `DRIFT-021-1`：旧投影只有 `allow` / `rule_id` / `reason`，审批 UI 无法获得授权范围与 diff 要求。

## 2026-09-26 追加（ADR-0049，Accepted）

- [2026-09-26][DECISION][src:ADR-0049] **自动化最小间隔由 2.5 小时下调为 2 小时（默认 3 小时不变）**：ADR-0046 D3 的**数值下限**改为 **≥ 2 h（120 分钟）**，其余（「不同自动化之间」的定义、理由、锁仍是必需的第二重保护）不变。**依据 = 7 个一次性 automation 的一手运行时长**（最长 **64.1 min** = 1.87 × 新下限，且高于 n=7 的单侧 95%/95% 上容限 ≈ 92 min；中位数 47.6）。**不取 1.5 h**（90 min 略低于该容限）。**重新评估触发器**：任一新 run > 2 h 或两 run 真的重叠。**同步**：章程 §11.1 / §11.9 / §11.11 A2（v1.13）、手册 §4.1 / §4.1.c / §6（v1.10）、`docs/adr/README.md`、`docs/memory/facts.md`；**顺带**（同一 ADR 授权）新增手册 §4.1.c「prompt 固定块」，把章程 §11.2 的 `.nightly.lock` 与 §11.3 / §11.4 的轮次产物写进 prompt（缺口 = PL-087）。

## 2026-09-26 追加（ADR-0050，Accepted）

- [2026-09-26][DECISION][src:ADR-0050] **自动化规则时间中性化 + 默认间隔 2 h + 开始时刻互斥**：① automation 可在**每天任何时间**运行，规范文字不再以「夜间」为前提 ——「当夜」= **运行日**、「晨间报告」= **阶段报告**（路径 / 目录 / 锁名 / 分支名本次**不改**，属历史命名，全量改名 = PL-089）；② ADR-0046 D3 的**默认值**由 3 h 改为 **2 h**（下限 2 h 见 ADR-0049，不变）；③ **新增硬规则**：同时存在 ≥ 2 个 automation 时，其（计划）**开始时刻必须互斥** —— 严禁两个在同一时刻开始 / 同时运行（`local` 模式共用同一主 checkout）。**锁不变**：`.nightly.lock`（章程 §11.2 / G8）仍是必需的运行时判据。**链式续建仍属未授权**（ADR-0046 D1 / 选项 4）；人类的有界计数器链提案登记为 **PL-088**（待裁决）。

## 2026-09-26 追加（ADR-0051，Accepted）

- [2026-09-26][DECISION][src:ADR-0051] **去夜间化改名（路径 + 运行期标识）**：① 文件 `docs/overnight-automation-charter.md` → `docs/automation-charter.md`；② 目录 `docs/nightly/` → `docs/automations/`；③ 锁 `.nightly.lock` → `.automation.lock`（`.gitignore` 过渡期同时忽略旧名）；④ 分支 `nightly/<date>` → `automation/<date>`。**只改现行文档 + 运行期标识，不回溯改写只追加 / 只读的历史记录**（ADR 只增不改 / LEDGER 只追加 / 任务卡正文只读）。授权例外 = README 的「工程元层」行 + 「路由」两行、MEMORY.md 的路由 / 快照两行（**只改路径**）。**「全量措辞」不在本 ADR 范围**（ADR-0050 已把规范文字时间中性化并声明「夜间 / 当夜 / 晨间」为历史命名）。详见 ADR-0051。

## 2026-09-26 追加（ADR-0052，Accepted）

- [2026-09-26][DECISION][src:ADR-0052] **全量措辞去夜间化**：把**现行正文**里的夜间族措辞全量换成时间中性词 —— `夜间自动化`→`自动化`、`每夜`→`每次运行`、`当夜`→`运行日`、`晨间报告`→`阶段报告`、`整夜`→`本次运行`、`昨夜`→`上一运行日`、`一夜`→`一轮`，以及**同族词** `早晨流程`→`审阅流程`、`人类醒来`→`人类恢复在线`、`白天会话`→`人类会话`、`回到纯白天推进`→`回到纯人工推进`、`不局限于晚上`→`不局限于某一时段`。**只读 / 只追加的历史记录一律不动**（ADR 只增不改 / LEDGER 只追加 / 任务卡正文只读）。**保留词**：`关机 / 睡眠 / 午夜`（技术语义）。**授权例外**：`README.md` 指定 5 行 + `MEMORY.md` 指定 1 行（ADR-0039 D5 / ADR-0021 当次例外，**只改措辞**）。**附带结构修复**：章程 §12 孤儿行 `1.10`~`1.16` 归位（行内容逐字不变）。同步：章程 **v1.16** / 手册 **v1.13**。

## 2026-09-26 追加（ADR-0053，Accepted）

- [2026-09-26][DECISION][src:ADR-0053] **`core` = 可装配的编排组件库（不是装配层）；依赖白名单写死**：白名单 = `protocol` / `storage` / `platform/api`（**仅 trait**）/ `task-engine`（Plan·Step DAG 类型）/ `model-gateway`（`ModelProvider` trait）；黑名单 = `platform/{windows,macos,linux}` / `tool-bus` / `policy` / `audit` / `hitl` / `verify` / `undo` / `lease` / `secrets` / `ipc` / `apps/*` / UI（理由：铁律 3 放行点唯一 + 装配单点在 binary + 保持依赖 DAG 无环）；**「组装」从 TASK-028 下沉到 TASK-029**；**FTS5（`memory_fts`）归 `crates/storage`**（前置卡，`core` 只消费检索 API）；**原 TASK-028 拆为 4 张**（TASK-028 会话 + 上下文 / TASK-207 Planner / TASK-208 Memory / TASK-029 装配）；先立 ADR + `docs/spec/core-orchestration.md` 再实现（铁律 10）→ 闭环 TASK-028 的 **DRIFT-028-1 ~ 028-5**（触发器 ③⑤⑧⑨⑩）。

## 2026-09-26 追加（ADR-0054，Accepted）

- [2026-09-26][DECISION][src:ADR-0054] **自动化 run 必须先把自己这一轮的留痕落到 `main` 再自删；轮次编号只按 `main` 计数**：① **先落地，再自删** —— 自删仍是最后一步，但若本轮**产生了任何留痕**（任务卡执行记录 / `LEDGER.md` / `docs/PARKING_LOT.md` / `docs/memory/*` / 轮次产物 / 阶段报告）而**没有**可合并的 PR，则**必须先开 docs-only PR**（按 ADR-0046 A6 判据合并）再自删；唯一例外 = 本轮完全没产生留痕（判据 = `git status` 干净 **且** 本轮未写 `docs/**` / `tasks/**` / `LEDGER.md`；`-skipped.md` 本身是留痕，故不属例外）。② **轮次编号的唯一事实源 = `main`** —— §11.3 的「轮次 N」按 `main` 上 `docs/automations/<运行日日期>-round-*.md` 的文件数 + 1 计算（`git ls-tree` 取数），**不得**数工作区；写 `round-<N>` 前必须确认该路径在 `main` 上不存在，已占用则**顺延**，**禁止覆盖**。**动机（一手）**：2026-09-26 的 14:15 一次性自动化把 TASK-206 的 DRIFT-206-1 证据提交在**未 push 的本地分支**后自删 → `main` 上看不到该记录；同一天两轮又都写了 `round-1` → 前一轮的轮次记录被覆盖。**授权同步**：章程 §11.3 + 新增 §11.12（v1.17）、手册 §4.1.b / §4.1.c（v1.14）、`docs/adr/README.md` 登记 0054（下一个可用号 0054 → **0055**）。**未采纳**：PL-091（有界等待）仍待评审。

## 2026-09-27 追加（ADR-0055，Accepted）

- [2026-09-27][DECISION][src:ADR-0055] **ToolSchema 的 `effect` / `reversibility` 是权威必填元数据，Planner 只从可信工具目录注入**：ToolSchema 新增 `effect = read|write` 与 `reversibility = l0_undo_stack|l1_snapshot|l2_compensation|l3_irreversible`；`ToolDefinition::new` 必须显式声明，禁止按风险级推断；Planner 的模型输出不得携带这两个字段，出现即 `ModelInvalidOutput`；Planner 在 PlanStep 反序列化前从目录注入。工具集指纹同步包含它们。此次为公开前单一 1.0 schema 的修正，冻结后同类改动必须 version bump。关闭 TASK-207 `DRIFT-207-1`。

## 2026-09-29 追加（ADR-0056，Accepted）

- [2026-09-29][DECISION][src:ADR-0056，人类确认 Accepted] **运行执行链路由 binary 装配层的 `RuntimeExecutor` 独占编排，成功提交必须消费 verify 的不透明 `VerificationReceipt`**：固定单步顺序 = Resolve → Precheck → Policy → Approval → Lease → Anchor → Execute → Verify → Commit/Escalate；只有 `RuntimeExecutor` 能推进任务状态，Policy 仍是唯一放行点，Host 只定位/执行，UI 只提交意图与控制。`VerificationReceipt` 字段私有、无公开构造器、不可反序列化；`Verified` 之外不能产生它，因此 `Violated` / `Inconclusive` 在类型上无法进入 task-engine 成功提交。未知执行边界、取消、超时、接管与崩溃恢复均 fail-closed。

## 2026-09-30 追加（ADR-0057，Accepted）

- [2026-09-30][DECISION][src:ADR-0057，**人类确认 Accepted**] **UI↔Core 传输新增 UI 专属 wire 信封，不复用工具形状的信封**：架构 v2 §12.7 要求 Core 与 UI 必须分进程，因此 UI 只能经 IPC 与 Core 通信；但 `crates/ipc` 现有的 `RequestMessage` / `ResponseMessage` 载荷是 `tool_invoke: ToolEnvelope`（工具形状），拿它承载 UI 命令会把工具语义与 UI 语义绑在一起演进。决策 = 新增 `UiIpcRequest` / `UiIpcResponse` / `UiIpcEvent` 三个信封（载荷为 TASK-104 已有的 `UiCommandEnvelope` / `UiCommandOutcome` / `UiEvent`），传输复用 `crates/ipc` 的 NamedPipe 帧与「一次性 token + 对端进程镜像白名单」鉴权；命令带 `correlation_id` 且 Core 必须回同 id，事件为服务端单向推送。归属：Core 侧监听端在 `apps/agent-core` 的 binary 装配层，UI 侧 client 在 `apps/desktop-ui/src-tauri` 的 `CoreCommandTransport` 实现。**TASK-213 已于 2026-09-30 解锁；TASK-105 仍需 TASK-213 完成后才能开工。**

## 2026-09-30 追加（ADR-0058，Accepted）

- [2026-09-30][DECISION][src:ADR-0058，**人类确认 Accepted**] **生产装配根归 binary 层独占，阶段 1a 的 Plan 来源是确定性的「任务包 → `Plan`」`ModelProvider`**：`apps/agent-core` 此前只有 `--self-check`（`NoopProvider` + 空 `ToolRegistry`），而 `HostAssembly` 不拥有 `TaskEngine` / `RuntimeExecutor` / `UiServer` / `SnapshotEventSource`，因此 TASK-105 没有可运行对象。决策 = ① 生产根 = binary 层新增的生产模式，独占构造 `TaskEngine` + `RuntimeExecutor` + `ToolRegistry`（含 Notepad handlers）+ `UiServer` + `SnapshotEventSource`，**不进 `crates/core`**（ADR-0053 D2）；② 1a 的 Plan 来源 = 读 `adapters/com.microsoft.notepad/tasks/t1.*.json` 渲染计划 JSON 的确定性 `ModelProvider`（`model_id = "task_package"`，同一输入必得同一 `Plan`）；③ 真实 LLM（HTTP / 云 / 本地推理）不属 1a，归 1c 前并另立 ADR（与 `open.md` **M3** 一致），本 ADR 不授权任何新第三方依赖；④ Notepad Host handler 在 binary 层实现并注册进 `ToolBus`，窗口定位走 **owner PID**（ADR-0022 D1）、元素解析在目标窗口 scope 内（ADR-0043）、指纹经 `ToolEnvelope.data.fingerprint` 交给 `verify_postconditions_with_receipt`（ADR-0056 D3）；⑤ 缺 provider / 空 registry / handler 数与声明不符一律拒绝启动（fail-closed）。**TASK-214 已于 2026-09-30 解锁；TASK-105 仍需 TASK-214 完成后才能开工。**
## 2026-10-01 追加（ADR-0061，Accepted）

- [2026-10-01][DECISION][src:ADR-0061 Accepted，人类确认] **运行时任务包数据流 = binary 层整值上下文 + 提交后发布 step outputs + 闭集 pure operation + `(kind, operation)` 分派 + 封闭谓词条件 + 可恢复审批**：`$name` 只能是整字符串引用，禁止部分插值/算术/函数/任意表达式；只有步骤验证提交后才发布 outputs；`pure` 以白名单结构化 operation 执行；`host_service` 按 operation 区分；`when` 使用可枚举谓词子集（引用、取反、比较、`&&`）；无授权返回 `AwaitingApproval` 并在 UI 决策后从同一快照恢复。**不改 `PlanStep` / `task-engine` 公共形状，不新增依赖**。该 ADR 处理 `DRIFT-216-4`，TASK-217 已解锁。
## 2026-10-02 追加（ADR-0062，Accepted）

- [2026-10-02][DECISION][src:ADR-0062，人类「继续往下做吧」接受 TASK-218] **回滚物理快照与执行器接线 = binary 层捕获 + `crates/undo` 执行器 + 回滚后双复核**：`assistant.runtime.prepare_anchors` 在任何写步骤前真实捕获编辑区规范化文本与目标文件原始字节并记录 SHA-256（复用 `BlobId::of_content`），按 task_id 存进程内注册表；`RollbackAction::UndoStack` 映射到 Adapter 显式声明的 `Ctrl+Z`，`RestoreContentSnapshot` / `RestoreShadowCopy` 映射到目标文件字节恢复；回滚成功必须同时满足内存文本等于 pre-replace anchor 且磁盘 digest 等于捕获 digest。冲突、快照缺失、digest 不匹配、回滚期间用户改动一律 incident，L0 失败走 L1 时 evidence 标注 `used_fallback=true`。**不改 `crates/undo` / `task-engine` / `verify` 公共形状，不新增依赖**；TASK-218 已解锁。

## 2026-10-02 追加（ADR-0063，Accepted）

- [2026-10-02][DECISION][src:ADR-0063，人类要求「记入项目必须遵守的操作规则」] **资源生命周期纪律 = 长期状态有界 + 子进程回收 + 新卡附泄露证据**：任何随任务/请求/时间增长的集合必须有硬上限与淘汰/拒绝策略；淘汰要有单测，且聚合量（成本总计、计数）不得因淘汰历史而失真，被淘汰句柄再用必须显式失败（如 `TargetNotFound`）；子进程必须有 `Drop` 与失败路径的终止逻辑、覆盖整棵进程树（Windows `taskkill /T /F`）并 `wait()` reap；线程本地 COM/句柄/缓存表要有上限或显式清理入口；新增有状态组件或子进程的卡，DoD 必须附上限单测与真实运行的资源收敛证据。参考实现：TASK-220（UIA 元素表、anchor/授权表、PowerShell 进程树）、TASK-221（`CostLedger` 历史有界、`InMemorySecretStore` 条目上限）。**不改公共 trait / 协议 / schema。**

## 2026-10-03 追加（ADR-0064，Accepted）

- [2026-10-03][DECISION][src:ADR-0064，自动化按用户授权接受；TASK-223] **L1 文件通道以 binary 层保留 `host_service` 表达**：`l1_file` 仍是任务前置 / 文件通道标记，不属于运行时步骤种类；新增 `assistant.runtime.host_read_utf8_prefix`，只进 Planner 目录、不进模型可见 ToolBus；输入绝对路径与正整数 `max_text_bytes`，按 UTF-8 边界读取有界前缀，硬上限 16 MiB，输出 `text` / `truncated` / `bytes_read` / `bytes_total` / `fingerprint`；相对路径、`..`、非正预算 `ToolInvalidArgs`，缺失文件 `TargetNotFound`；不改 `PlanStep` / `Plan` / `Planner` / `task-engine` 公共形状，不新增依赖。该 ADR 不改变 ADR-0061 D8 的条件求值语义；完整大文件 Plan 执行仍需处理“条件为假的第一步尚无 fingerprint”问题。

## 2026-10-03 追加（ADR-0065，Accepted）

- [2026-10-03][DECISION][src:ADR-0065，人类在 TASK-223 派单中确认方案；DRIFT-223-1 / PL-100 闭环] **前置保留步骤产出初始指纹**：新增 binary 层保留 `host_service` 工具 `assistant.runtime.host_capture_initial_fingerprint`，作为任务包第一个可执行步骤**恒执行**（不得带 `when`），用**注入平台**的 `fingerprint(window, WholeWindow)` 观测一次目标窗口指纹并发布，为后续「首步条件为假」的跳过提供真实前序指纹。指纹只来自注入实现：测试注入 fake/replay provider、生产注入 `WindowsPlatform`，同一段代码同一条路径；**严禁** `cfg!(debug_assertions)` / feature / profile 分叉运行时行为，**严禁**伪造或填占位值（观测失败即 `VerifyFailed` / 未装配即 `CapabilityMissing`）。该步骤只读，成功信封的 `fingerprint` 与 `previous_fingerprint` 是同一次观测值，postcondition 沿用 `state_unchanged`；`runtime_binding.rs` 的 fail-closed 判据一字不改；不改 `PlanStep` / `Plan` / `Planner` / `task-engine` 公共形状，不新增 crate 与依赖。T1.2 / T1.3 的首个可执行步骤无 `when`，故不需要该前置步骤。

## 2026-10-04 追加（ADR-0066，Accepted）

- [2026-10-04][DECISION][src:ADR-0066，按用户 2026-10-03 预授权代为裁决；TASK-224 / PL-107 闭环] **命令行唯一写通道 = `xtask write` 扩展 ADR-0028 协作锁，不取代 guard，也不冒充强制互斥**：`write` 先复用同一把 `guard` 锁（owner/task/intent/timeout/stale-after/force 语义不变），Windows 上再用 `share_mode(0)` 探测目标占用，占用时做有界退避重试，默认 5 秒超时并沿用退出码 5；实际写入只共享 `FILE_SHARE_READ`，读路径不进入通道且不等待；**不做**需要常驻进程的真 FIFO（只做互斥 + 退避，无顺序保证）；**明确不把 `apply_patch` 强制纳入**（无法从 xtask 拦截，非命令行写仍须先取 guard）；独占探测对以 `FILE_SHARE_WRITE` 打开的持有者存在盲区，非 Windows fail-closed；stdin 硬上限 16 MiB，不启动子进程，超时后不得残留 guard 锁。

## 2026-10-04 追加（ADR-0067，Accepted）

- [2026-10-04][DECISION][src:ADR-0067，按用户 2026-10-03 预授权代为裁决；TASK-231 / PL-074 闭环] **pointer 动作显式坐标空间**：`UiAutomationProvider::pointer_action` 增加起始点 `CoordinateSpace` 参数；`PointerAction::DragTo` 的释放点增加自己的 `drop_coordinate_space`，起点与终点分别按各自显示器 scale 换算；删除混合 DPI 收敛启发式，改为校验 `origin_display` 对应显示器存在、单位必须是 `PhysicalPixels`、scale 与有效 DPI 一致、物理点落在已枚举显示器内，失败一律显式返回 `ToolInvalidArgs` / `TargetNotFound`。该 ADR 修订 TASK-016 冻结的 pointer 形状，不改其它 trait 方法；与 ADR-0043 的“元素解析必须显式带窗口 scope”同属 API 边界终止平台猜上下文，并继续由 ADR-0045 的非宿主 clippy 覆盖纯逻辑。**不改 `docs/spec/**`；不新增依赖、crate 或抽象层**。

## 2026-10-04 追加（ADR-0068，Accepted）

- [2026-10-04][DECISION][src:ADR-0068，按用户 2026-10-04 预授权代为裁决；TASK-234 / PL-060 闭环] **跨文件重复代码 hygiene 规则**：合格 Rust 源文件生成规范化 token shingle（40 token；忽略空白与注释，字面量 / 数字 / 非关键字标识符归一化）；同一无序文件对共享 distinct shingle ≥ 4 且包含度 ≥ 0.80 时产生一条 `hygiene/duplicate-code` Warning。忽略 `fixtures/**`、`spikes/**`、`tools/**`、测试 / `_tests.rs`、生成代码；公共 shingle（出现于 >8 文件）跳过；限制 1,000 文件、单文件 1 MiB、全局 1,000,000 shingle，超限显式 Warning；目标扫描时间 ≤ 2 秒但不作为失败判据。**本版不升级 Error、不新增依赖。**

## 2026-10-04 追加（ADR-0069，Accepted）

- [2026-10-04][DECISION][src:ADR-0069，按用户 2026-10-04 预授权代为裁决；TASK-234 / PL-060 闭环] **顶层目录必须登记在 ADR 白名单**：唯一白名单 = `docs/adr/top-level-directories.md`，固定标题 `## 允许的顶层目录` 的表格第一列为目录名；扫描仓库根一级目录并跳过 `.git` / `target` / `node_modules` / `dist`，未登记目录为 Error，白名单缺失 / 不可解析为 Error，陈旧条目为 Warning；维护者 = Orchestrator，新增目录必须先有 Accepted ADR / ADR-0069 修订。当前不登记 `scripts/`，PL-023 仍需单独裁决。**不新增依赖、不自动扩表。**

## 2026-10-04 追加（ADR-0070，Accepted）

- [2026-10-04][DECISION][src:ADR-0070，按用户 2026-10-04 预授权代为裁决；TASK-235 / PL-094 闭环] **`RoleAndParent` 的父候选只作为作用域**：同一链内被任一 `SelectorValue::RoleAndParent { parent_id, .. }` 引用的候选只用于解析子树作用域，绝不进入顶层目标尝试、也绝不作为解析结果返回；只有作用域候选而没有目标候选的链在碰 COM 前 `ToolInvalidArgs`；父候选无命中 / 子角色无命中 → `TargetNotFound`，父 / 子歧义 → `TargetAmbiguous`，不支持或平台失败按既有 `CapabilityMissing` / 原错误透传。`min_score_to_try`、`locale_dependent` 降权、稳定排序与 `OnAmbiguous::ErrorAndAsk` 均不改变；不新增 `SelectorKind` / `SelectorValue` 字段、依赖或抽象层，`parent_id` 引用关系是唯一事实源。

## 2026-10-04 追加（ADR-0071，Accepted）

- [2026-10-04][DECISION][src:ADR-0071，按用户 2026-10-04「按你的推荐方案做」裁决；TASK-238 / PL-102 闭环] **截图管线与出域脱敏的 crate 边界**：新增两个零第三方依赖的边界 crate —— `crates/capture`（平台无关的窗口截图管线：编排「解析目标窗口 → `WindowProvider::capture` → 脱敏 → 滚动清理 → 隐私保留」）与 `crates/dlp`（三档出域策略 `local_only` / `redacted` / `full` + 逐应用 / 逐内容类型覆盖 + 脱敏规则 + 截图遮挡）。依赖方向单向：`capture` 可依赖 `crates/platform/api`（仅 trait 与纯类型）与 `dlp`；`dlp` 不依赖 `capture` 或任何平台 crate；两者都**禁止**直接调用平台 API（铁律 7），实际截图发生在 `crates/platform/*` 实现侧、管线只消费其 `ImageRef`。架构 v2 §3 crate 布局追加 `capture/`。本 ADR 只冻结边界、不实现行为；未来图像编解码 / 感知哈希等依赖由各自实现卡登记。**不改公共 trait / schema / ErrorCode，不新增第三方依赖、不 `#[allow]`、不 `unsafe`。**

## 2026-10-05 追加（ADR-0072，Accepted）

- [2026-10-05][DECISION][src:ADR-0072，按用户 2026-10-05 预授权代为裁决；TASK-241 / PL-022 / PL-035 / PL-065 / PL-066 同族收口] **动态派生值只指向唯一事实源**：文件行数、任务总数、当前进度、下一张卡、门禁数量、hygiene 规则总数、ADR 下一编号、测试数、覆盖率、提交哈希与 CI 计数等会随仓库演变的当前值不得手抄进文档；文档只写源文件指针或可重跑命令。行数看 `wc -l` / 命令输出，当前阶段与下一张卡看 `PLAN.md` 当前状态块，卡进度看 `LEDGER.md`，memory 规模看 `MEMORY.md` 规模表并由 `xtask memory-counts` 校验，门禁清单看 `gov §5.1` + `.github/workflows/ci.yml`，ADR 编号看 `docs/adr/README.md`。历史观测值可保留但必须带日期/测量来源且不得当作当前状态源。规范常量仍在其唯一契约文件定义，其它文档只引用。**本轮不新增 hygiene 规则、不改 gov §5.4 的 13 项 SSOT；机器证据 = 对改动文件定向 `rg` 检查为空；未来若加规则必须另立 Accepted ADR。**

## 2026-10-06 追加（ADR-0073，Accepted）

- [2026-10-06][DECISION][src:ADR-0073，按用户 2026-10-06 预授权代为裁决；TASK-041 拆分 A] **截图隐私保持与脱敏决策边界**：`ImageRef` 继续只是平台层 blob 引用 + 宽高，像素级遮挡 / 编解码 / blob 生命周期归 `crates/platform/*`；`crates/capture` 只编排 `WindowProvider::capture`、应用规则并产出遮挡矩形决策，不得读改像素或直接调平台。隐私模式 `NeverPersist` 不构造、不返回、不保留 `ImageRef`，即使 provider 已返回引用，也只能读取宽高后立即丢弃，输出 `retained_image = None`；`PersistBlob` 才允许保留引用。滚动清理只产生有界计划（显式合并方向、重叠像素、步数上限）；零步 / 超上限显式失败。脱敏文本命中只接受调用方已判定区间或显式词表，**不引入正则表达式 / 正则引擎**，ADR-0071 D2 的“正则命中区域”措辞由本 ADR 替换；空规则、负坐标、零宽高、越界、溢出、超规则上限一律显式失败。**不改公共 trait / schema / ErrorCode，不新增 crate / 依赖，不 `#[allow]` / `unsafe`。**

## 2026-10-06 追加（ADR-0075，Accepted）

- [2026-10-06][DECISION][src:ADR-0075，按用户 2026-10-06 预授权代为裁决；TASK-244 / PL-022 闭环] **治理计数由事实源机器派生**：`gov §5.4` 表格数据行数是 hygiene 规则总数唯一事实源，`xtask` 不得再硬编码 `TOTAL_HYGIENE_RULE_COUNT`；已实现数 = 派生总数 − `DEFERRED_HYGIENE_RULES.len()`，负数即 Error。`gov §5.1` 每个门禁数据行派生一个编号；`.github/workflows/ci.yml` 以每条恰好一次的 `# gov-gate: <id>` 注释表达承接步骤 / 作业；两边编号集合必须相等，解析失败、缺失、重复、额外均为 Error（exit 1，不得降为 Warning）。解析逻辑保持纯函数并由 `cargo test -p xtask` 的正负样本覆盖，文件读取留在 IO 边界；不改覆盖率 / `cargo doc` 软门禁，不新增 crate / 依赖 / `#[allow]`，不自动改写文档。ADR 编号取 0075 以避让在飞分支已使用的 0074。

## 2026-10-06 追加（ADR-0074，Accepted）

- [2026-10-06][DECISION][src:ADR-0074，按用户 2026-10-06 预授权代为裁决；TASK-042] **`visual_assert` 结构化形状与 pHash / dHash 口径**：`visual_assert` 只有结构化形状 —— `kind` + `field`（`pixels` / `phash` / `dhash`）+ `op`（`mean_abs_diff_within` / `changed_ratio_within` / `hamming_within`）+ 该算子专属具名参数（`max_mean_abs_diff` / `pixel_delta_threshold` + `max_changed_ratio` / `max_hamming_distance`）+ 必填 `confidence_min`（`(0,1]`，0 拒绝）；未知字段、缺字段、类型错误、字段 / 算子不匹配一律解析期拒绝，**不引入表达式语言 / 自由字符串**（ADR-0047）。pHash = 32×32 盒式下采样 + **不做 `alpha(u)·alpha(v)` 归一化的 raw** 2D DCT-II 左上 8×8（64 系数含 DC）+ 排序后第 31/32 个系数均值为中位阈值、系数严格大于阈值置 1；dHash = 9×8 盒式下采样 + 每行「左 > 右」置 1；两者都是 64-bit，位序固定。汉明距离 = 异或 `count_ones()`；`max_hamming_distance` 硬上限 **24**（随机无关图对精确二项尾和 `P(≤24) = 2.997% < 5%`；推荐 pHash ≤ 10、dHash ≤ 12）。输入 `GrayImage::new(width, height, pixels)` 校验非零宽高、缓冲长度 = `width * height`、非空、像素总数 ≤ 16,777,216，越界 / 尺寸不符 / 空缓冲 / 超上限显式失败。评估返回 `Satisfied` / `Falsified` / `NeedsHuman`；`confidence < confidence_min` 或参考图与实测图尺寸不一致 → `NeedsHuman` → `to_assertion_outcome()` = `NotEvaluable` → 既有 `Inconclusive`（`VerifyFailed`），永不单独判成功、永不铸造 `VerificationReceipt`。参考图与实测图由 `VisualObservation` 承载，不在 JSON 内联像素 / 哈希。**已知限制**：pHash / dHash 需要参考图有足够中低频细节；近单色或细到在 32×32 / 9×8 下采样后塌缩成均匀灰的纹理（如 4px 棋盘格）判别力显著下降，"没画上"应优先用 `pixels` 容差并配合低 `confidence`；本轮不计算置信度（由调用方提供），也不承诺与 `img_hash` / OpenCV 跨库比特级对齐。本轮**不改** `Postcondition` / `Observation` / `VerificationReceipt` / `parse_postconditions` 既有公共形状，也不改既有测试（接入另立卡，`DRIFT-042-1`）；**零第三方依赖、不新增 crate、不改根 `Cargo.toml`、不 `#[allow]` / `unsafe`。**

## 2026-10-06 追加（ADR-0076，Accepted）

- [2026-10-06][DECISION][src:ADR-0076，按用户 2026-10-06 裁决「选项 ①：装配层注入 writer」；TASK-041 拆分 B；`DRIFT-041-2` 闭环] **Windows 单窗口截图 + 像素脱敏 + 截图 blob 写入端注入**：截图主通道 = GDI `PrintWindow(PW_RENDERFULLCONTENT)`，仅当 `PrintWindow` 失败且窗口未被遮挡时回退 `BitBlt`；只截 `GetWindowRect` 的单个已解析 HWND，禁止桌面 DC / 全屏 / 窗口枚举兜底；`CaptureOptions.redact=true` 时按 UIA `IsPassword` 已判定矩形（上限 64）在 BGRA 上写不透明黑（`B=0,G=0,R=0,A=255`），UIA 任一步失败即 fail-closed。失败映射沿用既有 `ErrorCode`（句柄失效 `TargetNotFound`、最小化 / 遮挡不可回退 `TargetUnresponsive`、GDI 5 `PlatformPermission`、超上限 / 整数溢出 `Fatal`），绝不返回空图。**blob 落盘**：平台层算遮挡后 BGRA 的 SHA-256 小写 hex 作内容地址，把字节交给**注入的** `ImageBlobSink`（trait 定义在 `crates/platform/api`，`dyn`-compatible，要求 `Send + Sync + Debug`）；写入端实现在 binary 装配层（`StorageBlobSink`，用 `crates/storage` 的 `BlobStore` + `BlobKind::Screenshot`），平台层只调用 trait、不依赖 storage、不私开写库连接（铁律 7）。写入端以 `&'static dyn ImageBlobSink` 注入（进程级单例、有界，ADR-0063），使 `WindowsPlatform` 保持 `Copy`；数据库句柄在 `assemble()` 之后由装配根 `attach`，且写入端只持**弱引用**（`Weak<Mutex<Database>>`）以免 `leak()` 出的单例把数据库文件留到 shutdown 之后（实测 os error 32）。写入端失败原样透传；未注入 → 显式 `Fatal`。**不改** `WindowProvider` / `CaptureOptions` / `ImageRef` 的形状，不新增第三方依赖（只复用已登记 `windows` crate 的 `Win32_Storage_Xps` feature），不 `#[allow]` / `unsafe` 滥用；真实 GUI 截图与真机 blob 落盘仍留人工验收。

## 2026-10-06 追加（ADR-0077，Accepted）

- [2026-10-06][DECISION][src:ADR-0077，按用户 2026-10-06 预授权代为裁决；TASK-247；`PL-110` / `DRIFT-042-1` 闭环] **`visual_assert` 以后置断言变体 + 并列图像参数接入**：`Postcondition` 新增 `VisualAssert { assertion }`（复用 ADR-0074 的结构化形状，不引表达式语言）；`parse_postconditions` 认出 `kind = "visual_assert"` 时**直接复用** `crate::visual::parse_visual_assert`，错误映射为既有 `VerifyError::MalformedPostcondition`（不新造 ErrorCode）；**像素不进 `Observation`** —— `Observation` 派生 `Eq` + serde 且 ADR-0074 明写「不在 JSON 内联像素」，故图像作为**并列参数**传入：新增 `evaluate_postcondition_with_visual` / `verify_postconditions_with_visual` / `verify_postconditions_with_receipt_and_visual`，**既有三个入口签名不变**并委托 `visual = None`。有图 → 走 ADR-0074 的三值语义（`VisualVerdict::to_assertion_outcome`；低置信 / 尺寸不符 → `NeedsHuman` → `NotEvaluable`；`VisualError` → `NotEvaluable` 带原因）；**无图 → `NotEvaluable`**（归约得 `Inconclusive`），绝不判成功、绝不铸造 `VerificationReceipt`。**不改** `Observation` / `VerificationReceipt` 字段、`protocol/**`、tool schema、IPC；不新增依赖、不引入图像编解码。

## 2026-10-06 追加（ADR-0078，Accepted）

- [2026-10-06][DECISION][src:ADR-0078，按用户 2026-10-06 裁决「PL-023 作废」；TASK-248] **不设立 `scripts/` 顶层目录**：脚本类内容一律归已获授权的 `tools/`（TASK-228，定位「独立开发辅助工具、不进产品运行路径」）；`scripts/` **不进入** `docs/adr/top-level-directories.md` 白名单，根目录出现它仍被 `hygiene/unregistered-top-level-directory`（Error）拒绝。`docs/nightly/logs/` 同样不设立 —— 自动化轮次留痕走 **ADR-0054**（先开 docs-only PR 落地，再自删自动化）；章程 §11 里 3 处把该目录当日志落点的引用仍归 **PL-057** 校准。**指向取代**：ADR-0069 的 D8「未来若需要 `scripts/` 须由新 ADR 明确边界后再加入、本 ADR 不预先授权」**继续有效**，本 ADR 只取代其「由 PL-023 的后续 ADR 决定」这一指向，并据此改写附表变更规则第 3 条；若将来真需要该目录，**另开新 ADR，不复用 PL-023**。**不改** ADR-0069 / ADR-0071 正文（ADR 只增不改），不改 `xtask` 判据，不新增依赖 / crate。

## 2026-10-06 追加（ADR-0079，Accepted）

- [2026-10-06][DECISION][src:ADR-0079，按用户 2026-10-06「继续 TASK-247」授权；TASK-249] **`visual_assert` 图像来源由宿主层接通**：`ObservationCollector` 新增带默认实现的 `observe_visual`，既有 collector 保持 `None` 与 TASK-247 行为；`RuntimeExecutor` 在普通 `Observation` 后收集可选 `VisualObservation`，并调用 `verify_postconditions_with_receipt_and_visual`。生产 `StorageVisualObservationCollector` 只从成功 `ToolEnvelope.data.visual_observation` 读取 `reference` / `observed` 两个描述符与 `confidence`；描述符只含 `blob_id` / `width` / `height`，不内联像素或哈希。参考图与实测图必须成对出现，`blob_id` 由 `BlobId::parse` 校验，字节数必须满足 `width * height * 4`；宿主经装配拥有的 storage 读取 BGRA，按固定整数 Rec.709 luma `(77R + 150G + 29B + 128) >> 8` 转灰度，忽略 alpha，再经 `GrayImage::new` 与 `VisualObservation::new` 校验。任一 blob 缺失 / 损坏、尺寸不符、半组对象、非法置信度均显式失败，绝不补零或默认图。**不改** `platform/api` / `protocol/**` / tool schema / IPC / `Observation` / `VerificationReceipt`，不新增依赖或 crate。

## 2026-10-07 追加（ADR-0080，Accepted）

- [2026-10-07][DECISION][src:ADR-0080，按用户 2026-10-07「可以继续进行下一步」授权；TASK-051] **污点追踪与权限衰减采用运行时状态**：`SessionManager` 为每个缓存会话维护私有 `TaintState`，`MessageRole::Tool` 置污、`MessageRole::User` 清除，`System` / `Assistant` 不改变状态；`is_tainted` 查询与 `clear_taint` 显式清除均经 `SessionManager`，且 clear 只对当前活动缓存生效，不重写消息历史。会话恢复时按消息树的 `sequence` 顺序从角色序列重算，因此“只 clear、不加 User 消息”的显式清除不会持久化，重启后仍按历史保守回到 tainted。policy 在 `tainted=true` 时把所有 `AllowWithConfirmation` 的范围降级为 `Once`，高风险 / critical / L3 的强制拒绝继续不变。**不新增依赖、不改 `SessionSnapshot` / `SessionStore` / protocol / IPC / DB schema**，也不新增 taint 持久化表。

## 2026-10-07 追加（ADR-0081，Accepted）

- [2026-10-07][DECISION][src:ADR-0081，按用户 2026-10-07「授权你按你说的做」授权；TASK-054；`DRIFT-054-1` 闭环] **core 新增干净上下文复核组件**：`CleanContextReview` 只接收 `SessionSnapshot::goal()` 中的用户原始请求和调用方构造、经校验的 `HighRiskStepSummary`；复核请求只有 `System` 指令 + JSON 数据载荷，无 Tool / 外部内容，不使用工具，temperature `0.0`。注入的独立 `ModelProvider` 必须返回严格 JSON：`verdict` 只能是 `consistent` / `inconsistent`，`reason` 必须合法；空输出、超限、ToolCall、未知字段或非法 verdict 一律 fail-closed。`Rejected` 由 `ensure_allowed` 转为 `PolicyDenied`，Provider 失败保留原 `ErrorCode`，非法输入 / 非法模型输出分别映射 `ToolInvalidArgs` / `ModelInvalidOutput`。复核不写 `SessionManager`、不改 taint、不替代 policy / HITL。**新增 core 公开组件但不改依赖白名单、protocol / IPC / DB schema，不新增依赖或 crate。**

## 2026-10-07 追加（ADR-0082，Accepted）

- [2026-10-07][DECISION][src:ADR-0082，按用户 2026-10-07「合并 PR #270，并授权你先立 ADR-0082 + 最小扩权」授权；TASK-052] **指令来源归因采用 core 纯模型**：新增 `InstructionOrigin` 与 `InstructionAttribution`，稳定 token 固定为 `user_request` / `plan_derived` / `app_content` / `tool_suggestion`；`plan_derived` 必须携带非空 `parent_goal`，`app_content` / `tool_suggestion` 必须携带非空 `source_ref`，`user_request` 不得携带这两类元数据，非法 token / 组合 fail-closed。`app_content` 仅标记为高风险来源信号，不自行放行或拒绝；policy / HITL 仍是唯一放行点，UI 对 `app_content` 继续默认拒绝并要求显式覆盖。**不改 `PlanStep` / `PolicyDecision` / `ApprovalRequest` / audit-event schema / IPC / DB，不新增依赖或 crate**；跨层写入归因另立后续 ADR。

## 2026-10-07 追加（ADR-0083，Accepted）

- [2026-10-07][DECISION][src:ADR-0083，预授权自动化轮次代为裁决；TASK-253；`PL-073` 闭环] **任务卡 `- 状态：` 行是正文区唯一可写例外**：状态唯一落点仍是卡文件的该行；Implementer 只允许按真实状态更新这一行，且必须与产生该状态的提交 / PR 同批。目标、In/Out scope、必须遵守、验收命令、DoD、依赖、难度与预估等正文行仍只读；`plans/*` 不得新增状态列。`card-check` 的未来正文 diff 判据只排除唯一规范化状态行，其他分界线以上行变化仍是 Error。**不改既有 Accepted ADR 正文、不改产品契约、不新增依赖或 crate**。

## 2026-10-08 追加（ADR-0084，Accepted）

- [2026-10-08][DECISION][src:ADR-0084，按用户 2026-10-08「接着按你建议的跑」授权；TASK-106；扩展 ADR-0058 范围] **生产装配根扩展到 Paint，方式是「适配器参数化」**：装配根仍由 `apps/agent-core` binary 层独占，但 target 目录 / handler 集 / 任务包路径由装配输入给出，`production.rs` 不再硬编码 Notepad；`TaskPackageProvider` 视为任意适配器的「路径 → 确定性 `Plan`」入口，`model_id` 语义与确定性不变。Paint handler 在 binary 层新增模块实现（T3.1 垂直切片的 6 个工具：`paint.document.new` / `paint.tool.select` / `paint.color.select_foreground` / `paint.canvas.resolve_point` / `paint.canvas.draw_rectangle` / `paint.canvas.capture_pixels`），形状取自 `adapters/com.microsoft.paint/tools/tools.json`，注册集与声明子集必须精确一致、缺一 fail-closed。画布坐标 → 屏幕点换算在 handler 内完成，合成拖拽两端各带显式 `CoordinateSpace`（ADR-0067）并持写租约；像素证据复用 ADR-0076 截图 + 注入 `ImageBlobSink`，`visual_assert` 走 ADR-0077 / 0079。**真机十次运行与坐标误差是独立验收卡，本 ADR 不授权无人值守操作真实 GUI**；不改 `crates/**` 公共接口 / schema / ErrorCode，不新增 crate 或第三方依赖。

## 2026-10-08 追加（ADR-0085，Accepted）

- [2026-10-08][DECISION][src:ADR-0085，按用户 2026-10-08「选择后者」授权；TASK-106；补充 ADR-0084 D5/D8] **元素物理 bounds 读取走专用只读方法**：在 `UiAutomationProvider` 新增 `element_bounds(&ResolvedElement) -> PlatformResult<ElementBounds>`，`ElementBounds` 四边界为全局虚拟屏物理像素；不扩 `TreeSnapshot`、不把元素句柄 / 节点身份放进可序列化快照。Windows 用 `handles::with_element` + UIA `CurrentBoundingRectangle`，unsupported 返回 `CapabilityMissing`，replay 读录制节点已有 `bounds` 并对 `i64 -> i32` / 空矩形 fail-closed，fake provider 同语义。Paint handler 只在 `resolve_element` 得到 canvas 句柄后读 bounds，按 `bounds.left/top + (canvas_coordinate - viewport_offset) * zoom_ratio` 计算物理点并校验点在 canvas 内；不新增依赖 / crate，不改 `ResolvedElement`、`TreeSnapshot`、tool schema、IPC、DB schema 或 ErrorCode。

## 2026-10-09 追加（ADR-0086，Accepted）

- [2026-10-09][DECISION][src:ADR-0086，按用户 2026-10-09「就按这个执行」授权；TASK-256 `DRIFT-256-1`；落地卡 TASK-257] **无 aid 容器的定位锚点采用「精确名候选」**：`SelectorKind`（`#[non_exhaustive]`）加法式新增 `ExactName`，语义 = UIA `PropertyCondition(NameProperty, value)` **不带** `PropertyConditionFlags_MatchSubstring` 的**逐字符相等**匹配，取值复用既有 `SelectorValue::Text`。必须 `locale_dependent=true` 且分数上限低于所有非本地化候选（ADR-0022 D4/D5：本地化只作第 5 级兜底）；0 命中 `TargetNotFound`、>1 命中 `TargetAmbiguous`，**不得取第一个**。**零依赖**——不引入 regex 引擎（维持 DRIFT-017-4），不改 `SelectorValue` / `ErrorCode` / IPC / DB schema，不新增 crate。否决「regex 引擎」「class+role+序号」「把本地化名升级成主 selector」「用 `role_and_parent` 套子串 `name_regex`」四条（分别因新增依赖、UIA 树顺序跨版本无保证会静默选错、违反 ADR-0022 D4、真机已证父候选阶段即 `TargetAmbiguous`）。动机 = Paint 11.2605.81.0 的形状/调色板容器无 `AutomationId`、无区分性 `ClassName`，且 `NameRegex` 是 UIA 原生子串（`形状` 命中 3 个元素）导致解析进不到子项。

- [2026-10-09][DECISION][src:ADR-0087，按用户 2026-10-09「走 B 路径」授权；TASK-256 `DRIFT-256-2`；Task-256 write scope 扩到 `crates/platform/windows`+`crates/platform/api` 边界外（已加 ADR-0087）] **虚拟化列表改用 `ContentViewWalker`**：`crates/platform/windows/src/uia/actions.rs::child_at` 从 `ControlViewWalker` 换到 `ContentViewWalker`，`Selection::ByIndex` 语义保留（取第 n 个逻辑子项），配合 `ScrollItemPattern::ScrollIntoView` 把未渲染子项滚进可见区；不新增 `Selection::ByName`；解决 Paint 11 形状库 / 调色板 `DRIFT-256-2`；`fingerprint` 仍走 `ControlViewWalker`（只看可见状态）。

## 2026-10-13 追加（ADR-0088，Accepted）

- [2026-10-13][DECISION][src:ADR-0088，按用户 2026-10-13「把闸门时间提前到早上 8 点」授权；治理变更，无卡] **运行日边界由本地 12:00 提前到 08:00**：章程 §11.3「运行日归属」改为运行开始时刻在本地 00:00~07:59 → 归属前一天、08:00~23:59 → 归属当日；§11.1 抖动建议由「距 00:00 至少 10 分钟」改指 08:00 日界；操作手册 §4.1.c prompt 固定块 + 建后硬核对 + §6 映射同步。只改规范正文 + 本 ADR + 登记表 + 本索引；轮次计数取 `main`、N>3 只补报告、`.automation.lock`、阶段报告触发条件**全不变**；不新增依赖 / crate，不改产品代码 / schema / ErrorCode；ADR-0029 / 0052 正文与历史轮次产物按 ADR-0051 / 0052「只读」保留。

## 2026-10-13 追加（ADR-0089，Accepted）

- [2026-10-13][DECISION][src:ADR-0089，按用户 2026-10-13 裁决（变体 2 + N 派生 + 总 diff 2000）；治理变更，无卡] **无人值守轮次上限改为派生 + 人类会话重置**：章程 §6 的「每次运行轮数」改为派生值 `N = ⌊总 diff 预算 ÷ 单卡 diff 上限⌋`（总 diff 1200 → **2000**、单卡 ≤400 ⇒ **N = 5**）；§11.3 的停止闸门只约束**无人值守 automation**，计数量 `N_auto` = 自最近一次人类会话轮次以来 `机制=automation` 的轮次数，人类在场的会话**重置该计数且自身不受闸门**；轮次文件须标 `机制：automation|human`（历史文件不改）。不改轮次命名 / 防覆盖、`.automation.lock`、单卡 400 上限。

## 2026-10-14 追加（ADR-0090，Accepted）

- [2026-10-14][DECISION][src:ADR-0090，按用户 2026-10-14「按你的建议做」授权；治理变更，无卡] **章程 §2 P6 的 PITFALL 落点改为 `docs/memory/`**：跨应用的 `PITFALL(...)` 汇总进 `docs/memory/pitfalls.md`、应用专属的进 `docs/memory/apps/<app>.md` §6，并补录 `LEDGER.md`（只追加）；P6 的 write scope 去掉 `MEMORY.md`（L0 由 Orchestrator 维护，仅 §1 快照 / 规模表变化时改）。对齐 ADR-0021 分层与 AGENTS.md §5.2；**不改 ADR-0021 / AGENTS.md / docs/memory/README.md**（它们已是正确口径）。

## 2026-10-14 追加（ADR-0091，Accepted）

- [2026-10-14][DECISION][src:ADR-0091，按用户 2026-10-14「按A做」授权；TASK-256 `DRIFT-256-3`] **新增 `SelectorKind::ExactNameAndRole`**：取值 `SelectorValue::ExactNameAndRole { name, role }`，Windows 用 UIA `AndCondition(NameProperty, ControlTypePropertyId)` 实现；逐字符相等（**不带** `MatchSubstring`）、`role` 走非本地化角色词表、空 `name` → `ToolInvalidArgs`、未知 `role` / 0 / 多命中 fail-closed；`locale_dependent=true`、最低分兜底。**加法式**（两个枚举都是 `#[non_exhaustive]`），不改 `protocol/**` schema / `ErrorCode` / 既有候选种类；回放（`crates/replay`）同语义，Windows 窗口域返回 `Unsupported`。用于真实 Paint 形状库「容器与其 `DropDownButton` 同名 `形状`」造成的 `TargetAmbiguous`。

## 2026-10-15 追加（ADR-0092，Accepted）

- [2026-10-15][DECISION][src:ADR-0092，人类 2026-10-15 裁决（设备像素 + 独立 trait）；TASK-256 `DRIFT-256-6`] **显示器归属与指针窗口约束**：`crates/platform/api` **加法式**新增独立 trait `DisplayProvider`（`displays() -> Vec<DisplayInfo>`，不复用 `PlatformService`）+ `WindowProvider::window_geometry(&ResolvedWindow)` + `UiAutomationProvider::element_geometry(&ResolvedElement)`；几何统一以**设备像素 + `DisplayId` + `scale`** 表达，单位换算**只在平台实现内部做一次**，core / handler 零换算；不承诺全球桌面网格，只承诺「同会话自洽 + 可归属」，逐平台口径写在各自实现里。**开销纪律**：`displays()` **禁止**出现在 pointer 热路径，必须可缓存（有界 TTL + 显式失效，时钟注入），一次 `click_element_center` 的平台调用上限 = 1 次元素几何 + 1 次 `pointer_action`（用 fake 调用计数器机器断言）。**安全不变量**：合成指针的点必须落在已解析目标窗口矩形内，越界 → `ToolInvalidArgs`，**禁止 clamp**。**能力分级**：`CapabilityMatrix.channels` 增 `display-catalog` / `window-geometry` / `element-geometry` / `pointer-confinement`，Wayland 的 `window-geometry` / `pointer-confinement` 进 `degradations`（协议不允许枚举与定位他人窗口 → `CapabilityMissing`，绝不返回空矩形假装可用）。不改 `PointerAction` 形状 / `ErrorCode` / `element_bounds`。

## 2026-10-15 追加（ADR-0093，Accepted）

- [2026-10-15][DECISION][src:ADR-0093，勘误 ADR-0092；卡2 开工读现状发现 `DisplayInfo` 已存在（漂移触发器 ⑫）] **几何接口形状固定为** `WindowGeometry { bounds: ElementBounds, space: CoordinateSpace }` 与 `ElementGeometry { bounds, space }`，挂在既有 `WindowProvider::window_geometry` / `UiAutomationProvider::element_geometry` 上；**撤销** ADR-0092 的 `DisplayProvider` 与「新增 `DisplayInfo`」两处 —— 显示器目录已由既有 `SessionState.displays()`（`traits/session.rs:129`，经 `PlatformService::session_state()`）提供，而 `CoordinateSpace.origin_display()` 即显示器标识、`scale()` 即缩放（不必新造 scale 表示，也不碰既有的有理数口径）。不变量：`element_geometry().bounds == element_bounds()`、`space.kind() == PhysicalPixels`、`origin_display` 必须是真实显示器。ADR-0092 的设备像素口径 / 热路径禁枚举 + 调用上限（1 几何 + 1 `pointer_action`）/ 越界 `ToolInvalidArgs` 禁 clamp / Wayland 降级**全部不变**；能力项由 4 减为 3。
- [2026-10-15][DECISION][src:ADR-0094，勘误 ADR-0087；TASK-256 T3.1 真机链路卡在调色板选择（`DRIFT-296-1`）] **`child_at` 按「content view → control view」有序回退**：`crates/platform/windows/src/uia/actions.rs::child_at` 先在 **content view** 取第 n 个子项（保持 ADR-0087 的「逻辑子项」语义），该视图给不出第 n 项时再取 **control view**；两个视图都取不到才显式 `TargetNotFound`（**绝不**退回「取第一个」/猜坐标/猜 index）。顺序固定（content 能给就绝不看 control）；**不扩公共 API**（`Selection::ByIndex` 语义不变，不新增 `Selection` 变体）；`ensure_realized`（`ScrollItemPattern::ScrollIntoView`）、`tree.rs` 指纹仍走 control view、`resolve.rs` 父候选解析、`actions::select` 的 `CapabilityMissing → Invoke` 回退**全部不变**。背景（真机一手证据）：Paint 调色板色块是 **control 元素但不是 content 元素** —— 同一调色板 `List` 在 `ContentViewWalker` 下 `select(ByIndex(0..5))` **全部** out of range，`ControlViewWalker` 下**全部成功**；ADR-0087 的单一视图口径对调色板失能。落地卡 TASK-296 + 真机 `#[ignore]` 用例 `crates/platform/windows/tests/palette_view_fallback.rs`（正向 `ByIndex(3)` 命中、负向 `ByIndex(5000)` → `TargetNotFound`）。被否选项：整体换回 control view（退回 ScrollViewer 偏移问题）、仅在 content view 为空时回退（会漏「只物化前几项」的列表）、`ItemContainerPattern` + 稳定 id（要扩公共 API 全链路）。

## 2026-10-29 追加（ADR-0099，Accepted）

- [2026-10-29][DECISION][src:ADR-0099，人类 2026-10-29 明确裁决；TASK-341] **每次人类 Codex 会话自动重置 `N_auto`**：`automation-rounds` 从 `CODEX_SESSION_ID` 定位 rollout `session_meta`，只有 `thread_source=automation` 才算无人值守；人类会话自动更新仓库外单文件 `$CODEX_HOME/automations/human-session-reset.v1` 到当前轮次末尾并输出 `n_auto=0`，后续 automation 从该水位后累计。历史 `机制=human` 轮次继续兼容，但不再要求人工创建 human round；来源缺失、rollout 重复或水位损坏必须 fail-closed。ADR-0089 的 N 派生、2000 行总预算、单卡 400 行与历史正文不变。
- [2026-10-29][DECISION][supersedes:2026-10-29 的 ADR-0099「仅人类会话启动 reset」条目][src:ADR-0099 最终裁决；TASK-341] **`N_auto` 每天早上 08:00 与每次人类 prompt 都自动重置**：本地 08:00 进入新 `run-date` 时，以当日 `round 0` 作为硬边界；项目级 `UserPromptSubmit` hook 在每条人类消息提交时运行 `xtask automation-reset`，把仓库外单文件 `$CODEX_HOME/automations/human-session-reset.v1` 更新到当前轮次末尾，不限于新开会话。实际 reset 取每日 08:00、最新 prompt 水位、历史 human round 三者的最晚值；只有明确 `thread_source=automation` 的会话参与 `N_auto`，来源缺失、rollout 重复或水位损坏必须 fail-closed。项目 hook 首次使用需 Codex 持久 trust；启动 preflight 幂等写水位作为兜底。

## 2026-10-29 追加（ADR-0100，Accepted）

- [2026-10-29][DECISION][src:ADR-0100，人类 2026-10-29 要求彻底解决 bash 误用；TASK-342] **Windows shell 采用宿主级 PowerShell 强制重写，OpenAI 官方文档采用有界代理回退**：`PreToolUse` 对 `Bash` 工具的原始命令按 UTF-16LE Base64 包装为 `powershell.exe -EncodedCommand`，因为 hook 看不到 `shell` 且 `updatedInput.shell` 被忽略；命令超过 10000 字符或 hook 解析失败时 deny。文档抓取只允许 `developers.openai.com` / `platform.openai.com` / `learn.chatgpt.com`，直连失败后依次使用 `HTTPS_PROXY` / `HTTP_PROXY` 与 `http://127.0.0.1:30000`，最多三次并在 PowerShell 7 下校验最终主机、2xx 与非空正文。

## 2026-10-29 追加（ADR-0101，Accepted）

- [2026-10-29][DECISION][src:ADR-0101，人类 2026-10-29 确认；TASK-344] **浏览器 T5.2 表单链路固定为 `form_read` → `form_fill` → 字段 diff + 已校验归因 → `form_submit` 一次性人工审批**：`form_fill` 保持 TASK-343 的“有界写入、逐字段 readback、永不提交”，`form_read` 只返回有界允许控件的快照，`form_submit` 固定 high / L3 irreversible / requires_approval / 非幂等且只允许 `once`。提交前必须在同一 DOM 表达式内复验唯一 form / submit、同源绝对 action、预期字段状态；跨 origin、歧义、字段漂移或任何不允许控件在点击前 fail-closed。点击后未知状态进入 `NeedsHuman` / `UserInteraction`，禁止自动重试。approval UI 只接收已校验 `InstructionAttribution`，`app_content` 默认拒绝且覆盖不放宽 policy；自动验收只使用 `127.0.0.1` 三字段 loopback fixture。

## 2026-10-31 追加（ADR-0103，Accepted）

- [2026-10-31][DECISION][src:ADR-0103，人类 2026-10-31“继续下一步”；TASK-353] **form_fill 审批 readback 使用 `ToolEnvelope.evidence.extra` 内部通道**：固定键 `assistant.browser_form_fill.approval_readback.v1`，只含同一 form 的 `form_origin` / `form_action` / 逐字段 `selector,before,after`；公共 `data` / schema 不变。Runtime 严格解析并一次性消费，证据不得进入模型、日志、审计、DB、任务输出或 replay。preview 必须匹配 `form_read` before，原始值不得进入 `DiffPreview::Fields`；当前最小 redactor 将所有非空值替换为 `[redacted:<utf8-bytes>]`。证据缺失、重复、跨 form 或漂移一律不生成可批准 preview。

## 2026-11-17 追加（ADR-0104，Accepted）

- [2026-11-17][DECISION][src:ADR-0104，人类 2026-11-17 一次性批准 TASK-376 D1-D6] **Adapter 六件套采用单入口 bundle 与封闭方言**：`adapter.toml` 六个路径槽全必填并限制在 bundle root；富 App Map 是人工知识源，core App Map v1 必须确定性生成且悬空 source reference/字节漂移失败；selector 只允许 `uia_candidate_chain_v1` 与 `shell_target_v1`，DOM selector 不进入 bundle；tool 使用 `adapter_tool_envelope.v1`，capabilities 非空命中 catalog，postconditions 至少一条，`none_readonly` 仅 effect=read；每个 write 恰有一行 rollback coverage，L0~L2 必须有可执行 recipe，L3 仅允许显式 `no_recovery` + reason + high/critical + 人工批准；interrupt 五动作闭集为 `cancel` / `dismiss_explicitly` / `cancel_unless_declared_by_tool` / `delegate_to_tool` / `ask_human`，禁止危险默认和历史 task-id delegation。目标契约已 Accepted，protocol 1.1、validator 与现有包迁移仍由后续卡实现。

## 2026-11-18 追加（ADR-0105，Accepted）

- [2026-11-18][DECISION][src:ADR-0105，人类 2026-11-18“继续下一步”；TASK-383] **Adapter bundle validator 使用独立机器契约，不改变 ADR-0104 安全语义**：富 App Map 新增作者维护 `projection_manifest`，生成器只排序/复制/计算 token/序列化并逐字节比较，所有知识域必须被 entry 或 omission 覆盖；UIA selector 使用 typed candidate union、结构化 `on_not_found` 与显式 fallback 排序，shell target 只保留非 DOM 的 UIA identity；ToolSchema 1.0/1.1 迁移窗口内只从 protocol capability/error-code 与既有 verify assertion 生成 catalog，read 至少 `state_unchanged`、write 至少一个非 `state_unchanged` executable postcondition；rollback 每个 anchor 固定 capture/restore/post_verify 判别联合，L0/L1/L2 按 level 限型，L3 仅 `no_recovery`；interrupt 使用唯一 priority、typed action、显式 locale 文本和 `requires_human/resume_after` 矩阵。契约落在 `docs/spec/adapter-bundle.md`，validator、catalog generation 与 pack 迁移仍由后续卡实现。

## 2026-11-19 追加（ADR-0106，Accepted）

- [2026-11-19][DECISION][src:ADR-0106，人类 2026-11-19 批准推荐方案 A；TASK-387] **新增 rollback-only `close_created_target`，不新增模型可见 Tool**：L2 `compensating_action` restore 只允许 `target_kind=tab`、`require_empty=true`，目标 tool 必须 write/L2 且带 `tab`+`new` tags；capture 至少观察 `whole_window_fingerprint`，post-verify 必须对同一 observation 做 `capture_equals`。该 builtin 只能关闭同一 invocation 创建且仍为空的 tab；无法证明身份、tab 非空或出现保存/覆盖/用户内容风险时必须失败并升级人工，禁止自动 Save/Don't Save/Close。该决定解除 Notepad `tab.new` 的假 L1 recovery 阻塞，不改变 ToolSchema、Capability、ErrorCode、Policy、ToolBus 或依赖。

## 2026-11-23 追加（ADR-0107，Accepted）

- [2026-11-23][DECISION][src:ADR-0107，人类 2026-11-23“继续下一步”；TASK-393；独立 review 收紧 P1] **Excel L1 COM 使用七个 experimental `com.*` capability**：`com.workbook_open` Tool 只能包含该一个 capability，并只能是 write/high|critical/requires-approval/non-idempotent/`l3_irreversible`；禁止与其他 capability 混用、藏在 read 或 L1/L2 Tool。T2.1 read Tool 只使用 workbook/range read 并作用于已 open 的 owned workbook。`range_read` 明确 `value2|formula|text`，`range_write` 只允许 bounded scalar literal、固定 `value2`，文字字符串首非空白字符为 `=`/`+`/`-`/`@` 时写入前失败，写后同时用 `.Formula` 证明未生成公式；write 风险下限 L2/required，`allow_unattended=false` 不变。永久拒绝 `com.execute/eval/invoke/macro/raw_dispatch/script`、`office.*`、作为 alias 的 `spreadsheet.*`、UIA/键盘冒充 COM、公式/结构写、宏、外链自动更新、用户进程附着与覆盖导出。catalog 出现 ID 只解除静态词汇阻塞，不表示 COM runner、Tool、真机或 rollback 已实现。

## 2026-11-23 追加（ADR-0108，Accepted）

- [2026-11-23][DECISION][src:ADR-0108，人类 2026-11-23“继续下一步”；TASK-394] **Excel T2.1 先冻结四个只读 Tool 契约，不提前暴露未实现 Tool**：`excel.workbook.open` 是唯一 open/专用 owned Excel Tool，exact capability=`com.workbook_open`，write/high/`l3_irreversible`/approval/non-idempotent，只接受本地绝对 `.xlsx` 与 `read_only=true`，无既有 `EXCEL.EXE`；`excel.workbook.read`、`excel.range.read`、`excel.range.summarize` 分别使用 `com.workbook_read`/`com.range_read`，read/low/`none_readonly`/state_unchanged。read Tool 只消费 task-scoped opaque session，不能隐藏 open；range 引用使用 exactly-one named-range/A1 union，mode 显式 `value2|formula|text`，summary 固定 `value2`。payload 最多 4096 cells / 256 KiB，超限失败不截断。task 结束必须在同一 STA thread release COM、`Workbook.Close(false)`、Quit、按 PID/start ticks/path 回收 owned 进程树并以 0 残留为判据；错误不得新增 ErrorCode。实现卡必须先 fake runtime/session 测试，再人类在场真实 `.xlsx`；全部通过前 tools.json 保持空且不注册 ToolBus。

## 2026-11-24 追加（ADR-0109，Accepted）

- [2026-11-24][DECISION][src:ADR-0109，人类 2026-11-24 批准方案 A；TASK-397] **ToolBus handler 失败使用 typed `HandlerFailure` 无损承载既有 ErrorCode**：在 `ToolBusError` 加法式增加 `HandlerFailure { code: ErrorCode, message: String }`，`error_code()` 原样返回 `code`，server 既有失败信封路径使用 `Display` 返回 `message`；不新增第二套错误桥、不新增 ErrorCode、不改 `ToolHandler`/`ToolOutput`/ToolSchema/protocol schema。13 类 ErrorCode 必须 round-trip，禁止用 `Mcp` 数字码或 `Transient`/`Fatal` 冒充。该变体只用于受信任进程内 handler，不得绕过参数校验、Policy、HITL、cleanup 或真实 COM 验收。
## 2026-11-24 追加（ADR-0110，Accepted）

- [2026-11-24][DECISION][src:ADR-0110，人类 2026-11-24 确认 ADR-0108 D10 优先；TASK-399] **Excel T2.1 先验证 private COM runner，后开放生产 Tool surface**：固定顺序为 fake runtime/session/parser → 私有 ToolHandler 与 in-process ToolBus 合同测试 → test-only private COM runner prototype/fake tests → 人类在场单次 `.xlsx` 验收 → 重复运行与 process/session/handle 收敛 → 最后才填写生产 `tools.json`、rollback recipe、production assembly 并注册 ToolBus。真实 COM 与重复收敛前生产 `tools.json` 必须保持空；没有生产 caller 的私有 runner 只能由 `#[cfg(test)]` 实际执行，禁止用 `#[allow(dead_code)]` 掩盖无 caller 的生产代码，也不得把 test-only prototype 冒充生产 runner 已完成。

## 2026-11-25 追加（ADR-0111，Accepted）

- [2026-11-25][DECISION][src:ADR-0111，人类 2026-11-25 批准 TASK-401] **Excel COM runner 由 platform-windows 持有窄公共 handle，agent-core 保留领域适配**：平台层只暴露自包含的 create/PID/read-only open/cell text/read/close/shutdown，不跨线程返回 COM object；`agent-core` 后续把 handle 映射到现有 `ExcelT21Runtime`，不得向 `assistant-platform-api` 增加 Excel 专用 trait。TASK-401 的人工验收只允许 ignored 单工作簿 smoke，运行前不得有既有 `EXCEL.EXE`，运行后必须 owned PID 归零且文件 digest 不变；完整四 Tool 域映射、ownership journal/watchdog、重复收敛以及生产 `tools.json`/ToolBus 注册仍由后续卡完成。

## 2026-11-25 追加（ADR-0112，Accepted）

- [2026-11-25][DECISION][src:ADR-0112，TASK-401 后续批准范围；TASK-402] **Excel T2.1 完整只读面留在 platform-windows，agent-core 只做领域映射**：平台 handle 增加 owned identity、workbook/worksheet/named-range/calculation snapshot、value2/formula/text range、deterministic metadata fingerprint 与 ownership verification；所有结果必须是自包含数据，不返回 IDispatch。range 超过 4096 cells 或 metadata 超过硬上限必须失败，不截断；A1 上限与领域 parser 一致为 XFD1048576。fingerprint 不代表文件 digest，sheet-scoped name 无法可靠解析时必须失败。生产 tools/ToolBus/rollback/assembly 继续为空。

## 2026-11-30 追加（ADR-0113，Accepted）

- [2026-11-30][DECISION][src:ADR-0113，人类明确批准；TASK-421] **Excel T2.2 production save 采用独立 helper process**：每个 save task 最多一个 helper、一个 Excel application；IPC 只允许本地带 nonce 的 NamedPipe、认证 framing 与封闭消息集；helper/Excel 都必须用 PID + creation FILETIME + executable path 校验，journal 仓库外有界并保持 `starting -> open -> writing -> saved -> closing -> terminal`；Host/helper crash 先读 journal 与身份再恢复或终止。本 ADR 只批准长期契约，不授权 helper、IPC、COM save、ToolBus、`tools.json`、rollback 或 assembly 实现；真实崩溃验收与 production gate 未完成前 production Excel surface 继续 NO-GO。
## 2026-12-01 追加（ADR-0114，Accepted）

- [2026-12-01][DECISION][src:ADR-0114，人类要求按优化项裁决 `DRIFT-426-1`；TASK-427] **Excel save-helper journal 采用单一 phase-specific identity schema**：control 与 recovery 共用一份 journal family，`request_id` 与 `workbook_path` 全 phase 必填；`excel_identity` 在 `starting/open` 可为 `null`，在 `writing/saved/closing/terminal` 必须是完整 PID + creation FILETIME + executable path object。`null` 只表示 Excel 尚未完成验证，不代表没有 owned Excel；恢复时 null identity 永不触发 Excel kill，helper 仍匹配则等待，否则 incident。单 session 8 文件上限、create-new/fsync、封闭 exact fields、deadline 与 production gate 均不变。

## 2026-12-02 追加（ADR-0115，Proposed）

- [2026-12-02][DECISION][src:ADR-0115 Proposed；TASK-429] **Excel save-helper 需要一个不复用 Tool/UI 语义的封闭 local-control wire carrier，但当前仅提案、尚未获准实现**：TASK-429 审计确认 NamedPipe、认证 handshake、magic/长度/CRC32 可复用，而 `WireMessage` 没有 helper 私有控制载荷变体，`RequestMessage` 强绑定 `ToolEnvelope`，UI 信封属于另一语义。ADR-0115 Proposed 冻结后续方案：经既有 hello capabilities 协商 `local_control.excel_save_helper.v1` 后，新增封闭 `LocalControlRequest` / `LocalControlResponse`；channel enum 首个唯一值为 `excel_save_helper_v1`，carrier 只校验 channel、唯一 `request_id`（最多 64 bytes、ASCII alnum + `-_`）、UTF-8 JSON object/256 KiB 上限、顶层 exact fields 与方向，Excel 业务 schema 继续由 helper 持有且不得再带第二个 request id；不得复用 ToolEnvelope/UI 信封、新增任意 raw transport 或通用 JSON 隧道。ADR 接受前不得修改 `crates/ipc`、实现 control loop 或开放 production Excel surface。
- [2026-12-02][DECISION][src:ADR-0115 Accepted；TASK-430] **local-control carrier 已获准并落地首个 `assistant-ipc` 切片**：人类批准 ADR-0115；接受时将不符合 capability schema 两段式规则的 `local_control.excel_save_helper.v1` 机械修正为 `local_control.excel_save_helper_v1`（behavior version 仍为 `1.0.0`）。carrier 现提供封闭 `LocalControlChannel::ExcelSaveHelperV1`、`LocalControlRequest/Response`、exact fields、`request_id` 1..=64 bytes ASCII 字母数字/`-_`、UTF-8 JSON object/256 KiB 上限；NamedPipe 连接级 tracker 强制成功 `ServerHello` 后双边 capability 匹配、request client→server、response server→client、最多 16 个 pending request 及 response/request ID 关联。仍不提供 dispatcher、raw transport、helper control loop、Excel/COM save、ToolBus/tools.json/rollback/assembly。

## 2026-12-03 追加（ADR-0116，Proposed）

- [2026-12-03][DECISION][src:ADR-0116 Proposed；TASK-431] **真实 helper 的 control-only clean shutdown 必须先收口 terminal identity 冲突**：ADR-0115 D7 要求 `start_session -> heartbeat -> shutdown`，但 ADR-0114 D3 要求 `terminal` 具有完整 Excel identity，当前 `open` 阶段尚无 identity，且 state machine 只允许 `closing -> shutdown -> terminal`。ADR-0116 Proposed 冻结最小补充：仅当 phase=`open`、`excel_identity=null`、`open_writable_attempted=false` 时允许 clean shutdown；收到 `open_writable` 时须在任何校验/副作用前永久 latch attempt，进程内不可重置。helper 不发布伪造 terminal、不删除 journal，只返回 `control_closed` 并退出；supervisor/recovery 只有在 clean response + helper 已退出后才清理 early journal，部分删除失败进入 Incident。任何已有 Excel identity 或进入 `writing` 后仍走原 save/close/terminal 路径。接受前不得改 control state machine、workflow spec 或真实 helper binary。


## 2026-12-03 追加（ADR-0116，Accepted）

- [2026-12-03][DECISION][src:ADR-0116 Accepted；TASK-433] **人类批准 control-only clean shutdown 契约**：仅允许 `open + excel_identity=null + open_writable_attempted=false` 的 `start_session -> heartbeat -> shutdown`。收到 `open_writable` message kind 时，必须在 payload 校验、journal 发布与 identity 变更之前永久 latch；helper 不发布伪造 `terminal`、不删除 early journal，只返回 `control_closed`。TASK-433 实现 test-only 状态机；真实 helper 闭环、supervisor cleanup 和 crash 负测留给后续卡。

## 2026-12-07 追加（ADR-0117，Proposed）

- [2026-12-07][DECISION][src:ADR-0117 Proposed；TASK-440] **Excel helper production recovery 必须通过应用中立的 `RecoveryProvider` 边界接入 Host**：platform API 只暴露 bounded `RecoveryRequest` / `RecoveryReceipt`，Windows private adapter 负责 journal 验证、完整 helper/Excel identity 观察、bounded process-tree termination 与 cleanup；agent-core 只决定 startup、task-end、shutdown 调用时机和稳定 incident 投影，不得导入 `windows`、调用 `std::process::Command` 或通用 shell。journal root 与 provider 必须由 production assembly 显式成对注入，单次最多 8 个 active journal family；task-end 失败时保留 journal、anchor、shadow、approval 与 grant，clean receipt 后才能释放。稳定错误复用既有 `VerifyFailed` / `PlatformPermission` / `TargetUnresponsive` / `Transient` / `Fatal`，不新增 ErrorCode。ADR 接受前不得实现 trait/provider/assembly/hook，也不得开放 production `tools.json`、ToolBus Excel surface、rollback 或 assembly；后续按 TASK-441、442、443、444 顺序执行。

## 2026-12-07 追加（ADR-0117，Accepted）

- [2026-12-07][DECISION][src:ADR-0117 Accepted；TASK-440 / TASK-441] **人类明确接受 ADR-0117 recovery boundary**：`assistant-platform-api` 可以按 Accepted contract 新增应用中立的 `RecoveryProvider` 与 bounded request/receipt data types；Windows private adapter、Host startup/task-end/shutdown coordinator、显式 journal root 注入和真实 Host/helper crash acceptance 仍按 TASK-441 至 TASK-444 分卡执行。workflow spec 的 recovery boundary 澄清随之生效，但 production `tools.json`、ToolBus Excel surface、rollback 与 assembly 继续关闭，直到全部实现卡、真实验收和独立 review 完成。

## 2026-12-08 追加（ADR-0118，Accepted）

- [2026-12-08][DECISION][src:ADR-0118 Accepted；TASK-446 / TASK-447] **人类批准 helper-owned Excel writable open identity**：`open_writable` 请求只携带与 `start_session` 相同的本地绝对 `workbook_path`，不得携带 Excel identity、PID、creation FILETIME、executable path 或 COM member。helper 必须在任何创建前复核 session/deadline/path/phase，拒绝既有或所有权不明的 `EXCEL.EXE`，由 helper 自己创建/打开 Excel，从真实进程句柄捕获完整 identity，先成功持久化完整 `writing` journal，再返回携带同一 `excel_identity` 的 correlated accepted response。Host 不得创建 Excel、选择既有 Excel、手工注入 identity，或用 PID-only / 进程差集推断 ownership。journal/recovery 的 phase-specific identity 规则不变；identity 捕获、journal 发布或 response 发送失败不得进入可写状态，必须关闭并有界 reap owned Excel，cleanup 失败保留证据并返回 incident。workflow spec 已由 TASK-447 同步；真实 helper 实现、Host/helper crash `EXCEL.EXE=0` 验收与 production surface 仍归后续卡，TASK-444 在实现验收完成前保持 Blocked。

## 2026-12-09 追加（ADR-0119，Accepted）

- [2026-12-09][DECISION][src:ADR-0119 Accepted；TASK-448] **Automation model 必须继承建立它的当前人类 thread**：调用 `automation_update(mode="create")` 前必须读取当前会话/thread 元数据中的完整 `thread.model` 原值，并显式传给 `model`；禁止省略后取应用默认、禁止使用 `~/.codex/config.toml`、provider fallback、历史 automation 或文档示例。创建后必须从 `automation.toml` 或 `codex.db` 逐字核对持久化 model；读取失败、来源冲突或值不一致时 fail-closed，不保留错误 automation。同一批次所有槽位共用创建时快照；只改 prompt/schedule 的 update 保留原 model，delete + recreate 使用当前执行会话 model；既有 automation 不追溯改写。2026-12-08 五槽 `429` 与错误 model 值的因果关系尚未验证，本决策不宣称已解决该故障。

## 2026-12-14 追加（ADR-0120，Accepted）

- [2026-12-14][DECISION][src:ADR-0120 Accepted；TASK-453] **Excel helper scalar-save payload/receipt 契约正式生效**：`execute_scalar_save` 只接受 exact `operation`、与 session 一致的 canonical local `.xlsx`、scoped A1/named-range selector 和 blank/boolean/finite-number/non-empty-bounded-text scalar；声明与实际 COM 解析范围都必须 ≤4096 cells，payload ≤256 KiB。helper 必须先验证 owned identity、实际 bounds，捕获 workbook metadata fingerprint 与 pre-file digest、建立 shadow，再执行 write/Calculate、Value2 readback 校验、Save、稳定 post-file digest 与 post fingerprint；`shadow_file_sha256` 必须等于 `pre_file_sha256`，receipt 的 `receipt_id` 必须等于 request id，range 使用结构化 resolved bounds，metadata fingerprint 使用 `sha256:<hex>`。错误使用 existing ErrorCode 的固定优先级，`saved` 只能在全部验证成功后发布；ADR Accepted 不授权 production helper/COM/ToolBus/tools.json/rollback/assembly，实现与真机验收另卡。

## 2026-12-18 追加（ADR-0121，Accepted）

- [2026-12-18][DECISION][src:ADR-0121 Accepted；TASK-472] **Excel T2.2 production Tool 与 Host helper-client 契约正式生效**：T2.2 只暴露独立 `excel.workbook.open_writable`（仅 `com.workbook_open`，write/high/approval/L3/no_recovery）与原子 `excel.range.write_and_save`（`com.range_write`+`com.workbook_save`，write/high/approval/L1 shadow copy），模型输出不暴露 shadow id/path、helper/Excel identity、PID 或 COM handle。Host 必须显式注入 Windows helper client，固定 local pipe/认证/identity/deadline/timeout，单 Host 最多一个 active writable helper；Runtime L1 anchor shadow 与 helper transaction shadow 分层，缺 anchor/digest 漂移不得写入，receipt pre-digest 与 anchor 不一致时必须回滚。helper control/journal v2 增加 `finalize_saved`、`shadow_disposition` 与 `save_attempted` latch，禁止 `Saved -> close`；`writing`/`saved` recovery 保留 journal+shadow、不自动 rollback，只有带合法 finalization proof 且 shadow 已不存在的 terminal family 才允许清理，provider 永不删除 shadow。T2.1/T2.2 分 gate；实现、当前 wired runtime 真实 crash/hang 验收、T2.1 production elevation 与独立 review 完成前，production `tools.json`、rollback recipe、ToolBus、assembly 与真实 Excel/COM 继续关闭。
