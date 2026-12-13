//! Constructive linear-combination certificate finder (T11.100.1).
//!
//! The rank test over the captured accumulator equations answers *whether* a
//! target identity (a per-round Montgomery recurrence, or the telescoped
//! quotient identity) is a rational linear consequence of the equations the
//! decoded code actually computes.  This module turns a successful rank test
//! into the certificate itself: exact rational elimination over
//! [`super::exact_int::ExactInt`] finds the `lambda` vector with
//!
//! ```text
//!     target = sum_i lambda_i * fact_i
//! ```
//!
//! and, when every `lambda_i` is an integer, renders the right-hand side as a
//! ring expression for the emitted tactic (`sum_i lambda_i * (lhs_i - rhs_i)`).
//! The kernel then needs only one instantiation of each fact plus ring
//! normalisation — no search.
//!
//! # Atoms and the recipe
//!
//! A [`LinearForm`] is a linear expression over named atoms (`val sum_s9`,
//! `bitval carry_s23`, `val (word_shl x_0 32)`, …).  The decoder contributes one
//! [`LinearForm`] per equation the code computes:
//!
//!  * a 64x64 product `x*y = 2^64*hi + lo` over the decoded `umulh`/`mul` words;
//!  * a shift `u*2^32 = 2^64*(u DIV 2^32) + 2^32*(u MOD 2^32)` over the decoded
//!    `lsr`/`lsl` results.
//!
//! Nothing here knows a modulus name, a curve, or a task id: the caller supplies
//! the atom rows the decoder produced and the target it wants certified.
//!
//! # Exactness
//!
//! All arithmetic is exact.  [`Fraction`] is a reduced `ExactInt` ratio with a
//! positive denominator; there is no floating point and no width limit, so a
//! certificate cannot accept an identity that only holds modulo a word.

use std::collections::BTreeMap;

use super::exact_int::ExactInt;

/// A reduced rational `num/den` with `den > 0`, both exact integers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fraction {
    num: ExactInt,
    den: ExactInt,
}

impl Default for Fraction {
    fn default() -> Self {
        Fraction::zero()
    }
}

impl Fraction {
    /// Zero.
    pub fn zero() -> Fraction {
        Fraction {
            num: ExactInt::zero(),
            den: ExactInt::one(),
        }
    }

    /// One.
    pub fn one() -> Fraction {
        Fraction {
            num: ExactInt::one(),
            den: ExactInt::one(),
        }
    }

    /// The integer `v`.
    pub fn from_i64(v: i64) -> Fraction {
        Fraction {
            num: ExactInt::from_i64(v),
            den: ExactInt::one(),
        }
    }

    /// The exact integer `v` as a rational.
    pub fn from_exact_int(v: ExactInt) -> Fraction {
        Fraction {
            num: v,
            den: ExactInt::one(),
        }
    }

    /// `num/den`, reduced; `None` when `den` is zero.
    pub fn new(num: ExactInt, den: ExactInt) -> Option<Fraction> {
        if den.is_zero() {
            return None;
        }
        // Normalise the denominator sign.
        let (num, den) = if den.is_negative() {
            (num.neg(), den.neg())
        } else {
            (num, den)
        };
        if num.is_zero() {
            return Some(Fraction::zero());
        }
        let g = num.gcd(&den);
        Some(Fraction {
            num: num.div_exact(&g).unwrap_or(num),
            den: den.div_exact(&g).unwrap_or(den),
        })
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    /// Whether the rational is an exact integer.
    pub fn is_integer(&self) -> bool {
        !self.num.is_zero() && self.den.is_one()
    }

    /// The integer value, or `None` when the rational is non-integral.
    pub fn to_integer(&self) -> Option<ExactInt> {
        if self.num.is_zero() {
            Some(ExactInt::zero())
        } else if self.den.is_one() {
            Some(self.num.clone())
        } else {
            None
        }
    }

    pub fn neg(&self) -> Fraction {
        Fraction {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }

    pub fn add(&self, other: &Fraction) -> Fraction {
        // a/b + c/d = (a*d + c*b)/(b*d)
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        Fraction::new(num, den).expect("nonzero denominator")
    }

    pub fn sub(&self, other: &Fraction) -> Fraction {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &Fraction) -> Fraction {
        Fraction::new(self.num.mul(&other.num), self.den.mul(&other.den))
            .expect("nonzero denominator")
    }

    /// `self / other`; `None` when `other` is zero.
    pub fn div(&self, other: &Fraction) -> Option<Fraction> {
        if other.is_zero() {
            return None;
        }
        Fraction::new(self.num.mul(&other.den), self.den.mul(&other.num))
    }
}

/// A linear expression `sum_i coeff_i * atom_i + constant = 0` over named atoms.
///
/// The constant is kept on the left; a fact `lhs = rhs` is the form
/// `lhs - rhs + 0 = 0`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinearForm {
    terms: BTreeMap<String, Fraction>,
    constant: Fraction,
}

impl LinearForm {
    pub fn zero() -> LinearForm {
        LinearForm::default()
    }

    /// Add `coeff * atom`.
    pub fn atom(&mut self, atom: &str, coeff: Fraction) {
        let e = self.terms.entry(atom.to_string()).or_default();
        *e = e.add(&coeff);
    }

    /// Add `coeff * atom` building a fresh form (builder style).
    pub fn with_atom(mut self, atom: &str, coeff: Fraction) -> LinearForm {
        self.atom(atom, coeff);
        self
    }

    /// Set the constant term.
    pub fn with_constant(mut self, constant: Fraction) -> LinearForm {
        self.constant = constant;
        self
    }

    pub fn constant(&self) -> &Fraction {
        &self.constant
    }

    pub fn coefficient(&self, atom: &str) -> Fraction {
        self.terms.get(atom).cloned().unwrap_or_default()
    }

    /// Every atom with a nonzero coefficient.
    pub fn atoms(&self) -> impl Iterator<Item = &String> {
        self.terms
            .iter()
            .filter(|(_, c)| !c.is_zero())
            .map(|(a, _)| a)
    }

    /// `self - other`.
    pub fn sub(&self, other: &LinearForm) -> LinearForm {
        let mut out = self.clone();
        for (atom, coeff) in &other.terms {
            out.atom(atom, coeff.neg());
        }
        out.constant = out.constant.sub(&other.constant);
        out
    }

    /// `scale * self`.
    pub fn scale(&self, scale: &Fraction) -> LinearForm {
        let mut out = LinearForm::zero();
        for (atom, coeff) in &self.terms {
            out.atom(atom, coeff.mul(scale));
        }
        out.constant = self.constant.mul(scale);
        out
    }

    pub fn is_zero(&self) -> bool {
        self.constant.is_zero() && self.terms.values().all(|c| c.is_zero())
    }

    /// The canonical atom order used by the rank test: sorted atom names with a
    /// reserved slot for the constant if any form carries one.
    fn ordered_atoms(forms: &[&LinearForm]) -> (Vec<String>, bool) {
        let mut atoms = Vec::new();
        let mut has_const = false;
        for form in forms {
            for atom in form.atoms() {
                atoms.push(atom.clone());
            }
            if !form.constant.is_zero() {
                has_const = true;
            }
        }
        atoms.sort();
        atoms.dedup();
        (atoms, has_const)
    }

    fn row(form: &LinearForm, atoms: &[String], include_const: bool) -> Vec<Fraction> {
        let mut row: Vec<Fraction> = atoms.iter().map(|a| form.coefficient(a)).collect();
        if include_const {
            row.push(form.constant.clone());
        }
        row
    }
}

/// The result of a certificate search.
#[derive(Clone, Debug)]
pub struct Certificate {
    /// `rank(facts)` over QQ.
    pub rank_facts: usize,
    /// `rank([facts; target])` over QQ.
    pub rank_with_target: usize,
    /// A rational `lambda` with `target = sum_i lambda_i * fact_i`, when the
    /// target lies in the span.
    pub rational_lambda: Option<Vec<Fraction>>,
    /// The integer `lambda`, when the target is in the span and every
    /// coefficient is integral.
    pub lambda: Option<Vec<ExactInt>>,
}

impl Certificate {
    /// Whether the target is a rational linear consequence of the facts.
    pub fn in_span(&self) -> bool {
        self.rank_facts == self.rank_with_target
    }

    /// Whether an integral certificate was found.
    pub fn is_certified(&self) -> bool {
        self.lambda.is_some()
    }
}

/// Compute the rank of `rows` over QQ, given the shared atom order.
#[allow(clippy::needless_range_loop)]
fn rank_rows(rows: &[Vec<Fraction>], width: usize) -> usize {
    let mut a: Vec<Vec<Fraction>> = rows.to_vec();
    let nrows = a.len();
    let mut rank = 0usize;
    for col in 0..width {
        let pivot = (rank..nrows).find(|&r| !a[r][col].is_zero());
        let Some(pivot) = pivot else { continue };
        a.swap(rank, pivot);
        let pv = a[rank][col].clone();
        for c in col..width {
            a[rank][c] = a[rank][c].div(&pv).expect("nonzero pivot");
        }
        for r in 0..nrows {
            if r != rank && !a[r][col].is_zero() {
                let factor = a[r][col].clone();
                for c in col..width {
                    let term = factor.mul(&a[rank][c]);
                    a[r][c] = a[r][c].sub(&term);
                }
            }
        }
        rank += 1;
        if rank == nrows {
            break;
        }
    }
    rank
}

/// Solve `mat * x = rhs` over QQ, returning the (free-variables-zero) solution
/// `x : len == ncols`, or `None` when the system is inconsistent.
#[allow(clippy::needless_range_loop)]
fn solve_linear(
    mut mat: Vec<Vec<Fraction>>,
    mut rhs: Vec<Fraction>,
    ncols: usize,
) -> Option<Vec<Fraction>> {
    let nrows = mat.len();
    let mut pivot_cols = Vec::new();
    let mut rank = 0usize;
    for col in 0..ncols {
        let pivot = (rank..nrows).find(|&r| !mat[r][col].is_zero());
        let Some(pivot) = pivot else { continue };
        mat.swap(rank, pivot);
        rhs.swap(rank, pivot);
        let pv = mat[rank][col].clone();
        for c in col..ncols {
            mat[rank][c] = mat[rank][c].div(&pv).expect("nonzero pivot");
        }
        rhs[rank] = rhs[rank].div(&pv).expect("nonzero pivot");
        for r in 0..nrows {
            if r != rank && !mat[r][col].is_zero() {
                let factor = mat[r][col].clone();
                for c in col..ncols {
                    let term = factor.mul(&mat[rank][c]);
                    mat[r][c] = mat[r][c].sub(&term);
                }
                let term = factor.mul(&rhs[rank]);
                rhs[r] = rhs[r].sub(&term);
            }
        }
        pivot_cols.push(col);
        rank += 1;
        if rank == nrows {
            break;
        }
    }
    // Consistency: a zero row with a nonzero right-hand side is a contradiction.
    for r in 0..nrows {
        if (0..ncols).all(|c| mat[r][c].is_zero()) && !rhs[r].is_zero() {
            return None;
        }
    }
    let mut x = vec![Fraction::zero(); ncols];
    for (row, &col) in pivot_cols.iter().enumerate() {
        x[col] = rhs[row].clone();
    }
    Some(x)
}

/// Search for a linear-combination certificate `target = sum_i lambda_i fact_i`.
///
/// The facts and the target are linear forms over the same atom space (the
/// constant is an extra column).  The result records the rank pair and, when
/// the target enters the span, the exact rational `lambda` and — if integral —
/// the integer certificate.
pub fn find_certificate(facts: &[LinearForm], target: &LinearForm) -> Certificate {
    let mut all: Vec<&LinearForm> = facts.iter().collect();
    all.push(target);
    let (atoms, include_const) = LinearForm::ordered_atoms(&all);
    let width = atoms.len() + usize::from(include_const);

    let fact_rows: Vec<Vec<Fraction>> = facts
        .iter()
        .map(|f| LinearForm::row(f, &atoms, include_const))
        .collect();
    let rank_facts = rank_rows(&fact_rows, width);

    let mut augmented = fact_rows.clone();
    augmented.push(LinearForm::row(target, &atoms, include_const));
    let rank_with_target = rank_rows(&augmented, width);

    let mut cert = Certificate {
        rank_facts,
        rank_with_target,
        rational_lambda: None,
        lambda: None,
    };
    if rank_facts != rank_with_target {
        return cert;
    }

    // Solve A^T lambda = e : for each atom (row), sum_i A[i][atom] lambda_i = target[atom].
    let nfacts = facts.len();
    let mut mat: Vec<Vec<Fraction>> = Vec::with_capacity(width);
    let mut rhs: Vec<Fraction> = Vec::with_capacity(width);
    for col in 0..width {
        let mut row = Vec::with_capacity(nfacts);
        for r in &fact_rows {
            row.push(r[col].clone());
        }
        mat.push(row);
        rhs.push(augmented[nfacts][col].clone());
    }
    let Some(lambda) = solve_linear(mat, rhs, nfacts) else {
        return cert;
    };
    let integral: Option<Vec<ExactInt>> = lambda.iter().map(Fraction::to_integer).collect();
    cert.lambda = integral;
    cert.rational_lambda = Some(lambda);
    cert
}

/// Render `sum_i lambda_i * (fact_i)` as an infix HOL ring expression.
///
/// `facts` are the HOL text of each fact's `lhs - rhs` (or any linear form);
/// the result is only produced for an integral certificate.  Negative
/// coefficients are rendered with binary `-`, so the expression is a plain ring
/// term that `REAL_POLY_CONV` / `REAL_RING` normalise without search.
pub fn render_combination(cert: &Certificate, facts: &[String]) -> Option<String> {
    let lambda = cert.lambda.as_ref()?;
    if lambda.len() != facts.len() {
        return None;
    }
    let mut out = String::new();
    let mut first = true;
    for (coeff, fact) in lambda.iter().zip(facts.iter()) {
        if coeff.is_zero() {
            continue;
        }
        let negative = coeff.is_negative();
        let magnitude = coeff.abs();
        if first {
            if negative {
                out.push('-');
            }
            first = false;
        } else if negative {
            out.push_str(" - ");
        } else {
            out.push_str(" + ");
        }
        out.push_str(&format!("({magnitude}) * ({fact})"));
    }
    if first {
        Some("0".to_string())
    } else {
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pow2(k: u32) -> ExactInt {
        let mut acc = ExactInt::one();
        let two = ExactInt::from_i64(2);
        for _ in 0..k {
            acc = acc.mul(&two);
        }
        acc
    }

    fn rat(v: i64) -> Fraction {
        Fraction::from_i64(v)
    }

    fn big(v: ExactInt) -> Fraction {
        Fraction::from_exact_int(v)
    }

    fn fact(terms: &[(&str, Fraction)]) -> LinearForm {
        let mut f = LinearForm::zero();
        for (atom, coeff) in terms {
            f.atom(atom, coeff.clone());
        }
        f
    }

    /// The private-corpus multiplier fold, n = 4, as decoded:
    /// product pins `T*h_i + d_i = u_i*C` and the borrow chain.  The telescoped
    /// relation is a rational — indeed integer — linear combination of exactly
    /// these equations.
    fn fold_facts(n: usize) -> (Vec<LinearForm>, LinearForm, ExactInt, ExactInt) {
        let t = pow2(64);
        let c = ExactInt::from_u128(0x1_0000_0009);
        let p = pow2(64 * n as u32).sub(&c);
        let tpow = |k: u32| big(pow2(64 * k));
        let mut facts = Vec::new();
        // product pins
        facts.push(fact(&[
            ("h0", tpow(1)),
            ("x0", rat(1)),
            ("u0", big(c.neg())),
        ]));
        for i in 1..n {
            facts.push(fact(&[
                (&format!("h{i}"), tpow(1)),
                (&format!("d{i}"), rat(1)),
                (&format!("u{i}"), big(c.neg())),
            ]));
        }
        // borrow chain: d_i = x_i - h_{i-1} - z_{i-1} + T*z_i
        facts.push(fact(&[
            ("d1", rat(1)),
            ("x1", rat(-1)),
            ("h0", rat(1)),
            ("z1", big(t.neg())),
        ]));
        for i in 1..n - 1 {
            facts.push(fact(&[
                (&format!("d{}", i + 1), rat(1)),
                (&format!("x{}", i + 1), rat(-1)),
                (&format!("h{i}"), rat(1)),
                (&format!("z{i}"), rat(1)),
                (&format!("z{}", i + 1), big(t.neg())),
            ]));
        }
        // r_0 = u_0 - h_{n-1} - z_{n-1} + T*z_n
        facts.push(fact(&[
            ("r0", rat(1)),
            ("u0", rat(-1)),
            (&format!("h{}", n - 1), rat(1)),
            (&format!("z{}", n - 1), rat(1)),
            (&format!("z{n}"), big(t.neg())),
        ]));
        for j in 1..n {
            facts.push(fact(&[
                (&format!("r{j}"), rat(1)),
                (&format!("u{j}"), rat(-1)),
                (&format!("z{}", n + j - 1), rat(1)),
                (&format!("z{}", n + j), big(t.neg())),
            ]));
        }
        // target: T^n * poly(r) - poly(x) - p*poly(u) - T^(2n)*z_{2n-1}
        let mut target = LinearForm::zero();
        let add_poly = |target: &mut LinearForm, prefix: &str, scale: Fraction| {
            for i in 0..n {
                target.atom(
                    &format!("{prefix}{i}"),
                    big(pow2(64 * i as u32)).mul(&scale),
                );
            }
        };
        add_poly(&mut target, "r", tpow(n as u32));
        add_poly(&mut target, "x", rat(-1));
        add_poly(&mut target, "u", big(p.neg()));
        target.atom(
            &format!("z{}", 2 * n - 1),
            big(pow2(64 * n as u32 * 2).neg()),
        );
        (facts, target, t, c)
    }

    #[test]
    fn per_round_identity_of_the_special_form_fold_is_certified() {
        // T11.100.1: the decoded round-0 identity of the multiplier fold
        //     B*P1' = P0 + u0*p + B^2*z1 ,   p = B^n - C
        // with P1' = d1 + B*x2 + ... + B^{n-1}*u0, is exactly
        //     B*f4 - f0,   f0: B*h0 + x0 - u0*C = 0,  f4: d1 - x1 + h0 - B*z1 = 0,
        // so lambda = [-1, B].  The product split is not needed: the decoded
        // `umulh`/`mul` words already enter f0 linearly, and the borrow carries
        // the terminal carry z1.
        for n in 4..=7u32 {
            let t = pow2(64);
            let c = ExactInt::from_u128(0x1_0000_0000 + 1); // sf32: C = 2^32 + 1
            let p = pow2(64 * n).sub(&c);
            let tpow = |k: u32| big(pow2(64 * k));
            let f0 = fact(&[("h0", tpow(1)), ("x0", rat(1)), ("u0", big(c.neg()))]);
            let f4 = fact(&[
                ("d1", rat(1)),
                ("x1", rat(-1)),
                ("h0", rat(1)),
                ("z1", big(t.neg())),
            ]);
            let mut target = LinearForm::zero();
            // B*d1 + B^2*x2 + ... + B^{n-1}*x_{n-1} + B^n*u0
            target.atom("d1", tpow(1));
            for i in 2..n {
                target.atom(&format!("x{i}"), tpow(i));
            }
            target.atom("u0", tpow(n));
            // - P0
            for i in 0..n {
                target.atom(&format!("x{i}"), tpow(i).neg());
            }
            // - u0*p ; - B^2*z1
            target.atom("u0", big(p.neg()));
            target.atom("z1", tpow(2).neg());
            let cert = find_certificate(&[f0, f4], &target);
            assert_eq!(cert.rank_facts, 2, "n={n}: two decoded facts");
            assert!(cert.in_span(), "n={n}: round identity in span");
            assert_eq!(
                cert.lambda.expect("integer lambda"),
                vec![ExactInt::from_i64(-1), pow2(64)],
                "n={n}: lambda = [-1, B]"
            );
        }
    }

    #[test]
    fn telescoped_recurrence_has_an_integer_certificate() {
        let (facts, target, t, _c) = fold_facts(4);
        let cert = find_certificate(&facts, &target);
        assert_eq!(cert.rank_facts, 11, "four products plus seven borrows");
        assert_eq!(cert.rank_with_target, cert.rank_facts, "target in span");
        assert!(cert.in_span());
        let lambda = cert.lambda.expect("integer lambda");
        assert_eq!(lambda.len(), 11);
        // lambda = [-1, -T, -T^2, -T^3, +T, +T^2, +T^3, +T^4, +T^5, +T^6, +T^7]
        let tp = |k: u32| pow2(64 * k);
        assert_eq!(lambda[0], ExactInt::from_i64(-1));
        assert_eq!(lambda[1], tp(1).neg());
        assert_eq!(lambda[2], tp(2).neg());
        assert_eq!(lambda[3], tp(3).neg());
        assert_eq!(lambda[4], tp(1));
        assert_eq!(lambda[7], tp(4));
        assert_eq!(lambda[10], tp(7));
        let _ = t;
    }

    #[test]
    fn dropping_the_terminal_carry_atom_drops_out_of_span() {
        // Remove the terminal carry from the target: it is the computed atom
        // (the final `sbc` borrow) whose retained equation makes the identity
        // linear.  Without it the rank rises by one.
        let (facts, mut target, _t, _c) = fold_facts(4);
        target.atom("z7", big(pow2(256)));
        let cert = find_certificate(&facts, &target);
        assert_eq!(cert.rank_facts, 11);
        assert_eq!(cert.rank_with_target, 12);
        assert!(!cert.in_span());
        assert!(cert.lambda.is_none());
    }

    #[test]
    fn shift_atom_completes_a_target_that_was_out_of_span() {
        // Without the DIV/MOD shift atom the target is out of span; adding
        // `x = T*hi + lo` (the `lsr`/`lsl` results) makes it linear.
        let k = pow2(32);
        let t = pow2(64);
        // lsl fact: shl = 2^32 * lo
        let lsl = fact(&[("shl", rat(1)), ("lo", big(k.neg()))]);
        let target = fact(&[("shl", rat(1)), ("x", big(k.neg())), ("hi", big(k.mul(&t)))]);
        let before = find_certificate(std::slice::from_ref(&lsl), &target);
        assert_eq!((before.rank_facts, before.rank_with_target), (1, 2));
        assert!(!before.in_span());
        // the shift decomposition of the operand: x = T*hi + lo
        let shift = fact(&[("x", rat(1)), ("hi", big(t.neg())), ("lo", rat(-1))]);
        let after = find_certificate(&[lsl, shift], &target);
        assert!(
            after.in_span(),
            "target enters the span once the atom is added"
        );
        let lambda = after.lambda.expect("integer certificate");
        // target = lsl - 2^32 * shift
        assert_eq!(lambda[0], ExactInt::one());
        assert_eq!(lambda[1], k.neg());
    }

    #[test]
    fn a_non_integral_solution_is_reported_but_not_certified() {
        // 2*fact = target  =>  lambda = 1/2, in span but not integral.
        let facts = vec![fact(&[("a", rat(2))])];
        let target = fact(&[("a", rat(1))]);
        let cert = find_certificate(&facts, &target);
        assert!(cert.in_span());
        assert!(cert.lambda.is_none(), "1/2 is not an integer");
        let rational = cert.rational_lambda.expect("rational lambda");
        assert_eq!(
            rational[0],
            Fraction::new(ExactInt::one(), ExactInt::from_i64(2)).unwrap()
        );
    }

    #[test]
    fn render_combination_uses_binary_minus_and_numerals() {
        let facts = vec![fact(&[("a", rat(1))]), fact(&[("b", rat(1))])];
        let target = fact(&[("a", rat(1)), ("b", rat(-1))]);
        let cert = find_certificate(&facts, &target);
        let lambda = cert.lambda.clone().expect("integer");
        assert_eq!(lambda, vec![ExactInt::one(), ExactInt::from_i64(-1)]);
        let text = render_combination(&cert, &["a".to_string(), "b".to_string()]).unwrap();
        assert_eq!(text, "(1) * (a) - (1) * (b)");
    }

    fn form(terms: Vec<(String, Fraction)>) -> LinearForm {
        let mut f = LinearForm::zero();
        for (atom, coeff) in terms {
            f.atom(&atom, coeff);
        }
        f
    }

    /// The private montmul corpus (XCII.589) as decoded.
    ///
    /// Facts: the schoolbook product rows (`prod_ij = B*hi_ij + lo_ij` and the
    /// two carried adds per term), the in-place Montgomery subtraction and
    /// addition chains (`q_i*C` split, `q_i` added at word n+i), and the net top
    /// word `sum_i (add carry_i - subtract borrow_i)`.
    ///
    /// Target: `B^n * t = a*b + p*q`, with
    /// `t = sum_{k<2n} T_k B^k + top*B^{2n}` (the low n words are zero),
    /// `a*b = sum_{i,j} prod_ij B^{i+j}`, and `q = sum_i q_i B^i`.  The
    /// `-p*q` term is `-sum_i q_i B^{n+i} + sum_i qprod_i B^i`: the second sum
    /// uses the product atom `qprod_i = q_i*C`, which is the decoded split, not
    /// a linear multiple of `q_i`.  That substitution is what makes the system
    /// linear.
    fn montmul_system(n: usize) -> (Vec<LinearForm>, LinearForm) {
        let bpow = |k: u32| big(pow2(64 * k));
        let bneg = |k: u32| big(pow2(64 * k).neg());
        let mut facts: Vec<LinearForm> = Vec::new();
        // Product buffer, initialised to zero.
        let mut pt: Vec<String> = (0..2 * n).map(|k| format!("t0_{k}")).collect();
        for name in &pt {
            facts.push(form(vec![(name.clone(), rat(1))]));
        }
        // Schoolbook product.
        for i in 0..n {
            let mut carry = format!("pcarry_{i}_0");
            facts.push(form(vec![(carry.clone(), rat(1))]));
            for j in 0..n {
                let k = i + j;
                let prod = format!("prod_{i}_{j}");
                let hi = format!("ph_{i}_{j}");
                let lo = format!("pl_{i}_{j}");
                // prod = B*hi + lo
                facts.push(form(vec![
                    (prod, rat(1)),
                    (hi.clone(), bneg(1)),
                    (lo.clone(), rat(-1)),
                ]));
                // B*ca + lo1 = lo + carry
                let lo1 = format!("plo1_{i}_{j}");
                let ca = format!("pca_{i}_{j}");
                facts.push(form(vec![
                    (ca.clone(), bpow(1)),
                    (lo1.clone(), rat(1)),
                    (lo, rat(-1)),
                    (carry.clone(), rat(-1)),
                ]));
                // B*cb + Tnew = lo1 + Told
                let cb = format!("pcb_{i}_{j}");
                let tnew = format!("pt_{i}_{j}");
                facts.push(form(vec![
                    (cb.clone(), bpow(1)),
                    (tnew.clone(), rat(1)),
                    (lo1, rat(-1)),
                    (pt[k].clone(), rat(-1)),
                ]));
                // carry_next = hi + ca + cb
                let next = format!("pcarry_{i}_{}", j + 1);
                facts.push(form(vec![
                    (next.clone(), rat(1)),
                    (hi, rat(-1)),
                    (ca, rat(-1)),
                    (cb, rat(-1)),
                ]));
                pt[k] = tnew;
                carry = next;
            }
            facts.push(form(vec![(pt[i + n].clone(), rat(1)), (carry, rat(-1))]));
        }
        // Reduction rounds.
        let mut state: Vec<Vec<String>> = Vec::with_capacity(n + 1);
        state.push(pt);
        let mut final_carries: Vec<String> = Vec::new();
        let mut final_borrows: Vec<String> = Vec::new();
        for r in 0..n {
            let i = r;
            let cur = state[r].clone();
            let q = format!("q_{i}");
            let qh = format!("qh_{i}");
            let qlo = format!("qlo_{i}");
            let qprod = format!("qprod_{i}");
            // qprod = B*qh + qlo ; pin qlo = cur_i.
            facts.push(form(vec![
                (qprod, rat(1)),
                (qh.clone(), bneg(1)),
                (qlo.clone(), rat(-1)),
            ]));
            facts.push(form(vec![(qlo.clone(), rat(1)), (cur[i].clone(), rat(-1))]));
            // Subtraction chain.
            let mut sub = cur.clone();
            let s_i = format!("sub_{i}_{i}");
            facts.push(form(vec![
                (cur[i].clone(), rat(1)),
                (qlo, rat(-1)),
                (s_i.clone(), rat(-1)),
            ]));
            sub[i] = s_i;
            let mut borrow = format!("borrow_{i}_{}", i + 1);
            let s_i1 = format!("sub_{i}_{}", i + 1);
            facts.push(form(vec![
                (cur[i + 1].clone(), rat(1)),
                (qh, rat(-1)),
                (s_i1.clone(), rat(-1)),
                (borrow.clone(), bpow(1)),
            ]));
            sub[i + 1] = s_i1;
            for k in i + 2..2 * n {
                let next = format!("borrow_{i}_{k}");
                let s = format!("sub_{i}_{k}");
                facts.push(form(vec![
                    (cur[k].clone(), rat(1)),
                    (s.clone(), rat(-1)),
                    (borrow, rat(-1)),
                    (next.clone(), bpow(1)),
                ]));
                sub[k] = s;
                borrow = next;
            }
            final_borrows.push(borrow);
            // Addition chain: q_i at word n+i.
            let mut add = sub.clone();
            let an = format!("add_{i}_{}", n + i);
            let c0 = format!("acarry_{i}_{}", n + i);
            facts.push(form(vec![
                (c0.clone(), bpow(1)),
                (an.clone(), rat(1)),
                (sub[n + i].clone(), rat(-1)),
                (q, rat(-1)),
            ]));
            add[n + i] = an;
            let mut carry = c0;
            for k in n + i + 1..2 * n {
                let an = format!("add_{i}_{k}");
                let c = format!("acarry_{i}_{k}");
                facts.push(form(vec![
                    (c.clone(), bpow(1)),
                    (an.clone(), rat(1)),
                    (sub[k].clone(), rat(-1)),
                    (carry, rat(-1)),
                ]));
                add[k] = an;
                carry = c;
            }
            final_carries.push(carry);
            state.push(add);
        }
        // Target.
        let last = state[n].clone();
        let mut target = LinearForm::zero();
        for (k, atom) in last.iter().enumerate() {
            target.atom(atom, bpow(k as u32));
        }
        for c in &final_carries {
            target.atom(c, bpow(2 * n as u32));
        }
        for b in &final_borrows {
            target.atom(b, bneg(2 * n as u32));
        }
        for i in 0..n {
            for j in 0..n {
                target.atom(&format!("prod_{i}_{j}"), bneg((i + j) as u32));
            }
        }
        for i in 0..n {
            target.atom(&format!("q_{i}"), bneg((n + i) as u32));
            target.atom(&format!("qprod_{i}"), bpow(i as u32));
        }
        (facts, target)
    }

    #[test]
    fn the_montmul_product_reduction_telescope_is_an_integer_certificate() {
        let n = 4;
        let (facts, target) = montmul_system(n);
        let cert = find_certificate(&facts, &target);
        assert_eq!(
            cert.rank_facts, cert.rank_with_target,
            "the montmul target must enter the fact span"
        );
        assert!(cert.in_span());
        let lambda = cert.lambda.clone().expect("integer lambda");
        // Reconstruct the target exactly: sum_i lambda_i * fact_i.
        let mut reconstructed = LinearForm::zero();
        for (coeff, f) in lambda.iter().zip(facts.iter()) {
            let scaled = f.scale(&Fraction::from_exact_int(coeff.clone()));
            reconstructed = reconstructed.sub(&scaled.scale(&Fraction::from_i64(-1)));
        }
        let mut atom_names: Vec<String> = reconstructed.atoms().cloned().collect();
        atom_names.extend(target.atoms().cloned());
        atom_names.sort();
        atom_names.dedup();
        for atom in &atom_names {
            assert_eq!(
                reconstructed.coefficient(atom),
                target.coefficient(atom),
                "coefficient of {atom}"
            );
        }
        assert_eq!(reconstructed.constant(), target.constant());
        // The terminal borrow/carry rows are load-bearing: dropping the net top
        // words makes the target leave the span.
        let (mut without_top, target2) = montmul_system(n);
        without_top.retain(|f| {
            f.atoms().all(|a| {
                !(a.starts_with("acarry_") && a.ends_with(&format!("_{}", 2 * n - 1)))
                    && !(a.starts_with("borrow_") && a.ends_with(&format!("_{}", 2 * n - 1)))
            })
        });
        let missing = find_certificate(&without_top, &target2);
        assert!(
            !missing.in_span(),
            "dropping the net-top rows must leave the target out of span"
        );
    }

    #[test]
    fn certificate_reproduces_the_target_exactly() {
        // A direct algebraic check of the finder on a random-ish small system.
        let facts = vec![
            fact(&[("x", rat(3)), ("y", rat(2))]),
            fact(&[("y", rat(5)), ("z", rat(-1))]),
        ];
        // target = 3*fact0 + 4*fact1 = 9x + 6y + 20y - 4z = 9x + 26y - 4z
        let target = fact(&[("x", rat(9)), ("y", rat(26)), ("z", rat(-4))]);
        let cert = find_certificate(&facts, &target);
        assert_eq!(
            cert.lambda.expect("integer"),
            vec![ExactInt::from_i64(3), ExactInt::from_i64(4)]
        );
    }
}
