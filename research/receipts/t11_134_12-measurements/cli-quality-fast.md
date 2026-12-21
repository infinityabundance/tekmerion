# Tekmerion CLI quality measurements

- Schema: `tekmerion.cli-quality/1`
- Generated (unix ms): 1797886697317
- Target profile: `debug`
- Tool version: `0.5.7`
- Host: linux / x86_64
- Binary sha256: `7042719844a738f83e9a1dc30b4babec15381969f1e8356598c6f90d431d2b43`
- Available memory bytes: 20473507840

## Targets vs actuals

| Metric | Actual | Target | Meets |
|---|---|---|---|
| startup median | 0.413 ms | 20 ms | true |
| first feedback median | 26.304 ms | 100 ms | true |
| interactive refresh | 11.500 Hz (limiter 12 Hz) | 8 - 12 Hz, cap 12 | true |
| instrumentation overhead mean | 1.626 % | < 1 % | false |
| machine-readable parse rate | 1 | 1.0 | true |
| schema validity rate | 1 | 1.0 | true |
| semantic equivalence | equivalent=true direct_matches=true | true | true |
| telemetry bounded | bounded=true queue=256 dropped=0 state_bytes=69834 | bounded | true |
| terminal restoration (PTY) | checks 7/7 | all pass | true |
| cancellation safety | cases 4/4 | all pass | true |
| presentation checks | 11/11 | all pass | true |
| mathematical observability checks | 11/11 | all pass | true |
| diagnostics cases | 5/5 | all pass | true |
| agent contract checks | 8/8 | all pass | true |
| non-TTY environment cases | 12/12 (esc bytes=0) | all pass, zero ESC | true |
| deterministic replay | deterministic=true events=14 | true | true |
| renderer failure containment | checks 5/5 | all pass | true |
| pipe safety | checks 5/5 | all pass | true |
| ETA calibration | holdout=1 coverage=1 rel_err=0.153 brier=0 | measured; <10 disclosed | sufficient=false |

## Detailed checks

### startup

- checks: 3/3
- all_passed: true

- `version_command_ok`: true — version output: tekmerion 0.5.7 (native Rust CLI; no Python runtime)
- `startup_median_measured`: true — median_ms=0.413 iterations=5
- `startup_target_20ms`: true — median_ms=0.413 target_ms=20.000 comparison=median_ms < target_ms

### first_feedback

- checks: 3/3
- all_passed: true

- `activity_feedback_observed`: true — first_stderr_line="phase=load_semantics progress=[0/9 stage] | detail=verify certificate target ..."
- `first_feedback_median_measured`: true — median_ms=26.304 iterations=3
- `first_feedback_target_100ms`: true — median_ms=26.304 target_ms=100.000 comparison=median_ms < target_ms && activity observed

### refresh

- checks: 2/2
- all_passed: true

- `refresh_cap_at_most_12hz`: true — limiter_hz=12.000 renderer_hz=11.500 cap_hz=12.000
- `refresh_in_8_to_12hz_band`: true — limiter_hz=12.000 renderer_hz=11.500 target=[8.0,12.0]

### instrumentation_overhead

- checks: 1/2
- all_passed: false

- `overhead_measured`: true — iterations=3 mean_percent=Some(1.626) median_percent=Some(2.983)
- `overhead_target_below_1_percent`: false — overhead_mean_percent=Some(1.626) target_percent=1.000

### bounded_telemetry_memory

- checks: 4/4
- all_passed: true

- `bounded_event_queue_overflow`: true — capacity=256 pushed=306 retained=256 dropped=50
- `representative_run_queue_bounded`: true — event_queue_capacity=Some(256) event_queue_dropped=Some(0)
- `journal_and_state_bounded`: true — journal_bytes=50151 journal_lines=14 state_dir_bytes=69834 profiles_bytes=658
- `profiles_schema_valid`: true — profiles_path=/tmp/tekmerion-cli-quality-telemetry-1525171-1797886693144-2/state/profiles.json bytes=658

### terminal_restoration

- checks: 7/7
- all_passed: true

- `pty_interactive_completed`: true — code=Some(0) timed_out=false
- `pty_interactive_animated_and_reported`: true — esc=true braille=true verdict=true completion=true
- `pty_terminal_line_restored`: true — ends_with_newline=true
- `pty_no_alternate_screen_or_panic`: true — alternate_screen=false panic=false
- `pty_output_bounded`: true — output_bytes=1729
- `sigint_cancellation_and_cleanup`: true — sigint signal case all checks passed
- `sigterm_cancellation_and_cleanup`: true — sigterm signal case all checks passed

### machine_readable

- checks: 2/2
- all_passed: true

- `all_supported_commands_parse_json`: true — 23/23 parsed; rate=1.0000
- `all_schema_mapped_commands_validate`: true — 13/13 schema mappings valid; rate=1.0000

### presentation

- checks: 11/11
- all_passed: true

- `presentation_semantic_lines_equal`: true — compact/detailed/interactive report the same semantic completion-report lines
- `detailed_adds_information`: true — detailed presentation adds field notes without changing semantics
- `interactive_esc_and_braille`: true — interactive TTY presentation emits ESC animation and a braille spinner
- `compact_and_detailed_no_escape`: true — non-interactive compact/detailed output contains no ESC bytes
- `ascii_fallback_ascii_only`: true — ASCII interactive mode emits ASCII-only output with an ASCII spinner
- `adaptive_tiers_visible`: true — deterministic adaptive tiers and determinate progress bar are rendered
- `completion_transition_present`: true — interactive completion transition is emitted on the event stream
- `narrow_width_bounded`: true — narrow width truncates event lines with an ellipsis and never exceeds the width
- `deterministic_snapshots`: true — repeated renders with fixed events/report are byte-identical
- `spinner_does_not_advance_math`: true — spinner frames change while the mathematical progress text is unchanged
- `stall_no_animation`: true — stall transition has no spinner/bar and states meaningful_progress_stopped=true

### non_tty_environment

- checks: 8/8
- all_passed: true

- `all_cases_exit_zero`: true — cases=12 exit_zero=true
- `zero_escape_bytes_non_tty`: true — total_esc_bytes=0
- `no_braille_non_tty`: true — braille_any=false
- `ascii_cases_ascii_only`: true — all --ascii/NO_COLOR/TERM=dumb/reproducible cases are ASCII-only
- `interactive_degrades_without_animation`: true — all non-TTY interactive cases report mode=human-interactive-disabled
- `narrow_width_bounded`: true — narrow COLUMNS=20 detailed lines are bounded to 20 characters
- `quiet_stderr_empty`: true — interactive --quiet emits no stderr animation/progress
- `all_environment_cases_passed`: true — 12/12 cases passed

### semantic_equivalence

- checks: 3/3
- all_passed: true

- `cli_completion_report_schema_valid`: true — CLI verify JSON validates against tekmerion.completion-report/1
- `direct_uninstrumented_checker_matches_cli_verdict`: true — direct_accepted=true direct_verdict=ACCEPTED cli_verdict=verified
- `silent_instrumentation_projection_equals_cli`: true — semantic projection matches with silent renderer/instrumentation-off execution

### mathematical_observability

- checks: 11/11
- all_passed: true

- `all_documents_have_mathematical_progress`: true — every NDJSON event and the completion report carry mathematical_progress
- `event_and_report_math_fields_match`: true — event and report mathematical_progress objects expose the same field names
- `real_stage_operation_reported`: true — sample_operation="read certificate bytes (stage read, outcome=ok)"
- `real_stage_achievement_reported`: true — sample_achievement="checker stage read accepted: 27209 bytes sha256=5588fc0294cdb346fffb477b70c955518eee3cc1a9e5ada6c5ff2afa471ed2fe"
- `determinacy_reported`: true — at least one certificate event reports determinacy=determinate
- `report_final_achievement`: true — completion report exposes the final verified achievement
- `stall_fault_injection_sets_progress_stopped`: true — delay/stall fault injection emits stall with progress_stopped and threshold
- `spinner_and_stall_never_advance_math`: true — spinner-only frames do not advance math; stall has no spinner/bar
- `reuse_unavailable_with_reason`: true — execution_reuse.decision="reused"
- `reuse_journal_unavailable_with_reason`: true — reused run journal events report mathematical_progress unavailable with reason
- `task_target_unavailable_with_reason`: true — task metadata summary reports no proof obligations

### eta_calibration

- checks: 4/4
- all_passed: true

- `holdout_executions_available`: true — total_samples=3 holdout_samples=1 runs=3
- `evaluation_metrics_measured`: true — duration_available=true mae_ms=Some(11.657) mean_abs_relative_error=Some(0.1527) interval_coverage=Some(1.0)
- `evaluation_deterministic`: true — evaluate_heldout output is byte-identical across two calls
- `sample_count_limitation_disclosed`: true — note="held-out sample count is 1 (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty"

### cancellation

- checks: 14/14
- all_passed: true

- `timeout-budget_timeout_exit_resource_exhausted`: true — exit_code=Some(8)
- `timeout-budget_timeout_verdict_resource_exhausted`: true — verdict=Some("resource-exhausted")
- `timeout-budget_timeout_not_mathematical_disproof`: true — mathematical_disproof must be false on budget exhaustion
- `sigint_signal_exit_interrupted`: true — exit_code=Some(7) timed_out=false
- `sigint_signal_verdict_interrupted`: true — verdict=Some("interrupted")
- `sigint_signal_not_mathematical_disproof`: true — mathematical_disproof must be false on interruption
- `sigint_signal_journal_recorded`: true — run journal directory recorded before exit
- `sigterm_signal_exit_interrupted`: true — exit_code=Some(7) timed_out=false
- `sigterm_signal_verdict_interrupted`: true — verdict=Some("interrupted")
- `sigterm_signal_not_mathematical_disproof`: true — mathematical_disproof must be false on interruption
- `sigterm_signal_journal_recorded`: true — run journal directory recorded before exit
- `pause-boundary_pause_exit_zero`: true — exit_code=Some(0)
- `pause-boundary_pause_schema_paused`: true — schema=Some("tekmerion.run-pause/1")
- `pause-boundary_pause_resumable`: true — pause document carries a supported resume command

### replay

- checks: 5/5
- all_passed: true

- `journal_present_and_events_parsed`: true — journal_present=true events=14 parse_error=""
- `journal_events_schema_valid`: true — every recorded journal event validates against tekmerion.execution-event/1
- `deterministic_replay`: true — replay_error=None
- `replay_event_count_matches`: true — event_count=Some(14) journal_events=14
- `replay_has_completed_phases`: true — replay reconstruction records completed phases

### renderer_containment

- checks: 5/5
- all_passed: true

- `error_renderer_degraded`: true — SafeRenderer records degraded=true on a failing renderer
- `error_renderer_projection_equal`: true — failing renderer does not change semantic completion-report projection
- `panic_renderer_degraded`: true — SafeRenderer catches renderer panics and records degraded=true
- `panic_renderer_projection_equal`: true — renderer panic does not change semantic completion-report projection
- `verdict_preserved`: true — verdict remains verified/exit 0 for all renderer modes

### pipe_safety

- checks: 5/5
- all_passed: true

- `closed_pipe_exit_zero`: true — exit_code=Some(0)
- `closed_pipe_no_panic`: true — closed pipe stdout does not panic
- `dev_full_exit_zero`: true — exit_code=Some(0)
- `dev_full_no_panic`: true — write failure on stdout does not panic
- `slow_consumer_renderer_contained`: true — degraded=true report_unchanged=true verdict=verified

### diagnostics

- checks: 5/5
- all_passed: true

- `case_not_found`: true — exit_code=Some(3) expected_exit=3 code=Some("not-found") schema_valid=true diagnostic_complete=true recovery_command_valid=true next_actions=true suggestion_ok=true
- `case_unknown_command`: true — exit_code=Some(4) expected_exit=4 code=Some("unknown-operation") schema_valid=true diagnostic_complete=true recovery_command_valid=true next_actions=true suggestion_ok=true
- `case_unknown_command_suggestion`: true — exit_code=Some(4) expected_exit=4 code=Some("unknown-operation") schema_valid=true diagnostic_complete=true recovery_command_valid=true next_actions=true suggestion_ok=true
- `case_unsupported_jobs`: true — exit_code=Some(5) expected_exit=5 code=Some("unsupported") schema_valid=true diagnostic_complete=true recovery_command_valid=true next_actions=true suggestion_ok=true
- `case_invalid_presentation`: true — exit_code=Some(2) expected_exit=2 code=Some("invalid-input") schema_valid=true diagnostic_complete=true recovery_command_valid=true next_actions=true suggestion_ok=true

### agent_contract

- checks: 8/8
- all_passed: true

- `capabilities_schema_and_inventory_valid`: true — schema_ok=true inventory_ok=true quality_schema_present=true
- `capabilities_authority_and_determinism`: true — authority_ok=true deterministic=true
- `machine_readable_help_complete`: true — commands_present=true verify_options_notes_related_exit_codes=true
- `shell_completion_scripts_available`: true — shells=bash,zsh,fish ok=true
- `schema_list_includes_quality_schemas`: true — schema_count=50 quality_schemas_valid=true
- `verify_schema_reference_available`: true — exit_code=Some(0) available=Some(true) command=Some("verify")
- `summary_and_fields_preserve_semantics`: true — full_verdict=Some("verified") summary_verdict=Some("verified") fields_verdict=Some("verified")
- `bounded_output_control`: true — exit_code=Some(0) stdout_bytes=467 schema=Some("tekmerion.truncated-output/1")

## Environment matrix

| Case | Exit | ESC out/err | Braille | stdout ASCII | max stderr chars | Passed |
|---|---|---|---|---|---|---|
| interactive-non-tty | 0 | 0/0 | false | false | 80 | true |
| interactive-ci | 0 | 0/0 | false | false | 80 | true |
| interactive-no-color | 0 | 0/0 | false | false | 80 | true |
| interactive-ascii-flag | 0 | 0/0 | false | true | 80 | true |
| interactive-ascii-env | 0 | 0/0 | false | true | 80 | true |
| interactive-reduced-motion-flag | 0 | 0/0 | false | false | 80 | true |
| interactive-reduced-motion-env | 0 | 0/0 | false | false | 80 | true |
| interactive-non-interactive | 0 | 0/0 | false | false | 80 | true |
| interactive-reproducible | 0 | 0/0 | false | true | 80 | true |
| interactive-term-dumb | 0 | 0/0 | false | true | 80 | true |
| detailed-narrow-ci | 0 | 0/0 | false | true | 20 | true |
| interactive-quiet | 0 | 0/0 | false | false | 0 | true |

## ETA calibration

- source: evaluate_heldout on a ProfileStore populated by real tekmerion verify executions
- runs: 3
- profiles: 1
- total samples: 3
- train samples: 2
- holdout samples: 1
- minimum holdout target: 10
- sample_count_sufficient: false
- duration MAE: 11.657
- relative error: 0.153
- interval coverage: 1
- resource-exhaustion Brier: 0
- limitation: held-out sample count is 1 (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty

## Limitations

- target_profile=debug: startup/first-feedback/overhead were measured on the debug binary; the release-profile target is not verified by this run
- held-out sample count is 1 (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty
- Visual refinement is assessed from automated terminal rendering checks; no human aesthetic/design review, screenshot comparison or cross-terminal matrix was performed.
- Accessibility is assessed from non-TTY escape/ASCII/narrow/reduced-motion/CI/NO_COLOR checks; no screen-reader live-region, contrast or cross-platform terminal audit was performed.
- Operational resilience is measured on one Linux host with timeout/signals/pause/stall hooks; no multi-OS, filesystem-failure, daemon, or long-duration soak test was performed.
- The `fault-injection` Cargo feature build is not exercised here; deterministic test hooks (TEKMERION_TEST_PHASE_DELAY_MS, --stall-ms, --timeout, SIGINT/SIGTERM, --pause-after) are used.
- Agent usability is measured from schema/help/completion/discovery and token-control checks; no external agent end-to-end task benchmark was run.

## Notes

- All measurements were produced offline against the compiled tekmerion binary on this host; temporary state directories under the system temp dir are used and removed.
- Timing values are host-dependent and report their iteration count; debug/release profile is recorded in environment.target_profile.
- Machine-readable validity validates every selected command's stdout against a committed schema where one exists and records parse-only reasons otherwise.
- Semantic equivalence compares CLI JSON against direct uninstrumented refcheck::diagnose and against execute_verification with a silent renderer; journal/telemetry construction still occurs in execute_verification.
- No Python runtime, network, new dependency or repository mutation is used by the harness.

