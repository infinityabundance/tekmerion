# Rust port parity matrix (T11.131.9)

Generated deterministically by `port_parity --write` from committed port evidence only (inventory, overrides, freshness-checked acceptance matrix, receipts, tests, frozen oracle manifest/replay report, deletion ledger and T11.132.7 benchmark report). Do not edit by hand: `port_parity --check` fails when stale. No Python is invoked at runtime.

## Summary

- Inventory/acceptance rows: 322; ported: 29; retired: 293; pending: 0
- Frozen oracle references retained: 29; deletion-ledger entries: 293
- Subsystems: 10; phases: 7
- Recorded evidence markers: deterministic-ordering=70 refusal-class=240 exit-code=90 fixture=206
- Rows with a direct T11.132.7 benchmark workload: 7; without byte-identical evidence: 264

### Parity class counts

| class | rows |
|---|---:|
| `byte-identical` | 58 |
| `canonical-normalised` | 0 |
| `display/normalised` | 7 |
| `fixture-match` | 51 |
| `frozen-oracle-replay` | 9 |
| `not-recorded` | 0 |
| `partial/limit` | 93 |
| `structural-only` | 98 |
| `timing-normalised` | 6 |

### Parity class definitions

| class | meaning |
|---|---|
| `byte-identical` | recorded stdout/stderr/artifacts/fixtures match Python bytes and no normalisation or limit is recorded |
| `canonical-normalised` | recorded parity is canonical/order-insensitive comparison (for example decision records) rather than raw byte equality |
| `timing-normalised` | recorded parity after normalising time/timestamp/deadline/clock/elapsed fields only |
| `display/normalised` | recorded parity after normalising non-timing display fields (paths, host memory/cpu_count, digests, status/stamp fields) |
| `fixture-match` | recorded fixtures/outputs match Python but the evidence does not explicitly state byte-for-byte comparison |
| `structural-only` | Rust-only test/behaviour port or structural assertions; no direct Python-vs-Rust output comparison is recorded |
| `frozen-oracle-replay` | retained frozen Python oracle has a passing real-repository differential replay record |
| `partial/limit` | recorded limit, deferred path, divergence, stale prototype expectation or excluded real-repository replay; full parity is not claimed |
| `not-recorded` | no explicit parity comparison evidence is recorded for this row |

## Parity by subsystem

| subsystem | files | ported | retired | pending | frozen | byte-identical | canonical-normalised | timing-normalised | display/normalised | fixture-match | structural-only | frozen-oracle-replay | partial/limit | not-recorded | benchmark workloads |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| arithmetic-proof-experiments | 105 | 8 | 97 | 0 | 8 | 21 | 0 | 1 | 1 | 20 | 16 | 1 | 45 | 0 | 1 |
| corpus-mutation-sealed | 65 | 17 | 48 | 0 | 17 | 15 | 0 | 0 | 5 | 19 | 1 | 8 | 17 | 0 | 6 |
| dev-prototypes | 13 | 0 | 13 | 0 | 0 | 8 | 0 | 2 | 0 | 1 | 0 | 0 | 2 | 0 | 0 |
| discovery | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| evidence-benchmark | 3 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 | 0 | 0 |
| governance | 12 | 2 | 10 | 0 | 2 | 5 | 0 | 0 | 0 | 5 | 0 | 0 | 2 | 0 | 0 |
| measurement | 12 | 0 | 12 | 0 | 0 | 5 | 0 | 0 | 1 | 4 | 0 | 0 | 2 | 0 | 0 |
| reference-api | 9 | 2 | 7 | 0 | 2 | 3 | 0 | 1 | 0 | 2 | 0 | 0 | 3 | 0 | 0 |
| research-artifacts | 2 | 0 | 2 | 0 | 0 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| tests | 100 | 0 | 100 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 81 | 0 | 19 | 0 | 0 |

## Parity by port phase

| phase | files | ported | retired | pending | frozen | byte-identical | canonical-normalised | timing-normalised | display/normalised | fixture-match | structural-only | frozen-oracle-replay | partial/limit | not-recorded | benchmark workloads |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| T11.131.2 | 9 | 2 | 7 | 0 | 2 | 3 | 0 | 1 | 0 | 2 | 0 | 0 | 3 | 0 | 0 |
| T11.131.3 | 12 | 0 | 12 | 0 | 0 | 5 | 0 | 0 | 1 | 4 | 0 | 0 | 2 | 0 | 0 |
| T11.131.4 | 3 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 3 | 0 | 0 |
| T11.131.5 | 12 | 2 | 10 | 0 | 2 | 5 | 0 | 0 | 0 | 5 | 0 | 0 | 2 | 0 | 0 |
| T11.131.6 | 65 | 17 | 48 | 0 | 17 | 15 | 0 | 0 | 5 | 19 | 1 | 8 | 17 | 0 | 6 |
| T11.131.7 | 121 | 8 | 113 | 0 | 8 | 30 | 0 | 5 | 1 | 21 | 16 | 1 | 47 | 0 | 1 |
| T11.131.8 | 100 | 0 | 100 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 81 | 0 | 19 | 0 | 0 |

## Benchmark parity (T11.132.7 evidence)

- Report: `research/receipts/t11_132_7-consolidated-benchmark.json` (present=true)
- Workloads: 7; matched: 7; byte-identical: 5; canonical-decision: 2; mismatched: 0

| workload | status | Python warm median ms | Native warm median ms | Python/Native |
|---|---|---:|---:|---:|
| `sealed_report` | matched-byte-identical | 44.500 | 27.000 | 1.648 |
| `self_containment_status` | matched-byte-identical | 39.500 | 27.000 | 1.463 |
| `select_sealed_targets` | matched-byte-identical | 1921.000 | 22775.000 | 0.084 |
| `classify_sealed_targets` | matched-byte-identical | 120.000 | 129.000 | 0.930 |
| `reserve_populations_live` | matched-byte-identical | 43.500 | 42.000 | 1.036 |
| `redteam_corpus` | matched-canonical-decision | 522.000 | 226.000 | 2.310 |
| `redteam_pipeline` | matched-canonical-decision | 2307.500 | 1124.000 | 2.053 |

Excluded workloads:

- `native_certificate_verify`: No prior Python certificate-verification CLI exists in the repository or the frozen oracle manifest; the native `tekmerion verify` path is a new Rust consolidation and has no matched Python baseline.

## Frozen oracle parity

- Manifest: `research/rust-oracle-manifest.json` (sha256 `791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe`), retained: 29, verified freeze: true
- Replay report `research/receipts/t11_131_9-measurements/oracle_parity_replay.json` (present=true): cases=47 passed=47 failed=0 byte-identical=45 canonical-decision=2

Excluded from real-repository replay (reads answer text):

- `tools/acceleration_policy.py`
- `tools/answer_self_containment.py`
- `tools/answer_version.py`
- `tools/attempt_budget.py`
- `tools/attempt_ledger.py`
- `tools/claim_assessment.py`
- `tools/current_evidence.py`
- `tools/evidence_dimensions.py`
- `tools/instruction_sim_cache.py`
- `tools/lemma_cache.py`
- `tools/library_trust_guard.py`
- `tools/math_state_snapshot.py`
- `tools/preserve_binaries.py`
- `tools/proof_access.py`
- `tools/sealed_clean_batch.py`
- `tools/sealed_clean_capture.py`
- `tools/sealed_clean_image.py`
- `tools/sealed_preflight.py`
- `tools/sealed_spend_gate.py`
- `tools/self_containment_replay.py`

## Honest gaps

- Subsystems without byte-identical evidence (3): `discovery`, `evidence-benchmark`, `tests`
- Rust-only test ports for retired Python: 119 (paths in JSON)
- Partial/recorded-limit rows: 93 (paths in JSON)
- Not-recorded rows: 0 (paths in JSON)
- Rows whose recorded target Rust owner path is missing: 10 (paths in JSON)
- Frozen oracles excluded from real-repository replay (20): `tools/acceleration_policy.py`, `tools/answer_self_containment.py`, `tools/answer_version.py`, `tools/attempt_budget.py`, `tools/attempt_ledger.py`, `tools/claim_assessment.py`, `tools/current_evidence.py`, `tools/evidence_dimensions.py`, `tools/instruction_sim_cache.py`, `tools/lemma_cache.py`, `tools/library_trust_guard.py`, `tools/math_state_snapshot.py`, `tools/preserve_binaries.py`, `tools/proof_access.py`, `tools/sealed_clean_batch.py`, `tools/sealed_clean_capture.py`, `tools/sealed_clean_image.py`, `tools/sealed_preflight.py`, `tools/sealed_spend_gate.py`, `tools/self_containment_replay.py`
- Frozen oracles with failed replay cases (0): none
- Rows without a direct T11.132.7 benchmark workload: 315

## Per-row parity matrix

| path | state | subsystem | phase | parity class | ordering | refusal | exit | benchmark | rust owner |
|---|---|---|---|---|---|---|---|---|---|
| `dev/agent_workflow_demo.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `partial/limit` | - | - | yes | not-recorded | `src/bin/dev_agent_workflow_demo.rs` |
| `dev/assurance_lifecycle/demo.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `byte-identical` | yes | yes | yes | not-recorded | `src/tools/dev_assurance_lifecycle_demo.rs` |
| `dev/assurance_lifecycle/lifecycle.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `fixture-match` | - | yes | - | not-recorded | `src/tools/dev_assurance_lifecycle_lifecycle.rs` |
| `dev/assurance_lifecycle/test_lifecycle.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/dsfb_discovery/demo.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `byte-identical` | yes | - | yes | not-recorded | `src/tools/dev_dsfb_discovery_demo.rs` |
| `dev/dsfb_discovery/discovery.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `byte-identical` | - | - | - | not-recorded | `src/tools/dev_dsfb_discovery_discovery.rs` |
| `dev/dsfb_discovery/test_discovery.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | - | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/e2e_demo/demo.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `partial/limit` | - | yes | - | not-recorded | `src/tools/dev_e2e_demo_demo.rs` |
| `dev/e2e_demo/test_demo.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | yes | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `dev/failure_store/store.py` | retired-in-deletion-ledger | `reference-api` | T11.131.2 | `byte-identical` | - | yes | - | not-recorded | `src/tools/failure_store.rs` |
| `dev/invariant_placement/demo.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `byte-identical` | yes | - | yes | not-recorded | `src/tools/dev_invariant_placement_demo.rs` |
| `dev/invariant_placement/placement.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `byte-identical` | - | - | - | not-recorded | `src/tools/dev_invariant_placement_placement.rs` |
| `dev/invariant_placement/test_placement.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `dev/research_scheduler/schedule.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `byte-identical` | - | yes | yes | not-recorded | `src/tools/dev_research_scheduler_schedule.rs` |
| `dev/test_claim_assessment.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | yes | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `dev/test_claim_range.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `dev/test_failure_store.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/test_research_scheduler.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | yes | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/test_tekmerion_api.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/todo_tracker/parser.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `byte-identical` | - | - | - | not-recorded | `src/tools/dev_todo_tracker_parser.rs` |
| `dev/todo_tracker/review.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `byte-identical` | - | - | - | not-recorded | `src/tools/dev_todo_tracker_review.rs` |
| `dev/todo_tracker/storage.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `timing-normalised` | - | - | - | not-recorded | `src/tools/dev_todo_tracker_storage.rs` |
| `dev/todo_tracker/test_tracker.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | yes | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/todo_tracker/tests/test_tracker.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | - | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `dev/todo_tracker/tracker.py` | retired-in-deletion-ledger | `dev-prototypes` | T11.131.7 | `timing-normalised` | - | yes | - | not-recorded | `src/bin/todo_tracker.rs` |
| `research/dev-corpus/ct-loop/gen_loop_select.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | - | not-recorded | `src/bin/dev_corpus_ct-loop_gen_loop_select.rs` |
| `research/dev-corpus/mont/gen_layout.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | - | - | not-recorded | `src/bin/dev_corpus_mont_gen_layout.rs` |
| `research/dev-corpus/mont/gen_mont_help_image.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | - | not-recorded | `src/bin/dev_corpus_mont_gen_mont_help_image.rs` |
| `research/dev-corpus/mont/gen_mont_help_widths.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | - | not-recorded | `src/bin/dev_corpus_mont_gen_mont_help_widths.rs` |
| `research/dev-corpus/mont/gen_tactics.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | - | not-recorded | `src/bin/dev_corpus_mont_gen_tactics.rs` |
| `research/dev-corpus/mont/test_constructor.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `structural-only` | - | - | - | not-recorded | `tests/dev_corpus_mont_test_constructor.rs` |
| `research/experiments/experiment_identity.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | - | - | not-recorded | `src/tools/experiment_identity.rs` |
| `research/experiments/test_experiment_identity.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | - | not-recorded | `tests/experiment_test_experiment_identity.rs` |
| `research/experiments/xcii464/asm_mutations.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | yes | - | not-recorded | `src/tools/asm_mutations.rs` |
| `research/experiments/xcii464/generate_variants.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii464_generate_variants.rs` |
| `research/experiments/xcii533/append_receipt.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | yes | - | not-recorded | `src/bin/experiment_xcii533_append_receipt.rs` |
| `research/experiments/xcii533/append_receipt_s9.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii533_append_receipt_s9.rs` |
| `research/experiments/xcii533/finalize_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | - | - | not-recorded | `src/bin/experiment_xcii533_finalize_sweep.rs` |
| `research/experiments/xcii533/freeze_run.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | yes | - | not-recorded | `src/bin/experiment_xcii533_freeze_run.rs` |
| `research/experiments/xcii533/residuals.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | - | yes | not-recorded | `src/bin/experiment_xcii533_residuals.rs` |
| `research/experiments/xcii533/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii533_run_sweep.rs` |
| `research/experiments/xcii533/test_freeze_refusal.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | - | not-recorded | `tests/experiment_xcii533_test_freeze_refusal.rs` |
| `research/experiments/xcii533/test_generator_defaults.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | - | not-recorded | `tests/experiment_xcii533_test_generator_defaults.rs` |
| `research/experiments/xcii533/test_residuals.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | - | - | not-recorded | `tests/experiment_xcii533_test_residuals.rs` |
| `research/experiments/xcii533/verify_rerun.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `display/normalised` | - | - | yes | not-recorded | `src/bin/experiment_xcii533_verify_rerun.rs` |
| `research/experiments/xcii533/write_receipt.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | - | - | not-recorded | `src/bin/experiment_xcii533_write_receipt.rs` |
| `research/experiments/xcii534/finalize_manifest.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | yes | - | not-recorded | `src/bin/experiment_xcii534_finalize_manifest.rs` |
| `research/experiments/xcii534/freeze_run.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | yes | - | not-recorded | `src/bin/experiment_xcii534_freeze_run.rs` |
| `research/experiments/xcii534/run_generation.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii534_run_generation.rs` |
| `research/experiments/xcii534/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii534_run_sweep.rs` |
| `research/experiments/xcii534/test_freeze_refusal.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | - | not-recorded | `tests/experiment_xcii534_test_freeze_refusal.rs` |
| `research/experiments/xcii548/freeze_run.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | yes | - | not-recorded | `src/bin/experiment_xcii548_freeze_run.rs` |
| `research/experiments/xcii548/run_generation.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii548_run_generation.rs` |
| `research/experiments/xcii548/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii548_run_sweep.rs` |
| `research/experiments/xcii548/validate_manifest.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | yes | - | not-recorded | `src/bin/experiment_xcii548_validate_manifest.rs` |
| `research/experiments/xcii555/evidence/verify_perm.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | - | yes | not-recorded | `src/bin/experiment_xcii555_evidence_verify_perm.rs` |
| `research/experiments/xcii555/freeze_run.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | yes | - | not-recorded | `src/bin/experiment_xcii555_freeze_run.rs` |
| `research/experiments/xcii555/make_permuted.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | yes | - | not-recorded | `src/bin/experiment_xcii555_make_permuted.rs` |
| `research/experiments/xcii557/pool.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | - | yes | not-recorded | `src/bin/experiment_xcii557_pool.rs` |
| `research/experiments/xcii557/test_pooled_analysis.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | - | - | not-recorded | `tests/experiment_xcii557_test_pooled_analysis.rs` |
| `research/experiments/xcii655/generate_cmadd_variants.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii655_generate_cmadd_variants.rs` |
| `research/experiments/xcii655/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii655_run_sweep.rs` |
| `research/experiments/xcii655/test_generator.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_7g_experiments_batch2.rs` |
| `research/experiments/xcii664/generate_cmadd_variants.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | - | not-recorded | `src/bin/experiment_xcii664_generate_cmadd_variants.rs` |
| `research/experiments/xcii664/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii664_run_sweep.rs` |
| `research/experiments/xcii664/test_generator.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_7g_experiments_batch2.rs` |
| `research/experiments/xcii666/generate_cmadd_variants.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | - | not-recorded | `src/bin/experiment_xcii666_generate_cmadd_variants.rs` |
| `research/experiments/xcii666/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii666_run_sweep.rs` |
| `research/experiments/xcii666/test_generator.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_7g_experiments_batch2.rs` |
| `research/experiments/xcii669/generate_madd_variants.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | - | not-recorded | `src/bin/experiment_xcii669_generate_madd_variants.rs` |
| `research/experiments/xcii669/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii669_run_sweep.rs` |
| `research/experiments/xcii669/test_generator.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_7g_experiments_batch2.rs` |
| `research/experiments/xcii672/generate_madd_variants.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | - | not-recorded | `src/bin/experiment_xcii672_generate_madd_variants.rs` |
| `research/experiments/xcii672/run_part_b.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii672_run_part_b.rs` |
| `research/experiments/xcii672/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii672_run_sweep.rs` |
| `research/experiments/xcii672/test_generator.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_7g_experiments_batch2.rs` |
| `research/experiments/xcii678/classify_reserve.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | yes | - | not-recorded | `src/bin/experiment_xcii678_classify_reserve.rs` |
| `research/experiments/xcii678/test_classify_reserve.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | yes | yes | - | not-recorded | `tests/experiment_xcii678_test_classify_reserve.rs` |
| `research/experiments/xcii684/recheck_reserve_scope.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | - | - | not-recorded | `src/bin/experiment_xcii684_recheck_reserve_scope.rs` |
| `research/experiments/xcii691/generate_cmadd_variants.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii691_generate_cmadd_variants.rs` |
| `research/experiments/xcii691/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii691_run_sweep.rs` |
| `research/experiments/xcii691/test_generator.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | yes | not-recorded | `tests/experiment_xcii691_test_generator.rs` |
| `research/experiments/xcii692/generate_cmadd_variants.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii692_generate_cmadd_variants.rs` |
| `research/experiments/xcii692/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii692_run_sweep.rs` |
| `research/experiments/xcii692/test_generator.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | yes | - | not-recorded | `tests/experiment_xcii692_test_generator.rs` |
| `research/experiments/xcii694/classify_montmul_rows.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | - | not-recorded | `src/bin/experiment_xcii694_classify_montmul_rows.rs` |
| `research/experiments/xcii694/test_classifier.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | - | not-recorded | `tests/experiment_xcii694_test_classifier.rs` |
| `research/experiments/xcii695/optimisation.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | - | yes | not-recorded | `src/bin/experiment_xcii695_optimisation.rs` |
| `research/experiments/xcii695/scaling.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | - | yes | not-recorded | `src/bin/experiment_xcii695_scaling.rs` |
| `research/experiments/xcii703/reemit_variants.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii703_reemit_variants.rs` |
| `research/experiments/xcii703/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | - | - | not-recorded | `src/bin/experiment_xcii703_run_sweep.rs` |
| `research/experiments/xcii704/generate_cmadd_variants.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/experiment_xcii704_generate_cmadd_variants.rs` |
| `research/experiments/xcii704/run_sweep.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | - | not-recorded | `src/bin/experiment_xcii704_run_sweep.rs` |
| `research/experiments/xcii704/test_generator.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | - | - | not-recorded | `tests/experiment_xcii704_test_generator.rs` |
| `research/experiments/xcii708/report.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | - | yes | not-recorded | `src/bin/experiment_xcii708_report.rs` |
| `research/experiments/xcii710/gen_event_trace.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | - | - | not-recorded | `src/bin/experiment_xcii710_gen_event_trace.rs` |
| `research/experiments/xcii710/upstream_baseline.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | - | - | not-recorded | `src/bin/experiment_xcii710_upstream_baseline.rs` |
| `research/experiments/xcii712/classify_montmul_rows.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | - | not-recorded | `src/bin/experiment_xcii712_classify_montmul_rows.rs` |
| `research/experiments/xcii712/test_classifier.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | - | - | - | not-recorded | `tests/experiment_xcii712_test_classifier.rs` |
| `research/experiments/xcii713/report.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | yes | - | not-recorded | `src/bin/experiment_xcii713_report.rs` |
| `research/experiments/xcii713/test_report.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `structural-only` | yes | yes | - | not-recorded | `tests/experiment_xcii713_test_report.rs` |
| `research/receipts/t11_126_11-measurements/check53leaves.py` | retired-in-deletion-ledger | `research-artifacts` | T11.131.7 | `byte-identical` | - | - | - | not-recorded | `src/bin/receipts_check53leaves.rs` |
| `research/receipts/t11_126_11-measurements/dfs53.py` | retired-in-deletion-ledger | `research-artifacts` | T11.131.7 | `timing-normalised` | - | - | - | not-recorded | `src/bin/receipts_dfs53.rs` |
| `research/sealed/population2/build_artifacts.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/sealed_population2_build_artifacts.rs` |
| `research/sealed/population3/make_exposure_taxonomy.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | - | not-recorded | `src/bin/sealed_population3_make_exposure_taxonomy.rs` |
| `research/sealed/population3/select_population3.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | yes | - | - | not-recorded | `src/bin/sealed_population3_select_population3.rs` |
| `research/sealed/reserve1/select_reserve1.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | - | not-recorded | `src/bin/sealed_reserve1_select_reserve1.rs` |
| `research/sealed/reserve2/apply_spend.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | - | not-recorded | `src/bin/sealed_reserve2_apply_spend.rs` |
| `research/sealed/reserve2/build_preregistration.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | - | not-recorded | `src/bin/sealed_reserve2_build_preregistration.rs` |
| `research/sealed/reserve2/select_reserve2.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/sealed_reserve2_select_reserve2.rs` |
| `research/sealed/reserve3/apply_spend.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | - | - | not-recorded | `src/bin/sealed_reserve3_apply_spend.rs` |
| `research/sealed/reserve3/attempt2/apply_spend_attempt2.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | - | - | not-recorded | `src/bin/sealed_reserve3_attempt2_apply_spend_attempt2.rs` |
| `research/sealed/reserve3/attempt2/build_manifests.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | - | not-recorded | `src/bin/sealed_reserve3_attempt2_build_manifests.rs` |
| `research/sealed/reserve3/attempt2/build_preregistration.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | - | not-recorded | `src/bin/sealed_reserve3_attempt2_build_preregistration.rs` |
| `research/sealed/reserve3/attempt2/build_run_result.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | - | not-recorded | `src/bin/sealed_reserve3_attempt2_build_run_result.rs` |
| `research/sealed/reserve3/attempt2/void_attempt1.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | - | not-recorded | `src/bin/sealed_reserve3_attempt2_void_attempt1.rs` |
| `research/sealed/reserve3/build_manifests.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | - | not-recorded | `src/bin/sealed_reserve3_build_manifests.rs` |
| `research/sealed/reserve3/build_preregistration.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | - | not-recorded | `src/bin/sealed_reserve3_build_preregistration.rs` |
| `research/sealed/reserve3/build_targets.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | - | - | not-recorded | `src/bin/sealed_reserve3_build_targets.rs` |
| `research/sealed/reserve3/select_reserve3.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | yes | not-recorded | `src/bin/sealed_reserve3_select_reserve3.rs` |
| `research/specs/go_addmulvvw_oracle.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/spec_go_addmulvvw_oracle.rs` |
| `research/specs/godiff/compare.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | yes | yes | yes | not-recorded | `src/bin/spec_godiff_compare.rs` |
| `tekmerion-discovery-001/build_manifest.py` | retired-in-deletion-ledger | `discovery` | T11.131.7 | `timing-normalised` | - | yes | yes | not-recorded | `src/bin/discovery_build_manifest.rs` |
| `tests/bound_observation_fixture.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/fixtures/sealed/synthetic_compiler.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_acceleration_policy.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_answer_self_containment.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_answer_version.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_arith_boundary.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_attempt_budget.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | - | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_bounded_parallel.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | yes | yes | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_bridge_cache_retention.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_bridge_fwd_cert.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_cap_rss.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | yes | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_cargo_guard.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_clean_provenance_status.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_commit_attribution.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_concrete_counterexample.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | yes | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_coverage_frontier.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | yes | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_current_evidence_certificate_join.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_dependency_closure.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_dev_jail.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_doctrine_progress.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_dsfb_discovery.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | yes | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_engine_prediction.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_evidence_source_identity.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_evidence_store.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_extract_sealed_queries.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_failed_construction_benchmark.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | yes | yes | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_failure_memory.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_generic_width_instantiation.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_hf_direct_sync.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | yes | not-recorded | `tests/t11_131_8d_python_test_batch.rs` |
| `tests/test_incremental_dsfb.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_instruction_sim_cache.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_lemma_cache.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_lifecycle_perf_receipt.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_linear_bound_cert.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_marginal_cost.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_math_state_snapshot.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_mathematical_transaction.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8e_python_test_batch.rs` |
| `tests/test_mem_policy.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_memory_ledger.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_modular_arith.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_mont_help_preloaded_image.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_mutation_harness.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_native_arith_check.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_pending_repair_ledger.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_performance_ambitions_report.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_product_lattice.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_proof_access.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_rate_confidence_report.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_rate_stats.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_redteam_corpus.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | yes | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_redteam_pipeline.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | yes | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_reserve_populations.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_reserve_scope.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_rss_sampler.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_sampled_mutation.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_sealed_bench_schema.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_sealed_clean_batch.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | yes | yes | yes | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_sealed_clean_image.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_sealed_clean_tomont.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_sealed_perf_gate.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | yes | - | not-recorded | `tests/t11_131_8f_python_test_batch.rs` |
| `tests/test_sealed_preflight.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_sealed_report.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_sealed_spend_gate.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_sealed_verdict_wording.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_select_sealed_targets.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | - | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_self_containment_admission.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | yes | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_self_containment_status.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tests/test_sparse_linear_cert.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_supersession.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_t111120_final_prereg.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_t111121_outcome_labels.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `partial/limit` | - | yes | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_t11_118_5_void_attempt2.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_t11_118_6_spent_eligibility.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | - | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_t11_118_7_attempt_ledger.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_t11_118_8_ots_status.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_tekmerion_api_extensions.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_template_provenance.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_tiered_exact_arith.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8g_python_test_batch.rs` |
| `tests/test_todo_lint.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | - | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_tomont_memory_diagnosis.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_xcii708_report.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | yes | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_xcii710_event_trace.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | - | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tests/test_xcii713_report.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tests/test_xcii771_mutation_survivors.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | - | - | not-recorded | `tests/t11_131_8b_python_test_batch.rs` |
| `tools/acceleration_policy.py` | frozen-oracle-retained | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/acceleration_policy.rs` |
| `tools/answer_self_containment.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/answer_self_containment.rs` |
| `tools/answer_version.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | - | not-recorded | `src/bin/answer_version.rs` |
| `tools/arith_boundary.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/arith_boundary.rs` |
| `tools/arm_registry_coverage.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `display/normalised` | - | yes | - | not-recorded | `src/bin/arm_registry_coverage.rs` |
| `tools/attempt_budget.py` | frozen-oracle-retained | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | yes | yes | - | not-recorded | `src/bin/attempt_budget.rs` |
| `tools/attempt_ledger.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/attempt_ledger.rs` |
| `tools/bound_observation_from_capture.py` | retired-in-deletion-ledger | `reference-api` | T11.131.2 | `timing-normalised` | - | - | - | not-recorded | `src/tools/bound_observation.rs` |
| `tools/bounded_parallel_bench.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | yes | yes | yes | not-recorded | `src/bin/bounded_parallel_bench.rs` |
| `tools/carry_mask_replay.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | yes | - | - | not-recorded | `src/bin/carry_mask_replay.rs` |
| `tools/claim_assessment.py` | frozen-oracle-retained | `reference-api` | T11.131.2 | `partial/limit` | - | yes | - | not-recorded | `src/tools/claim_assessment.rs` |
| `tools/claim_range_check.py` | retired-in-deletion-ledger | `reference-api` | T11.131.2 | `partial/limit` | - | yes | - | not-recorded | `src/tools/claim_range_check.rs` |
| `tools/classify_sealed_targets.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `frozen-oracle-replay` | - | yes | - | matched-byte-identical | `src/bin/classify_sealed_targets.rs` |
| `tools/clean_provenance_status.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | yes | not-recorded | `src/bin/clean_provenance_status.rs` |
| `tools/commit_attribution.py` | retired-in-deletion-ledger | `governance` | T11.131.5 | `fixture-match` | yes | yes | - | not-recorded | `src/bin/commit_attribution.rs` |
| `tools/commit_subject_check.py` | retired-in-deletion-ledger | `governance` | T11.131.5 | `fixture-match` | - | yes | - | not-recorded | `src/bin/commit_subject_check.rs` |
| `tools/concrete_counterexample.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `timing-normalised` | yes | yes | yes | not-recorded | `src/bin/concrete_counterexample.rs` |
| `tools/conservation_digests.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | yes | yes | - | not-recorded | `src/bin/conservation_digests.rs` |
| `tools/coverage_frontier.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `byte-identical` | - | yes | - | not-recorded | `src/bin/coverage_frontier.rs` |
| `tools/coverage_frontier_metamorphic.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `byte-identical` | - | - | - | not-recorded | `src/bin/coverage_frontier_metamorphic.rs` |
| `tools/coverage_lattice.py` | retired-in-deletion-ledger | `reference-api` | T11.131.2 | `byte-identical` | - | - | - | not-recorded | `src/tools/coverage_lattice.rs` |
| `tools/current_evidence.py` | frozen-oracle-retained | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/current_evidence.rs` |
| `tools/dependency_closure.py` | retired-in-deletion-ledger | `reference-api` | T11.131.2 | `byte-identical` | - | yes | - | not-recorded | `src/tools/dependency_closure.rs` |
| `tools/dev_corpus_cmul.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `display/normalised` | - | yes | yes | not-recorded | `src/bin/dev_corpus_cmul.rs` |
| `tools/dev_corpus_cmul_real.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `display/normalised` | - | yes | yes | not-recorded | `src/bin/dev_corpus_cmul_real.rs` |
| `tools/dev_corpus_mod.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | - | not-recorded | `src/bin/dev_corpus_mod.rs` |
| `tools/dev_corpus_mont.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | - | - | not-recorded | `src/bin/dev_corpus_mont.rs` |
| `tools/dev_corpus_tomont.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/dev_corpus_tomont.rs` |
| `tools/dev_corpus_tomont_real.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/dev_corpus_tomont_real.rs` |
| `tools/doctrine_progress.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `fixture-match` | yes | - | - | not-recorded | `src/bin/doctrine_progress.rs` |
| `tools/emission_census.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | - | not-recorded | `src/bin/emission_census.rs` |
| `tools/engine_prediction.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/engine_prediction.rs` |
| `tools/evidence_dimensions.py` | frozen-oracle-retained | `reference-api` | T11.131.2 | `partial/limit` | - | - | - | not-recorded | `src/tools/evidence_dimensions.rs` |
| `tools/evidence_store.py` | retired-in-deletion-ledger | `evidence-benchmark` | T11.131.4 | `partial/limit` | - | yes | - | not-recorded | `src/bin/evidence_store.rs` |
| `tools/extract_sealed_queries.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | yes | not-recorded | `src/bin/extract_sealed_queries.rs` |
| `tools/failed_construction_benchmark.py` | retired-in-deletion-ledger | `evidence-benchmark` | T11.131.4 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/failed_construction_benchmark.rs` |
| `tools/failure_memory.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | yes | yes | - | not-recorded | `src/bin/failure_memory.rs` |
| `tools/freeze_sealed_engine.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | yes | yes | yes | not-recorded | `src/bin/freeze_sealed_engine.rs` |
| `tools/frozen_artifact.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | - | not-recorded | `src/bin/frozen_artifact.rs` |
| `tools/go_addmulvvw_dims_check.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | yes | - | not-recorded | `src/bin/go_addmulvvw_dims_check.rs` |
| `tools/go_addmulvvw_freeze_gate.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | - | yes | not-recorded | `src/bin/go_addmulvvw_freeze_gate.rs` |
| `tools/hand_choices.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | yes | yes | - | not-recorded | `src/bin/hand_choices.rs` |
| `tools/hf_direct_sync.py` | retired-in-deletion-ledger | `governance` | T11.131.5 | `fixture-match` | - | - | - | not-recorded | `src/bin/hf_direct_sync.rs` |
| `tools/hf_mirror_map.py` | retired-in-deletion-ledger | `governance` | T11.131.5 | `byte-identical` | yes | - | - | not-recorded | `src/bin/hf_mirror_map.rs` |
| `tools/incremental_dsfb_bench.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | yes | yes | yes | not-recorded | `src/bin/incremental_dsfb_bench.rs` |
| `tools/instruction_sim_cache.py` | frozen-oracle-retained | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/instruction_sim_cache.rs` |
| `tools/lemma_cache.py` | frozen-oracle-retained | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | yes | yes | yes | not-recorded | `src/bin/lemma_cache.rs` |
| `tools/library_trust_guard.py` | frozen-oracle-retained | `governance` | T11.131.5 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/library_trust_guard.rs` |
| `tools/lifecycle_perf_receipt.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `partial/limit` | - | yes | - | not-recorded | `src/bin/lifecycle_perf_receipt.rs` |
| `tools/linear_bound_cert.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | yes | - | not-recorded | `src/bin/linear_bound_cert.rs` |
| `tools/make_sealed_manifest.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | yes | yes | not-recorded | `src/bin/make_sealed_manifest.rs` |
| `tools/marginal_cost.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `byte-identical` | - | - | - | not-recorded | `src/bin/marginal_cost.rs` |
| `tools/math_state_snapshot.py` | frozen-oracle-retained | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | yes | yes | yes | not-recorded | `src/bin/math_state_snapshot.rs` |
| `tools/mathematical_transaction.py` | retired-in-deletion-ledger | `evidence-benchmark` | T11.131.4 | `partial/limit` | - | yes | - | not-recorded | `src/bin/mathematical_transaction.rs` |
| `tools/mem_policy.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `fixture-match` | - | yes | yes | not-recorded | `src/bin/mem_policy.rs` |
| `tools/memory_ledger.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `byte-identical` | - | yes | - | not-recorded | `src/bin/memory_ledger.rs` |
| `tools/modular_arith.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/modular_arith.rs` |
| `tools/mont_calculus_metrics.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | - | - | not-recorded | `src/bin/mont_calculus_metrics.rs` |
| `tools/mutation_harness.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `display/normalised` | - | yes | yes | not-recorded | `src/bin/mutation_harness.rs` |
| `tools/n25519_reduce_replay.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | yes | - | - | not-recorded | `src/bin/n25519_reduce_replay.rs` |
| `tools/ots_status.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `fixture-match` | - | - | - | not-recorded | `src/bin/ots_status.rs` |
| `tools/pending_repair_ledger.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | yes | yes | - | not-recorded | `src/bin/pending_repair_ledger.rs` |
| `tools/performance_ambitions_report.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `byte-identical` | - | yes | - | not-recorded | `src/bin/performance_ambitions_report.rs` |
| `tools/preserve_binaries.py` | frozen-oracle-retained | `governance` | T11.131.5 | `partial/limit` | - | - | - | not-recorded | `src/bin/preserve_binaries.rs` |
| `tools/product_lattice.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | yes | yes | - | not-recorded | `src/bin/product_lattice.rs` |
| `tools/product_lattice_fixtures.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | - | - | not-recorded | `src/bin/product_lattice_fixtures.rs` |
| `tools/profile_sealed_check.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | yes | - | - | not-recorded | `src/bin/profile_sealed_check.rs` |
| `tools/proof_access.py` | frozen-oracle-retained | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/proof_access.rs` |
| `tools/proof_dag_build.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/proof_dag_build.rs` |
| `tools/rate_confidence_report.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/rate_confidence_report.rs` |
| `tools/rate_stats.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | yes | yes | yes | not-recorded | `src/bin/rate_stats.rs` |
| `tools/re_adjudicate.py` | retired-in-deletion-ledger | `governance` | T11.131.5 | `fixture-match` | - | yes | - | not-recorded | `src/bin/re_adjudicate.rs` |
| `tools/receipt_lint.py` | retired-in-deletion-ledger | `governance` | T11.131.5 | `byte-identical` | - | yes | - | not-recorded | `src/bin/receipt_lint.rs` |
| `tools/redteam_corpus.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `frozen-oracle-replay` | - | yes | yes | matched-canonical-decision | `src/bin/redteam_corpus.rs` |
| `tools/redteam_pipeline.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `frozen-oracle-replay` | - | yes | - | matched-canonical-decision | `src/bin/redteam_pipeline.rs` |
| `tools/research_dashboard.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `fixture-match` | - | - | - | not-recorded | `src/bin/research_dashboard.rs` |
| `tools/reserve_populations.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `frozen-oracle-replay` | - | yes | - | matched-byte-identical | `src/bin/reserve_populations.rs` |
| `tools/reserve_scope.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `frozen-oracle-replay` | - | yes | yes | not-recorded | `src/bin/reserve_scope.rs` |
| `tools/reserve_v4_metadata.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `frozen-oracle-replay` | yes | yes | - | not-recorded | `src/bin/reserve_v4_metadata.rs` |
| `tools/rss_sampler.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `display/normalised` | - | - | - | not-recorded | `src/bin/rss_sampler.rs` |
| `tools/sampled_mutation.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `display/normalised` | yes | - | yes | not-recorded | `src/bin/sampled_mutation.rs` |
| `tools/scalar_calculus_metrics.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `byte-identical` | yes | yes | - | not-recorded | `src/bin/scalar_calculus_metrics.rs` |
| `tools/sealed_bench.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/sealed_bench.rs` |
| `tools/sealed_clean_batch.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | yes | yes | - | not-recorded | `src/bin/sealed_clean_batch.rs` |
| `tools/sealed_clean_capture.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | yes | yes | - | not-recorded | `src/bin/sealed_clean_capture.rs` |
| `tools/sealed_clean_fork_selftest.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | - | not-recorded | `src/bin/sealed_clean_fork_selftest.rs` |
| `tools/sealed_clean_image.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | yes | yes | - | not-recorded | `src/bin/sealed_clean_image.rs` |
| `tools/sealed_clean_parallel_selftest.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | - | not-recorded | `src/bin/sealed_clean_parallel_selftest.rs` |
| `tools/sealed_perf_gate.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | - | not-recorded | `src/bin/sealed_perf_gate.rs` |
| `tools/sealed_preflight.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | - | not-recorded | `src/bin/sealed_preflight.rs` |
| `tools/sealed_refusal_census.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | yes | yes | yes | not-recorded | `src/bin/sealed_refusal_census.rs` |
| `tools/sealed_report.py` | frozen-oracle-retained | `arithmetic-proof-experiments` | T11.131.7 | `frozen-oracle-replay` | yes | yes | yes | matched-byte-identical | `src/bin/sealed_report.rs` |
| `tools/sealed_spend_gate.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | yes | not-recorded | `src/bin/sealed_spend_gate.rs` |
| `tools/select_sealed_targets.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `frozen-oracle-replay` | - | - | - | matched-byte-identical | `src/bin/select_sealed_targets.rs` |
| `tools/self_containment_replay.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | - | yes | - | not-recorded | `src/bin/self_containment_replay.rs` |
| `tools/self_containment_status.py` | frozen-oracle-retained | `corpus-mutation-sealed` | T11.131.6 | `frozen-oracle-replay` | - | yes | yes | matched-byte-identical | `src/bin/self_containment_status.rs` |
| `tools/session_budget.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `fixture-match` | - | yes | yes | not-recorded | `src/bin/session_budget.rs` |
| `tools/sparse_linear_bench.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | yes | yes | yes | not-recorded | `src/bin/sparse_linear_bench.rs` |
| `tools/strict_endpoint.py` | retired-in-deletion-ledger | `governance` | T11.131.5 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/strict_endpoint.rs` |
| `tools/supersession.py` | retired-in-deletion-ledger | `reference-api` | T11.131.2 | `fixture-match` | - | - | - | not-recorded | `src/tools/supersession.rs` |
| `tools/tekmerion_api.py` | retired-in-deletion-ledger | `reference-api` | T11.131.2 | `fixture-match` | - | yes | - | not-recorded | `src/bin/tekmerion_api.rs (+ src/tools/reference_api.rs)` |
| `tools/template_provenance.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `partial/limit` | yes | yes | yes | not-recorded | `src/bin/template_provenance.rs` |
| `tools/test_hf_mirror_map.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tools/test_research_dashboard.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | yes | yes | - | not-recorded | `tests/t11_131_8g_python_test_batch.rs` |
| `tools/test_session_budget.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8a_python_test_batch.rs` |
| `tools/test_variant_manifest.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8c_python_test_batch.rs` |
| `tools/test_variant_target_manifest.py` | retired-in-deletion-ledger | `tests` | T11.131.8 | `structural-only` | - | yes | - | not-recorded | `tests/t11_131_8g_python_test_batch.rs` |
| `tools/tiered_exact_arith_bench.py` | retired-in-deletion-ledger | `arithmetic-proof-experiments` | T11.131.7 | `partial/limit` | yes | yes | yes | not-recorded | `src/bin/tiered_exact_arith_bench.rs` |
| `tools/todo_index.py` | retired-in-deletion-ledger | `governance` | T11.131.5 | `byte-identical` | yes | - | - | not-recorded | `src/bin/todo_index.rs` |
| `tools/todo_lint.py` | retired-in-deletion-ledger | `governance` | T11.131.5 | `fixture-match` | - | - | - | not-recorded | `src/bin/todo_lint.rs` |
| `tools/todo_split.py` | retired-in-deletion-ledger | `governance` | T11.131.5 | `byte-identical` | - | - | - | not-recorded | `src/bin/todo_split.rs` |
| `tools/tomont_memory_diagnosis.py` | retired-in-deletion-ledger | `measurement` | T11.131.3 | `partial/limit` | - | - | - | not-recorded | `src/bin/tomont_memory_diagnosis.rs` |
| `tools/validate_barrier_manifest.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `fixture-match` | - | - | yes | not-recorded | `src/bin/validate_barrier_manifest.rs` |
| `tools/variant_manifest.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | - | not-recorded | `src/bin/variant_manifest.rs` |
| `tools/variant_target_manifest.py` | retired-in-deletion-ledger | `corpus-mutation-sealed` | T11.131.6 | `byte-identical` | - | yes | yes | not-recorded | `src/bin/variant_target_manifest.rs` |

Per-row reasons, evidence paths, fixture/test/receipt references, gate markers, acceptance criteria and benchmark fields are recorded in `research/receipts/t11_131_9-parity-matrix.json`.
