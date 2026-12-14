# Protected, development-excluded evaluation reserve (T11.101.3)

The reserve is publicly enumerated, so it is a protected, development-excluded
evaluation reserve — not a claim of absolute blindness.

Machine-readable companion: `research/axis-a/sealed-reserve.json`.

- Schema: `tekmerion.sealed-reserve.v1`
- Seed: `T11.101 reserve v1`
- `seed_sha256`: `6802ea90bf98d40fb5f7d1da42d06128de8b26c37483e6311942d3d6edef3bb2`
- Size: **40**
- Task-list `sha256`: `d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8`
- Untouched pool size: **131**

## Filter (exact)

coverage row with status=unsupported; id not in the 82 disclosed (disclosed-development-allowlist.json spent + xcii591/emission-census.csv); id not in population 1, 2 or 3; id not in the existing construction-exposure ledger; id does not end with _CORE_CORRECT; id carries no default held-out marker (25519, secp256k1, p256k1, sm2); id is canonical under guard::parse_task_id; id is not named in research/receipts, research/experiments, tests or src.

The `status=unsupported` clause keeps already-accepted rows out of the reserve:
a development tool must keep emitting those, and the task is to freeze rows
that are still blind. The marker clause keeps rows that the develop guard
already refuses out of the reserve, so a reserve refusal is genuinely new.
The receipt/test clause keeps the guard change from breaking an existing
legitimate test.

## Selection algorithm

seed_sha256 = sha256(seed); rank each untouched id by sha256(seed_sha256 + '\x00' + id); sort ascending by (rank, id); take the first 40; store the 40 ids sorted; sha256 = sha256(join(sorted(ids), '\n') + '\n').

## The 40 reserved ids

| # | task | arch | op | family |
| ---: | --- | --- | --- | --- |
| 1 | `arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT` | arm | deamont | p256 |
| 2 | `arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT` | arm | emontredc |  |
| 3 | `arm.bignum_modinv.BIGNUM_MODINV_CORRECT` | arm | modinv |  |
| 4 | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | arm | tomont | p384 |
| 5 | `arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT` | arm | tomont | p521 |
| 6 | `arm.mldsa_intt.MLDSA_INTT_CORRECT` | arm | mldsa | intt |
| 7 | `arm.mlkem_basemul_k3.MLKEM_BASEMUL_K3_CORRECT` | arm | mlkem | basemul_k3 |
| 8 | `arm.mlkem_intt.MLKEM_INTT_CORRECT` | arm | mlkem | intt |
| 9 | `arm.mlkem_tobytes.MLKEM_TOBYTES_CORRECT` | arm | mlkem | tobytes |
| 10 | `arm.p256_montjadd_alt.P256_MONTJADD_ALT_CORRECT` | arm | p256 | montjadd_alt |
| 11 | `arm.p256_montjmixadd_alt.P256_MONTJMIXADD_ALT_CORRECT` | arm | p256 | montjmixadd_alt |
| 12 | `arm.p256_montjscalarmul.P256_MONTJSCALARMUL_CORRECT` | arm | p256 | montjscalarmul |
| 13 | `arm.p256_montjscalarmul_alt.P256_MONTJSCALARMUL_ALT_CORRECT` | arm | p256 | montjscalarmul_alt |
| 14 | `arm.p256_scalarmul.P256_SCALARMUL_CORRECT` | arm | p256 | scalarmul |
| 15 | `arm.p384_montjadd_alt.P384_MONTJADD_ALT_CORRECT` | arm | p384 | montjadd_alt |
| 16 | `arm.p384_montjscalarmul.P384_MONTJSCALARMUL_CORRECT` | arm | p384 | montjscalarmul |
| 17 | `arm.p521_jscalarmul.P521_JSCALARMUL_CORRECT` | arm | p521 | jscalarmul |
| 18 | `x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT` | x86 | amontmul |  |
| 19 | `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | x86 | cmul | p256 |
| 20 | `x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` | x86 | cmul | p384 |
| 21 | `x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT` | x86 | cmul | p521 |
| 22 | `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` | x86 | deamont | p256_alt |
| 23 | `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | x86 | deamont | p384 |
| 24 | `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` | x86 | deamont | p384_alt |
| 25 | `x86.bignum_emontredc_8n.BIGNUM_EMONTREDC_8N_CORRECT` | x86 | emontredc | 8n |
| 26 | `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | x86 | tomont | p384 |
| 27 | `x86.mldsa_pointwise_acc_l7.MLDSA_POINTWISE_ACC_L7_CORRECT` | x86 | mldsa | pointwise_acc_l7 |
| 28 | `x86.mldsa_reduce.MLDSA_REDUCE_CORRECT` | x86 | mldsa | reduce |
| 29 | `x86.mlkem_intt.MLKEM_INTT_CORRECT` | x86 | mlkem | intt |
| 30 | `x86.mlkem_ntt.MLKEM_NTT_CORRECT` | x86 | mlkem | ntt |
| 31 | `x86.mlkem_tobytes.MLKEM_TOBYTES_CORRECT` | x86 | mlkem | tobytes |
| 32 | `x86.mlkem_unpack.MLKEM_UNPACK_CORRECT` | x86 | mlkem | unpack |
| 33 | `x86.p256_montjadd.P256_MONTJADD_CORRECT` | x86 | p256 | montjadd |
| 34 | `x86.p256_montjmixadd.P256_MONTJMIXADD_CORRECT` | x86 | p256 | montjmixadd |
| 35 | `x86.p256_scalarmul_alt.P256_SCALARMUL_ALT_CORRECT` | x86 | p256 | scalarmul_alt |
| 36 | `x86.p256_scalarmulbase.P256_SCALARMULBASE_CORRECT` | x86 | p256 | scalarmulbase |
| 37 | `x86.p256_scalarmulbase_alt.P256_SCALARMULBASE_ALT_CORRECT` | x86 | p256 | scalarmulbase_alt |
| 38 | `x86.p384_montjadd_alt.P384_MONTJADD_ALT_CORRECT` | x86 | p384 | montjadd_alt |
| 39 | `x86.p521_jadd.P521_JADD_CORRECT` | x86 | p521 | jadd |
| 40 | `x86.p521_jscalarmul_alt.P521_JSCALARMUL_ALT_CORRECT` | x86 | p521 | jscalarmul_alt |
