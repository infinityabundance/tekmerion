# XCII.150 — discharging the five residual `madd` subgoals (T11.26.1 / T11.7.1)

**Status: 3 of 5 subgoals discharged; the close does not complete.**
XCII.149 left five structural subgoals after `ENSURES_WHILE_UP_TAC` and
`ENSURES_WHILE_PADOWN_TAC` applied with no tactic exception.  This receipt
composes the per-branch tactic script from the emitted typed plan, discharges the
`p = 0` case, the outer initial and the outer back edge in the sealed capture,
and records the exact residual goal of the two that remain — the outer exit
(terminal `nsum`/`lowdigits` bridge) and the inner-rule bundle (inner
accumulator congruence + `nsum` split).  The emitter is corrected to carry the
register/source frame the discharged branches need.  No `answer.txt` is produced,
so the evaluator is **not** run and no judge `OK` is claimed.

---

## 1. Environment (`AGENTS.md` §7)

```
$ free -g                     # session start
               total        used        free      shared  buff/cache   available
Mem:             125          39          48           0          38          86
Swap:            125          34          90

$ free -g                     # after the proof runs
               total        used        free      shared  buff/cache   available
Mem:             125          37          54           0          34          88
Swap:            125          37          87

$ df -h .
/dev/nvme1n1p1  1.3T  1.1T  152G  88% /mnt/1tb_kingston
```

Cap = `min(12G, available/3)` = **12G** for the HOL capture; 8G for `cargo`; 4G
for `emit` and each anchor.  Every command ran through `tools/cap.sh`; one proof
at a time.  No network was used.  The upstream proof file is not on the capture
load path (`capture150.sh` builds the machine code from the ELF and the goal from
the retrieved `query.txt`).

The capture harness is `.bench/xcii150/madd/capture150.sh`; it compiles the
stamp3 kernel + the approved genuine prelude (`.bench/xcii34/gen`) and prints
`===RESIDUAL===` / `===CLOSED===`.  A run takes ≈31 s.

---

## 2. The composed tactic script (from the typed plan)

### 2.1 The frame the emitted invariant needed

XCII.149 emitted the outer invariant as the carried/positional relation only.
That relation is enough to *state* the loop, but the per-pass simulations read
registers and source arrays it never names, so the body/exit cannot execute.
The correct invariant prepends the register/source frame, derived from the same
`StateRoleMap` (`RegisterRole::Counter` → `X9`, `RegisterRole::Bound` →
`X0/X2/X4`, `ArrayRole` pointers → `X1/X3/X5`, `ArrayRole::source_value` →
`x`/`y`):

```
read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\
read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\
read X9 s = word k /\
bignum_from_memory (word x,m) s = a /\
bignum_from_memory (word y,n) s = b /\
2 EXP (64 * k) * (2 EXP 64*val (read X7 s) + val (read X6 s)) +
bignum_from_memory(word z,p) s = c + nsum {x9 | x9 < k}
  (\x9. 2 EXP (64 * x9) *
        nsum {k1 | k1 < (MIN (x9 + 1) m) - ((x9 + 1) - n)}
        (\k1. val (read (memory :> bytes64
                 (word_add (word x) (word (8 * ((((x9 + 1) - n) + k1)))))) s) *
              val (read (memory :> bytes64
                 (word_add (word y) (word (8 * ((x9 - (((x9 + 1) - n) + k1))))))) s)))
```

The destination array is deliberately absent from the frame (it advances); only
the read-only sources `x` and `y` are captured.  `lower_outer_frame` emits
exactly this, and `outer_invariant` now prepends it (§7).

### 2.2 Outer schedule (`ENSURES_WHILE_UP_TAC` over the decoded counter)

Decoded geometry (1-based steps, `.o` disassembly): prologue `5--20`
(`pc+0x10..pc+0x4c`), inner `21--28` (`pc+0x50..pc+0x6c`), inner back edge `29`
(`pc+0x70`), epilogue `30--34` (`pc+0x74..pc+0x84`), outer test `34`
(`pc+0x84`), `b.lo` `35` (`pc+0x88`), `mov x0,x6` `36` (`pc+0x8c`).

```
W64_GEN_TAC p THEN … THEN X_GEN_TAC pc THEN
REWRITE_TAC[NONOVERLAPPING_CLAUSES; C_ARGUMENTS; C_RETURN; SOME_FLAGS;
            fst BIGNUM_MADD_EXEC] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
ASM_CASES_TAC `p = 0` THENL
 [ <p = 0>,                                   (* §2.3 *)
   ENSURES_WHILE_UP_TAC `p:num` `pc + 0x10` `pc + 0x84` `<frame /\ relation>` THEN
   ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
    [ <initial>, <body — PADOWN>, <back edge>, <exit> ] ]
```

### 2.3 The five subgoals

**(1) Outer exit** `pc + 0x84 → pc + 0x90`, three decoded steps (`cmp; b.lo`;
not taken because `read X9 = word p` and `read X0 = word p`; `mov x0,x6`).
Tactic attempted:

```
ARM_SIM_TAC BIGNUM_MADD_EXEC (1--3)
```

No exception; it executes and leaves the terminal arithmetic (§3.2), which is
**not** closed.

**(2) Outer back edge** `pc + 0x84 → pc + 0x10`, two decoded steps
(`cmp; b.lo` taken because `read X9 = word i < word p = read X0`).  Discharged:

```
X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
ARM_SIM_TAC BIGNUM_MADD_EXEC (1--2) THEN ASM_REWRITE_TAC[]
```

**(3) The inner-rule bundle** — `ENSURES_WHILE_PADOWN_TAC` over the decoded
diagonal extent, at the decoded `pc + 0x50` / `pc + 0x70`, with the paired
inner invariant (relation `/\` counter `X10`) `/\` `ZF <=> p = 0`:

```
X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
GHOST_INTRO_TAC `l0:num` `\s. val (read X6 s)` THEN
GHOST_INTRO_TAC `h0:num` `\s. val (read X7 s)` THEN
ENSURES_WHILE_PADOWN_TAC `(MIN (i + 1) m) - ((i + 1) - n):num` `0`
  `pc + 0x50` `pc + 0x70` `\p:num s. ((relation at progress p) /\ read X10 s = word p)
                                    /\ (read ZF s <=> p = 0)`
```

The rule applies with **no tactic exception**.  Its antecedent is the five-part
bundle quoted in §3.2.  For a full close this branch also needs an
`ASM_CASES_TAC` on `MIN (i+1) m - ((i+1)-n) = 0` before the rule (the rule's
`a < b` side condition is otherwise unprovable on a zero-trip pass) and the four
piece tactics below; they are **not** discharged here.

**(4) Outer initial** `pc → pc + 0x10`, four decoded steps (`cbz` not taken
because `p ≠ 0`; three `mov`s zero the accumulator/counter).  Discharged:

```
ARM_SIM_TAC BIGNUM_MADD_EXEC (1--4) THEN
REWRITE_TAC[VAL_WORD_0; CONJUNCT1 LT; EMPTY_GSPEC; NSUM_CLAUSES;
            MULT_CLAUSES; EXP; ADD_CLAUSES] THEN
ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES]
```

**(5) The `p = 0` case** `pc → pc + 0x90`, one decoded step (`cbz` taken to the
`ret` at `0x90`).  Discharged:

```
ARM_SIM_TAC BIGNUM_MADD_EXEC [1] THEN
REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
RULE_ASSUM_TAC(REWRITE_RULE[GSYM BIGNUM_FROM_MEMORY_BYTES]) THEN
ASM_SIMP_TAC[LE; ADD_EQ_0; BIGNUM_FROM_MEMORY_TRIVIAL; LOWDIGITS_0;
             VAL_WORD_0; ADD_CLAUSES; MULT_CLAUSES] THEN
REPEAT STRIP_TAC THEN
SUBST_ALL_TAC (ASSUME `p = 0`) THEN
SUBST_ALL_TAC (ASSUME `m = 0`) THEN
SUBST_ALL_TAC (ASSUME `n = 0`) THEN
RULE_ASSUM_TAC(REWRITE_RULE[BIGNUM_FROM_MEMORY_TRIVIAL]) THEN
ASM_METIS_TAC[MULT_CLAUSES; ADD_CLAUSES]
```

The arithmetic facts instantiated explicitly: `ADD_EQ_0` (turns `m + n <= 0`
into `m = 0 /\ n = 0`), `BIGNUM_FROM_MEMORY_TRIVIAL` (`bignum_from_memory(_,0)=0`),
`LOWDIGITS_0`, and `NSUM_CLAUSES`/`EMPTY_GSPEC` for the empty sums.

---

## 3. Per-subgoal outcome (sealed capture)

Capture chain, one capped process per run, same stamp3 kernel and genuine
prelude, upstream proof file not read:

| capture | candidate | residual |
|---|---|---|
| baseline (XCII.149) | accumulator-only invariant | **5 subgoals** |
| `candidate_v2_p0c.txt` | + frame, `p=0` + initial | **3 subgoals** |
| `candidate_v2_back.txt` | + back edge | **2 subgoals** |
| `candidate_report.txt` | + exit simulation, PADOWN bundle | **2 subgoals** |

So subgoals **(2) back edge**, **(4) initial**, **(5) `p = 0`** are discharged
with no tactic exception.  The remaining two:

### 3.1 Subgoal (1) outer exit — open

`ARM_SIM_TAC BIGNUM_MADD_EXEC (1--3)` returns this goal (verbatim,
`.bench/xcii150/madd/report.out`):

```
`read (memory :> bytes (word z,8 * p)) s3 = lowdigits (a * b + c) p /\
 (m + n <= p
  ==> 2 EXP (64 * p) * val (read X0 s3) +
      read (memory :> bytes (word z,8 * p)) s3 =
      a * b + c)`
```

with the accumulator invariant available as a hypothesis

```
2 EXP (64 * p) * (2 EXP 64 * val (read X7 s3) + val (read X6 s3)) +
read (memory :> bytes (word z,8 * p)) s3
 = c + nsum {x9 | x9 < p} (\x9. 2 EXP (64*x9) *
       nsum {k1 | k1 < MIN (x9+1) m - ((x9+1)-n)} (\k1. …x… * …y…))
```

and `read(x,m)=a`, `read(y,n)=b`, `read X9 = word p`, `read X0 = word p`.
**Assessment: missing algebra, not plumbing.**  To close, the raw-diagonal sum
must be identified with `Σ_{i<m,j<n,i+j<p} B^{i+j}·bigdigit a i·bigdigit b j`
(via `BIGDIGIT_BIGNUM_FROM_MEMORY` on the frame facts, then
`NSUM_NSUM_PRODUCT`/`NSUM_EQ_GENERAL_INVERSES`), extended to the full rectangle
by `NSUM_SUPERSET` (`B^{i+j}` divisible by `B^p` when `i+j>=p`), and the carried
`B^p·(B·X7 + X6)` term eliminated using the invariant and the `A < B^3` window.
The XCII.149 `terminal_bridge` sketch cites `BIGDIGITSUM_WORKS`/`NSUM_NSUM_PRODUCT`
but does not link the carried invariant, so it cannot close this goal as written.

### 3.2 Subgoal (3) inner bundle — open

`ENSURES_WHILE_PADOWN_TAC` leaves one conjunction:

```
0 < MIN (i + 1) m - ((i + 1) - n) /\                       (* rule side condition *)
 ensures (pc+16, inv i)            (pc+80, inner-at-N)      (* (3.1) prologue *)
 /\ (forall i'. … ==> ensures (pc+80, inner-at-(i'+1))
                              (pc+112, inner-at-i' /\ (ZF <=> i'=0)))   (* (3.2) body *)
 /\ (forall i'. … ==> ensures (pc+112, inner-at-i' /\ (ZF <=> …))
                              (pc+80, inner-at-i'))          (* (3.3) back edge *)
 /\ ensures (pc+112, inner-at-0 /\ (ZF <=> 0=0))
            (pc+132, outer invariant at i+1)                 (* (3.4) exit *)
```

where `inner-at-p` is `X6 + B·X7 + B²·X8 = B·h0 + l0 + z[i] + nsum {j | j < N_i - p} x[a+j]·y[i-a-j]`
with `a = (i+1)-n`, `N_i = MIN (i+1) m - ((i+1)-n)`, plus `read X10 = word p`.

**Assessment.**  The side condition, (3.1) prologue, (3.3) inner back edge and
the zero-trip case are **plumbing** — `ARM_ACCSTEPS_TAC`/`ARM_STEPS_TAC` over the
decoded ranges with the setup's `ACCUMULATE_MUL` (product) and `ACCUMULATE_ADC`
(three-word carry window), and `NSUM_CLAUSES_NUMSEG_LT` for the empty sum.  The
correct decoded accumulate sets are prologue `[2;3;4]` (`adds/adcs/adc` at
`0x14/0x18/0x1c`), inner body `[3;5;6;7]` (`mul` at `0x58`, `adds/adcs/adc` at
`0x60/0x64/0x68`), epilogue none.  (The XCII.149 `relative_accumulate` currently
over-includes every step in the range — e.g. `[1..9]` for the inner body — which
is a defect independent of the remaining algebra.)  (3.2) and (3.4) are
**missing algebra**: the inner body is a 64×64→128 product plus a 3-word carry
whose sum must be shown congruent to the previous accumulator modulo `B^3` — the
upstream proof does this with `EQUAL_FROM_CONGRUENT_REAL` at 192 bits,
`NSUM_SUBSET_SIMPLE`/`NSUM_BOUND` and the `A < B^3` window — and (3.4) must split
`nsum {x9 < i+1}` at `i` (`NSUM_CLAUSES`, the pair-set reindexing) after the
`str z[i]`/`mov`/`mov` epilogue and the `BIGNUM_FROM_MEMORY_STEP` rewrite.

**Tactic attempted for the bundle: the `ENSURES_WHILE_PADOWN_TAC` application
above.**  It applies with no exception and returns the five-part antecedent; the
four ensures are not discharged.

No other branch raised a tactic exception.  There was no `===TACTIC EXCEPTION===`
line in any capture.

---

## 4. Six anchors byte-identical

`emit` and `emit_x86` rebuilt from this tree, then all six anchors re-emitted one
capped process at a time into `/tmp/anchors150/` (nothing under
`.bench/s2n-bignum-bench` was written):

```
$ sha256sum /tmp/anchors150/{arm_add,arm_sub,x86_add,x86_sub,x86_add_windows,x86_sub_windows}.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts.

---

## 5. `emit --mode answer` (the brief's exact command)

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii150/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii150/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
emit_rc=1        answer.txt ABSENT
```

Because `answer.txt` is absent, `combine-answer-and-setup.py` and
`run-answers.sh` were correctly **not** run: no judge `OK`, no `PROFILE`, no
answer size/SHA.

The emit message now shows the frame-aware outer-body invariant (verbatim,
`.bench/xcii150/madd/emit150.log`):

```
`\k s. read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\
       read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\
       read X9 s = word k /\ bignum_from_memory(word x,m) s = a /\
       bignum_from_memory(word y,n) s = b /\
       2 EXP (64 * k) * (2 EXP 64*val (read X7 s) + val (read X6 s)) + …
```

---

## 6. Tests and clippy

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- cargo test --offline
…
104 `test result: ok` suites; 0 `FAILED` lines
test accepted_count_matches_the_verdict_csvs ... ok
cap.sh: group=2754080 rc=0 sampled_group_peak_rss_kb=2787316 max_process_vmhwm_kb=1381628

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s)
cap.sh: group=2764046 rc=0 sampled_group_peak_rss_kb=2348980 max_process_vmhwm_kb=749524
```

rc = 0, no warning.  `accepted_count_matches_the_verdict_csvs` passes, so the
ledger is untouched at **253**.

New/changed test in `tests/tools_arith_derive.rs`:

- `the_outer_invariant_carries_the_register_frame` pins the frame:
  `read X0 = word p`, `read X1 = word z`, …, `read X9 = word k`,
  `bignum_from_memory(word x,m) = a`, `(word y,n) = b`, and that the destination
  appears only as the relation's destination term (not as a source frame fact).
- `madd_role_map` now registers `X0/X2/X4` as `RegisterRole::Bound` and marks
  `x`/`y` as `ArrayRole::source_value`, so the frame is derived, not hard-coded.

`tools_arith_derive` alone: **122 passed; 0 failed**.

---

## 7. Code change

| file | change |
|---|---|
| `src/tools/arith_derive/positional.rs` | `RegisterRole::Bound { register, value }`; `ArrayRole::source_value` + `with_source_value`; `StateRoleMap::lower_outer_frame(index)`; `PositionalRelation::outer_invariant` prepends the frame to the lowered relation |
| `src/tools/emit.rs` | the `VarArith::Madd` arm registers `X0/X2/X4` as `Bound` and marks the two operand arrays with their source values (29 insertions, 2 deletions, confined to the arm) |
| `tests/tools_arith_derive.rs` | the frame test above and the `madd_role_map` update |

`git diff --stat` (final):

```
 src/tools/arith_derive/positional.rs | 91 ++++++++++++++++++++++++++++++--
 src/tools/emit.rs                   | 31 ++++++++++--
 tests/tools_arith_derive.rs         | 70 ++++++++++++++++++++++++--
 3 files changed, 186 insertions(+), 6 deletions(-)
```

No whole-file reformat: the `emit.rs` change is 29 insertions in the madd arm;
no anchor path reaches it.

---

## 8. What this does **not** prove

- **No answer was emitted.** `emit --mode answer` refuses (`rc=1`), so the
  evaluator was not run: no judge `OK`, no `PROFILE`, no answer size/SHA.
- **2 of 5 subgoals remain.** The outer exit and the inner-rule bundle are
  reduced to their exact arithmetic goals but not proved.  The missing pieces are
  algebra, not plumbing: the terminal `nsum`/`lowdigits`/carry bridge for the
  exit (§3.1) and the 192-bit accumulator congruence plus the `nsum` split for
  the inner body and exit (§3.2).
- **The emitted obligation tactics still have two defects**: the inner body's
  accumulate set is over-broad (`[1..9]` instead of the decoded `[3;5;6;7]`), and
  the body branch needs an `ASM_CASES_TAC` on the zero-trip extent before
  `ENSURES_WHILE_PADOWN_TAC` so the rule's `a < b` side condition is provable.
  These are recorded here, not silently fixed.
- **Scope.** Base `B = 2^64`, `p` a 64-bit word count, equality case `m+n <= p`.
  Nothing is claimed for `m+n > p` beyond the `lowdigits` clause.
- **Rows.** Both `madd` rows stay `superseded`; the ledger is untouched at 253.

---

## 9. Reproduce

```
$ free -g
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii150/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii150/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt  # rc=1, absent
$ .bench/xcii150/madd/capture150.sh .bench/xcii150/madd/candidate_baseline.txt baseline   # 5 subgoals
$ .bench/xcii150/madd/capture150.sh .bench/xcii150/madd/candidate_v2_p0c.txt v2p0c         # 3 subgoals
$ .bench/xcii150/madd/capture150.sh .bench/xcii150/madd/candidate_v2_back.txt v2back       # 2 subgoals
$ .bench/xcii150/madd/capture150.sh .bench/xcii150/madd/candidate_report.txt report        # 2 subgoals
$ sha256sum /tmp/anchors150/*.txt
$ tools/cap.sh --timeout 2400 8G -- cargo test --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
