# LII — the solver-free assembly is much cheaper in strict accounting (the task is unchanged)

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `125248c`; tree clean. No tracked file changed; work under `.bench/p0a/`.
- **Question:** the P4 probe reported `3,043,006` for the add `--mode answer` build, 298,174 below the
  published 3,341,180. Is that real, and where is the difference?
- **Answer:** the total is real and reproducible, but **the whole difference is the library load**
  (`L7`), not the task. Matched-session task costs are **unchanged** at 1,844,583 / 683,597 / 688,058.
  The implied 1,546,409 was wrong.

## 1. Method

`tests/ix89/matched_session.sh` emits with `--mode phase`. A copy under `.bench/p0a/` takes a given
solver-free `--mode answer` artefact instead, and keeps everything else identical: the same
`library.ml` (prints `MATCHED_L7`), the same `library + task` session (`MATCHED_TASK`), the same
`tools/cap.sh 12G -- make -j1`, the same statement injection. The three fresh emits are **byte-identical
to the official portable answers** of `xlviii-portable-axis-a.md` (sha256 equal), so this is the
assembly the evaluator actually ran.

## 2. The measurement (statement-checked, ARM p25519, in-sample)

| op | assembly | `MATCHED_L7` | `MATCHED_TASK` | `MATCHED_TOTAL` | strict Δ vs phase |
|---|---|---:|---:|---:|---:|
| add | solver-free | **1,198,423** | **1,844,583** | **3,043,006** | **−298,174 (−8.92 %)** |
| add | phase | 1,496,597 | 1,844,583 | 3,341,180 | — |
| sub | solver-free | **217,751** | **683,597** | **901,348** | **−1,278,846 (−58.66 %)** |
| sub | phase | 1,496,597 | 683,597 | 2,180,194 | — |
| neg | solver-free | **38,154** | **688,058** | **726,212** | **−1,458,443 (−66.76 %)** |
| neg | phase | 1,496,597 | 688,058 | 2,184,655 | — |

All three: `STATEMENT_OK … aconv=1 hyps=0 axioms=3`, `MATCHED_L7 + MATCHED_TASK = MATCHED_TOTAL`
exactly, and `cap.sh rc=0` with peak RSS ≈1.8 GB.

## 3. Why it is a library effect, not a task effect

The pre-library session baseline is identical in both assemblies:

```
add: 68,845,330 − 1,198,423 = 67,646,907  = phase artefact STAMP_INF_BEFORE
sub: 67,888,042 −   217,751 = 67,670,291  = phase artefact STAMP_INF_BEFORE
neg: 67,687,467 −    38,154 = 67,649,313  = phase artefact STAMP_INF_BEFORE
```

The solver-free answer inlines only the reachable algebraic bridge phrases (236 / 269 / 237 phrases),
so it spends far fewer kernel inferences loading the support library. The task proof performs the same
inferences in both assemblies (`ΔTASK = 0` on all three).

## 4. Correction to the P4 probe

`li-add-residue-feasibility.md` §6 reported 3,043,006 and left open whether the task had fallen to
1,546,409. It has not: `3,043,006 − 1,198,423 = 1,844,583`, and the earlier subtraction assumed
`L7 = 1,496,597`. The total was right; the implied split was wrong. Nothing in §5–§6 of that receipt is
withdrawn except the possibility of a task saving.

## 5. What this changes, and what it does not

- **Strict (whole-system) accounting**: the official solver-free answers are materially cheaper than
  the phase-measured strict figures — `sub` and `neg` by ~59 % / ~67 %. This is the strict number the
  official artefact actually carries, and it is the correct one to quote for that artefact.
- **Matched-session (task-only) accounting**: **nothing changes**. The three headline task costs and
  their ratios stand exactly as published.
- **Equal-backend**: add remains **267,663 above** the human proof on the Tekmerion engine
  (1,844,583 vs 1,576,920). No new equal-backend victory.
- **Assembly label is now mandatory**: “strict 2,180,194” for sub is the *phase* assembly; “strict
  901,348” is the *solver-free* assembly. A figure must name its assembly, just as it names its
  accounting.

## 6. Verification performed by the orchestrator

```
git status --short  -> empty
add: MATCHED_L7 1198423 / MATCHED_TASK 1844583 / MATCHED_TOTAL 3043006 / STATEMENT_OK
sub: MATCHED_L7  217751 / MATCHED_TASK  683597 / MATCHED_TOTAL  901348 / STATEMENT_OK
neg: MATCHED_L7   38154 / MATCHED_TASK  688058 / MATCHED_TOTAL  726212 / STATEMENT_OK
```

## 7. Not established

- The 33 non-algebraic official answers still use the CSAT assembly; their strict costs are not
  re-measured here.
- Whether the solver-free assembly's reduced L7 also lowers *checking* cost is a `KF.00` question, not
  answered by inference counts.
- No timing comparison is offered: wall-clock was not measured under the repaired harness here.
