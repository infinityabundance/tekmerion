//! T11.127.8 tests: all nine obstruction classes, candidate resolutions,
//! rational/domain separation, committed dump/fixture counts, fail-closed
//! refusal on unknown/malformed evidence and schema-valid deterministic report.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::obstruction_domains as od;
use tekmerion::tools::schema_validate;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn evidence(features: &[&str], rational_witness: bool) -> od::ObstructionEvidence {
    let mut set = BTreeSet::new();
    for feature in features {
        set.insert((*feature).to_string());
    }
    od::ObstructionEvidence {
        id: "synthetic:item".to_string(),
        source: "test".to_string(),
        features: set,
        rational_linear_witness: rational_witness,
        summary: "synthetic".to_string(),
    }
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.obstruction-domains.v1.json"),
        report,
    )
    .expect("obstruction-domains report validates");
}

#[test]
fn classifies_all_nine_classes_with_resolution_and_separates_rational_from_domain() {
    let cases: &[(&[&str], bool, od::DomainClass, &str)] = &[
        (
            &["linear"],
            true,
            od::DomainClass::LinearUnderdetermination,
            "rational",
        ),
        (&["range"], false, od::DomainClass::RangeAmbiguity, "domain"),
        (
            &["binary"],
            false,
            od::DomainClass::BinaryAmbiguity,
            "domain",
        ),
        (
            &["integer"],
            false,
            od::DomainClass::IntegerAmbiguity,
            "domain",
        ),
        (
            &["modular"],
            false,
            od::DomainClass::ModularAmbiguity,
            "domain",
        ),
        (
            &["quotient"],
            false,
            od::DomainClass::QuotientAmbiguity,
            "domain",
        ),
        (
            &["nonlinear"],
            false,
            od::DomainClass::NonlinearAmbiguity,
            "domain",
        ),
        (
            &["iterative"],
            false,
            od::DomainClass::IterativeAmbiguity,
            "domain",
        ),
        (
            &["conditional"],
            false,
            od::DomainClass::ConditionalAmbiguity,
            "domain",
        ),
    ];
    for (features, rational, expected, nature) in cases {
        let result = od::classify_evidence(&evidence(features, *rational)).expect("classify");
        assert_eq!(result.class, *expected, "features {features:?}");
        assert_eq!(result.nature, *nature);
        assert!(!result.candidate_resolution.is_empty());
        assert!(!result.resolution_steps.is_empty());
    }
    // No-class-token and unknown-feature refusal.
    assert!(matches!(
        od::classify_token("not_a_class"),
        Err(od::ClassifierError::UnknownClassToken { .. })
    ));
    assert_eq!(
        od::classify_token("nonlinear_ambiguity").unwrap(),
        od::DomainClass::NonlinearAmbiguity
    );
    let error = od::classify_evidence(&evidence(&["mystery"], false)).unwrap_err();
    assert!(
        matches!(error, od::ClassifierError::UnknownFeature { .. }),
        "{error}"
    );
    // Empty evidence with no rational witness is refused.
    let error = od::classify_evidence(&evidence(&[], false)).unwrap_err();
    assert!(
        matches!(error, od::ClassifierError::UnknownEvidence { .. }),
        "{error}"
    );
    // Rational witness alone selects the rational linear class.
    let result = od::classify_evidence(&evidence(&[], true)).expect("rational witness");
    assert_eq!(result.class, od::DomainClass::LinearUnderdetermination);
    assert_eq!(result.nature, "rational");
    // Precedence is deterministic: nonlinear outranks binary/linear.
    let result = od::classify_evidence(&evidence(&["linear", "binary", "nonlinear"], true))
        .expect("precedence");
    assert_eq!(result.class, od::DomainClass::NonlinearAmbiguity);
    assert_eq!(result.nature, "domain");
    assert!(result.rational_linear_witness);
}

#[test]
fn committed_dumps_and_fixtures_are_classified_with_measured_counts() {
    let report = od::build_report(&repo_root()).expect("report");
    validate_report(&report);
    let second = od::build_report(&repo_root()).expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));

    let classes = report.get_array("classes").expect("classes");
    assert_eq!(classes.len(), 9);
    for class in classes {
        assert!(class.get_str("token").is_some());
        assert!(class.get_str("candidate_resolution").is_some());
        assert!(!class.get_array("resolution_steps").unwrap().is_empty());
        assert!(class.get_str("nature").is_some());
    }
    let sources = report.get_array("sources").expect("sources");
    assert_eq!(sources.len(), 5);
    let branch = |name: &str| -> &Json {
        sources
            .iter()
            .find(|source| source.get_str("name") == Some(name))
            .unwrap_or_else(|| panic!("missing source {name}"))
    };
    let expected_branches: &[(&str, u64, u64, u64, u64, u64, u64)] = &[
        ("branch19", 13, 12, 1, 0, 1, 12),
        ("run11", 16, 12, 3, 1, 3, 13),
        ("run7", 9, 8, 1, 0, 1, 8),
    ];
    for (name, items, binary, linear, range, rational, domain) in expected_branches {
        let source = branch(name);
        assert_eq!(source.get_u64("items_classified"), Some(*items), "{name}");
        let counts = source.get("counts_by_class").unwrap();
        assert_eq!(counts.get_u64("binary_ambiguity"), Some(*binary), "{name}");
        assert_eq!(
            counts.get_u64("linear_underdetermination"),
            Some(*linear),
            "{name}"
        );
        assert_eq!(counts.get_u64("range_ambiguity"), Some(*range), "{name}");
        assert_eq!(
            source.get_u64("rational_obstructions"),
            Some(*rational),
            "{name}"
        );
        assert_eq!(
            source.get_u64("domain_obstructions"),
            Some(*domain),
            "{name}"
        );
    }
    let dsfb = branch("xcii744_dsfb_evidence");
    assert_eq!(dsfb.get_u64("items_classified"), Some(8));
    assert_eq!(dsfb.get_u64("skipped_not_obstruction"), Some(7));
    let dsfb_counts = dsfb.get("counts_by_class").unwrap();
    assert_eq!(dsfb_counts.get_u64("linear_underdetermination"), Some(2));
    assert_eq!(dsfb_counts.get_u64("range_ambiguity"), Some(3));
    assert_eq!(dsfb_counts.get_u64("nonlinear_ambiguity"), Some(1));
    assert_eq!(dsfb_counts.get_u64("quotient_ambiguity"), Some(1));
    assert_eq!(dsfb_counts.get_u64("iterative_ambiguity"), Some(1));

    let failures = branch("failure_store");
    assert!(failures.get_u64("items_classified").unwrap_or(0) > 0);
    assert!(failures.get_u64("skipped_not_obstruction").unwrap_or(0) > 0);

    let totals = report.get("totals").expect("totals");
    let total_items = totals.get_u64("items_classified").unwrap_or(0);
    let rational = totals.get_u64("rational_obstructions").unwrap_or(0);
    let domain = totals.get_u64("domain_obstructions").unwrap_or(0);
    assert!(total_items > 0);
    assert_eq!(rational + domain, total_items);
    let counts = totals.get("counts_by_class").unwrap();
    let sum: u64 = od::ALL_CLASSES
        .iter()
        .map(|class| counts.get_u64(class.token()).unwrap_or(0))
        .sum();
    assert_eq!(sum, total_items);
    // The report must honestly name unobserved classes rather than fabricate.
    let unobserved = totals
        .get_array("classes_not_observed")
        .expect("unobserved");
    assert_eq!(
        unobserved.len() + totals.get_array("classes_observed").unwrap().len(),
        9
    );
    let addendum = report
        .get_array("defeater_ledger_addendum")
        .expect("addendum");
    assert!(!addendum.is_empty());
    for entry in addendum {
        assert_eq!(entry.get_str("status"), Some("open"));
        assert!(entry.get_str("claim").is_some());
        assert!(entry.get_str("defeater").is_some());
        assert!(!entry.get_array("history").unwrap().is_empty());
    }
}

#[test]
fn malformed_inputs_and_missing_sources_are_refused() {
    // A temporary root with a malformed first branch dump must be refused.
    let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!(
        "tekmerion-t11-127-8-{}-{}",
        std::process::id(),
        serial
    ));
    let branch_dir = root.join("research/receipts/t11_134_14-measurements");
    fs::create_dir_all(&branch_dir).expect("temp dir");
    fs::write(
        branch_dir.join("branch19_branch_obstruction_explanation.json"),
        b"{ not json",
    )
    .expect("write malformed");
    let error = od::build_report(&root).unwrap_err();
    assert!(
        matches!(error, od::ClassifierError::Malformed { .. }),
        "{error}"
    );
    let _ = fs::remove_dir_all(&root);

    // Unknown class kind in a DSFB evidence fixture is refused too.
    let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!(
        "tekmerion-t11-127-8b-{}-{}",
        std::process::id(),
        serial
    ));
    let branch_dir = root.join("research/receipts/t11_134_14-measurements");
    fs::create_dir_all(&branch_dir).expect("temp dir");
    for name in [
        "branch19_branch_obstruction_explanation.json",
        "run11_branch_obstruction_explanation.json",
        "run7_branch_obstruction_explanation.json",
    ] {
        fs::write(
            branch_dir.join(name),
            br#"{"branch_obstruction":{"residual":{"binary_bitval_atoms":[],"nonbinary_bad_atoms":[]}}}"#,
        )
        .expect("write empty branch");
    }
    let evidence_dir = root.join("research/receipts");
    fs::write(
        evidence_dir.join("xcii744-dsfb-discovery-evidence.json"),
        br#"{"candidates":[{"candidate":0,"kind":"mystery_kind","status":"refused","refusal":{"kind":"x"}}]}"#,
    )
    .expect("write evidence");
    let error = od::build_report(&root).unwrap_err();
    assert!(
        matches!(error, od::ClassifierError::UnknownEvidence { .. }),
        "{error}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_report_validates_against_schema() {
    let out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["obstruction-domains", "--root", ".", "--json"])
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
}
