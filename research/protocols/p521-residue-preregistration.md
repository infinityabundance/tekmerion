# Pre-registration — P-521 additive residue reconnaissance

- **Registered:** 2026-11-29, **before** the P-521 proof trace is examined. Commit order is the evidence:
  this file is committed ahead of any reconnaissance result.
- **Baseline to beat (measured, cross-field table / axis-A runs):**
  `arm.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` strict cost **421,975,664** primitive kernel
  inferences, of which `INT_RING = 0` and `C = 0`.
- **Why P-521 first:** it is **42.03 %** of the five-route 1,004,018,159 total, and it is one of the two
  routes that already satisfy the shipped lemma's `2*p <= E` guard (LXIX: `p521 < E = 2^576` and
  `2*p521 < 2^522 < E`). Its blocker is therefore *not* the arithmetic hypothesis that
  `TWO_CARRY_RESIDUE` removes.

## Candidate mechanisms (both recorded before inspection)

### M-A — storage-radix two-carry

Applicability conditions, exactly those of `TWO_CARRY_RESIDUE` (LXIV):

```
0 < p, p < E, p + K = E,
M < p, N < p,
M + N = S + E*bitval c0,
S + K = T + E*bitval c1,
S < E, T < E
⟹ ¬(c0 ∧ c1) ∧ (M+N) MOD p = (if c0 ∨ c1 then T else S)
```

Machine-side requirements: a sum telescope at radix `E = 2^(64·9) = 2^576`; a correction telescope
subtracting `p` at the *same* base; and a written-value selector equal to the **union** carry
`¬(c0 ∨ c1)`.

**Falsifiers:** the correction chain's base differs from the sum chain's; the selector is neither
`¬c13` nor `¬(c0 ∨ c13)`; there is no correction telescope at all.

### M-B — Mersenne end-around

`p = 2^521 − 1`, so `2^521 ≡ 1 (mod p)`. Let `H = 2^521` and `s = M + N = q·H + r` with
`0 ≤ r < H`. Under `M < p`, `N < p`: `s < 2p = 2H − 4`, so `q ∈ {0,1}` and `r + q ≤ p`. Hence

```
s MOD p = if r + q = p then 0 else r + q
```

Machine-side requirements: the implementation extracts the carry out of bit 521 (equivalently folds the
576-bit storage value down to 521 bits) and **adds it back** (end-around carry), rather than subtracting
`p` from the full storage word.

**Falsifiers:** no end-around carry / no 521-bit fold in the instruction sequence; the code performs a
full-width conditional subtraction of `p`; the top limb is treated as an ordinary 9-bit limb with no
special shift or mask.

### M-C — neither (recorded so a null result is pre-committed)

The machine performs something else — e.g. a Barrett-style or a byte-wise correction — and no residue
certificate of either shape applies. In that case the reconnaissance result is "neither mechanism is
realised" and no feasibility probe is warranted until the actual identity is derived from the machine
equations.

## Staged objectives (proposed, **not** predictions)

| milestone | strict inferences | reduction | status |
|---|---:|---:|---|
| baseline (measured) | 421,975,664 | 1× | existing |
| functional | exact theorem via structural arithmetic | — | to be demonstrated |
| initial breakthrough | ≤ 42,197,566 | 10× | proposed |
| strong breakthrough | ≤ 4,219,756 | 100× | proposed |
| stretch | ≤ 1,000,000 | ≈422× | proposed |

These are divisions of the measured baseline by 10, 100 and 422, registered as objectives so that a
partial result cannot be retro-fitted into a win.

## What the reconnaissance must record (acceptance contract)

| inspection | required evidence |
|---|---|
| sum telescope | limb equations, carry connections, aggregate radix |
| top limb | effective width, masks and shifts |
| correction telescope | actual constant vector, if present |
| reduction identity | storage-radix correction vs Mersenne folding |
| selector | exact condition and polarity |
| existing planner | first **precise** rejection reason, not `proof-failed` |
| alternative certificate | mathematical identity justified by the machine equations |

## Decision rule, fixed in advance

- If M-A applies (selector is the union carry): integrate `TWO_CARRY_RESIDUE`, then measure.
- If M-B applies (end-around carry): prove the Mersenne certificate first, then measure.
- If M-C applies: record the actual identity, prove the matching certificate, then measure.
- If the machine realises a union-carry selector **and** an end-around fold, prefer whichever certificate
  is closed by the *actual* equation, and record which one and why.
- Whatever the outcome, the earlier stages of the emitted proof are unchanged, so the measured reduction
  must be reported against 421,975,664 on the same accounting (strict, solver-free assembly).
