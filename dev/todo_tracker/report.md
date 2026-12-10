# TODO tracker — outstanding-work report

Source: `TODO.md`  
Revision: `838c07e0955bc898dce958de8f456db30e34351b`  
TODO digest: `sha256:a82abd6cee3a1e8e414312942482998fc32657ab2574257a8eb62e60bb1d3f6d`

This report is produced by the standalone instrument in `dev/todo_tracker/`.
It counts administrative requirements; it does not compute or certify benchmark,
coverage or assurance statistics, and it never declares a kernel verdict.

## Exact counts

| Metric | Count |
|---|---:|
| Total actionable (current) | 3428 |
| Checkbox items | 2922 |
| Numbered requirements | 380 |
| Actionable prose (uncertain) | 126 |
| Removed (historical baseline) | 0 |
| Audited | 1 |
| Unaudited | 3427 |
| Completed with evidence | 289 |
| Historically complete, unverified | 832 |
| In progress | 197 |
| Partial | 0 |
| Open | 1460 |
| Blocked | 98 |
| Stale | 0 |
| Regressed | 0 |
| Duplicate | 46 |
| Superseded | 0 |
| Standing | 1 |

No percentage is reported. Benchmark and assurance counts are separate and are
not derived here. `Audited` counts explicit `audit` records only; parsing a
checkbox is not an audit. Every item starts unaudited.

## Historical `[x]` dispositions

`[x]` items: 1136.

- `completed_with_evidence`: 289
- `duplicate`: 15
- `historically_complete_unverified`: 832

A `completed_with_evidence` row means only that an explicit item-ID pointer was
found in `research/receipts/**` or a commit subject. It is not a validity judgment.

## Prose accounting

- Non-item prose blocks read: 519
- Actionable prose captured (explicit cue): 126
- Unaccounted prose (no explicit requirement cue): 393

## Cursors

- Audit cursor: `A1` at line 26 — historically_complete_unverified — `TODO — Tekmerion > A. Claim corrections — blocking, do before any new claim`
- Execution cursor: `C1` at line 101 — in_progress — `TODO — Tekmerion > C. Instrument — lossless trajectories (C1)`
- Earliest outstanding: `C1` at line 101 — in_progress — `TODO — Tekmerion > C. Instrument — lossless trajectories (C1)`
- Current requirement: `C1`
- Current document position: line 101
- Next executable action: resume in-progress requirement
- Last audited revision: `a10030f7468856eafa5b3b633f816a8a90ceec7b`
- Consistency issues: 0

## Outstanding items (first 25, document order)

| Order | ID | Status | Line | Title |
|---:|---|---|---:|---|
| 13 | `C1` | in_progress | 101 | **C1. Persist successes and failures together, unsampled.** Write-through works: a termina |
| 22 | `D1` | in_progress | 146 | **D1. Step-level harness on HOL Light's goalstack.** |
| 23 | `D2` | blocked | 155 | **D2. ARM↔x86 sibling transfer.** |
| 24 | `D3` | in_progress | 163 | **D3. Smallest-first, one architecture before the other.** |
| 25 | `D4` | blocked | 168 | **D4. Put DSFB on the per-step simulation channel.** |
| 29 | `E3` | blocked | 195 | **E3. Ablation over which architecture is solved first.** **BLOCKED on F4:** ARM-first and |
| 31 | `E5` | blocked | 203 | **E5. Memorisation probe per model; verbatim and obfuscated query variants both reported.* |
| 35 | `F4` | blocked | 214 | **F4. Reproducing 6.35% and 10.26% is blocked.** A recorded blocker is not a cleared one.  |
| 43 | `sec:immediate-order-of-work:1` | unaudited | 257 | A1–A4 (claims traceable to receipts; these are cheap and they protect everything else). |
| 44 | `sec:immediate-order-of-work:2` | unaudited | 258 | B1–B4 (make the engine survive the lifecycle it claims to model). |
| 45 | `sec:immediate-order-of-work:3` | unaudited | 259 | C1–C3 (lossless trajectories; one replayable failed attempt). |
| 46 | `sec:immediate-order-of-work:4` | unaudited | 260 | F1–F3 (environment gate as far as credentials allow). |
| 47 | `sec:immediate-order-of-work:5` | unaudited | 261 | D1–D4 (the pivot; the only route to beating the bar). |
| 48 | `sec:immediate-order-of-work:6` | unaudited | 262 | A5–A8, E, G (rewrite the plan around the pivot; keep the novelty register current). |
| 55 | `M-A` | blocked | 292 | **M-A.** De-optimisation as a proof strategy: agent writes a simple twin; prove twin; |
| 56 | `M-B` | blocked | 296 | **M-B.** External certified algebra into HOL Light object-code proofs: Gröbner / |
| 57 | `M-C` | blocked | 299 | **M-C.** Executable ISA model as a cheap falsifier: run every proposed invariant on the |
| 58 | `M-D` | blocked | 302 | **M-D.** Cross-ISA proof transport from the system's own proved lemmas; cache holds no |
| 59 | `M-E` | blocked | 305 | **M-E.** DSFB on symbolic-simulation traces: per-step term size, abbreviation count, |
| 60 | `M-F` | blocked | 308 | **M-F.** rustc-generated P-256 objects against s2n-bignum's own specification; no new |
| 61 | `N1` | in_progress | 314 | **N1.** Proof-term residuals: partial proof term with typed holes is the state; residual |
| 63 | `N3` | blocked | 351 | **N3.** Conformal abstention for doomed branches: preregistered coverage; fail closed if |
| 64 | `N4` | blocked | 354 | **N4.** Dense residual reward `r_t = -ΔGoalComplexity - λ·KernelCalls + |
| 65 | `N5` | blocked | 357 | **N5.** Proof repair as semantic transport along a SemantEq-admissible diff; zero-search |
| 66 | `N6` | blocked | 360 | **N6.** Dual-logic acceptance with a translation certificate; planted translation bugs |
| … | … | … | … | 2235 more |

## Deferrals before the execution cursor

- none

## Isolation

`dev/todo_tracker/` is a development-only observer. Deleting the directory leaves
`cargo build`, the production tests and the public API unchanged. It may read
receipts but never writes to production paths and never certifies a result.
