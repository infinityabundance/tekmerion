# XCII.393 — the madd C0 operand bridge: what it actually needs

**Status.** No new obligation closed in the committed harness. `tools/x86_madd_exit.capture.ml`
is **unchanged** from `4d98541`; the authoritative run still fails closed at **3** goals
(`===MANDATORY_CONSERVATION_REFUSED count=0===`, `===HARNESS_FAIL_CLOSED remaining_goals=3===`,
`rc=2`). No `CheckedVerdict` was produced, so coverage stays **255/898**; **256 is not claimed**.

The investigation did identify the exact defect behind C0 and proved, in a git-ignored scratch copy
(`.bench/xcii364/s1probe/t7probe/`, identical proof plus probes), that the required bridge is
*not* `READ_EQ_WORD_BIGDIGIT` alone: C0 needs the two inner-loop **pointer invariants** as well.
With them the product bridge and the whole pre-state accumulator equation close; the residual
collapses to one real-arithmetic identity (below). That scratch state is not committed because it
also opened a new inner-initial residual (the pointer conjuncts are not discharged by the init
branch) and the final real identity is still open — committing it would move the goal count 3 → 4.
The tree is therefore left at the last known-good fail-closed state.

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          66          22           0          37          59
Swap:            125          48          77
```

One HOL process at a time; the stamped kernel `.bench/hol-light-stamp3` was reused (no rebuild);
prelude `.bench/xcii34/gen`; `RUNTO=2400`. Every allocating step went through the 12G cap. The
committed harness (`t6x_clean`, byte-identical to `tools/x86_madd_exit.capture.ml`) prints:

```
cap.sh: group=3245492 rc=0 sampled_group_peak_rss_kb=137436 max_process_vmhwm_kb=137692
cap.sh: group=3245602 rc=0 sampled_group_peak_rss_kb=30224 max_process_vmhwm_kb=23776
cap.sh: group=3245638 rc=2 sampled_group_peak_rss_kb=433056 max_process_vmhwm_kb=433088
```

Peak ≈ 433 MB, far under 12G; **no cap fired**. The exploratory run (`t7probe`, 26 attempts) also
stayed under the cap:

```
cap.sh: group=3444885 rc=0 sampled_group_peak_rss_kb=168848 max_process_vmhwm_kb=159800
cap.sh: group=3445038 rc=0 sampled_group_peak_rss_kb=30336 max_process_vmhwm_kb=23808
cap.sh: group=3445105 rc=2 sampled_group_peak_rss_kb=430056 max_process_vmhwm_kb=430056
```

## 2. Per-goal table (committed harness, verbatim residuals)

| # | goal (verbatim head) | `TSIZE` / `HYPS` | disposition |
|---|---|---|---|
| 0 | `ensures x86 (\s. … read RIP s = word (pc + 30) …) (\s. …)` (zero-trip outer body) | 1481 / 19 | open — deliberate `ALL_TAC` |
| 1 | `val sum_s4 + 18446744073709551616 * val sum_s5 + 340282366920938463463374607431768211456 * val sum_s6 + 6277101735386680763835789423207666416102355444464034512896 * nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j) = 18446744073709551616 * h0 + l0 + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))` | 1115 / 269 | open — C0 |
| 2 | `ensures x86 (\s. … read RIP s = word (pc + 101) …) (\s. … read RIP s = word (pc + 124) …)` (inner exit) | 1982 / 23 | open — store/carry |

`PNEZERO_REMAINING=3`; `MANDATORY_CONSERVATION_REFUSED count=0`; `HARNESS_FAIL_CLOSED
remaining_goals=3`; `rc=2`.

## 3. C0: what the last run named, and what is actually missing

The recorded residual is the per-iteration accumulator congruence. Inside the C0 branch the
`madd` body's final-state goal is N=5 (C0..C4); C1–C4 are already closed. In the scratch copy,
instrumentation of the C0 `TRY` showed the first real failure is the **product subgoal**

```
&(val (read (memory :> bytes64 (word_add (word x) (word (8 * (MIN (i+1) m - (i'+1)))))) s0))
* &(val (read (memory :> bytes64 (word_add (word y) (word ((8*((i+1)-MIN (i+1) m)
        + 18446744073709551608) + 8 * val (word (i'+1)))))) s1))
= &(val mullo_s2) + &2 pow 64 * &(val mulhi_s2))
```

`READ_EQ_WORD_BIGDIGIT` supplies the `bigdigit` form of each read, but the decoded `mul` semantics
(`H179`/`H193`) read the operands through the **pointer registers** `R11` (constant y pointer) and
`R12` (x pointer, advanced by `add %r12,8`). The PADOWN invariant does not mention either register,
so nothing in the body pre-state relates them to `word x`/`word y`. `READ_EQ_WORD_BIGDIGIT` alone
therefore cannot close the equality: the missing hypothesis is a genuine **loop invariant**, not a
rewrite. This is the root cause the previous receipt (XCII.392 §4) left unnamed.

The generated reference proof shows the right invariant shape (`.bench/xcii34/gen/X245_t_000.ml`,
`ENSURES_WHILE_PADOWN_TAC` invariant):
`X14 = x + 8·(MIN(i+1)m − p1)`, `X15 = y + 8·((i+1) − MIN(i+1)m) + (2^64 − 8)`. The x86 analogue
is `R12 = word_add (word x) (word (8·(MIN(i+1)m − p1)))` and
`R11 = word_add (word y) (word (8·((i+1) − MIN(i+1)m) + 2^64 − 8))`.

## 4. Scratch result: the bridge and the accumulator conversion close

Adding those two conjuncts to the PADOWN invariant in the scratch copy (`p1` = counter) gives:

1. **product bridge closes.** `R11` rewrites `H179`'s y operand to the `y` base address used by
   `y_src`; `read R12 s1` is the `x` base address of `x_src`; the memory frame `s1 = s0` on
   `bytes64` (already proved as `!addr. read (bytes64 addr) s7 = read (bytes64 addr) s1`, and the
   s0↔s7 memory equalities) identifies the two states. The subgoal then needs only
   `REAL_MUL_SYM` (`MATCH_ACCEPT_TAC REAL_MUL_SYM`).
2. **pre-state accumulator equation (the `int_from_diff` premise) closes.** Its RHS is the
   `val`-read prefix sum; the pre-state Q invariant (`H248`) is the `bigdigit` prefix sum. A
   termwise `NSUM_EQ` with `BIGDIGIT_BYTES64_VAL` at `s1` (frames `read (bytes (word x,8m)) s1 = a`,
   `read (bytes (word y,8n)) s1 = b`) converts one to the other. `R13/R14/R15` are unchanged from
   `s1` to `s0`, so the registers match (`s1` keeps them after adding them to the stepper's keep
   list). The reduced per-term goal is `val_x·val_y = bigdigit b·bigdigit a`, closed by the two
   `BIGDIGIT_BYTES64_VAL` substitutions plus `MULT_SYM`.

With 1–2 the C0 block advances all the way to the last real identity:

```
(&(val sum_s4) + &2^64*&(val sum_s5) + &2^128*&(val sum_s6))
- (&2^64*&h0 + &l0 + &(nsum {j < N_i-(i'+1)} bigdigit b(...)·bigdigit a(...))
   + &(bigdigit b (i - (N_i-(i'+1)))) * &(bigdigit a (N_i-(i'+1))))
= --(&2^192 * &(bitval carry_s7))
```

This is exactly the aim of the local `final_arith` lemma, but the lemma's quantified shape does not
unify with this goal as written (`carry_s7` is left a free schematic variable by
`MATCH_MP_TAC int_from_diff`; the subtrahend `SH + mu + B·mh` does not structurally match
`prefix + newterm`). The original `final_arith` instantiation in the file (8 `EXISTS_TAC` values
ending in `bitval (read CF s5)`, `bitval (read CF s6)`) is also misaligned for x86: the needed
values are the *new* words `val sum_s4/s5/s6`, the *old* words `val R13/R14/R15 s1` for
`x6/x7/x8` **and** the same old words for `b6/b7/b8`, with `mu = val mullo_s2`,
`mh = val mulhi_s2`, `c5/c6/c7 = bitval carry_s4/s5/s6`, `SH =` the pre-state prefix. That
re-instantiation was not completed inside the timebox.

The scratch copy is **not committed**: its PADOWN init branch does not discharge the two new
pointer conjuncts, so the goal count rises to 4 (`PNEZERO_REMAINING=4`) even though C0 is closer.
Committing it would be a regression in the fail-closed count.

## 5. Zero-trip outer body and inner exit — unchanged

- **Zero-trip (`GOAL_0`, `TSIZE=1481`).** Still the deliberate `ALL_TAC`. The decoded path is
  `outer head -> inner-init prologue -> jbe innerend (N_i = 0) -> add [z],l; adc h,0; adc c,0;
  mov l,h; mov h,c; add z,8`, and the invariant at `i+1` follows from the `i` invariant with a
  zero pass contribution (`CONSERV_ZERO` / `NSUM_APPEND_ONE` shape). No change was made; it is not
  claimed closed.
- **Inner exit (`GOAL_2`, `TSIZE=1982`).** Left as is. The exact failing step is the
  non-discarding exit stepper after the store: the obligations `read R14 s4 = read R14 s1` and
  `read R15 s5 = read R15 s1` in the `(3.4b)` `TRY` do not hold for the decoded `adc` chain
  (`adc %r14,%rdx` is step 4, `adc %r15,0` is step 5, so the reads move). A corrected store/carry
  construction is not a bounded edit; it is the remaining open work.

## 6. Fail-closed / refusal

The committed harness still prints:

```
===MANDATORY_CONSERVATION_REFUSED count=0===
===HARNESS_FAIL_CLOSED remaining_goals=3===
===END===
```

and exits `rc=2`. No mandatory obligation was wrapped in `TRY`; the typed refusal path is intact.
