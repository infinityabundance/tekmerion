# XCII.210 — the `madd` inner-body premise (`goal 0`, 46 hypotheses)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `f5f60ff` (`TODO: T11.40.8.1 and .2 done; residual now 3 at XCII.209`)
- Predecessor: `research/receipts/xcii209-bridge.md`
- Deliverable: localise and, if possible, close the third `NESTED_CONSERVATION`
  residual — the inner-body preservation at `s8`; at most two captures.
- Result, in one line: **capture 1 changed nothing (`subgoals:3`, snapshot
  byte-identical `e9ac81a6…`), proving the body guard hides no raise; the goal
  is a post-state conjunction left by the arithmetic tail. Capture 2's split
  attempt failed in the process (`ProcessFailed`, rc=134). The blocker is
  structural: the generated inner invariant omits the `x14`/`x15` pointer
  components, so the accumulator conjunct is unprovable. The guard and the
  emitter were restored; the emitted artifact is back to the sealed XCII.209
  `5da4ab88…`.**

## 1. Resources (`AGENTS.md` §7a)

At the start of the task:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          21          88           0          17         105
Swap:            125          32          92
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.05 avg300=0.10 total=1087129896
full avg10=0.00 avg60=0.05 avg300=0.09 total=1076917296
```

Immediately before capture 1:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          21          74           0          30         104
Swap:            125          31          94
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=1087143639
full avg10=0.00 avg60=0.00 avg300=0.00 total=1076930195
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  152G  88% /mnt/1tb_kingston
```

Immediately before capture 2:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          21          85           0          19         104
Swap:            125          31          94
$ cat /proc/pressure/memory
some avg10=0.99 avg60=0.24 avg300=0.05 total=1087342243
full avg10=0.99 avg60=0.24 avg300=0.05 total=1077127354
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  152G  88% /mnt/1tb_kingston
```

Available memory (104–105 GB) is far above `3 × 3G`; disk had 152 GB free.
Each capture ran under a 3 GB per-process cap, one at a time, no other proof
build running. These are the only two capture runs.

## 2. Capture 1 — the guard hides no raise

`src/tools/emit.rs`, `inner_padown_close` only:

1. the `TRY` around `{body_step}` was removed (the other four premises kept
   their guards), per the brief;
2. `ARM_ACCSIM_TAC` was inlined as its definition
   (`REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
   ARM_ACCSTEPS_TAC … THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
   REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[]`) and three
   `PRINT_GOAL_TAC`s were added — before the simulation, after the steps, and
   before the arithmetic tail. `PRINT_GOAL_TAC` is `fun gl -> print_goal gl;
   ALL_TAC gl`, so it does not change the proof state. This is the "dump the
   goals" step of the brief (`print_goal` prints the hypotheses too).

Command (the brief's):

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii210/final
```

Verbatim:

```
=== emitter ===
$ emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/xcii210/final/emitted.tactic
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=34001 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=34001 outer_composed=true summed=["X10"]
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii210/final/emitted.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=415820
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii210/final/emitted.tactic bytes=415820 sha256=f34d2e0ebb86ba85b3aa9fdb1d5ddca49479fb0f0446430bafddcc3a9c43d762
manifest=library closure=complete hashed=6 unhashed=0 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_library=complete
manifest=kernel closure=complete hashed=4 unhashed=0 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_kernel=complete
manifest=execution closure=open hashed=13 unhashed=3 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_execution=open
unhashed=findlib-stdlib-interfaces:/mnt/1tb_kingston/Tekmerion/.bench/hol-light/_opam/lib/ocaml
unhashed=system-linker:/usr/bin/ld
unhashed=system-libc
CAPTURE_PROBLEM_ID=3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd
CAPTURE_ATTEMPT_ID=0a689c17a3152649cddc8dafb667eba85dd8000474547c2c77e1e8f87c254e24
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"0a689c17a3152649cddc8dafb667eba85dd8000474547c2c77e1e8f87c254e24","subgoals":3,"snapshot_sha256":"e9ac81a616c20f56e2da89a15aec4b3dc013f00b909088041425753423b8ca1a","snapshot_bytes":9762,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=1833802 rc=20 sampled_group_peak_rss_kb=142312 max_process_vmhwm_kb=137452
```

The snapshot `e9ac81a616c20f56e2da89a15aec4b3dc013f00b909088041425753423b8ca1a`
(`9762` B) is **byte-identical** to XCII.209 capture 2. Removing the guard
therefore changed nothing: `body_step` does not raise, it succeeds and leaves
a goal. The artifact was archived as `.bench/xcii210/final/emitted.tactic`
(`sha256=f34d2e0e…`, `415820` B).

### 2.1 The pre-simulation goal (verbatim, printed by the artifact)

The hypotheses are the 24 context facts; the goal is the `ensures` premise
(progress `i'+1` at `pc+80`, progress `i'` at `pc+112`). The invariant's
register components are `X0..X5`, `X9`, then `X10`, and the accumulator
summary:

```
 23 [`val (word i') = i'`]

`ensures arm
 (\s.
      aligned_bytes_loaded s (word pc) bignum_madd_mc /\
      read PC s = word (pc + 80) /\
      (read X0 s = word p /\
       ...
       read X9 s = word i /\
       bignum_from_memory (word x,m) s = a /\
       bignum_from_memory (word y,n) s = b /\
       2 EXP (64 * i) * (2 EXP 64 * h0 + l0) +
       bignum_from_memory (word z,p) s =
       c + nsum {x9 | x9 < i} (...) /\
       c < 2 EXP (64 * p)) /\
      val (read X6 s) +
      2 EXP 64 * val (read X7 s) +
      2 EXP (2 * 64) * val (read X8 s) =
      2 EXP 64 * h0 +
      l0 +
      val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) +
      nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)}
      (\j. ... ) /\
      i' + 1 <= MIN (i + 1) m - ((i + 1) - n) /\
      (h0 < 2 EXP 64 /\ l0 < 2 EXP 64) /\
      read X10 s = word (i' + 1))
 (\s. ... read PC s = word (pc + 112) ... val (read X6 s) + ... /\
      nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (...) /\
      i' <= MIN (i + 1) m - ((i + 1) - n) /\
      read X10 s = word i') /\
      (read ZF s <=> i' = 0))
 (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,,
  MAYCHANGE [NF; ZF; CF; VF] ,,
  MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (word z,p)])
```

**There is no `read X14 s`, no `read X15 s`, and no relationship between the
loaded operands and the array indices.** This is the structural finding in §5.

### 2.2 The post-simulation goal (verbatim)

After `ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[]` the 46 hypotheses are
`0..45`; the surviving conclusion is the four-conjunct conjunction:

```
`val (read X6 s8) +
 2 EXP 64 * val (read X7 s8) +
 2 EXP (2 * 64) * val (read X8 s8) =
 2 EXP 64 * h0 +
 l0 +
 val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. ... val (read ...) s8 * val (read ...) s8) /\
 i' <= MIN (i + 1) m - ((i + 1) - n) /\
 word_sub (word (i' + 1)) (word 1) = word i' /\
 (val (word_sub (word (i' + 1)) (word 1)) = 0 <=> i' = 0)`
```

The hypothesis list is exactly the 24 pre-state facts transported to `s8`
plus the simulator's flag/`PC` facts (`read X10 s8 = word_sub …`,
`read PC s8 = word (pc + 112)`, the `MAYCHANGE`). **It contains no pre-state
accumulator equality** (the hypothesis at progress `i'+1` is gone) and **no
real-valued accumulator chain** (`grep -c "2 pow 64"` on the console is `0`).
The pre-tail print shows the next arithmetic step only rewrites the flag:

```
 i' <= MIN (i + 1) m - ((i + 1) - n) /\
 word_sub (word (i' + 1)) (word 1) = word i' /\
 (val (word (i' + 1)) = val (word 1) <=> i' = 0)
```

so the exact sub-tactic that leaves the residual is the **final
`ASM_SIMP_TAC[WORD_SUB; VAL_WORD; VAL_WORD_1; ARITH]`**: it never applies
`CONJ_TAC`, and the accumulator conjunct has no pre-state input. This is not a
raised tactic (the count and snapshot did not move when the guard was removed).

## 3. Capture 2 — the split attempt failed in the process

Capture 2 changed only `body_step`: the XCII.209 tail was followed by

```
REPEAT CONJ_TAC THENL
  [ ALL_TAC;
    ASM_ARITH_TAC;
    CONV_TAC WORD_RULE;
    (SUBGOAL_THEN `i' + 1 < 2 EXP 64` ASSUME_TAC THENL
     [ ASM_ARITH_TAC; ALL_TAC ]) THEN
    ASM_SIMP_TAC[DIMINDEX_64; MOD_LT] THEN ARITH_TAC ]
```

and the `TRY` was restored. Same command, workdir `.bench/xcii210/final2`.
Verbatim:

```
=== emitter ===
$ emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/xcii210/final2/emitted.tactic
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=33780 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=33780 outer_composed=true summed=["X10"]
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii210/final2/emitted.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=415599
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii210/final2/emitted.tactic bytes=415599 sha256=39310de2d1ca977d39c147628854bdeda8a60b146bf88487c2fd1b65fdf9bb7d
manifest=library closure=complete hashed=6 unhashed=0 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_library=complete
manifest=kernel closure=complete hashed=4 unhashed=0 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_kernel=complete
manifest=execution closure=open hashed=13 unhashed=3 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_execution=open
unhashed=findlib-stdlib-interfaces:/mnt/1tb_kingston/Tekmerion/.bench/hol-light/_opam/lib/ocaml
unhashed=system-linker:/usr/bin/ld
unhashed=system-libc
CAPTURE_PROBLEM_ID=3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd
CAPTURE_ATTEMPT_ID=42b2cf23e54bd62b432ddcc079bdcc219af2915c877462e76c6bfa61bcfc9826
=== capture exit rc=134 ===
CAPTURE_OUTCOME={"outcome":"ProcessFailed","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"42b2cf23e54bd62b432ddcc079bdcc219af2915c877462e76c6bfa61bcfc9826","reason":"capture exited 134"}
EMITTED_SUBGOALS=unknown reason=the capture process failed (ProcessFailed)
cap.sh: group=1852084 rc=22 sampled_group_peak_rss_kb=141996 max_process_vmhwm_kb=137076
```

(rc=22 is `capture_emitted.sh` reporting `ProcessFailed`; the outer `cap.sh`
wrapper's sampled peak is only the driver's.) The inner kernel process line,
from `.bench/xcii210/final2/emitted.console`, is the decisive one:

```
Stepping to state s8
CPU time (user): 0.009048
Fatal error: allocation failure during minor GC
/mnt/1tb_kingston/Tekmerion/tools/cap.sh: line 226: 1852766 Aborted                    (core dumped) setsid -w bash -c '
...
cap.sh: group=1852766 rc=134 sampled_group_peak_rss_kb=2879728 max_process_vmhwm_kb=2879728
```

**No residual was produced.** The 3 GB cap fired in the body premise; the
capture is a process failure, not a subgoal count. The exact residual for
capture 2 is therefore "none — the process aborted"; what the body premise
would have left is the capture-1 goal of §2.2.

## 4. Off-capture probe (not a capture)

Before spending capture 2, the exact premise printed in §2.1 was replayed in
the genuine ARM prelude (`open X25_prelude_arm; open X25_defs`) with the ELF
object defined by `define_from_elf`; the goal was a nested implication chain of
the 24 hypotheses over the verbatim `ensures` term, with every `word` pinned
to `num -> int64`. The probe lives at `.bench/xcii210/probe/` and is not a
harness capture; no count from it is claimed.

Outputs (verbatim, decisive lines):

- Replaying `X_GEN_TAC`/`REPEAT DISCH_TAC` then
  `ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [3;5;6;7] (1--8)` reproduces the same
  46-hypothesis post-state goal as capture 1 — no pre-state accumulator, no
  real facts. The reconstructed goal is faithful.
- With the non-discarding `ARM_VSTEPS_TAC … (1--3)` the third state carries
  the mul fact and the load provenance:
  ```
  58 [`read X11 s2 = read (memory :> bytes64 (read X14 s0)) s0`]
  93 [`read X13 s3 = ...`]
  ```
  They are present with the verbose stepper and absent after
  `ARM_ACCSIM_TAC`, i.e. `DISCARD_OLDSTATE_TAC` drops them.
- The split's failure on the exact residual context:
  ```
  SPLIT FAILED: Failure("seqapply: Length mismatch")
  ```
  `print_goalstack` shows `4 subgoals` — the conjunction is left-associated
  (`((summary /\ domain) /\ counter) /\ flag`), so `REPEAT CONJ_TAC THENL
  [...]` does not line up. A right-nested `CONJ_TAC THENL [...]` fails with
  `Failure("CONJ_TAC")` for the same reason.
- The three arithmetic conjuncts *are* provable in isolation (verbatim outputs):
  ```
  C_WORDRULE: OK
  C_SIMP: FAIL Failure("TAC_PROOF: Unsolved goals")
  C_EQIMP: FAIL Failure("MATCH_MP_TAC: No match")
  F_SIMP: OK
  F_SIMP2: OK
  ```
  ```
  BOUND_ASM: OK
  BOUND_MINS: OK
  DOM_ASM: OK
  ```
  i.e. the counter conjunct closes with `CONV_TAC WORD_RULE`, the flag with a
  derived `i' + 1 < 2 EXP 64` bound plus `REWRITE_TAC[DIMINDEX_64]` and
  `ASM_SIMP_TAC[MOD_LT]`, and the domain with `ASM_ARITH_TAC`.

Probe resource lines (6 G / 3 G, one at a time, no other build):

```
cap.sh: group=1838537 rc=0 sampled_group_peak_rss_kb=29200 max_process_vmhwm_kb=13844
cap.sh: group=1838571 rc=0 sampled_group_peak_rss_kb=37516 max_process_vmhwm_kb=23408
cap.sh: group=1838609 rc=0 sampled_group_peak_rss_kb=185580 max_process_vmhwm_kb=185580
cap.sh: group=1855854 rc=0 sampled_group_peak_rss_kb=160656 max_process_vmhwm_kb=160656
cap.sh: group=1857143 rc=0 sampled_group_peak_rss_kb=29804 max_process_vmhwm_kb=23408
```

## 5. The structural blocker

The accumulator conjunct needs
`A(s8) = A(s0) + product`, then the sum split
`Σ_{j < N-i'} f j = Σ_{j < N-(i'+1)} f j + f (N-i'-1)`, and finally

```
product = f (N - i' - 1)
        = val (read (memory :> bytes64 (word_add (word x) (word (8 * u))))) s8
        * val (read (memory :> bytes64 (word_add (word y) (word (8 * v))))) s8
```

with `u = (i+1) - n + (N - (i'+1))` and `v = i - ((i+1) - n) - (N - (i'+1))`.
The body's loads are at `read X14 s0` and `read X15 s0 + 8 * read X10 s0`.
The generated inner invariant constrains `read X10` but **not** `X14`/`X15`.
An arbitrary state satisfying the 24 hypotheses can therefore have any
`read X14 s0` / `read X15 s0`, so the loaded product is arbitrary while
`f (N-i'-1)` is fixed — the last equality is not derivable. This is why no
tactic order or accumulator lemma can close goal 0 from this premise.

The s2n-bignum reference proof carries exactly the missing facts in its inner
invariant:

```
367:           read X10 s = word (MIN (k + 1) m - i) /\
368:           read X15 s =
369:           word_add y (word(8 * ((k + 1) - MIN (k + 1) m) + (2 EXP 64 - 8))) /\
370:           read X14 s = word_add x (word(8 * i)) /\
```

(`.bench/s2n-bignum/arm/proofs/bignum_madd.ml:367-370`). Its body proof
(`:442-503`) relies on those facts to prove
`read (memory :> bytes64 …) s0 = word(bigdigit …)`, which is what lets
`ARM_ACCSTEPS_TAC` reduce the load to a state-free value and lets the final
`EQUAL_FROM_CONGRUENT_REAL`/`ACC_BOUND_3WORD` step identify the product.

The generated invariant is produced by
`src/tools/arith_derive/positional.rs::inner_recursion_lowered` (the `threaded`
/ `summary` / `domain` / bounds / counter / flag components). This brief marks
`src/tools/arith_derive/*` as read-only, so the fix cannot be made here.
`tests/xcii210_body.rs::the_generated_inner_invariant_omits_the_pointer_components`
pins the gap; when it starts failing, the blocker has moved.

## 6. What was delivered

`emit.rs` was reverted to HEAD after capture 2 (the split was not a viable
tactic and the process failed). The restored emitter reproduces the sealed
XCII.209 artifact:

```
$ sha256sum .bench/xcii210/probe1/restored.tactic
5da4ab8864626ad2a1f707e5596f6b2e50c72a4903b45cabc1afe38922297ce0  .bench/xcii210/probe1/restored.tactic
$ wc -c .bench/xcii210/probe1/restored.tactic
415391 .bench/xcii210/probe1/restored.tactic
```

New test `tests/xcii210_body.rs` (3 tests):

1. `the_body_step_stays_guarded_with_the_xcii209_tail` — the body branch is
   `TRY`-guarded, still uses `ARM_ACCSIM_TAC BIGNUM_MADD_EXEC [...]`, keeps the
   XCII.209 `ACCUMULATE`/`WORD_SUB` tail, and does **not** contain the failed
   capture-2 split.
2. `the_generated_inner_invariant_omits_the_pointer_components` — lowers the
   real inner invariant and asserts it carries `read X10 s = word` and
   `nsum {j | j <` but **not** `read X14 s` or `read X15 s` (the blocker).
3. `capture_one_left_the_body_conjunction_and_the_snapshot_unchanged` — records
   capture 1's count (3) and the four body-residual conjuncts.

No prelude file, `.bench/hol-light-stamp3`, `arith_derive/*`,
`capture_outcome.rs`, `coverage.csv`, `TODO.md`, HOL source, or
`.bench/s2n-bignum-bench` was changed. Prior suites were not edited.

## 7. Validation (actual output)

`tools/cap.sh 12G -- cargo test --offline` — `rc=0`; every suite `ok`:

```
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.55s
cap.sh: group=1882497 rc=0 sampled_group_peak_rss_kb=6250984 max_process_vmhwm_kb=768348
```

The new suite specifically:

```
running 3 tests
test capture_one_left_the_body_conjunction_and_the_snapshot_unchanged ... ok
test the_generated_inner_invariant_omits_the_pointer_components ... ok
test the_body_step_stays_guarded_with_the_xcii209_tail ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=1882408 rc=0 sampled_group_peak_rss_kb=27028 max_process_vmhwm_kb=27228
```

`tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings` —
`rc=0`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.19s
cap.sh: group=1893496 rc=0 sampled_group_peak_rss_kb=1639996 max_process_vmhwm_kb=696092
```

## 8. Tree state

```
$ git --no-optional-locks status --porcelain
?? tests/xcii210_body.rs
$ git --no-pager diff --numstat
```

`src/tools/emit.rs` is byte-identical to HEAD (`git checkout --`), so the
sealed artifact is untouched. `.bench/xcii210/` holds the captures and the
probe and is git-ignored.

## 9. Stop condition

Both captures are spent and reported. Goal 0 did not close; it is not
closeable from its own hypotheses. The next experiment must extend the inner
invariant with the decoded `x14`/`x15` pointer components in
`arith_derive/positional.rs`, which is outside this brief's writable set.
