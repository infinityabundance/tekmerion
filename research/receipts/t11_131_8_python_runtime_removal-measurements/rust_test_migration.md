# Rust test migration table (T11.131.8 part 1)

The 11 Rust integration suites below previously spawned `python3`. Every
execution now uses a native Rust binary/module; no suite spawns Python.

| Rust test file | Python invocation before | Native replacement |
|---|---|---|
| `tests/evidence_lifecycle.rs` | `tools/evidence_dimensions.py`; `tools/proof_access.py status`; `tests/bound_observation_fixture.py`; `tools/hand_choices.py`; inline CSV-cell helper; inline assessments JSON helper; inline schema check; inline `lzma.compress` | `CARGO_BIN_EXE_evidence_dimensions`; `CARGO_BIN_EXE_proof_access`; `support::build_bound_fixture` (native `tests/t11_131_8d_support/mod.rs`); `CARGO_BIN_EXE_hand_choices`; `script_support csv-field`; `tekmerion::tools::py_json`; native schema conditional in Rust (`json::parse_exact`); `tekmerion::tools::redteam_common::xz_compress` (system `xz`, same decoder family used by the native evidence-bundle validator) |
| `tests/commit_subject.rs` | `tools/commit_subject_check.py` (subject, `--staged`, `--commit`, `--selftest`) | `CARGO_BIN_EXE_commit_subject_check` |
| `tests/xcii230_selector_invariance.rs` | `tools/select_sealed_targets.py`; `tools/proof_access.py status` | `CARGO_BIN_EXE_select_sealed_targets`; `CARGO_BIN_EXE_proof_access` |
| `tests/receipt_lint.rs` | `tools/receipt_lint.py` (directory runs and `--self-test`) | `CARGO_BIN_EXE_receipt_lint` |
| `tests/sealed_bench.rs` | `tools/sealed_bench.py`; compiler command `python3 tests/fixtures/sealed/synthetic_compiler.py ...` | `CARGO_BIN_EXE_sealed_bench`; compiler command `CARGO_BIN_EXE_script_support synthetic-compiler --arch {arch} --object {object} --statement {statement} --out {out}` (fixture Python file untouched) |
| `tests/checker_controls.rs` | inline JSON mutation of `certificate.sha256`; `tools/evidence_dimensions.py --admit-strict` | `script_support json-set --key certificate.sha256 --value 000...`; `CARGO_BIN_EXE_evidence_dimensions --admit-strict` |
| `tests/xcii228_sealed_freeze.rs` | `tools/freeze_sealed_engine.py --out`; `tools/frozen_artifact.py verify --manifest` | `CARGO_BIN_EXE_freeze_sealed_engine`; `CARGO_BIN_EXE_frozen_artifact` |
| `tests/xcii218_sealed_targets.rs` | `tools/proof_access.py status`; `tools/select_sealed_targets.py --out` | `CARGO_BIN_EXE_proof_access`; `CARGO_BIN_EXE_select_sealed_targets` |
| `tests/withholding_protocol.rs` | `tools/evidence_dimensions.py --check-withholding` | `CARGO_BIN_EXE_evidence_dimensions` |
| `tests/evidence_key.rs` | `tools/evidence_dimensions.py --check-admission/--check-emission` | `CARGO_BIN_EXE_evidence_dimensions` |
| `tests/xcii227_strata.rs` | `tools/classify_sealed_targets.py --out` | `CARGO_BIN_EXE_classify_sealed_targets` |

Before/after occurrence counts (lines containing the string `python3`, from
`before_after_python_spawn.txt`; comments included in the before count):

| File | Before | After |
|---|---:|---:|
| `tests/evidence_lifecycle.rs` | 12 | 0 |
| `tests/commit_subject.rs` | 8 | 0 |
| `tests/xcii230_selector_invariance.rs` | 4 | 0 |
| `tests/receipt_lint.rs` | 4 | 0 |
| `tests/sealed_bench.rs` | 3 | 0 |
| `tests/checker_controls.rs` | 3 | 0 |
| `tests/xcii228_sealed_freeze.rs` | 2 | 0 |
| `tests/xcii218_sealed_targets.rs` | 2 | 0 |
| `tests/withholding_protocol.rs` | 2 | 0 |
| `tests/evidence_key.rs` | 2 | 0 |
| `tests/xcii227_strata.rs` | 1 | 0 |
