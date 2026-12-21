# Tekmerion fresh-agent usability benchmark

- Schema: `tekmerion.agent-usability/1`
- Generated unix ms: 1797886634667
- Environment: linux / x86_64 / target_profile=debug / tool_version=0.5.7 / binary_bytes=21547600 / binary_sha256=7042719844a738f83e9a1dc30b4babec15381969f1e8356598c6f90d431d2b43
- Isolation: home=true state=true working_directory=true

## Simulated-agent honesty

- kind: `deterministic_scripted_agent_policy`; llm_used=false network_used=false python_invoked=false deterministic=true empty_Path=true
- Each scenario runs a fixed minimal CLI command sequence and compares the parsed CLI output against explicit deterministic ground truth. The policy is not an LLM; it models a fresh agent's minimal command sequence.
- This is a deterministic scripted-agent usability measurement, not a human or LLM evaluation. It cannot substitute for human/LLM judgment. All counts, bytes and elapsed times are observed from real CLI subprocesses; elapsed times are host-dependent wall-clock observations.

## Scenario results

| Scenario | Pass | Invocations | Output bytes | Unnecessary recomputations | Elapsed ms (observed) | Incorrect decisions |
|---|---:|---:|---:|---:|---:|---:|
| `discovery_one_invocation` — Discovery in one invocation | pass | 1 | 74387 | 0 | 17.188 | 0 |
| `failure_understanding_one_diagnostic` — Failure understanding in one structured diagnostic | pass | 1 | 15489 | 0 | 30.028 | 0 |
| `incremental_event_retrieval` — Incremental event retrieval without duplicate payloads | pass | 5 | 80226 | 0 | 83.913 | 0 |
| `equivalent_verification_reuse` — Equivalent verification reuse | pass | 3 | 53376 | 0 | 120.737 | 0 |
| `option_change_invalidation` — Option-change invalidation | pass | 3 | 52963 | 0 | 114.556 | 0 |
| `blocking_dependency_lookup` — Blocking-dependency lookup | pass | 3 | 54551 | 0 | 52.250 | 0 |
| `interruption_recovery` — Interruption recovery | pass | 7 | 181507 | 0 | 95.905 | 0 |
| `offline_evidence_validation` — Offline evidence validation | pass | 2 | 47883 | 0 | 39.083 | 0 |
| **Total** | **8/8** | 25 | 560382 | 0 | 553.660 | 0 |

Totals: stdout_bytes=560382, stderr_bytes=0, all_passed=true. Elapsed values are observed on this host and are not deterministic thresholds.

## Scenario details

### `discovery_one_invocation` — Discovery in one invocation

A fresh agent runs `tekmerion capabilities --json` once and must obtain commands, schemas, error/exit codes, trust boundary and the native-Rust authority within a bounded output size.

- invocations: 1; stdout_bytes: 74387; stderr_bytes: 0; output_bytes: 74387
- unnecessary_recomputations: 0; elapsed_ms (observed): 17.188; incorrect_agent_decisions: 0
- incorrect decisions: none
- checks:
  - PASS `exit_code_zero`: exit_code=Some(0) timed_out=false
  - PASS `bounded_output_bytes`: stdout_bytes=74387 limit_bytes=131072
  - PASS `single_invocation`: invocations=1
  - PASS `capabilities_schema_valid`: capabilities_cli_schema_ok=true capabilities_result_schema_ok=true
  - PASS `commands_discovered`: operations=21 required_checked=11 missing=0
  - PASS `schema_inventory_complete`: schemas_listed=36 agent_usability_listed=true all_present_and_canonical=true
  - PASS `authority_truthful`: python_invoked=Some(false) network=Some(false) trust_boundary=true ai_contract=true outcome_taxonomy=true diagnostic_codes=true
- evidence: `{"agent_usability_schema_listed":true,"capabilities_schema_id":"tekmerion.capabilities-cli/1","capabilities_stdout_bytes":74387,"discovery_bound_bytes":131072,"network_used":false,"operations_count":21,"python_invoked":false,"required_commands_checked":11,"schemas_count":36}`

### `failure_understanding_one_diagnostic` — Failure understanding in one structured diagnostic

A fresh agent verifies a truncated certificate once and must receive one structured diagnostic with outcome class, error code, reason, recovery/next actions and no false disproof classification.

- invocations: 1; stdout_bytes: 15489; stderr_bytes: 0; output_bytes: 15489
- unnecessary_recomputations: 0; elapsed_ms (observed): 30.028; incorrect_agent_decisions: 0
- incorrect decisions: none
- checks:
  - PASS `exit_code_six_inconclusive`: exit_code=Some(6) timed_out=false
  - PASS `structured_schemas_valid`: completion_report_schema_ok=true diagnostic_schema_ok=true
  - PASS `outcome_classification_correct`: outcome_class=Some("INVALID_EVIDENCE") verdict=Some("inconclusive") mathematical_disproof=Some(false) diagnostic_outcome=Some("INVALID_EVIDENCE")
  - PASS `single_structured_diagnostic_complete`: diagnostic_code=Some("TKM-E0501") code_present=true what_happened=true reason_present=true recovery_present=true next_actions=["repair_or_replace_evidence", "rerun"]
  - PASS `single_invocation`: invocations=1
- evidence: `{"diagnostic_code":"TKM-E0501","exit_code":6,"mathematical_disproof":false,"next_actions":["repair_or_replace_evidence","rerun"],"outcome_class":"INVALID_EVIDENCE","reason_present":true,"recovery_present":true,"verdict":"inconclusive"}`

### `incremental_event_retrieval` — Incremental event retrieval without duplicate payloads

A fresh agent pauses a real verification, retrieves events, resumes the run and polls `runs events --since`: the incremental poll must return only new events with unique ids/payloads, and the terminal poll must return nothing.

- invocations: 5; stdout_bytes: 80226; stderr_bytes: 0; output_bytes: 80226
- unnecessary_recomputations: 0; elapsed_ms (observed): 83.913; incorrect_agent_decisions: 0
- incorrect decisions: none
- checks:
  - PASS `pause_run_started`: exit_code=Some(0) timed_out=false
  - PASS `pause_status_reported`: status=Some("paused")
  - PASS `initial_events_schema_valid`: run_events_schema_ok=true execution_event_schema_ok=true
  - PASS `initial_events_nonempty`: initial_event_count=4
  - PASS `initial_events_unique`: duplicate_ids=0 duplicate_payloads=0
  - PASS `resume_completed_verification`: exit_code=Some(0) timed_out=false
  - PASS `resume_verdict_verified`: verdict=Some("verified") run_id_matches=true
  - PASS `incremental_returns_only_new_events`: paused_next_sequence=4 incremental_events=14 returned_count=14 min_sequence_ok=true overlap_ids=0 overlap_payloads=0
  - PASS `no_duplicate_event_ids_or_payloads`: duplicate_event_ids=0 duplicate_payload_digests=0 total_events=18
  - PASS `terminal_poll_returns_no_reemission`: terminal_returned_count=0 terminal_events=0
  - PASS `incremental_events_schema_valid`: run_events_schema_ok=true execution_event_schema_ok=true
  - PASS `terminal_events_schema_valid`: terminal_run_events_schema_ok=true
- evidence: `{"duplicate_event_ids":0,"duplicate_payload_digests":0,"incremental_event_count":14,"incremental_returned_count":14,"overlap_with_paused_ids":0,"overlap_with_paused_payloads":0,"paused_event_count":4,"paused_next_sequence":4,"terminal_event_count":0,"terminal_returned_count":0}`

### `equivalent_verification_reuse` — Equivalent verification reuse

A fresh run followed by an equivalent repeat must be labelled REUSED with reused_from set and no checker execution; a stale/missing source run must be refused and force recomputation (mixed negative decision).

- invocations: 3; stdout_bytes: 53376; stderr_bytes: 0; output_bytes: 53376
- unnecessary_recomputations: 0; elapsed_ms (observed): 120.737; incorrect_agent_decisions: 0
- incorrect decisions: none
- checks:
  - PASS `fresh_exit_zero`: exit_code=Some(0) timed_out=false
  - PASS `fresh_schemas_valid`: completion_report_schema_ok=true execution_reuse_schema_ok=true
  - PASS `fresh_run_recomputed`: outcome_class="VERIFIED" reuse_decision="recomputed"
  - PASS `repeat_schemas_valid`: completion_report_schema_ok=true execution_reuse_schema_ok=true
  - PASS `equivalent_reuse_correct`: outcome_class="REUSED" decision="reused" reused_from_matches=true reused=Some(true) recomputed=Some(false) independent_performed_this_run=Some(false) budget_mechanism_no_checker=true
  - PASS `source_run_removed_for_negative_control`: removed_source_dir=true
  - PASS `stale_report_schema_valid`: completion_report_schema_ok=true
  - PASS `stale_source_refused_for_reuse`: outcome_class="VERIFIED" decision="recomputed" reused_from_null_or_absent=true reason_explicit=true
- evidence: `{"fresh_outcome_class":"VERIFIED","fresh_reuse_decision":"recomputed","independent_check_performed_this_run":false,"no_checker_stage_executed":true,"repeat_outcome_class":"REUSED","repeat_reuse_decision":"reused","reused_from_matches_source":true,"stale_source_outcome_class":"VERIFIED","stale_source_reason_explicit":true,"stale_source_reuse_decision":"recomputed"}`

### `option_change_invalidation` — Option-change invalidation

Changing a semantic option (`--timeout 5000`) must invalidate reuse and name the changed component; a rendering-only option (`--ascii`) must reuse the equivalent source without unnecessary recomputation.

- invocations: 3; stdout_bytes: 52963; stderr_bytes: 0; output_bytes: 52963
- unnecessary_recomputations: 0; elapsed_ms (observed): 114.556; incorrect_agent_decisions: 0
- incorrect decisions: none
- checks:
  - PASS `baseline_schema_valid`: completion_report_schema_ok=true
  - PASS `baseline_recomputed`: outcome_class="VERIFIED" reuse_decision="recomputed"
  - PASS `semantic_report_schema_valid`: completion_report_schema_ok=true
  - PASS `semantic_option_change_invalidates`: outcome_class="VERIFIED" decision="recomputed" reused=Some(false) changed_components=["timeout_ms"] timeout_named=true
  - PASS `rendering_report_schema_valid`: completion_report_schema_ok=true
  - PASS `rendering_option_does_not_invalidate`: outcome_class="REUSED" decision="reused" reused_from_matches_source=true recomputed=Some(false)
- evidence: `{"baseline_outcome_class":"VERIFIED","baseline_reuse_decision":"recomputed","rendering_outcome_class":"REUSED","rendering_recomputed":false,"rendering_reuse_decision":"reused","rendering_reused_from_source":true,"semantic_changed_components":["timeout_ms"],"semantic_outcome_class":"VERIFIED","semantic_reuse_decision":"recomputed","semantic_timeout_named":true}`

### `blocking_dependency_lookup` — Blocking-dependency lookup

From a real failed run, one `runs explain --critical-path --json` query must identify the blocking dependency from recorded evidence; a cold plan control must report unavailable dependency/timing honestly instead of fabricating one.

- invocations: 3; stdout_bytes: 54551; stderr_bytes: 0; output_bytes: 54551
- unnecessary_recomputations: 0; elapsed_ms (observed): 52.250; incorrect_agent_decisions: 0
- incorrect decisions: none
- checks:
  - PASS `blocked_run_created`: exit_code=Some(6) outcome_class="INVALID_EVIDENCE"
  - PASS `explain_and_critical_path_schema_valid`: run_explain_schema_ok=true critical_path_schema_ok=true
  - PASS `blocking_dependency_identified`: critical_path_available=Some(true) blocking_dependency=Some("stage:parse") blocking_note_present=true blocking_node_id=Some("stage:parse") evidence_detail="R-N22: certificate is truncated" node_source="events.ndjson:phase.completed(stage)"
  - PASS `blocking_lookup_single_query`: blocking_query_invocations=1
  - PASS `cold_plan_schema_valid`: execution_plan_schema_ok=true
  - PASS `unavailable_dependency_reported_honestly`: dominant_available=Some(false) dominant_id_null_or_absent=true dominant_evidence_null_or_absent=true dominant_reason_present=true critical_available=Some(false) critical_point_null_or_absent=true critical_reason_present=true
- evidence: `{"availability_control_invocations":1,"blocking_dependency":"stage:parse","blocking_node_evidence_supports_stage":true,"blocking_note_present":true,"blocking_query_invocations":1,"cold_critical_path_available":false,"cold_critical_point_is_null":true,"cold_dominant_available":false,"cold_dominant_id_is_null":true,"cold_reason_present":true,"setup_invocations":1,"setup_outcome_class":"INVALID_EVIDENCE"}`

### `interruption_recovery` — Interruption recovery

A paused run must be reported honestly by status/explain, resume in place, preserve all committed evidence and append only new unique events with no duplicate payloads or loss.

- invocations: 7; stdout_bytes: 181507; stderr_bytes: 0; output_bytes: 181507
- unnecessary_recomputations: 0; elapsed_ms (observed): 95.905; incorrect_agent_decisions: 0
- incorrect decisions: none
- checks:
  - PASS `pause_exit_zero`: exit_code=Some(0) timed_out=false
  - PASS `pause_state_reported`: schema=Some("tekmerion.run-pause/1") status=Some("paused")
  - PASS `paused_status_schema_valid`: run_status_schema_ok=true
  - PASS `paused_explain_schema_valid`: run_explain_schema_ok=true
  - PASS `paused_state_reported_honestly`: status_status=Some("paused") status_verdict_null=true explain_status=Some("paused") explain_verdict_null=true
  - PASS `paused_events_valid_and_unique`: run_events_schema_ok=true execution_event_schema_ok=true events=4 duplicate_ids=0 duplicate_payloads=0
  - PASS `resume_report_schema_valid`: completion_report_schema_ok=true
  - PASS `resume_completes_run_in_place`: exit_code=Some(0) verdict=Some("verified") outcome_class=Some("VERIFIED") run_id_matches=true certificate_intact=Some(true)
  - PASS `recovered_events_valid`: run_events_schema_ok=true execution_event_schema_ok=true new_events=14 sequences_incremental=true
  - PASS `inspect_reports_complete_authoritative_verified`: journal_status=Some("complete") authoritative=Some(true) verdict=Some("verified") replay_match=Some(true) events_schema_ok=true
  - PASS `no_duplicate_payloads_or_event_loss`: before_events=4 new_events=14 inspect_events=18 overlap_ids=0 overlap_payloads=0 duplicate_ids=0 duplicate_payloads=0 no_loss=true
  - PASS `committed_evidence_survives`: fixture_sha256_unchanged=true resume_certificate_intact=Some(true)
- evidence: `{"before_event_count":4,"committed_fixture_sha256_unchanged":true,"duplicate_event_ids":0,"duplicate_payload_digests":0,"inspect_event_count":18,"new_event_count":14,"no_event_loss":true,"pause_schema":"tekmerion.run-pause/1","paused_status_reported":true,"resume_certificate_integrity_intact":true,"resumed_outcome_class":"VERIFIED","resumed_same_run_id":true,"resumed_verdict":"verified"}`

### `offline_evidence_validation` — Offline evidence validation

A fresh agent exports portable evidence and checks it offline from an unrelated temp working directory with its own state dir; valid evidence must be accepted in two calls.

- invocations: 2; stdout_bytes: 47883; stderr_bytes: 0; output_bytes: 47883
- unnecessary_recomputations: 0; elapsed_ms (observed): 39.083; incorrect_agent_decisions: 0
- incorrect decisions: none
- checks:
  - PASS `export_schema_valid`: evidence_portable_schema_ok=true
  - PASS `evidence_export_portable`: exit_code=Some(0) integrity_ok=Some(true) payload_included=Some(true) payload_bytes=27209 payload_nonempty=true verdict_issued=Some(false)
  - PASS `offline_report_schema_valid`: completion_report_schema_ok=true
  - PASS `offline_evidence_accepted`: exit_code=Some(0) verdict=Some("verified") outcome_class=Some("VERIFIED") reused_from_null_or_absent=true certificate_intact=Some(true) isolated_state_created=true state_distinct=true
- evidence: `{"export_integrity_ok":true,"offline_certificate_intact":true,"offline_exit_code":0,"offline_isolated_state_created":true,"offline_outcome_class":"VERIFIED","offline_reused_from_null":true,"offline_state_distinct_from_export":true,"offline_verdict":"verified","payload_bytes":27209,"payload_included":true,"verdict_issued_by_export":false}`

## Limitations

- The fresh agent is a deterministic scripted policy with no LLM, human evaluation or network; it models a minimal command sequence and cannot substitute for human or LLM usability evaluation.
- Elapsed times are wall-clock observations on this host via std::time::Instant; they vary between runs. Pass/fail decisions, counts and byte totals are deterministic and do not depend on timing.
- Scenarios use small committed native certificate fixtures plus a locally constructed truncated certificate; no heavy proof builds, network or repository mutation were performed.
- Discovery output is bounded at 131072 bytes for this benchmark; a larger contract would fail the bounded-output decision rather than being truncated.
- Offline evidence validation in the harness measures valid exported evidence acceptance; tampered-evidence rejection is covered separately by the integration suite.
- Only eight focused scenarios are measured; broad open-ended agent tasks, multi-step planning and human comprehension are out of scope.

## Notes

- Every measured value was produced by real tekmerion CLI subprocess invocations with isolated temporary HOME, TEKMERION_STATE_DIR, working directory and an empty isolated PATH so no external tool or Python is reachable.
- No Python runtime, network, new crate dependency or repository mutation is used by the harness; committed fixtures are only read.
- Agent decisions are checked against deterministic per-scenario ground truth; incorrect decisions are counted and described in incorrect_decision_details.
- Elapsed time is observed on this host and labelled as observed; deterministic decisions and results are independent of wall-clock timing.
- This harness is diagnostic only and is not on the verification verdict path; the verdict remains crate::native::check / crate::native::lrat::check.
