# T11.133.4–.5 — AI-native CLI contract, token-efficient output and authoritative outcome classification (receipt)

## 1. Files changed / added

Source and schemas:
- `src/tools/cli_contract.rs` — new module: outcome taxonomy/mapping, `--summary`/`--fields`/`--detail`/`--max-output-bytes`/`--output`/`--artifact-ref`, deterministic cursor pagination, `--since` filters, `--schema` reference, verify contract renderer, per-command support validation.
- `src/tools/mod.rs` — registers `cli_contract`.
- `src/tools/observability.rs` — additive completion-report fields (`schema_version`, `outcome_class`, `outcome_taxonomy`, `guarantees`, `evidence`, `execution`, `next_actions`, optional `explanation`/`artifact_refs`), human outcome rendering, structured-error contract additions (`outcome_class`, `retry_permitted`, `allowed_actions`, `next_actions`, `obstruction`).
- `src/tools/verify.rs` — `VerifyOptions.contract`, contract renderer selection, recorded `--offline`/`--reproducible`/`--non-interactive`/`--jobs`/`--max-attempts` field notes, real dependencies/`--explain`/`--artifact-ref` wiring.
- `src/bin/tekmerion.rs` — new global/command flags, `--json`/`--ndjson` aliases, format-conflict refusal, `--schema`, `--reproducible` env/combination controls, contract-aware emission for verify/runs/search/coverage/explain/diagnostics/inspect/status and routed commands, refusal combinations.
- `src/tools/cli_support.rs`, `src/tools/cli_discovery.rs` — capabilities/help/human help list new flags, semantics, support matrix, outcome taxonomy, schema inventory entry and interface notes.
- `schemas/tekmerion.outcome-taxonomy.v1.json` (new), `schemas/tekmerion.completion-report.v1.json` (additive properties), `schemas/tekmerion.coverage-dashboard.v1.json` (additive `pagination`/`artifact_refs`), `schemas/tekmerion.capabilities-cli.v1.json`, `schemas/tekmerion.capabilities-result.v1.json` (additive `ai_contract`/`outcome_taxonomy`).
- `tests/t11_133_4_ai_contract.rs` (new; 5 tests).

Receipt and measurements:
- `research/receipts/t11_133_4_ai_contract.md`
- `research/receipts/t11_133_4-measurements/**`
- `research/rust-port-inventory.json`, `research/rust-port-inventory.md` regenerated with `port_inventory --write` to keep `--check` green after the source/schema edits (ported statuses unchanged).

No `.py` file was added or modified (`git status --short | grep '\.py'` -> no output, saved in `git-status.txt`). No protected proof/answer path was opened; `research/axis-a/proof-consultations.jsonl` remains 0 lines.

## 2. What is implemented

### 2.1 AI-native flags and compatibility (T11.133.4)

- `--json` and `--ndjson` are accepted global aliases of `--format json` / `--format ndjson`; `--format` behaviour is unchanged. Conflicting aliases (`--json --ndjson`, `--json --format human`) fail closed with `invalid-input` (exit 2).
- `--schema` (flag, no value) on non-`schema` commands emits `tekmerion.schema-reference/1` with the applicable `output_schema`, committed `schema_path` (or `null`/`available=false` for inline documents), and outcome taxonomy path; the existing `schema --schema <id>` selector is preserved. Supplying a value to `--schema` on a non-`schema` command fails closed (exit 2).
- `--non-interactive`, `--offline`, `--reproducible`: accepted globally; recorded in verify `field_notes`; forced no-animation/no-color/ASCII and deterministic ordering controls for reproducible. `--offline` asserts/records that the CLI has no network code path (network behaviour is refused as unknown-operation/no-network surface). `--reproducible` sets `LC_ALL=C`, `LANG=C`, `TZ=UTC`, `TEKMERION_ASCII=1`, `TEKMERION_REDUCED_MOTION=1`, `NO_COLOR=1`; it refuses `--watch`/`--detach`/`--notify`/`--pause-after` and refuses `doctor` (which requires wall-clock `generated_unix_ms`) with `unsupported` (exit 5). Measured fields (`run_id`, `duration_ms`, `peak_memory_bytes`) are never zeroed or faked.
- `--dry-run` remains verify/check semantics; other commands refuse it as an unknown option (exit 2).
- `--timeout` / `--memory-limit`: existing verify/check behaviour unchanged (including `runs resume` inherited budget); other commands refuse them as unknown options (`invalid-input`, exit 2).
- `--jobs` and `--max-attempts` accept only `1` (the real single-worker/single-attempt engine limit); any other value fails closed with `unsupported` (exit 5) and a precise `detail.reason_code` (`unsupported-jobs` / `unsupported-max-attempts`).
- `--explain`: adds a machine-readable `explanation` object (outcome class, semantics, authority note, recovery actions, producibility/reserved note) to verify/check completion reports; other successful commands refuse it (exit 5). Error responses always carry `outcome_class`, `retry_permitted`, `allowed_actions`, `next_actions`, `recovery`, `obstruction` and `detail`.
- Structured failures carry `code`, `exit_code`, `retryable`, `retry_permitted`, `outcome_class`, `message`, `recovery`, `obstruction` (when known), `allowed_actions`, `next_actions`; no `success` boolean exists in reports or errors (tested recursively).
- Token-efficient controls: `--summary`, `--fields <a,b>` (top-level; unknown field fails closed `invalid-input` with `reason_code: unknown-field`; human format refused), `--detail <compact|full>`, `--max-output-bytes <N>` (minimum 256 bytes; on overflow emits valid `tekmerion.truncated-output/1` JSON with `truncated=true`, `limit_bytes`, `original_bytes`, `original_sha256`, `artifact_ref`; full payload written content-addressed under `<state-dir>/artifacts/`; NDJSON/human markers likewise; JSON is never silently cut invalid), `--output <path>` (payload to file, stdout empty), `--limit <N>`/`--cursor <token>` (deterministic context-bound cursor `v1:<offset>:<sha16>`; mismatch fails closed `invalid-cursor`), `--since <seq-or-time>` (verify NDJSON/events sequence or elapsed `<n>ms`/`<n>s`; runs list Unix milliseconds), `--artifact-ref` (completion report certificate/journal/result refs; coverage rows, inspect run events, and full-response digest refs in the local artifact store; large arrays replaced by stable path+sha256 refs).

### 2.2 Authoritative verification response and outcome classes (T11.133.5)

Additive completion-report fields (schema updated; existing fields/receipt hash behaviour preserved with new fields included in the real canonical hash):
- `schema_version: 1`;
- `target` (existing field retained);
- `guarantees { independent_check, assumptions, unresolved_defeaters, evidence_integrity }`, derived from `independent_checker`, `unresolved_assumptions`, `defeaters`, `certificate_integrity`, `evidence_persistence`; unavailable facts are explicit `null` with `field_notes` reasons;
- `evidence { certificate_id, reusable, dependencies }` (certificate digest id, reuse only when intact and verified, real target dependencies);
- `execution { elapsed_ms, peak_rss_bytes, cache_hits }` from the executed run;
- `next_actions` (outcome-specific, with command/reason);
- optional `explanation` (only with `--explain`) and `artifact_refs` (only with `--artifact-ref`).

Outcome taxonomy (`tekmerion.outcome-taxonomy/1`, committed schema `schemas/tekmerion.outcome-taxonomy.v1.json`, exposed in `capabilities.outcome_taxonomy` and help):
- Classes and stable codes: `VERIFIED`/`verified`, `CONDITIONAL`/`conditional` (documented reserved; `producible=false`, never emitted), `DISPROVED`/`disproved`, `INCONCLUSIVE`/`inconclusive`, `UNSUPPORTED`/`unsupported`, `RESOURCE_EXHAUSTED`/`resource-exhausted`, `INTERRUPTED`/`interrupted`, `INVALID_EVIDENCE`/`invalid-evidence`, `INVALID_INPUT`/`invalid-input`, `INTERNAL_ERROR`/`internal-error`.
- Exit codes are unchanged: verified 0, disproved 1, invalid-input/not-found/unknown-operation 2/3/4, unsupported/refused 5, inconclusive/invalid-evidence 6, interrupted 7, resource-exhausted 8, internal 70.
- Honest mapping: rejected certificate/stale evidence/bundle integrity failure maps to `INVALID_EVIDENCE` while retaining verdict `inconclusive`; `DISPROVED` only from a validated refutation (real claim refusal); `CONDITIONAL` is never fabricated.
- Human output shows the same verdict plus `outcome_class` and `next_actions`; verdicts are unchanged.

### 2.3 Per-command support / deferred matrix

| Flag | Supported commands | Refusal / notes |
|---|---|---|
| `--json`, `--ndjson`, `--format`, `--non-interactive`, `--offline`, `--reproducible`, `--jobs`, `--max-attempts`, `--detail`, `--schema` | all public commands (see exceptions) | `--reproducible` refused for `doctor`; `--watch`/`--detach`/`--notify`/`--pause-after` refused with `--reproducible`; `--watch` refused with `--non-interactive` |
| `--summary`, `--fields`, `--artifact-ref` | verify, check, runs, search, coverage, explain, diagnostics, inspect, status | refused `unsupported` elsewhere |
| `--limit`, `--cursor` | runs list, search, coverage rows, explain `--search`, diagnostics | refused other commands / other runs subcommands |
| `--since` | verify/check NDJSON events, runs list (Unix ms), runs inspect/replay events, inspect run events | time forms for event streams are elapsed ms/s; ISO wall-clock timestamps are not fabricated |
| `--explain` | verify, check (completion report); error responses always carry outcome/recovery/next_actions | refused on other successful commands |
| `--max-output-bytes`, `--output` | structured commands | not supported by `help`/`completion`/`__complete` (refused) |
| `--timeout`, `--memory-limit`, `--dry-run` | verify/check (existing semantics; runs resume inherits stored budgets) | refused as unknown options elsewhere |
| `--jobs > 1`, `--max-attempts > 1` | none | refused `unsupported` (real engine is single sequential attempt) |

Honest limits / deferred:
- `CONDITIONAL` is intentionally not producible by the current engine and is emitted only in the taxonomy with `producible=false`.
- `--artifact-ref` artifacts are written under `<state-dir>/artifacts/` by the CLI (content-addressed); completion-report references point to the persisted journal/result and certificate digest. There is no separate long-term evidence-store GC or remote upload integration in this task.
- `--reproducible` cannot make verify byte-identical because `run_id`, `duration_ms`, `peak_memory_bytes` and event timings are real measurements; it fixes environment/locale/ordering and disables animation/color/interactive behaviour and refuses inherently non-deterministic modes.
- `--offline` is an assertion/record: the native CLI contains no network code; there is no network-dependent command to disable.
- `--timeout`/`--memory-limit` remain verify/check-only; other commands refuse them rather than pretending to enforce budgets.
- `--since` does not parse wall-clock ISO timestamps for event streams (events carry sequence and elapsed time, not wall-clock timestamps); runs list accepts Unix milliseconds.
- Existing host-memory doctor warning/failure is unchanged: `doctor --json` exits 1 with memory check `warn` (`cli-doctor.json`), and `t11_130_8_9_...` fails at `tests/t11_130_observability.rs:1504` because available memory is below the 3×16G gate; doctor thresholds and existing tests were not modified.

## 3. Commands, resources and test results (actual)

`free -g` before measurements (`free-g.txt`):

```
              total        used        free      shared  buff/cache   available
Mem:            125          91          24           0          10          33
Swap:           125         125           0
```

Capped build (`cargo-build.txt`):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin tekmerion
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.29s
cap.sh: group=1605641 rc=0 sampled_group_peak_rss_kb=26980 max_process_vmhwm_kb=26980 elapsed_s=0.310
rc=0
```

Required combined capped test command (`cargo-test-all.txt`):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_133_4_ai_contract --test t11_133_1_cli_discovery --test t11_130_observability
cap.sh: preflight memory available_gb=32 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
running 12 tests
test result: FAILED. 11 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.94s
cap.sh: group=1605858 rc=101 sampled_group_peak_rss_kb=52940 max_process_vmhwm_kb=33604 elapsed_s=0.983
rc=101
```

The single failure in that invocation is the pre-existing T11.130 host-memory doctor assertion (`tests/t11_130_observability.rs:1504`: `left: 1, right: 0`), not a new failure; the combined cargo invocation stops after the failing test binary. The new test binary and T11.133.1 were therefore run together explicitly (`cargo-test-1334-and-1331.txt`):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_133_4_ai_contract --test t11_133_1_cli_discovery
cap.sh: preflight memory available_gb=32 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
running 8 tests
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.17s
running 5 tests
test t11_133_4_outcome_taxonomy_and_authoritative_completion_report ... ok
test t11_133_4_json_ndjson_aliases_and_no_ambiguous_success ... ok
test t11_133_4_artifact_ref_offline_reproducible_schema_and_refusals ... ok
test t11_133_4_token_efficient_output_controls ... ok
test t11_133_4_deterministic_pagination_and_since_filters ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.59s
cap.sh: group=1606221 rc=0 sampled_group_peak_rss_kb=59256 max_process_vmhwm_kb=34016 elapsed_s=1.795
rc=0
```

Schema validation results (`schema-validation-results.txt`): real verified, rejected/inconclusive (`INVALID_EVIDENCE`), resource-exhausted, disproved, `--explain` and `--artifact-ref` completion reports validate against `schemas/tekmerion.completion-report.v1.json`; `capabilities.outcome_taxonomy` validates against `schemas/tekmerion.outcome-taxonomy.v1.json`; paginated/artifact-ref coverage responses validate against `schemas/tekmerion.coverage-dashboard.v1.json`; capabilities validates against both capabilities schemas. `schema --json` lists 23 committed schema files with `tekmerion.outcome-taxonomy.v1.json` valid.

Governance tools (actual, saved):
- `target/debug/receipt_lint` (`tool-receipt-lint.txt`): `receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`, `rc=0`.
- `target/debug/port_inventory --check` (`tool-port-inventory-check.txt`): `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=486788 markdown_bytes=50975`, `rc=0` after `port_inventory --write` (`tool-port-inventory-write.txt`).
- `target/debug/python_runtime_gate --root . --list-exceptions` (`tool-python-runtime-gate.txt`): `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16`, `rc=0`.

## 4. CLI demonstrations (actual saved outputs)

All under `research/receipts/t11_133_4-measurements/`:
- `cli-verify-json.json` (verified report, exit 0; schema-valid, includes `schema_version=1`, `outcome_class=VERIFIED`, guarantees/evidence/execution/next_actions; no `success` field).
- `cli-verify-summary.json` and `cli-verify-fields.json` (summary essentials; fields selection), `cli-verify-unknown-field.json` (`rc=2`, `code=invalid-input`, `detail.reason_code=unknown-field`).
- `cli-verify-explain.json` (top-level `explanation`), `cli-verify-artifact-offline.json` (`artifact_refs` certificate/journal/result; `field_notes.offline` and `field_notes.non_interactive`).
- `cli-verify-ndjson-since5.ndjson` (events sequence >= 5 plus final completion report; `--ndjson` alias), `cli-verify-max-output-bytes.json` (bound 512, valid `tekmerion.truncated-output/1` marker with artifact reference), `cli-output-file.json` + `cli-output-stdout.txt` (`--output`, stdout empty).
- `cli-schema-reference-verify.json` (`tekmerion.schema-reference/1`), `cli-schema-list.json` (23 schemas incl. outcome taxonomy), `cli-outcome-taxonomy-schema.json`.
- `cli-search-page1.json` / `cli-search-page2.json` (deterministic `--limit 3` pages with `next_cursor`), `cli-search-bad-cursor.json` (`rc=2`, `invalid-cursor`), `cli-coverage-pagination-artifact.json` (rows paginated + `artifact_refs`), `cli-runs-inspect-artifact.json` (events replaced by journal/artifact reference with `--since 5`).
- `cli-verify-inconclusive-invalid-evidence.json` (`rc=6`, `outcome_class=INVALID_EVIDENCE`, not mathematical disproof), `cli-verify-disproved.json` (`rc=1`, `outcome_class=DISPROVED`, real refusal claim), `cli-verify-resource-exhausted.json` (`rc=8`, `outcome_class=RESOURCE_EXHAUSTED`).
- `cli-refusals.txt` (`--jobs 2` exit 5, `--watch --non-interactive` exit 5, `doctor --reproducible` exit 5, `verify --schema <value>` exit 2, `status --timeout` exit 2).
- `cli-reproducible-check.txt`: `reproducible search byte-identical: yes`.
- `cli-doctor.json` (`rc=1`, memory `warn` — pre-existing host-memory condition), `cli-capabilities.json` (ai_contract support matrix + outcome_taxonomy with CONDITIONAL `producible=false`).
- `cli-output-sizes.txt`: bounded demo outputs recorded (largest demo JSON 7,872 bytes; NDJSON demo 23,956 bytes).

## 5. Blob sizes

`blob-sizes.txt` lists every changed/added source, schema, test, receipt, inventory and measurement file sorted by size; the largest is `research/rust-port-inventory.json` at 486,788 bytes, well below the 8,388,608-byte limit. Measurement artefact files are all much smaller; no binary or `.bench/` artefact was committed; `.bench/` was not modified (demo state under `/tmp`).

## 6. Honest limits / notes

- The required combined test command exits 101 solely because pre-existing `t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats` expects `doctor` exit 0 while this host's available memory (`33–34 GiB`) is below the 3×16G gate; `doctor.rs`, thresholds and `tests/t11_130_observability.rs` were not changed. All other 11 T11.130 tests passed, and the T11.133.1 (8/8) and new T11.133.4 (5/5) suites passed.
- `schema-validation-results.txt` records the validated documents and the passing test names; no separate schema-validation CLI binary exists in this repository.
- `--artifact-ref` uses the local run state directory (`<state-dir>/artifacts/`) for non-verify artifact storage and the persisted journal/result/certificate digests for verify reports; a dedicated evidence-store integration/retention policy is not added here.
- `--max-output-bytes` marker truncation writes the full payload to the artifact store when writable and otherwise reports the content-addressed digest with `artifact_ref: null`; the marker itself is always valid JSON for JSON/NDJSON output.
- No commit, push, branch switch or amend was performed; changes remain uncommitted for the orchestrator.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
