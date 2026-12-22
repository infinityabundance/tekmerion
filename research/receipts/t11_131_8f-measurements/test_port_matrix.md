# T11.131.8f test-port matrix

Native target: `tests/t11_131_8f_python_test_batch.rs` with modules under
`tests/t11_131_8f_batch/` and shared helpers in `tests/t11_131_8f_support/mod.rs`.
Counts were taken from the committed Python files (`grep -c '^    def test_'`) and the
native modules (`grep -c '#\[test\]'`); the cargo run reports 236 passed / 0 failed.

| Python test file | Python `def test_` | Native module | Native `#[test]` | Unmatched / notes |
|---|---:|---|---:|---|
| `tests/test_mem_policy.py` | 20 | `mem_policy.rs` | 20 | none |
| `tests/test_memory_ledger.py` | 22 | `memory_ledger.rs` | 22 | none |
| `tests/test_modular_arith.py` | 14 | `modular_arith.rs` | 14 | none |
| `tests/test_mont_help_preloaded_image.py` | 11 | `mont_help_preloaded_image.rs` | 11 | none; emitter runs the native generator binary |
| `tests/test_mutation_harness.py` | 15 | `mutation_harness.rs` | 15 | none; u64 word-count boundary stands in for Python's `2^64` word (see receipt) |
| `tests/test_pending_repair_ledger.py` | 7 | `pending_repair_ledger.rs` | 7 | none |
| `tests/test_product_lattice.py` | 13 | `product_lattice.rs` | 13 | none |
| `tests/test_rate_stats.py` | 60 | `rate_stats.rs` | 60 | none; three combined port tests were split so all 60 Python names exist |
| `tests/test_reserve_populations.py` | 21 | `reserve_populations.rs` | 21 | one intentional Rust rename: Python `33_remaining_preserved_and_wrong_size_refused` -> Rust `thirty_three_remaining_preserved_and_wrong_size_refused` (Rust identifiers cannot start with a digit); all other names identical |
| `tests/test_reserve_scope.py` | 11 | `reserve_scope.rs` | 11 | none |
| `tests/test_rss_sampler.py` | 5 | `rss_sampler.rs` | 5 | none |
| `tests/test_sampled_mutation.py` | 13 | `sampled_mutation.rs` | 13 | none |
| `tests/test_sealed_clean_image.py` | 7 | `sealed_clean_image.rs` | 7 | none; source-hygiene strings target the native capture source where the Python test read Python source |
| `tests/test_sealed_clean_tomont.py` | 6 | `sealed_clean_tomont.rs` | 6 | none; template check targets native `dev_corpus_tomont_real.rs` |
| `tests/test_sealed_perf_gate.py` | 11 | `sealed_perf_gate.rs` | 11 | none; contamination assertion expects the 11 native required attack checks instead of Python unittest's 13 discovered tests; end-to-end uses a temporary working-tree baseline commit (see receipt) |
| **Total** | **236** | | **236** | |

Detailed name comparison is in `mapping_names_diff.txt`; raw counts are in
`mapping_counts.txt`.
