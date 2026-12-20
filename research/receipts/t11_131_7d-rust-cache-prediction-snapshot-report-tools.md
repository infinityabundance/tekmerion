# T11.131.7d — Native Rust cache, prediction, counterexample, snapshot, evidence, repair-ledger and sealed-report tools

- **Task:** T11.131.7d. Fourth named batch of `T11.131.7` native Rust ports:
  eight tools ported with recorded parity fixtures and tests
  (`instruction_sim_cache`, `lemma_cache`, `engine_prediction`,
  `concrete_counterexample`, `math_state_snapshot`, `current_evidence`,
  `pending_repair_ledger`, `sealed_report`). `math_state_snapshot` is native
  end-to-end (policy/prohibited-table/image-pin validation, content-addressed
  objects and snapshots, create/branch/rollback/merge transition replay, diff,
  restore trust fence/isolation/scratch/firing control, cold replay, demo
  fixtures, `validate-policy` and `bench` CLI). The remaining `T11.131.7`
  entries keep exact `pending` blockers in
  `research/rust-port-inventory.overrides.json`; no parity is claimed for
  pending files.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `8dcecae9`. Changes remain in the working tree for orchestrator
  publication.
- **Language:** Rust only. No new `.py` file is added and no Python source is
  modified or deleted; the native binaries invoke no Python runtime. Fixtures
  under `tests/fixtures/t11_131_7d/` are plain JSON/Markdown/text/CSV/source
  copies; they contain no `.py`/`.pyc` files and no answer/query text.
- **Measurement directory:** `research/receipts/t11_131_7d-measurements/`.
  Fixture tree summary (`fixture_sizes_and_sha256.txt`): `file_count 208`,
  `total_bytes 861614`, `max_file pending_repair/expected_report.json 248930`,
  `limit_bytes 8388608`, `over_limit_count 0`, `python_files_count 0`.
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines;
  `git status --short -- TODO.md research/todo-* research/axis-a
  research/decisions tools/*.py tools/bridge*.ml` is empty (`protected_status_bytes=0`;
  `baseline_and_protected_paths.txt`). No protected ledger, pinned
  baseline/threshold, decision, frozen sealed evidence, historical
  receipt/measurement, TODO file, proof/bridge source, Python file or answer
  text was touched. The pending-repair binary reads committed answer/query
  files exactly as the Python prototype does (hashes, sizes and identifier
  line numbers only; no answer text is emitted or stored in fixtures).

## 1. Files added / changed

Native Rust modules under `src/tools/` (7 new plus 1 extended):
`concrete_counterexample.rs`, `engine_prediction.rs`,
`instruction_sim_cache.rs`, `lemma_cache.rs`, `math_state_snapshot.rs`,
`pending_repair_ledger.rs`, `sealed_report.rs`; `current_evidence.rs` extended
with the full replay/audit/evidence-bundle/self-test CLI while preserving the
T11.131.2b evidence-bound subset API.

Shared foundation touched minimally:
- `src/tools/instruction_sim_core.rs` — `Effect::new` exposed `pub(crate)` for
  the native cache measurement port.
- `src/tools/answer_self_containment.rs` — `walk_files` now skips dot-prefixed
  entries while expanding allowlist globs, matching Python `glob` with
  `include_hidden=False` (the Python prototype therefore never rejects fixture
  trees under `.bench`; the Rust port now agrees).
- Existing shared helpers reused without new dependencies: `py_json.rs`
  (Python-compatible JSON, canonical/pretty rendering), `json.rs`, `csv.rs`,
  `sha256.rs`, `gov_util.rs`, `measurement_regex.rs`, `measurement_util.rs`,
  `big_math.rs`, `answer_self_containment.rs`.

Native Rust binaries under `src/bin/` (8 new):
`concrete_counterexample`, `engine_prediction`, `instruction_sim_cache`,
`lemma_cache`, `math_state_snapshot`, `pending_repair_ledger`, `sealed_report`,
`current_evidence`.

Wiring and inventory fixed point:
- `src/tools/mod.rs` — module declarations for the new modules.
- `src/tools/port_inventory.rs` — caller-scan excludes for the T11.131.7d
  receipt, measurements, test and fixture tree.
- `research/rust-port-inventory.overrides.json` — the eight scoped files marked
  `ported` with this receipt and parity notes; remaining `T11.131.7` files
  retain exact `pending` blockers.
- `research/rust-port-inventory.json` / `.md` regenerated with
  `port_inventory --write`; `port_inventory --check` is clean
  (`port_inventory_write_check.txt`). Counts after regeneration
  (`inventory_status_counts.txt`): `files 322`,
  `status_counts {'pending': 211, 'ported': 111}`; the eight T11.131.7d entries
  all report `ported`.

Tests and recorded fixtures:
- `tests/t11_131_7d_cache_prediction_snapshot_report_tools.rs` — 10 integration
  tests covering the eight ported tools, Python-recorded fixture parity,
  refusal/error paths, snapshot library lifecycle/tier-policy/merge/rollback/
  firing-control/scratch/environment/tamper checks, template/smoke guards, and
  fixture hygiene. No Python is invoked; write-mode tests use temporary
  directories/copies only; no HOL/kernel/proof build, network or protected path
  is touched.
- `tests/fixtures/t11_131_7d/` — 208 fixture files, 861,614 B total, largest
  248,930 B. Compact Python-recorded outputs cover every ported CLI plus a
  temporary-input-root recipe for `pending_repair_ledger` (the ~5.9 MB input
  copy is built from committed files at test time in `/tmp` rather than
  committed; committed fixtures include the expected 248,930 B JSON and
  52,135 B Markdown outputs). No answer text is copied.

## 2. Ported modules and parity

| Python source | Native Rust owner | Parity / boundary |
|---|---|---|
| `tools/instruction_sim_cache.py` | `src/tools/instruction_sim_cache.rs` + `src/bin/instruction_sim_cache.rs`, using `instruction_sim_core.rs` | Native context/manifest, object measurement over the committed ARM/x86 `bignum_add.o` ELF fixtures, development/sealed modes, per-pass and totals aggregation, equality against uncached simulation, missing-object rc=3 and `passes >= 1` refusal. `context`, `measure_dev` and `measure_sealed` stdout/stderr/rc match Python byte-for-byte; `measure_bad_passes` rc=3/stderr matches; `measure_missing_object` rc=3/stderr matches after normalising the repository absolute path prefix. `measure_bad_arch_opt` rc=2/stdout=empty are preserved, but the Rust CLI prints a compact argparse-style error line rather than the full Python usage block; this is the one documented text difference. |
| `tools/lemma_cache.py` | `src/tools/lemma_cache.rs` + `src/bin/lemma_cache.rs` | Native context, content-addressed lemma cache identity/payload storage, recheck graph validation, cold/warm cache reuse, changed-node L1/L3 invalidation, `--admit-only` affected-node refusal, unknown-node and cycle refusals, demo mode. All 8 recorded scenarios (`context`, `recheck_cold`, `recheck_warm`, `recheck_changed_L3`, `recheck_changed_L1`, `recheck_unknown_changed`, `recheck_cycle`, `demo`) match stdout/stderr/exit code; deterministic cases are byte-identical and `demo` is compared after explicitly normalising the four `elapsed_s` wall-clock fields. |
| `tools/engine_prediction.py` | `src/tools/engine_prediction.rs` + `src/bin/engine_prediction.rs` | Native prediction-log validation/append, evidence hash/size checks, duplicate/timestamp/secret/missing-evidence refusals, calibration report JSON/Markdown, `--write`/`--check`/stdout modes and 75-case internal prediction/calibration surface. Recorded `validate`, `report_write`, `report_check`, `report_stdout` outputs match Python byte-for-byte; a fresh CLI predict+outcome flow matches Python log bytes and both stdout lines; all four refusal fixtures (duplicate prediction id, missing timezone, secret material, missing evidence) match exact stderr/rc=1. |
| `tools/concrete_counterexample.py` | `src/tools/concrete_counterexample.rs` + `src/bin/concrete_counterexample.rs` | Native ARM64 straight-line instruction semantics and emulator, add-mod-Mersenne task variants/references, alias modes, bounded search, greedy minimisation, Python-compatible MT19937 (`init_by_array`) for deterministic random cases, demo scenarios and benchmark. All 11 recorded cases (correct, missing_carry, interleaved, no_reduction, alias_modes, max_cases, no_minimize, bad_variant, bad_width, demo, benchmark) match exit codes and exact stderr; JSON stdout matches after explicitly normalising volatile timing fields `elapsed_ms`, `detection_ms`, `minimization_ms`, `total_ms`, `min_ms`, `median_ms`, `mean_ms`, `p95_ms`, `max_ms` (null preserved). Refusal stdout (`bad_variant`) is also byte-identical without normalisation. |
| `tools/math_state_snapshot.py` | `src/tools/math_state_snapshot.rs` + `src/bin/math_state_snapshot.rs` | Native policy validation, acceleration-policy prohibited theorem/module/file/token/provenance scanner, prohibited theorem table verification, sealed-clean meta/manifest hash+freeze/build-input pins, canonical JSON objects, immutable 0444 writes and hash checks, nine-layer snapshot manifests, create/branch/rollback/three-way merge with proof-carrying transition sidecars and deterministic replay, diff, state record/digest, restore trust fence (metadata/tier/task/worker/trusted-run/kernel-fingerprint/parent-state-immutability), environment/fd/scratch isolation, firing control (periodic/force/fail-closed), cold-replay verdicts, demo fixtures, `validate-policy` and `bench` CLI. `validate-policy` matches Python byte-for-byte; bench report matches Python structurally and by canonical JSON after explicitly normalising timing fields (`median_ms`, `mean_ms`, `min_ms`, `max_ms`, `cold_vs_restored_speedup_multiplier`, `restore_over_cold_ratio`) with identical snapshot digest `d4b9fbf4…`, state digest `4f5293d5…`, firing-match true and report byte length 4,044 B; bad-argument refusal rc=3/stderr matches. Library tests exercise create/restore obligation ordering, branch/diff/merge/conflict, rollback, sealed tier ephemeral/previous-run refusals, prohibited flag/token refusals, firing-control failure, scratch/environment refusals and tampered transition refusal. The preserved `honest_scope.note` text still names the Python prototype for output-shape parity; the binary itself requires no Python. |
| `tools/current_evidence.py` | extended `src/tools/current_evidence.rs` + `src/bin/current_evidence.rs` | Native replay fold/extensions validation, accepted-task coverage loading, frozen target/engine/kernel identities, evidence-bundle certificate joins, `--out` atomic audit JSON, `--check`, `--replay`/`--coverage`/`--frozen` paths, rejection/missing handling and 75-case self-test. Python-recorded `--self-test` (76 output lines), default summary (`BASE_ROWS 279`, `EVENTS_APPLIED 165`, `REJECTIONS 0`, `ACCEPTED_TASKS 279`, `RESOLVED_IDENTITIES 279`, `MISSING 0`), `--out` stdout and identical 69,831-byte audit JSON, missing-task rc=1 case and missing replay/coverage rc=2 refusals match byte-for-byte (OSError text formatted like Python). The earlier evidence-bound subset API is unchanged. |
| `tools/pending_repair_ledger.py` | `src/tools/pending_repair_ledger.rs` + `src/bin/pending_repair_ledger.rs`, using `answer_self_containment.rs` | Native coverage/scanner/status/refusal loading and cross-checks, live answer scan via shared native scanner, identifier occurrence-line extraction, emitter source declaration/literal/dynamic provenance scan over `emit.rs`/`shift_ir.rs`, origin scoring/ambiguity refusal, name/template group summaries, repair strategies/history, dry-run raw-mutation guard, sanctioned-repair guard, JSON (`indent=1`, sorted) and Markdown rendering, `--root`/`--write`/`--check`/protected-target CLI. Default summary and live `--check` match recorded Python outputs exactly; `--write` into a temporary input root produces JSON and Markdown byte-identical to the Python-recorded/committed 248,930 B and 52,135 B outputs; `--check` on the written copy matches; protected-target, missing-coverage, scanner-coverage-mismatch, scanner-schema-mismatch, missing-report drift and modified-Markdown drift cases match exact rc/stdout/stderr; API guard messages (`refuse_raw_mutation`, `require_sanctioned_repair`, `verify_dry_run_plan` answer/coverage/row-not-pending) match Python-recorded strings. The `answer_self_containment.rs` glob hidden-entry fix above is required for parity with Python allowlist loading. |
| `tools/sealed_report.py` | `src/tools/sealed_report.rs` + `src/bin/sealed_report.rs` | Native sealed-pilot/population-2 CSV, census, coverage cross-checks, population-3 plan validation, deterministic JSON/Markdown report writer and fail-closed data errors. Fixture-root `--json-out`/`--md-out` output matches the committed Python JSON (46,264 B) and Markdown (21,449 B) byte-for-byte with rc=0; summary lines match Python (`populations=2 targets=47 emitted=0 refused=47 crashed=0 expectation_correct=0`, `generated_from=668340c7…`). A mutated `emitted`-without-answer row refuses with rc=2 and exact `DATA_ERROR` stderr, writing no output files. |

Shared boundary: all paths remain argument/root-confined; tests operate on
temporary files/copies; no sealed evidence, real answer/coverage edit, proof
build, network, or protected path is touched by the Rust binaries or tests. No
Python runtime dependency is added.

## 3. Remaining blockers and next step

`research/rust-port-inventory.json` reports `files 322`,
`status_counts {'pending': 211, 'ported': 111}`
(`inventory_status_counts.txt`). All eight T11.131.7d scoped entries are now
`ported`; remaining `T11.131.7` entries (outside this batch, e.g. remaining
`dev/` prototypes and other `T11.131.7` rows marked `pending` in the inventory)
keep their exact `pending` blockers in
`research/rust-port-inventory.overrides.json`. No parity is claimed for any
pending file. Next step: continue the remaining `T11.131.7` pending rows from
`research/rust-port-inventory.json` in the same native-only pattern (shared
`py_json`/`gov_util` helpers, Python-recorded fixtures, focused integration
tests, inventory regen/check, receipt + measurements).

## 4. Literature consulted

External references were fetched on 2026-12-20 with the agent `fetch` tool
(`literature_fetch.txt`; no external file was copied into the repository and
no proof/benchmark claim depends on them):

- Content-addressable storage —
  <https://en.wikipedia.org/wiki/Content-addressable_storage> (content hashed
  to a unique key; identical content maps to the same key and any byte change
  produces a new key — background for content-addressed snapshot
  objects/snapshots/transitions and digest binding; fetch reported
  `oldid=1389040001`).
- Wilson score interval —
  <https://en.wikipedia.org/wiki/Wilson_score_interval> (redirects to
  <https://en.wikipedia.org/wiki/Binomial_proportion_confidence_interval#Wilson_score_interval>;
  binomial proportion confidence interval used by prediction/calibration
  scoring; fetch reported `oldid=1388356742`).

These are background references only; parity is against the local Python
prototypes and committed fixtures only.

## 5. Actual commands and outputs

### Memory and build

`free -g` before builds/runs (`free_g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          53          66           0           6          71
Swap:            125         122           2
```

Build of the eight new binaries plus `port_inventory` under the 8 G cap
(`cargo_build_bins.txt`; memory preflight satisfied, 71 G available):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin instruction_sim_cache --bin lemma_cache --bin engine_prediction --bin concrete_counterexample --bin math_state_snapshot --bin current_evidence --bin pending_repair_ledger --bin sealed_report --bin port_inventory
warning: `tekmerion` (lib) generated 99 warnings (run `cargo fix --lib -p tekmerion` to apply 45 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 0.00s
cap.sh: group=3946603 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
rc=0
```

The matching earlier build/test invocations that compiled the new library and
binary/test targets also ran one heavy process at a time under
`tools/cap.sh --timeout 900 8G` with
`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16` (and
`CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0` for tests); full build/test logs are in
`cargo_build_bins.txt`, `cargo_test_new.txt` and
`cargo_test_existing_relevant.txt`.

### Inventory

`port_inventory_write_check.txt`:

```
$ ./target/debug/port_inventory --write
rc=0
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=414961 markdown_bytes=51001
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
$ ./target/debug/port_inventory --check
rc=0
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=414961 markdown_bytes=51001
```

### Tests

New integration tests (`cargo_test_new.txt`), 10 passed / 0 failed, under the
8 G cap and low-memory test profile:

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_7d_cache_prediction_snapshot_report_tools -- --test-threads=1
rc=0
running 10 tests
test concrete_counterexample_parity ... ok
test current_evidence_parity ... ok
test engine_prediction_cli_parity_and_refusals ... ok
test fixtures_are_compact_and_contain_no_python ... ok
test instruction_sim_cache_parity ... ok
test lemma_cache_parity ... ok
test math_state_snapshot_cli_parity ... ok
test math_state_snapshot_library_lifecycle_and_refusals ... ok
test pending_repair_ledger_cli_api_parity ... ok
test sealed_report_parity_and_data_error ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.02s
```

Existing relevant tests (`cargo_test_existing_relevant.txt`), same cap/profile,
rc=0:

```
Running tests/t11_131_0_1_inventory_foundation.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
Running tests/t11_131_2b_evidence_dimensions.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 13.19s
Running tests/t11_131_7a_arithmetic_experiment_tools.rs
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.57s
Running tests/t11_131_7b_report_benchmark_tools.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.48s
Running tests/t11_131_7c_arithmetic_lattice_policy_tools.rs
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.82s
Running tests/t11_131_0_1_inventory_foundation.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
Running tests/t11_131_6a_corpus_sealed_tools.rs
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.62s
Running tests/t11_131_6b_mutation_sealed_tools.rs
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
Running tests/t11_131_6c_remaining_tools.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
```

### Parity demos

`parity_demos.txt` records actual native-binary commands, outputs, exit codes
and SHA-256/cmp checks on read-only fixtures and temporary outputs. Selected
actual lines:

```
sealed_report: populations=2 targets=47 emitted=0 refused=47 crashed=0 expectation_correct=0
sealed_report: generated_from=668340c731d36ac2e96c0e4967c8e05414dfaec90a207a76beb32dc8a00f7478
cmp expected json: identical
cmp expected md: identical
sha256sum sr.json = de549d07b6d24fc900ba22301f49cbc5725e59e7eb036e35ab779ec9c541cf09
sha256sum sr.md   = 4340999625804be27f16366e3f75823aa242716a3d0422c2f2c53e436115211b
engine_prediction: OK records=7 predictions=4 outcomes=3 head_sha256=6765df92abe9e2e25d00c71267a397b4168bbee00e1e95dbd86ddf8e8234a265
engine_prediction: wrote calibration.json (14961 bytes) and calibration.md (3074 bytes) prospective_scored=2 retrospective_scored=1 outcome_correct=1/2
written json identical
written md identical
concrete_counterexample search --width 1 --variant missing_carry rc=2; refusal stdout/stderr identical
instruction_sim_cache context/measure_dev stdout identical; missing object rc=3 with object-not-found stderr
lemma_cache context/recheck_cold/recheck_warm stdout identical
current_evidence --self-test stdout identical (76 lines); default; --out stdout + audit json identical
math_state_snapshot validate-policy stdout identical
math_state_snapshot bench: snapshot=d4b9fbf40365fc77a25e6af20fa6468f727bfd9542390ed960f4d21d5f5c55b9 ... firing_match=True state_digest=4f5293d5eadd399f032fd35b85d3c68338c3758f5d238e0a03d936391d0079cb
pending_repair_ledger: pending_repair_rows=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 official_coverage=279/898 strict_eligible=0
pending_repair_ledger: OK pending_repair_rows=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 official_coverage=279/898 dry_run_unchanged=true
pending_repair_ledger: wrote research/axis-a/self-containment-pending-repair.json (248930 bytes), research/axis-a/self-containment-pending-repair.md (52135 bytes); pending_repair_rows=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 official_coverage=279/898
written json identical to Python fixture (248930 bytes)
written md identical to Python fixture (52135 bytes)
```

### Receipt lint and diff

`python3 tools/receipt_lint.py` (`python_receipt_lint.txt`) exited 0 with
`0 offender(s)` and the 12 pre-existing corrected receipts (full output in the
measurement file). `git diff --stat` (`git_diff_stat.txt`):

```
 research/rust-port-inventory.json           |   86 +-
 research/rust-port-inventory.md             |   28 +-
 research/rust-port-inventory.overrides.json |   48 +-
 src/tools/answer_self_containment.rs        |    9 +
 src/tools/current_evidence.rs               | 1213 ++++++++++++++++++++++++++-
 src/tools/instruction_sim_core.rs           |    2 +-
 src/tools/mod.rs                            |    7 +
 src/tools/port_inventory.rs                 |    4 +
 8 files changed, 1315 insertions(+), 82 deletions(-)
```
