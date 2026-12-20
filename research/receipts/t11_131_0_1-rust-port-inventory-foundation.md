# T11.131.0 + T11.131.1 — Python-to-Rust porting inventory/tracker and shared Rust tooling foundation (receipt)

- **Task:** T11.131.0 (complete Python inventory and fail-closed porting ledger) and
  T11.131.1 (shared Rust tooling foundation for the port).
- **Language:** Rust only. No new `.py` file was created, modified or deleted; no
  Python runtime dependency was added and no Python tool is invoked by the new code.
  `python3 tools/receipt_lint.py` was run as the existing repository receipt lint
  (see §5). `Cargo.toml` and `Cargo.lock` are unchanged; only the already-vendored
  `sha2` and `libc` crates are used, verified with `cargo build --offline`.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit
  `0dcbfc1e`. Changes remain in the working tree; the orchestrator publishes.
- **Measurement directory:** `research/receipts/t11_131_0_1-measurements/` (all
  blobs are far below the 8,388,608-byte limit; largest is 6,620 bytes).

## 1. Files added / changed

Modified Rust source:
- `src/tools/json.rs` — added exact `Json::Int(i64)` / `Json::UInt(u64)` variants,
  `parse_exact`, typed getters (`as_bool`, `as_i64`, `as_u64`, `as_f64`, `get_*`),
  object/array builders, `type_name`, `is_null`, `encode_canonical`,
  `encode_pretty`, `quote_string`, `escape_string_body`. The existing `parse`
  keeps returning `Json::Num` for all numbers, so existing callers/tests are
  unchanged. Exhaustive `Json` matches in `src/tools/schema_validate.rs`,
  `src/tools/guard.rs`, `src/tools/trace_conformance.rs`,
  `src/tools/cli_config.rs` and `src/bin/obligations.rs` were updated for the new
  variants.
- `src/tools/sha256.rs` — added `hex_file`, `hex_reader`, `is_hex_digest`,
  `normalize_hex_digest`, `bytes_match_digest`.
- `src/tools/mod.rs` — wired new tooling modules.

Added Rust source:
- `src/tools/port_inventory.rs` — deterministic scanner/classifier/caller scan,
  JSON+Markdown renderers, overrides parser, fail-closed `check_inventory`,
  atomic `write_inventory`, and 6 unit tests.
- `src/bin/port_inventory.rs` — `port_inventory [--root DIR] [--write|--check|--json]`.
- `src/tools/csv.rs` — RFC 4180-style CSV reader/writer with quoted fields and
  embedded newlines, dict parsing, deterministic writer; 5 unit tests.
- `src/tools/argv.rs` — reusable flags/value flags/multi-value/positional parser,
  `--opt=value`, `--`, duplicate/missing/unknown errors, Levenshtein typo
  suggestions, usage rendering; 6 unit tests.
- `src/tools/exit.rs` — stable tool error/exit-code model matching the reference
  API (`0/1/2/3/4/5/6/7/8/70`), `ToolError`, error object and response envelope
  helpers (`tekmerion.api-response/1`); 3 unit tests.
- `src/tools/path_safety.rs` — repository path confinement (reject empty/NUL/
  absolute/`..`/symlink escape; existing-ancestor check for new files), repo-relative
  formatting, task component validation; 3 unit tests.
- `src/tools/subprocess.rs` — no-shell subprocess runner with bounded captured
  output, timeout, own process group (`setsid`), TERM→KILL cleanup, env/cwd; 4 unit
  tests.
- `src/tools/state.rs` — injectable epoch-ms clock (`TEKMERION_NOW_MS` /
  `TEKMERION_TEST_NOW_MS`), `Clock`, state-directory resolution
  (`TEKMERION_STATE_DIR` / explicit / default); 2 unit tests.
- `src/tools/fsutil.rs` — atomic write (sibling temp + fsync + rename), read
  helpers, deterministic sorted directory scan with excludes/extensions; 3 unit
  tests.
- `tests/t11_131_0_1_inventory_foundation.rs` — CLI integration test for
  `port_inventory --write/--check`, unclassified refusal, `--write` refusal, and
  stale detection on a temp fixture (no repository `.py` added).

Added inventory artefacts:
- `research/rust-port-inventory.json` (362,991 bytes).
- `research/rust-port-inventory.md` (51,105 bytes).
- `research/rust-port-inventory.overrides.json` (294 bytes) — tracked override
  file (schema `tekmerion.rust-port-overrides/1`), currently records the
  reference API entry point note; future refinements and `ported` receipts belong
  here.

Added receipt evidence:
- `research/receipts/t11_131_0_1-rust-port-inventory-foundation.md` (this file).
- `research/receipts/t11_131_0_1-measurements/` (command and test logs).

No file under `tools/`, `dev/`, `tests/*.py`, `research/experiments/*.py`,
`research/sealed/*.py` or any other Python file was moved, modified or deleted.
`git diff --name-only -- '*.py'` is empty and `git ls-files '*.py' | wc -l`
reports 322.

## 2. Deliverable A — inventory and fail-closed tracker (T11.131.0)

`src/bin/port_inventory.rs` scans the repository deterministically, excluding
`.git`, `.bench`, `target` and `__pycache__`, sorting paths, and recording for each
of the 322 Python files: path, bytes, lines, SHA-256, subsystem, category,
`target_rust_owner`, phase, priority, status, interface kind, caller evidence
(total plus up to 20 sorted caller paths), related Python tests, notes and receipt.
Output JSON is key-sorted and pretty-printed with a trailing newline; Markdown has
summary counts, migration order and the per-file table. No timestamps are embedded.

Inventory totals from `research/rust-port-inventory.json`:
- Python files: 322
- Total bytes: 9,163,054
- Total lines: 222,794
- Status: pending 317, blocking 5, ported 0, retired 0
- Priority: P0 201, P1 121

Subsystem counts (files):

| subsystem | files |
|---|---:|
| `arithmetic-proof-experiments` | 105 |
| `corpus-mutation-sealed` | 65 |
| `dev-prototypes` | 13 |
| `discovery` | 1 |
| `evidence-benchmark` | 3 |
| `governance` | 12 |
| `measurement` | 12 |
| `reference-api` | 9 |
| `research-artifacts` | 2 |
| `tests` | 100 |

Phase counts (files):

| phase | priority | files |
|---|---|---:|
| `T11.131.2` | P0 | 9 |
| `T11.131.3` | P0 | 12 |
| `T11.131.4` | P0 | 3 |
| `T11.131.5` | P0 | 12 |
| `T11.131.6` | P0 | 65 |
| `T11.131.7` | P1 | 121 |
| `T11.131.8` | P0 | 100 |

The 5 `blocking` files are the T11.131.2 reference API dependency chain:
`tools/tekmerion_api.py`, `tools/claim_assessment.py`,
`tools/evidence_dimensions.py`, `tools/supersession.py` and
`dev/failure_store/store.py`. The remaining 317 files are `pending`; no file is
claimed `ported` without a receipt, and the overrides validator refuses
`status: "ported"` unless a non-empty `receipt` is supplied.

Fail-closed behaviour (`--check` and `--write`):
- Built-in rules classify the known `tools/`, `dev/`, `tests/`, `research/`
  and `discovery` paths; a `.py` file outside the rules/overrides is
  `unclassified-python`.
- An override naming a non-Python/missing path is `unknown-override`; invalid
  schema/status/priority/no-new-Python settings are refused.
- `--check` compares freshly rendered JSON and Markdown with the tracked files and
  fails on `inventory-json-stale` / `inventory-md-stale` (including added,
  removed or modified Python files by path and SHA-256).
- `--write` refuses to write when classification/overrides fail, and both modes
  refuse output larger than 8,388,608 bytes.

## 3. Deliverable B — shared Rust tooling foundation (T11.131.1)

| module | reusable primitives | unit tests |
|---|---|---:|
| `src/tools/json.rs` | exact `Int`/`UInt`, `parse_exact`, typed getters, builders, canonical compact + pretty sorted JSON, escaping | 10 passed |
| `src/tools/csv.rs` | quoted fields/newlines/CRLF parser, dict rows with width validation, deterministic writer | 5 passed |
| `src/tools/sha256.rs` | hex bytes/file/reader, digest validation/normalization, digest comparison | 4 passed |
| `src/tools/argv.rs` | flags/value/multi/positional parser, `--x=y`, `--`, duplicate/missing errors, typo suggestion, usage | 6 passed |
| `src/tools/exit.rs` | stable codes/exit mapping, `ToolError`, error object + `tekmerion.api-response/1` envelope | 3 passed |
| `src/tools/path_safety.rs` | repo-relative confinement, absolute/`..`/NUL/symlink-escape refusal, existing-ancestor checks | 3 passed |
| `src/tools/subprocess.rs` | bounded stdout/stderr capture, timeout, process group kill/cleanup, env/cwd, spawn errors | 4 passed |
| `src/tools/state.rs` | env-injected epoch ms, fixed `Clock`, state directory override precedence | 2 passed |
| `src/tools/fsutil.rs` | atomic sibling temp+fsync+rename write, read helpers, sorted recursive scan with excludes | 3 passed |

No native verdict/security path was changed; all new modules are documented as
**not on the verdict path**. `schema_validate` accepts the new exact numeric
variants as JSON numbers/integers; existing `coverage`, `cli_config` and
observability tests pass.

## 4. Actual commands and outputs

`free -g` before the builds/runs (`research/receipts/t11_131_0_1-measurements/free-g.txt`):

```text
              total        used        free      shared  buff/cache   available
Mem:             125          66          51           0           6          58
Swap:            125          96          29
```

Build (`research/receipts/t11_131_0_1-measurements/commands.txt`):

```text
$ tools/cap.sh --timeout 900 4G -- env CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --bin port_inventory
cap.sh: preflight memory available_gb=59 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.12s
cap.sh: group=1849767 rc=0 sampled_group_peak_rss_kb=25948 max_process_vmhwm_kb=25948 elapsed_s=0.137
rc=0
```

Inventory write/check and JSON stdout roundtrip:

```text
$ ./target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=362991 markdown_bytes=51105
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
rc=0
$ ./target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=362991 markdown_bytes=51105
rc=0
$ ./target/debug/port_inventory --json > .bench/t11_131_0_1/inventory_stdout.json
rc=0
$ cmp research/rust-port-inventory.json .bench/t11_131_0_1/inventory_stdout.json
rc=0
```

Artifact sizes and SHA-256 hashes:

```text
$ wc -c research/rust-port-inventory.json research/rust-port-inventory.md research/rust-port-inventory.overrides.json
362991 research/rust-port-inventory.json
 51105 research/rust-port-inventory.md
   294 research/rust-port-inventory.overrides.json
414390 total
$ sha256sum research/rust-port-inventory.json research/rust-port-inventory.md research/rust-port-inventory.overrides.json
86599607d0599a026394a0de6bcb9a91ddc5ee96887ac8ac4ecb0a45db37a460  research/rust-port-inventory.json
5ab585327707cf53a509610c5460cbcc6bbfa0cef3868b6feea1e67ef21654d3  research/rust-port-inventory.md
7955581d4be92be64e0988a66012a002345ddd7d2f4de7c26004818edf935200  research/rust-port-inventory.overrides.json
```

Artificial unclassified/new-file/stale fixture (under `.bench/t11_131_0_1/fixture`,
removed afterwards; no repository `.py` was added):

```text
$ ./target/debug/port_inventory --root .bench/t11_131_0_1/fixture --write
PORT_INVENTORY_WRITE_OK files=1 bytes=39 lines=2 json_bytes=2894 markdown_bytes=2706
wrote .bench/t11_131_0_1/fixture/research/rust-port-inventory.json and .bench/t11_131_0_1/fixture/research/rust-port-inventory.md
rc=0
$ ./target/debug/port_inventory --root .bench/t11_131_0_1/fixture --check
PORT_INVENTORY_CHECK_OK files=1 bytes=39 lines=2 json_bytes=2894 markdown_bytes=2706
rc=0
--- after adding unclassified novel.py ---
$ ./target/debug/port_inventory --root .bench/t11_131_0_1/fixture --check
PORT_INVENTORY_ERROR unclassified-python novel.py: Python file is not matched by built-in rules or overrides
PORT_INVENTORY_CHECK_FAIL problems=1 codes=unclassified-python
rc=1
--- write must refuse while unclassified ---
$ ./target/debug/port_inventory --root .bench/t11_131_0_1/fixture --write
PORT_INVENTORY_ERROR unclassified-python novel.py: Python file is not matched by built-in rules or overrides
rc=1
--- after modifying an existing classified file (stale) ---
$ ./target/debug/port_inventory --root .bench/t11_131_0_1/fixture --check
PORT_INVENTORY_ERROR inventory-json-stale research/rust-port-inventory.json: ledger is stale: added=[] removed=[] modified=["tools/tekmerion_api.py"]
PORT_INVENTORY_ERROR inventory-md-stale research/rust-port-inventory.md: Markdown tracker differs from the generated output
PORT_INVENTORY_CHECK_FAIL problems=2 codes=inventory-json-stale,inventory-md-stale
rc=1
```

Unit tests (`research/receipts/t11_131_0_1-measurements/foundation-unit-tests.txt`):

```text
$ tools/cap.sh --timeout 900 4G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 sh -c 'for f in json:: csv:: argv:: exit:: fsutil:: path_safety:: state:: subprocess:: sha256:: port_inventory::; do echo "=== $f ==="; cargo test --offline --lib "$f" || exit 1; done'
=== json:: ===
running 10 tests
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 1215 filtered out; finished in 0.00s
=== csv:: ===
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 1220 filtered out; finished in 0.00s
=== argv:: ===
running 6 tests
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 1219 filtered out; finished in 0.00s
=== exit:: ===
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1222 filtered out; finished in 0.00s
=== fsutil:: ===
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1222 filtered out; finished in 0.00s
=== path_safety:: ===
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1222 filtered out; finished in 0.00s
=== state:: ===
running 2 tests
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1223 filtered out; finished in 0.00s
=== subprocess:: ===
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1221 filtered out; finished in 0.16s
=== sha256:: ===
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1221 filtered out; finished in 0.00s
=== port_inventory:: ===
running 6 tests
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 1219 filtered out; finished in 0.00s
cap.sh: group=1844050 rc=0 sampled_group_peak_rss_kb=6072 max_process_vmhwm_kb=6072 elapsed_s=0.283
rc=0
```

Integration test (`research/receipts/t11_131_0_1-measurements/integration-test.txt`):

```text
$ tools/cap.sh --timeout 900 4G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_0_1_inventory_foundation
running 1 test
test t11_131_0_inventory_cli_write_check_and_fail_closed ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=1843944 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.028
```

Existing relevant tests (`t11_130_observability-tests.txt`,
`existing-other-unit-tests.txt`):

```text
$ tools/cap.sh --timeout 900 4G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_130_108
not found: test t11_130_108 (typo in command; no target)
rc=101

$ tools/cap.sh --timeout 900 4G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_130_observability
running 12 tests
... all 12 ok ...
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.94s
rc=0

$ tools/cap.sh --timeout 900 4G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 sh -c 'for f in schema_validate:: coverage:: cli_config::; do echo "=== $f ==="; cargo test --offline --lib "$f" || exit 1; done'
schema_validate: 1 passed; 0 failed
coverage: 4 passed; 0 failed
cli_config: 1 passed; 0 failed
rc=0
```

(One exploratory command, `cargo test --offline --test t11_130_108`, used a
mistyped test target and was not part of the passing battery; the corrected
observation suite is the 12-test `t11_130_observability` run above.)

Git state (`research/receipts/t11_131_0_1-measurements/commands.txt`):

```text
$ git --no-optional-locks diff --stat
 src/bin/obligations.rs         |   2 +
 src/tools/cli_config.rs        |   2 +
 src/tools/guard.rs             |   2 +
 src/tools/json.rs              | 294 ++++++++++++++++++++++++++++++++++++++++-
 src/tools/mod.rs               |   8 ++
 src/tools/schema_validate.rs   |  42 +++---
 src/tools/sha256.rs            | 106 ++++++++++++++-
 src/tools/trace_conformance.rs |   2 +
 8 files changed, 438 insertions(+), 20 deletions(-)
$ git --no-optional-locks diff --name-only -- "*.py"
(empty; rc=0)
$ git ls-files "*.py" | wc -l
322
```

The new files listed in §1 appear as working-tree entries in
`git --no-optional-locks status --short`. No Python path appears in the status
output.

## 5. Receipt lint and evidence size

Existing repository receipt lint (run after adding this receipt) is captured in
`research/receipts/t11_131_0_1-measurements/receipt-lint.txt`:

```text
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
rc=0
```

The measurement files are all under 8,388,608 bytes (the largest is
`foundation-unit-tests.txt` at 6,620 bytes); the inventory JSON is 362,991 bytes
and the Markdown tracker is 51,105 bytes.

## 6. Acceptance, blockers and next step

- T11.131.0: complete deterministic enumeration (322 `.py` files), classification
  by subsystem/phase/priority/status, caller/test evidence, migration order and
  no-new-Python rule in `research/rust-port-inventory.{json,md}`; `--check` is
  fail-closed on unclassified/override/stale files; Rust unit and CLI integration
  tests cover classification, check, stale and new-file/unclassified cases.
- T11.131.1: shared Rust modules added with unit tests for JSON, CSV, SHA-256,
  argv/CLI parsing, error/exit envelope, path confinement, subprocess, deterministic
  time/state, and atomic/sorted filesystem helpers; offline build succeeds with no
  new dependency; existing relevant tests pass.
- No blockers for this increment. No Python file was deleted or modified by this
  increment (deletion/inventory dependency scan is T11.131.8).
- Precise next step: start **T11.131.2** — port `tools/tekmerion_api.py` and its
  dependency chain (`tools/claim_assessment.py`, `tools/evidence_dimensions.py`,
  `dev/failure_store/store.py`, `tools/supersession.py`, coverage lookup and
  failure/obstruction analysis) to Rust using the foundation modules, then record
  parity receipts and update `research/rust-port-inventory.overrides.json` with
  `status: "ported"` plus receipts as each file passes parity.
