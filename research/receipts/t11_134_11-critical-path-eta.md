# T11.134.11 — Critical-path-aware ETA and historical resource forecasting

- **Task:** T11.134.11 (P1) — combine critical-path dependency durations, historical phase durations, available parallelism and uncertainty; forecast duration/peak memory; identify the dominant remaining dependency; explain ETA changes; calibrate on held-out runs including interrupted/resource-exhausted outcomes.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Language/authority:** native Rust, JSON and Markdown only. No new crate dependency; no `.py` file created, edited, renamed or deleted; no trusted verdict path changed (the estimator remains diagnostic only; the verdict is unchanged in `crate::native::check` / `crate::native::lrat::check`). Protected paths were not opened; `research/axis-a/proof-consultations.jsonl` remains 0 lines (`proof-consultations-lines.txt`).
- **Measurements:** `research/receipts/t11_134_11-measurements/`. All changed/added blobs are below 8,388,608 bytes; largest is `src/tools/verify.rs` at 267,208 bytes (`blob-sizes.txt`).

## 1. Files changed / added

Modified:
- `src/tools/estimator.rs` — additive `Sample.dependency_durations_ms`; `PathSegmentSpec`, `PathSegmentEstimate`, `CriticalPathEstimate`, `RemainingDependency`, `EtaSnapshot`; `ProfileStore::predict_critical_path`, `has_dependency_history`, `dominant_remaining_dependency_json`, `eta_snapshot`, `prior_store_without_latest`; `explain_eta_change`; peak-memory forecast method/context metadata; per-outcome held-out duration/peak-memory/resource-exhaustion metrics, deterministic split metadata and explicit small-sample limitation field.
- `src/tools/verify.rs` — read-only `build_plan` now computes critical-path ETA, bounded parallelism disclosure, peak-memory/budget combination, dominant remaining dependency and ETA-change explanation; records real per-dependency elapsed durations (claim roles/task step obligations) into profile samples; signals updated honestly.
- `src/tools/observability.rs` — human plan rendering prints `critical_path_eta`, `dominant_remaining_dependency` and `eta_change`.
- `src/tools/cli_contract.rs` — `--fields` allowlist accepts the additive plan fields `dominant_remaining_dependency` and `eta_change`.
- `schemas/tekmerion.execution-plan.v1.json`, `schemas/tekmerion.verification-plan.v1.json` — additive optional top-level `dominant_remaining_dependency` and `eta_change` properties.
- `schemas/tekmerion.run-profile.v1.json` — additive optional sample `dependency_durations_ms` object.
- `tests/t11_134_8_support/schema_baseline.json` — regenerated with `target/debug/schema_conformance --root . --write-baseline ...`; conformance is `ok:true`, `breaking_changes:0`.
- `tests/t11_133_6_plan_estimator.rs`, `tests/t11_133_9_evidence_intelligence.rs` — added the new `Sample.dependency_durations_ms` field to existing test constructors (additive only).

Added:
- `tests/t11_134_11_critical_path_eta.rs` — seven native Rust integration tests (see §4).
- `research/receipts/t11_134_11-critical-path-eta.md` and `research/receipts/t11_134_11-measurements/**`.

No `port_inventory --write` regeneration was needed: `target/debug/port_inventory --check` remains green.

## 2. Implementation

### 2.1 Critical-path-aware duration ETA

- `ProfileStore::predict_critical_path` combines ordered path segments from persisted profile history. Each `PathSegmentSpec` prefers recorded `dependency_durations_ms` (real claim-role/task-step elapsed timing) when every segment has that history; otherwise the plan uses the ordered recorded `phase_durations_ms` phases. Missing segments make the whole forecast `available=false` with the missing segment ids listed; no partial or fabricated ETA is returned.
- Parallelism is bounded and truthful: native verification is a single worker (`--jobs` values other than 1 are refused), so `parallelism {workers:1, permitted_jobs:1, bounded:true}` is reported. A larger caller-permitted job count still yields the same serial critical-path sum and states that no concurrency speedup is applied.
- Uncertainty is propagated by summing per-segment empirical 10th/90th quantile bounds (`quantiles {low:0.1, high:0.9}`); one-sample segments are widened to 0.5x..2x their median, zero-spread segments to 0.75x..1.25x; the profile calibration factor is applied and stated. The method is stated in `method` and `uncertainty_method`.
- Cold/missing history returns `available=false`, null point/lower/upper and explicit reasons. `estimated_duration` keeps its existing whole-run empirical fields for backward compatibility and adds additive `method`, `parallelism` and `critical_path_eta`.

### 2.2 Dominant remaining dependency

- `dominant_remaining_dependency` selects deterministically from detected missing/stale dependencies when any remain: estimated dependency duration desc (from profile dependency history, when available), then recorded bytes desc, then path asc, then role asc. Evidence includes path/role/exists/bytes/reason, duration estimate/lower/upper, sample count and source.
- When no dependency remains, it selects the largest available critical-path segment by median point (tie: id asc) and reports source/sample count/interval/confidence evidence.
- When neither exists, it returns `available=false` with the reason. Existing `most_expensive_remaining_dependency` is preserved.

### 2.3 Peak-memory forecast and budget combination

- Existing empirical median/bounds over recorded `peak_memory_bytes` are retained and extended with explicit `method`, `quantiles` and `context`. Per-phase/per-dependency peak memory is not recorded in profiles, so `context {available:false, phase_memory_available:false, critical_path_memory_available:false, reason:...}` is reported instead of inventing one.
- Plan `expected_peak_memory.budget` combines the memory forecast with the existing `budget_exceed_likelihood` memory risk (`limit_bytes`, memory `exceed_likelihood`, combined budget-exceed probability/method). No profile peak samples yields `available=false` with a reason.

### 2.4 Deterministic ETA-change explanation

- `explain_eta_change(prior, current)` compares deterministic snapshots and emits only causes whose recorded values actually differ, each with prior/current values and a numeric description. Supported cause codes: `critical_path_changed`, `historical_phase_durations_changed`, `sample_count_changed`, `parallelism_changed`, `cache_reuse_changed`, `resource_budget_changed`, `memory_pressure_changed`, `calibration_changed`, `outcome_mix_changed` (plus `confidence_changed` and a fallback `estimate_changed` if only the point moved).
- The plan's prior snapshot is the profile history replayed deterministically without the latest sample (`profile_history_excluding_latest_sample`); the current snapshot is `current_profile_history`. No prior/insufficient history returns `available=false` with a reason and null delta/percent. `delta_ms` and `delta_percent` are computed only when both points exist; no fixed percentage is invented.

### 2.5 Held-out calibration including interrupted/resource-exhausted outcomes

- `evaluate_heldout` now reports per-outcome `duration` (evaluated, MAE ms, mean absolute relative error, interval evaluated/coverage), per-outcome `peak_memory` (evaluated, MAE bytes, relative error, interval coverage), and per-outcome `resource_exhaustion` (evaluated, actual count, Brier score, mean predicted probability), with deterministic ordering/every-third split metadata, exact counts and both `note` and `small_sample_limitation` (<10 samples).
- No wall clock or randomness enters the split or metrics (`split.wall_clock_used=false`, `split.randomness_used=false`).

## 3. Held-out calibration measurements (actual `tekmerion stats --json`)

Both demonstrations are saved as raw JSON in `research/receipts/t11_134_11-measurements/`, with a derived Markdown table in `calibration-summary.md`. Both holdouts are small (<10) and are labelled as such; they are not claims of calibrated certainty.

Commands:

```text
target/debug/tekmerion stats --state-dir /tmp/tekmerion-t11-134-11-committed-state --json
  > research/receipts/t11_134_11-measurements/heldout-calibration-committed-evidence.json
target/debug/tekmerion stats --state-dir /tmp/tekmerion-t11-134-11-real-state --json
  > research/receipts/t11_134_11-measurements/heldout-calibration-real-runs.json
```

1. **Committed-evidence fixture** (`fixture-profiles-committed-evidence.json`): 14 real samples whose duration, peak memory, outcome and recorded per-phase timings were extracted from committed completion-report JSONs under `research/receipts/` (six verified certificate reports, two inconclusive certificate failures, one interrupted report, five resource-exhausted reports: timeout/memory/cpu). Deterministic ordinal timestamps 1..14 order the evidence; no measured value was altered.
   - total/train/holdout = 14/10/4; outcomes success 6, failure 2, interrupted 1, resource_exhausted 5; holdout has one of each of success/failure/interrupted/resource_exhausted.
   - duration: evaluated 4, MAE 124.0477 ms, mean abs relative error 1.915, interval coverage 0.25; by outcome: success MAE 0.064/cov 1, failure 3.771/cov 0, interrupted 346.18/cov 0, resource_exhausted 146.176/cov 0.
   - peak memory: evaluated 4, MAE 2551808 bytes, rel error 0.3861, interval coverage 0.5; by outcome: success 864256, failure 1253376, interrupted 4100096, resource_exhausted 3989504.
   - resource exhaustion: evaluated 4, actual 1, Brier 0.21; by outcome Brier success/failure/interrupted 0.16 and resource_exhausted 0.36 (mean predicted probability 0.4).
   - limitation: `held-out sample count is 4 (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty`.

2. **Real CLI runs** (`real-run-profiles.json`, `real-runs-summary.jsonl`): nine real `tekmerion verify` invocations on `tests/fixtures/native/add_comm_8.cert` — five verified successes, two SIGINT-interrupted runs, one resource-exhausted-timeout and one resource-exhausted-memory run.
   - total/train/holdout = 9/6/3; outcomes success 5, failure 0, interrupted 2, resource_exhausted 2; holdout outcomes success 1, interrupted 1, resource_exhausted 1.
   - duration: evaluated 3, MAE 134.1557 ms, rel error 0.894, interval coverage 0; by outcome success 3.381/0.7125, interrupted 349.538/0.9961, resource_exhausted 49.548/0.9732.
   - peak memory: evaluated 3, MAE 118784 bytes, rel error 0.0036, interval coverage 0.3333; by outcome success 172032, interrupted 159744, resource_exhausted 24576.
   - resource exhaustion: evaluated 3, actual 1, Brier 0.25; per outcome success/interrupted 0.0278, resource_exhausted 0.6944.
   - limitation: `held-out sample count is 3 (<10); ... not a claim of calibrated certainty`.

### Plan demonstration (`plan-warm-real.json`, `plan-warm-real.txt`, `plan-cold.json`, `plan-dry-run-real.json`)

Real profile state (the nine real runs above) with `--plan --json --timeout 5ms --memory-limit 30000000`:

- `estimated_duration.critical_path_eta`: available true, point 16.732 ms, lower 16.564 ms, upper 18.24 ms, 5 segments, `parallelism {workers:1, permitted_jobs:1, bounded:true}`, confidence low. The profile calibration factor was 4.0 (saturated by the existing calibration rule on the long interrupted/resource-exhausted attempts); the basis states `calibration factor 4.000`.
- `expected_peak_memory`: available true, median 32927744 bytes, lower 32822067, upper 33033421, `context.available=false` with the per-phase/per-dependency reason, and `budget` with limit 30000000, memory exceed likelihood 1, combined probability 1.
- `dominant_remaining_dependency`: available true, kind `critical-path-segment`, id `load_semantics` (median 1.305 ms over 5 samples), selection rule and tie-break recorded.
- `eta_change`: available true, prior source `profile_history_excluding_latest_sample`, current source `current_profile_history`, delta 13.717 ms (260.631%), causes `sample_count_changed`, `calibration_changed`, `outcome_mix_changed` with actual prior/current values.
- Cold state (`plan-cold.json`): `critical_path_eta.available=false` with reason and null point, `dominant_remaining_dependency.available=false` with reason, `eta_change.available=false` with reason and null delta; no invented values.

## 4. Tests (actual outputs)

New suite `tests/t11_134_11_critical_path_eta.rs` — 7 tests covering:
1. critical-path combine of phase and dependency history, serial parallelism=1/no invented concurrency, quantile uncertainty, single-sample widening, cold/missing-segment unavailable;
2. deterministic dominant remaining dependency selection/evidence, equal-score path/role tie-break, critical-path fallback and unavailable;
3. peak-memory forecast bounds/context/unavailable and combined budget likelihood;
4. ETA-change explanation for every supported cause plus no-prior/no-point/unchanged cases and deterministic repeat;
5. held-out calibration per-outcome metrics for success/failure/interrupted/resource_exhausted, deterministic split, limitation note, empty store;
6. committed-evidence fixture schema validity and deterministic calibration;
7. CLI plan JSON/human/fields/dry-run/cold output, schema validation against updated execution-plan, verification-plan and run-profile schemas, determinism, no ANSI.

Capped test command and actual results (`tests-required-capped-7g.txt`):

```text
tools/cap.sh --timeout 900 7G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --test t11_133_6_plan_estimator --test t11_133_8_flight_recorder --test t11_133_9_evidence_intelligence --test t11_133_4_ai_contract --test t11_133_1_cli_discovery --test t11_134_8_hardening_schema_lifecycle --test t11_130_observability --test t11_134_11_critical_path_eta
t11_130_observability: test result: ok. 12 passed; 0 failed
t11_133_1_cli_discovery: test result: ok. 8 passed; 0 failed
t11_133_4_ai_contract: test result: ok. 5 passed; 0 failed
t11_133_6_plan_estimator: test result: ok. 4 passed; 0 failed
t11_133_8_flight_recorder: test result: ok. 5 passed; 0 failed
t11_133_9_evidence_intelligence: test result: ok. 6 passed; 0 failed
t11_134_11_critical_path_eta: test result: ok. 7 passed; 0 failed
t11_134_8_hardening_schema_lifecycle: test result: ok. 7 passed; 0 failed
cap.sh: group=1376951 rc=0 sampled_group_peak_rss_kb=577928 max_process_vmhwm_kb=423396 elapsed_s=91.348
```

Library unit tests (`unit-estimator.txt`, `unit-execution-plan.txt`):

```text
cargo test -j1 --offline --lib estimator::tests
running 8 tests
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 1326 filtered out
cap.sh: group=1392176 rc=0 sampled_group_peak_rss_kb=3012776 max_process_vmhwm_kb=3089948 elapsed_s=6.952

cargo test -j1 --offline --lib execution_plan::tests
running 2 tests
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1332 filtered out
cap.sh: group=1392489 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.028
```

## 5. Resources and repository checks (actual outputs)

- `free -g` before the final checks (`free-g.txt`): `Mem: 125 total, 102 used, 15 free, 22 available; Swap: 125 used`.
- **8G cap refusal (`cap-8g-refusal.txt`):** the requested 8G cap was refused by the mandatory 3x preflight because the editor held ~55 GiB and available memory was 22G:

```text
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin tekmerion
cap.sh: REFUSE: available=22G (23068672 kB) < 3x requested cap (8388608 kB; need 25165824 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=22 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=refuse override=0
```

  The successful capped build used the largest preflight-allowed cap at the time, 7G, with the required debug flags (`build-capped-7g.txt`):

```text
tools/cap.sh --timeout 900 7G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin tekmerion
Finished `dev` profile [unoptimized] target(s) in 12.40s
cap.sh: group=1376446 rc=0 sampled_group_peak_rss_kb=4765544 max_process_vmhwm_kb=4745464 elapsed_s=12.421
```

  All test runs above used the 7G cap.

- Schema conformance (`schema-conformance.txt`, full JSON `schema-conformance.json`):

```text
schema_conformance: ok (49 schema(s), breaking=0, additive=0)
```

- Port inventory (`port-inventory-check.txt`):

```text
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516324 markdown_bytes=50998
```

- No `.py` changed (`python-files-status.txt` is empty; command `git status --porcelain -- '*.py'` printed nothing).
- Protected consultation ledger (`proof-consultations-lines.txt`): `0 research/axis-a/proof-consultations.jsonl`.
- Blob sizes (`blob-sizes.txt`): largest listed file 267,208 bytes (`src/tools/verify.rs`), all below 8,388,608 bytes.
- Receipt lint (`receipt-lint-after.txt`): `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts` (actual output after writing this receipt; the native `target/debug/receipt_lint` scans the receipt directory).

## 6. Literature / standards context (not repository measurements)

Network was available through the fetch tool on 2026-12-21. These are literature/standards context only, not Tekmerion measurements:

- Critical Path Method / PERT: Wikipedia, "Critical path method" (retrieved 2026-12-21 via fetch): CPM identifies the longest chain of dependent activities; PERT combines activity durations stochastically; "as-built" critical-path analysis compares planned vs actual schedules. This motivates serial critical-path summation of per-segment history and ETA-change causes.
- Conformal prediction: Wikipedia, "Conformal prediction" (retrieved 2026-12-21 via fetch): split/inductive conformal prediction gives distribution-free intervals under exchangeability using held-out calibration scores; concept drift can reduce p-values and signal distribution shift. Tekmerion uses small empirical quantile intervals with explicit widening, not a guaranteed conformal coverage claim; its held-out interval coverage is reported honestly.
- Proper scoring: Wikipedia, "Brier score" (retrieved 2026-12-21 via fetch; Brier 1950; Gneiting & Raftery 2007): for binary events the Brier score is the mean squared probability error and a strictly proper scoring rule, lower is better, with large samples needed for rare events. Tekmerion reports per-outcome Brier scores for resource exhaustion and states the small-sample limitation (<10 holdout samples).

## 7. Limitations / honest blockers

- 8G `tools/cap.sh` builds/tests were refused by the 3x memory preflight while the host editor held ~55 GiB. The 7G cap was the largest allowed and is recorded above. The orchestrator should re-run with 8G if more available memory returns.
- Peak-memory per-phase/per-dependency context is unavailable because profiles record only per-run peak memory and phase elapsed durations; the plan reports `context.available=false` with that reason.
- Per-dependency duration history is recorded from real claim-role/task-step obligation timings; certificate runs use recorded phase history. No per-dependency certificate history is invented.
- The existing calibration rule saturates at factor 4.0 on the real-run profile because interrupted/resource-exhausted attempts have long durations relative to prior predictions; the plan explains this via `calibration_changed` and states the factor. Held-out intervals therefore have low coverage on long interrupted/resource-exhausted outcomes; the calibration sections label these as small deterministic holdouts, not calibrated certainty.
- The committed-evidence fixture uses deterministic ordinal timestamps because those committed reports do not carry a recorded timestamp; outcome/duration/peak/phase values are copied from the committed files and are not altered.
- Acceptance "pushed/mirrored" is left to the orchestrator; this task made no commit, push or branch operation.
