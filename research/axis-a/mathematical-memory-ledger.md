# Mathematical memory ledger (T11.123.2)

- schema: `tekmerion.mathematical-memory-ledger/v1`
- generated_by: `tools/memory_ledger.py`
- task: `T11.123.2`
- calibration: aggregate probe measurements only; no answer text, no protected proof paths

## Inputs

| path | sha256 | bytes | role |
|---|---|---:|---|
| `research/receipts/t11_123_1-measurements/dev_real_p384.json` | `2d2c3ae3fdf9062ce741215907524c19733f5a96091a276e56d27dfcd06e336d` | 1428623 | raw_measurement |
| `research/receipts/t11_123_1-measurements/dev_real_p384_memprof.json` | `543efc06a7355ff235e24c9c61d01c2bb552a02e155ff08a49cc32fe2604aed4` | 1054784 | raw_measurement |
| `research/receipts/t11_123_1-measurements/tomont_p384_full.json` | `5d1ddbf46f7eab542c8ad328574f6b19e555dd4e77718f270ed20597ae65269b` | 7262009 | raw_measurement |
| `research/receipts/t11_123_1-measurements/tomont_p384_trace_23g.json` | `10d29abaf846d4c47a49af66035273c552f72ad0157ec959753c97fe5ad00531` | 830205 | raw_measurement |
| `research/receipts/t11_123_1-measurements/tomont_p384_trace_4g.json` | `a1afaa3d1877d5f79da2cf3d44184c9ca74c2ad6df642afd4898e1e630a063c5` | 827331 | raw_measurement |

Lifecycle performance infrastructure: `research/axis-a/lifecycle-perf-receipt.json` schema=tekmerion.lifecycle-perf-receipt/v1 sha256=`2dc63fd4515ef853787a8272cab15d6ae63a3bb55eceb480ad3e4ba086babd67` (read-only reference)

## Workload peaks

| workload | task | markers | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | peak sharing | alloc (GiB) | hotspot |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| tomont_p384 | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | 1504 | 315.526 | 208.755 | 351.797 | 11723.391 | 2.174446 | 62.549 | one_arithmetic_call_allocates_gigabytes |
| tomont_p384_trace | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | 307 | 416.623 | - | 497.918 | 4096.000 | 3.666692 | 43.203 | one_arithmetic_call_allocates_gigabytes |
| tomont_p384_trace_23g | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | 308 | 20550.350 | - | 20855.332 | 23552.000 | 3.666692 | 134.620 | one_arithmetic_call_allocates_gigabytes |
| dev_real_p384 | `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` | 320 | 153.149 | 100.385 | 231.531 | 378.898 | 3.816796 | 21.584 | smooth_live_growth_from_retained_state |
| dev_real_p384_memprof | `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` | 320 | 452.596 | - | 648.188 | 679.984 | 3.816796 | 84.216 | mixed_or_insufficient_evidence |

## Phase accounting

### tomont_p384 (`arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 7 | 0.379592 | 8.254 | 168.378 | 49.123 | 168.378 | 49.132 | 230.711 | 262.070 | 407/601 | 1.506266 | 0.291742 |
| symbolic_simulation | 202 | 21.243426 | 5580.046 | 49.221 | 78.497 | 78.497 | 76.562 | 230.719 | 263.734 | 4820/26292 | 5.532828 | 1.594777 |
| post_simulation_finalisation | 4 | 0.470061 | 194.262 | 78.698 | 77.026 | 81.824 | 76.001 | 230.719 | 261.270 | 4870/25766 | 5.454797 | 0.97876 |
| bridge_arithmetic_normalisation | 1287 | 1120.710623 | 57768.964 | 77.163 | 213.121 | 315.526 | 208.755 | 351.750 | 389.516 | 17931/38990 | 5.594327 | 2.761941 |
| bridge_final_justification | 4 | 2.077599 | 391.305 | 213.960 | 211.011 | 213.960 | 208.272 | 351.797 | 388.539 | 12943/47458 | 3.666692 | 0.986218 |

### tomont_p384_trace (`arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 7 | 0.017729 | 8.238 | 166.437 | 167.338 | 167.338 | - | 230.305 | 259.801 | 407/601 | 1.506266 | 1.005415 |
| symbolic_simulation | 202 | 6.709473 | 5550.701 | 167.566 | 187.691 | 187.691 | - | 243.531 | 274.488 | 4820/26292 | 5.532828 | 1.120099 |
| post_simulation_finalisation | 4 | 0.207939 | 193.790 | 189.863 | 191.612 | 191.612 | - | 243.531 | 273.531 | 4870/25766 | 5.454797 | 1.009212 |
| bridge_arithmetic_normalisation | 1 | 0.0 | 0.000 | 192.476 | 192.476 | 192.476 | - | 243.531 | 273.387 | 4336/24257 | 5.594327 | 1.0 |
| bridge_final_justification | 93 | 1.912854 | 418.425 | 415.226 | 416.623 | 416.623 | - | 497.918 | 528.941 | 12943/47458 | 3.666692 | 1.003365 |

### tomont_p384_trace_23g (`arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 7 | 0.017969 | 8.238 | 170.352 | 168.477 | 170.352 | - | 230.996 | 259.352 | 407/601 | 1.506266 | 0.988995 |
| symbolic_simulation | 202 | 6.687623 | 5550.702 | 167.925 | 189.116 | 189.624 | - | 244.016 | 274.145 | 4820/26292 | 5.532828 | 1.12619 |
| post_simulation_finalisation | 4 | 0.218264 | 193.790 | 189.268 | 193.098 | 193.098 | - | 244.016 | 273.676 | 4870/25766 | 5.454797 | 1.020234 |
| bridge_arithmetic_normalisation | 1 | 0.0 | 0.000 | 193.700 | 193.700 | 193.700 | - | 244.016 | 273.406 | 4336/24257 | 5.594327 | 1.0 |
| bridge_final_justification | 94 | 46.648211 | 94029.671 | 406.424 | 20550.350 | 20550.350 | - | 20855.332 | 20924.660 | 12943/47458 | 3.666692 | 50.563861 |

### dev_real_p384 (`arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT`)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 7 | 0.375921 | 9.059 | 153.149 | 49.216 | 153.149 | 49.225 | 231.449 | 261.168 | 475/669 | 1.432548 | 0.321358 |
| symbolic_simulation | 225 | 27.797681 | 9105.570 | 49.322 | 99.304 | 99.304 | 94.913 | 231.457 | 264.344 | 5627/41254 | 8.191288 | 2.013388 |
| post_simulation_finalisation | 4 | 0.660761 | 616.343 | 99.490 | 95.266 | 113.912 | 94.187 | 231.457 | 262.562 | 5301/40110 | 7.888185 | 0.957538 |
| bridge_arithmetic_normalisation | 47 | 56.277362 | 2292.083 | 95.944 | 104.256 | 106.539 | 99.381 | 231.457 | 264.430 | 21132/51649 | 8.254082 | 1.086632 |
| bridge_final_justification | 36 | 37.618063 | 9310.302 | 104.301 | 99.408 | 113.370 | 100.385 | 231.531 | 264.574 | 42390/161794 | 3.818028 | 0.953093 |
| answer_end | 1 | 0.0 | 0.000 | 104.133 | 104.133 | 104.133 | 50.588 | 231.531 | 262.246 | 0/0 | 0.0 | 1.0 |

### dev_real_p384_memprof (`arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT`)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 7 | 0.023879 | 39.188 | 153.143 | 154.579 | 154.579 | - | 232.484 | 261.164 | 475/669 | 1.432548 | 1.009375 |
| symbolic_simulation | 225 | 16.42061 | 36355.614 | 155.273 | 270.750 | 294.483 | - | 347.684 | 377.332 | 5627/41254 | 8.191288 | 1.7437 |
| post_simulation_finalisation | 4 | 0.705323 | 2232.753 | 285.412 | 275.533 | 285.412 | - | 368.008 | 397.035 | 5301/40110 | 7.888185 | 0.965386 |
| bridge_arithmetic_normalisation | 47 | 38.518271 | 9522.065 | 274.073 | 336.965 | 344.563 | - | 444.879 | 474.359 | 21132/51649 | 8.254082 | 1.229471 |
| bridge_final_justification | 36 | 35.265521 | 35290.031 | 348.120 | 433.794 | 446.450 | - | 645.559 | 675.184 | 42390/161794 | 3.818028 | 1.246104 |
| answer_end | 1 | 0.0 | 0.000 | 452.596 | 452.596 | 452.596 | - | 648.188 | 677.941 | 0/0 | 0.0 | 1.0 |

## Hotspot and mechanism

### tomont_p384

- mechanism: **one_arithmetic_call_allocates_gigabytes**
- detail: Growth after the last marker (or between markers) is >= 1 GB in the bridge final-justification / arithmetic decision-procedure region; the trace markers localise it to prove(mk_imps ths goal, INT_ARITH_TAC) inside fwd_try_force_atom.
- last marker: `{'seq': 1504, 'label': 'bridge:solve_residual:1'}`
- max live jump: `{'seq': 1245, 'label': 'bridge:decoded:norm2', 'delta_bytes': 148967728}`
- max full-GC live jump: `{'seq': 733, 'label': 'bridge:decoded:norm1', 'delta_bytes': 40799416}`
- max allocation jump: `{'seq': 1245, 'label': 'bridge:decoded:norm2', 'delta_bytes': 10987483824}`
- max sharing-ratio jump: `{'seq': 1504, 'label': 'bridge:solve_residual:1', 'delta': 1.784764}`
- has force-atom prove marker: `False`
- RSS max bytes: `11840917504`; cgroup peak bytes: `12292866048`; oom_kill: `0`
- post-last-marker growth bytes: `11434565632`; tail slope MiB/s: `6.600145`
- trace tail labels: `['bridge:decoded:close', 'bridge:decoded:close', 'bridge:decoded:close', 'bridge:decoded:close', 'bridge:decoded:close', 'bridge:decoded:close', 'bridge:decoded:close', 'bridge:decoded:close', 'bridge:entry', 'bridge:atoms', 'bridge:propagated', 'bridge:solve_residual:1']`

### tomont_p384_trace

- mechanism: **one_arithmetic_call_allocates_gigabytes**
- detail: Growth after the last marker (or between markers) is >= 1 GB in the bridge final-justification / arithmetic decision-procedure region; the trace markers localise it to prove(mk_imps ths goal, INT_ARITH_TAC) inside fwd_try_force_atom.
- last marker: `{'seq': 307, 'label': 'bridge:force_atom:prove:entry:46'}`
- max live jump: `{'seq': 215, 'label': 'bridge:entry', 'delta_bytes': 233569672}`
- max full-GC live jump: `None`
- max allocation jump: `{'seq': 215, 'label': 'bridge:entry', 'delta_bytes': 39829184688}`
- max sharing-ratio jump: `{'seq': 215, 'label': 'bridge:entry', 'delta': -3.712399}`
- has force-atom prove marker: `True`
- RSS max bytes: `4294901760`; cgroup peak bytes: `4294967296`; oom_kill: `1`
- post-last-marker growth bytes: `3740266496`; tail slope MiB/s: `165.392797`
- trace tail labels: `['bridge:prove_bound:1:3:entry', 'bridge:prove_bound:1:3:exit', 'bridge:propagate:2:after', 'bridge:propagate:3:before', 'bridge:propagate:3:after', 'bridge:propagated', 'bridge:solve_residual:1', 'bridge:solve_residual:unit_elim_entry', 'bridge:solve_residual:unit_elim_done', 'bridge:solve_residual:bad_nonempty:75', 'bridge:solve_residual:force_atom:entry:127', 'bridge:force_atom:prove:entry:46']`

### tomont_p384_trace_23g

- mechanism: **one_arithmetic_call_allocates_gigabytes**
- detail: Growth after the last marker (or between markers) is >= 1 GB in the bridge final-justification / arithmetic decision-procedure region; the trace markers localise it to prove(mk_imps ths goal, INT_ARITH_TAC) inside fwd_try_force_atom.
- last marker: `{'seq': 308, 'label': 'bridge:force_atom:prove:entry:46'}`
- max live jump: `{'seq': 308, 'label': 'bridge:force_atom:prove:entry:46', 'delta_bytes': 21100829984}`
- max full-GC live jump: `None`
- max allocation jump: `{'seq': 308, 'label': 'bridge:force_atom:prove:entry:46', 'delta_bytes': 98158506096}`
- max sharing-ratio jump: `{'seq': 215, 'label': 'bridge:entry', 'delta': -3.712399}`
- has force-atom prove marker: `True`
- RSS max bytes: `24319205376`; cgroup peak bytes: `24696061952`; oom_kill: `3`
- post-last-marker growth bytes: `2378108928`; tail slope MiB/s: `351.103504`
- trace tail labels: `['bridge:prove_bound:1:3:exit', 'bridge:propagate:2:after', 'bridge:propagate:3:before', 'bridge:propagate:3:after', 'bridge:propagated', 'bridge:solve_residual:1', 'bridge:solve_residual:unit_elim_entry', 'bridge:solve_residual:unit_elim_done', 'bridge:solve_residual:bad_nonempty:75', 'bridge:solve_residual:force_atom:entry:127', 'bridge:force_atom:prove:entry:46', 'bridge:force_atom:prove:entry:46']`

### dev_real_p384

- mechanism: **smooth_live_growth_from_retained_state**
- detail: Full-GC live heap grows smoothly across instruction/tactic prefixes without a single gigabyte arithmetic call.
- last marker: `{'seq': 320, 'label': 'phase:answer_end'}`
- max live jump: `{'seq': 234, 'label': 'phase:07_rewrite', 'delta_bytes': 15122664}`
- max full-GC live jump: `{'seq': 260, 'label': 'bridge:decoded:norm1', 'delta_bytes': 1674056}`
- max allocation jump: `{'seq': 305, 'label': 'bridge:after_cert', 'delta_bytes': 1877187344}`
- max sharing-ratio jump: `{'seq': 248, 'label': 'bridge:decoded:norm_assum', 'delta': -2.326117}`
- has force-atom prove marker: `False`
- RSS max bytes: `354598912`; cgroup peak bytes: `397303808`; oom_kill: `0`
- post-last-marker growth bytes: `79613952`; tail slope MiB/s: `-1.196137`
- trace tail labels: `['bridge:entry', 'bridge:atoms', 'bridge:propagated', 'bridge:solve_residual:1', 'bridge:before_linear', 'bridge:combined', 'bridge:before_cert', 'bridge:after_cert', 'bridge:before_lt', 'bridge:after_lt', 'bridge:done', 'phase:answer_end']`

### dev_real_p384_memprof

- mechanism: **mixed_or_insufficient_evidence**
- detail: Measurements do not satisfy a single dominant mechanism threshold.
- last marker: `{'seq': 320, 'label': 'phase:answer_end'}`
- max live jump: `{'seq': 318, 'label': 'bridge:after_lt', 'delta_bytes': 80066304}`
- max full-GC live jump: `None`
- max allocation jump: `{'seq': 294, 'label': 'bridge:after_cert', 'delta_bytes': 6849802296}`
- max sharing-ratio jump: `{'seq': 248, 'label': 'bridge:decoded:norm_assum', 'delta': -2.326117}`
- has force-atom prove marker: `False`
- RSS max bytes: `710090752`; cgroup peak bytes: `713015296`; oom_kill: `0`
- post-last-marker growth bytes: `0`; tail slope MiB/s: `1.346978`
- trace tail labels: `['bridge:entry', 'bridge:atoms', 'bridge:propagated', 'bridge:solve_residual:1', 'bridge:before_linear', 'bridge:combined', 'bridge:before_cert', 'bridge:after_cert', 'bridge:before_lt', 'bridge:after_lt', 'bridge:done', 'phase:answer_end']`

## Object lifecycle summary

### tomont_p384

- tracked objects: 730; retained at end: 0; reclaimed before end: 730
- note: Object identity is (role, relationship index, structural term hash) from aggregate TEK_OBJ probes; no term text is recorded.  Lifecycle is inferred only for objects emitted by the bounded top-N object probe, not for every internal kernel/OCaml object.

| object_id | role | idx | creation seq | final-use seq | retained at end | peak unique bytes | peak tree bytes | peak depth | dependency edges |
|---|---|---:|---:|---:|---|---:|---:|---:|---:|
| `assumption:128:1db30205` | assumption | 128 | 349 | 1500 | False | 27024 | 53280 | 333 | 2186 |
| `goal:-1:1b29e41c` | goal | -1 | 217 | 1500 | False | 22512 | 25656 | 389 | 1068 |
| `goal:-1:14465ca2` | goal | -1 | 4 | 4 | False | 9336 | 9528 | 22 | 396 |
| `goal:-1:0e1a6955` | goal | -1 | 1 | 2 | False | 8568 | 8568 | 30 | 356 |
| `goal:-1:17345992` | goal | -1 | 3 | 3 | False | 8088 | 8280 | 22 | 344 |
| `goal:-1:06c562f8` | goal | -1 | 5 | 6 | False | 7728 | 8328 | 22 | 332 |
| `assumption:3:07261fd7` | assumption | 3 | 210 | 213 | False | 7392 | 18096 | 41 | 376 |
| `assumption:17:1e468c38` | assumption | 17 | 349 | 1500 | False | 7248 | 12384 | 75 | 514 |
| `assumption:35:1e468c38` | assumption | 35 | 349 | 1500 | False | 7248 | 12384 | 75 | 514 |
| `assumption:53:1e468c38` | assumption | 53 | 349 | 1500 | False | 7248 | 12384 | 75 | 514 |
| `assumption:71:1e468c38` | assumption | 71 | 349 | 1500 | False | 7248 | 12384 | 75 | 514 |
| `assumption:89:1e468c38` | assumption | 89 | 349 | 1500 | False | 7248 | 12384 | 75 | 514 |
### tomont_p384_trace

- tracked objects: 0; retained at end: 0; reclaimed before end: 0
- note: Object identity is (role, relationship index, structural term hash) from aggregate TEK_OBJ probes; no term text is recorded.  Lifecycle is inferred only for objects emitted by the bounded top-N object probe, not for every internal kernel/OCaml object.

| object_id | role | idx | creation seq | final-use seq | retained at end | peak unique bytes | peak tree bytes | peak depth | dependency edges |
|---|---|---:|---:|---:|---|---:|---:|---:|---:|
### tomont_p384_trace_23g

- tracked objects: 0; retained at end: 0; reclaimed before end: 0
- note: Object identity is (role, relationship index, structural term hash) from aggregate TEK_OBJ probes; no term text is recorded.  Lifecycle is inferred only for objects emitted by the bounded top-N object probe, not for every internal kernel/OCaml object.

| object_id | role | idx | creation seq | final-use seq | retained at end | peak unique bytes | peak tree bytes | peak depth | dependency edges |
|---|---|---:|---:|---:|---|---:|---:|---:|---:|
### dev_real_p384

- tracked objects: 1039; retained at end: 0; reclaimed before end: 1039
- note: Object identity is (role, relationship index, structural term hash) from aggregate TEK_OBJ probes; no term text is recorded.  Lifecycle is inferred only for objects emitted by the bounded top-N object probe, not for every internal kernel/OCaml object.

| object_id | role | idx | creation seq | final-use seq | retained at end | peak unique bytes | peak tree bytes | peak depth | dependency edges |
|---|---|---:|---:|---:|---|---:|---:|---:|---:|
| `assumption:183:1db30205` | assumption | 183 | 248 | 283 | False | 27024 | 53280 | 333 | 2186 |
| `goal:-1:2e53d1cd` | goal | -1 | 240 | 243 | False | 25032 | 32568 | 389 | 1198 |
| `goal:-1:2a794a16` | goal | -1 | 244 | 282 | False | 22512 | 25656 | 389 | 1068 |
| `goal:-1:2b08edd4` | goal | -1 | 245 | 281 | False | 22512 | 25656 | 389 | 1068 |
| `goal:-1:2bd75bf5` | goal | -1 | 247 | 283 | False | 22512 | 25656 | 389 | 1068 |
| `goal:-1:14465ca2` | goal | -1 | 4 | 4 | False | 10968 | 11160 | 37 | 464 |
| `goal:-1:0e1a6955` | goal | -1 | 1 | 2 | False | 10200 | 10200 | 45 | 424 |
| `assumption:2:2d3eccc8` | assumption | 2 | 233 | 236 | False | 10176 | 24432 | 55 | 508 |
| `goal:-1:17345992` | goal | -1 | 3 | 3 | False | 9720 | 9912 | 37 | 412 |
| `assumption:2:23fef52a` | assumption | 2 | 232 | 232 | False | 9648 | 22704 | 53 | 472 |
| `goal:-1:06c562f8` | goal | -1 | 5 | 6 | False | 9360 | 9960 | 36 | 400 |
| `assumption:2:0b1f002e` | assumption | 2 | 231 | 231 | False | 9120 | 20976 | 52 | 436 |
### dev_real_p384_memprof

- tracked objects: 0; retained at end: 0; reclaimed before end: 0
- note: Object identity is (role, relationship index, structural term hash) from aggregate TEK_OBJ probes; no term text is recorded.  Lifecycle is inferred only for objects emitted by the bounded top-N object probe, not for every internal kernel/OCaml object.

| object_id | role | idx | creation seq | final-use seq | retained at end | peak unique bytes | peak tree bytes | peak depth | dependency edges |
|---|---|---:|---:|---:|---|---:|---:|---:|---:|

## Amplification and memory per relationship

### tomont_p384

- allocation to peak live ratio: `306.820092`
- peak live to startup live ratio: `1.239798`
- peak unique term bytes: `430344`; peak tree bytes: `1138992`
- least sharing item: `{'seq': 1504, 'label': 'bridge:solve_residual:1', 'sharing_ratio': 3.666692, 'byte_sharing_ratio': 3.666692, 'max_term_depth': 389}`
- peak relationship marker: `{'seq': 1501, 'label': 'bridge:entry', 'phase': 'bridge_final_justification', 'asl_count': 0, 'live_bytes': 224352888, 'live_bytes_per_assumption': 224352888, 'term_unique_bytes_per_assumption': 309168, 'asl_tree_bytes_per_assumption': 0, 'tracked_unique_bytes_per_object': 0, 'largest_asl_term_unique_bytes': 0, 'thm_max_unique_bytes': 0}`
- max assumption-term unique bytes: `24648`; max theorem unique bytes: `27024`
- top live amplification boundaries: `[{'from_seq': 732, 'from_label': 'bridge:decoded:real2int', 'to_seq': 733, 'to_label': 'bridge:decoded:norm1', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 134514912, 'live_after_bytes': 281513232, 'representation_amplification': 2.092803, 'alloc_delta_bytes': 10843302872, 'sharing_ratio_delta': -0.418448, 'tree_bytes_before': 914544, 'tree_bytes_after': 875520, 'tree_amplification': 0.95733}, {'from_seq': 348, 'from_label': 'bridge:decoded:split', 'to_seq': 349, 'to_label': 'bridge:decoded:norm_assum', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 91582680, 'live_after_bytes': 188332600, 'representation_amplification': 2.056422, 'alloc_delta_bytes': 9344611704, 'sharing_ratio_delta': -1.207344, 'tree_bytes_before': 578472, 'tree_bytes_after': 852624, 'tree_amplification': 1.473924}, {'from_seq': 1244, 'from_label': 'bridge:decoded:bitvals2', 'to_seq': 1245, 'to_label': 'bridge:decoded:norm2', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 181885704, 'live_after_bytes': 330853432, 'representation_amplification': 1.819018, 'alloc_delta_bytes': 10987483824, 'sharing_ratio_delta': 0.008491, 'tree_bytes_before': 935760, 'tree_bytes_after': 875520, 'tree_amplification': 0.935625}, {'from_seq': 476, 'from_label': 'bridge:decoded:norm_assum', 'to_seq': 477, 'to_label': 'bridge:decoded:bitvals1', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 125324824, 'live_after_bytes': 189752712, 'representation_amplification': 1.514087, 'alloc_delta_bytes': 2136108952, 'sharing_ratio_delta': -0.087603, 'tree_bytes_before': 913368, 'tree_bytes_after': 852624, 'tree_amplification': 0.933494}, {'from_seq': 604, 'from_label': 'bridge:decoded:bitvals1', 'to_seq': 605, 'to_label': 'bridge:decoded:real2int', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 129754008, 'live_after_bytes': 191104168, 'representation_amplification': 1.472819, 'alloc_delta_bytes': 1595057736, 'sharing_ratio_delta': -0.101847, 'tree_bytes_before': 914544, 'tree_bytes_after': 852624, 'tree_amplification': 0.932294}, {'from_seq': 860, 'from_label': 'bridge:decoded:norm1', 'to_seq': 861, 'to_label': 'bridge:decoded:cmp_assum', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 177578144, 'live_after_bytes': 241336976, 'representation_amplification': 1.359047, 'alloc_delta_bytes': 2057644216, 'sharing_ratio_delta': 0.009537, 'tree_bytes_before': 935760, 'tree_bytes_after': 875520, 'tree_amplification': 0.935625}, {'from_seq': 220, 'from_label': 'bridge:decoded:flag', 'to_seq': 221, 'to_label': 'bridge:decoded:split', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 81239176, 'live_after_bytes': 105001488, 'representation_amplification': 1.292498, 'alloc_delta_bytes': 2128840960, 'sharing_ratio_delta': -0.262031, 'tree_bytes_before': 578808, 'tree_bytes_after': 540816, 'tree_amplification': 0.934362}, {'from_seq': 988, 'from_label': 'bridge:decoded:cmp_assum', 'to_seq': 989, 'to_label': 'bridge:decoded:cmp_goal', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 181841304, 'live_after_bytes': 212188888, 'representation_amplification': 1.16689, 'alloc_delta_bytes': 152882352, 'sharing_ratio_delta': 0.009537, 'tree_bytes_before': 935760, 'tree_bytes_after': 875520, 'tree_amplification': 0.935625}]`

### tomont_p384_trace

- allocation to peak live ratio: `106.187037`
- peak live to startup live ratio: `2.503192`
- peak unique term bytes: `310632`; peak tree bytes: `1138992`
- least sharing item: `{'seq': 302, 'label': 'bridge:solve_residual:1', 'sharing_ratio': 3.666692, 'byte_sharing_ratio': 3.666692, 'max_term_depth': 389}`
- peak relationship marker: `{'seq': 304, 'label': 'bridge:solve_residual:unit_elim_done', 'phase': 'bridge_final_justification', 'asl_count': 0, 'live_bytes': 436860480, 'live_bytes_per_assumption': 436860480, 'term_unique_bytes_per_assumption': 0, 'asl_tree_bytes_per_assumption': 0, 'tracked_unique_bytes_per_object': 0, 'largest_asl_term_unique_bytes': 0, 'thm_max_unique_bytes': 0}`
- max assumption-term unique bytes: `7392`; max theorem unique bytes: `7392`
- top live amplification boundaries: `[{'from_seq': 214, 'from_label': 'phase:10_bridge', 'to_seq': 215, 'to_label': 'bridge:entry', 'phase': 'bridge_final_justification', 'live_before_bytes': 201825896, 'live_after_bytes': 435395568, 'representation_amplification': 2.157283, 'alloc_delta_bytes': 39829184688, 'sharing_ratio_delta': -3.712399, 'tree_bytes_before': 582168, 'tree_bytes_after': 581832, 'tree_amplification': 0.999423}, {'from_seq': 198, 'from_label': 'sim_step:190:1', 'to_seq': 199, 'to_label': 'sim_step:191:0', 'phase': 'symbolic_simulation', 'live_before_bytes': 175290576, 'live_after_bytes': 177638368, 'representation_amplification': 1.013394, 'alloc_delta_bytes': 47192232, 'sharing_ratio_delta': 0.122043, 'tree_bytes_before': 573168, 'tree_bytes_after': 597312, 'tree_amplification': 1.042124}, {'from_seq': 204, 'from_label': 'sim_step:196:1', 'to_seq': 205, 'to_label': 'sim_step:197:1', 'phase': 'symbolic_simulation', 'live_before_bytes': 187361984, 'live_after_bytes': 189667664, 'representation_amplification': 1.012306, 'alloc_delta_bytes': 46735304, 'sharing_ratio_delta': -0.277531, 'tree_bytes_before': 631008, 'tree_bytes_after': 601248, 'tree_amplification': 0.952837}, {'from_seq': 175, 'from_label': 'sim_step:167:1', 'to_seq': 176, 'to_label': 'sim_step:168:1', 'phase': 'symbolic_simulation', 'live_before_bytes': 182529272, 'live_after_bytes': 184748456, 'representation_amplification': 1.012158, 'alloc_delta_bytes': 44215544, 'sharing_ratio_delta': 0.006986, 'tree_bytes_before': 520944, 'tree_bytes_after': 524256, 'tree_amplification': 1.006358}, {'from_seq': 200, 'from_label': 'sim_step:192:1', 'to_seq': 201, 'to_label': 'sim_step:193:0', 'phase': 'symbolic_simulation', 'live_before_bytes': 179352496, 'live_after_bytes': 181531848, 'representation_amplification': 1.012151, 'alloc_delta_bytes': 49566544, 'sharing_ratio_delta': 0.121679, 'tree_bytes_before': 580176, 'tree_bytes_after': 606768, 'tree_amplification': 1.045834}, {'from_seq': 203, 'from_label': 'sim_step:195:1', 'to_seq': 204, 'to_label': 'sim_step:196:1', 'phase': 'symbolic_simulation', 'live_before_bytes': 185119216, 'live_after_bytes': 187361984, 'representation_amplification': 1.012115, 'alloc_delta_bytes': 51824016, 'sharing_ratio_delta': 0.245946, 'tree_bytes_before': 590016, 'tree_bytes_after': 631008, 'tree_amplification': 1.069476}, {'from_seq': 205, 'from_label': 'sim_step:197:1', 'to_seq': 206, 'to_label': 'sim_step:198:1', 'phase': 'symbolic_simulation', 'live_before_bytes': 189667664, 'live_after_bytes': 191946408, 'representation_amplification': 1.012014, 'alloc_delta_bytes': 46764288, 'sharing_ratio_delta': 0.005772, 'tree_bytes_before': 601248, 'tree_bytes_after': 604560, 'tree_amplification': 1.005509}, {'from_seq': 163, 'from_label': 'sim_step:155:1', 'to_seq': 164, 'to_label': 'sim_step:156:1', 'phase': 'symbolic_simulation', 'live_before_bytes': 163894176, 'live_after_bytes': 165833728, 'representation_amplification': 1.011834, 'alloc_delta_bytes': 52831096, 'sharing_ratio_delta': -0.013574, 'tree_bytes_before': 481056, 'tree_bytes_after': 481584, 'tree_amplification': 1.001098}]`

### tomont_p384_trace_23g

- allocation to peak live ratio: `6.707972`
- peak live to startup live ratio: `120.634877`
- peak unique term bytes: `310632`; peak tree bytes: `1138992`
- least sharing item: `{'seq': 302, 'label': 'bridge:solve_residual:1', 'sharing_ratio': 3.666692, 'byte_sharing_ratio': 3.666692, 'max_term_depth': 389}`
- peak relationship marker: `{'seq': 308, 'label': 'bridge:force_atom:prove:entry:46', 'phase': 'bridge_final_justification', 'asl_count': 0, 'live_bytes': 21548603688, 'live_bytes_per_assumption': 21548603688, 'term_unique_bytes_per_assumption': 0, 'asl_tree_bytes_per_assumption': 0, 'tracked_unique_bytes_per_object': 0, 'largest_asl_term_unique_bytes': 0, 'thm_max_unique_bytes': 0}`
- max assumption-term unique bytes: `7392`; max theorem unique bytes: `7392`
- top live amplification boundaries: `[{'from_seq': 307, 'from_label': 'bridge:force_atom:prove:entry:46', 'to_seq': 308, 'to_label': 'bridge:force_atom:prove:entry:46', 'phase': 'bridge_final_justification', 'live_before_bytes': 447773704, 'live_after_bytes': 21548603688, 'representation_amplification': 48.12387, 'alloc_delta_bytes': 98158506096, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 0, 'tree_bytes_after': 0, 'tree_amplification': None}, {'from_seq': 214, 'from_label': 'phase:10_bridge', 'to_seq': 215, 'to_label': 'bridge:entry', 'phase': 'bridge_final_justification', 'live_before_bytes': 203108776, 'live_after_bytes': 426166104, 'representation_amplification': 2.098216, 'alloc_delta_bytes': 39829184688, 'sharing_ratio_delta': -3.712399, 'tree_bytes_before': 582168, 'tree_bytes_after': 581832, 'tree_amplification': 0.999423}, {'from_seq': 210, 'from_label': 'phase:06_finalisation', 'to_seq': 211, 'to_label': 'phase:07_rewrite', 'phase': 'post_simulation_finalisation', 'live_before_bytes': 198462080, 'live_after_bytes': 201256600, 'representation_amplification': 1.014081, 'alloc_delta_bytes': 184182696, 'sharing_ratio_delta': 0.164037, 'tree_bytes_before': 618384, 'tree_bytes_after': 613992, 'tree_amplification': 0.992898}, {'from_seq': 198, 'from_label': 'sim_step:190:1', 'to_seq': 199, 'to_label': 'sim_step:191:0', 'phase': 'symbolic_simulation', 'live_before_bytes': 179364648, 'live_after_bytes': 181712440, 'representation_amplification': 1.013089, 'alloc_delta_bytes': 47192232, 'sharing_ratio_delta': 0.122043, 'tree_bytes_before': 573168, 'tree_bytes_after': 597312, 'tree_amplification': 1.042124}, {'from_seq': 195, 'from_label': 'sim_step:187:1', 'to_seq': 196, 'to_label': 'sim_step:188:0', 'phase': 'symbolic_simulation', 'live_before_bytes': 173782560, 'live_after_bytes': 176028928, 'representation_amplification': 1.012926, 'alloc_delta_bytes': 42749680, 'sharing_ratio_delta': 0.057985, 'tree_bytes_before': 571776, 'tree_bytes_after': 570144, 'tree_amplification': 0.997146}, {'from_seq': 200, 'from_label': 'sim_step:192:1', 'to_seq': 201, 'to_label': 'sim_step:193:0', 'phase': 'symbolic_simulation', 'live_before_bytes': 183426568, 'live_after_bytes': 185605920, 'representation_amplification': 1.011881, 'alloc_delta_bytes': 49566544, 'sharing_ratio_delta': 0.121679, 'tree_bytes_before': 580176, 'tree_bytes_after': 606768, 'tree_amplification': 1.045834}, {'from_seq': 203, 'from_label': 'sim_step:195:1', 'to_seq': 204, 'to_label': 'sim_step:196:1', 'phase': 'symbolic_simulation', 'live_before_bytes': 189193288, 'live_after_bytes': 191436056, 'representation_amplification': 1.011854, 'alloc_delta_bytes': 51824016, 'sharing_ratio_delta': 0.245946, 'tree_bytes_before': 590016, 'tree_bytes_after': 631008, 'tree_amplification': 1.069476}, {'from_seq': 163, 'from_label': 'sim_step:155:1', 'to_seq': 164, 'to_label': 'sim_step:156:1', 'phase': 'symbolic_simulation', 'live_before_bytes': 168076176, 'live_after_bytes': 170015728, 'representation_amplification': 1.01154, 'alloc_delta_bytes': 52831096, 'sharing_ratio_delta': -0.013574, 'tree_bytes_before': 481056, 'tree_bytes_after': 481584, 'tree_amplification': 1.001098}]`

### dev_real_p384

- allocation to peak live ratio: `220.174341`
- peak live to startup live ratio: `0.655474`
- peak unique term bytes: `1017360`; peak tree bytes: `3883056`
- least sharing item: `{'seq': 303, 'label': 'bridge:combined', 'sharing_ratio': 3.816796, 'byte_sharing_ratio': 3.816796, 'max_term_depth': 596}`
- peak relationship marker: `{'seq': 1, 'label': 'phase:answer_start', 'phase': 'setup_rewrite', 'asl_count': 0, 'live_bytes': 160588696, 'live_bytes_per_assumption': 160588696, 'term_unique_bytes_per_assumption': 10200, 'asl_tree_bytes_per_assumption': 0, 'tracked_unique_bytes_per_object': 10200, 'largest_asl_term_unique_bytes': 0, 'thm_max_unique_bytes': 0}`
- max assumption-term unique bytes: `24648`; max theorem unique bytes: `27024`
- top live amplification boundaries: `[{'from_seq': 233, 'from_label': 'phase:06_finalisation', 'to_seq': 234, 'to_label': 'phase:07_rewrite', 'phase': 'post_simulation_finalisation', 'live_before_bytes': 104322936, 'live_after_bytes': 119445600, 'representation_amplification': 1.14496, 'alloc_delta_bytes': 620651216, 'sharing_ratio_delta': 0.321688, 'tree_bytes_before': 962640, 'tree_bytes_after': 956616, 'tree_amplification': 0.993742}, {'from_seq': 303, 'from_label': 'bridge:combined', 'to_seq': 304, 'to_label': 'bridge:before_cert', 'phase': 'bridge_final_justification', 'live_before_bytes': 107896872, 'live_after_bytes': 115667856, 'representation_amplification': 1.072022, 'alloc_delta_bytes': 41966288, 'sharing_ratio_delta': -2.138777, 'tree_bytes_before': 3883056, 'tree_bytes_after': 104064, 'tree_amplification': 0.0268}, {'from_seq': 292, 'from_label': 'bridge:combined', 'to_seq': 293, 'to_label': 'bridge:before_cert', 'phase': 'bridge_final_justification', 'live_before_bytes': 108412240, 'live_after_bytes': 115623960, 'representation_amplification': 1.066521, 'alloc_delta_bytes': 41691792, 'sharing_ratio_delta': -2.140009, 'tree_bytes_before': 3855720, 'tree_bytes_after': 104064, 'tree_amplification': 0.02699}, {'from_seq': 314, 'from_label': 'bridge:combined', 'to_seq': 315, 'to_label': 'bridge:before_cert', 'phase': 'bridge_final_justification', 'live_before_bytes': 108305936, 'live_after_bytes': 115270400, 'representation_amplification': 1.064304, 'alloc_delta_bytes': 40242328, 'sharing_ratio_delta': -2.108141, 'tree_bytes_before': 3671400, 'tree_bytes_after': 104016, 'tree_amplification': 0.028331}, {'from_seq': 287, 'from_label': 'bridge:entry', 'to_seq': 288, 'to_label': 'bridge:atoms', 'phase': 'bridge_final_justification', 'live_before_bytes': 104358752, 'live_after_bytes': 109775056, 'representation_amplification': 1.051901, 'alloc_delta_bytes': 166477624, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 781776, 'tree_bytes_after': 781776, 'tree_amplification': 1.0}, {'from_seq': 309, 'from_label': 'bridge:entry', 'to_seq': 310, 'to_label': 'bridge:atoms', 'phase': 'bridge_final_justification', 'live_before_bytes': 104399784, 'live_after_bytes': 109768760, 'representation_amplification': 1.051427, 'alloc_delta_bytes': 166545480, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 784896, 'tree_bytes_after': 784896, 'tree_amplification': 1.0}, {'from_seq': 298, 'from_label': 'bridge:entry', 'to_seq': 299, 'to_label': 'bridge:atoms', 'phase': 'bridge_final_justification', 'live_before_bytes': 104414832, 'live_after_bytes': 109752016, 'representation_amplification': 1.051115, 'alloc_delta_bytes': 166612504, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 787968, 'tree_bytes_after': 787968, 'tree_amplification': 1.0}, {'from_seq': 319, 'from_label': 'bridge:done', 'to_seq': 320, 'to_label': 'phase:answer_end', 'phase': 'answer_end', 'live_before_bytes': 104237336, 'live_after_bytes': 109191184, 'representation_amplification': 1.047525, 'alloc_delta_bytes': 684954392, 'sharing_ratio_delta': -2.255274, 'tree_bytes_before': 51312, 'tree_bytes_after': 0, 'tree_amplification': 0.0}]`

### dev_real_p384_memprof

- allocation to peak live ratio: `190.540216`
- peak live to startup live ratio: `2.955374`
- peak unique term bytes: `1017360`; peak tree bytes: `3883056`
- least sharing item: `{'seq': 303, 'label': 'bridge:combined', 'sharing_ratio': 3.816796, 'byte_sharing_ratio': 3.816796, 'max_term_depth': 596}`
- peak relationship marker: `{'seq': 320, 'label': 'phase:answer_end', 'phase': 'answer_end', 'asl_count': 0, 'live_bytes': 474580872, 'live_bytes_per_assumption': 474580872, 'term_unique_bytes_per_assumption': 0, 'asl_tree_bytes_per_assumption': 0, 'tracked_unique_bytes_per_object': 0, 'largest_asl_term_unique_bytes': 0, 'thm_max_unique_bytes': 0}`
- max assumption-term unique bytes: `24648`; max theorem unique bytes: `27024`
- top live amplification boundaries: `[{'from_seq': 317, 'from_label': 'bridge:before_lt', 'to_seq': 318, 'to_label': 'bridge:after_lt', 'phase': 'bridge_final_justification', 'live_before_bytes': 368040400, 'live_after_bytes': 448106704, 'representation_amplification': 1.217548, 'alloc_delta_bytes': 1600941432, 'sharing_ratio_delta': -0.174067, 'tree_bytes_before': 74016, 'tree_bytes_after': 44976, 'tree_amplification': 0.607652}, {'from_seq': 310, 'from_label': 'bridge:atoms', 'to_seq': 311, 'to_label': 'bridge:propagated', 'phase': 'bridge_final_justification', 'live_before_bytes': 405794304, 'live_after_bytes': 457024384, 'representation_amplification': 1.126246, 'alloc_delta_bytes': 2394202736, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 784896, 'tree_bytes_after': 784896, 'tree_amplification': 1.0}, {'from_seq': 299, 'from_label': 'bridge:atoms', 'to_seq': 300, 'to_label': 'bridge:propagated', 'phase': 'bridge_final_justification', 'live_before_bytes': 366342016, 'live_after_bytes': 409696224, 'representation_amplification': 1.118344, 'alloc_delta_bytes': 2833838632, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 787968, 'tree_bytes_after': 787968, 'tree_amplification': 1.0}, {'from_seq': 293, 'from_label': 'bridge:before_cert', 'to_seq': 294, 'to_label': 'bridge:after_cert', 'phase': 'bridge_final_justification', 'live_before_bytes': 363944584, 'live_after_bytes': 397276088, 'representation_amplification': 1.091584, 'alloc_delta_bytes': 6849802296, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 104064, 'tree_bytes_after': 104064, 'tree_amplification': 1.0}, {'from_seq': 263, 'from_label': 'bridge:decoded:norm1', 'to_seq': 264, 'to_label': 'bridge:decoded:cmp_assum', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 324474984, 'live_after_bytes': 351271208, 'representation_amplification': 1.082583, 'alloc_delta_bytes': 408252336, 'sharing_ratio_delta': -8.4e-05, 'tree_bytes_before': 1236648, 'tree_bytes_after': 1236312, 'tree_amplification': 0.999728}, {'from_seq': 247, 'from_label': 'bridge:decoded:split', 'to_seq': 248, 'to_label': 'bridge:decoded:norm_assum', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 307519256, 'live_after_bytes': 325351128, 'representation_amplification': 1.057986, 'alloc_delta_bytes': 1732149576, 'sharing_ratio_delta': -2.326117, 'tree_bytes_before': 903024, 'tree_bytes_after': 1224408, 'tree_amplification': 1.355898}, {'from_seq': 217, 'from_label': 'sim_step:209:1', 'to_seq': 218, 'to_label': 'sim_step:210:1', 'phase': 'symbolic_simulation', 'live_before_bytes': 277802184, 'live_after_bytes': 293094720, 'representation_amplification': 1.055048, 'alloc_delta_bytes': 364408832, 'sharing_ratio_delta': 0.044642, 'tree_bytes_before': 957072, 'tree_bytes_after': 951408, 'tree_amplification': 0.994082}, {'from_seq': 232, 'from_label': 'sim_step:224:0', 'to_seq': 233, 'to_label': 'phase:06_finalisation', 'phase': 'post_simulation_finalisation', 'live_before_bytes': 283901432, 'live_after_bytes': 299276432, 'representation_amplification': 1.054156, 'alloc_delta_bytes': 323938040, 'sharing_ratio_delta': -0.008044, 'tree_bytes_before': 959664, 'tree_bytes_after': 962640, 'tree_amplification': 1.003101}]`

## Matched workloads and scaling hooks

- key `{'task': 'arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT', 'arch': 'arm', 'op': 'tomont', 'limb_width': 6, 'instruction_count': 201}` comparable=False matched_instrumentation=False runs=3
- key `{'task': 'arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT', 'arch': 'arm', 'op': 'tomont', 'limb_width': 6, 'instruction_count': 224}` comparable=False matched_instrumentation=False runs=2

## Lifetimes / limits

- Term statistics cover roots presented to the probe (goal, assumption conclusions, hypotheses); loaded HOL Light kernel/library state is represented only through GC/RSS/cgroup metrics.
- Term block size is estimated as 1 + Obj.size(Obj.repr term) words and excludes type nodes, theorem/validation closures and OCaml runtime headers beyond the term block.
- Cumulative allocated bytes are GC counters since process start; deltas after the first marker isolate the run.
- Cgroup memory.current includes page cache charged to the cgroup and is not identical to process RSS.
- Cumulative GC time is not exposed by the OCaml Gc API; GC counts/word counters, process CPU time and explicit full-GC timing are reported instead.
- Rust allocation profiling (e.g. DHAT/heaptrack) is not installed; emitter peak RSS via wait4 and emitted/phase-answer byte ratios are reported, with the exact profiler blocker recorded.
- No matched equivalent baseline exists among the Stage-0 runs; scaling hooks and gate machinery are provided for future matched workloads, and cross-workload comparisons are labelled not comparable.
