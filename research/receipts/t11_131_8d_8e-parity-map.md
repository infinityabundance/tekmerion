# T11.131.8d/8e Python -> native Rust test parity map (T11.135.3)

Counts are actual `def test_` occurrences in the committed `.py` files (read
only; no `.py` file was edited) beside actual `#[test]` count in each Rust
module. Native targets:

- `tests/t11_131_8d_python_test_batch.rs`: **193** tests (was 192 in T11.131.8d;
  +1 T11.135.3 `max_active_never_exceeds_limit_under_any_scheduling`).
- `tests/t11_131_8e_python_test_batch.rs`: **248** tests.

Totals: Python **427**, native **441** (+14 extra native tests listed below).

| Python test file | native Rust module | Python `def test_` | native `#[test]` |
| --- | --- | ---: | ---: |
| `tests/bound_observation_fixture.py` | `tests/t11_131_8d_batch/bound_observation_fixture.rs` | 0 | 7 |
| `tests/fixtures/sealed/synthetic_compiler.py` | `tests/t11_131_8d_batch/synthetic_compiler.rs` | 0 | 6 |
| `tests/test_acceleration_policy.py` | `tests/t11_131_8d_batch/acceleration_policy.rs` | 13 | 13 |
| `tests/test_answer_version.py` | `tests/t11_131_8d_batch/answer_version.rs` | 21 | 21 |
| `tests/test_attempt_budget.py` | `tests/t11_131_8d_batch/attempt_budget.rs` | 9 | 9 |
| `tests/test_bounded_parallel.py` | `tests/t11_131_8d_batch/bounded_parallel.rs` | 12 | 13 |
| `tests/test_bridge_fwd_cert.py` | `tests/t11_131_8d_batch/bridge_fwd_cert.rs` | 15 | 15 |
| `tests/test_cap_rss.py` | `tests/t11_131_8d_batch/cap_rss.rs` | 22 | 22 |
| `tests/test_coverage_frontier.py` | `tests/t11_131_8d_batch/coverage_frontier.rs` | 18 | 18 |
| `tests/test_dependency_closure.py` | `tests/t11_131_8d_batch/dependency_closure.rs` | 10 | 10 |
| `tests/test_dsfb_discovery.py` | `tests/t11_131_8d_batch/dsfb_discovery.rs` | 4 | 4 |
| `tests/test_engine_prediction.py` | `tests/t11_131_8d_batch/engine_prediction.rs` | 14 | 14 |
| `tests/test_evidence_store.py` | `tests/t11_131_8d_batch/evidence_store.rs` | 16 | 16 |
| `tests/test_failed_construction_benchmark.py` | `tests/t11_131_8d_batch/failed_construction.rs` | 15 | 15 |
| `tests/test_hf_direct_sync.py` | `tests/t11_131_8d_batch/hf_direct_sync.rs` | 10 | 10 |
| `dev/assurance_lifecycle/test_lifecycle.py` | `tests/t11_131_8e_batch/assurance_lifecycle.rs` | 22 | 22 |
| `dev/dsfb_discovery/test_discovery.py` | `tests/t11_131_8e_batch/dsfb_discovery.rs` | 24 | 24 |
| `dev/test_failure_store.py` | `tests/t11_131_8e_batch/failure_store.rs` | 17 | 17 |
| `dev/test_research_scheduler.py` | `tests/t11_131_8e_batch/research_scheduler.rs` | 23 | 23 |
| `dev/test_tekmerion_api.py` | `tests/t11_131_8e_batch/tekmerion_api.rs` | 27 | 27 |
| `dev/todo_tracker/test_tracker.py` | `tests/t11_131_8e_batch/todo_tracker_cli.rs` | 9 | 9 |
| `dev/todo_tracker/tests/test_tracker.py` | `tests/t11_131_8e_batch/todo_tracker.rs` | 23 | 23 |
| `tests/test_incremental_dsfb.py` | `tests/t11_131_8e_batch/incremental_dsfb.rs` | 12 | 12 |
| `tests/test_instruction_sim_cache.py` | `tests/t11_131_8e_batch/instruction_sim_cache.rs` | 9 | 9 |
| `tests/test_lemma_cache.py` | `tests/t11_131_8e_batch/lemma_cache.rs` | 6 | 6 |
| `tests/test_lifecycle_perf_receipt.py` | `tests/t11_131_8e_batch/lifecycle_perf_receipt.rs` | 17 | 17 |
| `tests/test_linear_bound_cert.py` | `tests/t11_131_8e_batch/linear_bound_cert.rs` | 14 | 14 |
| `tests/test_marginal_cost.py` | `tests/t11_131_8e_batch/marginal_cost.rs` | 7 | 7 |
| `tests/test_math_state_snapshot.py` | `tests/t11_131_8e_batch/math_state_snapshot.rs` | 29 | 29 |
| `tests/test_mathematical_transaction.py` | `tests/t11_131_8e_batch/mathematical_transaction.rs` | 9 | 9 |
| **total** | **30 Python files / 30 Rust modules** | **427** | **441** |

## Unmatched / missing Python tests

**None.** Every Python `def test_*` is represented by a native `#[test]`.
The default native name is the Python name with the leading `test_` removed;
these explicit renames are the only differences (all checked by matching each
Python file against its Rust module):

| Python test | native test |
| --- | --- |
| `test_markers_unique` (`tests/test_bridge_fwd_cert.py`) | `markers_are_unique_and_ordered` |
| `test_kv_parser` (`tests/test_failed_construction_benchmark.py`) | `kv_parser_parses_values` |
| `test_parse_remote_refs` (`tests/test_hf_direct_sync.py`) | `parse_remote_refs_splits_heads_tags_and_other` |
| `test_build_push_command` (`tests/test_hf_direct_sync.py`) | `build_push_command_never_forces_implicitly` |
| `test_01_modified_machine_code_bytes` ... `test_12_transitive_dependency_invalidation` (`dev/assurance_lifecycle/test_lifecycle.py`) | same names with the `test_0N_` numbering prefix removed (`modified_machine_code_bytes` ... `transitive_dependency_invalidation`) |

## Extra native tests (no Python `def test_` counterpart)

- `tests/t11_131_8d_batch/bound_observation_fixture.rs` (7): the Python file is
  a fixture builder, not a test class.
- `tests/t11_131_8d_batch/synthetic_compiler.rs` (6): the Python file is a
  fixture builder, not a test class.
- `tests/t11_131_8d_batch/bounded_parallel.rs` (+1):
  `max_active_never_exceeds_limit_under_any_scheduling` added by T11.135.3.

## `test_proof_guard_fails_closed` refusal parity

`tests/test_coverage_frontier.py::test_proof_guard_fails_closed` installs the
Python proof-open audit hook and asserts a `.ml` open raises `PermissionError`.
The native port now exercises real refusal behaviour, not only structure:
`coverage_frontier::check_proof_path` / `guarded_read` / `guarded_read_to_string`
refuse `.ml` and forbidden proof-marker paths, and
`tests/t11_131_8d_batch/coverage_frontier.rs::proof_guard_fails_closed` creates
temporary `.ml` and `/.bench/s2n-bignum/` paths, asserts both reads refuse with
`forbidden proof path open`, and asserts an ordinary `.json` path is accepted.
The report's structural `forbidden_patterns` and input-allowlist checks remain.
