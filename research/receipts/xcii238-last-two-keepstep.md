# XCII.238 — the last two `madd` residuals keep their pre-state (T11.44.5)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `5f7ca4d509995884b98fa6ca850a51c7583d0df0`
- Deliverable: replace the pinned `ARM_ACCSTEPS_TAC` prologue/zero-trip
  simulations with the non-discarding accumulate stepper so the entry-ghost
  bindings, the `sum_s`/`carry_s` chain and the pre-store conservation `I(i)`
  survive; update the source-text pins to behaviour tests; re-capture and report
  exactly.
- **Result, in one line: the capture is still `Residual` at two subgoals.  The
  structural blocker is removed — the prologue and zero-trip now use
  `ARM_VACCSTEP_KEEP_TAC`, and the capture's hypotheses carry the entry-ghost
  bindings and the pre-store conservation `I(i)` all the way to `s11` — but the
  two arithmetic closes are **not** reached.  `ACCUMULATE_ARITH_TAC` retains the
  real carry equation `2^64 * bitval carry_s2 + sum_s2 = ...` but not the
  boolean link `carry_s2 <=> (2^64 <= l0 + z[i])`; the step-3 fact consequently
  carries `bitval (2^64 <= l0 + z[i])` while the step-2 fact carries
  `bitval carry_s2`, and the 192-bit accumulator identity cannot be assembled
  from the retained hypotheses.  Goal 1 has the same accumulator obstruction,
  and the store's `ASSUMPTION_STATE_UPDATE_TAC` still erases the pre-store
  `I(i)` at `s12`.  No evaluator is run (the capture is not `Closed`), and no
  judge `OK`/`PROFILE` is claimed.**

## 1. What changed (`src/tools/emit.rs`, only the prologue/zero-trip emission)

`ARM_ACCSTEPS_TAC` is `ARM_XACCSTEPS_TAC`, whose per-step tactic is
`ARM_SINGLE_STEP_TAC`; that applies `DISCARD_OLDSTATE_TAC`, erasing every
assumption that names an earlier state.  For the prologue that meant the
entry-ghost bindings (`h0`, `l0`), the `sum_s`/`carry_s` carry chain and the
pre-store outer conservation `I(i)` were all gone by `s16`.  The emitter already
inlines `ARM_VACCSTEP_KEEP_TAC` (XCII.203/XCII.221) for the inner body and exit;
this change uses it for the prologue and the zero-trip.

- **(3.1) inner initial** — the two `ARM_ACCSTEPS_TAC` runs around the decoded
  `b.ls` are replaced by `ARM_VACCSTEP_KEEP_TAC` per step.  The split distance is
  still read from the decoded `steps` (`prologue_split`); only the stepper
  changes.
- **zero-trip** — the prologue run and the taken-branch step use the
  non-discarding stepper (with `memory`, so the `z[i]` read transports to
  `s11`); the store and the post-store `mov`s use it without `memory`, so the
  whole-memory read is not rewritten over the store's sub-block write.
- **The nomination is minimal, not "all registers on every step".**  A register
  is nominated only on a step that does not write it, and no register is
  nominated on the accumulator steps until after the last write (`s4`).  This is
  the pattern the body already uses.  Nominating the written words across the
  accumulate steps leaves a stray `read Xk s4 = ...` that
  `ACCUMULATE_ARITH_TAC`'s `FIRST_X_ASSUM` picks up instead of the written-value
  equation (capture 1 below: step 4 produced a spurious `sum_s4` over the low
  word).
- **The plain `adc c, xzr, xzr` is not accumulated.**  Every source operand is
  `xzr`, so the written value is exactly the incoming carry flag; accumulating
  it matched a computed-component read (`read (rvalue ...) s4 = sum_s4` in
  capture 2).  The two `adds`/`adcs` steps keep their accumulate flags; the
  body's `adc c, c, xzr` is not plain (it reads `c`) and is untouched.

The artifact changes from `83838b1a…` / 437404 B (XCII.237) to `d1d071a3…` /
439874 B.  `src/tools/emit.rs` was restored from `HEAD` and the three regions
were spliced programmatically (the editor reflowed the whole file on save);
final `git diff --stat -- src/tools/emit.rs` is **124 insertions, 30
deletions**, seven hunks, all inside `inner_padown_close_checked`.

## 2. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          49          61           0          15          75
Swap:            125          88          36
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.33 avg300=1.00 total=1193578234
full avg10=0.00 avg60=0.31 avg300=0.94 total=1177810108
```

Immediately before capture 1:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          58          63           0           4          66
Swap:            125          84          41
$ cat /proc/pressure/memory
some avg10=1.31 avg60=1.52 avg300=0.63 total=1196159240
full avg10=1.25 avg60=1.46 avg300=0.60 total=1180331741
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  135G  90% /mnt/1tb_kingston
```

Immediately before capture 3:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          57          62           0           6          68
Swap:            125          84          40
$ cat /proc/pressure/memory
some avg10=0.01 avg60=0.58 avg300=0.77 total=1199807995
full avg10=0.01 avg60=0.57 avg300=0.76 total=1183906495
```

Available memory (66–68 G) is far above 3× the 6 G cap; disk had 135 G free.
Three capture measurements were run, at 6 G, one at a time.  (Capture 2 ran
between captures 1 and 3; a separate `free`/pressure reading was not taken
immediately before it.  The available figure did not fall below 62 G across the
window, still far above 3× the cap.)  Before the first measurement one capture
command failed to *compile* on a typo I introduced (`ASM_REWRITE_TAC()` instead
of `ASM_REWRITE_TAC[]`); it produced no measurement and was fixed before capture
1.  Its cap lines are recorded in §3 for completeness.

## 3. Captures (verbatim)

Command (the brief's), workdir varied:

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir <wd>
```

**Pre-capture compile failure (no measurement) — `.bench/xcii238/final`**

```
COMPILE FAILED
...
File "capture.ml", line 8190, characters 5179-5181:
...
Error: This variant expression is expected to have type Hol_lib.thm list
       There is no constructor () within type list
cap.sh: group=150611 rc=2 sampled_group_peak_rss_kb=75188 max_process_vmhwm_kb=75188
cap.sh: group=150439 rc=1 sampled_group_peak_rss_kb=142920 max_process_vmhwm_kb=139212
```

The cause was the literal `ASM_REWRITE_TAC()`; it was corrected to
`ASM_REWRITE_TAC[]` and the command was re-run.

**Capture 1 — `.bench/xcii238/final` (over-nominating stepper)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii238/final/emitted.tactic bytes=439980 sha256=8507e8ee9f7fb6aad28678c8ddaa786a53d264b9a5cbc622711eca80bf6b0157
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"bed58c102a5ed1b19917fe9739d4b596e1136e421fcf092ea21d2ebe932ca8cc","subgoals":2,"snapshot_sha256":"291dad1c90f01a05a5cd46823bfb41c4344f3b86f56b9833897df7bb57c184dd","snapshot_bytes":124101,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=156702 rc=20 sampled_group_peak_rss_kb=135516 max_process_vmhwm_kb=131680
```

**Capture 2 — `.bench/xcii238/final2` (restricted nomination)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii238/final2/emitted.tactic bytes=439872 sha256=ea67a736c0325931f4fb1baad313731831e66a49be8de88f3c5a144fd9f926f6
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"e63b100165de07e4d3f5e396eefe5b6efca8c141bf17664f0c62bcdcceb9b530","subgoals":2,"snapshot_sha256":"0681a3a89abe9525c850d6399d5adf1ca2b236e071cbfbad41c33623e56dfbd7","snapshot_bytes":122453,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=173576 rc=20 sampled_group_peak_rss_kb=141840 max_process_vmhwm_kb=137944
```

**Capture 3 — `.bench/xcii238/final3` (FINAL TREE; plain `adc` not accumulated)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii238/final3/emitted.tactic bytes=439874 sha256=d1d071a322c47114db3e97971c7d018ef2ef48a4d122b52a73b842c724079d05
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"384feb3b0dd25d3aba5e27aee6725a5bcb1b979faea450423ab2de312c3e4b0f","subgoals":2,"snapshot_sha256":"035e110c91a72b6b43dd352085d597795e57ddda139c7abb5821a2ee85e58b94","snapshot_bytes":117402,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=182592 rc=20 sampled_group_peak_rss_kb=144564 max_process_vmhwm_kb=140904
```

`=== capture exit rc=0 ===` and no `===TACTIC EXCEPTION===` appears in
`.bench/xcii238/final3/emitted.console`.  `rc=20` is the residual exit code.
The capture's own internal cap line (from the console) is:

```
cap.sh: group=183422 rc=0 sampled_group_peak_rss_kb=195216 max_process_vmhwm_kb=195440
```

The final tree's `emit` reproduces the captured artifact byte-for-byte:

```
$ sha256sum .bench/xcii238/check3.tactic .bench/xcii238/final3/emitted.tactic
d1d071a322c47114db3e97971c7d018ef2ef48a4d122b52a73b842c724079d05  .bench/xcii238/check3.tactic
d1d071a322c47114db3e97971c7d018ef2ef48a4d122b52a73b842c724079d05  .bench/xcii238/final3/emitted.tactic
```

## 4. `list-goals` (`.bench/xcii238/final3/list-goals.txt`), verbatim heads

```
GOALS 2
GOAL index=0 hypotheses=766 conclusion=val sum_s2 + 2 EXP 64 * val sum_s3 + 2 EXP (2 * 64) * val (word (bitval (2 EXP 64 <= h0 + bitval (2 EXP 64 <= l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0))))) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s16) /\ h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ word_add (word_shl (if n <= val (word_add (word i) (word 1)) then word_sub (word_add (word i) (word 1)) (word n) else word 0) 3) (word x) = word_add (word x) (word (8 * (MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n))))) /\ word_add (word_shl (word_sub (word i) (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1) else word m)) 3) (word y) = word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8)) /\ word_sub (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1) else word m) (if n <= val (word_add (word i) (word 1)) then word_sub (word_add (word i) (word 1)) (word n) else word 0) = word (MIN (i + 1) m - ((i + 1) - n))
GOAL index=1 hypotheses=591 conclusion=2 EXP (64 * (i + 1)) * (2 EXP 64 * val (word (bitval (2 EXP 64 <= h0 + bitval (2 EXP 64 <= l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0))))) + val (word_or (word 0) sum_s3)) + read (memory :> bytes (word z,8 * p)) s15 = c + nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15)))
```

Compared with XCII.237 (artifact `83838b1a…` / 437404 B, snapshot `ee306f24…`
/ 10734 B), the count is unchanged at 2, but the residual now carries the
retained facts (the snapshot grows to 117402 B).  The full 1358-line file with
every hypothesis is at `.bench/xcii238/final3/list-goals.txt`.

## 5. Goal 0 — the prologue accumulator (status: **facts retained; not closable as retained**)

The prologue residual now contains the facts XCII.237 said were erased:

```
HYP goal=0 index=32 term=val (read X7 s0) = h0
HYP goal=0 index=33 term=val (read X6 s0) = l0
HYP goal=0 index=76 term=&2 pow 64 * &(bitval carry_s2) + &(val sum_s2) = &(val (read X6 s0)) + &(val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0))
HYP goal=0 index=100 term=&2 pow 64 * &(bitval carry_s3) + &(val sum_s3) = &(val (read X7 s0)) + &(bitval (2 EXP 64 <= l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0)))
HYP goal=0 index=124 term=read X8 s4 = word (0 + bitval (2 EXP 64 <= h0 + 0 + bitval (2 EXP 64 <= l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0))))
```

The three pointer/index equalities and the two bounds are now ordinary: the
entry-ghost bindings `val (read X6 s0) = l0` and `val (read X7 s0) = h0` are
present, so the bounds follow from `VAL_BOUND`; the three pointer equalities are
the closed word identities XCII.224's probe `p_g0b` decided with
`CONV_TAC WORD_RULE` (not re-run in this capture).  The accumulator conjunct is
the remaining leaf, and it is **not** derivable from these hypotheses:

- The step-2 fact uses `bitval carry_s2`; the step-3 fact uses
  `bitval (2 EXP 64 <= l0 + z)` for that same incoming carry.  They are the same
  bit, but `ACCUMULATE_ARITH_TAC` retains only the real equation, not the
  boolean equivalence `carry_s2 <=> (2 EXP 64 <= l0 + z)`.  The chain therefore
  has no syntactic bridge between the two spellings, and `REAL_RING` cannot
  treat them as equal.
- A previous attempt to close the chain with `ARM_ACCSTEPS_TAC` (XCII.237's
  route) failed for the earlier reason (facts discarded); this change removes
  that reason but exposes the flag-link reason.  Closing the accumulator now
  needs either the boolean link retained by the accumulate or an explicit
  re-instantiation of `pth_add` from the retained step-2 written-value equation
  to recover it.  That is a separate, well-scoped next step, not claimed here.

## 6. Goal 1 — the zero-trip conservation (status: **`I(i)` survives to `s11`; the store still erases it**)

The keep-step does what XCII.237 asked: the pre-store conservation is now a
hypothesis up to the store.

```
HYP goal=1 index=391 term=2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + read (memory :> bytes (word z,8 * p)) s11 = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s11) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s11)))
```

There is no `I(i)` at `s12` (the store step): `ASSUMPTION_STATE_UPDATE_TAC`
cannot update the whole-array read over the sub-block write, so it erases the
hypothesis.  This is the same mechanism XCII.167/XCII.169 recorded.  Goal 1's
carried pair is now `sum_s3` / `bitval …` (the `mov x6,x7` / `mov x7,x8` are
folded), and the pass equation is exactly goal 0's accumulator identity at
`s11`.  Consequently goal 1 inherits the goal-0 obstruction (§5): the flag-link
is missing.  In addition, the post-store decomposition
`Z(s11) = 2^(64 i) * z_old + rest` must cross the store; the exit's
`ABBREV_TAC Rghost` ghost (which survives because the complement excludes the
stored limb) is the mechanism, but wiring it for the zero-trip pass is not done
here.

## 7. Tests (source-text pins → behaviour)

- `tests/xcii224_ensures.rs` — the literal `ARM_ACCSTEPS_TAC`, `(1--10)`,
  `(11--16)`, `(11--15)` pins are removed.  The tests now assert:
  - the split distance equals the decoded branch distance, computed from
    `madd_slice()` (the step before the branch is `s{pre}`, the step after is
    not run);
  - the branch is asserted in its expanded machine form (the `csel`/`subs`
    operands and the pure bridge `MADD_LS_PURE` identity);
  - the zero-trip path is simulated, the store is isolated, and the
    taken-branch condition is the negated machine condition;
  - the prologue and zero-trip use `ARM_VACCSTEP_KEEP_TAC` (not
    `ARM_ACCSTEPS_TAC`), keep the entry carried words, keep `memory`, skip the
    plain `adc`, and keep the carried words after the last accumulator write.
  The test's body decomposition carries the real rebased accumulate set
  (`[2;3;4]` for the prologue) so the accumulate path is exercised.
- `tests/xcii237_last_two.rs` — the `REWRITE_TAC[GSYM VAL_EQ]` and the exact
  `TRY (REWRITE_TAC[GSYM EXP_MULT] THEN MATCH_MP_TAC CONSERV_ZERO)` strings are
  replaced by the properties they encode: the `word_add` conjunct is reduced to
  `val ((word (i + 1)):int64) = i + 1`, the postcondition is split, and the
  certificate-ledger chain is consulted and guarded.
- `tests/xcii238_last_two_keepstep.rs` (new) — pins the keep-step behaviour,
  the store isolation, the strict-accumulator unguarded step
  (`TEKMERION_STRICT_ACC=1` emits `{body_step};`, the default `TRY ({body_step});`),
  and the recorded capture: `Residual` at **2**, evaluator **not run**.

## 8. Validation

`cargo test --offline` — `rc=0`; 162 `test result: ok` blocks; 0
`test result: FAILED`; no `panicked`, no `error[`.  Log
`.bench/xcii238/cargo-test.log`.  The focused run of the affected binaries:

```
     Running tests/xcii223_identity.rs (target/debug/deps/xcii223_identity-7922004511931956)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/xcii224_ensures.rs (target/debug/deps/xcii224_ensures-bc4d75326a467bf6)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/xcii237_last_two.rs (target/debug/deps/xcii237_last_two-b5631f80ff29517c)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/xcii238_last_two_keepstep.rs (target/debug/deps/xcii238_last_two_keepstep-9a372a7100b39a11)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`cargo clippy --offline --all-targets -- -D warnings` — clean:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.86s
cap.sh: group=260167 rc=0 sampled_group_peak_rss_kb=2028268 max_process_vmhwm_kb=726472
```

The final tree's `emit` reproduces the captured artifact byte-for-byte
(`d1d071a3…` / 439874 B, §3).

## 9. Files changed

```
 M src/tools/emit.rs                          (124 insertions, 30 deletions; 7 hunks, spliced)
 M tests/xcii223_identity.rs                  (the body-only negative nomination check)
 M tests/xcii224_ensures.rs                   (source-text pins → behaviour)
 M tests/xcii237_last_two.rs                  (tactic-string pins → properties)
?? tests/xcii238_last_two_keepstep.rs         (new)
?? research/receipts/xcii238-last-two-keepstep.md (this file)
```

`tests/xcii223_identity.rs` is the "other test" deliverable 1 names: its
`!text.contains("\"s5\" [`memory`; `X6`")` was a whole-tactic check that the
prologue's legitimate `s5` nomination (the prologue does not write `X6` there)
now trips.  The check is scoped to the body's accumulate steps (`true`), where
the property — the written step does not nominate the written register — still
holds.

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3`, or
`.bench/s2n-bignum-bench` change.  `.bench/` artifacts are git-ignored.

## 10. Stop condition

Three capture measurements were run (the brief allows at most three); the
pre-capture compile failure produced no measurement.  Exact residual goals: the
two in §4, at **2** subgoals, artifact `d1d071a3…` / 439874 B, snapshot
`035e110c…` / 117402 B.  Goal 0's bounds and pointer/index conjuncts are now
derivable; its accumulator is blocked on the missing accumulate flag link.
Goal 1's `I(i)` survives to `s11`; the store erases it at `s12`, and its
conservation needs the same accumulator identity plus the zero-trip remainder
ghost.  No judge `OK` or `PROFILE` line is claimed; the evaluator was not run
because the capture is not `Closed`.  The evaluator is `not run`.
