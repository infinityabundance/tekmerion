# Three-class experiment protocol (T11.40.9.4)

Status: **protocol defined; no arm has been run under this protocol.**
Date: 2026-12-06.

This file records the design of the three-class experiment and, plainly, what
has and has not been executed. Nothing here is a result unless it is marked
with the exact command output that produced it.

## Classes

| # | Class | What the target invariant must express |
|---|-------|----------------------------------------|
| (i) | Variable-length addition | the weighted carry potential `B^i c_i` and the aggregate `Σ_{j<i} B^j (x_j + y_j) = Z_i + B^i c_i` |
| (ii) | Unseen multiply-accumulate | the schoolbook diagonal accumulation `Z_k = Σ_{i+j=k} a_i b_j` over the outer contribution, held out from development |
| (iii) | Nested multiplication loop | the double sum `Σ_k B^k Σ_{i+j=k+…} a_i b_j` with the inner recurrence summed over its own bound |

## Arms (identical budget, no target-specific invariant supplied)

For **each** class, three arms run with the **same** compute budget (same wall
clock, same step cap, same memory cap) and are given **only** the decoded
transition and the specification goal. No arm is handed the target invariant,
a hint, the class name, or a routine name.

1. **Static symbolic solver** — solve the decoded linear relations for an
   invariant in one pass, with a fixed basis and no residual feedback.
2. **Ordinary residual-directed inference** — compute the exact residual,
   propose a correction, repeat, with a fixed basis.
3. **Full DSFB** — residual-directed inference with an adaptive basis and a
   residual history (the frontier configuration).

A run counts only when it produces the target invariant and the run is
replayable from its recorded receipt. Equal budget is a procedural control: if
one arm is given more steps or a larger basis than another, the comparison is
void.

## What has actually run

### (i) Variable-length addition is handled by *forward telescoping*

The add class is already covered by the **forward** summation path
`StepEquation::sum` (defined in `src/tools/arith_derive/lift.rs`, which sums the
per-limb recurrence and telescopes the carries), not by the inverse telescoper.
The surviving boundary is the weighted carry potential `B^i c_i`; the aggregate
is the sum of the per-limb recurrences. This is forward telescoping over the
decoded recurrence.

This is **not** evidence that the inverse telescoper (`inverse.rs`) discovered
anything on the add class. The inverse-telescoping design memo's claim is about
the *inverse* direction; the add class is a forward sum, and no inverse step is
exercised when the add invariant is produced.

Existing probe (an ordinary unit test, **not** one of the three arms), run as
part of `cargo test --offline`:

```
test summation_yields_the_weighted_invariant ... ok
test the_rendered_invariant_is_byte_identical_to_the_previous_text ... ok
```

The add invariant these tests pin (asserted byte-identical to the pre-typed
renderer fixture in `tests/tools_arith_derive.rs`) is:

```
2 EXP (64 * (i)) * bitval(read CF s) + bignum_from_memory(z,i) s = lowdigits a (i) + lowdigits b (i)
```

The **static-symbolic arm is `not run`** for this class, because there is no
static-symbolic arm harness in the tree wired to this protocol. The forward
`StepEquation::sum` result above is the existing derivation path, not an arm
result, and it must not be reported as one.

### (ii) Unseen multiply-accumulate — `not run`

The tree can derive the `madd` relations (`OuterIndexRelation`,
`decoded_madd_relations`), but that is development code, not an unseen held-out
run. No arm has been run on a held-out multiply-accumulate target.

To run this class honestly, the following would be required:

- a **decoded chain** for a held-out multiply-accumulate routine (disassembly,
  loop counters, index relation) that was not used while developing the arms;
- a **withheld human proof**: the target invariant written and sealed by a human
  and not supplied to any arm, so success is judged against it;
- a **sealed environment**: no network, a fixed budget, and receipts for every
  command, so a run cannot be tuned after seeing the target;
- an equal-budget harness implementing all three arms on the same input.

### (iii) Nested multiplication loop — `not run`

No arm has been run on the nested multiplication-loop class.

To run it honestly, the same requirements as (ii) apply, plus:

- a **decoded nested loop** whose inner recurrence is summed over its own bound
  (`CompositionRefusal::NestedRecurrenceNotSummed` is the refusal the tree
  currently raises when that has not happened), so the composed inner summary is
  a real input and not a placeholder;
- a withheld human proof of the double-sum invariant;
- the same sealed, equal-budget harness.

## Summary table

| Class | Static symbolic | Residual-directed | Full DSFB | Notes |
|-------|-----------------|-------------------|-----------|-------|
| (i) add | `not run` | `not run` | `not run` | forward `StepEquation::sum` exists and is tested; it is not an arm result |
| (ii) unseen MA | `not run` | `not run` | `not run` | requires held-out decoded chain, withheld proof, sealed env |
| (iii) nested mult | `not run` | `not run` | `not run` | requires a summed inner recurrence in addition to the above |

No result in this file claims that any arm discovered an invariant under this
protocol. The only executed evidence is the pre-existing add unit test, recorded
verbatim above and in `research/receipts/xcii190-nonoverlap.md`.
