//! Native port of `tests/test_sampled_mutation.py` (13 tests).
//! Invokes the native `tekmerion::tools::sampled_mutation` module and the
//! native `sampled_mutation` binary; no Python runtime is invoked.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use tekmerion::tools::big_math::BigInt;
use tekmerion::tools::mutation_harness as mh;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sampled_mutation as sm;

use crate::support::*;

fn evidence_dir() -> PathBuf {
    repo_root().join("research/experiments/xcii772")
}

fn build_sample() -> J {
    sm::build_sample(sm::DEFAULT_SAMPLE_SIZE, sm::SEED).expect("build sample")
}

fn selected_entries<'a>(sample: &'a J) -> &'a [J] {
    j_arr(sample, &["selected"])
}

fn find_selected<'a>(sample: &'a J, task: &str) -> &'a J {
    selected_entries(sample)
        .iter()
        .find(|entry| entry.get_str("task") == Some(task))
        .unwrap_or_else(|| panic!("task {task} not in sample"))
}

fn bigint_hex_lower(value: &BigInt) -> String {
    if value.is_zero() {
        return "0x0".to_string();
    }
    let mut current = value.clone().abs();
    let sixteen = BigInt::from_i64(16);
    let mut digits = Vec::new();
    while !current.is_zero() {
        let (q, r) = current.div_rem_floor(&sixteen);
        let digit = r.to_u64().unwrap_or(0) as u32;
        digits.push(char::from_digit(digit, 16).unwrap_or('0'));
        current = q;
    }
    digits.reverse();
    format!("0x{}", digits.into_iter().collect::<String>())
}

#[test]
fn sample_is_deterministic_and_covers_the_246_population() {
    let first = sm::canonical_json(&build_sample());
    let second = sm::canonical_json(&build_sample());
    assert_eq!(first, second);
    let sample = build_sample();
    assert_eq!(sample.get("sample_size").and_then(J::as_i64), Some(48));
    assert_eq!(
        j_i64(&sample, &["population", "eligible_self_contained_accepted"]),
        246
    );
    assert_eq!(
        j_i64(&sample, &["population", "excluded_pending_repair_unbound"]),
        33
    );
    let selected = selected_entries(&sample);
    assert_eq!(selected.len(), 48);
    let unique: BTreeSet<&str> = selected
        .iter()
        .map(|item| item.get_str("task").unwrap_or(""))
        .collect();
    assert_eq!(unique.len(), 48);
    let mut tasks: Vec<String> = selected
        .iter()
        .map(|item| item.get_str("task").unwrap_or("").to_string())
        .collect();
    let original = tasks.clone();
    tasks.sort();
    assert_eq!(original, tasks);
    for item in selected {
        let arch = item.get_str("arch").unwrap_or("");
        assert!(arch == "arm" || arch == "x86");
        let construction = item.get_str("construction").unwrap_or("");
        assert!(!construction.starts_with("pending"));
        assert!(!item
            .get_str("observation_path")
            .unwrap_or("")
            .contains("/proofs/"));
        assert!(!item
            .get_str("object_path")
            .unwrap_or("")
            .contains("/proofs/"));
    }
    let strata = j_arr(&sample, &["strata"]);
    assert_eq!(
        strata.len() as i64,
        sample
            .get("stratum_count")
            .and_then(J::as_i64)
            .unwrap_or(-1)
    );
    let pop_sum: i64 = strata
        .iter()
        .map(|item| item.get("population").and_then(J::as_i64).unwrap_or(0))
        .sum();
    let sample_sum: i64 = strata
        .iter()
        .map(|item| item.get("sample").and_then(J::as_i64).unwrap_or(0))
        .sum();
    assert_eq!(pop_sum, 246);
    assert_eq!(sample_sum, 48);
    for item in strata {
        let n = item.get("sample").and_then(J::as_i64).unwrap_or(0);
        let pop = item.get("population").and_then(J::as_i64).unwrap_or(0);
        assert!(n >= 1);
        assert!(n <= pop);
        assert_eq!(
            item.get("inclusion_probability").and_then(J::as_str),
            Some(format!("{n}/{pop}").as_str())
        );
        assert_eq!(
            item.get("selected")
                .and_then(J::as_arr)
                .map(|a| a.len() as i64),
            Some(n)
        );
    }
}

#[test]
fn generated_sample_bytes_are_reproducible() {
    let text = sm::canonical_json(&build_sample());
    let committed =
        fs::read_to_string(evidence_dir().join("sample.json")).expect("read sample.json");
    assert_eq!(text, committed);
}

#[test]
fn pending_repair_rows_are_excluded() {
    let sample = build_sample();
    let excluded_vec = j_str_array(&sample, &["exclusions", "pending_repair_unbound_tasks"]);
    let excluded: BTreeSet<String> = excluded_vec.into_iter().collect();
    assert_eq!(excluded.len(), 33);
    let selected: BTreeSet<String> = selected_entries(&sample)
        .iter()
        .map(|item| item.get_str("task").unwrap_or("").to_string())
        .collect();
    assert!(excluded.intersection(&selected).next().is_none());
    let admission =
        sm::read_json_allowed(&repo_root().join(sm::ADMISSION_REL)).expect("admission status");
    let pending: BTreeSet<String> = j_arr(&admission, &["rows"])
        .iter()
        .filter(|row| row.get("strict_admission_eligible").and_then(J::as_bool) != Some(true))
        .map(|row| row.get_str("task").unwrap_or("").to_string())
        .collect();
    assert_eq!(excluded, pending);
}

#[test]
fn modulus_constants_match_cited_committed_sources() {
    let moduli: [(&str, &str); 9] = [
        ("p_25519", "research/receipts/ix57/probe_stamps.ml"),
        ("p_256", "tools/csat_bridge.ml"),
        (
            "p_256k1",
            "research/receipts/xcii584-demont-p256k1-replay.md",
        ),
        (
            "p_384",
            "research/receipts/xcii727-sealed-clean-tomont-reclose.md",
        ),
        (
            "p_521",
            "research/receipts/xcii727-sealed-clean-tomont-reclose.md",
        ),
        ("p_sm2", "research/receipts/xcii565-demont-replay.md"),
        ("m_25519", "tools/x25_moduli_extra.ml"),
        ("n_256k1", "tools/x25_moduli_extra.ml"),
        ("n_sm2", "tools/x25_moduli_extra.ml"),
    ];
    for (name, source) in moduli {
        let value = sm::modulus_value(name).unwrap_or_else(|| panic!("no value for {name}"));
        let text = mh::read_text_allowed(&repo_root().join(source))
            .unwrap_or_else(|e| panic!("read {source}: {e}"));
        let decimal = format!("{value}");
        let hex = bigint_hex_lower(&value);
        assert!(
            text.contains(&decimal) || text.to_lowercase().contains(&hex),
            "{name} not found in {source}"
        );
    }
}

#[test]
fn no_proof_path_access_is_refused_before_read() {
    let proof_paths = [
        repo_root().join(".bench/s2n-bignum/arm/proofs/does-not-exist.ml"),
        repo_root().join(".bench/s2n-bignum/x86/proofs/does-not-exist.ml"),
        repo_root().join(".bench/ml_files/does-not-exist"),
        repo_root().join(".bench/toplevel-thms/does-not-exist.ml"),
    ];
    for path in &proof_paths {
        let err = sm::path_sha256(path).unwrap_err();
        assert_eq!(err.reason, "forbidden-proof-access");
        let err = sm::read_json_allowed(path).unwrap_err();
        assert_eq!(err.reason, "forbidden-proof-access");
    }
    match sm::preprocess_source(&proof_paths[0]) {
        Ok(_) => panic!("preprocess should refuse proof path"),
        Err(err) => assert_eq!(err.reason, "forbidden-proof-access"),
    }
}

#[test]
fn statement_mutants_generated_for_every_sampled_row() {
    let sample = build_sample();
    let results = parse_j_file(&evidence_dir().join("results.json"));
    for entry in selected_entries(&sample) {
        let query = entry.get_str("query_path").unwrap_or("");
        let text = mh::read_text_allowed(&repo_root().join(query)).expect("read statement");
        let original_sha = sm::sha256_text(&text);
        let mutants = sm::generate_generic_statement_mutants(&text).expect("mutants");
        assert_eq!(
            mutants.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["S1", "S2"],
            "{}",
            entry.get_str("task").unwrap_or("")
        );
        assert_eq!(
            mutants
                .iter()
                .map(|m| m.operator.as_str())
                .collect::<Vec<_>>(),
            vec!["weaken_conclusion", "loosen_precondition"]
        );
        for mutant in &mutants {
            assert!(
                mutant.new_text == r"(\s. T)" || mutant.new_text == r"(\s'. T)",
                "unexpected mutant text {}",
                mutant.new_text
            );
            assert_ne!(mutant.mutant_statement, text);
            assert_ne!(mutant.mutant_statement_sha256, original_sha);
        }
    }
    for row in j_arr(&results, &["rows"]) {
        let st = j_path(row, &["statement_mutation"]);
        assert_eq!(j_str(st, &["status"]), "evaluated");
        assert_eq!(j_i64(st, &["mutants_generated"]), 2);
        assert_eq!(j_i64(st, &["refused"]), 2);
        assert_eq!(j_i64(st, &["accepted_defects"]), 0);
        assert_eq!(j_str(st, &["refusal_score"]), "2/2");
        for mutant in j_arr(st, &["mutants"]) {
            assert_eq!(j_bool(mutant, &["digest_refused"]), true);
            assert_eq!(j_bool(mutant, &["refused_by_binding_checker"]), true);
            assert_eq!(j_i64(mutant, &["binding_lookup", "rc"]), 4);
        }
    }
}

#[test]
fn spec_derivation_and_honest_refusals() {
    let sample = build_sample();
    let compiled: [(&str, &str); 6] = [
        ("arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT", "add"),
        ("arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT", "mod"),
        ("arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT", "mux"),
        ("arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT", "neg"),
        (
            "arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT",
            "optneg",
        ),
        ("arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT", "optneg"),
    ];
    for (task, kind) in compiled {
        let entry = find_selected(&sample, task);
        let query = entry.get_str("query_path").unwrap_or("");
        let statement = mh::read_text_allowed(&repo_root().join(query)).expect("read statement");
        let spec = sm::derive_spec(&statement).unwrap_or_else(|e| panic!("{task}: {e}"));
        assert_eq!(spec.kind, kind, "{task}");
    }
    let x86 = selected_entries(&sample)
        .iter()
        .find(|item| item.get_str("arch") == Some("x86"))
        .expect("x86 sample row");
    let statement =
        mh::read_text_allowed(&repo_root().join(x86.get_str("query_path").unwrap_or("")))
            .expect("read statement");
    let (inputs, problems) = sm::input_evidence(x86, &repo_root());
    assert!(problems.is_empty(), "problems: {problems:?}");
    let result = sm::evaluate_instruction_mutation(x86, Some(&statement), &inputs)
        .expect("evaluate instruction");
    assert_eq!(result.get("status").and_then(J::as_str), Some("refused"));
    assert_eq!(
        j_str(&result, &["refusal", "reason"]),
        "unsupported-arch-concrete-model"
    );
    assert!(result.get("mutants").is_none());

    let refused_arm = selected_entries(&sample)
        .iter()
        .find(|item| {
            item.get_str("arch") == Some("arm")
                && !compiled
                    .iter()
                    .any(|(task, _)| item.get_str("task") == Some(task))
        })
        .expect("refused arm row");
    let statement =
        mh::read_text_allowed(&repo_root().join(refused_arm.get_str("query_path").unwrap_or("")))
            .expect("read statement");
    let (inputs, _) = sm::input_evidence(refused_arm, &repo_root());
    let result = sm::evaluate_instruction_mutation(refused_arm, Some(&statement), &inputs)
        .expect("evaluate instruction");
    assert_eq!(result.get("status").and_then(J::as_str), Some("refused"));
    let reason = j_str(&result, &["refusal", "reason"]);
    assert!(
        [
            "concrete-model-unsupported",
            "no-concrete-spec-oracle",
            "parser-refusal"
        ]
        .contains(&reason),
        "unexpected reason {reason}"
    );
    assert!(result.get("mutants").is_none());
}

#[test]
fn instruction_mutation_records_kills_and_survivor_defects() {
    let sample = build_sample();
    let entry = find_selected(&sample, "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT");
    let statement =
        mh::read_text_allowed(&repo_root().join(entry.get_str("query_path").unwrap_or("")))
            .expect("read statement");
    let (inputs, problems) = sm::input_evidence(entry, &repo_root());
    assert!(problems.is_empty(), "problems: {problems:?}");
    let result = sm::evaluate_instruction_mutation(entry, Some(&statement), &inputs).expect("eval");
    assert_eq!(result.get("status").and_then(J::as_str), Some("evaluated"));
    assert_eq!(
        j_str(&result, &["baseline", "status"]),
        "no_counterexample_found"
    );
    assert_eq!(j_bool(&result, &["baseline", "proves_correct"]), false);
    let generated = j_i64(&result, &["mutants_generated"]);
    assert!(generated > 0);
    let killed = j_i64(&result, &["killed"]);
    let survived = j_i64(&result, &["survived"]);
    let blocked = j_i64(&result, &["blocked_evaluation"]);
    assert_eq!(killed + survived + blocked, generated);
    assert_eq!(j_i64(&result, &["score_denominator"]), killed + survived);
    assert_eq!(
        j_str(&result, &["mutation_score"]),
        format!("{killed}/{}", killed + survived)
    );
    assert!(killed > 0);
    let mutants = j_arr(&result, &["mutants"]);
    let survivors: Vec<&J> = mutants
        .iter()
        .filter(|m| m.get_str("status") == Some("survived"))
        .collect();
    assert!(survivors.len() >= 1);
    for mutant in &survivors {
        assert_eq!(j_bool(mutant, &["defect_ledger_entry"]), true);
        assert!(!j_str(mutant, &["defect"]).is_empty());
        assert!(j_str(mutant, &["defect"]).contains("survivor"));
    }
    for mutant in mutants {
        if mutant.get_str("status") == Some("killed") {
            assert!(!matches!(mutant.get("counterexample"), Some(J::Null)));
            assert_eq!(j_bool(mutant, &["proves_correct"]), false);
            assert_eq!(j_str(mutant, &["status"]), "killed");
        }
    }
}

#[test]
fn score_accounting_excludes_blocked_rows_and_records_survivors() {
    let rows = vec![
        parse_j(
            r#"{
          "instruction_mutation": {
            "status": "evaluated",
            "mutants_generated": 4,
            "killed": 2,
            "survived": 1,
            "blocked_evaluation": 1
          },
          "statement_mutation": {
            "status": "evaluated",
            "mutants_generated": 2,
            "refused": 2,
            "accepted_defects": 0,
            "blocked_evaluation": 0
          }
        }"#,
        ),
        parse_j(
            r#"{
          "instruction_mutation": {
            "status": "refused",
            "refusal": {"reason": "unsupported-arch-concrete-model"}
          },
          "statement_mutation": {
            "status": "blocked",
            "refusal": {"reason": "statement-layout-unrecognized"}
          }
        }"#,
        ),
    ];
    let agg = sm::aggregate_results(&rows, &[]);
    assert_eq!(j_i64(&agg, &["instruction", "rows_evaluated"]), 1);
    assert_eq!(j_i64(&agg, &["instruction", "rows_refused_or_blocked"]), 1);
    assert_eq!(j_i64(&agg, &["instruction", "score_denominator"]), 3);
    assert_eq!(j_str(&agg, &["instruction", "mutation_score"]), "2/3");
    assert_eq!(j_i64(&agg, &["instruction", "blocked_evaluation"]), 1);
    assert_eq!(
        j_path(&agg, &["instruction", "refusal_classes"]),
        &parse_j(r#"{"unsupported-arch-concrete-model": 1}"#)
    );
    assert_eq!(j_str(&agg, &["statement", "refusal_score"]), "2/2");
    assert_eq!(
        j_path(&agg, &["statement", "blocked_classes"]),
        &parse_j(r#"{"statement-layout-unrecognized": 1}"#)
    );
}

#[test]
fn committed_results_keep_every_survivor_and_aggregate() {
    let results = parse_j_file(&evidence_dir().join("results.json"));
    let agg = j_path(&results, &["aggregate"]);
    assert_eq!(j_i64(agg, &["instruction", "killed"]), 293);
    assert_eq!(j_i64(agg, &["instruction", "survived"]), 16);
    assert_eq!(j_i64(agg, &["instruction", "score_denominator"]), 309);
    assert_eq!(j_str(agg, &["instruction", "mutation_score"]), "293/309");
    assert_eq!(j_i64(agg, &["instruction", "rows_evaluated"]), 6);
    assert_eq!(j_i64(agg, &["instruction", "rows_refused_or_blocked"]), 42);
    assert_eq!(
        j_path(agg, &["instruction", "refusal_classes"]),
        &parse_j(r#"{"concrete-model-unsupported": 15, "unsupported-arch-concrete-model": 27}"#)
    );
    assert_eq!(j_i64(agg, &["statement", "refused"]), 96);
    assert_eq!(j_i64(agg, &["statement", "accepted_defects"]), 0);
    assert_eq!(j_str(agg, &["statement", "refusal_score"]), "96/96");
    let mut row_survivors: BTreeSet<(String, String)> = BTreeSet::new();
    for row in j_arr(&results, &["rows"]) {
        let ins = j_path(row, &["instruction_mutation"]);
        if ins.get_str("status") == Some("evaluated") {
            for mutant in j_arr(ins, &["mutants"]) {
                if mutant.get_str("status") == Some("survived") {
                    row_survivors.insert((
                        row.get_str("task").unwrap_or("").to_string(),
                        mutant.get_str("id").unwrap_or("").to_string(),
                    ));
                }
            }
        }
    }
    let survivors = j_arr(&results, &["survivors"]);
    let ledger: BTreeSet<(String, String)> = survivors
        .iter()
        .map(|item| {
            (
                item.get_str("task").unwrap_or("").to_string(),
                item.get_str("mutant_id").unwrap_or("").to_string(),
            )
        })
        .collect();
    assert_eq!(row_survivors, ledger);
    assert_eq!(survivors.len(), 16);
    for item in survivors {
        assert!(!item.get_str("reason").unwrap_or("").is_empty());
    }
    assert_eq!(
        results
            .get("statement_defects")
            .and_then(J::as_arr)
            .map(|a| a.len()),
        Some(0)
    );
}

#[test]
fn report_json_and_markdown_are_deterministic() {
    let sample = build_sample();
    let results = parse_j_file(&evidence_dir().join("results.json"));
    let report_json = sm::build_report_json(&sample, &results);
    assert_eq!(
        sm::canonical_json(&report_json),
        fs::read_to_string(evidence_dir().join("report.json")).unwrap()
    );
    assert_eq!(
        sm::render_report_md(&report_json),
        fs::read_to_string(evidence_dir().join("report.md")).unwrap()
    );
    for row in j_arr(&results, &["rows"]) {
        let ins = j_path(row, &["instruction_mutation"]);
        if let Some(mutants) = ins.get("mutants").and_then(J::as_arr) {
            for mutant in mutants {
                for key in ["elapsed_ms", "detection_ms", "total_time_ms", "total_ms"] {
                    assert!(mutant.get(key).is_none(), "unexpected timing key {key}");
                }
            }
        }
    }
}

#[test]
fn evidence_blobs_are_under_8_mib() {
    for name in ["sample.json", "results.json", "report.json", "report.md"] {
        let path = evidence_dir().join(name);
        assert!(path.is_file(), "{name}");
        let size = fs::metadata(&path).unwrap().len();
        assert!(size < 8 * 1024 * 1024, "{name}: {size}");
    }
}

#[test]
fn cli_check_modes_and_tamper_detection() {
    let evidence = evidence_dir();
    let run = run_bin_strings(
        "sampled_mutation",
        &[
            "sample",
            "--check",
            evidence.join("sample.json").to_str().unwrap(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains("sample check OK"));
    let tmp = TempDir::new("sm-cli");
    let work_dir = tmp.path().join("work");
    let run = run_bin_strings(
        "sampled_mutation",
        &[
            "run",
            "--check",
            "--out-dir",
            evidence.to_str().unwrap(),
            "--work-dir",
            work_dir.to_str().unwrap(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains("run check OK"));
    let bad = tmp.path().join("sample.json");
    fs::write(&bad, "{}\n").unwrap();
    let run = run_bin_strings(
        "sampled_mutation",
        &["sample", "--check", bad.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_eq!(run.code, 1);
    assert!(run.stderr.contains("FAILED"));
}
