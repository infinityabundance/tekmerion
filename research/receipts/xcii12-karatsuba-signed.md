# XCII.12 — the signed, mixed-width arithmetic step (ARM Karatsuba squares)

- **Date:** 2026-12-02
- **Branch:** `staging`, base commit `931aea5`
- **Result:** `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` is **closed** by the
  unmodified official evaluator, original statement, through an answer the
  emitter **derives from the decoded instruction blocks**. The remaining five
  targets are **refused by structure** with the exact relation that does not
  match; `mul_4_8` needs a second signed-product recogniser, and the 8_16 pair
  never reaches the arithmetic close because `parse_spec` cannot read their
  query form.
- **New certificate:** `tools/bridge_signed.ml` — 9 lemmas, all `hyps=0`, no new
  axioms (`tools/bridge_signed_check.ml` prints this; §2).
- Nothing under `.bench/s2n-bignum-bench/` (problem, setup, evaluator) was
  edited; no object file is committed; no committed fixture changed.

## 1. The exact Karatsuba form in the assembly

Read from `.bench/s2n-bignum/arm/fastmul/bignum_sqr_4_8.S` and the decoded
95-instruction slice. It is the `sqr2` 2×2 recursion, and it is **not** the form
the schoolbook engine proves.

**Diagonal within `sqr2`** (three 32×32 `umull`, one `lsl #33`, one `lsr #31`).
With `x = lo + 2^32·hi`, `lo = word_zx x`, `hi = word_zx(word_ushr x 32)`:

```
x^2 = lo^2 + 2^33·(hi·lo) + 2^64·hi^2
```

(`BRIDGE_SQR2_DIAGONAL` / `BRIDGE_SQR2_SPLIT`). The three products are the
`umull`s; the `2^33·(hi·lo)` term is `adds s0, s0, t0, lsl #33` and the carry is
`lsr t0, t0, #31`. Only the cross product uses 64×64 `mul`/`umulh`.

**Top-level recombination**, with `l = [x1:x0]`, `h = [x3:x2]`, `B = 2^128`:

```
(l + B·h)^2 = B^2·h^2 + l^2 + B·(h^2 + l^2 − (l − h)^2)
```

This is the `(l+h)^2 − l^2 − h^2` variant written with `(l−h)^2`: the third
`sqr2` squares `|l−h|` and the final block **subtracts** it —
`subs s2,s2,a2 / sbcs s3,s3,a3 / sbcs s4,s4,d1 / sbcs s5,s5,d2` after a
`csetm d0, cc` borrow mask, with `adcs s6,s6,d0 / adc s7,s7,d0` folding the
borrow back. `BRIDGE_KARATSUBA_RECOMBINE` is this identity with `B` general;
`BRIDGE_KARATSUBA_RECOMBINE_POW2` is the `B = 2^k` instance.

So the object computes the **borrow-carried, subtracted** Karatsuba middle term,
not the unsigned additive convolution `LIMB_POLY_EXPAND` describes.

## 2. New lemmas (`tools/bridge_signed.ml`, all 0 hypotheses)

Kernel check: `.bench/signed-bridge/run.sh` (driver `tools/bridge_signed_check.ml`;
`needs "arm/proofs/base.ml"` + the module, inlined with `inline_load.ml`, compiled
against the pinned `hol_lib.cmxa`, run under `tools/cap.sh 12G`). Verbatim stdout:

```
BRIDGE_UMULL32_LIFT hyps=0
BRIDGE_SHL33_MOD hyps=0
BRIDGE_WORD_SPLIT32 hyps=0
BRIDGE_SQR2_DIAGONAL hyps=0
BRIDGE_SQR2_SPLIT hyps=0
BRIDGE_BORROW_TELESCOPE hyps=0
BRIDGE_BORROW_MAGNITUDE hyps=0
BRIDGE_KARATSUBA_RECOMBINE hyps=0
BRIDGE_KARATSUBA_RECOMBINE_POW2 hyps=0
BRIDGE_SIGNED_CHECKS_DONE
cap.sh: group=1565462 rc=0 sampled_group_peak_rss_kb=147792 max_process_vmhwm_kb=147792
```

The same driver run against the benchmark's own HOL Light
(`.bench/s2n-bignum-bench/hol-light`) prints the same nine `hyps=0` lines.

Statements (verbatim):

| lemma | statement |
|---|---|
| `BRIDGE_UMULL32_LIFT` | `!x y. val(word(0 + val(x:int32) * val(y:int32)):int64) = val x * val y` |
| `BRIDGE_SHL33_MOD` | `!n. (2 EXP 33 * n) MOD 2 EXP 64 = 2 EXP 33 * n MOD 2 EXP 31` |
| `BRIDGE_WORD_SPLIT32` | `!x. 2 EXP 32 * val(word_zx(word_ushr x 32):int32) + val(word_zx x:int32) = val(x:int64)` |
| `BRIDGE_SQR2_DIAGONAL` | `!(lo:real) (hi:real). (lo + &2 pow 32 * hi) pow 2 = lo*lo + &2 pow 33*(hi*lo) + &2 pow 64*(hi*hi)` |
| `BRIDGE_SQR2_SPLIT` | the same, with the split hypothesis `&(val x) = lo + &2 pow 32 * hi` |
| `BRIDGE_BORROW_TELESCOPE` | `!W X Y D (b:bool). (if b then X + &2 pow W = Y + D else X = Y + D) ==> D − &2 pow W·&(bitval b) = X − Y` |
| `BRIDGE_BORROW_MAGNITUDE` | `!W (x:real) y d. x < y /\ x + &2 pow W = y + d ==> &2 pow W − d = y − x` |
| `BRIDGE_KARATSUBA_RECOMBINE` | `!(l:real) h B. (l + B·h) pow 2 = B pow 2·h pow 2 + l pow 2 + B·(h pow 2 + l pow 2 − (l−h) pow 2)` |
| `BRIDGE_KARATSUBA_RECOMBINE_POW2` | the `B = &2 pow k` instance |

`BRIDGE_UMULL32_LIFT` is the widening analogue of `MUL_PARTIAL_LIFT`: the
32×32 product of two `< 2^32` values is `< 2^64`, so `val` is exact (proved via
`VAL_WORD_EQ_EQ`/`LT_MULT2`). `BRIDGE_BORROW_TELESCOPE` is the signed step: the
machine's difference word with borrow flag satisfies `D − 2^W·b = X − Y`, so the
signed value is exact even though the words are unsigned. The emitted close
reaches the same fact through `DESUM_RULE`/`FLAG_FROM_CARRY_LT` (the borrow is
the `SBCS` carry, split by `COND_CASES_TAC`); the lemma is the standalone
certificate of that step, not a name the answer calls.

## 3. What was wired

### 3.1 Structural recogniser (`src/tools/shape.rs`)

`shape::classify_karatsuba_sqr(steps, limbs, last) -> Result<KaratsubaSqr, &'static str>`
reads only the decoded instructions. It matches, in order:

- **three `sqr2` blocks**, each a fixed 22-mnemonic expansion (`umull lsr umull
  umull adds lsr adc / umull lsr umull umull mul umulh adds lsr adc / adds adcs
  adc adds adcs adc`). Input pair from the cross `mul`, four limb outputs from
  the three `umull` destinations, last write of each;
- the **borrow difference** `subs sbcs csetm eor subs eor sbc` (minuend,
  subtrahend, output words, and the `SBCS` whose carry is the borrow);
- the **`H + L_hi` add** `adds adcs adcs adc` whose destinations are `H` and
  whose addend is the top two limbs of `L`;
- the **third `sqr2`** squares the difference;
- the **combine** up to the first store.

It also requires the two half inputs to be exactly the `LDP`s of limbs
`0..half` and `half..2·half`, and returns the **accumulate set derived from the
blocks** (`{mul,adds,adcs,adc}` per square, `{subs,sbcs,sbc}` for the
difference, `{adds,adcs,adc}` for the add, and the combine's `adds/adcs/adc/
subs/sbcs/sbc/csetm`). Any other relation returns a named `Err`. For `sqr_4_8`
this set equals the upstream human proof's hand-written list exactly.

### 3.2 The close (`src/tools/emit.rs`)

`build_arm` tries the recogniser only for `op == "sqr"` and only when
`arm_entry_and_end` yields a positive executed span. When it matches, the
emitted tactic is:

1. `karatsuba_preamble`: `BIGNUM_LDIGITIZE_TAC` of `bignum_from_memory (x,4) s0`
   (a wordlist, so the final split applies) — the schoolbook preamble's
   `BIGNUM_DIGITIZE_TAC` would give a weighted sum and is *not* used;
2. **one** global `ARM_ACCSTEPS_TAC … [derived accumulate] (1--last)`;
3. `RULE_ASSUM_TAC(REWRITE_RULE[BRIDGE_UMULL32_LIFT; BRIDGE_SHL33_MOD; …])`;
4. five block identities (`L²`, `H²`, `|l−h|`, `H' = H + L_hi`, `M²`) whose
   wordlists and step names come from the recogniser;
5. the Karatsuba tail, `BIGNUM_OF_WORDLIST_SPLIT_RULE(half,half)` and the
   recombination identity, then `REAL_INTEGER_TAC`.

No task id, family, limb constant or proof text participates in the recogniser;
the only per-object data (register names, step indices, memory offsets) is read
from the decoded slice.

`route_support_sources` inlines `tools/bridge_signed.ml` exactly when the tactic
names one of `BRIDGE_UMULL32_LIFT`, `BRIDGE_KARATSUBA_RECOMBINE`,
`BRIDGE_BORROW_TELESCOPE`; the schoolbook route inlines nothing extra, so its
answers are byte-identical.

## 4. Per-task results

| task | closes? | verdict | prove (s) | wall (s) | solver by invocation |
|---|---|---|---:|---:|---|
| `arm.bignum_sqr_4_8` | **yes** | **`OK`** | 6.116 | 48.9 (compile+run) | HOL Light ARM simulator + `DECARRY_RULE`/`DESUM_RULE`/`BOUNDER_TAC`/`REAL_INTEGER_TAC`; **no SAT solver invoked** |
| `arm.bignum_mul_4_8` | no | refused | — | — | — |
| `arm.bignum_sqr_6_12` | no | refused | — | — | — |
| `arm.bignum_mul_6_12` | no | refused | — | — | — |
| `arm.bignum_sqr_8_16` | no | refused (parse) | — | — | — |
| `arm.bignum_mul_8_16` | no | refused (parse) | — | — | — |

Official `sqr_4_8` run (answer from
`target/debug/emit --task arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT --mode answer
--out …`, unmodified `combine-answer-and-setup.py` + `run-answers.sh`,
`collect-verdicts.py`):

```
arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT: syntactic check PASSED
PROFILE arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT 6.116 OK
Problem,Verdict
arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT,OK
--,
SUMMARY,
OK,1
```

Emitter route/diagnostic lines for the five refusals:

```
### arm.bignum_sqr_6_12
ROUTE_REASON reason=karatsuba-sqr-structure detail=karatsuba-square-block-count
ROUTE_REASON reason=not-schoolbook-for-sqr class=borrow-chain
REFUSED by structure: "arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT" (sqr) is not schoolbook-shaped …
### arm.bignum_mul_4_8
ROUTE_REASON reason=signed-magnitude-karatsuba detail=cneg-cinv-sign-register-combine
ROUTE_REASON reason=not-schoolbook-for-mul class=widen-multiply
REFUSED by structure: "arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT" (mul) is not schoolbook-shaped …
### arm.bignum_mul_6_12
ROUTE_REASON reason=signed-magnitude-karatsuba detail=cneg-cinv-sign-register-combine
ROUTE_REASON reason=not-schoolbook-for-mul class=borrow-chain
### arm.bignum_sqr_8_16
cannot find nonoverlapping shape in query
### arm.bignum_mul_8_16
cannot find nonoverlapping shape in query
```

## 5. Route-selection gate and its test

`tests/structure_dispatch.rs`:

- `the_karatsuba_square_recogniser_reads_the_decoded_blocks` pins the decoded
  fixture `arm/fastmul/bignum_sqr_4_8`: limbs/half, `lo_limb=0`, `hi_limb=2`,
  the input registers `x2,x3,x4,x5`, all five output wordlists
  (`[7,22,23,24]`, `[29,44,45,46]`, `[51,53]`, `[54,55,56,57]`,
  `[62,77,78,79]`), `borrow_step=48`, combine `80..90`, `last=94`, and the
  derived accumulate set.
- `the_karatsuba_recogniser_refuses_objects_whose_relations_differ` is the
  negative control: the schoolbook `sqr_4_8_alt` has no `sqr2` blocks, the
  product `mul_4_8` uses `lsl #32`/sign-magnitude, `sqr_6_12`/`sqr_8_16` do not
  have the three-block 2-way shape, and a single mutated relation
  (`aug.addend ≠ L_hi`) returns `Err("karatsuba-augment-addend")`.
- `the_schoolbook_square_routes_and_the_karatsuba_square_takes_the_signed_close`
  asserts the schoolbook answer is unchanged and that `sqr_4_8` now emits the
  signed close (`BIGNUM_LDIGITIZE_TAC`, `BRIDGE_UMULL32_LIFT`,
  `BRIDGE_WORD_SPLIT32`, `carry_s48`, `BIGNUM_OF_WORDLIST_SPLIT_RULE(2,2)`), and
  that `route_support_sources` inlines `tools/bridge_signed.ml` for it.

The old assertion that `sqr_4_8` must be *refused* was replaced by this positive
gate; it is strictly stronger (the object now proves, and the refusal is tested
on relations instead of on the object). No other test was weakened.

## 6. Validation (verbatim counts)

```
cargo build --offline                                   Finished (rc=0)
cargo test --offline --lib                              test result: ok. 220 passed; 0 failed
cargo test --offline --test structure_dispatch          test result: ok. 20 passed; 0 failed; 1 ignored
cargo test --offline --test tools_emit                  test result: ok. 15 passed; 0 failed
cargo test --offline --test tools_guard                 test result: ok. 29 passed; 0 failed
cargo test --offline                                    all suites "ok"; 0 failed (cap.sh rc=0)
cargo clippy --offline --all-targets -- -D warnings      no diagnostics (rc=0)
```

Full `cargo test` and `clippy` ran through
`tools/cap.sh --timeout <secs> 12G --`; `free -g` before the suite reported
`available 92` GB. Every line added by this task is `rustfmt`-clean; the files
already carried a pre-existing `cargo fmt` backlog from an older toolchain
(`src/tools/shape.rs:711–884` in the pre-existing multiplication classifier,
`src/tools/emit.rs:3888/4603/5452/5470`, and the
`src/episteme/applicability_calculus.rs` set recorded in
`xcii3-sqr48-obstruction.md`). Those lines were not touched.

## 7. Negative results and the remaining obstruction

Stated plainly:

- **`mul_4_8` is not closed.** It is a different signed-product recursion, not
  the square: the 32×32 breakdown uses `lsl #32` (not `#33`), each half product
  is formed by `muldiffn` sign-magnitude (`subs/cneg/csetm`, `cinv`, `eor`
  masks), and the middle term is signed by a **register** (`sgn`) added with
  `adcs/adc … sgn`, not by a `CSETM` borrow mask that is subtracted. The human
  proof (`arm/proofs/bignum_mul_4_8.ml`) is staged with `SPEC_TAC`,
  `ABBREV_TAC`, `DISCARD_MATCHING_ASSUMPTIONS` and the file-local
  `lemma0`/`lemma1`/`KARATSUBA12_TAC`; it names intermediate states (`s4`,
  `s14`, …) at block boundaries, so the single global simulation that made the
  square tractable does not re-express it. **Exact missing piece:** a second
  recogniser and close for "2×2 product with a sign register", reusing
  `BRIDGE_UMULL32_LIFT` and a `BRIDGE_SIGN_REGISTER` composition (the sign
  constant `sgn ∈ {0, 2^64−1}` is added to the limb pair). `BRIDGE_BORROW_TELESCOPE`
  already covers the sign-magnitude *difference*; the missing relation is the
  product's sign adjustment `(p, q) ↦ (p ⊕ m, q ⊕ m) + (0, m)`.
- **`sqr_6_12` / `mul_6_12` are not closed.** Their 3-limb-half recursion is
  `muldiffn`-based (`subs/cneg/csetm … cinv`), not the `sqr2` shape; the
  recogniser returns `karatsuba-square-block-count` / sign-magnitude. The same
  missing sign-register composition plus an `n=3` half split would be required.
- **`sqr_8_16` / `mul_8_16` never reach the arithmetic close.** `parse_spec`
  fails with `cannot find nonoverlapping shape in query`: their query states
  non-overlap in the list form `ALL (nonoverlapping (z,8 * 16)) [(word pc2,
  LENGTH bignum_sqr_8_16_mc); …]` and their `read PC s = word(pc2 + …)` offsets
  are `LENGTH`-valued. This is a wiring gap upstream of any route, not an
  arithmetic obstruction, and it is recorded as such rather than reproved.
- The recogniser is deliberately narrow: exactly three `sqr2` blocks and the
  two-way low/high split. It cannot silently admit a larger recursion; a
  recursive object is refused, never reproved by assumption.

## 8. Files

Written:
- `tools/bridge_signed.ml` — the 9 certificates.
- `tools/bridge_signed_check.ml` — the kernel-check driver (verbatim body).
- `src/tools/shape.rs` — `KaratsubaSqr` plan and `classify_karatsuba_sqr`.
- `src/tools/emit.rs` — `karatsuba_preamble`, `karatsuba_sqr_tactic`, the
  `sqr` route branch, `route_support_sources` entry, and the precise refusal
  diagnostics.
- `tests/structure_dispatch.rs` — the route gate and negative controls.
- this receipt.

`.bench/xcii12-wd/`, `.bench/signed-bridge/` and the `eval-*` directories are
scratch under the git-ignored `.bench/`; no object file, opam switch or benchmark
artefact is committed.
