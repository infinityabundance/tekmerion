# Receipt: XCII.196 exact e-graph classes, class-keyed fingerprints, and real transport

Cycle: XCII.196 — a small exact e-graph (`egraph.rs`), a class-keyed fingerprint
index (`ClassBank`), and a genuine cross-level `transport_with` in `multiscale.rs`.
Branch: `staging` (working tree; the orchestrator commits).  No commit and no push
were made by the subagent, and no branch was created.

## What was delivered

* `src/tools/arith_derive/egraph.rs` (new) — `EClassId`, `ExprKey`
  (`Atom(Quantity)` / `Relation(LinearEquation)`), `EGraph` (`new`, `key`,
  `union`, `find`, `class_of`, `define`), and `ClassBank` (`new`, `insert`,
  `retrieve`).
* `src/tools/arith_derive/multiscale.rs` — added `transport_with(observation,
  target, plan, context) -> Result<LevelObservation, TransportRefusal>` and the
  `TransportRefusal::CoarseningFailed(String)` variant; `transport` is unchanged.
* `src/tools/arith_derive/mod.rs` — registers and re-exports `egraph`.
* `tests/xcii196_egraph_transport.rs` (new) — the eight required behaviours.
* This receipt.

No forbidden file was modified: `src/tools/emit.rs`,
`src/bin/capture_outcome.rs`, `src/tools/arith_derive/{coarsen,signature,destination,configs,inverse,solve,construct,ghost,remainder,lift,expr}.rs`,
`coverage.csv`, `TODO.md`, and HOL files are untouched.  `SignatureBank`'s API is
unchanged; `ClassBank` is the class-keyed index alongside it.

## Scope statement: definitional unions only

The e-graph performs **only definitional unions**.  `EGraph::define` interns the
definition's `atom` and the exact relation equal to its `expansion` and unions
those two classes; that is the sole source of equality.  There is **no general
congruence closure**: no union is derived from the arguments of a term, no
subterm is compared, and no algebraic rewrite is applied.  A class id therefore
stands for a *definitional* identity (`C ≡ X6 + B*X7`), not for closure over
arbitrary facts.  This is documented in the `egraph.rs` module header.

`transport_with` does not invent a refinement: a target finer than the current
level is refused, and a coarsening the operator refuses is surfaced rather than
silently reinterpreted.

## Resource readings (verbatim)

### `free -g` and pressure before the build

```
               total        used        free      shared  buff/cache   available
Mem:             125          18          90           0          17         106
Swap:            125          27          97

some avg10=0.00 avg60=0.20 avg300=0.45 total=1064772764
full avg10=0.00 avg60=0.18 avg300=0.41 total=1055709730
```

### `tools/mem_guard.sh build`

```
mem_guard: available_gb=106 full_avg10=0.00 class=build class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
```

### `free -g` and pressure after the runs

```
=== free -g (after) ===
               total        used        free      shared  buff/cache   available
Mem:             125          17          99           0           9         107
Swap:            125          28          96
=== pressure (after) ===
some avg10=0.19 avg60=2.45 avg300=1.35 total=1069397164
full avg10=0.19 avg60=2.41 avg300=1.31 total=1060214070
```

## `cap.sh` group lines (verbatim)

Builds were run one at a time; no two ran concurrently.  The first `cargo test`
failed to compile because `BasePoly::scale` takes an `i64`, not a `&BasePoly`;
the failure line is recorded rather than hidden, the call was corrected, and the
suite rerun.

```
cap.sh: group=1242961 rc=101 sampled_group_peak_rss_kb=5418848 max_process_vmhwm_kb=3263608
```

Final runs (all capped at 12G):

```
cap.sh: group=1256804 rc=0 sampled_group_peak_rss_kb=311140 max_process_vmhwm_kb=286140
cap.sh: group=1260517 rc=0 sampled_group_peak_rss_kb=25740 max_process_vmhwm_kb=27508
cap.sh: group=1260566 rc=0 sampled_group_peak_rss_kb=67916 max_process_vmhwm_kb=45928
```

The first line is the final full `cargo test --offline`; the second is the
`xcii196` binary with `--nocapture` (forms below); the third is the final
`cargo clippy --offline --all-targets -- -D warnings`.

## Test results (verbatim, from `/tmp/xcii196_test.log`)

The new test binary:

```
     Running tests/xcii196_egraph_transport.rs (target/debug/deps/xcii196_egraph_transport-340c04a4aac1fea3)

running 8 tests
test a_class_keyed_fingerprint_is_retrieved_by_the_expansion ... ok
test a_definition_puts_the_atom_and_its_expansion_in_one_class ... ok
test different_definitions_are_different_classes ... ok
test union_find_is_deterministic_and_idempotent ... ok
test transport_with_refuses_when_coarsening_refuses ... ok
test transport_with_refuses_a_finer_target ... ok
test the_drift_is_then_computable_across_transported_observations ... ok
test transport_with_coarsens_and_preserves_the_residual ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Aggregate over every test target, derived from the `test result:` lines in the
same log (the `awk` computation is shown so the numbers are not hand-typed):

```
$ grep -E '^test result' /tmp/xcii196_test.log | awk '{p+=$4; f+=$6; i+=$8} END {printf "passed=%d failed=%d ignored=%d\n", p, f, i}'
passed=1429 failed=0 ignored=7
```

Every `test result` line reports `0 failed`.  The neighbouring suites still pass:
`xcii192_coarsening.rs` (8), `xcii193_signature_bank.rs` (9, including the
unchanged `transport` identity/refusal behaviour), `xcii194_destination.rs` (6),
`xcii195_configs.rs` (6).  Doc-tests:

```
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.35s
```

## Actual forms observed (verbatim, from `/tmp/xcii196_forms.log`)

Captured with `cargo test --offline --test xcii196_egraph_transport -- --nocapture`.
The `render_shape` output is the canonical sorted `coefficient@monomial` shape
(the monomial factors are canonicalised, so `X7*W` renders as `W*X7`):

```
egraph: Atom(C) -> EClassId(0), Relation(X6 + B*X7 = 0) -> EClassId(0), define -> EClassId(0)
transport Flat -> GroupCarriers: coarse=`1@C`, detail=`1@W*X7`
transported drift/slew: [0] drift=`1@C` slew=`1@W*X7`; [1] drift=`1@C` slew=`3@W*X7`
```

So, demonstrably:

* `define(C := X6 + B*X7)` puts `Atom(C)` and `Relation(X6 + B*X7 = 0)` in the same
  class (`EClassId(0)`), and `define` returns that class.
* Transporting the Flat residual `X6 + B*X7 + X7*W` to `GroupCarriers` yields the
  coarse form `C` and the detail `X7*W`; `lift(coarse) + detail` replays to the
  original exactly (`CoarseningResult::check` passes).
* Two observations transported to `GroupCarriers` give exact drift/slew: the
  first is `drift = C`, `slew = X7*W`; the second is `drift = 2C - C = C`,
  `slew = 4*X7*W - X7*W = 3*X7*W`.

## Clippy (verbatim)

```
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.30s
cap.sh: group=1260566 rc=0 sampled_group_peak_rss_kb=67916 max_process_vmhwm_kb=45928
```

`cargo clippy --offline --all-targets -- -D warnings` exited `rc=0` with no
warnings.

## Working-tree stat (verbatim)

```
=== git diff --stat ===
 src/tools/arith_derive/mod.rs        |  2 ++
 src/tools/arith_derive/multiscale.rs | 79 ++++++++++++++++++++++++++++++++++++++++++++------------
 2 files changed, 65 insertions(+), 16 deletions(-)
=== git status --short ===
 M src/tools/arith_derive/mod.rs
 M src/tools/arith_derive/multiscale.rs
?? src/tools/arith_derive/egraph.rs
?? tests/xcii196_egraph_transport.rs
```

`git diff --stat` lists tracked modifications only; the two new deliverables are
untracked.  Their sizes, from `wc -l`:

```
188 src/tools/arith_derive/egraph.rs
360 tests/xcii196_egraph_transport.rs
548 total
```

The two-line `mod.rs` diff is the `mod egraph;` registration and the
`pub use egraph::*;` re-export.  The `multiscale.rs` diff is the new import, the
updated transfer documentation, the `CoarseningFailed` variant (which also drops
`Copy` from `TransportRefusal`, since it now carries a `String`), and
`transport_with`.

## Notes

* Fingerprints are now keyed on e-graph class identity: the test
  `a_class_keyed_fingerprint_is_retrieved_by_the_expansion` inserts at the class
  of `C` and retrieves through the class of the equal relation `X6 + B*X7 = 0`.
* `transport_with` replaces the observation's `detail` with the coarsening's
  exact `detail` and sets `level = target`, exactly as specified; it never
  invents a refinement and refuses a finer target with
  `IncomparableResolutions`.
* A coarsening the operator refuses is surfaced as
  `CoarseningFailed(reason)`; the test uses a one-word transition so the
  two-word carried pair is missing and the reason names the missing pair.
* No kernel was invoked and no closure is claimed.  The e-graph, the class bank,
  and the transport are exact data-structure operations over the existing
  `LinearEquation` algebra only.
