# LIII — KF.00: fresh proof objects are 1.9–14× smaller and replay 2.6–20× faster

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `8f5d8d2`; tree clean. Work under `.bench/kf00/`; the IX.87 objects are
  byte-identical before and after (mtimes still Nov 26).
- **Inputs:** the **official solver-free answers** (`.bench/p0a/*.answer`, sha-identical to
  `xlviii-portable-axis-a.md`), recorded with the `.bench/hol-light-objects` kernel and finalised by
  the committed exporter.
- **Result:** the current generation's objects encode **1.80 M / 333 k / 273 k** reachable nodes against
  IX.87's 3.21 M / 4.22 M / 3.08 M, and replay in **1.064 / 0.257 / 0.218 s** against
  **2.753 / 4.364 / 4.445 s**. Every inference delta matches the strict solver-free total exactly.

## 1. Objects

| op | object bytes | IX.87 | ratio | recorded nodes | reachable nodes | IX.87 reachable | ratio | imports | inference delta |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| add | **33,757,584** | 64,895,202 | 0.5202 | 2,493,433 | **1,803,833** | 3,205,212 | 0.5628 | 605 | **3,043,006** |
| sub | **6,540,309** | 90,698,353 | 0.0721 | 866,277 | **332,609** | 4,215,004 | 0.0789 | 533 | **901,348** |
| neg | **5,401,044** | 62,436,134 | 0.0865 | 648,987 | **273,250** | 3,075,686 | 0.0888 | 534 | **726,212** |

The three inference deltas equal `lii-solver-free-assembly.md`'s strict totals
(`3,043,006 / 901,348 / 726,212`) to the digit. The object is therefore a faithful recording of the
proof those totals describe, not a differently-routed artefact.

## 2. Replay (`--replay frontier --budget 8000000`, two runs each)

| op | checker s (r1/r2) | IX.87 | ratio | peak RSS KB | IX.87 | ratio | peak live nodes | nodes/s |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| add | 1.064 / 1.053 | 2.753 / 2.863 | 0.387 | 64,204 | 108,704 | 0.591 | 3,049 | 1,695,332 |
| sub | 0.257 / 0.258 | 4.364 / 4.326 | 0.059 | 22,520 | 139,304 | 0.162 | 2,221 | 1,294,198 |
| neg | 0.218 / 0.217 | 4.445 / 4.452 | 0.049 | 20,148 | 102,776 | 0.196 | 1,645 | 1,253,440 |

Determinism: `statement_id`, `derivation_digest` and `node_count` are identical across both runs for
all three; `statement_digest` is identical to IX.87 (same theorem statements). `statement_id` differs
because it is theory-scoped and the store is smaller — checked by reading both theory files, not
assumed.

## 3. What this does and does not show

**It does show** that the arithmetic compiler's reduction is visible at the object and replay layers:
`sub` and `neg` objects are **7.2×** and **8.7×** smaller, and replay **17×** and **20×** faster on the
same checker. That is Axis B work showing up as Axis D cost — “construct less evidence” is also
“check less evidence”.

**It does not show** a faster checker. The derivations are different; almost all of the wall-clock
reduction is the smaller object. The per-node throughput is genuinely higher (1.63× / 1.34× / 1.80×),
which is consistent with smaller term/type tables and better locality, but that is a property of these
objects, not a general implementation win. `reported inferences/s` is provenance from the recording
session and must not be read as checker work.

**Soundness is unchanged and still open**: the native checker is not proved sound (`XVII.B5`, `G1–G3`),
and no independent checker comparison exists yet (`KF.01`).

## 4. Axis D position after KF.00

| milestone | status |
|---|---|
| KF.00 fresh objects exported and replayed | **done** (this receipt) |
| KF.01 same-derivation HOLTrace comparison | pending |
| KF.02 rule/allocation profile | pending |
| KF.03–KF.07 representation work | pending |
| KF.09 native soundness | open |

The IX.87 objects and their ~98 GB of raw streams are preserved, so compiler improvements and checker
improvements remain separable.

## 5. Verification performed by the orchestrator

```
ls -l .bench/kf00/objects/*.hlpo -> 33,757,584 / 6,540,309 / 5,401,044
ls -l .bench/ix87/objects/*.hlpo -> 64,895,202 / 90,698,353 / 62,436,134 (mtimes Nov 26)
arm_sub final.json -> node_count 332609, raw_nodes 866277, inference_delta 901348, imports 533
sub-run1.json      -> wall_ms 257, peak_rss_kb 22520, peak_live_nodes 2221, replay frontier
```

## 6. Not established

- No comparison against an independent checker. KF.01 is the first result that could support one.
- No claim that the checker is faster per node on a fixed workload: the only fixed-workload comparison
  run here is the *same* object replayed twice (determinism), not two checkers.
- The reduction is scoped to the three ARM p25519 solver-free derivations.
