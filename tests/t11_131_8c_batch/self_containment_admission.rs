//! Ported `tests/test_self_containment_admission.py` (T11.131.8c).
//!
//! Exercises the native `evidence_bound`, `evidence_metrics`,
//! `answer_self_containment` and `evidence_dimensions` implementations on
//! bounded synthetic fixtures. The prototype's live scan of committed
//! `answer.fed` text is replaced by the committed metadata report plus bounded
//! temp answer/query files (no real answer text is opened).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tekmerion::tools::answer_self_containment;
use tekmerion::tools::evidence_bound as bound;
use tekmerion::tools::evidence_metrics as metrics;
use tekmerion::tools::evidence_util as eu;
use tekmerion::tools::gov_util;
use tekmerion::tools::json::Json;

use crate::support::*;

const TASK: &str = "arm.bignum_add.BIGNUM_ADD_CORRECT";
const UNBOUND_REAL_TASK: &str = "arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT";

fn record_str<'a>(record: &'a Json, path: &[&str]) -> &'a str {
    let mut current = record;
    for key in path {
        current = current
            .get(key)
            .unwrap_or_else(|| panic!("missing record path {}", path.join(".")));
    }
    current
        .as_str()
        .unwrap_or_else(|| panic!("record path {} is not a string", path.join(".")))
}

fn write_record(path: &std::path::Path, record: &Json) {
    let text = format!("{}\n", gov_util::encode_pretty_sorted(record, 1, true));
    fs::write(path, text).unwrap();
}

fn strict_row_from_record(record: &Json) -> Json {
    let fields = [
        ("task", record_str(record, &["task"])),
        ("artifact", record_str(record, &["artifact", "sha256"])),
        (
            "statement",
            record_str(record, &["statement", "expected_statement_sha256"]),
        ),
        (
            "certificate",
            record_str(record, &["certificate", "sha256"]),
        ),
        ("semantics", record_str(record, &["semantics", "sha256"])),
        (
            "dependencies",
            record_str(record, &["dependencies", "sha256"]),
        ),
        (
            "target_manifest",
            record_str(record, &["target_manifest", "sha256"]),
        ),
        ("kernel", record_str(record, &["kernel", "identity_sha256"])),
        ("engine", record_str(record, &["engine", "identity_sha256"])),
        (
            "configuration",
            record_str(record, &["configuration", "sha256"]),
        ),
        (
            "observation_sha256",
            record_str(record, &["observation", "sha256"]),
        ),
        (
            "transcript_sha256",
            record_str(record, &["transcript", "sha256"]),
        ),
        ("verdict", record_str(record, &["verdict", "sha256"])),
        ("artifact_path", record_str(record, &["artifact", "path"])),
        (
            "certificate_path",
            record_str(record, &["certificate", "path"]),
        ),
        ("statement_path", record_str(record, &["statement", "path"])),
        (
            "statement_file_sha256",
            record_str(record, &["statement", "file_sha256"]),
        ),
        (
            "transcript_path",
            record_str(record, &["transcript", "path"]),
        ),
        (
            "transcript_encoding",
            record_str(record, &["transcript", "encoding"]),
        ),
    ];
    let mut map: BTreeMap<String, Json> = fields
        .iter()
        .map(|(key, value)| ((*key).to_string(), Json::Str((*value).to_string())))
        .collect();
    let mut row = Json::Obj(map.clone());
    let (proof_key, _) = metrics::compute_evidence_key(&row, None);
    map.insert("proof_key".to_string(), Json::Str(proof_key.clone()));
    map.insert("evidence_key".to_string(), Json::Str(proof_key));
    row = Json::Obj(map.clone());
    let (construction_key, _) = metrics::compute_construction_key(&row, None);
    map.insert("construction_key".to_string(), Json::Str(construction_key));
    row = Json::Obj(map.clone());
    let (observation_key, _) = metrics::compute_observation_key(&row, None);
    map.insert("observation_key".to_string(), Json::Str(observation_key));
    Json::Obj(map)
}

fn set_row_str(row: &mut Json, key: &str, value: &str) {
    if let Json::Obj(map) = row {
        map.insert(key.to_string(), Json::Str(value.to_string()));
    }
}

fn recompute_keys(row: &mut Json) {
    let (proof_key, _) = metrics::compute_evidence_key(row, None);
    set_row_str(row, "proof_key", &proof_key);
    set_row_str(row, "evidence_key", &proof_key);
    let (construction_key, _) = metrics::compute_construction_key(row, None);
    set_row_str(row, "construction_key", &construction_key);
    let (observation_key, _) = metrics::compute_observation_key(row, None);
    set_row_str(row, "observation_key", &observation_key);
}

#[test]
fn test_self_contained_bound_observation_is_admitted() {
    let tmp = TempDir::new("sca-positive");
    let fixture = build_bound_fixture(&repo_root(), tmp.path(), TASK, None, None);
    let record = parse_json_file(&fixture.record_path);
    let ctx = eu::EvidenceContext::new(repo_root());
    let result = bound::recompute_bound_observation(&ctx, &record, true, None);
    assert!(result.problems.is_empty(), "{:?}", result.problems);
    let proc = run_bin(
        "evidence_dimensions",
        &[
            "--admit-observation".to_string(),
            fixture.record_path.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(proc.code, 0, "{}", proc.combined());
    assert!(proc.stdout.contains("admitted 1"), "{}", proc.stdout);
}

#[test]
fn test_unbound_proof_local_identifier_is_refused() {
    let tmp = TempDir::new("sca-unbound");
    let fixture = build_bound_fixture(&repo_root(), tmp.path(), TASK, None, None);
    let mut record = parse_json_file(&fixture.record_path);
    let answer_path = PathBuf::from(record_str(&record, &["certificate", "path"]));
    fs::write(&answer_path, "(fun g -> MATCH_MP mmlemma g)\n").unwrap();
    let _ = &mut record;
    write_record(&fixture.record_path, &record);
    let ctx = eu::EvidenceContext::new(repo_root());
    let result = bound::recompute_bound_observation(&ctx, &record, true, None);
    assert!(
        result
            .problems
            .iter()
            .any(|p| p.starts_with("self_containment:unbound:") && p.contains("mmlemma")),
        "{:?}",
        result.problems
    );
    let proc = run_bin(
        "evidence_dimensions",
        &[
            "--admit-observation".to_string(),
            fixture.record_path.to_string_lossy().into_owned(),
        ],
    );
    assert_ne!(proc.code, 0, "{}", proc.combined());
    assert!(
        proc.stdout.contains("self_containment:unbound:mmlemma"),
        "{}",
        proc.stdout
    );
    assert!(proc.stdout.contains("refused 1"), "{}", proc.stdout);
}

#[test]
fn test_strict_directory_admission_refuses_unbound_answer() {
    let tmp = TempDir::new("sca-strict-dir");
    let obs_root = tmp.path().join("observations");
    let fixture = build_bound_fixture(
        &repo_root(),
        &tmp.path().join("fixture"),
        TASK,
        None,
        Some(&obs_root),
    );
    let good = run_bin(
        "evidence_dimensions",
        &[
            "--admit-strict".to_string(),
            obs_root.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(good.code, 0, "{}", good.combined());
    assert!(good.stdout.contains("admitted 1"), "{}", good.stdout);
    let record = parse_json_file(&fixture.record_path);
    let answer_path = PathBuf::from(record_str(&record, &["certificate", "path"]));
    fs::write(&answer_path, "(fun g -> REWRITE_RULE[swlemma] g)\n").unwrap();
    let bad = run_bin(
        "evidence_dimensions",
        &[
            "--admit-strict".to_string(),
            obs_root.to_string_lossy().into_owned(),
        ],
    );
    assert_ne!(bad.code, 0, "{}", bad.combined());
    assert!(
        bad.stdout.contains("self_containment:unbound:swlemma"),
        "{}",
        bad.stdout
    );
    assert!(bad.stdout.contains("refused 1"), "{}", bad.stdout);
}

#[test]
fn test_strict_csv_admission_refuses_unbound_answer() {
    let tmp = TempDir::new("sca-strict-csv");
    let fixture = build_bound_fixture(&repo_root(), tmp.path(), TASK, None, None);
    let record = parse_json_file(&fixture.record_path);
    let mut row = strict_row_from_record(&record);
    let ctx = eu::EvidenceContext::new(repo_root());
    let (admitted, refusals) = metrics::admit_strict(&ctx, &[row.clone()]);
    assert_eq!(admitted, vec![TASK.to_string()]);
    assert!(refusals.is_empty(), "{refusals:?}");

    let unbound_path = tmp.path().join("unbound.fed");
    fs::write(&unbound_path, "(fun g -> MATCH_MP p256k1redlemma g)\n").unwrap();
    let unbound_sha = sha256_file(&unbound_path);
    set_row_str(&mut row, "certificate", &unbound_sha);
    set_row_str(
        &mut row,
        "certificate_path",
        &unbound_path.to_string_lossy(),
    );
    recompute_keys(&mut row);
    let (admitted, refusals) = metrics::admit_strict(&ctx, &[row]);
    assert!(admitted.is_empty(), "{admitted:?}");
    assert!(
        refusals
            .iter()
            .any(|(_task, reason)| reason.contains("self_containment:unbound:p256k1redlemma")),
        "{refusals:?}"
    );
}

#[test]
fn test_fail_closed_on_missing_answer_or_query() {
    let tmp = TempDir::new("sca-missing");
    let answer = tmp.path().join("answer.fed");
    let query = tmp.path().join("statement.txt");
    fs::write(&answer, "(fun g -> g)\n").unwrap();
    fs::write(&query, "`!x. x = x`\n").unwrap();
    let (problems, _) =
        answer_self_containment::check_answer_files(&repo_root(), TASK, &answer, &query).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let (problems, _) = answer_self_containment::check_answer_files(
        &repo_root(),
        TASK,
        &tmp.path().join("missing.fed"),
        &query,
    )
    .unwrap();
    assert!(
        problems[0].starts_with("self_containment:answer-unreadable"),
        "{problems:?}"
    );
    let (problems, _) = answer_self_containment::check_answer_files(
        &repo_root(),
        TASK,
        &answer,
        &tmp.path().join("missing.txt"),
    )
    .unwrap();
    assert!(
        problems[0].starts_with("self_containment:query-unreadable"),
        "{problems:?}"
    );
}

#[test]
fn test_adversarial_comments_quotes_definitions_and_query_symbols() {
    let tmp = TempDir::new("sca-adversarial");
    let query = tmp.path().join("statement.txt");
    let answer = tmp.path().join("answer.fed");
    fs::write(&query, "`!q_public. q_public = q_public`\n").unwrap();
    let safe_cases = [
        ("comment", "(* mmlemma (* swlemma *) *)\n(fun g -> g)\n"),
        ("string", "let s = \"mmlemma swlemma\" in (fun g -> g)\n"),
        (
            "hol_quote",
            "let t = prove(`mmlemma swlemma = x`, REFL_TAC) in (fun g -> g)\n",
        ),
        (
            "local_definition",
            "let mmlemma = prove(`x = x`, REFL_TAC) in\nfun g -> MATCH_MP mmlemma g\n",
        ),
        ("query_symbol", "fun g -> q_public\n"),
    ];
    for (label, text) in safe_cases {
        fs::write(&answer, text).unwrap();
        let (problems, _) =
            answer_self_containment::check_answer_files(&repo_root(), TASK, &answer, &query)
                .unwrap();
        assert!(problems.is_empty(), "{label}: {problems:?}");
    }
    fs::write(&answer, "(* (* inside *) *) MATCH_MP mmlemma (ALL_TAC)\n").unwrap();
    let (problems, scanned) =
        answer_self_containment::check_answer_files(&repo_root(), TASK, &answer, &query).unwrap();
    assert_eq!(scanned.get_str("status"), Some("unbound"));
    assert!(
        problems
            .iter()
            .any(|p| p.contains("self_containment:unbound:mmlemma")),
        "{problems:?}"
    );
}

#[test]
fn test_real_accepted_answers_are_checked_fail_closed() {
    // Read the committed metadata report only (no real answer text is opened),
    // then reproduce the two scanner verdicts on bounded temp files.
    let report = parse_j_file(&repo_root().join("research/axis-a/answer-self-containment.json"));
    let rows = report
        .get("rows")
        .and_then(tekmerion::tools::py_json::J::as_arr)
        .unwrap();
    let good = rows
        .iter()
        .find(|row| {
            row.get("task")
                .and_then(tekmerion::tools::py_json::J::as_str)
                == Some(TASK)
        })
        .expect("good task row");
    assert_eq!(
        good.get("status")
            .and_then(tekmerion::tools::py_json::J::as_str),
        Some("self_contained")
    );
    assert_eq!(
        good.get("unbound_count")
            .and_then(tekmerion::tools::py_json::J::as_i64),
        Some(0)
    );

    let bad = rows
        .iter()
        .find(|row| {
            row.get("task")
                .and_then(tekmerion::tools::py_json::J::as_str)
                == Some(UNBOUND_REAL_TASK)
        })
        .expect("unbound task row");
    assert_eq!(
        bad.get("status")
            .and_then(tekmerion::tools::py_json::J::as_str),
        Some("unbound")
    );
    let names: Vec<&str> = bad
        .get("unbound_identifiers")
        .and_then(tekmerion::tools::py_json::J::as_arr)
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    item.get("name")
                        .and_then(tekmerion::tools::py_json::J::as_str)
                        .unwrap_or("")
                })
                .collect()
        })
        .unwrap_or_default();
    assert!(names.contains(&"mmlemma"), "{names:?}");

    let tmp = TempDir::new("sca-real-bounded");
    let query = tmp.path().join("statement.txt");
    let answer = tmp.path().join("answer.fed");
    fs::write(&query, "`!x. x = x`\n").unwrap();
    fs::write(&answer, "(fun g -> g)\n").unwrap();
    let (problems, scanned) =
        answer_self_containment::check_answer_files(&repo_root(), TASK, &answer, &query).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(scanned.get_str("status"), Some("self_contained"));

    fs::write(&answer, "(fun g -> MATCH_MP mmlemma g)\n").unwrap();
    let (problems, scanned) = answer_self_containment::check_answer_files(
        &repo_root(),
        UNBOUND_REAL_TASK,
        &answer,
        &query,
    )
    .unwrap();
    assert_eq!(scanned.get_str("status"), Some("unbound"));
    assert!(
        problems
            .iter()
            .any(|p| p.contains("self_containment:unbound:mmlemma")),
        "{problems:?}"
    );
}
