# T11.141.7 — Closed-loop autonomous discovery and unassessed candidates: bounded status, tests and exact next obstruction

- **Date (Coordinated Universal Time, UTC):** 2026-12-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging`, `ee49e2c539f594947aca83883bfa7d1f83f81351` plus pre-existing working-tree changes for T11.141.3/.4/.5 and two pre-existing untracked files; none of that work was modified, and the two untracked files were not read.
- **Task:** T11.141.7 — advance closed-loop autonomous discovery and the unassessed-candidate assessment; this receipt records the current measured machinery and isolates the exact next missing mechanism rather than claiming broad discovery completion.
- **Status:** audit + bounded test receipt. No git write operation, no branch change, no push; no source, test, documentation, TODO, decision, coverage, admission, ledger, reserve, observation, expected-statement or artifact-binding file was edited.
- **Write set:** this receipt and `research/receipts/t11_141_7_autonomous_discovery_measurements/`. Every written blob is below 8,388,608 bytes.
- **Measurements:** `research/receipts/t11_141_7_autonomous_discovery_measurements/` (`free_g_before.txt`, `free_g_before_tests.txt`, `free_g_before_theory_tests.txt`, `discovery_tests.txt`, `theory_and_search_tests.txt`, `discovery_report_metrics.txt`, `discovery_mechanism_extracts.txt`, `production_call_evidence.txt`).

**Abbreviations:** ARM means Advanced RISC Machine; HOL means Higher Order Logic; JSON means JavaScript Object Notation; SHA-256 means Secure Hash Algorithm 256-bit; TSV means tab-separated values; UTC means Coordinated Universal Time; x86 means the Intel x86-64 instruction set family. In this receipt "residual-directed discovery (DSFB)" is written out at first use.

## 0. Compliance and resource record

- **No Python.** No Python interpreter was executed for any inspection, edit, build, test or measurement, and no `.py` file was edited.
- **No protected/held-out access.** No protected target, proof tree, sealed outcome, reserve or coverage/admission ledger was read or edited. The candidate assessment referenced below is the metadata-only audit already committed as `research/receipts/t11_141_4_protected_population_audit.md`; this task performed no new target access, emission, probe or kernel run.
- **Memory preflight (`AGENTS.md` §7a).** `free -g` reported available 41 GiB before the test runs (`free_g_before_tests.txt`, `free_g_before_theory_tests.txt`). The 16 GiB default would be refused by the mandatory three-times preflight (it requires 48 GiB available); no 16 GiB run was requested. The targeted tests ran under `tools/cap_cargo.sh --timeout 900 8G` and `--timeout 600 8G` with preflight `available_gb=41 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0`. No cap override was used. Tests ran one at a time.
- **Build profile.** The runs used process-local `CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8` (the pre-existing T11.141.3 note records that otherwise the development build can hit LLVM OOM under a 8–10 GiB cap); `Cargo.toml` was not edited.

## 1. What the discovery machinery currently does

### 1.1 Typed relationship discovery and exact certification

`src/tools/arith_derive/relationship_discovery.rs` defines the typed relationship candidate classes (`Unit`, `Equality`, `AffineConservation`, `Bounds`, `Congruence`, `ProductDecomposition`, `InductiveRecurrence`, `CarryBound`, `MaskMeaning`, `SignedProduct`). A candidate is never adopted from syntax alone: it is translated to an exact rational linear relation where faithful, checked against caller-supplied `MachineSemantics` facts by the exact linear-span finder, and ranked by the exact obstruction effect `r^T v` at each step (`discover_relationships_with_verifier`, line 1264). Candidates with `r^T v = 0` are recorded as not selected; selected certified relations are added one at a time and the obstruction is recomputed; the selected set is reduced by a deterministic minimal-deletion pass. Non-linear or uncertified classes return explicit typed refusals (`NeedsNonnegativityWitness`, `NonlinearTerm`, `UncertifiedRecurrence`, `NeedsQuotientWitness`).

`generate_candidates_from_semantics` (line 1568) derives candidate equality, unit, carry-bound/affine and three-atom congruence relations from the supplied `MachineSemantics` facts; `discover_relationships_from_semantics` (line 1697) runs the verifier over those candidates. It does **not** parse raw assembly or derive facts from a decoded machine transition; the caller must supply the semantics facts and nonnegativity witnesses. First-class `MaskMeaning` and `SignedProduct` candidates are likewise supplied or constructed by a caller/front end rather than discovered from raw code.

### 1.2 Certified normal forms and signed-product forms

`src/tools/arith_derive/normal_forms.rs` provides shared certified normal forms (`QuotientApproximation`, `ResidualBound`, `ModularCongruenceForm`, `ConditionalCorrectionForm`, `MaskMeaning`) through `certify_normal_form` (line 2212), reusing the same exact linear-span certificate finder and supplied nonnegativity witnesses. Front ends consume existing checked `MontConstruction`, decoded CMUL roles or a checked `BarrettCertificate`; they do not synthesize a new routine from assembly.

`src/tools/arith_derive/signed_product.rs` provides `ConditionalNegationForm`, `SignedDifferenceForm`, `SignedProductForm` and `KaratsubaReconstructionForm`, with `certify_signed_product` (line 1482), `recover_signed_product_forms` (line 1867) and `verify_signed_product_candidate` (line 1918). The exact polynomial/ring identities and linear-span relations are certified; sign bits remain integer 0/1 variables and nonnegativity witnesses are supplied, not inferred.

The current pre-existing working-tree `src/tools/shape.rs` (SHA-256 `3a643747a0b03cfb5648bb9041b4951091d12c2c0a200eefb2851d335d6e7091`, source of the pre-existing T11.141.3 work, not modified here) calls `certify_signed_product_forms` (line 4214) from the recognizer. That function constructs `MachineSemantics` from `karatsuba.relations()` and `signed_product_witnesses(prefix, &product)` (lines 4309–4315), then calls `recover_signed_product_forms`. In other words, the recognizer grounds decoded operand/product roles and runs the shared algebraic certifier to produce a reconstruction summary, but the semantics facts passed to the certifier are the form's own expected relations plus supplied witnesses, not decoded machine-transition consequences. `src/tools/emit.rs` (current SHA-256 `78563963e5b2dc239ed482901a88092c4944642c83d81ce0adb085be60c507ba`) consumes `plan.reconstruction` for the scalar route, but no production caller invokes `discover_relationships_from_semantics`, `refine_failed_candidate` or `refine_refused_decision` (`production_call_evidence.txt` shows the only non-definition call sites are the wrappers in `src/tools/arith_derive/defect.rs` and re-exports in `mod.rs`).

The pre-existing T11.141.3 receipt (`research/receipts/t11_141_3_scalar_karatsuba_production.md`, not modified here) records the empirical kernel outcome: both permitted unoptimised P256 targets emit tactics that simulate the object slice and leave one explicit residual goal (`outcome=Residual`, `verified_close=false`); an exploratory `DESUM_RULE` tail failed at the `t < 2 * p_256` bound branch (`Failure("NO_TAC")`). That is a measured construction outcome, not a closure claim.

### 1.3 Counterexample-directed refinement

`src/tools/arith_derive/conjecture_refinement.rs` refines a refused `RelationshipCandidate` along three bounded weakening axes: word-width congruence, carry-difference with a bounded carry, and conditional/guarded relations. A `CounterexampleWitness` is outside trust: it must validate against the supplied exact semantics (all required atoms assigned, bounded absolute values, facts and nonnegativity witnesses hold, failed relation nonzero) and can guide ordering/pruning, but it never certifies anything. Every accepted refinement carries the exact `VerificationEvidence` from the same verifier. `refine_failed_candidate` (line 1299), `refine_refused_decision` (line 1373) and `DiscoveredRelationships::refine_refused_candidate` form the discovery/decision adapter.

The adapter is tested but has no production caller outside the definitions/tests (`production_call_evidence.txt`). There is no pipeline from a captured kernel residual or decoded-code failure to a candidate refusal, a validated counterexample witness, refinement, and a recorded construction decision.

### 1.4 Theory exploration and measurable-progress search

`src/tools/theory_exploration.rs` anti-unifies committed real branch-dump rows and real elimination-combination files with exact integer arithmetic and SHA-256 provenance, and reports a generic induction check. The committed T11.136.12 report (`research/receipts/t11_136_12_theory_exploration_real_rows_measurements/theory_exploration_report.json`, SHA-256 `8732128597ce2b425cea384930fb8a48ec56de7af22ce0d8ed1e4e153c7a9650`) records the following actual values (`discovery_report_metrics.txt`):

- real-row corpus: 5,162 dump-row instances, 114 elimination-combination instances, 777 carry-row-family instances, 2,492 rows with a `2^64` coefficient, 17 distinct programs, 17 distinct dump digests and 8 distinct combination digests, with all terms exact integers;
- 16 constructed fixture certificates are kept separate and labelled `generalised_from_constructed_examples`, not discovered from real branch rows; the report has 2 discovery-log entries;
- the `weighted_carry_telescope` capability is explicitly labelled `generalised_from_constructed_examples`, and the HOL replay blocker is recorded with `status="open"`, `kernel_theorem_claimed=false`: the native generic base/step induction check is exact symbolic linear algebra, not a HOL Light kernel theorem.

`src/tools/theory_exploration.rs` does not feed a construction decision. `progress_search` (`research/receipts/t11_136_12_theory_exploration_real_rows_measurements/progress_search_report.json`, SHA-256 `d002aa044edb12e6a6ee93056031d8e4ff2be9ad2d6d2fea492fd445cc8a85e3`) reports on synthetic weighted-carry telescope tasks, with the report's own blockers: sealed-closure transfer is not measured (protected probing is forbidden; only the synthetic `sub_borrow_conservation` fixture was transferred), the prototype is not wired into the OCaml/HOL Light verdict path, and its lemma is generalised from constructed fixtures rather than discovered from real branch rows.

### 1.5 The residual feedback loop and residual-directed discovery (DSFB)

`src/tools/closed_loop.rs` is a generic bounded residual feedback loop: attempt with a candidate, capture the exact kernel residual, feed it to discovery, retry, and record every attempt in a `Trajectory`; it never decides proof closure. Its only production-style driver is `src/bin/residual_loop.rs`, which is an acceptance-path adapter for the emitter's truth-preserving invariant conjuncts (`TEKMERION_LOOP_CONJUNCTS`), not for relationship-discovery candidates, normal forms, signed-product forms or conjecture refinement (`production_call_evidence.txt`: the only call sites are `src/bin/residual_loop.rs` and a unit test in `src/tools/residual.rs`).

`src/tools/dev_dsfb_discovery_discovery.rs` is a native port of the residual-directed discovery (DSFB) specification-level prototype. It reads a content-addressed failure store and committed manifests, uses a hard-coded rule library and identity certificates, and validates certificate paths; it does not import `relationship_discovery`, `normal_forms`, `signed_product`, `conjecture_refinement` or the exact linear certificate verifier (`production_call_evidence.txt`). It is a development replay over a known variant population, not a closed discovery-to-construction loop.

The committed matched-baseline ablation `research/receipts/xcii289-madd-dsfb-ablation.md` is negative: on `arm.bignum_madd.BIGNUM_MADD_CORRECT` both arms close the theorem, the discovered-ledger arm consumes 7,318,388 primitive inferences versus 7,318,304 for the matched baseline (84 more), so the discovered P3 ledger is not causally necessary for that close. There is no corresponding matched on/off ablation for relationship discovery, normal forms, signed-product recovery or counterexample refinement.

## 2. Actual tests run (all passed)

All tests ran through `tools/cap_cargo.sh` under the compliant 8G cap; full logs are in the measurement directory.

Targeted discovery suites (`discovery_tests.txt`):

```text
t11_139_counterexample_refinement: 12 passed; 0 failed
t11_139_shared_normal_forms: 13 passed; 0 failed
t11_140_signed_product_recovery: 9 passed; 0 failed
cap.sh: group=1931143 rc=0 sampled_group_peak_rss_kb=225456 max_process_vmhwm_kb=257336 elapsed_s=0.979
```

The three suites therefore report 12 passed, 13 passed and 9 passed tests (34 total), with zero failures.

Theory-exploration and progress-search suites (`theory_and_search_tests.txt`):

```text
t11_127_progress_search: 3 passed; 0 failed
t11_127_theory_exploration: 6 passed; 0 failed
cap.sh: group=1931618 rc=0 sampled_group_peak_rss_kb=276624 max_process_vmhwm_kb=239532 elapsed_s=1.567
```

## 3. Independent candidate assessment (metadata-only)

This task performed no new target assessment and no target access. The independent metadata-only audit in `research/receipts/t11_141_4_protected_population_audit.md` is linked as the candidate assessment. Its actual findings, derived from committed receipts/manifests/ledgers only, are:

- 18 proposed targets: 0 protected-clean, 1 development-exposed (`x86.bignum_modifier.BIGNUM_MODIFIER_CORRECT`), 17 unknown; all 18 are currently `unsupported`.
- 57-row cleanest pool: 0 protected-clean, 1 development-exposed, 56 unknown; all 57 are currently `unsupported`.
- 162-row policy pool: 0 protected-clean, 50 development-exposed, 10 proof-exposed, 9 previously-evaluated, 112 unknown (flags are not mutually exclusive), with 1 `official_accepted` and 161 `unsupported`; the single accepted row is `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT`.

The exact blocker is the absence of positive evidence of continuous protection and the presence of exposure/unknown history: none of those pools contains a protected-clean or eligible blind candidate, and absence of an exposure record is not proof of non-exposure. No protected implementation information was exposed in this assessment; no sealed reserve, holdout marker or proof file was touched. The current honest shortfall is 18 of 18 proposed targets not protected-clean (and similarly for the larger pools as recorded in T11.141.4).

## 4. Exact next missing mechanism / obstruction

The discovery mathematics is implemented and tested, but the closed loop into measured construction decisions is not wired:

1. **Production wiring of discovery and refinement is missing.** `discover_relationships_from_semantics`, `DiscoveredRelationships::refine_refused_candidate` and `refine_refused_decision` have no production caller outside `defect.rs` wrappers/tests. The current `shape.rs` signed-product recognizer passes `karatsuba.relations()` and supplied nonnegativity witnesses into `MachineSemantics` rather than deriving those facts from decoded machine transitions or a captured residual. The exact next work is a decoded-transition/residual-to-`MachineSemantics` builder that: extracts exact step equations and their ranges; derives candidate relations with `generate_candidates_from_semantics`; when a candidate is refused, obtains a validated bounded counterexample witness and calls `refine_refused_candidate`; and records the candidate disposition, eliminated decisions and certified evidence in a deterministic plan consumed by the emitter. Until that exists, discovery cannot change a construction decision.
2. **Residual-directed discovery (DSFB) wiring and ablation are missing.** The residual-directed discovery (DSFB) prototype is separate from the exact certifier and construction path, and the only matched ablation (XCII.289) is negative on `madd`; there is no matched discovery-on/off ablation for the relationship/normal-form/signed-product/refinement layer, no per-target intervention count and no invariant ledger joining `closed_loop` to the decoded-code/relationship pipeline (the T11.127.15 blocker recorded in `research/receipts/t11_125_127_128_completion_audit.md` remains).
3. **Theory exploration is not kernel-grounded and not wired.** Its 5,276 real row instances are a finite committed corpus, not an unseen population; the generic induction schema has no HOL Light replay theorem (`hol_replay_blocker.status = open`), and progress-search transfer is limited to a synthetic unseen family with the report's own blockers. The next formal obligation is a stock-HOL proof of the base and symbolic step implication before any lemma can be treated as a kernel theorem.
4. **Independent candidate assessment has no eligible blind candidate.** All assessed pools report 0 protected-clean rows; the only accepted row and the development/proof-exposed rows are ineligible as blind candidates. Obtaining a fresh independent candidate population requires an independently selected, unexposed population outside the development agent's authority; this task cannot manufacture or probe one.

## 5. Honest limits

- This receipt proves no new discovery capability and changes no coverage, admission, ledger or construction output. The tested discovery and refinement modules are existing production-library code; the tests confirm their current documented behaviour and exact certification/refusal controls.
- The measured numbers are from the committed T11.136.12 report files and the tests executed here; the real-row corpus is finite and committed, and no sealed or protected target was probed.
- The pre-existing T11.141.3 working-tree changes in `src/tools/shape.rs`/`emit.rs` were read for status only and not modified; its kernel residual outcome is cited as prior evidence, not re-run by this task.
- The candidate assessment is metadata-only and creates no new permission to access protected implementation information.
