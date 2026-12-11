# XCII.513 — the `dest_eq` schedule class is a stepper/decode residual, not a closer shape

Task: T11.90.13 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.

The brief anticipated a closer-shape defect: a generated closer applying `dest_eq` to the
wrong postcondition conjunct on the reordered schedules `026, 027, 029, 030, 037, 038, 039,
040, 041`. This receipt reproduces the nine, captures the exact goal at the failure, and shows
that the `Failure("dest_eq")` is a **downstream symptom**: the inner-loop obligation does not
close because the sealed kernel's execution model (`X86_CONV`, from
`X86_MK_CORE_EXEC_RULE`) raises `Failure("mk_comb: types do not agree")` while taking a
**conditional** `X86_VACCSTEP` onto the reordered epilogue. The inner `ENSURES_WHILE_UP_TAC`
then reverts, the outer-exit ensures goal is left open, and the pass-carries closer destructures
that ensures goal with `dest_eq`. No closer could close these variants without first closing the
step; that is the "larger proof-object refactor" the STOP condition names.

**No `src/` change is shipped.** The exact missing piece is named in §5.

---

## 1. Reproduction and the exact goal at the failure

### 1.1 Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          43          70           0          12          81
Swap:            125          72          53
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T   77G  94% /mnt/1tb_kingston
```

Availability gate: `81 GiB ≥ 3 × 3 G = 9 GiB`; disk `77 G ≥ 3 G`.

The current binary reproduces the HEAD answers for all nine (the digest gate is a no-op
because no code changed):

```
026 emitted=0d4fe663c902 base=0d4fe663c902 MATCH
027 emitted=0d4fe663c902 base=0d4fe663c902 MATCH
029 emitted=0d4fe663c902 base=0d4fe663c902 MATCH
030 emitted=0d4fe663c902 base=0d4fe663c902 MATCH
037 emitted=7976516a3a2d base=7976516a3a2d MATCH
038 emitted=7976516a3a2d base=7976516a3a2d MATCH
039 emitted=7976516a3a2d base=7976516a3a2d MATCH
040 emitted=7976516a3a2d base=7976516a3a2d MATCH
041 emitted=13ceb9020acd base=13ceb9020acd MATCH
```

Command shape (xcii474 §10.4), one process at a time, fresh workdir:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/schedule_reordering_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_NNN.o \
    --answer .bench/xcii513/answers/schedule_reordering_NNN.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir .bench/xcii513/sealed/sh_NNN
```

### 1.2 The `dest_eq` site and goal

An instrumentation build (`FINAL_ENTRY_GOAL`) added an execution-time print at the entry of the
pass-carries closer, whose emitted header is

```ocaml
fun (asl,w) ->
   let _,body = strip_exists w in
   let conjs = conjuncts body in
   let bt = lhs (el 0 conjs) in        (* lhs = fst o dest_eq *)
   ...
```

(emitted at `src/tools/arith_derive/pass_close.rs:594`; the `let (gl,gr) = dest_eq w` in
`total_tac` at line 260 is guarded, this `lhs` is not).

For **026** the closer is applied to the **top-level ensures goal**, not the pass-carries
existential:

```
FINAL_ENTRY_GOAL: ensures x86
(\s. bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
     read RIP s = word (pc + 30) /\
     read R10 s = word i /\ read R8 s = word n /\ read R9 s = word y /\
     read RBP s = word m /\ read RCX s = word x /\ read RDI s = word p /\
     read RSI s = word_add (word z) (word (8 * i)) /\
     bignum_from_memory (word y,n) s = b /\ bignum_from_memory (word x,m) s = a /\
     2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + ... = c + ... /\
     c < 2 EXP (64 * p) /\ val (read R15 s) = c0 /\
     val (read R14 s) = h0 /\ val (read R13 s) = l0)
(\s. ... read RIP s = word (pc + 124) ... )
(MAYCHANGE [...],, MAYCHANGE [CF; PF; AF; ZF; SF; OF],, ...)
FINAL_CONJ_N: 1
```

`conjuncts` of an `ensures` term is a singleton, so `lhs (el 0 conjs)` calls `dest_eq` on a
non-equation and raises `Failure("dest_eq")` uncaught. **037** shows the identical shape (same
`ensures x86` goal, `pc + 30 → …`). The checked variant 031 receives the real goal instead:

```
FINAL_ENTRY_GOAL: exists plo hp k1 k2 a13 a14 a15. …          (8 conjuncts)
===CLOSED=== status=checked … hyp=0 frees=0 axiom_mask=1,2,3
```

So the closer is not mis-selecting a conjunct: it is handed the wrong *goal* because the
preceding exit proof reverted.

---

## 2. The exact failure is upstream: `X86_CONV` on the reordered epilogue

### 2.1 Same answer text, different object, opposite result

`026` and `031` emit **byte-identical** answers (`0d4fe663c902`: verified above). Run against
031's object the same text closes (`status=checked`, live `==CLOSED==`); against 026's object it
raises `dest_eq`. The residual is therefore object-step-shape dependent, not a property of the
tactic text.

### 2.2 The failing step

Instrumenting every `X86_VACCSTEP_KEEP_TAC … "s<N>"` with a try/print (execution-time) on 026:

```
S12_ZT_EXN: Failure("mk_comb: types do not agree")   (* zero-trip tail step s12 *)
S12_NE_EXN: Failure("mk_comb: types do not agree")   (* inner-init step s12 *)
```

with the pre-step goal still a **conditional**:

```
S12_GOAL: val (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1)
                else word m)
          <=
          val (if val (word_add (word i) (word 1)) < n then word_xor (read R15 z0) (read R15 z0)
                else word_sub (word_add (word i) (word 1)) (word n))
```

For **037** the same instrument reports the class across the epilogue tail
(`s12`–`s19`, all `Failure("mk_comb: types do not agree")`) and the closer again receives the
ensures goal.

### 2.3 Why 031 does not fail

Instrumenting 031's `s12`/`s13` with pre-step prints shows the step is taken **unconditionally**:

```
PRE_s12_1: eventually x86 (\s'. bytes_loaded s' … /\
PRE_s13_1: eventually x86 (\s'. bytes_loaded s' … /\
...
CLOSED: True
```

vs 026's `val … <= val …` conditional residual. The reordered epilogue in the nine has the
instructions

* `026/027/029/030`: `add; adc; mov r14,r13; adc; add rsi; mov r15,r14; cmp; jb`
  (copy before the test),
* `037/038/039/040`: `…; cmp; mov r15,r14; jb` (copy between test and branch),
* `041`: `…; cmp; mov r14,r13; mov r15,r14; jb` (both copies after the test),

so the decoded compare/branch condition is left undischarged at the branch→epilogue transition
for these schedules (the emitted `read CF`/`read ZF` resolution does not reduce the decoded
`val (MIN …) <= val (clamped)` condition), and `X86_CONV` is asked to build a **conditional**
step whose target is the reordered `lea` (`lea -0x8(%r9,%rdx,8),%r11` at `0x47` for 026/027/029/030,
at `0x4b`/later for 037–041). The conditional address construction raises `mk_comb: types do not
agree`. 031 (baseline lea order `lea (%rcx,%rax,8),%r12` first) discharges the branch and steps
unconditionally, so it never reaches the conditional path.

Because that inner step fails, the inner `ENSURES_WHILE_UP_TAC` obligation reverts; the outer
exit is left as its `ensures` goal; the `;`-sequenced pass-carries closer is then applied to
that ensures goal and `dest_eq` escapes. The catch-all that swallows the step failure is the
first arm's `TRY`; the `X86_ACCSIM_TAC (1--14)` fallback then fails with `Failure("tryfind")`
(the one caught failure printed in the transcript), so nothing returns the existential.

---

## 3. Digest comparison

The working tree is unchanged (`git status --short` empty before writing this receipt), so the
digest comparison is the identity check that the current binary has not moved HEAD:

```
$ tools/cap.sh 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 /tmp/sweep_xcii513.json
cap.sh: group=1129771 rc=0 sampled_group_peak_rss_kb=32008 max_process_vmhwm_kb=22420
```

Relative to the immediate pre-XCII.511 baseline `.bench/xcii510/sweep.json`:

```
schedule_reordering: changed 9 [0, 16, 35, 36, 37, 38, 39, 40, 41]   # the XCII.511/512 set, pre-existing
instruction_substitution: changed 0 []
```

i.e. the current state is exactly the documented XCII.512 state. The standard answer is
byte-identical:

```
$ ./target/debug/emit_x86 --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii339/x86madd/query.txt --theorem BIGNUM_MADD_CORRECT --op madd \
    --mode answer --out .bench/xcii513/std_check.answer
ac6c4c0ed89f   (169177 bytes)
```

* **Standard `ac6c4c0e…`:** byte-identical.
* **50 substitution answers:** byte-identical (sweep vs `.bench/xcii510`: changed 0). (The
  `.bench/xcii464/answer` store is stale for 12 substitutions; the sweep JSON is the
  authoritative baseline the prior receipts use.)
* **39 checked schedule answers:** byte-identical to the XCII.512 state (only the pre-existing
  `[0,16,35–41]` group differs from xcii510). No variant's answer changed in this task.

---

## 4. Per-variant kernel verdicts

Each run under `3G`, timeout 2400, one at a time; no cap fired and no OOM line appeared
(`sampled_group_peak_rss_kb` ≤ 39 816 in every run). Reproduce with `.bench/xcii513/run9.py`
(logs at `.bench/xcii513/run_NNN.log`).

| variant | answer sha (12) | kernel verdict | exact residual |
| --- | --- | --- | --- |
| 026 | `0d4fe663c902` | not checked | `Failure("dest_eq")` ← `X86_VACCSTEP s12` `Failure("mk_comb: types do not agree")` |
| 027 | `0d4fe663c902` | not checked | `Failure("dest_eq")` (same `mk_comb` class at the epilogue step) |
| 029 | `0d4fe663c902` | not checked | `Failure("dest_eq")` (same class) |
| 030 | `0d4fe663c902` | not checked | `Failure("dest_eq")` (same class) |
| 037 | `7976516a3a2d` | not checked | `Failure("dest_eq")` ← `s12`–`s19` `Failure("mk_comb: types do not agree")` |
| 038 | `7976516a3a2d` | not checked | `Failure("dest_eq")` (same class) |
| 039 | `7976516a3a2d` | not checked | `Failure("dest_eq")` (same class) |
| 040 | `7976516a3a2d` | not checked | `Failure("dest_eq")` (same class) |
| 041 | `13ceb9020acd` | not checked | `Failure("dest_eq")` (same class) |

Verbatim run summary (`.bench/xcii513/run9.py`):

```
026 rc=5 NOT-CHECKED
   ===TACTIC EXCEPTION===
   Failure("dest_eq")
   cap.sh: group=1009702 rc=5 sampled_group_peak_rss_kb=39508 max_process_vmhwm_kb=6232
027 rc=5 NOT-CHECKED
   ===TACTIC EXCEPTION===
   Failure("dest_eq")
   cap.sh: group=1021444 rc=5 sampled_group_peak_rss_kb=39692 max_process_vmhwm_kb=6240
029 rc=5 NOT-CHECKED
   ===TACTIC EXCEPTION===
   Failure("dest_eq")
   cap.sh: group=1033132 rc=5 sampled_group_peak_rss_kb=39696 max_process_vmhwm_kb=6208
030 rc=5 NOT-CHECKED
   ===TACTIC EXCEPTION===
   Failure("dest_eq")
   cap.sh: group=1045708 rc=5 sampled_group_peak_rss_kb=39472 max_process_vmhwm_kb=6192
037 rc=5 NOT-CHECKED
   ===TACTIC EXCEPTION===
   Failure("dest_eq")
   cap.sh: group=1058451 rc=5 sampled_group_peak_rss_kb=39756 max_process_vmhwm_kb=8224
038 rc=5 NOT-CHECKED
   ===TACTIC EXCEPTION===
   Failure("dest_eq")
   cap.sh: group=1071683 rc=5 sampled_group_peak_rss_kb=39704 max_process_vmhwm_kb=6208
039 rc=5 NOT-CHECKED
   ===TACTIC EXCEPTION===
   Failure("dest_eq")
   cap.sh: group=1085662 rc=5 sampled_group_peak_rss_kb=39616 max_process_vmhwm_kb=6184
040 rc=5 NOT-CHECKED
   ===TACTIC EXCEPTION===
   Failure("dest_eq")
   cap.sh: group=1100022 rc=5 sampled_group_peak_rss_kb=39816 max_process_vmhwm_kb=6172
041 rc=5 NOT-CHECKED
   ===TACTIC EXCEPTION===
   Failure("dest_eq")
   cap.sh: group=1114721 rc=5 sampled_group_peak_rss_kb=39636 max_process_vmhwm_kb=6288
cap.sh: group=1009689 rc=0 sampled_group_peak_rss_kb=87848 max_process_vmhwm_kb=19844
```

Because the answers are byte-identical to HEAD, the standard and the 39 checked schedules are
unchanged by construction (nothing in `src/` changed). The previously-recorded checked verdicts
(`000`, `016`, the `ac6c4c0e…` group, `002/017–021/031–034`) stand; the standard was re-emitted
to `ac6c4c0ed89f` above.

---

## 5. The exact missing piece

The nine are **not** a closer-selection defect. To close them, the branch→epilogue transition
must be taken as an **unconditional** step for the reordered schedules (as it already is for
`031`), so that `X86_CONV` never constructs a conditional step onto the displaced `lea`. Three
routes, none inside the allowed files:

1. **Branch resolution (emit.rs, but global).** Discharge the decoded compare/branch condition
   in the precise form `X86_CONV` materialises (`val (MIN …) <= val (clamped)`, or its negation)
   before the epilogue step, instead of only the `read CF`/`read ZF` facts. This changes the
   emitted text for every schedule and the standard, and would need the 39/50 gate re-proven.
2. **Stepper (`X86_CONV`, prelude — out of scope).** Make the conditional step tolerate the
   displaced `lea` address construction instead of raising `mk_comb: types do not agree`.
3. **Proof-object/decoder (larger refactor).** Carry the object's actual epilogue instruction
   order into the simulation so the branch is resolved at the right point.

Making the pass-carries closer **fail closed** would not close any variant: it would only
rename the symptom. The mechanism already exists (`PASS_CLOSE_TACTIC_DIAGNOSTIC`, selected at
`emit.rs:35169–35171` via `answer_substituted_address`) and would print
`TOTAL_GOAL_NOT_TERMINAL: Failure("dest_eq")`, but the underlying inner step would still fail and
the variant would still not be `status=checked`. It would also change the answers of the checked
reordered group (`000`, `016`), so it was **not** shipped without a way to first close the step.

Negative result, reported plainly: **0 of the nine close**, and the residual is named
(`X86_VACCSTEP s12` → `mk_comb` → reverted inner rule → `dest_eq` on the ensures goal), not the
closer shape the brief hypothesised.

---

## 6. Tests, clippy, and working tree

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 901 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=1008318 rc=0 sampled_group_peak_rss_kb=25660 max_process_vmhwm_kb=34368

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
cap.sh: group=1009296 rc=0 sampled_group_peak_rss_kb=98952 max_process_vmhwm_kb=58760

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.02s
cap.sh: group=1009529 rc=0 sampled_group_peak_rss_kb=75928 max_process_vmhwm_kb=51760
```

`git status --short` before writing this receipt:

```
```

(only the git-ignored `.bench/xcii513/` diagnostics and the new receipt are written; no tracked
file changed).

---

## 7. Boundary

* **No `src/` change.** The residual is a kernel/stepper interaction (`X86_CONV` on the
  reordered epilogue), not a closer shape; shipping a closer change would either not compile the
  gap or would alter the checked answers without closing anything.
* **Standard and all 50 substitution answers byte-identical; the 39 checked schedules
  byte-identical** to the XCII.512 state (full-sweep digest comparison, §3).
* **No claim without a checked verdict.** All nine are `not checked`, each with its exact
  residual. `hyp=0`/`frees=0`/`mask=1,2,3` are quoted only for the standard and the sampled
  checked schedules.
* **The task is re-classified:** T11.90.13 is a stepper/decode residual (the displaced-`lea`
  conditional step), not a `dest_eq` closer-shape residual. The next task should target branch
  resolution at the reordered branch→epilogue transition (§5.1) or the prelude stepper (§5.2).
* **Working tree.** Nothing committed or pushed. Diagnostics and answers live under the
  git-ignored `.bench/xcii513/`.
