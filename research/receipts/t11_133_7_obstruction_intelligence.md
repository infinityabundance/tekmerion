# T11.133.7 — Self-explaining failures and mathematical obstruction intelligence (receipt)

- **Task:** T11.133.7 — five-question self-explaining failures with stable diagnostic codes, resource-exhaustion diagnostic/recovery improvement, and compact obstruction intelligence in `tekmerion explain`.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `683b6ed5` ("T11.133.6: add calibrated CLI execution plan and estimator signals"; the task brief named `11903df6`, but the actual `staging` HEAD at start was `683b6ed5`). Working-tree changes only; nothing committed, pushed, switched or amended.
- **Language/authority:** native Rust only; no new dependency, no Python invoked by the CLI, no network. No trusted component or verdict path was expanded (the verdict remains `crate::native::check` / `crate::native::lrat::check` via `refcheck`). Changes are in `src/bin/tekmerion.rs`, `src/tools/{diagnostics,failure_explain,observability,cli_contract,cli_discovery,cli_support,mod}.rs`, new schemas and tests.
- **No `.py` touched:** `git status --short` contains no `.py` file (`git-status.txt`). Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`) and answer text were never opened or listed; `research/axis-a/proof-consultations.jsonl` remains 0 lines (`proof-consultations-lines.txt`).
- **Measurement directory:** `research/receipts/t11_133_7-measurements/` (all measurement blobs are far below 8,388,608 bytes; see §6 and `blob-sizes.txt`).

## 1. Files changed / added

Modified:
- `src/bin/tekmerion.rs` — `explain --dependencies` parsing; not-found/ambiguous explain errors now carry structured detail and a helpful search command (not-found) or explicit no-command reason (ambiguous); unknown-option errors carry `reason_code`/`flag`/`command`/`phase` detail and a valid `tekmerion help <command>` recovery command; help text and human rendering updated.
- `src/tools/diagnostics.rs` (new) — stable diagnostic code table, class mappings, five-question location document, memory/duration formatting, and the recovery-command policy validator.
- `src/tools/failure_explain.rs` — `tekmerion.obstruction-explanation/1` output with classification, location, known constraints, missing relationship, affected obligations/tasks/negative knowledge, counterexample status, preserved evidence, recovery strategies, confidence/provenance, honest unknown/null reasons, established vs predicted labels, no optimality claim, bounded lists, `--dependencies` committed record/ledger/frontier links, and extended human renderer.
- `src/tools/observability.rs` — `StructuredError` now carries stable `diagnostic_code` + five-question `diagnostic`, optional validated `recovery_command`, and human rendering of all five questions; `CompletionReport` now carries `diagnostic_code` + `diagnostic`, including the resource-exhaustion detail object with context-derived, policy-validated recovery command.
- `src/tools/cli_contract.rs` — `next_actions_for_with_command` (invalid commands withheld; no placeholder command fabricated); `diagnostic_code`/`diagnostic` accepted by `--fields` and verify summary; explain schema reference updated; `--artifact-ref` for `explain` stores the committed record (and nested copies) as a content-addressed artifact and omits inline record data; explain `--summary` reduction; `--dependencies` in AI contract/support matrix.
- `src/tools/cli_discovery.rs` — explain help/options/notes updated; help JSON references the diagnostic code table; interface versions include the new schema ids.
- `src/tools/cli_support.rs` — explain command surface updated; new schemas added to the capabilities inventory; `diagnostic_codes` table added to capabilities; human capabilities text updated.
- `src/tools/mod.rs` — registers `diagnostics`.
- `src/tools/coverage.rs` — no change was needed (existing `load_rows`, `dependency_exploration` and frontier path were reused).
- `schemas/tekmerion.capabilities-cli.v1.json`, `schemas/tekmerion.capabilities-result.v1.json` — additive `diagnostic_codes` property.
- `schemas/tekmerion.completion-report.v1.json` — additive `diagnostic_code` and `diagnostic` properties.
- `research/rust-port-inventory.{json,md}` — regenerated with `port_inventory --write` because the new receipt/measurement files increased `dev/failure_store/store.py` callers_total from 60 to 67; statuses unchanged (all rows keep their existing status).

Added:
- `schemas/tekmerion.cli-error.v1.json` (`tekmerion.cli-error/1`)
- `schemas/tekmerion.diagnostic.v1.json` (`tekmerion.diagnostic/1`)
- `schemas/tekmerion.diagnostic-codes.v1.json` (`tekmerion.diagnostic-codes/1`)
- `schemas/tekmerion.obstruction-explanation.v1.json` (`tekmerion.obstruction-explanation/1`)
- `tests/t11_133_7_obstruction_intelligence.rs` (4 integration tests)
- `research/receipts/t11_133_7_obstruction_intelligence.md` and `research/receipts/t11_133_7-measurements/**`

## 2. Implementation summary

### 2.1 Stable diagnostic code table

`src/tools/diagnostics.rs` defines 34 static codes (`tekmerion.diagnostic-codes/1`, sorted deterministically, never random):

| Range | Count | Mapping |
|---|---:|---|
| `TKM-O0001`–`TKM-O0010` | 10 | outcome classes `VERIFIED` … `INTERNAL_ERROR` |
| `TKM-E0101`–`TKM-E0109` | 9 | error classes `invalid-input`, `not-found`, `unknown-operation`, `refused`, `unsupported`, `inconclusive`, `interrupted`, `resource-exhausted`, `internal` |
| `TKM-E0401`–`TKM-E0403` | 3 | specific reason codes `resource-exhausted-timeout`, `-memory`, `-cpu` (e.g. `TKM-E0402` for memory) |
| `TKM-E0501`–`TKM-E0503` | 3 | specific evidence reason codes `certificate-refused`, `stale-evidence`, `bundle-integrity-refused` |
| `TKM-O1001`–`TKM-O1008`, `TKM-O1099` | 9 | obstruction classes `resource_exhaustion`, `mathematical_residual`, `tactic_failure`, `abstraction_gap`, `semantic_gap`, `assurance_refusal`, `implementation_defect`, `representation_mismatch`, plus `unknown` |

- Every structured CLI error JSON now has top-level `diagnostic_code` and `diagnostic` (schema `tekmerion.diagnostic/1`) answering `what_happened`, `where` (phase/stage/file/branch/dependency/target/operation with per-field `unknown_reasons`), `why` (`reason_code` + obstruction detail), `what_remains_valid` (committed evidence preserved, checkpoint state), and `what_next` (recovery advice, validated command or explicit reason if none, `next_actions`). No `success` field exists in errors or reports.
- Human error rendering includes the same five answers and `diagnostic_code:`; `CompletionReport` JSON/human output includes `diagnostic_code` and the five-question diagnostic for success and failure outcomes.
- Capabilities exposes `diagnostic_codes` (validated by `schemas/tekmerion.diagnostic-codes.v1.json`), the new schema inventory entries, and updated `ai_contract.failure_contract`/`support_matrix`; `help explain` shows `--dependencies` and the established/predicted note; general help/capabilities human output mention the code table.

### 2.2 Resource-exhaustion diagnostic and recovery command

For `RESOURCE_EXHAUSTED` completion reports the diagnostic contains `what_next.resource_exhaustion` with real report values:

- `configured_limit` / `configured_limit_unit` / `configured_limit_human`, `observed_peak_memory_bytes`, `elapsed_ms`, `cpu_time_ms`;
- `kernel_verdict_reached` (false when the independent checker recorded `not-completed` or no verdict) and `kernel_verdict`;
- `mathematical_result: "inconclusive"`, `mathematical_disproof: false`;
- `checkpoint_saved` is `"true"` only when `evidence_persistence.persisted` is true and a run id exists (otherwise `"false"` with a note; the five-question `what_remains_valid` reports `unknown` when no checkpoint was recorded);
- a recovery command derived from actual context: `tekmerion verify <recorded target> --memory-limit <suggested> [--state-dir <recorded custom dir>]` (or `--timeout` / `--cpu-limit`), with the suggested limit computed as `max(2×configured, 2×observed peak, 64 MiB)` (or at least 1000 ms for time/CPU). It is offered only if the target/state path is command-safe, the configured limit is recorded, host available memory is readable and at least the suggested limit, and the generated command passes the supported-CLI-surface validator. Otherwise `command` is `null`, `command_valid=false`, and `no_recovery_command_reason` states why.
- `runs resume` is deliberately **not** offered for resource exhaustion with a changed budget: `cmd_runs` does not accept budget flags and `verify::resume_cli` restores the stored spec/budget (both in files outside the allowed writable scope or existing semantics), so `runs resume <id> --memory-limit …` is an unsupported/invalid command and is rejected by the policy validator. `runs resume <id>` is offered for `INTERRUPTED` only when a persisted run id exists. The offered memory/time recovery command is executed verbatim in the acceptance test and returns `verdict: verified` (exit 0).

Actual demo values (`cli-resource-exhausted-memory.json`, `cli-resource-exhausted-timeout.json`):

| Demo | Code | Resource | Configured | Observed peak / elapsed | Kernel reached | Mathematical | Checkpoint | Offered command |
|---|---|---|---|---|---|---|---|---|
| memory 1K | `TKM-E0402` | memory | `1K` (1024 bytes) | peak 7868416 bytes, elapsed 0.253 ms | false (`not-completed`) | inconclusive | true | `tekmerion verify tests/fixtures/native/add_comm_8.cert --memory-limit 64M --state-dir /tmp/tkm1337-demo-mem` |
| timeout 5ms (50 ms stage delay) | `TKM-E0401` | time | `5ms` | elapsed 50.744 ms | false (`not-completed`) | inconclusive | true | `tekmerion verify tests/fixtures/native/add_comm_8.cert --timeout 1s --state-dir /tmp/tkm1337-demo-timeout` |

### 2.3 Obstruction intelligence (`tekmerion explain`)

`explain <obstruction-id> [--dependencies] [--json]` emits `tekmerion.obstruction-explanation/1` containing: exact `id` (content-address checked), `subject_id`, `classification` (obstruction class, label `established`/`predicted`/`unknown`, reason code, diagnostic code, diagnosis id/relation/source, note), `location` (phase/stage/file/branch/dependency/target/operation + `unknown_reasons`), `known_constraints` (bounded list when `constraints`/`outcome.limit` is committed), `missing_relationship` (from recorded `outcome.residual`/`observation.named_gap`/`named_residual`/`refusal`/`outcome.violation`), `affected_obligations`, `affected_tasks` (coverage-matched rows plus recorded task ids, bounded), `affected_negative_knowledge`, `counterexample_established` (`true`/`false`/`unknown` + reason/source; `unknown` for all committed records here, never guessed), `existing_evidence_preserved` (`true`/`false`/`unknown` + reason), `recovery_strategies` (policy-validated commands, labelled `predicted` with a no-optimality note), `primary_recovery_command` / `no_recovery_command_reason`, `confidence`/source/reason, `provenance`, `dependencies`, `diagnostic_code`, five-question `diagnostic`, `labels`, `optimality_claimed: false`, `unavailable`, `authority`.

- `--dependencies` includes `record_dependencies` (own record plus linked subject event), `committed_links` (hypothesis links labelled `predicted`, established links labelled `established`), `negative_knowledge`, `target_coverage`, `target_ledger` (via `verify::task_summary_json`, the same committed data as `tekmerion deps <task>`), and `capability_links` from `research/axis-a/coverage-frontier.json` labelled `predicted`; absent capability/frontier matches are `available:false` with a reason.
- Bounded output: `--summary` drops the record and unnecessary arrays; `--fields` selects top-level fields; `--max-output-bytes` emits a valid `tekmerion.truncated-output/1` marker (demo: 512-byte limit on the 17,710-byte document); `--artifact-ref` stores the record as a content-addressed `obstruction_record` artifact and removes inline record copies while remaining schema-valid; single-document `--limit`/`--cursor` remain refused (exit 5) as before.
- Unknown ids fail closed with `not-found` (exit 3), `TKM-E0102`, and the helpful command `tekmerion diagnostics --search <selector>`; ambiguous prefixes fail closed with `invalid-input` (exit 2), `TKM-E0101`, `detail.reason_code=ambiguous-prefix`, candidate ids, and no recovery command (with reason).
- Actual demo highlights: diagnosis `0180002735f9` → `TKM-O1001` `resource_exhaustion` (established), known_constraints count 1, affected_tasks count 1 (`x86.bignum_madd.BIGNUM_MADD_CORRECT`), counterexample `unknown`, evidence preserved `true`, confidence `high`; residual event `90ad1a7542b` → `TKM-O1002` `mathematical_residual` (established), known_constraints unavailable with reason, missing_relationship recorded `modular-reduction-of-product-plus-addend`; `--dependencies` on `b893cbf384f` reports 2 record dependencies, 2 committed links (both hypothesis → `predicted`), target ledger available for the matched task, and capability links honestly unavailable with a reason.

### 2.4 Support / deferred matrix

| Capability | Status | Notes |
|---|---|---|
| Stable diagnostic code table + capabilities/help exposure | supported | 34 codes; `TKM-E0402` memory example; schema `tekmerion.diagnostic-codes/1` |
| Five-question diagnostic on structured errors (JSON + human) | supported | every error path; nulls carry `unknown_reasons`/reasons |
| Five-question diagnostic on completion reports (incl. explain) | supported | success, inconclusive, resource-exhausted etc. |
| Resource-exhaustion configured limit/peak/elapsed/kernel/mathematical/checkpoint fields | supported | derived from actual report fields; checkpoint true only when persisted |
| Context-derived recovery command validation and refusal | supported | unsupported/invented commands (e.g. `runs resume … --memory-limit`, `--jobs 2`) withheld with reason |
| Obstruction explanation classification/location/constraints/missing relationship/affected tasks | supported | committed fields only; honest null/unknown reasons |
| Counterexample status | honest unknown | no committed field; never inferred |
| `--dependencies` record/links/coverage/task ledger/frontier | supported/partial | real committed data; capability links only on literal frontier-id match, else explicit unavailable |
| `--summary`, `--fields`, `--max-output-bytes`, `--artifact-ref` on explain | supported | pagination on single explanation remains refused by existing policy |
| Unknown / ambiguous obstruction ids | supported / fail closed | exit 3 / exit 2 with stable codes |
| `runs resume` budget override | deferred/unsupported | resume restores stored spec; recovery uses `verify <target> --memory-limit …` |
| Semantic ranking/optimality of obstructions | deferred | explicitly not computed; `optimality_claimed=false` |

## 3. Resources, builds and tests (actual outputs)

`free -g` before measurements (`free-g.txt`):

```
              total        used        free      shared  buff/cache   available
Mem:            125          98          21           0           7          26
Swap:           125         125           0
```

Note: one intermediate capped `cargo check` was refused by `tools/cap.sh` preflight when host available memory dipped to 22/23G (<3×8G = 24G); the refusal was not overridden and the check was rerun after available memory recovered to >=24G and succeeded.

Capped build (`cargo-build.txt`):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin tekmerion
cap.sh: preflight memory available_gb=25 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.23s
cap.sh: group=2010824 rc=0 sampled_group_peak_rss_kb=4173104 max_process_vmhwm_kb=4219748 elapsed_s=11.251
```

Required combined capped test command (`cargo-test-combined.txt`):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_133_7_obstruction_intelligence --test t11_133_6_plan_estimator --test t11_133_4_ai_contract --test t11_133_1_cli_discovery
cap.sh: preflight memory available_gb=26 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
t11_133_1_cli_discovery: test result: ok. 8 passed; 0 failed
t11_133_4_ai_contract: test result: ok. 5 passed; 0 failed
t11_133_6_plan_estimator: test result: ok. 4 passed; 0 failed
t11_133_7_obstruction_intelligence: test result: ok. 4 passed; 0 failed
cap.sh: group=2012677 rc=0 sampled_group_peak_rss_kb=6988668 max_process_vmhwm_kb=405300 elapsed_s=15.062
```

Targeted new-test and unit runs:
- `cargo-test-t11_133_7.txt`: `test result: ok. 4 passed; 0 failed`; `cap.sh: group=2025962 rc=0 sampled_group_peak_rss_kb=33840 max_process_vmhwm_kb=33840 elapsed_s=0.271`.
- `unit-failure-explain.txt`: `test result: ok. 3 passed; 0 failed ... 1322 filtered out`; `cap.sh: group=2011297 rc=0 sampled_group_peak_rss_kb=5189340 max_process_vmhwm_kb=5198760 elapsed_s=26.103`.
- `unit-diagnostics.txt`: `test result: ok. 3 passed; 0 failed ... 1322 filtered out`; `cap.sh: group=2012321 rc=0 sampled_group_peak_rss_kb=9520 max_process_vmhwm_kb=10420 elapsed_s=0.085`.
- `unit-cli-support.txt`: `test result: ok. 3 passed; 0 failed ... 1322 filtered out`; `cap.sh: group=2012390 rc=0 sampled_group_peak_rss_kb=48924 max_process_vmhwm_kb=26824 elapsed_s=0.188`.

Existing `t11_130_observability` (`cargo-test-t11_130.txt`):

```
test t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats ... FAILED
test result: FAILED. 11 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.95s
cap.sh: group=2025413 rc=101 sampled_group_peak_rss_kb=70428 max_process_vmhwm_kb=33916 elapsed_s=1.240
```

The single failure is the pre-existing host-memory doctor assertion (`tests/t11_130_observability.rs:1504`: `left: 1, right: 0`). `target/debug/tekmerion doctor --format json` reports `summary {'exit_code': 1, 'fail': 0, 'ok': 14, 'warn': 1}` because host available memory (about 26 GiB) is below the existing 48 GiB 3×16G doctor gate. Doctor thresholds, decisions and existing tests were not modified.

Schema validation is exercised inside `tests/t11_133_7_obstruction_intelligence.rs` (`schema_validate::validate_file`) for: `tekmerion.cli-error.v1.json`, `tekmerion.diagnostic.v1.json`, `tekmerion.diagnostic-codes.v1.json`, `tekmerion.obstruction-explanation.v1.json`, `tekmerion.completion-report.v1.json`, `tekmerion.capabilities-cli.v1.json` and `tekmerion.capabilities-result.v1.json`; `schema-list.json` shows the committed schema count `29` with all new schemas valid JSON.

## 4. CLI demonstrations (actual saved outputs)

All under `research/receipts/t11_133_7-measurements/`:
- `cli-explain-diagnosis.json` (17,710 bytes): `explain 0180002735f9 --json`; schema-valid `tekmerion.obstruction-explanation/1`; `TKM-O1001`; `classification.resource_exhaustion` `established`; `known_constraints` count 1; `affected_tasks` count 1; `counterexample_established=unknown`; `existing_evidence_preserved=true`; `confidence=high`.
- `cli-explain-diagnosis-deps.json` and `cli-explain-resource-deps.json`: `--dependencies` outputs; `record_dependencies` count 2, `committed_links` count 2 (hypothesis links labelled `predicted`), `target_ledger.available=true`, `capability_links.available=false` with explicit reason.
- `cli-explain-residual.json`: `explain 90ad1a7542b --json`; `TKM-O1002` `mathematical_residual`; `known_constraints.available=false`, count 0 with reason; `missing_relationship.recorded=true` value `modular-reduction-of-product-plus-addend`; `counterexample_established=unknown`.
- `cli-explain-summary.json`, `cli-explain-bounded.json` (valid `tekmerion.truncated-output/1` marker at 512 bytes; original 17,710 bytes), `cli-explain-artifact-ref.json` (record removed inline; `obstruction_record` artifact ref with sha256; schema-valid), `cli-explain-human.txt` (all five questions and honest unknowns in human form).
- `cli-error-unknown-id.json` (exit 3, `not-found`, `TKM-E0102`, command `tekmerion diagnostics --search definitely-unknown`), `cli-error-ambiguous.json` (exit 2, `invalid-input`, `TKM-E0101`, `ambiguous-prefix`, multiple candidates, no command with reason), `cli-error-unknown-option.json` (exit 2, `TKM-E0101`, command `tekmerion help verify`) plus matching `.stderr.txt` human outputs.
- `cli-resource-exhausted-memory.json` (exit 8; `TKM-E0402`; values in §2.2) and `cli-resource-exhausted-timeout.json` (exit 8; `TKM-E0401`).
- `schema-list.json`: schema listing includes the new schemas and `valid_json=true` for every committed schema.

## 5. Governance tools (actual, saved)

- `target/debug/port_inventory --check` (`port-inventory-check.txt`): `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=486788 markdown_bytes=50975` (after `--write` refreshed callers_total for the new files; statuses unchanged).
- `target/debug/python_runtime_gate --root . --list-exceptions` (`python-runtime-gate.txt`): `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16`.
- `target/debug/receipt_lint` (`tool-receipt-lint-pre.txt`, and `tool-receipt-lint.txt` after this receipt was written): `receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`.

## 6. Blob sizes and honest limits

- `blob-sizes.txt` lists every changed/added source, schema, test, receipt and measurement file sorted by size. All are below 8,388,608 bytes: largest listed file is `research/rust-port-inventory.json` at 486,788 bytes, largest changed source file is `src/tools/cli_discovery.rs` at 162,616 bytes (`src/tools/failure_explain.rs` is 86,753 bytes), and the largest measurement log is `cargo-test-combined.txt` at 50,943 bytes.
- All demo/measurement state directories lived under `/tmp`, not in the repository; no `.bench/` artifact was committed. `--artifact-ref` demo artifact also lived under `/tmp/tkm1337-artifact`.
- `explain` reports `counterexample_established: "unknown"` for the committed records because no counterexample field exists; it never infers one. Capability links from the frontier graph are labelled `predicted` and are not claimed as observed causes; no optimality claim is made.
- Resource-exhaustion recovery is a single suggested command validated against the supported CLI surface; for memory it also checks currently available host memory and withholds a command with a reason when host state is unknown or the suggested limit is not feasible. `runs resume` cannot change a stored budget in this codebase, so it is not offered for resource exhaustion.
- The pre-existing doctor host-memory failure remains unchanged and is reported honestly; no thresholds or existing tests were changed.
- No commit, push, branch switch or amend was performed; changes remain uncommitted for the orchestrator.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
