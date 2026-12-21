# T11.131.8a Python dependency scan and deletion ledger

## Decision

**No Python file was deleted or edited in this task.** Deletion is deferred to
the final T11.131.8 phase as requested. The tree still has **322 `.py` files**
(`237` ported, `85` pending test files; `85 + 237 = 322`) after this batch's
15 test-file ports (`100 -> 85` pending).

## Dependency/caller scan (actual command output)

Stored verbatim in `python_dependency_scan.txt`. Summary:

- `port_inventory --check`: `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054
  lines=222794` (all `.py` classified, inventory fresh).
- `python_runtime_gate --root . --list-exceptions`: `PYTHON_RUNTIME_GATE_OK
  files=65 lines=12491 exceptions=16`; zero active hooks/`tools/*.sh`/
  `tests/*.sh`/CI/README direct `.py` tool or Python-test invocations remain.
- 85 pending Python test files remain; the exact sorted list is
  `pending_python_tests.txt` (85 TSV lines: path, target_rust_owner, phase,
  priority, notes; blob well under 8 MiB).
- Live executable Python callers still present (blockers to deletion):
  - 11 existing Rust integration test files spawn `python3`:
    `tests/evidence_lifecycle.rs`, `tests/commit_subject.rs`,
    `tests/xcii230_selector_invariance.rs`, `tests/receipt_lint.rs`,
    `tests/sealed_bench.rs` (also uses `tests/fixtures/sealed/synthetic_compiler.py`),
    `tests/checker_controls.rs`, `tests/xcii228_sealed_freeze.rs`,
    `tests/xcii218_sealed_targets.rs`, `tests/withholding_protocol.rs`,
    `tests/evidence_key.rs`, `tests/xcii227_strata.rs`.
  - 16 documented inline-Python lines in 7 active shell scripts (listed in
    `migration_map.md`; gate allowlist with reasons).
- Naive inventory caller scan also reports documentation references in
  `.githooks/README.md`, `README.md` and migrated scripts' comments citing
  `.py` names; those are not executable calls (gate scans non-comment lines and
  reports zero non-exempt production invocations).

## Remaining exact set

- 85 pending `.py` test files: see `pending_python_tests.txt`.
- 237 ported `.py` files still present in the tree, including the 222 prior
  non-test ports and the 15 tests ported in this batch (kept read-only as the
  deletion ledger records their callers/tests migrated; final removal waits for
  the T11.131.8 deletion phase).

## Deletion steps (after all blockers clear)

1. Port remaining 85 pending Python test files in priority batches and mark
   each `ported` with receipt in `rust-port-inventory.overrides.json`; confirm
   zero live Python callers in tests.
2. Migrate the 11 existing Rust test files above to the native binaries
   (and replace `tests/fixtures/sealed/synthetic_compiler.py` with a native/
   shell fixture) so `cargo test` needs no Python runtime.
3. Port or replace the 16 allowlisted inline Python helpers in the 7 scripts;
   shrink the gate allowlist to empty.
4. Re-run `python_runtime_gate --root .` (must be `exceptions=0`),
   `port_inventory --write`, `port_inventory --check`, and the focused/integration
   test suite.
5. Only then remove `.py` files in an explicit deletion commit/branch step,
   update overrides/inventory and verify no live callers remain; never remove
   `.py` files that still back a live caller or gate exception.
