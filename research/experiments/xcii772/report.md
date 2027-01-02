# Sampled mutation report — T11.119.8 (XCII.772)

- Seed: `T11.119.8:xcii772:seed-v1`
- Population: 260 self-contained accepted rows (excluded pending-repair/unbound: 33)
- Sample size: 48 across 37 strata
- Instruction mutants: killed 481, survived 19, blocked evaluations 0, denominator 500, score 481/500
- Statement mutants: refused 96, accepted defects 0, blocked evaluations 0, denominator 96, refusal score 96/96
- Instruction rows evaluated: 7; rows refused/blocked: 41

## Sample composition (strata)

| stratum | population | sample | inclusion |
|---|---:|---:|---:|
| `arm|addsub|mixed|generated` | 10 | 1 | 1/10 |
| `arm|addsub|ported|generated` | 1 | 1 | 1/1 |
| `arm|addsub|ported|transplanted` | 7 | 1 | 1/7 |
| `arm|addsub|structural|generated` | 24 | 4 | 4/24 |
| `arm|compare|structural|generated` | 6 | 1 | 1/6 |
| `arm|endian|mixed|generated` | 2 | 1 | 1/2 |
| `arm|endian|ported|generated` | 4 | 1 | 1/4 |
| `arm|modhalf|mixed|generated` | 6 | 1 | 1/6 |
| `arm|modhalf|structural|generated` | 6 | 1 | 1/6 |
| `arm|mulmont|ported|generated` | 3 | 1 | 1/3 |
| `arm|mulmont|ported|transplanted` | 5 | 1 | 1/5 |
| `arm|mulmont|structural|generated` | 11 | 2 | 2/11 |
| `arm|mulmont|structural|transplanted` | 1 | 1 | 1/1 |
| `arm|mux|mixed|generated` | 2 | 1 | 1/2 |
| `arm|mux|structural|generated` | 1 | 1 | 1/1 |
| `arm|other|structural|generated` | 4 | 1 | 1/4 |
| `arm|word|mixed|generated` | 6 | 1 | 1/6 |
| `arm|word|ported|generated` | 9 | 1 | 1/9 |
| `arm|word|structural|generated` | 6 | 1 | 1/6 |
| `x86|addsub|mixed|generated` | 14 | 2 | 2/14 |
| `x86|addsub|ported|generated` | 2 | 1 | 1/2 |
| `x86|addsub|ported|transplanted` | 7 | 1 | 1/7 |
| `x86|addsub|structural|generated` | 27 | 4 | 4/27 |
| `x86|compare|structural|generated` | 10 | 1 | 1/10 |
| `x86|endian|ported|generated` | 6 | 1 | 1/6 |
| `x86|modhalf|mixed|generated` | 2 | 1 | 1/2 |
| `x86|modhalf|structural|generated` | 11 | 2 | 2/11 |
| `x86|mulmont|mixed|generated` | 2 | 1 | 1/2 |
| `x86|mulmont|ported|generated` | 1 | 1 | 1/1 |
| `x86|mulmont|ported|transplanted` | 9 | 1 | 1/9 |
| `x86|mulmont|structural|generated` | 21 | 3 | 3/21 |
| `x86|mux|mixed|generated` | 2 | 1 | 1/2 |
| `x86|mux|structural|generated` | 1 | 1 | 1/1 |
| `x86|other|structural|generated` | 8 | 1 | 1/8 |
| `x86|word|mixed|generated` | 7 | 1 | 1/7 |
| `x86|word|ported|generated` | 10 | 1 | 1/10 |
| `x86|word|structural|generated` | 6 | 1 | 1/6 |

## Per-row results

| task | arch | instruction | killed/survived/blocked | instruction score | statement refused/total | statement refusal | blocker/refusal |
|---|---|---|---:|---:|---:|---:|---|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | arm | evaluated | 46/1/0 | 46/47 | 2/2 | 2/2 |  |
| `arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 1: mnemonic 'ldrb' not mode... |
| `arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 16: mnemonic 'extr' not mod... |
| `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 3: mnemonic 'lsl' not modelled |
| `arm.bignum_eq.BIGNUM_EQ_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 3: mnemonic 'bcs' not modelled |
| `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 12: mnemonic 'extr' not mod... |
| `arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 1: mnemonic 'ldrb' not mode... |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | arm | evaluated | 46/4/0 | 46/50 | 2/2 | 2/2 |  |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 3: mnemonic 'umull' not mod... |
| `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | arm | evaluated | 188/3/0 | 188/191 | 2/2 | 2/2 |  |
| `arm.bignum_mux.BIGNUM_MUX_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 1: mnemonic 'cbz' not modelled |
| `arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | arm | evaluated | 66/1/0 | 66/67 | 2/2 | 2/2 |  |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | arm | evaluated | 45/2/0 | 45/47 | 2/2 | 2/2 |  |
| `arm.bignum_odd.BIGNUM_ODD_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 1: mnemonic 'cbz' not modelled |
| `arm.bignum_optadd.BIGNUM_OPTADD_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 1: mnemonic 'cbz' not modelled |
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | arm | evaluated | 45/4/0 | 45/49 | 2/2 | 2/2 |  |
| `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | arm | evaluated | 45/4/0 | 45/49 | 2/2 | 2/2 |  |
| `arm.bignum_pow2.BIGNUM_POW2_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 1: mnemonic 'cbz' not modelled |
| `arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 30: mnemonic 'cset' not mod... |
| `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: malformed-memory: bad memory operand '[sp, #-16]!' |
| `arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 9: mnemonic 'csetm' not mod... |
| `arm.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 13: mnemonic 'csetm' not mo... |
| `arm.word_ctz.WORD_CTZ_CORRECT` | arm | refused | 0/0/0 | blocked | 2/2 | 2/2 | concrete-model-unsupported: unsupported-instruction: line 1: mnemonic 'mvn' not modelled |
| `x86.bignum_cld.BIGNUM_CLD_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_ctd.BIGNUM_CTD_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_iszero.BIGNUM_ISZERO_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_madd.BIGNUM_MADD_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_mod_sm2_4.BIGNUM_MOD_SM2_4_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_mux.BIGNUM_MUX_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_optneg.BIGNUM_OPTNEG_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_optsub.BIGNUM_OPTSUB_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |
| `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | x86 | refused | 0/0/0 | blocked | 2/2 | 2/2 | unsupported-arch-concrete-model: concrete_counterexample models arm only; x86 row is refus... |

## Refusal/blocker classes

Instruction:
- `concrete-model-unsupported`: 16
- `unsupported-arch-concrete-model`: 25

Statement:
- none

## Survivor / defect ledger

| task | mutant | operator | definition | reason |
|---|---|---|---|---|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | M047 | swap | swap dependent instructions 17,18: stp x3, x4, [x0] ; stp x5, x6, [x0, #16] | survivor: bounded concrete search found no counterexample after 2472 cases (alias modes=disjoint,exact_z_x,exact_z_y, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): the swapped stp/str stores write distinct output offsets and both execute with no intervening read, so their order is unobservable under the specification |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | M046 | swap | swap dependent instructions 9,10: adcs x5, x11, xzr ; adcs x6, x12, xzr | survivor: bounded concrete search found no counterexample after 254 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural, not machine-proved): the csel selects the computed chain only when the final carry is 1, which requires the high source limbs to be all-ones; under that condition both adcs orders produce identical limbs, and when the carry is 0 the csel keeps the original input |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | M047 | swap | swap dependent instructions 10,11: adcs x6, x12, xzr ; adcs x7, x13, xzr | survivor: bounded concrete search found no counterexample after 254 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural, not machine-proved): the csel selects the computed chain only when the final carry is 1, which requires the high source limbs to be all-ones; under that condition both adcs orders produce identical limbs, and when the carry is 0 the csel keeps the original input |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | M049 | swap | swap dependent instructions 18,19: stp x2, x3, [x0] ; stp x4, x5, [x0, #16] | survivor: bounded concrete search found no counterexample after 254 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): the swapped stp/str stores write distinct output offsets and both execute with no intervening read, so their order is unobservable under the specification |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | M050 | swap | swap dependent instructions 19,20: stp x4, x5, [x0, #16] ; stp x6, x7, [x0, #32] | survivor: bounded concrete search found no counterexample after 254 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): the swapped stp/str stores write distinct output offsets and both execute with no intervening read, so their order is unobservable under the specification |
| `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | M189 | swap | swap dependent instructions 67,68: stp x12, x13, [x0] ; stp x14, x15, [x0, #16] | survivor: bounded concrete search found no counterexample after 180 cases (alias modes=disjoint,exact_z_x,exact_z_y, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): the swapped stp/str stores write distinct output offsets and both execute with no intervening read, so their order is unobservable under the specification |
| `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | M190 | swap | swap dependent instructions 68,69: stp x14, x15, [x0, #16] ; stp x16, x3, [x0, #32] | survivor: bounded concrete search found no counterexample after 180 cases (alias modes=disjoint,exact_z_x,exact_z_y, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): the swapped stp/str stores write distinct output offsets and both execute with no intervening read, so their order is unobservable under the specification |
| `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | M191 | swap | swap dependent instructions 69,70: stp x16, x3, [x0, #32] ; stp x4, x5, [x0, #48] | survivor: bounded concrete search found no counterexample after 180 cases (alias modes=disjoint,exact_z_x,exact_z_y, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): the swapped stp/str stores write distinct output offsets and both execute with no intervening read, so their order is unobservable under the specification |
| `arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | M026 | flip | flip instruction 0: cmp x0, #0 -> cmn x0, #0 | survivor: bounded concrete search found no counterexample after 147 cases (alias modes=disjoint,exact_z_x,exact_z_y, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): cmp and cmn against zero set the same Z and N flags; the downstream csel consumes only the eq/ne condition, so the C/V differences are unobservable |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | M032 | flip | flip instruction 12: cmp x6, xzr -> cmn x6, xzr | survivor: bounded concrete search found no counterexample after 174 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): cmp and cmn against zero set the same Z and N flags; the downstream csel consumes only the eq/ne condition, so the C/V differences are unobservable |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | M047 | swap | swap dependent instructions 17,18: stp x2, x3, [x0] ; stp x4, x5, [x0, #16] | survivor: bounded concrete search found no counterexample after 174 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): the swapped stp/str stores write distinct output offsets and both execute with no intervening read, so their order is unobservable under the specification |
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | M027 | flip | flip instruction 5: cmp x9, #0 -> cmn x9, #0 | survivor: bounded concrete search found no counterexample after 418 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): cmp and cmn against zero set the same Z and N flags; the downstream csel consumes only the eq/ne condition, so the C/V differences are unobservable |
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | M033 | flip | flip instruction 11: sbcs x8, x8, x4 -> subs x8, x8, x4 | survivor: bounded concrete search found no counterexample after 418 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural, not machine-proved): the preceding subs subtracts from the all-ones constant register, so it never borrows; sbcs with guaranteed zero borrow-in equals subs on all inputs |
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | M036 | flip | flip instruction 14: cmp x1, #0 -> cmn x1, #0 | survivor: bounded concrete search found no counterexample after 418 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): cmp and cmn against zero set the same Z and N flags; the downstream csel consumes only the eq/ne condition, so the C/V differences are unobservable |
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | M049 | swap | swap dependent instructions 19,20: stp x7, x8, [x0] ; stp x9, x10, [x0, #16] | survivor: bounded concrete search found no counterexample after 418 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): the swapped stp/str stores write distinct output offsets and both execute with no intervening read, so their order is unobservable under the specification |
| `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | M027 | flip | flip instruction 5: cmp x9, #0 -> cmn x9, #0 | survivor: bounded concrete search found no counterexample after 418 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): cmp and cmn against zero set the same Z and N flags; the downstream csel consumes only the eq/ne condition, so the C/V differences are unobservable |
| `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | M033 | flip | flip instruction 11: sbcs x8, x8, x4 -> subs x8, x8, x4 | survivor: bounded concrete search found no counterexample after 418 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural, not machine-proved): the preceding subs subtracts from the all-ones constant register, so it never borrows; sbcs with guaranteed zero borrow-in equals subs on all inputs |
| `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | M036 | flip | flip instruction 14: cmp x1, #0 -> cmn x1, #0 | survivor: bounded concrete search found no counterexample after 418 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): cmp and cmn against zero set the same Z and N flags; the downstream csel consumes only the eq/ne condition, so the C/V differences are unobservable |
| `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | M049 | swap | swap dependent instructions 19,20: stp x7, x8, [x0] ; stp x9, x10, [x0, #16] | survivor: bounded concrete search found no counterexample after 418 cases (alias modes=disjoint,exact_z_x, seed=77211908, random_cases=32); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry; equivalent (structural): the swapped stp/str stores write distinct output offsets and both execute with no intervening read, so their order is unobservable under the specification |
- No accepted statement-mutant defects.

## Limits

- Concrete counterexample search is a bounded development oracle, not a proof; proves_correct is always false.
- x86 rows are refused for instruction mutation because tools/concrete_counterexample.py models ARM only.
- Non-arm-supported or parser/model-unsupported ARM rows are refused with the exact reason and excluded from the instruction score denominator.
- Statement mutants are refused by committed statement SHA-256 binding and tools/sealed_capture_binding.sh; they are not parsed by HOL in this run.
- No kernel, sealed capture, or emission run was performed for this sample; no coverage, reserve, admission or soundness claim is made.
- Survivors are kept as explicit defect-ledger entries; the bounded oracle does not prove equivalence.
