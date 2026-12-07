# XCII.242 — the `madd` prologue accumulator link: `n2` was the blocker (T11.45.1)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `5153d15` (TODO: T11.45 intake)
- Deliverable: instrument the prologue accumulator close unguarded, name the
  exact failing step from an observed residual, fix it, restore the guard and
  re-capture; run the evaluator only if the capture is `Closed`.
- **Result, in one line: the failing step is `n2`, and the cause is a *type*
  under-constraint, not the missing carry link.  The claim
  `2 EXP 64 * bitval carry_s2 + val sum_s2 = …` printed with
  `sum_s2 : ?word` (an invented type variable), so it could never match the
  `int64` retained equation.  Pinning `(sum_s2:int64)`/`(sum_s3:int64)`, making
  the `s16 -> s0` transport rewrite the goal, and applying the fold through a
  fully instantiated `ISPECL` (with `VAL_WORD_BITVAL`) closes the accumulator
  and both entry bounds.  The guarded capture is still `Residual` at **2**, but
  the snapshot changes from XCII.238's `035e110c…` / 117402 B to
  `42a2ce9b…` / 117063 B: goal 0 is reduced to the three pointer/index
  equalities.  Goal 1 is untouched and the evaluator is `not run`.**

## 1. The failing step, observed (not inferred)

The close was instrumented unguarded (`TEKMERION_MADD_PROLOGUE_UNGUARDED`,
declared in `src/tools/config.rs`): each `SUBGOAL_THEN` is emitted as a whole
tactic wrapped in `(…) ORELSE (FAIL_TAC "XCII242 FAIL step=<name>")` and preceded
by a printed marker, and the enclosing `TRY` is dropped.  The first instrumented
captures hit `Failure("seqapply: Length mismatch")` — a bug in the *instrument*,
not the proof: the diagnostic `initial` was emitted unparenthesised, and because
it starts with `let … in`, the following `;`-separated `THENL` arms were absorbed
into the let body.  Parenthesising the diagnostic `initial` and removing the
close's fallback produced the observed step:

```
===XCII242 MARK zpost===
===XCII242 MARK h0===
===XCII242 MARK l0===
===XCII242 MARK n2===
...
Failure("XCII242 FAIL step=n2")
```

Printing the goal the `n2` proof actually faced showed the type variable:

```
===XCII242 N2GOAL===

&2 pow 64 * &(bitval carry_s2) +
&((val:(?389321)word->num) (sum_s2:(?389321)word)) =
&(val (read X6 s0)) +
&(val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0))
```

`sum_s2` is `?389321 word`, not `int64`, so it is a *different* variable from
the `sum_s2 : int64` in the retained equation
`HYP goal=0 index=76 term=&2 pow 64 * &(bitval carry_s2) + &(val sum_s2) = …`.
`FIRST_X_ASSUM MATCH_ACCEPT_TAC` can never match, so `n2` fails and the guarded
close reverts.  The missing carry link the reviewer named is real, but it is not
what blocks this step: the carry value is already eliminated by `MOD_UNIQ`, and
`MADD_ADC_CARRY` (emitted since XCII.239) is in fact unused.  The `madd`-specific
carry link was not added; the observed defect was a type/fold-shape defect, and
it was fixed directly.

## 2. What changed

All inside `src/tools/emit.rs` (only `inner_padown_close` / the prologue
helpers), plus a declared diagnostic variable in `src/tools/config.rs`:

- `prologue_accumulator_close`:
  - the `n2`/`n3`/`m2`/`m3` claims and the fold witnesses write
    `val (sum_s2:int64)` / `val (sum_s3:int64)`, so the claims name the same
    `int64` variables as the retained equations;
  - the `zpost` step is `(fun th -> REWRITE_TAC[th])` instead of `ASSUME_TAC`,
    so the goal's `val (read … s16)` becomes `val (read … s0)` *before* the
    fold matches it (assuming the transport is not enough: `MATCH_MP_TAC`
    matches the conclusion first);
  - the fold is
    `MATCH_MP_TAC (ISPECL [h0; l0; Z; b2; b3; s2; s3] MADD_ACC_FOLD) THEN
    ASM_REWRITE_TAC[VAL_BOUND_64; VAL_WORD_BITVAL]`.  `MAP_EVERY EXISTS_TAC`
    after `MATCH_MP_TAC` was the wrong idiom: matching already fixes the
    conclusion's variables, and the premise-only `b2` is never instantiated;
    fully instantiating the lemma with `ISPECL` supplies it, and
    `VAL_WORD_BITVAL` discharges the `b3 = bitval(…)` premise directly.
- Diagnostic mode only (never on the committed path): `diag_step`, per-step
  `MARK`/`FAIL_TAC` tags, and phase markers in `initial`.  The env var
  `TEKMERION_MADD_PROLOGUE_UNGUARDED` is declared in `tools/config.rs`
  (`ENV_VARS` and `ALL_ENV_VARS`).
- The editor reflowed the whole file on save; it was restored from `HEAD` and
  the three regions were spliced with `.bench/xcii242/splice.py` (the final
  `git diff --stat -- src/tools/emit.rs` is **157 insertions, 34 deletions**).
  The spliced tree reproduces the captured artifact byte-for-byte (§6).

No new general lemma was added.  `MADD_ACC_FOLD` remains the local emitted
helper; `MADD_ADC_CARRY` remains emitted (pinned by `tests/xcii239_close.rs`) but
is not used by the closing chain.

## 3. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          41          58           0          26          84
Swap:            125          63          62
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.16 total=1213708964
full avg10=0.00 avg60=0.00 avg300=0.14 total=1197106406
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  134G  90% /mnt/1tb_kingston
```

Before the final capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          40          79           0           4          84
Swap:            125          60          65
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.10 total=1215491687
full avg10=0.00 avg60=0.00 avg300=0.10 total=1198857878
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  133G  90% /mnt/1tb_kingston
```

Available memory stayed far above 3× the 6 G cap throughout.

## 4. Captures (verbatim)

Command (the brief's), with `--workdir` varied:

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii242/final
```

**Capture 1 — `.bench/xcii242/diag` (first unguarded instrument; lists the
diagnostic `initial` unparenthesised, so the `THENL` arity shifted)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii242/diag/emitted.tactic bytes=445664 sha256=5dfcb2b054448d0350c64c00f6208fb5e28aa292593e9b11e069615e68a422d7
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"1d4a55c7f9a3603fad6d52a760e7ea416b1ddddad4e691e62e8989a3cf28756f","reason":"Failure(\"seqapply: Length mismatch\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=465984 rc=21 sampled_group_peak_rss_kb=139576 max_process_vmhwm_kb=134944
```

**Capture 2 — `.bench/xcii242/diag2` (same instrument, before the
parenthesisation fix)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii242/diag2/emitted.tactic bytes=446331 sha256=ec8f8f557fdb5fcf896777ee751b81a3c14c53a00bb7961f7f324725add226a7
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"a099473e2a77e53f052cdb62178c9db6ccb0bc93b876b009ec46e68309c85185","reason":"Failure(\"seqapply: Length mismatch\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=472334 rc=21 sampled_group_peak_rss_kb=143504 max_process_vmhwm_kb=138932
```

Both misses are the *instrument's* `THENL` arity, not the proof.  Localisation
then used the same sealed harness with a copied tactic (`fake_emit.sh`), each run
capped at 6 G.  Removing the close's fallback surfaced the step
(`Failure("XCII242 FAIL step=n2")`, group `510932`, peak RSS 39936 kB); after
the type/fold fix the same harness produced `Residual` at 2 with snapshot
`42a2ce9b…` / 117063 B (group `548264`, peak RSS 36472 kB).

**Capture 3 — `.bench/xcii242/final` (FINAL TREE; guard restored; accumulator
fixed)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii242/final/emitted.tactic bytes=445150 sha256=9eb4bc665d41f9b052eac7ee7056eabb96ac19a44ed4a810eaef077a32e28f1c
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"cfc3b66428075adf558a95cdf3c830fea39defd1b3483b03d22bcd2c1f0e1e25","subgoals":2,"snapshot_sha256":"42a2ce9bad18658fa478e3c5ab7d4157d05cf1d415c0577106847d06fffcc8f9","snapshot_bytes":117063,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=554163 rc=20 sampled_group_peak_rss_kb=141688 max_process_vmhwm_kb=137008
```

Internal console cap line:

```
cap.sh: group=554852 rc=0 sampled_group_peak_rss_kb=197996 max_process_vmhwm_kb=197996
```

## 5. `list-goals` (the final residual)

The snapshot is **not** XCII.238's.  The count is still 2, but goal 0 is now the
three pointer/index equalities — the accumulator and both entry bounds closed:

```
GOAL index=0 hypotheses=766 conclusion=`word_add
 (word_shl
  (if n <= val (word_add (word i) (word 1))
   then word_sub (word_add (word i) (word 1)) (word n)
   else word 0)
 3)
 (word x) =
 word_add (word x)
 (word (8 * (MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n))))) /\
 word_add
 (word_shl
  (word_sub (word i)
  (if val (word_add (word i) (word 1)) < m
   then word_add (word i) (word 1)
   else word m))
 3)
 (word y) =
 word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8)) /\
 word_sub
 (if val (word_add (word i) (word 1)) < m
  then word_add (word i) (word 1)
  else word m)
 (if n <= val (word_add (word i) (word 1))
  then word_sub (word_add (word i) (word 1)) (word n)
  else word 0) =
 word (MIN (i + 1) m - ((i + 1) - n))`
```

Goal 1 (591 hypotheses) is byte-for-byte XCII.238's zero-trip conservation.  A
count drop caused by a revert is not progress; this is the opposite — a changed
snapshot with the accumulator *closed* and a strictly smaller goal 0.

The three remaining pointer equalities are the XCII.224 `p_g0b` identities; the
emitted close does not attempt them (it only owns the accumulator and the two
bounds), and closing them is the next scoped step.  Goal 0 therefore does not
reach the expected count 1 in this change.

## 6. Validation

`cargo test --offline` — `rc=0`; 164 `test result: ok` blocks; 0
`test result: FAILED`; 0 `error[`.  The only `panicked` string in the log is the
*name* of the passing test
`hand_built_ill_typed_terms_are_refused_not_panicked`.  Log
`.bench/xcii242/cargo-test.log`.

`cargo clippy --offline --all-targets -- -D warnings` — clean:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 17.22s
cap.sh: group=756436 rc=0 sampled_group_peak_rss_kb=2488956 max_process_vmhwm_kb=826928
```

`cargo test --offline --test xcii242_prologue_link` — 3 passed;
`--test xcii239_close` — 2 passed; `--test tools_arith_derive` — the shared-close
pin still holds (the helper is named `prologue_unguarded_requested`, not
`fn madd_`).

The spliced tree reproduces the captured artifact byte-for-byte:

```
$ sha256sum .bench/xcii242/post_resplice.tactic .bench/xcii242/final/emitted.tactic
9eb4bc665d41f9b052eac7ee7056eabb96ac19a44ed4a810eaef077a32e28f1c  .bench/xcii242/post_resplice.tactic
9eb4bc665d41f9b052eac7ee7056eabb96ac19a44ed4a810eaef077a32e28f1c  .bench/xcii242/final/emitted.tactic
```

## 7. Files changed

```
 M src/tools/emit.rs                              (157 insertions, 34 deletions; spliced)
 M src/tools/config.rs                            (declares TEKMERION_MADD_PROLOGUE_UNGUARDED)
?? tests/xcii242_prologue_link.rs                 (new)
?? research/receipts/xcii242-prologue-link.md     (this file)
```

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3`, or
`.bench/s2n-bignum-bench` change.  `.bench/` artifacts are git-ignored.

## 8. Stop condition

Three real-emitter captures were run (the brief's maximum); the final one is
`Residual` at **2** with snapshot `42a2ce9b…` / 117063 B and goal 0 reduced to
the three pointer/index equalities.  The failing step is `n2`, named from the
observed residual; the fix closes the accumulator and both bounds.  Goal 1 is
untouched.  The evaluator is `not run` because the capture is not `Closed`; no
judge `OK` or `PROFILE` line is claimed.
