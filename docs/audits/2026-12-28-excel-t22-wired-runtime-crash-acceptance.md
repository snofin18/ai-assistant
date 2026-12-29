# Excel T2.2 wired runtime crash/hang acceptance

Date: 2026-12-28 (initial), 2026-12-29 (remaining scenarios and 8/8 rerun)
Status: **Done evidence / PR #1211 merged; post-merge main CI success**
Baseline: `origin/main` `4c8478204376688f57eb3a475a5679f8cdd8ca0a` (TASK-479 Done evidence)
Final-code baseline: `origin/main` `c75dffa8abbb7824c24f4581100c730549200285` (TASK-480 Review merge PR #1210)
Scope: TASK-480 human-present real Excel/COM acceptance of the TASK-478
`WindowsExcelT22WiredRuntime`

## 1. Result

The repository-contained, default-ignored harness is implemented and all eight
real scenarios passed on the final code:

1. `finalize_saved`
2. `rollback`
3. `open_timeout`
4. `close_timeout`
5. `quit_timeout`
6. `host_kill_saved`
7. `helper_kill_saved`
8. `rollback_failure_incident`

The consolidated `2026-12-29` final-code run executed all eight ignored tests
serially in 43.40 seconds with `8 passed; 0 failed`, and finished with
`EXCEL.EXE=0` and helper=0. The implementation-fix PR #1211 merged with 22/22
checks completed (21 success + 1 skipped, 0 failed), and post-merge main CI run
`52428076941` succeeded (10 success + 1 skipped, 0 failed). TASK-480 is Done;
production `tools.json`, ToolBus, rollback recipe, and assembly remain closed.

## 2. Harness

The harness lives only in the Windows binary test module:

- `apps/agent-core/src/excel_t22_runtime_acceptance_tests.rs`
- `apps/agent-core/src/excel_t22_acceptance_support.rs`
- `apps/agent-core/src/excel_t22_acceptance_crash_tests.rs`

The eight real scenarios are `#[ignore]` tests under
`excel_t22_runtime::tests::acceptance`. The non-ignored guest test is a no-op
unless the harness spawns it with `TASK480_GUEST_MODE=save_and_wait`.

Required inputs:

- `TASK480_ACCEPTANCE_WORKBOOK`: an explicit local `.xlsx` fixture;
- `TASK480_ACCEPTANCE_EVIDENCE_DIR`: a repository-external evidence base;
- `target/debug/assistant-excel-save-helper.exe` (override with
  `TASK480_ACCEPTANCE_HELPER` if the target directory differs).

Each scenario creates its own working workbook copy, journal root, and shadow
root. Before and after every scenario the harness asserts `EXCEL.EXE=0` and
`assistant-excel-save-helper=0`. Helper and Excel process identities use PID,
creation time, and executable path before any cleanup.

Fixture used for this run:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-wired-acceptance-20261228.xlsx
bytes=1573
sha256=81423ceb7af85a55ad86c8ee606b45d756a7f75871c427cde0e1577ffbc99654
```

Evidence root:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261228
```

Final consolidated eight-scenario evidence root:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261229-final
```

## 3. Defects found and fixed during acceptance

### F1: cross-domain workbook fingerprint comparison

The first real `finalize_saved` run failed closed with:

```text
helper receipt pre-file digest differed from the L1 anchor; rollback restored the file
```

The saved journal showed that the helper receipt's
`workbook_fingerprint_before` (`sha256:4f2b4ed7...`) is a workbook-metadata
fingerprint, while the Runtime L1 anchor's pre fingerprint is bound to the
file-digest domain (`sha256:81423ceb...`). ADR-0121 D4 requires matching the
receipt `pre_file_sha256` to the L1 anchor's pre-file digest, validating the
receipt/shadow relationship, and preserving post-digest proof; it does not
define the helper metadata fingerprint and the L1 file fingerprint as the same
domain.

Fix:

- `ExcelT22WritableHandlers::finalize_save` compares the receipt pre-file digest
  to the L1 anchor pre-file digest and keeps all receipt/range/scalar/shadow
  validation unchanged.
- Removed the unused `AnchorPrecheck::pre_fingerprint` field.
- Updated the fake helper receipt to use a valid but distinct workbook-metadata
  fingerprint, so normal tests now cover the real domain separation.

Evidence for the initial failure is preserved at:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261228\task480-31484-1798444606253908100-finalize-saved
```

The failed run obeyed fail-closed semantics: the helper rolled back, restored
the original bytes, and left `EXCEL.EXE=0` and helper=0.

### F2: open-timeout Excel orphan after immediate helper kill

The first post-fix open-timeout run returned `TargetUnresponsive` in 500 ms but
left `EXCEL.EXE` PID `31060` alive after the helper exited. The helper had
published only `starting` and `open` journals with a null Excel identity, so
recovery had no identity to target. The Excel process was independently
verified by executable path and creation time, then cleaned up.

Root cause: `ExcelSaveHelperClient` immediately terminated the helper tree on
request timeout. COM-launched Excel may live outside the helper's Job Object
and outside its parent-child tree, so hard termination can beat the helper's
own `cleanup_open` path before it can close Excel.

Fix:

- `terminate_session` closes the control pipe first, then gives the in-flight
  helper a bounded 15-second grace window through `wait_for_exit`.
- If the helper does not exit in time, the existing owned-tree termination is
  still the fallback.
- The client still returns typed errors, preserves early journals, and does not
  report cleanup success on termination/pipe-close failure.

Evidence for the failed first run is preserved at:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261228\task480-21880-1798445205837827400-open-timeout
```

### F3: helper-kill guest stdin write end held through the wait

The first `helper_kill_saved` execution on `2026-12-29` failed with:

```text
child pid 2996 did not exit within 45s
```

The guest process log showed the test completed naturally at 48.64 seconds,
exactly when the parent's 45-second wait ended, while its stdin write end was
still held by:

```rust
let _closed = child.stdin.take();
```

The binding kept `ChildStdin` alive until `close_stdin_and_wait` returned, so
the guest never observed EOF and the parent timed out first. The failed run
still converged to `EXCEL.EXE=0` and helper=0 through RAII cleanup.

Fix:

- `OwnedGuest::close_stdin_and_wait` now executes `drop(child.stdin.take())`
  before the bounded child wait.
- The isolated rerun passed in 4.95 seconds with 4 retained journals, 1 retained
  shadow, blocked recovery gate, and final `EXCEL.EXE=0` / helper=0.

Preserved evidence:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261229\task480-6060-1798503868025418300-helper-kill-saved
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261229\task480-5884-1798504126475348000-helper-kill-saved
```

### F4: drift injection while Excel held the workbook exclusively

The first `rollback_failure_incident` execution on `2026-12-29` failed before
rollback with:

```text
inject workbook drift before rollback: 另一个程序正在使用此文件，进程无法访问。 (os error 32)
```

Windows Excel keeps the open workbook exclusively locked, so an external write
could not simulate offline user drift while Excel remained alive. The test
harness now captures the single harness-owned `EXCEL.EXE` identity and
terminates only that verified process before writing the drifted bytes. The
wired runtime then runs its real pre-rollback digest check.

Fix:

- `rollback_failure_incident` verifies and closes only the single harness-owned
  Excel identity before drift injection; it never uses a raw PID guess.
- The isolated rerun passed in 3.49 seconds and returned `VerifyFailed` with the
  reason `current workbook file digest differs from the recorded post-save
  baseline; rollback blocked`.
- The harness retained 4 journals and 1 shadow, the gate remained blocked, the
  drifted workbook bytes were not overwritten, and final `EXCEL.EXE=0` /
  helper=0.

Preserved evidence:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261229\task480-32872-1798504144552732000-rollback-failure
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261229\task480-2136-1798504331202849600-rollback-failure
```

## 4. Executed real scenarios

### 4.1 `finalize_saved` — PASS

Evidence:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261228\task480-8140-1798444877412225900-finalize-saved
```

- source sha256: `81423ceb7af85a55ad86c8ee606b45d756a7f75871c427cde0e1577ffbc99654`
- saved sha256: `9ba13588c2d6c51b47fa68817bf4a29c0224e8efe47ae5e90c51aa65d95e0fd0`
- `open+save`: 874 ms; `task_end`: 2878 ms
- after save: 4 journals (`starting`, `open`, `writing`, `saved`), 1 shadow
- after task-end: journals=0, shadows=0, `EXCEL.EXE=0`, helper=0

### 4.2 `rollback` — PASS

Evidence:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261228\task480-30072-1798444901158554100-rollback
```

- `open+save`: 794 ms; `task_end`: 3641 ms
- saved post digest differed from the source digest
- rollback restored exact source digest `81423ceb7af85a55ad86c8ee606b45d756a7f75871c427cde0e1577ffbc99654`
- journals=0, shadows=0, `EXCEL.EXE=0`, helper=0

### 4.3 `open_timeout` — PASS (after F2 fix)

Evidence:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261228\task480-22188-1798445569873775100-open-timeout
```

- configured request timeout: 300 ms
- returned `TargetUnresponsive` (`Excel helper writable open failed`)
- bounded cleanup path took 4464 ms including helper grace cleanup
- retained 3 journals: `starting`, `open`, `writing`
- shadows=0; startup recovery returned non-clean and blocked the gate
- final `EXCEL.EXE=0`, helper=0

The 300 ms value was passed via `TASK480_OPEN_TIMEOUT_MS=300`; the harness
default was aligned to 300 ms after this run. Re-running the default is left for
the next human-present session.

### 4.4 `close_timeout` — PASS

Evidence:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261228\task480-30056-1798444971029087800-close-timeout
```

- timeout passed via `TASK480_CLOSE_TIMEOUT_MS=2000` (default aligned to 2000 ms)
- warm-up `close -> shutdown` took 3456 ms
- timed run returned `TargetUnresponsive` in 2227 ms
- journals=0, shadows=0, recovery clean, `EXCEL.EXE=0`, helper=0

In ADR-0121 D7, `close` is the `Writing -> Closing` journal transition and
`shutdown` performs `cleanup_open` (Workbook.Close plus Application.Quit). The
observed timeout was therefore the bounded shutdown cleanup stage after the
unsaved close transition. This is recorded as the real Close lifecycle hang
path for the current protocol.

### 4.5 `quit_timeout` — PASS

Evidence:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261228\task480-12644-1798445116071579900-quit-timeout
```

- timeout passed via `TASK480_QUIT_TIMEOUT_MS=2000` (default aligned to 2000 ms)
- real `write_and_save` succeeded in 816 ms; post-save digest
  `538018a403e64a2a67f0bf1b7d165aa7a1b3627bb2405fb0ecaf0687775beafe`
- committed `finalize_saved` completed (shadow removed, post-save file preserved)
- final shutdown returned `TargetUnresponsive` in 2210 ms
- journals=0, shadows=0, recovery clean, `EXCEL.EXE=0`, helper=0

### 4.6 `host_kill_saved` — PASS

Evidence:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261228\task480-28400-1798445673523300500-host-kill-saved
```

- guest Host PID 13264, helper PID 22096, Excel PID 32512; all identities
  captured before termination
- real `write_and_save` succeeded in 879 ms
- after Host kill, helper and Excel converged to 0
- retained 4 journals and 1 shadow; startup recovery returned non-clean and
  blocked the gate
- `EXCEL.EXE=0`, helper=0, source workbook unchanged

### 4.7 `helper_kill_saved` — PASS (after F3 fix)

Evidence:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261229-final\task480-7452-1798504435202857800-helper-kill-saved
```

- real `write_and_save` succeeded before the helper kill; guest, helper, and
  Excel identities were captured first
- only the verified helper process was terminated
- guest Host exited successfully after stdin EOF was delivered immediately
- retained 4 journals and 1 shadow; startup recovery returned non-clean and
  blocked the gate
- `EXCEL.EXE=0`, helper=0

### 4.8 `rollback_failure_incident` — PASS (after F4 fix)

Evidence:

```text
C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261229-final\task480-7452-1798504445567243700-rollback-failure
```

- real `write_and_save` succeeded, then the verified harness-owned Excel process
  was closed before offline file-drift injection
- rollback returned `VerifyFailed` because the workbook digest differed from the
  recorded post-save baseline
- retained 4 journals and 1 shadow; recovery returned non-clean and the gate
  remained blocked
- drifted workbook SHA-256 stayed `81423ceb7af85a55ad86c8ee606b45d756a7f75871c427cde0e1577ffbc99654`
- `EXCEL.EXE=0`, helper=0

## 5. Final 8/8 confirmation

On `2026-12-29`, the final code passed all eight ignored scenarios in one serial
run:

```text
cargo test -p assistant-agent-core --bin assistant-agent-core \
  excel_t22_runtime::tests::acceptance -- --ignored --nocapture --test-threads=1
test result: ok. 8 passed; 0 failed; 0 ignored; finished in 43.40s
post_full_acceptance_process_count=0
```

All eight scenario directories under
`C:\Users\fexfe\AppData\Local\Temp\task480-evidence-20261229-final` contain
matching `PASS` evidence. No step required manual user intervention, so the
30-second human-intervention wait was not triggered.

## 6. Non-human verification

- `cargo test -p assistant-agent-core --lib excel_t22`: 22 passed
- `cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime`:
  8 passed, 8 ignored
- `cargo test -p assistant-agent-core --test excel_t22_runtime_check`: 2 passed
- `cargo test -p assistant-platform-windows --lib save_helper`: 220 passed
- `cargo test -p assistant-platform-windows --test excel_save_helper_client_binary`:
  4 passed
- `cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime::tests::acceptance
  -- --ignored --nocapture --test-threads=1`: 8 passed, 0 failed, 43.40s
- `cargo clippy -p assistant-agent-core -p assistant-platform-windows --all-targets -- -D warnings`:
  PASSED (existing `clippy::assert_is_empty` unknown-lint warning only)
- `cargo fmt --all --check`: PASSED
- `hygiene`: 646 files, 0 errors, 352 warnings, PASSED
- `check-comments`: 646 files, 0 errors, 80 warnings, PASSED
- `card-check`: 383 files, 0 errors, 846 warnings, PASSED
- `docscan`: 911 files, 0 errors, 183 warnings, PASSED
- `refscan`: 1603 files, 0 errors, 0 warnings, PASSED
- `check-ledger`: PASSED (`plan_date=2026-12-29`, `ledger_last_date=2026-12-29`)
- `git diff --check`: exit 0

No public API, dependency, schema, ADR/spec, ToolBus, `tools.json`, rollback
recipe, or assembly changes are included.

## 7. Merge evidence

- PR: [#1211](https://github.com/snofin18/ai-assistant/pull/1211)
- base: `main`
- head: `54684e8f0cd0ea36b5c735c49d0a4b1a589cf574`
- PR checks: 22/22 completed (21 success + 1 skipped, 0 failed)
- merge: `22a1807f6e68ce33eb21075b74076ae3b3231a9d` at
  `2026-12-29T01:48:46Z`
- post-merge main CI: run `52428076941` completed success
  (10 success + 1 skipped, 0 failed)
- push-run recovery: the known cold-start `excel_save_helper_binary` identity
  flake passed on Windows job rerun; macOS empty-runner cancellations passed on
  job rerun without code or gate changes
