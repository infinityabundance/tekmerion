# Receipt: XCII.193 signature bank and multiscale residuals

Cycle: XCII.193 — `signature.rs`, `multiscale.rs`, pre-registration, and nine
tests.  Branch: `staging` (working tree; the orchestrator commits).  No commit or
push was made by the subagent.

## What was delivered

* `src/tools/arith_derive/signature.rs` (new) — `FingerprintClass` (8 variants),
  `OutcomeStats`, `Fingerprint` with `shape_for`, `Observation`, `Retrieval`,
  `SignatureBank` (`new`, `insert`, `entries`, `retrieve`, `record_outcome`,
  `precision`, `coarsest_level_at_least`), `render_shape`, `shape_key`.
* `src/tools/arith_derive/multiscale.rs` (new) — `LevelObservation`,
  `MultiscaleResidual`, `decompose`, `TransportRefusal`, `transport`, `DriftSlew`,
  `trajectory`, `Progress`, `classify_progress`.
* `src/tools/arith_derive/mod.rs` — register/export both modules.
* `src/tools/arith_derive/coarsen.rs` — minimal additions only:
  `CoarseningStep::all()` and `CoarseningStep::rank()`; existing behaviour
  unchanged.
* `tests/xcii193_signature_bank.rs` (new) — the nine required behaviours.
* `research/experiments/coarsening-precision.md` (new) — pre-registration.
* This receipt.

No forbidden file was modified: `src/tools/emit.rs`,
`src/bin/capture_outcome.rs`, `src/tools/residual.rs`,
`src/tools/arith_derive/{inverse,solve,construct,ghost,remainder}.rs`,
`coverage.csv`, `TODO.md`, and HOL files are untouched.

## Pre-registration

`research/experiments/coarsening-precision.md` states, explicitly:

> **No precision measurement has been taken yet.**

The tests use synthetic observations only; no real-bank precision and no kernel
result is claimed.

## Resource readings (verbatim)

### `free -g` and pressure before the build

```
=== free -g (before build) ===
               total        used        free      shared  buff/cache   available
Mem:             125          21          88           0          16         103
Swap:            125          22         102
=== /proc/pressure/memory (before build) ===
some avg10=0.00 avg60=0.00 avg300=0.04 total=1056322399
full avg10=0.00 avg60=0.00 avg300=0.04 total=1047612935
```

### `tools/mem_guard.sh build`

```
mem_guard: available_gb=103 full_avg10=0.00 class=build class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
```

### `free -g` and pressure after the runs

```
=== free -g (after) ===
               total        used        free      shared  buff/cache   available
Mem:             125          18          91           0          16         106
Swap:            125          25          99
=== /proc/pressure/memory (after) ===
some avg10=0.87 avg60=0.95 avg300=0.45 total=1058060235
full avg10=0.81 avg60=0.92 avg300=0.44 total=1049318964
```

## `cap.sh` group lines (verbatim)

The first `cargo test` attempt failed to compile because `multiscale.rs` imported
`ExactInt` through the private `expr` re-import; the import was fixed and the
suite rerun.  The failure line is recorded rather than hidden:

```
cap.sh: group=1051517 rc=101 sampled_group_peak_rss_kb=2345248 max_process_vmhwm_kb=1199952
cap.sh: group=1051760 rc=0 sampled_group_peak_rss_kb=9500712 max_process_vmhwm_kb=3242332
cap.sh: group=1071117 rc=0 sampled_group_peak_rss_kb=265636 max_process_vmhwm_kb=236188
cap.sh: group=1074693 rc=0 sampled_group_peak_rss_kb=2468528 max_process_vmhwm_kb=1089396
```

The third line is the receipted `cargo test --offline` run; the fourth is
`cargo clippy --offline --all-targets -- -D warnings`.  Builds were run one at a
time, never concurrently.

## Test results (verbatim, from `/tmp/xcii193_test.log`)

The new test binary:

```
     Running tests/xcii193_signature_bank.rs (target/debug/deps/xcii193_signature_bank-6367cc8bbe4fb243)

running 9 tests
test a_false_retrieval_is_recorded_as_a_cost ... ok
test coarsen_only_as_far_as_precision_holds ... ok
test a_match_is_a_candidate_not_an_acceptance ... ok
test each_of_the_eight_classes_has_a_seed_fingerprint ... ok
test local_progress_without_global_progress_is_distinguishable ... ok
test mixed_levels_must_be_transported ... ok
test precision_is_exact_and_empty_levels_are_none ... ok
test retrieval_ignores_fine_atom_names ... ok
test the_drift_and_slew_of_a_known_sequence_are_exact ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Aggregate over every test target, derived from the `test result:` lines in the
same log (the `awk` computation is shown so the numbers are not hand-typed):

```
$ grep -E '^test result' /tmp/xcii193_test.log | awk '{p+=$4; f+=$6; i+=$8} END {printf "passed=%d failed=%d ignored=%d\n", p, f, i}'
passed=1408 failed=0 ignored=7
```

Every `test result` line in the log reports `0 failed`.  The pre-existing suite
(`xcii192_coarsening.rs`, 8 tests) still passes:

```
     Running tests/xcii192_coarsening.rs (target/debug/deps/xcii192_coarsening-505df2d4a1905807)

running 8 tests
test a_ghost_needs_a_register_dependent_exponent ... ok
test no_lossy_abstraction_reaches_a_definition ... ok
test a_coarse_zero_with_nonzero_detail_is_not_evidence ... ok
test the_carry_pair_is_grouped_by_structure_not_name ... ok
test the_graph_is_a_dag_and_shares_nodes ... ok
test the_array_is_one_atom ... ok
test the_decomposition_replays_exactly ... ok
test the_flat_residual_coarsens_to_one_monomial_per_carry ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Doc-tests also pass (8 passed, 1 ignored):

```
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

## Clippy (verbatim)

```
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.66s
cap.sh: group=1074693 rc=0 sampled_group_peak_rss_kb=2468528 max_process_vmhwm_kb=1089396
```

`cargo clippy --offline --all-targets -- -D warnings` exited `rc=0` with no
warnings.

## Working-tree stat (verbatim)

```
=== git diff --stat ===
 src/tools/arith_derive/coarsen.rs | 12 ++++++++++++
 src/tools/arith_derive/mod.rs     |  4 ++++
 2 files changed, 16 insertions(+)
=== git status --short ===
 M src/tools/arith_derive/coarsen.rs
 M src/tools/arith_derive/mod.rs
?? research/experiments/coarsening-precision.md
?? src/tools/arith_derive/multiscale.rs
?? src/tools/arith_derive/signature.rs
?? tests/xcii193_signature_bank.rs
```

`git diff --stat` lists tracked modifications only; the four deliverables above
are new (untracked).  Their sizes, from `wc -l`:

```
395 src/tools/arith_derive/signature.rs
219 src/tools/arith_derive/multiscale.rs
369 tests/xcii193_signature_bank.rs
 75 research/experiments/coarsening-precision.md
1058 total
```

## Scope statement

No real precision measurement was taken.  The bank's matching, precision
arithmetic, level decision rule, and multiscale drift/slew are exercised on
synthetic residuals only.  The kernel was not invoked and no closure is claimed.
