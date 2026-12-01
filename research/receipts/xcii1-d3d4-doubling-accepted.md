# XCII.1 / 4.8 — D3/D4 doubling accepted: p256k1, p521

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Seal base (C1):** `dee5c8d215a8ccc05e6a92cb744af85e8b223992`
- **Seal closure (C2, tag `freeze-xcii1-d3d4`):** `996358497b8926f19e5694aef06792df52e34d34`
- **Seal record (C3):** `e362da74b59cbb6e13ee494c47bf86cbb7f889be`
- **Protocol:** `research/protocols/structure-dispatch-preregistration.md` §4.8
- **Closure:** `research/protocols/structure-dispatch-d3d4-freeze-closure.json`
  (`source_digest 0a66ac07…`); `freeze verify` and `freeze check-tag` both OK.

## Result

**2 of 2 D3/D4 accepted. Corpus 40 → 42 of 898. All six doubling routines now close.**

| task | class | limbs | emitted (sealed) | proof run | `STATEMENT_OK` |
|---|---|---|---|---|---|
| `arm.bignum_double_p256k1` | D3 single-constant/single-CSEL | 4 | 382,254 B `73aa1926…` | cap peak ≈ 2.05 GB | **yes** |
| `arm.bignum_double_p521` | D4 carry-in-threshold-mask | 9 | 382,250 B `371148f2…` | cap peak ≈ 2.00 GB | **yes** |

## Evidence, verbatim

```
STATEMENT_OK task=arm.bignum_double_p256k1 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p256k1
STATEMENT_OK task=arm.bignum_double_p521 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p521
```

Proved conclusions (verbatim tails):

```
==> bignum_from_memory (z,4) s = (2 * n) MOD p_256k1))
==> bignum_from_memory (z,9) s = (2 * n) MOD p_521))
```

Each `.correct` has 0 `STATEMENT_FAIL` lines. D4's 576-bit SAT instance did not exhaust the 12 G cap
(peak ≈ 2.00 GB).

## Artifacts (paths and digests; `.bench/` is git-ignored)

| artifact | size | sha256 |
|---|---|---|
| `.bench/dropin/arm/secp256k1/bignum_double_p256k1.correct` | 801,586 B | `f0cd51fb9c1b36b23f466d43feb97970b73a73f2df010bb9c6983b8c4335f585` |
| `.bench/dropin/arm/p521/bignum_double_p521.correct` | 800,440 B | `50c3ab6900cde337a5475341226505130d936d324ee5c85791e80b58d1aa0183` |

Note: the p256k1 curve directory is `secp256k1` (not `p256k1`); the first build attempt failed with
`No rule to make target 'p256k1/…'` until the correct directory was used.

## The mechanism, stated precisely

D3 (shift/extract with a single folded constant) and D4 (carry-in threshold plus a final mask, no
selector) are structurally unlike D2 (subtract-modulus) and unlike D1 (additive top-bit fold). All
four classes close through **one** generic route because `BRIDGE_ADD_REF_TAC` proves the semantic word
equality `val (ref_add (word p) xw yw) = val w` and does not inspect how the routine forms the double.
That is the concrete demonstration that dispatch is by shape, not by name.

## Scope

- D3/D4 **development** run, disclosed in §4.8.1: the classes were known from the §9.2 classifier
  (decoded objects only), so this is coverage evidence for the mechanism, not a fresh held-out test.
- All six preregistered doubling routines are now accepted (§4.6 + §4.7 + §4.8): 42/898.
- `bignum/triple` (15 routines) and `bignum/half` (10 routines) are the next carry-chain families and
  were not run here.
- Trusted base unchanged: HOL Light kernel, OCaml runtime, aarch64 assembler, the statement-extraction
  oracle (reads each task's own `_CORRECT` conclusion only), and the emitted-answer/object
  correspondence.
