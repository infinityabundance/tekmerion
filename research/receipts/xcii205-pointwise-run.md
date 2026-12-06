# XCII.205 — running the pointwise destination-frame close (goal 2)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `bc90d61` (`XCII.204: type-safe pointwise-frame block,
  compile-checked but not yet captured`)
- Predecessors: `research/receipts/xcii204-pointwise.md`,
  `research/receipts/xcii203-keep-step.md`
- Deliverable: execute the type-safe pointwise block that XCII.204 only
  compiled, report which of the four conjuncts of goal 2 close, and fix the
  encoding if it reverts.
- Result, in one line: **conjuncts 1, 2 and 3 closed under both captures; the
  block failed on conjunct 4 for a single, now-identified reason — `hd
  (type_vars_in_term …)` raised on an empty type-variable list, and the outer
  `TRY` reverted. The guard was fixed and a local HOL replay on the exact
  151-hypothesis goal-2 context closed conjunct 4 (`DECOMP2: OK`). A harness
  capture of the final guard was not run: the brief caps this experiment at two
  captures, and both were spent.**

The block was never "wrong mathematics".  It failed on two encoding defects,
both now fixed in `src/tools/emit.rs`:

1. `hd (type_vars_in_term t)` on a term whose state type is already fixed by
   `read (memory :> …) s1` (the list is empty).  This is the failure both
   captures hit; the `TRY` hid it.
2. After (1), `CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE` would still
   report `No match`, because `NSUM_DELETE`'s conclusion wants the `f a`
   beta-redex, not the pre-reduced limb.  Demonstrated below with a local proof
   (`OLD: FAIL Failure("MATCH_MP_TAC: No match")`).

## Lemma-name verification (before capturing)

All names the close uses exist in the sealed environment.  The two that are not
in the prelude are inlined into the `madd` answer from
`tools/madd_prelude_check.ml`, which is why the emitted tactic (not the prelude)
contains them.

| name | where | statement (abbreviated) |
|---|---|---|
| `VAL_BOUND` | `.bench/xcii34/gen/x25_prelude_arm.ml:8656` | `!w:N word. val w < 2 EXP dimindex(:N)` |
| `WORD_VAL` | `.bench/xcii34/gen/x25_prelude_arm.ml:8542` | `!w:N word. word(val w) = w` |
| `VAL_WORD` | `.bench/xcii34/gen/x25_prelude_arm.ml:8559` | `!n. val(word n) = n MOD 2 EXP dimindex(:N)` (present; not used) |
| `WITHIN_ARRAY_POINTWISE` | `tools/madd_prelude_check.ml:261` | `8*p < 2 EXP 64 /\ i < p ==> !j. … ==> nonoverlapping …` |
| `NONOVERLAPPING_IMP_SMALL_2` | `.bench/xcii34/gen/x25_prelude_arm.ml:19354` | `nonoverlapping_modulo n … ==> len1 + len2 <= n` |
| `READ_OVER_WRITE_ORTHOGONAL_TAC` | `.bench/xcii34/gen/x25_prelude_arm.ml:27260` | tactic |
| `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` | `tools/madd_prelude_check.ml:310` | the frame lemma instantiated at relation (4) |
| `NSUM_DELETE` | `.bench/hol-light-stamp3/iterate.ml:1441` | `!f s a. FINITE s /\ a IN s ==> f a + nsum (s DELETE a) f = nsum s f` |
| `BIGNUM_FROM_MEMORY` | `.bench/xcii34/gen/x25_prelude_arm.ml:42895` | `bignum_from_memory(a,k) s = nsum {i|i<k} (… 2 EXP (64*i) * val(read …))` |

`WITHIN_ARRAY_POINTWISE` and `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` are **absent**
from `x25_prelude_arm.ml` and `x25_defs.ml`; they are present in
`tools/madd_prelude_check.ml` and are inlined into the emitted tactic (verified:
`grep -c "let WITHIN_ARRAY_POINTWISE" emitted.tactic` = 1,
`grep -c "let BIGNUM_FROM_MEMORY_POINTWISE_FRAME" emitted.tactic` = 1).

## Resource guards

`free -g` and `cat /proc/pressure/memory` immediately before capture 1:

```
               total        used        free      shared  buff/cache   available
Mem:             125          20          75           0          29         104
Swap:            125          28          96
some avg10=0.00 avg60=0.00 avg300=0.01 total=1083529293
full avg10=0.00 avg60=0.00 avg300=0.00 total=1073635179
/dev/nvme1n1p1  1.3T  1.1T  154G  88% /mnt/1tb_kingston
```

Immediately before capture 2:

```
               total        used        free      shared  buff/cache   available
Mem:             125          21          90           0          15         104
Swap:            125          28          96
some avg10=0.00 avg60=0.06 avg300=0.02 total=1083678003
full avg10=0.00 avg60=0.03 avg300=0.00 total=1073723986
/dev/nvme1n1p1  1.3T  1.1T  153G  88% /mnt/1tb_kingston
```

Available memory (104 G) is far above 3× the 3 G cap; disk had ≥153 G free.
Both captures ran through `tools/cap.sh` at 3 G, one at a time, no other proof
build running.  These are the only two capture runs in this experiment.

The command (identical for both attempts; only the emitter text differed):

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii205/final
```

Both attempts share `--workdir .bench/xcii205/final`, so capture 2 overwrote
capture 1's artefacts; the `emitted.tactic` in that directory now has capture 2's
hash.  Each capture's own hash is quoted below.

## Capture 1 — the XCII.204 block, executed

Verbatim (the block is exactly the one XCII.204 compiled; the decomposition
still had `let tv = hd (type_vars_in_term tm) in …` and
`CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii205/final/emitted.tactic bytes=403727 sha256=c395fd41b6c19d36d48fe76d4a4084e4aabbee4ec5c4e93be426f6c41d33e477
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"95578b7be02a62e03a545e86db330ded00f8a84f4d4869f1f251b11916c66b9d","subgoals":6,"snapshot_sha256":"934dffb4c3058fae4c70e864b7605546b1cfbb3380c43848c9b52876e155930d","snapshot_bytes":38104,"verified_close":false}
EMITTED_SUBGOALS=6
cap.sh: group=1549629 rc=20 sampled_group_peak_rss_kb=145524 max_process_vmhwm_kb=140752
```

No `===TACTIC EXCEPTION===`: the failure was caught by the block's own `TRY`.

### Which conjuncts closed

The snapshot differs from XCII.203/204 (`8fbe7e86…` → `934dffb4…`), so the
split fired.  `capture_outcome list-goals` on the residual gives `GOALS 6`, and
goal 2 is now **only conjunct 4** — the existential and the other three
conjuncts are gone:

```
GOALS 6
GOAL index=2 hypotheses=151 conclusion=bignum_from_memory (word z,p) s1 = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost
```

| conjunct | goal-2 clause | status in capture 1 |
|---|---|---|
| 1 | `val (read X6 s1) < 2 EXP 64` | **closed** (`VAL_BOUND`; no residual) |
| 2 | `read X6 s1 = word (val (read X6 s1))` | **closed** (`WORD_VAL`; no residual) |
| 3 | `!j. j < p /\ ~(j = i) ==> read … s5 = read … s1` | **closed** (the destination-limb equality; no residual) |
| 4 | `bignum_from_memory (word z,p) s1 = 2 EXP (64*i) * val(read … s1) + Rghost` | **remains as goal 2** |

The remaining five goals are unchanged (goals 0, 1, 3, 4, 5 of the XCII.203
residual); goal 2 is the sole pointwise residual.

## Capture 2 — first decomposition fix; byte-identical residual

Capture 2 changed the decomposition to dispatch `NSUM_DELETE` on a beta-redex
and kept the unguarded `hd (type_vars_in_term …)`.  Verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii205/final/emitted.tactic bytes=404130 sha256=9bee0bda07f98c0883ec6a72f4012a99b23fe73246d96656a35da932ad8707a2
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"ad7fd1c56dc08d2b7869a3c4d1c3ee17b7ad4981c333c141e60689a2d87d48e1","subgoals":6,"snapshot_sha256":"934dffb4c3058fae4c70e864b7605546b1cfbb3380c43848c9b52876e155930d","snapshot_bytes":38104,"verified_close":false}
EMITTED_SUBGOALS=6
cap.sh: group=1560609 rc=20 sampled_group_peak_rss_kb=141288 max_process_vmhwm_kb=136492
```

The snapshot sha256 `934dffb4…` is **identical** to capture 1: the decomposition
change altered nothing observable, because the block failed before it reached
the changed tactic.

## Why both captures reverted on conjunct 4

The closing term is embedded in a quotation:
`` `2 EXP (64*i) * val (read (memory :> bytes64 …) s1) + …` ``.  The component
`read (memory :> bytes64 …) s1` fixes `s1`'s type, so the parsed term has **no**
type variables.  The emitted block then computed `hd (type_vars_in_term t)`,
which raises `Failure "hd"` on an empty list; the enclosing `TRY` caught it and
left conjunct 4 unchanged.

A direct HOL probe (`probe3`) on the emitted `tm`/`tb` terms, verbatim:

```
mid_tyvars=0
beta_tyvars=0
hd_on_mid: FAIL Failure("hd")
```

This is the whole reason capture 2 was byte-identical to capture 1.

### The latent second defect

After the `hd` guard, the original decomposition's
`CONV_TAC SYM_CONV THEN MATCH_MP_TAC NSUM_DELETE` still cannot match:
`NSUM_DELETE`'s conclusion is `f a + nsum (s DELETE a) f = nsum s f`, and HOL
does not beta-normalise while matching, so its `f a` never unifies with the
pre-reduced limb `fi`.  A local proof of the abstract identity (no context)
shows both the defect and the fix, verbatim:

```
OLD: FAIL Failure("MATCH_MP_TAC: No match")
FIXED: OK
EQTRANS: OK
NESTED: OK
```

where `FIXED` uses `(λj.…) i` with `GSYM NSUM_DELETE` + `BETA_TAC`, and `NESTED`
is the exact `EQ_TRANS` shape the emitter now emits.

## The fix (as emitted)

`src/tools/emit.rs`, inside `render_derived_exit_tactic_with_carrier` only; the
pointwise decomposition string now:

- guards the type instantiation so an empty type-variable list is a no-op:

```
let sv = find (fun v -> fst (dest_var v) = "s1") (frees w) in
let ty = type_of sv in
let fix t = match type_vars_in_term t with [] -> t | tv::_ -> inst [(tv,ty)] t in
let tm' = fix tm in let tb' = fix tb in
```

- proves the pre-store decomposition through a beta-redex the lemma can match,
  then lowers it back to the literal limb:

```
(MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tm' THEN CONJ_TAC THENL
  [ REWRITE_TAC[BIGNUM_FROM_MEMORY] THEN
    MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tb' THEN CONJ_TAC THENL
      [ MATCH_MP_TAC (GSYM NSUM_DELETE) THEN
        REWRITE_TAC[FINITE_NUMSEG_LT; IN_ELIM_THM; AND_CLAUSES] THEN ASM_REWRITE_TAC[];
        BETA_TAC THEN REWRITE_TAC[] ];
    ASM_REWRITE_TAC[] ]) (asl,w)
```

The outer witness is unchanged (`dest_exists` + `mk_var (pre_state, type_of v)`),
and the literal `fi` is kept in `tm`, so the pre-store limb is still named in the
emission.  The change is confined to the pointwise block (`git diff --stat`:
`10 +++++++++-`, 9 insertions, 1 deletion).

## Direct check on the exact goal-2 context (local, not a capture)

To avoid a third capture, the four-conjunct residual's **151 hypotheses and its
conclusion** were extracted verbatim from `capture_outcome list-goals` and
rebuilt as a nested implication, then the emitted decomposition tactic was run
with `prove` on that goal.  Verbatim result:

```
DECOMP2: OK
```

i.e. conjunct 4, under exactly the hypotheses the harness exposed, is proved by
the final emitted decomposition.  This is a kernel-checked local proof, not a
harness subgoal count.

## Conjunct status (summary)

| conjunct | capture 1 | capture 2 (first fix) | final guard (local exact-context replay) |
|---|---|---|---|
| 1 `VAL_BOUND` | closed | closed | emitted, unchanged |
| 2 `WORD_VAL` | closed | closed | emitted, unchanged |
| 3 `forall j` destination-limb equality | closed | closed | emitted, unchanged |
| 4 pre-store decomposition | remained (goal 2) | remained (byte-identical) | **`DECOMP2: OK`** |

No harness close of conjunct 4 is claimed.  What was *observed* in the harness
is captures 1 and 2 above; what was *proved* is the local exact-context replay.

## Exact residual of the failure (verbatim)

After both captures, `capture_outcome list-goals --transcript
.bench/xcii205/final/emitted.console` reports `GOALS 6`; the pointwise residual
is exactly:

```
GOAL index=2 hypotheses=151 conclusion=bignum_from_memory (word z,p) s1 = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + Rghost
```

The 151 hypotheses are the XCII.203 context (e.g. `i < p`, `ALL (nonoverlapping
(word z,8 * p)) [word pc,148; word x,8 * m; word y,8 * n]`,
`nsum ({j | j < p} DELETE i) (…) = Rghost`).  No address/non-overlap fact is
missing: conjunct 3's `8*p < 2 EXP 64` is derivable from the destination
`ALL (nonoverlapping …)` hypothesis via `NONOVERLAPPING_IMP_SMALL_2`, which is
why conjunct 3 closed.

## Subgoal-count accounting

- XCII.203 / XCII.204 baseline: `6`, snapshot `8fbe7e86…` (goal 2 is the whole
  four-conjunct existential).
- XCII.205 capture 1: `6`, snapshot `934dffb4…` (goal 2 is **only conjunct 4**;
  conjuncts 1–3 closed and the existential was discharged, so the count stayed
  at 6 by coincidence of one existential going out and one conjunct staying).
- XCII.205 capture 2: `6`, snapshot `934dffb4…` identical (first fix reverted
  at `hd`).
- A harness capture of the final guard would be expected to report `5` (goal 2
  closed).  That number is a **prediction**, not an observation; the run was not
  performed because the brief caps the experiment at two captures.

## Tree state

`git --no-optional-locks status --porcelain`:

```
 M src/tools/emit.rs
?? tests/xcii205_pointwise_run.rs
?? research/receipts/xcii205-pointwise-run.md
```

`git diff --stat` for `src/tools/emit.rs`:

```
 src/tools/emit.rs | 10 +++++++++-
 1 file changed, 9 insertions(+), 1 deletion(-)
```

No prelude file, no `.bench/hol-light-stamp3`, no `arith_derive/*`, no
`capture_outcome.rs`, no `coverage.csv`, no `TODO.md`, no HOL sources, and no
`.bench/s2n-bignum-bench` was changed.  `.bench/` remains git-ignored.

## Validation (actual output)

Compile-only check of the emitted tactic (mirrors the harness's compile step;
`capture.exe` is not executed):

```
capture_compile_rc=0
```

`tools/cap.sh 12G -- cargo test --offline` (tail):

```
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s   (xcii205_pointwise_run)
...
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s   (xcii99_windows_region)
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.40s   (doc-tests)
cap.sh: group=1587151 rc=0 sampled_group_peak_rss_kb=4743608 max_process_vmhwm_kb=2030732
```

The new suite:

```
running 5 tests
test the_decomposition_instantiates_only_remaining_type_variables ... ok
test the_decomposition_dispatches_nsum_delete_on_the_beta_redex ... ok
test the_three_direct_conjuncts_remain_emitted ... ok
test the_outer_witness_remains_goal_derived ... ok
test the_pre_store_limb_literal_survives_the_guard ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.00s
cap.sh: group=1597085 rc=0 sampled_group_peak_rss_kb=1571620 max_process_vmhwm_kb=770696
```

## Next step

Run one more harness capture with the final guard and read the subgoal count.  If
the prediction holds, goal 2 disappears and the residual is `GOALS 5` (goals 0,
1, 3, 4, 5).  Conjunct 4 is already kernel-proved on the exact 151-hypothesis
context (`DECOMP2: OK`); the remaining run is confirmation, not new mathematics.
This was not performed here because the brief limits the experiment to two
captures.
