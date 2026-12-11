# XCII.519 — generalising the inner-body accumulator close for the substituted goal (T11.90.17, Piece B)

Task: T11.90.17 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.
Predecessors: XCII.517 (`research/receipts/xcii517-substitution-close.md`),
XCII.518 (`research/receipts/xcii518-initial-doubling.md`).

This receipt records Piece B of the XCII.517 boundary: the inner-body
accumulator conservation obligation of the two-operand address-build
substitutions. It shows the exact subgoal, the instrumentation that located the
non-firing close, the generic fix (a positional split of the accumulator
conjunct), the digest comparison, the kernel verdicts for all 38 address-build
variants, and the exact remaining residual. It claims **no checked verdict that
the kernel did not print `status=checked` for**, and names the 16 variants that
stop at a smaller, exact terminal residual.

Verdict up front: **the accumulator (Piece B) closes for all 38 address-build
variants.** **22/38 close fully** (`===CLOSED===`, `status=checked`, `hyp=0`,
`frees=0`, `mask=1,2,3`, conclusion digest equal to the object's own
`--derive-expected`). **16/38 stop at a smaller exact residual** — the terminal
`PASS_CLOSE`/`prove_pi` product identity — because the **derived pointer facts
(`read R11 s0`, `read R12 s1`)** are not in scope for those address-build shapes.
The standard `madd`, all 50 schedule answers and the 12 xor-only substitution
answers are **byte-identical**.

---

## 0. Resource record

```
$ free -g          # at the start of the kernel sweep
               total        used        free      shared  buff/cache   available
Mem:             125          67          46           0          12          57
Swap:            125          76          48
$ free -g          # after the sweep
               total        used        free      shared  buff/cache   available
Mem:             125          51          61           0          11          73
$ df -h /mnt/1tb_kingston | tail -n 1
/dev/nvme1n1p1  1.3T  1.2T   76G  95% /mnt/1tb_kingston
```

Availability gate: `57 GiB ≥ 3 × 3 G = 9 GiB`; disk `76 G ≥ 3 G`. Every kernel
run was one process at a time under `tools/cap.sh --timeout 2400 3G --` and the
inner `sealed_capture.sh --cap 3G --timeout 2400`. The kernel peak stayed around
560–620 MiB (`sampled_group_peak_rss_kb`), far below the 3 G cap. No cap fired,
no OOM.

---

## 1. Reproduction and the exact subgoal

Variant 000 is reproduced byte-for-byte from the current HEAD emitter
(`ea3e2e63d19d7bb1eca007ff43d52335cadd24e1d0d083882af4b63c5d832bee`, 171975 B,
equal to XCII.518) with

```
target/debug/emit_x86 --object \
  .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_000.o \
  --query .bench/xcii464/query/instruction_substitution_000.query \
  --theorem BIGNUM_MADD_CORRECT --op madd --mode answer --out .bench/xcii519/answers/000.answer
```

and kernel-checked (`.bench/xcii518/sealed_000/verdict.transcript`). The single
remaining subgoal is the inner-body accumulator (verbatim from the residual):

```
`val sum_s4 +
 18446744073709551616 * val sum_s5 +
 340282366920938463463374607431768211456 * val sum_s6 +
 6277101735386680763835789423207666416102355444464034512896 *
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j) =
 18446744073709551616 * h0 +
 l0 +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))`
```

This goal is **byte-identical** to the standard `madd`'s inner-body accumulator
conjunct (`ARM1GOAL` = `PRE` proved by running the standard and the substituted
answers with a goal-dump instrumented into the body block; the two
`string_of_term`s diff to nothing).

---

## 2. Instrumentation and root cause

The close does **not** go through `EQUAL_FROM_CONGRUENT_REAL` for either shape:
the standard never prints the template's `YMARK1/2/3`, and `std.diag` confirms
`EQUALGOAL` receives the *terminal existentials*, not the accumulator. The real
close is `MATCH_MP_TAC NESTED_PASS_STEP` on the accumulator, which leaves the
pass-carries witness (`?plo hp k1 k2 a13 a14 a15. …`) that the appended
`PASS_CLOSE` / `TOTAL_EQ` (`prove_eq`, `prove_bound`, `prove_cs6`, `final_close`)
discharges. This is the same route in both shapes.

Instrumenting the substituted body block (`.bench/xcii519/sealed_000_*`):

* `PRE` (before `REPEAT CONJ_TAC THEN (chain)`) is the identical 6-conjunct
  postcondition `[accumulator; c4-prefix; progress bound; pointer word_add;
  word_sub; modulo]`, the same order the standard uses.
* `POSTMATCH` (immediately after `MATCH_MP_TAC NESTED_PASS_STEP`) is the
  pass-carries existential — the match fires.
* `AFTERBLOCK` (immediately after the block) is the **raw accumulator** again.

So `MATCH_MP_TAC NESTED_PASS_STEP` *does* fire and produces the terminal goal,
but the substituted shape-dispatch arm

```
TRY (MATCH_MP_TAC NESTED_PASS_STEP) THEN (<EQUAL core>)
```

runs the *unguarded* `EQUAL_FROM_CONGRUENT_REAL` core (XCII.495 made it
unguarded so the arm would fail and fall through the `ORELSE` chain on a
non-accumulator conjunct). The core fails on the existential, the whole
`THEN`-arm raises, and HOL **rolls the arm back to its input — the raw
accumulator — discarding the terminal witness**. A single-arm control
(`(MATCH THEN ALL_TAC) ORELSE ALL_TAC`) keeps the witness; the multi-arm
`ORELSE` dispatch does not. The standard's positional `THENL` arm
`TRY(TRY(MATCH) THEN TRY(EQUAL))` guards the core with `TRY`, so the witness
survives to `PASS_CLOSE`.

There is no missing fact, no different term shape and no wrong instantiation in
the accumulator goal itself; the defect is purely the **guard on the core inside
the shape-dispatch arm** that the substituted path used.

---

## 3. The fix (generic; positional split, no routine special case)

`src/tools/emit.rs`, the substituted branch of `body_conjuncts`. The accumulator
conjunct is always first (`Preservation component=accumulator` opens the
postcondition for every decoded shape), so split it off positionally with the
**same guarded arm the standard `THENL` path already uses**, and leave the shape
`ORELSE` dispatch for the remaining conjuncts only:

```diff
     let body_conjuncts = if x86
         && substituted_address
         && acc_mode != ConstructionMode::StrictCertificate
     {
         format!(
-            " THEN REPEAT CONJ_TAC THEN ({accumulator_conjunct} ORELSE {body_c4_raw} ORELSE {body_bound} ORELSE {body_ptr} ORELSE {body_word_sub} ORELSE {body_modulo} ORELSE ALL_TAC)"
+            " THEN CONJ_TAC THENL [ TRY({body_accumulator}); REPEAT CONJ_TAC THEN ({accumulator_conjunct} ORELSE {body_c4_raw} ORELSE {body_bound} ORELSE {body_ptr} ORELSE {body_word_sub} ORELSE {body_modulo} ORELSE ALL_TAC) ]"
         )
     } else if x86 {
```

`body_accumulator` is the already-computed guarded arm
`TRY (MATCH_MP_TAC NESTED_PASS_STEP) THEN (TRY(<EQUAL core>))`; `accumulator_conjunct`
is the existing unguarded shape-dispatch arm, now only ever applied to
non-accumulator conjuncts (where it fails cleanly and the `ORELSE` chain
continues). The standard `madd`, the schedule variants and the xor-only
substitutions take the other branches and are untouched.

The change names no task, routine, register or step count. It reuses the exact
close the standard already uses; the accumulator goal is identical across
builds and the terminal close does not depend on the pointer/address facts in
scope.

---

## 4. Digest comparison

Baseline: the XCII.518 emitter state (`.bench/xcii518/sweep_new.json`, which
reproduces the XCII.517 digests). New: the fixed emitter
(`.bench/xcii519/sweep_new.json`). Both produced by `.bench/xcii503/sweep.py`
over the frozen XCII.464 inputs.

```
schedule_reordering: total=50 changed=0
  changed indices: []
instruction_substitution: total=50 changed=38
  changed indices: [0, 1, 2, 3, 4, 5, 9, 10, 11, 12, 14, 16, 17, 18, 19, 20,
                    22, 23, 24, 25, 26, 27, 28, 32, 33, 35, 37, 38, 39, 40,
                    41, 42, 44, 45, 46, 47, 48, 49]
  unchanged indices: [6, 7, 8, 13, 15, 21, 29, 30, 31, 34, 36, 43]   # the 12 xor-only
```

* **The standard x86 `madd` is byte-identical:**
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` (169,177 B).
* **All 50 schedule answers are byte-identical** (`changed=0`).
* **The 12 xor-only substitution answers are byte-identical** — indices
  `6,7,8,13,15,21,29,30,31,34,36,43` (they take the `lea` branch, so
  `substituted_address` is false and they keep the standard `THENL` path).
* **The 38 changed answers are exactly the address-build family** (all the
  variants whose `substituted_address` is true).

Selected before/after digests (before = XCII.518, after = this fix):

| idx | before (XCII.518) | after (fix) | bytes |
| --- | --- | --- | --- |
| 000 | `ea3e2e63d19d7bb1eca007ff43d52335cadd24e1d0d083882af4b63c5d832bee` | `5c98b5f204595976c2c275e762fee0356e351d029b8944c0fb03a8f0f733810d` | 171975→181401 |
| 004 | `c0afb41ce762cf461ba164e167d87d7c9ad90800d5ae703995d7f2b2aee3b096` | `a46ef94a58a820a86b18bb11f7efc395e1e2e3337c1e9dcfa06a424a1538c228` | 170919→180345 |
| 006 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | 169234 |

(The address-build answers grow because `CONJ_TAC THENL [ …; REPEAT CONJ_TAC THEN (…)
]` prints the accumulator arm and the shape chain twice; the xor-only and
standard paths do not take this branch.)

---

## 5. Kernel verdict table (all 38 address-build variants)

Sequentially, one process at a time, under `3G`, timeout 2400. Invocation:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/instruction_substitution_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_NNN.o \
    --answer .bench/xcii519/answers_new/NNN.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii519/sealed_new_NNN
```

**Rate: 22/38 close fully** (`status=checked`, `hyp=0`, `frees=0`,
`mask=1,2,3`); **16/38 stop at one smaller exact residual**. The
**accumulator subgoal of §1 is gone from every one**.

| class | kernel verdict | count | indices |
| --- | --- | --- | --- |
| closed | `===CLOSED=== status=checked hyp=0 frees=0 mask=1,2,3` | **22** | 000 001 003 004 005 009 011 012 017 018 019 020 024 025 026 028 035 040 044 046 047 049 |
| residual | 1 subgoal = the terminal product identity (below) | **16** | 002 010 014 016 022 023 027 032 033 037 038 039 041 042 045 048 |

Sample closed verdicts (verbatim, `===VERDICT===` lines):

```
000 status=checked conclusion_sha256=9c385de55ccbd76c3fb31f1195f9b95f4f412a546b81c5d0e7b93674d491e5cf hyp=0 frees=0 axiom_mask=1,2,3
001 status=checked conclusion_sha256=9c385de55ccbd76c3fb31f1195f9b95f4f412a546b81c5d0e7b93674d491e5cf hyp=0 frees=0 axiom_mask=1,2,3
004 status=checked conclusion_sha256=ed8049cd9c22535a0c62b642e2d32ae2a45e0e57175c095c48d6a4cd04d83984 hyp=0 frees=0 axiom_mask=1,2,3
035 status=checked conclusion_sha256=a748fae2475c091519e27604a17ee3c70d6c295ba157a3b39b4828c02bfc649d hyp=0 frees=0 axiom_mask=1,2,3
049 status=checked conclusion_sha256=ab0b740db66d1b7b6327a57a408212f9af14510b5104b35d8b6f65e98c4dff67 hyp=0 frees=0 axiom_mask=1,2,3
```

**The checked conclusions are the objects' own statements, not the standard's.**
Each substituted object moves the instruction bytes, so the statement's
`read RIP s = word (pc + N)` and `BUTLAST bignum_madd_tmc` differ from the
standard and the canonical digest is object-specific. `--derive-expected`
confirms it for the sampled objects:

```
000 --derive-expected -> 9c385de55ccbd76c3fb31f1195f9b95f4f412a546b81c5d0e7b93674d491e5cf   (proved: same)
001 --derive-expected -> 9c385de55ccbd76c3fb31f1195f9b95f4f412a546b81c5d0e7b93674d491e5cf   (proved: same)
004 --derive-expected -> ed8049cd9c22535a0c62b642e2d32ae2a45e0e57175c095c48d6a4cd04d83984   (proved: same)
035 --derive-expected -> a748fae2475c091519e27604a17ee3c70d6c295ba157a3b39b4828c02bfc649d   (proved: same)
```

The sealed `adjudicate` still reports `ConclusionMismatch`
(`expected 00dd0e49… [the standard object's statement] found 9c385de5…`) and,
with a corrected statement CSV, `ObjectMismatch` (`expected 2cd7c6ce… [the
standard object] found 85484871…`) — because the evidence binding is keyed to
the **standard** task/object, which a byte-mutated `.text` cannot carry. The
kernel verdict (`status=checked`, `hyp=0`, `frees=0`, `mask=1,2,3`) and the
`--derive-expected` match are the accepted evidence here.

---

## 6. Required commands (verbatim tails)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 911 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s
cap.sh: group=2187288 rc=0 sampled_group_peak_rss_kb=2907156 max_process_vmhwm_kb=2944440

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s
cap.sh: group=2188880 rc=0 sampled_group_peak_rss_kb=7636824 max_process_vmhwm_kb=3314300

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.06s
cap.sh: group=2191776 rc=0 sampled_group_peak_rss_kb=2759596 max_process_vmhwm_kb=943308
```

The library suite is 911 passed; the tools suite is 171 passed (no test added or
weakened). Clippy is clean.

```
$ git --no-optional-locks status --short
 M research/axis-a/evidence-keys.csv
 M src/tools/emit.rs
?? research/receipts/xcii519-accumulator-close.md
```

`research/axis-a/evidence-keys.csv` was already modified before this task and
was not touched. The only task change is `src/tools/emit.rs` (the substituted
`body_conjuncts` positional split, §3); this new receipt is untracked. Kernel
work and the sweep JSONs live under the git-ignored `.bench/xcii519/`. Nothing
was committed or pushed.

---

## 7. Boundary and the exact remaining residual

* **Piece B is done.** The inner-body accumulator (§1) closes for all 38
  address-build variants; it is the terminal `NESTED_PASS_STEP` recurrence whose
  pass-carries witness `PASS_CLOSE`/`TOTAL_EQ` discharges. 22/38 go all the way
  to `status=checked`.

* **The 16 residual variants stop at one smaller, exact terminal residual — the
  `prove_pi` product identity** (`PI_FAILED: Failure("ISPECL")`). For example,
  variant 002 (`.bench/xcii519/sealed_new_002/verdict.transcript`):

  ```
  nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
   (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) =
   nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)}
   (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) +
   val (read (memory :> bytes64
        (word_add (read R11 s0) (word (8 * val (word (i' + 1)))))) s0) *
   val (read (memory :> bytes64 (read R12 s1)) s1)
  ```

  This is strictly smaller than the accumulator: it is the last decomposition
  step the terminal close needs.

* **The missing piece is the derived pointer facts for those 16 shapes.** The 22
  closed variants carry, in the inner-body hypotheses,
  `read R11 s0 = word_add (word y) (…)` and
  `read R12 s1 = word_add (word x) (…)` (e.g.
  `.bench/xcii518/sealed_000/verdict.transcript` hypotheses 41/42/45/46). In the
  16 residual variants those hypotheses are **absent** (`grep 'read R11 s0 ='
  …sealed_new_002/…` is empty), so `prove_pi`'s `dest_read64` sees the product
  address as the nested `word_add (read R11 s0) (…)` / `read R12 s1` and
  `BIGDIGIT_BYTES64_VAL`'s `ISPECL` fails. Extending
  `derive_pointer_components_x86` (XCII.517's recogniser) to cover those exact
  address-build shapes — the same generic address grammar, no new lemma — is the
  next step; it does not need any change to the standard-bytes-locked
  `PASS_CLOSE`/`prove_pi`. That is XCII.517 §6 Piece-A breadth, not Piece B.

* **No claim without a checked verdict.** 22 variants are `status=checked` with
  the object's own derived conclusion; 16 are reported at their exact smaller
  residual. Nothing is claimed for the 16 beyond that residual. The standard and
  all 50 schedule answers (and the 12 xor-only) are byte-identical (§4).
