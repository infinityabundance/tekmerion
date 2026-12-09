# XCII.397 — the madd inner body C0 closes; RBP enters the PADOWN invariant

**Status.** `tools/x86_madd_exit.capture.ml` now closes **C0**, the per-iteration
accumulator congruence of the `bignum_madd` inner body, and adds the inner-loop
parameter register `RBP` to the PADOWN (inner) invariant together with its proof in
the **initial** and **body** obligations. The harness still fails closed, but now at
**2** goals (`MANDATORY_CONSERVATION_REFUSED count=0`, `HARNESS_FAIL_CLOSED
remaining_goals=2`, `rc=2`) instead of 3. No `CheckedVerdict` was produced, so
coverage stays **255/898**; **256 is not claimed**. The two remaining goals are the
zero-trip outer body and the inner exit.

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          65          30           0          29          59
```

59 GB available (> 3× the 12G cap). One HOL process at a time; the stamped kernel
`.bench/hol-light-stamp3` was reused (no rebuild); prelude `.bench/xcii34/gen`;
`RUNTO=2400`; every allocating step through `tools/cap.sh 12G`. The authoritative run
(`.bench/xcii364/verif`, byte-identical to the committed
`tools/x86_madd_exit.capture.ml`) prints:

```
cap.sh: group=3604882 rc=0 sampled_group_peak_rss_kb=160240 max_process_vmhwm_kb=160240
cap.sh: group=3605003 rc=0 sampled_group_peak_rss_kb=30236 max_process_vmhwm_kb=23736
cap.sh: group=3605039 rc=2 sampled_group_peak_rss_kb=444364 max_process_vmhwm_kb=444364
```

Peak ≈ 444 MB, far under 12G; **no cap fired**.

## 2. The RBP invariant (task 1)

The decoded code never writes `RBP` inside either loop. The prologue sets it once:

```
e:  mov %rdx,%rbp        ; rbp = m  (third argument)
```

and the inner loop body (object 0x50..0x69; trimmed pc+0x4c..pc+0x65) is

```
50: mov (%r11,%rbx,8),%rax
54: mulq (%r12)
58: add $0x8,%r12
5c: add %rax,%r13
5f: adc %rdx,%r14
62: adc $0x0,%r15
66: dec %rbx
69: jne 50
```

None of these writes `RBP`. The inner exit (object 0x6b..0x7c) is
`add %r13,(%rsi); adc $0,$%r14; adc $0,%r15; mov %r14,%r13; mov %r15,%r14;
add $0x8,%rsi`, also no `RBP` write. The **outer** invariant already carries
`read RBP s = word m` (it is the third argument, unchanged); the PADOWN
precondition is that outer state at `k = i`, so `RBP` is available to the inner
init and is simply preserved.

`read RBP s = word m` is added to the PADOWN frame conjuncts (beside `read RDI s =
word p`) and kept by the init, body and exit steppers (`RBP` added to their
`keep` lists). All three PADOWN obligations still close; the body keeps its six
accumulator conjuncts (`CONJ BODY_CONJ N=6`). The inner exit goal now carries
`read RBP s = word m` in its precondition and postcondition
(`GOAL_1 TSIZE` 2136 → 2150).

## 3. C0 closure (task 2)

The residual after the `c4` lane is zeroed is the single real identity, with
`N_i = MIN (i+1) m - ((i+1) - n)`, `K = MIN (i+1) m - (i'+1)`, `B = 2^64`:

```
&(val sum_s4) + B*&(val sum_s5) + B^2*&(val sum_s6)
  = B*&h0 + &l0 + &(prefix) + &(bigdigit b (i-K)) * &(bigdigit a K)
```

where `prefix` is the bigdigit triangular sum up to `i'`. It is discharged with
**specific facts**, not a cost-blind arithmetic call:

| fact | source |
|---|---|
| product identity `&(bigdigit b (i-K))*&(bigdigit a K) = &(val mullo_s2) + B*&(val mulhi_s2)` | the decoded `mulq` step equation **H187** (`B*&mulhi + &mullo = &(val (read y_op s0)) * &(val (word (bigdigit a K)))`) via `YADDR` (the y-address bridge `word y + 8*(i-K) = R11 + 8*(i'+1)`), `y_src`/`x_src`, and `VAL_WORD_BIGDIGIT` |
| `carry_s6` (not `carry_s7`) | the top `adc $0x0,%r15` at object 0x62 writes CF; `dec %rbx` at 0x66 does not touch CF, so the fourth-word carry is `carry_s6` |
| `final_arith` instantiation | `s5/s6/s7 = val sum_s4/sum_s5/sum_s6`; `x6/x7/x8 = val R13/R14/R15 s1`; `b6/b7/b8 = val R13/R14/R15 s0`; `mu/mh = val mullo/mulhi_s2`; `c5/c6/c7 = bitval carry_s4/carry_s5/carry_s6`; `SH = prefix` |
| pre-state equation | **H247** at s0 (`val R13 + B*val R14 + 2^128*val R15 = B*h0 + l0 + prefix`), cast with `REAL_OF_NUM_CLAUSES` + `2*64 = 128`; the s1→s0 reads of R13/R14/R15 are kept by the body stepper |
| RHS-bound factor bound | the summand is a `bigdigit` product, so the factor bound is `BIGDIGIT_BOUND`, not `VAL_BOUND_64` (a leftover of the pre-bridge val-form bound, previously masked by the enclosing `TRY`) |

The three carry equations are exactly the body context's real equations, e.g.
`&2^64 * &(bitval carry_s6) + &(val sum_s6) = &(val (read R15 s1)) + &(bitval
carry_s5)`. The final discharge is `REPEAT CONJ_TAC` over the seven `final_arith`
hypotheses, each closed by `ASM_REWRITE_TAC[]` against a named fact (no
`ASM_ARITH`/`REAL_ARITH` over the 290-hypothesis context).

## 4. Per-goal table (authoritative run, verbatim)

| # | goal | `TSIZE` / `HYPS` | disposition |
|---|---|---|---|
| 0 | zero-trip outer body (`ensures`, deliberate `ALL_TAC`) | 1481 / 19 | open, unchanged |
| 1 | inner exit (`ensures`, pc+101 → pc+124) | 2150 / 23 | open (carries the new `read RBP s = word m`) |

`PNEZERO_REMAINING=2`; `MANDATORY_CONSERVATION_REFUSED count=0`;
`HARNESS_FAIL_CLOSED remaining_goals=2`; `rc=2`. The count never rose above 3 in
any iteration.

## 5. Fail-closed

```
===MANDATORY_CONSERVATION_REFUSED count=0===
===HARNESS_FAIL_CLOSED remaining_goals=2===
===END===
```

No mandatory obligation is wrapped in `TRY`; no goal is closed by assumption; no
hypothesis was added to the invariant (the RBP conjunct is proved from the outer
invariant's own `read RBP s = word m`).

## 6. Inner exit (GOAL_1): the exact decomposition and residual

Removing the `THEN NO_TAC` guard on the decoded simulation block (scratch
`.bench/xcii364/exi`) shows that block now decomposes the exit postcondition into
**two** conjuncts (`CONJ EXIT_CONJ N=2 HYPS=305`):

```
C0 (TSIZE=73):  word_add (word_add (word z) (word (8*i))) (word 8)
                   = word_add (word z) (word (8*(i+1)))          [the add $8,%rsi]
C1 (TSIZE=661): 2^(64*(i+1)) * (2^64 * val(word_add (read R15 s0)
                   (word (bitval (2^64 <= val (read R14 s0) + 0
                        + bitval (2^64 <= val (mem z+8i s1) + val (read R13 s0))))))
                   + val(word_add (read R14 s0) (word (bitval (...))))
                 + mem(z) s7 + 2^192 * Σc4 = c + Σ bigdigit products  [store/carry]
```

The RBP conjunct is gone (it closes via the new invariant), and C0 is the decoded
`add $0x8,%rsi`. The existing (3.4c) carrier block, when chained onto this
decomposition, splits C0/C1 and closes C0; but its C1 proof
(`NESTED_CONSERVATION` + the pointwise store-frame subgoal) **stack-overflows**
(`ANSWER_EXCEPTION: Stack overflow`) — a rewrite/recursion loop in the existing
carrier tactics, not a logical gap in C0. The committed harness still guards this
block with `THEN NO_TAC`, so the goal count stays 2 (a partial success cannot leak
goals). Completing C1 means replacing that carrier path with a terminating
derivation of the store-frame conservation.

## 7. Zero-trip (GOAL_0)

`GOAL_0` is the outer body's zero-trip path: pre is the outer invariant at `k = i`
(`read R10 s = word i`, `read RIP s = word (pc+30)`, `val R15/R14/R13 s =
c0/h0/l0`), post is the same invariant at `k = i+1` (`read RIP s = word (pc+124)`,
`read RSI s = word z + 8*(i+1)`). This is the decoded `jbe 0x6b` at object 0x45:
when the inner pass count `MIN(i+1)m - ((i+1)-n) = 0`, the inner loop is skipped
and only the innerend store/carry and the outer back-edge run. The recipe is to
instantiate the PADOWN invariant at `p1 = 0` (empty inner sum) and use the
precondition conservation at `i`; that is the same store/carry conservation as C1
of §6 with `Zi = 0` and the single new summand. It is still `ALL_TAC` and remains
open in this timebox.

## 8. Verdict

No `CheckedVerdict`, no `hyp=0`, no `axiom_mask`: the madd theorem is **not**
closed. Coverage stays **255/898**; **256 is not claimed**. The sealed adjudication
path was therefore not run.
