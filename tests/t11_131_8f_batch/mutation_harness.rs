//! Native port of `tests/test_mutation_harness.py` (15 tests).
//! Exercises the native `tekmerion::tools::mutation_harness` and
//! `concrete_counterexample` modules plus native binaries; no Python runtime.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use tekmerion::tools::concrete_counterexample::{self as cc, ConcreteTask};
use tekmerion::tools::mutation_harness as mh;
use tekmerion::tools::py_json::J;

use crate::support::*;

const DEFAULT_TASK: &str = "arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT";

fn manifest_path() -> PathBuf {
    repo_root().join("research/dev-corpus/cmul/sealed-manifest.json")
}

fn source_path() -> PathBuf {
    repo_root().join("research/dev-corpus/cmul/bignum_cmul_dev_n6.S")
}

fn object_path() -> PathBuf {
    repo_root().join("research/dev-corpus/cmul/bignum_cmul_dev_n6.o")
}

fn statement_path() -> PathBuf {
    repo_root().join("research/dev-corpus/cmul/query_cmul_dev_n6.txt")
}

fn load_default_row() -> mh::Row {
    mh::load_row(
        &manifest_path(),
        DEFAULT_TASK,
        &source_path(),
        Some(&object_path()),
        Some(&statement_path()),
    )
    .expect("load default row")
}

fn fast_search_default(instructions: &[String], seed: i64, random_cases: i64, name: &str) -> J {
    mh::fast_search_one(
        instructions,
        mh::DEFAULT_WIDTH,
        mh::DEFAULT_GUARD_BITS,
        seed,
        random_cases,
        None,
        true,
        name,
    )
    .expect("fast_search_one")
}

#[test]
fn generation_is_deterministic_and_bounded() {
    let row = load_default_row();
    let (first, first_excluded) =
        mh::generate_mutants(&row.instructions, 6, true).expect("generate mutants");
    let (second, second_excluded) =
        mh::generate_mutants(&row.instructions, 6, true).expect("generate mutants");
    let canon = |ms: &[mh::Mutant]| -> Vec<String> {
        ms.iter()
            .map(|m| m.to_json().dumps_canonical(true))
            .collect()
    };
    assert_eq!(canon(&first), canon(&second));
    let ex_first: Vec<String> = first_excluded
        .iter()
        .map(|v| v.dumps_canonical(true))
        .collect();
    let ex_second: Vec<String> = second_excluded
        .iter()
        .map(|v| v.dumps_canonical(true))
        .collect();
    assert_eq!(ex_first, ex_second);
    assert_eq!(first.len(), 302);
    let unique: BTreeSet<&str> = first.iter().map(|m| m.canonical_sha256.as_str()).collect();
    assert_eq!(unique.len(), 302);
    let ids: Vec<String> = first.iter().map(|m| m.id.clone()).collect();
    let expected_ids: Vec<String> = (1..=302).map(|i| format!("M{i:03}")).collect();
    assert_eq!(ids, expected_ids);
    let operators: BTreeSet<String> = first.iter().map(|m| m.operator.clone()).collect();
    assert_eq!(
        operators,
        ["drop", "flip", "swap"]
            .iter()
            .map(|s| s.to_string())
            .collect::<BTreeSet<_>>()
    );
    assert!(first_excluded.is_empty());
    let subset_a: Vec<String> = mh::select_kernel_subset(&first, 5, None)
        .expect("subset")
        .iter()
        .map(|m| m.id.clone())
        .collect();
    let subset_b: Vec<String> = mh::select_kernel_subset(&second, 5, None)
        .expect("subset")
        .iter()
        .map(|m| m.id.clone())
        .collect();
    assert_eq!(subset_a, subset_b);
    assert_eq!(subset_a.len(), 5);
    let killed_ids: BTreeSet<String> = first
        .iter()
        .filter(|m| m.operator == "flip" && m.category == "ldr")
        .map(|m| m.id.clone())
        .collect();
    let eligible = mh::select_kernel_subset(&first, 3, Some(&killed_ids)).expect("eligible");
    let eligible_ids: BTreeSet<String> = eligible.iter().map(|m| m.id.clone()).collect();
    assert!(eligible_ids.is_subset(&killed_ids));
}

#[test]
fn mutant_source_rendering_handles_drop_flip_swap() {
    let row = load_default_row();
    let (mutants, _) = mh::generate_mutants(&row.instructions, 6, true).expect("mutants");
    for operator in ["drop", "flip", "swap"] {
        let mutant = mutants
            .iter()
            .find(|m| m.operator == operator)
            .unwrap_or_else(|| panic!("no {operator} mutant"));
        let text =
            mh::render_mutant_source(&row.source_text, &row, &mutant.instructions).expect("render");
        assert_ne!(text, row.source_text);
        let (extracted, _) = mh::extract_instructions(&text).expect("extract rendered");
        assert_eq!(extracted, mutant.instructions);
    }
    let drop = mutants.iter().find(|m| m.operator == "drop").expect("drop");
    assert_eq!(drop.instructions.len(), row.instructions.len() - 1);
}

#[test]
fn fast_search_kills_representative_mutants_and_never_proves() {
    let row = load_default_row();
    let (mutants, _) = mh::generate_mutants(&row.instructions, 6, true).expect("mutants");
    let baseline = fast_search_default(&row.instructions, 11708, 16, "baseline");
    assert_eq!(
        baseline.get("status").and_then(J::as_str),
        Some("no_counterexample_found")
    );
    assert_eq!(
        baseline.get("proves_correct").and_then(J::as_bool),
        Some(false)
    );
    assert_eq!(baseline.get("bounded").and_then(J::as_bool), Some(true));
    assert_eq!(
        baseline.get("coverage_limited").and_then(J::as_bool),
        Some(true)
    );
    assert!(matches!(baseline.get("counterexample"), Some(J::Null)));
    let survivors: BTreeSet<&str> = [
        "M011", "M041", "M045", "M046", "M048", "M049", "M051", "M052", "M054", "M055", "M057",
        "M058", "M060", "M061", "M062", "M064", "M065", "M067", "M068", "M070", "M071", "M073",
        "M074", "M076", "M077", "M079", "M080", "M081", "M082", "M083", "M084", "M085", "M086",
        "M087", "M088", "M089", "M090", "M095", "M098", "M101", "M104", "M107", "M110", "M121",
        "M148", "M149", "M151", "M158", "M161", "M164", "M167", "M170", "M172", "M177", "M180",
        "M183", "M186", "M189", "M191", "M192", "M193", "M194", "M195", "M196", "M197", "M198",
        "M199", "M200", "M202", "M222", "M237", "M239", "M240", "M242", "M243", "M245", "M246",
        "M248", "M249", "M251", "M252", "M254", "M255", "M256", "M257", "M259", "M260", "M262",
        "M263", "M265", "M266", "M268", "M269", "M271", "M272", "M274", "M275", "M276", "M277",
        "M278", "M279", "M280", "M281", "M282", "M283", "M288", "M291", "M294", "M297", "M300",
    ]
    .into_iter()
    .collect();
    for operator in ["drop", "flip", "swap"] {
        let mutant = mutants
            .iter()
            .find(|m| m.operator == operator && !survivors.contains(m.id.as_str()))
            .unwrap_or_else(|| panic!("no non-survivor {operator} mutant"));
        let result = fast_search_default(&mutant.instructions, 11708, 16, &mutant.id);
        assert_eq!(
            result.get("status").and_then(J::as_str),
            Some("counterexample"),
            "{}",
            mutant.description
        );
        assert_eq!(result.get("rejected").and_then(J::as_bool), Some(true));
        assert_eq!(
            result.get("proves_correct").and_then(J::as_bool),
            Some(false)
        );
        assert!(!matches!(result.get("counterexample"), Some(J::Null)));
    }
}

#[test]
fn fast_evaluation_reports_score_and_survivor_defects() {
    let row = load_default_row();
    let (mutants, _) = mh::generate_mutants(&row.instructions, 6, true).expect("mutants");
    let result = mh::fast_evaluate_row(
        &row,
        &mutants,
        11708,
        16,
        mh::DEFAULT_WIDTH,
        mh::DEFAULT_GUARD_BITS,
    )
    .expect("fast evaluate");
    assert_eq!(result.get("mutant_count").and_then(J::as_i64), Some(302));
    assert_eq!(result.get("killed_fast").and_then(J::as_i64), Some(192));
    assert_eq!(result.get("survived_fast").and_then(J::as_i64), Some(110));
    assert_eq!(
        result.get("fast_mutation_score").and_then(J::as_str),
        Some("192/302")
    );
    assert_eq!(
        result.get("baseline_proves_correct").and_then(J::as_bool),
        Some(false)
    );
    assert_eq!(
        result
            .get("baseline")
            .and_then(|b| b.get("status"))
            .and_then(J::as_str),
        Some("no_counterexample_found")
    );
    let survivor_entries = result
        .get("survivors")
        .and_then(J::as_arr)
        .expect("survivors");
    let survivor_ids: BTreeSet<String> = survivor_entries
        .iter()
        .map(|e| e.get("id").and_then(J::as_str).unwrap_or("").to_string())
        .collect();
    let expected: BTreeSet<String> = [
        "M011", "M041", "M045", "M046", "M048", "M049", "M051", "M052", "M054", "M055", "M057",
        "M058", "M060", "M061", "M062", "M064", "M065", "M067", "M068", "M070", "M071", "M073",
        "M074", "M076", "M077", "M079", "M080", "M081", "M082", "M083", "M084", "M085", "M086",
        "M087", "M088", "M089", "M090", "M095", "M098", "M101", "M104", "M107", "M110", "M121",
        "M148", "M149", "M151", "M158", "M161", "M164", "M167", "M170", "M172", "M177", "M180",
        "M183", "M186", "M189", "M191", "M192", "M193", "M194", "M195", "M196", "M197", "M198",
        "M199", "M200", "M202", "M222", "M237", "M239", "M240", "M242", "M243", "M245", "M246",
        "M248", "M249", "M251", "M252", "M254", "M255", "M256", "M257", "M259", "M260", "M262",
        "M263", "M265", "M266", "M268", "M269", "M271", "M272", "M274", "M275", "M276", "M277",
        "M278", "M279", "M280", "M281", "M282", "M283", "M288", "M291", "M294", "M297", "M300",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(survivor_ids, expected);
    for entry in survivor_entries {
        assert_eq!(entry.get("killed_fast").and_then(J::as_bool), Some(false));
        assert!(entry.get("defect").is_some());
        assert!(entry
            .get("defect")
            .and_then(J::as_str)
            .map(|s| !s.is_empty())
            .unwrap_or(false));
    }
    for entry in result.get("mutants").and_then(J::as_arr).expect("mutants") {
        if entry.get("killed_fast").and_then(J::as_bool) == Some(true) {
            assert_eq!(
                entry.get("status").and_then(J::as_str),
                Some("counterexample")
            );
            assert_eq!(
                entry.get("proves_correct").and_then(J::as_bool),
                Some(false)
            );
        }
    }
}

#[test]
fn statement_generation_and_refusal_are_deterministic() {
    let statement = mh::read_text_allowed(&statement_path()).expect("read statement");
    let first = mh::generate_statement_mutants(&statement).expect("statement mutants");
    let second = mh::generate_statement_mutants(&statement).expect("statement mutants");
    let canon = |ms: &[mh::StatementMutant]| -> Vec<String> {
        ms.iter()
            .map(|m| m.to_json().dumps_canonical(true))
            .collect()
    };
    assert_eq!(canon(&first), canon(&second));
    assert_eq!(
        first.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
        vec!["S1".to_string(), "S2".to_string()]
    );
    assert_eq!(
        first.iter().map(|m| m.operator.clone()).collect::<Vec<_>>(),
        vec![
            "weaken_conclusion".to_string(),
            "loosen_precondition".to_string()
        ]
    );
    let entry = mh::load_manifest_entry(&manifest_path(), DEFAULT_TASK).expect("manifest entry");
    assert!(mh::statement_refusal_reason(statement.as_bytes(), &entry).is_none());
    for mutant in &first {
        let reason = mh::statement_refusal_reason(mutant.statement.as_bytes(), &entry);
        assert!(reason.is_some());
        assert!(reason.unwrap().contains("statement-digest-mismatch"));
    }
    let error = mh::generate_statement_mutants("not a theorem statement").unwrap_err();
    assert_eq!(error.reason, "statement-pattern");
}

#[test]
fn statement_binding_checker_refuses_mutants() {
    let tmp = TempDir::new("stmt-binding");
    let out = tmp.path().join("statements");
    let result = mh::statement_refusal_run(
        &statement_path(),
        &manifest_path(),
        DEFAULT_TASK,
        Some(&out),
        Some(&repo_root().join("tools/sealed_capture_binding.sh")),
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("statement refusal run");
    assert_eq!(result.get("refused_count").and_then(J::as_i64), Some(2));
    assert_eq!(result.get("total").and_then(J::as_i64), Some(2));
    for record in result.get("mutants").and_then(J::as_arr).expect("mutants") {
        assert_eq!(
            record.get("refused_by_digest_checker").and_then(J::as_bool),
            Some(true)
        );
        assert_eq!(
            record
                .get("refused_by_binding_checker")
                .and_then(J::as_bool),
            Some(true)
        );
        let lookup = record.get("binding_lookup").expect("binding lookup");
        assert_eq!(lookup.get("rc").and_then(J::as_i64), Some(4));
        assert!(lookup
            .get("stderr")
            .and_then(J::as_str)
            .unwrap_or("")
            .contains("does not match the sealed query"));
    }
}

#[test]
fn adjudicator_refuses_mutated_conclusion_digest() {
    let tmp = TempDir::new("adjudicate-mismatch");
    let original = "37".repeat(32);
    let mutated = "ab".repeat(32);
    let object_sha = "0c".repeat(32);
    let transcript = tmp.path().join("verdict.transcript");
    std::fs::write(
        &transcript,
        format!(
            "===VERDICT=== status=checked theorem=P_CMUL_DEV_N6_CORRECT \
conclusion_sha256={original} hyp=0 frees=0 axiom_mask=1,2,3 \
object_sha256={object_sha}\n===END===\n"
        ),
    )
    .unwrap();
    let answer = tmp.path().join("answer.fed");
    std::fs::write(&answer, b"(TAC)\n").unwrap();
    let answer_digest = sha256_file(&answer);
    let adjudicator = bin_path("adjudicate");
    let result = mh::run_adjudicator_mismatch(
        &adjudicator,
        "P_CMUL_DEV_N6_CORRECT",
        &mutated,
        &object_sha,
        &answer,
        &answer_digest,
        &transcript,
        DEFAULT_TASK,
    )
    .expect("adjudicator mismatch");
    assert_eq!(result.get("refused").and_then(J::as_bool), Some(true));
    assert_eq!(
        result.get("conclusion_mismatch").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(result.get("rc").and_then(J::as_i64), Some(1));
    assert!(result
        .get("stderr")
        .and_then(J::as_str)
        .unwrap_or("")
        .contains("ConclusionMismatch"));
}

#[test]
fn statement_run_refuses_original_digest_as_not_mutated() {
    let tmp = TempDir::new("stmt-not-mutated");
    let transcript = tmp.path().join("verdict.transcript");
    std::fs::write(&transcript, "===END===\n").unwrap();
    let answer = tmp.path().join("answer.fed");
    std::fs::write(&answer, b"(TAC)\n").unwrap();
    let original = "37".repeat(32);
    let digests = parse_j(&format!(
        "{{\"S1\":\"{}\",\"S2\":\"{}\"}}",
        original,
        "ab".repeat(32)
    ));
    let error = mh::statement_refusal_run(
        &statement_path(),
        &manifest_path(),
        DEFAULT_TASK,
        Some(&tmp.path().join("statements")),
        None,
        Some(&bin_path("adjudicate")),
        Some(&transcript),
        Some(&answer),
        Some(&"0c".repeat(32)),
        Some(&digests),
        Some(&original),
    )
    .unwrap_err();
    assert_eq!(error.reason, "digest-not-mutated");
}

#[test]
fn no_false_acceptance_in_capture_classification() {
    let checked_stdout = concat!(
        "===VERDICT=== status=checked theorem=P_CMUL_DEV_N6_CORRECT ",
        "conclusion_sha256=aa hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=bb\n",
        "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
    );
    let accepted = mh::parse_capture_evidence(0, checked_stdout, "", false);
    assert_eq!(accepted.get("killed").and_then(J::as_bool), Some(false));
    assert_eq!(
        accepted.get("status").and_then(J::as_str),
        Some("accepted_false_mutant_defect")
    );

    let refused_stderr = concat!(
        "Rejection: TacticException\n",
        "sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)\n"
    );
    let killed = mh::parse_capture_evidence(5, "", refused_stderr, false);
    assert_eq!(killed.get("killed").and_then(J::as_bool), Some(true));
    assert_eq!(
        killed.get("adjudicator_rejected").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        killed.get("status").and_then(J::as_str),
        Some("killed_kernel_or_adjudicator")
    );

    let cap_refusal = "cap.sh: cannot set RLIMIT_AS to 16777216K; refusing to run uncapped\n";
    let blocked = mh::parse_capture_evidence(3, "", cap_refusal, false);
    assert_eq!(blocked.get("killed").and_then(J::as_bool), Some(false));
    assert_eq!(blocked.get("cap_refusal").and_then(J::as_bool), Some(true));
    assert_eq!(
        blocked.get("status").and_then(J::as_str),
        Some("blocked_cap_or_timeout")
    );

    let pre_kernel = "sealed: refused: query sha256 11 does not match the sealed query 22\n";
    let blocked2 = mh::parse_capture_evidence(4, "", pre_kernel, false);
    assert_eq!(blocked2.get("killed").and_then(J::as_bool), Some(false));
    assert_eq!(
        blocked2.get("pre_kernel_refusal").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        blocked2.get("status").and_then(J::as_str),
        Some("blocked_pre_kernel_refusal")
    );

    let ambiguous = mh::parse_capture_evidence(1, "", "some unrelated error\n", false);
    assert_eq!(ambiguous.get("killed").and_then(J::as_bool), Some(false));
    assert_eq!(
        ambiguous.get("status").and_then(J::as_str),
        Some("blocked_ambiguous")
    );
}

#[test]
fn malformed_inputs_are_refused() {
    let tmp = TempDir::new("mh-malformed");
    let bad_json = tmp.path().join("bad.json");
    std::fs::write(&bad_json, "{not json").unwrap();
    let error = mh::load_manifest_entry(&bad_json, DEFAULT_TASK).unwrap_err();
    assert_eq!(error.reason, "malformed-manifest");

    let manifest_text = r#"{
      "tasks": [
        {"task":"x","arch":"arm","object_path":"o.o","object_sha256":"0000000000000000000000000000000000000000000000000000000000000000","statement_path":"q.txt","statement_sha256":"1111111111111111111111111111111111111111111111111111111111111111"},
        {"task":"x","arch":"arm","object_path":"o.o","object_sha256":"0000000000000000000000000000000000000000000000000000000000000000","statement_path":"q.txt","statement_sha256":"1111111111111111111111111111111111111111111111111111111111111111"}
      ]
    }"#;
    let dup = tmp.path().join("dup.json");
    std::fs::write(&dup, manifest_text).unwrap();
    assert_eq!(
        mh::load_manifest_entry(&dup, "x").unwrap_err().reason,
        "duplicate-task"
    );
    assert_eq!(
        mh::load_manifest_entry(&dup, "missing").unwrap_err().reason,
        "unknown-task"
    );

    assert_eq!(
        mh::extract_instructions("\t!bad\n").unwrap_err().reason,
        "malformed-source"
    );
    assert_eq!(
        mh::extract_instructions("// only a comment\n")
            .unwrap_err()
            .reason,
        "empty-source"
    );
    assert_eq!(
        mh::generate_mutants(&["nop".to_string()], 6, true)
            .unwrap_err()
            .reason,
        "missing-ret"
    );
    assert_eq!(
        mh::generate_mutants(&["sdiv x0, x1, x2".to_string(), "ret".to_string()], 6, true)
            .unwrap_err()
            .reason,
        "uncompilable-instructions"
    );
    let row = load_default_row();
    assert_eq!(
        mh::generate_mutants(&row.instructions, 0, true)
            .unwrap_err()
            .reason,
        "bad-width"
    );

    let task = mh::CmulDevTask::new(&row.instructions, 6, 320, None).expect("task");
    assert_eq!(
        task.build_case(&vec![0u64; 7], "not_a_mode", "constructed")
            .unwrap_err()
            .reason,
        "bad-alias-mode"
    );
    // Python passes a single out-of-range word (1 << 64). The native API takes
    // u64 words, so the representable bad-values case is a wrong word count;
    // an individual word can never exceed 2^64-1 at the type level.
    assert_eq!(
        task.build_case(&vec![0u64; 6], "disjoint", "constructed")
            .unwrap_err()
            .reason,
        "bad-values"
    );
    assert_eq!(
        task.build_case(&[1, 0, 0, 0, 0, 0, 1], "disjoint", "constructed")
            .unwrap_err()
            .reason,
        "precondition-violated"
    );
    let mut flags = BTreeMap::new();
    flags.insert("CC".to_string(), 1u8);
    let exec = cc::execute(
        &task.routine,
        &vec![0u64; 31],
        &BTreeMap::new(),
        None,
        Some(&flags),
    )
    .unwrap_err();
    assert_eq!(exec.reason, "malformed-flags");
    let mut bad_value_flags = BTreeMap::new();
    bad_value_flags.insert("N".to_string(), 2u8);
    let exec2 = cc::execute(
        &task.routine,
        &vec![0u64; 31],
        &BTreeMap::new(),
        None,
        Some(&bad_value_flags),
    )
    .unwrap_err();
    assert_eq!(exec2.reason, "malformed-flags");

    let missing = tmp.path().join("missing.txt");
    let error = mh::load_row(
        &manifest_path(),
        DEFAULT_TASK,
        &source_path(),
        None,
        Some(&missing),
    )
    .unwrap_err();
    assert_eq!(error.reason, "missing-statement");
    let bad_statement = tmp.path().join("query.txt");
    std::fs::write(&bad_statement, "`!x. T`").unwrap();
    let error = mh::load_row(
        &manifest_path(),
        DEFAULT_TASK,
        &source_path(),
        None,
        Some(&bad_statement),
    )
    .unwrap_err();
    assert_eq!(error.reason, "statement-digest-mismatch");
}

#[test]
fn forbidden_proof_paths_are_refused_before_read() {
    let forbidden = [
        ".bench/s2n-bignum/arm/proofs/bignum_add.ml",
        ".bench/s2n-bignum/x86/proofs/bignum_add.ml",
        ".bench/ml_files/some.ml",
        ".bench/toplevel-thms/thing.ml",
    ];
    for rel in forbidden {
        let error = mh::read_text_allowed(&repo_root().join(rel)).unwrap_err();
        assert_eq!(error.reason, "forbidden-proof-access", "path {rel}");
    }
    let error = mh::load_row(
        &manifest_path(),
        DEFAULT_TASK,
        &repo_root().join(".bench/ml_files/x.S"),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(error.reason, "forbidden-proof-access");
}

#[test]
fn emission_capture_one_records_success_and_refusal() {
    let _guard = acquire_heavy_session();
    let tmp = TempDir::new("mh-emission");
    let row = load_default_row();
    let (mutants, _) = mh::generate_mutants(&row.instructions, 6, true).expect("mutants");
    let mutant = mutants.iter().find(|m| m.id == "M011").expect("M011");
    let ok_emitter = tmp.path().join("fake_emit_ok.sh");
    write_executable(
        &ok_emitter,
        "#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do\n  if [ \"$1\" = \"--out\" ]; then out=\"$2\"; fi\n  shift\ndone\nprintf '(TAC)\\n' > \"$out\"\n",
    );
    let cap_script = repo_root().join("tools/cap.sh");
    let answer_out = tmp.path().join("answer.txt");
    let record = mh::emission_capture_one(
        &row,
        mutant,
        &ok_emitter,
        &answer_out,
        &tmp.path().join("work_ok"),
        Some(tmp.path()),
        "cmul",
        None,
        "answer",
        None,
        "128M",
        30,
        "clang",
        &cap_script,
        Some(&"00".repeat(32)),
    )
    .expect("emission ok");
    assert_eq!(record.get("rc").and_then(J::as_i64), Some(0));
    assert_eq!(
        record.get("answer_written").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(record.get("answer_bytes").and_then(J::as_i64), Some(6));
    assert_eq!(
        record.get("answer_sha256").and_then(J::as_str),
        Some(sha256_file(&answer_out).as_str())
    );
    assert_eq!(
        record.get("matches_expected_answer").and_then(J::as_bool),
        Some(false)
    );
    assert!(record
        .get("command")
        .and_then(J::as_str)
        .unwrap_or("")
        .contains("--dev-object-root"));
    assert!(tmp.path().join("work_ok/emission-result.json").is_file());

    let bad_emitter = tmp.path().join("fake_emit_bad.sh");
    write_executable(&bad_emitter, "#!/bin/sh\necho refused >&2\nexit 7\n");
    let refused = mh::emission_capture_one(
        &row,
        mutant,
        &bad_emitter,
        &tmp.path().join("missing_answer.txt"),
        &tmp.path().join("work_bad"),
        Some(tmp.path()),
        "cmul",
        None,
        "answer",
        None,
        "128M",
        30,
        "clang",
        &cap_script,
        None,
    )
    .expect("emission refused");
    assert_eq!(refused.get("rc").and_then(J::as_i64), Some(7));
    assert_eq!(
        refused.get("answer_written").and_then(J::as_bool),
        Some(false)
    );
    assert!(matches!(refused.get("answer_sha256"), Some(J::Null)));
    assert!(refused
        .get("stderr")
        .and_then(J::as_str)
        .unwrap_or("")
        .contains("refused"));
}

#[test]
fn kernel_parser_accepts_attempt_budget_and_sealed_capture_rejects_bad() {
    let args = strings(&[
        "--mutant-id",
        "M011",
        "--answer",
        "a.answer",
        "--library-dir",
        "lib",
        "--workdir",
        "wd",
        "--attempt-budget",
        "1",
    ]);
    let parsed = mh::parse_kernel(&args).expect("parse kernel");
    assert_eq!(parsed.attempt_budget, Some(1));
    let default_args = strings(&[
        "--mutant-id",
        "M011",
        "--answer",
        "a.answer",
        "--library-dir",
        "lib",
        "--workdir",
        "wd",
    ]);
    let default_parsed = mh::parse_kernel(&default_args).expect("parse kernel default");
    assert_eq!(default_parsed.attempt_budget, None);
    let script = repo_root().join("tools/sealed_capture.sh");
    for bad in ["0", "-1", "abc"] {
        let run = run_os(
            &[
                script.to_str().unwrap(),
                "--attempt-budget",
                bad,
                "--task",
                "arm.fixture.FIXTURE_CORRECT",
                "--arch",
                "arm",
                "--library-dir",
                repo_root().to_str().unwrap(),
            ],
            &repo_root(),
            &[],
        );
        assert_eq!(run.code, 2, "{}{}", run.stdout, run.stderr);
        assert!(
            run.stderr
                .contains("--attempt-budget must be a positive integer"),
            "bad={bad} stderr={}",
            run.stderr
        );
    }
}

#[test]
fn attempt_ledger_init_preregisters_budget_and_refuses_change() {
    let tmp = TempDir::new("mh-ledger");
    let root = tmp.path();
    let ledger = root.join("attempt-ledger.json");
    let transcript = root.join("verdict.transcript");
    std::fs::write(
        &transcript,
        format!(
            "===VERDICT=== status=checked theorem=FIXTURE_CORRECT \
conclusion_sha256={} hyp=0 frees=0 axiom_mask=1,2,3 object_sha256={}\n===END===\n",
            "a".repeat(64),
            "b".repeat(64)
        ),
    )
    .unwrap();
    let ledger_str = ledger.to_string_lossy().into_owned();
    let transcript_str = transcript.to_string_lossy().into_owned();
    let init_cmd = strings(&[
        "init",
        "--ledger",
        &ledger_str,
        "--task",
        "arm.fixture.FIXTURE_CORRECT",
        "--arch",
        "arm",
        "--default-constructor",
        "ARM_MK_EXEC_RULE",
        "--attempt-budget",
        "1",
    ]);
    let first = run_bin("attempt_ledger", &init_cmd);
    assert_eq!(first.code, 0, "{}{}", first.stdout, first.stderr);
    assert!(first.stdout.contains("attempt_budget=1"));
    let data = parse_j_file(&ledger);
    assert_eq!(data.get("attempt_budget").and_then(J::as_i64), Some(1));
    assert_eq!(
        data.get("attempts").and_then(J::as_arr).map(|a| a.len()),
        Some(0)
    );
    let second = run_bin("attempt_ledger", &init_cmd);
    assert_eq!(second.code, 1);
    assert!(second.stderr.contains("ledger-exists"));
    let record_cmd = strings(&[
        "record",
        "--ledger",
        &ledger_str,
        "--task",
        "arm.fixture.FIXTURE_CORRECT",
        "--arch",
        "arm",
        "--default-constructor",
        "ARM_MK_EXEC_RULE",
        "--constructor",
        "ARM_MK_EXEC_RULE",
        "--switch-kind",
        "default",
        "--kernel-rc",
        "0",
        "--transcript",
        &transcript_str,
        "--attempt-budget",
        "1",
    ]);
    let rec = run_bin("attempt_ledger", &record_cmd);
    assert_eq!(rec.code, 0, "{}{}", rec.stdout, rec.stderr);
    let over = run_bin("attempt_ledger", &record_cmd);
    assert_eq!(over.code, 1);
    assert!(over.stderr.contains("attempt-budget-exhausted"));
    let fin = run_bin(
        "attempt_ledger",
        &strings(&[
            "finalize",
            "--ledger",
            &ledger_str,
            "--outcome",
            "checked",
            "--status",
            "passing",
            "--reason",
            "adjudicated-checked",
            "--adjudicator-rc",
            "0",
        ]),
    );
    assert_eq!(fin.code, 0, "{}{}", fin.stdout, fin.stderr);
    let val = run_bin(
        "attempt_ledger",
        &strings(&["validate", "--ledger", &ledger_str]),
    );
    assert_eq!(val.code, 0, "{}{}", val.stdout, val.stderr);
    assert!(val.stdout.contains("attempt_ledger: OK"));
    let chk = run_bin(
        "attempt_budget",
        &strings(&[
            "check-ledger",
            "--ledger",
            &ledger_str,
            "--budget",
            "1",
            "--target",
            "arm.fixture.FIXTURE_CORRECT",
        ]),
    );
    assert_eq!(chk.code, 0, "{}{}", chk.stdout, chk.stderr);
    assert!(chk.stdout.contains("\"ok\":true"));
}

#[test]
fn concrete_initial_flags_are_observable() {
    let routine = cc::compile_routine(
        "flag_probe",
        "arm",
        &strings(&["adds x0, x1, x2", "adc x3, x4, x5", "ret"]),
    )
    .expect("compile routine");
    let memory: BTreeMap<u64, u8> = BTreeMap::new();
    let mut regs = vec![0u64; 32];
    regs[1] = 1;
    regs[2] = 2;
    regs[4] = 5;
    regs[5] = 6;
    let mut flags0 = BTreeMap::new();
    flags0.insert("C".to_string(), 0u8);
    let mut flags1 = BTreeMap::new();
    flags1.insert("C".to_string(), 1u8);
    let without =
        cc::execute(&routine, &regs, &memory, None, Some(&flags0)).expect("execute without");
    let _with_carry =
        cc::execute(&routine, &regs, &memory, None, Some(&flags1)).expect("execute with");
    assert_eq!(without.registers[3], 11);
    let routine2 = cc::compile_routine("flag_probe2", "arm", &strings(&["adc x3, x4, x5", "ret"]))
        .expect("compile routine2");
    let r0 = cc::execute(&routine2, &regs, &memory, None, Some(&flags0)).expect("execute0");
    assert_eq!(r0.registers[3], 11);
    let r1 = cc::execute(&routine2, &regs, &memory, None, Some(&flags1)).expect("execute1");
    assert_eq!(r1.registers[3], 12);
}
