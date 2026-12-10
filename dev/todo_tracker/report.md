# TODO tracker — outstanding-work report

Source: `TODO.md`  
Revision: `bd21c9757c206ff0b4d59d5848b3261515313887`  
TODO digest: `sha256:c528a874679df10e94675544e2ce19f93f46210ae9de8cdc5838ececa86fa69e`

This report is produced by the standalone instrument in `dev/todo_tracker/`.
It counts administrative requirements; it does not compute or certify benchmark,
coverage or assurance statistics, and it never declares a kernel verdict.

## Exact counts

| Metric | Count |
|---|---:|
| Total actionable (current) | 3494 |
| Checkbox items | 2988 |
| Numbered requirements | 380 |
| Cue-captured prose items | 126 |
| Removed (historical baseline) | 0 |
| Audited | 3 |
| Unaudited | 3491 |
| Completed and acceptance-verified | 2 |
| Historically complete, unverified | 1156 |
| In progress | 207 |
| Partial | 0 |
| Open | 1523 |
| Blocked | 100 |
| Stale | 0 |
| Regressed | 0 |
| Duplicate | 0 |
| Superseded | 0 |
| Standing | 1 |

No percentage is reported. Benchmark and assurance counts are separate and are
not derived here. `Audited` counts explicit `audit` records only; parsing a
checkbox is not an audit. Every item starts unaudited.

## Historical completion evidence states

These are three separate states.  Only the third counts as verified.

| State | Count |
|---|---:|
| HISTORICALLY_MARKED_COMPLETE (`[x]`) | 1158 |
| SUPPORTING_EVIDENCE_LOCATED (item-ID pointer) | 313 |
| ACCEPTANCE_CRITERIA_VERIFIED (checked and recorded) | 2 |
| Unverified (marked but not acceptance-verified) | 1156 |

A `[x]` tick is a historical marker.  A located item-ID pointer in
`research/receipts/**` or a commit subject is supporting evidence that
something was said; a commit may mention an item and still report failure or
deferral.  Neither is verification.  Only an explicit audit that records the
acceptance check sets `ACCEPTANCE_CRITERIA_VERIFIED`.

## Prose accounting

- Non-item prose blocks read: 520
- Cue-captured prose items: 126
- Explicitly classified by the prose review: 520
  (informational 445, actionable 14,
  uncertain-actionable 61)
- Unaccounted prose: 0

## Cursors

- Audit cursor: `A3` at line 38 — historically_complete_unverified — `TODO — Tekmerion > A. Claim corrections — blocking, do before any new claim`
- Execution cursor: `A3` at line 38 — historically_complete_unverified — `TODO — Tekmerion > A. Claim corrections — blocking, do before any new claim`
- Earliest outstanding: `A3` at line 38 — historically_complete_unverified — `TODO — Tekmerion > A. Claim corrections — blocking, do before any new claim`
- Current requirement: `A3`
- Current document position: line 38
- Next executable action: verify the acceptance criteria and record the verification; a pointer is not verification
- Last audited revision: `8aa19108b9e6096e2a9f2283dfc3e1ff6501b03b`
- Consistency issues: 0

## Outstanding items (first 25, document order)

| Order | ID | Status | Line | Title |
|---:|---|---|---:|---|
| 3 | `A3` | historically_complete_unverified | 38 | **A3. Narrow E4's novelty claim.** |
| 4 | `A4` | historically_complete_unverified | 46 | **A4. Withdraw "R3 for free".** |
| 5 | `A5` | historically_complete_unverified | 52 | **A5. Rewrite C2's mechanism.** |
| 6 | `A6` | historically_complete_unverified | 58 | **A6. Reposition C3.** |
| 7 | `A7` | historically_complete_unverified | 64 | **A7. Rewrite the negative-results section.** |
| 8 | `A8` | historically_complete_unverified | 70 | **A8. Fix the comparator table.** |
| 9 | `B1` | historically_complete_unverified | 80 | **B1. Round-trip after update.** |
| 10 | `B2` | historically_complete_unverified | 85 | **B2. Shared validated constructor.** |
| 11 | `B3` | historically_complete_unverified | 89 | **B3. Separate event delta from effective status.** |
| 12 | `B4` | historically_complete_unverified | 93 | **B4. Mutation controls for lifecycle, not just parsing.** |
| 13 | `C1` | in_progress | 101 | **C1. Persist successes and failures together, unsampled.** Write-through works: a termina |
| 14 | `C2` | historically_complete_unverified | 108 | **C2. Fix E1's hypothesis.** |
| 15 | `C3` | historically_complete_unverified | 119 | **C3. One fully replayable failed trajectory, published.** Achieved in `.bench/G1/` (byte- |
| 16 | `C4` | historically_complete_unverified | 132 | **C4. Guard conversions.** Implemented in `tools/patch_wrapper.py` (211 conversion wrapper |
| 17 | `C6` | historically_complete_unverified | 134 | **C6. Make `trace/exptrace_failure.ml` standalone.** Done: no `ExportTrace.*`; directory o |
| 18 | `C7` | historically_complete_unverified | 136 | **C7. Fix `research/03-INSTRUMENT.md` §9.** Corrected to `exptrace_dump : string -> unit`. |
| 19 | `C8` | historically_complete_unverified | 138 | **C8. Provide a runner that actually executes proofs.** `tools/run_traces.sh` produces **2 |
| 20 | `C9` | historically_complete_unverified | 139 | **C9. Conversion-journal retention.** Guarding all 211 conversion wrappers produced ~3.7M  |
| 21 | `C10` | historically_complete_unverified | 140 | **C10. Wire the runner into `setup.sh`.** It still calls `make build_proofs` and `rm -rf t |
| 22 | `D1` | in_progress | 146 | **D1. Step-level harness on HOL Light's goalstack.** |
| 23 | `D2` | blocked | 155 | **D2. ARM↔x86 sibling transfer.** |
| 24 | `D3` | in_progress | 163 | **D3. Smallest-first, one architecture before the other.** |
| 25 | `D4` | blocked | 168 | **D4. Put DSFB on the per-step simulation channel.** |
| 26 | `D5` | historically_complete_unverified | 176 | **D5. Primary endpoint.** |
| 27 | `E1` | historically_complete_unverified | 186 | **E1. No retrieval over s2n-bignum proof text.** Preregistered exclusion. **Done:** enforc |
| … | … | … | … | 3466 more |

## Deferrals before the execution cursor

- none

## Isolation

`dev/todo_tracker/` is a development-only observer. Deleting the directory leaves
`cargo build`, the production tests and the public API unchanged. It may read
receipts but never writes to production paths and never certifies a result.
