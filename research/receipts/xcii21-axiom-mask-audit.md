# XCII.21 — per-theorem axiom-mask audit of the 121 accepted answers

- **Date:** 2026-12-02
- **Branch:** `staging`, HEAD `40f5dfe` (this report and the scratch kernel are
  working-tree only; no branch, commit or push).
- **Question:** for every accepted answer in `research/axis-a/coverage.csv`,
  what does the **final theorem's own axiom dependency mask** contain? The
  official evaluator compares `axioms()` before and after the timed proof, so a
  `CHEAT_TAC` that ran in the setup prefix is invisible to it. Six ARM non-`alt`
  Montgomery answers were excluded on exactly that ground (XCII.18).
- **Result, stated exactly:**
  - **121/121** tasks were run to completion under the instrumented kernel, and
    all 121 still return the official `OK` verdict in the same session.
  - **0/121** survive the literal criterion "mask ⊆ {`ETA_AX`, `SELECT_AX`,
    `INFINITY_AX`}". This is structural, not an answer defect: the official
    setup prefix itself proves **2442–6564** upstream lemmas with
    `CHEAT_TAC`, i.e. it introduces that many axioms before the answer starts
    (the session registry holds 2,445–6,567 including the three basic axioms).
    Every accepted derivation touches 99–157 of them.
  - **121/121** are free of a **target-specific** cheat: no final mask contains
    any axiom whose bound lemma name is a `…_CORRECT`, `…_CORE_CORRECT` or
    `…_SUBROUTINE_CORRECT`; no mask contains an axiom introduced by the answer
    itself (every mask id is ≤ 3 + the prefix's `CHEAT_TAC` count).
  - **Positive control:** the six excluded ARM non-`alt` Montgomery answers,
    re-run through the same instrument, each show exactly one
    `…_CORE_CORRECT` axiom in the mask. The instrument names it (table in §5).
- **Evidence:** `research/receipts/xcii21-axiom-mask-audit.json` (per-task mask
  ids, per-task extra lemma names, source answer hash and eval directory);
  raw per-task stdout under `.bench/xcii21/work/`; kernel patch
  `.bench/xcii21/axiom-stamp-set-vs-v2.diff`.

---

## 1. Method, and its exact strength

### 1.1 The instrument is exact, not a proxy

`.bench/hol-light-stamp3` is frozen HOL Light `d30e823` plus the axiom-stamp
instrument. It differs from the shipped v2 build (`.bench/hol-light-stamp2`,
`tools/hol-light/axiom-stamp.diff`) in one way only: the mask is an
**arbitrary-size interned set of axiom ids**, not a 62-bit `int`.

- `type thm = Sequent of (term list * term) * int`, where the `int` is a mask
  id; mask id 0 is the empty set.
- `new_axiom` is the **only** rule that allocates an id. A theorem from
  `new_axiom` gets the singleton set `{id}`.
- Every rule that consumes theorems unions their masks: `TRANS`, `MK_COMB`,
  `ABS`, `EQ_MP`, `DEDUCT_ANTISYM_RULE`, `INST`, `INST_TYPE`, and
  `new_basic_type_definition` (which propagates its existence witness, v2's
  correction). `REFL`, `BETA`, `ASSUME` and `new_basic_definition` contribute
  the empty set, because they take no theorem argument / introduce no axiom.
- Sets are canonical sorted `int list`s, hash-consed; pairwise unions are
  memoised. This is exact because the set is computed by the same kernel
  transitions that build the theorem: a derivation that never calls `new_axiom`
  cannot acquire an id, and no rule can drop one. There is no term analysis, no
  search over the session's axiom list, and no approximation.
- `stamp_of th` returns the sorted ids of the theorem's own derivation, not the
  session's axioms. `axioms()` is unchanged, so the official
  `axioms_before = axioms_after` check still bites and is still evaluated.

**What it does not establish.** (a) It records axioms, not definitional
dependencies; `new_definition` contributes 0. (b) It is not a proof object.
(c) `stamp_of` includes the setup prefix's axioms that the derivation actually
touches — that is the point, but it means the number is only meaningful
relative to the session that was run.

### 1.2 Mapping ids to lemma names

The kernel does not know OCaml binding names. For each task we recover them
from the corpus: the prefix's `CHEAT_TAC` calls occur in template order, and
each allocates exactly one axiom id. So id 3+k is the k-th
`let NAME = prove (…, CHEAT_TAC)` in the template prefix; ids 1–3 are the
kernel's basic axioms, confirmed in every run by printing
`stamp_of ETA_AX/SELECT_AX/INFINITY_AX` (they are 1/2/3 in all 121 runs).

This assumption is *checked*, not assumed: for every one of the 121 tasks,
`axiom_registry()` size equals `3 + (number of CHEAT_TAC occurrences in the
prefix)` exactly. If the prefix had any other `new_axiom` source, that equality
would fail; it does not. Any mask id above `3 + prefix_cheat_count` is therefore
an axiom introduced by the **answer itself**; there are none.

### 1.3 Why a new build was necessary

The shipped v2 kernel caps the mask at 62 ids and fails closed on the 63rd
(`axiom_stamp: capacity exhausted …`). That cap fired on the very first
official session: the prefix alone introduces 2442–6564 axioms. The v2
instrument **cannot run this audit at all**. `stamp3` removes the cap
by replacing the bitmask with the interned set described above. The change is
106 diff lines against v2 (`src` untouched); no evaluator, corpus or tracked
source was modified.

Controls for `stamp3` (§4) are the v2 controls, re-run:

```
C1_REFL ids=[]
C2_QXA ids=[4]
C2_DERIVED ids=[4]
C2B_INDEPENDENT ids=[105]
C2C_CONJ ids=[106;107]
C1B_ABS ids=[]
C3_REFL_RAISED YES
C4_REGISTRY_SIZE 107
C4_CAPACITY 1000000
```

Zero-taint (`REFL`, `ABS` of `REFL`), propagation of an injected axiom, a
theorem independent of 100 preceding injected axioms (`[105]`), a conjunction
carrying both of two unrelated injected axioms (`[106;107]`), and
non-permissiveness (`prove(`1 = 2`, REFL_TAC)` raises). The capacity guard is
now 1,000,000 and did not fire in any run.

---

## 2. What exactly was run

For each accepted task T:

1. Pick an eval directory whose `<T>.judge.txt` is `OK`, newest first, and take
   the **exact answer** that was evaluated there from its
   `ml_files_*.ml` (byte range between `(fun () -> ` and the judge path).
   The query and the evaluator timeout are taken from the same call. The
   answer's sha256 and the source directory are recorded per task in the JSON.
2. Rebuild the same session: template `ml_files/<arch>/<base>.ml` lines up to
   T's `inlined_locations` line (exactly what
   `combine-answer-and-setup.py` writes before the target), then the `bench_run`
   wrapper, then `bench_run "T" (query) (fun () -> answer) judge timeout;;`.
3. Replace only `bench_run`'s body with an instrumented copy that prints, in
   addition to the normal `PROFILE … OK/FAIL`, the final theorem's
   `AUDIT_MASK`, its hypothesis count, the registry size and the canonical
   conclusion of every axiom id in the mask. The answer, query, timeout, and
   all prefix text are unchanged.
4. Compile and run against `stamp3`, from the official `objfiles` cwd, one task
   at a time, via
   `tools/cap.sh --timeout <evaluator timeout + 1500> 12G -- bash run_one.sh T`.
   `free -g` before the sweep: 89 GB available; 12 G cap, one process group.

Fidelity for multi-problem templates: four templates (`arm` and `x86`
`montmul_{p256,p384}_alt`) contain two problems. For each AMONTMUL answer we
checked the chosen eval file: it contains exactly one `bench_run` (for the
AMONTMUL target) and retains the sibling MONTMUL target's `CHEAT_TAC` line in
the prefix. Our single-task file reproduces that prefix exactly. No earlier
answer was needed.

---

## 3. Results

- Tasks run: **121/121**. Not run: **none**.
- Official verdict under the instrumented kernel: **OK 121/121**, hyps=0 on all.
- Wall clock: **2.81 h** total (169 min), of
  which **51.6 min** inside `prove`; maximum single prove
  **197.5 s** (`x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT`).
- Mask size: **102–160** ids (mean
  136.2); 16486
  mask entries in total.
- Strict survivors (mask ⊆ {`ETA_AX`,`SELECT_AX`,`INFINITY_AX`}): **0/121**.
- Target-specific-cheat-free (no `_CORRECT`/`_SUBROUTINE`/answer-introduced
  axiom): **121/121**.
- Distinct extra lemma names across all 121 masks: **266**; every one
  is a shared setup lemma (bit/word, component/assertion, decode, or
  bignum-memory arithmetic). None is a theorem of the target routine.

The complete list of the 266 extra lemma names (the union over the 121
masks; the per-task subsets are in the JSON) is:

```
ACCUMULATE_ADC, ACCUMULATE_MUL, ACCUMULATE_SBB, ACCUMULATE_SUB, ARM_DECODE_CONS, ARM_ZERO_REGISTER, ASSIGNS_ABSORB_SAME_COMPONENTS, ASSIGNS_BYTES64, ASSIGNS_SWAP_BITELEMENTS, ASSIGNS_SWAP_BYTES, ASSIGNS_SWAP_ELEMENTS, ASSIGNS_SWAP_ORTHOGONAL_COMPONENTS, ASSIGNS_SWAP_SUBCOMPONENTS, ASSIGNS_THM, ASSIGN_ZEROTOP_32, BIGNUM_FROM_MEMORY, BIGNUM_FROM_MEMORY_BYTES, BIGNUM_FROM_MEMORY_LT_P521, BIGNUM_OF_WORDLIST_APPEND, BIGNUM_OF_WORDLIST_BOUND, BIGNUM_OF_WORDLIST_BOUND_LENGTH, BIGNUM_OF_WORDLIST_DIV, BIGNUM_OF_WORDLIST_EQ, BIGNUM_OF_WORDLIST_SING, BIT0_0, BIT0_WORD1, BITMATCH_SEQPATTERN, BITVAL_BOUND, BITVAL_CLAUSES, BITVAL_EQ_0, BITVAL_IFF, BITVAL_NOT, BIT_GUARD, BIT_LSB, BIT_TRIVIAL, BIT_VAL, BIT_WORD, BIT_WORD_0, BIT_WORD_1, BIT_WORD_ADD_CLAUSES, BIT_WORD_AND, BIT_WORD_AND_ALT, BIT_WORD_BITVAL, BIT_WORD_JOIN, BIT_WORD_NEG_CLAUSES, BIT_WORD_NOT, BIT_WORD_OR, BIT_WORD_OR_ALT, BIT_WORD_SHL, BIT_WORD_SUBWORD, BIT_WORD_SUB_CLAUSES, BIT_WORD_SX, BIT_WORD_USHR, BIT_WORD_XOR, BIT_WORD_XOR_ALT, BIT_WORD_ZX, BSID_CLAUSES_GEN, BYTES64_WBYTES, CONG_IMP_EQ, CONSPAT_down_inverts, CONSPAT_word_inverts, CONTAINED_MODULO_MOD2, CONTAINED_MODULO_OFFSET_SIMPLE, CONTAINED_MODULO_REFL, CONTAINED_SIMPLE, COPRIME_2, COPRIME_REXP, DIVMOD_32_32, EQUAL_FROM_CONGRUENT_MOD_MOD, EQUAL_FROM_CONGRUENT_REAL, EXISTS_COMPONENT, EXTENSIONALLY_VALID_COMPONENT_BITELEMENT, EXTENSIONALLY_VALID_COMPONENT_BYTES, EXTENSIONALLY_VALID_COMPONENT_COMPOSE, EXTENSIONALLY_VALID_COMPONENT_ELEMENT, FLAG_FROM_CARRY_LE, FLAG_FROM_CARRY_LT, ICONG_WORD_ADD, ICONG_WORD_NEG, ICONG_WORD_SUB, INTEGER_CLOSED, INT_CONG_IMP_EQ, INT_CONG_WORD_ADD, INT_CONG_WORD_MUL, INT_CONG_WORD_NEG, INT_CONG_WORD_SUB, INT_IVAL, INT_VAL_BOUND, INT_VAL_WORD_ADD_CASES, INT_VAL_WORD_SUB_CASES, INVERSE_MOD_RMUL_EQ, INVERSE_MOD_UNIQUE, INVERT_CONDITION_TWICE, IVAL_BOUND, IVAL_CONG, IVAL_EQ, IVAL_VAL, IVAL_WORD_SX, MATCH_EQ, MAYCHANGE_LID, MAYCHANGE_STARTER, MAYCHANGE_WRITE, MOD_UNIQUE, MOD_UNIQ_BALANCED_REAL, MSB_INT_VAL, NONOVERLAPPING_CLAUSES, NONOVERLAPPING_MODULO, NONOVERLAPPING_MODULO_MOD2, NONOVERLAPPING_MODULO_OFFSET_SIMPLE_BOTH, NONOVERLAPPING_SIMPLE, NONOVERLAPPING_SUBREGIONS, NONOVERLAPPING_SYM, NUMBIT_VAL, NUM_AS_BITVAL_ALT, OFFSET_ADDRESS_CLAUSES, OPERAND_CLAUSES, OPERAND_SIZE_CASES, ORTHOGONAL_COMPONENTS_BITELEMENT, ORTHOGONAL_COMPONENTS_BYTES, ORTHOGONAL_COMPONENTS_COMPOSE_LEFT, ORTHOGONAL_COMPONENTS_COMPOSE_RIGHT, ORTHOGONAL_COMPONENTS_ELEMENT, ORTHOGONAL_COMPONENTS_RVALUE, ORTHOGONAL_COMPONENTS_SUB_LEFT, ORTHOGONAL_COMPONENTS_SUB_RIGHT, READ_RVALUE, READ_SHIFTEDREG_CLAUSES, READ_ZEROTOP_32, REAL_BITVAL_NOT, REAL_CONGRUENCE, REAL_LT_INTEGERS, REAL_VAL_WORD_MASK, REAL_VAL_WORD_NOT, SEQ, SEQ_ASSOC, SEQ_ID, SEQ_PULL_THM, SHIFTEDREG_TRIVIAL, STRONGLY_VALID_IMP_EXTENSIONALLY_VALID_COMPONENT, STRONGLY_VALID_IMP_VALID_COMPONENT, SUBSUMED_ASSIGNS_BYTES, SUBSUMED_ASSIGNS_SUBCOMPONENTS, SUBSUMED_FOR_SEQ, SUBSUMED_ID_EXTENSIONALLY_VALID_COMPONENT, SUBSUMED_ID_SEQ, SUBSUMED_REFL, SUBSUMED_SEQ_LEFT, SUBSUMED_SEQ_RIGHT, SUB_LIST_CLAUSES, TWICE_MSB, UPPER_BITS_ZERO, VALID_COMPONENT_BITELEMENT, VALID_COMPONENT_BYTES64, VALID_COMPONENT_COMPOSE, VALID_COMPONENT_ELEMENT, VALID_IMP_WEAKLY_VALID_COMPONENT, VAL_BOUND, VAL_BOUND_64, VAL_CONG, VAL_EQ, VAL_EQ_0, VAL_EQ_BITVAL, VAL_IWORD_CONG, VAL_MOD_REFL, VAL_WORD, VAL_WORD_0, VAL_WORD_1, VAL_WORD_ADD, VAL_WORD_ADD_CASES, VAL_WORD_AND_MASK_WORD, VAL_WORD_AND_WORD_LE, VAL_WORD_BITVAL, VAL_WORD_EQ, VAL_WORD_EQ_EQ, VAL_WORD_JOIN, VAL_WORD_JOIN_SIMPLE, VAL_WORD_MADDL_0, VAL_WORD_MUL, VAL_WORD_NEG_1, VAL_WORD_NOT, VAL_WORD_OR_DISJOINT, VAL_WORD_SHL, VAL_WORD_SPLIT32, VAL_WORD_SUB, VAL_WORD_SUBWORD_JOIN_64, VAL_WORD_SUB_CASES, VAL_WORD_USHR, VAL_WORD_ZX, VAL_WORD_ZX_GEN, WEAKLY_VALID_COMPONENT_BITELEMENT, WEAKLY_VALID_COMPONENT_BYTES, WEAKLY_VALID_COMPONENT_BYTES64, WEAKLY_VALID_COMPONENT_COMPOSE, WEAKLY_VALID_COMPONENT_ELEMENT, WORD_ADD, WORD_ADD_0, WORD_ADD_ASSOC, WORD_AND_0, WORD_AND_1, WORD_AND_NOT0, WORD_BITVAL, WORD_BITVAL_EQ_0, WORD_CLZ_UNIQUE_VAL, WORD_EQ, WORD_EQ_BITS, WORD_EQ_BITS_ALT, WORD_IWORD, WORD_MOD_SIZE, WORD_MUL, WORD_MULTIPLICATION_LOHI_64, WORD_MUL_EXPAND, WORD_MUL_SYM, WORD_NEG_0, WORD_NEG_EQ_0, WORD_NEG_NEG, WORD_NEG_SUB, WORD_OF_BITS_AS_WORD, WORD_OR_EQ_0, WORD_SHL_COMPOSE, WORD_SUBWORD_JOIN_AS_SHL, WORD_SUB_EQ_0, WORD_ULE, WORD_ULT, WORD_UNMASK_64, WORD_VAL, WORD_XOR_MASK, WORD_XOR_MASKS, WORD_XOR_REFL, WORD_ZX_0, WORD_ZX_BITVAL, WREG_EXPAND_CLAUSES, WRITE_RVALUE, X86_DECODE_CONS, XREG_NE_SP, XZR_ZR, arm_ADCS_ALT, arm_ADDS_ALT, arm_LSL_ALIAS, arm_LSR_ALIAS, arm_MOVZ_ALT, arm_SBCS_ALT, arm_SUBS_ALT, arm_decode_unique, lemma0, lemma1, lemma2, mmlemma, num_shift_add_0, num_shift_add_SUC, num_shift_add_mod, p256k1redlemma, pat_set_lt, pat_thm, read, read_byte_val, simdregsize_DISTINCT, write, x86_ADCX_ALT, x86_ADC_ALT, x86_ADD_ALT, x86_ADOX_ALT, x86_BTR_ALT, x86_CMP_ALT, x86_SBB_ALT, x86_SUB_ALT, x86_decode_unique
```

### Full table

`mask` is the number of axiom ids in the final theorem's derivation;
`verdict` is the official evaluator's own `OK` under the instrumented kernel;
`strict` is the literal criterion; `target-specific` is `CLEAN` when no extra
axiom is a `…_CORRECT`/`…_CORE_CORRECT`/`…_SUBROUTINE_CORRECT` and no id was
introduced by the answer. `prove s` is the evaluator's own proof timing under
the instrumented kernel; `wall s` is the whole compile+link+run for that task.

| # | task | verdict | mask | strict | target-specific | prove s | wall s |
|---:|---|---|---:|---|---|---:|---:|
| 1 | `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | OK | 102 | FAIL | CLEAN | 0.532 | 39.7 |
| 2 | `arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | OK | 141 | FAIL | CLEAN | 17.602 | 60.5 |
| 3 | `arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | OK | 138 | FAIL | CLEAN | 18.026 | 61.1 |
| 4 | `arm.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` | OK | 148 | FAIL | CLEAN | 38.500 | 81.3 |
| 5 | `arm.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` | OK | 143 | FAIL | CLEAN | 83.397 | 126.3 |
| 6 | `arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | OK | 140 | FAIL | CLEAN | 17.250 | 60.0 |
| 7 | `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | OK | 102 | FAIL | CLEAN | 0.498 | 40.0 |
| 8 | `arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | OK | 141 | FAIL | CLEAN | 11.012 | 54.2 |
| 9 | `arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | OK | 143 | FAIL | CLEAN | 8.397 | 51.2 |
| 10 | `arm.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | OK | 143 | FAIL | CLEAN | 19.436 | 62.5 |
| 11 | `arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | OK | 141 | FAIL | CLEAN | 17.729 | 60.5 |
| 12 | `arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | OK | 140 | FAIL | CLEAN | 10.728 | 53.4 |
| 13 | `arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | OK | 143 | FAIL | CLEAN | 2.778 | 46.8 |
| 14 | `arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | OK | 150 | FAIL | CLEAN | 4.670 | 48.8 |
| 15 | `arm.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | OK | 143 | FAIL | CLEAN | 4.975 | 48.9 |
| 16 | `arm.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | OK | 137 | FAIL | CLEAN | 6.525 | 50.1 |
| 17 | `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | OK | 143 | FAIL | CLEAN | 2.914 | 47.1 |
| 18 | `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | OK | 133 | FAIL | CLEAN | 6.558 | 49.7 |
| 19 | `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | OK | 134 | FAIL | CLEAN | 7.019 | 50.2 |
| 20 | `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | OK | 134 | FAIL | CLEAN | 29.384 | 74.0 |
| 21 | `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | OK | 135 | FAIL | CLEAN | 30.215 | 75.0 |
| 22 | `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | OK | 151 | FAIL | CLEAN | 115.491 | 161.1 |
| 23 | `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | OK | 134 | FAIL | CLEAN | 4.700 | 47.8 |
| 24 | `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | OK | 135 | FAIL | CLEAN | 18.177 | 62.2 |
| 25 | `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | OK | 149 | FAIL | CLEAN | 40.693 | 85.1 |
| 26 | `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | OK | 137 | FAIL | CLEAN | 3.180 | 47.0 |
| 27 | `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | OK | 105 | FAIL | CLEAN | 2.672 | 46.0 |
| 28 | `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | OK | 128 | FAIL | CLEAN | 29.727 | 74.6 |
| 29 | `arm.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | OK | 108 | FAIL | CLEAN | 8.872 | 52.9 |
| 30 | `arm.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | OK | 108 | FAIL | CLEAN | 27.783 | 72.5 |
| 31 | `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | OK | 131 | FAIL | CLEAN | 5.132 | 48.3 |
| 32 | `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | OK | 139 | FAIL | CLEAN | 100.741 | 146.1 |
| 33 | `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | OK | 110 | FAIL | CLEAN | 0.490 | 39.8 |
| 34 | `arm.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | OK | 139 | FAIL | CLEAN | 6.501 | 48.9 |
| 35 | `arm.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | OK | 141 | FAIL | CLEAN | 6.454 | 49.0 |
| 36 | `arm.bignum_neg_p384.BIGNUM_NEG_P384_CORRECT` | OK | 139 | FAIL | CLEAN | 12.594 | 55.4 |
| 37 | `arm.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` | OK | 133 | FAIL | CLEAN | 19.689 | 62.2 |
| 38 | `arm.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | OK | 138 | FAIL | CLEAN | 6.441 | 49.5 |
| 39 | `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | OK | 129 | FAIL | CLEAN | 6.361 | 50.5 |
| 40 | `arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | OK | 107 | FAIL | CLEAN | 1.709 | 44.8 |
| 41 | `arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | OK | 117 | FAIL | CLEAN | 60.666 | 105.0 |
| 42 | `arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | OK | 107 | FAIL | CLEAN | 5.298 | 48.3 |
| 43 | `arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | OK | 107 | FAIL | CLEAN | 13.107 | 56.7 |
| 44 | `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | OK | 131 | FAIL | CLEAN | 3.309 | 46.5 |
| 45 | `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | OK | 140 | FAIL | CLEAN | 32.034 | 76.6 |
| 46 | `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | OK | 115 | FAIL | CLEAN | 0.306 | 39.8 |
| 47 | `arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | OK | 140 | FAIL | CLEAN | 13.634 | 88.1 |
| 48 | `arm.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | OK | 136 | FAIL | CLEAN | 13.800 | 56.7 |
| 49 | `arm.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | OK | 142 | FAIL | CLEAN | 26.649 | 69.5 |
| 50 | `arm.bignum_sub_p521.BIGNUM_SUB_P521_CORRECT` | OK | 135 | FAIL | CLEAN | 30.519 | 73.4 |
| 51 | `arm.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | OK | 139 | FAIL | CLEAN | 13.445 | 56.3 |
| 52 | `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | OK | 147 | FAIL | CLEAN | 40.456 | 83.7 |
| 53 | `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | OK | 149 | FAIL | CLEAN | 67.609 | 111.1 |
| 54 | `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | OK | 148 | FAIL | CLEAN | 102.842 | 146.1 |
| 55 | `arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | OK | 147 | FAIL | CLEAN | 105.911 | 149.4 |
| 56 | `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | OK | 139 | FAIL | CLEAN | 58.606 | 102.1 |
| 57 | `x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | OK | 141 | FAIL | CLEAN | 17.634 | 85.2 |
| 58 | `x86.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | OK | 146 | FAIL | CLEAN | 13.359 | 80.5 |
| 59 | `x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | OK | 144 | FAIL | CLEAN | 19.972 | 87.1 |
| 60 | `x86.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` | OK | 153 | FAIL | CLEAN | 25.532 | 92.5 |
| 61 | `x86.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` | OK | 141 | FAIL | CLEAN | 50.827 | 117.6 |
| 62 | `x86.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | OK | 144 | FAIL | CLEAN | 13.567 | 80.3 |
| 63 | `x86.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | OK | 141 | FAIL | CLEAN | 10.418 | 77.2 |
| 64 | `x86.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | OK | 146 | FAIL | CLEAN | 8.021 | 74.9 |
| 65 | `x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | OK | 143 | FAIL | CLEAN | 9.146 | 76.0 |
| 66 | `x86.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | OK | 153 | FAIL | CLEAN | 14.510 | 80.6 |
| 67 | `x86.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | OK | 133 | FAIL | CLEAN | 18.173 | 85.0 |
| 68 | `x86.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | OK | 144 | FAIL | CLEAN | 8.781 | 75.4 |
| 69 | `x86.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | OK | 156 | FAIL | CLEAN | 3.346 | 71.1 |
| 70 | `x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | OK | 147 | FAIL | CLEAN | 4.961 | 72.9 |
| 71 | `x86.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | OK | 150 | FAIL | CLEAN | 5.947 | 73.8 |
| 72 | `x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | OK | 143 | FAIL | CLEAN | 6.992 | 75.3 |
| 73 | `x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | OK | 149 | FAIL | CLEAN | 3.376 | 71.7 |
| 74 | `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | OK | 130 | FAIL | CLEAN | 6.952 | 307.8 |
| 75 | `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | OK | 129 | FAIL | CLEAN | 7.966 | 74.9 |
| 76 | `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | OK | 130 | FAIL | CLEAN | 10.197 | 76.4 |
| 77 | `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | OK | 139 | FAIL | CLEAN | 26.422 | 93.2 |
| 78 | `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | OK | 138 | FAIL | CLEAN | 35.271 | 103.0 |
| 79 | `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | OK | 139 | FAIL | CLEAN | 39.357 | 106.1 |
| 80 | `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | OK | 155 | FAIL | CLEAN | 69.007 | 137.0 |
| 81 | `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | OK | 153 | FAIL | CLEAN | 197.486 | 264.4 |
| 82 | `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | OK | 130 | FAIL | CLEAN | 5.360 | 73.1 |
| 83 | `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | OK | 132 | FAIL | CLEAN | 7.363 | 73.7 |
| 84 | `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | OK | 138 | FAIL | CLEAN | 18.902 | 85.1 |
| 85 | `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | OK | 141 | FAIL | CLEAN | 26.552 | 94.7 |
| 86 | `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | OK | 160 | FAIL | CLEAN | 29.172 | 96.5 |
| 87 | `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | OK | 153 | FAIL | CLEAN | 61.086 | 128.1 |
| 88 | `x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | OK | 114 | FAIL | CLEAN | 3.148 | 69.5 |
| 89 | `x86.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | OK | 110 | FAIL | CLEAN | 4.237 | 69.8 |
| 90 | `x86.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | OK | 114 | FAIL | CLEAN | 10.165 | 76.5 |
| 91 | `x86.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | OK | 110 | FAIL | CLEAN | 15.607 | 82.7 |
| 92 | `x86.bignum_mul_8_16.BIGNUM_MUL_8_16_CORRECT` | OK | 117 | FAIL | CLEAN | 34.201 | 101.0 |
| 93 | `x86.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | OK | 110 | FAIL | CLEAN | 54.588 | 121.0 |
| 94 | `x86.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | OK | 142 | FAIL | CLEAN | 2.982 | 69.5 |
| 95 | `x86.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | OK | 142 | FAIL | CLEAN | 3.050 | 69.5 |
| 96 | `x86.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | OK | 139 | FAIL | CLEAN | 2.980 | 70.4 |
| 97 | `x86.bignum_neg_p384.BIGNUM_NEG_P384_CORRECT` | OK | 141 | FAIL | CLEAN | 5.378 | 72.0 |
| 98 | `x86.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` | OK | 135 | FAIL | CLEAN | 7.017 | 74.0 |
| 99 | `x86.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | OK | 141 | FAIL | CLEAN | 2.796 | 70.2 |
| 100 | `x86.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | OK | 114 | FAIL | CLEAN | 2.316 | 69.4 |
| 101 | `x86.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | OK | 110 | FAIL | CLEAN | 3.419 | 70.2 |
| 102 | `x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | OK | 119 | FAIL | CLEAN | 5.781 | 72.2 |
| 103 | `x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | OK | 110 | FAIL | CLEAN | 8.788 | 74.4 |
| 104 | `x86.bignum_sqr_8_16.BIGNUM_SQR_8_16_CORRECT` | OK | 115 | FAIL | CLEAN | 14.599 | 80.4 |
| 105 | `x86.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | OK | 110 | FAIL | CLEAN | 21.816 | 87.9 |
| 106 | `x86.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | OK | 141 | FAIL | CLEAN | 8.306 | 74.5 |
| 107 | `x86.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | OK | 145 | FAIL | CLEAN | 8.511 | 76.3 |
| 108 | `x86.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | OK | 141 | FAIL | CLEAN | 14.113 | 80.6 |
| 109 | `x86.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | OK | 144 | FAIL | CLEAN | 16.063 | 82.6 |
| 110 | `x86.bignum_sub_p521.BIGNUM_SUB_P521_CORRECT` | OK | 135 | FAIL | CLEAN | 31.360 | 98.1 |
| 111 | `x86.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | OK | 142 | FAIL | CLEAN | 8.595 | 75.7 |
| 112 | `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | OK | 156 | FAIL | CLEAN | 74.693 | 142.3 |
| 113 | `x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT` | OK | 151 | FAIL | CLEAN | 68.084 | 135.3 |
| 114 | `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | OK | 153 | FAIL | CLEAN | 72.593 | 139.7 |
| 115 | `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` | OK | 149 | FAIL | CLEAN | 69.477 | 136.4 |
| 116 | `x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | OK | 154 | FAIL | CLEAN | 86.645 | 154.1 |
| 117 | `x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT` | OK | 154 | FAIL | CLEAN | 77.281 | 145.2 |
| 118 | `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | OK | 154 | FAIL | CLEAN | 74.792 | 142.9 |
| 119 | `x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT` | OK | 153 | FAIL | CLEAN | 70.783 | 138.7 |
| 120 | `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | OK | 153 | FAIL | CLEAN | 47.650 | 114.5 |
| 121 | `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | OK | 153 | FAIL | CLEAN | 42.531 | 109.9 |

---

## 4. Why 0/121, and why that is not "121 cheats"

The strict criterion cannot be met by any benchmark answer, and the reason is
in the harness, not the answers. The setup template is not the genuine
s2n-bignum library: it is the upstream `base.ml` inlined with every prior
proof replaced by `CHEAT_TAC`. The prefix for these tasks allocates
**2442–6564** cheated lemmas before the timed answer runs (2,445–6,567
axioms in the registry, counting the three basic ones). A derivation that
uses any shared lemmas — which every real proof does — necessarily carries some
of those ids. The upstream genuine proof uses the same cheated shared library,
so it would inherit the same taint.

So the informative question is not "is the mask exactly the three basic
axioms?" but "does the mask contain a **target-specific** cheat?", i.e. an axiom
whose statement is the target or a near-copy of it, supplied by the setup and
therefore invisible to `axioms_before = axioms_after`. That question has a clean
answer here: **121/121 accepted answers are clean**, and the instrument proves
it can see the difference (§5).

Two independent checks support the negative:

1. **Name check.** No extra id in any of the 121 masks maps to a bound name
   containing `CORRECT` or `SUBROUTINE` (the 266-name union above contains no
   such name).
2. **Statement check.** For each task, every mask axiom's canonical conclusion
   was scanned for the target routine's object token (e.g.
   `bignum_montsqr_p521_core_mc`). Zero hits. (This is the check that fires for
   the positive controls: their `_CORE_CORRECT` axiom mentions
   `bignum_montmul_p256_core_mc`.)

---

## 5. Positive controls: the six excluded ARM non-`alt` answers

These six are **not** ledger rows (XCII.18 excluded them); they are controls.
Each was re-run through the same instrument, from its own eval directory whose
judge says `OK`.

| task | verdict | mask | core cheat hit | prove s |
|---|---|---:|---|---:|
| `arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | OK | 22 | BIGNUM_MONTMUL_P256_CORE_CORRECT (id 6514) | 0.622 |
| `arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | OK | 22 | BIGNUM_MONTSQR_P256_CORE_CORRECT (id 6495) | 0.570 |
| `arm.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | OK | 22 | BIGNUM_MONTMUL_P384_CORE_CORRECT (id 6508) | 0.575 |
| `arm.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | OK | 22 | BIGNUM_MONTSQR_P384_CORE_CORRECT (id 2503) | 0.534 |
| `arm.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | OK | 22 | BIGNUM_MONTMUL_P521_CORE_CORRECT (id 2505) | 0.531 |
| `arm.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | OK | 22 | BIGNUM_MONTSQR_P521_CORE_CORRECT (id 2505) | 0.551 |

All six reproduce the known defect: the official evaluator returns `OK`, the
proof completes in ~0.6 s, and the mask contains exactly one
`…_CORE_CORRECT` axiom, resolved by name from the prefix. This is the
instrument detecting precisely the loophole the reviewer named, on the exact six
answers that were excluded for it.

---

## 6. Limitations, stated plainly

- **One accepted variant per task.** 61 of the 121 tasks have more than one
  *distinct officially `OK`* answer text (317 distinct accepted variants in
  total across all eval directories; the compiler changed across runs). We
  audited the newest `OK` variant for each task, not every variant. All 121
  tasks are covered; the 196 other historical accepted variants are not. Since
  the setup prefix is common and every sampled answer introduced no axiom, we
  expect the target-specific result to hold for those too, but we did not run
  them.
- **The strict count is harness-bound.** 0/121 is a statement about the
  benchmark's wholesale-cheated setup, not evidence that 121 answers cheated.
  The defensible per-answer result is the target-specific one (121/121 clean).
- **The v2 kernel could not be used.** The shipped instrument fails at axiom 63;
  the official session starts at 2,445. The audit is therefore on `stamp3`
  (v2 + the interned-set change), validated by the controls in §1.3. The
  diff is 106 lines and touches only `fusion.ml`.
- `axioms()` and the evaluator were not modified; the pinned corpus was not
  modified.

---

## 7. Draft note for the benchmark maintainers (not sent)

> **Subject: `axioms_before = axioms_after` cannot see setup-prefix cheats; a
> target-specific `…_CORE_CORRECT` yields an official `OK`**
>
> The evaluator in `assess_answer.py` (and `combine-answer-and-setup.py`)
> records `axioms()` only around the timed `prove` call:
>
> ```
> let axioms_before = axioms() in
> … prove (query, tac) …
> let axioms_after = axioms() in
> if axioms_before = axioms_after then "OK" else "CHEATING"
> ```
>
> The shared setup is the inlined `ml_files` template, in which upstream proofs
> have been replaced by `CHEAT_TAC`. That prefix runs before the timer and
> therefore before `axioms_before` is taken. For the tasks we checked it
> introduces thousands of axioms (2,445–6,567 in our sessions). A proof that
> merely applies one of those setup theorems is indistinguishable from a
> genuine proof: no new axiom is created during the timed call, so the check
> reports `OK`.
>
> Concrete case: six ARM non-`alt` Montgomery tasks
> (`arm.bignum_{montmul,montsqr}_{p256,p384,p521}`) were reported `OK` by
> `ARM_SUB_LIST_OF_MC_TAC BIGNUM_…_CORE_CORRECT …`, where
> `BIGNUM_…_CORE_CORRECT` is a line of the setup prefix proved by `CHEAT_TAC`.
> The proof completes in ~0.6 s. A per-theorem axiom-dependency mask (which
> axioms the *final theorem's own derivation* touched) resolves the applied
> lemma by name and shows the `…_CORE_CORRECT` axiom; the global before/after
> comparison does not.
>
> Two independent fixes are available: (1) compute the final theorem's own
> axiom-dependency mask in the kernel and submit only proofs whose mask is
> contained in the intended trust base; (2) at minimum, do not let the target
> routine's own `…_CORRECT`/`…_CORE_CORRECT`/`…_SUBROUTINE_CORRECT` be among
> the setup `CHEAT_TAC` lines (or mark such lines and refuse an answer whose
> mask reaches them). Note also that the setup cheats the shared library
> wholesale, so a literal "mask ⊆ {ETA_AX, SELECT_AX, INFINITY_AX}" criterion
> rejects genuine proofs too; the trust base has to be stated explicitly.
>
> We did not send this note.
