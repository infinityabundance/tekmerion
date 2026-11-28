# SUB.0 — reconciled breakdown of `arm.bignum_sub_p25519`

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `fd99b3b`
- **Purpose:** locate the 1,358,763-inference matched-session gap before choosing a lever, by the same
  reconciled method that made `neg` winnable (`xxx-f-neg-unaccounted.md`).
- **Verdict:** the gap is **arithmetic, not state-engine**. Task-only 2,641,937 = arithmetic
  **2,044,366 (77.38 %)** + state-engine 583,423 (22.08 %) + preamble 14,148. The generated simulation
  is already **316,069 cheaper** than the human's; the arithmetic close, flattening and 24-leaf split
  are where the cost is.

## 1. Method and exactness

- Fresh `--mode phase` answer, byte-identical to the current plain answer (phase is neutral for sub at
  this HEAD; the old 4,712,887 phase artefact was stale from IX.104).
- `tests/ix89/instr_gen.pl` plus 23 identity `X:` markers; `tools/cap.sh 12G -- make -j1 -B`;
  one build, 29.0 s, cap did not fire
  (`sampled_group_peak_rss_kb=2112272`, `max_process_vmhwm_kb=1884728`).
- `STAMP_INF_BEFORE 67670291`, `STAMP_INF_AFTER 71808825`, **`STAMP_INFERENCES 4138534`**;
  `STATEMENT_OK task=arm.bignum_sub_p25519 aconv=1 hyps=0 axioms=3`.
- The partition asserts `sum(buckets) == 4,138,534` exactly.
- `git status --short` empty; artefacts under `.bench/xxxv-sub/` (git-ignored).

`lever_report.sh` on the phase artefact:

```
LEVER liveness fired=1 skipped=0 reasons=none
LEVER supersede fired=10 skipped=0 reasons=none
LEVER frame fired=17 skipped=0 reasons=none
LEVER aggregate cache fired=50 skipped=8 reasons=cache-miss
LEVER carry certificate fired=4 skipped=192 reasons=antecedent,antecedent-hoist,undetermined-relaxation
LEVER hoist fired=4 skipped=1 reasons=skip-carriers=2
LEVER selector fold fired=0 skipped=1 reasons=not-instrumented
LEVER_REPORT_OK
```

## 2. Reconciliation to 4,138,534

| # | bucket | inferences | share |
|---|---|---:|---:|
| 1 | support library (L7, matched) | **1,496,597** | 36.16 % |
| 2 | strict-prove / library-boundary preamble | 1,382 | 0.03 % |
| 3 | setup / init + digitise | 1,805 | 0.04 % |
| 4 | **simulation, 17 instructions** | **428,089** | 10.34 % |
| 5 | post-sim finalisation | **153,529** | 3.71 % |
| 5a | — `ENSURES_FINAL_STATE_TAC` | 153,057 | 3.70 % |
| 6 | bridge reference reduction | **28,958** | 0.70 % |
| 7 | bridge preamble (canon/TO_WORD/NORM/split/zero-test) | **17,771** | 0.43 % |
| 8 | aggregate construction (8 real builds) | **75,352** | 1.82 % |
| — | aggregate cache hits (50) | **0** | 0.00 % |
| 9 | aggregate facts (hoist/pre-replay) | **87,188** | 2.11 % |
| 10 | carry certificate (LRAT replay) | **44,053** | 1.06 % |
| 11 | branch setup (algebra preamble + split to first leaf) | **327,572** | 7.91 % |
| 12 | per-leaf flattening / oracle input | **460,360** | 11.12 % |
| 13 | per-leaf antecedent assembly | **165,824** | 4.01 % |
| 14 | per-leaf close | **832,726** | 20.12 % |
| 15 | inter-branch gaps | 4,562 | 0.11 % |
| 16 | tail | 12,766 | 0.31 % |
| | **total** | **4,138,534** | 100 % |

Sum asserted. The aggregate cache saved an **estimated 470,950** (50 hits × the measured mean build
cost 9,419); that is a counterfactual ceiling, not a measurement.

Simulation per instruction totals **428,089**: accumulators (8 steps) 216,385, plain (9) 211,704.

## 3. Task-only, ranked

`4,138,534 − 1,496,597 = 2,641,937` (confirmed in-session: `MATCHED_TASK 2641937`).

| rank | bucket | inf | share of task-only |
|---:|---|---:|---:|
| 1 | per-leaf close | 832,726 | **31.52 %** |
| 2 | per-leaf flattening / oracle input | 460,360 | **17.43 %** |
| 3 | simulation | 428,089 | **16.20 %** |
| 4 | branch setup | 327,572 | **12.40 %** |
| 5 | per-leaf antecedent assembly | 165,824 | **6.28 %** |
| 6 | post-sim finalisation | 153,529 | **5.81 %** |
| | six-bucket subtotal | **2,368,100** | **89.64 %** |

Classification: **arithmetic 2,044,366 (77.38 %)**, state-engine 583,423 (22.08 %), once-only
preamble 14,148 (0.54 %).

## 4. The branch structure (measured, not hypothesised)

4 `bridge:algebra` groups → **24 oracle leaves, distributed 8/8/4/4**. The residual grid is the
top-bit mask case (12/12) and the final `carry_s7` case (12/12). The hypothesised
`3 × 4 × 2 = 24` grid is not what the artefact shows; the measured structure is
4 wrapper subgoals × (8, 8, 4, 4) leaves.

Per-leaf totals range 22,339–200,847. **Six heavy closes = 799,679 (96.0 % of the close bucket)**:

| leaf | close route | close inf | leaf total |
|---:|---|---:|---:|
| 7 | full `INT_ARITH` | 168,868 | 198,304 |
| 15 | slim `INT_ARITH` | 100,882 | 129,866 |
| 16 | slim `INT_ARITH` | 101,905 | 130,889 |
| 17 | full `INT_ARITH` | 176,144 | 197,753 |
| 18 | full `INT_ARITH` | 179,238 | 200,847 |
| 22 | slim `INT_ARITH` | 72,642 | 93,799 |

Close-bucket composition: order-refutation 12 leaves = 656; Farkas 4 = 26,892; linear certificate 2 =
5,499; slim `INT_ARITH` 3 = 275,429; full `INT_ARITH` 3 = 524,250.

## 5. Where the 1,358,763 sits

The generated simulation is **316,069 cheaper** than the human's (428,089 vs 744,158). The non-simulation
overhead is **+1,674,832**, so the net gap is 1,674,832 − 316,069 = **1,358,763**.

| bucket | inf | kind |
|---|---:|---|
| per-leaf close | 832,726 | arithmetic |
| flattening / oracle input | 460,360 | arithmetic |
| branch setup | 327,572 | arithmetic / once-only |
| antecedent assembly | 165,824 | arithmetic |
| aggregate facts + construction + certificate | 206,593 | arithmetic |
| reference reduction + wrapper | 46,729 | arithmetic |
| **arithmetic subtotal** | **2,044,366** | **77.38 %** |
| simulation + finalisation + setup | 583,423 | state-engine (simulation already cheaper) |

## 6. What the early borrow characterisation can bound

Harrison proves `carry_s8 <=> m < n` after the first eight instructions and substitutes it
(`tests/ix89/bodies/sub.tac`); his proof has no reference/aggregate/bridge path. His non-simulation
arithmetic + bookkeeping is **532,997** (293,773 borrow characterisation + 90,227 final arithmetic +
148,997 other); his simulation is 744,158.

- The generated general reference/aggregate/branch region is **2,057,132** (49.7 % of strict).
- The structural buckets with **no counterpart in the human proof** — reference reduction 28,958 +
  wrapper 17,771 + aggregate construction 75,352 + branch setup 327,572 — total **449,653**, a firm
  measured lower bound on what early characterisation removes outright.
- Replacing the whole region with human-like arithmetic would avoid at most
  **2,057,132 − 532,997 = 1,524,135**.
- The gap **1,358,763** lies inside **[449,653, 1,524,135]**.

So the data justify the lever but do **not** alone prove sufficiency: the six heavy closes (799,679)
must also collapse toward the human's 90,227 final arithmetic. This is a structural bound, not an
ablation.

## 7. Recommendation

**Single highest-value lever: early borrow characterisation.** Prove `carry_s8 <=> m < n` from the
accumulator equations after step 8, `SUBST_ALL_TAC`, and drive the residue to the human-style direct
`INT_REM_UNIQ` / congruence argument instead of `SUB_REF_VAL_WORD` + aggregates + 24 leaves.
Measured ceiling **2,057,132**; bounded realisable range **449,653–1,524,135**; the gap is inside it.
Implement as a general `BorrowCharacterisation` IR operation for pseudo-Mersenne `p = 2^k − δ`, not as
a transcription.

## 8. One-line verdict

```
SUB 4,138,534 exact; task-only 2,641,937 = arithmetic 2,044,366 (close 832,726, flatten 460,360, setup 327,572, antecedent 165,824) + state 583,423. 24 leaves (8/8/4/4); six heavy closes 799,679. Gap 1,358,763 sits inside the early-borrow lever's measured bound [449,653, 1,524,135]; simulation is already 316,069 cheaper than the human's.
```

## 9. Correction appended 2026-11-28 (XXXV.0)

The `[449,653, 1,524,135]` figures in §6/§7 are **accounting scenarios from measured components**, not
rigorous bounds on achievable savings, and the word “bound” is withdrawn. The realised saving in
`xxxvi-sub1b-ceiling.md` is **1,535,583**, which exceeds the stated upper endpoint by **11,448** — so the
interval did not bound the achievable saving. It is useful for budgeting, not for constraining the
design.
