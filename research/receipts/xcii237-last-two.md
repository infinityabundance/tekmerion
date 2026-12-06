# XCII.237 — the last two `madd` residuals (T11.44.3/.4)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `7944435f1147bc644fd5701878bc73a446a78086`
- Deliverable: route goal 1 (zero-trip outer conservation) through the frame
  certificate's ledger instead of a fresh `CONSERV_ZERO` template; attempt the
  goal-0 (inner-prologue) `z[i]` memory transport; re-capture; report exactly.
- **Result, in one line: the capture is still `Residual` at two subgoals, but
  goal 1 is narrowed from the conjunction `word_add (word i) 1 = word (i+1) /\
  (conservation)` to the *pure* conservation equation — the `word_add` conjunct
  is discharged — and the conservation is now consulted through
  `carrier_ledger_from_certificate` (discovered ledger
  `correction 1, z 1, sum 1, weight 2 EXP (64 * i)`).  The certificate chain does
  **not** attach: it is stated at the pre-store pass `i`, the residual is the
  post-store state at `i + 1` with the pre-store `I i` premise erased by
  `DISCARD_OLDSTATE_TAC`, so the precise mismatch is recorded and the route is
  stopped.  Goal 0 is unchanged and is not closable within the write set (its
  accumulator needs the prologue carry-chain facts that the pinned
  `ARM_ACCSTEPS_TAC` discards).  No evaluator is run (the capture is not
  `Closed`), and no judge `OK`/`PROFILE` is claimed.**

## 1. What changed (`src/tools/emit.rs`, `inner_padown_close_checked` only)

The zero-trip branch (`label_zero`) previously ended with

```
... REWRITE_TAC[ADD_CLAUSES; SUB_REFL] THEN
    TRY (MATCH_MP_TAC CONSERV_ZERO) THEN ASM_REWRITE_TAC[]
```

`MATCH_MP_TAC CONSERV_ZERO` cannot apply to the goal, because the zero-trip
postcondition is the *conjunction*
`word_add (word i) (word 1) = word (i+1) /\ (I at i+1)`, whose conclusion is not
`CONSERV_ZERO`'s single equation.  The whole conjunction was therefore left
open.

The new tail is built in two pieces:

1. **`zero_word_step`** proves the arithmetic conjunct *first and
   independently*:
   `val (word_add (word i) (word 1)) = i + 1` (via `VAL_WORD_ADD`, `VAL_WORD`,
   `MOD_LT`, with `i < p` and `p < 2 EXP 64`), then closes
   `word_add (word i) (word 1) = word (i+1)` by `REWRITE_TAC[GSYM VAL_EQ]`.
   The residual therefore loses that conjunct.
2. **`zero_conserv`** consults the frame certificate's ledger — the same
   `carrier_ledger_from_certificate` the exit's P3 uses — and emits a
   `CONSERV_ZERO` chain whose comment carries the discovered coefficients and
   weight:

   ```
   (* zero-trip conservation: certificate ledger
      (correction 1, z 1, sum 1, weight 2 EXP (64 * i)) *)
   ((CONJ_TAC THENL
       [ <zero_word_step> ;
         TRY (REWRITE_TAC[GSYM EXP_MULT] THEN MATCH_MP_TAC CONSERV_ZERO) ])
    ORELSE ALL_TAC)
   ```

   It is `TRY`-guarded and `ORELSE ALL_TAC`-guarded: if the chain cannot attach
   or the arithmetic close fails, the previous residual is restored, never
   enlarged.  It deliberately uses **neither** `FAIL_TAC` (XCII.185 control)
   **nor** `THEN NO_TAC` (XCII.226 control); `MATCH_MP_TAC` is itself
   all-or-nothing (it matches the whole conclusion or raises), so `TRY` reverts
   exactly.

The artifact changes from `0b92f6e8…` / 436247 B (XCII.224/226) to
`83838b1a…` / 437404 B.  `src/tools/emit.rs` was restored from `HEAD` and the
change was spliced programmatically (the editor reflowed the whole file on save;
restoring keeps the diff at **51 insertions, 1 deletion, 3 hunks** — see §8).

## 2. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          46          66           0          13          78
Swap:            125          79          46
$ cat /proc/pressure/memory
some avg10=0.27 avg60=1.04 avg300=1.62 total=1174824148
full avg10=0.26 avg60=0.99 avg300=1.52 total=1160366506
```

Immediately before the capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          41          73           0          11          83
Swap:            125          92          33
$ cat /proc/pressure/memory
some avg10=0.06 avg60=0.93 avg300=1.64 total=1188012168
full avg10=0.06 avg60=0.92 avg300=1.56 total=1172663383
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  135G  90% /mnt/1tb_kingston
```

Available memory (83 G) is far above 3× the 6 G cap; disk had 135 G free.  One
capture was run, at 6 G, one at a time, with no other proof build running.

## 3. The capture (verbatim)

Command (the brief's):

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii237/final
```

Verbatim lines (stdout):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii237/final/emitted.tactic bytes=437404 sha256=83838b1aa90a5671110da1d042e33373eeceb929ed1475c6aa785df7991b0a1a
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"9c3b9b49271ea62d604ae385a39d3802efc355e3469ed533e5655aff43784d58","subgoals":2,"snapshot_sha256":"ee306f2470ec6df9bd6dbd16d92bb96f509d1fb0983fd9feeeab40f1dcb219a8","snapshot_bytes":10734,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=57816 rc=20 sampled_group_peak_rss_kb=39752 max_process_vmhwm_kb=119544
```

`=== capture exit rc=0 ===` and no `===TACTIC EXCEPTION===` appears in
`.bench/xcii237/final/emitted.console`.  `rc=20` is the residual exit code.

The final tree's `emit` reproduces the captured artifact byte-for-byte:

```
$ sha256sum .bench/xcii237/check3.tactic .bench/xcii237/final/emitted.tactic
83838b1aa90a5671110da1d042e33373eeceb929ed1475c6aa785df7991b0a1a  .bench/xcii237/check3.tactic
83838b1aa90a5671110da1d042e33373eeceb929ed1475c6aa785df7991b0a1a  .bench/xcii237/final/emitted.tactic
```

(The capture's own internal cap line, from `.bench/xcii237/final/emitted.console`,
is `cap.sh: group=58548 rc=0 sampled_group_peak_rss_kb=191028
max_process_vmhwm_kb=191028`.)

## 4. `list-goals` (`.bench/xcii237/final/list-goals.txt`), verbatim

```
GOALS 2
GOAL index=0 hypotheses=43 conclusion=val (read X6 s16) + 2 EXP 64 * val (read X7 s16) + 2 EXP (2 * 64) * val (read X8 s16) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s16) /\ h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ word_add (word_shl (if n <= val (word_add (word i) (word 1)) then word_sub (word_add (word i) (word 1)) (word n) else word 0) 3) (word x) = word_add (word x) (word (8 * (MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n))))) /\ word_add (word_shl (word_sub (word i) (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1) else word m)) 3) (word y) = word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8)) /\ word_sub (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1) else word m) (if n <= val (word_add (word i) (word 1)) then word_sub (word_add (word i) (word 1)) (word n) else word 0) = word (MIN (i + 1) m - ((i + 1) - n))
GOAL index=1 hypotheses=44 conclusion=2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X7 s15) + val (read X6 s15)) + read (memory :> bytes (word z,8 * p)) s15 = c + nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15)))
```

Compare XCII.226's goal 1, which was

```
GOAL index=1 hypotheses=44 conclusion=word_add (word i) (word 1) = word (i + 1) /\ 2 EXP (64 * (i + 1)) * (...) + read (...) = c + nsum ...
```

Goal 1 no longer carries the `word_add` conjunct: it is the pure conservation.
Goal 0's conclusion is byte-identical to XCII.226 (43 hypotheses, same
six-conjunct term).  The snapshot moves `d3d73df5…` / 10780 B →
`ee306f24…` / 10734 B (goal 1 narrowed; goal 0 unchanged).

## 5. Goal 1 — the certificate route (status: **did not attach; mismatch recorded**)

The ledger `carrier_ledger_from_certificate` returns is `Discovered`:
`correction 1, z 1, sum 1, weight 2 EXP (64 * i)` (the discovered
`D_T I = W*(pass)` shape).  The emitted chain is that ledger's `CONSERV_ZERO`
application, not a fresh template, and it is emitted (the capture artifact
contains the marker and the guarded chain).

It does **not** close, for these reasons, which are the recorded mismatch:

1. **Different state.**  `CONSERV_ZERO`'s premise is
   `B^i*C + (B^i*Zi + rest) = c + S`, i.e. the outer invariant `I(i)` at the
   *pre-store* state.  The zero-trip residual is at the *post-store* state
   `s15`: the store `str x6,[z,k,lsl#3]` is step 11 and is the first instruction
   that changes `read (memory :> bytes (word z,8*p))`.  `ARM_ACCSTEPS_TAC`'s
   `DISCARD_OLDSTATE_TAC` erases the pre-store `I(i)` at that step, and none of
   the 44 residual hypotheses is `I(i)` or the `B^i*Zi + rest` decomposition.
   The chain's premise is absent.
2. **Different pass.**  The certificate's weight is `2 EXP (64 * i)` (pass `i`);
   goal 1 is at `i + 1` (`2 EXP (64 * (i + 1))`).  The bridge `W' = B*W` is
   `NESTED_CONSERVATION`'s job and likewise needs the `I(i)` premise.
3. **Conclusion shape.**  The goal's destination term is the whole-array
   `read (memory :> bytes (word z,8 * p)) s15`, not `B^i*znew + rest`; the
   second summand is a `read`, not a `+`, so `MATCH_MP_TAC CONSERV_ZERO` cannot
   unify its conclusion with the goal.  The `TRY` therefore reverts the chain
   and the residual is left unchanged (rather than enlarged).

So goal 1 did **not** come from the certificate; the route is stopped here, per
the brief's §A.2.  Supplying the missing `I(i)` premise would require the
pre-store arithmetic to survive the store, which the pinned zero-trip stepper
(`ARM_ACCSTEPS_TAC ... (11--15)`, `tests/xcii224_ensures.rs`) prevents within
this brief's write set.

## 6. Goal 0 — the `z[i]` transport (status: **transport not the obstruction; the accumulator is not closable in scope**)

Goal 0 is unchanged (43 hypotheses, the six-conjunct term of §4).

- The transport `read (bytes64 z[i]) s16 = read (bytes64 z[i]) s0` **is**
  derivable from hypothesis 40, `MAYCHANGE [PC] ,, … ,, MAYCHANGE [X15] s0 s16`
  — `memory` is absent from the frame list, so every memory read is preserved
  (`MAYCHANGE` is `ASSIGNS` folded over the listed components with `(=)` at the
  tail; a read of a component orthogonal to all of them is unchanged).  It is
  **not** the missing piece.
- The binding obstruction is the accumulator conjunct
  `val X6 + B*val X7 + B²*val X8 = B*h0 + l0 + val (read (bytes64 z[i]) s16)`.
  It is the `adds/adcs/adc` carry chain carried into `X6/X7/X8`.  The facts that
  instantiate it (`sum_s2`, `carry_s2`, `sum_s3`, `carry_s3`, …) are produced by
  `ACCUMULATE_ARITH_TAC` inside `ARM_ACCSTEPS_TAC` and erased by
  `DISCARD_OLDSTATE_TAC` after each step; the residual carries none of them.
- The bounds `h0 < 2 EXP 64` and `l0 < 2 EXP 64` are also unprovable from the
  residual: the entry-ghost bindings (`h0 = val (read X7 s_entry)`,
  `l0 = val (read X6 s_entry)`) mention the pre-prologue state and are erased
  when the prologue writes `X6/X7`.  A `REPEAT CONJ_TAC` split would therefore
  leave *more* goals (accumulator + both bounds), which is a count regression
  and is not done.

Closing goal 0 needs the keep-step nomination the brief suggests, which requires
replacing the prologue's `ARM_ACCSTEPS_TAC … (1--10)` / `(11--16)` with
`ARM_VACCSTEP_KEEP_TAC` (as XCII.221 did for the body's `s8`/`s1`).  That
emission is pinned by `tests/xcii224_ensures.rs` (`ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [`,
`] (1--10) THEN`, `] (11--16) THEN`, and "no `ARM_VACCSTEPS_TAC`"), and that test
is outside this brief's write set.  Goal 0 is therefore not closed, and the
transport alone does not advance it.

## 7. Validation (actual output, final spliced tree)

- `cargo test --offline` — `rc=0`; `161` `test result: ok` blocks; no
  `test result: FAILED`; no `panicked`, no `error[`.  Log
  `.bench/xcii237/cargo-test-spliced.log`.
- `cargo clippy --offline --all-targets -- -D warnings` — clean:
  ```
      Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
      Finished `dev` profile [unoptimized + debuginfo] target(s) in 15.88s
  cap.sh: group=128919 rc=0 sampled_group_peak_rss_kb=1710820 max_process_vmhwm_kb=757652
  ```
- `cargo test --offline --test xcii237_last_two` — 3 passed; 0 failed.
- The default artifact reproduces the captured one byte-for-byte
  (`83838b1a…` / 437404 B, §3).

## 8. No whole-file reflow

The editor reflowed `src/tools/emit.rs` on save (a 962/605-line diff, 271
hunks).  Per `AGENTS.md`, `HEAD` was restored (`git show HEAD:src/tools/emit.rs`)
and the same two replacements were spliced with `.bench/xcii237/splice.py`.
Final `git diff --stat`:

```
 src/tools/emit.rs | 52 +++++++++++++++++++++++++++++++++++++++++++++++++++-
 1 file changed, 51 insertions(+), 1 deletion(-)
```

3 hunks, all inside `inner_padown_close_checked`'s zero-trip region.

## 9. Files changed

```
 M src/tools/emit.rs                    (inner_padown_close_checked only: zero-trip tail)
?? tests/xcii237_last_two.rs            (new: pins the narrowing + ledger wiring + controls)
?? research/receipts/xcii237-last-two.md (this file)
```

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3`, or
`.bench/s2n-bignum-bench` change.  `.bench/` artifacts are git-ignored.

## 10. Stop condition

One capture was run (the brief allows at most three).  Exact residual goals: the
two in §4.  Goal 1 is **narrowed** to the pure outer conservation (the
`word_add` conjunct is discharged) and the certificate ledger is consulted but
does not attach (precise mismatch in §5).  Goal 0 is **unchanged** and not
closable within the write set (§6).  The count is **2**.  No judge `OK` or
`PROFILE` line is claimed; the evaluator was not run because the capture is not
`Closed`.
