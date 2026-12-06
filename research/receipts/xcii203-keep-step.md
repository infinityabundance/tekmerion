# XCII.203 — inner `madd` exit keep-step wrapper and register stability

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `a041c5c`
- Predecessors: `research/receipts/xcii199-inner-witness.md`,
  `research/receipts/xcii200-stability.md`
- Deliverable: emit an inline keep-step wrapper (no prelude change) so the exit
  simulation keeps its step equations, derive the two register-stability facts
  from the decoded plan, and test whether the XCII.199 attempt-2 carrier
  instantiation then closes P1/P3.
- Result: **the wrapper compiled, the step equations survived, and both
  stability facts proved.  P1/P3 still do not close.**  The remaining gaps are
  the source-region `nsum s5 = nsum s1` equality and the store decomposition
  (the sibling goal), not register stability.  `src/tools/emit.rs` keeps the
  keep-step wrapper, the derived stability cuts, and the derived carrier
  witnesses; the new test is `tests/xcii203_keep_step.rs`.

## The fix, as emitted

The answer is one OCaml expression evaluated by `e (...)`; a `let` is legal
inside it, so the helper is emitted **inline** and the answer stays
self-contained:

```
let ARM_STEP_KEEP_TAC = fun th sname regs ->
  ARM_STEP_TAC th [] sname None
    (fun st ->
       ASSUME_TAC st THEN
       MAP_EVERY (fun r ->
           let th' = AP_TERM (list_mk_icomb "read" [r]) (SYM st) in
           let th'' = CONV_RULE (RAND_CONV (REPEATC COMPONENT_READ_OVER_WRITE_CONV)) th' in
           ASSUME_TAC th'') regs THEN
       STRIP_TAC) in
let ARM_VSTEPS_KEEP_TAC = fun th regs snums ->
  MAP_EVERY (fun n -> ARM_STEP_KEEP_TAC th ("s" ^ string_of_int n) regs) snums in
```

`ARM_STEP_TAC`'s argument order was read from
`.bench/s2n-bignum/arm/proofs/arm.ml:498` (and the sealed
`x25_prelude_arm.ml:41039`):
`ARM_STEP_TAC (mc_length_th,decode_ths) subths sname store_inst_term_to
strip_component_tac`.  `ARM_VERBOSE_STEP_TAC` is
`ARM_STEP_TAC (exth1,exth2) [] sname None (K STRIP_TAC)`; the keep-step wrapper
passes the same pair and replaces the continuation.  **The brief's snippet used
`let … and …`; that is wrong here** — OCaml `and` bindings are simultaneous, so
`ARM_VSTEPS_KEEP_TAC` cannot see `ARM_STEP_KEEP_TAC` (attempt 1 below proves
this).  The emitted form is nested `let … in`.

`ARM_STEP_TAC` is in the sealed prelude (`x25_prelude_arm.ml:41039`), under the
harness's `open X25_prelude_arm`, so the wrapper needs no extra prelude file.
The helper was inserted by a byte-exact splice, not by a formatter;
`git diff --stat` stays focused.

### Derivation of the register/state names

`inner_padown_close` computes:

- `carry_regs`: the `RegisterRole::Word` entries of `roles` in `BTreeMap`
  order, i.e. the decoded order `x6 < x7 < x8` (`X6`, `X7`, `X8`); the first is
  the stored low word.
- exit simulation step `k` (1-based) is the instruction at 0-based index
  `body.inner.1 - 2 + k`: the stepper is split after step 1 (the untaken
  `b.ne`), so step 2 is the store (`body.epilogue.0`).
- `mov_steps`: the simulation steps of the `mov`s in the exit range.  The
  `j`-th `mov` reads `carry_regs[j]` at `s{mov_steps[j] - 1}`; that is the
  state the postcondition exposes for that register.

For the real `bignum_madd` the `mov`s are steps 3 and 4, so the facts are
`read X7 s2 = read X7 s1` and `read X8 s3 = read X8 s1`.  With a renamed role
map (`X4`,`X5`,`X6`) the test shows the emitted facts follow the roles.  The
carrier witnesses are likewise derived: `A = B*(B*read high s{m2-1} +
read mid s{m1-1}) + read low s1`, `C = B * (mid entry ghost) + (low entry
ghost)` (`h0`/`l0` from `roles.entry_ghost`), and `Zi =` the pre-store
destination limb at `s1`.

## Resource guards

`free -g` and `cat /proc/pressure/memory` immediately before capture 1:

```
               total        used        free      shared  buff/cache   available
Mem:             125          19          90           0          16         106
Swap:            125          29          95
some avg10=1.77 avg60=3.93 avg300=1.56 total=1080899542
full avg10=1.75 avg60=3.85 avg300=1.51 total=1071217205
```

Immediately before capture 2:

```
               total        used        free      shared  buff/cache   available
Mem:             125          19          90           0          17         106
Swap:            125          29          95
some avg10=0.26 avg60=1.99 avg300=1.36 total=1081020997
full avg10=0.26 avg60=1.96 avg300=1.32 total=1071334683
```

Available memory (106 G) is far above 3× the 3 G cap; disk had 153 G free.
Both captures ran through `tools/cap.sh` at 3 G, one at a time, no other build
running.  These are the only two capture runs.

The command (identical for both attempts; only the emitter text differed):

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii203/final
```

## Capture 1 — inline wrapper with `let … and …` (compile failure)

The first emitter text used the brief's `let … and …` form.  Verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii203/final/emitted.tactic bytes=401655 sha256=3c7faadfce6a627f2d5cf4ae0e02935177780a9ce779fa1bdee1694890929ddf
...
COMPILE FAILED
    * HOL-Light syntax in effect *

    * HOL-Light syntax in effect *

File "capture.ml", line 8162, characters 22-39:
8162 |   MAP_EVERY (fun n -> ARM_STEP_KEEP_TAC th ("s" ^ string_of_int n) regs) snums in
                             ^^^^^^^^^^^^^^^^^
Error: Unbound value ARM_STEP_KEEP_TAC
Hint: If this is a recursive definition,
you should add the rec keyword on line 8152
cap.sh: group=1436925 rc=2 sampled_group_peak_rss_kb=73764 max_process_vmhwm_kb=74212
cap.sh: group=1436797 rc=1 sampled_group_peak_rss_kb=24092 max_process_vmhwm_kb=115148
```

This is the `and`-binding defect, not a type error: the helper was rewritten to
nested `let … in` and capture 2 was run.  Attempt-1 artifacts are preserved at
`.bench/xcii203/attempt1/`.

## Capture 2 — nested `let … in` (kernel residual)

Verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii203/final/emitted.tactic bytes=401658 sha256=408d3f34bd3facf839beaf8f16c5a60d674eb76ee6c2b6efddbf268ae66a40a2
...
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"270546cc0228f1830e65e64460d0ae0e21c9a609cddd58eade1f00dfb986326d","subgoals":6,"snapshot_sha256":"8fbe7e86cc3e27faa34d8527ef25061b4eec7fbd77509d0fe09399b86cb295eb","snapshot_bytes":38413,"verified_close":false}
EMITTED_SUBGOALS=6
cap.sh: group=1437451 rc=20 sampled_group_peak_rss_kb=143764 max_process_vmhwm_kb=138984
```

No `===TACTIC EXCEPTION===` and no `===CLOSED===` in
`.bench/xcii203/final/emitted.console`.

### Did the step equations survive?

Yes.  The residual goal 0 has 151 hypotheses; the per-step state equations for
`b.ne`, the store, and the three `mov`s are present (verbatim):

```
HYP goal=0 index=54 term=write events (CONS (EventJump (word (pc + 112), (if ~read ZF s0 then word (pc + 80) else word (pc + 116)))) (read events s0)) (write PC (if ~read ZF s0 then word (pc + 80) else word (pc + 116)) s0) = s1
HYP goal=0 index=73 term=write events (CONS (EventStore (word_add (read X1 s1) (word (8 * val (read X9 s1))),8)) (read events s1)) (write (memory :> bytes64 (word_add (word z) (word (8 * i)))) (read X6 s1) (write PC (word (pc + 120)) s1)) = s2
HYP goal=0 index=96 term=write X6 (word_or (word 0) (read X7 s2)) (write PC (word (pc + 124)) s2) = s3
HYP goal=0 index=118 term=write X7 (word_or (word 0) (read X8 s3)) (write PC (word (pc + 128)) s3) = s4
HYP goal=0 index=144 term=write X9 (word_add (read X9 s4) (word 1)) (write PC (word (pc + 132)) s4) = s5
```

### Did the two stability facts prove?

Yes.  Both cuts are in the residual context and there is **no residual subgoal
for either**:

```
HYP goal=0 index=74 term=read X7 s2 = read X7 s1
HYP goal=0 index=81 term=read X8 s3 = read X8 s1
HYP goal=0 index=149 term=read X7 s2 = read X7 s1
HYP goal=0 index=150 term=read X8 s3 = read X8 s1
```

The per-step facts the wrapper derived are also present (e.g. `read X7 s1 =
read X7 s0`, `read X8 s2 = read X8 s0`, `read X8 s3 = read X8 s2`), which is
what let `ASM_REWRITE_TAC[]` close each cut and normalise the postcondition.

## Residual goals (verbatim, `.bench/xcii203/goals.list`)

```
GOALS 6
```

```
GOAL index=0 hypotheses=151 conclusion=(2 EXP 64 EXP i * (2 EXP 64 * h0 + l0) + 2 EXP 64 EXP i * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP 64 EXP x9 * nsum {k1 | k1 < MIN (SUC x9) m - (SUC x9 - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC x9 - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - (SUC x9 - n + k1)))))) s5)))
GOAL index=1 hypotheses=151 conclusion=2 EXP 64 * (2 EXP 64 * val (read X8 s0) + val (read X7 s0)) + val (read X6 s1) = ((2 EXP 64 * h0 + l0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC i - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - (SUC i - n + k1)))))) s5))
GOAL index=2 hypotheses=151 conclusion=exists s. val (read X6 s1) < 2 EXP 64 /\ read X6 s1 = word (val (read X6 s1)) /\ (forall j. j < p /\ ~(j = i) ==> read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s5 = read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s) /\ bignum_from_memory (word z,p) s = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) + Rghost
GOAL index=3 hypotheses=46 conclusion=val (read X6 s8) + 18446744073709551616 * val (read X7 s8) + 340282366920938463463374607431768211456 * val (read X8 s8) = 18446744073709551616 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s8) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s8)) /\ i' <= MIN (i + 1) m - ((i + 1) - n) /\ word_sub (word (i' + 1)) (word 1) = word i' /\ ((i' + 1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0)
GOAL index=4 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p) /\ val (read X8 s) = c0 /\ val (read X7 s) = h0 /\ val (read X6 s) = l0) (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 80) /\ (read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k | k < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k)))))) s))) /\ c < 2 EXP (64 * p)) /\ val (read X6 s) + 2 EXP 64 * val (read X7 s) + 2 EXP (2 * 64) * val (read X8 s) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (MIN (i + 1) m - ((i + 1) - n))} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s)) /\ MIN (i + 1) m - ((i + 1) - n) <= MIN (i + 1) m - ((i + 1) - n) /\ (h0 < 2 EXP 64 /\ l0 < 2 EXP 64) /\ read X10 s = word (MIN (i + 1) m - ((i + 1) - n))) (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,, MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,, MAYCHANGE [memory :> bignum (word z,p)])
GOAL index=5 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p) /\ val (read X8 s) = c0 /\ val (read X7 s) = h0 /\ val (read X6 s) = l0) (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 132) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word (i + 1) /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X7 s) + val (read X6 s)) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p)) (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,, MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,, MAYCHANGE [memory :> bignum (word z,p)])
```

Goals 4 and 5 are the two outer `ensures` (prologue/back-edge and exit); they
were abbreviated above only because their full text is the two long `ensures`
terms in `.bench/xcii203/goals.list` (lines 505 and 525), unchanged from
XCII.185.  Goal 3 is the inner `P*` body obligation (46 hypotheses), also
unchanged.

## Why P1/P3 still do not close

**P1** (`GOAL index=1`) has, after the register facts, left side
`X6@s1 + B*X7@s0 + B^2*X8@s0`.  The step-1 facts give `X7@s1 = X7@s0` and
`X8@s1 = X8@s0`, so it equals the left of `HYP 43` (the `s1` conservation),
`X6@s1 + B*X7@s1 + B^2*X8@s1`.  Its right side is at `s5`:
`(B*h0 + l0 + z_i@s1) + nsum … s5`.  P1 therefore reduces to

```
nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (val … s5) 
  = nsum {k1 | …} (val … s1)
```

i.e. the **source-region sum equality**, which is not a hypothesis.  The
source-region *byte* equality established in XCII.200 does not rewrite the
per-limb `nsum` terms under `ASM_REWRITE_TAC[]`.

**P3** (`GOAL index=0`) still carries the `s5` sum and needs the store
decomposition `Z@s1 = B^i*z_i + Rghost`.  That decomposition is the **sibling**
goal `GOAL index=2`, not a hypothesis of goal 0.

So register stability was necessary but not sufficient: the two remaining
pieces are (a) `nsum … s5 = nsum … s1` over the preserved source arrays, and
(b) the store decomposition.  Neither was added here.

## Subgoal-count accounting

- XCII.185 baseline: `5` (goal 0 is the single `exists A C Zi` package).
- XCII.199 attempt 2: `6`.
- XCII.200: `8` (two extra unproved register cuts).
- XCII.203 capture 2: `6`.

The `5 -> 6` rise is **not** from the stability cuts (those proved; no residual
subgoal exists for them).  It is the XCII.199 attempt-2 carrier split: the single
`exists A C Zi` goal becomes its three `NESTED_CONSERVATION` premises, `A`/P2
closes, and P1/P3 are left explicit.  The brief asked to re-run that
instantiation, and it is recorded rather than hidden; the emitter keeps the
derived witnesses, so the residual is the more informative P1/P3 split.

## Tree state

`git status --short` (deliverables):

```
 M src/tools/emit.rs
 M tests/xcii199_inner_witness.rs
 M tests/xcii200_stability.rs
?? tests/xcii203_keep_step.rs
?? research/receipts/xcii203-keep-step.md
```

`src/tools/emit.rs` changes are confined to `render_derived_exit_tactic` (a
7-argument wrapper preserving the old default, plus the 8-argument
`_with_carrier` variant) and `inner_padown_close` (the inline keep-step helper,
the keep-step exit simulation, the derived stability cuts, and the derived
carrier witnesses).  `git diff --stat` for it is 164 insertions / 20 deletions.

`tests/xcii199_inner_witness.rs` and `tests/xcii200_stability.rs` pinned the
older **negative** results; they are not on the do-not-touch list and would
otherwise fail the suite.  They were updated to record that XCII.203 supersedes
those negatives (the 7-argument renderer still emits the uninstantiated
match, which `xcii199`'s first test pins).  The positive pin is the new
`tests/xcii203_keep_step.rs` (5 tests).

## Validation (actual output)

`tools/cap.sh 12G -- cargo test --offline`:

```
test_rc=0
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.39s
cap.sh: group=1442998 rc=0 sampled_group_peak_rss_kb=7483580 max_process_vmhwm_kb=2013864
```

The new suite:

```
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s   (xcii203_keep_step)
```

`tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.54s
clippy_rc=0
cap.sh: group=1442269 rc=0 sampled_group_peak_rss_kb=554672 max_process_vmhwm_kb=158548
```
