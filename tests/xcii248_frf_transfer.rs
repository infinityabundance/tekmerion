//! XCII.248: the first live FRF transfer experiment, replayed on the `madd`
//! obstruction against the historical XCII.8 ledger.
//!
//! This is development-exposed exploration-plane data. It is **not** sealed, and
//! nothing here is a kernel claim; the trusted checker never reads this layer.
//!
//! The reviewer's hypothesis was that XCII.8 (P-521 signed-overflow: `b_0`
//! disconnected from `bit_8(n_8)`) and the live `madd` obstruction (the carry
//! `c_2` disconnected from `B <= l0 + z_i`) share the coarse FRF signature
//! "disconnected arithmetic boundary variable", so the historical repair
//! (supply the missing equivalence) should transfer. The tree says otherwise:
//! XCII.242 instrumented the close unguarded and found the failing step `n2`
//! was a *type under-constraint* (`sum_s2 : ?word`), fixed by pinning
//! `(sum_s2:int64)`; the carry equivalence was never the blocker. This ledger
//! records that honestly.
//!
//! The final active test compares the committed `research/forensics/xcii238-madd.json`
//! byte for byte with the deterministic serialisation. The ignored
//! `regenerate_the_xcii238_madd_fixture` test is the only writer; run it with
//! `cargo test --test xcii248_frf_transfer -- --ignored` after an intended
//! ledger change.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::forensics::{
    Assumption, AssumptionClass, AssumptionId, AssumptionUse, Defeater, DefeaterStatus, FactId,
    FailureClass, FailureClassRecord, ForensicLedger, ObligationId, RefutationScope,
    TransformationId,
};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A documented family id for the coarse FRF signature. Both the historical
/// XCII.8 `D-XCII8-MISSING-FLAG` defeater and this ledger's
/// `D-XCII238-FAMILY-DISCONNECTED-BOUNDARY` defeater are members: each records a
/// boundary variable left disconnected from the relation that defines it.
const FAMILY_ID: &str = "family:disconnected-arithmetic-boundary-variable";

const MADD_ASSUMPTION: &str = "A-XCII238-MADD-PROLOGUE-KEEP";
const MADD_USE_TRANSFORMATION: &str =
    "prologue accumulator close: ARM_VACCSTEP_KEEP_TAC per step then the n2 fold in prologue_accumulator_close";
const MADD_OBLIGATION: &str = "arm.bignum_madd.BIGNUM_MADD_CORRECT/goal-0-prologue-accumulator";

const FAMILY_DEFEATER: &str = "D-XCII238-FAMILY-DISCONNECTED-BOUNDARY";
const CARRY_BLOCKER_DEFEATER: &str = "D-XCII238-CARRY-EQUIV-BLOCKER";
const TYPE_DEFEATER: &str = "D-XCII238-TYPE-UNDERCONSTRAINT";
const CARRY_NECESSITY_DEFEATER: &str = "D-XCII238-CARRY-LEMMA-NECESSITY";

/// The carry link `ACCUMULATE_ARITH_TAC` did not retain (XCII.238 §5).
const CARRY_EQUIV: &str = "carry_s2 <=> (2 EXP 64 <= l0 + val (read (memory :> bytes64 \
     (word_add (word z) (word (8 * i)))) s0))";

/// A synonym spelling of the same boolean link, used by the transfer query.
const CARRY_EQUIV_SYNONYM: &str = "c_2 <=> (B <= l0 + z_i) (synonym spelling of the carry link)";

/// The digit equation *with* both sides typed `int64`: the form the retained
/// equation has, which the invented `?word` term could not match.
const TYPED_DIGIT_EQ: &str = "2 EXP 64 * bitval carry_s2 + val (sum_s2:int64) = \
     val (read X6 s0) + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0) \
     (the typed digit equation, both sides int64)";

/// The digit equation as it was actually emitted at `n2`, with a fresh type.
const RETAINED_DIGIT_EQ: &str =
    "the accumulator digit equation as emitted with sum_s2 : ?word (untyped, a fresh ?389321 word)";

/// The explicit type defect, named as a fact so it is auditable.
const TYPE_DEFECT: &str = "sum_s2 was emitted with an invented type ?word (e.g. ?389321 word) \
     and could not match the retained int64 digit equation";

fn fact(s: &str) -> FactId {
    FactId(s.into())
}

/// The XCII.238 `madd` ledger.
///
/// The use says: the prologue accumulator close (`ARM_VACCSTEP_KEEP_TAC` per step
/// plus the `n2` fold) built the retained digit equation with an invented type
/// `?word`; it did not retain the typed `int64` equation, and it did not retain
/// the carry equivalence. The second use is the *transfer query*: it asks whether
/// supplying the XCII.8-style carry equivalence (in a synonym spelling) would
/// unblock the close. It retains nothing, so the deep trace reports the carry
/// link as retained nowhere: the historical repair does not transfer.
fn xcii238_madd_ledger() -> ForensicLedger {
    let mut ledger = ForensicLedger::new();

    ledger.add_assumption(Assumption {
        id: AssumptionId(MADD_ASSUMPTION.into()),
        class: AssumptionClass::Implementation,
        statement: "the prologue accumulator retention (ARM_VACCSTEP_KEEP_TAC per step plus \
                    the n2 fold in prologue_accumulator_close) does not remove any relationship \
                    necessary for the remaining obligation (scope: \
                    arm.bignum_madd.BIGNUM_MADD_CORRECT goal-0 prologue accumulator)"
            .into(),
    });

    ledger
        .add_use(AssumptionUse {
            assumption: AssumptionId(MADD_ASSUMPTION.into()),
            transformation: TransformationId(MADD_USE_TRANSFORMATION.into()),
            obligation: ObligationId(MADD_OBLIGATION.into()),
            context: "ARM bignum_madd prologue; non-discarding keep-step accumulate; \
                      carry_s2/sum_s2 ghosts; retained int64 digit equations; n2 fold"
                .into(),
            required_facts: vec![fact(CARRY_EQUIV), fact(TYPED_DIGIT_EQ)],
            retained_facts: vec![fact(RETAINED_DIGIT_EQ)],
            discarded_facts: vec![fact(CARRY_EQUIV), fact(TYPE_DEFECT)],
        })
        .expect("the madd use names a declared assumption");

    // The transfer query: if the coarse signature were the fine cause, supplying
    // the equivalent carry link (a synonym spelling) would matter. It is required
    // and retained nowhere, so the deep trace shows the repair is not available.
    ledger
        .add_use(AssumptionUse {
            assumption: AssumptionId(MADD_ASSUMPTION.into()),
            transformation: TransformationId(
                "TRANSFER-QUERY: supply the XCII.8-style carry equivalence to the madd close"
                    .into(),
            ),
            obligation: ObligationId(MADD_OBLIGATION.into()),
            context: "hypothetical transfer of the historical repair; the query, not a repair"
                .into(),
            required_facts: vec![fact(CARRY_EQUIV_SYNONYM)],
            retained_facts: Vec::new(),
            discarded_facts: vec![fact(CARRY_EQUIV_SYNONYM)],
        })
        .expect("the transfer-query use names a declared assumption");

    // (a) The coarse family matches: both incidents leave a boundary variable
    // disconnected from its defining relation. This is a family-level diagnosis,
    // not a statement about any single obligation's fine cause.
    ledger.add_defeater(Defeater {
        id: FAMILY_DEFEATER.into(),
        claim: format!(
            "{FAMILY_ID}: the coarse FRF signature 'disconnected arithmetic boundary \
             variable' spans XCII.8 (the P-521 rotation seed b_0 disconnected from bit_8(n_8)) \
             and XCII.238 (the madd carry c_2 disconnected from B <= l0 + z_i)"
        ),
        status: DefeaterStatus::Open,
        evidence: vec![
            "XCII.8: ACCUMULATE_ARITH_TAC discarded (2^64 <= A) <=> carry_sN and left the \
             signed-overflow atom unlinked to bit 8 (research/receipts/xcii8-x86-p521-triple.md, \
             sections 4-5; research/forensics/xcii8-9.json D-XCII8-MISSING-FLAG)"
                .into(),
            "XCII.238: ACCUMULATE_ARITH_TAC retained 2^64 * bitval carry_s2 + sum_s2 = ... but \
             not carry_s2 <=> (2^64 <= l0 + z[i]) (research/receipts/xcii238-last-two-keepstep.md, \
             sections 5-6)"
                .into(),
        ],
        scope: "family-level signature shared across XCII.8 and XCII.238; not a claim about a \
                single obligation's fine cause"
            .into(),
    });
    ledger
        .transition(FAMILY_DEFEATER, DefeaterStatus::Diagnosed)
        .expect("the shared family signature is diagnosed, not merely open");

    // (b) The reviewer's specific claim — that the carry equivalence was the
    // blocker — is refuted by the observed n2 type failure. The countermodel is
    // the recorded failure string from the unguarded instrument.
    ledger.add_defeater(Defeater {
        id: CARRY_BLOCKER_DEFEATER.into(),
        claim: "the carry equivalence carry_s2 <=> (2^64 <= l0 + z_i) was the blocker for the \
                madd goal-0 accumulator"
            .into(),
        status: DefeaterStatus::Open,
        evidence: vec![
            "XCII.242 instrumented the close unguarded and observed Failure(\"XCII242 FAIL \
             step=n2\"); the n2 goal printed sum_s2 : ?389321 word, so the failing step was a \
             type under-constraint, not the carry link; pinning (sum_s2:int64)/(sum_s3:int64) \
             closed the accumulator, MOD_UNIQ had already eliminated the carry, and \
             MADD_ADC_CARRY was unused (research/receipts/xcii242-prologue-link.md, sections 1-2)"
                .into(),
        ],
        scope: "the arm.bignum_madd.BIGNUM_MADD_CORRECT goal-0 prologue accumulator obligation \
                only; not a claim about every obligation"
            .into(),
    });
    ledger
        .refute_locally(
            CARRY_BLOCKER_DEFEATER,
            "XCII242 FAIL step=n2",
            RefutationScope::SpecificCountermodel,
        )
        .expect("the recorded n2 failure refutes the carry-blocker hypothesis locally");

    // (c) The real fine cause: a type under-constraint. Locally resolved by
    // XCII.242; goal 0 then closed at XCII.243 and goal 1 at XCII.245. This is
    // one obligation, explicitly not a universal discharge.
    ledger.add_defeater(Defeater {
        id: TYPE_DEFEATER.into(),
        claim: "a type under-constraint — sum_s2 emitted with an invented type ?word — \
                disconnected the arithmetic boundary variable at the n2 fold"
            .into(),
        status: DefeaterStatus::Open,
        evidence: vec![
            "XCII.242 observed the n2 goal with sum_s2 : ?389321 word against the retained int64 \
             equation and pinned (sum_s2:int64)/(sum_s3:int64); goal 0 then closed at XCII.243 \
             via the pointer/index csel lemmas and goal 1 at XCII.245 \
             (research/receipts/xcii242-prologue-link.md sections 1-2; xcii243-pointers.md; \
             xcii245-zero-trip.md)"
                .into(),
        ],
        scope: "one obligation: arm.bignum_madd.BIGNUM_MADD_CORRECT goal-0 prologue \
                accumulator; explicitly NOT UniversallyDischarged"
            .into(),
    });
    ledger
        .transition(TYPE_DEFEATER, DefeaterStatus::LocallyResolved)
        .expect("the type fix is a local resolution, not a universal discharge");

    // (d) The open question: with the type correct, would the carry link still
    // have been needed? No evidence either way; MADD_ADC_CARRY was emitted and
    // unused, so there is no observed failure to promote this to a diagnosis.
    ledger.add_defeater(Defeater {
        id: CARRY_NECESSITY_DEFEATER.into(),
        claim: "had sum_s2 been typed correctly, the carry equivalence would still have been \
                needed to close the madd accumulator"
            .into(),
        status: DefeaterStatus::Open,
        evidence: Vec::new(),
        scope: "not established; MADD_ADC_CARRY was emitted but unused, so this hypothesis has \
                no observed failure or countermodel"
            .into(),
    });
    ledger
        .transition(CARRY_NECESSITY_DEFEATER, DefeaterStatus::Unknown)
        .expect("unknown needs no evidence");

    // The real cause is a type/representation defect. The existing enum has no
    // dedicated typed-provenance class, so the closest existing class is recorded
    // and the limitation is stated in research/receipts/xcii248-frf-transfer.md.
    ledger.add_failure_class(FailureClassRecord {
        class: FailureClass::RepresentationIncompatibility,
        defeater: TYPE_DEFEATER.into(),
        description: "the n2 fold built sum_s2 with an invented type ?word, so a same-named \
                      term could not match the retained int64 equation: a representation/type \
                      incompatibility, not a lost carry relation. There is no dedicated \
                      typed-provenance class in the enum; this is the closest existing class."
            .into(),
    });

    ledger
}

/// Extract the serialised defeater object that carries `id`.
///
/// The serialiser sorts object keys and writes one flat object per defeater
/// (`{"claim":…,"evidence":[…],"id":…,"scope":…,"status":…}`), so the first
/// closing brace after the id closes the object.
fn defeater_object<'a>(json: &'a str, id: &str) -> &'a str {
    let needle = format!("\"id\":\"{id}\"");
    let id_pos = json
        .find(&needle)
        .unwrap_or_else(|| panic!("the committed ledger does not carry defeater {id}"));
    let start = json[..id_pos]
        .rfind('{')
        .expect("a defeater object opens before its id");
    let end = id_pos
        + json[id_pos..]
            .find('}')
            .expect("a defeater object closes after its id")
        + 1;
    &json[start..end]
}

/// Whether a defeater claim names the "disconnected arithmetic boundary
/// variable" family — either by the literal phrase or, for the historical
/// XCII.8 wording, by describing the same disconnection.
fn names_disconnected_boundary(claim: &str) -> bool {
    let c = claim.to_lowercase();
    let literal = c.contains("disconnected arithmetic boundary variable");
    let historical = c.contains("signed-overflow flag")
        && c.contains("bit 8")
        && (c.contains("lost the relation") || c.contains("unconstrained"));
    literal || historical
}

#[test]
fn the_use_retains_the_digit_equation_but_neither_the_carry_link_nor_the_type() {
    let ledger = xcii238_madd_ledger();
    let use_ = ledger
        .uses()
        .iter()
        .find(|u| u.transformation.0 == MADD_USE_TRANSFORMATION)
        .expect("the madd prologue use is present");

    assert!(
        use_.required_facts.iter().any(|f| f.0 == CARRY_EQUIV),
        "the carry equivalence is required"
    );
    assert!(
        use_.required_facts.iter().any(|f| f.0 == TYPED_DIGIT_EQ),
        "the typed int64 digit equation is required"
    );
    assert!(
        use_.retained_facts.iter().any(|f| f.0 == RETAINED_DIGIT_EQ),
        "the digit equation as emitted is retained"
    );
    assert!(
        !use_.retained_facts.iter().any(|f| f.0 == CARRY_EQUIV),
        "the carry equivalence is not retained"
    );
    assert!(
        use_.discarded_facts.iter().any(|f| f.0 == CARRY_EQUIV),
        "the carry equivalence is documented as discarded"
    );
    assert!(
        use_.discarded_facts
            .iter()
            .any(|f| f.0.contains("?word") && f.0.contains("int64")),
        "the type defect is named explicitly as a fact"
    );
    assert!(
        use_.obligation.0.contains("BIGNUM_MADD_CORRECT") && use_.obligation.0.contains("goal-0"),
        "the use is scoped to the madd goal-0 obligation: {}",
        use_.obligation.0
    );
}

#[test]
fn deep_trace_finds_the_direct_carry_loss_and_follows_the_synonym_once() {
    let ledger = xcii238_madd_ledger();
    let carve = fact(CARRY_EQUIV);
    let synonym = fact(CARRY_EQUIV_SYNONYM);
    let equivalences = vec![(carve.clone(), synonym.clone())];

    let trace = ledger.trace_unavailable_deep(&carve, &equivalences);

    assert_eq!(
        trace.direct.len(),
        1,
        "exactly the madd prologue use loses the carry link directly"
    );
    assert!(
        trace.direct[0]
            .transformation
            .0
            .contains("ARM_VACCSTEP_KEEP_TAC"),
        "the direct loss is at the keep-step accumulator close: {}",
        trace.direct[0].transformation.0
    );
    assert!(
        trace.direct[0].obligation.0.contains("BIGNUM_MADD_CORRECT"),
        "the direct loss names the madd obligation: {}",
        trace.direct[0].obligation.0
    );

    assert_eq!(
        trace.through_equivalents.len(),
        1,
        "the synonym spelling is traced through exactly once"
    );
    assert_eq!(
        trace.through_equivalents[0].0, synonym,
        "the matched equivalent fact is recorded"
    );
    assert!(
        trace.through_equivalents[0]
            .1
            .transformation
            .0
            .contains("TRANSFER-QUERY"),
        "the equivalence is followed into the transfer query: {}",
        trace.through_equivalents[0].1.transformation.0
    );

    assert!(
        trace.retained_elsewhere.is_empty(),
        "the carry link is retained by no transformation"
    );
    assert!(
        !trace.derivable,
        "the historical repair does not transfer: the carry link is retained nowhere"
    );
    assert!(
        !ledger
            .trace_unavailable(&carve)
            .iter()
            .any(|u| u.transformation.0.contains("TRANSFER-QUERY")),
        "the shallow trace does not follow equivalences, so it names only the direct loss"
    );
}

#[test]
fn the_coarse_family_is_shared_but_the_fine_cause_is_not() {
    let ledger = xcii238_madd_ledger();

    // The madd side: a Diagnosed family defeater naming the documented family id
    // and the literal coarse signature.
    let family = ledger
        .defeater(FAMILY_DEFEATER)
        .expect("the family defeater is present");
    assert_eq!(family.status, DefeaterStatus::Diagnosed);
    assert!(
        family.claim.contains(FAMILY_ID),
        "the family defeater names the documented family id"
    );
    assert!(
        family
            .claim
            .contains("disconnected arithmetic boundary variable"),
        "the family defeater names the coarse signature literally"
    );
    assert!(names_disconnected_boundary(&family.claim));

    // The historical side: the committed XCII.8 ledger carries a Diagnosed
    // defeater that describes the same disconnection.
    let path = repo().join("research/forensics/xcii8-9.json");
    let xcii8 = fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "read {}: {e}; the historical ledger must be committed",
            path.display()
        )
    });
    let historical = defeater_object(&xcii8, "D-XCII8-MISSING-FLAG");
    assert!(
        historical.contains("\"status\":\"diagnosed\""),
        "the historical member of the family is Diagnosed: {historical}"
    );
    let historical_claim = "the abstraction lost the relation between the signed-overflow flag \
                            and bit 8 of the top limb, leaving the seed carry unconstrained";
    assert!(
        historical.contains(historical_claim),
        "the historical family member records the lost flag relation"
    );
    assert!(
        names_disconnected_boundary(historical_claim),
        "the historical claim is a member of the same documented family"
    );

    // The fine causes differ: the madd blocker is a type defect, not the lost
    // carry equivalence. The carry-blocker hypothesis is Refuted while the type
    // defect is only LocallyResolved.
    let carry = ledger
        .defeater(CARRY_BLOCKER_DEFEATER)
        .expect("the carry-blocker defeater is present");
    assert_eq!(carry.status, DefeaterStatus::Refuted);
    let type_defect = ledger
        .defeater(TYPE_DEFEATER)
        .expect("the type-defect defeater is present");
    assert_eq!(type_defect.status, DefeaterStatus::LocallyResolved);
    assert_ne!(carry.status, type_defect.status);
}

#[test]
fn the_carry_hypothesis_is_refuted_locally_and_the_type_fix_is_not_universal() {
    let ledger = xcii238_madd_ledger();

    let carry = ledger
        .defeater(CARRY_BLOCKER_DEFEATER)
        .expect("the carry-blocker defeater is present");
    assert_eq!(carry.status, DefeaterStatus::Refuted);
    assert!(
        carry.scope.to_lowercase().contains("obligation"),
        "the refutation is scoped to one obligation: {}",
        carry.scope
    );
    assert!(
        carry
            .scope
            .to_lowercase()
            .contains("not a claim about every obligation"),
        "the refutation does not claim universality: {}",
        carry.scope
    );
    assert!(
        carry.evidence.iter().any(|e| e.contains("step=n2")),
        "the observed n2 failure is on record"
    );

    let type_defect = ledger
        .defeater(TYPE_DEFEATER)
        .expect("the type-defect defeater is present");
    assert_eq!(type_defect.status, DefeaterStatus::LocallyResolved);
    assert_ne!(
        type_defect.status,
        DefeaterStatus::UniversallyDischarged,
        "the type fix is local, never a universal discharge"
    );

    assert!(
        ledger
            .defeaters()
            .iter()
            .all(|d| d.status != DefeaterStatus::UniversallyDischarged),
        "the XCII.247 rule holds: UniversallyDischarged is never used in this ledger"
    );

    let classes = ledger.failure_classes();
    assert_eq!(classes.len(), 1, "one failure class is recorded");
    assert_eq!(
        classes[0].class,
        FailureClass::RepresentationIncompatibility
    );
    assert_eq!(classes[0].defeater, TYPE_DEFEATER);
}

#[test]
fn the_ledger_is_deterministic_and_matches_the_committed_fixture() {
    let first = xcii238_madd_ledger().render_json();
    let second = xcii238_madd_ledger().render_json();
    assert_eq!(
        first, second,
        "two serialisations of the same ledger differ"
    );

    let path = repo().join("research/forensics/xcii238-madd.json");
    let committed = fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "read {}: {e}; regenerate with \
             `cargo test --test xcii248_frf_transfer -- --ignored`",
            path.display()
        )
    });
    assert_eq!(
        committed, first,
        "the committed XCII.238 madd fixture does not match the deterministic ledger"
    );
}

/// The fixture generator. It is ignored by default so an ordinary test run can
/// never rewrite the expected bytes; it is the only writer of the committed file.
#[test]
#[ignore = "fixture bootstrap: run only to regenerate research/forensics/xcii238-madd.json"]
fn regenerate_the_xcii238_madd_fixture() {
    let path = repo().join("research/forensics/xcii238-madd.json");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create research/forensics");
    }
    fs::write(&path, xcii238_madd_ledger().render_json().as_bytes())
        .expect("write the XCII.238 madd fixture");
}
