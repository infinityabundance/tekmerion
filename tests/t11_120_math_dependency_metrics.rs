//! T11.120.12 tests: mathematical dependency-compression metrics.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::math_dependency_metrics as metrics;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11120-metrics-{label}-{}-{serial}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn copy_file(root: &Path, rel: &str) {
    let dest = root.join(rel);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::copy(root_of_repo().join(rel), &dest).unwrap();
}

fn root_of_repo() -> PathBuf {
    repo_root()
}

fn copy_dir(root: &Path, rel: &str) {
    let src = repo_root().join(rel);
    let dst = root.join(rel);
    fs::create_dir_all(&dst).unwrap();
    for entry in fs::read_dir(&src).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            let child_rel = format!("{rel}/{}", entry.file_name().to_string_lossy());
            copy_dir(root, &child_rel);
        } else if path.is_file() {
            fs::copy(&path, dst.join(entry.file_name())).unwrap();
        }
    }
}

fn build_fixture_root(dest: &Path) {
    for rel in metrics::REQUIRED_INPUTS {
        copy_file(dest, rel);
    }
    copy_dir(dest, metrics::CONSTRUCTION_RECORDS_REL);
    for corpus in ["cmul", "cmul-real", "mod", "mont", "tomont", "tomont-real"] {
        let rel = format!("research/dev-corpus/{corpus}/construction-records");
        if repo_root().join(&rel).is_dir() {
            copy_dir(dest, &rel);
        }
    }
}

#[test]
fn derived_metrics_have_honest_denominators_and_committed_report_matches() {
    let root = repo_root();
    let report = metrics::build_report(&root).unwrap();
    let again = metrics::build_report(&root).unwrap();
    assert_eq!(metrics::render_json(&report), metrics::render_json(&again));
    assert_eq!(
        metrics::render_markdown(&report),
        metrics::render_markdown(&again)
    );

    let metrics_doc = report.get("metrics").unwrap();
    assert_eq!(metrics_doc.get_str("L_math"), Some("3.444444"));
    let l_inputs = metrics_doc.get("L_math_inputs").unwrap();
    assert_eq!(l_inputs.get_i64("N_supported_obligations"), Some(279));
    assert_eq!(
        l_inputs.get_i64("N_specialised_construction_rules"),
        Some(81)
    );
    assert_eq!(
        l_inputs.get_i64("N_specialised_construction_rules_used"),
        Some(69)
    );
    let primitives = metrics_doc.get("general_certified_primitives").unwrap();
    assert_eq!(primitives.get_i64("total_count"), Some(26));
    assert_eq!(primitives.get_i64("pass_close_const_str"), Some(14));
    assert_eq!(primitives.get_i64("kernel_lemmas"), Some(8));
    assert_eq!(primitives.get_i64("conservation_lemmas"), Some(4));
    assert_eq!(
        primitives.get_i64("additional_mul_library_lemmas_not_in_denominator"),
        Some(30)
    );
    assert_eq!(
        metrics_doc.get_str("obligations_per_primitive"),
        Some("10.730769")
    );
    let strict = metrics_doc.get("strictly_admissible_coverage").unwrap();
    assert_eq!(strict.get_i64("strict_self_contained_accepted"), Some(246));
    assert_eq!(strict.get_i64("coverage_total"), Some(898));
    assert_eq!(strict.get_str("percent_over_total"), Some("27.394209%"));
    let private_corpus = metrics_doc.get("private_corpus_success").unwrap();
    assert_eq!(private_corpus.get_i64("num"), Some(5));
    assert_eq!(private_corpus.get_i64("den"), Some(5));
    assert_eq!(
        private_corpus.get_i64("outside_private_corpus_success"),
        Some(0)
    );
    assert!(metrics_doc
        .get("unfamiliar_implementation_success")
        .is_none());
    assert!(report
        .get("definitions")
        .unwrap()
        .get("private_corpus_success")
        .is_some());
    assert!(report
        .get("definitions")
        .unwrap()
        .get("unfamiliar_implementation_success")
        .is_none());

    let committed_json = root.join(metrics::DEFAULT_JSON_REL);
    let committed_md = root.join(metrics::DEFAULT_MD_REL);
    assert_eq!(
        fs::read_to_string(&committed_json).unwrap(),
        metrics::render_json(&report)
    );
    assert_eq!(
        fs::read_to_string(&committed_md).unwrap(),
        metrics::render_markdown(&report)
    );

    let check = Command::new(env!("CARGO_BIN_EXE_math_dependency_metrics"))
        .args(["--root", root.to_str().unwrap(), "--check"])
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stdout)
    );
    assert!(String::from_utf8_lossy(&check.stdout).contains("OK"));
}

#[test]
fn missing_renamed_or_inconsistent_inputs_fail_closed() {
    let tmp = TempDir::new("fixture");
    build_fixture_root(&tmp.path);
    let report = metrics::build_report(&tmp.path).unwrap();
    assert_eq!(
        metrics::render_json(&report),
        metrics::render_json(&metrics::build_report(&repo_root()).unwrap())
    );

    // Renamed metric key uses private-corpus wording; no old unfamiliar key.
    let doc_text = metrics::render_json(&metrics::build_report(&repo_root()).unwrap());
    assert!(!doc_text.contains("unfamiliar_implementation_success"));
    assert!(doc_text.contains("private_corpus_success"));

    // Missing input.
    let coverage = tmp.path.join("research/axis-a/coverage.csv");
    let coverage_bak = tmp.path.join("coverage.csv.bak");
    fs::rename(&coverage, &coverage_bak).unwrap();
    let err = metrics::build_report(&tmp.path).unwrap_err();
    assert!(err.contains("missing-input"), "{err}");
    fs::rename(&coverage_bak, &coverage).unwrap();

    // Renamed input (original still absent, new name present).
    let template = tmp.path.join("research/axis-a/template-provenance.json");
    let renamed = tmp
        .path
        .join("research/axis-a/template-provenance-renamed.json");
    fs::rename(&template, &renamed).unwrap();
    let err = metrics::build_report(&tmp.path).unwrap_err();
    assert!(err.contains("missing-input"), "{err}");
    fs::rename(&renamed, &template).unwrap();

    // Inconsistent summary is refused rather than silently blended.
    let summary = tmp.path.join("research/axis-a/coverage-summary.json");
    let text = fs::read_to_string(&summary).unwrap();
    let mutated = text.replace("\"official_accepted\": 279", "\"official_accepted\": 280");
    assert_ne!(text, mutated);
    fs::write(&summary, mutated).unwrap();
    let err = metrics::build_report(&tmp.path).unwrap_err();
    assert!(err.contains("disagrees with coverage.csv"), "{err}");
}
