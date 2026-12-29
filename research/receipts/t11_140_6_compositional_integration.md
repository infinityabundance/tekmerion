# T11.140.6 — compositional lifting, refinement and prioritised capability evidence

- **Date:** 2026-12-29 (Coordinated Universal Time, UTC).
- **Repository and branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
  base commit `c3b77e7510367dced24e574d628005953c127838`.
- **Scope:** consolidate the existing shared certified representations,
  counterexample-directed refinement distinction and capability-prioritisation
  census without adding a new subsystem or family-specific duplication.
- **Measurements:** `research/receipts/t11_140_6_compositional_integration_measurements/`.
- **Acronyms:** CMUL = constant-multiply modulo; HOL = Higher Order Logic;
  LP = linear programming; RC = return code; SHA-256 = Secure Hash Algorithm
  256-bit; UTC = Coordinated Universal Time; GiB = gibibyte; KiB = kibibyte.

## 1. Shared-representation integration

The certified signed-product forms added in T11.140.3 are wired through the
existing architecture rather than a parallel solver:

- `src/tools/arith_derive/signed_product.rs` defines
  `ConditionalNegationForm`, `SignedDifferenceForm`, `SignedProductForm` and
  `KaratsubaReconstructionForm`, and exposes them as `ArithmeticNormalForm` /
  `CertifiedNormalForm` and through `RecoveredSignedProductForms` and
  `verify_signed_product_candidate`.
- `src/tools/arith_derive/normal_forms.rs` dispatches the signed forms through
  the same core verifier and exact linear-span/congruence machinery as the
  quotient, residual, modular-congruence and conditional-correction forms.
- `src/tools/arith_derive/relationship_discovery.rs` adds
  `RelationshipClass::SignedProduct`, `RelationshipCandidate::SignedProduct`
  and `VerificationEvidence::CertifiedSignedProduct`.
- Cross-family reuse is exercised by `shared_certifier_reuses_forms_across_two_shapes`
  and the Montgomery/CMUL/Barrett shared normal-form recovery tests; there is
  no target, modulus, register or atom-name literal in the generic module
  (`signed_product_module_has_no_target_modulus_or_register_literals`).

Actual targeted test run (one capped command; `free -g` recorded in
`free_before.txt`, available memory above the 3× rule for 16 GiB):

```text
tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline -j1 --no-fail-fast \
  --test t11_140_signed_product_recovery --test t11_139_shared_normal_forms \
  --test t11_139_counterexample_refinement

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=201960 rc=0 sampled_group_peak_rss_kb=26424 max_process_vmhwm_kb=26424 elapsed_s=0.248
```

The full committed source log is `targeted_tests.out` (72,046 bytes).

## 2. Counterexample-directed refinement distinction

`src/tools/arith_derive/conjecture_refinement.rs` keeps simulation outside
trust and distinguishes a disproved conjecture from an inconclusive weakening
attempt:

- `RefinementRefusal::NoWeakerRelationCertified { attempts, remaining,
  budget_exhausted }` records that bounded weakening produced no certified
  relation (`unweakenable_relation_is_refused_with_remaining_refusal`);
- `RefinementRefusal::UnsupportedConjecture { class, .. }` refuses shapes
  outside the three supported axes (`unsupported_conjecture_shape_is_refused`);
- `CounterexampleOutOfDomain`, `CounterexampleViolatesSemantics` and
  `CounterexampleDoesNotRefute` reject unusable witnesses
  (`counterexample_outside_the_domain_certifies_nothing`);
- a witness that satisfies a weakened relation pointwise never certifies it
  (`simulation_pointwise_satisfaction_never_certifies`);
- `ConjectureNotRefused` and `ConjectureRefusalMismatch` fail closed when the
  supplied refusal is not the actual verifier outcome
  (`conjecture_not_refused_and_refusal_mismatch_fail_closed`), and run
  `refinement_is_deterministic_and_repeatable` checks repeatability.

Every accepted refinement still carries exact `VerificationEvidence` and is
certified by the shared `MachineSemantics` verifier; the 12/0 test result above
is the current execution of that suite.

## 3. Prioritised capability census and measured evidence

`target/debug/coverage_frontier --root .` (actual output in
`coverage_frontier.out`) reports:

```text
coverage_frontier: total=898 accepted=287 unsupported=611 classified=611 capabilities=9
coverage_frontier: top_leverage=bound_derivation score=46.655556 direct=606
```

The top ranked entries from `research/axis-a/coverage-frontier.json`
(`priority_capabilities.json`; the report labels the leverage score
`heuristic_not_measured`, so this is a prioritisation, not a capability claim):

| Rank | Capability | Leverage score | Direct blocked | Transitive shared | Families | Ops |
|---:|---|---:|---:|---:|---:|---:|
| 1 | `bound_derivation` | 46.655556 | 606 | 608 | 114 | 49 |
| 2 | `relationship_discovery` | 29.950000 | 527 | 606 | 80 | 41 |
| 3 | `modular_reduction` | 26.504167 | 492 | 505 | 97 | 31 |
| 4 | `arithmetic_recognition` | 21.293333 | 470 | 608 | 94 | 35 |
| 5 | `certificate_construction` | 14.216667 | 263 | 263 | 51 | 29 |

`target/debug/semantic_coverage_metrics --root . --check` and
`target/debug/math_dependency_metrics --root . --check` both return RC 0:

```text
semantic_coverage_metrics: OK accepted=287 strict_self_contained=254
math_dependency_metrics: OK ... L_math=3.543210
```

Current capability census extracted from `semantic-coverage-metrics.json`
(`current_capability_census.json`): 287 accepted / 611 unsupported;
ARM 129 / x86 158; 243 generated / 44 transplanted; 137 structural / 78 ported
/ 72 mixed; 212 solver-free / 75 solver-assisted; 15 construction records;
254 strict self-contained / 33 pending repair. T11.140.4 adds the measured
cost boundary: exact linear certificate solving inside certificate replay is
the dominant CMUL cost (678.148 s of the p521_alt tactic's 679.296 s, 372
calls, per-call 23.12× p384_alt), which matches the heuristic ranking's
emphasis on certificate construction/relationship discovery while keeping the
heuristic label honest.

## 4. Acceptance and honest limits

- **Shared-representation integration:** present via signed-product forms in
  `normal_forms`/`relationship_discovery`, tested across shapes and families.
- **Refinement distinction:** present with typed refusal cases and 12/0 tests.
- **Prioritised capability census/measured evidence:** present with actual
  `coverage_frontier`, `semantic_coverage_metrics` and
  `math_dependency_metrics` outputs and the measured CMUL phase result.
- **Tests/receipt:** targeted tests 34/0 total (12 + 13 + 9) and full suite
  **581 targets, 4,801 passed, 0 failed, 9 ignored**
  (`research/receipts/t11_140_final_validation.md`).

Limits: the signed-product forms are certified representations, not yet wired
into the production emitter route (0 new emitted rows; exact blocker
`montgomery-karatsuba-no-vector-product` remains). The capability leverage
scores are labelled `heuristic_not_measured` and are not capability evidence;
they prioritise the next mechanism (bound derivation / relationship discovery
/ modular reduction) rather than prove an outcome. No new subsystem, no
routine-specific duplicate tactic and no protected-target access were added.
