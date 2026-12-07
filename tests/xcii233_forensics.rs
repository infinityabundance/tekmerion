//! XCII.233: the forensic residual-diagnosis ledger, replayed on XCII.8–9.
//!
//! These controls keep the exploration-plane ledger honest. They do not decide
//! whether any theorem is true; the trusted checker never reads this layer. The
//! final active test compares the committed `research/forensics/xcii8-9.json`
//! byte for byte with the deterministic serialisation. The ignored
//! `regenerate_the_xcii8_9_fixture` test is the only writer; run it explicitly
//! with `cargo test --test xcii233_forensics -- --ignored` after an intended
//! ledger change.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::forensics::{
    Assumption, AssumptionClass, AssumptionId, AssumptionUse, Defeater, DefeaterStatus, FactId,
    FailureClass, FailureClassRecord, ForensicLedger, ObligationId, RefutationScope,
    TransformationId, UniversalProofRef, UNIVERSAL_PROOF_EVIDENCE_PREFIX,
};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

const ASSUMPTION_ID: &str = "A-XCII8-FLAG-ELIM";
const MISSING_FLAG: &str = "D-XCII8-MISSING-FLAG";
const REPRESENTATION: &str = "D-XCII8-REPRESENTATION";
const DISPOSITION: &str = "D-XCII8-9-DISPOSITION";

const ROTATION_SEED_FACT: &str =
    "OF_4 = bit 8 (n_8) (the signed overflow of the word_shl-54 doubling is the rotation seed)";

/// The XCII.8–9 replay as a populated ledger.
///
/// The use says: `ACCUMULATE_ARITH_TAC`/`SUBST_ALL_TAC` required the rotation-seed
/// relationship for the remaining `s9` obligation, but retained only the linear
/// digit equation. The defecters separate the machine-defect hypothesis (refuted
/// by execution), the lost flag relationship (diagnosed), range insufficiency
/// (unknown), representation incompatibility (diagnosed), and the per-obligation
/// disposition (locally resolved, explicitly not universal).
fn xcii8_9_ledger() -> ForensicLedger {
    let mut ledger = ForensicLedger::new();

    ledger.add_assumption(Assumption {
        id: AssumptionId(ASSUMPTION_ID.into()),
        class: AssumptionClass::Implementation,
        statement: "eliminating the flag definition does not remove any relationship \
                    necessary for the remaining obligation (scope: ACCUMULATE_ARITH_TAC on \
                    the x86 non-alt P-521 triple)"
            .into(),
    });

    ledger
        .add_use(AssumptionUse {
            assumption: AssumptionId(ASSUMPTION_ID.into()),
            transformation: TransformationId("ACCUMULATE_ARITH_TAC/SUBST_ALL_TAC".into()),
            obligation: ObligationId(
                "x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT/residual-s9".into(),
            ),
            context: "x86 non-alt P-521 tripling; dual-carry adcx/adox seed; BITBLAST_THEN".into(),
            required_facts: vec![
                FactId(ROTATION_SEED_FACT.into()),
                FactId("carry_s9 is constrained by the seed OF_4".into()),
            ],
            retained_facts: vec![FactId(
                "linear digit equation for s9 with the uninterpreted bitval(ival ...) atom".into(),
            )],
            discarded_facts: vec![
                FactId(ROTATION_SEED_FACT.into()),
                FactId(
                    "(2^64 <= A) <=> carry_s9 (the flag equivalence SUBST_ALL_TAC discards)".into(),
                ),
            ],
        })
        .expect("the XCII.8 use names a declared assumption");

    // The machine is correct on the countermodel input; the residual is an
    // under-constrained abstraction. The evidence is a concrete execution, so
    // Refuted is permitted.
    ledger.add_defeater(Defeater {
        id: "D-XCII8-MACHINE-DEFECT".into(),
        claim: "the residual failure is a machine-code defect in bignum_triple_p521".into(),
        status: DefeaterStatus::Open,
        evidence: vec![
            "concrete execution of bignum_triple_p521.o on the countermodel input returns \
             3n mod p (research/receipts/xcii8-x86-p521-triple.md, section 3)"
                .into(),
        ],
        scope: "the specific countermodel input; not a claim about every input".into(),
    });
    ledger
        .transition("D-XCII8-MACHINE-DEFECT", DefeaterStatus::Refuted)
        .expect("concrete execution refutes a defect hypothesis");

    // Failure class 1: semantic dependency loss.
    ledger.add_defeater(Defeater {
        id: MISSING_FLAG.into(),
        claim: "the abstraction lost the relation between the signed-overflow flag and \
                bit 8 of the top limb, leaving the seed carry unconstrained"
            .into(),
        status: DefeaterStatus::Open,
        evidence: vec![
            "OF_4 is the signed overflow of the shl-54/add doubling and equals bit 8 of n_8; \
             supplying E <=> bit 8 n_8 made PROBE_ROTATION_BIT close \
             (research/receipts/xcii8-x86-p521-triple.md, sections 4-5)"
                .into(),
        ],
        scope: "failure-class: semantic-dependency-loss; one obligation".into(),
    });
    ledger
        .transition(MISSING_FLAG, DefeaterStatus::Diagnosed)
        .expect("the missing flag relation is diagnosed, not merely open");

    // The range-insufficiency hypothesis is not established. It stays explicitly
    // Unknown rather than being promoted to a diagnosis.
    ledger.add_defeater(Defeater {
        id: "D-XCII8-RANGE-INSUFFICIENCY".into(),
        claim: "range insufficiency alone explains the free rotation seed".into(),
        status: DefeaterStatus::Open,
        evidence: Vec::new(),
        scope: "not established; the guard val n < 2^9 appears available to the seeded route"
            .into(),
    });
    ledger
        .transition("D-XCII8-RANGE-INSUFFICIENCY", DefeaterStatus::Unknown)
        .expect("unknown needs no evidence");

    // Failure class 2: representation incompatibility. The equivalent arithmetic
    // expression still failed, so the loss cannot be repaired by algebra alone.
    ledger.add_defeater(Defeater {
        id: REPRESENTATION.into(),
        claim: "the backend can interpret the signed-overflow relation once it is written \
                as an equivalent arithmetic expression"
            .into(),
        status: DefeaterStatus::Open,
        evidence: vec![
            "the equivalent form 1 - bitval(bit 8 n_8) via BITVAL_NOT stayed SAT even with \
             TEKMERION_SLICE_CONTROL=full; only the ~(bit 8 n_8) form, which leaves a \
             reducible boolean, closed (research/receipts/xcii9-x86-p521-triple-close.md, \
             section 2)"
                .into(),
        ],
        scope: "failure-class: representation-incompatibility; one obligation".into(),
    });
    ledger
        .transition(REPRESENTATION, DefeaterStatus::Diagnosed)
        .expect("the representation mismatch is diagnosed");

    // Disposition: one obligation closed by the seeded route. This is not a
    // universal discharge and does not prove the compiler assumption was the
    // unique root cause.
    ledger.add_defeater(Defeater {
        id: DISPOSITION.into(),
        claim: "the XCII.8 residual obligation is closed by the rotation-seed route".into(),
        status: DefeaterStatus::Open,
        evidence: vec!["the unmodified official evaluator (emit_x86) returns OK \
             (research/receipts/xcii9-x86-p521-triple-close.md, section 4)"
            .into()],
        scope: "obligation x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT only; \
                not UniversallyDischarged; the compiler assumption is not proven the unique \
                root cause"
            .into(),
    });
    ledger
        .transition(DISPOSITION, DefeaterStatus::LocallyResolved)
        .expect("a repaired obligation is locally resolved");

    ledger.add_failure_class(FailureClassRecord {
        class: FailureClass::SemanticDependencyLoss,
        defeater: MISSING_FLAG.into(),
        description: "the abstraction retained the linear digit equation but not the \
                      signed-overflow relation that ties the seed carry to bit 8 of the top limb"
            .into(),
    });
    ledger.add_failure_class(FailureClassRecord {
        class: FailureClass::RepresentationIncompatibility,
        defeater: REPRESENTATION.into(),
        description: "BITBLAST_THEN cannot interpret ival; an equivalent arithmetic form still \
                      stayed SAT, so the failure is representational as well as semantic"
            .into(),
    });

    ledger
}

#[test]
fn a_use_with_an_unknown_assumption_is_refused() {
    let mut ledger = ForensicLedger::new();
    let orphan = AssumptionUse {
        assumption: AssumptionId("A-NOT-DECLARED".into()),
        transformation: TransformationId("T".into()),
        obligation: ObligationId("O".into()),
        context: "C".into(),
        required_facts: vec![FactId("F".into())],
        retained_facts: Vec::new(),
        discarded_facts: Vec::new(),
    };
    let error = ledger
        .add_use(orphan)
        .expect_err("a use naming an undeclared assumption must be refused");
    assert!(
        error.contains("A-NOT-DECLARED"),
        "the refusal must name the unknown id: {error}"
    );
}

#[test]
fn trace_unavailable_finds_the_lost_flag_relationship() {
    let ledger = xcii8_9_ledger();
    let traced = ledger.trace_unavailable(&FactId(ROTATION_SEED_FACT.into()));
    assert_eq!(
        traced.len(),
        1,
        "exactly the XCII.8 use lost the seed relation"
    );
    let lost = traced[0];
    assert!(
        lost.transformation.0.contains("ACCUMULATE_ARITH_TAC"),
        "the transformation must be the accumulation tactic: {}",
        lost.transformation.0
    );
    assert!(
        lost.obligation.0.contains("BIGNUM_TRIPLE_P521_CORRECT"),
        "the trace must name the P-521 obligation: {}",
        lost.obligation.0
    );
    assert!(
        lost.required_facts
            .iter()
            .any(|f| f.0 == ROTATION_SEED_FACT),
        "the seed relation is required"
    );
    assert!(
        !lost
            .retained_facts
            .iter()
            .any(|f| f.0 == ROTATION_SEED_FACT),
        "the seed relation was not retained"
    );
    assert!(
        lost.discarded_facts
            .iter()
            .any(|f| f.0 == ROTATION_SEED_FACT),
        "the discard is documented; documentation is not preservation"
    );
}

#[test]
fn a_local_repair_cannot_discharge_universally() {
    let mut ledger = xcii8_9_ledger();
    let error = ledger
        .transition(DISPOSITION, DefeaterStatus::UniversallyDischarged)
        .expect_err("a local repair must not discharge a universal assumption");
    assert!(
        error.contains("universal-proof"),
        "the refusal must name the missing evidence class: {error}"
    );
    assert_eq!(
        ledger.defeater(DISPOSITION).map(|d| d.status),
        Some(DefeaterStatus::LocallyResolved),
        "a refused transition must leave the status unchanged"
    );

    // The gate is not a blanket refusal, but the universal status is reachable
    // only through the typed path: a complete `UniversalProofRef` is required.
    let mut universal = ForensicLedger::new();
    universal.add_defeater(Defeater {
        id: "D-UNIVERSAL".into(),
        claim: "the relation holds for every input".into(),
        status: DefeaterStatus::Open,
        evidence: Vec::new(),
        scope: "theorem statement scoped to the cited universal proof".into(),
    });
    let proof = UniversalProofRef::new(
        "HOL Light: rotation_seed_universal",
        "OF_4 = bit 8 n_8 for every input in the cited context",
        "kernel-checked HOL Light, hyps=0",
        "research/receipts/example-certificate.sha256",
    );
    universal
        .discharge_universally("D-UNIVERSAL", &proof)
        .expect("a complete typed proof reference permits universal discharge");
    assert_eq!(
        universal.defeater("D-UNIVERSAL").map(|d| d.status),
        Some(DefeaterStatus::UniversallyDischarged)
    );
    assert!(
        universal
            .defeater("D-UNIVERSAL")
            .expect("the discharged defeater")
            .evidence
            .iter()
            .any(|e| e
                .starts_with("universal-proof-ref: theorem=HOL Light: rotation_seed_universal")),
        "the typed reference is appended as one deterministic evidence line"
    );
}

#[test]
fn a_bare_prefix_cannot_discharge_and_a_partial_reference_is_refused() {
    // Evidence that merely begins with the typed prefix no longer suffices:
    // transition never reaches the universal status.
    let mut bare = ForensicLedger::new();
    bare.add_defeater(Defeater {
        id: "D-BARE-PREFIX".into(),
        claim: "c".into(),
        status: DefeaterStatus::Open,
        evidence: vec![format!(
            "{UNIVERSAL_PROOF_EVIDENCE_PREFIX} a kernel-checked theorem"
        )],
        scope: "one obligation".into(),
    });
    let error = bare
        .transition("D-BARE-PREFIX", DefeaterStatus::UniversallyDischarged)
        .expect_err("a bare prefix must not discharge universally");
    assert!(
        error.contains("universal-proof"),
        "the refusal names the typed path: {error}"
    );
    assert_eq!(
        bare.defeater("D-BARE-PREFIX").map(|d| d.status),
        Some(DefeaterStatus::Open),
        "a refused transition leaves the status unchanged"
    );

    // A typed reference with an empty certificate is refused, naming the field.
    let mut partial = ForensicLedger::new();
    partial.add_defeater(Defeater {
        id: "D-PARTIAL".into(),
        claim: "c".into(),
        status: DefeaterStatus::Open,
        evidence: Vec::new(),
        scope: "one obligation".into(),
    });
    let incomplete = UniversalProofRef::new("t", "s", "ctx", "   ");
    let error = partial
        .discharge_universally("D-PARTIAL", &incomplete)
        .expect_err("an empty certificate must be refused");
    assert!(
        error.contains("certificate"),
        "the refusal names the missing field: {error}"
    );
    assert_eq!(
        partial.defeater("D-PARTIAL").map(|d| d.status),
        Some(DefeaterStatus::Open),
        "an invalid reference changes nothing"
    );
}

#[test]
fn deep_trace_follows_equivalences_and_reports_derivability() {
    const SYNONYM: &str = "OF_4 = bit 8 (n_8) [equivalent representation]";
    let fact = FactId(ROTATION_SEED_FACT.into());
    let synonym = FactId(SYNONYM.into());
    let equivalences = vec![(fact.clone(), synonym.clone())];

    let mut ledger = xcii8_9_ledger();
    let baseline = ledger.trace_unavailable_deep(&fact, &equivalences);
    assert_eq!(baseline.direct.len(), 1, "direct mirrors trace_unavailable");
    assert!(
        baseline.through_equivalents.is_empty(),
        "no use requires the synonym yet"
    );
    assert!(
        baseline.retained_elsewhere.is_empty(),
        "the seed is retained nowhere"
    );
    assert!(
        !baseline.derivable,
        "a fact retained nowhere is not derivable"
    );

    // A use that needs the synonym but does not retain it is found through the
    // equivalence, while direct remains unchanged.
    ledger
        .add_use(AssumptionUse {
            assumption: AssumptionId(ASSUMPTION_ID.into()),
            transformation: TransformationId("SYNONYM-REQUIRING-USE".into()),
            obligation: ObligationId("residual-s9-synonym".into()),
            context: "synonym representation".into(),
            required_facts: vec![synonym.clone()],
            retained_facts: Vec::new(),
            discarded_facts: Vec::new(),
        })
        .expect("the synonym use names a declared assumption");

    let deeper = ledger.trace_unavailable_deep(&fact, &equivalences);
    assert_eq!(
        deeper.direct.len(),
        1,
        "direct is still only the direct loss"
    );
    assert_eq!(
        deeper.through_equivalents.len(),
        1,
        "the equivalent fact is traced through"
    );
    assert_eq!(
        deeper.through_equivalents[0].0, synonym,
        "the matched equivalent fact is recorded"
    );
    assert_eq!(
        deeper.through_equivalents[0].1.transformation.0,
        "SYNONYM-REQUIRING-USE"
    );
    assert!(!deeper.derivable, "requiring the fact is not retaining it");

    // A use that retains the synonym elsewhere makes the relationship derivable.
    ledger
        .add_use(AssumptionUse {
            assumption: AssumptionId(ASSUMPTION_ID.into()),
            transformation: TransformationId("SYNONYM-RETAINING-USE".into()),
            obligation: ObligationId("residual-s9-synonym-retained".into()),
            context: "synonym representation retained".into(),
            required_facts: Vec::new(),
            retained_facts: vec![synonym.clone()],
            discarded_facts: Vec::new(),
        })
        .expect("the retaining use names a declared assumption");

    let derivable = ledger.trace_unavailable_deep(&fact, &equivalences);
    assert!(
        derivable
            .retained_elsewhere
            .iter()
            .any(|u| u.transformation.0 == "SYNONYM-RETAINING-USE"),
        "a retaining use makes the relationship available elsewhere"
    );
    assert!(
        derivable.derivable,
        "a fact retained through an equivalent is derivable"
    );
}

#[test]
fn refutation_is_local_and_countermodel_scoped() {
    // A universal refutation is refused outright: a concrete execution cannot
    // establish universal machine correctness.
    let mut ledger = xcii8_9_ledger();
    let error = ledger
        .refute_locally(
            "D-XCII8-MACHINE-DEFECT",
            "the countermodel input",
            RefutationScope::Universal,
        )
        .expect_err("a concrete execution cannot establish universal correctness");
    assert!(
        error.to_lowercase().contains("universal"),
        "the refusal explains the scope: {error}"
    );

    // An empty countermodel is refused.
    assert!(
        ledger
            .refute_locally(
                "D-XCII8-MACHINE-DEFECT",
                "   ",
                RefutationScope::SpecificCountermodel,
            )
            .is_err(),
        "an empty countermodel is not on record"
    );

    // A countermodel that is not in the evidence is refused.
    assert!(
        ledger
            .refute_locally(
                "D-XCII8-MACHINE-DEFECT",
                "an input that was never executed",
                RefutationScope::SpecificCountermodel,
            )
            .is_err(),
        "the countermodel must be on record in the evidence"
    );

    // A specific countermodel that is on record is accepted.
    let mut local = ForensicLedger::new();
    local.add_defeater(Defeater {
        id: "D-LOCAL".into(),
        claim: "the routine is wrong on every input".into(),
        status: DefeaterStatus::Open,
        evidence: vec!["concrete execution on input x=3 returned the wrong value".into()],
        scope: "the specific countermodel input x=3; not a claim about every input".into(),
    });
    local
        .refute_locally("D-LOCAL", "x=3", RefutationScope::SpecificCountermodel)
        .expect("a countermodel on record permits a specific refutation");
    assert_eq!(
        local.defeater("D-LOCAL").map(|d| d.status),
        Some(DefeaterStatus::Refuted)
    );

    // A globally-scoped defeater cannot reach Refuted through transition.
    let mut global = ForensicLedger::new();
    global.add_defeater(Defeater {
        id: "D-GLOBAL".into(),
        claim: "the formula holds for all inputs".into(),
        status: DefeaterStatus::Open,
        evidence: vec!["some execution evidence".into()],
        scope: "the formula holds for all inputs".into(),
    });
    let error = global
        .transition("D-GLOBAL", DefeaterStatus::Refuted)
        .expect_err("a global scope cannot be refuted by one execution");
    assert!(
        error.contains("countermodel"),
        "the refusal points to a local countermodel: {error}"
    );
    assert_eq!(
        global.defeater("D-GLOBAL").map(|d| d.status),
        Some(DefeaterStatus::Open),
        "a refused refutation leaves the status unchanged"
    );
}

#[test]
fn refuted_requires_evidence_and_stale_does_not() {
    let mut ledger = ForensicLedger::new();
    ledger.add_defeater(Defeater {
        id: "D-BARE".into(),
        claim: "c".into(),
        status: DefeaterStatus::Open,
        evidence: Vec::new(),
        scope: "s".into(),
    });
    assert!(
        ledger
            .transition("D-BARE", DefeaterStatus::Refuted)
            .is_err(),
        "Refuted without evidence must be refused"
    );
    ledger
        .transition("D-BARE", DefeaterStatus::Stale)
        .expect("Stale is reachable without evidence");
    assert_eq!(
        ledger.defeater("D-BARE").map(|d| d.status),
        Some(DefeaterStatus::Stale)
    );
}

#[test]
fn the_two_failure_classes_are_distinct() {
    let ledger = xcii8_9_ledger();
    let semantic = ledger
        .defeater(MISSING_FLAG)
        .expect("missing-flag defeater");
    let representation = ledger
        .defeater(REPRESENTATION)
        .expect("representation defeater");
    assert_ne!(semantic.id, representation.id);
    assert!(
        semantic.scope.contains("semantic-dependency-loss"),
        "the lost relation is a semantic dependency loss: {}",
        semantic.scope
    );
    assert!(
        representation
            .scope
            .contains("representation-incompatibility"),
        "the backend mismatch is a representation incompatibility: {}",
        representation.scope
    );

    let classes = ledger.failure_classes();
    assert_eq!(
        classes.len(),
        2,
        "both failure classes are recorded separately"
    );
    assert_eq!(classes[0].class, FailureClass::SemanticDependencyLoss);
    assert_eq!(classes[0].defeater, MISSING_FLAG);
    assert_eq!(
        classes[1].class,
        FailureClass::RepresentationIncompatibility
    );
    assert_eq!(classes[1].defeater, REPRESENTATION);
    assert_ne!(classes[0].class, classes[1].class);
}

#[test]
fn the_ledger_is_deterministic() {
    let first = xcii8_9_ledger().render_json();
    let second = xcii8_9_ledger().render_json();
    assert_eq!(
        first, second,
        "two serialisations of the same ledger differ"
    );

    let path = repo().join("research/forensics/xcii8-9.json");
    let committed = fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "read {}: {e}; regenerate with \
             `cargo test --test xcii233_forensics -- --ignored`",
            path.display()
        )
    });
    assert_eq!(
        committed, first,
        "the committed XCII.8-9 fixture does not match the deterministic ledger"
    );
}

/// The fixture generator. It is ignored by default so an ordinary test run can
/// never rewrite the expected bytes; it is the only writer of the committed file.
#[test]
#[ignore = "fixture bootstrap: run only to regenerate research/forensics/xcii8-9.json"]
fn regenerate_the_xcii8_9_fixture() {
    let path = repo().join("research/forensics/xcii8-9.json");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create research/forensics");
    }
    fs::write(&path, xcii8_9_ledger().render_json().as_bytes())
        .expect("write the XCII.8-9 fixture");
}
