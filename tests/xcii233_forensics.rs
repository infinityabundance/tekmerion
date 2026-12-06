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
    FailureClass, FailureClassRecord, ForensicLedger, ObligationId, TransformationId,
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

    // The gate is not a blanket refusal: a defeater whose evidence cites an
    // independent universal proof can be discharged.
    let mut universal = ForensicLedger::new();
    universal.add_defeater(Defeater {
        id: "D-UNIVERSAL".into(),
        claim: "the relation holds for every input".into(),
        status: DefeaterStatus::Open,
        evidence: vec![
            "universal-proof: a kernel-checked HOL Light theorem with hyps=0 over all inputs"
                .into(),
        ],
        scope: "all inputs".into(),
    });
    universal
        .transition("D-UNIVERSAL", DefeaterStatus::UniversallyDischarged)
        .expect("evidence naming an independent universal proof permits discharge");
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
