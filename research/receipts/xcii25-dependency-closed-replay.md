# XCII.25 — replay of the 121 accepted answers in a GENUINE upstream session

- **Date:** 2026-12-03 (XCII.30 rebinding)
- **Repo:** `staging` at `7a41f2a` (no branch, commit or push); XCII.25 was `785cc18`.
- **Question:** is each accepted answer closed down to `{ETA_AX, SELECT_AX, INFINITY_AX}` when the s2n-bignum library is loaded from its **genuine** proofs, rather than the benchmark's `CHEAT_TAC` setup prefix — and, after the de-ports, does the evidence name the **current** answer identity?
- **XCII.30 update:** 20 of the 121 answer identities moved after the de-ports. Those 20 are re-run against the current `xcii22` audit identity; the other 101 are byte-identical and reused. See `research/receipts/xcii30-identity-rebinding.md`.
- **Answer:** **current-artefact foundational closure 121/121** (101 rows byte-identical and reused from XCII.25, 20 rows re-run under XCII.30). Every replayed theorem has axiom mask exactly `[1,2,3]` = `[ETA_AX; SELECT_AX; INFINITY_AX]`. No task was skipped and no task failed.

---

## 1. Method

The XCII.21 audit measured the mask **inside the benchmark session**, whose setup prefix proves 2,442–6,564 shared lemmas with `CHEAT_TAC`; that session is a fact about the benchmark harness, not about the answers. This receipt measures the same answers in the **genuine session** the project already uses for its drop-in and matched runs (`ix60`, `ix89/matched`, `triple-ref`).

1. **Kernel.** `.bench/hol-light-stamp3` (HOL Light `d30e823`, set-based per-theorem axiom stamp; patch sha256 `7cbac31ad7630a38…`). `new_axiom` is the only id-allocating rule; `stamp_of` returns the exact set of axiom ids the theorem's own derivation touched.
2. **Library.** `.bench/s2n-bignum` at the benchmark pin `5e0fc782` (the only modified file in that worktree is `tools/build-proof.sh`, a pre-existing tracer patch; no `.ml` proof source is modified). Per architecture the prelude is the inlined `base.ml` + `consttime.ml` + `subroutine_signatures.ml` (`52831` lines ARM, `56023` lines x86). These files contain **0** occurrences of `CHEAT_TAC` (`grep -c`: {"arm/proofs/base.ml": 0, "arm/proofs/consttime.ml": 0, "arm/proofs/subroutine_signatures.ml": 0, "x86/proofs/base.ml": 0, "x86/proofs/consttime.ml": 0, "x86/proofs/subroutine_signatures.ml": 0}), and the inlined preludes contain **0** each.
3. **Per task.** The accepted answer is taken byte-for-byte from the XCII.21 artefact (sha256 checked per task against the XCII.21 ledger; all 121 match), and inserted in place of the `_CORRECT` proof in the task's **defining** upstream proof file. Everything before the target (ELF decoding, `_EXEC`, helper lemmas, and the genuine proof of any earlier theorem in the same file) runs unmodified. The tail (the `_SUBROUTINE_CORRECT` re-derivation and `check_axioms`) is not needed for the target's mask and is not run.
4. **Execution.** One OCaml module per task, linked into 18 single-architecture chunks (10 tasks at most) against the shared prelude module; module initialisers run the proofs in link order. Every chunk ran one at a time under `tools/cap.sh --timeout <est+625> 12G`; no two proof builds ever ran concurrently. The whole sweep was run twice (pass 1 and pass 2) with identical masks (§6).

### 1.1 Where the answers came from, and what was not used

For the 101 reused rows the answers are the exact tactic expressions that the official evaluator judged `OK` (`.bench/xcii21/work/*.ml`, the same bytes as their eval directory's `ml_files_*.ml`); their hash was re-checked against the XCII.21 ledger before use, and it equals the current XCII.22 audit value. For the 20 rebinding rows the answer is instead the current `inlined_answer` audit artefact (§1.2), whose SHA-256 equals the `xcii22` `answer_sha256`. The benchmark's cheated `ml_files` corpus was **not** loaded anywhere in this replay: the generated modules contain 0 `ml_files` paths and 0 `CHEAT_TAC` calls after comment stripping (textual mentions survive only inside explanatory comments copied with the answers; those are inert).


### 1.2 Identity rebinding and re-run scope (XCII.30)

XCII.25 replayed the **historical** XCII.21 answer bytes. Its own per-task `answer_sha256` therefore agreed with the XCII.22 provenance audit on 101 rows and disagreed on 20, because the de-ports (XCII.23/24 and the T5 series) changed what the current tree emits:

| category | tasks | moved |
|---|---:|---:|
| tripling | 12 | 12 |
| doubling | 2 | 2 |
| add / sub / neg (`p25519`) | 3 | 3 |
| Karatsuba multiply (`arm.bignum_mul_4_8`) | 1 | 1 |
| Karatsuba square (`arm.bignum_sqr_4_8`) | 1 | 1 |
| Montgomery multiply (`x86.bignum_montmul_p384_alt`, non-alt) | 1 | 1 |

The 20 are re-run here by the same method, but the inserted answer is the **current audited artefact**: its SHA-256 equals the `answer_sha256` in `xcii22-provenance-audit.json`, and the replay generator refuses to build a module otherwise. For four algebraic-route tasks (`arm` `add`/`double`/`neg`/`sub` `p25519`) the historical XCII.21 bytes were the *solver-free* variant; the audited artefact is `inlined_answer`, so the re-run uses that byte string. The remaining 101 rows are `reused-byte-identical`: their answer bytes are unchanged, so the XCII.25 result still applies to the current artefact.

Every row in §3.1 now carries `identity` = `reused` or `re-run`; the `answer_sha256` column is the current audit value for all 121.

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
- **Foundational closure: 121/121 current artefacts** (mask ⊆ `{ETA_AX, SELECT_AX, INFINITY_AX}`): 101 byte-identical rows reused from XCII.25, 20 re-run under XCII.30.
- **XCII.30 re-run:** 20/20 passed, mask `[1,2,3]`, 0 hypotheses, session registry/axioms 3 throughout. Task-local wall sum 861.0 s; five sequential chunks (256+96+291+309+136 s).
- Distinct masks observed across all 121: `[[1, 2, 3]]`.
- Task-local wall (proof + mask, after the prelude initialised): 3167 s total, mean 26.2 s, max 190.6 s (`x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT`).
- Whole sweep wall: **4737 s (79.0 min)** in 18 sequential chunks; pass 1 measured 4741 s (79.0 min). Peak sampled process-group RSS 1591.6 MiB. The two full sweeps therefore took 158.0 min of proof work in total; corpus inspection, generator build, session control and receipt writing were outside that figure and the whole session stayed inside the ~3 h timebox.

### 3.1 Full table

`mask` is the final theorem's own axiom-id set under `stamp3`; `extra` lists any id outside {1,2,3}; `wall s` is task-local wall inside the genuine session (XCII.25 for `reused` rows, XCII.30 for `re-run` rows); `est s` is the same answer's `prove` time in the cheated XCII.21 session (for scale, not a substitute for the measured wall).

| # | task | verdict | mask | extra | wall s | est s | identity |
|---:|---|---|---|---|---:|---:|---|
| 1 | `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | PASS | `[1,2,3]` | — | 0.8 | 0.5 | re-run |
| 2 | `arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | PASS | `[1,2,3]` | — | 17.4 | 17.6 | reused |
| 3 | `arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 17.9 | 18.0 | reused |
| 4 | `arm.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` | PASS | `[1,2,3]` | — | 37.9 | 38.5 | reused |
| 5 | `arm.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` | PASS | `[1,2,3]` | — | 82.9 | 83.4 | reused |
| 6 | `arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | PASS | `[1,2,3]` | — | 17.2 | 17.2 | reused |
| 7 | `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | PASS | `[1,2,3]` | — | 0.7 | 0.5 | re-run |
| 8 | `arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | PASS | `[1,2,3]` | — | 10.9 | 11.0 | re-run |
| 9 | `arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 8.3 | 8.4 | reused |
| 10 | `arm.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | PASS | `[1,2,3]` | — | 19.3 | 19.4 | reused |
| 11 | `arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | PASS | `[1,2,3]` | — | 17.6 | 17.7 | reused |
| 12 | `arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | PASS | `[1,2,3]` | — | 10.7 | 10.7 | reused |
| 13 | `arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | PASS | `[1,2,3]` | — | 2.9 | 2.8 | reused |
| 14 | `arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 4.6 | 4.7 | reused |
| 15 | `arm.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | PASS | `[1,2,3]` | — | 5.1 | 5.0 | reused |
| 16 | `arm.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | PASS | `[1,2,3]` | — | 6.7 | 6.5 | reused |
| 17 | `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | PASS | `[1,2,3]` | — | 2.9 | 2.9 | reused |
| 18 | `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 13.9 | 6.6 | reused |
| 19 | `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 7.6 | 7.0 | reused |
| 20 | `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 59.4 | 29.4 | reused |
| 21 | `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 30.6 | 30.2 | reused |
| 22 | `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 114.7 | 115.5 | reused |
| 23 | `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 5.1 | 4.7 | reused |
| 24 | `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 19.0 | 18.2 | reused |
| 25 | `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 41.8 | 40.7 | reused |
| 26 | `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | PASS | `[1,2,3]` | — | 4.1 | 3.2 | re-run |
| 27 | `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | PASS | `[1,2,3]` | — | 3.0 | 2.7 | reused |
| 28 | `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | PASS | `[1,2,3]` | — | 30.3 | 29.7 | reused |
| 29 | `arm.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | PASS | `[1,2,3]` | — | 9.5 | 8.9 | reused |
| 30 | `arm.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | PASS | `[1,2,3]` | — | 28.6 | 27.8 | reused |
| 31 | `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | PASS | `[1,2,3]` | — | 5.5 | 5.1 | reused |
| 32 | `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 102.9 | 100.7 | reused |
| 33 | `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | PASS | `[1,2,3]` | — | 1.0 | 0.5 | re-run |
| 34 | `arm.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | PASS | `[1,2,3]` | — | 6.5 | 6.5 | reused |
| 35 | `arm.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 6.5 | 6.5 | reused |
| 36 | `arm.bignum_neg_p384.BIGNUM_NEG_P384_CORRECT` | PASS | `[1,2,3]` | — | 12.7 | 12.6 | reused |
| 37 | `arm.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` | PASS | `[1,2,3]` | — | 19.6 | 19.7 | reused |
| 38 | `arm.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | PASS | `[1,2,3]` | — | 6.4 | 6.4 | reused |
| 39 | `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | PASS | `[1,2,3]` | — | 6.9 | 6.4 | re-run |
| 40 | `arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | PASS | `[1,2,3]` | — | 1.9 | 1.7 | reused |
| 41 | `arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | PASS | `[1,2,3]` | — | 60.0 | 60.7 | reused |
| 42 | `arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | PASS | `[1,2,3]` | — | 5.8 | 5.3 | reused |
| 43 | `arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | PASS | `[1,2,3]` | — | 14.3 | 13.1 | reused |
| 44 | `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | PASS | `[1,2,3]` | — | 3.6 | 3.3 | reused |
| 45 | `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 32.4 | 32.0 | reused |
| 46 | `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | PASS | `[1,2,3]` | — | 0.8 | 0.3 | re-run |
| 47 | `arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | PASS | `[1,2,3]` | — | 13.4 | 13.6 | reused |
| 48 | `arm.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 13.7 | 13.8 | reused |
| 49 | `arm.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | PASS | `[1,2,3]` | — | 26.3 | 26.6 | reused |
| 50 | `arm.bignum_sub_p521.BIGNUM_SUB_P521_CORRECT` | PASS | `[1,2,3]` | — | 29.9 | 30.5 | reused |
| 51 | `arm.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | PASS | `[1,2,3]` | — | 13.4 | 13.4 | reused |
| 52 | `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | PASS | `[1,2,3]` | — | 40.1 | 40.5 | re-run |
| 53 | `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 66.3 | 67.6 | re-run |
| 54 | `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | PASS | `[1,2,3]` | — | 101.6 | 102.8 | re-run |
| 55 | `arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | PASS | `[1,2,3]` | — | 105.5 | 105.9 | reused |
| 56 | `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | PASS | `[1,2,3]` | — | 57.5 | 58.6 | re-run |
| 57 | `x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | PASS | `[1,2,3]` | — | 17.4 | 17.6 | reused |
| 58 | `x86.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | PASS | `[1,2,3]` | — | 13.2 | 13.4 | reused |
| 59 | `x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 19.9 | 20.0 | reused |
| 60 | `x86.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` | PASS | `[1,2,3]` | — | 25.4 | 25.5 | reused |
| 61 | `x86.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` | PASS | `[1,2,3]` | — | 50.9 | 50.8 | reused |
| 62 | `x86.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | PASS | `[1,2,3]` | — | 13.5 | 13.6 | reused |
| 63 | `x86.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | PASS | `[1,2,3]` | — | 10.3 | 10.4 | reused |
| 64 | `x86.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | PASS | `[1,2,3]` | — | 8.0 | 8.0 | reused |
| 65 | `x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 8.9 | 9.1 | reused |
| 66 | `x86.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | PASS | `[1,2,3]` | — | 14.2 | 14.5 | reused |
| 67 | `x86.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | PASS | `[1,2,3]` | — | 18.0 | 18.2 | reused |
| 68 | `x86.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | PASS | `[1,2,3]` | — | 8.9 | 8.8 | reused |
| 69 | `x86.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | PASS | `[1,2,3]` | — | 3.4 | 3.3 | reused |
| 70 | `x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 4.9 | 5.0 | reused |
| 71 | `x86.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | PASS | `[1,2,3]` | — | 5.8 | 5.9 | reused |
| 72 | `x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | PASS | `[1,2,3]` | — | 7.0 | 7.0 | reused |
| 73 | `x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | PASS | `[1,2,3]` | — | 3.5 | 3.4 | reused |
| 74 | `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | PASS | `[1,2,3]` | — | 6.8 | 7.0 | reused |
| 75 | `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 19.2 | 8.0 | reused |
| 76 | `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 9.9 | 10.2 | reused |
| 77 | `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | PASS | `[1,2,3]` | — | 26.2 | 26.4 | reused |
| 78 | `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 75.3 | 35.3 | reused |
| 79 | `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 39.3 | 39.4 | re-run |
| 80 | `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | PASS | `[1,2,3]` | — | 66.0 | 69.0 | reused |
| 81 | `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 190.6 | 197.5 | reused |
| 82 | `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | PASS | `[1,2,3]` | — | 5.4 | 5.4 | reused |
| 83 | `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 7.4 | 7.4 | reused |
| 84 | `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | PASS | `[1,2,3]` | — | 18.9 | 18.9 | reused |
| 85 | `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 25.7 | 26.6 | reused |
| 86 | `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | PASS | `[1,2,3]` | — | 29.4 | 29.2 | reused |
| 87 | `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 60.9 | 61.1 | reused |
| 88 | `x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | PASS | `[1,2,3]` | — | 3.1 | 3.1 | reused |
| 89 | `x86.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | PASS | `[1,2,3]` | — | 4.2 | 4.2 | reused |
| 90 | `x86.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | PASS | `[1,2,3]` | — | 10.0 | 10.2 | reused |
| 91 | `x86.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | PASS | `[1,2,3]` | — | 15.9 | 15.6 | reused |
| 92 | `x86.bignum_mul_8_16.BIGNUM_MUL_8_16_CORRECT` | PASS | `[1,2,3]` | — | 33.3 | 34.2 | reused |
| 93 | `x86.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | PASS | `[1,2,3]` | — | 53.6 | 54.6 | reused |
| 94 | `x86.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | PASS | `[1,2,3]` | — | 3.0 | 3.0 | reused |
| 95 | `x86.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | PASS | `[1,2,3]` | — | 2.9 | 3.0 | reused |
| 96 | `x86.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 2.9 | 3.0 | reused |
| 97 | `x86.bignum_neg_p384.BIGNUM_NEG_P384_CORRECT` | PASS | `[1,2,3]` | — | 5.3 | 5.4 | reused |
| 98 | `x86.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` | PASS | `[1,2,3]` | — | 6.8 | 7.0 | reused |
| 99 | `x86.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | PASS | `[1,2,3]` | — | 2.8 | 2.8 | reused |
| 100 | `x86.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | PASS | `[1,2,3]` | — | 2.3 | 2.3 | reused |
| 101 | `x86.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | PASS | `[1,2,3]` | — | 3.3 | 3.4 | reused |
| 102 | `x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | PASS | `[1,2,3]` | — | 5.8 | 5.8 | reused |
| 103 | `x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | PASS | `[1,2,3]` | — | 8.9 | 8.8 | reused |
| 104 | `x86.bignum_sqr_8_16.BIGNUM_SQR_8_16_CORRECT` | PASS | `[1,2,3]` | — | 14.7 | 14.6 | reused |
| 105 | `x86.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | PASS | `[1,2,3]` | — | 21.8 | 21.8 | reused |
| 106 | `x86.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | PASS | `[1,2,3]` | — | 8.3 | 8.3 | reused |
| 107 | `x86.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | PASS | `[1,2,3]` | — | 8.3 | 8.5 | reused |
| 108 | `x86.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 13.8 | 14.1 | reused |
| 109 | `x86.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | PASS | `[1,2,3]` | — | 16.0 | 16.1 | reused |
| 110 | `x86.bignum_sub_p521.BIGNUM_SUB_P521_CORRECT` | PASS | `[1,2,3]` | — | 30.9 | 31.4 | reused |
| 111 | `x86.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | PASS | `[1,2,3]` | — | 8.3 | 8.6 | reused |
| 112 | `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | PASS | `[1,2,3]` | — | 73.8 | 74.7 | re-run |
| 113 | `x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT` | PASS | `[1,2,3]` | — | 66.9 | 68.1 | re-run |
| 114 | `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | PASS | `[1,2,3]` | — | 71.5 | 72.6 | re-run |
| 115 | `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` | PASS | `[1,2,3]` | — | 68.8 | 69.5 | re-run |
| 116 | `x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | PASS | `[1,2,3]` | — | 85.4 | 86.6 | re-run |
| 117 | `x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT` | PASS | `[1,2,3]` | — | 77.0 | 77.3 | re-run |
| 118 | `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | PASS | `[1,2,3]` | — | 74.1 | 74.8 | reused |
| 119 | `x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT` | PASS | `[1,2,3]` | — | 70.1 | 70.8 | reused |
| 120 | `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | PASS | `[1,2,3]` | — | 46.7 | 47.6 | re-run |
| 121 | `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | PASS | `[1,2,3]` | — | 40.8 | 42.5 | re-run |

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
