# TASK-423 Excel T2.2 helper process handshake

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper process + IPC

---

## write scope

- `tasks/TASK-423-excel-helper-ipc-handshake.md`
- `crates/platform/windows/Cargo.toml`
- `Cargo.lock`
- `crates/platform/windows/src/bin/assistant-excel-save-helper.rs`
- `crates/platform/windows/src/excel_save_helper_server.rs`
- `crates/platform/windows/src/excel_save_helper_handshake_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_binary.rs`
- `crates/platform/windows/src/lib.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

新增一个不接触 Excel/COM 的独立 helper 可执行文件，通过既有 `assistant-ipc`
NamedPipe、framing、token 和常数时间认证完成真实 Host/helper 握手，并验证 helper
完整进程身份与错误路径收敛。

## In scope

- 在 `assistant-platform-windows` 内声明 Windows helper binary；非 Windows 目标只提供
  明确失败入口，不引入平台外能力。
- helper 仅接受有界参数：pipe 名、token 环境变量名、允许的 Host image path、timeout。
- helper 只创建一个本机 NamedPipe 服务端，接受一次真实连接；以客户端 PID 查询
  image path 并白名单校验后才进入握手。
- 握手复用 `assistant-ipc` 的 `NamedPipeTransport`、`server_handshake`、
  `client_handshake`、固定 frame、CRC32、协议版本和 token 校验。
- 真实子进程测试捕获并断言 helper PID、creation FILETIME、executable path；成功路径
  完成握手后显式退出并 reap。
- 负向覆盖：错误 Host image、错误 token、非法/超限参数、连接失败和子进程非零退出。
- 同步 Windows README、Stage 2、PLAN、README 与 LEDGER。

## Out of scope

- 不实现 helper 控制消息 kind、状态机、请求 payload、journal 写入或 recovery supervisor。
- 不启动 Excel、不创建 COM、不读写工作簿、不打开文件 shadow、不执行 save/rollback。
- 不修改 `assistant-ipc` 公共类型/API、`assistant-platform-api`、protocol schema、
  ErrorCode、`tools.json`、ToolBus、rollback recipe 或 assembly。
- 不把本卡 handshake skeleton 宣称为 production save helper 已实现。

## 必须遵守

1. helper binary 不是通用 command runner；只解析固定 CLI 参数并执行一次握手服务。
2. token 只从显式环境变量读取，不打印、不写日志、不进入错误消息。
3. Host image 白名单必须在 token 握手之前校验，失败不得进入消息流。
4. pipe 名必须保持单路径组件、长度有界、拒绝 UNC/远程形态。
5. 子进程失败必须显式退出并被父测试/调用方 wait reap，不允许悬挂。
6. 不新增第三方依赖，不改既有公共 API/schema，不加 `#[allow]` 或 `unsafe`。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_handshake
cargo test -p assistant-platform-windows --test excel_save_helper_binary
cargo check -p assistant-platform-windows --bin assistant-excel-save-helper
cargo test -p assistant-platform-windows --lib
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo run -p xtask -- check-comments
cargo run -p xtask -- check-ledger
cargo run -p xtask -- hygiene
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
git diff --check
```

## DoD

- [x] helper binary 仅创建 NamedPipe 并完成真实 `assistant-ipc` 认证握手。
- [x] Host image、token、pipe name、token-env 与 timeout 边界负向测试通过。
- [x] 子进程 PID、creation FILETIME、executable path 完整捕获，成功/失败均被 reap。
- [x] 非 Windows 目标明确失败，不引入隐藏平台能力。
- [x] 不实现控制消息/COM/journal save；production Tool surface 仍为空。
- [x] PR/CI/merge/main CI 证据完成。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-423 Excel T2.2 helper process handshake
【目标】用独立 helper 进程通过既有 assistant-ipc 完成真实 NamedPipe 认证握手和进程身份校验
【write scope】仅本卡、Windows crate Cargo/lock、helper bin/server、真实握手测试、Windows README、Stage 2、PLAN、README、LEDGER
【铁律】无静默失败；复用唯一 IPC framing；完整进程身份；不扩 production Tool surface
【禁止】不实现控制消息状态机、COM/Excel、journal 写入、ToolBus/tools.json/rollback/assembly
【验收】helper 握手真实进程用例 + Windows lib/workspace + fmt/clippy + xtask 门禁
【依赖】ADR-0113 Accepted；TASK-422 Done；既有 crates/ipc
【疑问】无
```

### 2. 实际修改

- `Cargo.toml` / `Cargo.lock`：Windows platform 新增既有 workspace crate
  `assistant-ipc` 依赖，未新增第三方依赖。
- 新增 `assistant-excel-save-helper` binary；Windows 只调用私有 handshake server，
  非 Windows 固定退出 78。
- 新增私有 `excel_save_helper_server`：固定 CLI、单 pipe 组件、token env 名、
  absolute Host image path、100..=30000 ms timeout，复用 `NamedPipeTransport`、
  `server_handshake`、协议版本和 token 校验。
- helper 在 token 握手前通过 NamedPipe 客户端 PID 查询 image path 并白名单匹配；
  不输出 token，不实现控制消息、COM、Excel、journal 或 save。
- 新增 5 个库内真实进程用例（成功、错误 Host、错误 token、参数边界、child
  entrypoint）和 6 个实际 binary 用例（成功握手、错误 Host、错误 token、accept
  timeout、未知参数、缺失 token env）。
- 成功路径使用既有 `process_identity` 捕获 helper 的 PID、creation FILETIME 和
  executable path；实际 binary 成功路径另行通过 PowerShell `Get-Process` 的
  `ToFileTimeUtc()`/`Path` 捕获同一三元组，避免只验证 test harness。错误 Host/token
  精确断言退出码 4/5，accept timeout 断言 5，所有路径均由测试 guard reap。

### 3. 验收记录

- `cargo test -p assistant-platform-windows excel_save_helper_handshake`：
  PASSED，5 passed / 0 failed。
- `cargo test -p assistant-platform-windows --test excel_save_helper_binary`：
  PASSED，6 passed / 0 failed。
- `cargo check -p assistant-platform-windows --bin assistant-excel-save-helper`：
  PASSED。
- `cargo test -p assistant-platform-windows --lib`：
  PASSED，206 passed / 0 failed / 8 ignored。
- `cargo test --workspace`：PASSED；workspace tests 与 doctests 全绿。
- `cargo fmt --all --check`：PASSED。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings`：
  PASSED；仅保留既有 unknown-lint warning。
- `cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows
  --all-targets -- -D warnings`：PASSED。
- `cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows
  --all-targets -- -D warnings`：PASSED。
- `cargo clippy --all-targets -- -D warnings`：PASSED；仅保留既有 unknown-lint
  warning。
- `cargo run -p xtask -- check-comments`：PASSED，0 error；保留 78 个既有 warning。
- `cargo run -p xtask -- hygiene`：PASSED；helper 新文件无新增 hygiene warning。

### 4. DoD 核对

- [x] helper binary 仅创建 NamedPipe 并完成真实 `assistant-ipc` 认证握手。
- [x] Host image、token、pipe name、token-env 与 timeout 边界负向测试通过。
- [x] 子进程 PID、creation FILETIME、executable path 完整捕获，成功/失败均被 reap。
- [x] 非 Windows 目标明确失败，不引入隐藏平台能力。
- [x] 不实现控制消息/COM/journal save；production Tool surface 仍为空。
- [x] PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 初版 `parse_arguments` 被 hygiene 估算为圈复杂度 22；已拆为
  `parse_argument` / `apply_argument`，helper 新文件不再产生 hygiene warning。
- 独立 review 发现 2 个 P2：实际 binary 缺少完整身份证据，以及负向矩阵/退出码
  覆盖不足。已补实际 binary 的 PID/creation FILETIME/path 断言、10 组参数边界、
  错误 Host/token 的 4/5 退出码与无客户端 accept timeout 的 5 退出码。
  二次独立 review 最终 **no P0-P2**。

### 6. 新增长期记忆

无。

### 7. 遗留问题与下一步

- 下一张卡才定义 helper 控制消息 envelope、start-session 身份绑定、phase/journal
  写入与 Host 启动/回收调用方；本卡只证明独立进程、pipe 和认证握手。

### 8. 外部证据

- PR #905 checks 22（21 success + 1 skipped）；merge
  `9a719f8bf2f1829c46d3af47e42d6e2925351802`；post-merge main CI
  `46377225721` success。

### 9. 给审阅者的关注点

- 核对 peer image 白名单发生在 `server_handshake` 之前。
- 核对 token 不进入错误、日志或输出。
- 核对成功/失败子进程都被显式 wait/reap，且 production Tool surface 仍为空。
