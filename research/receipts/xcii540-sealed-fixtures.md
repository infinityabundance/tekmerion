# XCII.540 — the 47 sealed targets are development fixtures; population-3 preregistration

**Task:** T11.91.10 (P1). **Branch:** `staging`. **Status:** complete; nothing
committed or pushed.

## 1. Scope and inputs

Read-only inputs:

- `research/axis-a/sealed-results.csv` — 12 pilot rows.
- `research/axis-a/sealed-results-population2-sealedguard2.csv` — 35
  population-2 rows.
- `research/sealed/coverage-at-freeze.csv` — the 898-row XCII.218 freeze snapshot.
- `research/sealed/freeze-epoch-evidence.json` — the 66-op freeze-epoch touched
  set.
- `research/sealed/population2/harness-manifest.json`,
  `research/axis-a/coverage.csv`, the two refusal censuses, and the four pilot /
  population-2 receipts used by `tools/sealed_report.py`.

Forbidden files (`TODO.md`, `research/sealed/targets.json`, `queries.json`,
`harness-manifest.json`, `frozen.json`, `coverage-at-freeze.csv`, `src/**`,
`Cargo.*`, the proof trees) were not modified.

## 2. The 47 targets are development fixtures

Populations 1 and 2 contain 12 + 35 = 47 evaluated targets. Their results and
typed refusals are published, so they can no longer be blind. The report now
carries a `population_status` block that says exactly that for every population
and states that no result on these populations counts as independent synthesis.
The status and reason are computed from the population records, not hand-typed;
the block is deterministic (no timestamp, no unordered container).

Verbatim report run:

```
$ python3 tools/sealed_report.py
sealed_report: populations=2 targets=47 proved=0 refused=47 crashed=0 expectation_correct=0
sealed_report: generated_from=56c574e43f78dc97c3cb0f416066896aa2bc0ef114b6f9e8bb3442099e918924
sealed_report: wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/sealed-report.json
sealed_report: wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/sealed-report.md
```

Determinism (item 4): the regenerated report differs from the pre-change report
only by the new block. Removing `population_status` from the new JSON reproduces
the old bytes, and removing the `## Population status` section reproduces the old
Markdown:

```
JSON identical apart from the new block: True
Markdown identical apart from the new section: True
```

The block, verbatim from `research/axis-a/sealed-report.json`:

```json
{
  "population_count": 2,
  "populations": {
    "pilot": {
      "blind": false,
      "counts_as_independent_synthesis": false,
      "reason": "its 12 result rows and typed refusals are published in research/axis-a/sealed-results.csv and research/axis-a/sealed-refusals.json, so it can no longer be blind",
      "status": "development-fixture",
      "targets": 12
    },
    "population2": {
      "blind": false,
      "counts_as_independent_synthesis": false,
      "reason": "its 35 result rows and typed refusals are published in research/axis-a/sealed-results-population2-sealedguard2.csv and research/sealed/population2/sealed-refusals-sealedguard2.json, so it can no longer be blind",
      "status": "development-fixture",
      "targets": 35
    }
  },
  "schema": "tekmerion-sealed-population-status",
  "statement": "No result on these populations counts as independent synthesis: every target, answer and refusal is already published, so each population is a development fixture. An independent-synthesis claim requires a fresh population selected and frozen before any receipt naming its ops is written (research/sealed/population3-plan.md).",
  "target_count": 47,
  "version": 1
}
```

`generated_from` is unchanged (`56c574e4…`): no input file was added or modified,
so the source digest does not move.

## 3. Preregistration for population 3 (not selected, not run)

Added:

- `research/sealed/population3-plan.md` — the human contract.
- `research/sealed/population3-plan.json` — the machine-readable twin.
- `tools/sealed_report.py:validate_population3_plan(plan, selected_tasks)` —
  refuses a plan whose selection inputs, receipt ordering, or exclusion lists are
  wrong, and refuses if a selected task overlaps an excluded one.

The plan records:

- selection against the pinned ledger `research/sealed/coverage-at-freeze.csv`
  with the **freeze-epoch touched set** (no `--live-touched`);
- explicit exclusion of every task in populations 1 and 2 (12 + 35 = 47 ids; 18
  distinct ops), passed as `--exclude-task`; the selector also excludes each op;
- **selected and frozen before any receipt naming its ops is written**; the
  freeze digests are recorded under `research/sealed/`, never under
  `research/receipts/`;
- query source `problems.json#query` via
  `research/sealed/population2/build_artifacts.py --dir research/sealed/population3`
  (which passes `--query-from-problems`);
- the exact selection, blindness-check, freeze, extract, manifest, harness,
  census and report commands;
- the manifest digest rule (SHA-256 of the exact harness-manifest bytes,
  reproduced byte-for-byte; a difference is a new freeze);
- receipts written only after the run.

No target was selected. No population-3 query, manifest or receipt was written.

## 4. Tests (verbatim)

```
$ python3 -m unittest tests.test_sealed_report -v
test_exclusions_cover_all_population_one_and_two_tasks ... ok
test_plan_declares_the_required_selection_rules ... ok
test_validator_refuses_a_duplicate_exclusion ... ok
test_validator_refuses_a_selected_task_that_is_excluded ... ok
test_validator_refuses_a_wrong_query_source ... ok
test_population_status_is_present_and_deterministic ... ok
test_determinism ... ok
test_proved_without_answer_is_a_data_error ... ok
test_published_report_is_current ... ok
test_totals_reconcile_with_input_csvs ... ok

----------------------------------------------------------------------
Ran 10 tests in 0.242s

OK
```

The negative control is
`test_validator_refuses_a_selected_task_that_is_excluded`: a pilot task id passed
as a selected task makes `validate_population3_plan` raise
`PlanValidationError`.

## 5. Feasibility boundary (reported, not hidden)

A read-only audit of the current snapshot (it counts candidate groups; it does
not select):

```
pilot_tasks 12 population2_tasks 35 union 47
excluded_ops 18
freeze_touched_ops 66
freeze_eligible_groups 36 arm 31 x86 26 ops ['aes', 'cmadd', 'mldsa', 'mlkem', 'sha3']
live_touched_ops 89
live_eligible_groups 0 ops []
```

Under the preregistered freeze-epoch rule only 5 distinct ops remain, below the
preregistered `--min-distinct-ops 6`, and every one of them is already named in
`research/receipts/`. Under the live-receipt rule the pool is empty (all 89
ledger ops are touched). The current 898-row ledger therefore cannot supply a
blind population, and the plan says so. It is a preregistration for a future
frozen ledger that admits ops no receipt names; executing it against the current
snapshot is the documented stop condition, not a retry.

## 6. Resources

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          23          89           0          13         101
Swap:            125          26          98
$ df -h . | tail -n 1
/dev/nvme1n1p1  1.3T  1.2T   68G  95% /mnt/1tb_kingston
```

Available memory is far above the 4 GB gate; the volume has 68 GB free. No
proof build, no HOL Light rebuild, and no target evaluation was run.

## 7. Files changed by this task

- `tools/sealed_report.py` — adds `population_status`, the population-3 plan
  loader/validator, and the Markdown section.
- `tests/test_sealed_report.py` — adds the fixture-status and plan tests.
- `research/axis-a/sealed-report.json` — regenerated; new block only.
- `research/axis-a/sealed-report.md` — regenerated; new section only.
- `research/sealed/population3-plan.md` — new.
- `research/sealed/population3-plan.json` — new.
- `research/receipts/xcii540-sealed-fixtures.md` — this receipt.

## 8. Non-claims

- No result on populations 1 or 2 is independent synthesis; they are fixtures.
- A blind population does **not** currently exist on this ledger; the plan is a
  preregistration, not evidence of one.
- No target was selected and no query or receipt was written for population 3.
- This receipt names only population 1 and 2 task ids and ops; it names no future
  population-3 target.
