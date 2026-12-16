# XCII.683 — validation record for T11.110.2, T11.110.3, T11.110.5

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `32490c0`
- **Resource check:**

```
$ tools/mem_guard.sh --cap 8G
mem_guard: available_gb=37 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=12 chosen_gb=8 verdict=allow reason=ok
mem_guard_rc=0

$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          87          27           0          11          37
Swap:            125         125           0
```

Disk: `/mnt/1tb_kingston` 1.3T total, 125G available (91% used).

## Python tests

```
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii683/sessions.jsonl \
    tools/cap.sh --timeout 600 8G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 98 tests in 8.170s

OK
cap.sh: group=3308115 rc=0 sampled_group_peak_rss_kb=184108 max_process_vmhwm_kb=209584 elapsed_s=8.222
unittest_rc=0
```

```
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii683/sessions.jsonl \
    tools/cap.sh --timeout 300 8G -- python3 tools/test_research_dashboard.py
Ran 11 tests in 3.713s

OK
cap.sh: group=3309400 rc=0 sampled_group_peak_rss_kb=88908 max_process_vmhwm_kb=48168 elapsed_s=3.754
dashboard_rc=0
```

```
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
```

## Rust tests for schema/receipt consumers

```
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
  TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii683/sessions.jsonl \
  tools/cap.sh --timeout 900 8G -- cargo test --offline --test sealed_bench -- --test-threads=2
   Compiling tekmerion v0.5.5 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized] target(s) in 54.87s
     Running tests/sealed_bench.rs (target/debug/deps/sealed_bench-68304a9ab12001c6)

running 6 tests
test a_non_synthetic_manifest_may_not_name_a_synthetic_task ... ok
test a_digest_mismatch_is_refused_before_any_compiler_runs ... ok
test a_visible_validation_proof_is_refused_before_any_compiler_runs ... ok
test an_upstream_proof_module_in_the_workdir_is_refused ... ok
test an_incorrect_acceptance_on_an_invalid_target_is_recorded_as_incorrect ... ok
test invalid_targets_are_expected_to_refuse_and_the_summary_keeps_categories_apart ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s

cap.sh: group=3309527 rc=0 sampled_group_peak_rss_kb=3286504 max_process_vmhwm_kb=2263860 elapsed_s=55.080
cargo_sealed_bench_rc=0
```

```
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
  TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii683/sessions.jsonl \
  tools/cap.sh --timeout 600 8G -- cargo test --offline --test receipt_lint -- --test-threads=2
    Finished `test` profile [optimized] target(s) in 0.04s
     Running tests/receipt_lint.rs (target/debug/deps/receipt_lint-99a8f67ce2c0c222)

running 6 tests
test canonical_state_line_is_accepted ... ok
test fenced_quoted_output_is_accepted ... ok
test hand_typed_no_commit_claim_is_refused ... ok
test self_referential_head_line_is_refused ... ok
test self_test_passes ... ok
test committed_ledger_is_clean ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.61s

cap.sh: group=3312128 rc=0 sampled_group_peak_rss_kb=140256 max_process_vmhwm_kb=147904 elapsed_s=0.660
cargo_receipt_lint_rc=0
```

Own cap ledger for these test commands:

```
$ python3 tools/session_budget.py --ledger .bench/xcii683/sessions.jsonl
kernel_sessions=4 elapsed_s=67.716 max_session_s=55.080 nonzero_rc=0
```

## Regenerated report and immutability hashes

```
$ python3 tools/sealed_report.py
sealed_report: populations=2 targets=47 emitted=0 refused=47 crashed=0 expectation_correct=0
sealed_report: generated_from=668340c731d36ac2e96c0e4967c8e05414dfaec90a207a76beb32dc8a00f7478
sealed_report: wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/sealed-report.json
sealed_report: wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/sealed-report.md
```

```
$ sha256sum research/sealed/reserve1/sealed-results.csv \
    research/sealed/reserve2/sealed-results.csv \
    research/sealed/reserve2/sealed-results-normalized.csv \
    research/sealed/reserve2/preregistration.json.ots \
    research/axis-a/sealed-reserve-v2.json.ots
44ad6c8e3030d3176ab76a63386dfa671d979f9c9a0cd09163048a47640996ca  research/sealed/reserve1/sealed-results.csv
11373215041b6d4a374790476ab0abc0bfc43563f618a3f8fca3077492aadd7a  research/sealed/reserve2/sealed-results.csv
d2c33c86be24d32d7bd5264b27f23cb26fcdd49ab7e1ab1ce7202a0fb1e1e6b3  research/sealed/reserve2/sealed-results-normalized.csv
e44b3c6970f6cb103e239456321da93f10e072b94fe51d8bba914ae2be987b48  research/sealed/reserve2/preregistration.json.ots
2e87a63adf7049a16f67ff72f3e04e1f889b0d80e8e460be143ae2bf5221b760  research/axis-a/sealed-reserve-v2.json.ots
```

Both historical sealed-results CSVs (`reserve1` and `reserve2`) are byte-identical
to their starting hashes; the two `.ots` originals are byte-identical too.
