# Pre-registration: coarsening precision (XCII.193)

**Status: written before any measurement.** This document was written before the
`cargo test` run of this cycle. It fixes the hypothesis, the metric, and the
decision rule so that a later result cannot be reframed after the fact.

**No precision measurement has been taken yet.** The tests in this cycle use
synthetic observations only. This document makes **no claim about the precision of
a real bank** and no claim about any kernel result.

## Hypothesis (per coarsening level)

For each level `L` in the lattice `Flat < GroupCarriers < ArraysAsValues <
GhostExponents`:

> A fingerprint of the bank that matches an observation at level `L` predicts that
> the stored `candidate_refinement` will discharge that observation.

A match is a **candidate**, never an acceptance. The kernel remains the judge; a
match selects what to try, not what is true.

## Metric

For each level `L`, the measured precision is the exact rational

```
worked(L) / matched(L)
```

where `matched(L)` counts retrievals tried at `L` and `worked(L)` counts those
whose stored refinement actually discharged the observation. Both are exact
integers; there is no floating point and no smoothing. A level with
`matched(L) = 0` has *no* precision (`None`), which is not the same as a precision
of zero.

A false retrieval is recorded as a cost: it increments `matched` without
incrementing `worked`.

## Decision rule

```
coarsest_level_at_least(n, d)
```

returns the coarsest level `L` (checked from coarse to fine) whose measured
precision satisfies

```
worked(L) / matched(L)  >=  n / d
```

with the comparison performed exactly as `worked * d >= n * matched` in
arbitrary-width integers. This implements the design position "coarsen only as far
as measured precision holds, and no further": a coarser level that does not meet
the bar is not used.

## Aliasing risk

Two different causes can share one coarse signature. Coarsening discards fine
atom names and can discard the distinction that made a stored refinement work.
A false retrieval therefore costs search budget and must be recorded as a failed
trial, never discarded. The bank's structural matching (degree/coefficient shape
plus semantic domain) is deliberately coarse; it is a candidate generator, not a
classifier.

## Scope of this cycle

* The nine tests in `tests/xcii193_signature_bank.rs` exercise the Rust surface
  only: shape helpers, structural retrieval, exact precision arithmetic, the
  level decision rule, outcome recording, transport refusal, exact drift/slew, and
  a local-without-global progress classification.
* All observations are **synthetic**. No real defect bank is queried and no
  kernel run is performed.
* Consequently: **no precision measurement has been taken yet**, and this
  document makes no empirical claim about any level's `worked / matched`.
