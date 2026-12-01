# XCII.2 — official evaluator run: ARM halving p256, p384, p521 (→ 55/898)

- **Date:** 2026-12-01
- **Authority:** the s2n-bignum-bench Pass@1 static pipeline
  (`retrieve-problem.py` → `combine-answer-and-setup.py` → `run-answers.sh` →
  `collect-verdicts.py`), unmodified, against the answers `target/debug/emit
  --mode answer` produces (the `BRIDGE_HALF_REF_TAC` route of commit `172846a`).
- **Mechanism:** `tools/bridge_half_ref.ml` (`research/receipts/telos032-half-close.md`).

## Verdict (`eval-20261201_191139`, tracked 120 s per-problem budget, `num_cores=1`)

```
Problem,Verdict
arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT,OK
arm.bignum_half_p384.BIGNUM_HALF_P384_CORRECT,OK
arm.bignum_half_p521.BIGNUM_HALF_P521_CORRECT,OK
--,
SUMMARY,
OK,3
```

```
judge: arm.bignum_half_p256 ... OK    PROFILE ... 2.710 OK
judge: arm.bignum_half_p384 ... OK    PROFILE ... 4.962 OK
judge: arm.bignum_half_p521 ... OK    PROFILE ... 6.564 OK
```

Confirmation run `eval-20261201_191442`: same three `OK` (`2.747` / `5.006` /
`6.629` s). All `run.errlog` 0 bytes; no TIMEOUT/FAIL/CHEATING. Cap never fired
(group peak ~0.96 GB). The halving proofs are small (the SAT slice is a short
word identity), hence the seconds vs tripling's 40–105 s.

## Effect on coverage

Adds three official `OK` tasks over the prior ledger (48 + 4 tripling = 52). The
canonical ledger now records **55/898**, the union of
`xcii1-official-eval-48.csv` (48), `xcii2-official-eval-triple.csv` (4) and
`xcii2-official-eval-half.csv` (3). Prior receipts are preserved unchanged.

## x86 (`eval-20261201_203408`, tracked 120 s budget, `num_cores=1`)

The same `BRIDGE_HALF_REF_TAC` route via `emit_x86` also closes all three x86
halving tasks:

```
Problem,Verdict
x86.bignum_half_p256.BIGNUM_HALF_P256_CORRECT,OK
x86.bignum_half_p384.BIGNUM_HALF_P384_CORRECT,OK
x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT,OK
--, SUMMARY, OK,3
judge: ... OK    PROFILE ... 3.332 / 5.903 / 6.978 OK
```
(`p256`/`p384` are `neg=true`; `p521` `neg=false`. Errolog sizes all 0.)

## Effect on coverage

Adds six official `OK` tasks over the prior ledger (48 + 4 tripling = 52): 3 ARM
+ 3 x86 halving. The canonical ledger now records **58/898**, the union of
`xcii1-official-eval-48.csv` (48), `xcii2-official-eval-triple.csv` (4) and
`xcii2-official-eval-half.csv` (6). Prior receipts unchanged.

Remaining halving: p256k1, sm2 (held-out guard) on both arches. Tripling
remaining: p521 (sparse), x86 non-alt p256/p384 (dual-carry, TELOS.032b),
p256k1/sm2 (held-out).
