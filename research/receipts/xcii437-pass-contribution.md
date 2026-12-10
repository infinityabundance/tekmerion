# XCII.437 — the pass-contribution existential: witness constructor proven, sealed integration reverted

Branch `staging`, base commit `8146163` (`T11.73: seal the x86 pointer init arms; product bridge is the last residual`). This receipt reports a **negative sealed result with a positive arithmetic side-result**: the pass-contribution witness constructor is proved in the kernel with `hyps=0`, but the sealed unit that appends it to the candidate **reverted** (its `TRY` guard) and left the original existential unchanged. No `CheckedVerdict` was produced; neither acceptance rung landed in the sealed run.

## 1. Status

* **Claimed:** the full hypothesis context at the residual is reproduced and read (§3). The witness construction `MADD_PASS_CARRIES` is proved with `hyps=0` in the stamped kernel (§4). The sealed unit that appends the constructor compiles, links and runs to a clean exit, but the appended tactic raises during application and the `TRY` guard restores the goal, so the sealed residual is **the original existential unchanged** (§6). ARM is byte-identical (`3bee1769…`, 123568 B); `cargo test --offline --lib` is 865 passed; no cap fired.
* **Not claimed:** a `CheckedVerdict`; a reduced sealed residual; that `TOTAL_DIGIT` is proved (its final matching step did not complete, and it is not used by the constructor); `tools/check_kernel_library.sh` (HOL budget exhausted — §7).
* Two things are separate and must not be conflated: the **constructor lemma** is a checked kernel theorem (`hyps=0`), and the **sealed reduction** — appending that lemma to the candidate so the residual becomes the constructor's premises — was attempted and **reverted**.

## 2. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          39          23           0          62          85
Swap:            125           1         124
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  106G  92% /mnt/1tb_kingston
```

One HOL process at a time. Reused the stamped kernel `.bench/hol-light-stamp3`, the x86 library `.bench/xcii34/gen`, the frozen statement `.bench/xcii339/x86madd/query.txt`, and the object `.bench/s2n-bignum/x86/generic/bignum_madd.o`. Artefacts were written only under `.bench/xcii437/`. Every allocating command ran through `tools/cap.sh` (the sealed unit under `12G`, the builds/tests under `8G`). Every `free -g` check before a run showed ≥ 23 GB free (well above `3 × 12G`).

## 3. The full hypothesis context at the residual

The residual is exactly the goal-stack printed by the XCII.436 sealed unit (`.bench/xcii436/sealed10/verdict.transcript`, lines 22117–22946) and reproduced by this task's sealed run (`.bench/xcii437/sealed2/verdict.transcript`, lines 22123–22952). The **full 272-hypothesis stack** is in those transcripts; the decisive hypotheses are quoted verbatim here.

The goal (unchanged):

```
`exists plo hp k1 k2 a13 a14 a15.
     18446744073709551616 = 2 EXP 64 /\
     340282366920938463463374607431768211456 =
     18446744073709551616 * 18446744073709551616 /\
     6277101735386680763835789423207666416102355444464034512896 =
     340282366920938463463374607431768211456 * 18446744073709551616 /\
     a13 +
     18446744073709551616 * a14 +
     340282366920938463463374607431768211456 * a15 =
     18446744073709551616 * h0 + l0 /\
     plo + 18446744073709551616 * hp =
     nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
     (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) /\
     a13 + plo = val sum_s4 + 18446744073709551616 * k1 /\
     a14 + hp + k1 = val sum_s5 + 18446744073709551616 * k2 /\
     a15 + k2 =
     val sum_s6 +
     18446744073709551616 *
     nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j)`
```

The context lines that name the quantities the goal is built from (verbatim; indices are the transcript's):

```
 36 [`val (read R13 s0) + 2 EXP 64 * val (read R14 s0) + 2 EXP (2 * 64) * val (read R15 s0)
      + 2 EXP (3 * 64) * nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)} (\j. c4 j)
      = 2 EXP 64 * h0 + l0
      + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)}
        (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))`]
 37 [`forall t. t < MIN (i + 1) m - ((i + 1) - n) - (i' + 1) ==> c4 t = 0`]
 38 [`i' + 1 <= MIN (i + 1) m - ((i + 1) - n)`]
 39 [`h0 < 2 EXP 64`]
 40 [`l0 < 2 EXP 64`]
 41 [`read R11 s0 = word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8))`]
 42 [`read R12 s0 = word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1))))`]
 45 [`read R12 s1 = word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1))))`]
 46 [`read R11 s1 = word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8))`]
 92 [`&2 pow 64 * &(val mulhi_s2) + &(val mullo_s2) =
      &(val (read (memory :> bytes64 (word_add (word y)
           (word ((8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608)
                  + 8 * val (word (i' + 1)))))) s0))
      * &(val (read (memory :> bytes64 (word_add (word x)
           (word (8 * (MIN (i + 1) m - (i' + 1)))))) s1))`]
 162 [`&2 pow 64 * &(bitval carry_s4) + &(val sum_s4) =
       &(val (read R13 s1)) + &(val mullo_s2)`]
 163 [`read R13 s4 = sum_s4`]
 198 [`&2 pow 64 * &(bitval carry_s5) + &(val sum_s5) =
       &(val (read R14 s1)) + &(val mulhi_s2) + &(bitval carry_s4)`]
 199 [`read R14 s5 = sum_s5`]
 232 [`&2 pow 64 * &(bitval carry_s6) + &(val sum_s6) =
       &(val (read R15 s1)) + &(bitval carry_s5)`]
 233 [`read R15 s6 = sum_s6`]
 36/47/103 (at s0, s1, s3): the inner pass conservation quoted above.
```

The rest of the stack (0–35, 43–71, 73–91, 93–161, 164–231, 234–271) is the `s0 … s7` simulation of the decoded ten-instruction inner body (`mov/mul/add/adc/adc/dec/jne` plus the two `lea` pointer setups) and the outer-loop frame and overflow equation; it is reproduced in the cited transcripts and is not re-typed here. In particular hypothesis 47 is the same conservation at `s1`, hypothesis 37 is the `c4`-zero prefix, and hypotheses 41/42/45/46 are the two decoded pointer facts (already carried by the inner invariant).

## 4. Witness choice and the proven constructor

The residual is the premise set of `NESTED_PASS_STEP` with `Pc = 0`, `prod = P`, `Cin = B*h0 + l0`, `a13b/a14b/a15b = val sum_s4/sum_s5/sum_s6`, `k3 = Σ c4`. The natural division witnesses are

```
plo = P MOD B            hp  = P DIV B
a13 = l0                 a14 = h0                 a15 = 0
k1  = (l0 + P MOD B) DIV B
k2  = val sum_s6 + B * (Σ_{j<L} c4 j)
```

with `B = 2 EXP 64`, `P = nsum {j | j < MIN (i+1) m - ((i+1)-n) - i'} (bigdigit b … * bigdigit a …)`. The constructor that consumes them is

```
MADD_PASS_CARRIES:
  !B B2 B3 h0 l0 P S4 S5 S6 C PM PH K1.
    B = 2 EXP 64 /\ B2 = B*B /\ B3 = B2*B /\
    P = PH*B + PM /\ l0 + PM = S4 + B*K1 /\
    S4 < B /\ S5 < B /\ S6 < B /\
    B*h0 + l0 + P = S4 + B*S5 + B2*S6 + B3*C
    ==> ?plo hp k1 k2 a13 a14 a15.
          B = 2 EXP 64 /\ B2 = B*B /\ B3 = B2*B /\
          a13 + B*a14 + B2*a15 = B*h0 + l0 /\
          plo + B*hp = P /\
          a13 + plo = S4 + B*k1 /\
          a14 + hp + k1 = S5 + B*k2 /\
          a15 + k2 = S6 + B*C
```

It is pure `num` arithmetic: `plo+…=P` is `DIVISION`; the two carry equations are `NUM_RING` over the additive chain; the witness is `PM,PH,K1,S6+B*C,l0,h0,0`. **It was proved in the stamped kernel with `hyps=0`** (development run, §6). Its ring atoms are plain variables (never `P MOD B` applications — `NUM_RING` fails with "find" on application atoms; that is why the lemma is parameterised by `PM`/`PH`/`K1`).

Applying `MADD_PASS_CARRIES` to the residual reduces it to its premises: the total conservation
`B*h0 + l0 + P = S4 + B*S5 + B2*S6 + B3*C` (equivalently, the top carry `bitval carry_s6 = 0` and the last-term split `P = Σ_{j<L-1} f j + M`), the digit split `l0 + P MOD B = S4 + B*((l0+P MOD B) DIV B)`, `P = P DIV B*B + P MOD B`, and the three `val` bounds. The two substantive premises are the **total conservation** and the **digit split**; both are named goals, strictly smaller than the existential.

The digit split follows from the total by a modular reduction (`TOTAL_DIGIT`, §6) plus `DIVISION` reorientation; `TOTAL_DIGIT`'s statement was formed and its ring step succeeded, but its final `MOD_MULT_ADD`/`S4 MOD B` matching step did not complete in the development session and it is **not** relied on here.

## 5. The appended closing tactic

The candidate `.bench/xcii436/x86.candidate2.answer` (the XCII.436 candidate with the pointer arms) is wrapped as

```
<original answer>
THEN
(TRY
 <closing>)
```

so the closing runs on the one residual goal and, on any failure, `TRY` restores it unchanged. The closing extracts the terms from the goal (`strip_exists`, `conjuncts`, `lhs/rhs/lhand/rand`), builds `P MOD B`, `P DIV B`, `(l0 + P MOD B) DIV B`, re-proves `MADD_PASS_CARRIES` in the sealed context (renamed `qB … qK1` to avoid the prelude's AVX `K1` component), then

```
SUBGOAL_THEN <total conservation> (fun th ->
  MATCH_MP_TAC (ISPECL [...] MADD_PASS_CARRIES) THEN
  REPEAT CONJ_TAC THENL
   [NUM_REDUCE; NUM_REDUCE; NUM_REDUCE; DIVISION; ALL_TAC; bound; bound; bound; th])
```

The `ALL_TAC` is the digit-split premise; the `SUBGOAL_THEN` is the total conservation. Had it applied, the residual would be exactly `{total conservation, digit split}`. The full text is `.bench/xcii437/closing.ml`; the assembled answer is `.bench/xcii437/x86.answer` (`sha256=94c12577af363a834a1182a928d723b103ce054b5e6df64777bc58a8ffdc4ca9`, 141704 B).

## 6. Development runs and the sealed run (verbatim)

### 6.1 Development (in-stamped-kernel) runs

The witness constructor was tested standalone against the stamped image (core `num` arithmetic, no prelude):

```
$ tools/cap.sh --timeout 900 12G -- bash -c "cat .bench/xcii437/helper_test.ml | .bench/hol-light-stamp3/hol.sh"
...
val MADD_PASS_CARRIES : thm =
  |- forall B B2 B3 h0 l0 P S4 S5 S6 C PM PH K1.
         B = 2 EXP 64 /\ B2 = B * B /\ B3 = B2 * B /\
         P = PH * B + PM /\ l0 + PM = S4 + B * K1 /\
         S4 < B /\ S5 < B /\ S6 < B /\
         B * h0 + l0 + P = S4 + B * S5 + B2 * S6 + B3 * C
         ==> (exists plo hp k1 k2 a13 a14 a15. ... )
#   MADD_PASS_CARRIES_OK
val it : unit = ()
# hyps=0
```

The same session reported `TOTAL_DIGIT` unbound (its final matching step failed) and is not used. `MOD_DIV_ID` (re-oriented `DIVISION`) was defined in the same session.

### 6.2 Sealed run (absolute workdir)

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --answer .bench/xcii437/x86.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii437/sealed2
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1740811 rc=0 sampled_group_peak_rss_kb=477296 max_process_vmhwm_kb=477296
```

The kernel ran to a clean exit; the residual is **the original existential**, count `1 subgoal (1 total)`:

```
===RESIDUAL===
1 subgoal (1 total)
...
`exists plo hp k1 k2 a13 a14 a15.
     18446744073709551616 = 2 EXP 64 /\ ... /\`   (identical to §3)
===END===
```

No `===TACTIC EXCEPTION===` and no `ANSWER_EXCEPTION` was printed; the appended tactic raised inside the `TRY`, which restored the goal. The exact raising subgoal could not be isolated: the six-invocation HOL budget was exhausted. The host-likely loci are the `MATCH_MP_TAC (ISPECL … MADD_PASS_CARRIES)` unification or one of the premise discharges (`DIVISION` match, `val` bound, or the `SUBGOAL_THEN` total identity). **This is recorded as a reverted attempt, not a reduction.**

A prior sealed attempt (`.bench/xcii437/sealed1/`) raised at construction with the prelude name clash `K1 has type (x86state,(64)word)component, it cannot be used with type num`; the `q`-renaming fixed that, and the final unit constructs cleanly.

### 6.3 HOL invocation ledger

4 development runs (`helper_test` v1–v4) + 2 kernel-running sealed attempts (`sealed1` construction clash, `sealed2` revert) = **6 kernel HOL invocations**. The budget is exhausted; the stop condition applies.

## 7. Controls (no regression)

ARM byte-identity (non-HOL; `emit` only):

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii437/arm.answer
wrote .bench/xcii437/arm.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
$ sha256sum .bench/xcii437/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii437/arm.answer
$ wc -c .bench/xcii437/arm.answer
123568 .bench/xcii437/arm.answer
```

Library tests (non-HOL):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 865 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=1743265 rc=0 sampled_group_peak_rss_kb=2889380 max_process_vmhwm_kb=2962492
```

`tools/check_kernel_library.sh` was **not run**: it is a seventh HOL invocation and the budget is six. It is recorded as **not run**, not as passing. The kernel library is not touched by this task; the sealed unit's recorded library digests (§6.2 manifest) still match the committed ones (`x25_prelude_x86.cmx 8c775dd4…`, `x25_defs.cmx e78b3c4b…`), and no file under the kernel library, prelude, `positional.rs`, the exit/pointer code, `research/axis-a/**`, `TODO.md`, `CLAIMS.md`, or the construction record was edited.

## 8. Files changed and git state

```
$ git --no-optional-locks status --short
?? research/receipts/xcii437-pass-contribution.md
$ git --no-pager diff --stat
(empty; no tracked file modified)
```

Written (all under the git-ignored `.bench/xcii437/`): `closing.ml`, `x86.answer`, `arm.answer`, `helper_test.ml`, `sealed1/`, `sealed2/`. The only tracked addition is this receipt. Nothing was committed or pushed.

## 9. What remains, and why

1. **Apply the constructor in the sealed unit.** The constructor is proved (`hyps=0`); the sealed application reverted for an undiagnosed reason. The next run should instrument the closing (print before `MATCH_MP_TAC`, before each premise) to identify the raising step — a diagnostic build, which the six-invocation budget did not allow.
2. **Total conservation** (`B*h0 + l0 + P = S4 + B*S5 + B2*S6 + B3*C`). From hypotheses 36/162/198/232 and the product identity 92 this is the recurrence total; it is equivalent to the top carry `bitval carry_s6 = 0`, which needs the `c4`-bound (`c4 (L-1) = 0` via `C4_PREFIX_INDEX`, already in the candidate's scope) plus the `ACC_BOUND_3WORD` window. This is the single substantive arithmetic fact still to derive from the decoded inner-loop semantics.
3. **Digit split** (`l0 + P MOD B = val sum_s4 + B*((l0 + P MOD B) DIV B)`). Follows from the total by `TOTAL_DIGIT` (modular reduction) and re-oriented `DIVISION`; `TOTAL_DIGIT`'s statement is formed but its final matching step needs tightening (`MOD_MULT_ADD`/`S4 MOD B`).
4. **Product bridge at the last term.** The total step uses `P = Σ_{j<L-1} f j + M` with `M = mullo + B*mulhi`; the pointer facts 41/42/45/46 plus `BIGDIGIT_BYTES64_VAL` identify the two loads with `bigdigit a (MIN(i+1)m-(i'+1))` and `bigdigit b (i - (MIN(i+1)m-(i'+1)))`, which is the `j = L-1` term. This is why the task's step 3 applies only when the last term is a single product — here the prefix is multiplied out, so the division witnesses (not a single-product bridge for all of `P`) are correct.

No claim of closure is made. A `CheckedVerdict` requires a sealed residual of 0; a fallback requires the sealed residual to be the named total-conservation/digit-split goals. In the run recorded in §1–§9 the sealed residual remained the original existential; **§10 supersedes that status**: a diagnostic run named the failing step, a one-line local fix was applied, and the sealed residual became exactly the two named arithmetic goals (fallback reached).

## 10. Resume: diagnostic, local fix, two-goal fallback

This section supersedes the sealed status of §1/§6/§9. Budget granted for the resume: 5 HOL invocations; 3 were used (`diag3`, `fixed1`, `check_kernel_library`), the ARM control is non-HOL, 2 remain unused.

### 10.1 Instrumentation (T11.71.4)

The appended closing (`closing.ml`) was replaced by an instrumented copy (`closing_diag.ml`): `print_string` markers before `MATCH_MP_TAC`, after the split, before each of the nine premises and after the last; each premise wrapped as `tac ORELSE (fun g -> print FAILED_k; print goal; ALL_TAC g)`; and the outer bare `TRY` replaced by `closing ORELSE (fun g -> print_string "PASS_CARRIES_STEP_FAILED"; print goal; ALL_TAC g)`. The candidate is otherwise byte-identical. The assembled diagnostic answer is `.bench/xcii437/x86.diag3.answer` (`sha256=1572addb…`, 142841 B).

### 10.2 Diagnostic sealed run (`.bench/xcii437/diag3/`)

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --answer .bench/xcii437/x86.diag3.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii437/diag3
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1748659 rc=0 sampled_group_peak_rss_kb=477220 max_process_vmhwm_kb=477220
```

The markers (verbatim, `.bench/xcii437/diag3/verdict.transcript` lines 22123–22156):

```
PASS_CARRIES_ENTER
PASS_CARRIES_EXTRACTED_BT=18446744073709551616
PASS_CARRIES_EXTRACTED_PT=nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
(\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))
PASS_CARRIES_EXTRACTED_TOTAL=(18446744073709551616 * h0 + l0) +
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
(\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) =
((val sum_s4 + 18446744073709551616 * val sum_s5) +
 340282366920938463463374607431768211456 * val sum_s6) +
6277101735386680763835789423207666416102355444464034512896 *
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j)
PASS_CARRIES_MATCH
PASS_CARRIES_SPLIT
PASS_CARRIES_PREMISE_1_numB
PASS_CARRIES_PREMISE_2_numB2
PASS_CARRIES_PREMISE_3_numB3
PASS_CARRIES_PREMISE_4_div
PASS_CARRIES_PREMISE_5_split
PASS_CARRIES_PREMISE_6_bound4
PASS_CARRIES_PREMISE_7_bound5
PASS_CARRIES_PREMISE_8_bound6
PASS_CARRIES_PREMISE_9_total
PASS_CARRIES_PREMISE_FAILED_9_total
PASS_CARRIES_FAILED_GOAL=18446744073709551616 * h0 +
l0 +
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
(\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) =
val sum_s4 +
18446744073709551616 * val sum_s5 +
340282366920938463463374607431768211456 * val sum_s6 +
6277101735386680763835789423207666416102355444464034512896 *
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j)
PASS_CARRIES_DONE
PASS_CARRIES_DONE
```

**Exact failing step: premise 9 (`total`).** Every other premise succeeded — in particular the re-oriented `DIVISION` (premise 4) and the three `val` bounds (6–8). The failure is a pure **associativity mismatch / term-identity** failure of `MATCH_ACCEPT_TAC th`: the hand-built `totaltm` was left-associated,

```
(18446744073709551616 * h0 + l0) + P      (* extracted TOTALtm *)
```

while the instantiated constructor's own premise is right-associated,

```
18446744073709551616 * h0 + l0 + P        (* FAILED_GOAL *)
```

(structurally `B*h0 + (l0 + P)`; likewise the right-hand side), so `aconv` failed. This is a `SUBGOAL_THEN` term-construction defect, not an arithmetic one.

### 10.3 The local fix

Build the named total goal **from the instantiated lemma itself** so it is alpha-identical to the premise `MATCH_MP_TAC` will demand:

```
let mth = ISPECL [bt;b2t;b3t;h0t;l0t;pt;s4t;s5t;s6t;ct;pmt;pht;k1t] MADD_PASS_CARRIES in
let antecedent = fst (dest_imp (concl mth)) in
let totaltm = el 8 (conjuncts antecedent) in
... SUBGOAL_THEN totaltm (fun th -> MATCH_MP_TAC mth THEN REPEAT CONJ_TAC THENL [...; MATCH_ACCEPT_TAC th])
```

No other change was made; the candidate is otherwise byte-identical. The fixed answer is `.bench/xcii437/x86.fixed.answer` (`sha256=ba6a0d8d…`, 141776 B).

### 10.4 Fixed sealed run (`.bench/xcii437/fixed1/`) — fallback reached

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --answer .bench/xcii437/x86.fixed.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii437/fixed1
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1751230 rc=0 sampled_group_peak_rss_kb=478812 max_process_vmhwm_kb=478812
```

The residual is now **`2 subgoals (2 total)`**, and the existential is discharged. The two named goals, verbatim (`.bench/xcii437/fixed1/verdict.transcript`):

Digit-0 split (premise 5, the intentional `ALL_TAC`):

```
`l0 +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) MOD
 18446744073709551616 =
 val sum_s4 +
 18446744073709551616 *
 (l0 +
  nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
  (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) MOD
  18446744073709551616) DIV
 18446744073709551616`
```

Total conservation (the `SUBGOAL_THEN`):

```
`18446744073709551616 * h0 +
 l0 +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) =
 val sum_s4 +
 18446744073709551616 * val sum_s5 +
 340282366920938463463374607431768211456 * val sum_s6 +
 6277101735386680763835789423207666416102355444464034512896 *
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j)`
```

**Acceptance rung: fallback.** No `CheckedVerdict` (residual is 2, not 0). The existential with seven witnesses is reduced to these two concrete arithmetic goals; the constructor `MADD_PASS_CARRIES` and the pointer facts are consumed, and `plo/hp/a13/a14/a15/k1/k2` are fixed by the sealed unit.

### 10.5 Controls (resume)

Kernel library (HOL invocation 3):

```
$ tools/cap.sh --timeout 1800 12G -- tools/check_kernel_library.sh
  30 expected, 30 printed
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=1753417 rc=0 sampled_group_peak_rss_kb=39972 max_process_vmhwm_kb=6228
```

ARM byte-identity (non-HOL):

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii437/arm.resume.answer
wrote .bench/xcii437/arm.resume.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
$ sha256sum .bench/xcii437/arm.resume.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii437/arm.resume.answer
$ wc -c .bench/xcii437/arm.resume.answer
123568 .bench/xcii437/arm.resume.answer
```

Library tests (non-HOL, from the preceding session): `test result: ok. 865 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`. No cap fired on any resume run.

### 10.6 What remains (the two named goals)

Only the two goals of §10.4 remain; both are the decoded inner-loop conservation the earlier analysis named:

1. **Total conservation** — equivalent to the top carry `bitval carry_s6 = 0`. From hypotheses 36/162/198/232 and the product identity 92, with the last-term split `P = Σ_{j<L-1} f j + M`, the `c4`-bound (`c4 (L-1) = 0` via `C4_PREFIX_INDEX`, in scope) and the `ACC_BOUND_3WORD` window.
2. **Digit-0 split** — the low-word carry/incoming-digit relation; follows from the total by the modular reduction (`TOTAL_DIGIT`, whose ring step passed but whose final `MOD_MULT_ADD` match was not completed) plus re-oriented `DIVISION`, or directly from `hyp 36/162` and `mullo ≡ f(L-1) (mod B)`.

Closing these two would give `0` residuals and thus a `CheckedVerdict`; neither was attempted with the remaining budget, which the brief directs to `check_kernel_library.sh` and the ARM control.

### 10.7 Repository state

HEAD was `d12079e` (the orchestrator's commit of the §1–§9 record) at resume. The resume wrote only under the git-ignored `.bench/xcii437/` and appended this section; no `TODO.md`, `research/axis-a/**`, `CLAIMS.md`, kernel library, `positional.rs`, or exit/pointer code was edited. Nothing was committed or pushed by this agent.

## 11. Second resume: digit-0 split attempted; not closed (2 goals remain)

This section supersedes the "remaining" note of §10: the budget granted was 6 HOL invocations, all six were used (4 development `split_test` runs, 1 sealed candidate `.bench/xcii437/fixed2/`, 1 kernel check); ARM is non-HOL. **No `CheckedVerdict`**, and the two named goals are **not** closed — the validated two-goal fallback stands.

### 11.1 What was proved

* `MOD_DIV_ID` (`~b=0 /\ r = n MOD b /\ q = n DIV b ==> n = r + b*q`) is now a checked kernel theorem, `hyps=0` — the re-oriented `DIVISION`/`MOD` join used by the split.
* `SPLIT_FROM_TOTAL` — the digit-0 split derived from the total conservation via `MOD_MULT_ADD`/`MOD_ADD_MOD`/`MOD_LT` — was written and nearly proved; **one `MATCH_ACCEPT_TAC` step still fails** (`Failure("ACCEPT_TAC")`), so it is not a theorem.

Development command (repeated, plain HOL):

```
$ tools/cap.sh --timeout 300 12G -- bash -c "cat .bench/xcii437/split_test.ml | .bench/hol-light-stamp3/hol.sh"
val MOD_DIV_ID : thm = |- forall n b r q. ~(b = 0) /\ r = n MOD b /\ q = n DIV b ==> n = r + b * q
#   MOD_DIV_ID_OK
Exception: Failure "ACCEPT_TAC".      (* inside SPLIT_FROM_TOTAL *)
```

### 11.2 Sealed candidate `.bench/xcii437/fixed2/`

The fixed closing attempts the split **fail-closed**: `SPLIT_FROM_TOTAL` is wrapped in `try Some (prove …) with e -> print …; None`, and if it is unavailable (or its application fails) the tactic leaves the split open (`SPLIT_LEMMA_UNAVAILABLE` / `SPLIT_STEP_FAILED`), with the whole attempt under `one ORELSE fallback`. Answer `sha256=9c7189861c1ca83f19ad48721d0858c6310e0e5ccbb187fb55c74e35c3dca617`, 146722 B.

```
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1790831 rc=0 sampled_group_peak_rss_kb=564556 max_process_vmhwm_kb=564620
```

The transcript prints the failure and keeps the fallback:

```
SPLIT_LEMMA_EXN: Failure("ACCEPT_TAC")
SPLIT_LEMMA_UNAVAILABLE
===RESIDUAL===
2 subgoals (2 total)
```

The residual is **unchanged** from §10.4: the digit-0 split and the total conservation, both quoted there. The existential remains discharged; the split-attempt did not reduce the count.

### 11.3 Controls (second resume)

```
$ tools/cap.sh --timeout 1800 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=1793233 rc=0 sampled_group_peak_rss_kb=39676 max_process_vmhwm_kb=6172

$ sha256sum .bench/xcii437/arm.resume2.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii437/arm.resume2.answer
$ wc -c .bench/xcii437/arm.resume2.answer
123568 .bench/xcii437/arm.resume2.answer
```

No cap fired.

### 11.4 What remains, and the honest blocker

* **GOAL 1 (digit-0 split).** `SPLIT_FROM_TOTAL` is complete except for one `MATCH_ACCEPT_TAC` term-match inside the `MOD_MULT_ADD`/`MOD_ADD_MOD` reduction. The next run should put a marker on each `MATCH_ACCEPT` (as `diag3` did for the pass premises) to name the exact mismatched term, then fix the re-association. It was **not** closed in this budget.
* **GOAL 2 (total conservation).** Not attempted this resume. It remains the bounded derivation from hypotheses 36/162/198/232 and product 92: convert the three real carry identities to `num`, split `P` at the last term `f(L-1) = mullo + B*mulhi` (`BIGDIGIT_BYTES64_VAL` + pointer facts 41/42/45/46 + `hyp 92`), show `c4 (L-1) = 0` (`C4_PREFIX_INDEX`), and show the top carry `bitval carry_s6 = 0` from the `ACC_BOUND_3WORD` window. Then `NUM_RING` over the nat carry chain yields the total.

No closure is claimed. The fallback remains the two named goals of §10.4.

### 11.5 Repository state

HEAD `7701b6d` at resume; the resume wrote only under git-ignored `.bench/xcii437/` and appended this section. `git status --short` / `git --no-pager diff --stat` after appending:

```
$ git --no-optional-locks status --short
 M research/receipts/xcii437-pass-contribution.md
$ git --no-pager diff --stat
 research/receipts/xcii437-pass-contribution.md | ... (this section)
```

No `TODO.md`, `research/axis-a/**`, `CLAIMS.md`, kernel library, `positional.rs`, or exit/pointer code was edited; nothing was committed or pushed.

## 12. Third resume: digit-0 split closed; residual is one goal

This section supersedes §11. Budget: 5 HOL invocations, all used (3 development `split_diag2` runs + 2 sealed candidates `fixed3`, `fixed4`); ARM is non-HOL. **Goal 1 (the digit-0 split) is closed and the sealed residual is `1 subgoal`** — the total conservation. No `CheckedVerdict`.

### 12.1 The instrumented `MATCH_ACCEPT_TAC` (verbatim)

`dbg_accept label th` prints `DBG[label] GOAL=<concl of goal>`, `DBG[label] RULE=<concl of th>` and then `MATCH_ACCEPT_TAC th`. The first failure (`split_diag2`, run 1):

```
DBG[APMOD] GOAL=(b * h0 + l0 + pp) MOD b = (s4 + b * (s5 + b * s6 + b2 * cc)) MOD b
DBG[APMOD] RULE=(\x. x MOD b) (b * h0 + l0 + pp) =
                   (\x. x MOD b) (s4 + b * (s5 + b * s6 + b2 * cc))
Exception: Failure "ACCEPT_TAC".
```

The mismatch is a **beta-redex**: `AP_TERM \x. x MOD b` produces `(\x. x MOD b)(…)` (not beta-reduced), while the goal is `(…) MOD b`. Fix: rewrite the subgoal with the already-established factored equation instead of `AP_TERM`.

Second failure after that fix (run 2):

```
DBG[COMB] GOAL=(b * h0 + l0 + pp) MOD b = s4 MOD b
DBG[COMB] RULE=(l0 + pp) MOD b = s4 MOD b
Exception: Failure "ACCEPT_TAC".
```

That is a **subgoal-term typo**: the `REWRITE_RULE` yields `(l0 + pp) MOD b = s4 MOD b`, not `(b*h0+l0+pp) MOD b = …`. Fix: use the term the rewrite actually produces (and drop the now-redundant transfer step).

With those two fixes, `split_diag2` (run 3) reports every `DBG` GOAL==RULE and:

```
#   SPLIT_FROM_TOTAL_OK
# split_hyps=0
```

### 12.2 Sealed candidate `.bench/xcii437/fixed3/` — the duplicate-total defect

First sealed run with the fixes: SPLIT closed but the residual was `2 subgoals`, **both** the total conservation (not total+split). Cause: `split_tac` was defined outside `fun th` and closed `SPLIT_FROM_TOTAL`'s **8th premise (the total equation)** with `ALL_TAC`, leaking it as a goal equal to the `SUBGOAL_THEN` total. Fix: make `split_tac th` and close that premise with `MATCH_ACCEPT_TAC th`.

### 12.3 Sealed candidate `.bench/xcii437/fixed4/` — Goal 1 closed

Answer `sha256=54113fb36f2eaf2c5508041145388e35bb06d0d7ea23aba8760c3d91a38b14f7`, 146370 B.

```
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1805418 rc=0 sampled_group_peak_rss_kb=504516 max_process_vmhwm_kb=504516
```

The residual is now **`1 subgoal (1 total)`** — the digit-0 split is discharged:

```
`18446744073709551616 * h0 +
 l0 +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) =
 val sum_s4 +
 18446744073709551616 * val sum_s5 +
 340282366920938463463374607431768211456 * val sum_s6 +
 6277101735386680763835789423207666416102355444464034512896 *
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j)`
```

So the reduction chain is now `existential → 2 goals → 1 goal` (the total conservation). No `SPLIT_LEMMA_*` marker printed in `fixed4`, i.e. `SPLIT_FROM_TOTAL` proved and applied.

### 12.4 Controls (third resume)

ARM byte-identity (non-HOL):

```
$ sha256sum .bench/xcii437/arm.resume3.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii437/arm.resume3.answer
$ wc -c .bench/xcii437/arm.resume3.answer
123568 .bench/xcii437/arm.resume3.answer
```

`tools/check_kernel_library.sh` was **not re-run this resume**: the five granted HOL invocations were all spent on Goal 1 (three development diagnostics + two sealed candidates). The kernel library was not edited; the last run of the check (§11.3) reported `===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)`. No cap fired.

### 12.5 What remains

* **GOAL 2 (total conservation)** — the single remaining goal, verbatim in §12.3. It was not attempted (budget exhausted). The recorded plan stands: real→`num` conversion of hits 162/198/232, the last-term split `P = Σ_{j<L-1} f j + (mullo + B*mulhi)` from `BIGDIGIT_BYTES64_VAL` + pointer facts 41/42/45/46 + hyp 92, `c4 (L-1) = 0` via `C4_PREFIX_INDEX`, `bitval carry_s6 = 0` via `ACC_BOUND_3WORD`, then `NUM_RING` over the nat carry chain.

No closure is claimed: a `CheckedVerdict` still requires this last goal discharged.

### 12.6 Repository state

HEAD `c1269af` (the orchestrator's commit of §11) at resume. The resume wrote only under git-ignored `.bench/xcii437/` and appended this section. All three fixes are confined to the git-ignored closing artefact; no `TODO.md`, `research/axis-a/**`, `CLAIMS.md`, kernel library, `positional.rs`, or exit/pointer code was edited; nothing was committed or pushed.

## 13. Fourth resume: scope corrected and tactic built; still reverts (Stack overflow); budget exhausted

This section supersedes §12.4–§12.6. Budget: 6 HOL invocations, **all used** (2 development `hol.sh` runs + 4 sealed kernel runs `fixed6`–`fixed9`; the `fixed5` sealed run was a compile-time failure and consumed no HOL kernel run). **No `CheckedVerdict`; no sealed reduction was achieved this resume** — the last sealed residual is still the unchanged total-conservation goal, because the appended tactic reverted on a `Stack overflow`. The controls (non-HOL) were run and pass.

### 13.1 A decisive scope finding

The earlier attempts appended the closing with `<candidate> THEN <closing>`, which places `closing` **outside** the candidate's own `let`-chain. The generated lemmas `c4`, `C4_PREFIX_INDEX`, `ACC_BOUND_3WORD`, `MADD_EXIT_SUM_BOUND`, `BIGDIGIT_BYTES64_VAL` are defined *inside* that chain (the candidate answer is one big `let … in …` whose body is the tactic), so they are **not visible** to a sibling `THEN`. Two sealed runs (`fixed5`, `fixed6`) exposed this as `Unbound value MADD_EXIT_SUM_BOUND` / `Unbound value C4_PREFIX_INDEX`.

The fix is to splice the closing **inside the candidate's outermost parentheses**, i.e. replace the final `)` of `x86.candidate2.answer` with `THEN <closing> )`. That makes the assembly `<let … in ((tactic) THEN closing)>`, so the closing is evaluated in the same scope and the local lemmas are visible. `fixed7`–`fixed9` use this splice and the unit **compiles and runs to a clean kernel exit** (`rc=0`), confirming the scope fix.

### 13.2 The closing tactic built (`.bench/xcii437/closing_v5.ml`)

`closing_v5.ml` extends the proven existential-closing of `closing_v4.ml` with a `total_tac` that parses the total-conservation goal, locates the decisive hypotheses, and applies the proven ring lemma:

* `CARRY2/CARRY3/CARRYM` — real→`num` conversion of the carry identities (hyp 162/198/232) and the product identity (hyp 92), via `REAL_OF_NUM_POW/MUL/ADD/EQ`. **All three verified `hyps=0` in the bare stamped kernel.**
* `TOTAL_EQ` — the ring combination (carries + conservation + `C'=0` + `P=P'+M` ⇒ `S4+B*S5+B2*S6+B3*cs6 = B*h0+l0+P`), by `NUM_RING`. **Verified `hyps=0`.**
* `CS6_ZERO` — `S4+B*S5+B2*S6+B3*cs6 = B*h0+l0+P ∧ B*h0+l0+P < B3 ⇒ cs6=0`, by `ASM_CASES`/`LE_MULT2`. **Verified `hyps=0`.**
* `P_TOTAL_BOUND` — `B*h0+l0+P < B3` from `h0,l0<B` and `P ≤ (B−1)^3`. **Verified `hyps=0`.**
* `PARTIAL_SUM_BOUND` — the partial-window analogue of `MADD_EXIT_SUM_BOUND` (re-proved locally because the library version is candidate-local): `nsum{k<W} (bigdigit b … * bigdigit a …) ≤ (2^64−1)^3` for any `W = (MIN(SUC i)m−(SUC i−n))−j`.
* `SPLIT_GENERIC` — the last-term split via `NSUM_CLAUSES_NUMSEG_LT` (definition validated; the `ISPEC`-on-a-conjunction typo in the first dev run was identified and corrected to `SPEC … (CONJUNCT2 …)`).
* Term extraction is nesting-robust: an `adds` flattener walks the top-level `+` chain (the sealed goal's right-hand side is **right-associated**, which the earlier `rator o rator` extraction could not parse), and `ac_accept` bridges left-vs-right association with a terminating `ADD_ASSOC` right-normalisation (a first `AC ADD_AC` attempt overflowed).
* Every premise is discharged behind `ORELSE (print marker; ALL_TACTIC)` so a partial result degrades to a named residual rather than reverting.

### 13.3 Sealed results (verbatim, `fixed7`–`fixed9`)

Scope-splice run `fixed7` (`x86.v9.answer`, closing with `AC ADD_AC`):
```
TOTAL_TAC_EXN: Stack overflow
===RESIDUAL===
1 subgoal (1 total)
```
`ADD_ASSOC`-normalisation run `fixed8` (`x86.v10.answer`):
```
TOTAL_TAC_EXN: Stack overflow
1 subgoal (1 total)
```
`findh`-guarded run `fixed9` (`x86.v11.answer`):
```
TOTAL_TAC_EXN: Stack overflow
1 subgoal (1 total)
```

In all three the kernel ran to a clean exit (`rc=0`) and the adjudicator refused with `MissingVerdict` (no explicit verdict, as the residual is non-empty). The residual is **byte-identical to §12.3** — the total-conservation goal — so the tactic **reverted in full**; no `PEQ*`, `BOUND_EXN`, `CG_FAILED` or `FINAL_FAILED` line appeared, which locates the overflow before any premise tactic runs (eager extraction / `frees` traversal of the deep state-simulation hypotheses, not the premise proofs).

### 13.4 Diagnosis and the one remaining engine bug

The overflow is not in the `AC` (removed) or in the per-premise `ADD_ASSOC` bridge (which is ORELSE-guarded). It persists after guarding `findh`'s per-hypothesis predicate with `try … with _ -> false`, so it lies in a traversal that is **not** inside those guards — most plausibly `frees`/`free_in` over the very deep `write (write …)` state hypotheses when `` fv `` is evaluated outside a guarded call, or a `size`-free but deep `REWRITE_CONV` on a term re-used from a hypothesis. A bounded, non-recursive selector for the nine decisive hypotheses (or a size-limited `frees`) is the concrete next change; it was not reachable within the remaining budget.

### 13.5 Controls (fourth resume, non-HOL)

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii437/arm.resume4.answer
bytes=123568
$ sha256sum .bench/xcii437/arm.resume4.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii437/arm.resume4.answer
$ wc -c .bench/xcii437/arm.resume4.answer
123568 .bench/xcii437/arm.resume4.answer
$ tools/cap.sh --timeout 600 8G -- cargo test --offline --lib
test result: ok. 865 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
```

ARM is byte-identical (`123568 B`, `3bee1769…`). `tools/check_kernel_library.sh` was **not run this resume**: it is a seventh HOL invocation and the six granted were exhausted by the two development runs and four sealed kernel runs. The kernel library was not edited.

### 13.6 Repository state (fourth resume)

All work is confined to git-ignored `.bench/xcii437/` (`dev_found.ml`, `dev2.ml`, `closing_v5.ml`, `x86.v7…v11.answer`, `arm.resume4.answer`, `fixed5…fixed9/`) plus this receipt. No `TODO.md`, `research/axis-a/**`, `CLAIMS.md`, kernel library, `positional.rs`, `proofs/bignum_madd.ml`, or exit/pointer code was read or edited; nothing was committed or pushed.

## 14. Fifth resume: selector overflow eliminated; a separate `nr` anomaly remains; budget exhausted

Budget: 4 HOL invocations, **all used** (four sealed kernel runs `fixed10`–`fixed13`; a bare-kernel development run cannot reproduce the real 272-hypothesis context, so the sealed unit was the only faithful check). **No `CheckedVerdict`; the sealed residual is still the unchanged total-conservation goal.** But the diagnosis advanced materially.

### 14.1 The hypothesis selector was rewritten (instruction §1 done)

The recursive `free_in`/`frees` scan over the whole hypothesis list was replaced by constant-depth, goal-directed shape matchers over the conclusion top levels — no traversal of the deep `write (write …)` state terms:

* `carry_nm` — matches the real carry identities by `&2 pow 64 * &(bitval carry_sX) + …` and returns the register name (`carry_s4/s5/s6`).
* `prodid` — matches hyp 92 by `&2 pow 64 * &(val mulhi_s2) + &(val mullo_s2)` and the variable names.
* `cons_s1` — matches the s1 conservation by addend counts (4 on the left, 3 on the right), first addend `val (read <reg> s1)`, last right addend an `nsum`.
* `c4pref` — matches `!t. t < … ==> c4 t = 0` by `dest_forall`/`dest_imp`/`dest_eq` + `c4` const name.
* the three bounds by `aconv` against small templates.

If a hypothesis is not found by shape the selector prints `HYP_NOT_FOUND: <name>` and fails closed (no fallback scan). This **eliminated the original `Stack overflow`**: `fixed12`/`fixed13` print `TT_START` and `TT_FOUND`, and a tail-recursive size probe shows the nine selected hypotheses are small:

```
TT_FOUND SZ162=65 SZ198=73 SZ232=65 SZ92=337 SZ47=355 SZ37=60
NA
TOTAL_TAC_EXN: Stack overflow
```

(An earlier run before the `prodid` fix reported `HYP_NOT_FOUND: prod_id`, which was corrected by matching `mulhi_s2`/`mullo_s2` by name rather than by `&`/`*` const names.)

### 14.2 The remaining overflow is a distinct `nr` anomaly

With the selector fixed, the overflow localises to the very first conversion: marker `NA` prints (immediately before `let nc162 = nr (MATCH_MP CARRY2 th162) in`) and `NB` does not — i.e. the overflow is inside `nr = CONV_RULE (DEPTH_CONV NUM_REDUCE_CONV)` applied to `MATCH_MP CARRY2 th162`, whose conclusion is a **65-node** `num` equation. This is anomalous because the very same `NUM_REDUCE_CONV` succeeds inside the proven lemmas (`PARTIAL_SUM_BOUND`, `P_TOTAL_BOUND`, …) that are built at tactic construction before `total_tac` runs. The concrete next fix is therefore to remove `nr` altogether: instantiate `TOTAL_EQ` with `B := 2 EXP 64`, `B2 := 2 EXP (2*64)`, `B3 := 2 EXP (3*64)`, so the raw `CARRY2/3/M` outputs and `th47` (already in `2 EXP` form) match with no conversion, and convert only the small constructed `eqtm` inside `final_close`. This change is mechanical and was not run (budget).

### 14.3 Controls (fifth resume, non-HOL)

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii437/arm.resume5.answer
bytes=123568
$ sha256sum .bench/xcii437/arm.resume5.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii437/arm.resume5.answer
$ wc -c .bench/xcii437/arm.resume5.answer
123568 .bench/xcii437/arm.resume5.answer
```

ARM is byte-identical (`123568 B`, `3bee1769…`). `tools/check_kernel_library.sh` was **not run** (fifth resume): the four granted HOL invocations were spent on the four sealed kernel runs, and the check is a fifth HOL invocation. The kernel library was not edited.

### 14.4 Repository state (fifth resume)

Work is confined to git-ignored `.bench/xcii437/` (`closing_v5.ml` with the shape selector + `TT`/`NX`/`NA`–`ND` markers, `x86.v12…v15.answer`, `arm.resume5.answer`, `fixed10…fixed13/`) plus this receipt. No `TODO.md`, `research/axis-a/**`, `CLAIMS.md`, kernel library, `positional.rs`, `proofs/bignum_madd.ml`, or exit/pointer code was read or edited; nothing was committed or pushed.

## 15. Sixth resume: `nr` removed; total conservation closed to the single named goal `P = P' + M`

Budget: 3 HOL invocations, **all used** (sealed kernel runs `fixed14`–`fixed16`). **No `CheckedVerdict`** (the residual is non-empty), but the total-conservation goal is now **reduced to exactly one named goal** — the last-term split identity — with every other premise discharged. This is the fallback achieved.

### 15.1 The §14.2 mechanical fix, applied

* **`nr` (=`CONV_RULE (DEPTH_CONV NUM_REDUCE_CONV)`) removed.** `fixed14` confirmed the diagnosis: with `nr` gone the `Stack overflow` disappeared and `NCONV` printed, i.e. the raw `MATCH_MP CARRY2/3/M th⋯` conversions succeed on the 65-node carry hypotheses.
* **All ring reasoning is kept in `2 EXP` form.** `TOTAL_EQ`, `CS6_ZERO`, `P_TOTAL_BOUND` are instantiated with `B := 2 EXP 64`, `B2 := 2 EXP (2*64)`, `B3 := 2 EXP (3*64)`; `CARRY2/3/M` and `th47` are used raw (no conversion); `P_TOTAL_BOUND`'s conclusion was changed to `< 2 EXP (3*64)`.
* **Only `eqtm` is converted**, inside `final_close`, via two closed facts `2 EXP 64 = <numeral>` and `2 EXP (2*64) = <numeral>` (`CONV_TAC NUM_REDUCE_CONV`).

### 15.2 Two extraction bugs fixed en route

1. **Goal set is a `GSPEC`/`SETSPEC` comprehension**, not a pair; the old manual `u`/`pr`/`bndp` destructuring was wrong (`rand: Not a combination`, `fixed14`). Replaced by reading the needed variables `a,b,i,n,m,i'` directly from `frees pt` — safe because the goal term is shallow (only the deep *hypotheses* caused the earlier `frees` overflow, and none are traversed now).
2. **`MATCH_MP_TAC: No match`** (`fixed15`): the hand-built `eqtm` did not unify with `TOTAL_EQ`'s conclusion. Fixed by deriving `eqtm` and `boundtm` **from the instantiated lemmas themselves**: `eqtm = concl (ISPECL […] TOTAL_EQ)`, `boundtm = snd (dest_conj (fst (dest_imp (concl (ISPECL […] CS6_ZERO)))))`, and using `MATCH_MP_TAC instEq` / `MATCH_MP_TAC instC`. This guarantees the match by construction.

### 15.3 Sealed result (`fixed16`)

Answer `.bench/xcii437/x86.v18.answer` (sha256 `0bef3bba7dcc2c480db4e75b122a8d0dd5b21f3ed54bc62cf880426dbf646bc2`). Kernel ran to a clean exit; no `TOTAL_TAC_EXN`, no `PEQ*/BOUND_EXN/CS6_FAILED/CG_FAILED/FINAL_FAILED` marker. Residual: **`1 subgoal (1 total)`**, and the goal is exactly

```
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) =
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) +
 val (read (memory :> bytes64 (word_add (word y)
   (word ((8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608) +
    8 * val (word (i' + 1)))))) s0) *
 val (read (memory :> bytes64 (word_add (word x)
   (word (8 * (MIN (i + 1) m - (i' + 1)))))) s1)
```

This is precisely `P = P' + M`, with `M` the product of hyp 92's two loads. So the total conservation is closed **except** for this one named last-term identity; the carries, the s1 conservation, `C' = 0`, `bitval carry_s6 = 0` (via the exit-sum bound) and `Σc4 = 0` are all discharged.

Adjudicator: `Rejection: MissingVerdict …` (`sealed: REFUSED`), as expected for a non-empty residual. **No `CheckedVerdict` is claimed.**

### 15.4 Controls (sixth resume, non-HOL)

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii437/arm.resume6.answer
bytes=123568
$ sha256sum .bench/xcii437/arm.resume6.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii437/arm.resume6.answer
$ wc -c .bench/xcii437/arm.resume6.answer
123568 .bench/xcii437/arm.resume6.answer
$ tools/cap.sh --timeout 600 8G -- cargo test --offline --lib
test result: ok. 865 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
```

ARM byte-identical (`123568 B`, `3bee1769…`). `tools/check_kernel_library.sh` **not run** (sixth resume): the three granted HOL invocations were all spent on the sealed kernel runs. The kernel library was not edited.

### 15.5 What remains

The single residual `P = P' + M` is the last-term split + product bridge: `SPLIT_GENERIC` (proved) gives `P = Σ_{j<L-1} f j + f(L-1)`; the remaining work is to identify the last term `f(L-1) = val(load₁)·val(load₂)` via `BIGDIGIT_BYTES64_VAL` + the pointer facts 41/42/45/46 + hyp 92 (the `2 EXP 64` word-offset identity between `word y + 8·(n−K)` and hyp 92's shifted R11 address). That step is the sole gate between this reduction and a `CheckedVerdict`.

### 15.6 Repository state (sixth resume)

Work is confined to git-ignored `.bench/xcii437/` (`closing_v5.ml`, `x86.v16…v18.answer`, `arm.resume6.answer`, `fixed14…fixed16/`) plus this receipt. No `TODO.md`, `research/axis-a/**`, `CLAIMS.md`, kernel library, `positional.rs`, `proofs/bignum_madd.ml`, or exit/pointer code was read or edited; nothing was committed or pushed.

## 16. Seventh resume: the product bridge is proved; the residual is one `ACCEPT_TAC` formality (4-run budget exhausted)

Budget: **4 HOL kernel invocations, all used** (`fixed19`–`fixed22`; the sealed runs `fixed17`, `fixed18` were compile-time failures and, per §13.3 precedent, consumed **no** HOL kernel run). **No `CheckedVerdict`**: the sealed residual is still the single goal `P = P' + M`, but this resume **built the whole last-term product bridge** (`PI_PRODUCT`/`PI_DONE` printed) and reduced the remaining failure to a one-word acceptance formality, now applied to the worktree but **not run** (budget).

Environment: repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `95e6597`. New assembly file `.bench/xcii437/closing_v6.ml` (copy of `closing_v5.ml` with the added lemmas + `prove_pi`), spliced inside the candidate's outer parens (the §13.1 fix):

```python
s=open('.bench/xcii436/x86.candidate2.answer').read().rstrip()
body=s[:-1]
cl=open('.bench/xcii437/closing_v6.ml').read()
open('.bench/xcii437/x86.vNN.answer','w').write(body+"\nTHEN\n"+cl+"\n)\n")
```

Sealed invocation (fixed `fixed19`–`fixed22`):

```
tools/cap.sh --timeout 3000 12G -- tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
  --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
  --answer .bench/xcii437/x86.vNN.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
  --object .bench/s2n-bignum/x86/generic/bignum_madd.o --cap 12G --timeout 2400 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii437/fixedNN
```

### 16.1 What `closing_v6.ml` adds inside the candidate's `let`-chain

* `SPLIT_GENERIC` (core `NSUM_CLAUSES_NUMSEG_LT`), `MIN_LE_L`, `MIN_LE_R`, `WORD_P64` (`!k. word(k + 2^64):int64 = word k`, via `WORD_ADD`/`WORD_REDUCE_CONV`/`WORD_ADD_0`, mirroring the prelude's `WORD_INDEX_WRAP`).
* A goal-directed, shape-selected set of hypotheses (no `frees`/`free_in` scan): `th20`, `th38`, `th32` (`read (memory :> bytes (word y,8*n)) s0 = b`), `th49` (`read (memory :> bytes (word x,8*m)) s1 = a`).
* `prove_pi`, a closed-composition tactic: `PART_MATCH` `SPLIT_GENERIC` at `P`; `hK1`/`hpos` from `th20`; `hY` from `th38`; `BETA_CONV` + `PURE_REWRITE_RULE[hY]` to reduce the last term; `BIGDIGIT_BYTES64_VAL` for both digits; the `2^64` word-offset identity (`haddr_nat` + `hval_ip1` + `WORD_P64`) to reconcile the b-load address with hyp 92's shifted address; and `TRANS`/`MK_COMB`/`AP_TERM`/`AP_THM` to assemble `last = mt`. No `prove` with empty assumptions, no context-wide arithmetic.
* Every premise has a `PI_*` marker, so a failure is named.

### 16.2 Sealed results (verbatim)

`fixed19` (`x86.v19.answer`) — first run; the last-term reduction raised `dest_eq`:

```
PI_START
PI_SPLIT
PI_FAILED: Failure("dest_eq")
```

Cause: `lhs`/`rhs` are `fst/snd o dest_eq` and were applied to `concl th38`, which is a `<=` relation, not an equation. Fixed to `lhand`/`rand` (`mn = lhand (rand (concl th38))`, `ip1 = lhand (concl th38)`). (`fixed20` was the diagnostic run that confirmed the raise was before `BETA_CONV`; it printed `PI_START`, `PI_SPLIT`, `PI_FAILED: Failure("dest_eq")` identically.)

`fixed21` (`x86.v21.answer`, sha256 `179eec8c…`) — the bridge now runs end to end:

```
PI_START
PI_SPLIT
FEQ0: (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))
(MIN (i + 1) m - ((i + 1) - n) - (i' + 1)) =
bigdigit b (i - ((i + 1) - n + MIN (i + 1) m - ((i + 1) - n) - (i' + 1))) *
bigdigit a ((i + 1) - n + MIN (i + 1) m - ((i + 1) - n) - (i' + 1))
FEQ: (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))
(MIN (i + 1) m - ((i + 1) - n) - (i' + 1)) =
bigdigit b (i - (MIN (i + 1) m - (i' + 1))) *
bigdigit a (MIN (i + 1) m - (i' + 1))
PI_PRODUCT
PI_DONE
PI_FAILED: Failure("ACCEPT_TAC")
```

`fixed22` (`x86.v22.answer`, sha256 `8d9eafa6…`; manifest recorded) — with `SPLIT`/`HF`/`GOAL_TH` printed, the constructed theorem and the goal are **textually identical**:

```
GOAL_TH: nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
(\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) =
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)}
(\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) +
val (read (memory :> bytes64 (word_add (word y) (word ((8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608) + 8 * val (word (i' + 1)))))) s0) *
val (read (memory :> bytes64 (word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1)))))) s1)
PI_DONE
PI_FAILED: Failure("ACCEPT_TAC")
PI_GOAL: <the same term, line for line>
```

A `difflib` comparison of the `GOAL_TH:` and `PI_GOAL:` blocks is identical except for the prefix. The residual is `1 subgoal (1 total)`:

```
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) =
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) +
 val (read (memory :> bytes64 (word_add (word y)
   (word ((8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608) +
    8 * val (word (i' + 1)))))) s0) *
 val (read (memory :> bytes64 (word_add (word x)
   (word (8 * (MIN (i + 1) m - (i' + 1)))))) s1)
```

**No `CheckedVerdict`.** The adjudicator refused with `MissingVerdict` (residual non-empty), as on every prior resume.

### 16.3 Diagnosis and the applied (unrun) one-word fix

`MATCH_ACCEPT_TAC` is `REPEAT GEN_TAC THEN rawtac`, where `rawtac th (asl,w)` calls `PART_MATCH I th w` and maps **any** `PART_MATCH` failure to `Failure "ACCEPT_TAC"`. Since `concl goal_th` prints identically to `w` (and the product is literally `mt` reconstructed from `dest_comb mt`), the failure is in `PART_MATCH`'s matching/sanity path (the comprehension's `GSPEC`/`SETSPEC` binders are hidden by the `{j | …}` pretty-printer), not a mathematical gap. The applied fix changes only the final acceptance to a pure `aconv` check first:

```ocaml
((ACCEPT_TAC goal_th) ORELSE (MATCH_ACCEPT_TAC goal_th)
 ORELSE (fun g -> print_string ("PI_ACCEPT_FAILED: " ^ string_of_term (concl goal_th) ^ "\n"); ALL_TAC g)) (asl,w)
```

`ACCEPT_TAC` checks only `aconv (concl th) w`, so if the two printed-identical terms are alpha-equivalent it closes `P = P' + M` with no further work. This edit is in `.bench/xcii437/closing_v6.ml` but was **not run** (the four kernel invocations were spent on `fixed19`–`fixed22`). If `aconv` also fails (a hidden type/structure difference), the fallback is to bridge the first sums with `NSUM_EQ` + set extensionality (`EXTENSION`/`IN_ELIM_THM`), which is a pure rewrite and does not change the arithmetic.

### 16.4 Controls (non-HOL)

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii437/arm.resume7.answer
wrote .bench/xcii437/arm.resume7.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
cap.sh: group=1931966 rc=0 sampled_group_peak_rss_kb=62220 max_process_vmhwm_kb=66656
$ sha256sum .bench/xcii437/arm.resume7.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii437/arm.resume7.answer
$ wc -c .bench/xcii437/arm.resume7.answer
123568 .bench/xcii437/arm.resume7.answer
$ tools/cap.sh --timeout 600 8G -- cargo test --offline --lib
test result: ok. 865 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s
cap.sh: group=1931031 rc=0 sampled_group_peak_rss_kb=39208 max_process_vmhwm_kb=101444
```

ARM is byte-identical (`123568 B`, `3bee1769…`); library tests `865 passed`. `tools/check_kernel_library.sh` was **not run**: it is a fifth HOL invocation and the four granted were all used on `fixed19`–`fixed22`. The kernel library was not edited; the sealed manifest digests are unchanged (`x25_prelude_x86.cmx 8c775dd4…`, `x25_defs.cmx e78b3c4b…`).

### 16.5 Files changed and git state

All new/changed files are under git-ignored `.bench/xcii437/`: `closing_v6.ml` (lemmas + `prove_pi` + the applied-but-unrun `ACCEPT_TAC` fix), `x86.v19…v22.answer`, `arm.resume7.answer`, `fixed19…fixed22/`. The only tracked change is this receipt. Nothing was committed or pushed.

### 16.6 What remains

The last residual is the single named goal `P = P' + M`. Everything except the final acceptance is now proved and sealed-verified: the prefix split (`SPLIT_GENERIC` + `hK1`), the digit identifications (`BIGDIGIT_BYTES64_VAL` on `th49`/`th32`), the `2^64` word-offset identity (`haddr_nat`/`hval_ip1`/`WORD_P64`), and the assembly `last = mt` (`PI_PRODUCT`/`PI_DONE`). The remaining gate is one `ACCEPT_TAC`/`MATCH_ACCEPT_TAC` formality; the one-word fix is applied. A `CheckedVerdict` is expected on the next single sealed run of the current `.bench/xcii437/closing_v6.ml`, and `tools/check_kernel_library.sh` still needs its own invocation.

## 17. Eighth resume: `ACCEPT_TAC` fix does not close; the two terms are not alpha-equivalent (2-run budget exhausted)

Budget: **2 HOL kernel invocations, both used** (`fixed23`, `fixed24`). **No `CheckedVerdict`.** The applied fix was sealed (`fixed23`): both `ACCEPT_TAC` and `MATCH_ACCEPT_TAC` fail, so the constructed theorem is **not alpha-equivalent** to the goal even though the two print identically — the hidden difference is almost certainly the internal `GSPEC`/`SETSPEC` comprehension of the two `nsum` first sums (elided by the `{j | …}` pretty-printer).

### 17.1 `fixed23` (the applied `ACCEPT_TAC` fix, `x86.v23.answer`, sha256 `125a0df2…`)

```
PI_START
PI_SPLIT
FEQ0: …  FEQ: …
PI_PRODUCT
PI_DONE
PI_ACCEPT_FAILED: nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
(\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) =
… (the equation; identical to the goal)
===TACTIC EXCEPTION===
Failure("vsubst: Bad substitution list")
===RESIDUAL===
1 subgoal (1 total)
  `forall p m n z x y a b c pc. …`      (the whole original theorem: progress lost this run)
```

Interpretation: both `ACCEPT_TAC goal_th` (pure `aconv`) and `MATCH_ACCEPT_TAC goal_th` (its `PART_MATCH` path) fail, so `concl goal_th` is **not** alpha-equivalent to the goal. Because the 10th subgoal was left open *inside* the inner `ORELSE` (the handler did `ALL_TAC g`), the surrounding `SUBGOAL_THEN eqtm ASSUME_TAC` continuation later used the unproven `eqtm`, producing `vsubst: Bad substitution list`, which escaped `prove_pi` and reverted the whole answer to the original theorem. (In `fixed22`, the failing `MATCH_ACCEPT_TAC` raised to `prove_pi`'s outer handler, which restored cleanly to `P = P' + M`; leaving a goal inside the inner `ORELSE` is the wrong failure mode.)

### 17.2 `fixed24` (diagnostic instrumentation, `x86.v24.answer`)

Added a diagnostics block after `goal_th` that prints `aconv` of `(concl goal_th, w)`, its two sides, the split's first sum, and the product, then `failwith`. It aborted earlier, with:

```
PI_START
PI_SPLIT
… FEQ0/FEQ …
PI_PRODUCT
PI_FAILED: Failure("dest_eq")
PI_GOAL: nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} … = … (the P = P' + M equation)
===RESIDUAL===
1 subgoal (1 total)
```

So the diagnostic aborted at the newly added `dest_eq w` / `rhs (concl hf)` extraction before `PI_DONE` and before the aconv flags could be printed (the goal nevertheless prints as `P = P' + M`). The `ACCEPT_TAC`/`MATCH_ACCEPT_TAC` question is therefore still open: we know the terms are **not** aconv, but not which subterm (LHS sum, RHS first sum, or product) differs. Both granted invocations are spent, so this is recorded as the stop point.

### 17.3 Controls (8th resume, non-HOL)

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii437/arm.resume8.answer
$ sha256sum .bench/xcii437/arm.resume8.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f
$ wc -c .bench/xcii437/arm.resume8.answer
123568
$ tools/cap.sh --timeout 600 8G -- cargo test --offline --lib
test result: ok. 865 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
```

ARM unchanged (`123568 B` / `3bee1769…`); `865 passed`. `tools/check_kernel_library.sh` was **not run**: it was scheduled only if the seal closed, which it did not. The kernel library was not edited.

### 17.4 Files changed and git state

New this resume (all git-ignored): `.bench/xcii437/x86.v23.answer`, `x86.v24.answer`, `fixed23/`, `fixed24/`, `arm.resume8.answer`, and the diagnostic edits to `.bench/xcii437/closing_v6.ml`. The only tracked change remains this receipt. Nothing committed or pushed.

### 17.5 What remains (concrete)

1. **Locate the non-aconv subterm.** Replace the fragile `dest_eq w`/`rhs (concl hf)` extraction with whole-term checks: `print_string (string_of_term w)`, `(string_of_term (concl goal_th))`, and compare the split's first sum and the goal's first sum directly via `string_of_term` + `aconv` (obtain them without destructuring `w` — e.g. from `hsplit` and from the already-extracted `pt'`). This will show whether the LHS, the first sum, or the product differs.
2. **Bridge the first sums if that is the mismatch.** The two `nsum {j | j < K} f` values have arithmetically equal bounds and the same lambda, so a set-extensionality bridge (`EXTENSION` + `IN_ELIM_THM` + the `hK1` bound equation) should close `A = pt'` without touching the arithmetic. Normalising both to a canonical comprehension (or `REWRITE_TAC[NSUM_…]`) is the alternative.
3. **Failure mode.** Do not leave the open subgoal inside the inner `ORELSE` (that caused `vsubst`); either `failwith` so `prove_pi`'s outer handler restores `P = P' + M`, or better, close it.
4. **Do not claim closure without a `CheckedVerdict`.** The kernel library check remains to be run once the seal closes.

## 18. Ninth resume: `CheckedVerdict` obtained — `BIGNUM_MADD_CORRECT` sealed (x86)

Budget: **3 HOL invocations, all used** (`fixed25`, `fixed26`, and `tools/check_kernel_library.sh`). **Closed.**

### 18.1 Root cause of every prior acceptance failure: a variable shadowing bug

Inside `prove_pi`, the b-digit index was bound as `let w = rand fac1 in`. This **shadowed the goal parameter `w`** of `fun (asl,w) -> …`. The final acceptance therefore applied `ACCEPT_TAC goal_th (asl, w)` to `w = i - (MIN (i + 1) m - (i' + 1))` (the b-index), not to the actual goal `P = P' + M`. Every prior “`ACCEPT_TAC`/`MATCH_ACCEPT_TAC` failed although the terms print identically”, the `vsubst: Bad substitution list`, and the `dest_eq` abort in `fixed24` are all explained by this: the tactic was operating on a bogus goal. `GOALNOW: i - (MIN (i + 1) m - (i' + 1))` (beside `GOALTH:` the correctly-built equation) in `fixed25` made it explicit. **This supersedes the `§17` inference that the two terms were not alpha-equivalent** — that inference was wrong; the acceptance had simply been applied to the wrong term. Renaming the b-index to `bw` fixes it.

### 18.2 The bridge (kept, and it works)

Even after the shadowing fix, the two first sums do differ in their internal `GSPEC`/`SETSPEC` wiring, so the acceptance still needs an explicit bridge, which `prove_pi` now builds:

```ocaml
let hset = prove (mk_eq (sa, sp),
  REWRITE_TAC[EXTENSION] THEN X_GEN_TAC `x:num` THEN
  REWRITE_TAC[IN_ELIM_THM; GSPEC; SETSPEC; IN] THEN BETA_TAC THEN MESON_TAC[]) in
let hstep = AP_THM (AP_TERM nsum_c hset) fa in
let hlam  = prove (mk_eq (mk_comb (mk_comb (nsum_c, sp), fa), pt'),
  MATCH_MP_TAC NSUM_EQ THEN X_GEN_TAC `j:num` THEN DISCH_TAC THEN BETA_TAC THEN REFL_TAC) in
let hA = TRANS hstep hlam in
let hax = AP_THM (AP_TERM add_c hA) last in
let hbx = AP_TERM (mk_comb (add_c, pt')) hf in
let goal_th = TRANS hsplit (TRANS hax hbx) in
```

`EXTENSION`+`IN_ELIM_THM` (with `GSPEC`/`SETSPEC`/`IN` and `BETA_TAC` as a general fallback) prove the two comprehensions equal; `NSUM_EQ` bridges the summands; the split is then assembled from `hsplit`, `hA`, and `hf` using the **goal's own** `pt'` and `mt`, so `goal_th : pt = pt' + mt` is checked against the real goal. On any failure the inner branch `failwith`s so `prove_pi`'s outer handler restores `P = P' + M` cleanly.

### 18.3 Sealed result (`fixed26`, `x86.v26.answer`, sha256 `ac6c4c0e…`) — verbatim

```
PI_START
PI_SPLIT
FEQ0: …   FEQ: …
PI_PRODUCT
PI_HF
PI_HSET
PI_HA
PI_DONE
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
===END===
```

Adjudicator lines:

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

`===RESIDUAL===` is empty; the verdict sha256 matches the expected statement `00dd0e49…`. **This is the required `CheckedVerdict`; the x86 `bignum_madd` proof is closed.**

### 18.4 Controls (9th resume)

```
$ tools/cap.sh --timeout 1800 12G -- tools/check_kernel_library.sh
  30 expected, 30 printed
=== generation agreement ===
  roots=26 selected=44 core=30 prelude=14 bytes=34999 sha256=a4441adee24fa0b9ac819d103dc0a67d3b6d5a53ac8a0e4c35d173a7f7723919
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii437/arm.resume9.answer
$ sha256sum .bench/xcii437/arm.resume9.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f
$ wc -c .bench/xcii437/arm.resume9.answer
123568
$ tools/cap.sh --timeout 600 8G -- cargo test --offline --lib
test result: ok. 865 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
```

ARM byte-identical (`123568 B` / `3bee1769…`); `865 passed`; kernel library `===KERNEL_LIBRARY_OK===`. No regression.

### 18.5 Files changed and git state

New this resume (all git-ignored): `.bench/xcii437/x86.v25.answer`, `x86.v26.answer`, `fixed25/`, `fixed26/`, `arm.resume9.answer`, and the `bw` rename + bridge edits to `.bench/xcii437/closing_v6.ml`. The only tracked change is this receipt. Nothing committed or pushed.
