# Rust migration acceptance and retirement matrix (T11.132.4)

Generated deterministically by `port_acceptance --write` from the committed `research/rust-port-inventory.json`, `research/rust-port-inventory.overrides.json`, receipts, native tests, `research/rust-oracle-manifest.json` and any recorded benchmark report. Do not edit by hand: `port_acceptance --check` fails when stale. Criteria are `met`, `partial` or `not-recorded` from recorded evidence only; a receipt note of a limit or deferred path is never promoted to full parity.

## Summary

- Inventory files: 322
- Ported: 267; pending: 55; acceptance rows: 322
- Frozen reference oracles retained permanently: 12
- Ready for retirement after acceptance: 101
- Modules blocked by acceptance gaps: 118
- Status counts in inventory: 267 ported, 55 pending (derived)

### Criteria status counts

| criterion | all met | all partial | all not-recorded | ported met | ported partial | ported not-recorded |
|---|---:|---:|---:|---:|---:|---:|
| `behavioural_parity` | 188 | 68 | 66 | 188 | 68 | 11 |
| `adversarial_parity` | 160 | 88 | 74 | 160 | 88 | 19 |
| `evidence_parity` | 176 | 80 | 66 | 176 | 80 | 11 |
| `runtime_independence` | 243 | 13 | 66 | 243 | 13 | 11 |
| `measured_improvement` | 7 | 260 | 55 | 7 | 260 | 0 |
| `retirement_state` | 113 | 154 | 55 | 113 | 154 | 0 |

### Retirement states

| state | modules |
|---|---:|
| `blocked-pending-acceptance` | 118 |
| `blocked-pending-python-test` | 55 |
| `blocked-pending-python-tests` | 36 |
| `frozen-oracle-retained` | 12 |
| `ready-for-retirement-after-acceptance` | 101 |

## Retirement plan

No Python file is deleted until all acceptance criteria are met, blockers clear, and the orchestrator records a retirement decision. Frozen oracle files listed in research/rust-oracle-manifest.json are retained permanently as read-only reference oracles and are never production verdict authority. A module with acceptance gaps or pending Python tests remains blocked; pending Python tests, Python-spawning Rust tests, and inline Python exceptions are recorded as blockers.

### Frozen oracle manifest

- Path: `research/rust-oracle-manifest.json`
- SHA-256: `e40656818fd5355382393e903e646dca26f7629abe6d03f592b2ea1492354523`
- Retained permanently: 12 oracle file(s)

| frozen oracle retained |
|---|
| `tools/answer_self_containment.py` |
| `tools/classify_sealed_targets.py` |
| `tools/proof_access.py` |
| `tools/redteam_corpus.py` |
| `tools/redteam_pipeline.py` |
| `tools/reserve_populations.py` |
| `tools/reserve_scope.py` |
| `tools/reserve_v4_metadata.py` |
| `tools/sealed_report.py` |
| `tools/select_sealed_targets.py` |
| `tools/self_containment_replay.py` |
| `tools/self_containment_status.py` |

### Ready for retirement after acceptance

- `dev/failure_store/store.py`
- `dev/test_claim_assessment.py`
- `dev/test_claim_range.py`
- `research/dev-corpus/mont/gen_mont_help_image.py`
- `research/dev-corpus/mont/gen_mont_help_widths.py`
- `research/dev-corpus/mont/gen_tactics.py`
- `research/dev-corpus/mont/test_constructor.py`
- `research/experiments/xcii464/asm_mutations.py`
- `research/experiments/xcii533/append_receipt.py`
- `research/experiments/xcii533/freeze_run.py`
- `research/experiments/xcii533/residuals.py`
- `research/experiments/xcii533/test_freeze_refusal.py`
- `research/experiments/xcii533/test_generator_defaults.py`
- `research/experiments/xcii534/finalize_manifest.py`
- `research/experiments/xcii534/freeze_run.py`
- `research/experiments/xcii534/test_freeze_refusal.py`
- `research/experiments/xcii548/freeze_run.py`
- `research/experiments/xcii548/validate_manifest.py`
- `research/experiments/xcii555/evidence/verify_perm.py`
- `research/experiments/xcii555/freeze_run.py`
- `research/experiments/xcii555/make_permuted.py`
- `research/experiments/xcii557/pool.py`
- `research/experiments/xcii655/generate_cmadd_variants.py`
- `research/experiments/xcii655/run_sweep.py`
- `research/experiments/xcii655/test_generator.py`
- `research/experiments/xcii664/generate_cmadd_variants.py`
- `research/experiments/xcii664/run_sweep.py`
- `research/experiments/xcii664/test_generator.py`
- `research/experiments/xcii666/generate_cmadd_variants.py`
- `research/experiments/xcii666/run_sweep.py`
- `research/experiments/xcii666/test_generator.py`
- `research/experiments/xcii669/generate_madd_variants.py`
- `research/experiments/xcii669/run_sweep.py`
- `research/experiments/xcii669/test_generator.py`
- `research/experiments/xcii672/generate_madd_variants.py`
- `research/experiments/xcii672/run_part_b.py`
- `research/experiments/xcii672/run_sweep.py`
- `research/experiments/xcii672/test_generator.py`
- `research/sealed/population2/build_artifacts.py`
- `research/sealed/population3/make_exposure_taxonomy.py`
- `research/sealed/reserve2/apply_spend.py`
- `research/sealed/reserve2/build_preregistration.py`
- `research/sealed/reserve2/select_reserve2.py`
- `research/sealed/reserve3/attempt2/build_manifests.py`
- `research/sealed/reserve3/attempt2/build_preregistration.py`
- `research/sealed/reserve3/attempt2/build_run_result.py`
- `research/sealed/reserve3/attempt2/void_attempt1.py`
- `research/sealed/reserve3/build_manifests.py`
- `research/sealed/reserve3/build_preregistration.py`
- `research/sealed/reserve3/select_reserve3.py`
- `research/specs/go_addmulvvw_oracle.py`
- `research/specs/godiff/compare.py`
- `tekmerion-discovery-001/build_manifest.py`
- `tests/test_current_evidence_certificate_join.py`
- `tests/test_evidence_source_identity.py`
- `tests/test_generic_width_instantiation.py`
- `tests/test_native_arith_check.py`
- `tests/test_redteam_corpus.py`
- `tests/test_redteam_pipeline.py`
- `tests/test_sealed_clean_batch.py`
- `tests/test_self_containment_admission.py`
- `tests/test_supersession.py`
- `tests/test_t111121_outcome_labels.py`
- `tests/test_t11_118_8_ots_status.py`
- `tests/test_xcii708_report.py`
- `tools/arith_boundary.py`
- `tools/attempt_ledger.py`
- `tools/bounded_parallel_bench.py`
- `tools/carry_mask_replay.py`
- `tools/claim_assessment.py`
- `tools/clean_provenance_status.py`
- `tools/commit_subject_check.py`
- `tools/concrete_counterexample.py`
- `tools/conservation_digests.py`
- `tools/current_evidence.py`
- `tools/dev_corpus_mod.py`
- `tools/dev_corpus_tomont.py`
- `tools/dev_corpus_tomont_real.py`
- `tools/emission_census.py`
- `tools/extract_sealed_queries.py`
- `tools/failure_memory.py`
- `tools/freeze_sealed_engine.py`
- `tools/go_addmulvvw_dims_check.py`
- `tools/go_addmulvvw_freeze_gate.py`
- `tools/hand_choices.py`
- `tools/incremental_dsfb_bench.py`
- `tools/make_sealed_manifest.py`
- `tools/n25519_reduce_replay.py`
- `tools/performance_ambitions_report.py`
- `tools/product_lattice_fixtures.py`
- `tools/proof_dag_build.py`
- `tools/rate_confidence_report.py`
- `tools/receipt_lint.py`
- `tools/scalar_calculus_metrics.py`
- `tools/sealed_refusal_census.py`
- `tools/session_budget.py`
- `tools/sparse_linear_bench.py`
- `tools/strict_endpoint.py`
- `tools/test_variant_manifest.py`
- `tools/tiered_exact_arith_bench.py`
- `tools/variant_manifest.py`

### Remaining blockers

- Pending Python tests/fixtures: 55
- Python-spawning Rust tests: 11
- Inline Python exception lines in active shell/CI surfaces: 16
- Modules blocked by pending related Python tests: 38
- Modules blocked by acceptance gaps: 118

#### Python-spawning Rust tests

| test file | line(s) |
|---|---|
| `tests/checker_controls.rs` | 70, 83 |
| `tests/commit_subject.rs` | 94, 106, 119, 197 |
| `tests/evidence_key.rs` | 30 |
| `tests/evidence_lifecycle.rs` | 70, 84, 104, 134, 293, 315, 1646, 1827 |
| `tests/receipt_lint.rs` | 42, 80 |
| `tests/sealed_bench.rs` | 86 |
| `tests/withholding_protocol.rs` | 29 |
| `tests/xcii218_sealed_targets.rs` | 33, 50 |
| `tests/xcii227_strata.rs` | 181 |
| `tests/xcii228_sealed_freeze.rs` | 126, 379 |
| `tests/xcii230_selector_invariance.rs` | 71, 88, 121, 163 |

#### Inline Python exception lines

| surface | line | reason |
|---|---:|---|
| `tools/barrier_selfcheck.sh` | 37 | barrier self-check log inspection inline helper; no native replacement yet |
| `tools/barrier_selfcheck.sh` | 47 | barrier self-check log inspection inline helper; no native replacement yet |
| `tools/barrier_selfcheck.sh` | 115 | barrier self-check network-isolation probes use the system Python interpreter available inside the barrier view |
| `tools/barrier_selfcheck.sh` | 116 | barrier self-check network-isolation probes use the system Python interpreter available inside the barrier view |
| `tools/barrier_selfcheck.sh` | 127 | barrier self-check network-isolation probes use the system Python interpreter available inside the barrier view |
| `tools/barrier_selfcheck.sh` | 128 | barrier self-check network-isolation probes use the system Python interpreter available inside the barrier view |
| `tools/check_kernel_library.sh` | 80 | kernel-library transcript comparison inline helper; no native replacement yet |
| `tools/check_kernel_library.sh` | 146 | kernel-library madd-library regeneration comparison inline helper; no native replacement yet |
| `tools/provenance_figures.sh` | 13 | provenance figure renderer inline helper; no native replacement yet |
| `tools/provenance_profiles.sh` | 21 | provenance profile block generator inline helper; no native replacement yet |
| `tools/residual_capture.sh` | 77 | external s2n-bignum bench retrieval script (not repository Python tooling) |
| `tools/residual_capture.sh` | 88 | retrospective residual prefix extraction inline helper; no native replacement yet |
| `tools/run_traces.sh` | 314 | external tracer-tools helper under .bench (not repository Python tooling) |
| `tools/sealed_jail_selftest.sh` | 48 | sealed-jail self-test manifest decode/attestation inline helper; no native replacement yet |
| `tools/sealed_jail_selftest.sh` | 170 | sealed-jail self-test guard-manifest decode inline helper; no native replacement yet |
| `tools/sealed_jail_selftest.sh` | 223 | sealed-jail self-test local attestation inline helper; no native replacement yet |

#### Pending Python tests and fixtures

| path | status | phase | kind |
|---|---|---|---|
| `dev/assurance_lifecycle/test_lifecycle.py` | pending | T11.131.8 | test |
| `dev/dsfb_discovery/test_discovery.py` | pending | T11.131.8 | test |
| `dev/test_failure_store.py` | pending | T11.131.8 | test |
| `dev/test_research_scheduler.py` | pending | T11.131.8 | test |
| `dev/test_tekmerion_api.py` | pending | T11.131.8 | test |
| `dev/todo_tracker/test_tracker.py` | pending | T11.131.8 | test |
| `dev/todo_tracker/tests/test_tracker.py` | pending | T11.131.8 | test |
| `tests/bound_observation_fixture.py` | pending | T11.131.8 | fixture |
| `tests/fixtures/sealed/synthetic_compiler.py` | pending | T11.131.8 | fixture |
| `tests/test_acceleration_policy.py` | pending | T11.131.8 | test |
| `tests/test_answer_version.py` | pending | T11.131.8 | test |
| `tests/test_attempt_budget.py` | pending | T11.131.8 | test |
| `tests/test_bounded_parallel.py` | pending | T11.131.8 | test |
| `tests/test_bridge_fwd_cert.py` | pending | T11.131.8 | test |
| `tests/test_cap_rss.py` | pending | T11.131.8 | test |
| `tests/test_coverage_frontier.py` | pending | T11.131.8 | test |
| `tests/test_dependency_closure.py` | pending | T11.131.8 | test |
| `tests/test_dsfb_discovery.py` | pending | T11.131.8 | test |
| `tests/test_engine_prediction.py` | pending | T11.131.8 | test |
| `tests/test_evidence_store.py` | pending | T11.131.8 | test |
| `tests/test_failed_construction_benchmark.py` | pending | T11.131.8 | test |
| `tests/test_hf_direct_sync.py` | pending | T11.131.8 | test |
| `tests/test_incremental_dsfb.py` | pending | T11.131.8 | test |
| `tests/test_instruction_sim_cache.py` | pending | T11.131.8 | test |
| `tests/test_lemma_cache.py` | pending | T11.131.8 | test |
| `tests/test_lifecycle_perf_receipt.py` | pending | T11.131.8 | test |
| `tests/test_linear_bound_cert.py` | pending | T11.131.8 | test |
| `tests/test_marginal_cost.py` | pending | T11.131.8 | test |
| `tests/test_math_state_snapshot.py` | pending | T11.131.8 | test |
| `tests/test_mathematical_transaction.py` | pending | T11.131.8 | test |
| `tests/test_mem_policy.py` | pending | T11.131.8 | test |
| `tests/test_memory_ledger.py` | pending | T11.131.8 | test |
| `tests/test_modular_arith.py` | pending | T11.131.8 | test |
| `tests/test_mont_help_preloaded_image.py` | pending | T11.131.8 | test |
| `tests/test_mutation_harness.py` | pending | T11.131.8 | test |
| `tests/test_pending_repair_ledger.py` | pending | T11.131.8 | test |
| `tests/test_product_lattice.py` | pending | T11.131.8 | test |
| `tests/test_rate_stats.py` | pending | T11.131.8 | test |
| `tests/test_reserve_populations.py` | pending | T11.131.8 | test |
| `tests/test_reserve_scope.py` | pending | T11.131.8 | test |
| `tests/test_rss_sampler.py` | pending | T11.131.8 | test |
| `tests/test_sampled_mutation.py` | pending | T11.131.8 | test |
| `tests/test_sealed_clean_image.py` | pending | T11.131.8 | test |
| `tests/test_sealed_clean_tomont.py` | pending | T11.131.8 | test |
| `tests/test_sealed_perf_gate.py` | pending | T11.131.8 | test |
| `tests/test_sealed_preflight.py` | pending | T11.131.8 | test |
| `tests/test_sealed_spend_gate.py` | pending | T11.131.8 | test |
| `tests/test_sparse_linear_cert.py` | pending | T11.131.8 | test |
| `tests/test_t11_118_5_void_attempt2.py` | pending | T11.131.8 | test |
| `tests/test_t11_118_7_attempt_ledger.py` | pending | T11.131.8 | test |
| `tests/test_tekmerion_api_extensions.py` | pending | T11.131.8 | test |
| `tests/test_template_provenance.py` | pending | T11.131.8 | test |
| `tests/test_tiered_exact_arith.py` | pending | T11.131.8 | test |
| `tools/test_research_dashboard.py` | pending | T11.131.8 | test |
| `tools/test_variant_target_manifest.py` | pending | T11.131.8 | test |

## Batch / phase summary

| phase | files | ported | pending | ready | frozen oracles | blocked |
|---|---:|---:|---:|---:|---:|---:|
| T11.131.2 | 9 | 9 | 0 | 2 | 0 | 7 |
| T11.131.3 | 12 | 12 | 0 | 1 | 0 | 11 |
| T11.131.4 | 3 | 3 | 0 | 0 | 0 | 3 |
| T11.131.5 | 12 | 12 | 0 | 3 | 0 | 9 |
| T11.131.6 | 65 | 65 | 0 | 27 | 10 | 28 |
| T11.131.7 | 121 | 121 | 0 | 53 | 2 | 66 |
| T11.131.8 | 100 | 45 | 55 | 15 | 0 | 85 |

## Per-module acceptance rows

| path | status | subsystem | phase | behavioural | adversarial | evidence | runtime | measured | retirement | state |
|---|---|---|---|---|---|---|---|---|---|---|
| `dev/agent_workflow_demo.py` | ported | `dev-prototypes` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `dev/assurance_lifecycle/demo.py` | ported | `dev-prototypes` | T11.131.7 | partial | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `dev/assurance_lifecycle/lifecycle.py` | ported | `dev-prototypes` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `dev/assurance_lifecycle/test_lifecycle.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `dev/dsfb_discovery/demo.py` | ported | `dev-prototypes` | T11.131.7 | partial | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `dev/dsfb_discovery/discovery.py` | ported | `dev-prototypes` | T11.131.7 | partial | not-recorded | met | met | partial | partial | `blocked-pending-python-tests` |
| `dev/dsfb_discovery/test_discovery.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `dev/e2e_demo/demo.py` | ported | `dev-prototypes` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `dev/e2e_demo/test_demo.py` | ported | `tests` | T11.131.8 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `dev/failure_store/store.py` | ported | `reference-api` | T11.131.2 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `dev/invariant_placement/demo.py` | ported | `dev-prototypes` | T11.131.7 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `dev/invariant_placement/placement.py` | ported | `dev-prototypes` | T11.131.7 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `dev/invariant_placement/test_placement.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `dev/research_scheduler/schedule.py` | ported | `dev-prototypes` | T11.131.7 | partial | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `dev/test_claim_assessment.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `dev/test_claim_range.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `dev/test_failure_store.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `dev/test_research_scheduler.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `dev/test_tekmerion_api.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `dev/todo_tracker/parser.py` | ported | `dev-prototypes` | T11.131.7 | partial | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `dev/todo_tracker/review.py` | ported | `dev-prototypes` | T11.131.7 | partial | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `dev/todo_tracker/storage.py` | ported | `dev-prototypes` | T11.131.7 | partial | not-recorded | partial | met | partial | partial | `blocked-pending-acceptance` |
| `dev/todo_tracker/test_tracker.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `dev/todo_tracker/tests/test_tracker.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `dev/todo_tracker/tracker.py` | ported | `dev-prototypes` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-python-tests` |
| `research/dev-corpus/ct-loop/gen_loop_select.py` | ported | `corpus-mutation-sealed` | T11.131.6 | not-recorded | partial | not-recorded | not-recorded | partial | partial | `blocked-pending-acceptance` |
| `research/dev-corpus/mont/gen_layout.py` | ported | `corpus-mutation-sealed` | T11.131.6 | not-recorded | partial | not-recorded | not-recorded | partial | partial | `blocked-pending-acceptance` |
| `research/dev-corpus/mont/gen_mont_help_image.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/dev-corpus/mont/gen_mont_help_widths.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/dev-corpus/mont/gen_tactics.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/dev-corpus/mont/test_constructor.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/experiment_identity.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | partial | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/test_experiment_identity.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | partial | partial | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii464/asm_mutations.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii464/generate_variants.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii533/append_receipt.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii533/append_receipt_s9.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii533/finalize_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii533/freeze_run.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii533/residuals.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii533/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii533/test_freeze_refusal.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii533/test_generator_defaults.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii533/test_residuals.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii533/verify_rerun.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii533/write_receipt.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii534/finalize_manifest.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii534/freeze_run.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii534/run_generation.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii534/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii534/test_freeze_refusal.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii548/freeze_run.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii548/run_generation.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii548/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii548/validate_manifest.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii555/evidence/verify_perm.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii555/freeze_run.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii555/make_permuted.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii557/pool.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii557/test_pooled_analysis.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii655/generate_cmadd_variants.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii655/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii655/test_generator.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii664/generate_cmadd_variants.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii664/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii664/test_generator.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii666/generate_cmadd_variants.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii666/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii666/test_generator.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii669/generate_madd_variants.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii669/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii669/test_generator.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii672/generate_madd_variants.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii672/run_part_b.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii672/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii672/test_generator.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/experiments/xcii678/classify_reserve.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii678/test_classify_reserve.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii684/recheck_reserve_scope.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii691/generate_cmadd_variants.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii691/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii691/test_generator.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii692/generate_cmadd_variants.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii692/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii692/test_generator.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii694/classify_montmul_rows.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii694/test_classifier.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii695/optimisation.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii695/scaling.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii703/reemit_variants.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii703/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii704/generate_cmadd_variants.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii704/run_sweep.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii704/test_generator.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | not-recorded | not-recorded | not-recorded | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii708/report.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii710/gen_event_trace.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii710/upstream_baseline.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii712/classify_montmul_rows.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii712/test_classifier.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | not-recorded | not-recorded | not-recorded | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii713/report.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/experiments/xcii713/test_report.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | not-recorded | partial | not-recorded | not-recorded | partial | partial | `blocked-pending-acceptance` |
| `research/receipts/t11_126_11-measurements/check53leaves.py` | ported | `research-artifacts` | T11.131.7 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `research/receipts/t11_126_11-measurements/dfs53.py` | ported | `research-artifacts` | T11.131.7 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `research/sealed/population2/build_artifacts.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/population3/make_exposure_taxonomy.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/population3/select_population3.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `research/sealed/reserve1/select_reserve1.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `research/sealed/reserve2/apply_spend.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/reserve2/build_preregistration.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/reserve2/select_reserve2.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/reserve3/apply_spend.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `research/sealed/reserve3/attempt2/apply_spend_attempt2.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `research/sealed/reserve3/attempt2/build_manifests.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/reserve3/attempt2/build_preregistration.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/reserve3/attempt2/build_run_result.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/reserve3/attempt2/void_attempt1.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/reserve3/build_manifests.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/reserve3/build_preregistration.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/sealed/reserve3/build_targets.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `research/sealed/reserve3/select_reserve3.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/specs/go_addmulvvw_oracle.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `research/specs/godiff/compare.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tekmerion-discovery-001/build_manifest.py` | ported | `discovery` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/bound_observation_fixture.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/fixtures/sealed/synthetic_compiler.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_acceleration_policy.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_answer_self_containment.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_answer_version.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_arith_boundary.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_attempt_budget.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_bounded_parallel.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_bridge_cache_retention.py` | ported | `tests` | T11.131.8 | met | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_bridge_fwd_cert.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_cap_rss.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_cargo_guard.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_clean_provenance_status.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_commit_attribution.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_concrete_counterexample.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_coverage_frontier.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_current_evidence_certificate_join.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_dependency_closure.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_dev_jail.py` | ported | `tests` | T11.131.8 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_doctrine_progress.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_dsfb_discovery.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_engine_prediction.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_evidence_source_identity.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_evidence_store.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_extract_sealed_queries.py` | ported | `tests` | T11.131.8 | met | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_failed_construction_benchmark.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_failure_memory.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_generic_width_instantiation.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_hf_direct_sync.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_incremental_dsfb.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_instruction_sim_cache.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_lemma_cache.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_lifecycle_perf_receipt.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_linear_bound_cert.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_marginal_cost.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_math_state_snapshot.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_mathematical_transaction.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_mem_policy.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_memory_ledger.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_modular_arith.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_mont_help_preloaded_image.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_mutation_harness.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_native_arith_check.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_pending_repair_ledger.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_performance_ambitions_report.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_product_lattice.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_proof_access.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_rate_confidence_report.py` | ported | `tests` | T11.131.8 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_rate_stats.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_redteam_corpus.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_redteam_pipeline.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_reserve_populations.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_reserve_scope.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_rss_sampler.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_sampled_mutation.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_sealed_bench_schema.py` | ported | `tests` | T11.131.8 | met | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_sealed_clean_batch.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_sealed_clean_image.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_sealed_clean_tomont.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_sealed_perf_gate.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_sealed_preflight.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_sealed_report.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_sealed_spend_gate.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_sealed_verdict_wording.py` | ported | `tests` | T11.131.8 | met | not-recorded | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_select_sealed_targets.py` | ported | `tests` | T11.131.8 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_self_containment_admission.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_self_containment_status.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_sparse_linear_cert.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_supersession.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_t111120_final_prereg.py` | ported | `tests` | T11.131.8 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_t111121_outcome_labels.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_t11_118_5_void_attempt2.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_t11_118_6_spent_eligibility.py` | ported | `tests` | T11.131.8 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_t11_118_7_attempt_ledger.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_t11_118_8_ots_status.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_tekmerion_api_extensions.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_template_provenance.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_tiered_exact_arith.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tests/test_todo_lint.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_tomont_memory_diagnosis.py` | ported | `tests` | T11.131.8 | met | not-recorded | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_xcii708_report.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tests/test_xcii710_event_trace.py` | ported | `tests` | T11.131.8 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_xcii713_report.py` | ported | `tests` | T11.131.8 | met | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `tests/test_xcii771_mutation_survivors.py` | ported | `tests` | T11.131.8 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/acceleration_policy.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/answer_self_containment.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | partial | met | partial | met | `frozen-oracle-retained` |
| `tools/answer_version.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/arith_boundary.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/arm_registry_coverage.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/attempt_budget.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/attempt_ledger.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/bound_observation_from_capture.py` | ported | `reference-api` | T11.131.2 | partial | not-recorded | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/bounded_parallel_bench.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/carry_mask_replay.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/claim_assessment.py` | ported | `reference-api` | T11.131.2 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/claim_range_check.py` | ported | `reference-api` | T11.131.2 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/classify_sealed_targets.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/clean_provenance_status.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/commit_attribution.py` | ported | `governance` | T11.131.5 | met | met | met | partial | partial | partial | `blocked-pending-acceptance` |
| `tools/commit_subject_check.py` | ported | `governance` | T11.131.5 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/concrete_counterexample.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/conservation_digests.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/coverage_frontier.py` | ported | `measurement` | T11.131.3 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/coverage_frontier_metamorphic.py` | ported | `measurement` | T11.131.3 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/coverage_lattice.py` | ported | `reference-api` | T11.131.2 | partial | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/current_evidence.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/dependency_closure.py` | ported | `reference-api` | T11.131.2 | partial | partial | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/dev_corpus_cmul.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/dev_corpus_cmul_real.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/dev_corpus_mod.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/dev_corpus_mont.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/dev_corpus_tomont.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/dev_corpus_tomont_real.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/doctrine_progress.py` | ported | `measurement` | T11.131.3 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/emission_census.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/engine_prediction.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/evidence_dimensions.py` | ported | `reference-api` | T11.131.2 | partial | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/evidence_store.py` | ported | `evidence-benchmark` | T11.131.4 | partial | partial | partial | met | partial | partial | `blocked-pending-python-tests` |
| `tools/extract_sealed_queries.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/failed_construction_benchmark.py` | ported | `evidence-benchmark` | T11.131.4 | partial | partial | partial | met | partial | partial | `blocked-pending-python-tests` |
| `tools/failure_memory.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/freeze_sealed_engine.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/frozen_artifact.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | partial | partial | partial | `blocked-pending-acceptance` |
| `tools/go_addmulvvw_dims_check.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/go_addmulvvw_freeze_gate.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/hand_choices.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/hf_direct_sync.py` | ported | `governance` | T11.131.5 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/hf_mirror_map.py` | ported | `governance` | T11.131.5 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/incremental_dsfb_bench.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/instruction_sim_cache.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/lemma_cache.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/library_trust_guard.py` | ported | `governance` | T11.131.5 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/lifecycle_perf_receipt.py` | ported | `measurement` | T11.131.3 | partial | partial | partial | met | partial | partial | `blocked-pending-python-tests` |
| `tools/linear_bound_cert.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/make_sealed_manifest.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/marginal_cost.py` | ported | `measurement` | T11.131.3 | met | partial | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/math_state_snapshot.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | met | partial | partial | `blocked-pending-python-tests` |
| `tools/mathematical_transaction.py` | ported | `evidence-benchmark` | T11.131.4 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/mem_policy.py` | ported | `measurement` | T11.131.3 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/memory_ledger.py` | ported | `measurement` | T11.131.3 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/modular_arith.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/mont_calculus_metrics.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/mutation_harness.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | partial | `blocked-pending-python-tests` |
| `tools/n25519_reduce_replay.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/ots_status.py` | ported | `measurement` | T11.131.3 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/pending_repair_ledger.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/performance_ambitions_report.py` | ported | `measurement` | T11.131.3 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/preserve_binaries.py` | ported | `governance` | T11.131.5 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/product_lattice.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/product_lattice_fixtures.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/profile_sealed_check.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/proof_access.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | partial | partial | partial | partial | partial | met | `frozen-oracle-retained` |
| `tools/proof_dag_build.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/rate_confidence_report.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/rate_stats.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/re_adjudicate.py` | ported | `governance` | T11.131.5 | met | met | met | partial | partial | partial | `blocked-pending-acceptance` |
| `tools/receipt_lint.py` | ported | `governance` | T11.131.5 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/redteam_corpus.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/redteam_pipeline.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/research_dashboard.py` | ported | `measurement` | T11.131.3 | partial | partial | partial | met | partial | partial | `blocked-pending-python-tests` |
| `tools/reserve_populations.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/reserve_scope.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `frozen-oracle-retained` |
| `tools/reserve_v4_metadata.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `frozen-oracle-retained` |
| `tools/rss_sampler.py` | ported | `measurement` | T11.131.3 | partial | partial | partial | met | partial | partial | `blocked-pending-python-tests` |
| `tools/sampled_mutation.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | partial | `blocked-pending-python-tests` |
| `tools/scalar_calculus_metrics.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/sealed_bench.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/sealed_clean_batch.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/sealed_clean_capture.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | partial | `blocked-pending-acceptance` |
| `tools/sealed_clean_fork_selftest.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | partial | `blocked-pending-acceptance` |
| `tools/sealed_clean_image.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | partial | `blocked-pending-python-tests` |
| `tools/sealed_clean_parallel_selftest.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/sealed_perf_gate.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | partial | `blocked-pending-python-tests` |
| `tools/sealed_preflight.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | partial | `blocked-pending-python-tests` |
| `tools/sealed_refusal_census.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/sealed_report.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/sealed_spend_gate.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |
| `tools/select_sealed_targets.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | met | met | `frozen-oracle-retained` |
| `tools/self_containment_replay.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | partial | partial | met | `frozen-oracle-retained` |
| `tools/self_containment_status.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | met | met | `frozen-oracle-retained` |
| `tools/session_budget.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/sparse_linear_bench.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/strict_endpoint.py` | ported | `governance` | T11.131.5 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/supersession.py` | ported | `reference-api` | T11.131.2 | partial | not-recorded | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/tekmerion_api.py` | ported | `reference-api` | T11.131.2 | not-recorded | partial | not-recorded | not-recorded | partial | partial | `blocked-pending-python-tests` |
| `tools/template_provenance.py` | ported | `corpus-mutation-sealed` | T11.131.6 | partial | partial | partial | met | partial | partial | `blocked-pending-python-tests` |
| `tools/test_hf_mirror_map.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/test_research_dashboard.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tools/test_session_budget.py` | ported | `tests` | T11.131.8 | met | met | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/test_variant_manifest.py` | ported | `tests` | T11.131.8 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/test_variant_target_manifest.py` | pending | `tests` | T11.131.8 | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | not-recorded | `blocked-pending-python-test` |
| `tools/tiered_exact_arith_bench.py` | ported | `arithmetic-proof-experiments` | T11.131.7 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/todo_index.py` | ported | `governance` | T11.131.5 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/todo_lint.py` | ported | `governance` | T11.131.5 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/todo_split.py` | ported | `governance` | T11.131.5 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/tomont_memory_diagnosis.py` | ported | `measurement` | T11.131.3 | partial | partial | partial | met | partial | partial | `blocked-pending-acceptance` |
| `tools/validate_barrier_manifest.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | partial | met | met | partial | partial | `blocked-pending-acceptance` |
| `tools/variant_manifest.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | met | `ready-for-retirement-after-acceptance` |
| `tools/variant_target_manifest.py` | ported | `corpus-mutation-sealed` | T11.131.6 | met | met | met | met | partial | partial | `blocked-pending-python-tests` |

Reasons and evidence paths for every criterion are recorded in `research/rust-port-acceptance-matrix.json`.
