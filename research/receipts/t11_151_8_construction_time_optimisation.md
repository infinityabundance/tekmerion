# T11.151.8 — Construction-time optimisation of the debug-disabled ARM `tomont_p256` capture

Date: 2027-01-02
Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `4d21a539b786d6848d1b7c5977f917b973dce028` (working-tree changes listed below). Repository publication is handled by the orchestrator.

## Result

The debug-disabled ARM `arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` production answer capture now closes with a comfortable margin below the official evaluator's 120 s per-problem timeout:

| measure | T11.151.7 baseline | T11.151.8 final |
|---|---:|---:|
| inner elapsed (`cap.sh elapsed_s`, debug-disabled captures) | `117.579` s (final); `114.639` s re-measured this session | **`90.318` / `90.373` / `91.402` s** (three fresh workdirs) |
| inner elapsed (stats-enabled capture) | `116.609` s | **`91.977` s** |
| tactic total (`FWD_STATS tactic_total`) | `82.340` s | **`58.103` s** |
| emitted tactic | `1188292` B `d29f8773…` | `1217808` B `035ca07d…` |
| peak process RSS | `1901884` KB | `1824556` KB (debug max); `2027712` KB (stats) |
| outcome | `===CLOSED===`, `EMITTED_SUBGOALS=0` | `===CLOSED===`, `EMITTED_SUBGOALS=0` |

The reduction from the T11.151.7 final debug capture is **22.4%** on inner elapsed (`117.579` → `91.402` s) and **29.4%** on `tactic_total` (`82.340` → `58.103` s). The emitted tactic is 29,516 bytes larger only because the proof-producing linear normaliser source is inlined by the emitter; the proof still closes with `EMITTED_SUBGOALS=0`.

All discovery/coverage counters are unchanged in the final stats line (`research/receipts/t11_151_8_measurements/stats_final_line.txt`): `wc_wc_mod_pair=57`, `wc_wc_relation=2139`, `stepwise_mask_proved=96`, `stepwise_c40_proved=96`, `stepwise_out_lt_proved=94`, `derive_mask_pairs=24`, `cert_calls=1393`, `lp_calls=1405`. Certificate/LP attempt counters changed in the expected direction because the LP tie-break finds a different exact feasible vertex: `lp_iterations=97491` (from `130133`), `intring_cache_miss=1239` (from `1227`), `ring_prove=1239`, and the LP fallback is no longer needed.

## Constraints verified

- `tools/bridge_cmul.ml` SHA-256 untouched: `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81`.
- Shared `WS_SAMPLER_STANDALONE` block is byte-identical between `tools/bridge_fwd_mont.ml` and `tools/bridge_cmul.ml` (`cmp` verified by `tests/t11_151_8_optimization_selftest.sh` and `tests/t11_151_7_optimization_selftest.sh`).
- `fwd_split_limit = 4` preserved (`tools/bridge_fwd_mont.ml:7120` at the final source).
- WC region between `let fwd_wc_debug msg =` and `let fwd_close_branch_tac_body : tactic` contains no `Sys.time ()` literal and no target/modulus/routine literal (checked by `tests/t11_151_8_optimization_selftest.sh`).
- No `INT_ARITH_TAC` in lowercase top-level bindings after `END FWD_CERT_STANDALONE` (checked by the selftest).
- The certificate block contains exactly the two contract-required `INT_ARITH_TAC` tokens in code (`t11_131_8d_python_test_batch::bridge_fwd_cert::general_int_arith_only_behind_guard` passes); the new linear normaliser lemmas are proved with `CONV_TAC INT_RING` and are closed kernel theorems.
- `let fwd_cert_int_plan` remains a single function whose body up to `let fwd_cert_interval_contradiction` contains `fwd_cert_int_row_limit`, `fwd_cert_int_atom_limit`, `fwd_cert_int_fact_limit`, `fwd_cert_int_round_limit`, `FWD_INT_PLAN_LIMIT`, `Num.ceiling_num`, `Num.floor_num` (checked by the selftest).
- Instrumentation is off unless `TEKMERION_FWD_STATS=1`; all added stats are guarded by `fwd_stat_enabled` / `st`.
- Generic code only: no target, modulus, routine or atom-name special-casing; the LP block is checked free of target/modulus literals by the selftest. Temporary measurement hooks (`TEKMERION_FWD_DUMP_LP`, `TEKMERION_FWD_DUMP_IMPEQ`, `fwd_cert_lp_dump`, `fwd_ring_dump`) are absent and checked absent by the selftest.
- ARM CMUL controls are byte-identical to the required hashes (`aafdeb71…` 930,883 B; `450dd91c…` 930,919 B), both `===CLOSED===`, `EMITTED_SUBGOALS=0`.

## Changed files and SHA-256

| file | SHA-256 |
|---|---|
| `tools/bridge_fwd_mont.ml` | `8332f36766b48aa4bcacf800fdb09bfa7637f7f823b4139a4290002c90784a6b` |
| `tools/bridge_cmul.ml` (untouched) | `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81` |
| `tests/t11_151_8_optimization_selftest.sh` (new) | `bd15c2d88ce9f1d0ff97e1f1772fd75fd564b1a5f25d9a2dd8b8b4c1908ed9bd` |
| `tests/t11_151_8_optimization_driver.ml` (new) | `d9056afbd446ef87869c89cbe97394d2eefbeb26d268588b84f4a9d52c99667c` |
| `tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt` | `a9ae60a72a3850150e0fe179941c6b6775d7b494467cda391f05969b61bdb754` |
| `tests/fixtures/t11_136_7_refresh_sources/expected_script_sha256.txt` | `a9ae60a72a3850150e0fe179941c6b6775d7b494467cda391f05969b61bdb754` |

Both expected-script fixtures now contain the live hash printed by `t11_131_4_evidence_benchmark_tools`:
`5f5ed0a4aeb5ed23ba174aba9c27f790f05d7f62de8fde9096f81b55566254f7`.

Measurement artefacts are under `research/receipts/t11_151_8_measurements/` (capture outputs, stats lines, free-memory records, LP bench outputs, selftest outputs, cargo logs, pre-fixture failure logs). The directory is 1.4 MB total; no file exceeds 8 MB.

## Optimisations kept (all exact, bounded, deterministic, semantics-preserving)

All three changes are generic and use only existing predicates and kernel rules.

1. **Proof-producing exact linear normaliser (`fwd_linp_*`, `fwd_linp_prove_eq`) for certificate ring identities** — `tools/bridge_fwd_mont.ml:557` onward; integrated in `fwd_prove_int_poly_eq_abs` (line 1146) as the first path on the abstracted pair `mk_eq(la, ra)`, followed by `INST subs`, with the check `hyp h1 = [] && aconv (concl h1) tm`; any exception falls back to the unchanged `INT_POLY_CONV` path (`ring_abs_linp_fail` counter). The normaliser computes a canonical right-associated sum of `(atom, coefficient)` summands with exact cancellation lemmas (`FWD_LINP_CANCEL_L/R/CANCEL_ONE`, etc.), numeral arithmetic theorem caches (`fwd_linp_add_cache`, `fwd_linp_mul_cache`, `fwd_linp_lit_cache`, each bounded at 4096 entries), and open free-variable schemas instantiated by `INST` (no binder-capture scan). Closed lemmas are proved with `CONV_TAC INT_RING`. Every returned theorem is kernel-checked, hypothesis-free, and has the requested conclusion; no axiom or unchecked computation is used.
   **Measured effect** (`stats1_line.txt` vs `stats_final_line.txt`): `ring_prove` `10.669` → `2.411` s in the first integration (`2.486` s final), `cert_proof_ring` `9.956` → `2.554` s (`2.500` s final), `cert_proof` `11.837` → `4.614` s (`4.396` s final); `ring_abs_linp=1239:0:1.721` and `ring_abs_abstract=1239:0:0.744` in the final stats. `tactic_total` fell from `82.340` to `79.570` s at this step (host-noise on other stages in that run).
2. **Sparsity-aware ratio-test tie-break in the exact fraction-free LP core** (`fwd_cert_lp_feasible_free_core`, `tools/bridge_fwd_mont.ml:1776`) — among rows attaining the exact minimum ratio, choose the leaving row with the smallest current support length `supp_len.(i)`, with final ties broken by smallest basis index (matching the reference solver's tie-break convention). The exact arithmetic, content normalisation, growth caps, iteration cap, primal replay and deterministic fallback are unchanged. Spending the tie on the sparsest pivot row keeps the tableau sparse and cuts both fill-in and degenerate pivots.
   **Measured effect** (`stats1_line.txt` vs `stats2_line.txt` / `stats_final_line.txt`): `cert_lp_solver` `19.168` → `5.955` s (`6.021` s final), `cert_lp_ok` `24.658` → `11.147` s (`11.331` s final), `lp_row_update` `16.470` → `4.516` s (`4.576` s final), `lp_reduce_total` `4.082` → `0.919` s (`0.926` s final), `lp_iterations` `130133` → `97491`, and the previous `lp_free_fallback=1` iteration-budget fallback disappears (`ok=1393 fail=0` on all 1393 dumped real LP calls in the native benchmark). `tactic_total` fell from `79.570` to `61.782` s on the same tree.
3. **Direct kernel linear-implication fast path (`fwd_imp_eq_linear`, `tools/bridge_fwd_mont.ml:4060`) inside `fwd_prove_imps`** — for a single equality antecedent implying an equality goal whose sides are linear integer forms, prove the closed linear identity linking `a - b` and `l - r` (in either orientation) with `fwd_linp_prove_eq`, derive `a - b = &0` from the assumption via `INT_SUB_0`, rewrite back to the goal equation, and verify `hyp imp = []` and exact `bridge_mk_imps` conclusion. Any shape mismatch, arity mismatch, or normalisation failure raises and the existing guarded `INT_ARITH_TAC` / explicit-certificate path is used unchanged. This is used at `fwd_final_certificate` and other single-equation calls.
   **Measured effect** (`stats2_line.txt` → `stats3_line.txt` → `stats5_line.txt` / `stats_final_line.txt`): `pi_lbl:fwd_final_certificate` `5.440` → `1.657` s (`1.672` s final), `prove_imps` `28.380` → `24.359` s (`24.469` s final), `prove_imps_linp_hit=272`; `tactic_total` fell from `61.782` to `58.202` s (`58.103` s final).

## Per-change measurements (verbatim excerpts)

All captures were run under `tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh ...` with the exact command from the T11.151.7 receipt, fresh workdirs `.bench/t11_151_8_*`, and `free -g` recorded before each run (`free_before_*.txt`; available memory 77–80 GiB). Each capture accepted `===CLOSED===`, `EMITTED_SUBGOALS=0`, peak RSS well inside 4G.

### Baseline (T11.151.7 final, `research/receipts/t11_151_7_measurements/stats_final_line.txt`)

```
tactic_total=1:0:82.340
prove_imps=3084:3084:48.183
pi_lbl:fwd_stepwise_fact=748:748:39.613
pi_lbl:fwd_final_certificate=21:21:5.386
cert_lp_ok=1393:0:23.386
cert_lp_solver=1393:0:18.183
lp_iterations=1405:130133:0.000
lp_row_update=147581:0:15.638
lp_reduce_total=1381:0:3.930
lp_free_fallback=1:0:0.000
cert_proof=1393:0:11.837
cert_proof_ring=1393:0:9.956
ring_prove=1227:0:10.669
ring_abs_ok=1227:0:10.665
intring_cache_hit=670:0:0.000
intring_cache_miss=1227:0:0.000
wc_stage=85:0:11.667
```

Re-measured baseline on the untouched tree this session (`capture_baseline_remeasured.out`):
```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_8_baseline/work/emitted.tactic bytes=1188292 sha256=d29f8773697acede74ef5959ef9891e52d117c8d343fbe9948ec10c56b205c15
===CLOSED===
cap.sh: group=2735 rc=0 sampled_group_peak_rss_kb=1900500 max_process_vmhwm_kb=1900500 elapsed_s=114.639
EMITTED_SUBGOALS=0
```

### Change 1: exact linear normaliser for certificate ring identities (`capture_stats1.out` / `stats1_line.txt`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_8_stats1/work/emitted.tactic bytes=1215627 sha256=059161a82eddd9204587cea078929a5367405a09a9463c2d1ffcb9620b10d3b8
===CLOSED===
cap.sh: group=2835 rc=0 sampled_group_peak_rss_kb=2297524 max_process_vmhwm_kb=2297524 elapsed_s=115.548
EMITTED_SUBGOALS=0
```

Stats excerpt (`stats1_line.txt`):
```
tactic_total=1:0:79.570 ring_prove=1227:0:2.411 ring_abs_linp=1227:0:1.672 ring_abs_ok=1227:0:2.405 cert_proof_ring=1393:0:2.554 cert_proof=1393:0:4.614 cert_lp_solver=1393:0:19.168 lp_row_update=147581:0:16.470 lp_reduce_total=1381:0:4.082 lp_iterations=1405:130133:0.000 wc_stage=85:0:11.755
```
(`ring_prove` 10.669 → 2.411 s; `ring_abs_poly_l=9.735` is no longer on the path.)

### Change 2: sparsity-aware LP ratio tie-break (`capture_stats2.out` / `stats2_line.txt`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_8_stats2/work/emitted.tactic bytes=1215801 sha256=bbf8c7d33444986a601028c05bf6cf04c17118643735f366edf770f0f7a20341
===CLOSED===
cap.sh: group=2798 rc=0 sampled_group_peak_rss_kb=1942316 max_process_vmhwm_kb=1942316 elapsed_s=96.089
EMITTED_SUBGOALS=0
```

Stats excerpt (`stats2_line.txt`):
```
tactic_total=1:0:61.782 prove_imps=3084:3084:28.380 pi_lbl:fwd_stepwise_fact=748:748:20.113 cert_lp_ok=1393:0:11.147 cert_lp_solver=1393:0:5.955 lp_iterations=1405:97491:0.000 lp_row_update=94939:0:4.516 lp_reduce_total=1382:0:0.919 cert_proof=1393:0:4.407 cert_proof_ring=1393:0:2.535 ring_prove=1239:0:2.523 pi_lbl:fwd_final_certificate=21:21:5.440 wc_stage=85:0:10.898
```

### Change 3: linear-implication kernel fast path (`capture_stats3.out`, `capture_stats5.out`, `stats3_line.txt`, `stats5_line.txt`)

First implementation proved only the `a-b = l-r` orientation; diagnostic stats run (`capture_stats4.out` / `stats4_line.txt`, temporary instrumentation removed) recorded `prove_imps_linp_fail:fwd_final_certificate:Failure("FWD_LINP_FORM_DIFF")=21` with `prove_imps_linp_hit=256` on other single-equation calls. Adding the flipped orientation gave:
```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_8_stats5/work/emitted.tactic bytes=1217668 sha256=6c19e1d52781a788d1a43d72d38f06d9337d6731bcd12f4293f758baf81073f8
===CLOSED===
cap.sh: group=2803 rc=0 sampled_group_peak_rss_kb=2010052 max_process_vmhwm_kb=2010052 elapsed_s=92.190
EMITTED_SUBGOALS=0
```
Stats excerpt (`stats5_line.txt`):
```
tactic_total=1:0:58.202 prove_imps=3084:3084:24.359 pi_lbl:fwd_final_certificate=21:21:1.657 prove_imps_linp_hit=272 cert_lp_solver=1393:0:6.065 cert_proof=1393:0:4.368 ring_prove=1239:0:2.474 wc_stage=85:0:10.658
```
An intermediate capture showed `pi_lbl:fwd_final_certificate=21:21:5.669` (`stats3_line.txt`, `capture_stats3.out` inner `95.829` s, emitted `1217308` B `b3faaa1c…`) before the orientation fix.

### Final captures on the exact final tree (`tools/bridge_fwd_mont.ml` SHA-256 `8332f367…`)

All four final captures emitted the same tactic `bytes=1217808 sha256=035ca07d6cd6ba5288124611216d26e978b26730fa2363300ce23437d1008976`, `===CLOSED===`, `EMITTED_SUBGOALS=0`.

Debug-disabled, fresh workdirs `.bench/t11_151_8_final1`, `_final2`, `_final3`:
```
cap.sh: group=2793 rc=0 sampled_group_peak_rss_kb=1820564 max_process_vmhwm_kb=1820564 elapsed_s=91.402
cap.sh: group=2803 rc=0 sampled_group_peak_rss_kb=1824556 max_process_vmhwm_kb=1824556 elapsed_s=90.318
cap.sh: group=2801 rc=0 sampled_group_peak_rss_kb=1800068 max_process_vmhwm_kb=1800068 elapsed_s=90.373
```
Stats-enabled, fresh workdir `.bench/t11_151_8_final_stats`:
```
cap.sh: group=2803 rc=0 sampled_group_peak_rss_kb=2027712 max_process_vmhwm_kb=2027712 elapsed_s=91.977
```
Final stats excerpt (`stats_final_line.txt`):
```
tactic_total=1:0:58.103
prove_imps=3084:3084:24.469
pi_lbl:fwd_stepwise_fact=748:748:20.353
pi_lbl:fwd_final_certificate=21:21:1.672
cert_lp_ok=1393:0:11.331
cert_lp_solver=1393:0:6.021
lp_iterations=1405:97491:0.000
lp_row_update=94939:0:4.576
lp_reduce_total=1382:0:0.926
cert_proof=1393:0:4.396
cert_proof_ring=1393:0:2.500
ring_prove=1239:0:2.486
ring_abs_linp=1239:0:1.721
ring_abs_abstract=1239:0:0.744
intring_cache_hit=658:0:0.000
intring_cache_miss=1239:0:0.000
prove_imps_linp_hit=272:0:0.000
wc_stage=85:0:10.582
wc_cong=85:0:2.853
wc_relation=85:0:2.395
wc_mod_pairs=85:0:2.115
wc_sim=85:0:1.657
cross_pair_infer=85:69:3.253
forced_binary_infer=85:236:1.914
int_contra_prove=602:0:1.758
unit_elim=108:0:1.418
force_atom=3676:0:1.361
cert_eq_prep=1393:0:2.508
wc_wc_mod_pair=57:0:0.000
wc_wc_relation=2139:0:0.000
stepwise_mask_proved=96:0:0.000
stepwise_c40_proved=96:0:0.000
stepwise_out_lt_proved=94:0:0.000
derive_mask_pairs=24:0:0.000
```

### CMUL controls (`capture_cmul_p256.out`, `capture_cmul_p521.out`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_8_capture_cmul_p256/work/emitted.tactic bytes=930883 sha256=aafdeb7183bb68e1fcf09e335283ae655cd512bc4ed00298d49d73387ed940ee
===CLOSED===
cap.sh: group=3171 rc=0 sampled_group_peak_rss_kb=257192 max_process_vmhwm_kb=257192 elapsed_s=53.914
EMITTED_SUBGOALS=0
```
```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_8_capture_cmul_p521/work/emitted.tactic bytes=930919 sha256=450dd91c4ca1d77bd68de27db92d8580afa6953909c565a0f3178a1b20a1c75f
===CLOSED===
cap.sh: group=3203 rc=0 sampled_group_peak_rss_kb=341720 max_process_vmhwm_kb=341720 elapsed_s=67.398
EMITTED_SUBGOALS=0
```
Both match the required byte-identical control hashes (`aafdeb71…`, `450dd91c…`).

## Rejected attempts (with numbers)

- **Exact LP singleton-row / zero-row presolve.** Dumped all 1393 real LP matrices from a capture (`.bench/t11_151_8_lpdump/lpdata.txt`, 84 MB, 1393 blocks; `lp_dump_info.txt`) and measured a singleton-row + zero-row + zero-column elimination pass (`lp_bench_presolve_stats.out`):
  ```
  mode=stats blocks=1393 m=78974 nc=332998 nnz=3241490 sing=0 red_m=78974 red_nc=332998 elim_cols=0
  ```
  No singleton rows or zero columns existed, so the presolve eliminated nothing (`red_m=m`, `red_nc=nc`); rejected as giving no gain. (The real LP matrices are dense enough that eliminating rows/columns is not a lever.)
- **LP tie-break variants on the real 1393-matrix dump** (`lp_bench_policy0.out`, `lp_bench_policy1.out`, `lp_bench_base.out`). Baseline (`lp_bench_base.out`) reproduced the production cost: `solve_s=18.242 ok=1392 none=0 fail=1` with one matrix hitting the 20,000-iteration budget (`FAIL 1 Failure("FWD_CERT: simplex iteration budget exceeded")`); `lp_iterations=1392:127583`, `lp_row_update=147583:0:15.461`, `lp_reduce_total=1392:0:3.836`. Row-index tie-break (`lp_bench_policy0.out`): `solve_s=18.564 ok=1392 none=0 fail=1`, `lp_iterations=127583`, `lp_row_update=15.695`, `lp_reduce_total=3.910`, `lp_pivot_nz=7321969`, `lp_updated_cells=275247382`, `lp_updated_rows=2035884`. Sparsest-support tie-break (`lp_bench_policy1.out`): `solve_s=6.304 ok=1393 none=0 fail=0`, `lp_iterations=94055`, `lp_row_update=4.459`, `lp_reduce_total=0.758`, `lp_pivot_nz=2554243`, `lp_updated_cells=136506194`, `lp_updated_rows=1305308`. The latter is kept; the former is rejected.
- **Single-orientation linear-implication fast path.** The first version tried only `a - b = l - r`; it failed on all 21 `fwd_final_certificate` calls with `FWD_LINP_FORM_DIFF` (`stats4_line.txt`: `prove_imps_linp_fail:fwd_final_certificate:Failure("FWD_LINP_FORM_DIFF")=21`) because the certified combination equation is the negative of the goal difference (normalized summands were exact negatives, verified by a temporary dump). Rejected; the kept version tries both orientations and still falls back to the guarded path on any failure.
- **`INT_ARITH_TAC` lemma proofs in `fwd_linp_*`.** The first linp integration proved its 35 closed lemmas with `INT_ARITH_TAC`; the existing contract test `t11_131_8d_python_test_batch::bridge_fwd_cert::general_int_arith_only_behind_guard` requires exactly 2 `INT_ARITH_TAC` occurrences in the certificate block code and failed. Rejected; lemmas are now proved with `CONV_TAC INT_RING` (same kernel theorems; contract test passes).
- **Temporary measurement hooks.** A gated LP matrix dump hook and an implication-failure dump hook were used only to collect the benchmark data above; both are absent from the final bridge and the absence is checked by `tests/t11_151_8_optimization_selftest.sh`.
- Prior-cycle rejected attempts (global-denominator Bareiss >600 s, incremental gcd 9.89 vs 6.2 s, unbound `Z.divexact`, subterm parse memo, pivot tie variants) are recorded in `research/receipts/t11_151_7_construction_time_optimisation.md`; the LP tie-break above is the first sparsity-aware variant measured on the real target matrices.

## Validation

All 20 required OCaml selftests were run sequentially on the final tree under `tools/python_free_launch.sh -- tools/cap.sh --timeout 1200 4G -- bash tests/<name>.sh`; outputs are in `research/receipts/t11_151_8_measurements/selftest_<name>.sh.out` and `selftest_suite_summary.out` (all `Selftest OK`). Verbatim OK lines:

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
OK: t11_151_8_optimization_selftest (#   T11_151_8_OPT_OK checks=36 failures=0 source_checks=28)
```

The new selftest (`tests/t11_151_8_optimization_selftest.sh` + `tests/t11_151_8_optimization_driver.ml`) checks the new source tokens, preserved contract tokens, absence of temporary hooks, `WS_SAMPLER` byte identity, WC-region/Sys.time/literal bans, `fwd_cert_int_plan` slice tokens, no lowercase `INT_ARITH_TAC` after `END FWD_CERT_STANDALONE`, and kernel-checks the linear normaliser (18 identities + negative cases), both `fwd_imp_eq_linear` orientations plus rejection paths, and deterministic/exact LP solutions on small feasible, infeasible and degenerate cases.

Rust contract tests were run directly with `tools/cap_cargo.sh --timeout 3600 8G -- cargo test --offline -j1 --no-fail-fast` and the exact ten `--test` targets from the brief, with `CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1` and available memory 77 GiB before the run (`free_before_cargo_contract_final.txt`). Clean final log `cargo_contract_tests_final.out`; verbatim result lines:

```
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
test result: ok. 85 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 293.15s
test result: ok. 195 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 23.07s
test result: ok. 249 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 28.92s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 113.86s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.39s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.24s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=3641351 rc=0 sampled_group_peak_rss_kb=1352392 max_process_vmhwm_kb=1307196 elapsed_s=465.080
```

(Pre-fixture logs are preserved: `cargo_t11_131_4_hash.out` shows the earlier live script hash `b3b0ea01…` vs old fixture `974d887a…`; `cargo_contract_tests_pre_fixture.out` shows the `5f5ed0a4…` vs `b3b0ea01…` mismatch after the linp lemma proof rewrite; both fixtures were refreshed to the final live hash `5f5ed0a4…` and the full suite was rerun.)

## Honest limitations and notes

- **Host timing variance:** the host is shared; available memory was 77–80 GiB and load varied across the session. Three final debug-disabled captures on the exact final tree measured `90.318`, `90.373`, `91.402` s inner elapsed, and the final stats-enabled capture measured `91.977` s; an earlier stats capture on the final optimisation set under heavier load measured `98.478` s (`capture_final_stats.out` from the pre-`CONV_TAC INT_RING` tree, stats `tactic_total=62.236`). The 120 s timeout margin is ~28 s on the quiet/moderate runs above; that matches the target of inner elapsed ≤ ~95–100 s (tactic ≤ ~62–65 s, achieved `58.103` s) with load headroom, but it is not a hard bound under arbitrary foreign load.
- **LP solution / emitted tactic change:** the sparsity tie-break changes which exact feasible vertex the certificate uses, so the emitted `tomont_p256` tactic changed (`035ca07d…` 1,217,808 B vs T11.151.7 `d29f8773…` 1,188,292 B); `intring_cache_miss=1239` vs `1227`. The proof still closes (`EMITTED_SUBGOALS=0`), every certificate is replayed exactly (`lp_primal_replay`), and every discovery/coverage counter is identical. CMUL controls are unaffected and byte-identical.
- **Remaining costs (final stats):** `wc_stage` is now the largest non-LP stage (`10.582` s: `wc_cong=2.853`, `wc_relation=2.395`, `wc_mod_pairs=2.115`, `wc_sim=1.657`, `wc_cert_norm=1.113`, `wc_meaning` and `wc_mod_rows` below 1 s); `cross_pair_infer=3.253`, `cert_eq_prep=2.508`, `forced_binary_infer=1.914`, `int_contra_prove=1.758`, `unit_elim=1.418`, `force_atom=1.361`, `pi_lbl:fwd_prove_bound`/`fwd_int_bound` ~1 s each. Priorities 3–5 of the brief (WC reuse/caching, equality-preparation memoisation beyond the existing `fwd_cert_eq_cache`, and remaining inference-stage caches) were not needed to reach the target on this tree and remain opportunities for further margin.
- **Startup share:** `inner elapsed - tactic_total` is ~33–34 s (`91.977 - 58.103 = 33.874` s for the final stats run), dominated by HOL startup/object definition and the bridge load; the new linp lemma proofs use `CONV_TAC INT_RING` and are included in that startup cost.
- **Resources:** all heavy commands ran single-process, sequentially, through `tools/python_free_launch.sh -- tools/cap.sh` (4G caps for captures/selftests, 8G for the contract suite because available memory ≥ 24 GiB satisfied the 3× rule); project volume free space ended at 84 GiB (≥ 3 GiB); peak capture RSS 2.03 GB (well inside 4G); no file in the measurements directory exceeds 8 MB (total 1.4 MB). No Python or other interpreter was run; no `.py` file was edited; no protected/sealed/axis-a/preregistration material was accessed; no refreeze or official evaluator run was performed.
- The official evaluator was not run in this cycle; the measured margin is from the debug-disabled and stats-enabled captures above, and the row remains outside the official evaluation path.

## Literature cited

- J. Harrison, *HOL Light* (kernel inference rules, `INT_POLY_CONV`, `INT_RING` normalizer, `INT_SUB_0`, `INT_ARITH_TAC`, word library): https://github.com/jrh13/hol-light
- *Zarith* arbitrary-precision integer/rational library (`Big_int`/`Num` used throughout): https://github.com/ocaml/Zarith
- R. G. Bland, "New finite pivoting rules for the simplex method", *Mathematics of Operations Research* 2(2), 103–107 (1977): https://doi.org/10.1287/moor.2.2.103
- H. M. Markowitz, "The elimination form of the inverse and its application to linear programming", *Management Science* 3(3), 255–269 (1957) (sparsity-preserving pivot choice context): https://doi.org/10.1287/mnsc.3.3.255
- OCaml standard library `Hashtbl` (bounded deterministic caches): https://ocaml.org/manual/5.2/api/Hashtbl.html

## Orchestrator validation and publication

Verified on the final tree: `tools/bridge_fwd_mont.ml` SHA-256
`8332f36766b48aa4bcacf800fdb09bfa7637f7f823b4139a4290002c90784a6b`,
`tools/bridge_cmul.ml` unchanged (`b9b3b301…`), shared
`WS_SAMPLER_STANDALONE` block byte-identical (`WS_IDENTICAL`);
`tests/t11_151_8_optimization_selftest.sh` re-run `checks=36 failures=0
source_checks=28` and `tests/t11_151_7_optimization_selftest.sh`
`checks=31 failures=0 source_checks=32`; expected-script fixtures contain
`5f5ed0a4aeb5ed23ba174aba9c27f790f05d7f62de8fde9096f81b55566254f7`.

Native refreeze after this bridge edit: `research/sealed/frozen.json`
SHA-256 `d90cbc7c6f42474738b17e3281543e5203819071c427686241d0c2b2fc8a8ab2`
(`freeze_sealed_engine --verify` = ok). `frozen_artifact store`,
`template_provenance --refresh-evidence`/`--write`, the two plan-only
`reserve_entrypoint_reachability rehearse` records (merged into
`research/receipts/t11_118_18-entrypoint-rehearsal.json`),
`fixture_refresh` updates, the ripple chain (`CHAIN_DONE`, all `RC=0`),
`semantic_coverage_metrics --write` and the final checks were re-run:
`fixture_refresh --check` `OK entries=12`; `template_provenance --check`
`census=ok`; `semantic_coverage_metrics --check` `accepted=292
strict_self_contained=259`; `research_dashboard --root . --check` OK;
`todo_lint` OK (99,967 bytes); `doctrine-laws --check` `problems=0`;
`receipt_lint` 0 offenders.

Ten fixture/doc-sensitive Rust test binaries pass (494 tests, 0 failed).
Capped single-threaded debug-disabled full suite on this tree, run directly
with `tools/cap_cargo.sh` (8G cap, `free -g` available 74 GiB):

```text
cap.sh: group=3776744 rc=0 sampled_group_peak_rss_kb=1469424 max_process_vmhwm_kb=1383312 elapsed_s=1210.312
test result lines: 584
passed=4820 failed=0 ignored=9
```

`research/receipts/t11_151_8_measurements/full_suite_clean.log.gz`
(115,470 bytes, SHA-256
`50345b7e80449ea8ba96656d134565fac50fe05b3aa4414ec8fff9f2dec1ed34`).
The row remains not admitted at this commit: the official evaluator has not
yet been re-run on this freeze (coverage 292/898, strict 259 + 33); no
protected target was accessed.
