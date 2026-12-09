# XCII.391 — the madd inner counter facts, corrected to the decoded prologue

**Status.** The PADOWN (inner) invariant's counter facts now describe what the decoded
x86 inner-init prologue leaves. The inner-initial obligation (3.1) — the
716-hypothesis goal — **closes**, taking the goal count 4 -> 3. The inner body, the
inner exit and the zero-trip outer back-edge remain. The harness still fails closed
(`===HARNESS_FAIL_CLOSED remaining_goals=3===`, `rc=2`). No `CheckedVerdict` was
produced, so coverage stays 255/898; **256 is not claimed.**

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          30          61           0          33          94
Swap:            125          48          77
```

One HOL process at a time, stamped kernel `.bench/hol-light-stamp3` reused (no
rebuild), prelude `.bench/xcii34/gen`, `RUNTO=2400`. The build/run wrapper caps every
allocating step at 12G; the three `cap.sh:` lines of the decisive run are:

```
cap.sh: group=3206109 rc=0 sampled_group_peak_rss_kb=130976 max_process_vmhwm_kb=131200
cap.sh: group=3206219 rc=0 sampled_group_peak_rss_kb=30440 max_process_vmhwm_kb=23896
cap.sh: group=3206255 rc=2 sampled_group_peak_rss_kb=428872 max_process_vmhwm_kb=428872
```

The capture peaks at ~428 MB, well under the 12G cap. (An earlier attempt that kept the
716 hypotheses live into `ASM_ARITH_TAC` hit the cap twice — `sampled_group_peak_rss_kb`
12316780 — and was fixed by pruning, see §4.)

## 2. The decoded inner-init prologue

`bignum_madd_tmc = define_trimmed bignum_madd_mc` drops the 4-byte `ENDBR64`, so a
trimmed offset is the ELF offset minus 4. Object:
`.bench/s2n-bignum/x86/generic/bignum_madd.o` (147 bytes of `.text`, 143 trimmed). The
inner-init prologue runs from the outer-loop head `pc+0x1e` to the inner-loop head
`pc+0x4c`:

| trimmed | ELF | instruction | sets |
|---|---|---|---|
| 0x1e | 0x22 | `XOR (% r15) (% r15)` | R15 = 0 |
| 0x21 | 0x25 | `INC (% r10)` | **R10 = i+1** |
| 0x24 | 0x28 | `MOV (% rax) (% r10)` | rax = i+1 |
| 0x27 | 0x2b | `SUB (% rax) (% r8)` | rax = (i+1)-n |
| 0x2a | 0x2e | `CMOVB (% rax) (% r15)` | rax = max(0,(i+1)-n) |
| 0x2e | 0x32 | `MOV (% rbx) (% rbp)` | rbx = m |
| 0x31 | 0x35 | `CMP (% r10) (% rbp)` | compare i+1, m |
| 0x34 | 0x38 | `CMOVB (% rbx) (% r10)` | rbx = MIN(i+1,m) |
| 0x38 | 0x3c | `MOV (% rdx) (% r10)` | **RDX = i+1** |
| 0x3b | 0x3f | `SUB (% rdx) (% rbx)` | **RDX = (i+1)-MIN(i+1,m)** |
| 0x3e | 0x42 | `SUB (% rbx) (% rax)` | **RBX = MIN(i+1,m)-((i+1)-n)** |
| 0x41 | 0x45 | `JBE (Imm8 36)` | zero-trip guard |
| 0x43 | 0x47 | `LEA (% r12) (%%% (rcx,3,rax))` | R12 = x + 8*((i+1)-n) |
| 0x47 | 0x4b | `LEA (% r11) (%%%% (r9,3,rdx,-- &8))` | R11 = y + 8*((i+1)-MIN(i+1,m)) - 8 |

The first inner-body instruction is at trimmed 0x4c (`MOV (% rax) (Memop Quadword
(%%% (r11,3,rbx)))`); trimmed 0x50 is `MUL2 (% rdx,% rax)`, which **overwrites RDX** on
every body iteration. The store is trimmed 0x67
(`ADD (Memop Quadword (%% (rsi,0))) (% r13)`), i.e. x86 **adds into** the destination.

## 3. The corrected PADOWN invariant (source line 1544)

| fact | before | after | decoded source |
|---|---|---|---|
| R10 | `word i` | **`word (i + 1)`** | `INC (% r10)` @ 0x21 |
| RDX | `word m` | **removed** | `MOV rdx,r10` 0x38 / `SUB rdx,rbx` 0x3b set it, but `MUL2` @ 0x50 overwrites it each body step, so it is not an inner-loop invariant; the obligation does not consume it |
| RBX | `word p1` | unchanged (**`word p1`**) | `MOV rbx,rbp` 0x2e / `CMP r10,rbp` 0x31 / `CMOVB rbx,r10` 0x34 / `SUB rbx,rax` 0x3e leave `MIN(i+1,m)-((i+1)-n)`, i.e. `word p1` at p1 = N_i |
| accumulator | `... = W*h0 + l0 + val(mem(z+8i)) + sum` | **`... = W*h0 + l0 + sum`** | x86 stores with `ADD (Memop) (% r13)` @ 0x67, so the addend limb is added *at the store*; the ARM `LDR`-into-accumulator / `STR` convention does not apply |

The `mem(z+8i)` term was also removed from the body's `final_arith` and from the body's
pre-state real-valued subgoal, so the body arithmetic signs the same relation the
invariant now states.

New proved helpers in `tools/x86_madd_exit.capture.ml`:

- `INNER_INIT_WORD_ADD` (line 298): `i<2^64 /\ i+1<2^64 ==> word_add (word i) (word 1) = word (i+1)`.
- `INNER_INIT_RBX` (line 314): the decoded `CMOVB`/`SUB` count equals
  `word (MIN (i+1) m - ((i+1)-n))` under the non-zero pass (`N_i != 0`).
- `WORD_SUB_WORD`: `b <= a ==> word_sub (word a) (word b) = word (a-b)`.

Both `INNER_*` lemmas are proved from the same ranges the decoded `INC`/`CMOVB`/`SUB`
use; no hypothesis is added to force a goal.

## 4. Dependency-directed hypothesis pruning

The init simulation keeps one equation per state `s0..s14`; the raw goal had 716
hypotheses, and `ASM_ARITH_TAC` over them hit the 12G cap. Two pruners are applied at
the init's final state (both are `POP_ASSUM_LIST` + re-`ASSUME_TAC`, i.e. they only
*drop* hypotheses):

- `prune_interm_states` (line 210): keeps a hypothesis unless it mentions a state
  variable `s0..s13`. The final state (`s14`) and all state-free range facts survive.
  716 -> 48 hypotheses.
- `prune_small 80` (line 218): keeps only hypotheses whose conclusion has at most 80
  term nodes, so the ~700-node conservation term no longer enters `ASM_ARITH`. The six
  residual counter facts are small arithmetic and need none of the dropped hypotheses.

No hypothesis the goal needs is dropped, and none is added.

## 5. Per-goal disposition

| # | goal (XCII.383 numbering) | disposition |
|---|---|---|
| 0 | entry equality `c = read mem s7` | closed (XCII.390) |
| 1 | zero-trip outer back-edge | **open** — deliberate `ALL_TAC` (no decoded guard located) |
| 2 | inner-initial (716 hyps) | **CLOSED** — counter facts corrected + pruned |
| 3 | inner preservation (`PADOWN` body) | **open** — `MATCH_MP_TAC: No match` (body `THENL` list still sized for the pre-correction conjunct count) |
| 4 | non-overlap | closed (XCII.390) |
| 5 | inner exit `ensures` | **open** — `seqapply: Length mismatch` then `CONJ_TAC` |
| 6 | final carry conjunction | closed (XCII.390) |

Goal count 4 -> 3.

## 6. Verbatim residuals (clean run, `report_goals`)

```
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
GOAL_1 TSIZE=2632 HYPS=19 : forall i'.
    0 <= i' /\
    i' < MIN (i + 1) m - ((i + 1) - n) /\
    ~(i' = MIN (i + 1) m - ((i + 1) - n)) /\
    ~(MIN (i + 1) m - ((i + 1) - n) = 0) /\
    0 < MIN (i + 1) m - ((i + 1) - n)
    ==> ensures x86
        (\s.
             bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
             read RIP s = word (pc + 76) /\
             (read R10 s = word (i + 1) /\
              read R8 s = word n /\
              read R9 s = word y /\
              read RCX s = word x /\
              read RDI s = word p /\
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
             ((read R10 s = word (i + 1) /\
               read R8 s = word n /\
               read R9 s = word y /\
               read RCX s = word x /\
               read RDI s = word p /\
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
GOAL_2 TSIZE=1982 HYPS=23 : ensures x86
(\s.
     bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
     read RIP s = word (pc + 101) /\
     ((read R10 s = word (i + 1) /\
       read R8 s = word n /\
       read R9 s = word y /\
       read RCX s = word x /\
       read RDI s = word p /\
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

Exceptions from a non-raising `TRY_LOG` run of the same source (`PNEZERO_REMAINING=3`);
the back edge and the exit's store subblock do not raise:

```
TRALOG 2 : Failure("MATCH_MP_TAC: No match")     (* inner body *)
TRALOG 5 : Failure("seqapply: Length mismatch")  (* inner exit simulation *)
TRALOG 6 : Failure("CONJ_TAC")                   (* inner exit carriers *)
```

## 7. Adjudication

The theorem does not close (three residuals), so the sealed adjudication path was
**not** run: there is no `CheckedVerdict`, no `hyp=0` dependency-closed object, and no
`axiom_mask` from the adjudicator. Coverage stays **255/898**; 256 is not claimed. The
typed refusal and the fail-closed exit are intact
(`===MANDATORY_CONSERVATION_REFUSED count=0===`, `===HARNESS_FAIL_CLOSED remaining_goals=3===`).
