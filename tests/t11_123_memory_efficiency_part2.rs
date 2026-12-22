//! T11.123 part-2 native tests: compact exact arithmetic (.5), symbolic
//! sharing/factoring (.6), proof/certificate replay (.7) and the non-authoritative
//! shared-term kernel prototype (.13).
//!
//! Native Rust only: no HOL Light/OCaml, no protected paths, no network, no
//! repository receipt writes. Temporary proof-object fixtures live under the
//! system temp directory and are removed by the measurement helper.

use tekmerion::native::{check as native_check, Certificate, Step, Term};
use tekmerion::tools::arith_derive::{
    build_synthetic_certificate, check_certificate, check_serialized, find_certificate, Expr,
};
use tekmerion::tools::big_math::{BigInt, BigRat};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::memory_efficiency as me;
use tekmerion::tools::memory_efficiency::arithmetic as arith;
use tekmerion::tools::memory_efficiency::replay as rep;
use tekmerion::tools::memory_efficiency::shared_kernel as sk;
use tekmerion::tools::memory_efficiency::symbolic as sym;
use tekmerion::tools::schema_validate;

fn repo_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

// ---------------------------------------------------------------------------
// T11.123.5 compact exact arithmetic
// ---------------------------------------------------------------------------

#[test]
fn t11_123_5_checked_promotion_and_delayed_rational_are_exact() {
    let mut counters = arith::OpCounters::new();
    let max = arith::TierInt::from_i128(i128::MAX);
    let one = arith::TierInt::one();
    let promoted_add = max.add(&one, &mut counters);
    assert!(counters.promotions >= 1);
    let expected = BigInt::from_u128(i128::MAX as u128).add(&BigInt::one());
    assert_eq!(promoted_add.to_big(), expected);
    assert!(matches!(promoted_add, arith::TierInt::Big(_)));

    let min = arith::TierInt::from_i128(i128::MIN);
    let below_min = min.sub(&one, &mut counters);
    let expected_min = BigInt::from_u128(1u128 << 127).neg().sub(&BigInt::one());
    assert_eq!(below_min.to_big(), expected_min);

    let doubled = max.mul(&arith::TierInt::from_i128(2), &mut counters);
    assert_eq!(
        doubled.to_big(),
        BigInt::from_u128(i128::MAX as u128).mul(&BigInt::from_i64(2))
    );
    let promoted_muls = counters.promotions;
    assert!(promoted_muls >= 2);

    // Exact division: native exact quotient stays small; promoted big dividend
    // divides exactly; inexact and zero divisors fail closed.
    let ten = arith::TierInt::from_i128(10);
    let two = arith::TierInt::from_i128(2);
    assert_eq!(
        arith::TierInt::from_i128(100)
            .div_exact(&ten, &mut counters)
            .unwrap(),
        ten
    );
    let big_dividend = arith::TierInt::from_big(BigInt::one().shl(100));
    let quotient = big_dividend.div_exact(&two, &mut counters).unwrap();
    assert_eq!(quotient.to_big(), BigInt::one().shl(99));
    assert_eq!(
        arith::TierInt::from_i128(7)
            .div_exact(&ten, &mut counters)
            .unwrap_err()
            .code,
        "inexact-division"
    );
    assert_eq!(
        arith::TierInt::from_i128(7)
            .div_exact(&arith::TierInt::zero(), &mut counters)
            .unwrap_err()
            .code,
        "division-by-zero"
    );
    assert_eq!(
        arith::TierInt::from_i128(-1).to_u64_mod(1_000_000_007),
        1_000_000_006
    );

    // Delayed rational normalisation with exact equality against eager BigRat.
    let workload = arith::measure_delayed_rationals(24).unwrap();
    assert!(workload.exact_equal);
    assert_eq!(workload.delayed_normalisations, 1);
    assert_eq!(workload.eager_normalisations, 24);
    assert_eq!(workload.delayed_adds, 24);
    assert!(workload.delayed_den_bits_before > workload.delayed_den_bits_after);

    let mut delayed = arith::DelayedRat::from_i64(1);
    let third = arith::DelayedRat::from_ratio(BigInt::from_i64(1), BigInt::from_i64(3)).unwrap();
    delayed.add(&third, &mut counters);
    let normalised = delayed.normalise(&mut counters);
    assert_eq!(
        normalised,
        BigRat::from_i64(1).add(&BigRat::new(BigInt::one(), BigInt::from_i64(3)))
    );
}

#[test]
fn t11_123_5_fraction_free_modular_adaptive_and_certificates() {
    // Fraction-free Bareiss determinant against small known determinants.
    let two_by_two = vec![
        vec![arith::TierInt::from_i128(1), arith::TierInt::from_i128(2)],
        vec![arith::TierInt::from_i128(3), arith::TierInt::from_i128(4)],
    ];
    let mut counters = arith::OpCounters::new();
    assert_eq!(
        arith::bareiss_determinant(&two_by_two, &mut counters)
            .unwrap()
            .to_big(),
        BigInt::from_i64(-2)
    );
    let identity = vec![
        vec![
            arith::TierInt::from_i128(4),
            arith::TierInt::zero(),
            arith::TierInt::zero(),
        ],
        vec![
            arith::TierInt::zero(),
            arith::TierInt::from_i128(5),
            arith::TierInt::zero(),
        ],
        vec![
            arith::TierInt::zero(),
            arith::TierInt::zero(),
            arith::TierInt::from_i128(6),
        ],
    ];
    assert_eq!(
        arith::bareiss_determinant(&identity, &mut counters)
            .unwrap()
            .to_big(),
        BigInt::from_i64(120)
    );
    let singular = vec![
        vec![arith::TierInt::from_i128(1), arith::TierInt::from_i128(2)],
        vec![arith::TierInt::from_i128(2), arith::TierInt::from_i128(4)],
    ];
    assert!(arith::bareiss_determinant(&singular, &mut counters)
        .unwrap()
        .is_zero());

    // Fraction-free solve with delayed rational back-substitution.
    let solve = arith::measure_fraction_free_solve(6).unwrap();
    assert!(solve.solvable && solve.verified && solve.exact_equal_eager);

    // Modular determinant + CRT exact reconstruction over two primes.
    let reconstruction = arith::measure_modular_reconstruction(4).unwrap();
    assert!(reconstruction.matches);
    assert_eq!(
        reconstruction.exact_determinant,
        reconstruction.reconstructed
    );
    assert_eq!(reconstruction.primes, vec![1_000_000_007, 1_000_000_009]);
    assert_eq!(reconstruction.residues.len(), 2);

    // Direct CRT reconstruction of a signed integer larger than either prime.
    let value = BigInt::from_i64(-1_234_567_890_123);
    let primes = [1_000_000_007u64, 1_000_000_009u64];
    let mut residues = Vec::new();
    for prime in primes {
        let p = BigInt::from_u128(prime as u128);
        residues.push((value.floor_mod(&p).to_u64().unwrap(), prime));
    }
    let (reconstructed, product) = arith::crt_reconstruct_signed(&residues, &mut counters).unwrap();
    assert_eq!(reconstructed, value);
    assert_eq!(
        product,
        BigInt::from_u128(primes[0] as u128).mul(&BigInt::from_u128(primes[1] as u128))
    );
    assert_eq!(
        arith::reconstruct_and_verify_determinant(
            &vec![vec![arith::TierInt::from_i128(7)]],
            &primes,
            &mut counters
        )
        .unwrap()
        .matches,
        true
    );

    // Adaptive sparse/dense selection and exact matvec agreement.
    let sparse = arith::measure_adaptive_workload(12, 12, 2).unwrap();
    assert_eq!(sparse.representation, "sparse_soa_rows");
    assert!(sparse.matvec_matches_dense);
    assert!(sparse.allocated_bytes < sparse.dense_allocated_bytes);
    assert!(sparse.sparse_soa_allocated_bytes < sparse.dense_allocated_bytes);
    let dense = arith::measure_adaptive_workload(12, 12, 12).unwrap();
    assert_eq!(dense.representation, "dense_row_major");
    assert!(dense.matvec_matches_dense);
    assert_eq!(dense.allocated_bytes, dense.dense_allocated_bytes);

    // Scratch-buffer reuse.
    let mut workspace = arith::EliminationWorkspace::new();
    let mut matrix = arith::DenseMatrix::zeros(4, 4);
    for row in 0..4 {
        for col in 0..4 {
            matrix.set(
                row,
                col,
                arith::TierInt::from_i128(((row * 3 + col) % 5) as i128 - 2),
            );
        }
    }
    let vector: Vec<arith::TierInt> = (0..4)
        .map(|i| arith::TierInt::from_i128(i as i128 - 1))
        .collect();
    let first = workspace
        .dense_matvec(&matrix, &vector, &mut counters)
        .unwrap();
    let second = workspace
        .dense_matvec(&matrix, &vector, &mut counters)
        .unwrap();
    assert_eq!(first, second);
    assert!(workspace.reuses >= 1);
    workspace.prepare_elimination(4, 4);
    assert_eq!(workspace.scratch_len(), 16);
    workspace.prepare_elimination(4, 4);
    assert!(workspace.reuses >= 2);

    // Existing linear-combination certificate search and independent replay.
    let linear = arith::run_linear_certificate_case().unwrap();
    assert!(linear.in_span && linear.certified && linear.verified);
    assert!(!linear.out_of_span_in_span && !linear.out_of_span_verified);
    let (facts, target) = arith::synthetic_linear_certificate_case();
    let mut certificate = find_certificate(&facts, &target);
    assert!(arith::verify_linear_certificate(
        &facts,
        &target,
        &certificate
    ));
    certificate.lambda = Some(vec![
        BigInt::zero();
        certificate.lambda.as_ref().unwrap().len()
    ]);
    assert!(!arith::verify_linear_certificate(
        &facts,
        &target,
        &certificate
    ));

    // Existing compact arithmetic certificate check, serialization and tamper.
    let compact = arith::measure_compact_certificate(6).unwrap();
    assert!(compact.canonical_round_trip && compact.tamper_refused);
    assert_eq!(compact.max_live_boundaries, 1);
    assert_eq!(compact.retained_derived_theorems, 0);
    let cert = build_synthetic_certificate(4).unwrap();
    let text = cert.to_canonical_text();
    assert!(check_serialized(&text).is_ok());
    let mut tampered = cert.clone();
    tampered.links[0].to_limb += 2;
    assert!(check_certificate(&tampered).is_err());

    // Deterministic report section.
    let first_report = arith::report_section().unwrap();
    let second_report = arith::report_section().unwrap();
    assert_eq!(json::encode(&first_report), json::encode(&second_report));
}

// ---------------------------------------------------------------------------
// T11.123.6 symbolic expressions
// ---------------------------------------------------------------------------

#[test]
fn t11_123_6_shared_expressions_factoring_substitution_and_hotspot() {
    // Shared depth scaling vs naive expanded baseline with semantic equality.
    let shallow = sym::measure_depth(4, true).unwrap();
    let deep = sym::measure_depth(8, true).unwrap();
    assert!(shallow.materialised_nodes_match && deep.materialised_nodes_match);
    assert!(shallow.semantic_equal && deep.semantic_equal);
    assert_eq!(deep.shared_nodes, 9);
    assert_eq!(deep.naive_expanded_nodes, 511);
    assert!(deep.shared_stored_bytes < deep.naive_expanded_bytes);
    assert!(deep.naive_expanded_nodes > shallow.naive_expanded_nodes * 10);
    assert!(deep.shared_nodes - shallow.shared_nodes < 10);

    // Factored product is not distributed over sums.
    let factored = sym::measure_factored_product().unwrap();
    assert_eq!(factored.factored_terms, 1);
    assert_eq!(factored.factored_factor_occurrences, 1);
    assert_eq!(factored.expanded_terms, 4);
    assert!(factored.factored_stored_bytes < factored.expanded_stored_bytes);
    assert!(factored.semantic_equal);

    // Lazy and explicit substitution agree; shared environment is COW.
    let substitution = sym::measure_substitution().unwrap();
    assert!(substitution.lazy_cache_hit);
    assert!(substitution.lazy_equal_explicit);
    assert!(substitution.semantic_equal);
    assert!(substitution.shared_nodes < substitution.naive_expanded_nodes);

    let mut system = sym::SymbolicSystem::new(64).unwrap();
    let x = system.var("x").unwrap();
    let y = system.var("y").unwrap();
    let mut env1 = sym::SymbolicEnv::new();
    env1.bind("x", y).unwrap();
    let env2 = env1.clone();
    assert!(env1.shares_storage(&env2));
    let mut env3 = env2.clone();
    env3.bind("z", x).unwrap();
    assert!(!env1.shares_storage(&env3));
    assert_eq!(env1.get("z"), None);
    assert_eq!(env3.get("z"), Some(x));

    // Memoised normalisation with validated certified rewrites.
    let normalize = sym::measure_normalize().unwrap();
    assert!(normalize.rewrites >= 1);
    assert!(normalize.certificates_validated);
    assert!(normalize.cache_hit_on_repeat);
    assert!(normalize.semantic_equal);
    assert!(normalize.normalised_nodes <= normalize.original_nodes);

    // Equivalence requires identity or a validated certificate, never a digest.
    let zero = system.constant(0).unwrap();
    let sum = system.add(zero, x).unwrap();
    let (normalised, certs, stats) = system.normalize(sum).unwrap();
    assert_eq!(normalised, x);
    assert!(stats.all_validated);
    assert!(!certs.is_empty());
    assert!(certs
        .iter()
        .all(|cert| system.dag.validate_transformation(cert).is_ok()));
    assert_eq!(
        system
            .verify_certified_equivalence(sum, normalised, Some(certs[0].clone()))
            .unwrap(),
        me::EquivalenceWitness::Certified(me::RewriteRule::AddZeroLeft)
    );
    let error = system
        .verify_certified_equivalence(sum, normalised, None)
        .unwrap_err();
    assert_eq!(error.code, "certificate-required");
    let forged = me::TransformationCert {
        rule: me::RewriteRule::NegNeg,
        input: sum,
        output: normalised,
    };
    assert!(system
        .verify_certified_equivalence(sum, normalised, Some(forged))
        .is_err());
    let wrong_output = me::TransformationCert {
        rule: me::RewriteRule::AddZeroLeft,
        input: sum,
        output: zero,
    };
    assert!(system
        .verify_certified_equivalence(sum, normalised, Some(wrong_output))
        .is_err());

    // Bounded equality saturation: merges certified identities, reports bounds.
    let saturation = sym::measure_saturation().unwrap();
    assert!(saturation.identities_merged);
    assert!(saturation.saturated_from_root);
    assert!(saturation.validated_rewrites > 0);
    assert!(saturation.bounded_hit_iteration_bound);
    assert!(!saturation.bounded_saturated);

    // Compact weighted arithmetic relationship.
    let weighted = sym::measure_weighted_relationship(8, 5).unwrap();
    assert_eq!(weighted.compact_terms, 1);
    assert_eq!(weighted.naive_nodes, 40);
    assert!(weighted.compact_stored_bytes < weighted.naive_stored_bytes);
    assert!(weighted.semantic_equal);

    // Existing Expr::subst repeated-expansion hotspot measured honestly.
    let hotspot = sym::measure_existing_expr_hotspot(8, 8).unwrap();
    assert_eq!(hotspot.input_nodes, 511);
    assert_eq!(hotspot.output_nodes_after_subst, 4095);
    assert!(hotspot.shared_substitution_unique_nodes <= 30);
    assert!(hotspot.expanded_vs_shared_ratio_ppm > 1_000_000);
    // The existing API's rendered tree agrees with the node count measure.
    let mut expr = Expr::var("x");
    for _ in 0..8 {
        let clone = expr.clone();
        expr = Expr::Add(Box::new(expr), Box::new(clone));
    }
    assert_eq!(sym::count_expr_nodes(&expr), 511);

    let first_report = sym::report_section().unwrap();
    let second_report = sym::report_section().unwrap();
    assert_eq!(json::encode(&first_report), json::encode(&second_report));
}

// ---------------------------------------------------------------------------
// T11.123.7 certificate and proof-object replay
// ---------------------------------------------------------------------------

#[test]
fn t11_123_7_frontier_certificate_replay_agrees_with_authoritative_check() {
    let chain = rep::build_chain_certificate(64).unwrap();
    let measurement = rep::measure_certificate_replay("chain_64", &chain).unwrap();
    assert!(measurement.agreement);
    assert!(measurement.authoritative_accepted);
    assert!(measurement.frontier.accepted && measurement.retained.accepted);
    assert!(measurement.frontier.peak_live_terms <= 3);
    assert_eq!(measurement.retained.peak_live_terms, 64);
    assert!(measurement.frontier.peak_live_bytes < measurement.retained.peak_live_bytes);
    assert!(measurement.frontier.reclamations > 0);
    assert!(
        measurement.ordering.scheduled_peak_bytes <= measurement.ordering.declaration_peak_bytes
    );
    assert!(measurement.ordering.space_within_2x);
    assert!(measurement.ordering.space_admissible);
    assert!(
        measurement.ordering.space_certified_bound_bytes
            >= measurement.ordering.space_measured_peak_bytes
    );

    let invalid_congr = rep::build_invalid_congr_certificate().unwrap();
    let invalid = rep::measure_certificate_replay("invalid_congr", &invalid_congr).unwrap();
    assert!(invalid.agreement);
    assert!(!invalid.authoritative_accepted);
    assert_eq!(
        invalid.authoritative_error.as_deref(),
        Some("rule-mismatch")
    );
    assert!(!invalid.frontier.accepted && !invalid.retained.accepted);
    assert_eq!(invalid.frontier.error.as_deref(), Some("rule-mismatch"));
    assert_eq!(invalid.retained.error.as_deref(), Some("rule-mismatch"));

    // Forward premise reference: authoritative check refuses it after applying
    // the rule in topological order; the diagnostic replay mirrors the refusal.
    let x = Term::var(8, "x").unwrap();
    let xx = Term::eq(x.clone(), x).unwrap();
    let forward = Certificate::new(
        1,
        vec![Step::sym(0, 1, xx.clone()), Step::refl(1, xx)],
        Vec::new(),
    )
    .unwrap();
    assert!(native_check(&forward).is_err());
    let forward_measurement = rep::measure_certificate_replay("forward_ref", &forward).unwrap();
    assert!(forward_measurement.agreement);
    assert!(!forward_measurement.authoritative_accepted);
    assert_eq!(
        forward_measurement.frontier.error.as_deref(),
        Some("dangling-ref")
    );

    // Compact arithmetic certificate replay: streamed footprint vs full records.
    let compact = rep::measure_compact_replay(8).unwrap();
    assert_eq!(compact.streaming_max_live_boundaries, 1);
    assert_eq!(compact.streaming_max_live_local_steps, 1);
    assert_eq!(compact.streaming_max_live_links, 1);
    assert_eq!(compact.retained_derived_theorems, 0);
    assert!(compact.streaming_retained_bytes_model < compact.full_records_bytes_model);
    assert!(compact.reduction_ppm > 900_000);
    assert!(compact.tamper_refused);
    assert_eq!(compact.local_steps, 64);
    assert_eq!(compact.links, 56);
}

#[test]
fn t11_123_7_proof_object_frontier_vs_retained_replay() {
    let simple =
        rep::measure_proof_object_raw("simple", &rep::build_raw_simple_fixture("SIMPLE")).unwrap();
    assert!(simple.frontier_accepted && simple.retained_accepted);
    assert!(simple.modes_agree && simple.statements_match);
    assert_eq!(simple.frontier_peak_live_nodes, 1);
    assert_eq!(simple.retained_peak_live_nodes, 1);
    assert_eq!(simple.scan_nodes, 1);

    let chain =
        rep::measure_proof_object_raw("chain_128", &rep::build_raw_chain_fixture("CHAIN128", 128))
            .unwrap();
    assert!(chain.frontier_accepted && chain.retained_accepted);
    assert!(chain.modes_agree && chain.statements_match);
    assert!(chain.frontier_peak_live_nodes <= 3);
    assert_eq!(chain.retained_peak_live_nodes, 128);
    assert_eq!(chain.scan_nodes, 128);
    assert!(chain.object_bytes > 1_000);

    let spliced = rep::measure_proof_object_raw(
        "spliced",
        &rep::build_raw_invalid_spliced_fixture("SPLICED"),
    )
    .unwrap();
    assert!(!spliced.frontier_accepted && !spliced.retained_accepted);
    assert_eq!(spliced.frontier_error.as_deref(), Some("rule-failure"));
    assert_eq!(spliced.retained_error.as_deref(), Some("rule-failure"));
    assert!(spliced.modes_agree && spliced.statements_match);

    let first_report = rep::report_section().unwrap();
    let second_report = rep::report_section().unwrap();
    assert_eq!(json::encode(&first_report), json::encode(&second_report));
}

// ---------------------------------------------------------------------------
// T11.123.13 shared-term kernel prototype
// ---------------------------------------------------------------------------

#[test]
fn t11_123_13_shared_kernel_agrees_with_native_checker() {
    let rows = sk::run_corpus_agreement();
    assert_eq!(rows.len(), 7);
    let names: Vec<&str> = rows.iter().map(|row| row.name).collect();
    for required in [
        "valid_refl_sym_trans_congr",
        "valid_add_comm_bitblast",
        "invalid_sym",
        "invalid_trans",
        "invalid_congr",
        "forward_premise_order",
        "malformed_lrat",
    ] {
        assert!(names.contains(&required), "missing corpus case {required}");
    }
    for row in &rows {
        assert!(row.agreement, "agreement failed for {}", row.name);
        assert!(
            row.proposition_matches,
            "proposition mismatch for {}",
            row.name
        );
        assert_eq!(row.shared_accepted, row.expected_accept, "{}", row.name);
        assert_eq!(row.native_accepted, row.expected_accept, "{}", row.name);
        if !row.native_accepted {
            assert_eq!(
                row.native_category, row.shared_category,
                "category mismatch for {}",
                row.name
            );
        }
    }
    let by_name = |name: &str| rows.iter().find(|row| row.name == name).unwrap();
    assert_eq!(
        by_name("malformed_lrat").shared_category.as_deref(),
        Some("lrat")
    );
    assert_eq!(
        by_name("forward_premise_order").shared_category.as_deref(),
        Some("dangling-ref")
    );
    assert_eq!(
        by_name("invalid_congr").shared_category.as_deref(),
        Some("rule-mismatch")
    );

    // Direct agreement + theorem proposition equality on accepted cases.
    for case in sk::corpus_cases() {
        let native = native_check(&case.certificate);
        let shared = sk::check_shared(&case.certificate);
        assert_eq!(native.is_ok(), shared.is_ok(), "{}", case.name);
        match (native, shared) {
            (Ok(native_theorem), Ok(shared_theorem)) => {
                assert_eq!(shared_theorem.proposition(), native_theorem.proposition());
                assert_eq!(shared_theorem.render(), native_theorem.render());
            }
            _ => {}
        }
    }

    // A dangling reference is refused structurally before either checker runs.
    let structural = sk::dangling_reference_certificate();
    assert!(matches!(
        structural,
        Err(tekmerion::native::Error::DanglingRef(7))
    ));

    // Sharing stress: 64 steps carrying the same large conclusion tree.
    let stress = sk::build_sharing_stress_certificate(64).unwrap();
    assert!(native_check(&stress).is_ok());
    let shared_stress = sk::check_shared_measured(&stress, sk::SharedReplayMode::Frontier);
    assert!(shared_stress.result.is_ok());
    assert!(shared_stress.stats.arena_nodes < 64);
    assert!(shared_stress.stats.intern_hits > 100);
    assert!(
        shared_stress.stats.native_retained_term_bytes_model
            > shared_stress.stats.arena_allocated_bytes * 10
    );
    assert!(shared_stress.stats.peak_live_terms <= 3);

    // Bounded interning: eviction never invalidates ids or correctness.
    let mut arena = sk::SharedArena::new(8).unwrap();
    let bounded = sk::check_shared_with_arena(&stress, sk::SharedReplayMode::Frontier, &mut arena);
    assert!(bounded.result.is_ok());
    assert!(bounded.stats.table_evictions > 0);

    let mut tiny = sk::SharedArena::new(2).unwrap();
    let first = tiny.intern(sk::SharedNode::Bool(true)).unwrap();
    let _ = tiny
        .intern(sk::SharedNode::Const { width: 8, value: 1 })
        .unwrap();
    let _ = tiny
        .intern(sk::SharedNode::Const { width: 8, value: 2 })
        .unwrap();
    let second = tiny.intern(sk::SharedNode::Bool(true)).unwrap();
    assert_ne!(first, second);
    assert!(tiny.structural_eq(first, second));
    assert!(tiny.table_evictions > 0);

    // Determinism of the corpus agreement measurement.
    let first_rows = sk::run_corpus_agreement();
    let second_rows = sk::run_corpus_agreement();
    assert_eq!(first_rows, second_rows);
}

// ---------------------------------------------------------------------------
// Report integration and schema
// ---------------------------------------------------------------------------

#[test]
fn t11_123_part2_report_sections_are_deterministic_and_schema_valid() {
    let root = repo_root();
    let first = me::run_benchmark(Some(&root)).unwrap();
    let second = me::run_benchmark(Some(&root)).unwrap();
    assert_eq!(json::encode(&first), json::encode(&second));
    assert!(me::verify_report_digest(&first));
    for section in [
        "compact_arithmetic",
        "symbolic_sharing",
        "proof_replay",
        "shared_kernel",
    ] {
        assert!(
            first.get(section).is_some(),
            "missing report section {section}"
        );
    }

    let arithmetic = first.get("compact_arithmetic").unwrap();
    assert_eq!(
        arithmetic
            .get("modular_reconstruction")
            .and_then(|v| v.get("matches_exact"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        arithmetic
            .get("delayed_rational")
            .and_then(|v| v.get("exact_equal_to_eager"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        arithmetic
            .get("linear_certificate")
            .and_then(|v| v.get("independently_verified"))
            .and_then(Json::as_bool),
        Some(true)
    );

    let symbolic = first.get("symbolic_sharing").unwrap();
    for depth in symbolic
        .get("shared_expression_depth_scaling")
        .and_then(Json::as_array)
        .unwrap()
    {
        assert_eq!(
            depth.get("semantic_equal").and_then(Json::as_bool),
            Some(true)
        );
    }
    assert_eq!(
        symbolic
            .get("factored_product")
            .and_then(|v| v.get("semantic_equal"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        symbolic
            .get("normalisation")
            .and_then(|v| v.get("certificates_validated"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        symbolic
            .get("compact_weighted_relationship")
            .and_then(|v| v.get("semantic_equal"))
            .and_then(Json::as_bool),
        Some(true)
    );

    let replay = first.get("proof_replay").unwrap();
    for case in replay
        .get("native_certificate_replay")
        .and_then(Json::as_array)
        .unwrap()
    {
        assert_eq!(case.get("agreement").and_then(Json::as_bool), Some(true));
    }
    for case in replay
        .get("proof_object_replay")
        .and_then(Json::as_array)
        .unwrap()
    {
        assert_eq!(case.get("modes_agree").and_then(Json::as_bool), Some(true));
        assert_eq!(
            case.get("statements_match").and_then(Json::as_bool),
            Some(true)
        );
    }

    let shared = first.get("shared_kernel").unwrap();
    assert_eq!(
        shared
            .get("corpus_summary")
            .and_then(|v| v.get("all_agree"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        shared
            .get("bounded_interning")
            .and_then(|v| v.get("accepted_after_eviction"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        shared
            .get("sharing_stress")
            .and_then(|v| v.get("native_and_shared_accept"))
            .and_then(Json::as_bool),
        Some(true)
    );

    let schema_path = root.join("schemas/tekmerion.memory-efficiency.v1.json");
    schema_validate::validate_file(&schema_path, &first)
        .unwrap_or_else(|errors| panic!("report schema validation failed: {errors:?}"));
}
