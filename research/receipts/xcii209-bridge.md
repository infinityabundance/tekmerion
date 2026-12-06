# XCII.209 — closing the two `NESTED_CONSERVATION` premises (P1, P3)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `544d19a` (`XCII.208: normal form fixed; P3 pinned to a
  bignum_from_memory/read bridge, P1 unlocalised`)
- Predecessors: `research/receipts/xcii208-normal-form.md`,
  `research/receipts/xcii207-carriers.md`
- Deliverable: fix P3's bignum/read bridge, localise P1, then fix it; at most
  two captures.
- Result, in one line: **capture 1: `subgoals:4`, P3 closed, P1 localised to its
  final `ASM_REWRITE_TAC[]` (association-only residual). Capture 2:
  `subgoals:3` — both premises closed; the residual is the `i'` loop goal and
  the two `ensures` (`pc + 80`, `pc + 132`).** A third, shared defect was found
  and fixed: the sum congruence's `factor` proved `bignum_from_memory … s5 =
  bignum_from_memory … s1` with `GSYM BIGNUM_FROM_MEMORY_BYTES`, which cannot
  rewrite that goal (the forward lemma is required). It blocked both premises.

## What was changed

`src/tools/emit.rs`, confined to `inner_padown_close`'s madd carrier
(14 insertions / 3 deletions; no reformat):

1. **`factor` — correct direction.** The third cut proves
   `bignum_from_memory ({ptr},{cnt}) {post} = bignum_from_memory ({ptr},{cnt})
   {pre}`. Its proof was `REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES]`.
   `BIGNUM_FROM_MEMORY_BYTES` is
   `!k a. bignum_from_memory(a,k) = read (memory :> bytes(a,8 * k))`
   (`.bench/xcii34/gen/x25_prelude_arm.ml:43127`), so `GSYM` has the `read`
   side on the left and **cannot rewrite a `bignum_from_memory` left-hand
   side**. The proof now uses the forward `REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES]`,
   expanding both sides to `read (memory :> bytes …)`, where the region
   hypotheses (`… s5 = a`, `… s1 = a`) close it. This is shared by P1 and P3.

2. **P3 — bignum→read bridge.** `prestore_decomposition` proves the
   `bignum_from_memory (word z,p) s1 = …` form (its internal
   `REWRITE_TAC[BIGNUM_FROM_MEMORY]` needs that left-hand side), while H44 is in
   the `read (memory :> bytes (word z,8 * p))` form. The carrier now first
   proves the `bignum_from_memory` form with `prestore_decomposition`, then
   derives the `read` form with `REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
   ASM_REWRITE_TAC[]`. (The brief's "`GSYM BIGNUM_FROM_MEMORY`" is the nsum
   identity, not the bytes identity; the exact lemma was verified in the
   prelude before use.)

3. **P1 — association in the final rewrite.** The final step changed from
   `ASM_REWRITE_TAC[]` to `ASM_REWRITE_TAC[ADD_ASSOC]`. Capture 1's residual
   showed that the final step was the only failure: `B*h0 + l0 + zlimb + Σ_j`
   against `((B*h0+l0)+zlimb) + Σ_k1`, equal only under associativity (`j` and
   `k1` are alpha-equivalent). The `s0` orientation of `a_form`/`mid_fact`/
   `high_fact` is correct: the initial `ASM_REWRITE_TAC[ADD_ASSOC]` rewrites the
   carrier to `s0` (`read X8 s3 → read X8 s0`, `read X7 s2 → read X7 s0`).

4. The P1 branch was unguarded for capture 1 (to expose the residual) and the
   `TRY` restored for capture 2. Both premise branches are now guarded and
   normalised, as the XCII.207/208 suites assert.

No prelude file, `.bench/hol-light-stamp3`, `arith_derive/*`,
`capture_outcome.rs`, `coverage.csv`, `TODO.md`, HOL source, or
`.bench/s2n-bignum-bench` was changed. The prior suites
`tests/xcii207_carriers.rs` and `tests/xcii208_normal_form.rs` were **not**
edited; the emitted strings they pin (`SUBGOAL_THEN \`read X7 s0 = read X7
s1\``, `SUBGOAL_THEN \`read (memory :> bytes (word z,8 * p)) s1 = 2 EXP (64 *
i)`, both guards) are preserved.

## Resource guards

At the start of the task (`free -g`, `cat /proc/pressure/memory`, `df`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          20          85           0          20         105
Swap:            125          31          93
some avg10=1.45 avg60=0.62 avg300=0.25 total=1086302585
full avg10=1.45 avg60=0.62 avg300=0.24 total=1076145188
/dev/nvme1n1p1  1.3T  1.1T  152G  88% /mnt/1tb_kingston
```

Immediately before capture 1:

```
               total        used        free      shared  buff/cache   available
Mem:             125          20          73           0          31         104
Swap:            125          31          93
some avg10=0.00 avg60=0.00 avg300=0.00 total=1086345671
full avg10=0.00 avg60=0.00 avg300=0.00 total=1076187587
/dev/nvme1n1p1  1.3T  1.1T  152G  88% /mnt/1tb_kingston
```

Immediately before capture 2:

```
               total        used        free      shared  buff/cache   available
Mem:             125          20          74           0          31         105
Swap:            125          31          93
some avg10=0.00 avg60=0.00 avg300=0.00 total=1086345944
full avg10=0.00 avg60=0.00 avg300=0.00 total=1076187856
/dev/nvme1n1p1  1.3T  1.1T  152G  88% /mnt/1tb_kingston
```

Available memory (104–105 G) is far above 3× the 3 G cap; disk had 152 G free.
Both captures ran through `tools/cap.sh` at 3 G, one at a time, no other proof
build running. These are the only two capture runs.

## Off-capture exact-context probe (not a capture)

Before spending the captures, the 151 hypotheses and each premise's conclusion
were extracted verbatim from `.bench/xcii208/goals_c1.txt` (goal 0 = P3, goal 1
= P1) and replayed as nested implications against the genuine ARM prelude,
`prove`-ing the emitted sub-tactics (the XCII.205 method). It is not a harness
capture and no count from it is claimed. It is kept at
`.bench/xcii209/probe/`.

Relevant output (forward `factor` fix applied):

```
P3_CURRENT: FAIL Failure("MATCH_MP_TAC: No match")
P3_FIXED: OK
P1_CURRENT_FULL: FAIL Failure("TAC_PROOF: Unsolved goals")
P1_CUR_G4: OK
P1_CUR_G5: FAIL Stack overflow
P1_FIX5_FULL: OK
```

The probe established:

- `P3_CURRENT` reproduces the documented first-`SUBGOAL` shape failure
  (`prestore_decomposition` cannot match the `read` form).
- `P3_FIXED` (bignum form + `GSYM BIGNUM_FROM_MEMORY_BYTES` bridge + forward
  `factor`) closes P3 in the exact context.
- The `factor` direction bug is real: with `GSYM`, the bignum equality
  `bignum_from_memory (word x,m) s5 = bignum_from_memory (word x,m) s1` is left
  open (a `Stack overflow`/`unsolved goals` follows), because `GSYM`
  `BIGNUM_FROM_MEMORY_BYTES` rewrites `read`→`bignum` and cannot touch a
  `bignum` left-hand side.
- P1's current stages (`mid`, `high`, `a_form`, sum) pass once `factor` is
  fixed; the only remaining P1 step is the final association normalisation.
  `P1_FIX5_FULL: OK` is exactly the minimal fix (final
  `ASM_REWRITE_TAC[ADD_ASSOC]`), which preserves the existing emitted strings.
- The alternative state-index change (`s2`/`s3` facts) is **not** the fix: the
  initial `ASM_REWRITE_TAC[ADD_ASSOC]` rewrites the carrier to the `s0` form,
  so `s2`/`s3` facts do not match the goal.

Probe resource lines (6 G, one at a time):

```
cap.sh: group=1762998 rc=0 sampled_group_peak_rss_kb=75828 max_process_vmhwm_kb=76084
cap.sh: group=1763052 rc=0 sampled_group_peak_rss_kb=29676 max_process_vmhwm_kb=23300
cap.sh: group=1763097 rc=0 sampled_group_peak_rss_kb=409840 max_process_vmhwm_kb=409944
```

## Capture 1 — P3 closes; P1 localised

Command (the brief's command):

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii209/final
```

Verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii209/final/emitted.tactic bytes=415378 sha256=40d74196fa5079324082b4699baff489eafe2fd30b3a5c744487238f3ec118d8
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"114d89b166f9a83fdab66d2bebad606e20798ee3cdbeb51d9dbe449213ee8de5","subgoals":4,"snapshot_sha256":"4214c50573c746a032b97c47c7853fcee1ec4e7e53bf145e3203d8bbcec53edf","snapshot_bytes":20609,"verified_close":false}
EMITTED_SUBGOALS=4
cap.sh: group=1777744 rc=20 sampled_group_peak_rss_kb=142760 max_process_vmhwm_kb=137820
```

Inner capture-process and compile wrapper lines (from
`.bench/xcii209/capture1/emitted.console`; the compile log is overwritten by
capture 2 because the workdir is shared):

```
cap.sh: group=1778400 rc=0 sampled_group_peak_rss_kb=188540 max_process_vmhwm_kb=188540
```

The artifact was archived to `.bench/xcii209/capture1/emitted.tactic`
(`sha256=40d74196…`, 415378 B). `rc=20` is the residual exit code.

`capture_outcome list-goals` on the console: **`GOALS 4`**. The four goals:

- **index 0 — P1, at its final `ASM_REWRITE_TAC[]`** (`hypotheses=155`, i.e. the
  151 context plus the four cuts). Verbatim conclusion:

  ```
  2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n)} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s1)) = ((2 EXP 64 * h0 + l0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)) + nsum {k1 | k1 < MIN (i + 1) m - ((i + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + k1))))) s1) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + k1)))))) s1))
  ```

  This is the exact sub-tactic: the two sides are H43's right-hand side and the
  goal's right-hand side, differing only by the association of `+`; the binders
  `j` and `k1` are alpha-equivalent. **P1 is not closed by capture 1.**
- **index 1** — the `i'` inner-loop residual (unchanged);
- **indices 2 and 3** — the two `ensures` obligations.

**P3 is absent** from the residual: the bignum/read bridge plus the forward
`factor` closed it. The count drop from 5 to 4 is a real close of P3, not a
revert (the P3 conclusion `2 EXP 64 EXP i * (2 EXP 64 * h0 + l0)` does not
occur in `GOALS 4`).

## Capture 2 — both premises close (`GOALS 3`)

Capture 2 only changed P1's final step to `ASM_REWRITE_TAC[ADD_ASSOC]` and
restored its guard. Same command, same workdir.

Verbatim:

```
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"cbfa769c636dc660d9d7e4a272ebae000daaa51f8ea54debcc630a80f3073897","subgoals":3,"snapshot_sha256":"e9ac81a616c20f56e2da89a15aec4b3dc013f00b909088041425753423b8ca1a","snapshot_bytes":9762,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=1780757 rc=20 sampled_group_peak_rss_kb=143020 max_process_vmhwm_kb=138212
```

Artifact hash/size, independently:

```
5da4ab8864626ad2a1f707e5596f6b2e50c72a4903b45cabc1afe38922297ce0  .bench/xcii209/final/emitted.tactic
415391 .bench/xcii209/final/emitted.tactic
```

Inner capture-process and compile wrapper lines:

```
cap.sh: group=1781412 rc=0 sampled_group_peak_rss_kb=188148 max_process_vmhwm_kb=188148
cap.sh: group=1780900 rc=0 sampled_group_peak_rss_kb=315392 max_process_vmhwm_kb=315392
```

(The second line is the compile wrapper, from
`.bench/xcii209/final/capture.compile.log`; the link wrapper redirects to
`/dev/null`.)

The emitter rebuilt from the spliced source reproduces this artifact exactly:
`.bench/xcii209/verify/emitted.tactic` is `sha256=5da4ab88…`, 415391 B.

`capture_outcome list-goals` on the console: **`GOALS 3`**:

| index | hypotheses | goal |
|---|---|---|
| 0 | 46 | the `i'` inner-loop residual (unchanged) |
| 1 | 19 | `ensures` to `pc + 80` |
| 2 | 19 | `ensures` to `pc + 132` |

Verbatim conclusions are in `.bench/xcii209/goals_c2.txt`. In particular the
marker strings `2 EXP 64 EXP i * (2 EXP 64 * h0 + l0)` (P3) and
`val (read X8 s3)` (P1) occur **zero** times in `GOALS 3`.

## Premise status

| premise | context | capture 1 | capture 2 |
|---|---|---|---|
| P3 (outer conservation) | `B^i*C + (B^i*Zi + rest) = c + S` | **closed** | closed |
| P1 (pointwise) | `A = C + Zi + D` | not closed (final `ASM_REWRITE_TAC[]`, association-only residual) | **closed** |
| `i'` inner loop | 46 hyps | remains | remains |
| `ensures pc+80` | 19 hyps | remains | remains |
| `ensures pc+132` | 19 hyps | remains | remains |

Observed counts: capture 1 `EMITTED_SUBGOALS=4`, capture 2
`EMITTED_SUBGOALS=3`. The brief's expected capture-2 count was 3 (the `i'`
residual and the two `ensures`); that is the observed count.

## Why the brief's P3 model was incomplete

XCII.208 diagnosed P3 as failing only at its first `SUBGOAL` (the bignum-vs-
`read` shape). Reproduced (`P3_CURRENT: FAIL MATCH_MP_TAC: No match`). Fixing
that exposed a **second, shared** defect: the sum congruence's `factor` proves a
`bignum_from_memory` equality and used the reverse lemma. Both P1 and P3 use
`factor`, so both were blocked by it. Capture 1 included the one-line direction
fix so P3 could actually close; the exact-context probe is what identified it,
and capture 1 confirms the close.

## Tree state

`git --no-optional-locks status --porcelain`:

```
 M src/tools/emit.rs
?? tests/xcii209_bridge.rs
?? research/receipts/xcii209-bridge.md
```

`git --no-pager diff --numstat`:

```
14	3	src/tools/emit.rs
```

`src/tools/emit.rs` changes are confined to `inner_padown_close`: the `factor`
cut's direction, `decomp_bnf`/bridge in P3, and P1's final `ADD_ASSOC`. The
first `edit_file` attempt was avoided; the changes were spliced by exact string
replacement so the file is not reflowed. `.bench/` remains git-ignored (captures
and the probe under `.bench/xcii209/`).

## Validation (actual output)

`tools/cap.sh 12G -- cargo test --offline` (relevant suites):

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

Running tests/xcii209_bridge.rs
running 3 tests
test capture_one_localised_p1_to_the_association_only_final_rewrite ... ok
test the_observed_residual_after_both_fixes_is_three_goals ... ok
test the_emitted_tactic_bridges_the_decomposition_and_the_congruences ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

Running tests/xcii99_windows_region.rs
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

   Doc-tests tekmerion
running 9 tests
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.57s

cap.sh: group=1807800 rc=0 sampled_group_peak_rss_kb=8935884 max_process_vmhwm_kb=1971752
```

`tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 10.71s
cap.sh: group=1828830 rc=0 sampled_group_peak_rss_kb=1581424 max_process_vmhwm_kb=773868
```

The new suite is `tests/xcii209_bridge.rs`. It pins (a) the emitted bignum-form
decomposition and its `GSYM BIGNUM_FROM_MEMORY_BYTES` bridge, (b) the forward
`BIGNUM_FROM_MEMORY_BYTES` in both `factor` cuts (and the absence of the old
`GSYM` variant), (c) P1's final `ASM_REWRITE_TAC[ADD_ASSOC]`, (d) both guarded,
normalised premise branches, and (e) the observed capture-2 residual: three
goals, the `i'` residual and the two `ensures`, with neither P1 nor P3 present.
It also records capture 1's four-goal localisation of P1.

## Stop condition

Both captures are spent and reported. P1 and P3 are closed in the harness
(`GOALS 3`); the remaining three goals are the `i'` inner-loop residual and the
two `ensures` obligations, which are outside this deliverable.
