//! Ported `tests/test_linear_bound_cert.py` (T11.131.8e).
//!
//! Exercises the native `linear_bound_cert` library and CLI plus independent
//! exact rational replay built on `tekmerion::tools::big_math`. No Python
//! runtime, no network, no HOL/kernel or human-proof access.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::big_math::{self, BigInt, BigRat};
use tekmerion::tools::linear_bound_cert as lbc;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sha256;

use crate::support::*;

const DIGEST_PREFIX: &str = "digest=sha256:";
const FIXTURE_REL: &str = "research/fixtures/linear-bounds";
const RESULTS_REL: &str = "research/receipts/xcii756-linear-bound-cert-results.json";
const DSFB_SEMANTICS_REL: &str = "research/fixtures/dsfb-discovery/folded_correction.semantics";

type Form = BTreeMap<String, BigRat>;

fn rat(n: i64, d: i64) -> BigRat {
    BigRat::new(
        big_math::parse_decimal(&n.to_string()).expect("numerator"),
        big_math::parse_decimal(&d.to_string()).expect("denominator"),
    )
}

fn int(value: i64) -> BigRat {
    BigRat::from_i64(value)
}

fn parse_int(text: &str) -> BigInt {
    big_math::parse_decimal(text).unwrap_or_else(|| panic!("bad integer token {text}"))
}

fn parse_rat(token: &str) -> BigRat {
    let (num, den) = token
        .split_once('/')
        .unwrap_or_else(|| panic!("bad rational token {token}"));
    BigRat::new(parse_int(num), parse_int(den))
}

fn parse_form(tokens: &[&str]) -> Form {
    if tokens == ["0/1"] {
        return Form::new();
    }
    let mut out = Form::new();
    for token in tokens {
        let (atom, value) = token
            .split_once('=')
            .unwrap_or_else(|| panic!("bad form token {token}"));
        out.insert(atom.to_string(), parse_rat(value));
    }
    out
}

fn form_dot(form: &Form, values: &Form) -> BigRat {
    let mut total = BigRat::zero();
    for (atom, coeff) in form {
        if let Some(value) = values.get(atom) {
            total = total.add(&coeff.mul(value));
        }
    }
    total
}

fn form_map(pairs: &[(&str, BigRat)]) -> Form {
    pairs
        .iter()
        .map(|(atom, value)| ((*atom).to_string(), value.clone()))
        .collect()
}

struct System {
    vars: Vec<String>,
    equalities: Vec<(Form, BigRat)>,
    inequalities: Vec<(Form, BigRat)>,
    target: (Form, BigRat),
}

fn parse_system(text: &str) -> System {
    let trimmed = text.trim_end_matches('\n');
    let lines: Vec<&str> = trimmed.split('\n').collect();
    assert_eq!(lines[0], "tekmerion-linear-bound-system/v1");
    assert_eq!(lines[1], "claim=linear-inequality-system");
    assert!(lines[2].starts_with("vars="));
    let vars: Vec<String> = lines[2][5..].split(' ').map(str::to_string).collect();
    let mut cursor = 3usize;
    assert!(lines[cursor].starts_with("equalities="));
    let m: usize = lines[cursor]
        .split_once('=')
        .unwrap()
        .1
        .parse()
        .expect("equalities count");
    cursor += 1;
    let mut equalities = Vec::new();
    for _ in 0..m {
        let line = lines[cursor];
        assert!(line.starts_with("equality="));
        let rest = line.split_once(' ').unwrap().1;
        let (left, right) = rest.split_once(" = ").unwrap();
        let lhs: Vec<&str> = left.split(' ').collect();
        equalities.push((parse_form(&lhs), parse_rat(right)));
        cursor += 1;
    }
    assert!(lines[cursor].starts_with("inequalities="));
    let k: usize = lines[cursor]
        .split_once('=')
        .unwrap()
        .1
        .parse()
        .expect("inequalities count");
    cursor += 1;
    let mut inequalities = Vec::new();
    for _ in 0..k {
        let line = lines[cursor];
        assert!(line.starts_with("inequality="));
        let rest = line.split_once(' ').unwrap().1;
        let (left, right) = rest.split_once(" <= ").unwrap();
        let lhs: Vec<&str> = left.split(' ').collect();
        inequalities.push((parse_form(&lhs), parse_rat(right)));
        cursor += 1;
    }
    assert!(lines[cursor].starts_with("target "));
    let (left, right) = lines[cursor][7..].split_once(" <= ").unwrap();
    let lhs: Vec<&str> = left.split(' ').collect();
    let target = (parse_form(&lhs), parse_rat(right));
    assert_eq!(cursor + 1, lines.len());
    System {
        vars,
        equalities,
        inequalities,
        target,
    }
}

fn reseal(text: &str) -> String {
    let idx = text.rfind(DIGEST_PREFIX).expect("digest marker");
    let payload = &text[..idx];
    let digest = sha256::hex(payload.as_bytes());
    format!("{payload}{DIGEST_PREFIX}{digest}\n")
}

struct IndepCert {
    vars: Vec<String>,
    witness: Form,
    equalities: Vec<(Form, BigRat)>,
    inequalities: Vec<(Form, BigRat)>,
    target_form: Form,
    target_rhs: BigRat,
    lambda: Vec<BigRat>,
    mu: Vec<BigRat>,
    derived: BigRat,
    digest: String,
}

fn independent_verify_certificate(text: &str) -> IndepCert {
    assert!(text.ends_with('\n'));
    let trimmed = &text[..text.len() - 1];
    let lines: Vec<&str> = trimmed.split('\n').collect();
    assert_eq!(lines[0], "tekmerion-linear-bound-cert/v1");
    assert_eq!(lines[1], "claim=linear-inequality-bound");
    let digest_line = lines[lines.len() - 1];
    assert!(digest_line.starts_with(DIGEST_PREFIX));
    let payload = format!("{}\n", lines[..lines.len() - 1].join("\n"));
    assert_eq!(
        sha256::hex(payload.as_bytes()),
        &digest_line[DIGEST_PREFIX.len()..]
    );
    assert!(lines[2].starts_with("vars="));
    let vars: Vec<String> = lines[2][5..].split(' ').map(str::to_string).collect();
    assert!(lines[3].starts_with("witness "));
    let witness_tokens: Vec<&str> = lines[3][8..].split(' ').collect();
    assert_eq!(witness_tokens.len(), vars.len());
    let mut witness = Form::new();
    for (token, expected) in witness_tokens.iter().zip(vars.iter()) {
        let (atom, value) = token.split_once('=').unwrap();
        assert_eq!(atom, expected);
        witness.insert(atom.to_string(), parse_rat(value));
    }
    let mut cursor = 4usize;
    assert!(lines[cursor].starts_with("equalities="));
    let m: usize = lines[cursor]
        .split_once('=')
        .unwrap()
        .1
        .parse()
        .expect("equalities count");
    cursor += 1;
    let mut equalities = Vec::new();
    for _ in 0..m {
        let line = lines[cursor];
        assert!(line.starts_with("equality="));
        let rest = line.split_once(' ').unwrap().1;
        let (left, right) = rest.split_once(" = ").unwrap();
        let lhs: Vec<&str> = left.split(' ').collect();
        equalities.push((parse_form(&lhs), parse_rat(right)));
        cursor += 1;
    }
    assert!(lines[cursor].starts_with("inequalities="));
    let k: usize = lines[cursor]
        .split_once('=')
        .unwrap()
        .1
        .parse()
        .expect("inequalities count");
    cursor += 1;
    let mut inequalities = Vec::new();
    for _ in 0..k {
        let line = lines[cursor];
        assert!(line.starts_with("inequality="));
        let rest = line.split_once(' ').unwrap().1;
        let (left, right) = rest.split_once(" <= ").unwrap();
        let lhs: Vec<&str> = left.split(' ').collect();
        inequalities.push((parse_form(&lhs), parse_rat(right)));
        cursor += 1;
    }
    assert!(lines[cursor].starts_with("target "));
    let (left, right) = lines[cursor][7..].split_once(" <= ").unwrap();
    let lhs: Vec<&str> = left.split(' ').collect();
    let target_form = parse_form(&lhs);
    let target_rhs = parse_rat(right);
    cursor += 1;
    let mut lambda = Vec::new();
    for i in 0..m {
        let line = lines[cursor];
        let prefix = format!("lambda=e{i} ");
        assert!(line.starts_with(&prefix), "lambda=e{i}");
        lambda.push(parse_rat(&line[prefix.len()..]));
        cursor += 1;
    }
    let mut mu = Vec::new();
    for j in 0..k {
        let line = lines[cursor];
        let prefix = format!("mu=i{j} ");
        assert!(line.starts_with(&prefix), "mu=i{j}");
        mu.push(parse_rat(&line[prefix.len()..]));
        cursor += 1;
    }
    assert_eq!(cursor + 1, lines.len());
    for (form, rhs) in &equalities {
        assert_eq!(form_dot(form, &witness), *rhs);
    }
    for (form, rhs) in &inequalities {
        assert!(form_dot(form, &witness) <= *rhs);
    }
    for value in &mu {
        assert!(!value.is_negative());
    }
    for var in &vars {
        let mut coeff = BigRat::zero();
        for (lam, (form, _)) in lambda.iter().zip(equalities.iter()) {
            if let Some(value) = form.get(var) {
                coeff = coeff.add(&lam.mul(value));
            }
        }
        for (weight, (form, _)) in mu.iter().zip(inequalities.iter()) {
            if let Some(value) = form.get(var) {
                coeff = coeff.add(&weight.mul(value));
            }
        }
        let expected = target_form
            .get(var)
            .cloned()
            .unwrap_or_else(BigRat::zero);
        assert_eq!(coeff, expected, "{var}");
    }
    let mut derived = BigRat::zero();
    for (lam, (_, rhs)) in lambda.iter().zip(equalities.iter()) {
        derived = derived.add(&lam.mul(rhs));
    }
    for (weight, (_, rhs)) in mu.iter().zip(inequalities.iter()) {
        derived = derived.add(&weight.mul(rhs));
    }
    assert!(derived <= target_rhs);
    IndepCert {
        vars,
        witness,
        equalities,
        inequalities,
        target_form,
        target_rhs,
        lambda,
        mu,
        derived,
        digest: digest_line[DIGEST_PREFIX.len()..].to_string(),
    }
}

fn independent_parse_semantics(path: &Path) -> Vec<(Form, BigRat)> {
    let text = fs::read_to_string(path).expect("semantics text");
    let mut facts = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("fact=") else {
            continue;
        };
        let parts: Vec<&str> = rest.split(' ').collect();
        let tokens = &parts[1..];
        let constant = parse_rat(tokens[0]);
        let form = if tokens.len() > 1 {
            parse_form(&tokens[1..])
        } else {
            Form::new()
        };
        facts.push((form, constant.neg()));
    }
    facts
}

fn report(repo: &Path) -> J {
    lbc::build_report(repo, lbc::DEFAULT_FIXTURE).expect("build report")
}

fn entry_by_id<'a>(report: &'a J, id: &str) -> &'a J {
    j_arr(report, &["cases"])
        .iter()
        .find(|entry| j_str(entry, &["id"]) == id)
        .unwrap_or_else(|| panic!("missing report entry {id}"))
}

fn refusal_of<T>(result: Result<T, lbc::Refusal>, label: &str) -> lbc::Refusal {
    match result {
        Ok(_) => panic!("{label}: expected refusal"),
        Err(error) => error,
    }
}

fn parse_rat_map(value: &J) -> BTreeMap<String, BigRat> {
    match value {
        J::Obj(members) => members
            .iter()
            .map(|(key, item)| {
                let token = item.as_str().unwrap_or_else(|| panic!("rational {key}"));
                (key.clone(), parse_rat(token))
            })
            .collect(),
        _ => panic!("rational map is not an object"),
    }
}

fn rat_map(pairs: &[(&str, BigRat)]) -> BTreeMap<String, BigRat> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), value.clone()))
        .collect()
}

fn j_arr_mut(value: &mut J) -> &mut Vec<J> {
    match value {
        J::Arr(items) => items,
        _ => panic!("expected JSON array"),
    }
}

fn j_obj_mut<'a>(value: &'a mut J, path: &[&str]) -> &'a mut J {
    let mut current = value;
    for key in path {
        current = current
            .get_mut(key)
            .unwrap_or_else(|| panic!("missing JSON path {}", path.join(".")));
    }
    current
}

#[test]
fn report_check_summary_and_cli() {
    let repo = repo_root();
    let report = report(&repo);
    lbc::verify_report(&report, Some(&repo)).expect("verify report");
    assert_eq!(j_str(&report, &["schema"]), lbc::SCHEMA_REPORT);
    let summary = j_path(&report, &["summary"]);
    assert_eq!(j_i64(summary, &["cases"]), 11);
    assert_eq!(j_i64(summary, &["certified"]), 6);
    assert_eq!(j_i64(summary, &["refused"]), 5);
    assert_eq!(j_i64(summary, &["refusal_kinds", "Infeasible"]), 2);
    assert_eq!(j_i64(summary, &["refusal_kinds", "NotCertified"]), 2);
    assert_eq!(j_i64(summary, &["refusal_kinds", "Unbounded"]), 1);
    assert_eq!(
        j_str(&report, &["fixture", "sha256"]),
        sha256::hex(&fs::read(repo.join(FIXTURE_REL).join("cases.json")).unwrap())
    );
    assert_eq!(
        fs::read_to_string(repo.join(RESULTS_REL)).unwrap(),
        lbc::canonical_pretty(&report)
    );
    let checked = run_bin("linear_bound_cert", &["--check".to_string()]);
    assert_eq!(checked.code, 0, "{}{}", checked.stdout, checked.stderr);
    assert!(checked.stdout.contains("linear_bound_cert: OK"));
    let verified = run_bin(
        "linear_bound_cert",
        &["verify-report".to_string(), RESULTS_REL.to_string()],
    );
    assert_eq!(verified.code, 0, "{}{}", verified.stdout, verified.stderr);
    assert!(verified.stdout.contains("linear_bound_cert: verified"));
}

#[test]
fn independent_replay_of_every_certified_fixture_case() {
    let repo = repo_root();
    let report = report(&repo);
    let mut certified = 0usize;
    for entry in j_arr(&report, &["cases"]) {
        if j_str(entry, &["status"]) != "certified" {
            continue;
        }
        certified += 1;
        let independent = independent_verify_certificate(j_str(entry, &["certificate"]));
        assert_eq!(
            independent.derived,
            parse_rat(j_str(entry, &["verified", "derived_bound"]))
        );
        assert!(independent.derived <= independent.target_rhs);
    }
    assert_eq!(certified, 6);
}

#[test]
fn cli_solve_verify_native_and_missing() {
    let tmp = TempDir::new("lbc-cli");
    let out = tmp.path().join("carry.cert");
    let solved = run_bin(
        "linear_bound_cert",
        &[
            "solve".to_string(),
            format!("{FIXTURE_REL}/folded_correction_carry.system"),
            "--out".to_string(),
            out.to_string_lossy().into_owned(),
            "--json".to_string(),
        ],
    );
    assert_eq!(solved.code, 0, "{}{}", solved.stdout, solved.stderr);
    let doc = parse_j(&solved.stdout);
    assert_eq!(j_str(&doc, &["status"]), "certified");
    let cert_text = fs::read_to_string(&out).unwrap();
    let independent = independent_verify_certificate(&cert_text);
    assert_eq!(independent.derived, int(15));
    let verified = run_bin(
        "linear_bound_cert",
        &[
            "verify".to_string(),
            out.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(verified.code, 0, "{}{}", verified.stdout, verified.stderr);
    assert!(verified
        .stdout
        .contains("VERIFIED kind=linear-inequality-bound"));
    let native = run_bin(
        "linear_bound_cert",
        &["native".to_string(), out.to_string_lossy().into_owned()],
    );
    assert_eq!(native.code, 0, "{}{}", native.stdout, native.stderr);
    assert!(native.stdout.contains("tekmerion-native-arith-cert/v1"));
    let missing_path = tmp.path().join("absent.cert");
    let missing = run_bin(
        "linear_bound_cert",
        &[
            "verify".to_string(),
            missing_path.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(missing.code, 2);
    assert!(missing.stdout.contains("MissingCertificate"));

    let refused = run_bin(
        "linear_bound_cert",
        &[
            "solve".to_string(),
            format!("{FIXTURE_REL}/unbounded_target.system"),
            "--json".to_string(),
        ],
    );
    assert_eq!(refused.code, 1, "{}{}", refused.stdout, refused.stderr);
    let refusal = parse_j(&refused.stdout);
    assert_eq!(j_str(&refusal, &["status"]), "refused");
    assert_eq!(j_str(&refusal, &["refusal", "code"]), "Unbounded");
}

#[test]
fn bench_reports_operations_and_timing() {
    let bench = run_bin(
        "linear_bound_cert",
        &[
            "bench".to_string(),
            format!("{FIXTURE_REL}/barrett_relaxed_bound.system"),
            "--iterations".to_string(),
            "5".to_string(),
        ],
    );
    assert_eq!(bench.code, 0, "{}{}", bench.stdout, bench.stderr);
    let doc = parse_j(&bench.stdout);
    assert_eq!(j_str(&doc, &["schema"]), "tekmerion.linear-bound-bench/v1");
    assert_eq!(j_i64(&doc, &["iterations"]), 5);
    assert!(j_f64(&doc, &["solve", "median_ms"]) >= 0.0);
    assert!(j_f64(&doc, &["verify", "median_ms"]) >= 0.0);
    assert_eq!(j_i64(&doc, &["ops", "primal", "rows"]), 10);
    assert_eq!(j_i64(&doc, &["ops", "dual", "rows"]), 8);
    assert_eq!(j_str(&doc, &["digest"]).len(), 64);
}

#[test]
fn committed_dsfb_fixture_bounds_derive_exactly() {
    let repo = repo_root();
    let facts = independent_parse_semantics(&repo.join(DSFB_SEMANTICS_REL));
    assert_eq!(facts.len(), 13);
    let by_index: BTreeMap<String, (Form, BigRat)> = facts
        .iter()
        .enumerate()
        .map(|(index, value)| (format!("s{index}"), value.clone()))
        .collect();
    let expected_forms: Vec<(&str, (Form, BigRat))> = vec![
        (
            "s0",
            (
                form_map(&[("c", int(1)), ("x_c", int(1))]),
                int(7),
            ),
        ),
        (
            "s1",
            (
                form_map(&[("cr", int(1)), ("x_c", int(-1))]),
                int(8),
            ),
        ),
        (
            "s2",
            (
                form_map(&[("d", int(1)), ("z_d", int(2))]),
                int(0),
            ),
        ),
        ("s3", (form_map(&[("z_d", int(1))]), int(0))),
        (
            "s6",
            (
                form_map(&[("q", int(1)), ("y_q", int(1))]),
                int(0),
            ),
        ),
        (
            "s7",
            (
                form_map(&[("qr", int(1)), ("y_q", int(-1))]),
                int(1),
            ),
        ),
        (
            "s8",
            (
                form_map(&[("raw", int(1)), ("z", int(-1))]),
                int(3),
            ),
        ),
        (
            "s9",
            (
                form_map(&[("corr", int(1)), ("d", int(11)), ("z", int(-1))]),
                int(3),
            ),
        ),
    ];
    for (key, value) in expected_forms {
        assert_eq!(by_index[key], value, "{key}");
    }

    let carry_text =
        fs::read_to_string(repo.join(FIXTURE_REL).join("folded_correction_carry.system")).unwrap();
    let carry = parse_system(&carry_text);
    assert_eq!(carry.vars, vec!["c", "cr", "x_c"]);
    assert_eq!(carry.equalities, vec![by_index["s0"].clone(), by_index["s1"].clone()]);
    assert_eq!(
        carry.inequalities,
        vec![(form_map(&[("cr", int(-1))]), int(0))]
    );
    let report = report(&repo);
    let cert = independent_verify_certificate(j_str(
        entry_by_id(&report, "folded_correction_carry"),
        &["certificate"],
    ));
    assert_eq!(cert.derived, int(15));
    assert_eq!(cert.lambda, vec![int(1), int(1)]);
    assert_eq!(cert.mu, vec![int(1)]);

    let quotient_text = fs::read_to_string(
        repo.join(FIXTURE_REL).join("folded_correction_quotient.system"),
    )
    .unwrap();
    let quotient = parse_system(&quotient_text);
    assert_eq!(quotient.vars, vec!["q", "qr", "y_q"]);
    assert_eq!(
        quotient.equalities,
        vec![by_index["s6"].clone(), by_index["s7"].clone()]
    );
    assert_eq!(
        quotient.inequalities,
        vec![(form_map(&[("qr", int(-1))]), int(0))]
    );
    let qcert = independent_verify_certificate(j_str(
        entry_by_id(&report, "folded_correction_quotient"),
        &["certificate"],
    ));
    assert_eq!(qcert.derived, int(1));
    assert_eq!(qcert.lambda, vec![int(1), int(1)]);
    assert_eq!(qcert.mu, vec![int(1)]);

    let correction_text = fs::read_to_string(
        repo.join(FIXTURE_REL).join("folded_correction_correction.system"),
    )
    .unwrap();
    let correction = parse_system(&correction_text);
    assert_eq!(correction.vars, vec!["corr", "d", "raw", "z", "z_d"]);
    assert_eq!(
        correction.equalities,
        vec![
            by_index["s2"].clone(),
            by_index["s3"].clone(),
            by_index["s8"].clone(),
            by_index["s9"].clone(),
        ]
    );
    let ccert = independent_verify_certificate(j_str(
        entry_by_id(&report, "folded_correction_correction"),
        &["certificate"],
    ));
    assert_eq!(ccert.derived, int(0));
    assert_eq!(ccert.lambda, vec![int(11), int(-22), int(1), int(-1)]);
    assert_eq!(ccert.target_rhs, int(0));
}

#[test]
fn barrett_relaxed_bound_and_integer_limit() {
    let repo = repo_root();
    let system = parse_system(
        &fs::read_to_string(repo.join(FIXTURE_REL).join("barrett_relaxed_bound.system")).unwrap(),
    );
    assert_eq!(
        system.vars,
        vec!["q", "q_hat", "r", "t", "x", "x0", "x1"]
    );
    let report = report(&repo);
    let entry = entry_by_id(&report, "barrett_relaxed_bound");
    let cert = independent_verify_certificate(j_str(entry, &["certificate"]));
    assert_eq!(cert.derived, rat(1039, 512));
    assert_eq!(cert.target_rhs, rat(1039, 512));
    assert_eq!(
        cert.lambda,
        vec![rat(15, 256), rat(1, 512), rat(-1, 17), rat(1, 4352)]
    );
    assert_eq!(
        cert.mu,
        vec![
            rat(15, 256),
            rat(0, 1),
            rat(1, 512),
            rat(0, 1),
            rat(0, 1),
            rat(1, 17),
        ]
    );
    let integer_entry = entry_by_id(&report, "barrett_integer_target");
    assert_eq!(j_str(integer_entry, &["status"]), "refused");
    assert_eq!(j_str(integer_entry, &["refusal", "code"]), "NotCertified");
    assert!(rat(1039, 512) > int(2));
}

#[test]
fn correlated_variables_are_retained() {
    let repo = repo_root();
    let report = report(&repo);
    let transfer = independent_verify_certificate(j_str(
        entry_by_id(&report, "correlated_equality_transfer"),
        &["certificate"],
    ));
    assert_eq!(transfer.derived, int(3));
    assert_eq!(transfer.lambda, vec![int(-1)]);
    assert_eq!(transfer.mu, vec![int(1)]);
    let sum_tight = independent_verify_certificate(j_str(
        entry_by_id(&report, "correlated_sum_tight"),
        &["certificate"],
    ));
    assert_eq!(sum_tight.derived, int(10));
    assert_eq!(sum_tight.lambda, vec![int(2)]);

    let text = "tekmerion-linear-bound-system/v1\n\
                claim=linear-inequality-system\n\
                vars=x y\n\
                equalities=0\n\
                inequalities=1\n\
                inequality=i0 x=1/1 <= 3/1\n\
                target y=1/1 <= 3/1\n";
    let system = lbc::parse_system_text(text).expect("parse custom system");
    let refusal = refusal_of(lbc::solve_system(&system), "unbounded system");
    assert_eq!(refusal.code, "Unbounded");
    let detail = refusal.detail.expect("ray detail");
    assert_eq!(parse_rat(j_str(&detail, &["ray", "x"])), int(0));
    assert_eq!(parse_rat(j_str(&detail, &["ray", "y"])), int(1));
}

#[test]
fn infeasible_farkas_and_unbounded_ray_witnesses() {
    let repo = repo_root();
    let report = report(&repo);
    let cases: Vec<(&str, BTreeMap<String, BigRat>, BTreeMap<String, BigRat>)> = vec![
        (
            "infeasible_equalities",
            rat_map(&[("e0", int(1)), ("e1", int(-1))]),
            rat_map(&[]),
        ),
        (
            "infeasible_inequalities",
            rat_map(&[]),
            rat_map(&[("i0", int(1)), ("i1", int(1))]),
        ),
    ];
    for (case_id, expected_lambda, expected_mu) in cases {
        let entry = entry_by_id(&report, case_id);
        assert_eq!(j_str(entry, &["status"]), "refused");
        assert_eq!(j_str(entry, &["refusal", "code"]), "Infeasible");
        let detail = j_path(entry, &["refusal", "detail"]);
        assert!(j_bool(detail, &["verified"]));
        let system = parse_system(
            &fs::read_to_string(repo.join(FIXTURE_REL).join(format!("{case_id}.system"))).unwrap(),
        );
        let lam = parse_rat_map(j_path(detail, &["lambda"]));
        let mu = parse_rat_map(j_path(detail, &["mu"]));
        assert_eq!(lam, expected_lambda, "{case_id}");
        assert_eq!(mu, expected_mu, "{case_id}");
        let constant = parse_rat(j_str(detail, &["constant"]));
        assert_eq!(constant, int(-1));
        assert!(mu.values().all(|value| !value.is_negative()));
        for var in &system.vars {
            let mut coeff = BigRat::zero();
            for (i, (form, _)) in system.equalities.iter().enumerate() {
                if let (Some(weight), Some(form_coeff)) =
                    (lam.get(&format!("e{i}")), form.get(var))
                {
                    coeff = coeff.add(&weight.mul(form_coeff));
                }
            }
            for (j, (form, _)) in system.inequalities.iter().enumerate() {
                if let (Some(weight), Some(form_coeff)) =
                    (mu.get(&format!("i{j}")), form.get(var))
                {
                    coeff = coeff.add(&weight.mul(form_coeff));
                }
            }
            assert_eq!(coeff, BigRat::zero(), "{case_id} {var}");
        }
        let mut computed = BigRat::zero();
        for (i, (_, rhs)) in system.equalities.iter().enumerate() {
            if let Some(weight) = lam.get(&format!("e{i}")) {
                computed = computed.add(&weight.mul(rhs));
            }
        }
        for (j, (_, rhs)) in system.inequalities.iter().enumerate() {
            if let Some(weight) = mu.get(&format!("i{j}")) {
                computed = computed.add(&weight.mul(rhs));
            }
        }
        assert_eq!(computed, constant);
        assert!(computed.is_negative());
    }

    let unbounded = entry_by_id(&report, "unbounded_target");
    assert_eq!(j_str(unbounded, &["refusal", "code"]), "Unbounded");
    let detail = j_path(unbounded, &["refusal", "detail"]);
    assert!(j_bool(detail, &["verified"]));
    let ray = parse_rat_map(j_path(detail, &["ray"]));
    assert_eq!(ray, rat_map(&[("x", int(1)), ("y", int(0))]));
    assert_eq!(parse_rat(j_str(detail, &["gain"])), int(1));
    let system = parse_system(
        &fs::read_to_string(repo.join(FIXTURE_REL).join("unbounded_target.system")).unwrap(),
    );
    for (form, _) in &system.inequalities {
        assert!(form_dot(form, &ray) <= BigRat::zero());
    }
    assert!(form_dot(&system.target.0, &ray) >= int(1));
    let tight = entry_by_id(&report, "not_certified_tighter_bound");
    assert_eq!(j_str(tight, &["refusal", "code"]), "NotCertified");
}

#[test]
fn certificate_tamper_refusals() {
    let repo = repo_root();
    let report = report(&repo);
    let good = j_str(
        entry_by_id(&report, "folded_correction_carry"),
        &["certificate"],
    )
    .to_string();
    independent_verify_certificate(&good);

    let bad_sign = good.replace("mu=i0 1/1", "mu=i0 -1/1");
    assert_ne!(bad_sign, good);
    let refusal = refusal_of(
        lbc::verify_certificate_text(&reseal(&bad_sign)),
        "negative multiplier",
    );
    assert_eq!(refusal.code, "NegativeMultiplier");

    let bad_coeff = reseal(&good.replace("lambda=e0 1/1", "lambda=e0 2/1"));
    let refusal = refusal_of(
        lbc::verify_certificate_text(&bad_coeff),
        "coefficient mismatch",
    );
    assert_eq!(refusal.code, "CoefficientMismatch");

    let bad_bound = reseal(&good.replace(
        "target c=1/1 <= 15/1",
        "target c=1/1 <= 14/1",
    ));
    let refusal = refusal_of(lbc::verify_certificate_text(&bad_bound), "bound violation");
    assert_eq!(refusal.code, "BoundViolation");

    let bad_witness = reseal(&good.replace(
        "witness c=15/1 cr=0/1 x_c=-8/1",
        "witness c=14/1 cr=0/1 x_c=-8/1",
    ));
    let refusal = refusal_of(
        lbc::verify_certificate_text(&bad_witness),
        "witness violation",
    );
    assert_eq!(refusal.code, "WitnessViolation");

    let tampered = good.replace("mu=i0 1/1", "mu=i0 2/1");
    let refusal = refusal_of(lbc::verify_certificate_text(&tampered), "tampered digest");
    assert_eq!(refusal.code, "DigestMismatch");

    let mut bytes = good.clone().into_bytes();
    let idx = bytes.len() - 2;
    bytes[idx] = if bytes[idx] != b'0' { b'0' } else { b'1' };
    let flipped = String::from_utf8(bytes).unwrap();
    let refusal = refusal_of(lbc::verify_certificate_text(&flipped), "flipped digest");
    assert_eq!(refusal.code, "DigestMismatch");
}

#[test]
fn malformed_and_noncanonical_certificates_refused() {
    let repo = repo_root();
    let report = report(&repo);
    let good = j_str(
        entry_by_id(&report, "folded_correction_carry"),
        &["certificate"],
    )
    .to_string();
    let bad_inputs: Vec<(&str, String)> = vec![
        ("empty", String::new()),
        ("no_trailing_newline", good.trim_end_matches('\n').to_string()),
        ("crlf", good.replace('\n', "\r\n")),
        (
            "blank_line",
            good.replace("vars=c cr x_c\n", "vars=c cr x_c\n\n"),
        ),
        (
            "bad_header",
            good.replacen(
                "tekmerion-linear-bound-cert/v1",
                "tekmerion-unknown/v1",
                1,
            ),
        ),
        (
            "noncanonical_rational",
            reseal(&good.replace("lambda=e0 1/1", "lambda=e0 2/2")),
        ),
        (
            "unsorted_vars",
            reseal(&good.replace("vars=c cr x_c", "vars=cr c x_c")),
        ),
        (
            "duplicate_atoms",
            reseal(&good.replace(
                "equality=e0 c=1/1 x_c=1/1",
                "equality=e0 c=1/1 c=1/1",
            )),
        ),
        (
            "zero_coefficient",
            reseal(&good.replace(
                "equality=e0 c=1/1 x_c=1/1",
                "equality=e0 cr=0/1 c=1/1 x_c=1/1",
            )),
        ),
        (
            "undeclared_atom",
            reseal(&good.replace(
                "equality=e0 c=1/1 x_c=1/1",
                "equality=e0 c=1/1 ghost=1/1",
            )),
        ),
        ("missing_lambda", good.replace("lambda=e1 1/1\n", "")),
        (
            "extra_mu",
            reseal(&good.replace("digest=", "mu=i1 0/1\ndigest=")),
        ),
        (
            "wrong_witness_order",
            reseal(&good.replace(
                "witness c=15/1 cr=0/1 x_c=-8/1",
                "witness cr=0/1 c=15/1 x_c=-8/1",
            )),
        ),
        (
            "missing_witness_var",
            reseal(&good.replace(
                "witness c=15/1 cr=0/1 x_c=-8/1",
                "witness c=15/1 x_c=-8/1",
            )),
        ),
        (
            "target_bad_operator",
            reseal(&good.replace("target c=1/1 <= 15/1", "target c=1/1 = 15/1")),
        ),
    ];
    for (label, text) in bad_inputs {
        assert!(
            lbc::verify_certificate_text(&text).is_err(),
            "malformed certificate {label} was accepted"
        );
    }
}

#[test]
fn infeasible_system_certificate_cannot_be_accepted() {
    let fake = "tekmerion-linear-bound-cert/v1\n\
                claim=linear-inequality-bound\n\
                vars=x\n\
                witness x=0/1\n\
                equalities=2\n\
                equality=e0 x=1/1 = 0/1\n\
                equality=e1 x=1/1 = 1/1\n\
                inequalities=0\n\
                target x=1/1 <= 5/1\n\
                lambda=e0 1/1\n\
                lambda=e1 0/1\n";
    let sealed = format!(
        "{fake}digest=sha256:{}\n",
        sha256::hex(fake.as_bytes())
    );
    let refusal = refusal_of(
        lbc::verify_certificate_text(&sealed),
        "infeasible system certificate",
    );
    assert_eq!(refusal.code, "WitnessViolation");
}

#[test]
fn report_level_tamper_refused() {
    let repo = repo_root();
    let good = report(&repo);
    lbc::verify_report(&good, Some(&repo)).expect("verify good report");

    let mut bad = good.clone();
    {
        let cases = j_arr_mut(bad.get_mut("cases").unwrap());
        *j_obj_mut(&mut cases[0], &["verified", "derived_bound"]) = J::str("99/1");
    }
    let refusal = refusal_of(lbc::verify_report(&bad, Some(&repo)), "derived bound tamper");
    assert_eq!(refusal.code, "DigestMismatch");

    let mut bad = good.clone();
    *j_obj_mut(&mut bad, &["summary", "certified"]) = J::Int(7);
    let refusal = refusal_of(lbc::verify_report(&bad, Some(&repo)), "summary tamper");
    assert_eq!(refusal.code, "IdentityMismatch");

    let mut bad = good.clone();
    *j_obj_mut(&mut bad, &["fixture", "sha256"]) = J::str("0".repeat(64));
    let refusal = refusal_of(lbc::verify_report(&bad, Some(&repo)), "fixture digest tamper");
    assert_eq!(refusal.code, "DigestMismatch");

    let mut bad = good.clone();
    {
        let cases = j_arr_mut(bad.get_mut("cases").unwrap());
        let certificate = j_obj_mut(&mut cases[0], &["certificate"]);
        if let J::Str(text) = certificate {
            *text = text.replace("mu=i0 1/1", "mu=i0 -1/1");
        } else {
            panic!("certificate text");
        }
    }
    assert!(lbc::verify_report(&bad, Some(&repo)).is_err());
}

#[test]
fn native_equality_certificate_interop() {
    let repo = repo_root();
    let report = report(&repo);
    let tmp = TempDir::new("lbc-native");
    let native_bin = tmp.path().join("native_arith_check");
    let compile = compile_rust(&repo.join("tools/native_arith_check.rs"), &native_bin, false);
    assert_rustc_ok(&compile, "native_arith_check");
    for case_id in ["folded_correction_carry", "barrett_relaxed_bound"] {
        let cert = j_str(entry_by_id(&report, case_id), &["certificate"]);
        let native_text = lbc::native_equality_certificate(cert).expect("native certificate");
        assert!(native_text.starts_with("tekmerion-native-arith-cert/v1\n"));
        let path = tmp.path().join(format!("{case_id}.native.cert"));
        fs::write(&path, &native_text).unwrap();
        let result = run_os(
            &[
                native_bin.to_str().unwrap(),
                "verify",
                path.to_str().unwrap(),
            ],
            &repo,
            &[],
        );
        assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
        assert!(result
            .stdout
            .contains("VERIFIED kind=scaled-linear-identity"));
    }
}

#[test]
fn forbidden_path_guard() {
    let refusal = refusal_of(lbc::guard_path(Path::new("/tmp/example.ml")), ".ml path");
    assert_eq!(refusal.code, "ForbiddenInputPath");
    let refusal = refusal_of(
        lbc::guard_path(Path::new(".bench/s2n-bignum/x/proofs/foo.txt")),
        "proof path",
    );
    assert_eq!(refusal.code, "ForbiddenInputPath");
    let log = repo_root().join("research/axis-a/proof-consultations.jsonl");
    assert_eq!(
        fs::read_to_string(log).unwrap_or_default().lines().count(),
        0
    );
}

#[allow(dead_code)]
fn _fixture_path(name: &str) -> PathBuf {
    repo_root().join(FIXTURE_REL).join(name)
}
