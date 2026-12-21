# T11.134.13 — Acceptance audit of the CLI priority list (receipt)

- **Task:** T11.134.13 (P1) — audit the existing CLI priority list (token-efficient field selection, contextual recovery commands, measured CLI overhead, optional interactive inspector as a P2 deferred decision, and composition of flight recorder/reuse/critical-path features), record pass/gap with measurements, make only targeted fixes, and avoid adding a new subsystem unless genuinely required.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `3c09a987` ("T11.134.12: fresh-agent usability benchmark across eight scenarios").
- **Authority / scope:** native Rust, JSON and Markdown only. No new crate dependency, no network, no new verdict path or trusted component. The verification verdict remains `crate::native::check` / `crate::native::lrat::check` via `refcheck`. No `.py` file was created, edited, renamed or deleted (`python-files-status.txt`, 0 bytes from `git status --porcelain -- '*.py'`). Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`) and answer text were not opened. `research/axis-a/proof-consultations.jsonl` remains 0 lines (`proof-consultations-lines.txt`).
- **Measurements:** `research/receipts/t11_134_13-measurements/`. Repository history was not modified by this task; the working tree is left for orchestrator verification and publication.

## 1. Audit matrix (priority item -> status, evidence, gaps, fix/deferral)

| Priority item | Status | Evidence (exact files/lines/tests/commands) | Gaps found | Targeted fix or deferral |
|---|---|---|---|---|
| 1. Token-efficient field selection (`--summary`, `--fields`, `--max-output-bytes`, `--detail`, `--limit`, `--cursor`, `--since`, `--artifact-ref`) | **fixed** | New tests `tests/t11_134_13_cli_acceptance_audit.rs:131` (`t11_134_13_token_efficient_selection_bounds_and_contract_audit`) and `:603`; existing `t11_133_4_ai_contract.rs` (5 passed), `t11_133_9_evidence_intelligence.rs` (6 passed), `t11_134_8_hardening_schema_lifecycle.rs` (7 passed); spot checks `cli-audit-spotchecks.txt`. Actual bounds: `impact` full 70,422 B -> `--summary` 13,215 B (obstructions 3 items, 55 omitted); `runs events --summary` retains `next_sequence`/`last_event_id`; NDJSON row `--fields sequence,event` emits 14 rows; `--max-output-bytes 512` emits 428 B valid `tekmerion.truncated-output/1` with artifact ref; `--artifact-ref` result ref carries matching `receipt_hash`. | (a) `--fields` on NDJSON row streams failed for row fields because the envelope was field-selected first; (b) `impact --summary` shrank only 0.6% and dropped required schema fields; (c) `runs events --summary` omitted incremental-polling fields; (d) `runs inspect --since <seq>` used `runs` Unix-ms parsing and returned 0 events; (e) `verify/check --since` was silently ignored on non-NDJSON; (f) `--artifact-ref` result entry had `sha256: null` and no machine-readable receipt hash; (g) AI-contract matrix omitted `impact`/`evidence`. | `src/tools/cli_contract.rs`: `slim_section_items` at `:1030`, impact summary at `:1183`, run-events summary fields at `:1402`, `emit_ndjson_rows` row-field selection at `:2182`, ai-contract matrix/flag support at `:2431`/`:2509`; `src/bin/tekmerion.rs`: non-NDJSON `--since` refusal at `:1201-1226`, inspect event-since parser at `:1649`/`:2438`; `src/tools/observability.rs`: result ref `receipt_hash`; schemas unchanged for these. `--detail full` verified as the verify/check human presentation control (existing test `t11_133_4_token_efficient_output_controls`; actual verify human detail adds `field_notes:`), and its scope is now stated truthfully in the AI contract; other structured commands already emit their complete document. |
| 2. Contextual recovery commands (`next_actions`, recovery output, human/JSON, `--explain`) | **fixed** | New tests `tests/t11_134_13_cli_acceptance_audit.rs:375` (`t11_134_13_contextual_recovery_commands_are_valid_and_executable`) and `:489` (`t11_134_13_paused_and_unsafe_state_recovery_commands`); validator unit test `src/tools/diagnostics.rs:1003` (3 diagnostics unit tests passed); spot checks `cli-audit-spotchecks.txt`. Actual: reused report `rerun_fresh` command is `tekmerion verify tests/fixtures/native/add_comm_8.cert --recompute --state-dir <tmp>/state` and executes to `VERIFIED`; `inspect_source_run` and `what_next.command` include state dir; paused status `resume.command` and `poll.bounded_wait_command` include `--state-dir` and execute successfully; paused explain emits a `resume` next action; `explain --json` missing id uses `tekmerion diagnostics --search resource_exhaustion` in both `recovery_command` and `fix_input`; resource-exhausted memory report suggests a valid `--memory-limit` rerun command. | (a) Reused completion report labelled `rerun_fresh` but supplied `runs inspect` (wrong command); (b) `next_actions` for error responses ignored the validated context-derived `recovery_command` and always suggested `tekmerion help verify`; (c) paused status/explain recovery commands omitted `--state-dir` (invalid in a custom state dir) and run-explain had no paused recovery action; (d) `validate_recovery_command` did not know `runs status/wait/events/explain/prune`, `--timeout`/`--critical-path`/`--retain`, or `verify/check --recompute/--force`. | `src/tools/observability.rs`: `inspect_recovery_command` at `:1576`, `rerun_recovery_command` at `:1604`, context-aware `next_actions` via `next_actions_for_with_context` at `:1938`/`:2400`/`:2827`; `src/tools/cli_contract.rs`: `next_actions_for_with_context` at `:412` using validated context/inspect commands and `fix_input`/capabilities/diagnostics context; `src/tools/flight_recorder.rs`: `state_dir_recovery_suffix` at `:72`, status `resume`/`poll` with validation and `no_command_reason` at `:697`/`:711`, paused/running explain actions at `:1928`; `src/tools/diagnostics.rs`: validator extensions at `:667`/`:732`; `schemas/tekmerion.run-status.v1.json`: additive/nullable `bounded_wait_command` and optional `no_command_reason` at `:86`/`:95`, baseline regenerated (`tests/t11_134_8_support/schema_baseline.json`). Resource/evidence/attempt safety is preserved: memory suggestions refuse infeasible limits and unknown host memory, interrupted resume requires persisted journal + safe run id, commands with unsafe state paths are withheld with an explicit reason, and `--jobs`/`--max-attempts` values other than 1 remain refused. Human renderer displays the validated `what_next` command in detailed mode and JSON carries the full action list; `--explain` carries `reused_from`/outcome explanation. |
| 3. Measured CLI overhead (target `<1%`, release LLVM OOM limitation) | **gap (deferred to T11.130.13)** | Existing receipts: `research/receipts/t11_133_10_cli_quality.md:51`/`:67`/`:155-166` (7-iteration debug mean **1.084%**, median 1.15%, `meets_target=false`; release build failed with `rustc-LLVM ERROR: out of memory` under the 8G cap); `research/receipts/t11_133_10-cli-scorecard.md:73`/`:140-148`/`:166`/`:220` (responsiveness 90 capped, target not met); `research/receipts/t11_130-rust-cli-observability.md:199-201` (earlier debug mean 1.239%, release 2.294% on `sub_add_64.cert`); TODO item `TODO.md:1301-1308` (T11.130.13 owns optimization or a representative workload). Current actual re-measurement: `bench-7-iterations.txt` (`target/debug/tekmerion bench --iterations 7 --format json --state-dir <tmp>` under `tools/cap.sh 5G`) over `tests/fixtures/native/sub_add_64.cert` (231,932 B): `overhead_mean_percent=1.11`, `overhead_median_percent=2.1`, `iterations=7`, `meets_target=false`, target 1%. | The `<1%` target is **not met** and is not claimed. Current debug measurement is 1.11% mean (2.1% median); the earlier 1.084% and T11.130 1.239% debug values are consistent in direction. Release profile was not measured: T11.133.10 recorded an LLVM OOM under the 8G cap; no release build was attempted here. The only committed valid fixtures are short (~25 ms debug for `sub_add_64.cert`), so fixed per-run instrumentation cost is not amortised. | Deferred to **T11.130.13** (avoid duplicating its scope): no encoder rewrite or fabricated target claim here. Current measurement recorded honestly; release-profile gap remains open. |
| 4. Optional interactive execution inspector (P2 deferred decision) | **deferred decision (P2)** | Explicit decision: `research/decisions/0031-defer-interactive-tui-inspector.md`. Existing capabilities: `--presentation compact|detailed|interactive` for verify/check human presentation; bounded interactive animation capped at 12 Hz with PTY/terminal-restoration tests in `tests/t11_133_3_presentation_progress.rs` and `tests/t11_133_10_cli_quality.rs`; `runs inspect|status|wait|events|explain|replay|compare` JSON/human output; Unicode/ASCII critical-path tree (`tests/t11_133_8_flight_recorder.rs`); capabilities `--format json`/help discovery (`tests/t11_133_1_cli_discovery.rs`, 8 passed); dependency audit in `research/receipts/t11_133_10_cli_quality.md:123-134` already rejected `ratatui`/`crossterm`. | No full-screen TUI, collapsible interactive tree or theme engine exists; T11.130.15 records the optional TUI work. | **Deferred (P2): not required now.** Existing line-oriented human + JSON/NDJSON inspection and the critical-path tree suffice; no new subsystem or dependency added. Revisit only if live multi-run navigation/collapsible tree interaction is a concrete requirement, the path remains optional TTY-only without changing verdicts/JSON/non-TTY determinism, and PTY tests cover restoration/refresh/fallback. |
| 5. Composition of flight recorder / reuse / critical-path features | **pass (with targeted composition fixes)** | Existing suites all green: `t11_133_8_flight_recorder` (5 passed), `t11_133_9_evidence_intelligence` (6), `t11_134_8_hardening_schema_lifecycle` (7), `t11_134_11_critical_path_eta` (7), `t11_134_12_agent_usability` (2), `t11_134_reuse_safety` (5), `t11_130_observability` (12), `t11_133_10_cli_quality` (6). New test `tests/t11_134_13_cli_acceptance_audit.rs:765` covers discover/plan -> execute -> events/status/wait -> inspect/explain critical path -> reuse (`REUSED`/`reused_from`) -> option-change invalidation -> events incremental `next_sequence` -> compare/replay -> evidence export -> offline check with exact payload -> refused certificate critical-path blocker `stage:parse` -> reuse-guard refusal. New test `:603` verifies `runs events` has no duplicate event ids/payloads, `--since next_sequence` returns 0, and `reuse_guard::refuse_json` rejects reused reports while accepting fresh ones. Spot checks `cli-audit-spotchecks.txt`. | Composition cross-links affected by the defects in items 1–2: reused `rerun_fresh` pointed at inspect; `runs inspect --since <seq>` filtered by elapsed-ms and returned 0; `--no-replay` was ignored because inspect forced replay; paused status/explain recovery omitted state dir. | Fixed in the same targeted changes above; no new subsystem. `runs inspect` retains replay-by-default for compatibility and `--no-replay` now disables it; default inspect no longer hides `replay_matches_result`/stall evidence expected by existing T11.130 tests. |

## 2. Files changed / added

Modified:
- `src/tools/cli_contract.rs` — context-aware `next_actions_for_with_context`; NDJSON row `--fields` selection; impact summary section slimming; run-events summary incremental fields; AI-contract support matrix/flag support for `impact`/`evidence`/`diff`.
- `src/tools/diagnostics.rs` — recovery-command validator recognises the implemented `runs status|wait|events|explain|prune` surface, `--timeout`/`--critical-path`/`--retain`/`--max-bytes`/`--dry-run`, and `verify/check --recompute|--force`; unit tests extended.
- `src/tools/observability.rs` — reused report rerun command (`--recompute`), inspect command with state-dir suffix, context commands in error/report `next_actions`, result artifact reference carries `receipt_hash`.
- `src/tools/flight_recorder.rs` — state-dir-aware validated paused resume/bounded-wait commands with explicit `no_command_reason`; paused/running `runs explain` contextual next actions.
- `src/bin/tekmerion.rs` — `verify/check --since` requires NDJSON; `runs inspect` validates/parses `--since` as sequence/elapsed, requires `--events`, and respects `--no-replay`; top-level `inspect --since` requires `--events`.
- `schemas/tekmerion.run-status.v1.json` — additive optional `no_command_reason` and nullable `bounded_wait_command` (compatible relaxation; baseline regenerated).
- `tests/t11_134_8_support/schema_baseline.json` — regenerated with `target/debug/schema_conformance --root . --write-baseline tests/t11_134_8_support/schema_baseline.json` (50 schema(s)).

Added:
- `tests/t11_134_13_cli_acceptance_audit.rs` — focused acceptance/regression tests for the audit fixes and critical composition checks (5 tests, all passed).
- `research/decisions/0031-defer-interactive-tui-inspector.md` — explicit P2 deferred decision.
- `research/receipts/t11_134_13-cli-acceptance-audit.md` and `research/receipts/t11_134_13-measurements/**`.

No `Cargo.toml`/`Cargo.lock` change; no new dependency; no `.py` change.

## 3. Commands, resources and actual test outputs

Environment (`free-g.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         106          16           1           4          18
Swap:            125         125           0
```

Memory cap: **5G** was the largest permitted cap used for the final build/tests/benchmark (available 17–18 GiB; 3 × 5G = 15G). An 8G request was refused by the mandatory 3× preflight (`cap-8g-refusal.txt`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin tekmerion
cap.sh: REFUSE: available=17G (17825792 kB) < 3x requested cap (8388608 kB; need 25165824 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=17 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=refuse override=0
```

Build (`build-capped-5g.txt`):

```text
$ tools/cap.sh --timeout 900 5G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build -j1 --offline --bin tekmerion
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.03s
cap.sh: group=1628755 rc=0 sampled_group_peak_rss_kb=26728 max_process_vmhwm_kb=26728 elapsed_s=0.051
```

Required regression suites, suite A (`tests-suite-a.txt`, 9 suites, **56 passed; 0 failed**; cap line `preflight ... requested_cap_kb=5242880 ... verdict=allow`, `group=1616007 rc=0`):

```text
$ tools/cap.sh --timeout 900 5G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --no-fail-fast --test t11_134_13_cli_acceptance_audit --test t11_133_1_cli_discovery --test t11_133_4_ai_contract --test t11_133_6_plan_estimator --test t11_133_7_obstruction_intelligence --test t11_133_8_flight_recorder --test t11_133_9_evidence_intelligence --test t11_134_8_hardening_schema_lifecycle --test t11_130_observability
t11_130_observability: test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.11s
t11_133_1_cli_discovery: test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.15s
t11_133_4_ai_contract: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.70s
t11_133_6_plan_estimator: test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
t11_133_7_obstruction_intelligence: test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s
t11_133_8_flight_recorder: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.64s
t11_133_9_evidence_intelligence: test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.58s
t11_134_13_cli_acceptance_audit: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.49s
t11_134_8_hardening_schema_lifecycle: test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.63s
cap.sh: group=1616007 rc=0 sampled_group_peak_rss_kb=411092 max_process_vmhwm_kb=260656 elapsed_s=10.461
```

Required regression suites, suite B (`tests-suite-b.txt`, 4 suites, **20 passed; 0 failed**; cap `requested_cap_kb=5242880 ... verdict=allow`, `group=1623669 rc=0`):

```text
$ tools/cap.sh --timeout 900 5G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --no-fail-fast --test t11_133_10_cli_quality --test t11_134_11_critical_path_eta --test t11_134_12_agent_usability --test t11_134_reuse_safety
t11_133_10_cli_quality: test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.47s
t11_134_11_critical_path_eta: test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
t11_134_12_agent_usability: test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.15s
t11_134_reuse_safety: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.69s
cap.sh: group=1623669 rc=0 sampled_group_peak_rss_kb=370156 max_process_vmhwm_kb=221380 elapsed_s=9.186
```

Diagnostics unit tests (`tests-unit-diagnostics.txt`; cap `requested_cap_kb=5242880 ... verdict=allow`, `group=1619348 rc=0`):

```text
$ tools/cap.sh --timeout 600 5G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --lib diagnostics::tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1332 filtered out; finished in 0.00s
```

New focused test names (`tests/t11_134_13_cli_acceptance_audit.rs`, 5 passed):

- `t11_134_13_token_efficient_selection_bounds_and_contract_audit`
- `t11_134_13_contextual_recovery_commands_are_valid_and_executable`
- `t11_134_13_paused_and_unsafe_state_recovery_commands`
- `t11_134_13_since_no_replay_and_reuse_guard_audit`
- `t11_134_13_composition_cross_links_and_offline_evidence`

Current overhead measurement (`bench-7-iterations.txt`; 7 iterations, debug binary, committed `sub_add_64.cert`, 231,932 bytes; cap 5G allowed):

```text
$ tools/cap.sh --timeout 900 5G -- target/debug/tekmerion bench --iterations 7 --format json --state-dir /tmp/t11-134-13-bench-1J83c9
{"fixture":"/mnt/1tb_kingston/Tekmerion/tests/fixtures/native/sub_add_64.cert","fixture_bytes":231932,"fixture_sha256":"cd107618ddc32644c074f23ed7cfd1d0eba28ef2c348a45f63ca5519cad136c5","instrumentation":"execution-event construction + canonical NDJSON encode + append to events.ndjson + /proc/self/status VmRSS/VmHWM/VmSize sampling capped at 10 Hz per stage","instrumented":{"max_ms":25.75,"mean_ms":25.154,"median_ms":25.134,"min_ms":24.586},"iterations":7,"meets_target":false,"note":"measured wall-clock overhead on this host; single-threaded, one process; no numbers are estimated","overhead_mean_percent":1.11,"overhead_median_percent":2.1,"schema":"tekmerion.benchmark/1","target_percent":1,"uninstrumented":{"max_ms":26.583,"mean_ms":24.878,"median_ms":24.617,"min_ms":24.375},"workload":"refcheck::diagnose over the committed sub_add_64 certificate (9 native stages, CNF/encoding/LRAT replay)"}
cap.sh: group=1626154 rc=0 sampled_group_peak_rss_kb=10812 max_process_vmhwm_kb=11044 elapsed_s=0.386
```

Actual CLI spot checks (`cli-audit-spotchecks.txt`): reused rerun command and paused commands as in the matrix; `runs inspect --events` full events = 14, `--since 5` events = 9 with first sequence 5, default `has(replay)=true`, `--no-replay` `has(replay)=false`; NDJSON row fields emit 14 rows with `{"event":"run.started","sequence":0}` and bad row field exits 2 `invalid-input`/`unknown-field`; `impact` summary 70,422 -> 13,215 bytes, obstructions 3 items / 55 omitted; `events --summary` keys include `next_sequence`, `last_event_id`, `journal_status`; `verify --since` non-NDJSON exits 2 with `reason_code=since-requires-ndjson`; result artifact ref carries the top-level `receipt_hash`; bounded output 428 bytes <= 512 with artifact ref.

## 4. Governance checks (actual outputs)

- Schema conformance (`schema-conformance.txt`, `schema-conformance.json`; rc 0):

```text
schema_conformance: ok (50 schema(s), breaking=0, additive=0)
{"ok":true,"schema_count":50,"breaking_changes":0,"additive_changes":0,"errors":[]}
```

- Port inventory (`port-inventory-check.txt`; rc 0):

```text
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516324 markdown_bytes=50998
```

- Receipt lint (`receipt-lint-before.txt`; rc 0): `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`; after writing this receipt the same native check is recorded in `receipt-lint-after.txt` and reports `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`.
- No `.py` changed: `git status --porcelain -- '*.py'` printed nothing (`python-files-status.txt`, 0 bytes).
- Protected consultation ledger (`proof-consultations-lines.txt`): `0 research/axis-a/proof-consultations.jsonl`.
- Git status before writing this receipt (`git-status.txt`): modified `schemas/tekmerion.run-status.v1.json`, `src/bin/tekmerion.rs`, `src/tools/cli_contract.rs`, `src/tools/diagnostics.rs`, `src/tools/flight_recorder.rs`, `src/tools/observability.rs`, `tests/t11_134_8_support/schema_baseline.json`; added `research/decisions/0031-defer-interactive-tui-inspector.md`, `research/receipts/t11_134_13-measurements/`, `tests/t11_134_13_cli_acceptance_audit.rs`.
- Blob sizes (`blob-sizes.txt`): every changed/added file is below 8,388,608 bytes; the largest is `src/bin/tekmerion.rs` at 184,143 bytes.

## 5. Explicit deferred / unverified items

- **CLI overhead `<1%`:** not met (actual debug mean 1.11%, median 2.1% on the committed `sub_add_64.cert` workload in this audit; previous recorded debug mean 1.084% in `t11_133_10`); release-profile measurement is not claimed because the recorded T11.133.10 release build hit `rustc-LLVM ERROR: out of memory` under the 8G cap. Deferred to **T11.130.13**; no target-met claim is made.
- **Interactive TUI inspector:** explicitly deferred (P2) in `research/decisions/0031-defer-interactive-tui-inspector.md`; existing human/JSON/NDJSON inspection, bounded interactive presentation and critical-path tree are retained; no new TUI/dependency is added. Revisit criteria are recorded in the decision.
- **`--detail` scope:** `--detail full` is verified as the verify/check human-presentation expansion; other structured commands already emit their complete document and `--detail` is documented as such in the AI contract rather than adding per-command presentation variations.
- **`runs inspect --events --replay`:** replay-by-default is preserved for compatibility (existing T11.130 stall/replay tests); `--no-replay` now actually suppresses the replay document, and incremental `runs events` retrieval is verified to return no duplicate event ids or payloads.
- **No release/hardware/agent-benchmark claims:** this audit measured only the local debug CLI and committed fixtures; no release-profile, reference-hardware, external-LLM/human or TUI evaluation was performed.
