# T11.133.3 — Presentation levels, semantic mathematical progress and adaptive animation vocabulary (receipt)

- **Task:** T11.133.3 — three presentation views over one execution state, truthful semantic mathematical progress in execution events/completion reports, adaptive animation vocabulary with deterministic/environment/PTY containment, and native Rust tests. No Python runtime, no network, no new dependency, no trusted-component expansion.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `8192d0b5` ("T11.133.9: add evidence impact, coverage intelligence and portability"). Working-tree changes only; nothing committed, pushed, switched or amended.
- **Authority:** the verdict remains the independent native checker (`crate::native::check` / `crate::native::lrat::check` via `refcheck`). Presentation and renderers never alter verdicts or event semantics; `SafeRenderer` contains renderer errors/panics. `.py` files were never opened or modified. Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`) and answer text were never opened or listed; `research/axis-a/proof-consultations.jsonl` remains 0 lines (`proof-consultations-lines.txt`).
- **Measurement directory:** `research/receipts/t11_133_3-measurements/` (all changed/added source, schema, test, receipt and measurement blobs are below 8,388,608 bytes; see `blob-sizes.txt`).

## 1. Files changed / added

Modified:
- `src/bin/tekmerion.rs` — global `--presentation compact|detailed|interactive` selector (also `--presentation=<value>`) with fail-closed validation (conflicting values, interactive with machine formats or `--summary`/`--fields`, compact with `--verbose`/`--detail full`, unsupported commands), wiring into `VerifyOptions`, help text.
- `src/tools/observability.rs` — `Presentation`, `AdaptiveTier` and deterministic `adaptive_tier(elapsed_ms)`; `RenderOptions::detect_for`/`effective_presentation`/`mode_name`/`fixed_width`; compact/detailed/interactive human report rendering with semantic fields in every view; `CompletionReport.mathematical_progress` (additive JSON/from_json/schema); `HumanRenderer` adaptive vocabulary (braille spinner with ASCII fallback, fractional-cell determinate progress bars, live RSS sparklines, hierarchical phase activity lines, completion and stall transitions, bounded width/fit, environment sanitization) and deterministic event-elapsed refresh clock.
- `src/tools/execution_event.rs` — `Determinacy`, `MathematicalProgress` (available, current_operation, why_needed, latest_achievement, determinacy, unavailable_reason, progress_stopped, time_since_meaningful_progress_ms, stall_threshold_ms, stall_note, source); additive top-level event field lifted through `to_json`/`from_json` without changing the struct literal layout used by other modules.
- `src/tools/verify.rs` — `VerifyOptions.presentation`; per-event mathematical progress derived from real checker stages/claim roles/dependency snapshots/bundle checks; explicit unavailable for task-summary and reuse runs; stall events mark `progress_stopped` with threshold/time-since; completion report carries final semantic progress; presentation is not part of the verification request fingerprint.
- `src/tools/cli_contract.rs` — AI-contract flag/support matrix, completion-report field selection and summary key for `mathematical_progress`.
- `src/tools/cli_discovery.rs`, `src/tools/cli_support.rs` — verify/check help, capabilities, and bash completion for `--presentation`; verification notes describe presentation and semantic progress.
- `schemas/tekmerion.execution-event.v1.json` — additive optional `mathematical_progress` object (schema-validated).
- `schemas/tekmerion.completion-report.v1.json` — additive optional `mathematical_progress` object (schema-validated).

Added:
- `tests/t11_133_3_presentation_progress.rs` — seven acceptance tests covering presentation state equivalence/compact default, semantic progress honesty/stall/reuse/task unavailable, adaptive tiers and animation vocabulary, environment/composition/conflict matrix, broken pipe/slow consumer containment, libc PTY interactive/narrow/signal cleanup, and concurrent subprocess determinism/replay.
- `research/receipts/t11_133_3_presentation_progress.md` and `research/receipts/t11_133_3-measurements/**`

No `research/rust-port-inventory.{json,md}` change was needed: `port_inventory --check` remains green (`port-inventory-check.txt`).

## 2. Implementation summary

### 2.1 Three presentation levels over one execution state

- `--presentation compact` is the default (also the default when no option is given). Compact renders essential phase/progress/semantic-mathematics/result lines from the same `ExecutionEvent` and `CompletionReport` data. Detailed (`--presentation detailed`, or `--verbose`/`--detail full` mapping) adds expanded diagnostics, checker authority/detail, certificate digest, assumptions/defeaters, cache/persistence, budget, telemetry unavailable reasons, dependencies, field notes and hierarchical phase activity lines. Interactive (`--presentation interactive`) is the TTY-adaptive animated view; it is only animated on a real TTY and degrades to a clean non-animated view (`mode=human-interactive-disabled`) in CI, non-TTY pipes, `--reduced-motion`, `--non-interactive`, `--reproducible`, `--quiet` and JSON/NDJSON.
- Compact/detailed/interactive render the same completion report semantic lines (verdict, outcome class, target, reason, disproof flag, duration/peak memory, obligations, mathematical progress, telemetry, renderer) and the same event phase/progress/resource/mathematical tokens. Detailed adds information without changing the verdict; interactive adds animation/completion transition without changing semantics.
- Composition and fail-closed conflicts: `--presentation` composes with `--json`/`--ndjson`, `--summary`, `--fields`, `--quiet`, `--ascii`, `--no-color`/`NO_COLOR`, `--reduced-motion`, `--non-interactive`, `--reproducible`; it fails closed (exit 2, structured `invalid-input`) for conflicting repeated values, unknown levels, non-verify/check commands, `interactive` with machine formats or `--summary`/`--fields`, and `compact` with `--verbose`/`--detail full`. Presentation is intentionally excluded from the request fingerprint so switching views does not alter verification reuse semantics.

### 2.2 Truthful semantic mathematical progress

- Every execution event carries additive `mathematical_progress` with `current_operation`, `why_needed`, `latest_achievement`, `determinacy` (`determinate`/`indeterminate`/`unavailable`), `unavailable_reason`, `progress_stopped`, `time_since_meaningful_progress_ms`, `stall_threshold_ms`, `stall_note` and `source`. The completion report carries the same final object; JSON and NDJSON expose the same field names (verified in tests).
- Certificate runs derive operations and achievements from the real nine-stage `refcheck::diagnose_with_control` results (read, parse, digests, cnf, encoding, lrat_grammar, lrat_accept, root, result). Claim runs derive operations/achievements from real validated/checked required roles. Evidence-bundle runs derive from the native member-digest check. Dependency snapshots record a real resolved/changed snapshot achievement. Task metadata summaries and reused-evidence runs execute no new mathematical obligations and are explicitly `available=false` with a reason and `determinacy=unavailable`; no achievement is fabricated. Refused stages do not record an accepted achievement.
- Stall events set `progress_stopped=true`, `stall_threshold_ms` and real elapsed time since the last meaningful progress; the human stall transition prints `stalled: meaningful_progress_stopped=true` without a spinner or progress bar. Spinners advance only as liveness frames and are independent of the mathematical progress fields (tested with unchanged math across changing spinner frames).

### 2.3 Animation vocabulary and adaptive presentation

- Vocabulary: braille spinner with ASCII fallback; determinate fractional-cell progress bar (eighth-block cells, ASCII `#`/`=`/`.` fallback); live `/proc/self/status` RSS sparkline (Unicode blocks, ASCII fallback); hierarchical phase/child activity lines in detailed mode (Unicode `├─`/ASCII `|-`); completion transition (`completion: ...`); stall transition; existing T11.133.8 critical-path tree reused where real. Refresh is capped at 12 Hz via the existing `RefreshLimiter` and all renderer writes are bounded/contained.
- Adaptive tiers (deterministic function of the event's `elapsed_ms`; test thresholds from `adaptive-thresholds.txt`):

| Elapsed | Tier | Behaviour |
|---|---|---|
| `< 150 ms` | `immediate` | no animation; static clean line/result |
| `150 ms – 2 s` | `compact-activity` | compact activity indicator (phase/progress/elapsed/math) |
| `2 s – 30 s` | `phase-progress` | phase/progress/bar/elapsed updates |
| `> 30 s` | `extended` | ETA/resources/current mathematical activity; concurrent worker aggregate if real `worker_count`, otherwise explicit `aggregate=unavailable` |

- Environment/PTY results (`env-matrix.txt` and tests): non-TTY/CI/NO_COLOR/ASCII/reduced-motion/reproducible/narrow outputs contain `0` ESC bytes; `--ascii`/`TERM=dumb`/`--reproducible` outputs are ASCII-only (`nonascii=0`). A real libc PTY run (`posix_openpt` + `TIOCSWINSZ`, short `TEKMERION_TEST_PHASE_DELAY_MS` fault injection) produces ESC animation + braille (or ASCII spinner with `--ascii`), truncated narrow lines, explicit completion, newline terminal restoration, no alternate-screen UI; SIGINT returns exit 7 with restored newline. Broken pipe (`/dev/full`, closed pipe read-end) exits with the authoritative verdict and no panic; a failing writer is contained by `SafeRenderer` without changing the report. Four concurrent verify subprocesses produce bounded, deterministic event/verdict signatures and deterministic journal replay.

### 2.4 Support / deferred matrix

| Capability | Status | Notes |
|---|---|---|
| `--presentation compact\|detailed\|interactive` | supported | compact default; verify/check; fail-closed conflicts |
| All three levels share execution state | supported | same events/report; tests compare semantic state |
| Compact/detailed content | supported | detailed adds diagnostics/dependencies/resources/field notes/hierarchical activity |
| Interactive TTY animation | supported | braille/ASCII spinner, 12 Hz cap, clean degradation off-TTY/CI/reduced/non-interactive |
| Semantic `mathematical_progress` in events/report | supported | additive schema fields; schema-validated |
| Real checker-stage/claim-role/bundle progress | supported | derived from actual results; refused stages/failed checks not claimed |
| Task metadata / reuse progress | explicit unavailable | `available=false` with reason; no fabricated math |
| Stall transition | supported | `progress_stopped`, threshold, time-since, no spinner |
| Fractional progress bars / sparklines / activity tree / completion | supported | Unicode with ASCII fallback; existing critical path reused |
| Adaptive duration tiers | supported | deterministic `elapsed_ms` thresholds; `TEKMERION_TEST_PHASE_DELAY_MS` for fault injection |
| Non-TTY escape containment | supported | 0 ESC bytes in measured non-TTY/CI outputs |
| Terminal restore on catchable termination | supported | PTY SIGINT exit 7 + newline; line clear on Drop |
| Broken pipe / slow consumer | supported | no panic/abort; `SafeRenderer` containment; verdict unchanged |
| Narrow width / ascii / NO_COLOR / TERM=dumb | supported | bounded event lines; ASCII-only fallbacks |
| Live mid-run terminal resize (SIGWINCH) | limited | interactive width is re-read from `COLUMNS`/ioctl per refresh, but no dedicated SIGWINCH handler is installed |
| Concurrent worker aggregate status | unavailable honestly | engine has one sequential worker; shown only if real `worker_count` metric exists |
| Full-screen UI / alternate screen | intentionally not implemented | non-mandatory streaming lines only |

## 3. Resources, builds and tests (actual outputs)

`free -g` before measurements (`free-g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          83          33           0           9          41
Swap:            125         125           0
```

Disk: `/mnt/1tb_kingston` had 46G available (`df -h`); cap 8G preflight passed (`preflight memory available_gb=41 ... verdict=allow`).

Capped build (`cargo-build.txt`, rc 0):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo build --offline --bin tekmerion
cap.sh: group=2846315 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.033
```

New acceptance suite (`cargo-test-t11_133_3.txt`, capped 8G, rc 0):

```
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.72s
cap.sh: group=2846428 rc=0 sampled_group_peak_rss_kb=48568 max_process_vmhwm_kb=33616 elapsed_s=1.759
```

Required combined capped command (`cargo-test-required-combined.txt`, rc 101):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_133_3_presentation_progress --test t11_133_8_flight_recorder --test t11_133_9_evidence_intelligence --test t11_133_1_cli_discovery --test t11_130_observability
Running tests/t11_130_observability.rs
test t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats ... FAILED
test result: FAILED. 11 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.96s
cap.sh: group=2846947 rc=101 sampled_group_peak_rss_kb=56068 max_process_vmhwm_kb=34020 elapsed_s=1.009
```

Cargo stops after that failing binary. Re-run with `--no-fail-fast` over all required suites (`cargo-test-no-fail-fast.txt`, rc 101 only from the same pre-existing failure):

```
Running tests/t11_130_observability.rs
test result: FAILED. 11 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.96s
Running tests/t11_133_1_cli_discovery.rs
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.13s
Running tests/t11_133_3_presentation_progress.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.79s
Running tests/t11_133_4_ai_contract.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.61s
Running tests/t11_133_6_plan_estimator.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
Running tests/t11_133_7_obstruction_intelligence.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s
Running tests/t11_133_8_flight_recorder.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.42s
Running tests/t11_133_9_evidence_intelligence.rs
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.51s
cap.sh: group=2847440 rc=101 sampled_group_peak_rss_kb=113676 max_process_vmhwm_kb=34068 elapsed_s=7.820
```

Unit suites (`cargo-test-unit-observability.txt`, `cargo-test-unit-execution-event.txt`, both rc 0): observability 6 passed / 0 failed (1319 filtered out); execution_event 4 passed / 0 failed (1321 filtered out).

Pre-existing failure reported honestly: `tests/t11_130_observability.rs:1504` expects `doctor` exit code 0, but `doctor.json` (`doctor_rc=1`) reports `summary={"exit_code":1,"fail":0,"ok":14,"warn":1}` and check `memory` `status=warn`, `detail="available 41.8 GiB of 125.5 GiB (3x-16G policy gate ok=false)"` (44853547008 bytes available < 48 GiB). Doctor thresholds, decisions and existing tests were not modified.

## 4. Rendering demos and environment matrix (actual measurements)

- Bounded rendering demos (`demo-compact.txt`, `demo-detailed.txt`, `demo-interactive-nontty.txt`, `demo-interactive-ci.txt`, `demo-interactive-pty.txt`, `demo-ascii.txt`, `demo-no-color.txt`, `demo-narrow-col20.txt`): compact shows essential result + semantic progress; detailed adds field notes/diagnostics/dependencies; interactive non-TTY/CI degrades with `mode=human-interactive-disabled`, no ESC; PTY demo shows ESC animation and completion transition; ASCII/narrow outputs remain bounded and ASCII-only where required.
- `env-matrix.txt` records ESC-byte and non-ASCII-byte counts measured from each output file: all non-TTY/CI/NO_COLOR/reduced-motion/non-interactive/reproducible/ascii/term-dumb outputs have `esc=0`; `demo-ascii`, `env-reproducible` and `env-term-dumb` have `nonascii=0`; the PTY demo has `esc=9` and `nonascii=15`.
- Adaptive thresholds: `adaptive-thresholds.txt` shows the exact `adaptive_tier` implementation (`<150.0`, `<2000.0`, `<30000.0`, else).

## 5. Governance checks (actual outputs)

- `receipt_lint research/receipts` (`receipt-lint.txt`, rc 0): `receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`.
- `port_inventory --check` (`port-inventory-check.txt`, rc 0): `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=486963 markdown_bytes=50975`.
- `python_runtime_gate --root . --list-exceptions` (`python-runtime-gate.txt`, rc 0): `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16` (with the existing recorded exceptions).
- `git status --short` (`git-status.txt`): shows only the modified files listed above plus the new test, receipt and measurement directory; no `.py` files, no protected paths, no commit/push.
- `blob-sizes.txt` lists every changed/added source, schema, test, receipt and measurement file (largest listed entry is `src/tools/verify.rs` at 240,976 bytes); all are below 8,388,608 bytes.

## 6. Honest limits

- Presentation width for non-interactive output is fixed at renderer creation from `COLUMNS`/ioctl; interactive output re-reads width per refresh, but there is no dedicated SIGWINCH handler and no full-screen/alternate-screen UI.
- The engine executes one sequential worker; long-running aggregate/concurrent-worker status is displayed only when a real `worker_count` metric exists and otherwise reports `unavailable` (never invented).
- Task metadata summaries and reused-evidence runs expose no mathematical obligations and report `mathematical_progress.available=false` with an explicit reason.
- PTY tests are bounded with short timeouts and short injected delay; they use libc `posix_openpt` without new dependencies and are serialized inside a single PTY test.
- The pre-existing host-memory doctor assertion in `t11_130_observability` remains unchanged and failing on this host because available memory is below the 48 GiB policy gate; no threshold or existing test was modified.
