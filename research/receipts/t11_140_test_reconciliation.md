# T11.140 test reconciliation receipt

Task: reconcile committed Rust tests and live-derived fixtures with the live
tree state after the sanctioned T11.140.1 admission, then run capped validation.
Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (uncommitted tree).
No commits, pushes, network calls, or Python execution were used. No `.py`
file was read, edited, or created. No `.bench/s2n-bignum/*/proofs` path was read.

## Live ledger arithmetic verified from `research/axis-a/coverage.csv`

- Total rows: 898; `official_accepted` = 287; `unsupported` = 611.
- Of the 287 accepted rows, 279 are historical verdict-CSV-era rows and 8 carry
  construction `generated:research/receipts/t11_139_admission_lifecycle.md`
  (verified by counting accepted rows with that construction value):
  `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`,
  `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT`,
  `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT`,
  `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT`,
  `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`,
  `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT`,
  `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`,
  `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`.
- Derived live values: strict self-contained = 254, pending repair = 33,
  strict headline `254 self-contained accepted + 33 pending repair`,
  `L_math = 3.543210`, active TODO items = 78.

## Memory preflight

`free -g` immediately before targeted runs:

```
              total        used        free      shared  buff/cache   available
Mem:             125          45          52           1          27          79
Swap:            125          17         107
```

`free -g` immediately before the final full-suite run:

```
              total        used        free      shared  buff/cache   available
Mem:             125          45          51           1          27          79
Swap:            125          17         107
```

Available memory stayed above the 3 x 16G = 48G preflight threshold for every
capped run.

## Commands and actual results

All heavy commands ran one at a time through `tools/cap_cargo.sh` with the 16G
cap; no `CAP_GUARD_OVERRIDE` was used and no cap was raised.

### Targeted reconciliation validation (final round)

```
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j1 --no-fail-fast \
  --test t11_131_3_measurement_tools \
  --test t11_131_6a_corpus_sealed_tools \
  --test t11_131_6b_mutation_sealed_tools \
  --test t11_131_7d_cache_prediction_snapshot_report_tools \
  --test t11_131_7h_experiments_batch3 \
  --test xcii30_identity
```

Output excerpt:

```
cap.sh: group=3302828 rc=101 sampled_group_peak_rss_kb=404928 max_process_vmhwm_kb=371036 elapsed_s=24.294
t11_131_3_measurement_tools:  13 passed; 0 failed
t11_131_6a_corpus_sealed_tools: 22 passed; 0 failed
t11_131_6b_mutation_sealed_tools: 13 passed; 0 failed
t11_131_7d_cache_prediction_snapshot_report_tools: 9 passed; 1 failed
t11_131_7h_experiments_batch3: 11 passed; 0 failed
xcii30_identity: 2 passed; 0 failed
```

The remaining `t11_131_7d` failure was the `dry_run_coverage_changed` fixture
(no trailing newline in the recorded message). After updating
`tests/fixtures/t11_131_7d/pending_repair/api/dry_run_coverage_changed.txt`:

```
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j1 --no-fail-fast \
  --test t11_131_7d_cache_prediction_snapshot_report_tools
cap.sh: group=3309679 rc=0 sampled_group_peak_rss_kb=59056 max_process_vmhwm_kb=36064 elapsed_s=1.950
test result: ok. 10 passed; 0 failed; 0 ignored
```

### Full suite (final)

```
free -g
tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline -j1 --no-fail-fast \
  > research/receipts/t11_140_publication_validation_measurements/finalize/full_suite.out 2>&1
```

Recorded cap line and summary:

```
cap.sh: group=3310172 rc=101 sampled_group_peak_rss_kb=1426264 max_process_vmhwm_kb=1416172 elapsed_s=1141.135
```

- Log size: 948,620 bytes (below the 8,000,000-byte limit; not trimmed).
- Targets (`test result:` lines): 581.
- Tests: 4,810 total = 4,794 passed, 7 failed, 9 ignored.
- Only four targets failed:
  `tests/axis_a_ledger.rs` (1 failed),
  `tests/readme_release_identity.rs` (2 failed),
  `tests/t11_131_6e_mutation_redteam_reserve.rs` (1 failed),
  `tests/t11_131_8f_python_test_batch.rs` (3 failed).

### Earlier capped runs in this reconciliation task

The earlier targeted runs that drove the live-value updates also passed under
the cap, including:

```
cap.sh: group=3011037 rc=0 elapsed_s=173.927 (group RSS fields recorded in the earlier log)
  (t11_131_2a_reference_api_core 2 passed; t11_120_math_dependency_metrics 12;
   t11_139_semantic_coverage_metrics 135; t11_131_8c 249;
   t11_131_8e 133; t11_131_8g 3)
cap.sh: group=3111431 rc=0 elapsed_s=31.621
  (t11_131_6f_template_provenance_sealed_reports 5 passed)
cap.sh: group=3115700 rc=0 elapsed_s=1.999
  (t11_131_8b_batch rate_confidence_report 6 passed)
cap.sh: group=3036182 rc=0 sampled_group_peak_rss_kb=1539012 max_process_vmhwm_kb=1501340 elapsed_s=579.125
  (native self_containment_replay --write with the original 11 replay tasks)
```

## Light checks (after all edits)

```
target/debug/todo_lint --root .
todo_lint: OK TODO.md=78293 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open

target/debug/t11_128 doctrine-laws --root . --check
doctrine_laws: OK laws=6 capabilities=7 checklist_entries=19 todo_items=78 grandfathered=78 new_declared=0 problems=0

target/debug/fixture_refresh --root . --check
... 12 OK entries ...
fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json

target/debug/receipt_lint .
receipt_lint: 0 offender(s), 1 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion

target/debug/self_containment_status --root . --check
self_containment_status: OK official_accepted=287 self_contained_accepted=254 pending_repair_unbound=33 strict_headline='254 self-contained accepted + 33 pending repair'
```

## Observed live TODO count

`TODO.md` is 78,293 bytes; `t11_128 doctrine-laws --check` reports
`todo_items=78`. T11.140.7 archived 15 superseded historical memory items from
T11.121–T11.126 into `research/todo-archive/`. The floor in
`tests/t11_128_doctrine_laws.rs` is now `>= 78` with an accurate comment: the
current live count still fails the test if any item is lost, and the comment
records the 15-item archive.

## Changed files and reasons

### Test source updates (`tests/**/*.rs`)

- `tests/axis_a_ledger.rs` — live 287 accepted / 8 admitted / 8 official-eval
  receipts / 287 labels / summary 287 / generated 242 / census 286 / structural
  generated 135; README structural headline assertion expects `135 / 898`.
- `tests/evidence_lifecycle.rs` — live 287 accepted, 15 construction records,
  self-containment 254/33, reproducibility `yes=0 no=140 unknown=147`,
  admissible `yes=272 no=15`, observation denominator 254/33 of 287.
- `tests/t11_118_19_production_convergence.rs` — accepted 287.
- `tests/t11_120_8_pending_self_containment_repair.rs` — 287/898, headline 254,
  `not raised toward 287`, strict/clean 254.
- `tests/t11_120_math_dependency_metrics.rs` — `L_math 3.543210`, N 287,
  obligations/primitive `11.038462`, strict 254, percent `28.285078%`; mutation
  test now mutates live 287 to 288 and still checks refusal.
- `tests/t11_124_memory_aware_planner.rs` — accepted_rows 287.
- `tests/t11_124_memory_reduction_ledger.rs` — 287/611/254 and derived
  ppm/644 counts.
- `tests/t11_124_memory_regression_gate.rs` — accepted 287.
- `tests/t11_128_doctrine_laws.rs` — TODO floor `>= 78` with T11.140.7 archive
  comment (observed live count 78).
- `tests/t11_131_2a_reference_api_core.rs` — lattice 611, completeness
  `254/287`, selftest `rows=287 evidence_record_complete=254/287`.
- `tests/t11_131_6e_mutation_redteam_reserve.rs` — sample check
  `rows=48 population=254`.
- `tests/t11_131_8a_batch/measurement_reports.rs` — clean provenance 287/254,
  boundary 11, excluded 10, unresolved 6, added `cmul_p384_alt` exclusion,
  fail-closed 11/11, CLAIMS 254/287.
- `tests/t11_131_8a_batch/sealed_evidence.rs` — accepted/scanned 287,
  self-contained 254.
- `tests/t11_131_8b_batch/rate_confidence_report.rs` — rates `254/287`,
  coverage `287/898`.
- `tests/t11_131_8c_batch/doctrine_progress.rs` — 287/898, 611 unsupported,
  31.96%, strict 254.
- `tests/t11_131_8c_batch/self_containment_status.rs` — official 287,
  self 254, eligible 254, rows 287, headline/claims updates.
- `tests/t11_131_8d_batch/coverage_frontier.rs` — 20 construction-record
  sources, primitive parent obligations 606, level4 construction records 20.
- `tests/t11_131_8e_batch/marginal_cost.rs` — added
  `research/dev-corpus/shared/a.ml` to the `bad_hand_choices_digest_fails_closed`
  fixture so the native tool snapshots the current tree.
- `tests/t11_131_8f_batch/pending_repair_ledger.rs` — 287 and `287/898`.
- `tests/t11_131_8f_batch/sampled_mutation.rs` — population 254, deterministic
  test renamed, sums 254.
- `tests/t11_131_8g_batch/research_dashboard.rs` — `COPY_FILES` 40 → 41,
  including the `x86.bignum_cmul_p384_alt...construction.json` record.
- `tests/t11_131_8g_batch/template_provenance.rs` — unknown-needs-review count
  6, added `cmul_p384_alt` to the expected list.
- `tests/t11_133_1_cli_discovery.rs` — 287/611 and `coverage: 287/898`.
- `tests/t11_133_9_evidence_intelligence.rs` — comment 287/611.
- `tests/t11_139_admission_lifecycle.rs` — audit tasks 287.
- `tests/t11_139_semantic_coverage_metrics.rs` — 287 accepted, 243 generated,
  75 solver-assisted, 15 construction records/emitter/CHECKED, 611
  unsupported, 254 strict/observations, 287 per-routine, stdout 287/254, and
  mutation tests use the live values.
- `tests/xcii218_sealed_targets.rs` — retrospective rows 287.
- `tests/xcii30_identity.rs` — union of sanctioned admission task sets now
  includes `t11_139_official_eval/apply_result.json` (4 rows),
  `t11_139_admission35_measurements/apply_result.json` (3 rows), and the
  current `t11_138_admission_transaction.json` (1 row: the T11.140.1
  `cmul_p384_alt` row), total 8 rows beyond the 279-row historical audit.

### Test fixtures refreshed (native tools where available)

- `tests/fixtures/t11_131_2a/api_coverage_summary.json`,
  `tests/fixtures/t11_131_2a/api_verification_diagnostics.json` — native API
  outputs now 287/254.
- `tests/fixtures/t11_131_2b/{cli/*,api/*,generation_ed.csv,generation_keys.csv,generation_stdout.txt,neg/dims_mutated.csv,neg_expected/policy_mutated.out}`
  — regenerated from native CLI/evidence-dimensions outputs.
- `tests/fixtures/t11_131_3/{coverage_frontier,doctrine_progress,marginal_cost,research_dashboard}/check.stdout`
  — live 287/611/254 values.
- `tests/fixtures/t11_131_3/lifecycle_perf_receipt/{out.json,out.md}` — native
  report with current marginal-cost digest (TODO.md normalized by test).
- `tests/fixtures/t11_131_3/performance_ambitions_report/{out.json,out.md}` —
  native report with current lifecycle-perf-receipt digest.
- `tests/fixtures/t11_131_3/memory_ledger/{ledger.expected.json,ledger.expected.md,build.stdout,check.stdout,check.stderr,adjudicate.stdout,adjudicate.stderr,validate.*,taxonomy.*,gate*.*,adjudicate_gate.*}`
  — native memory ledger now hashes to
  `c7c89ba3dd242390c7f9d5a997e68267a49a22b334ba01bbabe194eedb5a8d24`
  (current lifecycle-perf-receipt sha inside the ledger).
- `tests/fixtures/t11_136_4_6_10_refresh_sources/t11_131_3/memory_ledger/{ledger.expected.json,ledger.expected.md,build.stdout,check.stdout,adjudicate.stdout}`
  and `.../performance_ambitions_report/{out.json,out.md}` — manifest source
  snapshots updated to match refreshed fixtures.
- `tests/fixtures/t11_131_6a/arm_registry_coverage/expected.json` — native
  `arm_registry_coverage --json` output.
- `tests/fixtures/t11_131_6b/self_containment_status/**` — synthetic fixture
  root extended with one self-contained accepted row (`arm.t286.T286_CORRECT`),
  yielding 287 accepted / 254 self-contained / 33 pending in
  `coverage.csv` and `answer-self-containment.json`; status JSON/Markdown and
  summary/write/check stdout fixtures regenerated with the native tool under
  `TEKMERION_REPO_ROOT` pointing at the fixture copy.
- `tests/fixtures/t11_131_6e/sampled_mutation/sample.json` — regenerated
  population 254.
- `tests/fixtures/t11_131_6f/self_containment_replay/expected/real_check.out`,
  `tests/fixtures/t11_131_6f/template_provenance/expected/real_repo_hashes.json`
  — native replay and provenance outputs refreshed.
- `tests/fixtures/t11_131_7d/current_evidence/{default.stdout,missing_task.stdout,out.stdout,expected_audit.json}`
  — native `current_evidence` 287 base rows / 173 events, current audit digest.
- `tests/fixtures/t11_131_7d/lemma_cache/demo.stdout` — native `lemma_cache demo`
  now reports 287 obligations / 299 cached obligations and lemmas.
- `tests/fixtures/t11_131_7d/pending_repair/{prl_default.stdout,check.stdout,check_temp.stdout,write.stdout,drift_missing.*,expected_report.json,expected_report.md}`
  and `.../api/dry_run_coverage_changed.txt` — native pending-repair ledger
  now 287/898, current coverage and mutated-coverage digests.
- `tests/fixtures/t11_131_7h/xcii678_test.json` — `fresh_sha256` updated to the
  current fresh classification digest
  `4d3015c839263f3e1038ca1aada7546018c758cf8779b7cfe6ca5c19dcc619d0`
  (counts unchanged; only the committed `coverage.csv` digest moved).
- `tests/fixtures/t11_131_7h/xcii708_report.json` and its manifest source
  `tests/fixtures/t11_136_7_refresh_sources/xcii708_report.json` — regenerated
  from the committed current native `research/experiments/xcii708/report.{json,md}`
  (66 arith_derive files / 93,498 lines).
- `tests/fixtures/t11_131_7h/xcii713.json` — document and markdown updated from
  the committed current native `research/experiments/xcii713/report.{json,md}`
  (current `relationship_discovery.rs` and `xcii713_carry_bound_canonical.rs`
  source hashes); parse/binding/tamper fields unchanged.
- `tests/fixtures/t11_136_7_refresh_sources/generation_ed.csv` — manifest source
  snapshot refreshed and applied through `fixture_refresh --apply` earlier.

### Native-derived research artifacts refreshed through tools (no hand edits)

Only native tools were used for derived files under `research/axis-a/` and
`research/`:

`template-provenance{,-rows}.{json,md}`, `clean-provenance-status.{json,md}`,
`coverage-lattice.{csv,md}`, `math-dependency-compression-metrics.{json,md}`,
`semantic-coverage-metrics.{json,md}`, `sealed-report.{json,md}`,
`self-containment-replay.{json,md}` and the 11
`self-containment-replay-logs/*.log.gz`, `rate-confidence-intervals.{json,md}`,
`doctrine-progress.{json,md}`, and `research/doctrine-progress.{json,md}`.
`self-containment-admission-status.{json,md}` were re-generated natively during
fixture reproduction and the native `--check` reports OK (287/254/33). No
protected ledger/observation/axis-a file was hand-edited.

Pre-existing uncommitted changes not made by this reconciliation include
`tests/obstruction_relationships.rs`, `tests/xcii713_carry_bound_canonical.rs`,
`tests/t11_140_signed_product_recovery.rs`,
`tests/fixtures/t11_131_7h/cli_refusals.json`,
`tests/fixtures/t11_131_7h/xcii703.json`, and the pre-existing
`research/experiments/xcii708` and `xcii713` report updates.

## Remaining failures deliberately left (7)

1. README-dependent tests (README is outside the allowed write set and still
   carries stale headline values):
   - `tests/axis_a_ledger.rs::accepted_rows_carry_a_derived_construction_and_the_headline_excludes_ports`
     panicked: `README must state the generated structural headline (135 / 898)`.
   - `tests/readme_release_identity.rs::readme_coverage_ledger_matches_summary_and_csv`
     — README x86 accepted 157 vs live 158.
   - `tests/readme_release_identity.rs::readme_ledger_counts_equal_coverage_csv`
     — README Total accepted 286 vs live 287.
   Orchestrator action: update `README.md` (and any coupled docs) to 287/898,
   x86 158, structural 135/898, then rerun the two targets.

2. Committed `research/experiments/xcii772/**` evidence is stale relative to
   the 254-row sampled-mutation population (it still records the 253-row
   sample/results/report from before the T11.140.1 admission):
   - `tests/t11_131_6e_mutation_redteam_reserve.rs::sampled_mutation_run_check_matches_committed_evidence`
     — native `sampled_mutation run --check` reports
     `content differs: research/experiments/xcii772/sample.json; content differs: research/experiments/xcii772/results.json; content differs: research/experiments/xcii772/report.json; content differs: research/experiments/xcii772/report.md`.
   - `tests/t11_131_8f_python_test_batch.rs::sampled_mutation::cli_check_modes_and_tamper_detection`,
     `::generated_sample_bytes_are_reproducible`,
     `::report_json_and_markdown_are_deterministic` — same stale committed
     evidence (`sample.json` content differs; generated sample/report now cover
     the 254 population).
   `research/experiments/xcii772` is outside the allowed write set. Orchestrator
   action: regenerate `research/experiments/xcii772/{sample,results,report}.{json,md}`
   using the native `sampled_mutation` tool (under the 16G cap, one command at a
   time), then rerun the two targets.

No test failure revealed a genuine logic bug beyond stale live-derived values
and the two out-of-scope stale sources above.
