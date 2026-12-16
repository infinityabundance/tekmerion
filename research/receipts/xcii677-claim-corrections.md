# XCII.677 — current held-out claim corrections (T11.109.6)

- **Task:** T11.109.6 — correct current-state wording in `README.md`, `CHANGELOG.md`, and current prose in `research/CLAIMS.md` for the fresh cmadd and x86 madd held-out results.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `97f3699`.
- **Scope:** documentation wording only. Historical receipts remain unedited; no canonical coverage/evidence ledger cell was hand-edited; nothing was committed, pushed, tagged, or switched.

## 0. Facts checked against committed manifests and receipts

- **cmadd fresh held-out evidence is schedule reordering only.**
  - XCII.664: 12 distinct schedule-reordering objects, **11/12** checked before the XCII.665 moved-load fix; the exhaustive register-permutation (5) and substitution (1) controls reproduced XCII.655 objects and were skipped/counted as duplicates.
  - XCII.665 fixed the failing `schedule_reordering/001` object; XCII.666 ran fresh seed 6662: 20 distinct schedule-reordering objects, **20/20** emitted and **20/20** kernel-checked.
  - `research/experiments/xcii666/variant-manifest.json`: 20 distinct `object_sha256`, **12 distinct `answer_sha256`** groups `[5, 3, 2, 2, 1×8]` — the 20 objects were checked through **12 distinct proof answer files**.
  - XCII.655's register permutations 5/5 and substitution 1/1 are the exhaustive sets used in XCII.655; they are development-exposed/development results, **not fresh held-out operators**.
- **x86 madd fresh result is separate from Part B re-checks.**
  - XCII.672 Part B: **16/16** re-checked previously passing XCII.669 variants (not fresh).
  - XCII.672 Part C: fresh seed **6721**, **20/20** emitted and **20/20** kernel-checked.
  - `research/experiments/xcii672/variant-manifest.json`: 20 distinct `object_sha256`, **5 distinct `answer_sha256`** groups `[8, 4, 3, 3, 2]` — the 20 fresh objects produced **5 distinct canonical proof answer files**.
  - **36/36** is only the sum of the 16 Part B re-checks + 20 fresh objects, never a fresh-seed claim.

## 1. Old and new wording

### `README.md` current-milestone line 40

Old (relevant excerpt):

> the held-out cmadd mutation route is now register/span/order parametric and checks **18/18** on the XCII.655 population (XCII.661–665) and **20/20** on a fresh-seed schedule population (XCII.666), which is mutation robustness under a templated route, not independent synthesis; the x86 `madd` schedule-order route was verified on the XCII.669 47-variant population and fixed for order sensitivity (XCII.670), and under the rebuilt/refrozen engine the XCII.672 fresh-seed/remaining sweep is **36/36 emitted and 36/36 kernel-checked** (development-exposed mutation robustness, not benchmark coverage or synthesis);

New (relevant excerpt):

> the held-out cmadd mutation route is now register/span/order parametric and checks **18/18** on the XCII.655 population (XCII.661–665); the fresh held-out cmadd evidence is **schedule reordering only** — **11/12** before the XCII.665 fix (XCII.664) and **20/20** after it (XCII.666), with the 20 fresh objects checked through **12 distinct proof answer files** (groups 5/3/2/2), while register permutations 5/5 and substitution 1/1 are development results from the exhaustive sets used in XCII.655, not fresh held-out operators — which is mutation robustness under a templated route, not independent synthesis; the x86 `madd` schedule-order route was verified on the XCII.669 47-variant population and fixed for order sensitivity (XCII.670), and under the rebuilt/refrozen engine XCII.672 re-checked **16/16** previously passing XCII.669 variants (Part B, not fresh) and separately checked a fresh-seed schedule population **20/20** (Part C, seed 6721; **5 distinct canonical proof answer files**, groups 8/4/3/3/2), so the **36/36** total is the sum of 16 Part B re-checks + 20 fresh objects, not a fresh-seed claim (development-exposed mutation robustness, not benchmark coverage or synthesis);

### `README.md` honest-template-count paragraph line 48

Old (relevant excerpt):

> Its held-out mutation route is now register/span/order parametric and checks **18/18** on the XCII.655 population (XCII.661–665) and **20/20** on a fresh-seed schedule population (XCII.666); this is mutation robustness under a templated route, not independent synthesis.

New (relevant excerpt):

> Its held-out mutation route is now register/span/order parametric and checks **18/18** on the XCII.655 population (XCII.661–665). Fresh held-out cmadd evidence is **schedule reordering only**: **11/12** before the XCII.665 fix (XCII.664) and **20/20** after it (XCII.666), the 20 fresh objects checked through **12 distinct proof answer files** (groups 5/3/2/2); register permutations 5/5 and substitution 1/1 are development results from the exhaustive sets used in XCII.655, not fresh held-out operators. This is mutation robustness under a templated route, not independent synthesis.

The same paragraph's p384 sentence was extended to note the decoded shift-cancel decoder was built with consultation and to point to decision `0002` (XCII.667 is the last consulted case).

### `README.md` demonstrated-through-0.5.5 bullets

Old cmadd XCII.661–665 limit bullet reported only the 18/18 total without distinguishing fresh held-out operators. New text adds:

> Only schedule reordering is fresh held-out evidence: the register-permutation 5/5 and substitution 1/1 sets are exhaustive sets already used in XCII.655 and are development-exposed development results, not fresh held-out operators.

Old XCII.666 bullet:

> **Fresh-seed `cmadd` schedule population (XCII.666).** 20 distinct new schedule-reordering objects (seed 6662) were emitted **20/20** and kernel-checked **20/20** ...

New XCII.664/XCII.666 bullet records **11/12** before the XCII.665 fix, **20/20** after it, the **12 distinct proof answer files** (groups 5/3/2/2), and that register/substitution controls were skipped duplicates of XCII.655.

Old madd bullet:

> XCII.672 emitted and kernel-checked **36/36** remaining/fresh schedule variants (Part B 16/16 re-checked plus Part C 20/20 fresh; ...)

New madd bullet:

> XCII.672 re-checked **16/16** previously passing XCII.669 variants (Part B, not fresh) and separately checked a fresh post-fix schedule population **20/20** (Part C, seed 6721; ...). The 20 fresh objects produced **5 distinct canonical proof answer files** (groups 8/4/3/3/2). **36/36** is only the sum of 16 Part B re-checks + 20 fresh objects, not a fresh-seed claim.

### `CHANGELOG.md` `[0.5.5]`

Old header made no operator-scope distinction and said only that all sweeps were development-exposed robustness results. New header explicitly records: fresh cmadd held-out evidence is schedule reordering only (`XCII.664` 11/12; `XCII.666` 20/20 through 12 distinct proof answer files), register/substitution are development-exposed results from XCII.655 exhaustive sets; x86 madd `XCII.672` Part B re-checks 16/16 and Part C separately checks 20/20 fresh objects (seed 6721) through 5 distinct canonical proof answer files; 36/36 is only the sum of 16 re-checks + 20 fresh.

Old cmadd bullets reported `2/18 → 18/18` and the XCII.666 20/20 without the fresh-operator scope or distinct proof count. New bullets add the same schedule-only scope, `11/12` before the fix, `20/20` after, 12 distinct proof answer files (groups 5/3/2/2), and the skipped-duplicate controls.

Old madd bullet reported `36/36` "remaining/fresh schedule variants"; new bullet separates Part B 16/16 (not fresh) from Part C 20/20 fresh (seed 6721), records 5 distinct canonical proof answer files (groups 8/4/3/3/2), and states 36/36 is only the sum.

The old p384 bullet was extended to record that the decoded shift-cancel decoder was built with consultation and to cite decision `0002`.

### `research/CLAIMS.md`

Current prose was updated only to add the incomplete-accepted-rows visibility sentence and the row-level incompleteness detail in the completeness cell (T11.109.7); historical claims and generated metrics remain derived by the tool. No historical receipt was changed.

## 2. Validation commands and verbatim outputs

```text
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=276/898, unsupported=622; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
RC=0

$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii677/sessions.jsonl tools/cap.sh --timeout 1200 6G -- cargo test --offline --test readme_release_identity
running 3 tests
test readme_names_the_cargo_version_as_the_published_release ... ok
test readme_ledger_counts_equal_coverage_csv ... ok
test readme_coverage_ledger_matches_summary_and_csv ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=2959865 rc=0 sampled_group_peak_rss_kb=2644260 max_process_vmhwm_kb=900648 elapsed_s=2.467
RC=0

$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii677/sessions.jsonl tools/cap.sh --timeout 1200 6G -- cargo test --offline --test axis_a_ledger
running 7 tests
test machine_readable_summary_agrees ... ok
test every_accepted_task_carries_a_solver_label ... ok
test verdicts_supersede_failures_and_use_declared_statuses ... ok
test accepted_count_matches_the_verdict_csvs ... ok
test accepted_rows_carry_a_derived_construction_and_the_headline_excludes_ports ... ok
test ledger_has_all_898_functional_correctness_tasks ... ok
test accepted_rows_declare_provenance_from_the_xcii22_audit ... ok
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=2961363 rc=0 sampled_group_peak_rss_kb=108272 max_process_vmhwm_kb=113708 elapsed_s=0.090
RC=0

$ python3 tools/test_research_dashboard.py
Ran 11 tests in 3.655s
OK
RC=0
```

## 3. Changed files

- `README.md` — current-milestone, honest-template-count, coverage-ledger paragraph, next-experiments, and demonstrated-through-0.5.5 bullets corrected.
- `CHANGELOG.md` — top `[0.5.5]` entry corrected for fresh-operator scope, distinct proof counts, and Part B vs Part C separation.
- `research/CLAIMS.md` — generated metrics block regenerated; current prose carries the incomplete-record visibility sentence and row-level detail.
- `research/receipts/xcii677-claim-corrections.md` (this receipt).

## 4. Honesty and limits

- Historical receipts remain untouched. This receipt is the correction record for current wording.
- No new proof, coverage row, or kernel verdict is claimed; all numbers are from committed manifests/receipts (XCII.664, XCII.665, XCII.666, XCII.669, XCII.672) or the validation outputs above.
- The fresh held-out cmadd evidence is only schedule reordering; register permutations and substitution are development-exposed results, not fresh held-out operators.
- The x86 madd fresh 20/20 is separate from the 16 Part B re-checks; 36/36 is only the combined total.
