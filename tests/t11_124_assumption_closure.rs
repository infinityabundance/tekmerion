//! T11.124.4 tests: generic relevant-assumption closure over linear forms and
//! committed linear-bound fixtures, deterministic reduction, refusal and CLI.
//! Native Rust only; no OCaml/bridge edits.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::arith_derive::LinearForm;
use tekmerion::tools::assumption_closure as ac;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.assumption-closure.v1.json"),
        report,
    )
    .expect("report matches schema");
}

#[test]
fn transitive_closure_retains_chain_and_eliminates_unrelated() {
    let mut goal_vars = BTreeSet::new();
    goal_vars.insert("goal".to_string());
    let mut assumptions = Vec::new();
    let vars = |names: &[&str]| {
        names
            .iter()
            .map(|name| name.to_string())
            .collect::<BTreeSet<String>>()
    };
    assumptions.push(("a1".to_string(), vars(&["goal", "v1"])));
    assumptions.push(("a2".to_string(), vars(&["v1", "v2"])));
    assumptions.push(("a3".to_string(), vars(&["v2", "v3"])));
    assumptions.push(("u1".to_string(), vars(&["x", "y"])));
    assumptions.push(("u2".to_string(), vars(&["y", "z"])));
    let result = ac::relevant_closure(&goal_vars, &assumptions).expect("closure");
    assert_eq!(
        result.retained,
        vec!["a1".to_string(), "a2".to_string(), "a3".to_string()]
    );
    assert_eq!(result.eliminated, vec!["u1".to_string(), "u2".to_string()]);
    assert_eq!(result.active_vars, vec!["goal", "v1", "v2", "v3"]);
    assert_eq!(result.initial_assumptions, 5);
    assert_eq!(result.retained_assumptions, 3);
    assert_eq!(result.eliminated_assumptions, 2);
    assert_eq!(result.reduction_ppm, 400_000);

    // Duplicate assumption ids are refused fail-closed.
    let duplicate = vec![
        ("a".to_string(), vars(&["goal"])),
        ("a".to_string(), vars(&["other"])),
    ];
    let error = ac::relevant_closure(&goal_vars, &duplicate).unwrap_err();
    assert_eq!(error.code, "duplicate-assumption-id");
}

#[test]
fn linear_form_adapter_uses_nonzero_atoms_and_handles_constants() {
    let goal =
        LinearForm::zero().with_atom("x", tekmerion::tools::arith_derive::Fraction::from_i64(1));
    let a1 = LinearForm::zero()
        .with_atom("x", tekmerion::tools::arith_derive::Fraction::from_i64(1))
        .with_atom("y", tekmerion::tools::arith_derive::Fraction::from_i64(2));
    let a2 = LinearForm::zero().with_atom("y", tekmerion::tools::arith_derive::Fraction::one());
    let unrelated =
        LinearForm::zero().with_atom("z", tekmerion::tools::arith_derive::Fraction::one());
    let constant_only =
        LinearForm::zero().with_constant(tekmerion::tools::arith_derive::Fraction::one());
    let result = ac::relevant_assumption_closure_linear(
        &goal,
        &[
            ("a1".to_string(), a1),
            ("unrelated".to_string(), unrelated),
            ("a2".to_string(), a2),
            ("constant".to_string(), constant_only),
        ],
    )
    .expect("linear closure");
    assert_eq!(result.retained, vec!["a1".to_string(), "a2".to_string()]);
    assert_eq!(
        result.eliminated,
        vec!["unrelated".to_string(), "constant".to_string()]
    );
    assert_eq!(result.reduction_ppm, 500_000);
}

#[test]
fn committed_fixture_report_and_synthetic_46_assumption_stress_are_measured() {
    let report = ac::build_report(&repo_root()).expect("report");
    validate_report(&report);
    assert_eq!(
        report
            .get("totals")
            .and_then(|t| t.get_u64("cases_measured")),
        Some(11)
    );
    assert_eq!(
        report
            .get("totals")
            .and_then(|t| t.get_u64("cases_without_system_skipped")),
        Some(0)
    );
    let fixtures = report.get_array("fixtures").expect("fixtures");
    assert_eq!(fixtures.len(), 11);
    for fixture in fixtures {
        let closure = fixture.get("closure").expect("closure");
        let initial = closure.get_u64("initial_assumptions").unwrap();
        let retained = closure.get_u64("retained_assumptions").unwrap();
        let eliminated = closure.get_u64("eliminated_assumptions").unwrap();
        assert_eq!(initial, retained + eliminated);
        assert!(retained <= initial);
        assert!(closure.get_bool("retained").is_none());
    }
    let stress = report.get("synthetic_stage0_stress").expect("stress");
    assert_eq!(stress.get_u64("initial_assumptions"), Some(46));
    assert_eq!(stress.get_u64("retained_assumptions"), Some(6));
    assert_eq!(stress.get_u64("eliminated_assumptions"), Some(40));
    assert_eq!(stress.get_u64("reduction_ppm"), Some(869_565));
    assert!(report
        .get_str("production_blocker")
        .unwrap_or("")
        .contains("T11.135.1"));
    let first = json::encode(&report);
    let second = json::encode(&ac::build_report(&repo_root()).expect("again"));
    assert_eq!(first, second);
}

#[test]
fn malformed_system_missing_input_and_cli_fail_closed() {
    let error = ac::parse_linear_bound_system("not a system").unwrap_err();
    assert_eq!(error.code, "malformed-system");
    let error = ac::parse_linear_bound_system(
        "tekmerion-linear-bound-system/v1\nclaim=linear-inequality-system\nvars=x\nequalities=1\nequality=e0 x=1/1 <= 0/1\ninequalities=0\ntarget x=1/1 <= 0/1\n",
    )
    .unwrap_err();
    assert_eq!(error.code, "malformed-system");

    let temp = std::env::temp_dir().join(format!(
        "tekmerion-t11-124-ac-missing-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).unwrap();
    let error = ac::build_report(&temp).unwrap_err();
    assert_eq!(error.code, "missing-input");

    let bin = env!("CARGO_BIN_EXE_assumption_closure");
    let ok = Command::new(bin)
        .args(["--root", repo_root().to_str().unwrap(), "--json"])
        .output()
        .expect("run");
    assert!(ok.status.success());
    let parsed = json::parse(&ok.stdout).expect("parse");
    validate_report(&parsed);
    let missing = Command::new(bin)
        .args(["--root", temp.to_str().unwrap(), "--json"])
        .output()
        .expect("run missing");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("assumption_closure: REFUSED"));
    let _ = fs::remove_dir_all(&temp);
}
