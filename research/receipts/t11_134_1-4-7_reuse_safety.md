# T11.134.1–4/.7 — reuse safety: REUSED outcome class, gate refusals, checker binding, identity separation

- **Task:** T11.134.1–4 and T11.134.7. Fence execution-verdict reuse safety in the native Rust CLI and gate tools.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Changes:** left uncommitted in the working tree for the orchestrator. No commit, push, branch switch or amend was performed.
- **Language:** Rust and JSON only. No `.py` file was created, edited, renamed or deleted.
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` remains 0 lines; `git status --porcelain -- '*.py'` is empty; no `.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml` or answer text was opened, listed or modified.
- **Measurements:** `research/receipts/t11_134_1-4-7-measurements/` (cited per section below). All blobs are < 8,388,608 bytes (`blob_sizes.txt`).

## 1. Findings and required fixes

Review finding: reusing a verdict decides the verdict without running the kernel. Kanon disallows a cache that decides a verdict. The four required fixes are implemented:

1. **Label reused verdicts** — distinct `OutcomeClass::Reused` (`REUSED`, code `reused`, exit code 0, `retry_permitted=false`) and top-level `reused_from: <run_id>` everywhere the report/verdict appears. A reused report is never classified plain `VERIFIED`.
2. **Refuse reused verdicts at gates** — conservative `reuse_guard` detection wired into admission, sealed-capture, reserve and official-census ingestion; fail-closed messages. The flight recorder also rejects a reused run as a reuse source (no chaining).
3. **Bind reuse identity to actual artifacts** — `semantics_fingerprint`/`policy_fingerprint` now bind `checker_binary_sha256` (`std::env::current_exe()` bytes), `image_freeze_digest` (per-arch + combined from `manifest.arm.json`/`manifest.x86.json`), and `kernel_state_fingerprint` (canonical `{hol, kernel_library, manifest_sha256}` subset of `research/sealed/frozen.json`). Missing/unreadable identity disables reuse fail-closed with reasons.
4. **Separate execution identity from mathematical evidence identity** — rendering/presentation/output preferences (`--presentation`, `--format`, `--color`, `--ascii`, `--reduced-motion`, `--verbose`, `--quiet`, `--summary`, `--fields`, `--max-output-bytes`, `--artifact-ref`, `--explain`) do not enter the request fingerprint and do not invalidate reuse; instruction semantics/schema, theorem assumptions/claim roles, dependencies, verification policy, checker/freeze/kernel identity, inputs/targets and explicit budget options force recomputation.

## 2. Files changed

- `src/tools/reuse_guard.rs` (new) + `src/tools/mod.rs` — conservative JSON/PValue/text/NDJSON/human reuse-marker detection (`reused_from` non-null, `outcome_class == REUSED`, `execution_reuse.reused == true`/`decision == reused`) with refusal helpers and false-positive tests. Structured refusal uses `ErrorClass::Refused` and `reason_code=reused-evidence-refused`.
- `src/tools/cli_contract.rs` — `OutcomeClass::Reused` taxonomy members, semantics, recovery actions, `next_actions`, `--fields` allowlist (`reused_from`), summary pick-lists (`reused_from`), and synthesized `--explain` object carries `reused_from`.
- `src/tools/diagnostics.rs` — outcome code `TKM-O0011` (`outcome.reused`) and `REUSED` mapping (schema consumer of the outcome taxonomy).
- `src/tools/observability.rs` — `CompletionReport.reused_from`; `outcome_class()` returns `REUSED` when reused; truthful `guarantees.independent_check` (`performed=false`, `performed_this_run=false`, `source_performed=true`, `inherited_from=<run_id>`); `evidence.reusable=false` for reused; diagnostic/explanation include `reused_from`; human renderer prints `outcome_class: REUSED` and `reused_from`.
- `src/tools/execution_event.rs` — `RunMeta.reused_from`; event JSON carries top-level `reused_from` from `metrics.reused_from` (present on all four reuse-path events).
- `src/tools/flight_recorder.rs` — `reused_reuse_json` sets `reused_from`; `recomputed_reuse_json` has `reused_from: null`; `validate_reusable_evidence` rejects a source that is itself reused; run status/wait/explain/inspect JSON and human renderers surface `reused_from`.
- `src/tools/verify.rs` — `ReuseBindings` collection and binding fields in `semantics_fingerprint`/`policy_fingerprint`; reuse disabled fail-closed when bindings are unavailable; `execute_reuse_path` sets `reused_from`, `outcome_class=REUSED` in metrics/diagnostic metadata, truthful checker note/reason, and `reused_from` in journal metrics; inspect top-level `reused_from`.
- `src/bin/tekmerion.rs`, `src/tools/cli_support.rs` — capability/help outcome class lists include `REUSED`; `ai_contract` gains a `reused` statement.
- Gate modules (minimal targeted refusal wiring; full map in §4): `evidence_adjudication.rs`, `claim_assessment.rs`, `evidence_dimensions.rs`, `re_adjudicate.rs`, `sealed_bench.rs`, `sealed_clean_capture.rs`, `sealed_report.rs`, `sealed_capture_binding.rs`, `sealed_spend_gate.rs`, `reserve_scope.rs`, `reserve_populations.rs`, `emission_census.rs`, `sealed_refusal_census.rs`, `self_containment_status.rs`, `self_containment_replay.rs`.
- `schemas/tekmerion.{outcome-taxonomy,completion-report,execution-reuse,execution-event,diagnostic,run-explain,run-status,request-fingerprint}.v1.json` — additive schema updates (REUSED enums, `reused_from`, `performed_this_run`/`source_performed`/`inherited_from`, `TKM-O0011`).
- `tests/t11_134_reuse_safety.rs` (new) — 5 adversarial tests covering labeling/schema validation, gate refusals, fingerprint binding evidence, missing/changed identity, rendering-flag non-invalidation, semantics invalidation, failed runs, tampered receipt.
- `tests/t11_133_4_ai_contract.rs` — minimal necessary update for the old unsafe assumption (see §6).
- `research/receipts/t11_134_1-4-7_reuse_safety.md` and `research/receipts/t11_134_1-4-7-measurements/**`.

## 3. Reused verdict labeling and fingerprint bindings

Actual demo artifacts (verbatim JSON): `demo_summary.json`, `demo_reused_report.json`, `demo_fresh_report.json`, `demo_reused_human.txt`, `demo_reused_ndjson.ndjson`, `demo_request_fingerprint.json`, `demo_run_inspect.json`, `demo_run_explain.json`, `demo_run_status.json`.

Observed reuse behavior (`demo_summary.json`):

- fresh run: `verdict=verified`, `outcome_class=VERIFIED`, `reused_from=null`, `execution_reuse.decision=recomputed`.
- reused run: `verdict=verified`, `outcome_class=REUSED`, top-level `reused_from=<source run id>`, `execution_reuse.decision=reused`, `execution_reuse.reused=true`, `execution_reuse.reused_from=<source run id>`, `guarantees.independent_check.performed=false`, `performed_this_run=false`, `source_performed=true`, `inherited_from=<source run id>`, `evidence.reusable=false`, `diagnostic.code=TKM-O0011`, `diagnostic.outcome_class=REUSED`, `diagnostic.reused_from=<source run id>`, `explanation.outcome_class=REUSED`, `explanation.reused_from=<source run id>`.
- journal/meta/result: every reused-path event (4 events) carries `reused_from`; `meta.json` and `result.json` carry `reused_from`; run inspect/explain/status carry `reused_from`; human/NDJSON output carry it.

Bound fingerprint values recorded for the receipted binary/repo (`demo_request_fingerprint.json`):

| Binding | Value |
|---|---|
| `checker_binary_sha256` | `2da1d730c38027702f8080b0ddd7364e16b7130ad26e7cfea5a551dc31b1621a` (sha256 of `target/debug/tekmerion` bytes at run time) |
| `image_freeze_digest.arm` | `3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01` |
| `image_freeze_digest.x86` | `df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc` |
| `image_freeze_digest.combined` | `5997d57163774eb1dc72a9b68964a56a17c375178a02a1aebdda9e84ff8c7287` (sha256 over `arm:<arm>\nx86:<x86>\n`) |
| `kernel_state_fingerprint.digest` | `1bab06cac0e9362e2681f11bdcb0d9937393f7fe7bc2e7188199258b1c26f067` (sha256 of canonical `{hol, kernel_library, manifest_sha256}` from `research/sealed/frozen.json`) |
| `reuse_eligible` | `true` |

Source paths recorded inside the fingerprint objects: `research/sealed/sealed-clean/manifest.arm.json`, `research/sealed/sealed-clean/manifest.x86.json`, `research/sealed/frozen.json`.

Tests proving invalidation (`tests/t11_134_reuse_safety.rs`, `tests_full.log`):

- `t11_134_fingerprint_binds_checker_freeze_and_kernel_identity` — recomputes the three bindings independently from binary bytes, manifests and `frozen.json` and asserts equality.
- `t11_134_missing_or_changed_identity_disables_or_invalidates_reuse` — missing freeze/kernel files disable reuse fail-closed (`reuse disabled fail-closed`, `reuse_eligible=false`); changing arm `freeze_digest` or `frozen.json` `hol` forces recomputation with `semantics` difference; changing a recorded `checker_binary_sha256` forces recomputation with `semantics` difference.
- `t11_134_rendering_preferences_do_not_invalidate_but_semantics_do` — 13 JSON flag combinations and 5 human rendering combinations reuse the same source run; `--timeout 5000`, changed input bytes, failed/inconclusive runs and tampered `receipt_hash` recompute fail-closed.

## 4. Gate refusal audit map

All helpers return/print a clear `reused-evidence-refused` message and never silently ignore a marker. Fresh inputs continue to pass existing tests and the new gate test (`gate_refusal_test.log`, `t11_134_gate_boundaries_refuse_reused_evidence_fail_closed`).

| Boundary | Module | Functions now refusing |
|---|---|---|
| Admission | `evidence_adjudication` | `parse_verdict_line`, `parse_adjudication_event` (return None on reuse), `adjudication_event_entry` (problem `adjudication:reused-evidence-refused:...`), `build_adjudication_for_record` (record JSON refusal) |
| Admission | `claim_assessment` | `validate_required_role` (role text guard before kind dispatch), `validate_checked_verdict`, `validate_construction_record_native`, `validate_evidence_bundle_native`, `validate_admission_record_native` (state `invalid`, detail `reused-evidence-refused`) |
| Admission | `evidence_dimensions` | `read_csv_rows` (feeds `check_admission`, `check_admission_strict`, `check_emission`, `refresh_emission`, `check_authenticity`; callers now exit non-zero instead of defaulting to empty), `refresh_emission` raw text, `check_authenticity` JSON path, `guard_construction_records_dir` (used by `refresh_emission` and `run_main`) |
| Admission | `re_adjudicate` | `parse_adjudication_event`, `parse_verdict_line` (None on reuse), `adjudication_event_entry`, transcript guard in the capture path (`reused-evidence-refused` refusal payload), `load_json`, `load_csv_map`, `resolve_replay` slices |
| Sealed captures | `sealed_bench` | `load_manifest`, `load_kernel_verdicts`, `verify_preflight` stamp |
| Sealed captures | `sealed_clean_capture` | attempt-1 transcript guard, final transcript guard before ledger/adjudication |
| Sealed captures | `sealed_report` | `read_csv_records` (covers `read_csv`/`read_coverage`), `read_census`, `load_population3_plan` |
| Sealed captures | `sealed_capture_binding` | `lookup` (manifest text), `extract` (transcript text) |
| Sealed captures | `sealed_spend_gate` | `frozen_emitter` (`frozen.json`), `targets_from_preregistration` (preregistration and `targets.json`), `extract_preregistered_budget`, `evaluate_plan_only_target` |
| Sealed captures | `self_containment_status` | `load_status_report` (backing `strict_gate_problem`), `derive_status` scanner report |
| Sealed captures | `self_containment_replay` | `parse_checked_verdict`, `parse_verdict_fields`, `verify_observation`, `verify_replay_manifest`, `verify_refusal`, `load_csv_by_task` |
| Reserve runs | `reserve_scope` | `load_witnesses`, `validate_witness` (also reached by `validate_witness_v4`), `evaluate_candidate`, `evaluate_candidate_v4` |
| Reserve runs | `reserve_populations` | `parse_json_bytes` (covers reserve, spent ledger, classification, contracts, registry, snapshots), Population B protocol text, existing registry text |
| Official census | `emission_census` | `load_audit_answers`, `load_existing`, `load_observation_hints` (now `Result`; run_cli fails closed), `load_object_paths`, `resolve_query` problems JSON, `run_cli` spent-manifest scan |
| Official census | `sealed_refusal_census` | `load_manifest`, `verify_inputs` file text scan (task object/statement) |
| Official census | `sealed_report` | same census/report readers as above (`read_census`, `read_csv_records`, `load_population3_plan`) |
| Reuse source | `flight_recorder` | `validate_reusable_evidence` rejects `reused_from` non-null, `outcome_class=REUSED`, or `execution_reuse.reused=true` as a source |

New integration tests exercise refused+accepted pairs for: `reuse_guard` JSON/text, `claim_assessment`, `evidence_adjudication`, `evidence_dimensions.read_csv_rows`, `re_adjudicate`, `sealed_bench`, `sealed_capture_binding`, `sealed_report`, `sealed_spend_gate`, `reserve_scope`, `reserve_populations`, `emission_census`, `sealed_refusal_census`, `self_containment_status`, `self_containment_replay`. The direct `sealed_clean_capture` transcript guard is covered by the shared `reuse_guard` unit tests and code inspection; its full CLI needs the sealed OCaml environment and was not invoked.

## 5. Commands and actual outputs

Environment baseline (`free_g.txt`, `free -g`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          87          28           0          11          38
Swap:            125         125           0
```

Host-memory doctor failure (pre-existing; thresholds not modified): `doctor_output.json`, `doctor_human.txt`.

```text
[ok] data.fixtures: /mnt/1tb_kingston/Tekmerion/tests/fixtures/native/add_comm_8.cert present=true; sub_add_64.cert present=true
[ok] authority_binaries: target/debug/{refcheck,adjudicate,cegis,obligations} are present and executable
[ok] schemas: 7 observability schema(s) present; execution-event schema validates a live sample event
[ok] config: no project-local config (.tekmerion/config.json absent); defaults in use
[ok] state_dir: /tmp/tk134-doctor writable=true
[warn] memory: available 38.4 GiB of 125.5 GiB (3x-16G policy gate ok=false)
[ok] env: recognized environment variables set: none
[ok] claim_kinds: claim kinds: 7 native full, 0 partial, 0 porting-blocked; no Python invoked
```

The `warn` line makes `tekmerion doctor` exit 1, causing the one failure in `t11_130_observability` (`t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats`, assertion at `tests/t11_130_observability.rs` line 1504 as recorded in `tests_full.log`). All other tests in `tests/t11_130_observability.rs` pass (11 passed / 1 failed). This is the documented pre-existing host-memory condition (available 38.4 GiB < 3 × 16G = 48 GiB), not a regression from this task.

Capped build (`build_bin.log`):

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo build --offline -j1 --bin tekmerion
Finished `dev` profile [unoptimized] target(s) in 0.01s
cap.sh: group=3688751 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
```

Capped tests (`tests_full.log`; required 6 suites + new `t11_134_reuse_safety`; `-j1` used because the default parallel link exceeded the 8G `RLIMIT_AS` archive step, recorded honestly):

```text
$ tools/cap.sh --timeout 1500 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline -j1 --no-fail-fast --test t11_134_reuse_safety --test t11_133_8_flight_recorder --test t11_133_4_ai_contract --test t11_133_7_obstruction_intelligence --test t11_133_1_cli_discovery --test t11_132_1_oracle_parity --test t11_130_observability
test result: FAILED. 11 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.25s   (t11_130_observability; doctor memory warn)
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s       (t11_132_1_oracle_parity)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.89s       (t11_133_1_cli_discovery)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.36s       (t11_133_4_ai_contract)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.65s       (t11_133_7_obstruction_intelligence)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.67s       (t11_133_8_flight_recorder)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 18.68s      (t11_134_reuse_safety)
cap.sh: group=3686357 rc=101 sampled_group_peak_rss_kb=581720 max_process_vmhwm_kb=384792 elapsed_s=38.850
```

Schema validation (`schema_validation_test.log`; validates completion-report, execution-reuse, diagnostic, execution-event, run-explain, run-status against committed `schemas/*.json`):

```text
$ tools/cap.sh --timeout 600 8G -- ... cargo test --offline -j1 --test t11_134_reuse_safety t11_134_reused_report_is_labelled_reused_everywhere_and_validates -- --exact
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 2.95s
cap.sh: group=3689291 rc=0 sampled_group_peak_rss_kb=67288 max_process_vmhwm_kb=33324 elapsed_s=2.988
```

Gate refusal verification (`gate_refusal_test.log`):

```text
$ tools/cap.sh --timeout 600 8G -- ... cargo test --offline -j1 --test t11_134_reuse_safety t11_134_gate_boundaries_refuse_reused_evidence_fail_closed -- --exact --nocapture
test t11_134_gate_boundaries_refuse_reused_evidence_fail_closed ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
cap.sh: group=3689229 rc=0 sampled_group_peak_rss_kb=32944 max_process_vmhwm_kb=33104 elapsed_s=0.039
```

Demos (`demo_reused_human.txt` excerpt):

```text
✓ verdict: verified (reused evidence from run-1797862222257-9e8fffb0218b; no checker executed this run)
  outcome_class: REUSED
  reused_from: run-1797862222257-9e8fffb0218b
  diagnostic_code: TKM-O0011
```

`receipt_lint`, `port_inventory --check`, `python_runtime_gate` outputs are stored in `receipt_lint.txt`, `port_inventory_check.txt`, `python_runtime_gate.txt`; actual captured lines:

```text
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516025 markdown_bytes=50997
PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16
```

Blob sizes (`blob_sizes.txt`) list every changed/new file with byte counts; the largest is below 8,388,608 bytes.

## 6. Honest limits and minimal existing-test update

- **Memory caps:** tests were run under `tools/cap.sh 8G` and `-j1`. The first uncapped-parallel attempt under the same 8G cap failed at the archive/link step (`failed to map object file: Cannot allocate memory`) because multiple link/archive steps shared the 8G address-space limit; serialized `-j1` passed. Building the CLI binary under the same 8G cap required `CARGO_PROFILE_DEV_DEBUG=0`/`CODEGEN_UNITS=16`/`OPT_LEVEL=0`; with default dev debuginfo the build aborted under the 8G limit. `free -g` showed 28 GiB free / 38 GiB available at run time (≥ 3 × 8G = 24 GiB), but below the doctor's 48 GiB 3 × 16G policy gate.
- **Doctor failure:** `t11_130_8_9_...` fails because `memory: available 38.4 GiB ... (3x-16G policy gate ok=false)` makes `doctor` exit 1. Thresholds and the existing test were not modified.
- **Minimal existing-test update (`tests/t11_133_4_ai_contract.rs`):** the taxonomy class-count assertion was updated from 10 to 11 with `REUSED` added to the checked names; three assertions that reused a state directory but expected `outcome_class == VERIFIED` (summary vs full, `--fields`, `--explain`) now pass `--recompute` so they compare freshly executed reports. This removes the old assumption that a reused report is plain `VERIFIED`; no assertion was weakened and no fresh-report behavior changed.
- **Scope limits:** `sealed_clean_capture`'s full sealed OCaml capture pipeline was not executed; its transcript refusal is wired and its detection is covered by the shared guard unit tests. The reserve/census gate tests use synthetic JSON/CSV fixtures rather than full committed reserve/census runs, which would require large external artifacts. No network was used.
- **No new trusted component / dependency:** only std + existing crates; `Cargo.toml` and `Cargo.lock` untouched. The native checker verdict path is unchanged; reuse changes are confined to execution identity/reporting/gates.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
