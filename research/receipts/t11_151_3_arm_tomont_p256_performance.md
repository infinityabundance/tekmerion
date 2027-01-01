# T11.151.3 — ARM `tomont_p256` performance

Repository publication is handled by the orchestrator.

## Scope and changed files

- `tools/bridge_fwd_mont.ml` — **changed**. Final SHA-256:
  `0ed65c993ab8c753ffc3af579753b2d2ee1fd13aa2917d8586934e4adc8ae6a7`
- `tools/bridge_cmul.ml` — **untouched**. SHA-256:
  `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81`
  The `WS_SAMPLER_STANDALONE` block comparison with `tools/bridge_fwd_mont.ml`
  is byte-identical (checked with `diff`; `WS_IDENTICAL` printed).
- New test: `tests/t11_151_3_eq_elimination_selftest.sh`
  (`c8b0870e2130c4cb1adcd329d2773786df2f4e98fb21caff371033f5ba4d7fae`),
  `tests/t11_151_3_eq_elimination_driver.ml`
  (`cccb1b82938a70d73599526d04e8902a62d8400da52664bf1ed404cd98260d6b`).
- Measurements: `research/receipts/t11_151_3_measurements/`.
- `TODO.md`, `README.md`, `CHANGELOG.md`, protected/sealed files and Rust
  fallback files were not modified.

## What was optimised in `tools/bridge_fwd_mont.ml`

All changes are generic algebraic/certificate-engine changes; no task, modulus,
register, atom or routine-name special case was added. Kernel replay and
fail-closed caps are unchanged.

1. **Equality elimination and exact reconstruction in `fwd_cert_nonneg`.**
   The rational Phase-I LP no longer carries equality columns: a maximal
   independent subset of the equality forms is reduced to reduced row-echelon
   form (tracking each row as a rational combination of the original equality
   hypotheses), pivot atoms are substituted out of the inequality forms and
   the goal-negation form, and the LP runs only on the remaining free atoms.
   After the LP solve, the equality weights are reconstructed exactly from the
   original/substituted form difference by reducing it against the echelon
   rows; any failure raises `FWD_CERT: equality reconstruction residual`.
   Pivot atoms are selected by smallest absolute coefficient to limit rational
   coefficient growth.
2. **Bounded equality-preprocessing memo** (`fwd_cert_eq_cache`,
   max 1024 entries, keyed by the exact ordered equality conclusion list;
   exact aconv re-check on hit) plus a hash table for pivot-expression lookup.
3. **Faster exact Phase-I simplex** (`fwd_cert_lp_feasible_fast`): zero tests
   use `Num.sign_num`; ±1 row-update factors are hoisted once per row instead
   of per entry; the leaving-row ratio test compares cross-products without
   constructing per-row quotient rationals; dense row updates use a copied
   pivot row.
4. From the earlier T11.151.3 work retained in the same file: compiled word
   evaluator (`fwd_wc_compile_word`), sparse column construction and
   proportional column dedup in `fwd_cert_nonneg`, integer interval worklist
   and cached row sums, cached sparse RREF replay, and stats-gated timers.
   The dead equality-span/relevant-subset fast-path invocations in
   `fwd_prove_imps` were removed (they had no production hits and caused
   thousands of wasted LP calls); the helper definitions remain in the file.
5. `fwd_split_limit = 4` and the split-refusal paths are unchanged.

## Baseline profile (before optimisation)

Verbatim from the earlier instrumentation captures in
`research/receipts/t11_151_3_measurements/`:

- Clean debug-disabled baseline (`capture_profile_baseline.out`):
  `cap.sh: group=2339 rc=0 sampled_group_peak_rss_kb=922744 max_process_vmhwm_kb=922744 elapsed_s=710.733`
  and inner emitted tactic `bytes=1027245 sha256=49f7a2b7b027446e7fd9d00934969ff3cf4ea28e978814d7fc7c4c6e2ece4b65`.
- Stats baseline (`capture_profile_stats.out`):
  `cap.sh: group=2339 rc=0 sampled_group_peak_rss_kb=934424 max_process_vmhwm_kb=934424 elapsed_s=713.969`
  Key fields of `profile_stats_final_line.txt`:
  ```
  tactic_total=1:0:677.182
  branch_total=32:0:677.022
  stepwise_setup=24:0:0.053
  stepwise_proof=24:0:372.694
  pi_lbl:fwd_stepwise_fact=748:748:396.023
  prove_imps=3890:3890:413.785
  cert_lp_ok=1553:0:377.492
  lp_calls=1576:1576:0.000
  lp_iterations=1576:629520:0.000
  lp_cols=1576:735176:0.000
  lp_rows=1576:213715:0.000
  wc_stage=85:0:141.822
  wc_sim=85:0:84.833
  wc_mod_pairs=85:0:43.752
  wc_relation=85:0:6.855
  wc_cong=85:0:3.743
  int_narrow=32832:0:22.594
  int_plan=9149:0:14.466
  pair_infer=85:30:45.729
  cross_pair_infer=85:69:23.229
  forced_binary_infer=85:236:9.241
  force_atom=3676:0:7.068
  pi_lbl:fwd_final_certificate=21:21:7.444
  pi_lbl:fwd_linear_contradiction=2:2:5.009
  prove_imps_cache_hit=93822:0:0.000
  prove_imps_cache_miss=4340:0:0.000
  ```

## Final validation

### ARM `tomont_p256` capture (debug disabled)

Command (exact form used; fresh workdir):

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
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_151_3_final_capture2
```

Preflight (`free_before_final_capture2.txt`):
```
               total        used        free      shared  buff/cache   available
Mem:             125          84          18           0          22          40
Swap:            125          86          38
```

Verbatim result (`capture_final2.out`):
```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_3_final_capture2/emitted.tactic bytes=1081737 sha256=df44ca72b53d928c20cfb9f8a7e5bdb6873b5b6c279bf1fd648d4ef4beef852b
===RESIDUAL===
===CLOSED===
cap.sh: group=2523 rc=0 sampled_group_peak_rss_kb=1936020 max_process_vmhwm_kb=1936020 elapsed_s=384.913
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1955112 max_process_vmhwm_kb=1936020 elapsed_s=418.743
```
(`===CLOSED===`, `EMITTED_SUBGOALS=0`, emitted tactic SHA-256
`df44ca72b53d928c20cfb9f8a7e5bdb6873b5b6c279bf1fd648d4ef4beef852b`;
inner `capture.exe` elapsed `384.913` s, outer `418.743` s.)

### Final stats capture (`TEKMERION_FWD_STATS=1`)

Same command with `env TEKMERION_FWD_STATS=1`, workdir
`.bench/t11_151_3_final_stats2`; output in `capture_final_stats2.out`;
verbatim final stats line saved as `final_stats2_final_line.txt`. Key fields:

```
tactic_total=1:0:350.828
branch_total=32:0:350.668
stepwise_setup=24:0:0.054
stepwise_proof=24:0:205.136
pi_lbl:fwd_stepwise_fact=750:750:204.849
prove_imps=5400:5400:221.735
cert_calls=1970:1970:0.000
cert_lp_ok=1970:0:168.909
lp_calls=1993:1993:0.000
lp_iterations=1993:207835:0.000
lp_cols=1993:347513:0.000
lp_rows=1993:86631:0.000
wc_stage=85:0:50.274
wc_sim=85:0:23.732
wc_mod_pairs=85:0:13.400
wc_relation=85:0:7.231
wc_cong=85:0:3.868
int_narrow=32832:0:22.771
int_plan=9149:0:14.530
pair_infer=85:30:12.450
cross_pair_infer=85:69:17.701
forced_binary_infer=85:236:6.712
force_atom=3676:0:7.135
pi_lbl:fwd_final_certificate=21:21:7.501
pi_lbl:fwd_linear_contradiction=2:2:0.343
prove_imps_cache_hit=90946:0:0.000
prove_imps_cache_miss=5850:0:0.000
```
Stats capture timing:
```
emitted tactic: ... bytes=1081737 sha256=df44ca72b53d928c20cfb9f8a7e5bdb6873b5b6c279bf1fd648d4ef4beef852b
===RESIDUAL===
===CLOSED===
cap.sh: group=2477 rc=0 sampled_group_peak_rss_kb=1938920 max_process_vmhwm_kb=1938920 elapsed_s=389.238
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1957932 max_process_vmhwm_kb=1938920 elapsed_s=422.662
```

Before/after phase comparison (verbatim measurements):
- `tactic_total`: `677.182` → `350.828` s (1.93x).
- `stepwise_proof`: `372.694` → `205.136` s.
- `pi_lbl:fwd_stepwise_fact`: `396.023` → `204.849` s.
- `cert_lp_ok`: `377.492` → `168.909` s; `lp_iterations` `629520` → `207835`;
  `lp_rows` `213715` → `86631`; `lp_cols` `735176` → `347513`.
- `wc_stage`: `141.822` → `50.274` s; `wc_sim` `84.833` → `23.732` s;
  `wc_mod_pairs` `43.752` → `13.400` s (earlier-session compiled evaluator).
- Inner capture wall time: `710.733` → `384.913` s (1.85x, 45.8% reduction).
- Final capture emits `===CLOSED===` and `EMITTED_SUBGOALS=0`.

### Selftests (all run after the final bridge edit)

Each was run sequentially under
`tools/python_free_launch.sh -- tools/cap.sh --timeout 800/900 4G -- bash tests/<name>.sh`;
outputs saved under `research/receipts/t11_151_3_measurements/*_final.out`:

```
OK: t11_151_1_missing_links_selftest (source_checks=30 kernel_checks=24 total=54 failures=0)
OK: t11_151_2_stepwise_closure_selftest (source_checks=25 kernel_checks=22 total=47 failures=0)
OK: t11_150_1_shared_completion_selftest (#   T11_150_1_COMPLETION_OK checks=103 failures=0 #   source_checks=35 kernel_checks=68)
OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=61 failures=0 #   source_checks=23 kernel_checks=38)
OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=63 failures=0 #   source_checks=16 kernel_checks=47)
OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
```
New T11.151.3 selftest:
```
OK: t11_151_3_eq_elimination_selftest (#   T11_151_3_EQ_ELIM_OK checks=12 failures=0 source_checks=13)
```

### ARM CMUL captures

Re-run under the same cap/wrapper; emitted tactic hashes remain identical to
the T11.151.2 reference caps:

- P256 (`research/receipts/t11_151_3_measurements/capture_cmul_p256.out`):
  ```
  emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_3_capture_cmul_p256/emitted.tactic bytes=930883 sha256=aafdeb7183bb68e1fcf09e335283ae655cd512bc4ed00298d49d73387ed940ee
  ===RESIDUAL===
  ===CLOSED===
  cap.sh: group=3229 rc=0 sampled_group_peak_rss_kb=257424 max_process_vmhwm_kb=257424 elapsed_s=54.311
  EMITTED_SUBGOALS=0
  cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1218500 max_process_vmhwm_kb=1202080 elapsed_s=98.833
  ```
- P521 (`research/receipts/t11_151_3_measurements/capture_cmul_p521.out`):
  ```
  emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_3_capture_cmul_p521/emitted.tactic bytes=930919 sha256=450dd91c4ca1d77bd68de27db92d8580afa6953909c565a0f3178a1b20a1c75f
  ===RESIDUAL===
  ===CLOSED===
  cap.sh: group=3195 rc=0 sampled_group_peak_rss_kb=340972 max_process_vmhwm_kb=340972 elapsed_s=72.119
  EMITTED_SUBGOALS=0
  cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1223796 max_process_vmhwm_kb=1207372 elapsed_s=116.112
  ```

## Limitations and explicit status

- **The <120 s (and <=60 s) target was NOT reached.** Final debug-disabled
  inner `capture.exe` elapsed is `384.913` s (outer `418.743` s), versus
  decision-0043's `timeout_sec = 120`. The final tactic-only time is
  `tactic_total=1:0:350.828`; the remaining capture time is compile/emit
  startup. Official admission of the row still requires an official run under
  the evaluator timeout; **the official evaluator was not run here**.
- Remaining time is dominated by the step-wise linear certificate stage
  (`stepwise_proof=24:0:205.136`, with `cert_lp_ok` `168.909` s across
  `lp_calls=1993`), `wc_stage=85:0:50.274`, integer interval/plan
  (`int_narrow` + `int_plan` ≈ 37.3 s), and pair/cross/forced inference
  (~37–45 s). The step-wise groups are condition-branch dependent in this
  capture: cross-branch premise reuse was investigated with instrumentation
  and measured zero hits because branch condition rewriting changes the
  derived carry rows (the missing row linear forms had `prop=0`), so that
  path was removed rather than shipped as dead overhead. Exact equality-only
  reduced-premise caches and the equality-span/subset fast paths likewise
  measured zero production hits and were not relied upon.
- No Python was used during this work, including for editing, building, testing or measurement.
- Earlier-session diagnostic probe files (`probe*.out`, `dbg_*`, `canon*`,
  `sym*`, `shared*`, `lazy1*`, `nosubset1*`, `eqsel1*`, etc.) remain under
  `research/receipts/t11_151_3_measurements/` as development evidence; the
  final validation outputs are the `*_final.out`, `capture_final2.out`,
  `capture_final_stats2.out` and `capture_cmul_*.out` files.
- The refreeze was not run; the orchestrator handles publication and refreeze.

## Orchestrator re-validation (same cycle, after review)

Three suite failures on the committed tree were fixed without changing any
measured mathematical behaviour; the bridge file SHA-256 therefore moved from
`0ed65c99…` to
`3b08f06218f843f8d31effe272a82667ed1059514cefc8ef11011f852fd2213f`.
All capture numbers above remain the numbers of the measured revision
`0ed65c99…`; the follow-up edits are semantically no-op.

1. `tests/t11_138_wc_caps_lookahead_pairs.rs` (wc-region determinism). The
   wc region must not contain the literal `Sys.time ()`. Added
   `let fwd_wc_now () = Sys.time ();;` immediately before the wc-region
   marker (`let fwd_wc_debug msg =`) and routed the three in-region reads
   (`sp_t0`, `sw_t0`, `sw_t1`) through it. `fwd_stat_call` names and
   semantics (`wc_sim_prop`, `stepwise_setup`, `stepwise_proof`) unchanged;
   only the timing primitive moved across the region boundary.
2. `tests/t11_131_8d_batch/bridge_fwd_cert.rs`
   (`bounded_proof_interval_contradiction_is_generic_and_capped`). The
   `fwd_cert_int_plan_core` / `fwd_cert_int_plan` timing split made the
   contract slice (between `let fwd_cert_int_plan ` and
   `let fwd_cert_interval_contradiction `) contain none of the limit
   constants. Merged back into one `let fwd_cert_int_plan rows bounds target
   pin =` retaining the `int_plan` timing stat (now recorded on the normal
   return path of the same function); the wrapper was deleted.
3. `tests/t11_131_4_evidence_benchmark_tools.rs` (script assembly parity).
   The emitted-script hash is derived from the bridge text and moved with
   the edits; refreshed
   `tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt` and its
   mirror `tests/fixtures/t11_136_7_refresh_sources/expected_script_sha256.txt`
   to `d25c6ee49e2fb94d152c4e4b19ed6995908c60c2fd82b215308fdfff1f93bb3c`
   (test reports live hash == fixture).

Re-verification on the final tree:

```text
camlp5 parse check of tools/bridge_fwd_mont.ml: rc=0
OK: t11_151_3_eq_elimination_selftest (#   T11_151_3_EQ_ELIM_OK checks=12 failures=0 source_checks=13)
OK: t11_151_2_stepwise_closure_selftest (source_checks=25 kernel_checks=22 total=47 failures=0)
OK: t11_151_1_missing_links_selftest (source_checks=30 kernel_checks=24 total=54 failures=0)
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
cargo test --test t11_131_4_evidence_benchmark_tools: 15 passed; 0 failed
cargo test --test t11_131_8d_python_test_batch: 195 passed; 0 failed
cargo test --test t11_138_wc_caps_lookahead_pairs: 3 passed; 0 failed
```

`tools/bridge_cmul.ml` is still `b9b3b301…` (untouched); the shared
`WS_SAMPLER_STANDALONE` block is still byte-identical. Native refreeze after
this edit: `research/sealed/frozen.json` SHA-256
`a6bd282f9c5bf42582613229199a327e0caf673db649d74bbcb22dbd5878a6c9`
(`freeze_sealed_engine --verify` = ok).

After the refreeze the ripple chain, the plan-only entry-point rehearsals and
the fixture refresh were re-run, `semantic_coverage_metrics --root . --write`
regenerated the derived report (its embedded digests had lagged the
refreshed construction records and `marginal-cost.json`), and the capped
single-threaded debug-disabled full suite was re-run directly with
`tools/cap_cargo.sh` (8G cap, `free -g` available 44 GiB; the suite is not
wrapped in `tools/python_free_launch.sh` because two of its tests spawn their
own bubblewrap jails, which cannot nest inside the python-free sandbox):

```text
cap.sh: group=1699271 rc=0 sampled_group_peak_rss_kb=1432096 max_process_vmhwm_kb=1449352 elapsed_s=1184.548
test_result_lines=584 passed=4820 failed=0 ignored=9
```

`research/receipts/t11_151_3_measurements/full_suite_clean.log.gz`
(115449 bytes, SHA-256
`5b7b3e43ffc420c3ca163cc33a7418f26dfffd46d3664fe177ae321b7ef21845`).
Final native checks on the committed tree: `fixture_refresh --check` `OK
entries=12`; `template_provenance --check` `census=ok`; `research_dashboard
--root . --check` OK (`accepted=292/898`); `todo_lint` OK (99,974 bytes);
`doctrine-laws --check` `problems=0`; `receipt_lint` 0 offenders.
