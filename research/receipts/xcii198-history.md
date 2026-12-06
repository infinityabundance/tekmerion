# Receipt: XCII.197 aligned `madd` history and the D-versus-E test

**Scope.** New `src/tools/arith_derive/history.rs`, registered in
`src/tools/arith_derive/mod.rs`; new `tests/xcii197_history.rs`; new
`research/experiments/history-d-vs-e.md`; this receipt. No other file was
modified. `git --no-optional-locks status --short` at the end of the session:

```text
## staging...origin/staging
 M src/tools/arith_derive/mod.rs
?? research/experiments/history-d-vs-e.md
?? research/receipts/xcii197-history.md
?? src/tools/arith_derive/history.rs
?? tests/xcii197_history.rs
```

`git --no-optional-locks diff --stat` (tracked files only; the four new files
are untracked and are listed above):

```text
 src/tools/arith_derive/mod.rs | 2 ++
 1 file changed, 2 insertions(+)
```

Line counts: `history.rs` 521, `tests/xcii197_history.rs` 431,
`research/experiments/history-d-vs-e.md` 121, this receipt 227.

**No commit, no push, no branch.** The orchestrator commits.

## Resources (recorded, not estimated)

`free -g` at the start of the session:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          18          98           0           9         107
Swap:            125          28          97
```

`/proc/pressure/memory` at the start:

```text
some avg10=0.00 avg60=0.23 avg300=0.82 total=1069437295
full avg10=0.00 avg60=0.22 avg300=0.80 total=1060253598
```

`tools/mem_guard.sh build` before the first compile:

```text
mem_guard: available_gb=106 full_avg10=0.18 class=build class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
```

`free -g` and `/proc/pressure/memory` immediately before the full test run:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          18         101           0           6         107
Swap:            125          28          96
```

```text
some avg10=0.36 avg60=0.53 avg300=0.47 total=1070090062
full avg10=0.31 avg60=0.45 avg300=0.44 total=1060816212
```

`tools/mem_guard.sh test` before the full test run:

```text
mem_guard: available_gb=107 full_avg10=0.31 class=test class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
```

`free -g` and `/proc/pressure/memory` after all runs:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          17          91           0          17         107
Swap:            125          29          95
```

```text
some avg10=0.11 avg60=0.91 avg300=0.74 total=1071774953
full avg10=0.11 avg60=0.87 avg300=0.70 total=1062449492
```

## Every `cap.sh` line from this session (verbatim)

| command | cap line |
|---|---|
| `tools/cap.sh 12G -- cargo check --offline --lib` (no-op recheck) | `cap.sh: group=1296434 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0` |
| `tools/cap.sh 12G -- cargo check --offline --lib` (after `touch`) | `cap.sh: group=1296476 rc=0 sampled_group_peak_rss_kb=488352 max_process_vmhwm_kb=478828` |
| `tools/cap.sh 12G -- cargo test --offline --test xcii197_history -- --nocapture` (first compile) | `cap.sh: group=1299222 rc=101 sampled_group_peak_rss_kb=5394160 max_process_vmhwm_kb=2788376` |
| `tools/cap.sh 12G -- cargo test --offline --test xcii197_history -- --nocapture` | `cap.sh: group=1300527 rc=0 sampled_group_peak_rss_kb=3115808 max_process_vmhwm_kb=430820` |
| `tools/cap.sh 12G -- cargo test --offline > /tmp/xcii197_test.log 2>&1` | `cap.sh: group=1312760 rc=0 sampled_group_peak_rss_kb=300452 max_process_vmhwm_kb=278764` |
| `tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings > /tmp/xcii197_clippy.log 2>&1` | `cap.sh: group=1316364 rc=0 sampled_group_peak_rss_kb=1791024 max_process_vmhwm_kb=886768` |
| `tools/cap.sh 12G -- cargo test --offline --test xcii197_history -- --nocapture > /tmp/xcii197_forms.log 2>&1` | `cap.sh: group=1317428 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0` |

The `rc=101` run is a **compile failure in the new test file** (arg order
`(Summation, OuterComposition)` vs the helper's `(OuterComposition, Summation)`,
and one `LinearEquation`/`ExactResidual` mismatch). It was fixed; `rc=101` is the
compiler refusing the test, not a test failure and not a capped run.

One earlier full-suite invocation (`tools/cap.sh 12G -- cargo test --offline`
with output sent through `2>&1`) completed but its tail, including its `cap.sh`
line, was truncated by the surrounding tool before it could be captured. The
recorded full-suite run is the redirected invocation above
(`group=1312760 rc=0`), and its log is `/tmp/xcii197_test.log`.

## Tests (verbatim)

Full suite: `tools/cap.sh 12G -- cargo test --offline` → exit `0`. Library unit
tests:

```text
running 446 tests
...
test result: ok. 446 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
```

The new suite:

```text
     Running tests/xcii197_history.rs (target/debug/deps/xcii197_history-85800204f6c6c9c6)

running 6 tests
test the_real_history_has_three_aligned_steps_at_one_level ... ok
test the_drift_is_exact ... ok
test d_and_e_retrieve_the_same_candidate_on_madd ... ok
test the_grouped_level_trajectory_replays_exactly ... ok
test no_step_is_accepted_and_no_coarse_zero_counts ... ok
test the_slew_is_exact_and_three_points_are_required ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Totals computed from `/tmp/xcii197_test.log` with
`awk '/^test result:/ {p+=$4; f+=$6; i+=$8; s++} END {printf ...}'`:

```text
suites=127 passed=1435 failed=0 ignored=7
```

The 7 ignored tests are pre-existing harness ignores in other suites; this
session adds none and removes none. No pre-existing test was weakened or
deleted.

## Clippy (verbatim)

`tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings` →
exit `0`:

```text
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.58s
cap.sh: group=1316364 rc=0 sampled_group_peak_rss_kb=1791024 max_process_vmhwm_kb=886768
```

`rustfmt --edition 2021 --check src/tools/arith_derive/history.rs tests/xcii197_history.rs` → `rc=0`. No file was reformatted.

## The actual residuals and retrieval (verbatim)

From `/tmp/xcii197_forms.log`:

```text
r0 at GroupCarriers = C*W = B*C'*W
r1 at GroupCarriers =  =
r2 at GroupCarriers =  =
d1 = B*C'*W = C*W
d2 =  =
D candidate = Some("-1*C_k*W")
E candidate = Some("-1*C_k*W")
same_candidate = true
drift_slew_added_information = false
justification: the drift/slew representation reorganises the same residuals; both arms retrieve `-1*C_k*W`, so no information was added
progress = Progress { local: true, global: true }
```

`ExactResidual::render` prints `lhs = rhs`; the empty renderings of `r1`, `r2`
and `d2` are the zero relation.

## What was built, and one honest deviation

`ResidualStep`, `HistoryRun`, `madd_history`, `ConfigurationComparison`,
`compare_d_and_e`, plus two small replay helpers (`madd_flat_residual`,
`madd_coarsening`) so the decomposition can be rechecked without the history.

* `r0` is the grouped flat residual `W*C - B*W*C'`, built from the decoded carry
  pair and `coarsen` (`GroupCarriers`). It is `D_T(F)` for the naive
  `F = Z - S`.
* `r1` is the frame discovery's `D_T(I)`, fully reduced: zero on success.
* `r2` is the certificate residual `W*(per-pass)` further reduced by the
  per-pass fact alone: zero.
* The trajectory is built at `Flat` (three aligned points) and transported to
  `GroupCarriers`; `transport_with` runs `CoarseningResult::check`, so
  `lift(coarse) + detail == original` is enforced, not assumed. The transported
  first point is compared structurally with `r0`, and the transported drift is
  compared exactly with the step drift.
* `madd_history` also guards that the frame's `D_T(F)` and the grouped flat
  residual have the same name-independent `shape_key`; a disagreement returns
  `Err`.

**Deviation from the brief's wording, with the reason.** The brief says `r0`
comes from `inverse::defect`. `defect` admits only a single relation whose
declared outputs are unit pivots (`transition_facts`), and the coarse `madd` step
carries weight `B` on `C_{k+1}`, so that path refuses it as a non-unit output.
The residual recorded here is the same operator `D_T F = F(s') - F(s)`, computed
by the frame system's `difference` + `reduce_all` over its certified facts: the
multi-fact generalisation of `defect`. Nothing was fabricated; a step that could
not be built returns `Err`, and the code refuses any non-zero `r1`/`r2`.

**No acceptance claim.** The signature bank is seeded with the discovery's own
refinement (as in XCII.195), so the retrieval is a retrieval-fidelity check, not
independent discovery. `is_evidence_of_closure` is a constant `false`.
`Progress { local: true, global: true }` is an inference about the observed
drift magnitudes, not a theorem.

**Honest result.** D and E retrieve exactly the same refinement
(`-1*C_k*W`); `same_candidate = true` and `drift_slew_added_information =
false`. The drift/slew representation reorganises the same residuals and adds no
information on this case. No decision advantage is claimed, because none was
observed. The pre-registered expectation in
`research/experiments/history-d-vs-e.md` said exactly this before the recorded
result was appended.

**Naming difference recorded.** `r0` is stated in the `coarsen` namespace
(`C`, `C'`); the retrieved refinement uses the frame namespace (`C_k`,
`C_{k+1}`). The `shape_key` guard in `madd_history` verifies the two are the same
structure. This is a spelling difference, not a different residual.
