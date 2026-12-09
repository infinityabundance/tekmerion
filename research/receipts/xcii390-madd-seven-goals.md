# XCII.390 / T11.65.6e — the `madd` exit residuals: three of seven closed

Scope: `tools/x86_madd_exit.capture.ml` and this receipt. One capped HOL process at
a time (`tools/cap.sh`, `12G`); no sealed target run, no adjudicator run. This
receipt covers the T11.65.6 continuation only (the seven residuals left by
XCII.383).

## 0. Resource record

Taken immediately before the runs:

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          29          81           0          14          95
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T  114G  92% /mnt/1tb_kingston
```

95 GB available >= 3 x 12 GiB; 114 GB free > 3 GB. Exactly one proof process at a
time; no cap was raised; no cap fired; no timeout fired (`RUNTO=2400`, the process
returned on its own).

Capped steps for the final clean run (`.bench/xcii364/xcii390d/run.log`):

```
cap.sh: group=3137670 rc=0 sampled_group_peak_rss_kb=130408 max_process_vmhwm_kb=130408
cap.sh: group=3137783 rc=0 sampled_group_peak_rss_kb=30252 max_process_vmhwm_kb=23788
cap.sh: group=3137820 rc=2 sampled_group_peak_rss_kb=362128 max_process_vmhwm_kb=362160
```

The first two are the compile and link; the third is the harness run (`rc=2`, the
fail-closed exit). Peak ~354 MiB, far under `12G`.

## 1. Result

`PNEZERO_REMAINING` drops **7 -> 4**. `===MANDATORY_CONSERVATION_REFUSED count=0===`
is unchanged (the typed refusal is still wired and no longer trips because the
conservation closes, not because it was disabled), and
`===HARNESS_FAIL_CLOSED remaining_goals=4===`, `rc=2`.

The per-goal disposition, in the brief's numbering (0..6 as tabulated at XCII.383):

| # | goal (XCII.383) | disposition |
|---|---|---|
| 0 | entry equality `c = read (memory :> bytes (word z,8*p)) s4` | **CLOSED** — wrong state index (`s4` -> `s7`) |
| 1 | outer back-edge `ensures` (zero-trip pass) | still open |
| 2 | inner-body conjunction, 716 hypotheses | still open |
| 3 | inner preservation (`PADOWN`) | still open |
| 4 | `ALL (nonoverlapping (word z,8*p)) [pc,146; y,8*n; x,8*m]` | **CLOSED** — wrong code length and operand order |
| 5 | inner-exit `ensures` | still open |
| 6 | final carry conjunction | **CLOSED** — missing `c4` cancellation in T2 |

Three closed, four open; the run stays non-zero.

## 2. The three closures (root cause, not hypothesis)

### Goal 0 — entry frame used the wrong state index

The outer-initial branch runs `X86_SIM_TAC BIGNUM_MADD_EXEC (1--7)`, which simulates
the seven-entry prologue (`mov rdx,rbp; xor rax,rax; test rdi,rdi; je; xor r14,r14;
xor r13,r13; xor r10,r10`) from the entry `pc+0xa` to the loop head `pc+0x1e`. The
final state is `s7`; the log shows exactly seven `Stepping to state s1..s7` lines
before the branch. The subgoal nevertheless named `s4` (the state after only four of
the seven steps), so `ASM_REWRITE_TAC[]` could not see the transported entry
`bignum_from_memory(word z,p) s7 = c`.

This is the same class as the previous three defects: **a stale state index left
behind when a step count changed** (here `(1--4)` -> `(1--7)`). It is corrected, not
forced: `s4` -> `s7` on both the addend bound and the equality, and the equality is
proved with `REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN ASM_REWRITE_TAC[]`
against the transported precondition. The bound is state-independent
(`BIGNUM_FROM_MEMORY_BOUND`), so moving it to `s7` is sound.

File: `tools/x86_madd_exit.capture.ml:1410,1412` (and the trailing rewrite at the
end of the branch uses `ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES]`).

### Goal 4 — non-overlap carried a stale code length and a reordered list

The subblock non-overlap at the inner exit asserted

```
ALL (nonoverlapping ((word_add (word z) (word (8*i))),8))
    [(word pc),146; (word y),8*n; (word x),8*m]
```

The trimmed image `bignum_madd_tmc` is 143 bytes (`.text` 147 minus `ENDBR64` 4), and
the precondition states `ALL (nonoverlapping (z,8*val p)) [(word pc,0x8f); (x,8*m);
(y,8*n)]` with `0x8f = 143`. The `146` was stale (a pre-trim length) and does **not**
follow from the precondition: non-overlap with 143 bytes does not give non-overlap
with 146. The operand order was also `[y;x]` against the precondition's `[x;y]`.

Corrected to `[(word pc),143; (word x),8*m; (word y),8*n]`, so the residual premise
is literally the precondition and `SUBBLOCK_NONOVERLAPPING` closes it from the
transported `ALL (nonoverlapping (z,8*p)) ...` and the containment `(z+8i,8) <=
(z,8p)`. **No `nonoverlapping` hypothesis was added.**

File: `tools/x86_madd_exit.capture.ml:1550`.

### Goal 6 — T2 never cancelled the proved `c4` zero

The exit postcondition splits into T1 (`read z = lowdigits (a*b+c) p`) and T2 (the
carry `N*l + mem = a*b+c`). T1 already cancels the derived zero

```
2^(3*64) * nsum {r<p} (2^(64r) * nsum {k<N_r} (c4 k)) = 0
```

(`C4_OVERFLOW_ZERO_X86`, itself from `C4_PREFIX_INDEX` and the `c4` definition).
T2 is a *separate* conjunct of `CONJ_TAC`, so it did not inherit that rewrite; the
transported invariant still carried the `c4` term and could not match
`EXIT_CARRY_S`'s premise `N*(2^64*h + l) + mem = c + S`. The final goal was exactly
the two unproven premises of `EXIT_CARRY_S` (the `mem = (a*b+c) MOD N` fact and the
carry equation).

T2 now performs the identical, already-proved cancellation at its start. This is not
a new hypothesis: the same derived zero and the same lemma. `EXIT_CARRY_S` then
applies with `h = val R14`, `l = val cout`, `S = d_rhs = a*b`, `mem = read z`, and
the `a*b < 2^(64p)`, `c < 2^(64p)`, `0 < p` bounds already in scope.

File: `tools/x86_madd_exit.capture.ml:1621-1627`.

## 3. A partial correction that did not close a goal

The PADOWN (inner) invariant asserted

```
read RSI s = word z
```

but the per-pass store is `add %r13,(%rsi)` at the pass destination, the invariant's
own memory term is `read (memory :> bytes64 (word_add (word z) (word (8*i))))`, and
the prologue never rewrites `RSI`. It is corrected to

```
read RSI s = word_add (word z) (word (8*i))
```

File: `tools/x86_madd_exit.capture.ml:1431`.

This alone does **not** close a goal. It does change the residual and it lets the
inner-exit store pass the prelude's non-self-modifying check (the failure changed
from `could not prove that updates will not modify the program code` to
`seqapply: Length mismatch`). It is a destination-pointer correction in the same
family as the index corrections, not a weakening.

## 4. Why the remaining four stay open

- **Goal 0 (zero-trip outer back-edge).** The zero-trip branch is a deliberate
  `ALL_TAC` with the comment that no decoded `b.ls` guard could be located; the
  obligation is left observable rather than raised or forced. Closing it needs the
  `CONSERV_ZERO` transport for `N_i = 0` plus the epilogue store, which this pass
  does not add.
- **Goal 1 (inner-initial, 716 hypotheses).** The PADOWN invariant still describes a
  different loop convention in its counter/register facts. The prologue sets
  `R10 = i+1`, `RDX = (i+1) - MIN (i+1) m`, `RBX = MIN (i+1) m - ((i+1)-n)`, while
  the invariant asserts `R10 = word i`, `RDX = word m`, `RBX = word p1`. The first
  conjunct of the residual is literally `word_add (word i) (word 1) = word i`, which
  records exactly that mismatch. This is a multi-fact reconciliation, not a single
  missing fact, and the brief forbids a broad rewrite of the 716-hypothesis goal, so
  it is left with the mismatch named here.
- **Goal 2 (inner preservation) and Goal 3 (inner exit).** Both branches raise inside
  `TRY` and are left unchanged, so the residual is the whole `ensures`. With the
  diagnostic `TRY_LOG` wrapper (not committed) the exceptions are:
  `inner-body: Failure("MATCH_MP_TAC: No match")`,
  `inner-exit-sim: Failure("seqapply: Length mismatch")`,
  `inner-exit-carriers: Failure("CONJ_TAC")`. These follow from the same counter
  mismatch: the body/exit arithmetic and the number of post-stepper conjuncts no
  longer line up with the invariant's `R10/RDX/RBX` facts. Fixing them requires the
  counter reconciliation above, which the brief scopes out of a single pass.

No goal was closed by adding a hypothesis, weakening an invariant, or wrapping a
mandatory obligation in `TRY`. The mandatory conservation obligation is still the
typed refusal, unchanged.

## 5. Verbatim residuals

The four open goals exactly as the harness prints them (`goals.txt` of the clean
run; the trailing `===MANDATORY...` line is the run marker, not part of a goal):

```
PNEZERO_REMAINING=4
GOAL_0 TSIZE=1481 HYPS=19 : ensures x86
(\s.
     bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
     read RIP s = word (pc + 30) /\
     read R10 s = word i /\
     read R8 s = word n /\
     read R9 s = word y /\
     read RCX s = word x /\
     read RDI s = word p /\
     read RBP s = word m /\
     read RSI s = word_add (word z) (word (8 * i)) /\
     bignum_from_memory (word y,n) s = b /\
     bignum_from_memory (word x,m) s = a /\
     2 EXP (64 * i) * (2 EXP 64 * h0 + l0) +
     bignum_from_memory (word z,p) s +
     2 EXP (3 * 64) *
     nsum {r101 | r101 < i}
     (\r101.
          2 EXP (64 * r101) *
          nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k1. c4 k1)) =
     c +
     nsum {r101 | r101 < i}
     (\r101.
          2 EXP (64 * r101) *
          nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
          (\k1.
               bigdigit b (r101 - ((r101 + 1) - n + k1)) *
               bigdigit a ((r101 + 1) - n + k1))) /\
     c < 2 EXP (64 * p) /\
     val (read R15 s) = c0 /\
     val (read R14 s) = h0 /\
     val (read R13 s) = l0)
(\s.
     bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
     read RIP s = word (pc + 124) /\
     read R10 s = word (i + 1) /\
     read R8 s = word n /\
     read R9 s = word y /\
     read RCX s = word x /\
     read RDI s = word p /\
     read RBP s = word m /\
     read RSI s = word_add (word z) (word (8 * (i + 1))) /\
     bignum_from_memory (word y,n) s = b /\
     bignum_from_memory (word x,m) s = a /\
     2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read R14 s) + val (read R13 s)) +
     bignum_from_memory (word z,p) s +
     2 EXP (3 * 64) *
     nsum {r101 | r101 < i + 1}
     (\r101.
          2 EXP (64 * r101) *
          nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k1. c4 k1)) =
     c +
     nsum {r101 | r101 < i + 1}
     (\r101.
          2 EXP (64 * r101) *
          nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
          (\k1.
               bigdigit b (r101 - ((r101 + 1) - n + k1)) *
               bigdigit a ((r101 + 1) - n + k1))) /\
     c < 2 EXP (64 * p))
(MAYCHANGE [RIP; R10; R11; R12; R13; R14; R15; RAX; RBP; RBX; RDI; RDX; RSI] ,,
 MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,,
 MAYCHANGE [events] ,,
 MAYCHANGE [memory :> bignum (word z,p)])
GOAL_1 TSIZE=466 HYPS=716 : word_add (word i) (word 1) = word i /\
word_sub (word_add (word i) (word 1))
(if val (word_add (word i) (word 1)) < m
 then word_add (word i) (word 1)
 else word m) =
word m /\
l0 + 2 EXP 64 * h0 + 2 EXP (2 * 64) * val (word 0) =
2 EXP 64 * h0 +
l0 +
val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s14) /\
(forall t. t < 0 ==> c4 t = 0) /\
h0 < 2 EXP 64 /\
l0 < 2 EXP 64 /\
word_sub
(if val (word_add (word i) (word 1)) < m
 then word_add (word i) (word 1)
 else word m)
(if val (word_add (word i) (word 1)) < n
 then word 0
 else word_sub (word_add (word i) (word 1)) (word n)) =
word (MIN (i + 1) m - ((i + 1) - n))
GOAL_2 TSIZE=2720 HYPS=19 : forall i'.
    0 <= i' /\
    i' < MIN (i + 1) m - ((i + 1) - n) /\
    ~(i' = MIN (i + 1) m - ((i + 1) - n)) /\
    ~(MIN (i + 1) m - ((i + 1) - n) = 0) /\
    0 < MIN (i + 1) m - ((i + 1) - n)
    ==> ensures x86
        (\s.
             bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
             read RIP s = word (pc + 76) /\
             (read R10 s = word i /\
              read R8 s = word n /\
              read R9 s = word y /\
              read RCX s = word x /\
              read RDI s = word p /\
              read RDX s = word m /\
              read RSI s = word_add (word z) (word (8 * i)) /\
              bignum_from_memory (word y,n) s = b /\
              bignum_from_memory (word x,m) s = a /\
              2 EXP (64 * i) * (2 EXP 64 * h0 + l0) +
              bignum_from_memory (word z,p) s +
              2 EXP (3 * 64) *
              nsum {r101 | r101 < i}
              (\r101.
                   2 EXP (64 * r101) *
                   nsum {k | k < MIN (r101 + 1) m - ((r101 + 1) - n)}
                   (\k. c4 k)) =
              c +
              nsum {r101 | r101 < i}
              (\r101.
                   2 EXP (64 * r101) *
                   nsum {k | k < MIN (r101 + 1) m - ((r101 + 1) - n)}
                   (\k.
                        bigdigit b (r101 - ((r101 + 1) - n + k)) *
                        bigdigit a ((r101 + 1) - n + k))) /\
              c < 2 EXP (64 * p)) /\
             (val (read R13 s) +
              2 EXP 64 * val (read R14 s) +
              2 EXP (2 * 64) * val (read R15 s) +
              2 EXP (3 * 64) *
              nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)}
              (\j. c4 j) =
              2 EXP 64 * h0 +
              l0 +
              val
              (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) +
              nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)}
              (\j.
                   bigdigit b (i - ((i + 1) - n + j)) *
                   bigdigit a ((i + 1) - n + j)) /\
              (forall t.
                   t < MIN (i + 1) m - ((i + 1) - n) - (i' + 1) ==> c4 t = 0)) /\
             i' + 1 <= MIN (i + 1) m - ((i + 1) - n) /\
             (h0 < 2 EXP 64 /\ l0 < 2 EXP 64) /\
             read RBX s = word (i' + 1))
        (\s.
             bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
             read RIP s = word (pc + 101) /\
             ((read R10 s = word i /\
               read R8 s = word n /\
               read R9 s = word y /\
               read RCX s = word x /\
               read RDI s = word p /\
               read RDX s = word m /\
               read RSI s = word_add (word z) (word (8 * i)) /\
               bignum_from_memory (word y,n) s = b /\
               bignum_from_memory (word x,m) s = a /\
               2 EXP (64 * i) * (2 EXP 64 * h0 + l0) +
               bignum_from_memory (word z,p) s +
               2 EXP (3 * 64) *
               nsum {r101 | r101 < i}
               (\r101.
                    2 EXP (64 * r101) *
                    nsum {k | k < MIN (r101 + 1) m - ((r101 + 1) - n)}
                    (\k. c4 k)) =
               c +
               nsum {r101 | r101 < i}
               (\r101.
                    2 EXP (64 * r101) *
                    nsum {k | k < MIN (r101 + 1) m - ((r101 + 1) - n)}
                    (\k.
                         bigdigit b (r101 - ((r101 + 1) - n + k)) *
                         bigdigit a ((r101 + 1) - n + k))) /\
               c < 2 EXP (64 * p)) /\
              (val (read R13 s) +
               2 EXP 64 * val (read R14 s) +
               2 EXP (2 * 64) * val (read R15 s) +
               2 EXP (3 * 64) *
               nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j) =
               2 EXP 64 * h0 +
               l0 +
               val
               (read (memory :> bytes64 (word_add (word z) (word (8 * i))))
               s) +
               nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
               (\j.
                    bigdigit b (i - ((i + 1) - n + j)) *
                    bigdigit a ((i + 1) - n + j)) /\
               (forall t.
                    t < MIN (i + 1) m - ((i + 1) - n) - i' ==> c4 t = 0)) /\
              i' <= MIN (i + 1) m - ((i + 1) - n) /\
              (h0 < 2 EXP 64 /\ l0 < 2 EXP 64) /\
              read RBX s = word i') /\
             (read ZF s <=> i' = 0))
        (MAYCHANGE
         [RIP; R10; R11; R12; R13; R14; R15; RAX; RBP; RBX; RDI; RDX; RSI] ,,
         MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,,
         MAYCHANGE [events] ,,
         MAYCHANGE [memory :> bignum (word z,p)])
GOAL_3 TSIZE=2026 HYPS=23 : ensures x86
(\s.
     bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
     read RIP s = word (pc + 101) /\
     ((read R10 s = word i /\
       read R8 s = word n /\
       read R9 s = word y /\
       read RCX s = word x /\
       read RDI s = word p /\
       read RDX s = word m /\
       read RSI s = word_add (word z) (word (8 * i)) /\
       bignum_from_memory (word y,n) s = b /\
       bignum_from_memory (word x,m) s = a /\
       2 EXP (64 * i) * (2 EXP 64 * h0 + l0) +
       bignum_from_memory (word z,p) s +
       2 EXP (3 * 64) *
       nsum {r101 | r101 < i}
       (\r101.
            2 EXP (64 * r101) *
            nsum {k | k < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k. c4 k)) =
       c +
       nsum {r101 | r101 < i}
       (\r101.
            2 EXP (64 * r101) *
            nsum {k | k < MIN (r101 + 1) m - ((r101 + 1) - n)}
            (\k.
                 bigdigit b (r101 - ((r101 + 1) - n + k)) *
                 bigdigit a ((r101 + 1) - n + k))) /\
       c < 2 EXP (64 * p)) /\
      (val (read R13 s) +
       2 EXP 64 * val (read R14 s) +
       2 EXP (2 * 64) * val (read R15 s) +
       2 EXP (3 * 64) *
       nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - 0} (\j. c4 j) =
       2 EXP 64 * h0 +
       l0 +
       val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) +
       nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - 0}
       (\j.
            bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) /\
       (forall t. t < MIN (i + 1) m - ((i + 1) - n) - 0 ==> c4 t = 0)) /\
      0 <= MIN (i + 1) m - ((i + 1) - n) /\
      (h0 < 2 EXP 64 /\ l0 < 2 EXP 64) /\
      read RBX s = word 0) /\
     (read ZF s <=> 0 = 0))
(\s.
     bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
     read RIP s = word (pc + 124) /\
     read R10 s = word (i + 1) /\
     read R8 s = word n /\
     read R9 s = word y /\
     read RCX s = word x /\
     read RDI s = word p /\
     read RBP s = word m /\
     read RSI s = word_add (word z) (word (8 * (i + 1))) /\
     bignum_from_memory (word y,n) s = b /\
     bignum_from_memory (word x,m) s = a /\
     2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read R14 s) + val (read R13 s)) +
     bignum_from_memory (word z,p) s +
     2 EXP (3 * 64) *
     nsum {r101 | r101 < i + 1}
     (\r101.
          2 EXP (64 * r101) *
          nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)} (\k1. c4 k1)) =
     c +
     nsum {r101 | r101 < i + 1}
     (\r101.
          2 EXP (64 * r101) *
          nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
          (\k1.
               bigdigit b (r101 - ((r101 + 1) - n + k1)) *
               bigdigit a ((r101 + 1) - n + k1))) /\
     c < 2 EXP (64 * p))
(MAYCHANGE [RIP; R10; R11; R12; R13; R14; R15; RAX; RBP; RBX; RDI; RDX; RSI] ,,
 MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,,
 MAYCHANGE [events] ,,
 MAYCHANGE [memory :> bignum (word z,p)])
```

## 6. Adjudication

The theorem does not close (four residual goals), so the sealed adjudication path
was **not** run: there is no `CheckedVerdict`, no `hyp=0` dependency-closed object,
and no axiom-mask assertion from the adjudicator. Coverage stays **255/898**; 256 is
claimable only from a closed object's `CheckedVerdict`. 256 is not claimed here.

The failure mode stays fail-closed: `rc=2`, `MANDATORY_CONSERVATION_REFUSED count=0`,
`HARNESS_FAIL_CLOSED remaining_goals=4`. `grep -c seqapply` on the final harness
source is 0; the `seqapply: Length mismatch` seen with the diagnostic wrapper was
inside a `TRY` branch and is recorded in §4 as the inner-exit-sim cause, not a
harness arity error.

## 7. Files and commits

- `tools/x86_madd_exit.capture.ml`:
  - goal 0, `s4 -> s7` at `1410`/`1412`;
  - goal 4, list `[pc,143; x,8m; y,8n]` at `1550`;
  - goal 6, T2 `c4` cancellation at `1621-1627`;
  - PADOWN `RSI` correction at `1431`; header note at `59-79`.
- `research/receipts/xcii390-madd-seven-goals.md` — this receipt.
- `TODO.md` — the T11.65.6 XCII.390 status paragraph.
- `.bench/xcii364/xcii390a`..`xcii390d/` — scratch runs (git-ignored); the clean
  run is `xcii390d` (`run.log`, `goals.txt`).

Commits (staging):

- `9703513` — T11.65.6e: close madd exit goals 0 (entry frame s4->s7), 4
  (nonoverlap length/order), 6 (T2 c4 cancellation).
- `a5678a3` — T11.65.6e: correct PADOWN destination pointer `read RSI`
  (`word z` -> `word z + 8*i`).

Both were pushed to `origin/staging`.
