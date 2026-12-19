# Template provenance by accepted row (T11.119.6)

Deterministic output of `tools/template_provenance.py --write`; do not hand-edit.

Self-containment and template-origin exposure are separate questions. No row is
claimed independently constructed (`independently_constructed_claim=false`).

## Counts

- accepted rows: **279**
- rows with a scanned-template match: **108**
- rows without a scanned-template match: **171**
- rows by template-origin exposure summary: `consulted-proof-derived`=83, `mixed`=5, `post-lock-no-human-proof-recorded`=1, `pre-lock-local-source`=1, `pre-lock-unknown`=18, `unknown-needs-review`=171
- rows by template-origin exposure class: `consulted-proof-derived`=87, `post-lock-no-human-proof-recorded`=3, `pre-lock-local-source`=2, `pre-lock-unknown`=21
- rows by row construction exposure class: `development-exposed`=89, `unknown`=190
- rows by self-containment status: `self_contained`=246, `unbound`=33

## Per-row table

| task | template origin exposure | classes | row construction exposure | self-contained | templates |
|---|---|---|---|---|---|
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_cld.BIGNUM_CLD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_clz.BIGNUM_CLZ_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_copy.BIGNUM_COPY_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_ctd.BIGNUM_CTD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_ctz.BIGNUM_CTZ_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_digit.BIGNUM_DIGIT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_eq.BIGNUM_EQ_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_even.BIGNUM_EVEN_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_ge.BIGNUM_GE_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_gt.BIGNUM_GT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_le.BIGNUM_LE_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.bignum_lt.BIGNUM_LT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_madd.BIGNUM_MADD_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::MADD_ACC_CLOSE_HELPERS`, `emit.rs::MADD_PROLOGUE_BRANCH_HELPERS`, `emit.rs::MADD_ZERO_TRIP_CLOSE_TEMPLATE`, `emit.rs::MADD_ZERO_TRIP_HELPERS` |
| `arm.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_mod_n256k1_4.BIGNUM_MOD_N256K1_4_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_modadd.BIGNUM_MODADD_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `src/tools/mod_loop_templates.rs::ARM_MODADD` |
| `arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `src/tools/mod_loop_templates.rs::ARM_MODDOUBLE` |
| `arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `src/tools/mod_loop_templates.rs::ARM_MODOPTNEG` |
| `arm.bignum_modsub.BIGNUM_MODSUB_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `src/tools/mod_loop_templates.rs::ARM_MODSUB` |
| `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_AMONTMUL_P256_ALT_CLOSE` |
| `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_P256_MUL_CLOSE` |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MONT_AMONTMUL_P384_ALT_CLOSE` |
| `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MONT_P384_MUL_CLOSE` |
| `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MONT_P521_MUL_CLOSE` |
| `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_P256_SQR_CLOSE` |
| `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MONT_P384_SQR_CLOSE` |
| `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MONT_P521_SQR_CLOSE` |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::KARATSUBA_MUL_6_12_CLOSE`, `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::KARATSUBA_MUL_6_12_CLOSE` |
| `arm.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MODMUL_P256K1_MUL_CLOSE` |
| `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MODMUL_P521_MUL_CLOSE` |
| `arm.bignum_mux.BIGNUM_MUX_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_mux_4.BIGNUM_MUX_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_neg_p384.BIGNUM_NEG_P384_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_nonzero.BIGNUM_NONZERO_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_odd.BIGNUM_ODD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_of_word.BIGNUM_OF_WORD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_optadd.BIGNUM_OPTADD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_optneg.BIGNUM_OPTNEG_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_optsub.BIGNUM_OPTSUB_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_pow2.BIGNUM_POW2_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MODMUL_P256K1_SQR_CLOSE` |
| `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MODMUL_P521_SQR_CLOSE` |
| `arm.bignum_sub.BIGNUM_SUB_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_sub_p521.BIGNUM_SUB_P521_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::TEKMERION_ARM_SIMULATION`, `emit.rs::TEKMERION_ARM_TACTIC` |
| `arm.word_bytereverse.WORD_BYTEREVERSE_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::WORD_BYTE_REVERSE_ARM_CLOSE` |
| `arm.word_clz.WORD_CLZ_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.word_ctz.WORD_CTZ_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.word_max.WORD_MAX_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.word_min.WORD_MIN_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `arm.word_negmodinv.WORD_NEGMODINV_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `arm.word_popcount.WORD_POPCOUNT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `x86.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `x86.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `x86.bignum_bitsize.BIGNUM_BITSIZE_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_cld.BIGNUM_CLD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_clz.BIGNUM_CLZ_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `development-exposed` | `self_contained` | `src/tools/arith_derive/cmadd.rs`, `src/tools/arith_derive/cmadd_primitives.rs`, `src/tools/arith_derive/structured_answer.rs`, `tools/cmadd_library_check.ml`, `tools/cmadd_m1_library_check.ml`, `tools/cmadd_tactic_template.ml` |
| `x86.bignum_copy.BIGNUM_COPY_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_ctd.BIGNUM_CTD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_ctz.BIGNUM_CTZ_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` | `post-lock-no-human-proof-recorded` | `post-lock-no-human-proof-recorded` | `development-exposed` | `self_contained` | `emit.rs::dynamic::MONT_UNGUARDED_CLOSE`, `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_CONDITIONAL_TACTIC` |
| `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | `mixed` | `consulted-proof-derived`, `post-lock-no-human-proof-recorded` | `development-exposed` | `self_contained` | `emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS`, `emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION`, `emit.rs::dynamic::MONT_UNGUARDED_CLOSE`, `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC` |
| `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` | `mixed` | `consulted-proof-derived`, `post-lock-no-human-proof-recorded` | `development-exposed` | `self_contained` | `emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS`, `emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION`, `emit.rs::dynamic::MONT_UNGUARDED_CLOSE`, `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC` |
| `x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE`, `emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS`, `emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION` |
| `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE`, `emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS`, `emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION` |
| `x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_digit.BIGNUM_DIGIT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_eq.BIGNUM_EQ_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_even.BIGNUM_EVEN_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_ge.BIGNUM_GE_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_gt.BIGNUM_GT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_iszero.BIGNUM_ISZERO_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_le.BIGNUM_LE_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `x86.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `x86.bignum_lt.BIGNUM_LT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_madd.BIGNUM_MADD_CORRECT` | `mixed` | `pre-lock-local-source`, `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::EXIT_BITVAL_CONG_LEMMA`, `emit.rs::EXIT_SHIFT_CARRY_LEMMA`, `emit.rs::EXIT_SHIFT_NO_TOP_LEMMA`, `emit.rs::EXIT_STORE_CARRY_LEMMA`, `emit.rs::EXIT_SUM_BOUND_LEMMA`, `emit.rs::EXIT_TOP_BOUND_LEMMA`, `emit.rs::MADD_PROLOGUE_BRANCH_HELPERS`, `emit.rs::MADD_X86_INIT_HELPERS`, `emit.rs::MADD_ZERO_TRIP_HELPERS`, `emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE`, `emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE`, `emit.rs::X86_PADOWN_BRANCH_HELPERS`, `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC`, `src/tools/arith_derive/pass_close_primitives.rs` |
| `x86.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mod_n256k1_4.BIGNUM_MOD_N256K1_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mod_sm2_4.BIGNUM_MOD_SM2_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_modadd.BIGNUM_MODADD_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `src/tools/mod_loop_templates.rs::X86_MODADD` |
| `x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `src/tools/mod_loop_templates.rs::X86_MODDOUBLE` |
| `x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `src/tools/mod_loop_templates.rs::X86_MODOPTNEG` |
| `x86.bignum_modsub.BIGNUM_MODSUB_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `src/tools/mod_loop_templates.rs::X86_MODSUB` |
| `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_X86_MULX_P256_MONTMUL_CLOSE` |
| `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_X86_AMONTMUL_P256_ALT_CLOSE` |
| `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_X86_P256_MUL_CLOSE` |
| `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MONT_X86_MULX_P384_MONTMUL_CLOSE` |
| `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MONT_X86_AMONTMUL_P384_ALT_CLOSE` |
| `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MONT_X86_P384_MUL_CLOSE` |
| `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_X86_MULX_P521_MONTMUL_CLOSE` |
| `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_X86_P521_MUL_CLOSE` |
| `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_X86_MULX_P256_MONTSQR_CLOSE` |
| `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | `mixed` | `consulted-proof-derived`, `pre-lock-unknown` | `development-exposed` | `self_contained` | `emit.rs::MONT_X86_P256_SQR_CLOSE`, `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `emit.rs::MONT_X86_MULX_P384_MONTSQR_CLOSE` |
| `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | `mixed` | `consulted-proof-derived`, `pre-lock-unknown` | `development-exposed` | `unbound` | `emit.rs::MONT_X86_P384_SQR_CLOSE`, `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_X86_MULX_P521_MONTSQR_CLOSE` |
| `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `emit.rs::MONT_X86_P521_SQR_CLOSE` |
| `x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mul_8_16.BIGNUM_MUL_8_16_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | `pre-lock-local-source` | `pre-lock-local-source` | `unknown` | `self_contained` | `emit.rs::MULADD_FOLD_N_HELPER` |
| `x86.bignum_mux.BIGNUM_MUX_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mux_4.BIGNUM_MUX_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_neg_p384.BIGNUM_NEG_P384_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_nonzero.BIGNUM_NONZERO_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_odd.BIGNUM_ODD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_of_word.BIGNUM_OF_WORD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_optadd.BIGNUM_OPTADD_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_optneg.BIGNUM_OPTNEG_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_optneg_p25519.BIGNUM_OPTNEG_P25519_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_optsub.BIGNUM_OPTSUB_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_pow2.BIGNUM_POW2_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sqr_8_16.BIGNUM_SQR_8_16_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_sub_p521.BIGNUM_SUB_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::NEG_CF_REWRITE` |
| `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.word_bytereverse.WORD_BYTEREVERSE_CORRECT` | `pre-lock-unknown` | `pre-lock-unknown` | `unknown` | `self_contained` | `emit.rs::WORD_BYTE_REVERSE_X86_CLOSE` |
| `x86.word_clz.WORD_CLZ_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.word_ctz.WORD_CTZ_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.word_max.WORD_MAX_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.word_min.WORD_MIN_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |
| `x86.word_negmodinv.WORD_NEGMODINV_CORRECT` | `unknown-needs-review` | — | `unknown` | `unbound` | — |
| `x86.word_popcount.WORD_POPCOUNT_CORRECT` | `unknown-needs-review` | — | `unknown` | `self_contained` | — |

