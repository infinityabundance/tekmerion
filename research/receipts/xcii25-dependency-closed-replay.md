# XCII.25 — replay of the 121 accepted answers in a GENUINE upstream session

- **Date:** 2026-12-02
- **Repo:** `staging` at `785cc18` (no branch, commit or push).
- **Question:** is each accepted answer closed down to `{ETA_AX, SELECT_AX, INFINITY_AX}` when the s2n-bignum library is loaded from its **genuine** proofs, rather than the benchmark's `CHEAT_TAC` setup prefix?
- **Answer:** **foundational closure 121/121**. Every replayed theorem has axiom mask exactly `[1,2,3]` = `[ETA_AX; SELECT_AX; INFINITY_AX]`. No task was skipped and no task failed.

---

## 1. Method

The XCII.21 audit measured the mask **inside the benchmark session**, whose setup prefix proves 2,442–6,564 shared lemmas with `CHEAT_TAC`; that session is a fact about the benchmark harness, not about the answers. This receipt measures the same answers in the **genuine session** the project already uses for its drop-in and matched runs (`ix60`, `ix89/matched`, `triple-ref`).

1. **Kernel.** `.bench/hol-light-stamp3` (HOL Light `d30e823`, set-based per-theorem axiom stamp; patch sha256 `7cbac31ad7630a38…`). `new_axiom` is the only id-allocating rule; `stamp_of` returns the exact set of axiom ids the theorem's own derivation touched.
2. **Library.** `.bench/s2n-bignum` at the benchmark pin `5e0fc782` (the only modified file in that worktree is `tools/build-proof.sh`, a pre-existing tracer patch; no `.ml` proof source is modified). Per architecture the prelude is the inlined `base.ml` + `consttime.ml` + `subroutine_signatures.ml` (`52831` lines ARM, `56023` lines x86). These files contain **0** occurrences of `CHEAT_TAC` (`grep -c`: {"arm/proofs/base.ml": 0, "arm/proofs/consttime.ml": 0, "arm/proofs/subroutine_signatures.ml": 0, "x86/proofs/base.ml": 0, "x86/proofs/consttime.ml": 0, "x86/proofs/subroutine_signatures.ml": 0}), and the inlined preludes contain **0** each.
3. **Per task.** The accepted answer is taken byte-for-byte from the XCII.21 artefact (sha256 checked per task against the XCII.21 ledger; all 121 match), and inserted in place of the `_CORRECT` proof in the task's **defining** upstream proof file. Everything before the target (ELF decoding, `_EXEC`, helper lemmas, and the genuine proof of any earlier theorem in the same file) runs unmodified. The tail (the `_SUBROUTINE_CORRECT` re-derivation and `check_axioms`) is not needed for the target's mask and is not run.
4. **Execution.** One OCaml module per task, linked into 18 single-architecture chunks (10 tasks at most) against the shared prelude module; module initialisers run the proofs in link order. Every chunk ran one at a time under `tools/cap.sh --timeout <est+625> 12G`; no two proof builds ever ran concurrently. The whole sweep was run twice (pass 1 and pass 2) with identical masks (§6).

### 1.1 Where the answers came from, and what was not used

The answers are the exact tactic expressions that the official evaluator judged `OK` (`.bench/xcii21/work/*.ml`, the same bytes as their eval directory's `ml_files_*.ml`). The answer hash was re-checked against the XCII.21 ledger for every task before use. The benchmark's cheated `ml_files` corpus was **not** loaded anywhere in this replay: the generated modules contain 0 `ml_files` paths and 0 `CHEAT_TAC` calls after comment stripping (117 textual mentions survive inside explanatory comments copied with the answers; those are inert).

## 2. Session validation (run before the sweep)

A separate control session loads the genuine ARM prelude under `stamp3` and prints:

| check | observed | meaning |
|---|---|---|
| `axiom_registry()` size after prelude | `3` | only the three HOL axioms were introduced; a single `CHEAT_TAC` would raise it |
| `axioms()` size | `3` | same |
| `stamp_of (REFL x)` | `[]` | zero taint: no axiom consumed |
| `stamp_of ETA_AX / SELECT_AX / INFINITY_AX` | `1` / `2` / `3` | the three basics are ids 1,2,3 |
| `stamp_of BITVAL_CLAUSES` (genuine library lemma) | `[1,2]` | the instrument discriminates: a real lemma carries only the axioms its derivation used |
| `stamp_of (new_axiom F)` (injected control) | `[4]` | an injected axiom is detected and named |
| `stamp_of (REFL /\ new_axiom F)` | `[4]` | the injection propagates through a rule |
| registry after injection | `4` | exactly one id was allocated |

Across the 121 replay runs the session registry stayed at `[3]` and `axioms()` at `[3]`; hypotheses were `[0]` on every theorem. No answer introduced an axiom.

## 3. Results

- **Tasks attempted:** 121/121. **Passed:** 121. **Failed:** 0. **Not run:** 0.
- **Foundational closure: 121/121** (mask ⊆ `{ETA_AX, SELECT_AX, INFINITY_AX}`).
- Distinct masks observed across all 121: `[[1, 2, 3]]`.
- Task-local wall (proof + mask, after the prelude initialised): 3167 s total, mean 26.2 s, max 190.6 s (`x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT`).
- Whole sweep wall: **4737 s (79.0 min)** in 18 sequential chunks; pass 1 measured 4741 s (79.0 min). Peak sampled process-group RSS 1591.6 MiB. The two full sweeps therefore took 158.0 min of proof work in total; corpus inspection, generator build, session control and receipt writing were outside that figure and the whole session stayed inside the ~3 h timebox.

### 3.1 Full table

`mask` is the final theorem's own axiom-id set under `stamp3`; `extra` lists any id outside {1,2,3}; `wall s` is task-local wall inside the genuine session; `est s` is the same answer's `prove` time in the cheated XCII.21 session (for scale, not a substitute for the measured wall).

| # | task | verdict | mask | extra | wall s | est s |
|---:|---|---|---|---|---:|---:|
| 1 | `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | PASS | `[1,2,3]` | — | 0.7 | 0.5 |
| 2 | `arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | PASS | `[1,2,3]` | — | 17.4 | 17.6 |
| 3 | `arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 17.9 | 18.0 |
| 4 | `arm.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` | PASS | `[1,2,3]` | — | 37.9 | 38.5 |
| 5 | `arm.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` | PASS | `[1,2,3]` | — | 82.9 | 83.4 |
| 6 | `arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | PASS | `[1,2,3]` | — | 17.2 | 17.2 |
| 7 | `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | PASS | `[1,2,3]` | — | 0.6 | 0.5 |
| 8 | `arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | PASS | `[1,2,3]` | — | 11.0 | 11.0 |
| 9 | `arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 8.3 | 8.4 |
| 10 | `arm.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | PASS | `[1,2,3]` | — | 19.3 | 19.4 |
| 11 | `arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | PASS | `[1,2,3]` | — | 17.6 | 17.7 |
| 12 | `arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | PASS | `[1,2,3]` | — | 10.7 | 10.7 |
| 13 | `arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | PASS | `[1,2,3]` | — | 2.9 | 2.8 |
| 14 | `arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 4.6 | 4.7 |
| 15 | `arm.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | PASS | `[1,2,3]` | — | 5.1 | 5.0 |
| 16 | `arm.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | PASS | `[1,2,3]` | — | 6.7 | 6.5 |
| 17 | `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | PASS | `[1,2,3]` | — | 2.9 | 2.9 |
| 18 | `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 13.9 | 6.6 |
| 19 | `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 7.6 | 7.0 |
| 20 | `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 59.4 | 29.4 |
| 21 | `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 30.6 | 30.2 |
| 22 | `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 114.7 | 115.5 |
| 23 | `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 5.1 | 4.7 |
| 24 | `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 19.0 | 18.2 |
| 25 | `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 41.8 | 40.7 |
| 26 | `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | PASS | `[1,2,3]` | — | 3.9 | 3.2 |
| 27 | `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | PASS | `[1,2,3]` | — | 3.0 | 2.7 |
| 28 | `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | PASS | `[1,2,3]` | — | 30.3 | 29.7 |
| 29 | `arm.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | PASS | `[1,2,3]` | — | 9.5 | 8.9 |
| 30 | `arm.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | PASS | `[1,2,3]` | — | 28.6 | 27.8 |
| 31 | `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | PASS | `[1,2,3]` | — | 5.5 | 5.1 |
| 32 | `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 102.9 | 100.7 |
| 33 | `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | PASS | `[1,2,3]` | — | 0.6 | 0.5 |
| 34 | `arm.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | PASS | `[1,2,3]` | — | 6.5 | 6.5 |
| 35 | `arm.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 6.5 | 6.5 |
| 36 | `arm.bignum_neg_p384.BIGNUM_NEG_P384_CORRECT` | PASS | `[1,2,3]` | — | 12.7 | 12.6 |
| 37 | `arm.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` | PASS | `[1,2,3]` | — | 19.6 | 19.7 |
| 38 | `arm.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | PASS | `[1,2,3]` | — | 6.4 | 6.4 |
| 39 | `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | PASS | `[1,2,3]` | — | 6.8 | 6.4 |
| 40 | `arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | PASS | `[1,2,3]` | — | 1.9 | 1.7 |
| 41 | `arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | PASS | `[1,2,3]` | — | 60.0 | 60.7 |
| 42 | `arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | PASS | `[1,2,3]` | — | 5.8 | 5.3 |
| 43 | `arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | PASS | `[1,2,3]` | — | 14.3 | 13.1 |
| 44 | `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | PASS | `[1,2,3]` | — | 3.6 | 3.3 |
| 45 | `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 32.4 | 32.0 |
| 46 | `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | PASS | `[1,2,3]` | — | 0.4 | 0.3 |
| 47 | `arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | PASS | `[1,2,3]` | — | 13.4 | 13.6 |
| 48 | `arm.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 13.7 | 13.8 |
| 49 | `arm.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | PASS | `[1,2,3]` | — | 26.3 | 26.6 |
| 50 | `arm.bignum_sub_p521.BIGNUM_SUB_P521_CORRECT` | PASS | `[1,2,3]` | — | 29.9 | 30.5 |
| 51 | `arm.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | PASS | `[1,2,3]` | — | 13.4 | 13.4 |
| 52 | `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | PASS | `[1,2,3]` | — | 40.4 | 40.5 |
| 53 | `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 67.2 | 67.6 |
| 54 | `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | PASS | `[1,2,3]` | — | 102.9 | 102.8 |
| 55 | `arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | PASS | `[1,2,3]` | — | 105.5 | 105.9 |
| 56 | `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | PASS | `[1,2,3]` | — | 58.2 | 58.6 |
| 57 | `x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | PASS | `[1,2,3]` | — | 17.4 | 17.6 |
| 58 | `x86.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | PASS | `[1,2,3]` | — | 13.2 | 13.4 |
| 59 | `x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 19.9 | 20.0 |
| 60 | `x86.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` | PASS | `[1,2,3]` | — | 25.4 | 25.5 |
| 61 | `x86.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` | PASS | `[1,2,3]` | — | 50.9 | 50.8 |
| 62 | `x86.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | PASS | `[1,2,3]` | — | 13.5 | 13.6 |
| 63 | `x86.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | PASS | `[1,2,3]` | — | 10.3 | 10.4 |
| 64 | `x86.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | PASS | `[1,2,3]` | — | 8.0 | 8.0 |
| 65 | `x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 8.9 | 9.1 |
| 66 | `x86.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | PASS | `[1,2,3]` | — | 14.2 | 14.5 |
| 67 | `x86.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | PASS | `[1,2,3]` | — | 18.0 | 18.2 |
| 68 | `x86.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | PASS | `[1,2,3]` | — | 8.9 | 8.8 |
| 69 | `x86.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | PASS | `[1,2,3]` | — | 3.4 | 3.3 |
| 70 | `x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 4.9 | 5.0 |
| 71 | `x86.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | PASS | `[1,2,3]` | — | 5.8 | 5.9 |
| 72 | `x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | PASS | `[1,2,3]` | — | 7.0 | 7.0 |
| 73 | `x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | PASS | `[1,2,3]` | — | 3.5 | 3.4 |
| 74 | `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | PASS | `[1,2,3]` | — | 6.8 | 7.0 |
| 75 | `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 19.2 | 8.0 |
| 76 | `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 9.9 | 10.2 |
| 77 | `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | PASS | `[1,2,3]` | — | 26.2 | 26.4 |
| 78 | `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 75.3 | 35.3 |
| 79 | `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 39.5 | 39.4 |
| 80 | `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | PASS | `[1,2,3]` | — | 66.0 | 69.0 |
| 81 | `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 190.6 | 197.5 |
| 82 | `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | PASS | `[1,2,3]` | — | 5.4 | 5.4 |
| 83 | `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 7.4 | 7.4 |
| 84 | `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | PASS | `[1,2,3]` | — | 18.9 | 18.9 |
| 85 | `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 25.7 | 26.6 |
| 86 | `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | PASS | `[1,2,3]` | — | 29.4 | 29.2 |
| 87 | `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 60.9 | 61.1 |
| 88 | `x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | PASS | `[1,2,3]` | — | 3.1 | 3.1 |
| 89 | `x86.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | PASS | `[1,2,3]` | — | 4.2 | 4.2 |
| 90 | `x86.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | PASS | `[1,2,3]` | — | 10.0 | 10.2 |
| 91 | `x86.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | PASS | `[1,2,3]` | — | 15.9 | 15.6 |
| 92 | `x86.bignum_mul_8_16.BIGNUM_MUL_8_16_CORRECT` | PASS | `[1,2,3]` | — | 33.3 | 34.2 |
| 93 | `x86.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | PASS | `[1,2,3]` | — | 53.6 | 54.6 |
| 94 | `x86.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | PASS | `[1,2,3]` | — | 3.0 | 3.0 |
| 95 | `x86.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | PASS | `[1,2,3]` | — | 2.9 | 3.0 |
| 96 | `x86.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 2.9 | 3.0 |
| 97 | `x86.bignum_neg_p384.BIGNUM_NEG_P384_CORRECT` | PASS | `[1,2,3]` | — | 5.3 | 5.4 |
| 98 | `x86.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` | PASS | `[1,2,3]` | — | 6.8 | 7.0 |
| 99 | `x86.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | PASS | `[1,2,3]` | — | 2.8 | 2.8 |
| 100 | `x86.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | PASS | `[1,2,3]` | — | 2.3 | 2.3 |
| 101 | `x86.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | PASS | `[1,2,3]` | — | 3.3 | 3.4 |
| 102 | `x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | PASS | `[1,2,3]` | — | 5.8 | 5.8 |
| 103 | `x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | PASS | `[1,2,3]` | — | 8.9 | 8.8 |
| 104 | `x86.bignum_sqr_8_16.BIGNUM_SQR_8_16_CORRECT` | PASS | `[1,2,3]` | — | 14.7 | 14.6 |
| 105 | `x86.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | PASS | `[1,2,3]` | — | 21.8 | 21.8 |
| 106 | `x86.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | PASS | `[1,2,3]` | — | 8.3 | 8.3 |
| 107 | `x86.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | PASS | `[1,2,3]` | — | 8.3 | 8.5 |
| 108 | `x86.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 13.8 | 14.1 |
| 109 | `x86.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | PASS | `[1,2,3]` | — | 16.0 | 16.1 |
| 110 | `x86.bignum_sub_p521.BIGNUM_SUB_P521_CORRECT` | PASS | `[1,2,3]` | — | 30.9 | 31.4 |
| 111 | `x86.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | PASS | `[1,2,3]` | — | 8.3 | 8.6 |
| 112 | `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | PASS | `[1,2,3]` | — | 74.2 | 74.7 |
| 113 | `x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 67.3 | 68.1 |
| 114 | `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 71.2 | 72.6 |
| 115 | `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` | PASS | `[1,2,3]` | — | 68.2 | 69.5 |
| 116 | `x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | PASS | `[1,2,3]` | — | 86.8 | 86.6 |
| 117 | `x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 78.2 | 77.3 |
| 118 | `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | PASS | `[1,2,3]` | — | 74.1 | 74.8 |
| 119 | `x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 70.1 | 70.8 |
| 120 | `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | PASS | `[1,2,3]` | — | 46.9 | 47.6 |
| 121 | `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | PASS | `[1,2,3]` | — | 41.0 | 42.5 |

### 3.2 Per-chunk wall (pass 2)

| chunk | rc | tasks | wall s |
|---|---|---:|---:|
| arm00 | 0 | 3 | 312 |
| arm01 | 0 | 3 | 315 |
| arm02 | 0 | 5 | 322 |
| arm03 | 0 | 8 | 359 |
| arm04 | 0 | 10 | 264 |
| arm05 | 0 | 10 | 198 |
| arm06 | 0 | 10 | 149 |
| arm07 | 0 | 7 | 73 |
| x8600 | 0 | 2 | 326 |
| x8601 | 0 | 5 | 348 |
| x8602 | 0 | 5 | 343 |
| x8603 | 0 | 5 | 341 |
| x8604 | 0 | 7 | 389 |
| x8605 | 0 | 10 | 337 |
| x8606 | 0 | 10 | 235 |
| x8607 | 0 | 10 | 208 |
| x8608 | 0 | 10 | 155 |
| x8609 | 0 | 1 | 63 |

## 4. Scope, fidelity and exceptions

* The mask is measured **in the genuine session that was run**: prelude + the defining upstream file. It is not a claim about an unbounded library.
* Two task ids are evaluated by the benchmark harness inside a **consumer** template, because that template `needs` the routine and inlines it:
  - `arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` — benchmark template `ml_files/arm/p256_montjdouble.ml`; replayed in its defining file `s2n-bignum/arm/proofs/bignum_sub_p256.ml`.
  - `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` — benchmark template `ml_files/x86/p256_scalarmulbase.ml`; replayed in its defining file `s2n-bignum/x86/proofs/bignum_montmul_p256.ml`.
  The defining file's prefix is contained in the consumer's inlined prefix, so the replay is a faithful (smaller) genuine session for that theorem. Both closed at `[1,2,3]`.
* The answers themselves contain comments that mention `CHEAT_TAC`; a comment-stripped scan shows **no** answer calls it. The measured registry staying at 3 independently rules it out.
* `new_definition` helper constants repeated across answers (`ref_add`, `ref_sub`, `ref_neg`, `ref_norm`, `ref_triple`, `ref_half`) are benign redefinitions of the same term and allocate no axiom; the six modulus constants are emitted once.
* Memory discipline: every chunk ran under `tools/cap.sh 12G`; the pre-sweep `free -g` check reported 82 GB available before pass 1 and 71 GB before pass 2 (both above 3x the 12 GB cap), and the peak sampled process-group RSS across the 18 chunks was 1591.6 MiB. No two proof builds ran concurrently.

## 4.1 Limits, stated plainly

* The mask is an **axiom** mask. It does not record definitional dependencies; `new_definition` contributes nothing, by design. It is not a proof object.
* The session is the prelude (`base.ml` + `consttime.ml` + `subroutine_signatures.ml`) plus the task's defining upstream file. It is not the whole s2n-bignum library, and the receipt says so rather than extrapolating.
* The benchmark query text was checked against the upstream statement for every task; the accepted answer bytes were checked against the XCII.21 ledger.

## 5. What this changes relative to XCII.21

XCII.21 measured `0/121` strictly closed, and correctly attributed that to the benchmark's setup prefix, not to the answers. In the genuine session the same 121 answers close at **121/121**. The two numbers answer different questions:

| question | session | closure |
|---|---|---|
| does the answer survive the benchmark harness? | cheated `ml_files` prefix (2,442–6,564 `CHEAT_TAC` lemmas) | `0/121` (XCII.21) |
| is the answer founded only on the three HOL axioms? | genuine upstream proofs | **`121/121`** (this receipt) |

## 6. Reproduction

```
# control (genuine ARM prelude, kernel stamps, injection)
bash .bench/xcii25/build_run.sh base_control .bench/xcii25/base_control.ml 2400
grep X25_ .bench/xcii25/work/base_control.out

# generate one module per task (answer hash checked against xcii21)
python3 .bench/xcii25/gen.py
python3 .bench/xcii25/plan.py

# sequential sweep, one chunk at a time, each chunk capped at 12G
python3 .bench/xcii25/sweep.py
python3 .bench/xcii25/collect.py work pass2.json
```

Reproduction result: pass 1 closed 121/121; pass 2 closed 121/121; the two per-task mask tables are identical (`True`). Pass 2 is the run that carries the per-task wall-clock prints.

Artefacts: `.bench/xcii25/work/<chunk>.out` (raw session stdout), `.bench/xcii25/pass1/` (first sweep), `.bench/xcii25/pass1.json`, `.bench/xcii25/pass2.json`, `.bench/xcii25/gen/manifest.json` (per-task answer hash, defining file, benchmark template).
