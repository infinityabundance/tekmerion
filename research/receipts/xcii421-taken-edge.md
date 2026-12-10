# XCII.421 — the taken edge is resolved ISA-neutrally; the compare frame facts attach

**Status.** **Partial, fail-closed.** The zero-trip arm no longer gates on the ARM
clamp idiom and no longer looks its target up with an `"arm"` literal: the taken
edge is resolved from the decoded compare/branch pair through the authoritative
flag model, and the target is resolved from the branch's own decoded condition.
The keeping stepper now nominates the decoded compare's read flags and the
prologue's operand registers, so the inner-initial branch resolution attaches
(measured: the arm runs to the post-prologue state `s14` at `RIP = pc + 76` and
leaves a small arithmetic residual there, instead of failing at the branch). The
bound register the guard reads through a preamble copy (`RBP`, copied from the
decoded `m` argument `RDX`) is bound in the invariant from that decoded move.

The sealed path still returns **no `CheckedVerdict`**. Four residual subgoals
remain. Three of them are now visible as *invariant-rendering* gaps rather than
branch defects: the threaded outer invariant names the pre-prologue values of the
counter and of the argument register the prologue overwrites, and it names the
destination pointer at its static base rather than at the decoded per-pass
advance. The construction record stays `emitter_reproduces: false`,
`hand_choices.count: 18`; it is unchanged.

The ARM answer is byte-identical to the XCII.420 answer (123568 B, `3bee1769…`),
so its `CheckedVerdict` stands.

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          26           9           0          88          98
Swap:            125           0         125
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  109G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3` and the
`.bench/xcii34/gen` x86 library were reused (no rebuild). The sealed run was
capped at `12G` and the builds/tests at `8G`; no cap fired.

## 2. The taken-edge resolver (`src/tools/arith_derive/branch.rs`)

Two additions to the existing resolver:

* `decoded_branch_target(steps, branch)` — the target instruction index from the
  branch's own decoded condition and the step stream. The condition table
  (`ConditionCode::from_mnemonic`) decides which reading to try first: an x86
  condition means the stream was trimmed by `ENDBR64`, so the operand needs
  `disasm::X86_TRIM_BYTES` removed; anything else is addressed as printed. The
  other reading is a fallback. No routine, register, step count or architecture
  name is involved.
* `CompareFrame` / `compare_frame(compare, branch)` — `decode_branch` plus the
  model's write set: the condition, exactly the flags the branch reads, the
  flags the compare writes with their effects, and the decoded operands. It
  refuses a non-compare, a non-conditional branch, an unknown or unproduced
  flag set exactly as `decode_branch` does. `operand_registers()` selects the
  general-register operands (bare Intel spelling or `%`-prefixed AT&T), general
  over any flag-writing compare; it names no register.

The zero-trip arm in `src/tools/emit.rs` now dispatches on the decode, not on an
architecture string:

```
let x86_taken = padown_frame.as_ref().is_some_and(|(frame_branch, frame)| {
    *frame_branch == branch
        && frame.condition == arith_derive::ConditionCode::BelowOrEqual
        && decoded_padown_idiom_x86(steps, body)
});
let arm_idiom = decoded_padown_idiom(steps, body);
if !x86_taken && !arm_idiom { return None; }
let target = arith_derive::decoded_branch_target(steps, branch)?;
```

The x86 arm renders `x86_padown_taken_decision`: the numeric face
`val lower <= val upper` from the zero-extent hypothesis (`INNER_JBE_TAKEN_WORD`,
a new general lemma beside `INNER_JBE_WORD`) and the flag disjunction
`read CF \/ read ZF` derived from the keeping stepper's own relations through
`INNER_JBE_TAKEN_TAIL`. The ARM `b.ls` reaches the old extent decision only
because the decoder refuses it as an x86 condition; it is not selected by an
`"arm"` literal. The x86 taken edge is additionally gated by the decoded
`... cmovb ...; sub; jbe` idiom, so a different pre-head branch keeps the
`ALL_TAC` arm rather than receiving a `madd`-shaped decision.

## 3. The generated compare frame facts

Two decoder-generated slices, both keyed on the decoded compare/branch pair:

* **The keeping stepper nomination.** `prologue_keep` now nominates, on every
  prologue step, the general-register operands the decoded prologue mentions
  and the flags the decoded branch reads (`frame_regs`/`frame_flags` from
  `compare_frame`). The keeping stepper therefore retains the compare's flag
  writes and its operand reads in the exact spelling the branch resolver
  consumes; the pre-existing `SUBGOAL_THEN ... FIRST_X_ASSUM MATCH_ACCEPT_TAC`
  in `x86_padown_branch_resolution` now attaches instead of failing. The lists
  are empty when the preamble is not an x86 compare/branch pair, so the ARM
  answer is unchanged.
* **The bound copy.** `decoded_loop_bound_copies` scans the decoded preamble for
  a plain register move whose source already holds a decoded `Bound` value and
  whose destination the loop reads; the destination is bound to the same value.
  For this object that is `mov rbp,rdx` (Intel spelling) before the head, so the
  invariant carries `read RBP s = word m`. `ROUTE_REASON
  reason=compare-bound-copy token=rbp register=RBP value=word m` records it.

The emitted x86 candidate is 108814 B, sha256
`53a650b8541a5429ad28aa336e91f27933be7509d8a7d2e014bb271b1819e3c8`.

## 4. The sealed run (verbatim)

Inputs unchanged: frozen statement `.bench/xcii339/x86madd/query.txt` (sha256
`2d220a28…`), object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`), expected conclusion `00dd0e49…`.

```
$ tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii421/emitted.tactic \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii421/sealed
...
cap.sh: group=322578 rc=0 sampled_group_peak_rss_kb=5974948 max_process_vmhwm_kb=1360024
===RESIDUAL===
4 subgoals (4 total)
...
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii421/emitted.tactic sha256=53a650b8541a5429ad28aa336e91f27933be7509d8a7d2e014bb271b1819e3c8
expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The expected statement digest is unchanged, so the refusal is the open residual,
not a wrong conclusion.

## 5. The four residuals

In residual order.

1. `ensures x86` `RIP = pc + 101 → pc + 124` — the inner PADOWN **exit**. The
   arm reverts whole; the store-isolation facts attach (XCII.420), the
   simulation/conservation tail does not.
2. `forall i'. … ==> ensures x86` `RIP = pc + 76 → pc + 101` — the inner **body**
   preservation. The arm reverts whole.
3. `ensures x86` `RIP = pc + 30 → pc + 76` — the inner **initial**. The branch
   now resolves and runs to `s14` (`read RIP s14 = word (pc + 76)`); the
   remaining goal is the inner-head postcondition, four conjuncts:

   ```
   word_add (word i) (word 1) = word i /\
   word_sub (word_add (word i) (word 1))
     (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1)
      else word m) = word m /\
   l0 + 2 EXP 64 * h0 + 2 EXP (2 * 64) * val (word 0) =
     2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s14) /\
   (forall t. t < 0 ==> c4 t = 0) /\
   h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\
   word_sub
     (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1)
      else word m)
     (if val (word_add (word i) (word 1)) < n then word 0
      else word_sub (word_add (word i) (word 1)) (word n)) =
   word (MIN (i + 1) m - ((i + 1) - n))
   ```

   The first conjunct is the threaded outer counter `read R10 = word i` at a
   point where the decoded prologue has already executed `inc r10`; the second
   is the threaded destination argument `read RDX = word m` at a point where the
   prologue has overwritten `RDX` with the clamp difference. Both are invariant
   terms, not branch facts.
4. `ensures x86` `RIP = pc + 30 → pc + 124` under
   `MIN (i + 1) m - ((i + 1) - n) = 0` — the inner **zero-trip**. The strict
   diagnostic (`TEKMERION_STRICT_ZT=1`) shows the taken edge resolves and the
   simulation reaches the epilogue store; it then fails
   `NONSELFMODIFYING_STATE_UPDATE_TAC` with `could not prove that updates will
   not modify the program code` at the store
   (`add %r13,(%rsi)`), log `.bench/xcii421/sealed_strictzt.log`. The emitted
   invariant names `read RSI s = word z` at every pass, while the emitted
   sub-block non-overlap fact is stated at `word_add (word z) (word (8 * i))`;
   the store address therefore reduces to the static base. (That mismatch is
   read from the emitted text and the residual; the causal link is an
   inference.)

## 6. What the change measured

* The inner-initial branch resolution **attaches**. Before this change the arm
  failed inside `x86_padown_branch_resolution` (the flag relation could not be
  found) and reverted whole. The sealed residual now carries the full `s0..s14`
  hypothesis stack and `read RIP s14 = word (pc + 76)`.
* The zero-trip arm **reaches** the epilogue store instead of falling to
  `ALL_TAC` (strict diagnostic). Its remaining failure is the store frame, not
  the branch edge.
* The remaining residuals are invariant-rendering gaps: the threaded outer
  invariant must name the decoded post-prologue counter value, must not carry
  registers the prologue overwrites, and must name each advancing pointer at its
  decoded per-pass offset. That is the T11.66.7 frame-fact slice (pointer
  updates and store frames), not the branch resolver.

## 7. The construction record: unchanged, with reason

The sealed path returns no `CheckedVerdict`, so the record is left at
`emitter_reproduces: false`, `hand_choices.count: 18`. No hand choice has been
retired: the branch choice is now generated, but the proof does not close from
the emitted candidate, and the remaining hand-supplied facts (the per-pass
pointer terms and the pass-count arithmetic) are still in the harness. The
record file is unchanged.

## 8. Controls

ARM byte-identity:

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii421/arm.answer
$ wc -c .bench/xcii421/arm.answer
123568 .bench/xcii421/arm.answer
$ sha256sum .bench/xcii421/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii421/arm.answer
```

Library tests (801 before this change; three decoder tests added):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 804 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Emitter/decoder integration tests:

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; ... 0 filtered out
```

The three new library tests are `the_branch_target_resolves_without_an_architecture_name`,
`the_compare_frame_exposes_the_flag_and_operand_facts` and
`the_compare_frame_refuses_a_non_conditional_branch`; the new integration test is
`the_x86_taken_edge_and_compare_frame_are_decoded` (it also pins the ARM sha).

Kernel library:

```
$ tools/check_kernel_library.sh --cap 12G --timeout 1800
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 9. What is claimed

* **Claimed:** the taken edge is resolved ISA-neutrally from the decoded
  compare/branch pair and the flag model (`decode_branch`/`compare_frame`,
  `decoded_branch_target`), with no `"arm"` literal gating an x86 path; the
  compare's read flags and the prologue's operand registers are nominated from
  the decoded pair, and the bound copy the guard reads is generated from the
  decoded preamble move; the inner-initial branch resolution now attaches
  (measured at `s14`, `RIP = pc + 76`); the zero-trip arm reaches the epilogue
  store instead of `ALL_TAC`; the ARM answer is byte-identical; 804 library
  tests, 33 integration tests and the kernel library check pass; the sealed
  residual is exactly the four subgoals named in §5.
* **Not claimed:** a `CheckedVerdict` for the x86 emitted candidate,
  `emitter_reproduces: true`, or that the four remaining obligations are closed.
  The remaining blockers are named (invariant rendering: post-prologue counter,
  overwritten argument registers, per-pass pointer offsets, store frame), not
  guessed. Coverage, the construction record and the hand-choice count are
  unchanged.
