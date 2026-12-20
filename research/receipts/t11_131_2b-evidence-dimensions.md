# T11.131.2b — Native Rust port of `tools/evidence_dimensions.py` and closed reference-API/evidence-validator blockers

Task: T11.131.2b (part 2/2 of T11.131.2). Branch: `staging`. All work is in
the working tree for orchestrator publication; the change list is recorded in
`research/receipts/t11_131_2b-measurements/git_status_short.txt` and
`git_diff_stat.txt`.

No Python runtime dependency is introduced. No `.py` file was edited, deleted
or added. Python was used only at development time to record parity fixtures
while it still exists; the Rust tests read those committed fixtures and run
without Python.

## 1. What was ported

`tools/evidence_dimensions.py` (9,533 lines) is fully ported natively under
`src/tools/evidence_*.rs` with binary `src/bin/evidence_dimensions.rs`, and the
T11.131.2a deferred blockers are closed:

| Area | Native module(s) | Status |
|---|---|---|
| CLI dispatcher, `parse_args`, generation, `--update-task`, `--refresh-emission`, `--check-emission`, `--check-admission`, `--admit-strict`, `--verify-authenticity`, `--check-dimensions`, `--replay-events`, `--self-test` | `src/tools/evidence_dimensions.rs` | ported, parity-tested |
| Shared context, JSON/CSV, path resolution, gzip/xz helpers, atomic writes, timestamps | `src/tools/evidence_util.rs` | ported |
| Verdict-line, adjudication-event parsing/binding | `src/tools/evidence_adjudication.rs` | ported |
| Evidence bundle validation (`--check-bundle`, shape, roles, xz transcript digest) | `src/tools/evidence_bundle.rs` | ported, parity-tested |
| Construction-record validation | `src/tools/evidence_construction.rs` | ported |
| Construction-record recomputation (verdict/answer/classification/attach/retire, ledger/CSV regeneration) | `src/tools/evidence_recompute.rs` | ported |
| Withholding protocol validator and independence dimension | `src/tools/evidence_withholding.rs` | ported, parity-tested |
| Ordered lifecycle replay | `src/tools/evidence_lifecycle.rs` | ported, parity-tested |
| Dimensions, keys, emission, authenticity, self-containment/refusal helpers | `src/tools/evidence_metrics.rs` | ported |
| Policy preservation and promotion validators | `src/tools/evidence_policy.rs` | ported, parity-tested |
| Bound-observation recomputation/admission/strict admission | `src/tools/evidence_bound.rs` | ported, parity-tested |
| Self-test (96 lines) | `src/tools/evidence_selftest.rs` | ported, parity-tested |
| Frozen/audit identities and resolver subset used by admission | `src/tools/current_evidence.rs` | ported |
| Answer self-containment scanner and strict-gate status subset | `src/tools/answer_self_containment.rs`, `src/tools/self_containment_status.rs` | ported |
| `dev/failure_store/store.py::seed_real` | `src/tools/failure_store_seed.rs` | ported, parity-tested (all 31 records + index) |

Closed T11.131.2a blockers:

- `claim_assessment` kinds `admission_record`, `construction_record`,
  `evidence_bundle`: now native via `evidence_bound`, `evidence_construction`
  and `evidence_bundle` (no deferred capability).
- `withholding.status` in `tekmerion_api`: now runs the native validator and
  matches the recorded Python envelope byte-for-byte; refused cases keep the
  `refused` error class and exit code 5.
- `bound_observation` full build: native (manifest/digest cross-checks, gzip
  capture-log round-trip, engine/kernel identity documents, configuration and
  `K_proof`/`K_construction`/`K_observation`, adjudication binding, record and
  `observation.json` writing). Recorded Python stdout and record match the
  Rust output on a committed synthetic capture fixture (timestamps normalised).
- `re_adjudicate` production admission (`--admit-only`) and `adjudicate --admit-observation`:
  native `evidence_bound::check_bound_observation_lines`; recorded refusal and
  admit-only outputs match.
- `dependency_closure --substitution-control`: native; writes the tampered copy
  under `/tmp/tekmerion-substitution-control/` and admits/refuses it through the
  native recomputation. The control passes only on refusal on the
  adjudication-event binding.
- `claim_range_check` default checker: runs the native `commit_subject_check`
  in-process (`run_cli_captured`); explicit `.py` checkers remain refused.
- `failure_store seed-real`: native receipt parsing and deterministic record
  ingestion; the generated store is byte-identical to the committed
  `research/failures/` tree (31 records + index).
- Older `src/tools/claim.rs` used by `verify`/`doctor`: all seven role kinds are
  native; `NATIVE_FULL_KINDS` contains all kinds and the partial/porting-blocked
  lists are empty.

## 2. External standards consulted (network available)

Fetched and used as design references; none is embedded or claimed as a
certification of this repository's evidence format:

- in-toto Attestation Framework, Statement layer specification
  (`https://raw.githubusercontent.com/in-toto/attestation/main/spec/v1/statement.md`):
  statements bind subjects to digests via `subject[].digest` and identify the
  schema by a type URI. This mirrors the port's rule that evidence records bind
  artifact/statement/certificate bytes by SHA-256 and identify their schema
  explicitly; hashing is never taken from prose.
- Dead Simple Signing Envelope (DSSE) Protocol, version 1.0.2
  (`https://raw.githubusercontent.com/secure-systems-lab/dsse/master/protocol.md`):
  verifiers must reject on decoding/parsing failure and must ensure the same
  serialized bytes that were verified are the bytes passed to the application
  (no re-parse after verification). The native validators follow the analogous
  discipline: parse strictly, re-hash the actual bytes named by the record, and
  refuse on any digest/parser mismatch.
- RFC 8785, JSON Canonicalization Scheme (JCS),
  `https://www.rfc-editor.org/rfc/rfc8785.txt`: deterministic object-key sorting,
  no inter-token whitespace, and UTF-8 output for hashable JSON. The port keeps
  the repository's existing Python-canonical JSON shape (`json.dumps` sorted /
  compact forms) for byte-compatible evidence keys and record addresses, using
  RFC 8785 as the general motivation for deterministic serialization rather
  than changing the pinned format.

## 3. Parity fixtures and tests

Committed fixtures live under `tests/fixtures/t11_131_2b/` (largest blob
`generation_ed.csv` is 678,292 bytes; total fixtures are well below 8 MiB). They
were recorded from Python before this task while Python still exists, and the
new test suite runs without Python:

- `tests/t11_131_2b_evidence_dimensions.rs` — 12 tests covering:
  - all major CLI modes: `--check-bundle`, `--check-withholding`,
    `--check-emission`, `--check-admission`, `--check-dimensions`,
    `--replay-events`, `--check-construction-record`, `--admit-observation`,
    `--verify-authenticity` (CSV/frozen/policy refusal), `--self-test`;
  - historical generation (`--historical-audit --out ... --evidence-keys-out ...`)
    with byte-identical `evidence-dimensions.csv`, `evidence-keys.csv` and
    stdout (source-identity hex normalised);
  - `tekmerion_api` `withholding.status`, `claim.assess` on the x86 and variant
    claims and `claim_assessment --json` parity;
  - synthetic bound-observation build (committed capture fixture, expected
    record, expected stdout, gzip round-trip and native admission), plus
    negative/tampered admission records;
  - bundle validation: valid synthetic bundle, missing role/file, digest and
    size mismatch, path escape, symlink escape, bad JSON, corrupt xz and xz
    digest mismatch;
  - withholding, construction-record, lifecycle and policy negative fixtures
    recorded from Python;
  - dependency-closure substitution control on an admitted synthetic
    observation (normalised temp path) and missing-observation refusal;
  - `claim_range_check` fixed real range and deterministic temporary git repo
    fixtures (pass and refused commit), plus explicit `.py` refusal;
  - `failure_store seed-real` against a fresh root (31 added, 31 duplicate on
    repeat, byte-identical to committed store);
  - `re_adjudicate --admit-only` fixture and admitted synthetic observation;
  - helper-level checks for gzip/xz, observation/verdict identities,
    adjudication-event binding, self-containment scanner and lifecycle replay.
- Updated `tests/t11_131_2a_reference_api_core.rs` to assert the native
  behavior instead of the old deferred blockers. Its 12 tests remain green.

Measured commands and results (full outputs archived in
`research/receipts/t11_131_2b-measurements/`):

```text
$ free -g
total        used        free      shared  buff/cache   available
Mem:             125          57          57           0          11          68
Swap:            125          99          25
```

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline \
    --bin evidence_dimensions --bin tekmerion_api --bin claim_assessment --bin bound_observation \
    --bin re_adjudicate --bin dependency_closure --bin failure_store --bin claim_range_check \
    --bin port_inventory --bin tekmerion --bin commit_subject_check
warning: `tekmerion` (lib) generated 43 warnings (run `cargo fix --lib -p tekmerion` to apply 20 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 3.91s
cap.sh: group=419486 rc=0 sampled_group_peak_rss_kb=2117756 max_process_vmhwm_kb=2097192 elapsed_s=3.933
rc=0
```

```text
$ ./target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=378604 markdown_bytes=51068
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md

$ ./target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=378604 markdown_bytes=51068
```

```text
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 \
    cargo test --offline --test t11_131_2b_evidence_dimensions
running 12 tests
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.28s

$ ... cargo test --offline --test t11_131_2a_reference_api_core
running 12 tests
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.63s

$ ... cargo test --offline --lib tools::claim
running 9 tests
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 1287 filtered out; finished in 0.00s

$ ... cargo test --offline --lib tools::bound_observation
running 2 tests
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1294 filtered out; finished in 0.00s

$ ... cargo test --offline --test t11_131_5_governance_tools --test t11_131_4_evidence_benchmark_tools --test t11_131_0_1_inventory_foundation
test result: ok. 1 passed; 0 failed  (inventory foundation)
test result: ok. 15 passed; 0 failed (evidence benchmark tools)
test result: ok. 10 passed; 0 failed (governance tools)
```

The full parity matrix (commands, Rust/Python exit codes, stdout SHA-256
digests, fixture matches, API operation matches, generation CSV hashes, bound
fixture keys, seed-real and admit-only results) is in
`research/receipts/t11_131_2b-measurements/parity_matrix.txt`. Every recorded
CLI/API fixture matched byte-for-byte after the documented normalisations.

Inventory override update: `research/rust-port-inventory.overrides.json` marks
`tools/evidence_dimensions.py` `ported` with receipt
`research/receipts/t11_131_2b-evidence-dimensions.md`, and updates the notes on
`tools/claim_assessment.py`, `tools/bound_observation_from_capture.py`,
`tools/dependency_closure.py`, `tools/tekmerion_api.py`,
`tools/claim_range_check.py`, `dev/failure_store/store.py` and
`tools/re_adjudicate.py`. `research/rust-port-inventory.{json,md}` were
regenerated by `port_inventory --write` and `--check` passes.

## 4. Residuals and honest notes

- Malformed JSON error detail text differs beyond the refusal class between the
  native parser and Python's `json.JSONDecodeError` (for example
  `bundle_badjson`, `construction_invalid`, `admit_invalid`). Exit codes and
  refusal prefixes are preserved; the new test normalises only that detail.
  `withholding_invalid` and `events_invalid` exit 1 with a Python traceback in
  the Python tool; Rust returns a structured `withholding protocol not found` /
  `lifecycle events not found` refusal at exit 1. This is deliberate hardening,
  not silent acceptance.
- Corrupt xz error detail text comes from the system `xz` binary rather than
  Python's `lzma` wording (`File format not recognized` vs `Input format not
  supported by decoder`); the refusal class `evidence-bundle-transcript-not-xz`
  matches.
- `gzip_compress9` uses GNU `gzip -9 -n` and patches the OS header byte to 255
  to match Python's `gzip.compress(raw, 9)`. Byte-for-byte equality with Python's
  zlib output was verified on the committed capture fixture; this is a verified
  fixture result, not a general proof of zlib/GNU-gzip deflate equivalence.
- `--self-test` output is environment-sensitive: on this host three cases fail
  identically in Python and Rust because the semantics model path under
  `.bench/s2n-bignum/.../proofs/` is unreadable. The recorded fixture has the
  same 96 lines; the test compares structurally if the environment can read the
  file.
- Historical generation and `--check-emission` include the emitter **source
  identity** over `Cargo.toml`, `Cargo.lock` and `src/**/*.rs`, and debug binary
  digests. The test normalises those hex values so the parity test remains
  valid after future source edits; the fixture bytes themselves were recorded
  at the current worktree state.
- Independent pre-existing test failures observed and not caused by this port
  are recorded in
  `research/receipts/t11_131_2b-measurements/pre_existing_unrelated_failures.txt`:
  `tests/evidence_lifecycle.rs::regenerated_dimensions_reproduce_the_hand_guided_row`
  (the committed `current-emission.csv` source identity is stale relative to
  the working tree; Python's generator produces the identical
  `currently_reproducible: yes=0 no=46 unknown=233` census), and two
  `tests/t11_131_3_measurement_tools.rs` fixtures pinned to an older `TODO.md`
  byte size (81,162 vs committed 80,095).
- `tools/current_evidence.py`, `tools/answer_self_containment.py` and
  `tools/self_containment_status.py` remain pending in the port inventory: the
  native `current_evidence.rs`, `answer_self_containment.rs` and
  `self_containment_status.rs` implement the subsets required by the evidence
  dimension/admission path, not their complete standalone CLI surfaces. Other
  Python tools listed as pending in the inventory remain pending.

## 5. Safety/scope checks

- `research/axis-a/proof-consultations.jsonl` remains 0 lines.
- No file under `.bench/s2n-bignum/*/proofs`, `.bench/ml_files`,
  `.bench/toplevel-thms/*.ml` or answer text was read, listed or modified;
  fixture semantics models live under `tests/fixtures/t11_131_2b/` (and the
  runtime copy under `target/t11_131_2b/`) and are never parsed.
- Protected paths (`TODO.md`, `research/todo-*`, generated Axis A ledgers,
  decisions, sealed evidence, historical receipts/measurements, `.ots` anchors,
  Python files, proof/bridge code) were not modified.
- Evidence blobs in `tests/fixtures/t11_131_2b/` and
  `research/receipts/t11_131_2b-measurements/` are below 8,388,608 bytes; the
  largest is `generation_ed.csv` (678,292 bytes).
- `python3 tools/receipt_lint.py` result is recorded in
  `research/receipts/t11_131_2b-measurements/receipt_lint.txt`.
