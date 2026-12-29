# TASK-481 Excel T2.1 four read Tool real COM convergence acceptance

- 状态：**Done**
- 阶段：Stage 2 Excel T2.1 / human-present read-only convergence acceptance
- 依赖：TASK-401 / TASK-402 / TASK-403 / TASK-411 / TASK-412 / TASK-413 Done；ADR-0108 / ADR-0110 / ADR-0111 / ADR-0112 Accepted

---

## write scope

- `tasks/TASK-481-excel-t21-real-read-acceptance.md`
- `apps/agent-core/src/excel_t21_platform_runtime_tests.rs`
- `apps/agent-core/src/excel_t21_acceptance_tests.rs`
- `apps/agent-core/src/excel_t21_platform_runtime.rs`
- `apps/agent-core/src/excel_t21_handlers.rs`
- `apps/agent-core/README.md`
- `docs/audits/2026-12-29-excel-t21-readonly-real-acceptance.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

为当前私有 Excel T2.1 四只读 Tool 链路建立仓库内、默认 ignored 的真实 Excel/COM
单次与十轮收敛验收入口，在人类在场条件下通过真实 `.xlsx` fixture 证明
`excel.workbook.open`、`excel.workbook.read`、`excel.range.read`、
`excel.range.summarize` 可重复工作，且文件内容/mtime 不变、session 清理收敛、
最终 `EXCEL.EXE=0`。

## In scope

- 新增默认 ignored 的真实 Excel/COM 验收测试模块，显式读取仓库外 `.xlsx`
  fixture 和仓库外证据目录；不得写默认用户工作簿路径。
- 单次验收入口覆盖四个 T2.1 handler：open、workbook read、range read
  （value2 / formula / text）与 range summarize，并验证关键结果字段。
- 十轮验收入口每轮使用独立工作簿副本、独立 runtime/handler registry 与独立
  evidence 子目录，逐轮验证四 Tool 链路和清理收敛。
- 每轮读取前后验证工作簿大小、mtime、SHA-256 不变；记录 session、输出摘要、
  每轮耗时、最终 `EXCEL.EXE=0`，并保留仓库外 `acceptance.log`。
- 失败时通过 Drop/有界清理关闭当前 runtime；不留下 owned Excel 进程。
- 若真实运行暴露私有映射/生命周期缺陷，只修当前 test-only T2.1 模块并补回归证据。
- 人类在场执行单次与 10/10 真实验收，并同步审计、卡、Stage 2、PLAN、README、
  LEDGER；完成 PR/CI/merge、post-merge main CI 与独立 Done evidence backfill。

## Out of scope

- 不把 `excel_t21` 从 `#[cfg(test)]` 提升到 production module graph，不改
  `production.rs` / `main.rs` / `AdapterKind`，不注册 ToolBus。
- 不填写 `adapters/com.microsoft.excel/tools/tools.json` 或
  `rollback/recipes.json`，不改 rollback recipe、assembly 或模型可见 Tool surface。
- 不修改公共 API、protocol schema、ErrorCode、`assistant-platform-api`、
  `assistant-platform-windows` 公共面、依赖、`Cargo.toml`/`Cargo.lock`。
- 不运行或保存用户真实工作簿；fixture 必须位于仓库外且为无敏感内容的测试工作簿。
- 不把 fake runtime、测试断言或未执行的 ignored 入口写成真实 COM 验收通过。

## 必须遵守

1. 只有一个专用 owned Excel，执行前与结束后均确认 `EXCEL.EXE=0`；发现既有 Excel
   立即 fail-closed，不附着、不终止用户进程。
2. 只使用仓库外测试 fixture 的临时副本，读取前后 size/mtime/SHA-256 必须不变。
3. 每轮必须重新创建 runtime/handler session，并在下一轮前完成 shutdown 与进程收敛。
4. 失败必须是 typed `Err`；Drop 兜底只清理本轮 owned runner/Excel，不按裸 PID 猜测。
5. 不新增依赖、不改公共 API/schema、不新增 `unsafe`、不放宽测试断言。
6. 真实 ignored 用例保持默认 ignored；普通 CI 不启动真实 Excel。
7. 热点文件写前取 guard、写后立即释放；所有 `exec_command` 显式使用 PowerShell。
8. 实现 PR 保持 Review；单次 1/1、10/10 与 PR/CI/merge/main CI 全部完成后，再用独立
   docs/evidence PR 收口 Done。

## 验收命令

```powershell
cargo test -p assistant-agent-core excel_t21_platform_runtime
cargo test -p assistant-agent-core excel_t21_acceptance
$env:EXCEL_T21_ACCEPTANCE_WORKBOOK = '<repo-external-task481.xlsx>'
$env:EXCEL_T21_ACCEPTANCE_EVIDENCE_DIR = '<repo-external-evidence-single>'
cargo test -p assistant-agent-core excel_t21_acceptance::test_windows_excel_t21_real_read_acceptance_single -- --ignored --nocapture --test-threads=1
$env:EXCEL_T21_ACCEPTANCE_EVIDENCE_DIR = '<repo-external-evidence-ten>'
cargo test -p assistant-agent-core excel_t21_acceptance::test_windows_excel_t21_real_read_acceptance_ten_cycles -- --ignored --nocapture --test-threads=1
cargo fmt --all --check
cargo clippy -p assistant-agent-core --all-targets -- -D warnings
cargo test -p assistant-agent-core --lib excel_t21
cargo test --workspace -- --skip test_excel_save_helper_binary --skip test_supervisor_ --skip test_recovery_termination_ --skip test_controlled_process_drop_
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- check-comments
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

## DoD

- [ ] 默认 ignored 单次与 10/10 真实 Excel/COM 验收入口存在，且未进入普通 CI。
- [ ] 单次覆盖四个 T2.1 handler 与 value2/formula/text/summarize 真实读取。
- [ ] 10/10 每轮使用独立工作簿副本、runtime/handler、证据子目录与日志。
- [ ] 每轮读取前后 size/mtime/SHA-256 不变；每轮结束与最终 `EXCEL.EXE=0`。
- [ ] 人类在场单次 1/1 与 10/10 全部通过；保存完整仓库外证据路径与摘要。
- [ ] 非 ignored 专项、workspace、fmt、clippy 与治理门禁通过。
- [ ] 不改 production surface、`tools.json`、rollback recipe、ToolBus、assembly、
      公共 API、schema 或依赖。
- [ ] 独立 review、PR/CI/merge/post-merge main CI 与独立 Done evidence 完整。

<!-- 分界线：以上为卡片正文，Orchestrator 所有，Implementer 只读。
     以下由 Implementer 填写执行记录。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-481 Excel T2.1 four read Tool real COM convergence acceptance
【目标】建立并执行真实 Excel/COM 单次与 10/10 四只读 Tool 收敛验收
【write scope】仅：TASK-481 卡、agent-core test-only T2.1 acceptance/runtime 文件、agent-core README、审计、Stage 2、PLAN、README、LEDGER
【铁律】只读 fixture 副本；每轮独立 runtime/session；失败 typed Err；进程收敛；不改 production surface
【禁止】不改 tools.json、rollback recipe、ToolBus、assembly、公共 API、schema 或依赖；不触碰用户工作簿
【验收】ignored 单次与 10/10、excel_t21 专项、fmt/clippy/workspace/治理门禁
【依赖】TASK-401/402/403/411/412/413 Done；ADR-0108/0110/0111/0112 Accepted
【疑问】无
```

### 2. 实际改动

- 新增 `apps/agent-core/src/excel_t21_acceptance_tests.rs`，并作为默认 ignored
  子模块挂接在 `excel_t21_platform_runtime_tests.rs` 下。
- 新增真实 Excel/COM 单次与 10 轮入口：使用显式仓库外 `.xlsx` fixture、独立证据根、
  每轮独立工作副本/runtime/handler registry，覆盖四个 T2.1 handler、跨 task token 拒绝、
  文件 size/mtime/SHA-256 不变、每轮 `EXCEL.EXE=0` 与源 fixture 不变。
- 修复真实验收暴露的 test-only 映射缺陷：Windows runner 的
  `ExcelRuntimeCell.row/column` 是相对 range 的 1-based 坐标，而 handler 按工作表绝对
  A1 坐标校验。`map_range_snapshot` 现在按 Excel 返回地址起点偏移为绝对坐标；
  `validate_range_shape` 改为按地址起止范围校验。新增
  `test_excel_t21_platform_runtime_offsets_relative_range_cells` 回归用例。
- 同步本卡、`apps/agent-core/README.md`、验收审计、Stage 2、PLAN、README、LEDGER。
- 未改 production module graph、`tools.json`、rollback recipe、ToolBus、assembly、
  公共 API、schema、依赖、`Cargo.toml` 或 `Cargo.lock`。

### 3. 验收输出摘要

- 仓库外安全 fixture：
  `C:\Users\fexfe\AppData\Local\Temp\task481-excel-t21-readonly-20261229.xlsx`，
  `4919` bytes，SHA-256
  `fcbf970776031cee383ee7c25e34f511b62eb336ab227f6d14f1c396a9d74d64`。
- 真实单次：`1 passed / 0 failed / 4.30s`，证据根
  `C:\Users\fexfe\AppData\Local\Temp\task481-evidence-20261229-final-single\task481-8372-1798514835386058900-single`；
  日志终态 `PASS label=single cycles=1 final_excel_exe=0 source_unchanged=true elapsed_ms=4190`。
- 真实 10/10：`1 passed / 0 failed / 45.28s`，证据根
  `C:\Users\fexfe\AppData\Local\Temp\task481-evidence-20261229-final-ten\task481-28572-1798514839947391300-ten`；
  `run-01` 至 `run-10` 全部存在，每轮
  `mtime_unchanged=true open_worksheets=1 range_cells=4 summary_sum=10 final_excel_exe=0`，
  SHA-256 均为源 fixture digest，终态
  `PASS label=ten cycles=10 final_excel_exe=0 source_unchanged=true elapsed_ms=45154`。
- 失败路径证据：初始 tasklist 非 UTF-8 输出在启动 Excel 前显式失败；首次真实 Excel
  暴露相对/绝对 cell 坐标映射冲突，修复后单次与 10/10 重跑通过。失败时 `EXCEL.EXE`
  最终均收敛为 0。
- `cargo test -p assistant-agent-core --lib excel_t21_acceptance`：
  `0 passed; 0 failed; 2 ignored`（两项真实入口默认 ignored）。
- `cargo test -p assistant-agent-core --lib test_excel_t21_platform_runtime`：
  `13 passed; 0 failed; 1 ignored`。
- `cargo test -p assistant-agent-core --lib excel_t21`：
  `117 passed; 0 failed; 3 ignored`。
- `cargo fmt --all --check`：PASSED。
- `cargo clippy -p assistant-agent-core --all-targets -- -D warnings`：PASSED，
  仅仓库既有 `clippy::assert_is_empty` unknown-lint 提示。
- `cargo test --workspace -- --skip test_excel_save_helper_binary --skip test_supervisor_
  --skip test_recovery_termination_ --skip test_controlled_process_drop_`：PASSED；
  使用既有宿主机 PowerShell 等待过滤项，完整未过滤 workspace 由 hosted CI 覆盖。
- `hygiene`：647 files，0 errors，352 warnings，PASSED；`check-comments`：
  647/0E/80W；`card-check`：384/0E/855W；`docscan`：913/0E/183W；`refscan`：
  1606/0E/0W；`check-ledger`：0E/0W；`git diff --check`：PASSED。
- 实现 PR [#1213](https://github.com/snofin18/ai-assistant/pull/1213)：base `main`，
  head `698b9caf98d3b4c69d536620e7f7d015f2b3f577`，checks 22/22 completed
  （21 success + 1 skipped，0 failed），`MERGEABLE`、`mergeStateStatus=CLEAN`；
  merge `926bd835b99f4753ea3ab57417ed5e9ad94a62c3` at `2026-12-29T04:20:13Z`；
  post-merge `main` CI run `52447888902` completed success（10 success + 1 skipped，
  0 failed）。push run 的 macOS 空 runner 取消经 job rerun 通过，未改代码或放宽门禁。

### 4. DoD 核对

- [x] 默认 ignored 单次与 10/10 真实 Excel/COM 验收入口存在，且未进入普通 CI。
- [x] 单次覆盖四个 T2.1 handler 与 value2/formula/text/summarize 真实读取。
- [x] 10/10 每轮使用独立工作簿副本、runtime/handler、证据子目录与日志。
- [x] 每轮读取前后 size/mtime/SHA-256 不变；每轮结束与最终 `EXCEL.EXE=0`。
- [x] 人类在场单次 1/1 与 10/10 全部通过；保存完整仓库外证据路径与摘要。
- [x] 非 ignored 专项、workspace（宿主机既有跳过项）、fmt、clippy 通过。
- [x] 不改 production surface、`tools.json`、rollback recipe、ToolBus、assembly、
      公共 API、schema 或依赖。
- [x] 独立 review、PR/CI/merge/post-merge main CI 与独立 Done evidence 完整。

### 5. 偏差

- 初始 `tasklist.exe` 输出按严格 UTF-8 解码失败；改为 lossy 解码并仅解析 ASCII CSV
  字段，未放宽进程零残留断言。
- 首次真实 Excel 运行暴露 `ExcelRuntimeCell` 相对坐标被当作绝对坐标的缺陷；已修正映射
  与 shape 校验并补回归测试，未修改真实平台 runner 接口或生产工具面。
- shell 元数据：严格 rollout 审计当前 turn 为 `bash=3 / cmd=0 / missing=0 /
  unknown=0`，最终 `shell_misuse=3`；三次均为只读误填并被 PreToolUse 重写，没有
  写入影响。Done evidence 行中误记的 4 已由 append-only correction 行更正为 3。

### 6. 更合理做法

- 真实 COM 验收应直接经过被测四个 handler，而不是只对 runtime 做低层 smoke，才能同时
  验证平台相对坐标到领域绝对坐标的转换。
- 每轮使用独立 runtime/工作簿副本和证据目录，可以在不重用 session/process 的情况下
  证明 10 次 cleanup 收敛与文件零修改。
- 进程探测与 fixture 管理在失败时也应先保证 `EXCEL.EXE` 收敛，再报告 typed `Err`。

### 7. 遗留问题

- 本卡只完成真实 COM 单次与 10/10 收敛验收；`excel_t21` 仍为 `#[cfg(test)]`，
  production elevation、四 Tool 的 `tools.json`、rollback recipe、ToolBus 与 assembly
  仍由后续契约卡处理。
- 实现 PR #1213、CI 与 post-merge main CI 已完成；本独立 docs/evidence PR 回填 Done。
- `excel_t21` production elevation、四 Tool `tools.json`、rollback recipe、ToolBus
  与 assembly 仍由后续契约卡处理。

### 8. 新增长期记忆

无；未修改 `docs/memory/*` 或 `MEMORY.md`。真实验收事实记录在本卡与
`docs/audits/2026-12-29-excel-t21-readonly-real-acceptance.md`。

### 9. 给审阅者的关注点

1. 核对 `map_range_snapshot` 是否将所有真实平台相对坐标正确加上返回地址起点，并保留
   A1 address/shape/ownership fail-closed 校验。
2. 核对每轮是否确实使用独立工作副本/runtime，文件 size/mtime/SHA-256 不变，且
   Drop/显式 shutdown 后 `EXCEL.EXE=0`。
3. 核对本卡没有把 test-only harness 结果冒充 production elevation，也没有改
   `tools.json`、rollback recipe、ToolBus、assembly 或公共 API。
