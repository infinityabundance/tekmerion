# T11.131.9 — Port verification and regression gates

- **Task:** T11.131.9 (P0) — deterministic parity matrix, benchmark parity,
  frozen-oracle parity, full capped offline Rust test suite and regression
  gates for the retired Python port.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `d8aa70e20436c99a97b51c06a948e5132170c5e6`.
- **Language:** Rust, JSON and Markdown only for new/edited files. No `.py` file
  was created, edited, renamed or deleted; the 12 frozen reference oracles in
  `research/rust-oracle-manifest.json` remain byte-identical.
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines;
  `git status --porcelain -- '*.py'` is empty; no `.bench/s2n-bignum/*/proofs`,
  `.bench/ml_files`, `.bench/toplevel-thms/*.ml` or answer text path was opened,
  listed or modified. The temporary native consistency directory was under
  `.bench/t11_131_9_bench_check` and was removed after the check.
- **Changes:** present in the working tree for orchestrator verification and
  publication. No commit, push, amend, branch switch or branch creation was
  performed.
- **Repository state** (`research/receipts/t11_131_9-measurements/receipt_state.txt`):

```text
base=d8aa70e20436c99a97b51c06a948e5132170c5e6 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 0. Files added / regenerated

New native implementation and gate:

- `src/tools/port_parity.rs` — deterministic native-derived parity matrix
  generator/validator; derives acceptance rows from the freshness-checked
  `port_acceptance::check_acceptance`, the committed acceptance matrix,
  inventory, overrides, per-port receipts, acceptance test references, frozen
  oracle manifest and replay report, deletion ledger and T11.132.7 benchmark
  report. No Python is invoked.
- `src/bin/port_parity.rs` — CLI (`--root DIR --write | --check | --json`).
- `src/tools/mod.rs` — declares `port_parity`.
- `schemas/tekmerion.port-parity.v1.json` — additive schema
  (`tekmerion.port-parity/1`).
- `tests/t11_131_9_port_parity.rs` — bounded native gate test (fixture
  classification/determinism/schema/stale-acceptance refusal; real repository
  inventory/acceptance/oracle/benchmark/schema/no-Python checks).

Generated evidence and matrices:

- `research/receipts/t11_131_9-parity-matrix.json` (1,016,564 bytes) and
  `research/receipts/t11_131_9-parity-matrix.md` (69,665 bytes).
- `research/receipts/t11_131_9-measurements/` — actual command outputs, oracle
  replay artifacts, full-suite logs (split into two parts under 8 MiB),
  per-target failure reproductions, benchmark native consistency check and
  gate captures.
- `research/rust-port-inventory.json` / `.md`,
  `research/rust-port-acceptance-matrix.json` / `.md`,
  `tests/t11_134_8_support/schema_baseline.json` — regenerated for the new
  files and schema (52 schemas).

## 1. Deterministic parity matrix

Generator command and actual output:

```text
$ target/debug/port_parity --root . --write
PORT_PARITY_WRITE_OK rows=322 byte_identical=61 json_bytes=1016564 markdown_bytes=69665
wrote ./research/receipts/t11_131_9-parity-matrix.json and ./research/receipts/t11_131_9-parity-matrix.md
```

### Design

- Inputs are committed evidence only: inventory, overrides, the
  freshness-checked acceptance matrix (via `port_acceptance`), per-port
  receipts and their acceptance-test references, `research/rust-oracle-manifest.json`
  with verified freeze, the T11.131.9 replay report, the deletion ledger and
  `research/receipts/t11_132_7-consolidated-benchmark.json`.
- Each of the 322 rows records the historical Python path, historical
  digest/bytes/lines/category, native Rust owner and owner paths, receipt and
  evidence paths, fixture/test references, parity class and reason,
  deterministic-ordering/refusal-class/exit-code markers where recorded,
  acceptance criteria carried from the acceptance matrix, benchmark parity,
  frozen-oracle replay fields and retired/frozen state.
- Parity classes are conservative and precedence-ordered: a recorded
  limit/deferred/divergence marker is `partial/limit`; test/fixture ports that
  are Rust-only are `structural-only`; normalised comparisons are
  `timing-normalised` or `display/normalised`; an explicit canonical comparison
  is `canonical-normalised`; only an explicit byte-level marker with no
  normalisation/limit is `byte-identical`; a recorded fixture/output match
  without an explicit byte-level statement is `fixture-match`; frozen oracles
  with a passing real-repository replay are `frozen-oracle-replay`. No
  byte-identical claim is made where only normalised, structural, fixture-match
  or limited evidence is recorded.
- `subsystem_summary` and `phase_summary` include all nine class counts plus
  files/ported/retired/pending/frozen/benchmark workload counts. Gaps are
  explicit: subsystems without byte-identical evidence, rows with recorded
  limits, test-only ports, missing target owner paths, frozen oracles excluded
  from real-repository replay or with failed replay cases, and rows without a
  direct benchmark workload.

### Summary counts (derived from the matrix)

- Inventory/acceptance rows: **322**; ported: **12**; retired: **310**;
  pending: **0**; frozen oracle references retained: **12**; deletion-ledger
  entries: **310**; subsystems: **10**; phases: **7**.
- Recorded evidence markers: deterministic-ordering **70**, refusal-class
  **240**, exit-code **90**, fixture evidence **206**.
- Direct T11.132.7 benchmark workloads mapped to rows: **7**; rows without
  byte-identical evidence: **261**.

| parity class | rows |
|---|---:|
| `byte-identical` | 61 |
| `canonical-normalised` | 0 |
| `timing-normalised` | 8 |
| `display/normalised` | 10 |
| `fixture-match` | 55 |
| `structural-only` | 98 |
| `frozen-oracle-replay` | 7 |
| `partial/limit` | 83 |
| `not-recorded` | 0 |
| **total** | **322** |

### Subsystem summary

| subsystem | files | ported | retired | frozen | byte-identical | frozen-replay | fixture-match | structural-only | normalised | partial/limit | benchmark workloads |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `arithmetic-proof-experiments` | 105 | 2 | 103 | 2 | 24 | 1 | 20 | 16 | 13 | 40 | 1 |
| `corpus-mutation-sealed` | 65 | 10 | 55 | 10 | 15 | 6 | 22 | 1 | 0 | 16 | 6 |
| `dev-prototypes` | 13 | 0 | 13 | 0 | 8 | 0 | 1 | 0 | 2 | 2 | 0 |
| `discovery` | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 |
| `evidence-benchmark` | 3 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 3 | 0 |
| `governance` | 12 | 0 | 12 | 0 | 5 | 0 | 5 | 0 | 0 | 2 | 0 |
| `measurement` | 12 | 0 | 12 | 0 | 5 | 0 | 4 | 0 | 0 | 2 | 0 |
| `reference-api` | 9 | 0 | 9 | 0 | 3 | 0 | 3 | 0 | 2 | 1 | 0 |
| `research-artifacts` | 2 | 0 | 2 | 0 | 1 | 0 | 0 | 0 | 1 | 0 | 0 |
| `tests` | 100 | 0 | 100 | 0 | 0 | 0 | 0 | 81 | 0 | 19 | 0 |

(The generated Markdown has the full subsystem and phase tables with all nine
class columns; counts above sum to 322.)

### Honest gaps recorded by the matrix

- Subsystems without byte-identical evidence: `discovery`,
  `evidence-benchmark` (3 rows).
- Rows with a recorded limit/deferred/divergence: **83** (paths in matrix JSON);
  rows with no explicit recorded comparison: **0**.
- Rust-only test/fixture ports for retired Python: **119** (paths in matrix
  JSON; includes the 100 `tests` subsystem rows and test-named rows elsewhere).
- Rows whose recorded target Rust owner path is missing: **10**
  (`research/dev-corpus/ct-loop/gen_loop_select.py`,
  `research/dev-corpus/mont/gen_layout.py`,
  `research/experiments/xcii678/classify_reserve.py`,
  `research/experiments/xcii678/test_classify_reserve.py`,
  `research/experiments/xcii691/test_generator.py`,
  `research/experiments/xcii692/test_generator.py`,
  `research/experiments/xcii694/test_classifier.py`,
  `research/experiments/xcii704/test_generator.py`,
  `research/experiments/xcii712/test_classifier.py`,
  `research/experiments/xcii713/test_report.py`).
- Frozen oracles excluded from real-repository replay (read answer text):
  `tools/answer_self_containment.py`, `tools/proof_access.py`,
  `tools/self_containment_replay.py`.
- Frozen oracles with failed replay cases: `tools/redteam_corpus.py`,
  `tools/redteam_pipeline.py` (see section 3).
- Rows without a direct T11.132.7 benchmark workload: **315**; non-frozen rows
  without byte-identical evidence: **249**.

## 2. Benchmark parity

Source of benchmark evidence: the committed T11.132.7 report
`research/receipts/t11_132_7-consolidated-benchmark.json` (and `.md`, raw
measurements under `research/receipts/t11_132_7-measurements/`). No Python
prototype was re-run by this task.

| workload | equivalence/status | Python warm median ms | Native warm median ms | Python/Native |
|---|---|---:|---:|---:|
| `sealed_report` | matched-byte-identical | 44.5 | 27 | 1.648148 |
| `self_containment_status` | matched-byte-identical | 39.5 | 27 | 1.462963 |
| `select_sealed_targets` | matched-byte-identical | 1921 | 22775 | 0.084347 |
| `classify_sealed_targets` | matched-byte-identical | 120 | 129 | 0.930233 |
| `reserve_populations_live` | matched-byte-identical | 43.5 | 42 | 1.035714 |
| `redteam_corpus` | matched-canonical-decision | 522 | 226 | 2.309735 |
| `redteam_pipeline` | matched-canonical-decision | 2307.5 | 1124 | 2.052936 |

Excluded in the report: `native_certificate_verify` (no prior Python
certificate-verification CLI baseline). The report records the debug
`target/debug` build as conservative; no optimized release timing is claimed.

`consolidated_bench` has no validate-only/native-only mode, so it was not
re-run with Python. Instead the native side of the five deterministic
equivalence workloads was rerun sequentially under `tools/cap.sh --timeout 120
4G` with temporary output paths under `.bench/t11_131_9_bench_check` and
compared with the committed T11.132.7 native artifacts (`cmp -s`). All exit
codes were 0 and all comparisons returned 0:

```text
$ cat research/receipts/t11_131_9-measurements/benchmark_native_consistency.txt
Native-side consistency check of committed T11.132.7 equivalence artifacts (no Python invoked)
cap=4G timeout=120s; outputs written under .bench/t11_131_9_bench_check (temporary, git-ignored) and compared to committed equivalence/native.*
sealed_report rc=0
sealed_report json equal_rc=0
sealed_report md equal_rc=0
self_containment_status rc=0
self_containment_status json equal_rc=0
self_containment_status md equal_rc=0
select_sealed_targets rc=0
select_sealed_targets out equal_rc=0
classify_sealed_targets rc=0
classify_sealed_targets out equal_rc=0
reserve_populations_live rc=0
reserve_populations_live stdout equal_rc=0
```

This is a native artifact consistency check; it is not a new Python comparison.
The two red-team workloads compare canonical decision records rather than raw
bytes (documented in T11.132.7), so they were not part of the byte comparison.

## 3. Frozen oracle parity

Freeze verification (the 12 frozen oracles were not modified):

```text
$ target/debug/oracle_parity --verify-freeze --root .
... 12 ORACLE_FREEZE_OK lines ...
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=e40656818fd5355382393e903e646dca26f7629abe6d03f592b2ea1492354523 manifest_bytes=8551 oracles=12 bytes=569080
rc=0
```

Full output: `research/receipts/t11_131_9-measurements/oracle_verify_freeze.txt`.

The 47-case recorded-input differential replay was run against the frozen
oracles with a temporary work directory, under the cap (`8G`, timeout 1800):

```text
$ tools/cap.sh --timeout 1800 8G -- target/debug/oracle_parity --replay --root . \
  --out-json research/receipts/t11_131_9-measurements/oracle_parity_replay.json \
  --out-md research/receipts/t11_131_9-measurements/oracle_parity_replay.md \
  --ledger research/receipts/t11_131_9-measurements/oracle_parity_ledger.json \
  --raw-dir research/receipts/t11_131_9-measurements/oracle_replay_raw \
  --work-dir <temporary-dir>
cap.sh: preflight memory available_gb=99 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: group=1607597 rc=1 sampled_group_peak_rss_kb=241728 max_process_vmhwm_kb=316740 elapsed_s=41.918
```

Actual replay summary (`oracle_parity_replay.json`):

```json
{
  "byte_identical_cases": 45,
  "cases_failed": 2,
  "cases_passed": 45,
  "cases_total": 47,
  "decision_canonical_cases": 0,
  "mismatches": 6,
  "redteam_diff_entries": 0,
  "reserve_pair_cases": 35,
  "reserve_pair_refused": 28,
  "reserve_pair_valid": 7
}
```

**Failure analysis (blocker, reported honestly):** the two failing cases are
`redteam_corpus` and `redteam_pipeline`. Their frozen Python oracles exit with
rc=1 while the native binaries exit 0. The frozen oracles' recorded stderr is a
`ModuleNotFoundError: No module named 'evidence_dimensions'` because
`tools/evidence_dimensions.py` was retired and deleted in the T11.131.8
deletion ledger. The native side remains rc=0; the frozen oracle is retained
byte-identically but cannot replay its Python attacks without the deleted
module. Per the task constraint, no Python file was recreated or fetched and no
frozen oracle was edited. This is reflected in the matrix: the two rows are
`partial/limit` with `frozen_oracles_with_failed_replay`, and the
`frozen-oracle-replay` class has 7 rows. The other 45 cases pass byte-identically
(including the 35 reserve-pair cases: 7 valid, 28 refused identically). Full
mismatch ledger: `oracle_parity_replay.md`; raw outputs:
`oracle_replay_raw/`.

## 4. Full Rust test suite (capped, offline, `-j1`)

Command (one process at a time; `-j1`; test profile kept low-memory):

```text
$ tools/cap.sh --timeout 3300 8G -- env \
    CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 \
    CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 \
    CARGO_PROFILE_TEST_OPT_LEVEL=0 \
    cargo test --offline -j1 --no-fail-fast
cargo_test_exit=101
cap.sh: group=1637206 rc=101 sampled_group_peak_rss_kb=3179292 max_process_vmhwm_kb=3127924 elapsed_s=692.642
```

Memory before the run (`free_g_before_tests.txt`): available 101 GiB (`free -g`
total 125, used 24, free 96, buff/cache 5). Memory after: available 99 GiB
(`free_g_after_tests.txt`). No cap refusal or OOM occurred. The full log
(10,238,328 bytes) was split at a line boundary into
`cargo_test_full_part00` (5,228,592 bytes) and `cargo_test_full_part01`
(5,009,736 bytes) to stay below the 8,388,608-byte blob limit.

Totals from `cargo_test_full_summary.tsv` (479 test-target result lines:
478 binaries/unit targets plus doc-tests):

```text
TOTAL	FAILED	4342	18	9	0	479
```

So the suite reported **4342 passed, 18 failed, 9 ignored**. All 10 failing
targets were reproduced individually (failure logs under
`research/receipts/t11_131_9-measurements/failures/`). Every failure is
pre-existing at base HEAD `d8aa70e`; none is in a file added or modified by
T11.131.9 and none was caused by T11.131.9. `git diff --name-only HEAD` contains
only the T11.131.9 files and regenerated inventories/matrices.
No existing test was weakened and no pre-existing production behaviour was changed.

| failing target | result | exact cause / evidence |
|---|---|---|
| `--lib` (6 failures: 1343 passed) | 5 `config` tests + `research_dashboard::extract_refs` | Config `sample()` omits `TEKMERION_ASCII` and other variables added to `ENV_VARS`/`ALL_ENV_VARS` in `bb2a31dd` (T11.131.2a); `declared_binary_vars_match_the_source` also finds source `TEKMERION_*` reads absent from `ENV_VARS` (e.g. `TEKMERION_ADJUDICATOR`, `TEKMERION_BIN`, `TEKMERION_CAP_LEDGER`, `TEKMERION_EXPERIMENT`, `TEKMERION_MANIFEST`, `TEKMERION_OUT_ROOT`, `TEKMERION_REPO_ROOT`, ...). This is already documented as pre-existing in `research/receipts/t11_130_15-interactive-tree-themes-pty.md` (honest gaps / notes) and `research/receipts/t11_131_2a-reference-api-core.md` lines 219-223; `t11_130_15-measurements/config-unit-tests.log` records the same failures. `research_dashboard::extract_refs` regex in `src/tools/research_dashboard.rs` lacks `XCII` (only `RV|XC|POLY|LXXXVII|TELOS`), so `XCII.7` is not extracted; the file/test were added by `61bbf8ab` (T11.131.3). |
| `checker_independence` (3 passed, 1 failed) | `the_facade_declares_the_checker_and_its_basis` | Test expects literal `mod exact_int;`; `src/tools/arith_derive/mod.rs` declares `pub(crate) mod exact_int;` after `8dcecae9` (T11.131.7c) made it visible to new ported modules. The independence property is unchanged; the literal visibility expectation is stale. |
| `portability_scan` (1 passed, 1 failed) | `repository_executable_files_carry_no_absolute_paths` | Literal `/mnt/` appears in committed source/fixtures from T11.131 ports: `src/tools/failure_store_seed.rs:1173`, `src/tools/sealed_prereg.rs` (12 lines), `src/tools/xcii533_write_receipt.rs:179,186`, `src/tools/xcii713_report.rs:286`, `tests/t11_131_3_measurement_tools.rs:136,269`, and `tests/t11_131_8e_batch/marginal_cost.rs:761,762` (the assertion text itself). These are recorded command/fixture strings, introduced by `42220b7b`, `c431bf5c`, `61bbf8ab`, `fa38500e` and later port commits; no T11.131.9 file contains `/mnt/`. |
| `t11_131_8d_python_test_batch` (192 passed, 1 failed in full run) | `bounded_parallel::max_active_never_exceeds_limit_under_any_scheduling` | Flaky under concurrent test load: the selftest's `sparse_multi_block_parallel_equals_serial` check requires `max_active >= 2` with a 200 µs stagger (`tools/bounded_parallel.rs:2068-2083`); under load one run reported `within_bounds=false`, making selftests 1 and 2 differ. It was added by `17da31a1` (T11.135.3). Isolated rerun in `failures/t11_131_8d_python_test_batch.txt`: **193 passed, 0 failed**. |
| `todo_inventory` (13 passed, 1 failed) | `real_todo_inventory_is_self_consistent` | Test asserts root `TODO.md` has >1000 boxes; root `TODO.md` has 106 boxes after the T11.125.7 split (`e1744e9c`), with the historical 1090-box queue under `research/todo-open/legacy-pre-t11.md`. Stale test from before the split; unrelated to T11.131. |
| `tools_emit` (15 passed, 3 failed) | `x86_answers_are_byte_identical`, `arm_answers_are_byte_identical`, `sealed_freeze_verification_end_to_end` | Tracked answer fixtures in `tests/fixtures/answers/` predate `e6716b2f` (T11.126.14), which added the bounded-cache memo comment/code to `tools/bridge.ml`; emitted answers now begin differing at byte 154449 (`got` includes `(* T11.126.14: the memo tables below are...`, `want` does not; got 349396 vs want 347665 bytes x86). The T11.126.14 receipt records that only `tests/fixtures/curve_check_bridge.txt` was re-recorded (`t11_126_14-measurements/golden_rerecord.txt`). |
| `tools_freeze` (17 passed, 1 failed) | `a_configuration_that_omits_a_variable_is_refused` | Test expects `missing TEKMERION_BREAK_ACC`; `ALL_ENV_VARS` now has `TEKMERION_ASCII` before it (added in `bb2a31dd`, T11.131.2a), so the first missing variable reported is `TEKMERION_ASCII`. Stale test expectation. |
| `xcii263_generic_strict` (8 passed, 1 failed) | `the_default_arm_add_answer_keeps_its_anchor` | Same `tools/bridge.ml` T11.126.14 answer-text drift: got 377860 bytes vs pinned `ARM_ADD_ANCHOR_BYTES` 376129. |
| `xcii271_external_spec` (0 passed, 2 failed) | `x86_external_query_and_theorem_reproduce_the_answer`, `arm_external_query_and_theorem_reproduce_the_answer` | Same answer-fixture drift: external output differs from the tracked answer under `tests/fixtures/answers/`. |
| `xcii272_object_driven` (1 passed, 1 failed) | `fixed_width_add_object_driven_matches_the_default_answer` | Same answer-fixture drift: object-driven output differs from the tracked `bignum_add_p256.answer.txt`. |

### New gate tests

`tests/t11_131_9_port_parity.rs` (2 tests) passed both in the full-suite run
and in a focused rerun (`test_t11_131_9_port_parity.txt`):

```text
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.51s
```

The test verifies: fixture parity classes (frozen replay, byte-identical,
timing-normalised, fixture-match, structural-only, partial/limit, not-recorded),
determinism, schema validity, stale-acceptance refusal, write/check round-trip,
real-repository counts derived from inventory/acceptance/oracle manifest/replay
report/benchmark report, class-count reconciliation, gate-marker reconciliation,
honest gaps, schema conformance, and identical `--json` output with an empty
`PATH`/`HOME` environment (no Python runtime). Existing `t11_132_*` suites
reported: `t11_132_1_oracle_parity` 6 passed, `t11_132_4_port_acceptance` 2
passed, `t11_132_5_python_independence` 2 passed, `t11_132_6_rust_quality` 5
passed.

## 5. Regression / governance gates

Run after final regeneration (captured in `research/receipts/t11_131_9-measurements/`):

```text
$ target/debug/python_runtime_gate --root . --list-exceptions
PYTHON_RUNTIME_GATE_OK files=65 lines=11885 exceptions=0

$ target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=613698 markdown_bytes=51596

$ target/debug/port_acceptance --root . --check
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=12 retired=310 pending=0 json_bytes=1154720 markdown_bytes=55755

$ target/debug/port_parity --root . --check
PORT_PARITY_CHECK_OK rows=322 byte_identical=61 json_bytes=1016564 markdown_bytes=69665

$ target/debug/schema_conformance --root . --json
{"ok":true,"schema_count":52,"breaking_changes":0,"additive_changes":0,"errors":[]}

$ target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts

$ git status --porcelain -- '*.py'
(empty)

$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Schema/baseline check: `schema_conformance --root . --write-baseline
tests/t11_134_8_support/schema_baseline.json` wrote **52** schemas; conformance
is `ok:true`, `breaking_changes: 0`, `additive_changes: 0`. The parity matrix
schema validates the generated matrix in the test.

Final memory and disk (`free_g_final.txt`, `df_final.txt`): `free -g` reports
125 total / 25 used / 97 free / 99 available (swap 48 used / 76 free); `df -h .`
reports 47G available on `/dev/nvme0n1p1`. No protected path was opened and the
temporary check directory was removed. All new/changed files and evidence blobs are below 8,388,608 bytes
(`blob_over_limit.txt` is empty, `blob_sizes_top.txt` lists the largest).

## 6. Limits / unverified

- **Full suite is not green**: 18 test failures across 10 pre-existing targets
  are reported above with causes and reproduction logs. They are outside
  T11.131.9's new code and were not modified; the T11.131.9 gate test and all
  existing `t11_132_*` suites pass.
- **Frozen oracle replay is 45/47**: the two red-team frozen oracles cannot run
  in the current retired tree because they import the deleted
  `tools/evidence_dimensions.py`. No Python was recreated and no frozen oracle
  was modified; the matrix records these two as `partial/limit` and reports the
  failed-replay gap.
- **No new Python comparisons** were run; benchmark parity is the committed
  T11.132.7 matched evidence plus the native-side equality check of its five
  deterministic equivalence workloads. `consolidated_bench` has no
  validate-only mode, so no full re-benchmark was performed.
- **Honest parity scope**: only 61 of 322 rows have recorded byte-identical
  evidence; 55 are fixture-match without explicit byte assertion, 98 are
  structural-only (Rust-only tests/fixtures), 8 timing-normalised, 10
  display/normalised, 7 frozen-oracle-replay, and 83 partial/limit. 315 rows
  have no direct T11.132.7 benchmark workload, 10 have missing recorded Rust
  owner paths, and 3 answer-reading frozen oracles are excluded from
  real-repository replay.
- No kernel, HOL Light proof, live compiler, sealed capture, network access or
  protected proof/answer path was used.
