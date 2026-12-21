# T11.134.12 — Agent usability benchmark with fresh-agent scenarios (receipt)

- **Task:** T11.134.12 (P1) — measure fresh-agent usability for discovery in one invocation, failure understanding in one structured diagnostic, incremental event retrieval with no duplicate payloads, equivalent verification reuse, option-change invalidation, blocking-dependency lookup, interruption recovery and offline evidence validation; report tool calls, output bytes, unnecessary recomputations, elapsed time and incorrect agent decisions.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging` (working tree only; no commit, push or branch operation performed).
- **Authority:** native Rust, JSON and Markdown only. The benchmark is diagnostic only and **not on the verification verdict path**; the verdict remains `crate::native::check` / `crate::native::lrat::check` via `refcheck`. No new crate dependency was added; `Cargo.toml` only sets `opt-level = 3` for the already-existing `sha2` package in the dev/test profiles so the checker-binary identity hash does not miss the existing 100 ms first-feedback gate. No network was used. No `.py` file was created, edited, renamed or deleted (`python-files-status.txt` is empty). Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`) and answer text were never opened. `research/axis-a/proof-consultations.jsonl` remains 0 lines (`proof-consultations-lines.txt`).
- **Measurements:** `research/receipts/t11_134_12-measurements/` (raw JSON/Markdown and command outputs).

## 1. Files changed / added

Modified:
- `Cargo.toml` — existing-package profile overrides `[profile.dev.package.sha2] opt-level = 3` and `[profile.test.package.sha2] opt-level = 3`. Rationale: at opt-level 0 the existing `sha2` crate hashes the ~21.5 MB checker binary at ~80 MB/s, pushing `verify` first feedback above the existing 100 ms target in `t11_133_10_cli_quality`; the override changes no reuse identity, logic, dependency or schema and restored the target (`cli-quality-fast.json`: `first_feedback.median_ms=26.304`, `target_ms=100`, `meets_target=true`).
- `src/tools/cli_support.rs` — adds `tekmerion.agent-usability/1` (`schemas/tekmerion.agent-usability.v1.json`, role `output`) to the capabilities schema inventory and the human schema list.
- `src/tools/mod.rs` — declares `pub mod agent_usability;`.
- `tests/t11_134_8_support/schema_baseline.json` — regenerated with `target/debug/schema_conformance --root . --write-baseline tests/t11_134_8_support/schema_baseline.json` (50 schema(s); one-line baseline diff).

Added:
- `src/tools/agent_usability.rs` — bounded, deterministic native-Rust harness module. It models the fresh agent as a deterministic scripted policy (no LLM, no network, no Python) and runs real `tekmerion` CLI subprocesses in isolated temporary `HOME`, `TEKMERION_STATE_DIR` and working directories with an empty isolated `PATH`. It records per-scenario `invocations`, `stdout_bytes`, `stderr_bytes`, `output_bytes`, `unnecessary_recomputations`, wall-clock `elapsed_ms` (observed via `std::time::Instant`), `incorrect_agent_decisions` + details, checks, evidence and per-call invocation log, plus totals; `render_markdown` renders JSON/Markdown. Diagnostic only.
- `src/bin/agent_usability_bench.rs` — CLI entry point (`--repo`, `--bin`, `--timeout-ms`, `--measurements-dir`, `--measurements-json`, `--measurements-md`); writes JSON and Markdown or prints JSON.
- `schemas/tekmerion.agent-usability.v1.json` — additive versioned schema `$id` `tekmerion.agent-usability/1`; declares the environment, simulated-agent honesty object, eight scenario results, totals, limitations and notes.
- `tests/t11_134_12_agent_usability.rs` — native Rust integration suite (see §5).
- `research/receipts/t11_134_12-agent-usability-benchmark.md` and `research/receipts/t11_134_12-measurements/**`.

## 2. Harness design and simulated-agent honesty

- **Scripted policy, not an LLM:** each scenario executes a fixed minimal CLI command sequence and compares parsed CLI output against explicit deterministic ground truth. The result states `agent_model.kind = deterministic_scripted_agent_policy`, `llm_used=false`, `network_used=false`, `python_invoked=false`, `deterministic=true`, `path_isolated_empty=true`, `external_commands_reachable=false`. This models a fresh agent's minimal command sequence and **cannot substitute for human or LLM usability evaluation**.
- **Isolation:** every scenario creates a fresh temporary sandbox with its own working directory, `HOME`, state directory and empty `PATH` directory; the CLI is never given any external executable (including Python) on `PATH`. Scenario (h) uses a second unrelated sandbox with its own working directory, `HOME` and state directory for the offline check.
- **Real measurements only:** every count, byte, exit code and decision is derived from a real `tekmerion` subprocess run. `elapsed_ms` is measured wall-clock on this host via `std::time::Instant` and labelled as observed; decisions and pass/fail results do not depend on timing. The test suite re-runs the measurement and asserts that normalized decisions, checks, counts and evidence are identical across runs.
- **Metric definitions:** `invocations` = CLI subprocess calls; `output_bytes = stdout_bytes + stderr_bytes`; `unnecessary_recomputations` = recomputations observed where reuse was expected (or rendering-only change caused recompute); `incorrect_agent_decisions` = failed ground-truth decisions with explicit details.
- **Negative/mixed decisions included:** (d) additionally removes a verified source run from the temp state and asserts the next equivalent request is refused for reuse with an explicit reason and recomputes; (f) adds a cold-plan control that must report unavailable dependency/timing fields as null with reasons rather than fabricate them; (h) integration tests separately assert tampered portable evidence is rejected as `INVALID_EVIDENCE` (not a mathematical disproof).

## 3. Actual harness run and results

Command (actual, captured in `harness-stderr.txt` / `harness-stdout.json`; outputs written to `agent-usability.json` and `agent-usability.md`):

```text
target/debug/agent_usability_bench --repo . --bin target/debug/tekmerion --measurements-dir research/receipts/t11_134_12-measurements
wrote /mnt/1tb_kingston/Tekmerion/research/receipts/t11_134_12-measurements/agent-usability.json
wrote /mnt/1tb_kingston/Tekmerion/research/receipts/t11_134_12-measurements/agent-usability.md
```

Summary printed to stdout (`harness-stdout.json`):

```json
{"all_passed":true,"scenarios_passed":8,"scenarios_total":8,"schema":"tekmerion.agent-usability/1","totals":{"all_passed":true,"elapsed_ms":553.66,"incorrect_agent_decisions":0,"invocations":25,"output_bytes":560382,"scenarios_failed":0,"scenarios_passed":8,"scenarios_total":8,"stderr_bytes":0,"stdout_bytes":560382,"unnecessary_recomputations":0}}
```

Environment recorded in `agent-usability.json`: `os=linux`, `arch=x86_64`, `target_profile=debug`, `tool_version=0.5.7`, `binary_bytes=21547600`, `binary_sha256=7042719844a738f83e9a1dc30b4babec15381969f1e8356598c6f90d431d2b43`, `available_memory_bytes=20997922816`, `available_parallelism=16`, `isolated_home=true`, `isolated_state=true`, `isolated_working_directory=true`.

### 3.1 Scenario table (from `agent-usability.json`)

| Scenario | Pass | Invocations | Output bytes | Unnecessary recomputations | Elapsed ms (observed) | Incorrect decisions |
|---|---:|---:|---:|---:|---:|---:|
| `discovery_one_invocation` | pass | 1 | 74,387 | 0 | 17.188 | 0 |
| `failure_understanding_one_diagnostic` | pass | 1 | 15,489 | 0 | 30.028 | 0 |
| `incremental_event_retrieval` | pass | 5 | 80,226 | 0 | 83.913 | 0 |
| `equivalent_verification_reuse` | pass | 3 | 53,376 | 0 | 120.737 | 0 |
| `option_change_invalidation` | pass | 3 | 52,963 | 0 | 114.556 | 0 |
| `blocking_dependency_lookup` | pass | 3 | 54,551 | 0 | 52.250 | 0 |
| `interruption_recovery` | pass | 7 | 181,507 | 0 | 95.905 | 0 |
| `offline_evidence_validation` | pass | 2 | 47,883 | 0 | 39.083 | 0 |
| **Total (8/8 passed)** | **pass** | **25** | **560,382** | **0** | **553.660** | **0** |

`stdout_bytes=560,382`, `stderr_bytes=0`. Elapsed values are observed on this host (wall-clock via `std::time::Instant`); they are not deterministic thresholds and vary between runs. All 8 scenarios and all checks passed; `incorrect_agent_decisions=0`, `unnecessary_recomputations=0`.

### 3.2 Scenario evidence (actual values from `agent-usability.json` evidence objects)

- **(a) `discovery_one_invocation`** — 1 call `capabilities --json`; `capabilities_stdout_bytes=74387` under bound `131072`; `operations_count=21`; `required_commands_checked=11` (all present); `schemas_count=36` with all present/canonical and `agent_usability_schema_listed=true`; `python_invoked=false`, `network_used=false`; `capabilities_schema_id=tekmerion.capabilities-cli/1`.
- **(b) `failure_understanding_one_diagnostic`** — 1 call `verify` on a locally constructed truncated certificate; exit 6; `outcome_class=INVALID_EVIDENCE`, `verdict=inconclusive`, `mathematical_disproof=false`, `diagnostic_code=TKM-E0501`; reason present, recovery present, `next_actions=[repair_or_replace_evidence, rerun]`; completion-report and diagnostic schemas valid.
- **(c) `incremental_event_retrieval`** — pause at `parse` -> `runs events` (`paused_event_count=4`, `paused_next_sequence=4`) -> `runs resume` -> `runs events --since 4` -> `runs events --since 18`; `incremental_event_count=14`, `incremental_returned_count=14`, `terminal_event_count=0`, `terminal_returned_count=0`; `duplicate_event_ids=0`, `duplicate_payload_digests=0`, `overlap_with_paused_ids=0`, `overlap_with_paused_payloads=0`; run-events and execution-event schemas valid.
- **(d) `equivalent_verification_reuse`** — fresh run `VERIFIED`/`recomputed`; equivalent repeat `REUSED`/`reused`, `reused_from_matches_source=true`, `independent_check_performed_this_run=false`, `no_checker_stage_executed=true`; negative control removes the source run directory -> next run `VERIFIED`/`recomputed` with `stale_source_reason_explicit=true`; `unnecessary_recomputations=0`; schemas valid.
- **(e) `option_change_invalidation`** — baseline `VERIFIED`/`recomputed`; `--timeout 5000` -> `VERIFIED`/`recomputed` with `semantic_changed_components=["timeout_ms"]`, `semantic_timeout_named=true`; rendering-only `--ascii` -> `REUSED`/`reused`, `rendering_reused_from_source=true`, `rendering_recomputed=false`; `unnecessary_recomputations=0`.
- **(f) `blocking_dependency_lookup`** — setup failed run `INVALID_EVIDENCE`; one `runs explain latest --critical-path --json` query (`blocking_query_invocations=1`, `setup_invocations=1`) returns `blocking_dependency=stage:parse`, `blocking_note_present=true`, `blocking_node_evidence_supports_stage=true`; cold-plan availability control (`availability_control_invocations=1`) reports `cold_dominant_available=false`, `cold_dominant_id_is_null=true`, `cold_critical_path_available=false`, `cold_critical_point_is_null=true`, `cold_reason_present=true` (no fabricated dependency/timing).
- **(g) `interruption_recovery`** — pause at `parse` (`pause_schema=tekmerion.run-pause/1`); status and explain report paused with null verdict (`paused_status_reported=true`); resume completes in place (`resumed_verdict=verified`, `resumed_outcome_class=VERIFIED`, `resumed_same_run_id=true`); events before=4, new=14, inspect=18; `duplicate_event_ids=0`, `duplicate_payload_digests=0`, `no_event_loss=true`; committed fixture `sha256` unchanged and `resume_certificate_integrity_intact=true`.
- **(h) `offline_evidence_validation`** — 2 calls: `evidence export` (`export_integrity_ok=true`, `payload_included=true`, `payload_bytes=27209`, `verdict_issued_by_export=false`) and `check --offline` in an unrelated temp working directory with `offline_exit_code=0`, `offline_verdict=verified`, `offline_outcome_class=VERIFIED`, `offline_reused_from_null=true`, `offline_certificate_intact=true`, `offline_isolated_state_created=true`, `offline_state_distinct_from_export=true`.

## 4. Simulated-agent honesty and limitations

The result's `agent_model` and the Markdown result (`agent-usability.md`) explicitly state:

- The "fresh agent" is a deterministic scripted command policy; no LLM, human evaluation or network was used. It models a minimal command sequence and cannot substitute for human or LLM usability evaluation.
- All measured values come from real `tekmerion` CLI subprocess invocations; timing is observed wall-clock on this host and varies between runs, while decisions/counts/pass-fail are deterministic.
- The harness uses small committed native certificate fixtures plus a locally constructed truncated certificate; no heavy proof builds were performed.
- Discovery output is bounded at 131,072 bytes for this benchmark; a larger contract would fail the bounded-output decision rather than being truncated.
- Offline validation in the harness measures valid exported evidence acceptance; tampered-evidence rejection is exercised separately by `tests/t11_134_12_agent_usability.rs` (real CLI: `INVALID_EVIDENCE`, `mathematical_disproof=false`, repair action present).
- Only eight focused scenarios are measured; broad open-ended agent tasks, multi-step planning and human comprehension are out of scope.

## 5. Tests (actual results)

New suite `tests/t11_134_12_agent_usability.rs` — 2 tests:
1. `t11_134_12_agent_usability_all_eight_scenarios_and_deterministic_decisions` — runs the harness twice; validates the schema; asserts all 8 scenarios IDs/order, every check passed, zero incorrect decisions/unnecessary recomputations, per-scenario assertions for (a)–(h) including bounded discovery, structured failure diagnostic, no duplicate event ids/payloads, reuse/invalidation decisions, stale-source refusal, blocking dependency from evidence, cold unavailable honesty, pause/resume/no loss/committed fixture unchanged, offline acceptance; asserts totals (`invocations=25`, `output_bytes` sum, `scenarios_passed=8`); renders Markdown; compares normalized decisions/checks/counts/evidence across the two runs.
2. `t11_134_12_agent_usability_binary_writes_artifacts_and_offline_tamper_is_rejected` — runs `agent_usability_bench` writing JSON+Markdown, validates the JSON schema and honesty fields, checks harness/bench sources contain no Python invocation, and uses the real CLI in isolated temp dirs to assert valid portable evidence is accepted offline while tampered evidence is rejected with exit 6, `INVALID_EVIDENCE`, `mathematical_disproof=false` and `repair_or_replace_evidence`.

Capped test command and actual result (`tests-required-capped-6g.txt`; the 7G request was refused by the mandatory 3× preflight at capture time because available memory was 19G, as recorded in `cap-7g-refusal-build.txt`):

```text
tools/cap.sh --timeout 900 6G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --test t11_134_12_agent_usability --test t11_133_10_cli_quality --test t11_133_8_flight_recorder --test t11_134_reuse_safety --test t11_134_8_hardening_schema_lifecycle --test t11_130_observability
t11_130_observability: test result: ok. 12 passed; 0 failed
t11_133_10_cli_quality: test result: ok. 6 passed; 0 failed
t11_133_8_flight_recorder: test result: ok. 5 passed; 0 failed
t11_134_12_agent_usability: test result: ok. 2 passed; 0 failed
t11_134_8_hardening_schema_lifecycle: test result: ok. 7 passed; 0 failed
t11_134_reuse_safety: test result: ok. 5 passed; 0 failed
cap.sh: group=1522060 rc=0 sampled_group_peak_rss_kb=196984 max_process_vmhwm_kb=42688 elapsed_s=10.824
```

Total: 37 passed, 0 failed across the six suites.

## 6. Resources and repository checks (actual outputs)

- Build (`build-capped-6g.txt`; 7G refusal in `cap-7g-refusal-build.txt`):

```text
tools/cap.sh --timeout 900 6G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build -j1 --offline --bin tekmerion --bin agent_usability_bench --bin schema_conformance --bin port_inventory
Finished `dev` profile [unoptimized] target(s) in 0.26s
cap.sh: group=1521856 rc=0 sampled_group_peak_rss_kb=25128 max_process_vmhwm_kb=25128 elapsed_s=0.282
```

- `free -g` (`free-g.txt`, captured at final governance-check time; the harness result records the value observed during the measurement run):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         106          12           1           8          18
Swap:            125         125           0
```

- Schema conformance (`schema-conformance.txt`, full JSON `schema-conformance.json`):

```text
schema_conformance: ok (50 schema(s), breaking=0, additive=0)
```

- Port inventory (`port-inventory-check.txt`):

```text
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516324 markdown_bytes=50998
```

- No `.py` changed (`python-files-status.txt` is 0 bytes; command `git status --porcelain -- '*.py'` printed nothing).
- Protected consultation ledger (`proof-consultations-lines.txt`): `0 research/axis-a/proof-consultations.jsonl`.
- Blob sizes (`blob-sizes.txt`): all changed/added files are below 8,388,608 bytes; the largest is listed in that file.
- Receipt lint (`receipt-lint-after.txt`): native `target/debug/receipt_lint` output after writing this receipt.
- Existing quality benchmark regression check (`cli-quality-fast.json` / `cli-quality-fast.md`): `first_feedback.median_ms=26.304`, `target_ms=100`, `meets_target=true`; `startup.median_ms=0.413`, `meets_target=true`.

## 7. Limitations / honest blockers

- The simulated agent is a deterministic scripted policy, not an LLM or human; its results measure minimal CLI command sequences and cannot replace human/LLM usability evaluation.
- Elapsed times are observed on this host and vary; only decisions, counts, byte totals at the decision level and pass/fail are deterministic.
- The 7G cap requested by the task brief was refused by the mandatory 3× preflight during final capture because available memory was 19G. The recorded final build and test runs used a 6G cap (largest preflight-allowed cap at the time; tests peak RSS 196,984 KB). The earlier compilation of the same tree under a 7G cap succeeded, but the committed evidence files are the 6G-captured runs above.
- The harness measures the valid offline-evidence flow; tampered-evidence rejection is covered by the integration test rather than the harness scenario to keep scenario (h) at the required 1–2 calls.
- Acceptance "pushed/mirrored" is left to the orchestrator; this task made no commit, push or branch operation.
