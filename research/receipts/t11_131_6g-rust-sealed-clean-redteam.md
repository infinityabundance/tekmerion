# T11.131.6g — Native Rust ports of sealed-clean, perf/preflight and red-team Python tools

- **Task:** T11.131.6g, port the remaining sealed-clean, performance-gate/preflight and red-team T11.131.6 Python tools to native Rust. This batch ports `tools/sealed_clean_batch.py`, `tools/sealed_clean_capture.py`, `tools/sealed_clean_fork_selftest.py`, `tools/sealed_clean_image.py`, `tools/sealed_clean_parallel_selftest.py`, `tools/sealed_perf_gate.py`, `tools/sealed_preflight.py`, `tools/redteam_corpus.py` and `tools/redteam_pipeline.py`, plus a native shared helper for the `tools/sealed_capture_binding.sh` lookup/extract contract.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging` (HEAD `4b5ee8c9` at start). Changes remain in the working tree for orchestrator publication.
- **Language:** Rust only. Python was prototype-only: no new `.py` file is added, no Python source is modified or deleted, and the native binaries/modules do not invoke a Python runtime. Python was executed only as a read-only reference for generating the committed parity fixtures and recording the Python-side reference outputs; the committed Rust tests run without Python. The only shell tool invoked by the native tools where inherited by design is `tools/cap.sh` for bounded memory-cap attacks/runs (not a Python runtime).
- **Fixtures:** `tests/fixtures/t11_131_6g/` — files=112 total_bytes=226216 max_bytes=108667 limit_bytes=8388608 over_limit=0 py_files=0 (`fixture_summary_actual.txt`, `fixture_sizes_and_sha256.txt`). No `.py`/`.pyc` files; every blob is below 8 MiB.
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines. No TODO, `research/todo-*`, `research/axis-a` generated ledger/dashboard, pinned baseline/threshold, decision, frozen sealed evidence, historical receipt/measurement, proof/bridge source, Python source, corpus/experiment data or answer text was modified (`git_and_protected.txt`). No HEAVY/HOL/proof/kernel/network attack was run; bounded native tests/demos use synthetic/temp fixtures, fixed-date temp git repositories, and read-only committed reports. Only documentation page fetches for the cited literature were made.

## 1. Files added / changed

Native Rust modules under `src/tools/`:
- `sealed_capture_binding.rs` — native `sealed_capture_binding` CLI/library implementing `lookup`/`extract` of the `tools/sealed_capture_binding.sh` contract (manifest binding, query digest verification, `===EXPECTED===` extraction).
- `sealed_clean_image.rs` — native `sealed_clean_image` CLI/library: explicit allowlist validation, deterministic image build, `ocamlobjinfo` parsing and dependency-closure checks, generated server/probe/rlimit sources, frozen manifest/freeze digest and meta generation, `audit` with exact file-set/digest/policy/external-input/meta/`library_trust_guard` checks.
- `sealed_clean_capture.rs` — native `sealed_clean_capture` CLI/library: image/freeze verification, object policy (ELF/arch/digest), allowlist/Mont_help/Dev_moduli refusal, environment filtering, deterministic plugin source generation, fork-server protocol/cleanup, attempt ledger and adjudication.
- `sealed_clean_batch.rs` — native `sealed_clean_batch` CLI/library: bounded worker planning, deterministic ordered batch records/digests/isolation normalization, descriptor validation, prebuilt and obligation jobs, batch protocol/adjudication/manifests.
- `sealed_clean_fork_selftest.rs` — native `sealed_clean_fork_selftest` CLI/library: live-server selftest driver and policy/adversarial checks.
- `sealed_clean_parallel_selftest.rs` — native `sealed_clean_parallel_selftest` CLI/library: bounded parallel/batch selftest driver and isolation/adversarial checks.
- `sealed_perf_gate.rs` — native `sealed_perf_gate` CLI/library: candidate validation, obligation/G3/dependency/info-flow/isolation checks, native certificate verification/tamper control, cold/warm benchmarks, paired sign test/median statistics, fail-closed decision/report, and native in-process contamination controls (11 required attack checks using ported libraries, no Python unittest).
- `sealed_preflight.rs` — native `sealed_preflight` CLI/library: blindness/relaxation parsing, freeze identity git checks, jail selftest runner, digest pins, blind-reserve leak checks, stamp writing.
- `redteam_common.rs` — shared native red-team harness helpers: suite recorder, output normalization, synthetic ELF/synthetic fixtures, xz compression matching Python's default single-threaded preset, bounded subprocess runner with timeout/process-group.
- `redteam_corpus.rs` — native `redteam_corpus` CLI/library: all 12 reviewer categories / 30 attacks using ported Rust libraries; `--alloc-probe` runs the existing memory-cap exhaustion check under `tools/cap.sh` with a native `try_reserve_exact` probe.
- `redteam_pipeline.rs` — native `redteam_pipeline` CLI/library: all 7 pipeline categories / 109 attacks using ported Rust libraries.

Edits to existing Rust files:
- `mod.rs` — declares the new modules.
- `library_trust_guard.rs` — exposes `evaluate_guard(&GuardArgs) -> (i32, String, String)` reused by the native contamination checks.
- `acceleration_policy.rs` — exposes existing policy/check functions (`load_policy`, `check_prohibited_text`, `check_manifest`, `check_server_enforcement`, `validate_policy`, `check_entry_document`, `check_environment_mapping`, `check_environment`, `check_isolation`, `run_firing_control`) for native reuse; no check weakened.
- `claim_assessment.rs` — exposes existing `validate_checked_verdict`.
- `sealed_spend_gate.rs` — exposes existing `safe_public_path`.
- `answer_self_containment.rs` — early refusal problems now return `Ok((problems, {}))` matching the Python API contract (callers previously handled both shapes); no refusal changed.
- `answer_version.rs` — duplicate-key adjudication error wording now matches Python (`duplicate JSON key 'status'`); refusal class unchanged.
- `port_inventory.rs` — caller-scan excludes for this receipt, measurements, test and fixtures.

Native Rust binaries under `src/bin/`: `sealed_capture_binding`, `sealed_clean_image`, `sealed_clean_capture`, `sealed_clean_batch`, `sealed_clean_fork_selftest`, `sealed_clean_parallel_selftest`, `sealed_perf_gate`, `sealed_preflight`, `redteam_corpus`, `redteam_pipeline`.

Wiring, inventory and tests:
- `research/rust-port-inventory.overrides.json` marks all nine scoped Python files as `ported` with receipt `research/receipts/t11_131_6g-rust-sealed-clean-redteam.md` and honest boundaries.
- `research/rust-port-inventory.json` and `research/rust-port-inventory.md` regenerated by `port_inventory --write` and pass `--check`; status counts after the batch are `ported: 222`, `pending: 100`, and `T11.131.6_pending` is empty (`inventory_status_summary.txt`).
- `tests/t11_131_6g_sealed_clean_redteam.rs` (9 integration tests) and committed Python-recorded reference fixtures under `tests/fixtures/t11_131_6g/`.
- `research/receipts/t11_131_6g-rust-sealed-clean-redteam.md` and `research/receipts/t11_131_6g-measurements/`.

## 2. Ported modules and parity

Parity matrix recorded from actual native test runs (`parity_matrix.txt`; full demo commands/outputs in `parity_demos.txt`, test outputs in `cargo_test_new.txt`/`cargo_test_new_nocapture.txt`):

```
CHECK fixtures_summary: files=111 total_bytes=226087 max_bytes=108667 limit_bytes=8388608 over_limit=0 py_files=0
CHECK selftest_missing_server_refusals: exact=true n=2
CHECK sealed_clean_batch_parity: exact=true plan_cases=3 worker_plan_cases=8 descriptor_cases=6
CHECK capture_binding_cases: exact=true n=7
CHECK sealed_perf_gate_parity: exact=true candidate_refusals=10 decide_cases=6 tamper_cert_sha256=e96760bbfe72f86eac005916afd9888e724c42cc2715f82cadee68dc01b64ba5
CHECK sealed_clean_image_parity: exact=true audit_cases=7 build_manifest_sha256=943691413a73db0ab5b6d4c8f7a1be50e1a281d55b08d20901d5457d36ce6861 build_meta_sha256=6f2e2dcdd8c6d9fad27cc253aebd16026572a1c75f08e02358931014ad30ccec
CHECK sealed_clean_capture_parity: exact=true refusal_cases=7 plugin_source_sha256=618aea9169e6b2850ddd165305a6d4fda0dd3efdf49eb4da73c0d07900361fba
CHECK sealed_preflight_parity: exact=true cases=6 commit=cc1fb7b4e5ef77b3a97a5d810378ceb45a66110d stamp_exact=true
CHECK redteam_corpus_parity: counts_exact=true attacks=30 outcome_exact=30 excerpt_exact=29 excerpt_documented=1 deterministic_rerun=true committed_reports_unchanged=true
CHECK redteam_pipeline_parity: counts_exact=true attacks=109 outcome_exact=109 excerpt_exact=108 excerpt_documented=1 deterministic_rerun=true committed_reports_unchanged=true
```

| Python source | Native Rust owner | Parity / honest boundary |
|---|---|---|
| `tools/sealed_capture_binding.sh` (helper) | `src/tools/sealed_capture_binding.rs` + bin | Lookup present/no-query/absent/wrong-query and extract good/empty/duplicate transcript outputs, stderr and exit codes match recorded shell-reference fixtures exactly (7/7). |
| `tools/sealed_clean_image.py` | `src/tools/sealed_clean_image.rs` + bin | Clean audit with/without meta, extra-file/digest/token/protocol/meta-mismatch refusals match recorded Python exactly (7 audit cases). Synthetic build (compact allowlist + temp library + committed server source) matches Python's normalized summary, manifest SHA-256 (`94369141…`) and meta SHA-256 (`6f2e2dcd…`) byte-for-byte; built-image audit matches. Honest boundary: no real HOL/OCaml image build was rerun; `ocamlobjinfo` closure code is native but only the synthetic build (no compiled units) is exercised here. |
| `tools/sealed_clean_capture.py` | `src/tools/sealed_clean_capture.rs` + bin (+ `sealed_capture_binding.rs`) | Refusal paths match recorded Python exactly (7 cases: extra `mont_help`/`dev_moduli`, bad task id, missing statement, `/etc/passwd` object, malformed object, object digest mismatch); generated plugin source matches Python byte-for-byte (SHA-256 `618aea91…`). Honest boundary: live kernel/OCaml plugin compile and fork-server execution were not exercised; policy/refusal and generation paths are covered. |
| `tools/sealed_clean_batch.py` | `src/tools/sealed_clean_batch.rs` + bin | `--plan-only` success, insufficient-memory refusal (rc 3) and duplicate-id refusal (rc 2) match recorded Python exactly (3 CLI cases); 8/8 `compute_worker_plan` cases and 6/6 `validate_descriptors` cases match Python results/errors. Honest boundary: live fork-server batch execution not exercised (no warm server/image); deterministic record/digest functions are native and covered by the ported pipeline/self-tests. |
| `tools/sealed_preflight.py` | `src/tools/sealed_preflight.rs` + bin | Over fixed-date temp git fixtures, stdout/stderr/rc and normalized JSON stamp match Python for the clean pass plus unrecorded-relaxation, branch-tag, allowlist-leak, selected-population-leak and malformed-reserve refusals (6/6 cases; commit `cc1fb7b4…`). Honest boundary: jail selftest is exercised with `/bin/true` (same as the Python unit fixture), not the live HOL jail; cap wrapper path is native port but not run in fixtures. |
| `tools/sealed_perf_gate.py` | `src/tools/sealed_perf_gate.rs` + bin | 10 candidate-validation refusal cases match Python stdout/stderr/rc exactly; `decide` 6/6 cases, sign-test 4/4, median 3/3, field-error 3/3 and tampered-certificate SHA-256 (`e96760bb…`) match Python-recorded values. The bounded capped end-to-end candidate run produced the same summary/decision shape as Python (`ok=false passed=11/12 failed=['permitted_dependencies_unchanged']` because this working tree has uncommitted source changes; `contamination_tests_pass=pass`; native contamination ran 11/11 checks). Honest boundaries: median speedup in the full run is a volatile measured value (not asserted equal); the report's contamination `modules` labels are native labels and `tests_ran=11` because the native gate executes 11 in-process attack controls instead of Python unittest modules; the pre-existing `acceleration_policy::check_server_enforcement` still performs source-text marker checks against the prototype Python source files (no Python runtime execution) — see next step. |
| `tools/sealed_clean_fork_selftest.py` | `src/tools/sealed_clean_fork_selftest.rs` + bin | Missing-server-binary refusal matches recorded Python stdout/stderr/rc exactly. Honest boundary: live warm HOL image/fork-server isolation selftest was not exercised (requires a warm sealed-clean image and `sealed_clean_server.exe`, not built in this bounded batch); full policy/adversarial check code is native. |
| `tools/sealed_clean_parallel_selftest.py` | `src/tools/sealed_clean_parallel_selftest.rs` + bin | Missing-server-binary refusal matches recorded Python stdout/stderr/rc exactly. Honest boundary: live parallel worker isolation/concurrency selftest was not exercised (warm server/image not built); bounded planning/validation code is native and shared with tested batch/capture code. |
| `tools/redteam_corpus.py` | `src/tools/redteam_corpus.rs` + `redteam_common.rs` + bin | Current Python reference run recorded as fixture; native run matches counts/category order/attack IDs/categories/targets/expected refusals/refused flags/actual_rc/actual_outcome for 30/30 attacks; 29/30 evidence excerpts byte-identical, 1 documented difference (`rx-cap-memory-exhaustion`: native `MemoryError` line vs Python traceback; same rc=1, cap summary, refused outcome and exhausted/failed ledger fields); commands are native (`0/30` equal Python command strings); repeated native runs byte-identical; committed `research/axis-a/redteam-permanent-corpus.{json,md}` unchanged. |
| `tools/redteam_pipeline.py` | `src/tools/redteam_pipeline.rs` + `redteam_common.rs` + bin | Current Python reference run recorded as fixture; native run matches counts/order/attack fields/refused flags/actual_rc/actual_outcome for 109/109 attacks; 108/109 evidence excerpts byte-identical, 1 documented difference (`ch-malicious-extra-argument`: concise native unrecognized-argument error vs Python argparse usage prose; same rc/refusal token); commands are native; repeated native runs byte-identical; committed `research/axis-a/redteam-pipeline.{json,md}` unchanged. |

Normalization is limited to volatile values only: temp fixture roots replaced with `<ROOT>` where outputs echo paths; the red-team suites' own normalization of temp paths/PIDs/`cap.sh` sampled fields is unchanged from the Python prototype; `evidence_excerpt` comparisons are exact except for the two documented exception-text differences.

Test coverage in `tests/t11_131_6g_sealed_clean_redteam.rs` (9 tests, 2.70s): `capture_binding_cli_parity`, `sealed_clean_image_audit_and_build_parity`, `sealed_clean_capture_refusal_and_plugin_source_parity`, `sealed_clean_batch_plan_and_functions_parity`, `sealed_preflight_parity`, `selftest_missing_server_refusals_parity`, `sealed_perf_gate_candidate_refusals_and_functions_parity`, `redteam_corpus_and_pipeline_parity`, `fixtures_are_small_and_python_free`. No test invokes Python.

## 3. Remaining blockers and next step

There are no remaining `T11.131.6` pending rows (`T11.131.6_pending []`). Remaining pending rows are T11.131.8 test/prototype-removal work (100) and are outside this batch.

Honest limits for future work: (1) live sealed-clean fork-server/parallel/capture execution was not exercised because the warm HOL image/server binary is not built in this bounded batch; native implementations and bounded refusal/policy tests are present; (2) real HOL/OCaml image build and `ocamlobjinfo` closure parsing were not exercised against live `.cmx` inputs (synthetic build parity only); (3) the full performance gate was run once under the 8G cap on the committed candidate (decision matched expected dirty-tree failure) but its median speedup is volatile and not pinned; (4) for T11.131.8 Python source removal, `acceleration_policy::check_server_enforcement` (pre-existing port) still reads marker text from prototype Python files `tools/sealed_clean_capture.py` and `tools/library_trust_guard.py`; it should be repointed to native Rust sources/decisions in that batch without weakening the required-marker checks. Next step: T11.131.8 Python tests/runtime removal.

Literature consulted (`literature_sources.txt`): NIST SP 800-190 "Application Container Security Guide" (September 2017, DOI 10.6028/NIST.SP.800-190, `https://csrc.nist.gov/pubs/sp/800/190/final`; isolation/image/content-trust guidance used as reference for sealed-clean image audit and fork/worker isolation checks); OWASP Web Security Testing Guide (project page, `https://owasp.org/www-project-web-security-testing-guide/`; structured security-testing methodology reference for bounded adversarial suites); SLSA Provenance v1.0 (`https://slsa.dev/spec/v1.0/provenance`, predicate `https://slsa.dev/provenance/v1`; digest-bound provenance and verification boundaries for sealed build/gate/evidence records). All three pages were fetched on 2026-12-21 and used as documentation only; no external code or data was committed, and no claim depends on an un-fetched or fabricated source.

## 4. Actual commands and outputs

### Memory, builds and tests

`free -g` before builds/runs (`free_g.txt`):
```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          68          51           0           6          56
Swap:            125         125           0
```

Full crate build under the 8G cap (`cargo_build_full.txt`, rc=0; note the env overrides used under the 8G cap in addition to Cargo's default dev profile):
```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo build --offline
cap.sh: preflight memory available_gb=56 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
...
warning: `tekmerion` (lib) generated 194 warnings (run `cargo fix --lib -p tekmerion` to apply 100 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 17.40s
cap.sh: group=46708 rc=0 sampled_group_peak_rss_kb=6843424 max_process_vmhwm_kb=3409944 elapsed_s=17.524
```

Scoped new-bin build under the same cap (`cargo_build_new_bins.txt`, rc=0):
```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo build --offline --bin sealed_capture_binding --bin sealed_clean_image --bin sealed_clean_capture --bin sealed_clean_batch --bin sealed_clean_fork_selftest --bin sealed_clean_parallel_selftest --bin sealed_perf_gate --bin sealed_preflight --bin redteam_corpus --bin redteam_pipeline
cap.sh: preflight memory available_gb=56 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
...
    Finished `dev` profile [unoptimized] target(s) in 0.01s
cap.sh: group=58409 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
```

New focused tests (`cargo_test_new.txt` and no-capture run `cargo_test_new_nocapture.txt`, rc=0):
```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_6g_sealed_clean_redteam
cap.sh: preflight memory available_gb=56 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
running 9 tests
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.70s
cap.sh: group=58667 rc=0 sampled_group_peak_rss_kb=58748 max_process_vmhwm_kb=34732 elapsed_s=2.935
```

Existing relevant tests (`cargo_test_existing.txt`, rc=0; 9 test binaries):
```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_2b_evidence_dimensions --test t11_131_5_governance_tools --test t11_131_6a_corpus_sealed_tools --test t11_131_6b_mutation_sealed_tools --test t11_131_6c_remaining_tools --test t11_131_6e_mutation_redteam_reserve --test t11_131_6f_template_provenance_sealed_reports --test t11_131_7c_arithmetic_lattice_policy_tools --test t11_131_7d_cache_prediction_snapshot_report_tools
cap.sh: preflight memory available_gb=57 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
running 12 tests ... test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.75s
running 10 tests ... test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.83s
running 20 tests ... test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.09s
running 13 tests ... test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
running 5 tests ... test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
running 7 tests ... test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.63s
running 5 tests ... test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 22.33s
running 9 tests ... test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.85s
running 10 tests ... test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.33s
cap.sh: group=59846 rc=0 sampled_group_peak_rss_kb=1283736 max_process_vmhwm_kb=353136 elapsed_s=45.505
```

### Inventory

`port_inventory --write` / `--check` (`port_inventory_write_check.txt`):
```
$ target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=464623 markdown_bytes=50857
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
$ target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=464623 markdown_bytes=50857
```

Inventory status summary (`inventory_status_summary.txt`): `status_counts {"pending": 100, "ported": 222}`, `T11.131.6_pending []`.

### Parity demos and fixtures

Actual native-binary demo runs on compact fixtures/temp/read-only inputs are in `parity_demos.txt` (capture binding lookup/extract/absent; image audit clean/extra-file/synthetic build with manifest/meta hashes; capture `mont_help` refusal; batch plan success/insufficient memory; fork/parallel selftest missing-server refusals; preflight ok fixture with stamp; perf gate candidate refusal and capped full candidate run with decision/contamination lines; red-team corpus/pipeline JSON with saved Rust reports and hashes). Fixture file hashes/sizes are in `fixture_sizes_and_sha256.txt` and `fixture_summary_actual.txt`.

### Receipt lint and git state

`python3 tools/receipt_lint.py` (`python_receipt_lint.txt`, rc=0):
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

`git diff --stat` and protected-path check (`git_and_protected.txt`):
```
$ git diff --stat
 research/rust-port-inventory.json           | 139 ++++++++++++++++------------
 research/rust-port-inventory.md             |  48 +++++-----
 research/rust-port-inventory.overrides.json |  56 +++++------
 src/tools/acceleration_policy.rs            |  20 ++--
 src/tools/answer_self_containment.rs        |  54 ++++++++---
 src/tools/answer_version.rs                 |  11 +-
 src/tools/claim_assessment.rs               |   2 +-
 src/tools/library_trust_guard.rs            |  66 ++++++------
 src/tools/mod.rs                            |  11 +++
 src/tools/port_inventory.rs                 |   4 +
 src/tools/sealed_spend_gate.rs              |   2 +-
 11 files changed, 244 insertions(+), 169 deletions(-)
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```
Untracked new files (shown in `git status --short` in `git_and_protected.txt`) are the new Rust modules/bins, the test, fixture directory and this receipt/measurements; no scratch/debug artefacts were written outside `.bench/t11_131_6g/` (git-ignored).
