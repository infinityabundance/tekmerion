# XCII.695 — Montgomery constructor memory optimisation

Deterministic report from the native `experiment_xcii695_optimisation` tool.
The tracked generator variant `--variant opt` applies generic phase-local
proof-state pruning; the committed base answers remain unchanged.

## Optimisation applied (`--variant opt`)

- lazy boundary/complement/word-bitval scan for every width (previously n=9 only);
- compute `split_ths` immediately after round construction so heavy round records die after the top-carry loop;
- keep only integer counts for `cell_derived`, `pins`, `bnds`, `comps`, `wvbs`, `top_zeros` instead of retaining theorem lists for the unused `base_derived`;
- use `POP_ASSUM_LIST` instead of `ASSUM_LIST` so the goal assumption list is emptied before `derive_tac`;
- force `Gc.full_major ()` after the dead-list phase and after the top-carry loop.

## Before / after kernel checks

| n | historical baseline kB | opt kB | Δ vs historical | fresh committed-lib baseline kB | Δ vs fresh | opt verdict | answer sha256 (12) |
|---:|---:|---:|---:|---:|---:|---|---|
| 4 | 330,388 | 350,876 | +20,488 kB (+6.20%) | 361,844 | -10,968 kB (-3.03%) | CheckedVerdict (hyp=0, frees=0) | `d4cebb083ed4` |
| 5 | 513,564 | 465,024 | -48,540 kB (-9.45%) | 509,376 | -44,352 kB (-8.71%) | CheckedVerdict (hyp=0, frees=0) | `c74f2027d737` |
| 6 | 832,748 | 706,480 | -126,268 kB (-15.16%) | — | — | CheckedVerdict (hyp=0, frees=0) | `ebb98a6d6754` |

Width-5 instrumented profile comparison (both fresh, committed helper library):

- peak RSS: 509,376 kB -> 464,172 kB (-45,204 kB, -8.87%)
- top_heap_words: 63,385,083 -> 57,638,395 words

Selected width-5 phase probes (`live_words`):

| phase | base live | opt live | Δ live | base VmHWM kB | opt VmHWM kB |
|---|---:|---:|---:|---:|---:|
| tactic_entry | — | 26,887,040 | — | — | 360,588 |
| derive_start | 52,831,083 | 51,669,729 | -1,161,354 | 458,112 | 464,172 |
| after_nths | 52,846,304 | — | — | 458,176 | — |
| after_splits | 53,241,583 | 52,064,206 | -1,177,377 | 458,176 | 464,172 |
| after_cells | 53,367,852 | 52,174,741 | -1,193,111 | 458,176 | 464,172 |
| after_pins | 53,494,221 | 52,288,302 | -1,205,919 | 458,176 | 464,172 |
| after_lows | 53,519,467 | 52,313,819 | -1,205,648 | 458,176 | 464,172 |
| after_bnds | 53,630,959 | 24,711,077 | -28,919,882 | 458,176 | 464,172 |
| before_rounds | 54,811,023 | 25,876,090 | -28,934,933 | 465,504 | 464,172 |
| after_round_data | 54,811,023 | 25,876,090 | -28,934,933 | 465,504 | 464,172 |
| after_rounds | 58,718,673 | 24,731,528 | -33,987,145 | 508,192 | 464,172 |
| after_pcells | 58,437,131 | 25,108,108 | -33,329,023 | 509,088 | 464,172 |
| after_rows | 57,203,908 | 25,731,260 | -31,472,648 | 509,088 | 464,172 |
| after_prod | 58,289,155 | 27,321,943 | -30,967,212 | 509,088 | 464,172 |
| after_final_prove | 56,451,181 | 28,626,700 | -27,824,481 | 509,088 | 464,172 |
| correction_done | 55,507,746 | 29,148,845 | -26,358,901 | 509,088 | 464,172 |

## Variant answer bytes (tracked generator, deterministic)

| n | opt bytes | opt sha256 | opt_profile sha256 |
|---:|---:|---|---|
| 4 | 54762 | `d4cebb083ed461ad92a4ac3a6f8db3e0299ce4a33e57f1811dbaf184739927ce` | `9dfe0f01075a5c8a41ff7e6829dd3befdabe2c45f8723e12ececdf0ee9bdf49e` |
| 5 | 56964 | `c74f2027d73743989513207c8dfc1d28617637416b387d44fbbe49030aa3021f` | `a671592be94be4df3200dcfccf6350892aa6647a75e7ac128c5861afd4d5947b` |
| 6 | 59095 | `ebb98a6d67543286abc875f810d2e8e2442bb4bd9fd6c95c595667ab70d0d2af` | `6582c09f80c5f79ddf6100829591a942a740d12d61e642753b024fe850a03509` |

## Verdict lines (verbatim)

- `opt_n4` (`.bench/xcii695/opt_n4.run.out`):

```text
cap.sh: group=4072132 rc=0 sampled_group_peak_rss_kb=350876 max_process_vmhwm_kb=350876 elapsed_s=649.701
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT conclusion_sha256=30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb answer_sha256=d4cebb083ed461ad92a4ac3a6f8db3e0299ce4a33e57f1811dbaf184739927ce object_sha256=81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

- `opt_n5` (`.bench/xcii695/opt_n5.run.out`):

```text
cap.sh: group=4084442 rc=0 sampled_group_peak_rss_kb=465024 max_process_vmhwm_kb=465024 elapsed_s=660.293
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N5_CORRECT conclusion_sha256=86ad5159cb0a62f1d6b3c0253715eb34cec88eb469f5e27dbd0d573ce9c9bd58 answer_sha256=c74f2027d73743989513207c8dfc1d28617637416b387d44fbbe49030aa3021f object_sha256=5d996ebed31ce045308b2ec21f217d2324fc5a23c5197d4dd09542b944659699 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n5.BIGNUM_MONTMUL_DEV_N5_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

- `opt_n6` (`.bench/xcii695/opt_n6.run.out`):

```text
cap.sh: group=4059036 rc=0 sampled_group_peak_rss_kb=706480 max_process_vmhwm_kb=706480 elapsed_s=694.705
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N6_CORRECT conclusion_sha256=dd4f99797e2fe3f3dc9de84c7da6850232291755c9a2992710cca3cb1d2a8e6e answer_sha256=ebb98a6d67543286abc875f810d2e8e2442bb4bd9fd6c95c595667ab70d0d2af object_sha256=4337f75c6610a25a76d2fcf4e0c7b80dee9d3ef3375a9cbea567ea1c142bb0f1 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n6.BIGNUM_MONTMUL_DEV_N6_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

- `opt_profile_n5` (`.bench/xcii695/opt_profile_n5.run.out`):

```text
cap.sh: group=4046629 rc=0 sampled_group_peak_rss_kb=464172 max_process_vmhwm_kb=464172 elapsed_s=655.727
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N5_CORRECT conclusion_sha256=86ad5159cb0a62f1d6b3c0253715eb34cec88eb469f5e27dbd0d573ce9c9bd58 answer_sha256=a671592be94be4df3200dcfccf6350892aa6647a75e7ac128c5861afd4d5947b object_sha256=5d996ebed31ce045308b2ec21f217d2324fc5a23c5197d4dd09542b944659699 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n5.BIGNUM_MONTMUL_DEV_N5_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

## Sources and digests

| path | role | bytes | sha256 |
|---|---|---:|---|
| `research/receipts/xcii637-montmul-top-carry.md` | committed receipt xcii637 | 24527 | `1149904706b4d740fdca27b6d8fc540a30dfc3aa8f141f85418185f48e380757` |
| `research/receipts/xcii638-montmul-width9.md` | committed receipt xcii638 | 11529 | `8d4a8d434968cabc66be9bafd063bb85ad0948016f00d67c5cf241119894e3bf` |
| `src/bin/dev_corpus_mont_gen_tactics.rs` | tracked native constructor (opt/profile variants) | 333 | `a9b053dc3539f3b5490654b7911f744f63082609a0a14e950039aa3d90ea4c93` |
| `.bench/xcii695/opt/montmul_n4.tactic` | stored opt answer n=4 | 54762 | `d4cebb083ed461ad92a4ac3a6f8db3e0299ce4a33e57f1811dbaf184739927ce` |
| `.bench/xcii695/opt/montmul_n5.tactic` | stored opt answer n=5 | 56964 | `c74f2027d73743989513207c8dfc1d28617637416b387d44fbbe49030aa3021f` |
| `.bench/xcii695/opt/montmul_n6.tactic` | stored opt answer n=6 | 59095 | `ebb98a6d67543286abc875f810d2e8e2442bb4bd9fd6c95c595667ab70d0d2af` |
| `.bench/xcii695/profile_n4.run.out` | base_profile_n4 run log | 824617 | `63c0643bd9de4804d96450689455ba84daeb1ad0d5802be636d4943d9d5c2242` |
| `.bench/xcii695/profile_n5.run.out` | base_profile_n5 run log | 836493 | `df994dc32d979c790ca45c0f42cb48a0d06e4813b9a35b3dd7de376af1e399bf` |
| `.bench/xcii695/opt_profile_n5.run.out` | opt_profile_n5 run log | 836725 | `a757b1368e6504fa367eaf9d5c23213a92c6a0152c7b10322169f5459a2eb7c5` |
| `.bench/xcii695/opt_n4.run.out` | opt_n4 run log | 803628 | `df9baff75806cac97c4a405647abcc218818222a20767aa62bfc75005db07448` |
| `.bench/xcii695/opt_n5.run.out` | opt_n5 run log | 809750 | `600461639be8da306aefcc7f365038bdd220dccb8e90a9100113f7869cf430cf` |
| `.bench/xcii695/opt_n6.run.out` | opt_n6 run log | 816903 | `7199eb8daffbadc272d57f394431743e94cd62e199ac6d29babab96bc15582a3` |
| `.bench/xcii695/profile_n5.run.out` | profile_n5 diagnostic log | 836493 | `df994dc32d979c790ca45c0f42cb48a0d06e4813b9a35b3dd7de376af1e399bf` |
| `.bench/xcii695/diag_n5.run.out` | diag_n5 diagnostic log | 836774 | `f1c3f8c06c35e72b4eb28930fc941c09b08b01b176efe8731dfbd1dee085c814` |
| `.bench/xcii695/build_mont_help.out` | committed helper build/load-test log | 786075 | `eaa9fc8b969814353bb868c6af59a55e520438688e1b274efbb7e81be061bdb3` |

## Limits

- Kernel checks were run for the opt variant at widths 4, 5 and 6 only; widths 7, 8 and 9 were not run (no memory/time budget), so the width-9 3.27 GB point is not yet shown improved.
- Historical baseline peaks for widths 4..6 come from committed receipts XCII.637/XCII.638 (scratch helper build); the fresh committed-library baseline profile logs exist only for widths 4 and 5. Width 4 is near the ~350-362 MB helper-module load floor, so its delta is small and the historical 330,388 kB figure used an earlier scratch helper build.
- Instrumented `profile`/`opt_profile` logs add /proc polling and heap probes; peak differences between instrumented and unprofiled runs are a few MB (width 4: fresh base profile 361,844 kB vs unprofiled opt 350,876 kB).
- Each sealed capture spends ~623 s just evaluating the committed mont_help module (load-test peak 362,000 kB); the actual proof phase is ~25-70 s of the ~650-695 s elapsed time. Peak RSS still includes the helper-load major-heap high-water in both baseline and opt.
- The diagnostic at width 5 measured only 26,092 term nodes across the 397 hypothesis theorems, while live words jumped from 27.1M at tactic_entry to 51.4M at derive_start; the dominant retained proof state is therefore the outer symbolic-execution proof state/continuation and its goal/heap high-water, not the hypothesis equation terms themselves. The opt variant prunes what it can inside derive_tac and forces major collection at phase boundaries.
- The opt variant is a deterministic generator variant behind `--variant opt`; the committed base answers (widths 4..9, including the n=4 template) are unchanged and their sha256 tests still pass.
