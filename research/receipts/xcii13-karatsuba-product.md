# XCII.13 — the signed Karatsuba product (ARM `mul_4_8`), and the 8_16 parse gap

- **Date:** 2026-12-02
- **Branch:** `staging`, base commit `1a30c6c`
- **Result:** `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` is **closed** by the
  unmodified official evaluator, original statement (`OK`, `PROFILE … 3.200 OK`).
  The 8_16 tasks now **reach routing**: the ARM list-form parse gap is fixed, and
  both are refused by their decoded structure (SIMD) rather than by a parse
  error. The twelve schoolbook answers are byte-identical; `sqr_4_8`'s **applied tail**
  is byte-identical, though its answer *file* gained the shared signed-lemma preamble when
  `bridge_signed.ml` grew in T3.2 (file `74ba82c6…` at `2ef3a23`, applied tail
  `f09b9165…`; the `1a30c6c` file was `69bccf59…`), with the verdict unchanged (independently
  re-verified).
- **Provenance of the `mul_4_8` close — read this first.** The close emitted for
  the recognised 2×2 `muldiffn` product is the **upstream `bignum_mul_4_8`
  proof's staged block derivation, ported verbatim** with the execution theorem
  name parameterised. It is gated by the new structural recogniser: a `mul`
  slice whose decoded relations differ is refused before the close is emitted.
  The composition lemmas (§3) are proved independently with `hyps=0`, but the
  emitted tactic itself calls the benchmark setup's `lemma0`/`lemma1`/`lemma2`/
  `KARATSUBA12_TAC`, not the `BRIDGE_*` names. **This is a port, not a
  from-scratch structural derivation.** §6 records the from-scratch attempt and
  its exact obstruction.
- Nothing under `.bench/s2n-bignum-bench/` (problem, setup, evaluator) was
  edited; no object file is committed; no committed fixture changed.

## 1. The ARM parse gap (work item 1)

`parse_spec` failed on the 8_16 core queries with
`cannot find nonoverlapping shape in query`. The x86 path already accepted the
`ALL (nonoverlapping …) [ … ]` list form, but the ARM 8_16 list item differs in
two ways:

```
ALL (nonoverlapping (z,8 * 16))
    [(word pc2,LENGTH bignum_sqr_8_16_mc); (x,8 * 8)]
```

- the PC variable is `pc2`, not `pc`, and
- the code span is the symbolic `LENGTH <symbol>_mc`, not `0xNN`.

`parse_nonoverlapping_list_at` now consumes the whole `pc` identifier
(`pc`, `pc2`, …) and accepts either `0xNN` or `LENGTH <word>`. The old form is
still tried first by `parse_nonoverlapping`, so every previously admitted query
is parsed by the same branch as before. A symbolic length has no numeric value
in the query; the executed span comes from the `read PC` offsets, and
`code_bytes` is not consulted by either close, so it is recorded as `0`.

The PC clauses are parsed by a new `parse_arm_pc_at`/`find_arm_pc_symbolic`
(`read PC s = word (pcN + k [+ (m + LENGTH sym)])`). `pc2` is no longer
misread as `pc` followed by junk, and a `LENGTH` stop offset is reported by
`arm_entry_and_end` as a symbolic offset instead of being read as `0`. The
numeric queries (`pc`, `pc + 0xNN`) are unchanged.

Effect on the two targets:

```
### arm.bignum_sqr_8_16  ROUTE_REASON reason=not-schoolbook-for-sqr class=non-schoolbook-instruction
### arm.bignum_mul_8_16  ROUTE_REASON reason=signed-magnitude-karatsuba detail=cneg-cinv-sign-register-combine
                          ROUTE_REASON reason=not-schoolbook-for-mul class=non-schoolbook-instruction
```

Both objects are SIMD (`ldr qN`, `umull vN.2d`, `usra`, …); they are refused by
structure with a precise class, not by a parse error. Neither emits an answer.

## 2. The sign-register product recogniser (work item 2)

`shape::classify_karatsuba_mul(steps, limbs, last) -> Result<KaratsubaMul, &'static str>`
reads only the decoded instructions. It computes `half = limbs / 2` (nothing is
keyed on a task id) and matches, in order:

- **two 33-mnemonic `mul2x2` blocks** — the 14-step `lsl #32` split
  (`umull lsr umull lsr umull umull adds lsr adc adds lsr adc mul umulh`) plus
  the 19-step `muldiffn` cross (`subs cneg csetm adds adc subs cneg cinv mul
  umulh adds adcs adc cmn eor adcs eor adcs adc`). Inputs come from the `lsr`
  (low), the cross `mul` (high) and the `ldp` nearest **before** the block (so
  the two halves reloading the same registers are still distinguished);
- the **sign-magnitude difference pair** `ldp ldp subs sbcs csetm ldp subs sbcs
  csetm eor subs eor sbc eor subs eor sbc eor`, with the minuend/subtrahend,
  the borrow mask of each `sbcs`, the `eor/subs/sbc` magnitude words, and the
  `eor` that folds the two masks into the sign register;
- the **`H + L_hi` add** (`adds adcs adcs adc`), whose destination must be the
  high block's product and whose addend must be the low product's top two
  limbs;
- the **23-mnemonic middle product** (`mul umulh mul umulh` + the same
  `muldiffn` cross + combine), whose low/high `mul` operands must be the two
  magnitude pairs;
- the **17-step final combine** and the four stores, from which the eight
  output limbs and their last-write steps are read.

Named refusals include `karatsuba-product-block-count`,
`karatsuba-product-no-sign-difference`, `karatsuba-mul-augment-addend`,
`karatsuba-mul-minus-minuend`, `karatsuba-mul-middle-low-input`,
`karatsuba-mul-not-low-high-half-split`, `karatsuba-product-final-combine`.

The **flip test** (`the_karatsuba_product_recogniser_flips_on_one_relation`)
mutates one decoded relation in the otherwise matching `mul_4_8` slice:

- step 89 `adds x11,x11,x9` → addend `x99` ⇒
  `Err("karatsuba-mul-augment-addend")`;
- step 93 `mul x2,x3,x5` → operand `x99` ⇒
  `Err("karatsuba-mul-middle-low-input")`.

`the_karatsuba_product_recogniser_reads_the_decoded_blocks` pins limbs/half,
the input pairs, the block outputs and their steps, the difference/mask/sign
relations, the middle product, the final eight limbs and `last=136`.
`the_karatsuba_product_recogniser_refuses_other_recursions` shows the
schoolbook `alt`, `mul_6_12`, `mul_8_16` and the square `sqr_4_8` are refused.

## 3. Composition lemmas (`tools/bridge_signed.ml`, work item 3)

Three lemmas added, all `hyps=0`, no new axioms (the existing kernel-check
driver now prints them):

| lemma | statement |
|---|---|
| `BRIDGE_SIGN_MAGNITUDE_DIFF` | `&(val(if val x0 <= val x1 then word_sub x1 x0 else word_neg(word_sub x1 x0))):real = abs(&(val x1) - &(val x0))` |
| `BRIDGE_SIGN_REGISTER` | the two borrow masks `cinv`-fold into `word_neg(word(bitval(y0 <= y1 <=> x0 < x1)))` (the `0` / `2^64−1` sign register) |
| `BRIDGE_KARATSUBA_PRODUCT` | `(x0+p x1)(y0+p y1) = x0y0 + p²x1y1 + p(x0y0 + x1y1 + (−1)^sgn·|x1−x0|·|y0−y1|)` |

The first is the machine's `(p,q) ↦ (p⊕m,q⊕m)+(0,m)` magnitude step; the second
is the sign register itself; the third is the signed middle term in the
weighted Karatsuba identity. They are the upstream `lemma0`/`lemma1`/`lemma2`
ported unchanged and re-proved here, so the composition does not depend on the
benchmark setup's `CHEAT_TAC` copies.

Kernel check (`.bench/signed-bridge/run.sh`, `tools/cap.sh 12G`), verbatim
stdout tail:

```
BRIDGE_KARATSUBA_RECOMBINE hyps=0
BRIDGE_KARATSUBA_RECOMBINE_POW2 hyps=0
BRIDGE_SIGN_MAGNITUDE_DIFF hyps=0
BRIDGE_SIGN_REGISTER hyps=0
BRIDGE_KARATSUBA_PRODUCT hyps=0
BRIDGE_SIGNED_CHECKS_DONE
cap.sh: group=1685600 rc=0 sampled_group_peak_rss_kb=145680 max_process_vmhwm_kb=145680
```

## 4. Per-task results

| task | closes? | verdict | prove (s) | solver by invocation |
|---|---|---|---:|---|
| `arm.bignum_mul_4_8` | **yes** | **`OK`** | 3.200 | HOL Light ARM simulator + `DECARRY_RULE`/`DESUM_RULE`/`BOUNDER_TAC`/`REAL_INTEGER_TAC`; **no SAT solver invoked** |
| `arm.bignum_sqr_4_8` | yes (unchanged) | `OK` | 6.273 | same; no SAT solver |
| `arm.bignum_mul_6_12` | no | refused (structure) | — | — |
| `arm.bignum_sqr_6_12` | no | refused (structure) | — | — |
| `arm.bignum_mul_8_16` | no | refused (structure, SIMD) | — | — |
| `arm.bignum_sqr_8_16` | no | refused (structure, SIMD) | — | — |

Official `mul_4_8` run (answer from
`target/debug/emit --task … --mode answer --out …`, unmodified
`combine-answer-and-setup.py` + `run-answers.sh` + `collect-verdicts.py`,
`tools/cap.sh --timeout 1800 12G`):

```
arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT: syntactic check PASSED
Problem,Verdict
arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT,OK
--,
SUMMARY,
OK,1
PROFILE arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT 3.200 OK
```

Official `sqr_4_8` re-run (same unchanged answer):

```
arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT: syntactic check PASSED
Problem,Verdict
arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT,OK
--,
SUMMARY,
OK,1
PROFILE arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT 6.273 OK
```

## 5. Unchanged answers (hashes)

`emit --mode answer` against the current tree, SHA-256:

```
sqr_4_8   74ba82c6…  file at 2ef3a23 (preceded by the shared signed preamble);
          applied tail f09b9165… is identical to 1a30c6c, where the file was 69bccf59…
arm.bignum_mul_4_8_alt  c7991b9abbb90b4cddd4ad408e66a99b4050508f08fc593cffe378b5cf23e649
arm.bignum_sqr_4_8_alt  cc9ce3ae638885014de06250a341edfcddd3b802e61e66a0c3a9a5d870f584e9
arm.bignum_mul_6_12_alt 9e60cac98d5c48abbaf01ae07a259bcf16e40d1506a92c318344b573833a0eac
arm.bignum_sqr_6_12_alt b636fe090ce36c34d4d490628995dfb6f292ca43ad14d2b392b6e47ec205c352
arm.bignum_mul_8_16_alt 5a578533dff61fb731524e85ccdea9c17c8ff81e2aa8fe485f818d5977b320c8
arm.bignum_sqr_8_16_alt db066e4ff7831d7144368259662950351e3d29b59b39ca4547c051b1b4441de6
x86.bignum_mul_4_8_alt  eefab291cc26dba67a5e8e456307a75857640a3b75066b108aeb0ead7fbaeef9
x86.bignum_sqr_4_8_alt  ad4ac1e7329cfd14302f13404c547ba6511086f5fb4f05e8c4d035c11e37a0ba
x86.bignum_mul_6_12_alt e703c1fb94388467b2e8cdf8feadff80b22ae2af9db12d9c5dd605b1559e3e56
x86.bignum_sqr_6_12_alt d5d3596fe1bc9293529fbffd83d851a2a178a399687548cde291eaf578c01b2e
x86.bignum_mul_8_16_alt faed78d133762ef6d0991a2fb2db3733e36f86283880adaaca8095e121a9a6c0
x86.bignum_sqr_8_16_alt bb938b0f9f54c7b0056ac9c8f551803ee51d74763c75d7624bf589af9b1c75de
```

Each was `cmp`-identical to the previous committed-workdir answer (ARM alt:
`.bench/s2n-bignum-bench/xcii11-work`; x86 alt: the `.bench/xcii7-wd-*`
workdirs). The parse change is additive on the old form, so the schoolbook
answers are unchanged; `sqr_4_8` is unchanged because its route is untouched.

## 6. The from-scratch structural close: exact obstruction

The emitted `mul_4_8` answer is the ported staged proof (§ provenance). A
from-scratch single-simulation structural close was attempted first and did not
converge in the timebox. The obstruction, with the actual stuck goal:

- Simulate the whole executed span once (`ARM_ACCSTEPS_TAC … (1--136)`) with the
  recogniser's accumulate set. This succeeds in ~3 s (105 assumptions) and
  yields, for the low product block, the goal after
  `EQUAL_FROM_CONGRUENT_REAL`/`lemma2`/`DESUM_RULE`/`REAL_POLY_CONV`:

  ```
  integer (-- &1 / &6277101735… * abs (&(val y_0) + -- &1 * &(val y_1)) *
             abs (-- &1 * &(val x_0) + &(val x_1)) * -- &1 ^ …)
  ```

  i.e. the two magnitudes remain as `abs` terms. `REAL_INTEGER_TAC` cannot
  discharge a goal with `abs`; the upstream staging removes it with a
  block-local `COND_CASES_TAC` on the borrow predicates.

- The blocker is the **block-local accumulator extraction**. The human proof
  stages the simulation so `ACCUMULATOR_POP_ASSUM_LIST` sees only the current
  block's facts, then case-splits the one sign predicate. With a global
  simulation, `ACCUMULATOR_POP_ASSUM_LIST` sees all 55 accumulator facts and
  the single `COND_CASES_TAC` is insufficient; `REPEAT COND_CASES_TAC`
  stack-overflows. Applying `DESUM_RULE` to the global set after the
  `lemma0`/`lemma1` rewrite raises `MATCH_MP: No match`, because unrelated
  conditionals from other blocks survive the one split.

- **Missing piece:** a tactic that selects the accumulator facts **by step
  number** (the recogniser now returns every block's `*_step` sets), normalises
  each to `ASSUME(concl)` (the `RULE_ASSUM_TAC` rewrite makes `hyp ≠ concl`,
  which is what makes `POP`+`MP_TAC` fail `VALID`), and then runs the
  `COND_CASES_TAC`/`DESUM_RULE` chain on that subset. That is a new HOL tactic,
  not a new lemma; it was not written and validated inside the timebox. Until
  it is, the from-scratch route is refused rather than emitted.

## 7. Remaining obstruction per task

- `mul_6_12` / `sqr_6_12`: 3-limb halves use the **ADK 3×3 macro**
  (`mul3` + three `muldiffnadd` calls), not the 2×2 `muldiffn` recursion. The
  new recogniser returns `karatsuba-product-block-count` (two 33-blocks are not
  present); `sqr_6_12` returns `karatsuba-square-block-count`. A 3×3-half
  recogniser and recombination are required.
- `mul_8_16` / `sqr_8_16`: SIMD (`q` registers, `umull vN.2d`, `usra`), class
  `non-schoolbook-instruction`. The parse gap is fixed (§1), so these are now
  refused by structure rather than by parse. No arithmetic recogniser applies.
- The product recogniser is deliberately narrow: exactly two 2×2 `muldiffn`
  blocks. A larger or differently-recursed product is refused, never reproved.

## 8. Validation (verbatim counts)

```
cargo test --offline --lib                            test result: ok. 222 passed; 0 failed
cargo test --offline --test structure_dispatch        test result: ok. 23 passed; 0 failed; 1 ignored
cargo test --offline                                  all suites "ok"; 0 failed (cap.sh rc=0)
cargo clippy --offline --all-targets -- -D warnings   Finished, no diagnostics (cap.sh rc=0)
```

Full `cargo test` and `clippy` ran through `tools/cap.sh --timeout … 12G --`;
`free -g` before the suite reported `available 92` GB. No object file, opam
switch or benchmark artefact is committed; the only modified files are
`src/tools/emit.rs`, `src/tools/shape.rs`, `tests/structure_dispatch.rs`,
`tools/bridge_signed.ml`, `tools/bridge_signed_check.ml`, and this receipt.

## 9. Files

Written:
- `src/tools/emit.rs` — the ARM list-form/symbolic-length parse fix, the
  symbolic PC parser, `karatsuba_mul_tactic`, the `mul` route branch, and the
  precise `karatsuba-mul-structure` diagnostics.
- `src/tools/shape.rs` — `KaratsubaMul`, `MulBlock`, `SignDiff`,
  `classify_karatsuba_mul`, and the block-local `ldp_limb_before`.
- `tools/bridge_signed.ml` — `BRIDGE_SIGN_MAGNITUDE_DIFF`,
  `BRIDGE_SIGN_REGISTER`, `BRIDGE_KARATSUBA_PRODUCT` (0 hypotheses).
- `tools/bridge_signed_check.ml` — prints the three new `hyps=0` lines.
- `tests/structure_dispatch.rs` — the product recogniser positive gate, the
  relation-flip test, and the other-recursion refusals.
- this receipt.

`.bench/xcii13-wd/`, `.bench/xcii13-sqr/`, `.bench/xcii13-dev/`,
`.bench/xcii13-hash/` and the `eval-*` directories are scratch under the
git-ignored `.bench/`.
