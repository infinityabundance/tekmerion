//! T11.118.13 — compositional width-parametric proof construction tests.
//! Native Rust only; no Python, no HOL build, no protected path access.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::width_parametric as wp;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn assert_no_special_cases(text: &str) {
    let lower = text.to_ascii_lowercase();
    for forbidden in [
        "montmul", "p256", "p384", "p521", "tomont", "arm.", "x86.", "t11.", "mont_", "dev_",
    ] {
        assert!(
            !lower.contains(forbidden),
            "generic statement contains forbidden token `{forbidden}`: {text}"
        );
    }
    let mut run = 0usize;
    for b in text.bytes() {
        if b.is_ascii_digit() {
            run += 1;
            assert!(
                run <= 2,
                "generic statement contains a numeric literal run: {text}"
            );
        } else {
            run = 0;
        }
    }
}

#[test]
fn generic_lemmas_are_width_parametric_and_verified_once() {
    let (lemmas, _) = wp::build_generic_lemmas().expect("generic lemmas");
    assert_eq!(lemmas.len(), wp::Family::ALL.len());
    assert_eq!(
        wp::Family::WeightedWordlist.generic_statement(),
        "forall B xs. weighted_sum(B, xs) = bignum_of_wordlist_at(B, xs)"
    );
    for lemma in &lemmas {
        assert!(lemma.verified, "{}", lemma.id);
        assert_eq!(lemma.symbolic_width, "n");
        assert!(!lemma.checks.is_empty());
        assert!(lemma.checks.iter().all(|record| record.verified));
        assert_no_special_cases(lemma.statement);
        assert!(!lemma.statement.is_empty());
    }
    let (composition, _) = wp::build_generic_composition_lemmas().expect("composition lemmas");
    assert_eq!(composition.len(), 2);
    assert!(composition.iter().all(|lemma| lemma.verified));
    for lemma in &composition {
        assert!(lemma.symbolic_width.contains('b'));
        assert_no_special_cases(lemma.statement);
    }
    assert!(wp::LEMMA_PROVENANCE.contains("hand-supplied"));
    assert!(wp::WEIGHTED_WORDLIST_GENERALITY_NOTE.contains("bignum_of_wordlist_at"));

    // Deterministic operation reports.
    let first =
        wp::operation_report_json(wp::MEASUREMENT_WIDTHS, wp::DEFAULT_BLOCK_SIZE).expect("report");
    let second = wp::operation_report_json(wp::MEASUREMENT_WIDTHS, wp::DEFAULT_BLOCK_SIZE)
        .expect("report again");
    assert_eq!(first, second);
}

#[test]
fn conversion_verifies_widths_four_to_twelve_and_reduces_operation_scaling() {
    let (results, lemmas, composition, generic_ops, after_total) =
        wp::operation_measurements(wp::MEASUREMENT_WIDTHS, wp::DEFAULT_BLOCK_SIZE)
            .expect("measurements");
    assert_eq!(results.len(), wp::MEASUREMENT_WIDTHS.len());
    assert_eq!(lemmas.len(), 8);
    assert_eq!(composition.len(), 2);
    assert!(lemmas.iter().all(|lemma| lemma.verified));
    assert!(composition.iter().all(|lemma| lemma.verified));
    assert!(generic_ops.weighted_ops() > 0);
    assert!(after_total.weighted_ops() > 0);

    let mut previous_before = 0u64;
    let mut previous_after = 0u64;
    for result in &results {
        assert!(result.before_verified, "before width {}", result.width);
        assert!(result.after_verified, "after width {}", result.width);
        let before = result.before_ops.weighted_ops();
        let after = result.after_ops.weighted_ops();
        assert!(before > 0 && after > 0);
        assert!(
            before > after,
            "width {}: before {before} should exceed after {after}",
            result.width
        );
        assert!(
            before > previous_before,
            "before ops must grow with width at {}",
            result.width
        );
        assert!(
            after >= previous_after,
            "after ops must be monotone at {}",
            result.width
        );
        previous_before = before;
        previous_after = after;
    }
    let last = results.last().expect("last");
    assert!(last.width == 12);
    let ratio_ppm = (last.before_ops.weighted_ops() as u128 * 1_000_000)
        / last.after_ops.weighted_ops() as u128;
    assert!(
        ratio_ppm > 10_000_000,
        "expected more than 10x at width 12, got {ratio_ppm} ppm"
    );

    let report = wp::build_operation_report(wp::MEASUREMENT_WIDTHS, wp::DEFAULT_BLOCK_SIZE)
        .expect("operation report");
    assert_eq!(
        report.get("schema").and_then(Json::as_str),
        Some(wp::SCHEMA)
    );
    assert_eq!(report.get("task").and_then(Json::as_str), Some(wp::TASK));
    let totals = report.get("totals").expect("totals");
    let before_exp = totals
        .get("before_scaling_exponent_milli")
        .and_then(Json::as_i64)
        .expect("before exponent");
    let after_exp = totals
        .get("after_scaling_exponent_milli")
        .and_then(Json::as_i64)
        .expect("after exponent");
    assert!(
        before_exp > after_exp,
        "before exponent {before_exp} should exceed after exponent {after_exp}"
    );
    assert!(
        before_exp - after_exp >= 300,
        "expected a clear exponent drop, got before={before_exp} after={after_exp}"
    );
    assert!(wp::verify_widths(wp::SCALING_WIDTHS, wp::DEFAULT_BLOCK_SIZE).expect("scaling"));
}

#[test]
fn committed_assets_supply_generic_lemmas_and_every_width_parameter() {
    let check = wp::check_committed_assets(&repo_root()).expect("committed assets");
    assert!(check.all_present, "missing: {:?}", check.missing);
    assert_eq!(check.widths_checked, 6);
    assert_eq!(check.families_checked, 48);
    assert!(check.missing.is_empty());
    for width in wp::COMMITTED_WIDTHS {
        let params = wp::family_parameters(*width).expect("parameters");
        assert_eq!(params.width, *width);
        assert_eq!(params.limb_bits, 64);
        assert_eq!(params.modulus.add(&params.constant), params.power);
        assert!(params.modulus.sign() > 0);
        assert!(!params.constant.is_even());
    }
}

#[test]
fn instantiation_refuses_tampered_parameters_and_bad_requests() {
    let (lemmas, _) = wp::build_generic_lemmas().expect("lemmas");
    let params = wp::family_parameters(4).expect("params");
    let mut tampered = params.clone();
    tampered.modulus = tampered
        .modulus
        .add(&wp::family_parameters(4).unwrap().constant);
    assert!(matches!(
        wp::instantiate_family(
            wp::Family::TelescopeAdd,
            4,
            &tampered,
            &lemmas,
            wp::DEFAULT_BLOCK_SIZE
        ),
        Err(wp::WidthError::InvalidParameter { .. })
    ));
    assert_eq!(wp::family_parameters(0), Err(wp::WidthError::ZeroWidth));
    assert!(matches!(
        wp::family_parameters(1025),
        Err(wp::WidthError::WidthTooLarge { .. })
    ));
    assert!(matches!(
        wp::instantiate_family(
            wp::Family::TelescopeAdd,
            0,
            &params,
            &lemmas,
            wp::DEFAULT_BLOCK_SIZE
        ),
        Err(wp::WidthError::ZeroWidth)
    ));
    assert!(matches!(
        wp::instantiate_family(
            wp::Family::TelescopeAdd,
            4,
            &params,
            &[],
            wp::DEFAULT_BLOCK_SIZE
        ),
        Err(wp::WidthError::LemmaMissing { .. })
    ));
    assert!(matches!(
        wp::instantiate_family(wp::Family::TelescopeAdd, 4, &params, &lemmas, 0),
        Err(wp::WidthError::InvalidParameter { .. })
    ));
}

#[test]
fn compositional_telescopes_verify_for_several_block_sizes_and_large_widths() {
    let (lemmas, _) = wp::build_generic_lemmas().expect("lemmas");
    for width in [4usize, 5, 6, 7, 8, 9, 10, 11, 12, 16, 24] {
        let params = wp::family_parameters(width).expect("params");
        for block_size in [1usize, 2, 3, 4, 5] {
            for family in [wp::Family::TelescopeAdd, wp::Family::TelescopeProd] {
                let instantiation =
                    wp::instantiate_family(family, width, &params, &lemmas, block_size)
                        .expect("instantiation");
                assert!(
                    instantiation.verified,
                    "{} width {width} block {block_size}",
                    family.id()
                );
                assert_eq!(instantiation.width, width);
                assert_eq!(instantiation.blocks, (width + block_size - 1) / block_size);
                assert!(instantiation
                    .compact_statement
                    .contains(&format!("{width}")));
            }
        }
    }
}

#[test]
fn cli_ops_only_is_deterministic_and_measured_report_is_well_formed() {
    let bin = env!("CARGO_BIN_EXE_width_parametric");
    let args = ["--ops-only", "--widths", "4,5,6,7,8,9,10,11,12"];
    let first = Command::new(bin)
        .args(&args)
        .output()
        .expect("run width_parametric");
    assert_eq!(
        first.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let second = Command::new(bin)
        .args(&args)
        .output()
        .expect("run width_parametric again");
    assert_eq!(first.stdout, second.stdout);
    let parsed = json::parse(&first.stdout).expect("valid JSON");
    assert_eq!(
        parsed.get("schema").and_then(Json::as_str),
        Some(wp::SCHEMA)
    );
    let results = parsed
        .get("results")
        .and_then(Json::as_array)
        .expect("results");
    assert_eq!(results.len(), 9);
    for entry in results {
        assert_eq!(
            entry.get("before_verified").and_then(Json::as_bool),
            Some(true)
        );
        assert_eq!(
            entry.get("after_verified").and_then(Json::as_bool),
            Some(true)
        );
    }

    let measured = Command::new(bin)
        .args(["--widths", "4,5,6,7,8,9", "--iterations", "2"])
        .output()
        .expect("run measured");
    assert_eq!(
        measured.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&measured.stderr)
    );
    let parsed = json::parse(&measured.stdout).expect("valid measured JSON");
    let timing = parsed
        .get("timing")
        .and_then(Json::as_array)
        .expect("timing rows");
    assert_eq!(timing.len(), 6);
    for row in timing {
        assert!(
            row.get("before_wall_ms")
                .and_then(Json::as_f64)
                .unwrap_or(-1.0)
                >= 0.0
        );
        assert!(
            row.get("after_wall_ms")
                .and_then(Json::as_f64)
                .unwrap_or(-1.0)
                >= 0.0
        );
    }
    let committed = parsed.get("committed_assets").expect("committed assets");
    assert_eq!(
        committed.get("all_present").and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        committed.get("widths_checked").and_then(Json::as_u64),
        Some(6)
    );
    assert_eq!(
        committed.get("families_checked").and_then(Json::as_u64),
        Some(48)
    );
    assert!(parsed
        .get("production_blocker")
        .and_then(Json::as_str)
        .is_some());
}

#[test]
fn hol_width_lemmas_file_and_runner_carry_the_ten_bindings() {
    let root = repo_root();
    let ml = std::fs::read_to_string(root.join("research/dev-corpus/shared/mont_width_lemmas.ml"))
        .expect("mont_width_lemmas.ml exists");
    let check =
        std::fs::read_to_string(root.join("research/dev-corpus/mont/mont_width_lemmas_check.ml"))
            .expect("mont_width_lemmas_check.ml exists");
    let runner = std::fs::read_to_string(
        root.join("research/dev-corpus/mont/run_mont_width_lemmas_check.sh"),
    )
    .expect("run_mont_width_lemmas_check.sh exists");
    let names = [
        "WEIGHTED_WORDLIST_WIDTH",
        "SUM_WORD_LT_R_WIDTH",
        "SELECT_SUM_WIDTH",
        "TELESCOPE_ADD_WIDTH",
        "TELESCOPE_PROD_WIDTH",
        "EQ_TO_MONT_WIDTH",
        "T_LT_2P_WIDTH",
        "TV_REASSOC_WIDTH",
        "TELESCOPE_ADD_COMPOSITION_WIDTH",
        "TELESCOPE_PROD_COMPOSITION_WIDTH",
    ];
    let tidy_names = [
        "WEIGHTED_WORDLIST_64_SPECIALIZATION",
        "WEIGHTED_WORDLIST_32_HALVES",
        "TELESCOPE_ADD_COMPOSITION_WIDTH_2_4_6",
        "TELESCOPE_PROD_COMPOSITION_WIDTH_2_4_SHIFT",
        "TELESCOPE_ADD_REAL_2_4_6",
    ];
    assert!(!ml.contains("new_axiom"), "proof file must not add axioms");
    assert!(
        ml.contains("HAND-SUPPLIED STATEMENT (decision 0038"),
        "proof file must label the ten statements as hand-supplied under decision 0038"
    );
    assert!(
        ml.contains("bignum_of_wordlist_at"),
        "proof file must contain the general-base fold"
    );
    assert!(
        check.contains("hand-supplied-decision-0038"),
        "check driver must label the ten statements as hand-supplied"
    );
    for name in names.iter().chain(tidy_names.iter()) {
        assert!(
            ml.contains(&format!("let {name} = prove(")),
            "missing HOL proof binding {name}"
        );
        assert!(
            check.contains(name),
            "missing report binding {name} in check driver"
        );
    }
    assert!(
        ml.matches(" = prove(").count() >= names.len() + tidy_names.len(),
        "the proof file must contain the ten width lemmas and the tidy theorems"
    );
    assert!(runner.contains("tools/cap.sh"), "runner must be capped");
    assert!(
        runner.contains("===MONT_WIDTH_LEMMAS_OK (count=10)==="),
        "runner must fail closed on a missing OK marker"
    );
    assert!(
        runner.contains("===MONT_WIDTH_TIDY_OK (count=5)==="),
        "runner must fail closed on a missing tidy OK marker"
    );
}

#[test]
fn discovery_experiment_hides_hand_lemmas_and_reports_honest_negative() {
    let experiment = wp::run_discovery_experiment().expect("discovery experiment");
    assert!(experiment.hand_supplied_lemmas_hidden);
    assert!(experiment.engine_certificates_verified);
    assert_eq!(experiment.engine_certificates_collected, 16);
    assert_eq!(experiment.engine_widths, vec![2, 3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(experiment.engine_anti_unified_instances, 16);
    assert!(experiment.engine_induction_base_verified);
    assert!(experiment.engine_induction_step_verified);
    assert_eq!(experiment.hand_supplied_statement_count, 10);
    assert_eq!(experiment.exact_statement_matches, 0);
    assert!(experiment.matched_ids.is_empty());
    assert_eq!(experiment.schema_adjacent_ids, vec!["telescope_add"]);
    assert_eq!(experiment.statements.len(), 10);
    assert!(experiment
        .statements
        .iter()
        .filter(|entry| entry.id == "telescope_add")
        .all(|entry| !entry.exact_match && entry.schema_adjacent));
    assert!(experiment
        .statements
        .iter()
        .filter(|entry| entry.id != "telescope_add")
        .all(|entry| !entry.exact_match && !entry.schema_adjacent));
    assert!(experiment.engine_row_pattern.contains("eq("));
    assert!(experiment.engine_target_pattern.contains("telescope("));
    assert!(experiment.honest_label.contains("negative"));
    assert!(experiment.exact_gap.contains("0/10"));

    let report = wp::discovery_experiment_json().expect("discovery json");
    let first = json::encode(&report);
    let second = json::encode(&wp::discovery_experiment_json().expect("again"));
    assert_eq!(first, second);
    assert_eq!(
        report
            .get("hand_supplied_lemmas_hidden")
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        report.get("exact_statement_matches").and_then(Json::as_u64),
        Some(0)
    );
}
