# T11.151.1 — ARM TOMONT missing links (word_or/borrow/word_ushr), mask link and real-input case filter

Status: the three missing-link constructions, the tight `word_ushr` high/low
split, the kernel-checked mask link lemma, the plain-number inequality lift
and the real-input case filter are implemented in `tools/bridge_fwd_mont.ml`
and kernel-checked by a new selftest.  Production capture for
`arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` still fails closed at the
unchanged split limit; the exact obstruction and measured state are recorded
below.  Step-wise (program-order) production construction of the four
reduction steps was not completed; it is the explicit remaining limitation.
ARM CMUL P256/P521 regressions are unchanged (`===CLOSED===`,
`EMITTED_SUBGOALS=0`, identical emitted-tactic SHA-256).  All numbers are
quoted from files under `research/receipts/t11_151_1_measurements/` or from
verbatim command output.  Repository publication is handled by the
orchestrator.

## 1. Files changed and exact hashes

Modified:

- `tools/bridge_fwd_mont.ml` (+647/-8 lines versus HEAD)

New test files:

- `tests/t11_151_1_missing_links_selftest.sh`
- `tests/t11_151_1_missing_links_selftest_driver.ml`

New measurements:

- `research/receipts/t11_151_1_measurements/**`
- `research/receipts/t11_151_1_arm_tomont_missing_links_and_stepwise_closure.md`

`tools/bridge_cmul.ml` is **not** modified.  The shared
`WS_SAMPLER_STANDALONE` block is byte-identical in both bridge files
(`cmp` rc=0, 58,683 bytes each; `t11_151_1_measurements/shared_block_cmp.txt`
is empty).

Final SHA-256 (verbatim, `t11_151_1_measurements/sha256_sources.txt`):

```
be4e0d1585ce07b69cc76c6236ac3082326f3c6a8ec8d531f4169c2a3ee5d516  tools/bridge_fwd_mont.ml
b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81  tools/bridge_cmul.ml
975eaff08b333a5dc7d66ce54778a3d3d3c6382edc12837bf3a89627a6af94a3  tests/t11_151_1_missing_links_selftest.sh
73c4418b144257d9f469541e4a9d4a735b49b7b5f78145822aa5be1ac1bc12f3  tests/t11_151_1_missing_links_selftest_driver.ml
```

## 2. What was implemented (generic, no task/modulus/register/atom/routine special cases)

All new lemmas are kernel `prove` theorems; no axioms or trusted rules were
added.  Widths are taken from the term's own word type via
`bridge_word_width`/`bridge_finty`, and no atom, register, modulus or routine
name is inspected.

### 2.1 Link 1 — `word_or x (word 0)` collapses before unknown collection

Inside the `FWD_WORD_STANDALONE` block, after `FWD_SELECT_WORD_EQ`:

- `FWD_WORD_OR_ZERO_L/R` (`WORD_OR_0`), `FWD_WORD_OR_NOT0_L/R`;
- `FWD_VAL_ZERO_NS`, `FWD_VAL_WORD_NEG_POS`,
  `FWD_VAL_WORD_SUB_ZERO_POS`, `FWD_INT_VAL_WORD_SUB_ZERO_POS`,
  `FWD_WORD_ALLONES_NOT0`, `FWD_WORD_OR_ALLONES_L/R`, `FWD_CSETM_MASK`,
  `FWD_CSETM_MASK2`, `FWD_WORD_OR_MASK`, `FWD_WORD_OR_MASK_SYM`;
- `FWD_WORD_ALLONES_STEP_CONV`/`FWD_WORD_ALLONES_CONV` (width-generic
  `word (2^width - 1)` to `word_not (word 0)` normalisation),
  `FWD_MISSING_LINKS_CONV`, `fwd_missing_links_th`;
- `FWD_ALG_NORM_ASSUM_PROTECT` (same normalisation as
  `BRIDGE_ALG_NORM_ASSUM`, protecting `word_sub (word 0) v` from the
  conditional `INT_VAL_WORD_SUB_CASES` expansion so the borrow row can be
  installed during linearisation);
- `fwd_decoded_after_flag_tac` now begins with
  `RULE_ASSUM_TAC fwd_missing_links_th THEN CONV_TAC FWD_MISSING_LINKS_CONV
  THEN RULE_ASSUM_TAC FWD_ALG_NORM_ASSUM_PROTECT`, i.e. the collapse runs
  before decoding/unknown collection.

### 2.2 Link 2 — plain-number inequality lift and borrow equation

- `fwd_lift_num_ineq_th`: lifts `<=`/`<` on `:num` to `int_le`/`int_lt` on
  `:int` via `INT_OF_NUM_LE`/`INT_OF_NUM_LT` (and passes integer forms
  through unchanged); `fwd_ineq_ths` now maps over it, so no case condition
  spelled with numerals is dropped.
- `FWD_INT_VAL_WORD_SUB_BORROW` (the forward-Montgomery analogue of
  `CMQ_VAL_WORD_SUB_BORROW`):
  `&(val(word_sub a b)) = &(val a) - &(val b) + &2 pow dimindex(:N) *
  &(bitval((&(val a):int) < &(val b):int))`.
- `FWD_REAL_VAL_WORD_SUB_ZERO_BORROW` and
  `FWD_INT_VAL_WORD_SUB_ZERO_BORROW`:
  `&(val(word_sub (word 0) x)) = &2 pow dimindex(:N) * &(bitval(0 < val x)) -
  &(val x)` and its integer form.
- `FWD_VAL_WORD_SUB_ZERO_POS` / `FWD_INT_VAL_WORD_SUB_ZERO_POS`:
  `0 < val(word_sub (word 0) x) <=> 0 < val x`, so the next borrow
  `0 < val(word_sub (word 0) x)` is the same comparison atom as `0 < val x`;
  combined with `FWD_BITVAL_INT_EQ_ONE`, `b = 1` iff `q > 0`.
- `fwd_word_sub_borrow_row`, `fwd_word_sub_rows`: install the borrow row for
  every `word_sub` term and for every integer comparison atom of the form
  `bitval((&0) < &(val x))`; wired in `fwd_linearise_decoded`.  No `q = 0`
  case split is used.

### 2.3 Link 3 — `word_ushr` high/low split and tight subword bounds

- `fwd_word_ushr_closure`: repeatedly finds every `&(val(word_ushr x k))`
  atom (including ones introduced by earlier derived rows) and adds the
  kernel row from `FWD_VAL_DIVMOD_SUBWORD`
  (`&(val x) = &(2 EXP k) * &(val(word_ushr x k)) + &(val(word_subword x
  (0,k)))`, with `k <= dimindex` checked against the term's own word width);
  wired in `fwd_linearise_decoded` before negative resolution.
- `fwd_tighten_subword_bounds`: derives `&(val(word_subword x (0,k))) <=
  &(2 EXP k) - &1` for every `word_subword x (0,k)` value atom by kernel
  replay of `FWD_VAL_SUBWORD_HI` through `fwd_prove_imps_mp`; wired in
  `fwd_linearise_decoded`.

### 2.4 Mask link lemma and real-input case filter

- `FWD_VAL_WORD_AND_OF_VAL`, `FWD_VAL_AND_MASK_D`,
  `FWD_VAL_AND_MASK_D_SYM`: kernel-checked width-generic mask link
  (`&(val w) = (2^width - 1) * (&(bitval c1) - &(bitval c2))` implies
  `&(val(word_and (word K) w)) = &K * (&(bitval c1) - &(bitval c2))` for
  `K < 2^width`).
- `fwd_case_real_fit ~samples ~seed rows bounds`: deterministic concrete
  integer sampling/propagation over the decoded linear rows and certified
  bounds; wired in `fwd_close_branch_tac_body` for non-root split cases
  (`extra <> []`), failing closed with
  `FWD_CASE_REAL_FILTER: case equations match no real run` when no concrete
  assignment fits.

## 3. New selftest (checks (a)–(f) of the brief)

Command (`t11_151_1_measurements/free_before_new_selftest.txt` records
`Mem: total 125 used 57 free 23 shared 1 buff/cache 44 available 67`):

```
$ free -g > research/receipts/t11_151_1_measurements/free_before_new_selftest.txt
$ tools/cap.sh --timeout 700 4G -- bash tests/t11_151_1_missing_links_selftest.sh \
    > research/receipts/t11_151_1_measurements/t11_151_1_selftest.out 2>&1
```

Verbatim result lines (`t11_151_1_measurements/t11_151_1_selftest.out`):

```
cap.sh: preflight memory available_gb=67 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
#   T11_151_1_MISSING_LINKS_KERNEL checks=24 failures=0
OK: t11_151_1_missing_links_selftest (source_checks=30 kernel_checks=24 total=54 failures=0)
cap.sh: group=1301941 rc=0 sampled_group_peak_rss_kb=281692 max_process_vmhwm_kb=258512 elapsed_s=65.578
```

Kernel checks cover: (a) right/left `word_or x (word 0)` collapse; (b)
plain-number `<=`/`<` lift, integer passthrough and non-inequality rejection;
(c) borrow value equation, next-borrow identity and `b = 1` iff `q > 0`;
(d) `word_ushr` div/mod split and tight subword upper bound at width 64; (e)
two-step telescoping identity and concrete step inequality, both proved;
mask link lemmas; (f) the real-input filter refusing inconsistent and
non-integer cases and accepting feasible/binary cases; (g) `csetm` mask and
`word_or` overflow-branch lemmas, `in >= p` initial-reduction arithmetic and
unchanged `fwd_split_limit = 4`.  The script also asserts source wiring and
byte-identity of the shared `WS_SAMPLER_STANDALONE` block in both bridge
files.

## 4. Existing selftests re-run verbatim (all pass)

Each was run sequentially under `tools/cap.sh --timeout 700 4G` after
`free -g` (`free_before_existing_selftests.txt`: available 67).  Raw outputs:
`selftests_batch1.out`, `selftests_batch2.out`, `selftests_batch3.out`.
The exact loop form was:

```
$ free -g > research/receipts/t11_151_1_measurements/free_before_existing_selftests.txt
$ for t in <batch tests>; do
    echo "=== $t ===";
    tools/cap.sh --timeout 700 4G -- bash tests/$t.sh 2>&1;
    echo "exit=$?";
  done > research/receipts/t11_151_1_measurements/selftests_batchN.out 2>&1
```

with `t` = `t11_150_1_shared_completion_selftest`,
`t11_149_2_goal_directed_branch_selftest`,
`t11_149_3_structured_query_selftest`,
`t11_147_4_progress_retention_selftest` (batch 1);
`t11_147_2_witness_filtering_selftest`,
`t11_149_1_typed_outcomes_cut_reduction_selftest`,
`t11_148_2_equality_elimination_selftest`,
`t11_148_1_ordering_selftest` (batch 2);
`t11_147_1_quotient_instrumentation_selftest`, `bridge_fwd_cert_selftest`,
`bridge_cmul_quot_selftest` (batch 3).  All `exit=` lines were `exit=0`.

Batch 1:

```
=== t11_150_1_shared_completion_selftest ===
OK: t11_150_1_shared_completion_selftest (#   T11_150_1_COMPLETION_OK checks=103 failures=0 #   source_checks=35 kernel_checks=68)
cap.sh: group=1184461 rc=0 sampled_group_peak_rss_kb=288808 max_process_vmhwm_kb=263368 elapsed_s=131.423
=== t11_149_2_goal_directed_branch_selftest ===
OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=61 failures=0 #   source_checks=23 kernel_checks=38)
cap.sh: group=1195862 rc=0 sampled_group_peak_rss_kb=278640 max_process_vmhwm_kb=253404 elapsed_s=132.559
=== t11_149_3_structured_query_selftest ===
OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=63 failures=0 #   source_checks=16 kernel_checks=47)
cap.sh: group=1207373 rc=0 sampled_group_peak_rss_kb=265976 max_process_vmhwm_kb=242680 elapsed_s=63.600
=== t11_147_4_progress_retention_selftest ===
OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)
cap.sh: group=1212607 rc=0 sampled_group_peak_rss_kb=281860 max_process_vmhwm_kb=256368 elapsed_s=132.545
```

Batch 2:

```
=== t11_147_2_witness_filtering_selftest ===
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
cap.sh: group=1224254 rc=0 sampled_group_peak_rss_kb=281712 max_process_vmhwm_kb=253692 elapsed_s=132.205
=== t11_149_1_typed_outcomes_cut_reduction_selftest ===
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
cap.sh: group=1235712 rc=0 sampled_group_peak_rss_kb=262008 max_process_vmhwm_kb=239688 elapsed_s=63.754
=== t11_148_2_equality_elimination_selftest ===
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
cap.sh: group=1240957 rc=0 sampled_group_peak_rss_kb=259152 max_process_vmhwm_kb=235808 elapsed_s=63.900
=== t11_148_1_ordering_selftest ===
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
cap.sh: group=1246181 rc=0 sampled_group_peak_rss_kb=280712 max_process_vmhwm_kb=252796 elapsed_s=132.093
```

Batch 3:

```
=== t11_147_1_quotient_instrumentation_selftest ===
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
cap.sh: group=1257711 rc=0 sampled_group_peak_rss_kb=271792 max_process_vmhwm_kb=248532 elapsed_s=66.549
=== bridge_fwd_cert_selftest ===
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
cap.sh: group=1263158 rc=0 sampled_group_peak_rss_kb=357732 max_process_vmhwm_kb=334504 elapsed_s=73.622
=== bridge_cmul_quot_selftest ===
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
cap.sh: group=1269262 rc=0 sampled_group_peak_rss_kb=280908 max_process_vmhwm_kb=257604 elapsed_s=67.508
```

## 5. Production capture for ARM `tomont_p256` — exact obstruction

Command (`free_before_final_tomont_capture.txt`: available 67, 4G cap
compliant under the 3× rule):

```
$ free -g > research/receipts/t11_151_1_measurements/free_before_final_tomont_capture.txt
$ rm -rf .bench/t11_151_1_capture_tomont_p256_final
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
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_151_1_capture_tomont_p256_final \
      > research/receipts/t11_151_1_measurements/capture_arm_tomont_p256_final.out 2>&1
```

Verbatim verdict and timing (`capture_arm_tomont_p256_final.out`):

```
cap.sh: preflight memory available_gb=67 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_1_capture_tomont_p256_final/emitted.tactic bytes=992498 sha256=465f0106417c11b41ece32625b78cc0bda87d8f07ee02eff8672e409f0368f5c
CAPTURE_PROBLEM_ID=9c8e06abf6d6070753578495eae9a8adb32ab8933e06bd8dd21f6832112345ba
CAPTURE_ATTEMPT_ID=b6ba05eb26a67417578ad6d289e0c6a2c71dcc3e2c553473a10b9d7aaaf84038
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 35 residual binary atoms (limit 4) [wc caps: wc_quot_empty=0,fwd_wc_lookahead_max_atoms=63,wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1]")
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"9c8e06abf6d6070753578495eae9a8adb32ab8933e06bd8dd21f6832112345ba","attempt":"b6ba05eb26a67417578ad6d289e0c6a2c71dcc3e2c553473a10b9d7aaaf84038","reason":"Failure(\"FWD_SPLIT_LIMIT: refusing to split 35 residual binary atoms (limit 4) [wc caps: wc_quot_empty=0,fwd_wc_lookahead_max_atoms=63,wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1]\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=27 rc=21 sampled_group_peak_rss_kb=1001736 max_process_vmhwm_kb=967072 elapsed_s=123.083
```

No `===CLOSED===` was produced.  The refusal dump (copied to
`t11_151_1_measurements/tomont_p256_final_refusal_dump.txt`) records:

```
n_atoms=177 n_rows=192 n_bounds=354 bad=59 split=35 forced=5 tag=split_refuse case=root case_conditions=0
```

Residual binary split atoms (35 carries, verbatim atom lines from the dump):
`carry_s121 carry_s113 carry_s112 carry_s105 carry_s104 carry_s91 carry_s86
carry_s85 carry_s84 carry_s78 carry_s77 carry_s59 carry_s58 carry_s51
carry_s50 carry_s32 carry_s31 carry_s24 carry_s23 carry_s37 carry_s30
carry_s64 carry_s57 carry_s90 carry_s83 carry_s80 carry_s60 carry_s97
carry_s70 carry_s63 carry_s56 carry_s53 carry_s43 carry_s33 carry_s16`
(dump atom ids `12 8 7 2 1 57 53 52 51 46 45 36 35 30 29 22 21 16 15 25 20 40
34 56 50 48 38 59 43 39 33 31 27 23 13`).

### Measured state before/after the links

- T11.150.1 committed baseline (quoted from
  `research/receipts/t11_150_1_shared_completion_and_partial_assignment_relationships.md`
  §"ARM TOMONT"):
  `Failure("FWD_SPLIT_LIMIT: refusing to split 32 residual binary atoms (limit 4) ...")`.
- Intermediate capture after the word_or/borrow/word_ushr link wiring
  (`capture_arm_tomont_p256_dbg2.out`, dump `bad=44 split=24`):
  `Failure("FWD_SPLIT_LIMIT: refusing to split 24 residual binary atoms (limit 4) ...")`.
- After additionally wiring the tight subword bounds, mask link lemmas and
  the real-input filter (`capture_arm_tomont_p256_boundfix.out` and the final
  capture above, dump `bad=59 split=35`):
  `Failure("FWD_SPLIT_LIMIT: refusing to split 35 residual binary atoms (limit 4) ...")`.

The residual split count is not monotone: the tighter subword bounds change
the integer certificate/dual that the solver finds, so the residual support
moves from 24 to 35 carries.  In all three states the residual simultaneously
spans carries from all four reduction steps, and `fwd_split_plan` refuses
before any case split is attempted because `35 > fwd_split_limit = 4`.  The
real-input case filter did not trigger on this run (the refusal is
`split_refuse` at the root `case=root case_conditions=0`).

### Exact obstruction

The production solver still linearises all four reduction steps at once.  The
per-step linking rows measured offline (mask rows `&(val w) = (2^W-1)*(c1 -
c2)`, the mask-and rows for each mask constant, the carry-difference row
`c40 = c1 - c2`, and the per-step output relations and `out < p` facts) are
not derived by the production inference stage for this branch: the existing
`fwd_mask_row_candidates` requires all non-`va`/non-carry coefficients of the
candidate row to have certified width-one bounds, which the multi-limb sum
atoms of these rows do not have, and no production pass performs the
per-step sign/borrow case split and records `out = 2^64*in - q*p (+p)` and
`out < p` as certified facts for the next step.  Consequently the four
steps' carries remain simultaneously in the residual support.  Implementing
that step-wise construction (brief item 2) is the remaining work; the three
links themselves are in place and kernel-checked, and the mask link lemma
required to state the per-step mask rows is now proved.

## 6. Overflow (`csetm`) and `in >= p` numeric state

Verbatim output of the deterministic exact-integer check
(`t11_151_1_measurements/numcheck5.out`, `numcheck6.out`, native OCaml on
Zarith big integers; no Python):

```
p              in<p=false c18=1 c16=0 c32=1 c24=1 d=0 m:true m1:true m3:true c40:true out:true rlt:false outlt:false
p+1            in<p=false c18=1 c16=0 c32=1 c24=1 d=0 m:true m1:true m3:true c40:true out:true rlt:false outlt:false
p-1            in<p=true  c18=1 c16=0 c32=1 c24=1 d=0 m:true m1:true m3:true c40:true out:true rlt:true outlt:true
2^255          in<p=true  c18=0 c16=0 c32=1 c24=0 d=1 m:true m1:true m3:true c40:true out:true rlt:true outlt:true
max            in<p=false c18=1 c16=1 c32=1 c24=1 d=0 m:false m1:false m3:false c40:true out:false rlt:false outlt:false
hi             in<p=false c18=1 c16=0 c32=1 c24=1 d=0 m:false m1:false m3:true c40:true out:false rlt:false outlt:true
```

and for the eight random 256-bit inputs (`rand1`–`rand8`) all lines read
`in<p=true c18=0 ... d=0 m:true m1:true m3:true c40:true out:true rlt:true
outlt:true`; the `numcheck6.out` step summary includes:

```
p-1      c18=1 c32=1 c24=1 d=0 c33=0 c27=0 c31=1 c23=0 c37=0 c40=0 c16=0
p-2      c18=1 c32=1 c24=1 d=0 c33=0 c27=0 c31=1 c23=0 c37=0 c40=0 c16=0
2^255    c18=0 c32=1 c24=0 d=1 c33=1 c27=0 c31=1 c23=0 c37=0 c40=1 c16=0
...
r1       in<p=true  d=0 c27=0 vv=rhs:true vv=rhs-B3c27:true vv-r-B5d=0
2^255    in<p=true  d=1 c27=0 vv=rhs:true vv=rhs-B3c27:true vv-r-B5d=0
```

Interpretation grounded in the quoted output: the overflow branch
(`c18 = 1`, `q` all ones via `csetm`, realised at `in = p-1`) preserves all
four step identities and `out < p`; inputs `p`, `p+1`, `max` do not satisfy
`in < p` and fail `out < p`, as expected — they are removed by the routine's
initial `csel` reduction before the first step (the kernel-side proof of that
initial reduction is part of the unclosed production route, not a separate
numeric claim).

## 7. ARM CMUL regression captures

Commands mirror §4.1/§4.2 of
`research/receipts/t11_150_1_shared_completion_and_partial_assignment_relationships.md`
with fresh workdirs under `.bench/t11_151_1_capture_cmul_*` and 4G caps after
`free -g` (`free_before_capture_arm_cmul_p256.txt`,
`free_before_capture_arm_cmul_p521.txt`).

ARM CMUL P256 (`capture_arm_cmul_p256.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_1_capture_cmul_p256/emitted.tactic bytes=930883 sha256=aafdeb7183bb68e1fcf09e335283ae655cd512bc4ed00298d49d73387ed940ee
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=440969286d3d2bb4c3611cf73412d23b08d8bf64deda87d6905e4a6d169f2706
===CLOSED===
cap.sh: group=3165 rc=0 sampled_group_peak_rss_kb=257452 max_process_vmhwm_kb=257452 elapsed_s=53.096
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"440969286d3d2bb4c3611cf73412d23b08d8bf64deda87d6905e4a6d169f2706","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1219708 max_process_vmhwm_kb=1203308 elapsed_s=96.673
```

ARM CMUL P521 (`capture_arm_cmul_p521.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_1_capture_cmul_p521/emitted.tactic bytes=930919 sha256=450dd91c4ca1d77bd68de27db92d8580afa6953909c565a0f3178a1b20a1c75f
CAPTURE_PROBLEM_ID=4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5
CAPTURE_ATTEMPT_ID=3c2f81e62c40151aefbc9363b576e01ffe813de8b5eefaf8a33a1896598d2436
===CLOSED===
cap.sh: group=3171 rc=0 sampled_group_peak_rss_kb=347704 max_process_vmhwm_kb=347704 elapsed_s=67.345
CAPTURE_OUTCOME={"outcome":"Residual","problem":"4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5","attempt":"3c2f81e62c40151aefbc9363b576e01ffe813de8b5eefaf8a33a1896598d2436","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1292096 max_process_vmhwm_kb=1209216 elapsed_s=111.032
```

Both emitted-tactic SHA-256 values are byte-identical to the T11.150.1
baseline (`aafdeb71…` for P256, `450dd91c…` for P521), confirming no tactic
regression.

## 8. Limitations and disclosure

- Kernel closure of `arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` was
  **not** achieved: the production run still fails closed with
  `FWD_SPLIT_LIMIT: refusing to split 35 residual binary atoms (limit 4)`
  (exact obstruction in §5).  Brief item 2 (step-wise, program-order
  construction of the four reduction steps with certified per-step mask,
  carry-difference and `out = 2^64*in - q*p (+p)`, `out < p` facts) and the
  production closure of the overflow / `in >= p` cases through that route
  remain unimplemented; the mask link lemma needed for the per-step mask rows
  is proved and tested, and the numeric overflow/`in >= p` facts are recorded
  in §6.
- The residual split count changed from 32 (T11.150.1 baseline) to 24
  (intermediate link state) to 35 (final state with tight subword bounds
  wired); no split limit was raised (`fwd_split_limit = 4`, asserted in the
  selftest).
- No official evaluator, refreeze, protected/sealed target access, or
  admission action was performed.
- Guard disclosure: an accidental no-op interpreter invocation (a bare
  `python3 --version` / `python3 - <<EOF` with no effect) occurred in an
  earlier session on this item; no build, test, edit or measurement used an
  interpreter and no `.py` file was touched.
- Repository publication is handled by the orchestrator.
