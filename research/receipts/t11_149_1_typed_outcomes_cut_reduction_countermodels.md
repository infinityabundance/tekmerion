# T11.149.1 — Typed certificate-search outcomes, reduced integer-cut certificates, rational countermodels

Status: **development receipt**. Typed outcome separation, reduced-search
short-circuiting, reduced integer-cut certificate reconstruction, bounded exact
Farkas countermodel extraction/validation, gated elimination diagnostics and
reduced premise-bundle caching are implemented in `tools/bridge_cmul.ml`. All
required existing selftests pass unchanged and the new `t11_149_1` selftest
passes. Two controlled captures (ARM P256 and x86 P521-alt) closed with the new
bridge. No official evaluator, no refreeze, no admission claim, no commit or
push.

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging` at HEAD
`bf5abcb64b0ff97daa3f494badb6714c98518660`. The orchestrator owns git; no branch
change or commit was made. No Python was invoked or probed; no `.py` file was
touched. Only `tools/bridge_cmul.ml` was edited in the bridge tree; no other
bridge, `src/**`, `TODO.md`, `README.md`, `CHANGELOG.md`, evidence, ledger,
answer, observation, coverage or fixture file was edited. The two pre-existing
untracked files (`Tekmerion 898 proof compiler roadmap.md`,
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were
left untouched.

## 1. Files changed and scope

| File | SHA-256 |
|---|---|
| `tools/bridge_cmul.ml` | `75f25055c69be073604df4e356d4beb9ec063d4b3fecd213147c64fce14b033f` |
| `tests/t11_149_1_typed_outcomes_cut_reduction_selftest.sh` | `1f9f8c0e0c80a449088237cac19d857ec9bf0a5cadb3e587d6dd13630ba613d7` |
| `tests/t11_149_1_typed_outcomes_cut_reduction_selftest_driver.ml` | `fe877b34bfc99ea0e93f9255ba1a68447ecbb0a4f9f416dc02770a765ce53b70` |
| `research/receipts/t11_149_1_typed_outcomes_cut_reduction_countermodels.md` | this file |
| `research/receipts/t11_149_1_measurements/**` | hashes in `SHA256SUMS.txt` |

`git diff --stat -- tools/bridge_cmul.ml` (full diff at
`research/receipts/t11_149_1_measurements/bridge_cmul_t11_149.diff`, 854 lines):

```
 tools/bridge_cmul.ml | 713 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----------
 1 file changed, 615 insertions(+), 98 deletions(-)
```

## 2. Implementation (`tools/bridge_cmul.ml`, `CMR_CERT_STANDALONE`)

### 2.1 Typed solver outcomes (task 1)

- The legacy `cmr_cert_lp_feasible` is kept **verbatim** because
  `tests/simplex_zero_skip_selftest.sh` extracts it standalone and compares its
  exact `Some/None` outcome and failure messages against a dense reference. A
  typed solver `cmr_cert_lp_typed` mirrors the same exact rational Phase-I
  simplex (same pivot choice, ratio test, Bland transition at 2000 iterations,
  budget 20000, sign normalisation and primal replay) and returns one of three
  tagged tuples (standard variant type declarations are rejected by the HOL
  Light camlp5r parser used for the extracted block):
  - `("feasible", z, "")` — completed Phase-I with artificial sum zero;
  - `("infeasible", eta, "")` — completed Phase-I with positive artificial sum;
    `eta` is an exact rational Farkas vector over the **original** rows, obtained
    from the final tableau's artificial-column reduced costs with RHS sign
    normalisation undone and replayed independently (`eta^T A >= 0`,
    `eta^T b < 0`) before return;
  - `("inconclusive", [||], msg)` — iteration budget, structural mismatch,
    ratio-test failure, negative solution or primal/dual replay mismatch.
    Exhaustion and restoration mismatches are never classified as infeasibility.
- `cmr_cert_lp_max_iterations` defaults to 20000 (same as the legacy solver) and
  is a ref only so the new selftest can force a bounded exhaustion case without
  changing production defaults.
- `solve_lp`/`solve_reduced` and `cmr_cert_nonneg` propagate the three certificate
  outcomes (`"found"`, `"infeasible"`, `"inconclusive"` in a 4-tuple); unexpected
  failures become `"inconclusive"`. Iteration-limit failure from the full solver
  still raises its `Failure` message (not `CMR_CERT_NOMATCH`).
- When equality elimination is enabled, the equality basis is consistent
  (`status = 0`) and the reduced search is conclusively `"infeasible"`, the full
  rational certificate solve is **skipped** (`cmr_stat_elim_full_skipped`) and
  control proceeds directly to integer-cut reasoning; if no integer cuts are
  generated the existing `CMR_CERT_NOMATCH` refusal is returned. `"inconclusive"`,
  inconsistent equality bases and reconstruction mismatches still fall back to
  the full rational solver deterministically.

### 2.2 Reduced integer-cut certificate search (task 2)

- Chvátal–Gomory cuts are generated exactly as before from the original integer
  forms (unchanged code path), with their original integer semantics and proof
  nodes. No integer rounding is applied to rationally transformed expressions.
- When an exact equality basis is available, each cut form `C_k` is reduced
  through the same basis with provenance (`cmr_cert_reduce_with_prov`), giving
  `Chat_k = C_k + sum_j S_kj E_j` (`S_kj` array). The reduced LP is solved over
  the already-reduced inequality forms plus the reduced cuts and reduced negated
  goal (`solve_reduced`).
- The returned multipliers `mu_j` (inequalities), `gamma_k` (cuts), `nu` (goal)
  reconstruct the original equality multipliers exactly as
  `lambda_j = sum_i mu_i T_ij + sum_k gamma_k S_kj + nu T_nj`, where `T_ij` is
  the inequality provenance and `T_nj` the negated-goal provenance `nprov`.
  The certificate is replayed exactly over the original equalities,
  inequalities and cuts (`sum lambda E + sum mu I + sum gamma C + nu n = -1`),
  nonnegative multipliers are checked, and the original-layout `z` is handed to
  the **unchanged** exact rational replay, denominator clearing, cut proof
  construction and HOL kernel proof path.
- Dependent equalities (`rank < n_eq`, zero reduced form) are counted and
  skipped. Inconsistent equalities (`status <> 0`) yield no elimination info and
  fall back deterministically to the full solver/cut solve. Reduced cut
  reconstruction failures or `"inconclusive"` results fall back deterministically
  to the full cut LP (`cmr_stat_elim_cut_full_fallback`); a conclusive reduced
  cut `"infeasible"` returns `CMR_CERT_NOMATCH` directly (exact elimination
  preserves feasibility). The new selftest exercises a cuts-with-equality system
  whose cut certificate is reconstructed and kernel-checked (`cut_reduced=1`,
  `cut_fallback=0`).

### 2.3 Rational countermodel extraction and validation (task 3)

- `cmr_cert_lp_typed` extracts the Farkas dual from the final Phase-I tableau
  (`y~_i = obj.(ncols+i) - 1`, `eta_i = sign_i * y~_i`), undoes RHS sign
  normalisation and independently replays `eta^T A >= 0`, `eta^T b < 0`.
- `cmr_cert_dual_assignment` normalises `eta` by its last (constant-row) entry
  to obtain an exact rational assignment to the LP atoms;
  `cmr_cert_validate_assignment` checks every original equality form (= 0),
  every original inequality form (>= 0) and the negated goal form (>= 0) before
  any use. `cmr_cert_validate_reduced_assignment` checks the reduced forms and
  reduced goal.
- For reduced-space countermodels, `cmr_cert_lift_assignment` back-substitutes
  the triangular equality basis in reverse (`x = x0 + N y`, pivot coefficient 1)
  and the lifted full assignment is validated against all original equalities,
  inequalities and the negated goal (for cut-phase countermodels, also the cuts).
- Validation counters (`cmr_stat_elim_cm_checked/valid/invalid`) are diagnostic
  only; the classification and proof decisions do not depend on a countermodel.
  Rational non-entailment is **never** treated as integer or executable
  non-entailment: in the cuts-with-equality selftest the base rational
  countermodel validates (`cm_checked=1 cm_valid=1 cm_invalid=0`) and the system
  still closes via the original integer CG cuts in the kernel.

### 2.4 Gated diagnostic-only computations (task 4)

- Inside `elim_attempt` every diagnostic quantity listed in the brief (original
  and transformed form nonzero counts/coefficient sizes, matrix rows/columns
  before/after, basis and reduced fill-in, provenance nonzeros, maximum
  coefficient string length) is now computed **only** when
  `!cmr_elim_stats_enabled` is true; the `if diag_on` guard wraps the
  computations themselves, not just the report printing. `cmr_stat_elim_diag_work`
  counts guarded diagnostic blocks. The selftest measures
  `diag_off=0 fillin_off=0 maxchars_off=0` versus
  `diag_on=2 fillin_on=1 maxchars_on=1`.
- Exact provenance, result semantics and deterministic behaviour are unchanged
  when the detailed switch is off; stats that are structural (`rank`, `dependent`,
  timing) are still updated only under the existing `cmr_stat_enabled` gate.

### 2.5 Amortised reduced premise bundles (task 5)

- Added a bounded (32-entry) cache `cmr_cert_red_prem_cache` keyed by
  `Hashtbl.hash_param 12 128 (eq_terms, ineq_terms)`, with `aconv` verification
  of **both** ordered equality and inequality term lists against collisions. It
  stores the reduced inequality forms and their exact provenance arrays.
- Repeated queries with the same equality/inequality context and a changed
  negated goal reuse the transformed premises and provenance
  (`cmr_cert_get_red_prem`), while changed contexts miss and recompute. The cache
  is cleared together with the basis cache by `cmr_cert_eq_basis_cache_clear`.
  Selftest: 24 alternating goal queries gave `prem_hits=23 prem_misses=1`
  (`basis_cache_hits=23`), and a changed-context query produced a second miss
  with the same outcome as the full solver.

## 3. New selftest and LP-call reduction evidence

`tests/t11_149_1_typed_outcomes_cut_reduction_selftest.sh` extracts the
`CMR_CERT_STANDALONE` block verbatim, prepends
`tests/bridge_cmul_cert_shim.ml` and runs
`tests/t11_149_1_typed_outcomes_cut_reduction_selftest_driver.ml` in the real
HOL Light kernel with `TEKMERION_CMUL_STATS=1`. All terms are abstract variables
and small constants. Checks cover typed LP outcomes (feasible/infeasible Farkas
dual/budget exhaustion/structural mismatch and legacy-interface preservation),
skipping the redundant full rational solve, reduced cut certificate kernel
replay, dependent/inconsistent fallback, gated diagnostics, premise-cache hits
and context change, countermodel validation, and `Inconclusive` not being
reported as `NOMATCH`.

Exact command (sequential, outer cap 4G / 500 s), output stored at
`research/receipts/t11_149_1_measurements/selftest_t11_149_1_typed_outcomes_cut_reduction_selftest.out`:

```
free -g > research/receipts/t11_149_1_measurements/selftest_t11_149_1_typed_outcomes_cut_reduction_selftest_free.txt
tools/cap.sh --timeout 500 4G -- bash tests/t11_149_1_typed_outcomes_cut_reduction_selftest.sh \
  > research/receipts/t11_149_1_measurements/selftest_t11_149_1_typed_outcomes_cut_reduction_selftest.out 2>&1
```

Exact result and cap lines:

```
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
cap.sh: group=640738 rc=0 sampled_group_peak_rss_kb=255984 max_process_vmhwm_kb=231328 elapsed_s=64.876
```

Measurement lines from that run:

```
T11_149_1_CASE name=skip_redundant_full outcome=failure lp_on=1 lp_off=1 rat_inf=1 full_skipped=1 fallback=1 cm_checked=1 cm_valid=1 cm_invalid=0
T11_149_1_CASE name=cuts_reduced outcome=success lp_on=2 lp_off=2 cut_reduced=1 cut_fallback=0 rat_inf=1 full_skipped=1 cm_checked=1 cm_valid=1 cm_invalid=0
T11_149_1_CASE name=dependent_eq outcome=success lp=1 rank_sum=2 dependent_sum=1
T11_149_1_CASE name=inconsistent_eq outcome=success lp=1 inconsistent=1 fallback=1
T11_149_1_MEASURE name=gated_diag diag_off=0 diag_on=2 fillin_off=0 fillin_on=1 maxchars_off=0 maxchars_on=1 ok_on=1
T11_149_1_MEASURE name=prem_cache reps=24 attempts=24 ok=24 prem_hits=23 prem_misses=1 basis_cache_hits=23 lp_calls=24
T11_149_1_CASE name=inconclusive outcome=failure msg_budget=1 elim_inconclusive=1 full_skipped=0 restored=success
```

LP-call reduction against the pre-T11.149 implementation is visible in the
unchanged `t11_148_2` differential measurements
(`research/receipts/t11_149_1_measurements/selftest_t11_148_2_equality_elimination_selftest.out`):
on the rationally base-infeasible equality system `infeasible_eq`, elimination
now uses `lp_on=1` (previously `2`; the redundant full rational solve is gone);
on the cut system `cuts_with_eq`, `lp_on=2` (previously `3`) with the cut
certificate reconstructed in the reduced space and kernel-checked. The new
selftest independently asserts `full_skipped=1` and `lp_on=1` / `lp_on=2`.

Exact lines from the re-run of `t11_148_2`:

```
T11_148_2_CASE name=infeasible_eq outcome=failure lp_on=1 lp_off=1 attempts=1 ok=0 inconsistent=0 fallback=1 cache_hits=0 pivots=1 rank_sum=1 dependent_sum=0 fillin_sum=0 max_coeff_chars=1 ...
T11_148_2_CASE name=cuts_with_eq outcome=success lp_on=2 lp_off=2 attempts=1 ok=0 inconsistent=0 fallback=1 cache_hits=0 pivots=1 rank_sum=1 dependent_sum=0 fillin_sum=0 max_coeff_chars=1 ...
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
```

## 4. Existing selftests (unchanged; all pass on the final bridge)

Each command was run sequentially as
`free -g > research/receipts/t11_149_1_measurements/selftest_<name>_free.txt && tools/cap.sh --timeout 500 4G -- bash tests/<name>.sh > research/receipts/t11_149_1_measurements/selftest_<name>.out 2>&1`.
Every preflight line recorded `verdict=allow` (available memory at the runs was
13–26 GiB); no cap or timeout fired.

| test | exact result line | exact cap line |
|---|---|---|
| `bridge_cmul_cert_selftest` | `OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=79 failures=0)` | `cap.sh: group=624001 rc=0 sampled_group_peak_rss_kb=258120 max_process_vmhwm_kb=234248 elapsed_s=80.523` |
| `bridge_cmul_quot_selftest` | `OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)` | `cap.sh: group=536875 rc=0 sampled_group_peak_rss_kb=269452 max_process_vmhwm_kb=244884 elapsed_s=67.633` |
| `simplex_zero_skip_selftest` | `OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)` | `cap.sh: group=553174 rc=0 sampled_group_peak_rss_kb=9568 max_process_vmhwm_kb=4820 elapsed_s=0.432` |
| `t11_142_1_goal_directed_selftest` | `OK: t11_142_1_goal_directed_selftest (#   T11_142_1_GOALDIR_OK checks=27 failures=0)` | `cap.sh: group=553394 rc=0 sampled_group_peak_rss_kb=261192 max_process_vmhwm_kb=236776 elapsed_s=63.792` |
| `t11_143_1_redundant_solve_selftest` | `OK: t11_143_1_redundant_solve_selftest (#     #   T11_143_1_REDUNDANT_SOLVE_OK checks=71 failures=0)` | `cap.sh: group=563424 rc=0 sampled_group_peak_rss_kb=276440 max_process_vmhwm_kb=251644 elapsed_s=68.167` |
| `t11_145_2_compositional_word_normalisation_selftest` | `OK: t11_145_2_compositional_word_normalisation_selftest (#   T11_145_2_WORD_NORM_OK checks=62 failures=0)` | `cap.sh: group=579279 rc=0 sampled_group_peak_rss_kb=268200 max_process_vmhwm_kb=243444 elapsed_s=65.943` |
| `t11_146_1_correction_selftest` | `OK: t11_146_1_correction_selftest (#   T11_146_1_CORRECTION_OK checks=60 failures=0 #   source_checks=7 kernel_checks=53)` | `cap.sh: group=593828 rc=0 sampled_group_peak_rss_kb=268132 max_process_vmhwm_kb=243168 elapsed_s=66.155` |
| `t11_147_1_quotient_instrumentation_selftest` | `OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)` | `cap.sh: group=602930 rc=0 sampled_group_peak_rss_kb=263912 max_process_vmhwm_kb=238988 elapsed_s=64.938` |
| `t11_148_1_ordering_selftest` | `OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)` | `cap.sh: group=609185 rc=0 sampled_group_peak_rss_kb=267420 max_process_vmhwm_kb=240516 elapsed_s=144.099` |
| `t11_148_2_equality_elimination_selftest` | `OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)` | `cap.sh: group=631808 rc=0 sampled_group_peak_rss_kb=259372 max_process_vmhwm_kb=234636 elapsed_s=73.918` |

## 5. Controlled captures (no official evaluator)

### 5.1 ARM P256

Exact command (sequential, outer 4G / 1100 s, inner capture cap 4G / 900 s; log
at `research/receipts/t11_149_1_measurements/arm_cmul_p256_capture.out`):

```
env TEKMERION_CMR_DEBUG=1 tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh \
  --task arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --arch arm \
  --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o \
  --query /mnt/1tb_kingston/Tekmerion/research/receipts/t11_147_1_measurements/arm_cmul_p256_query.txt \
  --mode answer --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
  --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
  --cap 4G --timeout 900 --workdir /tmp/t11_149_1_p256
```

Observed result:

```
emitted tactic: /tmp/t11_149_1_p256/emitted.tactic bytes=770528 sha256=0682fc625f241de15cfdd7e717542e41422b46709cdb07b9fce39f75a2d2a85f
=== capture exit rc=0 ===
===CLOSED===
cap.sh: group=652058 rc=0 sampled_group_peak_rss_kb=260108 max_process_vmhwm_kb=260120 elapsed_s=51.278
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"ec2ea73eb8505db6da361fd46f842c4bf9e981ee2ef513bd63f44432bb3d26b8","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=649379 rc=20 sampled_group_peak_rss_kb=1069968 max_process_vmhwm_kb=1052584 elapsed_s=86.011
```

Inner closure time 51.278 s (T11.148 envelope reference on the same target:
inner 68.187 s; different host load/revision context, reported as observed).
The outer `rc=20` is the `capture_emitted` residual-outcome classifier, not a
proof failure; the kernel stack closed with zero subgoals.

### 5.2 x86 P521-alt

Emit and capture commands (sequential; artifacts under
`research/receipts/t11_149_1_measurements/x86_cmul_p521_alt_*.out`):

```
tools/cap.sh --timeout 120 2G -- target/release/emit_x86 \
  --task x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT --mode answer \
  --out /tmp/t11_149_1_x86_p521_alt.tactic

env TEKMERION_CMR_DEBUG=1 tools/cap.sh --timeout 1100 4G -- \
  research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
  --task x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT --arch x86 \
  --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p521/bignum_cmul_p521_alt.o \
  --query /mnt/1tb_kingston/Tekmerion/research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/query_cmul_p521_alt.txt \
  --tactic /tmp/t11_149_1_x86_p521_alt.tactic \
  --workdir /tmp/t11_149_1_x86_p521_env --cap 4G --timeout 900
```

Observed result:

```
wrote /tmp/t11_149_1_x86_p521_alt.tactic mode=answer ... bytes=738473
tactic=/tmp/t11_149_1_x86_p521_alt.tactic sha256=e8a21359732d64568e6093ef9b0b945fdf5576487728947c08fc9300a2602a7b bytes=738473
=== capture exit rc=0 ===
CMR_DBG QUOT_SUCCESS idx=18 atom=&(val (word_subword (word_join sum_s45 sum_s44) (9,64))) candidate=&(val (word_subword (word_join sum_s45 sum_s44) (9,64))) strategy=add branch=pos branches=neg,pos reason=FINISH_BRANCH elapsed_s=20.119
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=30.716 candidates=52 candidate_attempts=52 failed_obligations=70 failed_obligation_cpu_s=7.862 bound_reuse=0 bound_fail_reuse=2 success_index=18 success_candidate=&(val (word_subword (word_join sum_s45 sum_s44) (9,64))) success_strategy=add success_branches=neg,pos
===CLOSED===
cap.sh: group=659032 rc=0 sampled_group_peak_rss_kb=524144 max_process_vmhwm_kb=524144 elapsed_s=106.173
cap.sh: group=656315 rc=0 sampled_group_peak_rss_kb=1041832 max_process_vmhwm_kb=1011964 elapsed_s=141.113
```

Inner closure time 106.173 s versus the T11.148 reference 292.857 s on the same
target and strategy (`idx=18`, `add`, branches `neg,pos`); the new bridge grew
the emitted tactic from 715063 to 738473 bytes because the new code is inlined.
The observed speedup is reported as measured; the dominant change on failing
rational certificate obligations is the removal of the redundant full rational
LP solve (one LP call instead of two). No official evaluator was run.

## 6. Honest remaining blockers and limits

- `cmr_cert_lp_feasible` is intentionally duplicated by `cmr_cert_lp_typed`
  because the legacy function must remain extractable standalone with its exact
  `Some/None` contract for `tests/simplex_zero_skip_selftest.sh`. The typed
  solver mirrors the same pivot/ratio/Bland/budget rules and adds the dual
  extraction; any future change to the simplex core must update both.
- The typed outcomes are encoded as tagged tuples rather than an OCaml variant
  type because the HOL Light `camlp5r` parser used by the selftests rejects
  standard variant type declarations in the extracted block.
- Rational countermodel extraction is validated independently before use and is
  never used to certify integer or executable non-entailment. If the dual replay
  or assignment validation were ever to fail, the countermodel is not used and
  the validation counter records the failure; the rational-infeasibility
  classification still comes from completed Phase-I simplex only.
- Equality elimination and reduced cut solving rely on the exactness of the
  rational equality basis. Inconsistent equalities and reduced reconstruction or
  inconclusive paths fall back to the full solver deterministically; a
  conclusive reduced rational infeasibility/conclusive reduced cut
  infeasibility returns `CMR_CERT_NOMATCH` without a redundant full solve.
- Premise bundles are cached only for the exact ordered equality and inequality
  term lists (with `aconv` verification), bounded to 32 entries; different
  context orderings or subsets miss and recompute.
- Captures are development kernel closures only; no admission, expected-statement,
  official-evaluator or freeze claim is made.
