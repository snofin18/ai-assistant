# DEPENDENCIES.md — 第三方依赖登记表

> **用途**：每一个进入仓库的第三方依赖都必须在这里有一行。
> **为什么**：AI agent 最容易做的一个"图方便"动作就是 `cargo add` / `pnpm add`。
> 没有登记表，依赖会悄悄堆积，随之而来的是供应链风险、许可证污染、编译时间膨胀，
> 以及"没人知道为什么用了这个库"。登记表让每一次引入都留下**理由**与**批准人**。
> **门禁**：`cargo deny check`（gov §5.1 #8）+ 未来的 `xtask hygiene` 规则
> 「新增依赖必须已登记」（gov §5.4，归属 TASK-015）。

## 登记规则

1. **先登记，后引入**：在本表加行 → 再改 `Cargo.toml` / `package.json`。顺序反了算漂移。
2. 一个依赖一行；同一个 crate 被多个包使用时，"使用方"列写全部。
3. `替代方案与否决理由` 是**必填**：它回答"为什么不用 std / 为什么不用另一个库"。
   写不出替代方案的依赖，说明还没想清楚要不要引入。
4. 许可证必须在 `deny.toml` 的白名单内（MIT / Apache-2.0 / BSD / ISC / Zlib / MPL-2.0）。
5. 删除依赖时**不删行**：把状态改为 `Removed` 并写日期，保留决策历史。

## Rust（cargo）

| crate | 版本要求 | 使用方 | 用途（一句话） | 许可证 | 替代方案与否决理由 | 状态 | 批准 | 日期 |
|---|---|---|---|---|---|---|---|---|
| — | — | — | **`xtask` 仍刻意 std-only**（零供应链风险 + 编译 <1s）；产品侧首批第三方依赖从 2026-09-23 起逐行登记在本表下方（`serde` / `serde_json` / `rusqlite` / `zstd` / `sha2`）；再下面一行属 `spikes/`（被根 `Cargo.toml` `exclude`，不在产品 workspace 内） | — | — | — | — | 2026-09-16 |
| `serde` | **`1.0`**（caret 语义：允许 1.x 内升级；`Cargo.toml` 与 `Cargo.lock` 实测一致） | `crates/protocol` / `crates/platform/api`（TASK-016） / `crates/ipc`（TASK-019） / `crates/tool-bus`（TASK-020） / `crates/task-engine`（TASK-022） / `crates/verify`（TASK-023） / `apps/agent-core`（TASK-103 校验提交门、TASK-104 UI 命令/事件契约） | serde derive + `serde_json::Value` for envelope.data / audit_event.target 等开放字段；**TASK-022**：检查点快照、Plan 与状态枚举的确定性序列化；**TASK-023**：`Observation` / `Postcondition` / `VerifyOutcome` 的确定性序列化（供审计与回放）；**TASK-104**：UI 命令/事件契约的确定性序列化 | MIT OR Apache-2.0 | 替代 = 手写 Serialize/Deserialize impl = 出错率高且协议多版本难兼容 | **Approved** | 人类（chat 2026-09-23 TASK-103） | 2026-09-23 |
| `serde_json` | **`1.0`**（caret 语义：允许 1.x 内升级；`Cargo.lock` 实测解析到 1.0.157） | `crates/protocol` / `crates/audit` / `crates/ipc`（TASK-019） / `crates/tool-bus`（TASK-020） / `apps/agent-core`（TASK-029 测试与工具边界） | JSON Value 类型（用于 envelope.data / error.details / metadata / audit_event.target 等开放字段）与 IPC 传输消息编码 | MIT OR Apache-2.0 | 替代 = serde_json::Value 是 serde_json 生态默认；不允许直接 String 传开放字段（违反 naming.md §5 newtype 约束）；IPC 需要同一份协议序列化路径 | **Approved** | 人类（chat 2026-09-23 TASK-103；2026-12-08 TASK-445 安全补丁授权） | 2026-12-08 |
| `rusqlite` | **`0.41.1`**（caret；`default-features = false`，启用 `bundled` + `cache`；`Cargo.lock` 实测 `libsqlite3-sys 0.39.1`；MSRV 1.89） | `crates/storage` / `crates/audit` | SQLite 驱动 = 主库（WAL）：任务 / 步骤 / 检查点 / 用量 / blob 元数据 | MIT | 替代 = `sqlx`：本卡只需**同步单写者**，async 驱动会连带引入运行时与编译期 SQL 校验的构建复杂度（`storage-design.md` §3.2 允许 `sqlx` 但非必需）；`bundled` = 自带 SQLite C 源码编译 → 三平台可复现、不依赖系统库。TASK-362 升级以清除 RUSTSEC-2026-0459 | **Approved** | 人类（chat 2026-09-24，TASK-012）；安全升级 TASK-362 | 2026-11-11 |
| `zstd` | **`0.14`**（caret；lock `0.14.3`） | `crates/storage` | 内容寻址 blob 池的压缩（level 3） | MIT | 替代 = `flate2`（zlib/gzip）：压缩比与解压速度均不如 zstd，且 `docs/storage-design.md` §3.3 已把「zstd level 3」定为口径 → 换库 = 改口径 | **Approved** | 人类（chat 2026-09-24，TASK-012）；TASK-331 修复 RUSTSEC-2026-0391 / 0398 / 0403 / 0410 | 2026-10-27 |
| `sha2` | **`0.10`**（caret） | `crates/storage` / `crates/audit` / `crates/tool-bus`（TASK-020，工具集指纹） / `crates/verify`（TASK-023，状态指纹） | 内容寻址的 SHA-256 摘要（blob_id 与完整性校验）；**TASK-023**：§7.3 状态指纹 = canonical form 的 SHA-256（与审计 hash chain 同口径） | MIT OR Apache-2.0 | 替代 = `blake3`：更快，但 `sha256` 是**既定口径**（架构 v2 §15.3、审计 hash chain 同源），换算法 = 改契约 | **Approved** | 人类（chat 2026-09-24，TASK-012） | 2026-09-24 |
| `keyring` | **`4.2`**（caret；默认 feature `v1`） | `crates/secrets` | OS 密钥库后端（Windows 凭据管理器 / macOS Keychain / Linux Secret Service）；架构 v2 §12.5 明文指定 | MIT OR Apache-2.0 | 替代 = 自己写 DPAPI / Security.framework / Secret Service 三套 FFI：**需要 `unsafe`**（本 workspace `[lints.rust] unsafe_code = deny`，§5.2 只允许平台层局部放开），且三平台行为差异要自己扛；架构 §12.5 已指定 `keyring` → 换库 = 改口径 | **Approved** | 人类（chat 2026-09-24，TASK-014） | 2026-09-24 |
| `zeroize` | **`1.9`**（caret） | `crates/secrets` | 内存中的密钥用后清零；架构 v2 §12.5 明文指定 | Apache-2.0 OR MIT | 替代 = 手写 `Drop` 覆盖字节：编译器可把"写后不再读"的内存优化掉（dead-store elimination），手写清零**不可靠**；`zeroize` 用 volatile 写 + 内存屏障解决这一点 | **Approved** | 人类（chat 2026-09-24，TASK-014） | 2026-09-24 |
| `tokio` | **`1`**（caret；feature 白名单 `io-util` / `macros` / `rt` / `rt-multi-thread` / `sync` / `time`；`Cargo.lock` 实测 1.53.1） | `crates/tool-bus`（TASK-020） / `apps/agent-core`（TASK-029 的 async 装配测试） | in-process MCP 传输（`tokio::io::duplex` 内存管道）+ 两侧 serve 循环的运行时；`rmcp` 的 `serve_client` / `serve_server` 本身是 async API，必须有一个 runtime | MIT | 替代 = 不用 async 运行时：`rmcp` 的公开接口是 async 的（架构 v2 §5.4 已定 `rmcp`），改用同步自研传输 = 换库 + 改口径；feature 只开 6 项（**不**开 `fs` / `net` / `process`）→ 本 crate 结构上摸不到网络与子进程 | **Approved** | 人类（chat 2026-09-25 授权自决，TASK-020 Q1 连带） | 2026-09-25 |
| `rmcp` | **固定 Git commit `a95b8045c69c58f08a7bc1bd7642d0e3cf25a5ba`**（临时受控 patch；`default-features = false`，只开 `client` + `server`；该 commit 基于官方 3.11.0，无默认 feature 时改用 `jiff`） | `crates/tool-bus`（TASK-020 / TASK-382） | MCP 官方 Rust SDK：`tools/list` / `tools/call`、生命周期握手与 `IntoTransport`（in-process 传输）。架构 v2 §5.4 明文把 MCP 定为**唯一**工具协议 | Apache-2.0 | 替代 = 手写 JSON-RPC 2.0 + MCP 生命周期：MCP 规范演进（2026-07-28 的 stateless-first / Extensions / Tasks 移出核心）要自己追，且「与生态一致」是本项目的目标之一；架构 v2 §5.4 已指定 `rmcp`。TASK-382 为解除 `RUSTSEC-2026-0543` 固定 contributor 分支的精确 commit，`default-features = false` 排除 chrono；官方发布同修复后必须切回 registry release。 | **Approved（临时）** | 人类（chat 2026-11-18「按你的建议进行下一步」，TASK-382 受控 patch） | 2026-11-18 |
| `thiserror` | **`2`**（caret；`Cargo.lock` 实测 2.0.21） | `crates/tool-bus`（TASK-020） / `crates/task-engine`（TASK-022） / `crates/verify`（TASK-023） / `crates/hitl`（TASK-027） / `apps/agent-core`（TASK-029） | `ToolBusError` / `TaskEngineError` / `VerifyError` / `HitlError` / `HostAssemblyError` 用 `derive(Error)` 的 `Display` 文本（铁律 1 要求每个失败都带可读原因） | MIT OR Apache-2.0 | 替代 = 手写 `Display` + `std::error::Error`：带结构化字段的变体，手写既冗长又容易漏分支；std 没有字段插值式错误派生的等价物。**已登记在案**：`crates/core` 等的错误类型由各自任务卡按同一规则登记 | **Approved** | 人类（chat 2026-09-25 授权自决，TASK-020 Q5） | 2026-09-25 |
| `tauri` | **`2`**（caret） | `apps/desktop-ui/src-tauri`（TASK-029） | Tauri 2 桌面壳与 webview 生命周期；架构 v2 §4 已定 Tauri 2，capabilities 最小权限 | MIT OR Apache-2.0 | 替代 = Electron：资源占用与随包运行时更大，且与 Rust Core 的边界更弱；替代 = 自建 webview 壳：需要平台 FFI 与打包维护，超出阶段 1 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `tauri-build` | **`2`**（caret） | `apps/desktop-ui/src-tauri`（TASK-029） | 生成 Tauri context / capability schema / 打包元数据；与 `tauri` 同版本线 | MIT OR Apache-2.0 | 替代 = 手写 build 脚本：会复制 Tauri 的 schema 与平台资源生成逻辑，无法可靠维护 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `windows` | **`=0.62.2`**（精确钉定；0.x 版本间**有**破坏性变更，升级 = 漂移触发器） | `spikes/spike-a-notepad`（阶段 0）＋ `crates/platform/windows`（阶段 1，TASK-017 起为**产品代码**）＋ `crates/ipc`（TASK-019 的 NamedPipe / 对端进程查询） | Win32/WinRT 官方投影。Spike A 验证 UIA COM；产品侧提供 UIA、合成输入、单窗口 GDI 截图（TASK-041 / ADR-0074）与 NamedPipe / `GetNamedPipeClientProcessId` / `QueryFullProcessImageNameW` / `BCryptGenRandom` | MIT OR Apache-2.0（`cargo deny check licenses` 2026-09-18 本机实测 `licenses ok`，exit 0） | 替代方案 = 第三方封装 crate `uiautomation`，**已否决**（ADR-0024 D1）；NamedPipe 与进程身份没有 std 等价物，第三次复用同一官方投影比手写 FFI 更可审计 | **Approved**（产品侧；TASK-017 Q1 升级，TASK-019 沿用） | 人类（指示 #6）；人类（chat 2026-09-24，TASK-017 Q1 批准） | 2026-09-18 / 2026-09-24 |
| `uiautomation` | — | — | （曾考虑用于 spike 的 UIA 访问） | 未核实 | **Rejected**：见 ADR-0024 D1 的对比表与裁决理由（决定性一条 = spike 必须走生产路径去撞墙） | **Rejected** | 人类（指示 #6） | 2026-09-18 |

> **TASK-023 零新增第三方 crate**：`crates/verify` 只是 `serde` / `sha2` / `thiserror` 三行的
> **新使用方**（三行均已 `Approved` 在案），未引入任何新 crate；按登记规则 2「使用方列写全部」
> 同批更新。记录为 `DRIFT-023-3`（沿用 TASK-016 的 `DRIFT-016-1` 先例）。

> **TASK-021 零新增第三方依赖**：`crates/policy` 只依赖 workspace crate `assistant-protocol`，
> 并复用它对 `serde_json` 的 re-export 做 DSL v0 的 JSON 解析；未直接引入新的第三方 crate。

> **TASK-027 零新增第三方 crate**：`crates/hitl` 使用已批准的 `thiserror`，并依赖
> workspace crate `assistant-policy` / `assistant-protocol` / `assistant-task-engine`；
> 只更新 `thiserror` 的使用方列，不新增供应链依赖。

> 计划中的依赖（**尚未引入**，引入时逐条登记并走漂移升级；已引入的不再列在这里）：
> `tracing`。
> （`tokio` / `rmcp` / `windows` 已于 2026-09-25 由 TASK-020 / TASK-017 引入，
> `tauri` 已于 2026-09-27 由 TASK-029 引入，见上表。）
> 它们的选型理由见 `cross-platform-ai-assistant-architecture-v2.md` §15 与 `docs/storage-design.md`。

> **`windows` crate 的 feature 名（最容易记错的一条，ADR-0024 D1a 实证）**：
> UI Automation 的**客户端 COM 绑定不在** `Win32_UI_UIAutomation`（**该 feature 不存在**，
> 0.62.2 是最新版，26 个 `Win32_UI_*` feature 里没有它），而在 **`Win32_UI_Accessibility`**
> —— 它与 MSAA、provider 侧接口同住一个模块。另外 `VARIANT` 被 `Win32_System_Ole` 双重 gate，
> 只开 `Win32_System_Com` 会报 `no VARIANT in Win32::System::Variant`。
> Spike A 实际启用的 7 项及其逐条理由见 `spikes/spike-a-notepad/Cargo.toml` 的行内注释。
>
> **TASK-041 拆分 B 的 feature 增量（ADR-0074）**：`windows` crate 的 `PrintWindow` 在 0.62.2
> 投影到 `Win32::Storage::Xps`，因此 `crates/platform/windows/Cargo.toml` 新增同一已登记依赖的
> `Win32_Storage_Xps` feature；这不是新第三方 crate。GDI 截图所需的 `BitBlt` / DIB 仍由已有的
> `Win32_Graphics_Gdi` 提供。

## Node / 前端（pnpm）

| 包 | 版本要求 | 使用方 | 用途 | 许可证 | 替代方案与否决理由 | 状态 | 批准 | 日期 |
|---|---|---|---|---|---|---|---|---|
| `react` | **`19`**（caret） | `apps/desktop-ui`（TASK-029） | UI 组件与状态渲染；Tauri 壳的前端运行时 | MIT | 替代 = Preact：体积更小，但生态与 Tauri 2 模板契合度较低；替代 = 原生 DOM：后续审批/时间线/拾取器会重复造组件层 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `react-dom` | **`19`**（caret） | `apps/desktop-ui`（TASK-029） | React DOM 渲染入口 | MIT | 与 `react` 同版本线；无独立替代 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `@tauri-apps/api` | **`2`**（caret） | `apps/desktop-ui`（TASK-029） | Tauri webview 侧的类型化 IPC API；不授予系统权限 | MIT OR Apache-2.0 | 替代 = 直接调用 `window.__TAURI__`：失去类型化边界并绕过统一 IPC 封装 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `@tauri-apps/cli` | **`2`**（caret） | `apps/desktop-ui`（TASK-029） | 本地/CI 的 Tauri 开发与打包 CLI | MIT OR Apache-2.0 | 替代 = 手工调用 cargo 与打包器：复制 Tauri 的跨平台流程，不可维护 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `vite` | **`7`**（caret） | `apps/desktop-ui`（TASK-029） | 前端开发服务器与构建 | MIT | 替代 = Webpack：配置面更大；Tauri 2 官方模板使用 Vite | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `@vitejs/plugin-react` | **`5`**（caret） | `apps/desktop-ui`（TASK-029） | Vite 的 React JSX / Fast Refresh 集成 | MIT | 与 React + Vite 组合的官方常用插件；无更小且兼容的替代 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `@types/react` | **`19`**（caret） | `apps/desktop-ui`（TASK-029） | React 19 的 TypeScript 声明 | MIT | React 自身不发布 TypeScript 声明；缺少它 `strict` 类型检查无法通过 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `@types/react-dom` | **`19`**（caret） | `apps/desktop-ui`（TASK-029） | React DOM 19 的 TypeScript 声明 | MIT | 与 `@types/react` 同版本线；缺少它 `react-dom/client` 会退化为 `any` | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `typescript` | **`5.6`**（caret） | `apps/desktop-ui`（TASK-029） | 前端严格类型检查与构建前置门禁 | Apache-2.0 | 替代 = 纯 JavaScript：无法满足仓库的严格类型与生成类型约束 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `tailwindcss` | **`3.4`**（caret） | `apps/desktop-ui`（TASK-029） | 统一 UI 样式与设计 token 的原子类层 | MIT | 替代 = 手写 CSS：后续审批/时间线/拾取器会重复实现布局与状态样式 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `postcss` | **`8.4`**（caret） | `apps/desktop-ui`（TASK-029） | Tailwind 构建管线 | MIT | Tailwind 官方构建链要求；替代 = 手工 CSS 预处理，不减少依赖 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `autoprefixer` | **`10.4`**（caret） | `apps/desktop-ui`（TASK-029） | 浏览器前缀补齐 | MIT | 替代 = 手写前缀：跨 webview 版本维护成本更高 | **Approved** | 人类（chat 2026-09-27「按你说的继续」） | 2026-09-27 |
| `zod` | **`4`**（caret） | `apps/desktop-ui`（TASK-104） | UI↔Core IPC 的运行时校验：命令/事件契约在进入调用与渲染前按 schema 拒绝未知字段与非法状态（AGENTS §5.4「IPC 返回用 zod 运行时校验」） | MIT | 替代 = 手写校验器：契约有多个变体与嵌套字段，手写会出现漏字段/漏分支，且每次契约演进都要双份维护；替代 = 仅靠 TypeScript 类型：类型在运行时不存在，无法拦住跨进程的不可信输入（铁律 2） | **Approved** | 人类（chat 2026-09-29「可以引入zod依赖」） | 2026-09-29 |
| `prettier` | **`3`**（caret） | `apps/desktop-ui`（TASK-210） | UI 源码格式化门禁（`format:check`）；TASK-210 的 gov §6.3 要求 | MIT | 替代 = 手写格式规则 / 只靠 ESLint stylistic：ESLint 已弃用格式化规则，手写规则集无法覆盖 TSX 全部边界；替代 = 不设格式化门禁：审阅成本随 UI 文件数线性上升（PL-093 的另一半） | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」，即先做 TASK-210） | 2026-09-29 |
| `eslint` | **`9`**（caret） | `apps/desktop-ui`（TASK-210） | UI 静态检查门禁（`lint`）；flat config | MIT | 替代 = 只用 `tsc --noEmit`：类型检查抓不到 `console.*`、未使用变量、react-hooks 依赖数组等运行期缺陷（AGENTS §5.4 明令禁 `console.*`/`any`，需要有机器判据） | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `@eslint/js` | **`9`**（caret） | `apps/desktop-ui`（TASK-210） | ESLint 官方 recommended 规则集（flat config 入口） | MIT | 替代 = 手抄 recommended 规则：官方集随版本演进，手抄会静默落后 | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `typescript-eslint` | **`8`**（caret） | `apps/desktop-ui`（TASK-210） | TypeScript 的 ESLint parser + 规则集（含 `no-explicit-any`） | MIT | 替代 = `@typescript-eslint/*` 分装逐包引入：官方已收敛为单一 meta 包；替代 = 不用 TS 感知规则：会退化成纯文本 lint，无法落实 AGENTS §5.4 的禁 `any` | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `globals` | **`15`**（caret） | `apps/desktop-ui`（TASK-210） | ESLint 的 browser/node 全局变量清单 | MIT | 替代 = 手写 `globals` 对象：环境全局项随规范演进，手写会漏（漏掉即误报，误报会训练人忽略 lint） | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `eslint-plugin-react-hooks` | **`6`**（caret） | `apps/desktop-ui`（TASK-210） | React hooks 规则（依赖数组、条件调用） | MIT | 替代 = 不做 hooks 检查：hooks 依赖数组写错只会在运行期表现为陈旧状态，属"看起来正常"的缺陷 | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `eslint-config-prettier` | **`10`**（caret） | `apps/desktop-ui`（TASK-210） | 关闭与 Prettier 冲突的 ESLint 格式规则，避免两个门禁互相打架 | MIT | 替代 = 手工挑出冲突规则：清单随 ESLint/Prettier 版本变化，手工维护必然滞后 | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `vitest` | **`3`**（caret） | `apps/desktop-ui`（TASK-210） | React 组件与交互级测试运行器（DOM 级点击/键盘/焦点回归，PL-093 的诉求） | MIT | 替代 = 继续只用 `node --test`：无 DOM 环境与组件渲染，无法做交互回归（PL-093 记录的正是这个缺口）；替代 = Jest：与 Vite 配置重复且转换链路更重 | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `jsdom` | **`26`**（caret） | `apps/desktop-ui`（TASK-210） | Vitest 的 DOM 环境实现 | MIT | 替代 = happy-dom：更快但 DOM 覆盖与规范贴合度较低；组件回归需要可信 DOM 语义 | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `@testing-library/react` | **`16`**（caret） | `apps/desktop-ui`（TASK-210） | 以用户可见行为驱动 React 组件测试（role/label 查询而非实现细节） | MIT | 替代 = 直接调 `react-dom/test-utils`：官方已不推荐，且断言会绑死组件内部结构 | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `@testing-library/dom` | **`10`**（caret） | `apps/desktop-ui`（TASK-210） | `@testing-library/react` 的 peer 依赖（查询与事件模拟） | MIT | 替代 = 不显式声明：peer 未声明会让安装结果依赖 pnpm 的自动 peer 解析，CI 与本地可能不一致 | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `@commitlint/cli` | **`19`**（caret） | `apps/desktop-ui`（TASK-210，CI 在仓库根调用） | 提交信息规范门禁（PR 区间校验） | MIT | 替代 = 自写正则脚本：规则集会重复实现 conventional-commits 解析（含 merge/revert 忽略）；替代 = 不设门禁：提交历史风格已经漂移（同仓存在 `docs(x):no-space` 与 `closeout-task-029` 两种非规范形态） | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |
| `@commitlint/config-conventional` | **`19`**（caret） | `apps/desktop-ui`（TASK-210） | commitlint 的 conventional-commits 基线规则集 | MIT | 替代 = 手写全部规则：基线含 body/footer 空行、type-case 等一整套约定，手写等于重新发明且更易漏 | **Approved** | 人类（chat 2026-09-29「按你的建议继续做下去」） | 2026-09-29 |

## 开发工具（不进入产物，但影响 CI 与本地验收）

| 工具 | 版本 | 用途 | 安装方式 | 状态 |
|---|---|---|---|---|
| rustup / cargo / rustc | stable（`rust-toolchain.toml` 固定） | 构建与测试 | `winget install Rustlang.Rustup` | 已安装（1.98.1） |
| clippy / rustfmt / llvm-tools | 随 toolchain | lint / 格式化 / 覆盖率 | `rustup component add` | 已安装 |
| cargo-deny | **0.20.2**（必须与 CI 的 `cargo-deny-action@v2.1.1` 同版本，ADR-0019） | 依赖治理（gov §5.1 #8） | GitHub release 预编译包装入 `~/.cargo/bin`；配方待落 `docs/dev-env-setup.md`（PL-017） | **已安装**（2026-09-17，PL-006 解除） |
| cargo-llvm-cov | 0.9.1 | 覆盖率门槛（gov §5.1 #9） | 同上 | **已安装**（2026-09-17；实测 `xtask` 行覆盖 96.31%） |
| git | 系统自带（2.51.0） | 版本控制 | — | 已安装；`origin = https://github.com/snofin18/ai-assistant.git`，经本机代理 `127.0.0.1:30000` |

> **本地验收追加项（ADR-0019 落地动作 #5）**：`cargo deny check licenses bans sources`
> —— 它**不需要联网**（只有 `advisories` 要 clone advisory-db），专门用来证明
> `deny.toml` 能被当前版本的 cargo-deny **加载解析**。这条命令存在的理由见 PL-016：
> 配置解析失败时，门禁会「什么都没查却显示通过」。
> 两个 CLI 反直觉点：`-c` 是 `--color` 不是 `--config`；`check` 不接受 `--offline`。

> **~~已知覆盖缺口（PL-019）~~ → 已关闭（2026-09-18，ADR-0024 D2）**：
> `Cargo.toml` 的 `exclude = ["spikes", "fixtures/apps", "tools"]` 仍使 fmt / clippy / test
> 三道门禁覆盖不到 spike 代码（这是**有意的**豁免，理由见 ADR-0024 D2 表格），
> 但 `cargo deny` 的缺口已由 `ci.yml` 新增的 **`spike-deny`** 硬门禁（gov §5.1 **#8b**）补上：
> 它枚举 `spikes/*/Cargo.toml` 并逐个跑 `cargo deny check licenses sources`；
> 无 manifest 时**显式打印「无」再 exit 0**（铁律 1）。
> 负向验证见 `gate-selftest.yml` 的 `spike-deny-gate` canary（ADR-0019 N3，登记表已补 #8b 行）。
> **本机实测**：负向 GPL fixture → exit 4 且输出含 `license is not explicitly allowed`；
> 正向 `spikes/spike-a-notepad` → `licenses ok, sources ok` exit 0。
