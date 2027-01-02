# T11.152.2 — goal-projected mathematical discovery

Date: 2027-01-02
Branch / HEAD at start: `staging`, `da10d6e4de8049b3b99d7531299fe87f3b83941a`
(`T11.152.1: bound-aware integral completion in shared ws_rref_complete`)

Repository publication is handled by the orchestrator.

## Working-tree changes

Modified tracked files:

- `tools/bridge_fwd_mont.ml`
- `tools/bridge_cmul.ml`

New untracked files:

- `tests/t11_152_2_goal_projected_discovery_selftest.sh`
- `tests/t11_152_2_goal_projected_discovery_driver.ml`
- `research/receipts/t11_152_2_goal_projected_discovery.md` (this file)
- `research/receipts/t11_152_2_measurements/` (verbatim measurement outputs)

Pre-existing untracked files left untouched:

- `Tekmerion 898 proof compiler roadmap.md`
- `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`

No file under `src/` was modified. No existing test was edited or skipped. No
expected-script hash fixture required refreshing (all targeted Rust tests passed
against the existing fixtures).

File SHA-256 values after the work:

```
36167f9bb33c3cb7a427a39b0b149e946e98a80b280a7340817adc7d438d6510  tools/bridge_fwd_mont.ml
04289618cc170bb9131dbe475c6aeae4f721212a0579591b89cd55c3c0babf6a  tools/bridge_cmul.ml
ecfe6f002dfe764e47ab0211a7ea2c692f722805c8eac65c339df60d302b9698  tests/t11_152_2_goal_projected_discovery_selftest.sh
edd645b90e291cfcae49c0512d47524a1d936a56af168ef6268bc285eed4054b  tests/t11_152_2_goal_projected_discovery_driver.ml
```

`cmp` of the extracted `BEGIN WS_SAMPLER_STANDALONE` … `END WS_SAMPLER_STANDALONE`
blocks of `tools/bridge_fwd_mont.ml` and `tools/bridge_cmul.ml`: identical
(asserted by the new selftest).

## What was implemented

### 1. Shared `WS_SAMPLER_STANDALONE` block (byte-identical in both bridges)

Generic, capped, deterministic goal-projected affine analysis:

- `ws_proj_dense_rref` / `ws_proj_dense_rank` / `ws_proj_dense_nullspace`:
  exact rational dense row reduction, rank, and nullspace basis over `Num`.
- `ws_affine_membership`: shared exact membership/provenance reducer through
  the RREF pivot rows.
- `ws_affine_proj_data`: builds the exact affine parameterisation `x = x0 + N z`
  from `ws_affine_rref_core` and computes the projected variation matrix
  `P N` on the caller-supplied relevant atom indices, its rank `r_P`, projected
  nullity `nfree - r_P`, and projected invariant dimension `|R| - r_P`.
- `ws_affine_projection`: returns (as a plain nested tuple)
  - total unresolved count / system rank / nullity and relevant unresolved count;
  - projected rank, projected nullity, projected invariant dimension;
  - a basis of the projected invariant subspace
    `U = { g supported on relevant atoms : g in rowspace(A_U) }`, computed by
    kernel elimination of the relevant-coordinate restriction map (not by
    re-listing RREF rows), with primitive integer forms and exact rational
    row provenance;
  - binary conditional dependencies among relevant 0/1 atoms: pair equalities
    `c_i - c_j = 0`, pair complements `c_i + c_j = 1`, and small-support
    relations from the invariant basis, deduplicated and classified;
  - modular/integrality restrictions from integer relations: gcd of irrelevant
    coefficients moved out of a relation, small-support single-term divisibility
    congruences on relevant atoms, and a bounded pair combination of reduced
    pivot rows (weights in `{1,2,-1,-2}`); congruence normalization, infeasible
    obstruction counts, deterministic integer-witness spread, and a distinct
    `rational_only` count with `int_ok = false` never presented as an integer
    identity;
  - honest independence metrics: raw relation count, coefficient rank, rank of
    the relation coefficient set modulo the existing row space (computed by
    exact quotient residuals, not by row count), restricted-projection rank,
    count of relations that actually restrict projected freedom, and projected
    rank before/after appending the recovered relations.
- All caps are explicit (`ws_proj_max_relevant = 256`,
  `ws_proj_max_free = 256`, `ws_proj_max_rows = 512`,
  `ws_proj_max_cols = 512`, `ws_proj_max_pairs = 4096`,
  `ws_proj_max_relations = 256`, `ws_proj_max_modular = 128`,
  `ws_proj_max_combo = 2048`, `ws_proj_witness_cap = 8`,
  `ws_proj_small_support = 4`, `ws_proj_small_coeff = 4`). Oversized inputs
  return `ok = false` with a `WS_PROJ_CAP*` tag and never raise out of the
  function. Existing `ws_affine_relations` / `ws_affine_measure` signatures
  and 12-tuple returns are unchanged.

### 2. Forward-Montgomery production wiring (`tools/bridge_fwd_mont.ml`, outside the shared block)

- `fwd_wc_projection_analyze` / `fwd_wc_affine_projection_rows` reuse
  `fwd_wc_rel_prepare` and return the shared projection analysis plus fail-closed
  `FWD_WC_PROJ_CAP` tags.
- `fwd_wc_projection_print` emits the gated companion measurement line
  `FWD_WC_PROJECT label=...` with total unresolved/rank/nullity, relevant
  count, projected rank/nullity/invariant dimension, raw relation count,
  coefficient rank, rank modulo existing row space, projected relation rank,
  restricting relations, projected rank after, projected reduction, binary
  equality/complement/other counts, modular count/obstructions/moduli, witness
  count/spread and rational-only count. The existing `FWD_WC_MEASURE` format
  literal is unchanged.
- `fwd_wc_affine_relation_rows` now also feeds the projected invariant basis
  and binary dependencies from `ws_affine_projection` through the existing
  `fwd_wc_certify_relation` + proportional-form dedupe path, with the same
  caps and failure tags; the production stage calls the projection wrapper
  before and after installing certified rows, while `add_sim_row` and existing
  binary hint updates are unchanged.

### 3. New selftest

`tests/t11_152_2_goal_projected_discovery_selftest.sh` extracts the standalone
blocks, checks shared block byte-identity, new source tokens, preserved
contracts (`let fwd_split_limit = 4;;`, no `Sys.time ()` in the WC region, no
target/modulus literals in the shared block, no lowercase `int_arith_tac`
after `END FWD_CERT_STANDALONE`, existing `FWD_WC_MEASURE` literal), and runs
`tests/t11_152_2_goal_projected_discovery_driver.ml` in real HOL Light under
`tools/cap.sh` (skips cleanly without `.bench/hol-light-stamp3/hol.sh`).

Driver coverage: (a) projected rank strictly below total nullity with exact
value; (b) projected invariant basis with provenance and honest rank modulo
existing row space; (c) equality and complement pair dependencies, plus an
irrelevant-only relation shown not to reduce projected freedom; (d) `2x+y=7`
forcing `y ≡ 1 (mod 2)`, a row-combination modulus, and rational-only `2x=1`
kept distinct from integer identity `x=1`; (e) determinism and cap fail-closed
cases; (f) real kernel certification through `fwd_wc_affine_relation_rows`
and `fwd_wc_affine_projection_rows`, including fixed-atom `fwd_prove_imps`
substitution and proportional-form dedupe.

## Commands and verbatim results

Memory check before heavy runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          56          27           5          48          68
Swap:            125          55          69
```

(saved in `research/receipts/t11_152_2_measurements/free_before_selftests.txt`).

### Selftests

Each selftest was run sequentially from the repository root as:

```
tools/python_free_launch.sh -- tools/cap.sh --timeout 1200 4G -- bash tests/<name>.sh
```

Verbatim summary lines (full outputs saved under
`research/receipts/t11_152_2_measurements/selftest_<name>.out`):

```
OK: t11_152_2_goal_projected_discovery_selftest (#     T11_152_2_GOAL_PROJECTED_KERNEL checks=35 failures=0 source_checks=67 total_checks=102)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=312032 max_process_vmhwm_kb=288772 elapsed_s=68.084
OK: t11_152_1_bound_aware_completion_selftest (#     T11_152_1_BOUND_KERNEL checks=53 failures=0 source_checks=72 total_checks=125)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=312240 max_process_vmhwm_kb=288972 elapsed_s=67.432
OK: t11_151_1_missing_links_selftest (source_checks=30 kernel_checks=24 total=54 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=309972 max_process_vmhwm_kb=286764 elapsed_s=67.240
OK: t11_151_2_stepwise_closure_selftest (source_checks=25 kernel_checks=22 total=47 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=309696 max_process_vmhwm_kb=286748 elapsed_s=67.690
OK: t11_151_3_eq_elimination_selftest (#   T11_151_3_EQ_ELIM_OK checks=12 failures=0 source_checks=13)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=309844 max_process_vmhwm_kb=286680 elapsed_s=67.194
OK: t11_151_4_exact_lp_selftest (#   T11_151_4_EXACT_LP_OK checks=363 failures=0 source_checks=22)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=8784 max_process_vmhwm_kb=4416 elapsed_s=0.270
OK: t11_151_6_optimization_selftest (#   T11_151_6_OPT_OK checks=1059 failures=0 source_checks=37)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=309060 max_process_vmhwm_kb=285860 elapsed_s=67.306
OK: t11_151_7_optimization_selftest (#         T11_151_7_OPT_OK checks=31 failures=0 source_checks=32)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=310116 max_process_vmhwm_kb=286868 elapsed_s=67.753
OK: t11_151_8_optimization_selftest (#   T11_151_8_OPT_OK checks=36 failures=0 source_checks=28)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=309996 max_process_vmhwm_kb=286688 elapsed_s=67.273
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=311192 max_process_vmhwm_kb=353132 elapsed_s=68.628
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=286644 max_process_vmhwm_kb=263468 elapsed_s=67.792
OK: t11_150_1_shared_completion_selftest (#   T11_150_1_COMPLETION_OK checks=103 failures=0 #   source_checks=35 kernel_checks=68)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=314768 max_process_vmhwm_kb=286840 elapsed_s=134.471
OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=61 failures=0 #   source_checks=23 kernel_checks=38)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=289568 max_process_vmhwm_kb=261604 elapsed_s=132.668
OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=63 failures=0 #   source_checks=16 kernel_checks=47)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=256852 max_process_vmhwm_kb=233564 elapsed_s=63.621
OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=291052 max_process_vmhwm_kb=262964 elapsed_s=133.900
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=290364 max_process_vmhwm_kb=262296 elapsed_s=132.581
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=264380 max_process_vmhwm_kb=241196 elapsed_s=63.887
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=263524 max_process_vmhwm_kb=240540 elapsed_s=63.502
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=284336 max_process_vmhwm_kb=256440 elapsed_s=132.256
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=276620 max_process_vmhwm_kb=253516 elapsed_s=66.317
OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=8664 max_process_vmhwm_kb=4352 elapsed_s=0.439
OK: t11_143_1_redundant_solve_selftest (#     #   T11_143_1_REDUNDANT_SOLVE_OK checks=71 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=296376 max_process_vmhwm_kb=273344 elapsed_s=69.781
```

### Targeted Rust contract tests

Command (verbatim):

```
CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 tools/cap_cargo.sh --timeout 1800 8G -- cargo test --offline -j1 --no-fail-fast --test t11_131_8d_python_test_batch --test t11_131_4_evidence_benchmark_tools --test t11_136_7_fixture_refresh
```

Result lines (full output in `research/receipts/t11_152_2_measurements/rust_contract_tests.out`):

```
running 15 tests
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
running 195 tests
test result: ok. 195 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 23.44s
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Exit status `rc=0`.

### Production measurement capture (`arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`)

`free -g` before capture (saved in
`research/receipts/t11_152_2_measurements/free_before_capture_arm_tomont_p256_dbg.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          57          27           6          48          67
Swap:            125          55          69
```

Command (verbatim, as specified):

```
free -g > research/receipts/t11_152_2_measurements/free_before_capture_arm_tomont_p256_dbg.txt; rm -rf .bench/t11_152_2_capture_tomont_p256_dbg; env TEKMERION_FWC_DEBUG=1 TEKMERION_FWD_STATS=1 TEKMERION_FWD_WC_MEASURE=1 tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh --task arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --arch arm --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_tomont_p256.o --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.txt --mode answer --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome --cap 4G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_152_2_capture_tomont_p256_dbg > research/receipts/t11_152_2_measurements/capture_arm_tomont_p256_dbg.out 2>&1
```

Key lines from `research/receipts/t11_152_2_measurements/capture_arm_tomont_p256_dbg.out`:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_152_2_capture_tomont_p256_dbg/emitted.tactic bytes=1273605 sha256=5e96cf56bc1b22c73d13195ca09784a24a3ee33449a218199209e8e9cf242051
=== capture exit rc=0 ===
===CLOSED===
cap.sh: group=2901 rc=0 sampled_group_peak_rss_kb=2007876 max_process_vmhwm_kb=2007876 elapsed_s=99.667
CAPTURE_OUTCOME={"outcome":"Residual","problem":"9c8e06abf6d6070753578495eae9a8adb32ab8933e06bd8dd21f6832112345ba","attempt":"b79f9d251d22043dcf24719b26dafb3db7067135490b465071c7a9b17475b6ab","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=2018052 max_process_vmhwm_kb=1999172 elapsed_s=139.037
```

The inner kernel run closed the goal (`===CLOSED===`, `EMITTED_SUBGOALS=0`) and
exited `rc=0`; the top-level capture wrapper classified the transcript as
`Residual` with `verified_close:false` and exited `rc=20` (the wrapper requires
a separate structured adjudication for that classification). Reported verbatim
as observed; no result was adjusted or re-run to hide this.

The kernel console contains 132 `FWD_WC_MEASURE` and 103 `FWD_WC_PROJECT`
lines (full list saved as
`research/receipts/t11_152_2_measurements/capture_arm_tomont_p256_dbg_wc_lines.txt`;
full console copied to
`research/receipts/t11_152_2_measurements/capture_arm_tomont_p256_dbg_emitted.console`).
Representative verbatim projected measurement lines:

```
FWD_WC_PROJECT label=before ok=true inconsistent=false cap= unresolved=128 rank=70 nullity=58 relevant=44 proj_rank=36 proj_nullity=22 proj_invariant_dim=8 raw_relations=8 rel_coeff_rank=8 rel_rank_mod_rows=0 proj_rel_rank=8 restricting_relations=8 proj_rank_after=36 proj_reduction=0 binary_eq=5 binary_complement=0 binary_other=0 modular=9 mod_infeasible=0 moduli=[2,3,4294967296] witness_n=0 witness_spread=-1 rational_only=0
FWD_WC_PROJECT label=after ok=true inconsistent=false cap= unresolved=163 rank=88 nullity=75 relevant=70 proj_rank=62 proj_nullity=13 proj_invariant_dim=8 raw_relations=8 rel_coeff_rank=8 rel_rank_mod_rows=0 proj_rel_rank=8 restricting_relations=8 proj_rank_after=62 proj_reduction=0 binary_eq=0 binary_complement=0 binary_other=0 modular=5 mod_infeasible=0 moduli=[2,4294967296] witness_n=7 witness_spread=0 rational_only=0
```

Observed honest-independence signature across the captured run: where the
projection analysis was uncapped, `rel_rank_mod_rows` was consistently `0`
(recovered relations are logical consequences of the existing row space and are
not counted as new independent rational constraints), `proj_reduction` was `0`
(as expected for adding consequences), `restricting_relations` equalled
`proj_rel_rank` and never exceeded `proj_invariant_dim`, and some stages found
modular restrictions (e.g. `moduli=[2,3,4294967296]`, `modular=9`) and binary
pair dependencies (`binary_eq=5`, `binary_complement=0`). Fail-closed caps
fired when the working system exceeded the configured caps (e.g.
`wc_cap_wc_proj:FWD_WC_PROJ_CAP=14`, `wc_cap_wc_relation:FWD_WC_REL_CAP=14` in
the `FWD_STATS` lines) and were recorded as caps, not silent truncation.

## Measurement files

All under `research/receipts/t11_152_2_measurements/`:

- `free_before_selftests.txt`
- `free_before_rust_tests.txt`
- `free_before_capture_arm_tomont_p256_dbg.txt`
- `selftest_<name>.out` for the new selftest and all 21 existing selftests
- `rust_contract_tests.out`
- `capture_arm_tomont_p256_dbg.out`
- `capture_arm_tomont_p256_dbg_wc_lines.txt`
- `capture_arm_tomont_p256_dbg_emitted.console`

Largest measurement file is 2,084,237 bytes, below the 8 MiB evidence limit.

## Honest limitations / notes

- Recovered projected invariant and binary pair relations are certified and
  installed through the existing path; modular congruences are reported as
  measurement restrictions and are not installed as equality rows (a congruence
  is not a linear equality over integers).
- Modular restriction discovery is capped and based on the reduced row basis
  plus bounded small-weight pair combinations and small-support single-term
  divisibility; it is not an exhaustive integer-lattice projection. Where no
  deterministic integer witness point was obtained, `witness_n=0` and
  `witness_spread=-1` are reported honestly.
- Projected analysis is capped (fail-closed with explicit cap tags); in the
  production capture, 14 events hit the projection cap and 14 hit the existing
  relation-row cap, and those are reported as caps rather than results.
- The capture wrapper's top-level `CAPTURE_OUTCOME` is `Residual` with
  `verified_close:false` and exit code 20 even though the inner kernel transcript
  reports `===CLOSED===` and `EMITTED_SUBGOALS=0`; this is recorded verbatim.
- No protected/sealed/reserve/preregistration material was accessed, no
  `.py` file was read, edited, or executed, and no source file under `src/` was
  modified.
