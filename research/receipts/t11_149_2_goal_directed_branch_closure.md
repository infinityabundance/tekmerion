# T11.149.2 — Bounded goal-directed branch construction

Status: implementation + kernel selftests + controlled development captures complete.

All numbers below are quoted from files under `research/receipts/t11_149_2_measurements/`
or from verbatim command output. Repository publication, TODO/README/CHANGELOG
updates and the frozen-manifest refreeze are handled by the orchestrator.

## 1. Files changed

Modified:

- `tools/bridge_cmul.ml`

New files:

- `tests/t11_149_2_goal_directed_branch_selftest.sh`
- `tests/t11_149_2_goal_directed_branch_selftest_driver.ml`
- `tests/t11_149_2_cap1_bridge_cmul_quot.sh`
- `tests/t11_149_2_cap1_bridge_fwd_cert.sh`
- `tests/t11_149_2_cap1_t11_147_1.sh`
- `tests/t11_149_2_cap1_t11_148_1.sh`
- `tests/t11_149_2_cap1_t11_148_2.sh`
- `tests/t11_149_2_cap1_t11_149_1.sh`
- `research/receipts/t11_149_2_goal_directed_branch_closure.md`
- `research/receipts/t11_149_2_measurements/**`

The `cap1_*` files are copies of the existing selftests with only the inner
`tools/cap.sh` memory argument changed to `1G` (verified by `diff`: the only
difference in each file is the `4G`/`2G` -> `1G` line); the originals were not
edited. `tools/bridge_fwd_mont.ml` was not modified.

### SHA-256 (verbatim `sha256sum` output, `sha256_sources.txt`)

```
8d461067b31e8e4d10891f604e3c92b25ddd2e2941f9939717a442b598627586  tools/bridge_cmul.ml
6b326ffdeb85457b1252182e22e6db956eb6eb2df383d641026aa23841a310d4  tests/t11_149_2_goal_directed_branch_selftest.sh
e42aaf17d07984c74766a0fd80fc0b9c6d49f80a608722866269347c0a9edf11  tests/t11_149_2_goal_directed_branch_selftest_driver.ml
54bcf2d5ef83d57d34d34dcee8e30d040357ffdab1174caf2bbab6cf7474d6e3  tests/t11_149_2_cap1_bridge_cmul_quot.sh
577c33529cf568cf62fee179d679a0fa6ada984a0ced471471bea2c21a6ccad4  tests/t11_149_2_cap1_bridge_fwd_cert.sh
a9a35b6e43f17ff38478dfe71a63b79a2324d8554504d058d4a14832228d3050  tests/t11_149_2_cap1_t11_147_1.sh
4570829a65e2e829bebac10338c648f2a13a42bca6fc88a09a51fb56ca3544b2  tests/t11_149_2_cap1_t11_148_1.sh
2432b047d4f03289d4ab4cf250b5ee418503dcf886d25e6c9c2b0018c372644a  tests/t11_149_2_cap1_t11_148_2.sh
47e72a3fa4b824b1dd72df7a9296d71fb5e739ab2019c94b3ccc19516b0b3809  tests/t11_149_2_cap1_t11_149_1.sh
```

`git diff --stat` for the tracked file:

```
 tools/bridge_cmul.ml | 405 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-----------
 1 file changed, 343 insertions(+), 62 deletions(-)
```

## 2. Implementation

### 2.1 Bounded goal-directed branch driver (`CMR_QUOT_STANDALONE`)

New definitions inside the standalone block (before `cmr_q_try_quotient_error`):

- `cmr_q_goal_enabled_of_string`, `cmr_q_goal_env_string`, `cmr_q_goal_enabled`,
  `cmr_q_goal_name`: deterministic toggle. `TEKMERION_CMR_GOALDIRECT` is read
  first, then `TEKMERION_CMR_GOAL`; the values `legacy`/`off`/`0`/`false`
  disable the goal-directed path, everything else (default `ondemand`) enables
  it. **Recorded default: ON (`ondemand`).** Justification from measurements:
  both targets remain `===CLOSED===` with identical emitted tactic SHA-256 and
  the same outcome ON vs OFF; P521 is faster; P256 closes through the preserved
  legacy fallback with a small measured overhead (section 4).
- `cmr_q_goal_force_cap = 8` and `cmr_q_goal_closure_cap = 4`: deterministic
  resource caps on endpoint forcing queries and closure attempts.
- `cmr_q_goal_order_bad`: deterministic order of residual-bad atoms: atoms with
  a complete bound table entry first, by bound width `hi - lo`, then by the
  caller's deterministic `atoms_all` index. No task, modulus, register or atom
  name is mentioned.
- `cmr_q_goal_endpoint_values`: endpoint candidate values from the entered
  bound table (deduplicated, lower then upper).
- `cmr_q_goal_add_forced`: linearises a kernel equality theorem via the existing
  `cmr_q_lf_row_of_thm`; rejects non-linearisable equalities.
- `cmr_q_goal_tbl_set_eq`: installs exact lower/upper bounds at value `v` using
  the existing `cmr_q_mp_prove_with` + `cmr_q_default_prove_imps` prover over the
  derived equality theorem. Every installed bound is a kernel theorem.
- `cmr_q_goal_branch_drive`: opaque-state driver with callbacks. First tries the
  caller's kernel closure on the entered branch context (`CLOSED_INITIAL`,
  zero forcing queries). If not closed, selects the ordered residual-bad atom,
  queries its endpoint values through the callback (each query is a kernel
  `cmr_q_prove_all` theorem attempt), kernel-installs the derived equality and
  bounds, and retries closure (`CLOSED_DERIVED`). Stops deterministically at
  `max_force` or `max_closures` and returns `FALLBACK` with no theorem.
- Debug-gated attribution counters (`cmr_q_attr_*`, `cmr_q_timed_acc`,
  `cmr_q_dbg_attrib`) emit `QUOT_ATTRIB ...` and `GOAL_BRANCH ...` only when
  `cmr_dbg_enabled` is set; default runs emit and measure nothing.

### 2.2 Production wiring

`branch_for` inside `cmr_q_try_quotient_error` now branches as:

1. `no_branch_ctx` (no assumptions / extra facts): unchanged — no branch
   forcing, progress applied then closure/split as before.
2. `TEKMERION_CMR_GOALDIRECT=off` (or `TEKMERION_CMR_GOAL=legacy`): the exact
   previous route: `cmr_q_branch_force ... 80`, then progress application, then
   `finish_branch`/contradiction, then split.
3. Goal-directed default: save `prog_ref`, apply progress to the entered branch
   context, run `cmr_q_goal_branch_drive` with `target_atoms` = residual-bad
   atoms not already forced, `prove_eq` = kernel `cmr_q_prove_all` on
   `a = lit v`, `add_forced` = `cmr_q_goal_add_forced` + `cmr_q_goal_tbl_set_eq`
   + progress application, `try_close` = existing `finish_branch` /
   contradiction prover. On `CLOSED_INITIAL`/`CLOSED_DERIVED` the kernel closure
   theorem is returned. On `FALLBACK`, `prog_ref` is restored to its pre-goal
   snapshot and the unchanged legacy `cmr_q_branch_force ... 80` route runs from
   the original branch state, followed by progress application and closure.

Every fact consumed by the final closure is an existing kernel theorem: derived
endpoint equalities come from `cmr_q_prove_all`, installed bounds from
`cmr_q_mp_prove_with`, and execution is always decided by the existing
`finish_branch` / `cmr_q_prove_all ... F` kernel provers. All T11.146–T11.149
features (mask-run/feedback machinery, witness filtering
`TEKMERION_CMR_WITNESS`, progress retention/exchange
`TEKMERION_CMR_RETAIN`/`TEKMERION_CMR_EXCHANGE`, shared `WS_SAMPLER_STANDALONE`,
equality elimination, typed outcomes, `TEKMERION_CMR_ORDER=legacy`) are
preserved.

### 2.3 Validation issues found and fixed during this session

- The first selftest run failed under HOL Light's camlp5 syntax because
  `_`-prefixed pattern identifiers (e.g. `_a`, `_st`, `_extra`) are rejected as
  unbound constructors. The production helper now uses wildcard `_` and the
  driver uses ordinary names.
- The first capture compile failed with a type error because the goal state
  tuple `(rows, extra, tbl, forced)` was destructured as
  `(extra_b, rows_c, tbl_c, forced_c)`. Fixed to
  `let (rows_c, extra_b, tbl_c, forced_c) = st in`; the subsequent captures
  compile and close.

## 3. Kernel selftests

New selftest: the shell script extracts the `BEGIN/END CMR_QUOT_STANDALONE`
block verbatim, prepends `tests/bridge_cmul_cert_shim.ml`, appends
`tests/t11_149_2_goal_directed_branch_selftest_driver.ml`, and runs twice
(default goal-directed mode and `TEKMERION_CMR_GOALDIRECT=off`). The driver
kernel-checks: closure-first with zero forcing queries; targeted residual
derivation after one endpoint query with kernel-checked derived equality,
bounds, and closure theorem; equality of the final theorem form with the
existing route; `FALLBACK` with no theorem when closure cannot be reached, and
that the legacy route reproduces the kernel-checked result from the same
context; deterministic forcing/closure caps and replay determinism; that no
unverified fact is consumed (all derived theorems carry a kernel stamp and
hypotheses are a subset of the branch assumptions); and the
`TEKMERION_CMR_GOALDIRECT`/`TEKMERION_CMR_GOAL` toggle behaviour.

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_selftest_new.txt
$ env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_149_2_goal_directed_branch_selftest.sh \
    > research/receipts/t11_149_2_measurements/selftest_new.out 2>&1
```

Verbatim (`selftest_new.out`):

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=96 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=61 failures=0 #   source_checks=23 kernel_checks=38)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=277860 max_process_vmhwm_kb=250436 elapsed_s=132.462
```

### 3.1 Existing selftests (all run sequentially, one HOL process at a time)

These runs used the final standalone-block content (they were run after the
toggle-alias addition; the only later edit was the one-line tuple destructure
fix outside every `BEGIN/END *_STANDALONE` block, which the extracted blocks do
not contain).

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_t11_147_4.txt
$ env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_4_progress_retention_selftest.sh \
    > research/receipts/t11_149_2_measurements/selftest_t11_147_4.out 2>&1
```

```
cap.sh: preflight memory available_gb=101 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=282168 max_process_vmhwm_kb=254232 elapsed_s=132.289
```

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_t11_147_2.txt
$ env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_2_witness_filtering_selftest.sh \
    > research/receipts/t11_149_2_measurements/selftest_t11_147_2.out 2>&1
```

```
cap.sh: preflight memory available_gb=101 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=279948 max_process_vmhwm_kb=251868 elapsed_s=131.644
```

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_t11_149_1.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_149_2_cap1_t11_149_1.sh \
    > research/receipts/t11_149_2_measurements/selftest_t11_149_1.out 2>&1
```

```
cap.sh: preflight memory available_gb=101 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=259996 max_process_vmhwm_kb=236768 elapsed_s=63.454
```

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_t11_147_1.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_149_2_cap1_t11_147_1.sh \
    > research/receipts/t11_149_2_measurements/selftest_t11_147_1.out 2>&1
```

```
cap.sh: preflight memory available_gb=101 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=271276 max_process_vmhwm_kb=247960 elapsed_s=65.659
```

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_t11_148_1.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_149_2_cap1_t11_148_1.sh \
    > research/receipts/t11_149_2_measurements/selftest_t11_148_1.out 2>&1
```

```
cap.sh: preflight memory available_gb=101 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=279612 max_process_vmhwm_kb=247808 elapsed_s=130.966
```

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_t11_148_2.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_149_2_cap1_t11_148_2.sh \
    > research/receipts/t11_149_2_measurements/selftest_t11_148_2.out 2>&1
```

```
cap.sh: preflight memory available_gb=101 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=259264 max_process_vmhwm_kb=236184 elapsed_s=63.542
```

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_bridge_fwd_cert.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_149_2_cap1_bridge_fwd_cert.sh \
    > research/receipts/t11_149_2_measurements/selftest_bridge_fwd_cert.out 2>&1
```

```
cap.sh: preflight memory available_gb=101 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=337772 max_process_vmhwm_kb=326824 elapsed_s=73.249
```

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_bridge_cmul_quot.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_149_2_cap1_bridge_cmul_quot.sh \
    > research/receipts/t11_149_2_measurements/selftest_bridge_cmul_quot.out 2>&1
```

```
cap.sh: preflight memory available_gb=101 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=280688 max_process_vmhwm_kb=257548 elapsed_s=67.581
```

## 4. Controlled development captures (ARM CMUL P256 and P521)

All four captures were run sequentially, one at a time, debug-enabled
(`TEKMERION_CMR_DEBUG=1`), using the same capture wrapper, object files and
query files as receipts `t11_147_2` / `t11_147_3_4`, with a 2G cap
(`available_gb` 100/100/100/98, satisfying the 3x rule). ON = default
(`TEKMERION_CMR_GOALDIRECT` unset); OFF = `TEKMERION_CMR_GOALDIRECT=off`.

### 4.1 ARM CMUL P256 ON

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_capture_p256_on.txt
$ rm -rf .bench/t11_149_2_capture_p256_on
$ env TEKMERION_CMR_DEBUG=1 tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 2G -- tools/capture_emitted.sh \
      --task arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT \
      --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 2G --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_149_2_capture_p256_on \
      > research/receipts/t11_149_2_measurements/capture_arm_cmul_p256_on.out 2>&1
```

Verbatim (`capture_arm_cmul_p256_on.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_2_capture_p256_on/emitted.tactic bytes=887016 sha256=b4a390919f30c2f930b4c45cfff7507dd76956451f2c4d25aa06b31a0a674c56
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=f68b7dcafa8477786c382c56c87d3099668c5987f38b1511a407a2992bf4dcf7
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3023 rc=0 sampled_group_peak_rss_kb=260612 max_process_vmhwm_kb=260612 elapsed_s=52.078
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"f68b7dcafa8477786c382c56c87d3099668c5987f38b1511a407a2992bf4dcf7","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1166148 max_process_vmhwm_kb=1149788 elapsed_s=93.515
```

Console key lines (`capture_p256_on_console_key.txt`; BRANCH_CLOSE count = 2):

```
CMR_DBG GOAL_BRANCH tag=neg mode=ondemand status=FALLBACK closures=1 queries=2 elapsed_s=0.135
CMR_DBG BRANCH_CLOSE atom=&(val sum_s19) strategy=add branch=neg reason=FINISH_BRANCH
CMR_DBG GOAL_BRANCH tag=pos mode=ondemand status=FALLBACK closures=1 queries=2 elapsed_s=0.139
CMR_DBG BRANCH_CLOSE atom=&(val sum_s19) strategy=add branch=pos reason=FINISH_BRANCH
CMR_DBG QUOT_SUCCESS idx=12 atom=&(val sum_s19) candidate=&(val sum_s19) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=4.892
CMR_DBG QUOT_ATTRIB strategy=add elapsed_s=4.892 goal_mode=ondemand branch_force_s=4.383 goal_drive_s=0.274 closure_s=0.345 endpoint_query_s=4.351 branch_contexts=2 repeated_contexts=0 endpoint_queries=115 goal_calls=2 goal_initial=0 goal_derived=0 goal_fallbacks=2
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=8.692 candidates=40 candidate_attempts=2 failed_obligations=2 failed_obligation_cpu_s=0.115 bound_reuse=0 bound_fail_reuse=0 success_index=12 success_candidate=&(val sum_s19) success_strategy=add success_branches=neg,pos
```

### 4.2 ARM CMUL P256 OFF (`TEKMERION_CMR_GOALDIRECT=off`)

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_capture_p256_off.txt
$ rm -rf .bench/t11_149_2_capture_p256_off
$ env TEKMERION_CMR_DEBUG=1 TEKMERION_CMR_GOALDIRECT=off \
    tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 2G -- tools/capture_emitted.sh \
      --task arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT \
      --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 2G --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_149_2_capture_p256_off \
      > research/receipts/t11_149_2_measurements/capture_arm_cmul_p256_off.out 2>&1
```

Verbatim (`capture_arm_cmul_p256_off.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_2_capture_p256_off/emitted.tactic bytes=887016 sha256=b4a390919f30c2f930b4c45cfff7507dd76956451f2c4d25aa06b31a0a674c56
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=f68b7dcafa8477786c382c56c87d3099668c5987f38b1511a407a2992bf4dcf7
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3023 rc=0 sampled_group_peak_rss_kb=260732 max_process_vmhwm_kb=260732 elapsed_s=51.987
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"f68b7dcafa8477786c382c56c87d3099668c5987f38b1511a407a2992bf4dcf7","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1168112 max_process_vmhwm_kb=1151708 elapsed_s=93.362
```

Console key lines (`capture_p256_off_console_key.txt`; BRANCH_CLOSE count = 2):

```
CMR_DBG BRANCH_CLOSE atom=&(val sum_s19) strategy=add branch=neg reason=FINISH_BRANCH
CMR_DBG BRANCH_CLOSE atom=&(val sum_s19) strategy=add branch=pos reason=FINISH_BRANCH
CMR_DBG QUOT_SUCCESS idx=12 atom=&(val sum_s19) candidate=&(val sum_s19) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=4.620
CMR_DBG QUOT_ATTRIB strategy=add elapsed_s=4.620 goal_mode=legacy branch_force_s=4.259 goal_drive_s=0.000 closure_s=0.206 endpoint_query_s=4.227 branch_contexts=2 repeated_contexts=0 endpoint_queries=111 goal_calls=0 goal_initial=0 goal_derived=0 goal_fallbacks=0
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=8.529 candidates=40 candidate_attempts=2 failed_obligations=2 failed_obligation_cpu_s=0.116 bound_reuse=0 bound_fail_reuse=0 success_index=12 success_candidate=&(val sum_s19) success_strategy=add success_branches=neg,pos
```

### 4.3 ARM CMUL P521 ON

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_capture_p521_on.txt
$ rm -rf .bench/t11_149_2_capture_p521_on
$ env TEKMERION_CMR_DEBUG=1 tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 2G -- tools/capture_emitted.sh \
      --task arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT \
      --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p521/bignum_cmul_p521.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 2G --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_149_2_capture_p521_on \
      > research/receipts/t11_149_2_measurements/capture_arm_cmul_p521_on.out 2>&1
```

Verbatim (`capture_arm_cmul_p521_on.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_2_capture_p521_on/emitted.tactic bytes=887052 sha256=a2cdb4e4798375097d15c2cad1747d388259e6e1d510ce1ad59a9dce3bfe15b1
CAPTURE_PROBLEM_ID=4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5
CAPTURE_ATTEMPT_ID=9c7c6fc42ca34e5e7274f8316fb8a315c4bb6f2c38f90fc07ebd18e33e9e7d62
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3033 rc=0 sampled_group_peak_rss_kb=343912 max_process_vmhwm_kb=343912 elapsed_s=66.419
CAPTURE_OUTCOME={"outcome":"Residual","problem":"4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5","attempt":"9c7c6fc42ca34e5e7274f8316fb8a315c4bb6f2c38f90fc07ebd18e33e9e7d62","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1192708 max_process_vmhwm_kb=1146800 elapsed_s=108.136
```

Console key lines (`capture_p521_on_console_key.txt`; BRANCH_CLOSE count = 2):

```
CMR_DBG GOAL_BRANCH tag=neg mode=ondemand status=CLOSED_DERIVED closures=3 queries=2 elapsed_s=1.236
CMR_DBG BRANCH_CLOSE atom=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) strategy=add branch=neg reason=FINISH_BRANCH
CMR_DBG GOAL_BRANCH tag=pos mode=ondemand status=CLOSED_DERIVED closures=3 queries=4 elapsed_s=2.183
CMR_DBG BRANCH_CLOSE atom=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) strategy=add branch=pos reason=FINISH_BRANCH
CMR_DBG QUOT_SUCCESS idx=18 atom=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=3.957
CMR_DBG QUOT_ATTRIB strategy=add elapsed_s=3.957 goal_mode=ondemand branch_force_s=1.278 goal_drive_s=3.419 closure_s=2.141 endpoint_query_s=1.016 branch_contexts=2 repeated_contexts=0 endpoint_queries=6 goal_calls=2 goal_initial=0 goal_derived=2 goal_fallbacks=0
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=16.994 candidates=48 candidate_attempts=41 failed_obligations=55 failed_obligation_cpu_s=8.137 bound_reuse=0 bound_fail_reuse=1 success_index=18 success_candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) success_strategy=add success_branches=neg,pos
```

### 4.4 ARM CMUL P521 OFF (`TEKMERION_CMR_GOALDIRECT=off`)

```
$ free -g > research/receipts/t11_149_2_measurements/free_before_capture_p521_off.txt
$ rm -rf .bench/t11_149_2_capture_p521_off
$ env TEKMERION_CMR_DEBUG=1 TEKMERION_CMR_GOALDIRECT=off \
    tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 2G -- tools/capture_emitted.sh \
      --task arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT \
      --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p521/bignum_cmul_p521.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 2G --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_149_2_capture_p521_off \
      > research/receipts/t11_149_2_measurements/capture_arm_cmul_p521_off.out 2>&1
```

Verbatim (`capture_arm_cmul_p521_off.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_2_capture_p521_off/emitted.tactic bytes=887052 sha256=a2cdb4e4798375097d15c2cad1747d388259e6e1d510ce1ad59a9dce3bfe15b1
CAPTURE_PROBLEM_ID=4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5
CAPTURE_ATTEMPT_ID=9c7c6fc42ca34e5e7274f8316fb8a315c4bb6f2c38f90fc07ebd18e33e9e7d62
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3057 rc=0 sampled_group_peak_rss_kb=474164 max_process_vmhwm_kb=474164 elapsed_s=71.296
CAPTURE_OUTCOME={"outcome":"Residual","problem":"4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5","attempt":"9c7c6fc42ca34e5e7274f8316fb8a315c4bb6f2c38f90fc07ebd18e33e9e7d62","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1179952 max_process_vmhwm_kb=1146756 elapsed_s=113.101
```

Console key lines (`capture_p521_off_console_key.txt`; BRANCH_CLOSE count = 2):

```
CMR_DBG BRANCH_CLOSE atom=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) strategy=add branch=neg reason=FINISH_BRANCH
CMR_DBG BRANCH_CLOSE atom=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) strategy=add branch=pos reason=FINISH_BRANCH
CMR_DBG QUOT_SUCCESS idx=18 atom=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=8.845
CMR_DBG QUOT_ATTRIB strategy=add elapsed_s=8.845 goal_mode=legacy branch_force_s=4.878 goal_drive_s=0.000 closure_s=3.306 endpoint_query_s=4.848 branch_contexts=2 repeated_contexts=0 endpoint_queries=55 goal_calls=0 goal_initial=0 goal_derived=0 goal_fallbacks=0
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=21.929 candidates=48 candidate_attempts=41 failed_obligations=55 failed_obligation_cpu_s=8.149 bound_reuse=0 bound_fail_reuse=1 success_index=18 success_candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) success_strategy=add success_branches=neg,pos
```

### 4.5 ON vs OFF comparison (quoted values above; differences derived)

| target | emitted tactic sha256 | verdict | inner elapsed ON (s) | inner elapsed OFF (s) | QUOT_SUCCESS elapsed ON (s) | OFF (s) | endpoint queries ON | OFF | BRANCH_CLOSE ON/OFF | goal-directed outcome |
|---|---|---|---|---|---|---|---|---|---|---|
| P256 | `b4a39091…` (identical ON/OFF) | `===CLOSED===` both | 52.078 | 51.987 | 4.892 | 4.620 | 115 | 111 | 2 / 2 | `FALLBACK` both branches (2 queries each), legacy fallback closed |
| P521 | `a2cdb4e4…` (identical ON/OFF) | `===CLOSED===` both | 66.419 | 71.296 | 3.957 | 8.845 | 6 | 55 | 2 / 2 | `CLOSED_DERIVED` both branches (2 and 4 queries), 0 fallbacks |

- P256: the goal-directed path **did not close** either branch within its
  bounded attempt (`GOAL_BRANCH ... status=FALLBACK closures=1 queries=2`
  on each branch, `goal_fallbacks=2`); the legacy fallback closed both branches
  and the target closed exactly as before. Honest cost: inner elapsed is
  52.078 s vs 51.987 s (+0.091 s), strategy elapsed 4.892 s vs 4.620 s
  (+0.272 s, matching `goal_drive_s=0.274`), endpoint queries 115 vs 111, and
  the same 2 leaf closures. Emitted tactic bytes and SHA-256 are identical in
  both modes.
- P521: the goal-directed path closed both branches directly
  (`status=CLOSED_DERIVED`, `goal_fallbacks=0`, `goal_initial=0`,
  `goal_derived=2`) using 6 endpoint queries instead of 55. Inner elapsed
  66.419 s vs 71.296 s (difference -4.877 s), strategy elapsed 3.957 s vs
  8.845 s (difference -4.888 s). Emitted tactic bytes and SHA-256 are identical
  in both modes and the outcome is the same (`===CLOSED===`, subgoals 0).
- Solver invocation/pivot counters were not emitted by the default debug
  instrumentation in these runs (`CMR_DBG` contains no solver/pivot records);
  the quoted instrumentation fields are `endpoint_queries`, `goal_calls`,
  `goal_derived`, `goal_fallbacks`, `branch_contexts`, `failed_obligations`,
  and the elapsed breakdowns above. No solver/pivot numbers are claimed.

## 5. Remaining limitations

- On P256 the bounded goal-directed path does not find the missing residual
  facts (each branch stops after 2 unsuccessful endpoint queries on the
  priority atom) and falls back to the legacy branch-forcing route; the
  capability is preserved but the runtime cost is not reduced there.
- The target-directed mechanism reuses the existing endpoint-forcing and
  equality/bound installation machinery, ordered by bound width and atom order.
  It does not yet derive symbolic residual-cancellation relationships that are
  not expressible as endpoint equalities, which is why P256 falls back.
- Only the two permitted development targets (ARM CMUL P256 and P521) were
  measured; other targets (P384, x86, TOMONT) were not measured here and the
  default ON is justified on these two captures plus the kernel selftests.
- The `QUOT_ATTRIB` timer attribution on the goal-directed path reports the
  non-closure remainder of the goal drive under `branch_force_s`; it is
  diagnostic only and does not affect proofs.
