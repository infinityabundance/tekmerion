//! T11.137.2: generic tightening of derived quotient/remainder bounds from the
//! source atom's actual bounds (no routine, modulus or atom-name special cases).

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_branch_elim")
}

fn run_joint(text: &str, tag: &str) -> Json {
    let path = std::env::temp_dir().join(format!(
        "tekmerion_t11_137_2_bounds_{tag}_{}.txt",
        std::process::id()
    ));
    fs::write(&path, text).expect("write synthetic dump");
    let output = Command::new(bin())
        .current_dir(repo_root())
        .args(["--mode", "joint"])
        .arg(&path)
        .output()
        .expect("run branch_elim");
    let _ = fs::remove_file(&path);
    assert!(
        output.status.success(),
        "branch_elim failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    json::parse(stdout.trim().as_bytes()).expect("JSON output")
}

fn word_and_dump(x_lo: &str, x_hi: &str) -> String {
    // Two 64-bit word atoms establish the word width generically (the joint
    // derived-row code infers the width from the most common power-of-two
    // upper bound).
    format!(
        "n_atoms=4 n_rows=0 n_bounds=8 bad=0 split=0 forced=0 tag=synthetic\n\
atom 0 &(val x)\n\
atom 1 &(val (word_and (word 4294967295) x))\n\
atom 2 &(val p)\n\
atom 3 &(val q)\n\
bound 0 0 {x_lo}\n\
bound 1 0 {x_hi}\n\
bound 2 1 0\n\
bound 3 1 4294967295\n\
bound 4 2 0\n\
bound 5 2 18446744073709551615\n\
bound 6 3 0\n\
bound 7 3 18446744073709551615\n\
residual c=0 0:2\n"
    )
}

fn entry_bounds(doc: &Json, kind: &str, x_atom: &Json, field: &str) -> (String, String) {
    let entries = doc
        .get("derived_word_rows")
        .and_then(|v| v.get("entries"))
        .and_then(Json::as_array)
        .expect("derived_word_rows.entries");
    for entry in entries {
        if entry.get("kind").and_then(Json::as_str) != Some(kind) {
            continue;
        }
        if entry.get("x_atom") != Some(x_atom) {
            continue;
        }
        let bounds = entry.get(field).expect("bounds field");
        return (
            bounds.get("lo").and_then(Json::as_str).unwrap().to_string(),
            bounds.get("hi").and_then(Json::as_str).unwrap().to_string(),
        );
    }
    panic!("no {kind} entry found for {x_atom:?}");
}

#[test]
fn root_dump_sum_s37_synthetic_bounds_are_tightened() {
    let path = repo_root().join("tests/fixtures/t11_137_2/root_dump.txt");
    let output = Command::new(bin())
        .current_dir(repo_root())
        .args(["--mode", "joint"])
        .arg(&path)
        .output()
        .expect("run branch_elim");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let doc = json::parse(stdout.trim().as_bytes()).expect("JSON output");
    let entries = doc
        .get("derived_word_rows")
        .and_then(|v| v.get("entries"))
        .and_then(Json::as_array)
        .expect("entries");
    let mut found = false;
    for entry in entries {
        let x_name = entry
            .get("x_atom")
            .and_then(|v| v.get("name"))
            .and_then(Json::as_str)
            .unwrap_or("");
        if entry.get("kind").and_then(Json::as_str) != Some("low_half_mask_remainder")
            || !x_name.contains("sum_s37")
        {
            continue;
        }
        found = true;
        let rem = entry.get("remainder_bounds").expect("rem bounds");
        assert_eq!(rem.get("lo").and_then(Json::as_str), Some("0"));
        assert_eq!(rem.get("hi").and_then(Json::as_str), Some("1"));
        let quo = entry.get("quotient_bounds").expect("quo bounds");
        assert_eq!(quo.get("lo").and_then(Json::as_str), Some("0"));
        assert_eq!(quo.get("hi").and_then(Json::as_str), Some("0"));
    }
    assert!(found, "sum_s37 low_half_mask_remainder entry missing");
}

#[test]
fn small_source_bound_tightens_remainder_and_zeroes_quotient() {
    let doc = run_joint(&word_and_dump("0", "5"), "small");
    let x_atom = json::parse(br#"{"atom":0,"name":"&(val x)"}"#).unwrap();
    let (rem_lo, rem_hi) =
        entry_bounds(&doc, "low_half_mask_remainder", &x_atom, "remainder_bounds");
    assert_eq!((rem_lo.as_str(), rem_hi.as_str()), ("0", "5"));
    let (quo_lo, quo_hi) =
        entry_bounds(&doc, "low_half_mask_remainder", &x_atom, "quotient_bounds");
    assert_eq!((quo_lo.as_str(), quo_hi.as_str()), ("0", "0"));
    // The mask atom itself also inherits the source upper bound.
    let entries = doc
        .get("derived_word_rows")
        .and_then(|v| v.get("entries"))
        .and_then(Json::as_array)
        .unwrap();
    let first = &entries[0];
    let mask_atom = first.get("mask_atom").unwrap();
    assert_eq!(
        mask_atom.get("name").and_then(Json::as_str),
        Some("&(val (word_and (word 4294967295) x))")
    );
}

#[test]
fn wide_source_bound_tightens_quotient_to_its_floor_and_keeps_full_remainder() {
    let doc = run_joint(&word_and_dump("0", "1099511627775"), "wide");
    let x_atom = json::parse(br#"{"atom":0,"name":"&(val x)"}"#).unwrap();
    let (rem_lo, rem_hi) =
        entry_bounds(&doc, "low_half_mask_remainder", &x_atom, "remainder_bounds");
    // 2^40 - 1 spans the full 32-bit remainder range.
    assert_eq!((rem_lo.as_str(), rem_hi.as_str()), ("0", "4294967295"));
    let (quo_lo, quo_hi) =
        entry_bounds(&doc, "low_half_mask_remainder", &x_atom, "quotient_bounds");
    assert_eq!((quo_lo.as_str(), quo_hi.as_str()), ("0", "255"));
}

#[test]
fn singleton_source_bound_tightens_remainder_and_quotient_exactly() {
    let doc = run_joint(&word_and_dump("7", "7"), "singleton");
    let x_atom = json::parse(br#"{"atom":0,"name":"&(val x)"}"#).unwrap();
    let (rem_lo, rem_hi) =
        entry_bounds(&doc, "low_half_mask_remainder", &x_atom, "remainder_bounds");
    assert_eq!((rem_lo.as_str(), rem_hi.as_str()), ("7", "7"));
    let (quo_lo, quo_hi) =
        entry_bounds(&doc, "low_half_mask_remainder", &x_atom, "quotient_bounds");
    assert_eq!((quo_lo.as_str(), quo_hi.as_str()), ("0", "0"));
}
