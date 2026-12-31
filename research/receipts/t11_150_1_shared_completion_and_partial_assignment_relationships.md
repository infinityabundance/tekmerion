# T11.150.1 — shared completion, partial-assignment affine relationships, measurements and ARM TOMONT state

Status: implementation + kernel selftests + production captures complete.  ARM
TOMONT P256 remains blocked at the unchanged split limit; the exact new state
and obstruction are recorded below.  All numbers below are quoted from files
under `research/receipts/t11_150_1_measurements/` or from verbatim command
output.  Repository publication is handled by the orchestrator.

## 1. Files changed and hashes

Modified:

- `tools/bridge_fwd_mont.ml`
- `tools/bridge_cmul.ml` (verbatim shared-block sync only; see below)

New test files:

- `tests/t11_150_1_shared_completion_selftest.sh`
- `tests/t11_150_1_shared_completion_selftest_driver.ml`

New receipts/measurements:

- `research/receipts/t11_150_1_shared_completion_and_partial_assignment_relationships.md`
- `research/receipts/t11_150_1_measurements/**`

Final SHA-256 (verbatim `sha256sum`, `t11_150_1_measurements/sha256_sources.txt`):

```
e7e1925ca8370111dbd013438b69fc4b1eb0a91cfa89af8fdc1a79fe9b7575b8  tools/bridge_fwd_mont.ml
b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81  tools/bridge_cmul.ml
08f9ae700b504ce6721478aae7643b8b204666979d2cdd89089d65a3e5214494  tests/t11_150_1_shared_completion_selftest.sh
fa6fc81a548d559429683e016c0aee461c709ef473e8d9305d666b1ea30d3ead  tests/t11_150_1_shared_completion_selftest_driver.ml
```

Shared block remains byte-identical in both bridge files
(`t11_150_1_measurements/shared_block_cmp.txt` is empty; `cmp` rc=0):

```
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  tools/bridge_cmul.ml > /tmp/a
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  tools/bridge_fwd_mont.ml > /tmp/b
diff -u /tmp/a /tmp/b > research/receipts/t11_150_1_measurements/shared_block_cmp.txt
```

`git diff --stat` (`t11_150_1_measurements/git_diff_stat.txt`):

```
 tools/bridge_cmul.ml     | 498 +++++++++++++++++++++++++++--
 tools/bridge_fwd_mont.ml | 840 ++++++++++++++++++++++++++++++++++++++++++++---
 2 files changed, 1253 insertions(+), 85 deletions(-)
```

## 2. Implementation summary (general mechanisms only)

### 2.1 Shared exact affine core (`WS_SAMPLER_STANDALONE`, both bridge files byte-identical)

- New sparse exact rational helpers (`ws_sparse_coeff`, `ws_sparse_addc`,
  `ws_sparse_add`, `ws_sparse_scale`, `ws_lcm_den_num`,
  `ws_primitive_relation`).
- `ws_affine_rref_core`: exact rational RREF of the unresolved system
  `A_U x_U = b - A_K x_K` with fixed atoms `K` substituted by certified values;
  tracks exact rational provenance over the source rows; reports inconsistency;
  bounded by `ws_affine_max_unresolved = 256`.
- `ws_affine_components`: connected components of unresolved atoms and their
  sizes, plus the components touching caller-supplied relevant atoms.
- `ws_affine_relations`: recovers invariant affine relationships.  A form
  `g^T x_U` is in the row space of `A_U` iff it is uniquely determined on the
  rational solution space; the routine tests singleton and pair (`g_i - g_j`,
  `g_i + g_j`) candidates (relevant/binary candidates first, with deterministic
  attempt caps) and the RREF row-space basis.  Every candidate is normalized to
  primitive integer coefficients with an exact rational constant and rational
  source-row provenance.  Integral installability is recorded separately:
  `int_ok=true` only when the primitive integer form has an integer constant;
  a non-integral constant is a rational-only consequence (witnessing integer
  infeasibility) and is never installed as an integer identity.  Returned
  statistics include status, inconsistency, unresolved count, row count, rank,
  nullity, components/sizes, relevant components/sizes, rational-only count and
  recovered relations.
- `ws_affine_measure`: measurement-only entry (same statistics without relation
  enumeration).
- `ws_rref_partial_complete`: completes only pivot variables whose reduced row
  has no free-column coefficient; genuinely free variables stay unassigned.
- `ws_rref_complete` improvements: deterministic unit-magnitude pivot
  preference (so integer free choices preserve integer pivots whenever a unit
  pivot exists), optional `?zero_free=true` bounded-zero free choice, and
  failure reasons distinguished (`reject_nonint`, `reject_bounds`).  The
  existing exact rational behaviour is unchanged; the default mode was preserved
  for the pre-existing shared sampler tests.

### 2.2 Forward-Montgomery production sampler (`tools/bridge_fwd_mont.ml`)

- `fwd_wc_sim_samples_of`'s `solve_sample` now passes an incomplete propagated
  assignment to shared `ws_rref_complete` (default free choice, then
  `~zero_free:true` bounded fallback) instead of discarding it, and independently
  classifies/validates the completed assignment with shared
  `ws_classify_assignment` (row equations, bounds, integer/word semantics and
  concrete/integer/rational class separation).  Deterministic seeding,
  boundary/structured free-value generation, `fwd_wc_sim_samples = 64`,
  `fwd_wc_sim_min_valid = 16`, existing cap names and the existing debug/cap
  strings are preserved.  Added counters `wc_sim_rref_attempts`,
  `wc_sim_rref_ok`, `wc_sim_concrete`, `wc_sim_integer`, `wc_sim_rational`.
- New certificate functions in the standalone word block:
  `fwd_wc_certify_relation` scales the recovered rational row combination to
  integer weights, includes certified fixed-atom equalities from the bounds
  table, replays it through existing `fwd_elim_combine_cached` /
  `fwd_elim_normalize_row` (the existing equality-elimination/exact-replay
  machinery), compares the normalized kernel form exactly with the candidate,
  and records exact provenance (source-row weights and fixed-atom
  values/weights).  `fwd_wc_affine_relation_rows` installs only integer-valid
  normalized theorems; `fwd_wc_affine_measure_rows` and
  `fwd_wc_measure_print` implement the gated measurement output.
- `fwd_wc_infer_stage` calls relation recovery and appends certified rows via
  `add_sim_row`, so they enter propagation, implication-row, paired-mask,
  modular-elimination and residual-directed lookahead/force mechanisms as
  ordinary rows; pair-difference and singleton binary relations also feed the
  existing `fwd_wc_hint_pair_add` / `fwd_wc_hint_const_add` feedback hints.
  Measurement output is gated by `TEKMERION_FWD_WC_MEASURE=1`; provenance lines
  use `FWD_WC_RELATION_PROVENANCE`.  Caps: `fwd_wc_rel_max_pairs = 2048`,
  `fwd_wc_rel_max_relations = 128`, `fwd_wc_rel_max_rows = 256`,
  `fwd_wc_rel_max_atoms = 256`.
- `fwd_split_limit = 4` and the split refusal path are unchanged.

## 3. Selftests (verbatim commands and results)

Each test was run sequentially, preceded by `free -g`, through the required
wrapper (`cap.sh` preflight `available_gb` was 71–75, satisfying
`available >= 3 * 4G`).  The exact commands used for each test `$t`:

```
free -g > research/receipts/t11_150_1_measurements/free_before_$t.txt
tools/python_free_launch.sh -- tools/cap.sh --timeout 1200 4G -- \
  bash tests/$t.sh > research/receipts/t11_150_1_measurements/$t.out 2>&1
```

New selftest (driver checks shared completion/validation/classification,
word-semantic concrete vs integer abstraction, strict rational=false vs
rational completion, free-variable non-assignment, free fallback determinism
and out-of-bounds refusal, invariant affine relations and provenance,
rational-vs-integral distinction, kernel certificates against source rows and
fixed-atom equalities, determinism, measurement toggle and split limit):

```
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 1200 4G -- \
    bash tests/t11_150_1_shared_completion_selftest.sh \
    > research/receipts/t11_150_1_measurements/t11_150_1_shared_completion_selftest.out 2>&1
```

Verbatim result lines:

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
OK: t11_150_1_shared_completion_selftest (#   T11_150_1_COMPLETION_OK checks=103 failures=0 #   source_checks=35 kernel_checks=68)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=289164 max_process_vmhwm_kb=262316 elapsed_s=137.513
```

Required existing selftests (same command form; outputs in
`t11_150_1_measurements/<test>.out`):

```
OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=61 failures=0 #   source_checks=23 kernel_checks=38)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=279192 max_process_vmhwm_kb=253896 elapsed_s=133.744
```

```
OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=63 failures=0 #   source_checks=16 kernel_checks=47)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=249868 max_process_vmhwm_kb=226932 elapsed_s=63.932
```

```
OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=284328 max_process_vmhwm_kb=256344 elapsed_s=133.992
```

```
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=281372 max_process_vmhwm_kb=253432 elapsed_s=132.902
```

```
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=259108 max_process_vmhwm_kb=236008 elapsed_s=64.172
```

```
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=264236 max_process_vmhwm_kb=240968 elapsed_s=64.549
```

```
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=277288 max_process_vmhwm_kb=249248 elapsed_s=133.074
```

```
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=276344 max_process_vmhwm_kb=253132 elapsed_s=66.515
```

```
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=289384 max_process_vmhwm_kb=330444 elapsed_s=73.852
```

```
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=280844 max_process_vmhwm_kb=257604 elapsed_s=67.426
```

## 4. Production captures

All captures ran sequentially through the required wrapper with `--mode answer`
and no official evaluator or protected/sealed target.  `free -g` outputs are in
`t11_150_1_measurements/free_before_capture_*.txt` (available 71–75 GiB).

### 4.1 ARM CMUL P256 regression

```
$ free -g > research/receipts/t11_150_1_measurements/free_before_capture_arm_cmul_p256.txt
$ rm -rf .bench/t11_150_1_capture_cmul_p256
$ env TEKMERION_CMR_DEBUG=1 tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh \
      --task arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 4G --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_150_1_capture_cmul_p256 \
      > research/receipts/t11_150_1_measurements/capture_arm_cmul_p256.out 2>&1
```

Verbatim (`capture_arm_cmul_p256.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_150_1_capture_cmul_p256/emitted.tactic bytes=930883 sha256=aafdeb7183bb68e1fcf09e335283ae655cd512bc4ed00298d49d73387ed940ee
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=440969286d3d2bb4c3611cf73412d23b08d8bf64deda87d6905e4a6d169f2706
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3169 rc=0 sampled_group_peak_rss_kb=257648 max_process_vmhwm_kb=257648 elapsed_s=53.586
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"440969286d3d2bb4c3611cf73412d23b08d8bf64deda87d6905e4a6d169f2706","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1218004 max_process_vmhwm_kb=1201576 elapsed_s=97.151
```

Key console lines (`capture_arm_cmul_p256_console_key.txt` include):

```
CMR_DBG QUOT_SUCCESS idx=12 atom=&(val sum_s19) candidate=&(val sum_s19) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=4.938
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=8.771 candidates=40 candidate_attempts=2 failed_obligations=2 failed_obligation_cpu_s=0.119 bound_reuse=0 bound_fail_reuse=0 success_index=12 success_candidate=&(val sum_s19) success_strategy=add success_branches=neg,pos
CMR_DBG WITNESS_RESULT close=closed deferred_total=154 deferred_attempted=0
CMR_DBG CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH
```

### 4.2 ARM CMUL P521 regression

```
$ free -g > research/receipts/t11_150_1_measurements/free_before_capture_arm_cmul_p521.txt
$ rm -rf .bench/t11_150_1_capture_cmul_p521
$ env TEKMERION_CMR_DEBUG=1 tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh \
      --task arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p521/bignum_cmul_p521.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 4G --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_150_1_capture_cmul_p521 \
      > research/receipts/t11_150_1_measurements/capture_arm_cmul_p521.out 2>&1
```

Verbatim (`capture_arm_cmul_p521.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_150_1_capture_cmul_p521/emitted.tactic bytes=930919 sha256=450dd91c4ca1d77bd68de27db92d8580afa6953909c565a0f3178a1b20a1c75f
CAPTURE_PROBLEM_ID=4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5
CAPTURE_ATTEMPT_ID=3c2f81e62c40151aefbc9363b576e01ffe813de8b5eefaf8a33a1896598d2436
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3173 rc=0 sampled_group_peak_rss_kb=342384 max_process_vmhwm_kb=342384 elapsed_s=83.067
CAPTURE_OUTCOME={"outcome":"Residual","problem":"4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5","attempt":"3c2f81e62c40151aefbc9363b576e01ffe813de8b5eefaf8a33a1896598d2436","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1253588 max_process_vmhwm_kb=1207324 elapsed_s=126.860
```

Key console lines (`capture_arm_cmul_p521_console_key.txt` include):

```
CMR_DBG QUOT_SUCCESS idx=18 atom=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=4.691
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=22.043 candidates=48 candidate_attempts=41 failed_obligations=55 failed_obligation_cpu_s=10.706 bound_reuse=0 bound_fail_reuse=1 success_index=18 success_candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) success_strategy=add success_branches=neg,pos
CMR_DBG WITNESS_RESULT close=closed deferred_total=24 deferred_attempted=0
CMR_DBG CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH
```

Both ARM CMUL captures close with `===CLOSED===` and `EMITTED_SUBGOALS=0`.
The emitted tactic hashes differ from the preceding T11.149 receipts because
the inlined bridge support source was extended by this task; the problem
identity and closed snapshot are unchanged.

### 4.3 ARM TOMONT P256 (clean and measurement-gated debug)

Clean capture command and verbatim verdict (`capture_arm_tomont_p256.out`):

```
$ free -g > research/receipts/t11_150_1_measurements/free_before_capture_arm_tomont_p256.txt
$ rm -rf .bench/t11_150_1_capture_tomont_p256
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- \
    tools/capture_emitted.sh \
      --task arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_tomont_p256.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 4G --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_150_1_capture_tomont_p256 \
      > research/receipts/t11_150_1_measurements/capture_arm_tomont_p256.out 2>&1
```

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_150_1_capture_tomont_p256/emitted.tactic bytes=963564 sha256=e7845e340e7c5bf4199a849455e1a17af6310bbdd1741f02bffd3e871deedb76
CAPTURE_PROBLEM_ID=9c8e06abf6d6070753578495eae9a8adb32ab8933e06bd8dd21f6832112345ba
CAPTURE_ATTEMPT_ID=bd5d4622aac54a6b0201b0c6fc775f5b6db79701207797c03421ffbeb452dd66
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 32 residual binary atoms (limit 4) [wc caps: wc_quot_empty=0,fwd_wc_lookahead_max_atoms=56,wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1,fwd_wc_sim_min_valid=0]")
===RESIDUAL===
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"9c8e06abf6d6070753578495eae9a8adb32ab8933e06bd8dd21f6832112345ba","attempt":"bd5d4622aac54a6b0201b0c6fc775f5b6db79701207797c03421ffbeb452dd66","reason":"Failure(\"FWD_SPLIT_LIMIT: refusing to split 32 residual binary atoms (limit 4) [wc caps: wc_quot_empty=0,fwd_wc_lookahead_max_atoms=56,wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1,fwd_wc_sim_min_valid=0]\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=27 rc=21 sampled_group_peak_rss_kb=991580 max_process_vmhwm_kb=975268 elapsed_s=81.850
```

Measurement-gated debug capture (same emitted tactic sha256 `e7845e...`):

```
$ free -g > research/receipts/t11_150_1_measurements/free_before_capture_arm_tomont_p256_dbg.txt
$ rm -rf .bench/t11_150_1_capture_tomont_p256_dbg
$ env TEKMERION_FWC_DEBUG=1 TEKMERION_FWD_STATS=1 TEKMERION_FWD_WC_MEASURE=1 \
    tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- \
    tools/capture_emitted.sh \
      --task arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_tomont_p256.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 4G --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_150_1_capture_tomont_p256_dbg \
      > research/receipts/t11_150_1_measurements/capture_arm_tomont_p256_dbg.out 2>&1
```

Verbatim key lines from `t11_150_1_measurements/capture_arm_tomont_p256_dbg_console_key.txt`:

```
FWC_DEBUG: sim valid=0 rej_bad=4 rej_partial=60 rej_verify=0
FWC_DEBUG: sim completion rref=0/120 concrete=0 integer=0 rational=0 reasons=[reject_bounds=60]
FWC_DEBUG: cap fwd_wc_sim_min_valid size=0
FWC_DEBUG: props const=0 bound=0 pair=0
FWC_DEBUG: pre-split bad=56 split_cands=32 over=true
FWD_WC_MEASURE label=before ok=true inconsistent=false unresolved=168 rows=104 rank=77 nullity=91 components=1 sizes=[168] relevant_components=1 relevant_sizes=[168] rational_only=0 relations=77
FWD_WC_MEASURE label=after ok=true inconsistent=false unresolved=168 rows=166 rank=77 nullity=91 components=1 sizes=[168] relevant_components=1 relevant_sizes=[168] rational_only=0 relations=0
FWD_WC_MEASURE label=before ok=true inconsistent=false unresolved=168 rows=166 rank=77 nullity=91 components=1 sizes=[168] relevant_components=1 relevant_sizes=[168] rational_only=0 relations=77
```

Relevant aggregate counters from the same run (`FWD_STATS event=branch_exn branches=6 ...`):

```
wc_relation=4:0:0.283 wc_wc_relation=124:0:0.000 wc_sim=4:0:11.005 wc_sim_attempts=256:0:0.000 wc_sim_concrete=0:0:0.000 wc_sim_integer=0:0:0.000 wc_sim_rational=0:0:0.000 wc_sim_rref_attempts=480:0:0.000 wc_sim_rref_ok=0:0:0.000 wc_stage=4:0:14.540
```

## 5. Measured unresolved system (ARM TOMONT P256)

Using the exact definition of the gated measurement
(`ws_affine_measure`/`ws_affine_relations` over the stage working rows, with
atoms fixed by the certified bounds table substituted as `K`, and
`residual ∪ undecided` as relevant atoms):

- Before applying recovered relationships (stage working rows = 104):
  `unresolved=168 rows=104 rank=77 nullity=91 components=1 sizes=[168]
  relevant_components=1 relevant_sizes=[168] rational_only=0 relations=77`.
- After applying the recovered relationships that pass kernel certification
  and duplicate filtering (62 new rows; working rows = 166):
  `unresolved=168 rows=166 rank=77 nullity=91 components=1 sizes=[168]
  relevant_components=1 relevant_sizes=[168] rational_only=0`.
- The invariant row-space relationships lie in the span of the source rows, so
  rank and nullity are unchanged by construction; the recovered basis was
  nevertheless certified and added as rows/hints for the existing application
  points.
- Integrality restrictions: `rational_only=0` in this linear unresolved system
  (no rational-only non-integral consequence was recovered at the measured
  stage).
- Components affecting the final Montgomery correctness obligation: there is
  one connected component of all 168 unresolved atoms, and it is relevant
  (`relevant_components=1 relevant_sizes=[168]`), i.e. every unresolved atom is
  in the single component touching the residual/undecided atoms.

The refusal dump (`tomont_p256_refusal_dump.txt`, header):

```
n_atoms=173 n_rows=166 n_bounds=346 bad=56 split=32 forced=5 tag=split_refuse case=root case_conditions=0
```

The residual word operators remain supported by the exact evaluator
(`tomont_p256_refusal_word_ops.txt`):

```
     24 word_or
     12 word_ushr
     12 word_subword
      8 word_and
      4 word_shl
      4 word_join
```

## 6. Exact ARM TOMONT P256 state / obstruction

A kernel `CheckedVerdict` for
`arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` was **not** obtained.

Exact remaining state:

- Shared completion is now invoked on every previously partial propagated
  assignment (480 attempts over 4 simulator stage calls; default plus
  `zero_free` fallback), and classifies/validates any completion.  All attempts
  still fail closed with reason `reject_bounds` (`rref=0/120` per stage pair,
  `reasons=[reject_bounds=60]`); no valid sample is produced
  (`sim valid=0 rej_bad=4 rej_partial=60 rej_verify=0`), below
  `fwd_wc_sim_min_valid=16`, so `props const=0 bound=0 pair=0`.
- The exact rational relationship recovery installs 77 candidate invariant
  relationships with exact provenance (62 new rows after duplicate filtering);
  the unresolved system remains rank 77/nullity 91/one component, and the
  existing residual mechanisms still leave 56 bad atoms and 32 split binary
  atoms.
- The split limit was not raised.  The exact failure remains:

```
Failure("FWD_SPLIT_LIMIT: refusing to split 32 residual binary atoms (limit 4) [wc caps: wc_quot_empty=0,fwd_wc_lookahead_max_atoms=56,wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1,fwd_wc_sim_min_valid=0]")
```

No protected/sealed/reserve/spent target or official evaluator was run.

## 7. Limitations

- ARM TOMONT P256 remains blocked; completion now produces integral candidates
  (unit-pivot preference removed the previous `reject_nonint` failures) but all
  60 partial assignments per simulator call still violate certified bounds
  (`reject_bounds`), so the sampling-based constant/bound/pair property
  inference remains empty.  This is recorded as an exact obstruction, not a
  closure claim.
- The recovered invariant relationships are consequences of the existing
  linear rows, so they do not reduce the linear-system rank/nullity; they are
  installed only as kernel-certified rows/hints for the existing application
  mechanisms.  They did not change the 32-atom residual split obstruction in
  this target.
- Rational-only relationships are explicitly separated (`int_ok=false`,
  `rational_only` statistic) and never installed as integer identities; no
  such relationship was present in the measured TOMONT stage system.
- ARM CMUL P256/P521 captured tactic SHA-256 values differ from the preceding
  receipts because the inlined bridge source was extended; both still close
  with `===CLOSED===` and `EMITTED_SUBGOALS=0`.
- The frozen manifest refreeze is left to the orchestrator after this bridge
  edit.

## 8. Rule compliance

- Every heavy command was preceded by `free -g` (recorded under
  `research/receipts/t11_150_1_measurements/free_before_*.txt`) and run through
  `tools/python_free_launch.sh -- tools/cap.sh --timeout <secs> 4G -- ...`,
  sequentially, one HOL process at a time; available memory was 71–75 GiB
  (`>= 3 * 4G`).
- No Rust rebuild was performed (`target/release/emit` and
  `target/release/capture_outcome` were used as already built).
- `tools/cap.sh`, `tools/python_free_launch.sh`, `TODO.md`, `README.md`,
  `CHANGELOG.md`, protected/sealed/axis-A paths and `*.py` were not modified.
  Repository publication is handled by the orchestrator.

## 9. Python-ban disclosure (AGENTS.md §11)

No Python interpreter was invoked for building, testing, editing, measuring or
verification, and no `.py` file was edited.  Editing used the file-edit tools
and standard shell text utilities; verification used HOL Light through the
repository wrappers.
