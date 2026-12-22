# TASK-474 Excel save-helper production client and supervisor

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / Host helper supervisor and client
- 依赖：ADR-0121 Accepted；TASK-471/TASK-472/TASK-473 Done；ADR-0113/0116/0120 Accepted
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-474-excel-save-helper-production-client.md`
- `crates/platform/windows/src/lib.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_runtime.rs`
- `crates/platform/windows/src/excel_save_helper_client.rs`
- `crates/platform/windows/src/excel_save_helper_client_config.rs`
- `crates/platform/windows/src/excel_save_helper_client_control.rs`
- `crates/platform/windows/src/excel_save_helper_client_payload.rs`
- `crates/platform/windows/src/excel_save_helper_client_receipt.rs`
- `crates/platform/windows/src/excel_save_helper_client_support.rs`
- `crates/platform/windows/src/excel_save_helper_client_tests.rs`
- `crates/platform/windows/src/excel_save_helper_client_validation.rs`
- `crates/platform/windows/tests/excel_save_helper_client_binary.rs`
- `crates/platform/windows/tests/support/excel_save_helper_recovery_test_runtime.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 ADR-0121 D5 / D9 第 2 步前半，把现有 test-only supervisor 收敛为
production-private、doc-hidden 的 `ExcelSaveHelperClient`：显式配置 helper/host
image、journal/shadow roots 和 timeout，固定 launch CLI，使用 CSPRNG pipe/token，
捕获完整 helper 身份，严格校验每个 correlated response，并保证失败与 Drop 路径
有界终止/reap 自己的 helper。

## In scope

- 将 `excel_save_helper_supervisor` 的提升为 library-private production module，保留
  现有 `HelperLaunchRequest`、`HelperLaunchRoots`、`ProcessIdentity`、
  `SupervisedHelper` 与 `launch_helper` 作为唯一 launch/身份实现。
- 仅保留 test-only 旧 PowerShell recovery termination helper 在 `cfg(test)` 下；生产
  Host/client 编译面不包含 shell、PowerShell 或交互式控制台路径。
- 新增 `ExcelSaveHelperConfig::{new,...}`：显式 helper executable、host image、
  journal root、shadow root、100..=30000 ms timeout；验证 canonical 本地路径、
  真实 PE image、目录形态、非 reparse、仓库外、roots disjoint。
- 新增 production-private、doc-hidden `ExcelSaveHelperClient`，支持
  `start_session`、`open_writable`、`execute_scalar_save`、`rollback`、
  `finalize_saved`、`heartbeat`、`close`、`shutdown`。
- 每会话生成 CSPRNG pipe nonce 与 1..=128-byte token；token 只进 child environment，
  不进入命令行、日志、journal 或错误文本；stdio 全 null；固定 12 参数 CLI；
  Windows child 使用 `CREATE_NO_WINDOW`。
- 进程内全 Host 同时最多一个 active writable helper；启动 helper 前拒绝第二路。
- 每个 request 使用唯一 request id、100..=30000 ms 本地 timeout 与未来 UTC
  deadline；默认普通请求 30 秒、heartbeat 5 秒；同一时刻最多一个 in-flight。
- 响应必须通过 channel/request-id correlation、operation/phase、closed field set、
  helper 身份存活复核、open Excel identity 与 save receipt 基本同源校验；任何漂移
  typed fail-closed，不自动重试到第二个 helper/pipe。
- 任何 spawn 后失败、协议错误或 Drop 路径都终止整棵 helper tree 并 reap，不按裸 PID
  重新解析，不触碰用户 Excel。
- 新增真实 helper 二进制集成测试：不调用 COM/Excel，只覆盖
  `start_session -> heartbeat -> shutdown(control_closed)`、active-helper 互斥和进程回收。
- 更新 `crates/platform/windows/README.md` 与 Stage 2/PLAN/README/LEDGER。

## Out of scope

- 不实现 recovery provider v2 family 解析、saved receipt/shadow 清理矩阵或显式
  `shadow_root` 注入；该部分归随后 TASK-475。
- 不实现 agent-core private writable session registry、两个 Tool handler、Runtime L1
  anchor 绑定或 task-end 调用顺序。
- 不填写 `adapters/com.microsoft.excel/tools/tools.json` 或 `rollback/recipes.json`，
  不注册 ToolBus，不改 production assembly。
- 不改 `Cargo.toml`、`Cargo.lock`、依赖、`assistant-platform-api` trait、protocol
  schema、ErrorCode 或公共 Tool schema。
- 不启动真实 Excel/COM/GUI，不做人类在场验收。

## 必须遵守

1. 所有命令显式 PowerShell；热点文档写前 guard acquire、写完立即 release。
2. 无静默失败；所有失败返回既有的 typed `PlatformError`，保留 primary error 与 cleanup
   合并诊断，不用默认值或成功降级。
3. 不得放宽既有 supervisor/recovery 断言；新增测试必须同时覆盖正向与漂移/超时/互斥。
4. 不新增依赖、`#[allow]`、公共 API、schema 或 `ErrorCode`；只允许 doc-hidden 的
   Windows concrete client 类型，供后续 composition root 显式注入。
5. token 不可进入调试输出、错误、journal、命令行；测试只检查长度和存在性，不打印值。
6. 客户端的 Drop 只终止/reap 自己拥有的 helper tree；不依据未知 Excel 状态做猜测。

## 验收命令

```powershell
cargo fmt --all --check
cargo test -p assistant-platform-windows --lib save_helper_client
cargo test -p assistant-platform-windows --lib save_helper_supervisor
cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary
cargo test -p assistant-platform-windows --test excel_save_helper_client_binary
cargo test -p assistant-platform-windows --test excel_save_helper_binary
cargo test --workspace --no-run
cargo clippy -p assistant-platform-windows --all-targets -- -D warnings
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

预期：配置/协议/身份/互斥/超时/Drop 正负测试与既有 supervisor binary 测试全绿；
真实 client 只走 control-only helper 路径且最终 helper 退出；production Excel/COM、
recovery provider、ToolBus、`tools.json` 与 assembly 仍关闭。

## DoD

- [ ] supervisor 作为 library-private production module 可复用，生产编译路径不含
      PowerShell/recovery legacy helper。
- [ ] `ExcelSaveHelperConfig` 显式校验本地 canonical 路径、真实 PE、非 reparse、
      仓库外、disjoint roots 与 100..=30000 ms timeout。
- [ ] `ExcelSaveHelperClient` 固定 CLI、CSPRNG pipe/token、stdio null、完整 helper
      identity 捕获、全局单 active helper、单 in-flight request 与默认 timeout 生效。
- [ ] 全部 lifecycle 请求/响应按 exact shape、correlation、phase、helper identity
      与 receipt/open identity 绑定验证；漂移均 typed fail-closed。
- [ ] spawn 后任意失败与 Drop 均有界终止整棵 helper tree 并 reap，不按裸 PID 触碰
      其他进程或 Excel。
- [ ] 真实 helper binary 集成测试覆盖 control-only 会话、第二路启动在 spawn 前拒绝
      与最终无 helper 残留，且不启动真实 Excel/COM。
- [ ] README/Stage 2/PLAN/README/LEDGER 同步；production surface 与 recovery v2
      矩阵继续由后续卡保持关闭。
- [ ] 本地门禁、PR/CI/merge/main CI 证据完成，无依赖、公共 API/schema 或 ErrorCode 改动。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-474 Excel save-helper production client and supervisor
【目标】实现 ADR-0121 D5/D9-2 前半的生产私有 helper supervisor/client
【write scope】仅：supervisor/client 私有模块与测试、平台 README、Stage 2/PLAN/README/LEDGER
【铁律】契约先行；输入校验；无静默失败；资源有界且子进程必回收；不改公共 API/schema/依赖
【禁止】不接 recovery v2 矩阵/Host registry/ToolBus/tools.json/assembly；不启动真实 Excel/COM
【验收】fmt、client/supervisor 单测与 binary 集成、workspace no-run、clippy、治理门禁
【依赖】ADR-0121 Accepted；TASK-471/TASK-472/TASK-473 Done
【疑问】无；按 D9 第 2 步拆分为 TASK-474（client/supervisor）与随后 TASK-475（recovery v2）
```

### 2. 实际改动文件

全部改动均在本卡 write scope 内：

- `crates/platform/windows/src/lib.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor.rs`
- `crates/platform/windows/src/excel_save_helper_supervisor_tests.rs`
- `crates/platform/windows/src/excel_save_helper_recovery_runtime.rs`
- `crates/platform/windows/src/excel_save_helper_client.rs`
- `crates/platform/windows/src/excel_save_helper_client_config.rs`
- `crates/platform/windows/src/excel_save_helper_client_control.rs`
- `crates/platform/windows/src/excel_save_helper_client_payload.rs`
- `crates/platform/windows/src/excel_save_helper_client_receipt.rs`
- `crates/platform/windows/src/excel_save_helper_client_support.rs`
- `crates/platform/windows/src/excel_save_helper_client_validation.rs`
- `crates/platform/windows/src/excel_save_helper_client_tests.rs`
- `crates/platform/windows/tests/excel_save_helper_client_binary.rs`
- `crates/platform/windows/tests/support/excel_save_helper_recovery_test_runtime.rs`
- `crates/platform/windows/tests/excel_save_helper_supervisor_binary.rs`
- `crates/platform/windows/README.md`
- `tasks/TASK-474-excel-save-helper-production-client.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

### 3. 验收输出摘要

- `cargo fmt --all --check` → exit 0。
- `cargo test -p assistant-platform-windows --lib save_helper` → `202 passed; 0 failed; 0 ignored`。
- `cargo test -p assistant-platform-windows --lib save_helper_client` → `12 passed; 0 failed`。
- `cargo test -p assistant-platform-windows --test excel_save_helper_client_binary -- --test-threads=1`
  → `3 passed; 0 failed`（真实 helper；仅 control-only，无 Excel/COM）。
- `cargo test -p assistant-platform-windows --test excel_save_helper_supervisor_binary -- --test-threads=1`
  → `30 passed; 0 failed`。
- `cargo test -p assistant-platform-windows --test excel_save_helper_binary -- --test-threads=1`
  → `7 passed; 0 failed`。
- `cargo test -p assistant-platform-windows --test handle_discipline` → `7 passed; 0 failed`。
- `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance`
  → `4 passed; 0 failed; 2 ignored`（既有真实 Excel/COM 人类在场项保持 ignored）。
- `cargo test --workspace --no-run` → exit 0。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；
  仅有仓库既有的 `unknown_lints` 名称提示，无任务代码告警。
- `cargo run -q -p xtask -- hygiene` → `scanned=617 errors=0 warnings=329 PASSED`。
- `cargo run -q -p xtask -- check-comments` → `scanned=617 errors=0 warnings=80 PASSED`。
- `cargo run -q -p xtask -- card-check` → PASSED。
- `cargo run -q -p xtask -- docscan` → `scanned=888 errors=0 warnings=183 PASSED`。
- `cargo run -q -p xtask -- refscan` → `scanned=1551 errors=0 warnings=0 PASSED`。
- `cargo run -q -p xtask -- check-ledger` → `0 error(s), 0 warning(s) PASSED`。
- `git diff --check` → exit 0。

### 4. DoD 逐条核对

- [x] supervisor 收敛为 library-private production module；生产编译面不再包含
  PowerShell/recovery legacy helper，旧测试 helper 与 recovery parser 复用
  `excel_save_helper_recovery_runtime`。
- [x] `ExcelSaveHelperConfig` 显式校验 canonical 本地 PE、已存在非 reparse/仓库外
  roots、roots disjoint、workbook/root 分离与 100..=30000 ms timeout。
- [x] `ExcelSaveHelperClient` 固定 12 参数 CLI、CSPRNG pipe/token、stdio null、
  `CREATE_NO_WINDOW`、完整 helper identity、进程级单 active helper、单 in-flight
  request 与 30s/5s deadline 上限生效。
- [x] 请求/响应覆盖 exact field set、correlation、phase/operation、helper identity
  存活复核、open Excel identity、receipt 的 id/path/scalar/shadow/fingerprint/A1 range
  绑定；漂移均 typed fail-closed。
- [x] spawn 后任意失败与 Drop 均终止并 reap 自有 helper tree；不按裸 PID 重新解析，
  不触碰未由本 helper 拥有的 Excel。
- [x] 真实 helper 集成测试覆盖 control-only 会话、第二路在 spawn 前拒绝和 Drop 回收；
  测试不启动真实 Excel/COM。
- [x] 平台 README、Stage 2、PLAN、README、LEDGER 已同步；recovery provider v2/D8 矩阵、
  Host registry、ToolBus、`tools.json`、rollback recipe、assembly 与真实 Excel/COM
  继续保持关闭。
- [x] 实现 PR / CI / merge / post-merge main CI 证据完成（由独立 Done evidence
  backfill 卡回填）。

### 5. 偏差

无契约或范围偏差。实现中为满足 900 行硬上限，将 client/config/payload/receipt/
support/validation/control 拆分到独立私有模块；同时去除了 supervisor 与
`excel_save_helper_recovery_runtime` 对同一 recovery parser 文件的重复 `mod` 加载，
改为复用 production runtime，仅在集成测试内提供最小自包含包装。

过程偏差：只读探索阶段有若干次 `exec_command` 意外使用了 `shell=bash`，未执行任何
文件写入；所有代码/文档编辑、构建测试、治理门禁与后续 PR/CI 操作均使用显式
PowerShell。

### 6. 更合理做法

- 将 1200+ 行初始实现按配置、wire payload、receipt 校验、transport/control 与
  client lifecycle 拆分，生产模块均低于 900 行硬上限，核心 transport/config/
  payload/receipt 模块低于 600 行软上限。
- 复用既有 `HelperLaunchRequest`/`launch_helper`/`SupervisedHelper`，不重写一次
  launch/identity/reap 路径。
- 以真实 `assistant-excel-save-helper` 的 control-only 会话验证 client，不启动 Excel/COM，
  保持本卡与后续 TASK-475/recovery 及 Host 接线边界清晰。

### 7. 遗留问题

- TASK-475：Windows recovery provider v2 family parser、saved receipt/shadow 校验与
  ADR-0121 D8 清理矩阵。
- D9 后续：agent-core private writable registry/handlers、Runtime L1 anchor 绑定、
  当前 wired runtime 真实 Excel crash/hang 验收、T2.1 production elevation，最后才是
  `tools.json`/rollback recipe/ToolBus/assembly。

### 8. 新增长期记忆

无；所有约束都由 ADR-0121/spec、模块文档、测试与平台 README 固化。

### 9. 给审阅者的关注点

- `ExcelSaveHelperConfig` 的 repository-external 判定使用编译期 workspace root，
  canonical/非 reparse/本地驱动/PE 校验失败均 fail-closed；确认这与后续 composition root
  路径约束一致。
- `ExcelSaveHelperClient::start_session` 在 spawn 前取得进程级 permit；失败/Drop 路径
  终止并 reap helper，且 `shutdown` 在 deadline 内等待 exit 后才释放 permit。
- `excel_save_helper_client_receipt.rs` 对 A1/named-range receipt 的地址、worksheet/
  scope、metrics、fingerprint 与请求绑定均做 exact 校验；`recovery` v2 仍由 TASK-475 补齐。

### 10. Done evidence（2026-12-22）

- 实现 PR：#1168（`codex/task-474-excel-save-helper-production-client`），head
  `a55028b285b0d8c9d40263ac070f5963c4d81e4f`；checks 11/11 success（CI run
  `50969886025`）。
- Merge：`371c05da0f31c469190a2787b5218fd00f91aeb5`（`2026-12-22T04:24:55Z`）。
- Post-merge main CI：run `50971777554` success（10 success + 1 skipped，
  0 pending / 0 failed）。
- Done evidence 回填分支：`codex/task-474-done-evidence`，仅同步本卡、
  `plans/stage-2-excel.md`、`PLAN.md`、`README.md` 与 `LEDGER.md`，不改实现、依赖或公共契约。
- 回填树本地门禁：`cargo fmt --all --check`、`cargo clippy -p assistant-platform-windows
  --all-targets -- -D warnings`（exit 0，仅既有 `unknown_lints` 提示）、lib `save_helper`
  202 passed、lib `save_helper_client` 12 passed、client binary 3 passed、supervisor
  binary 30 passed、`handle_discipline` 7 passed、`hygiene` scanned=618/errors=0/warnings=331、
  `check-comments` scanned=618/errors=0/warnings=80、`card-check` scanned=377/errors=0/warnings=792、
  `docscan` scanned=888/errors=0/warnings=183、`refscan` scanned=1552/errors=0/warnings=0、
  `check-ledger` 0 error/0 warning、`git diff --check` exit 0。
