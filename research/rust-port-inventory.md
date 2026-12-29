# Rust port inventory and progress tracker (T11.131.0)

Generated deterministically by `port_inventory --write` from `src/tools/port_inventory.rs` and `research/rust-port-inventory.overrides.json`. Do not edit by hand: `port_inventory --check` fails when this tracker is stale, when any `.py` file is unclassified, or when an override names a missing file.

## No-new-Python rule

No new Python files: every new .py is unclassified and fails `port_inventory --check`; Python was prototyping only and production tooling is Rust.

Python was prototyping only. New scripts, tests, hooks and tooling must be Rust; Python files are removed only after callers migrate (T11.131.8).

## Summary

- Schema: `tekmerion.rust-port-inventory/1`
- Rules version: 1
- Python files: 322
- Total bytes: 9163054
- Total lines: 222794
- Status counts:
  - `pending`: 0
  - `ported`: 29
  - `blocking`: 0
  - `retired`: 293

### Subsystem counts

| subsystem | files |
|---|---:|
| `arithmetic-proof-experiments` | 105 |
| `corpus-mutation-sealed` | 65 |
| `dev-prototypes` | 13 |
| `discovery` | 1 |
| `evidence-benchmark` | 3 |
| `governance` | 12 |
| `measurement` | 12 |
| `reference-api` | 9 |
| `research-artifacts` | 2 |
| `tests` | 100 |

### Priority and phase counts

| priority | files |
|---|---:|
| `P0` | 201 |
| `P1` | 121 |

| phase | files |
|---|---:|
| `T11.131.2` | 9 |
| `T11.131.3` | 12 |
| `T11.131.4` | 3 |
| `T11.131.5` | 12 |
| `T11.131.6` | 65 |
| `T11.131.7` | 121 |
| `T11.131.8` | 100 |

### Category area counts

| category | files |
|---|---:|
| `dev` | 25 |
| `discovery` | 1 |
| `research/dev-corpus` | 6 |
| `research/experiments` | 70 |
| `research/receipts` | 2 |
| `research/sealed` | 17 |
| `research/specs` | 2 |
| `tests` | 84 |
| `tools` | 115 |

## Migration order

1. **T11.131.2 (P0): Port the reference API and CLI surface to Rust** — 9 file(s); subsystems: `reference-api`.
2. **T11.131.3 (P0): Port measurement, memory ledger and gate tooling** — 12 file(s); subsystems: `measurement`.
3. **T11.131.4 (P0): Port evidence store, transaction and benchmark tooling** — 3 file(s); subsystems: `evidence-benchmark`.
4. **T11.131.5 (P0): Port TODO/commit/receipt and governance tooling** — 12 file(s); subsystems: `governance`.
5. **T11.131.6 (P0): Port corpus, mutation, red-team and sealed-evaluation tooling** — 65 file(s); subsystems: `corpus-mutation-sealed`.
6. **T11.131.7 (P1): Port remaining arithmetic/proof/experiment scripts and dev prototypes** — 121 file(s); subsystems: `arithmetic-proof-experiments`, `dev-prototypes`, `research-artifacts`, `discovery`.
7. **T11.131.8 (P0): Port Python tests and remove Python runtime/tooling** — 100 file(s); subsystems: `tests`.

Every file is ported in phase order; a file is deleted only after its callers and tests migrate and a dependency scan proves no live Python caller remains (T11.131.8).

## Files

| path | lines | bytes | subsystem | phase | priority | status | caller count | target Rust owner |
|---|---:|---:|---|---|---|---|---:|---|
| `dev/agent_workflow_demo.py` | 255 | 10511 | `dev-prototypes` | T11.131.7 | P1 | retired | 10 | `src/bin/dev_agent_workflow_demo.rs` |
| `dev/assurance_lifecycle/demo.py` | 276 | 10879 | `dev-prototypes` | T11.131.7 | P1 | retired | 32 | `src/tools/dev_assurance_lifecycle_demo.rs` |
| `dev/assurance_lifecycle/lifecycle.py` | 1643 | 63443 | `dev-prototypes` | T11.131.7 | P1 | retired | 17 | `src/tools/dev_assurance_lifecycle_lifecycle.rs` |
| `dev/assurance_lifecycle/test_lifecycle.py` | 828 | 35611 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/dsfb_discovery/demo.py` | 176 | 6788 | `dev-prototypes` | T11.131.7 | P1 | retired | 31 | `src/tools/dev_dsfb_discovery_demo.rs` |
| `dev/dsfb_discovery/discovery.py` | 1095 | 40337 | `dev-prototypes` | T11.131.7 | P1 | retired | 17 | `src/tools/dev_dsfb_discovery_discovery.rs` |
| `dev/dsfb_discovery/test_discovery.py` | 409 | 16624 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/e2e_demo/demo.py` | 997 | 35529 | `dev-prototypes` | T11.131.7 | P1 | retired | 32 | `src/tools/dev_e2e_demo_demo.rs` |
| `dev/e2e_demo/test_demo.py` | 238 | 9374 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8c_python_test_batch.rs` |
| `dev/failure_store/store.py` | 2792 | 108534 | `reference-api` | T11.131.2 | P0 | retired | 81 | `src/tools/failure_store.rs` |
| `dev/invariant_placement/demo.py` | 246 | 7838 | `dev-prototypes` | T11.131.7 | P1 | retired | 31 | `src/tools/dev_invariant_placement_demo.rs` |
| `dev/invariant_placement/placement.py` | 732 | 26379 | `dev-prototypes` | T11.131.7 | P1 | retired | 10 | `src/tools/dev_invariant_placement_placement.rs` |
| `dev/invariant_placement/test_placement.py` | 220 | 8351 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8c_python_test_batch.rs` |
| `dev/research_scheduler/schedule.py` | 3093 | 125829 | `dev-prototypes` | T11.131.7 | P1 | retired | 19 | `src/tools/dev_research_scheduler_schedule.rs` |
| `dev/test_claim_assessment.py` | 268 | 10847 | `tests` | T11.131.8 | P0 | retired | 6 | `tests/t11_131_8a_python_test_batch.rs` |
| `dev/test_claim_range.py` | 175 | 6952 | `tests` | T11.131.8 | P0 | retired | 6 | `tests/t11_131_8a_python_test_batch.rs` |
| `dev/test_failure_store.py` | 724 | 29526 | `tests` | T11.131.8 | P0 | retired | 13 | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/test_research_scheduler.py` | 785 | 33828 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/test_tekmerion_api.py` | 717 | 31501 | `tests` | T11.131.8 | P0 | retired | 13 | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/todo_tracker/parser.py` | 476 | 17282 | `dev-prototypes` | T11.131.7 | P1 | retired | 8 | `src/tools/dev_todo_tracker_parser.rs` |
| `dev/todo_tracker/review.py` | 285 | 12597 | `dev-prototypes` | T11.131.7 | P1 | retired | 7 | `src/tools/dev_todo_tracker_review.rs` |
| `dev/todo_tracker/storage.py` | 478 | 24229 | `dev-prototypes` | T11.131.7 | P1 | retired | 8 | `src/tools/dev_todo_tracker_storage.rs` |
| `dev/todo_tracker/test_tracker.py` | 124 | 4723 | `tests` | T11.131.8 | P0 | retired | 13 | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/todo_tracker/tests/test_tracker.py` | 606 | 26867 | `tests` | T11.131.8 | P0 | retired | 14 | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/todo_tracker/tracker.py` | 1368 | 66815 | `dev-prototypes` | T11.131.7 | P1 | retired | 18 | `src/bin/todo_tracker.rs` |
| `research/dev-corpus/ct-loop/gen_loop_select.py` | 180 | 6915 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 10 | `src/bin/dev_corpus_ct-loop_gen_loop_select.rs` |
| `research/dev-corpus/mont/gen_layout.py` | 75 | 2328 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 14 | `src/bin/dev_corpus_mont_gen_layout.rs` |
| `research/dev-corpus/mont/gen_mont_help_image.py` | 297 | 12132 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 15 | `src/bin/dev_corpus_mont_gen_mont_help_image.rs` |
| `research/dev-corpus/mont/gen_mont_help_widths.py` | 280 | 9222 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 18 | `src/bin/dev_corpus_mont_gen_mont_help_widths.rs` |
| `research/dev-corpus/mont/gen_tactics.py` | 843 | 39120 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 30 | `src/bin/dev_corpus_mont_gen_tactics.rs` |
| `research/dev-corpus/mont/test_constructor.py` | 158 | 5582 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 12 | `tests/dev_corpus_mont_test_constructor.rs` |
| `research/experiments/experiment_identity.py` | 348 | 12262 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 17 | `src/tools/experiment_identity.rs` |
| `research/experiments/test_experiment_identity.py` | 246 | 9758 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `tests/experiment_test_experiment_identity.rs` |
| `research/experiments/xcii464/asm_mutations.py` | 577 | 18995 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 21 | `src/tools/asm_mutations.rs` |
| `research/experiments/xcii464/generate_variants.py` | 820 | 32312 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 43 | `src/bin/experiment_xcii464_generate_variants.rs` |
| `research/experiments/xcii533/append_receipt.py` | 135 | 5033 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 7 | `src/bin/experiment_xcii533_append_receipt.rs` |
| `research/experiments/xcii533/append_receipt_s9.py` | 230 | 9128 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 8 | `src/bin/experiment_xcii533_append_receipt_s9.rs` |
| `research/experiments/xcii533/finalize_sweep.py` | 52 | 1974 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 8 | `src/bin/experiment_xcii533_finalize_sweep.rs` |
| `research/experiments/xcii533/freeze_run.py` | 519 | 21571 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 33 | `src/bin/experiment_xcii533_freeze_run.rs` |
| `research/experiments/xcii533/residuals.py` | 707 | 25815 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `src/bin/experiment_xcii533_residuals.rs` |
| `research/experiments/xcii533/run_sweep.py` | 450 | 17858 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii533_run_sweep.rs` |
| `research/experiments/xcii533/test_freeze_refusal.py` | 175 | 7855 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 12 | `tests/experiment_xcii533_test_freeze_refusal.rs` |
| `research/experiments/xcii533/test_generator_defaults.py` | 125 | 5760 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 8 | `tests/experiment_xcii533_test_generator_defaults.rs` |
| `research/experiments/xcii533/test_residuals.py` | 142 | 5496 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 9 | `tests/experiment_xcii533_test_residuals.rs` |
| `research/experiments/xcii533/verify_rerun.py` | 83 | 3575 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 7 | `src/bin/experiment_xcii533_verify_rerun.rs` |
| `research/experiments/xcii533/write_receipt.py` | 279 | 12962 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 7 | `src/bin/experiment_xcii533_write_receipt.rs` |
| `research/experiments/xcii534/finalize_manifest.py` | 53 | 2091 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 7 | `src/bin/experiment_xcii534_finalize_manifest.rs` |
| `research/experiments/xcii534/freeze_run.py` | 224 | 8368 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 33 | `src/bin/experiment_xcii534_freeze_run.rs` |
| `research/experiments/xcii534/run_generation.py` | 177 | 7254 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `src/bin/experiment_xcii534_run_generation.rs` |
| `research/experiments/xcii534/run_sweep.py` | 451 | 17873 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii534_run_sweep.rs` |
| `research/experiments/xcii534/test_freeze_refusal.py` | 45 | 1483 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 12 | `tests/experiment_xcii534_test_freeze_refusal.rs` |
| `research/experiments/xcii548/freeze_run.py` | 232 | 8558 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 33 | `src/bin/experiment_xcii548_freeze_run.rs` |
| `research/experiments/xcii548/run_generation.py` | 295 | 11294 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `src/bin/experiment_xcii548_run_generation.rs` |
| `research/experiments/xcii548/run_sweep.py` | 443 | 17544 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii548_run_sweep.rs` |
| `research/experiments/xcii548/validate_manifest.py` | 168 | 6399 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `src/bin/experiment_xcii548_validate_manifest.rs` |
| `research/experiments/xcii555/evidence/verify_perm.py` | 75 | 2349 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 8 | `src/bin/experiment_xcii555_evidence_verify_perm.rs` |
| `research/experiments/xcii555/freeze_run.py` | 149 | 5093 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 33 | `src/bin/experiment_xcii555_freeze_run.rs` |
| `research/experiments/xcii555/make_permuted.py` | 94 | 2686 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 13 | `src/bin/experiment_xcii555_make_permuted.rs` |
| `research/experiments/xcii557/pool.py` | 863 | 32678 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 9 | `src/bin/experiment_xcii557_pool.rs` |
| `research/experiments/xcii557/test_pooled_analysis.py` | 207 | 8724 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 6 | `tests/experiment_xcii557_test_pooled_analysis.rs` |
| `research/experiments/xcii655/generate_cmadd_variants.py` | 1030 | 43068 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 39 | `src/bin/experiment_xcii655_generate_cmadd_variants.rs` |
| `research/experiments/xcii655/run_sweep.py` | 531 | 20811 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii655_run_sweep.rs` |
| `research/experiments/xcii655/test_generator.py` | 96 | 3931 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 25 | `tests/t11_131_7g_experiments_batch2.rs` |
| `research/experiments/xcii664/generate_cmadd_variants.py` | 1074 | 45063 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 39 | `src/bin/experiment_xcii664_generate_cmadd_variants.rs` |
| `research/experiments/xcii664/run_sweep.py` | 534 | 20973 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii664_run_sweep.rs` |
| `research/experiments/xcii664/test_generator.py` | 139 | 5773 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 25 | `tests/t11_131_7g_experiments_batch2.rs` |
| `research/experiments/xcii666/generate_cmadd_variants.py` | 1122 | 47178 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 39 | `src/bin/experiment_xcii666_generate_cmadd_variants.rs` |
| `research/experiments/xcii666/run_sweep.py` | 534 | 20973 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii666_run_sweep.rs` |
| `research/experiments/xcii666/test_generator.py` | 156 | 6635 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 25 | `tests/t11_131_7g_experiments_batch2.rs` |
| `research/experiments/xcii669/generate_madd_variants.py` | 992 | 40396 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 19 | `src/bin/experiment_xcii669_generate_madd_variants.rs` |
| `research/experiments/xcii669/run_sweep.py` | 862 | 36261 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii669_run_sweep.rs` |
| `research/experiments/xcii669/test_generator.py` | 113 | 4941 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 25 | `tests/t11_131_7g_experiments_batch2.rs` |
| `research/experiments/xcii672/generate_madd_variants.py` | 1008 | 41157 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 19 | `src/bin/experiment_xcii672_generate_madd_variants.rs` |
| `research/experiments/xcii672/run_part_b.py` | 445 | 17532 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 9 | `src/bin/experiment_xcii672_run_part_b.rs` |
| `research/experiments/xcii672/run_sweep.py` | 630 | 26416 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii672_run_sweep.rs` |
| `research/experiments/xcii672/test_generator.py` | 117 | 5185 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 25 | `tests/t11_131_7g_experiments_batch2.rs` |
| `research/experiments/xcii678/classify_reserve.py` | 371 | 14641 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 26 | `src/bin/experiment_xcii678_classify_reserve.rs` |
| `research/experiments/xcii678/test_classify_reserve.py` | 98 | 3520 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 8 | `tests/experiment_xcii678_test_classify_reserve.rs` |
| `research/experiments/xcii684/recheck_reserve_scope.py` | 214 | 8666 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `src/bin/experiment_xcii684_recheck_reserve_scope.rs` |
| `research/experiments/xcii691/generate_cmadd_variants.py` | 1825 | 77013 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 38 | `src/bin/experiment_xcii691_generate_cmadd_variants.rs` |
| `research/experiments/xcii691/run_sweep.py` | 543 | 21290 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii691_run_sweep.rs` |
| `research/experiments/xcii691/test_generator.py` | 343 | 15994 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 25 | `tests/experiment_xcii691_test_generator.rs` |
| `research/experiments/xcii692/generate_cmadd_variants.py` | 1925 | 81558 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 38 | `src/bin/experiment_xcii692_generate_cmadd_variants.rs` |
| `research/experiments/xcii692/run_sweep.py` | 548 | 21707 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii692_run_sweep.rs` |
| `research/experiments/xcii692/test_generator.py` | 288 | 13683 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 25 | `tests/experiment_xcii692_test_generator.rs` |
| `research/experiments/xcii694/classify_montmul_rows.py` | 1161 | 46813 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 15 | `src/bin/experiment_xcii694_classify_montmul_rows.rs` |
| `research/experiments/xcii694/test_classifier.py` | 306 | 13222 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `tests/experiment_xcii694_test_classifier.rs` |
| `research/experiments/xcii695/optimisation.py` | 544 | 23263 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `src/bin/experiment_xcii695_optimisation.rs` |
| `research/experiments/xcii695/scaling.py` | 702 | 27463 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `src/bin/experiment_xcii695_scaling.rs` |
| `research/experiments/xcii703/reemit_variants.py` | 240 | 8959 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 8 | `src/bin/experiment_xcii703_reemit_variants.rs` |
| `research/experiments/xcii703/run_sweep.py` | 377 | 14185 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii703_run_sweep.rs` |
| `research/experiments/xcii704/generate_cmadd_variants.py` | 1927 | 81698 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 38 | `src/bin/experiment_xcii704_generate_cmadd_variants.rs` |
| `research/experiments/xcii704/run_sweep.py` | 698 | 27644 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 83 | `src/bin/experiment_xcii704_run_sweep.rs` |
| `research/experiments/xcii704/test_generator.py` | 341 | 16164 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 25 | `tests/experiment_xcii704_test_generator.rs` |
| `research/experiments/xcii708/report.py` | 535 | 21311 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 93 | `src/bin/experiment_xcii708_report.rs` |
| `research/experiments/xcii710/gen_event_trace.py` | 195 | 9829 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 14 | `src/bin/experiment_xcii710_gen_event_trace.rs` |
| `research/experiments/xcii710/upstream_baseline.py` | 154 | 6854 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 11 | `src/bin/experiment_xcii710_upstream_baseline.rs` |
| `research/experiments/xcii712/classify_montmul_rows.py` | 1179 | 47912 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 15 | `src/bin/experiment_xcii712_classify_montmul_rows.rs` |
| `research/experiments/xcii712/test_classifier.py` | 331 | 14041 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `tests/experiment_xcii712_test_classifier.rs` |
| `research/experiments/xcii713/report.py` | 206 | 8179 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 93 | `src/bin/experiment_xcii713_report.rs` |
| `research/experiments/xcii713/test_report.py` | 95 | 3692 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `tests/experiment_xcii713_test_report.rs` |
| `research/receipts/t11_126_11-measurements/check53leaves.py` | 122 | 4607 | `research-artifacts` | T11.131.7 | P1 | retired | 9 | `src/bin/receipts_check53leaves.rs` |
| `research/receipts/t11_126_11-measurements/dfs53.py` | 65 | 3223 | `research-artifacts` | T11.131.7 | P1 | retired | 9 | `src/bin/receipts_dfs53.rs` |
| `research/sealed/population2/build_artifacts.py` | 97 | 3183 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 16 | `src/bin/sealed_population2_build_artifacts.rs` |
| `research/sealed/population3/make_exposure_taxonomy.py` | 248 | 11391 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 10 | `src/bin/sealed_population3_make_exposure_taxonomy.rs` |
| `research/sealed/population3/select_population3.py` | 315 | 12236 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 11 | `src/bin/sealed_population3_select_population3.rs` |
| `research/sealed/reserve1/select_reserve1.py` | 191 | 7682 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 11 | `src/bin/sealed_reserve1_select_reserve1.rs` |
| `research/sealed/reserve2/apply_spend.py` | 158 | 7430 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 14 | `src/bin/sealed_reserve2_apply_spend.rs` |
| `research/sealed/reserve2/build_preregistration.py` | 278 | 13315 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 21 | `src/bin/sealed_reserve2_build_preregistration.rs` |
| `research/sealed/reserve2/select_reserve2.py` | 154 | 5952 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 12 | `src/bin/sealed_reserve2_select_reserve2.rs` |
| `research/sealed/reserve3/apply_spend.py` | 236 | 11215 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 14 | `src/bin/sealed_reserve3_apply_spend.rs` |
| `research/sealed/reserve3/attempt2/apply_spend_attempt2.py` | 271 | 12636 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 9 | `src/bin/sealed_reserve3_attempt2_apply_spend_attempt2.rs` |
| `research/sealed/reserve3/attempt2/build_manifests.py` | 165 | 6569 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 16 | `src/bin/sealed_reserve3_attempt2_build_manifests.rs` |
| `research/sealed/reserve3/attempt2/build_preregistration.py` | 529 | 26144 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 21 | `src/bin/sealed_reserve3_attempt2_build_preregistration.rs` |
| `research/sealed/reserve3/attempt2/build_run_result.py` | 292 | 14040 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 10 | `src/bin/sealed_reserve3_attempt2_build_run_result.rs` |
| `research/sealed/reserve3/attempt2/void_attempt1.py` | 376 | 18102 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 9 | `src/bin/sealed_reserve3_attempt2_void_attempt1.rs` |
| `research/sealed/reserve3/build_manifests.py` | 118 | 4391 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 16 | `src/bin/sealed_reserve3_build_manifests.rs` |
| `research/sealed/reserve3/build_preregistration.py` | 440 | 20879 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 21 | `src/bin/sealed_reserve3_build_preregistration.rs` |
| `research/sealed/reserve3/build_targets.py` | 115 | 4383 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 8 | `src/bin/sealed_reserve3_build_targets.rs` |
| `research/sealed/reserve3/select_reserve3.py` | 249 | 9947 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 17 | `src/bin/sealed_reserve3_select_reserve3.rs` |
| `research/specs/go_addmulvvw_oracle.py` | 499 | 17667 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 16 | `src/bin/spec_go_addmulvvw_oracle.rs` |
| `research/specs/godiff/compare.py` | 63 | 2234 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 9 | `src/bin/spec_godiff_compare.rs` |
| `tekmerion-discovery-001/build_manifest.py` | 254 | 8564 | `discovery` | T11.131.7 | P1 | retired | 11 | `src/bin/discovery_build_manifest.rs` |
| `tests/bound_observation_fixture.py` | 354 | 12222 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/fixtures/sealed/synthetic_compiler.py` | 74 | 2721 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_acceleration_policy.py` | 656 | 31040 | `tests` | T11.131.8 | P0 | retired | 15 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_answer_self_containment.py` | 188 | 7097 | `tests` | T11.131.8 | P0 | retired | 7 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_answer_version.py` | 332 | 12928 | `tests` | T11.131.8 | P0 | retired | 16 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_arith_boundary.py` | 171 | 6710 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_attempt_budget.py` | 879 | 36833 | `tests` | T11.131.8 | P0 | retired | 14 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_bounded_parallel.py` | 609 | 24014 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_bridge_cache_retention.py` | 190 | 7707 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_bridge_fwd_cert.py` | 472 | 19604 | `tests` | T11.131.8 | P0 | retired | 21 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_cap_rss.py` | 735 | 29244 | `tests` | T11.131.8 | P0 | retired | 22 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_cargo_guard.py` | 240 | 9021 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_clean_provenance_status.py` | 256 | 11085 | `tests` | T11.131.8 | P0 | retired | 6 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_commit_attribution.py` | 184 | 7004 | `tests` | T11.131.8 | P0 | retired | 5 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_concrete_counterexample.py` | 217 | 11112 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_coverage_frontier.py` | 710 | 37805 | `tests` | T11.131.8 | P0 | retired | 14 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_current_evidence_certificate_join.py` | 181 | 6957 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_dependency_closure.py` | 512 | 21410 | `tests` | T11.131.8 | P0 | retired | 30 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_dev_jail.py` | 169 | 5759 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_doctrine_progress.py` | 278 | 11900 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_dsfb_discovery.py` | 602 | 25717 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_engine_prediction.py` | 783 | 35132 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_evidence_source_identity.py` | 165 | 6353 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_evidence_store.py` | 695 | 29657 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_extract_sealed_queries.py` | 114 | 4243 | `tests` | T11.131.8 | P0 | retired | 6 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_failed_construction_benchmark.py` | 517 | 21620 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_failure_memory.py` | 305 | 13320 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_generic_width_instantiation.py` | 155 | 6355 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_hf_direct_sync.py` | 336 | 14188 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_incremental_dsfb.py` | 735 | 29466 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_instruction_sim_cache.py` | 554 | 22621 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_lemma_cache.py` | 790 | 30308 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_lifecycle_perf_receipt.py` | 517 | 22259 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_linear_bound_cert.py` | 722 | 31560 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_marginal_cost.py` | 634 | 25192 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_math_state_snapshot.py` | 1259 | 56533 | `tests` | T11.131.8 | P0 | retired | 15 | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_mathematical_transaction.py` | 471 | 21377 | `tests` | T11.131.8 | P0 | retired | 13 | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_mem_policy.py` | 782 | 29244 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_memory_ledger.py` | 1289 | 67141 | `tests` | T11.131.8 | P0 | retired | 15 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_modular_arith.py` | 1190 | 57651 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_mont_help_preloaded_image.py` | 658 | 26167 | `tests` | T11.131.8 | P0 | retired | 14 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_mutation_harness.py` | 658 | 27890 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_native_arith_check.py` | 297 | 11585 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_pending_repair_ledger.py` | 489 | 21310 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_performance_ambitions_report.py` | 302 | 14116 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_product_lattice.py` | 383 | 16331 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_proof_access.py` | 322 | 12829 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_rate_confidence_report.py` | 134 | 5860 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_rate_stats.py` | 666 | 28004 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_redteam_corpus.py` | 304 | 13831 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_redteam_pipeline.py` | 282 | 11812 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_reserve_populations.py` | 1297 | 60291 | `tests` | T11.131.8 | P0 | retired | 14 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_reserve_scope.py` | 550 | 23549 | `tests` | T11.131.8 | P0 | retired | 14 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_rss_sampler.py` | 325 | 12370 | `tests` | T11.131.8 | P0 | retired | 14 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_sampled_mutation.py` | 370 | 16430 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_sealed_bench_schema.py` | 70 | 2553 | `tests` | T11.131.8 | P0 | retired | 6 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_sealed_clean_batch.py` | 222 | 10537 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_sealed_clean_image.py` | 356 | 17093 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_sealed_clean_tomont.py` | 347 | 15419 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_sealed_perf_gate.py` | 470 | 20087 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_sealed_preflight.py` | 475 | 19791 | `tests` | T11.131.8 | P0 | retired | 13 | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_sealed_report.py` | 304 | 13772 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_sealed_spend_gate.py` | 357 | 15218 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_sealed_verdict_wording.py` | 124 | 4512 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_select_sealed_targets.py` | 212 | 8503 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_self_containment_admission.py` | 242 | 10618 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_self_containment_status.py` | 317 | 14034 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_sparse_linear_cert.py` | 543 | 24545 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_supersession.py` | 283 | 10543 | `tests` | T11.131.8 | P0 | retired | 6 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_t111120_final_prereg.py` | 165 | 7969 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_t111121_outcome_labels.py` | 187 | 9833 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_t11_118_5_void_attempt2.py` | 382 | 20276 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_t11_118_6_spent_eligibility.py` | 202 | 9535 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_t11_118_7_attempt_ledger.py` | 417 | 18358 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_t11_118_8_ots_status.py` | 287 | 13959 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_tekmerion_api_extensions.py` | 1028 | 42436 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_template_provenance.py` | 345 | 15969 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_tiered_exact_arith.py` | 595 | 23512 | `tests` | T11.131.8 | P0 | retired | 11 | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_todo_lint.py` | 105 | 4234 | `tests` | T11.131.8 | P0 | retired | 6 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_tomont_memory_diagnosis.py` | 164 | 8107 | `tests` | T11.131.8 | P0 | retired | 7 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_xcii708_report.py` | 115 | 4853 | `tests` | T11.131.8 | P0 | retired | 7 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_xcii710_event_trace.py` | 134 | 5527 | `tests` | T11.131.8 | P0 | retired | 9 | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_xcii713_report.py` | 52 | 1771 | `tests` | T11.131.8 | P0 | retired | 6 | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_xcii771_mutation_survivors.py` | 236 | 11012 | `tests` | T11.131.8 | P0 | retired | 8 | `tests/t11_131_8b_python_test_batch.rs` |
| `tools/acceleration_policy.py` | 1080 | 50648 | `arithmetic-proof-experiments` | T11.131.7 | P1 | ported | 62 | `src/bin/acceleration_policy.rs` |
| `tools/answer_self_containment.py` | 776 | 27544 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 62 | `src/bin/answer_self_containment.rs` |
| `tools/answer_version.py` | 385 | 15943 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 53 | `src/bin/answer_version.rs` |
| `tools/arith_boundary.py` | 595 | 22168 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 35 | `src/bin/arith_boundary.rs` |
| `tools/arm_registry_coverage.py` | 332 | 12429 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 12 | `src/bin/arm_registry_coverage.rs` |
| `tools/attempt_budget.py` | 1277 | 51030 | `arithmetic-proof-experiments` | T11.131.7 | P1 | ported | 55 | `src/bin/attempt_budget.rs` |
| `tools/attempt_ledger.py` | 1205 | 49863 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 52 | `src/bin/attempt_ledger.rs` |
| `tools/bound_observation_from_capture.py` | 654 | 26699 | `reference-api` | T11.131.2 | P0 | retired | 28 | `src/tools/bound_observation.rs` |
| `tools/bounded_parallel_bench.py` | 539 | 20261 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 7 | `src/bin/bounded_parallel_bench.rs` |
| `tools/carry_mask_replay.py` | 92 | 3272 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 9 | `src/bin/carry_mask_replay.rs` |
| `tools/claim_assessment.py` | 1045 | 39884 | `reference-api` | T11.131.2 | P0 | ported | 72 | `src/tools/claim_assessment.rs` |
| `tools/claim_range_check.py` | 265 | 8718 | `reference-api` | T11.131.2 | P0 | retired | 11 | `src/tools/claim_range_check.rs` |
| `tools/classify_sealed_targets.py` | 987 | 35980 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 41 | `src/bin/classify_sealed_targets.rs` |
| `tools/clean_provenance_status.py` | 640 | 28595 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 12 | `src/bin/clean_provenance_status.rs` |
| `tools/commit_attribution.py` | 278 | 10446 | `governance` | T11.131.5 | P0 | retired | 9 | `src/bin/commit_attribution.rs` |
| `tools/commit_subject_check.py` | 1771 | 58378 | `governance` | T11.131.5 | P0 | retired | 21 | `src/bin/commit_subject_check.rs` |
| `tools/concrete_counterexample.py` | 1399 | 54519 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 19 | `src/bin/concrete_counterexample.rs` |
| `tools/conservation_digests.py` | 209 | 8399 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 10 | `src/bin/conservation_digests.rs` |
| `tools/coverage_frontier.py` | 3254 | 153360 | `measurement` | T11.131.3 | P0 | retired | 39 | `src/bin/coverage_frontier.rs` |
| `tools/coverage_frontier_metamorphic.py` | 416 | 19964 | `measurement` | T11.131.3 | P0 | retired | 14 | `src/bin/coverage_frontier_metamorphic.rs` |
| `tools/coverage_lattice.py` | 842 | 30724 | `reference-api` | T11.131.2 | P0 | retired | 19 | `src/tools/coverage_lattice.rs` |
| `tools/current_evidence.py` | 1520 | 60841 | `arithmetic-proof-experiments` | T11.131.7 | P1 | ported | 122 | `src/bin/current_evidence.rs` |
| `tools/dependency_closure.py` | 1375 | 53867 | `reference-api` | T11.131.2 | P0 | retired | 43 | `src/tools/dependency_closure.rs` |
| `tools/dev_corpus_cmul.py` | 797 | 29796 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 14 | `src/bin/dev_corpus_cmul.rs` |
| `tools/dev_corpus_cmul_real.py` | 681 | 27192 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 9 | `src/bin/dev_corpus_cmul_real.rs` |
| `tools/dev_corpus_mod.py` | 4346 | 186308 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 16 | `src/bin/dev_corpus_mod.rs` |
| `tools/dev_corpus_mont.py` | 1894 | 75533 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 30 | `src/bin/dev_corpus_mont.rs` |
| `tools/dev_corpus_tomont.py` | 826 | 31902 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 10 | `src/bin/dev_corpus_tomont.rs` |
| `tools/dev_corpus_tomont_real.py` | 1197 | 46841 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 13 | `src/bin/dev_corpus_tomont_real.rs` |
| `tools/doctrine_progress.py` | 1597 | 76450 | `measurement` | T11.131.3 | P0 | retired | 19 | `src/bin/doctrine_progress.rs` |
| `tools/emission_census.py` | 399 | 15271 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 70 | `src/bin/emission_census.rs` |
| `tools/engine_prediction.py` | 1508 | 60912 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 18 | `src/bin/engine_prediction.rs` |
| `tools/evidence_dimensions.py` | 9533 | 407616 | `reference-api` | T11.131.2 | P0 | ported | 279 | `src/tools/evidence_dimensions.rs` |
| `tools/evidence_store.py` | 2307 | 92918 | `evidence-benchmark` | T11.131.4 | P0 | retired | 23 | `src/bin/evidence_store.rs` |
| `tools/extract_sealed_queries.py` | 268 | 9774 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 25 | `src/bin/extract_sealed_queries.rs` |
| `tools/failed_construction_benchmark.py` | 1031 | 43293 | `evidence-benchmark` | T11.131.4 | P0 | retired | 27 | `src/bin/failed_construction_benchmark.rs` |
| `tools/failure_memory.py` | 835 | 32612 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 23 | `src/bin/failure_memory.rs` |
| `tools/freeze_sealed_engine.py` | 272 | 9058 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 96 | `src/bin/freeze_sealed_engine.rs` |
| `tools/frozen_artifact.py` | 558 | 20762 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 50 | `src/bin/frozen_artifact.rs` |
| `tools/go_addmulvvw_dims_check.py` | 398 | 14853 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 12 | `src/bin/go_addmulvvw_dims_check.rs` |
| `tools/go_addmulvvw_freeze_gate.py` | 64 | 2369 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 15 | `src/bin/go_addmulvvw_freeze_gate.rs` |
| `tools/hand_choices.py` | 517 | 20475 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 43 | `src/bin/hand_choices.rs` |
| `tools/hf_direct_sync.py` | 433 | 16487 | `governance` | T11.131.5 | P0 | retired | 17 | `src/bin/hf_direct_sync.rs` |
| `tools/hf_mirror_map.py` | 439 | 18955 | `governance` | T11.131.5 | P0 | retired | 23 | `src/bin/hf_mirror_map.rs` |
| `tools/incremental_dsfb_bench.py` | 286 | 11216 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 15 | `src/bin/incremental_dsfb_bench.rs` |
| `tools/instruction_sim_cache.py` | 2013 | 67946 | `arithmetic-proof-experiments` | T11.131.7 | P1 | ported | 44 | `src/bin/instruction_sim_cache.rs` |
| `tools/lemma_cache.py` | 1580 | 60691 | `arithmetic-proof-experiments` | T11.131.7 | P1 | ported | 53 | `src/bin/lemma_cache.rs` |
| `tools/library_trust_guard.py` | 285 | 10711 | `governance` | T11.131.5 | P0 | ported | 59 | `src/bin/library_trust_guard.rs` |
| `tools/lifecycle_perf_receipt.py` | 2136 | 87718 | `measurement` | T11.131.3 | P0 | retired | 33 | `src/bin/lifecycle_perf_receipt.rs` |
| `tools/linear_bound_cert.py` | 1635 | 62614 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 22 | `src/bin/linear_bound_cert.rs` |
| `tools/make_sealed_manifest.py` | 211 | 8080 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 23 | `src/bin/make_sealed_manifest.rs` |
| `tools/marginal_cost.py` | 2205 | 87343 | `measurement` | T11.131.3 | P0 | retired | 78 | `src/bin/marginal_cost.rs` |
| `tools/math_state_snapshot.py` | 2634 | 113095 | `arithmetic-proof-experiments` | T11.131.7 | P1 | ported | 47 | `src/bin/math_state_snapshot.rs` |
| `tools/mathematical_transaction.py` | 2159 | 80804 | `evidence-benchmark` | T11.131.4 | P0 | retired | 22 | `src/bin/mathematical_transaction.rs` |
| `tools/mem_policy.py` | 655 | 23244 | `measurement` | T11.131.3 | P0 | retired | 27 | `src/bin/mem_policy.rs` |
| `tools/memory_ledger.py` | 3259 | 157730 | `measurement` | T11.131.3 | P0 | retired | 63 | `src/bin/memory_ledger.rs` |
| `tools/modular_arith.py` | 2782 | 122645 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 15 | `src/bin/modular_arith.rs` |
| `tools/mont_calculus_metrics.py` | 290 | 9089 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 8 | `src/bin/mont_calculus_metrics.rs` |
| `tools/mutation_harness.py` | 2063 | 77316 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 19 | `src/bin/mutation_harness.rs` |
| `tools/n25519_reduce_replay.py` | 182 | 5664 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 15 | `src/bin/n25519_reduce_replay.rs` |
| `tools/ots_status.py` | 610 | 22718 | `measurement` | T11.131.3 | P0 | retired | 13 | `src/bin/ots_status.rs` |
| `tools/pending_repair_ledger.py` | 1871 | 79967 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 14 | `src/bin/pending_repair_ledger.rs` |
| `tools/performance_ambitions_report.py` | 2141 | 103233 | `measurement` | T11.131.3 | P0 | retired | 27 | `src/bin/performance_ambitions_report.rs` |
| `tools/preserve_binaries.py` | 573 | 21196 | `governance` | T11.131.5 | P0 | ported | 33 | `src/bin/preserve_binaries.rs` |
| `tools/product_lattice.py` | 1957 | 66069 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 12 | `src/bin/product_lattice.rs` |
| `tools/product_lattice_fixtures.py` | 569 | 20359 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 11 | `src/bin/product_lattice_fixtures.rs` |
| `tools/profile_sealed_check.py` | 735 | 30915 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 15 | `src/bin/profile_sealed_check.rs` |
| `tools/proof_access.py` | 702 | 25093 | `arithmetic-proof-experiments` | T11.131.7 | P1 | ported | 111 | `src/bin/proof_access.rs` |
| `tools/proof_dag_build.py` | 81 | 2847 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 8 | `src/bin/proof_dag_build.rs` |
| `tools/rate_confidence_report.py` | 932 | 41959 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 17 | `src/bin/rate_confidence_report.rs` |
| `tools/rate_stats.py` | 979 | 40383 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 23 | `src/bin/rate_stats.rs` |
| `tools/re_adjudicate.py` | 1234 | 48982 | `governance` | T11.131.5 | P0 | retired | 38 | `src/bin/re_adjudicate.rs` |
| `tools/receipt_lint.py` | 662 | 23490 | `governance` | T11.131.5 | P0 | retired | 140 | `src/bin/receipt_lint.rs` |
| `tools/redteam_corpus.py` | 1755 | 70640 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 49 | `src/bin/redteam_corpus.rs` |
| `tools/redteam_pipeline.py` | 2282 | 93634 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 52 | `src/bin/redteam_pipeline.rs` |
| `tools/research_dashboard.py` | 1846 | 78712 | `measurement` | T11.131.3 | P0 | retired | 125 | `src/bin/research_dashboard.rs` |
| `tools/reserve_populations.py` | 2361 | 106384 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 59 | `src/bin/reserve_populations.rs` |
| `tools/reserve_scope.py` | 981 | 38344 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 64 | `src/bin/reserve_scope.rs` |
| `tools/reserve_v4_metadata.py` | 436 | 18035 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 40 | `src/bin/reserve_v4_metadata.rs` |
| `tools/rss_sampler.py` | 264 | 10048 | `measurement` | T11.131.3 | P0 | retired | 37 | `src/bin/rss_sampler.rs` |
| `tools/sampled_mutation.py` | 2172 | 91038 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 12 | `src/bin/sampled_mutation.rs` |
| `tools/scalar_calculus_metrics.py` | 216 | 6855 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 8 | `src/bin/scalar_calculus_metrics.rs` |
| `tools/sealed_bench.py` | 959 | 37751 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 62 | `src/bin/sealed_bench.rs` |
| `tools/sealed_clean_batch.py` | 765 | 30094 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 46 | `src/bin/sealed_clean_batch.rs` |
| `tools/sealed_clean_capture.py` | 1702 | 64815 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 100 | `src/bin/sealed_clean_capture.rs` |
| `tools/sealed_clean_fork_selftest.py` | 528 | 23406 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 18 | `src/bin/sealed_clean_fork_selftest.rs` |
| `tools/sealed_clean_image.py` | 567 | 22371 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 52 | `src/bin/sealed_clean_image.rs` |
| `tools/sealed_clean_parallel_selftest.py` | 714 | 31895 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 17 | `src/bin/sealed_clean_parallel_selftest.rs` |
| `tools/sealed_perf_gate.py` | 2020 | 78420 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 16 | `src/bin/sealed_perf_gate.rs` |
| `tools/sealed_preflight.py` | 832 | 31840 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 71 | `src/bin/sealed_preflight.rs` |
| `tools/sealed_refusal_census.py` | 527 | 19939 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 35 | `src/bin/sealed_refusal_census.rs` |
| `tools/sealed_report.py` | 1137 | 47195 | `arithmetic-proof-experiments` | T11.131.7 | P1 | ported | 63 | `src/bin/sealed_report.rs` |
| `tools/sealed_spend_gate.py` | 497 | 19948 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 55 | `src/bin/sealed_spend_gate.rs` |
| `tools/select_sealed_targets.py` | 865 | 33681 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 58 | `src/bin/select_sealed_targets.rs` |
| `tools/self_containment_replay.py` | 1253 | 50089 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 45 | `src/bin/self_containment_replay.rs` |
| `tools/self_containment_status.py` | 545 | 22461 | `corpus-mutation-sealed` | T11.131.6 | P0 | ported | 51 | `src/bin/self_containment_status.rs` |
| `tools/session_budget.py` | 303 | 10304 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 58 | `src/bin/session_budget.rs` |
| `tools/sparse_linear_bench.py` | 451 | 16070 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 8 | `src/bin/sparse_linear_bench.rs` |
| `tools/strict_endpoint.py` | 265 | 10269 | `governance` | T11.131.5 | P0 | retired | 22 | `src/bin/strict_endpoint.rs` |
| `tools/supersession.py` | 399 | 14496 | `reference-api` | T11.131.2 | P0 | retired | 13 | `src/tools/supersession.rs` |
| `tools/tekmerion_api.py` | 3724 | 133156 | `reference-api` | T11.131.2 | P0 | retired | 40 | `src/bin/tekmerion_api.rs (+ src/tools/reference_api.rs)` |
| `tools/template_provenance.py` | 3340 | 149640 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 21 | `src/bin/template_provenance.rs` |
| `tools/test_hf_mirror_map.py` | 206 | 7334 | `tests` | T11.131.8 | P0 | retired | 13 | `tests/t11_131_8c_python_test_batch.rs` |
| `tools/test_research_dashboard.py` | 366 | 16666 | `tests` | T11.131.8 | P0 | retired | 29 | `tests/t11_131_8g_python_test_batch.rs` |
| `tools/test_session_budget.py` | 148 | 6040 | `tests` | T11.131.8 | P0 | retired | 7 | `tests/t11_131_8a_python_test_batch.rs` |
| `tools/test_variant_manifest.py` | 142 | 5242 | `tests` | T11.131.8 | P0 | retired | 10 | `tests/t11_131_8c_python_test_batch.rs` |
| `tools/test_variant_target_manifest.py` | 551 | 23290 | `tests` | T11.131.8 | P0 | retired | 12 | `tests/t11_131_8g_python_test_batch.rs` |
| `tools/tiered_exact_arith_bench.py` | 572 | 21326 | `arithmetic-proof-experiments` | T11.131.7 | P1 | retired | 9 | `src/bin/tiered_exact_arith_bench.rs` |
| `tools/todo_index.py` | 313 | 10921 | `governance` | T11.131.5 | P0 | retired | 13 | `src/bin/todo_index.rs` |
| `tools/todo_lint.py` | 129 | 4597 | `governance` | T11.131.5 | P0 | retired | 14 | `src/bin/todo_lint.rs` |
| `tools/todo_split.py` | 256 | 9119 | `governance` | T11.131.5 | P0 | retired | 11 | `src/bin/todo_split.rs` |
| `tools/tomont_memory_diagnosis.py` | 1139 | 50498 | `measurement` | T11.131.3 | P0 | retired | 35 | `src/bin/tomont_memory_diagnosis.rs` |
| `tools/validate_barrier_manifest.py` | 195 | 6620 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 11 | `src/bin/validate_barrier_manifest.rs` |
| `tools/variant_manifest.py` | 612 | 25940 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 20 | `src/bin/variant_manifest.rs` |
| `tools/variant_target_manifest.py` | 1440 | 58219 | `corpus-mutation-sealed` | T11.131.6 | P0 | retired | 15 | `src/bin/variant_target_manifest.rs` |

Caller references, related tests, notes, receipts and hashes are recorded per file in `research/rust-port-inventory.json`.
