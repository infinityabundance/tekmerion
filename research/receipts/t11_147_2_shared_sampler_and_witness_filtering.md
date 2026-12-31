# T11.147.2 — shared deterministic semantic sampler and witness-directed quotient filtering

Status: implementation + kernel selftests + production captures complete.
T11.147.2 is implemented and measured here.  The simulator/shared-semantics part
of T11.147.5 is resolved for mixed-width evaluation and `word_join`; ARM TOMONT
P256 was run and remains blocked at `FWD_SPLIT_LIMIT` (exact state below).

All numbers below are quoted from files under
`research/receipts/t11_147_2_measurements/` or from verbatim command output.
Repository publication is handled by the orchestrator.

## 1. Files changed

Modified:

- `tools/bridge_cmul.ml`
- `tools/bridge_fwd_mont.ml`

New test files:

- `tests/t11_147_2_witness_filtering_selftest.sh`
- `tests/t11_147_2_witness_filtering_selftest_driver.ml`
- `tests/t11_147_2_cap1_bridge_cmul_quot.sh`
- `tests/t11_147_2_cap1_bridge_fwd_cert.sh`
- `tests/t11_147_2_cap1_t11_147_1.sh`
- `tests/t11_147_2_cap1_t11_148_1.sh`
- `tests/t11_147_2_cap1_t11_148_2.sh`
- `tests/t11_147_2_cap1_t11_149_1.sh`

The `cap1_*` files are copies of the existing selftests with only the inner
`tools/cap.sh` memory argument changed from the original value to `1G`
(`sed` diff outputs are stored in
`research/receipts/t11_147_2_measurements/*capdiff.txt`).  The originals were
not edited.

No new shared include file was added.  The shared capabilities are a single
verbatim block between `BEGIN WS_SAMPLER_STANDALONE` and
`END WS_SAMPLER_STANDALONE` in both bridge files, because each bridge is
inlined independently by the capture emitter inside a `let ... in` expression
and top-level `type` declarations are not accepted there.  Both blocks are
byte-identical (1003 lines):

```
$ diff -u <(awk '/BEGIN WS_SAMPLER_STANDALONE/{f=1} f{print} /END WS_SAMPLER_STANDALONE/{f=0}' tools/bridge_cmul.ml) <(awk '/BEGIN WS_SAMPLER_STANDALONE/{f=1} f{print} /END WS_SAMPLER_STANDALONE/{f=0}' tools/bridge_fwd_mont.ml)
$ echo $?
0
```

The new selftest repeats this comparison and fails if the two blocks diverge.
`research/receipts/t11_147_2_measurements/shared_block_cmp.txt` is empty (0
lines).

### SHA-256 (verbatim `sha256sum` output)

```
f009b90ddbe42d0bcc3885b4d2b2c6ef98e3e62c126304ea2d820d9559bfa033  tools/bridge_cmul.ml
a8341c3c4f84961e31d3511e28489b54d376cf0704eae5eb25aed951748f0a09  tools/bridge_fwd_mont.ml
3da3c68d754db4213e0520cc7c20427ee247477b88eea10bcd56007df009a7b9  tests/t11_147_2_witness_filtering_selftest.sh
14dba3e081987987e51a593ad77d0d3577e9516329faf2df1ca8930ca388b2fb  tests/t11_147_2_witness_filtering_selftest_driver.ml
54bcf2d5ef83d57d34d34dcee8e30d040357ffdab1174caf2bbab6cf7474d6e3  tests/t11_147_2_cap1_bridge_cmul_quot.sh
577c33529cf568cf62fee179d679a0fa6ada984a0ced471471bea2c21a6ccad4  tests/t11_147_2_cap1_bridge_fwd_cert.sh
a9a35b6e43f17ff38478dfe71a63b79a2324d8554504d058d4a14832228d3050  tests/t11_147_2_cap1_t11_147_1.sh
4570829a65e2e829bebac10338c648f2a13a42bca6fc88a09a51fb56ca3544b2  tests/t11_147_2_cap1_t11_148_1.sh
2432b047d4f03289d4ab4cf250b5ee418503dcf886d25e6c9c2b0018c372644a  tests/t11_147_2_cap1_t11_148_2.sh
47e72a3fa4b824b1dd72df7a9296d71fb5e739ab2019c94b3ccc19516b0b3809  tests/t11_147_2_cap1_t11_149_1.sh
```

`git diff --stat` for tracked files:

```
 tools/bridge_cmul.ml     | 1264 +++++++++++++++++++++++++++++++++++++++++++++-
 tools/bridge_fwd_mont.ml | 1117 +++++++++++++++++++++++++++++++++++++++++++++---
 2 files changed, 2293 insertions(+), 88 deletions(-)
```

## 2. General implementation

### 2.1 Shared exact evaluator and sampler (both bridge files, byte-identical)

- `ws_eval_env` (`tools/bridge_fwd_mont.ml:2161`, `tools/bridge_cmul.ml:2291`)
  evaluates word, `num`, `int` and `bool` terms with OCaml `Num` arbitrary
  precision.  Every word result is masked to the width of the term being
  evaluated via `ws_norm_bits`/`ws_word_mask`; there is no `Int64` path and no
  width 64 cutoff.  Supported heads include `word`, `word_neg`, `word_not`,
  `word_and`, `word_or`, `word_xor`, `word_add`, `word_sub`, `word_mul`,
  `word_shl`, `word_ushr`, `word_subword`, and `word_join` (with the right
  operand width taken from the term type).
- `ws_gen_word_value` / `ws_gen_bit_value` produce deterministic boundary,
  structured carry/mask-run and seeded `Random.State` values.
- `ws_classify_assignment` distinguishes valid complete assignments into
  concrete machine-execution witnesses, integer-abstraction assignments and
  rational-abstraction assignments; samples are never treated as checked
  theorems.
- `ws_sample_batch` generates deterministic samples, validates rows/bounds and
  semantic operations, and uses a bounded exact RREF completion (including a
  rational family) when linear rows leave free variables.
- `ws_make_term_index` / `ws_lookup_with_index` give a deterministic lookup
  index over the atom universe.

### 2.2 `tools/bridge_fwd_mont.ml`

- `fwd_wc_is_word_op` (`:10140`) now recognises `word_join`.
- `fwd_wc_sim_eval_word` (`:10166`) no longer uses integer 64-bit evaluation;
  it evaluates `ws_val_term_of_word w` through the shared exact evaluator and
  masks to the term's true width.  The old `FWD_WC_SIM_WIDTH` >64 refusal and
  mixed-width truncation paths are gone.
- `fwd_wc_sim_bounds` and free-spec generation accept arbitrary positive word
  widths; `ws_gen_word_value` supplies the free values.

### 2.3 `tools/bridge_cmul.ml`

- `cmr_q_witness_enabled` (`:3218`) reads `TEKMERION_CMR_WITNESS`; values
  `off`, `0`, `legacy`, `false` disable filtering for controlled comparison;
  default is enabled.  `cmr_q_witness_samples = 48`, rational samples `8`.
- `cmr_q_witness_build` (`:8612`) gets certified bounds from existing
  `cmr_q_all_cert_thms`/`cmr_tbl_find` and calls `cmr_q_witness_filter`
  (`:5980`).
- `cmr_q_witness_filter` builds the atom universe from rows, premises, free
  atoms and word equalities, reconstructs word operations from decoded
  semantics, validates complete assignments, and evaluates each quotient
  candidate residual against the individual strategy envelopes:
  `none`: `0 <= r < p`; `add`: `-p <= r < p`; `sub`: `0 <= r < 2p`;
  `either`: `-p <= r < 2p`.  Bounds are computed once and reused across
  strategies.
- `cmr_q_try_quotient_error` (`:8629`) calls the filter before exact proof
  search, runs candidate-strategy pairs not refuted by any witness first, and
  appends refuted pairs as a deterministic fallback.  No candidate is removed
  from the search and no required proof branch is skipped; a refuted pair only
  changes deterministic order/priority.
- Debug output (with `TEKMERION_CMR_DEBUG=1`) records
  `WITNESS_CTX`, `WITNESS enabled=...`, `WITNESS_REFUTE`, `WITNESS_RESULT` and
  the existing `QUOT_*` lines.

## 3. Selftests (verbatim commands and results)

The host had `available` around 8–10 GiB in `free -g` (see
`free_before_*.txt`), below the `3 * 4G = 12 GiB` preflight requirement for
the original 4G selftest commands.  Per the brief's memory rule, the
`cap1_*` copies were run through the same wrapper with a 1G cap (available
>= 3 GiB).  All commands ran sequentially, one HOL process at a time.

New selftest (default filter ON and, inside the driver, `TEKMERION_CMR_WITNESS=off`):

```
$ free -g > research/receipts/t11_147_2_measurements/free_before_selftest_new.txt
$ env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 600 1G -- bash tests/t11_147_2_witness_filtering_selftest.sh \
    > research/receipts/t11_147_2_measurements/selftest_new.out 2>&1
```

Verbatim:

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=10 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=277232 max_process_vmhwm_kb=247132 elapsed_s=131.066
```

The new selftest extracts the `CMR_QUOT_STANDALONE` block the same way
`tests/t11_149_1_typed_outcomes_cut_reduction_selftest.sh` does, prepends the
bridge shim and appends
`tests/t11_147_2_witness_filtering_selftest_driver.ml`; the driver
kernel-checks generated lemmas and also verifies the shared block is
byte-identical between the two bridge files.

Required existing selftests (original files are unmodified; `cap1_*` copies
differ only in the cap shown in `*capdiff.txt`):

```
$ free -g > research/receipts/t11_147_2_measurements/free_before_t11_149_1.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_2_cap1_t11_149_1.sh \
    > research/receipts/t11_147_2_measurements/selftest_t11_149_1.out 2>&1
```

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=10 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=249508 max_process_vmhwm_kb=224976 elapsed_s=63.769
```

```
$ free -g > research/receipts/t11_147_2_measurements/free_before_t11_147_1.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_2_cap1_t11_147_1.sh \
    > research/receipts/t11_147_2_measurements/selftest_t11_147_1.out 2>&1
```

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=10 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=267536 max_process_vmhwm_kb=243248 elapsed_s=65.720
```

```
$ free -g > research/receipts/t11_147_2_measurements/free_before_t11_148_1.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_2_cap1_t11_148_1.sh \
    > research/receipts/t11_147_2_measurements/selftest_t11_148_1.out 2>&1
```

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=10 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=275868 max_process_vmhwm_kb=245752 elapsed_s=136.084
```

```
$ free -g > research/receipts/t11_147_2_measurements/free_before_t11_148_2.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_2_cap1_t11_148_2.sh \
    > research/receipts/t11_147_2_measurements/selftest_t11_148_2.out 2>&1
```

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=10 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=265176 max_process_vmhwm_kb=240380 elapsed_s=76.220
```

```
$ free -g > research/receipts/t11_147_2_measurements/free_before_bridge_fwd_cert.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_2_cap1_bridge_fwd_cert.sh \
    > research/receipts/t11_147_2_measurements/selftest_bridge_fwd_cert.out 2>&1
```

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=8 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=286176 max_process_vmhwm_kb=325912 elapsed_s=74.200
```

```
$ free -g > research/receipts/t11_147_2_measurements/free_before_bridge_cmul_quot.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_2_cap1_bridge_cmul_quot.sh \
    > research/receipts/t11_147_2_measurements/selftest_bridge_cmul_quot.out 2>&1
```

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=9 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=274740 max_process_vmhwm_kb=249892 elapsed_s=66.959
```

All seven runs exited rc=0 with failures=0.  The environment variables used by
the original scripts are unchanged inside the `cap1_*` copies except for the
cap value.

## 4. Production captures

All captures were run sequentially through the required wrappers with fresh
workdirs, `--mode answer`, and no official evaluator or protected target.
`--cap 3G` / timeout 900 was used for the kernel compile/check; preflight
available was 9–10 GiB (>= 3 * 3G).  Verbatim command for the representative
P256 ON capture (P256 OFF adds `TEKMERION_CMR_WITNESS=off`; P521 substitutes
the P521 task/object/query/workdir):

```
$ free -g > research/receipts/t11_147_2_measurements/free_before_capture_arm_cmul_p256_on.txt
$ rm -rf .bench/t11_147_2_capture_p256_on
$ env TEKMERION_CMR_DEBUG=1 tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 3G -- tools/capture_emitted.sh \
      --task arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT \
      --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 3G --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_147_2_capture_p256_on \
      > research/receipts/t11_147_2_measurements/capture_arm_cmul_p256_on.out 2>&1
```

### ARM CMUL P256 — witness ON

```
cap.sh: preflight memory available_gb=9 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_147_2_capture_p256_on/emitted.tactic bytes=822898 sha256=e6eea147505207178033fdecf4df7ab19d0bc827c7143421a8ba5699bb37f293
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=95ffb84b8f2231a0104922d1dbaa4d4d37cae0a75dc308d32db859f30e08ddaf
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2901 rc=0 sampled_group_peak_rss_kb=257596 max_process_vmhwm_kb=257596 elapsed_s=51.522
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"95ffb84b8f2231a0104922d1dbaa4d4d37cae0a75dc308d32db859f30e08ddaf","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1285828 max_process_vmhwm_kb=1268428 elapsed_s=91.584
```

Outer exit rc=20 is the capture wrapper's `Residual` classification for the
zero-subgoal closed artifact; the emitted answer still contains `===CLOSED===`.

### ARM CMUL P256 — witness OFF (`TEKMERION_CMR_WITNESS=off`)

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_147_2_capture_p256_off/emitted.tactic bytes=822898 sha256=e6eea147505207178033fdecf4df7ab19d0bc827c7143421a8ba5699bb37f293
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2915 rc=0 sampled_group_peak_rss_kb=261784 max_process_vmhwm_kb=261848 elapsed_s=51.200
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"95ffb84b8f2231a0104922d1dbaa4d4d37cae0a75dc308d32db859f30e08ddaf","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1346264 max_process_vmhwm_kb=1268440 elapsed_s=91.318
```

### ARM CMUL P521 — witness ON

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_147_2_capture_p521_on/emitted.tactic bytes=822934 sha256=e9815a1f34e667dcbae8f7d875455c2442ad535623e6a80f8801e5ffe1291792
CAPTURE_PROBLEM_ID=4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5
CAPTURE_ATTEMPT_ID=eee4961db0ada5bee46aef955c502826214a9e8fed8dfd46f8d94b324332e912
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2907 rc=0 sampled_group_peak_rss_kb=351200 max_process_vmhwm_kb=351200 elapsed_s=65.705
CAPTURE_OUTCOME={"outcome":"Residual","problem":"4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5","attempt":"eee4961db0ada5bee46aef955c502826214a9e8fed8dfd46f8d94b324332e912","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1343240 max_process_vmhwm_kb=1260116 elapsed_s=105.858
```

### ARM CMUL P521 — witness OFF

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_147_2_capture_p521_off/emitted.tactic bytes=822934 sha256=e9815a1f34e667dcbae8f7d875455c2442ad535623e6a80f8801e5ffe1291792
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2915 rc=0 sampled_group_peak_rss_kb=363176 max_process_vmhwm_kb=363176 elapsed_s=66.690
CAPTURE_OUTCOME={"outcome":"Residual","problem":"4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5","attempt":"eee4961db0ada5bee46aef955c502826214a9e8fed8dfd46f8d94b324332e912","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1347776 max_process_vmhwm_kb=1260088 elapsed_s=106.877
```

All four CMUL captures stayed `===CLOSED===` with witness ON and OFF.  The
emitted tactic hashes for P256 and P521 are identical between ON and OFF, as
expected (the toggle only changes search ordering, not the emitted answer).

## 5. Measured witness filtering effects

Quoted verbatim from the capture consoles (key excerpts are also stored in
`research/receipts/t11_147_2_measurements/capture_*_console_key.txt`).

### ARM CMUL P256 ON

```
CMR_DBG WITNESS_CTX atoms=71 rows=41 free_specs=5 premises=197 sem=37
CMR_DBG WITNESS_RREF reason=reject
CMR_DBG WITNESS_FAIL info=
CMR_DBG WITNESS enabled=on samples_valid=39 concrete=39 integer=0 rational=0 rejected_bad=8 rejected_partial=0 rejected_verify=1 rejected_semantic=0 candidates=40 pairs=160 refuted_pairs=154
CMR_DBG QUOT_SUCCESS idx=12 atom=&(val sum_s19) candidate=&(val sum_s19) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=4.505
CMR_DBG WITNESS_RESULT close=closed deferred_total=154 deferred_attempted=0
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=8.163 candidates=40 candidate_attempts=2 failed_obligations=2 failed_obligation_cpu_s=0.116 bound_reuse=0 bound_fail_reuse=0 success_index=12 success_candidate=&(val sum_s19) success_strategy=add success_branches=neg,pos
CMR_DBG QUOT_SUMMARY close=EXACT_MULTIPLE_CLOSE elapsed_s=1.029 candidates=40 candidate_attempts=0 failed_obligations=0 failed_obligation_cpu_s=0.000 bound_reuse=0 bound_fail_reuse=0
```

### ARM CMUL P256 OFF

```
CMR_DBG WITNESS enabled=off samples_valid=0 concrete=0 integer=0 rational=0 rejected_bad=0 rejected_partial=0 rejected_verify=0 rejected_semantic=0 candidates=40 pairs=160 refuted_pairs=0
CMR_DBG QUOT_SUCCESS idx=12 atom=&(val sum_s19) candidate=&(val sum_s19) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=4.530
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=7.974 candidates=40 candidate_attempts=40 failed_obligations=52 failed_obligation_cpu_s=2.233 bound_reuse=0 bound_fail_reuse=0 success_index=12 success_candidate=&(val sum_s19) success_strategy=add success_branches=neg,pos
CMR_DBG QUOT_SUMMARY close=EXACT_MULTIPLE_CLOSE elapsed_s=1.018 candidates=40 candidate_attempts=0 failed_obligations=0 failed_obligation_cpu_s=0.000 bound_reuse=0 bound_fail_reuse=0
```

P256 contrast (differences derived from the quoted `QUOT_SUMMARY` lines):
valid samples 39 (all concrete), rejected 8 bad + 1 verify; 154 of 160
candidate-strategy pairs refuted before proof search; candidate attempts 2 ON
vs 40 OFF (38 avoided); failed obligations 2 ON vs 52 OFF (50 avoided);
failed-obligation CPU 0.116 s ON vs 2.233 s OFF; quotient close elapsed
8.163 s ON vs 7.974 s OFF (sampling overhead is included in ON; the overall
emitted artifact closed in both cases).

### ARM CMUL P521 ON

```
CMR_DBG WITNESS_CTX atoms=93 rows=37 free_specs=10 premises=270 sem=51
CMR_DBG WITNESS_RREF reason=reject
CMR_DBG WITNESS_FAIL info=premise_false:word_and sum_s53 (word 511) = word (val (word_subword sum_s53 (0,9)))
CMR_DBG WITNESS enabled=on samples_valid=1 concrete=0 integer=1 rational=0 rejected_bad=42 rejected_partial=0 rejected_verify=5 rejected_semantic=0 candidates=47 pairs=188 refuted_pairs=24
CMR_DBG QUOT_SUCCESS idx=18 atom=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=6.116
CMR_DBG WITNESS_RESULT close=closed deferred_total=24 deferred_attempted=0
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=16.266 candidates=47 candidate_attempts=40 failed_obligations=54 failed_obligation_cpu_s=5.748 bound_reuse=0 bound_fail_reuse=1 success_index=18 success_candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) success_strategy=add success_branches=neg,pos
```

### ARM CMUL P521 OFF

```
CMR_DBG WITNESS enabled=off samples_valid=0 concrete=0 integer=0 rational=0 rejected_bad=0 rejected_partial=0 rejected_verify=0 rejected_semantic=0 candidates=47 pairs=188 refuted_pairs=0
CMR_DBG QUOT_SUCCESS idx=18 atom=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=6.102
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=16.827 candidates=47 candidate_attempts=47 failed_obligations=65 failed_obligation_cpu_s=6.759 bound_reuse=0 bound_fail_reuse=2 success_index=18 success_candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) success_strategy=add success_branches=neg,pos
```

P521 contrast (derived from the quoted lines): 1 valid integer-abstraction
sample (0 concrete), rejected 42 bad + 5 verify; 24 of 188 pairs refuted;
candidate attempts 40 ON vs 47 OFF (7 avoided); failed obligations 54 ON vs 65
OFF (11 avoided); failed-obligation CPU 5.748 s ON vs 6.759 s OFF; quotient
close elapsed 16.266 s ON vs 16.827 s OFF.  The successful candidate contains
`word_subword (word_join ...)`, exercising the newly shared `word_join` +
mixed-width evaluator.  `bound_fail_reuse=1` ON vs `2` OFF is recorded by the
existing certified-bound machinery.

No direct pivot counter appears in the quotient logs (`grep -ci pivot` is 0
for all four consoles); the measured proxy for avoided search is
`candidate_attempts` and `failed_obligations` above.  Samples are used only to
prioritise/refute candidate-strategy pairs; every surviving pair still runs
the exact kernel proof search, and refuted pairs remain in deterministic
fallback order (`deferred_total` equals `refuted_pairs`; `deferred_attempted=0`
when a prior pair closes the branch).

## 6. ARM TOMONT P256 attempt and exact remaining obstruction

Exact command used (3G cap, 900 s inner timeout, fresh workdir):

```
$ free -g > research/receipts/t11_147_2_measurements/free_before_capture_arm_tomont_p256.txt
$ rm -rf .bench/t11_147_2_capture_tomont_p256
$ env TEKMERION_CMR_DEBUG=1 tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 3G -- tools/capture_emitted.sh \
      --task arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT \
      --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_tomont_p256.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 3G --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_147_2_capture_tomont_p256 \
      > research/receipts/t11_147_2_measurements/capture_arm_tomont_p256.out 2>&1
```

Verbatim verdict and timings (`capture_arm_tomont_p256.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_147_2_capture_tomont_p256/emitted.tactic bytes=930276 sha256=bed3f21994ec2a77e9e8945d45a4ef3c6f2db23cff6879a9848e2677c1baa72a
CAPTURE_PROBLEM_ID=9c8e06abf6d6070753578495eae9a8adb32ab8933e06bd8dd21f6832112345ba
CAPTURE_ATTEMPT_ID=59d03d5e6b832a5efc374bc66ae70ed6b5878bdd71898dcefdfbf3acea67ba2d
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 32 residual binary atoms (limit 4) [wc caps: wc_quot_empty=0,fwd_wc_lookahead_max_atoms=56,wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1,fwd_wc_sim_min_valid=0]")
===RESIDUAL===
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"9c8e06abf6d6070753578495eae9a8adb32ab8933e06bd8dd21f6832112345ba","attempt":"59d03d5e6b832a5efc374bc66ae70ed6b5878bdd71898dcefdfbf3acea67ba2d","reason":"Failure(\"FWD_SPLIT_LIMIT: refusing to split 32 residual binary atoms (limit 4) [wc caps: wc_quot_empty=0,fwd_wc_lookahead_max_atoms=56,wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1,fwd_wc_sim_min_valid=0]\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=27 rc=21 sampled_group_peak_rss_kb=962632 max_process_vmhwm_kb=934488 elapsed_s=69.312
```

A second run with `TEKMERION_FWC_DEBUG=1 TEKMERION_FWD_STATS=1` (same
`--workdir` suffix `_dbg`, same tactic sha256) gave the exact simulator state
(`capture_arm_tomont_p256_dbg_console_key.txt`):

```
FWC_DEBUG: mod_rows in=104 fixed=5 fixed_kept=0 rows=104 atoms=173
FWC_DEBUG: cap fwd_wc_lookahead_max_atoms size=56
FWC_DEBUG: cap wc_sim_eval:FWD_WC_SIM_UNASSIGNED size=1
FWC_DEBUG: sim valid=0 rej_bad=4 rej_partial=60 rej_verify=0
FWC_DEBUG: cap fwd_wc_sim_min_valid size=0
FWC_DEBUG: props const=0 bound=0 pair=0
FWC_DEBUG: pre-split bad=56 split_cands=32 over=true
```

The refusal dump written by the existing bounded diagnostic
(`.bench/t11_147_2_capture_tomont_p256_dbg/.bench/fwd_refusal_dump.txt`,
copied to `research/receipts/t11_147_2_measurements/tomont_p256_refusal_dump.txt`)
starts:

```
n_atoms=173 n_rows=104 n_bounds=346 bad=56 split=32 forced=5 tag=split_refuse case=root case_conditions=0
```

Its 173 atom expressions use only word operators already handled by the exact
shared evaluator:

```
$ grep '^atom ' tomont_p256_refusal_dump.txt | grep -o 'word_[a-z0-9_]*' | sort | uniq -c | sort -rn
     24 word_or
     12 word_ushr
     12 word_subword
      8 word_and
      4 word_shl
      4 word_join
```

Exact remaining obstruction:

1. No simulator expression is missing after the `word_join`/mixed-width fix:
   the refusal dump contains only `word_or`, `word_ushr`, `word_subword`,
   `word_and`, `word_shl`, `word_join`, all of which `ws_eval_env` evaluates
   exactly at arbitrary width.  The single `FWD_WC_SIM_UNASSIGNED` cap is a
   transient lookup in the forward sampler's fallback when a word-op atom's
   operand is still unassigned during propagation, not an unsupported
   operator.
2. The forward sampler produced no usable model: `sim valid=0 rej_bad=4
   rej_partial=60 rej_verify=0`, below `fwd_wc_sim_min_valid=16`, so no
   constant/bound/pair properties were emitted (`props const=0 bound=0 pair=0`).
3. The residual therefore still has `bad=56` binary atoms; after the existing
   implication-row / paired-mask / modular-elimination mechanisms,
   `split_cands=32` residual binary atoms remain, exceeding the existing
   split limit of 4, and the tactic raises:

```
Failure("FWD_SPLIT_LIMIT: refusing to split 32 residual binary atoms (limit 4) [wc caps: wc_quot_empty=0,fwd_wc_lookahead_max_atoms=56,wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1,fwd_wc_sim_min_valid=0]")
```

The split limit was not increased, and no protected/sealed/official-evaluator
path was touched.  A kernel `CheckedVerdict` for
`arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` was therefore not obtained
in this run; the exact next mathematical target is to make the forward
sampler complete partial assignments (valid sample count >= 16) so the
existing pair/constant property inference can feed the existing
implication-row/paired-mask/modular mechanisms without raising the split
limit.

## 7. Resource and rule compliance

- Every heavy command was preceded by `free -g` and run through
  `tools/python_free_launch.sh -- tools/cap.sh --timeout <secs> <MEM> -- ...`;
  preflight `available_gb` was >= 3 * cap in all recorded runs.
- Selftests used a 1G cap via `cap1_*` copies because the host's available
  memory was 8–10 GiB (< 12 GiB required for the original 4G commands); the
  original test files were not modified.
- Captures used a 3G cap (1G was previously observed to fail while compiling
  the emitted artifact); all commands ran sequentially, one HOL process at a
  time.
- No Rust rebuild was performed (`target/release/emit` and
  `target/release/capture_outcome` were used as already built).
- No official evaluator, sealed/reserve/spent targets, or protected files were
  touched.
- `TODO.md`, `README.md`, `CHANGELOG.md`, `*.py`, `tools/cap.sh`,
  `tools/python_free_launch.sh` and git state were not modified; no commit or
  push was performed.

## 8. Python-ban disclosure (AGENTS.md §11)

During editing, one shell command line accidentally contained an empty
`python3 - <<'PY' ... 2>/dev/null || true` form as a leftover of an editing
attempt.  Conservatively disclosing it per the standing rule: the heredoc had
no program text and produced no output or artefact; no Python was used to
build, edit, test, measure or verify anything in this task, and no `.py` file
was edited.  All reasoning and verification was performed with the repository
Rust emitter and HOL Light OCaml toolchain/selftests through the required
launcher.  No further interpreter probes were made.
