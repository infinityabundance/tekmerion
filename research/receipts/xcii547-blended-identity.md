# XCII.547b — correction: XCII.533 was a two-phase (blended) run

Date: 2026-12-12
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` (not switched, not committed, not pushed)

**Result in one line.** The migrated XCII.533 manifest had one `experiment_id`
on all 150 rows; the run was actually two phases around the freeze, so phase 1
(`267add98…`) and phase 2 (`58b6ed37…`) now carry their own ids, row-by-row, and
the 125/150 checked total is recorded as a blend. `--check` validates each phase's
rows against its own identity and reconciles the counts.

## 1. The two identities

Both are the recorded tuple; phase 1 differs from phase 2 **only** in the
emitter and `pass_close.rs` digests. Generator, population, revision, seeds,
kernel, configuration and budgets are as recorded (the phase-1 source revision
was not separately recorded, so the shared recorded revision is used).

| field | phase 1 (pre-freeze) | phase 2 (frozen) |
|---|---|---|
| emitter_sha256 | `1f7170b5f742eb0a655f63d87d4b3a59e0618c0fea5f58c91954b2825e738271` | `a81d2bd182abd917c851c2bebcc41247481359a42b6c2cc783979cc10c790812` |
| pass_close_sha256 | `27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272` | `627134d201aa618894e4682ccdb4669f9381f0d946087441e95339528d62637a` |
| `experiment_id` | `267add983679315659d65e479988ea33a4b81f5dec8acc3bc14f3522c23d4e54` | `58b6ed37b53aea3d2b2bf76f7bb584fbc89c7b78937ca0ac6c332ebfe524867b` |

The other identity leaves are identical between the phases (verified in
`test_the_two_ids_and_counts_reconcile`: the differing-key list is exactly
`["emitter_sha256", "pass_close_sha256"]`).

## 2. Ranges and reconciled counts

| phase | register | schedule | substitution | attempted | checked | failed |
|---|---|---|---|---|---|---|
| 1 (pre-freeze, old emitter) | 000–049 | 000–025 | 000–010 | 87 | 77 | 10 |
| 2 (frozen) | — | 026–049 | 011–049 | 63 | 48 | 15 |
| **total** | 50 | 50 | 50 | **150** | **125** | **25** |

The per-row statuses in `variant-manifest.json` match exactly: phase-1 schedule
has 16 checked + 10 `tactic-failed`; phase-2 schedule has 9 checked + 15
`tactic-failed`; register (50) and substitution (50) are all checked.

## 3. Commands

```
$ python3 research/experiments/xcii533/freeze_run.py --write-blended
wrote blended freeze: {"experiment_ids": {"phase1": "267add983679315659d65e479988ea33a4b81f5dec8acc3bc14f3522c23d4e54", "phase2": "58b6ed37b53aea3d2b2bf76f7bb584fbc89c7b78937ca0ac6c332ebfe524867b"}}

$ python3 research/experiments/xcii533/freeze_run.py \
    --stamp-manifest research/experiments/xcii533/variant-manifest.json
stamped manifest: research/experiments/xcii533/variant-manifest.json rows= 150 experiment_ids= {'phase1': '267add983679315659d65e479988ea33a4b81f5dec8acc3bc14f3522c23d4e54', 'phase2': '58b6ed37b53aea3d2b2bf76f7bb584fbc89c7b78937ca0ac6c332ebfe524867b'}

$ python3 research/experiments/xcii533/freeze_run.py --check
freeze matches blended record experiment_ids={'phase1': '267add983679315659d65e479988ea33a4b81f5dec8acc3bc14f3522c23d4e54', 'phase2': '58b6ed37b53aea3d2b2bf76f7bb584fbc89c7b78937ca0ac6c332ebfe524867b'} counts={1: {'attempted': 87, 'checked': 77, 'failed': 10}, 2: {'attempted': 63, 'checked': 48, 'failed': 15}}
rc=0
```

The manifest top level now records `blended: true`,
`experiment_ids: {phase1, phase2}`, `phase_counts`, and **no** single
`experiment_id`. Every row carries its phase's id; an out-of-range row, a row
with the other phase's id, or a count mismatch refuses.

The phase spec (digests, ranges, counts) is data in
`research/experiments/xcii533/phases.json`, with the three boundary commits
(XCII.537 `9576562c…`, XCII.538 `b28009d4…`, XCII.541 `3919933…`).
`run_sweep.py` now refuses to start from a blended record — a fresh
single-engine run needs a single-phase freeze.

## 4. Tests (re-run)

```
$ python3 research/experiments/xcii533/test_freeze_refusal.py
...
test_a_row_assigned_to_the_wrong_phase_is_refused ... ok
test_a_phase2_row_with_the_phase1_id_is_refused ... ok
test_a_row_outside_every_range_is_refused ... ok
test_a_count_mismatch_is_refused ... ok
test_a_missing_phase_identity_is_refused ... ok
test_rows_are_stamped_by_phase ... ok
test_the_two_ids_and_counts_reconcile ... ok
test_sweep_refuses_a_blended_freeze ... ok
...
Ran 20 tests in 0.282s

OK
```

Unaffected suites remain green:

```
$ python3 research/experiments/test_experiment_identity.py   → Ran 21 tests ... OK
$ python3 research/experiments/xcii534/test_freeze_refusal.py → Ran 12 tests ... OK
```

The answers were not touched: comparing every row against `git show
HEAD:…/variant-manifest.json` while ignoring `experiment_id` gives
`row-diffs=0`, and the standard madd answer
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` is present.

## 5. Receipt append

`research/receipts/xcii533-heldout-seed.md` gained a "Correction (T11.93.2)"
section explaining why the hashes changed (the three src changes, with full
commit ids) and stating that 125/150 is a blend; the single-engine number must
come from a fresh seeds sweep.

## 6. git state

```
$ git --no-pager status --short
 M research/experiments/xcii533/freeze_run.py
 M research/experiments/xcii533/run_sweep.py
 M research/experiments/xcii533/sweep-freeze.json
 M research/experiments/xcii533/test_freeze_refusal.py
 M research/experiments/xcii533/variant-manifest.json
 M research/experiments/xcii534/freeze_run.py
 M research/experiments/xcii534/run_sweep.py
 M research/experiments/xcii534/sweep-freeze.json
 M research/experiments/xcii534/variant-manifest.json
 M research/receipts/xcii533-heldout-seed.md
 M src/tools/guard.rs
 M tests/tools_guard.rs
?? research/experiments/experiment_identity.py
?? research/experiments/test_experiment_identity.py
?? research/experiments/xcii533/phases.json
?? research/experiments/xcii534/test_freeze_refusal.py
?? research/receipts/xcii547-experiment-identity.md
?? research/receipts/xcii547-blended-identity.md
```

Nothing was committed or pushed. The branch remains `staging`; the four freeze
tags pushed earlier are unchanged.

## 7. Boundary

- Phase 1's source revision is not separately recorded; its identity uses the
  recorded revision/generator/population with the phase-1 emitter and
  `pass_close` substituted. Only those two leaves differ from phase 2.
- The blended record is a historical statement, not a runnable freeze:
  `run_sweep.py` refuses it. A single-engine number requires a fresh sweep of the
  seeds (both phases' rows are held out; none may be reused as development data).
