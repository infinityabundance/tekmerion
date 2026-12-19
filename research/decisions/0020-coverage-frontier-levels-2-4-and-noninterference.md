# 0020 — Coverage frontier levels 2–4 and metamorphic noninterference (T11.118.15)

- **Status:** Accepted (planning/diagnostic analysis only; no coverage,
  admission, reserve, kernel or soundness outcome is claimed or changed;
  OTS-anchored and reserve3 anchor files are not modified)
- **Date:** 2026-12-19
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (decision
  drafted with agent assistance on 2026-12-19; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:**
  `research/decisions/0020-coverage-frontier-levels-2-4-and-noninterference.md`
- **Related artifacts:**
  `tools/coverage_frontier.py`,
  `tools/coverage_frontier_metamorphic.py`,
  `tests/test_coverage_frontier.py`,
  `research/axis-a/coverage-frontier.json`,
  `research/axis-a/coverage-frontier.md`,
  `research/axis-a/capability-dependency-graph.json`,
  `research/axis-a/capability-portfolio.json`,
  `research/axis-a/coverage-frontier-metamorphic.json`,
  `research/receipts/xcii760-coverage-frontier-levels-2-4.md`
- **Related decisions:** `research/decisions/0010-raised-memory-cap-16gb.md`,
  `research/decisions/0019-kernel-attempt-budget-and-information-logging.md`

## Context

The level-1 coverage frontier (`tools/coverage_frontier.py`) classified every
unsupported coverage-ledger obligation by a small declared capability
vocabulary and ranked capabilities with an authored heuristic leverage formula.
It did not refine classifications from committed refusal diagnostics,
decompose the broad `bound_derivation` capability, represent combinations of
requirements, use observed outcomes to calibrate costs where evidence exists,
or prove that protected-population membership metadata cannot influence
development priority outputs.

## Decision

1. **Level 2 diagnostic refinement is additive and provenance-bearing.**
   `tools/coverage_frontier.py` extracts generic structural signatures (stage,
   failure kind, parsed shape, generic operand traits, requested construct
   tokens) from committed public refusal metadata and observation refusal
   records, checks committed construction records, and records every
   refinement with source path, field and line. Raw refusal text and
   target-specific addresses are not emitted. The baseline
   `missing_capabilities` classification and existing counts are preserved
   for existing consumers; `refined_parent_capabilities` records
   evidence-supported parent additions, and `bound_derivation` is decomposed
   into eight declared primitive sub-capabilities with explicit mapping rules.
   Primitive incidences roll up to `bound_derivation` and are not added to the
   baseline parent membership incidence count.

2. **Level 3 requirements are explicit AND/OR hyperedges and portfolio
   selection is exact over the small item set.** Every obligation carries a
   list of routes, each route an AND set of selectable items; an obligation
   unlocks when any route is complete. The committed ledger has one AND route
   per obligation because no committed evidence justifies OR alternatives;
   the optimiser supports OR routes and is tested against brute force on small
   fixtures. Portfolio costs come from the level-4 effective-cost model with
   labels preserved per item.

3. **Level 4 costs blend observed outcome evidence only where samples suffice.**
   Costs are blended from authored heuristic units and median observed
   whole-receipt harness elapsed time for capabilities with at least five
   unambiguous single-accepted-task receipt observations, using a declared
   comparability scale (`600` seconds per relative unit) and equal weights.
   The observations are shared task-level harness times, not
   capability-isolated measurements; sparse capabilities and all primitives
   keep heuristic labels. Sealed-results evaluation durations are reported
   separately and not used to calibrate construction effort. Protected
   reserve outcome rows are excluded from calibration and reported only as an
   aggregate excluded count.

4. **Metamorphic noninterference is a generated proof artifact.**
   `tools/coverage_frontier_metamorphic.py` builds the frontier twice in
   temporary fixtures, mutating only protected-population membership metadata
   (synthetic sentinel id/shape class and membership flips) and compares
   canonical hashes of every development section and the protected aggregate.
   Development classifications, primitive mappings, hypergraph requirements,
   portfolio selections and rankings must be identical, the protected
   aggregate must change, and the synthetic sentinel must not appear in
   development/per-target priority outputs. The committed proof is
   `research/axis-a/coverage-frontier-metamorphic.json`.

## Limits

- No coverage, admission, reserve spend/eligibility, kernel or soundness claim
  is made or changed; the official coverage ledger is untouched.
- Heuristic and partially calibrated relative costs are not measured guarantees
  or probabilities of success.
- Protected membership metadata remains aggregate-only and is never a
  classification, cost, decomposition, hypergraph or ranking input.
- No human proof file under `.bench/` is opened or read; the proof exposure log
  remains empty.
