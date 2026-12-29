# 0053 — Counterexample-directed conjecture refinement (T11.139.19)

- **Status:** Accepted (orchestrator finalised) for the T11.139.19 implementation
- **Date:** 2026-12-28
- **Author:** T11.139.19 implementation agent; orchestrator finalisation
- **Related:**
  - `TODO.md` T11.139.19 (P1 counterexample-directed conjecture refinement)
  - `research/receipts/t11_139_counterexample_refinement.md` and
    `research/receipts/t11_139_counterexample_refinement_measurements/`
  - `src/tools/arith_derive/conjecture_refinement.rs`,
    `src/tools/arith_derive/mod.rs`,
    `tests/t11_139_counterexample_refinement.rs`
  - existing
    `src/tools/arith_derive/{relationship_discovery.rs,defect.rs,certification.rs,product_lattice_bridge.rs}`
    and `research/experiments/xcii708/{report.json,report.md}`
  - Decisions 0036 (production wiring + tests), 0044 (freeze v2)

## Defect

When a candidate relationship failed the exact `MachineSemantics` verifier there
was no generic mechanism to refine it, using the failure's concrete
counterexample, into a weaker relation that the existing exact verifier could
certify (a congruence, a carry-difference form, or a guarded/conditional form).
The failure path stopped at refusal instead of deriving a provable weakened
conjecture, and simulation was not separated from the trust boundary in this
refinement step.

## Decision

1. **Production module and adapters.** Add
   `src/tools/arith_derive/conjecture_refinement.rs` (registered and
   re-exported through `arith_derive`), extending the existing
   relationship-discovery semantics layer rather than a parallel subsystem.
   Public types include `CounterexampleWitness`, `RefinementBudget`,
   `RefinementAxis` (`WordCongruence`, `CarryDifference`, `Conditional`),
   `RefinementCandidate`, `RefinementAttempt`/`Outcome`,
   `AcceptedRefinement`, `ConditionalGuard`, `RefinementTrigger`,
   `RefinementRecord` and `RefinementRefusal`, with entry points
   `refine_failed_candidate` and `refine_refused_decision` and production
   adapters `MachineSemantics::refine_failed_candidate`,
   `CandidateDecisionRecord::refine_refused` and
   `DiscoveredRelationships::refine_refused_candidate` (discovery and
   `AlgebraicResidual` flows).

2. **Deterministic bounded weakening family.** The refinement orders candidates
   deterministically and enforces hard ceilings on candidate count (default 32,
   ceiling 4096), witness bit size, widths (`[64, 32, 16, 8]` default),
   auxiliary atoms and guards:
   - **word congruence:** `x = y (mod 2^w)` with an explicit quotient-witness
     atom, widths in budget order, both orientations, sorted bounded
     auxiliary atoms;
   - **carry difference:** `x - y = 2^w * c` together with the existing
     `CarryBound` `0 <= c <= upper` and nonnegative residue witness, reusing
     `generate_candidates_from_semantics`; preserves `CertifiedCarryBound`;
   - **conditional:** `(atom = endpoint) => x = y`, guards from supplied
     bounded carry/nonnegativity endpoints, excluding guards true at the
     witness and rejecting inconsistent, contradictory or unnecessary guards,
     verified against the exact semantics plus guard fact.

3. **Simulation outside trust.** The counterexample is validated against bounds,
   assigned atoms, supplied facts, nonnegativity bounds and refutation of the
   conjecture; it is used only to guide ordering/pruning/refutation. Every
   accepted refinement carries exact `VerificationEvidence` from the existing
   `MachineSemantics::verify_candidate`; simulation never enters certification,
   and the kernel/verification path is unchanged.

4. **Tests and validation.** New `tests/t11_139_counterexample_refinement.rs`
   (12 tests: all three weakening axes, negative controls for unweakenable
   relations, out-of-domain witnesses, determinism/repeatability, budget
   bounds/hard ceilings, simulation-is-not-trust) passes 12/0. The
   `xcii708` source census moved because the new module joined
   `arith_derive`; the report and fixtures were regenerated natively
   (`arith_derive_all` 63→64 files, 86,893→88,336 lines, 3,428,782→3,482,973
   bytes; `fixture_refresh --apply` updated 1 entry, `--check` OK entries=12).
   The full no-fail-fast suite then ran under the sanctioned reserve
   policy once host memory recovered and is green: **576 test results, 4,752
   passed, 0 failed, 9 ignored** (`FULL_RC=0`). An earlier attempt at 32 GiB
   available had two `spec_gate_controls` tests refused by the nested 12G
   legacy preflight; that target passes 8/8 under the sanctioned reserve
   policy with inherited cgroup containment, and the final single run has no
   failures.

5. **No freeze change.** No bound construction source (`tools/bridge*.ml`,
   Cadical modules, task scripts) or release binary changed; anchors
   (`frozen.json` `535daf1b…`, `bridge.ml` `d361e6a4…`, `bridge_cmul.ml`
   `c5eb5b67…`, `bridge_fwd_mont.ml` `57bbddf2…`, release emitters
   `8e1a911e…`/`bbc2eae1…`) are identical before and after; `freeze_sealed_engine
   --verify` and `frozen_artifact verify` both report `verify=ok`.

## Honest limits

- An earlier suite attempt at 32 GiB available had two `spec_gate_controls`
  tests environment-blocked by the nested 12G legacy preflight (36 GiB
  required); the final sanctioned single run at 44 GiB available is fully
  green (576 results, 4,752 passed, 0 failed, 9 ignored).
- The refinement family is deliberately bounded (word congruence, carry
  difference, conditional) and deterministic; it does not search arbitrary
  arithmetic weakenings, and a candidate that cannot be refined is refused
  closed with the record of the rejected axes.
- One accidental `python3 -V` probe by the implementation agent is recorded in
  the receipt; no Python was used for any work and no `.py` file was edited.
