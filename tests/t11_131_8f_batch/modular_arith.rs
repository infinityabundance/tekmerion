//! Ported `tests/test_modular_arith.py` (T11.131.8f).
//!
//! Exercises the native `modular_arith` library and CLI plus independent exact
//! arithmetic replay built on `tekmerion::tools::big_math`. No Python runtime,
//! network, HOL or kernel run is used.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use tekmerion::tools::big_math::{BigInt, BigRat};
use tekmerion::tools::modular_arith as ma;
use tekmerion::tools::py_json::J;

use crate::support::*;

const FIXTURE_REL: &str = "research/fixtures/modular-arithmetic/cases.json";
const RESULTS_REL: &str = "research/receipts/xcii745-modular-arithmetic-results.json";

fn big(text: &str) -> BigInt {
    BigInt::from_decimal(text).unwrap_or_else(|| panic!("bad integer token {text}"))
}

fn big_dec(value: &J) -> BigInt {
    match value {
        J::Str(text) => big(text),
        J::Int(v) => BigInt::from_i64(*v),
        J::UInt(v) => BigInt::from_decimal(&v.to_string()).unwrap(),
        J::BigInt(text) => big(text),
        other => panic!("not an integer: {other:?}"),
    }
}

fn field<'a>(value: &'a J, key: &str) -> &'a J {
    value
        .get(key)
        .unwrap_or_else(|| panic!("missing field {key}"))
}

fn w(value: &J, key: &str) -> BigInt {
    big_dec(field(value, key))
}

fn int_of(value: &J, key: &str) -> i64 {
    field(value, key)
        .as_i64()
        .unwrap_or_else(|| panic!("field {key} is not an int"))
}

fn str_of(value: &J, key: &str) -> String {
    field(value, key)
        .as_str()
        .unwrap_or_else(|| panic!("field {key} is not a string"))
        .to_string()
}

fn bool_of(value: &J, key: &str) -> bool {
    field(value, key)
        .as_bool()
        .unwrap_or_else(|| panic!("field {key} is not a bool"))
}

fn arr_of<'a>(value: &'a J, key: &str) -> &'a [J] {
    field(value, key)
        .as_arr()
        .unwrap_or_else(|| panic!("field {key} is not an array"))
}

fn at<'a>(value: &'a J, index: usize) -> &'a J {
    &value.as_arr().unwrap_or_else(|| panic!("not an array"))[index]
}

fn obj_at<'a>(value: &'a J, key: &str, index: usize) -> &'a J {
    at(field(value, key), index)
}

fn fixture_doc() -> &'static J {
    static DOC: OnceLock<J> = OnceLock::new();
    DOC.get_or_init(|| {
        ma::load_json_strict(&repo_root().join(FIXTURE_REL)).expect("load modular fixture")
    })
}

fn report() -> &'static J {
    static REPORT: OnceLock<J> = OnceLock::new();
    REPORT.get_or_init(|| {
        ma::build_report(&repo_root(), ma::DEFAULT_FIXTURE).expect("build modular report")
    })
}

fn by_id(id: &str) -> &'static J {
    report()
        .get("cases")
        .and_then(J::as_arr)
        .expect("report cases")
        .iter()
        .find(|entry| entry.get("id").and_then(J::as_str) == Some(id))
        .unwrap_or_else(|| panic!("missing case {id}"))
}

fn moduli() -> BTreeMap<String, BigInt> {
    fixture_doc()
        .get("moduli")
        .and_then(J::as_obj)
        .expect("fixture moduli")
        .iter()
        .map(|(k, v)| (k.clone(), big_dec(v)))
        .collect()
}

// ---------------------------------------------------------------------------
// Independent exact arithmetic helpers
// ---------------------------------------------------------------------------

fn divmod(a: &BigInt, b: &BigInt) -> (BigInt, BigInt) {
    a.div_rem_floor(b)
}

fn pow_big(base: &BigInt, exp: u64) -> BigInt {
    base.pow_u64(exp)
}

/// Equivalent to `((1 << (bits-1)) | (state << 1) | 1) % (1 << bits)` for a
/// non-negative `state` when bitwise OR is not available on `BigInt`.
fn or_top_and_one(state: &BigInt, bits: u64) -> BigInt {
    let limit = BigInt::one().shl(bits);
    let two = BigInt::from_i64(2);
    let mut low = state.shl(1).floor_mod(&limit);
    if low.shr_floor(bits - 1).floor_mod(&two).is_zero() {
        low = low.add(&BigInt::one().shl(bits - 1));
    }
    if low.floor_mod(&two).is_zero() {
        low = low.add(&BigInt::one());
    }
    low
}

fn egcd(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    let zero = BigInt::zero();
    let one = BigInt::one();
    let (mut old_r, mut r) = (a.clone(), b.clone());
    let (mut old_s, mut s) = (one.clone(), zero.clone());
    let (mut old_t, mut t) = (zero, one);
    while !r.is_zero() {
        let (q, rem) = divmod(&old_r, &r);
        old_r = r;
        r = rem;
        let next_s = old_s.sub(&q.mul(&s));
        old_s = s;
        s = next_s;
        let next_t = old_t.sub(&q.mul(&t));
        old_t = t;
        t = next_t;
    }
    let mut g = old_r;
    let mut x = old_s;
    let mut y = old_t;
    if g.sign() < 0 {
        g = g.neg();
        x = x.neg();
        y = y.neg();
    }
    (g, x, y)
}

fn gcd_big(a: &BigInt, b: &BigInt) -> BigInt {
    egcd(a, b).0
}

fn mod_inverse(a: &BigInt, modulus: &BigInt) -> Option<BigInt> {
    let (g, x, _) = egcd(a, modulus);
    if !(g.to_u64() == Some(1)) {
        return None;
    }
    Some(x.floor_mod(modulus))
}

fn naf_independent(n: &BigInt) -> Vec<(i64, i64)> {
    let mut terms = Vec::new();
    let mut value = n.clone();
    let mut i = 0i64;
    let two = BigInt::from_i64(2);
    let four = BigInt::from_i64(4);
    while !value.is_zero() {
        if value.bit_and_one() {
            let low = value.floor_mod(&four).to_u64().unwrap_or(0) as i64;
            let z = 2 - low;
            terms.push((z, i));
            value = value.sub(&BigInt::from_i64(z));
        }
        value = value.div_rem_floor(&two).0;
        i += 1;
    }
    terms
}

fn fold_bound_independent(width: u64, k: u64, c: &BigInt) -> (u64, BigInt) {
    let limit = BigInt::one().shl(k);
    let mut b = BigInt::one().shl(width).sub(&BigInt::one());
    let mut folds = 0u64;
    while b.cmp(&limit) != std::cmp::Ordering::Less {
        let (hi, lo) = divmod(&b, &limit);
        let next = lo.add(&hi.mul(c));
        assert!(next.cmp(&b) == std::cmp::Ordering::Less);
        b = next;
        folds += 1;
    }
    (folds, b)
}

fn fib_bound_independent(p: &BigInt) -> (i64, BigInt, BigInt) {
    let mut fibs: Vec<BigInt> = vec![BigInt::one(), BigInt::one()];
    loop {
        let last = fibs[fibs.len() - 1].clone();
        let prev = fibs[fibs.len() - 2].clone();
        let next = last.add(&prev);
        if next.cmp(p) != std::cmp::Ordering::Greater {
            fibs.push(next);
        } else {
            break;
        }
    }
    let k = fibs.len();
    let next = fibs[k - 1].add(&fibs[k - 2]);
    ((k - 2) as i64, fibs[k - 1].clone(), next)
}

fn mat_mul_2x2(a: &[[BigInt; 2]; 2], b: &[[BigInt; 2]; 2]) -> [[BigInt; 2]; 2] {
    [
        [
            a[0][0].mul(&b[0][0]).add(&a[0][1].mul(&b[1][0])),
            a[0][0].mul(&b[0][1]).add(&a[0][1].mul(&b[1][1])),
        ],
        [
            a[1][0].mul(&b[0][0]).add(&a[1][1].mul(&b[1][0])),
            a[1][0].mul(&b[0][1]).add(&a[1][1].mul(&b[1][1])),
        ],
    ]
}

fn assert_same_big(actual: &BigInt, expected: &J, label: &str) {
    assert_eq!(*actual, big_dec(expected), "{label}");
}

fn assert_eq_big_field(actual: &BigInt, value: &J, key: &str, label: &str) {
    assert_eq!(*actual, w(value, key), "{label}.{key}");
}

fn from_j_mut<'a>(value: &'a mut J, key: &str) -> &'a mut J {
    match value {
        J::Obj(members) => members
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .unwrap_or_else(|| panic!("missing mutable key {key}")),
        _ => panic!("not an object"),
    }
}

fn from_j_arr_mut<'a>(value: &'a mut J, index: usize) -> &'a mut J {
    match value {
        J::Arr(items) => &mut items[index],
        _ => panic!("not an array"),
    }
}

fn set_key(value: &mut J, key: &str, new_value: J) {
    match value {
        J::Obj(members) => {
            if let Some((_, existing)) = members.iter_mut().find(|(k, _)| k == key) {
                *existing = new_value;
            } else {
                members.push((key.to_string(), new_value));
            }
        }
        _ => panic!("not an object"),
    }
}

fn at_path<'a>(value: &'a mut J, path: &[&str]) -> &'a mut J {
    let mut current = value;
    for key in path {
        current = from_j_mut(current, key);
    }
    current
}

fn parse_frac_j(value: &J) -> BigRat {
    match value {
        J::Str(text) => {
            if let Some((num, den)) = text.split_once('/') {
                BigRat::new(big(num), big(den))
            } else {
                BigRat::from_int(&big(text))
            }
        }
        J::Int(v) => BigRat::from_i64(*v),
        other => panic!("not a rational: {other:?}"),
    }
}

fn rational(numer: BigInt, denom: BigInt) -> BigRat {
    BigRat::new(numer, denom)
}

fn frac_from_int(value: i64) -> BigRat {
    BigRat::from_i64(value)
}

// ---------------------------------------------------------------------------
// Certificate assertions
// ---------------------------------------------------------------------------

fn assert_pseudo_cert(cert: &J, p: &BigInt, x: &BigInt) {
    let ident = field(cert, "identity");
    let k = int_of(ident, "k") as u64;
    let d = w(ident, "d");
    assert_eq!(&w(ident, "p"), p);
    assert_eq!(w(ident, "two_k"), BigInt::one().shl(k));
    assert_eq!(p, &BigInt::one().shl(k).sub(&d));
    assert_eq!(k as u64, p.bit_length());
    assert!(d.sign() > 0 && d.cmp(p) == std::cmp::Ordering::Less);
    // p is not a power of two.
    assert!(!p.sub(&BigInt::one()).mul(p).is_zero());
    let input = field(cert, "input");
    assert_eq!(w(input, "x"), *x);
    let mut cur = x.clone();
    let mut qsum = BigInt::zero();
    let limit = BigInt::one().shl(k);
    let folds = arr_of(cert, "folds");
    for (i, fold) in folds.iter().enumerate() {
        let (hi, lo) = divmod(&cur, &limit);
        assert_eq!(int_of(fold, "i"), (i + 1) as i64);
        assert_eq_big_field(&hi, fold, "hi", "fold.hi");
        assert_eq_big_field(&lo, fold, "lo", "fold.lo");
        let folded = lo.add(&hi.mul(&d));
        assert_eq_big_field(&folded, fold, "folded", "fold.folded");
        assert_eq!(cur, hi.mul(p).add(&folded));
        assert!(folded.cmp(&cur) == std::cmp::Ordering::Less);
        qsum = qsum.add(&hi);
        cur = folded;
    }
    assert!(cur.cmp(&limit) == std::cmp::Ordering::Less);
    assert_eq!(int_of(cert, "fold_count") as usize, folds.len());
    let fin = field(cert, "final");
    let cond = int_of(fin, "conditional_subtractions");
    let expected_cond = if cur.cmp(p) != std::cmp::Ordering::Less {
        1
    } else {
        0
    };
    assert_eq!(cond, expected_cond);
    assert!(cond <= 1);
    let rem = cur.sub(&p.mul(&BigInt::from_i64(cond)));
    assert_eq_big_field(&cur, fin, "pre_conditional", "final.pre_conditional");
    assert_eq_big_field(&rem, fin, "remainder", "final.remainder");
    let (quot, truth_rem) = divmod(x, p);
    assert_eq!(rem, truth_rem);
    assert_eq_big_field(&quot, fin, "quotient", "final.quotient");
    assert_eq!(*x, qsum.add(&BigInt::from_i64(cond)).mul(p).add(&rem));
    let width = int_of(input, "width") as u64;
    let (fb, ba) = fold_bound_independent(width, k, &d);
    let bound = field(cert, "bound");
    assert_eq!(int_of(bound, "fold_bound") as u64, fb);
    assert_eq_big_field(&ba, bound, "bound_after_folds", "bound");
    assert!(folds.len() as u64 <= fb);
    assert!(ba.cmp(&p.mul(&BigInt::from_i64(2))) == std::cmp::Ordering::Less);
}

fn assert_solinas_cert(cert: &J, p: &BigInt, x: &BigInt) {
    let ident = field(cert, "identity");
    let k = int_of(ident, "k") as u64;
    let c = w(ident, "C");
    let terms: Vec<(i64, i64)> = arr_of(ident, "terms")
        .iter()
        .map(|t| (int_of(t, "coefficient"), int_of(t, "shift")))
        .collect();
    assert_eq!(&w(ident, "p"), p);
    assert_eq!(p, &BigInt::one().shl(k).sub(&c));
    assert!(c.sign() > 0 && c.cmp(p) == std::cmp::Ordering::Less);
    assert_eq!(k, p.bit_length());
    assert_eq!(terms, naf_independent(&c));
    let mut sum = BigInt::zero();
    for (coeff, shift) in &terms {
        sum = sum.add(&BigInt::from_i64(*coeff).shl(*shift as u64));
    }
    assert_eq!(sum, c);
    for pair in terms.windows(2) {
        assert!(pair[1].1 - pair[0].1 >= 2);
    }
    assert!(terms.len() as i64 <= int_of(ident, "max_terms"));
    let mut cur = x.clone();
    let mut qsum = BigInt::zero();
    let limit = BigInt::one().shl(k);
    let folds = arr_of(cert, "folds");
    for (i, fold) in folds.iter().enumerate() {
        let _ = i;
        let (hi, lo) = divmod(&cur, &limit);
        assert_eq_big_field(&hi, fold, "hi", "fold.hi");
        assert_eq_big_field(&lo, fold, "lo", "fold.lo");
        let contribs: Vec<BigInt> = arr_of(fold, "term_contributions")
            .iter()
            .map(big_dec)
            .collect();
        let expected: Vec<BigInt> = terms
            .iter()
            .map(|(coeff, shift)| BigInt::from_i64(*coeff).mul(&hi).shl(*shift as u64))
            .collect();
        assert_eq!(contribs, expected);
        let mut total = BigInt::zero();
        for item in &contribs {
            total = total.add(item);
        }
        assert_eq!(total, hi.mul(&c));
        let folded = lo.add(&hi.mul(&c));
        assert_eq_big_field(&folded, fold, "folded", "fold.folded");
        assert_eq!(cur, hi.mul(p).add(&folded));
        qsum = qsum.add(&hi);
        cur = folded;
    }
    assert_eq!(int_of(cert, "fold_count") as usize, folds.len());
    assert!(cur.cmp(&limit) == std::cmp::Ordering::Less);
    let fin = field(cert, "final");
    let cond = int_of(fin, "conditional_subtractions");
    let expected_cond = if cur.cmp(p) != std::cmp::Ordering::Less {
        1
    } else {
        0
    };
    assert_eq!(cond, expected_cond);
    assert!(cond <= 1);
    let rem = cur.sub(&p.mul(&BigInt::from_i64(cond)));
    assert_eq_big_field(&rem, fin, "remainder", "final.remainder");
    let (quot, truth_rem) = divmod(x, p);
    assert_eq!(rem, truth_rem);
    assert_eq_big_field(&quot, fin, "quotient", "final.quotient");
    assert_eq!(*x, qsum.add(&BigInt::from_i64(cond)).mul(p).add(&rem));
    let width = int_of(field(cert, "input"), "width") as u64;
    let (fb, ba) = fold_bound_independent(width, k, &c);
    let bound = field(cert, "bound");
    assert_eq!(int_of(bound, "fold_bound") as u64, fb);
    assert_eq_big_field(&ba, bound, "bound_after_folds", "bound");
    assert!(folds.len() as u64 <= fb);
}

fn assert_barrett_cert(cert: &J, p: &BigInt, base: &BigInt, n: u64, x: &BigInt) {
    let bnm1 = pow_big(base, n - 1);
    let b2n = pow_big(base, 2 * n);
    let bnp1 = pow_big(base, n + 1);
    let (mu, rem_mu) = divmod(&b2n, p);
    assert!(rem_mu.sign() >= 0 && rem_mu.cmp(p) == std::cmp::Ordering::Less);
    let ident = field(cert, "identity");
    assert_eq_big_field(&mu, ident, "mu", "identity");
    assert_eq_big_field(&rem_mu, ident, "rem_mu", "identity");
    assert_eq!(int_of(ident, "n") as u64, n);
    let derivation = field(cert, "bound_derivation");
    assert_eq!(str_of(derivation, "mu"), mu.to_string());
    assert_eq!(str_of(derivation, "rem_mu"), rem_mu.to_string());
    let xmax = b2n.sub(&BigInt::one());
    let mu_min = rational(b2n.sub(&p.sub(&BigInt::one())), p.clone());
    let lower_diff = |xx: &BigInt| -> BigRat {
        let first = rational(xx.sub(&bnm1.sub(&BigInt::one())), bnm1.clone())
            .mul(&mu_min)
            .div(&BigRat::from_int(&bnp1));
        first.sub(&rational(xx.clone(), p.clone()).sub(&frac_from_int(2)))
    };
    let zero = BigInt::zero();
    assert_eq!(
        parse_frac_j(field(derivation, "error_lower_endpoint_0")),
        lower_diff(&zero)
    );
    assert_eq!(
        parse_frac_j(field(derivation, "error_lower_endpoint_xmax")),
        lower_diff(&xmax)
    );
    assert!(!lower_diff(&zero).is_negative());
    assert!(!lower_diff(&xmax).is_negative());
    assert_eq!(int_of(derivation, "error_lower"), 0);
    assert_eq!(int_of(derivation, "error_upper"), 2);
    let (x1, x0) = divmod(x, &bnm1);
    let q_hat = divmod(&x1.mul(&mu), &bnp1).0;
    let (q, rem) = divmod(x, p);
    let error = q.sub(&q_hat);
    assert!(error.sign() >= 0 && error.cmp(&BigInt::from_i64(2)) != std::cmp::Ordering::Greater);
    assert!(x1.cmp(&bnp1) == std::cmp::Ordering::Less);
    let r0 = x.sub(&q_hat.mul(p));
    assert!(r0.sign() >= 0 && r0.cmp(&p.mul(&BigInt::from_i64(3))) == std::cmp::Ordering::Less);
    let (cond, _) = divmod(&r0, p);
    assert_eq!(cond, error);
    assert!(cond.cmp(&BigInt::from_i64(2)) != std::cmp::Ordering::Greater);
    let final_rem = r0.sub(&cond.mul(p));
    assert_eq!(final_rem, rem);
    assert_eq!(*x, q.mul(p).add(&final_rem));
    let approx = field(cert, "approx");
    assert_eq_big_field(&x1, approx, "x1", "approx");
    assert_eq_big_field(&x0, approx, "x0", "approx");
    assert_eq_big_field(&q_hat, approx, "q_hat", "approx");
    assert_eq_big_field(&q, approx, "true_quotient", "approx");
    assert_eq_big_field(&error, approx, "quotient_error", "approx");
    let red = field(cert, "reduction");
    assert_eq_big_field(&r0, red, "r0", "reduction");
    assert_eq_big_field(&cond, red, "conditional_subtractions", "reduction");
    assert_eq_big_field(&final_rem, red, "final_remainder", "reduction");
    assert_eq_big_field(&q, red, "quotient", "reduction");
}

fn assert_montgomery_cert(cert: &J, p: &BigInt, width: u64, t_value: &BigInt) {
    let r = BigInt::one().shl(width);
    let p_inv = mod_inverse(p, &r).expect("odd modulus inverse mod 2^w");
    let p_prime = r.sub(&p_inv);
    let k = p.mul(&p_prime).add(&BigInt::one()).div_rem_floor(&r).0;
    let ident = field(cert, "identity");
    assert_eq_big_field(&r, ident, "R", "identity");
    assert_eq_big_field(&p_inv, ident, "p_inv", "identity");
    assert_eq_big_field(&p_prime, ident, "p_prime", "identity");
    assert_eq_big_field(&k, ident, "k", "identity");
    assert_eq!(p.mul(&p_inv).floor_mod(&r), BigInt::one());
    assert_eq!(p.mul(&p_prime).floor_mod(&r), r.sub(&BigInt::one()));
    assert_eq!(p.mul(&p_prime).add(&BigInt::one()), k.mul(&r));
    let input = field(cert, "input");
    assert_eq!(w(input, "T"), *t_value);
    assert!(t_value.sign() >= 0 && t_value.cmp(&p.mul(&r)) == std::cmp::Ordering::Less);
    let t_mod = t_value.floor_mod(&r);
    let m = t_mod.mul(&p_prime).floor_mod(&r);
    let total = t_value.add(&m.mul(p));
    assert_eq!(total.floor_mod(&r), BigInt::zero());
    let u = total.div_rem_floor(&r).0;
    assert!(m.sign() >= 0 && m.cmp(&r) == std::cmp::Ordering::Less);
    assert!(u.sign() >= 0 && u.cmp(&p.mul(&BigInt::from_i64(2))) == std::cmp::Ordering::Less);
    let cond = if u.cmp(p) != std::cmp::Ordering::Less {
        1
    } else {
        0
    };
    let result = u.sub(&p.mul(&BigInt::from_i64(cond)));
    let r_inv = mod_inverse(&r, p).expect("inverse of R mod p");
    let expected = t_value.mul(&r_inv).floor_mod(p);
    assert_eq!(result, expected);
    let red = field(cert, "reduction");
    assert_eq_big_field(&t_mod, red, "T_mod_R", "reduction");
    assert_eq_big_field(&m, red, "m", "reduction");
    assert_eq_big_field(&total, red, "T_plus_m_p", "reduction");
    assert_eq_big_field(&u, red, "U", "reduction");
    assert_eq_big_field(
        &BigInt::from_i64(cond),
        red,
        "conditional_subtractions",
        "reduction",
    );
    assert_eq_big_field(&result, red, "final_remainder", "reduction");
}

fn assert_euclid_cert(cert: &J, p: &BigInt, a: &BigInt, mode: &str) {
    assert_eq!(str_of(cert, "mode"), mode);
    let mut r0 = p.clone();
    let mut r1 = a.clone();
    let mut cp0 = BigInt::one();
    let mut ca0 = BigInt::zero();
    let mut cp1 = BigInt::zero();
    let mut ca1 = BigInt::one();
    let mut matrix = [
        [BigInt::one(), BigInt::zero()],
        [BigInt::zero(), BigInt::one()],
    ];
    let steps = arr_of(cert, "steps");
    for (idx, step) in steps.iter().enumerate() {
        assert_eq!(int_of(step, "i"), (idx + 1) as i64);
        assert_eq_big_field(&r0, step, "r0", "step");
        assert_eq_big_field(&r1, step, "r1", "step");
        assert_eq_big_field(&cp0, step, "cp0", "step");
        assert_eq_big_field(&ca0, step, "ca0", "step");
        assert_eq_big_field(&cp1, step, "cp1", "step");
        assert_eq_big_field(&ca1, step, "ca1", "step");
        let (q, _) = divmod(&r0, &r1);
        assert!(r1.sign() > 0);
        assert_eq_big_field(&q, step, "q", "step");
        let r2 = r0.sub(&q.mul(&r1));
        assert_eq_big_field(&r2, step, "r2", "step");
        assert!(r2.sign() >= 0 && r2.cmp(&r1) == std::cmp::Ordering::Less);
        assert_eq!(cp0.mul(p).add(&ca0.mul(a)), r0);
        assert_eq!(cp1.mul(p).add(&ca1.mul(a)), r1);
        let cp2 = cp0.sub(&q.mul(&cp1));
        let ca2 = ca0.sub(&q.mul(&ca1));
        assert_eq!(cp2.mul(p).add(&ca2.mul(a)), r2);
        matrix = mat_mul_2x2(
            &[[BigInt::zero(), BigInt::one()], [BigInt::one(), q.neg()]],
            &matrix,
        );
        r0 = r1;
        r1 = r2;
        cp0 = cp1;
        ca0 = ca1;
        cp1 = cp2;
        ca1 = ca2;
    }
    assert_eq!(int_of(cert, "step_count") as usize, steps.len());
    assert!(r1.is_zero());
    let g = r0;
    assert_eq!(g, gcd_big(p, a));
    assert_eq!(cp0.mul(p).add(&ca0.mul(a)), g);
    let result = field(cert, "result");
    assert_eq_big_field(&g, result, "gcd", "result");
    assert_eq_big_field(&cp0, result, "bezout_cp", "result");
    assert_eq_big_field(&ca0, result, "bezout_ca", "result");
    let summary = field(cert, "matrix_summary");
    let m0 = arr_of(summary, "M");
    let m: [[BigInt; 2]; 2] = [
        [big_dec(at(&m0[0], 0)), big_dec(at(&m0[0], 1))],
        [big_dec(at(&m0[1], 0)), big_dec(at(&m0[1], 1))],
    ];
    assert_eq!(m, matrix);
    assert_eq!(m[0][0].mul(p).add(&m[0][1].mul(a)), g);
    assert!(m[1][0].mul(p).add(&m[1][1].mul(a)).is_zero());
    let det = m[0][0].mul(&m[1][1]).sub(&m[0][1].mul(&m[1][0]));
    let expected_det = if steps.len() % 2 == 0 {
        BigInt::one()
    } else {
        BigInt::one().neg()
    };
    assert_eq!(det, expected_det);
    let bound = field(cert, "bound");
    let (n_bound, fn2, fn3) = fib_bound_independent(p);
    assert_eq!(int_of(bound, "max_steps"), n_bound);
    assert_eq_big_field(&fn2, bound, "lower_F_N_plus_2", "bound");
    assert_eq_big_field(&fn3, bound, "upper_F_N_plus_3", "bound");
    assert!(fn2.cmp(p) != std::cmp::Ordering::Greater);
    assert!(p.cmp(&fn3) == std::cmp::Ordering::Less);
    assert!(steps.len() as i64 <= int_of(bound, "max_steps"));
    if mode == "inverse" {
        assert_eq!(g, BigInt::one());
        let inv = field(result, "inverse");
        let u = w(inv, "u");
        let v = w(inv, "v");
        assert_eq!(Some(u.clone()), mod_inverse(a, p));
        assert_eq!(u.mul(a).add(&v.mul(p)), BigInt::one());
        assert!(u.sign() >= 0 && u.cmp(p) == std::cmp::Ordering::Less);
    }
}

fn assert_binary_cert(cert: &J, p: &BigInt, a: &BigInt) {
    assert_eq!(str_of(cert, "mode"), "inverse");
    let mut u = a.clone();
    let mut xu = BigInt::one();
    let mut yu = BigInt::zero();
    let mut v = p.clone();
    let mut xv = BigInt::zero();
    let mut yv = BigInt::one();
    let initial_potential = u.add(&v);
    let two = BigInt::from_i64(2);
    let steps = arr_of(cert, "steps");
    let parity = |value: &BigInt| -> i64 { value.floor_mod(&two).to_u64().unwrap_or(0) as i64 };
    for (idx, step) in steps.iter().enumerate() {
        assert_eq!(int_of(step, "i"), (idx + 1) as i64);
        assert_eq_big_field(&u, step, "u_before", "step");
        assert_eq_big_field(&v, step, "v_before", "step");
        assert_eq_big_field(&xu, step, "xu_before", "step");
        assert_eq_big_field(&yu, step, "yu_before", "step");
        assert_eq_big_field(&xv, step, "xv_before", "step");
        assert_eq_big_field(&yv, step, "yv_before", "step");
        assert_eq!(xu.mul(a).add(&yu.mul(p)), u);
        assert_eq!(xv.mul(a).add(&yv.mul(p)), v);
        assert_eq_big_field(&u.add(&v), step, "potential_before", "step");
        assert_ne!(u, BigInt::one());
        assert_ne!(v, BigInt::one());
        assert_ne!(u, v);
        let branch = str_of(step, "branch");
        let pk = field(step, "parity_k");
        let (u2, xu2, yu2, v2, xv2, yv2);
        if parity(&u) == 0 {
            assert_eq!(branch, "halve_u");
            let k = parity(&xu);
            assert_eq!(pk.as_i64(), Some(k));
            assert_eq!(parity(&xu.add(&BigInt::from_i64(k).mul(p))), 0);
            assert_eq!(parity(&yu.sub(&BigInt::from_i64(k).mul(a))), 0);
            u2 = divmod(&u, &two).0;
            xu2 = divmod(&xu.add(&BigInt::from_i64(k).mul(p)), &two).0;
            yu2 = divmod(&yu.sub(&BigInt::from_i64(k).mul(a)), &two).0;
            v2 = v.clone();
            xv2 = xv.clone();
            yv2 = yv.clone();
        } else if parity(&v) == 0 {
            assert_eq!(branch, "halve_v");
            let k = parity(&xv);
            assert_eq!(pk.as_i64(), Some(k));
            assert_eq!(parity(&xv.add(&BigInt::from_i64(k).mul(p))), 0);
            assert_eq!(parity(&yv.sub(&BigInt::from_i64(k).mul(a))), 0);
            v2 = divmod(&v, &two).0;
            xv2 = divmod(&xv.add(&BigInt::from_i64(k).mul(p)), &two).0;
            yv2 = divmod(&yv.sub(&BigInt::from_i64(k).mul(a)), &two).0;
            u2 = u.clone();
            xu2 = xu.clone();
            yu2 = yu.clone();
        } else if u.cmp(&v) == std::cmp::Ordering::Greater {
            assert_eq!(branch, "subtract_u");
            assert!(pk.is_null());
            u2 = u.sub(&v);
            xu2 = xu.sub(&xv);
            yu2 = yu.sub(&yv);
            v2 = v.clone();
            xv2 = xv.clone();
            yv2 = yv.clone();
        } else {
            assert_eq!(branch, "subtract_v");
            assert!(pk.is_null());
            v2 = v.sub(&u);
            xv2 = xv.sub(&xu);
            yv2 = yv.sub(&yu);
            u2 = u.clone();
            xu2 = xu.clone();
            yu2 = yu.clone();
        }
        assert_eq_big_field(&u2, step, "u_after", "step");
        assert_eq_big_field(&v2, step, "v_after", "step");
        assert_eq_big_field(&xu2, step, "xu_after", "step");
        assert_eq_big_field(&yu2, step, "yu_after", "step");
        assert_eq_big_field(&xv2, step, "xv_after", "step");
        assert_eq_big_field(&yv2, step, "yv_after", "step");
        assert_eq!(xu2.mul(a).add(&yu2.mul(p)), u2);
        assert_eq!(xv2.mul(a).add(&yv2.mul(p)), v2);
        assert!(u2.sign() > 0);
        assert!(v2.sign() > 0);
        assert_eq_big_field(&u2.add(&v2), step, "potential_after", "step");
        assert!(u2.add(&v2).cmp(&u.add(&v)) == std::cmp::Ordering::Less);
        u = u2;
        xu = xu2;
        yu = yu2;
        v = v2;
        xv = xv2;
        yv = yv2;
    }
    assert_eq!(int_of(cert, "step_count") as usize, steps.len());
    assert_ne!(u == BigInt::one(), v == BigInt::one());
    let fs = field(cert, "final_state");
    assert_eq_big_field(&u, fs, "u", "final_state");
    assert_eq_big_field(&v, fs, "v", "final_state");
    assert_eq_big_field(&xu, fs, "xu", "final_state");
    assert_eq_big_field(&yu, fs, "yu", "final_state");
    assert_eq_big_field(&xv, fs, "xv", "final_state");
    assert_eq_big_field(&yv, fs, "yv", "final_state");
    let (row, bx, by) = if u == BigInt::one() {
        ("u", xu.clone(), yu.clone())
    } else {
        ("v", xv.clone(), yv.clone())
    };
    assert_eq!(str_of(fs, "terminal_row"), row);
    assert_eq_big_field(&bx, fs, "bezout_x", "final_state");
    assert_eq_big_field(&by, fs, "bezout_y", "final_state");
    assert_eq!(bx.mul(a).add(&by.mul(p)), BigInt::one());
    let inv = bx.floor_mod(p);
    assert_eq!(Some(inv.clone()), mod_inverse(a, p));
    assert_eq_big_field(&inv, field(cert, "result"), "inverse_u", "result");
    let ranking = field(cert, "ranking");
    assert_eq_big_field(&initial_potential, ranking, "initial_potential", "ranking");
    assert_eq_big_field(&u.add(&v), ranking, "final_potential", "ranking");
    assert_eq_big_field(
        &a.add(p).sub(&BigInt::from_i64(2)),
        ranking,
        "fixed_iteration_bound",
        "ranking",
    );
    assert_eq_big_field(
        &p.mul(&BigInt::from_i64(2)).sub(&BigInt::from_i64(3)),
        ranking,
        "uniform_bound_independent_of_a",
        "ranking",
    );
    let steps_len = BigInt::from_i64(steps.len() as i64);
    assert!(steps_len.cmp(&a.add(p).sub(&BigInt::from_i64(2))) != std::cmp::Ordering::Greater);
    assert!(
        steps_len.cmp(&p.mul(&BigInt::from_i64(2)).sub(&BigInt::from_i64(3)))
            != std::cmp::Ordering::Greater
    );
    assert!(steps_len.cmp(&initial_potential.sub(&u.add(&v))) != std::cmp::Ordering::Greater);
}

fn assert_refusal_code(result: Result<J, ma::Refusal>, code: &str) {
    match result {
        Err(error) => assert_eq!(error.code, code),
        Ok(value) => panic!(
            "expected refusal {code}, got {}",
            value.dumps_canonical(true)
        ),
    }
}

fn assert_refusal_ok<T>(result: Result<T, ma::Refusal>, code: &str) {
    match result {
        Err(error) => assert_eq!(error.code, code),
        Ok(_) => panic!("expected refusal {code}"),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn report_check_summary_and_cli() {
    let root = repo_root();
    let doc = report();
    ma::verify_report(doc, Some(&root)).expect("verify report");
    assert_eq!(str_of(doc, "schema"), ma::SCHEMA_REPORT);
    let summary = field(doc, "summary");
    assert_eq!(int_of(summary, "cases"), 90);
    assert_eq!(int_of(summary, "ok"), 74);
    assert_eq!(int_of(summary, "refused"), 16);
    let ops = field(summary, "ops");
    let got: BTreeMap<String, i64> = ops
        .as_obj()
        .expect("ops object")
        .iter()
        .map(|(k, v)| (k.clone(), v.as_i64().unwrap()))
        .collect();
    let expected: BTreeMap<String, i64> = [
        ("bezout_extended", 2),
        ("identify_modulus", 6),
        ("invert_binary_gcd", 12),
        ("invert_extended_euclid", 14),
        ("reduce_barrett", 14),
        ("reduce_generic", 5),
        ("reduce_generic_binary", 4),
        ("reduce_montgomery", 10),
        ("reduce_pseudo_mersenne", 11),
        ("reduce_solinas", 7),
        ("reduce_wide_barrett", 5),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    assert_eq!(got, expected);
    assert_eq!(
        str_of(field(doc, "fixture"), "sha256"),
        sha256_file(&root.join(FIXTURE_REL))
    );
    assert_eq!(
        fs::read_to_string(root.join(RESULTS_REL)).unwrap(),
        ma::canonical_pretty(doc)
    );
    let checked = run_bin_strings("modular_arith", &["--check"], &root, &[]);
    assert_eq!(checked.code, 0, "{}{}", checked.stdout, checked.stderr);
    assert!(
        checked.stdout.contains("modular_arith: OK"),
        "{}",
        checked.stdout
    );
    let verified = run_bin_strings("modular_arith", &["verify", RESULTS_REL], &root, &[]);
    assert_eq!(verified.code, 0, "{}{}", verified.stdout, verified.stderr);
    assert!(
        verified.stdout.contains("modular_arith: verified"),
        "{}",
        verified.stdout
    );
}

#[test]
fn run_and_identify_cli() {
    let root = repo_root();
    let tmp = TempDir::new("modular-run");
    let out = tmp.path().join("report.json");
    let result = run_bin_strings(
        "modular_arith",
        &["run", FIXTURE_REL, "--out", out.to_str().unwrap()],
        &root,
        &[],
    );
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    let doc = ma::load_json_strict(&out).expect("strict report");
    ma::verify_report(&doc, Some(&root)).expect("verify generated report");
    let verified = run_bin_strings(
        "modular_arith",
        &["verify", out.to_str().unwrap()],
        &root,
        &[],
    );
    assert_eq!(verified.code, 0, "{}{}", verified.stdout, verified.stderr);
    let ident = run_bin_strings(
        "modular_arith",
        &["identify", "17", "--base", "8", "--radix-bits", "8"],
        &root,
        &[],
    );
    assert_eq!(ident.code, 0, "{}{}", ident.stdout, ident.stderr);
    let cert = parse_j(&ident.stdout);
    assert!(bool_of(
        field(field(&cert, "classes"), "barrett"),
        "supported"
    ));
    assert_eq!(int_of(field(field(&cert, "classes"), "barrett"), "n"), 2);
    assert!(bool_of(
        field(field(&cert, "classes"), "solinas"),
        "supported"
    ));
}

#[test]
fn pseudo_mersenne_boundaries_and_synthetic_moduli() {
    let mods = moduli();
    let p = mods.get("pm127").expect("pm127").clone();
    let k = 127u64;
    let d = BigInt::from_i64(13);
    assert_eq!(p, BigInt::one().shl(k).sub(&d));
    for entry in report().get("cases").and_then(J::as_arr).unwrap() {
        if entry.get("status").and_then(J::as_str) == Some("ok")
            && field(field(entry, "certificate"), "kind").as_str()
                == Some("pseudo_mersenne_reduction")
        {
            assert_pseudo_cert(
                field(entry, "certificate"),
                &p,
                &big_dec(field(field(entry, "request"), "input")),
            );
        }
    }
    let values: Vec<BigInt> = vec![
        BigInt::zero(),
        BigInt::one(),
        p.sub(&BigInt::one()),
        p.clone(),
        p.add(&BigInt::one()),
        BigInt::one().shl(k).sub(&BigInt::one()),
        BigInt::one().shl(k),
        BigInt::one().shl(k).add(&d),
        BigInt::from_i64(3)
            .mul(&BigInt::one().shl(k))
            .add(&BigInt::from_i64(7)),
        p.sub(&BigInt::one())
            .mul(&BigInt::from_i64(12345))
            .add(&p.sub(&BigInt::one())),
        BigInt::one().shl(600).sub(&BigInt::one()),
    ];
    for x in &values {
        let width = x.bit_length().max(1);
        let cert = ma::reduce_pseudo_mersenne(x, &p, Some(width)).expect("pseudo reduce");
        assert_pseudo_cert(&cert, &p, x);
        let req = J::obj([
            ("op", J::str("reduce_pseudo_mersenne")),
            ("modulus", J::str(p.to_string())),
            ("input", J::str(x.to_string())),
            ("width", J::Int(width as i64)),
        ]);
        let dec = ma::decode_request(&req).expect("decode pseudo request");
        ma::verify_certificate(&dec, &cert).expect("verify pseudo certificate");
    }
    for (kk, dd) in [(41u64, 5i64), (61, 17), (89, 3), (107, 41)] {
        let pp = BigInt::one().shl(kk).sub(&BigInt::from_i64(dd));
        for x in [
            pp.mul(&BigInt::from_i64(33)).add(&pp.sub(&BigInt::one())),
            BigInt::one().shl(2 * kk).sub(&BigInt::one()),
            pp.clone(),
            BigInt::one(),
        ] {
            let cert = ma::reduce_pseudo_mersenne(&x, &pp, None).expect("pseudo reduce fresh");
            assert_pseudo_cert(&cert, &pp, &x);
            let req = J::obj([
                ("op", J::str("reduce_pseudo_mersenne")),
                ("modulus", J::str(pp.to_string())),
                ("input", J::str(x.to_string())),
            ]);
            let dec = ma::decode_request(&req).expect("decode fresh pseudo request");
            ma::verify_certificate(&dec, &cert).expect("verify fresh pseudo certificate");
        }
    }
    assert_refusal_code(
        ma::reduce_pseudo_mersenne(&BigInt::one(), &BigInt::one().shl(20), None),
        "PowerOfTwoModulus",
    );
    assert_refusal_code(
        ma::reduce_pseudo_mersenne(&BigInt::one(), &BigInt::from_i64(2), None),
        "ModulusTooSmall",
    );
    assert_refusal_code(
        ma::reduce_pseudo_mersenne(&BigInt::one(), mods.get("bar192").unwrap(), None),
        "NotPseudoMersenne",
    );
}

#[test]
fn solinas_sparse_decomposition_and_refusals() {
    let mods = moduli();
    let p = mods.get("sol127").expect("sol127").clone();
    assert_eq!(
        BigInt::one().shl(p.bit_length()).sub(&p),
        BigInt::one().shl(64).sub(&BigInt::one())
    );
    for entry in report().get("cases").and_then(J::as_arr).unwrap() {
        if entry.get("status").and_then(J::as_str) == Some("ok")
            && field(field(entry, "certificate"), "kind").as_str() == Some("solinas_reduction")
        {
            assert_solinas_cert(
                field(entry, "certificate"),
                &p,
                &big_dec(field(field(entry, "request"), "input")),
            );
        }
    }
    let c_max = BigInt::one().shl(64).sub(&BigInt::one());
    for x in [
        BigInt::zero(),
        p.sub(&BigInt::one()),
        p.clone(),
        BigInt::one().shl(127).add(&c_max),
        BigInt::one().shl(700).sub(&BigInt::one()),
        p.sub(&BigInt::one())
            .mul(&BigInt::from_i64(99))
            .add(&BigInt::from_i64(7)),
    ] {
        let cert = ma::reduce_solinas(&x, &p, None, ma::SOLINAS_MAX_TERMS).expect("solinas reduce");
        assert_solinas_cert(&cert, &p, &x);
    }
    for (kk, cc) in [
        (
            96u64,
            BigInt::one()
                .shl(32)
                .sub(&BigInt::one().shl(16))
                .add(&BigInt::one()),
        ),
        (
            100u64,
            BigInt::one()
                .shl(40)
                .add(&BigInt::one().shl(20))
                .add(&BigInt::one()),
        ),
    ] {
        let pp = BigInt::one().shl(kk).sub(&cc);
        for x in [
            pp.mul(&BigInt::from_i64(17)).add(&pp.sub(&BigInt::one())),
            BigInt::one().shl(2 * kk).sub(&BigInt::one()),
            BigInt::one().shl(kk),
        ] {
            let cert =
                ma::reduce_solinas(&x, &pp, None, ma::SOLINAS_MAX_TERMS).expect("solinas fresh");
            assert_solinas_cert(&cert, &pp, &x);
        }
    }
    assert_refusal_code(
        ma::reduce_solinas(&BigInt::one(), &p, None, 1),
        "SolinasTooDense",
    );
    assert_refusal_code(
        ma::reduce_solinas(
            &BigInt::one(),
            mods.get("bar192").unwrap(),
            None,
            ma::SOLINAS_MAX_TERMS,
        ),
        "SolinasTooDense",
    );
    let dense =
        ma::solinas_candidate(mods.get("bar192").unwrap(), 64).expect("dense solinas candidate");
    assert!(bool_of(&dense, "supported"));
    let bar = mods.get("bar192").unwrap();
    let dense_x = bar.mul(&BigInt::from_i64(7)).add(&BigInt::from_i64(5));
    let cert = ma::reduce_solinas(&dense_x, bar, None, 64).expect("dense solinas");
    assert_solinas_cert(&cert, bar, &dense_x);
}

#[test]
fn barrett_quotient_bound_and_refusals() {
    let b = BigInt::from_i64(8);
    let cert = ma::reduce_barrett(&BigInt::from_i64(2703), &BigInt::from_i64(17), &b, Some(2))
        .expect("barrett 2703");
    assert_barrett_cert(&cert, &BigInt::from_i64(17), &b, 2, &BigInt::from_i64(2703));
    assert_eq!(int_of(field(&cert, "approx"), "quotient_error"), 2);
    assert_eq!(
        int_of(field(&cert, "reduction"), "conditional_subtractions"),
        2
    );
    assert_eq_big_field(
        &BigInt::from_i64(2 * 17),
        field(&cert, "reduction"),
        "r0",
        "reduction",
    );
    assert_eq!(str_of(field(&cert, "reduction"), "final_remainder"), "0");
    for entry in report().get("cases").and_then(J::as_arr).unwrap() {
        if entry.get("status").and_then(J::as_str) == Some("ok")
            && field(field(entry, "certificate"), "kind").as_str() == Some("barrett_reduction")
        {
            let req = field(entry, "request");
            let pp = big_dec(field(req, "modulus"));
            let bb = big_dec(field(req, "base"));
            let nn = match req.get("n").and_then(J::as_i64) {
                Some(n) => n as u64,
                None => ma::barrett_digit_count(&pp, &bb).expect("digit count"),
            };
            let xx = big_dec(field(req, "input"));
            assert_barrett_cert(field(entry, "certificate"), &pp, &bb, nn, &xx);
        }
    }
    for (pp, bb, mut nn) in [
        (BigInt::from_i64(13), BigInt::from_i64(3), 2u64),
        (BigInt::from_i64(17), BigInt::from_i64(8), 2),
        (BigInt::from_i64(257), BigInt::from_i64(4), 4),
        (BigInt::from_i64(65537), BigInt::from_i64(2), 17),
    ] {
        if !(pow_big(&bb, nn - 1) <= pp && pp < pow_big(&bb, nn)) {
            nn = ma::barrett_digit_count(&pp, &bb).expect("digit count");
        }
        let b2n = pow_big(&bb, 2 * nn);
        for xx in [
            BigInt::zero(),
            BigInt::one(),
            pp.sub(&BigInt::one()),
            pp.clone(),
            pp.mul(&BigInt::from_i64(2)).sub(&BigInt::one()),
            pp.mul(&BigInt::from_i64(3)).sub(&BigInt::one()),
            b2n.sub(&BigInt::one()),
            b2n.div_rem_floor(&BigInt::from_i64(2))
                .0
                .add(&BigInt::from_i64(7)),
        ] {
            if xx.cmp(&b2n) != std::cmp::Ordering::Less {
                continue;
            }
            let cert = ma::reduce_barrett(&xx, &pp, &bb, Some(nn)).expect("barrett fresh");
            assert_barrett_cert(&cert, &pp, &bb, nn, &xx);
        }
    }
    let mut state: u64 = 0x12345678;
    for _ in 0..120 {
        state = (1103515245u64.wrapping_mul(state).wrapping_add(12345)) & 0x7FFFFFFF;
        let bases = [2u64, 4, 8, 16, 256];
        let bb = BigInt::from_i64(bases[(state % 5) as usize] as i64);
        let nn = 2u64;
        let bb_u64 = bases[(state % 5) as usize];
        let span = bb_u64 * bb_u64 - bb_u64 - 2;
        if span == 0 {
            continue;
        }
        let pp_u = (bb_u64 + 1) + ((state >> 7) % span);
        let pp_u = pp_u | 1;
        let pp = BigInt::from_i64(pp_u as i64);
        if !(pow_big(&bb, nn - 1) <= pp && pp < pow_big(&bb, nn)) {
            continue;
        }
        let b2n = pow_big(&bb, 2 * nn);
        let xx_u = ((state.wrapping_mul(7919)) ^ (state >> 3)) % (bb_u64 * bb_u64);
        let xx = BigInt::from_i64(xx_u as i64);
        let cert = ma::reduce_barrett(&xx, &pp, &bb, Some(nn)).expect("barrett sweep");
        assert_barrett_cert(&cert, &pp, &bb, nn, &xx);
        let _ = &b2n;
    }
    let bar = moduli().get("bar192").cloned().unwrap();
    assert_refusal_code(
        ma::reduce_barrett(
            &BigInt::one().shl(384),
            &bar,
            &BigInt::one().shl(64),
            Some(3),
        ),
        "BarrettInputOutOfRange",
    );
    assert_refusal_code(
        ma::reduce_barrett(&BigInt::one(), &bar, &BigInt::one().shl(64), Some(2)),
        "BarrettRadixMismatch",
    );
    assert_refusal_code(
        ma::execute_request(&J::obj([
            ("op", J::str("reduce_barrett")),
            ("modulus", J::str("17")),
            ("input", J::str("1")),
            ("base", J::Int(1)),
        ])),
        "InvalidBase",
    );
}

#[test]
fn wide_barrett_composition() {
    let mods = moduli();
    let p = mods.get("bar192").expect("bar192").clone();
    let base = BigInt::one().shl(64);
    let n = 3u64;
    for entry in report().get("cases").and_then(J::as_arr).unwrap() {
        if entry.get("status").and_then(J::as_str) == Some("ok")
            && field(field(entry, "certificate"), "kind").as_str() == Some("wide_barrett_reduction")
        {
            let cert = field(entry, "certificate");
            let req = field(entry, "request");
            let pp = big_dec(field(req, "modulus"));
            let bb = big_dec(field(req, "base"));
            let nn = int_of(req, "n") as u64;
            let xx = big_dec(field(req, "input"));
            let cb = pow_big(&bb, nn);
            let mut chunks: Vec<BigInt> = if xx.is_zero() {
                vec![BigInt::zero()]
            } else {
                Vec::new()
            };
            if !xx.is_zero() {
                let mut temp = xx.clone();
                while !temp.is_zero() {
                    let (q, ch) = divmod(&temp, &cb);
                    chunks.push(ch);
                    temp = q;
                }
                chunks.reverse();
            }
            let stages = arr_of(cert, "stages");
            assert_eq!(stages.len(), chunks.len());
            let mut acc = BigInt::zero();
            let mut qt = BigInt::zero();
            for (idx, stage) in stages.iter().enumerate() {
                assert_eq_big_field(&chunks[idx], stage, "chunk", "stage");
                assert_eq_big_field(&acc, stage, "acc_before", "stage");
                let t = acc.mul(&cb).add(&chunks[idx]);
                assert_eq_big_field(&t, stage, "t", "stage");
                let barrett = field(stage, "barrett");
                assert_barrett_cert(barrett, &pp, &bb, nn, &t);
                acc = big_dec(field(field(barrett, "reduction"), "final_remainder"));
                qt = qt
                    .mul(&cb)
                    .add(&big_dec(field(field(barrett, "reduction"), "quotient")));
            }
            let composition = field(cert, "composition");
            assert_eq_big_field(&qt, composition, "quotient", "composition");
            assert_eq_big_field(&acc, composition, "final_remainder", "composition");
            assert_eq!(acc, xx.floor_mod(&pp));
            assert_eq!(xx, qt.mul(&pp).add(&acc));
        }
    }
    let chunk_base = pow_big(&base, 3);
    for nchunks in [3usize, 5, 7] {
        let mut x = BigInt::zero();
        for i in 0..nchunks {
            let raw = BigInt::from_i64((i + 1) as i64)
                .mul(&BigInt::from_decimal("9876543210123456789").unwrap())
                .add(&BigInt::from_i64(17));
            let chunk = raw.floor_mod(&chunk_base);
            x = x.mul(&chunk_base).add(&chunk);
        }
        let cert = ma::reduce_wide_barrett(&x, &p, &base, Some(3)).expect("wide synthetic");
        let stages = arr_of(&cert, "stages");
        assert_eq!(stages.len(), nchunks);
        let composition = field(&cert, "composition");
        assert_eq_big_field(
            &x.floor_mod(&p),
            composition,
            "final_remainder",
            "composition",
        );
        assert_eq!(
            x,
            big_dec(field(composition, "quotient"))
                .mul(&p)
                .add(&big_dec(field(composition, "final_remainder")))
        );
        let req = J::obj([
            ("op", J::str("reduce_wide_barrett")),
            ("modulus", J::str(p.to_string())),
            ("input", J::str(x.to_string())),
            ("base", J::big(&base)),
            ("n", J::Int(3)),
        ]);
        let dec = ma::decode_request(&req).expect("decode wide");
        ma::verify_certificate(&dec, &cert).expect("verify wide");
    }
}

#[test]
fn montgomery_boundaries_and_generated_moduli() {
    let mods = moduli();
    let p = mods.get("bar192").expect("bar192").clone();
    for entry in report().get("cases").and_then(J::as_arr).unwrap() {
        if entry.get("status").and_then(J::as_str) == Some("ok")
            && field(field(entry, "certificate"), "kind").as_str() == Some("montgomery_reduction")
        {
            let req = field(entry, "request");
            assert_montgomery_cert(
                field(entry, "certificate"),
                &big_dec(field(req, "modulus")),
                int_of(req, "radix_bits") as u64,
                &big_dec(field(req, "input")),
            );
        }
    }
    let cert = field(by_id("mont_p"), "certificate");
    assert_eq_big_field(
        &BigInt::one().shl(192).sub(&BigInt::one()),
        field(cert, "reduction"),
        "m",
        "mont_p",
    );
    assert_eq!(
        int_of(field(cert, "reduction"), "conditional_subtractions"),
        1
    );
    assert_eq!(str_of(field(cert, "reduction"), "final_remainder"), "0");
    let cert_r = field(by_id("mont_r"), "certificate");
    assert_eq!(str_of(field(cert_r, "reduction"), "m"), "0");
    assert_eq!(str_of(field(cert_r, "reduction"), "U"), "1");
    let mut state: u64 = 0x9E3779B9;
    for idx in 0..12 {
        state = (1103515245u64.wrapping_mul(state).wrapping_add(12345)) & 0xFFFFFFFF;
        let bit_sizes = [8u64, 16, 32, 64, 128];
        let bits = bit_sizes[idx % 5];
        let state_big = BigInt::from_decimal(&state.to_string()).unwrap();
        let pp = or_top_and_one(&state_big, bits);
        let ww = bit_sizes[(idx + 2) % 5];
        let rr = BigInt::one().shl(ww);
        let mut candidates = vec![
            BigInt::zero(),
            BigInt::one(),
            rr.clone(),
            pp.sub(&BigInt::one()),
            pp.clone(),
            pp.mul(&rr).sub(&BigInt::one()),
        ];
        let prod = pp.mul(&rr);
        if prod.sign() > 0 {
            let random_t = state_big.mul(&BigInt::from_i64(1234567)).floor_mod(&prod);
            candidates.push(random_t);
        }
        for t_value in candidates {
            if !(t_value.sign() >= 0 && t_value.cmp(&prod) == std::cmp::Ordering::Less) {
                continue;
            }
            let cert = ma::reduce_montgomery(&t_value, &pp, ww).expect("montgomery synthetic");
            assert_montgomery_cert(&cert, &pp, ww, &t_value);
        }
    }
    let two_p = p.mul(&BigInt::from_i64(2));
    assert_refusal_code(
        ma::execute_request(&J::obj([
            ("op", J::str("reduce_montgomery")),
            ("modulus", J::str(two_p.to_string())),
            ("input", J::str("1")),
            ("radix_bits", J::Int(8)),
        ])),
        "ModulusNotOdd",
    );
    assert_refusal_code(
        ma::reduce_montgomery(&p.mul(&BigInt::one().shl(192)), &p, 192),
        "MontgomeryInputOutOfRange",
    );
    assert_refusal_code(
        ma::execute_request(&J::obj([
            ("op", J::str("reduce_montgomery")),
            ("modulus", J::str("17")),
            ("input", J::str("1")),
            ("radix_bits", J::Int(0)),
        ])),
        "InputOutOfRange",
    );
}

#[test]
fn generic_and_binary_division() {
    let mods = moduli();
    for entry in report().get("cases").and_then(J::as_arr).unwrap() {
        if entry.get("status").and_then(J::as_str) != Some("ok") {
            continue;
        }
        let kind = field(field(entry, "certificate"), "kind")
            .as_str()
            .unwrap_or("")
            .to_string();
        if kind != "generic_division_reduction" && kind != "generic_binary_reduction" {
            continue;
        }
        let req = field(entry, "request");
        let pp = big_dec(field(req, "modulus"));
        let xx = big_dec(field(req, "input"));
        let cert = field(entry, "certificate");
        let red = field(cert, "reduction");
        let (q, r) = divmod(&xx, &pp);
        assert_eq_big_field(&r, red, "remainder", "reduction");
        assert_eq_big_field(&q, red, "quotient", "reduction");
        assert_eq!(
            xx,
            big_dec(field(red, "quotient"))
                .mul(&pp)
                .add(&big_dec(field(red, "remainder")))
        );
        if kind == "generic_binary_reduction" {
            let bound = field(cert, "bound");
            if pp == BigInt::one() {
                assert_eq!(int_of(bound, "iterations"), 0);
                assert_eq!(
                    int_of(bound, "fixed_iteration_bound"),
                    xx.bit_length() as i64
                );
            } else {
                assert_eq!(int_of(bound, "iterations"), xx.bit_length() as i64);
                assert_eq!(
                    int_of(bound, "fixed_iteration_bound"),
                    xx.bit_length() as i64
                );
                let mut rem = BigInt::zero();
                let mut subs = 0i64;
                let two = BigInt::from_i64(2);
                for bit_index in (0..xx.bit_length()).rev() {
                    let bit = if xx
                        .shr_floor(bit_index)
                        .floor_mod(&two)
                        .to_u64()
                        .unwrap_or(0)
                        == 1
                    {
                        1
                    } else {
                        0
                    };
                    rem = rem.mul(&two).add(&BigInt::from_i64(bit));
                    if rem.cmp(&pp) != std::cmp::Ordering::Less {
                        rem = rem.sub(&pp);
                        subs += 1;
                    }
                }
                assert_eq!(int_of(bound, "subtractions"), subs);
                assert_eq!(rem, xx.floor_mod(&pp));
            }
            assert!(int_of(bound, "iterations") <= int_of(bound, "fixed_iteration_bound"));
        }
    }
    let moduli_list = vec![
        BigInt::from_i64(1),
        BigInt::from_i64(2),
        BigInt::from_i64(3),
        BigInt::from_i64(4),
        BigInt::from_i64(15),
        BigInt::from_i64(16),
        BigInt::from_i64(17),
        BigInt::from_i64(1000003),
        mods.get("even_mod").expect("even_mod").clone(),
        mods.get("bar192").expect("bar192").clone(),
        mods.get("pm127").expect("pm127").clone(),
    ];
    for pp in &moduli_list {
        let candidates = [
            BigInt::zero(),
            BigInt::one(),
            pp.sub(&BigInt::one()),
            pp.clone(),
            pp.add(&BigInt::one()),
            BigInt::one().shl(129).add(&BigInt::from_i64(17)),
            BigInt::one().shl(321).sub(&BigInt::one()),
        ];
        for xx in candidates {
            if xx.sign() < 0 {
                continue;
            }
            let gcert = ma::reduce_generic(&xx, pp).expect("generic");
            let (q, r) = divmod(&xx, pp);
            assert_eq_big_field(&r, field(&gcert, "reduction"), "remainder", "generic");
            assert_eq_big_field(&q, field(&gcert, "reduction"), "quotient", "generic");
            let bcert = ma::reduce_generic_binary(&xx, pp).expect("binary");
            assert_eq_big_field(&r, field(&bcert, "reduction"), "remainder", "binary");
            assert_eq_big_field(&q, field(&bcert, "reduction"), "quotient", "binary");
            let req = J::obj([
                ("op", J::str("reduce_generic_binary")),
                ("modulus", J::str(pp.to_string())),
                ("input", J::str(xx.to_string())),
            ]);
            let dec = ma::decode_request(&req).expect("decode binary");
            ma::verify_certificate(&dec, &bcert).expect("verify binary");
        }
    }
    assert_refusal_code(
        ma::execute_request(&J::obj([
            ("op", J::str("reduce_generic")),
            ("modulus", J::str("0")),
            ("input", J::str("1")),
        ])),
        "ZeroModulus",
    );
    assert_refusal_code(
        ma::execute_request(&J::obj([
            ("op", J::str("reduce_generic")),
            ("modulus", J::str("17")),
            ("input", J::Int(-1)),
        ])),
        "NegativeInput",
    );
    assert_refusal_code(
        ma::execute_request(&J::obj([
            ("op", J::str("reduce_generic")),
            ("modulus", J::big(&BigInt::one().shl(70000))),
            ("input", J::str("1")),
        ])),
        "InputTooLarge",
    );
}

#[test]
fn extended_euclid_invariants_matrix_bound_and_refusals() {
    for entry in report().get("cases").and_then(J::as_arr).unwrap() {
        if entry.get("status").and_then(J::as_str) != Some("ok")
            || field(field(entry, "certificate"), "kind").as_str() != Some("extended_euclid")
        {
            continue;
        }
        let req = field(entry, "request");
        let cert = field(entry, "certificate");
        assert_euclid_cert(
            cert,
            &big_dec(field(req, "modulus")),
            &big_dec(field(req, "input")),
            &str_of(cert, "mode"),
        );
    }
    let high = field(by_id("ext_pm_high_steps"), "certificate");
    assert_eq!(int_of(high, "step_count"), 135);
    assert!(int_of(high, "step_count") <= int_of(field(high, "bound"), "max_steps"));
    let p_fib = BigInt::from_i64(6765);
    let a_fib = BigInt::from_i64(4181);
    let cert = ma::invert_extended(&a_fib, &p_fib).expect("fib inverse");
    assert_euclid_cert(&cert, &p_fib, &a_fib, "inverse");
    let (bound, _, _) = fib_bound_independent(&p_fib);
    assert_eq!(int_of(&cert, "step_count"), bound);
    let mut state: u64 = 0xDEADBEEF;
    for idx in 0..40u64 {
        state = (1103515245u64.wrapping_mul(state).wrapping_add(12345)) & 0xFFFFFFFF;
        let bit_sizes = [8u64, 16, 32, 64, 127];
        let bits = bit_sizes[(idx % 5) as usize];
        let state_big = BigInt::from_decimal(&state.to_string()).unwrap();
        let mut pp = BigInt::one()
            .shl(bits - 1)
            .add(&state_big.shl(1))
            .add(&BigInt::from_i64((idx % 2) as i64));
        pp = pp.floor_mod(&BigInt::one().shl(bits));
        pp = pp.add(&BigInt::one().shl(bits - 1));
        if pp.cmp(&BigInt::from_i64(3)) == std::cmp::Ordering::Less {
            continue;
        }
        let mut aa = state_big
            .mul(&BigInt::from_i64(2654435761))
            .add(&BigInt::from_i64((idx * 17) as i64))
            .floor_mod(&pp);
        if aa.is_zero() {
            aa = BigInt::one();
        }
        if gcd_big(&aa, &pp) == BigInt::one() {
            let cert = ma::invert_extended(&aa, &pp).expect("inverse synthetic");
            assert_euclid_cert(&cert, &pp, &aa, "inverse");
        } else {
            let bc = ma::bezout_extended(&aa, &pp).expect("bezout synthetic");
            assert_euclid_cert(&bc, &pp, &aa, "bezout");
            match ma::invert_extended(&aa, &pp) {
                Err(error) => {
                    assert_eq!(error.code, "NotInvertible");
                    let detail = error.detail.expect("refusal detail");
                    assert_eq!(big_dec(field(&detail, "gcd")), gcd_big(&aa, &pp));
                }
                Ok(_) => panic!("invert_extended accepted non-coprime pair"),
            }
        }
    }
    for (req, code) in [
        (
            J::obj([
                ("op", J::str("invert_extended_euclid")),
                ("modulus", J::str("17")),
                ("input", J::str("0")),
            ]),
            "ZeroInput",
        ),
        (
            J::obj([
                ("op", J::str("invert_extended_euclid")),
                ("modulus", J::str("17")),
                ("input", J::str("17")),
            ]),
            "InputOutOfRange",
        ),
        (
            J::obj([
                ("op", J::str("invert_extended_euclid")),
                ("modulus", J::str("1")),
                ("input", J::str("0")),
            ]),
            "ModulusTooSmall",
        ),
        (
            J::obj([
                ("op", J::str("invert_extended_euclid")),
                ("modulus", J::str("0")),
                ("input", J::str("0")),
            ]),
            "ZeroModulus",
        ),
    ] {
        assert_refusal_code(ma::execute_request(&req), code);
    }
}

#[test]
fn binary_gcd_conditional_transitions_ranking_and_refusals() {
    let mods = moduli();
    for entry in report().get("cases").and_then(J::as_arr).unwrap() {
        if entry.get("status").and_then(J::as_str) != Some("ok")
            || field(field(entry, "certificate"), "kind").as_str() != Some("binary_gcd")
        {
            continue;
        }
        let req = field(entry, "request");
        assert_binary_cert(
            field(entry, "certificate"),
            &big_dec(field(req, "modulus")),
            &big_dec(field(req, "input")),
        );
    }
    let p = mods.get("pm127").expect("pm127").clone();
    for a in [
        BigInt::from_i64(3),
        BigInt::from_i64(7),
        BigInt::from_i64(104),
        BigInt::from_i64(123456789),
        p.sub(&BigInt::one()),
    ] {
        let cert = ma::invert_binary(&a, &p).expect("binary invert");
        assert_binary_cert(&cert, &p, &a);
        let ext = ma::invert_extended(&a, &p).expect("extended invert");
        assert_eq!(
            field(field(&cert, "result"), "inverse_u").clone(),
            field(field(field(&ext, "result"), "inverse"), "u").clone()
        );
    }
    let mut state: u64 = 0xCAFEBABE;
    for idx in 0..40u64 {
        state = (1103515245u64.wrapping_mul(state).wrapping_add(12345)) & 0xFFFFFFFF;
        let bit_sizes = [8u64, 16, 32, 64];
        let bits = bit_sizes[(idx % 4) as usize];
        let state_big = BigInt::from_decimal(&state.to_string()).unwrap();
        let mut pp = or_top_and_one(&state_big, bits);
        if pp.cmp(&BigInt::from_i64(3)) == std::cmp::Ordering::Less {
            pp = BigInt::from_i64(3);
        }
        let mut aa = state_big
            .mul(&BigInt::from_i64(2654435761))
            .add(&BigInt::from_i64(13))
            .floor_mod(&pp);
        if aa.is_zero() {
            aa = BigInt::one();
        }
        if gcd_big(&aa, &pp) == BigInt::one() {
            let cert = ma::invert_binary(&aa, &pp).expect("binary invert synthetic");
            assert_binary_cert(&cert, &pp, &aa);
            assert_refusal_code(ma::invert_binary(&pp, &pp), "InputOutOfRange");
        } else {
            match ma::invert_binary(&aa, &pp) {
                Err(error) => {
                    assert_eq!(error.code, "NotInvertible");
                    let detail = error.detail.expect("refusal detail");
                    assert_eq!(big_dec(field(&detail, "gcd")), gcd_big(&aa, &pp));
                    assert!(bool_of(&detail, "identity_ok"));
                    assert!(bool_of(&detail, "g_divides_a"));
                    assert!(bool_of(&detail, "g_divides_p"));
                }
                Ok(_) => panic!("invert_binary accepted non-coprime pair"),
            }
        }
    }
    for (req, code) in [
        (
            J::obj([
                ("op", J::str("invert_binary_gcd")),
                ("modulus", J::str((17 * 2).to_string())),
                ("input", J::str("3")),
            ]),
            "EvenModulusUnsupported",
        ),
        (
            J::obj([
                ("op", J::str("invert_binary_gcd")),
                ("modulus", J::str("1")),
                ("input", J::str("0")),
            ]),
            "ModulusTooSmall",
        ),
        (
            J::obj([
                ("op", J::str("invert_binary_gcd")),
                ("modulus", J::str("17")),
                ("input", J::str("0")),
            ]),
            "ZeroInput",
        ),
        (
            J::obj([
                ("op", J::str("invert_binary_gcd")),
                ("modulus", J::str("17")),
                ("input", J::str("17")),
            ]),
            "InputOutOfRange",
        ),
        (
            J::obj([
                ("op", J::str("invert_binary_gcd")),
                ("modulus", J::str("0")),
                ("input", J::str("1")),
            ]),
            "ZeroModulus",
        ),
    ] {
        assert_refusal_code(ma::execute_request(&req), code);
    }
}

fn resign(entry: &mut J) {
    if let J::Obj(members) = entry {
        members.retain(|(k, _)| k != "digest");
    }
    let digest = format!("sha256:{}", ma::sha256_canonical(entry));
    set_key(entry, "digest", J::str(digest));
}

fn verify_mutated(
    case_id: &str,
    mutate: impl FnOnce(&mut J),
    re_sign: bool,
    expect_code: Option<&str>,
) {
    let mut entry = by_id(case_id).clone();
    mutate(&mut entry);
    if re_sign {
        resign(&mut entry);
    }
    match ma::verify_entry(&entry) {
        Err(error) => {
            if !re_sign {
                assert_eq!(error.code, "DigestMismatch", "{case_id}");
            } else if let Some(code) = expect_code {
                assert_eq!(error.code, code, "{case_id}");
            }
        }
        Ok(_) => panic!("mutated entry {case_id} unexpectedly verified"),
    }
}

#[test]
fn certificate_determinism_and_tamper_rejection() {
    assert_eq!(
        ma::canonical_pretty(&ma::build_report(&repo_root(), ma::DEFAULT_FIXTURE).unwrap()),
        ma::canonical_pretty(report())
    );

    // Digest-only mutation.
    verify_mutated(
        "pm_two_k",
        |e| {
            at_path(e, &["certificate", "final"]).insert("remainder", J::str("0"));
        },
        false,
        None,
    );
    let mutations: Vec<(&str, Box<dyn Fn(&mut J)>)> = vec![
        (
            "pm_wide_381",
            Box::new(|e| {
                from_j_arr_mut(from_j_mut(from_j_mut(e, "certificate"), "folds"), 0)
                    .insert("folded", J::str("1"));
            }),
        ),
        (
            "pm_wide_381",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "bound").insert("fold_bound", J::Int(99));
            }),
        ),
        (
            "pm_wide_381",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "identity").insert("d", J::str("14"));
            }),
        ),
        (
            "sol_wide_511",
            Box::new(|e| {
                from_j_arr_mut(
                    from_j_mut(
                        from_j_arr_mut(from_j_mut(from_j_mut(e, "certificate"), "folds"), 0),
                        "term_contributions",
                    ),
                    0,
                );
                let arr = match from_j_mut(
                    from_j_arr_mut(from_j_mut(from_j_mut(e, "certificate"), "folds"), 0),
                    "term_contributions",
                ) {
                    J::Arr(items) => items,
                    _ => panic!("term_contributions array"),
                };
                arr[0] = J::str("1");
            }),
        ),
        (
            "sol_wide_511",
            Box::new(|e| {
                let term = from_j_arr_mut(
                    from_j_mut(
                        from_j_mut(from_j_mut(e, "certificate"), "identity"),
                        "terms",
                    ),
                    0,
                );
                term.insert("shift", J::Int(2));
            }),
        ),
        (
            "bar17_error2_2703",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "approx").insert("q_hat", J::str("158"));
            }),
        ),
        (
            "bar17_error2_2703",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "reduction")
                    .insert("conditional_subtractions", J::Int(1));
            }),
        ),
        (
            "bar192_max",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "bound_derivation")
                    .insert("mu", J::str("1"));
            }),
        ),
        (
            "bar192_max",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "bound_derivation")
                    .insert("error_lower_endpoint_0", J::str("-1/1"));
            }),
        ),
        (
            "wide_bar192_4chunks",
            Box::new(|e| {
                from_j_arr_mut(from_j_mut(from_j_mut(e, "certificate"), "stages"), 1)
                    .insert("t", J::str("1"));
            }),
        ),
        (
            "wide_bar192_4chunks",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "composition")
                    .insert("final_remainder", J::str("0"));
            }),
        ),
        (
            "mont_p",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "reduction").insert("m", J::str("1"));
            }),
        ),
        (
            "mont_p",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "identity").insert("p_prime", J::str("1"));
            }),
        ),
        (
            "mont_max",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "reduction").insert("U", J::str("1"));
            }),
        ),
        (
            "gen_pm_boundary",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "reduction")
                    .insert("remainder", J::str("0"));
            }),
        ),
        (
            "gen_binary_pm_wide",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "bound").insert("iterations", J::Int(1));
            }),
        ),
        (
            "ext_pm_high_steps",
            Box::new(|e| {
                from_j_arr_mut(from_j_mut(from_j_mut(e, "certificate"), "steps"), 0)
                    .insert("r2", J::str("1"));
            }),
        ),
        (
            "ext_pm_high_steps",
            Box::new(|e| {
                let row = from_j_arr_mut(
                    from_j_mut(
                        from_j_mut(from_j_mut(e, "certificate"), "matrix_summary"),
                        "M",
                    ),
                    0,
                );
                if let J::Arr(items) = row {
                    items[0] = J::str("1");
                }
            }),
        ),
        (
            "ext_pm_high_steps",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "bound").insert("max_steps", J::Int(999));
            }),
        ),
        (
            "ext_pm_high_steps",
            Box::new(|e| {
                from_j_mut(
                    from_j_mut(from_j_mut(e, "certificate"), "result"),
                    "inverse",
                )
                .insert("u", J::str("1"));
            }),
        ),
        (
            "bin_pm_a2",
            Box::new(|e| {
                from_j_arr_mut(from_j_mut(from_j_mut(e, "certificate"), "steps"), 0)
                    .insert("branch", J::str("subtract_u"));
            }),
        ),
        (
            "bin_pm_a2",
            Box::new(|e| {
                from_j_arr_mut(from_j_mut(from_j_mut(e, "certificate"), "steps"), 0)
                    .insert("potential_after", J::Int(1));
            }),
        ),
        (
            "bin_pm_a2",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "ranking")
                    .insert("fixed_iteration_bound", J::Int(1));
            }),
        ),
        (
            "bin_pm_a2",
            Box::new(|e| {
                from_j_mut(from_j_mut(e, "certificate"), "final_state")
                    .insert("bezout_x", J::str("1"));
            }),
        ),
        (
            "identify_bar192",
            Box::new(|e| {
                from_j_mut(
                    from_j_mut(
                        from_j_mut(from_j_mut(e, "certificate"), "classes"),
                        "generic",
                    ),
                    "p",
                )
                .clone_from(&J::str("2"));
            }),
        ),
        (
            "mont_even_mod_refusal",
            Box::new(|e| {
                from_j_mut(e, "refusal").insert("code", J::str("ZeroModulus"));
            }),
        ),
    ];
    for (case_id, mutate) in mutations {
        verify_mutated(case_id, mutate, true, None);
    }
    verify_mutated(
        "pm_two_k",
        |e| {
            from_j_mut(e, "certificate").insert("fold_count", J::Bool(true));
        },
        true,
        Some("CertificateMalformed"),
    );
    verify_mutated(
        "pm_two_k",
        |e| {
            from_j_mut(e, "certificate").insert("extra", J::Int(1));
        },
        true,
        Some("UnknownField"),
    );
    verify_mutated(
        "pm_two_k",
        |e| {
            e.insert("status", J::str("other"));
        },
        true,
        Some("CertificateMalformed"),
    );
}

#[test]
fn report_level_tampering_and_summary() {
    let check_bad = |doc: J, code: Option<&str>| match ma::verify_report(&doc, Some(&repo_root())) {
        Err(error) => {
            if let Some(code) = code {
                assert_eq!(error.code, code);
            }
        }
        Ok(_) => panic!("tampered report unexpectedly verified"),
    };
    let mut r = report().clone();
    from_j_mut(
        from_j_mut(
            from_j_mut(
                from_j_arr_mut(from_j_mut(&mut r, "cases"), 0),
                "certificate",
            ),
            "classes",
        ),
        "generic",
    )
    .insert("p", J::str("2"));
    check_bad(r, Some("DigestMismatch"));
    let mut r = report().clone();
    from_j_mut(&mut r, "fixture").insert("sha256", J::str("0".repeat(64)));
    check_bad(r, Some("DigestMismatch"));
    let mut r = report().clone();
    {
        let ok = from_j_mut(from_j_mut(&mut r, "summary"), "ok")
            .as_i64()
            .unwrap();
        from_j_mut(from_j_mut(&mut r, "summary"), "ok").clone_from(&J::Int(ok + 1));
    }
    check_bad(r, Some("IdentityMismatch"));
    let mut r = report().clone();
    set_key(&mut r, "schema", J::str("wrong"));
    check_bad(r, Some("UnsupportedSchema"));
    let mut r = report().clone();
    let first = at(field(&r, "cases"), 0).clone();
    if let J::Arr(items) = from_j_mut(&mut r, "cases") {
        items.push(first);
    }
    check_bad(r, None);
    let mut r = report().clone();
    from_j_arr_mut(from_j_mut(&mut r, "cases"), 0).insert("digest", J::str("sha256:nothex"));
    check_bad(r.clone(), Some("DigestMismatch"));
    let tmp = TempDir::new("modular-report");
    let bad = tmp.path().join("bad.json");
    fs::write(&bad, r.dumps_pretty(2, false, true)).unwrap();
    let res = run_bin_strings(
        "modular_arith",
        &["verify", bad.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_ne!(res.code, 0);
    assert!(res.stderr.contains("REFUSED"), "{}", res.stderr);
}

#[test]
fn strict_json_request_and_fixture_refusals() {
    let tmp = TempDir::new("modular-strict");
    let t = tmp.path();
    for (name, text, code) in [
        ("duplicate.json", "{\"a\":1,\"a\":2}", "DuplicateJsonKey"),
        ("float.json", "{\"a\":1.5}", "UnsupportedJsonFloat"),
        ("nan.json", "{\"a\":NaN}", "InvalidJsonConstant"),
        ("inf.json", "{\"a\":Infinity}", "InvalidJsonConstant"),
        ("crlf.json", "{\"a\":1}\r\n", "MalformedJson"),
        ("malformed.json", "{\"a\":", "MalformedJson"),
    ] {
        let path = t.join(name);
        fs::write(&path, text).unwrap();
        assert_refusal_code(ma::load_json_strict(&path), code);
    }
    let ml = t.join("proof.ml");
    fs::write(&ml, "x").unwrap();
    assert_refusal_code(ma::load_json_strict(&ml), "ForbiddenInputPath");
    let proofdir = t.join("proofs");
    fs::create_dir_all(&proofdir).unwrap();
    let pf = proofdir.join("data.json");
    fs::write(&pf, "{}").unwrap();
    assert_refusal_code(ma::load_json_strict(&pf), "ForbiddenInputPath");
    let bench = t.join(".bench/s2n-bignum/x/proofs");
    fs::create_dir_all(&bench).unwrap();
    let bf = bench.join("data.json");
    fs::write(&bf, "{}").unwrap();
    assert_refusal_code(ma::load_json_strict(&bf), "ForbiddenInputPath");
    assert_refusal_code(ma::load_json_strict(&t.join("missing.json")), "MissingFile");

    let malformed_requests: Vec<(J, &str)> = vec![
        (J::Null, "RequestMalformed"),
        (J::Obj(vec![]), "MissingField"),
        (
            J::obj([("op", J::str("unknown")), ("modulus", J::str("17"))]),
            "UnsupportedOperation",
        ),
        (
            J::obj([("op", J::str("reduce_generic")), ("modulus", J::str("17"))]),
            "MissingField",
        ),
        (
            J::obj([
                ("op", J::str("reduce_generic")),
                ("modulus", J::str("17")),
                ("input", J::str("1")),
                ("extra", J::Int(1)),
            ]),
            "UnknownField",
        ),
        (
            J::obj([
                ("op", J::str("reduce_generic")),
                ("modulus", J::Bool(true)),
                ("input", J::str("1")),
            ]),
            "ExpectedInteger",
        ),
        (
            J::obj([
                ("op", J::str("reduce_generic")),
                ("modulus", J::str("17")),
                ("input", J::Float(1.5)),
            ]),
            "ExpectedInteger",
        ),
        (
            J::obj([
                ("op", J::str("reduce_generic")),
                ("modulus", J::str("17")),
                ("input", J::str("01")),
            ]),
            "MalformedInteger",
        ),
        (
            J::obj([
                ("op", J::str("reduce_generic")),
                ("modulus", J::str("17")),
                ("input", J::str("+1")),
            ]),
            "MalformedInteger",
        ),
        (
            J::obj([
                ("op", J::str("reduce_generic")),
                ("modulus", J::str("17")),
                ("input", J::str(" 1")),
            ]),
            "MalformedInteger",
        ),
        (
            J::obj([
                ("op", J::str("reduce_generic")),
                ("modulus", J::str("17")),
                ("input", J::str("-3")),
            ]),
            "MalformedInteger",
        ),
        (
            J::obj([
                ("op", J::str("reduce_generic")),
                ("modulus", J::str("0")),
                ("input", J::str("1")),
            ]),
            "ZeroModulus",
        ),
        (
            J::obj([
                ("op", J::str("reduce_barrett")),
                ("modulus", J::str("17")),
                ("input", J::str("1")),
                ("base", J::Int(1)),
            ]),
            "InvalidBase",
        ),
        (
            J::obj([
                ("op", J::str("reduce_barrett")),
                ("modulus", J::str("17")),
                ("input", J::str("1")),
                ("base", J::Bool(true)),
            ]),
            "ExpectedInteger",
        ),
        (
            J::obj([
                ("op", J::str("reduce_barrett")),
                ("modulus", J::str("17")),
                ("input", J::str("1")),
                ("base", J::Int(8)),
                ("n", J::Int(0)),
            ]),
            "InputOutOfRange",
        ),
        (
            J::obj([
                ("op", J::str("reduce_montgomery")),
                ("modulus", J::str("17")),
                ("input", J::str("1")),
                ("radix_bits", J::Int(0)),
            ]),
            "InputOutOfRange",
        ),
        (
            J::obj([
                ("op", J::str("reduce_montgomery")),
                ("modulus", J::str("17")),
                ("input", J::str("1")),
                ("radix_bits", J::Bool(true)),
            ]),
            "ExpectedInteger",
        ),
        (
            J::obj([
                ("op", J::str("reduce_solinas")),
                ("modulus", J::str("17")),
                ("input", J::str("1")),
                ("max_terms", J::Int(0)),
            ]),
            "InputOutOfRange",
        ),
        (
            J::obj([
                ("op", J::str("reduce_pseudo_mersenne")),
                ("modulus", J::str("17")),
                ("input", J::str("1")),
                ("width", J::Int(0)),
            ]),
            "InputOutOfRange",
        ),
        (
            J::obj([
                ("op", J::str("identify_modulus")),
                ("modulus", J::str("17")),
                ("base", J::Int(8)),
            ]),
            "MissingField",
        ),
    ];
    for (req, code) in malformed_requests {
        assert_refusal_code(ma::execute_request(&req), code);
    }

    let base_doc = fixture_doc().clone();
    let mutate_fixture = |f: &dyn Fn(&mut J)| -> J {
        let mut d = base_doc.clone();
        f(&mut d);
        d
    };
    let bad_docs: Vec<(J, &str)> = vec![
        (
            mutate_fixture(&|d| {
                set_key(d, "schema", J::str("x"));
            }),
            "UnsupportedSchema",
        ),
        (
            mutate_fixture(&|d| {
                set_key(d, "cases", J::Arr(vec![]));
            }),
            "MalformedFixture",
        ),
        (
            mutate_fixture(&|d| {
                set_key(d, "extra", J::Int(1));
            }),
            "UnknownField",
        ),
        (
            mutate_fixture(&|d| {
                set_key(d, "description", J::str(""));
            }),
            "MalformedFixture",
        ),
        (
            mutate_fixture(&|d| {
                from_j_mut(d, "moduli").insert("pm127", J::str("01"));
            }),
            "MalformedInteger",
        ),
        (
            mutate_fixture(&|d| {
                from_j_arr_mut(from_j_mut(d, "cases"), 0).insert("modulus", J::str("nope"));
            }),
            "UnknownModulusReference",
        ),
        (
            mutate_fixture(&|d| {
                let first_id = field(from_j_arr_mut(from_j_mut(d, "cases"), 0), "id").clone();
                from_j_arr_mut(from_j_mut(d, "cases"), 1).insert("id", first_id);
            }),
            "DuplicateCaseId",
        ),
        (
            mutate_fixture(&|d| {
                from_j_arr_mut(from_j_mut(d, "cases"), 0)
                    .insert("expect", J::obj([("refused", J::Int(3))]));
            }),
            "MalformedFixture",
        ),
        (
            mutate_fixture(&|d| {
                from_j_arr_mut(from_j_mut(d, "cases"), 0).insert("extra", J::Int(1));
            }),
            "UnknownField",
        ),
        (
            mutate_fixture(&|d| {
                from_j_arr_mut(from_j_mut(d, "cases"), 0).insert("id", J::str("BadId"));
            }),
            "MalformedFixture",
        ),
    ];
    for (doc, code) in bad_docs {
        assert_refusal_code(ma::parse_fixture(&doc), code);
    }

    let d = mutate_fixture(&|doc| {
        for case in from_j_mut(doc, "cases").as_arr_mut().unwrap() {
            if case.get("id").and_then(J::as_str) == Some("pm_zero") {
                case.insert("expect", J::obj([("refused", J::str("ZeroInput"))]));
            }
        }
    });
    let parsed = ma::parse_fixture(&d).expect("parse fixture for expectation mismatch");
    let mut mismatch_code = None;
    for case in parsed.get("cases").and_then(J::as_arr).unwrap() {
        let dec = ma::decode_request(field(case, "request")).expect("decode case");
        match ma::build_case_entry(str_of(case, "id").as_str(), &dec, field(case, "expect")) {
            Ok(_) => {}
            Err(error) => {
                mismatch_code = Some(error.code);
                break;
            }
        }
    }
    assert_eq!(mismatch_code.as_deref(), Some("FixtureExpectationMismatch"));
}

#[test]
fn no_name_branching_fresh_moduli_and_proof_hygiene() {
    let root = repo_root();
    let source = fs::read_to_string(root.join("src/tools/modular_arith.rs")).unwrap();
    for value in fixture_doc()
        .get("moduli")
        .and_then(J::as_obj)
        .unwrap()
        .iter()
        .map(|(_, value)| value)
    {
        let text = big_dec(value).to_string();
        if text.len() >= 8 {
            assert!(
                !source.contains(&text),
                "modulus value {text} embedded in native source"
            );
        }
    }
    for case in fixture_doc().get("cases").and_then(J::as_arr).unwrap() {
        let id = str_of(case, "id");
        assert!(
            !source.contains(&id),
            "case id {id} embedded in native source"
        );
    }
    let lowered = source.to_lowercase();
    for forbidden in [
        "p384",
        "p521",
        "25519",
        "curve25519",
        "secp",
        "ed25519",
        "import subprocess",
        "import socket",
        "import urllib",
    ] {
        assert!(
            !lowered.contains(forbidden),
            "forbidden token {forbidden} in native source"
        );
    }

    let mut doc = fixture_doc().clone();
    let moduli_obj = doc.get("moduli").cloned().unwrap();
    let mut entries: Vec<(String, J)> = moduli_obj
        .as_obj()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut renamed = Vec::new();
    let mut mod_map: BTreeMap<String, String> = BTreeMap::new();
    for (i, (old_key, value)) in entries.into_iter().enumerate() {
        let new_key = format!("m{i}");
        mod_map.insert(old_key, new_key.clone());
        renamed.push((new_key, value));
    }
    set_key(&mut doc, "moduli", J::Obj(renamed));
    let mut renamed_cases = Vec::new();
    for case in doc.get("cases").and_then(J::as_arr).unwrap() {
        let mut case = case.clone();
        let old_mod = str_of(&case, "modulus");
        let new_mod = mod_map.get(&old_mod).expect("modulus map").clone();
        case.insert("modulus", J::str(new_mod));
        renamed_cases.push(case);
    }
    set_key(&mut doc, "cases", J::Arr(renamed_cases));
    let parsed = ma::parse_fixture(&doc).expect("renamed fixture parses");
    for (idx, case) in parsed
        .get("cases")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .enumerate()
    {
        let dec = ma::decode_request(field(case, "request")).expect("decode renamed");
        let entry = ma::build_case_entry(str_of(case, "id").as_str(), &dec, field(case, "expect"))
            .expect("build renamed entry");
        let original = at(field(report(), "cases"), idx);
        assert_eq!(
            entry.get("request").cloned(),
            original.get("request").cloned(),
            "request {idx}"
        );
        assert_eq!(
            entry.get("status").cloned(),
            original.get("status").cloned(),
            "status {idx}"
        );
        assert_eq!(
            entry.get("certificate").cloned(),
            original.get("certificate").cloned(),
            "certificate {idx}"
        );
        assert_eq!(
            entry.get("refusal").cloned(),
            original.get("refusal").cloned(),
            "refusal {idx}"
        );
    }
    let fresh_p = BigInt::from_u128(0x1F123BB5A5F7C001);
    assert_eq!(fresh_p.floor_mod(&BigInt::from_i64(2)), BigInt::one());
    for op in [
        "reduce_generic",
        "reduce_generic_binary",
        "invert_extended_euclid",
        "invert_binary_gcd",
    ] {
        let req = J::obj([
            ("op", J::str(op)),
            ("modulus", J::str(fresh_p.to_string())),
            ("input", J::str("2")),
        ]);
        let cert =
            ma::execute_request(&req).unwrap_or_else(|e| panic!("fresh {op} refused: {}", e.code));
        let dec = ma::decode_request(&req).expect("decode fresh");
        ma::verify_certificate(&dec, &cert)
            .unwrap_or_else(|e| panic!("fresh {op} verify refused: {}", e.code));
    }
    let log = root.join("research/axis-a/proof-consultations.jsonl");
    if log.exists() {
        let text = fs::read_to_string(&log).unwrap();
        assert!(text.lines().all(|line| line.is_empty()));
    }
}
