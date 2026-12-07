# XCII.243 — the `madd` prologue pointer/index equalities (T11.45.2)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `164d924` (XCII.242: the prologue accumulator closes)
- Deliverable: close the three pointer/index equalities that XCII.242 left as
  goal 0, emit them as observable steps, capture (6 G, at most twice), and run
  the evaluator only if the capture is `Closed`.
- **Result, in one line: goal 0 closes.  The final capture is `Residual` at
  `1` subgoal (goal 1 only), snapshot `4ab45cda…` / 52805 B.  The evaluator is
  `not run` because the capture is not `Closed`.**

## 1. What blocked it, and why

XCII.239's probe already showed that a raw `CONV_TAC WORD_RULE` cannot decide
the three identities: the `csel` `if` forms and `MIN` are opaque to it, and a
re-run of `.bench/xcii239/probe/ptr_probe3.exe` fails on

```
G3 WORD_RULE fail: Failure("WORD_RULE `word_sub (word (MIN (i + 1) m)) (word ((i + 1) - n)) =
word (MIN (i + 1) m - ((i + 1) - n))`: MATCH_MP_TAC: No match")
```

because `word_sub` is a *modular* subtraction: `WORD_RULE` cannot know
`(i+1)-n <= MIN (i+1) m` from the goal alone.

The close therefore rewrites each `if` to its natural value with the inline
lemmas XCII.224 already emits (`MADD_VAL_CSEL_MIN`, `MADD_VAL_CSEL_SUB`), then
decides each surviving identity in the word ring.  The tactics were developed
and confirmed in a standalone arm probe (`.bench/xcii243/probe/ptr.ml`), which
reports:

```
=== E3 OK ===
=== E1 OK ===
=== E2 OK ===
```

## 2. The close (in `src/tools/emit.rs`)

Added `prologue_pointer_close`, appended after the guarded accumulator/bound
split of the `(3.1)` inner-initial premise (not wrapped in that same `TRY`).
It emits three consecutive `CONJ_TAC` branches, one per equality, in the
residual's order:

1. **`X14`** — `word_add (word_shl B 3) (word x) = word_add (word x) (word (8*A))`.
   Rewrite `MIN - (MIN - A) = A`, then `WORD_SHL_WORD` (`2^3 = 8`) and
   `WORD_RULE`.
2. **`X15`** — `word_add (word_shl (word_sub (word i) A) 3) (word y) = …`.
   Read `word_sub (word i) (word MN)` as `word (i + (2^64 - MN))` via
   `VAL_WORD_SUB`/`VAL_WORD_EQ`; `WORD_SHL_WORD`; drop the single `+7*2^64`
   offset with `MOD_EQ`; `WORD_RULE`.
3. **`X10`** — `word_sub A B = word (MN - A)`.  Substitute the `if` forms to
   `word (MN)`/`word (AB)`, then `GEN_REWRITE_TAC RAND_CONV [WORD_SUB]` with the
   `AB <= MN` fact.

Each branch first asserts the exact `val` facts it needs (guarded
`SUBGOAL_THEN … ASSUME_TAC` steps) and the bounded arithmetic facts
(`i < 2^64`, `MN < 2^64`, `MN <= i+1`, `AB < 2^64`, `AB <= MN`).  In diagnostic
mode each branch is `diag_step`-tagged (`pointer_x14`, `pointer_x15`,
`pointer_x10`), so a failure names itself.

No new general lemma was added: the close reuses `MADD_VAL_CSEL_MIN`,
`MADD_VAL_CSEL_SUB`, and library lemmas (`VAL_WORD_SUB`, `VAL_WORD_EQ`,
`WORD_SHL_WORD`, `WORD_SUB`, `MOD_EQ`, `WORD_RULE`).

## 3. The memory defect the first capture exposed (and the fix)

The first capture aborted:

```
=== capture exit rc=134 ===
CAPTURE_OUTCOME={"outcome":"ProcessFailed","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"88629e879c8e070bd141e01d4f9362ae0ce8cb43ecd449df19cd159d2ffd56e1","reason":"capture exited 134"}
EMITTED_SUBGOALS=unknown reason=the capture process failed (ProcessFailed)
cap.sh: group=878451 rc=22 sampled_group_peak_rss_kb=150052 max_process_vmhwm_kb=185176
```

with the inner cap line and console tail:

```
Fatal error: allocation failure during minor GC
cap.sh: group=879285 rc=134 sampled_group_peak_rss_kb=6025636 max_process_vmhwm_kb=6025636
```

The cause was `ASM_ARITH_TAC` in the new bound steps.  It is
`REPEAT(FIRST_X_ASSUM(MP_TAC …)) THEN ARITH_TAC`, i.e. it discharges *every*
hypothesis into the goal; in the prologue residual that is 766 hypotheses
(including the nested `nsum` terms), which exhausted the 6 G cap.  The two uses
were replaced with bounded arithmetic that `UNDISCH_TAC`s only the specific
facts:

```
REWRITE_TAC[MIN] THEN COND_CASES_TAC THENL
  [ UNDISCH_TAC `i < p` THEN UNDISCH_TAC `p < 2 EXP 64` THEN ARITH_TAC
  ; UNDISCH_TAC `m < 2 EXP 64` THEN ARITH_TAC ]
```

The other 82 `ASM_ARITH_TAC` occurrences in the emitted tactic are pre-existing
close routines in contexts with few hypotheses and were not touched.

The revised tactic was first run through a localisation harness with the same
sealed compile/run path and the same 6 G cap (no emitter, so it is not one of
the two brief captures).  It completed at 202 MB:

```
$ target/debug/capture_outcome list-goals --transcript .bench/xcii243/localise/emitted.console
GOALS 1
```

## 4. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          38          70           0          16          86
Swap:            125          62          62
$ cat /proc/pressure/memory
some avg10=0.59 avg60=1.90 avg300=1.28 total=1226270321
full avg10=0.54 avg60=1.81 avg300=1.21 total=1209145549
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  133G  90% /mnt/1tb_kingston
```

Immediately before the final capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          34          77           0          14          90
Swap:            125          68          56
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.09 avg300=0.80 total=1240395948
full avg10=0.00 avg60=0.08 avg300=0.78 total=1223016454
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  133G  90% /mnt/1tb_kingston
```

Available memory stayed far above 3× the 6 G cap throughout.

## 5. Captures (verbatim)

Command (the brief's):

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii243/final
```

**Capture 1 — `.bench/xcii243/final` (preserved in `.bench/xcii243/final-oom`;
`ASM_ARITH_TAC` exhausted the 6 G cap).**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii243/final/emitted.tactic bytes=453831 sha256=069121283baf790dbfda853c2759d72dc5d7bae408ca7d5a6ad7d357c704b6a1
CAPTURE_OUTCOME={"outcome":"ProcessFailed","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"88629e879c8e070bd141e01d4f9362ae0ce8cb43ecd449df19cd159d2ffd56e1","reason":"capture exited 134"}
EMITTED_SUBGOALS=unknown reason=the capture process failed (ProcessFailed)
cap.sh: group=878451 rc=22 sampled_group_peak_rss_kb=150052 max_process_vmhwm_kb=185176
```

**Capture 2 — `.bench/xcii243/final` (FINAL TREE; bounded arithmetic).**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii243/final/emitted.tactic bytes=454179 sha256=f289b99f2a3c5ff38e5f34444fc63b2c9e0fe76ed93c3a3f0d81b5331782a403
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"d6ee5d92feb39fd310b0c125f1e2519badf587ca2bbddb13eb33c9407352fb6c","subgoals":1,"snapshot_sha256":"4ab45cda0b33852d94cea1ee1d90917554f8c41eadf03d36a871d16c73b8ee4b","snapshot_bytes":52805,"verified_close":false}
EMITTED_SUBGOALS=1
cap.sh: group=892218 rc=20 sampled_group_peak_rss_kb=143372 max_process_vmhwm_kb=138624
```

Internal console cap line:

```
cap.sh: group=892918 rc=0 sampled_group_peak_rss_kb=202680 max_process_vmhwm_kb=202680
```

The current emitter reproduces the captured artifact byte-for-byte:

```
$ sha256sum .bench/xcii243/check/emitted2.tactic .bench/xcii243/final/emitted.tactic
f289b99f2a3c5ff38e5f34444fc63b2c9e0fe76ed93c3a3f0d81b5331782a403  .bench/xcii243/check/emitted2.tactic
f289b99f2a3c5ff38e5f34444fc63b2c9e0fe76ed93c3a3f0d81b5331782a403  .bench/xcii243/final/emitted.tactic
```

## 6. `list-goals` (the final residual), verbatim

```
GOALS 1
GOAL index=0 hypotheses=591 conclusion=2 EXP (64 * (i + 1)) * (2 EXP 64 * val (word (bitval (2 EXP 64 <= h0 + bitval (2 EXP 64 <= l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0))))) + val (word_or (word 0) sum_s3)) + read (memory :> bytes (word z,8 * p)) s15 = c + nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15)))
```

Goal 0 — the three pointer/index equalities (XCII.242's residual) — is gone.
The only remaining goal is goal 1, the zero-trip conservation (591
hypotheses), byte-for-byte the goal XCII.242 recorded.  The count drop is a
*closed* goal 0, not a revert: the snapshot changed from XCII.242's
`42a2ce9b…` / 117063 B to `4ab45cda…` / 52805 B.

## 7. Validation

`cargo test --offline` — `rc=0`; 165 `test result: ok` blocks; 0
`test result: FAILED`; 0 `error[`.  The only `panicked` string in the log is the
*name* of the passing test `hand_built_ill_typed_terms_are_refused_not_panicked`.
Log `.bench/xcii243/cargo-test-spliced.log`.

```
cap.sh: group=932579 rc=0 sampled_group_peak_rss_kb=9425944 max_process_vmhwm_kb=2872380
```

`cargo clippy --offline --all-targets -- -D warnings` — clean:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 16.73s
cap.sh: group=974432 rc=0 sampled_group_peak_rss_kb=1897288 max_process_vmhwm_kb=815456
```

The editor reflowed `src/tools/emit.rs` on save (1046/607 diff); it was restored
from `HEAD` and the two regions were spliced with `.bench/xcii243/splice.py`
(final `git diff --numstat` is `137 2`).  The spliced tree reproduces the
captured artifact byte-for-byte:

```
$ sha256sum .bench/xcii243/check/post_splice.tactic .bench/xcii243/final/emitted.tactic
f289b99f2a3c5ff38e5f34444fc63b2c9e0fe76ed93c3a3f0d81b5331782a403  .bench/xcii243/check/post_splice.tactic
f289b99f2a3c5ff38e5f34444fc63b2c9e0fe76ed93c3a3f0d81b5331782a403  .bench/xcii243/final/emitted.tactic
```

New test `tests/xcii243_pointers.rs` pins the pointer close (the csel bridges,
`VAL_WORD_SUB`, `WORD_SHL_WORD`, `MOD_EQ`, the absence of the all-hypothesis
`ASM_ARITH_TAC`, the diagnostic step tags) and the recorded final count
(`"subgoals":1`, snapshot `4ab45cda…` / 52805 B, `EMITTED_SUBGOALS=1`).

`tests/tools_arith_derive.rs::the_emit_path_uses_the_shared_close` forbids any
`fn madd_` in `src/tools/emit.rs`; the helper is therefore named
`prologue_pointer_close` (it is generic over the `KernelPlan`).

## 8. Files changed

```
 M src/tools/emit.rs                        (137 insertions, 2 deletions; spliced)
?? tests/xcii243_pointers.rs                (new)
?? research/receipts/xcii243-pointers.md    (this file)
```

No `src/tools/arith_derive/*`, `src/tools/config.rs`, `src/bin/capture_outcome.rs`,
`coverage.csv`, `TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3`, or
`.bench/s2n-bignum-bench` change.  `.bench/` artifacts are git-ignored.

## 9. Stop condition

Two real-emitter captures were run (the brief's maximum); the first aborted at
the 6 G cap because of the all-hypothesis `ASM_ARITH_TAC`, the second is
`Residual` at **1** subgoal with snapshot `4ab45cda…` / 52805 B.  Goal 0 closes;
only goal 1 remains.  The evaluator is `not run` because the capture is not
`Closed`; no judge `OK` or `PROFILE` line is claimed.
