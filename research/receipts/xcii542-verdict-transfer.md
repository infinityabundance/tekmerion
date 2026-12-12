# XCII.542 — verdict-transfer reconciliation (T11.92.2 / .4 / .5 / .13)

Task: T11.92.2 / .4 / .5 / .13. Branch: `staging` (no commit, no push).
Date: 2026-12-12. **No HOL run and no kernel re-execution.**

Sources (unchanged bytes; digests recorded):

| file | sha256 |
| --- | --- |
| `research/experiments/xcii464/variant-manifest.json` | `8663d2f9a01b84b972ee6edc320f9c267654385a44006aa52ba7a04f8c555449` |
| `research/experiments/xcii533/variant-manifest.json` | `ff011a80d296b516e2b1577fad2f98b5d9503dcb844f30f8da06d4754cdd9b3e` |

## 0. Resource record

```
$ free -g
total        used        free      shared  buff/cache   available
Mem:             125          24          90           0          10         101
Swap:            125          25         100
```

Available memory 101 GB, above the 4 GB gate. All work was small-file Python;
no proof build, no `cap.sh` run, no OOM risk.

## 1. Finding: the old status was transferred from the answer digest

XCII.464 records `kernel_status: "checked"` for all 150 rows but stores no
per-variant verdict fields. Exactly 27 schedule rows have
`answer_sha256 == ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`
(the standard answer), and those same 27 rows have **no** `===VERDICT===`
transcript in any candidate location. The old `checked` status for them was
therefore inferred from the shared answer digest — which is not
executable-specific verification.

The five contradictory pairs, mapped by equal `object_sha256` (derived from the
digests, not from a supplied table):

| new idx | old idx | old answer | new answer | old recorded | old evidence | new status | corrected old-row status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 000 | 006 | `ac6c4c0e…` | `ac6c4c0e…` | checked | no verdict line; no transcript; answer == standard | tactic-failed | emitted-unchecked (transferred) |
| 002 | 005 | `ac6c4c0e…` | `ac6c4c0e…` | checked | no verdict line; no transcript; answer == standard | tactic-failed | emitted-unchecked (transferred) |
| 006 | 009 | `ac6c4c0e…` | `ac6c4c0e…` | checked | no verdict line; no transcript; answer == standard | tactic-failed | emitted-unchecked (transferred) |
| 009 | 004 | `ac6c4c0e…` | `ac6c4c0e…` | checked | no verdict line; no transcript; answer == standard | tactic-failed | emitted-unchecked (transferred) |
| 010 | 010 | `ac6c4c0e…` | `ac6c4c0e…` | checked | no verdict line; no transcript; answer == standard | tactic-failed | emitted-unchecked (transferred) |

The full object and answer digests, and the XCII.533 `TacticException` records,
are in `research/experiments/xcii533/verdict-reconciliation.json`.

## 2. Classification of all 150 XCII.464 rows

A row is `per-variant-verdict-recorded` only if a real transcript binds
`status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3` and the row's own
`object_sha256`.

```
per-variant-verdict-recorded      123
transferred-from-standard-answer   27
unrecorded                          0
total                             150
```

By operator: register 50 / 0 / 0; schedule 23 / 27 / 0; substitution 50 / 0 / 0.
The 27 transferred rows are schedule indices
`001, 003, 004, 005, 006, 007, 008, 009, 010, 011, 012, 013, 014, 015, 022, 023,
024, 025, 028, 042, 043, 044, 045, 046, 047, 048, 049`.

See `research/experiments/xcii533/verdict-reconciliation.md`.

## 3. Tool correction

`tools/variant_manifest.py` changed as follows:

- Removed the schedule path that set `kernel_status = "checked"` when
  `answer_sha == baseline_answer` (the removed answer-digest transfer).
- `checked` now requires `validate_verdict`: a parsed transcript record with
  `status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3` and
  `object_sha256` equal to the variant's recomputed object digest.
- A full checked verdict bound to a **different** object raises
  `DigestMismatch`; it is refused, not silently skipped.
- Every row now records `verdict_source` (`transcript:<path>`) and
  `verdict_transcript_sha256`, or `null` when there is no per-variant verdict.
- `--out-json` / `--out-md` allow regeneration without touching the committed
  files.

New tests `tools/test_variant_manifest.py`:

```
$ python3 tools/test_variant_manifest.py
..........
----------------------------------------------------------------------
Ran 10 tests in 0.001s

OK
```

They cover: (a) transferred-only status (answer == standard, no verdict) is
refused; (b) a full verdict record is accepted; (c) a verdict bound to a
different object digest is refused.

## 4. Regenerated manifest

```
$ python3 tools/variant_manifest.py --refresh-answers \
    --out-json research/experiments/xcii464/variant-manifest-reconciled.json \
    --out-md   research/experiments/xcii464/variant-manifest-reconciled.md
variant_manifest: 150 entries from research/experiments/xcii464/manifest.json
operator                  total emitted checked admitted ObjectMismatch ConclusionMismatch not-checked not-emitted
register_permutation         50      50      50        0             23                27           0          0
schedule_reordering          50      50      23        0             23                 0          27          0
instruction_substitution     50      50      50        0             50                 0           0          0
all                         150     150     123        0             96                27          27          0
```

**New checked count: 123** (was reported as 150); **27** `emitted-unchecked`.
The reconciled manifest sha256 is
`a480a50c52ddb8c2b9b7dc5b88a12ee09d5284de33b0fefb46039eb7b8ce5b99`.

`--refresh-answers` was used because the schedule/substitution answer bytes
under `.bench` drifted after the committed manifest was written (documented in
`research/receipts/xcii533-heldout-seed.md` §1). The 27 transferred rows are the
same set either way: transcript presence does not depend on the answer bytes.

## 5. Citation list for the next pass

Places still stating the old 150/150 or 50/50 schedule checked claim (not
mass-edited):

- `README.md:152` (also 150–152) — schedule **50/50 kernel-checked**, "the 27
  `ac6c4c0e…` baseline plus 23 recovered".
- `README.md:159` — "All 150 variants … are kernel-checked."
- `research/receipts/xcii506-final-evidence-state.md:101` — heading "all 150
  variants checked".
- `research/receipts/xcii506-final-evidence-state.md:113` — "150/150
  kernel-checked".
- `research/receipts/xcii516-conditional-epilogue.md:265` — "Schedule coverage:
  50/50 checked (was 41/50)".

`research/axis-a/sealed-report.md` has no such claim (its `checked_theorem=false`
entries concern the sealed populations). The 150-variant `DIFFS: 0` sweeps in
XCII.522/524/525 are answer-emission identity checks, not status claims.

## 6. `git --no-optional-locks status --short`

```
 M TODO.md
 M research/receipts/xcii533-heldout-seed.md
 M tools/variant_manifest.py
?? research/experiments/xcii464/variant-manifest-errata.md
?? research/experiments/xcii464/variant-manifest-reconciled.json
?? research/experiments/xcii464/variant-manifest-reconciled.md
?? research/experiments/xcii533/verdict-reconciliation.json
?? research/experiments/xcii533/verdict-reconciliation.md
?? research/receipts/xcii542-verdict-transfer.md
?? tools/test_variant_manifest.py
```

`TODO.md` was already modified before this task and was not touched.
Nothing was committed or pushed.
