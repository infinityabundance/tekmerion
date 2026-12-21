//! Ported `test_arith_boundary` (T11.131.8b).
//!
//! Exercises the native `arith_boundary` library and CLI on bounded synthetic
//! trees plus the repository check. No Python runtime.

use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::arith_boundary;

use crate::support::*;

const PROOF_BODY: &str = "let L = prove (`x = x`, REWRITE_TAC[]) in\n";

fn proof_body() -> String {
    PROOF_BODY.repeat(40)
}

fn emit_proof() -> String {
    format!("const PROOF: &str = r#\"{}\"#;\n", proof_body())
}

fn minimal_fixture(root: &Path, emit_text: Option<&str>) {
    write_text(
        root,
        "src/tools/emit.rs",
        emit_text.unwrap_or(&emit_proof()),
    );
    let mut stems = Vec::new();
    for rel in arith_boundary::DEDICATED_MODULES {
        let stem = Path::new(rel)
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("module stem")
            .to_string();
        write_text(root, rel, "pub enum Placeholder { A }\n");
        stems.push(stem);
    }
    stems.sort();
    let mod_lines: Vec<String> = stems.iter().map(|s| format!("mod {s};")).collect();
    write_text(
        root,
        "src/tools/arith_derive/mod.rs",
        &(mod_lines.join("\n") + "\n"),
    );
}

fn baseline_for(root: &Path) -> PathBuf {
    let report = arith_boundary::audit(root);
    let baseline =
        arith_boundary::build_baseline(&report, Some("fixture")).expect("build fixture baseline");
    let path = root.join("tools/arith_boundary_baseline.json");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, format!("{}\n", baseline.dumps_pretty(2, true, true))).unwrap();
    path
}

fn refusal_codes(root: &Path, baseline: &Path) -> Vec<String> {
    let baseline_j = parse_j_file(baseline);
    let (_report, refusals) = arith_boundary::evaluate(root, Some(&baseline_j));
    refusals.into_iter().map(|r| r.code).collect()
}

#[test]
fn test_arith_boundary_clean_fixture_passes_and_json_is_deterministic() {
    let tmp = TempDir::new("arith-clean");
    let root = tmp.path();
    minimal_fixture(root, None);
    let baseline = baseline_for(root);
    let baseline_j = parse_j_file(&baseline);
    let (report, refusals) = arith_boundary::evaluate(root, Some(&baseline_j));
    assert_eq!(
        refusals.iter().map(|r| r.code.as_str()).collect::<Vec<_>>(),
        Vec::<&str>::new()
    );
    assert_eq!(
        report
            .get("emit")
            .and_then(|e| e.get("proof_string_blocks"))
            .and_then(|v| v.as_i64()),
        Some(1)
    );

    let args = vec![
        "--root".to_string(),
        root.to_string_lossy().into_owned(),
        "--baseline".to_string(),
        baseline.to_string_lossy().into_owned(),
        "--json".to_string(),
    ];
    let first = run_bin("arith_boundary", &args);
    let second = run_bin("arith_boundary", &args);
    assert_eq!(first.code, 0, "{}", first.combined());
    assert_eq!(first.code, 0, "{}", second.combined());
    assert_eq!(first.stdout, second.stdout);
    let payload = parse_j(&first.stdout);
    assert_eq!(payload.get("check").and_then(|v| v.as_str()), Some("ok"));

    let mut check_args = args.clone();
    check_args.push("--check".to_string());
    let check = run_bin("arith_boundary", &check_args);
    assert_eq!(check.code, 0, "{}", check.combined());
}

#[test]
fn test_arith_boundary_new_opaque_proof_block_is_refused() {
    let tmp = TempDir::new("arith-new-block");
    let root = tmp.path();
    minimal_fixture(root, None);
    let baseline = baseline_for(root);
    let second = format!(
        "const PROOF2: &str = r#\"{}\"#;\n",
        proof_body().replace("x = x", "y = y")
    );
    write_text(root, "src/tools/emit.rs", &(emit_proof() + &second));
    let codes = refusal_codes(root, &baseline);
    assert!(codes.contains(&"emit-proof-block-count-growth".to_string()));
    assert!(codes.contains(&"emit-new-opaque-proof-block".to_string()));
}

#[test]
fn test_arith_boundary_edited_opaque_proof_block_is_refused() {
    let tmp = TempDir::new("arith-edit-block");
    let root = tmp.path();
    minimal_fixture(root, None);
    let baseline = baseline_for(root);
    let edited = format!(
        "const PROOF: &str = r#\"{}\"#;\n",
        proof_body().replace("x = x", "y = y")
    );
    write_text(root, "src/tools/emit.rs", &edited);
    let codes = refusal_codes(root, &baseline);
    assert!(codes.contains(&"emit-new-opaque-proof-block".to_string()));
}

#[test]
fn test_arith_boundary_macro_rules_and_foreign_proof_include_are_refused() {
    let tmp = TempDir::new("arith-macro-include");
    let root = tmp.path();
    minimal_fixture(root, None);
    let baseline = baseline_for(root);
    write_text(
        root,
        "src/tools/emit.rs",
        &(emit_proof()
            + "macro_rules! new_recipe { () => { \"\" } }\n"
            + "const EXTRA: &str = include_str!(\"proof.ml\");\n"),
    );
    let codes = refusal_codes(root, &baseline);
    assert!(codes.contains(&"emit-macro-rules-growth".to_string()));
    assert!(codes.contains(&"emit-foreign-proof-include".to_string()));
}

#[test]
fn test_arith_boundary_unregistered_and_missing_typed_modules_are_refused() {
    let tmp = TempDir::new("arith-modules");
    let root = tmp.path();
    minimal_fixture(root, None);
    let baseline = baseline_for(root);
    write_text(
        root,
        "src/tools/arith_derive/extra_recipe.rs",
        "pub fn f() {}\n",
    );
    fs::remove_file(root.join("src/tools/arith_derive/carry_graph.rs")).unwrap();
    let codes = refusal_codes(root, &baseline);
    assert!(codes.contains(&"unregistered-arith-module".to_string()));
    assert!(codes.contains(&"missing-typed-module".to_string()));
}

#[test]
fn test_arith_boundary_repository_check_passes() {
    let result = run_bin("arith_boundary", &["--check".to_string()]);
    assert_eq!(result.code, 0, "{}", result.combined());
    assert!(
        result.stdout.contains("arith_boundary: check=ok"),
        "{}",
        result.combined()
    );
}
