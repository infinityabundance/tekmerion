//! T11.127.1 / T11.137.6 offline branch-dump elimination tests.
//!
//! Native `branch_elim` only; no Python, no network, no verdict path. These
//! tests pin the exact committed-dump elimination results and the root
//! case-condition control (`--no-joint-pin-forcing`).

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};

const BRANCH33: &str = "research/receipts/t11_135_1-measurements/branch33_dump.txt";
const REFUSAL: &str = "research/receipts/t11_137_2_measurements/fwd_refusal_dump.txt";
const ROOT: &str = "tests/fixtures/t11_137_2/root_dump.txt";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str]) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_branch_elim"))
        .current_dir(repo_root())
        .args(args)
        .output()
        .expect("run branch_elim");
    Output {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes())
        .unwrap_or_else(|error| panic!("expected JSON: {error}\n{text}"))
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn str_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn names(value: &Json, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get_str("name").map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn assert_certificate_verified(closure: &Json, rows: u64, coefficients: u64) {
    assert_eq!(bool_field(closure, "closed"), Some(true));
    assert_eq!(
        str_field(closure, "status"),
        Some("closed_by_exact_modular_row_combination")
    );
    assert_eq!(u64_field(closure, "rows"), Some(rows));
    assert_eq!(
        bool_field(closure, "exact_recomputation_identity"),
        Some(true)
    );
    assert_eq!(
        bool_field(closure, "all_coefficients_and_constant_divisible"),
        Some(true)
    );
    let verification = closure
        .get("certificate_verification")
        .expect("certificate verification");
    assert_eq!(bool_field(verification, "all_ok"), Some(true));
    assert_eq!(u64_field(verification, "rows_checked"), Some(rows));
    assert_eq!(
        u64_field(verification, "coefficients_checked"),
        Some(coefficients)
    );
    for key in [
        "multipliers_are_integers",
        "recomputed_combination_identity",
        "residual_minus_combination_divisible_by_modulus",
        "constant_divisible_by_modulus",
        "row_indices_valid",
        "rows_valid",
    ] {
        assert_eq!(bool_field(verification, key), Some(true), "{key}");
    }
}

#[test]
fn branch33_joint_elimination_drops_all_bad_binaries_and_closes_mod_p() {
    let out = run(&["--mode", "joint", BRANCH33]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(
        str_field(&doc, "schema"),
        Some("tekmerion.branch-elimination-experiment/1")
    );
    assert_eq!(str_field(&doc, "mode"), Some("joint_binary"));

    let initial = doc.get("initial_residual").expect("initial residual");
    assert_eq!(u64_field(initial, "atom_count"), Some(20));
    let final_residual = doc.get("final_residual").expect("final residual");
    assert_eq!(
        names(final_residual, "bad_binary_atoms"),
        Vec::<String>::new()
    );
    assert_eq!(
        names(final_residual, "bad_atoms"),
        vec!["&synthetic quo_32(sum_s157)".to_string()]
    );

    let rounds = doc
        .get("joint_elimination_rounds")
        .and_then(Json::as_array)
        .expect("joint rounds");
    assert_eq!(rounds.len(), 2);
    assert_eq!(str_field(&rounds[0], "status"), Some("added_rows"));
    assert_eq!(u64_field(&rounds[0], "residual_binary_bad_count"), Some(5));
    assert_eq!(u64_field(&rounds[0], "residual_bad_count"), Some(9));
    assert_eq!(u64_field(&rounds[0], "target_column_count"), Some(15));
    assert_eq!(u64_field(&rounds[0], "rows_added_this_round"), Some(6));
    let la = rounds[0].get("linear_algebra").expect("linear algebra");
    assert_eq!(u64_field(la, "relevant_rows"), Some(46));
    assert_eq!(u64_field(la, "columns"), Some(15));
    assert_eq!(u64_field(la, "rank"), Some(15));
    assert_eq!(u64_field(la, "left_nullity"), Some(31));
    assert_eq!(
        str_field(&rounds[1], "status"),
        Some("fixed_point_no_new_rows")
    );
    assert_eq!(u64_field(&rounds[1], "residual_bad_count"), Some(2));
    assert_eq!(u64_field(&rounds[1], "residual_binary_bad_count"), Some(1));

    let summary = doc.get("rows_summary").expect("rows summary");
    assert_eq!(u64_field(summary, "initial_dump_rows"), Some(268));
    assert_eq!(u64_field(summary, "derived_rows_added"), Some(24));
    assert_eq!(u64_field(summary, "elimination_rows_added"), Some(6));
    assert_eq!(u64_field(summary, "final_rows"), Some(299));
    let forced = summary
        .get("forced_rows")
        .and_then(Json::as_array)
        .expect("forced rows");
    assert_eq!(forced.len(), 1);
    assert_eq!(
        forced[0].get("atom").and_then(|atom| atom.get_str("name")),
        Some("&synthetic rem_32(sum_s157)")
    );
    assert_eq!(str_field(&forced[0], "forced_value"), Some("0"));

    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_certificate_verified(closure, 299, 24);
    assert_eq!(u64_field(closure, "basis_dimension"), Some(231));
    assert_eq!(u64_field(closure, "multiplier_count"), Some(20));
    assert_eq!(u64_field(closure, "multipliers_emitted"), Some(20));
    assert_eq!(u64_field(closure, "new_residual_bad_count"), Some(0));
    assert_eq!(u64_field(closure, "new_residual_binary_bad_count"), Some(0));

    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "met"), Some(true));
    assert_eq!(
        bool_field(criterion, "modular_closure_direct_met"),
        Some(true)
    );
}

#[test]
fn saved_refusal_dump_joint_elimination_reports_22_verified_multipliers() {
    let out = run(&["--mode", "joint", REFUSAL]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_certificate_verified(closure, 322, 32);
    assert_eq!(u64_field(closure, "basis_dimension"), Some(244));
    assert_eq!(u64_field(closure, "multiplier_count"), Some(22));
    assert_eq!(u64_field(closure, "new_residual_bad_count"), Some(0));
    assert_eq!(u64_field(closure, "new_residual_binary_bad_count"), Some(0));
    let summary = doc.get("rows_summary").expect("rows summary");
    assert_eq!(u64_field(summary, "initial_dump_rows"), Some(292));
    assert_eq!(u64_field(summary, "derived_rows_added"), Some(24));
    assert_eq!(u64_field(summary, "elimination_rows_added"), Some(4));
    assert_eq!(u64_field(summary, "final_rows"), Some(322));
    assert_eq!(
        bool_field(doc.get("criterion").expect("criterion"), "met"),
        Some(true)
    );
}

#[test]
fn root_dump_without_pin_forcing_is_not_a_root_certificate() {
    // Default joint diagnostic pins carry_s48=0 under the dumped case
    // assumption and closes with 3 multipliers.
    let pinned_out = run(&["--mode", "joint", ROOT]);
    assert_eq!(pinned_out.code, 0, "stderr: {}", pinned_out.stderr);
    let pinned = parse_json(&pinned_out.stdout);
    let pinned_closure = pinned
        .get("modular_closure_direct")
        .expect("modular closure");
    assert_eq!(bool_field(pinned_closure, "closed"), Some(true));
    assert_eq!(u64_field(pinned_closure, "rows"), Some(290));
    assert_eq!(u64_field(pinned_closure, "multiplier_count"), Some(3));

    // Removing the pin-forcing path leaves the dumped case assumption
    // unresolved: the root dump alone is not a top-level certificate.
    let out = run(&["--mode", "joint", "--no-joint-pin-forcing", ROOT]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "met"), Some(false));
    assert_eq!(
        bool_field(criterion, "unsplit_zero_bad_binary_atoms"),
        Some(false)
    );
    let blocker = criterion.get("blocker").expect("blocker");
    let mut bad_binary = names(blocker, "unsplit_bad_binary_atoms");
    bad_binary.sort();
    assert_eq!(
        bad_binary,
        vec![
            "&(bitval carry_s48)".to_string(),
            "&synthetic rem_32(sum_s37)".to_string()
        ]
    );
    let mut bad_atoms = names(blocker, "unsplit_bad_atoms");
    bad_atoms.sort();
    assert_eq!(
        bad_atoms,
        vec![
            "&(bitval carry_s48)".to_string(),
            "&synthetic quo_32(sum_s37)".to_string(),
            "&synthetic rem_32(sum_s37)".to_string()
        ]
    );
    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_eq!(bool_field(closure, "closed"), Some(false));
    assert_eq!(
        str_field(closure, "status"),
        Some("not_in_row_span_mod_candidate_modulus")
    );
    assert_eq!(u64_field(closure, "rows"), Some(288));
    assert_eq!(u64_field(closure, "basis_dimension"), Some(227));
    let remainders = closure
        .get("remainder_entries")
        .and_then(Json::as_array)
        .expect("remainder entries");
    assert_eq!(remainders.len(), 14);
    assert_eq!(
        remainders[0].get("name").and_then(Json::as_str),
        Some("&(val sum_s32)")
    );
    let summary = doc.get("rows_summary").expect("rows summary");
    assert!(summary
        .get("forced_rows")
        .and_then(Json::as_array)
        .expect("forced rows")
        .is_empty());
    assert!(doc
        .get("pin_forcing_events")
        .and_then(Json::as_array)
        .expect("pin forcing events")
        .is_empty());
}
