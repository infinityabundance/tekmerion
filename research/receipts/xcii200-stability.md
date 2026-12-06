# XCII.200 — inner `madd` exit stability experiment (negative)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `7f6ae02` (as checked out)
- Predecessor: `research/receipts/xcii199-inner-witness.md`
- Deliverable: test whether the inner-exit `NESTED_CONSERVATION` residual
  (goal 0 of XCII.199 attempt 2) closes once the exit's register/array
  stability facts are added, with the carrier instantiation from XCII.199.
- Result: **the experiment is negative.  Two of the four stability facts
  proved; the two register-stability facts did not, and P1/P3 stayed open.**
  `src/tools/emit.rs` was restored to its pre-experiment state; the new test
  `tests/xcii200_stability.rs` pins the absence and the recorded reason.

## Resource guards (recorded before the capture)

`free -g` and `cat /proc/pressure/memory` immediately before the capture:

```
               total        used        free      shared  buff/cache   available
Mem:             125          18          97           0          10         106
Swap:            125          27          97
some avg10=0.46 avg60=0.51 avg300=0.17 total=1072863756
full avg10=0.41 avg60=0.45 avg300=0.15 total=1063457251
```

Available memory (106 G) is far above 3× the 3 G cap.  One capture ran through
`tools/cap.sh` at 3 G, no other build running.  The `cap.sh` line is quoted
below.

## The experiment

Following the brief, the emitter was edited (only `inner_padown_close`, then
reverted) to emit four cut facts before the carriers attempt, each as a real
subgoal so a failure is an observable residual rather than a silently reverted
`TRY`, and each `ASSUME_TAC`-ed so a fact that proves is in scope for the
carriers:

```
(* premise identity: region=inner-exit rule=Exit component=stability transition=store *) \
SUBGOAL_THEN `read (memory :> bytes (word x,8 * m)) s5 = read (memory :> bytes (word x,8 * m)) s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; \
SUBGOAL_THEN `read (memory :> bytes (word y,8 * n)) s5 = read (memory :> bytes (word y,8 * n)) s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; \
SUBGOAL_THEN `read X7 s2 = read X7 s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; \
SUBGOAL_THEN `read X8 s3 = read X8 s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; \
  <carrier block> ] ] ] ]
```

The carrier block is the XCII.178 derived-decomposition frame plus the
XCII.199 attempt-2 instantiation (with `C = 2 EXP 64 * h0 + l0`, the option the
brief lists), emitted as:

```
TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION) THEN \
     MAP_EVERY EXISTS_TAC \
       [`2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1)`; \
        `2 EXP 64 * h0 + l0`; \
        `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)`] THEN \
     REPEAT CONJ_TAC THENL \
       [ ASM_REWRITE_TAC[ADD_ASSOC]; \
         ASM_REWRITE_TAC[ADD_ASSOC]; \
         ASM_REWRITE_TAC[ADD_ASSOC] ])
```

The block is guarded to the five-step, three-carry-register exit
(`exit_len >= 5` and exactly three `Word` registers), whose decoded schedule is
`str l,[z,k,lsl#3]` (step 2), `mov l,h` (step 3), `mov h,c` (step 4),
`add k,k,#1` (step 5).  These are the states the facts name: the store and the
first move do not touch `X7` (middle word) or `X8` (top word), and the store
does not touch the source arrays.

## Capture output (verbatim)

Command:

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii200/final
```

Output:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii200/final/emitted.tactic bytes=401379 sha256=365ec2c1ca070c6c98e2ae7c64f49008cad671fe287a09bf885fa0be16d95eff
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"42c9d9132978165f4c1c41a1409c2580fc57b39fd19f9b8ce6d8e1ac652afa40","subgoals":8,"snapshot_sha256":"bce076611acd9e7103710b10de1ba206811f8746cec1046e4015b41fb1ea0a2b","snapshot_bytes":49310,"verified_close":false}
EMITTED_SUBGOALS=8
cap.sh: group=1379472 rc=20 sampled_group_peak_rss_kb=153008 max_process_vmhwm_kb=185288
```

The residual dump (`cargo run --bin capture_outcome -- list-goals`) was written
to `.bench/xcii200/goals1.list`; it reports `GOALS 8`.

## Which stability facts proved, and which did not

The main goal's hypothesis count rose from 120 to 124: all four cut facts were
`ASSUME_TAC`-ed.  No residual subgoal exists for either source-region fact, so
those **proved**:

- `read (memory :> bytes (word x,8 * m)) s5 = read (memory :> bytes (word x,8 * m)) s1`
- `read (memory :> bytes (word y,8 * n)) s5 = read (memory :> bytes (word y,8 * n)) s1`

`ASM_REWRITE_TAC[]` closes each because both sides are hypothesis-equal to the
captured source value (`HYP 46`/`HYP 109` for `x`, `HYP 45`/`HYP 108` for `y`):
`read (…word x…) s1 = a`, `read (…word x…) s5 = a` (likewise `y` and `b`).

The two **register** facts did **not** prove.  They are the residual goals
(verbatim):

```
GOAL index=3 hypotheses=123 conclusion=read X8 s3 = read X8 s1
GOAL index=4 hypotheses=122 conclusion=read X7 s2 = read X7 s1
```

The remaining goals are the P1/P3 premises and the four unchanged loop
obligations:

```
GOAL index=0 hypotheses=124 conclusion=(2 EXP 64 EXP i * (2 EXP 64 * h0 + l0) + 2 EXP 64 EXP i * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP 64 EXP x9 * nsum {k1 | k1 < MIN (SUC x9) m - (SUC x9 - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC x9 - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - (SUC x9 - n + k1)))))) s5)))
GOAL index=1 hypotheses=124 conclusion=2 EXP 64 * (2 EXP 64 * val (read X8 s1) + val (read X7 s1)) + val (read X6 s1) = ((2 EXP 64 * h0 + l0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC i - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - (SUC i - n + k1)))))) s5))
```

Goals 2, 5, 6, 7 are the XCII.199 residuals unchanged (the sibling
`exists s. …` store decomposition, the inner loop obligation, and the two outer
ensures).

### Why the register facts are unobtainable here

The residual context contains only the **written**-register facts at each exit
step — `read X6 s3 = read X7 s2` (HYP 84), `read X6 s4 = read X7 s2` (86),
`read X7 s4 = read X8 s3` (100), `read X7 s5 = read X8 s3` (103),
`read X6 s5 = read X7 s2` (116) — plus one **whole-exit** change set:

```
HYP goal=0 index=117 term=(MAYCHANGE [PC] ,, MAYCHANGE [events] ,, MAYCHANGE [memory :> bytes64 (word_add (word z) (word (8 * i)))] ,, MAYCHANGE [X6] ,, MAYCHANGE [X7] ,, MAYCHANGE [X9]) s0 s5
```

`X7` and `X6` are in that list, so it frames nothing about them; `X8` is absent,
so it gives only `read X8 s5 = read X8 s0` — not `read X8 s3 = read X8 s1`.
There is no per-step `MAYCHANGE`/state equation (`s1 -> s2`, `s2 -> s3`) among
the hypotheses, and the non-discarding stepper (`ARM_VSTEPS_TAC`) emits only
written-component facts: `STATE_UPDATE_NEW_RULE` (prelude, line 27309) constructs
`read c s' = a` **for the components in the write tree**, never for an unchanged
register, so `read X7 s2 = read X7 s1` is simply never asserted.

Searching the prelude for a `MATCH_MP_TAC`-able frame implication:

- the only `MAYCHANGE` hypotheses/lemmas are `MAYCHANGE`, `MAYCHANGE_SING`,
  `MAYCHANGE_STARTER`, `MAYCHANGE_WRITE`, `MAYCHANGE_LID`,
  `ENSURES_MAYCHANGE_PRESERVED` / `ENSURES_MAYCHANGE_EXISTING_PRESERVED`;
- the last two are `ensures`-level induction rules, not a plain
  `MAYCHANGE … s0 s1 ==> read c s0 = read c s1`;
- the frame itself is a conversion/tactic (`STATE_UPDATE_RULE` via
  `COMPONENT_READ_OVER_WRITE_ORTHOGONAL_CONV`; `READ_OVER_WRITE_TAC`, prelude
  line 27271), which only fires on a *literal* nested `write` tree, not on the
  opaque state variables `s1`/`s2`/`s3` of the residual.

So no named lemma can be cited, and none was invented.

## What that leaves for P1/P3

The cut facts were assumed into the main goal, so P1 and P3 saw them; neither
closed.

- **P1** (`GOAL index=1`) had its left side rewritten by the register cuts to
  `read X8 s1` / `read X7 s1`, but its right side is still
  `(B*h0 + l0 + z_i) + nsum … s5`.  With `HYP 43` at `s1`, P1 reduces to
  `nsum … s5 = nsum … s1`.  The source-region equality does not rewrite the
  per-element `read (memory :> bytes64 …) s5` terms inside the `nsum` under
  `ASM_REWRITE_TAC[]`, so the `s5` sum stays.
- **P3** (`GOAL index=0`) is unchanged: it still carries the `s5` sums, and
  closing it also needs the store-decomposition split
  `read (memory :> bytes (word z,8*p)) s1 = B^i*z_i + Rghost`, which is the
  *sibling* goal (`GOAL index=2`), not a hypothesis.

Neither premise closes, so the carrier witnesses are not wired in.

## Honesty accounting

- The subgoal count went `6 -> 8` (XCII.199 attempt 2 -> this capture).  This is
  **not progress**: the two extra goals are exactly the two unproven
  register-stability cuts (`GOAL index=3`, `GOAL index=4`).  The cause is
  recorded here; the emitter is reverted, so the shipped artifact keeps the
  XCII.199 count.
- No `EXISTS_TAC` is claimed as a close.  The capture is `"outcome":"Residual"`
  with `"verified_close":false`; the carrier instantiation was used only to
  observe the premise behaviour under the cuts.
- The brief's stop condition ("a stability fact is shown unobtainable") is met
  by `GOAL index=3` / `GOAL index=4`; the second capture was not spent because
  the only remaining lever (a per-step `MAYCHANGE`/frame) does not exist in the
  prelude or the residual.

## Tree state

`src/tools/emit.rs` was edited only for the capture and restored with
`git checkout -- src/tools/emit.rs`; `git diff` is clean for it.  The
experimental diff is preserved (git-ignored) at
`.bench/xcii200/experimental-emit.diff`, and the capture artifacts under
`.bench/xcii200/final/`.  `git status --short` shows only the new deliverables:

```
?? research/receipts/xcii199-inner-witness.md
?? tests/xcii199_inner_witness.rs
?? tests/xcii200_stability.rs
```

`tests/xcii200_stability.rs` (3 tests) pins the negative result: the stability
block and its facts are absent from the rendered `inner_padown_close`, the
carrier step still ends in the uninstantiated
`MATCH_MP_TAC … NESTED_CONSERVATION`, and no carrier `EXISTS_TAC` witness is
emitted.

## Validation (actual output)

`tools/cap.sh 12G -- cargo test --offline` exits 0; the new and prior suites
pass:

```
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s   (xcii200_stability)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s   (xcii199_inner_witness)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s   (xcii185_inner_premises)
cap.sh: group=1386411 rc=0 sampled_group_peak_rss_kb=8606968 max_process_vmhwm_kb=787380
```

`tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings` exits 0:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.41s
clippy_rc=0
cap.sh: group=1398464 rc=0 sampled_group_peak_rss_kb=1647736 max_process_vmhwm_kb=693032
```
