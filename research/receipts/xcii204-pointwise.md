# XCII.204 — pointwise destination-frame witness (goal 2)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `8afd6ce` (`XCII.203: keep-step equations inline …`)
- Predecessors: `research/receipts/xcii203-keep-step.md`,
  `research/receipts/xcii199-inner-witness.md`
- Deliverable: instantiate goal 2 (the pointwise destination frame) with the
  pre-store state, split its four conjuncts so each is separately observable,
  and try to close them.
- Result: **no conjunct was observed to close.** Both permitted captures were
  consumed by encoding defects in the new block, not by the mathematics:
  capture 1 malformed the witness term (`val (…) s1`), capture 2 hit
  `EXISTS_TAC`'s exact-type check on a bare, type-polymorphic `s1`; the outer
  `TRY` swallowed the failure, so the residual is byte-identical to the
  XCII.203 baseline. The emitter is now fixed (goal-derived
  `mk_var (pre_state, type_of v)`) and `tests/xcii204_pointwise.rs` pins the
  corrected emission, but a third capture was **not** run: the brief caps the
  experiment at two.

## What goal 2 is, and where it is produced

`render_derived_exit_tactic_with_carrier` renders the exit arithmetic.  Its
frame premise is

```
read (memory :> bytes (word z,8 * p)) s5 = 2 EXP (64 * i) * val (read X6 s1) + Rghost
```

and its proof applies `MATCH_MP_TAC BIGNUM_FROM_MEMORY_POINTWISE_FRAME`
(`src/tools/emit.rs`, relation (4)'s application).  `s` — the pre-store state —
does not occur in that lemma's conclusion, so HOL's `MATCH_MP_TAC` runs
`SIMPLE_CHOOSE` on the antecedent-only variable and leaves the antecedent as a
genuine existential:

```
exists s.
  val (read X6 s1) < 2 EXP 64 /\
  read X6 s1 = word (val (read X6 s1)) /\
  (!j. j < p /\ ~(j = i) ==>
       read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s5 =
       read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s) /\
  bignum_from_memory (word z,p) s =
    2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) + Rghost
```

The derived witness is the pre-store state the exit arithmetic already names
(`s1`).  The new block appends, after the frame rewrite:

```
TRY ((fun gl -> let v = fst (dest_exists (snd gl)) in
        EXISTS_TAC (mk_var ("s1", type_of v)) gl)
     THEN REPEAT CONJ_TAC THENL
      [ TRY (VAL_BOUND for the low word);
        TRY (WORD_VAL);
        TRY (rewind the kept step equations, derive 8*p < 2 EXP 64 from the
             specification's ALL (nonoverlapping …), get the intra-array
             non-overlap from WITHIN_ARRAY_POINTWISE, then
             READ_OVER_WRITE_ORTHOGONAL_TAC);
        TRY (pre-store decomposition: BIGNUM_FROM_MEMORY, NSUM_DELETE, the
             DELETE-sum ghost hypothesis) ])
```

The witness is derived from the goal's bound-variable type
(`mk_var (pre_state, type_of v)`) so it keeps the emitter's state number **and**
the state type without hard-coding `armstate`/`x86state`.  The seven-argument
`render_derived_exit_tactic` still passes `emit_pointwise = false`, so the
XCII.199 negative (no witness on the uninstantiated path) is preserved.

The decomposition's middle term (`fi + nsum (… DELETE i) …`) is quoted with a
bare `s1`, which would parse type-polymorphic.  A type-polymorphic `s1` is a
*different variable* from the goal's concrete pre-store state, so the `nsum`
would not match the ghost hypothesis `nsum (… DELETE i) … = Rghost`.  The
emitted tactic therefore reads the pre-store variable's type from the goal and
re-types the quoted term:

```
(fun (asl,w) ->
   let tm = `MID` in
   let tv = hd (type_vars_in_term tm) in
   let sv = find (fun v -> fst (dest_var v) = "s1") (frees w) in
   let tm' = inst [(tv, type_of sv)] tm in
   (MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC tm') (asl,w))
```

`type_vars_in_term`/`inst` are the term-level type functions (the type-level
`tyvars`/`dest_tyvar` do not apply to a term, and `inst` takes a
`(hol_type * hol_type) list`).

## Resource guards

`free -g` and `cat /proc/pressure/memory` immediately before capture 1:

```
               total        used        free      shared  buff/cache   available
Mem:             125          20          71           0          35         105
Swap:            125          28          96
some avg10=0.00 avg60=0.00 avg300=0.00 total=1082698693
full avg10=0.00 avg60=0.00 avg300=0.00 total=1072961806
```

Immediately before capture 2:

```
               total        used        free      shared  buff/cache   available
Mem:             125          20          71           0          35         105
Swap:            125          28          96
some avg10=0.00 avg60=0.00 avg300=0.00 total=1082699349
full avg10=0.00 avg60=0.00 avg300=0.00 total=1072961888
```

Available memory (105 G) is far above 3× the 3 G cap; disk had 153 G free
(`/dev/nvme1n1p1 … 153G`).  Both captures ran through `tools/cap.sh` at 3 G, one
at a time, no other build running.  These are the only two capture runs.

The command (identical for both):

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii204/final
```

## Capture 1 — malformed witness term (tactic exception)

Verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii204/final/emitted.tactic bytes=403463 sha256=d263f03d0b8eb5e097b7c5b223a6b6ced7124d5dcbcf61ecc484a598748733b7
=== capture exit rc=0 ===
===TACTIC EXCEPTION===
Failure("typechecking error (initial type assignment): val has type (N)word->num, it cannot be used with type (?383295)word->_->num")
===RESIDUAL===
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"1c428b64306a7d882b71dec0c6db11e282d6d0555382e5fd1c3e03dd220112b9","reason":"Failure(\"typechecking error (initial type assignment): val has type (N)word->num, it cannot be used with type (?383295)word->_->num\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=1460102 rc=21 sampled_group_peak_rss_kb=143616 max_process_vmhwm_kb=138892
```

This is a defect in the new block only: the two `val (…)` sub-terms in the
decomposition witness were rendered as `val (read (memory …)) s1` (the state
outside the `val`), i.e. `val` applied to one argument and then applied to
`s1`.  It was corrected to the canonical
`val (read (memory :> bytes64 (…)) s1)` shape before capture 2.

## Capture 2 — witness reverted silently by `TRY` (residual unchanged)

Verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii204/final/emitted.tactic bytes=403469 sha256=3510e9aedc7106366c1d2133400269b155a51cfe4f6766bec50f40e6aa9fa717
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"496081d810fbaf315ac1edc4c330507a319f5d422b90fa81a5d00f8252e20cab","subgoals":6,"snapshot_sha256":"8fbe7e86cc3e27faa34d8527ef25061b4eec7fbd77509d0fe09399b86cb295eb","snapshot_bytes":38413,"verified_close":false}
EMITTED_SUBGOALS=6
cap.sh: group=1468005 rc=20 sampled_group_peak_rss_kb=143684 max_process_vmhwm_kb=138904
```

The snapshot sha256 `8fbe7e86…` is **identical** to XCII.203 capture 2.  Goal 2
is therefore byte-for-byte the same unsplit existential — the block did not
fire.

### Why the split did not fire

HOL Light's `EXISTS_TAC` checks the witness type with

```
let et = type_of e and gt = type_of g in
if et = gt then () else failwith …
```

(`.bench/hol-light-stamp3/tactics.ml:474`).  A bare quotation `` `s1` `` in the
emitted tactic is parsed without a constraint, so `type_of s1` is a fresh type
variable, not `armstate`; the check fails.  The block was wrapped in a single
outer `TRY`, which catches the `Failure` and leaves the original existential —
hence the identical snapshot and the subgoal count staying at 6 rather than
rising.  The corrected witness
`EXISTS_TAC (mk_var ("s1", type_of v)) gl` reads `v` from the goal's
`dest_exists` and gives the term the bound variable's own type, so the check
passes and the split can run.

## Which conjuncts closed

**None.**  In both captures the four-conjunct split was never reached:

- capture 1 aborted during tactic construction (the `val` term), before the
  goal was touched;
- capture 2 compiled and applied, but `EXISTS_TAC` failed its type check and the
  outer `TRY` reverted, leaving the goal as the same existential.

No close is claimed.  The exact residual is the whole of goal 2 (verbatim,
`.bench/xcii204/goals.list`, `GOALS 6`, 151 hypotheses):

```
GOAL index=2 hypotheses=151 conclusion=exists s. val (read X6 s1) < 2 EXP 64 /\ read X6 s1 = word (val (read X6 s1)) /\ (forall j. j < p /\ ~(j = i) ==> read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s5 = read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s) /\ bignum_from_memory (word z,p) s = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) + Rghost
```

## Subgoal-count accounting

- XCII.203 baseline: `6` (goals 0,1,3,4,5 plus the one goal-2 existential).
- XCII.204 capture 1: `TacticFailed` (not a countable residual).
- XCII.204 capture 2: `6`, snapshot `8fbe7e86…`, identical to the baseline.

The count did **not** rise: the split never fired, so goal 2 remained a single
subgoal.  Had the split fired and only some conjuncts closed, each unproved
conjunct would appear as its own residual; that experiment was not reached.

## Tree state

Final `git --no-optional-locks status --porcelain`:

```
 M src/tools/emit.rs
?? tests/xcii204_pointwise.rs
```

`git diff --stat` for `src/tools/emit.rs`:

```
 src/tools/emit.rs | 27 ++++++++++++++++++++++++++-
 1 file changed, 26 insertions(+), 1 deletion(-)
```

The changes are confined to `render_derived_exit_tactic_with_carrier` (the
`emit_pointwise` flag and the pointwise block), the seven-argument
`render_derived_exit_tactic` wrapper (`emit_pointwise = false`), and the call
site in `inner_padown_close` (`emit_pointwise = true`).  No other function in
`emit.rs` changed.

**Note on formatting.** The first editing pass caused the editor tool to
reflow unrelated parts of `emit.rs` (a 927/585 diff).  That was reverted by
reconstructing the file as `HEAD` plus only the six intended edits; the 26/1
stat above is the final state.

## Validation (actual output)

`tools/cap.sh 12G -- cargo test --offline`:

```
test_rc=0
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s   (xcii204_pointwise)
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.39s   (doc-tests)
cap.sh: group=1510275 rc=0 sampled_group_peak_rss_kb=9621164 max_process_vmhwm_kb=1577920
```

The new suite:

```
running 3 tests
test the_pointwise_frame_is_instantiated_with_a_type_safe_derived_witness ... ok
test the_witness_follows_the_pre_store_state_name ... ok
test the_uninstantiated_renderer_remains_uninstantiated ... ok
```

Compile-only check of the *corrected* emitted tactic (this is a build check, not
a capture run: the generated `capture.ml` is compiled but `capture.exe` is not
executed).  Using capture 2's harness with the current `emitted.tactic`:

```
compile_rc=0
```

`tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.57s
clippy_rc=0
cap.sh: group=1530172 rc=0 sampled_group_peak_rss_kb=1645400 max_process_vmhwm_kb=809440
```

## Next step (requires a decision, not taken here)

One further capture is needed to observe the conjunct split.  With the
type-safe witness and the re-typed middle term the split will run; conjuncts 1
(`VAL_BOUND`) and 2 (`WORD_VAL`) are direct, and conjunct 4 is definitional
(`BIGNUM_FROM_MEMORY` + `NSUM_DELETE` + the ghost `DELETE`-sum hypothesis at the
goal's own `s1`).  Conjunct 3 is the uncertain one: it needs the no-wrap bound
`8*p < 2 EXP 64` (derived from `ALL (nonoverlapping (word z,8*p)) …` via
`NONOVERLAPPING_IMP_SMALL_2`), then `WITHIN_ARRAY_POINTWISE` for the two
destination limbs, then `READ_OVER_WRITE_ORTHOGONAL_TAC` over the rewound step
equations.  This is a **prediction**, not an observed close.  That run was not
performed because the brief caps the experiment at two captures.
