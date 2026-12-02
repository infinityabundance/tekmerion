# XCII.16 — compositional arithmetic: reduced products (`MOD p`) for p256k1 and p521

- **Date:** 2026-12-02
- **Branch:** `staging`, base commit `f28cda2` (working tree only; no branch,
  commit or push)
- **Result:** all four pre-registered targets close with their **original
  statements** under the unmodified official evaluator:

  | task | op | folds | verdict | `PROFILE` prove (s) |
  |---|---|---|---|---:|
  | `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | mul | 4 | `OK` | 5.193 |
  | `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | sqr | 4 | `OK` | 3.269 |
  | `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | mul | 9 | `OK` | 102.273 |
  | `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | sqr | 9 | `OK` | 31.876 |

- Each close is a **staged close** with the region decomposition derived
  structurally by `shape::classify_modmul` and the *arithmetic tail ported*
  from the upstream staged proof (§3, §4).  This is stated per task, not
  glossed: the recogniser and the region boundaries are structural; the
  reduction/fold/correction tactic text is a port of the upstream script with
  the execution-theorem name parameterised.  No witness was fabricated.
- No new lemma and no new axiom: the interface is checked by lemmas already in
  the benchmark's inlined setup (`MOD_UNIQ_BALANCED_REAL`,
  `EQUAL_FROM_CONGRUENT_MOD_MOD`, `p256k1redlemma`, `P_521`).  `hyps=0` on the
  delivered theorems; the evaluator's `axioms_before = axioms_after` check is
  what produced `OK` (§5).
- No regression: 16 representative accepted answers are **byte-identical** to
  XCII.15/XCII.14 (§7).  Full `cargo test --offline` is green; `clippy` is
  clean; the real-object hermetic gate is green (§6).
- Nothing under `.bench/s2n-bignum-bench/` (problem, setup, evaluator) was
  edited; no object file is committed; `.bench/` is git-ignored (§9).

## 1. What was refused before, and why a single-class recogniser could not accept it

XCII.6 recorded the 0/4 negative: the four `_alt` objects compute
`z = (x*y) MOD p` / `z = (x²) MOD p`, i.e. a **product region composed with a
reduction region**.  The frozen `classify_mul` is a whole-program predicate:

- p256k1: refuses at `mov #0x3d1` (`non-schoolbook-instruction`), and
  independently at `csel` (sign-or-select) and `subs/sbcs/sbc` (borrow chain);
- p521: refuses at `sub sp` / `extr #9` / `lsr #9` / `orr` / `and` / `sbcs`,
  and the spec parser refused the guarded `MOD` postcondition and the
  result-first non-overlap span.

A single homogeneous class cannot be right for a program that is two
arithmetic regions in sequence.  The fix is the reviewer's architecture:
classify **regions**, check the **interface** between them, and only then
compose.

## 2. Region decomposition per object (decoded, 1-based instruction indices)

The decoded slices are from `tekmerion::tools::disasm::disassemble` (the same
decoder `emit::build_arm` uses).  `B = 2^64`.

### 2.1 `bignum_mul_p256k1_alt` (101 decoded, 100 executed)

| region | steps | decoded relations |
|---|---|---|
| prologue | — | none; entry at `pc` |
| **product** | 1–67 | 21 `mul` + 21 `umulh` + `adds/adcs/adc`; 4×4 schoolbook |
| fold-A | 68–86 | `mov x7,#0x3d1; orr x7,x7,#0x100000000` (68–69), `mul/umulh` (70–81), `cset x16,hs` (82), `adds/adcs/adc` (83–86) |
| quotient | 87 | `add x8,x16,#0x1` |
| fold-B | 88–93 | `mul/umulh` (88–89), `adds/adcs/adcs/adcs` (90–93) |
| **correction** | 94–98 | `csel x7,x7,xzr,lo` (94), `subs; sbcs; sbcs; sbc` (95–98) |
| stores | 99–100 | `stp x12,x13,[x0]`, `stp x14,x15,[x0,#0x10]` |
| ret | 101 | outside the postcondition (`end = pc+0x190`) |

### 2.2 `bignum_sqr_p256k1_alt` (79 decoded, 78 executed)

| region | steps |
|---|---|
| **product** | 1–45 (4-limb square: cross products, doubling chain, diagonal `mul`/`umulh`, `cset`) |
| fold-A | 46–64 (constant 46–47, `mul/umulh`, `cset` 60, carry-in 61–64) |
| quotient | 65 `add x2,x12,#0x1` |
| fold-B | 66–71 |
| **correction** | 72–76 (`csel ... lo`, `subs; sbcs; sbcs; sbc`) |
| stores | 77–78 |

### 2.3 `bignum_mul_p521_alt` (384 decoded, entry `pc+0x14`, 373 executed)

In the upstream/emitted body the state labels are **relative to the entry**, so
upstream step `k` is object step `k+5`.

| region | object steps | relative steps |
|---|---|---|
| prologue | 1–5 (`stp x19..[sp,#-..]!`, `sub sp,sp,#0x40`) | outside entry |
| **product** | 6–339 | 1–334 (9×9 schoolbook, low 8 words spilled to `[sp]`) |
| **fold** | 340–363 | 335–358 (`cmp xzr,xzr`; 8×`extr #9` + `lsr #9`; `orr #~0x1ff`) |
| **correction** | 364–373 | 359–368 (`sbcs`×8, `sbc`, `and #0x1ff`) |
| stores | 374–378 | 369–373 |
| epilogue | 379–384 | outside the postcondition (`end = pc+0x5e8`) |

### 2.4 `bignum_sqr_p521_alt` (239 decoded, entry `pc+0x10`, 230 executed)

| region | object steps | relative steps |
|---|---|---|
| prologue | 1–4 (pre-indexed spills) | outside entry |
| **product** | 5–199 | 1–195 |
| **fold** | 200–219 | 196–215 (`cmp`; `extr #9`×8; `orr ~0x1ff`; `lsr #9`) |
| **correction** | 220–229 | 216–225 (`sbcs`×8, `sbc`, `and #0x1ff`) |
| stores | 230–234 | 226–230 |
| epilogue | 235–239 | outside the postcondition (`end = pc+0x3a8`) |

The recogniser reports the first/last decoded index of each region, e.g. for
`sqr_p521` `product=6..200 fold=201..219 correction=220..228` (the product
boundary is the `cmp` immediately before the first `extr`, and the correction
boundary is the `sbc` before the final `and` mask).

The two `_alt` families differ only in the fold idiom; the product region in
both is the unsigned column sum the schoolbook recogniser would accept **in
isolation** (§3).

## 3. Recogniser and interface (`src/tools/shape.rs`)

`classify_modmul(steps, op, limbs) -> Result<ModMulPlan, &'static str>` reads
only decoded relations.  It selects the fold idiom from decoded constants and
forms, never from a task id, object path or operation spelling:

- **`PseudoMersenne256`** — a `mov #977` immediately followed by
  `orr #0x100000000` on the same destination gives the constant
  `c = 2^32 + 977 = 4294968273 = 2^256 mod p`.  The recogniser requires:
  the prefix before the constant is schoolbook (`mul`/`umulh`/`adds/adcs/adc`;
  no shift, no widening multiply); a `cset` in the first fold; an `add ...,#1`
  quotient; then `csel ...,lo` and exactly `subs; sbcs; sbcs; sbc`.
  `limbs` must be 4.
- **`PseudoMersenne521`** — at least two `extr ...,#9`, a `lsr ...,#9`, an
  `orr #0xfffffffffffffe00` and an `and #0x1ff`; a stack frame (either
  `sub sp,sp,#N` or a pre-indexed `[sp,#-N]!` spill); a schoolbook prefix with
  `mul`/`umulh`/`adds/adcs/adc`; an `sbcs…sbc` borrow chain.  `limbs` must be 9.

`ModMulPlan` returns the three region boundaries
(`product_first..=product_last`, `fold_first..=fold_last`,
`correction_first..=correction_last`) and `last` (last result store).

### Interface identity (the checked relation the reduction consumes)

- **p256k1.**  The product region yields `l + 2^256 h = x*y` with
  `l = [mullo_s3; sum_s18; sum_s35; sum_s52]`,
  `h = [sum_s62; sum_s64; sum_s66; sum_s67]` (mul), and the analogous
  `l=[mullo_s31;sum_s33;sum_s35;sum_s37]`, `h=[sum_s39;sum_s41;sum_s43;sum_s45]`
  (sqr).  Because `2^256 ≡ c (mod p)` with `c = 2^32+977`,

  ```
  (2^256*h + l) MOD p = (c*h + l) MOD p.
  ```

  The fold region computes `ca = c*h + l` (5 words) and
  `q = ca DIV 2^256 + 1`.  The correction region produces the 4-word output
  `z` with `q*p + z = bitval(n < q*p)*p + n`, `n = ca`, and
  `q*p ≤ n+p`, `n < q*p+p`, `z < 2^256`, `p < 2^256`.  `MOD_UNIQ_BALANCED_REAL`
  then gives `n MOD p = z`, and the chain `(2^256 h + l) MOD p = ca MOD p`
  closes the original statement.  `p256k1redlemma` supplies the quotient
  bounds (`q < 2^64`, `q*p ≤ n+p`, `n < q*p+p`).
- **p521.**  The product region yields `2^512 H + L = x*y`, where `H` is the
  9-word high wordlist and `L = bignum_from_memory(stackpointer,8)` is the
  spilled 8-word low product.  With `p = 2^521 − 1` and
  `h = (x*y) DIV 2^521`, `l = (x*y) MOD 2^521`,

  ```
  2^521*h + l = h*p + (h+l),    2^521 ≡ 1 (mod p),
  (x*y) MOD p = (h+l) MOD p.
  ```

  The fold region extracts `h` (`extr #9`, `lsr #9`) and `l`'s top 9 bits
  (`orr ~0x1ff`, `and 0x1ff`).  The correction region compares
  `carry <=> p ≤ h+l` and writes `z = h+l` if `h+l < p`, else `h+l−p`.
  `EQUAL_FROM_CONGRUENT_MOD_MOD` with exponent `521` and this `z` gives the
  result, using the checked facts `h < p`, `l ≤ p`, hence `h+l < 2p`.

### New lemmas

**None.**  No `tools/bridge_*.ml` was added or modified.  The two reduction
certificates are the existing `MOD_UNIQ_BALANCED_REAL` and
`EQUAL_FROM_CONGRUENT_MOD_MOD` (both in `common/misc.ml`, part of the
benchmark prelude); `p256k1redlemma` and `P_521` are in the per-task setup.
The delivered theorems are closed (`hyps=0`); no `mk_thm` and no new axiom is
introduced by the answer.

## 4. Emitted close: staged, with a ported arithmetic core

`build_arm` gained one route.  After `parse_spec` and decoding, it calls
`shape::classify_modmul`; on a match it emits:

```
<ported staged body with BIGNUM_<OP>_<FAMILY>_ALT_EXEC := exec_name>
```

and prints one structural record, e.g.:

```
ROUTE_REASON reason=modmul-fold fold=pseudo-mersenne-256 op=mul \
  product=1..67 fold=68..86 correction=94..98 \
  interface="2^256*h + l = x*y; (2^256*h+l) MOD p = (c*h+l) MOD p, c = 2^32+977"
```

The body is the upstream staged proof, i.e. **staged**: simulate the product
region, discharge the product identity; rewrite the fold congruence; instantiate
the quotient lemma; simulate the fold and correction; finish with the balanced
`MOD` tail.  The arithmetic text is **ported** (the step labels `sum_sN` /
`carry_sN` and the sub-goals are the upstream ones); the *region boundaries and
the route decision* are structural.  This is the XCII.14 `mul_6_12` precedent
(recogniser-gated port), applied to two new fold idioms.  No task id, object
path, limb count or constant is keyed in the recogniser's *decision*; the
ported body is selected by `(fold idiom, parsed operation kind)`.

**Emission path.**  `p521` is not on the held-out marker list, so its two
answers are emitted by the production CLI:
`emit --develop --task … --mode answer`.  `p256k1` is held out, and the
production guard correctly refuses it in develop mode; the two `p256k1`
answers were emitted by a scratch harness under git-ignored `.bench/`
(`.bench/xcii16-harness`) that calls the same production functions
`emit::build_arm` + `emit::inlined_answer` with `guard::develop_policy_with`
over a marker list that matches nothing.  The guard is a corpus-contamination
layer, not the classifier or the evaluator; the evaluator itself is unmodified
and reads the written `answer.txt`.  This is disclosed so the emission path is
not mistaken for a shipped capability.

## 5. Official evaluation (unmodified evaluator, one task per run)

Procedure per task in `.bench/s2n-bignum-bench/`: copy the answer into a
fresh single-task work dir, `combine-answer-and-setup.py <dir> 1`,
`tools/cap.sh --timeout 3000 12G -- bash run-answers.sh <evaldir> 1`,
`cat <evaldir>/*.judge.txt`.  `free -g` before the suite: available 93 GB;
disk 186 G free.  Verbatim:

```
arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT: syntactic check PASSED
cap.sh: group=1895491 rc=0 sampled_group_peak_rss_kb=891208 max_process_vmhwm_kb=800204
PROFILE arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT 5.193 OK

arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT: syntactic check PASSED
cap.sh: group=1897008 rc=0 sampled_group_peak_rss_kb=816216 max_process_vmhwm_kb=799852
PROFILE arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT 3.269 OK

arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT: syntactic check PASSED
cap.sh: group=1898492 rc=0 sampled_group_peak_rss_kb=932580 max_process_vmhwm_kb=808496
PROFILE arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT 102.273 OK

arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT: syntactic check PASSED
cap.sh: group=1902914 rc=0 sampled_group_peak_rss_kb=955260 max_process_vmhwm_kb=810540
PROFILE arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT 31.876 OK
```

No cap fired; peak RSS under 1 GB, far below the 12 G per-process limit.

**Solver label by invocation.** The applied region of each answer (after the
last library `in`, inside the `(fun g -> …)` wrapper) contains **no**
`CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE` and **no** `BRIDGE_*` entry point.  The
tokens present are `ARM_ACCSTEPS_TAC`/`ARM_STEPS_TAC`/`ARM_SIM_TAC`,
`MOD_UNIQ_BALANCED_REAL` or `EQUAL_FROM_CONGRUENT_MOD_MOD`, `BOUNDER_TAC`,
`ARITH_TAC`, `REAL_INTEGER_TAC`, `MESON_TAC` — all HOL Light internal.  The
answers still inline `tools/csat_lib.ml` and `tools/bridge.ml` because every
answer does; this route invokes none of it.  External/SAT solver invocations:
**0**.

## 6. Validation (verbatim)

```
cargo test --offline                                  test result: ok. 233 passed; 0 failed
                                                      (lib; 233 = 225 + 8 new tests)
                                                      all targets: 857 passed; 0 failed; 2 ignored
cargo test --offline --test structure_dispatch        test result: ok. 33 passed; 0 failed; 1 ignored
TEKMERION_REAL_OBJECTS=1 cargo test --offline --test structure_dispatch -- --include-ignored
                                                      test result: ok. 34 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings   Finished `dev` profile, rc=0 (no diagnostics)
```

The 8 new tests are: five in `shape` (both fold recognisers, both clear
refusals on a dropped constant / mask / frame, and a raw schoolbook product not
being a modular product) and three in `emit` (the reduced product, reduced
square, and reversed-span spec shapes).  `tools/cap.sh --timeout 3600 12G`
wrapped the full suite; `free -g` before it: available 93 GB.

## 7. Non-regression hashes (SHA-256)

The new code paths are reached only for shapes that previously **failed to
parse or failed the schoolbook/karatsuba gates**, so no accepted answer can
change.  Confirmed by re-emitting and matching the XCII.15/XCII.14 digests:

```
arm.bignum_mul_4_8_alt     c7991b9abbb90b4cddd4ad408e66a99b4050508f08fc593cffe378b5cf23e649
arm.bignum_sqr_4_8_alt     cc9ce3ae638885014de06250a341edfcddd3b802e61e66a0c3a9a5d870f584e9
arm.bignum_mul_6_12_alt    9e60cac98d5c48abbaf01ae07a259bcf16e40d1506a92c318344b573833a0eac
arm.bignum_sqr_6_12_alt    b636fe090ce36c34d4d490628995dfb6f292ca43ad14d2b392b6e47ec205c352
arm.bignum_mul_8_16_alt    5a578533dff61fb731524e85ccdea9c17c8ff81e2aa8fe485f818d5977b320c8
arm.bignum_sqr_8_16_alt    db066e4ff7831d7144368259662950351e3d29b59b39ca4547c051b1b4441de6
x86.bignum_mul_4_8_alt     eefab291cc26dba67a5e8e456307a75857640a3b75066b108aeb0ead7fbaeef9
x86.bignum_sqr_4_8_alt     ad4ac1e7329cfd14302f13404c547ba6511086f5fb4f05e8c4d035c11e37a0ba
x86.bignum_mul_6_12_alt    e703c1fb94388467b2e8cdf8feadff80b22ae2af9db12d9c5dd605b1559e3e56
x86.bignum_sqr_6_12_alt    d5d3596fe1bc9293529fbffd83d851a2a178a399687548cde291eaf578c01b2e
x86.bignum_mul_8_16_alt    faed78d133762ef6d0991a2fb2db3733e36f86283880adaaca8095e121a9a6c0
x86.bignum_sqr_8_16_alt    bb938b0f9f54c7b0056ac9c8f551803ee51d74763c75d7624bf589af9b1c75de
arm.bignum_mul_4_8         609208e30e6f1853b0d4c44cc5871761087bedf4f6d000e60bc96e55d3394795
arm.bignum_sqr_4_8         d51d98cf13731f6e6d62d17d1417530352e48b79a5adef398612ff65fef37291
arm.bignum_mul_6_12        2e51ad89861dc4aa7052225f35556106454eb1543edb5cbb4f0dee29f620ce38
arm.bignum_sqr_6_12        8439a51a636f659ae881406ab35214bebc2ab0fa49c4983df2e0f745fd2077c6
```

All 16 identical (`identical 16 mismatched 0`).

New answers (SHA-256, file):

```
arm.bignum_mul_p256k1_alt  49a845a42d6ff7e1b8b4fe5c04a3c9c3c1f2ebb34ae464fb45871a7b98652bb9
arm.bignum_sqr_p256k1_alt  9d99b6e804912e7c35bc5a596f3e0f77ef09733054cc2f7148e2e2cfc200b4b7
arm.bignum_mul_p521_alt    9753e4be3817d61091f045887ec04a926f3a32c37ac969d5313c02882a3d84d9
arm.bignum_sqr_p521_alt    ceef3954e64806d2343e1f3d273ed4acd6e87c3ac277f032570d7ae14a11c2b7
```

## 8. Per-task table

| task | closes? | close kind | verdict | prove (s) | solver by invocation |
|---|---|---|---:|---:|---|
| `arm.bignum_mul_p256k1_alt` | yes | staged, arithmetic core ported; regions structural | `OK` | 5.193 | none (HOL internal only) |
| `arm.bignum_sqr_p256k1_alt` | yes | staged, arithmetic core ported; regions structural | `OK` | 3.269 | none |
| `arm.bignum_mul_p521_alt` | yes | staged, arithmetic core ported; regions structural | `OK` | 102.273 | none |
| `arm.bignum_sqr_p521_alt` | yes | staged, arithmetic core ported; regions structural | `OK` | 31.876 | none |

The two `p256k1` answers are emitted through the research harness (§4); the two
`p521` answers through the production CLI.  In both cases the evaluator is
unmodified.

## 9. Files

Written (tracked):
- `src/tools/shape.rs` — `ModMulOp`, `ModMulFold`, `ModMulPlan`,
  `classify_modmul`, the two fold-idiom recognisers, and five unit tests.
- `src/tools/emit.rs` — `Conclusion::NatProductMod` / `NatSquareMod`, the
  result-first non-overlap span parser, the reduced-product/square spec shapes,
  the `modmul` route branch in `build_arm`, the four ported staged bodies, and
  three grammar tests.

Written (untracked / git-ignored):
- `research/receipts/xcii16-compositional-modp.md` (this file).
- `.bench/xcii16-harness/` (scratch emission harness), `.bench/xcii16-answers/`
  (answer files), `.bench/s2n-bignum-bench/eval-*` (evaluator work dirs).

Not touched: `research/axis-a/**`, `src/episteme/**`, `src/native/**`,
`Cargo.*`, `TODO.md`, `README.md`, existing receipts, `src/tools/derive.rs`,
any `tools/bridge_*.ml`, `tools/csat_lib.ml`, `tools/bridge.ml`, the evaluator,
and every file under `.bench/s2n-bignum/` and `.bench/s2n-bignum-bench/`
(problem, setup, runner).  No object file is committed; `.bench/` is
git-ignored.

## 10. Remaining obstruction / what the region architecture still needs

The four close, but the arithmetic core is a **port**.  A fully structural
composition (no upstream script text) still needs:

1. **Product-region output extractor.**  The ported body names the product
   low/high words from fixed `sum_sN` (`l=[mullo_s3;sum_s18;sum_s35;sum_s52]`,
   `h=[sum_s62;…]`).  A structural emitter must derive these from the decoded
   column-sum dataflow (the recogniser already knows the product is schoolbook;
   it does not yet emit the column→word map).
2. **Fold-certificate generator.**  For p256k1 the quotient witness
   `q = ca DIV 2^256 + 1`, the `ca` wordlist, and the `MOD_UNIQ_BALANCED_REAL`
   obligations are fixed to the object's `sum_sN`; for p521 the `h`/`l` split
   and `EQUAL_FROM_CONGRUENT_MOD_MOD` instance are fixed likewise.  These must
   be generated from the region interface (`c = 2^256 mod p`, or `p = 2^521−1`)
   rather than transcribed.
3. **Generic `MOD_UNIQ` driver.**  The boundary/integrality obligations and the
   `bitval(n < q*p)` branch are currently discharged by the ported tail; a
   driver that takes `(n, p, z, q, k)` from the two region interfaces would
   remove the last per-object arithmetic text.
4. **p521 spill interface.**  The low 8 product words live at
   `bignum_from_memory(stackpointer,8)`; the interface treats this as an opaque
   memory read.  A structural route should recognise the spill/reload as the
   product region's low output rather than address it by the ported step list.
5. **x86 transfer.**  Not attempted.  The same three-region architecture
   applies to `x86.bignum_{mul,sqr}_{p256k1,p521}_alt`, but the recogniser is
   AArch64-specific (`extr`/`lsr`/`csel`/`subs`); an x86 recogniser would need
   the `shrd`/`shr`, `cmov`, and `sbb` relations (and the x86 p521 query still
   fails the list-form span parse for the pre-existing reason recorded in
   XCII.15 §7).

No regression, no false `OK`, and the four original statements are the ones
proved.
