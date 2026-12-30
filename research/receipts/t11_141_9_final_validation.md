# T11.141.9 — Combined T11.141 working-tree validation and one full offline test suite

- **Date (Coordinated Universal Time, UTC):** 2026-12-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging`, `ee49e2c539f594947aca83883bfa7d1f83f81351` plus the T11.141.3/.4/.5/.6/.7/.8 working tree (published as `7721a849398b6a3abcd4d7b422af1e928ac53571` after this validation; §6 records the post-refresh reruns). Two pre-existing untracked files were left untouched: `Tekmerion 898 proof compiler roadmap.md` and `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`.
- **Task:** validate the combined tree; run one full offline no-fail-fast Rust test suite sequentially under the mandatory cap; fix only stale expected values or fixtures caused by the intentional T11.141.3/.5 changes; run the light checks; record actual outputs. The subagent made no git write; the orchestrator handles commits and pushes.
- **Write set:** this receipt, `research/receipts/t11_141_9_final_validation_measurements/**`, scratch under the git-ignored `.bench/t11_141_9/**`, and stale fixture expectations: `tests/fixtures/t11_131_2a/failure_store_verify.txt`, `tests/fixtures/t11_131_6a/arm_registry_coverage/expected.json`, `tests/fixtures/t11_131_7h/xcii708_report.json`, their refresh snapshots under `tests/fixtures/t11_136_7_refresh_sources/`, `research/fixture-refresh-manifest.json` (reason text only), and the deterministic regenerated `research/experiments/xcii708/report.json` / `report.md`. No `src/**`, `tools/**`, TODO/README/CHANGELOG, coverage/admission/sealed/protected file was edited.
- **Measurements:** `research/receipts/t11_141_9_final_validation_measurements/`. Every file is below 8,388,608 bytes (largest is `full_suite_run2_before_fixture_fixes.out`, 635,154 bytes; the measurement directory total is about 1.8 M).

**Abbreviations:** API means application programming interface; JSON means JavaScript Object Notation; LLVM means the LLVM compiler backend; OOM means out of memory; RSS means resident set size; SHA-256 means Secure Hash Algorithm 256-bit; UTC means Coordinated Universal Time.

## 0. Compliance and resource record

- **Python rule (`AGENTS.md` §11).** No Python interpreter or Python tool was used for any inspection, edit, build, test or check, and no `.py` file was read, created or edited. JSON fixture snapshots were rebuilt with `jq`, and the xcii708 report was regenerated with the native `target/debug/experiment_xcii708_report` binary.
- **Protected/sealed state.** No proof tree, protected query, held-out target, sealed outcome, reserve or admission ledger was read or modified. `freeze_sealed_engine --verify` and `frozen_artifact verify` read the sealed manifest only.
- **Memory preflight (`AGENTS.md` §7a).** The initial `free -g` in `preflight.txt` reported available 41 GiB (`MemAvailable` 43,972,456 kB). The 16 GiB default was not requested because the three-times rule requires 48 GiB available. The cap chosen for the full suite was **12G** (`3 × 12 = 36 GiB`, leaving at least 5 GiB headroom over the 41 GiB initial available and 8 GiB over the 44 GiB at launch); the actual wrapper preflight line was:
  ```text
  cap.sh: preflight memory available_gb=42 requested_cap_kb=12582912 required_available_kb=37748736 safety_factor=3 verdict=allow override=0
  ```
  (for the first 12G attempt; the successful 12G run recorded `available_gb=44`). No override was used.
- **Build-time LLVM OOM under `codegen-units=1`.** The first full-suite attempt (`full_suite_attempt1_cgu1_llvm_oom.out`, exit 101) passed preflight but the library compile aborted with `rustc-LLVM ERROR: out of memory` (`cap.sh: group=1934753 rc=101 sampled_group_peak_rss_kb=9381072 max_process_vmhwm_kb=9227496 elapsed_s=135.182`). Following the process-local override already recorded in `research/receipts/t11_141_3_scalar_karatsuba_production.md`, subsequent runs exported `CARGO_PROFILE_DEV_CODEGEN_UNITS=8` and `CARGO_PROFILE_TEST_CODEGEN_UNITS=8` (no source or Cargo.toml edit). The 12G suite then completed.
- **Host memory collapse during validation.** After the 12G run, the host editor (`zed-editor`, RSS about 96 GB) reduced `MemAvailable` to 9–11 GiB (`free_before_targeted_reruns.txt`, `free_before_full_rerun.txt`). The 12G and 8G caps were then refused by the wrapper (`preflight_12g_refused.out`, `preflight_8g_refused.out`, rc=3), while the largest compliant cap was **3G** (`3 × 3 = 9 GiB`; `preflight_3g_allow.out`, `verdict=allow override=0`). The four fixture-fix target reruns and the final full-suite rerun used that 3G cap. No cap override or lower-safety shortcut was used.

## 1. Full-suite runs (exact commands and results)

The commanded suite form was:

```text
tools/cap_cargo.sh --timeout 3600 <CAP> -- cargo test --offline -j1 --no-fail-fast > <log> 2>&1
```

### 1.1 Baseline full suite on the combined tree (12G, before fixture fixes)

- Log: `full_suite_run2_before_fixture_fixes.out` (635,154 bytes).
- Command: `CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 tools/cap_cargo.sh --timeout 3600 12G -- cargo test --offline -j1 --no-fail-fast > .../full_suite_run2_before_fixture_fixes.out 2>&1`
- Cap lines (verbatim):
  ```text
  cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
  cap.sh: preflight memory available_gb=44 requested_cap_kb=12582912 required_available_kb=37748736 safety_factor=3 verdict=allow override=0
  cap.sh: group=1942920 rc=101 sampled_group_peak_rss_kb=1570372 max_process_vmhwm_kb=1406828 elapsed_s=1390.925
  ```
- Test result lines: **582**; totals: **4799 passed, 12 failed, 9 ignored**; `error: 10 targets failed`; exit 101.
- Failing targets: `evidence_lifecycle`, `t11_118_20_cross_family_transfer`, `t11_131_2a_reference_api_core`, `t11_131_2b_evidence_dimensions`, `t11_131_6a_corpus_sealed_tools`, `t11_131_7d_cache_prediction_snapshot_report_tools`, `t11_131_7h_experiments_batch3`, `t11_131_8a_python_test_batch`, `t11_131_8f_python_test_batch`, `t11_131_8g_python_test_batch`.

### 1.2 Final full suite after fixture fixes (3G, narrowed host memory)

- Log: `full_suite.out` (596,180 bytes; `full_suite.exit` records `EXIT=101`).
- Command: `CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 tools/cap_cargo.sh --timeout 3600 3G -- cargo test --offline -j1 --no-fail-fast > .../full_suite.out 2>&1`
- Cap lines (verbatim):
  ```text
  cap.sh: preflight memory available_gb=9 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
  cap.sh: group=2170085 rc=101 sampled_group_peak_rss_kb=1520708 max_process_vmhwm_kb=1435612 elapsed_s=1229.955
  ```
- Test result lines: **582**; totals: **4794 passed, 17 failed, 9 ignored**; `error: 7 targets failed`; exit 101.
- The four fixture-fixed targets no longer fail. The remaining 6 targets / 8 tests are the stale-evidence failures listed in §3. The additional 9 failures in `t11_131_8d_python_test_batch` (8 tests) and `t11_131_8f_python_test_batch::sealed_clean_tomont` (1 test) are **host-memory preflight refusals**, not code regressions: they failed with `REFUSED plan: insufficient-available-memory: available_mb=9534 required_mb=12288 (3x safety factor)` and `cap.sh: REFUSE: available=8G < 3x requested cap (4194304 kB; need 12582912 kB)`. Both passed in the 12G baseline run (`full_suite_run2_before_fixture_fixes.out`: `test result: ok. 195 passed` for `t11_131_8d_python_test_batch` at line 9390 and `sealed_clean_tomont::cold_tomont_build_only_plan_and_poisoned_plugin_refusal ... ok` at line 9871).

## 2. Stale fixture repairs actually made (and targeted reruns)

All 12 baseline failures were inspected. Four were pure stale expectations caused by the intentional T11.141.3 change to `src/tools/emit.rs` (old SHA-256 `83f3e1c75e2bcf8b227d32f295eb599551c7e3632a6e070db0a1014534fcd0aa`; current `78563963e5b2dc239ed482901a88092c4944642c83d81ce0adb085be60c507ba`):

| File | Change | New SHA-256 |
|---|---|---|
| `tests/fixtures/t11_131_2a/failure_store_verify.txt` | current `src/tools/emit.rs` digest in the recorded verify stdout | `5d696e17935fbc5fc24baac097fa06caaabaaf6698534afe6d4797f448016e8b` |
| `tests/fixtures/t11_136_7_refresh_sources/failure_store_verify.txt` | same refresh snapshot | `5d696e17935fbc5fc24baac097fa06caaabaaf6698534afe6d4797f448016e8b` |
| `tests/fixtures/t11_131_6a/arm_registry_coverage/expected.json` | `registry_source_sha256` for `src/tools/emit.rs` | `2a4c42b16a6fb641941c678ccedcf585b297cfde87fd691a4b77dca616e84fcc` |
| `research/experiments/xcii708/report.json` | regenerated by native `experiment_xcii708_report`: only emit inventory moved (lines 46507→46815, bytes 2114643→2127370) | `c1aaabacf132ae96811b03917a1830f30dc928b4ad530c804680539251802b2e` |
| `research/experiments/xcii708/report.md` | same native regeneration | `7492f89e1be946c605dccbb60c356df654be5195f90d8e370619b17ba7acda7e` |
| `tests/fixtures/t11_131_7h/xcii708_report.json` (and refresh snapshot) | rebuilt with `jq` from the native report JSON/Markdown | `b739dd097e5ba180b68cdc4c2653fcc733bde5d7fb234425dd8a36e40e89a2de` |
| `research/fixture-refresh-manifest.json` | appended the T11.141.3 reason text for the two refreshed entries; `--apply` run recorded in `fixture_refresh_apply.out` | `21ac50d5fd0baf3126b4380b30de1c90d034361f4eeecffb44cf50a5079403b7` |

No assertion was weakened. In particular, `tests/fixtures/t11_131_2b/generation_ed.csv` was **not** updated to accept `construction_records 10 invalid 5`; that would weaken the invariant.

Targeted reruns under the compliant 3G cap (all sequential):

| Target | Command cap | Result | Log |
|---|---|---|---|
| `t11_131_2a_reference_api_core` | `--timeout 1800 3G` | **12 passed, 0 failed**; `cap.sh: group=2165946 rc=0 ... elapsed_s=0.699` | `target_t11_131_2a_reference_api_core_rerun.out` |
| `t11_131_6a_corpus_sealed_tools` | `--timeout 1800 3G` | **22 passed, 0 failed**; `cap.sh: group=2166300 rc=0 ... elapsed_s=1.169` | `target_t11_131_6a_corpus_sealed_tools_rerun.out` |
| `t11_131_7h_experiments_batch3` | `--timeout 1800 3G` | **11 passed, 0 failed**; `cap.sh: group=2166892 rc=0 ... elapsed_s=1.150` | `target_t11_131_7h_experiments_batch3_rerun.out` |
| `t11_131_8a_python_test_batch` | `--timeout 1800 3G` | **104 passed, 0 failed**; `cap.sh: group=2167498 rc=0 ... elapsed_s=7.200` | `target_t11_131_8a_python_test_batch_rerun.out` |
| `t11_136_7_fixture_refresh` | `--timeout 900 3G` | **4 passed, 0 failed**; `cap.sh: group=2169927 rc=0 ... elapsed_s=0.052` | `target_t11_136_7_fixture_refresh_rerun.out` |

## 3. Remaining failures (outside the allowed write set)

All eight remaining test failures in the final run have one of two root causes in evidence/ledger files this task was forbidden to edit; none is a source regression introduced here, and each was present in the baseline run too.

1. **Stale construction-record evidence (`research/axis-a/construction-records/`).** Five records still pin the old `src/tools/emit.rs` SHA-256 (`83f3e1c7…`): `x86.bignum_deamont_p256_alt`, `x86.bignum_deamont_p384`, `x86.bignum_deamont_p384_alt`, `x86.bignum_demont_p384`, `x86.bignum_demont_p384_alt`. They cause:
   - `evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row` (panics at `tests/evidence_lifecycle.rs:214`; output reports `construction_records 10 invalid 5`);
   - `t11_131_2b_evidence_dimensions::historical_generation_matches_recorded_python_outputs` (fixture expects `construction_records 15 invalid 0`; actual has `10 invalid 5`);
   - `t11_131_8g_python_test_batch::template_provenance::{negative_mutations_are_refused, source_tags_schema_and_construction_records}` (same five stale digests).
   These are admission/coverage evidence and were deliberately not hand-edited. The native `template_provenance` supports the sanctioned `--refresh-evidence` path, which the orchestrator should decide on.
2. **Frozen preregistration digest (`research/receipts/t11_118_20_preregistration.json`).** Its `freeze.source_digests` entry for `src/tools/emit.rs` is `83f3e1c7…` while live is `78563963…`, failing `t11_118_20_cross_family_transfer::{preregistration_is_frozen_and_verifies_against_live_state, cli_run_verifies_preregistration_and_writes_measurement}`. A preregistered freeze record was not rewritten by this validation task.
3. **Pending-repair ledger drift (`research/axis-a/self-containment-pending-repair.json` / `.md`).** The T11.141.3 `emit.rs` line-number movement changed emitter-origin provenance lines; `pending_repair_ledger --check` reports `DRIFT`. This fails `t11_131_7d_cache_prediction_snapshot_report_tools::pending_repair_ledger_cli_api_parity` and `t11_131_8f_python_test_batch::pending_repair_ledger::no_mutation_of_coverage_evidence_answer_inputs`. The drift was already documented as source drift in `research/receipts/t11_141_8_self_containment_repair_census.md` §0; it is a coverage/axis-a ledger and was not edited.

## 4. Light checks (actual outputs in `check_*.out`)

| Check | rc | Actual result summary |
|---|---:|---|
| `target/debug/receipt_lint research/receipts` | 0 | `receipt_lint: 0 offender(s), 49 corrected receipt(s)` |
| `target/debug/receipt_lint .` | 1 | `1 offender(s)` — the pre-existing untracked `Tekmerion 898 proof compiler roadmap.md` (`[acronym-undefined:DSFB]`); unrelated to this task |
| `target/debug/todo_lint --root .` | 0 | `todo_lint: OK TODO.md=76056 bytes limit=100000 index=research/todo-index.json ...` |
| `target/debug/todo_index --root . --check` | 0 | `todo_index: OK` |
| `target/debug/fixture_refresh --root . --check` | 0 | `fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json` |
| `target/debug/freeze_sealed_engine --verify` | 0 | `freeze_sealed_engine: verify=ok manifest=.../research/sealed/frozen.json` |
| `target/debug/frozen_artifact verify --manifest research/sealed/frozen.json` | 0 | `verify=ok artifacts=2 store=research/sealed/artifacts` |
| `target/debug/t11_128 doctrine-laws --root . --check` | 0 | `doctrine_laws: OK laws=6 capabilities=7 checklist_entries=19 todo_items=79 grandfathered=79 new_declared=0 problems=0` |
| `target/debug/research_dashboard --root . --check` | 0 | `research_dashboard: OK (accepted=287/898, unsupported=611; metrics match ...)` |
| `target/debug/semantic_coverage_metrics --root . --check` | 0 | `semantic_coverage_metrics: OK accepted=287 strict_self_contained=254` |
| `target/debug/math_dependency_metrics --root . --check` | 0 | `math_dependency_metrics: OK json=... md=... L_math=3.543210` |
| `target/debug/coverage_frontier_metamorphic --root . --check` | 0 | `coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True` |
| `target/debug/decision_0036_audit --root . --check --git-check` | 0 | `decision_0036_audit: OK modules=45 wired_production=3 wired_shared=1 prototypes=26 diagnostic=15` |

`template_provenance --check` was not run as a light check because its stale-census status was already known and listed as expected; its test failures are recorded in §3.1.

## 5. Next actions for the orchestrator

1. Decide whether to sanitise the stale evidence produced by the T11.141.3 `emit.rs` edit: refresh the five `research/axis-a/construction-records/*.construction.json` digests through the sanctioned `template_provenance --refresh-evidence` path, refresh `research/axis-a/self-containment-pending-repair.{json,md}` through the native `pending_repair_ledger --write`, and update the frozen preregistration digest if the freeze policy permits (or record a decision that the preregistration stays pinned).
2. Once those evidence files are refreshed and host memory recovers (the editor currently holds ~96 GB RSS), rerun the full suite at the 16G default if available is ≥48 GiB, or at the largest 3×-compliant cap; re-check `tests/fixtures/t11_131_2b/generation_ed.csv` under the manifest protocol if the construction records become valid again.
3. Commit the working tree (including the eight stale-fixture updates listed in §2, all under the 8 MiB blob rule).

## 6. Post-refresh verification actually performed (orchestrator, 2026-12-30 UTC)

After §1–§4 were recorded, the orchestrator performed the sanctioned evidence refreshes and re-ran the previously failing test executables directly (the already-built `full_suite` binaries, avoiding any recompile under the collapsed host memory).

Sanctioned native refreshes:

- `target/debug/template_provenance --root . --refresh-evidence src/tools/emit.rs` then `--write`: refreshed the five stale construction records (`x86.bignum_deamont_p256_alt`, `x86.bignum_deamont_p384`, `x86.bignum_deamont_p384_alt`, `x86.bignum_demont_p384`, `x86.bignum_demont_p384_alt`) to current `src/tools/emit.rs` SHA-256 `78563963e5b2dc239ed482901a88092c4944642c83d81ce0adb085be60c507ba`; `research/axis-a/construction-records/hand-choices.csv` updated.
- `target/debug/pending_repair_ledger --root . --write` and `target/debug/self_containment_repair --root . --write`: regenerated `research/axis-a/self-containment-pending-repair*.{json,md}` (33 pending, 12 unbound, 287/898).
- `target/debug/cross_family_transfer --write-prereg research/receipts/t11_118_20_preregistration.json --fixture-manifest tests/fixtures/t11_118_20/manifest.json` and `--check-prereg`: OK.
- `evidence_dimensions --historical-audit` CSV copied into `tests/fixtures/t11_131_2b/generation_ed.csv` and `tests/fixtures/t11_136_7_refresh_sources/generation_ed.csv`; current `self-containment-pending-repair.{json,md}` copied into `tests/fixtures/t11_131_7d/pending_repair/expected_report.{json,md}`; `fixture_refresh --apply` and `--check` OK (entries=12).
- `t11_128 doctrine-laws --write-baseline research/doctrine-laws-todo-baseline.json` set item_count=79.

Direct reruns of the full-suite executables (each wrapped in `tools/cap.sh --timeout … 1G`, the largest 3×-compliant cap at 5 GiB available; all sequential):

| Test executable | Result | Cap line |
|---|---|---|
| `evidence_lifecycle-f065eeb2cbac0652` | **26 passed, 0 failed** | `cap.sh: group=2420979 rc=0 sampled_group_peak_rss_kb=30652 max_process_vmhwm_kb=20320 elapsed_s=1.068` |
| `t11_131_2b_evidence_dimensions-9778fbf65d875883` | **12 passed, 0 failed** | `cap.sh: group=2421167 rc=0 sampled_group_peak_rss_kb=18092 max_process_vmhwm_kb=10472 elapsed_s=2.103` |
| `t11_131_8g_python_test_batch-d862b6211cd5d049` | **133 passed, 0 failed** | `cap.sh: group=2421784 rc=0 sampled_group_peak_rss_kb=356952 max_process_vmhwm_kb=370640 elapsed_s=138.689` |
| `t11_118_20_cross_family_transfer-57ad3b3be8c98a3c` | **5 passed, 0 failed** | `cap.sh: group=2430627 rc=0 sampled_group_peak_rss_kb=7592 max_process_vmhwm_kb=4080 elapsed_s=0.381` |
| `t11_131_7d_cache_prediction_snapshot_report_tools-4cf57224a409dd64` | **10 passed, 0 failed** | `cap.sh: group=2430770 rc=0 sampled_group_peak_rss_kb=23108 max_process_vmhwm_kb=17160 elapsed_s=1.949` |
| `t11_131_8f_python_test_batch-44152703765d2ed0` | **234 passed, 2 failed** (the two are the host-memory preflight tests `mem_policy::cap_reserve_cgroup_only_runs_without_rlimit_as` and `sealed_clean_tomont::cold_tomont_build_only_plan_and_poisoned_plugin_refusal`, both of which passed in the 12G baseline) | `cap.sh: group=2433488 rc=101 sampled_group_peak_rss_kb=304272 max_process_vmhwm_kb=307380 elapsed_s=15.920` |

**Honest remaining gap:** a single clean full-suite rerun on the refreshed tree could not be executed at the time of writing because `free -g` reported 5 GiB available (the editor process held 96.6 GB RSS); by the §7a 3× rule the largest allowed cap was 1G. The combined evidence is: 12G baseline 4799 passed / 12 failed (all 12 stale and now fixed), 3G run 4794/17 (8 environment preflights + 9 stale now fixed), and the six direct post-refresh reruns above. The comprehensive clean run remains to be repeated when at least 36 GiB is available; no assertion was weakened and no evidence hand-edited.

`template_provenance --check` still reports an unrelated pre-existing stale `current-emission.csv` emitter-source digest; the census was not hand-edited (a sanctioned `emission_census` refresh is the only admissible repair path).
