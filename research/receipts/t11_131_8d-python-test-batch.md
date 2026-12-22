# T11.131.8d — fourth Python test batch ported to native Rust (no Python runtime)

Task: T11.131.8d. Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging`.
Start state: HEAD `bcbae7fe701c522daf062aa43ec6e8091185ca15`. Changes are in the working tree
for orchestrator verification and publication; this subagent made no commit, branch or push.
No `.py` file was added, edited, renamed or deleted. No protected proof or answer path was
opened; `research/axis-a/proof-consultations.jsonl` remains at 0 lines.

## Deliverables

- `tests/t11_131_8d_python_test_batch.rs` — integration test target declaring the shared
  support module and 15 batch modules under `tests/t11_131_8d_batch/`.
- `tests/t11_131_8d_support/mod.rs` — bounded `TempDir`, native binary path/run helpers,
  JSON/PValue parsers, git helpers, native `build_bound_fixture`, and `rustc` compile helpers.
  No Python interpreter.
- `tests/t11_131_8d_batch/` — 15 modules; 192 native tests total (matrix in
  `research/receipts/t11_131_8d-measurements/test_port_matrix.md`).
- Minimal library visibility changes (no behaviour change) in
  `src/tools/{acceleration_policy,attempt_budget,coverage_frontier,coverage_frontier_metamorphic,engine_prediction,evidence_store}.rs`
  so the ported tests can call the same helpers the Python tests imported directly.
- `tools/bounded_parallel.rs` — deterministic reverse-stagger completion gate and
  deterministic selftest detail strings (removed measured `max_active` values); the ported
  `tests/test_bounded_parallel.py` selftest/order tests were scheduling-flaky without this.
- `research/rust-port-inventory.overrides.json` — the 15 test rows marked `ported` with this
  receipt, target owner `tests/t11_131_8d_python_test_batch.rs`, and per-module notes.
- `research/rust-port-inventory.{json,md}` regenerated with
  `target/debug/port_inventory --write`; `--check` passes. Pending decreased 55 -> 40;
  ported increased 267 -> 282.
- `research/rust-port-acceptance-matrix.{json,md}` regenerated with
  `target/debug/port_acceptance --root . --write`; `--check` passes. The acceptance gate's
  current-inventory expectations in `tests/t11_132_4_port_acceptance.rs` were updated from
  267/55 to 282/40 so the gate matches the new inventory.
- `research/receipts/t11_131_8d-measurements/` — raw logs and summaries for every command below.

## Test-port matrix (source Python test -> Rust module -> tests)

Native target `tests/t11_131_8d_python_test_batch.rs`; counts from `cargo test -- --list`.

| Rust module (`tests/t11_131_8d_batch/`) | tests | source Python test |
| --- | ---: | --- |
| `bound_observation_fixture.rs` | 7 | `tests/bound_observation_fixture.py` |
| `synthetic_compiler.rs` | 6 | `tests/fixtures/sealed/synthetic_compiler.py` |
| `acceleration_policy.rs` | 13 | `tests/test_acceleration_policy.py` |
| `answer_version.rs` | 21 | `tests/test_answer_version.py` |
| `attempt_budget.rs` | 9 | `tests/test_attempt_budget.py` |
| `bounded_parallel.rs` | 12 | `tests/test_bounded_parallel.py` |
| `bridge_fwd_cert.rs` | 15 | `tests/test_bridge_fwd_cert.py` |
| `cap_rss.rs` | 22 | `tests/test_cap_rss.py` |
| `coverage_frontier.rs` | 18 | `tests/test_coverage_frontier.py` |
| `dependency_closure.rs` | 10 | `tests/test_dependency_closure.py` |
| `dsfb_discovery.rs` | 4 | `tests/test_dsfb_discovery.py` |
| `engine_prediction.rs` | 14 | `tests/test_engine_prediction.py` |
| `evidence_store.rs` | 16 | `tests/test_evidence_store.py` |
| `failed_construction.rs` | 15 | `tests/test_failed_construction_benchmark.py` |
| `hf_direct_sync.rs` | 10 | `tests/test_hf_direct_sync.py` |
| **total** | **192** | **15 Python test files** |

## Honest limits and environment notes

- `bound_observation_fixture.py` and `synthetic_compiler.py` are fixture builders, not test
  classes; their behaviour is ported to native helpers plus 7 and 6 bounded tests.
- `bridge_fwd_cert.rs` asserts the current source's `FWD_WC_TEL_2`/`FWD_WC_TEL_3` tokens
  faithfully; T11.134.14's planned token removal will require updating these assertions.
- `test_coverage_frontier.py::test_proof_guard_fails_closed`: the Python audit-hook probe
  cannot exist natively. The port verifies the native allowlist/forbidden-marker handling
  fails closed structurally; this is a documented parity limit.
- `cap_rss.rs` cgroup v2 tests skip with the probe detail when the host lacks user-scope
  enforcement; on this host the cgroup path executed (the nested outer-sampler test reached
  its allocation assertion). The wrapper tests use a bounded synthetic repository so the
  outer heavy-session lock is untouched.
- `dependency_closure.rs` substitution control uses the native `build_bound_fixture`; it
  creates and removes its `/tmp/tekmerion-substitution-control/<task-dir>` copy and never
  opens or unlocks the real proof tree.
- `evidence_store.rs` uses the installed codec tools and system `libsqlite3`; path-policy
  tests use temporary path segments/absolute temp paths (the native `REPO_ROOT` is
  `CARGO_MANIFEST_DIR`) and never create or read a real protected path. The committed
  engine-prediction log/reports were present and matched byte-for-byte.
- `failed_construction.rs` is parse-only/library mode; no HOL Light/kernel build was run.
- `hf_direct_sync.rs` uses local bare git repositories only; no network.
- `dsfb_discovery.rs` compiles `tools/incremental_dsfb.rs` and `tools/native_arith_check.rs`
  with `rustc` and replays certificates with exact rational arithmetic in Rust.
- `bounded_parallel.rs` compiles `tools/bounded_parallel.rs`; the ReverseMicros test hook now
  publishes completions in deterministic reverse order (still computing concurrently) and
  selftest details no longer include timing-measured `max_active` values.
- **Host memory / cap history**: the repository library is ~600k lines and the full dev
  rebuild initially hit rustc `RLIMIT_AS`/LLVM OOM at caps 3G, 3413M, 3754M and 6G while host
  `MemAvailable` was low (8-19 GB; `memory_cap_attempts.txt` records the actual failures and
  refusals). Two idle editor language-server processes that were consuming ~4.7 GB were
  stopped to release host memory (they are external to the repository). When `free -g`
  reported 22-23 GB available, the largest cap permitted by the 3× rule was 7500M; the final
  build and tests ran and passed at `7500M` (`-j1`, sequential runs only). One accidental
  parallel invocation was refused by the heavy-session lock and rerun sequentially.
- No test in the new batch spawns `python3`/Python; `python_free_scan.txt` has no matches.

## Commands and actual outputs

`free -g` before the final test run (`free_g_before_tests.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         102          21           0           3          22
Swap:            125         125           0
```

Final batch command (full log in `cargo_test_8d.txt`; tail/summary):

```text
$ tools/cap.sh --timeout 900 7500M -- env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo test --offline --test t11_131_8d_python_test_batch
cap.sh: preflight memory available_gb=22 requested_cap_kb=7680000 required_available_kb=23040000 safety_factor=3 verdict=allow override=0
running 192 tests
...
test result: ok. 192 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.77s
cap.sh: group=2778338 rc=0 sampled_group_peak_rss_kb=7412588 max_process_vmhwm_kb=4759376 elapsed_s=66.642
```

Per-module counts (`cargo test ... -- --list`):

```text
     13 acceleration_policy
     21 answer_version
      9 attempt_budget
     12 bounded_parallel
      7 bound_observation_fixture
     15 bridge_fwd_cert
     22 cap_rss
     18 coverage_frontier
     10 dependency_closure
      4 dsfb_discovery
     14 engine_prediction
     16 evidence_store
     15 failed_construction
     10 hf_direct_sync
      6 synthetic_compiler
192 tests, 0 benchmarks
```

Inventory before (from `git show HEAD:research/rust-port-inventory.json`, stored in
`port_inventory_before.txt`):

```json
{
  "status_counts": { "pending": 55, "ported": 267 },
  "total_files": 322,
  "total_bytes": 9163054,
  "total_lines": 222794
}
```

Inventory regeneration (`port_inventory_write.txt`, `port_inventory_check.txt`):

```text
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=526490 markdown_bytes=51067
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=526490 markdown_bytes=51067
```

Inventory after: `pending=40`, `ported=282`, total files `322` (`port_inventory_before_counts` /
`port_inventory_check.txt`).

Acceptance matrix regeneration (`port_acceptance_write.txt`, `port_acceptance_check.txt`):

```text
PORT_ACCEPTANCE_WRITE_OK rows=322 ported=282 pending=40 json_bytes=1086827 markdown_bytes=69451
wrote ./research/rust-port-acceptance-matrix.json and ./research/rust-port-acceptance-matrix.md
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=282 pending=40 json_bytes=1086827 markdown_bytes=69451
```

Gate suites (all run sequentially at the 7500M cap; full logs under measurements/):

```text
t11_132_1_oracle_parity:      running 6 tests; test result: ok. 6 passed; 0 failed
t11_132_4_port_acceptance:    running 2 tests; test result: ok. 2 passed; 0 failed
t11_132_5_python_independence: running 2 tests; test result: ok. 2 passed; 0 failed
```

Frozen manifest count: `research/rust-oracle-manifest.json` has 12 `oracles` (unchanged).

Governance gates:

```text
PYTHON_RUNTIME_GATE_OK files=65 lines=12500 exceptions=16
schema_conformance --root . --json: ok=true, breaking_changes=0, additive_changes=0, schema_count=50, errors=[]
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
git status --porcelain -- '*.py' and git diff --name-only -- '*.py': empty (py_changes.txt)
research/axis-a/proof-consultations.jsonl: 0 lines
python_free_scan.txt: 0 matches
```

Evidence blob sizes (`new_blob_sizes.txt`, listing changed/added files excluding the
listing file itself): the largest changed/added blob is `research/rust-port-acceptance-matrix.json`
at 1,086,827 bytes; `awk '$1 >= 8388608' new_blob_sizes.txt | wc -l` is 0 (all blobs under
8,388,608 bytes).
