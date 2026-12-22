# T11.121.7 concrete semantic-model coverage report

Generated deterministically by `concrete_model_coverage`. Bounded concrete oracle only; `proves_correct=false`.

## before

- `rows_total`: 48
- `evaluated`: 6
- `refused`: 42
- `supported_unscored`: 0
- `compile_supported`: 6
- `spec_supported`: 6
- `mutants_generated`: 309
- `killed`: 293
- `survived`: 16
- `blocked_evaluation`: 0
- `score_denominator`: 309
- `mutation_score`: 293/309
- `refusal_classes`:
  - `concrete-model-unsupported`: 15
  - `unsupported-arch-concrete-model`: 27

## after

- `rows_total`: 48
- `evaluated`: 13
- `refused`: 35
- `supported_unscored`: 0
- `compile_supported`: 16
- `spec_supported`: 13
- `mutants_generated`: 1681
- `killed`: 1602
- `survived`: 79
- `blocked_evaluation`: 0
- `score_denominator`: 1681
- `mutation_score`: 1602/1681
- `refusal_classes`:
  - `concrete-model-unsupported`: 5
  - `no-concrete-spec-oracle`: 2
  - `statement-output-width-not-found`: 1
  - `unsupported-arch-concrete-model`: 27

## Per-row score table

| task | arch | before | before score | after | after score | mutants | killed | survived | after refusal |
|---|---|---|---|---|---|---:|---:|---:|---|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | arm | evaluated | 46/47 | evaluated | 46/47 | 47 | 46 | 1 | None |
| `arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | arm | refused | None | refused | None | None | None | None | no-concrete-spec-oracle |
| `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | arm | refused | None | evaluated | 89/93 | 93 | 89 | 4 | None |
| `arm.bignum_eq.BIGNUM_EQ_CORRECT` | arm | refused | None | refused | None | None | None | None | concrete-model-unsupported |
| `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | arm | refused | None | evaluated | 38/39 | 39 | 38 | 1 | None |
| `arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | arm | refused | None | refused | None | None | None | None | no-concrete-spec-oracle |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | arm | evaluated | 46/50 | evaluated | 46/50 | 50 | 46 | 4 | None |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | arm | refused | None | evaluated | 334/350 | 350 | 334 | 16 | None |
| `arm.bignum_mux.BIGNUM_MUX_CORRECT` | arm | refused | None | refused | None | None | None | None | concrete-model-unsupported |
| `arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | arm | evaluated | 66/67 | evaluated | 66/67 | 67 | 66 | 1 | None |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | arm | evaluated | 45/47 | evaluated | 45/47 | 47 | 45 | 2 | None |
| `arm.bignum_odd.BIGNUM_ODD_CORRECT` | arm | refused | None | refused | None | None | None | None | concrete-model-unsupported |
| `arm.bignum_optadd.BIGNUM_OPTADD_CORRECT` | arm | refused | None | refused | None | None | None | None | concrete-model-unsupported |
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | arm | evaluated | 45/49 | evaluated | 45/49 | 49 | 45 | 4 | None |
| `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | arm | evaluated | 45/49 | evaluated | 45/49 | 49 | 45 | 4 | None |
| `arm.bignum_pow2.BIGNUM_POW2_CORRECT` | arm | refused | None | refused | None | None | None | None | concrete-model-unsupported |
| `arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | arm | refused | None | evaluated | 126/129 | 129 | 126 | 3 | None |
| `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | arm | refused | None | evaluated | 610/644 | 644 | 610 | 34 | None |
| `arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | arm | refused | None | evaluated | 43/44 | 44 | 43 | 1 | None |
| `arm.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | arm | refused | None | evaluated | 69/73 | 73 | 69 | 4 | None |
| `arm.word_ctz.WORD_CTZ_CORRECT` | arm | refused | None | refused | None | None | None | None | statement-output-width-not-found |
| `x86.bignum_cld.BIGNUM_CLD_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_ctd.BIGNUM_CTD_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_gt.BIGNUM_GT_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_iszero.BIGNUM_ISZERO_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_madd.BIGNUM_MADD_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_mod_sm2_4.BIGNUM_MOD_SM2_4_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_mux.BIGNUM_MUX_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_optneg.BIGNUM_OPTNEG_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_optsub.BIGNUM_OPTSUB_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
| `x86.word_clz.WORD_CLZ_CORRECT` | x86 | refused | None | refused | None | None | None | None | unsupported-arch-concrete-model |
