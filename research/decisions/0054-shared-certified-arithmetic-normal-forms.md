# 0054 — Shared certified arithmetic normal forms and compositional lifting (T11.139.18)

- **Status:** Accepted (orchestrator finalised) for the T11.139.18 implementation
- **Date:** 2026-12-28
- **Author:** T11.139.18 implementation agent; orchestrator finalisation
- **Related:**
  - `TODO.md` T11.139.18 (P1 compositional semantic lifting and shared
    certified arithmetic normal forms)
  - `research/receipts/t11_139_shared_normal_forms.md` and
    `research/receipts/t11_139_shared_normal_forms_measurements/`
  - `src/tools/arith_derive/normal_forms.rs`,
    `src/tools/arith_derive/relationship_discovery.rs`,
    `src/tools/arith_derive/mod.rs`
  - `tests/t11_139_shared_normal_forms.rs`,
    `tests/obstruction_relationships.rs`,
    `tests/xcii713_carry_bound_canonical.rs`
  - existing `product_lattice.rs`, `quotient_calculus.rs`,
    `modular_arith.rs`, `branch_explain.rs` (`MaskSemantics`),
    `arith_derive/{mont_calculus,scalar_calculus,remainder,relationship_discovery}.rs`
  - Decisions 0036, 0044, 0045, 0049, 0053

## Defect

Certified mask relationships (`w = (2^width - 1)c`, `word_and(K,w) = Kc`,
complement/neg forms), quotient approximations, residual bounds, modular
congruences and conditional corrections were handled separately in the CMUL,
forward-Montgomery and modular-reduction machinery and in offline diagnostics
(`branch_explain` `MaskSemantics`). There was no shared certified normal-form
representation recovered generically from machine semantics, so
"one mathematical intelligence, multiple arithmetic front ends" was not yet
realised: the same mathematical meaning had to be re-established per family.

## Decision

1. **First-class certified mask meaning.** `src/tools/arith_derive/normal_forms.rs`
   (registered/re-exported through `arith_derive`) defines `MaskMeaning`,
   `MaskPolarity::{Direct, Complement}`, `MaskAndRow`, `CertifiedMaskMeaning`
   and `certify_mask_meaning`: exact relations
   `w = (2^width - 1) * c` (or `(2^width - 1) * (1 - c)` for the complement /
   neg mask) and each `a_K = K * c` (or `K * (1 - c)`). This is wired into the
   existing relationship layer as `RelationshipClass::MaskMeaning`,
   `RelationshipCandidate::MaskMeaning` and
   `VerificationEvidence::CertifiedMaskMeaning`, handled by
   `MachineSemantics::verify_candidate` with an explicit
   `RelationshipRefusal::CompositeCandidate` for single-relation
   linearisation; existing exhaustive matches were extended. The certificate
   path reuses the existing exact verifier and product-lattice/certificate
   machinery; no parallel solver or new axiom is introduced.

2. **Shared normal forms.** The module defines `QuotientApproximation` (with
   optional `RadixPseudoMersenne` decomposition), `ResidualBound` with
   `CorrectionClass`, `ModularCongruenceForm` with
   `CongruenceModulus::{Word, Exact}`, and `ConditionalCorrectionForm` with
   nested guard bound, direction/class and optional mask binding, unified as
   `ArithmeticNormalForm` / `CertifiedNormalForm`. `certify_normal_form`
   routes to the existing `find_certificate_with_budgets`,
   `VerificationEvidence::ExactLinearSpan` and congruence verifier; supplied
   nonnegativity witnesses handle bound complements and the path fails closed
   with typed `NormalFormRefusal` under a bounded `NormalFormBudget`.

3. **Family front ends and transfer.** Montgomery
   (`MontConstruction::recover_shared_normal_forms`), CMUL (bounded
   pseudo-Mersenne derivation via `recover_cmul_normal_forms`) and modular
   reduction (`BarrettCertificate::recover_shared_normal_forms`,
   `lift_barrett_semantics`) each return the same `RecoveredNormalForms`
   representation and are certified by the one core verifier.
   Transfer/deduplication is demonstrated: Montgomery (width 5, modulus 17)
   and Barrett (base 64, scale 1, modulus 17, input 2703) recover identical
   shared form records, and the core verifier certifies each family's forms
   against the other family's semantics. No target, modulus or register literal
   occurs in the generic layer (source-scan test).

4. **Tests and validation.** New `tests/t11_139_shared_normal_forms.rs`
   (13 tests), 4 module unit tests, and existing affected targets
   (`obstruction_relationships` 14, `t11_118_19_production_convergence` 9,
   `t11_139_counterexample_refinement` 12, `xcii713_carry_bound_canonical` 5)
   all pass with 0 failed. The source census moved
   (`arith_derive_all` 64→65 files, 88,336→91,338 lines, 3,482,973→3,594,659
   bytes); `research/experiments/xcii708` and `xcii713` reports/fixtures were
   refreshed natively and `fixture_refresh --check` reports `OK entries=12`.
   The full no-fail-fast suite is green: **577 test results, 4,769 passed,
   0 failed, 9 ignored**, `RC=0` (cap line
   `cap.sh: group=2681938 rc=0 sampled_group_peak_rss_kb=1477112
   process_vmhwm_kb=1385268 elapsed_s=1129.564`).

5. **No freeze change.** No bound construction source (`tools/bridge*.ml`,
   Cadical modules, task scripts) or release binary changed; anchors
   (`frozen.json` `535daf1b…`, `bridge.ml` `d361e6a4…`, `bridge_cmul.ml`
   `c5eb5b67…`, `bridge_fwd_mont.ml` `57bbddf2…`, release emitters
   `8e1a911e…`/`bbc2eae1…`) are identical before and after; `freeze_sealed_engine
   --verify` and `frozen_artifact verify` both report `verify=ok`. No coverage
   or admission ledger change (286/898).

## Honest limits

- The layer certifies symbolic relations from supplied `MachineSemantics` and
  existing `MontConstruction`/`BarrettCertificate`; it does not parse assembly,
  run HOL or change coverage/admission.
- Front ends require caller-supplied family roles/modulus recovered from the
  goal/semantics; no target/modulus/register literal is embedded.
- The mask `{0,1}` domain is not a linear consequence; guarded bounds are
  certified separately with explicit nonnegativity witnesses and fail closed.
- Adopting `RelationshipCandidate::MaskMeaning` adds the primary word-value
  relation to `DiscoveredRelationships`, with all `word_and` rows carried in
  `CertifiedMaskMeaning`.
