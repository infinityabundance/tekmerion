# T11.131.8 part 1 — remove remaining Python runtime dependencies from Rust tests and active shell scripts

Task: T11.131.8 (part 1). Repository: `/mnt/1tb_kingston/Tekmerion`. Branch:
`staging`. Start HEAD: `905c2581135e1afdc1e59cfc37ed941b4c816d5f`. Changes
remain in the working tree for the orchestrator to stage, verify and publish.
This subagent made no commit, amend, branch switch or push. No `.py` file was
added, edited, renamed or deleted; the 12 frozen Python oracles in
`research/rust-oracle-manifest.json` are untouched. No protected proof/answer
path was opened and `research/axis-a/proof-consultations.jsonl` remains 0 lines.

## Deliverables

### 1. Rust test migration (11 files)

All 11 existing Rust integration tests that spawned `python3` now invoke native
Rust binaries or native Rust fixture logic. Full mapping and before/after counts
are in `research/receipts/t11_131_8_python_runtime_removal-measurements/rust_test_migration.md`.

Summary of changes:

- `tests/evidence_lifecycle.rs`: `evidence_dimensions`, `proof_access`,
  `hand_choices` native binaries; native `support::build_bound_fixture`;
  `script_support csv-field`; `py_json` for assessments; native schema
  conditional check; `redteam_common::xz_compress` for the fake transcript.
- `tests/commit_subject.rs`: native `commit_subject_check` binary for
  subject/staged/commit/self-test paths.
- `tests/xcii230_selector_invariance.rs`: native `select_sealed_targets` and
  `proof_access` binaries.
- `tests/receipt_lint.rs`: native `receipt_lint` binary.
- `tests/sealed_bench.rs`: native `sealed_bench` binary and the native
  `script_support synthetic-compiler` fixture engine. The Python fixture file
  `tests/fixtures/sealed/synthetic_compiler.py` was not edited.
- `tests/checker_controls.rs`: `script_support json-set` for the fixture digest
  mutation and native `evidence_dimensions --admit-strict`.
- `tests/xcii228_sealed_freeze.rs`: native `freeze_sealed_engine` and
  `frozen_artifact` binaries.
- `tests/xcii218_sealed_targets.rs`: native `select_sealed_targets` and
  `proof_access` binaries.
- `tests/withholding_protocol.rs`: native `evidence_dimensions`
  `--check-withholding`.
- `tests/evidence_key.rs`: native `evidence_dimensions`
  `--check-admission`/`--check-emission`.
- `tests/xcii227_strata.rs`: native `classify_sealed_targets` binary.

`grep` for `python3` across the 11 files returned no matches after migration
(`before_after_python_spawn.txt`). Intentional frozen-oracle parity and gate
tests (`tests/t11_132_1_oracle_parity.rs`,
`tests/t11_132_5_python_independence.rs`,
`tests/t11_131_8a_python_runtime_gate.rs`,
`tests/t11_131_0_1_inventory_foundation.rs`,
`tests/t11_134_14_branch_explain.rs`) were not changed to remove the oracle
parity mechanism; only the gate expectations listed below were updated.

### 2. Shell scripts (7 scripts, 16 inline-Python lines)

The per-script replacement table with line numbers is in
`research/receipts/t11_131_8_python_runtime_removal-measurements/shell_script_replacements.md`.
No active `tools/*.sh` script contains a Python token after migration
(`inline_python_after.txt` is empty).

- `tools/barrier_selfcheck.sh`: native `script_support barrier-log inspect`
  and a real native `script_support net-probe connect`/`dns` staged read-only
  inside the same bwrap view. The full bounded script passed; C1/C2 failed to
  reach the network and C3 positive control succeeded (`barrier_selfcheck.txt`).
- `tools/check_kernel_library.sh`: native `kernel-compare` and
  `kernel-generation-check`. The generation check reproduces the recorded
  `roots=26 selected=44 core=30 prelude=14 bytes=34999
  sha256=a4441adee24fa0b9ac819d103dc0a67d3b6d5a53ac8a0e4c35d173a7f7723919`
  output (`kernel_generation_check.txt`).
- `tools/provenance_figures.sh`: native `provenance-figures`; sample output in
  `provenance_figures_sample.txt`.
- `tools/provenance_profiles.sh`: native `provenance-profiles`; `--check`
  against the committed audit and `.bench/xcii28/measurements.json` reports
  `OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)`
  (`provenance_profiles_check.txt`); the `provenance_span` profile freshness
  test passed.
- `tools/residual_capture.sh`: native `script_support problem-query` reads the
  benchmark `problems.json` query metadata and writes only `query.txt`
  (no `setup.ml` materialization and no proof read); native `residual-prefix`
  replaces the retrospective prefix extractor with the same exit codes 3/4/5.
- `tools/run_traces.sh`: native `script_support remove-linenum-dirs`.
- `tools/sealed_jail_selftest.sh`: native `sealed-jail-manifest-info`,
  `sealed-jail-guard-info`, and `sealed-jail-attest`. The attestation was
  independently verified with `target/release/guard --verify-attestation`
  (`ATTESTATION_VERIFIED`, rc=0, `sealed_jail_attest.txt`). The complete bounded
  self-test passed, including the dirty-worktree local fallback
  (`SELFTEST_RESULT denied=all object=readable sealed_guard=list+unlisted+manifest+emitter rc=0`,
  `sealed_jail_selftest.txt`).

### 3. Native helper additions

All shell helpers are subcommands of the existing `script_support` binary; no
new binary target and no new crate dependency were added. Details are in
`research/receipts/t11_131_8_python_runtime_removal-measurements/native_helpers.md`:

- `src/tools/script_support.rs`: added `barrier-log inspect`, `net-probe`,
  `residual-prefix`, `remove-linenum-dirs`, `sealed-jail-manifest-info`,
  `sealed-jail-guard-info`, `sealed-jail-attest`, `synthetic-compiler`, and
  dispatch for kernel/provenance helpers.
- `src/tools/kernel_library_support.rs` (new): `kernel-compare` and
  `kernel-generation-check`.
- `src/tools/provenance_script.rs` (new): `provenance-figures` and full
  `provenance-profiles` (`--print`/`--write`/`--check`).
- `src/tools/mod.rs`: declares the two new modules.
- `src/tools/port_inventory.rs`: excludes this receipt and its measurement
  directory from caller scanning.

### 4. `python_runtime_gate`

`src/tools/python_runtime_gate.rs` now has an empty `LEGACY_EXCEPTIONS`
allowlist and adds the `python-file-unexpected` refusal for any `.py` file not
named by `research/rust-oracle-manifest.json` (`oracles`) or
`research/rust-port-inventory.json` (`files`). Missing or malformed allowlists
fail closed by allowing nothing. The documented custom-exception mechanism
(`LegacyException`, `check_with_exceptions`) and the refusal of native-available
tool invocations, Python test invocations and inline Python invocations are
preserved. Gate before/after outputs:

```text
before (research/receipts/t11_131_8a-measurements/python_runtime_gate_real.txt):
  PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16
after:
  PYTHON_RUNTIME_GATE_OK files=65 lines=11877 exceptions=0
```

Behavior and test changes are recorded in
`research/receipts/t11_131_8_python_runtime_removal-measurements/gate_refusal_behavior.md`.
`tests/t11_131_8a_python_runtime_gate.rs`,
`tests/t11_132_5_python_independence.rs`,
`tests/t11_132_4_port_acceptance.rs` and `tests/xcii232_lint_gate.rs` were
updated accordingly; `research/rust-port-inventory.{json,md}` and
`research/rust-port-acceptance-matrix.{json,md}` were regenerated.

## Validation

### Test results

Command (log `cargo_test_required_suites.txt`):

```text
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 \
  CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 \
  cargo test --offline -j1 --no-fail-fast --test ... -- --test-threads=1
```

| Suite | Result |
|---|---|
| `checker_controls` | 4 passed, 0 failed |
| `commit_subject` | 16 passed, 0 failed |
| `evidence_key` | 4 passed, 0 failed |
| `evidence_lifecycle` | 25 passed, 1 failed (pre-existing census drift) |
| `receipt_lint` | 11 passed, 0 failed |
| `sealed_bench` | 6 passed, 0 failed |
| `t11_131_8a_python_runtime_gate` | 12 passed, 0 failed |
| `t11_132_1_oracle_parity` | 6 passed, 0 failed |
| `t11_132_4_port_acceptance` | 2 passed, 0 failed |
| `t11_132_5_python_independence` | 2 passed, 0 failed |
| `withholding_protocol` | 3 passed, 0 failed |
| `xcii218_sealed_targets` | 5 passed, 0 failed |
| `xcii227_strata` | 5 passed, 0 failed |
| `xcii228_sealed_freeze` | 4 passed, 1 failed (pre-existing Cargo.lock drift) |
| `xcii230_selector_invariance` | 3 passed, 0 failed |
| `xcii232_lint_gate` | 6 passed, 0 failed |
| `provenance_span::profile_block_matches_fresh_generation_when_measurements_are_present` | 1 passed, 0 failed (`provenance_span_profile_check.txt`) |

The two failures are pre-existing and unrelated to the Python migration:

- `evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`
  compiles the committed census; the committed `current-emission.csv` records
  emitter source identity `877fc9b8...`, while the tree's current identity is
  `d0a7e8cb...` after Rust source additions, giving the same fail-closed census
  `currently_reproducible: yes=0 no=46 unknown=233` recorded as pre-existing in
  `research/receipts/t11_131_2b-evidence-dimensions.md` (the Python generator
  produced the identical result there). Its assertion was not weakened or
  altered.
- `xcii228_sealed_freeze::the_freeze_is_deterministic`: the native freezer
  reproduces its own two runs byte-for-byte and matches the committed
  `frozen.json` on every field except `Cargo.lock`, where the committed census
  records `781ef65a...` / 2392 bytes while the committed tree's `Cargo.lock` is
  `9a457615...` / 2401 bytes (the `libc` dependency added later in T11.134.12).
  That drift is recorded in `research/receipts/t11_131_8f-python-test-batch.md`
  and `research/receipts/t11_131_7h-rust-experiments-batch3.md`
  (expected/live digests); no frozen file was altered.

### Governance checks

- `python_runtime_gate --root . --list-exceptions`:
  `PYTHON_RUNTIME_GATE_OK files=65 lines=11877 exceptions=0`
  (`python_runtime_gate.txt`).
- `port_inventory --root . --check` and `--write`: outputs in
  `port_inventory_check.txt` / `port_inventory_write.txt` (files 322, ported
  322, pending 0).
- `port_acceptance --root . --check` and `--write`: outputs in
  `port_acceptance_check.txt` / `port_acceptance_write.txt`; the matrix now
  reports 0 Python-spawning Rust tests and 0 inline Python exception lines.
- `schema_conformance --root . --json`: `ok:true`, `breaking_changes:0`,
  `additive_changes:0`, `schema_count:50`, `errors:[]`
  (`schema_conformance.json`).
- `git status --porcelain -- '*.py'`: empty (`py_changes.txt`, 0 bytes).
- Frozen oracle paths: no changes (`frozen_oracles_changes.txt`, 0 bytes);
  `tests/t11_132_1_oracle_parity.rs` passed.
- `research/axis-a/proof-consultations.jsonl`: 0 lines
  (`proof_consultations_lines.txt`).
- `receipt_lint research/receipts`: output in `receipt_lint.txt` (see the
  staging note below for the final run).
- Changed/added blob sizes: `blob_sizes.txt`; every changed or new file is below
  the 8,388,608-byte limit.

### Resource discipline

`free -g` before and after tests showed 102 GB available. All build and test
runs used `tools/cap.sh --timeout 900 8G --` with `-j1`; the 8G cap passed the
3x preflight requirement. No cap fired, no OOM occurred, no heavy proof build
ran, and the two bounded script self-checks completed in under a second each.
Details are in
`research/receipts/t11_131_8_python_runtime_removal-measurements/cap_notes.md`.

## Staging note and unverified items

These changes remain in the working tree for the orchestrator to stage and
publish. `receipt_lint` was run after this receipt was written; the actual
output is in `receipt_lint.txt`.

Unverified/blocked items:

- `tools/check_kernel_library.sh` was not run end-to-end because it requires
  the stamped HOL image and proof transcripts; its native `kernel-generation-check`
  was run and reproduces the recorded digest, and `kernel-compare` is covered by
  a native fixture test.
- `tools/residual_capture.sh` and `tools/run_traces.sh` were not run end-to-end
  because they require the HOL/proof build; their native helpers
  `residual-prefix` and `remove-linenum-dirs` are covered by native fixture
  tests.
- The two pre-existing test failures above are reported as failures, not
  hidden or waived; no evidence file was rewritten to mask them.
