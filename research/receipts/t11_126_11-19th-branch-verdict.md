# T11.126.11 — 19th forward-Montgomery outer branch and branch-53 bounded blocker

## Result

The 19th outer branch of development `tomont_p384` is closed by a generic,
bounded, proof-producing integer interval contradiction rule. On the final
development run (`run11`, cap 8G, inner timeout 2800 s), `bridge:entry` is 53
and `bridge:done` is 52: branches 1–52 close. The run stops on branch 53 with
the same fail-closed split-limit refusal, now with 12 residual binary atoms:

```text
ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 12 residual binary atoms (limit 4)")
```

This is not yet a completed target verdict. The exact branch-53 state, offline
analysis, and bounded next step are recorded below.

No target/modulus/literal/atom-name special cases were added. The new rules use
derived kernel rules only (the existing guarded linear/integer certificate
engine and `FWD_INT_BINARY_CASES`); all dimensions are capped and failures stay
fail-closed.

## 19th-branch diagnosis and fix

State of the 19th branch captured before the fix in
`t11_126_11-measurements/branch19_dump.txt`:

```text
n_atoms=296 n_rows=264 n_bounds=592 bad=13 split=12 forced=77 tag=split_refuse
```

The 12 residual binary atoms were all `bitval` carry atoms with bounds `0..1`:
`carry_s138`, `carry_s126`, `carry_s48`, `carry_s95`, `carry_s77`,
`carry_s76`, `carry_s65`, `carry_s64`, `carry_s46`, `carry_s45`,
`carry_s34`, `carry_s33`; plus non-binary `val a_2`. The exact real LP over the
rows and bounds was feasible, and the bounded single-row/pair CG and old
binary-probe closure failed to prove a forced value.

Full-row exact integer interval propagation with a pin detects forced atoms:
pinning `1` makes propagation inconsistent for the atoms listed below (and
pinning `0` for `carry_s77`):

```text
carry_s138=0 carry_s126=0 carry_s48=0 carry_s77=1
carry_s65=0 carry_s46=0 carry_s45=0 carry_s34=0
```

After those are forced and propagated, the residual becomes divisible and the
branch closes. Existing single-row/pair linear CG cuts cannot derive this
chained integer rounding.

Implemented in `tools/bridge_fwd_mont.ml`:

- `fwd_cert_int_plan` (inside `FWD_CERT_STANDALONE`) performs exact integer
  interval narrowing with a compact provenance DAG, using bounded caps
  `fwd_cert_int_row_limit = 1024`, `fwd_cert_int_atom_limit = 1024`,
  `fwd_cert_int_fact_limit = 4096`, `fwd_cert_int_round_limit = 16`. Over-cap
  use raises `FWD_INT_PLAN_LIMIT`, caught to return `None`.
- `fwd_cert_interval_contradiction` replays only the needed DAG facts through
  `fwd_prove_imps` / `fwd_guarded_int_arith`, returning the derived theorem
  `~(target = pin)` or `None`.
- `fwd_cert_force_value_from_contradiction` combines `~(target = pin)` with the
  existing binary bounds and `FWD_INT_BINARY_CASES` via `DISJ_CASES` to derive
  `target = 1 - pin`; non-binary values are refused.
- `fwd_try_prove_binary_force` tries the bounded full-row interval
  contradiction first for pins 0 and 1. The older 24-row/6-fuel closure and
  constrained probe remain as fallback; a candidate is attempted only when
  `fwd_cert_probe_binary` returns a guessed value.
- `fwd_binary_probe_cap` is 24, and `solve_residual` records failed probe
  candidates per branch so untried atoms are attempted before retried ones.
  The `fwd_split_limit = 4` refusal remains bounded and fail-closed.

## Branch 53 bounded blocker

`run11` reached branch 53 with the following captured state in
`t11_126_11-measurements/run11_dump.txt`:

```text
n_atoms=295 n_rows=305 n_bounds=590 bad=16 split=12 forced=120 tag=split_refuse
```

Residual binary atoms (all `bitval`, bounds 0..1): `carry_s156`, `carry_s46`,
`carry_s45`, `carry_s34`, `carry_s30`, `carry_s33`, `carry_s125`,
`carry_s106`, `carry_s94`, `carry_s63`, `carry_s42`, `carry_s32`. Non-binary
residual atoms include `val a_5`, `val a_2`, `val a_1`, and
`word_ushr sum_s23 32`.

Offline checks on the dump (`run53_dfs.txt`, `run53_leaf_feasibility.txt`):

- Full-row interval propagation with each of the 12 split atoms pinned to 0 and
  to 1 is feasible (`pin0 ok pin1 ok` for every atom); no single pin gives an
  interval contradiction.
- The real LP over the base rows and bounds is feasible.
- Bounded DFS splitting residual binary atoms (15 nodes, max depth 4) yields
  two `closed` leaves (residual divisible) and two `constbad` leaves (no bad
  residual atoms, constant not divisible by the modulus), plus contradiction
  nodes where propagation detects inconsistency.
- Both `constbad` leaf systems (rows 394, free variables 24, constraints 590)
  are real-LP infeasible with a certificate. This fits inside the existing
  `fwd_try_linear_contradiction` caps (512 rows/atoms, 128 frees, 2048
  constraints, 50000 cells), so the existing bounded linear-contradiction path
  is expected to close those leaves once bounded splitting reaches them.

The refusal occurs because `fwd_split_plan` sees 12 binary residual atoms
greater than `fwd_split_limit = 4`, the probe budget finds no forced atom, and
`try_contra` finds no contradiction at the current state. Precise next bounded
step: in `solve_residual`, after the bounded probe and `try_contra` fail, emit
`split_req` for the first candidate even when the residual binary count exceeds
`fwd_split_limit`, relying on the existing explicit depth-4 split cap (and
optionally an explicit total split-node budget); each child is re-solved from
scratch and the two `constbad` leaves are then handled by the existing bounded
linear contradiction rule. This was left unimplemented here because the task
stop condition was reached after the bounded branch-53 analysis; the refusal
remains fail-closed.

## Tests and selftest

Added focused tests:

- `tests/test_bridge_fwd_cert.py`: new
  `test_bounded_proof_interval_contradiction_is_generic_and_capped` covering the
  four caps, plan/contra/force tokens, generic no-target-name checks, and the
  call site in `fwd_try_prove_binary_force`; updated binary-force probe tokens
  and the guessed-only candidate list check.
- `tests/bridge_fwd_cert_selftest_driver.ml`: new section 5a2 exercising
  positive limits, row-limit refusal, infeasible/feasible pin plans, the
  negation theorem, hypothesis drawing, bounded stamps, forced binary value,
  and non-binary refusal.

`free -g` before the final selftest (recorded in
`t11_126_11-measurements/free_before_final.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          56          52           0          15          68
Swap:            125          88          36
```

Focused Python tests:

```bash
python3 -m unittest tests.test_bridge_fwd_cert -v
```

Actual tail (`unittest_final.log`):

```text
----------------------------------------------------------------------
Ran 15 tests in 0.003s

OK
```

OCaml selftest:

```bash
tools/cap.sh --timeout 900 4G -- bash tests/bridge_fwd_cert_selftest.sh
```

Actual output (`selftest_final.log`):

```text
cap.sh: preflight memory available_gb=68 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=152 failures=0)
cap.sh: group=788902 rc=0 sampled_group_peak_rss_kb=273776 max_process_vmhwm_kb=239972 elapsed_s=64.141
```

## Development `tomont_p384` target run

`free -g` before `run11` (`free_before_target11.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          63          47           0          11          61
Swap:            125          89          36
```

Command pattern (workdir/out under `.bench/t11_126_11/`; options from
`run11.json` meta: cap 8G, policy reserve, reserve 8G, full-gc off, trace,
skip-decoded, objects 0, top-relations 1, limb-width 6, inner-timeout 2800,
outer-timeout 2850; wrapper timeout value is not retained in meta, and the run
ended by its own refusal at 2526.742 s):

```bash
tools/cap.sh --timeout <wrapper> 8G -- python3 tools/tomont_memory_diagnosis.py \
  --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_126_11/run11 \
  --full-gc off --trace --skip-decoded --objects 0 --top-relations 1 \
  --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 2800 --outer-timeout 2850 --limb-width 6 \
  --pinned-answer .bench/t1111185/emission/answer.txt \
  --out .bench/t11_126_11/run11.json
```

Temporary env-gated diagnostic instrumentation used to capture
`run11_dump.txt` was removed after `run11`; the final code was exercised by the
tests, selftest, and witness below. The refusal is at `run11/capture.log` line
224254.

Actual wrapper output (`run11.out`):

```text
cap.sh: preflight memory available_gb=61 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=201382 out=.bench/t11_126_11/run11.json
tomont_memory_diagnosis: peak_marker=bridge:propagate:0:before rss_kb=1145144 gc_live_words=84952573 gc_heap_words=92196861 unique_nodes=0 total_nodes=0 sharing_ratio=0.0
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=562354 rc=1 sampled_group_peak_rss_kb=3773212 max_process_vmhwm_kb=4325016 elapsed_s=2526.742
```

Refusal lines (`capture.log`):

```text
ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 12 residual binary atoms (limit 4)")
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 12 residual binary atoms (limit 4)")
```

Metrics (verbatim scan in `run11_summary.txt`): markers 201382,
`bridge:entry` 53, `bridge:done` 52, max marker `gc_live_bytes` 779053880 at
`bridge:propagate:6:after`, max marker `gc_alloc_bytes` 1347679571760 at
`bridge:tight:entry:305`, max marker `rss_kb` 1145144 at
`bridge:propagate:0:before`, max marker `cg_peak_bytes` 1710977024 at
`bridge:prove_bound:0:5:exit`, cgroup `memory.peak_bytes` 3007045632 B
(`memory.peak_kb` 2936568) recorded by `cap_rss.sh`, `memory.events.max=0`,
`memory.events.oom=0`. The huge artefacts `.bench/t11_126_11/run11.json`
(714M bytes) and `.bench/t11_126_11/run11/capture.log` (456M bytes) are
referenced by path, size and SHA-256 in `target_artefact_reference.txt` and are
not copied here.

Earlier bounded runs in this task established the progression: `run2` closed
the 19th branch and reached 23 entries/22 done before its 900 s timeout; later
runs reached 34, 45, 51 and finally 53 entries with the branch-51 refusal
(8 residual binary atoms) resolved by the failed-candidate probe ordering, and
branch 53 refusing with 12 residual binary atoms as above.

## Private development witness `dev_real_p384`

`free -g` before the witness (`free_before_witness_final.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          56          52           0          15          68
Swap:            125          88          36
```

Command (final code; harness cap 2G, wrapper cap 4G):

```bash
tools/cap.sh --timeout 900 4G -- python3 tools/tomont_memory_diagnosis.py \
  --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_126_11/dev_real_p384_final --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_126_11/dev_real_p384_final.json
```

Actual output (`dev_real_p384_final.out`):

```text
cap.sh: preflight memory available_gb=69 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_126_11/dev_real_p384_final.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=239340 gc_live_words=14418550 gc_heap_words=15539393 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=794142 rc=0 sampled_group_peak_rss_kb=367148 max_process_vmhwm_kb=272916 elapsed_s=174.022
```

Verdict line (from `dev_real_p384_final_summary.json`):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

Metrics: markers 320, `bridge:entry` 4, `bridge:done` 4, max marker
`gc_live_bytes` 160542560, max marker `gc_alloc_bytes` 121269766864, max marker
`rss_kb` 239340, last marker `phase:answer_end` at wall 134.284263 s.

Gate under the current compile policy
`OCAMLPARAM=_,linscan=1,nodynlink=1,compact=1`:

```bash
python3 tools/memory_ledger.py gate \
  --candidate-measurement .bench/t11_126_11/dev_real_p384_final.json \
  --out-json .bench/t11_126_11/gate_dev_final.json
```

Actual output:

```text
memory_ledger: gate=not_comparable comparable=False matched_workload=True matched_instrumentation=False comparison_mode=permanent_pin gate_scope=overall compile_policy=mismatch_recorded_vs_unrecorded sha256=d5e3b7c7020cdf58d3ae6495fc4650dd1c5c039e1a0cb71b4dc3a1473951ca33
```

The gate is fail-closed `not_comparable` because the pinned pre-programme
baseline records unrecorded legacy compile flags while the candidate records
explicit OCAMLPARAM; the permanent pin is verified and unchanged at
404,275,200 B. Candidate raw metrics (from `gate_dev_final.json`) are:
`peak_live_bytes` 105299344 vs baseline 105262376 (within the 1.1 factor
threshold), `peak_rss_kb` 239340 vs 237560 (within 1.1), `allocated_in_run_bytes`
24415642544 vs 23175948472 (within 1.1), `peak_cgroup_bytes` 341618688 vs pin
404275200 (below the pin), `peak_sharing_ratio` 3.815704 vs 3.816796 (within
the 0.9 lower bound). Supplemental `--gate-scope runtime_stage` is also
`not_comparable` because the baseline lacks stage attribution; the candidate
measured runtime-stage peak is 272437248 B with compile-stage peak 288952320 B.
No pin or threshold was changed.

## Receipt lint

`python3 tools/receipt_lint.py` after writing this receipt is recorded in
`receipt_lint_final.txt`; the pre-receipt run reported 0 offenders and 12
corrected historical receipts.

## Measurement file index

`research/receipts/t11_126_11-measurements/`:

- `branch19_dump.txt` (46,172 B), `branch19` state before the fix
- `run11_dump.txt` (44,739 B), branch-53 state at refusal
- `run11_summary.txt`, `run11.out`, `target_artefact_reference.txt`
- `run53_dfs.txt`, `run53_leaf_feasibility.txt`, `dfs53.py`, `check53leaves.py`
- `unittest_final.log`, `selftest_final.log`
- `free_before_target11.txt`, `free_before_final.txt`,
  `free_before_witness_final.txt`
- `dev_real_p384_final.out`, `dev_real_p384_final_summary.json`
- `gate_dev_final.json`, `gate_dev_final.stdout`,
  `gate_dev_final_runtime.json`, `gate_dev_final_runtime.stdout`
- `receipt_lint_before_receipt.txt`, `receipt_lint_final.txt`
