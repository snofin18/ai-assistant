# TASK-425 Excel T2.2 helper Host launch and recovery supervisor

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper Host integration

---

## write scope

- `tasks/TASK-425-excel-save-helper-host-supervisor.md`
- `crates/platform/windows/src/excel_save_helper_supervisor.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery_tests.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/src/lib.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`
- `docs/automations/2026-11-30-round-1.md`
- `docs/automations/2026-11-30-round-2.md`

## 目标

基于 ADR-0113、TASK-422、TASK-423 与 TASK-424，补齐 Host 侧 helper 启动、受信进程身份捕获、
有界退出等待和 journal recovery 决策；用真实 helper 子进程验证启动/握手/回收，但不启动 Excel/COM。

## In scope

- 新增 `#[cfg(all(test, windows))]` 私有 supervisor 模块，复用 `excel_process` 的 PID、creation FILETIME、
  executable path 完整身份探针。
- Host 启动请求仅接受固定 helper executable、本地 pipe 名、token 环境变量名、Host image 和 100..=30000 ms
  超时；token 只通过子进程环境传入，不进入命令行、日志或 journal。
- helper spawn 后必须有界捕获身份；启动后探测失败、身份缺失或超时必须终止并 `wait()` reap。
- `SupervisedHelper` 的显式等待和 `Drop` 失败路径都必须回收子进程，close 失败返回可验证错误。
- 新增 recovery journal 解析：schema、task/session、helper identity、Excel identity、phase、created/deadline
  exact-field 且硬有界；重复键、未知字段、非法 phase、路径/identity 漂移均 fail-closed。
- recovery 决策矩阵覆盖 helper live、helper exited + Excel live、helper/Excel absent、identity mismatch、
  access denial 与 deadline expired；只有完整 helper/Excel identity 匹配时才允许对应回收动作。
- 真实 `assistant-excel-save-helper` binary 集成测试覆盖启动、`assistant-ipc` 握手、完整 identity、
  accept timeout 和进程收敛；测试进程必须由 RAII 回收。
- 追加更正 `2026-11-30-round-1.md` 缺失的 `机制：automation` 声明，并新增本轮
  `2026-11-30-round-2.md` 真实运行记录。
- 同步 Windows crate README、Stage 2、PLAN、README 与 LEDGER。

## Out of scope

- 不把 supervisor 接入 production Host runtime、production control loop 或 task-end caller。
- 不启动 Excel、不调用 COM、不执行 open/save/rollback/readback、不操作工作簿或 GUI。
- 不修改 `assistant-ipc`、`assistant-platform-api`、protocol schema、ErrorCode、公共 API 或 Cargo 依赖。
- 不开放 ToolBus、`tools.json`、rollback recipe 或 assembly；不新增模型可见 `excel.*` Tool。
- 不以 unit/fake 证据冒充真实 Host/helper crash acceptance；真实 crash/COM save 仍待后续人类在场卡。

## 必须遵守

1. 所有 helper 启动参数、pipe、token env、Host image、journal 与身份字段先校验后使用。
2. PID 单独不构成所有权；回收决策必须同时匹配 start time 与 executable path。
3. 任何 spawn 后探测失败都必须在返回错误前终止并 reap；不得依赖调用方 Drop。
4. journal 读入必须 exact-field、有界、拒绝重复键与未知 phase；过期或 identity 不完整时不得 kill。
5. helper 仍存活时不得清理 Excel；helper 已退出且 Excel identity 完整匹配时才允许 Excel 回收动作。
6. 本卡保持 test-only；production Tool surface、schema 与依赖零变化。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_supervisor
cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary
cargo test -p assistant-platform-windows --lib
cargo test --workspace
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings
cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings
cargo test -p assistant-core arch::
cargo run -p xtask -- verify-schemas
cargo run -p xtask -- codegen --check
cargo run -p xtask -- check-migrations
cargo run -p xtask -- check-comments
cargo run -p xtask -- check-ledger
cargo run -p xtask -- hygiene
cargo run -p xtask -- memory-counts
cargo run -p xtask -- adr-index
cargo run -p xtask -- docscan
cargo run -p xtask -- card-check
cargo run -p xtask -- refscan
cargo run -p xtask -- replay --suite core
cargo deny check
cargo llvm-cov --workspace --fail-under-lines 75
git diff --check
```

## DoD

- [ ] Host 启动请求与真实 helper binary 覆盖完整 identity、握手、timeout 和回收。
- [ ] 启动后探测失败/超时路径在返回错误前终止并 reap。
- [ ] recovery journal exact-field、有界解析与 identity/phase/deadline 漂移均 fail-closed。
- [ ] helper/Excel recovery 决策矩阵不按裸 PID kill，helper live 时不清理 Excel。
- [ ] 不启动 Excel/COM/GUI；public API、protocol schema、ErrorCode、依赖和生产 surface 零变化。
- [ ] 专项、workspace/doctest、fmt、clippy、跨目标 clippy、xtask 治理门禁、deny、coverage 与 UI 门禁通过。
- [x] PR/CI/merge/main CI 证据完成，round 1 机制声明更正且 round 2 文件可被机器计数。

<!-- ══ 分界线：以上是卡片正文，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上任何正文行 = 漂移触发器 ⑤；
     状态行仅按 ADR-0083 与产生该状态的提交同批更新。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-425 Excel T2.2 helper Host launch/recovery supervisor
【目标】补齐 Host 侧 helper 启动、完整身份、bounded reap 与 journal recovery 判定，保持 test-only
【write scope】仅本卡、Windows supervisor/recovery/tests、binary test、README、Stage 2、PLAN、README、LEDGER、round 1/2
【铁律】输入先校验；无静默失败；进程与 journal 硬有界；只按完整 identity 回收；public surface 零扩大
【禁止】不启动 Excel/COM/GUI；不接 production Host/control loop；不改 schema/API/依赖/ToolBus/tools.json/rollback/assembly
【验收】专项 + 真实 binary + workspace/doctest + fmt/clippy + 跨目标 clippy + xtask 门禁 + deny + coverage + UI
【依赖】ADR-0113 Accepted；TASK-422 / 423 / 424 Done
【疑问】无
```

### 2. 实际改动文件

- `crates/platform/windows/src/excel_save_helper_supervisor.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_tests.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_recovery_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `docs/automations/2026-11-30-round-1.md`
- `docs/automations/2026-11-30-round-2.md`
- `PLAN.md`、`README.md`、`LEDGER.md`（收口证据批次）

`lib.rs` 不需要最终改动：supervisor 仅由真实 binary integration target
通过 `#[path]` 编译，避免把 test-only 模块错误暴露为 crate API。

### 3. 验收输出摘要

- `cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary`：
  PASSED，11 passed / 0 failed；其中真实 helper 启动 + `assistant-ipc` 握手、2 秒 accept timeout、
  显式 termination、完整 identity 与 journal 边界均通过。
- `cargo test -p assistant-platform-windows --lib`：
  PASSED，212 passed / 0 failed / 8 ignored。
- `cargo test --workspace`：PASSED，workspace tests + doctests 全绿。
- `cargo llvm-cov --workspace --fail-under-lines 75`：PASSED，workspace line coverage 77.88%。
- `cargo fmt --all --check`：PASSED。
- `cargo clippy --all-targets -- -D warnings`：PASSED；仅保留仓库既有
  `clippy::assert_is_empty` unknown-lint warning。
- `cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings`：
  PASSED。
- `cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings`：
  PASSED。
- `cargo deny check`：PASSED，advisories / bans / licenses / sources 全绿。
- `verify-schemas`、`codegen --check`、`check-migrations`、`check-ledger`、`hygiene`、
  `memory-counts`、`adr-index`、`docscan`、`card-check`、`refscan`、`check-comments`、
  `replay --suite core`：全部 exit 0 / verdict PASSED。
- desktop-ui `pnpm lint`、`pnpm typecheck`、`pnpm test`：PASSED，Node 90 passed，Vitest 5 passed。
- `git diff --check`：PASSED。
- 实现 PR #915 checks 11/11 success；merge `b13b74de94d38b1407d960271557e7b459de6054`；
  post-merge main CI `46454516318` success。
- 证据回填 PR #916 checks 11/11 success；merge
  `1c458dfbacf06c63be0d76e5288eeb7c6025be25`；post-merge main CI
  `46465693659` success。

### 4. DoD 逐条核对

- [x] Host 启动请求与真实 helper binary 覆盖完整 identity、握手、timeout 和回收。
- [x] 启动后探测失败/超时路径在返回错误前终止并 reap。
- [x] recovery journal exact-field、有界解析与 identity/phase/deadline 漂移均 fail-closed。
- [x] helper/Excel recovery 决策矩阵不按裸 PID kill，helper live 时不清理 Excel。
- [x] 不启动 Excel/COM/GUI；public API、protocol schema、ErrorCode、依赖和生产 surface 零变化。
- [x] 专项、workspace/doctest、fmt、clippy、跨目标 clippy、xtask 治理门禁、deny、coverage 与 UI 门禁通过。
- [ ] PR/CI/merge/main CI 证据完成，round 1 机制声明更正且 round 2 文件可被机器计数。

### 5. 偏差

- 初版 supervisor 单文件 768 行，虽低于 CI 900 行硬门禁，但超过仓库 600 行写作闸值；
  已机械拆为 435 行 launch 与 358 行 recovery 模块，行为不变。
- 单卡 staged diff 为 10 files / 1553 insertions。用户本轮明确指定“补齐 Host
  launch/recovery integration”，因此保留 launch、真实 binary integration 与 recovery
  journal 决策为一个连续 test-only 切片；未借此扩大 production surface。
- 本轮最终 rollout 审计为 `bash=53`、`cmd=0`、`missing=0`；此前 `bash=46`
  是 correction 合并后的中间值，已由 round 2 与 LEDGER 的 automation closeout
  更正取代。

### 6. 更合理做法

- 将 launch 和 recovery 分文件后，真实进程生命周期与 journal 读取可独立审阅；
  后续 production Host 接入时应继续复用这两个私有边界，而不是把 file/process 逻辑塞回 binary。

### 7. 遗留问题

- supervisor 仍是 test-only，不接 production Host runtime、task-end caller 或 control loop。
- 真实 Host crash / helper crash / COM save / rollback 仍未执行，production surface 继续 NO-GO。

### 8. 新增长期记忆

- 无（本卡结论已写入 Windows crate README 与 round 2）。

### 9. 给审阅者的关注点

- 检查 `launch_helper` 后验身份失败和 `Drop` 路径是否都能终止整树并 reap。
- 检查 `decide_recovery_action` 是否在 helper live 时绝不清理 Excel，并对权限/身份漂移返回 incident。
- 检查 integration target 仅 test-only 编译 supervisor，没有新增 public API、schema、依赖或 production 注册。
