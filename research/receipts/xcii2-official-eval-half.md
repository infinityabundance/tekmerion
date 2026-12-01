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

Remaining ARM halving: p256k1, sm2 (held-out guard). x86 halving (5 tasks) is
wired but not yet built/evaluated.
