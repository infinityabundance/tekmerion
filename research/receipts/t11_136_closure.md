# T11.136 closure — final review intake (all 15 items)

- **Repository and branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
  base HEAD `ebd3a22360f5d8694f31e3bae83ffee69bd02ecb`.
- **Date:** 2026-12-29.
- **Scope:** close all 15 T11.136 items with their receipts and actual command
  outputs, archive the section to `research/todo-archive/T11.136.md`, record
  decision 0055, and confirm the capped offline no-fail-fast Rust suite on the
  final tree. No bound construction source (`tools/bridge*.ml`), release binary,
  freeze manifest, coverage/admission ledger, protected query or sealed outcome
  evidence was modified. No `.py` file was created, edited, renamed or deleted.
- **Measurements:** `research/receipts/t11_136_closure_measurements/`
  (`finalize/` holds the final native-chain and full-suite raw outputs) plus
  the per-item measurement directories listed below.

## Anchors (before finalisation)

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

Confirmed at closure start: `sha256sum research/sealed/frozen.json` returned the
digest above; `target/debug/freeze_sealed_engine --verify` returned
`freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json`;
`target/debug/frozen_artifact verify --manifest research/sealed/frozen.json`
returned `verify: emit ok ...`, `verify: emit_x86 ok ...`,
`verify=ok artifacts=2 store=research/sealed/artifacts`. The finalize run
re-checks the same anchors after all edits (`finalize/anchors_after.txt`).

## Item closure (all 15 items)

| Item | Closure evidence | Key result |
|---|---|---|
| T11.136.1 | `t11_136_1_2_offset_rewrite_quotient_elimination_runs.md`; `t11_136_completion_audit.md`; `t11_136_completion_audit_measurements/` | Generic two-value offset rewrite and quotient/remainder elimination columns in `tools/bridge_fwd_mont.ml`; `bridge_fwd_cert` 17/0; offline branch-33 checks (bounded, not full closure). |
| T11.136.2 | `t11_136_1_2_offset_rewrite_quotient_elimination_runs.md` §4–7; `t11_136_completion_audit.md` | Default bounded refusal dump; `dev_real_p384` checked private witness `P_TOMONT_REAL_P384_CORRECT`; development `tomont_p384` blocker `FWD_SPLIT_LIMIT: refusing to split atom &(bitval carry_s48) beyond 4 split levels`; partial-run totals corrected; later sealed evidence covers x86 rows, arm dev row not replayed. |
| T11.136.3 | `t11_136_3_7_8_11_13_14_governance_fixes.md` §1, §7; `t11_136_governance_measurements/` | residual-directed discovery (DSFB) acronym definition fixed; `receipt_lint .` 0 offenders; `protected_changed=True` explained; historical full-suite total recorded. |
| T11.136.4 | `t11_136_4_6_10_ots_prereg_reachability.md` §1, §7; `t11_136_4_6_10_measurements/`; `research/sealed/ots-snapshots/` | Two OTS mismatches identified; stamped snapshots recovered; `ots_status --check` `OK anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7`; `--verify-snapshots` `snapshots=2 snapshot_anchor_matches=2 current_changed_targets=2 explicitly_distinguished=true`; `t11_136_4_ots_snapshots` 2/0; two historical anchors honestly remain `target_match=NO`. |
| T11.136.5 | `t11_136_5_9_dev_rows_and_cgroup_workers.md` §3; `t11_136_5_harness_gap_census.md`; `research/dev-corpus/mont/hand-guided-rows.json` | 48/55 re-emitted, 7 hand-guided `never_emitted`; `dev_row_freeze_census --check` passes both reports `rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0 all_rows_reemitted=false`; cmul n6/n9 regenerated; exact montmul blockers `montgomery-word-no-nprime-multiply` (n4/n6) and `montgomery-word-limb-count` (n5/n7/n8/n9); no OCaml strategy ported. |
| T11.136.6 | `t11_136_4_6_10_ots_prereg_reachability.md` §2; `t11_136_6_pinned_inputs_audit.md`; `tests/fixtures/t11_131_6a/sealed/attempt2_prereg/pinned-inputs.json` | 33 fixture files pinned; historical expected hash `cfe29b83…`, anchored prereg `f9855d0b…`, `.ots` `de115b07…` unchanged; `t11_131_6a_corpus_sealed_tools` 22/0 (attempt-2 filter 4/0); synthetic reduced fixture limit stated. |
| T11.136.7 | `t11_136_3_7_8_11_13_14_governance_fixes.md` §2; `research/fixture-refresh-manifest.json`; `research/release-checklist.md` §7b | `fixture_refresh --root . --check` `OK entries=12`; non-empty written reason required (fail-closed); `t11_136_7_fixture_refresh` 4/0. |
| T11.136.8 | `t11_136_3_7_8_11_13_14_governance_fixes.md` §3; `t11_136_governance_measurements/` | `library_trust_guard.rs` unchanged around hash move; cause `sealed_clean_capture.rs`; trust-refusal tests 1/0 and 6/0; attempt-2 parity/refusal passes. |
| T11.136.9 | `t11_136_5_9_dev_rows_and_cgroup_workers.md` §1–2, §4; `t11_136_5_9_measurements/` | `src/tools/worker_cgroup.rs` + `tools/sealed_clean_fork_server.ml` cgroup v2 per-child `memory.max`/`memory.swap.max=0`; `requested_memory_mb=1536` gave `memory_max_bytes=1610612736`; `worker_cgroup::tests` 6/0; fail-closed. |
| T11.136.10 | `t11_136_4_6_10_ots_prereg_reachability.md` §3; `research/receipts/t11_118_18-entrypoint-rehearsal.json`; `t11_136_4_6_10_measurements/reachability_audit.json` | 33 total, 1 eligible (`arm.bignum_tomont_p521`), spent `arm.bignum_tomont_p384` excluded; rehearsal `protected_target_probed=false reserve_spend_applied=false answer_written=false`; `t11_118_18_entrypoint_reachability` 4/0. |
| T11.136.11 | `t11_136_3_7_8_11_13_14_governance_fixes.md` §4; `research/axis-a/math-dependency-compression-metrics.{json,md}` | `private_corpus_success` with `outside_private_corpus_success: 0`; `math_dependency_metrics --check` `OK ... L_math=3.530864`; `t11_120_math_dependency_metrics` 2/0. |
| T11.136.12 | `t11_136_12_theory_exploration_real_rows.md`; `t11_136_12_theory_exploration_real_rows_measurements/` | Relabel `generalised_from_constructed_examples`; real-row corpus 17 programs/branch states, 5,162 dump rows, 114 elimination combinations, 5,276 instances; power-of-2^64 finding `emerged=true logged_as_discovered=true` (`discovery-0002-power-of-two-64-weighting`, 20 provenance certificates + 35 file entries, 2,492/5,162 rows, k 0..3, 94 positive-exponent combos, 111 positive 2^64-power coefficient); HOL replay open blocker (`kernel_theorem_claimed=false`); tests 6/0, 3/0, 5/0; sanctioned prereg refresh `2f9b55c7…`→`75c63e9a…`. |
| T11.136.13 | `t11_136_3_7_8_11_13_14_governance_fixes.md` §5; `research/construction-boundary.json` | `construction_boundary: OK primitives=11 frozen=11 discovered_capabilities=1 recorded_violations=2`; both `status=resolved` with tokens absent; `t11_127_construction_boundary` 5/0. |
| T11.136.14 | `t11_136_3_7_8_11_13_14_governance_fixes.md` §6; `research/decision-0036-module-audit.{json,md}`; decision 0036 appendix | `decision_0036_audit --root . --check --git-check` `OK modules=45 wired_production=3 wired_shared=1 prototypes=26 diagnostic=15`; `t11_136_14_decision_0036_audit` 3/0. |
| T11.136.15 | This receipt; `t11_136_closure_measurements/finalize/` | Final capped offline no-fail-fast suite and `free -g` preflight recorded below; anchors, lints, checks and size scan recorded in `finalize/`. |

## Documented closure actions

- `research/todo-archive/T11.136.md` created with all 15 items and an
  `Archive-record:` line per item; the T11.136 section was removed from
  `TODO.md`; the two cross-referencing notes in T11.127.4/T11.127.6 now
  describe the closed T11.136.12 evidence.
- `research/decisions/0055-t11-136-governance-and-theory-evidence.md` records
  the three decision themes (hand-guided census status, pinned attempt-2
  inputs, honest origin labelling and real-row evidence) and the supporting
  governance repairs.
- `README.md` "Current milestone" and `CHANGELOG.md` `[Unreleased]` carry the
  T11.136 entry with receipt/decision links and the final suite figures.
- No bound construction source, release binary, freeze manifest, coverage or
  admission ledger changed.
- `src/tools/doctrine_laws.rs` and `tests/t11_128_doctrine_laws.rs` were
  corrected so a checklist `todo_id` is known when it is active in `TODO.md` or
  archived under `research/todo-archive/` (archiving T11.136 moved the 15
  declared items to the archive and the checker previously required presence in
  `TODO.md` only); the fixture root now copies the archive and a new control
  accepts a valid archived declaration while still refusing an archived entry
  with an undeclared objective and an unknown id. `t11_128_doctrine_laws` passes
  4/0.

## Full suite and preflight

The full no-fail-fast suite at the T11.136.12 checkpoint (after all T11.136
code changes and item .12; stored verbatim in
`research/receipts/t11_136_12_theory_exploration_real_rows_measurements/cargo_test_full_no_fail_fast.out`)
was run under the sanctioned reserve policy (decision 0027) because available
memory was below 48 GiB, with `free -g` recorded before the run in the same
measurement directory (`free_before_full_suite.txt`: total 125, used 90, free
17, available 35 GiB):

```text
$ tools/cap_rss.sh --timeout 3600 --policy reserve 16G -- env -u TEKMERION_CAP_CGROUP_ONLY -u TEKMERION_CAP_CGROUP_REPO -u TEKMERION_CAP_CGROUP_OWNER_PID CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 cargo test --offline -j1 --no-fail-fast
rc=0
targets_with_summary=577 passed=4775 failed=0 ignored=9
test result: FAILED count=0
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p3760377-i12155839.scope rss_cap_bytes=17179869184 rss_cap=16G rc=0 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=9417031680 memory.peak_kb=9196320 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=3760352 rc=0 sampled_group_peak_rss_kb=3095956 max_process_vmhwm_kb=3045076 elapsed_s=1222.217 rlimit_as=disabled
```

The finalize run re-ran the native chain (all 32 commands rc=0, including
ports, `xcii708`/`xcii713`, `memory_ledger` build/validate/check/adjudicate,
and the final coverage/metamorphic/math passes), applied the fixture refresh
(`applied entries=12 updated=0 unchanged=12`; `--check` `OK entries=12`),
rebuilt the debug binaries (`cargo build --offline -j1 --bins`, `BUILD_RC=0`)
and ran the capped offline no-fail-fast suite on the final tree. Rule 7a
applied: `free -g` before the full suite recorded available 46 GiB
(`04_free_before.txt`), at launch reported available 105 GiB
(`04_full_suite.out` header); the wrapper was the sanctioned reserve policy of
decision 0027 (`tools/cap_rss.sh --timeout 3600 --policy reserve 16G -- env -u
TEKMERION_CAP_CGROUP_ONLY -u TEKMERION_CAP_CGROUP_REPO -u
TEKMERION_CAP_CGROUP_OWNER_PID CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 cargo test
--offline -j1 --no-fail-fast`); no cap was overridden or raised. Verbatim final
results (`04_full_suite.out`):

```text
targets_with_summary=577 passed=4775 failed=0 ignored=9
FULL_RC=0
mem_policy: policy=reserve ... available_gib=105.442 ... psi_state=ok ... verdict=allow reason=ok blockers=none
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p165469-i12725818.scope rss_cap_bytes=17179869184 rss_cap=16G rc=0 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=1522397184 memory.peak_kb=1486716 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=165444 rc=0 sampled_group_peak_rss_kb=1425412 max_process_vmhwm_kb=1445708 elapsed_s=1141.952 rlimit_as=disabled
```

Targeted suites (`03_targeted.out`, `03_targeted_cont.out`) all passed 0
failed, including `t11_128_doctrine_laws` 4/0, `t11_131_6a_corpus_sealed_tools`
22/0, `t11_127_theory_exploration` 6/0, `t11_127_progress_search` 3/0,
`t11_127_construction_boundary` 5/0, `t11_120_dev_row_freeze_census` 5/0,
`t11_136_4_ots_snapshots` 2/0, `t11_136_7_fixture_refresh` 4/0 and
`t11_136_14_decision_0036_audit` 3/0. One `tools_emit` attempt was refused by
the PSI gate (`rc=3`, `psi_state=high_full`); after pressure cleared it was
retried and passed 18/0. The native chain and full-suite raw outputs
(`01_anchors.txt`, `02_chain.log`, `03_targeted.out`, `03_targeted_cont.out`,
`04_full_suite.out`, `04_free_before.txt`, `anchors_after.txt`, `checks/`,
`key_digests.txt`, `sha256sums.txt`, `summary.txt`) are in
`research/receipts/t11_136_closure_measurements/finalize/`. Fixtures refreshed
natively: `generation_ed.csv` `5938349f…` (current emitter source identity
`af853637…`), `memory_ledger/*` (`ledger.expected.json` `afab9433…`, `.md`
`cf39d66f…`, `build.stdout` `ee9f527b…`, `validate.stdout` `642f4742…`,
`check.stdout` `fa493020…`, `adjudicate.stdout` `75a8344a…`),
`performance_ambitions_report/*` (`out.json` `fa270a01…`, `out.md`
`eaf8cfa1…`), `lifecycle_perf_receipt/*` (`out.json` `f042b950…`, `out.md`
`08454588…`); manifest `8e49d8d7…` (12 entries, citation preserved).

## Checks

- `receipt_lint .` — 0 offenders; `receipt_lint research/receipts` — 0
  offenders.
- `todo_lint --root .` — OK (`TODO.md=87746` bytes, limit 100000);
  `todo_index --root . --check` — OK (3689 total, 2048 open, 1641 done, 93
  active).
- `schema_conformance --root .` — ok, errors=[], breaking 0, additive 7.
- `fixture_refresh --root . --check` — `OK entries=12`.
- `math_dependency_metrics --root . --check` — `OK ... L_math=3.530864`.
- `coverage_frontier_metamorphic --root . --check` —
  `OK development_identical=True protected_changed=True privacy=True`.
- `t11_127 construction-boundary --root . --check` — `OK primitives=11
  frozen=11 discovered_capabilities=1 recorded_violations=2`.
- `decision_0036_audit --root . --check --git-check` — `OK modules=45
  wired_production=3 wired_shared=1 prototypes=26 diagnostic=15`.
- `t11_128 doctrine-laws --root . --check` — `OK laws=6 capabilities=7
  checklist_entries=19 todo_items=93 grandfathered=93 new_declared=0 problems=0`.
- `ots_status --root . --check` — `OK anchors=23 original_bitcoin=2
  upgraded_bitcoin=14 pending=7 upgraded_files=14` with the two
  `TARGET_MISMATCH` lines as documented.
- `oracle_parity --verify-freeze --root .` —
  `ORACLE_PARITY_FREEZE_OK ... oracles=29 bytes=1687612`.
- `port_inventory`/`port_acceptance`/`port_parity --check` — `files=322
  bytes=9163054 lines=222794`, `rows=322 ported=29 retired=293 pending=0`,
  `rows=322 byte_identical=58`.
- `research_dashboard --check` — `OK accepted=286/898 unsupported=612`;
  `semantic_coverage_metrics --check` — `OK accepted=286
  strict_self_contained=253`; `experiment_xcii708_report --check` —
  `report: OK`; `experiment_xcii713_report --check` — `check=ok`.
- Freeze anchors re-verified after all edits; artifact store unchanged.
- Staged-blob size scan confirms every committable file is below 8,388,608
  bytes and no `.py` file is added.

## Honest limits

- The two historical `.ots` anchors still report `target_match=NO`; the
  stamped snapshots and current-target distinction are verified and the
  anchors were not rewritten.
- The attempt-2 fixture is the synthetic reduced fixture (`cfe29b83…`), not
  the anchored full attempt-2 preregistration (`f9855d0b…`), which is
  unchanged and anchored.
- `dev_row_freeze_census` still reports `all_rows_reemitted=false` with seven
  hand-guided `never_emitted` rows; no re-emission or montmul scaling claim is
  made.
- The real-row corpus is finite (17 documented programs/branch states) and is
  not an unseen population; no cross-program generalisation claim is made.
- The power-of-2^64 weighting finding is an exact structural observation over
  committed real rows; no width-generic induction proof or HOL Light kernel
  theorem is claimed (HOL replay is the recorded open blocker).
- T11.136.2's development `arm.bignum_tomont_p384` row ended at the recorded
  split-depth blocker and is not replayed; later sealed evidence covers
  `x86.bignum_tomont_p384` and rehearses `x86.bignum_tomont_p384_alt`.
- Coverage remains 286/898; the 279-row historical evidence is preserved;
  no protected target or sealed outcome evidence was accessed.
