# T11.123 memory-efficiency native benchmark report

- Schema: `tekmerion.memory-efficiency/1`
- Task: `T11.123`
- Report digest: `41e91ee131b41244dd075a1f06744a234d575cd9576c9b804d8865531058d783`

## Methodology

- `accounting`: Exact deterministic owned-byte accounting: size_of::<NodeData>() plus actual String.capacity() and children Vec capacity * size_of::<NodeId>() for each reachable unique node. Expanded baseline sums the same node bytes over the fully expanded tree (every occurrence). Excludes allocator metadata, HashMap bucket overhead and process RSS.
- `constant_factor_vs_asymptotic`: Scaling series report integer endpoint slopes and growth-ratio classification with the same deterministic counting model; no timing claim is made.
- `determinism`: No wall-clock time, timestamps, hostname or randomized values are included. Structural/byte counts are exact integers. Repeated runs must produce byte-identical JSON and report_digest_sha256.
- `measured_vs_modeled`: All peak-live, sharing, snapshot and certificate numbers are measured structural accounting under the declared model. Space certificates are modeled upper bounds in the same accounting model, not measured process RSS and not HOL Light checker memory.
- `no_hol_claim`: No emitted proof was refrozen, re-emitted, profiled or re-checked by this report; T11.123.9 remains the recorded emitter-side result.
- `scope`: Rust-native prototype for T11.123.3/.4/.10/.11/.15/.16. Not wired into emitted HOL Light proofs and not on the native verdict path. No HOL Light/OCaml build, no proof consultation, no protected path, no network.

## DAG sharing (T11.123.3)

| fixture | unique_nodes | expanded_nodes | stored_bytes | expanded_bytes | sharing_ppm | snapshot_bytes |
| --- | --- | --- | --- | --- | --- | --- |
| shared_fixture | 11 | 2047 | 1759 | 317279 | 180374644 | 412 |
| expanded_baseline_fixture | 255 | 255 | 40676 | 40676 | 1000000 | 8341 |

Bounded interning/compaction:

- `bytes_after_compaction`: 157
- `bytes_before_compaction`: 40082
- `interned_transient_nodes`: 256
- `nodes_after_compaction`: 1
- `nodes_before_compaction`: 256
- `orphan_nodes_removed`: 255
- `table_evictions`: 240
- `table_len_after_compaction`: 1
- `table_len_after_interning`: 16
- `table_max_entries`: 16

- state_snapshot_bytes: 424
- state_snapshot_roundtrip_ok: true
- note: shared_fixture shares one binary layer repeatedly; expanded_baseline_fixture builds a distinct-label tree with no sharing. Sharing ratios compare the same owned-byte accounting on each fixture.

## Liveness and bounded live state (T11.123.4)

| workload | nodes | edges | peak_live_bytes | naive_retained_bytes | peak_reduction_ppm | declaration_peak | scheduled_peak | scheduler_reduction_ppm | frontier_min_bytes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| chain_64 | 64 | 63 | 512 | 16384 | 968750 | 512 | 512 | 0 | 256 |
| balanced_tree_d6 | 127 | 126 | 2048 | 32512 | 937007 | 2048 | 2048 | 0 | 256 |
| diamond | 4 | 4 | 1536 | 2048 | 250000 | 1536 | 1536 | 0 | 512 |
| shared_fanout_8 | 10 | 16 | 2304 | 2560 | 100000 | 2304 | 2304 | 0 | 256 |
| unbalanced_branches | 7 | 6 | 2048 | 4288 | 522388 | 2112 | 2048 | 30303 | 1024 |

- definition: last(v) = max_{u: v in deps(u)} position(u), extended to n-1 for outputs; M_peak = max_t sum_{v live at t} size(v). Streaming replay releases values after their last-use step.
- note: Peak live is compared with naive retention (nonzero allocated bytes retained to the end). All sizes are exact owned-byte accounting.

## Space certificates (T11.123.10)

| workload | measured_peak_bytes | certified_bound_bytes | tightness | within_2x | admissible | admission_ok |
| --- | --- | --- | --- | --- | --- | --- |
| chain_64_size512 | 1024 | 1536 | 0.666666 | true | true | true |
| balanced_tree_d5_size512 | 3584 | 4096 | 0.875000 | true | true | true |
| diamond_size512 | 1536 | 2048 | 0.750000 | true | true | true |
| shared_fanout_8_size512 | 4608 | 5120 | 0.900000 | true | true | true |
| chain_64_size512_declared_4x_bound | 1024 | 6144 | 0.166666 | false | true | true |

- target: modeled certified bound >= measured peak and measured peak >= certified/2 (within 2x) on standard workloads
- scope: Rust-native prototype; not yet attached to emitted HOL Light proofs.

## Pebbling scheduler (T11.123.11)

| fixture | nodes | declaration_peak_bytes | scheduled_peak_bytes | method | reduction_ppm |
| --- | --- | --- | --- | --- | --- |
| unbalanced_branches | 7 | 2112 | 2048 | exact | 30303 |
| chain_64 | 64 | 512 | 512 | sethi_ullman | 0 |
| balanced_tree_d5 | 63 | 1792 | 1792 | sethi_ullman | 0 |
| diamond | 4 | 1536 | 1536 | exact | 0 |

- DAG integration (unbalanced_canonical_dag) method=exact declaration_peak=1493 planned_peak=1334 reduction_ppm=106496
- blocker: Not integrated into emitted HOL Light/OCaml script order: T11.123.9 bridge/emitter work is an active WIP (tools/bridge_fwd_mont.ml) and must not be modified by this brief; re-emission/refreeze also needs separate authorization.

## Constructor bounds, gates and anchored ladder (T11.123.16)

- ladder multipliers: [6 items]
- anchor policy: Only baselines actually recorded in repository receipts are anchored (loaded from parsed.rss_summary.max_peak_bytes); no baseline is invented.

### Anchor: t11_123_1 dev_real_p384 recorded run

- source: `research/receipts/t11_123_1-measurements/dev_real_p384.json`
- source_sha256: `2d2c3ae3fdf9062ce741215907524c19733f5a96091a276e56d27dfcd06e336d`
- metric: `parsed.rss_summary.max_peak_bytes`
- baseline_bytes: 397303808
| multiplier | bytes |
| --- | --- |
| 2 | 794607616 |
| 5 | 1986519040 |
| 10 | 3973038080 |
| 25 | 9932595200 |
| 50 | 19865190400 |
| 100 | 39730380800 |

Regression gate: at_1x_pass=true at_2x_pass=true at_2x_plus_1_pass=false reason=peak-more-than-doubled

### Anchor: t11_123_9 dev_real_p384_final recorded run

- source: `research/receipts/t11_123_9-measurements/dev_real_p384_final.json`
- source_sha256: `e0a9e60deddef2a19456938eabce917e00dbdfa4e1c133ea8e344a4804551820`
- metric: `parsed.rss_summary.max_peak_bytes`
- baseline_bytes: 454541312
| multiplier | bytes |
| --- | --- |
| 2 | 909082624 |
| 5 | 2272706560 |
| 10 | 4545413120 |
| 25 | 11363532800 |
| 50 | 22727065600 |
| 100 | 45454131200 |

Regression gate: at_1x_pass=true at_2x_pass=true at_2x_plus_1_pass=false reason=peak-more-than-doubled

- pass_example: pass=true reason=pass measured_peak_bytes=2048 declared_bound_bytes=131072

- fail_measured_example: pass=false reason=measured-peak-exceeds-declared-constructor-bound measured_peak_bytes=131073 declared_bound_bytes=131072

- fail_observed_example: pass=false reason=observed-live-values-exceed-declared-constructor-bound measured_peak_bytes=null declared_bound_bytes=null

## Memory-scaling benchmark (T11.123.15)

### limb_width (`y=stored_bytes`, `x=limb_width`)

- classification: approximately_linear
- endpoint_slope_ppm_per_unit: 362419354
- endpoint_growth_ratio_vs_x_ppm: 723742

| x | constructor_declared_bound_bytes | constructor_gate_pass | declaration_peak_bytes | expanded_bytes | expanded_nodes | intern_hits | intern_misses | max_depth | naive_retention_peak_bytes | peak_live_bytes | peak_live_nodes | peak_reduction_ppm | reclamation_events | scheduled_peak_bytes | scheduler_reduction_ppm | sharing_ratio_ppm | snapshot_bytes | space_admissible | space_certified_bound_bytes | space_tightness_ppm | space_within_2x | stored_bytes | table_evictions | total_allocated_bytes | unique_nodes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 1683 | 1 | 507 | 507 | 3 | 0 | 3 | 1 | 507 | 507 | 3 | 0 | 3 | 507 | 0 | 1000000 | 176 | 1 | 694 | 730547 | 1 | 507 | 0 | 507 | 3 |
| 2 | 2805 | 1 | 548 | 868 | 5 | 0 | 5 | 2 | 868 | 548 | 3 | 368663 | 5 | 548 | 0 | 1000000 | 283 | 1 | 735 | 745578 | 1 | 868 | 0 | 868 | 5 |
| 4 | 5049 | 1 | 548 | 1590 | 9 | 0 | 9 | 4 | 1590 | 548 | 3 | 655345 | 9 | 548 | 0 | 1000000 | 497 | 1 | 735 | 745578 | 1 | 1590 | 0 | 1590 | 9 |
| 8 | 9537 | 1 | 548 | 3034 | 17 | 0 | 17 | 8 | 3034 | 548 | 3 | 819380 | 17 | 548 | 0 | 1000000 | 925 | 1 | 735 | 745578 | 1 | 3034 | 0 | 3034 | 17 |
| 16 | 18612 | 1 | 551 | 5934 | 33 | 0 | 33 | 16 | 5934 | 551 | 3 | 907145 | 33 | 551 | 0 | 1000000 | 1793 | 1 | 739 | 745602 | 1 | 5934 | 0 | 5934 | 33 |
| 32 | 36660 | 1 | 551 | 11742 | 65 | 0 | 65 | 32 | 11742 | 551 | 3 | 953074 | 65 | 551 | 0 | 1000000 | 3537 | 1 | 739 | 745602 | 1 | 11742 | 0 | 11742 | 65 |

### instruction_node_count (`y=stored_bytes`, `x=instructions`)

- classification: approximately_linear
- endpoint_slope_ppm_per_unit: 160216666
- endpoint_growth_ratio_vs_x_ppm: 909908

| x | constructor_declared_bound_bytes | constructor_gate_pass | declaration_peak_bytes | expanded_bytes | expanded_nodes | intern_hits | intern_misses | max_depth | naive_retention_peak_bytes | peak_live_bytes | peak_live_nodes | peak_reduction_ppm | reclamation_events | scheduled_peak_bytes | scheduler_reduction_ppm | sharing_ratio_ppm | snapshot_bytes | space_admissible | space_certified_bound_bytes | space_tightness_ppm | space_within_2x | stored_bytes | table_evictions | total_allocated_bytes | unique_nodes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 8 | 2862 | 1 | 318 | 1418 | 9 | 0 | 9 | 8 | 1418 | 318 | 2 | 775740 | 9 | 318 | 0 | 1000000 | 325 | 1 | 477 | 666666 | 1 | 1418 | 0 | 1418 | 9 |
| 16 | 5440 | 1 | 320 | 2696 | 17 | 0 | 17 | 16 | 2696 | 320 | 2 | 881305 | 17 | 320 | 0 | 1000000 | 587 | 1 | 480 | 666666 | 1 | 2696 | 0 | 2696 | 17 |
| 32 | 10560 | 1 | 320 | 5256 | 33 | 0 | 33 | 32 | 5256 | 320 | 2 | 939117 | 33 | 320 | 0 | 1000000 | 1115 | 1 | 480 | 666666 | 1 | 5256 | 0 | 5256 | 33 |
| 64 | 20800 | 1 | 320 | 10376 | 65 | 0 | 65 | 64 | 10376 | 320 | 2 | 969159 | 65 | 320 | 0 | 1000000 | 2171 | 1 | 480 | 666666 | 1 | 10376 | 0 | 10376 | 65 |
| 128 | 41538 | 1 | 322 | 20644 | 129 | 0 | 129 | 128 | 20644 | 322 | 2 | 984402 | 129 | 322 | 0 | 1000000 | 4311 | 1 | 483 | 666666 | 1 | 20644 | 0 | 20644 | 129 |

### relationship_edge_count (`y=scheduled_peak_bytes`, `x=edges`)

- classification: approximately_linear
- endpoint_slope_ppm_per_unit: 16000000
- endpoint_growth_ratio_vs_x_ppm: 117647

| x | declaration_peak_bytes | edges | final_retained_bytes | frontier_min_bytes | frontier_min_step | naive_retention_peak_bytes | nodes | peak_live_bytes | peak_live_nodes | peak_reduction_ppm | reclamation_events | scheduled_peak_bytes | scheduler_reduction_ppm | total_allocated_bytes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 16 | 4352 | 16 | 0 | 256 | 1 | 4352 | 17 | 4352 | 17 | 0 | 17 | 4352 | 0 | 4352 |
| 32 | 4608 | 32 | 0 | 256 | 1 | 4608 | 18 | 4608 | 18 | 0 | 18 | 4608 | 0 | 4608 |
| 64 | 5120 | 64 | 0 | 256 | 1 | 5120 | 20 | 5120 | 20 | 0 | 20 | 5120 | 0 | 5120 |
| 128 | 6144 | 128 | 0 | 256 | 1 | 6144 | 24 | 6144 | 24 | 0 | 24 | 6144 | 0 | 6144 |
| 256 | 8192 | 256 | 0 | 256 | 1 | 8192 | 32 | 8192 | 32 | 0 | 32 | 8192 | 0 | 8192 |

### expression_depth_shared_stored (`y=stored_bytes`, `x=depth`)

- classification: approximately_linear
- endpoint_slope_ppm_per_unit: 161500000
- endpoint_growth_ratio_vs_x_ppm: 860970

| x | constructor_declared_bound_bytes | constructor_gate_pass | declaration_peak_bytes | expanded_bytes | expanded_nodes | intern_hits | intern_misses | max_depth | naive_retention_peak_bytes | peak_live_bytes | peak_live_nodes | peak_reduction_ppm | reclamation_events | scheduled_peak_bytes | scheduler_reduction_ppm | sharing_ratio_ppm | snapshot_bytes | space_admissible | space_certified_bound_bytes | space_tightness_ppm | space_within_2x | stored_bytes | table_evictions | total_allocated_bytes | unique_nodes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 4 | 1610 | 1 | 322 | 4799 | 31 | 0 | 5 | 4 | 793 | 322 | 2 | 593947 | 5 | 322 | 0 | 6051702 | 208 | 1 | 483 | 666666 | 1 | 793 | 0 | 793 | 5 |
| 8 | 2898 | 1 | 322 | 79199 | 511 | 0 | 9 | 8 | 1437 | 322 | 2 | 775922 | 9 | 322 | 0 | 55114126 | 344 | 1 | 483 | 666666 | 1 | 1437 | 0 | 1437 | 9 |
| 12 | 4212 | 1 | 324 | 1269602 | 8191 | 0 | 13 | 12 | 2083 | 324 | 2 | 844455 | 13 | 324 | 0 | 609506481 | 482 | 1 | 486 | 666666 | 1 | 2083 | 0 | 2083 | 13 |
| 16 | 5508 | 1 | 324 | 20316062 | 131071 | 0 | 17 | 16 | 2731 | 324 | 2 | 881362 | 17 | 324 | 0 | 7439056023 | 622 | 1 | 486 | 666666 | 1 | 2731 | 0 | 2731 | 17 |

### expression_depth_expanded_tree (`y=expanded_nodes`, `x=depth`)

- classification: superlinear
- endpoint_slope_ppm_per_unit: 10920000000
- endpoint_growth_ratio_vs_x_ppm: 1057024193

| x | constructor_declared_bound_bytes | constructor_gate_pass | declaration_peak_bytes | expanded_bytes | expanded_nodes | intern_hits | intern_misses | max_depth | naive_retention_peak_bytes | peak_live_bytes | peak_live_nodes | peak_reduction_ppm | reclamation_events | scheduled_peak_bytes | scheduler_reduction_ppm | sharing_ratio_ppm | snapshot_bytes | space_admissible | space_certified_bound_bytes | space_tightness_ppm | space_within_2x | stored_bytes | table_evictions | total_allocated_bytes | unique_nodes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 4 | 1610 | 1 | 322 | 4799 | 31 | 0 | 5 | 4 | 793 | 322 | 2 | 593947 | 5 | 322 | 0 | 6051702 | 208 | 1 | 483 | 666666 | 1 | 793 | 0 | 793 | 5 |
| 8 | 2898 | 1 | 322 | 79199 | 511 | 0 | 9 | 8 | 1437 | 322 | 2 | 775922 | 9 | 322 | 0 | 55114126 | 344 | 1 | 483 | 666666 | 1 | 1437 | 0 | 1437 | 9 |
| 12 | 4212 | 1 | 324 | 1269602 | 8191 | 0 | 13 | 12 | 2083 | 324 | 2 | 844455 | 13 | 324 | 0 | 609506481 | 482 | 1 | 486 | 666666 | 1 | 2083 | 0 | 2083 | 13 |
| 16 | 5508 | 1 | 324 | 20316062 | 131071 | 0 | 17 | 16 | 2731 | 324 | 2 | 881362 | 17 | 324 | 0 | 7439056023 | 622 | 1 | 486 | 666666 | 1 | 2731 | 0 | 2731 | 17 |

### coefficient_bit_length (`y=stored_bytes`, `x=coefficient_bits`)

- classification: approximately_linear
- endpoint_slope_ppm_per_unit: 2416666
- endpoint_growth_ratio_vs_x_ppm: 110513

| x | constructor_declared_bound_bytes | constructor_gate_pass | declaration_peak_bytes | expanded_bytes | expanded_nodes | intern_hits | intern_misses | max_depth | naive_retention_peak_bytes | peak_live_bytes | peak_live_nodes | peak_reduction_ppm | reclamation_events | scheduled_peak_bytes | scheduler_reduction_ppm | sharing_ratio_ppm | snapshot_bytes | space_admissible | space_certified_bound_bytes | space_tightness_ppm | space_within_2x | stored_bytes | table_evictions | total_allocated_bytes | unique_nodes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 32 | 4779 | 1 | 518 | 1510 | 9 | 0 | 9 | 4 | 1510 | 518 | 3 | 656953 | 9 | 518 | 0 | 1000000 | 417 | 1 | 695 | 745323 | 1 | 1510 | 0 | 1510 | 9 |
| 64 | 5049 | 1 | 548 | 1590 | 9 | 0 | 9 | 4 | 1590 | 548 | 3 | 655345 | 9 | 548 | 0 | 1000000 | 497 | 1 | 735 | 745578 | 1 | 1590 | 0 | 1590 | 9 |
| 128 | 5562 | 1 | 605 | 1742 | 9 | 0 | 9 | 4 | 1742 | 605 | 3 | 652698 | 9 | 605 | 0 | 1000000 | 649 | 1 | 811 | 745992 | 1 | 1742 | 0 | 1742 | 9 |
| 256 | 6615 | 1 | 722 | 2054 | 9 | 0 | 9 | 4 | 2054 | 722 | 3 | 648490 | 9 | 722 | 0 | 1000000 | 961 | 1 | 967 | 746639 | 1 | 2054 | 0 | 2054 | 9 |
| 512 | 8694 | 1 | 953 | 2670 | 9 | 0 | 9 | 4 | 2670 | 953 | 3 | 643071 | 9 | 953 | 0 | 1000000 | 1577 | 1 | 1275 | 747450 | 1 | 2670 | 0 | 2670 | 9 |

### sparse_dense_system (`y=scheduled_peak_bytes`, `x=nnz_per_row`)

- classification: sublinear_or_saturating
- endpoint_slope_ppm_per_unit: 256000000
- endpoint_growth_ratio_vs_x_ppm: 153846

| x | cols | declaration_peak_bytes | density_ppm | edges | final_retained_bytes | frontier_min_bytes | frontier_min_step | naive_retention_peak_bytes | nnz | nodes | peak_live_bytes | peak_live_nodes | peak_reduction_ppm | reclamation_events | rows | scheduled_peak_bytes | scheduler_reduction_ppm | total_allocated_bytes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2 | 24 | 8448 | 83333 | 48 | 0 | 256 | 1 | 12288 | 48 | 48 | 6656 | 26 | 458333 | 48 | 24 | 6656 | 212121 | 12288 |
| 4 | 24 | 10496 | 166666 | 96 | 0 | 256 | 1 | 12288 | 96 | 48 | 8704 | 34 | 291666 | 48 | 24 | 8704 | 170731 | 12288 |
| 8 | 24 | 10752 | 333333 | 192 | 0 | 256 | 1 | 12288 | 192 | 48 | 10752 | 42 | 125000 | 48 | 24 | 10752 | 0 | 12288 |
| 12 | 24 | 11264 | 500000 | 288 | 0 | 256 | 1 | 12288 | 288 | 48 | 11264 | 44 | 83333 | 48 | 24 | 11264 | 0 | 12288 |
| 24 | 24 | 12288 | 1000000 | 576 | 0 | 256 | 1 | 12288 | 576 | 48 | 12288 | 48 | 0 | 48 | 24 | 12288 | 0 | 12288 |

### nonlinear_obligation_degree (`y=stored_bytes`, `x=degree`)

- classification: approximately_linear
- endpoint_slope_ppm_per_unit: 163000000
- endpoint_growth_ratio_vs_x_ppm: 681623

| x | constructor_declared_bound_bytes | constructor_gate_pass | declaration_peak_bytes | expanded_bytes | expanded_nodes | intern_hits | intern_misses | max_depth | naive_retention_peak_bytes | peak_live_bytes | peak_live_nodes | peak_reduction_ppm | reclamation_events | scheduled_peak_bytes | scheduler_reduction_ppm | sharing_ratio_ppm | snapshot_bytes | space_admissible | space_certified_bound_bytes | space_tightness_ppm | space_within_2x | stored_bytes | table_evictions | total_allocated_bytes | unique_nodes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2 | 1956 | 1 | 475 | 773 | 5 | 0 | 4 | 2 | 624 | 475 | 3 | 238782 | 4 | 475 | 0 | 1238782 | 166 | 1 | 638 | 744514 | 1 | 624 | 0 | 624 | 4 |
| 3 | 2445 | 1 | 475 | 1085 | 7 | 0 | 5 | 3 | 787 | 475 | 3 | 396442 | 5 | 475 | 0 | 1378653 | 202 | 1 | 638 | 744514 | 1 | 787 | 0 | 787 | 5 |
| 4 | 2934 | 1 | 475 | 1397 | 9 | 0 | 6 | 4 | 950 | 475 | 3 | 500000 | 6 | 475 | 0 | 1470526 | 238 | 1 | 638 | 744514 | 1 | 950 | 0 | 950 | 6 |
| 5 | 3423 | 1 | 475 | 1709 | 11 | 0 | 7 | 5 | 1113 | 475 | 3 | 573225 | 7 | 475 | 0 | 1535489 | 274 | 1 | 638 | 744514 | 1 | 1113 | 0 | 1113 | 7 |
| 6 | 3912 | 1 | 475 | 2021 | 13 | 0 | 8 | 6 | 1276 | 475 | 3 | 627742 | 8 | 475 | 0 | 1583855 | 310 | 1 | 638 | 744514 | 1 | 1276 | 0 | 1276 | 8 |

### inductive_obligation_depth (`y=stored_bytes`, `x=induction_depth`)

- classification: approximately_linear
- endpoint_slope_ppm_per_unit: 163785714
- endpoint_growth_ratio_vs_x_ppm: 722135

| x | constructor_declared_bound_bytes | constructor_gate_pass | declaration_peak_bytes | expanded_bytes | expanded_nodes | intern_hits | intern_misses | max_depth | naive_retention_peak_bytes | peak_live_bytes | peak_live_nodes | peak_reduction_ppm | reclamation_events | scheduled_peak_bytes | scheduler_reduction_ppm | sharing_ratio_ppm | snapshot_bytes | space_admissible | space_certified_bound_bytes | space_tightness_ppm | space_within_2x | stored_bytes | table_evictions | total_allocated_bytes | unique_nodes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 4 | 2934 | 1 | 482 | 1428 | 9 | 0 | 6 | 4 | 960 | 482 | 3 | 497916 | 6 | 482 | 0 | 1487500 | 248 | 1 | 645 | 747286 | 1 | 960 | 0 | 960 | 6 |
| 8 | 4890 | 1 | 482 | 2704 | 17 | 0 | 10 | 8 | 1612 | 482 | 3 | 700992 | 10 | 482 | 0 | 1677419 | 392 | 1 | 645 | 747286 | 1 | 1612 | 0 | 1612 | 10 |
| 16 | 8856 | 1 | 484 | 5262 | 33 | 0 | 18 | 16 | 2922 | 484 | 3 | 834360 | 18 | 484 | 0 | 1800821 | 686 | 1 | 648 | 746913 | 1 | 2922 | 0 | 2922 | 18 |
| 32 | 16728 | 1 | 484 | 10382 | 65 | 0 | 34 | 32 | 5546 | 484 | 3 | 912729 | 34 | 484 | 0 | 1871979 | 1278 | 1 | 648 | 746913 | 1 | 5546 | 0 | 5546 | 34 |

- method: Deterministic exact owned-byte/structural accounting; no wall-clock timing. Endpoint slope is (y_last-y_first)*1e6/(x_last-x_first) in units per million; growth ratio is (y_last/y_first)/(x_last/x_first)*1e6; local_slope_ratio_ppm compares the last local slope to the first local slope (linear ~1,000,000) so an affine intercept is not misclassified as sublinear.
- honest_limit: These are model workloads for Rust-native memory mechanisms, not measurements of stock HOL Light or emitted OCaml proofs.

## Compact exact arithmetic (T11.123.5)

| workload | representation | nnz | logical_bytes | allocated_bytes | dense_allocated_bytes | sparse_soa_allocated_bytes | matvec_terms | matvec_matches_dense |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| sparse_band_12x12 | sparse_soa_rows | 24 | 864 | 2304 | 4608 | 1204 | 24 | true |
| denser_12x12 | dense_row_major | 72 | 4608 | 4608 | 4608 | 4660 | 144 | true |

- `audit`: Reused existing ExactInt/BigRat, linear_certificate::find_certificate and compact_certificate::check_certificate/check_serialized instead of duplicating them; added adaptive exact matrices, checked native promotion, delayed rationals, Bareiss fraction-free elimination, modular CRT reconstruction with exact verification and scratch reuse in this module. Not on the verdict path; no HOL Light claim.
- `compact_certificate`:
  - `boundary_records`: 128
  - `canonical_round_trip`: true
  - `links`: 56
  - `local_steps`: 64
  - `max_live_boundaries`: 1
  - `max_live_links`: 1
  - `max_live_local_steps`: 1
  - `retained_derived_theorems`: 0
  - `serialized_bytes`: 22333
  - `tamper_refused`: true
  - `unique_boundary_records`: 72
  - `width`: 8
- `delayed_rational`:
  - `delayed_adds`: 24
  - `delayed_normalisations`: 1
  - `den_bits_after`: 8
  - `den_bits_before`: 52
  - `eager_normalisations`: 24
  - `exact_equal_to_eager`: true
  - `num_bits_after`: 9
  - `num_bits_before`: 53
  - `terms`: 24
- `fraction_free_determinant`:
  - `adds`: 0
  - `big_ops`: 0
  - `determinant`: 183640
  - `determinant_bits`: 18
  - `divisions`: 30
  - `muls`: 110
  - `promotions`: 0
  - `size`: 6
  - `subs`: 55
- `fraction_free_solve`:
  - `delayed_normalisations`: 12
  - `exact_equal_eager`: true
  - `size`: 6
  - `solution_num_bits`: [6 items]
  - `solvable`: true
  - `verified_exact`: true
- `linear_certificate`:
  - `certified`: true
  - `denominator_scale`: 1
  - `eliminations`: 63
  - `fill_in`: 0
  - `in_span`: true
  - `independently_verified`: true
  - `lambda_len`: 3
  - `out_of_span_in_span`: false
  - `out_of_span_verified`: false
- `modular_reconstruction`:
  - `exact_determinant`: 519
  - `matches_exact`: true
  - `modular_inverses`: 10
  - `modular_muls`: 499
  - `modulus_product_bits`: 60
  - `primes`: [2 items]
  - `reconstructed`: 519
  - `residues`: [2 items]
  - `size`: 4
- `scratch_workspace`:
  - `allocations`: 2
  - `outputs_match`: true
  - `prepare_scratch_len`: 16
  - `repeated_runs`: 4
  - `reuses`: 4
  - `scratch_terms_measured`: 16
- tier_int: native=i128 big=tools::big_math::BigInt (ExactInt) promotion_tested=true

## Symbolic expression sharing and factoring (T11.123.6)

| depth | shared_nodes | shared_stored_bytes | naive_expanded_nodes | naive_expanded_bytes | semantic_equal |
| --- | --- | --- | --- | --- | --- |
| 2 | 3 | 464 | 7 | 228 | true |
| 4 | 5 | 780 | 31 | 1008 | true |
| 6 | 7 | 1096 | 127 | 4128 | true |
| 8 | 9 | 1412 | 511 | 16608 | true |
| 10 | 11 | 1728 | 2047 | 66528 | true |
| 12 | 13 | 2044 | 8191 | 266208 | true |

- `bounded_equality_saturation`:
  - `bounded_hit_iteration_bound`: true
  - `bounded_iterations`: 1
  - `bounded_saturated`: false
  - `classes_after_commute`: 3
  - `identities_merged`: true
  - `note`: Union-find only merges endpoints of validated RewriteRule certificates; bound hits are reported, never hidden.
  - `saturated_from_root`: true
  - `unions_after_commute`: 1
  - `validated_rewrites`: 4
- `compact_weighted_relationship`:
  - `coefficient`: 3
  - `compact_stored_bytes`: 65
  - `compact_terms`: 1
  - `naive_nodes`: 48
  - `naive_stored_bytes`: 7574
  - `repetitions`: 16
  - `semantic_equal`: true
- `existing_expr_subst_hotspot`:
  - `depth10_term8`: {4 keys}
  - `depth8_term8`: {4 keys}
  - `finding`: src/tools/arith_derive/expr.rs Expr::subst recursively clones the unshared Box tree and inserts term.clone() at every occurrence; the measured output node count grows as occurrences x term size while the shared DAG substitution keeps one copy. Existing Expr::subst was not modified in this brief; this module is the prototype remedy.
- `factored_product`:
  - `expanded_nodes`: 11
  - `expanded_stored_bytes`: 1698
  - `expanded_terms`: 4
  - `factored_factor_occurrences`: 1
  - `factored_stored_bytes`: 93
  - `factored_terms`: 1
  - `note`: (a+b)*(c+d) is kept as one opaque product factor and not distributed over the sums.
  - `semantic_equal`: true
- `normalisation`:
  - `cache_hit_on_repeat`: true
  - `certificates_validated`: true
  - `hash_equality_note`: Digest equality is used only to pick a deterministic commutative order, never as a semantic equivalence proof; existing dag::verify_equivalence_claim still requires identity or a validated certificate.
  - `normalised_nodes`: 1
  - `original_nodes`: 5
  - `rewrites`: 2
  - `semantic_equal`: true
- `substitution`:
  - `explicit_replacements`: 1
  - `explicit_unique_nodes_created`: 0
  - `lazy_cache_hit`: true
  - `lazy_equal_explicit`: true
  - `naive_expanded_nodes`: 23
  - `semantic_equal`: true
  - `shared_nodes`: 8
- scope: Rust-native prototype on memory_efficiency::dag::CanonicalDag; not wired into HOL Light emitted proofs and not on the verdict path. Semantic equivalence claims are backed by exact evaluation on assignments and validated local rewrites.

## Proof construction and certificate replay (T11.123.7)

| fixture | steps | authoritative_accepted | frontier_accepted | frontier_peak_live_terms | retained_peak_live_terms | agreement | scheduler_method | scheduler_reduction_ppm | space_within_2x |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| chain_64_valid | 64 | true | true | 3 | 64 | true | sethi_ullman | 0 | true |
| invalid_congr | 2 | false | false | 1 | 1 | true | exact | 0 | true |

| proof_object | nodes | frontier_accepted | frontier_peak_live_nodes | retained_accepted | retained_peak_live_nodes | modes_agree | statements_match |
| --- | --- | --- | --- | --- | --- | --- | --- |
| simple_refl | 1 | true | 1 | true | 1 | true | true |
| chain_128 | 128 | true | 2 | true | 128 | true | true |
| spliced_invalid | 3 | false | 0 | false | 0 | true | true |

- `compact_arithmetic_replay`:
  - `boundary_records`: 128
  - `full_records_bytes_model`: 28160
  - `links`: 56
  - `local_steps`: 64
  - `reduction_ppm`: 987215
  - `retained_derived_theorems`: 0
  - `serialized_bytes`: 22333
  - `streaming_max_live_boundaries`: 1
  - `streaming_max_live_links`: 1
  - `streaming_max_live_local_steps`: 1
  - `streaming_retained_bytes_model`: 360
  - `tamper_refused`: true
  - `width`: 8
- `honesty`: The authoritative acceptance verdict is always crate::native::check / proof_object::validate_with. Diagnostic replay re-implements the same five-rule shapes for live-state measurement and agrees on the corpus. Proof-object fixtures are finalized and validated through the existing public proof_object API. No theorem statement, assumption or kernel adjudication was replaced with unverified native computation.
- scope: Rust-native prototype; not wired into emitted HOL Light proof construction or OCaml script order. The active T11.123.9 WIP files were not touched.

## Second memory kernel prototype (T11.123.13)

| case | native_accepted | shared_accepted | agreement | proposition_matches | arena_nodes | native_retained_term_bytes_model | arena_allocated_bytes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| valid_refl_sym_trans_congr | true | true | true | true | 5 | 522 | 258 |
| valid_add_comm_bitblast | true | true | true | true | 5 | 228 | 258 |
| invalid_sym | false | false | true | true | 4 | 196 | 130 |
| invalid_trans | false | false | true | true | 4 | 294 | 130 |
| invalid_congr | false | false | true | true | 6 | 326 | 258 |
| forward_premise_order | false | false | true | true | 2 | 196 | 129 |
| malformed_lrat | false | false | true | true | 0 | 228 | 0 |

- `bounded_interning`:
  - `accepted_after_eviction`: true
  - `arena_nodes`: 1942
  - `evictions`: 1934
  - `max_table_entries`: 8
  - `note`: Eviction never invalidates existing SharedTermIds; structural equality compares distinct ids recursively.
- `corpus_summary`:
  - `accepted_cases`: 2
  - `all_agree`: true
  - `cases`: 7
  - `refused_cases`: 5
- `honest_limits`: Rust-native prototype only; no HOL Light execution, no stock-kernel agreement test, no admission integration. Byte models exclude allocator metadata and BTreeMap node overhead.
- `sharing_stress`:
  - `intern_hits`: 3249
  - `intern_misses`: 15
  - `native_and_shared_accept`: true
  - `native_model_retained_bytes`: 107136
  - `peak_live_terms`: 2
  - `shared_arena_bytes_with_table`: 1113
  - `shared_arena_nodes`: 15
  - `sharing_ratio_ppm`: 96258760
  - `steps`: 64
  - `table_entries`: 15
- `structural_refusals`:
  - `dangling_reference_category`: dangling-ref
  - `dangling_reference_certificate_new_refused`: true
- authoritative_path: NOT on the verdict path: src/native/check.rs and src/native/cert.rs were not modified; no admission or verdict code calls this module; no new axiom, rule or trusted-base entry was added.
- soundness_and_trusted_base: The shared kernel checks the same five rules over an independently implemented hash-consed term arena. refl/sym/trans/congr are implemented in this module; bitblast delegates to the existing crate::native::bitblast, Cnf::parse_dimacs and crate::native::check_lrat primitives, so it is not a fully independent second implementation of bit-blasting or LRAT. It returns its own SharedTheorem, which cannot be converted to crate::native::Theorem and is not consulted for admission or verdicts. No decision record is proposed because no admission/trusted-base change is made. Agreement is measured only on the finite corpus; this is a prototype, not a proof of equivalence.

## Matched target-ladder assessment (T11.122.3)

- method: Every pair is read from the same measured report run on matched equivalent obligations; no baseline is invented. ratio_ppm = baseline_measured * 1,000,000 / candidate_measured. Rungs label achieved vs not achieved; node/bit representation pairs are not peak-memory byte claims.
- summary: pairs=14 achieved_2x=12 achieved_10x=9 achieved_50x=5 achieved_100x=3 peak_memory_pairs=11 representation_only_pairs=3
| mechanism | metric | unit | baseline | candidate | ratio | highest_rung | status | mechanism_status | rust_to_hol |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| hash-consed canonical DAG sharing | stored_bytes | bytes | 317279 | 1759 | 180.374644 | 100 | achieved-100x | implemented-native-measured | not-measured |
| mathematical liveness / dependency-aware reclamation | peak_live_bytes | bytes | 16384 | 512 | 32.000000 | 10 | achieved-10x | implemented-native-measured | not-measured |
| mathematical liveness / dependency-aware reclamation | peak_live_bytes | bytes | 32512 | 2048 | 15.875000 | 10 | achieved-10x | implemented-native-measured | not-measured |
| mathematical liveness / dependency-aware reclamation | peak_live_bytes | bytes | 2048 | 1536 | 1.333333 | 0 | not-achieved-2x | implemented-native-measured | not-measured |
| mathematical liveness / dependency-aware reclamation | peak_live_bytes | bytes | 2560 | 2304 | 1.111111 | 0 | not-achieved-2x | implemented-native-measured | not-measured |
| mathematical liveness / dependency-aware reclamation | peak_live_bytes | bytes | 4288 | 2048 | 2.093750 | 2 | achieved-2x | implemented-native-measured | not-measured |
| compact weighted arithmetic relationship | stored_bytes | bytes | 7574 | 65 | 116.523076 | 100 | achieved-100x | implemented-native-prototype | not-measured |
| factored product (no distribution over sums) | stored_bytes | bytes | 1698 | 93 | 18.258064 | 10 | achieved-10x | implemented-native-prototype | not-measured |
| shared substitution | nodes | nodes | 23 | 8 | 2.875000 | 2 | achieved-2x | implemented-native-prototype | not-measured |
| measured existing Expr::subst expansion hotspot vs shared substitution | nodes | nodes | 16383 | 25 | 655.320000 | 100 | achieved-100x | measured-defect-prototype-remedy | not-measured |
| streaming compact certificate replay | stored_bytes | bytes | 28160 | 360 | 78.222222 | 50 | achieved-50x | implemented-native-prototype | not-measured |
| frontier certificate replay | peak_live_bytes | bytes | 6272 | 294 | 21.333333 | 10 | achieved-10x | implemented-native-prototype | not-measured |
| shared hash-consed term arena | retained_bytes | bytes | 107136 | 1113 | 96.258760 | 50 | achieved-50x | implemented-native-prototype-not-verdict-path | not-measured |
| delayed rational normalisation | representation_bits | bits | 52 | 8 | 6.500000 | 2 | achieved-2x | implemented-native-prototype | not-measured |

- hol_pipeline: measured=false claim=none: no emitted HOL Light/OCaml proof was measured for these mechanisms statement=Native Rust prototype/implementation gains are not claimed to survive the Rust-to-HOL pipeline. Existing anchored HOL receipts in constructor_gates remain baselines only; no HOL memory improvement is claimed.
- honest_limits: All ratios are under the declared structural/owned-byte accounting model; allocator metadata, OCaml runtime and stock HOL Light kernel memory are excluded. Negative or small ratios are reported as measured.

## Programme status and blockers (T11.123.17)

| item | status | note |
| --- | --- | --- |
| T11.123.3 | implemented-native-measured | src/tools/memory_efficiency/dag.rs: canonical hash-consed DAG, compact NodeId, persistent state, bounded interning/compaction, compact snapshot, certified transformations, exact accounting; tests and report rows present. |
| T11.123.4 | implemented-native-measured | src/tools/memory_efficiency/liveness.rs: last-use, peak live state, minimum frontier, streaming reclamation replay, bounded cache, phase arena; tests and report rows present. |
| T11.123.5 | implemented-native-prototype | src/tools/memory_efficiency/arithmetic.rs: adaptive sparse/dense exact matrices, checked i128 arithmetic with ExactInt promotion, delayed rationals, Bareiss fraction-free elimination, modular CRT reconstruction verified against exact determinant, scratch reuse, and reuse of existing linear/compact certificates. Not on the verdict path; existing xcii733/xcii737 benches remain. |
| T11.123.6 | implemented-native-prototype | src/tools/memory_efficiency/symbolic.rs: shared CanonicalDag expressions, lazy/explicit substitutions over shared COW environments, memoised certified normalisation, bounded equality saturation, factored forms, compact weighted relationships, semantic evaluation equivalence, and a measured existing Expr::subst repeated-expansion hotspot (not edited). No emitter fix claimed. |
| T11.123.7 | implemented-native-prototype | src/tools/memory_efficiency/replay.rs: frontier vs retained five-rule certificate replay agreeing with native::check, dependency-aware step ordering + space certificates, compact arithmetic certificate replay, and proof_object frontier/retained replay on valid and spliced fixtures through the existing public API. Emitted HOL construction not changed. |
| T11.123.8 | exact-blocker | Profiling stock HOL Light/OCaml requires a HOL Light build/profile run not authorized/performed in this brief; existing Stage 0 receipt t11_123_1-tomont-memory-diagnosis.md is the recorded evidence. |
| T11.123.9 | blocked-active-wip | tools/bridge_fwd_mont.ml and related root-elimination WIP must not be modified by this brief; no emitted-answer refreeze/re-emission was performed. Existing T11.123.9 receipt remains the recorded result. |
| T11.123.10 | implemented-native-prototype | Modeled space certificate derivation and fail-closed admission gate in Rust; tightness measured on native workloads. Explicitly not wired to emitted HOL Light proofs and not a process-RSS bound. |
| T11.123.11 | implemented-native-rust-path-partial-emitted | Sethi-Ullman/greedy/exact scheduler integrated into the Rust DAG planning/replay path and tested; emitted OCaml script order integration is blocked by the active T11.123.9 WIP and refreeze authorization. |
| T11.123.12 | exact-blocker | Reflective arithmetic inside stock HOL Light requires a formal HOL soundness proof and stock-HOL integration resources outside this brief; not attempted and not claimed. |
| T11.123.13 | implemented-native-prototype-not-verdict-path | src/tools/memory_efficiency/shared_kernel.rs: hash-consed shared-term arena prototype checking the same five-rule Certificate calculus (bitblast delegates to existing bitblast/LRAT primitives), with corpus agreement tests vs native::check and sharing/bounded-interning measurements. Not on the verdict path, not in the trusted base, no admission integration; stock-HOL agreement remains open. |
| T11.123.14 | exact-blocker | Protected upstream human proofs were not opened; beating human proofs requires an authorized jailed resource-comparison protocol/run, which is not possible here. |
| T11.123.15 | implemented-native-deterministic | Deterministic native benchmark corpus/report with limb width, node/instruction count, relationship/edges, expression depth, coefficient bits, sparse/dense structural systems, nonlinear/inductive structural obligations and slopes; tests regenerate/check digest. |
| T11.123.16 | implemented-native-gates-anchors | Constructor bound formula, pass/fail gates, anchored 2x/5x/10x/25x/50x/100x ladder from actually recorded receipt values, and >2x regression refusal gate; tests cover pass/fail. |
| T11.123.17 | implemented-literature-ledger | research/receipts/t11_123_17-literature-ledger.md records fetched sources, access status including 404/empty searches, and an ordered task ledger with honest statuses. |

