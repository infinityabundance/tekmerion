# XCII.214 — the `madd` inner-body verbose accumulate stepper

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: the XCII.213 state (artifact `b259a90b…`, 418661 B; snapshot
  `4bca5c19…`, 11875 B). Verified at task start: `emit --task
  arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer` reproduces
  `b259a90b45ec10c8079a5a54fbbb0b7faf68efe8edb73f7a1bdc8adf315a39c9`, 418661 B.
- Brief: replace the body's `ARM_ACCSIM_TAC {exec} [{inner_acc}] (1--{body_len})`
  with the verbose accumulate stepper over the same accumulate set, keep the
  conjunct split, and re-run at most two 6 G captures.
- **Result, in one line:** the verbose stepper (`ARM_VACCSTEPS_TAC`) is confirmed
  to retain exactly the facts the XCII.213 diagnosis named — the pre-state
  accumulator (`val (read X6 s1) + B*… = … + nsum{…R-(i'+1)}`) and the load
  provenance (`mulhi_s3`/`mullo_s3`) — but **goal 0 (the accumulator) does not
  close**. Capture 1 reverted the whole body (the fixed six-way split no longer
  matches the verbose-stepper goal, which has five conjuncts); capture 2, run
  with an adapted five-branch split, leaves four subgoals: a trivial pointer
  identity, the accumulator congruence `exists n' z. …` (now carrying the
  retained pre-state invariant), and the inner entry/exit `ensures`. The
  final tree fixes the trivial pointer branch (`CONV_TAC WORD_RULE`, proved
  locally on capture 2's exact goal), leaving the accumulator congruence as the
  only body residual; this last pointer fix was **not** re-captured (the brief's
  two-capture stop).

## 1. Resources (`AGENTS.md` §7a)

At the start of the task:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          21          83           0          20         103
Swap:            125          34          90
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.01 avg300=0.12 total=1099164963
full avg10=0.00 avg60=0.01 avg300=0.10 total=1088556422
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  151G  89% /mnt/1tb_kingston
```

Immediately before capture 1:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          22          71           0          32         103
Swap:            125          34          90
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.02 total=1099168879
full avg10=0.00 avg60=0.00 avg300=0.01 total=1088559058
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=103 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=32 chosen_gb=6 verdict=allow reason=ok
```

Immediately before capture 2:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          23          68           0          33         101
Swap:            125          32          92
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=1099171095
full avg10=0.00 avg60=0.00 avg300=0.00 total=1088560969
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=101 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=32 chosen_gb=6 verdict=allow reason=ok
```

Available memory was ≥ 101 GB (far above `3 × 6G`); disk had 151 GB free. Two
captures ran, one at a time, each under a 6 GB per-process cap, with no other
proof build running.  The off-capture probes (§5) also ran under `tools/cap.sh
… 6G` (peak ≤ 189 MB).

## 2. What was emitted (the `emit.rs` change)

Inside `inner_padown_close` only:

1. **The body stepper.** The line
   `ARM_ACCSIM_TAC {exec} [{inner_acc}] (1--{body_len})` is expanded to the exact
   flow `ARM_ACCSIM_TAC` performs, with `ARM_ACCSTEPS_TAC` → `ARM_VACCSTEPS_TAC`:

   ```
   REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
   ARM_VACCSTEPS_TAC {exec} [{inner_acc}] (1--{body_len}) THEN
   ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
   REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[] THEN
   ASM_REWRITE_TAC[GSYM ACCUMULATE_ADC; GSYM ACCUMULATE_MUL; {rw_empty}] THEN
   ASM_SIMP_TAC[WORD_SUB; VAL_WORD; VAL_WORD_1; ARITH]{body_conjuncts}
   ```

   `ARM_VACCSTEPS_TAC`'s step (`ARM_VACCSTEP_TAC`) is `ARM_VERBOSE_STEP_TAC` +
   `(if aflag then TRY(ACCUMULATE_ARITH_TAC s THEN CLARIFY_TAC) else ALL_TAC)`; it
   has **no** `DISCARD_OLDSTATE_TAC`
   (`.bench/s2n-bignum/arm/proofs/arm.ml:584–611`).  So the pre-state
   assumptions and the load-provenance component facts survive.  I verified the
   step equation itself (`s_k = write … s_{k-1}`) is **not** needed: the
   component facts already give `read c s_k = <written value>`, and keeping the
   equation would let the post-step `ASM_REWRITE_TAC[]` unfold the state.  The
   brief's "keep the step equations" is therefore not required; the non-discard
   behaviour is the load-bearing part.  (This is confirmed by the probe; §5.)
2. **The split.** With the verbose stepper the post-`ASM_SIMP_TAC` conclusion is
   **five** conjuncts, not six: a retained pointer equality rewrites the second
   pointer successor to `T`.  The six-branch list
   `[acc; bound; sum_left; sum_right; word_sub; modulo]` becomes the five-branch
   `[acc; bound; ptr; word_sub; modulo]`, where the surviving pointer successor is
   the closed word identity `word ((x + 8*K) + 8) = word (x + 8*K + 8)` and is
   decided by `CONV_TAC WORD_RULE`.  The accumulator attempt
   (`TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD] THEN
   REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN MATCH_MP_TAC
   EQUAL_FROM_CONGRUENT_REAL)`) is unchanged and guarded.

Note the capture-2 emitter used a more specific `body_ptr` (a
`8*(MIN-i')` successor rewrite); §6 records that it did not match the real
`ASM_SIMP_TAC` form and left goal 0 open.  The final tree replaces it with
`CONV_TAC WORD_RULE` (§7).

## 3. Capture 1 — verbose stepper, unchanged six-way split

Command (the brief's):

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii214/final
```

Verbatim (`.bench/xcii214/capture1.log`):

```
=== emitter ===
$ emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/xcii214/final/emitted.tactic
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=37471 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=37471 outer_composed=true summed=["X10"]
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii214/final/emitted.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=419290
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii214/final/emitted.tactic bytes=419290 sha256=dcec479890dcb3ca4421aed17906ae86f48033185be427d9568eaf4273a7cfe2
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
CAPTURE_ATTEMPT_ID=3a1ca46e58f0820b2702f2797d269519d18d3ca0cd149b963376c8ffac820010
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"3a1ca46e58f0820b2702f2797d269519d18d3ca0cd149b963376c8ffac820010","subgoals":3,"snapshot_sha256":"088d74c9cb682dcb956dae786db3dcffab6b94cb4e8430954e61477896bfcb8a","snapshot_bytes":12939,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=2118620 rc=20 sampled_group_peak_rss_kb=142860 max_process_vmhwm_kb=137980
```

`rc=20` is the driver reporting `Residual`; the cap did not fire
(`max_process_vmhwm_kb=137980` under 6 GB).

### 3.1 The residual is the raw body premise — the body step reverted

The residual snapshot `088d74c9…` is larger (12939 B) than XCII.213's, but goal 0
is the **unreduced** body premise:

```
forall i'.
    0 <= i' /\
    i' < MIN (i + 1) m - ((i + 1) - n) /\
    ~(i' = MIN (i + 1) m - ((i + 1) - n)) /\
    ~(MIN (i + 1) m - ((i + 1) - n) = 0) /\
    0 < MIN (i + 1) m - ((i + 1) - n)
    ==> ensures arm
        (\s. … read PC s = word (pc + 80) … val (read X6 s) + … =
              … nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)} …)
        (\s. … read PC s = word (pc + 112) …)
        (MAYCHANGE […])
```

i.e. `TRY({body_step})` reverted the whole body.  The verbose stepper's step
prints reach `s8`, so the failure is **after** the simulation: with the retained
hypotheses, `ASM_SIMP_TAC[WORD_SUB; VAL_WORD; VAL_WORD_1; ARITH]` closes one of
the six conjuncts (the second pointer successor simplifies to `T`), the
conclusion collapses to **five** conjuncts, and the arity-exact
`REPEAT CONJ_TAC THENL [ … six tactics … ]` raises.  The outer `TRY` then restores
the premise.  **This is not progress** (a revert, not a goal drop); it is
diagnosed and fixed in capture 2.

## 4. The residual is not the accumulator — the off-capture probe

`TRY` hides the failure, so the body premise (the exact 19-hypothesis goal above)
was replayed in the stamped ARM prelude (`.bench/xcii214/probe/`, `gen.ml`,
`gen2.ml`, `gen3.ml`, `gen5.ml`; not harness captures).  The decisive runs:

`gen2` (prefix = the verbose stepper + rewrites; then a five-branch split with the
accumulator left `ALL_TAC`):

```
===AFTER-SPLIT===
… the single remaining goal is the accumulator equality:
`val sum_s5 + 18446744073709551616 * val sum_s6 +
 340282366920938463463374607431768211456 * val sum_s7 =
 18446744073709551616 * h0 + l0 +
 val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} …`
```

So the four non-accumulator conjuncts close; only the accumulator remains.  The
retained hypotheses include the pre-state invariant

```
 45 [`val (read X6 s1) + 2 EXP 64 * val (read X7 s1) +
      2 EXP (2 * 64) * val (read X8 s1) =
      2 EXP 64 * h0 + l0 +
      val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) +
      nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)} …`]
```

and the load provenance

```
 96 [`&2 pow 64 * &(val mulhi_s3) + &(val mullo_s3) = …`]
 98/99 [`word (… DIV 2 EXP 64) = mulhi_s3`; `word (…) = mullo_s3`]
```

which are **exactly** the facts XCII.213 found were dropped by
`DISCARD_OLDSTATE_TAC`.  So the diagnosis is confirmed: the verbose stepper puts
the missing pre-state accumulator and load provenance back in scope.  The
accumulator equality is **not** closed, however: the current attempt
(`MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL`) reduces it to
`exists n' z. …` and the remaining work is to instantiate `n' = 192`, `z = c7`
(the top carry), split `nsum {j < R - i'} = nsum {j < R - (i'+1)} + f(R-(i'+1))`
via `NSUM_APPEND_ONE`, and identify `f(R-(i'+1))` with `mullo_s3 + 2^64*mulhi_s3`
using the load provenance above; both sides are then `< 2^192` by
`ACC_BOUND_3WORD` and congruent mod `2^192`.  That is a dedicated arithmetic
proof, not a stepper/tactic-order change, and it is not attempted here.

## 5. Capture 2 — verbose stepper, adapted five-branch split

Command identical except `--workdir .bench/xcii214/final2`.

Verbatim (`.bench/xcii214/capture2.log`):

```
=== emitter ===
$ emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/xcii214/final2/emitted.tactic
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=35770 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=35770 outer_composed=true summed=["X10"]
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii214/final2/emitted.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=417589
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii214/final2/emitted.tactic bytes=417589 sha256=699c201f6196201cdf11a5ea76f25fd909ea7f2ce1e495182a5b87ad9d8a2138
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
CAPTURE_ATTEMPT_ID=d67bc8d7d3f4f3d99701be4635b70a8a0c69ca64bd881e530a496b94514fef2e
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"d67bc8d7d3f4f3d99701be4635b70a8a0c69ca64bd881e530a496b94514fef2e","subgoals":4,"snapshot_sha256":"0f4d4f4c00ac753b9fd618571f1687a97e0b872f0439f7eb825478d0830889f7","snapshot_bytes":55020,"verified_close":false}
EMITTED_SUBGOALS=4
cap.sh: group=2131312 rc=20 sampled_group_peak_rss_kb=144020 max_process_vm_hwm_kb=139204
```

(The final line is verbatim `cap.sh: group=2131312 rc=20
sampled_group_peak_rss_kb=144020 max_process_vmhwm_kb=139204`; no cap fired.)

The body no longer reverts.  The residual is **4 subgoals**:

- **Goal 0** — the surviving pointer successor (left open because the
  capture-2 `body_ptr` rewrite targeted a `word_add` shape the real
  `ASM_SIMP_TAC` does not produce):

  ```
  `word ((x + 8 * (MIN (i + 1) m - (i' + 1))) + 8) =
   word (x + 8 * (MIN (i + 1) m - (i' + 1)) + 8)`
  ```

- **Goal 1** — the **accumulator**, as the `EQUAL_FROM_CONGRUENT_REAL`
  congruence, carrying the full 221-hypothesis set (including hyp 45):

  ```
  `exists n' z.
       (&0 <= &(val sum_s5) + &18446744073709551616 * &(val sum_s6) +
               &340282366920938463463374607431768211456 * &(val sum_s7) /\
        … < &2 pow n') /\
       (&0 <= &18446744073709551616 * &h0 + &l0 +
               &(val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8)) +
               &(nsum {j | &j < &(MIN (i + 1) m - ((i + 1) - n) - i')} …) /\
        … < &2 pow n') /\
       integer z /\
       integer (((…) - (…)) / &2 pow n' + z)`
  ```

  Goal 1's hypothesis set is the same 0..220 set as goal 0 (verified: it contains
  hyp 45, the pre-state accumulator at `s1`, and the `R-(i'+1)` bound across
  `s0..s8`).

- **Goals 2 and 3** — the inner entry (`pc+16 → pc+80`) and exit (`pc+132`)
  `ensures`, unchanged from XCII.213.

So the accumulator did **not** close; the exact residual is capture 2 goal 1, the
`exists n' z` congruence above.  The capture count rose from XCII.213's 3 to 4
only because the capture-2 `body_ptr` left the trivial pointer identity open
(goal 0) — a missing tactic, not a lost proof.

## 6. The final tree and the un-recaptured pointer fix

Capture 2's goal 0 is a closed word identity (the two arguments are
associativity-equal).  Proved locally on the exact term
(`.bench/xcii214/probe/gen5.ml`):

```
AP_TERM_ARITH: OK
REFL: FAIL Failure("REFL_TAC")
WORD_RULE: OK
cap.sh: group=2134151 rc=0 sampled_group_peak_rss_kb=158824 max_process_vmhwm_kb=158824
```

(`REFL_TAC` fails, so the printed forms are not syntactically identical, but
`CONV_TAC WORD_RULE` decides it.)  The final `emit.rs` therefore sets
`body_ptr = "CONV_TAC WORD_RULE"`; the surviving pointer branch closes and the
expected final residual is the three goals `[accumulator congruence, entry,
exit]` (i.e. capture 2 minus goal 0).  **This pointer fix was not re-captured**:
the brief caps the experiment at two captures, and both are spent.  The expected
three-goal residual is therefore a deduction from capture 2 plus the local proof
of goal 0, **not** an observed third capture.

The final emitter reproduces an artifact whose SHA-256 is
`ad9f4e612c4834465ca319f2c609de74986e683d884c516bd8acdce92415c0ff`, 417094 B
(`emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer`).

## 7. Files changed

```
$ git --no-optional-locks status --porcelain
 M src/tools/emit.rs
 M tests/xcii213_body_conjuncts.rs
?? tests/xcii214_body_stepper.rs
?? research/receipts/xcii214-body-stepper.md
```

- `src/tools/emit.rs` — inside `inner_padown_close` only (three hunks, `28 65`
  numstat): the verbose `ARM_VACCSTEPS_TAC` body flow and the five-branch
  split with `body_ptr = "CONV_TAC WORD_RULE"`.  The editor reflowed the whole
  file after the first in-place edit; it was restored to HEAD and the two
  changes spliced by exact-string replacement (`.bench/xcii214/splice.py`), so
  the diff is surgical.
- `tests/xcii213_body_conjuncts.rs` — two assertions updated: the split is now
  the verbose five-branch form (the six-way / `sum_sN` naming is superseded by
  XCII.214).  The accumulator-attempt and guard assertions are unchanged.  (Same
  pattern XCII.213 used for `tests/xcii210_body.rs`, which still passes.)
- `tests/xcii214_body_stepper.rs` (new) — 4 tests pinning the verbose stepper
  flow, the five-branch split (`WORD_RULE` pointer/counter), the guarded
  accumulator attempt, and the body guard.  They render `inner_padown_close` on
  the real decoded slice and assert the emitted text.
- `research/receipts/xcii214-body-stepper.md` (this file).

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3`, or
`.bench/s2n-bignum-bench` was changed.

## 8. Validation (actual output)

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline > .bench/xcii214/cargo-test.log 2>&1
$ echo "rc=$?"
rc=0
$ grep -c 'test result: ok' .bench/xcii214/cargo-test.log
141
$ grep -c 'test result: FAILED' .bench/xcii214/cargo-test.log
0
$ grep -cE '^error(\[|:)|panicked at' .bench/xcii214/cargo-test.log
0
$ tail -4 .bench/xcii214/cargo-test.log

test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.48s

cap.sh: group=2143203 rc=0 sampled_group_peak_rss_kb=9434160 max_process_vmhwm_kb=2172156
```

The affected suites:

```
$ cargo test --offline --test xcii214_body_stepper --test xcii213_body_conjuncts --test xcii210_body
running 4 tests            (xcii214_body_stepper)
test the_body_premise_stays_guarded ... ok
test the_body_uses_the_verbose_accumulate_stepper ... ok
test the_body_conclusion_is_the_verbose_five_branch_split ... ok
test the_accumulator_attempt_is_guarded_and_named ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
running 4 tests            (xcii213_body_conjuncts)
test the_body_premise_stays_guarded ... ok
test the_verbose_stepper_names_the_decoded_accumulate_set ... ok
test the_accumulator_attempt_is_guarded_and_named ... ok
test the_body_step_splits_the_verbose_five_conjuncts ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
running 3 tests            (xcii210_body)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

```
$ tools/cap.sh --timeout 900 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.77s
cap.sh: group=2157609 rc=0 sampled_group_peak_rss_kb=1580940 max_process_vmhwm_kb=776592
```

## 9. Stop condition

Both permitted captures are spent and reported verbatim (§3, §5).  The verbose
stepper **does** restore the pre-state accumulator and load provenance that
XCII.213 identified as the missing link, and the body no longer needs the six-way
split.  The accumulator still does **not** close: capture 2 goal 1 is the
`exists n' z` congruence carrying that invariant.  The final tree additionally
closes the trivial pointer identity (`CONV_TAC WORD_RULE`, locally proved); its
three-goal residual is a deduction, not a third capture.  The next step is the
congruence proof named in §4 (`NSUM_APPEND_ONE` split + product identification +
`ACC_BOUND_3WORD`), not another stepper/tactic-order change.
