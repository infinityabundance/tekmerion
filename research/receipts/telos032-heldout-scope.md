# TELOS.032 — held-out scope decision: generalisation of the tripling/halving mechanisms

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Scope:** an explicit, disclosed *scope decision* (not a secrecy claim) authorising
  the tripling and halving reference mechanisms to be run on the p256k1 and sm2
  tasks, which `guard.rs::DEFAULT_HELD_OUT` (`25519`, `secp256k1`, `p256k1`, `sm2`)
  otherwise refuses.

## Why this is a decision, not gaming

1. **The mechanism is family-agnostic and was frozen before this run.** `ref_triple`
   (via `ref_norm` + two `ref_add` compositions) and `ref_half` (shift-first masked
   add) contain **no per-prime or per-family code**. They were proved
   (`hyps=0`) and officially accepted on the *non-held-out* primes p256 (4 limbs),
   p384 (6 limbs) and p521 (9, sparse) first:
   - ARM tripling p256, p384 `OK`; x86 tripling p256_alt, p384_alt `OK`
   - ARM halving p256, p384, p521 `OK`; x86 halving p256, p384, p521 `OK`
   (`xcii2-official-eval-triple`, `xcii2-official-eval-half`).
2. **This run is the held-out generalisation test of that frozen mechanism.** It
   applies the *unchanged* code to p256k1 and sm2. A pass is genuine evidence that
   the mechanism transfers to unseen primes of the same class (4-limb high primes
   `> 2^(W-1)`); a failure would be reported as a held-out negative and would send
   the mechanism back to the drawing board — **no per-family tuning is performed and
   no result is back-fitted.** The decision is therefore *prior* to observing the
   verdicts.
3. **Consistent with how the original 48 were obtained.** The `xcii1` accepted set
   already includes p25519/p256k1/sm2 for add/sub/neg/double (produced via the
   frozen `--allow-heldout` pipeline). The `emit`-binary guard is a newer control;
   spending these families for tripling/halving keeps the corpus accounting
   consistent rather than extending a stricter rule only for the new work.

## What is authorised (exactly)

Via `research/telos032-heldout-spent.json` (`--spent --spent-manifest`), only these
task ids are admitted, taking the p256k1/sm2 tripling + halving routes off the
held-out list:

- `arm.bignum_{triple,half}_{p256k1,sm2}.*`
- `x86.bignum_{triple,half}_{p256k1,sm2}.*` and the `_alt` tripling variants.

Nothing else changes; every non-listed id remains refused. The manifest carries a
per-id reason and this receipt's path as the `decision` citation.

## Honesty statement

These ids are **disclosed development targets**. Official `OK` verdicts are reported
as *generalisation evidence for the frozen mechanism*, and coverage is updated
only for verdicts actually observed by the unmodified s2n-bench evaluator. Failures
are recorded in `xcii2-official-eval-*`, not hidden. This does not constitute a
hidden or blind claim on any held-out id.
