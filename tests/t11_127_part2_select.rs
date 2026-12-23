//! T11.127.7 tests: generic limb-select lemma, exact binary-product
//! linearisation, carry/borrow chain compression on committed decoded fixtures,
//! split cap and fail-closed refusals.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::conditional_select as cs;
use tekmerion::tools::derive;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn max_limb() -> tekmerion::tools::big_math::BigInt {
    cs::limb_base_2_64().sub(&tekmerion::tools::big_math::BigInt::one())
}

fn bi(value: i64) -> tekmerion::tools::big_math::BigInt {
    tekmerion::tools::big_math::BigInt::from_i64(value)
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.conditional-select.v1.json"),
        report,
    )
    .expect("conditional-select report validates");
}

#[test]
fn limb_select_lemma_is_proved_symbolically_and_concretely_2_to_9_and_12() {
    let base = cs::limb_base_2_64();
    let lemma = cs::LimbSelectLemmaCertificate::derive(&base).expect("lemma");
    assert!(lemma.base_case_verified);
    assert!(lemma.step_verified);
    assert!(lemma.symbolic_n);
    assert_eq!(lemma.width_symbol, "n");
    assert!(lemma.statement.contains("if b then X else D"));
    for width in 2..=9 {
        assert!(lemma.concrete_widths.contains(&width), "width {width}");
    }
    assert!(lemma.concrete_widths.contains(&12));
    assert_eq!(
        lemma.concrete_instances_verified,
        cs::CONCRETE_SELECT_WIDTHS.len() * 2
    );

    // Concrete checks for width 2..9 and 12 with both flags.
    for &width in cs::CONCRETE_SELECT_WIDTHS {
        let mut x = Vec::new();
        let mut d = Vec::new();
        for i in 0..width {
            x.push(bi((i as i64 + 1) * 17));
            d.push(bi((i as i64 + 2) * 5));
        }
        for flag in [0i64, 1i64] {
            let (r, _) = cs::derive_select_result(&bi(flag), &x, &d, &base).expect("derive");
            let expected = if flag == 1 { &x } else { &d };
            assert_eq!(&r, expected);
            let check = cs::check_select_instance(&bi(flag), &x, &d, &r, &base).expect("check");
            assert!(check.verified);
            assert_eq!(check.width, width);
            // Tampering a result limb is refused.
            let mut bad = r.clone();
            bad[0] = bad[0].add(&bi(1));
            let error = cs::check_select_instance(&bi(flag), &x, &d, &bad, &base).unwrap_err();
            assert!(
                matches!(error, cs::SelectError::SelectResultMismatch { .. }),
                "{error}"
            );
        }
    }
    // Non-binary flag and out-of-range limb are refused.
    let x = vec![bi(1), bi(2)];
    let d = vec![bi(3), bi(4)];
    let error = cs::derive_select_result(&bi(2), &x, &d, &base).unwrap_err();
    assert!(
        matches!(error, cs::SelectError::NonBinaryFlag { .. }),
        "{error}"
    );
    let huge = vec![max_limb().add(&bi(1)), bi(2)];
    let error = cs::derive_select_result(&bi(1), &huge, &d, &base).unwrap_err();
    assert!(
        matches!(error, cs::SelectError::LimbOutOfRange { .. }),
        "{error}"
    );
}

#[test]
fn binary_product_linearisation_checks_inequalities_and_refuses_bad_inputs() {
    let max = max_limb();
    let symbolic = cs::prove_binary_product_linearisation(&max).expect("symbolic");
    assert!(symbolic.symbolic_cases_verified);
    assert!(symbolic.check().is_ok());
    assert_eq!(symbolic.max_value, max);

    for (flag, value) in [
        (0i64, bi(0)),
        (0, bi(1)),
        (0, max.clone()),
        (1, bi(0)),
        (1, bi(42)),
        (1, max.clone()),
    ] {
        let product = bi(flag).mul(&value);
        let cert = cs::BinaryProductLinearisation::derive(&bi(flag), &value, &product, &max)
            .expect("linearisation");
        assert_eq!(cert.inequalities.len(), 4);
        assert_eq!(cert.inequalities[0].label, "z >= 0");
        assert_eq!(cert.inequalities[1].label, "z <= v");
        assert_eq!(cert.inequalities[2].label, "z <= max*b");
        assert_eq!(cert.inequalities[3].label, "z >= v - max*(1-b)");
        cert.check().expect("check");
        // Tampered product violates the inequalities/exactness.
        let bad_product = product.add(&bi(1));
        assert!(
            cs::BinaryProductLinearisation::derive(&bi(flag), &value, &bad_product, &max).is_err()
        );
    }
    // Non-binary flag, over-range value and negative product are refused.
    let error = cs::BinaryProductLinearisation::derive(&bi(2), &bi(1), &bi(2), &max).unwrap_err();
    assert!(
        matches!(error, cs::SelectError::NonBinaryFlag { .. }),
        "{error}"
    );
    let over = max.add(&bi(1));
    let error = cs::BinaryProductLinearisation::derive(&bi(1), &over, &over, &max).unwrap_err();
    assert!(
        matches!(error, cs::SelectError::ValueOutOfRange { .. }),
        "{error}"
    );
    let error = cs::BinaryProductLinearisation::derive(&bi(1), &bi(5), &bi(4), &max).unwrap_err();
    assert!(
        matches!(
            error,
            cs::SelectError::ProductExactnessMismatch { .. }
                | cs::SelectError::InequalityViolation { .. }
        ),
        "{error}"
    );
}

#[test]
fn chain_compression_replaces_add_sub_chains_and_limb_selects_within_split_cap() {
    let fixture_path = repo_root().join("tests/fixtures/t11_127_part2/decoded_add_sub_select.json");
    let fixture = cs::load_decoded_fixture(&fixture_path).expect("fixture");
    assert_eq!(fixture.base, bi(10));
    assert_eq!(fixture.split_limit, 4);
    assert_eq!(fixture.relations.len(), 8);
    let outcome =
        cs::compress_decoded_relations(&fixture.relations, &fixture.base, fixture.split_limit)
            .expect("compression");
    assert_eq!(outcome.chains.len(), 2);
    assert_eq!(outcome.chains[0].kind, "add_carry");
    assert_eq!(outcome.chains[0].length, 4);
    assert_eq!(outcome.chains[1].kind, "sub_borrow");
    assert_eq!(outcome.chains[1].length, 3);
    for chain in &outcome.chains {
        assert!(
            chain.verified(),
            "chain {} certificates verified",
            chain.chain_id
        );
        assert!(chain.concrete_telescope.is_some());
        assert_eq!(
            chain.intermediate_carries_cancelled,
            chain.length.saturating_sub(1)
        );
    }
    assert_eq!(
        outcome
            .chains
            .iter()
            .map(|c| c.intermediate_carries_cancelled)
            .sum::<usize>(),
        5
    );
    assert_eq!(outcome.select_replacements.len(), 1);
    assert!(outcome.select_replacements[0].verified);
    assert_eq!(outcome.select_replacements[0].width, 3);
    assert_eq!(outcome.select_replacements[0].flag, "flag");
    assert_eq!(outcome.split_flags, vec!["b3", "c4", "flag"]);
    assert_eq!(outcome.replaced_relation_count, 8);
    assert_eq!(outcome.remaining_relation_count, 0);
    assert!(outcome.validate_split_request("flag").is_ok());
    assert!(matches!(
        outcome.validate_split_request("other"),
        Err(cs::SelectError::SplitNotAllowed { .. })
    ));

    // Five remaining chain-out flags exceed the explicit <=4 cap and refuse.
    let limit_path = repo_root().join("tests/fixtures/t11_127_part2/decoded_split_limit.json");
    let limit_fixture = cs::load_decoded_fixture(&limit_path).expect("limit fixture");
    let error = cs::compress_decoded_relations(
        &limit_fixture.relations,
        &limit_fixture.base,
        limit_fixture.split_limit,
    )
    .unwrap_err();
    assert!(
        matches!(
            error,
            cs::SelectError::SplitLimitExceeded { count: 5, limit: 4 }
        ),
        "{error}"
    );
    // Requesting a split limit above the hard cap is refused.
    let error = cs::compress_decoded_relations(&fixture.relations, &fixture.base, 5).unwrap_err();
    assert!(
        matches!(error, cs::SelectError::InvalidSplitLimit { limit: 5 }),
        "{error}"
    );
}

#[test]
fn chain_compression_refuses_tampered_values_cycles_and_unknown_kinds() {
    let fixture_path = repo_root().join("tests/fixtures/t11_127_part2/decoded_add_sub_select.json");
    let mut fixture = cs::load_decoded_fixture(&fixture_path).expect("fixture");
    // Tamper a carry_out_value on the add chain.
    fixture.relations[1].carry_out_value = Some(bi(0));
    let error =
        cs::compress_decoded_relations(&fixture.relations, &fixture.base, fixture.split_limit)
            .unwrap_err();
    assert!(
        matches!(error, cs::SelectError::ChainValueMismatch { .. }),
        "{error}"
    );

    // Unknown relation kind.
    let text = r#"{"schema":"tekmerion.decoded-relations/1","base":"10","split_limit":4,"relations":[{"id":"x","kind":"mystery","limb":0}]}"#;
    let error = cs::parse_decoded_fixture(text.as_bytes()).unwrap_err();
    assert!(
        matches!(error, cs::SelectError::UnknownRelationKind { .. }),
        "{error}"
    );

    // Carry cycle: relation consumes its own carry_out.
    let cycle = r#"{"schema":"tekmerion.decoded-relations/1","base":"10","split_limit":4,"relations":[{"id":"a","kind":"add_carry","limb":0,"left":"1","right":"2","result":"3","carry_in":"k","carry_out":"k","carry_in_value":"0","carry_out_value":"0"}]}"#;
    let fixture = cs::parse_decoded_fixture(cycle.as_bytes()).expect("cycle fixture");
    let error =
        cs::compress_decoded_relations(&fixture.relations, &fixture.base, fixture.split_limit)
            .unwrap_err();
    assert!(
        matches!(error, cs::SelectError::CarryCycle { .. }),
        "{error}"
    );

    // Duplicate carry producer.
    let dup = r#"{"schema":"tekmerion.decoded-relations/1","base":"10","split_limit":4,"relations":[{"id":"a","kind":"add_carry","limb":0,"left":"1","right":"2","result":"3","carry_in":null,"carry_out":"k","carry_in_value":"0","carry_out_value":"0"},{"id":"b","kind":"add_carry","limb":0,"left":"1","right":"2","result":"3","carry_in":null,"carry_out":"k","carry_in_value":"0","carry_out_value":"0"}]}"#;
    let fixture = cs::parse_decoded_fixture(dup.as_bytes()).expect("dup fixture");
    let error =
        cs::compress_decoded_relations(&fixture.relations, &fixture.base, fixture.split_limit)
            .unwrap_err();
    assert!(
        matches!(error, cs::SelectError::DuplicateCarryProducer { .. }),
        "{error}"
    );
}

#[test]
fn report_is_deterministic_schema_valid_and_has_measured_totals() {
    let report = cs::build_report(&repo_root()).expect("report");
    validate_report(&report);
    let second = cs::build_report(&repo_root()).expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));
    let lemma = report.get("select_lemma").expect("lemma");
    assert_eq!(lemma.get_bool("base_case_verified"), Some(true));
    assert_eq!(lemma.get_bool("step_verified"), Some(true));
    assert_eq!(lemma.get_u64("concrete_instances_verified"), Some(18));
    let product = report.get("binary_product_linearisation").expect("product");
    assert_eq!(product.get_bool("symbolic_proof_verified"), Some(true));
    assert_eq!(product.get_u64("verified_cases"), Some(8));
    let compression = report.get("chain_compression").expect("compression");
    assert_eq!(compression.get_u64("fixtures_total"), Some(2));
    assert_eq!(compression.get_u64("fixtures_refused"), Some(1));
    let totals = compression.get("totals").expect("totals");
    assert_eq!(totals.get_u64("relations"), Some(13));
    assert_eq!(totals.get_u64("chains_compressed"), Some(2));
    assert_eq!(totals.get_u64("chain_relations_replaced"), Some(7));
    assert_eq!(totals.get_u64("intermediate_carries_cancelled"), Some(5));
    assert_eq!(totals.get_u64("select_relations_replaced"), Some(1));
    assert!(totals.get_u64("telescope_certificate_bytes").unwrap_or(0) > 0);

    let out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["conditional-select", "--root", ".", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("cli");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed = json::parse_exact(&out.stdout).expect("cli json");
    validate_report(&parsed);
    assert_eq!(json::encode(&report), json::encode(&parsed));
}

fn carry_chain_steps() -> Vec<derive::Step> {
    let text = "\
0000000000000000 <carry_chain>:\n\
   0: adds x6, x6, x8\n\
   4: adcs x7, x7, xzr\n\
   8: adc x8, xzr, xzr\n";
    parse_disassembly(text)
}

#[test]
fn production_preflight_verifies_select_binary_product_and_chain_telescopes() {
    let steps = carry_chain_steps();
    let first = cs::production_preflight("arm", &steps, 4).expect("preflight");
    assert_eq!(first.limb_bits, 64);
    assert!(first.select_lemma_verified);
    assert!(first.binary_product_verified);
    assert_eq!(first.limb_count, 4);
    assert_eq!(first.limb_count_instances_verified, 2);
    assert!(first.carry_graph_built);
    assert_eq!(first.chains_checked, first.chains_symbolic_verified);
    assert!(first.chains_checked > 0);
    assert!(first.intermediate_carries_cancelled >= first.chains_checked);
    println!(
        "T11_127_7_PREFLIGHT carry_graph_built={} chains_checked={} chains_symbolic_verified={} intermediate_carries_cancelled={} select_lemma={} binary_product={} limb_count_instances={}",
        first.carry_graph_built,
        first.chains_checked,
        first.chains_symbolic_verified,
        first.intermediate_carries_cancelled,
        first.select_lemma_verified,
        first.binary_product_verified,
        first.limb_count_instances_verified
    );
    let json = first.to_json();
    assert_eq!(json.get_bool("select_lemma_verified"), Some(true));
    assert_eq!(json.get_bool("binary_product_verified"), Some(true));
    assert_eq!(json.get_u64("limb_count_instances_verified"), Some(2));
    assert_eq!(
        json.get_u64("chains_symbolic_verified"),
        Some(first.chains_symbolic_verified as u64)
    );

    // Unsupported architecture still checks the generic lemma/product and
    // never invents chain facts.
    let unknown = cs::production_preflight("unknown", &steps, 4).expect("preflight");
    assert!(unknown.select_lemma_verified);
    assert!(unknown.binary_product_verified);
    assert!(!unknown.carry_graph_built);
    assert_eq!(unknown.chains_checked, 0);
    assert_eq!(unknown.limb_count_instances_verified, 2);

    // Deterministic repeated run (no state leakage between calls).
    let second = cs::production_preflight("arm", &steps, 4).expect("preflight again");
    assert_eq!(first, second);
}
