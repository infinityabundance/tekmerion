# XCII.402 — madd zero-trip: the route and the residual (goal not closed)

**Status.** **Negative result.** The zero-trip outer body (`GOAL_0`, `TSIZE=1481`, `HYPS=19`) was
**not** closed within the timebox. The committed harness is unchanged in behaviour and still fails
closed at exactly the same goal:

```
PNEZERO_REMAINING=1
GOAL_0 TSIZE=1481 HYPS=19 : ensures x86
===MANDATORY_CONSERVATION_REFUSED count=0===
===HARNESS_FAIL_CLOSED remaining_goals=1===
```

`rc=2`; peak `sampled_group_peak_rss_kb=440516`. Coverage stays **255/898**. **256 is not claimed**,
no `CheckedVerdict` exists, and the adjudication path was **not** run (the theorem is not closed).

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          58          61           0           6          67
```

67 GB available (≥ 3× the 12G cap before the run). One HOL process at a time; stamped kernel
`.bench/hol-light-stamp3` reused (no rebuild); prelude `.bench/xcii34/gen`; `RUNTO=2400`; every
allocating step through `tools/cap.sh`. The committed-state run (`.bench/xcii402/final`,
`capture.ml` a byte copy of `tools/x86_madd_exit.capture.ml`) prints:

```
cap.sh: group=45895 rc=0 sampled_group_peak_rss_kb=30252 max_process_vmhwm_kb=28708
cap.sh: group=45935 rc=2 sampled_group_peak_rss_kb=440516 max_process_vmhwm_kb=440516
===MANDATORY_CONSERVATION_REFUSED count=0===
===HARNESS_FAIL_CLOSED remaining_goals=1===
===END===
```

The baseline (`git show HEAD:tools/x86_madd_exit.capture.ml`, run 2026-12-09) is identical:
`PNEZERO_REMAINING=1`, `GOAL_0 TSIZE=1481 HYPS=19`, count 0, peak 439432 kB.

## 2. The decoded path (object `.bench/s2n-bignum/x86/generic/bignum_madd.o`)

With `N_i = MIN(i+1)m − ((i+1)−n) = 0` the `jbe` at object `0x45` (trimmed `0x41`) is taken and
the outer body runs 18 instructions from the loop head `0x22` (trimmed `0x1e`) to `0x80`
(trimmed `0x7c`):

```
0x22 xor r15,r15   0x25 inc r10   0x28 mov r10,rax  0x2b sub r8,rax
0x2e cmovb r15,rax 0x32 mov rbp,rbx 0x35 cmp rbp,r10 0x38 cmovb r10,rbx
0x3c mov r10,rdx   0x3f sub rbx,rdx 0x42 sub rax,rbx 0x45 jbe 0x6b (taken)
0x6b add r13,(rsi) 0x6e adc $0,r14  0x72 adc $0,r15  0x76 mov r14,r13
0x79 mov r15,r14   0x7c add $8,rsi
```

The epilogue therefore **does** store (`add %r13,(%rsi)`), so the zero-trip is the same
store/carry conservation as the inner exit with the pass contribution `P = 0`, `Cq = 0` and the
top accumulator word `a15 = 0` (the `xor %r15,%r15` at `0x22`), and the no-top-overflow premise
`a15 + d2 = a14b` is vacuous (`0 + d2 ≤ 1 < 2^64`).

## 3. What was built and checked in the scratch (`.bench/xcii402/**`)

* A `branch_taken_tac` (mirroring `branch_resolve_tac`) deriving `read CF s11 \/ read ZF s11`
  from the zero-trip extent, with `MADD_VAL_CSEL_MIN`/`MADD_VAL_CSEL_SUB` and their `k < m` /
  `k < n` normalised forms (the decoder has already reduced `val (word_add ...)` to `i+1`).
* The 18-step non-discarding simulation, keeping `memory`, `R10`, `R13`–`R15`, `RSI`, `RBP`, `CF`.
  `ENSURES_FINAL_STATE_TAC` leaves exactly **three** conjuncts:

```
CONJ ZT_CONJ N=3 HYPS=1357
  ZT_CONJ_C0 TSIZE=27 : word_add (word i) (word 1) = word (i + 1)
  ZT_CONJ_C1 TSIZE=73 : word_add (word_add (word z) (word (8 * i))) (word 8) =
                        word_add (word z) (word (8 * (i + 1)))
  ZT_CONJ_C2 TSIZE=441 : 2 EXP (64 * (i + 1)) * (2 EXP 64 * val sum_s15 + val sum_s14) +
                         read (memory :> bytes (word z,8 * p)) s18 +
                         2 EXP (3 * 64) * nsum {r101 | r101 < i + 1} (...) c4 = c + nsum {...}
```

`C0`/`C1` close by `CONV_TAC WORD_RULE` (verified in the scratch).
* `C2` reduces to the store conservation: the pre-store partition (`Z(s12) = B^i·z_i + Rghost`,
  `NSUM_DELETE`), the store frame (`BIGNUM_FROM_MEMORY_POINTWISE_FRAME`, verified — it closed in
  the scratch), the two sum splits (`NSUM_APPEND_I`; both pass inner ranges are empty, so
  `Cq = P = 0`), and three carry facts read from the accumulator's own real-arithmetic equations
  (`&B·&(bitval carry_s13) + &(val sum_s13) = ...`, and the two `adc` analogues), converted with
  `GSYM REAL_OF_NUM_*` and the new kernel lemmas `CARRY_BITVAL`, `CARRY_EQ`, `NO_CARRY`
  (each proved `hyps=0` in `.bench/xcii402/lemtest`). `N1` and `N2` were reached in the scratch;
  the bridge `bitval carry_s13 = bitval(2^64 <= Z + l0)` and the `l0 = val(read R13 s0)` identity
  were proved.

## 4. The residual (exact, and its class)

The attempt did **not** reach a `CheckedVerdict` and did not leave a semantic defect. It stopped in
the final `MADD_EXIT_STORE_CONSERVATION` premise bridge with a **stack overflow** while re-deriving
one carry equality from a hypothesis in the 1365-hypothesis context
(`ANSWER_EXCEPTION: Stack overflow` after `ZT_N2P_B`). This is a **proof-engineering** blocker
(an unlocalised premise rewrite over the full context), **not** one of the three semantic classes
recorded before (wrong state index, wrong step count, wrong store word): all three inputs are
consistent with the decode here —

* state indices: pre-store `s12`, store `s13`, first `adc` `s14`, second `adc` `s15`, final `s18`;
* step count: 18 from `0x22` to `0x80` (`jbe` included);
* store word: `val (sum_s13)`, the ghost of
  `word_add (read (memory :> bytes64 (z+8i)) s12) (read R13 s0)`.

The next attempt should avoid the full-context `ASM_REWRITE`/`ASSUME` search that overflowed by
carrying the bridge facts forward in named hypotheses (`SUBGOAL_THEN ... ASSUME_TAC`) and by
applying `MADD_EXIT_STORE_CONSERVATION` with `d1 := carry_s13`, `d2 := carry_s14`, whose conclusion
does not mention the carries (so no word-level `sum_s13 = word_add ...` identity is needed).

## 5. Coverage, verdict, commits

Coverage stays **255/898**; no adjudicator output was produced and no count was hand-edited.
`git log` on `staging` carries this receipt's commit; the working tree's only change to
`tools/x86_madd_exit.capture.ml` is the additive helper lemma block and `branch_taken_tac` (the
zero-trip branch itself is still `ALL_TAC`, and the fail-closed marker is unchanged).

**Not claimed:** `PNEZERO_REMAINING=0`, a closed theorem, `CheckedVerdict`, `hyp=0`,
`axiom_mask=[1;2;3]`, coverage 256.
