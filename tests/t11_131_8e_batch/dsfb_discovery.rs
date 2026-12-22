//! Ported `dev/dsfb_discovery/test_discovery.py` (T11.131.8e).
//!
//! Exercises the native `dev_dsfb_discovery_discovery` library on committed
//! failure-store and variant-manifest data. No Python runtime, no protected
//! proof or answer text is opened.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use tekmerion::tools::dev_dsfb_discovery_discovery as dsfb;
use tekmerion::tools::json::Json;
use tekmerion::tools::py_json::J;

use crate::support::*;

fn repo() -> PathBuf {
    repo_root()
}

fn manifest() -> Json {
    dsfb::load_variant_manifest(
        &repo().join("research/experiments/xcii464/variant-manifest.json"),
    )
    .expect("variant manifest")
}

fn substitution_population() -> (Vec<dsfb::Failure>, Vec<dsfb::Failure>, Vec<dsfb::Failure>) {
    let manifest = manifest();
    let all = dsfb::substitution_variant_failures(&manifest, &dsfb::Split::default());
    let development: Vec<dsfb::Failure> = all
        .iter()
        .filter(|f| f.split == "development")
        .cloned()
        .collect();
    let heldout: Vec<dsfb::Failure> = all
        .iter()
        .filter(|f| f.split == "held_out")
        .cloned()
        .collect();
    (all, development, heldout)
}

fn store_failure(prefix: &str) -> dsfb::Failure {
    dsfb::load_failure_store(&repo())
        .expect("failure store")
        .into_iter()
        .find(|failure| failure.key.starts_with(prefix))
        .unwrap_or_else(|| panic!("no store failure with key prefix {prefix:?}"))
}

fn variant_count(manifest: &Json, operator: &str) -> usize {
    manifest
        .get("variants")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter(|v| v.get_str("operator") == Some(operator))
                .count()
        })
        .unwrap_or(0)
}

fn dir_hashes(root: &std::path::Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    fn visit(dir: &std::path::Path, out: &mut BTreeMap<String, String>) {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    visit(&path, out);
                } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
                    out.insert(
                        path.to_string_lossy().into_owned(),
                        sha256_file(&path),
                    );
                }
            }
        }
    }
    visit(root, &mut out);
    out
}

#[test]
fn r_level_names() {
    for (level, name, rank) in [
        ("R0", "obligation", 0),
        ("R1", "structural", 1),
        ("R2", "derivation", 2),
        ("R3", "representation", 3),
        ("R4", "capability", 4),
    ] {
        assert_eq!(dsfb::r_level_info(level), Some((name, rank)));
    }
    assert_eq!(dsfb::r_level_info("R9"), None);
}

#[test]
fn hierarchy_mapping_covers_all_levels() {
    let failures = dsfb::load_failure_store(&repo()).expect("store");
    assert_eq!(failures.len(), 10);
    let mut counts: BTreeMap<String, i64> = dsfb::R_ORDER
        .iter()
        .map(|level| ((*level).to_string(), 0))
        .collect();
    for failure in &failures {
        *counts.entry(failure.r_level.clone()).or_insert(0) += 1;
    }
    for level in dsfb::R_ORDER {
        assert!(counts[*level] > 0, "no failure classified at {level}");
    }
    assert_eq!(
        counts,
        [
            ("R0".to_string(), 1),
            ("R1".to_string(), 2),
            ("R2".to_string(), 3),
            ("R3".to_string(), 2),
            ("R4".to_string(), 2),
        ]
        .into_iter()
        .collect()
    );
}

#[test]
fn documented_marker_examples() {
    for (text, expected) in [
        ("InnerNotNested", "R1"),
        ("NoIndexedStore", "R2"),
        ("UncertifiedBound", "R3"),
        ("X_GEN_TAC", "R4"),
        ("MISSING_VERDICT", "R4"),
        ("plain obligation", "R0"),
    ] {
        assert_eq!(dsfb::classify_text(text).0, expected, "{text}");
    }
}

#[test]
fn inner_not_nested_store_event_is_r1() {
    let failure = store_failure("store:5020694644ce");
    assert_eq!(failure.r_level, "R1");
    assert_eq!(failure.level_name(), "structural");
}

#[test]
fn tactic_exception_store_event_is_r4() {
    let failure = store_failure("store:c39def44e61a");
    assert_eq!(failure.r_level, "R4");
    assert_eq!(failure.level_name(), "capability");
}

#[test]
fn representation_mismatch_diagnosis_overrides_text() {
    let failure = store_failure("store:317fe20b63c4");
    assert_eq!(failure.r_level, "R3");
    assert!(failure
        .markers
        .iter()
        .any(|marker| marker == "representation_mismatch"));
}

#[test]
fn rule_library_has_required_rules_and_valid_certificates() {
    let rules = dsfb::rule_library();
    let required = [
        "cfg_nested_loop",
        "flag_preserving_scan",
        "lea_as_address_add",
        "two_operand_address_build",
        "shape_selected_conjuncts",
    ];
    for name in required {
        assert!(
            rules.iter().any(|rule| rule.name == name),
            "missing rule {name}"
        );
    }
    for rule in &rules {
        assert!(!rule.predicate_doc.is_empty(), "{}", rule.name);
        assert!(!rule.obligations.is_empty(), "{}", rule.name);
        let cert = dsfb::validate_certificate(&rule.certificate, &repo())
            .unwrap_or_else(|e| panic!("{}: {e}", rule.name));
        assert!(
            cert.kind == "identity" || cert.kind == "receipt",
            "{}",
            rule.name
        );
        for evidence in &rule.evidence {
            assert!(
                repo().join(evidence).is_file(),
                "missing evidence {evidence}"
            );
        }
    }
}

#[test]
fn unknown_certificate_is_rejected() {
    assert!(dsfb::validate_certificate("ADD_MAGIC", &repo()).is_err());
    assert!(dsfb::validate_certificate("receipt:no-such-receipt", &repo()).is_err());
}

#[test]
fn uncertified_rule_cannot_be_selected() {
    let (_, development, _) = substitution_population();
    let control = dsfb::uncertified_control_rule();
    let mut rules = dsfb::rule_library();
    rules.push(control.clone());
    let selection = dsfb::select_rules(&development, Some(rules.as_slice()), &repo()).unwrap();
    assert!(selection.refused_names().contains(&control.name));
    assert!(!selection.selected.contains(&control.name));
    assert!(selection
        .addressing
        .iter()
        .any(|name| name == "two_operand_address_build"));
}

#[test]
fn rule_with_a_missing_receipt_is_rejected() {
    let (_, development, _) = substitution_population();
    let broken = dsfb::Rule {
        name: "broken_receipt_rule".into(),
        r_level: "R2".into(),
        predicate: "lea_substituted_address".into(),
        predicate_doc: "a rule whose certificate receipt does not exist".into(),
        certificate: "receipt:no-such-receipt".into(),
        obligations: vec!["none".into()],
        evidence: Vec::new(),
        requires: Vec::new(),
    };
    let mut rules = dsfb::rule_library();
    rules.push(broken.clone());
    let selection = dsfb::select_rules(&development, Some(rules.as_slice()), &repo()).unwrap();
    assert!(selection.refused_names().contains(&broken.name));
    assert!(!selection.selected.contains(&broken.name));
    assert!(selection
        .refused
        .iter()
        .any(|(_, reason)| reason.contains("no certificate registered")));
}

#[test]
fn deterministic_selection() {
    let (_, development, _) = substitution_population();
    let first = dsfb::select_rules(&development, None, &repo()).unwrap();
    let second = dsfb::select_rules(&development, None, &repo()).unwrap();
    assert_eq!(first.selected, second.selected);
    assert_eq!(first.addressing, second.addressing);
    assert_eq!(first.coverage, second.coverage);
    assert_eq!(first.refused, second.refused);
}

#[test]
fn selection_prefers_the_smaller_rule_set() {
    let (_, development, _) = substitution_population();
    let redundant = dsfb::Rule {
        name: "zz_redundant_two_operand".into(),
        r_level: "R2".into(),
        predicate: "lea_substituted_address".into(),
        predicate_doc: "a deliberately redundant certified rule".into(),
        certificate: "ADD_COMM".into(),
        obligations: vec!["redundant".into()],
        evidence: Vec::new(),
        requires: Vec::new(),
    };
    let mut rules = dsfb::rule_library();
    rules.push(redundant.clone());
    let selection = dsfb::select_rules(&development, Some(rules.as_slice()), &repo()).unwrap();
    assert_eq!(selection.addressing.len(), 1);
    assert_eq!(selection.addressing, vec!["two_operand_address_build"]);
    assert!(!selection.addressing.contains(&redundant.name));
    assert_eq!(selection.dev_covered, 20);
}

#[test]
fn selection_uses_the_two_operand_build_and_its_prerequisite() {
    let (_, development, _) = substitution_population();
    let selection = dsfb::select_rules(&development, None, &repo()).unwrap();
    assert_eq!(selection.addressing, vec!["two_operand_address_build"]);
    assert_eq!(selection.prerequisites, vec!["lea_as_address_add"]);
    assert_eq!(
        selection.selected,
        vec!["lea_as_address_add", "two_operand_address_build"]
    );
    assert_eq!(selection.coverage_of("two_operand_address_build"), 20);
    assert_eq!(selection.coverage_of("lea_as_address_add"), 14);
}

#[test]
fn r1_library_rules_select_on_the_schedule_population() {
    let schedule = dsfb::schedule_variant_failures();
    let selection = dsfb::select_rules(&schedule, None, &repo()).unwrap();
    assert_eq!(selection.addressing, vec!["cfg_nested_loop"]);
    assert!(selection
        .prerequisites
        .iter()
        .any(|name| name == "flag_preserving_scan"));
    assert_eq!(selection.dev_covered, schedule.len() as i64);
}

#[test]
fn split_even_development_odd_heldout() {
    let split = dsfb::Split::default();
    let development = split.development_indices(50);
    let heldout = split.heldout_indices(50);
    assert!(development.iter().all(|i| i % 2 == 0));
    assert!(heldout.iter().all(|i| i % 2 == 1));
    assert_eq!(development.len(), 25);
    assert_eq!(heldout.len(), 25);
    let union: BTreeSet<i64> = development.iter().chain(heldout.iter()).copied().collect();
    assert_eq!(union, (0..50).collect::<BTreeSet<_>>());
    assert!(development.iter().all(|i| !heldout.contains(i)));
    assert_eq!(split.label(0), "development");
    assert_eq!(split.label(1), "held_out");
}

#[test]
fn substitution_failure_counts() {
    let (all, development, heldout) = substitution_population();
    assert_eq!(all.len(), 38);
    assert_eq!(development.len(), 20);
    assert_eq!(heldout.len(), 18);
    assert_eq!(dsfb::XOR_ONLY_SUBSTITUTION_INDICES.len(), 12);
    assert_eq!(development.len() + heldout.len() + 12, 50);
    let indices: BTreeSet<i64> = development
        .iter()
        .filter_map(|failure| failure.index)
        .collect();
    assert_eq!(
        indices,
        [0, 2, 4, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 32, 38, 40, 42, 44, 46, 48]
            .into_iter()
            .collect()
    );
}

#[test]
fn development_and_heldout_coverage() {
    let (all, development, _heldout) = substitution_population();
    let selection = dsfb::select_rules(&development, None, &repo()).unwrap();
    let development_coverage = dsfb::evaluate(&selection.selected, &all, "development", None);
    let heldout_coverage = dsfb::evaluate(&selection.selected, &all, "held_out", None);
    assert_eq!(development_coverage.failures, 20);
    assert_eq!(development_coverage.covered, 20);
    assert_eq!(heldout_coverage.failures, 18);
    assert_eq!(heldout_coverage.covered, 18);
    assert_eq!(development_coverage.ratio(), 1.0);
    assert_eq!(heldout_coverage.ratio(), 1.0);
}

#[test]
fn selector_rejects_a_heldout_failure() {
    let (_, development, heldout) = substitution_population();
    let mut leaked = development.clone();
    leaked.push(heldout[0].clone());
    assert!(dsfb::select_rules(&leaked, None, &repo()).is_err());
    assert!(dsfb::select_rules(&heldout, None, &repo()).is_err());
}

#[test]
fn heldout_isolation_mutation_cannot_change_selection() {
    let (all, development, heldout) = substitution_population();
    let before = dsfb::select_rules(&development, None, &repo()).unwrap();
    let mutated: Vec<dsfb::Failure> = heldout
        .iter()
        .map(|failure| dsfb::Failure {
            key: failure.key.clone(),
            source: failure.source.clone(),
            r_level: "R4".into(),
            reason: "mutated held-out outcome".into(),
            markers: vec!["MISSING_VERDICT".into()],
            operator: failure.operator.clone(),
            index: failure.index,
            split: "held_out".into(),
            detail: "mutated".into(),
        })
        .collect();
    let after = dsfb::select_rules(&development, None, &repo()).unwrap();
    assert_eq!(before.selected, after.selected);
    assert_eq!(before.coverage, after.coverage);
    let mut population: Vec<dsfb::Failure> = all
        .iter()
        .filter(|failure| failure.split != "held_out")
        .cloned()
        .collect();
    population.extend(mutated);
    let mutated_coverage = dsfb::evaluate(&before.selected, &population, "held_out", None);
    assert_eq!(mutated_coverage.failures, 18);
    assert_eq!(mutated_coverage.covered, 0);
}

#[test]
fn no_proof_or_bench_or_receipt_is_read() {
    // Native source-level guard: the ported module contains no protected path
    // references. Python's runtime open() hook cannot exist natively; the
    // bounded discovery run below exercises only the committed failure store
    // and variant manifest and the source guard fails closed on forbidden
    // markers.
    let source = fs::read_to_string(repo().join("src/tools/dev_dsfb_discovery_discovery.rs"))
        .expect("read discovery module");
    for forbidden in [".bench/", "/proofs/", ".bench/ml_files", ".bench/toplevel-thms"] {
        assert!(
            !source.contains(forbidden),
            "forbidden path marker in native module: {forbidden}"
        );
    }
    let trace = dsfb::discover(&repo()).expect("discover");
    assert!(!trace.store_failures.is_empty());
    assert_eq!(trace.trace_id.len(), 64);
    assert!(trace.selection.selected.iter().any(|name| name == "two_operand_address_build"));
}

#[test]
fn failure_store_is_not_modified() {
    let store = repo().join("research/failures");
    let before = dir_hashes(&store);
    dsfb::discover(&repo()).expect("discover");
    let after = dir_hashes(&store);
    assert_eq!(before, after);
}

#[test]
fn trace_is_deterministic_and_has_no_wall_clock() {
    let first = dsfb::discover(&repo()).expect("discover");
    let second = dsfb::discover(&repo()).expect("discover");
    assert_eq!(first.trace_id, second.trace_id);
    assert_eq!(first.trace_id.len(), 64);
    let one = J::obj(vec![("a", J::int(1)), ("b", J::int(2))]);
    let two = J::obj(vec![("b", J::int(2)), ("a", J::int(1))]);
    assert_eq!(dsfb::content_id(&one), dsfb::content_id(&two));
}

#[test]
fn manifest_has_the_expected_population() {
    let manifest = manifest();
    let variants = manifest
        .get("variants")
        .and_then(Json::as_array)
        .expect("variants");
    let total = variants.len();
    assert!(total > 0);
    let substitution = variant_count(&manifest, dsfb::SUBSTITUTION_OPERATOR);
    let schedule = variant_count(&manifest, dsfb::SCHEDULE_OPERATOR);
    let register = variant_count(&manifest, dsfb::REGISTER_OPERATOR);
    assert!(substitution > 0 && schedule > 0 && register > 0);
    assert_eq!(substitution + schedule + register, total);
    for variant in variants {
        let operator = variant.get_str("operator");
        assert!(
            operator == Some(dsfb::SUBSTITUTION_OPERATOR)
                || operator == Some(dsfb::SCHEDULE_OPERATOR)
                || operator == Some(dsfb::REGISTER_OPERATOR),
            "unexpected operator {:?}",
            operator
        );
    }
    // Current committed manifest (T11.90.19): all variants are `checked`
    // with a bound conclusion digest; the Python test's `emitted-unchecked` /
    // null-conclusion expectation predates that reconciliation.
    for variant in variants {
        if variant.get_str("operator") == Some(dsfb::SUBSTITUTION_OPERATOR) {
            assert_eq!(variant.get_str("kernel_status"), Some("checked"));
            let conclusion = variant
                .get("conclusion_sha256")
                .and_then(Json::as_str)
                .expect("substitution conclusion digest");
            assert_eq!(conclusion.len(), 64);
            assert!(conclusion.chars().all(|c| c.is_ascii_hexdigit()));
        }
    }
    for variant in variants {
        assert_eq!(variant.get_str("kernel_status"), Some("checked"));
    }
}

#[test]
fn discover_trace_satisfies_the_demo_invariants() {
    let trace = dsfb::discover(&repo()).expect("discover");
    assert!(!trace.selection.selected.is_empty());
    assert!(trace
        .selection
        .addressing
        .iter()
        .any(|name| name == "two_operand_address_build"));
    let (control_name, control_reason) = &trace.uncertified_control;
    assert!(!trace.selection.selected.contains(control_name));
    assert!(trace.selection.refused_names().contains(control_name));
    assert!(control_reason.contains("ADD_MAGIC"), "{control_reason}");
    assert_eq!(trace.development.covered, trace.development.failures);
    assert_eq!(trace.heldout.covered, trace.heldout.failures);
    assert!(trace.leakage_control.contains("non-development failure"));
}
