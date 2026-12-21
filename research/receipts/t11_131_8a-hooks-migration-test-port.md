# T11.131.8a — hook/script migration to native Rust, no-new-Python/no-runtime gates, and first Python-test batch port

Task: T11.131.8a. Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging`.
Working tree started clean at `6657bb49`. No branch switch, commit or push was
performed by this task; all changes remain in the working tree for orchestrator
publication. No `.py` file was added, edited or deleted. No protected proof or
answer path was opened; `research/axis-a/proof-consultations.jsonl` remains 0
lines.

## Deliverables

Native Rust:

- `tools/run_native.sh` — native binary resolver (release -> debug -> offline
  cargo run fallback, preserving argv/stdout/stderr/exit status).
- `src/tools/python_runtime_gate.rs` + `src/bin/python_runtime_gate.rs` — active
  surface gate (hooks, `tools/*.sh`, `tests/*.sh`, CI workflows, README,
  Makefile-like files). It fails closed on: a `.py` tool invocation where a
  native binary exists (`python-invocation-native-available`), any Python test
  invocation (`python-test-invocation`), and any other Python runtime
  invocation (`python-runtime-invocation`) unless it matches an exact documented
  legacy exception. Direct `.py` tool/test invocations are never allowlistable.
- `src/tools/script_support.rs` + `src/bin/script_support.rs` — native helpers
  replacing inline Python in migrated wrappers: `problem-query`, `csv-field`,
  `barrier-log init/validate/set-exit`, `json-set`.
- `src/tools/ots_status.rs` — fixed `unified_diff` prefix/suffix arithmetic
  underflow exposed by the ported `test_t11_118_8_ots_status.py` tamper test
  (now returns rc=1 and the expected `status file differs` diagnostic instead
  of panicking).
- `src/tools/mod.rs` declares the two new modules.
- `src/tools/port_inventory.rs` excludes this task's receipt, measurements,
  test batch, support and gate test from caller scanning.

Migrated live callers (full map in
`research/receipts/t11_131_8a-measurements/migration_map.md`):

- `.githooks/commit-msg`, `.githooks/pre-commit`, `.githooks/README.md` — both
  hooks run native `commit_attribution` then `commit_subject_check` through
  `tools/run_native.sh`; trailer-before-subject order and `--staged` safety
  preserved.
- `.github/workflows/ci.yml` — Python setup removed; native Rust build and
  `target/debug/claim_range_check --since-tag`; range-auditor Rust test; native
  `evidence_dimensions --check-bundle`; new `python_runtime_gate` CI step.
- `README.md` — reproduce commands use native `./target/debug/evidence_dimensions`
  (`--check-bundle` re-hashes manifest members); inline Python removed.
- `tools/cap.sh`, `tools/cap_rss.sh`, `tools/mem_guard.sh` — `mem_policy.py` ->
  native `mem_policy`; `rss_sampler.py` -> native `rss_sampler`; fail-closed
  missing-binary refusal and argument/exit contracts retained.
- `tools/build_sealed_clean_image.sh`, `tools/export_proof_dag.sh`,
  `tools/xcii323_strict_dryrun.sh` — native `sealed_clean_image`,
  `proof_dag_build`, `strict_endpoint`.
- `tools/xcii319_try_muladd.sh`, `tools/sealed_capture.sh` — native
  `library_trust_guard`, `attempt_ledger` (init/record/finalize/validate),
  `script_support problem-query` and `csv-field` (fallback/trim/lower
  preserved).
- `tools/sealed_capture_binding.sh` — shell arg/usage checks retained; native
  `sealed_capture_binding` lookup/extract executes the logic.
- `tools/sealed_readbarrier.sh` — native `validate_barrier_manifest --nul` and
  `script_support barrier-log` init/validate/set-exit.
- `tools/sealed_jail_selftest.sh` — two tamper fixture mutations use
  `script_support json-set`; 3 decode/attestation heredocs remain allowlisted.
- `tests/cap_defaults.sh` — Python compile checks replaced by native Rust source
  presence checks for the four ported tools.

Tests and fixtures:

- `tests/t11_131_8a_python_test_batch.rs` + `tests/t11_131_8a_support/mod.rs` +
  `tests/t11_131_8a_batch/{todo_governance,reference_claims,sealed_evidence,measurement_reports}.rs`
  — port of 15 Python test files, 103 native Rust tests (matrix in
  `research/receipts/t11_131_8a-measurements/test_port_matrix.md`). Only bounded
  temp fixtures and committed read-only reports; no Python at test time.
- `tests/t11_131_8a_python_runtime_gate.rs` — 9 tests: real repository gate +
  inventory check, negative native-available test invocation, negative Python
  test/inline invocation, allowlist exactness, new unclassified `.py` fixture
  refusal, `script_support` helper tests, migrated-surface assertions.

Inventory/ledger:

- `research/rust-port-inventory.overrides.json` — 15 test rows marked `ported`
  with this receipt, actual target owner and honest notes; regenerated
  `research/rust-port-inventory.{json,md}`; `--check` passes.
- `research/receipts/t11_131_8a-measurements/` — migration map, test matrix,
  dependency scan/deletion ledger, all command logs and scratch outputs. Every
  new/changed blob is below 8,388,608 bytes (`new_blob_sizes.txt`).

Honest limits and blockers:

- 85 pending Python test files remain; exact list in
  `pending_python_tests.txt`; all new/changed blobs are below 8,388,608 bytes
  (largest new file 37,666 bytes; see `new_blob_sizes.txt`).
- 11 existing Rust integration test files still spawn `python3` (listed in the
  deletion ledger) and are the main remaining runtime blockers; no Python file
  was deleted because live callers remain and deletion is deferred to the final
  T11.131.8 phase.
- 16 inline-Python lines in 7 active scripts are allowlisted with exact reasons
  (`migration_map.md`); direct `.py` tool/test invocations are refused by the
  gate without exception.
- Pre-existing tree drift preserved honestly: committed
  `x86-bignum-madd-checked.claim.json` is STALE against the committed
  construction record (ported test asserts STALE and tests ESTABLISHED with a
  temporary claim carrying the current real record digest); committed
  `research/experiments/xcii708/report.{json,md}` is stale versus current arith
  inputs (same Python `--check` MISMATCH rc=1 recorded by T11.131.7h; fresh
  render determinism is asserted). Real OTS checks in the ported test use a
  clean temp root exposing only `research/` because synthetic
  `tests/fixtures/**/*.ots` files otherwise pollute anchor discovery; no
  production discovery behaviour was changed for fixtures.
- `tests/test_commit_attribution.py`'s hook assertion was updated to verify the
  migrated native `commit_attribution`/`commit_subject_check` calls and absence
  of `python3` (the old assertion checked the removed Python hook strings).
- `tests/test_xcii708_report.py`'s `--check` expectation was updated to the
  current stale-report MISMATCH rc=1 matching the recorded Python behaviour.

## Commands and verbatim outputs

`free -g` before build (`research/receipts/t11_131_8a-measurements/free_g_before_build.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          69          50           0           6          56
Swap:            125         125           0
```

`free -g` before tests (`free_g_before_tests.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          69          49           0           7          55
Swap:            125         125           0
```

Full `cargo build --offline` under the 8G cap (log `cargo_build_full.txt`;
exit rc=0; tail shown):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline
    Finished `dev` profile [unoptimized] target(s) in 11.00s
cap.sh: group=285349 rc=0 sampled_group_peak_rss_kb=7111460 max_process_vmhwm_kb=389980 elapsed_s=11.129
```

Inventory write/check (`port_inventory_write.txt`, `port_inventory_check.txt`):

```text
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=468385 markdown_bytes=50913
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=468385 markdown_bytes=50913
```

Gate on the repository (`python_runtime_gate_real.txt`; summary line):

```text
$ target/debug/python_runtime_gate --root . --list-exceptions
...
PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16
```

Negative gate fixtures (`gate_negative_fixture.txt`,
`port_inventory_negative_fixture.txt`; both rc=1):

```text
$ target/debug/python_runtime_gate --root .bench/t11_131_8a/negative_gate
PYTHON_RUNTIME_GATE_ERROR python-invocation-native-available tools/run.sh:2: Python invocation has a native Rust binary: python3 tools/foo.py
PYTHON_RUNTIME_GATE_FAIL files=1 lines=2 problems=1 codes=python-invocation-native-available exceptions=0
rc=1
$ target/debug/port_inventory --root .bench/t11_131_8a/negative_py --check
PORT_INVENTORY_ERROR unclassified-python new_script.py: Python file is not matched by built-in rules or overrides
PORT_INVENTORY_CHECK_FAIL problems=1 codes=unclassified-python
rc=1
```

Hook migration demonstration (`hook_migration_demo.txt`):

```text
$ sh .githooks/commit-msg .bench/t11_131_8a/msg_ok.txt
PASS subject="T11.131.8a: migrate live hooks to native binaries" reason=no-claim-word
rc=0

$ sh .githooks/commit-msg .bench/t11_131_8a/msg_bad.txt
commit_attribution: forbidden co-author trailer at line 3: Co-authored-by: Example <example@example.com>
commit_attribution: remove co-author trailers before committing
rc=1

$ printf "T11.131.8a: benign pre-commit message\\n" | sh .githooks/pre-commit
PASS subject="T11.131.8a: benign pre-commit message" reason=no-claim-word
rc=0
```

Script migration demonstration (`script_migration_demo.txt`):

```text
$ tools/run_native.sh "$PWD" script_support problem-query --problems .bench/t11_131_8a/binding/problems.json --task arm.example.T_TASK --out .bench/t11_131_8a/binding/query.txt
rc=0
$ cat .bench/t11_131_8a/binding/query.txt
`!x. x = x`
$ tools/sealed_capture_binding.sh lookup --task arm.example.T_TASK --manifest .bench/t11_131_8a/binding/manifest.json
expected_source=manifest
derive_expected=1
object_sha256=0000000000000000000000000000000000000000000000000000000000000001
statement_sha256=0000000000000000000000000000000000000000000000000000000000000002
object_path=obj.o
rc=0
$ tools/sealed_capture_binding.sh lookup --task missing --manifest .bench/t11_131_8a/binding/manifest.json
sealed-binding: no sealed manifest entry for missing in .bench/t11_131_8a/binding/manifest.json
rc=4
```

New Rust gate/helper tests (log `cargo_test_new_batch.txt`, rc=0):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --offline --test t11_131_8a_python_test_batch --test t11_131_8a_python_runtime_gate
     Running tests/t11_131_8a_python_runtime_gate.rs ...
running 9 tests
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.16s
     Running tests/t11_131_8a_python_test_batch.rs ...
running 103 tests
test result: ok. 103 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.71s
```

Existing relevant Rust tests (log `cargo_test_existing_relevant.txt`, rc=0):

```text
     Running tests/t11_131_0_1_inventory_foundation.rs ...
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/t11_131_2a_reference_api_core.rs ...
running 12 tests
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.69s
     Running tests/t11_131_5_governance_tools.rs ...
running 10 tests
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.90s
     Running tests/t11_131_7h_experiments_batch3.rs ...
running 11 tests
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.38s
```

Script migration regression test (`cap_defaults.txt`, rc=0):

```text
$ bash tests/cap_defaults.sh
cap_defaults tests: 39 passed, 0 failed
ALL PASS
```

Dependency/caller scan (`python_dependency_scan.txt`): see the file for the
verbatim `grep`/`jq` output; summary: 85 pending Python tests, 11 existing Rust
test files with `Command::new("python3")`, 16 allowlisted inline-Python script
lines, zero CI/README `.py` invocations. No Python file deleted or edited;
deletion ledger in `deletion_ledger.md` with exact remaining set and steps.

`python3 tools/receipt_lint.py`:

```text
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
```

`git diff --stat` (tracked modifications; new files are untracked and listed in
`git status --short` in measurements):

```text
$ git diff --stat
 .githooks/README.md                         |  17 +-
 .githooks/commit-msg                        |   7 +-
 .githooks/pre-commit                        |   6 +-
 .github/workflows/ci.yml                    |  47 +--
 README.md                                   |  21 +-
 research/rust-port-inventory.json           | 432 +++++++++++-----------------
 research/rust-port-inventory.md             | 132 ++++-----
 research/rust-port-inventory.overrides.json |  92 +++++-
 src/tools/mod.rs                            |   2 +
 src/tools/ots_status.rs                     |  18 +-
 src/tools/port_inventory.rs                 |   6 +
 tests/cap_defaults.sh                       |  12 +-
 tools/build_sealed_clean_image.sh           |   4 +-
 tools/cap.sh                                |   9 +-
 tools/cap_rss.sh                            |  28 +--
 tools/export_proof_dag.sh                   |   2 +-
 tools/mem_guard.sh                          |   9 +-
 tools/sealed_capture.sh                     |  63 +---
 tools/sealed_capture_binding.sh             |  91 +-----
 tools/sealed_jail_selftest.sh               |  20 +--
 tools/sealed_readbarrier.sh                 |  55 +---
 tools/xcii319_try_muladd.sh                 |  12 +-
 tools/xcii323_strict_dryrun.sh              |   4 +-
 23 files changed, 469 insertions(+), 620 deletions(-)
```

## Orchestrator verification addendum

Re-run after subagent return, under `tools/cap.sh` where heavy:

- `target/debug/python_runtime_gate --root . --list-exceptions`:
  `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16`.
- `target/debug/port_inventory --check`:
  `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=468385 markdown_bytes=50913`.
- `bash tests/cap_defaults.sh`: `39 passed, 0 failed`, `ALL PASS`.
- `cargo test --offline --test t11_131_8a_python_test_batch
  --test t11_131_8a_python_runtime_gate` under 8G cap:
  `103 passed` + `9 passed`, rc=0, peak group RSS 146,448 kB.
- `cargo test --offline --test t11_131_3_measurement_tools` under 8G cap:
  `13 passed`, rc=0.
- `src/tools/ots_status.rs` fix: anchor discovery now skips `tests/` in both
  `git ls-files` filtering and the walk fallback; synthetic `.ots` fixtures
  under `tests/fixtures/` are not anchors. Added
  `test_ots_fixtures_under_tests_are_not_anchors` (real repo + walk-root
  checks); OTS subset `13 passed`. `target/debug/ots_status --check`:
  `SUMMARY: anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7
  upgraded_files=14` and `ots_status: OK`.
- `lifecycle_perf_receipt --capture` (recaptured because committed
  `src/tools/arith_derive/exact_int.rs` changed in T11.131.7c after the last
  capture; both Python and Rust tools refused the stale capture):
  `capture=ok path=research/receipts/xcii739-lifecycle-perf-capture.json runs=2
  tools_absent=7`; rebuilt receipt (`runs=3 stages=10`) and refreshed the
  affected `tests/fixtures/t11_131_3/{lifecycle_perf_receipt,memory_ledger,
  performance_ambitions_report}` snapshots; fresh-check assertions updated from
  drift rc=1 to fresh rc=0 because the regenerated committed outputs are now
  fresh.
- Added T11.131.8 progress note to `TODO.md` (`[~]`); regenerated with native
  binaries: `todo_index`, `research_dashboard`, `marginal_cost`,
  `coverage_frontier`, `coverage_frontier_metamorphic`, `lifecycle_perf_receipt`,
  `performance_ambitions_report`, `ots_status --write`, `memory_ledger build`
  (`bytes=7932725 sha256=dbdef8f39a80532d33ded0dff7bef32bd5f1fdc32fec95d44e66fc393d663798`),
  `doctrine_progress`. All `--check` runs returned rc=0; `memory_ledger check`
  returned `check=ok`; `todo_lint` OK (TODO.md=77437 bytes); native
  `receipt_lint` reported 0 offenders.
- New/changed blobs remain below 8,388,608 bytes (largest new file 37,666
  bytes; largest regenerated report `mathematical-memory-ledger.json` ~7.9 MB).
- Remaining blockers unchanged: 85 pending Python tests, 11 existing Rust
  tests spawning `python3`, 16 exact inline-Python allowlist exceptions, and
  final `.py` deletion deferred to the end of T11.131.8.
