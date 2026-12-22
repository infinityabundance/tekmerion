# T11.131.8e — fifth Python test batch ported to native Rust (no Python runtime)

Task: T11.131.8e. Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging`.
Start HEAD: `b6cf695207c8c032d3fad0490d3f9f8fac35166f`. Changes are in the working tree
for orchestrator verification and publication; this subagent made no commit, branch or
push. No `.py` file was added, edited, renamed or deleted. No protected proof/answer path
was opened; `research/axis-a/proof-consultations.jsonl` remains at 0 lines.

## Deliverables

- `tests/t11_131_8e_python_test_batch.rs` — integration target declaring the shared
  support module and the 15 batch modules under `tests/t11_131_8e_batch/` (248 native
  tests total; matrix in `research/receipts/t11_131_8e-measurements/test_port_matrix.md`).
- `tests/t11_131_8e_support/mod.rs` — bounded `TempDir`, native binary path/run helpers,
  `rustc` compile helpers, JSON/PValue parsers and git helpers. No Python interpreter.
- `tests/t11_131_8e_batch/*.rs` — 15 modules (listed in the matrix).
- Minimal library changes:
  - `src/tools/lifecycle_perf_receipt.rs`: `build_probe_run` and `validate_capture` made
    `pub` so the ported test can exercise the same helpers the Python test imported.
  - `src/tools/linear_bound_cert.rs`: helper functions/type (`R`, `guard_path`,
    `canonical_pretty`, `BoundSystem`, `parse_system_text`, `verify_certificate_text`,
    `solve_system`, `native_equality_certificate`, `build_report`, `verify_report`)
    made `pub`. No behaviour change.
  - `src/tools/math_state_snapshot.rs`: added a `#[doc(hidden)]` test-only store
    fingerprint hook (`set_store_fingerprint_hook_for_test` /
    `clear_store_fingerprint_hook_for_test`) mirroring the Python prototype's
    `_store_fingerprint` monkeypatch; `FiringControl::check` now wraps provider and cold
    replay errors as `refusal("firing-control-cold-failed", ...)` with
    `failed_closed = true` (parity fix).
- `research/rust-port-inventory.overrides.json` — the 15 rows marked `ported` with this
  receipt, target owner `tests/t11_131_8e_python_test_batch.rs`, and per-module notes.
- `research/rust-port-inventory.{json,md}` regenerated with
  `target/debug/port_inventory --write`; `--check` passes. Pending decreased 40 -> 25;
  ported increased 282 -> 297.
- `research/rust-port-acceptance-matrix.{json,md}` regenerated with
  `target/debug/port_acceptance --root . --write`; `--check` passes. The acceptance
  gate expectations in `tests/t11_132_4_port_acceptance.rs` were updated from 282/40 to
  297/25.
- `research/receipts/t11_131_8e-measurements/` — raw command outputs and summaries.

## Test-port matrix

Full per-file table (`Python file -> Rust module -> tests -> parity notes/limits`) is in
`research/receipts/t11_131_8e-measurements/test_port_matrix.md`. Counts from
`cargo test -- --list` (`test_counts.txt`):

```text
     22 assurance_lifecycle
     24 dsfb_discovery
     17 failure_store
     12 incremental_dsfb
      9 instruction_sim_cache
      6 lemma_cache
     17 lifecycle_perf_receipt
     14 linear_bound_cert
      7 marginal_cost
      9 mathematical_transaction
     29 math_state_snapshot
     23 research_scheduler
     27 tekmerion_api
     23 todo_tracker
      9 todo_tracker_cli
     248 tests, 0 benchmarks
```

### Fixture drift adaptations (investigated, not weakened)

Four committed fixtures drifted after the original Python tests were written; the port
keeps exact assertions against the current committed state and records the difference:

1. `dev/dsfb_discovery/test_discovery.py` expected substitution variants to be
   `emitted-unchecked` with null `conclusion_sha256`. The committed
   `research/experiments/xcii464/variant-manifest.json` (T11.90.19) has all 150 variants
   `checked` and bound conclusion digests. The port asserts `checked` and a 64-hex
   conclusion digest for every substitution variant and `checked` for all 150 variants.
2. `dev/test_research_scheduler.py` hardcodes 642/641/343/299/248 counts. The committed
   `research/axis-a/coverage.csv` and `coverage-summary.json` now report 619 unsupported,
   618 capability-mapped, 335 arm / 284 x86 and 238 family subclusters (later official
   closes and the T11.109.10 rows). The port asserts those exact current values and keeps
   the summary/coverage cross-checks.
3. `dev/todo_tracker/tests/test_tracker.py` equates census duplicates with
   `dev/todo_tracker/duplicates_review.json`. The current committed `TODO.md` has 0
   duplicate identifiers while the decisions file retains 47 historical entries (the
   Python test has the same mismatch at this HEAD). The port asserts 0 duplicates / 47
   decisions, validates every historical decision row (rationale, verdict, derived_id),
   and keeps the review/rename application invariants.
4. `dev/test_failure_store.py` compares freshly seeded event ids/index with the committed
   store by exact equality. The committed store predates the T11.134.5 correction appended
   to `research/receipts/xcii455-modular-close.md`, which changes only that receipt's
   provenance digest in the two n25519 events (and their content addresses / parent id).
   The port verifies all 10 events match by attempt; normalises only that one recorded
   receipt digest and parent attempt; asserts every other field byte-equal; asserts only
   the two n25519 events differ in address; asserts the committed index rebuilds exactly
   from committed records; and asserts the freshly seeded index is deterministic with
   matching counts.

### Honest parity limits

- `math_state_snapshot.rs` replaces the Python test's in-process monkeypatch of
  `_store_fingerprint` with a `#[doc(hidden)]` test-only hook on the native store. The
  production CLI never sets it.
- The fd-isolation probe in `math_state_snapshot.rs` is a native Rust program compiled
  once with `rustc`; it emulates `subprocess.run(close_fds=True)` by marking inherited
  fds >= 3 `FD_CLOEXEC` in the child before execution and clearing `FD_CLOEXEC` on the
  deliberately passed pipe fd.
- `instruction_sim_cache.rs` / `lemma_cache.rs` use a write-data copy helper with default
  permissions to match `shutil.copyfile` (Rust `fs::copy` also copies source mode 0444,
  which made a later rewrite fail with `EACCES`).
- `incremental_dsfb.rs` increments large decimal coefficients with string arithmetic
  because Python `int()` is arbitrary precision and the fold4 coefficient exceeds `i64`.
- `failure_store.rs` and `todo_tracker.rs` document the stale committed fixture details
  above; no assertion was removed to obtain a pass.

## Memory / cap history and actual test commands

`free -g` during the batch run (`free_g_before_gates.txt`; `free_g_after_tests.txt` and
`free_g_late_check.txt` show 15–16 GB available as background usage moved):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         109          15           0           1          16
Swap:            125         125           0
```

Build attempts (all sequential `-j1`, no other heavy job):

- `5000M` with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 ...`:
  **rustc-LLVM OOM** while compiling the `tekmerion` lib
  (`rustc-LLVM ERROR: out of memory / Allocation failed`, SIGABRT,
  `cap.sh: ... rc=101 sampled_group_peak_rss_kb=3983780 max_process_vmhwm_kb=3962980`;
  full log `build_attempt_5000M_llvm_oom.txt`).
- `5300M` with `CARGO_PROFILE_TEST_DEBUG=1` (operator typo in that attempt): **rustc-LLVM
  OOM**, SIGABRT (`rc=101`, `sampled_group_peak_rss_kb=4365796`;
  `build_attempt_5300M_test_debug_llvm_oom.txt`).
- `5300M` with `CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
  CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_PROFILE_DEV_DEBUG=0
  CARGO_PROFILE_DEV_CODEGEN_UNITS=16`: compiled successfully
  (`preflight available_gb=17 ... verdict=allow`; `Finished test profile` in 35.33 s;
  `cap.sh: ... rc=0 sampled_group_peak_rss_kb=570560 max_process_vmhwm_kb=408324
  elapsed_s=35.437`; `build_attempt_5300M_success.txt`).
- First test run found 17 failures (231 passed / 17 failed; `cargo_test_8e_initial_17_failures.txt`);
  after fixing the port issues and documenting the fixture drift, the final batch run
  passed (below).

Final batch test command (full log `cargo_test_8e.txt`; tail):

```text
$ tools/cap.sh --timeout 900 5300M -- env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo test --offline -j1 --test t11_131_8e_python_test_batch
cap.sh: preflight memory available_gb=16 requested_cap_kb=5427200 required_available_kb=16281600 safety_factor=3 verdict=allow override=0
...
test result: ok. 248 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 41.08s
cap.sh: group=2864960 rc=0 sampled_group_peak_rss_kb=425192 max_process_vmhwm_kb=387560 elapsed_s=44.181
```

Memory refusal recorded when available dipped to 15 GB (`cap_refusal_probe.txt`; the
7d related run was then retried at 5120M):

```text
cap.sh: REFUSE: available=15G (15728640 kB) < 3x requested cap (5427200 kB; need 16281600 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=15 requested_cap_kb=5427200 required_available_kb=16281600 safety_factor=3 verdict=refuse override=0
```

Gate suites (all run sequentially under `tools/cap.sh`; logs in measurements/):

```text
t11_132_1_oracle_parity:      running 6 tests; test result: ok. 6 passed; 0 failed; 0 ignored
t11_132_4_port_acceptance:    running 2 tests; test result: ok. 2 passed; 0 failed; 0 ignored
t11_132_5_python_independence: running 2 tests; test result: ok. 2 passed; 0 failed; 0 ignored
```

Directly related suites (source changed: lifecycle_perf_receipt, linear_bound_cert,
math_state_snapshot):

```text
t11_131_3_measurement_tools:             13 passed; 0 failed (5300M, available_gb=16)
t11_131_7d_cache_prediction_snapshot...: 10 passed; 0 failed (5120M, available_gb=15)
t11_131_7c_arithmetic_lattice_policy...:  8 passed; 1 failed (5300M, available_gb=16)
    pre-existing unrelated failure: bounded_parallel_bench_stub_parity_and_refusals
    differs only in `tool_sha256` because `tools/bounded_parallel.rs` changed after the
    fixture was recorded (verified manually: diff has only that one line); the
    `linear_bound_cert_parity_and_refusals` test in this suite passed.
t11_131_2a_reference_api_core:           10 passed; 2 failed (5120M, available_gb=16)
    pre-existing unrelated failures: api_parity_fixtures_match_byte_for_byte differs
    only in the capabilities-result schema sha256 (schema updated by T11.133.7 after the
    fixture), and tool_cli_parity_fixtures reports the known xcii455 provenance drift
    in the committed failure store; neither is caused by this batch.
```

No `.py` oracle in `research/rust-oracle-manifest.json` was modified; `jq '.oracles | length'`
is 12.

## Inventory and acceptance regeneration (actual outputs)

Inventory before (`git show HEAD:research/rust-port-inventory.json`,
`port_inventory_before.txt`):

```json
{ "pending": 40, "ported": 282 }
322 files, 9163054 bytes, 222794 lines
```

Inventory after (`port_inventory_after.txt` and write/check logs):

```json
{ "pending": 25, "ported": 297 }
```

```text
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=536993 markdown_bytes=51085
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=536993 markdown_bytes=51085
PORT_ACCEPTANCE_WRITE_OK rows=322 ported=297 pending=25 json_bytes=1112175 markdown_bytes=68348
wrote ./research/rust-port-acceptance-matrix.json and ./research/rust-port-acceptance-matrix.md
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=297 pending=25 json_bytes=1112175 markdown_bytes=68348
```

## Governance checks

```text
PYTHON_RUNTIME_GATE_OK files=65 lines=12500 exceptions=16
schema_conformance --root . --json: ok=true, breaking_changes=0, additive_changes=0, schema_count=50, errors=[]
receipt_lint research/receipts: receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts (rc=0; receipt_lint.txt)
git status --porcelain -- '*.py' and git diff --name-only -- '*.py': empty (py_changes.txt, 0 bytes)
research/axis-a/proof-consultations.jsonl: 0 lines (proof_consultations_lines.txt)
python_free_scan.txt: 0 matches (no Python invocation in the new test/support files)
```

Evidence blob sizes (`new_blob_sizes.txt`): the largest changed/added blob is
`research/rust-port-acceptance-matrix.json` at 1,112,175 bytes; no new/changed blob
exceeds 8,388,608 bytes.

## Working-tree files

Modified: `research/rust-port-inventory.overrides.json`,
`research/rust-port-inventory.json`, `research/rust-port-inventory.md`,
`research/rust-port-acceptance-matrix.json`, `research/rust-port-acceptance-matrix.md`,
`src/tools/lifecycle_perf_receipt.rs`, `src/tools/linear_bound_cert.rs`,
`src/tools/math_state_snapshot.rs`, `tests/t11_132_4_port_acceptance.rs`.
Added: `tests/t11_131_8e_python_test_batch.rs`, `tests/t11_131_8e_support/mod.rs`,
`tests/t11_131_8e_batch/` (15 modules), `research/receipts/t11_131_8e-python-test-batch.md`,
`research/receipts/t11_131_8e-measurements/`.

Unverified/blocked: none in the new batch (248/248 native tests pass). The two related
suites above have pre-existing unrelated failures, recorded verbatim with their observed
cause.
