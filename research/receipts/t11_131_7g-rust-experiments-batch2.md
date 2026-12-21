# T11.131.7g — Native Rust port of the second `research/experiments` Python batch

- **Task:** T11.131.7g. Port the scoped `research/experiments` batch
  (XCII.655, XCII.664, XCII.666, XCII.669, XCII.672 and XCII.684) to native
  Rust using the shared foundation and existing Rust ports, with recorded
  Python fixtures and no Python runtime dependency. No new `.py` file was
  added; no Python source, experiment artifact or protected path was
  modified or deleted.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, observed
  starting commit `9937d8b4`. Changes remain in the working tree for
  orchestrator publication.
- **Language and runtime:** executable code and tests are Rust only. Python
  was used read-only to record the committed fixtures, for the explicit
  read-only parity comparisons in this receipt, and for the existing
  `tools/receipt_lint.py` check. No committed fixture or Rust test invokes
  Python.
- **Measurement directory:**
  `research/receipts/t11_131_7g-measurements/`.
  Fixture tree `tests/fixtures/t11_131_7g/`: `fixture_file_count.txt` = 22
  files; `fixture_python_count.txt` = 0 `.py` files;
  `fixture_over_8mib.txt` = 0 over 8,388,608 B; largest fixture
  `128762 tests/fixtures/t11_131_7g/xcii672_generator.json`.
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0
  lines (`proof_consultations_lines.txt`); `protected_diff_stat.txt` is 0
  bytes and `untracked_python_files.txt` is 0 bytes. No protected ledger,
  decision, pinned baseline/threshold, historical receipt/measurement,
  TODO file, proof/bridge source, Python file, answer text or real
  experiment artifact was touched. Tests and demos use temporary roots,
  fixtures/stubs and read-only repository inputs only.

## 1. Files added / changed

Native modules under `src/tools/` (13 new):
- `py_diff.rs` — Python `difflib.SequenceMatcher` / `unified_diff`
  compatible line diff used by generator metadata.
- `xcii6_generator.rs` — shared native generator engine for the five
  cmadd/madd prototypes (layout/query rewrite, register permutation
  sources, schedule/substitution specs, freeze gates, prior digest dedupe,
  population processing, metric/refusal accounting, manifest writer).
- `xcii655_generate.rs`, `xcii664_generate.rs`, `xcii666_generate.rs`,
  `xcii669_generate.rs`, `xcii672_generate.rs` — per-experiment constants
  and CLI entrypoints.
- `xcii6_sweep.rs` — shared sweep helpers (plan loading/ordering,
  output parsing, counters, rate tables, cmadd sweep engine and manifest
  writer).
- `xcii655_sweep.rs`, `xcii664_sweep.rs`, `xcii666_sweep.rs`,
  `xcii669_sweep.rs`, `xcii672_sweep.rs`, `xcii672_part_b.rs` — per-file
  sweep/Part B ports.
- `xcii684_recheck.rs` — XCII.684 recheck built on the existing native
  `classify_reserve` and `reserve_scope` modules.

Native binaries under `src/bin/` (12 new):
`experiment_xcii655_generate_cmadd_variants`,
`experiment_xcii664_generate_cmadd_variants`,
`experiment_xcii666_generate_cmadd_variants`,
`experiment_xcii669_generate_madd_variants`,
`experiment_xcii672_generate_madd_variants`,
`experiment_xcii655_run_sweep`, `experiment_xcii664_run_sweep`,
`experiment_xcii666_run_sweep`, `experiment_xcii669_run_sweep`,
`experiment_xcii672_run_sweep`, `experiment_xcii672_run_part_b`,
`experiment_xcii684_recheck_reserve_scope`.

Shared wiring:
- `src/tools/mod.rs` — module declarations for the new modules.
- `src/tools/port_inventory.rs` — caller-scan excludes for this receipt,
  measurements, integration test, support module and fixture tree.
- `research/rust-port-inventory.overrides.json` — all 17 scoped Python
  files marked `ported` with this receipt and per-file parity/limitation
  notes.
- `research/rust-port-inventory.json` / `.md` regenerated with
  `port_inventory --write`; `port_inventory --check` passes.
  `inventory_status_counts.txt` records `pending` 150, `ported` 172, with
  all 17 scoped entries reported `ported` with this receipt.

Tests and fixtures:
- `tests/t11_131_7g_experiments_batch2.rs` — 5 integration tests covering
  generator constants/helpers/specs/query/layout/digests/refusals, sweep
  plan/parse/manifest byte parity, sweep refusals, Part B derivation and
  manifest bytes, and XCII.684 document/stdout parity.
- `tests/t11_131_7g_support/mod.rs` — temp roots, fixture access, binary
  lookup and env cleanup.
- `tests/fixtures/t11_131_7g/` — 22 Python-recorded JSON fixtures and
  snapshots; no Python files and no real experiment artifacts.

## 2. Ported modules and parity matrix

| Python source | Native Rust owner(s) | Parity / boundary |
|---|---|---|
| `research/experiments/xcii655/generate_cmadd_variants.py` | `src/tools/xcii6_generator.rs` + `xcii655_generate.rs` + `src/bin/experiment_xcii655_generate_cmadd_variants.rs` | `xcii655_generator.json` verifies constants, cmadd layout/query generation, five register-permutation specs with Python-compatible unified diffs, schedule/substitution specs, rewrite errors, refusal classes and layout derivation against real read-only objects. Missing-input refusal rc=2 matches `refusals.json`. Full emitter population not run because the current frozen engine differs from the prototype expected emitter hash; freeze gate path is native and tested via sweep refusal fixture. |
| `research/experiments/xcii655/run_sweep.py` | `src/tools/xcii6_sweep.rs` + `xcii655_sweep.rs` + `src/bin/experiment_xcii655_run_sweep.rs` | `cmadd_load_plan_expected.json` matches `load_plan`/`operator_prefix`; `cmadd_parse_output_cases.json` matches `parse_output`; `cmadd_write_manifest_manifest.json` matches written manifest bytes; freeze-mismatch refusal rc=2 and stdout/stderr match `refusals.json`. No real kernel/HOL run. |
| `research/experiments/xcii655/test_generator.py` | `tests/t11_131_7g_experiments_batch2.rs` | Native coverage of frozen layout tokens, byte-identical original query, layout-only query changes, five non-identity sound register permutations, identity refusal, substitution spec/site behavior, constants and refusal classes. |
| `research/experiments/xcii664/generate_cmadd_variants.py` | `src/tools/xcii6_generator.rs` + `xcii664_generate.rs` + `src/bin/experiment_xcii664_generate_cmadd_variants.rs` | `xcii664_generator.json` verifies constants, specs/query/layout, prior XCII.655 digest set (18 digests) and refusals; full emitter population not run (freeze gate verified). |
| `research/experiments/xcii664/run_sweep.py` | `src/tools/xcii6_sweep.rs` + `xcii664_sweep.rs` + `src/bin/experiment_xcii664_run_sweep.rs` | Shared cmadd sweep parity fixtures plus absolute-path command construction; freeze-mismatch refusal matches recorded Python output/rc=2. No real kernel/HOL run. |
| `research/experiments/xcii664/test_generator.py` | `tests/t11_131_7g_experiments_batch2.rs` | Native parity for XCII.664 seeds/tag, prior digest dedupe, baseline contract, exhaustive register/substitution specs, layout/query checks. |
| `research/experiments/xcii666/generate_cmadd_variants.py` | `src/tools/xcii6_generator.rs` + `xcii666_generate.rs` + `src/bin/experiment_xcii666_generate_cmadd_variants.rs` | `xcii666_generator.json` verifies constants, specs/query/layout, dual prior-manifest digest sources (30 digests) and refusals; full emitter population not run (freeze gate verified). |
| `research/experiments/xcii666/run_sweep.py` | `src/tools/xcii6_sweep.rs` + `xcii666_sweep.rs` + `src/bin/experiment_xcii666_run_sweep.rs` | Shared cmadd sweep parity fixtures; freeze-mismatch refusal matches recorded Python output/rc=2. No real kernel/HOL run. |
| `research/experiments/xcii666/test_generator.py` | `tests/t11_131_7g_experiments_batch2.rs` | Native parity for XCII.666 seeds, dual prior digest sets, target 20, baseline contract, exhaustive register/substitution specs, layout/query checks. |
| `research/experiments/xcii669/generate_madd_variants.py` | `src/tools/xcii6_generator.rs` + `xcii669_generate.rs` + `src/bin/experiment_xcii669_generate_madd_variants.rs` | `xcii669_generator.json` verifies madd ret-10 layout/query, schedule specs, four-manifest prior digest set (461 digests), capped emitter command, seed/input refusals and constants; full emitter population not run (freeze gate verified). |
| `research/experiments/xcii669/run_sweep.py` | `src/tools/xcii6_sweep.rs` + `xcii669_sweep.rs` + `src/bin/experiment_xcii669_run_sweep.rs` | `madd_parse_output_cases.json` matches output parsing; `madd669_write_manifest_manifest.json` matches written manifest bytes; missing-Part-A-plan refusal rc=2 matches `refusals.json`. Part A real emission and kernel sweep not run. |
| `research/experiments/xcii669/test_generator.py` | `tests/t11_131_7g_experiments_batch2.rs` | Native parity for layout `(0x8f, 0x84)`, query rewrite, original layout, seed/prior sets, prior digest dedupe, budget, baseline contract, capped emitter command and schedule specs. |
| `research/experiments/xcii672/generate_madd_variants.py` | `src/tools/xcii6_generator.rs` + `xcii672_generate.rs` + `src/bin/experiment_xcii672_generate_madd_variants.rs` | `xcii672_generator.json` verifies seed 6721, six prior manifests (481 digests), layout/query, schedule specs, capped emitter command, refusals and constants; full emitter population not run (freeze gate verified). |
| `research/experiments/xcii672/run_part_b.py` | `src/tools/xcii6_sweep.rs` + `xcii672_part_b.rs` + `src/bin/experiment_xcii672_run_part_b.rs` | `part_b_rows_expected.json` matches `derive_part_b_rows` on committed read-only manifests (26 passing, 31 rerun, 16 recheck); `part_b_write_manifest_manifest.json` matches written manifest bytes; demo freeze refusal rc=2 observed. No real emitter/kernel run. |
| `research/experiments/xcii672/run_sweep.py` | `src/tools/xcii6_sweep.rs` + `xcii672_sweep.rs` + `src/bin/experiment_xcii672_run_sweep.rs` | `madd672_write_manifest_manifest.json` matches written manifest bytes and `load_fresh_plan`; missing-manifest and wrong-count refusals rc=2 match `refusals.json`. No real kernel/HOL run. |
| `research/experiments/xcii672/test_generator.py` | `tests/t11_131_7g_experiments_batch2.rs` | Native parity for XCII.672 layout/query, seed/prior sets, prior digest dedupe (481 digests), budget, baseline contract, capped emitter command and schedule specs. |
| `research/experiments/xcii684/recheck_reserve_scope.py` | `src/tools/xcii684_recheck.rs` + `src/bin/experiment_xcii684_recheck_reserve_scope.rs` | Full real-repo read-only parity: generated document bytes and stdout are byte-identical with Python on current inputs (`xcii684_document.json` sha256 `2d9761cf8bc7cb56aa3ee69a8ee683248aaacef0205ba7e655afac0adab226f5`, 32 tasks, 4 in scope, 4 selected). Reuses native `classify_reserve` and `reserve_scope`. |

## 3. Actual commands and outputs

### Memory before builds/tests

`free -g` (`free_g_before_build.txt`, `free_g_before_tests.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          58          61           0           6          67
Swap:            125         125           0
               total        used        free      shared  buff/cache   available
Mem:             125          59          63           0           3          66
Swap:            125         125           0
```

### Builds (8 G cap)

Full-crate attempt (`cargo_build.txt`); actual failure excerpt and rc:

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline
error: failed to build archive at `/mnt/1tb_kingston/Tekmerion/target/debug/deps/libtekmerion-6952ce8b0c3a14e0.rlib`: failed to map object file: Cannot allocate memory (os error 12)
warning: `tekmerion` (lib) generated 129 warnings
error: could not compile `tekmerion` (lib) due to 1 previous error; 129 warnings emitted
cap.sh: group=1710515 rc=101 sampled_group_peak_rss_kb=5490836 max_process_vmhwm_kb=5483792 elapsed_s=41.937
rc=101
```

Scoped new binaries build (`cargo_build_new_bins.txt`); actual final lines and rc:

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin experiment_xcii655_generate_cmadd_variants --bin experiment_xcii664_generate_cmadd_variants --bin experiment_xcii666_generate_cmadd_variants --bin experiment_xcii669_generate_madd_variants --bin experiment_xcii672_generate_madd_variants --bin experiment_xcii655_run_sweep --bin experiment_xcii664_run_sweep --bin experiment_xcii666_run_sweep --bin experiment_xcii669_run_sweep --bin experiment_xcii672_run_sweep --bin experiment_xcii672_run_part_b --bin experiment_xcii684_recheck_reserve_scope
warning: `tekmerion` (lib) generated 129 warnings (run `cargo fix --lib -p tekmerion` to apply 64 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 7.05s
cap.sh: group=1718163 rc=0 sampled_group_peak_rss_kb=3124192 max_process_vmhwm_kb=3106488 elapsed_s=7.121
rc=0
```

### Tests (8 G cap, test profile env)

New integration target (`cargo_test_new.txt`) exact command and result:

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_7g_experiments_batch2
running 5 tests
test generator_missing_input_and_seed_refusals_match_python_fixtures ... ok
test sweep_refusals_match_python_fixtures ... ok
test sweep_plans_parse_output_and_manifests_match_python_fixtures ... ok
test generator_constants_and_helpers_match_python_fixtures ... ok
test xcii684_recheck_matches_python_document_and_stdout ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.92s
cap.sh: group=1719840 rc=0 sampled_group_peak_rss_kb=6720956 max_process_vmhwm_kb=347440 elapsed_s=10.504
rc=0
```

Existing relevant tests (`cargo_test_existing.txt`):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_7f_experiments_batch --test t11_131_0_1_inventory_foundation
Running tests/t11_131_0_1_inventory_foundation.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
Running tests/t11_131_7f_experiments_batch.rs
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
rc=0
```

Inventory library unit tests (`cargo_test_lib_inventory.txt`):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --lib port_inventory
running 6 tests
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 1307 filtered out; finished in 0.00s
rc=0
```

### Inventory

`port_inventory --write` (`port_inventory_write.txt`) and `--check`
(`port_inventory_check.txt`):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo run --offline --quiet --bin port_inventory -- --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=441062 markdown_bytes=50897
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
...
rc=0
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo run --offline --quiet --bin port_inventory -- --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=441062 markdown_bytes=50897
...
rc=0
```

### Tool demo matrix

Full command lines, byte lengths, raw stdout/stderr and hashes are in
`demo_matrix.txt` and `demo_matrix.json`. All 12 binaries were invoked:

| Binary | Demo cwd / args | rc | stdout sha256 | stderr sha256 |
|---|---|---|---|---|
| `experiment_xcii655_generate_cmadd_variants` | empty temp root | 2 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `96b6285c6fbcbe2bde212e4a5d3ea1ebbd599fcc51e1f748ef8ee3ff5dd9e531` |
| `experiment_xcii664_generate_cmadd_variants` | empty temp root | 2 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `7c7df9b19b81ea860d85d666dbbec3c3b0b4032f14eeddf11c05219554e435ab` |
| `experiment_xcii666_generate_cmadd_variants` | empty temp root | 2 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `cdb13581b6fdff7a8389414dad0fb29e5a5fc7901dea7c1711fcb8087659fc71` |
| `experiment_xcii669_generate_madd_variants` | empty temp root | 2 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `d657382ae693ade1d09485a02cd752fd42ef7f7a760953d2bbdff42222e836b4` |
| `experiment_xcii672_generate_madd_variants` | empty temp root | 2 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `cee4c40906cb80238ff46e55eed0356c638e047b3317dac7f7087c45ca3c8eae` |
| `experiment_xcii655_run_sweep` | fake-freeze root | 2 | `daced4d011728a162bb15467195ab317ba24fbe849d188747ad4f210872bbf93` | `70d38894071ba2b6cb448b42b1ce647b6326e3d9c31e7ab39e723bf136c40b6c` |
| `experiment_xcii664_run_sweep` | fake-freeze root | 2 | `f4ec564a66b704c7f15659d732830a2d5a9d511e2d1f5a2c718c221f4eb38e79` | `70d38894071ba2b6cb448b42b1ce647b6326e3d9c31e7ab39e723bf136c40b6c` |
| `experiment_xcii666_run_sweep` | fake-freeze root | 2 | `ab4077743a8e4de5a0098686538cfb9f0d8408db6279097c9af5a510e16f67c4` | `70d38894071ba2b6cb448b42b1ce647b6326e3d9c31e7ab39e723bf136c40b6c` |
| `experiment_xcii669_run_sweep` | manifest present, plan absent | 2 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `2ae771fbc624269a3510507cf241842a5d60ef3e63b4411616f0cf435aa1eefd` |
| `experiment_xcii672_run_sweep` | empty temp root | 2 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `0b97e9b7fc0a152a9ac58e9a5f46b56425176834159d2738d79fb6b22e8aed03` |
| `experiment_xcii672_run_part_b` | real repo, temp outputs | 2 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `3a3d38042094e266d5ffc126beb749ff6a5fadaa73af210e8c2a39be0ae4cff2` |
| `experiment_xcii684_recheck_reserve_scope` | real repo read-only | 0 | `3235d1dd37ca5e180221c6fd6f06fe240055938523088a258a313283422fe8d8` (equals `xcii684_stdout.txt`) | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |

The generator refusals in the table are the exact missing-input messages
(`missing input original cmadd source` / `missing input original madd source`)
with the demo temp root path. The XCII.684 stdout hash is the same as the
Python-recorded `xcii684_stdout.txt` (verify with `sha256sum` recorded in the
measurement directory); its document is the same as `xcii684_document.json`
(sha256 `2d9761cf8bc7cb56aa3ee69a8ee683248aaacef0205ba7e655afac0adab226f5`).

### Protected checks and diff

```
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ git --no-optional-locks diff --stat -- research/experiments tools dev research/axis-a
(empty)
$ git ls-files --others --exclude-standard '*.py'
(empty)
$ git --no-pager diff --stat
 research/rust-port-inventory.json           | 216 +++++++++++++++-------------
 research/rust-port-inventory.md             |  64 ++++-----
 research/rust-port-inventory.overrides.json |  90 ++++++++++++
 src/tools/mod.rs                            |  16 +++
 src/tools/port_inventory.rs                 |   5 +
 5 files changed, 261 insertions(+), 130 deletions(-)
```

New Rust files, tests, fixtures, measurements and this receipt are new
working-tree additions for orchestrator publication; see
`git_status_short.txt`.

### Receipt lint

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
```

## 4. Remaining blockers and next step

- **No real kernel/HOL sweep or full emitter-population run was performed** in
  this batch. Generator and sweep parity is proven on recorded Python fixtures
  for layout/query rewriting, mutation specs, prior digest dedupe, output
  parsing, plans, counters and manifest bytes; freeze-gate refusals are also
  proven. The full end-to-end assembler/emitter population runs require the
  frozen toolchain state matching each prototype's brief hashes and belong to
  a bounded, capped follow-up (T11.131.8 or later), not to this fixture run.
- **Full-crate `cargo build --offline` under the 8 G cap failed with an archive
  allocation error** (`cargo_build.txt`, rc=101). The scoped 12 binaries build
  cleanly under the same 8 G cap with `CARGO_PROFILE_DEV_CODEGEN_UNITS=16`
  (`cargo_build_new_bins.txt`, rc=0), and all focused tests pass. A future full
  crate build should use the same bounded codegen-units setting or an approved
  higher cap; this was not silently retried here.
- Next inventory batch: continue the remaining pending `research/experiments`
  scripts (for example XCII.691/692/703/704/708/710/712/713 and receipt
  measurement scripts) and then address T11.131.8 Python-test retirement and
  deletion gating.
