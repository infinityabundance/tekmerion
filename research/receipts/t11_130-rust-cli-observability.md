# T11.130 — Rust CLI experience and execution observability (receipt)

- **Task:** T11.130.1–T11.130.12 (P0/P1) — CLI experience and execution observability.
- **Language:** native Rust only. No new Python, no Python runtime dependency, and no Python tool is invoked. The only added dependency is `libc = "0.2"`, already present in `Cargo.lock` (0.2.191) and the offline registry cache; `cargo build --offline` verified it. `sha2` remains the only other dependency.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `5e489159`. Working-tree changes only; orchestrator handles git publishing.
- **Measurement directory:** `research/receipts/t11_130-measurements/` (136 files, 860 KiB total; largest file 204,105 bytes; no file exceeds 8,388,608 bytes).
- **Primary new binary:** `target/debug/tekmerion` (source `src/bin/tekmerion.rs`).
- **No TCB expansion:** observability/rendering lives in `src/tools/{execution_event,observability,estimator,claim,coverage,failure_explain,doctor,cli_config,cli_support,proc,schema_validate,verify}.rs`, documented **not on the verdict path**. The certificate verdict remains `crate::native::check` / `crate::native::lrat::check` reached through `refcheck::diagnose_with_control` (same acceptance logic as `refcheck::diagnose`, which now calls it with a no-op observer).

## 1. Files added / changed

Modified:
- `Cargo.toml` — added cached `libc = "0.2"` for SIGINT/SIGTERM handling, terminal width ioctl and process-group control.
- `Cargo.lock` — `libc` added to the `tekmerion` dependency list (version 0.2.191 already locked).
- `src/tools/mod.rs` — module wiring for the new tooling modules.
- `src/tools/refcheck.rs` — added `diagnose_with_control` (live per-stage observer + consistent-boundary cancellation) while `diagnose` delegates to it with `|_| true`; existing stage behavior unchanged (`tests/refcheck.rs` 5/5, `tests/checker_layers.rs` 7/7 pass).

Added source:
- `src/bin/tekmerion.rs` — renderer-independent CLI command surface.
- `src/tools/execution_event.rs` — typed versioned execution events, NDJSON journal, bounded queue, run metadata/store.
- `src/tools/observability.rs` — verdict semantics, structured errors, telemetry, completion reports, renderers, adaptive refresh limiter, deterministic replay.
- `src/tools/estimator.rs` — persisted local execution profiles, confidence labels, uncertainty intervals, calibration.
- `src/tools/claim.rs` — native Rust claim assessment (ported documented semantics; explicit blockers for unported authority kinds).
- `src/tools/coverage.rs` — real coverage CSV/JSON parsing, dashboard, filters, leverage/portfolio, dependency exploration, self-contained HTML export.
- `src/tools/failure_explain.rs` — native `explain` and searchable diagnostics over committed `research/failures`.
- `src/tools/doctor.rs` — python-free repo/toolchain/schema/data/state-dir/env checks.
- `src/tools/cli_config.rs` — project-local JSON config and named profiles.
- `src/tools/cli_support.rs` — capabilities discovery, shell completion, historical stats, overhead benchmark, HTML report helper.
- `src/tools/proc.rs` — `/proc/self/status`, `/proc/self/stat`, `/proc/meminfo`, signal handlers, 10 Hz-capped resource sampler, terminal width/TTY/CI helpers.
- `src/tools/schema_validate.rs` — minimal JSON Schema (2020-12 subset) validator for schema checks/tests.
- `src/tools/verify.rs` — verification orchestration, worker-thread monitor, budgets/signals/pause/journal/resume/replay/compare.

Added schemas:
- `schemas/tekmerion.execution-event.v1.json` (`tekmerion.execution-event/1`)
- `schemas/tekmerion.completion-report.v1.json` (`tekmerion.completion-report/1`)
- `schemas/tekmerion.runtime-estimate.v1.json` (`tekmerion.runtime-estimate/1`)
- `schemas/tekmerion.run-profile.v1.json` (`tekmerion.run-profile/1`, for `tekmerion.run-profiles/1`)
- `schemas/tekmerion.config.v1.json` (`tekmerion.config/1`)
- `schemas/tekmerion.coverage-dashboard.v1.json` (`tekmerion.coverage-dashboard/1`)
- `schemas/tekmerion.doctor.v1.json` (`tekmerion.doctor/1`)

Added tests:
- `tests/t11_130_observability.rs` — 12 integration tests (see §3).

## 2. Resource record and builds

`free -g` immediately before the final builds/runs (`research/receipts/t11_130-measurements/free-g.txt`):

```
              total        used        free      shared  buff/cache   available
Mem:            125          59          58           0           8          66
Swap:           125          98          27
```

Build command and verbatim output (`cli`/`cargo-build.txt`):

```
$ tools/cap.sh --timeout 600 4G -- env CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --bin tekmerion
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
cap.sh: group=1614617 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
rc=0
```

Release measurement build (`research/receipts/t11_130-measurements/cargo-build-release.txt`):

```
$ tools/cap.sh --timeout 600 8G -- env CARGO_PROFILE_RELEASE_DEBUG=0 cargo build --offline --release --bin tekmerion
   Compiling libc v0.2.191
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 1m 23s
cap.sh: group=1616407 rc=0 sampled_group_peak_rss_kb=2457692 max_process_vmhwm_kb=2522056 elapsed_s=83.269
rc=0
```

All cargo commands ran offline under `tools/cap.sh` with the low-memory test profile; no parallel heavy process was run.

## 3. Tests (actual commands and outputs)

### 3.1 New unit tests (`research/receipts/t11_130-measurements/unit-tests.txt`)

Command:

```
tools/cap.sh --timeout 900 4G -- sh -c 'for f in execution_event:: schema_validate:: estimator:: observability:: claim:: coverage:: failure_explain:: cli_config:: cli_support:: proc::; do cargo test --offline --lib "$f"; done'
```

Summary (`overall_rc=0`):
- `execution_event::` — 4 passed (round-trip/canonical event, schema validation against `schemas/tekmerion.execution-event.v1.json`, bounded queue drop accounting, run store/journal).
- `schema_validate::` — 1 passed.
- `estimator::` — 6 passed (cold `unavailable` with null bounds, confidence progression learning/low/high, indeterminate high spread, calibration moves prior toward observed scale, bounded history + success/error counts, plan total requires all steps).
- `observability::` — 6 passed (verdict/exit mapping never maps rejection to disproof, 12 Hz refresh limiter, renderer error/panic containment, non-interactive quiet/stream separation, interactive refresh capped + Drop restores newline, deterministic replay/order corruption).
- `claim::` — 5 passed (established/stale, prose cannot establish + typed unsupported capability, sibling transfer without kernel verdict is `transferred` only, refusal ⇒ REFUTED, embedded path escape refused).
- `coverage::` — 4 passed (CSV parser, 279/898 baseline match, x86+accepted = 151 rows, HTML escape/no http(s)).
- `failure_explain::` — 2 passed (real diagnosis content-address integrity, unknown not-found; diagnostics search).
- `cli_config::` — 1 passed.
- `cli_support::` — 3 passed (capabilities validate against existing `tekmerion.capabilities-result.v1.json`, completion scripts for bash/zsh/fish, benchmark reports real measurements).
- `proc::` — 4 passed (self memory readable, CPU time readable, terminal width clamp, signal flag set/clear).

### 3.2 New integration tests (`research/receipts/t11_130-measurements/integration-tests.txt`)

```
$ tools/cap.sh --timeout 900 4G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_130_observability
running 12 tests
... all 12 ok ...
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.94s
rc=0
```

Coverage of acceptance criteria in these tests:
- `t11_130_2_event_stream_schema_and_stream_separation`: NDJSON events validate against execution-event schema, sequence is 0..n-1, live_heap null, same run/correlation id; JSON stdout is exactly one canonical report; diagnostics stay on stderr; `--quiet` empties stderr.
- `t11_130_7_explicit_verdicts_and_rejection_is_not_disproof`: verified ⇒ exit 0, `mathematical_disproof=false`, 9/9 checker stages; truncated certificate ⇒ exit 6 inconclusive `failure_kind=certificate-rejected`, message contains "not a mathematical disproof"; unknown task ⇒ exit 3 structured error; typo option "did you mean `--format`" exit 2; unknown command exit 4 "did you mean `verify`".
- `t11_130_9_claim_and_task_targets_are_native`: real `variant-a-generalises` claim ⇒ inconclusive claim-unresolved, native checker authority says "no Python invoked"; `x86-bignum-madd-checked` claim ⇒ stale-evidence; real task ⇒ verified recorded-ledger summary.
- `t11_130_6_pause_resume_replay_and_safe_restart`: pause after `parse` ⇒ pause document exit 0; resume same run ⇒ verified; replay deterministic and matches result; claim pause after role + resume ⇒ cache hits 1 / misses 1; `runs compare` schema/differences; changed input digest after pause ⇒ new run id (safe restart).
- `t11_130_6_budgets_stall_signal_and_detach`: timeout exit 8 `resource-exhausted` `time_exceeded`; memory preflight exit 8 `memory_exceeded` + mechanism says no RLIMIT_AS; CPU preflight exit 8 `cpu_exceeded`; stall events observed (≥1) while verdict stays verified; SIGINT exit 7 interrupted, replay matches, non-TTY stderr has no clear-line escape; detach returns `tekmerion.detach/1` with pid/process group and reattach via `runs inspect` shows completed verified.
- `t11_130_10_11_renderer_failure_and_instrumentation_do_not_change_verdict`: silent vs failing renderer vs panicking renderer produce identical semantic projection (verdict, exit_code, reason, obligations, checker, certificate integrity minus wall timings, cache reuse); all verified and accepted, matching uninstrumented `refcheck::diagnose`.
- `t11_130_5_11_telemetry_is_authoritative_bounded_and_journal_is_clean`: unavailable metrics explicit null + reasons; obligations 9; queue capacity 256/dropped 0; journal event count equals telemetry; all journal events validate against execution-event schema; run dir contains only `events.ndjson`, `meta.json`, `result.json`; profile store validates against run-profile schema.
- `t11_130_4_11_ci_no_color_ascii_and_refresh_cap`: CI+NO_COLOR+ASCII human output has `[ok] verdict: verified`, no ANSI or braille spinner, stderr lines end cleanly; limiter caps at 12 Hz and clamps requested 100 Hz to 12 Hz.
- `t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats`: coverage schema + 898/279/619 baseline consistent; x86+accepted 151; unsupported facet exit 5; watch 2 ticks with ≥84 ms interval; HTML export contains rows and no http(s); explain known/unknown; doctor exit 0 schema valid, python_invoked false; capabilities validates existing schema and all 7 schemas present/matched; completion for 3 shells; stats parses.
- `t11_130_3_profiles_estimator_and_calibration_cli`: cold run unavailable/null bounds; second run learning with sample_count 1 and real bounds; `--cache-explain` diagnostic; dry-run plan creates no run.
- `t11_130_4_config_profile_and_env_diagnostics`: profile config selects format/quiet/timeout/state_dir; `config show` reports environment.
- `t11_130_11_overhead_benchmark_reports_real_numbers`: actual measured numbers and overhead computation consistent with `meets_target`.

### 3.3 Existing relevant tests (`research/receipts/t11_130-measurements/existing-tests.txt`)

```
$ cargo test --offline --test refcheck          -> 5 passed; 0 failed
$ cargo test --offline --test checker_layers    -> 7 passed; 0 failed
$ cargo test --offline --lib json::             -> 6 passed; 0 failed
$ cargo test --offline --lib sha256::           -> 3 passed; 0 failed
overall_rc=0
```

## 4. CLI demonstrations (actual transcripts saved under `research/receipts/t11_130-measurements/`)

All commands below were run with `./target/debug/tekmerion`; exit codes are stored in adjacent `.rc.txt` files. Exact stdout/stderr documents are saved; representative actual values follow.

### 4.1 `verify` on certificate/task/claim

- `verify tests/fixtures/native/add_comm_8.cert --state-dir .bench/t11_130/final/state --format json` (`cli-verify-cert.json`, rc=0):
  - `verdict=verified`, `exit_code=0`, `mathematical_disproof=false`, checker `accepted`, obligations `required=9 discharged=9 unresolved=0` (`unit=checker-stage`), duration `4.53 ms`, peak memory `6356992 bytes`, `receipt_hash=0ed7ee5f5de99d957509a5401cae1e8930c991c3014fb61d6ea44bb02e30a92f`, journal sha256 `af753ab58faa04e0768e30177c3053857b0ebc2862d52e13dcdd3a134dd485f0`.
  - stdout is 1 line (the JSON report); stderr is 1 diagnostic line (`{"level":"info","message":"run_id=..."}`), confirming strict separation.
- Same target `--format ndjson --quiet` (`cli-verify-cert.ndjson`, rc=0): 13 lines = 12 execution events + 1 completion report (all events validate against `schemas/tekmerion.execution-event.v1.json`). First event: `schema=tekmerion.execution-event/1`, `event=run.started`, `sequence=0`, `phase=load_semantics`, `resources.live_heap_bytes=null`, `resources.rss_bytes=5971968`, `sample_age_ms=0`.
- Same target `CI=1 NO_COLOR=1 --format human --ascii` (`cli-verify-human-ascii.txt`, rc=0): starts with `[ok] verdict: verified`; no ANSI escapes; no braille spinner; clean stderr lines.
- Task `verify arm.bignum_add.BIGNUM_ADD_CORRECT --format json` (`cli-verify-task.json`, rc=0): `verdict=verified`, reason `recorded_official_acceptance`, checker name `recorded-coverage-ledger (not re-executed)` with explicit note that the native checker was not re-executed. Journal phase events carry artifact binding/evidence/claims metadata.
- Claim `verify research/assessments/claims/variant-a-generalises.claim.json --format json` (`cli-verify-claim-variant.json`, rc=6): `verdict=inconclusive`, `verdict_reason.code=claim-unresolved`, obligations `1/2 required-role` discharged, checker `native-claim-assessment (rust)` verdict `unresolved`, residual includes `MissingEvidence` (`no-checked-verdict` for object `5270f8bd…`) and `MissingMechanism` (`validated transitions: transferred`). No Python invoked.
- Claim `verify research/assessments/claims/x86-bignum-madd-checked.claim.json --format json` (`cli-verify-claim-stale.json`, rc=6): `verdict=inconclusive`, `verdict_reason.code=stale-evidence`, `0/2` roles validated (construction record digest changed from the recorded sha; evidence is stale).
- Dry-run `verify tests/fixtures/native/sub_add_64.cert --dry-run --format json` (`cli-verify-dry-run.json`, rc=0): `schema=tekmerion.verification-plan/1`, `dry_run=true`, 9 phase entries, 1 dependency, estimator `low` from 3 prior samples, budget mechanism documents no RLIMIT_AS; no run directory created.
- Cache explain (`cli-verify-cache-explain.json/.stderr.txt`, rc=0): stderr line `cache explanation: profile verify/certificate has 3 sample(s), 3 success(es), 0 failure(s), calibration factor 0.955 (2 observation(s)); resumed roles cached: 0`.

### 4.2 `runs`, `explain`, `capabilities`, `doctor`

- `runs list` (`cli-runs-list.json`, rc=0): 6 runs at the time of capture.
- `runs inspect run-1797781172229-e5a429a1d2ed --format json` (`cli-runs-inspect.json`, rc=0): `meta.status=completed`, `result.verdict=verified`, `replay_matches_result.match=true` (`checks: reason_code=true, telemetry=true, verdict=true`), 12 events.
- `runs replay <id> --format json` (`cli-runs-replay.json`, rc=0): `comparison.match=true`, 12 events.
- `runs compare <a> <b> --format json` (`cli-runs-compare.json`, rc=0): schema `tekmerion.run-compare/1`, reports per-run metadata plus `same_verdict` and field-level `differences`.
- `explain 0180002735f9 --format json` (`cli-explain-known.json`, rc=0): real diagnosis `0180002735f902a6858dd80d36d22a5d5a0420f2fd2e0fa4255946b24e059dcd`, content-address integrity `true`, 1 related diagnosis, 2 related links, 2 explicit unavailable notes. Unknown id (`cli-explain-unknown.json`, rc=3): structured `not-found` error with recovery.
- `capabilities --format json` (`cli-capabilities.json`, rc=0): validates against the existing `schemas/tekmerion.capabilities-result.v1.json`; 12 operations, 7 schemas all `present=true` and `matches_canonical=true`, `trust_boundary.python_runtime=false`.
- `doctor --format json` (`cli-doctor.json`, rc=0): 15 checks, `ok=15 warn=0 fail=0 exit_code=0`, `python_invoked=false`; schema check reports 7 schemas present and `sample_event_valid=true`.

### 4.3 Coverage dashboard/analytics

- `coverage --format json` (`cli-coverage.json`, rc=0): `total=898`, `accepted=279`, `unsupported=619`, `baseline_matches_current=true`; top leverage heuristic `bound_derivation` (score `47.238889`, direct blocked `614`, estimated cost `3`), top shared blocker `bound_derivation`; largest portfolio budget 24 unlocks 126 obligations with 8 selected items; `facets_unavailable` lists `obstruction_class`, `proof_method`, `certificate_status` with reasons.
- `coverage --arch x86 --status official_accepted --format json` (`cli-coverage-filtered.json`, rc=0): `matched=151` (all x86, all official_accepted).
- `coverage --obstruction-class x --format json` (`cli-coverage-unsupported-facet.json`, rc=5): structured `unsupported` error naming the unavailable facet and the available filters.
- `coverage --deps bound_derivation --format json` (`cli-coverage-deps.json`, rc=0): node found, prerequisite closure `["arithmetic_recognition","semantic_decoding"]`, 4 touching edges.
- `coverage --watch --watch-iterations 2 --watch-interval-ms 84 --no-leverage --format json` (`cli-coverage-watch.ndjson`, rc=0): exactly 2 JSON ticks; elapsed ≥84 ms (interval clamped to ≥84 ms, i.e. ≤12 Hz).
- `coverage --html .bench/t11_130/final/coverage.html` (`cli-coverage-html.bytes.txt`, rc=0): self-contained HTML 169,080 bytes, sha256 `ce191c55588eb5a75118e7da4d12e76350b963c3c3d5c86cfa341ed6eafd1111`, embeds matched rows with client-side filter, no external http(s) resources; source JSON saved as `cli-coverage-html-source.json`.
- `diagnostics --search resource_exhaustion --format json` (`cli-diagnostics.json`, rc=0): 1 match (the real diagnosis id).
- `deps arm.bignum_add.BIGNUM_ADD_CORRECT --format json` and `deps bound_derivation --format json` (`cli-deps-*`, rc=0): real task summary and capability dependency closure.
- `stats --state-dir .bench/t11_130/final/state --format json` (`cli-stats.json`, rc=0): 7 runs, 7 with result, by_target_kind certificate=4/claim=2/task=1, by_verdict verified=5/inconclusive=2, 7 profile samples across 3 profiles.
- `completion bash|zsh|fish` (`cli-completion-*.txt`, rc=0 for all three).

### 4.4 Config/profile, typo suggestions, pause/resume, budgets, signals, detach

- Temp config `.tekmerion`-format file (`cli-config-show.json`, rc=0): selected profile `q` has `format=json quiet=true state_dir=.bench/t11_130/final/config-state`; `environment` shows recognized vars; running verify with that `--config` (`cli-config-profile-verify.json`, rc=0) produced one JSON report with 0 bytes on stderr.
- Typo suggestions: `verify ... --formt json` ⇒ exit 2, stderr `recovery: did you mean \`--format\`? ...`; `verfy` ⇒ exit 4, `recovery: did you mean \`verify\`? ...` (`cli-typo-*`).
- Pause/resume (`cli-pause.json` rc=0, `cli-resume.json` rc=6, `cli-resumed-inspect.json`): pause document `tekmerion.run-pause/1` status `paused`; resume reuses 1 validated role (`hits=1, misses=1, hit_rate=0.5`), rechecks 1, result inconclusive claim-unresolved (same as fresh run), replay matches.
- Budgets:
  - `--timeout 30ms` with injected stage delay 150 ms (`cli-timeout.json`, rc=8): `verdict=resource-exhausted`, `reason=resource-exhausted-timeout`, `budget.time_exceeded=true`, `elapsed_ms=150.61`, `mathematical_disproof=false`.
  - `--memory-limit 1K` (`cli-memory.json`, rc=8): `verdict=resource-exhausted`, `reason=resource-exhausted-memory`, `memory_exceeded=true`, mechanism contains "no RLIMIT_AS".
  - `--cpu-limit 0ms` (`cli-cpu.json`, rc=8): `verdict=resource-exhausted`, `reason=resource-exhausted-cpu`, `cpu_exceeded=true`, `cpu_time_ms=0`.
  - `--stall-ms 15` with delay 40 ms (`cli-stall.json` rc=0, `cli-stall-inspect.json`): verdict remains `verified`, 9 stall diagnostics recorded, replay matches.
  - SIGINT during delayed run (`cli-interrupt.json` rc=7, `cli-interrupt-inspect.json`): `verdict=interrupted`, `mathematical_disproof=false`, elapsed `350.614 ms`, replay matches; non-TTY stderr has no clear-line control sequence and ends with a newline.
  - `--detach` (`cli-detach.json` rc=0): `tekmerion.detach/1` with `run_id`, `pid`, `process_group`; child runs with stdout/stderr redirected to detached log; `runs inspect` later shows `status=completed`, `verdict=verified`, replay matches. `runs stop` sends SIGTERM to the recorded process group/pid.
- `--notify` is implemented (local `notifications.log` record plus bell only on an interactive TTY), covered by code path; tests do not exercise a TTY bell.

## 5. Overhead benchmark (actual, honest result)

Command:

```
$ ./target/debug/tekmerion bench --iterations 20 --state-dir .bench/t11_130/final/s9 --format json
$ ./target/release/tekmerion bench --iterations 20 --state-dir .bench/t11_130/final/s9 --format json
```

Workload: `refcheck::diagnose` over `tests/fixtures/native/sub_add_64.cert` (231,932 bytes, sha256 `cd107618ddc32644c074f23ed7cfd1d0eba28ef2c348a45f63ca5519cad136c5`, 9 native stages: read, parse, digests, cnf, encoding, lrat_grammar, lrat_accept, root, result). Instrumentation measured: execution-event construction + canonical NDJSON encode + append to `events.ndjson` + `/proc/self/status` sampling capped at 10 Hz per stage. Single-threaded, no estimated numbers.

Debug binary (`cli-benchmark.json`):
- uninstrumented mean `30.443 ms`, median `30.351 ms`, min `30.232 ms`, max `30.954 ms`; instrumented mean `30.820 ms`, median `30.713 ms`, min `30.543 ms`, max `31.347 ms`; overhead mean **`1.239%`**, median **`1.194%`**, `meets_target=false`.
Release binary (`cli-benchmark-release.json`):
- uninstrumented mean `3.482 ms`, median `3.474 ms`, min `3.445 ms`, max `3.552 ms`; instrumented mean `3.562 ms`, median `3.558 ms`, min `3.514 ms`, max `3.686 ms`; overhead mean **`2.294%`**, median **`2.438%`**, `meets_target=false`.

Honest assessment: the **<1% target is not reliably met** on the only committed certificate fixtures, which complete in ~30 ms in debug and ~3.5 ms in release. Absolute instrumentation cost is small and fixed per run (~0.38 ms debug, ~0.08 ms release for 9 events + one capped `/proc` sample); the relative percentage is dominated by the short workload. Earlier debug runs varied between 0.201% and 1.279% mean due to host timing noise; the final saved 20-iteration measurements are reported above without selection. Blocker/next step: no larger committed valid certificate exists in the repository to amortise per-stage instrumentation; a release-mode workload >~8 ms would be needed for <1% with ~0.08 ms fixed cost, or event encoding could avoid per-event `BTreeMap` allocation. This is recorded as an honest measurement blocker, not a fabricated pass.

## 6. Schema inventory and validation

`research/receipts/t11_130-measurements/schema-validation.txt` records:
- `doctor` schema check: all 7 schemas present, `execution_event_schema_id=tekmerion.execution-event/1`, `sample_event_valid=true`, `missing=[]`.
- `capabilities` schema check: all 7 schemas `present=true`, `matches_canonical=true` (canonical `$id` matches expected id).
- Unit test `tools::execution_event::tests::event_validates_against_checked_in_schema` passes; integration test validates every emitted NDJSON event and completion report against the checked-in schemas; `capabilities` validates against the pre-existing `schemas/tekmerion.capabilities-result.v1.json`.

## 7. Item-by-item T11.130 status

### T11.130.1 (P0) Live execution interface bound to real engine events — **implemented**
- Events come only from actual `refcheck::diagnose_with_control` stage results, claim-role validation results, task data-source reads, and real `/proc/self/status` samples. Phases include `load_semantics`, `resolve_dependencies`, `construct_certificate`, `discharge_obligations`, `independent_verification`, `commit_evidence`, plus lifecycle `finalize`/`replay`/`resume`.
- Human interactive TTY renderer shows an understated braille spinner, real elapsed/progress, ETA/uncertainty from profiles, RSS/sparkline from real samples, and completion transition. Non-TTY/CI prints one clean line per event.
- `live_heap_bytes` is explicit `null` with a note that OCaml live heap is not applicable to the Rust CLI; real `VmRSS`, `VmHWM`, `VmSize` and sample age are reported.
- Evidence: event stream (`cli-verify-cert.ndjson`), human transcript, integration test `t11_130_2…`; no artificial progress bars or fabricated percentages.

### T11.130.2 (P0) Versioned typed execution event protocol — **implemented**
- `schemas/tekmerion.execution-event.v1.json` with `schema_version=1`, `event`, `run_id`, `correlation_id`, `sequence`, `phase`, `obligation_id`, `target`, `elapsed_ms`, `progress{completed,total,unit,source}`, `eta{lower_ms,upper_ms,point_ms,confidence,basis}`, `resources{live_heap_bytes,rss_bytes,peak_rss_bytes,vm_size_bytes,sample_age_ms,source,note}`, `metrics`, `error{code,message,recovery,retryable}`, `detail`.
- NDJSON streaming journal under configurable state dir (default `.bench/tekmerion-runs`, env `TEKMERION_STATE_DIR`, `--state-dir`), deterministic sequence ordering, strict stdout-result/stderr-diagnostics separation, stable exit codes, structured error classes (`invalid-input=2`, `not-found=3`, `unknown-operation=4`, `unsupported/refused=5`, `inconclusive=6`, `interrupted=7`, `resource-exhausted=8`, `internal=70`), correlation IDs, actionable recovery, schema discovery (`capabilities --format json`, `doctor`).
- Replay validation unit + integration tests; journal replay matches reported verdict/telemetry/reason.

### T11.130.3 (P0) Intelligent runtime estimation subsystem — **partial (implemented core; exact gaps listed)**
- Implemented: persisted local JSON profiles (`profiles.json` in state dir, bounded to 64 samples per profile) with historical durations, success/failure counts, error code counts, input-size bucket matching, explicit uncertainty intervals, confidence labels `learning/low/moderate/high/indeterminate/unavailable`, multiplicative calibration update from predicted/actual outcomes, `estimate_from_prior` and `estimate_plan` APIs, honest `unavailable` with null bounds on cold start, `indeterminate` on spread ratio >8, calibration tests (`calibration_moves_prior_estimates_toward_observed_scale`, estimator CLI test).
- Gaps: problem-structure/dependency-graph critical path, construction throughput, cache-availability/contention and search-space/prior obstruction-pattern features are not modelled; profiles key by operation + target class + input-size bucket only. `estimate_plan` exists in the library and is unit-tested but is not wired into a multi-target CLI plan. Next step: feed real dependency/capability counts and critical-path sums into `estimate_from_prior`/`estimate_plan`; never add numeric priors without receipts.

### T11.130.4 (P0) CLI visual language, accessibility and QoL — **mostly implemented; open: interactive TUI/collapsible tree/themes**
- Implemented: understated braille spinner only on interactive TTY; completion transitions; live sparkline from real RSS samples; structured human report/journal; obstruction indicators in `explain`/diagnostics; worker/concurrency actual note (`field_notes.concurrency`: 1 sequential worker, no fabricated concurrency); TTY detection (`IsTerminal`), `NO_COLOR`, `--no-color`, `--color auto|always|never`, `--ascii`, reduced motion (`--reduced-motion`, `TEKMERION_REDUCED_MOTION`, CI), terminal width adaptation (`COLUMNS`/ioctl, clamped 20–240), clean CI output, verbosity (`--verbose/--quiet`), shell completion bash/zsh/fish, contextual help/examples, typo suggestions with Levenshtein distance, project-local config `.tekmerion/config.json` + named profiles (`--profile`, `TEKMERION_PROFILE`), env doctor, historical `stats`, dependency exploration (`deps` + `coverage --deps`), searchable diagnostics (`diagnostics`/`explain --search`), self-contained HTML export (`coverage --html`, `runs inspect --html`), optional `--notify`. Avoided startup animation/banners/mandatory dashboard/network telemetry/overhead effects.
- Open/gap: no full-screen interactive TUI, no collapsible execution-tree widget, no selectable themes beyond color/no-color; obstruction and worker indicators are textual/structured rather than graphical; no PTY automation test (subprocess interrupt + structural no-raw-mode/no-alternate-screen + Drop newline test only). Next: optional ratatui/crossterm only if cached/vendored under dependency policy.

### T11.130.5 (P0) Authoritative mathematical observability telemetry — **implemented with explicit unavailable fields**
- Telemetry exposes: obligations required/discharged (checker stages for certificates 9/9; required roles for claims), independent checker verdict, cache hits/misses/hit rate (real resume cache), event queue capacity/dropped, journal events; `active_branches`, `impossible_branches_eliminated`, `reusable_lemmas`, `speculative_transactions_rolled_back`, `state_reclaimed_bytes`, `unresolved_obstructions` are explicit `null` with reasons because the native certificate checker does not expose those counters (never fabricated). Bounded event queue capacity 256; streaming journal writes without retaining events in memory; no abandoned/temp files in run dir; integration test verifies.
- Gap/next: these metrics can be populated only when an engine exposes them; telemetry authority is restricted to actual results/measurements.

### T11.130.6 (P0) Execution control and resilience — **implemented core; documented limitations**
- Graceful SIGINT/SIGTERM handlers via `libc` set an atomic flag; main loop checks every ~20 ms; worker stops at the next consistent stage/role boundary through the observer callback; interruption emits `verdict=interrupted`, exit 7, journal/result consistent. Hard-stop watchdog returns fail-closed `resource-exhausted`/`interrupted` after grace if a stage does not reach a boundary (CLI exit terminates worker thread).
- Checkpoint/journal/resume: run journal (`meta.json`, `events.ndjson`, `result.json`) under state dir; `runs resume` reuses the same run only when `spec_digest` and `input_digest` match, otherwise restarts safely in a new run id (tested). Claim resume reuses validated role results after re-confirming current file digest (cache hits 1/misses 1 tested). Certificate check is a single atomic native kernel pass, so resume re-executes from `read` and claims no partial certificate cache.
- Pause/inspect: `--pause-after <stage|role|phase>` stops at a consistent boundary and writes `tekmerion.run-pause/1`; `runs inspect` with `--events`/`--replay`; deterministic replay verified.
- Budgets: `--memory-limit` (bytes or K/M/G), `--cpu-limit` (ms/s or s), `--timeout` (ms/s or s). Mechanism is cooperative `/proc/self/status` VmRSS + `/proc/self/stat` CPU monitoring at 10 Hz and stage/role boundary checks, with preflight refusal if current usage already exceeds a limit. **No RLIMIT_AS wrapper** is installed; our own cap refuses on memory/CPU preflight and reports resource-exhausted fail-closed. A single in-progress native stage is not preempted synchronously; the watchdog path returns a fail-closed report and the CLI exits.
- Stall detection (`--stall-ms`, default 30,000 ms) emits one bounded `stall` diagnostic per stall window without changing verdict; automatic diagnostics/recovery text; detached execution (`--detach`) spawns the child in its own process group with redirected log and `--run-id`, reattach via `runs inspect`; `runs stop` sends SIGTERM to recorded process group/pid; dry-run plan; cache explanation (`--cache-explain`); run comparison (`runs compare <a> <b>`); optional `--notify`; failure-injection tests via `TEKMERION_TEST_PHASE_DELAY_MS` + timeout/memory/cpu/stall/SIGINT/digest-mismatch.
- Gaps: no CPU-time preemption inside one native stage (cooperative boundaries only); no PTY/interactive pause UI; cross-platform Unix-specific process-group/signal code only; certificate resume is atomic re-execution.

### T11.130.7 (P0) Completion reports with explicit verdict semantics — **implemented**
- Verdict enum: `verified`, `disproved`, `unsupported`, `inconclusive`, `interrupted`, `resource-exhausted`, `internal-error`; schema `schemas/tekmerion.completion-report.v1.json`.
- A rejected certificate maps to `inconclusive` with `failure_kind=certificate-rejected`, `mathematical_disproof=false`, reason text "not a mathematical disproof" (integration tested). `disproved` is reserved for a validated claim refusal record (and notes its scope).
- Verified reports include obligations, independent checker verdict/authority/detail, unresolved assumptions (null where native checker exposes none with field note), defeaters (null with note), certificate integrity (file sha256, blobs, stages, intact), evidence persistence (journal path/sha256, result path, persisted), duration, peak memory, cache reuse, receipt hash, telemetry, estimator, budget, renderer state; unavailable fields are null with reasons.
- Human/JSON/NDJSON renderings share the same report; schema validated in tests; receipt hash is SHA-256 of canonical report without `receipt_hash`.

### T11.130.8 (P0) Interactive coverage dashboard and analytics — **implemented; unavailable facets documented; no TUI**
- Real 279/898 baseline verified against `coverage.csv` and `coverage-summary.json` (`baseline_matches_current=true`); filters `--arch --family --op --status --solver --provenance --construction --search`; top capability leverage from `coverage-frontier.json` (`bound_derivation` score 47.238889, labels carried) and capability portfolio (budget 24 unlocks 126 obligations); capability dependency exploration (`--deps`, prerequisite closure); `--watch` bounded refresh (interval clamped ≥84 ms, 2-tick test); self-contained HTML export (169,080 bytes, sha256 `ce191c55…`, no external URLs); searchable diagnostics.
- Unavailable facets `obstruction_class`, `proof_method`, `certificate_status` are listed explicitly in `facets_unavailable` and requested filters fail with structured `unsupported` (exit 5) rather than faking rows; these live in Python tooling scheduled for T11.131. No full-screen interactive TUI.

### T11.130.9 (P0) First-class CLI and agent command surface — **implemented**
- Commands: `verify <target>` with `--kind auto|certificate|claim|task|evidence-bundle`, `--format human|json|ndjson`, `--verbose`, `--quiet`, `--memory-limit`, `--cpu-limit`, `--timeout`, `--dry-run`, `--cache-explain`, `--pause-after`, `--stall-ms`, `--notify`, `--detach`, `--run-id`; `runs list|inspect|resume|replay|compare|stop`; `explain <obstruction-id>` (plus `--search`); `capabilities --format json`; `coverage [--watch]`; `doctor`; `completion bash|zsh|fish`; plus `config show`, `stats`, `diagnostics`, `deps`, `bench`.
- One event source feeds human/JSON/NDJSON streams; correlation IDs; structured errors with recovery; typo suggestions; schema discovery via `capabilities`/`doctor`; help/examples per command.
- Target support: native certificate acceptance via independent checker; task ids (coverage/artifact/bundle/claim metadata summary from real repo files, labeled recorded-ledger and explicitly not re-executed); claim JSON native assessment for `checked_verdict`, `sibling_transfer`, `refusal`, `dependency_closure` (full documented semantics), `evidence_bundle` (native member digest/size check, explicit MissingCapability blocker for xz transcript raw digest), `construction_record` (native structural/digest pre-check + explicit full-validator porting blocker), `admission_record` (explicit porting blocker). Never invokes Python.

### T11.130.10 (P0) Renderer-independent observability architecture — **implemented**
- `observability::Renderer` trait with human/JSON/NDJSON renderers; core engine emits events and builds reports independently. `SafeRenderer` contains renderer errors and panics; integration test verifies failing/panicking renderers produce identical semantic projection and verdict vs silent/uninstrumented.
- Dependency evaluation under offline policy: used only existing `sha2` + cached `libc`; did not add `indicatif`, `console`, `ratatui`, `crossterm`, `tracing`, `serde`/`serde_json`, `clap`, `miette`, `unicode-width` because they are not in the offline cache/lock (and not needed); wrote minimal strict JSON/schema/CLI/completion/width helpers instead. Non-TUI polished CLI is the default; no optional interactive dashboard was added.

### T11.130.11 (P0) Non-negotiable observability acceptance criteria — **implemented/tests pass; overhead <1% target not met (honest blocker)**
- Instrumented vs uninstrumented equivalent verdicts: integration test compares uninstrumented `refcheck::diagnose` acceptance with instrumented verified report; renderer on/off/panic semantic projection equality.
- Bounded telemetry memory/no abandoned state: queue capacity 256 + drop accounting unit test; run dir contains only 3 expected files; profile samples capped 64; journal streaming.
- Overhead benchmark: actual measured numbers in §5; **<1% target not reliably met** on 231,932-byte / 9-stage `sub_add_64` workload (debug mean 1.239%, release mean 2.294%; absolute 0.38 ms debug / 0.08 ms release); honest blocker recorded with next steps.
- Adaptive refresh capped ≤12 Hz: limiter unit test, renderer interactive test (`updates<=2`, `suppressed>=10`), coverage watch interval clamp ≥84 ms test.
- Authoritative progress distinguishes completed/discovered/estimated/indeterminate: events carry `progress.source` (`engine:plan`, `refcheck::diagnose_with_control`, `claim-role-validator`, `task-summary`, `engine:final`); ETA carries confidence label and null bounds when unavailable; `unavailable` progress has source, never fabricated.
- Deterministic replay reconstructs reported state: unit test rejects corrupted sequence; integration replay matches result (verdict, telemetry, reason) and is byte-identical across repeated `runs replay`.
- stdout/stderr separation: JSON stdout exactly one document; diagnostics/stderr separated; integration assertions.
- Terminal restoration: renderer never enters raw mode/alternate screen; `Drop` clears active line and writes newline; subprocess SIGINT test verifies exit 7 + clean stderr ending; panic renderer containment test. No PTY harness (documented gap).
- Explicit verdict classes: all 7 mapped/tested; rejection never disproof.
- No TCB expansion: observability modules are off the verdict path (`src/native` untouched); certificate verdict from native checker unchanged; existing refcheck/checker-layer tests pass.

### T11.130.12 (P1) Observability implementation phases I–VI — **implemented with scoped gaps**
- **Phase I** (typed events/lifecycle/resource telemetry/structured output/exit codes): done.
- **Phase II** (polished CLI/animations/progress/diagnostics/reports): done for non-TUI CLI; open collapsible tree/themes/TUI.
- **Phase III** (runtime estimation/profiles/critical path/stall detection): profiles/confidence/calibration/indeterminate/unavailable/stall/budgets done; critical-path/contention/search-space/prior-obstruction modelling open.
- **Phase IV** (safe interruption/checkpoint/resume/journal/inspection): journal/replay/pause/resume/signals/detach/reattach/compare/dry-run/cache explanation done; certificate resume is safe re-execution (no partial certificate cache); cooperative budgets only; no PTY interactive control.
- **Phase V** (interactive dashboard/dependency/coverage/regression): coverage dashboard/filters/leverage/deps/watch/HTML/searchable diagnostics done; no full-screen TUI; capability dependency exploration is CLI/JSON tree not interactive.
- **Phase VI** (hardening benchmarks/PTY tests/replay/cross-platform/semantic equivalence): semantic equivalence, replay, bounded memory, failure injection, schema validation done; overhead target not met on short fixtures (measured blocker); PTY test and cross-platform (Windows) support open (Unix-only signal/process-group code).

## 8. Literature / external sources consulted (network available; fetched 2026-12-20)

- Command Line Interface Guidelines (clig.dev), https://clig.dev/ — consulted for stdout/stderr separation, exit codes, `--help`/examples, typo suggestions, `NO_COLOR`, non-TTY no animations, signals, config precedence/flags.
- `indicatif` crate documentation, https://docs.rs/indicatif/latest/indicatif/ — progress bars/spinners, hidden on non-terminal, explicit finish/clear behavior.
- `miette` crate documentation, https://docs.rs/miette/latest/miette/ — diagnostic codes, help/recovery text, screen-reader/`NO_COLOR` heuristics, JSON diagnostic handler options.
- `tracing` crate documentation, https://docs.rs/tracing/latest/tracing/ — structured events/spans/fields and subscriber separation.
- `ratatui` crate documentation, https://docs.rs/ratatui/latest/ratatui/ — TUI initialization/restoration and immediate-mode rendering constraints; evaluated but not adopted (dependency policy/offline cache, non-TUI default).
- Local repository docs/data inspected read-only: `AGENTS.md`, `TODO.md` T11.130/T11.131, `schemas/*.json`, `research/axis-a/{coverage.csv,coverage-summary.json,artifact-bindings.csv,capability-portfolio.json,coverage-frontier.json}`, `research/failures/*`, `research/evidence/*/MANIFEST.json`, `research/assessments/claims/*.claim.json`, and Python tool docs/semantics in `tools/tekmerion_api.py`, `tools/claim_assessment.py`, `tools/evidence_dimensions.py`, `dev/failure_store/store.py` (read only to understand documented semantics; never executed).

## 9. Blockers and next steps (exact)

1. **Overhead <1% target**: not reliably met on the only committed certificates (231,932 B, 9 stages, ~30 ms debug / ~3.5 ms release); measured debug mean 1.239%/median 1.194%, release mean 2.294%/median 2.438%; absolute overhead 0.38 ms debug / 0.08 ms release. Next: benchmark against/produce a longer committed valid certificate (>~8 ms release or >~40 ms debug), or reduce per-event allocations (single-pass NDJSON writer avoiding `BTreeMap` per event). No fabricated pass.
2. **T11.130.3 estimator scope**: add dependencies/critical-path, construction throughput, cache availability/contention, search-space and prior obstruction patterns as real inputs; wire `estimate_plan` into multi-phase `--dry-run` output; keep unavailable/honest when no data.
3. **Unported claim authority kinds**: `admission_record` full validator, `construction_record` full validator, and `evidence_bundle` xz transcript decompression/raw digest verification are explicit structured blockers (`MissingCapability`) until T11.131 ports `tools/evidence_dimensions.py`/xz support natively.
4. **T11.130.4/8 interactive UI**: collapsible execution trees, optional TUI/ratatui dashboard, theme selection, PTY automation tests are open; current default is non-TUI CLI per dependency policy.
5. **T11.130.6 hardening**: cooperative budgets do not preempt inside a single native stage; certificate resume is atomic re-execution; detached reattach is journal-based; Windows/cross-platform signal/process-group support is not implemented (Unix-only libc paths).
6. **Unavailable coverage facets**: `obstruction_class`, `proof_method`, `certificate_status` are not in `coverage.csv`/summary; they are explicitly reported unavailable/refused pending T11.131 porting of evidence-dimensions/withholding/obstruction tooling.
7. **Telemetry fields**: branch/lemma/transaction/reclaimed-state/unresolved-obstruction counters are explicit null with reasons because the native checker does not expose them; populate only from real engine events if/when available.

## 10. Evidence blob sizes

`research/receipts/t11_130-measurements/` contains 136 compact files totaling 860 KiB; largest file `cli-coverage-html-source.json` = 204,105 bytes. No file or staged blob exceeds 8,388,608 bytes. Large generated runs live only under git-ignored `.bench/t11_130/`.
