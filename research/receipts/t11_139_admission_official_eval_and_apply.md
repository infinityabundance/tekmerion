# T11.139.14 — Orchestrator isolated official evaluator (decision 0043), transactional admission apply, post-apply registry refresh and validation

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `512360a7` at the start of the post-apply work; working-tree changes only at time of writing (committed and published by the orchestrator).
- **Trust boundary / protected state:** no sealed target (`x86.bignum_tomont_p384`) was accessed, probed, decoded or spent; no new held-out evaluation; `x86.bignum_tomont_p384_alt` remained a development routine with original held-out records preserved; no proof-tree read/unlock; no engine/bridge/split-limit/refreeze change; no hand edit of `coverage.csv`/`coverage-summary.json`/ledgers. The only Python execution was the frozen official evaluator by the orchestrator under decision 0043 (`bwrap --unshare-net`, repository read-only, only git-ignored `.bench` writable).
- **Companion receipt and digest binding:** the construction/admission evidence was produced under `research/receipts/t11_139_admission_lifecycle.md` (40,704 bytes, sha256 `d79d2cbb219addff814a66d6bbcabd941c6f005ca317fc5e028344b5b09f36f6`), which four construction/observation/text-provenance records bind. That file is kept byte-identical; this separate receipt carries the post-apply continuation so the bound digest stays valid.
- **Measurements:** `research/receipts/t11_139_admission_lifecycle_measurements/` and `research/receipts/t11_139_official_eval/` (all files < 8,388,608 bytes).

## 1. Orchestrator isolated official evaluator (decision 0043)

After the companion receipt's §1–§9, the orchestrator (not this subagent) ran the frozen official
evaluator for each of the four candidates as an isolated external judge under
`research/decisions/0043-isolated-official-evaluator-python-exception.md`
(sha256 `ff474e8f73b1723897eb0f82e5d8eea5191ff8e38d6d7944bd2e61df16c29c6b`).
No network was available to the evaluator path, the repository was mounted
read-only, and only the git-ignored `.bench` directory was writable. Each
candidate ran one at a time (`linear 1`), in two `bwrap` stages: staging the
answer (`combine-answer-and-setup.py`) and running the answer
(`bash run-answers.sh`). The exact command shape recorded in each receipt is:

```
bwrap --unshare-net --dev-bind / / \
  --ro-bind /mnt/1tb_kingston/Tekmerion /mnt/1tb_kingston/Tekmerion \
  --bind /mnt/1tb_kingston/Tekmerion/.bench /mnt/1tb_kingston/Tekmerion/.bench \
  -- /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 3000 16G -- \
     /usr/bin/python3 combine-answer-and-setup.py <workdir> 1
; bwrap --unshare-net --dev-bind / / \
  --ro-bind /mnt/1tb_kingston/Tekmerion /mnt/1tb_kingston/Tekmerion \
  --bind /mnt/1tb_kingston/Tekmerion/.bench /mnt/1tb_kingston/Tekmerion/.bench \
  -- /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 3000 16G -- \
     bash run-answers.sh <eval_dir> 1
```

Each receipt records `environment.network_isolation = "bwrap --unshare-net
(verified by rc=0)"`, `environment.repository_mount = "bwrap --ro-bind on
/mnt/1tb_kingston/Tekmerion; only git-ignored .bench bind-mounted writable"`,
`isolated=true`, `network=false`, `writes_to_repository=false`. The five
pinned evaluator `.py` digests and the `problems.json` digest are identical in
all four receipts (`assess_answer.py` `3f179149…`, `combine-answer-and-setup.py`
`b0896376…`, `collect-problems.py` `85c17fbe…`, `collect-verdicts.py`
`3dfe47bc…`, `answer_csv_format.py` `de2278b0…`, `problems.json`
`74f31444…`). The four decision-0043 receipts are:

```
research/receipts/t11_139_official_eval/arm__bignum_montsqr_p256_alt__BIGNUM_AMONTSQR_P256_ALT_CORRECT.json
research/receipts/t11_139_official_eval/x86__bignum_montsqr_p256_alt__BIGNUM_AMONTSQR_P256_ALT_CORRECT.json
research/receipts/t11_139_official_eval/x86__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT.json
research/receipts/t11_139_official_eval/x86__bignum_tomont_p384_alt__BIGNUM_TOMONT_P384_ALT_CORRECT.json
```

Their judge files (content `OK`, each sha256
`565339bc4d33d72817b583024112eb7f5cdf3e5eef0252d6ec1b9c9a94e12bb3`) and
verbatim `PROFILE` lines are:

```
OK  research/receipts/t11_139_official_eval/evidence/arm__bignum_montsqr_p256_alt__BIGNUM_AMONTSQR_P256_ALT_CORRECT/judge.txt
PROFILE arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT 3.583 OK

OK  research/receipts/t11_139_official_eval/evidence/x86__bignum_montsqr_p256_alt__BIGNUM_AMONTSQR_P256_ALT_CORRECT/judge.txt
PROFILE x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT 5.022 OK

OK  research/receipts/t11_139_official_eval/evidence/x86__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT/judge.txt
PROFILE x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT 11.999 OK

OK  research/receipts/t11_139_official_eval/evidence/x86__bignum_tomont_p384_alt__BIGNUM_TOMONT_P384_ALT_CORRECT/judge.txt
PROFILE x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT 62.675 OK
```

The evidence copies are under
`research/receipts/t11_139_official_eval/evidence/<slug>/` (`judge.txt`,
`combine_bwrap.std{out,err}`, `run_bwrap.std{out,err}`, `run.outlog`). Run
cap lines are, per candidate in the order above:

```
cap.sh: group=2384299 rc=0 sampled_group_peak_rss_kb=699320 max_process_vmhwm_kb=669120 elapsed_s=39.992
cap.sh: group=2385975 rc=0 sampled_group_peak_rss_kb=796912 max_process_vmhwm_kb=746348 elapsed_s=64.389
cap.sh: group=2388604 rc=0 sampled_group_peak_rss_kb=1343704 max_process_vmhwm_kb=1296860 elapsed_s=93.660
cap.sh: group=2392275 rc=0 sampled_group_peak_rss_kb=1431260 max_process_vmhwm_kb=1300224 elapsed_s=146.563
```

Each run also records `cap.sh: preflight memory available_gb=85
requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3
verdict=allow override=0`. The orchestrator notes that an earlier non-`bwrap`
first run of candidate 1 also judged `OK`; the cited receipts are the four
`bwrap --unshare-net` runs above (including the candidate-1 receipt with
eval dir `eval-20261226_221316`). The evaluator path uses no network.

## 2. Check-with-receipts and transactional `--apply` (orchestrator)

Two orchestrator result files were copied unchanged into the committed receipt
directory (both < 8 MiB):

```
research/receipts/t11_139_official_eval/apply_result.json
  bytes=56586 sha256=798b8e80e4b1f878615429d0ae6430daa306bb7ad310f462a2f04f81829d645c
research/receipts/t11_139_official_eval/check_with_receipts_result.json
  bytes=56335 sha256=f5eca7b275b3964d6eae217c6d2264459e613aa9aaa23e21b864268448a7a031
```

Both hashes were measured with `sha256sum` (see §6).

The check-with-receipts result (`check_with_receipts_result.json`) records
`would_admit=4`, `admitted=0`, `applied=false`, `cap="16G"`, all four candidates
passing every check; the earlier check-only run output (`.bench` then) reported
`admit_candidates: REFUSED 4 of 4 candidates` only on
`existing-admission:official-evaluator-ok-verdict-missing` (saved as
`check_final.out` before the receipts existed). Orchestrator verbatim cap
lines:

```
# check with receipts (transcript line in brief)
cap.sh: group=2398781 rc=0 sampled_group_peak_rss_kb=874684 max_process_vmhwm_kb=717016 elapsed_s=758.752

# apply
=== admitted 4
  admit arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT
  admit x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT
  admit x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT
  admit x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT
coverage_before_sha256 200b4406db2d49e3f2032bef86bada4a839452e113bdc538395b1e7bfcda8dd4
coverage_after_sha256 0fa5aa538cd00569a013d9e9ae5227e9633257baba668e49d2c23c9130f783ea
transaction research/receipts/t11_138_admission_transaction.json
cap.sh: group=2551878 rc=0 sampled_group_peak_rss_kb=856576 max_process_vmhwm_kb=717276 elapsed_s=783.345
```

(Those lines are the orchestrator-recorded stdout from the apply run in the
brief; the machine-readable transaction is
`research/receipts/t11_138_admission_transaction.json`, untracked working-tree
file, schema `tekmerion.sanctioned-admission-transaction/v1`, `applied=true`,
`coverage_before_sha256` `200b4406…`, `coverage_after_sha256` `0fa5aa53…`,
`audit_sha256` `1e0edb76…`, `replay_sha256` `9d80519c…`,
`current_emission_sha256` `0de8a1f1…`, `evidence_dimensions_rows=4`,
`evidence_keys_rows=4`, `staged_artifact_rows=2`, `staged_expected_rows=2`.)
The apply admitted four rows, **279 → 283** of 898 accepted; strict
self-containment is **250 accepted + 33 pending repair**; clean-provenance
included **1** separately (rule unchanged). `research/axis-a/coverage.csv` sha256
is `0fa5aa538cd00569a013d9e9ae5227e9633257baba668e49d2c23c9130f783ea`;
`research/axis-a/coverage-summary.json` sha256 is
`5cbaa4d74ee4e2dbe5e14612169d395cbd0662bcd881692efb8a343a7387a9e4`. No file
was hand-edited by this subagent; the orchestrator's transaction performed the
admission through the sanctioned tool.

## 3. Post-apply derived registry refresh (native tools only)

`answer_self_containment --root . --write` produced accepted=283,
self_contained=250, unbound_rows=33; `--check` verbatim:

```
$ target/debug/answer_self_containment --root . --check
answer_self_containment: OK accepted=283 self_contained=250 unbound_rows=33 distinct_unbound=12
```

`template_provenance --root . --write` (idempotent rerun, `records updated=0`)
verbatim:

```
template_provenance: regenerated research/axis-a/construction-records/hand-choices.csv; records updated=0
template_provenance: wrote research/axis-a/template-provenance.json (204866 bytes), research/axis-a/template-provenance.md (114064 bytes), research/axis-a/template-provenance-rows.json (877230 bytes), research/axis-a/template-provenance-rows.md (164894 bytes); templates=81 consulted=44 pre_lock_unknown=31 unknown_needs_review=0 rows=283 rows_matched=110 rows_classified=171 rows_unresolved=2
```

`--check` verbatim (expected fail-closed census drift; recorded source
identities are stale relative to the current tree, so the census is left
unrefreshed per instruction):

```
$ target/debug/template_provenance --root . --check
template_provenance: CENSUS ERROR current-emission.csv emitter_source_sha256 is stale: recorded=['4d2c222ec15978a3853ec5ca5024bbcd18b08039174b6e293364444629ac68e1', '877fc9b869d2150c9ac3c7345fe33a4891e90617997dfff2bf52003e052a7dde'] current=71ac63a845a0723461ba4cd080ec4c6caa9a139d34527b8f41d3cec70c31884b
```

The two unresolved rows are the new construction routes
`x86.bignum_tomont_p256` and `x86.bignum_tomont_p384_alt` (construction
receipt `research/receipts/t11_139_admission_lifecycle.md` has no deterministic
template route mapping). `template_provenance --write` therefore removes any
`template_provenance` tag from unresolved-row construction records (schema
requires at least one template tag when present) and refreshes the stale
`hand-choices.csv` digest; `--check` requires the tag for resolved rows and
refuses a tag on an unresolved row. This is a schema-consistent native
regeneration, not a hand edit; the generated files were not hand-edited.

`self_containment_status` fail-closed expected snapshots were updated in
`src/tools/self_containment_status.rs` from `EXPECTED_ACCEPTED_ROWS=279`,
`EXPECTED_SELF_CONTAINED=246` (pending repair unchanged at 33) to 283 and 250,
and the live wording `remains 279/898` to `remains 283/898`; the checks remain
fail-closed. Binary rebuilt under cap; `--write` then `--check` verbatim:

```
$ target/debug/self_containment_status --root . --check
self_containment_status: OK official_accepted=283 self_contained_accepted=250 pending_repair_unbound=33 strict_headline='250 self-contained accepted + 33 pending repair'
```

`clean_provenance_status --root .` and `--check` verbatim (the tool no longer
refuses; live scope/headline wording is dynamic from counts):

```
$ target/debug/clean_provenance_status --root .
clean_provenance_status: official_accepted=283 strict_self_contained=250 included=1 post_lock_rows=3 excluded=2 headline='1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)'

$ target/debug/clean_provenance_status --root . --check
clean_provenance_status: OK official_accepted=283 strict_self_contained=250 included=1 post_lock_rows=3 excluded=2 headline='1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)'
```

Honest separation: **strict** self-contained accepted is **250** (of 283) with
**33** pending-repair rows; **clean-provenance** included is **1** separately
(post-lock boundary 3, excluded 2, unmatched classified 171, unresolved 2); none
of these are conflated with the 283/898 official ledger.

`current_evidence --check` verbatim:

```
$ target/debug/current_evidence --check
BASE_ROWS 283
EVENTS_APPLIED 169
REJECTIONS 0
ACCEPTED_TASKS 283
RESOLVED_IDENTITIES 283
MISSING 0
```

Other native derived checks (all green):

```
$ target/debug/math_dependency_metrics --root . --check
math_dependency_metrics: OK json=research/axis-a/math-dependency-compression-metrics.json md=research/axis-a/math-dependency-compression-metrics.md L_math=3.493827

$ target/debug/pending_repair_ledger --root . --check
pending_repair_ledger: OK pending_repair_rows=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 official_coverage=283/898 dry_run_unchanged=true

$ target/debug/self_containment_repair --root . --check
self_containment_repair: pending=33 needs_emitter_change_and_refreeze=33 repairable=0 repaired=0 pending_after=33 strict_headline="250 self-contained accepted + 33 pending repair" headline_updated=false
self_containment_repair: OK plan drift=false

$ target/debug/research_dashboard --root . --check
research_dashboard: OK (accepted=283/898, unsupported=615; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ target/debug/doctrine_progress --root . --check
doctrine_progress: OK accepted=283/898 unsupported=615 strict_self_contained=250 pending_repair=33 clean_provenance=1 best_completed_raw_ratio=1.211876x ladder_any_met=False

$ target/debug/rate_confidence_report --check
rate_confidence_report: check=ok rates=28 not_converted=9 json=research/axis-a/rate-confidence-intervals.json md=research/axis-a/rate-confidence-intervals.md

$ target/debug/coverage_frontier --root . --check
coverage_frontier: OK (total=898 accepted=283 unsupported=615 classified=615 capabilities=9)

$ target/debug/coverage_frontier_metamorphic --root . --check
coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True
```

Handoff values recorded for the earlier refresh of the remaining registries:
`dependency_closure --audit --out …` → rows 283, evidence_record_complete
250/283, gaps 246, gap_rows 33 (permanently-unrecorded 231,
policy-superseded 15, recoverable 0); `coverage_lattice --coverage
research/axis-a/coverage.csv --out-csv … --out-md … --expect-unsupported 615
--print-summary` → rc 0, LATTICE_ROWS 615; `research_dashboard --root .` wrote
`research/DASHBOARD.md`, `research/dashboard.json`, generated block of
`research/CLAIMS.md`; `doctrine_progress --root .` wrote
`research/doctrine-progress.{json,md}`; `pending_repair_ledger --write` and
`self_containment_repair --write` refreshed their plan/ledger outputs;
`math_dependency_metrics --write` refreshed its outputs; `rate_confidence_report
--write` refreshed its 28 rates (with `self_containment_replay_overall` still
246/279, the report not refreshed, reported honestly); `sealed_report` and
`performance_ambitions_report` were regenerated with their native tools after
the ledger/TODO updates (`sealed_report: generated_from=c73f2339…`; performance
ambitions `check=ok`); `coverage_frontier` and `coverage_frontier_metamorphic`
were regenerated after the final TODO/ledger state; `marginal-cost.json/md` was
restored to HEAD because its tool snapshots git HEAD (279 rows) and its drift
predates this work (see §4). Candidate `x86.bignum_tomont_p384_alt` was treated
as a development routine with its original held-out records preserved; no new
held-out evaluation, no sealed query/answer access, no engine/bridge/split-limit
or refreeze change.

## 4. Changed live assertions, fixtures, reports and source (reason per file)

Source changes from the prior subagent (kept, all native Rust; no hand edit of
coverage/ledger/sealed): `src/tools/admission_lifecycle.rs` (new),
`src/tools/admit_candidates.rs`, `src/tools/mod.rs`; live counts/wording made
dynamic or corrected in `src/tools/self_containment_status.rs` (expected
snapshots 279/246 → 283/250 and wording), `src/tools/clean_provenance_status.rs`,
`src/tools/template_provenance.rs` (unresolved rows + `hand-choices.csv`),
`src/tools/math_dependency_metrics.rs`, `src/tools/memory_aware_planner.rs`,
`src/tools/memory_reduction_ledger.rs`, `src/tools/memory_regression_gate.rs`,
`src/tools/sampled_mutation.rs`, `src/tools/coverage.rs`,
`src/tools/dependency_closure.rs`, `src/tools/cli_discovery.rs`,
`src/tools/cli_support.rs`, `src/bin/tekmerion.rs`,
`src/tools/self_containment_repair.rs`, `src/tools/pending_repair_ledger.rs`,
`src/tools/doctrine_progress.rs`, `src/tools/research_dashboard.rs` (mixed
emitters per arch instead of refusing mixed historical/current emitters),
`src/tools/rate_confidence_report.rs`; and by this subagent:
`src/tools/priority_order_ledger.rs` (blocker wording `619 tasks remain
unsupported` → `615`). No gate was weakened; the historical 279-row re-emission
invariant and frozen records were not touched.

Test/fixture changes encoding the current ledger (reasons):

- `tests/axis_a_ledger.rs` — accepted 283 and the four decision-0042/0043
  admission rows verified against the isolated evaluator receipts; historical
  XCII.22 population retained at 278 (excludes sealed 256th and the 4 new rows);
  construction/solver counts updated; historical 279-row regression gate kept.
- `tests/evidence_lifecycle.rs` — construction records 11/0, independent
  construction 0/55/228, committed `currently_reproducible` 0/46/237,
  `currently_admissible` 272/11/0, observation denominator 250 admitted / 33
  refused of 283.
- `tests/t11_118_19_production_convergence.rs` — accepted 283.
- `tests/t11_120_8_pending_self_containment_repair.rs` — 283/898, 250+33
  headline, strict 250, clean 250, wording 283.
- `tests/t11_120_math_dependency_metrics.rs` — L_math 3.493827, N 283/81/71,
  10.884615, strict 250, 27.839644%, mutation target 283→284.
- `tests/t11_124_memory_aware_planner.rs`, `t11_124_memory_reduction_ledger.rs`,
  `t11_124_memory_regression_gate.rs` — 283/250/33/12 and ppm/remaining counts;
  key renamed `in_self_contained` and 250 unavailable/list entries.
- `tests/t11_139_admission_lifecycle.rs` — tasks.len() 283.
- `tests/t11_133_1_cli_discovery.rs` — 283/615 and `coverage: 283/898`.
- `tests/xcii218_sealed_targets.rs` — accepted 283 message.
- `tests/t11_131_2a_reference_api_core.rs` — 615 expects/strings and
  250/283 completeness/self-test; fixtures
  `tests/fixtures/t11_131_2a/{api_coverage_summary,api_verification_diagnostics}.json`
  regenerated natively by `target/debug/tekmerion_api --repo . <op>`.
- `tests/t11_131_6e_mutation_redteam_reserve.rs` and fixture
  `tests/fixtures/t11_131_6e/sampled_mutation/sample.json` — population 250,
  rows 48/36 strata; `research/experiments/xcii772/*` regenerated by
  `sampled_mutation sample` and `sampled_mutation run` (481/500 instruction,
  96/96 statement).
- `tests/t11_131_8a_batch/measurement_reports.rs` and `sealed_evidence.rs` —
  283 accepted/scanned, 250 self-contained, unresolved clean-provenance rows 2,
  claims headline 250/283.
- `tests/t11_131_8b_batch/rate_confidence_report.rs` — 250/283 values, replay
  still 246/279 (report not refreshed).
- `tests/t11_131_8c_batch/doctrine_progress.rs` and
  `self_containment_status.rs` — 283/615/31.51, 250 accepted, 283/898,
  pending 33, headline 250+33.
- `tests/t11_131_8d_batch/coverage_frontier.rs` — 283-derived 615/610 counts
  and 16 construction-record sources/records (live invariants, not weakened).
- `tests/t11_131_8f_batch/pending_repair_ledger.rs` and
  `sampled_mutation.rs` — 283/898, 250 population, regenerated xcii772
  evidence (481/500 killed, 19 survived, 15/26 refusal classes).
- `tests/t11_131_8g_batch/research_dashboard.rs` — COPY_FILES 32→36 adding the
  4 new construction records; `template_provenance.rs` — unresolved rows
  allowed to omit tags, needs_review == the 2 tomont tasks, lock_relation
  unknown for unknown timestamp.
- Fixtures refreshed: `tests/fixtures/t11_131_3/{doctrine_progress,research_dashboard,coverage_frontier}/check.stdout`
  (live check output), `tests/fixtures/t11_131_6f/template_provenance/expected/real_repo_hashes.json`
  (new committed template-provenance outputs).
- Generated derived outputs regenerated natively (not hand-edited):
  `research/axis-a/{answer-self-containment,self-containment-admission-status,clean-provenance-status,evidence-record-completeness,template-provenance,template-provenance-rows,math-dependency-compression-metrics,rate-confidence-intervals,coverage-lattice,coverage-frontier,coverage-frontier-metamorphic,capability-dependency-graph,capability-portfolio,sealed-report,performance-ambitions,construction-records/hand-choices,construction-records/*construction.json}.*`,
  `research/axis-a/{coverage-summary.json,current-emission.csv,evidence-dimensions.csv,evidence-keys.csv,expected-statements.csv,artifact-bindings.csv}`, `research/DASHBOARD.md`,
  `research/dashboard.json`, `research/doctrine-progress.{json,md}`,
  `research/CLAIMS.md` (generated block by tool; prose edited to match),
  `research/todo-index.{json,md}`, and the 4 new observation/construction/
  text-provenance records; `research/receipts/{xcii25-dependency-closed-replay,xcii329-accepted-identity-audit}.json`
  updated by the orchestrator's apply/replay path.
- Docs: `README.md` current milestone (283/898, isolated decision-0043 evaluator
  OK, strict 250/33, clean 1), `research/CLAIMS.md` prose, `research/DOCTRINE.md`,
  `CHANGELOG.md`, `TODO.md` T11.139.14 progress; `research/todo-index.*`
  regenerated by `todo_index --root .`.

Historical fixtures deliberately **not** refreshed (pre-existing/unrelated to the
current ledger; reported honestly):
`tests/fixtures/t11_131_2a/failure_store_verify.txt` (records `src/tools/emit.rs`
sha `e331b1d8…`; committed HEAD has `056fb452…`),
`tests/t11_131_8a_batch` xcii708/xcii713 committed experiment reports (record
`relationship_discovery.rs` sha `8aa0a35…`; HEAD has `ab4968f…`),
`research/axis-a/self-containment-replay.{json,md}` and its fixture (the
refreshed report is not re-emitted; `--check` reports `DRIFT: coverage_sha256,
row-set`), `tests/t11_131_6f` replay parity (same), `tests/t11_131_8b_batch`
xcii771 emission identity fixture (`70bb1497…` vs frozen release `d703b3b4…`),
`tests/t11_131_6e` mutation_harness fast-statement JSON parity fixture,
`tests/t11_131_2a`/`t11_131_8f` `sealed_perf_gate` sensitivity failure,
`tests/t11_131_8g` `sparse_linear_cert::rust_unit_tests_pass` (expects 8
binary unit tests, current binary has 13), `t11_131_8d` bridge_fwd_cert
source assertion (`INT_ARITH_TAC` after `END FWD_CERT_STANDALONE` exists at
HEAD), `t11_131_3` `lifecycle_perf_receipt_parity` (committed capture records
`tools/sparse_linear_cert.rs` sha `d9cb892b…`; HEAD has `ba6cd136…`), and
`t11_131_3` `marginal_cost_parity` (committed report snapshots earlier git HEAD
since 2026-12-22; tool reads git HEAD, not the working ledger; regenerating it
would be unrelated churn, so it was restored to HEAD).

## 5. Tests run under caps (verbatim `test result:` lines)

All heavy runs used `tools/cap_cargo.sh --timeout 1800 16G -- cargo test
--offline --test …`, one at a time, after `free -g` (available 83–89 GiB CPU,
well above the 48 GiB 3× preflight for 16G; `free_before` files saved as
`post_apply_free_before_*.txt`). Representative cap lines: first test-profile
build peak `sampled_group_peak_rss_kb=8875708 max_process_vmhwm_kb=8857100
elapsed_s=360.894`; full build `post_apply_build_all.out`
`group=3084167 rc=0 sampled_group_peak_rss_kb=6315444
max_process_vmhwm_kb=6536976 elapsed_s=118.343`. Results (files under
`research/receipts/t11_139_admission_lifecycle_measurements/`):

```
post_apply_test_axis_a_ledger.out: test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_evidence_lifecycle.out: test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_118_19_production_convergence.out: test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_120_8_pending_self_containment_repair.out: test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_120_math_dependency_metrics.out: test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_124_memory_aware_planner.out: test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_124_memory_reduction_ledger.out: test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_124_memory_regression_gate.out: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_139_admission_lifecycle.out: test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_133_1_cli_discovery.out: test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_xcii218_sealed_targets.out: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_7b_report_benchmark_tools.out: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_121_122_semantics_targets_plan.out: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_6f_template_provenance_filter.out: test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out
post_apply_test_t11_131_8c_python_test_batch_rerun.out: test result: ok. 135 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_8g_research_dashboard2.out: test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 119 filtered out
post_apply_test_t11_131_8g_template_provenance_filter.out: test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 125 filtered out
```

Suites with remaining pre-existing failures (all failures listed in §4):

```
post_apply_test_t11_131_8a_python_test_batch.out: test result: FAILED. 102 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_8b_python_test_batch.out: test result: FAILED. 84 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_6e_mutation_redteam_reserve.out: test result: FAILED. 6 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_6f_template_provenance_sealed_reports.out: test result: FAILED. 4 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_8f_python_test_batch.out: test result: FAILED. 235 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_8g_python_test_batch_rerun.out: test result: FAILED. 131 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_2a_reference_api_core_rerun.out: test result: FAILED. 11 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_3_measurement_tools_rerun.out: test result: FAILED. 11 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out
post_apply_test_t11_131_8d_python_test_batch_rerun2.out: test result: FAILED. 194 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
```

Post-append re-run (after the post-apply narrative was appended to the companion receipt; now split into this file):
`post_apply_test_post_receipt_core.out` has `axis_a_ledger` 7 passed and
`evidence_lifecycle` 25 passed / 1 failed
(`regenerated_dimensions_reproduce_the_hand_guided_row` — four new construction
records report `evidence[3]-sha256-mismatch:research/receipts/t11_139_admission_lifecycle.md`
because the receipt digest changed on append; see §6);
`post_apply_test_post_receipt_t11_139.out` has `test result: ok. 8 passed; 0
failed; 0 ignored; 0 measured; 0 filtered out`. No inline `#[cfg(test)]` unit
tests exist in `self_containment_status.rs` or
`clean_provenance_status.rs`; their behavior is covered by the 8c batch tests
above (135 passed) and the 8a clean-provenance tests. The first 8d failure log
(23,484,399 bytes, containing two full JSON diffs) was deleted as over the
8 MiB evidence-blob limit; the small final rerun2 log is retained. One parallel
invocation of the 8g filter was refused by the one-heavy-session lock
(`cap.sh: heavy-session lock busy`); it was rerun sequentially and no second
run overlapped.

## 6. Blob sizes, resources, disclosures and receipt-digest resolution

Blob check over `git ls-files -m -o --exclude-standard -- research` (after
deleting the oversized scratch log): no file created or modified by this work
is ≥ 8,388,608 bytes. Largest relevant blobs: `research/axis-a/coverage-frontier.json`
2,661,041; `research/todo-index.json` 2,163,638; `research/experiments/xcii772/results.json`
1,510,713; `research/todo-index.md` 1,297,299; `post_apply_test_t11_131_8g_python_test_batch.out`
1,292,672; `post_apply_test_t11_131_3_measurement_tools*.out` 1,189,790/1,189,291;
`research/axis-a/template-provenance-rows.json` 877,230; observation `sealed.ml`
834,402/833,854; `answer_*.fed` 822,139/821,641; all `< 8,388,608`. The only
file over the limit under `research/` is the pre-existing untracked
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`
(23,464,815 bytes), which must never be added. `apply_result.json` and
`check_with_receipts_result.json` are 56,586 and 56,335 bytes. `find … -size
+8388608c` over both receipt directories prints nothing.

Resources: `free -g` before runs showed total 125, available 83–89 GiB CPU
GiB (e.g. before 8a: total 125, used 41, free 82, buff/cache 2, available 83;
before build: total 125, used 37, free 83, buff/cache 5, available 87); final
`free -g`: total 125, used 38, free 79, shared 0, buff/cache 7, available 86;
swap total 125, used 81, free 43. Final disk `df -h .`: 1.3T total, 1.3T used,
8.3G available (100%), above the 3 GiB floor; no scratch under `.bench` was
deleted beyond the subagent's own measurement workdirs (`.bench/t11_139_admission/`
preserved). All builds/tests ran under `tools/cap_cargo.sh` or `tools/cap.sh`,
one at a time; caps peaked at ~8.9 GB RSS for the test-profile build.

Disclosures: the Python-rule violation disclosed in the companion receipt's §1 remains recorded and
is not re-used; this subagent ran **no** Python script/probe/measurement and
edited no `.py` file. The only Python execution in this admission lifecycle was
the orchestrator's frozen official evaluator under decision 0043, isolated with
`bwrap --unshare-net`, repository read-only, only `.bench` writable; its command
and digests are recorded in §1 and the four JSON receipts. No new held-out or
sealed access, no proof-tree read/unlock, no protected target probe/spend, no
engine/bridge/split-limit/refreeze change, no hand edit of `coverage.csv`,
`coverage-summary.json`, ledgers, `research/sealed/**`, or
`research/axis-a/proof-consultations.jsonl`.

Receipt-digest binding and resolution: the construction/admission evidence was
produced under `research/receipts/t11_139_admission_lifecycle.md`, which is
40,704 bytes with sha256
`d79d2cbb219addff814a66d6bbcabd941c6f005ca317fc5e028344b5b09f36f6`; the four
observations/admission, construction, and text-provenance records bind that
digest (the `--apply` check bound the then-final receipt; the placeholder
`b1ef23a7…` was only the earlier 207-byte draft noted in the companion
receipt). Appending the post-apply narrative to that same file changed its
digest and made the native construction-record validator report
`evidence[3]-sha256-mismatch` for the four new records (`evidence_lifecycle`
25 passed / 1 failed after append versus 26/26 before,
`post_apply_test_post_receipt_evidence_lifecycle.out`). Resolution: the
companion receipt was restored byte-identically to its bound 40,704-byte
content (verified `sha256sum` = `d79d2cbb219addff814a66d6bbcabd941c6f005ca317fc5e028344b5b09f36f6`)
and the post-apply sections were moved into this separate receipt; no
construction/observation record was re-bound or hand-edited and `--apply` was
not re-run. After the split, re-running the native validator
(`tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline --test evidence_lifecycle`,
`post_apply_test_evidence_lifecycle_after_split.out`, `rc=0`) returns:

```
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.08s
cap.sh: group=3193831 rc=0 sampled_group_peak_rss_kb=66652 max_process_vmhwm_kb=36224 elapsed_s=1.132
```

and `receipt_lint` (0 offenders), `todo_lint` (OK, 97,933 bytes after archiving T11.139.2/T11.139.14),
`todo_index --check` (OK), `current_evidence --check` (BASE_ROWS 283 … MISSING 0),
`clean_provenance_status --root .` (official_accepted=283 strict_self_contained=250
included=1 post_lock_rows=3 excluded=2), `self_containment_status --root . --check`
(OK 283/250/33), `answer_self_containment --root . --check` (OK 283/250/33),
and (`post_apply_test_axis_a_and_admission_after_split.out`, `rc=0`)
`axis_a_ledger` `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`
and `t11_139_admission_lifecycle` `test result: ok. 8 passed; 0 failed; 0 ignored;
0 measured; 0 filtered out` all pass on the split tree. Git and publishing are
handled by the orchestrator.
