# T11.131.6b — Native Rust ports of the remaining sealed-selector, manifest, status and refusal tools

- **Task:** T11.131.6b (second batch of T11.131.6). Native Rust ports of 12
  remaining T11.131.6 Python files plus the `research/experiments/xcii678/classify_reserve.py`
  dependency (T11.131.7 phase). 27 T11.131.6 files remain `pending` with exact
  blockers recorded in `research/rust-port-inventory.overrides.json`.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `42220b7b`. Changes remain in the working tree for orchestrator
  publication.
- **Language:** Rust only. No new `.py` file is added to the repository
  (`PY_FILES=[]` in the fixture listing), no Python source is modified or
  deleted, and the native binaries/modules do not invoke a Python runtime.
  `frozen_artifact` invokes the system `xz` utility for XZ compression and
  decompression; this is a system compression tool, not a Python dependency.
  Fixtures under `tests/fixtures/t11_131_6b/` are plain data files recorded
  from the Python prototypes before the port.
- **Measurement directory:** `research/receipts/t11_131_6b-measurements/`.
  Largest fixture blob is `126,385` B (`expected_status.json`); total fixture
  size is `588,394` B across 300 files. Every committed blob is below 8 MiB
  (8,388,608 B), verified in `fixture_sizes_and_sha256.txt`.
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines;
  no protected ledger, pinned baseline/threshold, decision, frozen sealed
  evidence, `.ots` anchor, historical receipt, generated `research/axis-a/*`,
  TODO file, proof/bridge source, Python source or answer text was modified
  (`baseline_and_protected_paths.txt`).

## 1. Files added / changed

Native Rust modules under `src/tools/` (13 new, 2 extended, 1 wiring):
- New: `sealed_query_extract.rs`, `sealed_manifest_build.rs`,
  `sealed_engine_freeze.rs`, `classify_reserve.rs`, `bigint_util.rs`,
  `reserve_scope.rs`, `select_sealed_targets.rs`, `classify_sealed_targets.rs`,
  `sealed_population3_select.rs`, `sealed_reserve3_select.rs`,
  `sealed_refusal_census.rs`, `frozen_artifact.rs`.
- Extended: `sealed_spend_gate.rs` (full CLI plus native attempt-budget
  validation replacing the previous explicit refusal),
  `self_containment_status.rs` (full 279-row status report derivation,
  JSON/Markdown renderers and CLI, while retaining the existing strict gate).
- Wiring: `mod.rs`.
- Inventory fixed point: `port_inventory.rs` caller-scan excludes for this
  receipt, measurements, tests and fixtures.

Native Rust binaries under `src/bin/` (13): `extract_sealed_queries`,
`make_sealed_manifest`, `freeze_sealed_engine`, `xcii678_classify_reserve`,
`reserve_scope`, `select_sealed_targets`, `classify_sealed_targets`,
`sealed_population3_select_population3`,
`sealed_reserve3_select_reserve3`, `sealed_spend_gate`, `frozen_artifact`,
`sealed_refusal_census`, `self_containment_status`.

Tests and recorded fixtures:
- `tests/t11_131_6b_mutation_sealed_tools.rs` — 13 integration tests covering
  all ported tools, byte-for-byte parity against Python-recorded fixtures on
  temporary copies of compact roots, and refusal/error paths. No Python is
  invoked; no real sealed spend/void/mutation/network/proof action is
  performed.
- `tests/fixtures/t11_131_6b/` — compact fixture roots and expected outputs
  recorded from the Python prototypes (300 files, 588,394 B; no `.py` files).

Inventory:
- `research/rust-port-inventory.overrides.json` — 13 ported entries (12
  T11.131.6 files plus `research/experiments/xcii678/classify_reserve.py`) and
  exact blocker entries for the 27 remaining T11.131.6 pending files.
- `research/rust-port-inventory.json` and `research/rust-port-inventory.md`
  regenerated with `port_inventory --write`; `port_inventory --check` is clean.

## 2. Ported modules and parity

| Python source | Native Rust owner | Parity / boundary |
|---|---|---|
| `tools/extract_sealed_queries.py` | `src/tools/sealed_query_extract.rs` + bin | Default and `--query-from-problems` JSON, extracted queries and stdout match recorded Python fixtures; `s2n-bignum-bench` tree is never consulted; bad-arg exit 2. |
| `tools/make_sealed_manifest.py` | `src/tools/sealed_manifest_build.rs` + bin | Harness manifest JSON and stdout match Python bytes; tampered object digest refuses with exit 2 and writes nothing. |
| `tools/freeze_sealed_engine.py` | `src/tools/sealed_engine_freeze.rs` + bin | Frozen JSON/stdout match Python fixture (Cargo.lock closure, sorted kernel scripts, HOL globs, toolchain via fixed fixture PATH/ocamlc); missing-engine refuses exit 1. |
| `research/experiments/xcii678/classify_reserve.py` | `src/tools/classify_reserve.rs` + bin | 10-class fixture JSON/stdout match Python bytes; proof-path open guard refuses paths under proof trees/`.ml`; streaming `.bench/problems.json` reader avoids materialising the 43.8 MB dataset. |
| `tools/reserve_scope.py` | `src/tools/reserve_scope.rs` + bin | v1 class/rows/summary and v4 class/rows/summary stdout/exit codes match Python fixtures; invalid-witness and bad-schema refusal paths tested. |
| `tools/select_sealed_targets.py` | `src/tools/select_sealed_targets.rs` + bin | Frozen-epoch generation, `--live-touched`, exclusions/`--allow-partial`, `--recheck` (ignored live-receipt contamination) and quota-failure outputs match Python fixtures. |
| `tools/classify_sealed_targets.py` | `src/tools/classify_sealed_targets.rs` + bin | Native disassembly parser/features/loop bounds/origins/strata/rationale; S1–S4 fixture JSON/stdout match Python; frozen-prefix and missing-disassembler refusals tested. |
| `research/sealed/population3/select_population3.py` | `src/tools/sealed_population3_select.rs` + bin | Reuses native `select_sealed_targets` helpers; 6-op seeding/quota fill, relaxation metadata and `--dry-run` output match Python fixture. |
| `research/sealed/reserve3/select_reserve3.py` | `src/tools/sealed_reserve3_select.rs` + bin | Witness-gated selection, `--write-targets`/`--hash-specs` and empty-selection exit 3 refusal match Python fixtures (scope module digest payload stored as `.py.dat`, never executed). |
| `tools/sealed_spend_gate.py` | `src/tools/sealed_spend_gate.rs` + bin | Full plan-only gate CLI and native attempt-budget validation; fixture gate OK, missing/unlimited budget refusal, route mismatch and answer-written refusal outputs match Python; usage exit 2 paths tested. |
| `tools/frozen_artifact.py` | `src/tools/frozen_artifact.rs` + bin | verify/list/restore and missing-artifact outputs match Python-recorded fixture store bytes; store writes round-trip and verify; `--self-test` passes. Compression uses system `xz -9` and XZ container bytes differ from Python liblzma (120 vs 128 B for self-test data), so store-mode parity is structural plus round-trip/restore byte equality rather than compressed-size equality. |
| `tools/sealed_refusal_census.py` | `src/tools/sealed_refusal_census.rs` + bin | Stage classifier/route reasons/ranked Markdown/ordered JSON match Python fixture using a fake `cap.sh`/compiler dispatcher; digest-mismatch and missing-manifest refusals exit 2 and write nothing. |
| `tools/self_containment_status.py` | `src/tools/self_containment_status.rs` + bin | 279-row fixture summary/`--write`/`--check` JSON/Markdown/stdout match Python bytes; drift exit 1 and missing-allowlist exit 2 tested. Existing strict gate retained unchanged. |

Shared boundary: all paths remain repository-confined or fixture-root
confined; no sealed evidence, real spend/void, mutation campaign, network or
Python runtime is invoked. Write-mode tests operate on temporary fixture
copies only.

## 3. Pending T11.131.6 files and exact blockers

The following 27 T11.131.6 files remain `pending` in the inventory with exact
blockers recorded in `research/rust-port-inventory.overrides.json`; no parity
is claimed for them:

- Sealed execution/assurance: `tools/sealed_bench.py`,
  `tools/sealed_clean_batch.py`, `tools/sealed_clean_capture.py`,
  `tools/sealed_clean_fork_selftest.py`, `tools/sealed_clean_image.py`,
  `tools/sealed_clean_parallel_selftest.py`, `tools/sealed_perf_gate.py`,
  `tools/sealed_preflight.py`, `tools/profile_sealed_check.py`,
  `tools/self_containment_replay.py`.
- Mutation/red-team/reserve: `tools/mutation_harness.py`,
  `tools/sampled_mutation.py`, `tools/redteam_corpus.py`,
  `tools/redteam_pipeline.py`, `tools/reserve_populations.py`,
  `tools/reserve_v4_metadata.py`, `tools/attempt_ledger.py`,
  `tools/clean_provenance_status.py`, `tools/variant_manifest.py`,
  `tools/variant_target_manifest.py`, `tools/template_provenance.py`.
- Dev-corpus generators: `tools/dev_corpus_cmul.py`,
  `tools/dev_corpus_cmul_real.py`, `tools/dev_corpus_mod.py` (4346 lines),
  `tools/dev_corpus_mont.py` (partial: instruction builder/layout exist, CLI
  unported), `tools/dev_corpus_tomont.py`, `tools/dev_corpus_tomont_real.py`.

Next step: port `attempt_ledger.py` and `reserve_v4_metadata.py` (both extend
native primitives already present), then the bounded mutation/red-team tools
with capped deterministic fixtures, and finally the large dev-corpus
assembler/selfcheck generators and sealed-clean/HOL-dependent tooling.

## 4. Actual commands and outputs

### Memory and build

`free -g` before builds/runs (`free_g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          55          60           0          10          69
Swap:            125         104          21
```

Build (`cargo_build_bins.txt`; `free -g` available memory 69 G satisfies the
3× rule for the 8 G cap; an initial 4 G test compile was aborted by the cap
during rustc and the 8 G cap was used):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo build --offline --bins
[earlier compiler warnings omitted; full output in cargo_build_bins.txt]
    Finished `dev` profile [unoptimized] target(s) in 0.01s
cap.sh: group=1539683 rc=0 sampled_group_peak_rss_kb=29516 max_process_vmhwm_kb=29516 elapsed_s=1.655
build_rc=0
```

### Inventory

`port_inventory_write.txt` / `port_inventory_check.txt`:

```
$ target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=398159 markdown_bytes=51032
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
rc=0
$ target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=398159 markdown_bytes=51032
rc=0
```

Inventory status counts after write: `pending=247`, `ported=75`; T11.131.6
pending remaining = 27.

### Tests

New focused tests (`cargo_test_new.txt`), run under the 8 G cap with
`CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0`:

```
running 13 tests
test make_sealed_manifest_parity_and_refusal ... ok
test extract_sealed_queries_default_and_problems_parity ... ok
test classify_reserve_parity_and_proof_guard ... ok
test reserve_scope_v1_v4_parity_and_refusals ... ok
test select_sealed_targets_parity_and_recheck ... ok
test select_population3_parity_dry_run_and_manifest ... ok
test select_reserve3_witness_gate_parity_and_empty_refusal ... ok
test freeze_sealed_engine_parity_and_missing_engine_refusal ... ok
test frozen_artifact_verify_list_restore_and_store_parity ... ok
test sealed_spend_gate_plan_gate_and_attempt_budget_parity ... ok
test self_containment_status_summary_write_check_and_refusal ... ok
test sealed_refusal_census_stage_classification_parity_and_refusal ... ok
test classify_sealed_targets_parity_and_refusals ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s

cap.sh: group=1542889 rc=0 sampled_group_peak_rss_kb=29660 max_process_vmhwm_kb=30372 elapsed_s=0.287
rc=0
```

Existing relevant tests (`cargo_test_existing_relevant.txt`):

```
running 8 tests
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s
running 20 tests
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.20s
cap.sh: group=1539944 rc=0 sampled_group_peak_rss_kb=196160 max_process_vmhwm_kb=138784 elapsed_s=1.626
rc=0
```

### Parity demos

`parity_demos.txt` records actual native-binary invocations on temporary
fixture copies with exit codes and SHA-256 digests, including:
`extract_sealed_queries` (rc 0, queries.json `9f0126de…`),
`make_sealed_manifest` (rc 0, manifest `4c5e31ab…`),
`freeze_sealed_engine` (rc 0, frozen.json `547d543d…`),
`xcii678_classify_reserve` (rc 0, classification `d8a9c9df…`),
`reserve_scope` v1/v4 (rc 0),
`select_sealed_targets` generation/recheck (rc 0),
`classify_sealed_targets` (rc 0, strata `169d6597…`),
`sealed_population3_select_population3` (rc 0, targets `825d46af…`),
`sealed_reserve3_select_reserve3` (rc 0, targets `c2225408…`),
`sealed_spend_gate` budget OK (rc 0) and missing-budget refusal (rc 1),
`frozen_artifact` verify/list/restore (rc 0, restored `48421e78…`) and
`--self-test` (rc 0),
`sealed_refusal_census` (rc 0, JSON `9ff6a961…`, MD `961a9843…`),
`self_containment_status` summary/write/check (rc 0, JSON `70812815…`,
MD `b6d1fa81…`).

### Git and receipt lint

`git_diff_stat.txt` (tracked files; new untracked source/fixture files are
listed in `baseline_and_protected_paths.txt`):

```
 research/rust-port-inventory.json           | 169 +++----
 research/rust-port-inventory.md             |  32 +-
 research/rust-port-inventory.overrides.json | 159 ++++++-
 src/tools/mod.rs                            |  12 +
 src/tools/port_inventory.rs                 |   4 +
 src/tools/sealed_spend_gate.rs              | 664 +++++++++++++++++++++++++-
 src/tools/self_containment_status.rs        | 697 +++++++++++++++++++++++++++-
 7 files changed, 1615 insertions(+), 122 deletions(-)
```

`python_receipt_lint.txt` records `python3 tools/receipt_lint.py` output and
exit code (run after this receipt was written).
