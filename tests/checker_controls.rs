//! T11.64.11 — known-wrong inputs for the evidence checkers, and inventory rot.
//!
//! Two jobs:
//!
//! * `evidence_admission_refuses_a_substituted_certificate` — the strict
//!   admission in `tools/evidence_dimensions.py --admit-strict` is fed a real
//!   bound observation with its `certificate.sha256` substituted. Admission must
//!   refuse it (`refused 1`, `certificate:sha256-mismatch`) and exit non-zero.
//! * `checkers_inventory_references_exist` — `research/CHECKERS.md` names a test
//!   for each controlled checker. Every `path::test` reference in that table must
//!   still resolve to a `fn` in the named file, so a renamed or deleted control
//!   breaks `cargo test` instead of leaving a stale row.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn combined(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-checker-controls-{}-{tag}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    dir
}

#[test]
fn evidence_admission_refuses_a_substituted_certificate() {
    let root = repo();
    let fixture = root.join(
        "research/axis-a/observations/x86__bignum_add_p256__BIGNUM_ADD_P256_CORRECT/observation.json",
    );
    assert!(
        fixture.is_file(),
        "the bound-observation fixture is missing: {}",
        fixture.display()
    );

    let dir = scratch("substituted-certificate");
    let case = dir.join("case");
    fs::create_dir_all(&case).unwrap();
    let dest = case.join("observation.json");

    // Copy the observation and replace the recorded certificate digest. The
    // actual certificate bytes are unchanged, so strict admission must notice
    // that the recorded digest no longer names them.
    let mutate = "import json,sys\n\
         d=json.load(open(sys.argv[1],encoding='utf-8'))\n\
         d['certificate']['sha256']='0'*64\n\
         json.dump(d,open(sys.argv[2],'w',encoding='utf-8'))\n";
    let wrote = Command::new("python3")
        .arg("-c")
        .arg(mutate)
        .arg(&fixture)
        .arg(&dest)
        .output()
        .unwrap_or_else(|e| panic!("running python3 to mutate the fixture: {e}"));
    assert!(
        wrote.status.success(),
        "mutation helper failed:\n{}",
        combined(&wrote)
    );

    let out = Command::new("python3")
        .arg(root.join("tools/evidence_dimensions.py"))
        .arg("--admit-strict")
        .arg(&dir)
        .current_dir(&root)
        .output()
        .unwrap_or_else(|e| panic!("running evidence_dimensions.py --admit-strict: {e}"));
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "a substituted certificate was admitted:\n{text}"
    );
    assert!(
        text.contains("refused 1"),
        "admission did not report a refusal:\n{text}"
    );
    assert!(
        text.contains("certificate:sha256-mismatch"),
        "admission did not name the substituted certificate:\n{text}"
    );
}

/// Every `path::test` reference in `research/CHECKERS.md` still exists.
#[test]
fn checkers_inventory_references_exist() {
    let root = repo();
    let inventory = root.join("research/CHECKERS.md");
    let text = fs::read_to_string(&inventory)
        .unwrap_or_else(|e| panic!("reading {}: {e}", inventory.display()));

    let mut checked = 0usize;
    for token in
        text.split(|c: char| c.is_whitespace() || matches!(c, '`' | '|' | '(' | ')' | ',' | ';'))
    {
        let Some((file, test)) = token.split_once("::") else {
            continue;
        };
        if !file.ends_with(".rs") || !(file.starts_with("tests/") || file.starts_with("src/")) {
            continue;
        }
        let path = root.join(file);
        assert!(
            path.is_file(),
            "CHECKERS.md cites a missing file: {file} (for {token})"
        );
        let body =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
        assert!(
            body.contains(&format!("fn {test}")),
            "CHECKERS.md cites a missing test: {file}::{test}"
        );
        checked += 1;
    }
    assert!(
        checked >= 15,
        "the inventory should cite at least 15 controls, found {checked}"
    );
}
