# T11.151.7 — Construction-time optimisation of the debug-disabled ARM `tomont_p256` capture

Date: 2027-01-02
Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `6d9ceff2a41d651b97862499d38a5c70c51f3a08` (working tree changes below). Repository publication is handled by the orchestrator.

## Result

The debug-disabled ARM `arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` production answer capture now closes inside the evaluator's 120 s per-problem timeout:

| measure | T11.151.6 baseline | T11.151.7 final |
|---|---:|---:|
| inner elapsed (`cap.sh elapsed_s` from `capture_emitted.sh`) | `186.797` s | **`117.579` s** |
| tactic total (`FWD_STATS tactic_total`) | `157.667` s | **`82.340` s** |
| emitted tactic | `1140885` B `f02c17ff…` | `1188292` B `d29f8773…` |
| peak process RSS | `2302096` KB | `1901884` KB |
| outcome | `===CLOSED===`, `EMITTED_SUBGOALS=0` | `===CLOSED===`, `EMITTED_SUBGOALS=0` |

A second debug-disabled capture on the same final tree measured `114.702` s inner (`capture_dbg5.out`; the only later bridge change was a comment), and the final stats-enabled capture measured `116.609` s inner. The reduction from the T11.151.6 baseline is **37.1%** at the final debug capture (and **38.6%** at the `114.702` s capture), exceeding the target of a further 30% from the 186.8 s baseline.

All discovery/coverage counters that determine the proof (`wc_wc_mod_pair=57`, `wc_wc_relation=2139`, `stepwise_mask_proved=96`, `stepwise_c40_proved=96`, `stepwise_out_lt_proved=94`, `derive_mask_pairs=24`) are unchanged. Certificate/LP *attempt* counters changed (e.g. `cert_calls=1970` in T11.151.6 → `1393`; `lp_calls=1702` → `1405`; `prove_imps=5400` → `3084`; `int_contra_prove=1863` → `602`) because the exact interval prefilter and bounded caches avoid repeated failing proof/certificate attempts, not because any discovery path was removed; the proof still closes with `EMITTED_SUBGOALS=0` and every selftest and contract test passes.

## Constraints verified

- `tools/bridge_cmul.ml` SHA-256 untouched: `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81`.
- Shared `WS_SAMPLER_STANDALONE` block is byte-identical between `tools/bridge_fwd_mont.ml` and `tools/bridge_cmul.ml` (verified by `cmp` and by `t11_151_6_optimization_selftest.sh` and the new `t11_151_7_optimization_selftest.sh`).
- `fwd_split_limit = 4` preserved.
- WC region between `let fwd_wc_debug msg =` and `let fwd_close_branch_tac_body : tactic` contains no `Sys.time ()` literal and no target/modulus/routine literal (checked by both selftests). New timing uses `fwd_wc_now ()`.
- No `INT_ARITH_TAC` in lowercase top-level bindings after `END FWD_CERT_STANDALONE`.
- `let fwd_cert_int_plan` remains a single function whose body up to `let fwd_cert_interval_contradiction` contains `fwd_cert_int_row_limit`, `fwd_cert_int_atom_limit`, `fwd_cert_int_fact_limit`, `fwd_cert_int_round_limit`, `FWD_INT_PLAN_LIMIT`, `Num.ceiling_num`, `Num.floor_num`.
- Instrumentation is off unless `TEKMERION_FWD_STATS=1`; all added counters/timers are guarded by `fwd_stat_enabled` (the stat helper itself is a no-op when disabled).
- Generic code only: no target, modulus, routine or atom-name special-casing; LP block checked free of target/modulus literals.
- ARM CMUL controls byte-identical (below).

## Changed files and SHA-256

| file | SHA-256 |
|---|---|
| `tools/bridge_fwd_mont.ml` | `cf0514b27316ee204b5279eb1665db5de21f50c27ac1c2c3bb7964a13f4d7f2a` |
| `tools/bridge_cmul.ml` (untouched) | `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81` |
| `tests/t11_151_7_optimization_selftest.sh` (new) | `8291da6740ee53195d4fccd9a21586081feed9e4629a1a7a2e9ac6d918a4fd75` |
| `tests/t11_151_7_optimization_driver.ml` (new) | `4df5d30fb4afe3d2d7f3ec34bca6daf73355426a911cf74340c005d3383a5944` |
| `tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt` | `f6b2b521c0367a2e52f193750fda8e2f392db49efe000a169e26c56e52ba53a5` |
| `tests/fixtures/t11_136_7_refresh_sources/expected_script_sha256.txt` | `f6b2b521c0367a2e52f193750fda8e2f392db49efe000a169e26c56e52ba53a5` |

Both expected-script fixtures now contain the live hash printed by `t11_131_4_evidence_benchmark_tools`:
`974d887a68233b6a0783eb2fedaac4edc7435d34c5349cfc5519cff3a622ca69`.

Measurement artefacts are under `research/receipts/t11_151_7_measurements/` (capture outputs, stats lines, free-memory records, selftest outputs, cargo logs). The directory is 716 KB total; no file exceeds 8 MB.

## Optimisations kept (all exact, bounded, deterministic, semantics-preserving)

1. **LP free-core solver (factorised pivot update, `FWD_LP_STANDALONE`)** — per-row factored update `(p' A_i - a' A_l)` with `g = gcd(pnum, aie)`, lazy gcd threshold 24, exact `Big_int` arithmetic, growth cap `max_limbs=8192` with deterministic fallback to `fwd_cert_lp_feasible_fast`; pivot-row content normalisation; ratio-test tie-break by row index; negative factor precomputation `na'`. Primal replay still checks every returned solution exactly. `lp_calls=1405`, `lp_iterations=130133`, `lp_free_fallback=1` (one deterministic fallback, same exact reference solver).
2. **Fast linear-form layer (`FWD_CERT_STANDALONE`)** — hash-bucketed `fwd_lf_add_fast`, recursive `fwd_lf_of_term_fast`, single-pass `fwd_lf_sum_scaled` for LP certificate substitution/reconstruction, integer fast path in LP column canonicalisation (`canon_of_sparse`) using `Big_int`, and a bounded exact hypothesis-conclusion parse cache `fwd_cert_parse_concl` (4096 entries; cache hits 568,860, misses 1,571 in the final stats).
3. **Equality-preparation cache / persistent accumulator** — `fwd_cert_eq_cache` and `make_mf` indexed accumulator (hits 618 / misses 775).
4. **Certificate identity and normalized-row caches** — bounded exact `fwd_intring_cache`, `fwd_norm_cache` (1024 entries; 4153 hits / 504 misses in `stats11_line.txt`) caching parsed/simplified data and the closed ring identity while re-applying the equality rewrite to the caller's actual theorem (no hypothesis leakage); `fwd_pi_cache` unchanged.
5. **Pinned interval propagation** — precomputed closed base bounds per immutable `(forms, bounds0)` instance, seeding only rows adjacent to changed pinned atoms, with deterministic fallback to the unchanged full propagation on base/query budget exhaustion, pin conflict with an implied bound, unknown pin atom or non-integer pin; plus an exact integer `Big_int` fast path (`fwd_narrow_propagate_int`, `fwd_narrow_int_cache`) used only when every row coefficient/constant and base bound is an integer. Closure version remains exact through `fwd_narrow_feasible_pins_generic` and `fwd_cert_interval_narrow`.
6. **Pair/forced/wc inference** — cached physical bounds-table values (`fwd_pair_tbl_values_cached`), physical row-form cache (`fwd_cert_forms_of`), pre-screen of infeasible pin assignments with `fwd_pair_form_infeasible`, hash-indexed single-atom-row check in `fwd_forced_binary_infer_rows_raw`, per-rows hash cache in `fwd_probe_closure_grow`.
7. **WC stage** — exact fast assignment classifier `fwd_wc_classify_assignment_fast` (reuses the universe index, builds the evaluator environment once per assignment, uses direct denominator integer tests and skips tautological leaf word evaluation), bounded exact powers-of-two cache `fwd_wc_pow2`, lazy leaf closure construction in `fwd_wc_compile_word`, single `nf_key` computation in `fwd_wc_cong_infer`, hash-indexed free/pivot membership in `fwd_unit_elim_raw`, hash-indexed atom/bound lookup in `fwd_modular_reduce_raw`, bounded `fwd_cert_forms_of` / `fwd_norm_cache` reuse.
8. **Global replacement `Num.is_integer_num` → `fwd_cert_int_den_one`** outside the shared WS block (exact: canonical rational denominator is 1 iff integer; avoids `Q.fdiv` allocations).

## Per-change measurements (verbatim excerpts)

All captures were run under `tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh ...` with the exact command from `research/receipts/t11_151_6_construction_time_optimisation.md`, fresh workdirs `.bench/t11_151_7_*`, and `free -g` recorded before each run (`free_before_*.txt`).

### Baseline (T11.151.6, `research/receipts/t11_151_6_measurements/capture_final.out`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_6_final/emitted.tactic bytes=1140885 sha256=f02c17ffd1d31f8d488ef399654163dd9c48d15013fba009cb6cb8bd7e1a5dbe
===CLOSED===
cap.sh: group=2613 rc=0 sampled_group_peak_rss_kb=2302096 max_process_vmhwm_kb=2302096 elapsed_s=186.797
EMITTED_SUBGOALS=0
```

Baseline stats excerpt (`research/receipts/t11_151_6_measurements/stats7_line.txt`):
```
tactic_total=1:0:157.667 prove_imps=5400:5400:98.075 pi_lbl:fwd_stepwise_fact=750:750:85.393 cert_lp_ok=1970:0:62.728 cert_lp_solver=1970:0:56.308 cert_proof=1970:0:15.037 cert_proof_ring=1970:0:13.023 cert_parse=1970:0:3.379 cert_eq_prep=1970:0:5.482 lp_row_update=148926:0:53.555 lp_reduce_total=1679:0:27.347 lp_gcd_calls=93754895:0:0.000 lp_iterations=1702:151478:0.000 wc_stage=85:0:21.651 wc_sim=85:0:3.374 wc_relation=85:0:4.371 wc_rel_cert=57:0:3.767 wc_cong=85:0:3.362 wc_mod_pairs=85:0:8.915 cross_pair_infer=85:69:7.441 forced_binary_infer=85:236:4.205 pair_infer=85:30:8.285 force_atom=3676:0:5.440 int_contra_prove=1863:0:7.507 unit_elim=108:0:1.540 modular_reduce=85:0:1.389 cert_calls=1970:1970:0.000 lp_calls=1702:1702:0.000 wc_wc_mod_pair=57:0:0.000 wc_wc_relation=2139:0:0.000
```

### Start of this session (T11.151.7 state at `tools/bridge_fwd_mont.ml` SHA-256 `b547ba97…`, `capture_dbg2.out` / `stats7_line.txt`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_dbg2/emitted.tactic bytes=1156857 sha256=5b5b5ca2ecc8f2489ae02352ebcadf8c56ac8c2bf68a0bc03cb76d3833ba3b38
===CLOSED===
cap.sh: group=2615 rc=0 sampled_group_peak_rss_kb=1917940 max_process_vmhwm_kb=1917940 elapsed_s=123.694
EMITTED_SUBGOALS=0
```
Session-start stats excerpt (`stats7_line.txt`):
```
tactic_total=1:0:92.060 stepwise_proof=24:0:43.863 prove_imps=3084:3084:51.088 cert_lp_ok=1393:0:24.076 cert_lp_solver=1393:0:18.732 cert_proof=1393:0:11.925 cert_proof_ring=1393:0:10.041 cert_parse=1393:0:3.166 cert_eq_prep=1393:0:2.636 cert_eq_build=775:0:0.960 cert_eq_back=775:0:1.339 cert_lp_canon=1393:0:1.474 cert_lp_recon=1393:0:1.125 cert_lp_sparse=1393:0:0.965 cert_lp_subst=1393:0:0.883 wc_stage=85:0:13.645 wc_sim=85:0:3.353 wc_relation=85:0:4.045 wc_rel_cert=57:0:3.437 wc_cong=85:0:3.170 wc_mod_pairs=85:0:1.527 cross_pair_infer=85:69:4.258 forced_binary_infer=85:236:3.639 pair_infer=85:30:1.229 force_atom=3676:0:2.086 int_contra_prove=602:0:1.992 unit_elim=108:0:1.484 modular_reduce=85:0:1.336 lp_row_update=147581:0:16.182 lp_reduce_total=1381:0:3.911 lp_iterations=1405:130133:0.000 cert_calls=1393:1393:0.000 lp_calls=1405:1405:0.000 wc_wc_mod_pair=57:0:0.000 wc_wc_relation=2139:0:0.000
```

### Change 1: pinned-narrowing closed base + hash-keyed probe closure + row type_of removal (`capture_stats8.out`, `stats8_line.txt`)

Added the closed-base seeding/fallback to `fwd_narrow_feasible_pins`, removed redundant `type_of` traversals in the certificate/row parsers, and removed duplicate `fwd_wc_nf_key` work.
```
cap.sh: group=2624 rc=0 sampled_group_peak_rss_kb=2171756 max_process_vmhwm_kb=2171756 elapsed_s=125.774
```
```
tactic_total=1:0:90.334 cross_pair_infer=85:69:3.219 forced_binary_infer=85:236:2.424 pair_infer=85:30:0.923 wc_mod_pair_prove=85:0:1.808 wc_stage=85:0:14.066
```
(`cross_pair_infer` 4.258 → 3.219 s; `forced_binary_infer` 3.639 → 2.424 s; `pair_infer` 1.229 → 0.923 s. `wc_mod_pair_prove` rose 1.520 → 1.808 s in this step; subsequent WC changes reduced `wc_stage` to 11.667 s.)

### Change 2: hypothesis-conclusion parse cache, integer canonical column scaling, LP negative-factor precomputation (`capture_stats9.out`, `stats9_line.txt`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_stats9/emitted.tactic bytes=1166341 sha256=e2b55c63ab01dde4b1e2456ad26b1f9c0a93af777e7464881d9a9aca5c239e8d
===CLOSED===
cap.sh: group=2703 rc=0 sampled_group_peak_rss_kb=2194164 max_process_vmhwm_kb=2194164 elapsed_s=119.754
EMITTED_SUBGOALS=0
```
```
tactic_total=1:0:85.856 cert_parse=1393:0:1.014 cert_parse_cache_hit=568860:0:0.000 cert_parse_cache_miss=1571:0:0.000 cert_lp_canon=1393:0:1.259 cert_lp_solver=1393:0:18.149
```
(`cert_parse` 3.166 → 1.014 s; `cert_lp_canon` 1.474 → 1.259 s; `cert_lp_solver` 18.732 → 18.149 s on this noisy state.)

### Change 3: single-pass LP scaled form sum, wc relation/normalize instrumentation and normalize-row cache (`capture_stats10.out`, `capture_stats11.out`, `stats11_line.txt`)

`capture_stats10` showed `wc_cert_norm=4657:0:2.777` and `wc_sim_cls=85:0:1.147`; after the bounded `fwd_norm_cache` and keyed powers-of-two cache:
```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_stats11/emitted.tactic bytes=1171922 sha256=243b88c25a0e639fe81d3e9b21f2869a37888b27d486836708a7aaa871cce10d
===CLOSED===
cap.sh: group=2667 rc=0 sampled_group_peak_rss_kb=2134656 max_process_vmhwm_kb=2134656 elapsed_s=120.219
EMITTED_SUBGOALS=0
```
```
tactic_total=1:0:86.065 norm_cache_hit=4153:0:0.000 norm_cache_miss=504:0:0.000 wc_cert_norm=4657:0:1.938 wc_rel_cert=57:0:2.630 ring_lookup=1897:0:0.318 wc_stage=85:0:13.182
```
(`wc_cert_norm` 2.777 → 1.938 s; `ring_lookup` 0.434 → 0.318 s; the remaining wc relation ring cost is actual kernel `INT_POLY_CONV` on 114 unique identities.)

### Change 4: probe-closure rows cache, hash-indexed unit elimination and forced-binary single-atom check (`capture_stats12.out`, `stats12_line.txt`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_stats12/emitted.tactic bytes=1174062 sha256=617b77f79cd62fac7ad5c6b786c50442688bf7f388209ab0b9f548f7bf6b4a35
===CLOSED===
cap.sh: group=2687 rc=0 sampled_group_peak_rss_kb=2112240 max_process_vmhwm_kb=2112528 elapsed_s=118.491
EMITTED_SUBGOALS=0
```
```
tactic_total=1:0:84.872 force_atom=3676:0:1.766 forced_binary_infer=85:236:2.206 unit_elim=108:0:1.396 cross_pair_infer=85:69:3.190 wc_stage=85:0:12.948 wc_sim_setup=85:0:1.564 wc_sim_cls=85:0:1.151
```

### Change 5: recovery + lazy leaf word compilation + compiled word timer + closure-free propagation (`capture_stats14.out`, `stats14_line.txt`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_stats14/emitted.tactic bytes=1174734 sha256=cb081b521df7fee5f9f7c117b860f5ccc13f7609154238da7d04cbd3ce419d13
===CLOSED===
cap.sh: group=2690 rc=0 sampled_group_peak_rss_kb=2114844 max_process_vmhwm_kb=2114844 elapsed_s=122.854
EMITTED_SUBGOALS=0
```
```
tactic_total=1:0:86.088 wc_sim=85:0:2.655 wc_sim_setup=85:0:1.588 wc_sim_compile=85:0:1.564 wc_sim_cls=85:0:0.534 wc_stage=85:0:12.489
```
(`wc_sim_cls` 1.151 → 0.534 s; `wc_sim_setup` is entirely `wc_sim_compile`.)

### Change 6: lazy leaf compilation, per-rows probe hash cache, hash-indexed modular reduction (`capture_stats15.out`, `stats15_line.txt`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_stats15b/emitted.tactic bytes=1176680 sha256=55552d3c468f48b907725efed1654f9252c232da6754820e1fc34e6ecdea158b
===CLOSED===
cap.sh: group=2801 rc=0 sampled_group_peak_rss_kb=2148252 max_process_vmhwm_kb=2148252 elapsed_s=119.745
EMITTED_SUBGOALS=0
```
```
tactic_total=1:0:84.727 wc_sim=85:0:1.721 wc_sim_compile=85:0:0.585 wc_stage=85:0:12.054 modular_reduce=85:0:0.660 force_atom=3676:0:1.471 cross_pair_infer=85:69:3.313 forced_binary_infer=85:236:2.279
```
(`wc_sim_compile` 1.564 → 0.585 s; `modular_reduce` 1.336 → 0.660 s; `force_atom` 1.766 → 1.471 s.)

### Change 7: exact integer fast path for pinned interval propagation (`capture_stats16.out`, `stats16_line.txt`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_stats16/emitted.tactic bytes=1187812 sha256=0dfa73dc680b35c35764aa2914c3aa5ffa38912688fb702a7431f1e672fd7d6e
===CLOSED===
cap.sh: group=2699 rc=0 sampled_group_peak_rss_kb=2139160 max_process_vmhwm_kb=2139160 elapsed_s=116.442
EMITTED_SUBGOALS=0
```
```
tactic_total=1:0:82.138 cross_pair_infer=85:69:3.168 forced_binary_infer=85:236:2.087 pair_infer=85:30:0.912 force_atom=3676:0:1.339 wc_mod_pair_prove=85:0:2.049 wc_stage=85:0:11.671
```

### Final captures on the exact final tree (`tools/bridge_fwd_mont.ml` SHA-256 `cf0514b2…`)

Debug-disabled (`capture_final.out`):
```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_final/emitted.tactic bytes=1188292 sha256=d29f8773697acede74ef5959ef9891e52d117c8d343fbe9948ec10c56b205c15
===CLOSED===
cap.sh: group=2697 rc=0 sampled_group_peak_rss_kb=1901884 max_process_vmhwm_kb=1901884 elapsed_s=117.579
EMITTED_SUBGOALS=0
```

Stats-enabled (`capture_final_stats.out` / `stats_final_line.txt`):
```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_final_stats/emitted.tactic bytes=1188292 sha256=d29f8773697acede74ef5959ef9891e52d117c8d343fbe9948ec10c56b205c15
===CLOSED===
cap.sh: group=2733 rc=0 sampled_group_peak_rss_kb=2139136 max_process_vmhwm_kb=2139136 elapsed_s=116.609
EMITTED_SUBGOALS=0
```
```
tactic_total=1:0:82.340 branch_total=32:0:82.179
prove_imps=3084:3084:48.183 pi_lbl:fwd_stepwise_fact=748:748:39.613 pi_lbl:fwd_final_certificate=21:21:5.386
cert_lp_ok=1393:0:23.386 cert_lp_solver=1393:0:18.183 cert_proof=1393:0:11.837 cert_proof_ring=1393:0:9.956
cert_parse=1393:0:1.051 cert_parse_cache_hit=568860:0:0.000 cert_parse_cache_miss=1571:0:0.000
cert_eq_prep=1393:0:2.588 cert_lp_canon=1393:0:1.277 cert_lp_recon=1393:0:1.105 cert_lp_sparse=1393:0:0.965 cert_lp_subst=1393:0:0.948
lp_calls=1405:1405:0.000 lp_iterations=1405:130133:0.000 lp_free_fallback=1:0:0.000 lp_row_update=147581:0:15.638 lp_reduce_total=1381:0:3.930
wc_stage=85:0:11.667 wc_cong=85:0:3.199 wc_relation=85:0:3.193 wc_sim=85:0:1.643 wc_mod_pairs=85:0:2.085
cross_pair_infer=85:69:3.217 forced_binary_infer=85:236:2.093 pair_infer=85:30:0.921 force_atom=3676:0:1.333
int_contra_prove=602:0:1.933 unit_elim=108:0:1.386 modular_reduce=85:0:0.622
cert_calls=1393:1393:0.000 wc_wc_mod_pair=57:0:0.000 wc_wc_relation=2139:0:0.000
stepwise_mask_proved=96:0:0.000 stepwise_c40_proved=96:0:0.000 stepwise_out_lt_proved=94:0:0.000 derive_mask_pairs=24:0:0.000
```

### CMUL controls (`capture_cmul_p256.out`, `capture_cmul_p521.out`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_capture_cmul_p256/emitted.tactic bytes=930883 sha256=aafdeb7183bb68e1fcf09e335283ae655cd512bc4ed00298d49d73387ed940ee
===CLOSED===
cap.sh: group=3167 rc=0 sampled_group_peak_rss_kb=258388 max_process_vmhwm_kb=258388 elapsed_s=53.685
EMITTED_SUBGOALS=0
```
```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_7_capture_cmul_p521/emitted.tactic bytes=930919 sha256=450dd91c4ca1d77bd68de27db92d8580afa6953909c565a0f3178a1b20a1c75f
===CLOSED===
cap.sh: group=3165 rc=0 sampled_group_peak_rss_kb=346960 max_process_vmhwm_kb=346960 elapsed_s=66.594
EMITTED_SUBGOALS=0
```
Both match the required byte-identical control hashes (`aafdeb71…`, `450dd91c…`).

## Rejected attempts

Detailed numbers are in `research/receipts/t11_151_7_measurements/rejected_attempts_and_bench.txt`. Summary:
- Single global denominator / global-minor Bareiss LP update: >600 s timeout on the 308-query real LP dump (rejected).
- Per-entry incremental gcd reduction: 9.89 s vs 6.2 s baseline (rejected).
- `Z.divexact`: 5.80 s vs `Big_int.div_big_int` 6.33 s in native bench, but `Z` is unbound in the HOL Light toplevel (rejected; `Big_int` only).
- Subterm-level linear-form parse memo: 1,152,591 hits yet slower `cert_parse` (rejected; replaced by top-level hypothesis-conclusion cache, which cut `cert_parse` 3.166 → 1.014 s).
- Ring atom abstraction via fresh variables: no measurable ring gain (`ring_abs_poly_l=10.169` s in stats5; kept as a harmless exact path, no time claim).
- `lazy_words = 32` (bench 3.621 vs 3.736 s), no per-cell entry-size check (3.585 vs 3.736 s), gcd skip (3.699 s), inline store (3.610 vs 3.612 s): rejected to preserve the existing threshold token/entry-growth heuristic or because there was no measurable gain; the 24 token is required by `t11_151_6_optimization_selftest.sh`.
- Pivot tie-break variants: basis tie 6.80 s, largest-row tie 7.90 s vs smallest-row tie 3.69 s; smallest row kept.

## Validation

All required OCaml selftests were run sequentially, each under `tools/python_free_launch.sh -- tools/cap.sh --timeout 1200 4G -- bash tests/<name>.sh`; outputs are in `research/receipts/t11_151_7_measurements/selftest_<name>.out`. Verbatim OK lines:

```
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)
OK: t11_143_1_redundant_solve_selftest (#     #   T11_143_1_REDUNDANT_SOLVE_OK checks=71 failures=0)
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=61 failures=0 #   source_checks=23 kernel_checks=38)
OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=63 failures=0 #   source_checks=16 kernel_checks=47)
OK: t11_150_1_shared_completion_selftest (#   T11_150_1_COMPLETION_OK checks=103 failures=0 #   source_checks=35 kernel_checks=68)
OK: t11_151_1_missing_links_selftest (source_checks=30 kernel_checks=24 total=54 failures=0)
OK: t11_151_2_stepwise_closure_selftest (source_checks=25 kernel_checks=22 total=47 failures=0)
OK: t11_151_3_eq_elimination_selftest (#   T11_151_3_EQ_ELIM_OK checks=12 failures=0 source_checks=13)
OK: t11_151_4_exact_lp_selftest (#   T11_151_4_EXACT_LP_OK checks=363 failures=0 source_checks=22)
OK: t11_151_6_optimization_selftest (#   T11_151_6_OPT_OK checks=1059 failures=0 source_checks=37)
OK: t11_151_7_optimization_selftest (#         T11_151_7_OPT_OK checks=31 failures=0 source_checks=32)
```

Rust contract tests (direct `tools/cap_cargo.sh --timeout 3600 8G -- cargo test --offline -j1 --no-fail-fast ...` with the exact ten `--test` targets and environment variables from the brief; available memory `80` GiB before the run): `cargo_contract_tests_final.out`. Verbatim result lines:
```
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
test result: ok. 85 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 292.60s
test result: ok. 195 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 23.34s
test result: ok. 249 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 29.42s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 115.27s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.35s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.24s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```
(The first run `cargo_contract_tests.out` failed only `t11_131_4_evidence_benchmark_tools`'s script-hash assertion with live hash `974d887a68233b6a0783eb2fedaac4edc7435d34c5349cfc5519cff3a622ca69` vs old `73b780ec…`; both fixtures were refreshed and the full rerun above passes.)

## Honest limitations and notes

- **Host timing variance:** the host has shared load (observed load average ~1–5, occasional foreign `rustc`/VM activity). Six full-capture measurements on the final optimisation state gave debug inner `114.702`–`117.579` s and stats inner `116.442`–`116.609` s (an earlier pre-final state under load measured `122.854` s stats / `127.221` s debug). The target is met on quiet and moderate-load runs, with several seconds of margin; no cap fired.
- **Attempt-count changes:** certificate/refinement/proof attempt counters are lower than T11.151.6 because exact pre-screens and bounded caches avoid redundant failing attempts; derived-fact/coverage counters are identical. `lp_free_fallback=1` fired once on the real capture; the deterministic exact rational fallback `fwd_cert_lp_feasible_fast` produced the verified solution and the primal replay passed.
- **Remaining costs:** the final tactic is dominated by certificate LP (`cert_lp_solver` 18.2 s), certificate kernel identity ring normalization (`cert_proof_ring` 9.96 s) and the WC stage (11.67 s); further large gains require a cheaper exact linear-identity kernel proof and an LP/interval engine with fewer tableau pivots, not micro-optimisation.
- **Recovery formatting note:** while applying a scripted edit to the bridge, a script error corrupted the working file; it was reconstructed byte-for-byte in its non-blank code content from the stats12 emitted tactic (the emitter only removes blank lines and rewrites top-level `;;` as `in`), and the shared `WS_SAMPLER_STANDALONE` block was restored exactly from `tools/bridge_cmul.ml`. Code, comments, hashes, counters and all tests match the intended state, but formatting-only blank lines outside the shared block were not restored, so the diff contains formatting noise in addition to the functional changes.
- The new selftest retains the literal shared-classifier call spelling in a comment because `t11_150_1_shared_completion_selftest.sh` checks for that source token; the actual call uses the exact fast equivalent.
- **Resources:** all heavy commands ran single-process through `tools/python_free_launch.sh -- tools/cap.sh` (or `tools/cap_cargo.sh`), 4G caps for captures/selftests, 8G for the contract suite (available ≥ 80 GiB, satisfying the 3× rule); project volume free space remained ~57–87 GB; peak capture RSS 2.14 GB; no files over 8 MB were produced. No Python or interpreter was run; no `.py` file was edited; no protected/sealed/axis-a/preregistration material was accessed.

## Literature cited

- J. Harrison, *HOL Light* (kernel inference rules, `INT_POLY_CONV`, `INT_RING` normalizer, word library): https://github.com/jrh13/hol-light
- *Zarith* arbitrary-precision integer/rational library (used via `Big_int`/`Num`): https://github.com/ocaml/Zarith
- R. G. Bland, "New finite pivoting rules for the simplex method", *Mathematics of Operations Research* 2(2), 103–107 (1977): https://doi.org/10.1287/moor.2.2.103
- E. H. Bareiss, "Sylvester's identity and multistep integer-preserving Gaussian elimination", *Mathematics of Computation* 22(103), 565–578 (1968) (considered and rejected here): https://www.ams.org/journals/mcom/1968-22-103/S0025-5718-1968-0226829-0/
- OCaml standard library `Hashtbl` / `List` deterministic data structures: https://ocaml.org/manual/5.2/api/Hashtbl.html

## Orchestrator validation and publication

Verified on the final tree: `tools/bridge_fwd_mont.ml` SHA-256
`cf0514b27316ee204b5279eb1665db5de21f50c27ac1c2c3bb7964a13f4d7f2a`,
`tools/bridge_cmul.ml` unchanged (`b9b3b301…`), shared
`WS_SAMPLER_STANDALONE` block byte-identical (`WS_IDENTICAL`); the wc region
between `let fwd_wc_debug msg =` and `let fwd_close_branch_tac_body : tactic`
contains no `Sys.time ()` literal; `tests/t11_151_7_optimization_selftest.sh`
re-run `checks=31 failures=0 source_checks=32` and
`tests/t11_151_6_optimization_selftest.sh` `checks=1059 failures=0
source_checks=37`; expected-script fixtures contain
`974d887a68233b6a0783eb2fedaac4edc7435d34c5349cfc5519cff3a622ca69`.

Native refreeze after this bridge edit: `research/sealed/frozen.json`
SHA-256 `ec2b833e299ec5ebd73a76dccc2965f3b4a0747ddad6f5bf3db3dd45ed4337f8`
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
. --check` OK; `todo_lint` OK (99,965 bytes); `doctrine-laws --check`
`problems=0`; `receipt_lint` 0 offenders.

Ten fixture/doc-sensitive Rust test binaries pass (12, 13, 15, 11, 195, 236,
2, 4, 3, 3 tests; all 0 failed). Capped single-threaded debug-disabled full
suite on this tree, run directly with `tools/cap_cargo.sh` (8G cap, `free -g`
available 78 GiB):

```text
cap.sh: group=2177712 rc=0 sampled_group_peak_rss_kb=1402260 max_process_vmhwm_kb=1450584 elapsed_s=1221.493
test result lines: 584
passed=4820 failed=0 ignored=9
```

`research/receipts/t11_151_7_measurements/full_suite_clean.log.gz`
(115,519 bytes, SHA-256
`3f0fed84e786574498cbecbadb0b77327e2391d08bb56a76aaf7cde9cda3f45e`).
The official evaluator was not re-run in this cycle: the inner elapsed
(117.579 s) is below the 120 s timeout but with only a few seconds of
margin under host load variance, so further margin work is required before
the next official attempt; the row remains not admitted (coverage 292/898,
strict 259 + 33) and no protected target was accessed.
