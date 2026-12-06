# XCII.221 — the `madd` body's state equations survive, and memory preservation from `s8` to `s1` (T11.42.5)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Deliverable: make the inner body's per-step state equations survive; prove the
  three memory-preservation facts the accumulator needs; assemble the accumulator
  in the solver's `(1, 1, −1)` order if reachable; re-run the 6 G capture.
- **Result, in one line: the body now uses a keep-step accumulate stepper
  (`ARM_VACCSTEP_KEEP_TAC`), both memory-preservation facts prove, and the
  accumulator's `s8` memory reads are reindexed to `s1` in the residual.  Goal 0
  is still open: the residual equality is now stated entirely at `s1` with the
  preservation facts as hypotheses, so the remaining blocker is the `c1 + c3 − c5`
  algebra (partial-sum split, product/appended-term identity, carry integrality),
  not memory.  The count is still 3; the content advanced (snapshot `0258bdb0` →
  `871671b1`, 221 → 267 hypotheses).**

## 1. Why the step equation did not survive

`ARM_VACCSTEPS_TAC` is `MAP_EVERY (ARM_VACCSTEP_TAC th (mem n anums) …)`, and

```
let ARM_VACCSTEP_TAC th aflag s =
  ARM_VERBOSE_STEP_TAC th s THEN
  (if aflag then TRY(ACCUMULATE_ARITH_TAC s THEN CLARIFY_TAC) else ALL_TAC)
```

with `ARM_VERBOSE_STEP_TAC th s = ARM_STEP_TAC th [] s None (K STRIP_TAC)`.
`ARM_STEP_TAC`'s `DISCH_THEN` hands the step equation (`write … = s'`) to
`strip_component_tac`; the verbose stepper's continuation is `K STRIP_TAC`, so the
equation is **discarded**.  The exit did not have this problem because XCII.203's
`ARM_STEP_KEEP_TAC` receives that equation and assumes it.  The body had no
analogue, so no assumption related `read (memory :> bytes64 …) s8` to `s1`, and
`ASM_SIMP_TAC`/`GSYM BIGDIGIT_BIGNUM_FROM_MEMORY` could not reindex it.

## 2. The fix (`src/tools/emit.rs`, `inner_padown_close` only)

The inline `keep_helper` gains the accumulate analogue of `ARM_STEP_KEEP_TAC`:

```
let ARM_VACCSTEP_KEEP_TAC = fun th aflag s regs ->
  ARM_STEP_KEEP_TAC th s regs THEN
  (if aflag then TRY(ACCUMULATE_ARITH_TAC s THEN CLARIFY_TAC) else ALL_TAC) in
```

The body step is rendered as one `ARM_VACCSTEP_KEEP_TAC` per decoded step,
nominating `memory`, with the decoded accumulate set (`[3;5;6;7]`, i.e. `mul`,
`adds`, `adcs`, `adc`) as the per-step `aflag`:

```
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s1" [`memory`] THEN
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s2" [`memory`] THEN
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true  "s3" [`memory`] THEN
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s4" [`memory`] THEN
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true  "s5" [`memory`] THEN
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true  "s6" [`memory`] THEN
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true  "s7" [`memory`] THEN
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s8" [`memory`] THEN
```

Each call assumes the step equation and, for `memory`, the orthogonal-read
stability `read memory s_k = read memory s_{k-1}`.  The body writes no memory, so
the chain proves the whole-memory transport; `READ_COMPONENT_COMPOSE` +
`COMPONENT_COMPOSE_ASSOC` + the `bytes64` definition lift it to every pointwise
`read (memory :> bytes64 addr)`.

The two preservation facts are proved immediately after the stepper and before
`ENSURES_FINAL_STATE_TAC`, so the post-step `ASM_SIMP_TAC` transports the
accumulator:

```
TRY(SUBGOAL_THEN `read memory s8 = read memory s1` ASSUME_TAC THENL
       [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN
     SUBGOAL_THEN `!addr:int64. read (memory :> bytes64 addr) s8 = read (memory :> bytes64 addr) s1` ASSUME_TAC THENL
       [ GEN_TAC THEN REWRITE_TAC[bytes64; READ_COMPONENT_COMPOSE; COMPONENT_COMPOSE_ASSOC] THEN ASM_REWRITE_TAC[]; ALL_TAC ]) THEN
```

The `TRY` is a safety net: an actual memory-writing body would keep its previous
residual instead of reverting the whole step.  On `madd` both facts prove, and the
residual carries them as hypotheses (see §6), so the guard did not fall back.

## 3. Which memory facts proved

Off-capture probe `.bench/xcii221/probe/gen9.out` (the real body premise, the
emitted prefix, `tools/cap.sh 6G`; no capture spent):

- `read memory s8 = read memory s1` — **proved** (hypotheses 295 and 311).
- `!addr:int64. read (memory :> bytes64 addr) s8 = read (memory :> bytes64 addr) s1`
  — **proved** (hypothesis 312), via `bytes64; READ_COMPONENT_COMPOSE;
  COMPONENT_COMPOSE_ASSOC`.

Because the second is universally quantified over `addr`, it covers all three
requested instances at once:

- source array `x`: `read (memory :> bytes64 (word_add (word x) (word (8*k)))) s8
  = read … s1`;
- source array `y`: the same for `word y`;
- destination limb `z`: `read (memory :> bytes64 (word_add (word z) (word (8*i)))) s8
  = read … s1`.

None of the three failed.  After `ASM_SIMP_TAC` the accumulator residual is the
plain equality at `s1` (probe, verbatim, elided for width):

```
`val sum_s5 +
 18446744073709551616 * val sum_s6 +
 340282366920938463463374607431768211456 * val sum_s7 =
 18446744073709551616 * h0 +
 l0 +
 val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. … (word (8 * ((i + 1) - n + j))) … s1) * … (word (8 * (i - ((i + 1) - n + j)))) … s1))`
```

i.e. the XCII.220 residual with `s8` replaced by `s1` in every memory read.  The
capture's guarded `body_accumulator` then applies `EQUAL_FROM_CONGRUENT_REAL`, so
goal 0 is the `exists n' z` congruence with `s1` reads (see §6).

## 4. The accumulator assembly — what is and is not done

The solver's certificate is unchanged: `target = c1 + c3 − c5`, exactly
`λ = (1, 1, −1)` (`tests/xcii220_accumulator.rs`, still passing).  In HOL terms,
with `B = 2^64`, the three retained structures are

- **c1** the `s1` accumulator `A₁ = B·h0 + l0 + Z₁ + S_{i'+1}`;
- **c3** the three limb transitions (already in the residual's hypotheses as
  `carry_s5/s6/s7`, stated against the `s0` reads);
- **c5** the partial-sum extension `S_{i'} = S_{i'+1} + (mullo + B·mulhi)`
  (`NSUM_APPEND_ONE`), with the appended term equal to the loaded product.

The reindexing step that blocked XCII.220 is done.  The remaining gap is the
algebra, stated precisely:

1. **Partial-sum split.** `MIN (i+1) m - ((i+1) - n) - i'` is
   `SUC (MIN (i+1) m - ((i+1) - n) - (i'+1))` (needs `i' < …`), then
   `NSUM_APPEND_ONE`.  The bound is not in a form `REWRITE_TAC[NSUM_APPEND_ONE]`
   matches, so the emitted `TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD] …)`
   does not fire.
2. **Appended term = product.** The appended `nsum` term's `x`/`y` addresses must
   be normalized (`WORD_RULE`, the `2^64 - 8` spelling) and matched against the
   product hypothesis, then the `x` read pulled from `s0` to `s1`.
3. **Carry integrality / bound.** `A_post − RHS = −B^3·carry_s7`; with
   `EQUAL_FROM_CONGRUENT_REAL` at `n' = 192`, `z = carry_s7` the integrality is
   immediate.  The bound `RHS < 2^192` is what `ACC_BOUND_3WORD` is for, but it
   needs `nsum {…} f ≤ (#terms)·(2^64−1)^2`, an `nsum` bound induction not in the
   emitted library.  So the bound shape was **not reached**; `ACC_BOUND_3WORD` was
   emitted but did not rewrite the goal.

This is a dedicated proof (the three items above), not a tactic-order change.  It
was not completed in this task; the residual is left observable and is now exactly
the reindexed equality, which is the right shape to finish it from.

The `TRY`-guarded accumulator attempt is unchanged from XCII.220, so if the
algebra is later supplied the same branch consumes it.

## 5. Capture (one run, 6 G)

Command (the brief's):

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii221/final
```

Verbatim (`.bench/xcii221/capture1.log`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii221/final/emitted.tactic bytes=418834 sha256=c5d96b7bdcf7b5bfc0103008425ae1d602f0420f1de72acd020a9c4b1642c292
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"32423e1e1f17b106ffd4a75859a4c0eda297a683e7a6636bcb3b1abe63e905f8","subgoals":3,"snapshot_sha256":"871671b1306fe22f8ca4c084d4e986e68999c5a7f3ad28f1cb7379aa2b466bc4","snapshot_bytes":36195,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=2486257 rc=20 sampled_group_peak_rss_kb=62312 max_process_vmhwm_kb=61372
```

`rc=20` is the residual exit code; the cap did not fire (`max_process_vmhwm_kb=61372`
under 6 G).  Only one capture was run: it is byte-identical to the current tree
(the rebuild check below), and no further emitter change can close the algebra, so
a second capture would reproduce this residual.  The second permitted capture was
not spent.

Rebuild check that the captured artifact is the current source's output:

```
$ sha256sum .bench/xcii221/rebuilt.tactic .bench/xcii221/final/emitted.tactic
c5d96b7bdcf7b5bfc0103008425ae1d602f0420f1de72acd020a9c4b1642c292  .bench/xcii221/rebuilt.tactic
c5d96b7bdcf7b5bfc0103008425ae1d602f0420f1de72acd020a9c4b1642c292  .bench/xcii221/final/emitted.tactic
```

## 6. `list-goals` (verbatim headers, `.bench/xcii221/final/list-goals.txt`)

```
GOALS 3
GOAL index=0 hypotheses=267 conclusion=exists n' z. (&0 <= &(val sum_s5) + &18446744073709551616 * &(val sum_s6) + …
GOAL index=1 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ …
GOAL index=2 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ …
```

Goal 0's conclusion contains **no `s8` memory read**: every memory read is at `s1`
(9 occurrences of `s1)` in the goal line; the only `s5`/`s6`/`s7` tokens are the
`val sum_s5`/`sum_s6`/`sum_s7` words).  The preservation facts are hypotheses of
goal 0:

```
HYP goal=0 index=249 term=read memory s8 = read memory s1
HYP goal=0 index=265 term=read memory s8 = read memory s1
HYP goal=0 index=266 term=forall addr. read (memory :> bytes64 addr) s8 = read (memory :> bytes64 addr) s1
```

This is the content advance: XCII.220 goal 0 (snapshot `0258bdb0…`, 221
hypotheses) had its memory reads at `s8`; XCII.221 goal 0 (snapshot `871671b1…`,
267 hypotheses) has them at `s1` and carries the facts that transport them.  The
count did **not** drop (3 before, 3 after); this is a content advance verified by
`list-goals`, not a count win.

## 7. The `try` inventory (XCII.219 lint)

The keep-step helper adds one `TRY` (the accumulate guard, matching
`ARM_VACCSTEP_TAC`) and the memory facts add one `TRY` (the safety net).  The
pinned inventory in `tests/xcii219_fail_open.rs` is updated from
`occurrences=19 allowed=8 violations=11` to the re-measured

```
MADD_INVENTORY occurrences=21 allowed=8 violations=13
```

Both new sites are unlabelled (`violations`), recorded here as follow-up:
the helper guard and the body memory-facts guard.  The accumulator `TRY` over
`ACC_BOUND_3WORD` (already a violation since XCII.219) remains.

## 8. Resources (`AGENTS.md` §7)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          82           0          18          99
Swap:            125          35          89
$ cat /proc/pressure/memory
some avg10=0.02 avg60=0.08 avg300=0.01 total=1106927571
full avg10=0.02 avg60=0.08 avg300=0.01 total=1095850137
```

Immediately before the capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          24          82           0          19         100
Swap:            125          37          88
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.09 avg300=0.13 total=1107982379
full avg10=0.00 avg60=0.08 avg300=0.12 total=1096854672
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  150G  89% /mnt/1tb_kingston
```

Available memory (~100 G) is far above 3× the 6 G cap; disk had 150 G free.  All
proof/probe/capture runs went through `tools/cap.sh` at 6 G, one at a time.  Probe
runs (verbatim):

```
cap.sh: group=2502044 rc=0 sampled_group_peak_rss_kb=8820 max_process_vmhwm_kb=8824
cap.sh: group=2502095 rc=0 sampled_group_peak_rss_kb=71532 max_process_vmhwm_kb=31980
cap.sh: group=2502197 rc=0 sampled_group_peak_rss_kb=188552 max_process_vmhwm_kb=188552
```

## 9. Validation (actual output)

- `cargo test --offline` — `rc=0`; 148 `test result: ok` lines, no failure.
  Log `.bench/xcii221/cargo-test.log`.
- `cargo clippy --offline --all-targets -- -D warnings` — `rc=0`,
  `Finished … in 11.47s`.  Log `.bench/xcii221/cargo-clippy.log`.
- `cargo test --offline --test xcii221_reindex` — 2 passed; 0 failed.
- `cargo test --offline --test xcii219_fail_open` — 5 passed; inventory
  `occurrences=21 allowed=8 violations=13`.

## 10. Files changed

```
 M src/tools/emit.rs               (48 insertions, 8 deletions: keep-step helper + body step)
 M tests/xcii203_keep_step.rs      (helper-scope assertion; the shared helper gained a line)
 M tests/xcii213_body_conjuncts.rs (body stepper assertions; intentional stepper change)
 M tests/xcii214_body_stepper.rs   (body-flow assertion; intentional stepper change)
 M tests/xcii219_fail_open.rs      (pinned TRY inventory 19/8/11 -> 21/8/13)
 M tests/xcii220_accumulator.rs    (body stepper assertion; intentional stepper change)
?? tests/xcii221_reindex.rs        (new: pins the keep-step stepper and the memory facts)
```

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3`, or
`.bench/s2n-bignum-bench` change.  `.bench/` artifacts are git-ignored.

The five edited tests are the ones that pin the exact body-stepper text, the
shared keep-helper text, or the `TRY` inventory.  They are directly affected by
this intentional change; no unrelated test was touched.

## 11. Stop condition

Stopped after the one decisive capture.  Exact goals: the three in §6 (goal 0 the
accumulator congruence, now reindexed to `s1`, with the memory-preservation facts
in its hypotheses; goals 1/2 the two inner `ensures`).  The memory facts are proved;
the accumulator algebra (`c1 + c3 − c5`: partial-sum split, product identity,
carry integrality and the `ACC_BOUND_3WORD` bound shape) remains open and is the
named next piece of work.  The second permitted capture was not needed.
