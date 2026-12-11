# TODO tracker — outstanding-work report

Source: `TODO.md`  
Revision: `b025984b3b32cd6411c0310df1343f6ed4547460`  
TODO digest: `sha256:9189759892285a92b420c82ad39d7a2fa0e568e200670181274ef6f6e54bce08`

This report is produced by the standalone instrument in `dev/todo_tracker/`.
It counts administrative requirements; it does not compute or certify benchmark,
coverage or assurance statistics, and it never declares a kernel verdict.

## Exact counts

| Metric | Count |
|---|---:|
| Total actionable (current) | 3536 |
| Checkbox items | 3030 |
| Numbered requirements | 380 |
| Cue-captured prose items | 126 |
| Removed (historical baseline) | 0 |
| Audited | 7 |
| Unaudited | 3529 |
| Completed and acceptance-verified | 6 |
| Historically complete, unverified | 1168 |
| In progress | 215 |
| Partial | 0 |
| Open | 1541 |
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
| HISTORICALLY_MARKED_COMPLETE (`[x]`) | 1174 |
| SUPPORTING_EVIDENCE_LOCATED (item-ID pointer) | 319 |
| ACCEPTANCE_CRITERIA_VERIFIED (checked and recorded) | 6 |
| Unverified (marked but not acceptance-verified) | 1168 |

A `[x]` tick is a historical marker.  A located item-ID pointer in
`research/receipts/**` or a commit subject is supporting evidence that
something was said; a commit may mention an item and still report failure or
deferral.  Neither is verification.  Only an explicit audit that records the
acceptance check sets `ACCEPTANCE_CRITERIA_VERIFIED`.

## Prose accounting

- Non-item prose blocks read: 522
- Cue-captured prose items: 126
- Explicitly classified by the prose review: 522
  (informational 447, actionable 14,
  uncertain-actionable 61)
- Unaccounted prose: 0

## Cursors

- Audit cursor: `A7` at line 70 — historically_complete_unverified — `TODO — Tekmerion > A. Claim corrections — blocking, do before any new claim`
- Execution cursor: `A7` at line 70 — historically_complete_unverified — `TODO — Tekmerion > A. Claim corrections — blocking, do before any new claim`
- Earliest outstanding: `A7` at line 70 — historically_complete_unverified — `TODO — Tekmerion > A. Claim corrections — blocking, do before any new claim`
- Current requirement: `A7`
- Current document position: line 70
- Next executable action: verify the acceptance criteria and record the verification; a pointer is not verification
- Last audited revision: `9197d7b8f0127ea602f5aa3dbcdae9cbc07f1975`
- Consistency issues: 0

## Outstanding items (first 25, document order)

| Order | ID | Status | Line | Title |
|---:|---|---|---:|---|
| 7 | `A7` | historically_complete_unverified | 70 | **A7. Rewrite the negative-results section.** |
| 8 | `A8` | historically_complete_unverified | 76 | **A8. Fix the comparator table.** |
| 9 | `B1` | historically_complete_unverified | 86 | **B1. Round-trip after update.** |
| 10 | `B2` | historically_complete_unverified | 91 | **B2. Shared validated constructor.** |
| 11 | `B3` | historically_complete_unverified | 95 | **B3. Separate event delta from effective status.** |
| 12 | `B4` | historically_complete_unverified | 99 | **B4. Mutation controls for lifecycle, not just parsing.** |
| 13 | `C1` | in_progress | 107 | **C1. Persist successes and failures together, unsampled.** Write-through works: a termina |
| 14 | `C2` | historically_complete_unverified | 114 | **C2. Fix E1's hypothesis.** |
| 15 | `C3` | historically_complete_unverified | 125 | **C3. One fully replayable failed trajectory, published.** Achieved in `.bench/G1/` (byte- |
| 16 | `C4` | historically_complete_unverified | 138 | **C4. Guard conversions.** Implemented in `tools/patch_wrapper.py` (211 conversion wrapper |
| 17 | `C6` | historically_complete_unverified | 140 | **C6. Make `trace/exptrace_failure.ml` standalone.** Done: no `ExportTrace.*`; directory o |
| 18 | `C7` | historically_complete_unverified | 142 | **C7. Fix `research/03-INSTRUMENT.md` §9.** Corrected to `exptrace_dump : string -> unit`. |
| 19 | `C8` | historically_complete_unverified | 144 | **C8. Provide a runner that actually executes proofs.** `tools/run_traces.sh` produces **2 |
| 20 | `C9` | historically_complete_unverified | 145 | **C9. Conversion-journal retention.** Guarding all 211 conversion wrappers produced ~3.7M  |
| 21 | `C10` | historically_complete_unverified | 146 | **C10. Wire the runner into `setup.sh`.** It still calls `make build_proofs` and `rm -rf t |
| 22 | `D1` | in_progress | 152 | **D1. Step-level harness on HOL Light's goalstack.** |
| 23 | `D2` | blocked | 161 | **D2. ARM↔x86 sibling transfer.** |
| 24 | `D3` | in_progress | 169 | **D3. Smallest-first, one architecture before the other.** |
| 25 | `D4` | blocked | 174 | **D4. Put DSFB on the per-step simulation channel.** |
| 26 | `D5` | historically_complete_unverified | 182 | **D5. Primary endpoint.** |
| 27 | `E1` | historically_complete_unverified | 192 | **E1. No retrieval over s2n-bignum proof text.** Preregistered exclusion. **Done:** enforc |
| 28 | `E2` | historically_complete_unverified | 196 | **E2. Lemma cache holds only proofs the system produced itself.** **Done (policy):** every |
| 29 | `E3` | blocked | 201 | **E3. Ablation over which architecture is solved first.** **BLOCKED on F4:** ARM-first and |
| 30 | `E4` | historically_complete_unverified | 204 | **E4. Freeze the lemma bank before held-out evaluation,** or classify the experiment as on |
| 31 | `E5` | blocked | 209 | **E5. Memorisation probe per model; verbatim and obfuscated query variants both reported.* |
| … | … | … | … | 3504 more |

## Deferrals before the execution cursor

- none

## Isolation

`dev/todo_tracker/` is a development-only observer. Deleting the directory leaves
`cargo build`, the production tests and the public API unchanged. It may read
receipts but never writes to production paths and never certifies a result.
