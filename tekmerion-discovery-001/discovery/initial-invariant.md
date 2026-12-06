# The initial invariant and why it fails

The first guess for a conserved quantity on the decoded `madd` loop is the naive

```
F = Z − S
```

where `Z = bignum_from_memory(z,p)` is the destination accumulator and `S` is the
running weighted partial sum. This file records why `F` is **not** invariant, and
what the failure forces. It reconstructs the derivation from
`research/receipts/xcii179-monomials-W.md` §3; the engine output quoted there is
produced by `tests/xcii179_monomials_w.rs` on the real decoded ARM chain.

Source of the decoded facts:
`research/receipts/xcii179-monomials-W.md:128-134`.

## The frame facts the engine is given

The decoder supplies five relations on the real `bignum_madd` chain:

```
W' = B*W                         (exponential ghost step, B = 2 EXP 64)
Z' = Z + W*zn − W*zo             (store frame)
S' = S + W*P                     (partial-sum extension)
zn + B*C' = C + zo + P           (per-pass step)
pivot: the carried register pair C_k = val X6 + B*val X7
```

`W = 2 EXP (64 * val X9)` is the positional weight read from the outer counter
register, `zn`/`zo` are the new/old destination limbs, and `P` is the per-pass
partial product.

## The derivative of the naive target

Applying the transition `T` (the four `'`-relations) to `F = Z − S`:

```
D_T F = (Z' − Z) − (S' − S)
      = (W*zn − W*zo) − W*P
      = W*(zn − zo − P)
```

Using the per-pass step `zn + B*C' = C + zo + P`, i.e.
`zn − zo − P = C − B*C'`, this is

```
D_T F = W*C − B*W*C'
```

which is **not zero**. The naive invariant fails for a structural reason:

- the destination update and the partial-sum update are both weighted by the
  *current* weight `W`, but the carried term they need to cancel is `C` under the
  *next* weight `B*W`; the two weights differ by the factor `B`;
- the per-pass step itself is `zn + B*C' = C + zo + P`, so the residual is a
  difference of a term at weight `W` and a term at weight `B*W`, not a single
  monomial.

This is the observable that drives the discovery: the residual is a *difference
of monomials* `W*C` and `B*W*C'`, and the engine reads a generator off the
residual rather than trying to close `F` directly.

## What the failure forces

1. **A ghost weight is required.** Without `W` (the exponential ghost), the
   residual cannot be written as `W*(…)`; the no-ghost arms of the ablation
   obstruct with `{Z_k, B^k*z_k, R}` (`baselines/ablation.md`, A0/A2).
2. **Monomial keys are required.** The residual terms are degree-2 products
   `W*C`, `B*W*C'`; a degree-1 solver is `Unsupported` on them (A1).
3. **The correction is the residual's generator, negated.** The residual offers
   `W*C` as a generator; taking it with coefficient `−1` gives
   `G = −W*C` and hence `I = F − G = Z + W*C − S`.

The next file (`discovered-refinement.md`) records that correction and its
certificate; `final-proof.md` records what the kernel did with it.
