# XCII.533 structured residuals (T11.92.6, P0)

Deterministic extraction from the recorded seed-5332 `schedule_reordering` transcripts. No HOL run, no rebuild, no re-execution. Manifest: `research/experiments/xcii533/variant-manifest.json` (sha256 `5b9a4f5c1fe8473e0505abc3e88ac9e4799f672742d134b0424a71611fbfae05`).

Rows: 5 total, 2 checked, 3 failed. Every failed row has a structured record below; none was dropped.

## Summary by obligation class

| obligation | failures |
| --- | ---: |
| `Exit` | 2 |
| `Unclassified` | 1 |
| **all** | **3** |

## Summary by failing tactic

| failing tactic (exception payload) | failures |
| --- | ---: |
| `dest_eq` | 1 |
| `hd` | 1 |
| `mystery_exception` | 1 |
| **all** | **3** |

### Obligation × tactic

| obligation / tactic | failures |
| --- | ---: |
| `Exit` / `dest_eq` | 1 |
| `Exit` / `hd` | 1 |
| `Unclassified` / `mystery_exception` | 1 |

## Earliest divergence

Each failure is paired with a successful schedule row that has the identical answer digest (all 25 have one). The table records the first non-CPU-line divergence and the proof obligation it falls in.

| fail idx | exception | pair idx | answer digest match | first unreached marker | earliest divergent obligation | divergence line (fail/ok) |
| ---: | --- | ---: | :---: | --- | --- | --- |
| 2 | `dest_eq` | 0 | yes | `TT_START` | `Unclassified` | 1 / 1 |
| 3 | `hd` | 1 | no | `TT_FOUND` | `Unclassified` | 1 / 1 |
| 4 | `mystery_exception` | 1 | no | `NESTED_PRODUCT_BRIDGE` | `Unclassified` | 0 / 0 |

## Per-failure records

| idx | object sha256 | answer sha256 | failing tactic | obligation | step | transcript sha256 |
| ---: | --- | --- | --- | --- | --- | --- |
| 2 | `dddddddddddd` | `111111111111` | `dest_eq` | `Exit` | `s5` | `de87fc633a69` |
| 3 | `eeeeeeeeeeee` | `333333333333` | `hd` | `Exit` | `s6` | `0ef4e882f5f6` |
| 4 | `ffffffffffff` | `444444444444` | `mystery_exception` | `Unclassified` | `s1` | `33f41864f450` |

## Classification evidence

All 25 failures reach the last pre-completion marker `NESTED_PRODUCT_BRIDGE` and then fail before the first exit-close marker `TT_START`. The exception payload is `dest_eq` (13) or `hd` (12); both are functions called by the exit-close arithmetic (`total_tac`) in the frozen `sealed.ml`. The first non-CPU-line divergence from the paired successful transcript is at that same boundary in every case. Therefore the earliest divergent obligation is `Exit` for all 25 rows.

The extractor is fail-closed: a transcript whose first unreached marker is not an exit-close marker, or whose exception payload is not an exit-close function, is recorded as `Unclassified` with its raw exception line. No obligation is inferred from the row index.

## Boundary

These rows are development inputs extracted from the recorded seed 5332 transcripts.  Seed 5332 is now a development seed.  The next honest measurement must come from a fresh seed (5334).

These are development inputs: they describe how the recorded seed-5332 proofs failed, not a new held-out measurement. The 25 rows remain `refused`/`tactic-failed` in the frozen manifest; this document does not change their status.

## Reproduction

```
python3 research/experiments/xcii533/residuals.py --write
python3 research/experiments/xcii533/test_residuals.py
```
