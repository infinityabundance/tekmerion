# Tekmerion CLI frontier scorecard

- Schema: `tekmerion.cli-scorecard/1`
- Overall score: **91 / 100**
- Interpretation: frontier candidate (rubric threshold >=90; documented gaps remain)
- Measurement schema: `tekmerion.cli-quality/1`
- Measurement sha256: `4fb9aa56f87abd5edd21946af884df01592af4d1b58e3c5d8c3f6f916516587f`
- Target profile: `debug`
- Thresholds: excellent >= 80, frontier candidate >= 90, exceptional >= 95

Rubric thresholds: 80+ excellent, 90+ frontier candidate, 95+ exceptional. These are interpretation thresholds for the weighted evidence score, not a claim of perfection; documented gaps and caps remain binding.

## Dimensions

| Dimension | Weight % | Score | Weighted points |
|---|---:|---:|---:|
| Visual refinement | 10 | 90 | 9 |
| Mathematical observability | 20 | 100 | 20 |
| Predictive intelligence | 15 | 70 | 10.500 |
| Responsiveness | 10 | 90 | 9 |
| Diagnostics and recovery | 15 | 95 | 14.250 |
| Agent usability | 15 | 95 | 14.250 |
| Operational resilience | 10 | 95 | 9.500 |
| Accessibility | 5 | 90 | 4.500 |

### Visual refinement (10%)

- Score: **90 / 100** (weighted points 9)
- Formula: score = 100 * (passed checks / total checks) from measurement.presentation.checks; capped at 90 because no human visual/design review or cross-terminal matrix was performed
- Components:
  - `presentation_checks`: 100 — 11/11 terminal rendering checks passed (presentation.checks)
- Evidence:
  - `research/receipts/t11_133_10-measurements/cli-quality.json#presentation`
- Gaps:
  - No human aesthetic/design review, screenshot baseline or cross-terminal (Windows/macOS/tmux) visual matrix.

### Mathematical observability (20%)

- Score: **100 / 100** (weighted points 20)
- Formula: score = average(100 * math_observability checks ratio, 50*(parse_validity_rate+schema_validity_rate)*100, 100 if semantic equivalence + direct uninstrumented verdict match else 0)
- Components:
  - `mathematical_progress_checks`: 100 — 11/11 checks passed (mathematical_observability.checks)
  - `machine_readable_validity`: 100 — parse_rate=1.0000 schema_rate=1.0000 (machine_readable.parse_validity_rate/schema_validity_rate)
  - `instrumentation_semantic_equivalence`: 100 — equivalent=true direct_matches=true (semantic_equivalence.equivalent/direct_matches)
- Evidence:
  - `research/receipts/t11_133_10-measurements/cli-quality.json#mathematical_observability`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#semantic_equivalence`
- Gaps:
  - No live proof-transcript view; reused/task runs are explicitly unavailable with a reason.

### Predictive intelligence (15%)

- Score: **70 / 100** (weighted points 10.500)
- Formula: score = average(interval_coverage*100, (1-mean_abs_relative_error)*100, (1-brier_score)*100) from measurement.eta_calibration; capped at 70 when holdout_samples < 10
- Components:
  - `interval_coverage`: 100 — interval_coverage=Some(1.0) holdout_samples=1 (eta_calibration.interval_coverage)
  - `duration_relative_error`: 84.730 — mean_abs_relative_error=Some(0.1527) (eta_calibration.duration_mean_abs_relative_error)
  - `resource_exhaustion_brier`: 100 — brier_score=Some(0.0) (eta_calibration.resource_exhausted_brier_score)
- Evidence:
  - `research/receipts/t11_133_10-measurements/cli-quality.json#eta_calibration`
  - `command: tekmerion verify repeated into temp state dir; evaluate_heldout(ProfileStore)`
- Gaps:
  - Held-out sample count is 1 (<10); collect a larger real execution history before treating calibration as settled.

### Responsiveness (10%)

- Score: **90 / 100** (weighted points 9)
- Formula: score = average(startup_score, first_feedback_score, refresh_score, overhead_score) where latency/overhead scores = 100 if <=/< target else clamp(target/actual*100); capped at 90 when target_profile != release
- Components:
  - `startup_ms`: 100 — median_ms=Some(0.413) target_ms=20.0 meets_target=Some(true) (startup.median_ms)
  - `first_feedback_ms`: 100 — median_ms=Some(26.304) target_ms=100.0 meets_target=Some(true) (first_feedback.median_ms)
  - `refresh_hz`: 100 — observed_hz=11.500 target=[8.0,12.0] meets_target=true (refresh.meets_target/observed_hz)
  - `instrumentation_overhead_percent`: 61.500 — mean_percent=Some(1.626) target_percent=1.0 meets_target=Some(false) (instrumentation_overhead.overhead_mean_percent)
- Evidence:
  - `research/receipts/t11_133_10-measurements/cli-quality.json#startup`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#first_feedback`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#refresh`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#instrumentation_overhead`
- Gaps:
  - Host-dependent latency measured on one host; reference-hardware and release-profile targets need periodic reruns.

### Diagnostics and recovery (15%)

- Score: **95 / 100** (weighted points 14.250)
- Formula: score = 100 * (passed checks / total checks) from measurement.diagnostics.checks; capped at 95 because representative error classes are sampled rather than exhaustive
- Components:
  - `diagnostic_checks`: 100 — 5/5 representative error cases passed (diagnostics.checks)
- Evidence:
  - `research/receipts/t11_133_10-measurements/cli-quality.json#diagnostics`
- Gaps:
  - Error diagnostics are sampled across not-found/unknown/unsupported/invalid-input; exhaustiveness over every command/flag combination is not claimed.

### Agent usability (15%)

- Score: **95 / 100** (weighted points 14.250)
- Formula: score = 0.4*machine_readability_score + 0.4*agent_contract_checks_ratio*100 + 0.2*(100 if non_tty zero_escape_bytes else 0); capped at 95 because no external agent end-to-end task benchmark was run
- Components:
  - `machine_readability`: 100 — parse_rate=1.0000 schema_rate=1.0000 (machine_readable.parse_validity_rate/schema_validity_rate)
  - `agent_contract_checks`: 100 — 8/8 checks passed (agent_contract.checks)
  - `non_tty_zero_escape`: 100 — zero_escape_bytes=true (non_tty_environment.zero_escape_bytes)
- Evidence:
  - `research/receipts/t11_133_10-measurements/cli-quality.json#machine_readable`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#agent_contract`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#non_tty_environment`
- Gaps:
  - No external agent end-to-end task benchmark (time-to-correct-verdict, retries, token cost over real tasks).

### Operational resilience (10%)

- Score: **95 / 100** (weighted points 9.500)
- Formula: score = average(terminal_restoration checks ratio*100, cancellation checks ratio*100, 100 if telemetry bounded, 100 if deterministic replay, renderer containment checks ratio*100); capped at 95 for single-host scope
- Components:
  - `terminal_restoration`: 100 — checks_passed=Some(7) checks_total=Some(7) (terminal_restoration.checks)
  - `cancellation_safety`: 100 — cases_passed=Some(4) cases_total=Some(4) (cancellation.checks)
  - `bounded_telemetry_memory`: 100 — bounded=true (bounded_telemetry_memory.bounded)
  - `deterministic_replay`: 100 — deterministic=true (replay.deterministic/all_passed)
  - `renderer_containment`: 100 — checks_passed=Some(5) checks_total=Some(5) (renderer_containment.checks)
- Evidence:
  - `research/receipts/t11_133_10-measurements/cli-quality.json#terminal_restoration`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#cancellation`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#bounded_telemetry_memory`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#replay`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#renderer_containment`
- Gaps:
  - Single-host Linux checks only; no multi-OS, filesystem-failure, daemon or multi-hour soak test.

### Accessibility (5%)

- Score: **90 / 100** (weighted points 4.500)
- Formula: score = average(non_tty_environment checks ratio*100, 100 if presentation ascii_fallback_ascii_only else 0); capped at 90 because no screen-reader/contrast/cross-terminal audit was performed
- Components:
  - `environment_matrix`: 100 — cases_passed=Some(12) cases_total=Some(12) zero_escape_bytes=Some(true) (non_tty_environment.checks)
  - `ascii_fallback`: 100 — ascii_fallback_ascii_only=true (presentation.checks#ascii_fallback_ascii_only)
- Evidence:
  - `research/receipts/t11_133_10-measurements/cli-quality.json#non_tty_environment`
  - `research/receipts/t11_133_10-measurements/cli-quality.json#presentation`
- Gaps:
  - No screen-reader live-region/announcement audit, color-contrast measurement or cross-platform terminal accessibility matrix.

## Caps applied

- `visual_refinement` capped at 90: automated terminal-rendering evidence only; human visual/aesthetic review not measured
- `predictive_intelligence` capped at 70: held-out sample count is <10; calibration metrics are on a small deterministic holdout and are not a claim of calibrated certainty
- `responsiveness` capped at 90: release-profile target not measured; responsiveness is based on the debug binary
- `diagnostics_and_recovery` capped at 95: representative error classes sampled; not an exhaustive command x error-class matrix
- `agent_usability` capped at 95: no external agent end-to-end task benchmark; usability measured via contract/schema/discovery/token-control checks
- `operational_resilience` capped at 95: single-host Linux resilience checks; no multi-OS, filesystem-failure, daemon or long-soak matrix
- `accessibility` capped at 90: no screen-reader/live-region, contrast or cross-terminal accessibility audit

## Five qualities

### Beautiful (uv-like)

Terminal presentation is functional and evidence-based: 11/11 automated rendering checks pass (adaptive tiers, Unicode/ASCII fallback, bounded width, deterministic snapshots, clean non-TTY degradation); visual_refinement score 90.00/100 (capped for missing human review).

- Evidence:
  - `measurement.presentation`
  - `measurement.non_tty_environment`
  - `schemas/tekmerion.cli-quality.v1.json`
- Remaining:
  - Human visual/aesthetic design review and screenshot baselines.
  - Cross-terminal matrix (Windows Terminal, macOS Terminal, tmux/screen).

### Fast (ripgrep-like)

Measured on this host: startup median 0.413 ms (target 20.0 ms), first activity feedback median 26.304 ms (target 100.0 ms), interactive refresh 11.500 Hz (cap 12 Hz, target 8-12 Hz), instrumentation overhead mean 1.626% (target <1%). Release-profile target is not verified (debug binary measured).

- Evidence:
  - `measurement.startup`
  - `measurement.first_feedback`
  - `measurement.refresh`
  - `measurement.instrumentation_overhead`
- Remaining:
  - Reference-hardware and release-profile benchmark rerun.
  - Sustained large-workload latency beyond the committed certificate fixture.

### Explanatory (rustc-like)

5/5 representative error cases emit schema-valid structured errors with a five-question diagnostic, exit codes, recovery advice and validated recovery commands; semantic mathematical progress explains current operation, why needed and latest achievement.

- Evidence:
  - `measurement.diagnostics`
  - `measurement.mathematical_observability`
  - `schemas/tekmerion.cli-error.v1.json`
  - `schemas/tekmerion.diagnostic.v1.json`
- Remaining:
  - Exhaustive command x error-class diagnostic matrix.
  - Obstruction explanation quality judged by humans rather than schema/structural checks.

### Composable Unix

Machine-readable output parse rate 1.0000 and schema validity rate 1.0000; stdout carries the result while stderr/journal carry events; NDJSON streaming and stable exit codes are validated; closed-pipe//dev/full safety and slow-consumer containment pass=true; non-TTY escape bytes are zero across 12 cases.

- Evidence:
  - `measurement.machine_readable`
  - `measurement.pipe_safety`
  - `measurement.non_tty_environment`
  - `measurement.terminal_restoration`
- Remaining:
  - No stdin-driven streaming/pipeline input mode; targets are path/id arguments.
  - No long-running daemon protocol for external consumers.

### Mathematically self-explaining

11/11 mathematical observability checks pass: every event/report carries mathematical_progress with real stage operations and achievements, determinate/reused/task unavailable states are honest, stall fault injection marks progress_stopped, and spinners never advance mathematical progress. ETA calibration holdout samples=1, interval_coverage=Some(1.0), mean_abs_relative_error=Some(0.1527), brier=Some(0.0).

- Evidence:
  - `measurement.mathematical_observability`
  - `measurement.presentation`
  - `measurement.eta_calibration`
  - `schemas/tekmerion.execution-event.v1.json`
  - `schemas/tekmerion.completion-report.v1.json`
- Remaining:
  - Reused-evidence and task-metadata runs execute no proof obligations and deliberately report mathematical_progress unavailable with a reason.
  - No live full proof-transcript view on the progress stream.
  - ETA calibration holdout sample count is 1 (<10); larger real history needed.

## Gaps not yet measured

- target_profile=debug: startup/first-feedback/overhead were measured on the debug binary; the release-profile target is not verified by this run
- held-out sample count is 1 (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty
- Visual refinement is assessed from automated terminal rendering checks; no human aesthetic/design review, screenshot comparison or cross-terminal matrix was performed.
- Accessibility is assessed from non-TTY escape/ASCII/narrow/reduced-motion/CI/NO_COLOR checks; no screen-reader live-region, contrast or cross-platform terminal audit was performed.
- Operational resilience is measured on one Linux host with timeout/signals/pause/stall hooks; no multi-OS, filesystem-failure, daemon, or long-duration soak test was performed.
- The `fault-injection` Cargo feature build is not exercised here; deterministic test hooks (TEKMERION_TEST_PHASE_DELAY_MS, --stall-ms, --timeout, SIGINT/SIGTERM, --pause-after) are used.
- Agent usability is measured from schema/help/completion/discovery and token-control checks; no external agent end-to-end task benchmark was run.

## Honesty

Every score is computed from the measured tekmerion.cli-quality/1 document and cites its evidence paths. Caps are applied when the review surface is not fully measured (visual review, release profile, <10 calibration samples, sampled diagnostics, single-host resilience, agent task benchmark, accessibility audit). Unmet targets lower the corresponding component score; no measured value is hand-typed into this scorecard.
