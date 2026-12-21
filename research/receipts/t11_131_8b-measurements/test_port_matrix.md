# T11.131.8b ported test matrix

Per-module test counts from the final `cargo test --offline --test t11_131_8b_python_test_batch` log (`cargo_test_8b.txt`):

```text
module                              tests   source test file
bridge_cache_retention                  9   tests/test_bridge_cache_retention.py
arith_boundary                          6   tests/test_arith_boundary.py
rate_confidence_report                  6   tests/test_rate_confidence_report.py
xcii710_event_trace                     5   tests/test_xcii710_event_trace.py
generic_width_instantiation             4   tests/test_generic_width_instantiation.py
prereg_invariants                      10   tests/test_t111120_final_prereg.py + tests/test_t111121_outcome_labels.py (5 + 5)
evidence_source_identity                 7   tests/test_evidence_source_identity.py
current_evidence_certificate_join       5   tests/test_current_evidence_certificate_join.py
spent_eligibility                       8   tests/test_t11_118_6_spent_eligibility.py
dev_jail                                3   tests/test_dev_jail.py
select_sealed_targets                   4   tests/test_select_sealed_targets.py
concrete_counterexample                 8   tests/test_concrete_counterexample.py
sealed_clean                            6   tests/test_sealed_clean_batch.py
xcii771_mutation_survivors              4   tests/test_xcii771_mutation_survivors.py
total                                  85   15 Python test files
```
