# XCII.677 — incomplete evidence records as a visible separate class (T11.109.7)

- **Task:** T11.109.7 — make the 33 incomplete historical evidence records among the 276 accepted rows visible as a separate class in current README/CLAIMS/DASHBOARD output.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `97f3699`.
- **Scope:** read the committed completeness JSON, add a derived metric row/sentence in the sanctioned dashboard generator, regenerate dashboard/CLAIMS/JSON, and state the class in README/CLAIMS. No canonical coverage/evidence ledger cell was hand-edited; no historical receipt was edited; nothing was committed, pushed, tagged, or switched.

## 0. Structure and derived counts

`research/axis-a/evidence-record-completeness.json` has schema
`tekmerion.evidence-record-completeness/1`, `summary`, and a `gap_plan` list of
33 row entries (there is no `rows` key; `gap_plan` is the per-row gap
schedule). Its `summary` records:

```text
rows 276
fully_complete_rows 243
gap_rows 33
gaps 246
components 17
class_counts: permanently-unrecorded 231, policy-superseded 15, recoverable-from-stored-bytes 0
gap_rows_by_schedule_batch: 1 = 15, 2 = 18
```

Derivation from `gap_plan` (all 33 tasks are `official_accepted` in
`coverage.csv` and present in `evidence-dimensions.csv`):

- **33 of 276 accepted rows are incomplete** (243 rows are fully complete).
- **All 33 rows** have **7 permanently-unrecorded capture components** each:
  `kernel`, `engine`, `configuration`, `transcript`, `proof_key`,
  `construction_key`, `observation_key` (`33 × 7 = 231` gaps).
- **15 of the 33 rows** are batch 1 and additionally have a
  **policy-superseded `certificate`** gap (current emission supersedes the
  historical certificate; `15 × 1 = 15` gaps). Batch 1 gaps = `15 × 8 = 120`.
- **18 of the 33 rows** are batch 2 and have only the 7 permanently-unrecorded
  components (no certificate gap). Batch 2 gaps = `18 × 7 = 126`.
- Total gaps `120 + 126 = 246`; classes `231 + 15 = 246`; recoverable from
  stored bytes **0**.
- Row-level class statement: **incomplete accepted rows: 33
  (permanently-unrecorded 33, policy-superseded 15, recoverable 0; 15 rows
  carry both permanent and superseded gaps; batch 1: 15, batch 2: 18)**.
- These rows remain `official_accepted` and `currently_admissible=yes` (276/276
  admissible); incomplete historical evidence record is a separate visible
  class, not a refusal. The permanently-unrecorded capture components predate
  the current capture/evidence-record system (earlier historical rows), and
  the 15 certificate gaps are policy-superseded by current emission; none is
  recoverable from stored bytes.

## 1. Dashboard/CLAIMS/README changes

`tools/research_dashboard.py` now derives the row counts directly from
`gap_plan` (rows and component classifications) and cross-checks them against
`summary.gap_rows`, `summary.class_counts`, `summary.gap_counts_by_component`,
and `summary.gap_rows_by_schedule_batch`; a mismatch raises `ValueError`.
The derived `record_completeness` metrics include `incomplete_rows`,
`incomplete_row_classes`, `rows_with_permanent_and_superseded`, and
`incomplete_rows_by_schedule_batch`.

A new metric row is emitted by the generator and therefore appears in
`research/DASHBOARD.md`, `research/dashboard.json`, and the generated block in
`research/CLAIMS.md`:

> **Incomplete accepted rows** | 33 / 276 accepted rows: permanently-unrecorded 33, policy-superseded 15, recoverable-from-stored-bytes 0 (rows with both permanent and superseded gaps: 15; batch 1: 15, batch 2: 18); all 33 rows are accepted/admissible but their historical evidence records are not complete | `gap_plan` row/component classes, cross-checked against `summary` (`gap_rows`, `class_counts`, `gap_counts_by_component`, `gap_rows_by_schedule_batch`) | `research/axis-a/evidence-record-completeness.json`

`README.md` carries a matching current paragraph ("Incomplete accepted
evidence records (separate class)") with the 33/276 rows, 246 gaps across 17
components, 231 permanently-unrecorded + 15 policy-superseded, 0 recoverable,
batch 1 = 15 (superseded certificate + 7 permanent gaps) and batch 2 = 18
(7 permanent gaps), and the statement that all 33 remain accepted/admissible
so a reader must not assume every accepted row has a complete record.
`research/CLAIMS.md` carries the same sentence outside the generated block and
the row-level detail in the completeness cell.

## 2. Commands and verbatim outputs

```text
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (24835 bytes), research/dashboard.json (42422 bytes), updated research/CLAIMS.md metrics block; accepted=276/898 unsupported=622
RC=0

$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=276/898, unsupported=622; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
CHECK_RC=0

$ grep -n 'Incomplete accepted rows' research/DASHBOARD.md research/CLAIMS.md
research/DASHBOARD.md:45:| Incomplete accepted rows | 33 / 276 accepted rows: permanently-unrecorded 33, policy-superseded 15, recoverable-from-stored-bytes 0 (rows with both permanent and superseded gaps: 15; batch 1: 15, batch 2: 18); all 33 rows are accepted/admissible but their historical evidence records are not complete | `gap_plan` row/component classes, cross-checked against `summary` (`gap_rows`, `class_counts`, `gap_counts_by_component`, `gap_rows_by_schedule_batch`) | `research/axis-a/evidence-record-completeness.json` |
research/CLAIMS.md:28:| Incomplete accepted rows | 33 / 276 accepted rows: permanently-unrecorded 33, policy-superseded 15, recoverable-from-stored-bytes 0 (rows with both permanent and superseded gaps: 15; batch 1: 15, batch 2: 18); all 33 rows are accepted/admissible but their historical evidence records are not complete | `gap_plan` row/component classes, cross-checked against `summary` (`gap_rows`, `class_counts`, `gap_counts_by_component`, `gap_rows_by_schedule_batch`) | `research/axis-a/evidence-record-completeness.json` |

$ python3 tools/test_research_dashboard.py
Ran 11 tests in 3.655s
OK
RC=0
```

## 3. Changed files

- `tools/research_dashboard.py` — derive and validate incomplete-row class counts from `gap_plan`; emit the `Incomplete accepted rows` metric row.
- `research/DASHBOARD.md`, `research/dashboard.json` — regenerated by the sanctioned tool.
- `research/CLAIMS.md` — generated metrics block regenerated; current-prose incomplete-record sentence and completeness-cell detail added.
- `README.md` — current incomplete-accepted-rows paragraph added.
- `research/receipts/xcii677-evidence-gap-visibility.md` (this receipt).

## 4. Honesty and limits

- No canonical ledger cell (`coverage.csv`, `evidence-dimensions.csv`,
  `evidence-record-completeness.json`, etc.) was hand-edited; the new row is
  derived by `tools/research_dashboard.py` from the committed JSON and
  cross-checked against its summary.
- No missing capture component was filled, and no gap was reclassified; the
  audit's `recoverable-from-stored-bytes 0` is reported as recorded.
- The 33 incomplete rows remain accepted/admissible; this change makes the
  incomplete-record class visible and does not revoke or alter acceptance.
- Historical receipts remain unchanged.
