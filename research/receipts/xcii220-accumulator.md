# XCII.220 — the `madd` inner-body accumulator, and the body-revert fix (T11.42.5)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Deliverable: close the `madd` inner-body accumulator conjunct; record which of the
  five structures are used and whether the certificate is solver-produced or
  assembled; re-capture at 6 G.
- **Result, in one line: the XCII.216 residual was *not* the accumulator — it was
  the raw body premise (the body step reverted).  The emitter now restores the
  pointer successor arithmetic, the body succeeds, and goal 0 is the actual
  accumulator (the `EQUAL_FROM_CONGRUENT_REAL` congruence, 221 hypotheses).  The
  accumulator is *not* closed.  Its conservation is a constant-coefficient
  combination `c1 + c3 - c5` and the complete solver returns exactly
  `(1, 1, -1)`; the blocker for a HOL close is memory preservation/reindexing
  across `s1 -> s8`, not the algebra.**

## 1. The XCII.216 mislabel (tree as truth)

The brief (and `research/receipts/xcii216-construction.md` §5) describes the
XCII.216 residual as "index 0 the inner-body accumulator (`forall i' …`)".  The
`.bench/xcii216/final/emitted.console` goal 0 is the *whole* body premise:

```
`forall i'.
     0 <= i' /\
     i' < MIN (i + 1) m - ((i + 1) - n) /\
     ~(i' = MIN (i + 1) m - ((i + 1) - n)) /\
     ~(MIN (i + 1) m - ((i + 1) - n) = 0) /\
     0 < MIN (i + 1) m - ((i + 1) - n)
     ==> ensures arm … (pc + 80) … (pc + 112) …`
```

Its `snapshot_sha256` is `088d74c9cb682dcb956dae786db3dcffab6b94cb4e8430954e61477896bfcb8a`
(`12939` B), identical to XCII.214 capture 1 — the shape in which
`TRY({body_step})` **reverted** the body.  So XCII.216's "3 subgoals, goal 0 the
accumulator" is the reverted raw premise, not the accumulator.  Per `AGENTS.md`
§6 the tree is truth, and the count is unchanged by content.

**Cause.** `src/tools/emit.rs` (XCII.214 §6) set `body_ptr = "CONV_TAC WORD_RULE"`,
dropping the successor-arithmetic rewrite.  The surviving pointer conjunct is the
*un-reduced* nat/word identity; a bare `CONV_TAC WORD_RULE` cannot decide
`8*(MIN-i')` against `8*(MIN-(i'+1))+8`, so that branch raised and the outer
`TRY` reverted the whole body.

## 2. The fix (`src/tools/emit.rs`, `inner_padown_close` only)

`body_ptr` now performs the successor arithmetic and *then* decides the closed
word identity:

```
(SUBGOAL_THEN `i' + 1 <= MIN (i + 1) m` …) THEN
(SUBGOAL_THEN `8 * (MIN (i + 1) m - i') = 8 * (MIN (i + 1) m - (i' + 1)) + 8` …) THEN
REWRITE_TAC[WORD_ADD_ASSOC; GSYM WORD_ADD] THEN CONV_TAC WORD_RULE
```

Final diff: `1 file changed, 19 insertions(+), 6 deletions(-)` (spliced from HEAD;
the editor's whole-file reflow was reverted first, per `AGENTS.md`).

## 3. Offline probes (not captures; `.bench/xcii220/probe/`)

Replayed on the exact body premise with the emitted prefix.

- **`gen6` — the fixed split leaves only the accumulator.**

  ```
  ===AFTER-SPLIT===
  1 subgoal (1 total)
  ```
  The goal is `val sum_s5 + 18446744073709551616 * val sum_s6 + … = … nsum {j | … - i'} …`,
  i.e. the pointer branch (and bound / `word_sub` / modulo) close, and the only
  residual is the accumulator.

- **`gen7` — the accumulator's residual structure.**  `ASM_SIMP_TAC[]` leaves the
  goal at `1 subgoal` unchanged (the `s8` memory reads are not transported), and
  `REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN MATCH_MP_TAC
  EQUAL_FROM_CONGRUENT_REAL THEN MAP_EVERY EXISTS_TAC [192; &0]` reduces it to
  the four-part obligation (bounds `< 2 pow 192` plus `integer (… / 2 pow 192)`),
  `1 subgoal` — the same congruence shape as XCII.214 capture 2.

- **`gen8` — the bigdigit rewrite does not apply.**  `ASM_SIMP_TAC[GSYM
  BIGDIGIT_BIGNUM_FROM_MEMORY]` leaves the goal at `1 subgoal` unchanged.

So the assembled certificate is blocked at memory preservation/reindexing, not at
the linear algebra: there is no hypothesis relating the pointwise
`read (memory :> bytes64 addr) s8` (or the `nsum` at `s8`) to the pre-state at
`s1`, and neither `ASM_SIMP_TAC` nor the bigdigit bridge converts it.

## 4. The solver certificate (item 1c)

The accumulator conservation `A' = C + Z + S'` is the combination of the three
retained structures

- `c1` pre-state conservation `A = C + Z + S_pre` (hyp 45),
- `c3` weighted carry transition `A' = A + P` with the `B^3` carry eliminated
  (the `ACCUMULATE_ADC` carry facts 141/166/192),
- `c5` partial-sum extension `S' = S_pre + P` (`NSUM_APPEND_ONE`, appended term
  `P = mullo + B*mulhi`, hyp 96),

namely **`target = c1 + c3 - c5`**, i.e. constant coefficients.  The complete
solver returns exactly that (`tests/xcii220_accumulator.rs`, from the actual run):

```
running 2 tests
test the_accumulator_identity_has_constant_coefficients ... ok
test the_body_pointer_branch_restores_the_successor_arithmetic ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The test asserts `SolveStatus::Solved` and the exact coefficients
`λ = (1, 1, -1)` over `(c1, c3, c5)`.  **The certificate is solver-produced, not
assembled into HOL.**  The selected fact order is therefore: pre-state
conservation, then the carry transition, then the partial-sum extension.

### Which of the five structures are used, and how far each got

| # | structure | retained fact(s) | status |
|---|-----------|------------------|--------|
| 1 | operand correspondence `x=a_u, y=b_v` | loads at s0/s1 (58, 94, 76/78) and the DIV/MOD word identities (98, 99) | present in scope |
| 2 | product decomposition `x*y = l + B*h` | hyp 96 (real form), 98/99 (word identities), 97/100/…/197 (`mullo_s3`), 212 (`mulhi_s3`) | present; matches the appended `nsum` term |
| 3 | accumulator transition `A + x*y = A' + B^3 q` | 141, 166, 192 (`&2 pow 64 * &(bitval carry) + &(val sum) = …`), word invariance 142/143/167/168/190/193/195/196/213 | present; telescopes (`c3`) |
| 4 | range elimination `A+x*y < B^3 ==> q=0` | `ACC_BOUND_3WORD` (in the emitted library) | **not applied** — the relative-index `nsum` bound it needs is not in the reachable shape |
| 5 | exact conservation `A' = A + x*y` | `c1 + c3 - c5` | algebra solved (`(1,1,-1)`); HOL close blocked at memory preservation/reindexing |

## 5. Capture (one run, 6 G)

Command (the brief's):

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii220/final
```

Verbatim (`.bench/xcii220/capture1.log`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii220/final/emitted.tactic bytes=417778 sha256=e1b1fa83eb5aa496302d5223931a230f2da7489b6049f869df7292f993c54238
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"9d967820b11ee712a49fc96f1d50c697b7105ebd5e886c481f736504c2be19a7","subgoals":3,"snapshot_sha256":"0258bdb0c422b376be9126b51c60c037a0d88108f1596fa1171a0aa089b755da","snapshot_bytes":31923,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=2418407 rc=20 sampled_group_peak_rss_kb=63544 max_process_vmhwm_kb=62692
```

`rc=20` is the residual exit code; the cap did not fire (`max_process_vmhwm_kb=62692`
under 6 G).  Only one capture was run: goal 0 did not close, so the brief's
conditional "if a second capture remains, attempt the two `ensures`" is not
triggered.  Two captures were permitted; one was spent.

## 6. `list-goals` (verbatim headers, `.bench/xcii220/final/list-goals.txt`)

The `GOALS`/`GOAL` headers, elided for width (full lines in
`.bench/xcii220/final/list-goals.txt`):

```
GOALS 3
GOAL index=0 hypotheses=221 conclusion=exists n' z. (&0 <= &(val sum_s5) + &18446744073709551616 * &(val sum_s6) + …  [elided]
GOAL index=1 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ …  [elided]
GOAL index=2 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ …  [elided]
```

PC targets (pre -> post): index 0 is the inner-body accumulator congruence
(`pc + 80 -> pc + 112`, 221 hypotheses); index 1 is the inner entry
(`pc + 16 -> pc + 80`); index 2 is the inner exit (`pc + 16 -> pc + 132`).
This is what the brief assumed: **goal 0 is the accumulator and the two `ensures`
are the rest.**

## 7. Honest status of the accumulator

- It is **not closed**.  Goal 0 is the `EQUAL_FROM_CONGRUENT_REAL` congruence
  `exists n' z. <bounds> /\ integer ((A' - RHS)/2 pow n' + z)`.
- The count is 3 in XCII.216 and 3 here.  The count did **not** drop; the *content*
  of goal 0 changed from the reverted raw body premise (snapshot `088d74c9`) to
  the actual accumulator (snapshot `0258bdb0`, `31923` B, 221 hypotheses).  This
  is a content advance, verified by `list-goals`, not a count win.
- The path to close it is the solver's order (`c1`, `c3`, `c5`) with a reindexing /
  memory-preservation bridge from `s1` to `s8` (the retained `MAYCHANGE` list omits
  `memory`, but no pointwise read transport is in the hypothesis set and the
  bigdigit bridge does not rewrite the goal).  That is a dedicated proof, not a
  tactic-order change.

## 8. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          23          82           0          21         102
Swap:            125          37          87
$ cat /proc/pressure/memory
some avg10=0.76 avg60=0.28 avg300=0.26 total=1106640517
full avg10=0.76 avg60=0.28 avg300=0.25 total=1095600794
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  150G  89% /mnt/1tb_kingston
```

Immediately before the capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          81           0          19         100
Swap:            125          35          89
$ cat /proc/pressure/memory
some avg10=0.07 avg60=0.06 avg300=0.01 total=1106734813
full avg10=0.02 avg60=0.02 avg300=0.00 total=1095660262
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  150G  89% /mnt/1tb_kingston
```

Available memory (~100 G) is far above 3× the 6 G cap; disk had 150 G free.  All
proof/probe runs went through `tools/cap.sh` at 6 G, one at a time.

## 9. Validation (actual output)

- `cargo test --offline` — `rc=0`; every `test result:` line is `ok` (147 result
  lines; no `FAILED`, no `error`). Log `.bench/xcii220/cargo-test.log`.
- `cargo clippy --offline --all-targets -- -D warnings` — `rc=0`,
  `Finished … in 10.20s`. Log `.bench/xcii220/cargo-clippy.log`.
- `cargo test --offline --test xcii220_accumulator` — `2 passed; 0 failed`.

## 10. Files changed

```
 M src/tools/emit.rs
?? tests/xcii220_accumulator.rs
```

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3`, or
`.bench/s2n-bignum-bench` change.  `.bench/` artifacts are git-ignored.

## 11. Stop condition

Stopped after the one decisive capture.  Exact goals: the three in §6 (goal 0 the
accumulator congruence; goals 1/2 the two inner `ensures`).  The `ensures` were
not attempted because goal 0 did not close, so the second permitted capture was
not needed.
