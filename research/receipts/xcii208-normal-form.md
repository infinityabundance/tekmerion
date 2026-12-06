# XCII.208 — normal form for the two `NESTED_CONSERVATION` premises (P1, P3)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `e255749` (`XCII.207: P1/P3 closers emitted, but a normal-form
  mismatch keeps both open (honest partial)`)
- Predecessors: `research/receipts/xcii207-carriers.md`,
  `research/receipts/xcii206-confirm.md`
- Deliverable: normalise the premise goal/hypotheses and the generated closer
  terms into the hypotheses' `x + 1` form before matching, and run at most two
  captures.
- Result, in one line: **two captures, both `Residual` with `subgoals:5` and a
  residual snapshot (`77ff9b08…`) byte-identical to XCII.207 capture 2. Neither
  P1 nor P3 closed.** Capture 1 exposed a real bug in the first normal-form
  attempt (an unparenthesised `+ 1` misparses under HOL's fixities); capture 2
  fixed it, but the residual did not change. P3's branch fails at its first
  `SUBGOAL` — the pre-store decomposition is stated in `read (memory :> bytes …)`
  form while `prestore_decomposition` proves the `bignum_from_memory` form.
  P1's failure point is not observable because its `TRY` reverts.

## What was changed

`src/tools/emit.rs`, confined to `inner_padown_close`'s madd carrier (23
insertions / 9 deletions; no reformat):

1. Every generated index is emitted in the hypotheses' `x + 1` form:
   `idx1 = ({v} + 1) - {nn} + k1`, `idx2 = {v} - (({v} + 1) - {nn} + k1)`,
   `mn = MIN ({v} + 1) {mm}`; the `bounds` range/subgoal and the `per_pass`
   range use the same form.
2. Both premise branches (P1 and P3) begin with
   `RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0]) THEN REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES]`
   before `ASM_REWRITE_TAC[ADD_ASSOC]`.  `ADD1` is `SUC m = m + 1`; `SUB_0`
   removes H43's trailing `- 0`.

The `+ 1` parentheses are load-bearing.  HOL declares `+` as `(16,"right")` and
`-` as `(18,"left")` (`.bench/hol-light-stamp3/arith.ml:28-29`), so the
unparenthesised text `x9 + 1 - n + k1` parses as `x9 + ((1 - n) + k1)`, not
`((x9 + 1) - n) + k1`.  The original `SUC x9 - n + k1` parsed correctly only
because `SUC x9` is a single unit; replacing `SUC x9` by `x9 + 1` without
parentheses changed the parse.  Capture 1 used the unparenthesised form; capture
2 used the parenthesised form.  The rebuilt emitter reproduces capture 2's
artifact byte-for-byte (`sha256=c1d4b75e…`, 415155 B).

## Resource guards

`free -g` and `cat /proc/pressure/memory` at the start of the task:

```
               total        used        free      shared  buff/cache   available
Mem:             125          22          72           0          31         103
Swap:            125          28          96
some avg10=0.00 avg60=0.15 avg300=0.11 total=1084312844
full avg10=0.00 avg60=0.13 avg300=0.10 total=1074261064
```

Immediately before capture 1:

```
               total        used        free      shared  buff/cache   available
Mem:             125          21          86           0          18         104
Swap:            125          29          95
some avg10=1.28 avg60=0.44 avg300=0.17 total=1084956934
full avg10=1.28 avg60=0.42 avg300=0.16 total=1074867586
```

Disk immediately before capture 1 (`df -h /mnt/1tb_kingston | tail -1`):

```
/dev/nvme1n1p1  1.3T  1.1T  152G  88% /mnt/1tb_kingston
```

Immediately before capture 2:

```
               total        used        free      shared  buff/cache   available
Mem:             125          20          85           0          19         104
Swap:            125          30          94
some avg10=0.04 avg60=0.24 avg300=0.16 total=1085226159
full avg10=0.04 avg60=0.22 avg300=0.15 total=1075125150
```

Disk immediately before capture 2: same `152G` free.  Available memory (104 G)
is far above 3× the 3 G cap; disk had 152 G free.  Both captures ran through
`tools/cap.sh` at 3 G, one at a time, no other proof build running.  These are
the only two captures.

## Capture 1 — unparenthesised normal form

Command (the brief's command):

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii208/final
```

Verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii208/final/emitted.tactic bytes=415025 sha256=58ac2f9cd57dbc9b42e151eb2a7a6f3ff785bf723945dc7f35920267bbe4317a
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"d1f034ced1fab28f1901f90c3e891c2ede69386e40be7f5496931b20767d9ef4","subgoals":5,"snapshot_sha256":"77ff9b08f3c2b05c933b4bde81f1196463d36b4675fcf2f55665fc965dcb2155","snapshot_bytes":28909,"verified_close":false}
EMITTED_SUBGOALS=5
cap.sh: group=1703766 rc=20 sampled_group_peak_rss_kb=141676 max_process_vmhwm_kb=136892
```

The artifact was archived to `.bench/xcii208/capture1/emitted.tactic`
(`sha256=58ac2f9c…`, 415025 B) before capture 2 overwrote the workdir.

### Diagnosis made between the captures

The generated indices had changed from `SUC x9` to `x9 + 1` without
parentheses.  Under `+` (16, right) / `-` (18, left), `x9 + 1 - n + k1` parses as
`x9 + ((1 - n) + k1)`, so the generated sums did not describe the goal's
`((x9 + 1) - n) + k1`.  Capture 2 parenthesises every `+ 1`.

## Capture 2 — parenthesised normal form

Same command, same workdir.  Verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii208/final/emitted.tactic bytes=415155 sha256=c1d4b75e7f64d0715f2e0759442e241e0c96471f14d341e86f127e33d6dcaa37
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"34792636e14acfa92702b7bfad0778895b39c4621e1ca7aec6b49b03ad18f5a9","subgoals":5,"snapshot_sha256":"77ff9b08f3c2b05c933b4bde81f1196463d36b4675fcf2f55665fc965dcb2155","snapshot_bytes":28909,"verified_close":false}
EMITTED_SUBGOALS=5
cap.sh: group=1711605 rc=20 sampled_group_peak_rss_kb=142356 max_process_vmhwm_kb=137516
```

`rc=20` is the residual exit code, not a compiler error.  The tactic hash/size
independently:

```
c1d4b75e7f64d0715f2e0759442e241e0c96471f14d341e86f127e33d6dcaa37  .bench/xcii208/final/emitted.tactic
415155 .bench/xcii208/final/emitted.tactic
```

The rebuilt emitter (from the spliced source) writes exactly this artifact
(`sha256=c1d4b75e…`, 415155 B), so the tree matches the capture.

`snapshot_sha256=77ff9b08…` is **identical to XCII.207 capture 2's** residual
snapshot (`77ff9b08f3c2b05c933b4bde81f1196463d36b4675fcf2f55665fc965dcb2155`,
28909 B).  The normal form changed the emitted tactic but not the residual: both
premise branches reverted under `TRY` to their pre-closer goals.

`GOALS 5` (`capture_outcome list-goals` on `.bench/xcii208/final/emitted.console`,
saved as `.bench/xcii208/goals_c1.txt`).  The premises are at printed indices 0
and 1.  (`print_goalstack` prints the internal goal list in reverse, so printed
index 0 is the third `NESTED_CONSERVATION` premise and printed index 1 is the
first.)

### P3 — residual (verbatim, still present)

```
2 EXP 64 EXP i * (2 EXP 64 * h0 + l0) + 2 EXP 64 EXP i * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP 64 EXP x9 * nsum {k1 | k1 < MIN (SUC x9) m - (SUC x9 - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC x9 - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - (SUC x9 - n + k1)))))) s5)))
```

**P3 is not closed.**  The residual is still in `SUC` form, which means the P3
`TRY` reverted: the branch failed and left the raw premise.

### P1 — residual (verbatim, still present)

```
2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1) = (2 EXP 64 * h0 + l0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC i - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - (SUC i - n + k1)))))) s5))
```

**P1 is not closed.**  It still names `X8 s3` / `X7 s2`, i.e. the pre-`ASM`
stage; the branch reverted.

The other three goals are unchanged: the `i'` inner-loop residual (46
hypotheses) and the two `ensures` obligations landing at `pc + 80` and
`pc + 132`.

## Why the branches still fail

Both are wrapped in `TRY`, so a failure reverts the branch and leaves the raw
premise.  The identical snapshot therefore means *reversion*, not a close.

### P3 — first `SUBGOAL` shape mismatch (diagnosed from the emitted text)

P3's first step after normalising is

```
SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s1 = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost` ASSUME_TAC THENL [ <prestore_decomposition> ; ALL_TAC ] THEN ...
```

`prestore_decomposition` (`.bench`-verified in XCII.205/206) proves the goal by
`MATCH_MP_TAC EQ_TRANS` and then `REWRITE_TAC[BIGNUM_FROM_MEMORY]`.  But
`BIGNUM_FROM_MEMORY`'s left-hand side is `bignum_from_memory(a,k) s`; it cannot
rewrite a `read (memory :> bytes (a,8*k))` left-hand side.  The XCII.206
conjunct-4 goal that `prestore_decomposition` did close was stated as
`bignum_from_memory (word z,p) s1 = …` (XCII.206 receipt, residual table).  P3's
`decomp_eq` is stated with `read (memory :> bytes …)` because that is the form
H44 uses.  So the decomposition sub-proof fails and the P3 `TRY` reverts.

This is a code-level inference, not a capture-observed close: the branch
reverted, so the failing subgoal was not printed.  The fix is to prove the
`bignum_from_memory` form with `prestore_decomposition` and bridge it to the
`read` form with `GSYM BIGNUM_FROM_MEMORY_BYTES` before matching H44.

### P1 — failure point not observable

P1 does not use `prestore_decomposition`, and its normal form is now correct
(the parenthesised indices reproduce the goal's `+ 1` terms).  The XCII.207
diagnosis (`SUC` vs `+ 1`, binder, `- 0`) is therefore no longer a sufficient
explanation, but the capture cannot say where P1 fails: `TRY` reverts the whole
branch and the raw premise is all that remains.  Localising it requires either
wrapping P1's sub-steps in individual `TRY`s (so the failing subgoal survives as
a residual) or replaying the exact 151-hypothesis context, which the XCII.207
receipt notes loses the concrete `int64` word width when reconstructed.  This is
the next step, not a result.

## Honest status

| premise | printed index | captured status | observed evidence |
|---|---|---|---|
| P3 | 0 | **not closed** | residual still present, `SUC` form |
| P1 | 1 | **not closed** | residual still present, `X8 s3` / `X7 s2` |

- Observed count: capture 1 `EMITTED_SUBGOALS=5`, capture 2
  `EMITTED_SUBGOALS=5`.  Neither is a reduction; both premises are still present.
- The residual snapshot is byte-identical across capture 1, capture 2, and
  XCII.207 capture 2 (`77ff9b08…`, 28909 B).
- The change fixed a genuine emitted-index bug (the missing `+ 1` parentheses)
  and established the intended normal form, but did **not** close either
  premise.

## Tree state

`git --no-optional-locks status --porcelain`:

```
 M src/tools/emit.rs
 M tests/xcii207_carriers.rs
?? research/receipts/xcii208-normal-form.md
?? tests/xcii208_normal_form.rs
```

`git --no-optional-locks diff --numstat`:

```
23	9	src/tools/emit.rs
3	2	tests/xcii207_carriers.rs
```

`src/tools/emit.rs` changes are confined to `inner_padown_close`: the two index
closures, the `bounds`/`per_pass` range, and the P1/P3 branch prefix.  The first
`edit_file` pass auto-reflowed the whole file (rustfmt); it was restored to HEAD
and the changes spliced byte-exactly with a string-replacement script, giving the
23/9 diff above, not a reformat.  No prelude file, no `.bench/hol-light-stamp3`,
no `arith_derive/*`, no `capture_outcome.rs`, no `coverage.csv`, no `TODO.md`, no
HOL source, and no `.bench/s2n-bignum-bench` was changed.  `.bench/` remains
git-ignored (capture artefacts under `.bench/xcii208/`).

The prior suite `tests/xcii207_carriers.rs` keyed its "both branches guarded"
assertion on the old branch prefix (`TRY (ASM_REWRITE_TAC[ADD_ASSOC] THEN`).  It
was updated (3 insertions / 2 deletions) to the new guarded prefix
(`TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0])`); this is the only edit outside
the three listed deliverables.

## Validation (actual output)

`tools/cap.sh 12G -- cargo test --offline` — the relevant suites:

```
Running tests/xcii207_carriers.rs
running 2 tests
test the_observed_residual_is_still_five_goals_with_both_premises ... ok
test the_emitted_tactic_carries_the_guarded_p1_p3_closers ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

Running tests/xcii208_normal_form.rs
running 2 tests
test the_observed_residual_after_normal_form_is_still_five_goals ... ok
test the_carrier_normalises_the_goal_and_hypotheses_before_matching ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The full run ended with the doc-tests:

```
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

`tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.91s
cap.sh: group=1756214 rc=0 sampled_group_peak_rss_kb=2127124 max_process_vmhwm_kb=810980
```

The new suite is `tests/xcii208_normal_form.rs`.  It pins (a) the emitted normal
form — `RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0])` and
`REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES]` in both branches, the parenthesised
`(x9 + 1) - n + k1` / `MIN (x9 + 1) m - ((x9 + 1) - n)` forms, and the absence of
the stale `SUC` and unparenthesised forms — and (b) the observed residual: five
goals with P1 and P3 still present, i.e. the count is not a close.

## Next step

1. In P3, prove `bignum_from_memory (word z,p) s1 = 2 EXP (64 * i) * val (…) s1 +
   Rghost` with `prestore_decomposition`, then derive the
   `read (memory :> bytes (word z,8 * p)) s1 = …` form with
   `GSYM BIGNUM_FROM_MEMORY_BYTES` before matching H44.
2. In P1, localise the failing sub-step by wrapping each stage in its own `TRY`
   (in a diagnostic emission, not a claimed close), so the first surviving
   subgoal names the mismatch.
3. Re-run one capture only after (1) and (2) are both addressed; until then both
   premises are recorded as **not closed** and the residual is the five goals
   above.
