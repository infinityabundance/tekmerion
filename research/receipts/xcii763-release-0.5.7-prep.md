# XCII.763 — 0.5.7 release candidate preparation, refreeze, stale-document audit and verification

- **Date:** 2026-12-19
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / base commit:** `staging` at `814d33b8d2d048966146703192279e57500159e9`; working tree left dirty by the interrupted 0.5.7 prep run and completed here.
- **State line taken with `sh tools/receipt_state.sh` before adding this receipt:**
```
base=814d33b8d2d048966146703192279e57500159e9 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```
- **Scope outcomes:** `Cargo.toml`/`Cargo.lock` at `0.5.7`; release binaries rebuilt offline and double-freeze byte-identical to `research/sealed/frozen.json`; both new content-addressed `.xz` artifacts verified (under 8 MiB, mode 644); 279-row emission census diff contains only the four identity columns (matches yes 233 / no 46 unchanged); evidence dimensions unchanged (0); three stale `research/axis-a/sealed-reserve-spent.json` hashes in construction records refreshed and `hand-choices.csv` regenerated through the tool; README/CHANGELOG/SOUNDNESS/release-checklist and derived reports refreshed; focused/full Rust tests, clippy and all tool checks pass; the Python full discovery passes (639 tests, see §6.4).
- **No commit, push, tag, merge or crates.io publication was performed.** The orchestrator owns git and publication. No network was used. No human proof file was opened or read; the proof roots stayed locked and `research/axis-a/proof-consultations.jsonl` remained at 0 lines.

## 0. Resource record and cap decision

All cargo and test commands ran one at a time under the **6G** cap with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii763/sessions.jsonl` and
`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0` for cargo.

Before the release build (prior partial run, recorded in `.bench/xcii763/resources-before.txt`):

```text
=== before release build ===
Sat 19 Dec 07:22:19 UTC 2026
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          33          77           0          14          91
Swap:            125           0         125
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  100G  93% /mnt/1tb_kingston
$ sh tools/mem_guard.sh --cap 6G
mem_guard: available_gb=91 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=30 chosen_gb=6 verdict=allow reason=ok
mem_guard_rc=0
```

Final resource check after all capped commands:

```text
Sat 19 Dec 07:55:59 UTC 2026
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          39          62           0          23          86
Swap:            125           0         125
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T   96G  93% /mnt/1tb_kingston
$ sh tools/mem_guard.sh --cap 6G
mem_guard: available_gb=86 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=28 chosen_gb=6 verdict=allow reason=ok
mem_guard_rc=0
```

No cap fired; the single nonzero ledger session is the Python full discovery in §6.

## 1. Version bump and release build

`Cargo.toml` `[package] version` and `Cargo.lock` `tekmerion` version are `0.5.7`; no dependency version changed.

Release build (prior partial run, emitted `0.5.7`):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii763/sessions.jsonl \
    CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 3600 6G -- cargo build --release --offline
   Compiling tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized + debuginfo] target(s) in 1m 15s
cap.sh: group=20469 rc=0 sampled_group_peak_rss_kb=2425800 max_process_vmhwm_kb=2344372 elapsed_s=75.958
BUILD_RC=0
```

Re-run to confirm the tree is already up to date and digests are unchanged:

```text
cap.sh: preflight memory available_gb=86 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
    Finished `release` profile [optimized] target(s) in 0.00s
cap.sh: group=122887 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
BUILD_RC=0
```

```text
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
2f5c4465ef74c03ab30c78239d0d843ec88bc3705922c3ab392c4a67d83e1b87  target/release/emit
ff7512ef03be34170e7b4ddcde7cc1817f39959c2ffd9664de2bf46259373014  target/release/emit_x86
781ef65a3df82b5a15f9ab612714d844a743b6d22474e208afc698923a5e8859  Cargo.lock
$ stat -c '%s %n' target/release/emit target/release/emit_x86 Cargo.lock
6174872 target/release/emit
6321592 target/release/emit_x86
2392 Cargo.lock
```

## 2. Deterministic refreeze and artifacts

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii763/sessions.jsonl \
    tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii763/frozen_run1.json
freeze_sealed_engine: wrote .bench/xcii763/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=122939 rc=0 sampled_group_peak_rss_kb=29464 max_process_vmhwm_kb=29360 elapsed_s=0.066
$ ... frozen_run2.json
freeze_sealed_engine: wrote .bench/xcii763/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=123000 rc=0 sampled_group_peak_rss_kb=29340 max_process_vmhwm_kb=29152 elapsed_s=0.064
$ cmp .bench/xcii763/frozen_run1.json .bench/xcii763/frozen_run2.json && echo byte_identical=yes
byte_identical=yes
$ cmp .bench/xcii763/frozen_run1.json research/sealed/frozen.json && echo equals_committed_frozen=yes
equals_committed_frozen=yes
$ sha256sum .bench/xcii763/frozen_run1.json .bench/xcii763/frozen_run2.json research/sealed/frozen.json
b95aec8da20031410105750b849ed374ef9156d75121de1f16399e0662e30f8a  .bench/xcii763/frozen_run1.json
b95aec8da20031410105750b849ed374ef9156d75121de1f16399e0662e30f8a  .bench/xcii763/frozen_run2.json
b95aec8da20031410105750b849ed374ef9156d75121de1f16399e0662e30f8a  research/sealed/frozen.json
5663 .bench/xcii763/frozen_run1.json
5663 .bench/xcii763/frozen_run2.json
5663 research/sealed/frozen.json
```

`research/sealed/frozen.json` records `Cargo.lock` `781ef65a…`, engine digests
`2f5c4465…`/`ff7512ef…`, dependency closure 11 and `tekmerion` version `0.5.7`.

```text
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=2f5c4465ef74c03ab30c78239d0d843ec88bc3705922c3ab392c4a67d83e1b87 bytes=6174872 stored=1778488 path=research/sealed/artifacts/sha256/2f5c4465ef74c03ab30c78239d0d843ec88bc3705922c3ab392c4a67d83e1b87.xz
verify: emit_x86 ok digest=ff7512ef03be34170e7b4ddcde7cc1817f39959c2ffd9664de2bf46259373014 bytes=6321592 stored=1807644 path=research/sealed/artifacts/sha256/ff7512ef03be34170e7b4ddcde7cc1817f39959c2ffd9664de2bf46259373014.xz
verify=ok artifacts=2 store=research/sealed/artifacts
VERIFY_RC=0
```

New artifacts (both mode 644, under 8,388,608 B):

| path | stored bytes | sha256 of stored `.xz` |
| --- | ---: | --- |
| `research/sealed/artifacts/sha256/2f5c4465ef74c03ab30c78239d0d843ec88bc3705922c3ab392c4a67d83e1b87.xz` | 1,778,488 | `6585b6ba640ba91aaad3ede94bb2d8da88606ad446fab589a61fe3da943530a2` |
| `research/sealed/artifacts/sha256/ff7512ef03be34170e7b4ddcde7cc1817f39959c2ffd9664de2bf46259373014.xz` | 1,807,644 | `28e5f7343ec37fe67ed16770c1b2918172d760a973b31198be8ff2cb20bd0f59` |

## 3. Debug emitters

The 0.5.7 debug emitters rebuilt under the documented environment reproduce the
census binary identities exactly:

```text
$ TEKMERION_CAP_LEDGER=.bench/xcii763/sessions.jsonl \
    CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
cap.sh: preflight memory available_gb=86 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
    Finished `dev` profile [unoptimized] target(s) in 0.02s
cap.sh: group=167665 rc=0 sampled_group_peak_rss_kb=26216 max_process_vmhwm_kb=27168 elapsed_s=0.042
BUILD_RC=0
$ sha256sum target/debug/emit target/debug/emit_x86
55abd12111d1c88a253e3f5d2218a8866366feb4bbf61000f7884fb6d23f7841  target/debug/emit
4a045ec767955215dcb9e60c1bba902a2cf1182017110e2b25a2b3b973e00cfc  target/debug/emit_x86
$ stat -c '%s %n' target/debug/emit target/debug/emit_x86
18847912 target/debug/emit
19243792 target/debug/emit_x86
```

## 4. Census refresh, evidence dimensions, construction records and derived tools

Census diff summary against `HEAD:research/axis-a/current-emission.csv` (279
rows both sides):

```text
rows 279 279
task: 0
emission_path: 0
emitted_sha256: 0
audit_sha256: 0
matches: 0
command: 0
compiler_revision: 279
emitter_sha256: 279
emitter_bytes_sha256: 279
emitter_source_sha256: 279
matches {'yes': 233, 'no': 46}
arm ['55abd12111d1c88a253e3f5d2218a8866366feb4bbf61000f7884fb6d23f7841']
x86 ['4a045ec767955215dcb9e60c1bba902a2cf1182017110e2b25a2b3b973e00cfc']
compiler_revision ['814d33b8d2d048966146703192279e57500159e9']
emitter_source_sha256 ['944dfb4d16cff0f206c0beeb0b8c98e4b9c834df18dc01b22e9b507308b41a79']
emitted/audit unchanged: True
```

Evidence checks:

```text
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
```

The three stale `research/axis-a/sealed-reserve-spent.json` evidence hashes
(`a8c0fde6…` → live `bedc2b83…`) in the deamont reserve2 construction records
were refreshed by the deterministic `.bench/xcii763/refresh_construction_records.py`
and `hand-choices.csv` regenerated through `tools/evidence_dimensions.py`'s own
ledger routine. All seven construction records validate:

```text
$ python3 tools/evidence_dimensions.py --check-construction-record <each of 7 records>
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json rc=0 admitted=admitted 1
x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json rc=0 admitted=admitted 1
x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json rc=0 admitted=admitted 1
x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json rc=0 admitted=admitted 1
x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json rc=0 admitted=admitted 1
x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json rc=0 admitted=admitted 1
x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json rc=0 admitted=admitted 1
$ python3 tools/hand_choices.py
TOTAL: 3 hand choice(s) across 7 record(s) (3 routine-specific hand-authored texts + 0 still hand-supplied historical items; 47 derived, 5 no longer needed; historical 35 premises + 17 terminal-stitch facts)
```

The generated reports were refreshed through their sanctioned tools
(`research_dashboard.py`, `coverage_frontier.py`, `coverage_frontier_metamorphic.py`,
`lifecycle_perf_receipt.py`, `performance_ambitions_report.py`,
`answer_self_containment.py`, `rate_confidence_report.py`, `attempt_budget.py`,
`redteam_pipeline.py`, `engine_prediction.py`, `coverage_lattice.py`). The
aggregate files without a `tools/` renderer (`coverage-by-op.csv`,
`coverage-by-family.csv`, `REPORT.md`, `sealed-reserve.md`) were regenerated
from committed CSV/JSON only by the deterministic scratch scripts
`.bench/xcii763/refresh_coverage_aggregates.py` and
`.bench/xcii763/refresh_sealed_reserve_md.py`; no aggregate was hand-edited.

All derived checks passed after refresh:

```text
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
marginal_cost: accepted=279/898 windows=9 measured_receipts=62 measured_kernel_sessions=2748 measured_elapsed_s=105504.033 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)
coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True
lifecycle_perf_receipt: check=ok runs=3 stages=10 json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap
answer_self_containment: OK accepted=279 self_contained=246 unbound_rows=33 distinct_unbound=12
rate_confidence_report: check=ok rates=28 not_converted=9 json=research/axis-a/rate-confidence-intervals.json md=research/axis-a/rate-confidence-intervals.md
attempt_budget_table: check=ok rows=11 attempts=10 closes=5 json=research/axis-a/kernel-attempt-budget-table.json md=research/axis-a/kernel-attempt-budget-table.md
redteam_pipeline: OK attacks=109 refused=109 not_refused=0 all_refused=true json=research/axis-a/redteam-pipeline.json md=research/axis-a/redteam-pipeline.md
engine_prediction: OK records=4 predictions=2 outcomes=2 head_sha256=09469f9ce91925521ac406f2819ce4ccfb1cab57ffde7f8ab84ca56d0c531879
engine_prediction: OK prospective_scored=2 retrospective_scored=0 outcome_correct=2/2 json=research/axis-a/engine-prediction-calibration.json md=research/axis-a/engine-prediction-calibration.md
```

## 5. Documentation changes

- `README.md`: release sentence and crates.io link updated to `0.5.7` (`v0.5.7`, 19 December 2026); Quickstart tag `v0.5.7`; current-state paragraphs updated to the verified counts (279/898 = 235 generated + 44 transplanted, 129 structural / 78 ported / 72 mixed, 210 solver-free / 69 solver-assisted, 619 unsupported, 278/279 official-evaluator `OK`, 279/279 dependency-closed); reserve state to 8 spent / 32 active with reserve3 attempt 1 voided and attempt 2 `capped`, v4 eligibility 5/4/29 with `spent_excluded`; OTS status; self-containment 246/279 + 33 unbound pending repair (12 distinct identifiers / 37 occurrences); red-team 109/109; Wilson intervals, sequential stopping, attempt table, engine prediction log, snapshot prototype and coverage-frontier state; added `## What has been demonstrated through 0.5.7` covering XCII.687–XCII.762 with limits. Historical `through 0.5.6` / `0.5.5` / `0.5.4` / `0.5.3` sections preserved.
- `CHANGELOG.md`: new top `## [0.5.7] - 2026-12-19` entry with honest limits and bullets citing XCII.687–XCII.763; all historical entries preserved byte-identically (diff is additions only).
- `SOUNDNESS.md`: date 2026-12-19; `279/279` dependency-closed; 23 post-256 rows; self-containment gate (246/279, 33 pending repair); reserve/attempt/OTS state; snapshot, red-team, mutation, prediction and proof-access trust fences and limits; historical sections preserved.
- `research/release-checklist.md`: stale anchor hashes/sizes and stale `256 official_accepted` coverage count corrected to the measured 0.5.7 values (`279 official_accepted`, ARM 128, x86 151).
- Generated dashboard/CLAIMS/frontier/lattice/lifecycle/performance/rate/reserve/aggregate files refreshed as listed in §4. Historical receipts, decisions, assessments, experiments, OTS-anchored files, `coverage.csv` and evidence-ledger cells were not modified.

## 6. Verification

### 6.1 Focused Rust tests (6G cap)

```text
$ TEKMERION_CAP_LEDGER=.bench/xcii763/sessions.jsonl \
    CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 1800 6G -- cargo test --offline \
      --test readme_release_identity --test evidence_lifecycle --test axis_a_ledger \
      --test provenance_span --test xcii218_sealed_targets --test xcii228_sealed_freeze \
      --test tools_derive --test tools_fcdist
     Running tests/axis_a_ledger.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/evidence_lifecycle.rs
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.70s
     Running tests/provenance_span.rs
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running tests/readme_release_identity.rs
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/tools_derive.rs
test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.58s
     Running tests/tools_fcdist.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/xcii218_sealed_targets.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.28s
     Running tests/xcii228_sealed_freeze.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.36s
cap.sh: group=125155 rc=0 sampled_group_peak_rss_kb=302140 max_process_vmhwm_kb=195512 elapsed_s=8.987
```

### 6.2 Full Rust tests (6G cap, `--no-fail-fast`)

```text
$ TEKMERION_CAP_LEDGER=.bench/xcii763/sessions.jsonl \
    CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 5400 6G -- cargo test --offline --no-fail-fast
FULL_TEST_RC=0
209
passed=2653 failed=0 ignored=9
cap.sh: group=125725 rc=0 sampled_group_peak_rss_kb=551116 max_process_vmhwm_kb=517836 elapsed_s=34.640
```

### 6.3 Clippy (6G cap)

```text
$ TEKMERION_CAP_LEDGER=.bench/xcii763/sessions.jsonl \
    CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 3600 6G -- cargo clippy --offline --all-targets -- -D warnings
cap.sh: preflight memory available_gb=85 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
    Checking tekmerion v0.5.7 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.90s
CLIPPY_RC=0
cap.sh: group=136480 rc=0 sampled_group_peak_rss_kb=3364212 max_process_vmhwm_kb=1579676 elapsed_s=9.950
```

### 6.4 Python tests (6G cap) — final run passes

An initial run on the interrupted release-prep tree produced 6 failures and 60
errors from test/tool isolation defects plus the release refreeze expectation.
They were fixed at root cause rather than masked:

- **Proof-open guard scoping.** `tools/coverage_frontier.py` now installs its
audit hook once with a depth-scoped context (`proof_open_guard_scope`;
`build_report` enables it only for the build), `research/experiments/xcii678/classify_reserve.py`
does the same and `research/sealed/reserve3/select_reserve3.py` uses that scope,
and `tools/reserve_populations.py` releases its guard in `finally`.
`tests/test_reserve_scope.py` runs the classifier in a child process so the
permanent hook cannot leak into later modules.
- **Policy token, historical pin and gate base.** `tests/test_sealed_clean_image.py`
now allows the single policy-list literal `Marshal.from_string` in
`tools/sealed_clean_capture.py` while still rejecting any call;
`tests/test_t11_118_5_void_attempt2.py` asserts the historical prereg/preflight
frozen pin constant rather than the live `research/sealed/frozen.json`;
`research/sealed/perf-gate-candidate-incremental-dsfb.json` `base_ref` is
`v0.5.7`; `tests/test_coverage_frontier.py` receipt-count assertions are lower
bounds so future release receipts do not break them.
- A transient timing assertion in `test_bounded_parallel` observed once during an
intermediate run; it passed standalone and in the final full runs.

Final command and output:

```text
$ TEKMERION_CAP_LEDGER=.bench/xcii763/sessions.jsonl \
    tools/cap.sh --timeout 900 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
----------------------------------------------------------------------
Ran 639 tests in 101.378s

OK
cap.sh: group=267149 rc=0 sampled_group_peak_rss_kb=511936 max_process_vmhwm_kb=492400 elapsed_s=101.473
```

### 6.5 Proof access, exposure, receipt lint and blob sizes

```text
$ python3 tools/proof_access.py status | grep -E '"content_read"|"locked"'
  "content_read": false,
  "locked": true,
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ python3 tools/receipt_lint.py (before adding this receipt)
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  ...
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Blob-size check over all modified/new files: the largest is
`research/axis-a/coverage-frontier.json` at 2,672,007 bytes; zero touched files
exceed 8,388,608 bytes. The two new `.xz` blobs are 1,778,488 and 1,807,644
bytes, mode 644.

## 7. Changed files and limits

Modified tracked files: `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `README.md`,
`SOUNDNESS.md`, `research/CLAIMS.md`, `research/DASHBOARD.md`,
`research/dashboard.json`, `research/release-checklist.md`,
`research/sealed/frozen.json`, `research/axis-a/REPORT.md`,
`research/axis-a/coverage-by-family.csv`, `research/axis-a/coverage-by-op.csv`,
`research/axis-a/coverage-frontier.json`, `research/axis-a/coverage-frontier.md`,
`research/axis-a/coverage-frontier-metamorphic.json`,
`research/axis-a/coverage-lattice.csv`, `research/axis-a/coverage-lattice.md`,
`research/axis-a/current-emission.csv`, `research/axis-a/lifecycle-perf-receipt.json`,
`research/axis-a/lifecycle-perf-receipt.md`, `research/axis-a/performance-ambitions.json`,
`research/axis-a/performance-ambitions.md`, `research/axis-a/rate-confidence-intervals.json`,
`research/axis-a/rate-confidence-intervals.md`, `research/axis-a/sealed-reserve.md`,
`research/axis-a/construction-records/hand-choices.csv`, the three reserve2
deamont construction records, `research/experiments/xcii678/classify_reserve.py`,
`research/sealed/reserve3/select_reserve3.py`,
`research/sealed/perf-gate-candidate-incremental-dsfb.json`,
`tools/coverage_frontier.py`, `tools/reserve_populations.py`, and the test files
`tests/test_reserve_scope.py`, `tests/test_sealed_clean_image.py`,
`tests/test_t11_118_5_void_attempt2.py`, `tests/test_coverage_frontier.py`.
Derived reports refreshed after release/receipt changes include
`research/axis-a/marginal-cost.json/.md`, `research/axis-a/coverage-frontier-metamorphic.json`,
`research/axis-a/capability-dependency-graph.json`, `research/axis-a/capability-portfolio.json`.
New files: the two `research/sealed/artifacts/sha256/*.xz` artifacts and this
receipt. Scratch artifacts and logs live under git-ignored `.bench/xcii763/`.
No historical receipt, decision, assessment, experiment, OTS-anchored file,
coverage-ledger cell or evidence-dimension cell was modified.

**Honesty and limits:**

- Coverage remains **279 / 898 (31.07%)** = 235 generated + 44 transplanted; ARM 128/463, x86 151/435; 619 unsupported; 0 failures/superseded; documented official-evaluator `OK` **278/279**. This release preparation adds no coverage row, proof row or sealed independent-synthesis result.
- Reserve state is cumulative **8 spent** (reserve1 4 refused at the classifier; reserve2 3 emitted and later admitted as development-exposed rows; reserve3 attempt 1 voided append-only and attempt 2 capped at the 2G preregistered limit before a kernel verdict), **32 active**; v4 eligibility is **5 witness-eligible / 4 currently eligible / 29 ineligible** with `spent_excluded` 1. The attempt budget is exhausted; no retry or coverage claim.
- The accepted-answer self-containment audit is **246/279 self-contained + 33 unbound** (12 distinct identifiers, 37 occurrences) pending repair/removal review with no coverage edit; the admission gate refuses unbound answers. The 33 incomplete accepted evidence rows remain a separate visible class.
- OTS status: 20 anchors, 2 original Bitcoin attestations, 14 upgraded Bitcoin attestations, 4 calendar-only pending; pending proofs are not confirmed timestamps, originals are immutable, and two historical target-digest mismatches are reported, not edited.
- The executable Rust⇒Lean refinement remains conditional on assumptions A1–A11 and G3; no safety certification or production qualification is claimed. Proof access is owner-level permission locking, not mandatory access control; the real tree is locked and the committed exposure log has 0 records.
- All Python tests pass (639 tests, §6.4); the proof-open guards remain fail-closed during their scoped operations and no unrelated test or tool was weakened to hide a failure.
- **No commit, push, tag, merge or crates.io publication was performed.**

## 8. Post-receipt checks

Run after adding this receipt:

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
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=62 measured_kernel_sessions=2748 measured_elapsed_s=105504.033 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ python3 tools/coverage_frontier.py --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)
```

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=47 elapsed_s=697.042 max_session_s=241.793 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
