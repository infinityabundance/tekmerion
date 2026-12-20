# T11.126.12 — Attribute and reclaim the matched-policy witness cgroup gap

Task: attribute the ~79 MB matched-policy cgroup high-water gap between the
historical pre-programme answer and the current witness, implement a clean
generic overhead reduction, and re-run the matched-policy comparison honestly.

## Files changed

| file | change |
|---|---|
| `tools/tomont_memory_diagnosis.py` | `COMPILE_OCAMLPARAM` extended from `_,linscan=1` to `_,linscan=1,nodynlink=1,compact=1` (semantics-preserving OCaml compiler flags); added `summarize_rss_stages()` and a `rss_stage_attribution` field in `parse_capture()` that splits the captured RSS log at the `sealed.exe` build-completion boundary into compile-stage and runtime-stage high-water marks, with an explicit 1 s sampling caveat. |
| `tests/test_memory_ledger.py` | Updated the compile-memory-policy expectation to the extended policy. |
| `tests/test_tomont_memory_diagnosis.py` | New focused tests for `summarize_rss_stages()`, `parse_capture()` stage attribution, honest absence handling, and the compile-policy flag set. |
| `research/receipts/t11_126_12-matched-policy-cgroup-gap.md` | This receipt. |
| `research/receipts/t11_126_12-measurements/` | Compact evidence, index below. |

`tools/memory_ledger.py`, `PINNED_BASELINES["dev_real_p384"]` (404,275,200 B,
sha256 `bcb20356…`), gate thresholds, resolver/probe source, proof code,
pinned old answer, historical receipts and `.ots` anchors were not changed.
`tools/cap.sh`, `tools/cap_rss.sh` and `tools/rss_sampler.py` were not modified.

## 1. Measured attribution of the ~79 MB gap

### 1.1 Stage split (before the fix)

The matched-policy reference pair is the T11.126.5 measurement
`research/receipts/t11_126_5-measurements/dev_real_p384_old_linscan_matched.json`
(sha256 `c23acd5f…b067`) versus the T11.126.3 current witness
`research/receipts/t11_126_3-measurements/dev_real_p384.json`
(sha256 `e1906926…f488`). Both were compiled with `OCAMLPARAM=_,linscan=1`.

The new stage helper applied to the stored RSS logs (compile boundary =
`capture/sealed.exe` mtime, link completion before kernel launch) gives:

| stage | old answer linscan | current witness linscan | difference |
|---|---:|---:|---:|
| overall cgroup `memory.peak_bytes` | 269,930,496 | 349,376,512 | **+79,446,016** |
| compile-stage cumulative peak at first post-build sample | 265,990,144 | 349,376,512 | **+83,386,368** |
| runtime-stage max sampled `memory.current` | 268,455,936 | 270,893,056 | +2,437,120 |

The old answer's overall peak was the runtime stage (268,455,936 B sampled,
269,930,496 B exact cgroup peak); its compile stage peaked at 265,990,144 B.
The current witness's overall peak is the **compile stage** (349,376,512 B),
which exceeds its runtime-stage sampled maximum (270,893,056 B) by 78,483,456 B.
The runtime stages themselves differ by only 2,437,120 B (~0.9 %), consistent
with the matched runtime gate metrics (`peak_live_bytes` 1.000345×,
`peak_rss_kb` 1.005042×, `allocated_in_run_bytes` 1.053491×,
`peak_sharing_ratio` 0.999714×).

### 1.2 Compile-stage component measurement

Compile-only probes replayed the exact `build_unit` compiler/linker commands on
the stored `sealed.ml` units with two scratch probes under
`.bench/t11_126_12/` (git-ignored): a clean single-shell probe
(`probe.sh`, no in-scope poller) and a nested `tools/cap.sh` replication with an
external 50 ms `poller.py` sampling the scope cgroup `memory.current`,
`memory.stat`, and `/proc/<pid>/status` from **outside** the measured scope
(`probe_ext.sh` + `run_ext.sh`, nested probe). Commands, e.g.:

```bash
PROBE_OCAMLPARAM="_,linscan=1" tools/cap_rss.sh --timeout 90 4G -- \
  bash .bench/t11_126_12/probe.sh \
  /mnt/1tb_kingston/Tekmerion/.bench/t11_126_12/clean_new_base \
  /mnt/1tb_kingston/Tekmerion/.bench/t11_126_12/compile_probe 0

bash .bench/t11_126_12/run_ext.sh \
  /mnt/1tb_kingston/Tekmerion/.bench/t11_126_12/ext_new_nested \
  /mnt/1tb_kingston/Tekmerion/.bench/t11_126_12/compile_probe 1 "_,linscan=1"
```

Clean probe exact cgroup `memory.peak_bytes` (actual output lines stored in
`.bench/t11_126_12/clean_*.out`; compact summary in
`measurements/compile_probe_summary.json`):

| probe | OCAMLPARAM | exact cgroup peak (B) | compile elapsed (s) |
|---|---|---:|---:|
| new witness base | `_,linscan=1` | 345,411,584 | 6.970 |
| new witness fix | `_,linscan=1,nodynlink=1,compact=1` | 330,047,488 | 6.808 |
| old answer base | `_,linscan=1` | 262,602,752 | 5.174 |
| old answer fix | `_,linscan=1,nodynlink=1,compact=1` | 252,690,432 | 5.083 |

The clean new-witness base peak (345,411,584 B) is within 3.96 MB of the actual
capture's 349,376,512 B (the difference is the capture's nested `cap.sh`
wrapper/shells and capture file writes). The nested replication probe measured:

```text
probe compile_rc=0 link_rc=0 nested=1
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p2938658-i2890885.scope rss_cap_bytes=4294967296 rss_cap=4G rc=0 memory.max=4294967296 memory.swap.max=0 memory.peak_bytes=347959296 memory.peak_kb=339804 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=2938632 rc=0 sampled_group_peak_rss_kb=323976 max_process_vmhwm_kb=283912 elapsed_s=7.266 rlimit_as=disabled
```

External poller peak at elapsed 6.945 s (`compile_probe_nested_samples.jsonl`,
`compile_probe_summary.json`):

| cgroup `memory.stat` component at poller peak | bytes |
|---|---:|
| `anon` | 327,331,840 |
| `file` | 7,213,056 |
| `shmem` | 7,196,672 |
| `kernel` | 1,601,536 |
| `pagetables` | 1,146,880 |
| `slab` | 286,592 |
| `file_dirty` / `file_writeback` | 12,288 / 0 |

Poller peak `memory.current` was 337,731,584 B; the exact cgroup
`memory.peak_bytes` was 347,959,296 B, i.e. a sub-50 ms peak ~10 MB above the
poller sample (concurrent `as` ramp / wrapper transients). Processes at the
poller peak: `ocamlopt.byte` RSS/VmHWM 283,912 kB, `as` child 43,488 kB,
shells ~24 MB total, and two `sleep` processes ~4.5 MB each from the nested
`cap.sh` timeout/sampler. For reference, the old-answer base probe
(`run_old.samples.jsonl`, in-scope poller, hence peak reference is the clean
probe) had `ocamlopt.byte` 214,188 kB, `as` 35,088 kB, `anon` 251,785,216 B,
`file` 5,431,296 B, `shmem` 5,365,760 B.

**Attribution result.** The 79,446,016 B gap is the compile stage's anonymous
OCaml compiler heap plus its concurrent `as` child, not page cache and not the
proof runtime:

- `ocamlopt.byte` peak: ~283,912 kB current vs ~214,188 kB old (+~70 MB);
  driven by the larger answer source (phase answer 430,669 B -> 541,059 B,
  +110,390 B / +25.6 %; patched answer 435,334 B -> 545,724 B, +25.4 %).
- concurrent `as` child: ~43,488 kB current vs ~35,088 kB old (+~8 MB);
  driven by the larger generated assembly emitted before assembly.
- compiler temporary shmem and file cache: ~7.2 MB + ~7.2 MB current vs
  ~5.4 MB + ~5.4 MB old (small; not the gap).
- kernel/pagetables/slab and wrapper shells: a few MB each; the nested
  `cap.sh` wrapper difference between the clean and actual capture is ~4 MB.
- page cache is ~7.2 MB of the ~338 MB sampled compile peak; it is not the
  source of the ~79 MB gap.
- The inner compile `cap.sh` line under-reports the compiler peak because its
  sampler can miss the short `ocamlopt.byte`+`as` coincident peak
  (`sampled_group_peak_rss_kb=261796 max_process_vmhwm_kb=261796` in the
  T11.126.3 capture vs the nested probe's VmHWM 283,912 kB and exact cgroup
  peak 347,959,296 B); cgroup `memory.peak_bytes` is authoritative.

### 1.3 Fix implemented

`tools/tomont_memory_diagnosis.py` now uses:

```python
COMPILE_OCAMLPARAM = "_,linscan=1,nodynlink=1,compact=1"
```

All three are semantics-preserving OCaml compiler options applied only via
`OCAMLPARAM` to the measurement harness's `sealed.ml` compile/link:
`linscan=1` selects the linear-scan register allocator (unchanged from
T11.126.3), `nodynlink=1` enables non-dynlinked optimizations and shrinks the
emitted assembly/`as` child, and `compact=1` optimizes for code size. No answer
byte, proof step, probe marker, kernel check, gate threshold or pin changes.
The measured clean compile reduction is 15,364,096 B on the new witness
(345,411,584 -> 330,047,488, -4.45 %) and 9,912,320 B on the old answer
(262,602,752 -> 252,690,432, -3.77 %).

## 2. Matched-policy comparison after the fix

Both runs used the same harness options and the same effective compile policy
`_,linscan=1,nodynlink=1,compact=1`. The old run used the historical phase
answer `.bench/t11_123_1/dev_run/phase.answer` (hash/size only; not printed).
The current-witness run used the T11.126.3 witness phase answer
`.bench/t11_126_3/witness/phase.answer` (541,059 B, sha256
`8f2fd00a…bd6a`) via `--phase-answer`, because a fresh emission at HEAD produces
a newer answer after the T11.126.10 change to `tools/bridge_fwd_mont.ml`
(`494f4eed`); supplying the T11.126.3 witness answer keeps the matched pair
identical to the T11.126.5 pair except for the compile-policy fix.

### Host memory before the runs

`free -g` actual output (`measurements/free_before_old_fix.txt` and
`measurements/free_before_current_witness_fix.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          50          16           0          59          74
Swap:            125           0         124
```

### Old answer run — exact command and actual output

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
  --workdir .bench/t11_126_12/old_fix --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --phase-answer .bench/t11_123_1/dev_run/phase.answer \
  --out .bench/t11_126_12/old_fix.json
```

Actual output (`measurements/old_fix.stdout`):

```text
cap.sh: preflight memory available_gb=74 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_126_12/old_fix.json
tomont_memory_diagnosis: peak_marker=sim_step:2:0 rss_kb=237200 gc_live_words=6498489 gc_heap_words=12945807 unique_nodes=688 total_nodes=1446 sharing_ratio=2.101744
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=2939480 rc=0 sampled_group_peak_rss_kb=343884 max_process_vmhwm_kb=237200 elapsed_s=167.584
rc=0
```

### Current witness run — exact command and actual output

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
  --workdir .bench/t11_126_12/current_witness_fix --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --phase-answer .bench/t11_126_3/witness/phase.answer \
  --out .bench/t11_126_12/current_witness_fix.json
```

Actual output (`measurements/current_witness_fix.stdout`):

```text
cap.sh: preflight memory available_gb=74 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_126_12/current_witness_fix.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=240864 gc_live_words=14418471 gc_heap_words=15613121 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=2971402 rc=0 sampled_group_peak_rss_kb=385576 max_process_vmhwm_kb=270796 elapsed_s=174.361
rc=0
```

Both measurements: 320 markers, 2,500 object records, `checked=True`,
conclusion sha256
`0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210`,
probe source sha256
`606d4223a61283fe6f693f0f19c3fe3631e4307f9715fdd9d93587d76f86faa5`.
Old patched answer sha256 `0190fd3b…ea90` (435,334 B); current witness patched
answer sha256 `2c7dabd0…5e01` (545,724 B).
Compile cap lines: old `sampled_group_peak_rss_kb=184952
max_process_vmhwm_kb=184952 elapsed_s=5.024`; current
`sampled_group_peak_rss_kb=270796 max_process_vmhwm_kb=270796 elapsed_s=6.805`.
Cgroup lines: old `memory.peak_bytes=268271616 memory.peak_kb=261984
memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0
rss_samples=168`; current `memory.peak_bytes=333594624 memory.peak_kb=327412
memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0
rss_samples=175`.

### Matched-policy gate (old answer fix vs current witness fix)

Command:

```bash
python3 tools/memory_ledger.py gate \
  --baseline-measurement .bench/t11_126_12/old_fix.json \
  --candidate-measurement .bench/t11_126_12/current_witness_fix.json \
  --matched-policy-comparison \
  --out-json .bench/t11_126_12/gate_old_fix_vs_current_witness_fix.json
```

Actual output (`measurements/gate_old_fix_vs_current_witness_fix.stdout`, exit 1):

```text
memory_ledger: gate=fail comparable=True matched_workload=True matched_instrumentation=True comparison_mode=matched_policy_pair compile_policy=matched sha256=e457bc519daacdfc39a834cc967afd94e636876de7656babbaa5f838b39b0a29
gate_rc=1
```

Adjudication (`measurements/gate_old_fix_vs_current_witness_fix.adjudicate.stdout`):

```text
memory_ledger: adjudicate=ok gate_overall=fail matched=True inspector=True
adjudicate_rc=0
```

Metrics after the fix (`measurements/t11_126_12_summary.json`):

| metric | old answer fix | current witness fix | ratio | gate |
|---|---:|---:|---:|---|
| `peak_live_bytes` | 105,262,344 | 105,298,712 | 1.000345 | pass |
| `peak_rss_kb` | 237,200 | 240,864 | 1.015447 | pass |
| `allocated_in_run_bytes` | 23,175,948,568 | 24,415,652,328 | 1.053491 | pass |
| `peak_cgroup_bytes` | 268,271,616 | 333,594,624 | **1.243496** | **fail** |
| `peak_sharing_ratio` | 3.816796 | 3.815704 | 0.999714 | pass |

Before the fix the same pair gave `peak_cgroup_bytes` 269,930,496 ->
349,376,512 (ratio **1.294320**). The fix reduced the current witness cgroup
high-water mark by **15,781,888 B (-4.52 %)** and the old answer's by
1,658,880 B (the old overall peak is runtime-dominated), improving the ratio
from 1.294320 to **1.243496**. The gate is still an honest **fail** on
`peak_cgroup_bytes` (> 1.10 factor).

Stage attribution for the fixed pair:

| stage | old answer fix | current witness fix |
|---|---:|---:|
| compile-stage sampled peak | 216,276,992 | 333,594,624 |
| first-runtime-sample cumulative peak | 255,479,808 | 333,594,624 |
| runtime-stage max sampled `memory.current` | 267,190,272 | 271,958,016 |
| overall cgroup `memory.peak_bytes` | 268,271,616 | 333,594,624 |
| `peak_stage` | `runtime_or_unobserved` | `compile` |

### Permanent pin comparison (unchanged)

Command:

```bash
python3 tools/memory_ledger.py gate \
  --candidate-measurement .bench/t11_126_12/current_witness_fix.json \
  --out-json .bench/t11_126_12/gate_pinned_vs_current_witness_fix.json
```

Actual output (`measurements/gate_pinned_vs_current_witness_fix.stdout`, exit 3):

```text
memory_ledger: gate=not_comparable comparable=False matched_workload=True matched_instrumentation=False comparison_mode=permanent_pin compile_policy=mismatch_recorded_vs_unrecorded sha256=cb492fc6e0ec53953f699860098baeb8ba01b4fa93d65feb94f624dde6864c42
pinned_gate_rc=3
```

The permanent pin remains verified intact at 404,275,200 B in the matched-policy
gate (`permanent_pin_verified=true`).

### Residual cause and precise next step

The residual 65,323,008 B cgroup difference after the fix (ratio 1.243496) is
intrinsic compile-stage growth of the larger proof answer, not runtime memory:
the runtime stage is matched (current 271,958,016 B sampled vs old
267,190,272 B, +1.78 %; runtime gate metrics 1.000345 / 1.015447 / 1.053491 /
0.999714), while the compile stage grows with answer source size
(+25.6 % phase answer, +25.4 % patched answer) and its compiler/assembler heap.
The gate's `peak_cgroup_bytes` compares the whole-capture cgroup high-water mark
including the harness build, so this compile-stage growth dominates the ratio.
The new `rss_stage_attribution` field exposes the split. The next step requires
a decision record (not taken here) to compare the runtime-stage cgroup
high-water mark (or to exclude the harness compile setup from the measured
runtime cgroup consistently for both baseline and candidate); changing the pin
or gate thresholds without that decision would not be honest.

## 3. Focused tests (verbatim)

Command:

```bash
python3 -m py_compile tools/memory_ledger.py tools/tomont_memory_diagnosis.py tools/rss_sampler.py tests/test_memory_ledger.py tests/test_tomont_memory_diagnosis.py && \
python3 -m unittest tests.test_memory_ledger tests.test_tomont_memory_diagnosis tests.test_rss_sampler tests.test_cap_rss -v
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
test_compile_policy_flags_are_known_safe_ocaml_compiler_options (tests.test_tomont_memory_diagnosis.StageAttributionTests.test_compile_policy_flags_are_known_safe_ocaml_compiler_options) ... ok
test_parse_capture_absent_exe_yields_no_stage_attribution (tests.test_tomont_memory_diagnosis.StageAttributionTests.test_parse_capture_absent_exe_yields_no_stage_attribution) ... ok
test_parse_capture_records_stage_attribution_from_exe_mtime (tests.test_tomont_memory_diagnosis.StageAttributionTests.test_parse_capture_records_stage_attribution_from_exe_mtime) ... ok
test_summarize_rss_stages_first_runtime_sample_carries_compile_burst (tests.test_tomont_memory_diagnosis.StageAttributionTests.test_summarize_rss_stages_first_runtime_sample_carries_compile_burst) ... ok
test_summarize_rss_stages_honest_absence (tests.test_tomont_memory_diagnosis.StageAttributionTests.test_summarize_rss_stages_honest_absence) ... ok
test_summarize_rss_stages_runtime_dominated (tests.test_tomont_memory_diagnosis.StageAttributionTests.test_summarize_rss_stages_runtime_dominated) ... ok
test_summarize_rss_stages_splits_compile_and_runtime (tests.test_tomont_memory_diagnosis.StageAttributionTests.test_summarize_rss_stages_splits_compile_and_runtime) ... ok
test_large_rss_and_long_span_preserved (tests.test_rss_sampler.RssSamplerTests.test_large_rss_and_long_span_preserved) ... ok
test_malformed_cgroup_and_unwritable_output_refuse (tests.test_rss_sampler.RssSamplerTests.test_malformed_cgroup_and_unwritable_output_refuse) ... ok
test_missing_cgroup_refused_without_output (tests.test_rss_sampler.RssSamplerTests.test_missing_cgroup_refused_without_output) ... ok
test_samples_cgroup_and_summarizes_curve (tests.test_rss_sampler.RssSamplerTests.test_samples_cgroup_and_summarizes_curve) ... ok
test_summarize_rejects_empty_or_malformed (tests.test_rss_sampler.RssSamplerTests.test_summarize_rejects_empty_or_malformed) ... ok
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
Ran 52 tests in 10.603s

OK
rc=0
```

## 4. Receipt lint

Command: `python3 tools/receipt_lint.py`

Actual output (`measurements/receipt_lint.out`, exit 0):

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
rc=0
```

## 5. Evidence index

`research/receipts/t11_126_12-measurements/`:

- `t11_126_12_summary.json` — compact script-derived before/after pair metrics,
  stage attribution, gate results, deltas, and full-measurement path/sha256/size.
- `compile_probe_summary.json` — compact compile-probe summary (clean peaks,
  nested replication probe, external poller `memory.stat` and process snapshot).
- `old_fix.stdout`, `current_witness_fix.stdout` — verbatim run outputs.
- `free_before_old_fix.txt`, `free_before_current_fix.txt`,
  `free_before_current_witness_fix.txt` — host memory before runs.
- `gate_old_fix_vs_current_witness_fix.stdout` / `.adjudicate.stdout` / `.json`
  — matched-policy gate after fix (fail on cgroup 1.243496, adjudicated ok).
- `gate_pinned_vs_current_witness_fix.stdout` / `.json` — permanent pin
  comparison (`not_comparable`, compile-policy mismatch, pin 404,275,200 B).
- `old_fix_rss_samples.jsonl`, `current_witness_fix_rss_samples.jsonl` —
  RSS logs used for stage attribution.
- `compile_probe_nested.cap.log`, `compile_probe_nested_samples.jsonl` —
  nested replication probe output and external poller samples.
- `tests_verbatim.txt` — full focused test transcript.
- `receipt_lint.out` — receipt lint output.

Full measurement JSONs (referenced by path/sha256/size):
`.bench/t11_126_12/old_fix.json` (2,112,306 B, sha256
`6deb406b4fe719d6f9d7bbdb0cf90421d6aa912747b22ea6a32aef962bd35d86`) and
`.bench/t11_126_12/current_witness_fix.json` (2,112,497 B, sha256
`b56e3dd7f8bf0b38e8179227e586d63c62d6f121cbb9a5bcce2069973b800c65`).
Reference before-fix measurements: `research/receipts/t11_126_3-measurements/dev_real_p384.json`
(2,111,907 B, sha256 `e1906926…f488`) and
`research/receipts/t11_126_5-measurements/dev_real_p384_old_linscan_matched.json`
(2,111,180 B, sha256 `c23acd5f…b067`).
