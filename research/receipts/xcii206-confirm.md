# XCII.206 — the pointwise decomposition closes in the harness

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `8136fa9` (`XCII.205: three of the four pointwise-frame conjuncts
  close; the fourth has a checked fix`)
- Predecessors: `research/receipts/xcii205-pointwise-run.md`,
  `research/receipts/xcii204-pointwise.md`
- Deliverable: run the XCII.205 conjunct-4 close in the harness, report the
  observed subgoal count, and state which goals remain.
- Result, in one line: **one capture, `EMITTED_SUBGOALS=5` / `GOALS 5`.  Goal 2 —
  the pointwise decomposition — is gone.  The XCII.205 prediction held; this is
  now an observation, not a prediction.**  The optional second capture (the
  carrier re-try) was deliberately not spent; goal 2 is closed and the carrier
  path already fired in this capture, so a second run would execute identical
  code.  The exact residual (five goals) is recorded below.

## Resource guards

`free -g` and `cat /proc/pressure/memory` immediately before the capture:

```
               total        used        free      shared  buff/cache   available
Mem:             125          21          87           0          17         103
Swap:            125          28          96
some avg10=0.00 avg60=0.00 avg300=0.00 total=1083780792
full avg10=0.00 avg60=0.00 avg300=0.00 total=1073793387
```

Disk immediately before the capture (`df -h /mnt/1tb_kingston | tail -1`):

```
/dev/nvme1n1p1  1.3T  1.1T  153G  88% /mnt/1tb_kingston
```

Available memory (103 G) is far above 3× the 3 G cap; disk had 153 G free.  The
capture ran through `tools/cap.sh` at 3 G, one at a time, no other proof build
running.  This is the only capture run in this experiment.

## The capture (verbatim)

Command:

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii206/final
```

The four lines the brief asked for, verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii206/final/emitted.tactic bytes=404115 sha256=6eebb64f5fdeacaffe28505f24333caf1eb494b8c69bbd6a7bea36dca9b0557a
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"eefbb5c98f1b4375300b4e71726fb610d50393de7020d5b7227365474eafadff","subgoals":5,"snapshot_sha256":"c1e8cf40a85ec4782ee2a4156eca3de66638e73447cacdd7246e041c392acb2c","snapshot_bytes":28916,"verified_close":false}
EMITTED_SUBGOALS=5
cap.sh: group=1599364 rc=20 sampled_group_peak_rss_kb=62900 max_process_vmhwm_kb=62060
```

Route reasons, verbatim (the `madd` close was emitted as the full candidate; the
pointwise block is inside it):

```
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=22296 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=22296 outer_composed=true summed=["X10"]
```

`rc=20` is the residual exit code (not a compiler error); `verified_close:false`
with `subgoals:5` is a residual of five, as the command's contract reports.

The emitted tactic is the file the kernel consumed; its sha256 is independently
recomputed here:

```
6eebb64f5fdeacaffe28505f24333caf1eb494b8c69bbd6a7bea36dca9b0557a  .bench/xcii206/final/emitted.tactic
404115 .bench/xcii206/final/emitted.tactic
```

The tactic carries the XCII.205 conjunct-4 close and the `madd` carrier
(`grep` counts on `emitted.tactic`): the guarded instantiation
`match type_vars_in_term t with [] -> t | tv::_ -> inst [(tv,ty)] t`, one
`GSYM NSUM_DELETE`, and three `NESTED_CONSERVATION` applications.

There is **no** `===TACTIC EXCEPTION===` and no `===EXTRACTION FAILURE===` in
`.bench/xcii206/final/emitted.console`; the only markers are `===RESIDUAL===`
(line 22065) and `===END===` (line 22957).  The pointwise block ran under its
`TRY` and succeeded — the subgoal count fell.

## Goal 2 is gone

`target/debug/capture_outcome list-goals --transcript
.bench/xcii206/final/emitted.console` reports:

```
GOALS 5
```

The XCII.204/205 residual had six goals, with goal 2 the whole pointwise
decomposition `bignum_from_memory (word z,p) s1 = 2 EXP (64 * i) * val (…) s1 +
Rghost`.  That goal does not appear among the five.  The five surviving
conclusions are the former goals 0, 1, 3, 4 and 5, reindexed 0–4:

| new index | former index (XCII.205) | what it is |
|---|---|---|
| 0 | 0 | outer arithmetic identity (`… + Rghost = c + nsum {x9 < i} …`) |
| 1 | 1 | inner arithmetic identity (`NESTED_CONSERVATION` exit with `nsum {k1 < MIN (SUC i) m} …`) |
| 2 | 3 | `i'` inner-loop residual (`… - i'`), 46 hypotheses |
| 3 | 4 | taken-branch `ensures`, post-state `PC = word (pc + 80)` |
| 4 | 5 | loop-continue `ensures`, post-state `PC = word (pc + 132)` |

The pointwise residual was the only goal that observed change; the other five
are the XCII.203/204 loop-invariant and refinement obligations, untouched.

### Exact residual (verbatim `list-goals`, five conclusions)

```
GOAL index=0 hypotheses=151 conclusion=(2 EXP 64 EXP i * (2 EXP 64 * h0 + l0) + 2 EXP 64 EXP i * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP 64 EXP x9 * nsum {k1 | k1 < MIN (SUC x9) m - (SUC x9 - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC x9 - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - (SUC x9 - n + k1)))))) s5)))
GOAL index=1 hypotheses=151 conclusion=2 EXP 64 * (2 EXP 64 * val (read X8 s0) + val (read X7 s0)) + val (read X6 s1) = ((2 EXP 64 * h0 + l0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC i - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - (SUC i - n + k1)))))) s5))
GOAL index=2 hypotheses=46 conclusion=val (read X6 s8) + 18446744073709551616 * val (read X7 s8) + 340282366920938463463374607431768211456 * val (read X8 s8) = 18446744073709551616 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s8) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s8)) /\ i' <= MIN (i + 1) m - ((i + 1) - n) /\ word_sub (word (i' + 1)) (word 1) = word i' /\ ((i' + 1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0)
GOAL index=3 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p) /\ val (read X8 s) = c0 /\ val (read X7 s) = h0 /\ val (read X6 s) = l0) (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 80) /\ (read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k | k < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k)))))) s))) /\ c < 2 EXP (64 * p)) /\ val (read X6 s) + 2 EXP 64 * val (read X7 s) + 2 EXP (2 * 64) * val (read X8 s) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (MIN (i + 1) m - ((i + 1) - n))} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s)) /\ MIN (i + 1) m - ((i + 1) - n) <= MIN (i + 1) m - ((i + 1) - n) /\ (h0 < 2 EXP 64 /\ l0 < 2 EXP 64) /\ read X10 s = word (MIN (i + 1) m - ((i + 1) - n))) (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,, MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,, MAYCHANGE [memory :> bignum (word z,p)])
GOAL index=4 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p) /\ val (read X8 s) = c0 /\ val (read X7 s) = h0 /\ val (read X6 s) = l0) (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 132) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word (i + 1) /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X7 s) + val (read X6 s)) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p)) (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,, MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,, MAYCHANGE [memory :> bignum (word z,p)])
```

The former goal 2 signature — `bignum_from_memory (word z,p) s1` — does not
occur in any of the five (the two `ensures` goals mention
`bignum_from_memory (word z,p) s`, the contract state, not `s1`).

## Why the optional second capture was not spent

The brief's step 4 permits a second capture to "re-try the carriers with goal 2
now available."  That was deliberately not run, for two observed reasons:

1. **The carrier path already fired in this capture.**  The emitted tactic is
   `render_derived_exit_tactic_with_carrier(&facts, …, emit_pointwise=true)`;
   `grep` counts on `emitted.tactic` show the guarded instantiation, one
   `GSYM NSUM_DELETE`, and three `NESTED_CONSERVATION` applications.  The
   pointwise block that closed goal 2 lives *inside* that carrier tactic.  There
   is no separate, unexercised carrier step to re-try — the same code already
   produced `GOALS 5`.
2. **No carrier change was specified, and the remaining goals are orthogonal.**
   The five residual goals are loop-invariant/refinement obligations (`goal 0/1`
   arithmetic, `goal 2` the `i'` residual, `goal 3/4` the two `ensures`
   branches).  None of them is a side-condition of goal 2; closing goal 2 does
   not change the context in which the carrier substitution matches.  A second
   run over unchanged emitter code would re-consume 3 G and reproduce the same
   `GOALS 5` (this mirrors XCII.205, where the byte-identical residual came from
   an unchanged observable).

The brief says "at most two captures" and "stop … when the outcome is
confirmed."  The outcome is confirmed: the exact residual is recorded above.
Spending the second capture on identical code is a retry without a change, which
the resource rules discourage.

## Tree state

`src/tools/emit.rs` was not modified: the XCII.205 fix (`let fix t = match
type_vars_in_term t with [] -> t | tv::_ -> inst [(tv, ty)] t` and the
`GSYM NSUM_DELETE` + `BETA_TAC` decomposition) is already in the base commit
`8136fa9`, and this capture confirms it in the harness, so no encoding change was
needed.

`git --no-optional-locks status --porcelain` (before adding this receipt):

```
?? tests/xcii206_confirm.rs
```

`git --no-optional-locks diff --stat`: empty.

No prelude file, no `.bench/hol-light-stamp3`, no `arith_derive/*`, no
`capture_outcome.rs`, no `coverage.csv`, no `TODO.md`, no HOL sources, and no
`.bench/s2n-bignum-bench` was changed.  `.bench/` remains git-ignored
(capture artefacts under `.bench/xcii206/`).

## Validation (actual output)

The new suite pins the observation
(`tests/xcii206_confirm.rs`): that the emitted tactic still carries the close
that removed goal 2, and that the recorded residual is five goals with the
pointwise decomposition absent.

`tools/cap.sh 12G -- cargo test --offline --test xcii206_confirm`:

```
running 2 tests
test the_observed_residual_is_five_goals_without_the_pointwise_decomposition ... ok
test the_emitted_tactic_carries_the_close_that_removed_goal_two ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`tools/cap.sh 12G -- cargo test --offline` (tail):

```
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s   (xcii206_confirm)
...
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s   (xcii99_windows_region)
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s   (doc-tests)
cap.sh: group=1622791 rc=0 sampled_group_peak_rss_kb=536168 max_process_vmhwm_kb=516012
```

`tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
cap.sh: group=1622290 rc=0 sampled_group_peak_rss_kb=71840 max_process_vmhwm_kb=46620
```

## Next step

The pointwise destination-frame block is closed in the harness.  The residual is
`GOALS 5` — the former goals 0, 1, 3, 4, 5.  The next work is no longer about
goal 2; it is the standard loop-invariant/refinement obligations (the two
arithmetic identities, the `i'` inner residual, and the two branch `ensures`
goals).
