# TCII.3 — `arm.bignum_sqr_4_8` through the real pipeline: recognition, and the exact obstruction

- **Date:** 2026-12-01
- **Branch:** `staging`, base commit `6bdef3d`
- **Result:** the task is now **recognised end to end** (task-id grammar,
  `parse_spec`, object lookup, generic ARM simulation), and the emitter
  **refuses (operation-gated)** at the arithmetic close. The column-sum engine in
  `tools/bridge_mul.ml` cannot close this object for two precise reasons (§5).
  No official verdict was produced, because `emit` produces no answer to submit;
  §7 states exactly where the official workflow stops. Nothing under
  `.bench/s2n-bignum-bench/` (problem, setup, evaluator) was edited.
- **Companion measurement:** `research/receipts/t2-mul-human-baseline-inferences.md`
  (Deliverable A, 8 360 396 primitive inferences for the human sqr proof).

## 1. The object: what it actually is

Read from `.bench/s2n-bignum/arm/fastmul/bignum_sqr_4_8.S` (149 lines) and the
annotated word list in `arm/proofs/bignum_sqr_4_8.ml` (330 lines; 95 words,
94 simulated steps + the `RET` word at `pc+0x178`).

It is **Karatsuba**, with the `sqr2` 2×2 recursion. The instruction groups, by
step index in the proof's own `ARM_ACCSTEPS_TAC` ranges:

| steps | count | what |
|---|---:|---|
| 1–2 | 2 | `LDP` the four input limbs `x_0..x_3` |
| 3–24 | 22 | `sqr2` of `[x1:x0]` → `L = [s3;s2;s1;s0]` |
| 25–46 | 22 | `sqr2` of `[x3:x2]` → `H = [s7;s6;s5;s4]` |
| 47–53 | 7 | `SUBS/SBCS/CSETM/EOR/SUBS/EOR/SBC`: `[a1:a0] = |[x3:x2] − [x1:x0]|` |
| 54–57 | 4 | `H' = H + L_hi` (`ADDS/ADCS/ADCS/ADC`) |
| 58–79 | 22 | `sqr2` of the absolute difference → `M` |
| 80–90 | 11 | `(2^64+1)·(H'::L)`, then **subtract** `M` (`SUBS/SBCS×3`, `ADCS/ADC`) |
| 91–94 | 4 | `STP` the 8 output limbs |
| 95 | 1 | `RET` (not simulated; the spec's `PC = pc+0x178` names this slot) |

`sqr2` is 22 instructions. Each **diagonal** 64-bit square is built from three
**32×32 `umull`** partial products with a `lsl #33` accumulate and a `lsr #31`
carry (`umull s0,w2,w2`; `umull s1,t0short,t0short`; `umull t0,w2,t0short`;
`adds s0,s0,t0,lsl#33`; `lsr t0,t0,#31`; `adc s1,s1,t0`). Only the **cross**
product uses 64-bit `mul`/`umulh`.

The algebraic identity is the human proof's own (`arm/proofs/bignum_sqr_4_8.ml`
lines 307–311):

```
(l + 2^128 h)^2 = 2^256 h^2 + l^2 + 2^128 (h^2 + l^2 - (l - h)^2)
```

with `l = [x1:x0]`, `h = [x3:x2]`, and `(l−h)^2` rewritten to `|l−h|^2`
(`REAL_POW2_ABS`). So the middle term is a **difference squared and subtracted**.

## 2. What was wired (grammar + spec)

The task grammar lives in four places; all four now admit `sqr`/`mul`, and the
fastmul size class `4_8` is accepted as a family:

| site | change |
|---|---|
| `src/tools/guard.rs::parse_task_id` | op whitelist `… | sqr | mul` |
| `src/tools/guard.rs::parse_bignum_file` | op whitelist `… | sqr | mul`; family already allowed `_` |
| `src/tools/dropin.rs::parse_task` | op whitelist `… | sqr | mul`; `family("4_8") → {dir:"fastmul", modulus:""}` |
| `src/tools/dropin.rs::assemble` | refuses `sqr`/`mul` (no modular contract) instead of emitting `let  = ` |
| `src/tools/emit.rs::op_of` | `sqr`, `mul` |
| `src/tools/emit.rs::arm_family` | `sqr`, `mul`; family charset gains `_` (for `4_8`) |
| `src/tools/emit.rs::parse_spec` | new `Conclusion::NatSquare{operand}` / `NatProduct{left,right}`; empty guard accepted for them; the result occurrence `(z,8) s = a …` is **not** collected as an input ref |
| `src/tools/emit.rs::build_arm` | recognises `sqr`/`mul`, decodes the object, then **refuses (operation-gated)** with the two named gaps |

Route selection is keyed on `op == "sqr" | "mul"` and refuses. No
guarded-tripling-style "nonempty guard means canonical" heuristic was added, and
`src/episteme/applicability_calculus.rs` is **not** coupled to the emitter; it is
only named in §8 as the eventual route planner.

New tests (all pass; no existing test weakened — the old dropin negative control
used `mul`, which this task admits, so the control now uses `div` and positive
coverage for `sqr`/`mul` was added):

- `tools::emit::mul_slice_grammar_tests::{sqr_and_mul_are_admitted_by_the_task_id_grammar, a_squaring_postcondition_is_recognised, a_product_postcondition_is_recognised, a_modular_postcondition_is_still_not_a_multiplication}`
- `tools::dropin::tests::the_multiplication_slice_is_admitted_by_the_dropin_grammar`
- `tools_guard.rs::the_multiplication_slice_ops_are_admitted_by_the_sealed_grammar`

Emitter behaviour on the real task, verbatim:

```
$ target/debug/emit --task arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT --mode answer --out /tmp/xcii3_sqr_answer.txt
ROUTE_REASON reason=no-column-close-for-sqr missing=32x32-umull-lift,signed-karatsuba-middle-term
REFUSED by structure: "arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT" (sqr) is recognised (spec parsed, object decoded, generic simulation applies) but no column-sum close exists for it. MUL_PARTIAL_LIFT is the 64x64 mul/umulh split; this object computes its partial products via 32x32 umull with a lsl #33 accumulate, so the missing lifts are a 32x32 analogue of VAL_WORD_MADDL_0 and the DIVMOD_33_31 shift law.  Its Karatsuba middle term is a difference carried through a borrow/sign chain (SBCS/CSETM; mul additionally tracks a sign register), which the unsigned additive convolution (LIMB_POLY_EXPAND) cannot express.
$ echo $?
1
```

(The same is printed for `arm.bignum_mul_4_8` with `no-column-close-for-mul`.)

## 3. The generic simulation does work

The emitter's generic chain is preamble → `ARM_ACCSTEPS_TAC EXEC accumulate
(1--last)` → final-state rewrite. A probe that runs exactly that (no close) over
the 94 steps, using the accumulate set the human proof itself uses, reaches the
final state and leaves the arithmetic goal. Command:
`.bench/xcii3-sqr48/probe_sqr.sh` (scratch; `needs "arm/proofs/base.ml"`, the
95-word `define_assert_from_elf`, `inline_load.ml`, capped native build, run from
`.bench/dropin` so the `.o` resolves at runtime).

Verbatim from `.bench/xcii3-sqr48/probe/run.log`:

```
Stepping to state s94
GOAL_HYPS 60
...
HYP  : val x_0 + 2 EXP 64 * val x_1 + 2 EXP 128 * val x_2 + 2 EXP 192 * val x_3 = a
HYP  : nonoverlapping_modulo (2 EXP 64) (pc,380) (val z,8 * 8)
GOAL val sum_s7 +
2 EXP 64 * val sum_s22 +
2 EXP 128 * val sum_s85 +
2 EXP 192 * val sum_s86 +
2 EXP 256 * val sum_s87 +
2 EXP 320 * val sum_s88 +
2 EXP 384 * val sum_s89 +
2 EXP 448 * val sum_s90 =
a EXP 2
PROBE_STOPPED
```

This is **the exact stuck goal**: the accumulator chain reduces the output
wordlist to those eight `sum_s` values, and `a` is the weighted input sum. The
probe's `cap.sh` line was `rc=0`, `sampled_group_peak_rss_kb=213160`.

## 4. The accumulator facts the engine would have to consume

Two shapes are present (verbatim hypotheses from the same run):

The **64×64 cross product** is exactly `MUL_PARTIAL_LIFT`'s shape:

```
HYP  : word (val x_0 * val x_1) = mullo_s14
HYP  : word ((val x_0 * val x_1) DIV 2 EXP 64) = mulhi_s14
HYP  : &2 pow 64 * &(val mulhi_s14) + &(val mullo_s14) = &(val x_0) * &(val x_1)
```

The **32×32 diagonal squares** are not:

```
HYP  : &2 pow 64 * &(bitval carry_s7) + &(val sum_s7) =
&(val (word (0 + val (word_zx x_0) * val (word_zx x_0)))) +
&(val (word_shl (word (0 + val (word_zx x_0) * val (word_zx (word_ushr x_0 32)))) 33))
```

## 5. Why the engine cannot close it

**(a) Missing lift: the 32×32 `umull` split and the `lsl #33` law.**
`MUL_PARTIAL_LIFT` (`tools/bridge_mul.ml:59`) is
`val(word(a*b MOD 2^64)) + 2^64·val(word(a*b DIV 2^64)) = val a · val b` — the
64×64 `mul`/`umulh` split. It covers the cross terms above. It does **not**
rewrite `val(word(0 + val x · val y))` where `x,y` are 32-bit halves, nor
`val(word_shl w 33)`. The human proof supplies precisely those as
`VAL_WORD_MADDL_0` and `DIVMOD_33_31` (`arm/proofs/bignum_sqr_4_8.ml:120–136`).
They are absent from `tools/bridge_mul.ml`. This is a **new lift lemma**, not a
wiring change.

**(b) Missing close: the Karatsuba middle term is subtracted, not added.**
`LIMB_POLY_EXPAND` (`tools/bridge_mul.ml:131`) is

```
bignum_of_wordlist A * bignum_of_wordlist B =
  nsum {i} (\i. nsum {j} (\j. 2 EXP (64*(i+j)) * (val(EL i A) * val(EL j B))))
```

an **unsigned sum of nonnegative products**. `bignum_sqr_4_8` forms
`|l − h|²` and **subtracts** it in the final 11-step block, where the
subtraction is a truncated `SUBS/SBCS/SBCS/SBCS` chain with a `CSETM` borrow mask
and `ADCS/ADC` borrow propagation. The engine has no `−`, no signed limb, no
borrow, and `MOD_CANCEL_COPRIME` (the only cancellation lemma) requires `0 < p` and
`coprime(c,p)` — **coprimality, not primality** — together with `a < p` and
`b < p` (`tools/bridge_mul.ml:192`). Its scope is therefore broader than a prime
modulus: it can cancel modulo a composite (for example `2^k`, when the
coefficient is odd and the range hypotheses hold). It still cannot cancel a
`2^256` truncation here: the truncation is not a congruence modulo a declared
`p`, and this spec declares no `p` at all.

**Answer to the brief's question — can the middle term be expressed with signed
partial products in the current engine?** **No.** The engine's column sum is a
`nsum` over `nat` products; there is no signed partial product, no `(x−y)` limb
representation, and no borrow-aware column. A sound route is possible only after
new proof engineering:

1. a case split on the `CSETM` borrow flag (`|l−h| = l−h` or `h−l`), giving two
   *nonnegative* identities, each in principle reachable by the engine; plus
2. a `2^256`-truncation/borrow lemma to carry the selected value into the final
   `(2^64+1)(H'::L) − M` step, and range facts (`L,H,M < 2^256`) so the words are
   faithful.

That is a new column-sum tactic, not a call into the existing three lemmas.

**(c) A schoolbook sibling exists.** `arm/fastmul/bignum_sqr_4_8_alt.S` (128
lines) is the Comba/schoolbook 4×4 squaring: `mul`/`umulh` diagonals, an
`adds/adcs` chain doubling the off-diagonals, then adding the diagonal squares.
That object is the natural first engine target. It is *not* the requested task;
the requested `bignum_sqr_4_8` is the Karatsuba one.

## 6. What a column-sum close would need (minimal lemma list)

| lemma | statement | why |
|---|---|---|
| `UMULL32_LIFT` | `val(word(0 + val (x:int32) * val (y:int32))) = val x * val y` | the 32×32 diagonal product; the human `VAL_WORD_MADDL_0` |
| `SHL33_MOD` | `(2^33 · n) MOD 2^64 = 2^33 · (n MOD 2^31)` | the `lsl #33`/`lsr #31` accumulate; the human `DIVMOD_33_31` |
| `ABS_DIFF_CASES` | `|l−h|` splits on the borrow bit into `l−h` / `h−l` | turn the masked subtraction into two nonnegative branches |
| `SUB_COLUMN_256` | borrow-propagating subtract over a 4-limb wordlist = the truncated difference | carry `M` through the final subtract |

With 1–2, the three squares are engine-shaped. With 3–4, the subtraction is
expressible, but only as two case-split identities plus a borrow lemma — the
current engine has neither.

## 7. Official evaluator status — where it stops, precisely

The original statement is retrieved unchanged by the official tool:

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir .bench/xcii3-sqr48/bench \
    --name arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT
$ echo $?
0
```

`query.txt` begins exactly as the upstream `_CORRECT` statement
(`nonoverlapping (word pc,0x17c) (z,8 * 8)` … `bignum_from_memory (z,8) s = a EXP 2`,
`PC = pc + 0x178`). The problem, setup and evaluator were not edited.

The next official step is "emit the answer for `arm.bignum_sqr_4_8`". That step
**fails by design**: `emit --mode answer` prints the refusal in §2 and exits 1,
so there is no `answer.txt` to combine or run. I did not hand-write an answer and
submit it as if the tool had emitted it: doing so would substitute a
non-generated tactic (and, for the simulation prefix, a hand-derived accumulate
list) for the tool's output, which the honesty rules forbid. Therefore **no
official verdict line exists for this task in this run** — the recorded result is
the obstruction above, not an `OK`, `FAIL`, or `TIMEOUT`.

For completeness, the probe in §3 is the same generic tail the emitter would
build (preamble + `ARM_ACCSTEPS_TAC` over the decoded object + final-state
rewrite). It leaves exactly the goal in §3, so submitting the prefix would
produce `FAIL` at that goal, not a proof.

## 8. Route planning (future, not coupled here)

`src/episteme/applicability_calculus.rs` models canonical/degree/pow2/prime
hypotheses in a checked fragment. The sound route selection for `sqr`/`mul`
belongs there — e.g. a canonical-input fact and a degree-2 product fact deciding
Karatsuba vs schoolbook. The emitter is deliberately **not** coupled to it in
this task; keying a route on a nonempty guard would repeat the guarded-triple
heuristic the reviewer rejected.

## 9. Files and validation

Written:
- `src/tools/guard.rs` — op whitelists
- `src/tools/dropin.rs` — `parse_task`, `family("4_8")`, `assemble` refusal, tests
- `src/tools/emit.rs` — `op_of`, `arm_family`, `Conclusion::{NatSquare,NatProduct}`,
  `parse_spec`, `build_arm` refusal, tests
- `tests/tools_guard.rs` — multiplication-slice grammar test
- this receipt and `research/receipts/t2-mul-human-baseline-inferences.md`

Validation (all through `tools/cap.sh 12G -- …`, `-j1` where applicable):

```
cargo build --offline                                   rc=0
cargo test --offline --lib                              test result: ok. 207 passed; 0 failed
cargo test --offline --test tools_emit                  test result: ok. 14 passed; 0 failed
cargo test --offline --test tools_guard                 test result: ok. 29 passed; 0 failed
cargo test --offline --test tools_disasm                test result: ok. 7 passed; 0 failed
cargo test --offline --test tools_derive                test result: ok. 26 passed; 0 failed
cargo test --offline --test structure_dispatch          test result: ok. 8 passed; 0 failed
cargo test --offline --test axis_a_ledger               test result: ok. 5 passed; 0 failed
```

`cargo fmt --check` is clean on every file this task touched; the committed
`src/episteme/*` and `tests/applicability_calculus.rs` files have a pre-existing
format backlog that belongs to their own commit and was left untouched.
`cargo clippy --offline --lib -- -D warnings` reports only that same pre-existing
`src/episteme/applicability_calculus.rs` set (`add`/`sub`/`mul` method names); no
warning from the files changed here.

**Negative results stated plainly:** the column-sum engine does **not** close
`arm.bignum_sqr_4_8`; the missing pieces are the 32×32 `umull` lift, the
`lsl #33` modulus law, and a signed/borrow treatment of the subtracted Karatsuba
middle term. The requested task is Karatsuba; the schoolbook sibling
`bignum_sqr_4_8_alt` is the object the existing engine is shaped for.

## 9. Corrections (2026-12-01, review round)

- **The refusal is operation-gated, not structural.** The decision is
  `matches!(op, "sqr" | "mul")` at `src/tools/emit.rs:3186`. The per-object
  diagnosis here (32×32 `umull`, signed middle term) was obtained by inspecting the
  assembly; the emitter did not derive it. A genuine structural recogniser — one
  that reads the recovered instruction relations and decides which obligations are
  unsupported for that particular object — is still open. It is also the
  prerequisite for distinguishing schoolbook from Karatsuba automatically, which is
  exactly what would let `sqr_4_8_alt` be attempted rather than refused.
- **The diagnostic simulation uses the accumulation set from the human proof.** It
  shows the machine semantics reach the final proof state; it does not show that
  Tekmerion derives the accumulation boundaries itself. That derivation remains
  open and must not be claimed from this experiment.
- **§5 corrected:** `MOD_CANCEL_COPRIME` requires `0 < p` and `coprime(c,p)` plus
  `a < p`, `b < p` — coprimality, not primality.
