//! Ported `tools/test_variant_manifest.py` (T11.131.8c).
//!
//! Exercises the native `variant_manifest` CLI on bounded synthetic roots via
//! `TEKMERION_REPO_ROOT`. No Python runtime; no `.bench` dataset is read.

use std::fs;
use std::path::Path;

use tekmerion::tools::py_json::J;

use crate::support::*;

const CONCLUSION: &str = "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f";
const STANDARD_ANSWER: &str = "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927";
const OTHER_OBJECT: &str = "2222222222222222222222222222222222222222222222222222222222222222";

fn verdict_text(object_sha: &str, status: &str, hyp: u32, frees: u32, mask: &str) -> String {
    format!(
        "noise before\n===VERDICT=== status={status} theorem=BIGNUM_MADD_CORRECT conclusion_sha256={CONCLUSION} hyp={hyp} frees={frees} axiom_mask={mask} object_sha256={object_sha}\nnoise after\n"
    )
}

struct Fixture {
    dir: TempDir,
    manifest: J,
    register_object_sha: String,
}

impl Fixture {
    fn new(tag: &str) -> Fixture {
        let dir = TempDir::new(tag);
        let root = dir.path();
        let register_object = write_text(root, "register/reg_000.o", "register-object-000");
        let register_object_sha = sha256_file(&register_object);
        let register_query = write_text(root, "register/reg_000.q", "register-query-000");
        let register_query_sha = sha256_file(&register_query);
        write_text(
            root,
            ".bench/xcii474/sealed_000/verdict.transcript",
            &verdict_text(&register_object_sha, "checked", 0, 0, "1,2,3"),
        );
        let register_variant = J::obj([
            ("index", J::int(0)),
            ("object", J::str("register/reg_000.o")),
            ("object_sha256", J::str(register_object_sha.clone())),
            ("generated_query", J::str("register/reg_000.q")),
            ("generated_query_sha256", J::str(register_query_sha)),
            ("generated_query_equals_frozen", J::bool(true)),
        ]);
        let manifest = J::obj([
            ("experiment", J::str("XCII.464")),
            ("task", J::str("T11.131.8c synthetic variant manifest")),
            (
                "baseline_original",
                J::obj([
                    ("object_sha256", J::str(register_object_sha.clone())),
                    ("answer_sha256", J::str(STANDARD_ANSWER)),
                    ("conclusion_sha256", J::str(CONCLUSION)),
                ]),
            ),
            (
                "operators_order",
                J::arr(vec![
                    J::str("register_permutation"),
                    J::str("schedule_reordering"),
                    J::str("instruction_substitution"),
                ]),
            ),
            (
                "operators",
                J::obj([
                    (
                        "register_permutation",
                        J::obj([("variants", J::arr(vec![register_variant]))]),
                    ),
                    (
                        "schedule_reordering",
                        J::obj([("variants", J::arr(Vec::<J>::new()))]),
                    ),
                    (
                        "instruction_substitution",
                        J::obj([("variants", J::arr(Vec::<J>::new()))]),
                    ),
                ]),
            ),
        ]);
        Fixture {
            dir,
            manifest,
            register_object_sha,
        }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn set_baseline_answer(&mut self, answer_sha: &str) {
        if let Some(J::Obj(members)) = self.manifest.get_mut("baseline_original") {
            if let Some((_, value)) = members.iter_mut().find(|(k, _)| k == "answer_sha256") {
                *value = J::str(answer_sha);
            }
        }
    }

    fn add_variant(
        &mut self,
        operator: &str,
        index: i64,
        answer: Option<&str>,
        frozen_query: bool,
    ) -> String {
        let rel_object = format!("{operator}/obj_{index:03}.o");
        let rel_query = format!("{operator}/query_{index:03}.q");
        let object_path = write_text(
            self.root(),
            &rel_object,
            &format!("{operator}-object-{index:03}"),
        );
        let object_sha = sha256_file(&object_path);
        let query_path = write_text(
            self.root(),
            &rel_query,
            &format!("{operator}-query-{index:03}"),
        );
        let query_sha = sha256_file(&query_path);
        if let Some(answer_text) = answer {
            let rel_answer = if operator == "schedule_reordering" {
                format!(".bench/xcii464/answer/schedule_reordering_{index:03}.generated.answer")
            } else {
                format!(".bench/xcii490/answer/{index:03}.answer")
            };
            write_text(self.root(), &rel_answer, answer_text);
        }
        let variant = J::obj([
            ("index", J::int(index)),
            ("object", J::str(rel_object)),
            ("object_sha256", J::str(object_sha.clone())),
            ("generated_query", J::str(rel_query)),
            ("generated_query_sha256", J::str(query_sha)),
            ("generated_query_equals_frozen", J::bool(frozen_query)),
        ]);
        let operators = self
            .manifest
            .get_mut("operators")
            .expect("operators object");
        let operator_obj = operators.get_mut(operator).expect("operator entry");
        let variants = operator_obj
            .get_mut("variants")
            .and_then(J::as_arr_mut)
            .expect("variants array");
        variants.push(variant);
        object_sha
    }

    fn write_verdict(
        &self,
        rel: &str,
        object_sha: &str,
        status: &str,
        hyp: u32,
        frees: u32,
        mask: &str,
    ) -> String {
        let path = write_text(
            self.root(),
            rel,
            &verdict_text(object_sha, status, hyp, frees, mask),
        );
        sha256_file(&path)
    }

    fn run(&self) -> (Run, Option<J>) {
        write_text(
            self.root(),
            "research/experiments/xcii464/manifest.json",
            &self.manifest.dumps_pretty(2, false, true),
        );
        fs::create_dir_all(self.root().join("out")).unwrap();
        let out_json = self.root().join("out/variant-manifest.json");
        let out_md = self.root().join("out/variant-manifest.md");
        let root_text = self.root().to_string_lossy().into_owned();
        let run = run_bin_in(
            "variant_manifest",
            &[
                "--out-json".to_string(),
                out_json.to_string_lossy().into_owned(),
                "--out-md".to_string(),
                out_md.to_string_lossy().into_owned(),
            ],
            self.root(),
            &[("TEKMERION_REPO_ROOT", root_text.as_str())],
        );
        let parsed = if out_json.is_file() {
            Some(parse_j_file(&out_json))
        } else {
            None
        };
        (run, parsed)
    }
}

fn find_variant<'a>(document: &'a J, operator: &str, index: i64) -> &'a J {
    j_arr(document, &["variants"])
        .iter()
        .find(|row| {
            row.get("operator").and_then(J::as_str) == Some(operator)
                && row.get("index").and_then(J::as_i64) == Some(index)
        })
        .unwrap_or_else(|| panic!("missing variant {operator}/{index}"))
}

#[test]
fn test_answer_digest_equal_to_standard_is_not_checked() {
    let mut fixture = Fixture::new("vm-standard-answer");
    let object_sha =
        fixture.add_variant("schedule_reordering", 0, Some("shared-answer-bytes"), false);
    let answer_sha = sha256_file(
        &fixture
            .root()
            .join(".bench/xcii464/answer/schedule_reordering_000.generated.answer"),
    );
    fixture.set_baseline_answer(&answer_sha);
    let (run, document) = fixture.run();
    assert_eq!(run.code, 0, "{}", run.combined());
    let document = document.expect("variant manifest json");
    let row = find_variant(&document, "schedule_reordering", 0);
    assert_eq!(j_str(row, &["kernel_status"]), "emitted-unchecked");
    assert_eq!(j_path(row, &["conclusion_sha256"]), &J::Null);
    assert_eq!(j_str(row, &["admission_class"]), "not-checked");
    assert_eq!(j_str(row, &["object_sha256"]), object_sha);
    // The answer digest is shared with the recorded standard answer, yet the
    // variant is not checked without its own verdict record.
    assert_eq!(
        j_str(&document, &["baseline_original", "answer_sha256"]),
        j_str(row, &["answer_sha256"])
    );
    assert_eq!(
        j_i64(&document, &["counts", "schedule_reordering", "not_checked"]),
        1
    );
}

#[test]
fn test_no_answer_is_not_emitted() {
    let fixture = Fixture::new("vm-no-answer");
    let mut fixture = fixture;
    fixture.add_variant("schedule_reordering", 0, None, false);
    let (run, document) = fixture.run();
    assert_eq!(run.code, 0, "{}", run.combined());
    let document = document.expect("variant manifest json");
    let row = find_variant(&document, "schedule_reordering", 0);
    assert_eq!(j_str(row, &["kernel_status"]), "not-emitted");
    assert_eq!(j_path(row, &["answer_sha256"]), &J::Null);
    assert_eq!(j_path(row, &["conclusion_sha256"]), &J::Null);
    assert_eq!(j_path(row, &["verdict_source"]), &J::Null);
}

#[test]
fn test_full_record_binds_object_and_is_checked() {
    let mut fixture = Fixture::new("vm-full-record");
    let object_sha = fixture.add_variant("schedule_reordering", 0, Some("answer-bytes"), false);
    let transcript_sha = fixture.write_verdict(
        ".bench/xcii516/run_000.log",
        &object_sha,
        "checked",
        0,
        0,
        "1,2,3",
    );
    let (run, document) = fixture.run();
    assert_eq!(run.code, 0, "{}", run.combined());
    let document = document.expect("variant manifest json");
    let row = find_variant(&document, "schedule_reordering", 0);
    assert_eq!(j_str(row, &["kernel_status"]), "checked");
    assert_eq!(j_str(row, &["conclusion_sha256"]), CONCLUSION);
    assert_eq!(j_str(row, &["object_sha256"]), object_sha);
    assert_eq!(
        j_str(row, &["verdict_source"]),
        "transcript:.bench/xcii516/run_000.log"
    );
    assert_eq!(j_str(row, &["verdict_transcript_sha256"]), transcript_sha);
}

#[test]
fn test_non_full_record_is_not_checked() {
    let mut fixture = Fixture::new("vm-non-full");
    let cases = [
        ("refused", 0, 0, "1,2,3"),
        ("checked", 1, 0, "1,2,3"),
        ("checked", 0, 2, "1,2,3"),
        ("checked", 0, 0, "1,2"),
    ];
    for (index, (status, hyp, frees, mask)) in cases.iter().enumerate() {
        let index = index as i64;
        let object_sha =
            fixture.add_variant("schedule_reordering", index, Some("answer-bytes"), false);
        fixture.write_verdict(
            &format!(".bench/xcii516/run_{index:03}.log"),
            &object_sha,
            status,
            *hyp,
            *frees,
            mask,
        );
    }
    let (run, document) = fixture.run();
    assert_eq!(run.code, 0, "{}", run.combined());
    let document = document.expect("variant manifest json");
    for index in 0..4 {
        let row = find_variant(&document, "schedule_reordering", index);
        assert_eq!(
            j_str(row, &["kernel_status"]),
            "emitted-unchecked",
            "case index {index}"
        );
        assert_eq!(j_path(row, &["conclusion_sha256"]), &J::Null);
        assert_eq!(j_path(row, &["verdict_source"]), &J::Null);
    }
}

#[test]
fn test_verdict_bound_to_another_object_raises() {
    let mut fixture = Fixture::new("vm-wrong-object");
    fixture.add_variant("schedule_reordering", 0, Some("answer-bytes"), false);
    fixture.write_verdict(
        ".bench/xcii516/run_000.log",
        OTHER_OBJECT,
        "checked",
        0,
        0,
        "1,2,3",
    );
    let (run, document) = fixture.run();
    assert_eq!(run.code, 1, "{}", run.combined());
    assert!(run.stderr.contains("REFUSED"), "{}", run.stderr);
    assert!(run.stderr.contains("binds object"), "{}", run.stderr);
    assert!(run.stderr.contains("variant object is"), "{}", run.stderr);
    assert!(document.is_none());
}

#[test]
fn test_validate_verdict_raises_on_object_mismatch() {
    let fixture = Fixture::new("vm-register-wrong-object");
    fixture.write_verdict(
        ".bench/xcii474/sealed_000/verdict.transcript",
        OTHER_OBJECT,
        "checked",
        0,
        0,
        "1,2,3",
    );
    let (run, document) = fixture.run();
    assert_eq!(run.code, 1, "{}", run.combined());
    assert!(run.stderr.contains("REFUSED"), "{}", run.stderr);
    assert!(run.stderr.contains("binds object"), "{}", run.stderr);
    assert!(document.is_none());
}

#[test]
fn test_matching_transcript_is_found() {
    let mut fixture = Fixture::new("vm-match-transcript");
    let object_sha = fixture.add_variant("schedule_reordering", 0, Some("answer-bytes"), false);
    let transcript_sha = fixture.write_verdict(
        ".bench/xcii515/sealed_000/verdict.transcript",
        &object_sha,
        "checked",
        0,
        0,
        "1,2,3",
    );
    let (run, document) = fixture.run();
    assert_eq!(run.code, 0, "{}", run.combined());
    let document = document.expect("variant manifest json");
    let row = find_variant(&document, "schedule_reordering", 0);
    assert_eq!(j_str(row, &["kernel_status"]), "checked");
    assert_eq!(j_str(row, &["object_sha256"]), object_sha);
    assert_eq!(j_str(row, &["verdict_transcript_sha256"]), transcript_sha);
    assert_eq!(
        j_str(row, &["verdict_source"]),
        "transcript:.bench/xcii515/sealed_000/verdict.transcript"
    );
}

#[test]
fn test_only_wrong_object_transcript_is_refused() {
    let mut fixture = Fixture::new("vm-only-wrong");
    fixture.add_variant("schedule_reordering", 0, Some("answer-bytes"), false);
    fixture.write_verdict(
        ".bench/xcii516/run_000.log",
        OTHER_OBJECT,
        "checked",
        0,
        0,
        "1,2,3",
    );
    let (run, _document) = fixture.run();
    assert_eq!(run.code, 1, "{}", run.combined());
    assert!(run.stderr.contains("binds object"), "{}", run.stderr);
}

#[test]
fn test_absent_transcript_is_none() {
    let mut fixture = Fixture::new("vm-absent-transcript");
    fixture.add_variant("schedule_reordering", 0, Some("answer-bytes"), false);
    let (run, document) = fixture.run();
    assert_eq!(run.code, 0, "{}", run.combined());
    let document = document.expect("variant manifest json");
    let row = find_variant(&document, "schedule_reordering", 0);
    assert_eq!(j_str(row, &["kernel_status"]), "emitted-unchecked");
    assert_eq!(j_path(row, &["verdict_source"]), &J::Null);
    assert_eq!(j_path(row, &["verdict_transcript_sha256"]), &J::Null);
}

#[test]
fn test_match_preferred_over_stale_wrong_object() {
    let mut fixture = Fixture::new("vm-prefer-match");
    let object_sha = fixture.add_variant("schedule_reordering", 0, Some("answer-bytes"), false);
    fixture.write_verdict(
        ".bench/xcii516/run_000.log",
        OTHER_OBJECT,
        "checked",
        0,
        0,
        "1,2,3",
    );
    let good_sha = fixture.write_verdict(
        ".bench/xcii515/sealed_000/verdict.transcript",
        &object_sha,
        "checked",
        0,
        0,
        "1,2,3",
    );
    let (run, document) = fixture.run();
    assert_eq!(run.code, 0, "{}", run.combined());
    let document = document.expect("variant manifest json");
    let row = find_variant(&document, "schedule_reordering", 0);
    assert_eq!(j_str(row, &["kernel_status"]), "checked");
    assert_eq!(j_str(row, &["verdict_transcript_sha256"]), good_sha);
    assert_eq!(
        j_str(row, &["verdict_source"]),
        "transcript:.bench/xcii515/sealed_000/verdict.transcript"
    );
    let _ = fs::metadata(fixture.root()).unwrap();
    let _ = fixture.register_object_sha;
}
