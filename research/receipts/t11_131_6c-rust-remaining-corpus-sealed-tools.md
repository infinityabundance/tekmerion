# T11.131.6c — Native Rust ports of the remaining attempt-ledger, reserve-v4, clean-provenance and variant-manifest tools

- **Task:** T11.131.6c. Native Rust ports of the next batch of remaining
  `T11.131.6` Python files. Five files are ported in this increment
  (`tools/attempt_ledger.py`, `tools/reserve_v4_metadata.py`,
  `tools/clean_provenance_status.py`, `tools/variant_manifest.py`,
  `tools/variant_target_manifest.py`). The other 22 `T11.131.6` files remain
  `pending` with exact blockers recorded in
  `research/rust-port-inventory.overrides.json`; no parity is claimed for them.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `803f0be0443804e746879e90a5d85f166e0943ee`. Changes remain in the
  working tree for orchestrator publication.
- **Language:** Rust only. No new `.py` file is added to the repository and no
  Python source is modified or deleted (`baseline_and_protected_paths.txt`);
  the native binaries/modules do not invoke a Python runtime. Fixtures under
  `tests/fixtures/t11_131_6c/` are plain data files recorded from the Python
  prototypes before the port and contain no `.py`/`.pyc` files.
- **Measurement directory:** `research/receipts/t11_131_6c-measurements/`.
  The fixture tree is 300 files, `247,456` B total; the largest blob is
  `10,151` B (`fixture_sizes_and_sha256.txt`). Every committed blob is below
  8 MiB (8,388,608 B).
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines;
  no protected ledger, pinned baseline/threshold, decision, frozen sealed
  evidence, `.ots` anchor, historical receipt, generated `research/axis-a/*`,
  TODO file, proof/bridge source, Python source or answer text was modified
  (`baseline_and_protected_paths.txt`).

## 1. Files added / changed

Native Rust modules under `src/tools/` (5 new):
- `attempt_ledger.rs`
- `reserve_v4_metadata.rs`
- `clean_provenance_status.rs`
- `variant_manifest.rs`
- `variant_target_manifest.rs`

Native Rust binaries under `src/bin/` (5):
`attempt_ledger`, `reserve_v4_metadata`, `clean_provenance_status`,
`variant_manifest`, `variant_target_manifest`.

Wiring and inventory fixed point:
- `src/tools/mod.rs` — module declarations.
- `src/tools/port_inventory.rs` — caller-scan excludes for the T11.131.6c
  receipt, measurements, test and fixture tree.

Tests and recorded fixtures:
- `tests/t11_131_6c_remaining_tools.rs` — 5 integration tests covering all five
  ported tools, byte-for-byte parity against Python-recorded fixtures on
  temporary copies of compact synthetic roots, and refusal/error paths. No
  Python is invoked; no real sealed spend/void/mutation, protected path,
  network or proof action is performed.
- `tests/fixtures/t11_131_6c/` — compact fixture roots and expected outputs
  recorded from the Python prototypes (300 files, 247,456 B; no `.py` files).

Inventory:
- `research/rust-port-inventory.overrides.json` — the five files marked
  `ported` with this receipt and parity notes; the remaining 22 `T11.131.6`
  files retain exact `pending` blockers.
- `research/rust-port-inventory.json` and `research/rust-port-inventory.md`
  regenerated with `port_inventory --write`; `port_inventory --check` is clean.
  Counts after regeneration: `ported=80`, `pending=242`, `T11.131.6 pending=22`
  (`inventory_status_counts.txt`).

## 2. Ported modules and parity

| Python source | Native Rust owner | Parity / boundary |
|---|---|---|
| `tools/attempt_ledger.py` | `src/tools/attempt_ledger.rs` + `src/bin/attempt_ledger.rs` | Full `init`/`record`/`finalize`/`validate`/`summary` CLI: schema v1 ledgers, bounded failure-information excerpts, attempt-budget checks, automatic retry and explicit manual-switch hand-choice accounting. Recorded Python ledger bytes, stdout/stderr and exit codes match for the checked, refused/manual-switch and long-transcript paths; existing-ledger, missing-transcript, automatic-retry-without-prior and tampered-transcript refusals match. |
| `tools/reserve_v4_metadata.py` | `src/tools/reserve_v4_metadata.rs` + `src/bin/reserve_v4_metadata.rs` | Native `build_contracts_document` / `annotate_witnesses_document` over native `reserve_scope` v4 primitives, proof-path read guard, canonical sorted JSON and `--write-contracts`/`--write-witnesses`/`--check`. Recorded Python contracts and witness JSON match byte-for-byte (SHA-256 `a249208a…` and `faf4aaa0…`); unsorted-reserve and missing-input refusals match. |
| `tools/clean_provenance_status.py` | `src/tools/clean_provenance_status.rs` + `src/bin/clean_provenance_status.rs` | Compact 3-row status derivation, JSON/Markdown renderers, `--write`/`--check`, drift/missing-report behavior and schema refusal (exit 2). Recorded Python JSON/Markdown bytes and stdout match. |
| `tools/variant_manifest.py` | `src/tools/variant_manifest.rs` + `src/bin/variant_manifest.rs` | Digest recomputation from bytes, per-variant verdict binding, answer candidate resolution, JSON/Markdown/summary output and object-digest/missing-register-verdict/wrong-object refusals. Recorded Python outputs match byte-for-byte. |
| `tools/variant_target_manifest.py` | `src/tools/variant_target_manifest.rs` + `src/bin/variant_target_manifest.rs` | Bound-target generation and validation for `xcii464`/`xcii533`, committed-manifest fallbacks, generation/validation summaries and refusal classes. Recorded Python generated manifests and stdout match byte-for-byte; drift/generation refusal and unknown-experiment exit 2 match. |

Shared boundary: all paths remain repository-confined or fixture-root confined;
no sealed evidence, real spend/void, mutation campaign, network, Python runtime
or protected path is touched. Write-mode tests operate on temporary fixture
copies only.

## 3. Remaining T11.131.6 files and exact blockers

The following 22 `T11.131.6` files remain `pending` in the inventory with the
exact blockers recorded in `research/rust-port-inventory.overrides.json`; no
parity is claimed for them:

- Dev-corpus generators: `tools/dev_corpus_cmul.py`,
  `tools/dev_corpus_cmul_real.py`, `tools/dev_corpus_mod.py` (4346 lines),
  `tools/dev_corpus_mont.py` (partial: instruction builder/layout exist, CLI
  unported), `tools/dev_corpus_tomont.py`, `tools/dev_corpus_tomont_real.py`
  (assembly/objdump layout and selfcheck execution).
- Provenance/mutation/red-team/reserve: `tools/template_provenance.py`,
  `tools/mutation_harness.py`, `tools/sampled_mutation.py`,
  `tools/redteam_corpus.py`, `tools/redteam_pipeline.py`,
  `tools/reserve_populations.py` (multi-thousand-line generators/orchestrators
  with bounded-campaign or full-repo inputs).
- Sealed execution/assurance: `tools/sealed_bench.py`,
  `tools/sealed_clean_batch.py`, `tools/sealed_clean_capture.py`,
  `tools/sealed_clean_fork_selftest.py`, `tools/sealed_clean_image.py`,
  `tools/sealed_clean_parallel_selftest.py`, `tools/sealed_perf_gate.py`,
  `tools/sealed_preflight.py`, `tools/profile_sealed_check.py`,
  `tools/self_containment_replay.py` (frozen-engine/warm-fork/kernel-asset
  dependencies and bounded fixture gaps).

Next step: port `dev_corpus_cmul.py` / `dev_corpus_tomont.py` (and their
`_real` variants) using the existing native dev-corpus helpers with clang/
llvm-objdump-backed assembly fixtures, then the sealed-clean image/preflight
pair, before the large mutation/red-team and template-provenance generators.

## 4. Actual commands and outputs

### Memory and build

`free -g` before builds/runs (`free_g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          56          60           0           9          68
Swap:            125         106          18
```

Build (`cargo_build_bins.txt`; 68 G available satisfies the 3× rule for the
8 G cap; an earlier 4 G compile of the combined library hit rustc memory and
the 8 G cap was used):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo build --offline --bins
    Finished `dev` profile [unoptimized] target(s) in 17.46s
cap.sh: group=1962072 rc=0 sampled_group_peak_rss_kb=4787368 max_process_vmhwm_kb=2322108 elapsed_s=17.508
build_rc=0
```

### Inventory

`port_inventory_write_check.txt`:

```
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=399088 markdown_bytes=51028
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
rc=0
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=399088 markdown_bytes=51028
rc=0
```

`inventory_status_counts.txt`: `counts {'pending': 242, 'ported': 80}`,
`t11_131_6_pending 22`.

### Tests

New focused tests (`cargo_test_new.txt`), under the 8 G cap with
`CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0`:

```
running 5 tests
test variant_manifest_parity_and_refusals ... ok
test variant_target_manifest_parity_and_refusals ... ok
test clean_provenance_status_parity_and_refusals ... ok
test reserve_v4_metadata_parity_and_refusals ... ok
test attempt_ledger_parity_and_refusals ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=1973809 rc=0 sampled_group_peak_rss_kb=118492 max_process_vmhwm_kb=126180 elapsed_s=0.166
rc=0
```

Existing relevant tests (`cargo_test_existing_relevant.txt`):

```
running 8 tests
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s

running 20 tests
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.25s

running 13 tests
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s

cap.sh: group=1957614 rc=0 sampled_group_peak_rss_kb=249728 max_process_vmhwm_kb=133340 elapsed_s=1.764
rc=0
```

### Parity demos

`parity_demos.txt` records actual native-binary invocations on temporary
fixture copies with exit codes and SHA-256 digests:

- `attempt_ledger`: validate/summary rc 0, ledger `91b26149…`; existing-ledger
  refusal rc 1.
- `reserve_v4_metadata`: write-contracts/write-witnesses rc 0, contracts
  `a249208a…`, witnesses `faf4aaa0…`; check rc 0; unsorted-reserve refusal rc 1.
- `clean_provenance_status`: write rc 0, JSON `088ab9af…`, Markdown `de9e1230…`;
  check rc 0; schema refusal rc 2.
- `variant_manifest`: generation rc 0, JSON `3612b4a5…`, Markdown `d32631a6…`;
  digest-mismatch refusal rc 1.
- `variant_target_manifest`: generation rc 0, xcii464 `dcd10204…`, xcii533
  `6629b850…`; check rc 0; generation digest-mismatch refusal rc 1.

### Fixtures, protected paths and git

`fixture_sizes_and_sha256.txt`: `files=300`, `total_bytes=247456`,
`max_bytes=10151`, `limit_bytes=8388608`, `over_limit=0`.

`baseline_and_protected_paths.txt`: `proof-consultations.jsonl` 0 lines; no
changes under protected TODO/axis-a/sealed/decisions paths; no changes to
`tools/*.py` or `src/tools/bridge*.ml`; no new `.py` files and no `.py` files in
the fixture tree.

`git_diff_stat.txt` (tracked files; new untracked source/test/fixture/receipt
files are listed in `baseline_and_protected_paths.txt`) records the actual
`git diff --stat` output for the working tree.

`python_receipt_lint.txt` records `python3 tools/receipt_lint.py` output and
exit code (run after this receipt was written).
