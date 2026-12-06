# XCII.207 — the two `NESTED_CONSERVATION` premises (P1, P3) in the harness

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `657242c` (`TODO: T11.40.8.2 done — the pointwise frame closes (XCII.206)`)
- Predecessors: `research/receipts/xcii206-confirm.md`,
  `research/receipts/xcii203-keep-step.md`
- Deliverable: make the pre-store decomposition an assumption, close P3 and then
  P1 in the `madd` exit carrier, and run at most two captures.
- Result, in one line: **two captures, both `Residual`. Capture 1 printed
  `EMITTED_SUBGOALS=4`, but that is a carrier revert, not a close (goal 0 is the
  original exit-arithmetic conclusion; the two premises collapsed back into it).
  Capture 2 printed `EMITTED_SUBGOALS=5`: the closers were guarded, and the two
  premises are still present (indices 0 and 1). Neither P1 nor P3 closed in the
  harness.**  The exact residuals and the observed cause are below.

## What was emitted

`src/tools/emit.rs` now (a) factors the XCII.205 conjunct-4 pre-store
decomposition into `prestore_decomposition`, shared by the pointwise frame and
by P3; (b) assumes that decomposition in P3 before the linear-combination match;
(c) aligns `B^i` with the hypothesis's `2 EXP (64 * i)` via `GSYM EXP_MULT`;
(d) proves the source-region sum congruence by reading each limb through
`bigdigit` of the preserved `bytes` region (no new prelude lemma); and (e)
guards each premise branch with `TRY` so a failure leaves the premise rather
than reverting the whole carrier.  Both P1 and P3 are closed with an explicit
transitivity chain against the accumulator/conservation hypotheses.

The emitted tactic grew from 404115 B (XCII.206) to 414825 B (capture 1) and
414845 B (capture 2).

## Resource guards

`free -g` and `cat /proc/pressure/memory` immediately before capture 1:

```
               total        used        free      shared  buff/cache   available
Mem:             125          22          73           0          29         102
Swap:            125          28          97
some avg10=0.00 avg60=0.00 avg300=0.00 total=1083784063
full avg10=0.00 avg60=0.00 avg300=0.00 total=1073795916
```

Immediately before capture 2:

```
               total        used        free      shared  buff/cache   available
Mem:             125          22          73           0          29         102
Swap:            125          28          97
some avg10=0.00 avg60=0.00 avg300=0.00 total=1083784063
full avg10=0.00 avg60=0.00 avg300=0.00 total=1073795916
```

Disk immediately before capture 2 (`df -h /mnt/1tb_kingston | tail -1`):

```
/dev/nvme1n1p1  1.3T  1.1T  153G  88% /mnt/1tb_kingston
```

Available memory (102 G) is far above 3× the 3 G cap; disk had 153 G free.
Both captures ran through `tools/cap.sh` at 3 G, one at a time, no other proof
build running.  These are the only two capture runs.

## Capture 1 — carrier revert (not a close)

Command (the brief's command):

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii207/final
```

Verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii207/final/emitted.tactic bytes=414825 sha256=180fe2715367790d6c68681c78b8b8b268c4b2fa939d61ac9bf6a1b3348317b6
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"9b0c87f062fda0c56cef4db79fa53a7c8f4b37589f72a9e9b8b3e45a3531af31","subgoals":4,"snapshot_sha256":"fb2e72d8be3183ba727dbfe5b61ab6a7ebbf40f63b1069aa1641decb622b71df","snapshot_bytes":19675,"verified_close":false}
EMITTED_SUBGOALS=4
cap.sh: group=1641096 rc=20 sampled_group_peak_rss_kb=143044 max_process_vmhwm_kb=138328
```

The tactic hash and size independently:

```
180fe2715367790d6c68681c78b8b8b268c4b2fa939d61ac9bf6a1b3348317b6  .bench/xcii207/capture1/emitted.tactic
414825 .bench/xcii207/capture1/emitted.tactic
```

`GOALS 4` (`capture_outcome list-goals`).  The four goals are *not* a close:
goal 0 is the original exit-arithmetic conclusion

```
GOAL index=0 hypotheses=151 conclusion=2 EXP 64 EXP SUC i * (2 EXP 64 * val (read X8 s0) + val (read X7 s0)) + 2 EXP 64 EXP i * val (read X6 s1) + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP 64 EXP x9 * nsum {k1 | k1 < MIN (SUC x9) m - (SUC x9 - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC x9 - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - (SUC x9 - n + k1)))))) s5))) + 2 EXP 64 EXP i * nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC i - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - (SUC i - n + k1)))))) s5))
```

i.e. `B^(i+1)*C' + (B^i*znew + Rghost) = c + S5 + B^i*D5`.  The `TRY` around the
whole carrier had caught an exception and reverted the `MATCH_MP_TAC
NESTED_CONSERVATION` substitution, so the two premises (which the XCII.206
residual had as goals 0 and 1) disappeared into the goal they came from.  The
printed `4` is therefore a *regression in residual shape*, not a reduction in
obligations.

### Cause (diagnosed and fixed between the captures)

The P3 linear combination concatenated

```
2 EXP (64 * i) * {c}
```

with `c = 2 EXP 64 * h0 + l0` and no parentheses, so HOL parsed it as
`((2 EXP (64 * i)) * 2 EXP 64) * h0 + l0` instead of
`2 EXP (64 * i) * (2 EXP 64 * h0 + l0)`.  The consequent `FIRST_X_ASSUM
MATCH_ACCEPT_TAC` could not find the conservation hypothesis, raised, and the
`TRY` reverted the carrier.  Capture 2 fixes the parenthesisation and guards
each premise separately.

## Capture 2 — guarded; both premises remain

Same command, same workdir (capture 1's artefacts were archived under
`.bench/xcii207/capture1/` first).  Verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii207/final/emitted.tactic bytes=414845 sha256=4fd9eaae75d9a66ad62c26518b454967717604f8678561011231aed9cc126878
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"aa95685827dd13803f6d96162a7fe717b9b26744ba38395cdfc49266a036537b","subgoals":5,"snapshot_sha256":"77ff9b08f3c2b05c933b4bde81f1196463d36b4675fcf2f55665fc965dcb2155","snapshot_bytes":28909,"verified_close":false}
EMITTED_SUBGOALS=5
cap.sh: group=1643985 rc=20 sampled_group_peak_rss_kb=143724 max_process_vmhwm_kb=138856
```

The tactic hash and size independently:

```
4fd9eaae75d9a66ad62c26518b454967717604f8678561011231aed9cc126878  .bench/xcii207/final/emitted.tactic
414845 .bench/xcii207/final/emitted.tactic
```

`rc=20` is the residual exit code (not a compiler error); `verified_close:false`
with `subgoals:5` is a residual of five.

`GOALS 5` (`capture_outcome list-goals` on
`.bench/xcii207/final/emitted.console`).  Unlike capture 1, the carrier did not
revert: P3 and P1 are the premises at indices 0 and 1, in their **pre-`ADD_ASSOC`**
form.  P1 still names `X8 s3` / `X7 s2`, so the closers' `ASM_REWRITE_TAC`
never ran on them.

### Exact residual (verbatim, five conclusions)

```
GOAL index=0 hypotheses=151 conclusion=2 EXP 64 EXP i * (2 EXP 64 * h0 + l0) + 2 EXP 64 EXP i * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP 64 EXP x9 * nsum {k1 | k1 < MIN (SUC x9) m - (SUC x9 - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC x9 - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - (SUC x9 - n + k1)))))) s5)))
GOAL index=1 hypotheses=151 conclusion=2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1) = (2 EXP 64 * h0 + l0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC i - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - (SUC i - n + k1)))))) s5))
GOAL index=2 hypotheses=46 conclusion=val (read X6 s8) + 18446744073709551616 * val (read X7 s8) + 340282366920938463463374607431768211456 * val (read X8 s8) = 18446744073709551616 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s8) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s8)) /\ i' <= MIN (i + 1) m - ((i + 1) - n) /\ word_sub (word (i' + 1)) (word 1) = word i' /\ ((i' + 1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0)
GOAL index=3 hypotheses=19 conclusion=ensures arm (… read PC s = word (pc + 80) …)
GOAL index=4 hypotheses=19 conclusion=ensures arm (… read PC s = word (pc + 132) …)
```

- **index 0 is P3** (the outer conservation premise), still present.
- **index 1 is P1** (the pointwise premise), still present and still in its
  pre-`ADD_ASSOC` form.
- **index 2** is the `i'` inner-loop residual (unchanged from XCII.206).
- **indices 3 and 4** are the two branch `ensures` obligations (unchanged).

The `capture_outcome list-goals` count for both captures is:
capture 1 `GOALS 4` (revert), capture 2 `GOALS 5`.

## Why the closers still do not fire

The capture-2 residual and its hypotheses disagree on the *normal form* of the
diagonal:

- hypothesis 43 (the accumulator premise) uses
  `MIN (i + 1) m - ((i + 1) - n) - 0`, `((i + 1) - n + j)`, `(i - ((i + 1) - n + j))`
  with binder `j`;
- hypothesis 44 (the conservation premise) uses
  `MIN (x9 + 1) m - ((x9 + 1) - n)`, `((x9 + 1) - n + k)`, `(x9 - ((x9 + 1) - n + k))`
  with binder `k`;
- the goal (rewritten by the exit `arith_steps`, which include
  `REWRITE_TAC[GSYM ADD1; ...]`) uses `SUC x9` / `SUC i`, no trailing `- 0`,
  and binder `k1`.

The closers generate both sides of the congruence in the goal's `SUC`/`k1`
form, so:
- P3's `FIRST_X_ASSUM MATCH_ACCEPT_TAC` cannot match hypothesis 44 (the `+ 1`
  vs `SUC` and `k` vs `k1` forms differ), and
- P1's final `ASM_REWRITE_TAC[]` cannot rewrite the goal's `p1sum` into
  hypothesis 43's `j`-binder sum.

Neither capture normalised the hypotheses.  A candidate fix is
`RULE_ASSUM_TAC(REWRITE_RULE[GSYM ADD1; SUB_0])` before the match (`GSYM ADD1`
is `n + 1 = SUC n`; `SUB_0` removes the trailing `- 0`) together with generating
the `s1` sums with the hypotheses' binder (`k` for P3, `j` for P1).  **No
capture has been run with that fix**, and an off-capture probe with the
normalisation still failed to isolate a later `MATCH_MP_TAC: No match`; it is a
next step, not a result.

## What *was* verified, and how

Off-capture probes (they do not consume the two captures) established the
individual algebra the closers use, against the loaded ARM prelude:

- the two index bounds: `k1 < MIN (SUC v) m - (SUC v - n)` implies
  jointly `SUC v - n + k1 < m` and `v - (SUC v - n + k1) < n`;
- `region_pointwise`: equal `read (memory :> bytes (x,8*m))` at two states
  gives equal `val (read (memory :> bytes64 (x + 8*j)))` for `j < m`, via
  `BIGNUM_FROM_MEMORY_BYTES`, `bigdigit`, and `BIGDIGIT_BIGNUM_FROM_MEMORY`;
- the full double `nsum` congruence with the two source arrays (`congruence2`),
  and the single per-pass congruence;
- the accumulator reform (`aref`) and the linear P1/P3 rearrangements
  (`p1-linear`, `p3-alt`).

A faithful *full-context* reconstruction from the residual text was attempted
but HOL's re-parsing loses the concrete `int64` word width, so that probe is
not evidence; it is why the diagnosis above is stated from the observed
hypothesis forms rather than from a reconstructed close.

## Tree state

`git --no-optional-locks status --porcelain`:

```
 M src/tools/emit.rs
?? tests/xcii207_carriers.rs
```

`git --no-optional-locks diff --stat`:

```
 src/tools/emit.rs | 176 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++------
 1 file changed, 163 insertions(+), 13 deletions(-)
```

`src/tools/emit.rs` changes are confined to the `madd` exit emission:
`prestore_decomposition` (the XCII.205 conjunct-4 tactic, factored out and
reused), `render_derived_exit_tactic_with_carrier`'s pointwise block, and the
carrier arm in `inner_padown_close`.  No prelude file, no
`.bench/hol-light-stamp3`, no `arith_derive/*`, no `capture_outcome.rs`, no
`coverage.csv`, no `TODO.md`, no HOL source, and no `.bench/s2n-bignum-bench`
was changed.  `.bench/` remains git-ignored (capture artefacts under
`.bench/xcii207/`).

The earlier `edit_file` pass reflowed the whole file (rustfmt); `emit.rs` was
restored to HEAD and the changes were spliced byte-exactly, so the diff is the
163/13 above, not a reformat.

## Validation (actual output)

`tools/cap.sh 12G -- cargo test --offline` (tail):

```
running 2 tests
test the_observed_residual_is_still_five_goals_with_both_premises ... ok
test the_emitted_tactic_carries_the_guarded_p1_p3_closers ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
...
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s   (xcii99_windows_region)
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s   (doc-tests)
cap.sh: group=1668306 rc=0 sampled_group_peak_rss_kb=4770248 max_process_vmhwm_kb=2677668
```

`tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.58s
cap.sh: group=1680467 rc=0 sampled_group_peak_rss_kb=1723620 max_process_vmhwm_kb=776720
```

The new suite is `tests/xcii207_carriers.rs`.  It pins (a) that the emitted
tactic still carries the guarded P1/P3 closers, the parenthesised linear term,
`GSYM EXP_MULT`, the `BIGDIGIT_BIGNUM_FROM_MEMORY` congruence, and
`FIRST_X_ASSUM MATCH_ACCEPT_TAC`, and (b) the recorded capture-2 residual: five
goals with P3 at index 0 and P1 at index 1.

## Next step

Neither premise closed.  The immediate next experiment (not run here; the two
captures are spent) is to normalise the hypotheses before the carrier match —
`RULE_ASSUM_TAC(REWRITE_RULE[GSYM ADD1; SUB_0])` — and to generate the `s1`
sums with the hypotheses' binders (`k` for P3, `j` for P1), so the
linear-combination and congruence matches are syntactic.  Until a capture shows
otherwise, P1 and P3 are recorded as **not closed**, and the residual is the
five goals above.
