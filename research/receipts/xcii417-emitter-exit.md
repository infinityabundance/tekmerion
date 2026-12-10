# XCII.417 — the terminal exit stitch is arity-safe and stops at the declared end label; the remaining x86 residual is named

**Status.** **Partial.** The emitted x86 `bignum_madd` candidate no longer raises
`seqapply: Length mismatch` at marker 203. The terminal exit simulation now stops at the
statement's declared end label (`pc + 0x84`) instead of running through the six trailing
`pop`s and the `ret`, and the stitch keeps every helper continuation inside the second
`THENL` arm, so a helper that stays open can no longer replicate the chain. The sealed path
returns **no `CheckedVerdict`**: the candidate fails closed with **6 residual subgoals**, the
first being the terminal conservation conjunction. The three general facts still missing are
named in §5; they are not constants and none is a target-specific branch.

The ARM answer changed only by the arity-safe regrouping (its derived exit state is the same
`s3`). The regrouped ARM answer was re-sealed on the ARM object and is a `CheckedVerdict`
with `hyp=0` and mask `[1,2,3]` (§6).

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          22          75           0          27         102
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  109G  92% /mnt/1tb_kingston
```

One HOL process at a time; the stamped kernel `.bench/hol-light-stamp3` and the
`.bench/xcii34/gen` library were reused (no rebuild). Every allocating command ran through
`tools/cap.sh` (`8G` cargo, `12G` HOL). No cap fired. Available memory stayed above 3× the
12G cap.

## 2. The exit simulation stopped at the `ret`, not at the end label

The measured candidate at this HEAD simulated the exit with `X86_SIM_TAC (1--9)` and reached
`RIP = pc + 142` (`0x8e`, the `ret`), while the statement's postcondition is
`read RIP s = word (pc + 132)` (`0x84`, the loop end label). The goal at the stitch therefore
contained the false conjunct `word (pc + 142) = word (pc + 132)` **before** any arithmetic
ran; no close can discharge it. A probe at the exit recorded it verbatim.

`src/tools/emit.rs::decoded_exit_length` now computes the length from the statement and the
decoded slice: the last `read PC/RIP s = word (pc + n)` of a short specification is the
postcondition (the end label), and the length is the step index of that address minus the
test index. On x86 the end label is three instructions after the test (`cmp; jb; mov`); the
six `pop`s and the `ret` lie beyond it. On ARM the end label *is* the `ret`, so the same
computation reduces to `ret_step - test_step` and the ARM state is unchanged (`s3`).

`terminal_exit_stitch` now takes the exit state as a parameter instead of formatting
`{state}3`; `assemble_madd_candidate` passes `s{exit_len}` to both the stitch and
`render_discovered_invariant_exit`. The hard-coded `s3` was the ARM epilogue's step count and
named the wrong state on a longer x86 epilogue.

With the length corrected the exit goal is exactly the two terminal conjuncts:

```
read (memory :> bytes (word z,8 * p)) s3 = lowdigits (a * b + c) p /\
(m + n <= p
 ==> 2 EXP (64 * p) * val cout + read (memory :> bytes (word z,8 * p)) s3 =
     a * b + c)
```

## 3. The stitch no longer assumes its helpers close

The old chain was a linear sequence

```
SUBGOAL_THEN X … THENL [attempt; ALL_TAC] THEN <next> …
```

`THEN` applies `<next>` to *every* goal the first `THENL` produced. If `attempt` left its
subgoal open, `<next>` ran on both the residual and the main goal; the following `THENL` then
saw more goals than it had arms and raised `seqapply: Length mismatch` — the marker-203
failure. The helpers were assumed to close because they did on ARM.

The stitch now moves each continuation into the second arm:

```
SUBGOAL_THEN X … THENL [attempt; <next>]      (nested, one per helper)
```

so each `SUBGOAL_THEN` produces exactly its one subgoal plus the main goal, every `THENL`
always has exactly two arms, and a failed `attempt` leaves only its own subgoal. The final
two-conjunct close is wrapped in `TRY (…)`: the close is attempted only against the two
conjuncts, and if any of its inner `MATCH_MP_TAC`s does not match, the exit conjunction is
left as the residual rather than raising. No routine name, register list, task id or step
count is used; the state and length are derived.

## 4. The sealed x86 verdict (verbatim)

Inputs unchanged: frozen statement
`.bench/xcii339/x86madd/query.txt` sha256 `2d220a28…`, object
`.bench/s2n-bignum/x86/generic/bignum_madd.o` sha256 `2cd7c6ce…`. The manifest records
`expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f`,
so the conclusion still matches `00dd0e49…`.

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The tactic no longer raises (no `TACTIC EXCEPTION`, no `Length mismatch`); it leaves a
residual. `print_goalstack` reports `6 subgoals (6 total)`. The decisive one is the terminal
conservation conjunction quoted in §2; the other five are the pre-existing open obligations
of the candidate (three `ensures x86`, one `ALL (nonoverlapping …)`, one `forall i'. …`).

## 5. The general rules still missing (exact, none a constant)

1. **The invariant's diagonal index.** `inner_operand_indices` (`positional.rs`) applies the
   x86 *store* offset `-1` to the *loop-head* counter and yields `a[(r - n) + k]`, while the
   decoded product diagonal is `a[((r + 1) - n) + k]` — the start that
   `KernelPlan::diagonal_start_in` already states and that the committed capture harness uses.
   Correcting it in place (using the pass index, not the store row, for the operand pair)
   makes the emitted invariant match the decoded products, but it also invalidates the
   generated inner-body / back-edge derivations, which were proved against the old index. The
   correction is therefore a separate construction in the invariant derivation, not a stitch
   constant. It was applied experimentally and reverted: with it the exit goal is reached but
   the earlier obligations (the `forall i'` body and the `ensures` goals) reopen.
2. **The top overflow channel.** The emitted outer invariant carries a free `num -> num`
   `c4` in `2 EXP (3*64) * nsum … c4`, but the theorem requires that sum to be `0`. The
   harness discharges it by *defining* `c4` as the fourth accumulator word and proving
   `C4_PREFIX_INDEX` / `C4_OVERFLOW_ZERO_X86` from `ACC_BOUND_3WORD`. The emitter neither
   defines `c4` nor has those two general lemmas in its inlined library.
3. **The `bigdigit` → `val` bridge.** The transported invariant sums
   `bigdigit b (…) * bigdigit a (…)`; the `CONJ1` diagonal uses
   `val (read (memory :> bytes64 …))`. The harness bridges them with
   `BIGDIGIT_BYTES64_VAL` and `MADD_BIGDIGIT_SUM_READ`; neither is in the inlined library.

All three are general (a correct decoded index, a defined overflow channel with its range
lemons, and a limb-read bridge). None is keyed to `madd` or to ARM. Adding them changes the
inherited library and the invariant derivation, so this receipt stops at the named residual
and leaves the record fail-closed.

## 6. The ARM answer is still a CheckedVerdict

The regrouping changes the ARM answer text (the continuations are now nested), not its
derived state (`s3`). The regrouped answer (123568 B, sha256 `3bee1769…`) was re-sealed on the
ARM object `.bench/s2n-bignum/arm/generic/bignum_madd.o`:

```
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=de78735c9a0c61fe4cbfbc91739a4eff110fc73bf0b56b1b59010f13b3aee2dc hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=efbcd67b4041a2d4e909c13558ee06449f4f7b5342ddf151efcbd4ece817d32f
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=de78735c9a0c61fe4cbfbc91739a4eff110fc73bf0b56b1b59010f13b3aee2dc answer_sha256=3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f object_sha256=efbcd67b4041a2d4e909c13558ee06449f4f7b5342ddf151efcbd4ece817d32f hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_madd.BIGNUM_MADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

## 7. Hand choices

`research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`
is left unchanged: `emitter_reproduces: false`, `hand_choices.count: 18`. The stitch change
adds no per-routine fact and no constant, but the emitter still does not reproduce the sealed
theorem, so the 18 harness choices remain the hand choices. Lowering the count would claim a
reproduction that §4 does not support.

## 8. Tests and clippy

* `src/tools/emit.rs::backend_tests::the_terminal_exit_stops_at_the_declared_end_label` —
  new: the exit length is three decoded steps to the end label, four to the `ret` when no
  postcondition is declared.
* `tests/tools_derive.rs::the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged`
  — updated the ARM pin to the re-sealed regrouped answer (123568 B, `3bee1769…`).
* `src/tools/emit.rs::backend_tests::the_default_madd_answer_is_byte_identical_without_the_baseline_flag`
  — same updated ARM pin, with the reason.

`cargo test --offline --lib`: **801 passed, 0 failed**. The two integration tests above pass
under `cargo test --offline --test tools_derive`. `cargo clippy --offline --all-targets` is
clean.

## 9. What is claimed

* **Claimed:** the terminal exit simulation length and state are derived from the statement
  and the decoded slice (no `s3` constant, no false `RIP` goal); every `THENL` in the stitch
  has exactly the two goals `SUBGOAL_THEN` produces and a failed helper cannot replicate the
  chain; the ARM answer still closes with a `CheckedVerdict`.
* **Not claimed:** a `CheckedVerdict` for the x86 emitted candidate, `emitter_reproduces: true`,
  or that the three missing general facts (§5) are supplied. Coverage and the construction
  record are unchanged.

Commit: the `staging` commit that carries this receipt (see `git log -1`).
