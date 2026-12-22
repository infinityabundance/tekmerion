# T11.131.8f — sixth Python test batch ported to native Rust (no Python runtime)

Task: T11.131.8f. Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging`.
Start HEAD: `5611422e9c61eaa5fb155213567a117be3984251`. Changes are in the working tree
for orchestrator verification and publication; this subagent made no commit, branch or
push. No `.py` file was added, edited, renamed or deleted. No protected proof path was
opened and `research/axis-a/proof-consultations.jsonl` remains at 0 lines.

## Deliverables

- `tests/t11_131_8f_python_test_batch.rs` — integration target declaring the shared
  support module and the 15 batch modules under `tests/t11_131_8f_batch/` (236 native
  tests total; matrix in `research/receipts/t11_131_8f-measurements/test_port_matrix.md`).
- `tests/t11_131_8f_support/mod.rs` — bounded `TempDir` (including an in-repo variant
  for the classifier output path), native binary path/run helpers, `PValue`/`J` helpers,
  git helpers and a heavy-session mutex for tests that launch `tools/cap.sh`.
- `tests/t11_131_8f_batch/*.rs` — 15 modules: the four modules from the interrupted
  start (pending_repair_ledger, product_lattice, rate_stats, rss_sampler) were reviewed
  and completed (`rate_stats` was split into the 60 Python test names), and the 11
  remaining modules were implemented (mem_policy, memory_ledger, modular_arith,
  mont_help_preloaded_image, mutation_harness, reserve_populations, reserve_scope,
  sampled_mutation, sealed_clean_image, sealed_clean_tomont, sealed_perf_gate).
- Visibility-only library changes (no new verdict path):
  - `src/tools/memory_ledger.rs`: `TAXONOMY_FIELD_ORDER`, `taxonomy_fields_pv`,
    `sha256_file`, `LedgerError` (+`message`), `pinned_baseline`,
    `pinned_baseline_path`, `verify_pinned_baseline`, `analyze_measurement`,
    `extract_measurement_taxonomy`, `validate_taxonomy_report`, `validate_ledger` made
    `pub`.
  - `src/tools/modular_arith.rs`: reduction/decode/certificate/fixture/report helpers and
    `Decoded`/`R` made `pub`.
  - `src/tools/product_lattice.rs`: pre-existing visibility diff retained (`R`,
    `DecodedProgram`, `decode_text`, `recognize_program`, `certify_karatsuba`,
    `recognize_file`).
  - `src/tools/sampled_mutation.rs`: `read_json_allowed`, `modulus_value` made `pub`.
  - `src/tools/sealed_reserve3_select.rs`: `build_selection` made `pub`.
  - `src/tools/mutation_harness.rs`: `KernelArgs` (`attempt_budget` field) and
    `parse_kernel` made `pub` so the ported kernel-parser assertions exercise the same
    parser as the Python test.
  - `src/tools/concrete_counterexample.rs`: unknown initial-flag refusal reason changed
    from `malformed-input` to `malformed-flags` to match the Python prototype's
    `MalformedInput("malformed-flags", ...)` and the ported test.
- `research/rust-port-inventory.overrides.json` — the 15 rows marked `ported` with this
  receipt, target owner `tests/t11_131_8f_python_test_batch.rs`, and per-module notes.
- `research/rust-port-inventory.{json,md}` regenerated; pending decreased 25 -> 10,
  ported increased 297 -> 312.
- `research/rust-port-acceptance-matrix.{json,md}` regenerated; the acceptance gate
  expectations in `tests/t11_132_4_port_acceptance.rs` were updated from 297/25 to
  312/10.
- `research/receipts/t11_131_8f-measurements/` — raw command outputs, mapping, cap
  notes and blob sizes.

## Test-port matrix

Full per-file table is in `research/receipts/t11_131_8f-measurements/test_port_matrix.md`.
The committed Python files contain **236** `def test_` methods (the parenthetical counts
in the task brief were stale: e.g. `test_mutation_harness.py` has 15, not 5;
`test_sealed_perf_gate.py` has 11, not 4; `test_reserve_populations.py` has 21, not 8).
The native modules contain **236** `#[test]` functions and the cargo run reports 236
passed / 0 failed.

```text
mem_policy                     py=20  rust=20
memory_ledger                  py=22  rust=22
modular_arith                  py=14  rust=14
mont_help_preloaded_image      py=11  rust=11
mutation_harness               py=15  rust=15
pending_repair_ledger          py=7   rust=7
product_lattice                py=13  rust=13
rate_stats                     py=60  rust=60
reserve_populations            py=21  rust=21
reserve_scope                  py=11  rust=11
rss_sampler                    py=5   rust=5
sampled_mutation               py=13  rust=13
sealed_clean_image             py=7   rust=7
sealed_clean_tomont            py=6   rust=6
sealed_perf_gate               py=11  rust=11
```

Name comparison (`mapping_names_diff.txt`) has one intentional unmatched name:

- `tests/test_reserve_populations.py`: Python
  `33_remaining_preserved_and_wrong_size_refused` is Rust
  `thirty_three_remaining_preserved_and_wrong_size_refused` because a Rust identifier
  cannot start with a digit. All other 235 names match after stripping `test_`.

`tests/test_rate_stats.py`: the interrupted start had combined three tests; they were
split into `negative_n`, `negative_k`, `k_greater_than_n`,
`non_integer_and_bool_counts`, `confidence_outside_open_unit_interval`,
`confidence_bool_rejected`, `extension_beyond_fixed_list_refused` and
`extension_beyond_target_budget_refused`, preserving every original assertion.

## Fixture drift and honest adaptations

1. `tests/test_sealed_perf_gate.py` contamination assertion: the native
   `check_contamination` implements the 11 required attack checks named in
   `EXPECTED_ATTACK_TESTS` (it consolidated the Python test modules' helper tests), so
   the native assertion expects `tests_ran == 11 == EXPECTED_ATTACK_TESTS.len()` and
   still requires all required names present, `missing_expected_attack_tests == []`,
   `skipped == []`, status pass and rc 0. The Python unittest discovery reported 13.
2. `tests/test_sealed_perf_gate.py` end-to-end: the committed candidate pins
   `base_ref=v0.5.7`, which predates the current tree's `Cargo.toml`, `Cargo.lock` and
   `research/sealed/frozen.json` pins (and this port's working-tree visibility edits
   under `src`). Running the gate in the current worktree failed closed on
   `permitted_dependencies_unchanged` with evidence `pinned_changed` including
   `Cargo.toml`, `Cargo.lock`, `research/sealed/frozen.json` and a non-empty
   `src_changed` list. That is the gate's intended fail-closed behaviour, not a bug. To
   exercise the real reduced end-to-end gate without weakening the gate or editing the
   committed candidate, the test constructs a temporary separate git directory
   (`GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE` under the test temp dir) whose baseline
   commit contains the current working tree for the paths the gate diffs, sets the
   temporary candidate's `base_ref` to that commit, and runs the native binary. The
   full report then passes (`ok=true`, 12 fields, no missing/failed).
3. `tests/test_mutation_harness.py`: Python passes `1 << 64` as a bad word to
   `build_case`. The native API takes `u64` words, so the representable bad-values case
   is a wrong word count (`6` words instead of `7`); the per-word bound is enforced by
   the type. The unknown-flag refusal reason fix above preserves the Python
   `malformed-flags` assertion.
4. `tests/test_mont_help_preloaded_image.py` theorem-name regex: the native test
   reproduces Python's multiline `\s*` behaviour (definitions split after `=`) and
   matches the committed 118 theorem names in order; no data drift.
5. `tests/test_sealed_clean_image.py` / `tests/test_sealed_clean_tomont.py`: source
   hygiene assertions inspect the native capture source
   `src/tools/sealed_clean_capture.rs` (and native `dev_corpus_tomont_real.rs` for the
   template check) instead of reading the Python prototype source; the native strings
   (`pub const ALLOWED_EXTRA_MODULES`, `PROHIBITED_ENV_TOKENS`, `library_trust_guard`,
   `build_cold_leader`, `meta_pin_check`) are checked explicitly.
6. Committed reserve/registry/sample/mutation/mont fixtures were re-checked wherever the
   Python tests pinned values (reserve 32 active ids; v1/v2/v3/v4 registry SHA-256 pins;
   v4 rederivation counts/mapping; sampled-mutation 293/16/309 and 96/96; mont-helper
   118 theorems; 91/100 fast mutation). No committed fixture needed a drift edit in this
   batch.

## Memory / cap history and actual test commands

`free -g` before tests (`free_g_before_tests.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          20         100           0           4         104
Swap:            125          28          97
```

`free -g` after tests (`free_g_after_tests.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          21          99           0           5         103
Swap:            125          28          97
```

Every run used `tools/cap.sh --timeout 900 8G -- env CARGO_INCREMENTAL=0
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo test --offline -j1 ...`. 8G was permitted
(available 103-104 GB; 3x requirement 24 GB). Preflight line:

```text
cap.sh: preflight memory available_gb=104 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
```

Three gate invocations were initially launched in parallel by mistake and refused by the
single heavy-session lock with rc=75 (`cap.sh: heavy-session lock busy: ... refusing to
launch (one heavy session at a time)`); they were rerun sequentially. No cap fired, no
OOM occurred.

Final batch run (`cargo_test_8f.txt`):

```text
test result: ok. 236 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.22s
cap.sh: group=79644 rc=0 sampled_group_peak_rss_kb=669124 max_process_vmhwm_kb=352892 elapsed_s=9.284
```

Required gate and related suites (all sequential, logs in measurements/):

```text
t11_132_1_oracle_parity:          6 passed; 0 failed
t11_132_4_port_acceptance:        2 passed; 0 failed
t11_132_5_python_independence:    2 passed; 0 failed
t11_131_8d_python_test_batch:     193 passed; 0 failed
t11_131_8e_python_test_batch:     248 passed; 0 failed
t11_131_6e_mutation_redteam_reserve: 7 passed; 0 failed
t11_131_6b_mutation_sealed_tools: 13 passed; 0 failed
t11_131_6g_sealed_clean_redteam:   9 passed; 0 failed
```

Two directly related older suites have one pre-existing unrelated failure each (the
source files involved were not edited by this batch):

```text
t11_131_3_measurement_tools: 12 passed; 1 failed (related_t11_131_3.txt, single-test rerun related_t11_131_3_tomont_single.txt)
  pre-existing unrelated failure: tomont_memory_diagnosis_parse_parity
  observed actual report contains `tree_counters` zero counters while the committed
  tests/fixtures/t11_131_3/tomont/expected_report.json lacks that key (verified with a
  direct diff against target/spg-debug/tomont_actual.json); none of this batch's edits
  touch tomont_memory_diagnosis or its fixture.

t11_131_7c_arithmetic_lattice_policy_tools: 8 passed; 1 failed (related_t11_131_7c.txt)
  pre-existing unrelated failure: bounded_parallel_bench_stub_parity_and_refusals
  stdout differs only in the written report byte count (bytes=22213 vs expected
  bytes=22212); bounded_parallel_bench/bounded_parallel sources were not edited by this
  batch.
```

## Inventory and acceptance regeneration (actual outputs)

Inventory before (`inventory_before.json` from `git show HEAD:research/rust-port-inventory.json`):

```json
{
  "status_counts": { "pending": 25, "ported": 297 },
  "total_files": 322,
  "total_bytes": 9163054,
  "total_lines": 222794
}
```

Inventory after (`inventory_after.json`):

```json
{
  "status_counts": { "pending": 10, "ported": 312 },
  "total_files": 322,
  "total_bytes": 9163054,
  "total_lines": 222794
}
```

`port_inventory --write` / `--check` and `port_acceptance --write` / `--check` outputs
are in `port_inventory_check.txt` and `port_acceptance_check.txt` (actual final lines
recorded after the final regeneration below). The acceptance test expectation update in
`tests/t11_132_4_port_acceptance.rs` is the only change to that suite.

## Governance checks

```text
python_runtime_gate: PYTHON_RUNTIME_GATE_OK files=65 lines=12505 exceptions=16 (python_runtime_gate.txt)
schema_conformance --root . --json: ok=true, breaking_changes=0, additive_changes=0, schema_count=50, errors=[] (schema_conformance.json)
receipt_lint research/receipts: receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts (rc=0; receipt_lint.txt)
git status --porcelain -- '*.py' and git diff --name-only -- '*.py': empty (py_changes.txt, 0 bytes)
research/axis-a/proof-consultations.jsonl: 0 lines (proof_consultations_lines.txt)
python_free_scan.txt: 0 lines (no Python invocation in the new test/support files; the only `import subprocess` text is a forbidden-token literal asserted absent from native source in modular_arith.rs, recorded in forbidden_token_literals.txt)
research/rust-oracle-manifest.json: 12 oracles, unchanged
```

Evidence blob sizes (`new_blob_sizes.txt`): the largest changed/added blob listed is
`research/rust-port-acceptance-matrix.json` at 1,138,445 bytes; the largest new test
file is `tests/t11_131_8f_batch/memory_ledger.rs` at 88,743 bytes; no changed/added file
exceeds 8,388,608 bytes.

## Working-tree files

Modified: `research/rust-port-inventory.overrides.json`,
`research/rust-port-inventory.json`, `research/rust-port-inventory.md`,
`research/rust-port-acceptance-matrix.json`, `research/rust-port-acceptance-matrix.md`,
`src/tools/concrete_counterexample.rs`, `src/tools/memory_ledger.rs`,
`src/tools/modular_arith.rs`, `src/tools/mutation_harness.rs`,
`src/tools/product_lattice.rs`, `src/tools/sampled_mutation.rs`,
`src/tools/sealed_reserve3_select.rs`, `tests/t11_132_4_port_acceptance.rs`.
Added: `tests/t11_131_8f_python_test_batch.rs`, `tests/t11_131_8f_support/mod.rs`,
`tests/t11_131_8f_batch/` (15 modules),
`research/receipts/t11_131_8f-python-test-batch.md`,
`research/receipts/t11_131_8f-measurements/`.

Unverified/blocked: none in the new batch (236/236 native tests pass). The two
pre-existing unrelated failures above are recorded verbatim with their observed causes
and were not fixed here.
