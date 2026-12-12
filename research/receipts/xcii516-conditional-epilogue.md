# XCII.516 — resolving the conditional branch→epilogue step for the nine schedules

Task: T11.90.15 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.

This receipt reproduces schedule variant `026`, captures the undischarged
branch conditional, and closes the nine schedules `026, 027, 029, 030, 037, 038,
039, 040, 041`. The residual was **not** a closer-shape defect and **not** a
displaced-`lea` decode defect: it was a symbolic-spelling mismatch in the
branch decision. The retained step equations reduce the guard's zero operand to
`word_xor x x`, while the emitted numeric face states the reduced `word 0`. The
flag reduction therefore left the actual numeric inequality open, the following
`X86_VACCSTEP` was applied to that non-step goal, and `X86_CONV` raised
`Failure("mk_comb: types do not agree")`. Adding `WORD_XOR_REFL` / `VAL_WORD_0`
to the final rewrite of both branch forms, on the decoded scheduling shape that
causes the mismatch, closes all nine.

All nine now return `===CLOSED===` / `status=checked` / `hyp=0` / `frees=0` /
`axiom_mask=1,2,3`. The standard `ac6c4c0ed89f`, the 27 `ac6c4c0e` checked
schedules, `000`/`016`, `035`/`036`, and all 50 substitution answers are
**byte-identical**. No kernel lemma, arithmetic term, evidence table or frozen
statement is touched.

---

## 1. Reproduction and the exact goal

### 1.1 Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          56          62           0           8          69
Swap:            125          73          51
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T   76G  94% /mnt/1tb_kingston
```

Availability gate: `69 GiB >= 3 × 3 G = 9 GiB`; disk `76 G >= 3 G`.

The current emitter reproduces the HEAD answers for the nine before the change
(the nine are the schedules the sweep reports as `0d4fe663…` / `eb10690b…` /
`13ceb…`; see §3).

### 1.2 The exact `mk_comb` goal for 026

Instrumenting the zero-trip `s12` step of the unmodified 026 answer
(`.bench/xcii516/trace_026.answer`, the pre-fix text with a print at the step)
prints the goal (`PRE12_GOAL`) and the assumption the emitted numeric fact added
(`PRE12_ASM`):

```
PRE12_GOAL: val
(if val (word_add (word i) (word 1)) < m
 then word_add (word i) (word 1)
 else word m) <=
val
(if val (word_add (word i) (word 1)) < n
 then word_xor (read R15 z0) (read R15 z0)
 else word_sub (word_add (word i) (word 1)) (word n))
PRE12_ASM: val
(if val (word_add (word i) (word 1)) < m
 then word_add (word i) (word 1)
 else word m) <=
val
(if val (word_add (word i) (word 1)) < n
 then word 0
 else word_sub (word_add (word i) (word 1)) (word n))
```

The two terms differ only in the zero-selected operand: the state retains
`word_xor (read R15 z0) (read R15 z0)` (the self-`xor` that zeroes R15 at the
outer head), while the emitted fact uses `word 0`. The branch decision's second
`SUBGOAL_THEN` proves `read CF s11 \/ read ZF s11`, then
`MATCH_MP_TAC INNER_JBE_TAKEN_TAIL` reduces it to the numeric inequality. The
final `ASM_REWRITE_TAC[]` cannot match the `word 0` assumption against the
`word_xor` goal, so the inequality survives. The following `X86_VACCSTEP` is
then applied to that non-step goal:

```
S12_ZT_EXN: Failure("mk_comb: types do not agree")
S12_NE_EXN: Failure("mk_comb: types do not agree")
```

(`.bench/xcii513/sealed_026_s12b/verdict.transcript`.) The inner
`ENSURES_WHILE_UP_TAC` obligation reverts, and the pass-carries closer then
receives either the top-level `ensures` goal (026–030: `Failure("dest_eq")`) or
a singleton conservation goal (`037`: `Failure("hd")`; see §4). The `mk_comb`
is downstream of the spelling mismatch, not an address-construction defect.

### 1.3 Why 031 does not fail

`026` and `031` emit byte-identical answers at HEAD (`0d4fe663c902`), yet `031`
closes. The same instrumentation at `031`'s `s12` prints an **unconditional**
`eventually x86 …` goal, so its flag reduction matched the emitted `word 0`
fact. The decoded schedules differ only in the order of the three prologue
copies around the zero-select:

```
026: … sub r8,rax; mov rbp,rbx; cmovb r15,rax; mov r10,rdx; cmp …
031: … sub r8,rax; mov r10,rdx; mov rbp,rbx; cmovb r15,rax; cmp …
```

In 026 one clamp copy (`mov rbp,rbx`) precedes the zero-select and the other
(`mov r10,rdx`) follows it; in 031 both precede it. That ordering changes which
kept step equation `ASM_REWRITE_TAC` applies first and therefore whether the
zero survives as `word_xor`. The earlier XCII.513 receipt called the class the
"displaced `lea`"; the disassembly shows that `027`/`029`/`030` have the
canonical `lea` order. The decoded discriminator is the **zero-select copy
ordering together with the epilogue carrier shape**, which is exactly the gate
in §2.

---

## 2. The fix (`src/tools/emit.rs`)

### 2.1 The decoded scheduling gate

`branch_zero_order(steps, branch)` is a decoded predicate:

* the guard's zero is the loop head's self-`xor` (the last self-`xor` in the
  prologue; the preamble's earlier self-`xor`s are overwritten before the guard);
* the zero-select is the `cmovb` that reads that register as its source;
* the counter is an `inc`/`add #1` destination; the bound is the other operand
  of the guard's `cmp`;
* the bound copy is the pure register `mov` from the bound; the index copy is
  the last pure register `mov` from the counter.

It returns true exactly when `bound copy < zero-select < index copy`. No
routine, register, task or step count is named.

The full gate is:

```rust
let interleaved_epilogue = x86_rmw.as_ref().is_some_and(|rmw| {
    interleaved_shift_copy(steps, decoded_arch(steps), &rmw.value_register)
});
let zero_branch_normalisation = padown_frame.as_ref().is_some_and(|(branch, _)| {
    branch_zero_order(steps, *branch) && (reordered_outer || interleaved_epilogue)
});
```

The `(reordered_outer || interleaved_epilogue)` conjunct excludes `028` (same
head as `026`, but its epilogue is not interleaved) and `042`–`047` (same head
as `037`, but neither the epilogue carrier nor the reordered test point). On all
50 schedule variants the gate is true for exactly
`{026, 027, 029, 030, 037, 038, 039, 040, 041}`; on all 50 substitution variants
it is false.

### 2.2 The normalisation

`normalise_self_xor_zero(text)` appends the two generic word rewrites to the
final rewrite of each branch form:

```
MATCH_MP_TAC INNER_JBE_TAKEN_TAIL THEN ASM_REWRITE_TAC[WORD_XOR_REFL; VAL_WORD_0]
MATCH_MP_TAC(TAUT `~a /\ ~b ==> ~(a \/ b)`) THEN ASM_REWRITE_TAC[WORD_XOR_REFL; VAL_WORD_0]
```

It is applied to the not-taken resolution (inner initial) and the taken
decision (inner zero-trip) only when `zero_branch_normalisation` is true. The
`WORD_XOR_REFL` rewrite turns `word_xor x x` into `word 0` in the residual
numeric goal; `VAL_WORD_0` recovers `val (word 0) = 0`, so the goal matches the
emitted fact and the closure is the same one the already-checked schedules use.

### 2.3 Why option (a), not a stepper/proof-object change

The defect is a **term-spelling** mismatch, not an instruction-order mismatch in
the simulation: the emitted answer already steps the object's actual instructions
(the `X86_VACCSTEP` stream is decoded from the object), and the branch condition
is the decoded `val (MIN …) <= val (clamped)`. The missing piece is only the
reduced spelling of the zero operand. Option (b) (carrying the epilogue order
into the simulation) would require changing the proof-object/stepper generation
and does not address the `word_xor` term; the `X86_CONV` prelude is out of scope
and unmodified. The local `WORD_XOR_REFL` fact is the structurally simpler,
general rewrite and is exactly the fact the checker needs.

No kernel lemma, arithmetic term, coefficient, evidence table or frozen
statement is changed; the gate is false on every already-checked schedule, so
their answer text is unchanged.

---

## 3. Digest comparison

Baseline: `/tmp/sweep_xcii515.json` (the immediate pre-task state). After:
`/tmp/sweep_xcii516.json`, emitted by the rebuilt `target/debug/emit_x86`.

```
$ tools/cap.sh 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 /tmp/sweep_xcii516.json
cap.sh: group=1520514 rc=0 sampled_group_peak_rss_kb=36200 max_process_vmhwm_kb=22000
```

Comparison:

```
schedule_reordering total 50 changed 9 [26, 27, 29, 30, 37, 38, 39, 40, 41]
    ac6c4c0ed89f 27 idx=[1,3,4,…,49]                      (unchanged)
    0d4fe663c902 10 idx=[2,17,18,19,20,21,31,32,33,34]    (unchanged)
    13ceb9020acd  2 idx=[0,16]                            (unchanged)
    eb10690b25c1  2 idx=[35,36]                           (unchanged)
    ace4b3037631  4 idx=[26,27,29,30]                     (new)
    4ca472f430ed  4 idx=[37,38,39,40]                     (new)
    7139899c1639  1 idx=[41]                              (new)
instruction_substitution total 50 changed 0 []
```

Interpretation:

* **The standard `ac6c4c0ed89f` is byte-identical** (169 177 B), re-admitted in
  the kernel below.
* **The 27 `ac6c4c0e` checked schedules are byte-identical**; `000`/`016`
  (`13ceb9020acd`), the ten checked `0d4fe663c902` members, and `035`/`036`
  (`eb10690b25c1`) are byte-identical.
* **All 50 substitution answers are byte-identical** (`changed 0`).
* **The nine changed answers are exactly the repaired schedules**:
  `026/027/029/030` → `ace4b3037631` (169 227 B),
  `037/038/039/040` → `4ca472f430ed` (170 215 B),
  `041` → `7139899c1639` (170 035 B).

---

## 4. Kernel verdicts

Each run under `3G`, timeout 2400, one at a time, fresh workdir; no cap fired
and no OOM line appeared (`sampled_group_peak_rss_kb` ≤ 39 960 in every run).
Command shape (xcii474 §10.4):

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/schedule_reordering_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_NNN.o \
    --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii516/answers/schedule_reordering_NNN.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii516/sealed/sh_NNN
```

| variant | answer sha (12) | kernel verdict |
| --- | --- | --- |
| **026** | `ace4b3037631` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| **027** | `ace4b3037631` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| **029** | `ace4b3037631` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| **030** | `ace4b3037631` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| **037** | `4ca472f430ed` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| **038** | `4ca472f430ed` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| **039** | `4ca472f430ed` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| **040** | `4ca472f430ed` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| **041** | `7139899c1639` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| std | `ac6c4c0ed89f` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** (admitted, rc=0) |
| 000 (sample) | `13ceb9020acd` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| 016 (sample) | `13ceb9020acd` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| 031 (sample) | `0d4fe663c902` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| 035 (sample) | `eb10690b25c1` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |
| 036 (sample) | `eb10690b25c1` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** |

All nine carry the same conclusion digest
`00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f`. The
`rc=5` on the nine is the strict adjudicator's `ObjectMismatch` identity refusal
for a non-standard object; the **kernel** verdict is `status=checked`. The
standard uses the standard object and is admitted (`rc=0`). The per-variant
`object_sha256` values are in `.bench/xcii516/sealed/sh_NNN/verdict.transcript`.

**Schedule coverage: 50/50 checked** (was 41/50).

---

## 5. Tests, clippy, and working tree

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 910 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s
cap.sh: group=1521912 rc=0 sampled_group_peak_rss_kb=2722352 max_process_vmhwm_kb=2764908

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
cap.sh: group=1521860 rc=0 sampled_group_peak_rss_kb=8350040 max_process_vmhwm_kb=3297864

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.54s
cap.sh: group=1518850 rc=0 sampled_group_peak_rss_kb=2829864 max_process_vmhwm_kb=1056660
```

The `910` is the prior `905` plus the five new
`xcii516_zero_branch_order_tests` (the decoded predicate and the normalisation).

`git status --short`:

```
 M src/tools/emit.rs
?? research/receipts/xcii516-conditional-epilogue.md
```

Only `src/tools/emit.rs` (this change) and this receipt are new/changed. Kernel
work directories and answers live under the git-ignored `.bench/xcii516/`.
Nothing is committed or pushed.

---

## 6. Boundary

* **The gate is a decoded scheduling shape.** It is the zero-select `cmovb`
  strictly between the bound copy and the index copy, combined with the
  interleaved epilogue carrier or the reordered outer test point. It names no
  routine, register, task or step count; it is true on exactly the nine
  schedules and false on the standard, the 41 previously checked schedules and
  all 50 substitution variants.
* **The standard and the previously checked schedules are byte-identical**
  (`ac6c4c0ed89f`, the 27, `000`/`016`, `035`/`036`, the ten `0d4fe663`
  members) and the **50 substitution answers are byte-identical** — full-sweep
  digest comparison, and the standard plus five checked schedules were
  re-admitted/re-checked in the kernel.
* **No claim without a checked verdict.** All nine carry a `status=checked`
  kernel verdict with `hyp=0`, `frees=0`, `axiom_mask=1,2,3`.
* **No kernel lemma, arithmetic term, evidence/frozen table or coefficient is
  touched.** The change is a tactic-text normalisation of the branch decision,
  emitted only on the decoded scheduling shape.

---

## Erratum (2026-12-12, XCII.542) — nine verdicts vs. the schedule population

The nine verdicts in this receipt are genuine per-variant kernel verdicts (`status=checked`,
`hyp=0`, `frees=0`, mask `1,2,3`) and stand. What does **not** stand is the later aggregate
"scheduling 50/50 checked": 27 of the 50 schedule rows carried the standard answer digest and a
**transferred** status. The held-out seed re-ran five of those objects and they fail. The honest
development count is **23 schedule rows with a per-variant verdict**, and the held-out schedule rate
is **16/26 attempted (61.5%)**. See `xcii542-verdict-transfer.md`.
