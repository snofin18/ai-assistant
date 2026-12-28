# Excel T2.2 wired runtime crash/hang acceptance (partial)

Date: 2026-12-28
Status: **Review / human-present execution paused**
Baseline: `origin/main` `4c8478204376688f57eb3a475a5679f8cdd8ca0a` (TASK-479 Done evidence)
Scope: TASK-480 human-present real Excel/COM acceptance of the TASK-478
`WindowsExcelT22WiredRuntime`

## 1. Result

The repository-contained, default-ignored harness is implemented and six real
scenarios have passed:

1. `finalize_saved`
2. `rollback`
3. `open_timeout`
4. `close_timeout`
5. `quit_timeout`
6. `host_kill_saved`

Two scenarios remain intentionally unexecuted because the human paused
human-present acceptance for this session:

1. `helper_kill_saved`
2. `rollback_failure_incident`

Therefore TASK-480 remains **Review**, not Done. Production `tools.json`,
ToolBus, rollback recipe, and assembly remain closed.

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

## 5. Not executed in this session

Per the latest user instruction, human-present acceptance is paused until the
next human instruction. The following remain to be run:

1. `test_windows_excel_t22_wired_acceptance_helper_kill_saved`
   - save a real workbook, kill only the helper, verify Excel convergence,
     retain saved journal/shadow, and verify blocked recovery gate;
2. `test_windows_excel_t22_wired_acceptance_rollback_failure_incident`
   - save a real workbook, inject workbook file drift, invoke rollback,
     verify `VerifyFailed`, retained journal/shadow, and blocked gate.

No claim is made that those two scenarios passed.

## 6. Non-human verification

- `cargo test -p assistant-agent-core --lib excel_t22`: 22 passed
- `cargo test -p assistant-agent-core --bin assistant-agent-core excel_t22_runtime`:
  8 passed, 8 ignored
- `cargo test -p assistant-agent-core --test excel_t22_runtime_check`: 2 passed
- `cargo test -p assistant-platform-windows --lib save_helper`: 220 passed
- `cargo test -p assistant-platform-windows --test excel_save_helper_client_binary`:
  4 passed
- `cargo clippy -p assistant-agent-core -p assistant-platform-windows --all-targets -- -D warnings`:
  PASSED (existing `clippy::assert_is_empty` unknown-lint warning only)
- `cargo fmt --all --check`: PASSED
- `hygiene`: 646 files, 0 errors, 352 warnings, PASSED
- `check-comments`: 646 files, 0 errors, 80 warnings, PASSED
- `card-check`: 383 files, 0 errors, 846 warnings, PASSED
- `docscan`: 911 files, 0 errors, 183 warnings, PASSED
- `refscan`: 1603 files, 0 errors, 0 warnings, PASSED
- `check-ledger`: PASSED (`plan_date=2026-12-28`, `ledger_last_date=2026-12-28`)
- `git diff --check`: exit 0

No public API, dependency, schema, ADR/spec, ToolBus, `tools.json`, rollback
recipe, or assembly changes are included.
