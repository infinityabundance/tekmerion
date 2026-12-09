# XCII.399 — the madd exit carrier: store-frame corrected, the five premise groups wired, and the exact blocker that stopped the close

**Status.** No goal closed in the committed harness. `tools/x86_madd_exit.capture.ml` still fails
closed at **2** goals (`PNEZERO_REMAINING=2`, `MANDATORY_CONSERVATION_REFUSED count=0`,
`HARNESS_FAIL_CLOSED remaining_goals=2`, `rc=2`). Coverage stays **255/898**; **256 is not
claimed**. No `CheckedVerdict`, no `hyp=0`/`axiom_mask` adjudication was run (2048-bit object
`.bench/s2n-bignum/x86/generic/bignum_madd.o`; the adjudicator is not exercised because the
theorem did not close).

What this timebox established, with a kernel-checked artefact and an exact localisation:

1. The inner-exit **store-frame was wrong**: the x86 epilogue stores with `add %r13,(%rsi)`
   (s1 → s2), so the destination word is `val(read (memory :> bytes64 (z+8i)) s2)`, not
   `val(read R13 s1)`. The old frame asked for `word znew = read R13 s1` and thereby produced
   the false side goal `word_add m0 a13 = word(val a13)` (closed below as a known one-liner).
2. With the correct post-store word, the (3.4b) simulation **terminates** and the exit reduces
   to three goals (not the old 805-node carrier alone):
   (a) `val(word_add (read (z+8i) s1) (read R13 s0)) < 2 EXP 64`;
   (b) `word_add (read (z+8i) s1) (read R13 s0) = word(val(word_add …))`;
   (c) `CARRIER_C0`, `TSIZE=841`, `HYPS=305`.
   (a) is `VAL_BOUND` on the `int64` `word_add`; (b) is `SYM WORD_VAL`. Both fixes are identified
   but were not applied before the timebox. Because the wiring left (c) and raised the goal count
   to 4, the experimental tactic is **not committed**: the fail-closed 2-goal state is preserved.
3. Six kernel lemmas are proved and load in the committed harness (additions only; no tactic
   line changes; they are **not wired**, so behaviour and goal count are unchanged):
   `EXP_SUC_RIGHT`, `BITVAL_CONG`, `MADD_STORE_CARRY`, `MADD_SHIFT_CARRY`,
   `MADD_SHIFT_NO_TOP`, `MADD_EXIT_TOP_BOUND_X`, `MADD_EXIT_SUM_BOUND`.

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          88           6           0          30          36
```

36 GB available (≥ 3× the 12G cap). One HOL process at a time; stamped kernel
`.bench/hol-light-stamp3` reused (no rebuild); prelude `.bench/xcii34/gen`; `RUNTO=2400`; every
allocating step through `tools/cap.sh 12G`. The final committed-harness run
(`.bench/xcii399/final`, byte-identical to the committed `capture.ml`) prints:

```
cap.sh: group=3705700 rc=0 sampled_group_peak_rss_kb=152616 max_process_vmhwm_kb=152840
cap.sh: group=3705788 rc=0 sampled_group_peak_rss_kb=30160 max_process_vmhwm_kb=23728
cap.sh: group=3705828 rc=2 sampled_group_peak_rss_kb=443532 max_process_vmhwm_kb=443532
```

Peak ≈ 443 MB, far under 12G; **no cap fired**.

The experimental wiring run (`.bench/xcii399/try31`) prints the corrected exit and reaches
`PNEZERO_REMAINING=4` (`GOAL_0` 1481/19 zero-trip; `GOAL_1` 73/305; `GOAL_2` 89/305;
`GOAL_3` **841/305** carrier), `HARNESS_FAIL_CLOSED remaining_goals=4`, `rc=2`, no cap fire
(peak ≈ 440 MB).

## 2. The five premise groups (wired, then not committed)

`MADD_EXIT_STORE_CONSERVATION` (proved by `NUM_RING`, XCII.398) replaces the overflowing
`NESTED_CONSERVATION` block. Each group was supplied from the decoded state, not assumed:

| group | premise | source in the decoded state |
|---|---|---|
| 1 | exit accumulator `a13 + B a14 + B² a15 + B³ Cq = B h0 + l0 + P` and `Cq = 0` | PADOWN `Q` at `p1 = 0`: `H269` (s0) after `SUB_0`,`GSYM ADD1`; `Cq = 0` by `NSUM_EQ_0` from the pre's `forall t<N_i. c4 t=0` (`H268`) |
| 2 | outer invariant `W(B h0 + l0) + mp + B³ Cc = cc + Si` | `H255` (s1) after `GSYM ADD1` |
| 3 | store/shift carries `a4+a13 = a5+B d1`, `a14+d1 = a13b+B d2`, `a15+d2 = a14b` | `ACCUMULATE_ADD` (store `add %r13,(%rsi)`), `ACCUMULATE_ADC_0` (both `adc $0`), and the no-top-carry bound `MADD_EXIT_TOP_BOUND_X` with `MADD_EXIT_SUM_BOUND` (`P ≤ (B−1)³`) |
| 4 | partitions `mp = W a4 + Rr`, `ms = W a5 + Rr` | pre: `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` pre-partition (`NSUM_DELETE`, `Rghost`); post: the same frame with `znew = val(read (z+8i) s2)` |
| 5 | pass split `Ss = Si + W P` | `NSUM_APPEND_ONE` (already applied by the carrier rewrite chain) |

The store-frame load-bearing change is group 4: `a5 = val(read (z+8i) s2)` (the word actually
written), where the old block used `val(read R13 s1)` and therefore could not satisfy the frame's
`read s' = word znew` premise.

## 3. Why the close did not happen

The carrier script was applied to `GOAL_3` (the 841-node conservation) after the store-frame
rewrite, but left it open; because the outer `TRY` swallows the failure, the exact failing step
inside the script is not yet named. The timebox ended before instrumenting that step. The two
store-frame premises (a)/(b) are also left by the current premise tactics (`VAL_BOUND`/`WORD_VAL`
were aimed at the `read M2` form, but `ASM_REWRITE_TAC` rewrites the goal to the `word_add` form);
their fixes are the one-liners named in §2.

No hypothesis was added; no mandatory obligation is wrapped in `TRY`; the goal count in the
committed harness is unchanged at 2.

## 4. Per-goal table (committed harness, verbatim)

| # | goal | `TSIZE` / `HYPS` | disposition |
|---|---|---|---|
| 0 | zero-trip outer body (`ensures`, deliberate `ALL_TAC`) | 1481 / 19 | open, unchanged |
| 1 | inner exit (`ensures`, pc+101 → pc+124) | 2150 / 23 | open, unchanged |

`PNEZERO_REMAINING=2`; `MANDATORY_CONSERVATION_REFUSED count=0`;
`HARNESS_FAIL_CLOSED remaining_goals=2`; `rc=2`.

## 5. Fail-closed

```
===MANDATORY_CONSERVATION_REFUSED count=0===
===HARNESS_FAIL_CLOSED remaining_goals=2===
===END===
```

The six new lemmas are proved but **not wired**; `git diff` for the tactic is empty. This is the
same fail-closed posture as XCII.398.

## 6. Verdict

No `CheckedVerdict`, no `hyp=0`, no `axiom_mask`: the madd theorem is **not** closed. Coverage
stays **255/898**; **256 is not claimed**. The exact residual is `CARRIER_C0` in
`GOAL_3` (`TSIZE=841`, `HYPS=305`) of `.bench/xcii399/try31/run.log`, with the two store-frame
premises (a)/(b) as above.
