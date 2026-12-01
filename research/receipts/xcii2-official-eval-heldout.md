# XCII.2 — held-out generalisation run: tripling/halving on p256k1/sm2 (→ 66/898)

- **Date:** 2026-12-01
- **Decision (prior to verdicts):** `research/receipts/telos032-heldout-scope.md`.
  The `ref_triple`/`ref_half` mechanisms are family-agnostic (no per-prime code)
  and were frozen and accepted on p256/p384/p521 first; this run applies them
  **unchanged** to the held-out p256k1/sm2 as the generalisation test, via the
  disclosed spent allowance `research/telos032-heldout-spent.json`.
- **Authority:** the unmodified s2n-bench Pass@1 pipeline (`eval-20261201_204240`,
  tracked 120 s/problem budget, `num_cores=1`, cap never fired ≈1 GB peak).

## Verdicts (verbatim)

```
Problem,Verdict
arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT,OK
arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT,OK
arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT,OK
arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT,OK
x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT,OK
x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT,OK
x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT,OK
x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT,OK
x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT,FAIL
x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT,FAIL
--, SUMMARY, FAIL,2, OK,8
```

PROFILE (OK): arm half p256k1 4.66 s, arm half sm2 2.91 s, arm triple p256k1
67.29 s, arm triple sm2 58.62 s, x86 half p256k1 4.88 s, x86 half sm2 3.42 s,
x86 triple p256k1_alt 69.29 s, x86 triple sm2_alt 41.47 s.

## The two failures (reported, not hidden)

`x86.bignum_triple_{p256k1,sm2}` (the **non-alt** x86 routines) fail with
`ANSWER_EXCEPTION: Failure("CSAT: cadical did not report UNSAT, exit 10")` — the
same ADCX/ADOX dual-carry boundary already recorded for x86 non-alt p256/p384
tripling (TELOS.032b). The `_alt` x86 routines close.

## Interpretation

The frozen, family-agnostic mechanism **generalised** to: all ARM tripling+halving
on p256k1/sm2, all x86 **halving** on p256k1/sm2, and the x86 `_alt` tripling. It
did **not** transfer to the x86 non-alt dual-carry tripling routines — a shape the
single-pass reference slice does not cover (already known, not a regression). No
tuning was applied; these are the observed verdicts.

## Effect on coverage

Adds 8 official `OK` over the prior ledger (58). The canonical ledger records
**66/898** = union of `xcii1` (48) + `xcii2-triple` (4) + `xcii2-half` (6) +
`xcii2-heldout` (8). **Halving is complete 10/10**; **tripling is 8/15** (7 open:
ARM p521 sparse; x86 p521 + p521_alt sparse; x86 non-alt p256/p256k1/p384/sm2
dual-carry, TELOS.032b).
