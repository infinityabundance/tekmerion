# SUB.1b — direct-residue ceiling: 938,432 task-only (0.731× human)

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `248c202`
- **Status:** **ceiling probe, not a deliverable.** It replaces the generated post-simulation bridge
  with Harrison's hand-written arithmetic for this one function. It measures the upper bound of the
  direct-residue lever; the deliverable is a generic `CanonicalResidue` close.
- **Verdict:** the ceiling **builds, passes and is deterministic**: strict **2,435,029**, task-only
  **938,432**, ratio to human **0.7313×** (344,742 fewer), **−1,535,583** below the SUB.1 probe. The
  ≈0.96 M prediction is met with 22,654 to spare. A strong sub victory (< 1,000,000) is therefore a
  credible engineering target, not a hope.

## 1. What was substituted

Starting point: `.bench/xxxvi-sub1/sub.mod.answer` (SUB.1: simulation split at step 8,
`carry_s8 ⇔ m < n` proved and `SUBST_ALL_TAC`'d, bridge unchanged, 3,970,612).

The generated tail `BRIDGE_SUB_REF_ALG_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_25519`
was replaced by `tests/ix89/bodies/sub.tac` lines 63–101 with every `ix89_mark` stripped. That is the
human proof's own `TRANS_TAC EQ_TRANS` / `INT_REM_UNIQ` / `EQUAL_FROM_CONGRUENT_REAL` /
`REAL_INTEGER_TAC` block.

Diff against the generated answer: **one hunk** at line 7113, 1 deletion / 29 insertions. The
simulation line, the early-borrow block and the theorem header are byte-identical. **No adaptation was
needed beyond stripping marks**: the generated proof had already applied `ENSURES_FINAL_STATE_TAC`,
`BIGNUM_EXPAND_CONV` and `DISCARD_STATE_TAC "s17"` at its own marks, and `DESUM_RULE` collapsed the
generated **8**-equation accumulator subset even though the human proof supplies 12.

## 2. The goal at the bridge point (captured by an inference-neutral probe)

```
&(val sum_s11 +
  2 EXP 64 * val sum_s12 +
  2 EXP 128 * val sum_s13 +
  2 EXP 192 * val (word_and sum_s14 (word 9223372036854775807))) =
(&m - &n) rem &p_25519
```

with `m < p_25519`, `n < p_25519`, the carry/sum equations for steps 3,4,7,8,11,12,13,14
(`carry_s8` already rewritten to `m < n`) and the two digit expansions. This is exactly what the
human `TRANS_TAC` consumes — which is why the substitution is nearly mechanical.

## 3. Measured

| | SUB.1 | ceiling | Δ |
|---|---:|---:|---:|
| strict `STAMP_INFERENCES` | 3,970,612 | **2,435,029** | **−1,535,583** |
| task-only | 2,474,015 | **938,432** | **−1,535,583** |
| ratio to human (1,283,174) | 1.928× | **0.7313×** | −1.197× |
| post-simulation close + tail | — | 91,861 | — |

Three runs return **2,435,029** identically; `STATEMENT_OK task=arm.bignum_sub_p25519 aconv=1
hyps=0 axioms=3`; cap never fired (`sampled_group_peak_rss_kb` ≈ 1.9 GB).

The lever report on the ceiling artefact shows `liveness`, `supersede`, `frame` firing and reports
`aggregate cache`, `carry certificate`, `hoist` as **absent by construction** — the bridge those
levers instrument has been removed. The gate correctly fails them as `absent`; for a ceiling that is
the expected structural fact, and it is exactly why the general mechanism must declare a
`replaced-by-residue` reason rather than silently drop the levers.

## 4. What this establishes

1. The generated **simulation + early borrow** needs **no accumulator adaptation** to support a direct
   residue argument: the same goal and almost the same block work.
2. The target for the generic mechanism is now receipted: **~0.94–0.96 M** task-only, i.e. a strong
   victory, well below the 1,283,174 release gate.
3. The remaining work is precisely the generalisation: discover the constants and the residue from the
   machine semantics and emit the same argument as a `CanonicalResidue` certificate, rejecting shapes
   it cannot justify.

## 5. What it is not

- Not a general mechanism. It splices human-written arithmetic for one function.
- Not a claim for other tasks, other fields, or the 27-task corpus.
- Not a strict win (strict 2,435,029 still includes L7).
- The `SUB.0` structural bound is now resolved: the realised ceiling (1,535,583) sits inside the
  measured [449,653, 1,524,135] interval as an upper-end figure, because the structural region is
  actually removed rather than bypassed.

## 6. Integrity

- `.bench/dropin/arm/proofs/bignum_sub_p25519.ml` restored (sha256 `bc54029e…`).
- `framework_check.sh hashes` → `UPSTREAM_UNCHANGED 1`; `git status --short` empty.
- Scratch under `.bench/xxxvi-sub1b/` (including `RESULT.md`).

## 7. One-line verdict

```
SUB.1b CEILING (human arithmetic spliced, not a deliverable): strict 2,435,029, task-only 938,432, 0.7313x human (344,742 fewer), -1,535,583 vs SUB.1. Generated simulation + early borrow needs no accumulator adaptation. Generic CanonicalResidue target ~0.94-0.96M.
```

## 8. Correction appended 2026-11-28 (XXXV.0)

Two corrections, neither changing a measured number:

1. **§5's interval claim is withdrawn.** The `[449,653, 1,524,135]` figures in `xxxv-sub-breakdown.md`
   are **accounting scenarios built from measured components**, not rigorous bounds on achievable
   savings. The realised saving here, **1,535,583**, **exceeds the stated upper endpoint by 11,448**,
   so the interval was not a bound. It must not constrain the design.
2. **What 938,432 measures.** It is generated simulation + generated early borrow + **human-written**
   closing arithmetic. It is therefore the point where generated arithmetic **matches** Harrison's, not
   a point where the generator beats it. “Strong sub victory is reachable” means: *if* the generator
   matches the human arithmetic, the state engine delivers the win. The shipped generic close
   (`xxxvii-direct-residue.md`) is 12 inferences above this, so it is Harrison's arithmetic,
   parameterised. Arithmetic superiority is a separate, later result.
