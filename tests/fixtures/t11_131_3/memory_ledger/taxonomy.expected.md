# Measurement taxonomy and matched methodology (T11.126.5)

- schema: `tekmerion.measurement-taxonomy/v1`
- generated_by: `tools/memory_ledger.py`
- task: `T11.123.2`
- calibration: aggregate probe/cgroup/failure-probe evidence only; no answer text, no protected proof paths

## Principles

- Mathematical complexity (term/DAG node counts, sharing ratios) is measured from the term walk at probe markers and is never inferred from RSS, PSS, cgroup or heap bytes.
- GC reclaim (live_words dropping after a major/full GC) is a heap-liveness observation and is not OS memory return; reserved OCaml heap, process RSS/PSS and cgroup memory peak are tracked separately.
- All performance claims require matched workload (task, arch, op, limb width, instruction count), matched instrumentation (probe source, marker patch profile, options) and matched compile-memory policy (effective OCAMLPARAM register-allocator/flags).
- Unavailable fields are represented as value=null with status=unavailable and a reason; they are never fabricated, zero-filled or silently substituted from another metric.
- OS/cgroup high-water marks include compile-stage and wrapper processes as well as the measured runtime; phase attribution requires the compile/runtime logs and is not inferred from a single total.
- Runtime-stage cgroup memory is a separate sampled metric (maximum memory.current after the capture build/link boundary), is never inferred from the whole-run cgroup peak, and is compared only through the explicit supplemental runtime-stage gate scope; missing or stale stage attribution fails closed as not_comparable.

## Field definitions

| field | unit | source kind | definition | semantics | comparable across runs |
|---|---|---|---|---|---|
| `peak_rss_kb` | kB | marker | Maximum process resident set size (VmRSS) observed at TEK_MEM probe markers. | Marker aggregate of /proc/self/status VmRSS at probe instants for the measured process only. It is not a continuous sampler, does not include child/compiler processes, and can miss a transient peak between markers. | True |
| `peak_pss_kb` | kB | marker | Maximum proportional set size (Pss) observed at TEK_MEM probe markers. | Marker aggregate of /proc/self/smaps_rollup Pss at probe instants; shared pages are divided proportionally among sharers. It measures current process residency attribution, not retained heap ownership and not cgroup peak. | True |
| `cgroup_memory_peak_bytes` | bytes | cgroup | Cgroup v2 memory high-water mark (memory.peak) for the wrapper cgroup scope. | Whole-scope high-water mark reported by the cgroup memory controller and/or the 1 s rss_summary max_peak_bytes; includes page cache charged to the cgroup and all processes in the scope (compiler, wrapper, proof runtime). It is not process RSS and its time attribution requires the compile/runtime logs. | True |
| `runtime_stage_cgroup_peak_bytes` | bytes | cgroup | Maximum sampled cgroup v2 memory.current strictly after the capture build/link boundary (runtime stage). | Maximum of rss_sampler cgroup memory.current samples whose epoch_s is greater than the capture/sealed.exe link-completion mtime, as recorded in parsed.rss_stage_attribution.runtime_stage_max_current_bytes. It excludes the harness compile stage by construction but is sampled at the 1 s interval and can miss sub-second peaks; it is not the cumulative whole-run memory.peak_bytes high-water mark. It is unavailable for measurements that do not carry valid stage attribution; no value is inferred from the overall cgroup peak or marker data. | True |
| `live_ocaml_heap_bytes` | bytes | marker | Maximum live OCaml heap (Gc live words * word bytes) observed at TEK_MEM probe markers. | Marker aggregate. When a full major GC live measurement is present (gc_full_live_bytes from Gc.stat().live_words) that peak is preferred; otherwise the quick Gc.quick_stat().live_words peak is reported and labelled. This is the reachable OCaml heap at the marker, not reserved heap capacity and not OS RSS. | True |
| `reserved_ocaml_heap_bytes` | bytes | marker | Maximum reserved OCaml major heap size (Gc heap_words * word bytes) observed at TEK_MEM probe markers. | Marker aggregate of Gc.quick_stat().heap_words * word bytes, i.e. the major heap capacity reserved by the OCaml runtime including free/fragmented words. It is larger than the live set and is separate from process RSS/PSS and OS page return. | True |
| `cumulative_allocations_bytes` | bytes | aggregate | Cumulative OCaml mutator allocation bytes over the measured marker span (last gc_alloc_bytes minus first gc_alloc_bytes). | Aggregate delta of the monotonic GC allocation counter between the first and last TEK_MEM markers. It includes transient garbage that was reclaimed during the run; it is not live heap and not OS memory. Process-start cumulative counter values are recorded as details. | True |
| `post_failure_live_heap_bytes` | bytes | failure_probe | Live OCaml heap measured by a dedicated probe after a failed construction/proof attempt. | Post-failure probe field (immediate quick live heap and/or full-GC live heap after failure). The standard TEK_MEM marker stream does not emit a post-failure probe, so the field is unavailable/null for normal workload measurements unless a structured post_failure record is present. | True |
| `post_failure_rss_kb` | kB | failure_probe | Process RSS (VmRSS) measured by a dedicated probe after a failed construction/proof attempt. | Post-failure probe process RSS. It is separate from GC live-heap reclaim and from cgroup peak; unavailable/null when the failure probe does not read /proc/self/status. | True |
| `mathematical_node_count` | nodes_and_ratio | marker | Term-DAG node counts and sharing ratios reachable from probe roots at the peak-unique-nodes TEK_MEM marker. | Value object {unique_nodes, total_nodes, sharing_ratio, byte_sharing_ratio}: unique physical DAG nodes, tree-expansion nodes without sharing, total_nodes/unique_nodes and tree_bytes/shared_bytes. Measured by the probe term walk, not by memory accounting. | True |

## Measured values

### toy (`arm.toy.TOY_CORRECT`)

- measurement: `tests/fixtures/t11_131_3/memory_ledger/measurement_a.json` sha256=`44636e2474a5616210a546ce151c0b913782f5def8e8aa3d74f9c2120aaf9815` bytes=12083
- compile_memory_policy: recorded=False ocamlparam=`None` interpretation=`unrecorded_legacy_default_flags`
- taxonomy validation: ok=True problems=[]

| field | value | unit | status | source kind | phase | source | provenance / details |
|---|---|---|---|---|---|---|---|
| `peak_rss_kb` | 1060 | kB | measured | marker | answer_end | max TEK_MEM rss_kb (/proc/self/status VmRSS at markers) | `{"details": {"marker_rss_kb": 1060, "sampling_scope": "process marker only; excludes compiler/child processes and cgroup total"}, "provenance": {"label": "phase:answer_end", "phase": "answer_end", "seq": 6}}` |
| `peak_pss_kb` | 954 | kB | measured | marker | answer_end | max TEK_MEM pss_kb (/proc/self/smaps_rollup Pss at markers) | `{"details": {"marker_pss_kb": 954, "pss_anon_kb": null, "pss_file_kb": null}, "provenance": {"label": "phase:answer_end", "phase": "answer_end", "seq": 6}}` |
| `cgroup_memory_peak_bytes` | 1000000 | bytes | measured | cgroup | whole_run_cgroup_high_water | cgroup memory.peak / rss_summary.max_peak_bytes | `{"details": {"cap_decision": "none", "cap_memory_max_bytes": 2147483648, "cap_memory_peak_bytes": 1000000, "includes_compile_stage": true, "includes_page_cache": true, "rss_summary_max_current_bytes": 560000, "rss_summary_max_peak_bytes": 560000}, "provenance": {"cgroup_cap_line": "cap_rss.sh: cgroup=/test rss_cap_bytes=2147483648 rss_cap=2G rc=0 memory.max=2147483648 memory.swap.max=0 memory.peak_bytes=1000000 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 decision=none rlimit_as=unlimited", "cgroup_cap_source": "capture", "rss_log_path": null, "rss_log_sha256": null, "rss_samples": 10}}` |
| `runtime_stage_cgroup_peak_bytes` | unavailable: missing parsed.rss_stage_attribution | bytes | unavailable | cgroup | runtime_stage_after_compile_boundary | parsed.rss_stage_attribution.runtime_stage_max_current_bytes not available | `{"details": null, "provenance": {"boundary_epoch_s": null, "boundary_source": null, "compile_stage_max_current_bytes": null, "compile_stage_peak_bytes": null, "compile_stage_samples": null, "first_runtime_sample_peak_bytes": null, "overall_cgroup_peak_bytes": 1000000, "peak_stage": null, "runtime_stage_cumulative_peak_bytes": null, "runtime_stage_samples": null, "schema": null, "source_field": "parsed.rss_stage_attribution.runtime_stage_max_current_bytes", "stage_attribution_input": null}}` |
| `live_ocaml_heap_bytes` | 2800000 | bytes | measured | marker | bridge_final_justification | max TEK_MEM full-GC live heap (Gc.stat live_words) preferred, else quick_stat live_words | `{"details": {"gc_reclaim_is_not_os_return": "a full-GC live drop is GC reclaim; RSS/cgroup/OS return is tracked separately", "peak_live_bytes_full_gc": 2800000, "peak_live_bytes_quick": 3200000, "preferred_live_source": "full_gc"}, "provenance": {"label": "bridge:combined", "phase": "bridge_final_justification", "seq": 5}}` |
| `reserved_ocaml_heap_bytes` | 23200 | bytes | measured | marker | answer_end | max TEK_MEM gc_heap_bytes (Gc.quick_stat().heap_words * word bytes) | `{"details": {"gc_free_words_at_marker": null, "gc_top_heap_bytes_at_marker": null, "note": "reserved major-heap capacity including free/fragmented words; separate from live heap and OS RSS/PSS"}, "provenance": {"label": "phase:answer_end", "phase": "answer_end", "seq": 6}}` |
| `cumulative_allocations_bytes` | 5000000 | bytes | measured | aggregate | span_first_to_last_marker | last-first marker gc_alloc_bytes delta (cumulative GC allocation counter) | `{"details": {"cumulative_alloc_bytes_end": 6000000, "cumulative_alloc_bytes_start": 1000000, "scope": "marker-span delta; includes transient garbage; not live heap or OS memory"}, "provenance": {"first_marker": {"label": "phase:answer_start", "phase": "setup_rewrite", "seq": 1}, "last_marker": {"label": "phase:answer_end", "phase": "answer_end", "seq": 6}}}` |
| `post_failure_live_heap_bytes` | unavailable: standard TEK_MEM marker stream does not emit a post-failure probe; no structured post_failure record present | bytes | unavailable | failure_probe | post_failure | no structured post_failure record in measurement | `{"details": null, "provenance": {}}` |
| `post_failure_rss_kb` | unavailable: no post-failure RSS reading in this measurement record (the standard marker stream and failed_proof_heap_probe do not read /proc/self/status RSS) | kB | unavailable | failure_probe | post_failure | no structured post_failure RSS record in measurement | `{"details": null, "provenance": {}}` |
| `mathematical_node_count` | {"byte_sharing_ratio": 2.0, "sharing_ratio": 2.0, "total_nodes": 212, "unique_nodes": 106} | nodes_and_ratio | measured | marker | answer_end | TEK_MEM term-DAG walk at peak unique_nodes marker | `{"details": {"max_sharing_ratio_across_markers": 2.0, "max_total_nodes_across_markers": 212, "not_inferred_from_rss": true}, "provenance": {"label": "phase:answer_end", "phase": "answer_end", "seq": 6}}` |

## Auxiliary failure-probe evidence

- path: `tests/fixtures/t11_131_3/memory_ledger/failure_probe.txt` sha256=`941663ea46ea4491449d248bf6d7edb5e1ba184f00ddf26b2a502e5239318248` bytes=122
- note: CASE lines parsed read-only from the existing failure probe receipt; *_gb values are printed by the probe to 3 decimals and bytes are approximate (GiB * 1073741824). The probe records OCaml heap/live words but not post-failure RSS, so post_failure_rss_kb is unavailable there.

| case | raw fields | derived bytes (approx) |
|---|---|---|
| `nvars=2,nassms=1` | `{"live_heap_gb": 1.5, "nassms": 1, "nvars": 2, "outcome": "failed", "rss_kb": 1234}` | `{"live_heap_gb_bytes_approx": 1610612736}` |
| `tag2` | `{"heap_gb": 0.25, "nassms": 2, "nvars": 3, "outcome": "ok", "tag": "tag2"}` | `{"heap_gb_bytes_approx": 268435456}` |

## Limits

- Taxonomy values are extracted from aggregate measurement JSON only; answer text and protected proof paths are never read.
- Unavailable fields are honest nulls with explicit reasons and are not inferred from RSS/cgroup/heap numbers.
- Post-failure live heap and RSS require a dedicated failure probe record; normal TEK_MEM marker streams do not emit one.
- Matched performance claims require the same workload, instrumentation signature (including compile-memory policy) and valuation methodology.
