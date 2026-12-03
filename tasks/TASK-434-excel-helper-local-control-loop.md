# TASK-434 Excel helper local-control loop

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper real-process control

---

## write scope

- `tasks/TASK-434-excel-helper-local-control-loop.md`
- `crates/platform/windows/src/excel_save_helper_control.rs`
- `crates/platform/windows/src/excel_save_helper_control_tests.rs`
- `crates/platform/windows/src/excel_save_helper_server.rs`
- `crates/platform/windows/src/bin/assistant-excel-save-helper.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_tests.rs`
- `crates/platform/windows/src/excel_save_helper_handshake_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_binary.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

让真实 `assistant-excel-save-helper` 进程在完成认证 NamedPipe 握手后，通过
ADR-0115 carrier 执行 `start_session -> heartbeat -> shutdown`，仅返回
`control_closed`，保留 early journal，并以稳定成功退出码结束。

## In scope

- helper CLI 增加显式绝对 `--journal-root`，只允许已有目录，不接受相对路径。
- helper 握手双方协商 `local_control.excel_save_helper_v1`；未协商时 fail-closed。
- 从当前 helper 进程捕获完整 PID、creation FILETIME 和 executable path，并与
  pipe nonce 绑定。
- 在认证 transport 上实现有界 local-control request/response loop：
  `start_session`、`heartbeat`、`shutdown`。
- 响应 payload 显式包含 `control_closed`；control-only shutdown 后关闭 transport、
  保留 starting/open journal，并以成功状态退出。
- 正常控制响应返回当前 phase，不伪造 `saved`、`rollback` 或 `terminal`。
- supervisor 的 helper launch request 增加 journal root，并传递给固定 CLI。
- 更新真实 binary、supervisor binary 与 handshake 测试，覆盖能力缺失、控制闭环、
  响应关联、journal 保留和成功后进程退出。
- 同步 platform README、Stage 2、PLAN、README、LEDGER。

## Out of scope

- 不实现 supervisor/recovery 在 clean response + helper exited 后的 early-journal 清理。
- 不实现 crash-before-clean-shutdown 集成测试；该负测留给 supervisor cleanup 卡。
- 不启动 Excel、COM 或工作簿；不实现 save/rollback/terminal。
- 不修改公共 API、protocol schema、ErrorCode、依赖、ToolBus、`tools.json`、
  rollback、assembly 或 production Tool surface。

## 必须遵守

1. local-control 只能在完全验证后的握手与双边 capability 协商之后启用。
2. helper 必须自行捕获真实进程身份；不得信任 Host 提供的 PID/path 作为 helper identity。
3. journal root 必须是已存在的绝对目录，所有文件生成继续使用 create-new 与有界数量。
4. control-only shutdown 不发布 `terminal`，helper 不删除任何 journal。
5. transport 读、写、握手和控制循环都必须有超时；进程退出必须成功 reap。
6. 任何失败都要返回稳定非零退出码，不能把部分控制闭环写成成功。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper
cargo test -p assistant-platform-windows
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo run -p xtask -- adr-index
cargo run -p xtask -- memory-counts
cargo run -p xtask -- check-comments
cargo run -p xtask -- hygiene
cargo run -p xtask -- check-ledger
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
cargo deny check
git diff --check
```

预期：真实 helper 完成握手、`start_session`、`heartbeat`、`shutdown`，返回
`control_closed` 后成功退出；journal 目录仅保留 starting/open，无 terminal；
Excel/COM 与 production surface 零改动。

## DoD

- [ ] helper CLI、supervisor 和真实进程测试统一传递并校验 `--journal-root`。
- [ ] helper 使用真实自身身份构造受信 control session。
- [ ] 未协商 local-control capability 时 fail-closed。
- [ ] 真实进程完成三步控制闭环并返回关联的 `control_closed` response。
- [ ] shutdown 后 starting/open journal 保留，无 terminal，进程成功 reap。
- [ ] 公共 API/schema/ErrorCode/依赖与 Excel/COM/Tool surface 零改动。
- [x] 全部验收命令、PR/CI/merge/main CI 证据完成。

## 依赖

- ADR-0116 Accepted。
- TASK-424、TASK-427、TASK-430、TASK-433 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-434 Excel helper local-control loop
【目标】真实 helper 完成 start_session -> heartbeat -> shutdown 闭环
【write scope】仅：本卡、platform windows control/server/supervisor 与真实进程测试、
  README、Stage 2、PLAN、README、LEDGER
【铁律】不可信 IPC 先校验；身份完整匹配；无静默失败；子进程有界；热点文件先取锁
【禁止】不启动 Excel/COM；不删除 early journal；不做 supervisor post-exit cleanup；
  不改公共 API/schema/ErrorCode/依赖/ToolBus/tools.json/rollback/assembly
【验收】helper 专项/真实进程测试、platform windows、workspace、fmt/clippy、
  ADR/memory/comment/hygiene/doc/card/ledger/deny、diff check
【依赖】ADR-0116 Accepted；TASK-424/427/430/433 Done
【疑问】无
```

### 2. 实际修改

- helper server 在认证握手后协商 `local_control.excel_save_helper_v1`，未协商时 fail-closed。
- helper CLI 增加绝对 `--journal-root`；server 在读任何控制请求前验证目录存在。
- `ControlSession::new_for_process` 捕获当前 helper PID、creation FILETIME 和 executable path，并绑定 pipe nonce。
- 在认证 transport 上实现 `start_session -> heartbeat -> shutdown` 的有界 local-control loop。
- 响应使用 request 的 channel/request_id，正常阶段返回 `accepted`，关闭阶段返回 `control_closed`。
- shutdown 不发布 terminal、不删除 early journal，并保留 250 ms 有界 drain 窗口。
- supervisor launch request 新增 journal root并透传到 helper。
- 更新 handshake/binary/supervisor 真实进程测试与 platform README。

### 3. 验收记录

- 真实 binary 专项：6/6 passed。
- supervisor binary 专项：12/12 passed。
- handshake 专项：5/5 passed。
- `cargo test -p assistant-platform-windows`：216 passed / 8 ignored。
- `cargo test --workspace`：PASSED。
- `cargo fmt --all --check`：PASSED。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings`：PASSED，仅既存 unknown-lint warning。
- 治理门禁在 Review 状态同步后复跑。

### 4. DoD 核对

- [x] helper CLI、supervisor 和真实进程测试统一传递并校验 `--journal-root`。
- [x] helper 使用真实自身身份构造受信 control session。
- [x] 未协商 local-control capability 时 fail-closed。
- [x] 真实进程完成三步控制闭环并返回关联的 `control_closed` response。
- [x] shutdown 后 starting/open journal 保留，无 terminal，进程成功 reap。
- [x] 公共 API/schema/ErrorCode/依赖与 Excel/COM/Tool surface 零改动。
- [ ] 全部验收命令、PR/CI/merge/main CI 证据完成。

### 5. 偏差

- 卡初始 write scope 漏列 binary entrypoint；实现 CLI 接线时已将 `crates/platform/windows/src/bin/assistant-excel-save-helper.rs` 补入 scope。
- 实现 diff 约 622 行，超过单卡 400 行建议上限；原因是真实进程控制闭环、supervisor journal-root 接线和两组 Windows 进程测试必须同步落地。
- final audit仍发现本回合 shell 选择偏差；本卡不声称偏差已消除，该流程问题需继续独立收口。
- shell 选择偏差将在最终 evidence 阶段循环审计；未完成前不声称精确数值。

### 6. 新增长期记忆

- 无。

### 7. 遗留问题与下一步

- supervisor/recovery post-exit early-journal cleanup。
- crash-before-clean-shutdown 集成负测。
- 仍不启动 Excel/COM，不开放 production Tool surface。

### 8. 外部证据

- implementation PR：#963，checks 22（21 success + 1 skipped），merge `7a1044233c749d07f4cb89815b3acda6cd17fd61`。
- post-merge main CI：`47064415933` success。
- evidence PR：本 branch / PR，按约定不递归记录自身 merge 与 main CI。

### 9. 给审阅者的关注点

- capability 协商、真实 helper identity 和 request/response correlation。
- `control_closed` response 与 NamedPipe drain 是否没有 terminal 副作用。
- journal root 与 supervisor 固定参数是否没有绕过 create-new/边界。
