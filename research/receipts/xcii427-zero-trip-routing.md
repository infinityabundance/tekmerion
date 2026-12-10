# XCII.427 — routing the zero-trip goals through normalisation and the pointer identity

**Status.** **Partial, fail-closed.** The literal-word pass now runs where the
x86 PADOWN *initialisation* goal is created, and the zero-trip postcondition's
pointer successor and counter step are consumed before the conservation is
attempted. The initialisation residue (the six-conjunct goal that printed
`val (word 0)`) **closes**. The x86 emitted candidate still fails closed with
**three** residuals: the inner exit, the inner body, and the zero-trip store
*conservation* (the pointer and counter conjuncts are gone). No
`CheckedVerdict`; the construction record is unchanged
(`emitter_reproduces: false`, `hand_choices.count: 18`).

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          43           2           0          77          82
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  108G  92% /mnt/1tb_kingston
```

One HOL process at a time. The stamped kernel `.bench/hol-light-stamp3`, the
`.bench/xcii34/gen` x86 library and the frozen statement
`.bench/xcii339/x86madd/query.txt` were reused. Cargo and the build ran under
`tools/cap.sh 8G`, the sealed capture under `tools/cap.sh 12G`. Available
memory stayed above `3 × 12G`.

**A cap fired once, and it is recorded as a result.** The first version of the
initialisation close used `MATCH_MP_TAC INNER_INIT_WORD_ADD THEN REPEAT CONJ_TAC
THEN ASM_ARITH_TAC` (the hand harness's tactic). Replayed on the initialisation
goal, `ASM_ARITH_TAC` searched the whole decoded-conservation context and the
12G address-space cap fired:

```
Fatal error: allocation failure during minor GC
cap.sh: group=810838 rc=134 sampled_group_peak_rss_kb=12316568 max_process_vmhwm_kb=12316568
```

The close was **not** silently re-run under the same cap. It was replaced (at
the cause) with the goal-directed derivation the zero-trip counter close already
uses — `SUBGOAL_THEN i < 2 EXP 64` / `i + 1 < 2 EXP 64` by small `ARITH_RULE`
steps, then the fact — so no context-wide arithmetic search runs. The bounded
form does not fire the cap (section 5).

## 2. Where the zero-trip goals are created

Both goals are created in
`src/tools/emit.rs::inner_padown_close_checked_with_code_bytes`, not in the
guarded tail that previously carried the pass:

* **The initialisation/invariant goal (residual 3).** The `initial` arm
  (`match prologue_split`, the `Some((pre, branch)) if x86` arm) runs the
  decoded prologue and ends with
  `ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[rw_empty]`. That is the goal
  that printed
  `l0 + 2 EXP 64 * h0 + 2 EXP (2 * 64) * val (word 0) = 2 EXP 64 * h0 + l0`
  — the decoded `xor r15,r15` left the literal in the post-state.
* **The store-conservation goal (residual 4).** The `zero_attempt`/`zero_tail`
  arm ends with `zero_conserv` and then `ASM_REWRITE_TAC[]`; the conjunction
  `pointer successor /\ CONSERV_ZERO equation` is the postcondition the
  zero-extent simulation leaves.

The pass was previously emitted only in the derived exit and in the guarded
zero-trip tail *after* the simulation, so it could not reach the goal text these
arms create.

## 3. What changed at each creation site

* `initial` (x86 arm): after the final-state simplification the emitted tactic
  now runs the literal-word pass **on the goal** (`REWRITE_TAC[VAL_WORD;
  DIMINDEX_64]`) and folds the resulting `0 MOD 2 EXP 64` (`MOD_0`). Both
  `ORELSE` arms (the decode-and-step arm and the accumulate fallback) carry it.
* The same arm appends a guarded six-conjunct close built from two inline
  `let ... in` facts (`MADD_X86_INIT_HELPERS`: `INNER_INIT_WORD_ADD`,
  `INNER_INIT_RBX`) — the same facts the hand harness proves. The close is
  `TRY (...)`-guarded, so an unexpected shape leaves the (now literal-free)
  residual instead of reverting the split.
* `zero_conserv` (x86 with the derived pointer successor): the
  `CONJ_TAC THENL [...]` split is replaced by
  `TRY (REWRITE_TAC[MADD_POINTER_SUCCESSOR; AND_CLAUSES])` (the pointer
  identity is a rewrite; `AND_CLAUSES` collapses `T /\ p`), then
  `TRY (CONJ_TAC THENL [zero_word_step ; ALL_TAC])` for the counter step, then
  `TRY (REWRITE_TAC[GSYM EXP_MULT] THEN MATCH_MP_TAC CONSERV_ZERO)`.
  `zero_word_step` was wrapped in `TRY` so a non-counter first conjunct cannot
  raise and revert the whole split. The non-x86 path is byte-for-byte the old
  `CONJ_TAC THENL [zero_word_step ; ...]`.

No target name, register list, task id or step count is keyed in the change.
The new helper block is emitted only on the x86 route.

## 4. Emission

```
$ ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii427/x86.answer
wrote .bench/xcii427/x86.answer ... bytes=113546
$ sha256sum .bench/xcii427/x86.answer
e1500785a98e5774f4eab8e8063d08cb0642a556d7050fca1def077bdfabb95f  .bench/xcii427/x86.answer
```

The answer contains **zero** occurrences of `val (word 0)` (previously one in
the initialisation residual) and carries `INNER_INIT_WORD_ADD`,
`INNER_INIT_RBX` and `MADD_POINTER_SUCCESSOR`.

## 5. The sealed run

Inputs: object `.bench/s2n-bignum/x86/generic/bignum_madd.o` (sha256
`2cd7c6ce…`), frozen statement `.bench/xcii339/x86madd/query.txt` (sha256
`2d220a28…`), expected conclusion `00dd0e49…`.

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii427/x86.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii427/sealed
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=875374 rc=0 sampled_group_peak_rss_kb=447064 max_process_vmhwm_kb=447064
```

The transcript measures:

```
===RESIDUAL===
3 subgoals (3 total)
```

The three residuals are:

1. `ensures x86` `RIP = pc + 101 → pc + 124` — the inner **exit**
   (non-empty diagonal).
2. `forall i'. … ==> ensures x86` `RIP = pc + 76 → pc + 101` — the inner
   **body**.
3. `z0` at `pc + 30` → `s18` at `pc + 124` — the **store conservation** alone:
   ```
   2 EXP (64 * (i + 1)) *
     (2 EXP 64 * bitval (… h0 + bitval (… Zi + l0 …)) MOD 2 EXP 64 +
      val (word_add (read R14 z0) (word (bitval (… Zi + l0 …))))) +
   read (memory :> bytes (word z,8 * p)) s18 +
   2 EXP (3 * 64) * nsum {r | r < i + 1} … c4 =
   c + nsum {r | r < i + 1} … (bigdigit b … * bigdigit a …)
   ```
   The pointer identity
   `word_add (word_add (word z) (word (8 * i))) (word 8) =
    word_add (word z) (word (8 * (i + 1)))` and the counter step
   `word_add (word i) (word 1) = word (i + 1)` no longer appear: both are
   consumed before the conservation.

**Closed:** the initialisation residue (residual 3 of XCII.425), and the pointer
and counter conjuncts of the zero-trip postcondition.
**Not closed:** the store conservation. `MATCH_MP_TAC CONSERV_ZERO` does not
unify with the residual's middle term
`read (memory :> bytes (word z,8 * p)) s18 + 2 EXP (3 * 64) * nsum …`;
the x86 store `add qword ptr [rsi],r13` needs its own **store-frame
instantiation** (the pre-store decomposition
`Z(s12) = B^i * z_i + Rghost` and the post-store frame
`Z(s18) = B^i * val(word_add z_i l0) + Rghost`) plus the two-step carry identity
`B*h0 + l0 + z_i = B*C' + z_new`. The ARM template
(`MADD_ZERO_TRIP_CLOSE_TEMPLATE`) supplies that chain, but its accumulator
section consumes the ARM `sum_s2`/`sum_s3`/`carry_s2`/`carry_s3` ghosts, which
the x86 register-only prologue does not produce. The missing piece is the
x86/register-only half of the terminal conservation close (same composition gap
as T11.71.3), not a constant or a branch.

## 6. Controls

ARM byte-identity (the new pass and close are gated to the x86 `initial` arm and
the x86-pointer `zero_conserv` form):

```
$ ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii427/arm.answer
wrote ... bytes=123568
$ sha256sum .bench/xcii427/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii427/arm.answer
```

Library tests:

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 847 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The new unit test is
`emit::backend_tests::the_x86_init_helper_is_an_inline_let_binding`.

Integration tests:

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive \
    --test xcii185_inner_premises --test xcii210_body --test xcii211_pointers \
    --test xcii212_wiring --test xcii213_body_conjuncts --test xcii214_body_stepper \
    --test xcii219_fail_open --test xcii253_x86_madd_decode \
    --test xcii364_x86_madd_zero_trip --test xcii424_inner_addend
(all: ok; tools_derive 33 passed)
```

`tools_derive::the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged`
now additionally asserts no `val (word 0)`, the two inline init facts, and the
pointer-successor rewrite.

Kernel library:

```
$ tools/cap.sh --timeout 1800 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 7. Hand choices

No `CheckedVerdict` was produced, so `hand_choices` is **not** recomputed. The
record stays at `emitter_reproduces: false`, `hand_choices.count: 18`. The
literal pass and the pointer/counter consumption are inputs a future verdict
will retire; they are not a verdict.

## 8. What is claimed

* **Claimed:** the literal-word pass runs where the x86 PADOWN initialisation
  goal is created, so `val (word 0)` no longer survives into the goal; the
  initialisation residue closes from two inline facts with a bounded,
  goal-directed derivation (no context-wide `ASM_ARITH_TAC`); the zero-trip
  pointer successor is consumed by
  `REWRITE_TAC[MADD_POINTER_SUCCESSOR]` and the counter step by
  `zero_word_step`; the ARM answer is byte-identical (`123568 B`,
  `3bee1769…`); 847 library tests, the listed integration tests and the kernel
  library check pass.
* **Not claimed:** a `CheckedVerdict`, `emitter_reproduces: true`, or that the
  store conservation, inner body or inner exit is closed. The measured residuals
  are the exact failure state above.
