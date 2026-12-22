//! Ported `tests/test_incremental_dsfb.py` (T11.131.8e).
//!
//! Compiles the committed `tools/incremental_dsfb.rs` and
//! `tools/native_arith_check.rs` with `rustc` once per test process and
//! exercises their CLIs on committed/derived fixtures, synthetic systems and
//! malformed inputs. No Python runtime, no HOL/kernel build, no protected path.

use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use tekmerion::tools::py_json::J;

use crate::support::*;

const DIGEST_PREFIX: &str = "digest=sha256:";

struct Bins {
    _tmp: TempDir,
    tool: PathBuf,
    test_binary: PathBuf,
    native: PathBuf,
}

fn bins() -> &'static Bins {
    static BINS: OnceLock<Bins> = OnceLock::new();
    BINS.get_or_init(|| {
        let tmp = TempDir::new("incremental-dsfb-bins");
        let tool = tmp.path().join("incremental_dsfb");
        let test_binary = tmp.path().join("incremental_dsfb_test");
        let native = tmp.path().join("native_arith_check");
        let source = repo_root().join("tools/incremental_dsfb.rs");
        let native_source = repo_root().join("tools/native_arith_check.rs");
        let compile = compile_rust(&source, &tool, false);
        assert_rustc_ok(&compile, "incremental_dsfb");
        let compile_test = compile_rust(&source, &test_binary, true);
        assert_rustc_ok(&compile_test, "incremental_dsfb --test");
        let compile_native = compile_rust(&native_source, &native, false);
        assert_rustc_ok(&compile_native, "native_arith_check");
        Bins {
            _tmp: tmp,
            tool,
            test_binary,
            native,
        }
    })
}

fn run_tool(args: &[String]) -> Run {
    let mut full = vec![bins().tool.to_string_lossy().into_owned()];
    full.extend(args.iter().cloned());
    run_args(&full, &repo_root(), &[])
}

fn run_json(args: &[String]) -> (Run, J) {
    let result = run_tool(args);
    assert!(
        !result.stdout.trim().is_empty(),
        "empty stdout rc={} stderr={}",
        result.code,
        result.stderr
    );
    let data = parse_j(&result.stdout);
    (result, data)
}

fn run_native(args: &[String]) -> Run {
    let mut full = vec![bins().native.to_string_lossy().into_owned()];
    full.extend(args.iter().cloned());
    run_args(&full, &repo_root(), &[])
}

fn at<'a>(value: &'a J, path: &[&str]) -> &'a J {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .unwrap_or_else(|| panic!("missing path {}", path.join(".")));
    }
    current
}

fn s_at(value: &J, path: &[&str]) -> String {
    at(value, path).as_str().unwrap_or("").to_string()
}

fn i_at(value: &J, path: &[&str]) -> i64 {
    at(value, path).as_i64().unwrap_or(0)
}

fn b_at(value: &J, path: &[&str]) -> bool {
    at(value, path).as_bool().unwrap_or(false)
}

fn a_at<'a>(value: &'a J, path: &[&str]) -> &'a [J] {
    at(value, path).as_arr().unwrap_or(&[])
}

fn ints_at(value: &J, path: &[&str]) -> Vec<i64> {
    a_at(value, path)
        .iter()
        .filter_map(J::as_i64)
        .collect()
}

fn str_at(value: &J, path: &[&str]) -> Vec<String> {
    a_at(value, path)
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

fn dec_add_one(digits: &str) -> String {
    let mut bytes: Vec<u8> = digits.bytes().collect();
    let mut carry = 1u8;
    for byte in bytes.iter_mut().rev() {
        let digit = *byte - b'0' + carry;
        *byte = b'0' + (digit % 10);
        carry = digit / 10;
        if carry == 0 {
            break;
        }
    }
    if carry > 0 {
        bytes.insert(0, b'0' + carry);
    }
    String::from_utf8(bytes).unwrap()
}

fn dec_sub_one(digits: &str) -> String {
    let mut bytes: Vec<u8> = digits.bytes().collect();
    let mut borrow = 1u8;
    for byte in bytes.iter_mut().rev() {
        if *byte >= b'0' + borrow {
            *byte -= borrow;
            borrow = 0;
            break;
        }
        *byte = b'9';
    }
    let text = String::from_utf8(bytes).unwrap();
    let trimmed = text.trim_start_matches('0');
    if trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn increment_integer(value: &str) -> String {
    if let Some(rest) = value.strip_prefix('-') {
        let updated = dec_sub_one(rest);
        if updated == "0" {
            updated
        } else {
            format!("-{updated}")
        }
    } else {
        let digits = value.strip_prefix('+').unwrap_or(value);
        assert!(!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
        dec_add_one(digits)
    }
}

fn write_tmp(tmp: &TempDir, name: &str, text: &str) -> PathBuf {
    let path = tmp.path().join(name);
    fs::write(&path, text).unwrap();
    path
}

fn empty_candidates(tmp: &TempDir, name: &str) -> PathBuf {
    write_tmp(
        tmp,
        name,
        "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=0\n",
    )
}

fn path_string(path: &PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

fn fixtures_dir() -> PathBuf {
    repo_root().join("research/fixtures/incremental-dsfb")
}

#[test]
fn rust_unit_tests_pass() {
    let result = run_args(
        &[bins().test_binary.to_string_lossy().into_owned()],
        &repo_root(),
        &[],
    );
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(
        result
            .stdout
            .contains("test result: ok. 13 passed; 0 failed"),
        "{}",
        result.stdout
    );
}

#[test]
fn committed_fixture_base_solves_and_montmul_cert_byte_identical() {
    let tmp = TempDir::new("inc-base");
    let empty = empty_candidates(&tmp, "empty.candidates");
    let mont_system = repo_root().join("research/fixtures/sparse-linear/montmul_n4.system");
    let mont_cert = tmp.path().join("montmul_incremental.cert");
    let (result, data) = run_json(&[
        "run".into(),
        path_string(&mont_system),
        "--candidates".into(),
        path_string(&empty),
        "--out".into(),
        path_string(&mont_cert),
        "--json".into(),
    ]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(b_at(&data, &["success"]));
    assert!(b_at(&data, &["initial_in_span"]));
    assert!(a_at(&data, &["accepted"]).is_empty());
    assert_eq!(i_at(&data, &["initial_rank"]), 124);
    assert_eq!(i_at(&data, &["initial_nullspace_dim"]), 100);
    assert!(b_at(&data, &["certificate", "verified"]));
    assert_eq!(s_at(&data, &["certificate", "scale"]), "1");
    assert_eq!(i_at(&data, &["certificate", "nonzero_coeffs"]), 116);
    assert_eq!(
        fs::read(&mont_cert).unwrap(),
        fs::read(repo_root().join("research/fixtures/native-arith/montmul_n4.cert")).unwrap()
    );
    let native = run_native(&["verify".into(), path_string(&mont_cert)]);
    assert_eq!(native.code, 0, "{}", native.stderr);
    assert!(native.stdout.contains("VERIFIED"));

    let fold_system = repo_root().join("research/fixtures/sparse-linear/fold4.system");
    let fold_cert = tmp.path().join("fold4_incremental.cert");
    let (fold_result, fold_data) = run_json(&[
        "run".into(),
        path_string(&fold_system),
        "--candidates".into(),
        path_string(&empty),
        "--out".into(),
        path_string(&fold_cert),
        "--json".into(),
    ]);
    assert_eq!(fold_result.code, 0, "{}", fold_result.stderr);
    assert!(b_at(&fold_data, &["initial_in_span"]));
    assert_eq!(s_at(&fold_data, &["certificate", "scale"]), "1");
    assert_eq!(i_at(&fold_data, &["certificate", "nonzero_coeffs"]), 11);
    assert_eq!(i_at(&fold_data, &["certificate", "residual_rows"]), 26);
    let native = run_native(&["verify".into(), path_string(&fold_cert)]);
    assert_eq!(native.code, 0, "{}", native.stderr);
}

#[test]
fn derived_fixtures_obstruction_selection_and_native_verification() {
    let tmp = TempDir::new("inc-derived");
    let scenarios: Vec<(&str, Vec<i64>, Vec<i64>, i64)> = vec![
        ("fold4_missing_terminal", vec![2], vec![0, 1, 3], 3),
        (
            "montmul_n4_missing_net_top",
            vec![1, 7, 8, 6, 5, 2, 4],
            vec![0, 3, 9, 10],
            48,
        ),
        (
            "montmul_n4_missing_net_top12",
            vec![1, 5, 2, 3, 4, 11, 12, 10, 9, 6, 7, 8],
            vec![0, 13, 14],
            101,
        ),
    ];
    for (stem, expected_accepted, decoys, expected_rejected) in scenarios {
        let system = fixtures_dir().join(format!("{stem}.system"));
        let candidates = fixtures_dir().join(format!("{stem}.candidates"));
        let cert = tmp.path().join(format!("{stem}.cert"));
        let (result, data) = run_json(&[
            "run".into(),
            path_string(&system),
            "--candidates".into(),
            path_string(&candidates),
            "--schedule".into(),
            "cost".into(),
            "--out".into(),
            path_string(&cert),
            "--json".into(),
        ]);
        assert_eq!(result.code, 0, "{stem}: {}", result.stderr);
        assert!(b_at(&data, &["success"]), "{stem}");
        assert!(!b_at(&data, &["initial_in_span"]), "{stem}");
        assert!(at(&data, &["refusal"]).is_null(), "{stem}");
        assert_eq!(ints_at(&data, &["accepted"]), expected_accepted, "{stem}");
        assert_eq!(
            i_at(&data, &["rejected_irrelevant"]),
            expected_rejected,
            "{stem}"
        );
        for decoy in &decoys {
            assert!(!expected_accepted.contains(decoy), "{stem}");
        }
        assert!(b_at(&data, &["certificate", "verified"]), "{stem}");
        assert_eq!(
            i_at(&data, &["certificate", "residual_rows"]),
            i_at(&data, &["cols"]),
            "{stem}"
        );
        assert!(i_at(&data, &["witness_checked"]) > 0, "{stem}");
        for step in a_at(&data, &["steps"]) {
            assert!(!at(step, &["selected"]).is_null(), "{stem}");
            assert_ne!(s_at(step, &["selected_dot"]), "0/1", "{stem}");
            for evaluation in a_at(step, &["evaluations"]) {
                if s_at(evaluation, &["outcome"]) == "irrelevant" {
                    assert_eq!(s_at(evaluation, &["dot"]), "0/1", "{stem}");
                }
            }
        }
        let text = fs::read_to_string(&cert).unwrap();
        let payload = &text[..text.rfind(DIGEST_PREFIX).unwrap()];
        assert_eq!(
            tekmerion::tools::sha256::hex(payload.as_bytes()),
            s_at(&data, &["certificate", "digest"]),
            "{stem}"
        );
        let native = run_native(&["verify".into(), path_string(&cert)]);
        assert_eq!(native.code, 0, "{stem}: {}", native.stderr);
        assert!(native.stdout.contains("VERIFIED"), "{stem}");
    }
}

#[test]
fn obstruction_elimination_and_irrelevant_candidate_rejected() {
    let tmp = TempDir::new("inc-small");
    let system = write_tmp(
        &tmp,
        "small.system",
        "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x2\ntarget 0/1 z=1/1\nfact=f0 0/1 x=1/1\n",
    );
    let candidates = write_tmp(
        &tmp,
        "small.candidates",
        "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=3\n\
         candidate=c0 cost=1 0/1 x=1/1\ncandidate=c1 cost=5 0/1 y=1/1\ncandidate=c2 cost=3 0/1 x=1/1 z=-1/1\n",
    );
    let (result, data) = run_json(&[
        "run".into(),
        path_string(&system),
        "--candidates".into(),
        path_string(&candidates),
        "--schedule".into(),
        "cost".into(),
        "--json".into(),
    ]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(ints_at(&data, &["accepted"]), vec![2]);
    assert_eq!(i_at(&data, &["rejected_irrelevant"]), 2);
    assert_eq!(i_at(&a_at(&data, &["steps"])[0], &["selected"]), 2);
    assert_eq!(i_at(&data, &["ops", "row_reductions"]), 2);
    let mut outcomes = Vec::new();
    for evaluation in a_at(&a_at(&data, &["steps"])[0], &["evaluations"]) {
        outcomes.push((
            i_at(evaluation, &["candidate"]),
            s_at(evaluation, &["outcome"]),
        ));
    }
    outcomes.sort_by_key(|(candidate, _)| *candidate);
    assert_eq!(
        outcomes,
        vec![
            (0, "irrelevant".to_string()),
            (1, "irrelevant".to_string()),
            (2, "selected".to_string()),
        ]
    );
    assert!(b_at(&data, &["certificate", "verified"]));
    assert!(i_at(&data, &["witness_checked"]) >= 1);
}

#[test]
fn rank_nullspace_changes_incremental_vs_full_recomputation() {
    let tmp = TempDir::new("inc-replay");
    let system = write_tmp(
        &tmp,
        "replay.system",
        "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x2\ntarget 0/1 z=1/1\nfact=f0 0/1 x=1/1\n",
    );
    let candidates = write_tmp(
        &tmp,
        "replay.candidates",
        "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=5\n\
         candidate=c0 cost=1 0/1 y=1/1\ncandidate=c1 cost=1 0/1 x=1/1\ncandidate=c2 cost=1 0/1\n\
         candidate=c3 cost=1 0/1 y=1/1 z=-1/1\ncandidate=c4 cost=1 0/1 z=1/1\n",
    );
    let (result, data) = run_json(&[
        "replay".into(),
        path_string(&system),
        "--candidates".into(),
        path_string(&candidates),
        "--verify-solved".into(),
        "--json".into(),
    ]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(b_at(&data, &["incremental_equiv_full_all"]));
    assert_eq!(i_at(&data, &["cols"]), 3);
    assert_eq!(i_at(&data, &["initial_rank"]), 1);
    assert_eq!(i_at(&data, &["initial_nullspace_dim"]), 2);
    let mut statuses = Vec::new();
    let mut ranks = Vec::new();
    let mut nulls = Vec::new();
    let mut in_span = Vec::new();
    for step in a_at(&data, &["steps"]) {
        statuses.push(s_at(step, &["status"]));
        ranks.push(i_at(step, &["rank"]));
        nulls.push(i_at(step, &["nullspace_dim"]));
        in_span.push(b_at(step, &["target_in_span"]));
        assert!(b_at(step, &["incremental_equiv_full"]));
        assert_eq!(
            i_at(step, &["full_recompute_ops", "full_recomputes"]),
            1
        );
    }
    assert_eq!(
        statuses,
        vec![
            "independent",
            "dependent",
            "dependent",
            "independent",
            "dependent"
        ]
    );
    assert_eq!(ranks, vec![2, 2, 2, 3, 3]);
    assert_eq!(nulls, vec![1, 1, 1, 0, 0]);
    assert_eq!(in_span, vec![false, false, false, true, true]);
    assert!(b_at(&data, &["target_in_span"]));
    assert!(!at(&data, &["certificate"]).is_null());
    assert!(b_at(&data, &["certificate", "verified"]));
    assert!(at(&data, &["refusal"]).is_null());
}

#[test]
fn replay_base_fixture_certificate_matches_run_digest() {
    let tmp = TempDir::new("inc-replay-base");
    let empty = empty_candidates(&tmp, "empty.candidates");
    let mont_system = repo_root().join("research/fixtures/sparse-linear/montmul_n4.system");
    let (run_result, run_data) = run_json(&[
        "run".into(),
        path_string(&mont_system),
        "--candidates".into(),
        path_string(&empty),
        "--json".into(),
    ]);
    assert_eq!(run_result.code, 0, "{}", run_result.stderr);
    let (replay_result, replay_data) = run_json(&[
        "replay".into(),
        path_string(&mont_system),
        "--candidates".into(),
        path_string(&empty),
        "--verify-solved".into(),
        "--json".into(),
    ]);
    assert_eq!(replay_result.code, 0, "{}", replay_result.stderr);
    assert!(b_at(&replay_data, &["incremental_equiv_full_all"]));
    assert_eq!(
        s_at(&replay_data, &["certificate", "digest"]),
        s_at(&run_data, &["certificate", "digest"])
    );
}

#[test]
fn inconsistent_target_refused_with_witness_and_dependent_row() {
    let tmp = TempDir::new("inc-inconsistent");
    let system = write_tmp(
        &tmp,
        "inconsistent.system",
        "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x2\ntarget 0/1 y=1/1\nfact=f0 0/1 x=1/1\n",
    );
    let candidates = write_tmp(
        &tmp,
        "inconsistent.candidates",
        "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=2\n\
         candidate=c0 cost=1 0/1 x=1/1\ncandidate=c1 cost=1 0/1\n",
    );
    let (result, data) = run_json(&[
        "run".into(),
        path_string(&system),
        "--candidates".into(),
        path_string(&candidates),
        "--json".into(),
    ]);
    assert_eq!(result.code, 1);
    assert!(!b_at(&data, &["success"]));
    assert!(at(&data, &["certificate"]).is_null());
    assert_eq!(s_at(&data, &["refusal", "kind"]), "inconsistent");
    assert!(s_at(&data, &["refusal", "message"]).contains("v ="));
    assert!(a_at(&data, &["accepted"]).is_empty());
    assert_eq!(i_at(&data, &["rejected_irrelevant"]), 2);
    assert_eq!(i_at(&data, &["ops", "row_reductions"]), 1);
    assert!(at(&a_at(&data, &["steps"])[0], &["selected"]).is_null());
    assert!(
        result.stderr.contains("REFUSED inconsistent"),
        "{}",
        result.stderr
    );

    let (replay_result, replay_data) = run_json(&[
        "replay".into(),
        path_string(&system),
        "--candidates".into(),
        path_string(&candidates),
        "--json".into(),
    ]);
    assert_eq!(replay_result.code, 0, "{}", replay_result.stderr);
    assert!(!b_at(&replay_data, &["target_in_span"]));
    let statuses: Vec<String> = a_at(&replay_data, &["steps"])
        .iter()
        .map(|step| s_at(step, &["status"]))
        .collect();
    assert_eq!(statuses, vec!["dependent", "dependent"]);
    assert_eq!(i_at(&replay_data, &["final_rank"]), 1);
    assert!(b_at(&replay_data, &["incremental_equiv_full_all"]));
}

#[test]
fn cost_aware_schedule_and_deterministic_output() {
    let tmp = TempDir::new("inc-sched");
    let system = write_tmp(
        &tmp,
        "sched.system",
        "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x2\ntarget 0/1 z=1/1\nfact=f0 0/1 x=1/1\n",
    );
    let candidates = write_tmp(
        &tmp,
        "sched.candidates",
        "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=2\n\
         candidate=c0 cost=10 0/1 x=1/1 z=-1/1\ncandidate=c1 cost=2 0/1 y=1/1 z=-1/1\n",
    );
    let (a_result, a) = run_json(&[
        "run".into(),
        path_string(&system),
        "--candidates".into(),
        path_string(&candidates),
        "--schedule".into(),
        "cost".into(),
        "--json".into(),
    ]);
    let (b_result, b) = run_json(&[
        "run".into(),
        path_string(&system),
        "--candidates".into(),
        path_string(&candidates),
        "--schedule".into(),
        "cost".into(),
        "--json".into(),
    ]);
    assert_eq!(a_result.code, 0, "{}", a_result.stderr);
    assert_eq!(b_result.code, 0, "{}", b_result.stderr);
    assert_eq!(a_result.stdout, b_result.stdout);
    assert_eq!(ints_at(&a, &["accepted"]), vec![1, 0]);
    assert!(b_at(&a, &["certificate", "verified"]));
    assert!(a_at(&a, &["steps"]).len() > 1);

    let (input_result, input_data) = run_json(&[
        "run".into(),
        path_string(&system),
        "--candidates".into(),
        path_string(&candidates),
        "--schedule".into(),
        "input".into(),
        "--json".into(),
    ]);
    assert_eq!(input_result.code, 0, "{}", input_result.stderr);
    assert_eq!(ints_at(&input_data, &["accepted"]), vec![0]);
    assert!(b_at(&input_data, &["certificate", "verified"]));
    assert!(
        i_at(&input_data, &["ops", "row_reductions"])
            < i_at(&a, &["ops", "row_reductions"])
    );
    for schedule in ["input", "cost", "effect", "ratio"] {
        let (result, data) = run_json(&[
            "run".into(),
            path_string(&system),
            "--candidates".into(),
            path_string(&candidates),
            "--schedule".into(),
            schedule.to_string(),
            "--json".into(),
        ]);
        assert_eq!(result.code, 0, "{schedule}: {}", result.stderr);
        assert!(b_at(&data, &["certificate", "verified"]), "{schedule}");
    }
}

#[test]
fn tampered_certificate_is_rejected_by_independent_verifier() {
    let tmp = TempDir::new("inc-tamper");
    let empty = empty_candidates(&tmp, "empty.candidates");
    let fold_system = repo_root().join("research/fixtures/sparse-linear/fold4.system");
    let cert = tmp.path().join("fold_native.cert");
    let (result, data) = run_json(&[
        "run".into(),
        path_string(&fold_system),
        "--candidates".into(),
        path_string(&empty),
        "--out".into(),
        path_string(&cert),
        "--json".into(),
    ]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(b_at(&data, &["certificate", "verified"]));
    let good = fs::read_to_string(&cert).unwrap();
    let mut lines: Vec<String> = good.lines().map(str::to_string).collect();
    let mut changed = false;
    for line in lines.iter_mut() {
        if let Some(value) = line.strip_prefix("coeff=f10 ") {
            // Python int() is arbitrary precision; the fold4 coefficient is a
            // very large integer, so increment the decimal representation.
            *line = format!("coeff=f10 {}", increment_integer(value));
            changed = true;
        }
    }
    assert!(changed, "coeff=f10 line found");
    let tampered_payload = format!("{}\n", lines[..lines.len() - 1].join("\n"));
    let digest = tekmerion::tools::sha256::hex(tampered_payload.as_bytes());
    let tampered = format!("{tampered_payload}{DIGEST_PREFIX}{digest}\n");
    let tampered_path = write_tmp(&tmp, "tampered.cert", &tampered);
    let native = run_native(&["verify".into(), path_string(&tampered_path)]);
    assert_ne!(native.code, 0);
    assert!(native.stderr.contains("REFUSED"), "{}", native.stderr);
}

#[test]
fn adversarial_malformed_inputs_are_refused() {
    let tmp = TempDir::new("inc-bad");
    let good_system = "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x2\ntarget 0/1 y=1/1\nfact=f0 0/1 x=1/1\n";
    let good_candidates = "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=1\ncandidate=c0 cost=1 0/1 y=1/1\n";
    let good_system_path = write_tmp(&tmp, "good.system", good_system);
    let good_candidates_path = write_tmp(&tmp, "good.candidates", good_candidates);

    let bad_systems: Vec<(&str, String)> = vec![
        ("crlf", good_system.replace('\n', "\r\n")),
        ("missing_newline", good_system.trim_end_matches('\n').to_string()),
        (
            "bad_header",
            good_system.replace("tekmerion-sparse-system/v1", "tekmerion-sparse-system/v2"),
        ),
        (
            "bad_claim",
            good_system.replace("claim=A-transpose-lambda-e", "claim=other"),
        ),
        ("wrong_dims", good_system.replace("dims=1x2", "dims=1x3")),
        ("blank_line", good_system.replace("\ntarget", "\n\ntarget")),
        ("bad_fact_id", good_system.replace("fact=f0", "fact=f1")),
        ("bad_rational", good_system.replace("x=1/1", "x=1/0")),
        (
            "noncanonical_plus",
            good_system.replace("x=1/1", "x=+1/1"),
        ),
        (
            "unsorted_atoms",
            "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x2\ntarget 0/1 y=1/1\nfact=f0 0/1 y=1/1 x=1/1\n".to_string(),
        ),
        (
            "zero_coefficient_token",
            good_system.replace("x=1/1", "x=0/1"),
        ),
        ("negative_zero", good_system.replace("0/1", "-0/1")),
        (
            "tab_whitespace",
            good_system.replace("target 0/1", "target\t0/1"),
        ),
    ];
    let bad_candidates: Vec<(&str, String)> = vec![
        ("crlf", good_candidates.replace('\n', "\r\n")),
        (
            "missing_newline",
            good_candidates.trim_end_matches('\n').to_string(),
        ),
        (
            "bad_header",
            good_candidates.replace(
                "tekmerion-incremental-candidates/v1",
                "tekmerion-incremental-candidates/v2",
            ),
        ),
        (
            "bad_claim",
            good_candidates.replace("claim=obstruction-directed-relationships", "claim=other"),
        ),
        (
            "count_mismatch",
            good_candidates.replace("count=1", "count=2"),
        ),
        ("zero_cost", good_candidates.replace("cost=1", "cost=0")),
        (
            "leading_zero_cost",
            good_candidates.replace("cost=1", "cost=01"),
        ),
        ("negative_cost", good_candidates.replace("cost=1", "cost=-1")),
        (
            "bad_candidate_id",
            good_candidates.replace("candidate=c0", "candidate=c1"),
        ),
        (
            "unsorted_atoms",
            "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=1\ncandidate=c0 cost=1 0/1 z=1/1 x=1/1\n".to_string(),
        ),
        (
            "duplicate_atom",
            good_candidates.replace("y=1/1", "y=1/1 y=1/1"),
        ),
        (
            "bad_denominator",
            good_candidates.replace("y=1/1", "y=1/0"),
        ),
        (
            "zero_coefficient_token",
            good_candidates.replace("y=1/1", "y=0/1"),
        ),
        (
            "missing_form",
            "tekmerion-incremental-candidates/v1\nclaim=obstruction-directed-relationships\ncount=1\ncandidate=c0 cost=1\n".to_string(),
        ),
        (
            "double_space",
            good_candidates.replace("cost=1 0/1", "cost=1  0/1"),
        ),
    ];
    for (name, text) in bad_systems {
        let path = write_tmp(&tmp, &format!("bad_system_{name}.system"), &text);
        let result = run_tool(&[
            "run".into(),
            path_string(&path),
            "--candidates".into(),
            path_string(&good_candidates_path),
            "--json".into(),
        ]);
        assert_ne!(result.code, 0, "bad system {name}");
        assert!(result.stderr.contains("REFUSED"), "bad system {name}: {}", result.stderr);
    }
    for (name, text) in bad_candidates {
        let path = write_tmp(&tmp, &format!("bad_candidates_{name}.candidates"), &text);
        let result = run_tool(&[
            "run".into(),
            path_string(&good_system_path),
            "--candidates".into(),
            path_string(&path),
            "--json".into(),
        ]);
        assert_ne!(result.code, 0, "bad candidates {name}");
        assert!(
            result.stderr.contains("REFUSED"),
            "bad candidates {name}: {}",
            result.stderr
        );
    }
    let missing = run_tool(&[
        "run".into(),
        path_string(&tmp.path().join("does_not_exist.system")),
        "--candidates".into(),
        path_string(&good_candidates_path),
        "--json".into(),
    ]);
    assert_ne!(missing.code, 0);
    assert!(missing.stderr.contains("REFUSED"));
    let unknown = run_tool(&[
        "run".into(),
        path_string(&good_system_path),
        "--candidates".into(),
        path_string(&good_candidates_path),
        "--schedule".into(),
        "nope".into(),
    ]);
    assert_ne!(unknown.code, 0);
    assert!(unknown.stderr.contains("REFUSED"));
    let no_candidates = run_tool(&["run".into(), path_string(&good_system_path)]);
    assert_ne!(no_candidates.code, 0);
}

#[test]
fn bench_subcommand_reports_fewer_incremental_operations() {
    for stem in ["fold4_missing_terminal", "montmul_n4_missing_net_top12"] {
        let system = fixtures_dir().join(format!("{stem}.system"));
        let candidates = fixtures_dir().join(format!("{stem}.candidates"));
        let (result, data) = run_json(&[
            "bench".into(),
            path_string(&system),
            "--candidates".into(),
            path_string(&candidates),
            "--schedule".into(),
            "cost".into(),
            "--iterations".into(),
            "3".into(),
            "--warmup".into(),
            "1".into(),
            "--json".into(),
        ]);
        assert_eq!(result.code, 0, "{stem}: {}", result.stderr);
        assert!(b_at(&data, &["certificate_success"]), "{stem}");
        assert!(b_at(&data, &["certificate_digests_equal"]), "{stem}");
        assert_eq!(
            ints_at(&data, &["accepted_incremental"]),
            ints_at(&data, &["accepted_full_recompute"]),
            "{stem}"
        );
        let inc_total = i_at(&data, &["incremental", "ops", "total_terms"]);
        let full_total = i_at(&data, &["full_recompute", "ops", "total_terms"]);
        assert!(inc_total < full_total, "{stem}");
        assert!(
            i_at(&data, &["incremental", "ops", "row_reductions"])
                < i_at(&data, &["full_recompute", "ops", "row_reductions"]),
            "{stem}"
        );
        assert!(
            at(&data, &["ops_reduction_factor"])
                .as_f64()
                .unwrap_or(0.0)
                > 1.0,
            "{stem}"
        );
        for mode in ["incremental", "full_recompute"] {
            for key in ["min", "median", "mean", "p95", "max"] {
                let value = at(&data, &[mode, "ms", key])
                    .as_f64()
                    .unwrap_or_else(|| panic!("{stem} {mode} {key}"));
                assert!(value >= 0.0, "{stem} {mode} {key}");
            }
        }
        assert!(
            at(&data, &["incremental", "ms", "median"])
                .as_f64()
                .unwrap_or(0.0)
                > 0.0,
            "{stem}"
        );
        assert!(
            at(&data, &["process_peak_rss_kb"]).as_f64().unwrap_or(0.0) > 0.0,
            "{stem}"
        );
    }
}

#[test]
fn task_local_no_cross_task_state_between_runs() {
    let tmp = TempDir::new("inc-tasklocal");
    let empty = empty_candidates(&tmp, "empty.candidates");
    let fold_system = repo_root().join("research/fixtures/sparse-linear/fold4.system");
    let mont_system = repo_root().join("research/fixtures/sparse-linear/montmul_n4.system");
    let first = run_tool(&[
        "run".into(),
        path_string(&fold_system),
        "--candidates".into(),
        path_string(&empty),
        "--json".into(),
    ]);
    let second = run_tool(&[
        "run".into(),
        path_string(&mont_system),
        "--candidates".into(),
        path_string(&empty),
        "--json".into(),
    ]);
    let third = run_tool(&[
        "run".into(),
        path_string(&fold_system),
        "--candidates".into(),
        path_string(&empty),
        "--json".into(),
    ]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    assert_eq!(second.code, 0, "{}", second.stderr);
    assert_eq!(third.code, 0, "{}", third.stderr);
    assert_eq!(first.stdout, third.stdout);
}
