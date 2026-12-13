# XCII.579 — the widening/recursive Karatsuba frontier: reach the recognisers, name the residual

- **Task:** T11.97.4 (largest unlockable cluster from XCII.578: the 14 ARM
  `class=non-schoolbook-instruction` + 4 x86 `neither schoolbook nor mulx`
  `mul`/`sqr` rows).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD
  `e4a8732` (tree clean at start).
- **Result:** **No row emits an answer and settles.** The four ARM target
  families (8_16 `mul`/`sqr`, p521 `mul`/`sqr`) and the four x86 p521 objects
  are each a *different* construction from the two accepted closures; the exact
  structural differences are named in §5. The change delivered here is a
  **strictly smaller, exactly-named residual**: the ARM top-level 8_16/p521
  queries have a symbolic `LENGTH …_core_mc` stop offset that made
  `arm_entry_and_end` refuse, so the Karatsuba recognisers were **never
  attempted** and the refusal was the generic `class=non-schoolbook-instruction`.
  The executed span is now resolved structurally, so the recognisers run and
  report the precise width/recursion gap; a generic diagnostic probe also names
  the SIMD-widened inner product for every variant.
- **Kernel captures:** **0 of 6 used.** No candidate produced an answer file, so
  there was nothing to hand to `tools/sealed_capture.sh`.
- **No sealed/clean claim.** No file under `research/axis-a/**`,
  `research/sealed/**`, `coverage.csv`, `TODO.md`, other `src/`, or any human
  proof was read or written. Only `src/tools/emit.rs` and this receipt were
  written; `.bench/xcii579/**` is git-ignored scratch.

## 0. Environment (recorded before the runs)

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          34          75           0          16          91
Swap:           125          46          78
```

Every build, test, clippy run and sweep went through `tools/cap.sh`. Measured
wrapper lines (verbatim):

```
release build       cap.sh: group=3012402 rc=0 sampled_group_peak_rss_kb=2191984 max_process_vmhwm_kb=2109768
debug build         cap.sh: group=3001876 rc=0 sampled_group_peak_rss_kb=5993488 max_process_vmhwm_kb=3587864
cargo test --lib arith                 cap.sh: group=3003621 rc=0 sampled_group_peak_rss_kb=4167052 max_process_vmhwm_kb=4486492
cargo test --lib constructive_shape_tests  cap.sh: group=3005749 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cargo clippy --all-targets             cap.sh: group=3005802 rc=0 sampled_group_peak_rss_kb=2342084 max_process_vmhwm_kb=1020836
100-variant sweep                      cap.sh: group=3006959 rc=0 sampled_group_peak_rss_kb=20604 max_process_vmhwm_kb=14652
```

No cap fired; peak process was ~4.5 GB under the 8 G test cap.

## 1. Method

Each candidate was emitted once with the release emitter and the resolved
object/query from `.bench/xcii578/manifest.json`; the `ROUTE_REASON` lines and
the final `REFUSED` line were captured. The decoded instruction streams were
read from the committed fixtures (`tests/fixtures/fastmul/decoded/arm/…`) and
`llvm-objdump` (p521, x86). Commands (one per target):

```
target/release/emit     --task <arm task>   --mode answer --out /dev/null \
  --object .bench/s2n-bignum/arm/<dir>/<base>.o --query .bench/xcii578/queries/<task>.txt
target/release/emit_x86 --task <x86 task>   --mode answer --out /dev/null \
  --object .bench/s2n-bignum/x86/p521/<base>.o --query .bench/xcii578/queries/<task>.txt
```

Object instruction mixes (`llvm-objdump -d … | awk … | sort | uniq -c`):

| object | size | notable instruction counts |
|---|---:|---|
| `arm/fastmul/bignum_mul_8_16.o` | 0x7d0 (500 instr) | 24×`mul`/`umulh`, SIMD `uzp1/rev64/uaddlp/umlal/mul v.4s/mov v`, 74×`cneg/csetm/cinv`, `eor`, `cmn` |
| `arm/fastmul/bignum_sqr_8_16.o` | 0x5c4 (369 instr) | SIMD `umull v.2d/usra/sli/shrn/zip1/ext`, `mul`/`umulh`, 32×`cneg/csetm/cinv` |
| `arm/p521/bignum_mul_p521.o` | 0xa8c (675 instr) | 49×`mul`/26×`umulh`, `umull v`, `extr #55`, `extr #9`, `and #0x1ff`, `orr`, `adcs`, 74×`cneg/csetm/cinv` |
| `arm/p521/bignum_sqr_p521.o` | 0x858 (534 instr) | 31×`mul`/18×`umulh`, `umull v`, `umlal`, `extr #9`, `and`, 32×`cneg/csetm/cinv` |
| `x86/p521/bignum_mul_p521.o` | — | 81×`mulx`, 72×`adcx`, 72×`adox`, 9×`sbb`, 8×`shrd`, 2×`and` |
| `x86/p521/bignum_mul_p521_alt.o` | — | 80×`mul`, 164×`adc`, 9×`sbb`, 8×`shrd`, 1×`imul` |
| `x86/p521/bignum_sqr_p521.o` | — | 44×`mulx`, 54×`adcx`, 44×`adox`, 9×`sbb`, 8×`shrd`, 1×`imul` |
| `x86/p521/bignum_sqr_p521_alt.o` | — | 44×`mul`, 123×`adc`, 9×`sbb`, 8×`shrd`, 1×`imul` |

## 2. The span defect that hid the recognisers

For the top-level 8_16 and p521 statements the stop offset is symbolic:

```
arm.bignum_mul_8_16.BIGNUM_MUL_8_16_CORRECT:
  read PC s = word(pc2 + 0xc)
  read PC s = word (pc2 + 0xc + LENGTH bignum_mul_8_16_core_mc)
arm.bignum_mul_p521.BIGNUM_MUL_P521_CORRECT:
  read PC s = word(pc+20)
  read PC s = word (pc + (20 + LENGTH bignum_mul_p521_core_mc))
```

`arm_entry_and_end` returns `Err` for any symbolic `LENGTH` stop (§ xcii13). All
four Karatsuba dispatch sites required `Ok((entry, end)) if end > entry`, so
`classify_karatsuba_sqr/_adk/_mul/_adk` were **never called** and the generic
schoolbook refusal fired. (`arm_entry_and_end` is deliberately left unchanged;
its unit tests — including `a_symbolic_length_pc_offset_is_reported_not_misparsed`
— still expect the `Err`.)

The p521 clauses additionally use a **decimal** entry (`pc+20`), which
`parse_arm_pc_at` (hex `0x` only) does not parse, so even a lenient
`find_arm_pc_symbolic` recovers nothing for p521.

## 3. What was changed (structural key; `src/tools/emit.rs` only)

1. **`karatsuba_executed_last(query, steps)`** — the executed-span end label for
   the recognisers. If the query yields a numeric `(entry,end)` it returns the
   old expression `(end-entry)/4`. Otherwise, when the stop is symbolic and the
   entry is non-zero (the top-level `_CORRECT`/`_UNOPT_CORRECT` prologue skip),
   the span ends at the **last store to the output pointer `[x0`** — the decoded
   relation the postcondition's `bignum_from_memory (z,N)` reads; every later
   instruction is the ABI epilogue the stop offset precedes. A symbolic span at
   entry 0 (the `_CORE_` shape) is left unresolved, because the resolved object
   is the whole function, not the core blob.
2. **`arm_query_entry_bytes`** — a local entry parser accepting both hex
   (`0xc`) and decimal (`20`). It is used only by the helper above, so no other
   route's span parsing changes.
3. The four recogniser dispatch sites now call `karatsuba_executed_last`
   instead of `arm_entry_and_end` directly (same result for numeric spans).
4. **`widening_recursion_residual(steps, input_limbs)`** — a diagnostic probe in
   the existing non-schoolbook refusal branch. If the slice carries both SIMD
   widening ops (operand begins `vN`) of the `umull/umlal/uaddlp/usra/sli`
   family and `cneg/csetm/cinv` signed corrections, it prints
   `ROUTE_REASON reason=widening-karatsuba-recursion detail=half=… / groups=…`
   with counts and `residual=no-simd-32x32-widening-lift`. It names no task id,
   modulus or object, and does not alter any refusal or emission.

No modulus-, size- or task-specific tactic template was added; the recursion
width is read from the parsed input limb count (`half = limbs/2`, `groups =
limbs/3`), not from a name.

The only code change is in `src/tools/emit.rs` (120 insertions, 18 deletions);
no shared lemma, classifier (`src/tools/shape.rs`) or test was touched.

## 4. Emitted tactic excerpt

**None.** No candidate produced an answer file (`rc=1`, `--out` absent), so
there is no emitted tactic to excerpt and no kernel capture to run. This is the
expected outcome for the fallback path: the recognisers are now *reached*, but
each returns a width/recursion refusal before any tactic is built.

## 5. Decoded classification failure per candidate (verbatim `ROUTE_REASON`)

All final `REFUSED` lines remain the generic schoolbook/x86 message; the rows
are still `unsupported`. What is new is the precise `ROUTE_REASON` residual.

### ARM 8_16 `mul` (top-level `_CORRECT` and `_UNOPT_CORRECT`)

```
ROUTE_REASON reason=karatsuba-mul-structure detail=karatsuba-product-block-count
ROUTE_REASON reason=karatsuba-adk-mul-structure detail=karatsuba-adk-mul-half-not-three
ROUTE_REASON reason=modmul-structure detail=modmul-no-pseudo-mersenne-fold
ROUTE_REASON reason=widening-karatsuba-recursion detail=half=4 simd-widen=8 signed-corr=74 scalar-widen=52 residual=no-simd-32x32-widening-lift
ROUTE_REASON reason=signed-magnitude-karatsuba detail=cneg-cinv-sign-register-combine
ROUTE_REASON reason=not-schoolbook-for-mul class=non-schoolbook-instruction
```

### ARM 8_16 `sqr` (top-level `_CORRECT` and `_UNOPT_CORRECT`)

```
ROUTE_REASON reason=karatsuba-sqr-structure detail=karatsuba-square-block-count
ROUTE_REASON reason=karatsuba-adk-sqr-structure detail=karatsuba-adk-square-half-not-three
ROUTE_REASON reason=modmul-structure detail=modmul-no-pseudo-mersenne-fold
ROUTE_REASON reason=widening-karatsuba-recursion detail=half=4 simd-widen=37 signed-corr=32 scalar-widen=36 residual=no-simd-32x32-widening-lift
ROUTE_REASON reason=not-schoolbook-for-sqr class=non-schoolbook-instruction
```

### ARM p521 `mul` (`_CORRECT`, `_UNOPT_CORRECT`)

```
ROUTE_REASON reason=karatsuba-mul-structure detail=karatsuba-mul-limb-count-not-even-or-too-small
ROUTE_REASON reason=karatsuba-adk-mul-structure detail=karatsuba-adk-mul-limb-count
ROUTE_REASON reason=modmul-structure detail=modmul-521-no-borrow-correction
ROUTE_REASON reason=widening-karatsuba-recursion detail=groups=9/3 simd-widen=18 signed-corr=74 scalar-widen=73 residual=no-simd-32x32-widening-lift
ROUTE_REASON reason=signed-magnitude-karatsuba detail=cneg-cinv-sign-register-combine
ROUTE_REASON reason=not-schoolbook-for-mul class=non-schoolbook-instruction
```

### ARM p521 `sqr` (`_UNOPT_CORRECT`)

```
ROUTE_REASON reason=karatsuba-sqr-structure detail=karatsuba-limb-count-not-even-or-too-small
ROUTE_REASON reason=karatsuba-adk-sqr-structure detail=karatsuba-adk-square-limb-count
ROUTE_REASON reason=modmul-structure detail=modmul-521-no-borrow-correction
ROUTE_REASON reason=widening-karatsuba-recursion detail=groups=9/3 simd-widen=49 signed-corr=32 scalar-widen=43 residual=no-simd-32x32-widening-lift
ROUTE_REASON reason=not-schoolbook-for-sqr class=non-schoolbook-instruction
```

The `_CORE_CORRECT` / `_UNOPT_CORE_CORRECT` variants (entry 0, symbolic span)
keep the two generic lines but **do** now print the
`widening-karatsuba-recursion detail=…` probe, because the probe is not gated on
the span. The recognition (`karatsuba-*-structure`) is only reached for the
top-level `_CORRECT`/`_UNOPT_CORRECT` rows.

### x86 p521 (unchanged by this task; recorded for the cluster)

```
x86.bignum_mul_p521      ROUTE_REASON reason=not-schoolbook-for-mul class=widen-multiply
                         ROUTE_REASON reason=not-mulx-dual-carry detail=sign-extraction
x86.bignum_mul_p521_alt  ROUTE_REASON reason=not-schoolbook-for-mul class=widen-multiply
                         ROUTE_REASON reason=not-mulx-dual-carry detail=widen-multiply
x86.bignum_sqr_p521      ROUTE_REASON reason=not-schoolbook-for-sqr class=widen-multiply
                         ROUTE_REASON reason=not-mulx-dual-carry detail=widen-multiply
x86.bignum_sqr_p521_alt  ROUTE_REASON reason=not-schoolbook-for-sqr class=widen-multiply
                         ROUTE_REASON reason=not-mulx-dual-carry detail=widen-multiply
```

## 6. The scheme identified (and why it is out of reach here)

| family | outer scheme | inner scheme | exact residual |
|---|---|---|---|
| ARM 8_16 `mul` | signed Karatsuba/ADK at **half = 4** (two 4-limb products + sign-magnitude difference + magnitude product + `(1+B^4)` recombination) | 4×4 ADK product whose 2-limb products use **SIMD 32×32 widening** (`mul v.4s`/`uaddlp`/`shl`/`umlal`/`mord v`) and scalar `umulh`, with `cneg/csetm/cinv` signed corrections | `karatsuba-product-block-count` (not the 33-mnemonic 2×2 `mul2x2`); `karatsuba-adk-mul-half-not-three` (ADK close is 3-limb-halves only); no SIMD widening lift |
| ARM 8_16 `sqr` | direct 4-limb half squares + doubled signed 4×4 cross (half = 4) | SIMD `umull v.2d`/`usra`/`sli`/`shrn`/`zip1`/`ext` for the 2-limb sub-squares | `karatsuba-square-block-count` (not the 22-mnemonic `sqr2`); `karatsuba-adk-square-half-not-three`; no SIMD widening lift |
| ARM p521 `mul`/`sqr` | **9 limbs = 3 groups of 3** (odd, so not a 2-half split) | 3-limb-group products with SIMD inner + signed corrections; reduction is a carry-propagating `extr #9`/`and #0x1ff`/`orr` pseudo-Mersenne fold with the borrow carried through `adcs` | `karatsuba-*-limb-count-not-even-or-too-small` (9 is odd); `karatsuba-adk-*-limb-count`; `modmul-521-no-borrow-correction` (the fold close wants a post-fold `sbcs`/`sbc` conditional subtract; this object's `sbcs` chain is the Karatsuba correction *before* the fold, and the fold itself is mask-based) |
| x86 p521 `mul` (non-alt) | 9-limb product via **`mulx` + `adcx`/`adox` dual carry** | legacy 64×64 `mulx` products + fold-rotate reduction (`shrd`, `sbb`, `and`) | schoolbook `widen-multiply`; mulx recogniser `sign-extraction` (the `and`/`shrd`/`sbb` reduction ops). No x86 p521 modmul route exists. |
| x86 p521 `sqr`/`*_alt` | `mulx`/legacy `mul` product + p521 fold | same reduction | `widen-multiply`; no x86 p521 modmul route. |

**Verdict.** None of these is the accepted 4_8/6_12 construction at a larger
width. The 8_16 families are a *recursive* Karatsuba (half = 4) whose inner
product is a **SIMD 32×32 widening** operation; the p521 families are an odd
**3-group** split (not a half split) and their reduction is a mask fold, not the
`sbcs` conditional subtract the existing modmul close proves. The accumulator
engine and the `BRIDGE_*`/`ADK_36_TAC` identities the closes lift are the scalar
`mul`/`umulh` relations; a sound close needs a **SIMD 32×32 widening lift**
(`umull v.2d`, `uaddlp`, `umlal`, `usra`, `sli`) and, for p521, a mask-fold
reduction close. Neither exists, and both are new proof assets beyond a
structural key. **So the correct answer for this task is "stop after the
diagnosis", with the named residual above.**

## 7. Non-regression (verbatim; final release binary)

```
x86 madd answer      ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927   169177 B
x86 p256_alt answer  bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7     2054 B
```

Four ARM demont partial answers (`TEKMERION_PARTIAL=1 … --mode partial`, `--spent`
for the held-out ids):

```
p256    f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638
p256k1  0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40
sm2     43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7
p521    eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7
```

Accepted Karatsuba 4x8/6x12 emissions — byte-identical to the pre-change HEAD
binary (`target/debug/emit`, built before this edit; `cmp` IDENTICAL), so the
absolute files match the current HEAD, not the older XCII.15 record (the shared
library preamble has grown since):

```
arm.bignum_mul_4_8   dc2031410cfdea4de7e5f3c05dee2ae9a279ea5e274aa13a3c57ef91059e0f6e
arm.bignum_sqr_4_8   9519526e3496102482cd7a37bcea4e7840edb2e8c66bfe64551ba9707ca3ccb4
arm.bignum_mul_6_12  b2bb697b8e19668fde7dab84f4339fba8e5756a0ba3652df137ee470523c3f5f
arm.bignum_sqr_6_12  b3b926675c489f63c786922ba8cb4dd537a0ed39ba804774e58cb28199c37678
```

Test and lint gates:

```
cargo test --offline --lib arith                    test result: ok. 342 passed; 0 failed
cargo test --offline --lib constructive_shape_tests test result: ok. 21 passed; 0 failed
cargo test --offline --lib                          test result: ok. 968 passed; 0 failed; 0 ignored
cargo clippy --offline --all-targets -- -D warnings Finished, rc=0 (no diagnostics)
```

100-variant sweep (`bash .bench/xcii570/sweep_debug.sh .bench/xcii579/sweep
.bench/xcii464/answer`, post-change debug emitter, byte-compared to the frozen
baseline):

```
schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
```

**Pre-existing failure, not caused by this change.**
`cargo test --offline --test structure_dispatch` reports
`the_classifier_source_names_no_routine_and_no_field_constant` failing with
`classifier source contains "task"`. That test reads `src/tools/shape.rs` line 18
(`… is outside this task's allowlist …`), which is in HEAD and unmodified here
(`git diff --stat HEAD -- src/tools/shape.rs` is empty). It is not one of this
task's mandated gates; it is recorded rather than weakened or edited.

## 8. Working-tree state

```
$ git status --short
 M src/tools/emit.rs
?? research/receipts/xcii579-widening.md

$ git diff --stat
 src/tools/emit.rs | 138 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----------
 1 file changed, 120 insertions(+), 18 deletions(-)
```

`.bench/xcii579/` (answers, `diag/`, `gates/`, `sweep/`) is git-ignored scratch;
no object file, opam switch or benchmark artefact is committed.

## 9. Honesty notes

- **No closure, no verdict, no sealed claim.** 0 kernel captures were run
  because no candidate emitted an answer. The 18 rows remain `unsupported`.
- The change is a **diagnostic/reachability** extension, not an arithmetic close.
  It makes the existing recognisers *reachable* for symbolic-span top-level ARM
  queries and names the exact structural gap; it does not add a tactic.
- The p521 `_CORE_` rows still stop at the generic schoolbook message; only the
  `widening-karatsuba-recursion` probe fires for them. The two `_CORRECT`/`_UNOPT_CORRECT`
  rows per family get the full width/recursion residual.
- The x86 p521 rows are unchanged: they need a p521 x86 modmul route (product +
  mask fold) that does not exist, plus a widened mulx recogniser (the reduction
  `and`/`shrd`/`sbb` trip the current `sign-extraction` refusal).
- The `structure_dispatch` failure above is pre-existing in HEAD.
