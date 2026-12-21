# T11.133.6 — Pre-execution plan, calibrated prediction and resource contract attribution (receipt)

- **Task:** T11.133.6 — read-only pre-execution plan (`verify <target> --plan --json`), calibrated predictive execution intelligence + held-out evaluation, resource contract/attribution.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `402f93ec` ("T11.133.4-5: add AI-native CLI contract and outcome taxonomy"). Working-tree changes only; nothing committed, pushed, switched or amended.
- **Language/authority:** native Rust only; no new dependency, no Python invoked, no network. No trusted component or verdict path was expanded (changes are in `src/tools/{estimator,execution_plan,verify,cli_contract,cli_support,cli_discovery,observability}.rs` and `src/bin/tekmerion.rs`; the verdict remains `crate::native::check` / `crate::native::lrat::check` via `refcheck`).
- **No `.py` touched:** `git status --short` contains no `.py` file. Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`) and answer text were never opened; `research/axis-a/proof-consultations.jsonl` remains 0 lines (`proof-consultations-lines.txt`).
- **Measurement directory:** `research/receipts/t11_133_6-measurements/` (all changed/added files listed in `blob-sizes.txt`; largest listed file is `src/tools/verify.rs` at 196,357 bytes, well below 8,388,608 bytes; largest measurement file is 49,819 bytes).

## 1. Files changed / added

Modified:
- `src/bin/tekmerion.rs` — `--plan` parsing for `verify`/`check`, refusal of execution-control combinations (`--detach`, `--pause-after`, `--notify`), plan-mode artifact suppression unless `--artifact-ref`.
- `src/tools/estimator.rs` — samples now record peak memory, per-phase durations and cache counters; calibration observes all completed attempts (including interrupted/resource-exhausted) while excluding paused runs; new deterministic predictors (`predict_plan`, `predict_memory`, `predict_budget_likelihood`, `predict_cache_benefit`, `predict_phase_costs`, `profile_outcomes_json`); deterministic held-out evaluator `evaluate_heldout` (`tekmerion.calibration-eval/1`).
- `src/tools/verify.rs` — extended `build_plan` with full execution-plan fields, signals, resource contract, calibration/held-out summary and schema selection (`--plan` -> `tekmerion.execution-plan/1`, `--dry-run` preserves `tekmerion.verification-plan/1`); per-stage/role/phase real elapsed attribution and resource-contract disclosure recorded into completion reports, verdict-event metrics and profile samples; plan mode wired into `verify_cli`.
- `src/tools/execution_plan.rs` (new) — resource-contract/attribution-scope builder, construction-method lookup from committed `coverage.csv`/construction records, per-phase attribution object, unit tests.
- `src/tools/mod.rs` — registers `execution_plan`.
- `src/tools/observability.rs` — `CompletionReport.resource_attribution`; human rendering for `tekmerion.execution-plan/1`; fixed `JsonRenderer`/`NdjsonRenderer::on_json_document` to write to the renderer stream so plan `--fields`/`--summary`/bounds apply (previously the trait default bypassed the contract renderer).
- `src/tools/cli_contract.rs` — accepts new plan/attribution fields for `--fields`; `--plan` in AI contract flag list and support matrix; `bound_payload_with` allows plan truncation markers without writing state artifacts unless `--artifact-ref`.
- `src/tools/cli_discovery.rs`, `src/tools/cli_support.rs` — `--plan` in help/options/commands, new plan schemas in capabilities schema inventory and stats `calibration_evaluation`.
- `schemas/tekmerion.runtime-estimate.v1.json` (additive outcome/peak-memory fields), `schemas/tekmerion.run-profile.v1.json` (additive sample fields), `schemas/tekmerion.completion-report.v1.json` (additive `resource_attribution`).

Added:
- `schemas/tekmerion.execution-plan.v1.json` (`tekmerion.execution-plan/1`)
- `schemas/tekmerion.verification-plan.v1.json` (`tekmerion.verification-plan/1`)
- `tests/t11_133_6_plan_estimator.rs` (4 integration tests)
- `research/receipts/t11_133_6_plan_estimator.md` and `research/receipts/t11_133_6-measurements/**`

No `research/rust-port-inventory.{json,md}` change was needed: `target/debug/port_inventory --check` remains green (`port-inventory-check.txt`).

## 2. Implementation summary

### 2.1 Read-only pre-execution plan (`--plan`)

- `verify <target> --plan --json` and `check <target> --plan --json` dispatch to the same read-only plan builder; no checker stage is executed, no run journal/run directory/profile write occurs, and the state directory stays untouched unless `--artifact-ref` is supplied (the bounded-output artifact store is also suppressed for plans without `--artifact-ref`).
- Emits schema `tekmerion.execution-plan/1` with: `target`/`target_kind`/digests/spec; `phases`; `dependencies {available,total,available_count,missing,stale,expensive_remaining,items}`; `estimated_duration {available,total,remaining,total_ms,remaining_ms,lower_ms,upper_ms,confidence,basis,history/outcome counts}`; `expected_peak_memory {available,bytes,confidence,basis,...}`; `new_constructions`; `existing_evidence_available`; `independent_checker_available`; `budget_exceed_likelihood {available,probability,confidence,method,configured_budgets,timeout/memory/cpu}`; `cache_benefit`; `most_expensive_remaining_dependency` (null when no dependency is missing/stale); `per_phase_cost` (derived medians/shares from recorded phase timings, otherwise explicit unavailable); `resource_contract`; `signals` (dependency graph, construction throughput, cache availability, resource contention, search-space evolution, prior obstruction pattern, construction method); `calibration` (factor/observations/outcome counts/held-out evaluation); existing `estimator`/`budgets`/`cache`.
- Cold start returns `available=false`, `null` values and reasons; no fixed percentages or invented ETAs. `--dry-run` still emits `tekmerion.verification-plan/1` with the same additive fields. `--format json`, `--json`, `--summary`, `--fields`, `--max-output-bytes`, `--output` work on plans.
- Refusals: non-verify commands refuse `--plan` as unknown option (`invalid-input`, exit 2); `verify/check --plan` refuses `--detach`, `--pause-after`, `--notify` (`unsupported`, exit 5); `--jobs > 1` / `--max-attempts > 1` keep their existing `unsupported` refusals; unknown/invalid targets fail with existing structured errors and still create no state.

### 2.2 Calibrated predictive execution intelligence

- Estimator now records `peak_memory_bytes`, per-phase elapsed times, cache hits/misses and outcome classes; calibration observes paused-excluded attempts including failures, interruptions and resource exhaustion. Predictions are empirical/deterministic: duration interval prefers successful samples with all-historical fallback, peak memory uses recorded peak samples, budget exceed likelihood is the per-budget empirical exceed/timed-out frequency (combined as independent union), cache benefit uses profile cache observations or the documented engine cache policy (0 for single-pass/direct-read engines), phase costs use measured phase medians/shares.
- Signals are honest: dependency graph nodes/edges come from detected dependencies and claim chain length, while critical-path durations, construction throughput, live host contention and search-space evolution are `available=false` with reasons; prior obstruction pattern comes from profile error counts; construction method for tasks comes from committed `coverage.csv`/construction records.
- Held-out evaluation (`evaluate_heldout`, exposed in `stats.calibration_evaluation` and plan `calibration.heldout_evaluation`): deterministic ordering + every-third holdout (plus last of two-sample profiles), trains on the remainder including failed/interrupted/resource-exhausted samples, reports duration MAE/relative error/interval coverage by outcome, peak-memory error, resource-exhaustion Brier score and exact sample counts/limitations. No wall-clock or randomness in the split/metrics.

**Calibration/holdout measurements (from `cli-stats-calibration-synthetic.json`):**

| Split / outcome | Samples |
|---|---:|
| total / train / holdout | 9 / 6 / 3 |
| total outcomes (success / failure / interrupted / resource_exhausted) | 6 / 1 / 1 / 1 |
| holdout outcomes (failure / interrupted / resource_exhausted) | 1 / 1 / 1 |
| duration evaluated / MAE ms / mean abs rel error / interval coverage | 3 / 2.5 / 0.0236 / 0.6667 |
| duration by outcome (failure / interrupted / resource_exhausted) MAE ms | 1.5 / 4.5 / 1.5 |
| peak memory evaluated / MAE bytes / mean abs rel error | 3 / 2500 / 0.0006 |
| resource exhaustion evaluated / actual / Brier score | 3 / 1 / 0.3333 |

The synthetic profile is bounded and deterministic (9 samples) and the output note states: `held-out sample count is 3 (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty`. The real-run profile history (`cli-stats-calibration.json`, 5 samples: 3 success, 2 resource-exhausted) reports `holdout_samples=1` (success), duration MAE 28.383 ms / relative 0.8996, interval coverage 0, peak-memory MAE 985088 bytes, Brier 0.25, with the same `<10` limitation note. No calibrated-certainty claim is made.

### 2.3 Resource contracts, attribution and structured exhaustion

- Plan `resource_contract` declares `timeout_ms`/`timeout`, `memory_limit_bytes`/`memory_limit`, `cpu_limit_ms`, `jobs=1` (plus requested), `max_attempts=1` (plus requested), failure outcome `resource-exhausted`, exit code 8, recoverability, mechanism (cooperative `/proc` monitoring, no `RLIMIT_AS`), attribution scope (`includes_worker_thread=true`, `includes_subprocesses=false`, empty `external_backends`, process wall/RSS/CPU accounting, limitations) and enforcement flags.
- Completion reports and verdict-event metrics now include `resource_attribution` (`tekmerion.resource-attribution/1`) with per-phase attribution only from real measured stage/role/phase elapsed times (task/bundle/claim stages now measure real elapsed); unavailable per-phase/construction-method is explicit null with reason. Resource exhaustion produces the existing structured `verdict=resource-exhausted`, `outcome_class=RESOURCE_EXHAUSTED`, budget flags and exit code 8 with recoverable next actions; the resulting sample is recorded in profiles and feeds subsequent plans.

### 2.4 Support / deferred matrix

| Capability | Status | Notes |
|---|---|---|
| `verify`/`check --plan` | supported | read-only; `tekmerion.execution-plan/1`; `check` emits identical plan to `verify` |
| `--dry-run` plan | supported | preserves `tekmerion.verification-plan/1`, additive fields |
| `--format json`, `--json`, `--summary`, `--fields`, `--max-output-bytes`, `--output` on plan | supported | plan truncation marker does not write state artifacts unless `--artifact-ref` |
| `--plan` on other commands | refused | unknown option `invalid-input` exit 2 |
| `--plan --detach/--pause-after/--notify` | refused | `unsupported` exit 5 |
| `--jobs 1`, `--max-attempts 1` | supported/declared | >1 refused `unsupported` exit 5 |
| `--timeout`, `--memory-limit`, `--cpu-limit` | supported/declared | cooperative monitoring; existing enforcement unchanged |
| success/interrupted/resource-exhausted profile learning | supported | paused excluded from calibration; outcomes counted |
| dependency-graph/critical-path durations | partial/honest | dependency nodes/edges real; per-dependency duration history unavailable |
| construction throughput | deferred/honest | no committed per-target throughput data; `available=false` |
| live resource contention in plan | deferred/honest | omitted to keep plan deterministic given inputs/profiles; `available=false` |
| search-space evolution | deferred/honest | native checker exposes no search-space state; `available=false` |
| subprocess/external-backend attribution | honest scope | native verification is in-process; no external backend/subprocess exists; scope says so |

## 3. Resources, builds and tests (actual outputs)

`free -g` before measurements (`free-g.txt`):

```
              total        used        free      shared  buff/cache   available
Mem:            125          97          19           0          10          27
Swap:            125         125           0
```

Capped build (`cargo-build.txt`):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin tekmerion
...
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.12s
cap.sh: group=1788761 rc=0 sampled_group_peak_rss_kb=2521100 max_process_vmhwm_kb=2822068 elapsed_s=6.152
```

Required combined capped test command (`cargo-test.txt`):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_133_6_plan_estimator --test t11_133_4_ai_contract --test t11_133_1_cli_discovery
cap.sh: preflight memory available_gb=28 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
running 8 tests (t11_133_1_cli_discovery) ... test result: ok. 8 passed; 0 failed
running 5 tests (t11_133_4_ai_contract) ... test result: ok. 5 passed; 0 failed
running 4 tests (t11_133_6_plan_estimator) ... test result: ok. 4 passed; 0 failed
cap.sh: group=1789489 rc=0 sampled_group_peak_rss_kb=7429048 max_process_vmhwm_kb=392320 elapsed_s=13.361
```

Unit tests under cap:
- `unit-estimator.txt`: `running 8 tests ... test result: ok. 8 passed; 0 failed ...`; `cap.sh: group=1788046 rc=0 sampled_group_peak_rss_kb=2670968 max_process_vmhwm_kb=2781468 elapsed_s=4.827`.
- `unit-execution-plan.txt`: `running 2 tests ... test result: ok. 2 passed; 0 failed ...`; `cap.sh: group=1803319 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.028`.

Existing `t11_130_observability` (`cargo-test-t11_130.txt`):

```
running 12 tests
...
test t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats ... FAILED
test result: FAILED. 11 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.94s
cap.sh: group=1801860 rc=101 sampled_group_peak_rss_kb=76828 max_process_vmhwm_kb=34000 elapsed_s=1.186
```

The single failure is the pre-existing host-memory doctor assertion (`tests/t11_130_observability.rs:1504`: `left: 1, right: 0`) on this host (available memory 27 GiB < 3×16G gate); doctor thresholds, decisions and existing tests were not modified.

## 4. CLI demonstrations (actual saved outputs)

All under `research/receipts/t11_133_6-measurements/`:
- `cli-plan-cert-cold.json`: cold-state `--plan --json`; `estimated_duration.available=false`, `total=null`, `remaining=null`, `confidence="unavailable"`, `expected_peak_memory.available=false`, `budget_exceed_likelihood.available=false`, `most_expensive_remaining_dependency=null`, `new_constructions=0`; state dir remains empty. Validated in tests against `schemas/tekmerion.execution-plan.v1.json`.
- `cli-dry-run-cert.json`: `--dry-run` still emits `tekmerion.verification-plan/1`, deterministic.
- `cli-plan-cert-warm.json`: real profile history (5 samples: 3 success, 2 resource-exhausted timeout/memory) with `--timeout 5ms --memory-limit 1073741824`: `estimated_duration.available=true, total=4.343, remaining=4.343, confidence="learning"`; `expected_peak_memory.available=true, bytes=8165376`; `budget_exceed_likelihood.available=true, probability=0.52` (timeout 0.4, memory 0.2); per-phase medians derived (`load_semantics` 1.218 ms share 0.3015, etc.); `resource_contract` declares timeout/memory/jobs=1/max_attempts=1 and the in-process attribution scope.
- `cli-plan-fields.json` (`--fields target,estimated_duration,expected_peak_memory,resource_contract`), `cli-plan-summary.json` (`--summary`), `cli-plan-bounded.json` (300-byte bound yields valid `tekmerion.truncated-output/1` marker with `artifact_ref:null` and no state write).
- `cli-refuse-search-plan.json` (`search --plan` -> `invalid-input`, exit 2), `cli-refuse-plan-detach.json` (`unsupported`, exit 5), `cli-refuse-plan-jobs2.json` (`unsupported-jobs`, exit 5).
- `cli-resource-exhausted-timeout.json` (exit 8, `verdict=resource-exhausted`, `outcome_class=RESOURCE_EXHAUSTED`, `budget.time_exceeded=true`, `timeout_ms=5`, structured `verdict_reason.code=resource-exhausted-timeout`, `resource_attribution` scope present) and `cli-resource-exhausted-memory.json` (exit 8, `memory_exceeded=true`, `resource-exhausted-memory`).
- `cli-stats-calibration.json` (real state-dir history) and `cli-stats-calibration-synthetic.json` (bounded deterministic 9-sample profile with success/failure/interrupted/resource-exhausted holdout; metrics above).

## 5. Governance tools (actual, saved)

- `target/debug/port_inventory --check` (`port-inventory-check.txt`): `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=486788 markdown_bytes=50975`.
- `target/debug/python_runtime_gate --root . --list-exceptions` (`python-runtime-gate.txt`): `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16`.
- `target/debug/receipt_lint` (`tool-receipt-lint.txt`): `receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`.

## 6. Blob sizes and honest limits

- `blob-sizes.txt` lists every changed/added source, schema, test, receipt and measurement file sorted by size; largest is 196,357 bytes (`src/tools/verify.rs`) and largest measurement file is 49,819 bytes (`cargo-test.txt`), far below 8,388,608 bytes. All measurement/demo state lived under `/tmp`, not in the repository; no `.bench/` artifact was committed.
- Held-out calibration samples are small (3 held-out samples in the bounded synthetic report; 1 in the real local run) and explicitly labelled as insufficient for a calibrated-certainty claim.
- Phase costs, peak memory, budget likelihood and cache benefit are only meaningful relative to the bounded local profile history; unavailable signals remain explicit `available=false`/`null` with reasons.
- `--plan` does not execute verification and never emits a verdict; `--dry-run` compatibility is preserved.
- No commit, push, branch switch or amend was performed; changes remain uncommitted for the orchestrator.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
