# XCII.695 — Montgomery proof-construction scaling curve

Task **T11.109.8**, receipt **XCII.695**.  Deterministic output of
the native `experiment_xcii695_scaling` tool from committed receipts,
stored run logs and the tracked constructor.  No coverage, synthesis or
official-evaluator claim is made.

## Per-width measurements and constructor sizes

| n | verdict | cap | peak RSS (kB) | answer sha256 (12) | answer bytes | tactic lines | p block B | digit B | prod B | pins | rounds | cells | derived terms |
|---:|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 4 | CheckedVerdict | 3G | 330,388 | `47158978e8d4` | 54416 | 1081 | 820 | 591 | 1299 | 4 | 4 | 16 | 67 |
| 5 | CheckedVerdict | 3G | 513,564 | `29f9cefe0ef3` | 56618 | 1093 | 1122 | 706 | 1869 | 5 | 5 | 25 | 94 |
| 6 | CheckedVerdict | 3G | 832,748 | `a3952b4b15f8` | 58749 | 1104 | 1462 | 840 | 2570 | 6 | 6 | 36 | 125 |
| 7 | CheckedVerdict | 3G | 1,325,380 | `82e00d007e64` | 61130 | 1115 | 1840 | 993 | 3402 | 7 | 7 | 49 | 160 |
| 8 | CheckedVerdict | 3G | 2,067,204 | `4fb57ed21f67` | 63761 | 1126 | 2258 | 1165 | 4365 | 8 | 8 | 64 | 199 |
| 9 | CheckedVerdict | 6G | 3,274,308 | `801fb26c31fe` | 66809 | 1140 | 2714 | 1357 | 5461 | 9 | 9 | 81 | 242 |

Block sizes are the UTF-8 byte lengths of the constructor's generated
`power_block(n)`, `digit_block(n)` and `prod_block(n)` strings; the
line-count and sha256 details are in `scaling.json`.  `pins` = number
of `pin_specs` terms (= n), `rounds` = number of Montgomery reduction
rounds (= n), `cells` = n^2 product cells, `derived terms` =
2n^2 + 9n - 1 (matches the stored `DERIVED_TOTAL` marker at every
closed width).

## Empirical scaling fits (log-log least squares)

| series | width range | points | slope (exponent) | R^2 |
|---|---|---:|---:|---:|
| `rss_vs_n_widths_4_9` | 4..9 | 6 | 2.828396 | 0.986621 |
| `rss_vs_n_widths_4_8` | 4..8 | 5 | 2.651428 | 0.989521 |
| `rss_vs_n_widths_5_9` | 5..9 | 5 | 3.133269 | 0.994526 |
| `answer_bytes_vs_n_widths_4_9` | 4..9 | 6 | 0.248604 | 0.976878 |
| `tactic_lines_vs_n_widths_4_9` | 4..9 | 6 | 0.063959 | 0.982565 |
| `derived_terms_vs_n_widths_4_9` | 4..9 | 6 | 1.584022 | 0.999714 |
| `product_cells_vs_n_widths_4_9` | 4..9 | 6 | 2.000000 | 1.000000 |

Consecutive-width ratios and local exponents:

| step | RSS ratio | local exponent | answer bytes ratio |
|---|---:|---:|---:|
| 4 -> 5 | 1.554427 | 1.976785 | 1.040466 |
| 5 -> 6 | 1.621508 | 2.651121 | 1.037638 |
| 6 -> 7 | 1.591574 | 3.014735 | 1.040528 |
| 7 -> 8 | 1.559707 | 3.328788 | 1.043039 |
| 8 -> 9 | 1.583931 | 3.904718 | 1.047804 |

Peak RSS per derived term (kB/term):

| n | RSS kB / derived term |
|---:|---:|
| 4 | 4931.164179 |
| 5 | 5463.446809 |
| 6 | 6661.984000 |
| 7 | 8283.625000 |
| 8 | 10387.959799 |
| 9 | 13530.198347 |

## Failed width-9 3G runs

- xcii637 lazy-scan variant capped: `.bench/xcii637/recur_n9_full.run.out` (sha256 `cb8ec5573ba64f88e48f180a812d31197e45a0a33ad5e2d89a5f344d9743cad1`, 844148 B), cap line `cap.sh: group=3789816 rc=134 sampled_group_peak_rss_kb=2879128 max_process_vmhwm_kb=2879128`, markers `{"CELL_DERIVED": 162, "LOWS": 18, "PINS": 9, "POS": 467, "SPLITS": 81}`
- xcii637 original variant capped: `.bench/xcii637/recur_n9_full.capped.run.out` (sha256 `3686b9c817b86ded6bb458777ddad4369d5f9b42f516fc8b503b4b5e461e1691`, 843834 B), cap line `cap.sh: group=3770974 rc=134 sampled_group_peak_rss_kb=2879060 max_process_vmhwm_kb=2879060`, markers `{"CELL_DERIVED": 162, "LOWS": 18, "PINS": 9, "POS": 467, "SPLITS": 81}`

## Constructor generation time

Sizes above are deterministic.  Wall-clock generation timing is measured
separately because it is host-dependent:

```sh
cargo run --offline --quiet --bin experiment_xcii695_scaling -- --timing
```

The measured result is written to `constructor-timing.json`.

## Sources and digests

| path | role | bytes | sha256 |
|---|---|---:|---|
| `research/receipts/xcii637-montmul-top-carry.md` | committed receipt xcii637 | 24527 | `1149904706b4d740fdca27b6d8fc540a30dfc3aa8f141f85418185f48e380757` |
| `research/receipts/xcii638-montmul-width9.md` | committed receipt xcii638 | 11529 | `8d4a8d434968cabc66be9bafd063bb85ad0948016f00d67c5cf241119894e3bf` |
| `src/bin/dev_corpus_mont_gen_tactics.rs` | constructor input | 333 | `a9b053dc3539f3b5490654b7911f744f63082609a0a14e950039aa3d90ea4c93` |
| `src/tools/dev_corpus_generators.rs` | constructor input | 42667 | `1fc03b929df668386b58d858de2bff64835edc4532b8ca2a493f32f90e4e183b` |
| `research/dev-corpus/mont/montmul_n4_base.tactic` | constructor input | 54416 | `47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef` |
| `src/bin/dev_corpus_mont_gen_mont_help_widths.rs` | constructor input | 390 | `902a548d35c4254249817b5320dc67476b5efc1202427dea98cbc644c4c44254` |
| `research/dev-corpus/mont/mont_help_widths.ml` | constructor input | 70996 | `71d5f8d66ba0bf9723260186c1b6dc7a1d11f4926f605c485b7e22bff335f7ff` |
| `research/dev-corpus/mont/mont_help_extra.ml` | constructor input | 24788 | `14e0b02ef0edcf7f4e359bf4d0ad13173af64f4f1da46ffe65af40fb13d9eeff` |
| `src/bin/dev_corpus_mont.rs` | constructor input | 292 | `1c77851350fa212dcb879c586d015caaa0a4970b9f7936692d3576c80db6c1ea` |
| `.bench/xcii637/recur_n4_full.run.out` | stored run log n=4 | 802865 | `558d66b451674ee51fbba435a424c0fdb12c8ffbcb418eb4d7bbb30a0e1ef700` |
| `.bench/xcii637/recur_n5_full.run.out` | stored run log n=5 | 809653 | `1b07c042c8546e7f5741ac14f8c2e94e6bf26af692ead87fc8f7993e73839513` |
| `.bench/xcii637/recur_n6_full.run.out` | stored run log n=6 | 816840 | `4bdfba970a2d67d9c53e594785b8a58a82296d4b320ecc6b85c7f09552987b30` |
| `.bench/xcii637/recur_n7_full.run.out` | stored run log n=7 | 824977 | `289b597309dcddad717e52c625dac970ffac9bc19731ba7151e1ea5b3369a15f` |
| `.bench/xcii637/recur_n8_full.run.out` | stored run log n=8 | 834133 | `9813442a12aebce92382946a5c3398d51aa9d30bde02473f53b6ee1e9e9d2659` |
| `.bench/xcii638/recur_n9_full.run.out` | stored run log n=9 | 844792 | `ec34a636d7095fc8fa37b70a906101da1c5ad5c57570317dede68ff97e89519a` |
| `.bench/xcii637/recur_n9_full.run.out` | xcii637 lazy-scan variant capped | 844148 | `cb8ec5573ba64f88e48f180a812d31197e45a0a33ad5e2d89a5f344d9743cad1` |
| `.bench/xcii637/recur_n9_full.capped.run.out` | xcii637 original variant capped | 843834 | `3686b9c817b86ded6bb458777ddad4369d5f9b42f516fc8b503b4b5e461e1691` |

## Missing-data limits

- Only six widths (n=4..9) exist and each width has a single historical closed run; no repeats, variance, or confidence interval is available.
- Peak RSS is cap.sh sampled_group_peak_rss_kb (0.5 s sample) and equals max_process_vmhwm_kb in every stored log; the sample can miss a shorter peak.
- Widths 4..8 closed under the recorded 3G cap; width 9 closed only under the recorded 6G cap (its 3G run capped at rc=134, peak 2,879,128 kB), so the width-9 peak is measured under a different cap.
- Stored .bench run logs are git-ignored scratch; their paths and digests are recorded, and committed receipts XCII.637/XCII.638 supply the table values and cross-checks.
- Width-9 capped runs printed CELL_DERIVED, PINS, LOWS and then aborted before BNDS/TOP_SPLITS/ROUND_DERIVED/TOP_ZEROS/DERIVED_TOTAL/FINAL_HYPS; those fields are absent in the failed-run records.
- Historical logs contain no wall-clock timing and no phase-resolved memory profile; constructor generation timing is measured separately (constructor-timing.json) and is host-dependent.
- The fitted exponent is empirical over the synthetic constant family C = 2^32 + (2n+1) and widths 4..9 only; it is not a prediction for other widths, moduli, or assembly shapes.
