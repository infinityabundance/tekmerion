# XCII.590 — `cmadd` induction: the two back edges settle (8 → 6) and the invariant corrected

Task: T11.98.7 / T11.100.8. Reduce the eight remaining `x86.bignum_cmadd`
obligations (XCII.562 §A.3). Repository `/mnt/1tb_kingston/Tekmerion`, branch
`staging`, HEAD `1a2886f`. Nothing committed, tagged or pushed.

**Result in one line:** the two loop **back edges** are discharged in the kernel
(both are the single decoded `jne` from the test back to the head), the residual
drops **8 → 6**, and this required correcting the principal invariant in two
ways: the carried accumulator must be `val R11 + bitval CF` (the true carry-in
is split between `R11` and `CF`), and the invariant's `q` conjunct must carry the
test's `ZF` fact. No verdict is claimed: the two preservations, the two
initialisations, the tail boundary and the `MIN p n = 1` case remain open, and
the tail boundary is **not provable as stated** without a `p ≤ n` case split.

Every number below is from a file or command output under `.bench/xcii590/`.

---

## 0. Resource record

```text
$ free -g   (before the first run)
               total        used        free      shared  buff/cache   available
Mem:             125          29          64           0          32          95
```

Each kernel run used the XCII.562 harness, one process, `-j1`,
`tools/cap.sh --timeout 900 3G`, peak `max_process_vmhwm_kb=307908` (≈0.29 GiB);
the 3 G cap never fired. Six kernel executions were used (allowed: 8 / 150 min):

| run | answer | workdir | outcome |
|---|---|---|---|
| 1 | `.bench/xcii590/backedge.answer` | `.bench/xcii590/sealed_backedge` | 8 subgoals (both back edges reduced to a RIP equality) |
| 2 | `.bench/xcii590/backedge2.answer` | `.bench/xcii590/sealed_backedge2` | 7 subgoals (tail back edge closed) |
| 3 | `.bench/xcii590/inv_backedge.answer` | `.bench/xcii590/sealed_inv_backedge` | **6 subgoals** (both back edges closed) |
| 4 | `.bench/xcii590/diag_init.answer` | `.bench/xcii590/sealed_diag_init` | aborted (raw `X86_STEPS_TAC` over a conditional, `Failure("tryfind")`) |
| 5 | `.bench/xcii590/diag_init2.answer` | `.bench/xcii590/sealed_diag_init2` | aborted (`Failure("mk_comb: types do not agree")`) |
| 6 | `.bench/xcii590/final.answer` | `.bench/xcii590/sealed_final` | **6 subgoals**, the emitted artifact |

The command (identical for every run except `--answer`/`--workdir`):

```text
$ tools/cap.sh --timeout 900 3G -- .bench/xcii522/capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii522/cmadd.statement.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --answer <answer> --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/<workdir>
```

Runs 4–5 are honest diagnostics, not verdicts: the raw simulation aborts at a
conditional branch (the simulator leaves RIP symbolic, so the next `X86_CONV`
cannot decode). They are recorded, not retried.

---

## 1. The eight obligations and their status

The eight goals from XCII.562 §A.3 (decimal addresses; `1=0x1`, `45=0x2d`,
`78=0x4e`, `107=0x6b`, `117=0x75`, `126=0x7e`). Status is the final run.

| # | term | pre → post | identity | status |
|---|------|-----------|----------|--------|
| 1 | `forall i` | `pc+117` → `pc+107` | tail back edge | **settled** |
| 2 | `forall i` | `pc+107` → `pc+117` | tail preservation | open |
| 3 | `ensures` | `pc+78` → `pc+107` | tail initialisation | open |
| 4 | `0 < p - MIN p n - 1` | — | tail boundary | open (unprovable as stated, §5) |
| 5 | `forall i` | `pc+78` → `pc+45` | principal back edge | **settled** |
| 6 | `forall i` | `pc+45` → `pc+78` | principal preservation | open |
| 7 | `ensures` | `pc+1` → `pc+45` | principal initialisation | open |
| 8 | `ensures` | `pc+1` → `pc+126` | `MIN p n = 1` case | open |

The six that remain (verbatim goal headers, `.bench/xcii590/final.residual.txt`):

```text
1  `forall i.`              RIP 107 -> 117   tail preservation
2  `ensures x86`            RIP  78 -> 107   tail initialisation
3  `0 < p - MIN p n - 1`                     tail boundary
4  `forall i.`              RIP  45 ->  78   principal preservation
5  `ensures x86`            RIP   1 ->  45   principal initialisation
6  `ensures x86`            RIP   1 -> 126   MIN p n = 1
```

---

## 2. The fix

### 2.1 The principal invariant was wrong in two places (corrected)

`src/tools/emit.rs`, `cmadd_principal_answer_tactic`. Before, the accumulated
relation carried only `val (read R11 s)` and the `q` conjunct was the duplicate
`read R10 = word (MIN - i)`. Two corrections:

1. **The carry split.** The preamble (`mul; add %rax,(%rsi); mov %rdx,%r11`)
   leaves the low product in memory and the high product in `R11`, but the
   carry-out of `add` stays in `CF` and is consumed by the loop head's
   `adc`. The true carry-in is `R11 + CF`. With `R11` alone the invariant is
   false at the head whenever the addition carries; e.g. base 10, `z0=7`,
   `c·x0=27`: it would claim `4 + 10·2 = 34`, while the true value is
   `4 + 10·(2+1) = 34` only with the `CF` term. The emitted accumulator is now
   `(val (read R11 s) + bitval (read CF s))`.
2. **The `ZF` fact.** The loop test is `dec rcx; jne`. The back edge can prove
   the `jne` is taken only if `ZF` is known to reflect `RCX`. That fact was not
   in the invariant (the principal back edge's pre is `p i ∧ q i`), so the goal
   reduced to the bare `read RIP s1 = word (pc + 45)` and could not close. The
   `q` conjunct now carries
   `(read ZF s <=> read RCX s = word 0)` alongside the frame fact. At the head
   the fact holds (`i+1 > 0`, `ZF` false); the body's `dec rcx` re-establishes it.

### 2.2 Both back edges routed by identity, fail-closed

A new emitter helper emits the single-step tactic for the decoded back edge:

```text
(fun g -> try
   (X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
    X86_SIM_TAC BIGNUM_CMADD_EXEC (1--1) THEN ASM_SIMP_TAC[GSYM VAL_EQ_0]) g
 with e -> (print_string ("CMADD_PBACK_FAIL: " ^ Printexc.to_string e ^ "\n"); ALL_TAC g))
```

(the tail uses the same body with tag `CMADD_TBACK_FAIL`). `GSYM VAL_EQ_0`
turns the residual `word i = word 0` into `i = 0`, refuted by `0 < i`. The
principal `THENL` is now `[ASM_ARITH_TAC ; ALL_TAC ; ALL_TAC ; <back edge> ;
<exit>]`; the tail `THENL` is `[ALL_TAC ; ALL_TAC ; ALL_TAC ; <back edge> ;
<terminal>]`. Both are routed through the existing
`arith_derive::InductionObligation::BackEdge` selector, so neither can land on
the initialisation or preservation premise, and a refused route reverts to the
untouched goal (no `` `CMADD_PBACK_FAIL` `` / `` `CMADD_TBACK_FAIL` `` appears in
the final transcript — both applied).

### 2.3 Emitted artifact

```text
$ ./target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii449/cmadd.query \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out .bench/xcii590/final.answer
$ sha256sum .bench/xcii590/final.answer
87a33ce2883c33e9928c025c5acd3b160cd9f4352878bf5b35d4a8e80e13158c
$ wc -c .bench/xcii590/final.answer
5246
$ grep -o MESON .bench/xcii590/final.answer | wc -l
0
```

The release and debug emitters produce the identical bytes, and the debug bytes
are identical to the kernel-verified `.bench/xcii590/inv_backedge.answer`.

---

## 3. Kernel verdict/subgoal trajectory

```text
run 1  backedge.answer      ===RESIDUAL===  8 subgoals (8 total)
                            both back edges reduced to a RIP equality
run 2  backedge2.answer     ===RESIDUAL===  7 subgoals (7 total)
                            tail back edge closed; principal still
                            `read RIP s1 = word (pc + 45)`
run 3  inv_backedge.answer  ===RESIDUAL===  6 subgoals (6 total)
run 6  final.answer         ===RESIDUAL===  6 subgoals (6 total)
```

Final transcript tail (`.bench/xcii590/final.log`), verbatim:

```text
===RESIDUAL===
6 subgoals (6 total)
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=163853 rc=5 sampled_group_peak_rss_kb=29936 max_process_vmhwm_kb=6200
```

Kernel `rc=0`; no `===CLOSED===`, no `status=checked`, no `hyp`/`free`/`mask`
(`MissingVerdict`); the 3 G/900 s cap did not fire.

---

## 4. Why the remaining six did not settle

* **Preservation (principal #6 / tail #2)** and **initialisation (principal #7 /
  tail #3)** need the one-limb store arithmetic: the simulation establishes the
  updated limb, but the invariant is stated over `bignum_from_memory (word z,p)`
  and an `nsum`, so the proof must rewrite "one limb changed" into the
  `NSUM` extension and the digit split, per step. That is a real proof
  obligation, not a tactic wrapper; the two diagnostic runs show the raw
  simulation also stops earlier, at the first conditional branch, because
  `X86_STEPS_TAC` leaves RIP symbolic and the next decode fails
  (`Failure("tryfind")`; the zero-trip close avoids this by asserting the RIP
  after the branch). No further attempt was made after the diagnostics.
* **`MIN p n = 1` (#8) is not a single-iteration boundary.** When `MIN p n = 1`
  the principal loop is single-trip (preamble only), but the **tail loop**
  still runs `(p - MIN p n) - 1 = p - 2` times for `p > 2`; the goal is the full
  `pc+1 → pc+126` run, so it needs its own tail induction, not a boundary
  argument. The task's premise that this case is a single iteration does not
  hold on the decoded control flow.
* **Tail boundary (#4) is unprovable as stated.** The exit tactic applies the
  tail `ENSURES_WHILE_PADOWN_TAC` with count `(p - MIN p n) - 1` unconditionally,
  so it emits the side condition `0 < (p - MIN p n) - 1`. That is false when
  `p ≤ n` (e.g. `p = 2`, `n = 5 ⇒ MIN = 2 ⇒` count `0`). The exit obligation
  therefore needs a case split on `p - MIN p n = 0` versus `> 0`; the `p ≤ n`
  branch is a straight-line store/terminal run, not a loop. This is a structural
  gap in the exit routing, not a missing tactic.

The principal back edge is the smallest obligation that was both well-posed and
mechanically dischargeable; the tail back edge followed from the same tactic.
The remaining six are each named and scoped above.

---

## 5. Non-regression (verbatim)

Emissions (`.bench/xcii589/nonreg.py`, current `target/debug/emit` /
`emit_x86`): **diff = 0 / 30**.

```text
x86_madd                     ac6c4c0ed89f6988  169177 B  MATCH
arm_demont_p256              f9e95c242bebbfd6   1681 B  MATCH
arm_demont_p256k1            0dd3a8169b99fd28   5686 B  MATCH
arm_demont_sm2               43e574f701658515   1680 B  MATCH
arm_demont_p521              eb8d0c4e6abca7f4   6614 B  MATCH
x86_p256_alt                 bd4904baaff7ae9d   2054 B  MATCH
6 ARM corpus demont (n=4..9)   0f873a8d… … 5246160e…  MATCH
18 x86 corpus (lg/adx/sf n=4..9) 1ed90f19… … 20eb7a59…  MATCH
total=30 diff=0
```

100-variant sweep (`.bench/xcii570/sweep_debug.sh .bench/xcii590/sweep
.bench/xcii464/answer`):

```text
schedule_reordering:        assembled=50 emitted=50 identical_compare=50 differ_compare=0
instruction_substitution:   assembled=50 emitted=50 identical_compare=50 differ_compare=0
```

Tests / clippy:

```text
cargo test --offline --lib arith                        350 passed; 0 failed
cargo test --offline --lib constructive_shape_tests      21 passed; 0 failed
cargo test --offline --test evidence_lifecycle           25 passed; 0 failed
cargo test --offline --test axis_a_ledger                 7 passed; 0 failed
cargo test --offline --test tools_arith_derive           176 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings       rc=0 (no warnings)
```

The live cmadd test now asserts the corrected principal accumulator
(`val R11 + bitval CF`), the `ZF` conjunct, the two routed back edges and their
fail-closed tags, and that the exit/terminal remain in the last slot.

---

## 6. Census refresh (the mandated `src/` consequence)

`src/tools/emit.rs` changed, so the committed emission census was regenerated so
`evidence_lifecycle` stays green (the same write-outside-the-file-list the brief
names in its Method, and the XCII.589 precedent). Only identity metadata moved:

```text
$ python3 tools/emission_census.py --tasks-file .bench/xcii590/census-tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=261
compiler_revision 1a2886fca1a98074908dda4311f62ee73d210a48
emitter_source_sha256 4a5d4dfda65757994375ca17559cf0efbed8a844e40354190b6873a4b464ad5a

old 261 new 261
added []   removed []
emitted_sha256 changed 0   matches changed 0
audit_sha256 changed 0     emission_path changed 0
```

`x86.bignum_cmadd` is **not** in the 261-row population, so the target's new
answer changes no census cell. `tools/evidence_dimensions.py --refresh-emission`
reported `changed 0` (the table was byte-unchanged); the checks:

```text
--check-emission : rows 261, currently_reproducible_yes 215 / not_yes 46 (rc=0)
                   emitter_binary_sha256 arm=eb742d1c…  x86=af4ee7b3…
--check-dimensions: rows 261, dimensions_checked 2349,
                     policy_differences_recorded 0, policy_regressions 0 (rc=0)
```

---

## 7. Files and git state

```text
$ git --no-optional-locks status --short
 M research/axis-a/current-emission.csv
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
```

```text
$ git --no-pager diff --stat
 research/axis-a/current-emission.csv | 522 ++++++++++++++++-------------------
 src/tools/emit.rs                    |  56 +++++-
 tests/tools_arith_derive.rs          |  33 +++-
```

* `src/tools/emit.rs` — corrected principal invariant (`val R11 + bitval CF`;
  `ZF` conjunct), `cmadd_back_edge_tactic(exec, tag)` helper, and identity-routed
  `BackEdge` in both the principal and tail `THENL` chains.
* `tests/tools_arith_derive.rs` — the live cmadd test's assertions updated to
  the corrected invariant and the two fail-closed back edges.
* `research/axis-a/current-emission.csv` — the census refresh (metadata only).
* `.bench/xcii590/**` — git-ignored runs, answers, logs, residuals, `mk*.py`.

Not touched: `research/sealed/**`, `coverage.csv`, `TODO.md`, `README.md`,
`research/axis-a/evidence-dimensions.csv` (byte-unchanged), `.bench/s2n-bignum/**`
edit, `.bench/ml_files/**`, `proofs/**`, any human proof. No branch switch,
commit, tag or push.

---

## 8. Honest boundary

* **Established (kernel-checked):** the two loop back edges are discharged; the
  residual is 6 subgoals. This required the principal invariant to carry the
  `CF` split and the test's `ZF` fact; without the `ZF` fact the principal back
  edge is stuck at `read RIP s1 = word (pc + 45)`.
* **Not established:** no `===CLOSED===`/verdict. The two preservations, the two
  initialisations, the tail boundary and the `MIN p n = 1` case remain open.
  The tail boundary is not provable as emitted without a `p ≤ n` case split in
  the exit route; the `MIN p n = 1` case still contains the arbitrary tail loop
  and is not a single-iteration boundary.
* **Diagnostic runs 4–5 aborted** and are reported as such, not as verdicts.

---

# XCII.590 continuation — the `RDX` invariant defect and the three blocked steps

Task: continue XCII.590. Attack principal initialisation (1→45), principal
preservation (45→78), then tail initialisation (78→107); stop before the tail
boundary and `MIN p n = 1`. Same repo/branch; nothing committed or pushed.

**Result in one line:** the attacks found a **concrete defect in the invariant**
— `read RDX s = word c` is false because the loop's `mul %r9` clobbers `RDX`
with the product high word — and it is removed from both the principal and tail
invariants (kernel-checked, count stays **6**). With that fixed, each of the
three transitions was driven to its exact residual and stopped:

| step | transition | outcome | residual |
|---|---|---|---|
| 1 | principal initialisation | not settled | word arithmetic + a bignum identity whose pre-state link to `d` was dropped across the limb-0 store (30 hyps) |
| 2 | principal preservation | not settled | 4 word-arithmetic facts + a bignum identity whose pre-state carried relation was dropped across the body store (34 hyps) |
| 3 | tail initialisation | not settled | the decoded `je` at `0x5b` branches on `p - MIN p n = 0`: the `p <= n` split (31 hyps) |

No net subgoal reduction (6 → 6), but the invariant is now sound and the three
blockers are named. The sub-goal count trajectory is **6 → 6**.

## C.0 Resource record (this continuation)

Seven kernel executions (limit 8), all `cap.sh --timeout 900 3G`, one process,
`-j1`; peak `max_process_vmhwm_kb=307716` (≈0.29 GiB); the 3 G cap never fired.

| run | answer | outcome |
|---|---|---|
| 1 | `cont_diag_s6.answer` | stepped `1--6`; exposes the symbolic RIP after the first `je` |
| 2 | `cont_pinit.answer` | `p<n` split + 14-step sim; the `RDX` residual appears |
| 3 | `cont_nordx.answer` | plain emitted answer after the RDX fix: **6 subgoals** |
| 4 | `cont_pinit_nordx.answer` | init residual after the fix (7 subgoals: 2 branches) |
| 5 | `cont_pres.answer` | preservation residual (6 subgoals) |
| 6 | `cont_tinit2.answer` | tail-init entry diagnostic (6 subgoals) |
| (mis-slot) | `cont_tinit.answer` | TINIT landed on the tail *boundary*; the fail-closed wrapper reverted it — discarded |

## C.1 The `RDX` defect (step 1 finding)

The principal preamble stores `c` in `R9` (`mov %rdx,%r9`), loads `x0
(`mov (%r8),%rax`), then `mul %r9`, which writes **`RDX:RAX = x0 * c`**; `RDX`
thereafter holds the product high word. `mov %rdx,%r11` copies it to `R11`, but
`RDX` is never restored. The invariant constrained `read RDX s = word c`, which
is therefore true only when `x0*c < 2^64`. The kernel agrees: the initialisation
residual contains the unsolved conjunct

```text
read RDX s14 = word c
```

and the state has `RDX` in the `MAYCHANGE` list (so no fact about it survived).
Fixed by deleting `read RDX s = word {c} /\` from **both** invariants (the tail
never reads `RDX` either). The `R9 = c` conjunct is kept (the loop reads `R9`).

## C.2 Step 1 — principal initialisation (1→45)

Case-split `p < n` (so `MIN p n` and the decoded register collapse), substitute
`MIN p n`, then `ENSURES_INIT_TAC` + `X86_STEPS_TAC (1--14)`. The `p < n` branch
residual, **30 hypotheses**, verbatim:

```text
(if val (word_sub (word p) (word 1)) = 0
 then word (pc + 80)
 else word (pc + 45)) = word (pc + 45) /\
word_sub (word p) (word 1) = word (p - 1) /\
word_sub (word p) (word p) = word (p - p) /\
word 1 = word (p - (p - 1)) /\
read (memory :> bytes (word z,8 * p)) s14 +
2 EXP (64 * (p - (p - 1))) * (val (read R11 s14) + bitval (read CF s14)) =
d + c * nsum {j | j < p - (p - 1)} (\j. 2 EXP (64 * j) * bigdigit a j)
```

The four word-arithmetic conjuncts are closable; the bignum identity is not:
the simulation's `ASSUMPTION_STATE_UPDATE_TAC` **drops** the pre hypothesis
`bignum_from_memory (word z,p) s0 = d` because the body writes limb 0, so the
residual has no link between the written memory and `d`. **Named missing fact:**
the destination decomposition (limb 0 + untouched suffix) and the source digit
`bigdigit a 0 = val(read bytes64 (word x))`, exposed *before* the store (e.g.
`BIGNUM_FROM_MEMORY_EXPAND` + `BIGDIGIT_BIGNUM_FROM_MEMORY`/digitisation), then
carried across it. The `p < n` split also doubles the goal; without a full
close it is not committed to the emitter.

## C.3 Step 2 — principal preservation (45→78)

The body is straight-line (no conditional), so `X86_SIM_TAC (1--10)` runs it.
Residual, **34 hypotheses**, verbatim:

```text
word_sub (word (i + 1)) (word 1) = word i /\
word_add (word (MIN p n - (i + 1))) (word 1) = word (MIN p n - i) /\
read (memory :> bytes (word z,8 * p)) s10 +
2 EXP (64 * (MIN p n - i)) * (val (read R11 s10) + bitval (read CF s10)) =
d + c * nsum {j | j < MIN p n - i} (\j. 2 EXP (64 * j) * bigdigit a j) /\
word_add (word (MIN p n - (i + 1))) (word 1) = word (MIN p n - i) /\
(val (word (i + 1)) = val (word 1) <=>
 word_sub (word (i + 1)) (word 1) = word 0)
```

The four word-arithmetic/ZF conjuncts are closable. The bignum identity is not:
the **pre-state carried relation is absent from the 34 hypotheses** — the loop
body writes memory and `R11`/`CF`, so the assumption update discards it. Same
root cause as step 1: the route needs the per-limb store decomposition to keep
the carried relation across the write. This is a structural route change, not a
tactic wrapper, and is stopped here.

## C.4 Step 3 — tail initialisation (78→107)

Entry from the principal test is **not** a fixed straight line: after
`jne; adc $0,r11; test rdi; je 0x5b`, the decoded `je` at `0x5b` branches on
`RDI = p - MIN p n`. The diagnostic stops at `s4` with (`31 hypotheses`):

```text
read RIP s4 =
  (if val (word (p - MIN p n)) = 0
   then word (pc + 123)
   else word (pc + 89))
```

So tail initialisation needs the **`p <= n` split** as well (when `p = MIN` the
tail store is skipped); this is the same split deferred for the tail boundary and
`MIN p n = 1`. Stopped here per the task order.

## C.5 Kernel confirmation of the RDX correction

Plain emitted answer (no diagnostic tactic), `cont_nordx.answer` = release
`cont_final.answer`, sha256
`fa678f58a0267c5dc92301471f84b81001b5ca034ed555a93fa6c9da65061fe1`, 5200 B,
`MESON` 0:

```text
===RESIDUAL===
6 subgoals (6 total)
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { ... }
cap.sh: group=208283 rc=5 sampled_group_peak_rss_kb=39720 max_process_vmhwm_kb=6216
```

No `CMADD_PBACK_FAIL` / `CMADD_TBACK_FAIL`; both back edges still close with the
RDX-free invariant. The six subgoals are unchanged: tail preservation,
tail initialisation, tail boundary, principal preservation, principal
initialisation, `MIN p n = 1`.

## C.6 Non-regression (verbatim)

30 emissions (`.bench/xcii589/nonreg.py`):

```text
x86_madd            ac6c4c0ed89f6988  169177 B  MATCH
arm_demont_p256     f9e95c242bebbfd6   1681 B  MATCH
arm_demont_p256k1   0dd3a8169b99fd28   5686 B  MATCH
arm_demont_sm2      43e574f701658515   1680 B  MATCH
arm_demont_p521     eb8d0c4e6abca7f4   6614 B  MATCH
x86_p256_alt        bd4904baaff7ae9d   2054 B  MATCH
total=30 diff=0   (6 ARM + 18 x86 corpus all MATCH)
```

```text
cargo test --offline --lib arith                      350 passed; 0 failed
cargo test --offline --lib constructive_shape_tests    21 passed; 0 failed
cargo test --offline --test tools_arith_derive        176 passed; 0 failed
cargo test --offline --test evidence_lifecycle         25 passed; 0 failed
cargo test --offline --test axis_a_ledger               7 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings    rc=0 (no warnings)

schedule_reordering:      assembled=50 emitted=50 identical_compare=50 differ_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0
```

## C.7 Census refresh

`emit.rs` changed (RDX removal), so the census was regenerated:

```text
rows 261
emitter_source_sha256 73faf5b4c9f853c419bdec822c458479347ae8cea038c796e028bea6a05f5118
emitted_sha256 changed 0   matches changed 0   audit_sha256 changed 0   emission_path changed 0
--refresh-emission: changed 0
--check-dimensions: policy_regressions 0
```

`x86.bignum_cmadd` is not in the 261-row population, so no census answer cell
changes.

## C.8 Files and git state

```text
$ git --no-optional-locks status --short
 M research/axis-a/current-emission.csv
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
 M research/receipts/xcii590-cmadd-induction.md
```

* `src/tools/emit.rs` — removed the false `read RDX s = word {c} /\` conjunct
  from the principal and tail invariants (no other change; the back-edge
  routing and the corrected CF/ZF terms are inherited from the committed
  XCII.590 state).
* `tests/tools_arith_derive.rs` — the live cmadd test now asserts the invariant
  does **not** constrain the clobbered `RDX`.
* `research/axis-a/current-emission.csv` — census refresh (metadata only).
* `.bench/xcii590/**` — this continuation's answers, logs, residuals, scripts.

## C.9 Honest boundary

* **Established (kernel-checked):** the invariant's `RDX = c` conjunct is false
  and is removed from both loops; the residual remains **6** and both back
  edges still close. The three requested transitions were driven to exact
  residuals with named missing facts.
* **Not established:** no transition settled; the trajectory is **6 → 6**. The
  common blocker is that the emitted simulation drops the carried
  bignum/carry relation across a limb store; settling initialisation/
  preservation needs the per-limb destination decomposition exposed before the
  store. Tail initialisation additionally needs the `p <= n` split. Tail
  boundary and `MIN p n = 1` were not attempted (deferred designs).

---

# XCII.590 continuation 2 — the store-bridge route, its two further gaps, and the stop

Task: implement the structural route (source-digit fact + per-limb destination
decomposition + tail `p <= n` split) and re-run each transition. Same
repo/branch/HEAD `7d31249`; nothing committed.

**Result in one line:** the route was implemented and kernel-tested in
`.bench/xcii590/**`; it **refuses**, and the tests exposed that the plain
`X86_SIM_TAC` stepper has **two** gaps, not one: (a) the pre-state carried
relation is dropped across the limb store (already known), and (b) the
`mul`/`add` **arithmetic is erased between steps** (no `read RAX`/`read RDX`
facts survive), so the digit split `new + B·CF = old + lo`, `lo + B·hi = c·x`
is unavailable. The store decomposition alone therefore cannot close the
identity; the route additionally needs retained per-step arithmetic (the
`ACCSTEPS`/`VSTEPS_KEEP` + `ACCUMULATE_ARITH` machinery). No transition
settled and **no `src/` change was landed** (an unproven route is not emitted).

Subgoal trajectory: **6 → 6** (the emitted answer is unchanged from HEAD).

## D.0 Resource record

Four kernel executions this round, all `cap.sh --timeout 900`:

| run | answer | cap | outcome |
|---|---|---|---|
| 1 | `r2_probe9.answer` | 3G | stepped 1--9 (pre-store); 7 subgoals (2 init branches) |
| 2 | `r2_decomp.answer` | 3G | `Fatal error: allocation failure during minor GC` at 2.88 GiB (step s9) |
| 3 | `r2_decomp.answer` | **6G** | same fatal at 6.02 GiB → **divergence, not the cap** |
| 4 | `r2_decomp2.answer` | 3G | reached step s10, then `Failure("mk_comb: types do not agree")` |

Runs 2–4 needed the 6 G escalation recorded here: run 2 aborted at 2.88 GiB
under 3 G with `allocation failure during minor GC`; run 3 at 6 G reproduced it
at 6.02 GiB, proving the abort is an unbounded rewrite, not the virtual cap.
Peak on the clean runs ≈ 0.29 GiB.

## D.1 Run 1 — the pre-store probe (step 9, `~(p<n)` branch)

After `X86_STEPS_TAC (1--9)` (before the limb-0 store) the useful facts **are**
present (`r2_probe9.residual.txt`):

```text
read (memory :> bytes (word z,8 * p)) s9 = d          (destination)
read (memory :> bytes (word x,8 * n)) s9 = a          (source)
read R11 s9 = word 0 ; read R9 s9 = word c            (preamble)
```

but there is **no** `read RAX s9`/`read RDX s9` fact (the `mul` results are in
`MAYCHANGE` only). So the source digit `val(read bytes64 x)` and the product
high/low are not exposed at the point the store is about to run.

## D.2 Runs 2–4 — the decomposition attempt

* **Run 2–3 (naive `ASM_SIMP_TAC[BIGNUM_FROM_MEMORY_EXPAND]`).**
  `BIGNUM_FROM_MEMORY_EXPAND` is a recursive rewrite
  (`bignum(a,k) → … + 2^64·bignum(a+8,k-1)`), so as a simp rule it unfolds the
  suffix forever. The run diverges: `Fatal error: allocation failure during
  minor GC` (2.88 GiB at 3 G, 6.02 GiB at 6 G). This is a tactic divergence,
  not a memory-cap artefact.
* **Run 4 (LHS-only `EXPAND` + `RULE_ASSUM_TAC`).** Applying `EXPAND` once with
  `GEN_REWRITE_TAC LAND_CONV`, then rewriting the split with
  `RULE_ASSUM_TAC(REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES])`, **proves** the
  decomposition
  `bignum(z,p) = val(read bytes64 z) + 2^64·bignum(z+8,p-1)` and the ghosted
  `L0 + 2^64·S0 = d`. Stepping then executes the store (s10) and fails with
  `Failure("mk_comb: types do not agree")` in the state-update of the ghost/
  suffix assumption against the `bytes64` write. That is a library-level
  mismatch between the `bytes` (num) decomposition and the `bytes64` (int64)
  store, not a missing hypothesis.
* **Even if run 4 had carried the suffix,** the post residual would still lack
  the digit split: the `mul` high/low and the `add` carry are not in the step
  context (D.1). The identity
  `new + B·CF = L0 + lo`, `lo + B·hi = c·x`, `bigdigit a 0 = val(read bytes64 x)`
  therefore cannot be closed by `X86_SIM_TAC` alone.

## D.3 The named designs the route still needs

1. **Keep the accumulator arithmetic.** Replace `X86_SIM_TAC` in the
   preservation/initialisation bodies with an accumulating stepper
   (`X86_ACCSTEPS_TAC` / `X86_VSTEPS_KEEP_TAC` followed by
   `ACCUMULATE_ARITH_TAC`), as the generated `madd` proof does, so the `mul`
   high/low, the `adc` carry and the `add` store value survive to the close.
2. **Store bridge in the type the store uses.** Express the per-limb
   decomposition against `read (memory :> bytes64 …)` (int64), not the
   `read (memory :> bytes …)` (num) form, or prove a small `bytes`↔`bytes64`
   bridge lemma once; run 4 shows the state update rejects the num/int64 mix.
3. **Tail `p <= n` split.** Tail initialisation cannot reach `pc+107` when
   `p = MIN` (the `je` at `0x5b` skips the tail and runs to `pc+126`); the exit
   route must split on `p - MIN p n = 0` *before* applying the tail loop, and
   handle the `p = MIN` path as the recorded terminal/`MIN`-family, separately.

None of these is a one-line tactic; the plain `X86_SIM_TAC` route is
structurally insufficient for the four loop transitions.

## D.4 Per-transition status

| transition | status | exact residual / failure |
|---|---|---|
| principal initialisation (1→45) | refuses | decomposition proves, store step `mk_comb`; and the post identity lacks the digit split (mul/add erased) |
| principal preservation (45→78) | not reached | same two gaps; the body additionally needs the store bridge |
| tail initialisation (78→107) | refuses | the `je` at `0x5b` branches on `p - MIN p n = 0`; needs the `p <= n` split |

## D.5 Emitted state and census

`src/` was **not** changed (no transition settled; an unproven route is not
landed). The emitted answer is HEAD's `fa678f58a0267c5dc92301471f84b81001b5ca034ed555a93fa6c9da65061fe1`
(5200 B, `MESON` 0, **6 subgoals**, both back edges settled, RDX-free
invariant). Because the emitter source identity is unchanged, the census was
**not** refreshed in this round.

## D.6 Non-regression (verbatim)

```text
x86_madd            ac6c4c0ed89f6988  169177 B  MATCH
arm_demont_p256     f9e95c242bebbfd6   1681 B  MATCH
arm_demont_p256k1   0dd3a8169b99fd28   5686 B  MATCH
arm_demont_sm2      43e574f701658515   1680 B  MATCH
arm_demont_p521     eb8d0c4e6abca7f4   6614 B  MATCH
x86_p256_alt        bd4904baaff7ae9d   2054 B  MATCH
total=30 diff=0

cargo test --offline --lib arith                      350 passed; 0 failed
cargo test --offline --lib constructive_shape_tests    21 passed; 0 failed
cargo test --offline --test tools_arith_derive        176 passed; 0 failed
cargo test --offline --test evidence_lifecycle         25 passed; 0 failed
cargo test --offline --test axis_a_ledger               7 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings    rc=0 (no warnings)

schedule_reordering:      assembled=50 emitted=50 identical_compare=50 differ_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0
```

## D.7 Files and git state

```text
$ git --no-optional-locks status --short
 M research/receipts/xcii590-cmadd-induction.md
```

Only the receipt changed; `src/`, `tests/`, `research/axis-a/**` are untouched
from HEAD `7d31249`. The experimental answers/logs are under `.bench/xcii590/`
(git-ignored): `r2_probe9.*`, `r2_decomp.*`, `r2_decomp6.*`, `r2_decomp2.*`,
`r2_init_probe.py`, `r2_init_decomp.py`.

## D.8 Honest boundary

* **Established:** the store decomposition is provable (run 4) but insufficient;
  the `X86_SIM_TAC` route erases the `mul`/`add` arithmetic so the digit split
  is unavailable; `BIGNUM_FROM_MEMORY_EXPAND` diverges as a simp rule; and the
  num/`bytes64` mix fails the state update (`mk_comb`). These pinpoint the two
  remaining gaps beyond the store bridge.
* **Not established:** no transition settled; 6 → 6; no verdict; no `src/`
  change and therefore no census refresh. The next step is the accumulator/
  keep stepper plus a `bytes`↔`bytes64` store-bridge lemma, and the tail
  `p <= n` split — a stepping redesign, not a tactic wrapper.
