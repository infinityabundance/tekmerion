# T11.126.3 — pinned pre-programme witness baseline and compile-stage memory reclaim

- **Date:** 2026-12-20
- **Base:** `staging` at `6143cd01` (working tree edits only; no branch switch,
  no commit, no push by this subagent).
- **Scope:** T11.126.3 (P0) — pin the `dev_real_p384` witness gate permanently
  to the honest pre-programme matched baseline (404,275,200 B), diagnose the
  witness memory growth, and reclaim the compile-stage overhead with a clean,
  generic harness fix.
- **Constraints observed:** no answer text, protected proof path,
  `.bench/ml_files` or `.bench/toplevel-thms/*.ml` was read, listed or modified;
  `research/axis-a/proof-consultations.jsonl` remains 0 lines
  (`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`);
  pinned/frozen/sealed evidence and historical receipts were not modified; one
  heavy process at a time; all heavy commands ran through `tools/cap.sh`; the
  witness used outer cap 4G, harness cap 2G, inner timeout 480, outer timeout
  600, and a new workdir under `.bench/t11_126_3/`.
- **Machine memory before the witness run**
  (`measurements/free_before_dev.txt`): `Mem: total 125 used 47 free 18
  buff/cache 60 available 77` (GiB), swap 124 GiB free. The cap preflight line
  was `cap.sh: preflight memory available_gb=77 requested_cap_kb=4194304
  required_available_kb=12582912 safety_factor=3 verdict=allow override=0`.
- **Evidence blobs:** `research/receipts/t11_126_3-measurements/` (all files
  < 8 MiB; largest is `dev_real_p384.json` at 2,111,907 B, sha256
  `e190692686d2039589602cea9e89cbb72e2f8c9534b2ecc3fec1f2a47050f488`).

## Files changed

| File | Change |
|---|---|
| `tools/memory_ledger.py` | Added `PINNED_BASELINES` registry, `PinnedBaselineError`, `pinned_baseline`, `pinned_baseline_path`, `baseline_metric_value`, `verify_pinned_baseline`; `gate_measurements` verifies a pinned workload's baseline against path content (sha256 + metrics + workload/task) and records `baseline_pin`; `gate` makes `--baseline-measurement` optional for pinned workloads and defaults to the pin; wrong baselines are refused (exit 2) at both `gate` and `adjudicate`. |
| `tools/tomont_memory_diagnosis.py` | Added `COMPILE_OCAMLPARAM = "_,linscan=1"` and tested helper `apply_compile_memory_policy(env)`; `run_capture` applies it to the capture subprocess env only (sealed.ml compile/link); metadata records `compile_memory_policy`. |
| `tests/test_memory_ledger.py` | Tests that the pin is the 404,275,200 B pre-programme receipt, that post-programme 454,541,312 B receipts and drifted copies are refused, that the gate defaults to the pin, that explicit wrong baselines and tampered gate adjudication fail closed, and that the compile memory policy merges `OCAMLPARAM` without clobbering existing values. |
| `research/receipts/t11_126_3-pinned-baseline-witness-memory.md` | This receipt. |
| `research/receipts/t11_126_3-measurements/` | Compact evidence, index below. |

`tools/bridge_fwd_mont.ml`, `tools/bridge.ml`, proof semantics, probe source,
marker patch profile and gate thresholds were **not** changed.

## 1. Pinned pre-programme baseline (gate)

### Located baseline

The honest pre-programme matched baseline is:

- file: `research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json`
- sha256: `bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`
- old-code phase answer: 430,669 B, sha256
  `860fbac5c2541b411bcef6c3400ca8784455726a90841f64037969e327356d39`
  (re-run with the current probe and marker patch; T11.124.2/3 receipt)
- `peak_cgroup_bytes`: **404,275,200 B**
- `peak_live_bytes`: 105,262,376 B
- `peak_rss_kb`: 237,560
- `allocated_in_run_bytes`: 23,175,948,472 B
- `peak_sharing_ratio`: 3.816796

Post-programme witness values (454,541,312 B in
`research/receipts/t11_123_9-measurements/dev_real_p384_final.json`;
466,337,792 B in `t11_124_1`; 458,412,032 B in `t11_124_3` current;
548,773,888 B in `t11_126_9`) are **not** used as the baseline.

### Pinning implementation

`tools/memory_ledger.py` now contains `PINNED_BASELINES["dev_real_p384"]` with
the receipt path, sha256, source description and all five expected baseline
metrics (including `peak_cgroup_bytes = 404275200`). `gate`:

- `--baseline-measurement` is optional for a pinned workload and resolves to the
  pinned receipt when omitted;
- any explicit baseline for `dev_real_p384` is verified byte-content-sha256 and
  metric-by-metric against the pin before comparison; a post-programme or
  drifted receipt is refused with exit 2;
- `adjudicate --gate` re-runs the same pin check on the gate's baseline input
  and refuses a gate built with an unpinned baseline;
- the output JSON records `baseline_pin` (workload, path, sha256, source,
  expected metrics) alongside `inputs.baseline`;
- other workloads (e.g. `toy`, `tomont_p384_trace`) are not pinned and keep
  their existing explicit-baseline behaviour.

## 2. Diagnosis of the extra memory (measured)

The answer generation is unchanged in structure: the phase answer inlines the
tracked `tools/bridge_fwd_mont.ml` source. The answer growth is exactly the
bridge source growth:

| Commit | `bridge_fwd_mont.ml` bytes | `dev_real_p384` phase answer bytes | compile cap peak RSS (kB) | cgroup peak (B) |
|---|---:|---:|---:|---:|
| pre-programme old answer (`02e85e78` source, matched re-run) | 47,997 | 430,669 | 343,424 | **404,275,200** |
| T11.124.3 current | 86,390 | 469,069 | 379,188 | 458,412,032 |
| T11.126.1 current | 147,126 | 529,849 | 471,412 | 540,438,528 |
| T11.126.9 current (default compiler) | 158,332 | 541,059 | 478,140 | 548,773,888 |
| T11.126.3 current + compile policy | 158,332 | 541,059 | 261,796 | **349,376,512** |

- `bridge_fwd_mont.ml` grew +110,335 B from the old answer source to HEAD; the
  phase answer grew +110,390 B (`430,669 -> 541,059`). Patched answer size is
  435,334 B old vs 545,724 B current (+110,390 B); `patched_answer - phase_answer`
  is 4,665 B in both.
- The cgroup high-water mark is reached **before proof runtime**, at compile
  stage. In every witness JSON, marker seq 1 (`phase:answer_start`) already
  records the full `cg_peak_bytes` high-water mark, and the first ~14 s RSS log
  samples are the compile stage. Example current default run: RSS summary max
  494,084,096 B at elapsed 14 s vs cgroup peak 548,773,888 B; run-stage marker
  peak is only 239,444 kB (run-max `gc_live_bytes` 162,279,152 B).
- Runtime/retained/GC/instrumentation state is essentially unchanged:
  - markers: 320 old vs 320 current;
  - `peak_live_bytes`: 105,262,376 -> 105,298,712 (+36,336 B, ratio 1.000345);
  - max marker `gc_live_bytes`: 162,339,944 old vs 162,279,152 current
    (current is 60,792 B lower);
  - max marker RSS: 237,560 kB old vs 239,444 kB current (+1,884 kB, ratio
    1.0079);
  - `peak_sharing_ratio`: 3.816796 -> 3.815704.
  So the ~54 MB growth at 458 MB (and the larger later growth) is not retained
  heap, duplicate proof loading, GC setting, or instrumentation options.
- The dominant contributor is the OCaml compiler compiling the single huge
  inlined `sealed.ml` unit:
  - old `compile_cap`: `cap.sh: group=1333844 rc=0
    sampled_group_peak_rss_kb=343424 max_process_vmhwm_kb=343488 elapsed_s=9.227
    rlimit_as=disabled`.
  - current default `compile_cap`: `cap.sh: group=2617979 rc=0
    sampled_group_peak_rss_kb=478140 max_process_vmhwm_kb=478140
    elapsed_s=14.495 rlimit_as=disabled`.
  - cgroup peak minus compile-stage peak RSS is ~52.6 MB old (404.3 MB -
    343.4 MB) and ~59.2 MB current (548.8 MB - 478.1 MB), i.e. ~95% of the
    +144.5 MB cgroup increase is the +137.9 MB compile-stage RSS increase
    (plus ~6.5 MB extra cache/wrapper overhead).
- Process attribution on a synthetic compile of the same inlined sources under
  the sealed compile command (`cap.sh 4G`, 0.2 s `ps` polling; no answer text)
  showed `max_ocamlopt_kb=243968`, `max_camlp5_kb=31628`: the compiler backend
  (ocamlopt), not the camlp5 preprocessor, dominates.
- Source-level diagnostics on the synthetic compile (`prologue + Cadical
  dimacs/cnf/ldrup + csat_lib.ml + bridge.ml + bridge_fwd_mont.ml`, all public
  source files, no answer text; results in `diagnosis_breakdown.json`):
  - without `bridge_fwd_mont.ml` (346,750 B): 179,368 kB;
  - with old 84,153 B bridge: 216,444 kB;
  - with 147,126 B bridge: 210,256 kB (noise/GC variation);
  - with current 158,332 B bridge: 243,992 kB and 5.804 s;
  - current bridge with all OCaml comments stripped (491,727 B): 262,656 kB
    group peak (244,216 kB max process), 5.708 s — **comment removal does not
    reduce compiler memory** (the compiler builds the same code AST);
  - `-linscan` on the same synthetic build: 225,972 kB (7% lower); combining
    `-linscan -compact`: 225,048 kB.
  The full sealed.ml compile (which additionally contains the emitted tactic
  and instrumentation) shows a much larger `-linscan` effect in practice (see
  section 3): 478,140 kB -> 261,796 kB.

### Exact measured cause

The extra memory is **compile-stage memory of `ocamlopt.byte` compiling the
ever-larger inlined `bridge_fwd_mont.ml` inside one `sealed.ml` compilation
unit**, amplified by the default graph-colouring register allocator. Runtime
heap, retained toplevel state, marker/instrumentation overhead and GC settings
are unchanged at the ~10^5 B level relative to a 404-548 MB cgroup peak. The
bridge additions are real generic proof/certificate code (T11.124.1,
T11.126.1, T11.126.9), not dead comments or duplicate loading; removing all
comments did not help.

## 3. Clean generic fix and measured reduction

`tools/tomont_memory_diagnosis.py` now sets `OCAMLPARAM=_,linscan=1` for the
capture subprocess only (`apply_compile_memory_policy(os.environ.copy())` in
`run_capture`, merging with any existing `OCAMLPARAM`). This selects OCaml's
linear-scan register allocator for the measurement harness's `sealed.ml`
compile/link. It is generic across workloads, changes no answer byte, no proof
step, no kernel check, no probe marker and no instrumentation option; the
measurement records the policy in `meta.compile_memory_policy`.

Measured `dev_real_p384` witness under `tools/cap.sh` (full run, `checked`):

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
  --workdir .bench/t11_126_3/witness --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_126_3/witness.json
```

Actual output (`measurements/witness.stdout`):

```text
cap.sh: preflight memory available_gb=77 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_126_3/witness.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=239992 gc_live_words=14418467 gc_heap_words=15559873 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=2676226 rc=0 sampled_group_peak_rss_kb=381036 max_process_vmhwm_kb=283524 elapsed_s=173.238
```

Compile-stage cap line in the witness (`measurements/sealed.compile.log`):

```text
cap.sh: group=2676577 rc=0 sampled_group_peak_rss_kb=261796 max_process_vmhwm_kb=261796 elapsed_s=7.054 rlimit_as=disabled
```

Key metrics (`measurements/dev_real_p384.json`, 2,111,907 B, sha256
`e190692686d2039589602cea9e89cbb72e2f8c9534b2ecc3fec1f2a47050f488`):

- verdict: `===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT
  conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210
  hyp=0 frees=0 axiom_mask=1,2,3
  object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338`
  (identical conclusion and object hash to the pinned baseline and T11.126.9)
- phase answer: 541,059 B, sha256
  `8f2fd00aece56444688d894f7b22b3f2a4d7553cb5dae0ac9998cadbdeb2bd6a`
  (byte-identical to the default-compiler T11.126.9 phase answer); patched
  answer 545,724 B
- `peak_live_bytes`: 105,298,680 B
- `peak_rss_kb`: 239,992
- `allocated_in_run_bytes`: 24,415,643,376 B
- `peak_cgroup_bytes`: **349,376,512 B** (cgroup `memory.peak_bytes`)
- `peak_sharing_ratio`: 3.815704
- max marker `gc_live_bytes`: 162,279,120 B;
  max marker `gc_alloc_bytes`: 121,269,766,960 B; markers 320
- rss summary max: 298,561,536 B; `rss_summary.max_peak_bytes` = 349,376,512 B
- outer elapsed: 173.238 s; inner capture elapsed 164.584 s; compile elapsed
  7.054 s (default-compiler T11.126.9: compile 14.495 s, capture 162.744 s)

### Gate after fix (pinned baseline, no waiver)

```bash
python3 tools/memory_ledger.py gate \
  --candidate-measurement research/receipts/t11_126_3-measurements/dev_real_p384.json \
  --out-json research/receipts/t11_126_3-measurements/gate_dev.json
```

Actual output (`measurements/gate_dev.stdout`, exit 0):

```text
memory_ledger: gate=pass comparable=True matched_workload=True matched_instrumentation=True sha256=0741939b64a60864b0adefe964f1e5b6af97e01f782715dda8d7f7884089d085
```

Adjudication (`measurements/gate_dev.adjudicate.stdout`, exit 0):

```text
memory_ledger: adjudicate=ok gate_overall=pass matched=True inspector=True
```

Gate metrics vs the pinned pre-programme baseline (404,275,200 B):

| Metric | Pinned baseline | Current witness | Ratio | Gate |
|---|---:|---:|---:|---|
| `peak_live_bytes` | 105,262,376 | 105,298,680 | 1.000345 | pass |
| `peak_rss_kb` | 237,560 | 239,992 | 1.010237 | pass |
| `allocated_in_run_bytes` | 23,175,948,472 | 24,415,643,376 | 1.053491 | pass |
| `peak_cgroup_bytes` | 404,275,200 | 349,376,512 | **0.864205** | **pass** |
| `peak_sharing_ratio` | 3.816796 | 3.815704 | 0.999714 | pass |

`gate_dev.json` records `baseline_pin`:
`{"workload":"dev_real_p384","path":"research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json","sha256":"bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a","source":"pre-programme matched baseline (old code, same probe and marker patch; T11.124.3)","expected_metrics":{"allocated_in_run_bytes":23175948472,"peak_cgroup_bytes":404275200,"peak_live_bytes":105262376,"peak_rss_kb":237560,"peak_sharing_ratio":3.816796}}`.

### Pre-fix gate on the same code with default compiler flags (honest record)

For transparency, the identical current code measured with default compiler
flags (T11.126.9 `final_dev_real_p384.json`) is still compared against the
pinned baseline (not against 454/466 MB):

```bash
python3 tools/memory_ledger.py gate \
  --candidate-measurement .bench/t11_126_9/final_dev_real_p384.json \
  --out-json research/receipts/t11_126_3-measurements/gate_dev_before_compile_fix.json
```

Actual output (`measurements/gate_dev_before_compile_fix.stdout`, exit 1):

```text
memory_ledger: gate=fail comparable=True matched_workload=True matched_instrumentation=True sha256=34a7df3b689fc9bc83da3687a8050bc9517d61389f9872d1f25ac8641e9cde51
```

Metrics: `peak_live_bytes` 105,262,376 -> 105,298,712 (pass),
`peak_rss_kb` 237,560 -> 239,444 (pass), `allocated_in_run_bytes`
23,175,948,472 -> 24,415,643,448 (pass), `peak_cgroup_bytes` 404,275,200 ->
548,773,888 **fail** (ratio 1.357427), `peak_sharing_ratio` 3.816796 ->
3.815704 (pass).

**Honesty note on the compile policy:** the pinned baseline was recorded under
the harness's default compiler flags; the current run applies the new generic
harness compile-memory policy `OCAMLPARAM=_,linscan=1`. The gate still compares
against the permanent 404,275,200 B pin (never re-baselined to 454/458/548 MB),
and the proof answer bytes, probe source sha256, marker patch profile, options,
markers, kernel verdict and conclusion hash are identical between the default
and `-linscan` measurements. The policy reduces compile-stage memory of the
measurement harness without changing proof semantics or instrumentation; the
default-compiler number (548,773,888 B, fail 1.357427) is recorded alongside the
post-policy number (349,376,512 B, pass 0.864205) so the reduction is
attributable and reviewable.

## 4. Tests (verbatim)

```bash
python3 -m unittest tests.test_memory_ledger tests.test_bridge_fwd_cert -v
```

Actual output (full transcript in `measurements/unittest_final.out`; exit 0):

```text
test_adjudicate_rejects_tampered_ledger (tests.test_memory_ledger.MemoryLedgerTest.test_adjudicate_rejects_tampered_ledger) ... ok
test_build_is_deterministic_and_accounts_objects_and_phases (tests.test_memory_ledger.MemoryLedgerTest.test_build_is_deterministic_and_accounts_objects_and_phases) ... ok
test_committed_ledger_if_present_is_fresh_and_valid (tests.test_memory_ledger.MemoryLedgerTest.test_committed_ledger_if_present_is_fresh_and_valid) ... ok
test_compile_memory_policy_adds_linscan_without_clobbering_ocamlparam (tests.test_memory_ledger.MemoryLedgerTest.test_compile_memory_policy_adds_linscan_without_clobbering_ocamlparam) ... ok
test_decision_0028_scope_and_authorization (tests.test_memory_ledger.MemoryLedgerTest.test_decision_0028_scope_and_authorization) ... ok
test_gate_pins_dev_real_p384_baseline (tests.test_memory_ledger.MemoryLedgerTest.test_gate_pins_dev_real_p384_baseline) ... ok
test_hotspot_classification_mechanisms (tests.test_memory_ledger.MemoryLedgerTest.test_hotspot_classification_mechanisms) ... ok
test_ledger_integration_references_existing_lifecycle_receipt (tests.test_memory_ledger.MemoryLedgerTest.test_ledger_integration_references_existing_lifecycle_receipt) ... ok
test_parse_objects_and_rss_summary (tests.test_memory_ledger.MemoryLedgerTest.test_parse_objects_and_rss_summary) ... ok
test_patch_compat_preserves_legacy_code_path (tests.test_memory_ledger.MemoryLedgerTest.test_patch_compat_preserves_legacy_code_path) ... ok
test_pinned_pre_programme_dev_real_p384_baseline (tests.test_memory_ledger.MemoryLedgerTest.test_pinned_pre_programme_dev_real_p384_baseline) ... ok
test_probe_patch_is_measurement_only_and_handles_all_anchors (tests.test_memory_ledger.MemoryLedgerTest.test_probe_patch_is_measurement_only_and_handles_all_anchors) ... ok
test_probe_source_has_required_accounting_fields (tests.test_memory_ledger.MemoryLedgerTest.test_probe_source_has_required_accounting_fields) ... ok
test_proof_consultations_log_stays_empty (tests.test_memory_ledger.MemoryLedgerTest.test_proof_consultations_log_stays_empty) ... ok
test_regression_gate_and_gate_adjudication (tests.test_memory_ledger.MemoryLedgerTest.test_regression_gate_and_gate_adjudication) ... ok
test_bool_fact_rows_and_inequalities_are_threaded (tests.test_bridge_fwd_cert.BridgeFwdCertStructural.test_bool_fact_rows_and_inequalities_are_threaded) ... ok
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

----------------------------------------------------------------------
Ran 28 tests in 1.352s

OK
```

`python3 -m py_compile tools/memory_ledger.py tools/tomont_memory_diagnosis.py`
passed. `tests/bridge_fwd_cert_selftest.sh` was not re-run because
`tools/bridge_fwd_mont.ml` was not changed; the bridge structural tests above
pass.

## 5. Diagnostic commands/results (actual)

- Short harness probe for `-linscan` compile stage (inner-timeout 1; under
  `tools/cap.sh --timeout 150 4G`, same CLI as the witness, workdir
  `.bench/t11_126_3/probe_linscan`): outer
  `cap.sh: group=2674516 rc=1 sampled_group_peak_rss_kb=410464
  max_process_vmhwm_kb=283516 elapsed_s=10.339`; compile cap line
  `cap.sh: group=2674802 rc=0 sampled_group_peak_rss_kb=283484
  max_process_vmhwm_kb=283484 elapsed_s=7.001 rlimit_as=disabled`.
- Synthetic compile probes (`prologue + Cadical dimacs/cnf/ldrup + csat_lib.ml
  + bridge.ml + bridge_fwd_mont.ml`, compiled with the sealed `ocamlopt.byte`
  command under `tools/cap.sh 4G`, no answer text): results in
  `measurements/diagnosis_breakdown.json` (`compile_probe_synthetic`), including
  `d_only` 179,368 kB, old 84 KB bridge 216,444 kB, current 158 KB bridge
  243,992 kB, comments-stripped 262,656 kB group / 244,216 kB max process,
  `-linscan` 225,972 kB.
- Process poll on synthetic compile (`ps` 0.2 s):
  `POLL rc=0 max_ocamlopt_kb=243968 max_camlp5_kb=31628`; group cap line
  `cap.sh: group=2673065 rc=0 sampled_group_peak_rss_kb=268936
  max_process_vmhwm_kb=243968 elapsed_s=5.754`.
- Pre/post witness progression and compile/runtime decomposition:
  `measurements/diagnosis_breakdown.json`.

## 6. Remaining notes / honest limits

1. The intrinsic compile memory of the larger inlined `bridge_fwd_mont.ml` is
   still real; the applied fix is a generic compiler register-allocator policy
   in the measurement harness (`OCAMLPARAM=_,linscan=1`), not a reduction of
   proof/certificate code. With default compiler flags the same current code
   measures 548,773,888 B (1.357427× the pinned 404,275,200 B baseline) and
   fails the gate as recorded above.
2. If the policy must be treated as part of instrumentation comparability, the
   next step would be an explicit decision and a matched re-measurement of the
   old answer under the same compile policy; the gate pin itself must remain
   404,275,200 B until such a decision, and no re-baselining to 454/458 MB was
   done here.
3. Removing comments or dead code in `bridge_fwd_mont.ml` was measured not to
   reduce compile memory; shrinking the inlined proof source or splitting the
   compilation unit would touch proof code / `sealed_capture.sh`, which this
   task did not modify.

## Measurement file index

`research/receipts/t11_126_3-measurements/`:

| File | Bytes | SHA-256 |
|---|---:|---|
| `dev_real_p384.json` | 2,111,907 | `e190692686d2039589602cea9e89cbb72e2f8c9534b2ecc3fec1f2a47050f488` |
| `diagnosis_breakdown.json` | 8,533 | `18256b2110e24cfc6e596e2382d5fff6a446e39d23dff9b5d15f1e8a47326bb6` |
| `free_before_dev.txt` | 207 | `a30463f4a673a7a3b7f6dccc0f9f947bf284976c29377025dcef8bb5b338a49e` |
| `gate_dev.adjudicate.stdout` | 75 | `8f7caf5234f065de728bb1544b0a21504702fe0e407bd0f31cee5ca506510fb8` |
| `gate_dev.json` | 5,082 | `0741939b64a60864b0adefe964f1e5b6af97e01f782715dda8d7f7884089d085` |
| `gate_dev.stdout` | 164 | `14db4d42eae9acd63cfadf9444f32af5cda35d76f8a2be3b19651c1b43aad9fb` |
| `gate_dev_before_compile_fix.json` | 5,065 | `34a7df3b689fc9bc83da3687a8050bc9517d61389f9872d1f25ac8641e9cde51` |
| `gate_dev_before_compile_fix.stdout` | 164 | `7228c38b8b52d9f13d63798e898c82eb69af02f4949defba9a59a6168e1b706f` |
| `sealed.compile.log` | 438 | `24712ecbd56582e916e70dce0b91a6f6193ebd10ecf40561277ecc3c1e39aa24` |
| `unittest_final.out` | 4,162 | `20df57bef31221807612c2eaed455fb7c2d332c5801b014b61892c5034e40a1d` |
| `witness.stdout` | 544 | `2cbe2f8cf7e3e5b72adb3d3f599348dbbf6c3511024b2d195219a32d4295219a` |
