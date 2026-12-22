//! T11.127.4 tests: theory exploration, anti-unification, generic induction
//! conjecture check, discovery-logged lemma library, measured reuse and verified
//! literature comparison.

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
    assert!(conjecture.statement.contains("anti-unified from 16"));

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
fn library_files_lemma_with_discovery_log_and_measures_reuse() {
    let (certs, anti, conjecture) = collection();
    let library = te::build_library(&certs, &anti, &conjecture).expect("library");
    assert_eq!(library.len(), 1);
    assert_eq!(library.ids(), vec![te::TELESCOPE_LEMMA_ID.to_string()]);
    let lemma = library.get(te::TELESCOPE_LEMMA_ID).expect("lemma");
    lemma.validate().expect("lemma validates");
    assert!(!lemma.discovery_log.human_proof_leakage);
    assert_eq!(lemma.discovery_log.source_certificates.len(), 16);
    assert!(!lemma.discovery_log.construction_steps.is_empty());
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
}

#[test]
fn report_is_deterministic_schema_valid_and_literature_is_verified() {
    let report = te::build_report().expect("report");
    validate_report(&report);
    let second = te::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));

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
        assert!(!source.get_str("verified_via").unwrap_or("").is_empty());
    }
    assert_eq!(te::LITERATURE_SOURCES.len(), 6);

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
