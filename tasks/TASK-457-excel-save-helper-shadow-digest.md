# TASK-457 Excel save-helper shadow and file digest evidence

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / helper shadow + file digest

---

## write scope

- `tasks/TASK-457-excel-save-helper-shadow-digest.md`
- `crates/platform/windows/src/excel_save_helper_shadow.rs`
- `crates/platform/windows/src/excel_save_helper_shadow_digest.rs`
- `crates/platform/windows/src/excel_save_helper_shadow_files.rs`
- `crates/platform/windows/src/excel_save_helper_shadow_digest_tests.rs`
- `crates/platform/windows/src/excel_save_helper_shadow_tests.rs`
- `crates/platform/windows/src/lib.rs`
- `crates/platform/windows/src/digest.rs`
- `crates/platform/windows/README.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

按 Accepted ADR-0120，为 save-helper 提供 doc-hidden 的文件影子与文件摘要基础设施：
在 helper 显式 root 下捕获有界 pre-save 影子副本，计算真实文件 `pre_file_sha256`，回读并
确认 `shadow_file_sha256 == pre_file_sha256`，并提供最多 3 秒、连续两次一致的稳定
post-save 文件摘要读取。本卡不执行 COM 写入、Save 或 receipt 发布。

## In scope

- 在 `digest.rs` 增加字节输入的 `sha256:<64 lowercase hex>` 纯函数，供文件摘要复用。
- 新增 `#[doc(hidden)]` save-helper shadow 模块：
  - `ExcelSaveHelperShadowStore::open` 只接受本地绝对、helper 显式 root；
    缺失 root 仅从已存在父目录单层创建；已存在 root 必须为空，避免未登记文件绕过预算。
  - 单个 workbook 最大 32 MiB，store 总 active bytes 有硬上限，active shadows 最多 8 个。
  - `capture` 校验 request id 与 canonical local `.xlsx` 路径，有界读取真实字节，计算
    `pre_file_sha256`，以 create-new/sync 语义发布唯一 shadow 文件，回读验证
    `shadow_file_sha256 == pre_file_sha256`，并返回不含物理路径的结构化 evidence。
  - `shadow_id` 稳定派生自 request id、canonical workbook path 与 pre digest，为 64 位
    小写 hex；重复相同 capture 仅在现有证据完整匹配时幂等返回。
  - 失败不得静默删除已发布 shadow；不实现 `Drop` 自动删除。
  - 提供显式 `cleanup_verified`，仅由后续 rollback 成功且目标/post fingerprint 复验后调用；
    删除前重新验证 shadow digest。
- 新增 `read_stable_workbook_file_sha256`：timeout 必须 `>0 && <=3s`，连续两次有界读取
  摘要一致才成功；可容忍有界 transient read failure，超时或持续漂移返回
  `TargetUnresponsive`。
- 单元/文件系统测试覆盖 exact bytes/digests、空/超限文件、非法/过期路径、root 校验、
  active count/bytes、重复/冲突 capture、稳定/漂移摘要、显式 cleanup 与失败保留证据。
- 更新 platform README、Stage 2、PLAN、README、LEDGER 的 Review 状态。

## Out of scope

- 不调用 Excel/COM，不写 `Range.Value2`、不 Calculate、不 Save、不读回 Value2/Formula。
- 不实现 workbook metadata fingerprint、receipt、phase journal、`ScalarSaveExecutor`
  装配、helper control-loop/CLI、rollback restore 或 crash-recovery 重开逻辑。
- 不修改 helper binary 行为、ToolBus、`tools.json`、production assembly 或模型可见 Tool。
- 不新增依赖、ErrorCode、schema 版本、公共模型接口或 `Cargo.toml`/`Cargo.lock` 改动。
- 不启动真实 Excel，不操作真实用户工作簿；测试只用合成 `.xlsx` 字节。

## 必须遵守

1. ADR-0120 与 Accepted workflow spec 是 shadow/digest 语义的唯一来源。
2. `pre_file_sha256`、`shadow_file_sha256` 必须来自真实文件字节并使用
   `sha256:<64 lowercase hex>`；shadow equality 不成立时不得返回成功。
3. shadow 路径仅保存在 store 内，不出现在 evidence/receipt；Host 不提供或猜测 shadow path。
4. 任何失败不得静默删除已发布 shadow 或自动清理；只有显式 verified cleanup 才能释放。
5. post-save digest 必须在 3 秒内连续两次读取一致；超时或持续漂移不得猜测成功。
6. 模块保持 `#[doc(hidden)]` 且生产 Tool surface 零变化；不新增公共模型 Tool。

## 验收

```powershell
cargo test -p assistant-platform-windows excel_save_helper_shadow
cargo test -p assistant-platform-windows digest
cargo test -p assistant-platform-windows --lib
cargo test -p assistant-platform-windows --bin assistant-excel-save-helper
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

期望：真实文件字节摘要与 shadow equality 全绿；超限、非法路径、重复冲突、持续 drift 均
fail-closed；同步/回读失败保留已发布 shadow；非 Windows target clippy 通过；生产 Tool
surface 零变化。

## DoD

- [ ] `sha256:<64 lowercase hex>` 字节摘要与 ADR-0120 文件摘要口径一致。
- [ ] shadow store 强制本地 root、32 MiB/8 active 边界、request id 与 canonical `.xlsx` 校验。
- [ ] capture 真实写入、sync、回读并验证 `shadow_file_sha256 == pre_file_sha256`。
- [ ] shadow evidence 不暴露物理路径；失败不自动删除已发布 shadow。
- [ ] 显式 cleanup 删除前复验 digest；不实现 Drop 自动删除。
- [ ] stable post-save digest 连续两次一致，最多 3 秒，持续 drift/timeout 返回 `TargetUnresponsive`。
- [ ] 专项、lib/bin、三平台 clippy、fmt 与治理门禁全绿。
- [ ] PR/CI/merge/post-merge main CI 完成。

## 依赖

- ADR-0120 Accepted；TASK-454/TASK-455/TASK-456 Done。

---

## 执行记录

### 1. 约束回执

```text
【任务】TASK-457 Excel save-helper shadow and file digest evidence
【目标】实现 helper 私有的有界文件影子副本、pre-file SHA-256 与 3 秒稳定 post-save 摘要
【write scope】仅：本卡、platform-windows 的 shadow/digest/lib 源码与测试、platform README、Stage 2、PLAN、README、LEDGER
【铁律】输入先校验；canonical 无覆盖发布；shadow digest 必须等于 pre digest；失败保留 shadow；post-save 连续两次一致且最多 3 秒
【禁止】不接 COM 写入/Calculate/Save/readback/fingerprint/receipt/journal；不启动真实 Excel；不开放 ToolBus/tools.json/assembly；不改依赖/schema/ErrorCode
【验收】shadow/digest/lib/bin 测试 + host/Linux/macOS clippy + fmt + hygiene/card/doc/ref/ledger/diff 门禁
【依赖】ADR-0120 Accepted；TASK-454/455/456 Done
【疑问】无；已存在 shadow root 必须为空，避免未登记证据绕过 active 计数与字节预算
```

### 2. 实施摘要

- `digest.rs` 增加任意字节输入的 `sha256:<64 lowercase hex>` 纯函数；原字符串指纹改为复用同一实现。
- 在 `platform-windows` 新增 `#[doc(hidden)]` 的 `excel_save_helper_shadow` 模块及两个私有
  子模块，提供：
  - helper 显式本地 root 的准备与空目录校验；缺失 root 仅从已存在本地父目录单层创建；
  - `<=32 MiB` canonical `.xlsx` 有界读取、request id 校验、8 active/配置字节预算；
  - 由 request id、canonical workbook path 与 pre digest 派生的 64 位小写 hex `shadow_id`；
  - create-new + `write_all` + `sync_all` 发布 shadow，回读并验证
    `shadow_file_sha256 == pre_file_sha256`；
  - 路径无关 evidence 与路径无关公开错误、重复 capture 的幂等/漂移检查，以及失败保留已发布
    shadow；`create_new` 后即使 write/sync 失败也登记 active 计数，但标记 publication 未验证，
    不可被 evidence/cleanup/duplicate 当成成功证据；
  - active request id 与 shadow id 一对一绑定；同 request id 换 workbook 证据返回
    `VerifyFailed`，显式 verified cleanup 后才释放绑定；
  - 显式 `cleanup_verified`，删除前重新读取并验证 retained digest；不实现 `Drop` 自动清理。
- 新增 `read_stable_workbook_file_sha256`：timeout 强制 `(0,3s]`，连续两次有界读取一致才成功；
  入口与后续 transient missing/locked/empty 都在循环内重试，持续漂移或超时返回
  `TargetUnresponsive`；纯句法校验不拒绝 Windows 正斜杠本地路径，canonical path 在循环内
  单独验证 local drive。
- 测试覆盖 exact bytes/digests、空/超 32 MiB、非法路径/请求/root、active count/字节预算、
  重复与冲突 capture、失败发布仍计数且永不 verified、同 request id 换证据拒绝、无覆盖、
  Drop 保留、显式 verified cleanup、路径无关错误、入口瞬时缺失后创建、Windows 正斜杠路径、
  真实文件稳定摘要及可注入时钟下的 drift/retry/timeout 行为。
- 同步 platform README、Stage 2、PLAN、README、LEDGER 的 Review 状态；未改 helper binary、
  COM/Save、receipt/journal、ToolBus、`tools.json` 或 production surface。

### 3. 验收输出

- `cargo test -p assistant-platform-windows excel_save_helper_shadow` → 18 passed、0 failed。
- `cargo test -p assistant-platform-windows digest` → 13 passed、0 failed。
- `cargo test -p assistant-platform-windows --lib` → 284 passed、8 ignored、0 failed。
- `cargo test -p assistant-platform-windows --bin assistant-excel-save-helper` → 23 passed、
  0 failed。
- `cargo clippy -p assistant-platform-windows --all-targets -- -D warnings` → exit 0；仅保留
  仓库既有 `clippy::assert_is_empty` unknown-lint warning。
- `cargo clippy --target x86_64-unknown-linux-gnu -p assistant-platform-windows --all-targets -- -D warnings`
  → exit 0。
- `cargo clippy --target aarch64-apple-darwin -p assistant-platform-windows --all-targets -- -D warnings`
  → exit 0。
- `cargo fmt --all --check` → PASSED。
- `cargo run -q -p xtask -- hygiene` → `0 error(s), 291 warning(s)`，PASSED；scanned=575，
  与 291 warning 基线持平，本卡未新增 warning。
- `cargo run -q -p xtask -- check-comments` → `0 error(s), 80 warning(s)`，PASSED（575 files）。
- `cargo run -q -p xtask -- card-check` → `0 error(s), 720 warning(s)`，PASSED；新增卡的
  9 条既有记录区骨架 warning 计入，无 error。
- `cargo run -q -p xtask -- docscan` → `0 error(s), 183 warning(s)`，PASSED。
- `cargo run -q -p xtask -- refscan` → `0 error(s), 0 warning(s)`，PASSED。
- `cargo run -q -p xtask -- check-ledger` → `0 error(s), 0 warning(s)`，PASSED。
- `git diff --check` → 无输出，PASSED。
- PR #1100 checks 11/11 success（push 与 PR 触发的两次 CI 均全绿）；merge
  `2653659bd133d56474bdf013068f784f53c2b1ae`；post-merge main CI `49460741737` success。

### 4. DoD 核对

- [x] `sha256:<64 lowercase hex>` 字节摘要与 ADR-0120 文件摘要口径一致。
- [x] shadow store 强制本地 root、32 MiB/8 active 边界、request id 与 canonical `.xlsx` 校验。
- [x] capture 真实写入、sync、回读并验证 `shadow_file_sha256 == pre_file_sha256`。
- [x] shadow evidence 不暴露物理路径；失败不自动删除已发布 shadow。
- [x] 显式 cleanup 删除前复验 digest；不实现 Drop 自动删除。
- [x] stable post-save digest 连续两次一致，最多 3 秒，持续 drift/timeout 返回 `TargetUnresponsive`。
- [x] 专项、lib/bin、三平台 clippy、fmt 与治理门禁全绿。
- [x] PR #1100 checks 11/11、merge 与 post-merge main CI `49460741737` 均完成。

### 5. 偏差

- 产品/契约偏差：none。独立审查首轮报告 2 P1 + 2 P2，全部修复；复审另报告 1 P2
  （raw Windows forward-slash path 被过早 drive 检查），已移除 raw 预检并增加回归测试；
  最终复审结论 no remaining P0-P2 findings。
- 工具通道偏差：本会话主线程显式 `exec_command` 的 shell 字段误填 `bash` 共 11 次；
  其中 9 次被项目 `PreToolUse` hook 重写为 PowerShell 后执行，2 次被 hook fail-closed
  拦截；未在 bash/WSL 中执行命令。独立审查者自报首审 4 次、复审 7 次 shell 字段误填
  `bash`（均被 hook 重写为 PowerShell）。本卡最终构建、测试与门禁结果不受影响，但这是
  仍未消除的模型工具调用偏差，不能宣称已彻底解决。

### 6. 新增长期记忆

- 无；本卡边界已记录在 platform README、任务卡与 LEDGER。

### 7. 遗留问题

- 真实 `ScalarSaveExecutor` 装配、COM scalar write、Calculate、Value2/Formula readback、
  Save、workbook metadata fingerprint、receipt/journal 联动、rollback restore 与人类在场
  真机验收仍归后续卡；本卡未启动真实 Excel。
- 同步文件 open/read 仍可能被操作系统阻塞超过 3 秒墙钟期限；实现不会在该期限后返回
  成功，但无法抢占陷入同步 I/O 的线程。此为独立审查记录的非阻塞残余风险。

### 8. 给审阅者的关注点

优先审阅：空 root/字节预算与 active 计数是否可被绕过；重复 capture、create-new 冲突和
失败路径（含 create-new 后 write/sync 失败）是否始终计数且永不变成 verified；同 request
id 换证据是否 fail-closed；公开错误是否不含物理路径；显式 cleanup 是否只接受重新验证过的
shadow digest；以及稳定摘要的 3 秒硬截止、入口/后续 transient 重试与持续 drift 的
`TargetUnresponsive` 边界。
