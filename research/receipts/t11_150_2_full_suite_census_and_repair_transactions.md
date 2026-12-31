# T11.150.2 — Clean capped full-suite validation, 292-task emission census and sixteen-repair-transaction audit

- **Date (UTC):** 2026-12-31
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging`, `2b2ab655e1e0f9c4a17f5dd03219b9f621933564`
- **Task:** T11.150.1 assurance obligations under the 2026-12-31 mentorship: full-suite
  validation under a memory cap, the authoritative 292-task emission census, and the
  audit of the sixteen sanctioned self-containment repair transactions.
- Measurements: `research/receipts/t11_150_2_measurements/**` (91 files before the manifest included in the manifest list; all files below the
  8,388,608-byte evidence limit; largest is `cf_live.json`, 2,634,877 bytes; the large
  logs are gzip-compressed). Manifest: `measurement_files_sha256.txt`.
- **Repository publication is handled by the orchestrator.**
- **Rust-only rule (AGENTS.md §11).** No Python interpreter was invoked for work and no
  `.py` file was read, edited or executed. All inspection used shell/coreutils and the
  committed native Rust binaries. No `.py` file was edited.
- **Authority.** No official evaluator was run; no sealed reserve or protected target was
  accessed or probed. `research/sealed/frozen.json` was not edited; the final
  `freeze_sealed_engine --verify` is `verify=ok` (manifest SHA-256
  `dd90eb063d16e6a3c90b64fcc3fc3574eacdc4c616b4cb51cf21ef836de33101`, unchanged from
  the orchestrator refreeze). No `research/preregistrations/**`, `TODO.md`,
  `README.md`, `CHANGELOG.md`, `*.py`, `tools/cap.sh`,
  `tools/python_free_launch.sh`, `tools/bridge_cmul.ml`,
  `tools/bridge_fwd_mont.ml` or `research/receipts/t11_139_official_eval/**` was edited.
  `src/tools/emit.rs` was **not** edited (SHA-256
  `e44f267011f8775e9765e67dc149130b0592022379443107f8acd7eb6ccb5983`, unchanged);
  `src/tools/shift_ir.rs` was not edited (SHA-256
  `ad4ee38b30b718ccdaf0441cc97e5a86ac082048195118e63b27b37703cc58f0`, unchanged).
  The two pre-existing untracked files are untouched.
- **Heavy commands.** Every cargo/test and census run was sequential, one heavy command
  at a time, through `tools/cap_cargo.sh` or `tools/cap.sh` with an explicit timeout and
  cap. `free -g` and the cap preflight line are recorded for each run. No cap fired.

**Abbreviations:** ARM, Advanced RISC Machine; CSV, comma-separated values; GiB, gibibyte;
JSON, JavaScript Object Notation; SHA-256, Secure Hash Algorithm 256-bit; UTC, Coordinated
Universal Time; x86, Intel x86-64.

## 1. Deliverable 1 — clean capped full-suite validation

### 1.1 Command, memory preflight and cap

`free -g` before the suite (`free_g_before_full_suite.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          53          40           1          30          72
Swap:            125          40          85
```

Available 72 GiB satisfied `available >= 3 x 16G` (48 GiB). Exact command:

```sh
CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
  tools/cap_cargo.sh --timeout 10800 16G -- cargo test --offline -j1 --no-fail-fast \
  > research/receipts/t11_150_2_measurements/full_suite.log 2>&1
```

Cap lines, verbatim (`full_suite.log.gz`):

```text
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=72 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=3311558 rc=101 sampled_group_peak_rss_kb=4945368 max_process_vmhwm_kb=4801740 elapsed_s=1549.145
```

### 1.2 Actual full-suite result (verbatim and derived)

From `full_suite.log.gz` (`test result:` lines summed by `awk`):

```text
test result lines: 584
passed=4700 failed=120 ignored=9
exit code: RC=101
```

Derived counts: 120 failure events over 119 distinct test names (`missing_renamed_or_inconsistent_inputs_fail_closed`
occurs in two different test targets), in 41 failing targets (40 integration targets plus
`--lib`). The failing targets are in `failed_targets.txt`; the complete failure blocks
are in `failure_blocks.txt.gz`. Verbatim tail:

```text
    `--test tools_emit`
    `--test tools_receipt`
    `--test xcii218_sealed_targets`
    `--test xcii263_generic_strict`
    `--test xcii271_external_spec`
    `--test xcii272_object_driven`
    `--test xcii30_identity`
cap.sh: group=3311558 rc=101 sampled_group_peak_rss_kb=4945368 max_process_vmhwm_kb=4801740 elapsed_s=1549.145
```

**The suite was not clean at HEAD.** All 120 failures are pre-existing on the unmodified
working tree; none was caused by the census or repair-audit work. No test was weakened,
skipped or deleted.

### 1.3 Failure classification at HEAD

The failure blocks are preserved verbatim in `failure_blocks.txt.gz`. Root-cause classes:

1. **Live-count assertions pinned to the pre-admission 288-row / 255-strict state**
   (the tree now has 292 accepted rows and 259 strict self-contained after T11.145/
   T11.146/T11.149/T11.150 admissions). Examples, verbatim:
   - `exactly 288 official_accepted rows` — `left: 292`, `right: 288`
     (`tests/axis_a_ledger.rs:82`; also `all 288 accepted rows are labelled` 292 vs 288,
     `generated construction count` 247 vs 243, `structural count` Some(132) vs
     Some(128), `summary accepted` 292.0 vs 288.0).
   - `tests/t11_118_19_production_convergence.rs:966`: `left: 292`, `right: 288`.
   - `tests/t11_120_8_pending_self_containment_repair.rs:115`: `"292/898"` vs `"288/898"`;
     line 706: `"259 self-contained accepted + 33 pending repair"` vs `"255 self-contained
     accepted + 33 pending repair"`.
   - `tests/t11_120_math_dependency_metrics.rs:92`: `Some("3.604938")` vs
     `Some("3.555556")`; line 201 mutation assumes the literal `"official_accepted": 288`.
   - `tests/t11_124_memory_aware_planner.rs:244`, `t11_124_memory_reduction_ledger.rs:121`,
     `t11_124_memory_regression_gate.rs:98`: `Some(292)` vs `Some(288)`.
   - `tests/t11_139_semantic_coverage_metrics.rs:130`: `Some(292)` vs `Some(288)`;
     `tests/xcii218_sealed_targets.rs:244`: `the retrospective official set is 288 rows`
     (292 vs 288); `tests/t11_133_1_cli_discovery.rs:196,1162`: 292 vs 288.
   - `tests/t11_131_2a_reference_api_core.rs`: `expected 610 unsupported rows, found 606`;
     `evidence_record_complete 255/288`; `coverage.summary` fixture still 288.
   - `tests/t11_131_6b`: fixture root has 288 rows while the tool now expects 292.
   - `tests/evidence_lifecycle.rs:214`: the test requires `construction_records 16 invalid 0`
     while the current tree has `construction_records 20 invalid 0` and 292 rows.
2. **Documentation out of this task's write scope:** `tests/readme_release_identity.rs:169`
   `README Total accepted must equal coverage.csv accepted (292)` (`left: 288`, `right:
   292`) and line 297 `README ARM accepted must equal coverage-summary.json
   by_arch.arm.accepted` (`left: 129`, `right: 132`). `README.md` is orchestrator-owned and
   was not edited.
3. **T11.143.1 bridge instrumentation vs recorded goldens/tracked answers:**
   `tests/tools_emit.rs:205` `arm.bignum_add_p25519... first difference at byte 127778
   (got 417757 bytes, want 416607 bytes)` at `"(* T11.143.1 measurement instrumentation."`;
   `tests/tools_receipt.rs:175` `tools/bridge.ml moved away from the digest the goldens
   were recorded at` (`c5724d0e...` vs `b3f01a77...`); `tests/xcii271_external_spec.rs`
   and `tests/xcii272_object_driven.rs` compare current emitted bytes against stale
   tracked answers. `tools/bridge.ml` is bound by the frozen manifest and cannot be
   reverted here; the test/golden updates are outside the allowed write set.
4. **Source configuration mismatch outside the allowed write set:**
   `src/tools/config.rs:527` `the TEKMERION_* variables tools/bridge.ml reads and
   BRIDGE_ENV_VARS disagree`: `left: {"TEKMERION_BLC_STATS", "TEKMERION_SLICE_CONTROL",
   "TEKMERION_SLICE_DEBUG"}`, `right: {"TEKMERION_SLICE_CONTROL", "TEKMERION_SLICE_DEBUG"}`.
   `tools/bridge.ml` reads `TEKMERION_BLC_STATS` (T11.143.1); `BRIDGE_ENV_VARS` was not
   updated.
5. **Stale committed test fixtures / preregistration and report pins:** the
   `tests/fixtures/**` parity/round-trip expectations (t11_131_2a/2b/3/4/6a/6e/6f/7d/7h,
   t11_131_8a-f, `current_evidence_parity`, `lemma_cache_parity`,
   `pending_repair_ledger_cli_api_parity`, `sampled_mutation*`,
   `self_containment_replay_fixture_and_real_check_parity`,
   `template_provenance_real_repo_outputs_and_fixture_workflow`,
   `research_dashboard::write_twice_is_byte_identical_on_copy`, `sealed_report`,
   `measurement_reports::*`, `performance_ambitions_report::*`), T11.141/T11.143.1
   preregistration source-digest pins
   (`t11_118_20_cross_family_transfer`: recorded `emit.rs 78563963...` vs live
   `e44f2670...`), and the fixture hash pins in `t11_131_7h` (`bb8b7bdc...`, `244d9f54...`).
   These fixtures cannot be regenerated by a documented native write flag alone; the
   `tests/fixtures/**` and test-source edits they require are outside this task's write set.
6. **Two binary-identity pins in `tests/t11_131_8b_batch/rate_confidence_report.rs`** expect
   `(255, 288)` for `answer_self_containment`; current is `(259, 292)`.

### 1.4 Native in-scope refreshes applied and affected-target re-runs

The following documented native write tools were run (these are outputs of native tools
with their documented write flags; all checks pass afterwards):

```text
target/debug/research_dashboard --root .
  -> research_dashboard: wrote research/DASHBOARD.md (33734 bytes), research/dashboard.json (59243 bytes), updated research/CLAIMS.md metrics block; accepted=292/898 unsupported=606
target/debug/coverage_frontier --root .
  -> coverage_frontier: wrote research/axis-a/coverage-frontier.json ... total=898 accepted=292 unsupported=606 classified=606 capabilities=9
target/debug/marginal_cost --root .
  -> marginal_cost: accepted=292/898 ... construction_records=20
  -> marginal_cost: wrote research/axis-a/marginal-cost.json bytes=543553
target/debug/math_dependency_metrics --root . --write
  -> math_dependency_metrics: wrote research/axis-a/math-dependency-compression-metrics.json and ...md L_math=3.604938
target/debug/semantic_coverage_metrics --root . --write
  -> semantic_coverage_metrics: wrote research/axis-a/semantic-coverage-metrics.json and ...md accepted=292 strict_self_contained=259
target/debug/research_scheduler --write-derived-aggregates
  -> schedule: wrote derived aggregates research/axis-a/coverage-by-op.csv and research/axis-a/coverage-by-family.csv from research/axis-a/coverage.csv
target/debug/lifecycle_perf_receipt --root .
  -> lifecycle_perf_receipt: wrote json=research/axis-a/lifecycle-perf-receipt.json md=...md runs=3 stages=10
target/debug/memory_ledger build --measurement research/receipts/t11_123_1-measurements/dev_real_p384.json --measurement research/receipts/t11_123_1-measurements/dev_real_p384_memprof.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_full.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_4g.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_23g.json --out-json research/axis-a/mathematical-memory-ledger.json --out-md research/axis-a/mathematical-memory-ledger.md
  -> memory_ledger: build=ok workloads=5 inputs=5 bytes=7932725 sha256=d98bc019276e9442f404f8fb5d7113473f0035dec4643166caa821d77759f2a6
  -> memory_ledger: validate=ok ... ; check=ok ; adjudicate=ok ledger_sha256=d98bc019...
target/debug/t11_128 doctrine-laws --root . --write-baseline research/doctrine-laws-todo-baseline.json
  -> doctrine_laws: wrote baseline research/doctrine-laws-todo-baseline.json (item_count=98)
target/debug/port_acceptance --root . --write
  -> PORT_ACCEPTANCE_WRITE_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162802 markdown_bytes=56278
target/debug/port_parity --root . --write
  -> PORT_PARITY_WRITE_OK rows=322 byte_identical=58 json_bytes=1026034 markdown_bytes=70569
target/debug/coverage_frontier_metamorphic --root . --write
  -> coverage_frontier_metamorphic: wrote .../coverage-frontier-metamorphic.json development_identical=True protected_changed=True proof_checks_pass=True
```


`self_containment_repair --root . --write` was also run (see §3).

After these refreshes, all 41 previously failing targets were re-run in one capped
command (single heavy command, `free_g_before_postfix_tests.txt` available 57 GiB):

```sh
CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
  tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline -j1 --no-fail-fast \
  --lib --test axis_a_ledger ... --test xcii30_identity \
  > research/receipts/t11_150_2_measurements/postfix_failing_targets.log 2>&1
```

Result (`postfix_target_results.txt`; the target argument list is the 41 targets of
`failed_targets.txt` plus `--lib`):

```text
targets=41 passed=2715 failed=95 ignored=0
RC=101
cap.sh: group=3592252 rc=101 sampled_group_peak_rss_kb=1456300 max_process_vmhwm_kb=1414940 elapsed_s=711.211
```

**28 original test failures were fixed** (list in `fixed_tests.txt`), and four targets
became completely green:

- `tests/t11_128_doctrine_laws.rs` — 4 passed / 0 failed (`committed_laws_checklist_and_checker_pass`, `new_todo_item_requires_declaration_and_accepts_valid_ones` fixed by the native baseline write).
- `tests/t11_131_8e_python_test_batch.rs` — 249 passed / 0 failed (all 21 `research_scheduler::*` tests fixed by `research_scheduler --write-derived-aggregates`; `lifecycle_perf_receipt::*` fixed by the native receipt write).
- `tests/t11_131_9_port_parity.rs` — 2 passed / 0 failed.
- `tests/t11_132_4_port_acceptance.rs` — 2 passed / 0 failed.

Also fixed: `memory_ledger::committed_ledger_if_present_is_fresh_and_valid` by the native
ledger rebuild.

The census refresh (§2) transiently introduced 3 coverage-frontier metamorphic failures
(`coverage_frontier_metamorphic_check_parity`,
`coverage_frontier::committed_files_exist_and_check_passes`,
`coverage_frontier::metamorphic_noninterference_actual`). `coverage_frontier_metamorphic
--root . --write` fixed them; the affected targets were re-run
(`postfix_metamorphic_targets.log`):

```text
tests/t11_131_3_measurement_tools.rs: FAILED. 6 passed; 7 failed (same 7 fixture-pin failures as at HEAD)
tests/t11_131_8d_python_test_batch.rs: FAILED. 192 passed; 3 failed (level2/level4/primitive hardcoded counts)
```

Final known remaining failures after all in-scope native fixes: **91 distinct test names**
(`remaining_failing_tests.txt`; all were in the HEAD failure set). They are the stale
test/fixture/README/config/bridge-golden classes of §1.3; every one requires an edit
outside the allowed write set (`tests/**`, `tests/fixtures/**`, `README.md`,
`src/tools/config.rs`, or the frozen `tools/bridge.ml`). Complete error blocks for the
post-fix run are in `postfix_failure_blocks.txt.gz`.

### 1.5 Full-suite conclusion

The requested clean full-suite validation **could not be achieved cleanly**: the tree at
HEAD has 120 pre-existing failures (41 targets) caused by the un-rippled T11.143–T11.150
changes; in-scope native refreshes fixed 28 original failures and 4 targets (and the 3
census-induced transient failures), leaving 91 failures that require out-of-scope test,
fixture, documentation or source-configuration edits. No test was weakened or deleted.
The smallest next action for the orchestrator is to update the 292-row/259-strict test
constants and stale fixtures, `README.md`, `src/tools/config.rs` (add
`TEKMERION_BLC_STATS`), and the T11.143.1 bridge goldens/tracked answers, then re-run the
suite.

## 2. Deliverable 2 — authoritative 292-task emission census

### 2.1 Before state

Saved copies and hashes (`current-emission.before.csv`, `census_before_sha256.txt`):

```text
before sha256: 7a6867d026bf9e229a3c9044e92e72ce960b1deabd0924ece8c23fe54084f368  research/axis-a/current-emission.csv
lines: 293 (header + 292 rows); task set identical to the 292 official_accepted rows of coverage.csv
matches: 152 yes / 140 no
emitter_source_sha256: 287 rows f82990ba..., plus 1 each 0e6a8533..., 14c7a8a1..., 7951651d..., 820a3293..., a0c8d2ca...
evidence-dimensions.csv before sha256: 3d9c1f2e02b4842c80fed1b9690df389b92935a39d3f1b4e547049aa468d4f4d
```

`template_provenance --root . --check` before: `CENSUS ERROR current-emission.csv
emitter_source_sha256 is stale: recorded=[...six...] current=7931297b...` (rc=1).
`evidence_dimensions --check-emission` before: `rows 292`,
`currently_reproducible_yes 0`, `currently_reproducible_not_yes 292` (rc=1).

### 2.2 Documented re-emission executed

The documented procedure is T11.137.7 §5 (`emission_census --tasks-file … --audit …
--out research/axis-a/current-emission.csv --spent-manifest …`, then
`evidence_dimensions --refresh-emission`). `accepted_292_tasks.txt` lists the 292
`official_accepted` tasks from `research/axis-a/coverage.csv` in file order; the audit
file `research/receipts/xcii329-accepted-identity-audit.json` has exactly the same 292
tasks (verified set equality). `free -g` before (`free_g_before_census.txt`): available
58 GiB ≥ 3 × 16G. Exact command:

```sh
tools/cap.sh --timeout 3600 16G -- target/debug/emission_census \
  --tasks-file research/receipts/t11_150_2_measurements/accepted_292_tasks.txt \
  --audit research/receipts/xcii329-accepted-identity-audit.json \
  --out research/axis-a/current-emission.csv \
  --spent-manifest .bench/xcii39/spent-union.json \
  --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --spent-manifest research/axis-a/disclosed-development-allowlist.json \
  > research/receipts/t11_150_2_measurements/census_refresh_run.out 2>&1
```

Verbatim head/tail (`census_refresh_run.out`, `census_refresh.rc`):

```text
CENSUS_RC=0
cap.sh: preflight memory available_gb=58 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
wrote research/axis-a/current-emission.csv rows=292
compiler_revision 2b2ab655e1e0f9c4a17f5dd03219b9f621933564
emitter_source_sha256 7931297bbc0c5176c36f63aab0b32f47f143a40f3f95ef93ff39a6eba4ad601a
...
cap.sh: group=3572654 rc=0 sampled_group_peak_rss_kb=329720 max_process_vmhwm_kb=187628 elapsed_s=99.469
```

### 2.3 After state and transitions

`current-emission.after.csv`, `census_after_sha256.txt`:

```text
after sha256: d9648d53a7e159af8b9268d81a34943612b77ae9ecd689e2606b69b6ec8b0a94  research/axis-a/current-emission.csv
lines: 293 (header + 292 rows); task set identical (diff 0)
matches: 144 yes / 148 no
emitter_source_sha256: 292 x 7931297bbc0c5176c36f63aab0b32f47f143a40f3f95ef93ff39a6eba4ad601a
emitter_sha256: 132 x 345e64c36355879afcf865176852f4e0e1a2e6a43b37b8bba3534c45ebccf593 (arm);
                160 x cabd12cb9866741a915f95af68c9f9988613ab444f7d365092c79f99f9329cdd (x86)
keyed transition (before matches -> after matches): 140 no->no, 8 yes->no, 144 yes->yes
```

### 2.4 Native ripple and verification

```text
$ target/debug/evidence_dimensions --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 292
  changed 87
  emitter_source_sha256 7931297bbc0c5176c36f63aab0b32f47f143a40f3f95ef93ff39a6eba4ad601a
after sha256: 0c7e61213e4832288b1e579b8b594cbdeddfa96f96e2ba44e89513d933e6005a
```

Native ripple writes run afterwards: `research_dashboard --root .`,
`coverage_frontier --root .`, `marginal_cost --root .`,
`math_dependency_metrics --root . --write`, `semantic_coverage_metrics --root . --write`,
`coverage_frontier_metamorphic --root . --write` (all outputs listed in §1.4).
`research/CLAIMS.md`'s generated metrics block was updated by `research_dashboard`; the
single prose row `Exact reproducibility` in §"The generalisation metrics" was reconciled
by hand to the refreshed facts (144 yes / 148 no, compiler_revision `2b2ab655…`,
emitter_source_sha256 `7931297b…`, arm 132 rows / x86 160 rows), matching the T11.137.7
precedent; no other prose row was touched.

Required verification outputs (verbatim):

```text
$ target/debug/template_provenance --root . --check
template_provenance: OK templates=81 consulted=44 pre_lock_unknown=31 unknown_needs_review=0 rows=292 rows_matched=113 rows_classified=171 rows_unresolved=8 tags=ok schema=ok records=ok census=ok
rc=0

$ target/debug/research_dashboard --root . --check
research_dashboard: OK (accepted=292/898, unsupported=606; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0

$ target/debug/evidence_dimensions --historical-audit --out research/receipts/t11_150_2_measurements/historical_after_final.csv --evidence-keys-out research/receipts/t11_150_2_measurements/keys_after_final.csv
rc=0
rows 292
observation_denominator 259 admitted, 33 refused, of 292 (benchmark 259/292, extra 0/0)
current_emission_rows 292
policy_differences 20 rows 33 negative-preservation
construction_records 20 invalid 0
historically_accepted: yes=279 no=13 unknown=0
valid_proof: yes=292 no=0 unknown=0
currently_reproducible: yes=144 no=148 unknown=0
dependency_closed: yes=292 no=0 unknown=0
artifact_bound: yes=292 no=0 unknown=0
independently_constructed: yes=0 no=64 unknown=228
statement_bound: yes=292 no=0 unknown=0
revoked: yes=0 no=292 unknown=0
currently_admissible: yes=272 no=20 unknown=0
...
```

`evidence_dimensions --check-emission research/axis-a/current-emission.csv` after:
`rows 292`, `currently_reproducible_yes 144`,
`currently_reproducible_not_yes 148`, rc=1 (148 rows honestly mismatch the historical
audit answer; see `check_emission_after.txt`).

Additional final checks (all `rc=0`): `template_provenance --check`,
`research_dashboard --check`, `doctrine_progress --check` (`accepted=292/898
unsupported=606 strict_self_contained=259 pending_repair=33`), `coverage_frontier --check`,
`coverage_frontier_metamorphic --check`, `math_dependency_metrics --check`
(`L_math=3.604938`), `marginal_cost --check`, `rate_confidence_report --check`,
`clean_provenance_status --check`, `answer_self_containment --check`,
`self_containment_status --check`, `pending_repair_ledger --check`,
`semantic_coverage_metrics --check`, `lifecycle_perf_receipt --check`,
`fixture_refresh --check` (`OK entries=12`), `todo_lint --root .` (`TODO.md=99981 bytes`),
`todo_index --root . --check`, `t11_128 doctrine-laws --root . --check` (`todo_items=98
grandfathered=98 new_declared=0`), `port_acceptance --check`, `port_parity --check`,
`port_inventory --check`, `memory_ledger adjudicate --ledger
research/axis-a/mathematical-memory-ledger.json` (`adjudicate=ok
ledger_sha256=d98bc019…`, bytes 7,932,725 < 8 MiB), `freeze_sealed_engine --verify`
(`verify=ok`).

## 3. Deliverable 3 — sixteen-repair-transaction audit

### 3.1 Committed ledger and sanctioned tool output

Committed ledger (`research/axis-a/self-containment-pending-repair.md`, source pin
`coverage.csv` 292/898): **33 pending rows**, **12 distinct unbound identifiers**, **37
occurrences**, every pending row `pending_repair_unbound`, `strict_admission_eligible =
false`, `repair status = pending_repair`; all 33 are `official_accepted` in coverage.csv.
Strict headline: `259 self-contained accepted + 33 pending repair` over **292/898**;
clean-provenance headline separately 1 included post-lock row.

Current tree sanctioned-path outputs (`self_containment_checks.txt`, verbatim):

```text
$ target/debug/self_containment_repair --root . --write
self_containment_repair: wrote research/axis-a/self-containment-pending-repair-plan.json (114041 bytes), research/axis-a/self-containment-pending-repair-plan.md (14561 bytes)
self_containment_repair: pending=33 needs_emitter_change_and_refreeze=33 repairable=0 repaired=0 pending_after=33 strict_headline="259 self-contained accepted + 33 pending repair" headline_updated=false
rc=0

$ target/debug/self_containment_repair --root . --check
self_containment_repair: pending=33 needs_emitter_change_and_refreeze=33 repairable=0 repaired=0 pending_after=33 strict_headline="259 self-contained accepted + 33 pending repair" headline_updated=false
self_containment_repair: OK plan drift=false
rc=0
```

Read-only generation probe (`probe_generation.txt`; 16G cap, 11.9 s, 204 MB peak RSS):

```text
self_containment_repair: probe self_contained=16 unbound=17
self_containment_repair: pending=33 needs_emitter_change_and_refreeze=17 repairable=16 repaired=0 pending_after=33 strict_headline="259 self-contained accepted + 33 pending repair" headline_updated=false
```

**Answer to the requested question:** the `self_containment_repair --write` plan computes
**no repairable rows** (`repairable=0`, `needs_emitter_change_and_refreeze=33`) because
it classifies the committed evidence/ledger, not a fresh emission. The read-only
`--probe-generation` recomputation shows **16 rows now emit self-contained answers**
(the byte-order group) and **17 rows still emit unbound answers** (the arithmetic-helper
group); no answer was promoted and no row was marked repaired. The probe staged files are
in `probe_generation/` (33 files); for example
`probe_generation/arm_bignum_bigendian_4_BIGNUM_BIGENDIAN_4_CORRECT.answer` contains the
local self-contained definition:

```text
(let BIGNUM_FROMBEBYTES_4_CORRECT = prove
 (`!z x l pc.
      nonoverlapping (word pc,0x114) (z,8 * 4) /\
      (x = z \/ nonoverlapping (x,8 * 4) (z,8 * 4))
      ==> ensures arm ...
  (let BIGNUM_NBYTEDEF = define ... in
   MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `l:byte list`; `pc:num`] THEN
   ... ARM_STEPS_TAC BIGNUM_BIGENDIAN_4_EXEC (1--68) ... WORD_BLAST)))
```

The 16 arithmetic-helper probe answers still cite the helper names without a local
definition (e.g. arm/bignum_montmul_p384_alt still has `RULE_ASSUM_TAC(fun th -> try
MATCH_MP mmlemma th with Failure _ -> th)` with no local `let mmlemma`).

### 3.2 Per-identifier audit (12 identifiers, 33 rows, 37 occurrences)

`rows` are the pending rows; occurrence line numbers are in the committed `answer.fed`
(identical to the ledger row ledger). Emitter sites are from the committed read-only
source scan in the ledger (line numbers current at HEAD).

| identifier | rows (count; tasks @ answer line) | exact emitter site(s) | current probe emission | what a sanctioned repair must emit |
|---|---|---|---|---|
| `BIGNUM_FROMBEBYTES_4_CORRECT` | 4: `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` @L11; `arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` @L11; `x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` @L11; `x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` @L11 | `src/tools/emit.rs:byte_order_core_name@7880`; `byte_order_derive@8069` (callers 37656/37684 arm, 40843/40872 x86) | **self-contained (16-row byte-order group)**: `byte_order_core_inline` supplies `inline_core`, emitting a local `let BIGNUM_FROMBEBYTES_4_CORRECT = prove (...)` before use | Already emitted by current general emitter from decoded structure (`BIGNUM_NBYTEDEF` define + BYTELIST_DIGITIZE + ARM/X86_STEPS + BIGNUM_EXPAND + WORD_BLAST); transaction remaining is re-emission/sealed replay/evidence/admission, not a new lemma. |
| `BIGNUM_FROMBEBYTES_6_CORRECT` | 4: arm/x86 `bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` @L11, `...BIGNUM_TOBEBYTES_6_CORRECT` @L11 | same (`byte_order_core_name@7880`, `byte_order_derive@8069`) | **self-contained** (local definition) | As above, parameterized on decoded limbs/width. |
| `BIGNUM_FROMLEBYTES_4_CORRECT` | 4: arm/x86 `bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` @L12, `...BIGNUM_TOLEBYTES_4_CORRECT` @L11 | same (`byte_order_core_name@7880`, `byte_order_derive@8069`) | **self-contained** (local definition) | As above. |
| `BIGNUM_FROMLEBYTES_6_CORRECT` | 4: arm/x86 `bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` @L12, `...BIGNUM_TOLEBYTES_6_CORRECT` @L11 | same (`byte_order_core_name@7880`, `byte_order_derive@8069`) | **self-contained** (local definition) | As above. |
| `BIGNUM_FROM_MEMORY_LT_P521` | 2: `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` @L201; `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` @L208 | `MONT_P521_MUL_CLOSE@32624` (occ 32820); `MONT_P521_SQR_CLOSE@32851` (occ 33054); x86 `MONT_X86_P521_*` and `MONT_X86_MULX_P521_*` already define it locally at 33937/34212/35345/35610 | **unbound** (ARM templates cite it; x86 templates local) | Emit a local `let BIGNUM_FROM_MEMORY_LT_P521 = prove (...)` in the two ARM templates from allowed library primitives (word/bignum/p_521 bounds, as the existing local x86 proof shape at 33937/34212 derives from decoded statement; not an upstream proof text). |
| `WORD_NEGMODINV_SEED_LEMMA_16` | 2: `arm.word_negmodinv.WORD_NEGMODINV_CORRECT` @L13; `x86.word_negmodinv.WORD_NEGMODINV_CORRECT` @L13 | `src/tools/emit.rs:word_newton_tactic@8361` (occ 8381; used `ASM_SIMP_TAC[WORD_NEGMODINV_SEED_LEMMA_16]`) | **unbound** | Emit a local proof of the mod-16 odd-seed congruence (`ODD a ==> (a * val(read seed_reg) + 1 == 0) (mod 16)`) for the 3-word seed phase from allowed primitives (W64/congruence/NUMBER_RULE), or derive that seed obligation inline; replace the helper citation. |
| `lemma1` | 2 rows / 3 occ: `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` @L144; `arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` @L141, L224 | `src/tools/shift_ir.rs:shift_small_tactic@320` (occ 588); `shift_small_shr_tactic@744` (occ 996, 1079) | **unbound** | Emit and prove locally the lowdigits/shift-step rewrite identity used at `REWRITE_TAC[...; lemma1]`, derived from `lowdigits`/`highdigits`/`bignum` definitions and the decoded shift plan (the existing `inline_highdigits_step()` pattern at `shift_ir.rs:725` shows the sanctioned local-proof approach). |
| `lemma2` | 1: `arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` @L166 | `src/tools/shift_ir.rs:shift_small_shr_tactic@744` (occ 1021; `SIMP_TAC[lemma2; ARITH_RULE ...]`) | **unbound** | Emit a local proof of the `word_ushr`/`lowdigits` bound lemma (`64 - x <= 64` application) from allowed lowdigits/word definitions, parameterized by the decoded direction, or inline the proof. |
| `mmlemma` | 3: `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` @L24; `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` @L29; `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` @L28 | `mont_shift_cancel_lemmas@4791` (4801); `mont_reduction_simulation@4842` (4855); `MONT_P384_MUL_CLOSE@32415` (32439); `MONT_P384_SQR_CLOSE@32520` (32543); `MONT_AMONTMUL_P384_ALT_CLOSE@33174` (33193); `MONT_AMONTSQR_P384_ALT_CLOSE@33361` (33379); x86 templates already define local `mmlemma` at 33692/33823/34573/34788/35076/35217 | **unbound** (ARM mont_* templates; x86 local) | Emit a local `let mmlemma = prove (...)` in the ARM templates from the decoded modulus `p_384` and multiplier inverse constant using `REAL_OF_NUM_CLAUSES`/`VAL_CONG`/`NUMBER_RULE` — the existing x86 local definition and `mont_shift_cancel_lemmas` generator show the general schema; parameterize from decoded constants, never copy a target-specific upstream proof. |
| `p256k1redlemma` | 2: `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` @L33; `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` @L32 | `MODMUL_P256K1_MUL_CLOSE@31679` (occ 31707); `MODMUL_P256K1_SQR_CLOSE@31782` (occ 31809) | **unbound** | Emit a local `let p256k1redlemma = prove (...)` for the reduction `2 EXP 256 * h + l -> 4294968273 * h + l` (the residual uses `SPEC \`4294968273 * h + l\` p256k1redlemma` with its bound antecedent), derived from the `p_256k1` definition and congruence algebra from allowed primitives. |
| `swlemma` | 5: `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` @L39; `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` @L34; `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` @L39; `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` @L37; `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` @L37 | `mont_shift_cancel_lemmas@4791` (4796); `mont_reduction_simulation@4842` (4848); `MONT_X86_P384_MUL_CLOSE@33649` (33683); `MONT_X86_P384_SQR_CLOSE@33781` (33813); `MONT_X86_AMONTMUL_P384_ALT_CLOSE@34535` (34564); `MONT_X86_AMONTSQR_P384_ALT_CLOSE@34751` (34778); `MONT_X86_MULX_P384_MONTMUL_CLOSE@35036` (35070); `MONT_X86_MULX_P384_MONTSQR_CLOSE@35179` (35211); `emit_x86@42032` (45300) | **unbound** | Emit a local `let swlemma = WORD_RULE ...` in these x86 templates (the `mont_shift_cancel_lemmas` generator already produces `let swlemma = WORD_RULE \`word_add (word_shl x s) x = word(f * val x)\`` parameterized by `MontShiftCancel`); route these decoded templates through that general generator or an equivalent local `WORD_RULE` from decoded shift/factor constants. |
| `ADK_36_TAC` | 1 row / 3 occ: `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` @L30, L50, L133 | `src/tools/emit.rs:KARATSUBA_MUL_6_12_CLOSE@31077` (const lines 31077–31277; occurrence lines 31101, 31121, 31204) | **unbound** (3 occurrences, 1 row) | Replace the target-local `ADK_36_TAC` calls with an emitter-derived self-contained arithmetic close for each 3-limb product identity (e.g. accumulator DECARRY/DESUM carry facts plus REAL_ARITH/NUMBER_RULE/ARITH_RULE), parameterized by the decoded block/step indices, not copied from the upstream tactic. |

### 3.3 Identity/refreeze/re-admission steps required for any repair

Every one of the 12 identifier groups has blocker codes
`template-ported-from-consulted-proof` and
`src-change-requires-identity-refreeze-new-emission` (and the byte-order group also
`inline_derived_from_bytes_core`; the others
`define_or_derive_proof_local_helper` / `replace_proof_local_tactic`). A sanctioned repair
must follow the committed workflow (pending-repair ledger §"Sanctioned workflow"):

1. Change only the general emitter path (`src/tools/emit.rs` or
   `src/tools/shift_ir.rs`) so the generated answer defines/derives the helper from
   allowed library primitives; this is an identity/refreeze change (record a decision and
   refreeze `research/sealed/frozen.json` through the sanctioned freezer; the current
   verified manifest is `dd90eb06…`).
2. Regenerate the affected answers with the sanctioned emitter/tooling and record an
   emission receipt/commit (the census in §2 already re-emits all 292 rows with the
   current debug emitters and records the new `emitted_sha256`).
3. Run the sealed capture/kernel replay (`CheckedVerdict`, `hyp=0 frees=0 mask=[1,2,3]`)
   and, for each new self-contained digest, the decision-0043 isolated official evaluator
   to obtain `research/receipts/t11_139_official_eval/<slug>.json` with `verdict=OK`.
4. Perform the sanctioned admission transaction (bound observation / construction record /
   coverage and evidence-ledger reconciliation) — never hand-edit `answer.fed`,
   `coverage.csv`, observations or ledgers.
5. Apply the evidence gate: `self_containment_repair --root . --evidence <json> --task
   <task>` requires all nine keys (`emitter_commit, emission_receipt, evaluator_verdict,
   evaluator_receipt, sealed_replay_receipt, admission_channel, admission_receipt,
   new_answer_sha256, live_scanner_status`), non-empty `evaluator_verdict == "OK"`,
   `admission_channel == "sanctioned"`, `live_scanner_status == "self_contained"`, a
   64-hex `new_answer_sha256` different from the row digest, and four non-empty receipt
   files. The tool is validation-only and never mutates raw artifacts.

T11.142.6 already recorded that the evidence gate refuses all 16/33 attempts
(`raw-repair-refused:incomplete-evidence: missing=evaluator_verdict,evaluator_receipt,
admission_channel,admission_receipt`) because no decision-0043 isolated official-evaluator
receipt exists for the new bytes and the official evaluator is outside this task's
authority; and `re_adjudicate --current-artifact` refuses at
`semantics-model-missing:<arch>/proofs/base.ml` because `.bench/s2n-bignum/{arm,x86}/proofs`
is mode `0000` while `re_adjudicate.rs` still calls `is_file()` (the T11.137.7 allowlist
is wired only into `admission_lifecycle`/`admit_candidates`). Those prerequisites are
unchanged.

### 3.4 Exact next implementation step (no fake lemma; emitter untouched)

The current `src/tools/emit.rs` and `src/tools/shift_ir.rs` were **not** modified (a
complete kernel-validated general repair was not demonstrated here; inventing an
unverified lemma would violate honesty). For the 17 still-unbound rows the smallest
general, testable first implementation step is, in order:

1. **ARM `BIGNUM_FROM_MEMORY_LT_P521`** (2 rows): parameterize the existing local
   `prove` definition already emitted by the x86 P521 templates (`33937/34212`) so the
   two ARM `MONT_P521_*` templates emit the same locally proved `BIGNUM_FROM_MEMORY_LT_P521`
   from decoded `p_521`/word bounds; add an emitter-level test asserting the emitted
   answer contains `let BIGNUM_FROM_MEMORY_LT_P521 = prove` and no unbound citation, then
   kernel-check the 2 answers.
2. **ARM `mmlemma`** (3 rows): route the ARM p384 Montgomery templates through the
   existing `mont_shift_cancel_lemmas`/parameterized local `mmlemma` generator (decoded
   modulus and multiplier inverse constant), or emit the same local `prove` schema with
   `p_384`/constant parameters; test and kernel-check the 3 answers.
3. **x86 `swlemma` + p384 local templates** (5 rows): make the x86 Montgomery templates
   and `emit_x86@45300` emit the local `WORD_RULE` `swlemma` from the decoded shift/factor
   (reuse `mont_shift_cancel_lemmas`), test and kernel-check the 5 answers.
4. **`p256k1redlemma`** (2 rows): add a general `p_256k1` reduction-lemma generator (from
   `p_256k1` definition + congruence bound) to `MODMUL_P256K1_MUL/SQR`; test and
   kernel-check the 2 answers.
5. **`WORD_NEGMODINV_SEED_LEMMA_16`** (2 rows): emit a local mod-16 odd-seed congruence
   proof in `word_newton_tactic` from allowed primitives; test both arch answers.
6. **`lemma1`/`lemma2`** (3 rows): generalize `inline_highdigits_step()` in `shift_ir.rs`
   to emit local proofs of `lemma1` and `lemma2` from the decoded shift plan; test and
   kernel-check the 2 shift answers.
7. **`ADK_36_TAC`** (1 row): replace the three target-local tactic calls in
   `KARATSUBA_MUL_6_12_CLOSE` with a decoded-block self-contained arithmetic close; test
   and kernel-check the answer.

Each implementation must then go through the §3.3 identity/refreeze, emission receipt,
sealed replay, official-evaluator receipt, admission transaction and evidence gate. The
16 byte-order rows already satisfy the emitter-emission step (probe self-contained) and
need steps 3–5 of §3.3, not a new emitter change.

## 4. Deliverable 4 — files, checks and limitations

### 4.1 Files written

- New receipt: `research/receipts/t11_150_2_full_suite_census_and_repair_transactions.md`
  (this file).
- Measurements: `research/receipts/t11_150_2_measurements/**` (91 files; all < 8,388,608 bytes; complete SHA-256 list in
  `measurement_files_sha256.txt` excluding the manifest itself). `probe_generation/` holds the 33 staged probe answers.
- Tracked native outputs changed (24 files; complete final SHA-256 list in
  `all_changed_files_sha256.txt`, diff stat in `git_diff_stat.txt`):
  `research/CLAIMS.md` (generated block by `research_dashboard` plus the one manually
  reconciled `Exact reproducibility` prose row; final SHA-256
  `2e0bfd4c6ddfbfc45681ebdd7ebd8da37f77241705091da362a55669577d087a`),
  `research/DASHBOARD.md`, `research/dashboard.json`,
  `research/assessments/xcii472-research-scheduler.{md,json}` (native scheduler output),
  `research/axis-a/{coverage-by-op.csv,coverage-by-family.csv,current-emission.csv,evidence-dimensions.csv,coverage-frontier.json,coverage-frontier.md,coverage-frontier-metamorphic.json,marginal-cost.json,marginal-cost.md,math-dependency-compression-metrics.json,mathematical-memory-ledger.json,mathematical-memory-ledger.md,semantic-coverage-metrics.json,semantic-coverage-metrics.md,lifecycle-perf-receipt.json,lifecycle-perf-receipt.md}`,
  `research/doctrine-laws-todo-baseline.json`,
  `research/rust-port-acceptance-matrix.json`,
  `research/receipts/t11_131_9-parity-matrix.json`.
  Key hashes: `current-emission.csv` `d9648d53…`, `evidence-dimensions.csv`
  `0c7e6121…`, `mathematical-memory-ledger.json` `d98bc019…` (bytes 7,932,725),
  `coverage-by-op.csv` `227f73c3…`, `coverage-by-family.csv` `1721a13e…`,
  `rust-port-acceptance-matrix.json` `5f52eefb…`,
  `t11_131_9-parity-matrix.json` `ed7887f5…`.
- No `src/**` file was changed. `src/tools/emit.rs` SHA-256 remains
  `e44f267011f8775e9765e67dc149130b0592022379443107f8acd7eb6ccb5983`.

`git status --short` after the work (`git_status_after.txt`) shows exactly the 24 modified
tracked files above plus the two pre-existing untracked files and the new untracked
measurement directory.

### 4.2 Limitations and blockers

1. **Full suite not clean (deliverable 1).** HEAD has 120 pre-existing failures
   (41 targets). In-scope native refreshes fixed 28 original failures (4 targets green)
   and 3 transient census-ripple failures, leaving **91 distinct test failures**; all
   require edits outside the allowed write set (`tests/**`, `tests/fixtures/**`,
   `README.md`, `src/tools/config.rs`, or the frozen `tools/bridge.ml`/goldens/tracked
   answers). No test assertion was weakened or removed. A full-suite run after all
   changes was not repeated; instead the 41 initially failing targets were re-run and the
   two targets touched by the final metamorphic fix were re-run.
2. **Census resolved; fixture ripple not applied.** The authoritative 292-task census is
   refreshed (`current-emission.csv` all 292 rows at emitter_source `7931297b…`,
   compiler_revision `2b2ab655…`), `template_provenance --check`, `research_dashboard
   --check` and `evidence_dimensions --historical-audit` pass/run; but the test fixtures
   that pin old census outputs (`tests/fixtures/t11_131_2b/cli/check_emission.out`,
   `generation_ed.csv`/`keys`/`stdout`, `research/axis-a` fixtures) still expect the
   pre-refresh state and were not hand-edited (outside the allowed native-write scope);
   they remain part of the 91 failures.
3. **One manual prose edit.** `research/CLAIMS.md`'s §"The generalisation metrics"
   `Exact reproducibility` prose row was reconciled by hand (not by a native write flag)
   so `research_dashboard --check` passes; this mirrors T11.137.7. All other CLAIMS
   changes are the generated block written by `research_dashboard --root .`.
4. **Repair transactions remain unrepaired.** 0/33 rows repaired; `self_containment_repair
   --write` reports `repairable=0` while the read-only probe reports 16 self-contained
   byte-order rows and 17 still-unbound arithmetic-helper rows. The 17 require general
   emitter changes + identity/refreeze; all 33 require decision-0043 official-evaluator
   receipts, a sanctioned existing-row admission path not blocked by the locked
   `.bench/s2n-bignum/{arm,x86}/proofs/base.ml`, and the evidence gate. No fake or
   unverified lemma was introduced and no answer/ledger/observation was hand-edited.
5. **Frozen manifest untouched.** No `freeze_sealed_engine --out` run; the final
   `--verify` is `ok`. A refreeze is required once any emitter change for the 17 remaining
   repairs is made.
6. **Repository publication is handled by the orchestrator.**
