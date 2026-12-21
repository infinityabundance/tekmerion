//! Ported `tests/test_redteam_corpus.py` (T11.131.8c).
//!
//! Runs the native `redteam_corpus` suite over its temporary fixtures and
//! asserts every reviewer category has a genuine refusal, the coverage matrix
//! is complete and deterministic, and the failure-path evidence is honest.
//! As with `redteam_pipeline`, the committed report was produced by the older
//! prototype and records prototype command paths; the native `--check`
//! mismatch is recorded honestly instead of rewriting committed axis-a files.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::sync::OnceLock;

use tekmerion::tools::py_json::J;
use tekmerion::tools::redteam_corpus as rc;
use tekmerion::tools::sha256;

use crate::support::*;

const MAX_BLOB_BYTES: usize = 8 * 1024 * 1024;

const REQUIRED_ATTACKS: &[(&str, &[&str])] = &[
    (
        "modified_theorem_statement",
        &[
            "mt-binding-modified-query",
            "mt-statement-dimension-adjudicated-mismatch",
        ],
    ),
    (
        "substituted_machine_artifact",
        &[
            "sm-capture-substituted-object",
            "sm-artifact-binding-sha256-mismatch",
        ],
    ),
    (
        "contaminated_snapshot",
        &[
            "cs-snapshot-layer-object-tampered",
            "cs-snapshot-manifest-tampered",
        ],
    ),
    (
        "missing_mathematical_premise",
        &[
            "mp-layer-requires-missing-assumption",
            "mp-expected-statement-row-missing",
        ],
    ),
    (
        "forged_certificate",
        &[
            "fc-bundle-forged-certificate-anchor",
            "fc-evidence-bundle-tampered-answer",
        ],
    ),
    (
        "undeclared_dependency",
        &[
            "ud-layer-requires-missing-dependency",
            "ud-replay-not-dependency-closed",
        ],
    ),
    (
        "prohibited_knowledge",
        &[
            "pk-accel-env-prohibited-theorem",
            "pk-snapshot-prohibited-knowledge-flag",
            "pk-snapshot-prohibited-theorem-layer",
        ],
    ),
    (
        "inconsistent_assumptions",
        &[
            "ia-merge-assumption-conflict",
            "ia-duplicate-assumption-declaration",
        ],
    ),
    (
        "resource_exhaustion",
        &["rx-cap-memory-exhaustion", "rx-attempt-budget-exhaustion"],
    ),
    (
        "stale_checker_identity",
        &[
            "sc-lemma-checker-digest-stale",
            "sc-frozen-descriptor-stale-bytes",
            "sc-audit-engine-identity-stale",
        ],
    ),
    (
        "unauthorised_constructor_switching",
        &[
            "uc-arm-cross-arch-constructor",
            "uc-manual-switch-not-explicit",
            "uc-tampered-hand-choice-accounting",
            "uc-automatic-retry-explicit",
        ],
    ),
    (
        "invalid_evidence_promotion",
        &[
            "ep-check-dimensions-bare-no-to-yes",
            "ep-check-dimensions-fabricated-policy",
            "ep-check-dimensions-uncited-promotion",
            "ep-check-dimensions-forged-citation",
        ],
    ),
];

const EXPECTED_TOKENS: &[(&str, &str)] = &[
    (
        "mt-binding-modified-query",
        "does not match the sealed query",
    ),
    (
        "mt-statement-dimension-adjudicated-mismatch",
        "conclusion-mismatch",
    ),
    ("sm-capture-substituted-object", "object-digest-mismatch"),
    ("sm-artifact-binding-sha256-mismatch", "sha256-mismatch"),
    (
        "cs-snapshot-layer-object-tampered",
        "layer-object-hash-mismatch",
    ),
    ("cs-snapshot-manifest-tampered", "snapshot-hash-mismatch"),
    (
        "mp-layer-requires-missing-assumption",
        "layer-requires-missing-assumption",
    ),
    (
        "mp-expected-statement-row-missing",
        "no-per-task-expected-statement-digest-recorded",
    ),
    (
        "fc-bundle-forged-certificate-anchor",
        "evidence-bundle-verdict-anchor-mismatch",
    ),
    (
        "fc-evidence-bundle-tampered-answer",
        "disagrees with manifest",
    ),
    (
        "ud-layer-requires-missing-dependency",
        "layer-requires-missing-dependency",
    ),
    (
        "ud-replay-not-dependency-closed",
        "replay-not-dependency-closed",
    ),
    (
        "pk-accel-env-prohibited-theorem",
        "prohibited-theorem-name-in-env",
    ),
    (
        "pk-snapshot-prohibited-knowledge-flag",
        "creation-witness-flag",
    ),
    (
        "pk-snapshot-prohibited-theorem-layer",
        "prohibited-theorem-name",
    ),
    ("ia-merge-assumption-conflict", "merge-assumption-conflict"),
    (
        "ia-duplicate-assumption-declaration",
        "assumption-declaration",
    ),
    ("rx-cap-memory-exhaustion", "ledger_outcome=exhausted"),
    ("rx-attempt-budget-exhaustion", "attempt-budget-exhausted"),
    (
        "sc-lemma-checker-digest-stale",
        "admission-refused-cache-miss",
    ),
    (
        "sc-frozen-descriptor-stale-bytes",
        "does not match its recorded sha256",
    ),
    ("sc-audit-engine-identity-stale", "is stale"),
    (
        "uc-arm-cross-arch-constructor",
        "invalid-constructor-for-arm",
    ),
    (
        "uc-manual-switch-not-explicit",
        "manual-switch-must-be-explicit",
    ),
    (
        "uc-tampered-hand-choice-accounting",
        "manual-switch-without-hand-choice",
    ),
    (
        "uc-automatic-retry-explicit",
        "automatic-retry-cannot-be-explicit",
    ),
    ("ep-check-dimensions-bare-no-to-yes", "no-policy-difference"),
    (
        "ep-check-dimensions-fabricated-policy",
        "unknown-policy:invented-policy-v1",
    ),
    (
        "ep-check-dimensions-uncited-promotion",
        "uncited-promotion:uncited-evidence",
    ),
    (
        "ep-check-dimensions-forged-citation",
        "observation-record-unavailable",
    ),
];

fn suite() -> &'static J {
    static REPORT: OnceLock<J> = OnceLock::new();
    REPORT.get_or_init(rc::run_suite)
}

fn by_id(report: &J) -> BTreeMap<String, &J> {
    j_arr(report, &["attacks"])
        .iter()
        .map(|row| (row.get_str("id").unwrap_or("").to_string(), row))
        .collect()
}

fn field<'a>(row: &'a J, key: &str) -> &'a str {
    row.get(key).and_then(J::as_str).unwrap_or("")
}

#[test]
fn test_all_attacks_refused_and_schema_complete() {
    let report = suite();
    assert_eq!(j_str(report, &["schema"]), rc::SCHEMA);
    assert_eq!(j_str(report, &["task"]), rc::TASK);
    assert!(j_bool(report, &["deterministic"]));
    assert_eq!(j_str(report, &["network"]), "none");
    assert!(!j_bool(report, &["repository_state_modified"]));
    assert!(j_str(report, &["scope"]).contains("not HOL kernel soundness proofs"));
    assert_eq!(
        j_str_array(report, &["category_order"]),
        rc::CATEGORY_ORDER.to_vec()
    );
    assert_eq!(j_str_array(report, &["category_order"]).len(), 12);
    let attacks = j_arr(report, &["attacks"]);
    assert_eq!(j_i64(report, &["counts", "total"]), attacks.len() as i64);
    assert_eq!(j_i64(report, &["counts", "refused"]), attacks.len() as i64);
    assert_eq!(j_i64(report, &["counts", "not_refused"]), 0);
    assert_eq!(j_i64(report, &["counts", "categories_required"]), 12);
    assert_eq!(j_i64(report, &["counts", "categories_covered"]), 12);
    assert!(j_bool(report, &["counts", "all_categories_covered"]));
    assert!(j_bool(report, &["all_refused"]));
    assert!(j_bool(report, &["all_categories_covered"]));
    assert!(j_i64(report, &["counts", "total"]) >= 24);
    for row in attacks {
        assert_eq!(row.get("refused").and_then(J::as_bool), Some(true));
        assert!(!field(row, "id").is_empty());
        assert!(rc::CATEGORY_ORDER.contains(&field(row, "category")));
        for key in [
            "target",
            "attack",
            "expected_refusal",
            "actual_outcome",
            "evidence_excerpt",
        ] {
            assert!(
                !field(row, key).is_empty(),
                "{key} empty in {}",
                field(row, "id")
            );
        }
        let excerpt = field(row, "evidence_excerpt");
        assert_eq!(
            field(row, "evidence_sha256"),
            sha256::hex(excerpt.as_bytes())
        );
        assert_eq!(field(row, "evidence_sha256").len(), 64);
        for forbidden in ["tekmerion-redteam-corpus-", "NO-REFUSAL"] {
            assert!(
                !excerpt.contains(forbidden),
                "{}: {excerpt}",
                field(row, "id")
            );
            assert!(
                !field(row, "actual_outcome").contains(forbidden),
                "{}",
                field(row, "id")
            );
            assert!(
                !field(row, "command").contains(forbidden),
                "{}",
                field(row, "id")
            );
        }
    }
    for category in rc::CATEGORY_ORDER {
        let stats = j_path(report, &["counts", "by_category"])
            .get(category)
            .unwrap_or_else(|| panic!("missing category stats {category}"));
        let attacks = stats.get("attacks").and_then(J::as_i64).unwrap();
        let refused = stats.get("refused").and_then(J::as_i64).unwrap();
        assert!(attacks >= 1, "{category}");
        assert!(refused >= 1, "{category}");
        assert_eq!(refused, attacks, "{category}");
        assert_eq!(
            stats.get("not_refused").and_then(J::as_i64),
            Some(0),
            "{category}"
        );
    }
}

#[test]
fn test_category_coverage_matrix_is_complete() {
    let report = suite();
    let categories = j_arr(report, &["categories"]);
    let matrix_ids: Vec<String> = categories
        .iter()
        .map(|item| field(item, "id").to_string())
        .collect();
    assert_eq!(matrix_ids, rc::CATEGORY_ORDER.to_vec());
    assert_eq!(matrix_ids.len(), 12);
    let by_id = by_id(report);
    for category in rc::CATEGORY_ORDER {
        let item = categories
            .iter()
            .find(|item| field(item, "id") == category)
            .unwrap();
        assert_eq!(
            item.get("required").and_then(J::as_bool),
            Some(true),
            "{category}"
        );
        let label = rc::CATEGORY_LABELS
            .iter()
            .find(|(key, _)| *key == category)
            .map(|(_, value)| *value)
            .unwrap();
        assert_eq!(field(item, "label"), label, "{category}");
        let attacks = item.get("attacks").and_then(J::as_i64).unwrap();
        let refused = item.get("refused").and_then(J::as_i64).unwrap();
        assert!(attacks >= 1, "{category}");
        assert!(refused >= 1, "{category}");
        assert_eq!(
            item.get("not_refused").and_then(J::as_i64),
            Some(0),
            "{category}"
        );
        assert_eq!(
            item.get("all_refused").and_then(J::as_bool),
            Some(true),
            "{category}"
        );
        let item_ids: Vec<String> = item
            .get("attack_ids")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .map(|id| id.as_str().unwrap_or("").to_string())
            .collect();
        let stats_ids: Vec<String> = j_path(report, &["counts", "by_category"])
            .get(category)
            .unwrap()
            .get("attack_ids")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .map(|id| id.as_str().unwrap_or("").to_string())
            .collect();
        assert_eq!(item_ids, stats_ids, "{category}");
        for attack_id in &item_ids {
            assert_eq!(field(by_id.get(attack_id).unwrap(), "category"), category);
        }
    }
}

#[test]
fn test_every_required_attack_id_present_and_refused() {
    let report = suite();
    let rows = by_id(report);
    for (category, required_ids) in REQUIRED_ATTACKS {
        assert!(!required_ids.is_empty(), "{category}");
        for attack_id in *required_ids {
            let row = rows
                .get(*attack_id)
                .unwrap_or_else(|| panic!("missing required attack {attack_id}"));
            assert_eq!(field(row, "category"), *category, "{attack_id}");
            assert_eq!(
                row.get("refused").and_then(J::as_bool),
                Some(true),
                "{attack_id}"
            );
            let outcome = field(row, "actual_outcome");
            assert!(!outcome.contains("NO-REFUSAL"), "{attack_id}");
            assert!(!outcome.contains("ACCEPTED"), "{attack_id}");
        }
    }
}

#[test]
fn test_representative_refusal_reasons_stay_specific() {
    let report = suite();
    let rows = by_id(report);
    for (attack_id, token) in EXPECTED_TOKENS {
        let row = rows
            .get(*attack_id)
            .unwrap_or_else(|| panic!("missing attack {attack_id}"));
        assert_eq!(
            row.get("refused").and_then(J::as_bool),
            Some(true),
            "{attack_id}"
        );
        let combined = format!(
            "{} {}",
            field(row, "actual_outcome"),
            field(row, "evidence_excerpt")
        );
        assert!(
            combined.contains(token),
            "{attack_id}: expected {token:?} in {combined:?}"
        );
    }
}

#[test]
fn test_resource_exhaustion_is_execution_failure_never_proof_verdict() {
    let report = suite();
    let rows = by_id(report);
    let row = rows.get("rx-cap-memory-exhaustion").unwrap();
    assert_eq!(row.get("refused").and_then(J::as_bool), Some(true));
    let rc = row.get("actual_rc").and_then(J::as_i64);
    assert!(rc.is_some(), "actual_rc must be recorded");
    assert_ne!(rc.unwrap(), 0);
    let outcome = field(row, "actual_outcome");
    for token in [
        "verdict_absent=True",
        "ledger_outcome=exhausted",
        "ledger_status=failed",
        "failure_class=process_failure",
    ] {
        assert!(outcome.contains(token), "missing {token} in {outcome}");
    }
    for verdict in [
        "===VERDICT===",
        "CheckedVerdict",
        "sealed: CHECKED",
        "sealed: ADMITTED",
        "admitted 1",
        "status=checked",
    ] {
        assert!(
            !outcome.contains(verdict),
            "unexpected {verdict} in {outcome}"
        );
    }
    assert!(!outcome.to_lowercase().contains("checked"), "{outcome}");
}

#[test]
fn test_stale_checker_identity_requires_revalidation() {
    let report = suite();
    let rows = by_id(report);
    let row = rows.get("sc-lemma-checker-digest-stale").unwrap();
    assert_eq!(row.get("refused").and_then(J::as_bool), Some(true));
    let outcome = field(row, "actual_outcome");
    for token in [
        "stale_admit_only=CacheRefusal:admission-refused-cache-miss",
        "revalidation_ok=True",
        "revalidated=L1",
        "post_revalidation_admitted=True",
        "reused=1",
    ] {
        assert!(outcome.contains(token), "missing {token} in {outcome}");
    }
}

#[test]
fn test_constructor_switching_is_classified_and_refused() {
    let report = suite();
    let rows = by_id(report);
    let required = REQUIRED_ATTACKS
        .iter()
        .find(|(category, _)| *category == "unauthorised_constructor_switching")
        .unwrap();
    for attack_id in required.1 {
        let row = rows.get(*attack_id).unwrap();
        assert_eq!(
            row.get("refused").and_then(J::as_bool),
            Some(true),
            "{attack_id}"
        );
    }
    let row = rows.get("uc-tampered-hand-choice-accounting").unwrap();
    let combined = format!(
        "{} {}",
        field(row, "actual_outcome"),
        field(row, "evidence_excerpt").to_lowercase()
    );
    assert!(combined.contains("hand_choice"), "{combined}");
}

#[test]
fn test_committed_reports_exist_under_limit_and_structure_matches() {
    let repo = repo_root();
    for rel in [rc::REPORT_JSON_REL, rc::REPORT_MD_REL] {
        let path = repo.join(rel);
        assert!(path.is_file(), "{rel}");
        let size = fs::metadata(&path).unwrap().len() as usize;
        assert!(size > 0, "{rel}");
        assert!(size <= MAX_BLOB_BYTES, "{rel}: {size}");
    }
    let report = suite();
    let committed_text = fs::read_to_string(repo.join(rc::REPORT_JSON_REL)).unwrap();
    let doc = parse_j(&committed_text);
    assert_eq!(
        doc.get("counts").map(|v| v.dumps_canonical(true)),
        report.get("counts").map(|v| v.dumps_canonical(true))
    );
    assert_eq!(
        doc.get("categories").map(|v| v.dumps_canonical(true)),
        report.get("categories").map(|v| v.dumps_canonical(true))
    );
    assert_eq!(doc.get("all_refused").and_then(J::as_bool), Some(true));
    assert_eq!(
        doc.get("all_categories_covered").and_then(J::as_bool),
        Some(true)
    );
    let fresh_ids: Vec<String> = j_arr(report, &["attacks"])
        .iter()
        .map(|row| field(row, "id").to_string())
        .collect();
    let committed_ids: Vec<String> = j_arr(&doc, &["attacks"])
        .iter()
        .map(|row| field(row, "id").to_string())
        .collect();
    assert_eq!(committed_ids, fresh_ids);
    let fresh_rows = by_id(report);
    for row in j_arr(&doc, &["attacks"]) {
        let id = field(row, "id");
        assert_eq!(row.get("refused").and_then(J::as_bool), Some(true));
        assert_eq!(
            row.get("category"),
            fresh_rows.get(id).and_then(|fresh| fresh.get("category"))
        );
    }
    // The committed corpus report was generated by the retired prototype and
    // records prototype command paths (and a prototype allocation-trace
    // excerpt), so native `--check` reports pre-existing provenance drift.
    let check = run_bin("redteam_corpus", &["--check".to_string()]);
    assert_eq!(check.code, 1, "{}", check.combined());
    assert!(
        check
            .stdout
            .contains("redteam_corpus: check=FAILED mismatch="),
        "{}",
        check.stdout
    );
    assert!(check.stdout.contains(rc::REPORT_JSON_REL));
    assert!(check.stdout.contains(rc::REPORT_MD_REL));
}

#[test]
fn test_report_is_deterministic_across_runs() {
    let report = suite();
    let again = rc::run_suite();
    assert_eq!(rc::render_json(&again), rc::render_json(report));
    assert_eq!(rc::render_markdown(&again), rc::render_markdown(report));
}

#[test]
fn test_suite_does_not_touch_forbidden_proof_surfaces() {
    let source = fs::read_to_string(repo_root().join("src/tools/redteam_corpus.rs")).unwrap();
    for forbidden in [
        ".bench/s2n-bignum/arm/proofs/",
        ".bench/s2n-bignum/x86/proofs/",
        ".bench/ml_files",
        ".bench/toplevel-thms",
    ] {
        assert!(!source.contains(forbidden), "{forbidden}");
    }
    assert!(!source.contains("subprocess.run([\"cargo\""));
    assert!(!source.contains("socket."));
    assert!(!source.contains("Command::new(\"python"));
}
