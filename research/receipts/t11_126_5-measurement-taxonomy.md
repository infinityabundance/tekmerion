# T11.126.5 — Measurement taxonomy and matched methodology

- **Date:** 2026-12-20
- **Task:** T11.126.5 (P0) — measurement taxonomy and matched methodology as
  permanent acceptance requirements.
- **Base when the work started:** `staging` at `494f4eed` (working tree edits
  only; git/publishing is handled by the orchestrator).
- **Constraints observed:** no answer text, protected proof path,
  `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or `.bench/toplevel-thms/*.ml`
  was read, listed or modified; `research/axis-a/proof-consultations.jsonl`
  remains 0 lines; the pinned pre-programme baseline
  `PINNED_BASELINES["dev_real_p384"]` (404,275,200 B cgroup peak, sha256
  `bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`) was not
  moved or weakened; historical/frozen/sealed receipts and generated
  `research/axis-a/*` ledgers/dashboards were not modified; one heavy process
  ran at a time through `tools/cap.sh`; the matched old-answer run used outer
  cap 4G, harness cap 2G, inner timeout 480, outer timeout 600.
- **Evidence directory:** `research/receipts/t11_126_5-measurements/` (all blobs
  below 8,388,608 B; largest is `dev_real_p384_old_linscan_matched.json` at
  2,111,180 B, sha256
  `c23acd5f7b8b4d50f033148fd527f6a381565e1073cd5a21c5f12788dbecb067`).

## Files changed

| File | Change |
|---|---|
| `tools/memory_ledger.py` | Added `TAXONOMY_SCHEMA`, `TAXONOMY_PRINCIPLES`, `TAXONOMY_FIELDS` / `TAXONOMY_FIELD_ORDER`, `extract_measurement_taxonomy`, `validate_taxonomy_workload`, `validate_taxonomy_report`, `taxonomy_comparability`, `build_taxonomy_report`, `summarize_failure_probe`, `render_taxonomy_markdown`, and the `taxonomy` CLI subcommand; added `compile_memory_policy_signature` / `compile_memory_policy_info` and included the recorded effective compile-memory policy in `instrumentation_signature`; `gate_measurements` now fails closed on compile-policy mismatches and taxonomy schema problems, records `comparison_mode`, `compile_memory_policy`, `taxonomy` and `comparability_reasons`, and supports the explicit supplemental `--matched-policy-comparison` mode while keeping the permanent pin; `validate_ledger` validates optional taxonomy entries; gate/adjudicate wire `ComparisonRefusalError`. |
| `tools/tomont_memory_diagnosis.py` | `run_capture` records the effective `OCAMLPARAM` passed to the capture subprocess and `meta.compile_memory_policy` records `effective_ocamlparam` alongside the declared policy; no proof semantics changed. |
| `tests/test_memory_ledger.py` | Added tests for taxonomy extraction/validation, honest unavailable fields and non-inference of node count from RSS, compile-policy comparability refusal, pin preservation with a mismatched candidate policy, matched-policy comparison mode and its refusal paths, and a structured post-failure record. |
| `research/receipts/t11_126_5-measurement-taxonomy.md` | This receipt. |
| `research/receipts/t11_126_5-measurements/` | Compact evidence, index in the receipt index file `t11_126_5_summary.json` and files listed below. |

`tools/tomont_memory_probe.ml`, `tools/cap.sh`, `tools/cap_rss.sh`,
`tools/rss_sampler.py`, `tools/bridge_fwd_mont.ml`, `tools/bridge.ml`,
`PINNED_BASELINES`, gate thresholds and proof code were not changed.

## 1. Explicit measurement taxonomy

`tools/memory_ledger.py` defines `TAXONOMY_SCHEMA =
"tekmerion.measurement-taxonomy/v1"` with named fields, units, definitions,
semantics, source kinds, comparability requirements and cautions. The
`taxonomy` subcommand extracts the taxonomy from raw measurement JSON, validates
it, and renders JSON/Markdown reports.

Principles encoded in the taxonomy:

- Mathematical complexity (term/DAG node counts, sharing ratios) is measured
  from the term walk at probe markers and is never inferred from RSS, PSS,
  cgroup or heap bytes.
- GC reclaim (live_words dropping after a major/full GC) is a heap-liveness
  observation and is not OS memory return; reserved OCaml heap, process
  RSS/PSS and cgroup memory peak are tracked separately.
- All performance claims require matched workload (task, arch, op, limb width,
  instruction count), matched instrumentation (probe source, marker patch
  profile, options) and matched compile-memory policy (effective OCAMLPARAM
  register-allocator/flags).
- Unavailable fields are represented as `value=null` with
  `status=unavailable` and a reason; they are never fabricated, zero-filled or
  silently substituted from another metric.
- OS/cgroup high-water marks include compile-stage and wrapper processes as
  well as the measured runtime; phase attribution requires the compile/runtime
  logs and is not inferred from a single total.

Field specifications (verbatim field/unit/source-kind/comparable summary; full
definitions and semantics are in `measurements/taxonomy_report.md` and
`measurements/taxonomy_report.json`):

| field | unit | source kind | definition | comparable across runs |
|---|---|---|---|---|
| `peak_rss_kb` | kB | marker | Maximum process resident set size (VmRSS) observed at TEK_MEM probe markers. | True under matched workload/instrumentation/compile policy |
| `peak_pss_kb` | kB | marker | Maximum proportional set size (Pss) observed at TEK_MEM probe markers. | True under matched workload/instrumentation/compile policy |
| `cgroup_memory_peak_bytes` | bytes | cgroup | Cgroup v2 memory high-water mark (memory.peak) for the wrapper cgroup scope. | True under same cgroup cap/scope/policy and compile policy |
| `live_ocaml_heap_bytes` | bytes | marker | Maximum live OCaml heap (Gc live words * word bytes) observed at TEK_MEM probe markers; full-GC live preferred else quick. | True under matched workload/instrumentation/GC options/compile policy |
| `reserved_ocaml_heap_bytes` | bytes | marker | Maximum reserved OCaml major heap size (Gc heap_words * word bytes) observed at TEK_MEM probe markers. | True under matched workload/instrumentation/GC options/compile policy |
| `cumulative_allocations_bytes` | bytes | aggregate | Cumulative OCaml mutator allocation bytes over the measured marker span (last `gc_alloc_bytes` minus first `gc_alloc_bytes`). | True under matched workload/instrumentation/options/compile policy |
| `post_failure_live_heap_bytes` | bytes | failure_probe | Live OCaml heap measured by a dedicated probe after a failed construction/proof attempt. | True under matched failure-probe workload/probe/policy |
| `post_failure_rss_kb` | kB | failure_probe | Process RSS (VmRSS) measured by a dedicated probe after a failed construction/proof attempt. | True under matched failure-probe workload/probe/policy |
| `mathematical_node_count` | nodes_and_ratio | marker | Term-DAG node counts and sharing ratios reachable from probe roots at the peak-unique-nodes TEK_MEM marker (`unique_nodes`, `total_nodes`, `sharing_ratio`, `byte_sharing_ratio`). | True under matched workload/roots/instrumentation/options/compile policy |

### Current measured values (from the taxonomy report)

Generated by:

```bash
python3 tools/memory_ledger.py taxonomy \
  --measurement research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json \
  --measurement research/receipts/t11_124_3-measurements/dev_real_p384_current.json \
  --measurement research/receipts/t11_126_3-measurements/dev_real_p384.json \
  --measurement research/receipts/t11_126_5-measurements/dev_real_p384_old_linscan_matched.json \
  --failure-probe research/receipts/t11_124_3-measurements/failed_proof_heap_probe_single.out \
  --out-json .bench/t11_126_5/taxonomy_report.json \
  --out-md .bench/t11_126_5/taxonomy_report.md
```

Actual output (`measurements/taxonomy_report.stdout`):

```text
memory_ledger: taxonomy=ok workloads=4 fields=9 bytes=46274 sha256=17e66f62eaf936524cd1aa9ef0a4b333ca22f380c0af3248135c53fce3892f80
```

Exact values from `measurements/taxonomy_report.json` / `t11_126_5_summary.json`:

| field | pinned old matched (unrecorded default flags) | T11.124.3 current (unrecorded default flags) | T11.126.3 current linscan witness | T11.126.5 old answer linscan matched |
|---|---:|---:|---:|---:|
| `peak_rss_kb` | 237,560 kB | 237,588 kB | 239,992 kB | 238,788 kB |
| `peak_pss_kb` | 234,774 kB | 234,805 kB | 237,260 kB | 236,027 kB |
| `cgroup_memory_peak_bytes` | 404,275,200 B | 458,412,032 B | 349,376,512 B | 269,930,496 B |
| `live_ocaml_heap_bytes` | 105,262,376 B | 105,265,376 B | 105,298,680 B | 105,262,344 B |
| `reserved_ocaml_heap_bytes` | 182,217,720 B | 181,529,592 B | 180,939,768 B | 181,857,272 B |
| `cumulative_allocations_bytes` | 23,175,948,472 B | 23,176,142,560 B | 24,415,643,376 B | 23,175,939,600 B |
| `post_failure_live_heap_bytes` | unavailable (null) | unavailable (null) | unavailable (null) | unavailable (null) |
| `post_failure_rss_kb` | unavailable (null) | unavailable (null) | unavailable (null) | unavailable (null) |
| `mathematical_node_count` unique/total/sharing | 42,390 / 161,794 / 3.816796 | 42,390 / 161,794 / 3.816796 | 42,410 / 161,824 / 3.815704 | 42,390 / 161,794 / 3.816796 |

For every standard marker measurement the post-failure fields are honest
unavailable/null with the recorded reasons:

- `post_failure_live_heap_bytes`: `standard TEK_MEM marker stream does not emit
  a post-failure probe; no structured post_failure record present`.
- `post_failure_rss_kb`: `no post-failure RSS reading in this measurement record
  (the standard marker stream and failed_proof_heap_probe do not read
  /proc/self/status RSS)`.

A structured `post_failure` record is supported for future dedicated probes:
`extract_measurement_taxonomy` reads `meta.post_failure` /
`parsed.post_failure` (`live_heap_bytes` / `live_heap_after_full_gc_bytes`,
`reserved_heap_bytes`, `rss_kb`, `source`, `phase`) and reports it as measured
with provenance; a synthetic unit test covers this and the validation rejects
missing/mismatched fields or fabricated unavailable values.

### Auxiliary failed-proof probe evidence (not a workload marker run)

The existing compact receipt
`research/receipts/t11_124_3-measurements/failed_proof_heap_probe_single.out`
(sha256 `b7adf3a2f782f8e27a6856aff8126adf06a4a55ea15407a3f5aba1e6ef63de29`,
170,220 B) was parsed read-only for `CASE` lines. It is a synthetic failed-proof
probe, not the `dev_real_p384` workload, and reports GiB to 3 decimals; derived
bytes are approximate:

| case | raw fields | derived bytes (approx) |
|---|---|---|
| `nvars=4,nassms=20` | `{"after_full_gb": 0.039, "after_full_quick_gb": 0.039, "fail_str_len": 1169, "heap_gb": 0.074, "nassms": 20, "nvars": 4, "outcome": "Failure", "quick_gb": 0.04, "wall": 0.016}` | `{"after_full_gb_bytes_approx": 41875931, "after_full_quick_gb_bytes_approx": 41875931, "heap_gb_bytes_approx": 79456895, "quick_gb_bytes_approx": 42949673}` |
| `nvars=5,nassms=30` | `{"after_full_gb": 0.039, "after_full_quick_gb": 0.039, "fail_str_len": 1735, "heap_gb": 1.378, "nassms": 30, "nvars": 5, "outcome": "Failure", "quick_gb": 1.365, "wall": 10.983}` | `{"after_full_gb_bytes_approx": 41875931, "after_full_quick_gb_bytes_approx": 41875931, "heap_gb_bytes_approx": 1479616233, "quick_gb_bytes_approx": 1465657590}` |

The probe records quick/full OCaml live/heap words but not RSS; consistent with
the taxonomy cautions, GC live-heap reclaim after failure (1.365 GiB quick to
0.039 GiB after full GC) is not evidence of OS RSS return, and `post_failure_rss_kb`
remains unavailable until a dedicated probe reads `/proc/self/status`.

## 2. Permanent gate: compile-memory policy and matched methodology

`instrumentation_signature(meta)` now includes
`compile_memory_policy` (canonical effective `OCAMLPARAM`) whenever the
measurement records `meta.compile_memory_policy`. Legacy measurements without
that key keep the previous signature shape (so the committed ledger rebuild test
remains byte-stable), and are classified explicitly as
`unrecorded_legacy_default_flags`. A legacy default-flags baseline and an
explicit `_,linscan=1` candidate therefore have different signatures and the
gate fails closed as `not_comparable` instead of silently calling them matched.
`compile_memory_policy_info` reports recorded/unrecorded state, canonical
normalization, interpretation, declared/effective values and scope.

Gate outputs now include `comparison_mode`, `instrumentation.compile_memory_policy`
(baseline, candidate, matched, classification), `comparable_reasons` (named
`comparability_reasons`), and the full taxonomy comparability block
(`taxonomy.fields`, measured-in-both and both-unavailable field lists,
schema problems). A taxonomy schema problem makes the gate not comparable. The
pinned baseline is still verified content-sha256 and metric-by-metric; the
permanent pin remains `research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json`
sha256 `bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`
with `peak_cgroup_bytes=404275200`.

### Classification of existing baseline/candidate pairs (verbatim commands/outputs)

Pinned baseline vs the T11.126.3 `-linscan` witness:

```bash
python3 tools/memory_ledger.py gate \
  --candidate-measurement research/receipts/t11_126_3-measurements/dev_real_p384.json \
  --out-json .bench/t11_126_5/gate_pinned_vs_linscan_witness.json
```

Actual output (`measurements/gate_pinned_vs_linscan_witness.stdout`, exit 3):

```text
memory_ledger: gate=not_comparable comparable=False matched_workload=True matched_instrumentation=False comparison_mode=permanent_pin compile_policy=mismatch_recorded_vs_unrecorded sha256=6b21959b7dc7820aff532c592a6559e3818b496873eb10851904c016407201f8
rc=3
```

`adjudicate --gate` (`measurements/gate_pinned_vs_linscan_witness.adjudicate.stdout`):

```text
memory_ledger: adjudicate=ok gate_overall=not_comparable matched=True inspector=True
rc=0
```

Reason recorded: `compile_memory_policy_mismatch:
baseline=unrecorded_legacy_default_flags candidate=explicit_ocamlparam:_,linscan=1`.
Computed metric ratios (reported but not comparable): `peak_live_bytes`
1.000345, `peak_rss_kb` 1.010237, `allocated_in_run_bytes` 1.053491,
`peak_cgroup_bytes` 0.864205, `peak_sharing_ratio` 0.999714. The permanent pin
expected metrics were unchanged (`peak_cgroup_bytes=404275200`).

Pinned baseline vs the earlier unrecorded default-flags current witness
(T11.124.3; both sides unrecorded legacy default flags):

```bash
python3 tools/memory_ledger.py gate \
  --baseline-measurement research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json \
  --candidate-measurement research/receipts/t11_124_3-measurements/dev_real_p384_current.json \
  --out-json .bench/t11_126_5/gate_pinned_vs_default_current.json
```

Actual output (`measurements/gate_pinned_vs_default_current.stdout`, exit 1):

```text
memory_ledger: gate=fail comparable=True matched_workload=True matched_instrumentation=True comparison_mode=permanent_pin compile_policy=both_unrecorded_legacy_default_assumed sha256=793a739cc8ced35c6e4bf45225a39cd0319ee8dd0c621f0f9ccf9adc88c90c62
rc=1
```

Metrics: `peak_live_bytes` 105,262,376 -> 105,265,376 (1.000029 pass),
`peak_rss_kb` 237,560 -> 237,588 (1.000118 pass), `allocated_in_run_bytes`
23,175,948,472 -> 23,176,142,560 (1.000008 pass), `peak_cgroup_bytes`
404,275,200 -> 458,412,032 (**1.133911 fail**), `peak_sharing_ratio` 3.816796 ->
3.816796 (1.0 pass).

Pinned baseline vs the pinned receipt itself (both unrecorded) remains a matched
pass, exercised by `test_gate_pins_dev_real_p384_baseline` and
`test_pinned_pin_preserved_and_matched_policy_pair`. A candidate whose explicit
policy is `_,linscan=1` while the baseline is unrecorded is refused as not
comparable (exit 3), tested directly.

## 3. Matched old-answer comparison under `OCAMLPARAM=_,linscan=1`

### Availability

The historical pre-programme disposable phase answer remains available at
`.bench/t11_123_1/dev_run/phase.answer`; checked by size/hash only, no answer
text was read or printed (`measurements/old_phase_answer_identity.txt`):

```text
.bench/t11_123_1/dev_run/phase.answer 430669 bytes
860fbac5c2541b411bcef6c3400ca8784455726a90841f64037969e327356d39  .bench/t11_123_1/dev_run/phase.answer
```

It was re-run with the current harness and probe, using `--phase-answer` and
the harness's compile-memory policy `OCAMLPARAM=_,linscan=1`. The existing
legacy anchors preserve the old proof path; the patched answer sha256
`0190fd3b5a849257527d77a338b5f9e9346ec62a749b501e5e26a7fbdd34ea90`
(435,334 B) matches the pinned old matched run, the probe source sha256 is
`606d4223a61283fe6f693f0f19c3fe3631e4307f9715fdd9d93587d76f86faa5`, the
29-entry marker profile matches, the verdict is `checked=True` with conclusion
sha256 `0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210`,
and 320 markers / 2,500 object records were emitted.

### Host memory before the matched run

`free -g` actual output (`measurements/free_before_old_linscan.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          50          15           0          60          75
Swap:            125           0         124
```

### Exact command and actual output

```bash
tools/cap.sh --timeout 750 4G -- python3 tools/tomont_memory_diagnosis.py \
  --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_126_5/old_linscan --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --phase-answer .bench/t11_123_1/dev_run/phase.answer \
  --out .bench/t11_126_5/old_linscan.json
```

Actual output (`measurements/old_linscan.stdout`):

```text
cap.sh: preflight memory available_gb=75 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_126_5/old_linscan.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=238788 gc_live_words=14003198 gc_heap_words=15256769 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=2899618 rc=0 sampled_group_peak_rss_kb=341124 max_process_vmhwm_kb=238788 elapsed_s=169.328
```

The measurement was copied to
`measurements/dev_real_p384_old_linscan_matched.json` (2,111,180 B, sha256
`c23acd5f7b8b4d50f033148fd527f6a381565e1073cd5a21c5f12788dbecb067`). Recorded
policy: `{"ocamlparam": "_,linscan=1", "effective_ocamlparam": "_,linscan=1",
"scope": "measurement harness sealed.ml compile/link only; answer bytes, probe
markers and kernel checks unchanged"}`. Compile cap line:
`cap.sh: group=2899872 rc=0 sampled_group_peak_rss_kb=251516
max_process_vmhwm_kb=213440 elapsed_s=5.143 rlimit_as=disabled`. Runtime cap
line: `cap.sh: group=2900573 rc=0 sampled_group_peak_rss_kb=238788
max_process_vmhwm_kb=238788 elapsed_s=162.608 rlimit_as=disabled`. The capture
log records `cap_rss.sh: WARNING: inherited RLIMIT_AS=4194304 is active` from the
outer 4G wrapper; the recorded cgroup `memory.peak_bytes` is 269,930,496 B,
`rss_summary.max_bytes` is 268,455,936 B, and the highest recorded process RSS
(`max_process_vmhwm_kb`) is 238,788 kB, all far below 4 GiB, so the inherited
address-space limit did not bind; `memory.peak_bytes` is recorded as
269,930,496 B with `memory.max=2147483648 memory.swap.max=0`.

### Matched-policy gate (old answer linscan vs current linscan witness)

Both measurements record the identical effective policy `_,linscan=1`; the
explicit `--matched-policy-comparison` mode is required because the permanent
pin must not be replaced by a supplemental baseline. The pin itself was
re-verified intact by the gate (`permanent_pin_verified=true`,
`permanent_pin.expected_metrics.peak_cgroup_bytes=404275200`). Command:

```bash
python3 tools/memory_ledger.py gate \
  --baseline-measurement research/receipts/t11_126_5-measurements/dev_real_p384_old_linscan_matched.json \
  --candidate-measurement research/receipts/t11_126_3-measurements/dev_real_p384.json \
  --matched-policy-comparison \
  --out-json .bench/t11_126_5/gate_old_linscan_vs_current_linscan.json
```

Actual output (`measurements/gate_old_linscan_vs_current_linscan.stdout`, exit 1):

```text
memory_ledger: gate=fail comparable=True matched_workload=True matched_instrumentation=True comparison_mode=matched_policy_pair compile_policy=matched sha256=252b7e435008973294f56f2633593bed106fd4a9a5274766b0dd340a614e9045
rc=1
```

Adjudication (`measurements/gate_old_linscan_vs_current_linscan.adjudicate.stdout`):

```text
memory_ledger: adjudicate=ok gate_overall=fail matched=True inspector=True
rc=0
```

Metrics (`measurements/t11_126_5_summary.json`):

| metric | old answer linscan | current linscan witness | ratio | gate |
|---|---:|---:|---:|---|
| `peak_live_bytes` | 105,262,344 | 105,298,680 | 1.000345 | pass |
| `peak_rss_kb` | 238,788 | 239,992 | 1.005042 | pass |
| `allocated_in_run_bytes` | 23,175,939,600 | 24,415,643,376 | 1.053491 | pass |
| `peak_cgroup_bytes` | 269,930,496 | 349,376,512 | **1.294320** | **fail** |
| `peak_sharing_ratio` | 3.816796 | 3.815704 | 0.999714 | pass |

**Outcome:** the matched run is available and completed (`checked=True`); under
the same compile policy the current witness still exceeds the old answer's
cgroup high-water mark by 1.294320× (> 1.10 factor), while live OCaml heap,
marker RSS, cumulative allocations and mathematical node counts/sharing ratio
are within the gate factors. The result is reported as a fail, not waived or
re-baselined. Precision next step: reproduce the current linscan witness under
the identical outer-wrapper/option set and attribute the cgroup/page-cache
gap (compile cap 251,516 kB old vs 261,796 kB current witness; cgroup high-water
269,930,496 B old vs 349,376,512 B current witness) between compile stage and
runtime; that is a measured target, not a claim about mathematical complexity.

### Trusted configuration / decision note

The permanent pin and trusted regression configuration remain unchanged: the
pin is still the pre-programme default-flags measurement at 404,275,200 B and
the default gate still enforces that pin (so a `-linscan` candidate is
`not_comparable` against it until a separate decision changes the trusted
configuration). No re-baseline was performed and no decision record is claimed
here. If the repository owner decides to make `OCAMLPARAM=_,linscan=1` the
trusted measurement configuration, the next step is a decision record plus a
new pin/receipt decision handled by the orchestrator; that would also require
re-measuring the pre-programme answer under the policy (this receipt supplies
that measurement for review but does not re-pin it).

## 4. Focused tests (verbatim)

Command:

```bash
python3 -m py_compile tools/memory_ledger.py tools/tomont_memory_diagnosis.py tests/test_memory_ledger.py && \
python3 -m unittest tests.test_memory_ledger tests.test_rss_sampler tests.test_bridge_fwd_cert tests.test_cap_rss -v
```

Actual output (full transcript in `measurements/tests_verbatim.txt`, exit 0):

```text
test_adjudicate_rejects_tampered_ledger (tests.test_memory_ledger.MemoryLedgerTest.test_adjudicate_rejects_tampered_ledger) ... ok
test_build_is_deterministic_and_accounts_objects_and_phases (tests.test_memory_ledger.MemoryLedgerTest.test_build_is_deterministic_and_accounts_objects_and_phases) ... ok
test_committed_ledger_if_present_is_fresh_and_valid (tests.test_memory_ledger.MemoryLedgerTest.test_committed_ledger_if_present_is_fresh_and_valid) ... ok
test_compile_memory_policy_adds_linscan_without_clobbering_ocamlparam (tests.test_memory_ledger.MemoryLedgerTest.test_compile_memory_policy_adds_linscan_without_clobbering_ocamlparam) ... ok
test_decision_0028_scope_and_authorization (tests.test_memory_ledger.MemoryLedgerTest.test_decision_0028_scope_and_authorization) ... ok
test_gate_compile_policy_and_taxonomy_classification (tests.test_memory_ledger.MemoryLedgerTest.test_gate_compile_policy_and_taxonomy_classification) ... ok
test_gate_pins_dev_real_p384_baseline (tests.test_memory_ledger.MemoryLedgerTest.test_gate_pins_dev_real_p384_baseline) ... ok
test_hotspot_classification_mechanisms (tests.test_memory_ledger.MemoryLedgerTest.test_hotspot_classification_mechanisms) ... ok
test_ledger_integration_references_existing_lifecycle_receipt (tests.test_memory_ledger.MemoryLedgerTest.test_ledger_integration_references_existing_lifecycle_receipt) ... ok
test_measurement_taxonomy_report_and_honest_unavailable (tests.test_memory_ledger.MemoryLedgerTest.test_measurement_taxonomy_report_and_honest_unavailable) ... ok
test_parse_objects_and_rss_summary (tests.test_memory_ledger.MemoryLedgerTest.test_parse_objects_and_rss_summary) ... ok
test_patch_compat_preserves_legacy_code_path (tests.test_memory_ledger.MemoryLedgerTest.test_patch_compat_preserves_legacy_code_path) ... ok
test_pinned_pin_preserved_and_matched_policy_pair (tests.test_memory_ledger.MemoryLedgerTest.test_pinned_pin_preserved_and_matched_policy_pair) ... ok
test_pinned_pre_programme_dev_real_p384_baseline (tests.test_memory_ledger.MemoryLedgerTest.test_pinned_pre_programme_dev_real_p384_baseline) ... ok
test_probe_patch_is_measurement_only_and_handles_all_anchors (tests.test_memory_ledger.MemoryLedgerTest.test_probe_patch_is_measurement_only_and_handles_all_anchors) ... ok
test_probe_source_has_required_accounting_fields (tests.test_memory_ledger.MemoryLedgerTest.test_probe_source_has_required_accounting_fields) ... ok
test_proof_consultations_log_stays_empty (tests.test_memory_ledger.MemoryLedgerTest.test_proof_consultations_log_stays_empty) ... ok
test_regression_gate_and_gate_adjudication (tests.test_memory_ledger.MemoryLedgerTest.test_regression_gate_and_gate_adjudication) ... ok
test_large_rss_and_long_span_preserved (tests.test_rss_sampler.RssSamplerTests.test_large_rss_and_long_span_preserved) ... ok
test_malformed_cgroup_and_unwritable_output_refuse (tests.test_rss_sampler.RssSamplerTests.test_malformed_cgroup_and_unwritable_output_refuse) ... ok
test_missing_cgroup_refused_without_output (tests.test_rss_sampler.RssSamplerTests.test_missing_cgroup_refused_without_output) ... ok
test_samples_cgroup_and_summarizes_curve (tests.test_rss_sampler.RssSamplerTests.test_samples_cgroup_and_summarizes_curve) ... ok
test_summarize_rejects_empty_or_malformed (tests.test_rss_sampler.RssSamplerTests.test_summarize_rejects_empty_or_malformed) ... ok
test_bool_fact_rows_and_inequalities_are_threaded (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_bool_fact_rows_and_inequalities_are_threaded) ... ok
test_bounded_binary_force_aggregate_is_generic_and_capped (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_bounded_binary_force_aggregate_is_generic_and_capped) ... ok
test_bridge_call_sites_route_through_dispatcher (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_bridge_call_sites_route_through_dispatcher) ... ok
test_certificate_block_is_generic (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_certificate_block_is_generic) ... ok
test_failed_proof_reclaims_transient_heap_and_bounds_message (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_failed_proof_reclaims_transient_heap_and_bounds_message) ... ok
test_force_atom_decides_outside_and_never_probes (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_force_atom_decides_outside_and_never_probes) ... ok
test_general_int_arith_only_behind_guard (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_general_int_arith_only_behind_guard) ... ok
test_guard_threshold_and_diagnostics (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_guard_threshold_and_diagnostics) ... ok
test_integer_rounding_and_decide_are_generic (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_integer_rounding_and_decide_are_generic) ... ok
test_linear_contradiction_is_bounded_and_fail_closed (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_linear_contradiction_is_bounded_and_fail_closed) ... ok
test_markers_unique (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_markers_unique) ... ok
test_selftest_assets (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_selftest_assets) ... ok
test_trace_harness_anchors_match_once (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_trace_harness_anchors_match_once) ... ok
test_word_linearisation_structural (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_word_linearisation_structural) ... ok
test_allocation_over_cap_is_oom_killed (tests.test_cap_rss.CapRssTests.test_allocation_over_cap_is_oom_killed) ... ok
test_arguments_and_exit_status_passthrough (tests.test_cap_rss.CapRssTests.test_arguments_and_exit_status_passthrough) ... ok
test_at_most_one_heavy_session (tests.test_cap_rss.CapRssTests.test_at_most_one_heavy_session) ... ok
test_decision_0026_authorizes_200g_cgroup_only (tests.test_cap_rss.CapRssTests.test_decision_0026_authorizes_200g_cgroup_only) ... ok
test_decision_authorizes_17g_up_to_28g (tests.test_cap_rss.CapRssTests.test_decision_authorizes_17g_up_to_28g) ... ok
test_decision_validation_fail_closed (tests.test_cap_rss.CapRssTests.test_decision_validation_fail_closed) ... ok
test_default_cap_is_6g (tests.test_cap_rss.CapRssTests.test_default_cap_is_6g) ... ok
test_invalid_limit_or_missing_command_refused (tests.test_cap_rss.CapRssTests.test_invalid_limit_or_missing_command_refused) ... ok
test_legacy_as_cap_is_not_applied_as_rlimit_as (tests.test_cap_rss.CapRssTests.test_legacy_as_cap_is_not_applied_as_rlimit_as) ... ok
test_nested_cap_sh_under_cap_rss_has_no_rlimit_as (tests.test_cap_rss.CapRssTests.test_nested_cap_sh_under_cap_rss_has_no_rlimit_as) ... ok
test_nested_cap_sh_under_cap_rss_still_enforces_cgroup_oom (tests.test_cap_rss.CapRssTests.test_nested_cap_sh_under_cap_rss_still_enforces_cgroup_oom) ... ok
test_normal_cap_sh_ignores_invalid_inherited_contract (tests.test_cap_rss.CapRssTests.test_normal_cap_sh_ignores_invalid_inherited_contract) ... ok
test_normal_cap_sh_still_applies_rlimit_as (tests.test_cap_rss.CapRssTests.test_normal_cap_sh_still_applies_rlimit_as) ... ok
test_outer_group_sampler_sees_nested_cap_session (tests.test_cap_rss.CapRssTests.test_outer_group_sampler_sees_nested_cap_session) ... ok
test_refuses_above_16g_without_decision_and_above_28g_always (tests.test_cap_rss.CapRssTests.test_refuses_above_16g_without_decision_and_above_28g_always) ... ok
test_refuses_limit_above_16g (tests.test_cap_rss.CapRssTests.test_refuses_limit_above_16g) ... ok
test_rss_log_samples_once_per_second_and_reports_peak (tests.test_cap_rss.CapRssTests.test_rss_log_samples_once_per_second_and_reports_peak) ... ok
test_rss_log_survives_workload_oom_and_records_final_sample (tests.test_cap_rss.CapRssTests.test_rss_log_survives_workload_oom_and_records_final_sample) ... ok
test_rss_log_unwritable_refuses_before_command (tests.test_cap_rss.CapRssTests.test_rss_log_unwritable_refuses_before_command) ... ok
test_small_allocation_succeeds_under_128m (tests.test_cap_rss.CapRssTests.test_small_allocation_succeeds_under_128m) ... ok
test_standalone_cap_rss_keeps_3x_preflight_fail_closed (tests.test_cap_rss.CapRssTests.test_standalone_cap_rss_keeps_3x_preflight_fail_closed) ... ok
test_unavailable_enforcement_refuses_without_running (tests.test_cap_rss.CapRssTests.test_unavailable_enforcement_refuses_without_running) ... ok

----------------------------------------------------------------------
Ran 59 tests in 10.491s

OK
rc=0
```

## 5. Receipt lint

Command: `python3 tools/receipt_lint.py` (run after writing this receipt)

Actual output:

```text
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 6. Evidence index

`research/receipts/t11_126_5-measurements/`:

- `dev_real_p384_old_linscan_matched.json` — matched old-answer `-linscan`
  measurement (2,111,180 B, sha256 `c23acd5f...b067`).
- `old_linscan.stdout`, `old_phase_answer_identity.txt`,
  `free_before_old_linscan.txt` — matched run identity/output/host memory.
- `taxonomy_report.json`, `taxonomy_report.md`, `taxonomy_report.stdout` —
  machine-readable and human-readable taxonomy report over the four
  measurements plus auxiliary failure-probe evidence.
- `t11_126_5_summary.json` — compact script-derived summary of taxonomy values,
  gate metrics/ratios, and pinned baseline verification.
- `gate_pinned_vs_linscan_witness.json` / `.stdout` / `.adjudicate.stdout` —
  pinned default vs linscan classification (`not_comparable`, exit 3).
- `gate_pinned_vs_default_current.json` / `.stdout` — pinned default vs
  unrecorded default current (`fail` on cgroup 1.133911, exit 1).
- `gate_old_linscan_vs_current_linscan.json` / `.stdout` /
  `.adjudicate.stdout` — matched policy pair verdict (`fail` on cgroup 1.294320,
  exit 1, adjudicated ok).
- `tests_verbatim.txt` — full focused test transcript.
