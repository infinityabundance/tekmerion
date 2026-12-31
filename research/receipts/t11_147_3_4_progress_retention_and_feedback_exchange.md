# T11.147.3/T11.147.4 — certified progress retention and dependency-driven bounded feedback exchange

Status: implementation + kernel selftests + bounded production captures complete.
This receipt covers T11.147.4 (certified progress retention, formerly T11.146.2)
and T11.147.3 (dependency-driven bounded certified information exchange).

All numbers below are quoted from files under
`research/receipts/t11_147_3_4_measurements/` or from verbatim command output.
Repository publication, TODO/README/CHANGELOG updates and the frozen-manifest
refreeze are handled by the orchestrator.

## 1. Files changed

Modified:

- `tools/bridge_cmul.ml`

New files:

- `tests/t11_147_4_progress_retention_selftest.sh`
- `tests/t11_147_4_progress_retention_selftest_driver.ml`
- `tests/t11_147_4_cap1_bridge_cmul_quot.sh`
- `tests/t11_147_4_cap1_bridge_fwd_cert.sh`
- `tests/t11_147_4_cap1_t11_146_1.sh`
- `tests/t11_147_4_cap1_t11_147_1.sh`
- `tests/t11_147_4_cap1_t11_148_1.sh`
- `tests/t11_147_4_cap1_t11_148_2.sh`
- `tests/t11_147_4_cap1_t11_149_1.sh`
- `research/receipts/t11_147_3_4_progress_retention_and_feedback_exchange.md`
- `research/receipts/t11_147_3_4_measurements/**`

The `cap1_*` files are copies of the existing selftests with only the inner
`tools/cap.sh` memory argument changed to `1G`; the originals were not edited.
`tools/bridge_fwd_mont.ml` was not modified; the shared `WS_SAMPLER_STANDALONE`
block and the `TEKMERION_CMR_WITNESS` feature were preserved unchanged.

### SHA-256 (verbatim `sha256sum` output, `sha256_sources.txt`)

```
131110efe82fff0cd3239884da396ea3b9ce88796248555aefb4d6873c7118aa  tools/bridge_cmul.ml
40df40c4542493d5ce65b8e170a119dae2fde87e18d11e79f7b39b7c1a3753b4  tests/t11_147_4_progress_retention_selftest.sh
3d3291626c348328c6b9893698433fa44973fed53d09d603782082ee0896d7fa  tests/t11_147_4_progress_retention_selftest_driver.ml
54bcf2d5ef83d57d34d34dcee8e30d040357ffdab1174caf2bbab6cf7474d6e3  tests/t11_147_4_cap1_bridge_cmul_quot.sh
577c33529cf568cf62fee179d679a0fa6ada984a0ced471471bea2c21a6ccad4  tests/t11_147_4_cap1_bridge_fwd_cert.sh
7402dedad045a559662ab04f01286876fe57823be4e6d126afdb61c9a53fcb5f  tests/t11_147_4_cap1_t11_146_1.sh
a9a35b6e43f17ff38478dfe71a63b79a2324d8554504d058d4a14832228d3050  tests/t11_147_4_cap1_t11_147_1.sh
4570829a65e2e829bebac10338c648f2a13a42bca6fc88a09a51fb56ca3544b2  tests/t11_147_4_cap1_t11_148_1.sh
2432b047d4f03289d4ab4cf250b5ee418503dcf886d25e6c9c2b0018c372644a  tests/t11_147_4_cap1_t11_148_2.sh
47e72a3fa4b824b1dd72df7a9296d71fb5e739ab2019c94b3ccc19516b0b3809  tests/t11_147_4_cap1_t11_149_1.sh
```

`git diff --stat` for the tracked file (`git_diff_stat.txt`):

```
 tools/bridge_cmul.ml | 1195 +++++++++++++++++++++++++++++++++++++++++++++++++-
 1 file changed, 1177 insertions(+), 18 deletions(-)
```

## 2. Implementation

### 2.1 Certified progress bundle (`CMR_QUOT_STANDALONE`)

`tools/bridge_cmul.ml` now has a progress bundle (kept as an eight-tuple because
the bridge is inlined inside an expression and top-level type declarations are
not accepted there):

```
(rows, extra, bounds, forced, congr, conds, cms, deps)
```

- `rows`: certified exact integer equalities `(thm * linear_form) list`;
- `extra`: certified word equalities and comparison facts;
- `bounds`: tight interval bounds in the existing table representation,
  `(atom * ((value * thm) option * (value * thm) option)) list`;
- `forced`: certified forced equalities `(atom * value * thm) list`;
- `congr`: modular-congruence metadata `(thm * modulus * residue) list`,
  each backed by an existing exact integer equality theorem;
- `conds`: branch-local facts moved to implications, `(conditions * thm) list`;
- `cms`: validated countermodels `(ws_batch * refutation list * context
  signature) list` with a deterministic signature of the context in which they
  were validated;
- `deps`: `(stage * rule * activations * produced) list` deterministic
  dependency/rule accounting.

Key functions (all inside `BEGIN/END CMR_QUOT_STANDALONE`):

- `cmr_q_prog_conditionize cond_terms prog`: every theorem whose hypotheses
  contain a branch condition `B` is transformed by `DISCH B` (`Gamma,B |- P`
  becomes `Gamma |- B ==> P`); conditional rows/bounds/equalities are moved to
  `conds`, never left as unconditional facts. Pure assumption facts whose
  conclusion equals a condition are dropped.
- `cmr_q_prog_diff`: extracts only facts new/tighter relative to a base
  context, conditionizes with optional branch conditions, and derives congruence
  metadata for new exact rows.
- `cmr_q_prog_merge` / `cmr_q_prog_filter_new`: deterministic deduplication by
  conclusion/atom-value; bounds are merged to the strictly tighter side.
- `cmr_q_prog_apply_to_context`: merges applicable unconditional facts into a
  receiver context; discharges a conditional implication only when the receiver
  context supplies a theorem for its antecedent (`MP`), otherwise counts it as
  deferred and never injects its conclusion. Countermodels whose context
  signature no longer matches the strengthened receiver context are dropped and
  counted stale.
- `cmr_q_prog_revalidate_countermodels`: reuses signature-matching validated
  countermodels, otherwise recomputes them with the existing
  `cmr_q_witness_filter` against the strengthened rows/extra/bounds and premise
  conclusions; no sample is treated as a theorem.
- `cmr_q_feedback_exchange`: dependency-driven bounded fixed point over the
  domains word equalities, exact integer relationships, interval bounds,
  modular congruences, conditional carry/borrow facts and validated
  countermodels. It seeds a work queue only with newly arrived facts, activates
  only rules whose domain is affected, re-enqueues derived facts, and stops at
  deterministic `max_rounds` / `max_new` budgets. It reuses the existing
  `cmr_q_val_eq_to_word_eq`, `cmr_q_word_eq_to_int_val_eq`,
  `cmr_q_fold_atom_with_rule`, `cmr_q_derive_product_bounds`,
  `cmr_q_word_and_linearise`, `cmr_q_linearise_word_ops`, `cmr_q_witness_filter`
  and (in production) `cmr_prove_imps` certificate machinery; no independent
  arithmetic subsystem or axiom is introduced. Every derived theorem is an
  existing kernel proof object whose hypotheses are carried through `MP`/`DISCH`.
- `cmr_q_feedback_pass ?(pnum = cmr_zero) max_rounds max_new atoms rows
  extra_facts` retains the original positional signature and returns
  `(rows, extra)`, now as a bounded dependency-driven exchange wrapper. The old
  single-pass body is retained as `cmr_q_feedback_pass_basic`.
- The reduced-product / iterated-reduction framing is cited in the source
  comment above the progress bundle: P. Cousot, R. Cousot and L. Mauborgne,
  "The Reduced Product of Abstract Domains and the Combination of Decision
  Procedures" (FoSSaCS 2011). Each domain is a component abstraction; reduction
  rules are activated only for newly derived facts in a domain they depend on,
  with bounded deterministic iteration.

### 2.2 Strategy interface and retention (T11.147.4)

- `cmr_q_try_quotient_error` now returns `(result option * cmr_q_prog)` instead
  of `result option`. The internal strategy call `attempt` returns
  `(thm option * progress)`; on success/failure the applicable progress snapshot
  is returned alongside the theorem.
- `cmr_q_quiet_pass` output is diffed into progress, exchanged through the
  bounded fixed point, and its derived facts are applied before candidate
  search (`run_exchange_stage "quiet_exact"`).
- `branch_for` records branch-local progress relative to the enclosing context,
  runs the dependency exchange under the branch assumptions (`stage:("branch_" ^
  tag)`), conditionizes the delta over the active branch assumptions, and retains
  it (`stage:("branch_" ^ tag ^ "_retain")`). Only unconditional facts (or facts
  whose conditions are discharged by the current branch context) are applied to
  the branch; sibling branches never receive the conclusion unconditionally.
- In the `None` fallback of `cmr_close_branch_tac` the returned progress is
  applied to the receiver context through `cmr_q_prog_apply_to_context`
  (receiving `rows_plus`, `extra_facts`, `tbl`, `forced` and the receiver
  theorem set), a `PROGRESS_RETAIN stage=fallback ...` line is logged, and a
  bounded `fallback_retain` exchange is run before `solve_residual`. The original
  behaviour is preserved when retention/exchange are disabled or when the
  strategy succeeds.
- Outer construction stages also exchange only on new facts:
  `stage=initial` (decoded rows/extra with the bound table),
  `stage=propagate`, `stage=exact_arithmetic_shift`,
  `stage=exact_arithmetic_forced`.
- Deterministic comparison toggles:
  `TEKMERION_CMR_RETAIN=off` (or `0`/`legacy`/`false`) disables fallback
  retention; `TEKMERION_CMR_EXCHANGE=off` (or `0`/`legacy`/`false`) disables
  the fixed-point exchange. Both default to on.

## 3. Selftests (verbatim commands and results)

Host available memory was 4–5 GiB during the runs, below the 3× requirement for
the original 2G/4G selftest commands. Per the memory rule, all selftests were run
with a 1G cap (the new script honours `TEKMERION_SELFTEST_CAP=1G`; the required
existing tests were run through `t11_147_4_cap1_*` copies differing only in the
cap, and `t11_147_2` through its own `TEKMERION_SELFTEST_CAP=1G`). All commands
ran sequentially, one HOL process at a time.

### 3.1 New selftest (default retention on and `TEKMERION_CMR_RETAIN=off`)

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_selftest_new.txt
$ env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_4_progress_retention_selftest.sh \
    > research/receipts/t11_147_3_4_measurements/selftest_new.out 2>&1
```

Verbatim (`selftest_new.out`):

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=5 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
T11_147_4_MEASURE name=retained rows=3 extra=0 bounds=1 bound_sides=2 forced=1 congr=1 applied=3 deferred=0 stale=0
T11_147_4_MEASURE name=dep_cap max_new=1 derived=1 total=2
#                                                                                                                                                                                                                                                             T11_147_4_MEASURE name=fixed rows=6 extra=1 bounds=6 bound_sides=12 forced=1 congr=1 word_fold=1/1 int_to_word=1/1 int_bound=1/2 int_congruence=1
T11_147_4_MEASURE name=retained rows=3 extra=0 bounds=1 bound_sides=2 forced=1 congr=1 applied=3 deferred=0 stale=0
T11_147_4_MEASURE name=dep_cap max_new=1 derived=1 total=2
#                                                                                                                                                                                                                                                             T11_147_4_MEASURE name=fixed rows=6 extra=1 bounds=6 bound_sides=12 forced=1 congr=1 word_fold=1/1 int_to_word=1/1 int_bound=1/2 int_congruence=1
OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=281132 max_process_vmhwm_kb=253748 elapsed_s=132.333
```

The driver asserts: retained equalities/bounds/forced/congruence from a failed
strategy are applied to a receiver context and kernel-checked (applied=3,
deferred=0, stale=0); a branch-local bound `Gamma,B |- P` is converted to
`Gamma |- B ==> P`, is not applied without `B`, is not applied in a sibling
context carrying `~B`, and is recovered under `ASSUME B`; dependency activation
fires only on new facts, is bounded by `max_new=1` (derived=1), is deterministic
and idempotent; the fixed point derives word equality, folded equality, bounds,
forced equality, congruence metadata and a product bound, all kernel-checked
with hypotheses preserved; stale countermodel signatures are revalidated; the
retention/exchange switches default on and honour `TEKMERION_CMR_RETAIN=off`.

### 3.2 Required existing selftests

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_t11_147_2.txt
$ env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_2_witness_filtering_selftest.sh \
    > research/receipts/t11_147_3_4_measurements/selftest_t11_147_2.out 2>&1
```

```
cap.sh: preflight memory available_gb=5 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=276388 max_process_vmhwm_kb=250844 elapsed_s=132.038
```

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_t11_149_1.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_4_cap1_t11_149_1.sh \
    > research/receipts/t11_147_3_4_measurements/selftest_t11_149_1.out 2>&1
```

```
cap.sh: preflight memory available_gb=5 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=257260 max_process_vmhwm_kb=234432 elapsed_s=63.717
```

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_t11_147_1.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_4_cap1_t11_147_1.sh \
    > research/receipts/t11_147_3_4_measurements/selftest_t11_147_1.out 2>&1
```

```
cap.sh: preflight memory available_gb=5 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=271128 max_process_vmhwm_kb=247784 elapsed_s=66.042
```

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_t11_148_1.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_4_cap1_t11_148_1.sh \
    > research/receipts/t11_147_3_4_measurements/selftest_t11_148_1.out 2>&1
```

```
cap.sh: preflight memory available_gb=5 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=273856 max_process_vmhwm_kb=247544 elapsed_s=130.968
```

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_t11_148_2.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_4_cap1_t11_148_2.sh \
    > research/receipts/t11_147_3_4_measurements/selftest_t11_148_2.out 2>&1
```

```
cap.sh: preflight memory available_gb=5 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=261436 max_process_vmhwm_kb=238356 elapsed_s=63.943
```

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_bridge_fwd_cert.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_4_cap1_bridge_fwd_cert.sh \
    > research/receipts/t11_147_3_4_measurements/selftest_bridge_fwd_cert.out 2>&1
```

```
cap.sh: preflight memory available_gb=5 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=349484 max_process_vmhwm_kb=326564 elapsed_s=73.235
```

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_bridge_cmul_quot.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_4_cap1_bridge_cmul_quot.sh \
    > research/receipts/t11_147_3_4_measurements/selftest_bridge_cmul_quot.out 2>&1
```

```
cap.sh: preflight memory available_gb=5 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=277960 max_process_vmhwm_kb=254792 elapsed_s=67.320
```

Additional preserved regression (`t11_146_1`, the existing feedback/branch
selftest):

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_t11_146_1.txt
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 1G -- \
    bash tests/t11_147_4_cap1_t11_146_1.sh \
    > research/receipts/t11_147_3_4_measurements/selftest_t11_146_1.out 2>&1
```

```
cap.sh: preflight memory available_gb=5 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
OK: t11_146_1_correction_selftest (#   T11_146_1_CORRECTION_OK checks=60 failures=0 #   source_checks=7 kernel_checks=53)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=274988 max_process_vmhwm_kb=251784 elapsed_s=66.830
```

All eight runs exited rc=0 with failures=0.

## 4. Production captures

All captures ran sequentially through
`tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 1500M -- ...` with
fresh workdirs and `--mode answer`; no official evaluator or protected target was
used. The host `free -g`/MemAvailable was ~4–5 GiB, below 3× the 2G/3G caps used
in T11.147.2; 1500M satisfies the recorded preflight (`available_gb=5`
`required_available_kb=4608000`) and the actual MemAvailable requirement. A
1365M compile attempt was refused locally by the cap (OOM during native
compilation of the emitted artifact; see `typecheck_p256.out`), and the 1500M
cap compiled and ran both targets successfully.

### 4.1 ARM CMUL P256 (retention + exchange on, debug log)

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_capture_arm_cmul_p256.txt
$ rm -rf .bench/t11_147_4_capture_p256
$ env TEKMERION_CMR_DEBUG=1 tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 1500M -- tools/capture_emitted.sh \
      --task arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT \
      --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 1500M --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_147_4_capture_p256 \
      > research/receipts/t11_147_3_4_measurements/capture_arm_cmul_p256.out 2>&1
```

Verbatim verdict/timings (`capture_arm_cmul_p256.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_147_4_capture_p256/emitted.tactic bytes=873714 sha256=65fbca0bdc64d7a27e7bfbfb5cadc60dffe43a3960dd0ac46187e9021ad089f1
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=70e74d8ccec19d61b2edc9668ff0f92da3f3252c59bfeba2601e1dadfff1cd59
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3009 rc=0 sampled_group_peak_rss_kb=254084 max_process_vmhwm_kb=254084 elapsed_s=52.575
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"70e74d8ccec19d61b2edc9668ff0f92da3f3252c59bfeba2601e1dadfff1cd59","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1166116 max_process_vmhwm_kb=1144732 elapsed_s=93.922
```

Inner elapsed: `52.575` s. Outer exit rc=20 is the capture wrapper's
`Residual` classification for the zero-subgoal closed artifact, identical in
meaning to T11.147.2.

Key console lines (`capture_p256_console_key.txt`):

```
CMR_DBG PROGRESS stage=feedback_exchange rows=36 extra=13 bounds=0 bound_sides=0 forced=0 congr=0 conds=0 cms=0 rules=9
CMR_DBG PROGRESS stage=initial_exchange rows=36 extra=13 bounds=72 bound_sides=144 forced=0 congr=11 conds=0 cms=0 rules=5
CMR_DBG PROGRESS stage=initial rows=36 extra=13 bounds=72 bound_sides=144 forced=0 congr=11 conds=0 cms=0 rules=5
CMR_DBG PROGRESS stage=propagate_exchange rows=37 extra=13 bounds=72 bound_sides=144 forced=1 congr=12 conds=0 cms=0 rules=12
CMR_DBG PROGRESS stage=exact_arithmetic_shift_exchange rows=37 extra=19 bounds=72 bound_sides=144 forced=1 congr=12 conds=0 cms=0 rules=14
CMR_DBG PROGRESS stage=exact_arithmetic_forced_exchange rows=37 extra=19 bounds=72 bound_sides=144 forced=2 congr=12 conds=0 cms=0 rules=19
CMR_DBG PROGRESS stage=quiet_exact_exchange rows=41 extra=19 bounds=72 bound_sides=144 forced=6 congr=4 conds=0 cms=0 rules=8
CMR_DBG PROGRESS stage=branch_neg_exchange rows=47 extra=25 bounds=72 bound_sides=144 forced=12 congr=10 conds=0 cms=1 rules=15
CMR_DBG PROGRESS stage=branch_neg_retain_exchange rows=41 extra=21 bounds=72 bound_sides=144 forced=6 congr=4 conds=20 cms=1 rules=25
CMR_DBG PROGRESS stage=branch_pos_exchange rows=46 extra=25 bounds=72 bound_sides=144 forced=11 congr=9 conds=20 cms=1 rules=32
CMR_DBG PROGRESS stage=branch_pos_retain_exchange rows=41 extra=21 bounds=72 bound_sides=144 forced=6 congr=4 conds=38 cms=1 rules=59
CMR_DBG QUOT_SUCCESS idx=12 atom=&(val sum_s19) candidate=&(val sum_s19) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=4.664
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=8.609 candidates=40 candidate_attempts=2 failed_obligations=2 failed_obligation_cpu_s=0.120 bound_reuse=0 bound_fail_reuse=0 success_index=12 success_candidate=&(val sum_s19) success_strategy=add success_branches=neg,pos
CMR_DBG PROGRESS stage=strategy_end rows=41 extra=21 bounds=72 bound_sides=144 forced=6 congr=4 conds=38 cms=1 rules=59
CMR_DBG PROGRESS_SUMMARY close=closed retain=on exchange=on rows=41 extra=21 bounds=72 bound_sides=144 forced=6 congr=4 conds=38 cms=1
CMR_DBG CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH
```

### 4.2 ARM CMUL P521 (retention + exchange on, debug log)

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_capture_arm_cmul_p521.txt
$ rm -rf .bench/t11_147_4_capture_p521
$ env TEKMERION_CMR_DEBUG=1 tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 1500M -- tools/capture_emitted.sh \
      --task arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT \
      --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p521/bignum_cmul_p521.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 1500M --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_147_4_capture_p521 \
      > research/receipts/t11_147_3_4_measurements/capture_arm_cmul_p521.out 2>&1
```

Verbatim verdict/timings (`capture_arm_cmul_p521.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_147_4_capture_p521/emitted.tactic bytes=873750 sha256=7fb55bcb298e84f5503f30ea0057900298822e3f147c79a6303b9e01225af4a6
CAPTURE_PROBLEM_ID=4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5
CAPTURE_ATTEMPT_ID=b0597a7f2ce8d4e74a6888f99df68728abde2022091ba6306847d237834055ee
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3003 rc=0 sampled_group_peak_rss_kb=473192 max_process_vmhwm_kb=473192 elapsed_s=71.181
CAPTURE_OUTCOME={"outcome":"Residual","problem":"4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5","attempt":"b0597a7f2ce8d4e74a6888f99df68728abde2022091ba6306847d237834055ee","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1176992 max_process_vmhwm_kb=1151716 elapsed_s=112.545
```

Inner elapsed: `71.181` s. Key console lines
(`capture_p521_console_key.txt`):

```
CMR_DBG PROGRESS stage=feedback_exchange rows=36 extra=48 bounds=0 bound_sides=0 forced=0 congr=0 conds=0 cms=0 rules=9
CMR_DBG PROGRESS stage=initial_exchange rows=36 extra=48 bounds=94 bound_sides=188 forced=0 congr=12 conds=0 cms=0 rules=5
CMR_DBG PROGRESS stage=propagate_exchange rows=37 extra=48 bounds=94 bound_sides=188 forced=1 congr=13 conds=0 cms=0 rules=12
CMR_DBG PROGRESS stage=quiet_exact_exchange rows=42 extra=49 bounds=96 bound_sides=192 forced=2 congr=1 conds=0 cms=0 rules=12
CMR_DBG PROGRESS stage=branch_neg_exchange rows=49 extra=53 bounds=97 bound_sides=193 forced=5 congr=4 conds=0 cms=1 rules=24
CMR_DBG PROGRESS stage=branch_neg_retain_exchange rows=45 extra=51 bounds=98 bound_sides=195 forced=2 congr=3 conds=10 cms=1 rules=41
CMR_DBG PROGRESS stage=branch_pos_exchange rows=54 extra=57 bounds=98 bound_sides=195 forced=11 congr=12 conds=10 cms=1 rules=48
CMR_DBG PROGRESS stage=branch_pos_retain_exchange rows=45 extra=51 bounds=98 bound_sides=195 forced=2 congr=3 conds=36 cms=1 rules=91
CMR_DBG QUOT_SUCCESS idx=18 atom=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=8.814
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=21.825 candidates=48 candidate_attempts=41 failed_obligations=55 failed_obligation_cpu_s=8.111 bound_reuse=0 bound_fail_reuse=1 success_index=18 success_candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) success_strategy=add success_branches=neg,pos
CMR_DBG PROGRESS stage=strategy_end rows=45 extra=51 bounds=98 bound_sides=195 forced=2 congr=3 conds=36 cms=1 rules=91
CMR_DBG PROGRESS_SUMMARY close=closed retain=on exchange=on rows=45 extra=51 bounds=98 bound_sides=195 forced=2 congr=3 conds=36 cms=1
CMR_DBG CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH
```

### 4.3 Controlled ARM CMUL P256 comparison (`TEKMERION_CMR_EXCHANGE=off`)

```
$ free -g > research/receipts/t11_147_3_4_measurements/free_before_capture_arm_cmul_p256_exchange_off.txt
$ rm -rf .bench/t11_147_4_capture_p256_exoff
$ env TEKMERION_CMR_DEBUG=1 TEKMERION_CMR_EXCHANGE=off tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 1500M -- tools/capture_emitted.sh \
      --task arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --arch arm \
      --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o \
      --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.txt \
      --mode answer \
      --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
      --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
      --cap 1500M --timeout 900 \
      --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_147_4_capture_p256_exoff \
      > research/receipts/t11_147_3_4_measurements/capture_arm_cmul_p256_exchange_off.out 2>&1
```

Verbatim (`capture_arm_cmul_p256_exchange_off.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_147_4_capture_p256_exoff/emitted.tactic bytes=873714 sha256=65fbca0bdc64d7a27e7bfbfb5cadc60dffe43a3960dd0ac46187e9021ad089f1
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=70e74d8ccec19d61b2edc9668ff0f92da3f3252c59bfeba2601e1dadfff1cd59
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3013 rc=0 sampled_group_peak_rss_kb=261364 max_process_vmhwm_kb=261364 elapsed_s=51.940
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"70e74d8ccec19d61b2edc9668ff0f92da3f3252c59bfeba2601e1dadfff1cd59","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1226628 max_process_vmhwm_kb=1144136 elapsed_s=93.646
```

Key console lines (`capture_p256_exoff_console_key.txt`):

```
CMR_DBG PROGRESS stage=feedback_exchange rows=36 extra=13 bounds=0 bound_sides=0 forced=0 congr=0 conds=0 cms=0 rules=9
CMR_DBG PROGRESS stage=initial rows=36 extra=13 bounds=72 bound_sides=144 forced=0 congr=0 conds=0 cms=0 rules=0
CMR_DBG PROGRESS stage=quiet_after_exchange rows=41 extra=19 bounds=72 bound_sides=144 forced=6 congr=4 conds=0 cms=0 rules=0
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=8.283 candidates=40 candidate_attempts=2 failed_obligations=2 failed_obligation_cpu_s=0.119 bound_reuse=0 bound_fail_reuse=0 success_index=12 success_candidate=&(val sum_s19) success_strategy=add success_branches=neg,pos
CMR_DBG PROGRESS stage=strategy_end rows=41 extra=21 bounds=72 bound_sides=144 forced=6 congr=4 conds=22 cms=1 rules=0
CMR_DBG PROGRESS_SUMMARY close=closed retain=on exchange=off rows=41 extra=21 bounds=72 bound_sides=144 forced=6 congr=4 conds=22 cms=1
CMR_DBG CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH
```

Both P256 captures emit the same tactic sha256 `65fbca0b...` and close with
`EMITTED_SUBGOALS=0`; only runtime exchange behavior differs. The emitted tactic
sha differs from the T11.147.2 capture because the bridge support source inlined
into the emitted tactic was extended (new progress/exchange code); the problem
identity is unchanged (`fdf01957...`) and the snapshot is the same
(`5d678975...`).

## 5. Measured retained-progress / fixed-point effects

- **Selftest retained-progress path** (`selftest_new.out`):
  `T11_147_4_MEASURE name=retained rows=3 extra=0 bounds=1 bound_sides=2
  forced=1 congr=1 applied=3 deferred=0 stale=0` — a failed strategy's retained
  equality, both bound sides and forced equality were applied and kernel-checked
  in the receiver; no conditional leaked without its condition.
- **Selftest fixed-point derivation** (`selftest_new.out`):
  `T11_147_4_MEASURE name=fixed rows=6 extra=1 bounds=6 bound_sides=12 forced=1
  congr=1 word_fold=1/1 int_to_word=1/1 int_bound=1/2 int_congruence=1` — one
  input valuation row drove word equality, folded shifted atom, exact bounds
  (both sides), forced equality, congruence metadata and further rows across the
  bounded rounds; all checks kernel-checked with hypotheses preserved.
- **Bounded activation** (`selftest_new.out`):
  `T11_147_4_MEASURE name=dep_cap max_new=1 derived=1 total=2`; repeated runs and
  no-new-fact runs produced identical facts and zero new rule activations.
- **Actual construction P256** (`capture_p256_console_key.txt`):
  fixed-point initial exchange derived `congr=11` from `rows=36`/`extra=13` and
  later stages grew to `forced=6 congr=4`; branch propagation retained
  `conds=20` then `conds=38` conditional facts and `cms=1` validated
  countermodel record (`PROGRESS_SUMMARY ... conds=38 cms=1`). Exchange on
  versus off: strategy-end conditional retained facts `38` vs `22` (16 more
  conditional fixed-point facts retained), `QUOT_SUMMARY` quotient close
  `elapsed_s=8.609` vs `8.283` and inner capture elapsed `52.575` s vs `51.940`
  s; both closed with `EMITTED_SUBGOALS=0`.
- **Actual construction P521** (`capture_p521_console_key.txt`):
  `PROGRESS_SUMMARY ... forced=2 congr=3 conds=36 cms=1`; quotient search
  `QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=21.825 candidates=48
  candidate_attempts=41 failed_obligations=55 failed_obligation_cpu_s=8.111
  bound_reuse=0 bound_fail_reuse=1 ...`; inner capture elapsed `71.181` s;
  `===CLOSED===` with `EMITTED_SUBGOALS=0`.
- **Fallback retention path**: on these two CMUL constructions the quotient
  strategy / exact-multiple close succeeded, so `PROGRESS_RETAIN stage=fallback`
  was not reached (grep count 0 in all three production consoles). The fallback
  application path itself is exercised and kernel-checked by the new selftest
  (retained equality/bounds/forced applied, deferred=0), and `cmr_q_prog_apply_to_context`
  is wired into the `None` branch of `cmr_close_branch_tac` before
  `solve_residual`. Branch-local progress retention (conditionized facts and
  countermodel record) is measured in the production consoles above.

## 6. Remaining limitations

- The bounded production captures selected cap `1500M` rather than the 2G/3G
  commands in the brief because host `free -g` reported 4–5 GiB available during
  the runs (below 3× 2G/3G); `1500M` satisfied the recorded preflight and the
  actual 3× available requirement, while 1365M was locally OOM-refused
  during emitted-artifact compilation (`typecheck_p256.out`). The P256/P521
  captures are therefore valid for the reduced cap; a larger host-memory window
  was not available.
- P256/P521 close through `QUOTIENT_STRATEGY_CLOSE` / `EXACT_MULTIPLE_CLOSE`
  after quiet pass; the outer `solve_residual` fallback and its retained-progress
  injection were not reached on these two targets. The selftest covers the
  receiver-context application and conditional transfer soundness directly.
- Countermodel retention stores validated signatures and drops stale entries on
  context strengthening; revalidation recomputes the witness filter against the
  strengthened context. Samples never substitute for kernel proofs.
- Congruence progress is metadata backed by existing exact integer equality
  theorems (no new kernel congruence theorem is claimed beyond the equality).
- `cmr_q_feedback_pass` keeps its historical positional signature; the richer
  exchange is exposed through `cmr_q_feedback_exchange` and production stages.
- The frozen manifest (`research/sealed/frozen.json`) needs an orchestrator
  refreeze after this bridge edit; it was not run here. No official evaluator,
  protected/sealed/reserve/spent target, or Python file was touched.

## 7. Resource and rule compliance

- Every heavy command was preceded by `free -g` (recorded in
  `research/receipts/t11_147_3_4_measurements/free_before_*.txt`) and launched
  through `tools/python_free_launch.sh -- tools/cap.sh --timeout <secs> <MEM> -- ...`;
  all runs were sequential, one HOL process at a time.
- Heap peaks/elapsed are in the quoted `cap.sh: group=...` lines.
- No Rust rebuild was performed; `target/release/emit` and
  `target/release/capture_outcome` were used as already built.
- `TODO.md`, `README.md`, `CHANGELOG.md`, `tools/bridge_fwd_mont.ml`,
  `tools/cap.sh`, `tools/python_free_launch.sh`, protected/sealed/axis-A paths,
  and `*.py` were not modified; repository publication is handled by the orchestrator.
- Python-ban disclosure (AGENTS.md §11): no Python interpreter was invoked and
  no `.py` file was edited; all editing/verification used OCaml/HOL Light and the
  repository wrappers.
