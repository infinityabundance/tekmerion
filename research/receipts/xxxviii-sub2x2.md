# XXXVIII — sub 2×2 and the per-call cost of Harrison's arithmetic

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `2166517`
- **Purpose:** complete the controlled 2×2 for subtraction (`SUB.1c`) and measure the per-call cost of
  the human arithmetic (`XXXV.3`), so the next certificates have pre-registered targets.
- **Verdict:** on the **same** Tekmerion engine the generated sub proof is **53,088 cheaper**
  (938,444 vs 991,532, 0.946459×, 5.35 %). The state engine improves the human body by 291,642
  (22.73 %). The generated arithmetic is therefore **ahead on this body**, not at parity — but the
  early-borrow characterisation is still the transplanted human method, so the margin is structural
  (a smaller accumulator set plus a direct residue), not a cheaper decision procedure. Replacing the
  decision procedure is the next lever.

## 1. The completed sub 2×2 (task-only)

| proof body \ engine | original simulator | Tekmerion simulator |
|---|---:|---:|
| human (Harrison) | **1,283,174** (5×, IX.89) | **991,532** (this run, 5× identical) |
| generated | *unavailable on this route* | **938,444** (`MATCHED_RESULT … task=938444`) |

- **State engine on the human body:** 1,283,174 → 991,532 = **−291,642 (−22.73 %, 0.772718×)**.
- **Arithmetic parity (same engine):** generated **938,444 vs 991,532 → 53,088 fewer (0.946459×,
  −5.35 %)**.
- The `TEKMERION_LIVE` traces of the two same-engine runs are **byte-identical**, with identical total
  `assume_cost` **91,935**; the 53,088 is downstream of the step engine, in the early-borrow + residue
  arithmetic and the accumulator subset the split retains.
- Fourth cell: the only generated/original evidence is the pre-XXXVII A/B pair
  (`backend=upstream 3,236,579` / `backend=tekmerion 3,095,849`), on a different close (aggregate
  path). As with `add`, no mixed-basis number is merged.

Named comparisons: **vs pinned upstream proof** 938,444 / 1,283,174 = **0.731346× (−26.87 %)**;
**vs human proof on the same engine** 938,444 / 991,532 = **0.946459× (−5.35 %)**.

### Honest reading

The generated body is cheaper on the same engine, but the borrow characterisation is the human's own
`FLAG_FROM_CARRY_LT` + `DECARRY_RULE` + `BOUNDER_TAC` applied to a **smaller accumulator set** (the
simulation is split at step 8), and the residue close is the human's `INT_REM_UNIQ` argument
parameterised. So this is **structural** arithmetic superiority on this body, not yet a cheaper
decision procedure. The README sentence “the sub margin is the state engine plus arithmetic at
parity” is therefore too pessimistic and has been corrected; the stronger claim must not be
overstated either.

## 2. Per-call cost of the human arithmetic (original engine, 1,283,174 verified)

Method: `run_human.sh phase sub`, `parse_human.awk`; the fresh `HPHASE` list is byte-identical to the
committed `ix89-human-phases.{md,json}`; `HUMAN_CORRECT_INF 1283174`.

### Borrow characterisation

| segment | inferences |
|---|---:|
| `C:flag` → `C:flag:pre` (`SUBGOAL_THEN` / `SUBST_ALL_TAC`) | 615 |
| `C:flag:pre` → `C:flag:BOUNDER_TAC` (`DECARRY` setup: expand/rewrite/`DECARRY_RULE`) | **241,546** |
| `C:flag:BOUNDER_TAC` → `C:flag:cont` (`BOUNDER_TAC`) | **51,612** |
| **whole characterisation** | **293,158** |

### Post-simulation arithmetic (`D` block)

| call | inferences |
|---|---:|
| `D:final:INT_ARITH_TAC` | 21,215 |
| `D:final:BOUNDER_TAC` | 24,687 |
| `D:final:NUM_REDUCE_CONV` (two calls) | 18 + 3,209 |
| `D:final:REAL_ARITH_TAC` | 7,963 |
| `D:final:REAL_INTEGER_TAC` | 33,135 |
| **`D` block total** | **90,227** |

`C + D = 384,000`. `BOUNDER_TAC` total 76,299 (51,612 in C + 24,687 in D).

### Pre-registered targets, re-based

The earlier `258,897` is the **generated** early-borrow bucket, not the human path; the human path is
**293,158 (+34,261)**. Against the human cost the 2×/5× targets are **< 146,579 / < 58,632**; against
the generated bucket they are **< 129,449 / < 51,779**. The stricter pair is the pre-registration for
the two-sided certificate.

The generated residue close + tail is **94,406** vs the human `D` block **90,227**: the close itself
is **+4,179**, so the whole-body gain comes from the characterisation and the split, not the final
close. `INT_ARITH_TAC` (21,215) + `REAL_INTEGER_TAC` (33,135) are the two largest replaceable calls.

## 3. What this changes

1. The README's “parity arithmetic” sentence is replaced by the measured same-engine result, with the
   structural caveat.
2. The next lever is the **two-sided borrow certificate**: prove `b = [M < N]` from the aggregate and
   range in the IX.99 style, targeting **< 129,449** (2×) and **< 51,779** (5×). That replaces the
   241,546-inference `DECARRY` setup, not the 51,612 `BOUNDER_TAC` alone.
3. After that, replace `INT_ARITH_TAC` and `REAL_INTEGER_TAC` one call at a time, measuring each.

## 4. Integrity

- `.bench/human-baseline/**` (3,033 files) sha256 manifests identical before/after;
  scratch proof restored (`d75a6697…`).
- `framework_check.sh hashes` → `UPSTREAM_UNCHANGED 1`; `git status --short` empty.
- Five builds, `tools/cap.sh 12G -- make -j1 -B`, one at a time, cap never fired, 68 GB available.
- Artefacts `.bench/xxxviii-sub2x2/`.

## 5. One-line verdict

```
SUB 2x2: human 1,283,174 (orig) / 991,532 (Tek); generated 938,444 (Tek). State engine on human -291,642 (-22.73%); same-engine generated -53,088 (0.946459x). Borrow char 293,158 = DECARRY 241,546 + BOUNDER 51,612; D block 90,227. Structural, not yet a cheaper decision procedure. Next: two-sided borrow certificate <129,449 (2x), stretch <51,779 (5x).
```
