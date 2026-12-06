# xcii.183 — solver completeness and the recorded solve path (T11.40.4)

Date: 2026-12-06
Branch: `staging` (working tree only; no commit, no push)

## What this receipt covers

`src/tools/arith_derive/solve.rs` adds a complete exact solver over `Z[B]`:

* greedy triangular elimination is kept as the fast path (it still lives in
  `inverse.rs` and is called, not duplicated);
* when greedy fails, fraction-free (Bareiss) elimination runs with an exact
  division check at every elimination step;
* a failed exact division is `UnsupportedAlgebraicShape`, never
  `ProvenInconsistent`;
* a solve is replayed (`Σ_j λ_j column_j` must be `same_as` the target) before
  it is reported;
* `ProvenInconsistent` is emitted only with an `ObstructionCertificate` whose
  `check()` passes;
* the report records the path (`Greedy` / `GreedyThenBareiss`) and the number of
  elimination steps.

`ExactInverseTelescoper::discover_with_report` now returns the report next to
the unchanged `DiscoveryOutcome`; `discover_detailed` shares the same core and
discards the report, so its `Result`/refusal behaviour is unchanged.

## Files changed

```
 src/tools/arith_derive/inverse.rs | 216 ++++++++++++++++++++++++++++++++++++++++++++--------------
 src/tools/arith_derive/mod.rs     |   2 +
```

New untracked files:

```
 src/tools/arith_derive/solve.rs
 tests/xcii183_solver_completeness.rs
 research/receipts/xcii183-solver-completeness.md
```

`git --no-optional-locks diff --stat` (does not include untracked files):

```
 src/tools/arith_derive/inverse.rs | 216 ++++++++++++++++++++++++++++++++++++++++++++--------------
 src/tools/arith_derive/mod.rs     |   2 +
 2 files changed, 165 insertions(+), 53 deletions(-)
```

## Resource state

### Before any work

```
               total        used        free      shared  buff/cache   available
Mem:             125          18          93           0          15         107
Swap:            125          20         105
```

```
some avg10=0.00 avg60=0.22 avg300=0.41 total=1039865735
full avg10=0.00 avg60=0.21 avg300=0.39 total=1031741233
```

### Before the full `cargo test` run

```
               total        used        free      shared  buff/cache   available
Mem:             125          18         101           0           6         106
Swap:            125          21         104
```

```
some avg10=0.77 avg60=0.44 avg300=0.20 total=1040368298
full avg10=0.73 avg60=0.42 avg300=0.19 total=1032195212
```

Disk before the full run (after the rebuild triggered by `cargo clean -p tekmerion`):

```
/dev/nvme1n1p1  1.3T  1.1T  169G  87% /mnt/1tb_kingston
```

### After all runs

```
               total        used        free      shared  buff/cache   available
Mem:             125          15          99           0          11         109
Swap:            125          24         101
```

```
some avg10=1.17 avg60=1.25 avg300=0.54 total=1041974002
full avg10=1.10 avg60=1.19 avg300=0.52 total=1033777509
```

```
/dev/nvme1n1p1  1.3T  1.1T  161G  88% /mnt/1tb_kingston
```

## Commands and verbatim output

Every build/test command ran through `tools/cap.sh 12G` and was run one at a
time.

### `cargo check --offline` (after `cargo clean -p tekmerion`)

```
tools/cap.sh 12G -- cargo check --offline
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.76s
cap.sh: group=707452 rc=0 sampled_group_peak_rss_kb=1101148 max_process_vmhwm_kb=794652
```

### `cargo clippy --offline --all-targets -- -D warnings`

An earlier clippy run flagged `clippy::needless_range_loop` in `solve.rs`; the
loops were rewritten over iterators / `split_at_mut`, and the final run is clean:

```
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.51s
cap.sh: group=710163 rc=0 sampled_group_peak_rss_kb=2598116 max_process_vmhwm_kb=980136
```

(The superseded failing run, for honesty:)

```
error: the loop variable `entry` is only used to index `matrix`
error: the loop variable `row` is only used to index `matrix`
error: could not compile `tekmerion` (lib) due to 2 previous errors
cap.sh: group=707822 rc=101 sampled_group_peak_rss_kb=1842392 max_process_vmhwm_kb=968300
```

### New integration test

```
tools/cap.sh 12G -- cargo test --offline --test xcii183_solver_completeness
    Finished `test` profile [optimized + debuginfo] target(s) in 20.16s
     Running tests/xcii183_solver_completeness.rs (target/debug/deps/xcii183_solver_completeness-3f3e46b6e024433b)

running 6 tests
test a_heuristic_failure_is_not_reported_as_inconsistency ... ok
test budget_exhaustion_is_its_own_outcome ... ok
test a_separating_functional_proves_inconsistency ... ok
test the_path_is_recorded_for_each_outcome ... ok
test the_greedy_path_fails_but_the_complete_solver_finds_the_integer_solution ... ok
test the_solver_is_deterministic ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=711464 rc=0 sampled_group_peak_rss_kb=4119232 max_process_vmhwm_kb=2905536
```

### Full suite: `cargo test --offline`

The full log is `.bench/xcii183-test.log` (git-ignored). Summary lines:

```
test result: ok. 444 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
```
```
     Running tests/xcii183_solver_completeness.rs (target/debug/deps/xcii183_solver_completeness-3f3e46b6e024433b)
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```
```
   Doc-tests tekmerion
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

Counts from the log:

```
$ grep -c 'FAILED' .bench/xcii183-test.log
0
$ grep -c 'test result: ok' .bench/xcii183-test.log
116
```

The full run's cap line:

```
cap.sh: group=730381 rc=0 sampled_group_peak_rss_kb=307000 max_process_vmhwm_kb=281628
```

(An earlier full run before the log was captured also passed; its cap line:)

```
cap.sh: group=714648 rc=0 sampled_group_peak_rss_kb=9237684 max_process_vmhwm_kb=2108540
```

### Format

```
$ rustfmt --check --edition 2021 src/tools/arith_derive/solve.rs src/tools/arith_derive/inverse.rs src/tools/arith_derive/mod.rs tests/xcii183_solver_completeness.rs
Command executed successfully.
```

## Test coverage (6 behaviours)

`tests/xcii183_solver_completeness.rs`:

1. `the_greedy_path_fails_but_the_complete_solver_finds_the_integer_solution`
   — columns `[2a+b, a]`, target `a+b` → `Solved`, coefficients `[1, -1]`,
   exact replay, and the path is not `Greedy`.
2. `a_separating_functional_proves_inconsistency` — columns `[a]`, target `b`
   → `ProvenInconsistent`, `check()` is `Ok`, `yᵀq ≠ 0`.
3. `a_heuristic_failure_is_not_reported_as_inconsistency` — columns `[2a]`,
   target `a` → `UnsupportedAlgebraicShape`, never `ProvenInconsistent`, no
   certificate.
4. `the_path_is_recorded_for_each_outcome` — greedy-solvable → `Greedy`;
   counterexample → `GreedyThenBareiss`.
5. `the_solver_is_deterministic` — same inputs twice give the same
   status/path/coefficients/steps.
6. `budget_exhaustion_is_its_own_outcome` — `SearchBudget::new(0)` on a
   multi-step system → `BudgetExhausted`.

## How the certificate is read

`ObstructionCertificate::functional` is the functional `y` (weight per
monomial). `on_columns[j]` is the weighted column `Σ_m y_m c_j[m]·m` and
`on_target` is the weighted target `Σ_m y_m q[m]·m`. The constructor emits the
unit functional `y = e_m` for a monomial `m` on which every column vanishes but
the target does not; `check()` verifies the functional is nontrivial, every
weighted column is zero, and the weighted target is nonzero. A list of missing
variable names (`DiscoveryOutcome::Obstruction { missing, .. }`) is **not** this
certificate: it does not exhibit a functional and proves nothing about spans.

## Not done / scoped out

* `DiscoveryOutcome` was not changed (as required).
* `ghost.rs` still calls the greedy `solve_exact_bounded`; it was not edited.
* No general (non-unit) separating functional is constructed. When Bareiss
  proves the fraction-field system inconsistent but no unit functional exists,
  the solver reports `SearchExhausted`, which is the conservative status: it
  never claims `ProvenInconsistent` without a certificate that checks.
* `expr.rs` was not edited and was not found to need a change.
* No commit, no push.

---

## XCII.219 (T11.42.8) — completeness claim qualified (append-only)

Date: 2026-12-06
Branch: `staging` (working tree only; no commit, no push)

This note is appended; the text above is unchanged.

The solver in `src/tools/arith_derive/solve.rs` is **not** complete over
arbitrary `Z[B]` systems.  The fraction-free path recovers a particular
solution by back-substitution and **sets every free variable to zero**.  When
that representative is not integral, the exact division fails and the run is
`UnsupportedAlgebraicShape`, even though a different integral solution may
exist.

The canonical witness is the single integer equation

```text
2x + y = 1
```

Zeroing the free variable `y` gives `x = 1/2`, so the solver refuses the shape,
although `x = 0, y = 1` is an exact integer solution.  The solver should be
described as an **exact solver with a stronger elimination fallback and
certified inconsistency detection** — complete on the admitted shape, not
complete over arbitrary `Z[B]` systems.  Its refusal classifications already
leave room for this gap (`UnsupportedAlgebraicShape`, `SearchExhausted`).

Recorded outcome from
`tests/xcii219_solver_claim.rs::the_free_variable_zeroing_misses_an_integral_solution`
(columns `2m` and `m`, target `m`, i.e. `2x + y = 1`), verbatim:

```text
SOLVER_2X_PLUS_Y status=UnsupportedAlgebraicShape path=GreedyThenBareiss coefficients=[] steps=0
```

The same test verifies `x = 0, y = 1` by exact replay (`2*0 + 1*1 = 1`).
