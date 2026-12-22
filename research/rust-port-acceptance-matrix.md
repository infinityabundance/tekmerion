# Rust migration acceptance and retirement matrix (T11.132.4)

Generated deterministically by `port_acceptance --write` from the committed `research/rust-port-inventory.json`, `research/rust-port-inventory.overrides.json`, receipts, native tests, `research/rust-oracle-manifest.json` and any recorded benchmark report. Do not edit by hand: `port_acceptance --check` fails when stale. Criteria are `met`, `partial` or `not-recorded` from recorded evidence only; a receipt note of a limit or deferred path is never promoted to full parity.

## Summary

- Inventory files: 322
- Ported: 29; retired: 293; pending: 0; acceptance rows: 322
- Frozen reference oracles retained permanently: 29
- Ready for retirement after acceptance: 0
- Modules blocked by acceptance gaps: 0
- Status counts in inventory: 29 ported, 293 retired, 0 pending (derived)

### Criteria status counts

| criterion | all met | all partial | all not-recorded | ported met | ported partial | ported not-recorded |
|---|---:|---:|---:|---:|---:|---:|
| `behavioural_parity` | 249 | 62 | 11 | 21 | 8 | 0 |
| `adversarial_parity` | 214 | 91 | 17 | 18 | 11 | 0 |
| `evidence_parity` | 194 | 117 | 11 | 9 | 20 | 0 |
| `runtime_independence` | 298 | 13 | 11 | 25 | 4 | 0 |
| `measured_improvement` | 7 | 315 | 0 | 7 | 22 | 0 |
| `retirement_state` | 322 | 0 | 0 | 29 | 0 | 0 |

### Retirement states

| state | modules |
|---|---:|
| `blocked-pending-acceptance` | 0 |
| `blocked-pending-python-test` | 0 |
| `blocked-pending-python-tests` | 0 |
| `frozen-oracle-retained` | 29 |
| `ready-for-retirement-after-acceptance` | 0 |
| `retired-in-deletion-ledger` | 293 |

## Retirement plan

No Python file is deleted until all acceptance criteria are met, blockers clear, and the orchestrator records a retirement decision. Frozen oracle files listed in research/rust-oracle-manifest.json are retained permanently as read-only reference oracles and are never production verdict authority. A module with acceptance gaps or pending Python tests remains blocked; pending Python tests, Python-spawning Rust tests, and inline Python exceptions are recorded as blockers.

### Frozen oracle manifest

- Path: `research/rust-oracle-manifest.json`
- SHA-256: `791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe`
- Retained permanently: 29 oracle file(s)

| frozen oracle retained |
|---|
| `tools/acceleration_policy.py` |
| `tools/answer_self_containment.py` |
| `tools/answer_version.py` |
| `tools/attempt_budget.py` |
| `tools/attempt_ledger.py` |
| `tools/claim_assessment.py` |
| `tools/classify_sealed_targets.py` |
| `tools/current_evidence.py` |
| `tools/evidence_dimensions.py` |
| `tools/instruction_sim_cache.py` |
| `tools/lemma_cache.py` |
| `tools/library_trust_guard.py` |
| `tools/math_state_snapshot.py` |
| `tools/preserve_binaries.py` |
| `tools/proof_access.py` |
| `tools/redteam_corpus.py` |
| `tools/redteam_pipeline.py` |
| `tools/reserve_populations.py` |
| `tools/reserve_scope.py` |
| `tools/reserve_v4_metadata.py` |
| `tools/sealed_clean_batch.py` |
| `tools/sealed_clean_capture.py` |
| `tools/sealed_clean_image.py` |
| `tools/sealed_preflight.py` |
| `tools/sealed_report.py` |
| `tools/sealed_spend_gate.py` |
| `tools/select_sealed_targets.py` |
| `tools/self_containment_replay.py` |
| `tools/self_containment_status.py` |

### Ready for retirement after acceptance

No module currently has all six acceptance criteria recorded.

### Remaining blockers

- Pending Python tests/fixtures: 0
- Python-spawning Rust tests: 0
- Inline Python exception lines in active shell/CI surfaces: 0
- Modules blocked by pending related Python tests: 0
- Modules blocked by acceptance gaps: 0

## Batch / phase summary

| phase | files | ported | retired | pending | ready | frozen oracles | blocked |
|---|---:|---:|---:|---:|---:|---:|---:|
| T11.131.2 | 9 | 2 | 7 | 0 | 0 | 2 | 0 |
| T11.131.3 | 12 | 0 | 12 | 0 | 0 | 0 | 0 |
| T11.131.4 | 3 | 0 | 3 | 0 | 0 | 0 | 0 |
| T11.131.5 | 12 | 2 | 10 | 0 | 0 | 2 | 0 |
| T11.131.6 | 65 | 17 | 48 | 0 | 0 | 17 | 0 |
| T11.131.7 | 121 | 8 | 113 | 0 | 0 | 8 | 0 |
| T11.131.8 | 100 | 0 | 100 | 0 | 0 | 0 | 0 |

## Per-module acceptance rows

| path | status | subsystem | phase | behavioural | adversarial | evidence | runtime | measured | retirement | state |
|---|---|---|---|---|---|---|---|---|---|---|
| `dev/agent_workflow_demo.py` | retired | `dev-prototypes` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `dev/assurance_lifecycle/demo.py` | retired | `dev-prototypes` | T11.131.7 | partial | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/assurance_lifecycle/lifecycle.py` | retired | `dev-prototypes` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/assurance_lifecycle/test_lifecycle.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `dev/dsfb_discovery/demo.py` | retired | `dev-prototypes` | T11.131.7 | partial | not-recorded | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/dsfb_discovery/discovery.py` | retired | `dev-prototypes` | T11.131.7 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/dsfb_discovery/test_discovery.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/e2e_demo/demo.py` | retired | `dev-prototypes` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `dev/e2e_demo/test_demo.py` | retired | `tests` | T11.131.8 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `dev/failure_store/store.py` | retired | `reference-api` | T11.131.2 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/invariant_placement/demo.py` | retired | `dev-prototypes` | T11.131.7 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/invariant_placement/placement.py` | retired | `dev-prototypes` | T11.131.7 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/invariant_placement/test_placement.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `dev/research_scheduler/schedule.py` | retired | `dev-prototypes` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/test_claim_assessment.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/test_claim_range.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/test_failure_store.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/test_research_scheduler.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `dev/test_tekmerion_api.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/todo_tracker/parser.py` | retired | `dev-prototypes` | T11.131.7 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/todo_tracker/review.py` | retired | `dev-prototypes` | T11.131.7 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/todo_tracker/storage.py` | retired | `dev-prototypes` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `dev/todo_tracker/test_tracker.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `dev/todo_tracker/tests/test_tracker.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `dev/todo_tracker/tracker.py` | retired | `dev-prototypes` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/dev-corpus/ct-loop/gen_loop_select.py` | retired | `corpus-mutation-sealed` | T11.131.6 | not-recorded | partial | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `research/dev-corpus/mont/gen_layout.py` | retired | `corpus-mutation-sealed` | T11.131.6 | not-recorded | partial | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `research/dev-corpus/mont/gen_mont_help_image.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/dev-corpus/mont/gen_mont_help_widths.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/dev-corpus/mont/gen_tactics.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/dev-corpus/mont/test_constructor.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/experiment_identity.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | partial | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/test_experiment_identity.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | partial | partial | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii464/asm_mutations.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii464/generate_variants.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/append_receipt.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/append_receipt_s9.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/finalize_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | not-recorded | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/freeze_run.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/residuals.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/test_freeze_refusal.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/test_generator_defaults.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/test_residuals.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/verify_rerun.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii533/write_receipt.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | not-recorded | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii534/finalize_manifest.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii534/freeze_run.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii534/run_generation.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii534/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii534/test_freeze_refusal.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii548/freeze_run.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii548/run_generation.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii548/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii548/validate_manifest.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii555/evidence/verify_perm.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii555/freeze_run.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii555/make_permuted.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii557/pool.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii557/test_pooled_analysis.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii655/generate_cmadd_variants.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii655/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii655/test_generator.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii664/generate_cmadd_variants.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii664/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii664/test_generator.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii666/generate_cmadd_variants.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii666/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii666/test_generator.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii669/generate_madd_variants.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii669/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii669/test_generator.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii672/generate_madd_variants.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii672/run_part_b.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii672/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii672/test_generator.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii678/classify_reserve.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii678/test_classify_reserve.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii684/recheck_reserve_scope.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | not-recorded | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii691/generate_cmadd_variants.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii691/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii691/test_generator.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii692/generate_cmadd_variants.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii692/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii692/test_generator.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii694/classify_montmul_rows.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii694/test_classifier.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii695/optimisation.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii695/scaling.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii703/reemit_variants.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii703/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii704/generate_cmadd_variants.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii704/run_sweep.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii704/test_generator.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | not-recorded | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii708/report.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii710/gen_event_trace.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii710/upstream_baseline.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii712/classify_montmul_rows.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii712/test_classifier.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | not-recorded | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii713/report.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/experiments/xcii713/test_report.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `research/receipts/t11_126_11-measurements/check53leaves.py` | retired | `research-artifacts` | T11.131.7 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/receipts/t11_126_11-measurements/dfs53.py` | retired | `research-artifacts` | T11.131.7 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/population2/build_artifacts.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/population3/make_exposure_taxonomy.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/population3/select_population3.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve1/select_reserve1.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve2/apply_spend.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve2/build_preregistration.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve2/select_reserve2.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve3/apply_spend.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve3/attempt2/apply_spend_attempt2.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve3/attempt2/build_manifests.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve3/attempt2/build_preregistration.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve3/attempt2/build_run_result.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve3/attempt2/void_attempt1.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve3/build_manifests.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve3/build_preregistration.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve3/build_targets.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/sealed/reserve3/select_reserve3.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/specs/go_addmulvvw_oracle.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `research/specs/godiff/compare.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tekmerion-discovery-001/build_manifest.py` | retired | `discovery` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/bound_observation_fixture.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/fixtures/sealed/synthetic_compiler.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_acceleration_policy.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_answer_self_containment.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_answer_version.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_arith_boundary.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_attempt_budget.py` | retired | `tests` | T11.131.8 | met | not-recorded | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_bounded_parallel.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_bridge_cache_retention.py` | retired | `tests` | T11.131.8 | met | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_bridge_fwd_cert.py` | retired | `tests` | T11.131.8 | met | not-recorded | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_cap_rss.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_cargo_guard.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_clean_provenance_status.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_commit_attribution.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_concrete_counterexample.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_coverage_frontier.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_current_evidence_certificate_join.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_dependency_closure.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_dev_jail.py` | retired | `tests` | T11.131.8 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_doctrine_progress.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_dsfb_discovery.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_engine_prediction.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_evidence_source_identity.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_evidence_store.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_extract_sealed_queries.py` | retired | `tests` | T11.131.8 | met | not-recorded | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_failed_construction_benchmark.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_failure_memory.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_generic_width_instantiation.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_hf_direct_sync.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_incremental_dsfb.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_instruction_sim_cache.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_lemma_cache.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_lifecycle_perf_receipt.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_linear_bound_cert.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_marginal_cost.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_math_state_snapshot.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_mathematical_transaction.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_mem_policy.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_memory_ledger.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_modular_arith.py` | retired | `tests` | T11.131.8 | met | not-recorded | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_mont_help_preloaded_image.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_mutation_harness.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_native_arith_check.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_pending_repair_ledger.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_performance_ambitions_report.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_product_lattice.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_proof_access.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_rate_confidence_report.py` | retired | `tests` | T11.131.8 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_rate_stats.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_redteam_corpus.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_redteam_pipeline.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_reserve_populations.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_reserve_scope.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_rss_sampler.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sampled_mutation.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sealed_bench_schema.py` | retired | `tests` | T11.131.8 | met | not-recorded | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sealed_clean_batch.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sealed_clean_image.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sealed_clean_tomont.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sealed_perf_gate.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sealed_preflight.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sealed_report.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sealed_spend_gate.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sealed_verdict_wording.py` | retired | `tests` | T11.131.8 | met | not-recorded | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_select_sealed_targets.py` | retired | `tests` | T11.131.8 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_self_containment_admission.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_self_containment_status.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_sparse_linear_cert.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_supersession.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_t111120_final_prereg.py` | retired | `tests` | T11.131.8 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_t111121_outcome_labels.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_t11_118_5_void_attempt2.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_t11_118_6_spent_eligibility.py` | retired | `tests` | T11.131.8 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_t11_118_7_attempt_ledger.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_t11_118_8_ots_status.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_tekmerion_api_extensions.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_template_provenance.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_tiered_exact_arith.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_todo_lint.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_tomont_memory_diagnosis.py` | retired | `tests` | T11.131.8 | met | not-recorded | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_xcii708_report.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_xcii710_event_trace.py` | retired | `tests` | T11.131.8 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_xcii713_report.py` | retired | `tests` | T11.131.8 | met | not-recorded | met | met | partial | met | `retired-in-deletion-ledger` |
| `tests/test_xcii771_mutation_survivors.py` | retired | `tests` | T11.131.8 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/acceleration_policy.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/answer_self_containment.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/answer_version.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/arith_boundary.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/arm_registry_coverage.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/attempt_budget.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/attempt_ledger.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/bound_observation_from_capture.py` | retired | `reference-api` | T11.131.2 | partial | not-recorded | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/bounded_parallel_bench.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/carry_mask_replay.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/claim_assessment.py` | ported | `reference-api` | T11.131.2 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/claim_range_check.py` | retired | `reference-api` | T11.131.2 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/classify_sealed_targets.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/clean_provenance_status.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/commit_attribution.py` | retired | `governance` | T11.131.5 | met | met | met | partial | partial | met | `retired-in-deletion-ledger` |
| `tools/commit_subject_check.py` | retired | `governance` | T11.131.5 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/concrete_counterexample.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/conservation_digests.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/coverage_frontier.py` | retired | `measurement` | T11.131.3 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/coverage_frontier_metamorphic.py` | retired | `measurement` | T11.131.3 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/coverage_lattice.py` | retired | `reference-api` | T11.131.2 | partial | not-recorded | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/current_evidence.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/dependency_closure.py` | retired | `reference-api` | T11.131.2 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/dev_corpus_cmul.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/dev_corpus_cmul_real.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/dev_corpus_mod.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/dev_corpus_mont.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/dev_corpus_tomont.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/dev_corpus_tomont_real.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/doctrine_progress.py` | retired | `measurement` | T11.131.3 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/emission_census.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/engine_prediction.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/evidence_dimensions.py` | ported | `reference-api` | T11.131.2 | met | partial | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/evidence_store.py` | retired | `evidence-benchmark` | T11.131.4 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/extract_sealed_queries.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/failed_construction_benchmark.py` | retired | `evidence-benchmark` | T11.131.4 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/failure_memory.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/freeze_sealed_engine.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/frozen_artifact.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | partial | partial | met | `retired-in-deletion-ledger` |
| `tools/go_addmulvvw_dims_check.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/go_addmulvvw_freeze_gate.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/hand_choices.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/hf_direct_sync.py` | retired | `governance` | T11.131.5 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/hf_mirror_map.py` | retired | `governance` | T11.131.5 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/incremental_dsfb_bench.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/instruction_sim_cache.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/lemma_cache.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/library_trust_guard.py` | ported | `governance` | T11.131.5 | partial | partial | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/lifecycle_perf_receipt.py` | retired | `measurement` | T11.131.3 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/linear_bound_cert.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/make_sealed_manifest.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/marginal_cost.py` | retired | `measurement` | T11.131.3 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/math_state_snapshot.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/mathematical_transaction.py` | retired | `evidence-benchmark` | T11.131.4 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/mem_policy.py` | retired | `measurement` | T11.131.3 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/memory_ledger.py` | retired | `measurement` | T11.131.3 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/modular_arith.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/mont_calculus_metrics.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/mutation_harness.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | met | `retired-in-deletion-ledger` |
| `tools/n25519_reduce_replay.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/ots_status.py` | retired | `measurement` | T11.131.3 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/pending_repair_ledger.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/performance_ambitions_report.py` | retired | `measurement` | T11.131.3 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/preserve_binaries.py` | ported | `governance` | T11.131.5 | met | partial | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/product_lattice.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/product_lattice_fixtures.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/profile_sealed_check.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/proof_access.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | partial | partial | met | `frozen-oracle-retained` |
| `tools/proof_dag_build.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/rate_confidence_report.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/rate_stats.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/re_adjudicate.py` | retired | `governance` | T11.131.5 | met | met | met | partial | partial | met | `retired-in-deletion-ledger` |
| `tools/receipt_lint.py` | retired | `governance` | T11.131.5 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/redteam_corpus.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/redteam_pipeline.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/research_dashboard.py` | retired | `measurement` | T11.131.3 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/reserve_populations.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/reserve_scope.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `frozen-oracle-retained` |
| `tools/reserve_v4_metadata.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `frozen-oracle-retained` |
| `tools/rss_sampler.py` | retired | `measurement` | T11.131.3 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/sampled_mutation.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | met | `retired-in-deletion-ledger` |
| `tools/scalar_calculus_metrics.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/sealed_bench.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/sealed_clean_batch.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/sealed_clean_capture.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | met | `frozen-oracle-retained` |
| `tools/sealed_clean_fork_selftest.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | met | `retired-in-deletion-ledger` |
| `tools/sealed_clean_image.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/sealed_clean_parallel_selftest.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/sealed_perf_gate.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | met | `retired-in-deletion-ledger` |
| `tools/sealed_preflight.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | met | `frozen-oracle-retained` |
| `tools/sealed_refusal_census.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/sealed_report.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/sealed_spend_gate.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/select_sealed_targets.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | met | met | `frozen-oracle-retained` |
| `tools/self_containment_replay.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | met | `frozen-oracle-retained` |
| `tools/self_containment_status.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/session_budget.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/sparse_linear_bench.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/strict_endpoint.py` | retired | `governance` | T11.131.5 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/supersession.py` | retired | `reference-api` | T11.131.2 | partial | not-recorded | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/tekmerion_api.py` | retired | `reference-api` | T11.131.2 | not-recorded | partial | not-recorded | not-recorded | partial | met | `retired-in-deletion-ledger` |
| `tools/template_provenance.py` | retired | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/test_hf_mirror_map.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/test_research_dashboard.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/test_session_budget.py` | retired | `tests` | T11.131.8 | met | met | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/test_variant_manifest.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/test_variant_target_manifest.py` | retired | `tests` | T11.131.8 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/tiered_exact_arith_bench.py` | retired | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/todo_index.py` | retired | `governance` | T11.131.5 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/todo_lint.py` | retired | `governance` | T11.131.5 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/todo_split.py` | retired | `governance` | T11.131.5 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/tomont_memory_diagnosis.py` | retired | `measurement` | T11.131.3 | partial | partial | partial | met | partial | met | `retired-in-deletion-ledger` |
| `tools/validate_barrier_manifest.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/variant_manifest.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |
| `tools/variant_target_manifest.py` | retired | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `retired-in-deletion-ledger` |

Reasons and evidence paths for every criterion are recorded in `research/rust-port-acceptance-matrix.json`.
