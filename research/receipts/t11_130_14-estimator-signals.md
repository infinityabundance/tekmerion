# T11.130.14 — Complete runtime-estimation signal inputs (receipt)

- **Task:** T11.130.14 (P1) — add dependency-graph/critical-path, construction throughput, cache availability, resource contention, search-space evolution and prior-obstruction-pattern inputs where real engine data provides them; wire `estimate_plan` into multi-phase `--dry-run`; keep indeterminate/unavailable honest and calibrate from persisted profiles.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base `4bc6118cbeb76ab75d04142a3c357aa502779b99`.
- **Language/authority:** native Rust, JSON and Markdown only. No new crate dependency; no `.py` file created, edited, renamed or deleted; no network; the plan/estimator remains diagnostic and not on the verdict path (the verdict is unchanged in `crate::native::check` / `crate::native::lrat::check`). Protected paths were not opened; `research/axis-a/proof-consultations.jsonl` remains 0 lines.
- **Measurements:** `research/receipts/t11_130_14-measurements/` (all changed/added blobs are below 8,388,608 bytes; see `blob-sizes.txt`).

## 1. Files changed / added

Modified:
- `src/tools/estimator.rs` — `PlanEstimate` now carries additive `total_point_ms`, `available` and `step_count`; shared summation core `plan_estimate_from_estimates`; `estimate_plan` delegates to it; new `ProfileStore::estimate_phase_plan` builds per-phase `Estimate` steps from real recorded `phase_durations_ms` medians/bounds, applies the persisted calibration factor, and withholds the total unless every phase has an interval.
- `src/tools/execution_plan.rs` — `construction_throughput_json` reads committed `research/axis-a/marginal-cost.json` (per-target measured receipt rows plus aggregate measured rows/windows); `committed_failure_records_json` reads committed `research/failures` records that literally mention a task target.
- `src/tools/verify.rs` — plan/dry-run emits additive `multi_phase_estimate`; `signals` reports the completed real/unavailable inputs (dependency graph + critical-path segment ids/calibration, construction throughput, cache availability with source/profile-observed flags, deterministic resource-contention disclosure, search-space evolution disclosure, profile + committed-failure prior obstruction pattern).
- `src/tools/observability.rs` — human plan rendering prints `multi_phase_estimate`.
- `src/tools/cli_contract.rs` — `--fields` allowlist accepts `multi_phase_estimate`.
- `src/bin/tekmerion.rs` — `--dry-run` also suppresses output-artifact writes unless `--artifact-ref` (same as `--plan`), keeping dry-run read-only for bounded output.
- `schemas/tekmerion.execution-plan.v1.json`, `schemas/tekmerion.verification-plan.v1.json` — additive optional `multi_phase_estimate` object/null.
- `tests/t11_134_8_support/schema_baseline.json` — regenerated with `target/debug/schema_conformance --root . --write-baseline tests/t11_134_8_support/schema_baseline.json`.

Added:
- `tests/t11_130_14_estimator_signals.rs` — four native Rust integration tests (see §6).
- `research/receipts/t11_130_14-estimator-signals.md` and `research/receipts/t11_130_14-measurements/**`.

No `port_inventory --write` regeneration was needed: `port_inventory --check` remains green.

## 2. Per-signal audit (six required inputs)

| Signal | Availability | Real source (file/field/command evidence) |
|---|---|---|
| dependency graph / critical path | **available** | Real nodes from `target.dependencies`; edges from claim `chain` transitions; critical-path durations from persisted profile `phase_durations_ms` / `dependency_durations_ms` history. Fields: `signals.dependency_graph.{nodes,edges,critical_path_*_ms,critical_path_segment_ids,parallelism}` and `estimated_duration.critical_path_eta`. Evidence: `dry-run-warm-cert.json` and `plan-warm-cert.json` (`available=true`, 5 segments, point 4.146 ms, lower 4.048, upper 4.268, workers 1). Cold start: `available=false`, null bounds, explicit reason (`dry-run-cold-cert.json`). |
| construction throughput | **available per measured target; honest unavailable otherwise** | Committed `research/axis-a/marginal-cost.json`: `accepted_rows[]` with `construction_receipt_measured=true` and `construction_receipt_elapsed_s` / `construction_receipt_kernel_sessions` (5 of 279 accepted rows measured), plus `windows[].construction_linked` measured windows. `plan-task-measured.json` for `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT`: `available=true`, `elapsed_s=424.961`, `kernel_sessions=26`, `receipt=research/receipts/xcii668-p384-admission.md`, scope notes whole-receipt elapsed time not divided per task. Non-task targets report `available=false` with “does not apply” (no construction). Unmeasured task rows report `available=false`, `row_present=true`, `measured=false` (`plan-task-unmeasured.json`, `plan-task-obstruction.json`). Aggregate reports 2 measured receipts and windows `v0.5.4..v0.5.5` / `v0.5.5..v0.5.6` (`424.961` s / 2 tasks, `572.434` s / 3 tasks). |
| cache availability | **available from real engine policy / profile observations** | Real cache-source selection: persisted profile `cache_hits`/`cache_misses` when present (`source=profile_cache_observations`), otherwise the documented native engine policy in `ProfileStore::predict_cache_benefit` (`source=engine_cache_policy`: single-pass certificate verification / direct-read task and bundle verification / fresh claim roles; no partial-verdict or stage cache). Fields: `signals.cache_availability.{available,source,profile_observed,sample_count,existing_evidence_available,expected_hit_rate,expected_saved_ms,confidence,policy_derived,basis}`. Cold certificate plan reports `available=true`, `expected_hit_rate=0` from `engine_cache_policy` with an explicit “derived from the native engine cache policy, not from a profile sample” note (this is static engine policy data, not a fabricated measurement). |
| resource contention | **honest unavailable** | Deterministic plan excludes live host load: `available=false`, `value=null`, `deterministic_plan=true`, `live_sampled=false`, explicit reason. No live `/proc` or wall-clock data enters plan estimation; determinism is preserved (`dry-run-warm-cert.json` repeat byte-identical). |
| search-space evolution | **honest unavailable** | Native certificate checker exposes no search-space state: `available=false`, `value=null`, `engine_exposes_state=false`, explicit reason. No inferred or invented search-space metric. |
| prior obstruction pattern | **available from persisted profiles and committed failure records where real** | Persisted profile outcomes (`total`, `successes`, `failures`, `interrupted`, `resource_exhausted`, `error_counts`) merged with `research/failures` committed records whose fields literally mention a task target (`committed_failure_records`). Warm certificate fixture: `available=true`, `total=14`, `error_counts` includes `resource-exhausted-timeout=2`, `resource-exhausted-memory=2`, `resource-exhausted-cpu=1`, `interrupted=1`, `certificate-refused=2` (`dry-run-warm-cert.json`). Task `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`: `profile_available=false`, committed records `available=true`, 3 records (`residual` 2, `unsupported_semantics` 1), source `research/failures`, note that causation is not proved (`plan-task-obstruction.json`). When neither source exists: `available=false` with reason. |

`construction_method` remains from the committed coverage ledger / construction record lookup (unchanged).

## 3. `estimate_plan` / multi-phase `--dry-run` and `--plan` integration

- `ProfileStore::estimate_phase_plan` is the phase-aware plan-estimator entry point; it uses the same summation rule as `estimate_plan` (`plan_estimate_from_estimates`): each ordered phase becomes a `tekmerion.runtime-estimate/1` step built from the real recorded `phase_durations_ms` median and 10th/90th quantile bounds, scaled by the persisted profile calibration factor (clamped 0.25..4.0) and stated in `basis`. A total (`total_point_ms`, `total_lower_ms`, `total_upper_ms`) is reported only when every phase has an interval; otherwise the total is null and `note` says `total withheld: at least one step has no historical estimate`.
- `build_plan` inserts additive `multi_phase_estimate` (`tekmerion.plan-estimate/1`) for both `--dry-run` (`tekmerion.verification-plan/1`) and `--plan` (`tekmerion.execution-plan/1`). Warm certificate fixture (`dry-run-warm-cert.json`):
  - phases/stages: 9 staged entries; 5 unique ordered phases (`load_semantics`, `resolve_dependencies`, `construct_certificate`, `discharge_obligations`, `independent_verification`);
  - `multi_phase_estimate`: `available=true`, `step_count=5`, `total_point_ms=4.146`, `total_lower_ms=4.048`, `total_upper_ms=4.268`, `confidence=low`; per-phase medians `1.296 / 0.392 / 0.36 / 0.946 / 1.152` ms; shares `0.3126 / 0.0945 / 0.0868 / 0.2282 / 0.2779` (sum 1.0);
  - `estimated_duration`: whole-run empirical total `4.466` ms, `critical_path_eta` point `4.146` ms, lower `4.048`, upper `4.268`, calibration factor `1.000`; `expected_peak_memory` bytes `9779200`; `cache_benefit` hit rate `0`; `calibration` factor `1`, observations `0`, held-out evaluation present.
- Cold start (`dry-run-cold-cert.json`): `estimated_duration.available=false` with null total/remaining, `critical_path_eta.available=false` with null point and reason, `multi_phase_estimate.available=false` with `total_point_ms/lower/upper=null` and every step `point_ms=null`, `per_phase_cost.available=false`, `expected_peak_memory.available=false`, `calibration.available=false`, `prior_obstruction_pattern.available=false` with reason. No fabricated ETA or zero-filled total.
- `--dry-run` read-only: `src/bin/tekmerion.rs` now sets `suppress_artifact_writes` for `plan || dry_run` unless `--artifact-ref`. State directories after cold/warm/plan demonstrations (`state-dirs.txt`): cold/measured/unmeasured/obstruction empty; warm fixture contains only its pre-existing `profiles.json`. Bounded `--dry-run --max-output-bytes 300` also leaves the state directory empty (test §6, `t11_130_14_dry_run_writes_no_artifacts_and_uses_no_python`).
- Tests verify a dry-run with `PATH=/nonexistent` succeeds (native binary, no Python/external helper invocation).

## 4. Calibration from persisted profiles / committed evidence

Raw outputs and commands are in `research/receipts/t11_130_14-measurements/`; the derived table is `calibration-summary.md`. Commands:

```text
target/debug/tekmerion stats --state-dir /tmp/tekmerion-t11-130-14-cal-fixture --json > heldout-calibration-committed-evidence.json
target/debug/tekmerion stats --state-dir /tmp/tekmerion-t11-130-14-cal-real --json > heldout-calibration-real-runs.json
```

1. Committed-evidence fixture (`fixture-profiles-committed-evidence.json`): total/train/holdout `14/10/4`; holdout outcomes success 1, failure 1, interrupted 1, resource_exhausted 1; deterministic split (`wall_clock_used=false`, `randomness_used=false`). Duration evaluated 4, MAE `124.0477` ms, mean abs relative error `1.915`, interval coverage `0.25` (success `0.064` ms/cov 1, failure `3.771`/0, interrupted `346.18`/0, resource_exhausted `146.176`/0). Peak memory evaluated 4, MAE `2551808` bytes, relative error `0.3861`, coverage `0.5`. Resource exhaustion evaluated 4, actual 1, Brier `0.21` (`resource_exhausted` 0.36, others 0.16; mean predicted probability 0.4).
2. Real CLI runs (`real-run-profiles.json`): total/train/holdout `9/6/3`; holdout success 1, failure 0, interrupted 1, resource_exhausted 1; duration evaluated 3, MAE `134.1557` ms, relative `0.894`, coverage `0` (success `3.381`, interrupted `349.538`, resource_exhausted `49.548`); peak memory evaluated 3, MAE `118784` bytes, relative `0.0036`, coverage `0.3333`; resource exhaustion evaluated 3, actual 1, Brier `0.25`.

Both carry the explicit small-sample limitation (`<10` held-out samples; not a claim of calibrated certainty). No wall clock or randomness enters the split, ordering or metrics.

## 5. Resources, builds and tests (actual outputs)

- `free -g` (`free-g.txt`): `Mem: 125 total, 107 used, 13 free, 1 shared, 7 buff/cache, 17 available; Swap: 125 used, 125 free, 0`. The successful 6G preflight observed `available_gb=18` (`required_available_kb=18874368`, `verdict=allow`).
- Resource note: an initial full build at the then-largest permitted 5G cap returned `rustc-LLVM ERROR: out of memory` (available 17G, 3x max 5G). After available memory returned to 18G, the largest permitted 6G capped build succeeded (`build-capped-6g.txt`):

```text
tools/cap.sh --timeout 900 6G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin tekmerion
Finished `dev` profile [unoptimized] target(s) in 31.29s
cap.sh: group=1878290 rc=0 sampled_group_peak_rss_kb=3663640 max_process_vmhwm_kb=3718824 elapsed_s=31.373
```

  A later incremental rebuild under 5G also succeeded (`build-capped-5g-incremental.txt`; `Finished ... in 9.63s`, `cap.sh: group=1930372 rc=0 sampled_group_peak_rss_kb=2713424 max_process_vmhwm_kb=2712804 elapsed_s=9.671`).

- Capped required test command (`tests-required-capped-6g.txt`):

```text
tools/cap.sh --timeout 900 6G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --test t11_133_6_plan_estimator --test t11_134_11_critical_path_eta --test t11_133_9_evidence_intelligence --test t11_134_8_hardening_schema_lifecycle --test t11_130_14_estimator_signals --test t11_130_observability --test t11_134_12_agent_usability --test t11_133_4_ai_contract
```

  Actual suite results (`tests-required-capped-6g.txt`): `t11_130_14_estimator_signals` 4 passed; `t11_130_observability` 12 passed; `t11_133_4_ai_contract` 5 passed; `t11_133_6_plan_estimator` 4 passed; `t11_133_9_evidence_intelligence` 6 passed; `t11_134_11_critical_path_eta` 7 passed; `t11_134_12_agent_usability` 2 passed; `t11_134_8_hardening_schema_lifecycle` 7 passed; total **47 passed, 0 failed**; `cap.sh: group=1931175 rc=0 sampled_group_peak_rss_kb=582344 max_process_vmhwm_kb=416112 elapsed_s=56.889`.
- Library unit tests under cap:
  - `unit-estimator.txt`: `running 8 tests` / `test result: ok. 8 passed; 0 failed; ...`; `cap.sh: group=1927088 rc=0 sampled_group_peak_rss_kb=2766900 max_process_vmhwm_kb=2777056 elapsed_s=30.542`.
  - `unit-execution-plan.txt`: `running 2 tests` / `test result: ok. 2 passed; 0 failed; ...`; `cap.sh: group=1929062 rc=0 sampled_group_peak_rss_kb=6080 max_process_vmhwm_kb=6320 elapsed_s=0.525`.

## 6. New tests (`tests/t11_130_14_estimator_signals.rs`)

1. `t11_130_14_dry_run_multi_phase_estimates_signals_and_cold_start_are_honest` — warm fixture dry-run validates `tekmerion.verification-plan/1`, multi-phase phase steps/sums/shares/calibration bases, held-out outcomes including interrupted/resource-exhausted, all six signal availabilities, determinism, `check` alias, `--fields`, human rendering with no ANSI, no new files in state dir, and cold-start all-null/unavailable honesty.
2. `t11_130_14_task_construction_throughput_and_committed_failure_records` — measured task throughput matches committed `marginal-cost.json` fields (elapsed/sessions/receipt); unmeasured task is explicitly unavailable (`measured=false`); committed failure-record source is used for a task with real observation records and notes causation is not proved; plan creates no state.
3. `t11_130_14_estimate_phase_plan_sums_bounds_and_withholds_partial_totals` — phase-plan summation medians/bounds/confidence, calibration basis, partial-history total withholding, empty-plan unavailable, determinism, and backward-compatible `estimate_plan` behaviour.
4. `t11_130_14_dry_run_writes_no_artifacts_and_uses_no_python` — bounded dry-run writes no artifact without `--artifact-ref`, and dry-run succeeds with `PATH=/nonexistent` (native only).

## 7. Governance / repository checks (actual outputs)

- Schema conformance (`schema-conformance.txt`, full JSON `schema-conformance.json`): `schema_conformance: ok (50 schema(s), breaking=0, additive=0)`; JSON `{ "ok": true, "breaking_changes": 0, "additive_changes": 0, "schema_count": 50 }`.
- Port inventory (`port-inventory-check.txt`): `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516321 markdown_bytes=50998`.
- No `.py` changed (`python-files-status.txt` is 0 bytes; command `git status --porcelain -- '*.py'` printed nothing).
- Protected consultation ledger (`proof-consultations-lines.txt`): `0 research/axis-a/proof-consultations.jsonl`.
- State read-only evidence (`state-dirs.txt`): cold/measured/unmeasured/obstruction state dirs empty; fixture dir contains only pre-existing `profiles.json`.
- Blob sizes (`blob-sizes.txt`): all changed/added files (excluding `blob-sizes.txt` itself) listed and sorted; largest is `src/tools/verify.rs` at 271354 bytes; all are below 8,388,608 bytes (`ALL_BLOBS_UNDER_8MB`).
- Receipt lint before writing this receipt (`receipt-lint-before.txt`): `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`. After writing this receipt (`receipt-lint-after.txt`) is recorded in the measurements directory.

## 8. Limitations / honest gaps

- Construction throughput is available only for accepted task rows whose committed construction receipt carries a measured session footer: 5 of 279 accepted rows (`research/axis-a/marginal-cost.json`), and the elapsed value is whole-receipt harness time, not an isolated per-target incremental cost. All other tasks and all non-task verification targets return explicit `available=false` with a reason.
- Resource contention remains unavailable by design (live host load is nondeterministic and excluded from the deterministic plan); search-space evolution remains unavailable because the native checker exposes no search-space state.
- `cache_availability` is true even on cold start when it is derived from the static native engine policy (0 hit rate for single-pass/direct-read engines); the signal labels `source=engine_cache_policy` and `profile_observed=false`, and `basis`/`note` state that it is policy-derived rather than a profile measurement.
- Held-out calibration samples are small (4 and 3 held-out samples) and explicitly labelled as insufficient for calibrated-certainty claims; interrupted/resource-exhausted outcomes have low interval coverage and are reported as measured.
- The `t11_130_14` dry-run/plan output remains deterministic given inputs and persisted profiles; no timestamps or random values were added. `estimate_plan` itself is retained for profile-keyed steps; multi-phase plans use its shared summation rule through `estimate_phase_plan`.
- No commit, push, amend, branch switch or branch creation was performed; acceptance “pushed/mirrored” is left to the orchestrator.
