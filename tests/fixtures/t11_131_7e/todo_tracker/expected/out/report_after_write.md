# TODO tracker — outstanding-work report

Source: `TODO.md`  
Revision: `local`  
TODO digest: `sha256:18b9db5c2ea8f61a3c48aa7e0089ba19f07feb9fd0e539f2d7a07a0b29babe92`

This report is produced by the standalone instrument in `dev/todo_tracker/`.
It counts administrative requirements; it does not compute or certify benchmark,
coverage or assurance statistics, and it never declares a kernel verdict.

## Exact counts

| Metric | Count |
|---|---:|
| Total actionable (current) | 7 |
| Checkbox items | 5 |
| Numbered requirements | 2 |
| Cue-captured prose items | 0 |
| Removed (historical baseline) | 0 |
| Audited | 1 |
| Unaudited | 6 |
| Completed and acceptance-verified | 0 |
| Historically complete, unverified | 1 |
| In progress | 1 |
| Partial | 0 |
| Open | 2 |
| Blocked | 0 |
| Stale | 0 |
| Regressed | 0 |
| Duplicate | 1 |
| Superseded | 0 |
| Standing | 0 |

No percentage is reported. Benchmark and assurance counts are separate and are
not derived here. `Audited` counts explicit `audit` records only; parsing a
checkbox is not an audit. Every item starts unaudited.

## Historical completion evidence states

These are three separate states.  Only the third counts as verified.

| State | Count |
|---|---:|
| HISTORICALLY_MARKED_COMPLETE (`[x]`) | 1 |
| SUPPORTING_EVIDENCE_LOCATED (item-ID pointer) | 0 |
| ACCEPTANCE_CRITERIA_VERIFIED (checked and recorded) | 0 |
| Unverified (marked but not acceptance-verified) | 1 |

A `[x]` tick is a historical marker.  A located item-ID pointer in
`research/receipts/**` or a commit subject is supporting evidence that
something was said; a commit may mention an item and still report failure or
deferral.  Neither is verification.  Only an explicit audit that records the
acceptance check sets `ACCEPTANCE_CRITERIA_VERIFIED`.

## Prose accounting

- Non-item prose blocks read: 3
- Cue-captured prose items: 0
- Explicitly classified by the prose review: 3
  (informational 2, actionable 1,
  uncertain-actionable 0)
- Unaccounted prose: 0

## Cursors

- Audit cursor: `T1.2` at line 10 — open — `Synthetic TODO fixture > Queue`
- Execution cursor: none
- Earliest outstanding: `T1.1` at line 7 — in_progress — `Synthetic TODO fixture > Queue`
- Current requirement: `T1.2`
- Current document position: line 10
- Next executable action: none
- Last audited revision: `local`
- Consistency issues: 1

## Outstanding items (first 25, document order)

| Order | ID | Status | Line | Title |
|---:|---|---|---:|---|
| 0 | `T1.1` | in_progress | 7 | **T1.1 First requirement** must be implemented. |
| 1 | `T1.2` | open | 10 | **T1.2 Duplicate first copy** is a duplicate candidate. |
| 3 | `T1.3` | open | 14 | **T1.3 Blocked requirement** cannot start yet. |
| 4 | `T1.4` | historically_complete_unverified | 17 | **T1.4 Partial ticked item** has a Partial note line. |
| 5 | `sec:numbered:1` | unaudited | 24 | must add a numbered requirement |
| 6 | `sec:numbered:2` | unaudited | 25 | plain numbered prose line |

## Deferrals before the execution cursor

- `T1.1` — dependency: T1.1=in_progress
- `T1.2` — dependency: T1.2=open
- `T1.3` — dependency: T1.3=open
- `T1.4` — dependency: T1.4=historically_complete_unverified

## Isolation

`dev/todo_tracker/` is a development-only observer. Deleting the directory leaves
`cargo build`, the production tests and the public API unchanged. It may read
receipts but never writes to production paths and never certifies a result.
