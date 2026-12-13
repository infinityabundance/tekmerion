# Disclosure overlap with the sealed census (T11.101.2)

Sources:

- The sealed census: `research/sealed/population2/harness-manifest.json`
  (the 35 targets also enumerated in
  `research/receipts/xcii546-postcondition-shapes.md` §3).
- The 82 disclosed rows: `research/axis-a/disclosed-development-allowlist.json`
  (`spent`, 69 ids) plus the 13 grammar-blocked ids in
  `research/experiments/xcii591/emission-census.csv`.
- The existing exposure ledger: `research/axis-a/construction-exposure.json`
  (its first nine entries, unchanged by this task).

Membership is derived from the ids, not assumed.

**Result: 0 of the 35 census targets are in the 82.**
0 is/are therefore marked spent by the disclosure. No census target
has left the blind pool through this disclosure.

| # | census target | in the 82? | spent? | existing exposure ledger | default held-out marker |
| ---: | --- | --- | --- | --- | --- |
| 1 | `arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT` | no | no | not listed | none |
| 2 | `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | no | no | development-exposed | none |
| 3 | `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | no | no | development-exposed | p256k1 |
| 4 | `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | no | no | development-exposed | none |
| 5 | `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | no | no | development-exposed | sm2 |
| 6 | `arm.bignum_inv_p25519.BIGNUM_INV_P25519_CORRECT` | no | no | not listed | 25519 |
| 7 | `arm.bignum_inv_p384.BIGNUM_INV_P384_CORRECT` | no | no | not listed | none |
| 8 | `arm.bignum_inv_sm2.BIGNUM_INV_SM2_CORRECT` | no | no | not listed | sm2 |
| 9 | `arm.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT` | no | no | not listed | none |
| 10 | `arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT` | no | no | not listed | 25519 |
| 11 | `arm.edwards25519_decode.EDWARDS25519_DECODE_CORRECT` | no | no | not listed | 25519 |
| 12 | `arm.edwards25519_encode.EDWARDS25519_ENCODE_CORRECT` | no | no | not listed | 25519 |
| 13 | `arm.edwards25519_epadd_alt.EDWARDS25519_EPADD_ALT_CORRECT` | no | no | not listed | 25519 |
| 14 | `arm.edwards25519_epdouble_alt.EDWARDS25519_EPDOUBLE_ALT_CORRECT` | no | no | not listed | 25519 |
| 15 | `arm.edwards25519_pdouble_alt.EDWARDS25519_PDOUBLE_ALT_CORRECT` | no | no | not listed | 25519 |
| 16 | `arm.edwards25519_pepadd_alt.EDWARDS25519_PEPADD_ALT_CORRECT` | no | no | not listed | 25519 |
| 17 | `arm.edwards25519_scalarmulbase_alt.EDWARDS25519_SCALARMULBASE_ALT_CORRECT` | no | no | not listed | 25519 |
| 18 | `arm.edwards25519_scalarmuldouble_alt.EDWARDS25519_SCALARMULDOUBLE_ALT_CORRECT` | no | no | not listed | 25519 |
| 19 | `x86.bignum_demont.BIGNUM_DEMONT_CORRECT` | no | no | unknown | none |
| 20 | `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | no | no | unknown | none |
| 21 | `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | no | no | unknown | none |
| 22 | `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | no | no | unknown | none |
| 23 | `x86.bignum_inv_p256.BIGNUM_INV_P256_CORRECT` | no | no | not listed | none |
| 24 | `x86.bignum_inv_p521.BIGNUM_INV_P521_CORRECT` | no | no | not listed | none |
| 25 | `x86.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT` | no | no | not listed | none |
| 26 | `x86.bignum_montinv_sm2.BIGNUM_MONTINV_SM2_CORRECT` | no | no | not listed | sm2 |
| 27 | `x86.bignum_negmodinv.BIGNUM_NEGMODINV_CORRECT` | no | no | not listed | none |
| 28 | `x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT` | no | no | not listed | 25519 |
| 29 | `x86.edwards25519_decode_alt.EDWARDS25519_DECODE_ALT_CORRECT` | no | no | not listed | 25519 |
| 30 | `x86.edwards25519_epadd.EDWARDS25519_EPADD_CORRECT` | no | no | not listed | 25519 |
| 31 | `x86.edwards25519_epdouble.EDWARDS25519_EPDOUBLE_CORRECT` | no | no | not listed | 25519 |
| 32 | `x86.edwards25519_pdouble.EDWARDS25519_PDOUBLE_CORRECT` | no | no | not listed | 25519 |
| 33 | `x86.edwards25519_pepadd.EDWARDS25519_PEPADD_CORRECT` | no | no | not listed | 25519 |
| 34 | `x86.edwards25519_scalarmulbase.EDWARDS25519_SCALARMULBASE_CORRECT` | no | no | not listed | 25519 |
| 35 | `x86.edwards25519_scalarmuldouble.EDWARDS25519_SCALARMULDOUBLE_CORRECT` | no | no | not listed | 25519 |

## Derived counts

- Census targets in the 82: **0/35**
- Census targets already in the existing exposure ledger: 8/35 (4 development-exposed, 4 unknown)
- Census targets carrying a default held-out marker: 22/35 (`25519` 18, `sm2` 3)

## Note on the brief's parenthetical

The brief states “nine were refused by the same held-out guard (eight
`25519`, one `sm2`)”. Direct id derivation does **not** reproduce nine:
**0** of the 35 is in the 82, and 22 carry a default marker
(`25519` 18, `sm2` 3). The eight demont census targets are
already in the existing exposure ledger (four development-exposed, four
unknown), independent of the disclosure; the ninth ledger target,
`arm.bignum_demont_p384`, belongs to population 3, not to the 35-target
census. The table above is the id-derived truth.
