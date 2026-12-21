//! Ported `test_rate_confidence_report` (T11.131.8b).
//!
//! Verifies the committed Wilson rate report with the native `rate_stats`
//! implementation and the native `rate_confidence_report` CLI. No Python.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use tekmerion::tools::py_json::J;
use tekmerion::tools::rate_stats;

use crate::support::*;

const JSON_REL: &str = "research/axis-a/rate-confidence-intervals.json";
const MD_REL: &str = "research/axis-a/rate-confidence-intervals.md";

fn get_i64(value: &J, key: &str) -> i64 {
    value
        .get(key)
        .and_then(J::as_i64)
        .unwrap_or_else(|| panic!("field {key} is not an integer"))
}

fn get_f64(value: &J, key: &str) -> f64 {
    value
        .get(key)
        .and_then(J::as_f64)
        .unwrap_or_else(|| panic!("field {key} is not a number"))
}

fn get_str<'a>(value: &'a J, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(J::as_str)
        .unwrap_or_else(|| panic!("field {key} is not a string"))
}

fn rates(doc: &J) -> Vec<J> {
    doc.get("rates")
        .and_then(J::as_arr)
        .expect("rates array")
        .to_vec()
}

#[test]
fn test_rate_confidence_report_check_mode_passes() {
    let result = run_bin("rate_confidence_report", &["--check".to_string()]);
    assert_eq!(result.code, 0, "{}", result.combined());
    assert!(result.stdout.contains("check=ok"), "{}", result.combined());
}

#[test]
fn test_rate_confidence_report_files_exist_and_are_byte_stable_json() {
    let json_path = repo_root().join(JSON_REL);
    let md_path = repo_root().join(MD_REL);
    assert!(json_path.exists());
    assert!(md_path.exists());
    let text = fs::read_to_string(&json_path).unwrap();
    let doc = parse_j(&text);
    let recomputed = format!("{}\n", doc.dumps_pretty(2, true, true));
    assert_eq!(
        text, recomputed,
        "committed JSON is not canonical sorted/indented JSON"
    );
}

#[test]
fn test_rate_confidence_report_every_rate_has_matching_wilson_interval_and_valid_sources() {
    let doc = parse_j_file(&repo_root().join(JSON_REL));
    let rate_list = rates(&doc);
    assert!(rate_list.len() >= 20);
    let confidence = get_f64(&doc, "confidence_level");
    for rate in &rate_list {
        let id = get_str(rate, "id");
        let w = rate_stats::wilson_interval(get_i64(rate, "k"), get_i64(rate, "n"), confidence)
            .unwrap_or_else(|e| panic!("{id}: {}", e.message()));
        assert_eq!(w.get_bool("defined"), Some(true), "{id}");
        let wilson = rate
            .get("wilson_95")
            .unwrap_or_else(|| panic!("{id}: missing wilson_95"));
        for key in ["estimate", "low", "high"] {
            let want = w
                .get_f64(key)
                .unwrap_or_else(|| panic!("{id}: wilson field {key} missing"));
            let got = get_f64(wilson, key);
            assert!(
                (got - want).abs() <= 1e-12,
                "{id}:{key} recorded={got} recomputed={want}"
            );
        }
        let low = get_f64(wilson, "low");
        let estimate = get_f64(wilson, "estimate");
        let high = get_f64(wilson, "high");
        assert!(0.0 <= low, "{id}: low < 0");
        assert!(low <= estimate, "{id}: low > estimate");
        assert!(estimate <= high, "{id}: estimate > high");
        assert!(high <= 1.0, "{id}: high > 1");
        let sources = rate
            .get("source")
            .and_then(J::as_arr)
            .unwrap_or_else(|| panic!("{id}: source missing"));
        assert!(!sources.is_empty(), "{id}: empty source list");
        for source in sources {
            let rel = get_str(source, "path");
            let path = repo_root().join(rel);
            assert!(path.exists(), "{id} missing source {rel}");
            if let Some(lines) = source.get("lines").and_then(J::as_arr) {
                let text = fs::read_to_string(&path).unwrap();
                let line_count = text.lines().count() as i64;
                for line in lines {
                    let ln = line.as_i64().unwrap_or(-1);
                    assert!(ln >= 1, "{id} bad line {ln}");
                    assert!(ln <= line_count, "{id} line {ln} > {line_count}");
                }
            }
        }
    }
}

#[test]
fn test_rate_confidence_report_required_named_rates_present() {
    let doc = parse_j_file(&repo_root().join(JSON_REL));
    let mut by_id: BTreeMap<String, J> = BTreeMap::new();
    for rate in rates(&doc) {
        by_id.insert(get_str(&rate, "id").to_string(), rate);
    }
    let expected = [
        ("mutation_fast_killed", 91, 100),
        ("mutation_fast_survivors", 9, 100),
        ("mutation_kernel_subset_killed", 5, 5),
        ("mutation_statement_refusal", 2, 2),
        ("paired_perf_wins", 11, 11),
        ("tomont_real_private_witnesses_checked", 3, 3),
        ("cmul_real_private_witnesses_checked", 2, 2),
        ("answer_self_containment", 246, 279),
        ("evidence_record_completeness", 246, 279),
        ("self_containment_replay_overall", 246, 279),
        ("coverage_official_accepted", 279, 898),
        ("reserve1_proved", 0, 4),
        ("reserve2_emitted", 3, 3),
        ("refusal_site_mutation_killed", 16, 16),
        ("lifecycle_mutation_killed", 5, 5),
    ];
    for (id, k, n) in expected {
        let rate = by_id
            .get(id)
            .unwrap_or_else(|| panic!("required rate {id} missing"));
        assert_eq!((get_i64(rate, "k"), get_i64(rate, "n")), (k, n), "{id}");
    }
}

#[test]
fn test_rate_confidence_report_scope_kinds_and_not_converted_listed() {
    let doc = parse_j_file(&repo_root().join(JSON_REL));
    let kinds: BTreeSet<String> = rates(&doc)
        .iter()
        .map(|r| get_str(r, "kind").to_string())
        .collect();
    assert!(kinds.contains("census"));
    assert!(kinds.contains("protected-reserve-attempt"));
    assert!(kinds.contains("paired-sample"));
    let not_paths: BTreeSet<String> = doc
        .get("not_converted")
        .and_then(J::as_arr)
        .expect("not_converted array")
        .iter()
        .map(|x| get_str(x, "path").to_string())
        .collect();
    for expected in [
        "research/axis-a/performance-ambitions.json",
        "research/axis-a/lifecycle-perf-receipt.json",
        "research/axis-a/route-census.json",
        "research/sealed/reserve3/run-result.json",
    ] {
        assert!(not_paths.contains(expected), "{expected}");
    }
    let mut by_id: BTreeMap<String, J> = BTreeMap::new();
    for rate in rates(&doc) {
        by_id.insert(get_str(&rate, "id").to_string(), rate);
    }
    for id in ["answer_self_containment", "coverage_official_accepted"] {
        let wilson = by_id[id].get("wilson_95").unwrap();
        assert!(get_f64(wilson, "low") > 0.0, "{id}");
        assert!(get_f64(wilson, "high") < 1.0, "{id}");
    }
}

#[test]
fn test_rate_confidence_report_markdown_mentions_every_rate_and_interval() {
    let doc = parse_j_file(&repo_root().join(JSON_REL));
    let md = fs::read_to_string(repo_root().join(MD_REL)).unwrap();
    for rate in rates(&doc) {
        let id = get_str(&rate, "id");
        assert!(md.contains(&format!("`{id}`")), "{id}");
        assert!(
            md.contains(&format!("{}/{}", get_i64(&rate, "k"), get_i64(&rate, "n"))),
            "{id}"
        );
    }
    assert!(md.contains("## Explicitly not converted"));
}
