# TODO tracker

A standalone, exhaustive tracker for `TODO.md`. It is a **development-only**
instrument: it observes the repository and never becomes part of Tekmerion's
build, API or trusted base.

## Isolation

- Deleting `dev/todo_tracker/` leaves `cargo build`, the production tests and the
  public API unchanged. No production file references this directory.
- There is no Cargo workspace change, no dependency, and no DSFB integration.
- Python 3 standard library only. SQLite holds local state; JSON exports are
  deterministic; there is no server, web UI or framework.
- It may read receipts to locate explicit item-ID pointers. It never writes to
  production paths, never computes benchmark or assurance statistics, and never
  declares a kernel or mathematical verdict.

## Files

| Path | Role |
|---|---|
| `tracker.py` | CLI and orchestration |
| `parser.py` | census of `TODO.md` and reconciliation parsing |
| `review.py` | per-block prose classification and duplicate decisions |
| `storage.py` | SQLite schema/migrations, transactions, attempts, cursors, consistency checks |
| `tests/` | standard-library `unittest` suite |
| `inventory.json` | deterministic full inventory and cursors (committed) |
| `ledger.json` | deterministic status/attempt ledger (committed) |
| `report.md` | outstanding-work report (committed) |
| `continuation.json` | continuation record (committed) |
| `prose-review.md` | explicit classification of every non-item prose block (committed) |
| `duplicates-review.md` | per-duplicate justification or distinct re-opening (committed) |
| `duplicates_review.json` | the committed duplicate decisions used by `review.py` |
| `lint.md` | the mechanical tick-lint rule and its rationale |
| `test_tracker.py` | lint negative controls plus the full suite entry point |
| `state.sqlite3` | local state, git-ignored |

## Quick start

From the repository root:

```sh
python3 dev/todo_tracker/tracker.py scan
python3 dev/todo_tracker/tracker.py lint
python3 dev/todo_tracker/tracker.py status
python3 dev/todo_tracker/tracker.py next
python3 dev/todo_tracker/tracker.py remaining --limit 10
python3 dev/todo_tracker/tracker.py report --write
python3 dev/todo_tracker/tracker.py restore --from dev/todo_tracker/inventory.json
python3 -m unittest discover dev/todo_tracker/tests
```

All commands accept `--repo`, `--todo`, `--db` and `--out-dir` after the
subcommand. Every read command supports `--json`; JSON output is sorted and
contains no timestamps.

## Commands

| Command | Meaning |
|---|---|
| `scan` | Parse all of `TODO.md`, synchronise state, migrate the schema, classify every prose block, review every duplicate, export inventory/ledger/continuation/report/reviews, and run the tick lint (`--strict` makes lint violations fail the scan). Every item starts unaudited |
| `lint` | Mechanically refuse `[x]` ticks that contradict the item text: `ticked-partial` (a note line begins with a Partial marker) and `ticked-without-verdict` (no `*Acceptance:*` clause and no Done/Verified/Completed marker). One `<id> <reason>` line per violation; non-zero exit on any. See `lint.md` |
| `audit ID` | Record an explicit disposition and note; `audit` with no ID walks the audit cursor. `--limit N` audits the next N unaudited items. `completed_with_evidence` additionally requires `--acceptance-verified` |
| `status` | Exact counts, the three historical evidence states, true audited/unaudited totals, cursors, prose accounting and consistency issues |
| `next` | Execution cursor, next action and every visible deferral; historically-unverified `[x]` items stay in this frontier |
| `remaining` | Outstanding requirements in document order, including historically-complete-unverified items |
| `completed` | Acceptance-verified items (`--verified` is now the same set) |
| `blocked` | Blocked items with their recorded blocker |
| `unverified` | Historical `[x]` items without recorded acceptance verification |
| `regressions` | Stale and regressed items |
| `inspect ID` | One requirement, its attempts and its reconciliation history |
| `reconcile` | Classify additions, removals, text/acceptance/checkbox changes, reorder, duplicates, split/merge |
| `resume` | Continuation record: cursors, current requirement, open attempts |
| `report` | Print the report (`--write` writes `report.md`) |
| `restore` | Rebuild `state.sqlite3` from committed `inventory.json`/`ledger.json` and verify counts and cursors (`--from PATH`, `--force`) |

Examples:

```sh
python3 dev/todo_tracker/tracker.py audit --limit 1 --status in_progress \
  --note "reviewed against the current source" \
  --action "scaffolded" --result "pending review" --next-action "run tests"

python3 dev/todo_tracker/tracker.py audit T11.84.1 --status blocked \
  --note "waiting for review" --blocker "reviewer has not responded"

python3 dev/todo_tracker/tracker.py audit V8.19 --status completed_with_evidence \
  --acceptance-verified --note "acceptance re-run and recorded in the receipt"

python3 dev/todo_tracker/tracker.py next --defer T11.84.1 --reason "waiting for review"
```

`audit` requires both `--status` and a non-empty `--note`. The permitted audit
dispositions are `open`, `in_progress`, `partial`, `blocked`,
`completed_with_evidence`, `historically_complete_unverified`, `stale`,
`regressed`, `superseded` and `standing`. `completed_with_evidence` also
requires `--acceptance-verified`: a receipt pointer or a commit subject is not
verification. Re-auditing the same item with the same disposition and note is
idempotent.

## Census rules

- **Checkbox items.** Every `- [ ]`, `- [x]`, `- [~]` and `- [!]` is read with its
  full block (continuation lines until the next item or heading), original
  identifier, section path, original text and `*Acceptance:*` criterion.
- **Numbered requirements.** `1.`/`01.` lists, including nested lists, get
  positional identifiers `sec:<section-slug>:<n>` (the required format). Nested
  items also record `parent_id`.
- **Actionable prose.** Non-item prose containing an explicit cue (`must`,
  `should`, `add`, `implement`, `build`, `next`) is captured as
  `prose:<section-slug>:<digest12>` with `uncertain: true`. Prose inside an item
  block belongs to that item. **Every** non-item prose block now gets an id, not
  just the cue-captured ones, and `review.py` classifies it as
  `informational`, `actionable` or `uncertain-actionable` with a one-line
  rationale. The row is stored in `prose_review` and written to
  `prose-review.md`; the previously unaccounted count is therefore zero, and no
  block is dropped.
- **Document order** is preserved by line position. **Original identifiers** are
  preserved. **Derived checkbox and prose identifiers** are content/chapter
  based and survive ordinary reordering. Duplicate identifiers are marked
  `duplicate` with a `duplicate_of` pointer; the first occurrence is canonical.
  `review.py` then applies a committed decision to every duplicate: a justified
  `duplicate` collapse, or a `distinct` re-opening under a stable derived id
  (`<base>@<section-slug>`). No collapse happens without a rationale, and the
  decisions are written to `duplicates-review.md`.
- **Dependencies** such as `T11.77.1` are extracted as text. They are not
  resolved into proof edges; the execution cursor only uses them as a
  conservative deferral reason.
- **Historical baseline.** A removed item is marked `removed` in the stored
  inventory and history. It is never deleted.
- `requirement_digest` is SHA-256 over the whitespace-normalised original text
  plus the acceptance criterion.

## Status model

`unaudited`, `open`, `in_progress`, `partial`, `blocked`,
`completed_with_evidence`, `historically_complete_unverified`, `stale`,
`regressed`, `duplicate`, `superseded`, `standing`.

**Parsing is not auditing.** `scan` records every item with `audited = false`.
Only an explicit `audit` call sets `audited = true`, records a disposition, a
note and the audit revision, and advances the audit cursor.

### Historical completion has three separate states

| State | Meaning | Counts as verified? |
|---|---|---|
| `HISTORICALLY_MARKED_COMPLETE` | the checkbox is `[x]` | no |
| `SUPPORTING_EVIDENCE_LOCATED` | an item-ID pointer exists in `research/receipts/**` or a commit subject | no |
| `ACCEPTANCE_CRITERIA_VERIFIED` | the acceptance criteria were checked and the check was recorded by `audit --acceptance-verified` | **yes** |

A commit may mention an item and still report failure or deferral. Locating a
pointer is therefore not verification, and a `[x]` whose acceptance has not been
re-checked is `historically_complete_unverified`. Only `ACCEPTANCE_CRITERIA_VERIFIED`
produces `completed_with_evidence`; the other two states remain in the execution
frontier and are reported by `status`, `report`, `next` and `remaining`.

- Checkbox states supply the initial working status: `[ ]` open, `[~]` in
  progress, `[!]` blocked. They are not dispositions until audited.
- `partial`, `stale`, `regressed`, `superseded` and `standing` are explicit
  audit states. `stale` is applied when a completed-and-verified item's text or
  acceptance criterion changes; the change invalidates the previous audit and
  any recorded acceptance verification.

## Cursors

- `audit_cursor`: earliest item with `audited = false`, in document order, so
  nothing is skipped. `audit --limit N` walks from this cursor.
- `execution_cursor`: independent of auditing. It is the earliest outstanding
  executable item (`open`, `in_progress`, `partial`, `stale`, `regressed`,
  `historically_complete_unverified`) whose recorded dependencies are closed.
  Unverified historical `[x]` items are deliberately included: an unresolved
  audit can reopen them. Blocked items, dependency deferrals and manual
  deferrals remain visible in `next` / `resume` with a reason.
- `status` reports the true audited/unaudited totals and the audit cursor
  position. A fresh scan has `audited = 0`, `unaudited = total`.

## Determinism, migration and restoration

`inventory.json`, `ledger.json`, `continuation.json`, `report.md`,
`prose-review.md` and `duplicates-review.md` contain no wall-clock timestamps
and no database row ids. Running `scan` twice over the same revision produces
byte-identical exports. `state.sqlite3` and `__pycache__/` are git-ignored.
Attempt records are written transactionally; an interrupted attempt rolls back
and the next session resumes from the stored cursors.

The schema is versioned in `meta.schema_version`. `init_schema` migrates a v1
database additively: it adds the evidence-state columns and the review tables
without rewriting or deleting requirements, audits, attempts, deferrals or
history. The first audited item is preserved across migration, and duplicate
re-identifications rename rows in place rather than deleting them.

`restore` rebuilds a deleted `state.sqlite3` from the committed
`inventory.json` and `ledger.json`. It compares the reconstructed counts,
historical-state counts, removed count and cursors with the exported values and
exits non-zero on any mismatch.

## Tests

The suite covers full-document read, missing/duplicate detection, document
order, stable IDs under a synthetic reorder, nested requirements, changed
acceptance criteria, completed versus incomplete separation, blocked retention,
historical states, newly added items, resume after interruption, reproducible
aggregate counts, inconsistent-state detection, every CLI command, a fresh scan
with zero audited items, audit advance/limit behavior, disposition and note
requirements, idempotent re-audit, historical `[x]` items not counted as
audited, the three evidence states, acceptance verification gating, historical
items staying in `next`/`remaining`, prose review coverage, duplicate decision
coverage, a v1-to-v2 migration that preserves audit records, delete-and-restore
round-tripping, and a real census assertion over the repository's `TODO.md`.
