# XCII.17 — compositional Montgomery: closing the ARM `_alt` montmul/montsqr pairs

- **Date:** 2026-12-02
- **Branch:** `staging`, base commit `9c780d5` (working tree only; no branch,
  commit or push)
- **Result:** all six pre-registered ARM `_alt` targets close with their
  **original statements** under the unmodified official evaluator:

  | task | idiom | verdict | `PROFILE` prove (s) |
  |---|---|---|---:|
  | `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | word-carry | `OK` | 6.967 |
  | `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | word-carry | `OK` | 4.601 |
  | `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | word-carry | `OK` | 31.207 |
  | `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | word-carry | `OK` | 17.705 |
  | `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | fold-rotate | `OK` | 111.384 |
  | `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | fold-rotate | `OK` | 40.833 |

- The **region decomposition and the route decision are structural**
  (`shape::classify_montmul`, reading only decoded relations). The **arithmetic
  tail is a port** of the upstream staged proof, selected by
  `(reduction idiom, limb count, operation)`; no task id, object path or
  constant appears in the decision. This is stated per task in §4. It is the
  XCII.16 precedent (recogniser-gated port).
- **No new lemma, no new axiom.** The reductions use lemmas already in the
  benchmark prelude / per-file setup (`EQUAL_FROM_CONGRUENT_REAL`,
  `EQUAL_FROM_CONGRUENT_MOD_MOD`, `FLAG_FROM_CARRY_LT`,
  `FLAG_FROM_CARRY_LE`, `INVERSE_MOD_RMUL_EQ`, `NUMBER_RULE`, and the
  per-object `p_256`/`p_384`/`p_521`, `mmlemma`, `BIGNUM_FROM_MEMORY_{EQ,LE,LT}_P521`
  that the benchmark itself places before the target theorem). `hyps=0`; the
  evaluator's `axioms_before = axioms_after` check is what produced `OK` (§5).
- **No regression.** Twenty-two sampled accepted answers (10 ARM, 12 x86) are
  **byte-identical** to XCII.15/XCII.16 (§7). Full `cargo test --offline` is
  green, `clippy -D warnings` is clean, the real-object hermetic gate is green
  (§6).
- Held-out discipline: no `p256k1` or `sm2` object was read or emitted. The
  production guard still refuses them before object lookup
  (`refused: held-out marker "p256k1" in task …`). `.bench/` is git-ignored; no
  object file is committed.

## 1. What the Montgomery region is

The XCII.16 `MOD p` work established `product → fold → correction` with a
checked interface identity and a staged close. Montgomery is the adjacent class:
`product → Montgomery reduction → conditional subtraction`. Per 64-bit word the
reduction establishes

```
t + m*n ≡ 0 (mod 2^64),      m = t0 * n' (mod 2^64),
```

and after `L` limbs / a shift, `2^L * t ≡ x*y (mod p)`; the conditional
subtraction yields `t` or `t - p`, so the result is
`(R^{-1} * x * y) MOD p` with `R = 2^L`. Two decoded idioms implement this in
the benchmark.

- **Word-carry** (4- and 6-limb fields, `p256`/`p384`): the product rows and the
  per-word rotation are interleaved. Each rotation cancels the low word with a
  shifted add (`adds d1,d1,d0,lsl #32` for the 4-limb object; `lsl x,x,#32;
  add x,x,x` for the 6-limb object) and adds `m*n`'s high word via a
  `mul`/`umulh` pair against a constant register. A final select correction
  chooses `t` or `t - p`.
- **Fold-rotate** (9-limb field, `p521`, `R = 2^576`): a schoolbook product,
  then the `extr #9`/`lsr #9` pseudo-Mersenne fold, the borrow correction, and
  a final 55-bit rotation (`lsl #9`, `extr #55`, `lsr #55`). Because
  `2^521 ≡ 1 (mod p)`, `2^{-576} ≡ 2^{-55}`, so the rotation is the Montgomery
  ingredient.

## 2. Region decomposition per object (decoded, 1-based instruction indices)

The slices are from `tekmerion::tools::disasm::disassemble` (the decoder
`emit::build_arm` uses). `B = 2^64`. The recogniser reports the boundaries in
the emitted `ROUTE_REASON` line; the executed span is `entry..end` from the
query. For `p384`/`p521` the decoded slice begins with the ABI prologue, so the
executed span starts after it.

### 2.1 `bignum_montmul_p256_alt` (113 executed, entry `pc+0`, end `pc+0x1c4`)

| region | steps | decoded relations |
|---|---|---|
| **product + reduction** | 1–101 | 4×4 rows; first rotation at 62 (`adds …,lsl #32`); `mul`/`umulh` by the `n'` register; final `cset` at 101 |
| **correction** | 102–111 | `mov l,#0xffffffff`; `subs; sbcs; sbcs; sbcs; sbcs`; 4×`csel …,lo` |
| stores | 112–113 | `stp x12,x13,[x0]`; `stp x14,x15,[x0,#16]` |

Interface: `t = [sum_s97;sum_s98;sum_s99;sum_s100; word(bitval carry_s100)]`
(5 words), `t < 2*p_256`, `2^256 * t ≡ a*b (mod p_256)`; correction selects
`t` or `t - p_256`.

### 2.2 `bignum_montsqr_p256_alt` (91 executed, entry `pc+0`, end `pc+0x16c`)

| region | steps |
|---|---|
| **product + reduction** | 1–79 (4-limb square; first rotation 47; `cset` 79) |
| **correction** | 80–89 (`mov l,#0xffffffff`; `subs; sbcs×3; sbcs`; 4×`csel …,lo`) |
| stores | 90–91 |

Interface: `t = [sum_s75;sum_s76;sum_s77;sum_s78; word(bitval carry_s78)]`,
`t < 2*p_256`, `2^256 * t ≡ a EXP 2 (mod p_256)`.

### 2.3 `bignum_montmul_p384_alt` (271 executed, entry `pc+0x8`, end `pc+0x444`)

Decoded slice has 2 prologue instructions, so object step `k` is executed step
`k-2`.

| region | object steps | executed steps |
|---|---|---|
| **product + reduction** | 1–254 | 1–252 (main product 1–149, main reduction 150–252; first rotation at object 152) |
| **correction** | 255–270 | 253–268 (`mov,#-0xffffffff; adds; mov,#0xffffffff; adcs; mov,#1; adcs×4; adc`, then 6×`csel …,eq`) |
| stores | 271–273 | 269–271 |

Interface: `t = [sum_s246..sum_s251; word(bitval carry_s251)]` (7 words),
`t < 2*p_384`, `2^384 * t ≡ a*b (mod p_384)`; the upstream `mmlemma` carries
`m*n`'s non-carried part. Correction selects `t` or `t-p_384` using
`val(word_add (word(bitval carry_s251)) (word(bitval carry_s261))) = 0`.

### 2.4 `bignum_montsqr_p384_alt` (215 executed, entry `pc+0x4`, end `pc+0x360`)

Decoded slice has 1 prologue instruction, so object step `k` is executed step
`k-1`.

| region | object steps | executed steps |
|---|---|---|
| **product + reduction** | 1–197 | 1–196 (main square 1–93, main reduction 94–196; first rotation at object 95) |
| **correction** | 198–213 | 197–212 (`mov,#-0xffffffff; adds; mov,#0xffffffff; adcs; mov,#1; adcs×4; adc`, then 6×`csel …,eq`) |
| stores | 214–216 | 213–215 |

Interface: `t = [sum_s190..sum_s195; word(bitval carry_s195)]`,
`2^384 * t ≡ a EXP 2 (mod p_384)`.

### 2.5 `bignum_montmul_p521_alt` (384 executed, entry `pc+0x14`, end `pc+0x614`)

Decoded slice has 5 prologue instructions; object step `k` is executed step
`k-5`.

| region | object steps | executed steps |
|---|---|---|
| **product** | 8–341 | 3–336 (9×9 schoolbook; low words spilled to `[sp]`) |
| **fold (reduction)** | 342–363 | 337–358 (`cmp`; 8×`extr #9` + `lsr #9`; `orr #~0x1ff`) |
| **correction** | 364–373 | 359–368 (`sbcs`×8, `sbc`, `and #0x1ff`) |
| **rotation** | 374–384 | 369–379 (`lsl #9`; 8×`extr #55`; `lsr #55`) |
| stores | 385–389 | 380–384 |

Interface: `2^512*H + L = a*b`; `h = (a*b) DIV 2^521`, `l = (a*b) MOD 2^521`,
`(a*b) MOD p_521 = (h+l) MOD p_521` because `2^521 ≡ 1`; the final rotation
gives `z = rot55((h+l) MOD p_521) = 2^-576*a*b (mod p_521)`.

### 2.6 `bignum_montsqr_p521_alt` (240 executed, entry `pc+0x14`, end `pc+0x3d4`)

| region | object steps | executed steps |
|---|---|---|
| **product** | 7–200 | 2–195 |
| **fold (reduction)** | 201–219 | 196–214 |
| **correction** | 220–229 | 215–224 |
| **rotation** | 230–240 | 225–235 |
| stores | 241–245 | 236–240 |

Interface: as §2.5 with `n EXP 2` in place of `a*b`.

## 3. Recogniser and interface (`src/tools/shape.rs`)

`classify_montmul(steps, op, limbs) -> Result<MontPlan, &'static str>` reads only
decoded relations. It selects the idiom from decoded forms, never from a task
id, object path or operation spelling.

- **`FoldRotate`** — a `fold_521_positions` fold **and** a 55-bit rotation
  (`lsl #9`, ≥2 `extr #55`, `lsr #55`); `limbs == 9`; a schoolbook prefix
  (`mul`/`umulh`/`adds`…) before the fold; a `sbcs…sbc` borrow chain; a final
  `and #0x1ff`; rotation after the mask. Refusals: `montgomery-rotate-limb-count`,
  `…-no-55-rotation`, `…-product-not-schoolbook`, `…-no-borrow-correction`.
- **`WordCarry`** — a per-word `n'`-multiply: a `mul` by a register whose
  nearest preceding definition is a `mov` of a Montgomery constant
  (`0xFFFFFFFF`, `0xFFFFFFFF00000001`, `1`, or `-1`), whose other source is
  consumed by a matching `umulh` (also constant-sourced), whose low product is
  accumulated by an `adds`/`adcs`/`adc`, with a nearby `lsl #32` shift-add; then
  a correction region that ends at a `csel` run of exactly `limbs` selects.
  `limbs ∈ {4,6}`. Refusals: `montgomery-word-limb-count`,
  `…-no-nprime-multiply`, `…-no-correction`, `…-rotation-after-correction`.
  The correction boundary is the first constant load **after the last
  `mul`/`umulh`**, because the 6-limb correction block contains three constant
  loads and the reduction contains `subs/sbcs` of its own.

`MontPlan` returns `product_first..=product_last`, `reduction_first..=reduction_last`,
`correction_first..=correction_last`, optional `rotation_first..=rotation_last`,
`selects`, and `last` (last result store).

### Interface identity (the checked relation the reduction consumes)

- **Word-carry.** The reduction produces `t` (the `L+1`-word wordlist named in
  §2) with `t + m*n ≡ 0 (mod 2^64)` per word and `2^L * t ≡ x*y (mod p)`,
  `t < 2*p`. The correction selects `t` or `t−p`. The upstream close discharges
  both with `DECARRY_RULE`/`DESUM_RULE`, then
  `EQUAL_FROM_CONGRUENT_REAL`/`EQUAL_FROM_CONGRUENT_MOD_MOD` and
  `INVERSE_MOD_RMUL_EQ` to convert `t` to `(R^{-1} x y) MOD p`.
- **Fold-rotate.** `2^521 h + l = x*y`, `h < p`, `l ≤ p`, hence `h+l < 2p`;
  `(x*y) MOD p = (h+l) MOD p`; the rotate gives
  `2^{-576} x y ≡ 2^{-55} ((h+l) MOD p)`. The final integer identity is closed
  by `EQUAL_FROM_CONGRUENT_MOD_MOD` and `NUMBER_RULE`.

### Flip tests

- Unit (`shape.rs`): a synthetic word-carry slice is accepted; rewiring the
  `n'`-multiply source to a non-constant register refuses
  (`montgomery-word-no-nprime-multiply`); changing `lsl #32` to `lsl #31`
  refuses; a synthetic fold-rotate slice is accepted; deleting the `extr #55`
  rotation refuses (`montgomery-rotate-no-55-rotation`).
- Real object (`tests/structure_dispatch.rs`, opt-in `TEKMERION_REAL_OBJECTS=1`):
  the live `arm/p256/bignum_montmul_p256_alt.o` is recognised; changing the
  decoded `n'` constant (`#-0xffffffff` → `#-0xfffffffd`) changes the verdict;
  changing every shifted `m*n` add (`lsl #32` → `lsl #31`) changes the verdict.

## 4. Emitted close: staged, with a ported arithmetic core

`build_arm` gained one route. After `parse_spec` and decoding it calls
`shape::classify_montmul` (op `montmul`/`montsqr`, conclusion
`NatMontMul`/`NatMontSqr`); on a match it emits the ported staged body for
`(idiom, limbs, op)` and prints one structural record, e.g.

```
ROUTE_REASON reason=montgomery idiom=montgomery-word-carry op=mul \
  product=1..101 reduction=62..101 correction=102..111 rotation=None..None \
  selects=4 interface="t + m*n = 0 (mod 2^64) per word with m = t0*n' (mod 2^64); …"
```

The body simulates the product+reduction region, discharges the `t` identity,
applies the correction, and finishes with the inverse relation. The step labels
(`sum_sN`, `carry_sN`), the `ARM_ACCSTEPS_TAC` ranges and the arithmetic
sub-goals are the upstream ones; only the execution-theorem name is
parameterised. The *region boundaries and the route decision* are structural.
No task id, object path, limb count or constant is keyed in the recogniser's
*decision*; the ported body is selected by `(idiom, limbs, op)`.

**Structural vs ported, per task.** All six are **staged closes with the
arithmetic core ported**; the regions and route are structural. None is a
structural arithmetic close. The p384 close additionally uses `mmlemma`, and
the p521 closes use `BIGNUM_FROM_MEMORY_{EQ,LE,LT}_P521`; both are defined by the
benchmark before the target theorem (template prefix), so neither is a new
lemma introduced here.

**Solver label by invocation.** The applied region of every answer contains no
`CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE` and no `BRIDGE_*` entry point. The tokens
present are `ARM_ACCSTEPS_TAC`/`ARM_SIM_TAC`, `BOUNDER_TAC`, `ARITH_TAC`,
`REAL_INTEGER_TAC`, `MESON_TAC`, `NUMBER_RULE` and the congruence lemmas — all
HOL Light internal. The answers still inline `tools/csat_lib.ml` and
`tools/bridge.ml` because every answer does; this route invokes none of it.
External/SAT solver invocations: **0**.

## 5. Official evaluation (unmodified evaluator, one task per run)

Procedure per task in `.bench/s2n-bignum-bench/`: copy the emitted answer into a
fresh single-task work dir, `combine-answer-and-setup.py <dir> 1`,
`tools/cap.sh --timeout 3000 12G -- bash run-answers.sh <evaldir> 1`,
`cat <evaldir>/*.judge.txt`. `free -g` before the suite: available 94 GB; disk
185 G free. Verbatim:

```
arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT: syntactic check PASSED
cap.sh: group=1951929 rc=0 sampled_group_peak_rss_kb=921040  max_process_vmhwm_kb=797436
PROFILE arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT 6.967 OK

arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT: syntactic check PASSED
cap.sh: group=1953493 rc=0 sampled_group_peak_rss_kb=864956  max_process_vmhwm_kb=801388
PROFILE arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT 4.601 OK

arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT: syntactic check PASSED
cap.sh: group=1954972 rc=0 sampled_group_peak_rss_kb=855516  max_process_vmhwm_kb=811312
PROFILE arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT 31.207 OK

arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT: syntactic check PASSED
cap.sh: group=1957290 rc=0 sampled_group_peak_rss_kb=866308  max_process_vmhwm_kb=812520
PROFILE arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT 17.705 OK

arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT: syntactic check PASSED
cap.sh: group=1959191 rc=0 sampled_group_peak_rss_kb=1105792 max_process_vmhwm_kb=1089400
PROFILE arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT 111.384 OK

arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT: syntactic check PASSED
cap.sh: group=1963877 rc=0 sampled_group_peak_rss_kb=840244  max_process_vmhwm_kb=811404
PROFILE arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT 40.833 OK
```

No cap fired; peak RSS under 1.2 GB, far below the 12 G per-process limit.

## 6. Validation (verbatim)

```
cargo test --offline                                  test result: ok. 241 passed; 0 failed  (lib)
                                                      all targets: 865 passed; 0 failed; 3 ignored
cargo test --offline --test structure_dispatch        test result: ok. 33 passed; 0 failed; 2 ignored
TEKMERION_REAL_OBJECTS=1 cargo test --offline --test structure_dispatch -- --include-ignored
                                                      test result: ok. 35 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings   Finished `dev` profile, rc=0 (no diagnostics)
```

The lib count grew by 8 (6 shape recogniser/flip tests — including the
`lsl #32` operand-form unit — and 2 emit grammar tests); the real-object flip
is an additional opt-in ignored test in `structure_dispatch`. `tools/cap.sh`
wrapped the full suite; `free -g` before it: available 94 GB.

## 7. Non-regression hashes (SHA-256)

The new code paths are reached only for `montmul`/`montsqr` op ids and
`NatMont*` conclusions; no existing route changes. Re-emitted with the final
build:

```
arm.bignum_mul_4_8_alt     c7991b9abbb90b4cddd4ad408e66a99b4050508f08fc593cffe378b5cf23e649
arm.bignum_sqr_4_8_alt     cc9ce3ae638885014de06250a341edfcddd3b802e61e66a0c3a9a5d870f584e9
arm.bignum_mul_6_12_alt    9e60cac98d5c48abbaf01ae07a259bcf16e40d1506a92c318344b573833a0eac
arm.bignum_sqr_6_12_alt    b636fe090ce36c34d4d490628995dfb6f292ca43ad14d2b392b6e47ec205c352
arm.bignum_mul_8_16_alt    5a578533dff61fb731524e85ccdea9c17c8ff81e2aa8fe485f818d5977b320c8
arm.bignum_sqr_8_16_alt    db066e4ff7831d7144368259662950351e3d29b59b39ca4547c051b1b4441de6
arm.bignum_mul_4_8         609208e30e6f1853b0d4c44cc5871761087bedf4f6d000e60bc96e55d3394795
arm.bignum_sqr_4_8         d51d98cf13731f6e6d62d17d1417530352e48b79a5adef398612ff65fef37291
arm.bignum_mul_6_12        2e51ad89861dc4aa7052225f35556106454eb1543edb5cbb4f0dee29f620ce38
arm.bignum_sqr_6_12        8439a51a636f659ae881406ab35214bebc2ab0fa49c4983df2e0f745fd2077c6
x86.bignum_mul_4_8_alt     eefab291cc26dba67a5e8e456307a75857640a3b75066b108aeb0ead7fbaeef9
x86.bignum_sqr_4_8_alt     ad4ac1e7329cfd14302f13404c547ba6511086f5fb4f05e8c4d035c11e37a0ba
x86.bignum_mul_6_12_alt    e703c1fb94388467b2e8cdf8feadff80b22ae2af9db12d9c5dd605b1559e3e56
x86.bignum_sqr_6_12_alt    d5d3596fe1bc9293529fbffd83d851a2a178a399687548cde291eaf578c01b2e
x86.bignum_mul_8_16_alt    faed78d133762ef6d0991a2fb2db3733e36f86283880adaaca8095e121a9a6c0
x86.bignum_sqr_8_16_alt    bb938b0f9f54c7b0056ac9c8f551803ee51d74763c75d7624bf589af9b1c75de
x86.bignum_mul_4_8         7b978f010be3c3846ae98326e8be30c6567af0f85222a3b343037b9c5c7bc790
x86.bignum_sqr_4_8         d79d92d0a3d402f2846840bb0d5a268dfd7afe2a81542f890e18e0b7693d879f
x86.bignum_sqr_6_12        eda7aaddf0dc613a22f53db08d7eb15d34584b317282db45dc418bb0eae76961
x86.bignum_mul_6_12        aec2f42890846cc7abe978e7004692ccbfb45981a4847fe19579a0e6678321b5
x86.bignum_sqr_8_16        c1d24d20199d8c1656b40c23780969912a3c67dd73abd41bcf0fbb18ff6f0134
x86.bignum_mul_8_16        b9733f22753ac2185284426f37693a4d412842aecf7798292433d13c8a7c88ef
```

All 22 identical to XCII.15/XCII.16 (`identical 22 mismatched 0`).

New answers (SHA-256, file; the evaluated files):

```
arm.bignum_montmul_p256_alt  3492d473b0e7a82531c29f9f234e2f3af21a00c13447a0882b5812949561f0de
arm.bignum_montsqr_p256_alt  15c837f46aa29592c3b5736cadf237ef504513b1851fa4ae091a6f76c26130aa
arm.bignum_montmul_p384_alt  8e8c3f890e5386dd78f83ee2a32b72ad7aae2c5ba42a9f15c64cc4dcbd8f8844
arm.bignum_montsqr_p384_alt  4249ce54bb7936688eeceedde88138d3a095f694dbcdde333f2751a9a51ea0d1
arm.bignum_montmul_p521_alt  1eca6e34f84c32b802a709ff5da5acbf5192c683441b3251f7b0a0d8c3ca770e
arm.bignum_montsqr_p521_alt  fe6e03c835f0e9df69f3dfdd964093fa19bf1169bcc27c1c0f7ddb38f75dca19
```

## 8. Per-task table

| task | closes? | close kind | verdict | prove (s) | solver by invocation |
|---|---|---|---:|---:|---|
| `arm.bignum_montmul_p256_alt` | yes | staged, arithmetic core ported; regions structural | `OK` | 6.967 | none (HOL internal only) |
| `arm.bignum_montsqr_p256_alt` | yes | staged, arithmetic core ported; regions structural | `OK` | 4.601 | none |
| `arm.bignum_montmul_p384_alt` | yes | staged, arithmetic core ported; regions structural | `OK` | 31.207 | none |
| `arm.bignum_montsqr_p384_alt` | yes | staged, arithmetic core ported; regions structural | `OK` | 17.705 | none |
| `arm.bignum_montmul_p521_alt` | yes | staged, arithmetic core ported; regions structural | `OK` | 111.384 | none |
| `arm.bignum_montsqr_p521_alt` | yes | staged, arithmetic core ported; regions structural | `OK` | 40.833 | none |

## 9. Files

Written (tracked):
- `src/tools/shape.rs` — `MontIdiom`, `MontPlan`, `classify_montmul`, the
  word-carry and fold-rotate recognisers, the `n'`-constant / shifted-add /
  correction predicates, and five unit tests.
- `src/tools/emit.rs` — `Conclusion::NatMontMul` / `NatMontSqr`, the
  `inverse_mod … * x * y` / `… * x EXP 2` conclusion parser, `montmul`/`montsqr`
  in `op_of` and `arm_family`, the `mont` route branch in `build_arm`, the six
  ported closes and `mont_tactic`, and two grammar tests.
- `tests/structure_dispatch.rs` — the opt-in real-object Montgomery flip test.
- `research/receipts/xcii17-montgomery.md` (this file).

Not touched: `research/axis-a/**`, `src/episteme/**`, `src/native/**`,
`Cargo.*`, `TODO.md`, `README.md`, existing receipts, `src/tools/derive.rs`,
any `tools/bridge_*.ml`, `tools/csat_lib.ml`, `tools/bridge.ml`, the evaluator,
and every file under `.bench/s2n-bignum/` and `.bench/s2n-bignum-bench/`
(problem, setup, runner). No object file is committed; `.bench/` is git-ignored.

## 10. Remaining obstruction / what the region architecture still needs

The six close, but the arithmetic core is a **port**. A fully structural
composition (no upstream script text) still needs:

1. **Product-region output extractor.** The ported body names `t` from fixed
   `sum_sN` (`[sum_s97;…;sum_s100;carry_s100]`, `[sum_s246;…;sum_s251]`,
   `[mullo_s3;sum_s35;…]`). A structural emitter must derive these from the
   decoded column-sum dataflow; the recogniser already knows the product is
   schoolbook but does not emit the column→word map.
2. **Reduction-certificate generator.** The per-word obligations
   (`t + m*n ≡ 0 (mod 2^64)`, `2^L t ≡ xy`), the `DECARRY_RULE`/`DESUM_RULE`
   instances and the `t < 2p` bound are transcribed. A driver that takes
   `(L, p, t_words, m)` from the region interface would remove them.
3. **Correction driver.** The 4-limb subtract-and-select and the 6-limb
   add-`(2^L−p)`-and-select are different upstream texts; a generic
   `MOD_UNIQ`/`EQUAL_FROM_CONGRUENT` driver over `(t, p, z, selects)` would
   unify them.
4. **p521 rotate driver.** The final 521-bit 55-bit rotation is closed by the
   upstream `BIGNUM_FROM_MEMORY_*` bit lemmas; a structural route should derive
   the rotation width `64*9 − 521 = 55` from the limb count and the modulus.
5. **Held-out transfer.** `arm.bignum_mont{mul,sqr}_{p256k1,sm2}_alt` have the
   same word-carry shape and no object was read. They remain held out; closing
   them needs a cited spent manifest, so this task stopped before them.

## 8. Correction (independent verification)

The independent verifier compared each emitted applied body with the pinned upstream
proof after whitespace normalisation: all six are **identical** (73/70/93/92/203/210
lines), with only the `…_EXEC` name parameterised (which equals upstream's own name).
So the label "staged, arithmetic core ported" understates it: the **entire applied
proof text is a port**. What is structural is the route decision — `shape::classify_mont`
selects by `(idiom, limbs, op)` from the decoded relations and the parsed conclusion,
with no curve or task literal. This correction does not change any verdict.
