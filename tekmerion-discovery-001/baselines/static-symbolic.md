# Baseline — static symbolic solver

**Status: `not run`.**

There is no measurement of a static symbolic solver on the decoded `madd` chain
in this tree, and this file does not invent one. Any number presented as a
"static-symbolic baseline" would be fabricated. The table below is therefore a
statement of absence, not a result.

| baseline | ghost | monomials | run? | outcome |
|---|---|---|---|---|
| static symbolic solver (e.g. a difference-field / Gosper-style telescoper or a CAS recurrence solver applied to the decoded relations) | n/a | n/a | **not run** | **not measured** |

## Why it is absent

The discovery engine in this tree is residual-directed: it builds a monomial
system from decoded relations, solves it exactly over `Z[B]`, and reads a
generator off the residual (`research/receipts/xcii183-solver-completeness.md`,
`xcii179-monomials-W.md`). A *static symbolic* arm would be a different program:
one that takes the recurrence/sequence and attempts telescoping without the
residual-monomial frame and without the exponential ghost. That program was not
written or invoked, so there is no equal-budget comparison to the A0–A3 arms of
`baselines/ablation.md`.

## What it would require to be a real baseline

To report a static-symbolic result honestly, a future run would need **all** of:

1. a **named implementation** and version of the static solver (e.g. a pinned
   difference-field implementation, a pinned CAS, or a purpose-written
   telescoper), with the source or package digest recorded;
2. the **same decoded `outer`/`inner` relations** fed to A0–A3, so the only
   difference is the method;
3. the **same budget** (`SearchBudget { max_steps: 4096 }`) and the same declared
   cost metric (`src/tools/cost.rs`, XCII.186);
4. a recorded **outcome per target**: `solved` with the discovered invariant, or
   `refused` with the reason (e.g. "not a hypergeometric term", "no certificate");
5. for any claimed advantage, a **kernel check** of the produced invariant, not
   just a derivation-level `Candidate`, and an independent adjudication;
6. the **contamination caveat**: `madd`'s answer is already in the trusted corpus
   (`.bench/s2n-bignum-bench/s2n-bignum/arm/proofs/bignum_madd.ml:128`), so `madd`
   cannot separate the methods as discovery evidence. A static-symbolic comparison
   on `madd` would be engineering, not a blind comparison.

Until that run exists, the correct entry is `not run`, and `CLAIMS.md` §3.4 says
plainly that no advantage over prior art is established.
