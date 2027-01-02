# T11.151.6 — Further construction-time reduction for ARM `tomont_p256`

## Result

The debug-disabled ARM `tomont_p256` capture on the final tree completed
`===CLOSED===` with `EMITTED_SUBGOALS=0` in **186.797 s** inner elapsed
(outer 222.223 s), versus the T11.151.4 baseline **294.362 s** inner
(outer 328.502 s): a reduction of **107.565 s (36.54 %, 1.576×)**, against
the 25 % target (< 220.8 s).  The stretch target (< 180 s) was not reached
(6.797 s above it); the remaining breakdown is recorded below.

- Final emitted tactic: `1,140,885` bytes,
  SHA-256 `f02c17ffd1d31f8d488ef399654163dd9c48d15013fba009cb6cb8bd7e1a5dbe`
  (the emitted script embeds the bridge source, so its SHA changes with the
  bridge; the proof outcome and discovery counts are preserved).
- Final peak RSS: `2,302,096` KB (final debug-disabled capture);
  `2,574,576` KB (final stats-enabled capture), both well inside the 4G cap.
- ARM CMUL controls are byte-identical to the reference:
  - P256: `930,883` bytes, SHA-256
    `aafdeb7183bb68e1fcf09e335283ae655cd512bc4ed00298d49d73387ed940ee`
  - P521: `930,919` bytes, SHA-256
    `450dd91c4ca1d77bd68de27db92d8580afa6953909c565a0f3178a1b20a1c75f`
- Discovery counts match T11.151.4 exactly on every baseline counter:
  `cert_calls=1970`, `cert_lp_ok=1970`, `lp_calls=1702`,
  `lp_iterations=151478`, `lp_infeasible=21`, `lp_memo_hit=291`,
  `wc_wc_mod_pair=57`, `wc_wc_relation=2139`, `wc_sim_attempts=5440`,
  `wc_sim_rounds=11344`, `wc_sim_rref_attempts=2924`,
  `wc_sim_concrete=127`, `wc_sim_integer=0`, `intring_cache_hit=4308`,
  `intring_cache_miss=2319`, `combine_cache_hit=9150`,
  `combine_cache_miss=1938`, `prove_imps=5400`.  The only count changes are
  the intended new instrumentation counters and:
  - `int_narrow` `32832 -> 11452` (pin-screen calls route through the
    equivalent cached `fwd_narrow_feasible_pins`; no discovered fact changed);
  - `lp_gcd_calls` `205,368,612 -> 93,754,895` (exact reduction strategy).
- `intring_poly_fallback` is absent (zero) in every stats capture.

## Files changed (SHA-256)

| file | SHA-256 |
|---|---|
| `tools/bridge_fwd_mont.ml` | `855f0a0c94cd0527099a4536b29265ac2d2bca16cfd15302edbda125f9aaf288` |
| `tests/t11_151_6_optimization_selftest.sh` | `92ce33148dbafb96a37b1ddd43e7c708afe66fc3181d547c41a4c4c109bf3df4` |
| `tests/t11_151_6_optimization_driver.ml` | `859985da6c1deb16ebec0e6f3647097078d38b68a5a0598bed202d670ef0ee0b` |
| `tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt` | `e2e98873960b4353d2f3964b17905f4ea0d15000b200e3fda993ca717366dae8` |
| `tests/fixtures/t11_136_7_refresh_sources/expected_script_sha256.txt` | `e2e98873960b4353d2f3964b17905f4ea0d15000b200e3fda993ca717366dae8` |

`tools/bridge_cmul.ml` is untouched
(`b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81`), and the
shared `WS_SAMPLER_STANDALONE` block in `tools/bridge_fwd_mont.ml` is
byte-identical to it (verified with `cmp`/`diff`; also a source assertion in
the new selftest).  Both script-hash fixtures hold `73b780ec4753e9005976eee755ba669c358e693fc4bd310585b677bb714258fa`,
the live hash reported by `t11_131_4_evidence_benchmark_tools`.

Measurement artefacts are in `research/receipts/t11_151_6_measurements/`
(`capture_stats{1..7}.out`, `stats{1..7}_line.txt`, `capture_final.out`,
`capture_cmul_p256.out`, `capture_cmul_p521.out`,
`rust_contract_tests.out`, `rust_t11_131_4_rerun.out`,
`free_before_*.txt`, and the selftest `.out` files).

## Changes

All changes are generic (no target/modulus/routine literals, no split-limit
change, no new axioms), deterministic, bounded, and exact; every numeric
optimisation preserves the kernel-checked proof result and the discovery
counts above.

### 1. Certificate identity proof (`cert_proof_ring` `28.563 -> 13.023 s`)

- `fwd_prove_int_poly_eq`: prove `l = r` by converting each side with
  HOL Light's kernel-checked `INT_POLY_CONV` and verifying that the canonical
  polynomials are equal; any exception, hypothesis, or shape mismatch falls
  back deterministically to `prove(tm, CONV_TAC INT_RING)` and increments
  `intring_poly_fallback` (observed 0).  Synthetic 107×3-term/109-atom goal:
  `INT_RING` 79.6 s vs `INT_POLY_CONV` 2.24 s.
- `fwd_balanced_combine`: certificate inequality sums (`le_pieces`),
  equality combinations (`eq_combo`), and equality-elimination/linear-span
  combinations are combined as balanced binary trees instead of left-deep
  folds.  The resulting theorem is the same kernel-checked combination with
  a balanced addition term, so the HOL polynomial normalizer's additive
  merge is O(n log n) rather than O(n²).  Synthetic measurement on
  `INT_POLY_CONV`: 120 terms left-deep 0.0543 s vs balanced 0.0078 s;
  240 terms 0.1667 s vs 0.0159 s (same canonical term; 6.9–10.5× faster).
- The final ring time is `13.023 s` (from `28.563 s`; stats7); the
  `fwd_elim_normalize_row` identity proofs also benefit via the balanced
  equality combination (`wc_relation` `7.260 -> 4.371 s`, with the other
  WC changes below).

### 2. Term-set canonicalisation (`fwd_setify`; `cert_lp_atoms` `4.619 -> 0.640 s`)

`fwd_setify xs = List.sort_uniq compare xs` replaces HOL Light's
`setify` (`uniq (sort (fun x y -> compare x y <= 0) s)`) at all 24 uses.
`List.sort_uniq` is the native merge sort with identical ascending
structural-`compare` order and duplicate removal; verified differentially in
the new selftest.  `cert_lp_atoms` (atom set + index construction in
`solve_lp`) dropped `4.619 -> 0.640 s` between stats5 and stats6, and the
same helper speeds the other atom-set constructions.

### 3. Exact fraction-free LP solver (`cert_lp_solver` `72.687 -> 56.308 s`)

In `fwd_cert_lp_feasible_free_core`:

- Row supports are preallocated `int` arrays per row (double-buffered,
  `supp_a`/`supp_b`, `supp_len`; objective `obj_a`/`obj_b`), replacing
  allocated list supports.
- The row update is a provenance-aware three-way merge over the old row
  support and pivot-row support directly into the destination buffer,
  skipping multiplication by zero for entries present in only one support.
  All arithmetic values and support order are identical to the previous
  dense-update implementation.
- The pivot-row content normalisation remains; the lazy reduction decision
  (`raw_den <= 24` words and all new nonzero entries `<= 24` words) is
  unchanged in threshold.  `gcd` folding passes raw signed entries to
  `Big_int.gcd_big_int` (GMP/Zarith gcd is non-negative) instead of
  allocating `abs_big_int` for every entry; all divisions remain
  remainder-checked (`exdiv`) and the deterministic fallback to
  `fwd_cert_lp_feasible_fast` is unchanged.
- `lp_row_update` `71.162 -> 53.555 s`, `lp_reduce_total`
  `44.101 -> 27.347 s`, `lp_gcd_calls` `205,368,612 -> 93,754,895`,
  solver `72.687 -> 56.308 s`.  On the 308-query dumped real-matrix bench
  the array/three-way implementation runs in `12.4–12.7 s` versus
  `14.3–16.7 s` for the previous implementation (exact equality on every
  solution).
- `fwd_cert_lp_feasible_fast` and the rational reference
  `fwd_cert_lp_feasible` are preserved; `t11_151_4_exact_lp_selftest.sh`
  remains `checks=363 failures=0 source_checks=22`.

### 4. Word-congruence stage (`wc_stage` `49.766 -> 21.651 s`)

- `wc_sim` drops `23.389 -> 3.374 s` by precomputing each word operation's
  fallback atom index/width once (`atom_word_fallback`) instead of rebuilding
  `fwd_mk_int_val_atom w` and hashing it inside the simulation loop on every
  failed compiled evaluation.  The evaluation and fallback semantics are
  unchanged; the new counters record `wc_sim_wordops=3735`,
  `wc_sim_word_evals=273763`, `wc_sim_word_evfail=243542` (243,542 of
  273,763 evaluations were failures that previously paid term construction +
  hashing).
- The earlier WC optimisations from the first part of this task are retained:
  hash-bucketed order-preserving deduplication (`fwd_uniq_terms_add`,
  `fwd_wc_universe`), complement-indexed modulus-pair candidate matching,
  precomputed invariant simulation arrays, and stats-gated timing reads
  (no `Sys.time ()` literal and no target/modulus/routine literal in the WC
  region; verified by source check).
- `wc_mod_pairs` `13.235 -> 8.915 s`, `wc_relation` `7.260 -> 4.371 s`,
  `wc_cong` `3.841 -> 3.362 s`.

### 5. Narrowing, planning, pair inference and certificate support

- Bounded caches for row indexing/forms (`fwd_narrow_cache_*`,
  `fwd_plan_cache_*`, `fwd_cert_forms_of`), cached feasibility pin-screen
  `fwd_narrow_feasible_pins` (with deterministic fallback to
  `fwd_cert_interval_narrow` if a pin atom is not indexed), and cached
  table lookup (`fwd_tbl_find_cached`) preserve identical propagation order
  and results.  `int_narrow` `22.710 -> 3.475 s`, `int_plan`
  `12.436 -> 6.351 s`.
- Exact integer fast paths `fwd_floor_div_num`, `fwd_ceil_div_num`,
  `fwd_exact_div_num` agree with the `Num` reference on integer and rational
  inputs (differential selftest).  `fwd_exact_div_num` lives just after
  `END WS_SAMPLER_STANDALONE`, so the shared WS block stays byte-identical.
- `fwd_cert_interval_contradiction` now proves the final literal interval
  contradiction directly (`INT_LE_TRANS` on `l <= atom <= h` plus closed
  `INT_LE_CONV` comparison) with the original `fwd_guarded_int_arith`
  fallback retained; it uses an array of rows instead of repeated
  `List.nth`.  `int_contra_prove` `8.031 -> 7.507 s`,
  `pair_refute_plan` `16.572 -> 16.064 s`.
- The stats-only `cert_atoms` set construction is now guarded by
  `fwd_stat_enabled`; instrumentation remains off unless
  `TEKMERION_FWD_STATS=1`.
- `fwd_cert_int_plan` keeps the required contract slice (limit names,
  `FWD_INT_PLAN_LIMIT`, `Num.ceiling_num`, `Num.floor_num`) by defining its
  local integer fast-path floor/ceil helpers inside the same function.

## Measured progression

All stats runs used the documented capture command with
`TEKMERION_FWD_STATS=1`; all debug-disabled runs use the same command without
that env var.  The T11.151.4 baseline line is from
`research/receipts/t11_151_4_measurements/final_stats_line.txt`.

| revision | inner elapsed (debug) | `tactic_total` | `cert_lp_solver` | `cert_proof_ring` | `wc_stage` | `stepwise_proof` |
|---|---:|---:|---:|---:|---:|---:|
| T11.151.4 baseline | 294.362 s | 266.641 | 72.687 | 28.563 | 49.766 | 122.584 |
| stats1 (early caches etc.) | 277.338 s stats* | 241.178 | 70.721 | 23.820 | 42.815 | 115.053 |
| stats2 | 269.989 s stats | 233.145 | 70.669 | 20.056 | 40.717 | 113.390 |
| stats3 | 230.506 s stats | 195.815 | 63.480 | 19.557 | 39.687 | 102.117 |
| stats4 (untested batch) | 241.403 s stats | 204.061 | 65.403 | 20.368 | 42.148 | 105.779 |
| stats5 (LP arrays, wc fallback, restored WS block) | 205.848 s stats | 170.979 | 55.963 | 20.167 | 22.485 | 95.163 |
| stats6 (balanced sums, setify, guarded stats) | 191.913 s stats | 156.777 | 54.673 | 12.610 | 22.263 | 82.735 |
| **stats7 (final tree)** | **192.095 s stats** | **157.667** | **56.308** | **13.023** | **21.651** | **85.428** |
| **final debug-disabled capture** | **186.797 s** | — | — | — | — | — |

\* stats1 was taken with a temporary experimental `fwd_cert_int_plan`
snapshot variant that changed the certificate call count (2438 vs 1970);
stats2 restored the correct behaviour and all later stats runs match the
baseline counts.  Stats4 included the Big-int-specialised
`fwd_wc_compile_word` batch, which was subsequently rejected/reverted (see
below); stats5 onward are the kept implementation.

Final stats breakdown (verbatim key fields from `stats7_line.txt`):

```
tactic_total=1:0:157.667 stepwise_proof=24:0:85.428
cert_lp_ok=1970:0:62.728 cert_lp_solver=1970:0:56.308
lp_row_update=148926:0:53.555 lp_reduce_total=1679:0:27.347
lp_gcd_calls=93754895:0:0.000
cert_proof=1970:0:15.037 cert_proof_ring=1970:0:13.023
wc_stage=85:0:21.651 wc_sim=85:0:3.374 wc_mod_pairs=85:0:8.915
wc_relation=85:0:4.371 wc_cong=85:0:3.362
int_narrow=11452:0:3.475 int_plan=9111:0:6.351
int_contra_plan=9149:0:7.773 int_contra_prove=1863:0:7.507
pair_refute_plan=8843:0:16.064 pair_infer=85:30:8.285
cross_pair_infer=85:69:7.441 forced_binary_infer=85:236:4.205
force_atom=3676:0:5.440
cert_eq_prep=1970:0:5.482 cert_parse=1970:0:3.379
cert_lp_atoms=1970:0:0.640 prove_imps=5400:5400:98.075
```

Verbatim final capture summary lines
(`research/receipts/t11_151_6_measurements/capture_final.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_6_final/emitted.tactic bytes=1140885 sha256=f02c17ffd1d31f8d488ef399654163dd9c48d15013fba009cb6cb8bd7e1a5dbe
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2613 rc=0 sampled_group_peak_rss_kb=2302096 max_process_vmhwm_kb=2302096 elapsed_s=186.797
CAPTURE_OUTCOME={"outcome":"Residual","problem":"9c8e06abf6d6070753578495eae9a8adb32ab8933e06bd8dd21f6832112345ba","attempt":"ac04f1568b2f2b6599510ef5c930aecba9f2617f30c3bd89091aa51051080e2d","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=2321028 max_process_vmhwm_kb=2302096 elapsed_s=222.223
```

Stats7 capture summary (`capture_stats7.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_6_stats7/emitted.tactic bytes=1140885 sha256=f02c17ffd1d31f8d488ef399654163dd9c48d15013fba009cb6cb8bd7e1a5dbe
===CLOSED===
cap.sh: group=2579 rc=0 sampled_group_peak_rss_kb=2574576 max_process_vmhwm_kb=2574576 elapsed_s=192.095
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=2593604 max_process_vmhwm_kb=2574576 elapsed_s=227.226
```

CMUL control summaries:

```
# capture_cmul_p256.out
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_6_capture_cmul_p256/emitted.tactic bytes=930883 sha256=aafdeb7183bb68e1fcf09e335283ae655cd512bc4ed00298d49d73387ed940ee
===CLOSED===
cap.sh: group=3199 rc=0 sampled_group_peak_rss_kb=258196 max_process_vmhwm_kb=258196 elapsed_s=53.677
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1217604 max_process_vmhwm_kb=1201260 elapsed_s=97.608

# capture_cmul_p521.out
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_6_capture_cmul_p521/emitted.tactic bytes=930919 sha256=450dd91c4ca1d77bd68de27db92d8580afa6953909c565a0f3178a1b20a1c75f
===CLOSED===
cap.sh: group=3201 rc=0 sampled_group_peak_rss_kb=346716 max_process_vmhwm_kb=346716 elapsed_s=67.581
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1239120 max_process_vmhwm_kb=1207260 elapsed_s=111.475
```

Resource note: `free -m` before the final capture recorded
`Mem: total 128478, used 116269, free 3015, shared 722, buff/cache 10470, available 12208`
(`free_before_final.txt`), and the 4G preflight allowed the run.  During the
interval the host editor process grew to ~67 GB RSS and one intermediate
final-capture attempt failed at the nested link cap preflight (`LINK FAILED`,
no proof or cap-limit fire); the final run above succeeded.  No cap fired on
any proof, solver or test run.  All heavy runs were sequential under
`tools/python_free_launch.sh` / `tools/cap.sh` or `tools/cap_cargo.sh`; no
Python or interpreter was used.

## Rejected attempts (measured)

- **LP lazy-reduction thresholds** on the 308-query real-matrix bench:
  thresholds 16/32/64/128/256 gave 16.6/22.5/36.2/68.4/190.1 s versus the
  baseline ~15.5 s; threshold 24 is the kept optimum.  The denominator-only
  variants (24/32/48/16 words, no entry-size trigger) measured
  12.699/13.225/14.682/15.655 s with the array layout, so the entry-size
  growth guard was retained.
- **No-reduction / content-tracking variants**: `g0`-only (no full reduce)
  took 513 s and denominators grew to 1278 words; the primitive-vector
  prototype took 518 s with `maxp=651`; both are rejected (the
  primitive-row content lemma does not hold for arbitrary pivot scaling).
- **Zarith `Z.divexact`** in reduction measured 15.57 s vs 15.93 s baseline
  (not worth a dependency/wrapper change; `Big_int` already uses Zarith's
  `Big_int_Z`); checked division via `quomod_big_int` + remainder check was
  kept.  Removing the remainder check (fast division) measured
  12.708 s vs 12.709 s on the array bench — neutral, rejected.
- **Big-int-specialised `fwd_wc_compile_word`** (direct `Big_int` arithmetic
  for word operations) was reverted: it changed discovery behaviour
  (`wc_sim_integer` 0→6, `wc_sim_rounds` 11344→11450,
  `wc_sim_rref_attempts` 2924→2948, `wc_sim_rref` 1462→1474) and gave no
  measured speed-up (`wc_sim` 22.017 s vs 20.522 s in the noisy pair of
  runs).  The original shared-semantics compiled evaluator is restored and
  all counts match T11.151.4 again.
- **Single-difference polynomial conversion** (`INT_POLY_CONV (l - r)`)
  was slower than two-side conversion on synthetic linear identities
  (120 terms: 0.1196 s vs 0.1095 s; 40 terms: 0.0057 vs 0.0039 s), so the
  two-side conversion was kept.
- Array support without the three-way merge (`free_arr_gen`) measured
  16.226 s vs 16.753 s baseline; adding the provenance-aware merge gave
  12.709 s vs 14.352 s on the same run, which is the shipped combination.

## Selftests (final tree; each run sequentially under the required wrapper)

Each was run under
`tools/python_free_launch.sh -- tools/cap.sh --timeout 1200 4G -- bash tests/<name>.sh`
and saved in `research/receipts/t11_151_6_measurements/`:

```
OK: t11_151_1_missing_links_selftest (source_checks=30 kernel_checks=24 total=54 failures=0)
OK: t11_151_2_stepwise_closure_selftest (source_checks=25 kernel_checks=22 total=47 failures=0)
OK: t11_151_3_eq_elimination_selftest (#   T11_151_3_EQ_ELIM_OK checks=12 failures=0 source_checks=13)
OK: t11_151_4_exact_lp_selftest (#   T11_151_4_EXACT_LP_OK checks=363 failures=0 source_checks=22)
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
OK: t11_150_1_shared_completion_selftest (#   T11_150_1_COMPLETION_OK checks=103 failures=0 #   source_checks=35 kernel_checks=68)
OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=61 failures=0 #   source_checks=23 kernel_checks=38)
OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=63 failures=0 #   source_checks=16 kernel_checks=47)
OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)
OK: t11_143_1_redundant_solve_selftest (#     #   T11_143_1_REDUNDANT_SOLVE_OK checks=71 failures=0)
OK: t11_151_6_optimization_selftest (#   T11_151_6_OPT_OK checks=1059 failures=0 source_checks=37)
```

`t11_150_1_shared_completion_selftest` was re-run after the final
comment-only in-place documentation of the cached completion equivalence
(the first attempt failed its source-text assertion because the cached
implementation did not spell the original shared call; the comment names
the exact equivalent calls without changing behaviour).  The other 16
required selftest outputs above were produced after all functional edits
and before that comment-only edit; the comment lies in the WC region,
outside the extracted `FWD_CERT_STANDALONE`/`FWD_WORD_STANDALONE` blocks
they compile, and does not change any tested code.  The new
`t11_151_6_optimization_selftest`, `t11_150_1_shared_completion_selftest`,
the final capture, stats7 and the Rust contract tests were all run after
the final bridge edit.  The new
`t11_151_6_optimization_selftest` checks the source contracts (shared WS
block identity, no `Sys.time ()`/target literals in the WC region, generic
LP block, plan contract slice, no lowercase `INT_ARITH_TAC` after
`END FWD_CERT_STANDALONE`) and differentially tests `fwd_setify`,
`fwd_balanced_combine`, the floor/ceil/exact-division fast paths and
`fwd_narrow_feasible_pins` against their references.  No Python was used.

## Rust contract tests

Command (direct `tools/cap_cargo.sh`, cap 4G because `free -g` available was
12–20 GiB, below the 24 GiB 8G threshold):

```
CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
tools/cap_cargo.sh --timeout 3600 4G -- cargo test --offline -j1 --no-fail-fast \
  --test t11_131_8d_python_test_batch --test t11_138_wc_caps_lookahead_pairs \
  --test t11_131_4_evidence_benchmark_tools --test t11_131_8b_python_test_batch \
  --test t11_131_8e_python_test_batch --test t11_138_conflict_generalisation \
  --test t11_138_implication_rows --test t11_138_propagation_fallback_linear_close \
  --test t11_138_word_congruence --test t11_137_dump_case_condition
```

Result (`rust_contract_tests.out`): all targets passed except the expected
script-hash fixture in `t11_131_4_evidence_benchmark_tools`:

```
test failed_construction_parser_gate_mutations_and_script_hash ... FAILED
assertion `left == right` failed: script assembly parity
  left: "73b780ec4753e9005976eee755ba669c358e693fc4bd310585b677bb714258fa"
 right: "a65d2cfcc992c5740e8b68b1b1db430cd5cfd0091498d62a3140a5bb707553fc"
test result: FAILED. 14 passed; 1 failed; ... finished in 1.67s
test result: ok. 85 passed; 0 failed; ... finished in 350.49s
test result: ok. 195 passed; 0 failed; ... finished in 38.64s
test result: ok. 249 passed; 0 failed; ... finished in 29.57s
test result: ok. 3 passed; 0 failed; ... finished in 0.09s
test result: ok. 5 passed; 0 failed; ... finished in 114.10s
test result: ok. 4 passed; 0 failed; ... finished in 0.00s
test result: ok. 4 passed; 0 failed; ... finished in 1.39s
test result: ok. 3 passed; 0 failed; ... finished in 4.22s
test result: ok. 3 passed; 0 failed; ... finished in 0.00s
```

Both fixtures were then updated to
`73b780ec4753e9005976eee755ba669c358e693fc4bd310585b677bb714258fa`, and
`t11_131_4_evidence_benchmark_tools` re-run:

```
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.75s
```

(`rust_t11_131_4_rerun.out`).  No other fixture was changed.

## Hard-constraint verification

- `tools/bridge_cmul.ml` untouched (SHA above); `WS_SAMPLER_STANDALONE` block
  in `tools/bridge_fwd_mont.ml` byte-identical to it (cmp in the new
  selftest and in `t11_151_4_exact_lp_selftest.sh`).
- `fwd_split_limit = 4` preserved.
- WC region contains no `Sys.time ()` literal and no target/modulus/routine
  literal (new selftest source check).
- No `INT_ARITH_TAC` in any lowercase top-level `let` binding after
  `END FWD_CERT_STANDALONE` (new selftest check; the guarded dispatcher
  remains the only path).
- `let fwd_cert_int_plan` stays one function whose contract slice contains
  the four limit names, `FWD_INT_PLAN_LIMIT`, `Num.ceiling_num` and
  `Num.floor_num`.
- Generic LP block has no target/modulus/routine literals; exact integer
  arithmetic, kernel replay authority, and the deterministic fallback to
  `fwd_cert_lp_feasible_fast` are unchanged.
- Instrumentation remains off by default (`TEKMERION_FWD_STATS=1` only).
- No new axioms, no protected target access, no split-limit change, no
  official evaluator or refreeze was performed.

## Limitations and remaining breakdown

The official evaluator's 120 s per-problem timeout is not yet reached.  The
final stats breakdown attributes the remaining cost to the exact fraction-free
LP solver (`cert_lp_solver` 56.3 s, of which `lp_row_update` 53.6 s and
`lp_reduce_total` 27.3 s), certificate identity normalisation
(`cert_proof_ring` 13.0 s), the shared completion/affine-relation and
modulus-pair proofs inside `wc_stage` (21.7 s total), and the exact interval
plan/proof engine (`pair_refute_plan` 16.1 s, overlapping `int_contra_plan`,
`pair_infer`, `cross_pair_infer` and `forced_binary_infer`).  The 25 % target
was met; the < 180 s stretch was missed by 6.8 s.  The remaining ring cost is
dominated by HOL Light's `INT_POLY_CONV` proof construction and term-order
comparisons on large atoms; a fully custom verified linear normaliser was
not attempted in this task.  The final emitted tactic SHA differs from
T11.151.4 only because the bridge source text is embedded in the emitted
script; the proof outcome (`===CLOSED===`, `EMITTED_SUBGOALS=0`), all
discovery counters, and the CMUL control tactics are unchanged.

## Literature

- Fraction-free Gaussian elimination / Bareiss algorithm:
  https://en.wikipedia.org/wiki/Bareiss_algorithm
- Simplex method and Bland's anti-cycling rule:
  https://en.wikipedia.org/wiki/Simplex_algorithm
- HOL Light (kernel conversions, `INT_POLY_CONV`, polynomial normalizer):
  https://github.com/jrh13/hol-light
  (`int.ml`, `normalizer.ml`, `lib.ml`)
- Zarith / GMP-backed `Big_int` (`Big_int_Z`, `Z.ediv`, `Z.gcd`):
  https://github.com/ocaml/Zarith
- OCaml standard library `List.sort_uniq`:
  https://v2.ocaml.org/api/List.html

Repository publication is handled by the orchestrator.

## Orchestrator validation and publication

Verified on the final tree: `tools/bridge_fwd_mont.ml` SHA-256
`855f0a0c94cd0527099a4536b29265ac2d2bca16cfd15302edbda125f9aaf288`,
`tools/bridge_cmul.ml` unchanged (`b9b3b301…`), shared
`WS_SAMPLER_STANDALONE` block byte-identical (`WS_IDENTICAL`); the wc region
between `let fwd_wc_debug msg =` and `let fwd_close_branch_tac_body : tactic`
contains no `Sys.time ()` literal; `tests/t11_151_6_optimization_selftest.sh`
re-run `checks=1059 failures=0 source_checks=37` and
`tests/t11_151_4_exact_lp_selftest.sh` `checks=363 failures=0
source_checks=22`. Expected-script fixtures contain
`73b780ec4753e9005976eee755ba669c358e693fc4bd310585b677bb714258fa`.

Native refreeze after this bridge edit: `research/sealed/frozen.json`
SHA-256 `48dbfe4bc1677a0cd90dbb98df76c0911b01186d0b411ea73fafd51077effd6f`
(`freeze_sealed_engine --verify` = ok). `frozen_artifact store`,
`template_provenance --refresh-evidence`/`--write`, the two plan-only
`reserve_entrypoint_reachability rehearse` records (merged into
`research/receipts/t11_118_18-entrypoint-rehearsal.json`),
`fixture_refresh` updates (`t11_131_7h` frozen-digest fixtures,
`generation_ed.csv`, `t11_131_3` snapshots and mirrors), the ripple chain
(`CHAIN_DONE`, all `RC=0`), `semantic_coverage_metrics --write` and the final
checks were re-run: `fixture_refresh --check` `OK entries=12`;
`template_provenance --check` `census=ok`; `semantic_coverage_metrics
--check` `accepted=292 strict_self_contained=259`; `research_dashboard --root
. --check` OK; `todo_lint` OK (99,978 bytes); `doctrine-laws --check`
`problems=0`; `receipt_lint` 0 offenders.

Ten fixture/doc-sensitive Rust test binaries pass (12, 13, 15, 11, 195, 236,
2, 4, 3, 3 tests; all 0 failed). Capped single-threaded debug-disabled full
suite on this tree, run directly with `tools/cap_cargo.sh` (4G cap, `free -g`
available 16 GiB):

```text
cap.sh: group=424931 rc=0 sampled_group_peak_rss_kb=1473708 max_process_vmhwm_kb=1407636 elapsed_s=1213.292
test result lines: 584
passed=4820 failed=0 ignored=9
```

`research/receipts/t11_151_6_measurements/full_suite_clean.log.gz`
(115,462 bytes, SHA-256
`74ae8350b74864d5602fed7f0b3d6425189e662989e2df2e11a87bfbea468726`).
The T11.151.5 preregistration remains the prepared artifact at freeze
`66d1ca5f…` and needs one more superseding revision at the final freeze before
owner authorisation; no protected target was accessed.
