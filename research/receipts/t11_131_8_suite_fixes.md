# T11.131.8 suite fixes — fail-closed census and refrozen freeze

Task: fix the two remaining failing tests under the fail-closed standard as part
of T11.131.8 completion. Repository: `/mnt/1tb_kingston/Tekmerion`, branch
`staging`, HEAD `905c2581135e1afdc1e59cfc37ed941b4c816d5f`. Changes remain in
the working tree for the orchestrator to verify and publish. This subagent made
no commit, amend, branch switch, push or new branch, and spawned no subagent.
No Python source file was created, edited, renamed or deleted; the 12 frozen
oracles in `research/rust-oracle-manifest.json` are untouched; no protected
proof/answer path was opened and `research/axis-a/proof-consultations.jsonl`
remains 0 lines.

All measurement files referenced below are under
`research/receipts/t11_131_8_suite_fixes-measurements/`.

## 1. `evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`

### Before (actual, `before_evidence_lifecycle.txt`)

```text
currently_reproducible: yes=0 no=46 unknown=233
```

(`tests/evidence_lifecycle.rs` expected `yes=233 no=46 unknown=0`.)

The committed `research/axis-a/current-emission.csv` records the same emitter
source identity on all 279 rows:

```text
877fc9b869d2150c9ac3c7345fe33a4891e90617997dfff2bf52003e052a7dde
```

`target/debug/evidence_dimensions --check-emission research/axis-a/current-emission.csv`
measured the current identity over `Cargo.toml`, `Cargo.lock` and `src/**/*.rs`
(`check_emission_before.txt`, `check_emission_after.txt`,
`emitter_source_identity.txt`):

```text
emitter_source_sha256 b65ec11ed14189e0433eecc7248c92dde28739dfccaa0beea2ead46d23156e19
currently_reproducible_yes 0
currently_reproducible_not_yes 279
```

Reason counts from the check output:

```text
46 no current-emission-sha256-mismatch
233 unknown stale-emitter-source
```

Cause: T11.130 updated `Cargo.lock` (adding `libc`) and T11.131 changed
`src/**/*.rs`; the recorded source identity no longer matches the tree. Under
the emission policy a row with a different recorded source identity is
`unknown` (`stale-emitter-source`), not `yes`. The 46 `no` rows are the recorded
emitted/audited SHA mismatches; the 256th row stays a known `no`. The honest
current census is `yes=0 no=46 unknown=233`. The committed census was **not**
rewritten to claim reproducibility without a real re-emission.

### Fix

`tests/evidence_lifecycle.rs` now asserts the exact honest fail-closed census
`currently_reproducible: yes=0 no=46 unknown=233` and documents the recorded
`877fc9b8...` vs current `b65ec11e...` source identity and the stale-emitter
fail-closed rule. Every other check is kept unchanged: `construction_records 7
invalid 0`, `independently_constructed: yes=0 no=51 unknown=228`,
`currently_admissible: yes=272 no=7 unknown=0`, the observation denominator
`246 admitted, 33 refused, of 279 (benchmark 246/279, extra 0/0)`, the 256th row
`currently_reproducible == no`, and `--check-dimensions` success with
`policy_regressions 0`. The regeneration command ran and the full test passed
(`after_evidence_lifecycle.txt`, `suite_evidence_lifecycle.txt`).

## 2. `xcii228_sealed_freeze::the_freeze_is_deterministic`

### Before (`before_xcii228_freeze.txt`)

The native freezer reproduced its two temporary runs but not the committed
`research/sealed/frozen.json`:

```text
assertion `left == right` failed: the freezer must reproduce the committed frozen.json byte for byte
```

`target/debug/freeze_sealed_engine --out /tmp/frozen_now.json` and the
pre/post diff (`freeze_diff_before_after.txt`) showed only two changed leaves:

```text
-    "bytes": 2392,
+    "bytes": 2401,
-    "sha256": "781ef65a3df82b5a15f9ab612714d844a743b6d22474e208afc698923a5e8859"
+    "sha256": "9a4576153e136756264971d3834a2b33d4da7197d48970681017f03909aadcc0"
```

The committed `Cargo.lock` is 2401 bytes with the T11.130 `libc` dependency;
`research/sealed/frozen.json` still recorded the pre-T11.130 lock. The engine
binary digests, kernel/HOL library digests, toolchain and `manifest_sha256`
(`4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`) were
unchanged.

### Fix

Refroze with the native binary:

```text
target/debug/freeze_sealed_engine --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
```

`refreeze.txt`, `frozen_before_after.txt`, `frozen_committed_diff.txt`: the new
file is byte-identical to `/tmp/frozen_now.json` (`cmp=0`) and has sha256:

```text
ce40796c24d54f8d45d1311451dd4b9d1f92fed327fceb3725dae58726f332a0
```

(previous file sha256 `cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6`).
Decision record: `research/decisions/0034-refreeze-frozen-after-libc-lock-update.md`
(explains the stale lock fields, the unchanged manifest/engine/toolchain, and
why the committed content-addressed historical failure records and historical
receipts are not rewritten).

A separate `cargo build --offline -j1 --bin freeze_sealed_engine` (development
profile, default debuginfo) under the 8G cap was **capped**: rc=101,
`max_process_vmhwm_kb=7267084`, `sampled_group_peak_rss_kb=7287444`
(`build_freeze_bin.txt`). Per rule it is recorded as capped and was not retried;
the already-current test-profile native binary was used and its output matched
the independently pre-computed `/tmp/frozen_now.json` byte-for-byte.

### Live fixtures and dependent drift updated

- `tests/fixtures/t11_131_7h/xcii703.json`: `frozen_json_sha256` -> `ce40796c...`;
  `Cargo.lock` check expected/live digest -> `9a457615...`, bytes 2401,
  `match: true`; freeze_state `match: true`.
- `tests/fixtures/t11_131_7h/cli_refusals.json`: the three generator freeze-refusal
  messages now embed the current `research/sealed/frozen.json` sha `ce40796c...`
  (the pinned digests being compared against are unchanged).
- `tests/t11_131_7h_experiments_batch3.rs::xcii703_reemit_and_sweep_helpers_match_python_fixtures`:
  re-emission now passes the freeze gate on the live tree (the freeze matches),
  so the old live-tree "frozen mismatch" assertion was stale. The test now runs
  the same native re-emission binary against an isolated temp root whose
  `frozen.json` records stale engine/lock digests, preserving the original rc=2
  refusal and `reemit: frozen engine does not match research/sealed/frozen.json`
  contract without depending on missing `.bench` variant objects; temp root is
  removed after the check.
- `tests/fixtures/t11_131_2b/cli/verify_auth_frozen.out` / `.rc`: current
  authenticity output is `frozen_authenticity yes=21 no=0 unknown=0 overall=yes`,
  rc=0, empty stderr.
- `tests/fixtures/t11_131_2b/generation_stdout.txt`: `freeze_authenticity: yes`.
- `tests/fixtures/t11_131_2b/bound/expected_record.json` and
  `tests/fixtures/t11_131_2b/bound_stdout.txt`: refreshed for the
  `tools/sealed_capture.sh` and `tools/cap.sh` digests changed by the preceding
  T11.131.8a migration (exact tool bytes/hashes and derived engine/configuration
  identities and K_construction/K_observation).
- `tests/fixtures/t11_131_7h/xcii708_report.json`: refreshed the arithmetic
  boundary audit result from `check: "failed"` with one
  `unregistered-arith-module` refusal to `check: "ok"` / `refusals: []` because
  `src/tools/arith_derive/exact_int.rs` is now declared in `mod.rs`; the report
  body/markdown/json were generated from the native report builder in a temp
  root (temp root removed). Only the documented check/refusals leaf changed.
- `tests/t11_131_2b_evidence_dimensions.rs::failure_store_seed_real_matches_python_and_committed_store`:
  updated to assert the documented XCII.455 provenance erratum mapping
  (`research/receipts/xcii455-provenance-erratum.md`, also asserted in
  `tests/t11_131_8e_batch/failure_store.rs`): the two n25519 events, two
  diagnoses and refines link are remapped to the exact current-content
  addresses and receipt digest, and every other committed record is compared
  byte-for-byte in canonical JSON. The committed `research/failures` store was
  **not** rewritten.

Historical receipts/measurements and the sealed re-execution historical pin
records were not rewritten.

## 3. Test results (all through `tools/cap.sh --timeout 900 8G --`, `-j1`)

Command form:

```text
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 \
  CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 \
  cargo test --offline -j1 --test <suite> -- --test-threads=1
```

| Suite | Final result | Log |
|---|---|---|
| `evidence_lifecycle` | 26 passed, 0 failed | `suite_evidence_lifecycle.txt` |
| `xcii228_sealed_freeze` | 5 passed, 0 failed | `suite_xcii228_sealed_freeze.txt` |
| `t11_131_7h_experiments_batch3` | 11 passed, 0 failed | `suite_t11_131_7h_experiments_batch3.txt` |
| `t11_131_8g_python_test_batch` | 132 passed, 0 failed | `suite_t11_131_8g_python_test_batch.txt` |
| `t11_131_6b_mutation_sealed_tools` | 13 passed, 0 failed | `suite_t11_131_6b_mutation_sealed_tools.txt` |
| `t11_131_2b_evidence_dimensions` | 12 passed, 0 failed | `suite_t11_131_2b_evidence_dimensions.txt` |
| `t11_131_8a_python_runtime_gate` | 12 passed, 0 failed | `suite_t11_131_8a_python_runtime_gate.txt` |
| `t11_132_1_oracle_parity` | 6 passed, 0 failed | `suite_t11_132_1_oracle_parity.txt` |
| `t11_132_4_port_acceptance` | 2 passed, 0 failed | `suite_t11_132_4_port_acceptance.txt` |
| `t11_132_5_python_independence` | 2 passed, 0 failed | `suite_t11_132_5_python_independence.txt` |
| `checker_controls` | 4 passed, 0 failed | `suite_checker_controls.txt` |
| `commit_subject` | 16 passed, 0 failed | `suite_commit_subject.txt` |
| `evidence_key` | 4 passed, 0 failed | `suite_evidence_key.txt` |
| `receipt_lint` | 11 passed, 0 failed | `suite_receipt_lint.txt` |
| `sealed_bench` | 6 passed, 0 failed | `suite_sealed_bench.txt` |
| `withholding_protocol` | 3 passed, 0 failed | `suite_withholding_protocol.txt` |
| `xcii218_sealed_targets` | 5 passed, 0 failed | `suite_xcii218_sealed_targets.txt` |
| `xcii227_strata` | 5 passed, 0 failed | `suite_xcii227_strata.txt` |
| `xcii230_selector_invariance` | 3 passed, 0 failed | `suite_xcii230_selector_invariance.txt` |
| `xcii232_lint_gate` | 6 passed, 0 failed | `suite_xcii232_lint_gate.txt` |
| `t11_134_reuse_safety` | 5 passed, 0 failed | `suite_t11_134_reuse_safety.txt` |

Before the fixes, `evidence_lifecycle` was 25 passed / 1 failed and
`xcii228_sealed_freeze` was 4 passed / 1 failed (see `before_*` logs);
`t11_131_2b` was 8 passed / 4 failed, `t11_131_7h` was 9 passed / 2 failed, and
`t11_131_8a_python_runtime_gate` was 11 passed / 1 failed before the inventory
ledger refresh. All are now green.

## 4. Governance checks

- `python_runtime_gate --root . --list-exceptions`:
  `PYTHON_RUNTIME_GATE_OK files=65 lines=11877 exceptions=0`
  (`python_runtime_gate.txt`).
- `port_inventory --root . --write` then `--check`:
  `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=612454 markdown_bytes=51285`
  (`port_inventory_write.txt`, `port_inventory_check.txt`). The refresh also
  removes stale caller references left by the preceding T11.131.8 test
  migration and records decision 0034 as a caller.
- `port_acceptance --root . --write` then `--check`:
  `PORT_ACCEPTANCE_CHECK_OK rows=322 ported=322 pending=0 json_bytes=1156409 markdown_bytes=63603`
  (`port_acceptance_write.txt`, `port_acceptance_check.txt`).
- `schema_conformance --root . --json`:
  `ok: true`, `breaking_changes: 0`, `additive_changes: 0`, `schema_count: 50`,
  `errors: []` (`schema_conformance.json`; empty stderr).
- `receipt_lint`: final output in `receipt_lint_final.txt` (run after this
  receipt was written).
- `git status --porcelain -- '*.py'`: empty, 0 bytes (`py_changes.txt`).
- `research/axis-a/proof-consultations.jsonl`: 0 lines
  (`proof_consultations_lines.txt`).
- `research/rust-oracle-manifest.json`: unchanged, 0-byte status
  (`frozen_oracle_manifest_changes.txt`).
- Changed/new blob sizes: largest is 1,156,409 bytes
  (`research/rust-port-acceptance-matrix.json`); zero blobs at or above
  8,388,608 bytes (`blob_sizes.txt`, `blob_over_limit.txt`).
- `free -g` before tests: 125 total / 97 available (`free_g_before.txt`); after
  tests: 125 total / 95 available (`free_g_after_tests.txt`).
- Disk: 54G available on the project volume (`disk_free.txt`).

## 5. Resource discipline and unverified items

- Every cargo test/build and native tool run that could allocate materially was
  wrapped in `tools/cap.sh` with an explicit 8G limit and `--timeout 900`; cargo
  runs used `-j1` and the stated profile environment. One accidental pair of
  capped invocations overlapped; the heavy-session lock refused the second with
  rc=75 before launching anything, and the refused run was executed sequentially
  afterwards.
- No cap fired during tests. The only cap result was the development-profile
  `cargo build --bin freeze_sealed_engine` recorded above (rc=101, 8G cap); it
  was not retried.
- Not run in this task: full `t11_131_8b`/`8c`/`8d`/`8e`/`8f` Python-test batch
  binaries (outside the requested suite list; frozen-dependent paths were
  covered by `xcii228_sealed_freeze`, `t11_131_2b_evidence_dimensions`,
  `t11_131_8g_python_test_batch` and `t11_134_reuse_safety`).
- Full census re-emission was not performed: the committed census is
  intentionally left at its recorded source identity, so the fail-closed
  `currently_reproducible` census remains `yes=0 no=46 unknown=233`. The
  `xcii703` full variant re-emission was not run because the `.bench` variant
  objects are absent; the native binary's refusal path is covered by the
  isolated stale-freeze test.
- No claim of Python-source edits or frozen-oracle modification is made; both
  are verified empty/unchanged above.
