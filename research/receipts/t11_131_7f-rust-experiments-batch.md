# T11.131.7f — Native Rust port of the first `research/experiments` Python batch

- **Task:** T11.131.7f. Port the 29 scoped prototype files (23 scripts +
  6 tests) from `research/experiments` to native Rust using the shared
  foundation and existing Rust ports, with recorded Python fixtures and no
  Python runtime dependency. No new `.py` file was added; no Python source,
  experiment artifact or protected path was modified or deleted.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, observed
  starting HEAD `7987a23d`. Changes remain in the working tree for
  orchestrator publication.
- **Language and runtime:** executable code and tests are Rust only. Python
  was used read-only to record the committed fixtures, for the explicit
  read-only parity comparisons in this receipt, and for the existing
  `tools/receipt_lint.py` check. No committed fixture or Rust test invokes
  Python; the two fake disassembler/objdump fixtures are shell stubs.
- **Measurement directory:** `research/receipts/t11_131_7f-measurements/`.
  Fixture tree: `fixture_file_count.txt` = 190 files;
  `fixture_python_count.txt` = 0 `.py` files; largest fixture
  `fixture_sizes.txt` = `120332 tests/fixtures/t11_131_7f/receipts/manifest_s9.json`
  (limit 8,388,608 B; 0 over limit).
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines
  (`proof_consultations_lines.txt`); `protected_status.txt` is 0 bytes and
  `experiment_python_diff.txt` is 0 bytes. No protected ledger, decision,
  pinned baseline/threshold, historical receipt/measurement, TODO file,
  proof/bridge source, Python file, answer text or real experiment artifact was
  touched. Tests and demos use temporary roots/fixtures and read-only
  `--check`/validation paths only.

## 1. Files added / changed

Native modules under `src/tools/`:
- `experiment_identity.rs`, `asm_mutations.rs`, `generate_variants.rs`
- `experiment_freeze.rs`, `experiment_sweep.rs`
- `xcii533_append_receipt.rs`, `xcii533_append_receipt_s9.rs`,
  `xcii533_finalize_sweep.rs`, `xcii533_freeze.rs`, `xcii533_residuals.rs`,
  `xcii533_verify_rerun.rs`, `xcii533_write_receipt.rs`
- `xcii534_finalize_manifest.rs`, `xcii534_freeze.rs`,
  `xcii534_run_generation.rs`
- `xcii548_freeze.rs`, `xcii548_run_generation.rs`,
  `xcii548_validate_manifest.rs`
- `xcii555_freeze.rs`, `xcii555_make_permuted.rs`, `xcii555_verify_perm.rs`
- `xcii557_pool.rs`

Native binaries under `src/bin/` (21 new):
`experiment_xcii464_generate_variants`,
`experiment_xcii533_{append_receipt,append_receipt_s9,finalize_sweep,freeze_run,residuals,run_sweep,verify_rerun,write_receipt}`,
`experiment_xcii534_{finalize_manifest,freeze_run,run_generation,run_sweep}`,
`experiment_xcii548_{freeze_run,run_generation,run_sweep,validate_manifest}`,
`experiment_xcii555_{evidence_verify_perm,freeze_run,make_permuted}`,
`experiment_xcii557_pool`. `experiment_identity.py` and
`asm_mutations.py` are library interfaces with no Python CLI; their owners are
recorded as the module paths in the inventory.

Shared wiring:
- `src/tools/mod.rs` — module declarations for the 22 new modules.
- `src/tools/port_inventory.rs` — caller-scan excludes for this receipt,
  measurements, tests, test support and fixture tree.
- `research/rust-port-inventory.overrides.json` — all 29 scoped files marked
  `ported` with this receipt and per-file parity/limitation notes.
- `research/rust-port-inventory.json` / `.md` regenerated with
  `port_inventory --write`; `port_inventory --check` passes. Status counts in
  `inventory_status_counts.txt`: `pending` 167, `ported` 155 (all 29 scoped
  entries reported `ported` with this receipt).

Tests and fixtures:
- `tests/t11_131_7f_experiments_batch.rs` — 9 integration tests over the
  scoped binaries (freeze, migration, sweep max=0/finalize/refusals, receipts,
  §9, residuals, rerun, 555 make/verify, missing-input refusals, 548 manifest
  validation).
- `tests/experiment_test_experiment_identity.rs` — 5 tests.
- `tests/experiment_xcii533_test_freeze_refusal.rs` — 4 tests.
- `tests/experiment_xcii533_test_generator_defaults.rs` — 6 tests.
- `tests/experiment_xcii533_test_residuals.rs` — 4 tests.
- `tests/experiment_xcii534_test_freeze_refusal.rs` — 3 tests.
- `tests/experiment_xcii557_test_pooled_analysis.rs` — 5 tests.
- `tests/t11_131_7f_support/mod.rs` — shared test helpers (temp roots,
  fixture materialisation, deterministic git template, fake PATH prepend).
- `tests/fixtures/t11_131_7f/` — Python-recorded fixtures for all scoped
  tools; no Python files and no real experiment artifacts.

## 2. Ported modules and parity matrix

| Python source | Native Rust owner(s) | Parity / boundary |
|---|---|---|
| `research/experiments/experiment_identity.py` | `src/tools/experiment_identity.rs` | Library interface: canonical JSON, identity hashing, git/src-tree/emitter/pass-close freeze fields and declared environment. Recorded freeze `experiment_id` values and the Python-recorded `DECLARED_ENV` tuple match. The prototype test fixture records 25 names while current `src/tools/config.rs` lists 34; the Rust test preserves the recorded Python tuple and does not claim agreement with the current config list. |
| `research/experiments/test_experiment_identity.py` | `tests/experiment_test_experiment_identity.rs` | 5 tests: declared env tuple, freeze ids, live src-tree binding, dirty-src refusal and changed identity dimensions. |
| `research/experiments/xcii464/asm_mutations.py` | `src/tools/asm_mutations.rs` | Library module: conservative assembly parser/analyzer, substitution/register/schedule mutation generators and Python-compatible MT19937. Recorded asm/spec/refusal/summarise fixtures match; unit tests cover MT19937 values, flag/memory analysis and dead-flag substitution gates. |
| `research/experiments/xcii464/generate_variants.py` | `src/tools/generate_variants.rs` + `src/bin/experiment_xcii464_generate_variants.rs` | Native defaults, argument parsing, register/schedule/substitution spec generation, asm analysis, refusal summarisation and missing-input refusal (rc=2) match recorded fixtures. Full assembler/emitter emission modes were not run in bounded tests. |
| `research/experiments/xcii533/append_receipt.py` | `src/tools/xcii533_append_receipt.rs` + `src/bin/experiment_xcii533_append_receipt.rs` | Appended receipt bytes and stdout match Python fixtures; existing-section refusal covered. |
| `research/experiments/xcii533/append_receipt_s9.py` | `src/tools/xcii533_append_receipt_s9.rs` + `src/bin/experiment_xcii533_append_receipt_s9.rs` | §9 receipt bytes, counts stdout and duplicate refusal (rc=5) match fixtures. Honest prototype note: Python references undefined `freeze_run.DIGEST_KEYS`; Rust uses the three documented `DIGEST_LABEL` keys (`emitter_sha256`, `pass_close_sha256`, `git_revision`), and the recorded fixture was produced with that tuple injected in scratch. |
| `research/experiments/xcii533/finalize_sweep.py` | `src/tools/xcii533_finalize_sweep.rs` + `src/bin/experiment_xcii533_finalize_sweep.rs` | Finalised manifest bytes, stdout/stderr match Python fixtures. |
| `research/experiments/xcii533/freeze_run.py` | `src/tools/xcii533_freeze.rs` + `src/bin/experiment_xcii533_freeze_run.rs` | Write/check, blended-phase freeze records and tampered/missing refusal paths match recorded fixtures. |
| `research/experiments/xcii533/residuals.py` | `src/tools/xcii533_residuals.rs` + `src/bin/experiment_xcii533_residuals.rs` | Synthetic write/check/stale/usage fixtures match Python bytes; real committed `--check` agrees with Python (both rc=1 stale). |
| `research/experiments/xcii533/run_sweep.py` | `src/tools/experiment_sweep.rs` + `src/bin/experiment_xcii533_run_sweep.rs` | Bounded `--max 0` dispatch manifests match fixtures; stdout deadline normalized; missing/blended freeze refusals rc=2 match. No real sweep/HOL run. |
| `research/experiments/xcii533/verify_rerun.py` | `src/tools/xcii533_verify_rerun.rs` + `src/bin/experiment_xcii533_verify_rerun.rs` | Committed-vs-rerun comparison stdout and mismatch rc=1 match fixtures (temp root normalized). |
| `research/experiments/xcii533/write_receipt.py` | `src/tools/xcii533_write_receipt.rs` + `src/bin/experiment_xcii533_write_receipt.rs` | Receipt bytes and stdout match Python fixtures. |
| `research/experiments/xcii533/test_freeze_refusal.py` | `tests/experiment_xcii533_test_freeze_refusal.rs` | 4 native tests covering write/check/blended records, mismatches and end-to-end sweep refusal. |
| `research/experiments/xcii533/test_generator_defaults.py` | `tests/experiment_xcii533_test_generator_defaults.rs` | 6 native tests covering historical defaults, seed specs, asm analysis and refusal summary/selection. |
| `research/experiments/xcii533/test_residuals.py` | `tests/experiment_xcii533_test_residuals.rs` | 4 native tests covering write/check determinism, vocabulary, unclassified lines and residual parsing. |
| `research/experiments/xcii534/finalize_manifest.py` | `src/tools/xcii534_finalize_manifest.rs` + `src/bin/experiment_xcii534_finalize_manifest.rs` | Finalised manifest bytes and stdout/stderr match Python fixtures. |
| `research/experiments/xcii534/freeze_run.py` | `src/tools/xcii534_freeze.rs` + `src/bin/experiment_xcii534_freeze_run.rs` | Write/check, stamp-manifest and tampered/missing refusal paths match fixtures. |
| `research/experiments/xcii534/run_generation.py` | `src/tools/xcii534_run_generation.rs` + `src/bin/experiment_xcii534_run_generation.rs` | Native orchestration on shared generator/asm modules; missing-input refusal output/rc=2 matches recorded Python fixture. Full end-to-end emission was not exercised in bounded tests (requires assembler/emitter chain); next step T11.131.8. |
| `research/experiments/xcii534/run_sweep.py` | `src/tools/experiment_sweep.rs` + `src/bin/experiment_xcii534_run_sweep.rs` | Bounded `--max 0` manifest/stdout parity and missing-freeze refusal rc=2 match; no real sweep/HOL run. |
| `research/experiments/xcii534/test_freeze_refusal.py` | `tests/experiment_xcii534_test_freeze_refusal.rs` | 3 native tests covering freeze write/check/migrate/stamp and tampered/missing/sweep refusals. |
| `research/experiments/xcii548/freeze_run.py` | `src/tools/xcii548_freeze.rs` + `src/bin/experiment_xcii548_freeze_run.rs` | Write/check, legacy `--migrate` and refusal paths match fixtures. |
| `research/experiments/xcii548/run_generation.py` | `src/tools/xcii548_run_generation.rs` + `src/bin/experiment_xcii548_run_generation.rs` | Native combined orchestration on shared generator/asm modules; missing-input refusal output/rc=2 matches recorded Python fixture. Full end-to-end emission was not exercised in bounded tests; next step T11.131.8. |
| `research/experiments/xcii548/run_sweep.py` | `src/tools/experiment_sweep.rs` + `src/bin/experiment_xcii548_run_sweep.rs` | Bounded `--max 0` manifest/stdout parity and missing-freeze refusal rc=2 match; no real sweep/HOL run. |
| `research/experiments/xcii548/validate_manifest.py` | `src/tools/xcii548_validate_manifest.rs` + `src/bin/experiment_xcii548_validate_manifest.rs` | Reconciliation/refusal fixture coverage; read-only output agrees with Python on the committed XCII.548 manifest. |
| `research/experiments/xcii555/evidence/verify_perm.py` | `src/tools/xcii555_verify_perm.rs` + `src/bin/experiment_xcii555_evidence_verify_perm.rs` | Disassembly compare output and mismatch rc=1 match fixtures; read-only real `.bench/xcii555` output matches Python (fakebin fixture covers failure). |
| `research/experiments/xcii555/freeze_run.py` | `src/tools/xcii555_freeze.rs` + `src/bin/experiment_xcii555_freeze_run.rs` | Write/check and tamper/missing refusals match fixtures. |
| `research/experiments/xcii555/make_permuted.py` | `src/tools/xcii555_make_permuted.rs` + `src/bin/experiment_xcii555_make_permuted.rs` | `--stdout`/write output and bad-source refusal match fixtures; read-only real source output matches Python byte-for-byte. |
| `research/experiments/xcii557/pool.py` | `src/tools/xcii557_pool.rs` + `src/bin/experiment_xcii557_pool.rs` | Synthetic fixture JSON/Markdown/stdout/check/stale bytes match Python; read-only real-repo `--check` agrees with Python (both rc=0). Tests never rewrite committed artifacts. |
| `research/experiments/xcii557/test_pooled_analysis.py` | `tests/experiment_xcii557_test_pooled_analysis.rs` | 5 native tests covering write/check/determinism, row reconciliation, dropped-row failure, dedup/rates/prediction/boundary and stale detection. |

**Explicit volatile/scratch handling:** sweep stdout contains elapsed deadline
`deadline in <T>s` and is normalized only in that field; rerun/verify and 555
path-bearing outputs normalize the temporary root to `<ROOT>`; the §9 fixture's
`git status` block uses scratch placeholder entries in the temp template to
reproduce the recorded prototype tree. All other compared outputs and written
files are byte-identical. Demo matrix hashes are raw command outputs (deadline
stdout hashes therefore vary by run); tests compare the normalized deadline
against committed fixtures.

## 3. Actual commands and outputs

### Memory before builds/tests

`free -g` (`free_g_before_build.txt`, `free_g_before_tests.txt`,
`free_g_before_final_build.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          56          61           0           8          68
Swap:            125         125           0
               total        used        free      shared  buff/cache   available
Mem:             125          59          58           0           8          66
Swap:            125         125           0
               total        used        free      shared  buff/cache   available
Mem:             125          57          57           0          12          68
Swap:            125         125           0
```

### Final build (8 G cap)

Command and actual final lines (`cargo_build.txt`; full compiler warning list
retained in the file):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline
warning: `tekmerion` (lib) generated 118 warnings (run `cargo fix --lib -p tekmerion` to apply 53 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 41.29s
cap.sh: group=1268101 rc=0 sampled_group_peak_rss_kb=5639068 max_process_vmhwm_kb=5662764 elapsed_s=41.567
rc=0
```

### Tests

New integration targets (`cargo_test_new.txt`; command used
`CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0` under the 8 G cap):

```
     Running tests/experiment_test_experiment_identity.rs
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/experiment_xcii533_test_freeze_refusal.rs
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/experiment_xcii533_test_generator_defaults.rs
running 6 tests
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/experiment_xcii533_test_residuals.rs
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/experiment_xcii534_test_freeze_refusal.rs
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/experiment_xcii557_test_pooled_analysis.rs
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/t11_131_7f_experiments_batch.rs
running 9 tests
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1240385 rc=0 sampled_group_peak_rss_kb=70700 max_process_vmhwm_kb=37400 elapsed_s=0.997
```

Lib unit tests (focused filters; full logs in `cargo_test_lib_identity.txt`,
`cargo_test_lib_asm.txt`, `cargo_test_lib_generate.txt`):

```
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1310 filtered out
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1310 filtered out
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1310 filtered out
```

Existing relevant tests (`cargo_test_existing.txt`):

```
     Running tests/t11_131_0_1_inventory_foundation.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/t11_131_7e_boundary_access_dev_prototypes.rs
running 9 tests
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1258473 rc=0 sampled_group_peak_rss_kb=6767292 max_process_vmhwm_kb=2441800 elapsed_s=32.115
```

### Inventory

Inventory commands (`port_inventory_write.txt`, `port_inventory_check.txt`):

```
$ target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=433360 markdown_bytes=50932
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
rc=0
$ target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=433360 markdown_bytes=50932
rc=0
```

### Tool demo matrix

`demo_matrix.txt` records the command label, exit status, stdout/stderr byte
counts and SHA-256 for every scoped binary on compact fixture/temp/read-only
inputs. Exit-code summary derived from that file:

```
533_freeze_write rc=0  533_freeze_check rc=0
534_freeze_write rc=0  534_freeze_check rc=0
548_freeze_write rc=0  548_freeze_check rc=0
555_freeze_write rc=0  555_freeze_check rc=0
548_freeze_migrate rc=0
533_append_receipt rc=0  533_write_receipt rc=0
533_append_receipt_s9 rc=0  533_append_receipt_s9_dup rc=5
533_residuals_write rc=0  533_residuals_check rc=0
533_residuals_check_stale rc=1  533_residuals_usage rc=2
533_verify_rerun_ok rc=0  533_verify_rerun_bad rc=1
sweep_533_max0 rc=0  sweep_533_missing_freeze rc=2
sweep_534_max0 rc=0  sweep_534_missing_freeze rc=2
sweep_548_max0 rc=0  sweep_548_missing_freeze rc=2
533_finalize_sweep rc=0  534_finalize_manifest rc=0
548_validate_real rc=0
464_generate_variants_missing rc=2
534_run_generation_missing rc=2  548_run_generation_missing rc=2
555_make_permuted_stdout rc=0  555_make_permuted_write rc=0
555_make_permuted_bad rc=1
555_verify_perm_ok rc=0  555_verify_perm_fail rc=1
557_pool_write rc=0  557_pool_check rc=0  557_pool_check_stale rc=1
```

### Python / Rust read-only real-repo parity

Paired outputs are committed in the measurement directory; `real_parity_sha256.txt`
shows identical hashes for each pair:

```
py_validate_real.out 64c4bfa4d5238b7fdea2f76439e129e0ca10cd0425e4295f86f99c17d7f89125
rs_validate_real.out 64c4bfa4d5238b7fdea2f76439e129e0ca10cd0425e4295f86f99c17d7f89125
py_pool_real.out     93ff7811a209e2a8479230bbb9b6bc19f7f311d3af383ec350c1db2a7e7d5494
rs_pool_real.out     93ff7811a209e2a8479230bbb9b6bc19f7f311d3af383ec350c1db2a7e7d5494
py_res_real.err      03c681de2800b9e3399e7aef82444bdd77a75fc0d8b64f28ff2c70063d845d98
rs_res_real.err      03c681de2800b9e3399e7aef82444bdd77a75fc0d8b64f28ff2c70063d845d98
py_verify_perm_real.out 22776d547078d05b2a25be520cd8b5fbe2389b50f78bfd43a12ad4014d8ab2e1
rs_verify_perm_real.out 22776d547078d05b2a25be520cd8b5fbe2389b50f78bfd43a12ad4014d8ab2e1
py_make_permuted_real.out 7ba5ff298312996ae7cccd98666334b994496dbdaf8ea11265196b71284aa301
rs_make_permuted_real.out 7ba5ff298312996ae7cccd98666334b994496dbdaf8ea11265196b71284aa301
```

Actual exit codes observed for those read-only comparisons: validate manifest
Python 0 / Rust 0; pool check Python 0 / Rust 0; residuals check Python 1 /
Rust 1; verify_perm Python 0 / Rust 0; make_permuted `--stdout` Python 0 /
Rust 0. The residuals stderr contains:

```
stale: research/experiments/xcii533/structured-residuals.json
stale: research/experiments/xcii533/structured-residuals.md
```

### Receipt lint

Command `python3 tools/receipt_lint.py` returned exit 0
(`receipt_lint.txt`):

```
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
```

## 4. Remaining blockers and next step

The only scoped areas without full end-to-end parity are the two generator
drivers `research/experiments/xcii534/run_generation.py` and
`research/experiments/xcii548/run_generation.py` (and the emission/assembler
modes sharing `generate_variants`): their native modules and binaries compile
and their missing-input refusal paths match recorded Python fixtures, but full
emission requires an assembler/emitter chain and was not run in bounded tests.
No real sweep, HOL/kernel/proof build or network run was performed. Next step:
T11.131.8 can add a bounded fake-assembler/emitter fixture for those emission
paths and continue porting remaining pending `research/experiments` rows in
`research/rust-port-inventory.md`.

## 5. Working tree diff

`git diff --stat` (`git_diff_stat.txt`; new files are listed in
`git_status_short.txt`):

```
research/rust-port-inventory.json           | 361 ++++++++++++++++------------
 research/rust-port-inventory.md             |  80 +++---
 research/rust-port-inventory.overrides.json | 149 +++++++++++-
 src/tools/mod.rs                            |  22 ++
 src/tools/port_inventory.rs                 |  11 +
 5 files changed, 428 insertions(+), 195 deletions(-)
```
