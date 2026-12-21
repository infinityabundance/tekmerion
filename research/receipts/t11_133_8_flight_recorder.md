# T11.133.8 — Mathematical flight recorder completion, idempotent reuse and critical-path view (receipt)

- **Task:** T11.133.8 — flight-recorder commands (`runs status|wait|events|explain`, deterministic `latest`/`previous`), additive journal events, idempotent equivalent-request detection/reuse explanation, bounded async wait/reconnect, and an honest Unicode/ASCII critical-path tree in the native Rust CLI.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `e2f90ae1` ("T11.133.7: add self-explaining diagnostics and obstruction intelligence"). Working-tree changes only; nothing committed, pushed, switched or amended.
- **Language/authority:** native Rust only; no new dependency, no Python invoked by the CLI, no network. No trusted component or verdict path was expanded (the verdict remains `crate::native::check` / `crate::native::lrat::check` via `refcheck`). Changes are in `src/bin/tekmerion.rs`, `src/tools/{flight_recorder,execution_event,observability,verify,cli_contract,cli_discovery,cli_support,mod}.rs`, schemas and tests.
- **No `.py` touched:** `git status --short` contains no `.py` file (`git-status.txt`). Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`) and answer text were never opened or listed; `research/axis-a/proof-consultations.jsonl` remains 0 lines (`proof-consultations-lines.txt`).
- **Measurement directory:** `research/receipts/t11_133_8-measurements/` (all changed/added files and measurement blobs are below 8,388,608 bytes; see §6 and `blob-sizes.txt`).

## 1. Files changed / added

Modified:
- `src/bin/tekmerion.rs` — `runs` now dispatches `list|inspect|status|wait|events|explain|resume|replay|compare|stop`; deterministic `latest`/`previous` selectors are accepted by inspect/replay/compare/stop/resume/status/wait/events/explain; `--critical-path` on inspect/status/wait/explain; `--since` composes with status/explain/events (and keeps list/inspect semantics); `--limit`/`--cursor` paginate `runs events` and remain refused on single-document commands; `verify`/`check` accept documented `--recompute` and `--force` aliases and forward them through `--detach`; human renderers honor `--ascii`/`--reproducible` for the critical-path tree.
- `src/tools/flight_recorder.rs` (new) — selector resolution, run status/wait/events/explain builders and renderers, journal-time wait polling, critical-path discovery/blocking selection/tree rendering, request-equivalence lookup (running duplicate detection, verified-evidence integrity checks, policy/spec comparison), reuse/recompute explanation builders, and receipt-hash verification/recomputation helpers.
- `src/tools/verify.rs` — request fingerprint extension in `spec_json` (schema/tool version/checker authority/semantics, options, policy, dependencies digest, assumptions digest, input digest); idempotent reuse path creating a durable new run id/journal with `evidence.reused`; equivalent-running refusal; recomputation explanation; additive journal events `dependency.resolved`/`dependency.changed`, `discovery`/`obstruction`, and `execution_reuse` metrics on verdict/commit events; evidence-bundle member digests added to detected dependencies; selector-aware resume/inspect/compare/replay; inspect critical-path attachment; human inspect reuse display.
- `src/tools/execution_event.rs` — `Progress`, `Eta` and `Resources` gained canonical `to_json` helpers used by status/explain (no schema change to existing fields).
- `src/tools/observability.rs` — `CompletionReport` carries additive `execution_reuse` and `from_json` reconstruction for the reuse path; report serialization includes `execution_reuse` when present; existing verdict/exit behavior unchanged.
- `src/tools/cli_contract.rs` — summary/field selection/schema-reference/AI-contract support for the new run documents and `execution_reuse`; `--recompute`/`--force` documented in flags and support matrix.
- `src/tools/cli_discovery.rs`, `src/tools/cli_support.rs` — help/command/schema inventory updates for the new run subcommands/output schemas, `execution_reuse`/request fingerprint schemas, and completion scripts.
- `src/tools/mod.rs` — registers `flight_recorder`.
- `schemas/tekmerion.execution-event.v1.json` — additive event-kind enum values (`dependency.resolved`, `dependency.changed`, `evidence.reused`, `discovery`, `obstruction`); existing event fields unchanged.
- `schemas/tekmerion.completion-report.v1.json` — additive `execution_reuse` object property (reused/recomputed, reasons, source evidence digests, matched components, checks, differences, avoided execution time).

Added:
- `schemas/tekmerion.run-status.v1.json` (`tekmerion.run-status/1`)
- `schemas/tekmerion.run-wait.v1.json` (`tekmerion.run-wait/1`)
- `schemas/tekmerion.run-events.v1.json` (`tekmerion.run-events/1`)
- `schemas/tekmerion.run-explain.v1.json` (`tekmerion.run-explain/1`)
- `schemas/tekmerion.critical-path.v1.json` (`tekmerion.critical-path/1`)
- `schemas/tekmerion.execution-reuse.v1.json` (`tekmerion.execution-reuse/1`)
- `schemas/tekmerion.request-fingerprint.v1.json` (`tekmerion.request-fingerprint/1`)
- `tests/t11_133_8_flight_recorder.rs` (5 integration tests)
- `research/receipts/t11_133_8_flight_recorder.md` and `research/receipts/t11_133_8-measurements/**`

No `research/rust-port-inventory.{json,md}` change was needed: `target/debug/port_inventory --check` remains green (`port-inventory-check.txt`).

## 2. Implementation summary

### 2.1 Flight-recorder commands and journal

- `runs status <id|latest|previous> [--critical-path]` emits `tekmerion.run-status/1` from recorded `meta.json`, `events.ndjson` and `result.json`: durable run id/correlation id, status, current/last phase, last event/sequence, progress/ETA/resources from the last recorded event, elapsed, verdict/exit/outcome, result presence, journal path/sha256, PID liveness (sampled only for running/paused runs), resume honesty (`paused` boundary resume supported; mid-stage partial checkpoint explicitly not supported), suggested bounded wait command, and explicit `unavailable` reasons for every null.
- `runs wait <id|latest|previous> --timeout <ms|s> [--critical-path]` performs bounded polling over the state directory (no subprocess watcher, no indefinite block; timeout capped at 3,600,000 ms; explicit run ids wait up to min(timeout, 2s) for a detached child's first durable meta). Outcomes are structured: `completed`/`paused`/`stopped` exit 0, `timeout` exit 8 (`timed_out=true`), `interrupted` exit 7 (`interrupted=true`), `stale-process` exit 7.
- `runs events <id|latest|previous> [--since <seq|nms|ns>]` emits `tekmerion.run-events/1` with total/returned counts, journal digest, canonical `tekmerion.execution-event/1` entries, deterministic `--limit`/`--cursor` pagination, `--summary`/`--fields`/`--max-output-bytes`/`--artifact-ref` (events replaced by a journal/artifact ref), and NDJSON row streaming.
- `runs explain <id|latest|previous> [--critical-path]` emits `tekmerion.run-explain/1` answering why the run reached its outcome from recorded events/result only: phase timeline (first/last sequence/elapsed, event counts/kinds; active only when the run is running), obstructions/diagnostics (event errors + diagnostic/stall/obstruction events + completion-report diagnostic), discoveries, resources (budget, peak memory, peak RSS sampled in events, last event resources), verdict/guarantees (verdict/reason, guarantees, checker, obligations, evidence, execution_reuse, receipt hash), next actions, and explicit `unavailable` reasons when a result or event has not been recorded yet.
- Journal/record events added (schema additive): dependency snapshot/change (`dependency.resolved` / `dependency.changed` with dependency list, digest, missing/stale counts and changed entries), `discovery` on a verified authoritative verdict, `obstruction` on any non-verified authoritative outcome (carrying the reason code/message), and `evidence.reused` on reuse runs. Existing phase/resource/verdict events are unchanged in shape.
- Deterministic selectors: `latest` is newest by `(started_unix_ms, run_id)`; `previous` is the one before it; missing `previous` or empty `latest` fails closed with `not-found` (exit 3); ambiguous prefixes fail closed with `invalid-input` (exit 2) and candidate ids; no first-match guessing. Durable run ids, detached reconnection over the state dir, cancellation (`stop`) and paused boundary resume keep their existing semantics (`t11_130_observability` still passes except the pre-existing host-memory doctor assertion).

### 2.2 Idempotent equivalent-request detection and reuse

Request equivalence is a canonical fingerprint (`tekmerion.request-fingerprint/1`) stored as the run spec/digest: operation, target identity, target kind, input digest, semantics/tool version/checker authority/event+report schema, options (timeouts/memory/CPU/stall/cache-explain), policy (`native-checker-v1`, independent checker required, no partial verification, jobs/max-attempts, config-identity note), dependencies (canonical dependency entries digest; evidence-bundle members included), and assumptions (claim roles/transition/chain digest, or explicit `available=false` for target kinds with no assumption ledger). Any component difference changes the spec digest and fails closed to recomputation.

- Running duplicate: an equivalent `running` run whose PID is alive is reported with `refused` (exit 5), `detail.reason_code=equivalent-run-in-progress`, the existing run id/pid/status and a bounded `runs wait` recovery; no duplicate run is created.
- Reuse: only `completed` + `verified` evidence is considered. Before reuse, the source `result.json` must parse as `tekmerion.completion-report/1`, record `verified`, a performed independent check (certificate integrity intact for certificates), persisted evidence, a matching journal sha256, a successful journal replay with the same verdict/reason, a valid receipt hash matching canonical report content, and a canonical spec matching the current request. The source is preferred non-reused and newest deterministically. A new durable run id/journal is created with `run.started` + `evidence.reused` + `commit_evidence` + `verdict` events and a reconstructed completion report whose `execution_reuse` names the source run, receipt/journal digests, matched fingerprint, integrity checks and avoided source execution time; no verification worker runs and no profile sample is fabricated.
- Recomputation: every non-reused run records `execution_reuse` with `decision=recomputed`, reasons, considered run id and component differences. Changed input, changed option, changed claim assumptions, changed bundle member dependency, corrupt/stale result or journal, and policy mismatch are each reported with the differing component(s). `--recompute`/`--force` force recomputation even when evidence exists and record `recompute_requested=true` plus the equivalent source id. Explicit `runs resume` and paused runs bypass reuse.

### 2.3 Critical-path view

`--critical-path` on `runs explain`/`runs status`/`runs wait`/`runs inspect` attaches `tekmerion.critical-path/1`: root target node plus recorded dependency nodes (from `result.evidence.dependencies` or the `dependency.*` journal event), checker-stage nodes (from `phase.completed` stage/outcome metrics), claim-role nodes (from `obligation.*` events) and task coverage-row nodes (from `research/axis-a/coverage.csv`), with state `established|active|pending`, source/provenance on every node, `blocking` flag, first pending non-root node as `blocking_dependency` when the verdict is not verified, and `blocking_dependency=null` when verified. Nodes are bounded to 128; no dependency/stage/role/coverage data yields `available=false` with a reason instead of an invented path. The human tree uses Unicode box drawing by default and ASCII connectors with `--ascii`/`--reproducible`; it emits no ANSI escape sequences, caps lines to the detected terminal width (COLUMNS/ioctl, default 80) and works on non-TTY/CI/narrow terminals.

### 2.4 Support / deferred matrix

| Capability | Status | Notes |
|---|---|---|
| `runs status/wait/events/explain` | supported | schemas `run-status/1`, `run-wait/1`, `run-events/1`, `run-explain/1` |
| `latest`/`previous` selectors | supported | deterministic `(started_unix_ms, run_id)`; missing/ambiguous fail closed |
| Bounded `runs wait --timeout` | supported | timeout exit 8, interrupted exit 7, stale-process exit 7; capped at 3,600,000 ms |
| `--since` on run events/status/explain | supported | sequence number or `<n>ms`/`<n>s` elapsed; `runs list --since` keeps Unix-ms semantics |
| `--limit`/`--cursor` | supported on `runs list` and `runs events`; refused (exit 5) on single-document status/wait/explain/inspect | existing contract preserved |
| `--summary`/`--fields`/`--max-output-bytes`/`--artifact-ref`/NDJSON | supported | bounded/truncation markers, artifact refs, field selection |
| Journal discoveries/obstructions/dependency changes | supported | additive event kinds; existing events unchanged |
| Idempotent verified reuse + explanation | supported | only verified evidence passing integrity/policy checks |
| Equivalent running request | refused, not duplicated | reports existing run id/pid/status |
| Explicit recomputation | supported | `--recompute` / `--force`, recorded in report/journal |
| Corrupt/stale evidence or policy mismatch | never reused | fail-closed recomputation with reasons/differences |
| Mid-stage partial checkpoint | deferred/not supported | paused stage/role boundary resume preserved; no partial claim |
| Unavailable dependency data | honest unavailable | `available=false` with reason; no invented path |
| Critical-path timing/leverage prediction | not claimed | tree is structural from recorded data only |
| `--recompute` on explicit `runs resume` | not applied | resume restores the stored run/spec semantics |

## 3. Resources, builds and tests (actual outputs)

`free -g` before measurements (`free-g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          98          19           0           9          27
Swap:            125         125           0
```

Capped build (`cargo-build.txt`):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin tekmerion
cap.sh: preflight memory available_gb=27 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
cap.sh: group=2326906 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.028
```

(The binary was already up to date from the test build; the wrapper and preflight are recorded verbatim.)

Required combined capped test command (`cargo-test-combined.txt`):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_133_8_flight_recorder --test t11_133_7_obstruction_intelligence --test t11_133_6_plan_estimator --test t11_133_4_ai_contract --test t11_133_1_cli_discovery
cap.sh: preflight memory available_gb=27 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
t11_133_1_cli_discovery: test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.14s
t11_133_4_ai_contract: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.60s
t11_133_6_plan_estimator: test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
t11_133_7_obstruction_intelligence: test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s
t11_133_8_flight_recorder: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.42s
cap.sh: group=2327029 rc=0 sampled_group_peak_rss_kb=82640 max_process_vmhwm_kb=35960 elapsed_s=3.898
```

Existing `t11_130_observability` suite (`cargo-test-t11_130.txt`):

```
cap.sh: preflight memory available_gb=27 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
test t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats ... FAILED
test result: FAILED. 11 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.95s
cap.sh: group=2328529 rc=101 sampled_group_peak_rss_kb=75352 max_process_vmhwm_kb=34260 elapsed_s=1.237
```

The single failure is the pre-existing host-memory doctor assertion at `tests/t11_130_observability.rs:1504` (`left: 1, right: 0`): the host has ~27 GiB available and the existing doctor 3×16G gate (48 GiB) warns/fails on this host. Doctor thresholds, decisions and existing tests were not changed. All other 11 tests in that suite pass.

New acceptance test coverage (`tests/t11_133_8_flight_recorder.rs`, 5 tests):
- flight-recorder commands, deterministic selectors, fail-closed missing/ambiguous resolution, schema validation, `--since`/pagination/`--summary`/`--fields`/`--max-output-bytes`/`--artifact-ref`/NDJSON composition, journal event validation and reuse/event facts;
- refused-certificate journal/explain/critical-path blocking identification (`stage:parse`), Unicode/ASCII/reproducible trees, narrow-terminal line cap, and synthetic unavailable critical-path honesty;
- reuse/recompute explanations for equivalent verified evidence, explicit `--recompute`/`--force`, changed input, changed timeout option, changed claim assumptions, changed evidence-bundle member dependency;
- equivalent-running refusal without duplication, corrupt result/journal non-reuse and recovery, and policy-mismatch non-reuse with named differences;
- bounded wait timeout (exit 8), interrupted wait (exit 7 via SIGINT), and detached-run wait/reconnect completion.

## 4. CLI demonstrations (actual saved outputs)

All under `research/receipts/t11_133_8-measurements/`:
- `cli-verify-first.json` (exit 0): fresh verification, `execution_reuse.decision=recomputed`, reason `no equivalent verified evidence recorded in ...`.
- `cli-verify-reused.json` (exit 0): equivalent repeated verification, `execution_reuse.decision=reused`, `source_run_id=run-1797850150190-7dbbef202cb2`, `execution_avoided_ms=4.498`, matched fingerprint and integrity checks present; journal has 4 events including `evidence.reused` and `verdict`.
- `cli-verify-changed-option.json` (exit 0): same target with `--timeout 1s`, `execution_reuse.decision=recomputed`, `differences=[{"component":"timeout_ms","current":1000,"previous":null}]`.
- `cli-verify-refused.json` (exit 6): truncated certificate yields `verdict=inconclusive`, `diagnostic_code=TKM-E0501`, journal contains `obstruction` and stage events.
- `cli-runs-status.json` / `cli-runs-status.txt` (exit 0): `tekmerion.run-status/1`, completed/verified, phase `finalize`, `last_event=verdict`, result present, journal sha256, resume partial-checkpoint honesty, unavailable process-liveness reason.
- `cli-runs-wait.json` (exit 0): `tekmerion.run-wait/1`, `outcome=completed`, `terminal=true`, `timed_out=false`, `waited_ms=0.353`, `timeout_ms=2000`.
- `cli-runs-events-since.json` (exit 0): `tekmerion.run-events/1`, `event_count=14`, `returned_count=12`, `since=sequence>=2`; events validate against `tekmerion.execution-event.v1.json`.
- `cli-runs-compare.json` (exit 0): `tekmerion.run-compare/1` for `previous` vs `latest`.
- `cli-runs-explain-blocked.json` (exit 0): `tekmerion.run-explain/1`, `verdict=inconclusive`, `diagnostic_code=TKM-E0501`, phase timeline, obstruction events, next actions, `critical_path.available=true`, `blocking_dependency=stage:parse`, `node_count=11`.
- `cli-runs-explain-blocked.txt` (Unicode tree) and `cli-runs-explain-blocked-ascii.txt` (ASCII connectors) show `[BLOCKING pending] checker stage parse` and `blocking dependency: stage:parse`; `cli-runs-explain-blocked-narrow.txt` (`COLUMNS=32`, `NO_COLOR=1`) shows bounded tree lines with no ANSI escapes.
- `cli-runs-inspect-critical.json` (exit 0): `runs inspect latest --critical-path` includes the critical-path object and matches schema.
- `schema-list.json`: committed schema listing; `capabilities.json`: the capabilities inventory lists all seven new schema ids (`run-status`, `run-wait`, `run-events`, `run-explain`, `critical-path`, `execution-reuse`, `request-fingerprint`) with `present=true`/`matches_canonical=true`.

Schema validation is exercised inside `tests/t11_133_8_flight_recorder.rs` via `schema_validate::validate_file` for `tekmerion.execution-event.v1.json`, `tekmerion.completion-report.v1.json`, `tekmerion.execution-reuse.v1.json`, `tekmerion.run-status.v1.json`, `tekmerion.run-wait.v1.json`, `tekmerion.run-events.v1.json`, `tekmerion.run-explain.v1.json`, and `tekmerion.critical-path.v1.json` (including every journal event line and the reused report).

## 5. Governance tools (actual, saved)

- `target/debug/port_inventory --check` (`port-inventory-check.txt`): `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=486788 markdown_bytes=50975`.
- `target/debug/python_runtime_gate --root . --list-exceptions` (`python-runtime-gate.txt`): `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16`.
- `target/debug/receipt_lint` (`receipt-lint-pre.txt` before this receipt and `receipt-lint.txt` after writing): pre-write output `receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`; post-write output is recorded verbatim in `receipt-lint.txt`.
- `schema-list.json` lists 36 committed schema files; 35 report `valid_json=true` and one pre-existing file (`schemas/tekmerion.engine-prediction.v1.json`, not touched by this task) reports `parse_error: duplicate object key "outcome"`. All seven new schemas are valid JSON and match their canonical ids.

## 6. Blob sizes and honest limits

- `blob-sizes.txt` lists every changed/added source, schema, test, receipt and measurement file sorted by size. All are below 8,388,608 bytes (verified: no line has a size >= 8388608; the largest measurement file is `capabilities.json` at 68,850 bytes and the largest changed source file is `src/tools/verify.rs` at 226,559 bytes).
- All demo/measurement state directories lived under `/tmp`, not in the repository; no `.bench/` artifact was written or committed. No `.py` file was modified.
- Reuse is deliberately conservative: only completed verified reports whose report schema, verdict, independent check, certificate integrity (for certificates), persisted journal digest, journal replay, receipt hash and canonical request spec all match are reused; older/partial reports without the new fingerprint fields recompute fail-closed with the differing components named. `execution_avoided_ms` is the source run's recorded `duration_ms`, not a fabricated estimate.
- The equivalent-running refusal requires the recorded PID to be alive; a dead process whose meta still says `running` is reported by `runs wait` as `stale-process` (exit 7) rather than claimed complete.
- Critical-path blocking selection is structural (first recorded pending dependency/stage/role/coverage row), not an optimality or timing prediction; when no dependency/stage/role/coverage data exists the document reports `available=false` with the reason. Stage nodes for not-attempted stages after a refusal are recorded as pending from the actual checker stage events.
- The critical-path tree contains no color, animation or ANSI escapes; line width follows the existing terminal-width probe (`COLUMNS`/ioctl, default 80; clamped 20–240) and the node list is capped at 128. Narrow-terminal output truncates with `...` rather than overflowing.
- The pre-existing `t11_130_observability` host-memory doctor failure remains unchanged and is reported honestly; no thresholds or existing tests were changed.
- No commit, push, branch switch or amend was performed; changes remain uncommitted for the orchestrator.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
