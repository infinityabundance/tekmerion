# XXXIV.3 — the controlled 2×2: the win is state-engine-dominant

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `f861b7d`
- **Question:** separate the two contributions. The 0.3.0 victory compared a generated proof on
  Tekmerion's state engine with a human proof on the original engine. Fill the missing cell: the
  **human proof on Tekmerion's engine**.
- **Pre-registered prediction:** the human proof on the Tekmerion simulator would fall **below
  688,058**, because the state-engine gain belongs to the step tactic and applies to any body; if so,
  the win is state-engine-dominant and the generated arithmetic still trails.
- **Verdict: prediction confirmed.** Human `neg` on the Tekmerion engine is **562,053**, which is
  **126,005 fewer** than the generated proof on the same engine. The published matched-session win is
  a **whole-system, state-engine-dominant** win; the generated arithmetic is not yet cheaper than
  Harrison's.

## 1. The completed 2×2 (`arm/neg_p25519`, task-only inferences)

| proof body \ engine | original simulator | Tekmerion simulator |
|---|---:|---:|
| human (Harrison) | **721,473** (5×, re-measured) | **562,053** (this run, 5× identical) |
| generated | **740,458** (A/B) | **688,058** (`MATCHED_TASK`) |

Both rows are the task theorem counted alone; the support-library load is outside the stamp.

- **Arithmetic parity (human-Tek vs generated-Tek):** **688,058 vs 562,053** → generated costs
  **126,005 more (1.22419×)**.
- **State engine (human-original vs human-Tek):** 721,473 → 562,053 → **159,420 fewer (0.77904×,
  −22.10 %)**.
- The engine helps the human body 22.10 % and the generated body 7.08 % (721,473−688,058 ⇒
  740,458−688,058 is the cross-engine figure; the generated body's own engine gain is 52,400).

## 2. Where the arithmetic gap sits

The `TEKMERION_LIVE` traces on the two bodies drop **identical key sets at every step**, and the
total `assume_cost` differs by only **348** (4 steps × 87). The simulation does essentially the same
work on both. The gap is therefore **downstream of simulation** — the bridge/arithmetic close:
**≈125,657** of the 126,005. That is the target for the Arithmetic Structure Compiler.

## 3. `add` (secondary cell; basis stated)

| proof body \ engine | original simulator | Tekmerion simulator |
|---|---:|---:|
| human | **1,848,494** (5×) | **1,576,920** (this run, 5× identical) |
| generated | 2,259,518 (A/B `backend=upstream`; different basis) | **1,844,583** (`MATCHED_TASK`) |

- State engine on the human proof: **−271,574 (−14.69 %)**.
- Arithmetic parity on the same engine: generated **+267,663 (1.16973×)**.

The `add` generated/original-engine A/B figures (2,259,518 / 2,117,452) sit on a different basis from
`MATCHED_TASK 1,844,583` by the documented add aggregate-cache charge (272,869); the comparison above
already gives the generated side that cache advantage, so the conclusion is unaffected. The clean
four-cell table for `add` needs a fresh generated/original run on the matched basis; it is not
claimed here.

## 4. How it was run

- The Tekmerion simulation tactic was extracted **byte-for-byte** from the measured generated answer
  (`.bench/ix89/gen/arm_neg_p25519.plain.answer`, lines 6411–7088; the add and neg blocks have
  identical `sha256 14069ab8…`), wrapped as one top-level value (mechanical only), and inserted into
  the pristine `.bench/human-baseline/arm/proofs/bignum_<op>_p25519.ml`.
- Exactly one body substitution: `ARM_ACCSTEPS_TAC` → `TEKMERION_ARM_ACCSTEPS_TAC` (asserted; the
  rest of the proof is byte-identical to the pristine file).
- Instrumented with `tests/ix89/instr_human.pl plain` and built with the same opam/make invocation as
  `run_human.sh`: `tools/cap.sh 12G -- make -j1 -B`, one at a time.
- Five runs each: `neg` **562,053 ×5** (wall 76.6–77.1 s; HOL `Running time: 25 s`), `add`
  **1,576,920 ×5** (wall 73.2–73.7 s; 24–25 s). All rc=0; liveness available and firing; no
  `TEKMERION_LIVENESS_UNAVAILABLE`.

## 5. Integrity

- The scratch proof files were restored (`bignum_neg_p25519.ml` `338ad4b0…`, `bignum_add_p25519.ml`
  `27b5e3f1…`), identical to `.bench/human-baseline`.
- `.bench/human-baseline/**` (3,033 files) `sha256sum` manifests before/after are **identical**.
- `tests/ix89/framework_check.sh hashes` → `UPSTREAM_UNCHANGED 1`.
- Printed theorem blocks identical to the IX.89 plain baselines except `Running time:`.
- `git status --short` empty; nothing committed by the run.

## 6. What this changes

1. The 0.3.0 claim stays exactly as scoped — a matched-session win against the **pinned upstream
   proof** — but the attribution is now measured: it is a **whole-system** win carried by the state
   engine, not an arithmetic-compiler win.
2. **Arithmetic parity is the next real target.** On a matched engine the generated proof pays
   **+126,005 (neg)** and **+267,663 (add)** more than Harrison's close. That is the Arithmetic
   Structure Compiler's problem: canonical rows, certificates, selector folding, and the subtraction
   certificate.
3. The same state-engine work, applied upstream, would improve the human proofs too. That is a
   legitimate contribution, but it must not be counted as an arithmetic result.

## 7. One-line verdict

```
2x2 neg: human 721,473 (orig) / 562,053 (Tek); generated 740,458 (orig) / 688,058 (Tek). State engine on human -159,420 (-22.10%); arithmetic parity generated +126,005 (1.224x). add: human 1,848,494 / 1,576,920; generated/Tek 1,844,583 => +267,663 (1.170x). The win is state-engine-dominant; arithmetic parity is next.
```
