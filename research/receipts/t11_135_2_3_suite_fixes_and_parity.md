# T11.135.2 + T11.135.3 — older-suite fixes, initial-failure explanation, 8d/8e review fixes and parity evidence

- **Tasks:** T11.135.2 (fix the three failing older suites; explain the 17 initial
  8e failures) and T11.135.3 (8d/8e review fixes and parity evidence).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `1d06802863b03bfb1d1802ef60438b345d352aae`.
- **No `.py` file** was created, edited, renamed or deleted
  (`git status --porcelain -- '*.py'` is empty); no frozen oracle in
  `research/rust-oracle-manifest.json` was modified.
- **No protected path** (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`,
  `.bench/toplevel-thms/*.ml`, answer text) was opened;
  `research/axis-a/proof-consultations.jsonl` remains 0 lines.
- **Measurements:** `research/receipts/t11_135_2_3-measurements/`.

## 1. Environment, memory and caps

`free -g` at task start (available 18 GB):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         106          16           0           4          18
Swap:            125         123           1
```

`free -g` at gate time (`free_g_before_gates.txt`; available 20 GB):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         106          16           0           4          20
Swap:            125         123           1
```

Disk: `/dev/nvme0n1p1 1.3T 1.3T 26G 98%` (26 GB free; >= 3 GB kept).
Cap used for every build/test: `tools/cap.sh --timeout 900 6000M -- ...`, `-j1`,
the largest cap permitted by the 3x rule at 20 GB available
(`preflight memory available_gb=20 requested_cap_kb=6144000
required_available_kb=18432000 safety_factor=3 verdict=allow`). Build/test env:
`CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0
CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16` (dev-profile
build uses `CARGO_PROFILE_DEV_OPT_LEVEL=0`). No LLVM OOM occurred.

One `t11_131_7c` launch was refused by the heavy-session lock because a 2a run
was still active (`cap.sh: heavy-session lock busy ... refusing to launch`); it
was rerun sequentially and passed. No proof build or HOL Light run was made.

## 2. The three failing older-suite cases (T11.135.2)

The 8e related logs record **three failing test cases across two older suites**:
`t11_131_7c_arithmetic_lattice_policy_tools` (1 failure: `bounded_parallel_bench_stub_parity_and_refusals`)
and `t11_131_2a_reference_api_core` (2 failures:
`api_parity_fixtures_match_byte_for_byte` and `tool_cli_parity_fixtures`).
The other two related suites in those logs passed (`t11_131_3`: 13/13;
`t11_131_7d`: 10/10) and no other failing suite was recorded there; all
three failing cases are fixed below, and `t11_131_3` was re-run because the
coverage-frontier source changed.

### 2.1 `t11_131_7c_arithmetic_lattice_policy_tools` — stale `tool_sha256`

Before (8e related log `related_t11_131_7c_arithmetic_lattice_policy_tools.txt`):
`bounded_parallel_bench_stub_parity_and_refusals` failed because
`tools/fixtures/t11_131_7c/bounded_parallel_bench/expected_report.json` recorded
`tool_sha256 = 5b3145ac78367261d58237e693c5ae985702764e8cef8cb68bd24e083960429d`
(the pre-T11.131.8d tool). Commit `b6cf6952` changed `tools/bounded_parallel.rs`
to `a119e7de9a9dcff9a71f87a16e24f3a8a4d3ed37f33f2cb52ce6b8effe605212`, and this
task's `TestReverseMicros` confinement changed it again to
`02fd7e58d41b3c503537d2f0252a7393cac3750677c24da62c1506cfe8ebfc1f`
(`sha256sum tools/bounded_parallel.rs`). I generated the actual report with the
stub fixture and confirmed **only** the `tool_sha256` line differed; the fixture
was updated to the verified current hash `02fd7e58...` and the suite passes.

After (`t11_131_7c_after.txt`):

```text
running 9 tests
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.84s
cap.sh: group=2963202 rc=0 sampled_group_peak_rss_kb=57772 max_process_vmhwm_kb=35104 elapsed_s=0.881
```

### 2.2 `t11_131_2a_reference_api_core` — two failures

Before (`before_2a_failure.txt` / 8e related log):

1. `api_parity_fixtures_match_byte_for_byte` differed only in the
   `capabilities-result` schema SHA-256. T11.133.7 (`e2f90ae1`) added the
   additive `diagnostic_codes` property to
   `schemas/tekmerion.capabilities-result.v1.json`; the committed live output
   hash is `d2305098ac4308cc75e4e3c6bb53cbfc3906423f02127a8626a0ac009c616c77`
   (`sha256sum`), while `api_capabilities.json` recorded the old
   `d98007530ec3b40bfd5c08c581813869f91373c956f1a08f36a59e761fd00e5a`.
   A live diff against `target/debug/tekmerion_api --repo . capabilities`
   confirmed the hash was the **only** byte difference; the fixture was updated
   to the verified current schema digest. The schema change is additive
   (`schema_conformance`: ok=true, breaking_changes=0, additive_changes=0
   against the already-updated baseline).
2. `tool_cli_parity_fixtures` (`failure_store verify`) expected one provenance
   drift (`emit.rs`) but the current store reports three: the two n25519 events
   also drift because the xcii455 receipt changed after they were recorded. This
   is the documented xcii455 provenance drift; section 3 below records the exact
   digests, the preserved original records and the erratum. The fixture
   `tests/fixtures/t11_131_2a/failure_store_verify.txt` was updated to the
   current actual output (3 drifts), including both original/current receipt
   digests; no record was rewritten.

After (`t11_131_2a.txt`):

```text
running 12 tests
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.29s
cap.sh: group=2962367 rc=0 sampled_group_peak_rss_kb=103184 max_process_vmhwm_kb=35144 elapsed_s=1.734
```

## 3. xcii455 provenance drift, erratum and digest before/after

- The two n25519 events were recorded against the original
  `research/receipts/xcii455-modular-close.md`, SHA-256
  `98ce8c9de3f214a83d47eb5f8a87fe3fb78680e370b5531b7ae1754e9d9ef549`
  (`git show b8ec4d2e^:research/receipts/xcii455-modular-close.md | sha256sum`).
- T11.134.5 (commit `b8ec4d2e`) appended a 6-line, append-only
  `## Repository-state correction (T11.134.5)` section; the original 278 lines
  are unchanged. The current SHA-256 is
  `518a05a797ff988ec3e10a0d6b080a7e4d1f607fce8869bd4db6c098fef89c71`
  (`sha256sum research/receipts/xcii455-modular-close.md`).
- Original committed content-addressed records preserved unchanged:
  - coarse residual `90ad1a7542b5945615b037707bbd3544c135fa9aaae92fb98eb56fe49710f24d`
    (parent `null`), provenance receipt SHA `98ce8c9d...`;
  - refined residual `fec891158671822410fc3e29a3e5264b8d6dd870a72e42ff2a22da74e4aaad69`
    (parent `90ad1a75...`), provenance receipt SHA `98ce8c9d...`.
- Fresh `failure_store --root <tmp> seed-real` under the current receipt
  reproduces the same canonical content with the current receipt digest and
  addresses:
  - coarse `9faf404b6d7c1ca318432ab50160e0362cb66e1463feffe7bb94d4ca5a679f43`
    (parent `null`);
  - refined `78bff674fbe4bf07c87a6c68eac050c57cdb72bad621e47cda2072746281c99a`
    (parent `9faf404b...`).
- **Erratum:** `research/receipts/xcii455-provenance-erratum.md` preserves the
  original digest/parent, the exact appended diff, and both before/after
  record addresses. No existing content-addressed bytes were rewritten (the
  content-addressed store keeps the original digest and addresses).
- The ported 8e test `failure_store::real_records_are_reproducible_and_content_addressed`
  now asserts these exact original/current digests, addresses, parents and
  reads the erratum receipt; it compares remaining event content only after
  explicitly asserting the documented receipt-provenance difference (no
  normalising of different addresses into equality).

## 4. The 17 initial 8e failures — explanation (T11.135.2)

Actual initial log: `research/receipts/t11_131_8e-measurements/cargo_test_8e_initial_17_failures.txt`
(231 passed / 17 failed; summary in
`research/receipts/t11_135_2_3-measurements/initial_17_failures_summary.txt`).
All 17 were resolved by **test-side changes**; no production code change was
needed for any of the 17. (The separate 8e `FiringControl::check` and
test-hook/visibility edits were not among the 17 failures; see the defect log
in section 6.4.)

| # | failing test | initial failure | cause and fix | test or code changed |
|---:|---|---|---|---|
| 1 | `dsfb_discovery::manifest_has_the_expected_population` | `Some("checked") != Some("emitted-unchecked")` | Committed T11.90.19 manifest has all variants `checked` with a 64-hex `conclusion_sha256`; the Python expectation was stale. Test now asserts `checked` + 64-hex conclusion for substitution variants and `checked` for all variants. | test only |
| 2 | `failure_store::real_records_are_reproducible_and_content_addressed` | committed event-id set differed from fresh seed | Committed events predate the T11.134.5 append to the xcii455 receipt; the two n25519 events differ in receipt digest, address and parent. Test now asserts the exact original/current digests, addresses, parent and erratum (section 3). | test only |
| 3 | `incremental_dsfb::tampered_certificate_is_rejected_by_independent_verifier` | `integer coeff: ParseIntError { kind: PosOverflow }` | The fold4 coefficient exceeds `i64`; Python `int()` is arbitrary precision. Port helper now increments the decimal coefficient as a string (`increment_integer`). | test helper only |
| 4 | `instruction_sim_cache::effect_cache_hit_miss_and_decode_once` | cached vs uncached state JSON differed (`x0`/`x12`, effect chain) | `simulate_uncached` was passed the raw `instr_c` and decoded it as `sub x0,x0,x2`, while the cached path used the custom decoder's `mov x12,xzr`; Python passes the same custom decoder to both. Test now passes `instr_c_decoded` (the same effect) to uncached. | test only |
| 5 | `instruction_sim_cache::sealed_policy_refuses_cross_task_and_prohibited_reuse` | `PermissionDenied` (EACCES) | Rust `fs::copy` copied the source's 0444 mode, so the later `fs::write` failed; Python `shutil.copyfile` writes data with default permissions. Test now reads then `fs::write`s the destination. | test only |
| 6 | `lemma_cache::sealed_policy_refuses_cross_task_and_dev_entries` | `PermissionDenied` (EACCES) | Same 0444-copy permission issue; test now uses write-data semantics. | test only |
| 7 | `marginal_cost::bad_hand_choices_digest_fails_closed` | `marginal_cost: unrecognized arguments: marginal_cost` (rc 2) | Test helper passed the binary name as an extra argv element; corrected to invoke the binary with its real arguments. | test only |
| 8 | `marginal_cost::committed_artifacts_are_fresh_and_deterministic` | same `unrecognized arguments: marginal_cost` (rc 2) | Same invocation bug; test corrected. | test only |
| 9 | `marginal_cost::fixture_metric_is_derived_not_hand_entered` | same `unrecognized arguments: marginal_cost` (rc 2) | Same invocation bug; test corrected. | test only |
| 10 | `math_state_snapshot::create_content_addressed_immutable_layers` | JSON object key-order difference in equality | Native `Json` equality is order-sensitive; Python dict equality is order-insensitive. Test uses order-insensitive `j_equal` for the kernel-fingerprint object. | test only |
| 11 | `math_state_snapshot::merge_disjoint_changes_and_requires` | key-order difference (`name`/`digest`) | Same order-sensitive equality vs Python dict; test uses order-insensitive comparison. | test only |
| 12 | `math_state_snapshot::restore_verifies_and_records_kernel_fingerprint` | key-order difference in `kernel_fingerprint` | Same order-sensitive equality; test uses order-insensitive comparison. | test only |
| 13 | `math_state_snapshot::inherited_fd_refused_and_os_fd_detection` | fd probe saw `[0,1,2,89,97,98,120,121]` vs `[0,1,2]` | Child inherited harness fds; Python `subprocess` uses `close_fds=True`. Test child `pre_exec` marks inherited fds >= 3 `FD_CLOEXEC` and re-enables only the deliberately passed pipe fd. | test only |
| 14 | `research_scheduler::capability_mapping_totals_reconcile` | `618 != 641` | Python test hardcoded older coverage counts; current committed coverage has 618 capability-mapped / 619 unsupported. Test now derives counts from committed coverage/summary. | test only |
| 15 | `research_scheduler::counts_sum_to_642_and_match_summary` | `619 != 642` | Same stale coverage counts; test now derives totals, op clusters, family subclusters and by-arch counts from the census. | test only |
| 16 | `research_scheduler::counts_reconcile_with_scheduler` | `619 != 642` | Same stale coverage counts; test now derives the unsupported total and cross-checks the scheduler's capability counts. | test only |
| 17 | `todo_tracker::real_duplicate_decisions_cover_every_duplicate` | `0 != 47` | Current `TODO.md` has no duplicate ids while `duplicates_review.json` retains historical decisions; Python equality is stale. Test validates current census/review coverage and every historical decision row structurally; counts are derived. | test only |

## 5. Files changed / added and reasons

| File | Change | kind |
| --- | --- | --- |
| `src/tools/coverage_frontier.rs` | added native fail-closed `check_proof_path`/`guarded_read`/`guarded_read_to_string`; routed all file reads through them | code fix (T11.135.3 guard behaviour) |
| `tools/bounded_parallel.rs` | added test-only `Stagger::TestReverseMicros`; production `ReverseMicros` restored to delay-only natural scheduling; selftest and `--stagger-test` use the test variant; added `max_active_never_exceeds_limit_under_any_scheduling` unit test | code fix + unit test |
| `tests/fixtures/t11_131_7c/bounded_parallel_bench/expected_report.json` | `tool_sha256` updated to verified current tool hash `02fd7e58...` | test fixture fix |
| `tests/fixtures/t11_131_2a/api_capabilities.json` | capabilities-result schema sha256 updated to current `d2305098...` | test fixture fix |
| `tests/fixtures/t11_131_2a/failure_store_verify.txt` | current `verify` output with 3 provenance drifts (emit.rs + two n25519 xcii455 events) | test fixture fix |
| `tests/t11_131_8d_batch/bounded_parallel.rs` | new `max_active_never_exceeds_limit_under_any_scheduling` integration test | test add |
| `tests/t11_131_8d_batch/bridge_fwd_cert.rs` | replaced `FWD_WC_TEL_2`/`FWD_WC_TEL_3` identifier-presence assertions with general-elimination behaviour + short-chain driver checks; lemmas retained in source | test fix |
| `tests/t11_131_8d_batch/coverage_frontier.rs` | refusal behaviour test for `.ml`/forbidden marker paths; census-derived coverage counts | test fix |
| `tests/t11_131_8d_batch/dependency_closure.rs` | task/component counts derived from `evidence-dimensions.csv` instead of 279/17 literals | test fix |
| `tests/t11_131_8e_batch/dsfb_discovery.rs` | manifest population/operator counts derived from the manifest, no 150/50 literals | test fix |
| `tests/t11_131_8e_batch/failure_store.rs` | exact original/current/erratum assertions, no address normalisation | test fix |
| `tests/t11_131_8e_batch/lemma_cache.rs` | demo graph obligation/lemma counts derived from committed evidence/lemma files | test fix |
| `tests/t11_131_8e_batch/math_state_snapshot.rs` | explicit wrapped cold-failure detail and default cold-replay fail-closed assertions | test fix |
| `tests/t11_131_8e_batch/research_scheduler.rs` | all live coverage counts derived from `coverage.csv` / `coverage-summary.json`; sealed-refusal counts derived from the sealed file | test fix |
| `tests/t11_131_8e_batch/tekmerion_api.rs` | coverage summary expectations derived from `coverage-summary.json` | test fix |
| `tests/t11_131_8e_batch/todo_tracker.rs` | census/review counts derived; historical decision rows validated structurally | test fix |
| `research/receipts/xcii455-provenance-erratum.md` | new erratum preserving original digest/parent and before/after addresses | erratum |
| `research/receipts/t11_131_8d_8e-parity-map.md` | new Python -> Rust mapping table | parity evidence |
| `research/rust-port-inventory.json`, `research/rust-port-inventory.md` | regenerated (`port_inventory --write`) because the parity-map receipt adds receipt references to the Python-file ledger; no status changes (`pending=25, ported=297`) | derived ledger refresh |
| `research/rust-port-acceptance-matrix.json` | regenerated (`port_acceptance --root . --write`); only `inventory_sha256` changed (`0e9a7356...` -> `7020db55...`) | derived ledger refresh |
| `research/receipts/t11_135_2_3_suite_fixes_and_parity.md` + `research/receipts/t11_135_2_3-measurements/` | this receipt and raw command outputs | receipt |

## 6. T11.135.3 review items

### 6.1 Mapping table

`research/receipts/t11_131_8d_8e-parity-map.md` maps all 30 Python files ported
in 8d+8e to their Rust modules with actual Python `def test_` counts beside
native `#[test]` counts: Python **427**, native **441** (8d 193 incl. +1 new
`max_active` test; 8e 248). **Unmatched/missing Python tests: none.** Four
explicit renames and the 12 assurance-lifecycle numbered-name mappings are
listed; 14 extra native tests (7 + 6 fixture-builder tests and 1 new
`max_active` test) are named explicitly.

### 6.2 `test_proof_guard_fails_closed` refusal behaviour

`src/tools/coverage_frontier.rs` now has a real fail-closed
`check_proof_path` guard (refuses `.ml` and forbidden proof markers) used by
`guarded_read`/`guarded_read_to_string` on every input read.
`tests/t11_131_8d_batch/coverage_frontier.rs::proof_guard_fails_closed` creates
temporary `.ml` and `/.bench/s2n-bignum/` files, asserts both reads return the
`forbidden proof path open` refusal, and asserts an ordinary `.json` path is
accepted; the previous structural allowlist/`forbidden_patterns` checks remain.
This is a refusal-behaviour port, not just structure. The 8d suite passed 193/193.

### 6.3 `bounded_parallel` ordering and `max_active` finding

8d commit `b6cf6952` made `run_pool` force reverse completion whenever
`stagger` was `Stagger::ReverseMicros` (reverse index assignment plus a
`next_complete` spin-wait before publishing), affecting the public
`ReverseMicros` API and the `--stagger-test` CLI output path. T11.135.3
confines the fixed reverse order to a distinct test-only variant
`Stagger::TestReverseMicros`, constructed only by the built-in selftest and the
explicit `--stagger-test` test hook; production `Stagger::ReverseMicros` again
applies only the documented delay schedule, and the default `Stagger::None`
output is unchanged. The deterministic selftest detail strings from 8d
(booleans instead of measured `max_active`) are unchanged. Added unit test
`max_active_never_exceeds_limit_under_any_scheduling` in
`tools/bounded_parallel.rs` (run by `rust_unit_tests_pass`) and integration test
of the same name in `tests/t11_131_8d_batch/bounded_parallel.rs`, asserting
`max_active <= workers` and `spawned_workers <= workers` across workers 1/2/4
and `None`/`ReverseMicros`/`TestReverseMicros`, selftest byte-determinism, and
deterministic reverse order for the explicit test hook. The 8d suite passed
193/193 and 7c passed 9/9.

### 6.4 Defect log — `math_state_snapshot::FiringControl::check` error wrapping

**Defect `T11.135.3-D1` (logged 2026-12-22).** Commit `2834b193` (T11.131.8e)
changed `FiringControl::check` so provider and `cold_replay_state` errors are
wrapped as `refusal("firing-control-cold-failed", "<reason>: <detail>")` with
`failed_closed = true`, instead of returning the provider/store error directly
(previous native return preserved the original reason, e.g. `RuntimeError`).
The 8e receipt labelled this only `(parity fix)` with no defect record. The
wrapping does match the Python prototype (`tools/math_state_snapshot.py`
`FiringControl` raises `SnapshotRefusal("firing-control-cold-failed", ...)`)
and the Python test's expected reason, so the new fail-closed contract is kept;
it is recorded here as a native behaviour/parity change rather than silently
normalised.

**Audit of committed snapshot results and tests** (`firing_control_audit.txt`):

- The only committed snapshot execution result with firing control is
  `research/receipts/xcii757-math-state-snapshot-results.json`
  (`"fired":true, "fail_closed":true, "match":true`) and its fixture copy
  `tests/fixtures/t11_131_7d/math_state_snapshot/bench_report.json` has the same
  `match:true` shape; neither has an error/refusal outcome and neither relied on
  the old error-reason propagation.
- `tests/t11_131_7d_cache_prediction_snapshot_report_tools.rs` exercises the
  mismatch refusal and `firing-control-failed-closed`, not an error reason.
- No committed code/result expected the old plain `RuntimeError` reason; the
  pre-8e source lines `Err(error) => { self.failed_closed = true; return Err(error); }`
  were the only implementation of the old behaviour.
- `tests/t11_131_8e_batch/math_state_snapshot.rs::firing_control_periodic_and_fail_closed`
  now explicitly asserts the wrapped reason, that the detail retains
  `RuntimeError`/`cold replay unavailable`, that `failed_closed` persists, and
  that the default store cold-replay path wraps a missing snapshot as
  `firing-control-cold-failed` with detail `snapshot-missing` and remains
  failed closed. The audit found no result invalidated by the change.

### 6.5 `bridge_fwd_cert` behavioural assertions

`tests/t11_131_8d_batch/bridge_fwd_cert.rs::word_linearisation_structural` and
`selftest_assets` no longer require the `FWD_WC_TEL_2`/`FWD_WC_TEL_3`
identifiers. They now assert the generic elimination implementation
(`fwd_elim_max_columns/rows/added/total_rows/rounds`, `fwd_elim_normalize_row`,
`fwd_eliminate_binary_rows`, `FWD_ELIM_MUL_CANCEL`), its bridge call site
`fwd_eliminate_binary_rows ~max_added:budget`, absence of
`tomont`/`p384`/`p_384`/`carry_s`/`385`/`bignum` target/modulus special cases
in the elimination region, and selftest driver coverage of short chains
(`for n = 2 to 9`, add/sub, with/without select, derived-row zero-target checks
and scaled-row normalization). The lemmas themselves remain in
`tools/bridge_fwd_mont.ml` for T11.135.1 to replace.

### 6.6 Hardcoded live counts replaced

- `research_scheduler.rs`: all `coverage.csv`/`coverage-summary.json` counts
  (unsupported, total, arm/x86, op clusters, family subclusters, mapped/unmapped
  operations and tasks, sums) are derived at test time; sealed-refusal counts
  are derived from `sealed-refusals.json`. Current census values (619
  unsupported, 618 mapped, 335 arm / 284 x86, 238 family subclusters, 52 op
  clusters) still agree and are asserted against derived values.
- `coverage_frontier.rs` (8d): coverage total/accepted/unsupported/by-arch,
  obligations length, hypergraph/group sums and `--expect-unsupported` are
  derived from `research/axis-a/coverage.csv`; evidence-completeness rows are
  derived from the census accepted count.
- `dsfb_discovery.rs`: manifest population/operator counts are derived from the
  manifest itself (150 variants / 50 each currently, with operator partition and
  count assertions).
- `dependency_closure.rs` and `lemma_cache.rs`: the 279 obligation/task count
  and 17 component count are derived from `evidence-dimensions.csv`; the demo
  graph's obligation and lemma totals are derived from `evidence-keys.csv` and
  the two committed lemma-declaration files.
- `todo_tracker.rs`: duplicate-review counts are derived from the review file
  and current census instead of hardcoding 0/47; every current duplicate must
  have a decision and every historical row is structurally validated.
- `tekmerion_api.rs`: coverage summary expectations are derived from
  `research/axis-a/coverage-summary.json`.

## 7. Actual test commands and pass/fail counts

All sequential under `tools/cap.sh --timeout 900 6000M -- env ... cargo test --offline -j1`:

| command / target | result | receipt log |
| --- | --- | --- |
| `--test t11_131_7c_arithmetic_lattice_policy_tools` | **9 passed; 0 failed** (rc=0) | `t11_131_7c_after.txt` |
| `--test t11_131_2a_reference_api_core` | **12 passed; 0 failed** (rc=0) | `t11_131_2a.txt` |
| `--test t11_131_8d_python_test_batch` | **193 passed; 0 failed** (rc=0) | `t11_131_8d_after.txt` |
| `--test t11_131_8e_python_test_batch` | **248 passed; 0 failed** (rc=0) | `t11_131_8e_after.txt` |
| `--test t11_131_3_measurement_tools` | **13 passed; 0 failed** (rc=0) | `t11_131_3_after.txt` |
| `--test t11_132_1_oracle_parity` | **6 passed; 0 failed** (rc=0) | `gate_t11_132_1_oracle_parity.txt` |
| `--test t11_132_4_port_acceptance` | **2 passed; 0 failed** (rc=0) | `gate_t11_132_4_port_acceptance.txt` |
| `--test t11_132_5_python_independence` | **2 passed; 0 failed** (rc=0) | `gate_t11_132_5_python_independence.txt` |

Selected cap lines from the logs:

```text
t11_131_7c: cap.sh: group=2963202 rc=0 sampled_group_peak_rss_kb=57772 max_process_vmhwm_kb=35104 elapsed_s=0.881
t11_131_2a: cap.sh: group=2962367 rc=0 sampled_group_peak_rss_kb=103184 max_process_vmhwm_kb=35144 elapsed_s=1.734
t11_131_8d: cap.sh: group=3016906 rc=0 sampled_group_peak_rss_kb=656196 max_process_vmhwm_kb=481368 elapsed_s=9.783
t11_131_8e: cap.sh: group=3027791 rc=0 sampled_group_peak_rss_kb=536504 max_process_vmhwm_kb=428140 elapsed_s=42.637
t11_131_3: cap.sh: group=3002225 rc=0 sampled_group_peak_rss_kb=130148 max_process_vmhwm_kb=48136 elapsed_s=27.332
t11_132_1:  preflight memory available_gb=20 requested_cap_kb=6144000 required_available_kb=18432000 safety_factor=3 verdict=allow override=0
```

No test failed in the final runs. `t11_131_7c.txt` records an intermediate
run where the fixture still carried the pre-confinement tool hash (only
`tool_sha256` differed; corrected to the verified current `02fd7e58...`).

## 8. Governance checks (actual outputs)

```text
target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=539247 markdown_bytes=51091

target/debug/port_acceptance --root . --check
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=297 pending=25 json_bytes=1112175 markdown_bytes=68348

target/debug/schema_conformance --root . --json
{"additive_changes":0,"baseline_path":"./tests/t11_134_8_support/schema_baseline.json","breaking_changes":0,"errors":[],"evolution":[],"ok":true,"schema":"tekmerion.schema-conformance/1","schema_count":50,...}

target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts

target/debug/python_runtime_gate
PYTHON_RUNTIME_GATE_OK files=65 lines=12500 exceptions=16

git status --porcelain -- '*.py'
(empty; 0 lines)

research/axis-a/proof-consultations.jsonl
0 lines

grep -rn "python3\|python " tests/t11_131_8d_batch tests/t11_131_8e_batch tests/t11_131_8d_support tests/t11_131_8e_support
(0 matches)
```

Frozen oracle count: `research/rust-oracle-manifest.json` remains 12
`oracles` (unchanged). No `.py` file was touched.

## 9. Evidence blob sizes

`research/receipts/t11_135_2_3-measurements/new_blob_sizes.txt` lists the
changed/added files (including the regenerated inventory/acceptance derived
files); the largest is `src/tools/coverage_frontier.rs` at 207,673 bytes.
`awk '$1 >= 8388608' new_blob_sizes.txt` is 0; every changed/added artifact is
below 8,388,608 bytes.

## 10. Unverified / blocked

- No HOL Light / kernel proof was run; none was required for these test and
  guard fixes.
- The FiringControl audit is a source/committed-artifact audit; the historical
  xcii757 benchmark was not re-executed because its committed result records
  `match:true` with no error path.
- T11.135.1 root elimination (removing the `FWD_WC_TEL_2`/`FWD_WC_TEL_3`
  lemmas and generic elimination ahead of splits) is intentionally out of scope
  and was not started.
- No blocker remains for T11.135.2/T11.135.3; the orchestrator may verify and
  publish.
