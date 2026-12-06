# XCII.222 — the `madd` accumulator's bounds close; the `c1 + c3 − c5` algebra is the residual (T11.42.5)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Deliverable: close goal 0 on the reindexed `s1` equality using the solver's
  `(1, 1, −1)` order, then re-capture at 6 G; if goal 0 closes, spend the second
  capture on the two `ensures`.
- **Result, in one line: goal 0 is *not* closed and the count stays 3.  The
  accumulator's two bound conjuncts now close from the library — `A < 2^192`
  from the 64-bit limb bounds, and `RHS < 2^192` from `NSUM_BOUND` composed by
  `LET_TRANS` with `ACC_BOUND_3WORD`'s window — and `integer z` closes, so the
  267-hypothesis `exists n' z …` obligation is reduced to the single algebraic
  congruence `integer((A − R) / 2^192 + 0)`.  `ACC_BOUND_3WORD`'s `nsum` bound
  shape *is* reached and consumed (contrary to XCII.221's report); the remaining
  gap is the exact real identity `A − R = −2^192 · bitval carry_s7` (the
  partial-sum append split, the product identity, and the carry telescoping).
  The count did not drop; the content advanced (snapshot `871671b1` → `57042711`,
  goal 0 from the full existential to the congruence).**

## 1. What changed (`src/tools/emit.rs`, `inner_padown_close` only)

The rendered `body_accumulator` for the madd body is replaced.  The change is
51 insertions / 1 deletion; the editor's whole-file reflow was reverted first
(`git checkout -- src/tools/emit.rs`) and the single `let body_accumulator = …`
line was spliced programmatically, so no other byte of `emit.rs` moved:

```
$ git --no-pager diff --stat
 src/tools/emit.rs | 52 +++++++++++++++++++++++++++++++++++++++++++++++++++-
 1 file changed, 51 insertions(+), 1 deletion(-)
```

The new tactic keeps the previous pinned prefix
`TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD]` (a no-op on the
pre-congruence equality) and continues:

- `REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN EXISTS_TAC `192` THEN EXISTS_TAC `&0``;
- **A bound**: one `ARITH_RULE` instance over `val s5, val s6, val s7 < 2^64`
  (`VAL_BOUND_64`);
- **RHS bound**: `LET_TRANS` between `S <= N·(2^64−1)^2` (`NSUM_BOUND` on the
  goal's own `nsum`, with `FINITE_NUMSEG_LT`, `EXP_2`, `CARD_NUMSEG_LT`, and a
  right-assoc `ARITH_RULE` split) and `ACC_BOUND_3WORD`'s second conjunct
  `C + z + N·(2^64−1)^2 < 2^192`, instantiated through a local tautology
  (`(p ==> q ∧ r) ==> (p ==> r)`) so the lemma is used as proved;
- `integer (&0)` by `INTEGER_CLOSED`; the algebraic congruence is left as the
  observable `ALL_TAC` residual.

The whole attempt is wrapped in `TRY`, so a variant that does not present these
names keeps its previous equality rather than reverting the body.

## 2. Which ingredient closed, and which failed

| piece | lemma / vehicle | status in the capture |
|---|---|---|
| `A < 2^192` | `VAL_BOUND_64` ×3, one `ARITH_RULE` | **closed** |
| `RHS < 2^192`, `S <= N·(2^64−1)^2` | `NSUM_BOUND`, `CARD_NUMSEG_LT`, `EXP_2`, `LE_MULT2` | **closed** |
| `RHS < 2^192`, `C + z + N·(2^64−1)^2 < 2^192` | `ACC_BOUND_3WORD` (2nd conjunct) | **closed / reached** |
| `integer z` (`z = 0`) | `INTEGER_CLOSED` | **closed** |
| `A − R = −2^192·bitval carry_s7` (partial-sum split, product identity, carry telescoping) | — | **open** (the residual) |
| congruence `integer((A − R)/2^192 + 0)` | follows from the identity above | **open** |

`ACC_BOUND_3WORD`'s shape *is* reachable on this residual: the right-hand side
`B·h0 + l0 + z[i] + nsum{…}` is re-associated (`ADD_ASSOC`) into
`C + (z + N·(2^64−1)^2)` with `C = B·h0 + l0`, `z = val z[i]`, and the three
premises (`C <= 2^128−1`, `z <= 2^64−1`, `N <= 2^64−1`) close from
`h0,l0 < 2^64`, `VAL_BOUND_64`, and `N <= m < 2^64`.  So the XCII.221 statement
"the `nsum` bound induction is not in the emitted library" is superseded:
`NSUM_BOUND` (HOL Light's `iterate`) supplies it, applied directly to the goal's
sum so the summand is never restated.

## 3. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          80           0          20         100
Swap:            125          36          88
$ cat /proc/pressure/memory
some avg10=0.09 avg60=0.15 avg300=0.14 total=1108706428
full avg10=0.09 avg60=0.15 avg300=0.13 total=1097501152
```

Immediately before the first capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          26          93           0           6          99
Swap:            125          36          89
$ cat /proc/pressure/memory
some avg10=0.71 avg60=0.20 avg300=0.04 total=1108936803
full avg10=0.71 avg60=0.20 avg300=0.04 total=1097724361
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  148G  89% /mnt/1tb_kingston
```

Available memory (~99 G) is far above 3× the 6 G cap; disk had 148 G free.  Every
run went through `tools/cap.sh`, one at a time.  All probes are under
`.bench/xcii222/probe/` (git-ignored).

## 4. Captures (two, 6 G, one at a time)

Both use the brief's command:

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii222/final
```

**Capture 1** (before the pinned prefix was re-added; `z = 0`), verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii222/final/emitted.tactic bytes=421040 sha256=819b2cefa06a4a19995114a41830e5b7668903eae1c656da61fe09925675f567
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"9062b9015caeca4d7dc145024a2ebcf9d690badfc43e85b5a2c95d380fafeaa7","subgoals":3,"snapshot_sha256":"570427115274af26dca0ef5b22dae388f4cc4cf68dd761b46407d36fc4b8d522","snapshot_bytes":34676,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=2637848 rc=20 sampled_group_peak_rss_kb=191908 max_process_vmhwm_kb=186848
```

**Capture 2** (final tree: pinned prefix retained; `z = 0`), verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii222/final/emitted.tactic bytes=421091 sha256=8375d38cfa7ff9fdd6072719dcd928ca3e0c0ac867407d35258e27ec024f8acc
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"3e9c333e820167f1faab00152d4a0bae894abf246ef9ccf2210b9b3e5f5efd6c","subgoals":3,"snapshot_sha256":"570427115274af26dca0ef5b22dae388f4cc4cf68dd761b46407d36fc4b8d522","snapshot_bytes":34676,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=2646202 rc=20 sampled_group_peak_rss_kb=142596 max_process_vmhwm_kb=137836
```

`rc=20` is the residual exit code; neither cap fired (`max_process_vmhwm_kb`
well under 6 G).  Both captures report the same `snapshot_sha256`
(`57042711…`, 34676 B), so the pinned prefix is exactly a no-op on the result.
Because goal 0 did **not** close, the second capture is the final-state
re-capture, **not** an `ensures` attempt: the `ensures` were deliberately not
spent.

Rebuild check that the final (restored + spliced) source emits the captured
artifact:

```
$ sha256sum .bench/xcii222/probe/recheck.tactic .bench/xcii222/final/emitted.tactic
8375d38cfa7ff9fdd6072719dcd928ca3e0c0ac867407d35258e27ec024f8acc  .bench/xcii222/probe/recheck.tactic
8375d38cfa7ff9fdd6072719dcd928ca3e0c0ac867407d35258e27ec024f8acc  .bench/xcii222/final/emitted.tactic
```

## 5. `list-goals` (`.bench/xcii222/final/list-goals.txt`)

Verbatim headers:

```
GOALS 3
GOAL index=0 hypotheses=267 conclusion=integer (((&(val sum_s5) + &18446744073709551616 * &(val sum_s6) + &340282366920938463463374607431768211456 * &(val sum_s7)) - (&18446744073709551616 * &h0 + &l0 + &(val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + &(nsum {j | &j < &(MIN (i + 1) m - ((i + 1) - n) - i')} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s1))))) / &2 pow 192 + &0)
GOAL index=1 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read X0 s = word p /\ …
GOAL index=2 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read X0 s = word p /\ …
```

Goal 0 is now **only** the algebraic congruence; the two bound conjuncts and
`integer z` are gone.  The pre-state `s1` reads and the XCII.221
memory-preservation hypotheses are retained (267 hypotheses, e.g. index 249
`read memory s8 = read memory s1`).  The count is **3 before and 3 after** —
this is a content advance verified by `list-goals`, not a count win.  Goal 0 did
not close, so no `2`-subgoal claim is made.

## 6. Why the remaining congruence was not closed

The residual `integer((A − R)/2^192 + 0)` needs the real identity
`A − R = −2^192 · bitval carry_s7`, from the three retained structures in the
solver's `(1, 1, −1)` order (`tests/xcii220_accumulator.rs` still pins that
certificate).  That identity is the algebra the brief names:

1. **Partial-sum split** `nsum{j < N} f = nsum{j < N−1} f + f(N−1)` at the body
   index (`NSUM_APPEND_ONE`), after `N = SUC (N−1)` from `i' + 1 <= N`;
2. **Appended term = loaded product** `f(N−1) = mullo + 2^64·mulhi` (the
   retained `mullo`/`mulhi` facts, with the `s1 → s0` x-read transport);
3. **Carry telescoping** `val s5 + 2^64·val s6 + 2^128·val s7 + 2^192·q7 =
   B·h0 + l0 + z[i] + S` from `c1` and the three carry transitions.

These three steps involve the register-stability facts
`read X6 s4 = read X6 s1`, `read X7 s5 = read X7 s1`, `read X8 s6 = read X8 s1`,
which the current body stepper (`ARM_VACCSTEP_KEEP_TAC … [`memory`]`) does not
nominate.  Assembling them needs both a stepper change (nominating `X6/X7/X8`,
as the XCII.221 probe did) and the real-arithmetic assembly; it was not
completed within this task's capture budget.  The bounds were closed first
because they are independent of those facts.

This is reported as an open obligation, not papered over: the accumulator
congruence is the observable residual and the count is stated plainly.

## 7. Validation (actual output, final tree)

- `cargo test --offline` — `rc=0`; 149 `test result: ok` lines; no `FAILED`, no
  `error[`.  Log `.bench/xcii222/cargo-test.log`.
- `cargo clippy --offline --all-targets -- -D warnings` — `rc=0`,
  `Finished … in 6.11s`.  Log `.bench/xcii222/cargo-clippy.log`.
- `cargo test --offline --test xcii222_accumulator_algebra` — 4 passed; 0
  failed.

`tests/xcii222_accumulator_algebra.rs` pins the new emission: the congruence is
opened at 192 with witness `0`; the A bound uses `VAL_BOUND_64`; the RHS bound
reaches `NSUM_BOUND` and `ACC_BOUND_3WORD` through `LET_TRANS`; `integer z`
closes by `INTEGER_CLOSED` and the algebra stays the residual; the pinned
prefix is retained.

## 8. Files changed

```
 M src/tools/emit.rs                        (51 insertions, 1 deletion: the rendered body_accumulator)
?? tests/xcii222_accumulator_algebra.rs    (new)
?? research/receipts/xcii222-accumulator-algebra.md (this file)
```

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3`, or
`.bench/s2n-bignum-bench` change.  `.bench/` artifacts are git-ignored.

## 9. Stop condition

Stopped after the second (final) capture.  Exact goals: the three in §5 —
goal 0 the algebraic congruence `integer((A − R)/2^192 + 0)` on the reindexed
`s1` equality with the bounds discharged, and goals 1/2 the two inner
`ensures`.  Goal 0 is **not** closed (count 3, not 2); the `ensures` were not
attempted.  The named next piece is the `c1 + c3 − c5` real algebra (append
split + product identity + carry telescoping), which also needs the
`X6/X7/X8` register-stability facts in the body stepper.

---

## 10. Append-only correction (XCII.232, T11.43.6 / T11.43.0.1)

Nothing above is edited.  This note records that the **XCII.222 commit message**
(commit `863b496939292453bfdc0a11be88f5317cee2b7a`) cites artifact `418899 B`
and snapshot `36195 B`, while the artifacts on disk and this receipt's §4 say
`421091 B` and `34676 B`.  The commit message's SHA-256 digests are correct;
only the byte counts disagree.

Actual files and decisive reproduction (run XCII.232, 2026-12-06):

```
$ stat -c '%s %n' .bench/xcii222/final/emitted.tactic
421091 .bench/xcii222/final/emitted.tactic
$ sha256sum .bench/xcii222/final/emitted.tactic
8375d38cfa7ff9fdd6072719dcd928ca3e0c0ac867407d35258e27ec024f8acc  .bench/xcii222/final/emitted.tactic
$ target/debug/capture_outcome classify --transcript .bench/xcii222/final/emitted.console \
    --exit-code 0 --problem 3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd \
    --attempt 3e9c333e820167f1faab00152d4a0bae894abf246ef9ccf2210b9b3e5f5efd6c
{"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"3e9c333e820167f1faab00152d4a0bae894abf246ef9ccf2210b9b3e5f5efd6c","subgoals":3,"snapshot_sha256":"570427115274af26dca0ef5b22dae388f4cc4cf68dd761b46407d36fc4b8d522","snapshot_bytes":34676,"verified_close":false}
```

Correct values:

| quantity | commit message | this receipt §4 | actual (stat / adjudicator) |
|---|---|---|---|
| artifact bytes | 418899 | 421091 | **421091** |
| artifact sha256 | 8375d38c… | 8375d38c… | 8375d38c… |
| snapshot bytes | 36195 | 34676 | **34676** |
| snapshot sha256 | 57042711… | 57042711… | 57042711… |

The wrong pair does not occur in this receipt or the XCII.222 capture logs:

```
$ grep -rIn -E '(^|[^0-9])(418899|36195)([^0-9]|$)' \
    research/receipts/xcii222-accumulator-algebra.md \
    .bench/xcii222/final/emit.stdout \
    .bench/xcii222/cargo-test.log .bench/xcii222/cargo-clippy.log
(no output; grep rc=1)
```

A SHA-256 binds the bytes, so `8375d38c…` and `57042711…` are only consistent
with `421091 B` and `34676 B`.  The XCII.222 capture log itself records
`bytes=421091` (`emit.stdout`) and `snapshot_bytes:34676` in the original
`CAPTURE_OUTCOME` line quoted in §4.  The corrected reading is therefore the one
this receipt already carried; the commit message's byte counts are the error and
cannot be rewritten, so this append-only note is the correction of record.
