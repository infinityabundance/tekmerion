//! T11.137.2: exact linear infeasibility certificate for `carry_s36 = 1`
//! over the root dump rows and bounds, with independent exact verification.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tekmerion::tools::big_math::{BigInt, BigRat};
use tekmerion::tools::json::{self, Json};

const ROOT_DUMP: &str = "tests/fixtures/t11_137_2/root_dump.txt";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_branch_elim")
}

fn run(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(bin())
        .current_dir(repo_root())
        .args(args)
        .output()
        .expect("run branch_elim");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn parse_rat(text: &str) -> BigRat {
    if let Some((num, den)) = text.split_once('/') {
        BigRat::new(
            BigInt::from_decimal(num).unwrap(),
            BigInt::from_decimal(den).unwrap(),
        )
    } else {
        BigRat::from_int(&BigInt::from_decimal(text).unwrap())
    }
}

#[derive(Clone, Debug)]
struct ExactRow {
    terms: BTreeMap<i64, BigRat>,
    constant: BigRat,
}

fn parse_dump(text: &str) -> (Vec<ExactRow>, BTreeMap<i64, (Option<BigRat>, Option<BigRat>)>) {
    let mut rows = Vec::new();
    let mut bounds: BTreeMap<i64, (Option<BigRat>, Option<BigRat>)> = BTreeMap::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("row ") {
            let mut parts = rest.split_whitespace();
            let id: usize = parts.next().unwrap().parse().unwrap();
            assert_eq!(id, rows.len());
            let constant = parse_rat(
                parts
                    .next()
                    .unwrap()
                    .strip_prefix("c=")
                    .expect("c="),
            );
            let mut terms = BTreeMap::new();
            for token in parts {
                let (atom, coeff) = token.split_once(':').unwrap();
                terms.insert(atom.parse::<i64>().unwrap(), parse_rat(coeff));
            }
            rows.push(ExactRow { terms, constant });
        } else if let Some(rest) = line.strip_prefix("bound ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            let idx: i64 = parts[0].parse().unwrap();
            let atom: i64 = parts[1].parse().unwrap();
            let value = parse_rat(parts[2]);
            let entry = bounds.entry(atom).or_insert((None, None));
            if idx % 2 == 0 {
                entry.0 = Some(value);
            } else {
                entry.1 = Some(value);
            }
        }
    }
    (rows, bounds)
}

fn add_coeff(map: &mut BTreeMap<i64, BigRat>, atom: i64, value: BigRat) {
    let next = match map.get(&atom) {
        Some(old) => old.add(&value),
        None => value,
    };
    if next.is_zero() {
        map.remove(&atom);
    } else {
        map.insert(atom, next);
    }
}

/// Independent exact replay of the emitted certificate against the dump.
fn independent_verify(
    text: &str,
    cert: &Json,
) -> (BTreeMap<i64, BigRat>, BigRat, usize, usize) {
    let (rows, bounds) = parse_dump(text);
    let mut coeffs: BTreeMap<i64, BigRat> = BTreeMap::new();
    let mut rhs = BigRat::zero();
    let eq = cert
        .get("equality_multipliers")
        .and_then(Json::as_array)
        .expect("equality_multipliers");
    for entry in eq {
        let row_index = entry.get("row").and_then(Json::as_u64).unwrap() as usize;
        let mult = parse_rat(entry.get("multiplier").and_then(Json::as_str).unwrap());
        let row = &rows[row_index];
        for (atom, k) in &row.terms {
            add_coeff(&mut coeffs, *atom, mult.mul(k));
        }
        rhs = rhs.add(&mult.mul(&row.constant.neg()));
    }
    let mut ineq_count = 0usize;
    let bnd = cert
        .get("bound_multipliers")
        .and_then(Json::as_array)
        .expect("bound_multipliers");
    for entry in bnd {
        let atom = entry.get("atom").and_then(Json::as_i64).unwrap();
        let side = entry.get("side").and_then(Json::as_str).unwrap();
        let mult = parse_rat(entry.get("multiplier").and_then(Json::as_str).unwrap());
        assert!(!mult.is_negative(), "negative bound multiplier");
        let bound = bounds.get(&atom).expect("bounded atom");
        if side == "lower" {
            let lo = bound.0.clone().expect("lower bound");
            add_coeff(&mut coeffs, atom, mult.neg());
            rhs = rhs.add(&mult.mul(&lo.neg()));
        } else {
            assert_eq!(side, "upper");
            let hi = bound.1.clone().expect("upper bound");
            add_coeff(&mut coeffs, atom, mult.clone());
            rhs = rhs.add(&mult.mul(&hi));
        }
        ineq_count += 1;
    }
    (coeffs, rhs, eq.len(), ineq_count)
}

#[test]
fn carry_s36_equals_one_is_linearly_infeasible_with_checkable_certificate() {
    let root = repo_root();
    let original = fs::read_to_string(root.join(ROOT_DUMP)).expect("read root dump");
    let modified = original
        .replacen("n_rows=262", "n_rows=263", 1)
        + "row 262 c=-1 73:1\n";
    let path = std::env::temp_dir().join(format!(
        "tekmerion_t11_137_2_root_carry_s36_1_{}.txt",
        std::process::id()
    ));
    fs::write(&path, &modified).expect("write modified dump");
    let path_str = path.to_string_lossy().into_owned();
    let (code, stdout, stderr) = run(&["--mode", "infeasibility", &path_str]);
    let _ = fs::remove_file(&path);
    assert_eq!(code, 0, "branch_elim failed: {stderr}");
    let doc = json::parse(stdout.trim().as_bytes()).expect("JSON output");
    assert_eq!(
        doc.get("mode").and_then(Json::as_str),
        Some("linear_infeasibility")
    );
    let result = doc.get("result").expect("result");
    assert_eq!(
        result.get("status").and_then(Json::as_str),
        Some("infeasible")
    );
    assert_eq!(result.get("infeasible").and_then(Json::as_bool), Some(true));
    let cert = result.get("certificate").expect("certificate");
    assert_eq!(cert.get("verified").and_then(Json::as_bool), Some(true));
    let weighted = cert.get("weighted_sum").expect("weighted_sum");
    assert_eq!(weighted.get("rhs_negative").and_then(Json::as_bool), Some(true));
    assert_eq!(
        weighted
            .get("equivalent_contradiction")
            .and_then(Json::as_str),
        Some("1 <= 0")
    );
    assert_eq!(
        weighted
            .get("normalized_inequality")
            .and_then(Json::as_str),
        Some("0 <= -1")
    );
    let (coeffs, rhs, eq_used, ineq_used) = independent_verify(&modified, cert);
    assert!(coeffs.is_empty(), "independent check: LHS did not cancel: {coeffs:?}");
    assert!(rhs.is_negative(), "independent check: RHS not negative: {rhs}");
    assert!(eq_used > 0 && ineq_used > 0);
    let reported_rhs = parse_rat(weighted.get("rhs").and_then(Json::as_str).unwrap());
    assert_eq!(rhs, reported_rhs, "reported and replayed RHS disagree");
    assert_eq!(
        rhs.mul(&parse_rat(
            weighted
                .get("normalized_scale")
                .and_then(Json::as_str)
                .unwrap()
        )),
        BigRat::from_i64(-1)
    );
    println!(
        "carry_s36=1 infeasibility: verified=true eq_rows={} bounds={} rhs={}",
        eq_used,
        ineq_used,
        weighted.get("rhs").and_then(Json::as_str).unwrap()
    );
}

#[test]
fn root_dump_without_the_assumption_reports_no_certificate_not_infeasible() {
    let root = repo_root();
    let path = root.join(ROOT_DUMP);
    let path_str = path.to_string_lossy().into_owned();
    let (code, stdout, stderr) = run(&["--mode", "infeasibility", &path_str]);
    assert_eq!(code, 0, "branch_elim failed: {stderr}");
    let doc = json::parse(stdout.trim().as_bytes()).expect("JSON output");
    let result = doc.get("result").expect("result");
    assert_eq!(
        result.get("status").and_then(Json::as_str),
        Some("no_certificate_found")
    );
    assert_eq!(result.get("infeasible"), Some(&Json::Null));
}

#[test]
fn synthetic_contradiction_certificate_is_generic_and_exact() {
    let dump = "n_atoms=2 n_rows=1 n_bounds=4 bad=0 split=0 forced=0 tag=synthetic\n\
atom 0 &(val x)\n\
atom 1 &(val y)\n\
bound 0 0 0\n\
bound 1 0 1\n\
bound 2 1 0\n\
bound 3 1 1\n\
row 0 c=-3 0:1 1:1\n\
residual c=0 0:2\n";
    let path = Path::new("/tmp").join(format!(
        "tekmerion_t11_137_2_synth_contra_{}.txt",
        std::process::id()
    ));
    fs::write(&path, dump).expect("write synthetic dump");
    let path_str = path.to_string_lossy().into_owned();
    let (code, stdout, stderr) = run(&["--mode", "infeasibility", &path_str]);
    let _ = fs::remove_file(&path);
    assert_eq!(code, 0, "branch_elim failed: {stderr}");
    let doc = json::parse(stdout.trim().as_bytes()).expect("JSON output");
    let result = doc.get("result").expect("result");
    assert_eq!(
        result.get("status").and_then(Json::as_str),
        Some("infeasible")
    );
    let cert = result.get("certificate").expect("certificate");
    let (coeffs, rhs, _, _) = independent_verify(dump, cert);
    assert!(coeffs.is_empty());
    assert!(rhs.is_negative());
    assert_eq!(rhs, BigRat::from_i64(-1));
}
