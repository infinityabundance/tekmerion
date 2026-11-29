# LV — the folded additive residue close works: task-only 764,059 (0.4134× human)

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `61952c8`; tree clean. All builds under `.bench/p5/`; no tracked file
  changed. The exact patched block is preserved as `research/receipts/lv-add-residue-block.ml`.
- **Result:** the additive close, folded explicitly, **builds and statement-checks** at
  **task-only 764,059** — against 1,844,583 before, and 385,941 inside the pre-registered
  ≤ 1,150,000 target. This is a **probe on one answer**, not yet a shipped route.

## 1. The measurement

| quantity | baseline (solver-free assembly) | folded | delta |
|---|---:|---:|---:|
| **task-only (`MATCHED_TASK`)** | 1,844,583 | **764,059** | **−1,080,524 (−58.58 %)** |
| strict total (`STAMP_INFERENCES`) | 3,043,006 | **2,151,670** | **−891,336 (−29.29 %)** |
| support library (`MATCHED_L7`) | 1,198,423 | 1,387,611 | +189,188 (the new lemmas) |
| conservative task + new lemmas | — | **953,247** | — |

`STATEMENT_OK task=arm.bignum_add_p25519 aconv=1 hyps=0 axioms=3`. `MATCHED_L7 + MATCHED_TASK =
MATCHED_TOTAL = STAMP_INFERENCES` exactly. The baseline scratch proof is **byte-identical** to the
p0a solver-free proof (`sha256 7acdb167…`), so the comparison is against the official assembly, not a
different route.

Ratios: **0.4134×** the human proof (1,848,494), **0.4845×** the human proof on the Tekmerion engine
(1,576,920), **0.5157× / 0.6045×** on the conservative task + new-lemma number. Strict total is
1.1640× the human original — so the strict claim is *not* a win; the task-only and task+lemma claims are.

## 2. Pre-registered milestones

| milestone | target | result |
|---|---|---|
| functional feasibility | exact theorem via folded certificates | **met** (`STATEMENT_OK`) |
| no regression | ≤ 1,844,583 | **met** (764,059) |
| equal-backend victory | ≤ 1,576,919 | **met** |
| strong intermediate | ≤ 1,500,000 | **met** |
| original objective | ≤ 1,150,000 | **met, by 385,941** |

The original target is unchanged; the intermediates supplement it.

## 3. The construction that worked

1. Fold the add chain with `CARRY_CHAIN_ADD_STEP` / `CARRY_CHAIN_ADD_BASE` to
   `M + N = S + 2^256·c8`.
2. Fold the correction chain with the constant vector `[19;0;0;2^63] = 2^256 − p` to
   `S + (2^256 − p) = T + 2^256·c13`.
3. `ADD_TOP_FLAG_NONE` gives `¬c8`; the corrected flag relation gives `c13 ⇔ p ≤ S`; the selector
   `if ¬c13 then S-words else T-words` is `S MOD p`.
4. Close with `MOD_LT` / `MOD_SUB_ONE` on the compact terms instead of one `ARITH_TAC` at 256-bit
   constants. That is the change that fixes P4's `solve_goal: Too deep`.

`ADD_FLAG_ARITH` is proved in the block but the fold realises the flag relation with an equivalent
two-case `SUBST_ALL_TAC` argument; `ADD_TOP_FLAG_NONE` is invoked directly. This deviation is recorded
rather than glossed.

## 4. What this corrects

- P4's conclusion that the arithmetic harness cannot carry this close is **overturned for the folded
  construction**. It remains true for the unfolded `ARITH_TAC`-on-raw-chain route.
- The L7 increase (+189,188) is the new lemmas, exactly like the borrow certificate's four lemmas. The
  conservative task + lemma figure is reported next to the headline for that reason.

## 5. Not yet done (and required before any release claim)

1. **Ship it**: move the lemmas and `ADD_RESIDUE_FOLD` into `tools/bridge.ml`, add a gated
   `BRIDGE_ADD_RESIDUE_ALG_TAC`, re-record the answer fixtures (a `bridge.ml` edit moves all 27), and
   measure the shipped route. The probe edits only the assembled scratch `.ml`.
2. **Repeat the measurement** (one run here). The project's standard is three plain runs plus a phase
   run with identical counts.
3. **Generalise**: the same fold may reduce `sub` and `neg`; those are separate experiments.
4. **Do not quote 764,059 as released.** It is a probe on `arm.bignum_add_p25519`, solver-free assembly,
   in-sample, and the route is not in the tree.

## 6. Verification performed by the orchestrator

```
grep MATCHED_ .bench/p5/matched/p5_folded_add.correct
  -> MATCHED_L7 1387611 / MATCHED_TASK 764059 / MATCHED_TOTAL 2151670
grep STAMP_INFERENCES .bench/p5/fold2.correct                     -> 2151670
grep STATEMENT_OK .bench/p5/matched/p5_folded_add.correct         -> aconv=1 hyps=0 axioms=3
diff .bench/p5/assembled_pristine.ml .bench/p0a/work/arm_add_p25519.strict.proof.ml -> identical
```

## 7. Not established

- No shipped code, no fixture re-record, no phase run, no wall-clock claim.
- One run, one task, one width.
- The strict total is still above the human original; only task-only and task+lemma beat it.
