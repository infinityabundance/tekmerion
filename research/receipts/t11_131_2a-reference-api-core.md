# T11.131.2a — Port the reference API core and its developer dependencies to Rust (part 1 of T11.131.2)

- **Task:** T11.131.2a. Native Rust port of the reference API core and its developer
  dependencies; `tools/evidence_dimensions.py` remains deferred to T11.131.2b.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `f2067268`.
  Changes remain in the working tree; the orchestrator publishes.
- **Language:** Rust only. No `.py` file was created, modified or deleted
  (`git status --short -- '*.py'` is empty in
  `research/receipts/t11_131_2a-measurements/baseline_and_protected_paths.txt`).
  No new dependency was added; only the already-vendored `sha2` and `libc` crates are used
  and builds were run offline.
- **Measurement directory:** `research/receipts/t11_131_2a-measurements/` (all blobs are
  below the 8,388,608-byte limit; largest is 116,489 bytes).
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines
  (`wc -l` in `baseline_and_protected_paths.txt`); no protected ledger, answer,
  failures data, decision, frozen evidence or historical receipt was touched.

## 1. Files added / changed

Added Rust modules:
- `src/tools/failure_store.rs` — content-addressed failure-evidence store: canonical
  addressing, typed outcome classification, validators, append-only `put`, read with
  supersession annotation, `index`, `write_index`, `may_exclude`, `scheduling_weight`,
  `verify`, `provenance_drift`, and native `list/show/graph/negative/verify/index` CLI.
- `src/tools/supersession.rs` — registry load, digest recomputation, duplicate/cycle
  validation, `status_for_task`, human/JSON renderers and CLI.
- `src/tools/claim_assessment.rs` — claim schema/normalisation, typed residuals,
  `checked_verdict`, `dependency_closure`, `refusal` and `sibling_transfer` validators,
  assessment, human/JSON renderers, `--self-test` and CLI. The three
  `evidence_dimensions.py`-delegated kinds return an explicit `MissingCapability`
  structured blocker.
- `src/tools/claim_range_check.rs` — git repository/shallow/tag/range/commit helpers,
  checker invocation protocol, refusal parsing and CLI. The default Python checker is
  refused with an explicit structured blocker; `--checker PATH` accepts a native
  executable with the same `--repo/--commit` interface.
- `src/tools/bound_observation.rs` — manifest parsing, SHA-256 extraction and
  cross-checks, exposure → identity mapping, bounded peak-line parsing, preflight and an
  explicit structured blocker for the full record build.
- `src/tools/coverage_lattice.rs` — declared vocabulary, op/family capability rules,
  summary/statistics, CRLF CSV writer and Markdown renderer matching the committed
  outputs byte-for-byte.
- `src/tools/dependency_closure.rs` — evidence-record completeness audit, gap
  classification, deterministic JSON/Markdown/CSV writers, self-test, and an explicit
  structured blocker for `--substitution-control`.
- `src/tools/evidence_keys.rs` — small shared evidence-identity primitives used by the
  port (`is_hex64`, canonical JSON SHA-256, `K_proof`/`K_construction`/`K_observation`,
  canonical dependency-closure digest, structured engine/kernel/observation/verdict
  identities and minimal `configuration_identity`). The full
  `tools/evidence_dimensions.py` module is not ported here.
- `src/tools/reference_api.rs` — reference API operations, embedded canonical schema
  copies, envelope, stable errors/exit codes, path confinement and shipped-binary
  wrappers.
- `src/bin/tekmerion_api.rs`, `src/bin/failure_store.rs`, `src/bin/supersession.rs`,
  `src/bin/claim_assessment.rs`, `src/bin/claim_range_check.rs`,
  `src/bin/coverage_lattice.rs`, `src/bin/dependency_closure.rs`,
  `src/bin/bound_observation.rs` — native CLI entry points.

Modified Rust source:
- `src/tools/mod.rs` — wired the new modules.
- `src/tools/port_inventory.rs` — an override that explicitly sets
  `status: "pending"` is now respected for paths in `BLOCKING_PATHS`, so
  `tools/evidence_dimensions.py` can remain `pending`; added the T11.131.2a receipt and
  measurements directory to the caller-scan exclude list. Existing behaviour without such
  an override is unchanged.

Added tests and fixtures:
- `tests/t11_131_2a_reference_api_core.rs` — 12 integration tests covering API parity
  fixtures by byte comparison, envelope/schema validation, exit codes, path confinement,
  deferred structured blockers, failure-store append-only/index reproduction,
  coverage-lattice and dependency-closure committed-output parity, claim-range git logic,
  bound-observation blocker, and schema presence/embedded match.
- `tests/fixtures/t11_131_2a/` — recorded Python outputs captured read-only before this
  port; the Rust tests never invoke Python.

Inventory artefacts:
- `research/rust-port-inventory.overrides.json` — eight reference-api files marked
  `ported` with the receipt path and exact notes; `tools/evidence_dimensions.py` left
  `pending` with the T11.131.2b blocker note.
- `research/rust-port-inventory.json` and `research/rust-port-inventory.md` — regenerated
  by `port_inventory --write`; status counts are `ported` 8, `pending` 314, `blocking` 0,
  `retired` 0 (322 Python files).

## 2. Ported modules and operations

| Python source | Rust owner | Status in this increment |
|---|---|---|
| `dev/failure_store/store.py` | `src/tools/failure_store.rs` + `src/bin/failure_store.rs` | Core and read/verify/view/index CLI ported with parity; `seed-real` historical ingestion is an explicit structured blocker |
| `tools/supersession.py` | `src/tools/supersession.rs` + `src/bin/supersession.rs` | Full port with recorded JSON parity |
| `tools/claim_assessment.py` | `src/tools/claim_assessment.rs` + `src/bin/claim_assessment.rs` | Native kinds and self-test ported; `admission_record`, `construction_record`, `evidence_bundle` return explicit `MissingCapability` blockers |
| `tools/claim_range_check.py` | `src/tools/claim_range_check.rs` + `src/bin/claim_range_check.rs` | Git range logic and checker protocol ported; Python checker refused; native `commit_subject_check` deferred to T11.131.5 |
| `tools/bound_observation_from_capture.py` | `src/tools/bound_observation.rs` + `src/bin/bound_observation.rs` | Pure helpers and preflight ported; full build returns an explicit structured blocker |
| `tools/coverage_lattice.py` | `src/tools/coverage_lattice.rs` + `src/bin/coverage_lattice.rs` | Full port; committed CSV and Markdown reproduce byte-for-byte |
| `tools/dependency_closure.py` | `src/tools/dependency_closure.rs` + `src/bin/dependency_closure.rs` | `--audit` and `--self-test` with committed-output parity; `--substitution-control` returns an explicit structured blocker |
| `tools/tekmerion_api.py` | `src/tools/reference_api.rs` + `src/bin/tekmerion_api.rs` | 13 operations native with schema validation and parity fixtures; `withholding.status` returns an explicit refused structured blocker |
| `tools/evidence_dimensions.py` | not ported | Left `pending`; deferred to T11.131.2b |

Reference API operations ported natively in this increment:
`capabilities`, `claim.assess`, `evidence.status`, `failure.list`, `failure.show`,
`failure.graph`, `failure.negative`, `coverage.summary`, `proof.check`,
`proof.adjudicate`, `certificate.synthesize`, `obstruction.analyze`,
`verification.diagnostics`.

Wrappers that require `evidence_dimensions.py` return explicit structured blockers:
- `withholding.status` → `refused` envelope, exit 5, `error.detail.blocker =
  "deferred-evidence-dimensions"`, listing `validate_withholding_record` and
  `--check-withholding`.
- `claim.assess` / `evidence.status` for `admission_record`, `construction_record` and
  `evidence_bundle` roles → `MissingCapability` residual with
  `deferred-authority:evidence_dimensions:<kind>` (never `validated`).
- `bound_observation` full build → `BLOCKED deferred-bound-observation`.
- `dependency_closure --substitution-control` → `BLOCKED deferred-admission`, exit 2.
- `failure_store seed-real` → `BLOCKED seed-real`, exit 2.

## 3. Parity and coverage

Recorded parity fixtures were captured read-only from the existing Python tools into
`tests/fixtures/t11_131_2a/`; the Rust tests compare bytes. Results from
`parity_invocations.txt`:

- API byte-identical fixtures (12): `capabilities`, `claim.assess` variant claim,
  `failure.list`, `failure.graph`, `failure.negative`, `failure.show` (prefix
  `317fe20b63c4`), `coverage.summary`, `obstruction.analyze` claim and task modes,
  `proof.adjudicate` add fixture, `certificate.synthesize`, `verification.diagnostics`.
  The log records matching `rust_sha256` and `fixture_sha256` for each.
- `proof.check` on `tests/fixtures/native/add_comm_8.cert`: accepted with the recorded
  fixture after normalising wall-clock `ms` fields and the stdout timing table; the Rust
  integration test asserts equality of all non-timing fields and schema validity.
- Tool CLI byte-identical fixtures: `supersession --validate --json`,
  `supersession --status ... --json`, `claim_assessment --json` (variant claim),
  `failure_store list/graph/negative/verify/show`.
- `coverage_lattice`: generated CSV and Markdown are byte-identical to
  `research/axis-a/coverage-lattice.csv` and `.md` (619 rows).
- `dependency_closure --audit`: generated CSV, Markdown and JSON are byte-identical to
  `research/axis-a/evidence-record-completeness.{csv,md,json}` (279 rows, 17 components,
  246 gaps, 33 gap rows; classes: `recoverable-from-stored-bytes` 0,
  `permanently-unrecorded` 231, `policy-superseded` 15); `--self-test` prints
  `self_test ok rows=279 evidence_record_complete=246/279 gaps=246 gap_rows=33 ...`.
- `failure_store`: Rust `index()` equals the committed `research/failures/index.json`;
  `verify()` is empty; provenance drift for the recorded `src/tools/emit.rs` digest is
  reported.
- Deferred obligations: the x86 claim assesses as `STALE` (construction-record digest
  mismatch) with the `evidence_bundle` role explicitly blocked (`MissingCapability`,
  never validated); `withholding.status` is a refused blocker; `seed-real`,
  `--substitution-control`, bound-observation build and the Python checker are blockers.

## 4. Actual commands and outputs

All heavy commands ran one at a time under `tools/cap.sh`. `free -g` before the builds
(`free_before.txt`):

```
total        used        free      shared  buff/cache   available
Mem:             125          64          51           0           9          60
Swap:            125         115           9
```

`cargo build --offline --bin tekmerion_api` (under `tools/cap.sh --timeout 900 8G`,
`CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0`), from `cargo_build_tekmerion_api.txt`:

```
cap.sh: preflight memory available_gb=58 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
    Blocking waiting for file lock on build directory
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 25.30s
cap.sh: group=2350665 rc=0 sampled_group_peak_rss_kb=4232412 max_process_vmhwm_kb=4553944 elapsed_s=25.324
```

`port_inventory --write` and `--check` (`port_inventory_write.txt`,
`port_inventory_check.txt`):

```
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=366029 markdown_bytes=51093
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
write_rc=0
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=366029 markdown_bytes=51093
check_rc=0
```

New integration test `cargo test --offline --test t11_131_2a_reference_api_core`
(`cargo_test_t11_131_2a_reference_api_core.txt`):

```
cap.sh: preflight memory available_gb=61 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [unoptimized] target(s) in 7.05s
     Running tests/t11_131_2a_reference_api_core.rs (target/debug/deps/t11_131_2a_reference_api_core-cbe42eb86536fa9a)

running 12 tests
test claim_assessment_refuses_deferred_kinds_and_accepts_native_kinds ... ok
test bound_observation_cli_reports_structured_blocker ... ok
test schemas_are_present_and_match_embedded_canonical_copies ... ok
test api_proof_check_matches_recorded_fixture_except_wall_timings ... ok
test deferred_evidence_dimensions_surface_is_a_structured_blocker ... ok
test api_errors_exit_codes_and_path_confinement ... ok
test coverage_lattice_matches_committed_outputs ... ok
test failure_store_core_append_only_and_index_reproduction ... ok
test tool_cli_parity_fixtures ... ok
test claim_range_check_git_logic_and_python_checker_refusal ... ok
test api_parity_fixtures_match_byte_for_byte ... ok
test dependency_closure_audit_matches_committed_outputs_and_blocks_substitution ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.47s

cap.sh: group=2355191 rc=0 sampled_group_peak_rss_kb=3407000 max_process_vmhwm_kb=1917220 elapsed_s=7.544
```

Focused library unit tests for the new modules (`module_unit_tests.txt`), `4G` cap:
`tools::evidence_keys::` 3 passed, `tools::failure_store::` 2 passed,
`tools::supersession::` 1 passed, `tools::claim_assessment::` 2 passed,
`tools::claim_range_check::` 2 passed, `tools::coverage_lattice::` 1 passed,
`tools::dependency_closure::` 1 passed, `tools::bound_observation::` 2 passed,
`tools::reference_api::` 3 passed (17 passed, 0 failed).

Existing relevant test `cargo test --offline --test t11_131_0_1_inventory_foundation`
(`cargo_test_t11_131_0_1_inventory_foundation.txt`): 1 passed, 0 failed.

`cargo test --offline --lib` (`cargo_test_lib_all.txt`): 1241 passed, 1 failed. The single
failure is pre-existing and unrelated: `tools::config::tests::declared_binary_vars_match_the_source`
reports environment variables read in `src/` that are absent from `ENV_VARS` at the base
commit (`HEAD:src/tools/observability.rs:252` reads `TEKMERION_ASCII` while
`HEAD:src/tools/config.rs` has no match; see `baseline_and_protected_paths.txt`). The new
modules do not read new literal `TEKMERION_*` variables and do not change that test.

Representative CLI/API parity fingerprints (`parity_invocations.txt`) include:
`api_capabilities` rc=0 MATCH sha256
`d06789ecf4017fcdbdef2aa42fbb4a7b37fa58660923c93fb6f430ee12a1c2da`;
`api_claim_assess_variant` rc=1 MATCH sha256
`353b0f92fa2cc4d5198382981e9ba153d64a3d4be3471b15ce784d3c2c5360ab`;
`api_failure_list` rc=0 MATCH sha256
`cfc4d94b927e9cade9b245995fd886a8e9e9a022731c628673808feb04459b26`;
`api_coverage_summary` rc=0 MATCH sha256
`2939788ba3897bc8c6b775d49fe0d8c6f171d8c2d0602e90cd3123b363f0af6e`;
`withholding.status` rc=5, bytes=1557, sha256
`4109153a7450028c749788b3b724b843d0d890961bea1cfb19d042c48658ed05`;
`claim.assess` x86 rc=1, bytes=5649, sha256
`02f334520bd24bc643f12cd21edaa71cd4d942781d2dbbb3a9c492d2c0b08d1b`;
`evidence.status` x86 rc=0, bytes=8662, sha256
`ded12bd70b4b6b5855026512d5d7dfc11539d07dcef119d1454ed24d18820085`;
`coverage_lattice` rc=0 CSV MATCH MD MATCH; `dependency_closure --audit` rc=0 CSV MATCH
MD MATCH JSON MATCH; `failure_store seed-real` rc=2 with `BLOCKED seed-real`;
`dependency_closure --substitution-control` rc=2 with `BLOCKED deferred-admission`;
`claim_range_check --since-tag` rc=2 with `BLOCKED deferred-checker`.

`python3 tools/receipt_lint.py` was run after this receipt was written; see the
appended result below. `git diff --stat` at receipt time is also appended below.

## 5. Precise remaining T11.131.2b blockers (full `evidence_dimensions.py` parity)

`tools/evidence_dimensions.py` (9,533 lines) was deliberately not ported in this
increment. Remaining work for part 2, with the exact functions the blocked surfaces need:

1. **Admission/bound-observation recomputation:** `recompute_bound_observation`,
   `--admit-observation`, `adjudication_event_entry`, `parse_verdict_line` (the captured
   `===VERDICT===` parser), the full `configuration_identity`/`compute_evidence_key`/
   `compute_construction_key`/`compute_observation_key` integration over observation
   records, and `current_evidence` engine/kernel/observation/verdict identity helpers.
   This unlocks `claim_assessment` kinds `admission_record`, `construction_record` and
   `evidence_bundle`, `bound_observation` record build, and
   `dependency_closure --substitution-control`.
2. **Withholding validator:** `validate_withholding_record`,
   `--check-withholding`, and the `withholding.status` result/validator output.
3. **Bound-observation build dependencies:** Python `gzip.compress(raw, 9)` parity (no
   gzip crate is vendored; the dependency set is unchanged) and
   `re_adjudicate.load_exec_ctor`/attempt-ledger validation and artifact entry shapes.
4. **Historical ingestion:** `failure_store seed-real` receipt parsing
   (1,340-line committed-receipt corpus; the records in `research/failures/` are already
   committed and immutable).
5. **Governance checker (T11.131.5):** native `commit_subject_check` so
   `claim_range_check` can use a native default instead of `--checker PATH`.

No deferred surface accepts, fabricates or invokes Python; each returns a typed blocker
or residual and exits non-zero where appropriate.

## 6. Sources consulted

- `TODO.md` T11.131.2; `research/rust-port-inventory.md`; `AGENTS.md` rules.
- `dev/failure_store/store.py`, `dev/failure_store/README.md`, `dev/test_failure_store.py`,
  `research/failures/` data (read-only).
- `tools/supersession.py`, `tools/claim_assessment.py`, `tools/claim_range_check.py`,
  `tools/bound_observation_from_capture.py`, `tools/coverage_lattice.py`,
  `tools/dependency_closure.py`, `tools/tekmerion_api.py`, `tools/evidence_dimensions.py`
  (read-only), `tests/fixtures/api/*`, `schemas/*.json`.
- Shared foundation modules from T11.131.1: `json`, `csv`, `path_safety`, `exit`,
  `subprocess`, `sha256`, `schema_validate`.

## 7. Receipt lint and repository diff at write time

`python3 tools/receipt_lint.py` was run after this receipt was written:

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

Exit code 0. `git diff --stat` (tracked modifications) at write time:

```
 research/rust-port-inventory.json           | 89 ++++++++++++++++-------------
 research/rust-port-inventory.md             | 30 +++++++-----
 research/rust-port-inventory.overrides.json | 44 ++++++++++++++++-
 src/tools/mod.rs                            |  9 +++
 src/tools/port_inventory.rs                 |  8 +++
 5 files changed, 122 insertions(+), 58 deletions(-)
```

New files added in the working tree are listed by `git status --short` in
`research/receipts/t11_131_2a-measurements/git_status_short.txt` (Rust modules and
binaries under `src/`, the new integration test and fixtures under `tests/`, the
receipt and measurements, and the three modified inventory files).
