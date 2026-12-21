# Mathematical memory ledger (T11.123.2)

- schema: `tekmerion.mathematical-memory-ledger/v1`
- generated_by: `tools/memory_ledger.py`
- task: `T11.123.2`
- calibration: aggregate probe measurements only; no answer text, no protected proof paths

## Inputs

| path | sha256 | bytes | role |
|---|---|---:|---|
| `tests/fixtures/t11_131_3/memory_ledger/measurement_a.json` | `44636e2474a5616210a546ce151c0b913782f5def8e8aa3d74f9c2120aaf9815` | 12083 | raw_measurement |
| `tests/fixtures/t11_131_3/memory_ledger/measurement_b.json` | `ba47f0971644351aaa1f3acdab2b51511d69efd9d505a314e09c41738302c692` | 9279 | raw_measurement |

Lifecycle performance infrastructure: `research/axis-a/lifecycle-perf-receipt.json` schema=tekmerion.lifecycle-perf-receipt/v1 sha256=`6398e0dd5a551b9f03261882256abfd8682892da327fa3fa23715a383006ef07` (read-only reference)

## Workload peaks

| workload | task | markers | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | peak sharing | alloc (GiB) | hotspot |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| toy2 | `arm.toy.TOY2_CORRECT` | 4 | 2.861 | 2.480 | 1.016 | 0.954 | 2.0 | 0.003 | smooth_live_growth_from_retained_state |
| toy | `arm.toy.TOY_CORRECT` | 6 | 3.052 | 2.670 | 1.035 | 0.954 | 2.0 | 0.005 | smooth_live_growth_from_retained_state |

## Phase accounting

### toy2 (`arm.toy.TOY2_CORRECT`)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 1 | 0.0 | 0.000 | 0.008 | 0.008 | 0.008 | 0.007 | 0.986 | 0.486 | 101/202 | 2.0 | 1.0 |
| symbolic_simulation | 2 | 0.5 | 0.954 | 0.009 | 1.907 | 1.907 | 1.717 | 1.006 | 0.505 | 103/206 | 2.0 | 208.333333 |
| bridge_arithmetic_normalisation | 1 | 0.0 | 0.000 | 2.861 | 2.861 | 2.861 | 2.480 | 1.016 | 0.515 | 104/208 | 2.0 | 1.0 |

### toy (`arm.toy.TOY_CORRECT`)

| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| setup_rewrite | 1 | 0.0 | 0.000 | 0.008 | 0.008 | 0.008 | 0.007 | 0.986 | 0.486 | 101/202 | 2.0 | 1.0 |
| symbolic_simulation | 2 | 0.5 | 0.954 | 0.009 | 1.907 | 1.907 | 1.717 | 1.006 | 0.505 | 103/206 | 2.0 | 208.333333 |
| bridge_arithmetic_normalisation | 1 | 0.0 | 0.000 | 2.861 | 2.861 | 2.861 | 2.480 | 1.016 | 0.515 | 104/208 | 2.0 | 1.0 |
| bridge_final_justification | 1 | 0.0 | 0.000 | 3.052 | 3.052 | 3.052 | 2.670 | 1.025 | 0.525 | 105/210 | 2.0 | 1.0 |
| answer_end | 1 | 0.0 | 0.000 | 1.431 | 1.431 | 1.431 | 1.335 | 1.035 | 0.534 | 106/212 | 2.0 | 1.0 |

## Hotspot and mechanism

### toy2

- mechanism: **smooth_live_growth_from_retained_state**
- detail: Full-GC live heap grows smoothly across instruction/tactic prefixes without a single gigabyte arithmetic call.
- last marker: `{'seq': 4, 'label': 'bridge:decoded:entry'}`
- max live jump: `{'seq': 3, 'label': 'sim_step:1:0', 'delta_bytes': 1990400}`
- max full-GC live jump: `{'seq': 3, 'label': 'sim_step:1:0', 'delta_bytes': 1791520}`
- max allocation jump: `{'seq': 2, 'label': 'phase:05_play', 'delta_bytes': 1000000}`
- max sharing-ratio jump: `{'seq': 2, 'label': 'phase:05_play', 'delta': 0.0}`
- has force-atom prove marker: `False`
- RSS max bytes: `560000`; cgroup peak bytes: `1000000`; oom_kill: `0`
- post-last-marker growth bytes: `20000`; tail slope MiB/s: `0.1`
- trace tail labels: `['phase:answer_start', 'phase:05_play', 'sim_step:1:0', 'bridge:decoded:entry']`

### toy

- mechanism: **smooth_live_growth_from_retained_state**
- detail: Full-GC live heap grows smoothly across instruction/tactic prefixes without a single gigabyte arithmetic call.
- last marker: `{'seq': 6, 'label': 'phase:answer_end'}`
- max live jump: `{'seq': 3, 'label': 'sim_step:1:0', 'delta_bytes': 1990400}`
- max full-GC live jump: `{'seq': 3, 'label': 'sim_step:1:0', 'delta_bytes': 1791520}`
- max allocation jump: `{'seq': 2, 'label': 'phase:05_play', 'delta_bytes': 1000000}`
- max sharing-ratio jump: `{'seq': 2, 'label': 'phase:05_play', 'delta': 0.0}`
- has force-atom prove marker: `False`
- RSS max bytes: `560000`; cgroup peak bytes: `1000000`; oom_kill: `0`
- post-last-marker growth bytes: `0`; tail slope MiB/s: `0.1`
- trace tail labels: `['phase:answer_start', 'phase:05_play', 'sim_step:1:0', 'bridge:decoded:entry', 'bridge:combined', 'phase:answer_end']`

## Object lifecycle summary

### toy2

- tracked objects: 3; retained at end: 0; reclaimed before end: 3
- note: Object identity is (role, relationship index, structural term hash) from aggregate TEK_OBJ probes; no term text is recorded.  Lifecycle is inferred only for objects emitted by the bounded top-N object probe, not for every internal kernel/OCaml object.

| object_id | role | idx | creation seq | final-use seq | retained at end | peak unique bytes | peak tree bytes | peak depth | dependency edges |
|---|---|---:|---:|---:|---|---:|---:|---:|---:|
| `goal:-1:goalb` | goal | -1 | 3 | 3 | False | 1200 | 1800 | 12 | 225 |
| `goal:-1:goala` | goal | -1 | 1 | 2 | False | 1000 | 1500 | 10 | 187 |
| `assumption:0:as1` | assumption | 0 | 2 | 3 | False | 500 | 900 | 4 | 112 |
### toy

- tracked objects: 4; retained at end: 1; reclaimed before end: 3
- note: Object identity is (role, relationship index, structural term hash) from aggregate TEK_OBJ probes; no term text is recorded.  Lifecycle is inferred only for objects emitted by the bounded top-N object probe, not for every internal kernel/OCaml object.

| object_id | role | idx | creation seq | final-use seq | retained at end | peak unique bytes | peak tree bytes | peak depth | dependency edges |
|---|---|---:|---:|---:|---|---:|---:|---:|---:|
| `goal:-1:goalc` | goal | -1 | 5 | 6 | True | 2000 | 3500 | 20 | 437 |
| `goal:-1:goalb` | goal | -1 | 3 | 4 | False | 1200 | 1800 | 12 | 225 |
| `goal:-1:goala` | goal | -1 | 1 | 2 | False | 1000 | 1500 | 10 | 187 |
| `assumption:0:as1` | assumption | 0 | 2 | 5 | False | 500 | 900 | 4 | 112 |

## Amplification and memory per relationship

### toy2

- allocation to peak live ratio: `1.153846`
- peak live to startup live ratio: `295.454545`
- peak unique term bytes: `3328`; peak tree bytes: `6656`
- least sharing item: `{'seq': 4, 'label': 'bridge:decoded:entry', 'sharing_ratio': 2.0, 'byte_sharing_ratio': 2.0, 'max_term_depth': 14}`
- peak relationship marker: `{'seq': 4, 'label': 'bridge:decoded:entry', 'phase': 'bridge_arithmetic_normalisation', 'asl_count': 4, 'live_bytes': 3000000, 'live_bytes_per_assumption': 750000, 'term_unique_bytes_per_assumption': 832, 'asl_tree_bytes_per_assumption': 512, 'tracked_unique_bytes_per_object': 0, 'largest_asl_term_unique_bytes': 512, 'thm_max_unique_bytes': 512}`
- max assumption-term unique bytes: `512`; max theorem unique bytes: `512`
- top live amplification boundaries: `[{'from_seq': 2, 'from_label': 'phase:05_play', 'to_seq': 3, 'to_label': 'sim_step:1:0', 'phase': 'symbolic_simulation', 'live_before_bytes': 9600, 'live_after_bytes': 2000000, 'representation_amplification': 208.333333, 'alloc_delta_bytes': 1000000, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 6528, 'tree_bytes_after': 6592, 'tree_amplification': 1.009804}, {'from_seq': 3, 'from_label': 'sim_step:1:0', 'to_seq': 4, 'to_label': 'bridge:decoded:entry', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 2000000, 'live_after_bytes': 3000000, 'representation_amplification': 1.5, 'alloc_delta_bytes': 1000000, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 6592, 'tree_bytes_after': 6656, 'tree_amplification': 1.009709}, {'from_seq': 1, 'from_label': 'phase:answer_start', 'to_seq': 2, 'to_label': 'phase:05_play', 'phase': 'symbolic_simulation', 'live_before_bytes': 8800, 'live_after_bytes': 9600, 'representation_amplification': 1.090909, 'alloc_delta_bytes': 1000000, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 6464, 'tree_bytes_after': 6528, 'tree_amplification': 1.009901}]`

### toy

- allocation to peak live ratio: `1.785714`
- peak live to startup live ratio: `318.181818`
- peak unique term bytes: `3392`; peak tree bytes: `6784`
- least sharing item: `{'seq': 6, 'label': 'phase:answer_end', 'sharing_ratio': 2.0, 'byte_sharing_ratio': 2.0, 'max_term_depth': 16}`
- peak relationship marker: `{'seq': 4, 'label': 'bridge:decoded:entry', 'phase': 'bridge_arithmetic_normalisation', 'asl_count': 4, 'live_bytes': 3000000, 'live_bytes_per_assumption': 750000, 'term_unique_bytes_per_assumption': 832, 'asl_tree_bytes_per_assumption': 512, 'tracked_unique_bytes_per_object': 1200, 'largest_asl_term_unique_bytes': 512, 'thm_max_unique_bytes': 512}`
- max assumption-term unique bytes: `768`; max theorem unique bytes: `768`
- top live amplification boundaries: `[{'from_seq': 2, 'from_label': 'phase:05_play', 'to_seq': 3, 'to_label': 'sim_step:1:0', 'phase': 'symbolic_simulation', 'live_before_bytes': 9600, 'live_after_bytes': 2000000, 'representation_amplification': 208.333333, 'alloc_delta_bytes': 1000000, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 6528, 'tree_bytes_after': 6592, 'tree_amplification': 1.009804}, {'from_seq': 3, 'from_label': 'sim_step:1:0', 'to_seq': 4, 'to_label': 'bridge:decoded:entry', 'phase': 'bridge_arithmetic_normalisation', 'live_before_bytes': 2000000, 'live_after_bytes': 3000000, 'representation_amplification': 1.5, 'alloc_delta_bytes': 1000000, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 6592, 'tree_bytes_after': 6656, 'tree_amplification': 1.009709}, {'from_seq': 1, 'from_label': 'phase:answer_start', 'to_seq': 2, 'to_label': 'phase:05_play', 'phase': 'symbolic_simulation', 'live_before_bytes': 8800, 'live_after_bytes': 9600, 'representation_amplification': 1.090909, 'alloc_delta_bytes': 1000000, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 6464, 'tree_bytes_after': 6528, 'tree_amplification': 1.009901}, {'from_seq': 4, 'from_label': 'bridge:decoded:entry', 'to_seq': 5, 'to_label': 'bridge:combined', 'phase': 'bridge_final_justification', 'live_before_bytes': 3000000, 'live_after_bytes': 3200000, 'representation_amplification': 1.066667, 'alloc_delta_bytes': 1000000, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 6656, 'tree_bytes_after': 6720, 'tree_amplification': 1.009615}, {'from_seq': 5, 'from_label': 'bridge:combined', 'to_seq': 6, 'to_label': 'phase:answer_end', 'phase': 'answer_end', 'live_before_bytes': 3200000, 'live_after_bytes': 1500000, 'representation_amplification': 0.46875, 'alloc_delta_bytes': 1000000, 'sharing_ratio_delta': 0.0, 'tree_bytes_before': 6720, 'tree_bytes_after': 6784, 'tree_amplification': 1.009524}]`

## Matched workloads and scaling hooks

- key `{'task': 'arm.toy.TOY2_CORRECT', 'arch': 'arm', 'op': 'tomont', 'limb_width': 2, 'instruction_count': 3}` comparable=False matched_instrumentation=True runs=1
- key `{'task': 'arm.toy.TOY_CORRECT', 'arch': 'arm', 'op': 'tomont', 'limb_width': 2, 'instruction_count': 3}` comparable=False matched_instrumentation=True runs=1

## Lifetimes / limits

- Term statistics cover roots presented to the probe (goal, assumption conclusions, hypotheses); loaded HOL Light kernel/library state is represented only through GC/RSS/cgroup metrics.
- Term block size is estimated as 1 + Obj.size(Obj.repr term) words and excludes type nodes, theorem/validation closures and OCaml runtime headers beyond the term block.
- Cumulative allocated bytes are GC counters since process start; deltas after the first marker isolate the run.
- Cgroup memory.current includes page cache charged to the cgroup and is not identical to process RSS.
- Cumulative GC time is not exposed by the OCaml Gc API; GC counts/word counters, process CPU time and explicit full-GC timing are reported instead.
- Rust allocation profiling (e.g. DHAT/heaptrack) is not installed; emitter peak RSS via wait4 and emitted/phase-answer byte ratios are reported, with the exact profiler blocker recorded.
- No matched equivalent baseline exists among the Stage-0 runs; scaling hooks and gate machinery are provided for future matched workloads, and cross-workload comparisons are labelled not comparable.
