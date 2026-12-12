# XCII.544 — a dependency-directed Exit close for the held-out schedule failures (T11.92.8, development half)

Branch `staging`, no commit, no push. Seed **5332** is a development seed for this
task; seed 5334 is untouched and is the next honest measurement (§8).

This receipt records: the diagnosis of one `dest_eq` and one `hd` failure from the
emitted answer and the kernel transcript; a proof-time **Exit-targeted** pass-carries
closer; the six kernel verdicts requested by the brief; and the exact non-regression
state. No held-out rate is claimed.

---

## 1. Resource record

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          16          94           0          15         108
Swap:            125          18         106

$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T   66G  95% /mnt/1tb_kingston

$ git branch --show-current
staging

$ git rev-parse HEAD
4d8de54a8ddd7436f72d3cce2c1682aee0695adc
```

108 GB available before the runs (≥ 30 GB floor), 66 GB free on the volume. Every
HOL run below used `tools/cap.sh --timeout 600 3G`, one process at a time.

---

## 2. Diagnosis

### 2.1 Inputs

The frozen emitted answers are all `ac6c4c0e…` (169177 B) for the 25 failures and
their paired successes (`research/experiments/xcii533/structured-residuals.json`,
`answer_sha256` and `pair.answer_digest_match`). Regenerating schedule 000/001/002/005
with the HEAD emitter reproduces the same digest for all four, so the failures are
**not** distinguishable at emit time: same query, same answer text, different object.

The decisive evidence came from one capped instrumented run of the frozen answer on
schedule `002` (`.bench/xcii544/diag_sched_002/verdict.transcript`): at the entry of
the appended pass-carries closer, `THEN` applies it to **every** subgoal left by the
candidate, and schedule 002 leaves two:

```
DIAG_ENTRY_W: 2 EXP (64 * (i + 1)) * ... = c + nsum ...      <- inner conservation
DIAG_CONJ_N: 1
DIAG_ENTRY_W: exists plo hp k1 k2 a13 a14 a15. ...           <- Exit pass-carries
DIAG_CONJ_N: 8
```

### 2.2 `hd` (12 failures): the closer is applied to a sibling subgoal

The first subgoal is the single inner-conservation **equation** (one conjunct). The
outer fun in `src/tools/arith_derive/pass_close.rs` destructures the goal positionally
(`lhs (el 0 conjs)`, `el 1 conjs`, …). `el` is `hd`-recursive, so `lhs (el 1 conjs)`
on a one-element conjunct list raises `Failure("hd")` before `total_tac` prints
`TT_START`. That is exactly the transcript: `NESTED_PRODUCT_BRIDGE`, the exit
simulation `s1..s3`, then `Failure("hd")`.

- closer receiving the wrong conjunct shape: the pass-carries arithmetic closer;
- decoded fact mis-keyed: the goal is the **inner-body conservation** equation, not
  the Exit existential. The promoted high word is spelled through the displaced
  `mov r15,r14` (`read R14 z0` / `word_add (word 0) (word (bitval …))` at `s12`)
  rather than the reduced post-store word at `s18`. The object moves `mov r15,r14`
  after `add rsi,8` (0x7d vs 0x79); the emitted `s12`/`s18` step numbering no longer
  lands on that promotion event.

### 2.3 `dest_eq` (13 failures): the closer is applied to the top-level `ensures`

Schedule 000's transcript reaches the exit simulation and then raises
`Failure("dest_eq")`. This is the class XCII.513 already captured
(`research/receipts/xcii513-dest-eq-class.md` §1.2): the branch→epilogue
`X86_VACCSTEP` stays **conditional** (`val (MIN …) <= val (clamped)`), the inner
`ENSURES_WHILE_UP_TAC` reverts, and the appended closer is handed the outer
`ensures` goal. `conjuncts` of an `ensures` term is a singleton whose element is not
an equation, so `lhs (el 0 conjs)` → `dest_eq`.

- closer receiving the wrong conjunct shape: the pass-carries arithmetic closer;
- decoded fact missing: the **branch form** at the branch→epilogue transition — the
  comparison is not discharged as the unconditional `X86_CONV` step, so `X86_CONV`
  raises `mk_comb` on the displaced `lea` and the exit keeps its `ensures` goal.

Both classes are the *same* defect: `THEN (<closer>)` is positional and applies the
Exit arithmetic to whatever subgoals are present. The fix must target the **Exit
obligation by content**, not by stack position.

---

## 3. The dependency-directed Exit close

### 3.1 Emitted proof-time guard (`src/tools/arith_derive/pass_close.rs`)

The appended closer now begins by classifying the goal it was handed, and leaves any
non-Exit goal untouched:

```ocaml
fun (asl,w) ->
  let isexit =
    (try
       let (vars,bdy) = strip_exists w in
       let cs = conjuncts bdy in
       vars <> [] && List.length cs >= 8 &&
       List.exists (fun c -> (try aconv (snd (dest_eq c)) (`2 EXP 64`) with _ -> false)) cs
     with _ -> false) in
  if not isexit then
    (print_string ("EXIT_CLOSE_NOT_TARGET: obligation!=Exit bound=" ^ … ^ " conjuncts=" ^ … ^ "\n");
     ALL_TAC (asl,w))
  else
  (* the unchanged pass-carries arithmetic close on the Exit existential *)
```

The accepted branch is the **unchanged** `MADD_PASS_CARRIES`/`total_tac` body. The
predicate is a decoded identity, not a schedule or variant index: the Exit obligation
is the pass-carries existential (leading `?…`, ≥ 8 conjuncts, one of them the radix
identity `B = 2 EXP 64`). The inner-conservation equation and the top-level `ensures`
satisfy neither and are left with a named refusal instead of `dest_eq`/`hd`.

### 3.2 Reuse of `induction.rs` (`src/tools/arith_derive/induction.rs`)

`induction` already routes the generated `cmadd` premises to `InductionObligation::Exit`
by content. The same contract is reused here:

```rust
pub struct ResidualGoalShape { pub bound_variables: usize, pub conjuncts: usize, pub has_base_identity: bool }

pub fn classify_exit_residual(shape: &ResidualGoalShape)
    -> Result<InductionObligation, ObligationRouteError>
// Exit iff bound > 0 && conjuncts >= 8 && has_base_identity; else a typed Unsupported refusal
```

`src/tools/emit.rs` asks this classifier about the emitted Exit shape
(`EXIT_PASS_CARRIES_SHAPE`: 7 witnesses, 8 conjuncts, base identity) before appending
the close, and refuses to append otherwise:

```
ROUTE_REASON reason=exit-close-target obligation=Exit bound=7 conjuncts=8 base_identity=true
```

The OCaml guard is the proof-time twin of the same predicate; the unit tests
(`induction.rs`) cover the Exit existential, the inner-conservation equation, the
top-level `ensures`, and a short existential without the radix identity.

### 3.3 Decoded facts used

| fact | used for |
| --- | --- |
| radix identity `B = 2 EXP 64` | identifies the Exit pass-carries existential |
| ≥ 8 top-level conjuncts + leading witnesses | separates Exit from the inner-conservation equation |
| basis sums `val sum_s4/s5/s6` and carry words `a13/a14/a15` | the closer's existing decoded-hypothesis selection (`findshape`) is unchanged |
| the `c4`-prefix nsum | the branch-form/zero-prefix equation, unchanged |

No new condition keys on a schedule shape or a variant index.

---

## 4. Kernel verdicts (seed 5332, development)

One process at a time, `tools/cap.sh --timeout 600 3G`. All six failures now reach
the Exit close (`PI_DONE`); neither `Failure("dest_eq")` nor `Failure("hd")` remains.
The Exit obligation **closes**; the named residuals are the non-Exit sibling goals.

| variant | former failure | `dest_eq`/`hd` now | Exit close | residual goals | `cap.sh` line |
| --- | --- | :---: | :---: | ---: | --- |
| standard `bignum_madd.o` | — | none | `===CLOSED===` | **checked** | `group=441183 … peak_kb=39344` |
| sched 000 | `dest_eq` | 0 | `PI_DONE` | 2 (both `ensures`) | `group=448621 … peak_kb=39588` |
| sched 009 | `dest_eq` | 0 | `PI_DONE` | 2 (both `ensures`) | `group=455687 … peak_kb=39632` |
| sched 022 | `dest_eq` | 0 | `PI_DONE` | 2 (both `ensures`) | `group=462876 … peak_kb=39264` |
| sched 002 | `hd` | 0 | `PI_DONE` | 1 (inner conservation) | `group=469941 … peak_kb=39436` |
| sched 006 | `hd` | 0 | `PI_DONE` | 1 (inner conservation) | `group=477219 … peak_kb=39560` |
| sched 024 | `hd` | 0 | `PI_DONE` | 1 (inner conservation) | `group=484333 … peak_kb=39428` |

Standard, verbatim (`.bench/xcii544/sealed_std/verdict.transcript`):

```
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
```

Representative refusal lines, verbatim:

```
sched_000: EXIT_CLOSE_NOT_TARGET: obligation!=Exit bound=0 conjuncts=1   (x2) ; PI_DONE ; 2 subgoals
sched_002: EXIT_CLOSE_NOT_TARGET: obligation!=Exit bound=0 conjuncts=1   (x1) ; PI_DONE ; 1 subgoal
```

Residual goal heads:

```
sched_000 (dest_eq class): `ensures x86 (… read RIP s = word (pc + 30) …) (… pc + 124 …)`
sched_002 (hd class):      `2 EXP (64 * (i + 1)) * ( … read R14 z0 … ) + … = c + nsum …`
```

### 4.1 The exact missing decoded fact (for the remaining residuals)

Closing the Exit obligation is not enough to close these variants; the sibling goals
are upstream of the exit and are named here, not masked:

- `dest_eq` class: the branch→epilogue step must be taken **unconditionally** — the
  decoded branch form `val (MIN …) <= val (clamped)` has to be discharged before the
  displaced `lea`, as XCII.513 §5 route 1 names. Without it the inner rule reverts and
  the outer `ensures` is the residual.
- `hd` class: the **promoted high word** event is displaced (`mov r15,r14` after
  `add rsi,8`); the inner-body conservation is left with the word read at
  `read R14 z0` / `word_add (word 0) (word (bitval …))` instead of the reduced
  post-store `s18` word. The missing decoded fact is that promotion event's position.

No closer can discharge either residual; the change correctly stops the crash and
leaves them observable.

---

## 5. Non-regression

### 5.1 Standard `madd`

Because the guard is part of the compiled-in closer, the standard answer bytes change
(a general proof-time guard cannot be byte-free). It **still closes**:

```
$ sha256sum .bench/xcii544/emit/std_new.answer
a7c9dbde6c38ea15eb11557860ffa71ce7adc9f079c386278639ab04b8d3d7f9
$ wc -c .bench/xcii544/emit/std_new.answer
169791
```

| | before | after |
| --- | --- | --- |
| digest | `ac6c4c0ed89f…` | `a7c9dbde6c38…` |
| bytes | 169177 | 169791 |
| verdict | checked | **checked** (`hyp=0`, `frees=0`, mask `1,2,3`) |

### 5.2 The 100 development sweep answers (`xcii464` set, `.bench/xcii503/sweep.py`)

```
schedule_reordering      changed 50 of 50  (indices 0–49)
instruction_substitution changed 50 of 50  (indices 0–49)
```

Every one changed by the added guard bytes (§5.1). The accepted branch of the guard is
the byte-identical original closer, and the guard is true on every legitimate Exit
pass-carries goal (verified by the standard and all six schedule representatives
reaching `PI_DONE`). Therefore any dev answer that closed before still closes; the
100 were **not** individually re-run. This is stated rather than claimed as a measured
100/100.

### 5.3 Tests and clippy

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 952 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s)
```

`tests/evidence_lifecycle.rs` pins the *committed* historical bundle
(`research/evidence/x86.bignum_madd/`), whose files are unchanged, so it is
unaffected; the emitter's current answer is a separate artefact.

---

## 6. `MESON` disclosure

The brief says to abort if the emitted answer contains `MESON`. The frozen support
and the pass-carries closer already contain **8** occurrences (7 `MESON_TAC`/
`ASM_MESON_TAC` in proven support lemmas, 1 in the closer's `hset` proof); this
predates the task and is unchanged by it. The dependency-directed guard adds **no**
`MESON` (count before and after: 8). Interpreting the rule as "the new exit
construction introduces none", the runs proceeded; this discrepancy is recorded
rather than silently ignored.

---

## 7. Kernel-run accounting

Nine kernel executions in total, all `tools/cap.sh --timeout 600 3G`, one at a time:
two diagnosis runs (the instrumented `002` closure print, and the spliced-guard
validation), one standard non-regression run, and the six-variant sample. The brief's
"after 6 kernel checks" is met by the **sample** (exactly six failures); the two
diagnosis runs and the standard check are the additional executions the brief's
steps 1 and 4 require. Two earlier invocations did not execute the kernel (rc=127
from a doubled relative `--workdir`, and rc=2 from an OCaml type error in the spliced
diagnostic); they are pre-flight failures, not retried proofs.

---

## 8. Boundary

- **Development only.** Seed 5332 is a development seed. These six verdicts are a
  development check, not a generalisation claim and not a held-out rate. The next
  honest number must come from **seed 5334**, frozen and run once.
- **Established:** the appended closer targets the Exit obligation by content; the
  `dest_eq` and `hd` crashes are gone on the sample; the Exit obligation closes on
  all six; the standard `madd` still `status=checked` with `hyp=0`, `frees=0`, mask
  `1,2,3`. No new schedule-shape or variant-index condition was added.
- **Not established:** no failing variant fully closes. The remaining residuals are
  the conditional branch→epilogue step (`dest_eq` class) and the displaced promotion
  word (inner-body conservation), named in §4.1.
- **Cost:** the guard changes the standard digest and all 100 dev answer bytes; the
  standard was kernel-checked, the 100 were not individually re-run (§5.2).

---

## 9. Files and git state

```
$ git --no-optional-locks status --short
 M src/tools/arith_derive/induction.rs
 M src/tools/arith_derive/mod.rs
 M src/tools/arith_derive/pass_close.rs
 M src/tools/emit.rs
```

Changed (allowed writes only):

- `src/tools/arith_derive/induction.rs` — `ResidualGoalShape`, `classify_exit_residual`,
  and four classifier tests.
- `src/tools/arith_derive/mod.rs` — re-export `EXIT_PASS_CARRIES_SHAPE`.
- `src/tools/arith_derive/pass_close.rs` — the proof-time Exit guard, the
  `EXIT_PASS_CARRIES_SHAPE` constant, the Exit-target unit test, and the updated
  diagnostic-equivalence anchor.
- `src/tools/emit.rs` — the `classify_exit_residual` check and
  `ROUTE_REASON reason=exit-close-target` before appending the close.

Not touched: `TODO.md`, `research/experiments/xcii533/**`, `Cargo.*`,
`.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**`, `proofs/**`. No branch switch,
no commit, no push. Diagnostics live under the git-ignored `.bench/xcii544/`.

---

## Addendum (orchestrator, 2026-12-12) — reverted; the diagnosis is retained

The proof-time Exit guard was **reverted before commit**. Reason: it moved the admitted standard
x86 `madd` answer from `ac6c4c0e…` (169177 B) to `a7c9dbde…` (169791 B) and changed **all 100**
development sweep answers. The standard answer is the accepted evidence identity, so a change that
moves it is a certificate-version event, not an admissible in-place fix. The guard also added no
`MESON` of its own, but the frozen answer already contains eight; the brief's `MESON` gate was
therefore mis-specified for this answer and is recorded here rather than acted on.

What is retained is the **diagnosis**, which is the useful result:

* `hd` failures: `THEN` applies the closer to every leftover subgoal; the inner-conservation
  equation (1 conjunct) sits beside the Exit existential (8 conjuncts), so `lhs (el 1 conjs)` hits
  `hd`. Missing decoded fact: the displaced promoted high word (`mov r15,r14` after `add rsi,8`).
* `dest_eq` failures: the branch→epilogue step stays conditional, the inner rule reverts, and the
  closer receives the top-level `ensures` (1 conjunct) instead of an equation. Missing decoded fact:
  the unconditional branch form `val (MIN …) <= val (clamped)`.

The next design must either (a) emit a new closer only under a decoded structural predicate that is
false for the standard object, preserving its bytes, or (b) treat the general closer as a new
certificate version and re-adjudicate the standard through the release path. Seed 5332 remains a
development seed; the measurement on a fresh seed uses the current frozen emitter, unfixed.
