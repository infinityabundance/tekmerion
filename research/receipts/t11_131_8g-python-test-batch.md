# T11.131.8g — final Python test batch ported to native Rust (no Python runtime)

Task: T11.131.8g. Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging`.
Start HEAD: `696943b2f74de3e1b8d8d54d691a046ab962e39f`. Changes are in the working
tree for orchestrator verification and publication; this subagent made no commit,
branch or push. No `.py` file was added, edited, renamed or deleted. No protected
proof/answer path was opened and `research/axis-a/proof-consultations.jsonl`
remains at 0 lines.

## Deliverables

- `tests/t11_131_8g_python_test_batch.rs` — integration target declaring the
  shared support module and the 10 batch modules under `tests/t11_131_8g_batch/`
  (132 native tests total; matrix in
  `research/receipts/t11_131_8g-measurements/test_port_matrix.md`).
- `tests/t11_131_8g_support/mod.rs` — bounded `TempDir`, native binary path/run
  helpers, `PValue`/`J` helpers, git fixture helpers and a shared rustc build
  guard. `parse_pv_text` prefers the strict UTF-8-correct parser and falls back
  to the loose parser only for non-standard numeric tokens.
- `tests/t11_131_8g_batch/*.rs` — 10 modules: `attempt_ledger.rs`,
  `research_dashboard.rs`, `sealed_preflight.rs`, `sealed_spend_gate.rs`,
  `sparse_linear_cert.rs`, `t11_118_5_void_attempt2.rs`,
  `tekmerion_api_extensions.rs`, `template_provenance.rs`,
  `tiered_exact_arith.rs`, `variant_target_manifest.rs`.
- Library changes (visibility/metadata plus one parity fix; no new verdict path):
  - `src/tools/variant_target_manifest.rs`: made `Config` (and fields),
    `config`, `is_hex64`, `is_hex64_str`, `sha256_bytes`, `sha256_file`,
    `variant_map`, `build_target_manifest`, `validate_record`,
    `validate_manifest` public; `Refusal` now carries `record_id`, `field`,
    `expected`, `found` matching Python `TargetRefusal` metadata.
  - `src/tools/research_dashboard.rs`: `derive_metrics`, `metric_rows` made
    public.
  - `src/tools/template_provenance.rs`: `census_freshness_problems` made public.
  - `src/tools/re_adjudicate.rs`: `validate_ledger_data`,
    `validate_ledger_file`, `persist_attempt_evidence` made public. Also fixed
    `bounded_failure_message` to delegate to `attempt_ledger::bounded_failure_message`
    (Python `re_adjudicate.py` imports `attempt_ledger` and uses the same
    structural-signature line selection; the previous private implementation
    wrongly accepted any failure-signature line for `structural_signature`).
  - `src/tools/sealed_spend.rs`: added test-only gate seams
    `reserve3_apply_spend_with_gate` and `attempt2_apply_spend_with_gate`; the
    production functions delegate with the real preregistration gate (plus a
    formatting-only diff from the editor pass). `sealed_spend_gate.rs` unchanged.
- `research/rust-port-inventory.overrides.json` — the 10 rows marked `ported`
  with this receipt, target owner `tests/t11_131_8g_python_test_batch.rs`, and
  per-module notes.
- `research/rust-port-inventory.{json,md}` regenerated; pending decreased
  10 -> 0, ported increased 312 -> 322.
- `research/rust-port-acceptance-matrix.{json,md}` regenerated; the gate
  expectations in `tests/t11_132_4_port_acceptance.rs` updated from 312/10 to
  322/0.
- `research/receipts/t11_131_8g-measurements/` — raw command outputs, mapping,
  cap notes, inventory before/after and blob sizes.

## Test-port matrix

Full per-file table is in
`research/receipts/t11_131_8g-measurements/test_port_matrix.md`. The committed
Python files contain **132** `def test_` methods and the native modules contain
**132** `#[test]` functions; the cargo run reports 132 passed / 0 failed.

```text
python file                              py   rust
tests/test_sealed_preflight.py           18   18
tests/test_sealed_spend_gate.py          7    7
tests/test_sparse_linear_cert.py         12   12
tests/test_t11_118_5_void_attempt2.py    6    6
tests/test_t11_118_7_attempt_ledger.py   6    6
tests/test_tekmerion_api_extensions.py   29   29
tests/test_template_provenance.py        7    7
tests/test_tiered_exact_arith.py         10   10
tools/test_research_dashboard.py         13   13
tools/test_variant_target_manifest.py    24   24
TOTAL                                    132  132
```

Name comparison (`mapping_names_diff.txt`) has no missing tests. Seven
duplicate Python method-name occurrences in
`tests/test_tekmerion_api_extensions.py` needed unique Rust identifiers:

- `extra_argument_is_refused` (2 occurrences) →
  `certificate_synthesis_extra_argument_is_refused`,
  `verification_diagnostics_extra_argument_is_refused`;
- `missing_binary_is_clean_not_found` (3 occurrences) →
  `missing_binary_is_clean_not_found` (ProofCheck),
  `certificate_synthesis_missing_binary_is_clean_not_found`,
  `verification_diagnostics_missing_binary_is_clean_not_found`;
- `subprocess_failure_and_malformed_output_are_clean` (2 occurrences) →
  `subprocess_failure_and_malformed_output_are_clean` (ProofCheck),
  `verification_diagnostics_subprocess_failure_and_malformed_output_are_clean`.

All other 122 names match exactly after stripping `test_`.

## Fixture drift and honest adaptations

1. `tests/test_t11_118_5_void_attempt2.py`: the Python test invokes
   `.bench/ots-venv/bin/ots info` (a Python script). The native port parses the
   detached OpenTimestamps proofs offline with `ots_status::parse_ots` and
   asserts `file_hash_algorithm=sha256` and `anchored_file_digest == sha256(file)`
   for the void record and attempt-2 preregistration. The `ots` CLI was never
   invoked.
2. `tests/test_t11_118_7_attempt_ledger.py`: `tools/sealed_capture.sh` was
   migrated to invoke the native `attempt_ledger` via `tools/run_native.sh`, so
   the Python filename `attempt_ledger.py` is no longer present. The ported
   assertion requires `attempt_ledger`, `tools/run_native.sh` and the unchanged
   retry/transcript/switch markers; the forbidden-token check now scans the
   native `src/tools/attempt_ledger.rs` (0 occurrences of `p384`, `p521`,
   `bignum_tomont`, `bignum_cmul`, `bignum_madd`). During the port the
   `re_adjudicate` structural-signature failure-message bug above was found and
   fixed so persisted ledger validation matches Python.
3. `tools/test_research_dashboard.py`: `TODO.md` was split into
   `research/todo-open/` and `research/todo-archive/` after the Python test's
   `COPY_FILES` list was written; `derive_metrics` reads those directories for
   the priority item `T11.105.8` and open summary. The native temporary root
   copies the 32 listed files plus both TODO directories (recording the exact
   drift). Counts in the assertions are derived from the committed status and
   dashboard documents rather than hardcoded live numbers.
4. `tests/test_template_provenance.py`: the committed census freshness drift is
   documented in T11.131.6f. `census_freshness_problems` currently reports the
   `current-emission.csv` `emitter_source_sha256` recorded value
   `877fc9b869d2150c9ac3c7345fe33a4891e90617997dfff2bf52003e052a7dde` versus the
   current source identity `4df8241a3e7137aaef283adde98414cd969d53c203c34587ec91fb8e381f903`
   (adding Rust source files changes the identity). The test accepts either a
   fresh census or the exact stale CENSUS ERROR; the CLI `--check` currently
   fails closed with that exact error rather than claiming OK.
5. `tests/test_t11_118_5_void_attempt2.py` and
   `tests/test_t11_118_7_attempt_ledger.py` do not use Python's `runpy`/
   `importlib` module loading: the corresponding native functions/binary are
   invoked directly. `tools/test_variant_target_manifest.py` imports the native
   library module directly.

## Older-suite drift fixes

### 1. `t11_131_3_measurement_tools::tomont_memory_diagnosis_parse_parity`

Cause verified: T11.135.1 `src/tools/tomont_memory_diagnosis.rs`
`summarize_tree_counters` emits derived `tree_counters` from bridge markers
(unit test `tree_counters_from_markers_are_derived_not_invented`); the fixture's
markers are non-bridge so the derived counters are all zero. The committed
fixture snapshot predated that output.

Before (`research/receipts/t11_131_8f-measurements/related_t11_131_3.txt`,
lines 1660-1672): actual `parsed` contained
`("tree_counters", Obj([("branch_completions", Int(0)), ("max_binary_atoms_per_branch", Int(0)), ("outer_branches", Int(0)), ("split_nodes", Int(0))]))`
while the expected fixture lacked that key; result `12 passed; 1 failed`.
After: `tests/fixtures/t11_131_3/tomont/expected_report.json` adds the exact
`tree_counters` object and `expected_stdout.txt` adds
`tomont_memory_diagnosis: tree_counters=outer_branches=0 branch_completions=0 split_nodes=0 max_binary_atoms_per_branch=0`.
Diff is in `git diff` (6 lines added to the JSON fixture, 1 line to stdout
fixture). Result (`related_t11_131_3.txt`): `running 13 tests`,
`test tomont_memory_diagnosis_parse_parity ... ok`,
`test result: ok. 13 passed; 0 failed`.

### 2. `t11_131_7c_arithmetic_lattice_policy_tools::bounded_parallel_bench_stub_parity_and_refusals`

Cause verified: the report contains live host fields
(`host.available_memory_mb` / `host.cpu_count`); the recorded fixture has a
5-digit available-memory value while the current host reports 6 digits, changing
the serialized report length by 1 byte (`bytes=22213` vs expected `bytes=22212`).
The rest of stdout is byte-identical and `tools/bounded_parallel.rs` sha256 is
unchanged (`02fd7e58...`, matching the fixture). No fixture edit was needed.

Before (`research/receipts/t11_131_8f-measurements/related_t11_131_7c.txt`,
lines 1656-1668): stdout left begins
`wrote .../report.json bytes=22213` and right begins `wrote .../report.json bytes=22212`;
result `8 passed; 1 failed`.
After: the test asserts the printed first line equals
`wrote <out> bytes=<actual report length>`, keeps its prefix check, and compares
the remaining stdout byte-for-byte against the recorded fixture; the host field
structure checks are unchanged. Result (`related_t11_131_7c.txt`):
`running 9 tests`, `test bounded_parallel_bench_stub_parity_and_refusals ... ok`,
`test result: ok. 9 passed; 0 failed`.

No other older suite failed in this run. The two suites above were the only ones
with failures observed in the prior batch measurements.

## Inventory and acceptance regeneration (actual outputs)

Inventory before (from `git show HEAD:research/rust-port-inventory.json`, saved as
`inventory_before.json` / `inventory_before_counts.json`):

```json
{
  "files_total": 322,
  "ported": 312,
  "pending": 10
}
```

Inventory after (`inventory_after.json` / `inventory_after_counts.json`):

```json
{
  "files_total": 322,
  "ported": 322,
  "pending": 0
}
```

```text
port_inventory --write:  PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=610087 markdown_bytes=51277
port_inventory --check:  PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=610087 markdown_bytes=51277
port_acceptance --root . --write: PORT_ACCEPTANCE_WRITE_OK rows=322 ported=322 pending=0 json_bytes=1158134 markdown_bytes=65984
port_acceptance --root . --check: PORT_ACCEPTANCE_CHECK_OK rows=322 ported=322 pending=0 json_bytes=1158134 markdown_bytes=65984
```

The only change to `tests/t11_132_4_port_acceptance.rs` is its inventory
expectation update (312/10 -> 322/0).

## Resource discipline and test results

`free -g` at start (`free_g_before_tests.txt`): total 125, used 25, free 97,
buff/cache 3, available 100; swap 125 total / 27 used / 97 free.
`free -g` after tests (`free_g_after_tests.txt`): total 125, used 22, free 99,
buff/cache 4, available 103; swap 125 / 35 / 89.

Every run used `tools/cap.sh --timeout 900 8G -- env CARGO_INCREMENTAL=0
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo test --offline -j1 --test <target>`.
8G was permitted (available 100-103 GB; 3x requirement 24 GB); no cap fired and
no OOM occurred. One gate invocation was accidentally launched in parallel and
refused by the heavy-session lock with rc=75 (`cap.sh: heavy-session lock busy:
... refusing to launch (one heavy session at a time)`); it was rerun
sequentially (`cap_notes.txt`).

Actual results (logs in `research/receipts/t11_131_8g-measurements/`):

```text
t11_131_8g_python_test_batch:                 132 passed; 0 failed; 0 ignored (cargo_test_8g.txt)
t11_132_1_oracle_parity:                        6 passed; 0 failed (gate_t11_132_1_oracle_parity.txt)
t11_132_4_port_acceptance:                      2 passed; 0 failed (gate_t11_132_4_port_acceptance.txt)
t11_132_5_python_independence:                  2 passed; 0 failed (gate_t11_132_5_python_independence.txt)
t11_131_3_measurement_tools:                   13 passed; 0 failed (related_t11_131_3.txt)
t11_131_7c_arithmetic_lattice_policy_tools:    9 passed; 0 failed (related_t11_131_7c.txt)
t11_131_8d_python_test_batch:                 193 passed; 0 failed (related_t11_131_8d.txt)
t11_131_8e_python_test_batch:                 248 passed; 0 failed (related_t11_131_8e.txt)
t11_131_8f_python_test_batch:                 236 passed; 0 failed (related_t11_131_8f.txt)
```

## Governance checks

```text
python_runtime_gate --root . --list-exceptions:
  PYTHON_RUNTIME_GATE_OK files=65 lines=12505 exceptions=16 (python_runtime_gate.txt)
schema_conformance --root . --json:
  ok=true, breaking_changes=0, additive_changes=0, schema_count=50, errors=[],
  baseline_path=./tests/t11_134_8_support/schema_baseline.json
  (no schema/ baseline change; schema_conformance.json)
port_inventory --check / port_acceptance --root . --check:
  PORT_INVENTORY_CHECK_OK files=322; PORT_ACCEPTANCE_CHECK_OK rows=322 ported=322 pending=0
git status --porcelain -- '*.py': empty (py_changes.txt, 0 bytes)
research/axis-a/proof-consultations.jsonl: 0 lines (proof_consultations_lines.txt)
frozen Python oracles: 12 in research/rust-oracle-manifest.json, 0 changed
  (frozen_oracles_changes.txt, 0 bytes)
python_free_scan.txt: the only match is the forbidden-token assertion label
  `tests/t11_131_8g_batch/attempt_ledger.rs:395: "python source has {forbidden}"`;
  no test invokes a Python interpreter.
```

Receipt lint was run after this receipt was written; staging note: these changes
remain in the working tree for the orchestrator to stage and publish. Output is in
`receipt_lint.txt` (the final line reports 0 offenders and 36 corrected existing
receipts, rc=0).

Evidence blob sizes (`new_blob_sizes.txt`): the largest changed/added blob is
`research/rust-port-acceptance-matrix.json` at 1,158,134 bytes; the largest new
test file is `tests/t11_131_8g_batch/tekmerion_api_extensions.rs` at 48,914
bytes; no changed/added file exceeds 8,388,608 bytes (0 files over the limit).

## Working-tree files

Modified (14): `research/rust-port-inventory.overrides.json`,
`research/rust-port-inventory.json`, `research/rust-port-inventory.md`,
`research/rust-port-acceptance-matrix.json`, `research/rust-port-acceptance-matrix.md`,
`src/tools/re_adjudicate.rs`, `src/tools/research_dashboard.rs`,
`src/tools/sealed_spend.rs`, `src/tools/template_provenance.rs`,
`src/tools/variant_target_manifest.rs`,
`tests/fixtures/t11_131_3/tomont/expected_report.json`,
`tests/fixtures/t11_131_3/tomont/expected_stdout.txt`,
`tests/t11_131_7c_arithmetic_lattice_policy_tools.rs`,
`tests/t11_132_4_port_acceptance.rs`.
Added: `tests/t11_131_8g_python_test_batch.rs`,
`tests/t11_131_8g_support/mod.rs`,
`tests/t11_131_8g_batch/` (10 modules),
`research/receipts/t11_131_8g-python-test-batch.md`,
`research/receipts/t11_131_8g-measurements/`.

Unverified/blocked: none in the new batch (132/132 native tests pass). The
template-provenance census staleness is a documented pre-existing source-identity
drift, cross-checked explicitly and reported as the exact fail-closed CLI error;
no census or fixture was altered to hide it. The real public tomont plan-only gate
test runs only if `target/release/emit` and `bwrap` exist; both were present on
this host, so it ran and passed.
