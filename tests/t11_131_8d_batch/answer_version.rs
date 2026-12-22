//! Ported `tests/test_answer_version.py` (T11.131.8d).
//!
//! Exercises the native `answer_version` CLI and the native XCII.548 drift
//! manifest validator on bounded temporary fixtures. No Python runtime.

use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::py_json::J;
use tekmerion::tools::xcii548_validate_manifest as drift;

use crate::support::*;

const TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
const THEOREM: &str = "BIGNUM_MADD_CORRECT";
const EXPERIMENT_ID: &str = "03ce66dc32bc6921e68e44591a9c9022c03ebba3f40b8fb5a9cf69a0063166a1";
const OBJECT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const OTHER_OBJECT: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
const CONCLUSION: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";

fn sha256_text(path: &Path) -> String {
    sha256_file(path)
}

fn make_manifest(
    path: &Path,
    checked: bool,
    bound: bool,
    include_experiment_id: bool,
    row_experiment_id: Option<&str>,
) {
    let row = J::obj(vec![
        ("operator", J::str("register_permutation")),
        ("index", J::int(0)),
        (
            "experiment_id",
            J::str(row_experiment_id.unwrap_or(EXPERIMENT_ID)),
        ),
        (
            "kernel_status",
            J::str(if checked { "checked" } else { "tactic-failed" }),
        ),
        ("hyp", J::str("0")),
        ("frees", J::str("0")),
        ("axiom_mask", J::str("1,2,3")),
        ("object_sha256", J::str(OBJECT)),
        (
            "verdict_object_sha256",
            J::str(if bound { OBJECT } else { OTHER_OBJECT }),
        ),
    ]);
    let mut doc = J::obj(vec![("variants", J::arr(vec![row]))]);
    if include_experiment_id {
        doc.insert("experiment_id", J::str(EXPERIMENT_ID));
    }
    fs::write(path, doc.dumps_canonical(true)).unwrap();
}

fn make_transcript(
    path: &Path,
    status: &str,
    theorem: &str,
    object_sha: &str,
    answer_sha: Option<&str>,
    include_answer: bool,
    conclusion: Option<&str>,
) {
    let mut parts = vec![
        format!("===VERDICT=== status={status}"),
        format!("theorem={theorem}"),
    ];
    if let Some(conclusion) = conclusion {
        parts.push(format!("conclusion_sha256={conclusion}"));
    }
    parts.push("hyp=0".to_string());
    parts.push("frees=0".to_string());
    parts.push("axiom_mask=1,2,3".to_string());
    parts.push(format!("object_sha256={object_sha}"));
    if include_answer {
        if let Some(answer_sha) = answer_sha {
            parts.push(format!("answer_sha256={answer_sha}"));
        }
    }
    fs::write(path, format!("{}\n", parts.join(" "))).unwrap();
}

fn make_adjudication(path: &Path, answer_sha: Option<&str>) {
    let doc = J::obj(vec![
        ("adjudicator", J::str("tekmerion.adjudicator/1")),
        ("status", J::str("checked")),
        ("theorem", J::str(THEOREM)),
        ("object_sha256", J::str(OBJECT)),
        ("answer_fed_sha256", J::str(answer_sha.unwrap_or(""))),
        ("conclusion_sha256", J::str(CONCLUSION)),
        ("hyp", J::int(0)),
        ("frees", J::int(0)),
        ("axiom_mask", J::arr(vec![J::int(1), J::int(2), J::int(3)])),
    ]);
    fs::write(path, doc.dumps_canonical(true)).unwrap();
}

struct Fixture {
    tmp: TempDir,
    old_cert: PathBuf,
    old_digest: String,
    answer: PathBuf,
    answer_digest: String,
    transcript: PathBuf,
    adjudication: PathBuf,
    manifest: PathBuf,
    out: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Fixture {
        let tmp = TempDir::new(tag);
        let root = tmp.path();
        let old_cert = write_text(
            root,
            "old-certificate.txt",
            "previously admitted certificate\n",
        );
        let old_digest = sha256_text(&old_cert);
        let answer = write_text(root, "answer.txt", "the new certificate\n");
        let answer_digest = sha256_text(&answer);
        let transcript = root.join("verdict.txt");
        make_transcript(
            &transcript,
            "checked",
            THEOREM,
            OBJECT,
            Some(&answer_digest),
            true,
            Some(CONCLUSION),
        );
        let adjudication = root.join("adjudication.json");
        make_adjudication(&adjudication, Some(&answer_digest));
        let manifest = root.join("variants.json");
        make_manifest(&manifest, true, true, true, None);
        let out = root.join("versions.json");
        Fixture {
            tmp,
            old_cert,
            old_digest,
            answer,
            answer_digest,
            transcript,
            adjudication,
            manifest,
            out,
        }
    }

    fn root(&self) -> &Path {
        self.tmp.path()
    }

    fn base(&self) -> Vec<String> {
        vec![
            "--task".into(),
            TASK.into(),
            "--old-digest".into(),
            self.old_digest.clone(),
            "--old-certificate".into(),
            self.old_cert.to_string_lossy().into_owned(),
            "--new-answer".into(),
            self.answer.to_string_lossy().into_owned(),
            "--expected-object".into(),
            OBJECT.into(),
            "--experiment-id".into(),
            EXPERIMENT_ID.into(),
            "--transcript".into(),
            self.transcript.to_string_lossy().into_owned(),
            "--variants".into(),
            self.manifest.to_string_lossy().into_owned(),
            "--out".into(),
            self.out.to_string_lossy().into_owned(),
        ]
    }

    fn run(&self, args: &[String]) -> Run {
        run_bin_in("answer_version", args, &repo_root(), &[])
    }
}

fn with_arg(args: &[String], flag: &str, value: &str) -> Vec<String> {
    let mut out = args.to_vec();
    let idx = out.iter().position(|a| a == flag).unwrap();
    out[idx + 1] = value.to_string();
    out
}

#[test]
fn a_checked_version_with_a_real_triple_is_recorded() {
    let f = Fixture::new("ans-ok");
    let result = f.run(&f.base());
    assert_eq!(result.code, 0, "{}", result.combined());
    let registry = parse_j_file(&f.out);
    let record = &j_arr(&registry, &["versions"])[0];
    assert_eq!(j_str(record, &["supersedes"]), f.old_digest);
    assert_ne!(j_str(record, &["certificate"]), f.old_digest);
    assert_eq!(j_str(record, &["certificate"]), f.answer_digest);
    assert_eq!(j_str(record, &["verdict", "status"]), "checked");
    assert_eq!(j_str(record, &["verdict", "theorem"]), THEOREM);
    assert_eq!(j_str(record, &["verdict", "object_sha256"]), OBJECT);
    assert_eq!(
        j_str(record, &["verdict", "answer_sha256"]),
        f.answer_digest
    );
    assert_eq!(j_str(record, &["experiment_id"]), EXPERIMENT_ID);
    assert_eq!(j_i64(record, &["variants_checked"]), 1);
    assert_eq!(j_str(record, &["evidence_source"]), "transcript");
    assert!(j_str(record, &["admission"]).contains("does not confer admission"));
}

#[test]
fn a_structured_adjudication_record_is_accepted() {
    let f = Fixture::new("ans-adj");
    let mut args = with_arg(&f.base(), "--transcript", &f.adjudication.to_string_lossy());
    let idx = args.iter().position(|a| a == "--transcript").unwrap();
    args[idx] = "--adjudication-record".to_string();
    let result = f.run(&args);
    assert_eq!(result.code, 0, "{}", result.combined());
    let registry = parse_j_file(&f.out);
    let record = &j_arr(&registry, &["versions"])[0];
    assert_eq!(j_str(record, &["evidence_source"]), "adjudication-record");
    assert_eq!(
        j_str(record, &["verdict", "answer_sha256"]),
        f.answer_digest
    );
    assert!(!matches!(
        j_path(record, &["adjudication_record_sha256"]),
        J::Null
    ));
}

#[test]
fn a_transcript_without_a_verdict_is_refused() {
    let f = Fixture::new("ans-no-verdict");
    fs::write(&f.transcript, "no verdict here\n").unwrap();
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(
        result.stderr.contains("no ===VERDICT==="),
        "{}",
        result.stderr
    );
}

#[test]
fn a_transcript_without_an_answer_digest_is_refused() {
    let f = Fixture::new("ans-no-answer");
    make_transcript(
        &f.transcript,
        "checked",
        THEOREM,
        OBJECT,
        Some(&f.answer_digest),
        false,
        Some(CONCLUSION),
    );
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(
        result.stderr.contains("no answer digest"),
        "{}",
        result.stderr
    );
    assert!(
        result.stderr.contains("--adjudication-record"),
        "{}",
        result.stderr
    );
}

#[test]
fn a_non_checked_verdict_is_refused() {
    let f = Fixture::new("ans-unchecked");
    make_transcript(
        &f.transcript,
        "unchecked",
        THEOREM,
        OBJECT,
        Some(&f.answer_digest),
        true,
        Some(CONCLUSION),
    );
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("not 'checked'"), "{}", result.stderr);
}

#[test]
fn a_wrong_theorem_is_refused() {
    let f = Fixture::new("ans-theorem");
    make_transcript(
        &f.transcript,
        "checked",
        "SOME_OTHER_THEOREM",
        OBJECT,
        Some(&f.answer_digest),
        true,
        Some(CONCLUSION),
    );
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("does not match task component"));
}

#[test]
fn a_wrong_object_is_refused() {
    let f = Fixture::new("ans-object");
    make_transcript(
        &f.transcript,
        "checked",
        THEOREM,
        OTHER_OBJECT,
        Some(&f.answer_digest),
        true,
        Some(CONCLUSION),
    );
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("does not match --expected-object"));
}

#[test]
fn a_wrong_answer_digest_is_refused() {
    let f = Fixture::new("ans-digest");
    make_transcript(
        &f.transcript,
        "checked",
        THEOREM,
        OBJECT,
        Some(&"f".repeat(64)),
        true,
        Some(CONCLUSION),
    );
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("answer digest does not match"));
}

#[test]
fn a_missing_old_certificate_is_refused() {
    let f = Fixture::new("ans-old-missing");
    let args = with_arg(
        &f.base(),
        "--old-certificate",
        &f.root().join("absent.txt").to_string_lossy(),
    );
    let result = f.run(&args);
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("old certificate is missing"));
}

#[test]
fn an_old_certificate_that_does_not_match_the_digest_is_refused() {
    let f = Fixture::new("ans-old-digest");
    let args = with_arg(&f.base(), "--old-digest", &"a".repeat(64));
    let result = f.run(&args);
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("does not match --old-digest"));
}

#[test]
fn a_manifest_without_a_population_identity_is_refused() {
    let f = Fixture::new("ans-no-pop");
    make_manifest(&f.manifest, true, true, false, None);
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("population identity missing"));
}

#[test]
fn a_variant_from_another_population_is_refused() {
    let f = Fixture::new("ans-pop-mismatch");
    make_manifest(&f.manifest, true, true, true, Some(&"0".repeat(64)));
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("population identity mismatch"));
}

#[test]
fn a_variant_without_a_bound_verdict_is_refused() {
    let f = Fixture::new("ans-not-checked");
    make_manifest(&f.manifest, false, true, true, None);
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("not individually checked"));
}

#[test]
fn a_verdict_bound_to_another_object_is_refused() {
    let f = Fixture::new("ans-not-bound");
    make_manifest(&f.manifest, true, false, true, None);
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("not bound to object"));
}

#[test]
fn a_byte_identical_answer_is_refused() {
    let f = Fixture::new("ans-identical");
    let args = with_arg(&f.base(), "--old-certificate", &f.answer.to_string_lossy());
    let args = with_arg(&args, "--old-digest", &f.answer_digest);
    let result = f.run(&args);
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("nothing to version"));
}

#[test]
fn the_same_version_twice_is_refused() {
    let f = Fixture::new("ans-twice");
    assert_eq!(f.run(&f.base()).code, 0);
    let result = f.run(&f.base());
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("already recorded"));
}

// --- XCII.548 drift validator ---------------------------------------------

fn manifest_path() -> PathBuf {
    repo_root().join("research/experiments/xcii548/variant-manifest.json")
}

#[test]
fn the_checked_manifest_reconciles_with_the_receipt() {
    let doc = parse_j_file(&manifest_path());
    assert_eq!(drift::validate(&doc), Vec::<String>::new());
}

#[test]
fn a_post_drift_checked_row_cannot_be_counted_as_frozen() {
    let mut doc = parse_j_file(&manifest_path());
    let variants = doc.get_mut("variants").unwrap().as_arr_mut().unwrap();
    let victim = variants
        .iter_mut()
        .find(|row| {
            row.get_str("phase") == Some("post-drift")
                && row.get_str("kernel_status") == Some("checked")
        })
        .expect("post-drift checked row");
    victim.insert("phase", J::str("pre-drift"));
    let problems = drift::validate(&doc);
    assert!(!problems.is_empty());
    assert!(
        problems
            .iter()
            .any(|p| p.contains("pre_drift_counts") || p.contains("frozen checked total")),
        "{problems:?}"
    );
}

#[test]
fn declared_pre_counts_cannot_absorb_a_post_drift_row() {
    let mut doc = parse_j_file(&manifest_path());
    doc.get_mut("pre_drift_counts").unwrap().insert(
        "register_permutation",
        J::obj(vec![
            ("total", J::int(1)),
            ("checked", J::int(1)),
            ("failed", J::int(0)),
            ("not_run", J::int(0)),
            ("crashed", J::int(0)),
        ]),
    );
    let problems = drift::validate(&doc);
    assert!(
        problems.iter().any(|p| p.contains("register_permutation")),
        "{problems:?}"
    );
}

#[test]
fn a_row_without_a_phase_is_refused() {
    let mut doc = parse_j_file(&manifest_path());
    let row = &mut doc.get_mut("variants").unwrap().as_arr_mut().unwrap()[0];
    if let J::Obj(members) = row {
        members.retain(|(key, _)| key != "phase");
    }
    let problems = drift::validate(&doc);
    assert!(problems.iter().any(|p| p.contains("phase")), "{problems:?}");
}

#[test]
fn a_non_reconciling_post_count_is_refused() {
    let mut doc = parse_j_file(&manifest_path());
    doc.get_mut("post_drift_counts")
        .unwrap()
        .get_mut("register_permutation")
        .unwrap()
        .insert("not_run", J::int(0));
    let problems = drift::validate(&doc);
    assert!(!problems.is_empty());
}
