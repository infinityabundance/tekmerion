# TELOS.035 / TELOS.007 — adjudication of the 14 flagged contradictions

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Input:** `research/historical-inventory.json` (14 `TICKED` items with `contradiction=true`),
  produced by `todo_inventory`.
- **Purpose:** adjudicate the ticked boxes whose own prose says they are partial / superseded / not a
  proof, i.e. the review's "partly fixed" false-closure hazard.
- **Status:** every flagged item examined against its own text and surrounding lines. Dispositions
  below are **candidate**, grounded in the quoted text + named receipt/branch; a PARTIAL item's
  authoritative closure still requires running its decisive command (not claimed here).

## Headline finding (honest)

The heuristic over-flags. Of 14 ticked boxes containing a disqualifying word, **none is a dishonest
completion of substantive work**: 8 are honestly labelled PARTIAL (tick = "the record exists"), 4 are
standing notes / scope statements (tick = "the note is written"), 1 is explicitly SUPERSEDED, and 1
is a genuinely applied fix. The real hazard is therefore *narrower than the raw flag count* — but it
still exists, and the ticked-but-partial items must not be read as done.

## Dispositions

| line | id | quote that disqualifies a plain "done" | candidate disposition | evidence pointer |
|---|---|---|---|---|
| 105 | C3 (ANON) | "Achieved … but **not yet packaged** as a tracked, content-addressed artefact" | PARTIAL (replay done; packaging open) | text + `.bench/G1/`, 30 terminal journals |
| 932 | V7.7 | "SATISFIABLE on a partially abstracted formula **is not a counterexample**" | STANDING_NOTE (a principle) | `v7-v8-measurement-honesty.md` §V7.6 |
| 1343 | IX.32 | "studied as interoperability precedents; **no universal**" | STANDING_NOTE (scope: study done, no universal claim) | text |
| 1449 | IX.49 | "Rust engine is an evidence/lifecycle layer, **not yet a proof kernel**" | STANDING_NOTE (architectural scope) | text |
| 1500 | IX.51 | "**(Superseded by IX.52/IX.53**; freeze-x86-sealed-v1 remains as the record of the defect)" | SUPERSEDED (record preserved) | `freeze-x86-sealed-v1` tag |
| 2410 | XII.F1.1 | "(**gate implemented; grammar target open**)" | PARTIAL | `script_gate.rs` |
| 2516 | XII.F6.3 | "(**partial**)" | PARTIAL | text |
| 2529 | XII.F7.2 | "(**partial**)" | PARTIAL | text |
| 3617 | XVII.0.3 | "A **partial** carry-range attempt is preserved at branch …" | PARTIAL (attempt preserved, not closed) | named branch |
| 3895 | XIX.0.3 | "A **partial** proof-object export is preserved at branch …" | PARTIAL | named branch |
| 3922 | XIX.A4 | "State what remains unproved: this is **tested interval arithmetic, not a verified** …" | STANDING_NOTE (limitation statement) | text |
| 6263 | XXXI.B4 | "— **Partially:** the A/B harness is a dedicated `.ml`; the embedded tactic restructure is still open" | PARTIAL | `tests/ix89/ASSURANCE.md` |
| 6784 | SUB.1 | "**probe done, partial** (`xxxvi-sub1-early-borrow.md`)" | PARTIAL (probe delivered; characterisation partial) | `xxxvi-sub1-early-borrow.md` |
| 7851 | L.0.2 | "`cap.sh` held the caller's pipe open until `--timeout` … **fixed 2026-11-29**" | VERIFIED_COMPLETE (fix applied; standing caveat: piped timings are superseded) | text + regression test `a_zero_cost_target_is_refused` |

Counts: PARTIAL 8 · STANDING_NOTE 4 · SUPERSEDED 1 · VERIFIED_COMPLETE 1.

## Why this matters for the obligation calculus

- It confirms the value of the flag (it surfaces ticked-but-partial items) **and** the need for
  adjudication (the flag alone cannot distinguish "partial" from "honest note"). This is exactly
  why `state` must be explicit and evidence-backed, not keyword-derived (TELOS.005).
- The 8 PARTIAL items and the SUPERSEDED item should be reflected in the record as such; the 4 notes
  as constraints; the 1 fix as done with its caveat. None may be upgraded to completion without its
  decisive command.

## Scope

- Candidate dispositions here are text-grounded, not command-verified. Promoting a PARTIAL item to
  VERIFIED_COMPLETE still requires running the item's decisive command and citing the result.
- The larger 79 `[~]` partial + 96 `[!]` blocked items remain `AWAITING_REVIEW` in
  `research/dispositions.json`; this review covers only the 14 contradictions.
- No coverage change: still 48/898.
