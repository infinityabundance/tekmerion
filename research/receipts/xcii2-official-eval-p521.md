# XCII.2 — official evaluator: p521 tripling (guarded raw route) → 72/898

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Mechanism:** the p521 tripling spec is **guarded** (`n < p_521`, `p = 2^521−1`,
  9 limbs, W=576), unlike p256/p384. With `n < p` and `3n < 3·2^521 < 2^576`, no
  normalisation is needed: `ref_add`/`ADD_REF_VAL` compose twice on the already
  canonical input. `TRIPLE_REF_VAL_WORD` cannot apply (its `2^(W-1) ≤ p`
  hypothesis is false at p521), so a new lemma `TRIPLE_RAW_VAL_WORD` and tactic
  `BRIDGE_TRIPLE_RAW_REF_TAC` were added to `tools/bridge_triple_ref.ml`
  (both `hyps=0`). Unguarded p256/p384 keep the `ref_norm` route unchanged.

## Verdicts (`eval-20261201_213215`, tracked 120 s budget, num_cores=1)

```
Problem,Verdict
arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT,OK
x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT,OK
x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT,FAIL
--, SUMMARY, FAIL,1, OK,2
```

```
PROFILE arm.bignum_triple_p521          106.806 OK   (13.2 s headroom, 11.0% — FRAGILE)
PROFILE x86.bignum_triple_p521_alt       72.206 OK   (47.8 s headroom, 39.8%)
PROFILE x86.bignum_triple_p521           27.289 FAIL (fail-fast, not a timeout)
```

## The one failure (reported, not hidden)

`x86.bignum_triple_p521` fails `ANSWER_EXCEPTION: Failure("CSAT: cadical did not
report UNSAT, exit 10")` — cadical reports SAT, so the residual word equation
(machine's 9 output limbs vs `ref_add (word p) (ref_add (word p) x x) x`) is
*satisfiable* under the simulated facts. The non-alt x86 p521 routine uses an ADX
`adcx`-doubling followed by a `subq`/`movl $512`/`sbbq` fold, whereas ARM and
x86-alt match the plain add-then-conditional-subtract shape the two-`ref_add`
model expects. This is a genuine route/shape mismatch (recorded as
`official_failure`), not a budget issue.

## Effect

Coverage 70 → **72/898**. **Tripling 14/15** (the one open is the x86 non-alt
p521 shape above). Halving 10/10. One task is now `official_failure`;
`arm.bignum_triple_p521` at 11.0% headroom joins `arm.bignum_triple_p384` (12.9%)
as **fragile**.
