# T11.131.7a — Native Rust ports of the first arithmetic/proof/experiment tool batch

- **Task:** T11.131.7a. First batch of remaining `T11.131.7` Python tools ported
  natively to Rust: 11 files ported and 20 named-batch files left `pending` with
  exact blockers in `research/rust-port-inventory.overrides.json`. No parity is
  claimed for the 20 pending files.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `587469fd`. Changes remain in the working tree for orchestrator
  publication.
- **Language:** Rust only. No new `.py` file is added to the repository and no
  Python source is modified or deleted; the native binaries/modules invoke no
  Python runtime. Fixtures under `tests/fixtures/t11_131_7a/` are plain data
  recorded from the Python prototypes before the port and contain no `.py` or
  `.pyc` files.
- **Measurement directory:** `research/receipts/t11_131_7a-measurements/`.
  Fixture tree: 172 files, 78,911 B total, largest blob 20,162 B; every blob is
  below the 8,388,608 B limit (`fixture_sizes_and_sha256.txt`,
  `over_limit=0`).
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines;
  no protected ledger, pinned baseline/threshold, decision, frozen sealed
  evidence, historical receipt/measurement, TODO file, proof/bridge source,
  Python source or answer text was modified (`baseline_and_protected_paths.txt`).

## 1. Files added / changed

Native Rust modules under `src/tools/` (13 new):
`calculus_metrics_util.rs`, `carry_mask_replay.rs`, `conservation_digests.rs`,
`go_addmulvvw_dims_check.rs`, `go_addmulvvw_freeze_gate.rs`, `hand_choices.rs`,
`mont_calculus_metrics.rs`, `n25519_reduce_replay.rs`, `ordered_json.rs`,
`product_lattice_fixtures.rs`, `proof_dag_build.rs`,
`scalar_calculus_metrics.rs`, `session_budget.rs`.

Native Rust binaries under `src/bin/` (11):
`carry_mask_replay`, `conservation_digests`, `go_addmulvvw_dims_check`,
`go_addmulvvw_freeze_gate`, `hand_choices`, `mont_calculus_metrics`,
`n25519_reduce_replay`, `product_lattice_fixtures`, `proof_dag_build`,
`scalar_calculus_metrics`, `session_budget`.

Wiring and inventory fixed point:
- `src/tools/mod.rs` — module declarations.
- `src/tools/port_inventory.rs` — caller-scan excludes for the T11.131.7a
  receipt, measurements, test and fixture tree.

Tests and recorded fixtures:
- `tests/t11_131_7a_arithmetic_experiment_tools.rs` — 9 integration tests
  covering all 11 ported tools, byte-for-byte parity against Python-recorded
  fixtures, and refusal/error paths. No Python is invoked; write-mode tests use
  temporary copies only; no HOL/kernel/proof, network or protected path is
  touched.
- `tests/fixtures/t11_131_7a/` — compact fixture roots and expected outputs
  recorded from the Python prototypes (172 files, 78,911 B; no `.py` files).

Inventory:
- `research/rust-port-inventory.overrides.json` — 11 files marked `ported`
  with this receipt and parity notes; 20 remaining named-batch files carry
  exact `pending` blockers.
- `research/rust-port-inventory.json` and `research/rust-port-inventory.md`
  regenerated with `port_inventory --write`; `port_inventory --check` is clean.
  Counts after regeneration: `ported=91`, `pending=231`,
  `T11.131.7 pending=109`, `T11.131.7 ported=12` (one earlier T11.131.6b port
  plus these 11; `inventory_status_counts.txt`).

## 2. Ported modules and parity

| Python source | Native Rust owner | Parity / boundary |
|---|---|---|
| `tools/carry_mask_replay.py` | `src/tools/carry_mask_replay.rs` + `src/bin/carry_mask_replay.rs` | Wrapped identity replayed over exhaustive B=2..16 and 200,000 deterministic 64-bit cases; recorded stdout/exit parity (`checked=200270 mismatches=0`, first truncated-form counterexample B=2 d=0 c=1). The native sampler is deterministic SplitMix64, not Python MT19937; the identity holds for every sampled case and the emitted summary is identical. Explicitly a fast replay, not the kernel proof. |
| `tools/n25519_reduce_replay.py` | `src/tools/n25519_reduce_replay.rs` + `src/bin/n25519_reduce_replay.rs` | Native 64-bit limb simulation of `reduce0`/`reduce`/`fold`, 256×256+256 product and mod `n_25519`; recorded 200005-case `OK` stdout/exit parity and boundary unit test. Deterministic native sampler; no proof file read. |
| `tools/proof_dag_build.py` | `src/tools/proof_dag_build.rs` + `src/bin/proof_dag_build.rs` | `human` and `gen` drivers byte-identical to recorded Python outputs (564 B and 601 B, SHA-256 recorded in `parity_demos.txt`); already-instrumented, missing-theorem and bad-usage refusals exit 1. Usage refusal keeps exit code/last-line meaning with a native `proof_dag_build:` prefix; fixture tests assert the prefix/exit. `TEKMERION_REPO_ROOT` supports temp roots. |
| `tools/go_addmulvvw_freeze_gate.py` | `src/tools/go_addmulvvw_freeze_gate.rs` + `src/bin/go_addmulvvw_freeze_gate.rs` | Argument parsing, statement path resolution, runner invocation and pass/fail/missing stdout/stderr/exit parity using a fixture runner stub. Native usage text replaces argparse wording while keeping exit 2 and the required `--statement` diagnostic. No Python runtime. |
| `tools/conservation_digests.py` | `src/tools/conservation_digests.rs` + `src/bin/conservation_digests.rs` | ANSI stripping, canonical whitespace, theorem-list/report parsing, ordered JSON generation (byte-identical expected JSON), `--check` OK, DRIFT, missing-log and missing-lemma refusal paths match recorded fixtures. |
| `tools/scalar_calculus_metrics.py` | `src/tools/scalar_calculus_metrics.rs` + `src/tools/calculus_metrics_util.rs` + `src/bin/scalar_calculus_metrics.rs` | Git-tree reads, public declaration/import/primitive-call counting, sorted JSON stdout and `--out` bytes match recorded Python outputs; bad-ref refusal stderr/exit match. |
| `tools/mont_calculus_metrics.py` | `src/tools/mont_calculus_metrics.rs` + `src/tools/calculus_metrics_util.rs` + `src/bin/mont_calculus_metrics.rs` | Same metrics surface plus OCaml bridge prefixed-definition counts and shared-suffix intersection; recorded JSON stdout, `--out` bytes and bad-ref parity. |
| `tools/session_budget.py` | `src/tools/session_budget.rs` + `src/bin/session_budget.rs` | JSONL/TSV/key=value ledger parsing, exact decimal sum and half-up 3-decimal quantization, receipt marker update/check (absent/markers/mismatch/duplicate) and ledger refusals match recorded stdout/stderr/exit and file bytes. Malformed JSON reports the same `session_budget: line N: invalid JSON:` prefix and exit 2; the decoder detail is the native parser message rather than Python's JSONDecodeError text. |
| `tools/go_addmulvvw_dims_check.py` | `src/tools/go_addmulvvw_dims_check.rs` + `src/bin/go_addmulvvw_dims_check.rs` | Native integer-expression evaluator and pattern scanners reproduce the corrected-revision report, historical refusal and all four bytes/limbs mutation refusals byte-for-byte (stdout SHA-256 in parity demos). |
| `tools/hand_choices.py` | `src/tools/hand_choices.rs` + `src/tools/ordered_json.rs` + `src/bin/hand_choices.rs` | Legacy and classified totals, hand-authored-text validation, manual-switch/text accounting, insertion-order-preserving recompute JSON rewrite and refusal paths match recorded stdout/stderr/exit and file bytes. Malformed construction-record JSON is reported per record and fails closed; the decoder detail is the native parser message rather than Python's JSONDecodeError text. |
| `tools/product_lattice_fixtures.py` | `src/tools/product_lattice_fixtures.rs` + `src/bin/product_lattice_fixtures.rs` | All 23 ARM64/x86_64 fixtures generated byte-for-byte (SHA-256 manifest matches the committed files); `--check`, `--write` and stale-file reporting match recorded outputs. |

Shared boundary: all paths remain argument/root-confined; tests operate on
temporary fixture copies; no sealed evidence, real spend/void, proof build,
network or protected path is touched.

## 3. Remaining named-batch files and exact blockers

The following 20 named-batch `T11.131.7` files remain `pending` with exact
blockers in `research/rust-port-inventory.overrides.json`; no parity is claimed:

- Arithmetic/reference: `tools/modular_arith.py` (2,782 lines, no port
  started); `tools/product_lattice.py` (1,957-line recogniser; only fixture
  generator ported); `tools/instruction_sim_cache.py` (2,013 lines);
  `tools/lemma_cache.py` (1,580 lines); `tools/engine_prediction.py` (1,508
  lines); `tools/concrete_counterexample.py` (1,399 lines);
  `tools/linear_bound_cert.py` (1,635 lines); `tools/math_state_snapshot.py`
  (2,634 lines).
- Benchmark harnesses that compile `tools/*.rs` with `rustc` and record
  nondeterministic timings/VmHWM: `tools/tiered_exact_arith_bench.py` (572),
  `tools/sparse_linear_bench.py` (451),
  `tools/incremental_dsfb_bench.py` (286),
  `tools/bounded_parallel_bench.py` (539); bounded harness port and structural
  parity remain pending.
- Policy/report/ledger: `tools/acceleration_policy.py` (1,080),
  `tools/attempt_budget.py` (1,277), `tools/rate_stats.py` (979),
  `tools/rate_confidence_report.py` (932, depends on `rate_stats`),
  `tools/failure_memory.py` (835), `tools/current_evidence.py` (1,520; only the
  evidence-bound subset exists in `src/tools/current_evidence.rs`),
  `tools/pending_repair_ledger.py` (1,871), `tools/sealed_report.py` (1,137).

Next step: port the four `rustc`-driven benchmark harnesses with bounded
temporary compile/run fixtures and structural parity, then
`rate_stats.py`/`rate_confidence_report.py` as the smallest self-contained
report pair; the large recogniser/cache/snapshot tools follow with dedicated
fixtures.

## 4. Actual commands and outputs

### Memory and build

`free -g` before builds/runs (`free_g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          58          58           0          10          67
Swap:            125         106          19
```

Build (`cargo_build_bins.txt`; 67 G available satisfies the 3× rule for the
8 G cap):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo build --offline --bins
    Finished `dev` profile [unoptimized] target(s) in 8.86s
cap.sh: group=2293012 rc=0 sampled_group_peak_rss_kb=5145364 max_process_vmhwm_kb=2480868 elapsed_s=8.914
```

### Inventory

`port_inventory_write_check.txt`:

```
$ target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=406858 markdown_bytes=51018
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
rc=0
$ target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=406858 markdown_bytes=51018
rc=0
```

`inventory_status_counts.txt`: `counts {'pending': 231, 'ported': 91}`,
`t11_131_7_pending 109`, `t11_131_7_ported 12`.

### Tests

New focused tests (`cargo_test_new.txt`), under the 8 G cap with low-memory
test profile settings:

```
running 9 tests
test carry_mask_and_n25519_replay_parity ... ok
test conservation_digests_parity_and_refusals ... ok
test hand_choices_parity_recompute_and_refusals ... ok
test go_addmulvvw_dims_check_parity_and_refusals ... ok
test product_lattice_fixtures_parity_and_staleness ... ok
test go_addmulvvw_freeze_gate_parity_and_refusals ... ok
test session_budget_parity_updates_and_refusals ... ok
test calculus_metrics_parity_and_refusals ... ok
test proof_dag_build_parity_and_refusals ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.00s
```

Existing relevant tests (`cargo_test_existing_relevant.txt`): 1 inventory
foundation test, 20 corpus/sealed tests and 5 remaining-tool tests passed
(`test result: ok` on all three binaries; cap rc=0).

Library unit tests: `cargo_test_lib.txt` skips the two pre-existing failing
modules and records `test result: ok. 1296 passed; 0 failed; 0 ignored; 0
measured; 8 filtered out`. The unfiltered run
(`cargo_test_lib_full_preexisting_failures.txt`) records 1,298 passed and 6
failed: five pre-existing `tools::config::tests` assertions about
`TEKMERION_REPO_ROOT`/`ENV_VARS` and one pre-existing
`tools::research_dashboard::tests::extracts_reference_shorthand`; neither
`src/tools/config.rs` nor `src/tools/research_dashboard.rs` is modified by this
task.

### Parity demos

`parity_demos.txt` records actual native-binary outputs, exit codes and
SHA-256 digests on read-only fixtures and temporary fixture copies:
`carry_mask_replay` rc 0; `n25519_reduce_replay` rc 0; `go_addmulvvw_dims_check`
rc 0 with stdout SHA-256 `fa89583f…`; `proof_dag_build` human/gen rc 0 with
driver hashes `5815d332…` / `16fa69e4…`; freeze gate pass/fail rc 0/1;
conservation write/check/drift rc 0/0/1 with JSON SHA-256 `b8bd0c10…`;
scalar/mont metrics rc 0 with stdout hashes `da21455d…` / `d852576e…`;
session budget ledgers/update/check rc 0; hand choices totals/recompute rc 0
with recomputed file SHA-256 `fa673b8b…` and bad-record refusal rc 1; product
lattice fixtures check/write rc 0 with 23 files and manifest SHA-256
`31bbe57e…`.

### Fixtures, protected paths and git

`fixture_sizes_and_sha256.txt`: `files=172`, `total_bytes=78911`,
`max_bytes=20162`, `limit_bytes=8388608`, `over_limit=0`.

`baseline_and_protected_paths.txt`: `proof-consultations.jsonl` 0 lines; zero
`.py`/`.pyc` files under the fixture tree; no changes to protected
TODO/axis-a/sealed/decisions paths or `tools/*.py` / `tools/bridge*.ml`.

`git_diff_stat.txt` records the actual `git diff --stat` output for tracked
modifications (new source/test/fixture/receipt files are listed in
`baseline_and_protected_paths.txt`).

`python_receipt_lint.txt` records `python3 tools/receipt_lint.py` output and
exit code (run after this receipt was written).
