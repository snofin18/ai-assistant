# TASK-469 Excel save-helper real COM acceptance execution

- 状态：**Done**
- 阶段：Stage 2 Excel T2.2 / human-present real acceptance execution
- 依赖：TASK-468 Done；ADR-0113、ADR-0118、ADR-0120 Accepted
- 本文件 = 卡片正文 + 执行记录（ADR-0031「一卡一文件」）

---

## write scope

- `tasks/TASK-469-excel-save-helper-real-acceptance-execution.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

## 目标

在人类明确在场确认下，使用 TASK-468 交付的真实
`assistant-excel-save-helper` 验收 harness，对仓库外独立 `.xlsx` fixture 执行
单次 1/1 与重复 10/10 的
`start_session -> open_writable -> execute_scalar_save -> heartbeat -> rollback -> shutdown`，
保留真实 Excel/COM、receipt、digest、journal、shadow、helper exit 与
`EXCEL.EXE=0` 证据。

## In scope

- 在仓库外创建独立安全 `.xlsx` fixture 与证据根；不得读取或覆盖用户真实工作簿。
- 执行前确认存在可用的本地 `.xlsx` fixture，并记录其大小与 SHA-256。
- 执行前确认 `EXCEL.EXE=0`；发现任何既有 `EXCEL.EXE` 即 fail-closed，不启动验收。
- 运行默认 ignored 单次真实验收
  `test_excel_save_helper_real_scalar_save_rollback_single`，记录 1/1 结果。
- 运行默认 ignored 10 次真实验收
  `test_excel_save_helper_real_scalar_save_rollback_ten_times`，记录 10/10 结果。
- 核验每轮 workbook 副本、journals、shadows、`acceptance.log`、源 fixture 不变、
  字节级回滚、最终 `EXCEL.EXE=0` 与 helper exit 0。
- 运行相关仓库门禁，并将真实结果、证据路径、命令输出与 PR/CI/merge 状态写入本卡、
  Stage 2 计划、`PLAN.md`、`README.md` 与 `LEDGER.md`。

## Out of scope

- 不修改 TASK-468 harness、测试断言、产品代码、依赖、`Cargo.toml`/`Cargo.lock`、
  schema、公共 API、ErrorCode、`tools.json`、ToolBus、rollback recipe 或 assembly。
- 不操作任何用户真实工作簿；不读取其他目录中的未授权 `.xlsx`。
- 不把 fake journal、fake COM、单元测试或未运行命令冒充真实 Excel 验收。
- 不开放 production surface，不创建模型可见 Excel Tool。
- 不在已有 `EXCEL.EXE` 时猜测归属或强制终止未知 Excel。

## 必须遵守

1. 只有人类明确在场确认后才可运行默认 ignored 真实 Excel/COM 测试。
2. 每轮必须使用新的 workbook 副本、helper 进程、journal root、shadow root 与 IPC session。
3. 任一阶段发现既有 `EXCEL.EXE` 必须 fail-closed；验收结束后必须确认 `EXCEL.EXE=0`。
4. 源 fixture 在每轮前后必须保持字节不变，工作副本必须经 Save 改变 digest 后由 rollback
   逐字节恢复。
5. 热点文件写前先 `guard acquire`，写完立即 `guard release`；不得使用 `--force`。
6. `exec_command` 必须显式使用 `shell: "powershell"`；不得伪造命令输出或验收结果。
7. 保持实现 PR 与 Done evidence backfill 分离；只有真实结果与 CI 证据齐全后才更新 Done。

## 验收命令

```powershell
Get-Process -Name EXCEL -ErrorAction SilentlyContinue
$env:EXCEL_SAVE_HELPER_ACCEPTANCE_WORKBOOK = '<repo-external-real-local.xlsx>'
$env:EXCEL_SAVE_HELPER_ACCEPTANCE_EVIDENCE_DIR = '<repo-external-evidence-root-single>'
cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance test_excel_save_helper_real_scalar_save_rollback_single -- --ignored --nocapture --test-threads=1
$env:EXCEL_SAVE_HELPER_ACCEPTANCE_EVIDENCE_DIR = '<repo-external-evidence-root-ten>'
cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance test_excel_save_helper_real_scalar_save_rollback_ten_times -- --ignored --nocapture --test-threads=1
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance
cargo test --workspace
cargo run -q -p xtask -- hygiene
cargo run -q -p xtask -- card-check
cargo run -q -p xtask -- docscan
cargo run -q -p xtask -- refscan
cargo run -q -p xtask -- check-ledger
git diff --check
```

预期：真实单次入口 `1 passed / 0 failed`，真实 10 次入口
`1 passed / 0 failed` 且 `run-01` 到 `run-10` 全部完成；每轮 `shadows=0`、
`restored_digest=pre_digest`、`post_digest!=pre_digest`，最终 `EXCEL.EXE=0`。

## DoD

- [ ] 仓库外独立 `.xlsx` fixture 已创建并记录大小与 SHA-256；未触碰用户真实工作簿。
- [ ] 执行前确认 `EXCEL.EXE=0`，单次真实验收入口 1/1 通过。
- [ ] 独立证据根下 `run-01` 至 `run-10` 的 10/10 真实验收全部通过。
- [ ] 每轮 journal 含 `starting/open/writing/saved/closing/terminal`，receipt/digest 与
  rollback 字节恢复证据完整，shadows 为空。
- [ ] 源 fixture digest 未变，最终 `EXCEL.EXE=0` 且无残留 helper/Excel。
- [ ] 仅同步任务卡、Stage 2、PLAN、README、LEDGER；无产品/测试/依赖/契约改动。
- [ ] 相关 fmt/clippy/package/workspace/治理门禁通过或有据实记录。
- [ ] PR/CI/merge/post-merge main CI 与独立 Done evidence backfill 证据完整。

<!-- ══ 分界线：以上为**卡片正文**，Orchestrator 所有，Implementer 只读 ══
     以下由 Implementer 填写。改动分界线以上任何一行 = 漂移触发器 ⑤（超出 write scope），
     并会被 `xtask card-check` 判为 Error（ADR-0031 D3 / D6）。 -->

## 执行记录

### 1. 约束回执

```text
【任务】TASK-469 Excel save-helper real COM acceptance execution
【目标】人类在场执行真实 assistant-excel-save-helper 的单次与 10/10 scalar-save + rollback 验收
【write scope】仅：本卡、plans/stage-2-excel.md、PLAN.md、README.md、LEDGER.md
【铁律】既有 EXCEL.EXE 即停止；只用仓库外安全 .xlsx 副本；证据不得伪造；不改断言与产品边界
【禁止】不读取用户工作簿；不改产品代码、测试代码、依赖、schema、公共 API、tools.json、ToolBus、assembly
【验收】ignored 单次 1/1 + 10/10 真实 Excel/COM；所有 journal/digest/shadow/helper/EXCEL.EXE 证据 + 仓库门禁
【依赖】TASK-468 Done；ADR-0113 / ADR-0118 / ADR-0120 Accepted
【疑问】无
```

### 2. 实际改动文件

- `tasks/TASK-469-excel-save-helper-real-acceptance-execution.md`
- `plans/stage-2-excel.md`
- `PLAN.md`
- `README.md`
- `LEDGER.md`

未修改产品代码、测试代码、依赖、`Cargo.toml`/`Cargo.lock`、schema、公共 API、
`tools.json`、ToolBus、rollback recipe、assembly 或任何用户工作簿。

### 3. 验收输出摘要

- 人类在场确认：用户明确回复“按建议。人类在场。”。
- 执行前进程采样：`PRE_RUN_EXCEL_EXE=0 PRE_RUN_HELPER=0`。
- 仓库外安全 fixture：
  `D:\csart\ai-assistant-real-acceptance-20261218-145438\fixture\task469-safe-fixture.xlsx`；
  `4900` bytes；SHA-256
  `96c1218215022100ec6c85b3ab80c8aaa153b76eb8511c72142dba865b14b0f0`。
  使用 `openpyxl` 创建，包含工作表 `Acceptance`、`A1='TASK-469-baseline'`、
  `B1='safe-fixture'`、`A2=41`、`B2='=A2+1'`；未触碰任何用户工作簿。
- 单次真实验收：
  `EXCEL_SAVE_HELPER_ACCEPTANCE_EVIDENCE_DIR=...\single` 后运行
  `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance test_excel_save_helper_real_scalar_save_rollback_single -- --ignored --nocapture --test-threads=1`
  → `1 passed; 0 failed; 0 ignored; 4 filtered out; finished in 8.11s`。
  证据根：
  `D:\csart\ai-assistant-real-acceptance-20261218-145438\single\task468-32032-1797576888314483000`。
  `run-01` 的 helper PID=`34384`、Excel PID=`17772`；
  pre/restored digest 为
  `sha256:96c1218215022100ec6c85b3ab80c8aaa153b76eb8511c72142dba865b14b0f0`，
  post digest 为
  `sha256:83870c6789306506c282fd10766976850258e82e4a6a381536f95c1e867312d3`；
  `journal_phases=6`、`shadows=0`、`EXCEL.EXE=0`、`helper_exit=0`；
  源 fixture 与工作副本回滚后 SHA-256 均为源 digest。
- 10/10 真实验收：
  `EXCEL_SAVE_HELPER_ACCEPTANCE_EVIDENCE_DIR=...\ten` 后运行
  `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance test_excel_save_helper_real_scalar_save_rollback_ten_times -- --ignored --nocapture --test-threads=1`
  → `1 passed; 0 failed; 0 ignored; 4 filtered out; finished in 54.16s`。
  证据根：
  `D:\csart\ai-assistant-real-acceptance-20261218-145438\ten\task468-24764-1797576913848690300`。
  `run-01` 至 `run-10` 全部完成；每轮均记录独立 helper/Excel PID、post-save digest
  不等于 pre-save digest、`restored_digest` 回到源 digest、`journal_phases=6`、
  `shadows=0`、`EXCEL.EXE=0`、`helper_exit=0`。逐轮摘要见该证据根
  `acceptance.log`（共 10 行）。
- 最终证据审计：单次证据根 `RUN_DIRS=1`、`LOG_LINES=1`；10 次证据根
  `RUN_DIRS=10`、`LOG_LINES=10`；所有 `run-01` 至 `run-10` 的 `journals=6`、
  `shadows=0`，恢复后的 `workbook.xlsx` SHA-256 全部等于源 digest。
- 最终进程采样：
  `FINAL_EXCEL_EXE=0 FINAL_SAVE_HELPER=0 FINAL_SLEEPER=0`。
- 最终源 fixture 采样：`SOURCE_BYTES=4900`，SHA-256 仍为
  `96c1218215022100ec6c85b3ab80c8aaa153b76eb8511c72142dba865b14b0f0`。
- `cargo fmt --all --check`：exit 0。
- `cargo clippy --all-targets -- -D warnings`：exit 0；仅有仓库既有
  `unknown_lints: clippy::assert_is_empty` 提示，无新增 lint 错误。
- `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance`：
  `3 passed; 0 failed; 2 ignored`；两个 ignored 即真实单次与 10 次入口。
- `cargo test --workspace`：exit 0；workspace 测试与 doctest 全部通过。
- 治理门禁：`hygiene`、`card-check`、`docscan`、`refscan`、`check-ledger` 全部
  exit 0 / PASSED；随后在 `LEDGER.md` 追加本卡 ASCII-only Review 行并复跑门禁。
- `git diff --check`：exit 0；改动文本文件 CRLF 字节数为 0；所有热点文件写入后
  `guard status=NONE`。
- Done evidence：PR #1145 checks 22/22 completed（21 success + 1 skipped，0 failed）
  于 push run `50244672221` 与 pull_request run `50244723258`；merge
  `6298b283d80c787cb07d8c4d63f4d5e1c6fd0fa7` at `2026-12-18T07:16:03Z`；
  post-merge main CI `50246701887` success（10 success + 1 skipped，0 failed）。

### 4. DoD 逐条核对

- [x] 仓库外独立 `.xlsx` fixture 已创建并记录大小与 SHA-256；未触碰用户真实工作簿。
- [x] 执行前确认 `EXCEL.EXE=0`，单次真实验收入口 1/1 通过。
- [x] 独立证据根下 `run-01` 至 `run-10` 的 10/10 真实验收全部通过。
- [x] 每轮 journal 含 `starting/open/writing/saved/closing/terminal`，receipt/digest 与
  rollback 字节恢复证据完整，shadows 为空。
- [x] 源 fixture digest 未变，最终 `EXCEL.EXE=0` 且无残留 helper/Excel。
- [x] 仅同步任务卡、Stage 2、PLAN、README、LEDGER；无产品/测试/依赖/契约改动。
- [x] 相关 fmt/clippy/package/workspace/治理门禁通过或有据实记录。
- [x] PR/CI/merge/post-merge main CI 与独立 Done evidence backfill 证据完整（PR #1145 /
  merge `6298b28` / main CI `50246701887` success）。

### 5. 偏差

- `exec_command` 主执行线程有一次只读 `README.md` 采样误填 `shell: "bash"`，导致
  中文输出乱码但未改文件；随后所有命令显式使用 `shell: "powershell"`。最终审计需
  如实记录该次 `shell_misuse=1`。

### 6. 更合理做法

- 单次与 10 次分别使用独立 evidence root，避免 `run-01` 目录冲突并让两组结果可独立复核。
- 在 fixture 创建、真实验收前、每次测试后、最终审计四个时点分别采样源 digest 与
  Excel/helper 进程；证据目录保留每轮副本、journal、shadow 与 `acceptance.log`。
- 先运行真实单次，确认 harness/Excel/COM 环境无误，再运行更长的 10/10，降低无效耗时。

### 7. 遗留问题

- 真实 Excel/COM 单次与 10/10 已在本卡完成并由 PR #1145 合并；merge hash、
  post-merge main CI 与 Done 状态由本独立 evidence backfill PR 追加。
- production `tools.json`、ToolBus、rollback recipe、assembly 与模型可见 Excel Tool 继续关闭。

### 8. 新增长期记忆

- 无。

### 9. 给审阅者的关注点

- 单次证据根 `task468-32032-1797576888314483000` 与 10 次证据根
  `task468-24764-1797576913848690300` 是否可复核，后者 `run-01` 至 `run-10` 是否完整。
- 每轮 `restored_digest` 是否均等于源 fixture digest，post-save digest 是否均不同，
  `journals=6`、`shadows=0`、`helper_exit=0` 与最终 `EXCEL.EXE=0` 是否成立。
- 是否仅修改治理文档、保持产品/测试/依赖/schema 与 production surface 不变。
