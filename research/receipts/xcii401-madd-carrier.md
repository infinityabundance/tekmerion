# XCII.401 — the madd inner exit closes: the carrier premise that failed, its cause, and the goal count 2 → 1

**Status.** The **inner exit closes**. `tools/x86_madd_exit.capture.ml` now fails closed at **1**
goal (the zero-trip outer body), down from the baseline 2:
`MANDATORY_CONSERVATION_REFUSED count=0`, `HARNESS_FAIL_CLOSED remaining_goals=1`, `rc=2`.
Coverage stays **255/898**; **256 is not claimed** and no `CheckedVerdict` was produced: the
theorem as a whole is not closed, so the adjudication path was correctly **not** run.

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          88           1           0          34          37
```

37 GB available (≥ 3× the 12G cap). One HOL process at a time; stamped kernel
`.bench/hol-light-stamp3` reused (no rebuild); prelude `.bench/xcii34/gen`; `RUNTO=2400`; every
allocating step through `tools/cap.sh 12G`. The committed-harness run
(`.bench/xcii401/committed2`, `capture.ml` verified byte-identical to
`tools/x86_madd_exit.capture.ml` with `cmp`) prints:

```
cap.sh: group=3762539 rc=0 sampled_group_peak_rss_kb=145476 max_process_vmhwm_kb=145476
cap.sh: group=3762661 rc=0 sampled_group_peak_rss_kb=30100 max_process_vmhwm_kb=23660
cap.sh: group=3762699 rc=2 sampled_group_peak_rss_kb=445696 max_process_vmhwm_kb=445696
===MANDATORY_CONSERVATION_REFUSED count=0===
===HARNESS_FAIL_CLOSED remaining_goals=1===
===END===
```

Peak ≈ 446 MB, far under the 12G cap; **no cap fired**.

## 2. The named failing premise and its cause

The XCII.399 blocker was swallowed by the carrier `TRY`. Isolating it needed three fixes; the
first two are **not** inside a premise, they are the lemma application itself.

| # | first failure | class | cause (named, at the root) |
|---|---|---|---|
| 1 | `MATCH_MP_TAC` of `MADD_EXIT_STORE_CONSERVATION` — **no match**, before any premise is attempted (`.bench/xcii401/try2`–`try5`) | shape mismatch | the store-frame partition was applied with `ONCE_REWRITE_TAC[frame]`, which **pre-expanded the lemma's `ms` atom**: the goal carried `W*a5 + Rghost` where the lemma needs the single atom `ms = read (memory :> bytes (word z,8*p)) s7`. The frame must stay a hypothesis-free **premise**, not a rewrite. |
| 2 | same application, second cause (`.bench/xcii401/try5`, `DIFF FAFAFF GOAL:(+) LEM:(*)`) | shape mismatch | HOL's `+` parses **right**-associatively, so the lemma conclusion is `A + (ms + B3*Cc)`, while the chain's `REWRITE_TAC[ADD_ASSOC]` had left-associated the goal to `(A + ms) + B3*Cc`. Fixed with `CONV_TAC (REWRITE_CONV[GSYM ADD_ASSOC])` on both sides. |
| 3 | **premise 7** (`group 3`, store carry), `a4 + a13 = a5 + B*d1` | wrong state value / mis-instantiation | `a5` was instantiated to the **pre-store read** `val(read (z+8i) s2)`; the decoded `add %r13,(%rsi)` writes `val(word_add (read (z+8i) s1) (read R13 s0))`. With the wrong atom `MADD_STORE_CARRY`'s conclusion could not match (`MATCH_MP_TAC: No match`). |
| 4 | **premise 11** (`group 4`, pre-store partition), `mp = W*a4 + Rr` | missing rewrite | the goal is a **byte read**; `NSUM_DELETE`/`BIGNUM_FROM_MEMORY` apply to `bignum_from_memory`, so `GSYM BIGNUM_FROM_MEMORY_BYTES` must be applied first (the frame proof did this implicitly; as a standalone premise tactic it did not). |

Fixes 1 and 2 were applied by the model of `THEN`/`THENL` in the stamped kernel
(`tactics.ml`: `THEN` replicates over **all** goals, `THENL` must match the subgoal count), which is
why the old 12-item `THENL` inside `TRY` reported nothing: the failure aborted the sequence and the
`TRY` restored the 841-node goal.

Isolation method (committed as a throw-away scratch, not policy): a `portfolio` combinator in
`.bench/xcii401/try3`–`try6` runs each candidate tactic on one goal and prints
`PREM_CLOSED/PREM_LEFT/PREM_FAIL/PREM_OPEN` by name, so a `TRY` can no longer hide which premise
failed. `.bench/xcii401/try6/run.log` names all twelve premises; ten closed with the XCII.399
tactics, and the two above were the only failures.

## 3. The two one-liners (applied in the committed path)

Both store-frame premises are reached **after** `ASM_REWRITE_TAC` has rewritten
`read (z+8i) s2` to the post-store word, so they must name `word_add M1 a13`:

```
(* (i)  val(word_add M1 a13) < 2 EXP 64 *)
MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64]
  (ISPEC `(word_add (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)
                   (read R13 s0)):int64` VAL_BOUND))
(* (ii) word_add M1 a13 = word (val (word_add M1 a13)) *)
MATCH_ACCEPT_TAC (SYM (ISPEC `(word_add (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)
                                        (read R13 s0)):int64` WORD_VAL))
```

Both close in the kernel (`.bench/xcii401/try1/run.log`: the two frame goals disappear; goal count
4 → the carrier alone).

## 4. The twelve premises of `MADD_EXIT_STORE_CONSERVATION` (final, verbatim outcome)

| # | premise (group) | tactic | outcome |
|---|---|---|---|
| 0 | `B = 2 EXP 64` | `REFL_TAC` | closed |
| 1 | `B2 = B*B` | `2*64 = 64+64; EXP_ADD` | closed |
| 2 | `B3 = B2*B` | `3*64 = 2*64+64; EXP_ADD` | closed |
| 3 | accumulator `a13 + B a14 + B² a15 + B³ Cq = B h0 + l0 + P` (group 1) | `FIRST_X_ASSUM` + `SUB_0`,`GSYM ADD1` from PADOWN `Q` at `s0` | closed |
| 4 | `Cq = 0` (group 1) | `FIRST_X_ASSUM` accepting the derived `nsum c4 = 0` | closed |
| 5 | outer invariant `W(B h0+l0) + mp + B³ Cc = cc + Si` (group 2) | `FIRST_X_ASSUM` + `GSYM ADD1` | closed |
| 6 | pass split `Ss = Si + W P` (group 5) | `REFL_TAC` (after `NSUM_APPEND_ONE`) | closed |
| 7 | store carry `a4 + a13 = a5 + B d1` (group 3) | `MADD_STORE_CARRY`, `a5 = val(word_add M1 a13)` | closed (**fixed here**) |
| 8 | shift carry `a14 + d1 = a13b + B d2` (group 3) | `MADD_SHIFT_CARRY` | closed |
| 9 | no top carry `a15 + d2 = a14b` (group 3) | `MADD_EXIT_TOP_BOUND_X` + `MADD_EXIT_SUM_BOUND` + `MADD_SHIFT_NO_TOP` | closed |
| 10 | pre partition `mp = W a4 + Rr` (group 4) | `GSYM BIGNUM_FROM_MEMORY_BYTES`, `EQ_TRANS`, `NSUM_DELETE` | closed (**fixed here**) |
| 11 | post partition `ms = W a5 + Rr` (group 4) | `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` + four premises (val bound, word val, orthogonal reads, pre partition) | closed |

No hypothesis was added, no invariant was weakened, and no `TRY` was widened. The carrier `TRY`
remains; the goal count is **below** the baseline, so it is fail-closed on the residual only.

## 5. Per-goal table (committed harness, verbatim)

| # | goal | `TSIZE` / `HYPS` | disposition |
|---|---|---|---|
| 0 | zero-trip outer body (`ensures`, deliberate `ALL_TAC`) | 1481 / 19 | open, unchanged |

`PNEZERO_REMAINING=1`; `MANDATORY_CONSERVATION_REFUSED count=0`;
`HARNESS_FAIL_CLOSED remaining_goals=1`; `rc=2`.

The inner exit is closed: `GOAL_1` (2150/23 in the baseline) and the three goals the corrected
`(3.4b)` produced (`val` bound 73/305, `word(val)` 89/305, `CARRIER_C0` 841/305) are all gone.

## 6. Residual (exact)

`GOAL_0`, `TSIZE=1481`, `HYPS=19`, the **zero-trip** `ensures` (`N_i = MIN(i+1)m - ((i+1)-n) = 0`):
the inner loop is skipped, so the pass contribution `P = 0` and `Cq = a15 = 0`; the epilogue still
stores. `CONSERV_ZERO` (proved, `hyps=0`) is the intended carrier. Not attempted in this timebox;
the goal is unchanged from the XCII.399 baseline (byte-identical text, 1481/19).

Because the theorem does not close, the adjudication path (object
`.bench/s2n-bignum/x86/generic/bignum_madd.o`, frozen statement, adjudicator) was **not** run and
no `CheckedVerdict`/`hyp=0`/`axiom_mask` exists for this target. **256 is not claimed.**

## 7. Commits

See `git log` on `staging` for this receipt's commits:
`T11.65.6l: madd inner exit closes (premise causes named)` and the receipt/TODO commit.
