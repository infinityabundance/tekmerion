# T11.131.7b — Native Rust ports of arithmetic/cache/benchmark/report tools

- **Task:** T11.131.7b. Second batch of `T11.131.7` native Rust ports: four
  self-contained tools ported with recorded parity fixtures and tests
  (`rate_stats`, `rate_confidence_report`, `failure_memory`,
  `incremental_dsfb_bench`); the remaining 16 named-batch files keep exact
  pending blockers in `research/rust-port-inventory.overrides.json`. No parity
  is claimed for pending files.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `7a2bbf69`. Changes remain in the working tree for orchestrator
  publication.
- **Language:** Rust only. No new `.py` file is added and no Python source is
  modified or deleted; the native binaries invoke no Python runtime. Fixtures
  under `tests/fixtures/t11_131_7b/` are plain JSON/CSV/text data (plus
  deterministic shell stubs for the benchmark harness) recorded from the Python
  prototypes before the port and contain no `.py`/`.pyc` files.
- **Measurement directory:** `research/receipts/t11_131_7b-measurements/`.
  Fixture tree: `files=129`, `total_bytes=1946322`, `max_bytes=664788`,
  `limit_bytes=8388608`, `over_limit=0`, `python_files=0`
  (`fixture_sizes_and_sha256.txt`).
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines;
  `git status --short -- TODO.md research/todo-* research/axis-a tools/*.py
  tools/bridge*.ml research/decisions` is empty
  (`baseline_and_protected_paths.txt`). No protected ledger, pinned
  baseline/threshold, decision, frozen sealed evidence, historical
  receipt/measurement, TODO file, proof/bridge source, Python file or answer
  text was touched.

## 1. Files added / changed

Native Rust modules under `src/tools/` (4 new):
`failure_memory.rs`, `incremental_dsfb_bench.rs`, `rate_confidence_report.rs`,
`rate_stats.rs`.

Native Rust binaries under `src/bin/` (4 new):
`failure_memory`, `incremental_dsfb_bench`, `rate_confidence_report`,
`rate_stats`.

Wiring and inventory fixed point:
- `src/tools/mod.rs` — module declarations.
- `src/tools/port_inventory.rs` — caller-scan excludes for the T11.131.7b
  receipt, measurements, test and fixture tree.
- `research/rust-port-inventory.overrides.json` — 4 files marked `ported` with
  this receipt and parity notes; 16 remaining named-batch files carry exact
  `pending` blockers.
- `research/rust-port-inventory.json` / `.md` regenerated with
  `port_inventory --write`; `port_inventory --check` is clean. Counts after
  regeneration: `pending=227`, `ported=95`; `T11.131.7 pending=105`,
  `T11.131.7 ported=16` (`inventory_status_counts.txt`).

Tests and recorded fixtures:
- `tests/t11_131_7b_report_benchmark_tools.rs` — 5 integration tests covering
  the four ported tools, byte-for-byte parity against Python-recorded fixtures,
  major modes and refusal/error paths, plus fixture hygiene. No Python is
  invoked; write-mode tests use temporary directories/copies only; no
  HOL/kernel/proof build, network or protected path is touched.
- `tests/fixtures/t11_131_7b/` — compact fixture roots and expected outputs
  recorded from the Python prototypes (129 files, 1,946,322 B; no `.py` files).

## 2. Ported modules and parity

| Python source | Native Rust owner | Parity / boundary |
|---|---|---|
| `tools/rate_stats.py` | `src/tools/rate_stats.rs` + `src/bin/rate_stats.rs` | Full Wilson score interval with exact AS241 normal quantile (`statistics.NormalDist.inv_cdf` transcription), fail-closed sequential stopping-rule validation/evaluation/checkpoint intervals and protocol validation; CLI commands `wilson`, `evaluate`, `checkpoint`, `validate-protocol` with compact/pretty sorted JSON and exit 2 refusal envelopes. All 22 recorded command/refusal cases match Python stdout/exit and empty stderr byte-for-byte (`tests/t11_131_7b_report_benchmark_tools.rs`). Invalid-input, plan-policy, observation reorder/extension/continued-after-stop and protocol refusals are covered. |
| `tools/rate_confidence_report.py` | `src/tools/rate_confidence_report.rs` + `src/bin/rate_confidence_report.rs`, using native `rate_stats` | All 28 rates, sources, `not_converted` entries, JSON/Markdown rendering, `--write`/`--check`, mismatch and missing-input refusal paths are native. Committed `--check` passes (`rates=28 not_converted=9`); default stdout is byte-identical to Python; on a temporary fixture-root copy `--write` reproduces both committed outputs byte-for-byte (JSON SHA-256 `46a58db1f2f666ef547d8c8be9ac09d0416b887897477f44a9a0b55ab7ed4905`, Markdown SHA-256 `b8d70f1f7a94f2ae343c3bccc57419c7440d2bde861c2301eb11ace74aab2844`); tamper/check mismatch exits 1 and missing inputs exit 1. |
| `tools/failure_memory.py` | `src/tools/failure_memory.rs` + `src/bin/failure_memory.rs`, using native `failure_store` | Protected-reserve target ids, sealed-clean prohibited terms, linear-certificate obstruction-class parsing, byte/word leakage filter, deterministic export/prompt/query/check and post-export fail-closed scan are native. Committed `check`, `query --kind semantic_gap` and `prompt --task cmadd` match Python stdout byte-for-byte; synthetic fixture root export/prompt/query match recorded Python stdout byte-for-byte (7,686 B export, 1,763 B prompt, 2,797 B query) with drop-in-full filtering (`dropped_records=4`, reasons `prohibited-term:2`, `protected-target-hint:2`); write/check/tamper and missing-store refusal paths covered. No Python store module is read at runtime. |
| `tools/incremental_dsfb_bench.py` | `src/tools/incremental_dsfb_bench.rs` + `src/bin/incremental_dsfb_bench.rs` | Bounded temporary `rustc` compile/run harness over the three committed incremental systems, with the same report document, field order, `peak_rss_kb` parsing, errors and refusals. Structural parity is byte-identical under a deterministic stub `rustc`/tool fixture (`expected_report.json`, 7,662 B; report SHA-256 matches); tests run no real benchmark and no real compile. Missing `rustc` exits 1 and bad CLI args exit 2. Real timing/VmHWM fields remain host-dependent exactly as in the Python harness. |

Shared boundary: all paths remain argument/root-confined; tests operate on
temporary fixture copies; no sealed evidence, real spend/void, proof build,
network or protected path is touched. No Python runtime dependency is added.

## 3. Remaining named-batch files and exact blockers

The following 16 named-batch `T11.131.7` files remain `pending` with exact
blockers in `research/rust-port-inventory.overrides.json`; no parity is claimed:

- Arithmetic/reference: `tools/modular_arith.py` (2,782 lines, no port started;
  next: native integer/rational primitives plus per-subcommand fixtures);
  `tools/product_lattice.py` (1,957-line recogniser; only the deterministic
  fixture generator is ported; next: decode/recognise fixtures);
  `tools/instruction_sim_cache.py` (2,013 lines; next: native decoder/effect
  fixtures over committed `.o` fixtures); `tools/lemma_cache.py` (1,580 lines;
  next: identity/recheck graph fixtures); `tools/engine_prediction.py` (1,508
  lines; next: log validation/append/report fixtures);
  `tools/concrete_counterexample.py` (1,399 lines; next: emulator and refusal
  fixtures); `tools/linear_bound_cert.py` (1,635 lines; next: rational
  simplex/Farkas plus certificate/golden fixtures); `tools/math_state_snapshot.py`
  (2,634 lines; next: snapshot/fence fixtures).
- Benchmark harnesses: `tools/tiered_exact_arith_bench.py` (572 lines),
  `tools/sparse_linear_bench.py` (451 lines) and
  `tools/bounded_parallel_bench.py` (539 lines) compile `tools/*.rs` with
  `rustc` and record nondeterministic timings/VmHWM; next step is bounded
  harness ports with deterministic stub compile/run fixtures and structural
  parity, analogous to the ported `incremental_dsfb_bench`.
- Policy/report/ledger: `tools/acceleration_policy.py` (1,080 lines; its
  `firing-control` depends on unported `instruction_sim_cache`/`lemma_cache`;
  next: port validator/checkers plus native cache dependencies);
  `tools/attempt_budget.py` (1,277 lines; next: protocol/ledger/table
  fixtures); `tools/current_evidence.py` (1,520 lines; the evidence-bound
  subset exists natively in `src/tools/current_evidence.rs`; next: native CLI
  audit/evidence-bundle loaders and 76-case self-test);
  `tools/pending_repair_ledger.py` (1,871 lines; depends on the pending native
  `answer_self_containment` scanner surface; next: ledger/origin/strategy
  fixtures); `tools/sealed_report.py` (1,137 lines; next: CSV/census/plan
  validation and byte-identical committed report fixtures).

## 4. Actual commands and outputs

### Memory and build

`free -g` before builds/runs (`free_g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          55          59           0          10          69
Swap:            125         110          14
```

Build (`cargo_build_bins.txt`; 69 G available satisfies the 3× rule for the
16 G cap):

```
$ tools/cap.sh --timeout 900 16G -- env CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --bin rate_stats --bin failure_memory --bin rate_confidence_report --bin incremental_dsfb_bench --bin port_inventory
    Finished `dev` profile [unoptimized] target(s) in 0.01s
cap.sh: group=2639056 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
rc=0
```

### Inventory

`port_inventory_write_check.txt`:

```
$ target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=409369 markdown_bytes=51015
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
rc=0
$ target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=409369 markdown_bytes=51015
rc=0
```

`inventory_status_counts.txt`: `status_counts {'pending': 227, 'ported': 95}`,
`T11_131_7_status {'pending': 105, 'ported': 16}`, `total_files 322`.

### Tests

New focused tests (`cargo_test_new.txt`), under the 8 G cap with low-memory
test profile settings:

```
running 5 tests
test fixtures_are_compact_and_contain_no_python ... ok
test rate_stats_cli_parity_and_refusals ... ok
test failure_memory_committed_and_synthetic_parity ... ok
test incremental_dsfb_bench_structural_parity_and_refusals ... ok
test rate_confidence_report_parity_write_and_refusals ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s
```

Existing relevant tests (`cargo_test_existing_relevant.txt`):
`t11_131_0_1_inventory_foundation` 1 passed, `t11_131_7a_arithmetic_experiment_tools`
9 passed, and the new `t11_131_7b_report_benchmark_tools` 5 passed
(`test result: ok` on all three binaries; cap rc=0).

### Parity demos

`parity_demos.txt` records actual native-binary commands, outputs, exit codes
and SHA-256 digests on read-only fixtures and temporary fixture copies. Selected
outputs:

- `rate_stats wilson 91 100` rc=0, 257 B stdout, SHA-256
  `a6605f10b933847e37063152441eaaf2341f97b2b44d97baa6cb48ebdf7f49f9`;
  `wilson 0 0` rc=0 190 B; `evaluate` stop-success rc=0 901 B; continued-after-stop
  refusal rc=2 160 B (`continued-after-stop`); `validate-protocol` rc=0 403 B;
  bad protocol rc=2 135 B.
- `failure_memory check` rc=0, 145 B, SHA-256
  `36e026d04c12b9c20744d3782de15fa8de2beb21cfb652f0843b00bbf7b2f082`;
  `query --kind semantic_gap` rc=0 4,954 B; `prompt --task cmadd` rc=0 3,142 B;
  synthetic `export` rc=0 7,686 B SHA-256
  `12a7eb85ff3bc7839e0f4d32ac00179bc6dd2cd49b6c3f1c0464a0c8688c1245`;
  synthetic write/check rc=0, tampered check rc=1.
- `rate_confidence_report --check` rc=0 (`check=ok rates=28 not_converted=9`);
  default rc=0; fixture-root `--write` rc=0 with written JSON/MD SHA-256
  matching the recorded fixtures.
- `incremental_dsfb_bench` with deterministic stub `rustc`/tool fixture rc=0,
  7,662 B report matching expected SHA-256; missing `rustc` rc=1
  (`rustc not available`).

### Fixtures, protected paths and git

`fixture_sizes_and_sha256.txt`: `files=129`, `total_bytes=1946322`,
`max_bytes=664788`, `limit_bytes=8388608`, `over_limit=0`, `python_files=0`.

`baseline_and_protected_paths.txt`: `proof-consultations.jsonl` 0 lines; zero
`.py`/`.pyc` files under the fixture tree; no staged/working changes to
protected TODO/axis-a/sealed/decisions paths, Python sources or
`tools/bridge*.ml`.

`git_diff_stat.txt` records the actual `git diff --stat` output for tracked
modifications (new source/test/fixture/receipt files are shown in
`baseline_and_protected_paths.txt`).

`python_receipt_lint.txt` records `python3 tools/receipt_lint.py` output and
exit code (run after this receipt was written).
