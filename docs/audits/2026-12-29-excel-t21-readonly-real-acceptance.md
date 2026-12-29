# Excel T2.1 four read Tool real COM convergence acceptance

Date: 2026-12-29
Status: **Done evidence / PR #1213 merged; post-merge main CI success**
Scope: TASK-481 human-present real Excel/COM acceptance for the private Excel T2.1
read-only handlers and platform runtime adapter

## 1. Result

The repository-internal default-ignored T2.1 acceptance entry passed:

- single cycle: `1 passed; 0 failed; finished in 4.30s`
- ten cycles: `1 passed; 0 failed; finished in 45.28s`, with `run-01` through
  `run-10` all present
- final `EXCEL.EXE=0`; source fixture and every working copy kept the same
  size, mtime, and SHA-256

Production `tools.json`, rollback recipes, ToolBus registration, and assembly
remain unchanged and closed.

## 2. Fixture And Evidence

Fixture:

```text
C:\Users\fexfe\AppData\Local\Temp\task481-excel-t21-readonly-20261229.xlsx
bytes=4919
sha256=fcbf970776031cee383ee7c25e34f511b62eb336ab227f6d14f1c396a9d74d64
```

The fixture contains `Sheet1!A1:B2` numeric/formula/text data and a
workbook-scoped named range `SalesData` referring to `Sheet1!$A$1:$B$2`.

Single evidence root:

```text
C:\Users\fexfe\AppData\Local\Temp\task481-evidence-20261229-final-single\task481-8372-1798514835386058900-single
```

Ten-cycle evidence root:

```text
C:\Users\fexfe\AppData\Local\Temp\task481-evidence-20261229-final-ten\task481-28572-1798514839947391300-ten
```

Each cycle creates a fresh working copy under `run-NN/workbook.xlsx` and logs
`mtime_unchanged=true`, the SHA-256, `open_worksheets=1`, `range_cells=4`,
`summary_sum=10`, and `final_excel_exe=0`.

## 3. Defects Found And Fixed

### F1: non-UTF-8 `tasklist.exe` output in the harness

The first harness attempt failed before Excel started because Chinese Windows
`tasklist.exe` output is not UTF-8. The harness now performs lossy decoding and
parses only the ASCII `EXCEL.EXE` CSV rows; process preflight remains fail-closed.

### F2: relative platform cell coordinates were treated as worksheet-absolute

The first real Excel launch failed with:

```text
ExcelT21Error { code: UserInteraction, message: "runtime cell coordinate is outside the returned range" }
```

The Windows runner documents `ExcelRuntimeCell.row/column` as one-based
coordinates relative to the returned range. `map_range_snapshot` copied them
directly into the domain `RuntimeCell`, while the T2.1 handlers compare cell
coordinates against worksheet-absolute A1 bounds. Range reads starting below
row 1 or after column A therefore failed.

Fix:

- `map_range_snapshot` parses the returned range address and offsets each
  relative cell by that range origin;
- `validate_range_shape` now validates domain cells against the absolute
  `range_start..range_end` bounds and the address dimensions;
- `test_excel_t21_platform_runtime_offsets_relative_range_cells` covers the
  offset and rejects relative coordinates in the domain snapshot;
- no production module graph, public API, schema, or dependency changed.

## 4. Coverage

Both ignored entries execute the four private T2.1 handler paths over the real
`PlatformExcelT21Runtime<ExcelComRunner>`:

1. `excel.workbook.open`
2. `excel.workbook.read`
3. `excel.range.read` with `value2`, `formula`, and `text`
4. `excel.range.summarize`

They also verify:

- a valid `SalesData` summary (`count=4`, `non_numeric_count=1`, `sum=10`,
  `min=2`, `max=5`);
- cross-task use of a real session token returns `ToolInvalidArgs`;
- each failed/returning cycle calls handler `shutdown`, waits for
  `EXCEL.EXE=0`, and only then advances;
- source fixture bytes are unchanged after all cycles.

## 5. Verification

- `cargo fmt --all --check`: PASSED
- `cargo test -p assistant-agent-core --lib excel_t21_acceptance`: 0 passed,
  0 failed, 2 ignored (the two real acceptance entries)
- `cargo test -p assistant-agent-core --lib excel_t21`: 117 passed, 0 failed,
  3 ignored
- `cargo test -p assistant-agent-core --lib test_excel_t21_platform_runtime`:
  13 passed, 0 failed, 1 ignored
- `cargo clippy -p assistant-agent-core --all-targets -- -D warnings`: PASSED
  (only the existing `clippy::assert_is_empty` unknown-lint diagnostic)
- `cargo test --workspace -- --skip test_excel_save_helper_binary --skip
  test_supervisor_ --skip test_recovery_termination_ --skip
  test_controlled_process_drop_`: PASSED (host-only known PowerShell wait
  exclusions; hosted CI runs the unfiltered workspace)
- `hygiene`: 647 files, 0 errors, 352 warnings, PASSED
- `check-comments`: 647 files, 0 errors, 80 warnings, PASSED
- `card-check`: 384 files, 0 errors, 855 warnings, PASSED
- `docscan`: 913 files, 0 errors, 183 warnings, PASSED
- `refscan`: 1606 files, 0 errors, 0 warnings, PASSED
- `check-ledger`: 0 errors, 0 warnings, PASSED
- `git diff --check`: PASSED
- PR/CI/merge and post-merge main CI are recorded by the implementation PR and
  independent Done-evidence backfill.

## 7. Merge Evidence

- PR: [#1213](https://github.com/snofin18/ai-assistant/pull/1213)
- head: `698b9caf98d3b4c69d536620e7f7d015f2b3f577`
- checks: 22/22 completed (21 success + 1 skipped, 0 failed)
- merge: `926bd835b99f4753ea3ab57417ed5e9ad94a62c3` at
  `2026-12-29T04:20:13Z`
- post-merge main CI: run `52447888902` completed success (10 success + 1 skipped,
  0 failed); push-run macOS empty-runner cancellation recovered by job rerun

## 6. Boundary

This card changes only test-only T2.1 acceptance/mapping code and governance
records. It does not modify production code, public APIs, dependencies,
`Cargo.toml`/`Cargo.lock`, schemas, `tools.json`, rollback recipes, ToolBus, or
assembly. Production T2.1 elevation remains the next contract-bounded step.
