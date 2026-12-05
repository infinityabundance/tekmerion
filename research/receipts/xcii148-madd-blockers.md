# XCII.148 — the three named `madd` blockers: core `nsum`, the rule's body variable, and the `P*` invariant pair (T11.26.1 / T11.7.1 / T11.25.5)

**Task.** XCII.147 left three defects on `arm.bignum_madd`: (1) the `b.ls`
split was stated in the plan's `k` while the loop rule freshens the body
variable to `i`; (2) the lowered `ENSURES_WHILE_PADOWN_TAC` failed with
`Failure("dest_binary")`; (3) the emitted `seq_sum` is not defined in the
benchmark's HOL Light, which has core `nsum`.

**Verdict.** (3) is fixed and kernel-verified: the emitted carrier is core
`nsum {k | k < N}`, and the committed telescoping lemmas were re-proved over
that carrier with `hyps=0`, mask `[1,2,3]`.  (1) is fixed: the split and the
inner extent are stated in the rule's body variable `i`; the captured branch
hypotheses are on `i`, not a free `k`.  (2) is fixed, **but the named diagnosis
was wrong**: the `dest_binary` backtrace is `dest_conj` on the loop rule's
invariant argument, so the `P*` rule requires a **two-part invariant** `P /\ Q`;
it is not caused by the inner binder shadowing the outer counter (that shadow
was real and is also fixed).  With the pair `(<accumulator relation>) /\
(read X10 s = word p)`, ghost-captured entry words and the renamed inner
binder, the rule applies in the sealed environment with **no tactic exception**
and produces its five obligations.  The overall close still does not complete
(the outer body simulations and the inner transition are unproved), so
`emit --mode answer` still refuses (`rc=1`) and the evaluator was not run.

Ledger untouched at **253**; the six anchors are byte-identical.

---

## 1. Environment

`free -g` before the work (AGENTS §7):

```
               total        used        free      shared  buff/cache   available
Mem:             125          40          58           0          27          84
Swap:            125          32          93
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          39          51           0          35          86
Swap:            125          34          90
```

Cap = `min(12 G, available/3) = min(12 G, 28 G) = 12 G`.  Every cargo,
emission, anchor and kernel run went through `tools/cap.sh`, one process at a
time: 8 G for cargo, 4 G for `emit`/anchors, 4 G for the telescoping script,
12 G for the sealed capture.  No cap was raised; no HOL rebuild; no network.

Disk:

```
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.1T  153G  88% /mnt/1tb_kingston
```

---

## 2. Fix (3): the emitted carrier is core `nsum`

The benchmark's own HOL Light (`.bench/s2n-bignum-bench/hol-light/iterate.ml`)
defines

```
nsum : (A->bool) -> (A->num) -> num = iterate (+)
NSUM_CLAUSES_NUMSEG_LT:
  nsum {i | i < 0} f = 0 /\
  (!k. nsum {i | i < SUC k} f = nsum {i | i < k} f + f k)
```

and has no `seq_sum` (`grep -rn seq_sum .bench/s2n-bignum-bench` is empty).
The project `seq_sum f N` is exactly the prefix sum, so the emitter now renders

```
nsum {k | k < BOUND} (\k. ...)
```

Every `seq_sum` in `src/tools/arith_derive/expr.rs` and
`src/tools/arith_derive/positional.rs` was replaced (`render_sum`,
`render_weighted_sum`, `render_positional_sum`, `PositionalSum::render`,
`lower_value`, `lower_sum_with_extent`, `inner_summary_lowered`).  A fresh
binder is chosen when the requested binder occurs in the bound (the old inner
binder `k` collided with the invariant's `k`), and the summand is
identifier-renamed to follow it.  The zero-trip branch now discharges the empty
prefix sum with core `NSUM_CLAUSES_NUMSEG_LT`, not the project `NSUM_0`.

### 2.1 The kernel-lemma binding, re-proved over `nsum`

`tools/telescope_check.ml` was rewritten for the natural carrier; the integer
carrier (`iseq_sum`, the signed certificate's internal carrier) is unchanged.
Run in the stamped kernel (no rebuild):

```
$ tools/cap.sh --timeout 600 4G -- bash -c 'cat tools/telescope_check.ml | .bench/hol-light-stamp3/hol.sh'
NSUM_0 hyps=0 mask=[1,2,3] sha256=daafce4eea3e363fa7de47129989ea69337688970d8111e38261b0caceb554d8 statement=forall f. nsum {k | k < 0} f = 0
NSUM_SUC hyps=0 mask=[1,2,3] sha256=a4233558681afb07ecef13a90e073853f688b4abf39a41fba675138d22c1da5c statement=forall f n. nsum {k | k < SUC n} f = nsum {k | k < n} f + f n
TELESCOPE_STEP hyps=0 mask=[1,2,3] sha256=9812992bd17a1e56aa8785dfdaea10d2bcae2325cc76c573cdb0f1935a4de186 statement=forall A p. (forall n. A (SUC n) = A n + p n) ==> (forall N. A N = A 0 + nsum {k | k < N} p)
TELESCOPE_WEIGHTED hyps=0 mask=[1,2,3] sha256=27c80fedde211e1e4418326f3930a3945172885e3173a0f05b7ca076c541d302 statement=forall A w p. (forall n. A (SUC n) = A n + w n * p n) ==> (forall N. A N = A 0 + nsum {k | k < N} (\k. w k * p k))
INT_NSUM_0 ... (unchanged)
INT_NSUM_SUC ... (unchanged)
INT_TELESCOPE_STEP ... (unchanged)
INT_TELESCOPE_WEIGHTED ... (unchanged)
===TELESCOPE_OK===
```

`hyps=0`, mask `[1,2,3]` for all four natural lemmas.  `check_axioms ()`
printed no new axiom.

### 2.2 `kernel-lemmas.json` change

`research/axis-a/kernel-lemmas.json` (natural entries only; the integer entries
and their digests are unchanged):

| id | old statement digest | new statement digest | hyps | mask |
|---|---|---|---|---|
| `NSUM_0` | `f530c23c…31aedd` | `daafce4e…b554d8` | 0 | `[1,2,3]` |
| `NSUM_SUC` | `d1020946…88df54` | `a4233558…c1da5c` | 0 | `[1,2,3]` |
| `TELESCOPE_STEP` | `4390d2c1…5f66ed` | `9812992b…de186` | 0 | `[1,2,3]` |
| `TELESCOPE_WEIGHTED` | `f781f654…b661066a` | `27c80fed…541d302` | 0 | `[1,2,3]` |

The Rust binding in `src/tools/arith_derive/sum.rs`
(`TELESCOPE_STEP_LEMMA`, `TELESCOPE_WEIGHTED_LEMMA`) was updated to the same
digests, so `SummationCertificate::check` and the committed file agree.  The
`scope` note now records that the natural carrier is the benchmark's core
`nsum` and that the signed carrier (`iseq_sum`) is internal metadata, never
emitted into the answer.

---

## 3. Fix (1): the split is scoped to the rule's body variable

`ENSURES_WHILE_UP_TAC` generates its body obligation at a fresh `i`
(`X_GEN_TAC \`i:num\`` in the rule's own proof), while the invariant's literal
binder is `k`.  `KernelPlan` now carries `body_index: "i"` next to
`outer_index: "k"`; the body split and every extent inside the body use
`diagonal_extent_in(body_index)`:

```
ASM_CASES_TAC `(MIN (i + 1) m) - ((i + 1) - n) = 0` THENL
```

The emitted invariant still binds `\k s. ...` (the rule beta-reduces it to
`i`), and the inner summary's `y` index is `i - j`, so `i + j = i` is the
current diagonal.  Captured branch hypotheses (`.bench/xcii148/madd/capture_split_i_v2.console`,
candidate `.bench/xcii148/madd/candidate_split_i_v2.txt`):

```
 20 [`MIN (i + 1) m - ((i + 1) - n) = 0`]
 20 [`~(MIN (i + 1) m - ((i + 1) - n) = 0)`]
```

Both are on the rule's `i`; no free `k` appears.  The zero-trip rewrite is
`ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT]`.

---

## 4. Fix (2): `dest_binary` is `dest_conj` on the invariant

### 4.1 The actual cause

The XCII.147 diagnosis (inner binder shadowing, entry words not
ghost-captured) named real defects, and both are fixed in §4.2, but neither is
the cause of `Failure("dest_binary")`.  A backtrace from the sealed kernel
(`.bench/xcii148/madd/probe_padown_num.console`) shows:

```
Failure("dest_binary")
Raised at Stdlib.failwith in file "stdlib.ml", line 29
Called from Hol_lib.dest_conj in .../basics.ml, line 275
Called from Capture in file "capture.ml", line 13
```

`ENSURES_WHILE_P*_TAC` splits its invariant argument with `dest_conj`
(`.bench/xcii34/gen/x25_prelude_arm.ml`):

```
(fun b a pc1 pc2 pqiv ->
    let gvs,bods = strip_abs pqiv in
    let bodp,bodq = dest_conj bods in
    let piv = list_mk_abs(gvs,bodp)
    and qiv = list_mk_abs(gvs,bodq) in
    ...)
```

So the invariant must be the **pair** `P /\ Q`: `P` is the accumulator relation
and `Q` the end conjunct that need not hold at entry (the comment above the
rule: "Variants where there is an extra conjunct in the end state ... mainly
intended for cases where the last arithmetic operation sets flags").  A single
relation makes `dest_conj` raise `dest_binary` before any loop obligation is
produced.  The upstream `madd` proof passes `(big invariant) /\ (read ZF s <=>
i = MIN (k+1) m)` for exactly this reason.

### 4.2 Ghost capture and binder rename (also required)

`StateRoleMap` gained `entry_ghosts` / `with_entry_ghost`.  `lower_name` at the
entry point returns the ghost, and `outer_body` emits the introductions before
the simulation:

```
X_GEN_TAC `i:num` THEN STRIP_TAC THEN
GHOST_INTRO_TAC `c0:num` `\s. val (read X8 s)` THEN
GHOST_INTRO_TAC `h0:num` `\s. val (read X7 s)` THEN
GHOST_INTRO_TAC `l0:num` `\s. val (read X6 s)`
ENSURES_INIT_TAC "s0" THEN ...
```

The inner invariant no longer mentions the entry state `s0`.  The inner sum
binder is forced to a fresh `j` (distinct from the invariant's `k` and the
body's `i`), and the inner progress binder is `\p:num s. ...`, distinct from
both.  The inner summand reads `x[j] * y[i - j]`.

### 4.3 The exact tactic text that applies

Emitted by `render_kernel_steps` / `outer_body` from `.bench/xcii148/madd/emit148.log`:

```
ENSURES_WHILE_PADOWN_TAC `(MIN (i + 1) m) - ((i + 1) - n):num` `0`
  `pc + 0x50` `pc + 0x70`
  `\p:num s.
      (val (read X6 s) + 2 EXP 64*val (read X7 s)
         + 2 EXP (2 * 64)*val (read X8 s)
       = l0 + 2 EXP 64*h0 + 2 EXP (2 * 64)*c0
         + nsum {j | j < (MIN (i + 1) m) - ((i + 1) - n)}
             (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * (j))))) s)
                * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((i - j)))))) s)))
      /\ (read X10 s = word p)`
```

Applied inside the body after
`GHOST_INTRO_TAC … THEN ENSURES_SEQUENCE_TAC \`pc + 0x50\` \`\s:armstate. …\`
THEN CONJ_TAC THENL [ <prologue>; <inner> ]` (the partial-range rule must see an
`ensures` goal; `ENSURES_SEQUENCE_TAC` leaves the two ensures under one `/\`,
so an explicit `CONJ_TAC` is required).  Candidate:
`.bench/xcii148/madd/candidate_inner_pair2.txt`; transcript:
`.bench/xcii148/madd/capture_inner_pair2.console`.

The rule applies with **no exception** and produces its five obligations; the
transcript shows `0 < MIN (i + 1) m - ((i + 1) - n)`, the entry relation at
`read X10 s = word (MIN…)`, the step at `read X10 s = word i'`, the back edge,
and the exit at `read X10 s = word 0`, all with the ghosts `l0`,`h0`,`c0`.

---

## 5. Outcome of the close

`emit --mode answer` (the brief's exact command) still refuses:

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii148/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii148/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
emit_rc=1        answer.txt ABSENT
```

Because `answer.txt` is absent, `combine-answer-and-setup.py` and
`run-answers.sh` were correctly **not** run: no judge `OK`, no `PROFILE`, no
answer size/SHA.

The exact remaining goal is the **outer-body simulation**, not the inner rule.
The tactic that produces it is the emitted schedule
`ENSURES_WHILE_UP_TAC` + `ARM_ACCSTEPS_TAC` + the split of §3.  One residual
objective (the outer exit, verbatim from
`.bench/xcii148/madd/capture_inner_pair2.console`, residual #1) is:

```
ensures arm
 (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\
      read PC s = word (pc + 132) /\
      2 EXP (64 * p) * (2 EXP 64 * val (read X7 s) + val (read X6 s)) +
      bignum_from_memory (word z,p) s =
      c + nsum {x9 | x9 < p}
            (\x9. 2 EXP (64 * x9) *
                  nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)}
                       (\k1. x[k1] * y[x9 - k1])))
 (\s. read PC s = word (pc + 144) /\
      bignum_from_memory (word z,p) s = lowdigits (a * b + c) p /\
      (m + n <= p
       ==> 2 EXP (64 * p) * val (read X0 s) +
           bignum_from_memory (word z,p) s = a * b + c))
 C
```

What is still unproved is proof plumbing the ticket did not name:

1. the outer body's **prologue** simulation from `inv i` to the branch
   (`pc + 0x10` → `pc + 0x38`), including the accumulator-window update;
2. the **epilogue** and the terminal `lowdigits`/`nsum` bridge (the
   `BIGDIGITSUM_WORKS` step is rendered but not applied);
3. the inner rule's five obligations: the prologue-to-inner-entry simulation,
   the inner step (`read X10 s = word i'`), the inner back edge, the inner
   entry, and the inner exit;
4. the split's zero-trip branch needs the outer sum split at `x9 = i`
   (`NSUM_ADD_SPLIT`) before the empty diagonal term can be rewritten to `0`;
   the emitted `ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT]` alone does not fire on
   the invariant's `x9`-bounded inner sum.

None of these is the mathematics: the corrected carried window `A < B^3`
still replays `Proved` (residue `3138550867693340381917894711603833208041954350195162480640`).

---

## 6. Code change

| file | change |
|---|---|
| `src/tools/arith_derive/expr.rs` | `nsum_prefix` (core carrier), `contains_ident`/`fresh_binder`/`rename_ident`; the three indexed-sum renderers emit `nsum {k \| k < bound}` with a capture-avoiding binder |
| `src/tools/arith_derive/positional.rs` | `IndexExpr` lowerings to `nsum`; `KernelPlan.body_index` + `diagonal_extent_in`; `StateRoleMap.entry_ghosts` + `with_entry_ghost` + `entry_ghost_intros`; `inner_summary_lowered` uses the body counter and a fresh `j`; `inner_recursion`/`inner_recursion_lowered` emit the `P /\ Q` pair with `read <counter> s = word p`; `outer_body` emits the body variable, the ghosts and the `i`-scoped split |
| `src/tools/emit.rs` | the `VarArith::Madd` arm sets `body_index: "i"`, registers the decoded counter token (`x9`, not the logical `k`), and installs the entry ghosts (`l0`,`h0`,`c0`) (12 insertions, 2 deletions, confined to the arm) |
| `tools/telescope_check.ml` | natural lemmas re-proved over core `nsum`; integer lemmas unchanged |
| `research/axis-a/kernel-lemmas.json` | the four natural digests/statements updated (§2.2) |
| `src/tools/arith_derive/sum.rs` | the two natural binding digests updated |
| `tests/tools_arith_derive.rs` | `nsum` expectations, `body_index`, and a new test pinning the `P /\ Q` pair, the ghosts and the `i`/`j` scoping |

`git diff --stat` (final):

```
 CHANGELOG.md                         |  22 +++++
 TODO.md                              |  30 +++++-
 research/axis-a/kernel-lemmas.json   |  20 ++--
 src/tools/arith_derive/expr.rs       | 112 +++++++++++++++++-----
 src/tools/arith_derive/positional.rs | 278 ++++++++++++++++++++++++++++++++++++++++++++-----------
 src/tools/arith_derive/sum.rs        |  10 +-
 src/tools/emit.rs                    |  14 ++-
 tests/tools_arith_derive.rs          |  93 +++++++++++++------
 tools/telescope_check.ml             |  40 ++++----
 9 files changed, 479 insertions(+), 140 deletions(-)
```

No whole-file reformat of `emit.rs`: the change is confined to the madd arm; no
anchor path reaches it.

---

## 7. Tests and clippy

`cargo test --offline` (all suites; `.bench/xcii148/madd/cargo-test.log`):

```
test result: ok. 120 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out   (tools_arith_derive)
... every suite: 0 failed ...
test accepted_count_matches_the_verdict_csvs ... ok
```

`accepted_count_matches_the_verdict_csvs` passes, so the ledger is untouched at
**253**.

Clippy:

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s)
cap.sh: group=2636132 rc=0 sampled_group_peak_rss_kb=2185920 max_process_vmhwm_kb=751404
```

rc = 0, no warning.

---

## 8. Six anchors byte-identical

`emit` and `emit_x86` rebuilt from this tree, then all six anchors re-emitted,
one capped process at a time, into `/tmp/anchors148/` (nothing under
`.bench/s2n-bignum-bench` was written):

```
$ sha256sum /tmp/anchors148/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts.

---

## 9. What this does **not** prove

- **No answer was emitted.** `emit --mode answer` refuses (`rc=1`), so the
  evaluator was not run: no judge `OK`, no `PROFILE`, no answer size/SHA.
- **The body is not closed.** The three named blockers are gone and the inner
  rule applies; the outer prologue/epilogue and the inner five obligations are
  still unproved (§5).
- **The `dest_binary` diagnosis in XCII.147 was wrong.** The cause is the
  `P*` rule's `dest_conj`, not the binder shadow; the shadow was real and is
  fixed, but fixing only it does not remove the exception.
- **The carrier is fixed for the natural sums the answer emits.** The signed
  `iseq_sum` remains an internal certificate carrier and is not emitted.
- **Scope.** Base `B = 2^64`, `p` a 64-bit word count, equality case `m+n <= p`.
  Nothing is claimed for `m+n > p`.
- **Rows.** Both `madd` rows stay `superseded`; the ledger is untouched at 253.

## 10. Reproduce

```
$ free -g
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii148/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii148/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt  # rc=1, absent
$ tools/cap.sh --timeout 600 4G -- bash -c 'cat tools/telescope_check.ml | .bench/hol-light-stamp3/hol.sh'  # ===TELESCOPE_OK===
$ .bench/xcii148/madd/capture.sh .bench/xcii148/madd/candidate_split_i_v2.txt   # split hyps on i
$ .bench/xcii148/madd/capture.sh .bench/xcii148/madd/candidate_inner_pair2.txt   # inner PADOWN applies, no exception
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
