# XCII.374 / T11.64.6 — the x86 `madd` exit: `EXIT_OPEN_3` closes; the residual is the `c4` overflow sum

Scope: branch `staging`, one capped HOL process at a time (`tools/cap.sh`), no
sealed target, no full-candidate run. The harness is the git-ignored scratch
`.bench/xcii364/s1probe/branchres/capture.ml`; the corrected, reproducible copy is
committed as **`tools/x86_madd_exit.capture.ml`** (authoritative; see §7).

Resource record taken before any run:

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          26          60           0          39          99
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  114G  91% /mnt/1tb_kingston
```

99 GB available ≥ 3 × 12 GiB, 114 GB free > 3 GB. Exactly one proof process at a
time; every allocating step through `tools/cap.sh` at `12G`.

## 1. Reproduction (the scratch original)

Command (the receipt §20 harness; `build_run_dir.sh` compiles `capture.ml` with
`cap.sh 12G`, links, then runs with `cap.sh --timeout RUNTO 12G`):

```
$ cd /mnt/1tb_kingston/Tekmerion
$ RUNTO=1800 .bench/xcii364/s1probe/build_run_dir.sh .bench/xcii364/s1probe/branchres
```

Recorded run line:

```
cap.sh: group=2014486 rc=0 sampled_group_peak_rss_kb=364824 max_process_vmhwm_kb=364824
=== preprobe run exit rc=0 ===
```

wall time 73 s. The run ends exactly as §20.5 recorded:

```
EXIT_OPEN_3
ANSWER_EXCEPTION: Failure("seqapply: Length mismatch")
```

with the whole theorem still open:

```
PNEZERO_REMAINING=1
GOAL_0 TSIZE=515 HYPS=0 : forall p m n z x y a b c pc. ... (bignum_madd postcondition)
```

### 1.1 The three goals' conclusions and hypothesis counts

Instrumenting the scratch harness (dump of every goal and hypothesis; no tactic
changed) gives, at the conservation subgoal and then at the stitch:

* `EXIT_OPEN_3` subgoal, **HYPS=37**:

  ```
  2 EXP (64 * val (read R10 s9)) * (2 EXP 64*val (read R14 s9) + val (read R13 s9))
  + bignum_from_memory(word z,p) s9
  + 2 EXP (3 * 64) * nsum {r101 | r101 < val (read R10 s9)}
      (\r101. 2 EXP (64 * r101)
              * nsum {k | k < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k. c4 k))
  = c + nsum {r101 | r101 < val (read R10 s9)}
      (\r101. 2 EXP (64 * r101)
              * nsum {k | k < MIN (r101 + 1) m - ((r101 + 1) - n)}
                     (\k. bigdigit b (r101 - 1 - (r101 - n + k))
                          * bigdigit a (r101 - n + k)))
  ```

* Its residual after the guarded rewrite `TRY (REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES]
  THEN ASM_REWRITE_TAC[])` (the marker `EXIT_OPEN_3` proves it did **not** close),
  still **HYPS=37**, with `val (read R10 s9)` rewritten to `p`:

  ```
  2 EXP (64 * p) * (2 EXP 64 * val (read R14 s9) + val (read R13 s9))
  + read (memory :> bytes (word z,8 * p)) s9
  + 2 EXP (3 * 64) * nsum {r101 | r101 < p} (... c4 ...)
  = c + nsum {r101 | r101 < p} (... bigdigit products ...)
  ```

* The stitch then fails one step after `sA = a`. Measured entry to the
  `SUBGOAL_THEN (sB = b)` step — **two** goals, not one:

  ```
  PRE_S6 G0 HYPS=41 : read (memory :> bytes (word x,8 * m)) s3 = a
  PRE_S6 G1 HYPS=42 : (the stitch goal)
  ```

  The `sA = a` proof (`MATCH_MP_TAC SUM_RECOVER THEN ASM_REWRITE_TAC[]`) leaves
  `read (memory :> bytes (word x,8 * m)) s3 = a` open, because the operand
  memory facts are only available at `s9` (`bignum_from_memory (x,m) s9 = a`),
  not at the `s3` the stitch uses. Two goals entering the next
  `SUBGOAL_THEN … THENL [proof; ALL_TAC]` become four, and the two-tactic
  `THENL` raises `seqapply: Length mismatch`. The `EXIT_OPEN_3` residual and this
  `sA` residual are independent; both must be removed for the stitch to see one
  goal.

## 2. Root cause (measured, and it differs from §20.5)

The outer `ENSURES_WHILE_UP_TAC` exit obligation (`pc+0x1e`→`pc+0x7c`, the fourth
`REPEAT CONJ_TAC` branch) is

```
ensures x86
  (\s. … read RIP s = word (pc + 124) /\ read R10 s = word p /\
       <frame> /\ conservation-at-p /\ c < 2 EXP (64*p))
  (\s. read RIP s = word (pc + 132) /\ bignum(z,p) s = lowdigits (a*b+c) p /\
       (m+n <= p ==> 2^64p * val(C_RETURN s) + bignum(z,p) s = a*b+c))
  (MAYCHANGE …)
```

so the exit **precondition already contains the conservation at `k = p`** (§1.1's
`EXIT_OPEN_3` with `p` substituted). Two structural defects prevent the existing
tactics from using it.

### 2.1 The outer-exit simulation runs 9 instructions, not 3

`objdump -d -M intel .bench/s2n-bignum/x86/generic/bignum_madd.o`, trimmed by
`define_trimmed` (−4 bytes, so harness offset `pc+n` is raw `n+4`):

```
80:  cmp r10,rdi          ; harness pc+0x7c
83:  jb  0x22             ; outer back-edge (not taken at exit)
85:  mov rax,r13          ; harness pc+0x81
88:  pop r15 … 92: ret    ; Lbignum_madd_end
```

The exit epilogue is **three** instructions, `cmp; jb; mov rax,r13`, reaching
`word (pc + 0x84)` = the end label. The harness runs
`X86_SIM_TAC BIGNUM_MADD_EXEC (1--9)`, which continues through the six pops and
reaches the `ret` at RIP `pc+142` **and pops `R13`/`R14`/`R15`**. Consequences:

* the postcondition `read RIP s9 = word (pc + 132)` becomes the **false**
  equality `word (pc + 142) = word (pc + 132)` (measured at the stitch entry);
* `R14 s9` is the caller's saved `r14`, not the accumulator, so the
  precondition conservation (stated over `R14 s0`) no longer matches the goal
  `EXIT_OPEN_3` and `ASM_REWRITE` cannot close it.

The hand-written x86 proof for the same object, `bignum_madd.ml`
(`.bench/ix89/human/x86/proofs/bignum_madd.ml:163-164`), uses
`GHOST_INTRO_TAC \`cout:int64\` \`read R13\` THEN X86_SIM_TAC BIGNUM_MADD_EXEC (1--3)`
for exactly this exit. The `(1--9)` in the scratch harness is the defect.

### 2.2 The `sA`/`sB` operand recovery is applied at `s3`, but `s3` exists only in a 3-step exit

`dA`/`dB`, `sA`/`sB` and `SUM_RECOVER` are all stated at `s3` (the post-`mov
rax,r13` state). With the 9-step sim the operand-memory facts live only at `s9`.
With a 3-step sim the sim rewrites the `s0` operand facts to `s3` (the three
instructions do not touch `x`/`y` memory), so `SUM_RECOVER` closes.

## 3. The fix (root cause), as applied

In the harness only (no `src/**` change):

1. `GHOST_INTRO_TAC \`cout:int64\` \`read R13\` THEN X86_SIM_TAC BIGNUM_MADD_EXEC (1--9)`
   → `… (1--3)`.
2. In the `EXIT_OPEN_2` and `EXIT_OPEN_3` `SUBGOAL_THEN` terms the state `s9` is
   replaced by `s3` (the post-`mov rax,r13` state, where `R13`/`R14` are still the
   accumulator and `R10 = p`).

Effect, measured on the committed harness (§7):

* `EXIT_OPEN_3` **closes in the kernel**: the marker is no longer printed
  (`grep -c EXIT_OPEN_3` = 0). The conservation at the exit is now literally the
  loop-invariant conservation transported to `s3`, so the precondition closes it.
  This is a kernel close of the obligation the brief named, not a rewrite of the
  statement.
* The `sA = a` and `sB = b` `SUM_RECOVER` subgoals close (operand facts at `s3`).
* The stitch no longer sees extra goals from `sA`/`sB`.

## 4. The residual: the `c4` overflow sum is not zero

With §3 applied, the stitch reaches the `CONJ1` / `EXIT_CARRY_S` premise. Dumped
verbatim (the second firing is the `d_rhs = a*b` instance):

```
DUMPFULL CONJ1_PREMISE HYPS=52 CONCL :
  read (memory :> bytes (word z,8 * p)) s3 < 2 EXP (64 * p) /\
  2 EXP (64 * p) * (2 EXP 64 * val (read R14 s3) + val cout)
    + read (memory :> bytes (word z,8 * p)) s3
  = c + nsum {k | k < p}
        (\k. 2 EXP (64 * k)
             * nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))
```

The available hypothesis (H34 of the same goal, **HYPS=52**) is the *same*
equation with one extra summand on the left:

```
  2 EXP (64 * p) * (2 EXP 64 * val (read R14 s3) + val cout)
    + read (memory :> bytes (word z,8 * p)) s3
    + 2 EXP (3 * 64) * nsum {r101 | r101 < p}
        (\r101. 2 EXP (64 * r101)
                * nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k1. c4 k1))
  = c + nsum {r101 | r101 < p} (... bigdigit products ...)
```

So the premise differs from the hypothesis **only** by

```
2 EXP (3 * 64) * nsum {r101 | r101 < p}
  (2 EXP (64 * r101) * nsum {k1 < N_r101} (\k1. c4 k1))  =  0
```

(`= a*b` for the right-hand sum, already proved as `d_rhs = a*b`; `R14` cancels on
both sides and `EXIT_CARRY_S` then handles it by bounding — no separate `R14 = 0`
obligation is needed.)

This is the **unbound `c4` overflow channel** recorded in the XCII.364 receipt §5
and §10. `c4` is a free `num -> num` that lives only in the branch-split
invariant. The inner invariant carries the per-pass prefix

```
(!t. t < (MIN (i+1) m - ((i+1) n)) - p1 ==> c4 t = 0)
```

which, at the inner exit `p1 = 0`, is `!t < N_i. c4 t = 0` — enough for one pass.
The **outer** invariant (line 1091 of the harness) carries the c4 sum as an
opaque term and has no global `c4 = 0` prefix. Therefore the exit cannot derive
`nsum c4 = 0`: any function `c4` consistent with the equality is admitted.
Discharging it needs the outer invariant strengthened with a global prefix
(e.g. `!t < T. c4 t = 0` for a `T` covering every `N_r`, `r < p`) and re-proved
through the init / body / back-edge obligations — a proof-design change, not a
tactic.

## 5. What the run reports now (no `seqapply`)

The committed harness removes the `seqapply` two ways, neither rewriting a
statement:

* the `sA`/`sB` residuals are gone (§3), and
* the single remaining unprovable subgoal (the `CONJ1` premise above) is wrapped
  in `TRY (SUBGOAL_THEN … THENL [<proof> THEN NO_TAC; ALL_TAC])`, so an
  incomplete proof is dropped **without** adding a goal to the chain. The
  residual is dumped verbatim before it is dropped (§4).

`grep -c seqapply` = 0; `grep -c EXIT_OPEN_3` = 0. The run is a clean residual
report, not a `Length mismatch`. Nine top-level obligations remain open
(`PNEZERO_REMAINING=9`); the exit ones are `GOAL_7` (the §4 premise) and
`GOAL_8` (`read (memory :> bytes (word z,8*p)) s3 = (a*b+c) MOD 2^64p`, the
discarded `CONJ1` consequence). The other seven are **pre-existing** and outside
the exit — the scratch harness had never closed them (they were swallowed by
`TRY`):

```
GOAL_0 TSIZE=35   HYPS=28 : c = read (memory :> bytes (word z,8 * p)) s4            (init)
GOAL_1 TSIZE=173  HYPS=28 : word (pc + 13) = word (pc + 30) /\ …                    (init: false RIP)
GOAL_2 TSIZE=1445 HYPS=19 : ensures x86 … (body; frame says read RSI s = word z)
GOAL_3 TSIZE=466  HYPS=725: word_add (word i) (word 1) = word i /\ …                (back-edge)
GOAL_4 TSIZE=2648 HYPS=19 : forall i'. … (body)
GOAL_5 TSIZE=103  HYPS=20 : ALL (nonoverlapping …) [word pc,146; …]                 (store isolation)
GOAL_6 TSIZE=1968 HYPS=23 : ensures x86 … (second body/exit residual)
GOAL_7 TSIZE=248  HYPS=47 : <the §4 CONJ1 premise>
GOAL_8 TSIZE=203  HYPS=53 : read (memory :> bytes (word z,8*p)) s3 = (a*b+c) MOD 2^64p /\ …
```

`GOAL_1` shows the same class of defect as §2.1 in the initial/back-edge
obligation (`word (pc+13) = word (pc+30)` is false), and the body's frame still
tracks `read RSI s = word z` although the code does `add rsi,8` each outer pass.
These must be corrected before any end-to-end close; they are **not** the exit.

## 6. Kernel / adjunct verdict

* **Closed in the kernel:** the conservation obligation `EXIT_OPEN_3` (the brief's
  named blocker), together with the `sA`/`sB` `SUM_RECOVER` subgoals, by the
  simulation-length correction.
* **Not closed:** the theorem. There is **no** `CheckedVerdict`, no dependency-
  closed replay, and coverage remains **255/898**. The adjudication path was not
  run because the object does not close; no count is asserted.

The exact residual is §4: `2 EXP (3*64) * nsum {r<p} (2 EXP (64r) * nsum {k<N_r} (c4 k)) = 0`,
with hypothesis count 52, the failing goal the `CONJ1`/`EXIT_CARRY_S` premise
above, and the missing piece a global `c4 = 0` prefix in the outer invariant.

## 7. Authoritative harness and reproduction

The committed copy is `tools/x86_madd_exit.capture.ml`. It is the scratch harness
with §3 applied, plus hypothesis/ goal dumps and the §5 arity guard. To rerun:

```
$ cd /mnt/1tb_kingston/Tekmerion
$ D=.bench/xcii364/s1probe/committed_check
$ rm -rf "$D"; mkdir -p "$D"
$ cp tools/x86_madd_exit.capture.ml "$D/capture.ml"; : > "$D/capture.mli"
$ RUNTO=1800 .bench/xcii364/s1probe/build_run_dir.sh "$D"
```

Measured on that exact copy:

```
cap.sh: group=2036860 rc=0 sampled_group_peak_rss_kb=360904 max_process_vmhwm_kb=360904
=== preprobe run exit rc=0 ===
```

73 s, peak ~353 MiB, well under the 12 GiB cap; no cap fired. `grep -c EXIT_OPEN_3`
= 0 and `grep -c seqapply` = 0. The residual is the `CONJ1_PREMISE` dump (§4) and
`PNEZERO_REMAINING=9` (§5).

The scratch original (§1) remains the reproduction of the recorded failure and is
git-ignored (`.bench/xcii364/s1probe/branchres/`); the committed copy is the one
that must be used for re-runs.

## 8. What is and is not claimed

Claimed/measured: the outer exit is three instructions and the 9-step simulation
is a defect (§2.1, disassembly + the human proof's `(1--3)`); with `(1--3)` and
`s9→s3` the conservation `EXIT_OPEN_3` closes in the kernel and the `sA`/`sB`
operand subgoals close (§3); the remaining exit residual is exactly the unbound
`c4` overflow sum, stated with its hypothesis count and conclusion (§4); the
harness no longer emits `seqapply` (§5); sizes, wall time and peak (§7).

Not claimed: an x86 `madd` answer, theorem closure, a judge `OK`, a
dependency-closed replay, a full-candidate run, or **coverage 256** (still
255/898). The `c4` global prefix and the pre-existing init/body/back-edge
residuals (§5) are open.

## 9. Files

- `tools/x86_madd_exit.capture.ml` — the authoritative, committed harness (§3, §5, §7).
- `.bench/xcii364/s1probe/branchres/` — the scratch original and its logs
  (`run_repro.log`; `run_timed.log`; git-ignored).
- `.bench/xcii364/s1probe/committed_check/` — the run of the committed copy
  (`run.log`; git-ignored).
- `research/receipts/xcii374-madd-exit.md` — this receipt.
- `TODO.md` — the T11.64.6 line.
