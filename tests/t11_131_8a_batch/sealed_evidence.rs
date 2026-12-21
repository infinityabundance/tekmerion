//! Ported `tests/test_extract_sealed_queries.py`,
//! `tests/test_sealed_verdict_wording.py`, `tests/test_sealed_bench_schema.py`,
//! `tests/test_answer_self_containment.py` and
//! `tests/test_t11_118_8_ots_status.py` (T11.131.8a).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use tekmerion::tools::answer_self_containment as asc;
use tekmerion::tools::evidence_adjudication as adj;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::ots_status;
use tekmerion::tools::re_adjudicate;
use tekmerion::tools::sealed_bench;

use crate::support::*;

// ---------------------------------------------------------------------------
// tests/test_extract_sealed_queries.py
// ---------------------------------------------------------------------------

const EXTRACT_TASK: &str = "arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT";

fn extract_fixture() -> (TempDir, String) {
    let tmp = TempDir::new("extract-queries");
    let root = tmp.path();
    write_text(
        root,
        "research/sealed/targets.json",
        &format!("{{\"targets\":[{{\"task\":\"{EXTRACT_TASK}\",\"arch\":\"arm\"}}]}}\n"),
    );
    let query = "ensures arm (nonoverlapping (x, 4) (z, 4) /\\ ...)";
    write_text(
        root,
        ".bench/problems.json",
        &format!(
            "{{\"{EXTRACT_TASK}\":{{\"query\":{}}}}}\n",
            json::quote_string(query)
        ),
    );
    (tmp, query.to_string())
}

fn run_extract(root: &Path, out: &Path, queries_dir: &Path, extra: &[&str]) -> Run {
    let mut args = vec![
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
        "--queries-dir".to_string(),
        queries_dir.to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(|s| s.to_string()));
    let root_s = root.to_string_lossy().into_owned();
    run_bin_in(
        "extract_sealed_queries",
        &args,
        &repo_root(),
        &[("TEKMERION_REPO_ROOT", &root_s)],
    )
}

#[test]
fn test_extract_sealed_queries_problems_source_is_recorded_with_exact_bytes() {
    let (tmp, query) = extract_fixture();
    let root = tmp.path();
    let out = root.join("queries.json");
    let queries_dir = root.join("queries");
    let run = run_extract(root, &out, &queries_dir, &["--query-from-problems"]);
    assert_eq!(run.code, 0, "{}", run.combined());
    let document = parse_json_file(&out);
    assert_eq!(document.get("counts").unwrap().get_i64("targets"), Some(1));
    assert_eq!(
        document.get("counts").unwrap().get_i64("extracted"),
        Some(1)
    );
    assert_eq!(document.get("counts").unwrap().get_i64("absent"), Some(0));
    let entry = &document.get_array("targets").unwrap()[0];
    assert_eq!(entry.get_str("status"), Some("extracted"));
    assert_eq!(entry.get_str("source"), Some("problems.json#query"));
    let expected = query.as_bytes();
    assert_eq!(
        entry.get_str("sha256"),
        Some(tekmerion::tools::sha256::hex(expected).as_str())
    );
    assert_eq!(entry.get_i64("bytes"), Some(expected.len() as i64));
    let written = fs::read(queries_dir.join(format!("{EXTRACT_TASK}.txt"))).unwrap();
    assert_eq!(written, expected);
    let problems_sha = sha256_file(&root.join(".bench/problems.json"));
    assert_eq!(
        document.get_str("problems_sha256"),
        Some(problems_sha.as_str())
    );
    let rule = document.get_str("rule").unwrap().to_lowercase();
    assert!(rule.contains("never taken from the proof"));
    assert!(rule.contains("problems.json#query"));
    assert!(!rule.contains(".ml proof is not opened"));
    assert!(rule.contains(".ml proof is only hashed"));
}

#[test]
fn test_extract_sealed_queries_default_is_unchanged_without_the_flag() {
    let (tmp, _) = extract_fixture();
    let root = tmp.path();
    let out = root.join("queries.json");
    let queries_dir = root.join("queries");
    let run = run_extract(root, &out, &queries_dir, &[]);
    assert_eq!(run.code, 0, "{}", run.combined());
    let document = parse_json_file(&out);
    assert_eq!(document.get("counts").unwrap().get_i64("targets"), Some(1));
    assert_eq!(
        document.get("counts").unwrap().get_i64("extracted"),
        Some(0)
    );
    assert_eq!(document.get("counts").unwrap().get_i64("absent"), Some(1));
    let entry = &document.get_array("targets").unwrap()[0];
    assert_eq!(entry.get_str("status"), Some("absent"));
    assert_eq!(entry.get_str("source"), None);
    assert!(!queries_dir.join(format!("{EXTRACT_TASK}.txt")).exists());
    assert!(document.get("problems_sha256").is_none());
    assert!(document
        .get_str("rule")
        .unwrap()
        .to_lowercase()
        .contains("never taken from the proof"));
}

#[test]
fn test_extract_sealed_queries_problem_query_is_not_a_proof() {
    let (_tmp, query) = extract_fixture();
    assert!(!query.contains("let "));
    assert!(!query.contains("Theorem"));
    assert!(query.to_lowercase().contains("nonoverlapping"));
}

// ---------------------------------------------------------------------------
// tests/test_sealed_verdict_wording.py
// ---------------------------------------------------------------------------

const VW_TASK: &str = "arm.test.T_CORRECT";
const VW_STATEMENT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const VW_OBJECT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const VW_CERT: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
const VW_STATEMENT_FILE: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
const VW_ADJUDICATOR: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

fn capture_text(banner: &str) -> String {
    format!(
        "===SEALED MANIFEST===\n\
task={VW_TASK}\n\
kernel=/tmp/hol\n\
adjudicator=/tmp/adjudicate sha256={VW_ADJUDICATOR}\n\
answer=/tmp/answer.fed sha256={VW_CERT}\n\
answer_fed=/tmp/fed/answer.fed sha256={VW_CERT}\n\
statement=/tmp/statement.txt sha256={VW_STATEMENT_FILE}\n\
object=/tmp/object.o sha256={VW_OBJECT}\n\
expected_statement_sha256={VW_STATEMENT}\n\
expected_object_sha256={VW_OBJECT}\n\
===END MANIFEST===\n\
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0\n\
CheckedVerdict theorem=T_CORRECT conclusion_sha256={VW_STATEMENT} \
answer_sha256={VW_CERT} object_sha256={VW_OBJECT} hyp=0 frees=0 \
mask=[1, 2, 3] source={VW_TASK}\n\
sealed: {banner}: kernel rc=0, adjudicator rc=0\n"
    )
}

#[test]
fn test_sealed_verdict_wording_success_line_says_checked_not_admitted() {
    let path = repo_root().join("tools/sealed_capture.sh");
    let script = fs::read_to_string(&path).unwrap();
    assert!(script.contains("echo \"sealed: CHECKED: kernel rc=$kernel_rc, adjudicator rc=0\""));
    assert!(!script.contains("echo \"sealed: ADMITTED:"));
    let check = run_os(
        &["bash", "-n", path.to_string_lossy().as_ref()],
        &repo_root(),
        &[],
    );
    assert_eq!(check.code, 0, "{}", check.combined());
}

#[test]
fn test_sealed_verdict_wording_both_banners_parse_same_codes() {
    let mut parsed = BTreeMap::new();
    for banner in ["ADMITTED", "CHECKED"] {
        let event = adj::parse_adjudication_event(&capture_text(banner))
            .unwrap_or_else(|| panic!("{banner} did not parse"));
        assert_eq!(event.get_i64("kernel_exit"), Some(0), "{banner}");
        assert_eq!(event.get_i64("adjudicator_exit"), Some(0), "{banner}");
        assert_eq!(event.get_str("theorem"), Some("T_CORRECT"), "{banner}");
        assert_eq!(
            event.get_str("conclusion_sha256"),
            Some(VW_STATEMENT),
            "{banner}"
        );
        assert_eq!(event.get_str("source"), Some(VW_TASK), "{banner}");
        parsed.insert(banner, event);
    }
    assert_eq!(parsed["ADMITTED"], parsed["CHECKED"]);
}

#[test]
fn test_sealed_verdict_wording_both_banners_build_same_entry() {
    let mut entries = BTreeMap::new();
    for banner in ["ADMITTED", "CHECKED"] {
        let (entry, problems) = adj::adjudication_event_entry(
            "capture.log.gz",
            &capture_text(banner),
            VW_TASK,
            VW_CERT,
            VW_STATEMENT,
            VW_OBJECT,
            VW_STATEMENT_FILE,
            VW_ADJUDICATOR,
        );
        assert_eq!(problems, Vec::<String>::new(), "{banner}");
        let mut entry = entry.unwrap_or_else(|| panic!("{banner} no entry"));
        if let Json::Obj(map) = &mut entry {
            map.remove("bytes");
            map.remove("sha256");
        }
        entries.insert(banner, entry);
    }
    assert_eq!(entries["ADMITTED"], entries["CHECKED"]);
}

#[test]
fn test_sealed_verdict_wording_re_adjudicate_accepts_both_banners() {
    assert!(re_adjudicate::has_verdict_line(&capture_text("ADMITTED")));
    assert!(re_adjudicate::has_verdict_line(&capture_text("CHECKED")));
    assert!(!re_adjudicate::has_verdict_line(
        "sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=5, kernel rc=0)\n"
    ));
}

// ---------------------------------------------------------------------------
// tests/test_sealed_bench_schema.py
// ---------------------------------------------------------------------------

#[test]
fn test_sealed_bench_schema_emitted_is_success_and_proved_is_not() {
    assert_eq!(sealed_bench::expected_outcome("valid"), "emitted");
    assert!(sealed_bench::OBSERVED_OUTCOMES.contains(&"emitted"));
    assert!(!sealed_bench::OBSERVED_OUTCOMES.contains(&"proved"));
    for status in sealed_bench::STATUSES {
        assert_ne!(sealed_bench::expected_outcome(status), "proved");
    }
}

#[test]
fn test_sealed_bench_schema_classify_success_and_kernel_verdict_separate() {
    let (outcome, detail) = sealed_bench::classify(Some(0), false, Path::new("/nonexistent/out"));
    assert_eq!(outcome, "emitted");
    assert_eq!(detail, "");
    assert!(sealed_bench::CSV_FIELDS.contains(&"kernel_verdict"));
    assert_eq!(sealed_bench::DEFAULT_KERNEL_VERDICT, "not-run");
    let verdicts: BTreeSet<&str> = sealed_bench::KERNEL_VERDICTS.into_iter().collect();
    assert_eq!(
        verdicts,
        ["not-run", "checked", "residual", "refused"]
            .into_iter()
            .collect()
    );
}

#[test]
fn test_sealed_bench_schema_kernel_verdict_mapping_is_validated() {
    let tmp = TempDir::new("sealed-bench-schema");
    let path = tmp.path().join("verdicts.json");
    fs::write(&path, r#"{"x86.task.A":"residual","x86.task.B":"checked"}"#).unwrap();
    let loaded = sealed_bench::load_kernel_verdicts(&path).unwrap();
    assert_eq!(
        loaded.get("x86.task.A").map(String::as_str),
        Some("residual")
    );
    assert_eq!(
        loaded.get("x86.task.B").map(String::as_str),
        Some("checked")
    );
    fs::write(&path, r#"{"x86.task.A":"proved"}"#).unwrap();
    assert!(sealed_bench::load_kernel_verdicts(&path).is_err());
    fs::write(&path, r#"["not-an-object"]"#).unwrap();
    assert!(sealed_bench::load_kernel_verdicts(&path).is_err());
}

// ---------------------------------------------------------------------------
// tests/test_answer_self_containment.py
// ---------------------------------------------------------------------------

fn asc_library_symbols() -> BTreeSet<String> {
    asc::load_allowlist(&repo_root()).unwrap().0
}

#[test]
fn test_answer_self_containment_repository_scan_counts_and_unbound_names() {
    let report = asc::scan_repository(&repo_root()).unwrap();
    let s = report.get("summary").unwrap();
    assert_eq!(s.get_i64("accepted_rows"), Some(279));
    assert_eq!(s.get_i64("scanned_rows"), Some(279));
    assert_eq!(s.get_i64("self_contained_rows"), Some(246));
    assert_eq!(s.get_i64("unbound_rows"), Some(33));
    assert_eq!(s.get_i64("distinct_unbound_identifiers"), Some(12));
    assert_eq!(s.get_i64("unbound_identifier_occurrences"), Some(37));
    let names = s.get("unbound_names").unwrap();
    for (name, rows) in [
        ("mmlemma", 3),
        ("swlemma", 5),
        ("lemma1", 2),
        ("lemma2", 1),
        ("ADK_36_TAC", 1),
        ("p256k1redlemma", 2),
        ("WORD_NEGMODINV_SEED_LEMMA_16", 2),
        ("BIGNUM_FROM_MEMORY_LT_P521", 2),
    ] {
        assert_eq!(
            names.get(name).and_then(|v| v.get_i64("rows")),
            Some(rows),
            "{name}"
        );
    }
    for byte_name in [
        "BIGNUM_FROMBEBYTES_4_CORRECT",
        "BIGNUM_FROMBEBYTES_6_CORRECT",
        "BIGNUM_FROMLEBYTES_4_CORRECT",
        "BIGNUM_FROMLEBYTES_6_CORRECT",
    ] {
        assert_eq!(
            names.get(byte_name).and_then(|v| v.get_i64("rows")),
            Some(4),
            "{byte_name}"
        );
    }
    let rows = report.get_array("rows").unwrap();
    assert!(rows.iter().all(|row| row
        .get_str("answer_sha256")
        .map(|s| !s.is_empty())
        .unwrap_or(false)));
    let statuses: BTreeSet<&str> = rows
        .iter()
        .filter_map(|row| row.get_str("status"))
        .collect();
    assert_eq!(
        statuses,
        ["self_contained", "unbound"].into_iter().collect()
    );
}

#[test]
fn test_answer_self_containment_mmlemma_and_swlemma_fail_closed_unless_defined() {
    let symbols = asc_library_symbols();
    let answer = "(fun g -> try\n  RULE_ASSUM_TAC(fun th -> try MATCH_MP mmlemma th with Failure _ -> th) THEN\n  RULE_ASSUM_TAC(REWRITE_RULE[swlemma]) THEN\n  ALL_TAC g with e -> raise e)\n";
    let res = asc::scan_answer(
        "arm.bignum_x.BIGNUM_X_CORRECT",
        answer,
        "`!x. x = x`",
        &symbols,
    );
    assert_eq!(res.get_str("status"), Some("unbound"));
    let names: BTreeSet<&str> = res
        .get_array("unbound_identifiers")
        .unwrap()
        .iter()
        .filter_map(|item| item.get_str("name"))
        .collect();
    assert_eq!(names, ["mmlemma", "swlemma"].into_iter().collect());
    let defined = "(fun g -> try\n  let swlemma = WORD_RULE `x = x` in\n  let mmlemma = prove(`x = x`, REFL_TAC) in\n  RULE_ASSUM_TAC(fun th -> try MATCH_MP mmlemma th with Failure _ -> th) THEN\n  RULE_ASSUM_TAC(REWRITE_RULE[swlemma]) THEN\n  ALL_TAC g with e -> raise e)\n";
    let res2 = asc::scan_answer(
        "arm.bignum_x.BIGNUM_X_CORRECT",
        defined,
        "`!x. x = x`",
        &symbols,
    );
    assert_eq!(res2.get_str("status"), Some("self_contained"));
}

#[test]
fn test_answer_self_containment_comments_strings_and_quotations_ignored() {
    let symbols = asc_library_symbols();
    let answer = "(* mmlemma swlemma in a nested (* comment *) block *)\nlet msg = \"mmlemma swlemma inside a string\" in\nlet t = prove(`mmlemma swlemma x = x`, REFL_TAC) in\nALL_TAC\n";
    let res = asc::scan_answer("arm.bignum_x.BIGNUM_X_CORRECT", answer, "`x = x`", &symbols);
    assert_eq!(res.get_str("status"), Some("self_contained"));
}

#[test]
fn test_answer_self_containment_local_binders_multiline() {
    let mut symbols = asc_library_symbols();
    symbols.insert("some_value".to_string());
    let answer = "let helper (a, b)\n      (c: term ref option)\n      (d: thm_tactic) =\n  let rec f x = x and g y = y in\n  for i = 0 to 3 do\n    (match some_value with Some v -> v | None -> 0) |> ignore\n  done;\n  List.map (fun th -> th) []\n";
    let res = asc::scan_answer("arm.bignum_x.BIGNUM_X_CORRECT", answer, "`x = x`", &symbols);
    assert_eq!(res.get_str("status"), Some("self_contained"));
}

#[test]
fn test_answer_self_containment_query_symbols_and_derived_exec_name() {
    let symbols = asc_library_symbols();
    let query = "`!z x a pc. ensures arm (\\s. aligned_bytes_loaded s (word pc) bignum_montsqr_p384_alt_tmc /\\ bignum_from_memory (x,6) s = a) (\\s. bignum_from_memory (z,6) s = a)`";
    let answer =
        "ARM_SIM_TAC BIGNUM_MONTSQR_P384_ALT_EXEC (1--2) THEN BIGNUM_MONTSQR_P384_ALT_CORRECT";
    let res = asc::scan_answer(
        "arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT",
        answer,
        query,
        &symbols,
    );
    assert_eq!(res.get_str("status"), Some("self_contained"));
}

#[test]
fn test_answer_self_containment_allowlist_excludes_target_local_helpers() {
    let (symbols, cfg) = asc::load_allowlist(&repo_root()).unwrap();
    assert_eq!(
        cfg.get_str("schema"),
        Some("tekmerion.answer-self-containment-allowlist.v1")
    );
    for helper in [
        "mmlemma",
        "swlemma",
        "lemma1",
        "lemma2",
        "ADK_36_TAC",
        "p256k1redlemma",
        "WORD_NEGMODINV_SEED_LEMMA_16",
        "BIGNUM_FROM_MEMORY_LT_P521",
        "BIGNUM_FROMBEBYTES_4_CORRECT",
        "BIGNUM_FROMBEBYTES_6_CORRECT",
        "BIGNUM_FROMLEBYTES_4_CORRECT",
        "BIGNUM_FROMLEBYTES_6_CORRECT",
    ] {
        assert!(!symbols.contains(helper), "{helper}");
    }
}

#[test]
fn test_answer_self_containment_missing_answer_fails_closed() {
    let tmp = TempDir::new("asc-missing");
    let root = tmp.path();
    fs::create_dir_all(root.join("research/axis-a/observations")).unwrap();
    fs::create_dir_all(root.join("tools")).unwrap();
    copy_file(
        &repo_root().join("tools/answer_self_containment_allowlist.json"),
        &root.join("tools/answer_self_containment_allowlist.json"),
    );
    write_text(
        root,
        "research/axis-a/coverage.csv",
        "\"task\",\"arch\",\"status\"\n\"arm.x.BIGNUM_X_CORRECT\",\"arm\",\"official_accepted\"\n",
    );
    assert!(asc::scan_repository(root).is_err());
}

#[test]
fn test_answer_self_containment_deterministic_render_and_report_check() {
    let full = repo_root().join("tools/answer_self_containment_allowlist.json");
    assert!(full.is_file());
    let report = asc::scan_repository(&repo_root()).unwrap();
    let text = asc::render_json(&report);
    assert!(text.ends_with('\n'));
    assert!(!text.contains("generated_at"));
    let run = run_bin("answer_self_containment", &["--check".to_string()]);
    assert_eq!(run.code, 0, "{}", run.combined());
}

// ---------------------------------------------------------------------------
// tests/test_t11_118_8_ots_status.py
// ---------------------------------------------------------------------------

const ORIGINAL_OTS_SHA256: &[(&str, &str)] = &[
    (
        "research/axis-a/reserve-target-contracts-v4.json.ots",
        "dce7aaeac4fca1036faaab2f081f311cbe81596e8b3ecbe368b36304640ff83b",
    ),
    (
        "research/axis-a/sealed-reserve-v1.json.ots",
        "80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304",
    ),
    (
        "research/axis-a/sealed-reserve-v2.json.ots",
        "2e87a63adf7049a16f67ff72f3e04e1f889b0d80e8e460be143ae2bf5221b760",
    ),
    (
        "research/axis-a/sealed-reserve-v3.json.ots",
        "d305a505bb440adba7c911b5a62f04f97808fee7018bd6d3e0afccb3625752f9",
    ),
    (
        "research/axis-a/sealed-reserve-v4.json.ots",
        "20f37c57e8b4ee922ab0504611a3458f228ed2d1d012a1971d735abf3b6a2e40",
    ),
    (
        "research/axis-a/sealed-reserve-v5.json.ots",
        "2ad94298bc189805051f3a459f67e4a6f1b99aa8d8842f5985a0b5e764bd52a5",
    ),
    (
        "research/axis-a/sealed-reserve.json.ots",
        "80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304",
    ),
    (
        "research/evidence/crates/tekmerion-0.5.0.sha256.ots",
        "ea8370fe9811f539df1fd05990dcd2cedb311a40d8be0c9559b08e8ebe5ab14a",
    ),
    (
        "research/evidence/crates/tekmerion-0.5.1.sha256.ots",
        "4721c6232e3a716cdcaf008e04c8b57480ec71faf075c2383027b97f200ef8f9",
    ),
    (
        "research/hf-mirror-map.json.ots",
        "7193e503313fe8e499740cd83b05ad63d3ee4b55a750d945ccd45344e0e9a008",
    ),
    (
        "research/sealed/reserve-populations-v4-eligibility.json.ots",
        "683c238fdee3c40ad447a4d27f0eb77ed3579b18e429f9731ad2be78afd00f63",
    ),
    (
        "research/sealed/reserve-populations-v4.json.ots",
        "bd075b45eb1f373e71e71bf65951ddc46a56b0927fbeb1cbaadd8b2632703bf8",
    ),
    (
        "research/sealed/reserve2/preregistration.json.ots",
        "e44b3c6970f6cb103e239456321da93f10e072b94fe51d8bba914ae2be987b48",
    ),
    (
        "research/sealed/reserve3/attempt2/preregistration.json.ots",
        "de115b0798c89725f99f99234e41fa0ee0c1731a6fa08d8c8abd69f1cf2fbfc8",
    ),
    (
        "research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json.ots",
        "af4347cbe6681a3ae0af9b490e81c63aaadd441f4fc64c0210bf30c4c92864a8",
    ),
    (
        "research/sealed/reserve3/attempt2/reexecution/final/preregistration.json.ots",
        "32ce867e2caeb31de979408dfe597e9034aebcae6f42abeddb909dda1b1aa7f8",
    ),
    (
        "research/sealed/reserve3/attempt2/reexecution/preregistration.json.ots",
        "a66085f9bbda85918b99ae4bf75d7e924e37d206040134f4b413fb7b1f1e01ee",
    ),
    (
        "research/sealed/reserve3/preregistration.json.ots",
        "b4acde9d8273deb092fb54c510d86abe16df2f06d3334fa8f2aebcf7201cf036",
    ),
    (
        "research/sealed/reserve3/void-attempt1.json.ots",
        "469ec344478173f0ecd9e26b0fa48f320832e9125086fb329eca55ca896410eb",
    ),
    (
        "research/specs/go-addmulvvw-statement-r2.txt.ots",
        "4ef6f89d55baac11fe1698b22fb256c53e07e89abb9131c84f26ec12509819f7",
    ),
    (
        "research/specs/go-addmulvvw-statement-r3.txt.ots",
        "e62b541ea5aeba2a57769264762cf93b3ab5522cea1815fa0209986d9ced2161",
    ),
    (
        "research/specs/go-holdouts-declaration-r2.md.ots",
        "8429ffb1b024e205160b4afaf8128c0c720caa129da5a288e23474000de82568",
    ),
    (
        "research/specs/go-holdouts-declaration.md.ots",
        "d28615b0d1d0370295668ff329454e1860b4aa50f9523c5d94d1d3872e2f0b64",
    ),
];

const PENDING_ANCHORS: &[&str] = &[
    "research/axis-a/sealed-reserve-v4.json.ots",
    "research/axis-a/sealed-reserve-v5.json.ots",
    "research/sealed/reserve3/attempt2/preregistration.json.ots",
    "research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json.ots",
    "research/sealed/reserve3/attempt2/reexecution/final/preregistration.json.ots",
    "research/sealed/reserve3/attempt2/reexecution/preregistration.json.ots",
    "research/sealed/reserve3/void-attempt1.json.ots",
];

fn ots_parse(rel: &str) -> PValue {
    let path = repo_root().join(rel);
    ots_status::parse_ots(&fs::read(&path).unwrap()).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn attestation_heights(parsed: &PValue) -> BTreeSet<i64> {
    parsed
        .get_arr("bitcoin_attestations")
        .unwrap()
        .iter()
        .map(|item| item.get_i64("block_height").unwrap())
        .collect()
}

/// A clean root exposing only the real `research/` anchors. Synthetic `.ots`
/// fixture files under `tests/fixtures/` are excluded by construction (the
/// pre-existing tree policy keeps real anchors under `research/`).
fn ots_root() -> TempDir {
    let tmp = TempDir::new("ots-root");
    symlink(repo_root().join("research"), tmp.path().join("research")).unwrap();
    tmp
}

fn ots_run(args: &[&str]) -> Run {
    let tmp = ots_root();
    let mut full = vec![
        "--root".to_string(),
        tmp.path().to_string_lossy().into_owned(),
    ];
    full.extend(args.iter().map(|s| s.to_string()));
    run_bin("ots_status", &full)
}

#[test]
fn test_ots_original_proofs_parse_to_known_attestations() {
    let confirmed = ots_parse("research/specs/go-addmulvvw-statement-r2.txt.ots");
    assert_eq!(confirmed.get_str("status"), Some("bitcoin_block_attested"));
    let atts = confirmed.get_arr("bitcoin_attestations").unwrap();
    assert_eq!(atts.len(), 1);
    assert_eq!(atts[0].get_i64("block_height"), Some(979360));
    assert_eq!(
        atts[0].get_str("merkle_root"),
        Some("8b15a15d8bd3b95684c368532e5954b565c006b29b7e0d3c083536656090fb6b")
    );
    let holdouts = ots_parse("research/specs/go-holdouts-declaration-r2.md.ots");
    assert_eq!(holdouts.get_str("status"), Some("bitcoin_block_attested"));
    let atts = holdouts.get_arr("bitcoin_attestations").unwrap();
    assert_eq!(atts[0].get_i64("block_height"), Some(979490));
    assert_eq!(
        atts[0].get_str("merkle_root"),
        Some("72fb1dc0f3da1bb3e438a9b717fd0323a3f77943cfbdf0e951b6429815c849b1")
    );
    let pending = ots_parse("research/axis-a/sealed-reserve-v4.json.ots");
    assert_eq!(pending.get_str("status"), Some("calendar_only_pending"));
    assert_eq!(pending.get_arr("bitcoin_attestations").unwrap().len(), 0);
    assert_eq!(pending.get_arr("pending_calendars").unwrap().len(), 4);
}

#[test]
fn test_ots_upgraded_proof_parses_and_preserves_anchored_digest() {
    let original = ots_parse("research/axis-a/reserve-target-contracts-v4.json.ots");
    let upgraded = ots_status::parse_ots(
        &fs::read(
            repo_root().join("research/ots-upgrades/axis-a/reserve-target-contracts-v4.json.ots"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(upgraded.get_str("status"), Some("bitcoin_block_attested"));
    assert_eq!(
        upgraded.get_str("anchored_file_digest"),
        original.get_str("anchored_file_digest")
    );
    assert_eq!(
        attestation_heights(&upgraded),
        [980689i64, 980690, 980710, 980715].into_iter().collect()
    );
    let roots: BTreeMap<i64, String> = upgraded
        .get_arr("bitcoin_attestations")
        .unwrap()
        .iter()
        .map(|item| {
            (
                item.get_i64("block_height").unwrap(),
                item.get_str("merkle_root").unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        roots.get(&980689).map(String::as_str),
        Some("5f778e05322d39dc827b7a718942e395254533b4aa4302c94edf047dee6ac5d6")
    );
    assert_eq!(
        roots.get(&980715).map(String::as_str),
        Some("57bfd5695ef8e33fdb49a3654a5457595cf7cfb008af5dd0f7bf14302b613396")
    );
}

#[test]
fn test_ots_bad_magic_is_rejected() {
    assert!(ots_status::parse_ots(b"not-an-ots-proof").is_err());
}

#[test]
fn test_ots_every_original_anchor_is_byte_unchanged() {
    for (rel, expected) in ORIGINAL_OTS_SHA256 {
        let path = repo_root().join(rel);
        assert!(path.is_file(), "{rel}");
        assert_eq!(&sha256_file(&path), expected, "{rel}");
    }
}

#[test]
fn test_ots_status_record_covers_all_committed_anchors() {
    let status = parse_json_file(&repo_root().join("research/ots-status.json"));
    let rows = status.get_array("anchors").unwrap();
    let recorded: BTreeMap<&str, &str> = rows
        .iter()
        .filter_map(|row| Some((row.get_str("path")?, row.get_str("sha256")?)))
        .collect();
    for (rel, expected) in ORIGINAL_OTS_SHA256 {
        assert_eq!(recorded.get(rel).copied(), Some(*expected), "{rel}");
    }
}

#[test]
fn test_ots_status_file_is_canonical_and_deterministic() {
    let tmp = ots_root();
    let status =
        ots_status::build_status(tmp.path(), &tmp.path().join("research/ots-upgrades")).unwrap();
    let text = ots_status::canonical_json(&status);
    assert_eq!(
        fs::read_to_string(repo_root().join("research/ots-status.json")).unwrap(),
        text
    );
    assert_eq!(ots_status::canonical_json(&status), text);
}

#[test]
fn test_ots_check_lists_anchors_and_passes() {
    let proc = ots_run(&["--check"]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    assert!(proc.stdout.contains(
        "SUMMARY: anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7 upgraded_files=14"
    ));
    assert!(proc
        .stdout
        .contains(&format!("PENDING: {}", PENDING_ANCHORS.join(", "))));
    assert!(proc.stdout.contains(
        "TARGET_MISMATCH: research/axis-a/sealed-reserve.json.ots, research/sealed/reserve-populations-v4-eligibility.json.ots"
    ));
    for (rel, _) in ORIGINAL_OTS_SHA256 {
        assert!(proc.stdout.contains(rel), "{rel}");
    }
    assert!(proc.stdout.contains("ots_status: OK"));
}

#[test]
fn test_ots_fixtures_under_tests_are_not_anchors() {
    // Real repository via `git ls-files`: synthetic `.ots` files under
    // `tests/fixtures/` must not pollute anchor discovery.
    let repo_check = run_bin(
        "ots_status",
        &[
            "--root".to_string(),
            repo_root().to_string_lossy().into_owned(),
            "--check".to_string(),
        ],
    );
    assert_eq!(repo_check.code, 0, "{}", repo_check.combined());
    assert!(
        repo_check
            .stdout
            .contains("SUMMARY: anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7 upgraded_files=14"),
        "{}",
        repo_check.combined()
    );

    // Non-git root exercising the walk fallback with both `research/` and
    // `tests/` exposed.
    let tmp = TempDir::new("ots-walk-root");
    symlink(repo_root().join("research"), tmp.path().join("research")).unwrap();
    symlink(repo_root().join("tests"), tmp.path().join("tests")).unwrap();
    let walk_check = run_bin(
        "ots_status",
        &[
            "--root".to_string(),
            tmp.path().to_string_lossy().into_owned(),
            "--check".to_string(),
        ],
    );
    assert_eq!(walk_check.code, 0, "{}", walk_check.combined());
    assert!(
        walk_check
            .stdout
            .contains("SUMMARY: anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7 upgraded_files=14"),
        "{}",
        walk_check.combined()
    );
}

#[test]
fn test_ots_json_output_matches_committed_status_and_is_stable() {
    let first = ots_run(&["--json"]);
    let second = ots_run(&["--json"]);
    assert_eq!(first.code, 0, "{}", first.combined());
    assert_eq!(second.code, 0, "{}", second.combined());
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(
        first.stdout,
        fs::read_to_string(repo_root().join("research/ots-status.json")).unwrap()
    );
}

#[test]
fn test_ots_summary_counts_and_upgrades() {
    let status = parse_json_file(&repo_root().join("research/ots-status.json"));
    let summary = status.get("summary").unwrap();
    assert_eq!(summary.get_i64("anchor_count"), Some(23));
    assert_eq!(summary.get_i64("original_bitcoin_block_attested"), Some(2));
    assert_eq!(summary.get_i64("upgraded_bitcoin_block_attested"), Some(14));
    assert_eq!(summary.get_i64("pending_after_upgrade_attempt"), Some(7));
    assert_eq!(summary.get_i64("upgraded_proofs_committed"), Some(14));
    let pending: Vec<&str> = summary
        .get_array("pending_paths")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(pending, PENDING_ANCHORS.to_vec());
    let mismatch: Vec<&str> = summary
        .get_array("target_digest_mismatch_paths")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(
        mismatch,
        vec![
            "research/axis-a/sealed-reserve.json.ots",
            "research/sealed/reserve-populations-v4-eligibility.json.ots"
        ]
    );
    let rows = status.get_array("anchors").unwrap();
    let by_path: BTreeMap<&str, &Json> = rows
        .iter()
        .filter_map(|row| Some((row.get_str("path")?, row)))
        .collect();
    for path in PENDING_ANCHORS {
        let row = by_path.get(path).unwrap();
        assert_eq!(
            row.get_str("upgrade_state"),
            Some("pending_after_upgrade_attempt")
        );
        assert!(row.get("upgraded").map(Json::is_null).unwrap_or(true));
        assert_eq!(row.get_str("status"), Some("calendar_only_pending"));
    }
    let upgraded_rows: Vec<&Json> = rows
        .iter()
        .filter(|row| row.get("upgraded").map(|v| !v.is_null()).unwrap_or(false))
        .collect();
    assert_eq!(upgraded_rows.len(), 14);
    for row in upgraded_rows {
        let upgraded = row.get("upgraded").unwrap();
        assert_eq!(
            row.get_str("upgrade_state"),
            Some("upgraded_bitcoin_block_attested")
        );
        assert_eq!(upgraded.get_bool("same_anchored_digest"), Some(true));
        assert_eq!(upgraded.get_str("status"), Some("bitcoin_block_attested"));
        assert!(!upgraded
            .get_array("bitcoin_attestations")
            .unwrap()
            .is_empty());
        assert!(repo_root()
            .join(upgraded.get_str("path").unwrap())
            .is_file());
    }
    let reserve_target = by_path
        .get("research/axis-a/sealed-reserve.json.ots")
        .unwrap()
        .get("target")
        .unwrap();
    let matching: Vec<&str> = reserve_target
        .get_array("matching_current_targets")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(matching, vec!["research/axis-a/sealed-reserve-v1.json"]);
    let elig = by_path
        .get("research/sealed/reserve-populations-v4-eligibility.json.ots")
        .unwrap()
        .get("target")
        .unwrap();
    assert_eq!(elig.get_array("matching_current_targets").unwrap().len(), 0);
}

#[test]
fn test_ots_check_fails_on_status_file_mismatch() {
    let tmp = TempDir::new("ots-tamper");
    let tampered = tmp.path().join("ots-status.json");
    copy_file(&repo_root().join("research/ots-status.json"), &tampered);
    let mut data = parse_json_file(&tampered);
    if let Json::Obj(map) = &mut data {
        if let Some(Json::Obj(summary)) = map.get_mut("summary") {
            summary.insert("anchor_count".into(), Json::Int(999));
        }
        fs::write(&tampered, format!("{}\n", json::encode_pretty(&data, 2))).unwrap();
    }
    let proc = ots_run(&[
        "--check",
        "--status-file",
        tampered.to_string_lossy().as_ref(),
    ]);
    assert_eq!(proc.code, 1, "{}", proc.combined());
    assert!(proc.stderr.contains("FAIL"));
    assert!(proc.stderr.contains("status file differs"));
}

#[test]
fn test_ots_validation_rejects_upgraded_proof_for_different_anchor() {
    let mut status = tekmerion::tools::sealed_common::read_json_pv_ordered(
        &repo_root().join("research/ots-status.json"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    // Mutate the first anchor's upgraded.same_anchored_digest to false.
    if let PValue::Obj(members) = &mut status {
        if let Some((_, PValue::Arr(anchors))) = members.iter_mut().find(|(k, _)| k == "anchors") {
            if let Some(PValue::Obj(anchor)) = anchors.get_mut(0) {
                if let Some((_, PValue::Obj(upgraded))) =
                    anchor.iter_mut().find(|(k, _)| k == "upgraded")
                {
                    if let Some((_, value)) = upgraded
                        .iter_mut()
                        .find(|(k, _)| k == "same_anchored_digest")
                    {
                        *value = PValue::Bool(false);
                    }
                }
            }
        }
    }
    let errors = ots_status::validate_status(&status);
    assert!(
        errors
            .iter()
            .any(|error| error.contains("different file digest")),
        "{errors:?}"
    );
}

#[test]
fn test_ots_block_observations_cover_every_attested_block() {
    let observations = parse_json_file(&repo_root().join("research/ots-block-observations.json"));
    assert_eq!(
        observations.get_str("source"),
        Some("https://blockstream.info/api")
    );
    let blocks = observations.get("blocks").unwrap().as_obj().unwrap();
    let status = parse_json_file(&repo_root().join("research/ots-status.json"));
    let mut attested: BTreeSet<String> = BTreeSet::new();
    for row in status.get_array("anchors").unwrap() {
        let mut proofs = vec![row.clone()];
        if let Some(upgraded) = row.get("upgraded").filter(|v| !v.is_null()) {
            proofs.push(upgraded.clone());
        }
        for proof in proofs {
            for att in proof.get_array("bitcoin_attestations").unwrap() {
                let height = att.get_i64("block_height").unwrap().to_string();
                attested.insert(height.clone());
                let block = blocks
                    .get(&height)
                    .unwrap_or_else(|| panic!("block {height}"));
                assert_eq!(block.get_str("merkle_root"), att.get_str("merkle_root"));
                assert_eq!(
                    block.get_str("proof_merkle_root"),
                    att.get_str("merkle_root")
                );
                assert_eq!(block.get_bool("matches_proof"), Some(true));
                assert!(block.get_i64("timestamp").unwrap() > 0);
                assert_eq!(block.get_str("hash").unwrap().len(), 64);
            }
        }
    }
    let block_keys: BTreeSet<String> = blocks.keys().cloned().collect();
    assert_eq!(attested, block_keys);
}
