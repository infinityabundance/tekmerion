# XCII.512 — loop test point at the back-edge and the compare flag identity

Task: T11.90.12 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.

This receipt records the loop-rule refactor for the reordered `madd` shape: the outer
`ENSURES_WHILE_UP_TAC` test point is moved to the back-edge branch (where the accumulator
promotion has run) and the compare's flag identity is folded into the invariant and used to
decide the back/exit branch. The refactor is gated on a decoded shape, so the standard
`ac6c4c0e…` `madd`, the 41 previously-answered schedules (including the 37 checked ones) and the
50 substitution answers (including the 12 xor-only ones) stay byte-identical.

**Result:** **2 of the nine now close** — `000` and `016` return `===CLOSED===` /
`status=checked` / `hyp=0` / `frees=0` / `axiom_mask=1,2,3`. The remaining seven are reported
with their exact tactic residual (`035`, `036` → `Failure("hd")`; `037`–`041` →
`Failure("dest_eq")`). No checked verdict is claimed for a variant the kernel did not return
`status=checked` for.

---

## 1. The defect, the choice, and the change

### 1.1 Why option (a), not (b)

At the original test point (the `cmp`) the reordered epilogue has **not yet executed
`mov high, top`**. With the accumulator words `(low, mid, high) = (R13, R14, R15)` the pre-test
state is `R13 = R14 = mid+carry` and `R15 = high+carry`, while the loop head (the branch
target) has `R14 = R15 = high+carry` and `R13 = mid+carry`. There is therefore **no single
register read** that states the same carried window `2 EXP 64 * high + low` at both the head
and the compare: at the head the high word is `R14`, at the compare it is `R15`. An auxiliary
ghost cannot fix this because the loop invariant is a predicate over the machine state `s`
only; a proof-local ghost is not part of `s`. Moving the test point to the back-edge makes
the head and the test agree on `R14` (both are post-promotion), so the invariant keeps its
existing form. This is option (a) and it is structurally smaller than a ghost that would have
to enter the loop state.

The cost of option (a) is that the back and exit obligations then start at the branch, i.e.
*after* the compare, so the compare's flags are no longer produced by the simulation. The
invariant must therefore carry the compare's flag identity.

### 1.2 The change (`src/tools/emit.rs`)

* **Decoded-shape gate** `reordered_outer_test(steps, arch, test_step, tail_step)`: `x86`, a
  pure `mov reg,reg` strictly between the test and its branch (`is_register_copy_step`,
  XCII.511), and the decoded branch condition is `ConditionCode::Below` (the branch reads
  `CF`). No routine, register, task or step count is named.
* **Test point** (`build_short`): when the gate holds, the `KernelPlan.outer_test` offset is the
  phase's `tail_offset` (the `jb`) instead of `test_offset` (the `cmp`). This single change
  moves the outer rule's test point and, because the inner close parses the zero-trip end from
  `kernel.outer_test`, also extends the zero-trip inner pass to the branch.
* **Flag identity** (`assemble_madd_candidate`): the invariant gains

  ```
  (read CF s <=> ((0 < k) /\ val (read DEST s) < val (read SRC s)))
  ```

  where `DEST`/`SRC` are the decoded compare operands (Intel order: `cmp dest, src` sets
  `CF <=> val dest < val src`, from `x86_CMP_ALT`). The `0 < k` guard makes the conjunct
  vacuous at the initial head (`k = 0`, whose flags come from the prologue, not the compare);
  at the head, back-edge and exit (`k > 0`) the identity is the compare's own. All terms are
  decoded through `compare_frame`, which verifies the pair against the flag model.
* **Back/exit bridge**: the back and exit obligations now start at the branch, so the
  conditional resolver must be given the flag. `X86_SIM_TAC`'s `~preprocess_tac` derives it
  from the invariant's identity and the loop bound before the step:
  * back (taken): proves `read CF s0` from `0 < i`, `i < p`, `read R10 = word i`,
    `read RDI = word p` (with `val (word i) = i` by `MOD_LT`);
  * exit (not taken): proves `~read CF s0` from `read R10 = word p`,
    `read RDI = word p` (`val (word p) < val (word p)` is false).
* **Body guard**: since the invariant is evaluated at `k = i + 1` on the body's target, the
  inner-exit and zero-trip simulations insert `SUBGOAL_THEN \`0 < i + 1\` ASSUME_TAC`
  (`ARITH_TAC`) immediately before `ENSURES_FINAL_STATE_TAC`, so the guard folds and the
  compare's own `CF` fact closes the identity. This is emitted only on the gated shape.

No kernel lemma, arithmetic term or coefficient is changed.

---

## 2. Digest comparison

Baseline: `.bench/xcii510/sweep.json` (the pre-XCII.511 state). After: `/tmp/sweep_xcii512.json`,
emitted by the rebuilt `target/debug/emit_x86`.

```
$ tools/cap.sh 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 /tmp/sweep_xcii512.json
cap.sh: group=727721 rc=0 sampled_group_peak_rss_kb=31496 max_process_vmhwm_kb=22348
```

Comparison:

```
schedule_reordering total 50 changed 9 indices [0, 16, 35, 36, 37, 38, 39, 40, 41]
  new digests: 13ceb9020acd (3), 7976516a3a2d (6), ac6c4c0ed89f (27), 0d4fe663c902 (14)
instruction_substitution total 50 changed 0 indices []
```

Relative to the XCII.511 sweep (`/tmp/sweep_xcii511.json`, the immediate pre-task state) the
difference is the same set and nothing else:

```
schedule_reordering changed 9 [0, 16, 35, 36, 37, 38, 39, 40, 41]
instruction_substitution changed 0 []
```

Interpretation:

* **The standard `madd` is byte-identical** (`ac6c4c0ed89f`). The **27 `ac6c4c0e…`** and the
  **14 `0d4fe663…`** schedule answers (which contain the 37 checked schedules) are
  **byte-identical**.
* **All 50 substitution answers are byte-identical** (changed 0), so the 12 xor-only answers
  are unchanged.
* **The nine changed answers are exactly the target group** `000, 016, 035–041`, as three
  digests (`13ceb9020acd` ×3 = 000/016/041; `7976516a3a2d` ×6 = 035–040). They are all
  169 985 B.

Per-variant emit digest (`.bench/xcii512/answers/`):

| variant | sha256 (12) | bytes | kernel verdict |
| --- | --- | --- | --- |
| 000 | `13ceb9020acd` | 169 985 | **checked hyp=0 frees=0 mask=1,2,3** |
| 016 | `13ceb9020acd` | 169 985 | **checked hyp=0 frees=0 mask=1,2,3** |
| 035 | `7976516a3a2d` | 169 985 | not checked — `Failure("hd")` |
| 036 | `7976516a3a2d` | 169 985 | not checked — `Failure("hd")` |
| 037 | `7976516a3a2d` | 169 985 | not checked — `Failure("dest_eq")` |
| 038 | `7976516a3a2d` | 169 985 | not checked — `Failure("dest_eq")` |
| 039 | `7976516a3a2d` | 169 985 | not checked — `Failure("dest_eq")` |
| 040 | `7976516a3a2d` | 169 985 | not checked — `Failure("dest_eq")` |
| 041 | `13ceb9020acd` | 169 985 | not checked — `Failure("dest_eq")` |
| std | `ac6c4c0ed89f` | 169 177 | **checked hyp=0 frees=0 mask=1,2,3** |

That `041` shares answer bytes with `000`/`016` (it has the same branch offset) but refuses
`dest_eq` shows the residual is object-step-shape dependent, not a property of the tactic text.

---

## 3. Kernel verdicts

Environment immediately before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          42          73           0          10          82
Swap:            125          72          52
```

Availability gate: `82 GiB ≥ 3 × 3 G`; no cap fired (`sampled_group_peak_rss_kb` ≤ 600 040 in
every run).

Command shape (xcii474 §10.4), one process at a time, fresh workdir. Full example (`000`):

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/schedule_reordering_000.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_000.o \
    --answer .bench/xcii512/answers/schedule_reordering_000.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii512/sealed_000
```

The `000` transcript ends:

```
PI_DONE
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=dd0d3ee3b7ca7d2a2512d083518098a2d71834f6bab2ce20bb8360b3126cde2f
===END===
```

The outer `sealed_capture` still returns `rc=5` for the variants because the strict adjudicator
refuses for identity: `ObjectMismatch { expected: "2cd7c6ce…" (the standard object),
found: "dd0d3ee3…" (variant 000's object) }`. That is the expected identity refusal for a
different object; the **kernel** verdict is `status=checked`.

Per-variant kernel verdict (verified from each `verdict.transcript`):

| variant | kernel verdict | residual |
| --- | --- | --- |
| 000 | **checked hyp=0 frees=0 mask=1,2,3** | — |
| 016 | **checked hyp=0 frees=0 mask=1,2,3** | — |
| 035 | not checked | `Failure("hd")` at the pass-carries terminal |
| 036 | not checked | `Failure("hd")` at the pass-carries terminal |
| 037 | not checked | `Failure("dest_eq")` |
| 038 | not checked | `Failure("dest_eq")` |
| 039 | not checked | `Failure("dest_eq")` |
| 040 | not checked | `Failure("dest_eq")` |
| 041 | not checked | `Failure("dest_eq")` |

Reproduce with `.bench/xcii512/run9.py` (sequential; logs at `.bench/xcii512/run_NNN.log`).

### 3.1 The exact residual for 035/036

A diagnostic build (the pass-carry terminal omitted) showed the body close leaves open the
inner-pass `MADD_PASS_CARRIES` existential

```
exists plo hp k1 k2 a13 a14 a15.
   ... /\ a13 + plo = val sum_s4 + B*k1 /\ a14 + hp + k1 = val sum_s5 + B*k2 /\
   a15 + k2 = val sum_s6 + B * nsum {j | j < ... - i'} (\j. c4 j)
```

and the outer post-store conservation at `i + 1`. Both are the **zero-trip inner pass**: its
simulated end is now the branch (post-promotion), but the zero-trip carrier
(`x86_zero_trip_store_frame_close` / `zero_trip_conservation_close`) still reads the promoted
window from the entry state `z0`, where `R15` was zeroed/arbitrary. The pass-carries terminal
then receives that leftover goal and its `prove_pi` fails with `hd`. Naming the boundary: the
zero-trip inner-pass carrier must be re-derived from the compare/back-edge state, not the
entry state.

### 3.2 The exact residual for 037–041

`Failure("dest_eq")` from the derived-exit rewrite, i.e. the same `dest_eq` class tracked as
T11.90.13 (the closer applied to a conjunct shape it does not match); it is not the loop-test
point and is unchanged by this refactor.

---

## 4. Regression: standard and sampled checked schedules

```
$ python3 .bench/xcii512/regress.py
std rc=0 CLOSED ===VERDICT=== status=checked ... hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce…
001 rc=5 CLOSED ===VERDICT=== status=checked ... hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=62d056af…
002 rc=5 CLOSED ===VERDICT=== status=checked ... hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=03d7916e…
031 rc=5 CLOSED ===VERDICT=== status=checked ... hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=4696ba7f…
```

The standard `madd` is admitted (`rc=0`); the sampled schedules (one `ac6c4c0e…`, two
`0d4fe663…`) still close checked. The `rc=5` is the ObjectMismatch identity refusal.

---

## 5. Tests and working tree

```
$ tools/cap.sh 8G -- cargo build --offline --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.25s
cap.sh: group=721444 rc=0 sampled_group_peak_rss_kb=1245212 max_process_vmhwm_kb=1362776

$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 901 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=721871 rc=0 sampled_group_peak_rss_kb=3110200 max_process_vmhwm_kb=3110160

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.91s
cap.sh: group=723452 rc=0 sampled_group_peak_rss_kb=4915164 max_process_vmhwm_kb=3518448

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.06s
cap.sh: group=726276 rc=0 sampled_group_peak_rss_kb=2078384 max_process_vmhwm_kb=1047312
```

`git status --short` (after writing this receipt):

```
 M src/tools/emit.rs
```

Only `src/tools/emit.rs` (this change) and this receipt are new/changed; kernel work
directories and answers live under the git-ignored `.bench/xcii512/`. Nothing is committed or
pushed.

---

## 6. Boundary

* **Schedule generalisation is within the `madd` family only.** The gate is a decoded shape
  (a `mov reg,reg` between the test and its branch, and a `CF`-only branch), and the flag
  identity is built from the decoded compare operands through `compare_frame`. No routine,
  task, register or step count is named.
* **Coverage:** 2 of the nine now carry a checked kernel verdict (`000`, `016`); the standard
  and the 37 checked schedules remain checked and every standard/41/50 answer is
  byte-identical. No evidence table, frozen statement, kernel lemma or arithmetic term is
  touched.
* **The remaining seven are named**, not dressed up: `035`/`036` need the zero-trip inner-pass
  carrier re-derived from the compare/back-edge state; `037`–`041` are the `dest_eq` class
  (T11.90.13). Closing those is a further loop-rule/proof-object change, not a flag-identity
  patch.
