# T11.142.1 — Explanation-producing goal-directed premise selection in `cmr_q_prove_all`

- **Date:** 2026-12-30 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit
  `4f4718d140797af989c9d462c8d3fb761ff1e0d1`.
- **Scope:** implement sound, generic, explanation-producing goal-directed
  premise selection in `cmr_q_prove_all` (`tools/bridge_cmul.ml`) using the
  existing certified bound-propagation machinery; add differential/soundness
  tests; measure all four CMUL controls before/after. No official evaluator run,
  no refreeze, no commit/push, no protected proof access.
- **Measurement directory:**
  `research/receipts/t11_142_1_measurements/` (largest committed file
  625,679 bytes, below 8 MiB; consoles are gzip-compressed).
- **Acronyms:** CMUL = constant-multiply modulo; HOL = Higher Order Logic;
  CPU = central processing unit; LP = linear programming; CG = Chvátal–Gomory;
  GiB = gibibyte; KiB = kibibyte; MiB = mebibyte; UTC = Coordinated Universal
  Time.

## 0. Source anchors and emitter check

```text
$ sha256sum tools/bridge_cmul.ml
3bbc71e9b0d43b30b3289a8ae24096414f162ef8ac4491aaefb56df2da7b729a  tools/bridge_cmul.ml   # before (HEAD)
39923eb77e0af6f40f904208d0226eba275edcdd387f14c8347d6693775a3ddf  tools/bridge_cmul.ml   # final
```

The emitter check was performed rather than rebuilding unnecessarily: reading
`src/tools/emit.rs` shows `route_support_sources("BRIDGE_CMUL_TAC ...")` returns
`tools/bridge_cmul.ml`, and emission reads that support file at run time
(`fs::read_to_string`). Empirically, the pre-existing
`target/release/emit_x86` (mtime 2026-12-28, unchanged) emitted tactics that
contained the new `CMR_GOALDIR_STANDALONE` markers and instrumentation
(`grep -c CMR_GOALDIR_STANDALONE ... = 2`), proving the bridge source is read
at emit time and that a release rebuild is not required for this change. No
source outside the allowed write scope was changed.

A diagnostic run during development exposed an uncapped elimination-row
reduction loop on P256/P521 (the `while !changed` row reduction could fail to
short-circuit after the expected pass and expand rationals). This was fixed
deterministically before any final measurement: the row reduction is capped at
8 passes, the numeric propagation at 32 iterations, and reduced solves are only
attempted for genuine subsets of at most 64 premises. The final source above
contains those caps; all final captures returned normally.

No Python was invoked or edited. No file under `.bench/s2n-bignum/*/proofs`,
reserve manifest, admission ledger, answers or observations was touched, and
the two pre-existing untracked files were not touched.

## 1. Implementation summary (design properties 1–8)

All new code is in the `CMR_GOALDIR_STANDALONE` block of
`tools/bridge_cmul.ml`; it names no task, register, modulus, limb or atom
literal. Verification scan of the extracted block:

```text
$ awk '/BEGIN CMR_GOALDIR_STANDALONE/{on=1;next}/END CMR_GOALDIR_STANDALONE/{on=0}on' \
    tools/bridge_cmul.ml | grep -inE 'p256|p384|p521|p25519|bignum_cmul|RAX|RDX|RCX|RBX|CMUL_|CHEAT_TAC|word_and|int64|bitval'
(no output)
```

1. **Goal-directed dependency propagation.** `cmr_gd_num_propagate` runs the
   exact same bound rule as `cmr_rest_bounds`/`cmr_try_row`/`cmr_propagate`
   over a local copy of the table, but tracks, for every tightened bound, the
   sorted set of original-premise indices (`row_id` plus support bound ids)
   that justify it. It constructs no proof in the speculative pass. On a
   contradiction it records the traced premise support and replays **only that
   support subset** through the existing certified
   `cmr_propagate` (`cmr_rest_bounds` → `cmr_try_row` → `cmr_prove_bound` →
   `cmr_contradiction`), returning that kernel-checked contradiction directly.
   For inequality goals the negation is encoded by asserting the exact
   negated linear bound on a fresh integer variable `wv = lhs - rhs` and using
   `DISCH`/`GEN`/`SPEC`/`REFL` plus the proved generic lemmas
   `CMR_GD_LE_REFUTE` / `CMR_GD_LT_REFUTE`; no general solver is called after a
   propagation contradiction.
2. **Reduced support closure.** When propagation is inconclusive,
   `cmr_gd_support_select` (local closure of rows/facts plus direct table
   bounds) and `cmr_gd_elim_support` (goal-form Gaussian row elimination with
   tracked row ids and bounds/extra-facts on the residual atoms) produce
   deterministic candidate premise subsets. `cmr_gd_reduced_solve` calls the
   existing `cmr_prove_imps` on a candidate only when it is a genuine subset
   (and at most 64 premises) and replays the implication by `MP` on that
   subset; otherwise the full premise bundle is used. The returned theorem's
   hypotheses are always from the original premise/ASSUME terms.
3. **Equality negation.** Integer equality goals are split into both
   directions `a <= b` and `b <= a`; each direction is either refuted by the
   negated bound `1 <= lhs - rhs` (propagation contradiction) or proved from an
   existing certified table bound (`cmr_gd_direct_le`) or by a reduced/full
   replay. Both disjuncts are eliminated unless an existing certified bound
   already rules one out; a false endpoint is refused. `INT_LE_ANTISYM`
   combines the two checked inequalities.
4. **Integer rounding explanation.** Every derived bound proof is built by the
   existing `cmr_prove_bound` → `cmr_prove_imps` certificate path (and the
   certified replay uses the existing `cmr_try_row`); no rational-Farkas claim
   replaces a ceiling/floor step. The new test exercises a 19-premise
   `2*x + sum(y_i) = 1`, `y_i = 0` contradiction through the exact certificate
   path and confirms it is propagation-proven, not fallback.
5. **Branch-local state.** `cmr_contra_ref` is saved and restored around every
   speculative numeric propagation and every certified replay; the new test
   confirms both `None` and a sentinel `Some proof` are preserved by identity
   across a query that speculatively derives a contradiction.
6. **Fail-closed bounded fallback.** Numeric propagation is capped at 32
   iterations, row elimination at 8 reduction passes, closure depth at 4, and
   every reduced attempt at 64 premises; propagation/selection failures are
   caught and fall back to the full `cmr_prove_imps` bundle with the original
   failure/refusal semantics (the refusal counts are identical to baseline on
   all four controls: 81/130/54/192).
7. **Outcome taxonomy.** Per-query `CMR_GD event=query` lines and the
   `CMR_GD_SUMMARY` counters distinguish `prop_proven` (checked propagation or
   existing-bound derivation), `reduced_support`, `fallback` (full solver),
   `refused` (full solver failure, existing
   `CMR_CERT_NOMATCH`/`CMR_ARITH_GUARD` semantics), `prop_inconclusive`, and
   `budget` (bounded propagation/elimination cap hit; recorded as inconclusive
   and fell back). No counterexample producer exists in this close path, so no
   certified-counterexample outcome was added or claimed.
8. **Generic code.** All code operates on linear forms, rows and table bounds
   only; no routine-specific literals or shortcuts were introduced.

Instrumentation is default-off (`TEKMERION_CMUL_STATS=1` or test setting
`cmr_stat_enabled`), deterministic and cheap. It records premise counts,
matrix dimensions/equations/inequalities/atoms, LP calls and simplex pivot
counts, outcome counts, propagation/selection/solver/total CPU time and
allocated words, plus a per-LP `CMR_LP event=simplex rows= cols= pivots=` line.

## 2. Selftests and new differential/soundness test

New test `tests/t11_142_1_goal_directed_selftest.sh` extracts the shipped
`CMR_CERT_STANDALONE`, the minimal existing bounds helpers (including
`cmr_rest_bounds`, `cmr_try_row`, `cmr_propagate`) and the new
`CMR_GOALDIR_STANDALONE` block verbatim, prepends the existing
`tests/bridge_cmul_cert_shim.ml`, and runs
`tests/t11_142_1_goal_directed_selftest_driver.ml` in the pinned HOL Light
kernel. It covers: a goal proven directly by propagation; a genuine reduced
support set; fallback on an over-wide inconclusive chain; `cmr_contra_ref`
restoration; integer-rounding explanation; equality negation, including
existing-bound elimination and refusal of a false endpoint.

Commands and result lines (verbatim, saved under `.../selftests/`):

```text
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 300 2G -- \
    bash tests/t11_142_1_goal_directed_selftest.sh
OK: t11_142_1_goal_directed_selftest (#   T11_142_1_GOALDIR_OK checks=27 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=253184 max_process_vmhwm_kb=229968 elapsed_s=63.176

$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- \
    bash tests/bridge_cmul_cert_selftest.sh
OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=79 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=244704 max_process_vmhwm_kb=221612 elapsed_s=62.631

$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- \
    bash tests/bridge_cmul_quot_selftest.sh
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=263244 max_process_vmhwm_kb=240028 elapsed_s=64.914

$ tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- \
    bash tests/simplex_zero_skip_selftest.sh
OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=10616 max_process_vmhwm_kb=4540 elapsed_s=0.434
```

The existing suites were not weakened. No new Rust test was added because the
OCaml driver compiles and runs the shipped blocks verbatim in the real kernel
and the literal scan above verifies the generic-code invariant.

## 3. Measurement methodology

Stage A added only default-off instrumentation to the current zero-skipping
engine at HEAD; baseline tactics were emitted, then all four baseline captures
were run. Stage B added the goal-directed implementation; final tactics were
emitted and all four after captures were run with identical commands and
inventories. Baseline and after captures use the unchanged
`research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh`,
strictly one at a time, with outer
`tools/cap.sh --timeout 1100 4G` and inner `--cap 4G --timeout 900`.

```text
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- \
    target/release/emit_x86 --task <TASK> --mode answer --out <TACTIC>
$ TEKMERION_CMUL_STATS=1 tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 4G -- \
    bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
    --task <TASK> --arch x86 --object <OBJECT> --query <QUERY> \
    --tactic <TACTIC> --workdir <WORKDIR> --cap 4G --timeout 900
```

Targets: `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT`
(`.bench/objfiles/x86/p256/bignum_cmul_p256.o`,
`.../queries/query_cmul_p256.txt`), `x86.bignum_cmul_p256_alt...`
(`p256/bignum_cmul_p256_alt.o`), `x86.bignum_cmul_p384_alt...`
(`p384/bignum_cmul_p384_alt.o`), `x86.bignum_cmul_p521_alt...`
(`p521/bignum_cmul_p521_alt.o`). `free -g` was recorded before every capture
(available 100–104 GiB in baseline and 99–100 GiB in after; all satisfy the 3×
rule for the 4 GiB cap). No cap or timeout fired in any final capture.

## 4. Final capture results (verbatim status/cap lines)

Every final capture has exactly one `===CLOSED===`, no
`===TACTIC EXCEPTION===`, no `ANSWER_EXCEPTION`, no `===EXTRACTION FAILURE===`,
and outer return code 0.

| Target | Mode | Inner cap line (verbatim) | Outer cap line (verbatim) | `===CLOSED===` |
|---|---|---|---|---:|
| p256 | baseline | `cap.sh: group=1642 rc=0 sampled_group_peak_rss_kb=423060 max_process_vmhwm_kb=423060 elapsed_s=63.812` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=676568 max_process_vmhwm_kb=660432 elapsed_s=84.201` | 1 |
| p256 | after | `cap.sh: group=1768 rc=0 sampled_group_peak_rss_kb=396236 max_process_vmhwm_kb=396236 elapsed_s=61.793` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=705508 max_process_vmhwm_kb=689280 elapsed_s=83.941` | 1 |
| p256_alt | baseline | `cap.sh: group=1670 rc=0 sampled_group_peak_rss_kb=432608 max_process_vmhwm_kb=432768 elapsed_s=66.970` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=674280 max_process_vmhwm_kb=658124 elapsed_s=87.505` | 1 |
| p256_alt | after | `cap.sh: group=1778 rc=0 sampled_group_peak_rss_kb=424140 max_process_vmhwm_kb=424140 elapsed_s=66.027` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=707524 max_process_vmhwm_kb=691240 elapsed_s=87.968` | 1 |
| p384_alt | baseline | `cap.sh: group=1670 rc=0 sampled_group_peak_rss_kb=416832 max_process_vmhwm_kb=416832 elapsed_s=61.526` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=673528 max_process_vmhwm_kb=657396 elapsed_s=81.990` | 1 |
| p384_alt | after | `cap.sh: group=1744 rc=0 sampled_group_peak_rss_kb=378128 max_process_vmhwm_kb=378320 elapsed_s=60.833` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=705040 max_process_vmhwm_kb=688828 elapsed_s=82.710` | 1 |
| p521_alt | baseline | `cap.sh: group=1674 rc=0 sampled_group_peak_rss_kb=529260 max_process_vmhwm_kb=529260 elapsed_s=457.699` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=674664 max_process_vmhwm_kb=658308 elapsed_s=478.098` | 1 |
| p521_alt | after | `cap.sh: group=1774 rc=0 sampled_group_peak_rss_kb=488916 max_process_vmhwm_kb=488916 elapsed_s=431.250` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=706248 max_process_vmhwm_kb=690076 elapsed_s=453.253` | 1 |

## 5. Before/after counters

Counters are internal CPU seconds/bytes from `CMR_GD_SUMMARY`;
`pivots_sum` is the sum of `pivots=` over every `CMR_LP event=simplex` line
(output parsed with shell `awk`, not Python; see `key_numbers.txt`). Baseline
had no goal-directed outcomes, so every successful query was a full fallback
(`fallback` counts below) and every failed query was `refused`.

| Metric | p256 B→A | p256_alt B→A | p384_alt B→A | p521_alt B→A |
|---|---:|---:|---:|---:|
| Inner capture elapsed (s) | 63.812→61.793 | 66.970→66.027 | 61.526→60.833 | 457.699→431.250 |
| Inner peak RSS (KiB) | 423060→396236 | 432768→424140 | 416832→378128 | 529260→488916 |
| `total_seconds` (tactic CPU) | 6.214→5.388 | 9.999→9.445 | 4.703→3.742 | 396.866→372.402 |
| `solver_seconds` | 5.764→4.032 | 9.341→7.456 | 4.430→2.858 | 395.783→367.165 |
| `prop_seconds` | 0→0.474 | 0→0.653 | 0→0.447 | 0→0.944 |
| `select_seconds` | 0→0.165 | 0→0.262 | 0→0.076 | 0→2.417 |
| `allocated_bytes` | 15.77G→12.71G | 24.09G→22.17G | 13.17G→9.91G | 815.83G→748.29G |
| `goal_queries` | 161→161 | 218→218 | 77→77 | 262→262 |
| `prop_proven` | 0→49 | 0→57 | 0→12 | 0→39 |
| `reduced_support` | 0→5 | 0→4 | 0→4 | 0→7 |
| `fallback` (successful full) | 80→26 | 88→27 | 23→7 | 70→24 |
| `refused` | 81→81 | 130→130 | 54→54 | 192→192 |
| `prop_inconclusive` | 0→112 | 0→161 | 0→65 | 0→223 |
| `budget` (cap hit, fell back) | 0→14 | 0→12 | 0→1 | 0→4 |
| `equality_splits` | 0→153 | 0→210 | 0→69 | 0→234 |
| `prem_before_sum` / max | 28836/203 | 44008/230 | 17016/225 | 83209/333 |
| `prem_reduced_calls` | 0→320 | 0→469 | 0→181 | 0→644 |
| `prem_reduced_sum` / max | 0/0→5678/53 | 0/0→7859/59 | 0/0→2908/61 | 0/0→13918/64 |
| `prem_full_calls` | 161→107 | 218→157 | 77→61 | 262→216 |
| `prem_full_sum` / max | 28836/203→18678/201 | 44008/230→31013/226 | 17016/225→13435/223 | 83209/333→68422/328 |
| `solver_actual_sum` (reduced+full) | 28836→24356 | 44008→38872 | 17016→16343 | 83209→82340 |
| `cert_calls` | 271→338 | 365→492 | 125→187 | 419→709 |
| `cert_eq` / `cert_ineq` / atoms | 10171/38247/17218→4593/19634/9415 | 16024/56795/25854→7768/30899/14773 | 5114/20768/9602→3303/12983/6653 | 21983/105896/43040→13691/68614/29070 |
| `lp_calls` | 352→644 | 495→947 | 179→352 | 611→1369 |
| `lp_rows` / `lp_cols` | 22754/75527→17616/52611 | 35709/119923→28319/86988 | 14209/45380→12635/37148 | 64195/221583→56474/183631 |
| `pivots_sum` | 43702→33513 | 68062→55490 | 24880→20937 | 385919→356872 |
| Full-fallback frequency (`fallback`/queries) | 49.7%→16.1% | 40.4%→12.4% | 29.9%→9.1% | 26.7%→9.2% |

Notes on interpretation: `prem_before_sum` is the whole-context bundle every
query would have passed under baseline semantics; `solver_actual_sum` is the
actual premises passed to reduced plus full solver calls, including failed
reduced attempts. The fallback counts above count successful full-bundle
solves; `refused` queries all still invoked the full bundle and retained their
baseline refusal counts. `lp_calls` rises because successful propagation
replays and reduced attempts create many small LP solves; total LP rows/cols
and pivots fall, and the per-target solver CPU time falls on all four controls.

## 6. Honest assessment, including P521 and the 150 s budget

The implementation is sound (kernel-checked), generic, bounded, and improves
all four CMUL controls on solver CPU, total tactic CPU, pivots, matrix
dimensions and peak RSS while preserving all refusal counts and all existing
selftests. It does **not** bring P521 near the 150 s official budget:
`x86.bignum_cmul_p521_alt` inner elapsed moved 457.699 s → 431.250 s
(−5.8%), tactic CPU 396.866 s → 372.402 s (−6.2%), pivots
385 919 → 356 872 (−7.5%). The dominant remaining cost is the 192 refused
queries (all still needing the full 216-call fallback path; 367 s solver CPU),
plus successful queries whose reduced support is still larger than 64 premises
and therefore skipped to full fallback. The goal-directed pass avoided the full
bundle on 46/70 successful P521 queries (39 propagation-proven, 7 reduced), but
the large refused majority dominates the runtime. This receipt therefore claims
a real but modest P521 improvement, not a budget resolution; the exact blocker
is the full-bundle cost of the 192 refused speculative endpoint/branch queries
and incomplete support minimization for the remaining successful P521 queries.
No official evaluator verdict was obtained or claimed.

## 7. Files changed / created

```text
M  tools/bridge_cmul.ml
A  tests/t11_142_1_goal_directed_selftest.sh
A  tests/t11_142_1_goal_directed_selftest_driver.ml
A  research/receipts/t11_142_1_goal_directed_premise_selection.md
A  research/receipts/t11_142_1_measurements/**  (all < 8 MiB)
```

```text
39923eb77e0af6f40f904208d0226eba275edcdd387f14c8347d6693775a3ddf  tools/bridge_cmul.ml
96753aacce49fced5c21af203870e19ac8c3420f2d8d0f199e0f385b9981b1c5  tests/t11_142_1_goal_directed_selftest.sh
6b59c0f09f3928e853b687c9bf56fe493aab03cbe59e587374eb580a53fa4078  tests/t11_142_1_goal_directed_selftest_driver.ml
```

Artifact hashes (tactics, compressed consoles, selftest outputs) are in
`research/receipts/t11_142_1_measurements/sha256sums.txt`.

## 8. Commands actually run (transcript summary)

```text
# Selftests (final source)
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 2G -- bash tests/t11_142_1_goal_directed_selftest.sh
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/bridge_cmul_cert_selftest.sh
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/bridge_cmul_quot_selftest.sh
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/simplex_zero_skip_selftest.sh

# Emission (all four tasks and modes; release emitter reads tools/bridge_cmul.ml at run time)
tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- \
  target/release/emit_x86 --task <TASK> --mode answer --out research/receipts/t11_142_1_measurements/<baseline|after>/cmul_<target>.tactic

# Baseline captures (HEAD instrumentation): four sequential invocations of
TEKMERION_CMUL_STATS=1 tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- \
  bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
  --task <TASK> --arch x86 --object <OBJECT> --query <QUERY> \
  --tactic research/receipts/t11_142_1_measurements/baseline/cmul_<target>.tactic \
  --workdir .bench/t11_142_1/baseline/work_<target> --cap 4G --timeout 900

# After captures (final source): same four invocations with after/ paths and
# .bench/t11_142_1/after/work_<target>. All outer RC=0; see Section 4.
```

Diagnostic debugging and development captures are not used as reported
metrics; final baseline/after artifacts are the ones hashed in
`sha256sums.txt`.
