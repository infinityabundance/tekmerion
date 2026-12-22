# T11.123 memory-efficiency native benchmark report

- Schema: `tekmerion.memory-efficiency/1`
- Task: `T11.123`
- Report digest: `ee5739ebd0f9c4a70622426dc4e5b20a4354785cef4e0e86a48ccb3848d411b2`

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

## Programme status and blockers (T11.123.17)

| item | status | note |
| --- | --- | --- |
| T11.123.3 | implemented-native-measured | src/tools/memory_efficiency/dag.rs: canonical hash-consed DAG, compact NodeId, persistent state, bounded interning/compaction, compact snapshot, certified transformations, exact accounting; tests and report rows present. |
| T11.123.4 | implemented-native-measured | src/tools/memory_efficiency/liveness.rs: last-use, peak live state, minimum frontier, streaming reclamation replay, bounded cache, phase arena; tests and report rows present. |
| T11.123.5 | partial-existing-benches-reused | Existing sparse/tiered arithmetic tools/receipts (xcii733, xcii737) are not duplicated here; structural sparse/dense scaling is reported, but no new compact exact arithmetic kernel was added. |
| T11.123.6 | partial | Sharing/compact DAG representation and scaling for expression depth are measured native-prototype mechanisms; no emitter symbolic-expression explosion fix was attempted. |
| T11.123.7 | partial | Streaming DAG replay and structural certificate validation are implemented in the Rust prototype; HOL proof construction/replay redesign is not done. |
| T11.123.8 | exact-blocker | Profiling stock HOL Light/OCaml requires a HOL Light build/profile run not authorized/performed in this brief; existing Stage 0 receipt t11_123_1-tomont-memory-diagnosis.md is the recorded evidence. |
| T11.123.9 | blocked-active-wip | tools/bridge_fwd_mont.ml and related root-elimination WIP must not be modified by this brief; no emitted-answer refreeze/re-emission was performed. Existing T11.123.9 receipt remains the recorded result. |
| T11.123.10 | implemented-native-prototype | Modeled space certificate derivation and fail-closed admission gate in Rust; tightness measured on native workloads. Explicitly not wired to emitted HOL Light proofs and not a process-RSS bound. |
| T11.123.11 | implemented-native-rust-path-partial-emitted | Sethi-Ullman/greedy/exact scheduler integrated into the Rust DAG planning/replay path and tested; emitted OCaml script order integration is blocked by the active T11.123.9 WIP and refreeze authorization. |
| T11.123.12 | exact-blocker | Reflective arithmetic inside stock HOL Light requires a formal HOL soundness proof and stock-HOL integration resources outside this brief; not attempted and not claimed. |
| T11.123.13 | partial-exact-blocker | Existing Rust native checker src/native/check.rs (five-rule trusted calculus) was inspected; a new maximal-sharing second kernel with agreement tests against stock HOL Light is not feasible in this brief (resource/trusted-base decision and HOL running required). |
| T11.123.14 | exact-blocker | Protected upstream human proofs were not opened; beating human proofs requires an authorized jailed resource-comparison protocol/run, which is not possible here. |
| T11.123.15 | implemented-native-deterministic | Deterministic native benchmark corpus/report with limb width, node/instruction count, relationship/edges, expression depth, coefficient bits, sparse/dense structural systems, nonlinear/inductive structural obligations and slopes; tests regenerate/check digest. |
| T11.123.16 | implemented-native-gates-anchors | Constructor bound formula, pass/fail gates, anchored 2x/5x/10x/25x/50x/100x ladder from actually recorded receipt values, and >2x regression refusal gate; tests cover pass/fail. |
| T11.123.17 | implemented-literature-ledger | research/receipts/t11_123_17-literature-ledger.md records fetched sources, access status including 404/empty searches, and an ordered task ledger with honest statuses. |

