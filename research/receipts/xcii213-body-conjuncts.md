# XCII.213 — splitting the `madd` inner-body six-conjunct conclusion

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: the XCII.212 state (artifact `7b83fa8b…`, 415663 B; snapshot
  `fbc87587…`, 10491 B)
- Brief: unguard the `madd` body premise and split goal 0's six conjuncts, then
  attempt conjunct 1 (the accumulator) with the accumulator/bound lemmas and
  re-run one 6 G capture.  At most two captures.
- **Result, in one line:** five of the six conjuncts close from the emitted
  hypotheses — the progress bound, both decoded pointer successors, the
  `word_sub` counter step and the modulo flag.  The accumulator conjunct does
  **not** close: `ARM_ACCSIM_TAC`'s `DISCARD_OLDSTATE_TAC` drops the pre-state
  accumulator and the load provenance before the arithmetic tail, so the
  product identity cannot be formed from the residual hypotheses.  Capture 1
  leaves goal 0 as the accumulator equality; capture 2 reduces it to the
  `EQUAL_FROM_CONGRUENT_REAL` congruence form but it stays open.  No cap fired.
  The body premise is left `TRY`-guarded.

## 1. Resources (`AGENTS.md` §7a)

At the start of the task:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          20          85           0          20         105
Swap:            125          34          90
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.05 avg300=0.19 total=1097530308
full avg10=0.00 avg60=0.05 avg300=0.18 total=1087008291
```

Immediately before capture 1:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          22          97           0           6         103
Swap:            125          33          91
$ cat /proc/pressure/memory
some avg10=0.49 avg60=0.36 avg300=0.10 total=1097922606
full avg10=0.31 avg60=0.33 avg300=0.09 total=1087391678
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  151G  89% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=103 full_avg10=0.31 class=custom class_cap_gb=6 recommended_gb=32 chosen_gb=6 verdict=allow reason=ok
```

Immediately before capture 2:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          22          96           0           6         102
Swap:            125          33          91
$ cat /proc/pressure/memory
some avg10=0.12 avg60=0.12 avg300=0.07 total=1097970413
full avg10=0.00 avg60=0.08 avg300=0.06 total=1087431490
```

Available memory was ≥ 96 GB, far above `3 × 6G`; disk had 151 GB free.  Two
captures ran, one at a time, each under a 6 GB per-process cap, with no other
proof build running.

## 2. What was emitted (the only `emit.rs` change)

Inside `inner_padown_close`, after the existing XCII.209 arithmetic tail,
`body_step` now carries a six-branch split derived from the decoded pieces:
the two pointer branches are named `sum_sN`/`carry_sN` where `N` is read from
the decoded accumulate set (`inner_acc`, `[3;5;6;7]` for this slice), and the
array pointers are the role map's decoded source-array pointers
(`source_pointer(&kernel.operand_a)` / `(&kernel.operand_b)`).  The five
branches are:

| # | conjunct | tactic |
|---|----------|--------|
| 1 | accumulator equality | `TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD] THEN REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL)` (capture 2; capture 1 used `ALL_TAC`) |
| 2 | `i' <= MIN (i+1) m - ((i+1) - n)` | `MATCH_MP_TAC(ARITH_RULE \`(b:num) + 1 <= c ==> b <= c\`) THEN ASM_REWRITE_TAC[]` |
| 3 | `sum_s3 = word_add (word x) (word (8 * (MIN (i+1) m - i')))` | derive the two word equalities from the emitted `carry_s3`/`sum_s3` real equation, reassociate with `WORD_ADD_ASSOC`, bridge `val`/`word` with `VAL_EQ`, `MOD_MULT_ADD`, `MOD_LT`, `VAL_BOUND` |
| 4 | `sum_s5 = word_add (word y) (word (8 * ((i+1) - MIN (i+1) m) + 2^64 - 8))` | same bridge, with the numeral normalisation `8*a + 2^64 - 8 = 8*a + 18446744073709551608` |
| 5 | `word_sub (word (i'+1)) (word 1) = word i'` | `CONV_TAC WORD_RULE` |
| 6 | `((i'+1) MOD 2 EXP dimindex(:64) = 1 <=> i' = 0)` | bound `i'+1 < 2^64` from `MIN`/`m`, then `MOD_LT` and `ARITH_TAC` |

The assembly retains `TRY ({body_step})`; the split leaves a residual rather
than raising, so the guard does not revert it.  The file was restored to HEAD
after the editor reflowed it and the block was spliced by script; `git diff`
reports only the intended hunks (§7).

## 3. Off-capture probe (not a capture)

Before spending the captures, the exact residual goal 0 (hyps `0..49`, the six
conjuncts) was reconstructed from `.bench/xcii212/final/emitted.console` and
replayed in the stamped ARM prelude; each conjunct was proved independently.
The probe is at `.bench/xcii213/probe/` (`gen.exe`) and is **not** a harness
capture; no subgoal count is claimed from it.

Decisive output (verbatim):

```
C2_bound: OK
C5_wordsub: OK
C6_mod: OK
C4_sum5: OK
C3_sum3: OK
cap.sh: group=2101389 rc=0 sampled_group_peak_rss_kb=186004 max_process_vmhwm_kb=186004
```

The accumulator conjunct was left `ALL_TAC` in the probe (it is capture 1's
residual).  `ASM_ARITH_TAC` on this 50-hypothesis goal was found to blow up
(12 GB, then abort), so every closing tactic is arithmetic-rule / rewrite
based, not `ASM_ARITH_TAC`.

Exact names verified first: `ACC_BOUND_3WORD` and `NSUM_APPEND_ONE` are
declared in `tools/mul_forms_check.ml` (and both are `MADD_ROOTS` in
`src/tools/arith_derive/madd_library.rs`), and `EQUAL_FROM_CONGRUENT_REAL` is
declared at `.bench/xcii34/gen/x25_prelude_arm.ml:21767`:
`!n x y z. (&0<=x /\ x<&2 pow n) /\ (&0<=y /\ y<&2 pow n) /\ integer z /\ integer((x-y)/&2 pow n + z) ==> x=y`.

## 4. Capture 1 — unguarded body, split with the accumulator left (`ALL_TAC`)

Command (the brief's, `body_step` unguarded):

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii213/final
```

Verbatim (`.bench/xcii213/capture1.log`):

```
=== emitter ===
$ emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/xcii213/final/emitted.tactic
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=36706 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=36706 outer_composed=true summed=["X10"]
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii213/final/emitted.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=418525
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii213/final/emitted.tactic bytes=418525 sha256=ddcf66372f9c8cd5d7929b73a99d1cfa28507b7821f03787976d73f0bd258734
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
CAPTURE_ATTEMPT_ID=16a6c27a1b6077b6d01de6b105983538f5be20168344153037c2dcf20372cd50
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"16a6c27a1b6077b6d01de6b105983538f5be20168344153037c2dcf20372cd50","subgoals":3,"snapshot_sha256":"8c06903887d1ec1c0265b42e406bb706110534b1aef6fe6c66fbbbd6916d15a4","snapshot_bytes":10188,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=2038652 rc=20 sampled_group_peak_rss_kb=192004 max_process_vmhwm_kb=186952
```

`rc=20` is the driver reporting `Residual`; the cap did not fire
(`max_process_vmhwm_kb=186952` under 6 GB).  Goal 0's six-conjunct conclusion
is gone: the residual goal 0 is **only the accumulator equality**.

### 4.1 The residual goal 0 (verbatim from `.bench/xcii213/final/emitted.console`)

Hypotheses `0..49` are unchanged from XCII.212; the conclusion is now:

```
val (read X6 s8) +
 18446744073709551616 * val (read X7 s8) +
 340282366920938463463374607431768211456 * val (read X8 s8) =
 18446744073709551616 * h0 +
 l0 +
 val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j.
      val
      (read
       (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j)))))
      s8) *
      val
      (read
       (memory :>
        bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j))))))
      s8))
```

Goals 1 and 2 are still the inner entry (`pc+16`→`pc+80`) and inner exit
(`pc+132`) obligations.  So the capture is `Residual`, 3 subgoals, snapshot
`8c069038…` (10188 B), artifact `ddcf6637…` (418525 B).

## 5. Capture 2 — guarded body, accumulator attempted with the named lemmas

`body_accumulator` was set to the attempt in §2 and the assembly restored to
`TRY ({body_step})`.  Workdir `.bench/xcii213/final2` (kept separate so
capture 1's console survives; the rest of the command is the brief's).

Verbatim (`.bench/xcii213/capture2.log`):

```
=== emitter ===
$ emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/xcii213/final2/emitted.tactic
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=36842 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=36842 outer_composed=true summed=["X10"]
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii213/final2/emitted.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=418661
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii213/final2/emitted.tactic bytes=418661 sha256=b259a90b45ec10c8079a5a54fbbb0b7faf68efe8edb73f7a1bdc8adf315a39c9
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
CAPTURE_ATTEMPT_ID=ddaeb603acd57b6185f37333f7bad0e3f4a0bb294787eb753e09d5be9adcec82
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"ddaeb603acd57b6185f37333f7bad0e3f4a0bb294787eb753e09d5be9adcec82","subgoals":3,"snapshot_sha256":"4bca5c19db10fcc236f9ad56c77704306e2b83d910d496bed5ca6e04f9bf77de","snapshot_bytes":11875,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=2046800 rc=20 sampled_group_peak_rss_kb=188728 max_process_vmhwm_kb=188348
```

No cap fired (`max_process_vmhwm_kb=188348` under 6 GB).  The five non-accumulator
conjuncts still close; the accumulator attempt used the named lemmas and, because
the goal had the real-equality shape `EQUAL_FROM_CONGRUENT_REAL` expects, it
rewrote goal 0 into the congruence obligation rather than closing it.

### 5.1 The residual goal 0 (verbatim from `.bench/xcii213/final2/emitted.console`)

```
exists n' z.
     (&0 <=
      &(val (read X6 s8)) +
      &18446744073709551616 * &(val (read X7 s8)) +
      &340282366920938463463374607431768211456 * &(val (read X8 s8)) /\
      &(val (read X6 s8)) +
      &18446744073709551616 * &(val (read X7 s8)) +
      &340282366920938463463374607431768211456 * &(val (read X8 s8)) <
      &2 pow n') /\
     (&0 <=
      &18446744073709551616 * &h0 +
      &l0 +
      &(val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8)) +
      &(nsum {j | &j < &(MIN (i + 1) m - ((i + 1) - n) - i')}
       (\j.
            val
            (read
             (memory :>
              bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j)))))
            s8) *
            val
            (read
             (memory :>
              bytes64
              (word_add (word y) (word (8 * (i - ((i + 1) - n + j))))))
            s8))) /\
      &18446744073709551616 * &h0 +
      &l0 +
      &(val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8)) +
      &(nsum {j | &j < &(MIN (i + 1) m - ((i + 1) - n) - i')}
       (\j.
            val
            (read
             (memory :>
              bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j)))))
            s8) *
            val
            (read
             (memory :>
              bytes64
              (word_add (word y) (word (8 * (i - ((i + 1) - n + j))))))
            s8))) <
      &2 pow n') /\
     integer z /\
     integer
     (((&(val (read X6 s8)) +
        &18446744073709551616 * &(val (read X7 s8)) +
        &340282366920938463463374607431768211456 * &(val (read X8 s8))) -
       (&18446744073709551616 * &h0 +
        &l0 +
        &(val
         (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8)) +
        &(nsum {j | &j < &(MIN (i + 1) m - ((i + 1) - n) - i')}
         (\j.
              val
              (read
               (memory :>
                bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j)))))
              s8) *
              val
              (read
               (memory :>
                bytes64
                (word_add (word y) (word (8 * (i - ((i + 1) - n + j))))))
              s8))))) /
      &2 pow n' +
      z)
```

Goals 1 and 2 are unchanged.  So capture 2 is `Residual`, 3 subgoals, snapshot
`4bca5c19…` (11875 B), artifact `b259a90b…` (418661 B).  This artifact is the
final tree's output: after restoring to HEAD and re-splicing the block, the
emitter reproduces it byte-for-byte (`sha256sum` of the spliced probe and
`.bench/xcii213/final2/emitted.tactic` are both
`b259a90b45ec10c8079a5a54fbbb0b7faf68efe8edb73f7a1bdc8adf315a39c9`, 418661 B).
The `TRY` guard is restored in the assembly.

## 6. Conjunct-by-conjunct status

| # | conjunct | capture 1 | capture 2 | residual |
|---|----------|-----------|-----------|----------|
| 1 | accumulator equality | open (goal 0) | open (goal 0, congruence form) | §4.1 / §5.1 |
| 2 | progress bound | closed | closed | — |
| 3 | left pointer successor (`sum_s3`) | closed | closed | — |
| 4 | right pointer successor (`sum_s5`) | closed | closed | — |
| 5 | `word_sub` counter step | closed | closed | — |
| 6 | modulo flag | closed | closed | — |

Conjunct 1 is **not** derivable from the residual hypotheses.  The brief's
premise — "the emitted `ARM_ACCSIM_TAC` body simulation already produces the
loaded values" — does not hold at the arithmetic tail: `ARM_ACCSIM_TAC` is
`... THEN ARM_ACCSTEPS_TAC ...`, and each step runs `ARM_SINGLE_STEP_TAC`,
which applies `DISCARD_OLDSTATE_TAC` (`.bench/xcii34/gen/x25_prelude_arm.ml`).
That discards both the pre-state accumulator fact (at `s0`, the inner
invariant at progress `i'+1`) and the load provenance
(`read X11 s1 = read (memory :> bytes64 (read X14 s0)) s0`).  The residual
hypotheses therefore contain no relation between the post-state carry words
(`read X6/X7/X8 s8`) and the array product; the accumulator conjunct is the
same underivable goal XCII.210 identified.  Closing it needs a non-discarding
stepper (`ARM_VACCSTEPS_TAC`/`ARM_VSTEPS_TAC`) plus the pointer facts already
wired in XCII.212 — that is a separate experiment, not a tactic order.

Note on count: the subgoal count is 3 in both captures (as in XCII.212).  The
change is in goal 0's *content* (six conjuncts → one, then a reduced
congruence), not in the count; a revert that dropped the split would restore
the six-conjunct goal and is not progress.

## 7. Files changed

```
$ git --no-optional-locks status --porcelain
 M src/tools/emit.rs
 M tests/xcii210_body.rs
?? tests/xcii213_body_conjuncts.rs
```

- `src/tools/emit.rs` — inside `inner_padown_close` only: the decoded names
  (`sum_sN`/`carry_sN` from `inner_acc`, the source-array pointers from the role
  map) and the six-branch `body_conjuncts` appended to `body_step`.  The file
  was restored to HEAD after the editor reflowed it and the block spliced by
  script; `git diff --numstat` is `89 1` (the block plus the one-line template
  append).  The assembly keeps `TRY ({body_step})`.
- `tests/xcii213_body_conjuncts.rs` (new) — 4 tests: the emitted body step is
  the six-branch split with the five closing tactics; the pointer branches name
  the decoded `sum_s3`/`sum_s5` and array pointers; the accumulator attempt is
  guarded and names `NSUM_APPEND_ONE`, `ACC_BOUND_3WORD`,
  `EQUAL_FROM_CONGRUENT_REAL`; the assembly guards the body premise.  The test
  renders `inner_padown_close` on the real decoded slice and asserts the
  emitted text, not a copy of it.
- `tests/xcii210_body.rs` — one assertion updated: it pinned the *reverted*
  XCII.210 capture-2 split (`!body_branch.contains("REPEAT CONJ_TAC")`).
  XCII.213 legitimately emits a different, verified split, so the test now
  asserts the failed `ASM_ARITH_TAC` split is absent and the XCII.213 split is
  present; the guard and XCII.209 tail checks are unchanged.  No other part of
  the file was touched.
- `research/receipts/xcii213-body-conjuncts.md` (this file).

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3` or
`.bench/s2n-bignum-bench` was changed.

## 8. Validation (actual output)

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline > .bench/xcii213/cargo-test.log 2>&1
$ echo "rc=$?"
rc=0
$ grep -c "test result: ok" .bench/xcii213/cargo-test.log
140
$ grep -c "test result: FAILED" .bench/xcii213/cargo-test.log
0
$ grep -cE "^error(\[|:)|panicked at" .bench/xcii213/cargo-test.log
0
$ tail -4 .bench/xcii213/cargo-test.log

test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.41s

cap.sh: group=2097572 rc=0 sampled_group_peak_rss_kb=1147596 max_process_vmhwm_kb=348160
```

The new suite:

```
$ tools/cap.sh --timeout 900 8G -- cargo test --offline --test xcii213_body_conjuncts
running 4 tests
test the_body_premise_stays_guarded ... ok
test the_accumulator_attempt_is_guarded_and_named ... ok
test the_pointer_branches_follow_the_decoded_accumulate_set ... ok
test the_body_step_splits_the_six_conjuncts ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

```
$ tools/cap.sh --timeout 900 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.39s
cap.sh: group=2101324 rc=0 sampled_group_peak_rss_kb=73116 max_process_vmhwm_kb=48668
```

## 9. Stop condition

Both captures are spent and reported verbatim in §4 and §5.  Conjuncts 2–6
close; the accumulator conjunct does not, and its exact residual is given for
both captures (§4.1, §5.1).  The `TRY` guard is restored; the final tree
reproduces capture 2's artifact.  The next experiment is a non-discarding body
stepper plus the pointer facts to identify the loaded product with the new
summand, not another tactic order on this residual.
