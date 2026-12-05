# XCII.147 — the `madd` inner operand-index relation and the `0x38` case split (T11.26.1 / T11.7.1)

**Task.** XCII.146 left two concrete gaps in the `madd` close: (a) the inner
summary's **operand index relation** (`x11 k * x12 k` → the product diagonal
`x[i]·y[j]` with `i+j=k`, extent `N_k`) was not derived, and (b) the branch at
`pc + 0x38` (`b.ls`) was not split into the zero-trip and inner-loop paths.
This receipt adds the derived index lowering, emits the `0x38` split with both
branches, and attempts the close in the sealed environment (stamp3, genuine
prelude, upstream proof not read on the load path).

**Verdict: both emitted capabilities are added and apply; the close still does
not complete.** The loop rule applies with the new, derived invariant with **no
tactic exception**, the two inner operands are read at the decoded indices
`x[i]`, `y[k−i]` (sum `= k`) over the per-diagonal extent `N_k`, and the `0x38`
split produces both branches. The remaining gap is **tactic detail**, not the
index mathematics: the split condition is stated in the plan's induction
variable rather than the loop rule's fresh body variable, and the lowered inner
recursion (`ENSURES_WHILE_PADOWN_TAC`) fails with `Failure("dest_binary")`. The
range mathematics is unchanged and still `Proved`.

No `answer.txt` is produced (`emit rc=1`), no judge `OK` is claimed, and both
`madd` rows stay `superseded`; ledger untouched at **253**.

---

## 1. Environment

`free -g` before the work (AGENTS §7):

```
               total        used        free      shared  buff/cache   available
Mem:             125          43          65           0          17          81
Swap:            125          27          97
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          40          58           0          27          84
Swap:            125          32          93
```

Cap = `min(12 G, available/3) = min(12 G, 27 G) = 12 G`. Every build, test,
clippy, emission, anchor and capture ran through `tools/cap.sh`, one process at
a time: 8 G for cargo, 4 G for `emit`/anchors, 12 G for the two kernel captures.
No cap was raised; no HOL rebuild; no network.

Disk:

```
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.1T  153G  88% /mnt/1tb_kingston
```

---

## 2. The derived operand-index relation (requirement 1)

The decoded outer index relation (`OuterIndexRelation::derive`, from the
decoded loads/stores) already establishes that the two inner operand limb
indices sum to the outer counter.  For the decoded `bignum_madd` slice they are

```
operand_left  = x12 - x10
operand_right = x9  - x12 + x10
operand_left + operand_right = x9          (the outer counter k)
```

`x14` is the `x` read pointer and is **post-incremented by 8** (`ldr a,[xx],#8`);
`x15` is the `y` base and the `y` read is **indexed by the inner counter**
(`ldr b,[yy,i,lsl #3]`).  Inside the inner loop the registers `x11`/`x12` are
the two *loaded limbs*, so the stop register `b = x12` and the down-counter
`x10` are not readable from the state there; the stable pair is the one the
pointer updates induce:

* `x14 += 8` ⇒ the `x` limb index is the pass progress `i`;
* the decoded indices sum to the outer counter (`operand_left + operand_right =
  x9`) ⇒ the `y` limb index is `k - i`.

So the summand is `x[i] · y[k − i]` with `i + j = k`, and the per-diagonal
extent is

```
N_k = min(k + 1, m) − max(0, k + 1 − n)   (in `num`, the truncated (k+1) - n)
```

Nothing is assumed about the schoolbook order: the `+1/-1` coefficients on the
inner counter in the decoded indices are the fact that licenses the pair
(`inner_operand_indices` refuses a pair whose coefficients are not the opposite
signs, `LoweringRefusal::NotADiagonal`).

### 2.1 The typed index AST

`src/tools/arith_derive/positional.rs` gains `IndexExpr`
(`Binder | Register(String) | Const(i64) | Add | Sub | Scale`) and
`RegisterRole::Limb.index: Option<IndexExpr>` (was a string template).  A value
register is lowered through the role map (`x9` → `val (read X9 s)`); the binder
is the enclosing sum's variable.  `inner_operand_indices(&OuterIndexRelation)`
returns `(Binder, outer − Binder)` after checking the decoded coefficients.

### 2.2 The emitted outer invariant

`emit --mode answer` (`.bench/xcii147/madd/emit.log`) now states the loop
invariant with the derived indices and the per-diagonal extent:

```
\k s. 2 EXP (64 * k) * (2 EXP 64*val (read X7 s) + val (read X6 s))
      + bignum_from_memory(word z,p) s
    = c
      + seq_sum (\x9. 2 EXP (64 * x9)
          * seq_sum (\k. (val (read (memory :> bytes64
                 (word_add (word x) (word (8 * (k))))) s)
                       * val (read (memory :> bytes64
                 (word_add (word y) (word (8 * ((x9 - k)))))) s)))
              (MIN (x9 + 1) m) - ((x9 + 1) - n))
        k
```

The inner contribution of diagonal `x9` is `x[k] · y[x9 − k]` (sum `= x9`) over
`N_{x9}`.  The same lowering drives `inner_summary_lowered`, whose accumulator
is `val (read X6 s)` (current) / `val (read X6 s0)` (inner entry) and whose
product operands read `word x`/`word y` at the derived indices:

```
\i s. val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2 * 64)*val (read X8 s)
    = val (read X6 s0) + 2 EXP 64*val (read X7 s0) + 2 EXP (2 * 64)*val (read X8 s0)
      + seq_sum (\k. (val (read (memory :> bytes64 (word_add (word x) (word (8 * (k))))) s)
                    * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((x9 - k)))))) s)))
          (MIN (k + 1) m) - ((k + 1) - n)
```

A correctness defect surfaced by the attempt and fixed: the shared
`degree_factor` rendered `B^2` as `(2 EXP 64)^2`, which the kernel's `num`
parser rejects (`^` is not the `num` power operator there); it now renders
`2 EXP (d * 64)`.

---

## 3. The `0x38` split (requirement 2)

`PositionalRelation::outer_body` now emits the branch at the decoded branch
point as a case split on the per-diagonal extent, with two branches:

```
(* prologue arithmetic: steps 5--20 ... *)
  ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [ ... ] (1--16)
(* the b.ls at the decoded branch point: split the zero-trip case
   (extent (MIN (k + 1) m) - ((k + 1) - n) = 0) from the inner loop *)
ASM_CASES_TAC `(MIN (k + 1) m) - ((k + 1) - n) = 0` THENL
 [ (* zero-trip: the diagonal is empty, so the contribution sum is 0 *)
   REWRITE_TAC[NSUM_0] THEN
   (* epilogue only: steps 30--34 ... *)
   ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [ ... ] (26--30) THEN
   REWRITE_TAC[LOWDIGITS_CLAUSES; BIGNUM_FROM_MEMORY_STEP] THEN ASM_REWRITE_TAC[];
   (* non-empty: apply the inner summary, then the epilogue *)
   ENSURES_WHILE_PADOWN_TAC `(MIN (k + 1) m) - ((k + 1) - n):num` `0`
     `pc + 0x50` `pc + 0x70`
     `\i s. <lowered inner summary>` THEN
   ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [ ... ] (26--30) THEN
   REWRITE_TAC[LOWDIGITS_CLAUSES; BIGNUM_FROM_MEMORY_STEP] THEN ASM_REWRITE_TAC[]
 ];
```

The zero-trip branch discharges the empty sum with `NSUM_0` (`seq_sum f 0 = 0`,
kernel-proved in `tools/telescope_check.ml`, loaded in the local prelude).

---

## 4. The close attempt (requirement 3)

Problem materialised locally (no network), exactly the brief's command:

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii147/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii147/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
emit_rc=1        answer.txt ABSENT
```

Because `answer.txt` is absent, `combine-answer-and-setup.py` and
`run-answers.sh` were correctly not run.  **No judge `OK`, no `PROFILE`, no
answer size, no answer SHA.**

### 4.1 The loop rule applies with the derived invariant — no exception

Sealed capture (stamp3 kernel `.bench/hol-light-stamp3`, approved genuine
prelude `.bench/xcii34/gen/x25_prelude_arm.cmx` + `x25_defs.cmx`, machine code
from the ELF, goal from the retrieved statement; upstream `bignum_madd.ml` not
on the load path).  Candidate `.bench/xcii147/madd/candidate_final.txt`;
transcript `.bench/xcii147/madd/capture_final.console`.

```
===RESIDUAL===
7 subgoals (7 total)
```

No `===TACTIC EXCEPTION===`: the derived invariant type-checks and the loop
rule applies.  The exact body obligation after the prologue reaches the branch:

```
 19 [`read PC s10 = word (pc + 56)`]              (* = pc + 0x38, the b.ls *)
```

### 4.2 The `0x38` split produces both branches

After `ASM_CASES_TAC` on the extent, the two branch goals carry the hypotheses
(transcript `.bench/xcii147/madd/capture_final.console`):

```
 19 [`read PC s10 = word (pc + 56)`]
 20 [`MIN (k + 1) m - ((k + 1) - n) = 0`]          (* zero-trip   *)

 19 [`read PC s10 = word (pc + 56)`]
 20 [`~(MIN (k + 1) m - ((k + 1) - n) = 0)`]       (* non-empty   *)
```

The target of each is the `eventually arm …` to the loop invariant at `i+1`,
with the diagonal contribution `x[k]·y[x9−k]` over `N_{x9}`.

### 4.3 The exact remaining goals, by kind

- **(a) Lowering rule — closed.** The inner operand index relation is derived
  (`IndexExpr` from `OuterIndexRelation`) and lowered: `x[i]`, `y[k−i]`,
  `i+j=k`, extent `N_k`.  The loop rule applies with the derived invariant and
  **no exception** (§4.1).
- **(b) Tactic-application detail — still open.** Two concrete defects, both of
  the schedule/threading kind, not the mathematics:

  1. **The split condition's variable.** `outer_body` states the split in the
     plan's induction-variable name (`k`), but `ENSURES_WHILE_UP_TAC` freshens
     the body's own variable to `i` (the body goal is `forall i. i < p ==> …`
     with target `i+1`).  The zero-trip hypothesis is therefore
     `N_k = 0` on a **free** `k`, not `N_i = 0` on the pass's extent, so the
     empty-sum discharge (`NSUM_0`) does not instantiate on the actual pass.
     The decoded branch is `b.ls` on the counter `X10` (`read X10 s10 = word 0`);
     the split should test that (or be stated in the rule-generated variable).

  2. **The lowered inner recursion.** Applying
     `ENSURES_WHILE_PADOWN_TAC` with the lowered inner summary fails:
     ```
     ===TACTIC EXCEPTION===
     Failure("dest_binary")
     ```
     (transcript `.bench/xcii147/madd/capture_inner2.console`).  The inner
     summary's own binder is `k`, which shadows the outer counter in the extent
     `MIN (k+1) m`, and the entry words `x6@0 → val (read X6 s0)` are not the
     ghost-captured inner-loop-entry values the rule expects.  This is proof
     plumbing: the rule wants the invariant re-indexed on its own progress
     variable and the outer counter identified with `read X9 s` inside the
     tactic.

- **(c) Mathematics — not the blocker.** The corrected carried window `A < B^3`
  still replays `Proved` (residue
  `3138550867693340381917894711603833208041954350195162480640`); the propagated
  carry is `V_k = 2 EXP 64·x7 + x6` with `V_{p−1} ∈ {0,1}` under `m+n ≤ p`.

### 4.4 An evaluator-admissibility caveat

The positional emitter renders the sum with the project carrier `seq_sum`
(`tools/telescope_check.ml`), which is present in the local prelude but **not**
in the benchmark's own `hol-light` (`.bench/s2n-bignum-bench/hol-light`), which
the official evaluator loads (`combine-answer-and-setup.py` → `run-answers.sh`).
`NSUM_0` exists in both (the project one is `seq_sum f 0 = 0`; the core one is
`nsum s (\n. 0) = 0`).  So even if the local close completed, the emitted
`seq_sum` form would need translation to the core `nsum` before the evaluator
could accept it.  This is recorded so no later step mistakes a local kernel
close for an official acceptance.

---

## 5. Code change

| file | change |
|---|---|
| `src/tools/arith_derive/positional.rs` | `IndexExpr`; `inner_operand_indices`; `RegisterRole::Limb.index: Option<IndexExpr>`; `lower_state_read`/`element_read` render the typed index; `LoweringRefusal::{NotADiagonal, NoInnerSummary}`; `inner_summary_lowered`, `inner_recursion_lowered`; `PositionalRelation.inner_extent` + `with_inner_extent`; `lower_sum_with_extent`; `KernelPlan::diagonal_extent_template`; `outer_body` emits the `0x38` split; `degree_factor` renders `B^d` as `2 EXP (d*64)` (a kernel-parse fix) |
| `src/tools/emit.rs` | the `VarArith::Madd` arm derives the operand indices from `outer.certificate.contract.index`, installs them on the two decoded inner-load registers, and bounds the outer invariant's diagonal by `N_k` (30 insertions, 4 deletions, confined to the arm) |
| `tests/tools_arith_derive.rs` | three new tests plus the fixture update |

`git diff --stat` (code only, before the receipt/TODO/CHANGELOG):

```
 src/tools/arith_derive/positional.rs | 299 ++++++++++++++++++++++++++++++++----
 src/tools/emit.rs                    |  34 ++++++++++++++++++++++++---
 tests/tools_arith_derive.rs          | 140 +++++++++++++++++++++++++++++++----
```

No reformatting of `emit.rs`: the change is confined to the `madd` arm; no
anchor path reaches it.

---

## 6. Tests and clippy

Three new tests:

| test | what it pins |
|---|---|
| `the_inner_operand_indices_are_derived_from_the_decoded_addresses` | `operand_left = x12−x10`, `operand_right = x9−x12+x10`; their sum is `x9`; the derived pair is `(Binder, x9−Binder)`; a non-diagonal pair is refused (`NotADiagonal`) |
| `the_inner_summary_lowers_the_operands_at_their_derived_indices` | the accumulator is state-lowered (`val (read X6 s)`, `s0` at entry), the operands read `word x`/`word y`, the `y` index is `read X9 − i`, the extent is `MIN (k+1) m − ((k+1) − n)` |
| `the_body_split_has_both_branches_and_the_empty_sum` | `ASM_CASES_TAC` on the extent, `NSUM_0`, and both `zero-trip`/`non-empty` branches |

Full suite (`.bench/xcii147/madd/cargo-test.log`):

```
104 test result: ok blocks
passed=1253 failed=0 ignored=7
test accepted_count_matches_the_verdict_csvs ... ok
```

`accepted_count_matches_the_verdict_csvs` passes, so the ledger is untouched at
**253**.

Clippy:

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s)
cap.sh: group=2557092 rc=0 …
```

rc = 0, no warning.

---

## 7. Six anchors byte-identical

`emit` and `emit_x86` rebuilt from this tree, then all six anchors re-emitted,
one capped process at a time, into `/tmp/anchors147/` (nothing under
`.bench/s2n-bignum-bench` was written):

```
$ sha256sum /tmp/anchors147/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts.

---

## 8. What this does **not** prove

- **No kernel proof ran to completion and no answer was emitted.** `emit --mode
  answer` refuses (`rc=1`), so the evaluator was not run.  No judge `OK`, no
  `PROFILE`, no answer size/SHA.
- **The body is not closed.** The loop rule and the `0x38` split apply; the
  zero-trip branch needs the split stated in the body's rule-generated variable
  (§4.3b1), and the lowered inner recursion fails `Failure("dest_binary")`
  (§4.3b2).
- **The evaluator would need `nsum`, not `seq_sum`** (§4.4).
- **Scope.** Base `B = 2^64`, `p` a 64-bit word count, equality case `m+n ≤ p`.
  Nothing is claimed for `m+n > p`.
- **Rows.** Both `madd` rows stay `superseded`; the ledger is untouched at 253;
  the six anchors and the full suite are the non-regression evidence.

## 9. Reproduce

```
$ free -g
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii147/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii147/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt  # rc=1, absent
$ .bench/xcii147/madd/capture.sh .bench/xcii147/madd/candidate_final.txt  # 7 subgoals, no exception; PC = pc+56; both branch hyps
$ .bench/xcii147/madd/capture.sh .bench/xcii147/madd/candidate_inner.txt  # Failure("dest_binary")
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_arith_derive
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
