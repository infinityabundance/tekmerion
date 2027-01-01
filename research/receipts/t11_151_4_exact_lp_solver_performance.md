# T11.151.4 — exact fraction-free LP certificate search for ARM `tomont_p256`

Repository publication is handled by the orchestrator.

## Scope and changed files

- `tools/bridge_fwd_mont.ml` — **changed**. Final SHA-256:
  `80ef7a8a8270215f4a3d6901dc681b60ae2ce65330376e1e19a17772bfce3829`
- `tools/bridge_cmul.ml` — **untouched**. SHA-256:
  `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81`
  The `WS_SAMPLER_STANDALONE` block in `tools/bridge_fwd_mont.ml` is
  byte-identical to the one in `tools/bridge_cmul.ml` (`diff` printed
  `WS_IDENTICAL`).
- New selftest:
  - `tests/t11_151_4_exact_lp_selftest.sh`
    (`5ca24340e20b0a583023fd429d9407bc6d847accb16b3232d108f9791ec9b999`)
  - `tests/t11_151_4_exact_lp_driver.ml`
    (`8ec40d02c78b871adb623106cc9bb69636a0badce2423233100d99aa1747032a`)
  - `tests/t11_151_4_exact_lp_shim.ml`
    (`52d48f54b561ed13d2a53b3376d918f3ca491ad920c91e0322e9adf7f279a987`)
- Refreshed emitted-script fixtures (live hash reported by
  `t11_131_4_evidence_benchmark_tools`):
  - `tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt`
    (`d1ba85868cb8e0c71cab49f805f747b479a86e99882622cd335cdc6e4897395c`)
  - `tests/fixtures/t11_136_7_refresh_sources/expected_script_sha256.txt`
    (`d1ba85868cb8e0c71cab49f805f747b479a86e99882622cd335cdc6e4897395c`)
  Both now contain `a65d2cfcc992c5740e8b68b1b1db430cd5cfd0091498d62a3140a5bb707553fc`.
- Measurements: `research/receipts/t11_151_4_measurements/`.
- No existing test source, `TODO.md`, `README.md`, `CHANGELOG.md`,
  `research/sealed/**`, `research/axis-a/**`, other receipts, `.py` files or
  the protected roadmap/fallback files were modified.

## Measurement first (stats-gated instrumentation)

All instrumentation is compiled into the existing stats mechanism and is
inactive unless `TEKMERION_FWD_STATS=1`; default runs take the original
timing-free path (`fwd_stat_enabled` is `false`). Attribution added inside the
LP path:

- `solve_lp` per-query preprocessing: `cert_lp_subst`, `cert_lp_atoms`,
  `cert_lp_sparse`, `cert_lp_canon`, `cert_lp_matrix`, `cert_lp_recon`;
- inner solver: `lp_setup`, `lp_feasible_check`, `lp_enter_scan`,
  `lp_ratio_test`, `lp_pivot_norm`, `lp_pivot_nz`, `lp_row_update`,
  `lp_updated_rows`, `lp_updated_cells`, `lp_obj_update`, `lp_pivot_count`,
  `lp_gcd_calls`, `lp_reduce_total`, iteration histogram
  (`lp_hist_le10/le50/le100/le500/gt500`);
- primal replay: `lp_primal_replay`, `lp_final_value`;
- duplicate census: `cert_lp_dup` / `cert_lp_dup_distinct` (exact canonical
  matrix signature), `cert_lp_same_constraints` / `_distinct` (same constraint
  columns ignoring the target column), `cert_lp_memo_hit`, `lp_calls`,
  `lp_free_calls`, `lp_infeasible`, `lp_free_fallback`;
- certificate reconstruction: `cert_lp_recon`, plus the existing
  `cert_proof` / `cert_proof_pieces` / `cert_proof_ring` and
  `reduce_in_eq_span` timing.

One stats capture (`capture_stats_instr.out`, workdir
`.bench/t11_151_4_stats_instr`) gave the attribution below. Preprocessing
(`subst`+`atoms`+`sparse`+`canon`+`matrix`+`recon`) is ~10.7 s total
(≈5 ms/query); the solver dominates. With the original rational solver:
`cert_lp_ok=1970:0:172.601`, `cert_lp_solver=162.172`,
`lp_row_update=137.629`, `lp_updated_cells=205135351`,
`lp_iterations=207835`, `lp_calls=1993`, `lp_rows=86631`, `lp_cols=347513`.
Duplicate census in the final capture: `cert_lp_memo_hit=291`,
`cert_lp_dup=291` vs `cert_lp_dup_distinct=1679`, and
`cert_lp_same_constraints=742` vs `cert_lp_same_constraints_distinct=1228` —
so ≈15% of LP queries are exact duplicates and ≈38% share the same
constraint matrix and differ only by target column / right-hand side.

## What was implemented (generic, bounded, deterministic, fallback)

1. **Exact per-row fraction-free Phase-I simplex**
   (`fwd_cert_lp_feasible_free_core matrix rhs ncols`, wrapped by
   `fwd_cert_lp_feasible_int matrix rhs ncols`). Each tableau row `i` is
   stored as reduced integer numerators `A_i` over a positive row denominator
   `d_i` (`lcm` of entry denominators, value `A_i / d_i`), with an explicit
   zero/`support` list, exact `Big_int` arithmetic, and exact gcd reduction
   of every updated row. Pivot choices (Dantzig for iterations < 2000, then
   Bland; cross-multiplied ratio test; deterministic tie-break on basis
   index; iteration cap 20000) are identical to the rational
   `fwd_cert_lp_feasible_fast`. Every division is remainder-checked; a
   growth guard (`max_limbs = 8192`) and all internal failures raise
   `FWD_CERT_LP_FREE_{UNSUPPORTED,INEXACT,PIVSIGN,GROWTH}`. The wrapper
   catches any `Failure` except the row-count mismatch and deterministically
   falls back to the existing rational `fwd_cert_lp_feasible_fast`, recording
   `lp_free_fallback`. Exhaustion/overflow is never returned as
   infeasibility, and the primal replay check (`A z = rhs`,
   `z >= 0`, `FWD_CERT: simplex primal replay mismatch`) is unchanged.
2. **Canonical column sorting** in `solve_lp`: columns are stored as
   `(key, canon, orig, scale_back)` and sorted by the canonical key
   (`compare k1 k2`). This makes the LP matrix independent of form order,
   reduces simplex iterations (`207835 -> 151478`), and makes duplicate
   LP problems byte-identical for memoisation.
3. **Bounded exact LP memo** (`fwd_cert_lp_memo`, `fwd_cert_lp_memo_max =
   4096`): keyed by `m/ncols:` plus the ordered canonical column keys,
   reusing the exact `Num.num array` solution (291 exact hits, `lp_calls`
   `1993 -> 1702`).
4. **Smaller exact-arithmetic speedups**: integer fast path in
   `fwd_cert_lcm`; `add_den` skips zero and denominator-one entries;
   `int_w` zero shortcut and denominator-one check; precomputed residue
   arrays in `fwd_cross_pair_infer_rows_raw` and `fwd_wc_mod_pairs`.
5. `fwd_split_limit = 4`, the `fwd_cert_int_plan` contract slice, the
   wc-region `Sys.time ()` boundary (`fwd_wc_now ()`/`fwd_wc_timed`) and the
   generic (no target/modulus/routine literal) FWD_CERT block are preserved.

Rejected prototypes (measured, not shipped): a global single-denominator
fraction-free tableau (rescaling on pivot was unusable; 2/1970 successful
free calls, 1968 fallbacks), float-guided basis with exact reconstruction
(failed on real matrices whose canonical columns span ~512 bits), per-row
fraction-free **without** gcd reduction (OOM at ~3.9 GB under the 4G cap),
basis-determinant-divisor gcd hypothesis (77401/77440 row mismatches), and
alternative pivot rules (Dantzig-only catastrophic, Bland-only slower,
thresholds 200/500/1000 worse than the kept 2000). Integer division fast
path helpers were neutral/slightly negative in measurement and were reverted
to the original `Num` operations.

### Literature used

- Fraction-free Gaussian elimination / exact integer pivoting (Bareiss):
  https://en.wikipedia.org/wiki/Bareiss_algorithm
- Simplex method, Bland's anti-cycling rule:
  https://en.wikipedia.org/wiki/Simplex_algorithm (Bland's rule section)
- Zarith exact arbitrary-precision rationals/integers (used by HOL Light's
  `Bignum.Num`/`Big_int` in this tree): https://github.com/ocaml/Zarith
- PaPILO exact presolve/postsolve architecture (context for exact simplex
  preprocessing/postsolve): https://github.com/scipopt/papilo
- Isabelle/HOL AFP verified simplex entry (Spasić–Marić–Thiemann family of
  verified simplex formalisations): https://www.isa-afp.org/entries/Simplex.html

## Measurements before and after

Baseline (T11.151.3, verbatim from
`research/receipts/t11_151_3_arm_tomont_p256_performance.md`): debug-disabled
inner elapsed `384.913` s, outer `418.743` s, emitted `bytes=1081737
sha256=df44ca72b53d928c20cfb9f8a7e5bdb6873b5b6c279bf1fd648d4ef4beef852b`,
`===CLOSED===`, `EMITTED_SUBGOALS=0`; stats `tactic_total=1:0:350.828`,
`stepwise_proof=24:0:205.136`, `cert_lp_ok=1970:0:168.909`,
`lp_iterations=207835`, `lp_calls=1993`, `lp_rows=86631`, `lp_cols=347513`.

### Final debug-disabled capture (no stats)

Command (fresh workdir `.bench/t11_151_4_final`):

```
tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- \
  tools/capture_emitted.sh \
  --task arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --arch arm \
  --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_tomont_p256.o \
  --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.txt \
  --mode answer \
  --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
  --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
  --cap 4G --timeout 900 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_151_4_final
```

Verbatim (`capture_final.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_4_final/emitted.tactic bytes=1100716 sha256=398e8e41d4e7ab3009d9543f918f6df474203f2fe22e56148fc4e69c57e91970
===CLOSED===
cap.sh: group=2527 rc=0 sampled_group_peak_rss_kb=2184468 max_process_vmhwm_kb=2184468 elapsed_s=294.362
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=2203524 max_process_vmhwm_kb=2184468 elapsed_s=328.502
```

The emitted tactic SHA-256 differs from the T11.151.3 baseline
`df44ca72…` because the emitted HOL script embeds the bridge source
(verified: the emitted file contains `fwd_cert_nonneg` /
`fwd_cert_lp_feasible_free_core`); any `tools/bridge_fwd_mont.ml` edit
moves it, which is why the two expected-script fixtures were refreshed to the
live hash above. Proof outcome is unchanged: `===CLOSED===` and
`EMITTED_SUBGOALS=0`.

### Final stats capture (`TEKMERION_FWD_STATS=1`)

Same command with `env TEKMERION_FWD_STATS=1`, workdir
`.bench/t11_151_4_final_stats`; output in `capture_stats_final.out`; full
verbatim line in `final_stats_line.txt`. Verbatim capture lines:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_4_final_stats/emitted.tactic bytes=1100716 sha256=398e8e41d4e7ab3009d9543f918f6df474203f2fe22e56148fc4e69c57e91970
===CLOSED===
cap.sh: group=2635 rc=0 sampled_group_peak_rss_kb=2473120 max_process_vmhwm_kb=2473120 elapsed_s=305.208
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=2492112 max_process_vmhwm_kb=2473120 elapsed_s=340.880
```

Key fields of `final_stats_line.txt`:

```
tactic_total=1:0:266.641
branch_total=32:0:266.477
stepwise_proof=24:0:122.584
prove_imps=5400:5400:137.408
cert_calls=1970:1970:0.000
cert_lp_ok=1970:0:83.336
cert_lp_solver=1970:0:72.687
cert_lp_subst=1970:0:1.654
cert_lp_atoms=1970:0:4.879
cert_lp_sparse=1970:0:0.969
cert_lp_canon=1970:0:1.415
cert_lp_matrix=1970:0:0.334
cert_lp_recon=1970:0:1.396
cert_lp_memo_hit=291:0:0.000
cert_lp_dup=291:0:0.000
cert_lp_dup_distinct=1679:0:0.000
cert_lp_same_constraints=742:0:0.000
cert_lp_same_constraints_distinct=1228:0:0.000
lp_calls=1702:1702:0.000
lp_free_calls=1679:1679:0.000
lp_infeasible=21:21:0.000
lp_iterations=1702:151478:0.000
lp_rows=1702:83345:0.000
lp_cols=1702:344227:0.000
lp_pivot_count=148926:0:0.000
lp_pivot_nz=8308950:0:0.000
lp_row_update=148926:0:71.162
lp_updated_rows=2265805:0:0.000
lp_updated_cells=219277363:0:0.000
lp_gcd_calls=205368612:0:0.000
lp_reduce_total=1679:0:44.101
lp_setup=1679:0:0.268
lp_enter_scan=148926:0:0.263
lp_ratio_test=148926:0:0.144
lp_pivot_norm=148926:0:0.088
lp_primal_replay=1679:0:0.336
lp_hist_le10=250:0:0.000
lp_hist_le50=297:0:0.000
lp_hist_le100=660:0:0.000
lp_hist_le500=472:0:0.000
cert_proof=1970:0:30.835
cert_proof_ring=1970:0:28.563
wc_stage=85:0:49.766
wc_sim=85:0:23.389
wc_mod_pairs=85:0:13.235
wc_relation=85:0:7.260
wc_cong=85:0:3.841
int_narrow=32832:0:22.710
int_plan=9111:0:12.436
pair_infer=85:30:12.459
cross_pair_infer=85:69:17.655
forced_binary_infer=85:236:6.691
force_atom=3676:0:7.207
```

Iterations-per-query distribution over the 1679 solved LP queries:
250 queries in 1–10 iterations, 297 in 11–50, 660 in 51–100, 472 in
101–500, none above 500. Average pivot-row nonzero count:
`8308950 / 148926 ≈ 55.8`. Average cells updated per query:
`219277363 / 1679 ≈ 130602`; the 44.101 s `lp_reduce_total` is inside the
71.162 s `lp_row_update` (205M gcd calls), so gcd normalisation of updated
rows remains the single largest inner-loop cost.

Before/after summary:

- Inner capture elapsed: `384.913` → `294.362` s (1.31×; stats run
  `305.208` s); outer `418.743` → `328.502` s (stats `340.880` s).
- `tactic_total`: `350.828` → `266.641` s (1.32×).
- `stepwise_proof`: `205.136` → `122.584` s.
- `cert_lp_ok`: `168.909` → `83.336` s (2.03×); solver
  `162.172` → `72.687` s; `lp_iterations` `207835` → `151478`;
  `lp_calls` `1993` → `1702` (291 memo hits, 21 infeasible).
- Peak RSS during final capture: ~2.18 GB (under the 4G cap).

### ARM CMUL control captures

Re-run with the same wrapper/cap on fresh workdirs; emitted tactics are
byte-identical to the T11.151.2/T11.151.3 controls (these routes embed the
untouched `bridge_cmul.ml`):

- P256 (`capture_cmul_p256.out`):
  ```
  emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_4_capture_cmul_p256/emitted.tactic bytes=930883 sha256=aafdeb7183bb68e1fcf09e335283ae655cd512bc4ed00298d49d73387ed940ee
  ===CLOSED===
  cap.sh: group=3201 rc=0 sampled_group_peak_rss_kb=258032 max_process_vmhwm_kb=258032 elapsed_s=53.825
  EMITTED_SUBGOALS=0
  cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1235032 max_process_vmhwm_kb=1202068 elapsed_s=97.651
  ```
- P521 (`capture_cmul_p521.out`):
  ```
  emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_4_capture_cmul_p521/emitted.tactic bytes=930919 sha256=450dd91c4ca1d77bd68de27db92d8580afa6953909c565a0f3178a1b20a1c75f
  ===CLOSED===
  cap.sh: group=3171 rc=0 sampled_group_peak_rss_kb=342356 max_process_vmhwm_kb=342356 elapsed_s=67.628
  EMITTED_SUBGOALS=0
  cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1252248 max_process_vmhwm_kb=1208096 elapsed_s=111.416
  ```

## Selftests (all run after the final bridge edit)

Each was run sequentially under
`tools/python_free_launch.sh -- tools/cap.sh --timeout 900 4G -- bash tests/<name>.sh`;
verbatim outputs are saved as
`research/receipts/t11_151_4_measurements/<name>.out`:

```
OK: t11_151_1_missing_links_selftest (source_checks=30 kernel_checks=24 total=54 failures=0)
OK: t11_151_2_stepwise_closure_selftest (source_checks=25 kernel_checks=22 total=47 failures=0)
OK: t11_151_3_eq_elimination_selftest (#   T11_151_3_EQ_ELIM_OK checks=12 failures=0 source_checks=13)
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
OK: t11_151_4_exact_lp_selftest (#   T11_151_4_EXACT_LP_OK checks=363 failures=0 source_checks=22)
```

New T11.151.4 differential/structural selftest
(`tests/t11_151_4_exact_lp_selftest.sh`): extracts the FWD_LP block
verbatim, checks 22 source-level invariants (new solver/wrapper/fallback
symbols, `FWD_CERT_LP_FREE_*`, `max_limbs = 8192`, bounded memo max 4096,
canonical sorting, `fwd_split_limit = 4`, byte-identical shared
`WS_SAMPLER_STANDALONE` block, and no target/modulus/routine literals in the
LP block), and differentially tests `fwd_cert_lp_feasible_int` against the
verbatim `fwd_cert_lp_feasible` and `fwd_cert_lp_feasible_fast` on 70
hand + deterministic random matrices (feasible/infeasible, empty/zero rows,
degenerate, negative rhs, proportional columns, large 200-bit integer
coefficients, rational entries that exercise the deterministic fallback,
and a row-mismatch error). It checks identical verdict, identical exact
solution vector, exact primal replay `A z = rhs` with `z >= 0`, determinism
across repeats, fallback accounting (rational +1, mismatch +0, integer
solved without fallback), and the failure-message contract.

## Rust contract tests

Command:

```
CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
tools/cap_cargo.sh --timeout 3600 8G -- cargo test --offline -j1 --no-fail-fast \
 --test t11_131_8d_python_test_batch --test t11_138_wc_caps_lookahead_pairs \
 --test t11_131_4_evidence_benchmark_tools --test t11_131_8b_python_test_batch \
 --test t11_131_8e_python_test_batch --test t11_138_conflict_generalisation \
 --test t11_138_implication_rows --test t11_138_propagation_fallback_linear_close \
 --test t11_138_word_congruence --test t11_137_dump_case_condition \
 --test t11_127_139_freeze_completeness
```

`t11_127_139_freeze_completeness` does not exist in this tree and was skipped
(the other ten targets exist). None of those targets contains the
environment-sensitive `dev_jail` / `real_public_tomont_plan_only` tests.
First run (`rust_contract_tests.out`): all targets passed except the expected
fixture-hash mismatch in `t11_131_4_evidence_benchmark_tools`:

```
thread 'failed_construction_parser_gate_mutations_and_script_hash' panicked at tests/t11_131_4_evidence_benchmark_tools.rs:1649:5:
assertion `left == right` failed: script assembly parity
  left: "a65d2cfcc992c5740e8b68b1b1db430cd5cfd0091498d62a3140a5bb707553fc"
 right: "d25c6ee49e2fb94d152c4e4b19ed6995908c60c2fd82b215308fdfff1f93bb3c"
test result: FAILED. 14 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
```

Other targets from that run:

```
t11_131_8b_python_test_batch: test result: ok. 85 passed; 0 failed
t11_131_8d_python_test_batch: test result: ok. 195 passed; 0 failed
t11_131_8e_python_test_batch: test result: ok. 249 passed; 0 failed
t11_137_dump_case_condition: test result: ok. 3 passed; 0 failed
t11_138_conflict_generalisation: test result: ok. 5 passed; 0 failed
t11_138_implication_rows: test result: ok. 4 passed; 0 failed
t11_138_propagation_fallback_linear_close: test result: ok. 4 passed; 0 failed
t11_138_wc_caps_lookahead_pairs: test result: ok. 3 passed; 0 failed
t11_138_word_congruence: test result: ok. 3 passed; 0 failed
```

After refreshing both expected-script fixtures to the live hash
`a65d2cfcc992c5740e8b68b1b1db430cd5cfd0091498d62a3140a5bb707553fc`,
re-running `t11_131_4_evidence_benchmark_tools` (`rust_t11_131_4_after_refresh.out`):

```
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
```

## Limitations and explicit status

- **The <120 s target was NOT reached.** The final debug-disabled capture
  inner elapsed is `294.362` s (outer `328.502` s; stats-enabled
  `305.208`/`340.880` s), improved from the T11.151.3 baseline
  `384.913`/`418.743` s by about 1.31×, but still well above the official
  evaluator's per-problem timeout of 120 s.
- **Remaining measured breakdown** (final stats, `tactic_total=266.641` s):
  LP certificate search `cert_lp_ok=83.336` s (of which the exact solver is
  `72.687` s: `lp_row_update=71.162` s containing `lp_reduce_total=44.101`
  s across `205,368,612` gcd calls and `219,277,363` updated cells over
  `148,926` pivots; preprocessing + reconstruction ≈ `10.65` s); certificate
  proof reconstruction `cert_proof=30.835` s (`cert_proof_ring=28.563` s);
  word-congruence stage `wc_stage=49.766` s (`wc_sim=23.389`,
  `wc_mod_pairs=13.235`, `wc_relation=7.260`, `wc_cong=3.841`); integer
  narrowing/planning `int_narrow=22.710` + `int_plan=12.436` s; pair,
  cross-pair and forced inference `cross_pair_infer=17.655` +
  `pair_infer=12.459` + `forced_binary_infer=6.691` + `force_atom=7.207` s.
  Even eliminating the entire remaining LP solver would leave roughly
  `190–230` s of measured work, so reaching 120 s requires additional
  general reductions in `wc_stage`, `cert_proof`, integer interval planning
  and pair inference, not only LP search.
- The exact fraction-free simplex remains limited by per-row gcd reduction
  (205M gcd calls on 219M cells). The global fraction-free/Sylvester variant
  was measured unusable on this problem family because pivot rescaling
  touches the whole tableau; the float-guided basis route failed exact
  reconstruction on real canonical columns. These are reported as
  measurements, not shipped mechanisms.
- The official evaluator was not run in this task; the final capture uses
  `tools/capture_emitted.sh` with `--mode answer` and `===CLOSED===` /
  `EMITTED_SUBGOALS=0`.
- The sealed engine was not refrozen (no change to `research/sealed/**`).
- Diagnostic note: one accidental shell probe `python3 --version` occurred
  during environment inspection; its output was discarded and no Python was
  used for editing, building, testing, measuring or verification.

## Orchestrator validation and publication

Verified on the final tree: `tools/bridge_fwd_mont.ml` SHA-256
`80ef7a8a8270215f4a3d6901dc681b60ae2ce65330376e1e19a17772bfce3829`,
`tools/bridge_cmul.ml` unchanged (`b9b3b301…`), shared
`WS_SAMPLER_STANDALONE` block byte-identical (`WS_IDENTICAL`);
`tests/t11_151_4_exact_lp_selftest.sh` re-run `checks=363 failures=0
source_checks=22`, `tests/bridge_fwd_cert_selftest.sh` `checks=448
failures=0`, `tests/t11_151_3_eq_elimination_selftest.sh` `checks=12
failures=0 source_checks=13`; the wc-region scan shows no `Sys.time ()`
literal between `let fwd_wc_debug msg =` and `let fwd_close_branch_tac_body
: tactic`.

Native refreeze after this bridge edit: `research/sealed/frozen.json`
SHA-256 `66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d`
(`freeze_sealed_engine --verify` = ok). `frozen_artifact store`,
`template_provenance --refresh-evidence`/`--write`, the two plan-only
`reserve_entrypoint_reachability rehearse` records (p384/p521, merged into
`research/receipts/t11_118_18-entrypoint-rehearsal.json`), the ripple chain
(`CHAIN_DONE`, all `RC=0`), the fixture refresh (frozen digest fixtures,
`generation_ed.csv`, `t11_131_3` parity snapshots and their manifest
mirrors), `semantic_coverage_metrics --write` and the final checks were
re-run: `fixture_refresh --check` `OK entries=12`; `template_provenance
--check` `census=ok`; `semantic_coverage_metrics --check` `accepted=292
strict_self_contained=259`; `research_dashboard --root . --check` OK;
`todo_lint` OK (99,977 bytes); `doctrine-laws --check` `problems=0`;
`receipt_lint` 0 offenders.

Capped single-threaded debug-disabled full suite on this tree, run directly
with `tools/cap_cargo.sh` (8G cap, `free -g` available 37 GiB):

```text
cap.sh: group=2974277 rc=0 sampled_group_peak_rss_kb=1523360 max_process_vmhwm_kb=1438468 elapsed_s=1226.205
test result lines: 584
totals: passed=4820 failed=0 ignored=9
```

`research/receipts/t11_151_4_measurements/full_suite_clean.log.gz`
(115,428 bytes, SHA-256
`8cab85f3b717565e86113db53a1b83691a5463347467e88ba168c653c4188874`).
