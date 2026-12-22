# T11 TODO reconciliation — compact TODO.md and regenerate derived artifacts

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `deb02d925ea0ac834c1beea101574e9f8c3cc74d`.
- **Changes:** prepared for orchestrator verification and publication.
- **Scope:** compact `TODO.md` below the 100,000-byte lint limit and regenerate
  the derived reports and `tests/fixtures/t11_131_3` snapshots they feed.
- **Preserved:** all existing T11.135.1 changes (`tools/bridge_fwd_mont.ml`,
  `tests/bridge_fwd_cert_selftest.sh`,
  `tests/bridge_fwd_cert_selftest_driver.ml`,
  `research/receipts/t11_135_1-*` and their measurement files) were left in
  place. No Python file was created, edited, renamed or deleted
  (`git status --porcelain -- '*.py'` produced no lines); no protected path was
  opened or modified; `research/axis-a/proof-consultations.jsonl` remains 0
  lines.

## 1. TODO compaction

- `TODO.md` before: **102,816 bytes**; after: **92,548 bytes** (limit 100,000).
- Only verbose progress paragraphs were shortened; every checkbox status and
  item identifier is unchanged (93/93 status-and-id rows identical to base
  HEAD). Open items remain open and T11.135.1 remains `[~]`.

## 2. Derived-report regeneration

Regenerated in dependency order (the reports embed each other's digests, so a
single sequential pass was required):

```text
$ ./target/debug/marginal_cost --root .
marginal_cost: accepted=279/898 windows=10 measured_receipts=63 measured_kernel_sessions=2795 measured_elapsed_s=106201.075 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: wrote research/axis-a/marginal-cost.json bytes=510802
marginal_cost: wrote research/axis-a/marginal-cost.md bytes=53028

$ ./target/debug/coverage_frontier --root .
coverage_frontier: wrote research/axis-a/coverage-frontier.json research/axis-a/coverage-frontier.md research/axis-a/capability-dependency-graph.json research/axis-a/capability-portfolio.json
coverage_frontier: total=898 accepted=279 unsupported=619 classified=619 capabilities=9
coverage_frontier: top_leverage=bound_derivation score=47.238889 direct=614

$ ./target/debug/coverage_frontier_metamorphic --root . --write
coverage_frontier_metamorphic: wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/coverage-frontier-metamorphic.json development_identical=True protected_changed=True proof_checks_pass=True

$ ./target/debug/lifecycle_perf_receipt --root .
lifecycle_perf_receipt: wrote json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md runs=3 stages=10

$ ./target/debug/performance_ambitions_report --root .
performance_ambitions_report: wrote research/axis-a/performance-ambitions.json (98738 bytes)
performance_ambitions_report: wrote research/axis-a/performance-ambitions.md (45402 bytes)

$ ./target/debug/memory_ledger build --measurement research/receipts/t11_123_1-measurements/dev_real_p384.json --measurement research/receipts/t11_123_1-measurements/dev_real_p384_memprof.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_full.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_4g.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_23g.json --out-json research/axis-a/mathematical-memory-ledger.json --out-md research/axis-a/mathematical-memory-ledger.md --root .
memory_ledger: build=ok workloads=5 inputs=5 bytes=7932725 sha256=92276c386af19652cf3a5b40f0854ac955bd8906d3bbe64e6effef726acbb4e5

$ ./target/debug/research_dashboard --root .
research_dashboard: wrote research/DASHBOARD.md (29588 bytes), research/dashboard.json (53182 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619

$ ./target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2126165 B) and research/todo-index.md (1272724 B); total=3612 open=2048 done=1564 active=93 open_backlog=1955 archive=1564
```

`ots_status --root . --check` already reported `OK` with the seven pending
anchors and two target mismatches preserved honestly, so its status file was
not rewritten.

## 3. Fixture refresh and bounded test

The `tests/fixtures/t11_131_3/{lifecycle_perf_receipt,performance_ambitions_report,memory_ledger}`
snapshots were regenerated with the native binaries using the same flags as the
test. Example exact outputs:

```text
memory_ledger: build=ok workloads=2 inputs=2 bytes=58290 sha256=940b50e49eda8966ea8bae9c044e4187f3e270b92a38e557d8833d8e97ab80c5
memory_ledger: check=ok sha256=940b50e49eda8966ea8bae9c044e4187f3e270b92a38e557d8833d8e97ab80c5 bytes=58290
memory_ledger: adjudicate=ok ledger_sha256=940b50e49eda8966ea8bae9c044e4187f3e270b92a38e557d8833d8e97ab80c5 workloads=2
```

```text
$ tools/cap.sh --timeout 900 4G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline -j1 --test t11_131_3_measurement_tools
running 13 tests
...
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 28.34s

cap.sh: group=2680344 rc=0 sampled_group_peak_rss_kb=108908 max_process_vmhwm_kb=50048 elapsed_s=28.380
```

`free -g` before the capped run reported 97 GiB available (above the 3×4G
safety factor, 12 GiB required).

## 4. Final checks (actual outputs)

```text
$ ./target/debug/todo_index --root . --check
todo_index: OK

$ ./target/debug/todo_lint --root .
todo_lint: OK TODO.md=92548 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open

$ ./target/debug/research_dashboard --root . --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ ./target/debug/marginal_cost --root . --check
marginal_cost: accepted=279/898 windows=10 measured_receipts=63 measured_kernel_sessions=2795 measured_elapsed_s=106201.075 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md

$ ./target/debug/coverage_frontier --root . --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)

$ ./target/debug/coverage_frontier_metamorphic --root . --check
coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True

$ ./target/debug/ots_status --root . --check
SUMMARY: anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7 upgraded_files=14
PENDING: research/axis-a/sealed-reserve-v4.json.ots, research/axis-a/sealed-reserve-v5.json.ots, research/sealed/reserve3/attempt2/preregistration.json.ots, research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json.ots, research/sealed/reserve3/attempt2/reexecution/final/preregistration.json.ots, research/sealed/reserve3/attempt2/reexecution/preregistration.json.ots, research/sealed/reserve3/void-attempt1.json.ots
TARGET_MISMATCH: research/axis-a/sealed-reserve.json.ots, research/sealed/reserve-populations-v4-eligibility.json.ots
ots_status: OK anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7 upgraded_files=14

$ ./target/debug/doctrine_progress --root . --check
doctrine_progress: OK accepted=279/898 unsupported=619 strict_self_contained=246 pending_repair=33 clean_provenance=1 best_completed_raw_ratio=1.211876x ladder_any_met=False

$ ./target/debug/lifecycle_perf_receipt --root . --check
lifecycle_perf_receipt: check=ok runs=3 stages=10 json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md

$ ./target/debug/lifecycle_perf_receipt --root . --validate research/axis-a/lifecycle-perf-receipt.json
lifecycle_perf_receipt: validate=ok path=research/axis-a/lifecycle-perf-receipt.json runs=3 stages=10

$ ./target/debug/performance_ambitions_report --root . --check
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap

$ ./target/debug/schema_conformance --root . --json
ok=true schema_count=108 breaking_changes=0 additive_changes=0 errors=[]

$ ./target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts

$ ./target/debug/oracle_parity --verify-freeze --root .
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612

$ ./target/debug/port_inventory --root . --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=621516 markdown_bytes=51581

$ ./target/debug/port_acceptance --root . --check
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162285 markdown_bytes=56278

$ ./target/debug/port_parity --root . --check
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569

$ git status --porcelain -- '*.py'
(no output; 0 lines)

$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

All checks exited 0. The `oracle_parity` command also printed 29
`ORACLE_FREEZE_OK` per-file lines, and `ots_status` printed all 23 anchor rows
before the summary above.

## 5. Limitations

- `ots_status` retains 7 pending anchors and 2 target mismatches; these are
  existing honest states and were not altered or hidden.
- `receipt_lint research/receipts` reports 0 offenders; the 36 corrected
  receipts are historical entries already carrying appended corrections.
- The development `tomont_p384` proof still has no full kernel verdict; the
  T11.135.1 measurement WIP is preserved as-is.

## Full-suite drift repair after T11.120–T11.135 work

A full capped offline suite (`tools/cap.sh --timeout 2400 8G -- env CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline -j1 --no-fail-fast`) exposed one library-test compile error and eight failing test targets, all caused by legitimate source/fixture drift from the new modules and edits:

- `src/tools/product_lattice.rs`: added `PartialEq` to `Refusal` so the new `arith_derive::product_lattice_bridge` unit test compiles (`cargo test --lib`), no behavior change.
- `t11_120_math_dependency_metrics`: regenerated `research/axis-a/math-dependency-compression-metrics.{json,md}` with the native tool after `marginal-cost.json` was refreshed.
- `t11_131_2a_reference_api_core`: refreshed `tests/fixtures/t11_131_2a/failure_store_verify.txt` with the native `failure_store --root research/failures verify` output (current `src/tools/emit.rs` digest `d2ff76291491ac787de43e7228cda549cf6c44f849f06bb83d020629fd89b91d`).
- `t11_131_2b_evidence_dimensions`: refreshed `tests/fixtures/t11_131_2b/generation_ed.csv` from the native `evidence_dimensions --historical-audit` run (five construction-record digest updates from the refreshed template-provenance records).
- `t11_131_4_evidence_benchmark_tools`: updated `tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt` to `c1363cf6c8bd919402f617bdb6ac916bcb56923a3d6df6f00cc30bb24796f473` for the current `FWD_CERT_STANDALONE` script assembly.
- `t11_131_6a_corpus_sealed_tools`: updated the reserve3 preregistration hash expectation to `059e90707313d435f343cec09470ce33d4783e22a4880b566bf323452040cf9a` and regenerated `tests/fixtures/t11_131_6a/sealed/attempt2_prereg/expected.json` from the native attempt2 builder with the current `sealed_clean_capture.rs` and `library_trust_guard.rs`.
- `t11_131_7h_experiments_batch3`: refreshed `tests/fixtures/t11_131_7h/xcii708_report.json` from the native `experiment_xcii708_report` report (new `arith_derive` source inventory).
- `t11_131_8a_python_test_batch`: regenerated stale `research/experiments/xcii708/report.{json,md}` and `research/axis-a/clean-provenance-status.{json,md}` with their native tools.
- `t11_131_8b_python_test_batch`: added explicit `--available-cores 4` to the bounded worker-plan test so its deterministic expectation is pinned after the 1 GiB per-worker recalibration.

Targeted reruns after these repairs: `t11_120_math_dependency_metrics` 2 passed; `t11_131_2a_reference_api_core` 12 passed; `t11_131_2b_evidence_dimensions` 12 passed; `t11_131_4_evidence_benchmark_tools` 15 passed; `t11_131_6a_corpus_sealed_tools` 20 passed; `t11_131_7h_experiments_batch3` 11 passed; `t11_131_8a_python_test_batch` 104 passed; `t11_131_8b_python_test_batch` 85 passed (all 0 failed).
