# XCII.432 — close the x86 `bignum_madd` exit/accumulator (T11.71.3c)

**Status. Partial, fail-closed, no closure.** The x86 candidate is reproduced
byte-for-byte and still fails closed with **2 residuals**: the inner exit and
the inner-body accumulator. No `CheckedVerdict` landed. No acceptance rung was
reached: the sealed run is neither the best case (0 residuals) nor the fallback
(2 → 1). This receipt records the reproduction, the operational controls, and a
diagnosis that localises the two obstructions more precisely than XCII.431. No
proof-generation source was changed; the only new file is this receipt. The
emitter, the sealed answer, ARM byte-identity, the 859 library tests and the
kernel-library check are therefore unchanged from `42b1cc5`.

The short version:

* The **exit** does not even reach the frame/transport arithmetic: the exit
  simulation's intermediate-state stability cuts (`read R14 s4 = read R14 s1`,
  `read R15 s5 = read R15 s1`) do not discharge. They leave subgoals, the
  following `ENSURES_FINAL_STATE_TAC` is broadcast onto those leftover goals,
  throws, and the enclosing `TRY` reverts the whole exit simulation. So the
  XCII.431 statement that the frame "is not yet rewritten into the transport
  split" is true but not the first obstruction; the simulation reverts first.
* The **accumulator** cannot be closed from the current hypotheses at all: the
  inner invariant does not carry the operand-pointer registers (`R11`, `R12`).
  `derive_pointer_components` refuses the x86 shape (`expected two operand
  loads in the inner body, decoded 0`), so the decoded product
  `mullo_s2`/`mulhi_s2` cannot be tied to `bigdigit b … * bigdigit a …`. This
  is a missing-fact problem in the invariant, not an arithmetic one.

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          37          24           0          64          87
Swap:            125           1         124
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  107G  92% /mnt/1tb_kingston
```

One HOL process at a time. Available memory stayed above `3 × 12G` at every
start. The stamped kernel `.bench/hol-light-stamp3`, the x86 library
`.bench/xcii34/gen` and the frozen statement `.bench/xcii339/x86madd/query.txt`
were reused. Cargo, the emitter and the ARM emitter ran under
`tools/cap.sh 8G`; the kernel library check and the sealed unit under
`tools/cap.sh 12G`. **No cap fired.** Artefacts were written only under
`.bench/xcii432/` (git-ignored).

## 2. Build and reproduce

```
$ tools/cap.sh 8G -- cargo build --offline --bin emit_x86 --bin emit
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
cap.sh: group=1329898 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

$ tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii432/x86.cand.answer
...
ROUTE_REASON reason=pass-transport accumulator=["R13", "R14", "R15"] store_value=R13 shift_words=["R14", "R15"] product=["RAX", "RDX"] counter=RBX
ROUTE_REASON reason=exit-frame written=["r13", "r14", "r15", "rsi"] stable=[] store=Some(35) shifts=[36, 37]
ROUTE_REASON reason=product-bridge low=RAX high=RDX operand=qword ptr [r12]
wrote .bench/xcii432/x86.cand.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=128676
cap.sh: group=1329963 rc=0 sampled_group_peak_rss_kb=139460 max_process_vmhwm_kb=140384

$ sha256sum .bench/xcii432/x86.cand.answer
7d6869f497297732b081681fa7fd83d130837910262c386ced83795fddbd5349  .bench/xcii432/x86.cand.answer
$ wc -c .bench/xcii432/x86.cand.answer
128676 .bench/xcii432/x86.cand.answer
```

The answer is byte-identical to XCII.431 (`7d6869f4…`, 128676 B), as expected
because no proof-generation source changed.

## 3. The sealed run (candidate, run 1)

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii432/x86.cand.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii432/sealed1
```

The sealed unit proves all three lemmas:

```
NESTED_PASS_TRANSPORT hyps=0 mask=[1,2,3]
NESTED_PASS_STEP hyps=0 mask=[1,2,3]
NESTED_PRODUCT_BRIDGE hyps=0 mask=[1,2,3]
```

and measures:

```
===RESIDUAL===
2 subgoals (2 total)
```

The two residuals are unchanged from XCII.431.

1. **Inner exit** — the whole `ensures x86` form; its first and last states are
   `read RIP s = word (pc + 101)` and `read RIP s = word (pc + 124)`.
2. **Inner body accumulator** — the `NESTED_PASS_STEP` premise set,
   existentially quantified. Verbatim:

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

Verdict, verbatim:

```
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

Cap lines:

```
cap.sh: group=1330764 rc=0 sampled_group_peak_rss_kb=497088 max_process_vmhwm_kb=497088
cap.sh: group=1330394 rc=5 sampled_group_peak_rss_kb=39664 max_process_vmhwm_kb=6232
```

No `CheckedVerdict`, so the construction record is **not** recomputed.

## 4. Diagnosis of the exit (why the frame arithmetic never runs)

The exit attempt is one `TRY (...)` around
`REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
X86_VSTEPS_KEEP_TAC … (1--1) THEN ABBREV_TAC Rghost … THEN
X86_VSTEPS_KEEP_TAC … (2--7) THEN <stability> THEN ENSURES_FINAL_STATE_TAC …`.
A marker/diagnostic answer (`.bench/xcii432/diag2.answer`, run in
`.bench/xcii432/diag2_sealed/`) printed the goal after each step:

```
S_AFTER_INIT: eventually x86 (...) s0 s'        [after ENSURES_INIT_TAC]
S_AFTER_STEP1: eventually x86 (...) s0 s1        [after step 1, the not-taken branch]
S_AFTER_GHOST                                   [after ABBREV_TAC Rghost]
S_AFTER_STEPS27: eventually x86 (...) s0 s7      [after steps 2..7]
```

`S_AFTER_STABILITY` never printed in that run: the two stability cuts
`read R14 s4 = read R14 s1` and `read R15 s5 = read R15 s1` do not close under
`ASM_REWRITE_TAC[]`. They leave subgoals, and because the continuation is
written as

```
SUBGOAL_THEN … THENL [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
SUBGOAL_THEN … THENL [ ASM_REWRITE_TAC[] ; ALL_TAC ] THEN
ENSURES_FINAL_STATE_TAC …
```

the `THEN` broadcasts `ENSURES_FINAL_STATE_TAC` onto the leftover equality
subgoals, where it throws; the enclosing `TRY` then restores the whole
`ensures` goal. A second diagnostic (`.bench/xcii432/diag3.answer`) wrapped the
cuts in `TRY`: `S_AFTER_STABILITY` then printed, but `S_AFTER_FINAL` did not,
confirming that `ENSURES_FINAL_STATE_TAC` is the point of failure once the cuts
leave goals. The markers for the derived-decomposition frame,
`BIGNUM_FROM_MEMORY_POINTWISE_FRAME` and
`MATCH_MP_TAC NESTED_PASS_TRANSPORT` never fire on the non-zero exit.

This supersedes the XCII.431 description of the exit obstruction: the
register-stability cuts `ExitFrame::stability_facts` renders at `s4`/`s5` are
not discharged by the kept step equations, and they revert the simulation before
the pre-store frame can be rewritten. The `znew` defect noted below is real but
is behind this first failure.

A separate defect visible in the emitted frame is that it uses the accumulator
low word as the stored value,

```
read (memory :> bytes (word z,8 * p)) s7 = 2 EXP (64 * i) * val (read R13 s1) + Rghost
```

whereas the decoded store is the read-modify-write `add [rsi],r13` (objdump:
`add %r13,(%rsi)` at `0x6b`), so the post-store destination word is
`word_add (pre-destination) r13`, not `r13`. The transport's `znew` is therefore
the post-store destination word
`val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s7)`, not
`val (read R13 s1)`.

## 5. Diagnosis of the accumulator (missing invariant facts)

After `MATCH_MP_TAC NESTED_PASS_STEP` the residual is its premise set (section
3). The decoded product is available in the context as `mullo_s2`/`mulhi_s2`
with

```
&2 pow 64 * &(val mulhi_s2) + &(val mullo_s2) =
  &(val (read (memory :> bytes64 (word_add (read R11 s0) (word (8 * val (word (i' + 1)))))) s0)) *
  &(val (read (memory :> bytes64 (read R12 s1)) s1))
```

but the hypotheses contain **no** equation relating `read R11 s0`/`read R12 s1`
to `word y`/`word x`. The inner invariant names `R10,R8,R9,RBP,RCX,RDI,RSI`
and the two bignums, but not the operand pointers, so the load addresses are
unconstrained at the inner-loop head. Consequently the goal's
`bigdigit b … * bigdigit a …` cannot be identified with the decoded product:
the `plo + B*hp = nsum{…}` premise is not an arithmetic fact about
`mullo_s2`/`mulhi_s2`, it is a claim about an arbitrary address.

The cause is recorded by the emitter itself:

```
ROUTE_REASON reason=pointer-derivation-refused inner_counter=RBX detail=the inner operand pointers cannot be derived from the decoded addresses: expected two operand loads in the inner body, decoded 0
```

`arith_derive::derive_pointer_components` (`src/tools/arith_derive/positional.rs`)
only recognises ARM `ldr` address modes (`post_index` / counter index); the x86
inner body loads with `mov (%r11,%rbx,8),%rax` and `mulq (%r12)` and has `lea`
setups, so it decodes zero operand loads and refuses. Without the resulting
`roles.with_pointers(…)` facts in the inner invariant, neither
`NESTED_PRODUCT_BRIDGE` nor the `NSUM_APPEND_ONE` split at the last term can
relate the decoded product to the invariant's sum. Closing the accumulator
therefore requires an x86 pointer-component derivation and the corresponding
inner-invariant facts (and their preservation proof), not a new arithmetic
tactic.

## 6. Controls (no regression)

ARM byte-identity:

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii432/arm.answer
wrote .bench/xcii432/arm.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
$ sha256sum .bench/xcii432/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii432/arm.answer
$ wc -c .bench/xcii432/arm.answer
123568 .bench/xcii432/arm.answer
```

Library tests (859):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 859 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=1358456 rc=0 sampled_group_peak_rss_kb=40404 max_process_vmhwm_kb=121472
```

Kernel library (no drift):

```
$ tools/cap.sh --timeout 1500 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=1359388 rc=0 sampled_group_peak_rss_kb=44036 max_process_vmhwm_kb=13148
```

## 7. Repository state

```
$ tools/receipt_state.sh
base=42b1cc5485a17807c632882a72c1aa2fc06e13a9 branch=staging remote=42b1cc5485a17807c632882a72c1aa2fc06e13a9 worktree=clean
```

This line was captured before this receipt file was created; once created the
only worktree change is this receipt. No source, `TODO.md`, `CLAIMS.md`,
`hand_choices`, construction record, kernel library or `tools/*.ml` was edited.

## 8. What is claimed

* **Claimed:** the x86 candidate is reproduced byte-for-byte
  (`7d6869f4…`, 128676 B); the sealed unit still proves
  `NESTED_PASS_TRANSPORT`, `NESTED_PASS_STEP` and `NESTED_PRODUCT_BRIDGE` with
  `hyps=0`, mask `[1,2,3]`; it still leaves 2 residuals and produces no
  `CheckedVerdict`; ARM is byte-identical (`3bee1769…`, 123568 B); 859 library
  tests and the kernel-library check pass; the exit simulation reverts at its
  intermediate state-stability cuts; the accumulator is blocked because the
  inner invariant omits the decoded operand pointers, which
  `derive_pointer_components` refuses on the x86 shape.
* **Not claimed:** a `CheckedVerdict`, `emitter_reproduces: true`, a reduction
  of the residual count, or that either the exit or the accumulator is closed.
  No acceptance rung (best = 0 residuals, fallback = 2 → 1) was reached.
