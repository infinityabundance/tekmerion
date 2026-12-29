//! T11.137.1 closure regression: offline generic cancellation of the seven
//! residual bad atoms of the committed baseline refusal dump.
//!
//! Native Rust only; no Python, no network.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::sha256;

const FIXTURE_REL: &str = "tests/fixtures/t11_137_1/baseline_7_atom_dump.txt";
const FIXTURE_SHA256: &str = "9182a9daca3a10ca83482ec36fdb3ddcce779673193b89fe2e4216083a03fee1";
const FIXTURE_BYTES: usize = 41940;

const EXPECTED_BAD_ATOMS: [&str; 7] = [
    "&(bitval carry_s48)",
    "&(bitval carry_s47)",
    "&(bitval carry_s35)",
    "&(val a_3)",
    "&(bitval carry_s34)",
    "&(val (word_ushr (word_sub (word 0) sum_s81) 32))",
    "&(val (word_subword (word_sub (word 0) sum_s81) (0,32)))",
];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_branch_elim")
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes())
        .unwrap_or_else(|error| panic!("expected JSON: {error}\n{text}"))
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn str_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

#[test]
fn baseline_fixture_is_byte_identical_to_committed_capture() {
    let path = repo_root().join(FIXTURE_REL);
    let bytes = fs::read(&path).expect("read baseline fixture");
    assert_eq!(bytes.len(), FIXTURE_BYTES, "baseline fixture bytes");
    assert_eq!(sha256::hex(&bytes), FIXTURE_SHA256, "baseline fixture sha");
    let text = String::from_utf8(bytes).expect("utf8");
    let header = text.lines().next().expect("header");
    assert!(header.starts_with("n_atoms="), "header: {header}");
    assert!(header.contains(" bad=7 "), "header bad count: {header}");
}

#[test]
fn seven_atom_baseline_closes_generically_by_conflict_mode() {
    let fixture = repo_root().join(FIXTURE_REL);
    let output = Command::new(bin())
        .current_dir(repo_root())
        .args(["--mode", "conflict"])
        .arg(&fixture)
        .output()
        .expect("run branch_elim");
    assert!(
        output.status.success(),
        "branch_elim failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let doc = parse_json(&stdout);

    assert_eq!(str_field(&doc, "mode"), Some("conflict_generalisation"));

    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "met"), Some(true));
    assert_eq!(bool_field(criterion, "modular_closure_closed"), Some(true));
    assert_eq!(bool_field(criterion, "explanations_verified"), Some(true));
    assert_eq!(
        bool_field(criterion, "certificate_verification_all_ok"),
        Some(true)
    );
    let facts_derived = criterion
        .get("facts_derived")
        .and_then(Json::as_u64)
        .expect("criterion.facts_derived");
    assert!(facts_derived >= 21, "facts_derived={facts_derived}");

    let bad = doc
        .get("initial_bad_atoms")
        .and_then(Json::as_array)
        .expect("initial_bad_atoms");
    let names: Vec<&str> = bad
        .iter()
        .map(|entry| {
            entry
                .get("name")
                .and_then(Json::as_str)
                .expect("initial_bad_atoms[].name")
        })
        .collect();
    assert_eq!(
        names, EXPECTED_BAD_ATOMS,
        "exact initial bad atom set/order"
    );

    let direct = doc
        .get("modular_closure_direct")
        .expect("modular_closure_direct");
    assert_eq!(bool_field(direct, "available"), Some(true));
    assert_eq!(bool_field(direct, "closed"), Some(true));
    assert_eq!(
        bool_field(direct, "exact_recomputation_identity"),
        Some(true)
    );
    assert_eq!(
        bool_field(direct, "all_coefficients_and_constant_divisible"),
        Some(true)
    );
    assert_eq!(
        direct
            .get("new_residual_binary_bad_count")
            .and_then(Json::as_u64),
        Some(0)
    );
    assert_eq!(
        direct.get("new_residual_bad_count").and_then(Json::as_u64),
        Some(0)
    );
    assert_eq!(
        direct
            .get("new_residual_binary_bad_atoms")
            .and_then(Json::as_array)
            .map(|a| a.len()),
        Some(0)
    );
    // The published field is absent or empty; there are no residual bad atoms.
    if let Some(legacy) = direct.get("bad_atoms").and_then(Json::as_array) {
        assert!(
            legacy.is_empty(),
            "unexpected residual bad_atoms: {legacy:?}"
        );
    }

    let cert = direct
        .get("certificate_verification")
        .expect("certificate_verification");
    assert_eq!(bool_field(cert, "all_ok"), Some(true));
    assert_eq!(bool_field(cert, "rows_valid"), Some(true));
    assert_eq!(bool_field(cert, "multipliers_are_integers"), Some(true));
    assert_eq!(
        bool_field(cert, "recomputed_combination_identity"),
        Some(true)
    );
    assert_eq!(
        bool_field(cert, "residual_minus_combination_divisible_by_modulus"),
        Some(true)
    );
    assert_eq!(
        bool_field(cert, "constant_divisible_by_modulus"),
        Some(true)
    );
}

#[test]
fn conflict_mode_output_is_deterministic() {
    let fixture = repo_root().join(FIXTURE_REL);
    let run = || {
        let output = Command::new(bin())
            .current_dir(repo_root())
            .args(["--mode", "conflict"])
            .arg(&fixture)
            .output()
            .expect("run branch_elim");
        assert!(
            output.status.success(),
            "branch_elim failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    assert_eq!(run(), run(), "branch_elim conflict output deterministic");
}
