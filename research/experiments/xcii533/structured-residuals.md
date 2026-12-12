# XCII.533 structured residuals (T11.92.6, P0)

Deterministic extraction from the recorded seed-5332 `schedule_reordering` transcripts. No HOL run, no rebuild, no re-execution. Manifest: `research/experiments/xcii533/variant-manifest.json` (sha256 `2205894fb38fe836590f899933bb4aede88f73b40fadb7738b13f70e1b50e6a7`).

Rows: 50 total, 25 checked, 25 failed. Every failed row has a structured record below; none was dropped.

## Summary by obligation class

| obligation | failures |
| --- | ---: |
| `Exit` | 25 |
| **all** | **25** |

## Summary by failing tactic

| failing tactic (exception payload) | failures |
| --- | ---: |
| `dest_eq` | 13 |
| `hd` | 12 |
| **all** | **25** |

### Obligation × tactic

| obligation / tactic | failures |
| --- | ---: |
| `Exit` / `dest_eq` | 13 |
| `Exit` / `hd` | 12 |

## Earliest divergence

Each failure is paired with a successful schedule row that has the identical answer digest (all 25 have one). The table records the first non-CPU-line divergence and the proof obligation it falls in.

| fail idx | exception | pair idx | answer digest match | first unreached marker | earliest divergent obligation | divergence line (fail/ok) |
| ---: | --- | ---: | :---: | --- | --- | --- |
| 0 | `dest_eq` | 1 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 2 | `hd` | 1 | yes | `TT_START` | `Exit` | 22039 / 22039 |
| 6 | `hd` | 5 | yes | `TT_START` | `Exit` | 22039 / 22039 |
| 9 | `dest_eq` | 8 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 10 | `dest_eq` | 11 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 21 | `hd` | 20 | yes | `TT_START` | `Exit` | 22037 / 22037 |
| 22 | `dest_eq` | 13 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 23 | `dest_eq` | 13 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 24 | `hd` | 13 | yes | `TT_START` | `Exit` | 22039 / 22039 |
| 25 | `dest_eq` | 13 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 26 | `dest_eq` | 13 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 27 | `dest_eq` | 13 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 28 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039 / 22039 |
| 29 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039 / 22039 |
| 30 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039 / 22039 |
| 31 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039 / 22039 |
| 32 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039 / 22039 |
| 33 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039 / 22039 |
| 37 | `dest_eq` | 36 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 38 | `dest_eq` | 36 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 39 | `dest_eq` | 40 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 42 | `dest_eq` | 41 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 43 | `dest_eq` | 41 | yes | `TT_START` | `Exit` | 22031 / 22031 |
| 44 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039 / 22039 |
| 45 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039 / 22039 |

## Per-failure records

| idx | object sha256 | answer sha256 | failing tactic | obligation | step | transcript sha256 |
| ---: | --- | --- | --- | --- | --- | --- |
| 0 | `35b7a6f11320` | `ac6c4c0ed89f` | `dest_eq` | `Exit` | `s3` | `b15af001878d` |
| 2 | `bace43e42598` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `8127954dc60e` |
| 6 | `779de6f0c90f` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `171f7f91d4fb` |
| 9 | `88b5970966ce` | `ac6c4c0ed89f` | `dest_eq` | `Exit` | `s3` | `5bb17a8d5b72` |
| 10 | `3a59e42063bb` | `ac6c4c0ed89f` | `dest_eq` | `Exit` | `s3` | `5d9b38abfa60` |
| 21 | `1d8d8125cfae` | `7139899c1639` | `hd` | `Exit` | `s2` | `dc0bf0756a42` |
| 22 | `879ce01f0f07` | `ac6c4c0ed89f` | `dest_eq` | `Exit` | `s3` | `94d2a90957f6` |
| 23 | `2835c1756828` | `ac6c4c0ed89f` | `dest_eq` | `Exit` | `s3` | `710daf9832fe` |
| 24 | `b515e3ca253a` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `8bc19cc0cb36` |
| 25 | `dfe929d06d57` | `ac6c4c0ed89f` | `dest_eq` | `Exit` | `s3` | `e77ab64307bf` |
| 26 | `ac6e28e39d78` | `ac6c4c0ed89f` | `dest_eq` | `Exit` | `s3` | `031073164827` |
| 27 | `e721df1244ae` | `ac6c4c0ed89f` | `dest_eq` | `Exit` | `s3` | `dd99bf046c71` |
| 28 | `2dc5f9317f96` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `0908c87c2bef` |
| 29 | `262ddf62ac34` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `af1d2903f61c` |
| 30 | `f45cf97f0f4a` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `f1881d43ddab` |
| 31 | `7c7552bff6e1` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `9812420b27a8` |
| 32 | `580023020580` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `0da69fc4a21f` |
| 33 | `b3b099b0a75b` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `971777fdb79f` |
| 37 | `61a7df219713` | `0d4fe663c902` | `dest_eq` | `Exit` | `s3` | `09bd7794320f` |
| 38 | `46f83549d3ff` | `0d4fe663c902` | `dest_eq` | `Exit` | `s3` | `f730a7958702` |
| 39 | `1f93fda498a6` | `0d4fe663c902` | `dest_eq` | `Exit` | `s3` | `ea8c6b9fc4a0` |
| 42 | `0ebc02cd822c` | `ac6c4c0ed89f` | `dest_eq` | `Exit` | `s3` | `467c9bb62161` |
| 43 | `8bcd703ae53d` | `ac6c4c0ed89f` | `dest_eq` | `Exit` | `s3` | `611397e3e45f` |
| 44 | `982ab11471de` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `9c4064527267` |
| 45 | `fd062bb04be0` | `ac6c4c0ed89f` | `hd` | `Exit` | `s3` | `25bc990b8401` |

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
