# XCII.198–200 — the D-vs-E result and two inner-`madd` experiments

Session date: 2026-12-06. Branch `staging`. Continuation of the T11.41 intake.

## XCII.198 — D vs E on the real history (T11.41.9.2, T11.40.9.5)

The pre-registered expectation was that drift/slew reorganise the same residuals and add no
information. It was measured, not assumed:

```
r0 at GroupCarriers = C*W = B*C'*W
r1 at GroupCarriers = 0
r2 at GroupCarriers = 0
d1 = B*C'*W = C*W      d2 = 0
D candidate = -1*C_k*W      E candidate = -1*C_k*W
same_candidate = true       drift_slew_added_information = false
```

Receipt `research/receipts/xcii198-history.md`; pre-registration and results in
`research/experiments/history-d-vs-e.md`.

## XCII.199 — the carriers, instantiated (T11.40.8.1, negative)

Two capped captures. With `EXISTS_TAC` for `A`, `C`, `Zi` and `REPEAT CONJ_TAC`:

- the `A` premise **closes**;
- **P1 and P3 do not**, because the 120 hypotheses contain no `read X7 s2 = read X7 s1`, no
  `read X8 s3 = read X8 s1`, and no `S5 = S1`;
- capture: artifact `c0c21f23…`, `Residual` at **6** subgoals (`5 → 6`, an increase caused by
  splitting the conjunction, not progress).

Receipt `research/receipts/xcii199-inner-witness.md`.

## XCII.200 — the stability facts (T11.40.8.2, negative)

One capped capture (the stop condition was met, so the second was not spent).

- The two **source-region** equalities prove (both sides are hypothesis-equal to `a`/`b`).
- The two **register-stability** facts do not: the residual has only a whole-exit
  `MAYCHANGE … s0 s5`, `ARM_VSTEPS_TAC` emits facts only for components in the write tree, and the
  prelude contains no `MAYCHANGE`-to-`read` frame lemma that can be `MATCH_MP_TAC`-ed. The frame is
  a conversion (`STATE_UPDATE_RULE` / `READ_OVER_WRITE_TAC`) that fires only on literal write trees,
  not on the opaque `s1/s2/s3`.
- Capture: artifact `365ec2c1…`, `Residual` at **8** subgoals; `emit.rs` restored and **unchanged**.

Receipt `research/receipts/xcii200-stability.md`.

## What the two experiments establish

The inner exit has a **dependency ordering**, not a missing insight:

```mermaid
graph TD
    A["goal 2: pointwise frame (exists s, j != i preservation)"] --> B["goal 0 P1/P3: carriers at s1 vs s2/s3/s5"]
    B --> C["goal 0: NESTED_CONSERVATION closes"]
    C --> D["inner exit closes"]
```

`P1` and `P3` are algebraically equivalent to the conservation conclusion, so **no choice of
`(C, Zi)` alone can close goal 0** from the current hypotheses. The bridge must come from inside
the simulation (per-step state equations) or from a checked frame lemma, or goal 2 must be closed
first by the checked `BIGNUM_FROM_MEMORY_UPDATE_*` route (the 04:04 review's smaller certificate).

This is recorded as `T11.40.8.9`, with the three options and (c) marked preferred.

## Verified by the orchestrator

- `xcii199` 2 passed, `xcii200` 3 passed (re-run here).
- `emit.rs` has **no** modified lines (`git status` clean on tracked files); the experimental diff
  is preserved under `.bench/xcii200/experimental-emit.diff`.
- Full-suite and clippy results are in the two receipts (`cargo test` exit 0; clippy `-D warnings`
  clean).

## Ledger

- Coverage remains **253/898**; the `madd` capture is `Residual` at 5 subgoals (the 6 and 8 are
  experimental artifacts, not the committed emitter); no evaluator was run.
- T11.41.9.2 and T11.40.9.5 are now done (measured, negative on the information advantage).
- T11.40.8.1/.2 are recorded as partial negatives with exact residuals.

## Next, in order

1. Choose and record T11.40.8.9's option (preferred: (c), the pointwise frame by the checked update
   route).
2. Close goal 2, then re-try goal 0 with the carriers.
3. Only then the x86 transfer; the x86 obstruction is a different structural issue (no destination
   store is indexed by the outer counter `r10`; `research/receipts/xcii133-x86-madd-decode.md` §6).
