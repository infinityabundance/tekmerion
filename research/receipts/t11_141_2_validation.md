# T11.141.2 validation — official-evaluator timeout record, deliberate golden updates, full-suite run and light checks

- **Date (Coordinated Universal Time, UTC):** 2026-12-29
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch and base commit:** `staging`, base commit `3838fa4e53786de6e39c8d0ac45ddbe48e73e97c` (uncommitted T11.141.1/.2 tree)
- **Scope:** record the decision-0043 official-evaluator `TIMEOUT` for `x86.bignum_cmul_p521_alt`; update only deliberate golden/digest values required by the T11.141.1 zero-skipping bridge change; run the full offline suite once under the mandatory 16G cap; run the listed light checks; write this validation receipt. Git writes were left to the orchestrator. The two pre-existing untracked files were left untouched.
- **Write set:** `tests/tools_receipt.rs`, `tests/xcii263_generic_strict.rs`, stale test fixtures under `tests/fixtures/**` (`curve_check_bridge.txt`, `t11_131_4/benchmark/expected_script_sha256.txt`, `t11_136_7_refresh_sources/expected_script_sha256.txt`, and the 27 `answers/{arm,x86}/*.answer.txt`), `research/receipts/t11_141_2_official_eval_timeout.md`, `research/receipts/t11_141_2_official_eval_timeout_measurements/**`, `research/receipts/t11_141_2_validation.md`, new files under `research/receipts/t11_141_2_retime_refreeze_measurements/**`, and scratch under `.bench/t11_141_2_validation/**`. No `src/**`, `tools/**`, TODO/README/CHANGELOG, `research/sealed/**` edits.
- **Measurements:** `research/receipts/t11_141_2_official_eval_timeout_measurements/` (largest file 1,735 bytes) and new files in `research/receipts/t11_141_2_retime_refreeze_measurements/` (largest committed blob: `full_suite_initial.out.gz` 1,155,503 bytes; `full_suite.out` 568,803 bytes; `cmul_p521_alt_emitted.tactic` 587,269 bytes — all under 8,388,608 bytes).

**Abbreviations:** TIMEOUT means the external judge's time-budget verdict; RC means return code; SHA-256 means Secure Hash Algorithm 256-bit; UTC means Coordinated Universal Time; GiB means gibibyte; MiB means mebibyte; KiB means kibibyte; B means bytes; CMUL means constant-multiply-modulo; s means seconds; `p521_alt` denotes `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT`; self-contained means no network/credentials used.

## 1. Official evaluator timeout (task 1)

Detailed receipt: `research/receipts/t11_141_2_official_eval_timeout.md`; evidence copies in `research/receipts/t11_141_2_official_eval_timeout_measurements/`.

- Orchestrator decision-0043 run in eval dir `.bench/s2n-bignum-bench/eval-20261229_223850` on the T11.141.2 `cmul_p521_alt` answer (587,269 bytes, SHA-256 `e130318ad14c7c3adfc2e6ad75593d6ec76f85d2ad82baf86aca472495931953`, byte-identical to the preserved tactic in `t11_141_2_retime_refreeze_measurements/`).
- Judge content: `TIMEOUT` (7 bytes, no trailing newline; SHA-256 `ab5b50c3846ccfef52997e6e153b187022cde34b543019aa4feaf1f732feff50`). Verbatim PROFILE: `PROFILE x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT 150.026 TIMEOUT`.
- Run wrapper RC=0; `cap.sh: group=606838 rc=0 sampled_group_peak_rss_kb=1206400 max_process_vmhwm_kb=1063640 elapsed_s=226.791`; preflight `available_gb=56 requested_cap_kb=16777216 required_available_kb=50331648 verdict=allow override=0`.
- Combine wrapper RC=0; `cap.sh: group=606213 rc=0 sampled_group_peak_rss_kb=320612 max_process_vmhwm_kb=180888 elapsed_s=4.111`; `syntactic check PASSED`.
- Actual outcome: timeout at the unchanged 150 s judge budget (150.026 s), run stopped at state `s79` with `ANSWER_EXCEPTION: Ml_files_x86_bignum_cmul_p521_alt.S2n_bignum_bench_timeout`. No admission, no schema receipt (a TIMEOUT has no admission-eligible verdict), no coverage change. The answer had closed in the capture (507.222 s inner / 529.276 s outer), so this is a performance-budget failure, not a correctness failure. Next performance target is recorded in `t11_141_2_official_eval_timeout.md` §4: reduce the emitted proof work by at least ~3.4× before any further official-evaluator attempt.
- `target/debug/receipt_lint research/receipts` returned RC=0 after adding the timeout receipt (output in `t11_141_2_retime_refreeze_measurements/receipt_lint_research_receipts_validation.out`).

## 2. Deliberate golden/digest updates (task 2)

Why the library moved: T11.141.1 changed `tools/bridge.ml` from `d361e6a4…` to `b3f01a773279bac5aec44a0010ba148f853f95d37221b13984de201bd2de4e3d` by adding a mathematically equivalent zero-skipping body rewrite in `blc_cert_lp_feasible` inside `tools/bridge.ml` (and matching rewrites in `bridge_cmul.ml` / `bridge_fwd_mont.ml`). No new top-level phrase, no new `prove` call, no changed pivot selection/tie-breaking/Bland/iteration limit/objective/failure messages. The library text and line numbers moved, and every inlined answer text moved.

First targeted run (`tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j1 --no-fail-fast --test tools_receipt`) failed 3 of 10 tests, all on the expected digest/report pin (`test_tools_receipt_initial.out`, RC=101). Updates made:

| File / constant | Old | New (native-observed) | Why |
|---|---|---|---|
| `tests/tools_receipt.rs` `BRIDGE_DIGEST` | `d361e6a4…` | `b3f01a77…` | intentional bridge digest change; boundary note added describing T11.141.1 |
| `tests/tools_receipt.rs` instrument digest | `1baf60af…` | `d6d8f80496c218e28c4685adadba7f86087c108ec37e13aedab5e2fca3fdce13` | instrumented library text moved; phrase count stays 384 |
| `tests/tools_receipt.rs` inline_answer digests | `3296f5f8…`, `61993e00…`, `5aa1ad1d…`, `5fb3bbea…` | `3a61659cda69e3b06f1405a44d8433c249ec80b72f0f802099ac41713024e8c8`, `ff57f314f698bbc1ac152c14aad9ab1573e2535f623effa63702a1db1618b296`, `fc82bbf4f1a3fd575a2b70f1addef9e4bee28786d0b47b1d3ffde54e4f9df700`, `fabec0e93b3b978d80ba5ba405e490d1d7e97bf182f368ee267b8f5f219f72f2` | inlined bridge text moved; part count stays 428 |
| `tests/fixtures/curve_check_bridge.txt` | `cf5753db…` | `bd59da33…` (5693 bytes) | regenerated with `target/debug/curve_check tools/bridge.ml`; verified only reported line numbers moved (old/new `sed` normalization identical), 120 statements, 0 hits, 0 HIT |
| `tests/xcii263_generic_strict.rs` `ARM_ADD_ANCHOR_BYTES` / `SHA` | `412597` / `402759c5…` | `412974` / `6122cd2d44184cd5835e5d0b87f368e550fd960d20dd30addd22882933106855` | default `arm.bignum_add` inlined answer moved with the bridge text; boundary note added |
| `tests/fixtures/answers/arm/*.answer.txt` (18) and `tests/fixtures/answers/x86/*.answer.txt` (9) | old | re-recorded 27 files | re-recorded deliberately through `TEKMERION_RECORD_ANSWERS=1 tools/cap_cargo.sh --timeout 600 4G -- cargo test --offline -j1 --test tools_emit -- answers_are_byte_identical` (2 passed; `record_answers.out`); only the inlined bridge text moved |
| `tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt` and `tests/fixtures/t11_136_7_refresh_sources/expected_script_sha256.txt` | `48023024…` | `1b28881c3cde70dd80a150f284fa4ddfe579afe9e5fc0307bdf1cac92e9710ba` | `fcb::build_script` assembles the `FWD_CERT_STANDALONE` block from `tools/bridge_fwd_mont.ml`, which gained the equivalent zero-skip body rewrite; both target and refresh source updated so `fixture_refresh --check` stays clean |

No assertion was weakened; counts (`statements=120`, `hits=0`, `phrases=384`, `parts.len()=428`) were unchanged and are still asserted exactly. Stale-digest search `grep -rn "d361e6a4\|c5eb5b67\|c3cbbd09\|3be2d503" tests/` found only the updated boundary comment in `tests/xcii263_generic_strict.rs`; no other live-derived expectation referenced them. Historical receipts were not edited. Rerun of the fixed targets passed: `t11_131_4_evidence_benchmark_tools` 15/0, `tools_emit` 18/0, `xcii263_generic_strict` 9/0, `xcii271_external_spec` 2/0, `xcii272_object_driven` 2/0 (`rerun_fixed_targets.out`).

## 3. Full offline suite (task 3)

Memory preflight before each run: `free -g` available 67 GiB (initial) and 66 GiB (after fixes), both above the 48 GiB required by the 3× rule for the 16G cap (`full_suite_initial.meta`, `full_suite.meta`).

Initial run (before fixes; failures recorded as evidence only):

```text
tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline -j1 --no-fail-fast > research/receipts/t11_141_2_retime_refreeze_measurements/full_suite_initial.out 2>&1
RC=101
cap.sh: preflight memory available_gb=67 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=665372 rc=101 sampled_group_peak_rss_kb=1534180 max_process_vmhwm_kb=1449332 elapsed_s=1222.606
tests: 580 test binaries + doc-tests (581 result lines); passed=4791 failed=10 ignored=9
failing targets (6): t11_128_doctrine_laws, t11_131_4_evidence_benchmark_tools, tools_emit, xcii263_generic_strict, xcii271_external_spec, xcii272_object_driven
```

The uncompressed initial log was 11,246,884 bytes, above the 8 MiB evidence limit, so it was stored gzipped (`full_suite_initial.out.gz`, 1,155,503 bytes, SHA-256 `e688ea78e1b34aff10d17db703eea81b1531ba97e899050e759558901b972701`); the final log is stored uncompressed.

Final run (after the deliberate golden updates above):

```text
tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline -j1 --no-fail-fast > research/receipts/t11_141_2_retime_refreeze_measurements/full_suite.out 2>&1
RC=101
cap.sh: preflight memory available_gb=66 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=882311 rc=101 sampled_group_peak_rss_kb=1477080 max_process_vmhwm_kb=1392760 elapsed_s=1148.865
tests: 580 test binaries + doc-tests (581 result lines); passed=4799 failed=2 ignored=9
failing target (1): t11_128_doctrine_laws (2 tests failed)
log: full_suite.out 568,803 bytes, SHA-256 19465ce3404ac832cd4d87138c8332429e5d08974d716a78d8d6e228bc6a247b
```

All 10 initial failures caused by the intentional bridge/refreeze change were fixed; the only remaining failure is the pre-existing `t11_128_doctrine_laws` mismatch described in §5.

## 4. Light checks (task 4)

Exact command log and outputs: `research/receipts/t11_141_2_retime_refreeze_measurements/light_checks_validation.log` (SHA-256 `80887c062f3db299c468f2859f4ea3c779d5270ca59a523de98fc62c30509134`).

| Check | RC | Observed summary |
|---|---:|---|
| `target/debug/receipt_lint research/receipts` | 0 | `0 offender(s), 49 corrected receipt(s)` |
| `target/debug/todo_lint --root .` | 0 | `TODO.md=76056 bytes limit=100000 ...` |
| `target/debug/fixture_refresh --root . --check` | 0 | `entries=12 ... OK` |
| `target/debug/freeze_sealed_engine --verify` | 0 | `verify=ok manifest=.../research/sealed/frozen.json` |
| `target/debug/frozen_artifact verify --manifest research/sealed/frozen.json` | 0 | `verify=ok artifacts=2` (emit `8e1a911e…`, emit_x86 `bbc2eae1…`) |
| `target/debug/t11_128 doctrine-laws --root . --check` | 0 | `OK laws=6 capabilities=7 checklist_entries=19 todo_items=79 grandfathered=70 new_declared=9 problems=0` |
| `target/debug/research_dashboard --root . --check` | 0 | `OK (accepted=287/898, unsupported=611; ...)` |
| `target/debug/semantic_coverage_metrics --root . --check` | 0 | `OK accepted=287 strict_self_contained=254` |
| `target/debug/math_dependency_metrics --root . --check` | 0 | `OK ... L_math=3.543210` |
| `target/debug/coverage_frontier_metamorphic --root . --check` | 0 | `OK development_identical=True protected_changed=True privacy=True` |
| `target/debug/template_provenance --root . --check` | 1 | pre-existing/known: `CENSUS ERROR current-emission.csv emitter_source_sha256 is stale: recorded=['f82990ba…'] current=fa7e1ba5…` |

## 5. Remaining honest blockers

1. **`t11_128_doctrine_laws` — 2 tests fail pre-existing at HEAD, not caused by this task's changes.** `target/debug/t11_128 doctrine-laws --root . --check` itself returns RC=0, but the unit test asserts older baseline expectations:
   - `committed_laws_checklist_and_checker_pass`: `grandfathered_count` 70 vs `todo_item_count` 79 (assertion at `tests/t11_128_doctrine_laws.rs:132`).
   - `new_todo_item_requires_declaration_and_accepts_valid_ones`: `new_declared_count` 9 vs 0 (assertion at `tests/t11_128_doctrine_laws.rs:203`).
   - Cause: HEAD commit `3838fa4e` ("T11.141: add mentorship intake queue") added 9 declared T11.141 items to `TODO.md` (each carrying a `> Doctrine:` line); `research/doctrine-laws-todo-baseline.json` still has the previous baseline (grandfathered=70). None of `TODO.md`, `research/DOCTRINE.md`, `research/doctrine-laws-checklist.json`, `research/doctrine-laws-todo-baseline.json` or `research/decisions/**` was modified by this task.
   - The sanctioned native fix (not performed here because `research/doctrine-laws-todo-baseline.json` is outside this task's allowed write set) is to regenerate the baseline with `target/debug/t11_128 doctrine-laws --root . --write-baseline research/doctrine-laws-todo-baseline.json` and rerun `cargo test --offline --test t11_128_doctrine_laws`. The orchestrator should decide if that baseline refresh is authorised; no test assertion was weakened.
2. **`template_provenance --check` remains RC=1** on the pre-existing stale `current-emission.csv` emitter-source hash (`recorded f82990ba…` vs `current fa7e1ba5…`). `current-emission.csv` was not hand-edited (census refresh is outside the allowed write set and should be done through the sanctioned tool).
3. **`research/fixture-refresh-manifest.json` reason text** for `tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt` still names the historical hash `48023024…`; the manifest is not in the allowed write set and `fixture_refresh --check` passes because both target and refresh source now hold the new hash. The orchestrator may reword the reason via the sanctioned fixture-refresh mechanism if desired.
4. **Official evaluator `p521_alt`**: TIMEOUT at 150.026 s (unchanged 150 s budget), no admission/coverage change; next performance target recorded in §1. No further adversarial/official evaluator rerun was performed.

## 6. Compliance

No Python was used for editing, measuring or verifying (no `.py` created/edited). No network was used. Git writes were left to the orchestrator. No `src/**`, `tools/**`, TODO/README/CHANGELOG, `research/sealed/**` modification was made. No protected target was accessed or executed beyond the orchestrator's already-completed decision-0043 official evaluator result recorded here. The two pre-existing untracked files (`Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were ignored and untouched.
