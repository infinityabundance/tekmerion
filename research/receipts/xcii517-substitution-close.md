# XCII.517 — the substituted inner-operand pointer fact (T11.89.26, P0)

Task: T11.89.26 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.

This receipt records the instruction-substitution inner-body accumulator residual:
its exact form, the root cause (a missing derived pointer fact for the
two-operand address build), the generic derived-fact fix, the digest comparison,
the kernel verdict table, and the **exact remaining pieces**. It claims **no
checked verdict for any substitution variant the kernel did not return
`status=checked` for**.

Verdict up front: **0/50 substitution variants checked.** The derived fact is
correct and necessary, keeps the standard and all 50 schedule answers
byte-identical, and resolves the inner-**body** pointer obligations; but it
surfaces two additional obligations (the inner-**initial** pointer facts) and the
inner-body accumulator close still does not fire. The remaining work is a larger
arithmetic-close redesign (named in §6), so the work stopped there per the brief.

---

## 0. Resource record

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          42          74           0          9          82
Swap:            125          90          34
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T   76G  95% /mnt/1tb_kingston
```

Availability gate: `82 GiB ≥ 3 × 3 G = 9 GiB`; disk `76 G ≥ 3 G`. Every kernel
run was one process at a time under `tools/cap.sh --timeout 2400 3G --` and the
inner `sealed_capture.sh --cap 3G --timeout 2400`. No cap fired, no OOM.

---

## 1. Reproduction and the exact residuals

### 1.1 Variant 000 — inner-body accumulator conservation, plus two inner-initial pointer facts

`tools/sealed_capture.sh` over the frozen XCII.464 inputs
(`instruction_substitution_000`, object sha256
`854848715f36b2ca6c599b3b8b873cd19564c9113a12d89f18fc6e38de770d53`,
query sha256 `ec06648d3869a9d40cd8507675de2bfff286d900ecc0eb8f314ccf840aeaa08b`)
compiled, ran (`kernel rc=0`) and reported `MissingVerdict` (no explicit verdict).
The residual is **3 subgoals** (`.bench/xcii517/sealed_000/verdict.transcript`):

**Subgoal 1 — the inner-body accumulator conservation** (unchanged by this task):

```
`val sum_s4 +
 18446744073709551616 * val sum_s5 +
 340282366920938463463374607431768211456 * val sum_s6 +
 6277101735386680763835789423207666416102355444464034512896 *
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j) =
 18446744073709551616 * h0 +
 l0 +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))`
```

Its hypotheses now include the derived pointer facts (which the pre-fix answer
did **not** carry):

```
41 [`read R11 s0 =
      word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8))`]
42 [`read R12 s0 = word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1))))`]
45 [`read R12 s1 = word_add (word x) (word (8 * (MIN (i + 1) m - (i' + 1))))`]
46 [`read R11 s1 =
      word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8))`]
```

**Subgoal 2 — the inner-initial `x`-pointer fact** (new, exposed by the fact):

```
`word_add
  (word_add (word_add (word_add (if i + 1 < n then word 0
                                else word_sub (word_add (word i) (word 1)) (word n))
                       ...  (eight in-place doublings) ...))
 (word x) =
 word_add (word x)
 (word (8 * (MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n)))))`
```

**Subgoal 3 — the inner-initial `y`-pointer fact** (new):

```
`word_add
  (word_add (... eight in-place doublings of (word_sub (word_add (word i) (word 1))
                                (if i + 1 < m then word_add (word i) (word 1) else word m))
  ...)
 (word y))
 (word 18446744073709551608) =
 word_add (word y)
 (word (8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608))`
```

Interpretation: both initial subgoals are the substituted setup's decoded
`mov dst,index; add dst,dst ×3; add dst,base[; add dst,disp]` chain folded to the
same `lea` word form. They are equal by `word_add` associativity plus
`MIN (i+1) m - (MIN (i+1) m - a) = a`; the emitted initial close does not fold
the doubling chain (§6). No `===CLOSED===`, no `status=checked`, no
`hyp/frees/mask` line.

Variant **004** rewrites only the `x` operand build, and its residual is the same
accumulator goal plus a single `x` inner-initial pointer fact (2 subgoals); see
§4.

### 1.2 Variant 006 — the xor-only control crashes (`X_GEN_TAC`)

`instruction_substitution_006` (a `xor r,r` → `mov r,0` substitution, not the
two-operand build) has an answer byte-identical to the manifest baseline
(`d00e6156…`), because XCII.505 restored the xor-only proof text to preserve its
bytes. That text carries the pre-XCII.495 entry-boundary ghost collision:

```
Stepping to state s7
ANSWER_EXCEPTION: Failure("X_GEN_TAC: invalid variable")
===TACTIC EXCEPTION===
Failure("X_GEN_TAC: invalid variable")
===RESIDUAL===
1 subgoal (1 total)

`forall p m n z x y a b c pc. … ensures x86 …`
```

So in the **current tree** the xor-only class does **not** reach the clean
residual; it crashes. (The XCII.495 answers that reached the clean residual for
006 were changed away by the XCII.505 byte-restore.) This is a separate class
from the address-substituted accumulator residual and is reported, not
claimed fixed.

---

## 2. Root cause and the derived fact (the fix)

### 2.1 The missing fact

The product identity in the inner body is
`B*val mulhi_s2 + val mullo_s2 = (loaded a-word) * (loaded b-word)`, and the
accumulator close must identify `(loaded a-word)*(loaded b-word)` with the
current `bigdigit b (…) * bigdigit a (…)` summand. That needs the loaded-word
addresses related to the bignum regions. The standard `madd` and every
`lea`-based shape get these from the inner-invariant pointer facts
`read R11 s = word_add (word y) (…)` and `read R12 s = word_add (word x) (…)`.

Those facts are rendered by
`positional.rs::inner_recursion_lowered_with_addend` from
`roles.pointer_components()`, which is populated by
`derive_pointer_components`. For the substituted shape the pre-fix emitter
printed:

```
ROUTE_REASON reason=pointer-derivation-refused inner_counter=RBX detail=the inner
operand pointers cannot be derived from the decoded addresses: no decoded pointer
setup produced the operand load base `r11`
```

`derive_pointer_components_x86` recognised the pointer setup **only** as a
`lea dest,[base+index*scale+disp]`. The substitution replaces the `lea` with
`mov dst,index; add dst,dst ×3; add dst,base; add dst,disp`, so no pointer entry
was published, `pointer_components()` stayed empty, the inner invariant carried
no pointer fact, and the product identity could not be built.

### 2.2 The fix (generic; the shared address grammar)

`src/tools/arith_derive/positional.rs`, `derive_pointer_components_x86`:

* a small in-progress `Build` tracker (source register + frozen limb value,
  accumulated immediate, in-place doublings, base register, update count) is
  folded by the `mov`/`add` arms of the setup scan, exactly mirroring
  `eliminate.rs::IndexTracker::apply_setup` / `apply_build_add` /
  `resolve_build_pointer`;
* a completed build (three doublings, a base register, a whole-limb
  displacement) publishes the **same** `(base, Tracked offset, adjust)` pointer
  the `lea` branch publishes, using `super::eliminate::x86_immediate` for the
  `0xfffffffffffffff8` displacement;
* an unrecognised shape drops the build and keeps the conservative refusal — no
  component is invented.

No task, routine, register or step count is named; the recogniser is the same
address grammar XCII.491 already routed through `IndexTracker`.

The result, for variant 000, is the standard-shaped inner-invariant fact:

```
read R11 s = word_add (word y) (word (8 * (((i) + 1) - (MIN (i + 1) m)) + (2 EXP 64 - 8)))
read R12 s = word_add (word x) (word (8 * ((MIN (i + 1) m) - (p1))))
```

Test added (`src/tools/arith_derive/positional.rs`, `xcii436_tests`):
`the_substituted_two_operand_address_build_derives_the_lea_components`
transcribes the decoded 000 setup and asserts the derived components equal the
`lea` form.

---

## 3. Digest comparison

Baseline: current-HEAD emitter rebuilt **without** the fix
(`.bench/xcii517/sweep_base.json`); new: with the fix
(`.bench/xcii517/sweep.json`). Both produced by `.bench/xcii503/sweep.py` over the
frozen XCII.464 inputs. (The committed `.bench/xcii510/sweep.json` is stale
relative to HEAD and is **not** used as the comparison.)

```
schedule_reordering: total=50 emitted=50 changed=0
  changed indices: []
instruction_substitution: total=50 emitted=50 changed=22
  changed indices: [0, 1, 3, 4, 5, 9, 11, 12, 17, 18, 19, 20,
                    24, 25, 26, 28, 35, 40, 44, 46, 47, 49]
```

* **The standard x86 `madd` is byte-identical:**
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` (169,177 B).
* **All 50 schedule answers are byte-identical** (`changed=0`). The schedule
  digests (`ac6c4c0e…` ×27, `0d4fe663…` ×10, `ace4b303…` ×4, `4ca472f4…` ×4,
  `13ceb902…` ×2, `eb10690b…` ×2, `7139899c…` ×1) are unchanged.
* **The 12 xor-only substitution answers are byte-identical** (their build is
  `lea`-based, so the new branch does not fire): indices
  `6,7,8,13,15,21,29,30,31,34,36,43` all unchanged.
* **The 22 changed substitution answers are exactly the two-operand address
  builds.** They gain the pointer facts; they do not close (§4).

Selected before/after digests:

| idx | before (HEAD, no fix) | after (fix) | bytes |
| --- | --- | --- | --- |
| 000 | `5b1e9eae911f0117c1893d88754fcc90ba2d866c2233b152d9ad6b188913db02` | `3d31459ebc05c89b8039e53133de61fd480f47c58c0b882acb676b03a1c653f2` | 171060→171332 |
| 003 | `36f3f9ee657bddc424feea67a9ace8ea619d9b2db0df058766cffc8e620e2fae` | `cea8e80b0d53a8c2cb95066b4f2c9341158138ba920b51ca36dc9eca27319beb` | 170129→170401 |
| 004 | `f0de0f49f5b2001cf324c41680b07adb8c42563400814ec2ff45a9bed2045153` | `03ec58cd0e37615450f2324cc035fe6c4711cafecc19b0ba9d081a877df072e5` | 170004→170276 |
| 006 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | 169234 |

---

## 4. Kernel verdict table

Sampled sequentially, one process at a time, under `3G`, timeout 2400:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/instruction_substitution_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_NNN.o \
    --answer .bench/xcii517/answers/NNN.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii517/sealed_NNN
```

| # | class | kernel rc | verdict | residual |
| --- | --- | --- | --- | --- |
| 000 | two-operand address build (both pointers) | 0 | `MissingVerdict` | 3 subgoals: accumulator conservation + two inner-initial pointer facts (§1.1) |
| 004 | two-operand address build (`x` pointer) | 0 | `MissingVerdict` | 2 subgoals: accumulator conservation + the `x` inner-initial pointer fact |
| 006 | xor-only (`xor`→`mov 0`) | 0 | `TacticException` | `Failure("X_GEN_TAC: invalid variable")` (top-level `ensures`) |

**Rate: 0/50 checked.** No `===CLOSED===`, no `status=checked`, no
`hyp/frees/mask` line. Because no sample closed, the brief's "if a broader sample
closes, run all 50" branch was not taken; the residual per class is reported
instead. The two address-substituted samples share the same two residual kinds —
the inner-body accumulator conservation, and the inner-initial pointer fact(s)
for whichever operand build the substitution introduced (000 rewrites both
pointers, 004 rewrites the `x` pointer).

---

## 5. Required commands (verbatim tails)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 911 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=1583163 rc=0 sampled_group_peak_rss_kb=1039380 max_process_vmhwm_kb=1230476

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.34s
cap.sh: group=1584483 rc=0 sampled_group_peak_rss_kb=5169172 max_process_vmhwm_kb=3830948

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.78s
cap.sh: group=1587655 rc=0 sampled_group_peak_rss_kb=2715508 max_process_vmhwm_kb=1046812
```

The suite is 911 passed (one new test); the tools suite is 171 passed. No test was
weakened.

---

## 6. Boundary and the exact remaining pieces

* **The derived fact is correct and generic.** The recogniser is the same
  address grammar `IndexTracker` uses; it names no routine, register or task.
  The standard and all 50 schedule answers are byte-identical (§3), and the
  inner-**body** pointer facts close in the kernel. What remains is a larger
  arithmetic-close redesign, in three named pieces:

* **Piece A — inner-initial doubling chain.** `emit.rs`'s substituted initial
  close (`init_pointer_x` / `init_pointer_y`) assumes the clean `lea` word form
  `word_add (word y/x) (word …)`. The substituted setup simulates to the nested
  in-place `add dst,dst` chain, so the two initial obligations (§1.1 subgoals
  2–3) are not discharged. A generic arm must fold `n` decoded doublings to
  `word (2^n * index)` (n = 3 here, read from the decoded setup, not a constant)
  and discharge `MIN (i+1) m - (MIN (i+1) m - a) = a` from the zero-trip guard.

* **Piece B — inner-body accumulator close.** With the pointer facts in the
  hypotheses, the `body_accumulator` `EQUAL_FROM_CONGRUENT_REAL` template still
  leaves the accumulator subgoal (§1.1 subgoal 1); it fails before its first
  `YMARK` marker, i.e. in the `MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL` /
  bound stage. The standard closes the identical inner-body instruction sequence
  with the same template, so the substituted goal differs in a way the template
  cannot match; the close must be generalised to consume the derived pointer
  facts (or replaced by the `MADD_PASS_CARRIES`/`NESTED_PASS_STEP` shape close
  used at the terminal step). This is not a lemma change.

* **Piece C — xor-only class.** The 12 xor-only variants use `lea`, so this fix
  does not touch them; their XCII.505-restored answer still crashes
  `X_GEN_TAC: invalid variable` (§1.2). Closing them needs the XCII.495
  entry-boundary/`dest_eq` generic fix re-applied. This *changes their bytes*,
  which is allowed: the brief pins only the **standard** and the **50 schedule**
  answers, not the xor-only substitution answers.

* **No claim without a checked verdict.** No sample closed, so none is claimed.
  Coverage is unchanged; this is a mutation-variant robustness result, not
  independent synthesis, and no frozen or evidence table was touched.

---

## 7. Working tree

```
$ git --no-optional-locks status --short
 M research/axis-a/evidence-keys.csv
 M src/tools/arith_derive/positional.rs
```

`research/axis-a/evidence-keys.csv` was already modified before this task and was
not touched. The only task change is
`src/tools/arith_derive/positional.rs` (the `Build` tracker, the `mov`/`add`
arms, and one test) plus this new untracked receipt. Kernel work lives under the
git-ignored `.bench/xcii517/`. Nothing was committed or pushed.
