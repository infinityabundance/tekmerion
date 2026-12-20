# T11.126.13 — Decision record and gate scope for runtime-stage cgroup memory

Task: define the permanent regression-gate scope for cgroup memory, implement a
fail-closed runtime-stage cgroup scope, test it, and run it on the existing
measurements/receipts.

## Files changed

| file | change |
|---|---|
| `research/decisions/0029-runtime-stage-cgroup-gate.md` | New decision record: permanent overall-cgroup pin scope unchanged; explicit supplemental `runtime_stage` gate scope with fail-closed stage validation, historical-measurement handling, honesty conditions, and unchanged pin/thresholds. |
| `tools/memory_ledger.py` | Added `runtime_stage_attribution_info()` (validates schema/boundary/sample counts/overall-peak consistency, reports explicit unavailable reasons); added taxonomy field `runtime_stage_cgroup_peak_bytes` with honest unavailable/null semantics; added `gate_scope` (`overall` default, `runtime_stage` supplemental), `--gate-scope` CLI option, `gate_scope_info`, `cgroup_stage_attribution`, non-gating `reference_metrics`, and adjudication of `gate_scope`. `PINNED_BASELINES` and thresholds were not changed. |
| `tests/test_memory_ledger.py` | Added stage fixture helper and focused tests for valid runtime-stage comparison, overall gate honesty/no silent waiver, missing/stale stage fail-closed classification, mismatched compile-policy refusal, historical pinned baseline missing-stage classification, pin/threshold unchanged, taxonomy unavailable/measured semantics, and decision 0029 presence. Updated taxonomy required field set. |
| `research/receipts/t11_126_13-runtime-stage-cgroup-gate.md` | This receipt. |
| `research/receipts/t11_126_13-measurements/` | Gate stdout/rc/JSON/adjudication evidence, compact gate summary, input measurement index, test transcript, lint output; index below. |

`tools/tomont_memory_diagnosis.py` already carried `rss_stage_attribution` and
the safe compile flags from T11.126.12 and was not modified. The pinned
baseline `PINNED_BASELINES["dev_real_p384"]` (404,275,200 B, sha256
`bcb20356…`) and all gate thresholds are unchanged. Proof code, compile flags,
frozen sealed evidence, historical receipts, `.ots` anchors, and the pinned
attempt-2 answer were not touched.

## 1. Decision summary (decision 0029)

Decision `research/decisions/0029-runtime-stage-cgroup-gate.md` chooses option
(c): retain the permanent overall-cgroup pin and add a clearly labelled
supplemental runtime-stage gate with explicit classification.

- The permanent default gate scope remains `overall`
  (`comparison_mode=permanent_pin`, `gate_scope=overall`): `peak_cgroup_bytes`
  (whole capture including harness compile setup) is compared against the
  permanent pin 404,275,200 B at the unchanged `peak_cgroup_factor = 1.10`.
  No re-baselining, threshold change, or waiver.
- `--gate-scope runtime_stage` is supplemental. It replaces only the gating
  cgroup metric with `runtime_stage_cgroup_peak_bytes` =
  `parsed.rss_stage_attribution.runtime_stage_max_current_bytes` (maximum
  sampled cgroup `memory.current` after the `capture/sealed.exe`
  link-completion boundary), keeps the same 1.10 factor and the other metrics,
  records `gate_scope`/`gate_scope_info` and per-side stage provenance, and
  reports the overall cgroup pair as a non-gating `reference_metrics` entry so
  the compile-stage residual is not hidden.
- Stage validation is fail closed: both sides must carry a valid
  `tekmerion.rss-stage-summary/v1` attribution with valid boundary, positive
  runtime samples/metric, sample counts consistent with `rss_summary`, and a
  runtime value not exceeding the recorded overall cgroup peak. Missing,
  malformed, stale, or inconsistent stage fields yield `overall=not_comparable`
  (exit 3) with explicit reasons; historical measurements without stage fields
  are never back-filled or inferred. Mismatched compile policy remains refused
  in `matched_policy_pair` mode and `not_comparable` in `permanent_pin` mode.
- The taxonomy names `runtime_stage_cgroup_peak_bytes` with explicit sampled
  caveats and unavailable/null reason semantics for historical measurements.

## 2. Focused tests (verbatim)

Command:

```bash
python3 -m py_compile tools/memory_ledger.py tools/tomont_memory_diagnosis.py tools/rss_sampler.py tests/test_memory_ledger.py tests/test_tomont_memory_diagnosis.py && \
python3 -m unittest tests.test_memory_ledger tests.test_tomont_memory_diagnosis tests.test_rss_sampler tests.test_cap_rss -v
```

Actual output (full transcript in
`research/receipts/t11_126_13-measurements/tests_verbatim.txt`, exit 0):

```text
test_adjudicate_rejects_tampered_ledger (tests.test_memory_ledger.MemoryLedgerTest.test_adjudicate_rejects_tampered_ledger) ... ok
test_build_is_deterministic_and_accounts_objects_and_phases (tests.test_memory_ledger.MemoryLedgerTest.test_build_is_deterministic_and_accounts_objects_and_phases) ... ok
test_committed_ledger_if_present_is_fresh_and_valid (tests.test_memory_ledger.MemoryLedgerTest.test_committed_ledger_if_present_is_fresh_and_valid) ... ok
test_compile_memory_policy_adds_linscan_without_clobbering_ocamlparam (tests.test_memory_ledger.MemoryLedgerTest.test_compile_memory_policy_adds_linscan_without_clobbering_ocamlparam) ... ok
test_decision_0028_scope_and_authorization (tests.test_memory_ledger.MemoryLedgerTest.test_decision_0028_scope_and_authorization) ... ok
test_decision_0029_runtime_stage_gate_scope (tests.test_memory_ledger.MemoryLedgerTest.test_decision_0029_runtime_stage_gate_scope) ... ok
test_gate_compile_policy_and_taxonomy_classification (tests.test_memory_ledger.MemoryLedgerTest.test_gate_compile_policy_and_taxonomy_classification) ... ok
test_gate_pins_dev_real_p384_baseline (tests.test_memory_ledger.MemoryLedgerTest.test_gate_pins_dev_real_p384_baseline) ... ok
test_gate_runtime_stage_missing_or_stale_fails_closed (tests.test_memory_ledger.MemoryLedgerTest.test_gate_runtime_stage_missing_or_stale_fails_closed) ... ok
test_gate_runtime_stage_scope_supplemental_and_overall_honest (tests.test_memory_ledger.MemoryLedgerTest.test_gate_runtime_stage_scope_supplemental_and_overall_honest) ... ok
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
test_runtime_stage_scope_historical_pin_missing_stage_not_comparable (tests.test_memory_ledger.MemoryLedgerTest.test_runtime_stage_scope_historical_pin_missing_stage_not_comparable) ... ok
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
Ran 56 tests in 11.531s

OK
```

## 3. Gate runs on existing measurements (verbatim)

Input measurements are the T11.126.12 matched-policy fixed pair:
`.bench/t11_126_12/old_fix.json` (2,112,306 B, sha256
`6deb406b4fe719d6f9d7bbdb0cf90421d6aa912747b22ea6a32aef962bd35d86`) and
`.bench/t11_126_12/current_witness_fix.json` (2,112,497 B, sha256
`b56e3dd7f8bf0b38e8179227e586d63c62d6f121cbb9a5bcce2069973b800c65`). Both
carry valid `rss_stage_attribution` and the same recorded compile policy
`_,linscan=1,nodynlink=1,compact=1`.

### 3.1 Permanent pin comparison (overall scope, unchanged)

Command:

```bash
python3 tools/memory_ledger.py gate \
  --candidate-measurement .bench/t11_126_12/current_witness_fix.json \
  --out-json .bench/t11_126_13/gate_pinned_vs_current_witness_fix.json
```

Actual output (`measurements/gate_pinned_vs_current_witness_fix.stdout`, exit 3):

```text
memory_ledger: gate=not_comparable comparable=False matched_workload=True matched_instrumentation=False comparison_mode=permanent_pin gate_scope=overall compile_policy=mismatch_recorded_vs_unrecorded sha256=0c5a262d1fec66c6e72dce0dfff9563ec78168da6a5b0b40112d79e38dc08613
```

Adjudication (`measurements/gate_pinned_vs_current_witness_fix.adjudicate.stdout`, exit 0):

```text
memory_ledger: adjudicate=ok gate_overall=not_comparable matched=True inspector=True
```

The permanent pin remains verified at `peak_cgroup_bytes = 404275200`
(`permanent_pin.expected_metrics.peak_cgroup_bytes = 404275200`,
`permanent_pin_verified = true`); the comparison is `not_comparable` because
the historical baseline recorded no compile policy and the candidate records
`_,linscan=1,nodynlink=1,compact=1`. The overall cgroup pair recorded in the
gate is 404,275,200 B vs 333,594,624 B (ratio 0.825167).

### 3.2 Matched-policy pair — overall gate still honest

Command:

```bash
python3 tools/memory_ledger.py gate \
  --baseline-measurement .bench/t11_126_12/old_fix.json \
  --candidate-measurement .bench/t11_126_12/current_witness_fix.json \
  --matched-policy-comparison \
  --out-json .bench/t11_126_13/gate_old_fix_vs_current_witness_fix_overall.json
```

Actual output (`measurements/gate_old_fix_vs_current_witness_fix_overall.stdout`, exit 1):

```text
memory_ledger: gate=fail comparable=True matched_workload=True matched_instrumentation=True comparison_mode=matched_policy_pair gate_scope=overall compile_policy=matched sha256=7c658511339e76a38d164d2b1a6f3a83a85beaff20cbeab085f28824f74f52fb
```

Adjudication (`measurements/gate_old_fix_vs_current_witness_fix_overall.adjudicate.stdout`, exit 0):

```text
memory_ledger: adjudicate=ok gate_overall=fail matched=True inspector=True
```

`peak_cgroup_bytes` is 268,271,616 B -> 333,594,624 B, ratio **1.243496**,
status **fail** (unchanged 1.10 factor). The overall gate is still an honest
fail on whole-capture cgroup memory.

### 3.3 Matched-policy pair — supplemental runtime-stage gate

Command:

```bash
python3 tools/memory_ledger.py gate \
  --baseline-measurement .bench/t11_126_12/old_fix.json \
  --candidate-measurement .bench/t11_126_12/current_witness_fix.json \
  --matched-policy-comparison --gate-scope runtime_stage \
  --out-json .bench/t11_126_13/gate_old_fix_vs_current_witness_fix_runtime_stage.json
```

Actual output (`measurements/gate_old_fix_vs_current_witness_fix_runtime_stage.stdout`, exit 0):

```text
memory_ledger: gate=pass comparable=True matched_workload=True matched_instrumentation=True comparison_mode=matched_policy_pair gate_scope=runtime_stage compile_policy=matched sha256=b8dc57d40e7da9f61a38f16e503b311c414035386e0cb57184140a71803b4f68
```

Adjudication (`measurements/gate_old_fix_vs_current_witness_fix_runtime_stage.adjudicate.stdout`, exit 0):

```text
memory_ledger: adjudicate=ok gate_overall=pass matched=True inspector=True
```

Exact numbers/config from `measurements/t11_126_13_gate_summary.json`:

- `runtime_stage_cgroup_peak_bytes`: baseline **267,190,272** B, candidate
  **271,958,016** B, ratio **1.017844**, status **pass** (threshold 1.10).
- `gate_scope = runtime_stage`, `gate_scope_info.supplemental = true`,
  `comparison_mode = matched_policy_pair`, `compile_policy = matched`.
- Non-gating reference: overall `peak_cgroup_bytes` 268,271,616 B ->
  333,594,624 B, ratio 1.243496, status
  `informational_excluded_from_runtime_stage_scope`, `gating = false`.
- Stage attribution available on both sides (source field
  `parsed.rss_stage_attribution.runtime_stage_max_current_bytes`).

### 3.4 Permanent pin with runtime-stage scope — historical fail-closed

Command:

```bash
python3 tools/memory_ledger.py gate \
  --candidate-measurement .bench/t11_126_12/current_witness_fix.json \
  --gate-scope runtime_stage \
  --out-json .bench/t11_126_13/gate_pinned_vs_current_witness_fix_runtime_stage.json
```

Actual output (`measurements/gate_pinned_vs_current_witness_fix_runtime_stage.stdout`, exit 3):

```text
memory_ledger: gate=not_comparable comparable=False matched_workload=True matched_instrumentation=False comparison_mode=permanent_pin gate_scope=runtime_stage compile_policy=mismatch_recorded_vs_unrecorded sha256=04bda712a6829de30feac732b92114c4cbd83fb76a4a33f3db790c4b2352cb21
```

Adjudication (`measurements/gate_pinned_vs_current_witness_fix_runtime_stage.adjudicate.stdout`, exit 0):

```text
memory_ledger: adjudicate=ok gate_overall=not_comparable matched=True inspector=True
```

The historical pinned baseline lacks `rss_stage_attribution`; the gate reports
`runtime_stage_cgroup_peak_bytes.baseline = null`, status `not_comparable`, with
comparability reasons:

```text
compile_memory_policy_mismatch: baseline=unrecorded_legacy_default_flags candidate=explicit_ocamlparam:_,linscan=1,nodynlink=1,compact=1
runtime_stage_attribution_unavailable: baseline: missing parsed.rss_stage_attribution
```

### 3.5 Historical matched-policy pair lacking stage fields

Both pre-T11.126.12 linscan measurements lack `rss_stage_attribution`. Command:

```bash
python3 tools/memory_ledger.py gate \
  --baseline-measurement research/receipts/t11_126_5-measurements/dev_real_p384_old_linscan_matched.json \
  --candidate-measurement research/receipts/t11_126_3-measurements/dev_real_p384.json \
  --matched-policy-comparison --gate-scope runtime_stage \
  --out-json .bench/t11_126_13/gate_old_linscan_vs_current_linscan_runtime_stage_missing.json
```

Actual output (`measurements/gate_old_linscan_vs_current_linscan_runtime_stage_missing.stdout`, exit 3):

```text
memory_ledger: gate=not_comparable comparable=False matched_workload=True matched_instrumentation=True comparison_mode=matched_policy_pair gate_scope=runtime_stage compile_policy=matched sha256=c2a3691b9eba770155978f78c2a830b74f23a237688842699c6c9ed779800251
```

Adjudication (`measurements/gate_old_linscan_vs_current_linscan_runtime_stage_missing.adjudicate.stdout`, exit 0):

```text
memory_ledger: adjudicate=ok gate_overall=not_comparable matched=True inspector=True
```

Both sides report `runtime_stage_attribution_unavailable` with `missing
parsed.rss_stage_attribution`; no stage value is fabricated or inferred. The
non-gating overall reference is 269,930,496 B -> 349,376,512 B, ratio 1.29432.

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
```

## 5. Evidence index

`research/receipts/t11_126_13-measurements/` (all files <= 20,002 bytes, far
below the 8,388,608 B limit):

- `t11_126_13_gate_summary.json` — compact script-derived summary of the five
  gate JSONs (scope, mode, metrics, ratios, stage availability/reasons, pin
  expected metrics, hashes).
- `t11_126_13_input_measurements.json` — path/size/sha256 for the five input
  measurement files.
- `gate_*.stdout`, `gate_*.rc`, `gate_*.json`, `gate_*.adjudicate.stdout`,
  `gate_*.adjudicate.rc` — verbatim gate/adjudication outputs and gate JSONs.
- `tests_verbatim.txt` — full focused test transcript.
- `receipt_lint.out` — receipt lint output.

Full measurement JSONs (referenced by path/sha256/size, not copied here):
`.bench/t11_126_12/old_fix.json` (2,112,306 B, sha256
`6deb406b4fe719d6f9d7bbdb0cf90421d6aa912747b22ea6a32aef962bd35d86`),
`.bench/t11_126_12/current_witness_fix.json` (2,112,497 B, sha256
`b56e3dd7f8bf0b38e8179227e586d63c62d6f121cbb9a5bcce2069973b800c65`),
`research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json`
(2,111,016 B, sha256
`bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`),
`research/receipts/t11_126_5-measurements/dev_real_p384_old_linscan_matched.json`
(2,111,180 B, sha256
`c23acd5f7b8b4d50f033148fd527f6a381565e1073cd5a21c5f12788dbecb067`),
`research/receipts/t11_126_3-measurements/dev_real_p384.json` (2,111,907 B,
sha256 `e190692686d2039589602cea9e89cbb72e2f8c9534b2ecc3fec1f2a47050f488`).

## 6. Honest limitations

- No new witness run was performed in T11.126.13: this task changes gate scope
  and taxonomy/reporting only and uses the T11.126.12 fixed measurements that
  already carry valid stage attribution. Host memory at task time was low
  (`free -g` available 20 GiB), so no heavy run was warranted.
- `runtime_stage_cgroup_peak_bytes` is the maximum sampled cgroup
  `memory.current` at the 1 s `rss_sampler` interval; sub-second peaks can be
  missed. It excludes the compile stage by construction and is not the
  cumulative whole-run `memory.peak_bytes` high-water mark.
- The supplemental runtime-stage gate passes at ratio 1.017844 only within its
  explicit scope and matched-policy conditions. It does not waive the overall
  gate, which still fails at 1.243496, and it does not alter the permanent pin
  comparison, which remains `not_comparable` at 404,275,200 B because the
  historical receipt records no compile policy and no stage attribution.
- Historical measurements without `rss_stage_attribution` classify as
  `not_comparable` under the runtime-stage scope; no stage values were
  fabricated or inferred from the overall cgroup peak or marker data.
- This receipt and decision 0029 contain no mathematical verdict and do not
  create a sealed attempt, retry, or coverage/admission/reserve change.
