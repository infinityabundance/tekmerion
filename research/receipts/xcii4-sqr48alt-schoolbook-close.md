# TCII.4 — `arm.bignum_sqr_4_8_alt` closed end to end: structural gate, column-sum route, official `OK`

- **Date:** 2026-12-01
- **Branch:** `staging`, base commit `25f1dd1` (working tree modified, not committed)
- **Task:** `arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` (op `sqr`, family `4_8_alt`)
- **Result:** the object is **officially `OK`** under the unmodified evaluator with the
  original problem statement. The operation-based refusal was replaced by a predicate
  over the decoded instruction relations; a schoolbook object routes to the unsigned
  column-sum close, a Karatsuba object is still refused by structure.
- **No new HOL lemma was needed.** The 64x64 `mul`/`umulh` lift that the close consumes
  is produced by the simulation's accumulator arithmetic and consumed by
  `DECARRY_RULE` + `REAL_ARITH_TAC` (the upstream human tail). `tools/bridge_mul.ml`
  was not modified.

## 1. The object: actual instruction shape

Read from `.bench/s2n-bignum/arm/fastmul/bignum_sqr_4_8_alt.S` (128 lines) and
`arm/proofs/bignum_sqr_4_8_alt.ml` (117 lines). `llvm-objdump -d --no-show-raw-insn`
mnemonic counts, verbatim:

```
     13 adcs
     10 umulh
     10 mul
      5 adds
      4 stp
      4 adc
      2 ldp
      1 ret
      1 cset
```

Zero `umull` and zero `, lsl` operand shifts (`grep -cE 'umull|, lsl'` returned `0`).
The single `cset` (`cset x7, hs`) materialises the carry out of the doubling chain; it is
not a subtract/sign correction.

The upstream proof's accumulation boundary is one simulation block and the standard
arithmetic tail (`arm/proofs/bignum_sqr_4_8_alt.ml`):

```
  ARM_ACCSTEPS_TAC BIGNUM_SQR_4_8_ALT_EXEC (1--49) (1--49) THEN
  ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
  CONV_TAC(LAND_CONV BIGNUM_EXPAND_CONV) THEN ASM_REWRITE_TAC[] THEN
  RULE_ASSUM_TAC(REWRITE_RULE[GSYM WORD_BITVAL; COND_SWAP]) THEN
  EXPAND_TAC "a" THEN REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN
  ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
  DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN REAL_ARITH_TAC);;
```

By contrast the sibling `bignum_sqr_4_8` is Karatsuba (`umull` ×18, `sbcs`/`subs`/`sbc`,
`csetm`, `eor`, `lsl #33` operand accumulates). It stays outside the route.

## 2. The structural predicate (`src/tools/shape.rs`)

`classify_mul(&[derive::Step]) -> MulClass` inspects **only the decoded instruction
relations** — mnemonics and operands. It returns `MulClass::Schoolbook` when the slice
has at least one 64x64 `mul`/`umulh`, accumulates only with `adds`/`adcs`/`adc`, permits
`cset`, loads/stores and `ret`, and contains none of:

- a widening/fused/signed partial product (`umull`, `smull`, `smulh`, `madd`, ...) →
  `widen-multiply`;
- a shifted-register operand (`lsl`/`lsr`/`asr`/`ror` as an operand) → `shifted-accumulate`;
- a subtract-with-borrow (`subs`/`sbcs`/`sbc`) → `borrow-chain`;
- a sign/conditional correction (`csetm`/`csel`/`csinc`/`csinv`/`csneg`) →
  `sign-or-select-correction`;
- `eor` → `sign-extraction`.

Any other arithmetic mnemonic → `non-schoolbook-instruction`; a slice with no partial
product → `no-partial-product`. No name, path or operation spelling participates.

Relation-driven tests:

- `src/tools/shape.rs::tests::schoolbook_slice_is_classified_schoolbook`
- `src/tools/shape.rs::tests::one_flipped_relation_flips_the_schoolbook_verdict` — starts
  from one schoolbook slice and flips exactly one relation in five ways (`mul`→`umull`,
  insert `sbcs`, append `lsl #33` to an accumulate operand, `cset`→`csetm`, drop all
  partial products); each flip changes the verdict to the named `Other` reason.
- `tests/structure_dispatch.rs::schoolbook_square_is_recognised_by_its_decoded_relations`
  — decodes the real `.o` files: `bignum_sqr_4_8_alt` is `Schoolbook`, `bignum_sqr_4_8`
  is a named `Other`.
- `tests/structure_dispatch.rs::the_schoolbook_square_routes_and_the_karatsuba_square_refuses`
  — `build_arm` on the alt emits a tactic calling `TEKMERION_ARM_ACCSTEPS_TAC` +
  `REAL_ARITH_TAC` + `EXPAND_TAC "a"`; on the Karatsuba object it returns an error
  containing `not schoolbook-shaped`.

The gate is no longer `if matches!(op, "sqr" | "mul")`; it calls `shape::classify_mul`
for both operations and refuses with the computed structural class. A schoolbook
**product** (`mul`) is refused with `reason=no-product-close-for-mul class=Schoolbook`
because only the square close is measured. `bignum_sqr_4_8` and `bignum_mul_4_8` are
refused as `class=widen-multiply`.

## 3. Routing and the close (`src/tools/emit.rs`)

For a schoolbook square:

1. **Preamble fix.** `preamble` now sizes each input's `BIGNUM_DIGITIZE_TAC` read by that
   input's own digit count (`inp.digits`), not the result width. For `sqr_4_8_alt` this is
   `read (memory :> bytes (x,8 * 4))`; previously it used the result width `8 * 8`. For
   add/sub/neg/double/triple/half the two coincide, so the shipped answers are byte
   identical (`tools_emit::arm_answers_are_byte_identical` passes).
2. **Accumulator set.** The partial-product steps must be marked accumulating, or the
   64x64 lift never reaches `DECARRY`. `schoolbook_accumulate` returns
   `derive_accumulate(steps) ∪ {mul, umulh indices}`; the emitted set is
   `[2;3;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;31;32;33;34;35;36;37;38;39;40;41;42;43;44;45]`.
   (The plain `derive_accumulate` set, add/sub only, does **not** close — measured: the
   goal keeps `&(val sum_s33)…` and `REAL_ARITH` reports `linear_ineqs: no contradiction`.)
3. **Tail.** `sqr_post_text(operand)` emits the upstream arithmetic tail verbatim, with
   the operand variable substituted:
   `EXPAND_TAC "a"`, `REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES]`,
   `ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE)`, then
   `REAL_ARITH_TAC`. No limb count, radix or task name is baked in.

The emitted answer's tactic (verbatim, from the evaluated `answer.txt`; the surrounding
`inlined_answer` wrapper and library text are omitted):

```
(MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `a:num`; `pc:num`] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
BIGNUM_DIGITIZE_TAC "a_" `read (memory :> bytes (x,8 * 4)) s0` THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_SQR_4_8_ALT_EXEC [2;3;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;31;32;33;34;35;36;37;38;39;40;41;42;43;44;45] (1--49) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
CONV_TAC(LAND_CONV BIGNUM_EXPAND_CONV) THEN ASM_REWRITE_TAC[] THEN
RULE_ASSUM_TAC(REWRITE_RULE[GSYM WORD_BITVAL; COND_SWAP]) THEN
EXPAND_TAC "a" THEN REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN
ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN REAL_ARITH_TAC) g
```

The re-emitted answer is byte identical to the evaluated one:
`cc9ce3ae638885014de06250a341edfcddd3b802e61e66a0c3a9a5d870f584e9` (both files).

### Why no new lemma

The squaring is `a * a`; the cross terms are symmetric, but the object never materialises
them as a doubled product — it computes each heterogeneous product once, doubles the whole
`[u6…u1]` window (`adds/adcs` self-adds), and adds the four homogeneous squares
`a_i * a_i` last. The `DECARRY_RULE` sweep of the accumulator equations therefore sees
each partial product exactly once (no double count of the diagonal) and produces the
64x64 lift `&2^64 * &(val hi) + &(val lo) = &(val a_i) * &(val a_j)`. `REAL_ARITH_TAC`
then proves the weighted-sum identity against the expanded `a EXP 2`. `MUL_PARTIAL_LIFT`
is a reusable statement of that lift but the close does not reference it; no
`tools/bridge_mul.ml` edit was required.

## 4. Official evaluator (unmodified)

The problem statement, setup and evaluator were not edited. The task was retrieved from
the pinned corpus and the answer emitted with the repo's `emit` (not `emit_x86`):

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir xcii4-work \
      --name arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT
$ /mnt/1tb_kingston/Tekmerion/target/debug/emit \
      --task arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT \
      --mode answer \
      --out xcii4-work/arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT/answer.txt
wrote .../answer.txt mode=answer task=arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT accumulate=[2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45] bytes=379797
$ python3 combine-answer-and-setup.py xcii4-work 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT: syntactic check PASSED
eval-20261201_233017
$ bash run-answers.sh eval-20261201_233017 1
...: Compiling
...: Running
$ python3 collect-verdicts.py eval-20261201_233017 xcii4-verdicts.csv
```

Verdict artefacts, verbatim:

- judge file (`eval-20261201_233017/…judge.txt`): `OK` (2 bytes, `xxd`: `4f4b`)
- `run.errlog`: 0 lines
- `run.outlog` final line:
  `PROFILE arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT 1.680 OK`
- `xcii4-verdicts.csv`:

```
Problem,Verdict
arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT,OK
--,
SUMMARY,
OK,1
```

The runner's cap line (one `ocamlopt.byte` build + run, under the 12 GB cap):

```
cap.sh: group=1197637 rc=0 sampled_group_peak_rss_kb=841652 max_process_vmhwm_kb=825236
```

`free -g` before the run: `total 125, used 35, free 81, available 90` (GB).

## 5. Negative results and scope (stated plainly)

- **Karatsuba is still refused.** `bignum_sqr_4_8` → `class=widen-multiply`;
  `bignum_mul_4_8` → `class=widen-multiply`. The two named gaps (32x32 `umull` lift, signed
  Karatsuba middle term) remain in the refusal text. Nothing here claims that capability.
- **Schoolbook product (`mul`) is not wired.** `bignum_mul_4_8_alt` is recognised
  `class=Schoolbook` but refused `reason=no-product-close-for-mul class=Schoolbook`; its
  close was not measured, so no answer is emitted.
- **`bignum_sqr_6_12_alt` now routes** (also schoolbook) and `emit` produces an answer for
  it, but it was **not** run through the official evaluator here. This is the intended
  consequence of a relation-driven predicate (not a per-task special case); the only
  officially measured result in this receipt is `4_8_alt`.
- The plain `derive_accumulate` accumulator set does not close a schoolbook square; the
  augmented set is required (measured, not assumed).

## 6. Files changed (SHA-256) and contract

```
23ee53a75d10492c0b7fc79c6e11f097f33a09b95b0f45a5d380441dff54c08b  src/tools/shape.rs
f7c9bb360edfb7e4ca655aea4107b942e9d107e038258498288ac30ae8d5189d  src/tools/emit.rs
07f23ce75dc35dcb101192e2a47d0fc62806fce5d6075b8265a17c21ab27fab6  tests/structure_dispatch.rs
```

`tests/ix89/structure_routing_contract.sh` was **not** changed: it greps `^REFUSED by
structure`, which the new refusals keep, and its registered task list is the six doubling
tasks, none of whose messages changed. Run against that set it prints `ROUTE_CONTRACT_OK`
(exit 0). Run with no arguments it prints its usage and exits 2, as before.

## 7. Required commands (verbatim result lines)

```
$ free -g                      # total 125 used 35 free 81 available 90
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
$ tools/cap.sh 12G -- cargo clippy --offline --lib --tests -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.02s
$ tools/cap.sh 12G -- cargo test --offline --lib
test result: ok. 209 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
$ tools/cap.sh 12G -- cargo test --offline --test tools_emit
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
$ tools/cap.sh 12G -- cargo test --offline --test tools_guard
test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
$ tools/cap.sh 12G -- cargo test --offline --test tools_derive
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
$ tools/cap.sh 12G -- cargo test --offline --test structure_dispatch
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.55s
$ tools/cap.sh 12G -- cargo test --offline --test axis_a_ledger
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
$ bash tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
      --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
ROUTE_CONTRACT_OK   # exit 0
```

All cap lines reported `rc=0`; the largest observed group peak was
`sampled_group_peak_rss_kb=4681464` (test harness linking), well under the cap. One scratch
HOL probe (`.bench/xcii4/`, git-ignored) closed the object in `PROBE_OK … seconds=2.000`;
the official measured time is the `1.680` above.
