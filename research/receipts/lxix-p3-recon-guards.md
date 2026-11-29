# LXIX — P3 reconnaissance, part 1: which routes `2p ≤ E` actually excluded

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `d18e215` + this change. Analysis only; no tracked source changed.
- **Why:** `TWO_CARRY_RESIDUE` (LXIV) drops `2*p <= E`. Before any emitter or `tools/bridge.ml` change, we
  should know which routes the dropped hypothesis was actually excluding — it is not the same for all
  five SAT-bound additions, because the limb base `E = 2^(64 * limbs)` differs per field.

## 1. Exact arithmetic (big-integer, not floating point)

`E` is the base the residue route computes from the emitted telescope, `2^(64 * LENGTH xs)`:

| family | limbs | `E` | `p < E` | `2p ≤ E` |
|---|---:|---|---|---|
| p25519 | 4 | 2²⁵⁶ | yes | **yes** |
| p256 | 4 | 2²⁵⁶ | yes | **no** |
| p256k1 | 4 | 2²⁵⁶ | yes | **no** |
| p384 | 6 | 2³⁸⁴ | yes | **no** |
| p521 | 9 | 2⁵⁷⁶ | yes | **yes** |
| sm2 | 4 | 2²⁵⁶ | yes | **no** |

Reproduce (exact, `Math::BigInt`):

```sh
perl -MMath::BigInt -e '...'   # see `.bench/p3recon/check.pl`, same six lines of arithmetic
```

## 2. What this changes

1. **Four routes, not five, are blocked by the dropped hypothesis.** p256, p256k1, p384 and sm2 all have
   `2p > E` because their moduli are within a few bits of `E`; `TWO_CARRY_RESIDUE` is exactly the theorem
   they need.
2. **p521 was never blocked by `2p ≤ E`.** With 9 limbs, `E = 2⁵⁷⁶` and `2·p521 < 2⁵²² ≪ E`. So whatever
   stops p521 from taking the residue close is a *different* guard — most plausibly the selector check
   (`tools/bridge.ml` requires the written value's condition to be exactly `~c13`) or the chain-discovery
   shape, not the arithmetic hypothesis. This is the cheapest of the five to investigate, and it is the
   largest single cost in the group (421,975,664 of the 1,004,018,159 strict inferences, 42 %).
3. The reconnaissance item LX.5.3 (a)/(b) is therefore answered: **p < E holds everywhere; 2p ≤ E holds
   for p25519 and p521 only.** What remains is (c): for each route, what the machine's final written-value
   selector actually is.

## 3. What is *not* established here

- The selectors. These are not visible in the goal text (`bignum_from_memory (z,n) = (m+n) MOD p`); they
  appear only after the machine's execution is symbolised, so establishing them requires either running
  the generated proof and reading the bridge's own note, or reading the s2n-bignum assembly directly.
  The existing `.bench/xlviii-portable/answers/*` emission logs report `fallback=1 reason=proof-failed`,
  which is ambiguous between "the recogniser fired and the close failed" and "the recogniser never ran",
  so they do not settle it.
- Whether p521's ten-limb-spanning top limb (its modulus occupies 521 of 576 bits) breaks the chain
  discovery independently of the selector.
- Any measured inference reduction. The 1.004-billion figure stands as the existing expenditure, and
  nothing here changes it.

## 4. Next step (cheap, decisive)

For each of p521 first, then p256, run the generated additive proof once and capture the bridge's own
`TEKMERION_RESIDUE_CLOSE fallback=1 reason=…` note with the *specific* message rather than
`proof-failed`, then read the machine's final `csel`/`cset` in
`.bench/s2n-bignum/arm/proofs/bignum_add_<family>.ml`'s ELF words. p521 is the best first target: it is the
only route where the dropped hypothesis was never the blocker, and it is 42 % of the total expenditure.
