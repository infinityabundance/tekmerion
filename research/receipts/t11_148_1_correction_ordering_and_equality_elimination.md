# T11.148.1 — Envelope correction-strategy ordering and provenance-carrying equality elimination

Status: **development receipt**. The quotient-ordering change is implemented,
tested and measured on ARM P256 (plus regression captures). Equality elimination
is implemented soundly in the rational certificate search, reconstructed
certificates are kernel-checked, and synthetic differential/measurement tests
pass. No admission claim, no official evaluator run, no refreeze, no commit or
push. Historical receipts are cited unchanged.

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging` at HEAD
`58b2bf23eb83368ace2185a1da91417ccdbb5178`. The orchestrator owns git; no commit
or branch change was made.

## 1. Files changed and scope

| File | SHA-256 |
|---|---|
| `tools/bridge_cmul.ml` | `791c86038fcf088103033cad19ab33e290113178ba0f8acf503b65a0538d9a64` |
| `tests/t11_148_1_ordering_selftest.sh` | `f648b6cf87bfeaef26944c21706795a7fefca477d64b6da314270cfc808c20ee` |
| `tests/t11_148_1_ordering_selftest_driver.ml` | `cc9f97e2be9f71eeb86a604ce05321015d2287a121a1a6d2a257ef642daa038d` |
| `tests/t11_148_2_equality_elimination_selftest.sh` | `08d085ca21695e84c8d71d4012d6a8fa20b0e3d293d740628bef11517161e612` |
| `tests/t11_148_2_equality_elimination_selftest_driver.ml` | `473b6e2180605fd12331a1c252bb35d1892b73abe0b10de47d028c7a51ba10be` |
| `research/receipts/t11_148_1_correction_ordering_and_equality_elimination.md` | this file |
| `research/receipts/t11_148_1_measurements/**` | hashes in `SHA256SUMS.txt` |

Only `tools/bridge_cmul.ml` was edited in the bridge tree; no other bridge,
`src/**`, `TODO.md`, `README.md`, `CHANGELOG.md`, evidence, ledger, answer,
observation, coverage or fixture file was edited. The two pre-existing
untracked files (`Tekmerion 898 proof compiler roadmap.md`,
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were
left untouched. No Python was invoked or probed; no `.py` file was touched.

`git diff --stat -- tools/bridge_cmul.ml` (stored at
`git_diff_stat.txt`; full diff stored at `bridge_cmul_t11_148.diff`, 845 lines,
39,178 bytes):

```
 tools/bridge_cmul.ml | 751 +++++++++++++++++++++++++++++++++++++++++++++++++++------------
 1 file changed, 625 insertions(+), 126 deletions(-)
```

## 2. Task A — envelope correction-strategy ordering

### 2.1 Implementation (`tools/bridge_cmul.ml`)

- Deterministic new default order (`cmr_q_envelope_pass_order =
  ["none"; "add"; "sub"; "either"]`): pass `none` over all quotient candidates
  first, then `add`, then `sub`, then `either`. Each pass scans candidates in
  the unchanged deterministic candidate order. The legacy per-candidate
  `add -> none -> sub -> either` policy is retained and selected only by
  `TEKMERION_CMR_ORDER=legacy` (`cmr_q_order_legacy`, default false;
  `cmr_q_order_name ()` reports `envelope` or `legacy`).
- Per-candidate bound caches are hoisted: `cmr_q_make_cand_caches` allocates one
  cache ref per candidate once for the whole search, and
  `cmr_q_cand_cache caches idx` is looked up on every pass. The T11.147
  `cmr_q_bound_memo_prove` memo therefore persists for the same
  candidate/context across envelope passes instead of being reallocated per
  visit.
- The exact-multiple closing route (`EXACT_MULTIPLE_CLOSE`), all refusal
  semantics, the bound-obligation memo and the legacy attempt order are
  unchanged. No task, register, modulus or atom literal is inspected; no
  routine-specific preference was added.
- Testable pure helpers added for deterministic scheduling:
  `cmr_q_strategy_envelope_rank`, `cmr_q_envelope_plan`,
  `cmr_q_legacy_plan`, `cmr_q_make_cand_caches`, `cmr_q_cand_cache`.

### 2.2 Ordering selftest (kernel)

`tests/t11_148_1_ordering_selftest.sh` extracts the `CMR_QUOT_STANDALONE`
block verbatim and runs the driver twice: default envelope order and
`TEKMERION_CMR_ORDER=legacy T11_148_EXPECT_LEGACY=1`.

Exact command (sequential, outer cap 4G / 700 s):

```
free -g > research/receipts/t11_148_1_measurements/selftest_t11_148_1_ordering_free.txt
tools/cap.sh --timeout 700 4G -- bash tests/t11_148_1_ordering_selftest.sh \
  > research/receipts/t11_148_1_measurements/selftest_t11_148_1_ordering.out 2>&1
```

Exact result and cap lines:

```
cap.sh: preflight memory available_gb=25 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
cap.sh: group=185642 rc=0 sampled_group_peak_rss_kb=269964 max_process_vmhwm_kb=241424 elapsed_s=136.491
```

Kernel checks cover: envelope rank `none < add=sub < either`; envelope plan
places every `none` pass across all candidates before `add`/`sub`/`either`;
legacy plan is per-candidate `add -> none -> sub -> either`; both env modes
behave as expected; hoisted per-candidate caches are distinct and each
candidate's bound is solved once across all four envelope passes; a fresh cache
does not reuse another candidate's cache.

### 2.3 ARM P256 controlled comparison (envelope vs legacy)

Both captures used the same emitter (reads `tools/bridge_cmul.ml` at run time;
emitted tactic bytes 747118, sha256
`a57853d16cb410e5b25e9f4c6428794230f4573f790e4e8e10cef7529107c115`) and the
same query/object, 4G/900 s inner cap, sequential, debug on. Commands are the
standard driver pattern recorded in the receipt:

```
env TEKMERION_CMR_DEBUG=1 tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh \
  --task arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --arch arm \
  --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o \
  --query /mnt/1tb_kingston/Tekmerion/research/receipts/t11_147_1_measurements/arm_cmul_p256_query.txt \
  --mode answer --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
  --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
  --cap 4G --timeout 900 --workdir /tmp/t11_148_1_p256_env

env TEKMERION_CMR_ORDER=legacy TEKMERION_CMR_DEBUG=1 tools/cap.sh --timeout 1100 4G -- \
  tools/capture_emitted.sh ... --workdir /tmp/t11_148_1_p256_leg
```

Measured results (from `arm_cmul_p256_envelope_console.log` and
`arm_cmul_p256_legacy_console.log`, capture outputs stored):

| field | envelope (default) | legacy (`TEKMERION_CMR_ORDER=legacy`) |
|---|---|---|
| branch-goal 1 strategy result | `QUOT_SUCCESS idx=12 atom=&(val sum_s19) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=16.537` | `QUOT_SUCCESS idx=11 atom=&(val sum_s23) strategy=either branch=either_pos_ge branches=either_neg,either_pos_lt,either_pos_ge reason=FINISH_BRANCH elapsed_s=82.157` |
| proved envelope (strategy) | `add`: `-p <= r < p` | `either`: `-p <= r < 2p` |
| leaf-branch closures (`BRANCH_CLOSE`) | 2 (`neg`, `pos`) | 5 (`either_neg` x2, `either_pos_lt` x2, `either_pos_ge`) |
| branch-goal 1 `QUOT_SUMMARY` | `close=QUOTIENT_STRATEGY_CLOSE elapsed_s=24.513 candidates=40 candidate_attempts=40 failed_obligations=52 failed_obligation_cpu_s=5.388 bound_reuse=0 bound_fail_reuse=0` | `close=QUOTIENT_STRATEGY_CLOSE elapsed_s=87.586 candidates=40 candidate_attempts=12 failed_obligations=47 failed_obligation_cpu_s=2.857 bound_reuse=1 bound_fail_reuse=23` |
| branch-goal 2 | `EXACT_MULTIPLE_CLOSE` (`QUOT_SUMMARY ... elapsed_s=1.340`) | `EXACT_MULTIPLE_CLOSE` (`QUOT_SUMMARY ... elapsed_s=1.342`) |
| inner capture cap line | `cap.sh: group=216415 rc=0 sampled_group_peak_rss_kb=294756 max_process_vmhwm_kb=294756 elapsed_s=68.187` | `cap.sh: group=225209 rc=0 sampled_group_peak_rss_kb=311484 max_process_vmhwm_kb=311832 elapsed_s=131.737` |
| outer cap line | `cap.sh: group=213019 rc=20 sampled_group_peak_rss_kb=1079908 max_process_vmhwm_kb=1035780 elapsed_s=111.552` | `cap.sh: group=222504 rc=20 sampled_group_peak_rss_kb=1052836 max_process_vmhwm_kb=1035640 elapsed_s=165.400` |

Both captures emit `===CLOSED===` / `EMITTED_SUBGOALS=0` and
`CAPTURE_OUTCOME={"outcome":"Residual",...,"subgoals":0,"verified_close":false}`
(outer `rc=20` is the outcome classifier, not a proof failure). Envelope order
closed ARM P256 48.3% faster in inner elapsed (68.187 s vs 131.737 s) by
selecting the `add` envelope on candidate 12 with 2 leaves instead of the
`either` envelope on candidate 11 with 5 leaves. Bound caches were hoisted and
are verified by the ordering selftest; on this P256 run `bound_reuse=0` and
`bound_fail_reuse=0` because the envelope passes reached different first
failing bounds than the legacy per-candidate sequence (not a cache lifetime
loss).

### 2.4 Regression captures (4G/900 s, sequential, all `===CLOSED===`)

| target | envelope inner / outer (cap lines verbatim) | comparison / notes |
|---|---|---|
| `arm.bignum_cmul_p384` | inner `cap.sh: group=246084 rc=0 sampled_group_peak_rss_kb=277884 max_process_vmhwm_kb=277884 elapsed_s=64.423`; outer `cap.sh: group=243494 rc=20 sampled_group_peak_rss_kb=1061952 max_process_vmhwm_kb=1035652 elapsed_s=98.343` | T11.145.2 historical inner 64.227 s (different bridge revision/host; closed, no outcome regression) |
| `arm.bignum_cmul_p521` | inner `cap.sh: group=320047 rc=0 sampled_group_peak_rss_kb=394220 max_process_vmhwm_kb=394220 elapsed_s=102.827`; outer `cap.sh: group=317436 rc=20 sampled_group_peak_rss_kb=1052140 max_process_vmhwm_kb=1034856 elapsed_s=136.923` | legacy current-code debug run inner `cap.sh: group=330028 rc=0 sampled_group_peak_rss_kb=388820 max_process_vmhwm_kb=388820 elapsed_s=97.848` (outer `group=327435 ... elapsed_s=131.589`); legacy selected `idx=17 ... strategy=sub branches=sub_lt,sub_ge elapsed_s=36.302`; envelope slightly slower (+5.0 s inner) due to full `none`/`add` passes, but closed with same outcome |
| `x86.bignum_cmul_p521_alt` | debug-on via the established `run_capture.sh` driver, tactic 715063 bytes sha256 `b5653fc638b79155ac1d9a9e0683aa242bd7f57e6d04aa00067b5eb30cf7a240`; inner `cap.sh: group=253580 rc=0 sampled_group_peak_rss_kb=530856 max_process_vmhwm_kb=530856 elapsed_s=292.857`; outer `cap.sh: group=251025 rc=0 sampled_group_peak_rss_kb=1037304 max_process_vmhwm_kb=1020116 elapsed_s=326.518` | selected `QUOT_SUCCESS idx=18 ... strategy=add branch=pos branches=neg,pos elapsed_s=203.607`; summary `elapsed_s=216.766 ... failed_obligations=70 ... bound_reuse=0 bound_fail_reuse=2`; T11.147 legacy historical inner 300.895 s (strategy `sub` idx 17, inner elapsed 204.538) — closed, no regression |

No official evaluator was run.

## 3. Task B — exact equality elimination with provenance

### 3.1 Implementation (`tools/bridge_cmul.ml`, `CMR_CERT_STANDALONE`)

- New provenance-carrying reducer (`cmr_cert_reduce_with_prov`,
  `cmr_cert_build_eq_basis`, `cmr_cert_get_eq_basis`) mirrors the existing
  `cmr_eliminate` pivot preference: unit coefficient first, then smaller
  absolute coefficient, then atoms occurring in fewer equality rows
  (deterministic, equality-only). Each basis row is normalized to pivot
  coefficient 1 and carries an exact rational provenance vector `P` over the
  original equality forms, `bf = sum_j P_j E_j`. Reducing a form `f` (initial
  provenance 0) produces `(fhat, T)` with `fhat = f + sum_j T_j E_j`, exact
  rational arithmetic throughout.
- For `n_eq > 0` (and `TEKMERION_CMR_EQ_ELIM` not `off`/`legacy`), the base
  rational LP is solved on the reduced forms `Ihat_i` and `nhat` over only the
  remaining atoms, with columns only for the inequality multipliers and the
  negated-goal multiplier. If reduced multipliers `mu_i`, `nu` are found, the
  original equality multipliers are reconstructed exactly as
  `lambda_j = sum_i mu_i T_ij + nu T_nj`, an exact pre-replay check verifies
  `sum_j lambda_j E_j + sum_i mu_i I_i + nu n = -1`, and an original-layout `z`
  is passed into the **existing** exact rational replay, denominator clearing
  and HOL proof construction. The kernel checks the reconstructed certificate
  over the original constraints; no elimination fact is trusted.
- Dependent equalities (reduced to `0 = 0`) are counted and skipped; an
  equality combination yielding a nonzero constant (`0 = c`) is detected as
  inconsistent and triggers the full-solver fallback. Reduced infeasibility,
  reconstruction mismatch, exceptions, and the disabled/no-equality path all
  fall back to the existing `solve_lp base_forms` full solver, preserving
  refusal semantics and deterministic limits. If the base certificate is not
  found, the existing Chvatal-Gomory cut machinery runs unchanged on the
  original integer forms: no integer rounding is applied to rationally
  transformed expressions.
- Applicable equality bases are cached under a bounded (64-entry) cache keyed
  by the ordered equality term list (`aconv` verification against hash
  collisions); cached bases are reused on repeated queries in the same
  equality context.
- Instrumentation (default off; gated by `TEKMERION_CMUL_STATS=1`, detailed
  per-query lines additionally by `TEKMERION_CMR_ELIM_STATS=1`): attempts, ok,
  inconsistent, fallback, cache hits, rank/pivots, dependent count, fill-in,
  provenance nonzeros, coefficient digit-string length before/after, elimination
  time, reduced-solve time, replay time; matrix rows/cols before/after and
  existing LP stats are also reported. `CMR_EQ_ELIM_SUMMARY` is emitted beside
  the existing `CMR_GD_SUMMARY`.

### 3.2 Equality-elimination differential and measurement selftest

`tests/t11_148_2_equality_elimination_selftest.sh` extracts the
`CMR_CERT_STANDALONE` block verbatim and runs every system with elimination
enabled and disabled, comparing outcome/theorem and checking kernel
certificates; run with `TEKMERION_CMR_ELIM_STATS=1 TEKMERION_CMUL_STATS=1`.

Exact command (sequential, outer cap 4G / 500 s):

```
free -g > research/receipts/t11_148_1_measurements/selftest_t11_148_2_equality_elimination_free.txt
tools/cap.sh --timeout 500 4G -- bash tests/t11_148_2_equality_elimination_selftest.sh \
  > research/receipts/t11_148_1_measurements/selftest_t11_148_2_equality_elimination.out 2>&1
```

Exact result and cap lines:

```
cap.sh: preflight memory available_gb=26 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
cap.sh: group=312069 rc=0 sampled_group_peak_rss_kb=247120 max_process_vmhwm_kb=222144 elapsed_s=63.173
```

All 11 differential systems gave the same theorem/outcome in both modes, and
every reconstructed certificate passed the kernel checks (no hypotheses,
bounded stamps, stacked implication, MP reaches goal):

```
T11_148_2_CASE name=feasible_eq outcome=success lp_on=1 lp_off=1 attempts=1 ok=1 inconsistent=0 fallback=0 cache_hits=0 pivots=1 rank_sum=1 dependent_sum=0 fillin_sum=0 max_coeff_chars=1 elim_seconds=0.000024 replay_seconds=0.000004 elapsed_on=0.002040 elapsed_off=0.001418
T11_148_2_CASE name=infeasible_eq outcome=failure lp_on=2 lp_off=1 attempts=1 ok=0 inconsistent=0 fallback=1 cache_hits=0 pivots=1 rank_sum=1 dependent_sum=0 fillin_sum=0 max_coeff_chars=1 elim_seconds=0.000022 replay_seconds=0.000000 elapsed_on=0.000716 elapsed_off=0.000726
T11_148_2_CASE name=dependent_eq outcome=success lp_on=1 lp_off=1 attempts=1 ok=1 inconsistent=0 fallback=0 cache_hits=0 pivots=2 rank_sum=2 dependent_sum=1 fillin_sum=0 max_coeff_chars=1 elim_seconds=0.000040 replay_seconds=0.000005 elapsed_on=0.002161 elapsed_off=0.001477
T11_148_2_CASE name=zero_equality outcome=success lp_on=1 lp_off=1 attempts=1 ok=1 inconsistent=0 fallback=0 cache_hits=0 pivots=0 rank_sum=0 dependent_sum=1 fillin_sum=0 max_coeff_chars=1 elim_seconds=0.000011 replay_seconds=0.000003 elapsed_on=0.001762 elapsed_off=0.001362
T11_148_2_CASE name=inconsistent_eq outcome=success lp_on=1 lp_off=1 attempts=1 ok=0 inconsistent=1 fallback=1 cache_hits=0 pivots=0 rank_sum=1 dependent_sum=0 fillin_sum=0 max_coeff_chars=0 elim_seconds=0.000014 replay_seconds=0.000003 elapsed_on=0.001483 elapsed_off=0.001200
T11_148_2_CASE name=rational_eq outcome=success lp_on=1 lp_off=1 attempts=1 ok=1 inconsistent=0 fallback=0 cache_hits=0 pivots=1 rank_sum=1 dependent_sum=0 fillin_sum=0 max_coeff_chars=1 elim_seconds=0.000021 replay_seconds=0.000005 elapsed_on=0.002239 elapsed_off=0.001479
T11_148_2_CASE name=fill_in_eq outcome=success lp_on=1 lp_off=1 attempts=1 ok=1 inconsistent=0 fallback=0 cache_hits=0 pivots=1 rank_sum=1 dependent_sum=0 fillin_sum=1 max_coeff_chars=1 elim_seconds=0.000024 replay_seconds=0.000005 elapsed_on=0.002103 elapsed_off=0.001435
T11_148_2_CASE name=coeff_growth_eq outcome=success lp_on=1 lp_off=1 attempts=1 ok=1 inconsistent=0 fallback=0 cache_hits=0 pivots=1 rank_sum=1 dependent_sum=0 fillin_sum=0 max_coeff_chars=3 elim_seconds=0.000022 replay_seconds=0.000005 elapsed_on=0.002283 elapsed_off=0.001487
T11_148_2_CASE name=equality_goal outcome=success lp_on=2 lp_off=2 attempts=2 ok=2 inconsistent=0 fallback=0 cache_hits=1 pivots=2 rank_sum=2 dependent_sum=0 fillin_sum=0 max_coeff_chars=1 elim_seconds=0.000042 replay_seconds=0.000008 elapsed_on=0.003745 elapsed_off=0.002644
T11_148_2_CASE name=cuts_no_eq outcome=success lp_on=2 lp_off=2 attempts=0 ok=0 inconsistent=0 fallback=0 cache_hits=0 pivots=0 rank_sum=0 dependent_sum=0 fillin_sum=0 max_coeff_chars=0 elim_seconds=0.000000 replay_seconds=0.000000 elapsed_on=0.003406 elapsed_off=0.003058
T11_148_2_CASE name=cuts_with_eq outcome=success lp_on=3 lp_off=2 attempts=1 ok=0 inconsistent=0 fallback=1 cache_hits=0 pivots=1 rank_sum=1 dependent_sum=0 fillin_sum=0 max_coeff_chars=1 elim_seconds=0.000025 replay_seconds=0.000004 elapsed_on=0.003645 elapsed_off=0.003146
T11_148_2_MEASURE name=eq_batch reps=40 elapsed_on=0.061612 elapsed_off=0.060192 lp_on=40 lp_off=40 attempts=40 ok=40 cache_hits=39 pivots=80 rank_sum=80 dependent_sum=0 fillin_sum=0 max_coeff_chars=3 elim_seconds=0.000854 replay_seconds=0.000205 lp_rows_on=80 lp_cols_on=120 lp_rows_off=160 lp_cols_off=280
```

Selected detailed metric lines from the same run:

```
CMR_ELIM eqs=1 status=success rank=1 dependent=0 pivots=1 cache_hit=0 rows_before=3 rows_after=2 cols_before=4 cols_after=2 fill_in=0 prov_nnz=1 coeff_chars_before=1 coeff_chars_after=1 elim_seconds=0.000024 reduced_solve_seconds=0.000025 replay_seconds=0.000004
CMR_ELIM eqs=3 status=success rank=2 dependent=1 pivots=2 cache_hit=0 rows_before=4 rows_after=2 cols_before=8 cols_after=2 fill_in=0 prov_nnz=2 coeff_chars_before=1 coeff_chars_after=1 elim_seconds=0.000040 reduced_solve_seconds=0.000022 replay_seconds=0.000005
CMR_ELIM eqs=1 status=success rank=0 dependent=1 pivots=0 cache_hit=0 rows_before=2 rows_after=2 cols_before=4 cols_after=2 fill_in=0 prov_nnz=0 coeff_chars_before=1 coeff_chars_after=1 elim_seconds=0.000011 reduced_solve_seconds=0.000023 replay_seconds=0.000003
CMR_ELIM eqs=2 status=inconsistent rank=1 dependent=0 pivots=1 cache_hit=0 rows_before=3 rows_after=3 cols_before=5 cols_after=1 fill_in=0 prov_nnz=0 coeff_chars_before=1 coeff_chars_after=1 elim_seconds=0.000014 reduced_solve_seconds=0.000000 replay_seconds=0.000003
CMR_ELIM eqs=1 status=success rank=1 dependent=0 pivots=1 cache_hit=0 rows_before=4 rows_after=3 cols_before=4 cols_after=2 fill_in=1 prov_nnz=1 coeff_chars_before=1 coeff_chars_after=1 elim_seconds=0.000024 reduced_solve_seconds=0.000027 replay_seconds=0.000005
```

Measurement summary: equality elimination reduced the LP matrix dimensions on
the repeated-query batch from rows 160 / cols 280 (full solver, 40 calls) to
rows 80 / cols 120 (reduced, 40 calls), with 39/40 basis-cache hits. Pivots
equal rank; dependent equalities are reported (rank 2, dependent 1; rank 0,
dependent 1); fill-in is measured (case `fill_in_eq` records `fill_in=1`);
coefficient growth is measured (`coeff_growth_eq` records
`coeff_chars_after=3` from rational `3/2`); elimination and replay times are
reported per call and in the batch. On these deliberately tiny systems the
wall times are dominated by HOL term construction (elapsed_on 0.061612 s vs
elapsed_off 0.060192 s, 40 reps), so the timing comparison is neutral while
the matrix reduction is exact. Infeasible reduced bases fall back to the full
solver by design (e.g. `infeasible_eq` lp_on=2 vs lp_off=1; `cuts_with_eq`
lp_on=3 vs lp_off=2), preserving identical outcomes and integer-cut semantics.

## 4. Existing selftests (unchanged; all pass on the final bridge)

All commands were run sequentially, one at a time, as
`free -g > ..._free.txt && tools/cap.sh --timeout 400 4G -- bash tests/<test>.sh`.
Exact result and cap lines (stored under
`research/receipts/t11_148_1_measurements/selftest_*.out`):

| test | exact result line | exact cap line |
|---|---|---|
| `bridge_cmul_cert_selftest` | `OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=79 failures=0)` | `cap.sh: group=274366 rc=0 sampled_group_peak_rss_kb=257488 max_process_vmhwm_kb=232880 elapsed_s=63.718` |
| `bridge_cmul_quot_selftest` | `OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)` | `cap.sh: group=279575 rc=0 sampled_group_peak_rss_kb=269980 max_process_vmhwm_kb=245168 elapsed_s=66.500` |
| `simplex_zero_skip_selftest` | `OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)` | `cap.sh: group=285013 rc=0 sampled_group_peak_rss_kb=9568 max_process_vmhwm_kb=4828 elapsed_s=0.440` |
| `t11_142_1_goal_directed_selftest` | `OK: t11_142_1_goal_directed_selftest (#   T11_142_1_GOALDIR_OK checks=27 failures=0)` | `cap.sh: group=285230 rc=0 sampled_group_peak_rss_kb=258260 max_process_vmhwm_kb=233596 elapsed_s=63.590` |
| `t11_143_1_redundant_solve_selftest` | `OK: t11_143_1_redundant_solve_selftest (#     #   T11_143_1_REDUNDANT_SOLVE_OK checks=71 failures=0)` | `cap.sh: group=290498 rc=0 sampled_group_peak_rss_kb=272540 max_process_vmhwm_kb=247736 elapsed_s=67.453` |
| `t11_145_2_compositional_word_normalisation_selftest` | `OK: t11_145_2_compositional_word_normalisation_selftest (#   T11_145_2_WORD_NORM_OK checks=62 failures=0)` | `cap.sh: group=295995 rc=0 sampled_group_peak_rss_kb=268432 max_process_vmhwm_kb=243604 elapsed_s=65.487` |
| `t11_146_1_correction_selftest` | `OK: t11_146_1_correction_selftest (#   T11_146_1_CORRECTION_OK checks=60 failures=0 #   source_checks=7 kernel_checks=53)` | `cap.sh: group=301326 rc=0 sampled_group_peak_rss_kb=268012 max_process_vmhwm_kb=243124 elapsed_s=65.689` |
| `t11_147_1_quotient_instrumentation_selftest` | `OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)` | `cap.sh: group=306661 rc=0 sampled_group_peak_rss_kb=265392 max_process_vmhwm_kb=240632 elapsed_s=64.718` |

Every preflight line was `verdict=allow`; no memory cap or timeout fired.

## 5. Honest remaining blockers and limits

- Equality elimination accelerates only the **rational base certificate
  search**. It intentionally does not apply integer rounding to rationally
  transformed expressions; Chvatal-Gomory cuts remain over the original integer
  forms. When a system with equalities is rationally base-infeasible (or the
  reconstructed certificate fails pre-replay), the implementation falls back
  to the full solver, so those calls can incur one extra reduced LP solve
  (`cuts_with_eq`: lp_on 3 vs lp_off 2). This is deliberate fail-closed
  behaviour, not a regression in outcome.
- Because reduced infeasibility falls back to the full solver, the main
  acceleration is experienced on feasible equality systems with matrix
  reduction (batch: rows 160→80, cols 280→120). The provided measurement
  systems are small, so wall-clock differences there are dominated by HOL term
  construction; a large-scale equality-rich capture measurement was not run in
  this task.
- The basis cache is intentionally bounded and keyed by the exact ordered
  equality term list (with `aconv` collision verification); it reuses bases for
  repeated queries under the same equality context only, not for different
  equality subsets/orderings.
- Existing `cmr_eliminate` (shared with goal-directed premise selection) was
  left unchanged; the provenance-carrying reducer lives inside
  `CMR_CERT_STANDALONE` and mirrors its pivot preference, because the certificate
  block is extracted standalone by the selftests and needs exact provenance.
- P256 envelope ordering is 48.3% faster in inner elapsed on the controlled
  comparison; P521 showed a small +5.0 s inner elapsed increase (102.827 s vs
  97.848 s legacy) from the broader `none`/`add` sweep across all candidates,
  with identical closure outcome. P384 and x86 P521 alt closed with no outcome
  regression.
- No admission, expected-statement, official-evaluator or freeze claim is
  made; captures are development kernel closures (`capture_outcome` reports
  `Residual`/`verified_close:false` when invoked).
