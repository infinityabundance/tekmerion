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
| `storage.py` | SQLite schema, transactions, attempts, cursors, consistency checks |
| `tests/` | standard-library `unittest` suite |
| `inventory.json` | deterministic full inventory (committed) |
| `ledger.json` | deterministic status/attempt ledger (committed) |
| `report.md` | first outstanding-work report (committed) |
| `continuation.json` | initial continuation record (committed) |
| `state.sqlite3` | local state, git-ignored |

## Quick start

From the repository root:

```sh
python3 dev/todo_tracker/tracker.py scan
python3 dev/todo_tracker/tracker.py status
python3 dev/todo_tracker/tracker.py next
python3 dev/todo_tracker/tracker.py remaining --limit 10
python3 dev/todo_tracker/tracker.py report --write
python3 -m unittest discover dev/todo_tracker/tests
```

All commands accept `--repo`, `--todo`, `--db` and `--out-dir` after the
subcommand. Every read command supports `--json`; JSON output is sorted and
contains no timestamps.

## Commands

| Command | Meaning |
|---|---|
| `scan` | Parse all of `TODO.md`, synchronise state, export inventory/ledger/continuation/report. Every item starts unaudited |
| `audit ID` | Record an explicit disposition and note; `audit` with no ID walks the audit cursor. `--limit N` audits the next N unaudited items |
| `status` | Exact counts, true audited/unaudited totals, cursors, prose accounting and consistency issues |
| `next` | Execution cursor, next action and every visible deferral |
| `remaining` | Outstanding requirements in document order |
| `completed` | Completed items (`--verified` for evidence-backed only) |
| `blocked` | Blocked items with their recorded blocker |
| `unverified` | Historical `[x]` items without an explicit item-ID pointer |
| `regressions` | Stale and regressed items |
| `inspect ID` | One requirement, its attempts and its reconciliation history |
| `reconcile` | Classify additions, removals, text/acceptance/checkbox changes, reorder, duplicates, split/merge |
| `resume` | Continuation record: cursors, current requirement, open attempts |
| `report` | Print the report (`--write` writes `report.md`) |

Examples:

```sh
python3 dev/todo_tracker/tracker.py audit --limit 1 --status in_progress \
  --note "reviewed against the current source" \
  --action "scaffolded" --result "pending review" --next-action "run tests"

python3 dev/todo_tracker/tracker.py audit T11.84.1 --status blocked \
  --note "waiting for review" --blocker "reviewer has not responded"

python3 dev/todo_tracker/tracker.py next --defer T11.84.1 --reason "waiting for review"
```

`audit` requires both `--status` and a non-empty `--note`. The permitted audit
dispositions are `open`, `in_progress`, `partial`, `blocked`,
`completed_with_evidence`, `historically_complete_unverified`, `stale`,
`regressed`, `superseded` and `standing`. `completed_with_evidence` also
requires an evidence pointer (`--evidence`). Re-auditing the same item with the
same disposition and note is idempotent.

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
  block belongs to that item. Prose without a cue is counted as unaccounted and
  reported, never silently dropped.
- **Document order** is preserved by line position. **Original identifiers** are
  preserved. **Derived checkbox and prose identifiers** are content/chapter
  based and survive ordinary reordering. Duplicate identifiers are marked
  `duplicate` with a `duplicate_of` pointer; the first occurrence is canonical.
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
A historical `[x]` is recorded separately as `completed_with_evidence` or
`historically_complete_unverified`; neither status counts as audited. Only an
explicit `audit` call sets `audited = true`, records a disposition, a note and
the audit revision, and advances the audit cursor.

- Checkbox states supply the initial working status: `[ ]` open, `[~]` in
  progress, `[!]` blocked. They are not dispositions until audited.
- A historical `[x]` becomes `completed_with_evidence` only when an explicit
  item-ID pointer exists in `research/receipts/**` or a commit subject;
  otherwise it is `historically_complete_unverified`. A pointer is evidence of
  an administrative reference, not a validity judgment.
- `partial`, `stale`, `regressed`, `superseded` and `standing` are explicit
  audit states. `stale` is also applied when a completed item's text or
  acceptance criterion changes; the change invalidates the previous audit.

## Cursors

- `audit_cursor`: earliest item with `audited = false`, in document order, so
  nothing is skipped. `audit --limit N` walks from this cursor.
- `execution_cursor`: independent of auditing. It is the earliest outstanding
  executable item (`open`, `in_progress`, `partial`, `stale`, `regressed`) whose
  recorded dependencies are closed. Blocked items, dependency deferrals and
  manual deferrals remain visible in `next` / `resume` with a reason.
- `status` reports the true audited/unaudited totals and the audit cursor
  position. A fresh scan has `audited = 0`, `unaudited = total`.

## Determinism and state

`inventory.json`, `ledger.json`, `continuation.json` and `report.md` contain no
wall-clock timestamps and no database row ids. Running `scan` twice over the
same revision produces byte-identical exports. `state.sqlite3` and
`__pycache__/` are git-ignored. Attempt records are written transactionally;
an interrupted attempt rolls back and the next session resumes from the stored
cursors.

## Tests

The suite covers full-document read, missing/duplicate detection, document
order, stable IDs under a synthetic reorder, nested requirements, changed
acceptance criteria, completed versus incomplete separation, blocked retention,
historical states, newly added items, resume after interruption, reproducible
aggregate counts, inconsistent-state detection, every CLI command, a fresh scan
with zero audited items, audit advance/limit behavior, disposition and note
requirements, idempotent re-audit, historical `[x]` items not counted as
audited, and a real census assertion over the repository's `TODO.md`.
