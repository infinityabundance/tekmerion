//! XCII.190: deriving the non-overlap certificate from decoded semantics
//! (T11.40.6.2).
//!
//! XCII.184 accepted a caller-supplied [`NonOverlapCertificate`]; the derivation
//! from the decoded store address and index relationship was outstanding.  These
//! tests pin the closed limit: a store indexed by the outer induction counter
//! yields a certificate and its typed stride lemma, while a store indexed by
//! something else, a zero stride, or an opaque base is refused -- and a refusal
//! never fabricates a conclusion.

use tekmerion::tools::arith_derive::{
    derive_non_overlap, discover_domain_partition_from_decoded, BasePoly, Derivation, LimbIndex,
    LinearEquation, MemoryPartition, NonOverlapRefusal, OuterIndexRelation, StoreAddress,
};

/// The `madd` index relationship: the destination is indexed by the outer
/// counter `x9`, and the two inner operand indices sum to it (`i + j = k`).
fn madd_index() -> OuterIndexRelation {
    let x9 = LimbIndex::symbol("x9");
    let x10 = LimbIndex::symbol("x10");
    let x12 = LimbIndex::symbol("x12");
    OuterIndexRelation {
        outer_counter: "x9".to_string(),
        inner_counter: "x10".to_string(),
        dest_index: "x9".to_string(),
        store_base: "x1".to_string(),
        operand_left: x12.sub(&x10),
        operand_right: x9.sub(&x12).add(&x10),
        sum: x9,
        positional_exponent: "x9".to_string(),
        positional_offset: 0,
        outer_region_blocks: 3,
        inner_region_blocks: 2,
    }
}

/// The matching decoded store `str x6, [x1, x9, lsl #3]`: base `x1`, index `x9`,
/// 8-byte stride.
fn madd_address() -> StoreAddress {
    StoreAddress {
        base: "x1".to_string(),
        index: "x9".to_string(),
        stride_bytes: 8,
    }
}

/// T11.40.6.2: a store indexed by the counter derives a certificate naming the
/// written index and the complement, and records the stride lemma.
#[test]
fn a_store_indexed_by_the_counter_derives_non_overlap() {
    let relation = madd_index();
    let derivation = derive_non_overlap(&relation, &madd_address(), "P")
        .expect("a store indexed by the outer counter derives a certificate");

    assert_eq!(derivation.certificate.written, "x9");
    assert_eq!(derivation.certificate.bound, "P");
    assert!(
        !derivation.certificate.distinct.is_empty(),
        "the complement set is named: {:?}",
        derivation.certificate.distinct
    );
    assert!(
        !derivation
            .certificate
            .distinct
            .iter()
            .any(|index| index == "x9"),
        "the written index is never listed among the distinct indices: {:?}",
        derivation.certificate.distinct
    );
    assert!(
        derivation.certificate.distinct[0].contains("j != x9"),
        "the distinct set excludes the written index: {:?}",
        derivation.certificate.distinct
    );
    // The derivation carries the obligation, it does not drop it.
    assert_eq!(derivation.stride_lemma.stride_bytes, 8);
    assert_eq!(derivation.stride_lemma.written, "x9");
}

/// T11.40.6.2: a store indexed by something other than the counter is refused
/// with the exact mismatch, and the decoded discovery is `Unsupported` with no
/// conclusion.
#[test]
fn a_store_indexed_by_something_else_is_refused() {
    let mut relation = madd_index();
    // The store's index register is the outer counter, but the decoded
    // destination index is a different register: the write is not pinned.
    relation.dest_index = "x11".to_string();
    let address = StoreAddress {
        base: "x1".to_string(),
        index: "x11".to_string(),
        stride_bytes: 8,
    };

    assert_eq!(
        derive_non_overlap(&relation, &address, "P"),
        Err(NonOverlapRefusal::IndexIsNotTheCounter {
            dest_index: "x11".to_string(),
            counter: "x9".to_string(),
        }),
        "the refusal records the exact mismatch"
    );

    let discovery = discover_domain_partition_from_decoded(&relation, &address, "P");
    assert!(
        matches!(discovery.construction, Derivation::Unsupported(_)),
        "a refused certificate must be Unsupported, got {:?}",
        discovery.construction
    );
    assert!(
        discovery.conclusion.is_none(),
        "no conclusion may be fabricated without the side condition"
    );
    assert!(
        discovery.stride_lemma.is_none(),
        "a refusal records no stride lemma"
    );
}

/// T11.40.6.2: a zero stride collapses every index onto byte address 0 and is
/// refused.
#[test]
fn a_zero_stride_is_refused() {
    let relation = madd_index();
    let address = StoreAddress {
        base: "x1".to_string(),
        index: "x9".to_string(),
        stride_bytes: 0,
    };
    assert_eq!(
        derive_non_overlap(&relation, &address, "P"),
        Err(NonOverlapRefusal::ZeroStride)
    );
}

/// T11.40.6.2: a store base that is not the decoded destination base is opaque
/// and is refused.
#[test]
fn an_opaque_address_is_refused() {
    let relation = madd_index();
    let address = StoreAddress {
        base: "x7".to_string(),
        index: "x9".to_string(),
        stride_bytes: 8,
    };
    assert_eq!(
        derive_non_overlap(&relation, &address, "P"),
        Err(NonOverlapRefusal::OpaqueAddress("x7".to_string()))
    );
}

/// T11.40.6.2: on success the decoded partition concludes
/// `Z' - Z - W*z'_k + W*z_k = 0`, and the preservation is the typed
/// `forall j < bound, j != written` obligation.
#[test]
fn the_decoded_partition_concludes_the_array_difference() {
    let relation = madd_index();
    let discovery = discover_domain_partition_from_decoded(&relation, &madd_address(), "P");
    assert_eq!(discovery.construction, Derivation::Discovered);

    // The expected whole-array difference, built from the same partition.
    let expected_partition = MemoryPartition::new("x1", "P", "x9");
    let mut expected = LinearEquation::zero();
    expected.add_term(expected_partition.whole(true), BasePoly::constant(1));
    expected.add_term(expected_partition.whole(false), BasePoly::constant(-1));
    expected.add_term(expected_partition.term(true), BasePoly::constant(-1));
    expected.add_term(expected_partition.term(false), BasePoly::constant(1));

    let conclusion = discovery
        .conclusion
        .as_ref()
        .expect("a derived certificate produces the conclusion");
    assert!(
        conclusion.same_as(&expected),
        "the conclusion must be exactly Z' - Z - W*z'_k + W*z_k = 0"
    );

    let statement = discovery.preservation.statement();
    assert!(
        statement.contains("j < P"),
        "the obligation is bounded by the partition bound: {statement}"
    );
    assert!(
        statement.contains("j <> x9"),
        "the obligation excludes the written index: {statement}"
    );
}

/// T11.40.6.2: the stride lemma is recorded as a typed obligation, not silently
/// dropped.
#[test]
fn the_stride_lemma_obligation_is_recorded() {
    let relation = madd_index();
    let derivation =
        derive_non_overlap(&relation, &madd_address(), "P").expect("the store is derivable");
    let lemma = &derivation.stride_lemma;

    assert_eq!(lemma.stride_bytes, 8);
    assert_eq!(lemma.written, "x9");
    assert_eq!(lemma.bound, "P");

    let statement = lemma.statement();
    assert!(
        statement.contains("8*j <> 8*x9"),
        "the byte-address injection is an obligation: {statement}"
    );
    assert!(
        statement.contains("j <> x9"),
        "it only claims distinct indices: {statement}"
    );

    // The decoded discovery carries the same recorded obligation.
    let discovery = discover_domain_partition_from_decoded(&relation, &madd_address(), "P");
    assert_eq!(discovery.stride_lemma.as_ref(), Some(lemma));
}
