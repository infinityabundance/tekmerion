# T11.133.10 — Frontier CLI quality benchmark, empirical scorecard, permanent quality gates and dependency audit (receipt)

- **Task:** T11.133.10 — offline/bounded CLI quality measurement harness, empirical frontier scorecard with explicit formulas and evidence, permanent quality regression gates, and dependency audit. Native Rust only; no Python runtime, no network, no new dependency, no trusted-component expansion.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `90aad802` ("T11.133.3: add presentation levels, semantic progress and adaptive animations"). Working-tree changes only; nothing committed, pushed, switched or amended.
- **Authority:** the verification verdict remains the independent native checker (`crate::native::check` / `crate::native::lrat::check` via `refcheck`). Benchmark/measurement/scorecard code is in `src/tools/cli_quality.rs` and `src/bin/cli_quality_bench.rs`; it is not on the verdict path. `SafeRenderer` contains renderer errors/panics; presentation never changes verdicts or semantic projections.
- **No `.py` touched:** `git status --short` contains no `.py` file. Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`) and answer text were never opened or listed. `research/axis-a/proof-consultations.jsonl` remains 0 lines (`proof-consultations-lines.txt`).
- **Measurement directory:** `research/receipts/t11_133_10-measurements/`; scorecard at `research/receipts/t11_133_10-cli-scorecard.{json,md}`. All changed/added blobs are below 8,388,608 bytes (`blob-sizes.txt`).

## 1. Files changed / added

Modified:
- `src/tools/mod.rs` — registers `pub mod cli_quality;`.
- `src/tools/cli_support.rs` — adds `tekmerion.cli-quality/1` and `tekmerion.cli-scorecard/1` to the capabilities schema inventory. No command list/runtime behavior change.
- `src/tools/observability.rs` — non-interactive `HumanRenderer::on_diagnostic` now fits the whole `"<level>: <message>"` line to the effective width so narrow terminals bound diagnostic lines as well as event lines. No semantic/verdict change.

Added:
- `src/tools/cli_quality.rs` — bounded offline measurement harness (startup, first feedback, refresh limiter/renderer, instrumentation overhead via `tekmerion bench`, bounded telemetry/state, libc PTY restoration + SIGINT/SIGTERM, machine-readable validity + schema validation, presentation/renderer checks, non-TTY environment matrix, semantic equivalence vs direct `refcheck::diagnose` and silent-renderer execution, mathematical observability, ETA calibration via `evaluate_heldout`, cancellation boundaries, deterministic replay, renderer failure/panic containment, broken-pipe/slow-consumer safety, diagnostics, agent contract), deterministic weighted scorecard formulas, and Markdown renderers.
- `src/bin/cli_quality_bench.rs` — CLI entry point that runs the harness and writes measurement/scorecard JSON + Markdown (`--measurements-dir`, `--measurements-json`, `--measurements-md`, `--scorecard-json`, `--scorecard-md`, `--fast`, iteration overrides). Uses only temp state dirs and the provided output paths.
- `schemas/tekmerion.cli-quality.v1.json` (`tekmerion.cli-quality/1`) — versioned measurement result schema.
- `schemas/tekmerion.cli-scorecard.v1.json` (`tekmerion.cli-scorecard/1`) — versioned scorecard schema.
- `tests/t11_133_10_cli_quality.rs` — six bounded deterministic acceptance/regression tests (see §6).
- `research/receipts/t11_133_10_cli_quality.md` and `research/receipts/t11_133_10-measurements/**`
- `research/receipts/t11_133_10-cli-scorecard.json` and `.md`

No `Cargo.toml` / `Cargo.lock` change. No `research/rust-port-inventory.{json,md}` change was needed: `port_inventory --check` remains green.

## 2. Benchmark measurements (actual, from generated artifacts)

Benchmark command (exit 0; output in `cli-quality-bench-run.txt`):

```
target/debug/cli_quality_bench --repo . --bin target/debug/tekmerion \
  --measurements-dir research/receipts/t11_133_10-measurements \
  --scorecard-json research/receipts/t11_133_10-cli-scorecard.json \
  --scorecard-md research/receipts/t11_133_10-cli-scorecard.md
```

Generated artifacts (all numbers below are copied from `cli-quality.md` / `cli-quality.json`):

- Measurement schema: `tekmerion.cli-quality/1`; target profile `debug`; tool version `0.5.7`; host `linux` / `x86_64`.
- Measurement file: `research/receipts/t11_133_10-measurements/cli-quality.json` (68,379 bytes at generation); measurement sha256 in scorecard: `b4a89bb09b6bdb4780b5e1533c0a07ef8c76a9280ce9a6afd47ced139c744d18`.
- Scorecard: `research/receipts/t11_133_10-cli-scorecard.json` (19,080 bytes at generation); overall score **91 / 100**, interpretation "frontier candidate (rubric threshold >=90; documented gaps remain)".

### 2.1 Targets vs actuals (from `cli-quality.md`)

| Metric | Actual | Target | Meets |
|---|---|---|---|
| startup median (`tekmerion --version`, 15 iterations) | 0.408 ms | 20 ms | true |
| first activity feedback median (delay hook, 5 iterations) | 1.104 ms | 100 ms | true |
| adaptive rendering refresh (limiter / renderer) | 12 Hz / 11.500 Hz | 8–12 Hz, cap 12 | true |
| instrumentation overhead mean (`tekmerion bench`, 7 iterations) | 1.084 % | < 1 % | **false (reported honestly)** |
| machine-readable parse rate / schema validity rate | 1 / 1 | 1.0 | true |
| semantic equivalence vs direct uninstrumented checker / silent renderer | equivalent=true, direct_matches=true | true | true |
| bounded telemetry/state | queue=256, dropped=0, journal=47,235 bytes, state=64,976 bytes | bounded | true |
| terminal restoration / PTY signals | checks 7/7 | all pass | true |
| cancellation boundaries | cases 4/4 | all pass | true |
| presentation checks | 11/11 | all pass | true |
| mathematical observability checks | 11/11 | all pass | true |
| diagnostics cases | 5/5 | all pass | true |
| agent contract checks | 8/8 | all pass | true |
| non-TTY environment matrix | 12/12, total ESC bytes 0 | all pass, zero ESC | true |
| deterministic replay | deterministic=true, events=14 | true | true |
| renderer failure/panic containment | checks 5/5 | all pass | true |
| pipe safety (closed pipe, /dev/full, slow consumer) | checks 5/5 | all pass | true |
| ETA calibration (real runs; `evaluate_heldout`) | holdout=2, coverage=1, rel_err=0.376, Brier=0 | measured; <10 disclosed | sample_count_sufficient=false |

Interpretation of the one unmet target: the instrumentation overhead measurement on the debug binary with 7 iterations is **1.084%** (`overhead_median_percent=1.15`), above the `<1%` target; the scorecard responsiveness component reflects this (`instrumentation_overhead_percent` component score `92.250`) and the scorecard does not claim the target is met. Earlier short probes varied above/below 1%; the artifact records the actual 7-iteration result.

### 2.2 Environment matrix and parameter details

- Non-TTY matrix (`non_tty_environment.cases`): 12 cases covering interactive non-TTY, CI, NO_COLOR, `--ascii`, `TEKMERION_ASCII`, `--reduced-motion`, `TEKMERION_REDUCED_MOTION`, `--non-interactive`, `--reproducible`, `TERM=dumb`, narrow `COLUMNS=20` detailed, and `--quiet`; all exit 0, **0 ESC bytes**, no braille, ASCII-only for ASCII cases, interactive cases degrade with `mode=human-interactive-disabled`, narrow stderr max line 20 chars, quiet stderr empty.
- Adaptive refresh is verified both with `RefreshLimiter::new(12.0)` over deterministic elapsed-ms ticks (12.000 Hz, cap enforced) and `HumanRenderer` interactive refresh attempts over 201 deterministic events (11.500 Hz, suppressed frames coalesced).
- First feedback is measured by reading the first stderr chunk from a delayed `verify` run (delay hook `TEKMERION_TEST_PHASE_DELAY_MS=40`) and recording the first activity line (`phase=load_semantics progress=[0/9 stage] ...`).
- Semantic equivalence compares the CLI completion report with (a) direct uninstrumented `refcheck::diagnose` and (b) `execute_verification` with a silent renderer; the projection covers verdict, exit code, verdict reason, mathematical_disproof, failure_kind, obligations, independent_checker, cache_reuse and certificate_integrity with stage timings stripped. Honest scope: `execute_verification` still constructs journal/telemetry; direct `refcheck::diagnose` is the uninstrumented control.
- ETA calibration: 6 real `verify` executions into a temp state dir (varying injected stage delay), then `ProfileStore::load` + `evaluate_heldout` twice (byte-identical). Full evaluation is embedded in `eta_calibration.evaluation`; 2 held-out samples is below 10 and the limitation is explicit in `eta_calibration.limitation` and in the scorecard gaps.
- Terminal/cancellation: libc `posix_openpt` PTY tests (no new dependency), bounded timeouts, SIGINT/SIGTERM exit 7 with interrupted output and terminal newline restored, no orphan `/proc/<pid>`; cancellation measures timeout budget (exit 8, resource-exhausted, not disproof), SIGINT/SIGTERM (exit 7 interrupted), and `--pause-after` boundary (`tekmerion.run-pause/1`, resumable).
- Fault/replay/containment: deterministic test hooks (`TEKMERION_TEST_PHASE_DELAY_MS`, `--stall-ms`, `--timeout`, signals, `--pause-after`) exercise stall/progress_stopped, timeout and interruption; journal events validate against `tekmerion.execution-event/1` and replay deterministically; `SafeRenderer` contains both error-returning and panicking renderers without changing semantic projections or verdict.

## 3. Scorecard (weights, formula mapping, evidence, gaps)

Weights and dimension scores (from `research/receipts/t11_133_10-cli-scorecard.md`):

| Dimension | Weight % | Score | Weighted points |
|---|---:|---:|---:|
| Visual refinement | 10 | 90 | 9.000 |
| Mathematical observability | 20 | 100 | 20.000 |
| Predictive intelligence | 15 | 70 | 10.500 |
| Responsiveness | 10 | 90 | 9.000 |
| Diagnostics and recovery | 15 | 95 | 14.250 |
| Agent usability | 15 | 95 | 14.250 |
| Operational resilience | 10 | 95 | 9.500 |
| Accessibility | 5 | 90 | 4.500 |
| **Overall** | **100** | **91.0** | **91.000** |

Thresholds/rubric (as text in both JSON and MD): 80+ excellent, 90+ frontier candidate, 95+ exceptional — interpretation thresholds for the weighted evidence score, not a claim of perfection.

Explicit formulas (implemented in `scorecard()` and recorded per dimension in the JSON):
- **Visual refinement:** `100 * passed_checks/total_checks` from `presentation.checks`; capped at 90 because no human visual/aesthetic review or cross-terminal matrix was performed.
- **Mathematical observability:** average of (100 × mathematical-observability checks ratio, 50 × (parse_validity_rate + schema_validity_rate) × 100, 100 if semantic equivalence and direct uninstrumented verdict match else 0).
- **Predictive intelligence:** average of `interval_coverage*100`, `(1-mean_abs_relative_error)*100`, `(1-brier_score)*100` from `eta_calibration`; capped at 70 when `holdout_samples < 10`.
- **Responsiveness:** average of startup score, first-feedback score, refresh score, overhead score, where latency/overhead score = 100 if target met else `clamp(target/actual*100)`; capped at 90 when target profile is not release. The measured overhead 1.084% > 1% yields component score 92.250 (the raw average is below the cap; the cap is for missing release profile).
- **Diagnostics and recovery:** `100 * passed/total` from `diagnostics.checks`; capped at 95 because representative error classes (not exhaustive command × error matrix) are sampled.
- **Agent usability:** `0.4*machine_readability_score + 0.4*agent_contract_checks_ratio*100 + 0.2*(100 if non_tty zero_escape_bytes else 0)`; capped at 95 because no external agent end-to-end task benchmark was run.
- **Operational resilience:** average of terminal-restoration checks ratio, cancellation checks ratio, bounded telemetry (100/0), deterministic replay (100/0), renderer-containment checks ratio; capped at 95 for single-host scope.
- **Accessibility:** average of non-TTY environment checks ratio and presentation ASCII-fallback check (100/0); capped at 90 because no screen-reader/live-region/contrast/cross-terminal audit was performed.

Every dimension cites measurement paths/commands in JSON/MD; every cap is recorded in `caps_applied`. No measured number in the scorecard is hand-typed.

### 3.1 Five qualities assessment (detail in `t11_133_10-cli-scorecard.md`)

- **Beautiful (uv-like):** 11/11 automated terminal rendering checks pass (adaptive tiers, Unicode/ASCII fallback, bounded width, deterministic snapshots, clean non-TTY degradation); visual refinement score 90/100 capped for missing human design review. Remaining: human aesthetic review, screenshot baselines, cross-terminal matrix.
- **Fast (ripgrep-like):** measured startup median 0.408 ms (target 20 ms), first feedback 1.104 ms (target 100 ms), refresh 11.500 Hz (target 8–12, cap 12), overhead mean 1.084% (target <1%; **not met and not claimed**); release profile not verified because release build hit LLVM OOM under the 8G cap. Remaining: reference-hardware/release rerun, larger workloads.
- **Explanatory (rustc-like):** 5/5 representative error cases emit schema-valid `tekmerion.cli-error/1` with five-question diagnostics, stable exit codes, recovery advice and validated recovery commands; mathematical progress explains current operation/why needed/latest achievement. Remaining: exhaustive command × error matrix, human quality review.
- **Composable Unix:** parse rate 1.0000 and schema validity 1.0000 across the selected command set (counts in `machine_readable.total_commands` / `schema_checked_count`) (schema-mapped commands all valid; parse-only commands carry explicit reasons); stdout result vs stderr/journal events; NDJSON streaming; broken-pipe, `/dev/full`, slow-consumer containment pass; 0 ESC bytes across 12 non-TTY environment cases. Remaining: no stdin-driven streaming input mode; no long-running daemon protocol.
- **Mathematically self-explaining:** 11/11 mathematical observability checks pass: every NDJSON event/report carries `mathematical_progress`; real checker stage operations/achievements; determinate/reused/task unavailable states are honest; stall fault injection marks `progress_stopped`; spinners never advance mathematical progress. ETA calibration holdout 2 samples: coverage 1, relative error 0.376, Brier 0 (small-holdout limitation explicit). Remaining: reused/task runs intentionally unavailable; no live full proof transcript; collect ≥10 held-out samples.

## 4. Dependency audit (actual)

Current dependencies (`Cargo.toml`):
- Direct: `sha2 = "0.10"`, `libc = "0.2"`. No other direct dependencies; `Cargo.lock` package count from `cargo-lock-package-count.txt`: **11**; `cargo tree --offline --depth 1` (`cargo-tree-depth1.txt`): `libc v0.2.191`, `sha2 v0.10.9`.
- No dependency added or changed by this task; `Cargo.toml`/`Cargo.lock` are unmodified (`git status --short`).

Candidate crates deliberately not added:

| Candidate | Needed? | Why not / alternative reused |
|---|---|---|
| `clap`, `clap_complete` | no | Existing hand-written global/command parser and generated bash/zsh/fish completion scripts already satisfy the tested contract and fail-closed error/exit-code behavior. Adding would grow the dependency graph and build time and risk changing structured error/exit semantics. |
| `indicatif`, `console` | no | Animation vocabulary, braille/ASCII spinner, fractional progress bar, bounded refresh `RefreshLimiter` (<=12 Hz) and CI/NO_COLOR/reduced-motion/narrow degradation are already implemented natively and tested. |
| `ratatui`, `crossterm` | no | The CLI is line-oriented with no full-screen/alternate-screen UI; adding a TUI backend would expand terminal surface/trust boundary without a user-facing requirement. |
| `miette` | no | Five-question diagnostics, structured `tekmerion.cli-error/1`, outcome taxonomy and validated recovery commands already exist and are schema-validated. |
| `tracing` | no | Execution events, NDJSON journal, telemetry and flight recorder already provide structured observability; a second logging substrate would duplicate and add background surface. |
| `serde`, `serde_json` | no | The existing strict canonical `json` module already parses/encodes sorted JSON and is used by all schemas/tests; adding serde derive would expand dependencies/build time and duplicate JSON semantics. |

Impact of not adding them: runtime dependency list remains `std`, `sha2`, `libc` (as reported by capabilities); no extra build time/dependency count/binary-size cost from new crates; the harness uses libc PTY/process signals and existing modules only.

## 5. Resources, builds and tests (actual outputs)

`free -g` before measurements (`free-g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          86          29           0          10          38
Swap:            125         125           0
```

Disk (`disk.txt`): `/dev/nvme0n1p1 1.3T 1.2T 46G 97% /mnt/1tb_kingston`. Host (`uname.txt`): `Linux vanir 7.3.9-2-cachyos #1 SMP PREEMPT_DYNAMIC Wed, 16 Dec 2026 12:40:33 +0000 x86_64 GNU/Linux`.

Debug build (`cargo-build-debug.txt`, capped 8G, rc 0):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo build --offline --bin tekmerion --bin cli_quality_bench
cap.sh: group=2962943 rc=0 sampled_group_peak_rss_kb=3566248 max_process_vmhwm_kb=3619920 elapsed_s=7.027
```

Release-build attempt (`cargo-build-release-attempt.txt`, capped 8G, rc 101 — **failed honestly**):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_RELEASE_DEBUG=0 cargo build --offline --release --bin tekmerion --bin cli_quality_bench
rustc-LLVM ERROR: out of memory
Allocation failed
...
error: could not compile `tekmerion` (lib)
cap.sh: group=2964583 rc=101 sampled_group_peak_rss_kb=6888480 max_process_vmhwm_kb=7007948 elapsed_s=69.813
```

Consequence: release-profile startup/first-feedback/overhead are **not** claimed; the measured numbers are debug-profile actuals, and the scorecard has `target_profile=debug` plus the responsiveness cap/gap. The cap fired and this is recorded as a result rather than silently retried.

Required test command (`cargo-test-required.txt`, capped 8G, rc 0):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_133_10_cli_quality --test t11_133_3_presentation_progress --test t11_133_8_flight_recorder --test t11_133_9_evidence_intelligence --test t11_133_1_cli_discovery
```

Result lines:

```
tests/t11_133_10_cli_quality.rs: test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/t11_133_1_cli_discovery.rs: test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/t11_133_3_presentation_progress.rs: test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/t11_133_8_flight_recorder.rs: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/t11_133_9_evidence_intelligence.rs: test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2969220 rc=0 sampled_group_peak_rss_kb=6944048 max_process_vmhwm_kb=423792 elapsed_s=22.334
```

All `t11_133_*` suites (`cargo-test-all-t11_133.txt`, capped 8G, rc 0):

```
tests/t11_133_10_cli_quality.rs: test result: ok. 6 passed; 0 failed
tests/t11_133_1_cli_discovery.rs: test result: ok. 8 passed; 0 failed
tests/t11_133_3_presentation_progress.rs: test result: ok. 7 passed; 0 failed
tests/t11_133_4_ai_contract.rs: test result: ok. 5 passed; 0 failed
tests/t11_133_6_plan_estimator.rs: test result: ok. 4 passed; 0 failed
tests/t11_133_7_obstruction_intelligence.rs: test result: ok. 4 passed; 0 failed
tests/t11_133_8_flight_recorder.rs: test result: ok. 5 passed; 0 failed
tests/t11_133_9_evidence_intelligence.rs: test result: ok. 6 passed; 0 failed
cap.sh: group=2983889 rc=0 sampled_group_peak_rss_kb=121640 max_process_vmhwm_kb=35632 elapsed_s=10.616
```

`t11_130_observability` (`cargo-test-t11_130.txt`, capped 8G, rc 101): 11 passed, 1 failed — the **pre-existing** host-memory doctor assertion at `tests/t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats` (`tests/t11_130_observability.rs:1504`; assert doctor exit code 0). `doctor --format json --state-dir <temp>` (`doctor.json`, `doctor-rc.txt` rc 1, `doctor-memory.txt`) reports `{"name":"memory","status":"warn"}`, `"detail":"available 40.9 GiB of 125.5 GiB (3x-16G policy gate ok=false)"` (available memory below the 48 GiB policy gate). Doctor thresholds, decisions and existing tests were not modified.

## 6. Permanent quality regression gates (`tests/t11_133_10_cli_quality.rs`)

6 tests, all passing in `cargo-test-required.txt` / `cargo-test-all-t11_133.txt`:
1. `t11_133_10_benchmark_measurement_schema_and_scorecard_reproducible` — runs the full bounded harness (fast options), validates `tekmerion.cli-quality/1` and `tekmerion.cli-scorecard/1` against committed schemas, checks all invariants/target consistency, verifies measurement Markdown + scorecard Markdown, verifies scorecard is byte-reproducible, weights sum to 100, and perturbs measurement (unmet responsiveness/machine-readability) to prove formulas react rather than hardcode.
2. `t11_133_10_presentation_and_non_tty_environment_are_truthful` — presentation semantic equivalence, adaptive tiers/bar, ASCII fallback, deterministic snapshots, narrow width, spinner-does-not-advance-math, stall-no-animation; 12-case non-TTY environment matrix with zero ESC bytes, no braille, ASCII cases, interactive degradation, narrow/quiet; broken-pipe/`/dev/full`/slow-consumer containment.
3. `t11_133_10_pty_terminal_restoration_and_cancellation_safety` — libc PTY interactive animation/restoration/no alternate screen/bounded output; SIGINT and SIGTERM exit 7, interrupted output, newline restored, no orphan `/proc/<pid>`; cancellation at timeout (exit 8, resource-exhausted, not disproof), signals, and pause boundary (resumable `tekmerion.run-pause/1`).
4. `t11_133_10_fault_stall_replay_and_renderer_containment` — deterministic delay/stall fault injection sets `progress_stopped`; semantic progress fields real/honest for certificate/reuse/task; journal event schema validation + deterministic replay event count; error-returning and panicking renderers contained with identical semantic projection and preserved verdict/exit 0.
5. `t11_133_10_telemetry_bounds_and_eta_calibration_honesty` — synthetic `BoundedEventQueue` overflow drop counts, representative queue capacity/dropped=0, bounded journal/state sizes, profile schema validity; real executions + `evaluate_heldout` sample counts/MAE/coverage/Brier and explicit `<10` limitation when holdout <10.
6. `t11_133_10_machine_readable_agent_contract_and_diagnostics` — selected commands parse/validate (100% parse validity, 100% schema-mapped validity, explicit parse-only reasons), capabilities schema/inventory/authority/determinism, machine-readable help, three shell completions, schema list includes quality schemas, `verify --schema`, summary/fields semantic preservation, bounded output control; representative error cases exit codes/schema/five-question diagnostics/validated recovery commands/suggestions.

## 7. Governance checks (actual outputs)

- `receipt_lint research/receipts` (`receipt-lint.txt`, rc 0): `receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`.
- `port_inventory --check` (`port-inventory-check.txt`, rc 0): `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=486963 markdown_bytes=50975`.
- `python_runtime_gate --root . --list-exceptions` (`python-runtime-gate.txt`, rc 0): `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16` (existing documented exceptions only).
- `proof-consultations.jsonl` (`proof-consultations-lines.txt`): `0` lines.
- `git status --short` (`git-status.txt`):

```
 M src/tools/cli_support.rs
 M src/tools/mod.rs
 M src/tools/observability.rs
?? research/receipts/t11_133_10-cli-scorecard.json
?? research/receipts/t11_133_10-cli-scorecard.md
?? research/receipts/t11_133_10-measurements/
?? research/receipts/t11_133_10_cli_quality.md
?? schemas/tekmerion.cli-quality.v1.json
?? schemas/tekmerion.cli-scorecard.v1.json
?? src/bin/cli_quality_bench.rs
?? src/tools/cli_quality.rs
?? tests/t11_133_10_cli_quality.rs
```

- `blob-sizes.txt` lists all changed/added source, schema, test, receipt, scorecard and measurement blobs with exact byte sizes; the largest listed blob is `src/tools/cli_quality.rs` at 234461 bytes, all below 8,388,608 bytes, and no `.py` or protected path appears in git status.

## 8. Honest limits

- Release build failed with `rustc-LLVM ERROR: out of memory` under the 8G cap (`cargo-build-release-attempt.txt`); no release startup/first-feedback/overhead number is claimed. All timing numbers are debug-profile actuals on this host and are host-dependent with recorded iteration counts.
- Instrumentation overhead target `<1%` was **not met** in the recorded 7-iteration run (mean 1.084%, median 1.15%); the scorecard component reflects it and no retry/selection was used to hide it.
- ETA calibration has only 2 held-out samples (6 total samples, <10); coverage/MAE/Brier are measured on that small deterministic holdout and are not a claim of calibrated certainty. Scorecard predictive dimension is capped at 70 and the limitation is explicit.
- Visual refinement is automated terminal-rendering evidence only: no human aesthetic/design review, screenshot baseline or cross-terminal matrix (Windows/macOS/tmux/screen).
- Accessibility is measured via non-TTY environment/ASCII/narrow/reduced-motion/CI/NO_COLOR checks only; no screen-reader live-region/contrast audit.
- Operational resilience is one Linux host with bounded hooks (delay/stall/timeout/signals/pause), not a multi-OS/filesystem-failure/daemon/long-soak matrix; the `fault-injection` Cargo feature build was not exercised.
- Agent usability is contract/schema/discovery/token-control evidence; no external agent end-to-end task benchmark.
- `t11_130_observability` has one pre-existing host-memory doctor failure (available 40.9 GiB < 48 GiB policy gate); existing thresholds/tests were not modified and it is reported honestly.
- The measurement artifact embeds temporary state paths created under the system temp dir (and cleaned up); no repository state or protected path is touched by the harness.
