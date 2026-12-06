# XCII.192 — exact coarsening of the arithmetic residual

Date: 2026-12-06. Branch: `staging`. Scope: TODO T11.41.0–T11.41.5 (plus the
coarse-node DAG of T11.41.6.1). All numbers and command lines below are pasted
command output; nothing is hand-typed.

## What changed

- `src/tools/arith_derive/coarsen.rs` (new)
  - A. `Level` (L0–L5), `CoarseningStep` (the four-step lattice), and
    `CoarseningPlan` with `through(step)`, `is_empty()`, `len()`.
  - B. `CoarseDefinition { atom, expansion: LinearEquation }` and
    `CoarseningResult { original, coarse, detail, definitions }` with `check()`,
    `lift()`, `coarse_is_zero()`, `is_evidence_of_closure()` (always `false`).
  - C. `CoarseningRefusal`, `group_carriers`, `array_as_value`,
    `ghost_exponent`, `CoarseningContext`, `coarsen`.
  - D. `CoarseningVerdict`, `assess`.
  - E. `NodeId`, `MathematicalStructure`, `SemanticInterface`, `EvidenceStatus`,
    `ResidualDecomposition`, `CoarseNode`, `CoarseGraph` (`add`, `get`,
    `children`, `is_acyclic`, `len`, `is_empty`).
- `src/tools/arith_derive/mod.rs`: register `mod coarsen; pub use coarsen::*;`.
- `tests/xcii192_coarsening.rs` (new): the eight behaviours.
- `research/receipts/xcii192-coarsening.md` (this file).

Not touched: `src/tools/emit.rs`, `src/bin/capture_outcome.rs`,
`src/tools/residual.rs`, `coverage.csv`, `TODO.md`, HOL files.

## Resource preflight (AGENTS.md §7, §7a)

`free -g` and `/proc/pressure/memory` before the run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          20          87           0          17         104
Swap:            125          21         103
some avg10=0.00 avg60=0.00 avg300=0.00 total=1055258432
full avg10=0.00 avg60=0.00 avg300=0.00 total=1046613688
```

```
mem_guard: available_gb=104 full_avg10=0.00 class=build class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
```

`free -g` and `/proc/pressure/memory` after the run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          20          90           0          15         105
Swap:            125          22         102
some avg10=0.00 avg60=0.17 avg300=0.18 total=1056319500
full avg10=0.00 avg60=0.17 avg300=0.17 total=1047610191
```

## Commands and cap lines (verbatim)

Every build/test/clippy command ran one at a time under `tools/cap.sh 12G`.

Dedicated coarsening target:

```
tools/cap.sh 12G -- cargo test --offline --test xcii192_coarsening
cap.sh: group=1016862 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Full suite (decisive run):

```
tools/cap.sh 12G -- cargo test --offline
cap.sh: group=1025737 rc=0 sampled_group_peak_rss_kb=444324 max_process_vmhwm_kb=429892
```

Clippy:

```
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
cap.sh: group=1025667 rc=0 sampled_group_peak_rss_kb=69340 max_process_vmhwm_kb=46968
```

## Exact test summaries

Dedicated target — `tests/xcii192_coarsening.rs`:

```
running 8 tests
test a_ghost_needs_a_register_dependent_exponent ... ok
test no_lossy_abstraction_reaches_a_definition ... ok
test the_carry_pair_is_grouped_by_structure_not_name ... ok
test a_coarse_zero_with_nonzero_detail_is_not_evidence ... ok
test the_array_is_one_atom ... ok
test the_graph_is_a_dag_and_shares_nodes ... ok
test the_decomposition_replays_exactly ... ok
test the_flat_residual_coarsens_to_one_monomial_per_carry ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Library unit tests (includes the new `coarsen::tests::the_lattice_prefixes_are_ordered`):

```
test result: ok. 445 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
```

Doc-tests:

```
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

The full run's per-binary lines were all `test result: ok.`; no `FAILED`, `error`
or `panicked` line appeared in the run (the `grep -E "xcii192|cap.sh|FAILED|^error|panicked"`
filter printed only the `Running tests/xcii192_coarsening.rs` header and the
`cap.sh:` line).

## Clippy

`cargo clippy --offline --all-targets -- -D warnings` finished with no warning
output and `rc=0` (line above). Clean.

## `git diff --stat`

```
 src/tools/arith_derive/mod.rs | 2 ++
 1 file changed, 2 insertions(+)
```

`git status --porcelain` (the two new files are untracked, as expected):

```
 M src/tools/arith_derive/mod.rs
?? src/tools/arith_derive/coarsen.rs
?? tests/xcii192_coarsening.rs
```

No file outside the allowed set was modified.

## The actual coarse/detail forms observed

Captured from the test binary with a temporary `--nocapture` print (removed
afterwards, before the final test/clippy runs above). `render_relation` renders
`lhs = rhs`; an empty right-hand side means the relation is the zero form.

`madd` flat residual `W*X6 + B*W*X7 - B*W*X6' - B^2*W*X7'` coarsened by
`GroupCarriers`:

```
OBS madd coarse = C*W = B*C'*W ; detail =  =
```

i.e. coarse `C*W - B*C'*W = 0` (two monomials, one per carry), detail `0`
exactly. This is the expected `W*C - B*W*C'` up to the canonical factor order.

Destination array partition collapsed by `ArraysAsValues`:

```
OBS array coarse = nsum {j | j < P} (\j. 2 EXP (64 * j) * z[j]) =  ; detail =  =
```

i.e. coarse is exactly the whole positional sum `Σ_{j<P} B^j z_j` (one atom),
detail `0` exactly.

The `check()` replay asserted in the tests is the independent expansion: every
coarse atom is unfolded by its `CoarseDefinition`, `detail` is added, and the
result is required `same_as(original)`.

## Design notes and the representational gap (honest limits)

- **Exact decomposition.** `CoarseningResult::check` recomputes
  `lift(coarse) + detail` from the definitions and compares to `original` with
  exact `LinearEquation::same_as`. No floating point. `detail` is
  `original - lift(coarse)`, so `check` is a real replay of `r = P C r + (I - P C) r`
  and not a tautology over a stored `detail`.
- **A coarse atom is a definition, not an abstraction.** `CoarseDefinition`'s
  only payload is a `LinearEquation`; there is no field or constructor that
  accepts a rounded number, a truncated form, or an opaque surrogate. Test 8
  pins the exactness this buys by lifting a `2^128` coefficient losslessly.
- **Carry grouping is structural.** `group_carriers` reads `outputs[0]` as the
  low word and `outputs[1]` as the high word (accumulator order) and forms
  `C = lo + B*hi`; it never inspects names. Test 3 builds `X6/X7` and `r8/r9`
  transitions and gets the same `C` structure; a one-word output is refused with
  `NoCarriedPair`.
- **Coset versioning for the pre/post pair.** `coarsen` derives the `C'`
  counterpart by appending `'` to the grouped quantities, so the `madd` residual
  (which mixes pre- and post-state carried words) coarsens both. Versioning is
  defined only for named quantities (`Quantity::Value(ValueTerm::Name(_))`); a
  structured quantity is not primed (the version is skipped).
- **`GhostExponents` coarsening is `Unsupported` on a present symbolic weight.**
  In the typed representation `B^f * X` is one `WeightedAtom`, not the product
  `W * X`; regrouping it into the ghost `W` is not an exact substitution that
  `lift` can invert, so `coarsen` refuses with `CoarseningRefusal::Unsupported`
  rather than fabricate a form. `ghost_exponent` itself still builds the
  definitional record `W := 2 EXP (64 * f)` and refuses a constant exponent
  (test 5). The `madd` failure in this layer is dissolved by `GroupCarriers`
  (test 6) and by treating `W` as a pre-existing atom at decode time
  (`ghost.rs`), not by re-grouping here.
- **`assess` never reports acceptance.** `CoarseZeroWithDetail` is returned when
  the coarse component is zero and the detail is not; `DetailNonZero` when both
  survive; `NotEvidence` when there is no detail to report.
  `is_evidence_of_closure()` is a constant `false`.
- **DAG dedup rule.** `CoarseGraph::add` deduplicates by content — kind,
  children, interface, evidence and residual — ignoring the identity field;
  an identical node returns the existing `NodeId`. `is_acyclic` treats a dangling
  child id as a non-edge and a present-node cycle (including a self-edge) as a
  cycle. Discovery output is a candidate; no kernel call is made.
