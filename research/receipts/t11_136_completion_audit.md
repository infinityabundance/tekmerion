# T11.136 completion audit — landed items .1–.4, .7–.11, .13–.14 plus .5/.6 closure

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
`ebd3a22360f5d8694f31e3bae83ffee69bd02ecb`. No git write was performed; the
work is left in the working tree for orchestrator verification and publication.
No `.py` file was created, edited, renamed or deleted. No protected proof path
or answer text was opened. Raw outputs are under
`research/receipts/t11_136_completion_audit_measurements/`.

## Anchor verification

```text
sha256(research/sealed/frozen.json) = 535daf1bf1ef065d1386225064e8be4362a97637a425f7fc5b00140abc165d68
sha256(tools/bridge.ml)             = d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e
sha256(tools/bridge_cmul.ml)        = c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27
sha256(tools/bridge_fwd_mont.ml)    = 57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2
sha256(target/release/emit)         = 8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75
sha256(target/release/emit_x86)     = bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f
freeze_sealed_engine --verify        = verify=ok
frozen_artifact verify               = verify=ok artifacts=2 store=research/sealed/artifacts
```

Full verbatim output is in `anchors_after.txt`; the same values were observed
at task start. No release binary was rebuilt.

## Item-by-item evidence audit

| Item | Acceptance criterion (restated) | Receipt / measurement evidence | Current-tree check / result |
|---|---|---|---|
| T11.136.1 | Generic two-value offset rewrite before elimination and quotient/remainder columns; offline dump result; receipt. | `research/receipts/t11_136_1_2_offset_rewrite_quotient_elimination_runs.md`; `research/receipts/t11_135_1-measurements/t11_136_*` (selftest, offline branch-33 checks, bridge tests). | Bridge source has the generic helpers (`fwd_elim_two_value_bounds`, `fwd_elim_offset_base`, `fwd_elim_qr_column_atoms`, `fwd_dump_refusal`); `tools/bridge_fwd_mont.ml` anchor matches; `cargo test --offline --test t11_131_8d_python_test_batch bridge_fwd_cert` output `17 passed; 0 failed` (`tests_bridge_fwd_cert.txt`). Offline validation remains bounded as recorded in the receipt, not a full branch-33 closure. |
| T11.136.2 | Default bounded refusal dumps, fresh private witness `dev_real_p384`, development `tomont_p384` run with actual verdict or exact blocker; correct partial-run totals; receipt. | `research/receipts/t11_136_1_2_offset_rewrite_quotient_elimination_runs.md` §4–5 and §7; `t11_136_dev_real_p384_run4*.out/json`, `t11_136_tomont_p384_run3*.out/json`, `t11_136_tomont_p384_run3_default_refusal_dump.txt`. | Receipt records checked private witness `P_TOMONT_REAL_P384_CORRECT` and the exact development blocker `FWD_SPLIT_LIMIT: refusing to split atom &(bitval carry_s48) beyond 4 split levels` (partial traversal; no partial-total comparison). The development `tomont_p384` blocker class recorded in T11.136.2 is superseded by later sealed evidence: `research/receipts/t11_139_final_spend.md` records a sealed `CheckedVerdict` for `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (`conclusion_sha256=45a966b1731ceff8b0b67c0fe29b5032106daf4a704684b3b8fd84b3d29cc7ef`, `hyp=0 frees=0 mask=[1,2,3]`), and `research/receipts/t11_139_sealed_pipeline_rehearsal_realcap.md` records the real-cap `CheckedVerdict` rehearsal on `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`. The specific `arm.bignum_tomont_p384` development row in T11.136.2 is not replayed by those receipts and is not claimed here. |
| T11.136.3 | Fix the two residual-directed discovery (DSFB) receipt-lint offenders so `receipt_lint .` is clean; record full-suite total after repairs; explain `protected_changed=True`; receipt. | `research/receipts/t11_136_3_7_8_11_13_14_governance_fixes.md` §1 and §7; `research/receipts/t11_136_governance_measurements/full_suite_cargo_test_no_fail_fast_final.txt`. | `receipt_lint .` returns `0 offender(s)` (`check_receipt_lint_root.txt`); `receipt_lint research/receipts` returns `0 offender(s)` (`check_receipt_lint_receipts.txt`); `coverage_frontier_metamorphic --check` reports `development_identical=True protected_changed=True privacy=True` and the regenerated report carries the temporary-fixture explanation. The historical full-suite total is in the receipt; no full-suite run was repeated here (T11.136.15 scope). |
| T11.136.4 | Identify the two OTS target mismatches, recover exact stamped versions as read-only snapshots, verify anchors, require new stamps for later changes, explain preregistration impact; snapshots/check/tests/receipt. | `research/receipts/t11_136_4_6_10_ots_prereg_reachability.md` §1 and §7; `research/receipts/t11_136_4_6_10_measurements/`; `research/sealed/ots-snapshots/`. | `ots_status --check` reports `SUMMARY: anchors=23 ...` with `TARGET_MISMATCH: research/axis-a/sealed-reserve.json.ots, research/sealed/reserve-populations-v4-eligibility.json.ots` and rc=0 (`check_ots_status.txt`); `--verify-snapshots` reports `snapshot_anchor_matches=2`, `current_changed_targets=2`, `explicitly_distinguished=true` (`check_ots_snapshots.json`); `t11_136_4_ots_snapshots` passed 2/0. Residual limit: the two historical anchors still report `target_match=NO`; that is the honest state. |
| T11.136.5 | Regenerate or settle drifted dev rows via sanctioned tooling, or name exact blockers; label widths 4..9 hand-guided; census reads `never emitted` not `drifted`; do not port OCaml strategies; census check, regenerated rows, tests/receipt. | `research/receipts/t11_136_5_9_dev_rows_and_cgroup_workers.md` §3; `research/receipts/t11_136_5_harness_gap_census.md`; `research/receipts/t11_136_completion_audit_measurements/`. | `dev_row_freeze_census --check` passes both reports with `rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0 all_rows_reemitted=false` (`dev_row_freeze_census_check.txt`, `dev_row_compatibility_census_check.txt`); census tests passed 5/0; unmarked drift, wrong refusal signature, input drift, and real emission controls pass. No emitter or OCaml strategy change. |
| T11.136.6 | Attempt-2 builder/fixture uses digests recorded at the time; restore historical expected hashes so later source edits cannot move the past preregistration; audit `.bench/` dependencies; builder/fixture/tests/receipt + audit. | `research/receipts/t11_136_4_6_10_ots_prereg_reachability.md` §2; `research/receipts/t11_136_6_pinned_inputs_audit.md`; `tests/fixtures/t11_131_6a/sealed/attempt2_prereg/pinned-inputs.json`. | `t11_131_6a_corpus_sealed_tools` passed 22/0 (attempt-2 filter 4/0); pinned-input manifest matches all 33 fixture files; tamper controls change/refuse/drift; later source edits leave the historical expected document byte-identical. Historical expected SHA-256 `cfe29b83…` and anchored preregistration `f9855d0b…`/`.ots` `de115b07…` unchanged. |
| T11.136.7 | Native refresh command/tool requires non-empty written reason per refreshed fixture; fail closed without reasons; tool/tests/process docs/receipt. | `research/receipts/t11_136_3_7_8_11_13_14_governance_fixes.md` §2; `research/fixture-refresh-manifest.json`; `research/release-checklist.md` §7b. | `fixture_refresh --root . --check` reports `OK entries=12 manifest=./research/fixture-refresh-manifest.json` (`check_fixture_refresh.txt`); `t11_136_7_fixture_refresh` passed 4/0. |
| T11.136.8 | Audit why the preregistration hash moved; record or confirm no trust-guard edit; line for any `library_trust_guard` change; rerun tests proving sealed trust refusal holds; audit/diff/tests/receipt. | `research/receipts/t11_136_3_7_8_11_13_14_governance_fixes.md` §3; `research/receipts/t11_136_governance_measurements/`. | Receipt audit records `src/tools/library_trust_guard.rs` unchanged around the move and `src/tools/sealed_clean_capture.rs` commit as the cause. Current-tree tests: `t11_131_5_governance_tools library_trust_guard` passed 1/0 (`tests_trust_guard.txt`), `t11_131_8b_python_test_batch sealed_clean` passed 6/0 (`tests_sealed_clean.txt`), and `attempt2_build_preregistration_fixture_parity_and_real_refusal` passes in the attempt-2 suite. |
| T11.136.9 | Replace per-worker RLIMIT_AS isolation with validated cgroup v2 per-child memory limits, allow higher caps under aggregate budget, keep fail-closed isolation; implementation/tests/measured peak/receipt. | `research/receipts/t11_136_5_9_dev_rows_and_cgroup_workers.md` §1–2, §4; `research/receipts/t11_136_5_9_measurements/`. | `cargo test --offline --lib worker_cgroup::tests` passed 6/0 (`tests_worker_cgroup.txt`); `t11_131_8b_python_test_batch sealed_clean` passed 6/0 (`tests_sealed_clean.txt`); cgroup source and receipt record host cgroup v2 enforcement, bounded parallel selftest and fail-closed blockers. The heavy parallel selftest was not rerun here; receipt evidence is preserved. |
| T11.136.10 | Exclude spent/development-exposed targets from reserve eligibility; add private same-shape rehearsal for untouched `arm.bignum_tomont_p521` without protected probing; audit/tests/rehearsal/receipt. | `research/receipts/t11_136_4_6_10_ots_prereg_reachability.md` §3; `research/receipts/t11_118_18-entrypoint-rehearsal.json`; `research/receipts/t11_136_4_6_10_measurements/reachability_audit.json`. | `t11_118_18_entrypoint_reachability` passed 4/0 (`tests_affected_t11_136.txt`); rehearsal record records `protected_target_probed=false`, `reserve_spend_applied=false`, `answer_written=false`; receipt audit records 33 total, 1 eligible (`arm.bignum_tomont_p521`) and excluded spent `arm.bignum_tomont_p384`. |
| T11.136.11 | Rename unfamiliar-implementation success to `private_corpus_success`, keep outside sealed success 0, remove implied external-generalisation claim; report/tests/receipt. | `research/receipts/t11_136_3_7_8_11_13_14_governance_fixes.md` §4; `research/axis-a/math-dependency-compression-metrics.{json,md}`. | `math_dependency_metrics --root . --check` reports `OK json=... md=... L_math=3.530864` (`check_math_dependency_metrics.txt`); JSON carries `private_corpus_success` with `outside_private_corpus_success: 0` and the bounded note; `t11_120_math_dependency_metrics` passed 2/0. |
| T11.136.13 | Remove stale construction-boundary entries; update `research/construction-boundary.json`, checker/tests and receipt so stale violations are resolved, not pending; boundary check/tests/receipt. | `research/receipts/t11_136_3_7_8_11_13_14_governance_fixes.md` §5; `research/construction-boundary.json`. | `target/debug/t11_127 construction-boundary --root . --check` (`src/tools/construction_boundary.rs`) reports `OK primitives=11 frozen=11 discovered_capabilities=1 recorded_violations=2` (`check_construction_boundary.txt`); both violations are `status=resolved` with tokens `FWD_WC_TEL_2`/`FWD_WC_TEL_3` absent from the current `tools/bridge_fwd_mont.ml`; `t11_127_construction_boundary` passed 5/0. |
| T11.136.14 | Audit T11.118–T11.128 standalone modules against the no-new-prototype rule; record production wiring or exact blocker/integration plan in a checked ledger/decision update; ledger/check/tests/receipt. | `research/receipts/t11_136_3_7_8_11_13_14_governance_fixes.md` §6; `research/decision-0036-module-audit.{json,md}`; decision 0036 appendix. | `decision_0036_audit --root . --check --git-check` reports `OK modules=45 wired_production=3 wired_shared=1 prototypes=26 diagnostic=15` (`check_decision_0036_audit.txt`); `t11_136_14_decision_0036_audit` passed 3/0. The count difference from the original receipt reflects later wiring of `conditional_select` and `constraint_propagation`; statuses remain honest. |

Items T11.136.12 and T11.136.15 are outside this audit request.

## Current-tree checks (verbatim)

```text
$ ./target/debug/receipt_lint .
receipt_lint: 2 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected TODO.md
  corrected Tekmerion 898 proof compiler roadmap.md
receipt_lint: 0 offender(s), 2 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion

$ ./target/debug/receipt_lint research/receipts
receipt_lint: 49 receipt(s) carry an appended correction (historical claims acknowledged)
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts

$ ./target/debug/todo_lint --root .
todo_lint: OK TODO.md=95048 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open

$ ./target/debug/todo_index --root . --check
todo_index: OK

$ ./target/debug/research_dashboard --root . --check
research_dashboard: OK (accepted=286/898, unsupported=612; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ ./target/debug/schema_conformance --root . --json
{"ok":true,"schema_count":109,"breaking_changes":0,"additive_changes":1,"errors":[]}

$ ./target/debug/oracle_parity --verify-freeze --root .
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612

$ ./target/debug/fixture_refresh --root . --check
fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json

$ ./target/debug/math_dependency_metrics --root . --check
math_dependency_metrics: OK json=research/axis-a/math-dependency-compression-metrics.json md=research/axis-a/math-dependency-compression-metrics.md L_math=3.530864

$ ./target/debug/coverage_frontier_metamorphic --root . --check
coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True

$ ./target/debug/t11_127 construction-boundary --root . --check
construction_boundary: OK primitives=11 frozen=11 discovered_capabilities=1 recorded_violations=2

$ ./target/debug/decision_0036_audit --root . --check --git-check
decision_0036_audit: OK modules=45 wired_production=3 wired_shared=1 prototypes=26 diagnostic=15

$ ./target/debug/t11_128 doctrine-laws --root . --check
doctrine_laws: OK laws=6 capabilities=7 checklist_entries=19 todo_items=108 grandfathered=108 new_declared=0 problems=0

$ ./target/debug/ots_status --root . --check
TARGET_MISMATCH: research/axis-a/sealed-reserve.json.ots, research/sealed/reserve-populations-v4-eligibility.json.ots
ots_status: OK anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7 upgraded_files=14

$ ./target/debug/ots_status --root . --verify-snapshots
"ok": true, counts: snapshots=2, snapshot_anchor_matches=2, current_changed_targets=2
```

Individual check output files are stored in
`research/receipts/t11_136_completion_audit_measurements/check_*.{txt,json}`.
The `port_inventory`/`port_acceptance`/`port_parity` current-tree checks are
recorded in `check_port_inventory.txt`, `check_port_acceptance.txt`,
`check_port_parity.txt` after the native derived-report refresh:

```text
$ ./target/debug/port_inventory --root . --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=621498 markdown_bytes=51582
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md

$ ./target/debug/port_acceptance --root . --write
PORT_ACCEPTANCE_WRITE_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162800 markdown_bytes=56278
wrote ./research/rust-port-acceptance-matrix.json and ./research/rust-port-acceptance-matrix.md

$ ./target/debug/port_parity --root . --write
PORT_PARITY_WRITE_OK rows=322 byte_identical=58 json_bytes=1026034 markdown_bytes=70569
wrote ./research/receipts/t11_131_9-parity-matrix.json and ./research/receipts/t11_131_9-parity-matrix.md

$ ./target/debug/port_inventory --root . --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=621498 markdown_bytes=51582

$ ./target/debug/port_acceptance --root . --check
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162800 markdown_bytes=56278

$ ./target/debug/port_parity --root . --check
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1026034 markdown_bytes=70569
```

## Test runs

```text
cargo test --offline --test t11_120_dev_row_freeze_census \
  --test t11_121_122_semantics_targets_plan \
  --test t11_131_6a_corpus_sealed_tools \
  --test t11_136_4_ots_snapshots \
  --test t11_136_7_fixture_refresh \
  --test t11_136_14_decision_0036_audit \
  --test t11_118_18_entrypoint_reachability \
  --test t11_120_math_dependency_metrics \
  --test t11_127_construction_boundary
results: 4, 5, 2, 5, 5, 22, 3, 2, 4 tests passed; 0 failed in each suite
```

The complete per-suite outputs, including cap/cgroup lines, are in
`tests_affected_t11_136_cap_cargo.txt`, `tests_worker_cgroup_cap_cargo.txt`,
`tests_trust_guard_cap_cargo.txt`, `tests_sealed_clean_cap_cargo.txt`,
`tests_bridge_fwd_cert_cap_cargo.txt`, plus the initial reserve-pattern logs
`tests_affected_t11_136.txt`, `tests_worker_cgroup.txt`,
`tests_trust_guard.txt`, `tests_sealed_clean.txt`, `tests_bridge_fwd_cert.txt`,
and `cargo_test_t11_131_6a_attempt2.txt`. Cargo commands ran offline with
`CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1`; the final validation reruns used the
preferred `tools/cap_cargo.sh --timeout 900/1200 16G -- cargo ...` wrapper when
`free -g` showed available memory of 51 GiB (>= 48 GiB); the earlier runs used
the sanctioned reserve pattern `tools/cap_rss.sh --timeout ... --policy
reserve 16G -- env -u TEKMERION_CAP_CGROUP_ONLY -u TEKMERION_CAP_CGROUP_REPO
-u TEKMERION_CAP_CGROUP_OWNER_PID ...`. All runs report `rc=0`, no cap fired,
and no `CAP_GUARD_OVERRIDE` was used; `free -g` before the heavy runs is in
`free_g_before_tests.txt` and the wrapper logs.

## Honest limitations and residual items

- Two historical `.ots` anchors still report `target_match=NO`
  (`research/axis-a/sealed-reserve.json.ots`,
  `research/sealed/reserve-populations-v4-eligibility.json.ots`); the stamped
  snapshots and current-target distinction are verified and the anchors were
  not rewritten.
- The attempt-2 fixture is the synthetic reduced fixture (`cfe29b83…`), not
  the anchored full attempt-2 preregistration (`f9855d0b…`), which remains
  unchanged and anchored; the reserve3 builder preserves live inputs for its
  live document and the new pinned-input manifest audits the fixture inputs.
- T11.136.2's development `arm.bignum_tomont_p384` run ended at the recorded
  split-depth blocker; later sealed evidence closes `x86.bignum_tomont_p384`
  (T11.139.40) and rehearses `x86.bignum_tomont_p384_alt` (T11.139.32), and
  no other unreplayed row is claimed.
- `dev_row_freeze_census` truthfully reports `all_rows_reemitted=false` with
  seven hand-guided `never_emitted` rows; no re-emission or coverage claim is
  made for those development-corpus rows.
- No full-suite run was repeated for this audit (T11.136.15 scope); targeted
  affected suites and required light checks are the actual validation.
- Derived port-inventory/acceptance/parity files are regenerated natively after
  the new receipt and measurement files; see the next section.
