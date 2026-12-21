//! Port of `research/experiments/xcii533/test_residuals.py` (T11.131.7f).

#[path = "t11_131_7f_support/mod.rs"]
mod support;

use std::collections::BTreeSet;
use std::fs;

use support::*;
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::xcii533_residuals as residuals;

fn materialize(root: &std::path::Path) {
    copy_tree(&fixtures().join("residuals/repo"), root);
}

fn parse_doc(text: &str) -> J {
    py_json::parse(text, ParseOptions::relaxed()).unwrap()
}

fn canonical(doc: &J) -> Vec<String> {
    doc.get("source")
        .unwrap()
        .get("canonical_success_markers")
        .unwrap()
        .as_arr()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn write_and_check_match_python_and_are_deterministic() {
    let root = temp_dir("residuals-write");
    materialize(&root);
    let output = run_bin("experiment_xcii533_residuals", &["--write"], &root, &[]);
    assert_eq!(rc(&output), 0, "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("residuals/expected/write.out")
    );
    assert_eq!(
        fs::read(root.join("research/experiments/xcii533/structured-residuals.json")).unwrap(),
        fixture_bytes("residuals/expected/structured-residuals.json")
    );
    assert_eq!(
        fs::read(root.join("research/experiments/xcii533/structured-residuals.md")).unwrap(),
        fixture_bytes("residuals/expected/structured-residuals.md")
    );

    // Determinism
    let first = residuals::build_document(&root).unwrap();
    let second = residuals::build_document(&root).unwrap();
    assert_eq!(
        residuals::render_json(&first),
        residuals::render_json(&second)
    );
    assert_eq!(
        residuals::render_markdown(&first),
        residuals::render_markdown(&second)
    );

    let check = run_bin("experiment_xcii533_residuals", &["--check"], &root, &[]);
    assert_eq!(rc(&check), 0, "{}", stderr(&check));
    assert_eq!(stdout(&check), "");
    assert_eq!(stderr(&check), "");

    // Confirmed stale artifacts refuse.
    fs::write(
        root.join("research/experiments/xcii533/structured-residuals.json"),
        "stale\n",
    )
    .unwrap();
    let check = run_bin("experiment_xcii533_residuals", &["--check"], &root, &[]);
    assert_eq!(rc(&check), 1);
    assert!(
        stderr(&check).contains("stale: research/experiments/xcii533/structured-residuals.json")
    );

    // Usage error
    let usage = run_bin("experiment_xcii533_residuals", &[], &root, &[]);
    assert_eq!(rc(&usage), 2);
    assert_eq!(stderr(&usage), fixture_text("residuals/expected/usage.err"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn failed_rows_have_required_fields_and_vocabulary() {
    let doc = parse_doc(&fixture_text(
        "residuals/expected/structured-residuals.json",
    ));
    let source = doc.get("source").unwrap();
    assert_eq!(source.get("total_rows").and_then(J::as_i64), Some(5));
    assert_eq!(source.get("checked_rows").and_then(J::as_i64), Some(2));
    assert_eq!(source.get("failed_rows").and_then(J::as_i64), Some(3));
    let failures = doc.get("failures").unwrap().as_arr().unwrap();
    assert_eq!(failures.len(), 3);
    let required = [
        "index",
        "object_sha256",
        "answer_sha256",
        "failing_tactic",
        "obligation",
        "step_pc",
        "expected_relation",
        "observed_relation",
        "transcript_sha256",
    ];
    for row in failures {
        for field in required {
            assert!(row.get(field).is_some(), "missing {field}");
        }
        let obligation = row.get("obligation").unwrap().as_str().unwrap();
        assert!(residuals::ALLOWED_OBLIGATIONS.contains(&obligation));
        assert_eq!(
            row.get("transcript_sha256")
                .unwrap()
                .as_str()
                .unwrap()
                .len(),
            64
        );
        let pair = row.get("pair").unwrap();
        if pair.get("answer_digest_match").unwrap().as_bool().unwrap() {
            assert_eq!(row.get("answer_sha256"), pair.get("success_answer_sha256"));
        }
        let divergence = pair
            .get("earliest_divergent_obligation")
            .unwrap()
            .as_str()
            .unwrap();
        assert!(residuals::ALLOWED_OBLIGATIONS.contains(&divergence));
    }
    let summary = doc.get("summary").unwrap();
    let sum_of = |key: &str| -> i64 {
        summary
            .get(key)
            .unwrap()
            .as_obj()
            .unwrap()
            .iter()
            .map(|(_, v)| v.as_i64().unwrap())
            .sum()
    };
    assert_eq!(sum_of("by_obligation"), 3);
    assert_eq!(sum_of("by_failing_tactic"), 3);
    assert_eq!(sum_of("by_obligation_and_tactic"), 3);
    assert_eq!(
        summary
            .get("unclassified_without_raw_line")
            .and_then(J::as_i64),
        Some(0)
    );
}

#[test]
fn unknown_transcript_line_and_exception_stay_unclassified() {
    let doc = parse_doc(&fixture_text(
        "residuals/expected/structured-residuals.json",
    ));
    let canonical = canonical(&doc);
    let transcript = [
        "Searching with limit 0",
        "UNKNOWN_STAGE_MARKER",
        "Stepping to state s1",
        residuals::EXCEPTION_MARKER,
        "Failure(\"mystery_exception\")",
        residuals::RESIDUAL_MARKER,
        "1 subgoal (1 total)",
        residuals::END_MARKER,
    ]
    .join("\n");
    let parsed = residuals::parse_transcript(&transcript);
    let (obligation, evidence) = residuals::classify_obligation(&parsed, &canonical);
    assert_eq!(obligation, "Unclassified");
    assert_eq!(
        parsed.raw_exception_line.as_deref(),
        Some("Failure(\"mystery_exception\")")
    );
    assert_eq!(
        evidence.first_unreached_success_marker.as_deref(),
        Some(canonical[0].as_str())
    );
    assert_eq!(parsed.exception_token.as_deref(), Some("mystery_exception"));

    // Full known prefix but unknown exception payload is not guessed into Exit.
    let prefix = canonical[..6.min(canonical.len())].join("\n");
    let transcript = [
        prefix.as_str(),
        residuals::EXCEPTION_MARKER,
        "Failure(\"totally_unknown\")",
        residuals::RESIDUAL_MARKER,
        "1 subgoal (1 total)",
        residuals::END_MARKER,
    ]
    .join("\n");
    let parsed = residuals::parse_transcript(&transcript);
    let (obligation, _) = residuals::classify_obligation(&parsed, &canonical);
    assert_eq!(obligation, "Unclassified");
    assert_eq!(
        parsed.raw_exception_line.as_deref(),
        Some("Failure(\"totally_unknown\")")
    );
}

#[test]
fn residual_relation_and_pc_offsets_parse() {
    let residual = "bignum_from_memory (z,val p) s = lowdigits (a * b + c) (val p) /\\ (2 EXP (64 * val p) * val (C_RETURN s) + bignum_from_memory (z,val p) s = a * b + c) pc + 12 pc + 4";
    let relation = residuals::extract_expected_relation(residual).unwrap();
    assert!(relation.contains("lowdigits (a * b + c) (val p)"));
    assert!(relation.contains("2 EXP (64 * val p) * val (C_RETURN s)"));
    assert_eq!(residuals::pc_offsets(residual), vec![4, 12]);
    assert_eq!(
        residuals::named_marker("TT_START (x)").as_deref(),
        Some("TT_START")
    );
    assert_eq!(residuals::named_marker("SPLIT:").as_deref(), Some("SPLIT:"));
    assert_eq!(residuals::named_marker("CPU time 1"), None);
    let _ = BTreeSet::<String>::new();
}
