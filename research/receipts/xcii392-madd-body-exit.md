# XCII.392 — the madd inner body alignment and the two remaining inner obligations

**Status.** The inner-preservation (`PADOWN` body) obligation is reduced from a
whole-goal `MATCH_MP_TAC: No match` failure to **one** residual conjunct — the
per-iteration accumulator congruence — with the other four conjuncts closed
(the `c4` prefix, the counter bound, the `RBX` decrement, the `ZF` flag). The
inner exit and the zero-trip outer body remain. The harness still fails closed
(`===MANDATORY_CONSERVATION_REFUSED count=0===`,
`===HARNESS_FAIL_CLOSED remaining_goals=3===`, `rc=2`). No `CheckedVerdict` was
produced, so coverage stays 255/898; **256 is not claimed.**

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          31          59           0          34          93
Swap:            125          48          77
```

One HOL process at a time, stamped kernel `.bench/hol-light-stamp3` reused (no
rebuild), prelude `.bench/xcii34/gen`, `RUNTO=2400`. The build/run wrapper caps
every allocating step at 12G; the three `cap.sh:` lines of the decisive run are:

```
cap.sh: group=3245492 rc=0 sampled_group_peak_rss_kb=137436 max_process_vmhwm_kb=137692
cap.sh: group=3245602 rc=0 sampled_group_peak_rss_kb=30224 max_process_vmhwm_kb=23776
cap.sh: group=3245638 rc=2 sampled_group_peak_rss_kb=433056 max_process_vmhwm_kb=433088
```

The capture peaks at ~433 MB, far under the 12G cap; **no cap fired.**

## 2. The inner-body residual is now measurable and aligned

`report_conj "BODY_CONJ"` lists the exact top-level conjuncts of the body's
final-state goal after the stated rewrites (`ENSURES_FINAL_STATE_TAC`,
`ASM_REWRITE_TAC`, `GSYM ACCUMULATE_ADC/MUL`, `ASM_SIMP_TAC[WORD_SUB; ...]`):
**N = 5**, in this order:

| # | `BODY_CONJ` conjunct | disposition |
|---|---|---|
| C0 | accumulator equation `val sum_s4 + B·val sum_s5 + B²·val sum_s6 + B³·(Σ c4) = B·h0 + l0 + Σ bigdigit·bigdigit` | **open** (see §4) |
| C1 | `!t. t < N_i − i' ==> c4 t = 0` | **closed** |
| C2 | `i' <= N_i` | **closed** |
| C3 | `word_sub (word (i'+1)) (word 1) = word i'` (the `dec %rbx`) | **closed** |
| C4 | `(i'+1) MOD 2⁶⁴ = 1 <=> i' = 0` (the `ZF`) | **closed** |

The previous `THENL` list held the *pre-correction* five entries, applied in the
wrong order: the `b + 1 <= c` bound tactic was handed C1 (a `forall`), so the
whole body raised `MATCH_MP_TAC: No match` and reverted to the whole `ensures`
goal. The list is now aligned to C0..C4:

- C0 ← the existing real-congruence block (`EQUAL_FROM_CONGRUENT_REAL`);
- C1 ← **new**: `NSUM_EQ_0` + `C4_PREFIX_INDEX` (ranged), needing only
  `t < N_i`, which follows from `t < N_i − i'`;
- C2 ← the existing `ARITH_RULE (b+1<=c ==> b<=c)`;
- C3 ← `CONV_TAC WORD_RULE`;
- C4 ← the existing `(i'+1) < 2⁶⁴` + `MOD_LT` + `ARITH_TAC`.

C1 in particular is a *range certificate*, not an added hypothesis: the `c4`
channel is identically zero on every pass (`C4_PREFIX_INDEX`), so the suffix
`t < N_i − i'` is inside the certified range `t < N_i`.

## 3. The `c4` removal from the accumulator lane was made explicit

The statement correction (XCII.391) dropped `+ val(mem(z+8i))` from the inner
accumulator relation. To keep the congruence from carrying a free `c4` term:

- the goal's `B³·(Σ_{j<N_i−i'} c4 j)` is rewritten to `0` from `C4_PREFIX_INDEX`
  (`SUBST1_TAC`), and the leftover `B³·0` is stripped with
  `SIMP_TAC[REAL_MUL_RZERO; REAL_ADD_RID]`;
- the *pre-state* accumulator hypothesis at `p1 = i'+1` carried the same zero at
  bound `N_i−(i'+1)`; it is rewritten with `RULE_ASSUM_TAC(REWRITE_RULE[·;
  MULT_CLAUSES; ADD_CLAUSES])` so the transported relation has the `c4`-free
  shape the congruence's premise expects;
- the y-bound (`LET_TRANS` / `NSUM_BOUND` / `ACC_BOUND_3WORD`) no longer carries
  the removed `val(mem(z+8i))` term: its `EXISTS_TAC` bound and the
  `ACC_BOUND_3WORD` instantiation now use `z = 0` (the `+0` is discharged by
  `ARITH_TAC`). This is why the earlier 4-term `ARITH_RULE` (`a+b+c+s`) had to
  become the 3-term `a+b+s`.

## 4. The residual C0 and its root cause

The single open body conjunct, verbatim (`GOAL_1`, `TSIZE=1115`, `HYPS=269`):

```
val sum_s4 + 18446744073709551616 * val sum_s5 +
340282366920938463463374607431768211456 * val sum_s6 +
6277101735386680763835789423207666416102355444464034512896 *
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j) =
18446744073709551616 * h0 + l0 +
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
(\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))
```

(The captured term still shows the `Σ c4` because the `c4`-zeroing lives inside
the `TRY` that reverts; the residual is this conjunct after the pre-`THENL`
rewrites.)

Two concrete defects were found inside the congruence and one fixed:

1. **Fixed — stale multiply step index.** The product subgoal asserted
   `… = val(mullo_s3) + 2⁶⁴·val(mulhi_s3)`, but the decoded `mulq [r12]` is the
   **second** body instruction and the accumulator stepper ghosts it at `s2`.
   The stepper's own hypothesis is
   `H182 : 2⁶⁴·val(mulhi_s2) + val(mullo_s2) = ≤read y≥ · ≤read x≥`. The `_s3`
   reference was rewritten to `_s2` (both the subgoal term and its `REAL_ARITH`
   commutation). This removed the spurious free variables.
2. **Open — operand address/state alignment in the product bridge.** Even with
   `_s2`, the product subgoal reads the operands at
   `word_add (word x) (word (8·(N_i−(i'+1)))) @ s0` and the `2⁶⁴−8`-offset
   `word_add (word y) … @ s1`, while `H182` reads them at `R11 + 8·(i'+1) @ s0`
   and `R12 @ s1`. The two are equal only after the prologue-`LEA` identities
   `R11 = y + 8·((i+1)−N_i) − 8` and `R12 = x + 8·((i+1)−n)` plus the
   `s0 = s1` memory transport of the `mov`; the existing `word_addr_2p64`
   subgoals establish the addresses but not the whole `val`-level equality the
   `ASM_REWRITE_TAC` step needs. The obligation therefore needs the operand
   bridge restated at the `val`/`bigdigit` level (the `READ_EQ_WORD_BIGDIGIT`
   facts already used by `x_src`/`y_src`) rather than an address-only rewrite.

This is a genuine residual, not an arity artefact: after the alignment the body
delivers C0 alone with 269 hypotheses, and the congruence's own sub-stages were
traced (`C0_YB` reached, then the product bridge, then `int_from_diff`). No
`ASM_ARITH_TAC`/`ARITH_TAC` was run over the 269-hypothesis goal or the
conservation term; each stage used specific facts or a small `ARITH_RULE`.

## 5. The inner exit (`GOAL_2`, `TSIZE=1982`, `HYPS=23`)

The inner-exit item (3.4a store isolation, 3.4b simulation, carriers) still
returns the full `ensures` goal. The simulation trace shows exactly **one**
`Stepping to state s1` for the inner exit (the `jne` at trimmed `pc+0x65`), then
the item reverts: the failure is entering the second stepper
(`X86_VSTEPS_KEEP_TAC … (2--7)`), i.e. at/after the store `add %r13,(%rsi)`
(trimmed `pc+0x67`). The `carriers` `CONJ_TAC` therefore runs on the unchanged
`ensures` goal (its `report_conj "EXIT_CONJ"` shows `N=1`).

The presence of `read R14 s4 = read R14 s1` and `read R15 s5 = read R15 s1` in
3.4b is also suspect for the decoded `add; adc; adc; mov; mov; add` chain: the
`adc %r14,0` (step 3) and `adc %r15,0` (step 4) write `R14`/`R15` *before* states
`s4`/`s5`, so those stability statements do not describe the accumulator's carry
propagation. The exit needs the same store/carry construction as the body, not a
register-stability shortcut. This is left observable, not raised.

## 6. The zero-trip outer body (`GOAL_0`, `TSIZE=1481`, `HYPS=19`)

Still a deliberate `ALL_TAC`. The goal is the outer body `pc+0x1e -> pc+0x7c`
with `N_i = 0` in scope (`jbe` taken past the inner loop). It is a concrete
simulation of the prologue (`0x1e..0x41`), the `jbe` skip to `0x67`, and the
store/epilogue (`0x67..0x78`) to the back-edge test, followed by the
`CONSERV_ZERO`-style empty-pass arithmetic. It was not attempted in this
timebox; it is not reduced to a lemma.

## 7. Per-goal disposition

| # | goal (XCII.383 numbering) | disposition |
|---|---|---|
| 0 | entry equality `c = read mem s7` | closed (XCII.390) |
| 1 | zero-trip outer back-edge | **open** — `ALL_TAC`, `TSIZE=1481 HYPS=19` |
| 2 | inner-initial (716 hyps) | closed (XCII.391) |
| 3 | inner preservation (`PADOWN` body) | **4/5 conjuncts closed; open C0** accumulator congruence, `TSIZE=1115 HYPS=269` (operand `val`-bridge, §4) |
| 4 | non-overlap | closed (XCII.390) |
| 5 | inner exit `ensures` | **open** — 3.4b reverts entering steps 2–7 (the store), then carriers sees the whole `ensures`, `TSIZE=1982 HYPS=23` |
| 6 | final carry conjunction | closed (XCII.390) |

Goal count 3 (unchanged) — the body residual is the same single conjunct, now
precisely the accumulator congruence instead of the whole `ensures`.
`===MANDATORY_CONSERVATION_REFUSED count=0===`,
`===HARNESS_FAIL_CLOSED remaining_goals=3===`, `rc=2`. No `CheckedVerdict`; the
adjudication path was not run because not all three goals close; coverage stays
**255/898**; **256 is not claimed.**

## 8. Fail-closed

The three goals remain at `report_goals`, and the harness exits `rc=2` with
`remaining_goals=3` and `count=0`. No invariant was weakened, no hypothesis was
added, and no mandatory obligation was wrapped in `TRY`. The only `TRY` uses are
the pre-existing best-effort wrappers around the inner-body/exit sub-proofs, and
each failing one still leaves its subgoal visible in `report_goals`.
