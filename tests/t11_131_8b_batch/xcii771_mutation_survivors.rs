//! Ported `test_xcii771_mutation_survivors` (T11.131.8b).
//!
//! Reads committed XCII.771 evidence and validates the committed attempt
//! ledgers with the native attempt_ledger and attempt_budget implementations.
//! No proof file is opened and no HOL/kernel process is run.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::attempt_ledger as al;
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sealed_common::read_json_pv;
use tekmerion::tools::sha256;

use crate::support::*;

const IDS: [&str; 9] = [
    "M011", "M039", "M041", "M053", "M080", "M081", "M083", "M086", "M100",
];
const ORIGINAL_ANSWER_SHA: &str =
    "ebffdb9fb1897702a87835eb0986602e2948edb8be50036528b64f5eccf78009";
const ARCHIVED_EMITTER_SHA: &str =
    "c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f";
// Emitter identity recorded by the historical XCII.771 experiment (the frozen
// release at that time). It is NOT the live frozen emitter: the experiment
// outputs stay bound to the identity they were produced with.
const RECORDED_XCII771_FROZEN_EMIT_SHA: &str =
    "70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f";
const MAX_BLOB_BYTES: u64 = 8_388_608;
const TARGET_TASK: &str = "arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT";

fn evidence() -> PathBuf {
    repo_root().join("research/experiments/xcii771")
}

fn load(rel: &str) -> J {
    parse_j_file(&evidence().join(rel))
}

fn gi(value: &J, path: &[&str]) -> i64 {
    j_path(value, path)
        .as_i64()
        .unwrap_or_else(|| panic!("json path {} is not an integer", path.join(".")))
}

fn gs<'a>(value: &'a J, path: &[&str]) -> &'a str {
    j_path(value, path)
        .as_str()
        .unwrap_or_else(|| panic!("json path {} is not a string", path.join(".")))
}

fn gb(value: &J, path: &[&str]) -> bool {
    j_path(value, path)
        .as_bool()
        .unwrap_or_else(|| panic!("json path {} is not a boolean", path.join(".")))
}

fn truthy(value: Option<&J>) -> bool {
    match value {
        None | Some(J::Null) => false,
        Some(J::Bool(flag)) => *flag,
        Some(J::Int(v)) => *v != 0,
        Some(J::UInt(v)) => *v != 0,
        Some(J::Float(v)) => *v != 0.0,
        Some(J::Str(s)) => !s.is_empty(),
        Some(J::Arr(a)) => !a.is_empty(),
        Some(J::Obj(o)) => !o.is_empty(),
        Some(J::IntKeyObj(o)) => !o.is_empty(),
        Some(J::BigInt(s)) => s != "0",
    }
}

fn arr_strings(value: &J, path: &[&str]) -> Vec<String> {
    j_path(value, path)
        .as_arr()
        .unwrap_or_else(|| panic!("json path {} is not an array", path.join(".")))
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect()
}

fn is_rand_conv(mid: &str) -> bool {
    matches!(mid, "M011" | "M039" | "M041")
}

#[test]
fn test_xcii771_evidence_is_complete_and_under_blob_limit() {
    let results = load("results.json");
    let mutants = load("mutants.json");
    let defects = load("defect-ledger.json");
    let historical_doc =
        parse_j_file(&repo_root().join("research/experiments/xcii747/mutants.json"));
    let historical_mutants: std::collections::BTreeMap<String, J> = historical_doc
        .get("mutants")
        .and_then(J::as_arr)
        .expect("historical mutants")
        .iter()
        .map(|m| (gs(m, &["id"]).to_string(), m.clone()))
        .collect();

    assert_eq!(arr_strings(&results, &["survivors"]), IDS.to_vec());
    assert_eq!(gi(&mutants, &["mutant_count"]), 9);
    let mutant_rows = mutants.get("mutants").and_then(J::as_arr).expect("mutants");
    let mutant_ids: Vec<String> = mutant_rows
        .iter()
        .map(|m| gs(m, &["id"]).to_string())
        .collect();
    assert_eq!(mutant_ids, IDS.to_vec());
    for m in mutant_rows {
        let mid = gs(m, &["id"]);
        let historical = historical_mutants
            .get(mid)
            .unwrap_or_else(|| panic!("missing historical mutant {mid}"));
        assert_eq!(m.get("operator"), historical.get("operator"), "{mid}");
        assert_eq!(m.get("index"), historical.get("index"), "{mid}");
        assert_eq!(m.get("original"), historical.get("original"), "{mid}");
        assert_eq!(m.get("mutated"), historical.get("mutated"), "{mid}");
        assert_eq!(gs(m, &["source_sha256"]).len(), 64, "{mid}");
        assert_eq!(gs(m, &["object_sha256"]).len(), 64, "{mid}");
        assert_eq!(gi(m, &["object_bytes"]), 696, "{mid}");
    }

    let result_rows = results.get("rows").and_then(J::as_arr).expect("rows");
    let result_ids: Vec<String> = result_rows
        .iter()
        .map(|r| gs(r, &["id"]).to_string())
        .collect();
    assert_eq!(result_ids, IDS.to_vec());
    let entries = defects.get("entries").and_then(J::as_arr).expect("entries");
    let entry_ids: Vec<String> = entries.iter().map(|e| gs(e, &["id"]).to_string()).collect();
    assert_eq!(entry_ids, IDS.to_vec());
    assert_eq!(gi(&defects, &["summary", "survivors_total"]), 9);
    assert_eq!(
        gi(
            &defects,
            &["summary", "confirmed_equivalent_under_emission_and_kernel"]
        ),
        0
    );
    assert_eq!(
        gi(
            &defects,
            &["summary", "not_closed_emission_kernel_weakness"]
        ),
        9
    );
    for entry in entries {
        assert!(!gb(
            entry,
            &["equivalence_confirmed_by_emission_and_kernel"]
        ));
        assert_eq!(
            gs(entry, &["status"]),
            "not_closed_emission_kernel_weakness"
        );
        assert!(gs(entry, &["observed_defect"]).contains("legacy"));
        assert!(truthy(entry.get("observed_defect")));
        assert!(truthy(entry.get("prior_equivalence_claim")));
    }

    fn walk(path: &std::path::Path) {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            let p = entry.path();
            if p.is_dir() {
                walk(&p);
            } else if p.is_file() {
                let size = p.metadata().unwrap().len();
                assert!(
                    size < MAX_BLOB_BYTES,
                    "evidence blob over 8 MiB: {} ({size})",
                    p.display()
                );
            }
        }
    }
    walk(&evidence());
    assert!(evidence().join("README.md").is_file());
    assert!(evidence().join("tooling-incident-M011.json").is_file());
}

#[test]
fn test_xcii771_emission_identity_and_outcomes() {
    // Live frozen state: the current frozen engine binary must match the bytes
    // present at its recorded path (independent file digest, not a historical
    // hard-coded experiment constant).
    let frozen = parse_j_file(&repo_root().join("research/sealed/frozen.json"));
    let frozen_emit = frozen
        .get("engine_binaries")
        .and_then(J::as_arr)
        .expect("engine_binaries")
        .iter()
        .find(|e| e.get("name").and_then(J::as_str) == Some("emit"))
        .expect("frozen emit engine");
    let live_sha = gs(frozen_emit, &["sha256"]);
    assert_eq!(live_sha.len(), 64, "frozen emit sha256 must be a digest");
    assert_ne!(live_sha, ARCHIVED_EMITTER_SHA);
    assert!(gb(frozen_emit, &["present"]));
    let frozen_path = repo_root().join(gs(frozen_emit, &["path"]));
    let live_bytes = fs::read(&frozen_path).expect("frozen emit binary present at recorded path");
    assert_eq!(
        sha256::hex(&live_bytes),
        live_sha,
        "frozen.json emit sha256 must equal the bytes on disk"
    );
    assert_eq!(gi(frozen_emit, &["bytes"]), live_bytes.len() as i64);
    let emission = load("emission-results.json");
    let emitters = j_path(&emission, &["emitters"]);
    assert_eq!(
        gs(emitters, &["current_frozen_release", "path"]),
        "target/release/emit"
    );
    assert_eq!(
        gs(emitters, &["current_frozen_release", "sha256"]),
        RECORDED_XCII771_FROZEN_EMIT_SHA
    );
    assert!(gb(
        emitters,
        &["current_frozen_release", "matches_frozen_json"]
    ));
    assert_eq!(
        gs(emitters, &["archived_xcii716_frozen_release", "sha256"]),
        ARCHIVED_EMITTER_SHA
    );
    let artifact = repo_root().join(gs(
        emitters,
        &["archived_xcii716_frozen_release", "source_artifact"],
    ));
    assert!(artifact.is_file());
    assert_eq!(
        gs(&emission, &["original_answer_sha256"]),
        ORIGINAL_ANSWER_SHA
    );
    assert_eq!(gi(&emission, &["original_answer_bytes"]), 409816);
    for mid in IDS {
        let rec = j_path(&emission, &["mutants", mid]);
        let current = j_path(rec, &["current_frozen_release"]);
        assert_eq!(
            gs(current, &["emitter_sha256"]),
            RECORDED_XCII771_FROZEN_EMIT_SHA,
            "{mid}"
        );
        assert_eq!(gi(current, &["rc"]), 1, "{mid}");
        assert!(!gb(current, &["answer_written"]), "{mid}");
        assert!(
            gs(current, &["stderr"])
                .contains("constant-multiply-mod query requires full-reduction guard"),
            "{mid}"
        );
        let archived = j_path(rec, &["archived_xcii716_frozen_release"]);
        assert_eq!(
            gs(archived, &["emitter_sha256"]),
            ARCHIVED_EMITTER_SHA,
            "{mid}"
        );
        assert_eq!(gi(archived, &["rc"]), 0, "{mid}");
        assert!(gb(archived, &["answer_written"]), "{mid}");
        let answer_sha = gs(archived, &["answer_sha256"]);
        assert_eq!(answer_sha.len(), 64, "{mid}");
        assert_ne!(answer_sha, ORIGINAL_ANSWER_SHA, "{mid}");
        assert!(!gb(archived, &["matches_original_answer"]), "{mid}");
        let expected_match = matches!(mid, "M080" | "M081" | "M100");
        assert_eq!(
            gb(archived, &["matches_archived_original_answer"]),
            expected_match,
            "{mid}"
        );
    }
}

#[test]
fn test_xcii771_kernel_outcomes_and_budget_one_ledgers() {
    let emission = load("emission-results.json");
    let results = load("results.json");
    for mid in IDS {
        let result = load(&format!("kernel/{mid}.json"));
        assert_eq!(
            gs(&result, &["status"]),
            "killed_kernel_or_adjudicator",
            "{mid}"
        );
        assert!(gb(&result, &["killed"]), "{mid}");
        assert_eq!(
            gs(&result, &["answer_sha256"]),
            gs(
                &emission,
                &[
                    "mutants",
                    mid,
                    "archived_xcii716_frozen_release",
                    "answer_sha256"
                ]
            ),
            "{mid}"
        );
        let kernel = j_path(&result, &["kernel"]);
        assert_eq!(gi(kernel, &["sealed_capture_rc"]), 5, "{mid}");
        assert!(gb(kernel, &["tactic_exception"]), "{mid}");
        assert!(gb(kernel, &["adjudicator_rejected"]), "{mid}");
        assert!(!gb(kernel, &["checked_line"]), "{mid}");
        assert!(gb(kernel, &["refused_line"]), "{mid}");
        let stderr_tail = gs(kernel, &["stderr_tail"]);
        assert!(
            stderr_tail.contains("sealed: REFUSED: adjudicator rejected the capture"),
            "{mid}"
        );
        assert!(stderr_tail.contains("cap.sh: group="), "{mid}");
        assert_eq!(gi(&result, &["attempt_budget"]), 1, "{mid}");
        assert!(
            gs(&result, &["command"]).contains("--attempt-budget 1"),
            "{mid}"
        );

        let ledger_path = evidence().join(format!("attempt-ledgers/{mid}.json"));
        let ledger = load(&format!("attempt-ledgers/{mid}.json"));
        let transcript_path = evidence().join(format!("transcripts/{mid}.txt"));
        let transcript_raw = fs::read(&transcript_path).unwrap();
        let transcript_sha = sha256::hex(&transcript_raw);
        assert_eq!(gi(&ledger, &["attempt_budget"]), 1, "{mid}");
        let attempts = ledger
            .get("attempts")
            .and_then(J::as_arr)
            .expect("attempts");
        assert_eq!(attempts.len(), 1, "{mid}");
        assert_eq!(gs(&ledger, &["outcome"]), "refused", "{mid}");
        let attempt = &attempts[0];
        assert_eq!(gi(attempt, &["attempt_index"]), 1, "{mid}");
        assert_eq!(gs(attempt, &["status"]), "failed", "{mid}");
        assert_eq!(gi(attempt, &["kernel_rc"]), 0, "{mid}");
        assert_eq!(gi(attempt, &["adjudicator_rc"]), 1, "{mid}");
        assert_eq!(
            gs(attempt, &["failure_information", "failure_class"]),
            "tactic_exception",
            "{mid}"
        );
        assert_eq!(gs(attempt, &["transcript_sha256"]), transcript_sha, "{mid}");
        assert_eq!(
            gi(attempt, &["transcript_bytes"]),
            transcript_raw.len() as i64,
            "{mid}"
        );

        // Validate the committed ledger against the committed transcript copy.
        let mut local = read_json_pv(&ledger_path).unwrap();
        let transcript_abs = transcript_path.to_string_lossy().into_owned();
        if let Some(PValue::Arr(items)) = local.get_mut("attempts") {
            if let Some(PValue::Obj(fields)) = items.get_mut(0) {
                if let Some((_, value)) = fields.iter_mut().find(|(k, _)| k == "transcript") {
                    *value = PValue::str(transcript_abs);
                }
            }
        }
        let problems = al::validate_ledger_data(&local, &ledger_path, None, true, None, true);
        assert_eq!(problems, Vec::<String>::new(), "{mid}");

        // Budgeted-ledger check through the native CLI on a bounded temp copy.
        let tmp = TempDir::new(&format!("xcii771-{mid}"));
        let local_path = write_text(
            tmp.path(),
            "ledger.json",
            &(local.dumps_pretty(2, true, true) + "\n"),
        );
        let checked = run_bin(
            "attempt_budget",
            &[
                "validate-ledger".to_string(),
                "--ledger".to_string(),
                local_path.to_string_lossy().into_owned(),
                "--budget".to_string(),
                "1".to_string(),
                "--target".to_string(),
                TARGET_TASK.to_string(),
            ],
        );
        assert_eq!(checked.code, 0, "{mid}: {}", checked.combined());
        let checked_doc = parse_j(&checked.stdout);
        assert!(gb(&checked_doc, &["ok"]), "{mid}");
        assert_eq!(gi(&checked_doc, &["budget"]), 1, "{mid}");
        assert_eq!(gi(&checked_doc, &["attempts"]), 1, "{mid}");
        assert_eq!(gs(&checked_doc, &["outcome"]), "refused", "{mid}");

        let row = results
            .get("rows")
            .and_then(J::as_arr)
            .expect("results rows")
            .iter()
            .find(|r| r.get("id").and_then(J::as_str) == Some(mid))
            .unwrap_or_else(|| panic!("missing results row {mid}"));
        assert_eq!(gi(row, &["ledger_validate_rc"]), 0, "{mid}");
        assert_eq!(gi(row, &["ledger_budget_check_rc"]), 0, "{mid}");
        assert_eq!(gi(row, &["kernel_sealed_capture_rc"]), 5, "{mid}");
        assert!(!gb(row, &["kernel_closed"]), "{mid}");
    }
}

#[test]
fn test_xcii771_exact_observed_exception_classes() {
    for mid in IDS {
        let result = load(&format!("kernel/{mid}.json"));
        let raw = fs::read(evidence().join(format!("transcripts/{mid}.txt"))).unwrap();
        let transcript = String::from_utf8_lossy(&raw);
        if is_rand_conv(mid) {
            assert!(
                transcript.contains("ANSWER_EXCEPTION: Failure(\"RAND_CONV: Not a combination\")"),
                "{mid}"
            );
            assert!(transcript.contains("===TACTIC EXCEPTION==="), "{mid}");
        } else {
            assert!(
                transcript.contains(
                    "ANSWER_EXCEPTION: Failure(\"BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'\")"
                ),
                "{mid}"
            );
            assert!(transcript.contains("===TACTIC EXCEPTION==="), "{mid}");
        }
        assert!(
            !transcript.contains("===VERDICT=== status=checked"),
            "{mid}"
        );
        assert_eq!(gi(&result, &["kernel", "sealed_capture_rc"]), 5, "{mid}");
    }
}
