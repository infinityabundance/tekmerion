# XCII.629 — research dashboard and canonical current CLAIMS metrics (T11.105.2 / T11.105.3)

Branch: `staging` (HEAD at dispatch `1751035`).

No commit, push, branch switch, or tag was made. Changes are left in the working tree for the
orchestrator.

## Files changed

- `CHANGELOG.md` — marked the historical “All 150 variants are kernel-checked” claim (and the
  schedule-reordering 50/50 statement) as superseded inline and in an appended note; corrected
  accounting is 123 per-variant checked + 27 unverified transfers, measurement rule and revision
  recorded, receipts `xcii542-verdict-transfer.md` / `xcii533-heldout-seed.md` named. Historical
  text retained.
- `research/CLAIMS.md` — updated current-population claims to the canonical 272-row ledger
  (272/898 accepted, 626 unsupported, 0 failures; ARM 128/463, x86 144/435; provenance
  123/78/71; construction 228 generated / 44 transplanted / 0 unrecorded; solver 203/69;
  current-emission 226 yes / 46 no; evidence dimensions yes 0 / no 45 / unknown 227 for
  `independently_constructed`, `dependency_closed` yes 272/272, completeness 239/272;
  unresolved counts 626). Older 255-row and 256-row measurements are explicitly labelled
  historical/revision-labelled; no historical receipt was edited. A generated current-metrics
  block is inserted at the top between the tool's BEGIN/END markers.
- `tools/research_dashboard.py` (new) — deterministic generator and `--check` freshness/drift
  checker; derives all metrics from canonical files, parses open TODO blockers by intake,
  dependency cross-references, bridge-dependency aggregate and construction-record evidence
  dependencies; records the five independent objectives and the review priority ordering.
- `tools/test_research_dashboard.py` (new) — 8 unittest cases: byte-identical rendering,
  canonical values match the ledger, committed outputs fresh, write twice unchanged on a
  copied tree, and drift detection for dashboard JSON, CLAIMS generated block, CLAIMS current
  prose, and a corrupted canonical ledger.
- `research/DASHBOARD.md` (new) — human-readable generated dashboard.
- `research/dashboard.json` (new) — machine-readable equivalent.
- `research/receipts/xcii629-research-dashboard.md` (new) — this receipt.

Not modified: `TODO.md`, `README.md`, `src/**`, `tests/**` Rust files, existing receipts,
`research/axis-a/**`, `research/sealed/**`, `coverage.csv`, `.bench/s2n-bignum/**`,
`.bench/ml_files/**`. Verified with the scoped `git --no-optional-locks status --short` check
(empty output).

## Resource record

`free -g` before the checks:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          33          51           0          38          91
Swap:            125          36          88
```

No network was used. No proof build or HOL process was run. The Python tests and generator are
small-file operations; the capped Rust test run used `tools/cap.sh --timeout 900 12G --` and
reported `group=1943004 rc=0 sampled_group_peak_rss_kb=132820 max_process_vmhwm_kb=56676`.

## Derived current metrics (observed, not hand-typed in the outputs)

Generator cross-checks made before rendering:

- Coverage ledger (`research/axis-a/coverage-summary.json` + `coverage.csv`): total **898**,
  accepted **272/898 (30.29%)**, unsupported **626**, official_failure **0**, superseded **0**;
  ARM **128/463**, x86 **144/435**. Derived from `coverage.csv` accepted rows: solver
  **203 solver-free / 69 solver-assisted**; provenance **123 structural / 78 ported / 71 mixed**;
  construction **228 generated / 44 transplanted / 0 unrecorded**.
- Admission/emission (`research/axis-a/current-emission.csv` + `evidence-dimensions.csv`):
  **272** census rows, `matches` **226 yes / 46 no**, path `standard` 272, compiler_revision
  `43582332304905c8df657e1dad0d0f744ac334a0`, emitter_sha256 arm
  `159b5db62ee101698cce0a1c01d8b102095d4093e4baa4c1f4791a3ac514aa5d` (128 rows) / x86
  `0eef4a17dc670425325f6971c6a177c5209cb6e2e52e119b376abb67c14430db` (144 rows),
  emitter_source_sha256 `2b9c052faf7b5078ae96785d03fec84bf56f4e0c949dfab738b4a96e89d16290`
  (272 rows).
- Evidence dimensions: **272** records; `historically_accepted` yes 272, `valid_proof` yes 272,
  `dependency_closed` yes 272, `artifact_bound` yes 272, `statement_bound` yes 272, `revoked`
  no 272, `currently_admissible` yes 272; `currently_reproducible` yes 226 / no 46 / unknown 0;
  `independently_constructed` yes 0 / no 45 / unknown 227; `engine_freeze_match` yes 19 /
  no 220 / unknown 33. Evidence-record completeness
  (`research/axis-a/evidence-record-completeness.json`): **239/272** fully complete rows,
  **33** gap rows, **246** gaps across 17 components (classes: permanently-unrecorded 231,
  policy-superseded 15, recoverable-from-stored-bytes 0).
- Exposure/disclosure/reserve (`construction-exposure.json`, `disclosed-development-allowlist.json`,
  `sealed-reserve.json`): collapse ledger **91** targets, **87 development-exposed**,
  **0 candidate-clean**, **4 unknown**, `kernel_checked` **1**, `human_proof_consulted`
  yes 4 / no 0 / unknown 87; disclosure **82 = 69 allow-listed + 13 grammar-blocked**,
  permanent true; reserve **40** tasks, sha256
  `d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8`, digest recomputed over
  sorted task ids succeeds, spent status not recorded.
- TODO blockers (`TODO.md`): **1933** open items total in the file, **112** in review-intake
  sections, **26** current P0/P1 blockers in the last four review intakes
  (T11.102–T11.105). Dependency edges from current open-item cross-references: **25**.
  Bridge dependencies (`bridge-dependencies.json`): **210** task rows, accepted_count **166**,
  refused_count **44**, distinct_kept_names **278**, accepted kept bytes 563981 / phrases 858,
  total bytes 51666338. Construction record dependencies: one record
  (`x86.bignum_madd.BIGNUM_MADD_CORRECT`) with 6 evidence paths, `hand_choices` count 1,
  `independently_constructed=false`, `emitter_reproduces=true`.
- Review priority ordering parsed from `TODO.md` item `T11.105.8`: 1 Montgomery multiplication
  closure (`T11.105.5`); 2 obstruction-directed discovery (`T11.105.4`); 3 complete
  variable-length modular reduction (`T11.102.5`/`T11.102.9`); 4 complete `cmadd` phase
  composition (`T11.104.11`); 5 schedule-independent arithmetic normalisation (`T11.104.7`);
  6 systematic expansion to 898/898 (`T11.104.14`); parallel executable checker
  soundness/refinement (`T11.104.13`); rule: no new diagnostic subsystem before existing
  components compose (`T11.102.14`).

Scope: `research/DASHBOARD.md`, `research/dashboard.json` and the generated block in
`research/CLAIMS.md` are a documentation/summary revision derived from canonical sources; they
record no new research result and leave all historical receipts untouched.

## Commands and verbatim outputs

### Generator write twice (byte-identical)

```
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (29386 bytes), research/dashboard.json (55048 bytes), updated research/CLAIMS.md metrics block; accepted=272/898 unsupported=626
$ sha256sum research/DASHBOARD.md research/dashboard.json research/CLAIMS.md
a4e6fdf29ca9e6f2314d8cba2cffab2a7a119dce5b94e4042f7e2e038541f7f7  research/DASHBOARD.md
fe43a97105bcc2f434ff57dab76a9e19cde8b3bf9acb94ebc8ea24e932b67795  research/dashboard.json
f572fe9ca3aeb97fe8d35ff1a124716297f0888fead406d9f533ea13d394804b  research/CLAIMS.md
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (29386 bytes), research/dashboard.json (55048 bytes), updated research/CLAIMS.md metrics block; accepted=272/898 unsupported=626
$ sha256sum research/DASHBOARD.md research/dashboard.json research/CLAIMS.md
a4e6fdf29ca9e6f2314d8cba2cffab2a7a119dce5b94e4042f7e2e038541f7f7  research/DASHBOARD.md
fe43a97105bcc2f434ff57dab76a9e19cde8b3bf9acb94ebc8ea24e932b67795  research/dashboard.json
f572fe9ca3aeb97fe8d35ff1a124716297f0888fead406d9f533ea13d394804b  research/CLAIMS.md
```

### Freshness check

```
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=272/898, unsupported=626; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0
```

### New tests

```
$ python3 tools/test_research_dashboard.py
........
----------------------------------------------------------------------
Ran 8 tests in 2.527s

OK
```

### Receipt lint

```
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
```

### Existing evidence and ledger tests (capped)

```
$ tools/cap.sh --timeout 900 12G -- cargo test --offline --test evidence_lifecycle --test axis_a_ledger
Finished `test` profile [optimized + debuginfo] target(s) in 0.01s
     Running tests/axis_a_ledger.rs (target/debug/deps/axis_a_ledger-21979277d564ded2)

running 7 tests
test machine_readable_summary_agrees ... ok
test accepted_rows_carry_a_derived_construction_and_the_headline_excludes_ports ... ok
test ledger_has_all_898_functional_correctness_tasks ... ok
test every_accepted_task_carries_a_solver_label ... ok
test accepted_count_matches_the_verdict_csvs ... ok
test verdicts_supersede_failures_and_use_declared_statuses ... ok
test accepted_rows_declare_provenance_from_the_xcii22_audit ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/evidence_lifecycle.rs (target/debug/deps/evidence_lifecycle-af94051c9f8c7ca7)

running 25 tests
test the_committed_bundle_tracks_its_object_file ... ok
test a_general_template_proven_on_another_routine_does_not_add_to_the_count ... ok
test a_forged_zero_with_a_routine_specific_text_is_refused_by_name ... ok
test an_inventory_entry_without_a_source_pointer_is_refused ... ok
test a_fabricated_policy_promotion_is_refused ... ok
test a_synthetic_no_to_yes_promotion_is_refused ... ok
test the_hand_choices_tool_counts_the_routine_specific_closing ... ok
test a_promotion_without_cited_evidence_is_refused ... ok
test a_construction_record_with_bad_evidence_is_refused ... ok
test the_committed_evidence_bundle_passes_check_bundle ... ok
test a_lifecycle_event_with_a_wrong_artifact_digest_is_refused ... ok
test an_illegal_lifecycle_transition_is_refused ... ok
test an_event_whose_artifact_digest_disagrees_with_its_receipt_is_refused ... ok
test the_repeated_lifecycle_ends_superseded ... ok
test the_hand_guided_construction_record_is_valid ... ok
test the_real_event_stream_leaves_bignum_madd_accepted ... ok
test two_artifacts_of_the_same_task_keep_separate_state ... ok
test a_genuine_promotion_with_a_bound_observation_passes ... ok
test the_evidence_bundle_is_attached_and_a_tampered_file_is_refused ... ok
test the_recompute_refuses_a_mismatched_verdict_and_succeeds_on_the_real_pair ... ok
test the_check_bundle_refuses_each_role_binding_defect ... ok
test the_256th_row_keeps_historical_and_strict_assessments ... ok
test regenerated_dimensions_reproduce_the_hand_guided_row ... ok
test a_strict_change_does_not_alter_the_historical_assessment ... ok
test the_schema_refuses_admitted_without_an_admission_record ... ok

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.66s

cap.sh: group=1943004 rc=0 sampled_group_peak_rss_kb=132820 max_process_vmhwm_kb=56676
```

## Working tree status

`git --no-optional-locks status --short` after this receipt was written:

```
 M CHANGELOG.md
 M research/CLAIMS.md
?? research/DASHBOARD.md
?? research/dashboard.json
?? research/receipts/xcii629-research-dashboard.md
?? tools/research_dashboard.py
?? tools/test_research_dashboard.py
```

