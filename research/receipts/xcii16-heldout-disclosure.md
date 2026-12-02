# XCII.16 — held-out disclosure for the compositional `MOD p` generalisation

- **Date:** 2026-12-02
- **Branch:** `staging`
- **Status:** disclosure record; this is the citation required by
  `research/protocols/xcii16-compositional-spent.json`.

## Decision

The compositional `MOD p` recogniser (product region → fold region → correction
region) and its staged close were developed and **officially accepted on the
non-held-out `p521_alt` pair first**, through the production `emit` CLI:

- `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` — `OK`
- `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` — `OK`

Only then were the two held-out `p256k1_alt` tasks emitted, by the same production
builder, under the manifest that cites this record. No per-family tuning was
performed; the recogniser contains no prime-specific branch. The `p256k1` marker is
admitted for exactly these two task ids and no others.

## Scope of the claim

A pass is disclosed generalisation evidence for this mechanism, not blind
generalisation: the operation (mul/sqr) and the family were known, only the
mechanism's transfer to `p256k1` was held out. The arithmetic core of the emitted
close is a **port** of the upstream staged proof (step labels and `MOD_UNIQ`
sub-goals), as recorded in `xcii16-compositional-modp.md`; it is not a
from-scratch structural derivation.

## Evidence

- `research/receipts/xcii16-compositional-modp.md` — region decomposition, interface
  identities (`2^256 ≡ 2^32+977 (mod p_256k1)`, `2^521 ≡ 1 (mod p_521)`), verdicts.
- `research/receipts/xcii16-official-eval-modp.csv` — the four official verdicts.
- Independent re-run: four `OK` (`arm.bignum_mul/sqr_{p256k1,p521}_alt`), applied tail
  invokes no `CSAT_*`/`BRIDGE_FINISH_KEEP_TAC`; emitted answers byte-identical to the
  evaluated ones.
