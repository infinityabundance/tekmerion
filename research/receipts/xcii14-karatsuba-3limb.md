# XCII.14 — the 3-limb-half ADK Karatsuba siblings (`sqr_6_12`, `mul_6_12`)

- **Date:** 2026-12-02
- **Branch:** `staging`, base commit `b3fa0e7` (working tree only; no branch, commit or push)
- **Result:** both targets are **closed** by the unmodified official evaluator with
  their **original statements**:
  - `arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` — `OK`, `PROFILE … 59.407 OK`,
    closed by a **recogniser-gated structural close**: one decoded-span simulation
    with a decoded-slice-derived accumulate set and a generic signed tail.
  - `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` — `OK`, `PROFILE … 29.552 OK`,
    closed by the **ported upstream staged proof**, gated by the new structural
    product recogniser. **This is a port, not a from-scratch derivation** (§4).
- No regression: `arm.bignum_sqr_4_8` (`OK`, 6.354) and `arm.bignum_mul_4_8`
  (`OK`, 3.150) still close; the twelve schoolbook answers are **byte-identical**
  to XCII.13 (§6).
- New certificate: one lemma, `BRIDGE_SIGN_MAGNITUDE_PRODUCT`, all `hyps=0`, no
  new axioms (`tools/bridge_signed_check.ml`; §3).
- Nothing under `.bench/s2n-bignum-bench/` (problem, setup, evaluator) was edited;
  no object file is committed; no committed fixture changed. `.bench/` is
  git-ignored.

## 1. The 3-limb-half structure (read from the assembly)

Read from `.bench/s2n-bignum/arm/fastmul/bignum_sqr_6_12.S` and
`bignum_mul_6_12.S`, the decoded fixtures under `tests/fixtures/fastmul/decoded/`,
and the upstream proofs `.bench/s2n-bignum/arm/proofs/bignum_{sqr,mul}_6_12.ml`.
`B = 2^64`; the low half `l = a0 + a1 B + a2 B²` (limbs 0..2) and high half
`h = a3 + a4 B + a5 B²` (limbs 3..5).

### 1.1 `sqr_6_12` (161 executed instructions)

It is **not** the 2×2 `sqr2`/`(l−h)²` recursion of `sqr_4_8`. It is the direct
block split with a doubled cross:

```
x = l + B³ h          (B³ = 2^192)
x² = l² + 2·(l·h)·B³ + h²·B⁶
```

- **Low square** (steps 4–34): the direct 3-limb square of `(a0,a1,a2)` —
  three 64×64 `mul` cross products, three `umulh`, three diagonal `mul`/`umulh`,
  the `adds d1,d1,d1 …` doubling chain, and the accumulate into `c0..c5`
  stored at `z[0..5]`.
- **High square** (35–65): the same for `(a3,a4,a5)`, stored at `z[6..11]`.
- **Cross term** (66–127): a 3×3 ADK product `l·h`. Its 17-instruction base
  (`mul mul mul umulh umulh umulh adds adcs adc adds adcs adcs adc adds adcs adcs adc`)
  is the diagonal; the off-diagonal terms are three **signed `muldiffn`
  corrections** (`subs cneg csetm subs cneg mul umulh cinv eor eor`, 10
  instructions each), each comparing two limbs of `l` and the corresponding two
  of `h`. Unlike the 2×2 `muldiffnadd` of `mul_6_12`, the carry-in is the decoded
  `cmn` (the assembler alias of `adds xzr, c, #1`). The block outputs
  `s0..s5 = l·h`.
- **Doubling + add** (128–161): `adds s0,s0,s0 … adc s6,xzr,xzr` doubles the
  6-word cross into `s0..s6`, then an `ldr/adcs/str` chain adds it into the
  existing `z[3..9]`.

**Where the sign enters:** only in the three `muldiffn` corrections, through the
`cneg/csetm/cinv/eor` sign-magnitude conversion. The half squares are unsigned
schoolbook; the top-level recombination is the additive `l² + 2B³lh + B⁶h²`,
not `(l−h)²`. Thus the 4_8 `BRIDGE_KARATSUBA_RECOMBINE` identity does not apply.

### 1.2 `mul_6_12` (269 executed instructions, 272 decoded incl. `stp`/`ret`)

```
x = l + B³ h,  y = l' + B³ h'   (l,l' limbs 0..2; h,h' limbs 3..5)
x·y = (1 + B³)(q0 + B³ q2 + B⁶ q3) + B³·(x_hi − x_lo)(y_lo − y_hi)
```

- **Two ADK `mul3` blocks** (bases at steps 6 and 75): the lower product is
  stored at `z[0..5]`; the upper `mul3` has the `afl=1` variant, which adds the
  existing `z[3..5]` into the running sum before storing `z[6..11]`.
- **Sign-magnitude differences** (148–174): `x_hi − x_lo` and `y_lo − y_hi` via
  `ldr/subs/sbcs/sbcs/csetm` then `eor/subs/sbcs/sbc`; the combined sign is
  `eor` of the two `csetm` masks.
- **Magnitude `mul3`** (base at 175): the ADK 3×3 product of the two magnitude
  words.
- **Signed merge** (236–269): add the two stored half products, form the
  sign-extension words `[d,d,t]` from the sign register `s`, `eor`-fold the
  sign into the magnitude product and accumulate.
- Each of the three `mul3` blocks ends in three `muldiffnadd` signed
  corrections (nine total).

This is the upstream algorithm verbatim; `sqr_6_12` and `mul_6_12` therefore use
**different** cross constructions (signed-add for the square, signed-difference
for the product), even though both halves are three limbs.

## 2. The recognisers (`src/tools/shape.rs`)

The 4_8 recognisers (`classify_karatsuba_sqr` returning `KaratsubaSqr`,
`classify_karatsuba_mul` returning `KaratsubaMul`) are **unchanged**. Two new
recognisers read only decoded relations and derive `half = limbs / 2`; they are
reached only after the 4_8 recognisers refuse, so the 4_8 routes cannot drift.

### 2.1 `classify_karatsuba_sqr_adk`

`Result<KaratsubaSqrAdk, &'static str>`. It requires:

- exactly two 31-mnemonic direct 3-limb square blocks (`SQR3_PATTERN`); the
  three input limbs are read from the first two blocks' `mul` operands, and the
  six squared limbs from the diagonal `mul`/`umulh` destinations;
- exactly one 17-mnemonic ADK base (`ADK3_BASE_PATTERN`) immediately after, whose
  three products are `(low[i], high[i])` (`karatsuba-adk-square-cross-operand`
  otherwise);
- exactly `half` 10-mnemonic `muldiffn` corrections after the base, each
  comparing two registers of the low half and two of the high half
  (`karatsuba-adk-square-correction-low/-high`);
- the low half loaded at limb `0` and the high half at limb `half`
  (`load_limb_before`, using each register's nearest preceding `ldp`/`ldr`);
- the **accumulate set derived from the slice**: every instruction with
  mnemonic in `{mul, adds, adcs, adc}` and destination ≠ `xzr`, over the executed
  span. This is *exactly* the hand list in the upstream `bignum_sqr_6_12.ml`
  proof (verified against the decoded fixture). The `mul` steps are included as
  harmless carry-chain anchors; the registration (`cmn`, destination `xzr`) is
  excluded by construction.

### 2.2 `classify_karatsuba_mul_adk`

`Result<KaratsubaMulAdk, &'static str>`. It requires three 17-mnemonic ADK
`mul3` bases; the lower and upper blocks multiply the same register file, the
upper reloaded at limb `half`; at least two `csetm` sign conversions between the
upper and magnitude blocks; the magnitude block reusing the same registers; and
exactly nine `muldiffnadd` cores. Named refusals include
`karatsuba-adk-mul-block-count`, `karatsuba-adk-mul-half-registers`,
`karatsuba-adk-mul-no-sign-difference`, `karatsuba-adk-mul-correction-count`.

### 2.3 The flip test

`tests/structure_dispatch.rs` mutates one decoded relation in an otherwise
matching slice and observes the named `Err`:

| slice | mutation | verdict |
|---|---|---|
| `sqr_6_12` step 66 `mul x8,x2,x5` | operand `x2 → x99` | `karatsuba-adk-square-cross-operand` |
| `sqr_6_12` step 83 `subs x17,x2,x3` | operand `x3 → x99` | `karatsuba-adk-square-correction-low` |
| `mul_6_12` step 75 `mul x20,x3,x6` | operand `x6 → x99` | `karatsuba-adk-mul-half-registers` |

`the_karatsuba_adk_square_recogniser_reads_the_decoded_blocks` pins
`half=3`, `lo_limb=0`, `hi_limb=3`, inputs `x2,x3,x4` / `x5,x6,x7`,
`cross_first=66`, `cross_out=[x8,x9,x10,x11,x12,x13]`, the derived accumulate
list, and `last=161`. The product test pins `lo=[x3,x4,x5]`,
`other=[x6,x7,x8]`, block bases `6/75/175`, and `last=269`. Refusal tests show
each recogniser rejects the other's object and the `alt`/8_16 siblings.

### 2.4 The 4_8 behaviour is identical

The emit route tries the old recogniser first and only then the ADK one. The
`mul_4_8` answer file is byte-identical to the XCII.13 answer
(`cmp`), and the `sqr_4_8` **applied tail** is byte-identical (§6). No limb
constant or routine name participates in either recogniser.

## 3. The new lemma (`tools/bridge_signed.ml`, `hyps=0`)

The square close rewrites the accumulator conjunction with the upstream
`lemma1; lemma2`. `BRIDGE_SIGN_REGISTER` is already `lemma1`. The product
composition `lemma2` was **not** yet present (only the per-factor
`BRIDGE_SIGN_MAGNITUDE_DIFF`), so it is added as a genuinely new identity:

| lemma | statement |
|---|---|
| `BRIDGE_SIGN_MAGNITUDE_PRODUCT` | `&(val(xmag)) * &(val(ymag)) = -1^bitval(b) · (val x0 - val x1) · (val y1 - val y0)` where `xmag`/`ymag` are the two `if … word_sub … else word_neg …` magnitude words and `b` is the product sign bit |

It is the upstream `lemma2` ported unchanged and re-proved here, so the close
does not depend on the benchmark setup's copy. Kernel check
(`.bench/signed-bridge/run.sh`, inlining `tools/bridge_signed_check.ml` against
`.bench/hol-light-stamp2`), verbatim stdout tail:

```
BRIDGE_SIGN_MAGNITUDE_DIFF hyps=0
BRIDGE_SIGN_REGISTER hyps=0
BRIDGE_SIGN_MAGNITUDE_PRODUCT hyps=0
BRIDGE_KARATSUBA_PRODUCT hyps=0
BRIDGE_SIGNED_CHECKS_DONE
cap.sh: group=1724604 rc=0 sampled_group_peak_rss_kb=144812 max_process_vmhwm_kb=144812
```

## 4. Per-task results

| task | closes? | verdict | prove (s) | solver by invocation | structural vs ported |
|---|---|---|---:|---|---|
| `arm.bignum_sqr_6_12` | **yes** | **`OK`** | 59.407 | none (no SAT/SMT); ARM simulator `TEKMERION_ARM_ACCSTEPS_TAC` + `DECARRY_RULE`/`DESUM_RULE`/`BOUNDER_TAC`/`REAL_POLY_CONV`/`REAL_INTEGER_TAC` | **structural**: decoded span + derived accumulate set; generic signed tail, no named state |
| `arm.bignum_mul_6_12` | **yes** | **`OK`** | 29.552 | none; ARM simulator + `ADK_36_TAC`/`lemma1`/`lemma2`/`BOUNDER_TAC`/`REAL_INTEGER_TAC` | **ported**: upstream staged proof, fixed `q0/q2/q3/xd/yd` boundaries |
| `arm.bignum_sqr_4_8` | yes (unchanged) | `OK` | 6.354 | same solver-free close | structural (unchanged) |
| `arm.bignum_mul_4_8` | yes (unchanged) | `OK` | 3.150 | same solver-free port | ported (unchanged) |

**Provenance, stated plainly.** The `sqr_6_12` answer is the generic single-
simulation signed tail: after one `TEKMERION_ARM_ACCSTEPS_TAC` over the decoded
span with the recogniser-derived accumulate set, it rewrites with
`BRIDGE_SIGN_REGISTER; BRIDGE_SIGN_MAGNITUDE_PRODUCT`, resolves the sign case
splits, and closes with `DESUM_RULE`/`DECARRY_RULE`/`REAL_INTEGER_TAC`. The only
per-object data are the accumulate set, the span, the total width `128*limbs`,
and the operand name — all from the recogniser/spec. It names no register, step
or task. It is **not** block-staged. The `mul_6_12` answer *is* the upstream
staged proof, ported with the execution theorem name substituted; it names
`q0`, `q2`, `q3`, `xd`, `yd` and fixed block boundaries (`s269`), and calls the
setup's `ADK_36_TAC`/`lemma1`/`lemma2`. **A ported proof is not a structural
derivation.**

Official evaluator (unmodified `combine-answer-and-setup.py` +
`run-answers.sh` + `collect-verdicts.py`; each run alone through
`tools/cap.sh --timeout 2400 12G`; `free -g` before the suite: available 92 GB):

```
arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT: syntactic check PASSED
PROFILE arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT 59.407 OK
Problem,Verdict
arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT,OK
--,
SUMMARY,
OK,1

arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT: syntactic check PASSED
PROFILE arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT 29.552 OK
Problem,Verdict
arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT,OK
--,
SUMMARY,
OK,1

arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT,OK   (PROFILE 6.354 OK)
arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT,OK   (PROFILE 3.150 OK)
```

Cap accounting (from `tools/cap.sh`'s stderr line, verbatim):

```
cap.sh: group=1719046 rc=0 sampled_group_peak_rss_kb=840440 max_process_vmhwm_kb=824064   (sqr_6_12)
cap.sh: group=1722183 rc=0 sampled_group_peak_rss_kb=829808 max_process_vmhwm_kb=813408   (mul_6_12)
```

No cap fired; each stay well under the 12 G per-process limit.

## 5. What was wired

- `src/tools/shape.rs`: `SqrBlock3`, `KaratsubaSqrAdk`, `classify_karatsuba_sqr_adk`;
  `KaratsubaMulAdk`, `classify_karatsuba_mul_adk`; `load_limb_before` and
  `adk_accumulate`. The 4_8 recognisers are untouched.
- `src/tools/emit.rs`: `karatsuba_adk_sqr_preamble`, `karatsuba_adk_sqr_tactic`,
  `KARATSUBA_MUL_6_12_CLOSE` + `karatsuba_mul_adk_tactic`, the two new route
  branches and diagnostics (`karatsuba-adk-sqr-structure`,
  `karatsuba-adk-mul-structure`), and `route_support_sources` now inlines
  `tools/bridge_signed.ml` when the tactic names `BRIDGE_SIGN_REGISTER` /
  `BRIDGE_SIGN_MAGNITUDE_PRODUCT`.
- `tools/bridge_signed.ml`: `BRIDGE_SIGN_MAGNITUDE_PRODUCT`.
- `tools/bridge_signed_check.ml`: prints its `hyps=0` line.
- `tests/structure_dispatch.rs`: the two positive gates, the three-relation flip
  test, the other-recursion refusals, and the emit-route test.
- this receipt.

`src/tools/derive.rs` was not needed and was not touched.

## 6. Hash evidence (SHA-256)

Emitted with the final build (`emit --mode answer` / `emit_x86 --mode answer`).
"Applied tail" is the answer from the final `in\n` before `(fun g ->`, which
excludes the inlined library preamble; it is the part that actually runs.

The twelve schoolbook answers are **byte-identical** to XCII.13:

```
arm.bignum_mul_4_8_alt   c7991b9abbb90b4cddd4ad408e66a99b4050508f08fc593cffe378b5cf23e649
arm.bignum_sqr_4_8_alt   cc9ce3ae638885014de06250a341edfcddd3b802e61e66a0c3a9a5d870f584e9
arm.bignum_mul_6_12_alt  9e60cac98d5c48abbaf01ae07a259bcf16e40d1506a92c318344b573833a0eac
arm.bignum_sqr_6_12_alt  b636fe090ce36c34d4d490628995dfb6f292ca43ad14d2b392b6e47ec205c352
arm.bignum_mul_8_16_alt  5a578533dff61fb731524e85ccdea9c17c8ff81e2aa8fe485f818d5977b320c8
arm.bignum_sqr_8_16_alt  db066e4ff7831d7144368259662950351e3d29b59b39ca4547c051b1b4441de6
x86.bignum_mul_4_8_alt   eefab291cc26dba67a5e8e456307a75857640a3b75066b108aeb0ead7fbaeef9
x86.bignum_sqr_4_8_alt   ad4ac1e7329cfd14302f13404c547ba6511086f5fb4f05e8c4d035c11e37a0ba
x86.bignum_mul_6_12_alt  e703c1fb94388467b2e8cdf8feadff80b22ae2af9db12d9c5dd605b1559e3e56
x86.bignum_sqr_6_12_alt  d5d3596fe1bc9293529fbffd83d851a2a178a399687548cde291eaf578c01b2e
x86.bignum_mul_8_16_alt  faed78d133762ef6d0991a2fb2db3733e36f86283880adaaca8095e121a9a6c0
x86.bignum_sqr_8_16_alt  bb938b0f9f54c7b0056ac9c8f551803ee51d74763c75d7624bf589af9b1c75de
```

The 4_8 pair and the new 6_12 answers:

```
arm.bignum_sqr_4_8   file d51d98cf13731f6e6d62d17d1417530352e48b79a5adef398612ff65fef37291
                     applied tail f09b91656c3652209b9ab9bf2ef8d608c2f77169d09990a4ffa61ac59ac5d7c1
arm.bignum_mul_4_8   file 609208e30e6f1853b0d4c44cc5871761087bedf4f6d000e60bc96e55d3394795  (== XCII.13 answer)
arm.bignum_sqr_6_12  file 8439a51a636f659ae881406ab35214bebc2ab0fa49c4983df2e0f745fd2077c6
                     applied tail 45149b2eca6fecdcbc8c0e989a5ff0f4e6ced41a45dbd05fcce3c2c5a7b68d1e
arm.bignum_mul_6_12  file 2e51ad89861dc4aa7052225f35556106454eb1543edb5cbb4f0dee29f620ce38
                     applied tail ae8cecdcdd3340819f5e2f4657f09c72bc2964b037e987b7d9a0a548163b3809
```

Honest reading of the 4_8 non-regression:

- `arm.bignum_mul_4_8`: **file byte-identical** to XCII.13 (`cmp`); its answer
  does not inline `bridge_signed.ml`.
- `arm.bignum_sqr_4_8`: the **applied tail is byte-identical**
  (`f09b9165…`, the XCII.13/`1a30c6c` value); the **file hash changed**, here
  `d51d98cf…` (from `74ba82c6…` at `2ef3a23`), because `tools/bridge_signed.ml`
  grew by `BRIDGE_SIGN_MAGNITUDE_PRODUCT` and is inlined into every answer that
  names it. The verdict was independently re-verified (`OK`, §4).

## 7. Validation (verbatim counts)

All run through `tools/cap.sh --timeout … 12G --`; `free -g` before the suite
reported `available 92` GB.

```
cargo build --offline                                   Finished (rc=0)
cargo test --offline                                    rc=0; 84 × "test result: ok"; 0 FAILED
cargo test --offline --lib                              test result: ok. 222 passed; 0 failed
cargo test --offline --test structure_dispatch          test result: ok. 30 passed; 0 failed; 1 ignored
cargo clippy --offline --all-targets -- -D warnings     Finished (cap.sh rc=0); no diagnostics
```

The single ignored `structure_dispatch` test is the opt-in fixture recorder
(`record_fixtures_from_the_pinned_bench`), unchanged by this task. No object
file, opam switch or benchmark artefact is committed; `git status` shows only
`src/tools/{shape,emit}.rs`, `tests/structure_dispatch.rs`,
`tools/bridge_signed.ml`, `tools/bridge_signed_check.ml` (and this receipt).

## 8. Remaining obstruction / scope

- **`sqr_8_16` / `mul_8_16` remain out of scope.** They are SIMD (`ldr qN`,
  `umull vN.2d`, `usra`, …), class `non-schoolbook-instruction`; no arithmetic
  recogniser applies and none was attempted.
- The `sqr_6_12` close is a single-simulation generic tail, not a block-staged
  derivation. A block-staged close (isolating each half square / the cross
  product's accumulator facts by step number before the signed rewrite) was not
  built; the generic tail is what the shipped answer uses and it kernel-checks.
  The receipt records this distinction rather than claiming block structure.
- The `mul_6_12` close is a port. A from-scratch structural derivation of the
  ADK 3×3 product (the analogue of the `mul_4_8` §6 obstruction) was not
  attempted inside the timebox; the port is gated by the new recogniser so it
  cannot drift onto another object.
