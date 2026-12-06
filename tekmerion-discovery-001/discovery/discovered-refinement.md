# The discovered refinement

This file records the correction the engine produced, in the engine's own output,
and the three representation changes that made it expressible. It is a statement
about the **derivation**; it does not claim a kernel close (see `final-proof.md`).

## 1. The engine output (verbatim)

From `tests/xcii179_monomials_w.rs` on the real decoded ARM `bignum_madd` chain,
quoted at `research/receipts/xcii179-monomials-W.md:138-145`:

```
D_T F = C_k*W = B*C_{k+1}*W
generators: C_k*W
chosen: (-1)*C_k*W
G =  = C_k*W
I = Z_k + C_k*W = S_k
D_T I =  =
certificate D_T I = W*x1[x9]' + B*C_{k+1}*W = W*x1[x9] + W*nsum {k | k < N} (\k. (x11 k * x12 k)) + C_k*W
```

Read through the equation renderer (a `LinearEquation` is `Σ terms = 0`, leading
coefficients on the left; `research/receipts/xcii179-monomials-W.md:148-155`):

```
D_T F = W*C − B*W*C'
G     = −W*C
I     = Z + W*C − S
D_T I = 0
```

`DiscoveryOutcome` is
`Candidate { potential = −W*C, decomposition = [], obligations = [conservation (D_T I = 0), non-vacuity], branch = DiscoveryBranch::ResidualMonomial }`
(`research/receipts/xcii179-monomials-W.md:161-164`).

## 2. The three representation changes

### 2.1 `W` — the exponential ghost

`src/tools/arith_derive/ghost.rs` defines `ExponentialGhost`. It is introduced
from the **obstruction direction** `2 EXP (64 * x9) * x1[x9]`, not from a `madd`
literal:

- `index()` is read from the weight (`x9`);
- `step_relation()` is `W' − B^c*W = 0` (here `W' = B*W`, `B = 2 EXP 64`);
- `initial_value()` is `2 EXP (64*0) = 1`;
- `contribution()` records that `W` is the positional weight of the carried entry.

Tests: `the_exponential_ghost_steps_by_b_when_the_index_steps_by_one`,
`the_exponential_ghost_records_initial_value_and_contribution`
(`research/receipts/xcii179-monomials-W.md:93-108`).

### 2.2 Monomials

`src/tools/arith_derive/expr.rs` gives `LinearEquation` a `Monomial` key (a
canonically sorted multiset of `Quantity` factors). The admitted class is degree
≤ 2 (`W*C`, `W*P`); a higher degree is represented exactly, not dropped. `substitute`
distributes a pivot inside a monomial, so `(W*C)[C := C]` and the `W*pivot` case
are exact (`research/receipts/xcii179-monomials-W.md:77-91`).

This is what lets `D_T (W*C)` be computed at all: the term is a product, not a
bare variable.

### 2.3 The difference frame

`ghost::FrameDifference` states the whole-array update as a difference:

```
Z' − Z − W*z_new + W*z_old = 0
```

It is the update lemma minus its pre-store form; both `B^i*z_i + R` forms
subtract, so `R` cancels and `has_remainder_atom()` is `false`. The correction run
never forms `Z = B^i z_i + R`; that relation disappears rather than being solved
(`research/receipts/xcii179-monomials-W.md:110-124`). This is the key difference
from the XCII.175 decomposition probe, which retained the remainder and obstructed.

## 3. The correction and its certificate

The residual `W*C − B*W*C'` offers the generator `W*C` (the atom `C'` has no post
image `C''`, so it proposes none). The exact solver chooses coefficient `−1`, so

```
G = −W*C
I = F − G = Z + W*C − S
```

The certificate view rewrites the pre-pass residual as the ghost weight times the
per-pass left-hand side:

```
D_T I = W*(zn + B*C' − C − zo − P) = W*(per-pass) = 0
```

because the per-pass fact sets the bracket to zero
(`research/receipts/xcii179-monomials-W.md:151-159`). The per-pass fact is a
supplied fact of the frame system; `D_T I = 0` is exact relative to it.

## 4. What the refinement is, and is not

- It **is** a residual-directed derivation: the generator is read off the
  residual monomials, and the solver names both the branch
  (`DiscoveryBranch::ResidualMonomial`) and the potential.
- It is **not** blind discovery. `W*C` equals Harrison's hand-written term at
  `.bench/s2n-bignum-bench/s2n-bignum/arm/proofs/bignum_madd.ml:128`; see
  `CLAIMS.md` §3.3.
- It is **not** a kernel result. `D_T I = 0` is a derivation-level fact; the
  kernel obligations are the four in `final-proof.md`.
- The generator rule is restricted: a residual monomial proposes a generator only
  when its non-ghost factor is versioned (`C` yes, `C'` no). Generalisation (one
  ghost per memory-index expression) is a typed plan and a unit test
  (`research/receipts/xcii187-ablation.md:162-181`), not an emitter integration.
