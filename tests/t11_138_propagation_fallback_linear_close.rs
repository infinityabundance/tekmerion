//! T11.138: generic fallback from non-convergent exact integer interval
//! propagation to an exact rational linear (Farkas) contradiction over the
//! same rows and certified bounds.
//!
//! The offline mirror (`branch_elim --mode infeasibility`) exercises the same
//! rational linear closure on a synthetic unit-slack cycle and on the frozen
//! p521 branch dump captured at `root_state` with `carry_s91 = 1`.  No target,
//! modulus or atom-name special case is used; the synthetic case carries only
//! generic `&(val x)`-style atoms.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::big_math::{BigInt, BigRat};
use tekmerion::tools::json::{self, Json};

const P521_ROOT: &str = "tests/fixtures/t11_138/p521_root_state.txt";
const P521_BRANCH: &str = "tests/fixtures/t11_138/p521_branch_carry_s91_1.txt";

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

fn parse_dump(
    text: &str,
) -> (
    Vec<ExactRow>,
    BTreeMap<i64, (Option<BigRat>, Option<BigRat>)>,
) {
    let mut rows = Vec::new();
    let mut bounds: BTreeMap<i64, (Option<BigRat>, Option<BigRat>)> = BTreeMap::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("row ") {
            let mut parts = rest.split_whitespace();
            let id: usize = parts.next().unwrap().parse().unwrap();
            assert_eq!(id, rows.len());
            let constant = parse_rat(parts.next().unwrap().strip_prefix("c=").expect("c="));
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

fn independent_verify(text: &str, cert: &Json) -> (BTreeMap<i64, BigRat>, BigRat) {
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
    }
    (coeffs, rhs)
}

fn assert_farkas_infeasible(dump: &str, label: &str) {
    let path = std::env::temp_dir().join(format!(
        "tekmerion_t11_138_{label}_{}.txt",
        std::process::id()
    ));
    fs::write(&path, dump).expect("write dump");
    let path_str = path.to_string_lossy().into_owned();
    let (code, stdout, stderr) = run(&["--mode", "infeasibility", &path_str]);
    let _ = fs::remove_file(&path);
    assert_eq!(code, 0, "branch_elim failed: {stderr}");
    let doc = json::parse(stdout.trim().as_bytes()).expect("JSON output");
    let result = doc.get("result").expect("result");
    assert_eq!(
        result.get("status").and_then(Json::as_str),
        Some("infeasible"),
        "expected infeasible: {}",
        stdout
    );
    assert_eq!(
        result.get("method").and_then(Json::as_str),
        Some("exact-rational-farkas-lp")
    );
    assert_eq!(result.get("infeasible").and_then(Json::as_bool), Some(true));
    let cert = result.get("certificate").expect("certificate");
    assert_eq!(cert.get("verified").and_then(Json::as_bool), Some(true));
    let (coeffs, rhs) = independent_verify(dump, cert);
    assert!(coeffs.is_empty(), "LHS did not cancel: {coeffs:?}");
    assert!(rhs.is_negative(), "RHS not negative: {rhs}");
}

#[test]
fn nonconvergent_unit_slack_cycle_closes_by_exact_linear_farkas() {
    // Unit-slack rational cycle: u = z - y + 1, y = 2x, 2x = z - w with
    // u,w pinned to 0.  Integer/rational interval propagation walks the upper
    // bound of z downward by one per round and cannot cross within 100 rounds;
    // the exact Farkas closure derives 0 <= -1 directly.
    let dump = "n_atoms=5 n_rows=3 n_bounds=10 bad=0 split=0 forced=0 tag=synthetic\n\
atom 0 &(val x)\n\
atom 1 &(val y)\n\
atom 2 &(val z)\n\
atom 3 &(val u)\n\
atom 4 &(val w)\n\
bound 0 0 0\n\
bound 1 0 500\n\
bound 2 1 0\n\
bound 3 1 500\n\
bound 4 2 0\n\
bound 5 2 500\n\
bound 6 3 0\n\
bound 7 3 0\n\
bound 8 4 0\n\
bound 9 4 0\n\
row 0 c=-1 3:1 2:-1 1:1\n\
row 1 c=0 1:1 0:-2\n\
row 2 c=0 0:2 2:-1 4:1\n\
residual c=0 0:2\n";
    assert_farkas_infeasible(dump, "cycle");
}

#[test]
fn p521_branch_carry_s91_one_closes_by_exact_linear_farkas() {
    let text = fs::read_to_string(repo_root().join(P521_BRANCH)).expect("read p521 branch fixture");
    assert_farkas_infeasible(&text, "p521_branch");
}

#[test]
fn bridge_propagation_fallback_wiring_is_generic() {
    let text =
        fs::read_to_string(repo_root().join("tools/bridge_fwd_mont.ml")).expect("read bridge");
    for token in [
        "let fwd_propagate_checked rows tbl0 =",
        "fwd_stat_add \"propagate_iteration_limit\" 1",
        "match fwd_try_linear_contradiction rows tbl with",
        "propagate_limit_linear_close",
        "propagate_limit_linear_miss",
        "let tb = fwd_propagate_checked !rows_acc tb0 in",
        "let tbl_final = fwd_propagate_checked rows tbl_tight in",
        "let tbl = fwd_propagate_checked rows tbl0 in",
        "let tb_prop =\n                       fwd_propagate_checked_or !rows_acc !tbl_ref !tbl_ref in",
    ] {
        assert!(text.contains(token), "missing bridge token: {token}");
    }
    let start = text.find("let fwd_propagate_checked rows tbl0 =").unwrap();
    let end = text[start..].find("let fwd_row_add_row").unwrap() + start;
    let fallback = &text[start..end];
    for forbidden in ["p_521", "p_384", "carry_s91", "tomont", "bignum_"] {
        assert!(
            !fallback.to_lowercase().contains(forbidden),
            "fallback contains target-specific token {forbidden}"
        );
    }
}

#[test]
fn p521_root_without_the_branch_assumption_reports_no_certificate() {
    let path = repo_root().join(P521_ROOT);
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
