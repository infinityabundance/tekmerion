//! T11.127.4 tests: theory exploration, anti-unification, generic induction
//! conjecture check, discovery-logged lemma library, measured reuse and verified
//! literature comparison; T11.136.12 relabel, real-row corpus, power-of-2^64
//! discovery and HOL replay blocker.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;
use tekmerion::tools::theory_exploration as te;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.theory-learning.v1.json"),
        report,
    )
    .expect("report schema");
}

fn collection() -> (
    Vec<te::CollectedCertificate>,
    te::AntiUnificationResult,
    te::Conjecture,
) {
    let certs = te::collect_certificates().expect("certificates");
    let anti = te::anti_unify_certificates(&certs).expect("anti-unify");
    let conjecture = te::derive_conjecture(&certs, &anti).expect("conjecture");
    (certs, anti, conjecture)
}

#[test]
fn collects_verified_certificates_and_anti_unifies_shared_shape() {
    let (certs, anti, conjecture) = collection();
    assert_eq!(certs.len(), 16);
    assert!(certs
        .iter()
        .all(|cert| cert.concrete_verified && cert.symbolic_verified));
    assert!(certs.iter().all(|cert| cert.row_term_count == 5));
    assert!(certs.iter().all(|cert| cert.weights_are_powers));
    assert!(certs
        .iter()
        .all(|cert| cert.intermediate_carries_cancelled + 1 == cert.width));
    assert!(certs
        .iter()
        .all(|cert| cert.boundary_carries_remaining == 2));
    let widths: Vec<usize> = certs.iter().map(|cert| cert.width).collect();
    for width in 2..=9usize {
        assert!(widths.contains(&width), "missing width {width}");
    }

    assert_eq!(anti.matched_instances, 16);
    assert!(anti.row_pattern_variables > 0);
    assert!(anti.row_pattern_nodes > 1);
    assert!(anti.target_pattern_variables > 0);
    assert!(anti.target_pattern_nodes > 1);
    assert_eq!(anti.shared_row_term_count, 5);
    assert!(anti.all_weights_are_powers);
    assert!(anti.all_intermediate_carries_cancelled);
    assert!(anti.all_boundary_carries_two);
    assert!(conjecture.statement.contains("width"));
    assert!(conjecture
        .statement
        .contains("generalised from 16 constructed fixture certificates"));
    assert!(conjecture.statement.contains("constructed examples"));
    assert!(!conjecture
        .statement
        .contains("anti-unified from 16 self-generated"));
    assert!(conjecture
        .honest_label
        .starts_with("generalised_from_constructed_examples"));

    // The anti-unified pattern must describe every source certificate.
    assert!(matches!(anti.row_pattern, te::Term::App(_, _)));
    assert!(matches!(anti.target_pattern, te::Term::App(_, _)));
}

#[test]
fn generic_induction_schema_checks_base_and_symbolic_step() {
    let induction = te::check_generic_induction_conjecture().expect("induction check");
    assert!(induction.base_verified);
    assert!(induction.step_verified);
    assert!(induction.symbolic_n);
    assert!(induction.intermediate_carry_cancelled);
    assert_eq!(induction.base_width, 1);
    assert_eq!(induction.checked_widths, (1..=9).collect::<Vec<_>>());
    assert_eq!(induction.concrete_widths_verified, 9);
    assert!(induction.target_terms_base > 0);
    assert!(induction.target_terms_step > induction.target_terms_base);
}

#[test]
fn library_files_lemma_with_honest_origin_and_measures_reuse() {
    let (certs, anti, conjecture) = collection();
    let library = te::build_library(&certs, &anti, &conjecture).expect("library");
    assert_eq!(library.len(), 1);
    assert_eq!(library.ids(), vec![te::TELESCOPE_LEMMA_ID.to_string()]);
    let lemma = library.get(te::TELESCOPE_LEMMA_ID).expect("lemma");
    lemma.validate().expect("lemma validates");
    assert!(!lemma.discovery_log.human_proof_leakage);
    assert_eq!(
        lemma.discovery_log.origin_kind,
        te::ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES
    );
    assert!(lemma
        .discovery_log
        .origin
        .starts_with("generalised from 16 constructed"));
    assert!(lemma.discovery_log.origin.contains("not real branch"));
    assert!(lemma
        .discovery_log
        .kernel_theorem_status
        .contains("HOL replay"));
    assert!(lemma
        .discovery_log
        .kernel_theorem_status
        .contains("not a HOL Light kernel theorem"));
    assert_eq!(lemma.discovery_log.source_certificates.len(), 16);
    assert_eq!(lemma.discovery_log.source_provenance.len(), 16);
    assert!(lemma
        .discovery_log
        .source_provenance
        .iter()
        .all(|entry| entry.contains("constructed fixture")));
    assert_eq!(lemma.discovery_log.log_id, te::CONSTRUCTED_LEMMA_LOG_ID);
    assert!(!lemma.discovery_log.construction_steps.is_empty());
    assert!(lemma.statement.contains("constructed fixture certificates"));
    let digest = lemma.digest();
    assert_eq!(digest.len(), 64);

    let reuse = te::measure_lemma_reuse(&certs, &library).expect("reuse");
    assert_eq!(reuse.instances, 16);
    assert_eq!(reuse.lemma_reuses, 16);
    assert_eq!(reuse.steps_with_library, 16);
    assert!(reuse.steps_without_library > reuse.steps_with_library);
    assert_eq!(
        reuse.steps_reduced,
        reuse.steps_without_library - reuse.steps_with_library
    );
    assert!(reuse.certificate_bytes_without_library > reuse.certificate_bytes_with_library);
    assert!(reuse.certificate_bytes_reduced > 0);
    assert!(reuse.all_verified);
    assert!(reuse.applications.iter().all(|app| app.verified));

    // Round-trip through JSON preserves the library and digest validation.
    let doc = library.to_json();
    let restored = te::LemmaLibrary::from_json(&doc).expect("from_json");
    assert_eq!(restored.ids(), library.ids());
    let restored_lemma = restored.get(te::TELESCOPE_LEMMA_ID).unwrap();
    assert_eq!(restored_lemma.digest(), digest);

    // Tampering with the statement invalidates the digest.
    let mut tampered = doc.clone();
    {
        let lemmas = tampered
            .as_obj_mut()
            .unwrap()
            .get_mut("lemmas")
            .unwrap()
            .as_array_mut()
            .unwrap();
        lemmas[0].as_obj_mut().unwrap().insert(
            "statement".to_string(),
            Json::Str("tampered statement".to_string()),
        );
    }
    assert!(te::LemmaLibrary::from_json(&tampered).is_err());

    // Human proof leakage in a discovery log is refused directly.
    let mut bad_lemma = lemma.clone();
    bad_lemma.discovery_log.human_proof_leakage = true;
    assert!(bad_lemma.validate().is_err());

    // An unknown or missing origin_kind is refused.
    let mut bad_origin = lemma.clone();
    bad_origin.discovery_log.origin_kind = "self-certified".to_string();
    assert!(bad_origin.validate().is_err());
    let mut missing_origin = lemma.clone();
    missing_origin.discovery_log.origin_kind = String::new();
    assert!(missing_origin.validate().is_err());
}

#[test]
fn real_branch_corpus_parses_committed_rows_and_exceeds_five_programs() {
    let corpus = te::collect_real_row_corpus(&repo_root()).expect("real corpus");
    assert!(
        corpus.programs.len() > 5,
        "expected well past five programs, got {}",
        corpus.programs.len()
    );
    assert_eq!(corpus.programs.len(), 17);
    assert_eq!(corpus.distinct_dump_digests, 17);
    assert_eq!(corpus.distinct_combination_digests, 8);
    assert_eq!(corpus.dump_row_instances, 5162);
    assert_eq!(corpus.elimination_combination_instances, 114);
    assert_eq!(corpus.total_real_instances, 5276);
    assert_eq!(corpus.constructed_fixture_instances, 16);
    assert_eq!(corpus.rows_with_two_to_64_coefficient, 2492);
    assert_eq!(corpus.carry_row_family_instances, 777);
    assert!(corpus.all_terms_exact_integers);

    let expected = [
        (
            "research/receipts/t11_126_11-measurements/run11_dump.txt",
            "f1948bcb5d24789f2f6949ec0d39172f5d18d1f69559f6be4ad801d68092e6a0",
            305usize,
        ),
        (
            "research/receipts/t11_126_11-measurements/branch19_dump.txt",
            "6a46ce3cc2f992810f928ee207ba66a9037332c65200c0991bb7db491b0c519b",
            264usize,
        ),
        (
            "research/receipts/t11_135_1-measurements/branch33_dump.txt",
            "e757bc418ea2c5ba46608daa242161748eb39d001cb6a24dc0cffb8c768ab8f0",
            268usize,
        ),
        (
            "tests/fixtures/t11_131_7i/run7_dump.txt",
            "682d10a5cf2957cf55b7d06fe7b7d2f9a3865aad1e42474c221fcc202fe39b78",
            301usize,
        ),
    ];
    for (path, sha, rows) in expected {
        let source = corpus
            .sources
            .iter()
            .find(|source| source.path == path)
            .unwrap_or_else(|| panic!("missing real source {path}"));
        assert_eq!(source.sha256, sha);
        assert_eq!(source.dump_rows, rows);
        assert_eq!(source.kind, te::REAL_DUMP_ROW_KIND);
        assert!(source
            .program
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_'));
    }

    let branch33_rows = corpus
        .sources
        .iter()
        .find(|source| source.path == "research/receipts/t11_135_1-measurements/branch33_rows.json")
        .expect("branch33 rows source");
    assert_eq!(
        branch33_rows.sha256,
        "c8d20a8a4157222d0941a0a5f3decbdffa632995beb71fb4b55c96fdd30d0324"
    );
    assert_eq!(branch33_rows.combinations, 36);
    assert_eq!(branch33_rows.kind, te::REAL_COMBINATION_KIND);
    assert_eq!(
        branch33_rows.source_dump_path.as_deref(),
        Some("research/receipts/t11_135_1-measurements/branch33_dump.txt")
    );
    assert_eq!(
        branch33_rows.source_dump_sha256.as_deref(),
        Some("e757bc418ea2c5ba46608daa242161748eb39d001cb6a24dc0cffb8c768ab8f0")
    );

    // Every listed source is distinct by sha256 or explicitly marked duplicate.
    for source in &corpus.sources {
        assert_eq!(source.sha256.len(), 64);
        if let Some(canonical) = &source.duplicate_of {
            assert_ne!(canonical, &source.path);
        }
    }
    assert!(corpus.sources.iter().any(|s| s.duplicate_of.is_some()));
    assert!(!corpus.example_real_rows.is_empty());
    assert!(!corpus.example_real_combinations.is_empty());
    assert!(corpus
        .example_real_rows
        .iter()
        .all(|entry| entry.contains("#sha256=")));
    assert!(corpus
        .example_real_combinations
        .iter()
        .all(|entry| entry.contains("#sha256=")));
}

#[test]
fn real_row_anti_unification_emerges_power_of_two_64_and_logs_discovery() {
    let corpus = te::collect_real_row_corpus(&repo_root()).expect("real corpus");
    let anti = te::anti_unify_real_rows(&corpus).expect("real anti-unification");
    assert_eq!(anti.carry_row_instances, 777);
    assert_eq!(anti.carry_row_source_files, 17);
    assert_eq!(anti.carry_row_programs, 17);
    assert!(anti.carry_row_all_match);
    assert!(anti.carry_row_pattern_contains_two_to_64);
    assert_eq!(anti.carry_row_exact_profile_instances, 776);
    assert!(json::encode(&anti.carry_row_pattern.to_json()).contains("18446744073709551616"));
    assert!(
        json::encode(&anti.carry_row_coefficient_profile_pattern.to_json())
            .contains("18446744073709551616")
    );

    assert_eq!(anti.combination_instances, 114);
    assert_eq!(anti.combination_source_files, 8);
    assert_eq!(anti.combination_programs, 4);
    assert!(anti.all_source_multipliers_signed_powers_of_two_64);
    assert!(anti.all_match);
    assert_eq!(anti.source_multiplier_min_exponent, Some(0));
    assert_eq!(anti.source_multiplier_max_exponent, Some(3));
    assert_eq!(anti.combinations_with_positive_exponent_multiplier, 94);
    assert_eq!(anti.combinations_with_two_to_64_coefficient, 111);
    for expected_value in [
        "-1",
        "-18446744073709551616",
        "1",
        "18446744073709551616",
        "340282366920938463463374607431768211456",
        "6277101735386680763835789423207666416102355444464034512896",
    ] {
        assert!(
            anti.source_multiplier_values.contains_key(expected_value),
            "missing multiplier {expected_value}"
        );
    }
    // Every multiplier pattern group keeps the exact power-of-two-64 functor.
    for group in &anti.multiplier_patterns {
        assert!(group.all_match);
        assert!(json::encode(&group.pattern.to_json()).contains("signed_power_of_two_64"));
    }
    for group in &anti.combined_relation_patterns {
        assert!(group.all_match);
    }

    let finding = te::analyze_power_of_two_64(&corpus, &anti);
    assert!(finding.emerged);
    assert!(finding.logged_as_discovered);
    assert_eq!(
        finding.discovery_log_id.as_deref(),
        Some(te::POWER_TWO64_DISCOVERY_LOG_ID)
    );
    assert_eq!(finding.real_dump_rows_with_two_to_64_coefficient, 2492);
    assert_eq!(finding.dump_row_instances, 5162);
    assert_eq!(finding.carry_row_family_instances, 777);
    assert!(finding.all_source_multipliers_signed_powers_of_two_64);
    assert_eq!(finding.combination_instances, 114);
    assert_eq!(finding.source_multiplier_min_exponent, Some(0));
    assert_eq!(finding.source_multiplier_max_exponent, Some(3));
    assert!(finding.conclusion.starts_with("discovered:"));
    assert!(finding.carried_provenance.iter().any(|entry| {
        entry.contains(
            "run11_dump.txt#sha256=f1948bcb5d24789f2f6949ec0d39172f5d18d1f69559f6be4ad801d68092e6a0"
        )
    }));
    assert!(finding
        .carried_provenance
        .iter()
        .any(|entry| entry.contains("branch33_rows.json#sha256=c8d20a8a")));

    let log =
        te::build_power_of_two_64_discovery_log(&corpus, &anti, &finding).expect("discovered log");
    log.validate().expect("log validates");
    assert_eq!(log.log_id, te::POWER_TWO64_DISCOVERY_LOG_ID);
    assert_eq!(log.origin_kind, te::ORIGIN_DISCOVERED);
    assert!(!log.human_proof_leakage);
    assert!(log.origin.contains("real branch"));
    assert!(log.kernel_theorem_status.contains("HOL replay"));
    assert!(!log.source_certificates.is_empty());
    assert!(log
        .source_provenance
        .iter()
        .any(|entry| entry.contains("run11_dump.txt:sha256=f1948bcb")));
    assert!(log
        .source_provenance
        .iter()
        .any(|entry| entry.contains("branch33_dump.txt:sha256=e757bc41")));
    assert!(log
        .anti_unification_pattern
        .contains("18446744073709551616"));
    assert!(log.conjecture.contains("2^64"));
}

#[test]
fn report_is_deterministic_schema_valid_and_records_honest_labels_and_blocker() {
    let report = te::build_report().expect("report");
    validate_report(&report);
    let second = te::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));

    let origin = report.get("origin_labelling").expect("origin_labelling");
    assert_eq!(
        origin.get_str("constructed_capability_id"),
        Some(te::TELESCOPE_LEMMA_ID)
    );
    assert_eq!(
        origin.get_str("constructed_origin_kind"),
        Some(te::ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES)
    );
    assert_eq!(
        origin.get_str("constructed_label"),
        Some("generalised from constructed examples")
    );
    assert_eq!(origin.get_u64("constructed_source_certificates"), Some(16));
    assert_eq!(origin.get_u64("real_branch_instances"), Some(5276));
    assert_eq!(origin.get_bool("human_proof_leakage"), Some(false));

    let collection = report.get("collection").expect("collection");
    assert_eq!(
        collection.get_str("origin_kind"),
        Some(te::ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES)
    );
    assert_eq!(collection.get_bool("not_real_branch_rows"), Some(true));

    let real_corpus = report.get("real_row_corpus").expect("real_row_corpus");
    assert_eq!(real_corpus.get_u64("distinct_programs"), Some(17));
    assert_eq!(real_corpus.get_u64("total_real_instances"), Some(5276));
    assert_eq!(real_corpus.get_u64("dump_row_instances"), Some(5162));
    assert_eq!(
        real_corpus.get_u64("elimination_combination_instances"),
        Some(114)
    );
    assert_eq!(
        real_corpus.get_u64("constructed_fixture_instances"),
        Some(16)
    );
    assert_eq!(
        real_corpus.get_str("constructed_fixture_origin_kind"),
        Some(te::ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES)
    );

    let anti = report
        .get("real_row_anti_unification")
        .expect("real_row_anti_unification");
    let carry = anti.get("carry_row_family").expect("carry family");
    assert_eq!(carry.get_u64("matched_instances"), Some(777));
    assert_eq!(carry.get_bool("row_pattern_contains_two_to_64"), Some(true));
    assert_eq!(carry.get_u64("exact_2_64_1_m1_m1_m1_instances"), Some(776));
    assert_eq!(carry.get_bool("all_match"), Some(true));
    let combos = anti
        .get("elimination_combinations")
        .expect("elimination combinations");
    assert_eq!(
        combos.get_bool("all_source_multipliers_signed_powers_of_two_64"),
        Some(true)
    );
    assert_eq!(combos.get_u64("matched_instances"), Some(114));
    assert_eq!(combos.get_u64("source_multiplier_max_exponent"), Some(3));
    assert_eq!(
        combos.get_u64("combinations_with_positive_exponent_multiplier"),
        Some(94)
    );

    let finding = report
        .get("power_of_two_64_finding")
        .expect("power_of_two_64_finding");
    assert_eq!(finding.get_bool("emerged"), Some(true));
    assert_eq!(finding.get_bool("logged_as_discovered"), Some(true));
    assert_eq!(
        finding.get_str("discovery_log_id"),
        Some(te::POWER_TWO64_DISCOVERY_LOG_ID)
    );
    assert_eq!(
        finding.get_u64("real_dump_rows_with_two_to_64_coefficient"),
        Some(2492)
    );

    let logs = report.get_array("discovery_logs").expect("discovery_logs");
    assert_eq!(logs.len(), 2);
    assert_eq!(
        logs[0].get_str("log_id"),
        Some(te::CONSTRUCTED_LEMMA_LOG_ID)
    );
    assert_eq!(
        logs[0].get_str("origin_kind"),
        Some(te::ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES)
    );
    assert_eq!(
        logs[1].get_str("log_id"),
        Some(te::POWER_TWO64_DISCOVERY_LOG_ID)
    );
    assert_eq!(logs[1].get_str("origin_kind"), Some(te::ORIGIN_DISCOVERED));
    assert!(logs[0]
        .get_str("origin")
        .unwrap_or("")
        .contains("constructed"));
    assert!(!logs[0]
        .get_str("origin")
        .unwrap_or("")
        .contains("self-generated"));
    assert!(logs[1]
        .get_str("origin")
        .unwrap_or("")
        .contains("real branch"));

    let blocker = report
        .get("hol_replay_blocker")
        .expect("hol_replay_blocker");
    assert_eq!(
        blocker.get_bool("native_check_is_hol_kernel_theorem"),
        Some(false)
    );
    assert_eq!(blocker.get_bool("kernel_theorem_claimed"), Some(false));
    assert_eq!(blocker.get_str("status"), Some("open"));
    assert!(blocker
        .get_str("blocker")
        .unwrap_or("")
        .contains("HOL replay"));
    assert!(blocker
        .get_str("full_statement")
        .unwrap_or("")
        .contains("not a HOL Light kernel theorem"));

    let library = report.get("library").expect("library");
    assert_eq!(library.get_u64("lemma_count"), Some(1));
    assert_eq!(library.get_u64("discovery_logs"), Some(1));
    let reuse = library.get("reuse").expect("reuse");
    assert_eq!(reuse.get_u64("lemma_reuses"), Some(16));
    assert!(reuse.get_u64("steps_reduced").unwrap_or(0) > 0);
    assert!(reuse.get_u64("certificate_bytes_reduced").unwrap_or(0) > 0);

    let literature = report.get("literature_comparison").expect("literature");
    let sources = literature.get_array("sources").expect("sources");
    assert!(sources.len() >= 6);
    let names: Vec<&str> = sources
        .iter()
        .filter_map(|source| source.get_str("name"))
        .collect();
    for expected in ["QuickSpec", "Hipster", "DreamCoder", "LEGO-Prover"] {
        assert!(names.contains(&expected), "missing {expected}");
    }
    for source in sources {
        assert!(source
            .get_str("identifier")
            .unwrap_or("")
            .starts_with("arXiv:"));
        assert!(source
            .get_str("url")
            .unwrap_or("")
            .starts_with("https://arxiv.org/abs/"));
        assert!(!source.get_str("title").unwrap_or("").is_empty());
        assert!(
            !source.get_str("verified_by").unwrap_or("").is_empty()
                || !source.get_str("verified_via").unwrap_or("").is_empty()
        );
    }
    assert_eq!(te::LITERATURE_SOURCES.len(), 6);

    let provenance = report.get("provenance").expect("provenance");
    assert_eq!(provenance.get_bool("human_proof_leakage"), Some(false));
    assert_eq!(provenance.get_u64("real_row_programs"), Some(17));
    assert_eq!(provenance.get_u64("real_row_instances"), Some(5276));
    assert_eq!(
        provenance.get_str("constructed_origin_kind"),
        Some(te::ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES)
    );

    let out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["theory-exploration", "--json"])
        .current_dir(&repo_root())
        .output()
        .expect("run cli");
    assert!(out.status.success());
    let cli_report = json::parse_exact(&out.stdout).expect("cli json");
    validate_report(&cli_report);
    assert_eq!(json::encode(&report), json::encode(&cli_report));
}
