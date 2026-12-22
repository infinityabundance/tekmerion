# T11.131.8 part 2 — Python deletion ledger and final retirement of non-frozen Python files

Task: T11.131.8 (part 2). Repository: `/mnt/1tb_kingston/Tekmerion`. Branch:
`staging`. Start HEAD: `c8a075ef121cd8b5c7733b82e0bdad883e865e3a`. Changes
remain in the working tree for orchestrator verification and publication.

All 310 non-frozen Python source files were retired to the content-addressed
deletion ledger and deleted. The 12 frozen Python reference oracles in
`research/rust-oracle-manifest.json` were not edited, renamed or deleted and
remain byte-identical. No protected proof/answer path was opened and
`research/axis-a/proof-consultations.jsonl` is 0 lines
(`proof_consultations_lines.txt`).

## 1. Deletion ledger

- Ledger: `research/rust-port-deletions.json` (schema
  `tekmerion.rust-port-deletions/1`, 662,493 bytes).
- Human-readable ledger: `research/rust-port-deletions.md` (generated
  deterministically by `port_inventory --write`, 100,093 bytes).
- Schema: `schemas/tekmerion.rust-port-deletions.v1.json`; the schema baseline
  was regenerated with `schema_conformance --root . --write-baseline
  tests/t11_134_8_support/schema_baseline.json` (51 schemas).
- Counts (`ledger_counts.txt`, `ledger_summary.json`):
  - retired files: **310**
  - retired bytes: **8,593,974**
  - retired lines: **208,714**
  - frozen oracles retained: **12**
  - by subsystem: arithmetic-proof-experiments 103, corpus-mutation-sealed 55,
    dev-prototypes 13, discovery 1, evidence-benchmark 3, governance 12,
    measurement 12, reference-api 9, research-artifacts 2, tests 100
  - by phase: T11.131.2 9, .3 12, .4 3, .5 12, .6 55, .7 119, .8 100
  - by category: dev 25, discovery 1, research/dev-corpus 6,
    research/experiments 70, research/receipts 2, research/sealed 17,
    research/specs 2, tests 84, tools 103
  - by priority: P0 191, P1 119; by reason: `retired-after-native-port` 310
- Content digest: `sha256` over sorted
  `<path>\t<sha256>\t<bytes>\t<lines>\n` is
  `8023c064b07c447db9739b10e5969d8a6fd26d5cecdfa9ef6f179fc3d98427b4`.
- Every entry records path, bytes, lines, sha256, status `retired`, subsystem,
  category, phase, priority, target Rust owner, per-file port receipt, callers,
  retirement task/base commit/receipt, and note. All 310 entries are derived
  from the pre-deletion inventory/overrides; no hand-typed numbers.
- `research/rust-port-inventory.overrides.json` retains 322 rows: 12 `ported`
  (frozen oracles retained) and 310 `retired` (deleted files). The inventory
  and acceptance matrix keep full history (`files=322`) with `pending=0`.

## 2. Deleted and retained Python files

- Pre-deletion `.py` count: **322** (`python_files_before.txt`).
- Deleted `.py` count: **310**; `git status --porcelain -- '*.py'` has 310
  `D` entries and no non-deletion entry (`git_status_py.txt`,
  `git_status_py_count.txt`, `git_status_py_non_deletions.txt`; exact 310-path
  list is in `git_status_py.txt`).
- Post-deletion on-disk `.py` set: **12**, exactly the frozen oracle set
  (`python_files_after.txt`):
  - `tools/answer_self_containment.py`
  - `tools/classify_sealed_targets.py`
  - `tools/proof_access.py`
  - `tools/redteam_corpus.py`
  - `tools/redteam_pipeline.py`
  - `tools/reserve_populations.py`
  - `tools/reserve_scope.py`
  - `tools/reserve_v4_metadata.py`
  - `tools/sealed_report.py`
  - `tools/select_sealed_targets.py`
  - `tools/self_containment_replay.py`
  - `tools/self_containment_status.py`
- Frozen oracle digest check: `sha256sum` of all 12 paths matches every
  `sha256` in `research/rust-oracle-manifest.json`
  (`frozen_oracle_sha256_after.txt`, `frozen_oracle_manifest_expected.txt`,
  `frozen_oracle_check.diff` is empty, 12 lines in
  `frozen_oracle_count_after.txt`). `oracle_parity --verify-freeze --root .`
  returned rc=0 and `ORACLE_PARITY_FREEZE_OK ... oracles=12 bytes=569080`
  (`oracle_parity_verify_freeze.txt`).
- No non-frozen `.py` remains; no frozen oracle was modified.

## 3. Tooling and gate changes

- `src/tools/port_inventory.rs`
  - Supports retirement via the deletion ledger: missing files recorded as
    `retired` with recorded bytes/lines/sha256/target owner/receipt/notes are
    accepted into the historical inventory.
  - Fail-closed validation rejects unknown/duplicate/conflicting override or
    ledger paths, retired paths that exist on disk, a file absent from the
    ledger, ledger/override status or field conflicts, ledger entries without
    an override row, and frozen-oracle retention/digest/byte mismatches.
  - `--write` writes `research/rust-port-deletions.md`; `--check` verifies
    both ledger summary freshness and deletion ledger consistency.
  - Unit tests updated/added: retired-with-ledger accepted, missing retired
    without ledger refused, re-created deleted path refused, duplicate /
    conflicting / unknown ledger entries refused (`8 passed`).
- `src/tools/port_acceptance.rs` and
  `schemas/tekmerion.port-acceptance.v1.json` (additive)
  - `retired` is a completed non-pending status, reported separately from
    `ported`; retired rows have retirement state
    `retired-in-deletion-ledger`; frozen oracles remain
    `frozen-oracle-retained`.
  - Summaries: `rows=322 ported=12 retired=310 pending=0`; acceptance matrix
    regenerated deterministically (`--write` and `--check` rc=0).
- `src/tools/python_runtime_gate.rs`
  - The `python-file-unexpected` allowlist is the frozen oracle manifest plus
    non-retired inventoried files. A re-added deleted/retired `.py` file is
    refused, as is any new `.py` outside the frozen oracles. Invocation
    refusal behavior is unchanged; `exceptions=0`.
- `tests/t11_131_0_1_inventory_foundation.rs`,
  `tests/t11_131_8a_python_runtime_gate.rs`,
  `tests/t11_132_4_port_acceptance.rs`,
  `tests/t11_132_5_python_independence.rs`: expectations updated for retired
  rows, retired reintroduction refusal, and `ported=12 / retired=310 /
  pending=0`.
- Related retirement fixes required for green native tests:
  - `src/tools/failure_store.rs`: historical provenance sources are accepted
    as missing only when the deletion ledger records the same path with the
    exact recorded sha256 (`retired-in-deletion-ledger`); all other missing
    sources remain hard errors. Added a test for match, mismatch and no-ledger
    cases.
  - `src/tools/failure_store_seed.rs`: retired replay-script provenance uses
    the deletion-ledger historical digest when the file is gone, preserving
    the committed event bytes.
  - `src/tools/doctrine_progress.rs`: mechanism/evidence references point to
    native owners; `research/doctrine-progress.json/.md` regenerated and
    `--check` passes.
  - `src/tools/lemma_cache.rs`: default `algorithm_digest` source is
    `src/tools/lemma_cache.rs`; lemma-cache parity fixtures updated.
  - `src/tools/xcii684_recheck.rs`, `xcii695_reports.rs`,
    `xcii708_report.rs`, `xcii713_report.rs`, `xcii672_sweep.rs`,
    `xcii_widened_generator.rs`, `coverage_frontier.rs`, `attempt_budget.rs`,
    `instruction_sim_cache.rs`, `instruction_sim_core.rs`,
    `acceleration_policy.rs`, `reference_api.rs`, `sealed_bench.rs`,
    `sealed_perf_gate.rs`, `sealed_prereg.rs`: native source paths/digests
    and fixtures updated where they had recorded retired Python paths.
  - `tests/t11_131_2b_evidence_dimensions.rs` bound-observation fixture and
    `tests/t11_131_7d_*` / `t11_131_7g` / `t11_131_7h` fixtures refreshed
    for the native source identities and the HEAD `Cargo.lock`/`cap.sh`
    evidence identity.
  - `tests/t11_131_8a_batch/measurement_reports.rs`: xcii708 check now
    confirms the refreshed report (`report: OK`) instead of expecting the
    historical stale MISMATCH.
  - `tests/t11_131_7e_boundary_access_dev_prototypes.rs`: fixture creates the
    expected `research/axis-a` log directory before exercising persistent
    unlock.
- `research/dev-corpus/mont/mont_help_image.digest` now pins the native
  generator sources; `build_mont_help_image.sh` invokes
  `dev_corpus_mont_gen_mont_help_image`; `research/experiments/xcii710/
  run_event_trace.sh` invokes `experiment_xcii710_gen_event_trace`;
  `research/sealed/population2/census_compiler.sh` comment updated.
- `tools/cap.sh` and `tools/cap_rss.sh`: comment-only updates replacing
  deleted Python tool names (`tools/mem_policy.py`, `tools/re_adjudicate.py`,
  `tools/session_budget.py`, `tools/rss_sampler.py`) with their native owners;
  no behaviour change and `bash -n` passes for both.
- `research/specs/godiff/main.go` now invokes native `spec_godiff_compare`
  (env override `TEKMERION_GODIFF_COMPARE`, default relative release/debug
  binary) instead of `python3 compare.py`; spec docs point to the native
  oracle/compare binaries.
- `Cargo.toml` `[package.metadata.tekmerion.packaging].reference_cli` now
  names `src/bin/tekmerion_api.rs`.
- Active README/script/doc command references were migrated to native
  binaries: `README.md`, `dev/*/README.md`, `dev/todo_tracker/lint.md`,
  `research/dev-corpus/ct-loop/README.md`,
  `research/dev-corpus/mont/README.md`,
  `research/dev-corpus/product-lattice/README.md`,
  `research/experiments/*/README.md` (xcii464/655/664/666/669/672/678/684/
  694/695/708/710/712/713/771) and
  `research/experiments/xcii533/structured-residuals.md`,
  `research/failure-memory/README.md`,
  `research/sealed/{SELECTION,STRATA,barrier-manifest,reserve-populations,
  population3-plan,artifacts/README,population2/README,reserve2/README,
  reserve3/README,sealed-clean/README}.md`, `research/CHECKERS.md`,
  `research/DOCTRINE.md`, `research/03-INSTRUMENT.md`, and `research/specs/
  go-addmulvvw{,_difftest}.md`. Historical receipts remain unchanged.
  `research/evidence/x86.bignum_madd/README.md` is a member of a
  content-addressed evidence bundle whose manifest SHA-256 is pinned; it was
  left byte-identical rather than edited, and its old Python command remains
  historical text.
- Dependency/caller scan: `active_script_python3_scan.txt` is empty (no
  `python3` in `tools/*.sh` or `.githooks`); `active_surface_scan.txt`
  records the remaining active README mentions (frozen retained oracle
  references and explicit retirement notes only). Live callers found during
  the scan (the two shell scripts, go godiff harness, mont image pin/digest,
  Cargo metadata, READMEs and `xcii771` experiment command notes) were
  updated; no live caller invokes a deleted `.py` tool.

## 4. Validation outputs (actual)

All build/test commands ran under:
`tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0
CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test
--offline -j1 ...` (one at a time, `-j1`). Memory before: 97 GiB available
(`free_before.txt`); after: 99 GiB available (`free_after.txt`); disk after:
50G available (`disk_after.txt`). No cap refusal or OOM occurred.

### Repository tools / governance

- Before deletion:
  - `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=612454 markdown_bytes=51285` (`port_inventory_check_before.txt`)
  - `PORT_ACCEPTANCE_CHECK_OK rows=322 ported=322 pending=0 json_bytes=1156409 markdown_bytes=63603` (`port_acceptance_check_before.txt`)
  - `PYTHON_RUNTIME_GATE_OK files=65 lines=11877 exceptions=0` (`python_runtime_gate_before.txt`)
  - schema conformance: `ok:true`, 50 schemas, 0 breaking, 0 additive (`schema_conformance_before.json`)
  - `receipt_lint`: 0 offenders, 36 corrected receipts (`receipt_lint_before.txt`)
- After deletion/retirement:
  - `PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=612645 markdown_bytes=51596` (`port_inventory_write_after.txt`)
  - `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=612645 markdown_bytes=51596` (`port_inventory_check_after.txt`)
  - `PORT_ACCEPTANCE_WRITE_OK rows=322 ported=12 retired=310 pending=0 json_bytes=1154720 markdown_bytes=55755` (`port_acceptance_write_after.txt`)
  - `PORT_ACCEPTANCE_CHECK_OK rows=322 ported=12 retired=310 pending=0 json_bytes=1154720 markdown_bytes=55755` (`port_acceptance_check_after.txt`)
  - `PYTHON_RUNTIME_GATE_OK files=65 lines=11885 exceptions=0` (`python_runtime_gate_after.txt`)
  - `schema_conformance --root . --json`: `ok:true`, 51 schemas, 0 breaking, 0 additive, `errors: []` (`schema_conformance_after.json`)
  - `receipt_lint`: `receipt_lint: 0 offender(s), 36 corrected receipt(s)` (`receipt_lint_after.txt`)
  - `oracle_parity --verify-freeze --root .`: `ORACLE_PARITY_FREEZE_OK ... oracles=12 bytes=569080` (`oracle_parity_verify_freeze.txt`)

### Cargo tests

Final group logs are in the measurements directory:

- Group 1 (`test_results_final_group1.txt`): `t11_131_0_1_inventory_foundation`
  1, `t11_131_8a_python_runtime_gate` 12, `t11_131_8a_python_test_batch` 104,
  `t11_131_8b_python_test_batch` 85, `t11_131_8c_python_test_batch` 135,
  `t11_131_8d_python_test_batch` 193, `t11_131_8e_python_test_batch` 249,
  `t11_131_8f_python_test_batch` 236, `t11_131_8g_python_test_batch` 132,
  `t11_132_4_port_acceptance` 2, `t11_132_5_python_independence` 2 — all
  passed, 0 failed.
- Group 2 (`test_results_final_group2.txt`): `t11_131_6a_corpus_sealed_tools`
  20, `t11_131_6b_mutation_sealed_tools` 13, `t11_131_6c_remaining_tools` 5,
  `t11_131_6d_dev_corpus_generators` 7,
  `t11_131_6e_mutation_redteam_reserve` 7,
  `t11_131_6f_template_provenance_sealed_reports` 5,
  `t11_131_6g_sealed_clean_redteam` 9, `t11_132_1_oracle_parity` 6,
  `t11_132_6_rust_quality` 5, `t11_134_8_hardening_schema_lifecycle` 7,
  `readme_release_identity` 3, `axis_a_ledger` 7, `checker_controls` 4,
  `receipt_lint` 11 — all passed, 0 failed.
- Group 3 (`test_results_final_group3.txt`): `t11_131_7a` 9, `7b` 5, `7c` 9,
  `7d` 10, `7e` 9, `7f` 9, `7g` 5, `7h` 11, `7i` 5,
  `t11_131_2a_reference_api_core` 12, `t11_131_2b_evidence_dimensions` 12,
  `evidence_lifecycle` 26, `evidence_key` 4, `provenance_span` 11,
  `sealed_bench` 6, `xcii228_sealed_freeze` 5 — all passed, 0 failed.
- Port inventory library unit tests: 8 passed, 0 failed
  (`test_results_final_port_inventory_unit.txt`).
- Additional observed passes during the same validation: `t11_131_3` 13,
  `t11_131_4` 15, `t11_131_5` 10, `commit_subject` 16, `refusals` 25,
  `withholding_protocol` 3, `t11_134_12_agent_usability` 2,
  `t11_134_14_branch_explain` 6, `checker_controls` 4, `receipt_lint` 11 —
  0 failed.

## 5. Blob sizes and protected paths

- All changed/new files are below 8,388,608 bytes; `blob_sizes_over_limit.txt`
  is empty. Largest changed/new file: `research/axis-a/coverage-frontier.json`
  at 2,672,328 bytes; new deletion ledger `research/rust-port-deletions.json`
  is 662,493 bytes; measurements are all small. Full ordered list in
  `blob_sizes.txt`.
- `research/axis-a/proof-consultations.jsonl` has 0 lines
  (`proof_consultations_lines.txt`).
- No file under `.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, or answer
  text paths was opened, listed, unlocked or modified. The 12 frozen oracle
  digests were verified unchanged before/after.

## 6. Limitations / unverified

- `oracle_parity --replay` was not run (the frozen-oracle freeze verification
  and `t11_132_1_oracle_parity` tests ran instead); the replay requires the
  retained Python oracle environment and was beyond this bounded task.
- Historical generated reports and receipts (`research/axis-a/*.md`,
  `research/DASHBOARD.md`, `research/receipts/**`, and generated report
  bodies) retain deleted-path names as historical provenance text; their live
  commands/READMEs/scripts were migrated. One content-addressed evidence
  bundle file, `research/evidence/x86.bignum_madd/README.md`, is pinned by
  `MANIFEST.json` and was deliberately not edited.
- No non-frozen `.py` file remains on disk; there are no blocked deletions.
