# TODO tracker — outstanding-work report

Source: `TODO.md`  
Revision: `122dcfa507a5b3276fcc95ed1fc0d7b748d9fc72`  
TODO digest: `sha256:ba394625e7ceb0130fa403af372d73ed49bb2ab97d43b4b7abc9435ae337e2ce`

This report is produced by the standalone instrument in `dev/todo_tracker/`.
It counts administrative requirements; it does not compute or certify benchmark,
coverage or assurance statistics, and it never declares a kernel verdict.

## Exact counts

| Metric | Count |
|---|---:|
| Total actionable (current) | 3576 |
| Checkbox items | 3070 |
| Numbered requirements | 380 |
| Cue-captured prose items | 126 |
| Removed (historical baseline) | 2 |
| Audited | 17 |
| Unaudited | 3559 |
| Completed and acceptance-verified | 15 |
| Historically complete, unverified | 1213 |
| In progress | 218 |
| Partial | 1 |
| Open | 1522 |
| Blocked | 100 |
| Stale | 0 |
| Regressed | 0 |
| Duplicate | 1 |
| Superseded | 0 |
| Standing | 1 |

No percentage is reported. Benchmark and assurance counts are separate and are
not derived here. `Audited` counts explicit `audit` records only; parsing a
checkbox is not an audit. Every item starts unaudited.

## Historical completion evidence states

These are three separate states.  Only the third counts as verified.

| State | Count |
|---|---:|
| HISTORICALLY_MARKED_COMPLETE (`[x]`) | 1229 |
| SUPPORTING_EVIDENCE_LOCATED (item-ID pointer) | 362 |
| ACCEPTANCE_CRITERIA_VERIFIED (checked and recorded) | 15 |
| Unverified (marked but not acceptance-verified) | 1214 |

A `[x]` tick is a historical marker.  A located item-ID pointer in
`research/receipts/**` or a commit subject is supporting evidence that
something was said; a commit may mention an item and still report failure or
deferral.  Neither is verification.  Only an explicit audit that records the
acceptance check sets `ACCEPTANCE_CRITERIA_VERIFIED`.

## Prose accounting

- Non-item prose blocks read: 524
- Cue-captured prose items: 126
- Explicitly classified by the prose review: 524
  (informational 449, actionable 14,
  uncertain-actionable 61)
- Unaccounted prose: 0

## Cursors

- Audit cursor: `B1` at line 86 — historically_complete_unverified — `TODO — Tekmerion > B. Revocation-engine lifecycle hardening (external code review)`
- Execution cursor: `B1` at line 86 — historically_complete_unverified — `TODO — Tekmerion > B. Revocation-engine lifecycle hardening (external code review)`
- Earliest outstanding: `B1` at line 86 — historically_complete_unverified — `TODO — Tekmerion > B. Revocation-engine lifecycle hardening (external code review)`
- Current requirement: `B1`
- Current document position: line 86
- Next executable action: verify the acceptance criteria and record the verification; a pointer is not verification
- Last audited revision: `122dcfa507a5b3276fcc95ed1fc0d7b748d9fc72`
- Consistency issues: 1

## Outstanding items (first 25, document order)

| Order | ID | Status | Line | Title |
|---:|---|---|---:|---|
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
| 32 | `F1` | historically_complete_unverified | 217 | **F1. Build HOL Light + TacticTrace + s2n-bignum.** ARM exit 0 (6,331 s, 348 objects). x86 |
| 33 | `F2` | historically_complete_unverified | 218 | **F2. `collect-problems.py`; record actual counts by category.** **2,622 confirmed** at th |
| … | … | … | … | 3534 more |

## Deferrals before the execution cursor

- none

## Isolation

`dev/todo_tracker/` is a development-only observer. Deleting the directory leaves
`cargo build`, the production tests and the public API unchanged. It may read
receipts but never writes to production paths and never certifies a result.
