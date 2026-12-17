# TASK-463 Excel save-helper runtime wiring

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper private runtime

---

## write scope

- `tasks/TASK-463-excel-save-helper-runtime-wiring.md`
- `crates/platform/windows/src/bin/assistant-excel-save-helper.rs`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_server.rs`
- `crates/platform/windows/src/excel_save_helper_handshake_tests.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_binary.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

把 TASK-460 的真实 COM scalar-save adapter 与 TASK-457 的 shadow store 接入
`assistant-excel-save-helper` 私有 runtime：writable-open 与 scalar-save 共享同一个
`ExcelComRunner`、`ExcelWorkbookHandle` 和 shadow store；helper 固定 CLI 增加显式
`--shadow-root`，真实 helper 二进制不再注入 `UnavailableScalarSaveExecutor`。本卡不启动
真实 Excel 验收，不开放 ToolBus、production `tools.json`、rollback 或 assembly。

## In scope

- 在 helper private runtime 中定义单一 `ExcelSaveHelperRuntime`，同时实现
  `WritableWorkbookOpen` 与 `ScalarSaveExecutor`，由同一实例持有 runner、workbook handle、
  mutex、kill-on-close job、cleanup incident 与 `ExcelSaveHelperShadowStore`。
- `WritableWorkbookOpen::open_writable` 继续创建唯一 helper-owned Excel 并返回完整
  `ExcelIdentity`；`ScalarSaveExecutor::execute_scalar_save` 在调用 COM 前重新校验
  control session 保存的 Excel identity 与 owned handle 一致，随后把已解析
  `ExecuteScalarSavePayload` 转为 `ExcelSaveHelperScalarSaveRequest`，调用
  `ExcelComRunner::execute_save_helper_scalar_save_for_helper`（3 秒 post-save digest
  上限），再把 typed receipt 用 TASK-461 exact JSON encoder 返回给 `ControlSession`。
- `ControlSession` 增加私有 runtime 注入入口，保留现有 `new`/`new_for_process` 与
  `UnavailableScalarSaveExecutor` 的 fail-closed 兼容路径；`excel_save_helper_server`
  增加可注入 runtime 的 CLI/serve 入口，旧 writable-open 入口继续委托到不可用 executor。
- `HelperOptions`/`parse_arguments` 增加必需 `--shadow-root`：长度/绝对路径/本地路径边界
  校验，拒绝与 `--journal-root` 相同、父子重叠路径；helper 启动时以
  `MAX_SAVE_HELPER_SHADOW_BYTES` 打开 `ExcelSaveHelperShadowStore`，初始化失败保持显式
  非零退出码，不启动 Excel。
- 更新 helper supervisor 的固定 launch arguments、handshake/helper-binary/supervisor-binary
  夹具传递并校验 shadow root；补充无真实 Excel 的转换、identity、shadow-root 参数与
  fail-closed runtime 测试。
- 更新 platform README、Stage 2、PLAN、README、LEDGER 的 Review 状态。

## Out of scope

- 不启动真实 Excel、COM 或 GUI，不执行人类在场的真实 `.xlsx` 单次/重复 save 验收；
  真实验收交给后续独立卡。
- 不实现 rollback、shadow 清理、production recovery registration、ToolBus、
  `tools.json` 或 assembly；不修改 production watchdog/recovery/runner 协议。
- 不修改 TASK-459 orchestration、TASK-460 backend、TASK-461 receipt/response 语义，
  不改 `ExcelComRunner` 公共/既有 doc-hidden 方法签名。
- 不新增依赖、ErrorCode、protocol/schema、公共模型接口、通用命令或生产 Tool。

## 必须遵守

1. writable-open 与 scalar-save 必须共享同一 open runner/workbook handle 与 shadow
   store；不得为 save 重新创建第二条 runner/Excel，也不得接受 Host 提供的 shadow 路径或
   Excel identity。
2. scalar-save 开始前必须验证 control Excel identity 与 owned handle 完全一致；缺失
   runtime/open handle 或 identity 漂移必须 typed `Err`，不得调用 COM。
3. `--shadow-root` 必须是显式单机绝对路径，不能与 journal root 重叠；shadow store 继续
   强制执行其既有 8 active/32 MiB/空 root/失败保留语义。
4. receipt 必须由 TASK-460 typed receipt 经 TASK-461 encoder 生成并交回 `ControlSession`
   验证；失败不推进 phase、不发布 saved journal、不返回 accepted response。
5. 测试不得启动真实 Excel/COM；不伪造真实验收证据，不放宽 lint/断言，不新增依赖。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper
cargo test -p assistant-platform-windows --bin assistant-excel-save-helper
cargo test -p assistant-platform-windows
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings
cargo fmt --all --check
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

期望：helper CLI 固定参数与 shadow-root 校验通过；fake/真实进程测试不启动 Excel 且全绿；
真实 helper binary 成功注入 COM scalar-save runtime 并保持既有 control-only 测试；
`UnavailableScalarSaveExecutor` 兼容路径、receipt/response/journal 与 production gate
均未放宽。

## DoD

- [ ] helper private runtime 共享 runner/workbook/shadow store，并同时实现 open 与 save 端口。
- [ ] CLI/HelperOptions 增加 `--shadow-root` 校验，supervisor 与真实进程夹具统一传递。
- [ ] control identity 漂移/未 open 在 COM 前 typed fail-closed；已解析 payload 正确转为
  TASK-459 request，真实 adapter 与 3 秒 digest/typed receipt JSON 已接线。
- [ ] 真实 helper binary 注入真实 runtime；旧兼容入口仍使用 unavailable executor，production
  surface/真实 Excel 零变化。
- [ ] helper/server/control/supervisor 相关测试、三平台 clippy、fmt、治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 完成。

## 依赖

- TASK-457、TASK-459、TASK-460、TASK-461、TASK-462 均已完成。

<!-- ══ 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上的任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-463 Excel save-helper runtime wiring
【目标】把真实 COM scalar-save adapter 与 shadow store 接入 helper 私有 runtime
【write scope】仅：本卡、helper binary、control/server/handshake/supervisor/tests、platform README、Stage 2、PLAN、README、LEDGER
【铁律】单一共享 runtime；非 canonical、identity 漂移、未 open、路径重叠均在 COM 前 typed fail-closed；不新增依赖/公共 API/schema；不启动真实 Excel/COM/ToolBus
【禁止】真实 Excel 验收、rollback、production recovery registration、ToolBus/tools.json/assembly、改 TASK-459/460/461 语义
【验收】package/workspace 测试、三平台 clippy、fmt、六项治理门禁与 git diff --check 全绿；真实 helper binary 注入真实 runtime
【依赖】TASK-457/459/460/461/462 Done
【疑问】无
```

### 2. 实际改动文件

- `tasks/TASK-463-excel-save-helper-runtime-wiring.md`
- `crates/platform/windows/src/bin/assistant-excel-save-helper.rs`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_server.rs`
- `crates/platform/windows/src/excel_save_helper_handshake_tests.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_binary.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`、`PLAN.md`、`README.md`、`LEDGER.md`

`Cargo.toml`、`Cargo.lock`、依赖、protocol/schema、公共 API、production ToolBus/
`tools.json`、rollback 与 assembly 均未改动；未启动真实 Excel/COM。

### 3. 验收输出摘要

- 新增私有 `ExcelSaveHelperRuntime` 组合口；真实 `WindowsExcelSaveHelperRuntime`
  同时实现 `WritableWorkbookOpen` 与 `ScalarSaveExecutor`，由同一实例持有
  `ExcelComRunner`、`ExcelWorkbookHandle`、mutex、kill-on-close job 与
  `ExcelSaveHelperShadowStore`。`open_writable` 与 scalar-save 共享该实例，不创建第二条
  runner 或第二个 Excel。
- `open_writable` 在 path lease 与任何 COM 前要求原始 workbook path 已 canonical；
  `execute_scalar_save` 先做同样校验，再校验 control `ExcelIdentity` 与 owned handle
  完整一致，随后把 typed payload 转为 TASK-459 request，经 TASK-460 backend 执行，
  使用 3 秒稳定 post-save digest，并以 TASK-461 exact receipt JSON encoder 返回。
  非 canonical 路径、identity 漂移、未 open runtime 都返回 typed `Err`，不推进 phase、
  不发布 saved journal、不返回 accepted response。
- CLI 新增必需 `--shadow-root`：1 KiB、本地绝对路径；服务端与 supervisor 都拒绝 UNC/
  verbatim/`://`、原始点组件或尾随点/空格、映射远程盘，并在 canonicalize 后再次拒绝
  UNC/remote/reparse 目标；journal 与 shadow 以最近存在祖先 + 缺失叶组件的 canonical
  identity 检查相等/父子重叠，shadow store 打开后再复查一次。固定 launch 参数增至 12 项。
- 真实 helper binary 注入真实 runtime；`run_from_cli_with_writable_open`、
  `serve_once_with_writable_open` 与旧 `ControlSession` 兼容入口只保留测试路径并继续
  使用 `UnavailableScalarSaveExecutor`。测试辅助配对器移到 test-only server 区域，
  `excel_save_helper_control.rs` 保持 899 行，低于 900 行硬上限。
- `cargo test -p assistant-platform-windows -- --test-threads=1` 全绿：lib 345 passed /
  8 ignored，helper binary 单测 39，sleeper 2，CDP 12，helper 集成 7，supervisor 集成
  26，handle discipline 7，synthetic input 4，doctest 1；`cargo test --workspace` 全绿。
- workspace、`x86_64-unknown-linux-gnu` 与 `aarch64-apple-darwin` clippy 均通过（仅既有
  `clippy::assert_is_empty` unknown-lint warning）；`cargo fmt --all --check`、
  `git diff --check` 与六项治理门禁全绿，`hygiene` 为 `errors=0`。
- 独立只读复审累计发现并关闭：非 canonical workbook 路径可能晚到 Save 后才被 receipt
  拒绝（P1）；字符串 overlap 可被路径别名绕过（P2）；supervisor shadow-root 校验弱于
  helper（P3）；以及 `\\?\`/内部 `.`/映射网络盘/reparse 到 UNC 的一致性缺口与未 open
  测试未命中 guard（P3）。修复后最终复核 `No findings（P0–P3）`。
- Done evidence：实现 PR #1122（draft → ready）checks 22/22 completed（21 success +
  1 skipped，0 failed；push run `49953219263`、pull_request run `49953252989`），merge
  `d66b3260bd6a0bc1480150fda86da533bbe6eb9d`；post-merge main CI `49955390076`
  success（10 success + 1 skipped，0 failed）。

### 4. DoD 逐条核对

- [x] helper private runtime 共享 runner/workbook/shadow store，并同时实现 open 与 save 端口。
- [x] CLI/HelperOptions 增加 `--shadow-root` 校验，supervisor 与真实进程夹具统一传递。
- [x] control identity 漂移/未 open/非 canonical 路径在 COM 前 typed fail-closed；payload
  正确转为 TASK-459 request，真实 adapter 与 3 秒 digest/typed receipt JSON 已接线。
- [x] 真实 helper binary 注入真实 runtime；旧兼容入口仍使用 unavailable executor，
  production surface/真实 Excel 零变化。
- [x] helper/server/control/supervisor 测试、三平台 clippy、fmt、workspace 测试与六项治理
  门禁全绿。
- [x] PR/CI/merge/post-merge main CI 完成（PR #1122 / merge `d66b326` / main CI
  `49955390076`）。

### 5. 偏差

- 产品/契约偏差：none。复审 P1/P2/P3 均已修复，最终 `No findings`。
- 工具通道偏差：本实现轮主线程 `shell_misuse=35`（34 次 `bash` + 1 次非标准 `shell`
  字段），均由平台/项目 hook 统一落到 PowerShell，未在 Bash 中执行；其余
  `exec_command` 均显式 `powershell`。
- 本卡未启动真实 Excel/COM：真实 `.xlsx` 人类在场验收仍归后续独立卡。

### 6. 更合理做法

- 用组合 trait + 单一 owned runtime，使 open 与 save 在类型层共享同一 runner/
  workbook/shadow，而不是让调用方分别注入两个可能漂移的实现。
- canonical workbook 校验放在 open 和 save 两个入口，并用原始 OsStr 比较避免
  `Path` 组件相等掩盖 `/`/`\\` 拼写差异；配合 receipt 的逐字绑定实现双重 fail-closed。
- shadow root 采用“原始语法/盘符 → canonical target → 再次语法/盘符”两段校验，
  与 shadow store 的本地/空 root 语义一致，同时覆盖 `..`、别名、映射盘与 reparse 目标。
- 测试兼容配对器放在 test-only server 区，真实 runtime 注入口保持在 control 私有层，
  同时满足 900 行硬门禁且不扩大外部 API。

### 7. 遗留问题

- 真实 Excel/COM 行为、重复 save 与人工验收仍需人类在场独立卡执行；本卡只证明私有
  runtime/CLI/supervisor/失败语义与自动化门禁。
- production recovery registration、ToolBus、`tools.json`、rollback 与 assembly 继续
  保持 NO-GO，后续按计划逐卡推进。

### 8. 新增长期记忆

- 无；本卡证据与复审修正记录在任务卡、platform README 与 LEDGER。

### 9. 给审阅者的关注点

- 重点审阅：真实 helper binary 是否只注入一份共享 runtime；非 canonical workbook 路径、
  identity 漂移与未 open 是否都在 COM 前失败；`--shadow-root` 的 raw + canonical
  本地/重叠/远程盘/reparse 拒绝是否无绕过；旧测试兼容入口是否保持 unavailable executor；
  是否未改依赖、公共 API/schema、production surface 或启动真实 Excel。
