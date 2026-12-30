# T11.143.1 — redundant second exact LP solve removal and LP timing instrumentation

- **Date:** 2026-12-30 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit
  `7e023092f747455a8daca309ac414ccd7846e510`.
- **Scope:** Phase 1 of T11.143: in all three certificate bridges
  (`tools/bridge_cmul.ml`, `tools/bridge_fwd_mont.ml`, `tools/bridge.ml`)
  refuse immediately when an unsuccessful rational certificate search
  generated no Chvátal–Gomory cuts (eliminating the mathematically identical
  second LP solve), make LP timing exception-safe on every path, add the
  missing minimal gated LP counters to `tools/bridge.ml`, add new
  differential/counter selftests, and re-time all four CMUL controls.
- **Not done:** no official evaluator run, no refreeze, no commit/push, no
  protected/sealed file access, no Python invocation or `.py` edit. The two
  pre-existing untracked files were not touched (see §8).
- **Measurement directory:** `research/receipts/t11_143_1_measurements/**`
  (largest file 627,039 bytes, below 8 MiB; full console outputs are
  gzip-compressed). Baseline capture/timing values below are the T11.142.1
  "after" artifacts at HEAD `7e023092...`
  (`research/receipts/t11_142_1_measurements/after/*`), as directed.

## 0. Source anchors

```text
$ sha256sum tools/bridge_cmul.ml tools/bridge_fwd_mont.ml tools/bridge.ml
39923eb77e0af6f40f904208d0226eba275edcdd387f14c8347d6693775a3ddf  tools/bridge_cmul.ml     # before
e7bd1a5f10ab52eaede8f4ad19724904618e3814604c60b89a607be1ebb55176  tools/bridge_fwd_mont.ml # before
b3f01a773279bac5aec44a0010ba148f853f95d37221b13984de201bd2de4e3d  tools/bridge.ml          # before

90303ca74a65b9a6c9bb212be2db093fd789e11abf45f59bff93a6322d43d190  tools/bridge_cmul.ml     # after
0dcaa8df1e94b7dab6bd0b5694c53a175e7a9dda56a647471d8e898f9c1cdb58  tools/bridge_fwd_mont.ml # after
c5724d0eb1e2ae737bddc0d75e2f8f6c3f6f4a175aa84f52528939cf8ecddf8e  tools/bridge.ml          # after
```

`git --no-pager diff --stat`:

```text
 tools/bridge.ml          | 34 +++++++++++++++++++++++++++++++---
 tools/bridge_cmul.ml     | 19 ++++++++++++++-----
 tools/bridge_fwd_mont.ml | 11 +++++++----
 3 files changed, 52 insertions(+), 12 deletions(-)
```

The full patch is saved as
`research/receipts/t11_143_1_measurements/source_diff.patch`.

## 1. Implementation summary

1. **Empty-cut early refusal (all three bridges).** After the unsuccessful
   first rational certificate search and the unchanged CG cut-generation
   block, each `*_cert_nonneg` now computes `cuts = List.rev !cuts_rev`,
   assigns `cut_forms := cuts`, and checks `if cuts = [] then failwith
   "<PREFIX>_CERT_NOMATCH"` before constructing `all_forms` and calling
   `solve_lp` a second time:
   - `tools/bridge_cmul.ml:972` → `CMR_CERT_NOMATCH`;
   - `tools/bridge_fwd_mont.ml:1161` → `FWD_CERT_NOMATCH`;
   - `tools/bridge.ml:2416` → `BLC_CERT_NOMATCH`.
   The failure string is the exact one the old redundant final solve produced
   when the final system was infeasible. Pivot selection, tie-breaking,
   iteration limits, cut generation, proof construction and all non-empty-cut
   refusal paths are unchanged.
2. **Exception-safe LP timing.** In `cmr_cert_nonneg` the previously
   success-only `lp_seconds` accumulation was replaced by a local
   `lp_elapsed ()` helper invoked both on normal return and in `with e ->
   lp_elapsed (); raise e` around the `cmr_cert_lp_feasible` call
   (`tools/bridge_cmul.ml:830-849`). In `fwd_cert_nonneg`, `lp_elapsed tag`
   now wraps the whole `try ... with e -> lp_elapsed "cert_lp_fail"; raise e`
   path (`tools/bridge_fwd_mont.ml:1000-1036`), so every exception path,
   not just `Failure`, is timed and counted. `tools/bridge.ml` lacked LP
   counters, so a minimal default-off gated block was added in the
   `BRIDGE_LC_STANDALONE` region (`tools/bridge.ml:1886-1900`):
   `TEKMERION_BLC_STATS=1` (or test assignment) gates `blc_stat_lp_calls`,
   `blc_stat_lp_ok`, `blc_stat_lp_fail`, `blc_stat_lp_seconds`,
   `blc_stat_reset`, and `blc_stat_add_elapsed`; `blc_cert_nonneg` uses the
   same exception-safe pattern (`tools/bridge.ml:2274-2291`). All counter
   updates remain gated; production runs make no extra arithmetic calls.
   No observable proof behavior changes.

## 2. Selftests and new differential/counter test

New files (all within the `tests/t11_143_1_*` write scope):

- `tests/t11_143_1_redundant_solve_selftest.sh` — extracts the three
  standalone certificate blocks verbatim, prepends
  `tests/bridge_cmul_cert_shim.ml` and
  `tests/t11_143_1_redundant_solve_shim.ml`, and runs the driver in the pinned
  HOL Light kernel with `TEKMERION_{CMUL,FWD,BLC}_STATS=1`.
- `tests/t11_143_1_redundant_solve_selftest_driver.ml` — checks, for all
  three bridges: feasible certificate, equality/degenerate certificate,
  integer-cut certificate, no-cut infeasible refusal with exactly **one** LP
  call (`lp_calls=1`, `fail=1`), a cut-generating system reaching the
  **second** LP solve (`lp_calls=2`, first failed, second succeeded), and
  accumulated failed-LP CPU time over 2,000 refused calls. All returned
  certificates are checked for no hypotheses, exact stacked-implication
  conclusion, bounded kernel stamps, and modus ponens reaching the goal.
- `tests/t11_143_1_redundant_solve_shim.ml` — adds only the `fwd_zero/one`
  and `bridge_lf_atoms` aliases needed by the extracted blocks.

Result line (verbatim, saved in
`research/receipts/t11_143_1_measurements/after_selftests/t11_143_1_redundant_solve_selftest.out`):

```text
OK: t11_143_1_redundant_solve_selftest (#     #   T11_143_1_REDUNDANT_SOLVE_OK checks=71 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=268756 max_process_vmhwm_kb=245648 elapsed_s=68.063
```

Diagnostic timing lines from the passing driver output:

```text
  cmr failed_lp_seconds=0.014450
  fwd failed_lp_seconds=0.014701
  blc failed_lp_seconds=0.009422
```

Before/after existing bridge selftests. The scripts found and run are:
`tests/bridge_cmul_cert_selftest.sh`, `tests/bridge_cmul_quot_selftest.sh`,
`tests/bridge_fwd_cert_selftest.sh`, `tests/bridge_cache_retention_selftest.sh`
(this loads the `tools/bridge.ml` prefix including `BRIDGE_LC_STANDALONE`),
`tests/simplex_zero_skip_selftest.sh`, `tests/t11_142_1_goal_directed_selftest.sh`,
plus the lightweight bridge ones `tests/cert_bounds_selftest.sh` and
`tests/bridge_failure_selftest.sh`. There is no separate pre-existing selftest
script targeting only `BRIDGE_LC_STANDALONE`; the new test covers
`blc_cert_nonneg` directly. All check/failure counts are identical before and
after; full outputs are in `baseline_selftests/` and `after_selftests/`.

```text
baseline (HEAD)                                      after (changed source)
OK: bridge_cmul_cert_selftest ... checks=79  failures=0    OK: ... checks=79  failures=0
OK: bridge_cmul_quot_selftest ... checks=170 failures=0    OK: ... checks=170 failures=0
OK: bridge_fwd_cert_selftest  ... checks=448 failures=0    OK: ... checks=448 failures=0
OK: bridge_cache_retention_selftest ... checks=69 failures=0 OK: ... checks=69 failures=0
OK: simplex_zero_skip_selftest ... checks=384 failures=0   OK: ... checks=384 failures=0
OK: t11_142_1_goal_directed_selftest ... checks=27 failures=0 OK: ... checks=27 failures=0
OK: cert_bounds_selftest                                   OK: cert_bounds_selftest
OK: bridge_failure_selftest                                OK: bridge_failure_selftest
                                                           OK: t11_143_1_redundant_solve_selftest checks=71 failures=0
```

Verbatim key lines for the four named required suites (after):

```text
OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=79 failures=0)
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)
OK: t11_142_1_goal_directed_selftest (#   T11_142_1_GOALDIR_OK checks=27 failures=0)
```

These suites cover the feasible, infeasible, degenerate, integer-cut and
resource-limited cases from the existing harness (simplex zero-skip includes
degenerate/duplicate/cycle-style cases and an iteration-budget parity check;
the cert suites cover the guard/limit and failure cases); the new test adds
counter-verified no-cut and cut-reaches-second-solve coverage for all three
bridges. No existing assertion was weakened.

## 3. Emission and capture methodology

Emitter source-read check: the pre-existing `target/release/emit_x86` was used
without rebuilding; emitted tactics contain the new source marker
`if cuts = [] then failwith "CMR_CERT_NOMATCH"` exactly once (and
`lp_elapsed` three times), verifying the bridge source is read at emit time.

```text
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- \
    target/release/emit_x86 --task <TASK> --mode answer --out <TACTIC>
```

Targets, objects and queries (from the T11.142.1/T11.139 artifacts; not
guessed):

| Target | Task | Object | Query |
|---|---|---|---|
| p256 | `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | `.bench/objfiles/x86/p256/bignum_cmul_p256.o` | `research/receipts/t11_139_quotient_envelope_implementation_measurements/queries/query_cmul_p256.txt` |
| p256_alt | `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` | `.bench/objfiles/x86/p256/bignum_cmul_p256_alt.o` | `.../queries/query_cmul_p256_alt.txt` |
| p384_alt | `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` | `.bench/objfiles/x86/p384/bignum_cmul_p384_alt.o` | `.../queries/query_cmul_p384_alt.txt` |
| p521_alt | `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` | `.bench/objfiles/x86/p521/bignum_cmul_p521_alt.o` | `.../queries/query_cmul_p521_alt.txt` |

Emitted tactic hashes (also in `after/` and `sha256sums.txt`):

```text
0ecbae44b6915d132b1564eca0f4a9c726a2c2889af3327cd82ccf0dc71a4d11  after/cmul_p256.tactic
7dab6bbe426f9a0927294d404508239f69d54851c96ef38579b31f6af6f5f23f  after/cmul_p256_alt.tactic
138b06b329e0b316f29260a2c1a5323c66e7d72b5cbcb7ed95fb8d09f49c59dd  after/cmul_p384_alt.tactic
ffa7a2442904902a551a5c87a5ff79b9c865a364034d7acb7551fc713e6e23b0  after/cmul_p521_alt.tactic
```

Captures were run strictly sequentially, one at a time, with the unchanged
T11.141.2/T11.139 driver, outer `tools/cap.sh --timeout 1100 4G`, inner
`--cap 4G --timeout 900`, and `TEKMERION_CMUL_STATS=1`:

```text
$ TEKMERION_CMUL_STATS=1 tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 1100 4G -- \
    bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
    --task <TASK> --arch x86 --object <OBJECT> --query <QUERY> \
    --tactic research/receipts/t11_143_1_measurements/after/cmul_<target>.tactic \
    --workdir .bench/t11_143_1/after/work_<target> --cap 4G --timeout 900
```

`free -g` before each capture (also saved in `after/free_before_*.txt`):
available 70–71 GiB, satisfying the 3× rule for the 4 GiB cap
(`required_available_kb=12582912`); every preflight printed `verdict=allow`.
No cap or timeout fired in any capture.

## 4. Capture results (verbatim status/cap lines)

Each capture has `=== capture exit rc=0 ===`, exactly one `===CLOSED===`, and
no `===TACTIC EXCEPTION===`, no `ANSWER_EXCEPTION`, no
`===EXTRACTION FAILURE===`.

| Target | Inner cap line (verbatim) | Outer cap line (verbatim) | CLOSED |
|---|---|---|---:|
| p256 | `cap.sh: group=1772 rc=0 sampled_group_peak_rss_kb=363240 max_process_vmhwm_kb=363240 elapsed_s=60.843` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=694636 max_process_vmhwm_kb=678396 elapsed_s=82.975` | 1 |
| p256_alt | `cap.sh: group=1762 rc=0 sampled_group_peak_rss_kb=402748 max_process_vmhwm_kb=402748 elapsed_s=63.437` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=689112 max_process_vmhwm_kb=672936 elapsed_s=85.640` | 1 |
| p384_alt | `cap.sh: group=1776 rc=0 sampled_group_peak_rss_kb=361432 max_process_vmhwm_kb=361432 elapsed_s=59.906` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=694544 max_process_vmhwm_kb=678272 elapsed_s=82.325` | 1 |
| p521_alt | `cap.sh: group=1768 rc=0 sampled_group_peak_rss_kb=493068 max_process_vmhwm_kb=493068 elapsed_s=265.847` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=715228 max_process_vmhwm_kb=679144 elapsed_s=288.160` | 1 |

## 5. Before/after timings, pivot/call counters and refusal counts

Baseline is the T11.142.1 "after" (goal-directed) engine at HEAD; after is
this change. `pivots_sum` is the shell `awk` sum of `pivots=` over every
`CMR_LP event=simplex` line in the compressed console; the other counters are
from `CMR_GD_SUMMARY` (with `TEKMERION_CMUL_STATS=1`). `lp_calls` in the
summary is the number of exact LP solves executed, so the removed redundant
second solves appear directly here. Refusal counts are unchanged.

| Metric | p256 B→A | p256_alt B→A | p384_alt B→A | p521_alt B→A |
|---|---:|---:|---:|---:|
| Inner elapsed (s) | 61.793→60.843 | 66.027→63.437 | 60.833→59.906 | 431.250→265.847 |
| Outer elapsed (s) | 83.941→82.975 | 87.968→85.640 | 82.710→82.325 | 453.253→288.160 |
| Inner peak RSS (KiB) | 396236→363240 | 424140→402748 | 378128→361432 | 488916→493068 |
| Outer peak RSS (KiB) | 689280→678396 | 691240→672936 | 688828→678272 | 690076→679144 |
| `total_seconds` (tactic CPU) | 5.387897→4.116877 | 9.445265→6.888557 | 3.741755→2.862226 | 372.401904→207.656789 |
| `solver_seconds` | 4.031607→2.773634 | 7.455952→4.895762 | 2.857998→1.990208 | 367.165094→202.353821 |
| `lp_calls` | 644→359 | 947→507 | 352→187 | 1369→735 |
| `lp_rows` | 17616→10061 | 28319→15501 | 12635→6840 | 56474→30417 |
| `lp_cols` | 52611→30164 | 86988→47669 | 37148→19776 | 183631→98361 |
| `pivots_sum` | 33513→18812 | 55490→30093 | 20937→11651 | 356872→186181 |
| `refused` | 81→81 | 130→130 | 54→54 | 192→192 |
| `goal_queries` | 161→161 | 218→218 | 77→77 | 262→262 |
| `prop_proven` / `reduced_support` / `fallback` / `budget` | 49/5/26/14 unchanged | 57/4/27/12 unchanged | 12/4/7/1 unchanged | 39/7/24/4 unchanged |
| `allocated_bytes` | 12,706,330,360→9,819,167,216 | 22,170,976,608→16,086,436,816 | 9,910,590,392→7,926,327,616 | 748,293,144,768→398,335,530,728 |

Baseline cap lines for reference (from the T11.142.1 receipt):
p256 inner `...396236...elapsed_s=61.793`, p256_alt inner
`...424140...elapsed_s=66.027`, p384_alt inner
`...378128...elapsed_s=60.833`, p521_alt inner
`...488916...elapsed_s=431.250`. No capture had a cap/timeout fire.

## 6. Honest assessment, including P521 versus 150 s

The change is behavior-preserving and does exactly the intended work: all
existing selftests keep identical check/failure counts, the new test shows an
infeasible no-cut system now performs exactly one LP solve (old code performed
two) and a cut-generating system still performs the first infeasible solve plus
the second solve with cuts, and all four CMUL controls still reach
`===CLOSED===` with unchanged refusal counts and unchanged outcome counters.

The removed redundant solves are substantial across all controls: `lp_calls`
falls 44–47%, `pivots_sum` falls 44–48%, and tactic CPU time falls 24–44%.
`p256`, `p256_alt` and `p384_alt` inner wall times improve modestly
(0.9–2.6 s) because the fixed HOL Light/kernel loading and proof-construction
overhead dominates there.

**P521 does not meet the 150 s budget.** Inner elapsed moved
431.250 s → 265.847 s (−165.403 s, −38.4%), outer 453.253 s → 288.160 s, and
solver CPU 367.165 s → 202.354 s (−44.9%), which is a real improvement but
still 115.847 s (77.2%) above 150 s. P521 inner peak RSS increased slightly
(488,916 → 493,068 KiB, +0.85%). The remaining dominant cost is the 192
refused P521 queries, which still invoke the full-bundle path and account for
most of the 202 s solver CPU; the redundant no-cut second solves were no
longer a root cause there after this change, so the next capability gain must
come from reducing the full-bundle solve/refusal cost, not from this
micro-optimization. No official evaluator verdict was obtained or claimed.

## 7. Files changed / created and hashes

```text
M  tools/bridge_cmul.ml
M  tools/bridge_fwd_mont.ml
M  tools/bridge.ml
A  tests/t11_143_1_redundant_solve_selftest.sh
A  tests/t11_143_1_redundant_solve_selftest_driver.ml
A  tests/t11_143_1_redundant_solve_shim.ml
A  research/receipts/t11_143_1_redundant_solve_removal.md
A  research/receipts/t11_143_1_measurements/**  (all < 8 MiB)
```

```text
90303ca74a65b9a6c9bb212be2db093fd789e11abf45f59bff93a6322d43d190  tools/bridge_cmul.ml
0dcaa8df1e94b7dab6bd0b5694c53a175e7a9dda56a647471d8e898f9c1cdb58  tools/bridge_fwd_mont.ml
c5724d0eb1e2ae737bddc0d75e2f8f6c3f6f4a175aa84f52528939cf8ecddf8e  tools/bridge.ml
4364f17edc7ab26f90434f2e010dffe9f7e6d87252f144f15f2c0fd23a86cc59  tests/t11_143_1_redundant_solve_selftest.sh
f348579b2ea53adb99068989b711b2d840511a441a50b8a91d03495394b01644  tests/t11_143_1_redundant_solve_selftest_driver.ml
f321313f8dad838186a41303da7068f4e2a15d4f7eae20af89bf7b679ae96c50  tests/t11_143_1_redundant_solve_shim.ml
```

Measurement artifact hashes are in
`research/receipts/t11_143_1_measurements/sha256sums.txt`. The two
pre-existing untracked files
(`Tekmerion 898 proof compiler roadmap.md`,
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`)
remain present and untouched; no protected/sealed/ledger/answer/observation
file was edited.

## 8. Exact commands actually run (summary)

```text
# Baseline selftests at HEAD (saved under baseline_selftests/)
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/simplex_zero_skip_selftest.sh
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 2G -- bash tests/cert_bounds_selftest.sh
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 2G -- bash tests/bridge_failure_selftest.sh
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 2G -- bash tests/t11_142_1_goal_directed_selftest.sh
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/bridge_cmul_cert_selftest.sh
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/bridge_cmul_quot_selftest.sh
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/bridge_fwd_cert_selftest.sh
tools/python_free_launch.sh -- tools/cap.sh --timeout 600 4G -- bash tests/bridge_cache_retention_selftest.sh

# After selftests (saved under after_selftests/)
tools/python_free_launch.sh -- tools/cap.sh --timeout 300 2G -- bash tests/t11_143_1_redundant_solve_selftest.sh
# plus the same eight commands as above with after_selftests/ outputs

# Emission
tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- \
  target/release/emit_x86 --task x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT --mode answer \
  --out research/receipts/t11_143_1_measurements/after/cmul_p256.tactic
# ... identical form for p256_alt, p384_alt, p521_alt

# Captures (four sequential invocations, one per target)
TEKMERION_CMUL_STATS=1 tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- \
  bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
  --task <TASK> --arch x86 --object <OBJECT> --query <QUERY> \
  --tactic research/receipts/t11_143_1_measurements/after/cmul_<target>.tactic \
  --workdir .bench/t11_143_1/after/work_<target> --cap 4G --timeout 900
```

## 9. Remaining blockers

- P521 (`x86.bignum_cmul_p521_alt`) remains above the 150 s budget at
  265.847 s inner / 288.160 s outer, dominated by the 192 refused full-bundle
  queries (202.354 s solver CPU). This task's Phase 1 removal of redundant
  no-cut solves is complete; further P521 budget closure requires a separate
  capability change reducing the full-bundle refusal cost.
- No official evaluator run was performed or implied; the orchestrator owns
  verification/refreeze/commit of these changes.
