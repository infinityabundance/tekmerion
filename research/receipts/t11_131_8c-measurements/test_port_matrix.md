# T11.131.8c port matrix

Native test target: `tests/t11_131_8c_python_test_batch.rs` (135 tests).
Counts from `cargo test --offline --test t11_131_8c_python_test_batch -- --list`.

| module (`tests/t11_131_8c_batch/`) | tests | source Python test |
| --- | ---: | --- |
| `variant_manifest.rs` | 10 | `tools/test_variant_manifest.py` |
| `hf_mirror_map.rs` | 8 | `tools/test_hf_mirror_map.py` |
| `invariant_placement.rs` | 16 | `dev/invariant_placement/test_placement.py` |
| `e2e_demo.rs` | 10 | `dev/e2e_demo/test_demo.py` |
| `cargo_guard.rs` | 7 | `tests/test_cargo_guard.py` |
| `self_containment_admission.rs` | 7 | `tests/test_self_containment_admission.py` |
| `doctrine_progress.rs` | 5 | `tests/test_doctrine_progress.py` |
| `redteam_pipeline.rs` | 6 | `tests/test_redteam_pipeline.py` |
| `native_arith_check.rs` | 10 | `tests/test_native_arith_check.py` |
| `performance_ambitions_report.rs` | 13 | `tests/test_performance_ambitions_report.py` |
| `redteam_corpus.rs` | 10 | `tests/test_redteam_corpus.py` |
| `sealed_report.rs` | 11 | `tests/test_sealed_report.py` |
| `failure_memory.rs` | 6 | `tests/test_failure_memory.py` |
| `self_containment_status.rs` | 8 | `tests/test_self_containment_status.py` |
| `proof_access.rs` | 8 | `tests/test_proof_access.py` |
| **total** | **135** | **15 Python test files** |
