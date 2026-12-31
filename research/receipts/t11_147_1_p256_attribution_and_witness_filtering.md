# T11.147.1 — P256 causal attribution correction, explicit success instrumentation, quotient-strategy bound reuse, and witness-filter assessment

Status: **research/implementation receipt**. Development kernel closures only; no
admission claim, no official evaluator run, no refreeze, no commit/push.
Historical receipt `research/receipts/t11_146_1_arm_p256_correction.md` is cited
unchanged; the correction below is stated explicitly.

## 1. Files changed and scope

| File | SHA-256 |
|---|---|
| `tools/bridge_cmul.ml` | `068f9e8250c9d1efc956fc9cb5f900ec1ebac53f71b7ed6bfc036e6be67fd64f` |
| `tests/t11_147_1_quotient_instrumentation_selftest.sh` | `6cacded3cac50d333c431855a195e48d8dbe8d5aa62065a7457e3ab824dcd8b0` |
| `tests/t11_147_1_quotient_instrumentation_selftest_driver.ml` | `4d28cfba13020239a6537d59b04a60a4ee1da524fa86e3a267c086c8b6e3e359` |
| `research/receipts/t11_147_1_p256_attribution_and_witness_filtering.md` | this file |
| `research/receipts/t11_147_1_measurements/**` | hashes in `SHA256SUMS.txt` |

No other bridge, `src/**`, `TODO.md`, `README.md`, `CHANGELOG.md`, ledger,
answer, observation, coverage, or fixture file was edited. The two pre-existing
untracked files (`Tekmerion 898 proof compiler roadmap.md`,
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were
left untouched. No Python was invoked or probed; no `.py` file was touched.

## 2. Correction of the T11.146.1 P256 causal attribution

### 2.1 What T11.146.1 said and why it was over-emphasised

`research/receipts/t11_146_1_arm_p256_correction.md` §5.2–§5.3 reports the
stored debug log counts (80 `QUOT_CAND`, 12 `TRY_CAND`, 47 `OBLIGATION_FAIL`,
2 `QUIET_RESIDUAL`) and the quiet residual reduction to
`p * &(val mulhi_s6) + 0`. Its §6 then states that closure was reached through
the quiet residual/exact route "not by a successful quotient-error branch".
That attribution is wrong for one of the two branch goals in the log: it
generalised the second branch's exact-multiple residual to the whole capture.

The old log has no explicit success line; it only lacks an
`OBLIGATION_FAIL ... strategy=either` line for `&(val sum_s23)` and then dumps
a second `GOAL` (the other branch context, `ASL[0] = &0`). That indirect
evidence was insufficient and led to the over-attribution. The historical
receipt itself is left unchanged.

### 2.2 Actual success paths established by explicit instrumentation

With the new explicit instrumentation, the P256 ARM debug capture
(`arm_cmul_p256_debug_capture.out`, debug log
`arm_cmul_p256_debug_cmr_dbg.log`) contains **two branch goal invocations**
of `cmr_close_branch_tac`:

1. **Branch goal 1** (ASL[0] `&(bitval (&0 < &(val sum_s19))) = &1`):
   - `QUOT_QUIET_DONE elapsed_s=2.298 rows=41 candidates=40`
   - `QUOT_EXACT_SKIP reason=CMR_REAL: residual is not a multiple of the modulus quiet_residual=no`
   - 12 candidates attempted (`TRY_CAND idx=0` … `idx=11`), 47 failed
     obligation entries.
   - `QUOT_BOUND_REUSE ... atom=&(val sum_s23) strategy=either side=lower result=proved`
   - 5 leaf branch closures: `BRANCH_CLOSE ... strategy=either branch=either_neg` (twice), `branch=either_pos_lt` (twice), `branch=either_pos_ge` (once), all `reason=FINISH_BRANCH`.
   - `QUOT_SUCCESS idx=11 atom=&(val sum_s23) candidate=&(val sum_s23) strategy=either branch=either_pos_ge branches=either_neg,either_pos_lt,either_pos_ge reason=FINISH_BRANCH elapsed_s=85.732`
   - `QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=90.653 ... success_index=11 success_candidate=&(val sum_s23) success_strategy=either ...`
   - `CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH`
2. **Branch goal 2** (ASL[0] `&(bitval (&0 < &(val sum_s19))) = &0`):
   - `QUOT_QUIET_DONE elapsed_s=1.056 rows=55 candidates=40`
   - `QUOT_CLOSE candidate=EXACT strategy=exact branch=exact reason=EXACT_MULTIPLE_CLOSE quiet_residual=yes residual=115792089210356248762697446949407573530086143415290314195533631308867097853951*&(val mulhi_s6) + 0`
   - `QUOT_SUMMARY close=EXACT_MULTIPLE_CLOSE elapsed_s=1.147 ...`
   - `CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH`

**Correction:** on P256, branch 1 was closed by the **quotient-error strategy
`either`** on candidate index 11 (the 12th candidate, `&(val sum_s23)`), not by
the exact-residual route. Branch 2 was closed by the **exact-multiple route**
(`EXACT_MULTIPLE_CLOSE`). Both are `cmr_q_try_quotient_error` outcomes; the
outer fallback (`OUTER_EXACT_RESIDUAL`) was not used on P256. The two `GOAL`
dumps in the historical log were the two branch goals, not a retry of one goal.

The x86 control shows the same kind of explicit outcome on another target
(`x86.bignum_cmul_p521_alt`): `QUOT_SUCCESS ... strategy=sub ...` at candidate
index 17, `QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE ...`, followed by
`CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH`.

## 3. Instrumentation and bound reuse implemented in `tools/bridge_cmul.ml`

### 3.1 Explicit success/closure instrumentation (gated by `TEKMERION_CMR_DEBUG=1`)

All logging remains behind `cmr_dbg_enabled`; with the environment variable
unset no `Sys.time` measurements and no log messages are emitted, and the
returned theorems are unchanged. New explicit lines/tokens:

- `QUOT_QUIET_DONE elapsed_s=... rows=... candidates=...`
- `QUOT_EXACT_SKIP reason=... quiet_residual=no`
- `QUOT_CLOSE candidate=EXACT strategy=exact branch=exact reason=EXACT_MULTIPLE_CLOSE quiet_residual=yes residual=...`
  (via `cmr_q_dbg_exact_close`)
- `QUOT_SUCCESS idx=... atom=... candidate=... strategy=... branch=... branches=... reason=... elapsed_s=...`
  (via `cmr_q_dbg_quot_success`)
- `BRANCH_CLOSE atom=... strategy=... branch=... reason=FINISH_BRANCH|BRANCH_CONTRADICTION`
- `QUOT_BOUND_REUSE atom=... strategy=... side=lower|upper result=proved|failed ...`
- `QUOT_CAND_FAIL idx=... atom=... failed_obligations_total=...`
- `QUOT_CANDIDATES_EXHAUSTED candidates=...`
- `QUOT_SUMMARY close=... elapsed_s=... candidates=... candidate_attempts=... failed_obligations=... failed_obligation_cpu_s=... bound_reuse=... bound_fail_reuse=...`
- `OBLIGATION_FAIL atom=... strategy=... elapsed_s=... reason=...`
- `CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH|OUTER_RESIDUAL_FALLBACK`
- `OUTER_CLOSE reason=OUTER_EXACT_RESIDUAL|OUTER_CONTRADICTION|OUTER_BRANCH_CONTRADICTION`

The existing `QUIET_RESIDUAL <form>` line is retained. Branch labels are
reported both per leaf closure (`BRANCH_CLOSE`, one line per leaf context) and
as a unique ordered set in `QUOT_SUCCESS branches=...`.

### 3.2 Quotient-strategy range envelopes and bound reuse

Documented strategy envelopes (`cmr_q_strategy_envelope`):

| strategy | certified range |
|---|---|
| `none` | `0 <= r < p` |
| `add` | `-p <= r < p` |
| `sub` | `0 <= r < 2p` |
| `either` | `-p <= r < 2p` |

`cmr_q_bound_memo_prove` memoises lower/upper bound obligations in a
per-candidate cache keyed by the goal term (`aconv`), in the unchanged
rows/extra-facts/table context shared by the sequential strategies. An entry is
`(Some th, "")` for a proved bound or `(None, reason)` for a failed attempt;
cached proved theorems are returned directly and cached failures re-raise the
same failure without re-invoking the prover. The cache never produces a new
proof, and when logging is off it only changes how many times an identical
obligation is solved.

Measured on P256 (`QUOT_SUMMARY`): `bound_reuse=1` (the proved `-p <= r` lower
bound from `add` reused by `either`) and `bound_fail_reuse=23` (cached
identical failures across `none`/`sub` and `add`/`either`, including the 11
preceding candidates and the `sub` retry on `sum_s23`). Measured on x86 P521
control: `bound_reuse=3`, `bound_fail_reuse=35`.

Because cached failures still count as logical failed strategy attempts, P256
still has 47 `OBLIGATION_FAIL` entries, but only 24 of them invoke the solver
(the other 23 have `elapsed_s=0.000`); the same count relation holds on the x86
control (70 entries, 35 cached).

## 4. Cost of the 47 failed P256 obligations and earlier-construction question

All numbers below are read from the instrumented P256 debug log
(`arm_cmul_p256_debug_cmr_dbg.log`), not hand-derived from the old log.

- 47 `OBLIGATION_FAIL` entries; their recorded attempt times sum to
  **2.614 s** (`failed_obligation_cpu_s=2.619` in `QUOT_SUMMARY`, rounding of
  per-line 3-decimal values). 23 entries are cached-bound reuses with
  `elapsed_s=0.000`; 24 entries ran the solver (`>0` elapsed) and total 2.614 s.
- Before the successful candidate `idx=11` (`sum_s23`): 44 failures (11
  candidates × 4 strategies), recorded time **2.286 s**.
- On `sum_s23` itself: 3 failures (`add`, `none`, `sub`) totaling **0.328 s**;
  strategy `either` then succeeded in **85.732 s**.
- Branch-goal 1 accounting: quiet pass **2.298 s** + failed obligations
  **2.619 s** + successful `either` strategy **85.732 s** = **90.653 s**
  total. Branch-goal 2: quiet pass 1.056 s, exact close total 1.147 s.
- Therefore the 47 failed obligations are ~2.9% of branch 1's 90.653 s; the
  successful `either` branch proof (85.732 s) dominates (94.6%). Even moving
  `sum_s23` to the front of the candidate list would save at most ~2.286 s
  (the 44 preceding failed obligations, ~2.5% of branch 1); removing all 47
  failed obligations cannot reach branch 1 much earlier. The primary cost to
  reduce is the successful `either` branch closure itself (85.732 s), not the
  candidate search failures.
- Controlled attribution caveat: the new debug capture inner elapsed is
  138.871 s (outer 177.997 s) versus the historical T11.146.1 debug inner
  176.438 s (outer 208.803 s), but this is not a controlled no-reuse
  comparison (host load, inlined instrumentation size and other changes vary).
  The directly instrumented overhead of the failed obligations is the measured
  2.614 s, and bound reuse removed 24 repeated bound-solver invocations
  (1 proved + 23 failed) from the P256 search.

## 5. Witness-directed filtering assessment

The bounded deterministic concrete-witness filter for quotient candidates was
**not implemented** in this task. The existing `tools/bridge_cmul.ml` has
linear-form and bound machinery but no shared concrete word/nonlinear sampler
or evaluator that can produce validated observations from the decoded
premises/rows, and building one without guessing is a larger extension than
this task's instrumentation + bound-reuse scope. No witness-filter test was
added because the filter was not implemented.

Exact remaining work (next obstruction):

1. A deterministic, bounded sampler that generates boundary/structured/seeded
   inputs from the decoded premises/rows and distinguishes (a) concrete
   execution witnesses, (b) integer-abstraction assignments, and (c) rational
   assignments, with a validated classification tag.
2. A witness validator that checks the candidate residual and strategy
   envelope against guards, decoded equations, proved bounds, word widths,
   `word_join`/`word_subword`/`word_ushr`/`word_shl`/`word_and` masks, mixed
   widths, and nonlinear product/carry facts (including the product and carry
   rows present in these P256/P521 contexts), without treating a sample as a
   proof.
3. Integration as **deferral/deprioritisation only**: a covered candidate-
   strategy pair can be moved later (or deferred) but every required proof
   branch still runs when reached, and the existing deterministic search is
   the fallback whenever no applicable validated witness exists.
4. Tests for witness-class separation, validation refusal of invalid samples,
   no-proof-skipping control, and deterministic replay.

## 6. Selftests (exact commands and result lines)

All commands were run sequentially, one at a time, as
`free -g > ..._free.txt && tools/cap.sh --timeout 900 4G -- bash tests/<name>.sh`
with output stored in `research/receipts/t11_147_1_measurements/`.
All preflights reported `verdict=allow`; no cap or timeout fired.

| test | exact result line | cap line |
|---|---|---|
| `bridge_cmul_cert_selftest` | `OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=79 failures=0)` | `cap.sh: group=4011689 rc=0 sampled_group_peak_rss_kb=246404 max_process_vmhwm_kb=221640 elapsed_s=65.851` |
| `bridge_cmul_quot_selftest` | `OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)` | `cap.sh: group=4017249 rc=0 sampled_group_peak_rss_kb=270364 max_process_vmhwm_kb=245452 elapsed_s=69.384` |
| `simplex_zero_skip_selftest` | `OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)` | `cap.sh: group=4023384 rc=0 sampled_group_peak_rss_kb=9556 max_process_vmhwm_kb=4812 elapsed_s=0.499` |
| `t11_142_1_goal_directed_selftest` | `OK: t11_142_1_goal_directed_selftest (#   T11_142_1_GOALDIR_OK checks=27 failures=0)` | `cap.sh: group=4023600 rc=0 sampled_group_peak_rss_kb=256572 max_process_vmhwm_kb=231908 elapsed_s=68.546` |
| `t11_143_1_redundant_solve_selftest` | `OK: t11_143_1_redundant_solve_selftest (#     #   T11_143_1_REDUNDANT_SOLVE_OK checks=71 failures=0)` | `cap.sh: group=4032069 rc=0 sampled_group_peak_rss_kb=270268 max_process_vmhwm_kb=245472 elapsed_s=68.948` |
| `t11_145_2_compositional_word_normalisation_selftest` | `OK: t11_145_2_compositional_word_normalisation_selftest (#   T11_145_2_WORD_NORM_OK checks=62 failures=0)` | `cap.sh: group=4039732 rc=0 sampled_group_peak_rss_kb=268764 max_process_vmhwm_kb=243932 elapsed_s=68.820` |
| `t11_146_1_correction_selftest` | `OK: t11_146_1_correction_selftest (#   T11_146_1_CORRECTION_OK checks=60 failures=0 #   source_checks=7 kernel_checks=53)` | `cap.sh: group=4048536 rc=0 sampled_group_peak_rss_kb=268256 max_process_vmhwm_kb=243204 elapsed_s=69.258` |

### New T11.147.1 test

Command:
`free -g > ..._free.txt && tools/cap.sh --timeout 900 4G -- bash tests/t11_147_1_quotient_instrumentation_selftest.sh`

Exact result and cap lines:

```
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
cap.sh: group=4005934 rc=0 sampled_group_peak_rss_kb=265336 max_process_vmhwm_kb=240408 elapsed_s=65.912
```

Kernel checks (11): documented strategy names/envelopes; bound memoisation
(proved goal cached and reused across an `aconv`-identical goal; distinct goals
invoke the prover; failed bound cached and re-raised with the same reason
without re-solving; fresh cache re-solves; deterministic replay; cached
theorem keeps hypotheses/stamps); logging helpers callable under
`TEKMERION_CMR_DEBUG=1`. Log checks (2): exact `QUOT_SUCCESS ... strategy=either
... elapsed_s=0.125` and `QUOT_CLOSE ... reason=EXACT_MULTIPLE_CLOSE` lines.
Source checks (22): explicit tokens, strategy order `add`→`none`→`sub`→
`either`, bound memo helpers, and `QUIET_RESIDUAL` presence.

## 7. Captures (development kernel closure; no admission claim)

No official evaluator, expected-statement digest, adjudication, or admission is
claimed. `capture_outcome` still classifies the P256 outcome as `Residual`
(`verified_close:false`).

### 7.1 ARM P256 debug capture (permitted, 4G/900 s, sequential)

Command pattern (verbatim in measurements `arm_cmul_p256_debug_capture.out`):
`env TEKMERION_CMR_DEBUG=1 tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh --task arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --arch arm --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o --query /tmp/t11_147_1_query_cmul_p256_arm.txt --mode answer --emit-bin .../target/release/emit --outcome-bin .../target/release/capture_outcome --cap 4G --timeout 900 --workdir /tmp/t11_147_1_p256_dbg3`

Key stored lines:

```
wrote /tmp/t11_147_1_p256_dbg3/emitted.tactic ... bytes=725227
emitted tactic: ... sha256=7a574066a239b1c5a65ee1a46a786aa12644ce61d94d0c39005a8609836eda3b
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=f9901d69b330639dc98fd389aa875ff618402cebf48cab6c43dde7b326a208b0
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=4060823 rc=0 sampled_group_peak_rss_kb=305160 max_process_vmhwm_kb=305452 elapsed_s=138.871
CAPTURE_OUTCOME={"outcome":"Residual",...,"subgoals":0,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=4055869 rc=20 sampled_group_peak_rss_kb=950640 max_process_vmhwm_kb=928900 elapsed_s=177.997
```

`===CLOSED===` / `EMITTED_SUBGOALS=0` is a development kernel closure; the
outer cap exit is 20 because the outcome wrapper classifies it `Residual`.

### 7.2 x86 CMUL control: `x86.bignum_cmul_p521_alt`

The standard `capture_emitted.sh --arch x86` path was also tried first: the
ARM-only `target/release/emit` refused the x86 task id, and
`target/debug/emit_x86` with `capture_emitted.sh` failed in the wrapper at
`X86_CONV: can't find bytes_loaded .. .. bignum_cmul_p521_alt_tmc from ths`.
The established x86 measurement driver
(`research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh`)
was then used with the freshly emitted x86 tactic
(`bytes=693172`, `sha256=16c4a60651c16851f18470adb3fbbeff55c1b11b40e18ceb01ab47b670e440e2`,
from `target/debug/emit_x86`), 4G/900 s, sequential:

```
=== capture exit rc=0 ===
CMR_DBG QUOT_SUCCESS idx=17 atom=&(val (word_subword (word_join sum_s45 sum_s44) (9,64))) candidate=... strategy=sub branch=sub_ge branches=sub_lt,sub_ge reason=FINISH_BRANCH elapsed_s=198.808
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=204.538 candidates=52 candidate_attempts=18 failed_obligations=70 failed_obligation_cpu_s=2.523 bound_reuse=3 bound_fail_reuse=35 success_index=17 success_candidate=&(val (word_subword (word_join sum_s45 sum_s44) (9,64))) success_strategy=sub success_branches=sub_lt,sub_ge
CMR_DBG CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=4086135 rc=0 sampled_group_peak_rss_kb=521672 max_process_vmhwm_kb=521672 elapsed_s=300.895
cap.sh: group=4083121 rc=0 sampled_group_peak_rss_kb=981988 max_process_vmhwm_kb=901640 elapsed_s=341.358
```

Control closure: development kernel closure (`===CLOSED===`) via quotient-error
strategy `sub` on candidate index 17, with `bound_reuse=3` proved and 35
cached-failure bound reuses; inner elapsed 300.895 s, outer 341.358 s. No
official evaluator was run.

## 8. Honest remaining obstructions

- **Witness filter**: not implemented; see §5 for the exact sampler/validator
  and deferral-integration work remaining.
- **P256 cost centre**: the successful `either` branch closure (85.732 s)
  dominates branch 1; the 47 failed obligations cost 2.614 s (2.9%). Candidate
  reordering alone saves at most ~2.286 s on this capture. Reducing the
  successful branch proof cost (or proving it more directly) is the larger
  lever, not candidate ordering.
- **Admission**: P256 and the x86 control are development kernel closures only;
  `capture_outcome` still reports `Residual`/`verified_close:false` for P256
  and the x86 control used the measurement driver without outcome adjudication.
  No admission or official-evaluator claim is made.
- **x86 control wrapper**: `capture_emitted.sh --arch x86` currently fails to
  bind the x86 execution rule for this target (`X86_CONV` missing
  `bytes_loaded ... bignum_cmul_p521_alt_tmc`); the control used the established
  `run_capture.sh` driver instead. This wrapper gap is outside the write scope
  of this task.

## 9. Measurement inventory

`research/receipts/t11_147_1_measurements/SHA256SUMS.txt` lists every stored
measurement file with its SHA-256 digest. All files are smaller than
8,388,608 bytes (largest: `arm_cmul_p256_debug_cmr_dbg.log`, 46,947 bytes;
all capture output files are < 6 KB).
