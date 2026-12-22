# Tick lint

`target/debug/todo_tracker lint` (native port of the retired `dev/todo_tracker/tracker.py`) mechanically checks that a `[x]`
tick does not contradict the item's own text. It exists because review passes
kept finding ticks whose notes said otherwise (`T11.87.2` was ticked while the
tracker still held it `historically_complete_unverified`; `T11.88.6` was ticked
while its own note began `**Partial`). A human reader is not a gate.

The check is development-only. It is part of `dev/todo_tracker/`, is never
imported by production code, and never edits `TODO.md`.

## Rules

Only checkbox items parsed with the `x` marker are considered. There are two
independent violations.

### `ticked-partial`

The item body contains a line whose first word is the Partial status marker.
After leading spaces/tabs and optional emphasis (`**`, `*`, `__`, `_`), the
line must match `partial` followed by end-of-line or one of `:`, whitespace,
`—`, `–`, `,`, `.`.

- Matches: `Partial …`, `**Partial …**`, `**Partial:**`, `partial — …`,
  `partial: …`.
- Does not match: `partially …`, `partial-order`, or the word `partial` inside
  a cited filename or mid-line prose. The marker must be at the start of a note
  line, so `The method is only partially routine-specific` is not a marker.

### `ticked-without-verdict`

The item has neither an `*Acceptance:*` clause (as recognised by the census
parser, case-insensitive) nor an explicit verdict marker. An explicit verdict
marker is any of:

- a line beginning with `Done`, `Verified` or `Completed`, optionally
  emphasized;
- an emphasized `Done`, `Verified` or `Completed` token anywhere
  (`**Done.**`, `*Done:*`, `**Done as a candidate.**`);
- a labelled `Done:`, `Verified:` or `Completed:` token;
- `Done`, `Verified` or `Completed` followed by a four-digit year.

A word such as `verified` in ordinary prose, or a sentence about acceptance,
is not a verdict marker.

## Output and exit status

- Plain output prints exactly one `<id> <reason>` line per violation and
  nothing else (or `no lint violations`).
- `lint` exits `1` if there is any violation and `0` otherwise.
- `lint --json` prints
  `{count, by_reason, violations: [{id, reason, line, title, detail}]}`.

`id` is the tracker identifier for the item, so it matches `status`/`inspect`.
Duplicate re-openings use the same ids as `scan`.

## `scan` integration

`scan` runs the same check and prints a one-line summary:

```
lint: 2 violation(s); ticked-partial 1, ticked-without-verdict 1
```

`scan` still synchronises state and exports normally and exits `0` by default.
With `--strict` it exits `1` when any violation exists. This keeps a scan of a
document with known legacy ticks usable while making the check available as a
gate.

## Scope and legacy ticks

A violation is a prompt to reconcile the tick with the item's own text or to
record an explicit verdict; it is not an automatic state change. `TODO.md`
contains a large historical population of ticks that carry neither an
`*Acceptance:*` clause nor a verdict marker. Those are reported by `lint`,
not mass-edited: the checkbox is changed only when the item's own text makes
the correct state unambiguous.

## Negative control

The native lint tests in `tests/t11_131_8e_batch/todo_tracker.rs` (ported from the retired `test_tracker.py::LintTest`) include the required control:

- a `[x]` item whose note begins `**Partial**` is reported as
  `ticked-partial`;
- the same item with `[~]` is not reported at all.
