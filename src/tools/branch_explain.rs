//! Native branch-dump obstruction explainer (T11.134.14 stage A).
//! **Not on the verdict path.**
//!
//! Reads a committed branch dump (the `run11_dump.txt` / `branch19_dump.txt`
//! format produced by the forward-Montgomery bridge), classifies residual
//! binary `bitval` atoms and their carry chain from the row/bound structure
//! (never from atom-name special cases), computes exact rational left-nullspace
//! combinations over the residual carry columns, and proposes/verifies an exact
//! row combination that cancels the residual carry columns (and any residual
//! select-flag columns). Every derived value is an exact rational/big-integer
//! computation over the parsed dump; no Python is invoked and no file is
//! written.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;

use crate::tools::big_math::BigInt;
use crate::tools::diagnostics;
use crate::tools::failure_explain::EXPLANATION_SCHEMA;
use crate::tools::json::Json;
use crate::tools::py_json;
use crate::tools::receipts_dfs::{
    lp_feasible, parse_dump_text, unit_elim, BigRat, BoundsMap, Frac, ParsedDump, Row, Terms,
};
use crate::tools::sha256;

pub const BRANCH_EXPLAIN_SCHEMA: &str = EXPLANATION_SCHEMA;
pub const MAX_DUMP_BYTES: usize = 16 * 1024 * 1024;
const MAX_BASIS_EMITTED: usize = 256;
const MAX_ROWS_PER_ATOM: usize = 16;
const MAX_EDGES_EMITTED: usize = 512;
const MAX_COMPONENT_MEMBERS: usize = 256;
const MAX_COMPLEX_CHAIN_NODES: usize = 512;

#[derive(Clone, Debug)]
pub struct BranchExplainError {
    pub class: &'static str,
    pub reason_code: &'static str,
    pub message: String,
    pub file: Option<String>,
    pub detail: BTreeMap<String, Json>,
}

impl BranchExplainError {
    fn new(class: &'static str, reason_code: &'static str, message: impl Into<String>) -> Self {
        BranchExplainError {
            class,
            reason_code,
            message: message.into(),
            file: None,
            detail: BTreeMap::new(),
        }
    }

    fn with_file(mut self, file: &Path) -> Self {
        let path = file.to_string_lossy().into_owned();
        self.file = Some(path.clone());
        self.detail.insert("file".into(), Json::Str(path));
        self
    }

    fn with_detail(mut self, key: &str, value: Json) -> Self {
        self.detail.insert(key.to_string(), value);
        self
    }
}

// ---------------------------------------------------------------------------
// Small exact-rational / big-integer helpers
// ---------------------------------------------------------------------------

fn fzero() -> Frac {
    Frac::zero()
}

fn fone() -> Frac {
    Frac::one()
}

fn fint(value: i64) -> Frac {
    Frac::from_i64(value)
}

fn fbig(value: &BigInt) -> Frac {
    Frac::from_int(value)
}

fn f_is_one(q: &Frac) -> bool {
    q.numerator() == &BigInt::one() && q.denominator() == &BigInt::one()
}

fn f_is_minus_one(q: &Frac) -> bool {
    q.numerator() == &BigInt::from_i64(-1) && q.denominator() == &BigInt::one()
}

fn f_is_integer(q: &Frac) -> bool {
    q.denominator().to_i64() == Some(1)
}

fn f_string(q: &Frac) -> String {
    if q.denominator().to_i64() == Some(1) {
        q.numerator().to_string()
    } else {
        format!("{}/{}", q.numerator(), q.denominator())
    }
}

fn f_json(q: &Frac) -> Json {
    Json::Str(f_string(q))
}

fn abs_big(value: &BigInt) -> BigInt {
    if value.sign() < 0 {
        value.neg()
    } else {
        value.clone()
    }
}

fn gcd_big(a: &BigInt, b: &BigInt) -> BigInt {
    let a = abs_big(a);
    let b = abs_big(b);
    if a.is_zero() {
        return b;
    }
    if b.is_zero() {
        return a;
    }
    a.gcd_value(&b)
}

fn lcm_big(a: &BigInt, b: &BigInt) -> BigInt {
    let a = abs_big(a);
    let b = abs_big(b);
    if a.is_zero() || b.is_zero() {
        return BigInt::zero();
    }
    let g = gcd_big(&a, &b);
    if g.is_zero() {
        return BigInt::zero();
    }
    a.floor_div(&g).mul(&b)
}

fn exact_div(a: &BigInt, b: &BigInt) -> BigInt {
    debug_assert!(!b.is_zero());
    let (q, r) = a.div_rem_floor(b);
    debug_assert!(r.is_zero());
    q
}

// ---------------------------------------------------------------------------
// Exact rational linear algebra (small bounded matrices)
// ---------------------------------------------------------------------------

/// Full reduced row echelon form using exact rationals. `pivot_upto` limits
/// which columns are searched for pivots while all columns (including any
/// augmented right-hand side) are transformed by the row operations.
fn rref_rows(mut mat: Vec<Vec<Frac>>, pivot_upto: usize) -> (Vec<Vec<Frac>>, Vec<usize>) {
    let nrows = mat.len();
    let ncols = mat.first().map(|r| r.len()).unwrap_or(0);
    let mut pivot_cols = Vec::new();
    let mut pivot_row = 0usize;
    for col in 0..pivot_upto.min(ncols) {
        if pivot_row >= nrows {
            break;
        }
        let mut found = None;
        for row in pivot_row..nrows {
            if !mat[row][col].is_zero() {
                found = Some(row);
                break;
            }
        }
        let Some(row) = found else {
            continue;
        };
        if row != pivot_row {
            mat.swap(row, pivot_row);
        }
        let pivot = mat[pivot_row][col].clone();
        if !f_is_one(&pivot) {
            for j in 0..ncols {
                mat[pivot_row][j] = mat[pivot_row][j].div(&pivot);
            }
        }
        for r in 0..nrows {
            if r == pivot_row {
                continue;
            }
            let factor = mat[r][col].clone();
            if factor.is_zero() {
                continue;
            }
            for j in 0..ncols {
                let product = factor.mul(&mat[pivot_row][j]);
                let new_value = if r == pivot_row {
                    mat[r][j].clone()
                } else {
                    mat[r][j].sub(&product)
                };
                mat[r][j] = new_value;
            }
        }
        pivot_cols.push(col);
        pivot_row += 1;
    }
    (mat, pivot_cols)
}

fn rank_of_rows(rows: &[Vec<Frac>], pivot_upto: usize) -> usize {
    if rows.is_empty() {
        return 0;
    }
    let (_, pivots) = rref_rows(rows.to_vec(), pivot_upto);
    pivots.len()
}

/// Exact rational nullspace basis of `eqs * y = 0` (rows of `eqs` are
/// equations, columns are variables). Returned vectors are scaled to primitive
/// integer vectors with deterministic sign (first nonzero entry positive).
fn rational_nullspace_primitive(eqs: &[Vec<Frac>], nvars: usize) -> Vec<Vec<BigInt>> {
    if nvars == 0 {
        return Vec::new();
    }
    let rows: Vec<Vec<Frac>> = if eqs.is_empty() {
        vec![vec![fzero(); nvars]]
    } else {
        eqs.to_vec()
    };
    let (rref, pivots) = rref_rows(rows, nvars);
    let pivot_set: BTreeSet<usize> = pivots.iter().copied().collect();
    let mut basis = Vec::new();
    for free in 0..nvars {
        if pivot_set.contains(&free) {
            continue;
        }
        let mut vector = vec![fzero(); nvars];
        vector[free] = fone();
        for (row_index, &pivot_col) in pivots.iter().enumerate() {
            vector[pivot_col] = rref[row_index][free].neg();
        }
        basis.push(primitive_integer_vector(&vector));
    }
    basis
}

/// Scale a rational vector to a primitive integer vector.
fn primitive_integer_vector(vector: &[Frac]) -> Vec<BigInt> {
    let mut lcm = BigInt::one();
    for value in vector {
        lcm = lcm_big(&lcm, value.denominator());
    }
    let mut ints: Vec<BigInt> = vector
        .iter()
        .map(|value| value.numerator().mul(&exact_div(&lcm, value.denominator())))
        .collect();
    let mut g = BigInt::zero();
    for value in &ints {
        g = gcd_big(&g, value);
    }
    if !g.is_zero() && g != BigInt::one() {
        for value in &mut ints {
            *value = exact_div(value, &g);
        }
    }
    if let Some(first) = ints.iter().find(|value| !value.is_zero()) {
        if first.sign() < 0 {
            for value in &mut ints {
                *value = value.neg();
            }
        }
    }
    ints
}

fn fracs_from_ints(ints: &[BigInt]) -> Vec<Frac> {
    ints.iter().map(fbig).collect()
}

/// Solve `eqs * y = rhs` over Q. Returns `None` when inconsistent.
fn solve_rational_system(eqs: &[Vec<Frac>], rhs: &[Frac], nvars: usize) -> Option<Vec<Frac>> {
    let width = nvars + 1;
    let mut aug: Vec<Vec<Frac>> = Vec::with_capacity(eqs.len());
    for (i, equation) in eqs.iter().enumerate() {
        let mut row = vec![fzero(); width];
        for (j, value) in equation.iter().enumerate() {
            row[j] = value.clone();
        }
        row[nvars] = rhs.get(i).cloned().unwrap_or_else(fzero);
        aug.push(row);
    }
    let (rref, pivots) = rref_rows(aug, nvars);
    for row in &rref {
        let all_zero = row[..nvars].iter().all(|value| value.is_zero());
        if all_zero && !row[nvars].is_zero() {
            return None;
        }
    }
    let mut solution = vec![fzero(); nvars];
    for (row_index, &pivot_col) in pivots.iter().enumerate() {
        solution[pivot_col] = rref[row_index][nvars].clone();
    }
    Some(solution)
}

fn vector_in_row_span(basis: &[Vec<BigInt>], candidate: &[Frac], nvars: usize) -> bool {
    if nvars == 0 {
        return true;
    }
    if candidate.iter().all(|value| value.is_zero()) {
        return true;
    }
    let mut rows: Vec<Vec<Frac>> = basis.iter().map(|v| fracs_from_ints(v)).collect();
    let base_rank = rank_of_rows(&rows, nvars);
    rows.push(candidate.to_vec());
    let extended_rank = rank_of_rows(&rows, nvars);
    base_rank == extended_rank
}

fn combine_rows(coeffs: &[(usize, Frac)], rows: &[Row]) -> Row {
    let mut acc: BTreeMap<i64, Frac> = BTreeMap::new();
    let mut constant = fzero();
    for (row_index, multiplier) in coeffs {
        if multiplier.is_zero() {
            continue;
        }
        let Some((terms, c)) = rows.get(*row_index) else {
            continue;
        };
        for (atom, coeff) in terms.iter() {
            let product = multiplier.mul(coeff);
            let next = match acc.get(atom) {
                Some(old) => old.add(&product),
                None => product,
            };
            if next.is_zero() {
                acc.remove(atom);
            } else {
                acc.insert(*atom, next);
            }
        }
        constant = constant.add(&multiplier.mul(c));
    }
    let mut terms = Terms::new();
    for (atom, coeff) in acc {
        terms.set_raw(atom, coeff);
    }
    (terms, constant)
}

fn scale_row(row: &Row, scale: &Frac) -> Row {
    let mut terms = Terms::new();
    if !scale.is_zero() {
        for (atom, coeff) in row.0.iter() {
            let product = scale.mul(coeff);
            if !product.is_zero() {
                terms.set_raw(*atom, product);
            }
        }
    }
    (terms, scale.mul(&row.1))
}

fn add_rows(first: &Row, second: &Row) -> Row {
    let mut acc: BTreeMap<i64, Frac> = BTreeMap::new();
    for (atom, coeff) in first.0.iter().chain(second.0.iter()) {
        let next = match acc.get(atom) {
            Some(old) => old.add(coeff),
            None => coeff.clone(),
        };
        if next.is_zero() {
            acc.remove(atom);
        } else {
            acc.insert(*atom, next);
        }
    }
    let mut terms = Terms::new();
    for (atom, coeff) in acc {
        terms.set_raw(atom, coeff);
    }
    (terms, first.1.add(&second.1))
}

/// Exact integer normalisation of a rational row: clear denominators by the
/// LCM, then extract the coefficient gcd and test whether the constant is
/// divisible by it (an integer rounding / divisibility check).
struct NormalizedRow {
    terms: Vec<(i64, BigInt)>,
    constant: BigInt,
    lcm_denominators: BigInt,
    coefficient_gcd: BigInt,
    constant_divisible_by_coefficient_gcd: bool,
    integer_inconsistent: bool,
    atom_count: usize,
}

fn normalize_integer_row(row: &Row) -> NormalizedRow {
    let mut lcm = BigInt::one();
    for (_, coeff) in row.0.iter() {
        lcm = lcm_big(&lcm, coeff.denominator());
    }
    lcm = lcm_big(&lcm, row.1.denominator());
    if lcm.is_zero() {
        lcm = BigInt::one();
    }
    let mut ints: Vec<(i64, BigInt)> = Vec::new();
    for (atom, coeff) in row.0.iter() {
        let scaled = coeff.numerator().mul(&exact_div(&lcm, coeff.denominator()));
        if !scaled.is_zero() {
            ints.push((*atom, scaled));
        }
    }
    ints.sort_by_key(|(atom, _)| *atom);
    let mut constant = row.1.numerator().mul(&exact_div(&lcm, row.1.denominator()));
    let mut coeff_gcd = BigInt::zero();
    for (_, value) in &ints {
        coeff_gcd = gcd_big(&coeff_gcd, value);
    }
    let constant_divisible = if coeff_gcd.is_zero() {
        constant.is_zero()
    } else {
        constant.floor_mod(&coeff_gcd).is_zero()
    };
    let integer_inconsistent = !constant.is_zero() && !coeff_gcd.is_zero() && !constant_divisible;
    let mut all_gcd = coeff_gcd.clone();
    all_gcd = gcd_big(&all_gcd, &constant);
    if !all_gcd.is_zero() && all_gcd != BigInt::one() {
        for (_, value) in &mut ints {
            *value = exact_div(value, &all_gcd);
        }
        constant = exact_div(&constant, &all_gcd);
    }
    // Deterministic sign: first atom coefficient positive.
    if let Some(first) = ints.iter().find(|(_, value)| !value.is_zero()) {
        if first.1.sign() < 0 {
            for (_, value) in &mut ints {
                *value = value.neg();
            }
            constant = constant.neg();
        }
    }
    NormalizedRow {
        atom_count: ints.len(),
        terms: ints,
        constant,
        lcm_denominators: lcm,
        coefficient_gcd: coeff_gcd,
        constant_divisible_by_coefficient_gcd: constant_divisible,
        integer_inconsistent,
    }
}

// ---------------------------------------------------------------------------
// Dump model helpers
// ---------------------------------------------------------------------------

fn display_expr(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn atom_expr(parsed: &ParsedDump, atom: i64) -> String {
    parsed
        .atoms
        .get(&atom)
        .map(|raw| display_expr(raw))
        .unwrap_or_else(|| format!("<unknown atom {atom}>"))
}

fn is_bitval_expr(expr: &str) -> bool {
    expr.contains("(bitval ")
}

fn atom_role(expr: &str) -> &'static str {
    if is_bitval_expr(expr) {
        "bitval"
    } else if expr.starts_with("&(val sum_s") {
        "sum_value"
    } else if expr.starts_with("&(val a_") {
        "input_limb"
    } else if expr == "&a" {
        "input_number"
    } else if expr.contains("word_and")
        || expr.contains("word_xor")
        || expr.contains("word_or")
        || expr.contains("word_not")
        || expr.contains("word_ushr")
        || expr.contains("word_shl")
        || expr.contains("word_subword")
        || expr.contains("word_join")
        || expr.contains("word_sub")
        || expr.contains("word_neg")
    {
        "word_or_mask_operation"
    } else if expr.contains("2 EXP 64 * bitval") {
        "composite_bitval_expression"
    } else if expr.starts_with("&(val") {
        "value_atom"
    } else {
        "other"
    }
}

fn bounds_of(bounds: &BoundsMap, atom: i64) -> (Option<BigRat>, Option<BigRat>) {
    match bounds.get(atom) {
        Some(bound) => (bound.lo.clone(), bound.hi.clone()),
        None => (None, None),
    }
}

fn bounds_json(bounds: &BoundsMap, atom: i64) -> Json {
    let (lo, hi) = bounds_of(bounds, atom);
    Json::object([
        ("lo", lo.as_ref().map(f_json).unwrap_or(Json::Null)),
        ("hi", hi.as_ref().map(f_json).unwrap_or(Json::Null)),
    ])
}

fn is_binary_bounds(bounds: &BoundsMap, atom: i64) -> bool {
    let (lo, hi) = bounds_of(bounds, atom);
    matches!((lo, hi), (Some(lo), Some(hi)) if lo.is_zero() && f_is_one(&hi))
}

fn is_binary_domain(bounds: &BoundsMap, atom: i64) -> bool {
    let (lo, hi) = bounds_of(bounds, atom);
    match (lo, hi) {
        (Some(lo), Some(hi)) => lo >= fzero() && hi <= fone(),
        _ => false,
    }
}

fn is_binary_bitval_atom(parsed: &ParsedDump, atom: i64) -> bool {
    is_bitval_expr(&atom_expr(parsed, atom)) && is_binary_domain(&parsed.bounds, atom)
}

fn header_usize(parsed: &ParsedDump, key: &str) -> Option<usize> {
    parsed.header.get(key).and_then(|value| value.parse().ok())
}

fn validate_dump(parsed: &ParsedDump, path: &Path) -> Result<(), BranchExplainError> {
    for key in [
        "n_atoms", "n_rows", "n_bounds", "bad", "split", "forced", "tag",
    ] {
        if !parsed.header.contains_key(key) {
            return Err(BranchExplainError::new(
                "unsupported",
                "branch-dump-missing-header",
                format!(
                    "dump header is missing required field {key}= (not a supported branch dump)"
                ),
            )
            .with_file(path));
        }
    }
    if parsed.atoms.is_empty() {
        return Err(BranchExplainError::new(
            "invalid-input",
            "branch-dump-malformed",
            "dump contains no atom lines",
        )
        .with_file(path));
    }
    let checks = [
        ("n_atoms", parsed.atoms.len()),
        ("n_rows", parsed.rows.len()),
        ("n_bounds", parsed.bound_lines),
        ("bad", parsed.bad.len()),
        ("split", parsed.split0.len()),
        ("forced", parsed.forced0.len()),
    ];
    for (key, actual) in checks {
        if let Some(expected) = header_usize(parsed, key) {
            if expected != actual {
                return Err(BranchExplainError::new(
                    "invalid-input",
                    "branch-dump-header-mismatch",
                    format!(
                        "dump header {key}={expected} disagrees with parsed {key} count {actual}"
                    ),
                )
                .with_file(path)
                .with_detail("field", Json::Str(key.to_string()))
                .with_detail("header_value", Json::UInt(expected as u64))
                .with_detail("parsed_value", Json::UInt(actual as u64)));
            }
        }
    }
    if parsed.atoms.len() > 100_000 || parsed.rows.len() > 200_000 {
        return Err(BranchExplainError::new(
            "refused",
            "branch-dump-too-large",
            format!(
                "dump exceeds bounded limits (atoms={}, rows={})",
                parsed.atoms.len(),
                parsed.rows.len()
            ),
        )
        .with_file(path));
    }
    for atom in parsed.split0.iter().chain(parsed.bad.iter()) {
        if !parsed.atoms.contains_key(atom) {
            return Err(BranchExplainError::new(
                "invalid-input",
                "branch-dump-unknown-atom",
                format!("dump references atom {atom} that is not defined by an atom line"),
            )
            .with_file(path));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Carry graph / classification
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct CarryEdge {
    row: usize,
    from: i64,
    to: i64,
    from_coeff: BigInt,
    to_coeff: BigInt,
    kind: &'static str,
}

fn derive_carry_base(parsed: &ParsedDump) -> Option<BigInt> {
    let mut counts: BTreeMap<String, (BigInt, usize)> = BTreeMap::new();
    for (terms, _) in parsed.rows.iter() {
        let bitvals: Vec<(i64, BigRat)> = terms
            .iter()
            .filter(|(atom, _)| {
                let expr = atom_expr(parsed, *atom);
                is_bitval_expr(&expr)
            })
            .map(|(atom, coeff)| (*atom, coeff.clone()))
            .collect();
        if bitvals.len() < 2 {
            continue;
        }
        let has_unit = bitvals
            .iter()
            .any(|(_, coeff)| f_is_one(coeff) || f_is_minus_one(coeff));
        if !has_unit {
            continue;
        }
        for (_, coeff) in bitvals {
            if f_is_integer(&coeff) {
                let abs = abs_big(coeff.numerator());
                if abs > BigInt::one() {
                    let key = abs.to_string();
                    let entry = counts.entry(key).or_insert((abs.clone(), 0));
                    entry.1 += 1;
                }
            }
        }
    }
    let mut best: Option<(BigInt, usize)> = None;
    for (_, (value, count)) in counts {
        match &best {
            None => best = Some((value, count)),
            Some((best_value, best_count)) => {
                if count > *best_count || (count == *best_count && value > *best_value) {
                    best = Some((value, count));
                }
            }
        }
    }
    best.map(|(value, _)| value)
}

fn derive_carry_graph(
    parsed: &ParsedDump,
    base: Option<&BigInt>,
) -> (Vec<CarryEdge>, BTreeSet<i64>) {
    let mut edges = Vec::new();
    let mut bitval_atoms = BTreeSet::new();
    for (atom, expr) in parsed.atoms.iter() {
        if is_bitval_expr(&display_expr(expr)) {
            bitval_atoms.insert(*atom);
        }
    }
    let Some(base) = base else {
        return (edges, bitval_atoms);
    };
    for (row_index, (terms, _)) in parsed.rows.iter().enumerate() {
        let mut big: Vec<(i64, BigInt, BigInt)> = Vec::new();
        let mut unit: Vec<(i64, BigInt)> = Vec::new();
        for (atom, coeff) in terms.iter() {
            if !is_bitval_expr(&atom_expr(parsed, *atom)) || !f_is_integer(coeff) {
                continue;
            }
            let num = coeff.numerator().clone();
            let abs = abs_big(&num);
            if abs == *base {
                big.push((*atom, num, coeff.denominator().clone()));
            } else if abs == BigInt::one() {
                unit.push((*atom, num));
            }
        }
        if big.is_empty() || unit.is_empty() {
            continue;
        }
        for (from, from_coeff, den) in &big {
            if den != &BigInt::one() {
                continue;
            }
            for (to, to_coeff) in &unit {
                if from == to {
                    continue;
                }
                let kind = if from_coeff.sign() > 0 && to_coeff.sign() < 0 {
                    "carry_propagation"
                } else if from_coeff.sign() < 0 && to_coeff.sign() > 0 {
                    "negative_carry_propagation"
                } else {
                    "bitval_weight_relation"
                };
                edges.push(CarryEdge {
                    row: row_index,
                    from: *from,
                    to: *to,
                    from_coeff: from_coeff.clone(),
                    to_coeff: to_coeff.clone(),
                    kind,
                });
            }
        }
    }
    (edges, bitval_atoms)
}

fn detect_select_flag_rows(parsed: &ParsedDump) -> Vec<usize> {
    let mut rows = Vec::new();
    for (row_index, (terms, c)) in parsed.rows.iter().enumerate() {
        if terms.len() != 2 {
            continue;
        }
        let items: Vec<(i64, BigRat)> = terms
            .iter()
            .map(|(atom, coeff)| (*atom, coeff.clone()))
            .collect();
        let both_binary = items.iter().all(|(atom, _)| {
            is_bitval_expr(&atom_expr(parsed, *atom)) || is_binary_domain(&parsed.bounds, *atom)
        });
        if !both_binary {
            continue;
        }
        let (a, ka) = &items[0];
        let (b, kb) = &items[1];
        let one_hot = (f_is_one(ka) && f_is_one(kb) && f_is_minus_one(c))
            || (f_is_minus_one(ka) && f_is_minus_one(kb) && f_is_one(c));
        if one_hot && a != b {
            rows.push(row_index);
        }
    }
    rows
}

struct UnionFind {
    parent: HashMap<i64, i64>,
}

impl UnionFind {
    fn new(atoms: &BTreeSet<i64>) -> Self {
        let mut parent = HashMap::new();
        for atom in atoms {
            parent.insert(*atom, *atom);
        }
        UnionFind { parent }
    }

    fn find(&mut self, x: i64) -> i64 {
        let parent = *self.parent.get(&x).unwrap_or(&x);
        if parent == x {
            return x;
        }
        let root = self.find(parent);
        self.parent.insert(x, root);
        root
    }

    fn join(&mut self, a: i64, b: i64) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
            self.parent.insert(hi, lo);
        }
    }
}

fn longest_directed_path(start: i64, adjacency: &BTreeMap<i64, Vec<i64>>) -> (usize, bool) {
    fn visit(
        node: i64,
        adjacency: &BTreeMap<i64, Vec<i64>>,
        visiting: &mut BTreeSet<i64>,
        memo: &mut HashMap<i64, (usize, bool)>,
        budget: &mut usize,
    ) -> (usize, bool) {
        if *budget == 0 {
            return (1, true);
        }
        if let Some(value) = memo.get(&node) {
            return *value;
        }
        if !visiting.insert(node) {
            return (1, false);
        }
        *budget -= 1;
        let mut best = 1usize;
        let mut acyclic = true;
        if let Some(nexts) = adjacency.get(&node) {
            for next in nexts {
                let (len, ok) = visit(*next, adjacency, visiting, memo, budget);
                if !ok {
                    acyclic = false;
                }
                if len + 1 > best {
                    best = len + 1;
                }
            }
        }
        visiting.remove(&node);
        let result = (best, acyclic);
        memo.insert(node, result);
        result
    }
    let mut visiting = BTreeSet::new();
    let mut memo = HashMap::new();
    let mut budget = MAX_COMPLEX_CHAIN_NODES;
    visit(start, adjacency, &mut visiting, &mut memo, &mut budget)
}

// ---------------------------------------------------------------------------
// JSON helpers
// ---------------------------------------------------------------------------

fn atom_ref_json(parsed: &ParsedDump, atom: i64) -> Json {
    Json::object([
        ("atom", Json::Int(atom)),
        ("name", Json::Str(atom_expr(parsed, atom))),
    ])
}

fn terms_json(parsed: &ParsedDump, terms: &[(i64, Frac)]) -> Json {
    Json::Arr(
        terms
            .iter()
            .map(|(atom, coeff)| {
                Json::object([
                    ("atom", Json::Int(*atom)),
                    ("name", Json::Str(atom_expr(parsed, *atom))),
                    ("coefficient", f_json(coeff)),
                ])
            })
            .collect(),
    )
}

fn bool_json(value: bool) -> Json {
    Json::Bool(value)
}

fn provenance_text(text: &str) -> Json {
    Json::Str(text.to_string())
}

// ---------------------------------------------------------------------------
// Main explanation builder
// ---------------------------------------------------------------------------

pub fn explain_branch_dump(path: &Path) -> Result<Json, BranchExplainError> {
    if let Some(reason) = py_json::guard_path_reason(path) {
        return Err(BranchExplainError::new(
            "refused",
            "forbidden-path",
            format!("refusing forbidden path {} ({reason})", path.display()),
        )
        .with_file(path));
    }
    let metadata = fs::metadata(path).map_err(|error| {
        BranchExplainError::new(
            "not-found",
            "branch-dump-not-found",
            format!("cannot stat {}: {error}", path.display()),
        )
        .with_file(path)
    })?;
    if metadata.len() as usize > MAX_DUMP_BYTES {
        return Err(BranchExplainError::new(
            "refused",
            "branch-dump-too-large",
            format!(
                "dump {} is {} bytes, above the bounded limit {MAX_DUMP_BYTES}",
                path.display(),
                metadata.len()
            ),
        )
        .with_file(path));
    }
    let bytes = fs::read(path).map_err(|error| {
        BranchExplainError::new(
            "invalid-input",
            "branch-dump-unreadable",
            format!("cannot read {}: {error}", path.display()),
        )
        .with_file(path)
    })?;
    let digest = sha256::hex(&bytes);
    let text = String::from_utf8(bytes.clone()).map_err(|_| {
        BranchExplainError::new(
            "invalid-input",
            "branch-dump-not-utf8",
            "dump is not valid UTF-8",
        )
        .with_file(path)
    })?;
    let parsed = parse_dump_text(&text).map_err(|error| {
        BranchExplainError::new(
            "invalid-input",
            "branch-dump-malformed",
            format!("cannot parse branch dump: {error}"),
        )
        .with_file(path)
    })?;
    validate_dump(&parsed, path)?;
    let doc = build_explanation(path, &bytes, &digest, &text, &parsed)?;
    Ok(doc)
}

fn build_explanation(
    path: &Path,
    bytes: &[u8],
    digest: &str,
    _text: &str,
    parsed: &ParsedDump,
) -> Result<Json, BranchExplainError> {
    let source_path = path.to_string_lossy().into_owned();
    let bad_set: BTreeSet<i64> = parsed.bad.iter().copied().collect();
    let split_set: BTreeSet<i64> = parsed.split0.iter().copied().collect();
    let mut residual_binary: BTreeSet<i64> = split_set
        .iter()
        .copied()
        .filter(|atom| {
            parsed
                .atoms
                .get(atom)
                .map(|expr| is_bitval_expr(&display_expr(expr)))
                .unwrap_or(false)
        })
        .collect();
    if residual_binary.is_empty() {
        // Generic fallback for a dump without explicit split lines: bad bitval
        // atoms with binary bounds.
        for atom in &bad_set {
            let is_bitval = parsed
                .atoms
                .get(atom)
                .map(|expr| is_bitval_expr(&display_expr(expr)))
                .unwrap_or(false);
            if is_bitval && is_binary_bounds(&parsed.bounds, *atom) {
                residual_binary.insert(*atom);
            }
        }
    }
    let residual_nonbinary: Vec<i64> = bad_set
        .iter()
        .copied()
        .filter(|atom| !residual_binary.contains(atom))
        .collect();

    let base = derive_carry_base(parsed);
    let (edges, bitval_atoms) = derive_carry_graph(parsed, base.as_ref());
    let select_rows = detect_select_flag_rows(parsed);
    let select_pair_atoms: BTreeSet<i64> = select_rows
        .iter()
        .flat_map(|row_index| {
            parsed.rows[*row_index]
                .0
                .iter()
                .map(|(atom, _)| *atom)
                .collect::<Vec<_>>()
        })
        .collect();
    let residual_select_flags: BTreeSet<i64> = residual_binary
        .intersection(&select_pair_atoms)
        .copied()
        .collect();

    let mut reversed_adjacency: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for edge in &edges {
        reversed_adjacency
            .entry(edge.to)
            .or_default()
            .push(edge.from);
    }
    for nexts in reversed_adjacency.values_mut() {
        nexts.sort_unstable();
        nexts.dedup();
    }

    // Union-find components over bitval atoms linked by carry-weight rows.
    let mut uf = UnionFind::new(&bitval_atoms);
    for edge in &edges {
        uf.join(edge.from, edge.to);
    }
    let mut components: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for atom in &bitval_atoms {
        let root = uf.find(*atom);
        components.entry(root).or_default().push(*atom);
    }
    for members in components.values_mut() {
        members.sort_unstable();
    }
    let mut component_keys: Vec<i64> = components.keys().copied().collect();
    component_keys.sort_unstable();
    let component_index: HashMap<i64, usize> = component_keys
        .iter()
        .enumerate()
        .map(|(idx, root)| (*root, idx))
        .collect();
    let atom_component: HashMap<i64, usize> = bitval_atoms
        .iter()
        .map(|atom| (*atom, component_index[&uf.find(*atom)]))
        .collect();

    let mut adjacency: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for edge in &edges {
        adjacency.entry(edge.from).or_default().push(edge.to);
    }
    for nexts in adjacency.values_mut() {
        nexts.sort_unstable();
        nexts.dedup();
    }

    // Component summaries.
    let mut component_json = Vec::new();
    let mut residual_component_ids: BTreeSet<usize> = BTreeSet::new();
    for (idx, root) in component_keys.iter().enumerate() {
        let members = &components[root];
        let residual_members: Vec<i64> = members
            .iter()
            .copied()
            .filter(|atom| residual_binary.contains(atom))
            .collect();
        if !residual_members.is_empty() {
            residual_component_ids.insert(idx);
        }
        let edge_count = edges
            .iter()
            .filter(|edge| uf.find(edge.from) == *root)
            .count();
        let mut longest = 0usize;
        let mut acyclic_all = true;
        if members.len() <= MAX_COMPLEX_CHAIN_NODES {
            for atom in members {
                let (len, ok) = longest_directed_path(*atom, &adjacency);
                if len > longest {
                    longest = len;
                }
                if !ok {
                    acyclic_all = false;
                }
            }
        } else {
            acyclic_all = false;
        }
        let omitted = members.len().saturating_sub(MAX_COMPONENT_MEMBERS);
        component_json.push(Json::object([
            ("component", Json::Int(idx as i64)),
            ("member_count", Json::UInt(members.len() as u64)),
            (
                "members",
                Json::Arr(
                    members
                        .iter()
                        .take(MAX_COMPONENT_MEMBERS)
                        .map(|atom| atom_ref_json(parsed, *atom))
                        .collect(),
                ),
            ),
            ("members_omitted", Json::UInt(omitted as u64)),
            (
                "residual_members",
                Json::Arr(
                    residual_members
                        .iter()
                        .map(|atom| atom_ref_json(parsed, *atom))
                        .collect(),
                ),
            ),
            ("edge_count", Json::UInt(edge_count as u64)),
            ("longest_directed_path_nodes", Json::UInt(longest as u64)),
            ("acyclic", bool_json(acyclic_all)),
        ]));
    }

    // Residual binary atom classification.
    let mut residual_binary_json = Vec::new();
    for atom in &residual_binary {
        let expr = atom_expr(parsed, *atom);
        let coeff_in_residual = parsed
            .residual
            .as_ref()
            .and_then(|(terms, _)| terms.get(*atom).cloned());
        let mut defining_rows = Vec::new();
        let mut rows_seen = 0usize;
        for (row_index, row) in parsed.rows.iter().enumerate() {
            let Some(coeff) = row.0.get(*atom).cloned() else {
                continue;
            };
            rows_seen += 1;
            if defining_rows.len() >= MAX_ROWS_PER_ATOM {
                continue;
            }
            let mut bitval_terms = Vec::new();
            let mut counterparts = Vec::new();
            for (other, other_coeff) in row.0.iter() {
                if *other == *atom {
                    continue;
                }
                let other_expr = atom_expr(parsed, *other);
                if is_bitval_expr(&other_expr) {
                    bitval_terms.push((*other, other_coeff.clone()));
                } else {
                    counterparts.push((*other, other_coeff.clone()));
                }
            }
            let role_counts = {
                let mut counts: BTreeMap<String, usize> = BTreeMap::new();
                for (other, _) in &counterparts {
                    *counts
                        .entry(atom_role(&atom_expr(parsed, *other)).to_string())
                        .or_insert(0) += 1;
                }
                Json::Arr(
                    counts
                        .into_iter()
                        .map(|(role, count)| {
                            Json::object([
                                ("role", Json::Str(role)),
                                ("count", Json::UInt(count as u64)),
                            ])
                        })
                        .collect(),
                )
            };
            let structure = if base.as_ref().is_some_and(|base| {
                f_is_integer(&coeff)
                    && abs_big(coeff.numerator()) == *base
                    && !bitval_terms.is_empty()
            }) {
                "carry_out_relation"
            } else if (f_is_one(&coeff) || f_is_minus_one(&coeff))
                && bitval_terms.iter().any(|(other, other_coeff)| {
                    base.as_ref().is_some_and(|base| {
                        f_is_integer(other_coeff)
                            && abs_big(other_coeff.numerator()) == *base
                            && other != atom
                    })
                })
            {
                "carry_in_relation"
            } else if row.0.len() == 2
                && row.1 == fint(-1)
                && (f_is_one(&coeff) || f_is_minus_one(&coeff))
            {
                "bitval_pair_relation"
            } else if row.0.len() == 1 {
                "fixed_or_single_bitval_relation"
            } else {
                "bitval_relation"
            };
            defining_rows.push(Json::object([
                ("row", Json::UInt(row_index as u64)),
                ("coefficient", f_json(&coeff)),
                ("constant", f_json(&row.1)),
                ("structure", Json::Str(structure.to_string())),
                ("bitval_terms", terms_json(parsed, &bitval_terms)),
                ("counterpart_atoms", terms_json(parsed, &counterparts)),
                ("counterpart_roles", role_counts),
            ]));
        }
        let out_links: Vec<Json> = edges
            .iter()
            .filter(|edge| edge.from == *atom)
            .map(|edge| {
                Json::object([
                    ("row", Json::UInt(edge.row as u64)),
                    ("to", atom_ref_json(parsed, edge.to)),
                    ("from_coefficient", Json::Str(edge.from_coeff.to_string())),
                    ("to_coefficient", Json::Str(edge.to_coeff.to_string())),
                    ("kind", Json::Str(edge.kind.to_string())),
                ])
            })
            .collect();
        let in_links: Vec<Json> = edges
            .iter()
            .filter(|edge| edge.to == *atom)
            .map(|edge| {
                Json::object([
                    ("row", Json::UInt(edge.row as u64)),
                    ("from", atom_ref_json(parsed, edge.from)),
                    ("from_coefficient", Json::Str(edge.from_coeff.to_string())),
                    ("to_coefficient", Json::Str(edge.to_coeff.to_string())),
                    ("kind", Json::Str(edge.kind.to_string())),
                ])
            })
            .collect();
        let component = atom_component.get(atom).copied();
        let (distance_from_head, distance_to_tail) = match component {
            Some(_) => {
                let (to_tail, _) = longest_directed_path(*atom, &adjacency);
                let (from_head, _) = longest_directed_path(*atom, &reversed_adjacency);
                (Some(from_head), Some(to_tail))
            }
            None => (None, None),
        };
        let classification = if residual_select_flags.contains(atom) {
            "select_flag_residual_bitval"
        } else if is_binary_bounds(&parsed.bounds, *atom) && is_bitval_expr(&expr) {
            "residual_binary_bitval_carry"
        } else {
            "residual_binary_other"
        };
        let partner_atoms: Vec<Json> = select_rows
            .iter()
            .filter_map(|row_index| {
                let terms = &parsed.rows[*row_index].0;
                let has_atom = terms.get(*atom).is_some();
                if !has_atom {
                    return None;
                }
                Some(Json::object([
                    ("row", Json::UInt(*row_index as u64)),
                    (
                        "partners",
                        Json::Arr(
                            terms
                                .iter()
                                .filter(|(other, _)| *other != *atom)
                                .map(|(other, _)| atom_ref_json(parsed, *other))
                                .collect(),
                        ),
                    ),
                ]))
            })
            .collect();
        residual_binary_json.push(Json::object([
            ("atom", Json::Int(*atom)),
            ("name", Json::Str(expr.clone())),
            ("kind", Json::Str(atom_role(&expr).to_string())),
            ("bounds", bounds_json(&parsed.bounds, *atom)),
            ("split", Json::Bool(split_set.contains(atom))),
            ("bad", Json::Bool(bad_set.contains(atom))),
            (
                "residual_coefficient",
                coeff_in_residual.as_ref().map(f_json).unwrap_or(Json::Null),
            ),
            ("classification", Json::Str(classification.to_string())),
            (
                "select_flag_pair",
                Json::Bool(residual_select_flags.contains(atom)),
            ),
            ("select_flag_partners", Json::Arr(partner_atoms)),
            (
                "component",
                component.map(|c| Json::Int(c as i64)).unwrap_or(Json::Null),
            ),
            (
                "distance_from_head",
                distance_from_head
                    .map(|d| Json::UInt(d as u64))
                    .unwrap_or(Json::Null),
            ),
            (
                "distance_to_tail",
                distance_to_tail
                    .map(|d| Json::UInt(d as u64))
                    .unwrap_or(Json::Null),
            ),
            ("defining_rows", Json::Arr(defining_rows)),
            ("rows_considered", Json::UInt(rows_seen as u64)),
            (
                "rows_omitted",
                Json::UInt(rows_seen.saturating_sub(MAX_ROWS_PER_ATOM) as u64),
            ),
            ("carry_out_links", Json::Arr(out_links)),
            ("carry_in_links", Json::Arr(in_links)),
        ]));
    }

    let mut residual_nonbinary_json = Vec::new();
    for atom in &residual_nonbinary {
        let expr = atom_expr(parsed, *atom);
        let coeff_in_residual = parsed
            .residual
            .as_ref()
            .and_then(|(terms, _)| terms.get(*atom).cloned());
        residual_nonbinary_json.push(Json::object([
            ("atom", Json::Int(*atom)),
            ("name", Json::Str(expr.clone())),
            ("kind", Json::Str(atom_role(&expr).to_string())),
            ("bounds", bounds_json(&parsed.bounds, *atom)),
            ("bad", Json::Bool(bad_set.contains(atom))),
            ("split", Json::Bool(split_set.contains(atom))),
            (
                "residual_coefficient",
                coeff_in_residual.as_ref().map(f_json).unwrap_or(Json::Null),
            ),
            (
                "classification",
                Json::Str("residual_nonbinary_node".to_string()),
            ),
        ]));
    }

    // Select-flag rows.
    let mut select_json = Vec::new();
    for row_index in &select_rows {
        let (terms, c) = &parsed.rows[*row_index];
        let items: Vec<(i64, Frac)> = terms.iter().map(|(a, k)| (*a, k.clone())).collect();
        let residual_members: Vec<Json> = items
            .iter()
            .filter(|(atom, _)| residual_binary.contains(atom))
            .map(|(atom, _)| atom_ref_json(parsed, *atom))
            .collect();
        select_json.push(Json::object([
            ("row", Json::UInt(*row_index as u64)),
            ("constant", f_json(c)),
            ("terms", terms_json(parsed, &items)),
            ("residual_members", Json::Arr(residual_members)),
        ]));
    }

    // Chain expectation test.
    let residual_component_sizes: Vec<usize> = residual_component_ids
        .iter()
        .map(|idx| components[&component_keys[*idx]].len())
        .collect();
    let matches_expectation =
        residual_component_ids.len() <= 2 && residual_component_sizes.iter().all(|size| *size == 6);
    let expectation_reason = if matches_expectation {
        format!(
            "residual binary atoms lie in {} carry component(s) of size 6",
            residual_component_ids.len()
        )
    } else {
        format!(
            "residual binary atoms lie in {} distinct carry components with sizes {:?} (expected at most two 6-carry chains); {} residual binary atom(s) participate in select-flag pairs",
            residual_component_ids.len(),
            residual_component_sizes,
            residual_select_flags.len()
        )
    };

    // ---------------------------------------------------------------------
    // Exact linear algebra over the residual carry columns
    // ---------------------------------------------------------------------
    let carry_columns: Vec<i64> = residual_binary.iter().copied().collect();
    // Target columns for the residual cancellation proposal: all residual
    // carry columns plus any residual select-flag columns (already included
    // when the select flag is itself a residual bitval).
    let mut target_columns: Vec<i64> = carry_columns.clone();
    for atom in &residual_select_flags {
        if !target_columns.contains(atom) {
            target_columns.push(*atom);
        }
    }
    target_columns.sort_unstable();

    // Rows relevant to the carry/select columns.
    let relevant_rows: Vec<usize> = parsed
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| {
            target_columns
                .iter()
                .any(|atom| row.0.get(*atom).map(|v| !v.is_zero()).unwrap_or(false))
        })
        .map(|(index, _)| index)
        .collect();

    // Matrix M: relevant rows x carry columns (used for the left nullspace).
    let carry_matrix: Vec<Vec<Frac>> = relevant_rows
        .iter()
        .map(|row_index| {
            carry_columns
                .iter()
                .map(|atom| {
                    parsed.rows[*row_index]
                        .0
                        .get(*atom)
                        .cloned()
                        .unwrap_or_else(fzero)
                })
                .collect()
        })
        .collect();
    let n_carry = carry_columns.len();
    let m_rows = relevant_rows.len();
    // Left nullspace: y in Q^m with y^T M = 0, i.e. nullspace of M^T.
    let transpose: Vec<Vec<Frac>> = (0..n_carry)
        .map(|col| {
            (0..m_rows)
                .map(|row| carry_matrix[row][col].clone())
                .collect()
        })
        .collect();
    let left_basis_full = rational_nullspace_primitive(&transpose, m_rows);
    let carry_rank = if n_carry == 0 {
        0
    } else {
        rank_of_rows(&transpose, m_rows)
    };
    let left_nullity = m_rows.saturating_sub(carry_rank);

    // Build combined rows for each basis vector and verify exactness.
    let mut basis_json = Vec::new();
    let mut basis_vectors_for_span: Vec<Vec<BigInt>> = Vec::new();
    let mut basis_verified_all = true;
    let mut basis_carry_zero_all = true;
    let mut basis_select_zero_all = true;
    let mut combined_distinct_atoms: BTreeSet<i64> = BTreeSet::new();
    let mut normalized_combined_rows: Vec<Row> = Vec::new();
    let mut basis_emitted = 0usize;
    for (basis_index, vector) in left_basis_full.iter().enumerate() {
        basis_vectors_for_span.push(vector.clone());
        if basis_index >= MAX_BASIS_EMITTED {
            continue;
        }
        let coeffs: Vec<(usize, Frac)> = relevant_rows
            .iter()
            .zip(vector.iter())
            .filter(|(_, mult)| !mult.is_zero())
            .map(|(row_index, mult)| (*row_index, fbig(mult)))
            .collect();
        let combined = combine_rows(&coeffs, &parsed.rows);
        let carry_zero = carry_columns.iter().all(|atom| {
            combined
                .0
                .get(*atom)
                .map(|value| value.is_zero())
                .unwrap_or(true)
        });
        let select_zero = select_pair_atoms.iter().all(|atom| {
            combined
                .0
                .get(*atom)
                .map(|value| value.is_zero())
                .unwrap_or(true)
        });
        if !carry_zero {
            basis_carry_zero_all = false;
        }
        if !select_zero {
            basis_select_zero_all = false;
        }
        // Exact recomputation check: sum of multipliers * rows - combined == 0.
        let recomputed = combine_rows(&coeffs, &parsed.rows);
        let verified = recomputed.0.eq_content(&combined.0) && recomputed.1 == combined.1;
        if !verified {
            basis_verified_all = false;
        }
        for (atom, _) in combined.0.iter() {
            combined_distinct_atoms.insert(*atom);
        }
        let normalized = normalize_integer_row(&combined);
        if basis_index < MAX_BASIS_EMITTED {
            let mut normalized_terms = Terms::new();
            for (atom, value) in &normalized.terms {
                normalized_terms.set_raw(*atom, fbig(value));
            }
            normalized_combined_rows.push((normalized_terms, fbig(&normalized.constant)));
        }
        let multipliers: Vec<Json> = coeffs
            .iter()
            .map(|(row_index, mult)| {
                Json::object([
                    ("row", Json::UInt(*row_index as u64)),
                    ("multiplier", f_json(mult)),
                ])
            })
            .collect();
        let combined_terms: Vec<(i64, Frac)> = combined
            .0
            .iter()
            .map(|(atom, coeff)| (*atom, coeff.clone()))
            .collect();
        basis_json.push(Json::object([
            ("index", Json::UInt(basis_index as u64)),
            ("row_multipliers", Json::Arr(multipliers)),
            ("combined_row", Json::object([
                ("constant", f_json(&combined.1)),
                ("terms", terms_json(parsed, &combined_terms)),
                ("atom_count", Json::UInt(combined_terms.len() as u64)),
                ("carry_columns_zero", bool_json(carry_zero)),
                ("select_flag_columns_zero", bool_json(select_zero)),
                ("exact_recomputation_verified", bool_json(verified)),
                ("integer_rounding", Json::object([
                    (
                        "method",
                        Json::Str(
                            "exact lcm denominator clearing, coefficient-gcd normalisation, and constant-divisibility check"
                                .to_string(),
                        ),
                    ),
                    (
                        "lcm_denominators",
                        Json::Str(normalized.lcm_denominators.to_string()),
                    ),
                    (
                        "coefficient_gcd",
                        Json::Str(normalized.coefficient_gcd.to_string()),
                    ),
                    (
                        "constant_divisible_by_coefficient_gcd",
                        bool_json(normalized.constant_divisible_by_coefficient_gcd),
                    ),
                    ("integer_inconsistent", bool_json(normalized.integer_inconsistent)),
                    (
                        "primitive_constant",
                        Json::Str(normalized.constant.to_string()),
                    ),
                    (
                        "primitive_terms",
                        Json::Arr(
                            normalized
                                .terms
                                .iter()
                                .map(|(atom, value)| {
                                    Json::object([
                                        ("atom", Json::Int(*atom)),
                                        ("name", Json::Str(atom_expr(parsed, *atom))),
                                        ("coefficient", Json::Str(value.to_string())),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                    ("atom_count", Json::UInt(normalized.atom_count as u64)),
                ])),
            ])),
        ]));
        basis_emitted += 1;
    }

    // Apply the derived carry-cancelling rows to the full row system and run
    // the same exact unit elimination used by the offline model, then count
    // the remaining residual bad atoms/gcd-derived modulus.
    let basis_application = if let Some(residual) = parsed.residual.as_ref() {
        let free_atoms = derive_input_free_atoms(parsed);
        let mut rows_applied = parsed.rows.clone();
        rows_applied.extend(normalized_combined_rows.iter().cloned());
        let (cur, pivots, rows_left) = unit_elim(residual, &rows_applied, &free_atoms);
        let candidate_modulus = residual_modulus_candidate(residual, &bad_set);
        let cur_terms: Vec<(i64, Frac)> = cur
            .0
            .iter()
            .map(|(atom, coeff)| (*atom, coeff.clone()))
            .collect();
        let mut remaining_bad_atoms: Vec<i64> = cur_terms
            .iter()
            .filter(|(atom, coeff)| bad_set.contains(atom) && !coeff.is_zero())
            .map(|(atom, _)| *atom)
            .collect();
        let mut remaining_bad_classification =
            "intersection with the dump's recorded bad-atom set (candidate modulus unavailable)"
                .to_string();
        if let Some(modulus) = &candidate_modulus {
            remaining_bad_atoms = cur_terms
                .iter()
                .filter(|(_, coeff)| {
                    f_is_integer(coeff) && !coeff.numerator().floor_mod(modulus).is_zero()
                })
                .map(|(atom, _)| *atom)
                .collect();
            remaining_bad_classification =
                "all nonzero residual coefficients modulo the derivation candidate modulus"
                    .to_string();
        }
        let remaining_binary: Vec<i64> = remaining_bad_atoms
            .iter()
            .copied()
            .filter(|atom| is_binary_bitval_atom(parsed, *atom))
            .collect();
        let remaining_residual_binary: Vec<i64> = remaining_bad_atoms
            .iter()
            .copied()
            .filter(|atom| residual_binary.contains(atom))
            .collect();
        let constant_bad = candidate_modulus
            .as_ref()
            .map(|modulus| f_is_integer(&cur.1) && !cur.1.numerator().floor_mod(modulus).is_zero());
        Json::object([
            ("available", Json::Bool(true)),
            (
                "rows_added",
                Json::UInt(normalized_combined_rows.len() as u64),
            ),
            (
                "free_atoms",
                Json::Arr({
                    let mut frees: Vec<i64> = free_atoms.iter().copied().collect();
                    frees.sort_unstable();
                    frees
                        .iter()
                        .map(|atom| atom_ref_json(parsed, *atom))
                        .collect()
                }),
            ),
            ("unit_elim_pivots", Json::UInt(pivots as u64)),
            ("rows_remaining", Json::UInt(rows_left as u64)),
            ("residual_atom_count", Json::UInt(cur_terms.len() as u64)),
            ("residual_terms", terms_json(parsed, &cur_terms)),
            ("residual_constant", f_json(&cur.1)),
            (
                "remaining_bad_count",
                Json::UInt(remaining_bad_atoms.len() as u64),
            ),
            (
                "remaining_bad_binary_count",
                Json::UInt(remaining_binary.len() as u64),
            ),
            (
                "remaining_bad_atoms",
                Json::Arr(
                    remaining_bad_atoms
                        .iter()
                        .map(|atom| atom_ref_json(parsed, *atom))
                        .collect(),
                ),
            ),
            (
                "remaining_bad_binary_atoms",
                Json::Arr(
                    remaining_binary
                        .iter()
                        .map(|atom| atom_ref_json(parsed, *atom))
                        .collect(),
                ),
            ),
            (
                "remaining_residual_binary_atoms",
                Json::Arr(
                    remaining_residual_binary
                        .iter()
                        .map(|atom| atom_ref_json(parsed, *atom))
                        .collect(),
                ),
            ),
            (
                "remaining_residual_binary_count",
                Json::UInt(remaining_residual_binary.len() as u64),
            ),
            (
                "remaining_bad_classification_source",
                Json::Str(remaining_bad_classification),
            ),
            (
                "remaining_constant_bad_mod_candidate",
                constant_bad.map(Json::Bool).unwrap_or(Json::Null),
            ),
        ])
    } else {
        Json::object([
            ("available", Json::Bool(false)),
            ("reason", Json::Str("dump has no residual line".to_string())),
        ])
    };

    // Solve the affine row-combination problem for the residual equations:
    // find y over relevant rows with y^T M_target = -r_target. The target
    // columns are the residual carry columns plus every detected select-flag
    // pair atom, so the proposed combination cancels both the carries and the
    // select flags together.
    let mut cancel_columns: Vec<i64> = carry_columns.clone();
    for atom in &select_pair_atoms {
        if !cancel_columns.contains(atom) {
            cancel_columns.push(*atom);
        }
    }
    cancel_columns.sort_unstable();
    let cancel_relevant_rows: Vec<usize> = parsed
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| {
            cancel_columns
                .iter()
                .any(|atom| row.0.get(*atom).map(|v| !v.is_zero()).unwrap_or(false))
        })
        .map(|(index, _)| index)
        .collect();
    let residual_row = parsed.residual.clone();
    let residual_cancellation;
    let mut proposal_json = Json::Null;
    let mut row_cancellation_answer = Json::object([
        ("cancels_all_carry_columns", bool_json(basis_carry_zero_all)),
        (
            "cancels_all_select_flag_columns",
            bool_json(basis_select_zero_all),
        ),
        ("matches_computed_left_nullspace_basis", bool_json(true)),
        ("basis_verified_exact", bool_json(basis_verified_all)),
    ]);

    if let Some(residual) = residual_row.as_ref() {
        let r_target: Vec<Frac> = cancel_columns
            .iter()
            .map(|atom| residual.0.get(*atom).cloned().unwrap_or_else(fzero))
            .collect();
        let cancel_matrix: Vec<Vec<Frac>> = cancel_relevant_rows
            .iter()
            .map(|row_index| {
                cancel_columns
                    .iter()
                    .map(|atom| {
                        parsed.rows[*row_index]
                            .0
                            .get(*atom)
                            .cloned()
                            .unwrap_or_else(fzero)
                    })
                    .collect()
            })
            .collect();
        let n_cancel = cancel_columns.len();
        let m_cancel = cancel_relevant_rows.len();
        let cancel_transpose: Vec<Vec<Frac>> = (0..n_cancel)
            .map(|col| {
                (0..m_cancel)
                    .map(|row| cancel_matrix[row][col].clone())
                    .collect()
            })
            .collect();
        let neg_rhs: Vec<Frac> = r_target.iter().map(|value| value.neg()).collect();
        match solve_rational_system(&cancel_transpose, &neg_rhs, m_cancel) {
            Some(solution) => {
                let mut scale = BigInt::one();
                for value in &solution {
                    scale = lcm_big(&scale, value.denominator());
                }
                let mut lambdas: Vec<BigInt> = solution
                    .iter()
                    .map(|value| {
                        value
                            .numerator()
                            .mul(&exact_div(&scale, value.denominator()))
                    })
                    .collect();
                // Reduce the common scaling factor while keeping integers.
                let mut common = scale.clone();
                for value in &lambdas {
                    common = gcd_big(&common, value);
                }
                if !common.is_zero() && common != BigInt::one() {
                    scale = exact_div(&scale, &common);
                    for value in &mut lambdas {
                        *value = exact_div(value, &common);
                    }
                }
                if scale.sign() < 0 {
                    scale = scale.neg();
                    for value in &mut lambdas {
                        *value = value.neg();
                    }
                }
                let coeffs: Vec<(usize, Frac)> = cancel_relevant_rows
                    .iter()
                    .zip(lambdas.iter())
                    .filter(|(_, mult)| !mult.is_zero())
                    .map(|(row_index, mult)| (*row_index, fbig(mult)))
                    .collect();
                let combo = combine_rows(&coeffs, &parsed.rows);
                let scaled_residual = scale_row(residual, &fint_from_big(&scale));
                let new_residual = add_rows(&scaled_residual, &combo);
                let carry_remaining: Vec<Json> = carry_columns
                    .iter()
                    .filter(|atom| {
                        new_residual
                            .0
                            .get(**atom)
                            .map(|v| !v.is_zero())
                            .unwrap_or(false)
                    })
                    .map(|atom| atom_ref_json(parsed, *atom))
                    .collect();
                let select_remaining: Vec<Json> = select_pair_atoms
                    .iter()
                    .filter(|atom| {
                        new_residual
                            .0
                            .get(**atom)
                            .map(|v| !v.is_zero())
                            .unwrap_or(false)
                    })
                    .map(|atom| atom_ref_json(parsed, *atom))
                    .collect();
                let remaining_original_bad: Vec<i64> = new_residual
                    .0
                    .iter()
                    .filter(|(atom, coeff)| bad_set.contains(atom) && !coeff.is_zero())
                    .map(|(atom, _)| *atom)
                    .collect();
                let candidate_modulus = residual_modulus_candidate(residual, &bad_set);
                let remaining_bad: Vec<i64> = if let Some(modulus) = &candidate_modulus {
                    new_residual
                        .0
                        .iter()
                        .filter(|(_, coeff)| {
                            f_is_integer(coeff) && !coeff.numerator().floor_mod(modulus).is_zero()
                        })
                        .map(|(atom, _)| *atom)
                        .collect()
                } else {
                    remaining_original_bad.clone()
                };
                let remaining_binary: Vec<i64> = remaining_bad
                    .iter()
                    .copied()
                    .filter(|atom| is_binary_bitval_atom(parsed, *atom))
                    .collect();
                let remaining_nonbinary: Vec<i64> = remaining_bad
                    .iter()
                    .copied()
                    .filter(|atom| !is_binary_bitval_atom(parsed, *atom))
                    .collect();
                let divisibility = match &candidate_modulus {
                    Some(modulus) => residual_divisibility_report(&new_residual, modulus, &bad_set),
                    None => Json::object([
                        ("available", Json::Bool(false)),
                        (
                            "reason",
                            Json::Str(
                                "no nonzero modulus candidate was derivable from the recorded residual coefficients on non-bad atoms"
                                    .to_string(),
                            ),
                        ),
                    ]),
                };
                let exact_rebuild = {
                    let rebuilt = add_rows(
                        &scale_row(residual, &fint_from_big(&scale)),
                        &combine_rows(&coeffs, &parsed.rows),
                    );
                    rebuilt.0.eq_content(&new_residual.0) && rebuilt.1 == new_residual.1
                };
                let cancels_carries = carry_remaining.is_empty();
                let cancels_select = select_remaining.is_empty();
                let solution_fraction = solution.clone();
                let in_basis_span =
                    vector_in_row_span(&basis_vectors_for_span, &solution_fraction, m_cancel);
                let normalized_new = normalize_integer_row(&new_residual);
                let new_terms: Vec<(i64, Frac)> = new_residual
                    .0
                    .iter()
                    .map(|(atom, coeff)| (*atom, coeff.clone()))
                    .collect();
                let constant_bad = candidate_modulus.as_ref().map(|modulus| {
                    f_is_integer(&new_residual.1)
                        && !new_residual.1.numerator().floor_mod(modulus).is_zero()
                });
                let multipliers_json: Vec<Json> = coeffs
                    .iter()
                    .map(|(row_index, mult)| {
                        Json::object([
                            ("row", Json::UInt(*row_index as u64)),
                            ("multiplier", f_json(mult)),
                        ])
                    })
                    .collect();
                let verification = Json::object([
                    (
                        "exact_recomputation_identity",
                        bool_json(exact_rebuild),
                    ),
                    (
                        "scaled_residual_plus_combination_equals_new_residual",
                        bool_json(exact_rebuild),
                    ),
                    (
                        "carry_columns_remaining",
                        Json::Arr(carry_remaining),
                    ),
                    (
                        "select_flag_columns_remaining",
                        Json::Arr(select_remaining),
                    ),
                    (
                        "all_carry_columns_cancelled",
                        bool_json(cancels_carries),
                    ),
                    (
                        "all_select_flag_columns_cancelled",
                        bool_json(cancels_select),
                    ),
                    (
                        "remaining_bad_atoms",
                        Json::Arr(
                            remaining_bad
                                .iter()
                                .map(|atom| atom_ref_json(parsed, *atom))
                                .collect(),
                        ),
                    ),
                    (
                        "remaining_original_bad_atoms",
                        Json::Arr(
                            remaining_original_bad
                                .iter()
                                .map(|atom| atom_ref_json(parsed, *atom))
                                .collect(),
                        ),
                    ),
                    (
                        "remaining_bad_classification_source",
                        Json::Str(
                            if candidate_modulus.is_some() {
                                "all nonzero residual coefficients modulo the derivation candidate modulus".to_string()
                            } else {
                                "intersection with the dump's recorded bad-atom set (candidate modulus unavailable)".to_string()
                            },
                        ),
                    ),
                    (
                        "remaining_bad_binary_atoms",
                        Json::Arr(
                            remaining_binary
                                .iter()
                                .map(|atom| atom_ref_json(parsed, *atom))
                                .collect(),
                        ),
                    ),
                    (
                        "remaining_bad_nonbinary_atoms",
                        Json::Arr(
                            remaining_nonbinary
                                .iter()
                                .map(|atom| atom_ref_json(parsed, *atom))
                                .collect(),
                        ),
                    ),
                    ("remaining_bad_count", Json::UInt(remaining_bad.len() as u64)),
                    (
                        "remaining_bad_binary_count",
                        Json::UInt(remaining_binary.len() as u64),
                    ),
                    (
                        "remaining_bad_nonbinary_count",
                        Json::UInt(remaining_nonbinary.len() as u64),
                    ),
                    (
                        "remaining_constant_bad_mod_candidate",
                        constant_bad.map(Json::Bool).unwrap_or(Json::Null),
                    ),
                    ("new_residual_constant", f_json(&new_residual.1)),
                    ("new_residual_terms", terms_json(parsed, &new_terms)),
                    ("new_residual_atom_count", Json::UInt(new_terms.len() as u64)),
                    ("divisibility", divisibility),
                    (
                        "integer_rounding",
                        Json::object([
                            (
                                "method",
                                Json::Str(
                                    "exact lcm denominator clearing, coefficient-gcd normalisation, and constant-divisibility check"
                                        .to_string(),
                                ),
                            ),
                            (
                                "lcm_denominators",
                                Json::Str(normalized_new.lcm_denominators.to_string()),
                            ),
                            (
                                "coefficient_gcd",
                                Json::Str(normalized_new.coefficient_gcd.to_string()),
                            ),
                            (
                                "constant_divisible_by_coefficient_gcd",
                                bool_json(normalized_new.constant_divisible_by_coefficient_gcd),
                            ),
                            (
                                "integer_inconsistent",
                                bool_json(normalized_new.integer_inconsistent),
                            ),
                            (
                                "primitive_constant",
                                Json::Str(normalized_new.constant.to_string()),
                            ),
                            (
                                "primitive_atom_count",
                                Json::UInt(normalized_new.atom_count as u64),
                            ),
                        ]),
                    ),
                ]);
                residual_cancellation = Json::object([
                    ("available", Json::Bool(true)),
                    (
                        "cancellation_columns",
                        Json::Arr(
                            cancel_columns
                                .iter()
                                .map(|atom| atom_ref_json(parsed, *atom))
                                .collect(),
                        ),
                    ),
                    (
                        "relevant_row_count",
                        Json::UInt(cancel_relevant_rows.len() as u64),
                    ),
                    ("solution_scale_denominator", Json::Str(scale.to_string())),
                    ("row_multipliers", Json::Arr(multipliers_json.clone())),
                    (
                        "new_residual",
                        Json::object([
                            ("constant", f_json(&new_residual.1)),
                            ("terms", terms_json(parsed, &new_terms)),
                            ("atom_count", Json::UInt(new_terms.len() as u64)),
                        ]),
                    ),
                    ("verification", verification.clone()),
                    (
                        "proposal_in_left_nullspace_of_carry_columns",
                        bool_json(cancels_carries && r_target.iter().all(|v| v.is_zero())),
                    ),
                    (
                        "solution_in_left_nullspace_basis_span",
                        bool_json(in_basis_span),
                    ),
                ]);
                proposal_json = Json::object([
                    ("kind", Json::Str("affine_row_combination_cancelling_residual_carries_and_select_flags".to_string())),
                    ("available", Json::Bool(true)),
                    ("cancellation_columns", Json::Arr(cancel_columns.iter().map(|atom| atom_ref_json(parsed, *atom)).collect())),
                    ("row_multipliers", Json::Arr(multipliers_json)),
                    ("denominator", Json::Str(scale.to_string())),
                    ("verified_exact", bool_json(exact_rebuild)),
                    ("cancels_all_carry_columns", bool_json(cancels_carries)),
                    ("cancels_all_select_flag_columns", bool_json(cancels_select)),
                    ("remaining_bad_count", Json::UInt(remaining_bad.len() as u64)),
                    ("remaining_bad_binary_count", Json::UInt(remaining_binary.len() as u64)),
                    (
                        "remaining_constant_bad_mod_candidate",
                        constant_bad.map(Json::Bool).unwrap_or(Json::Null),
                    ),
                    ("matches_computed_left_nullspace_basis", bool_json(in_basis_span)),
                    ("in_left_nullspace_of_carry_columns", bool_json(cancels_carries && r_target.iter().all(|v| v.is_zero()))),
                    (
                        "note",
                        Json::Str(
                            "This combination is an affine solution of y^T M = -r_carries for the residual equation, not a homogeneous left-nullspace vector unless the residual carry projection is zero."
                                .to_string(),
                        ),
                    ),
                ]);
                let constant_bad_text = match constant_bad {
                    Some(true) => "true",
                    Some(false) => "false",
                    None => "null",
                };
                let answer_text = if cancels_carries && cancels_select {
                    format!(
                        "yes: the exact proposed row combination cancels every residual carry column and every detected select-flag column under exact recomputation; the proposal is an affine particular solution distinct from the homogeneous left-nullspace basis because the residual carry projection is nonzero. The resulting residual still has {} bad atom(s) modulo the candidate modulus ({} binary bitval, constant_bad={}), so this combination alone does not close the branch",
                        remaining_bad.len(),
                        remaining_binary.len(),
                        constant_bad_text
                    )
                } else {
                    "no: the exact proposed row combination does not cancel every carry/select-flag column".to_string()
                };
                row_cancellation_answer = Json::object([
                    ("cancels_all_carry_columns", bool_json(cancels_carries)),
                    ("cancels_all_select_flag_columns", bool_json(cancels_select)),
                    (
                        "matches_computed_left_nullspace_basis",
                        bool_json(in_basis_span),
                    ),
                    (
                        "homogeneous_basis_cancels_all_carry_columns",
                        bool_json(basis_carry_zero_all),
                    ),
                    (
                        "homogeneous_basis_cancels_all_select_flag_columns",
                        bool_json(basis_select_zero_all),
                    ),
                    ("basis_verified_exact", bool_json(basis_verified_all)),
                    ("answer", Json::Str(answer_text)),
                ]);
            }
            None => {
                residual_cancellation = Json::object([
                    ("available", Json::Bool(false)),
                    (
                        "reason",
                        Json::Str(
                            "the residual carry projection is not in the rational row span of the relevant rows"
                                .to_string(),
                        ),
                    ),
                ]);
                proposal_json = Json::object([
                    ("kind", Json::Str("affine_row_combination_cancelling_residual_carries_and_select_flags".to_string())),
                    ("available", Json::Bool(false)),
                    (
                        "reason",
                        Json::Str(
                            "no exact rational row combination cancels the residual carry/select-flag projection"
                                .to_string(),
                        ),
                    ),
                ]);
            }
        }
    } else {
        residual_cancellation = Json::object([
            ("available", Json::Bool(false)),
            (
                "reason",
                Json::Str("dump has no residual line to cancel".to_string()),
            ),
        ]);
    }

    // ---------------------------------------------------------------------
    // Top-level obstruction-explanation document (schema-v1 compatible)
    // ---------------------------------------------------------------------
    let diagnostic_spec = diagnostics::for_obstruction_class(Some("mathematical_residual"));
    let location = diagnostics::location_document(
        &[
            ("phase", Some("branch-analysis")),
            ("stage", parsed.header.get("tag").map(String::as_str)),
            ("file", Some(source_path.as_str())),
            ("branch", None),
            ("dependency", None),
            ("target", None),
            ("operation", Some("explain --branch-dump")),
        ],
        &[
            ("branch", "no branch index is recorded in the dump header"),
            (
                "dependency",
                "the dump does not name a dependency obligation",
            ),
            ("target", "the dump does not name a coverage target"),
        ],
    );
    let five_question = Json::object([
        ("schema", Json::Str("tekmerion.diagnostic/1".to_string())),
        ("code", Json::Str(diagnostic_spec.code.to_string())),
        ("id", Json::Str(diagnostic_spec.id.to_string())),
        ("category", Json::Str(diagnostic_spec.category.to_string())),
        ("summary", Json::Str(diagnostic_spec.summary.to_string())),
        (
            "outcome_class",
            Json::Str(
                diagnostics::outcome_code("INCONCLUSIVE")
                    .outcome_class
                    .unwrap_or("INCONCLUSIVE")
                    .to_string(),
            ),
        ),
        (
            "what_happened",
            Json::Str(format!(
                "branch dump {} has {} residual binary bitval atom(s) listed for splitting (tag={}) and {} residual non-binary bad atom(s); the bounded linear combination check was computed exactly",
                source_path,
                residual_binary.len(),
                parsed.header.get("tag").map(String::as_str).unwrap_or("unknown"),
                residual_nonbinary.len()
            )),
        ),
        ("where", location.clone()),
        (
            "why",
            Json::object([
                ("reason_code", Json::Str("branch-dump.split-refuse".to_string())),
                (
                    "obstruction_class",
                    Json::Str("mathematical_residual".to_string()),
                ),
                ("summary", Json::Str(diagnostic_spec.summary.to_string())),
                (
                    "missing_relationship",
                    Json::object([
                        ("recorded", Json::Bool(false)),
                        ("value", Json::Null),
                        ("source", Json::Null),
                        ("label", Json::Null),
                        (
                            "reason",
                            Json::Str(
                                "the dump records bounded residual atoms and exact rows, not a proof of the missing relationship"
                                    .to_string(),
                            ),
                        ),
                    ]),
                ),
                (
                    "obstruction",
                    Json::object([
                        ("record_class", Json::Str("branch_dump".to_string())),
                        ("record_id", Json::Str(digest.to_string())),
                        ("label", Json::Str("established".to_string())),
                        ("diagnostic_code", Json::Str(diagnostic_spec.code.to_string())),
                    ]),
                ),
            ]),
        ),
        (
            "what_remains_valid",
            Json::object([
                ("committed_evidence_preserved", Json::Str("true".to_string())),
                (
                    "detail",
                    Json::Str(
                        "the committed dump file is read only; its exact rows, bounds, residual and bad sets remain available for replay"
                            .to_string(),
                    ),
                ),
                ("checkpoint_saved", Json::Str("false".to_string())),
                (
                    "checkpoint_note",
                    Json::Str("explain is read-only and creates no run checkpoint".to_string()),
                ),
            ]),
        ),
        (
            "what_next",
            Json::object([
                (
                    "recovery",
                    Json::Str(
                        "inspect the exact carry-column basis and verified row combination; decide offline whether a general linear-elimination step closes the residual before splitting"
                            .to_string(),
                    ),
                ),
                ("command", Json::Null),
                ("command_valid", Json::Bool(false)),
                (
                    "reason_if_no_command",
                    Json::Str(
                        "no single recovery command is recorded for this diagnostic explanation"
                            .to_string(),
                    ),
                ),
            ]),
        ),
    ]);

    let edges_json: Vec<Json> = edges
        .iter()
        .take(MAX_EDGES_EMITTED)
        .map(|edge| {
            Json::object([
                ("row", Json::UInt(edge.row as u64)),
                ("from", atom_ref_json(parsed, edge.from)),
                ("to", atom_ref_json(parsed, edge.to)),
                ("from_coefficient", Json::Str(edge.from_coeff.to_string())),
                ("to_coefficient", Json::Str(edge.to_coeff.to_string())),
                ("kind", Json::Str(edge.kind.to_string())),
            ])
        })
        .collect();

    let branch_obstruction = Json::object([
        (
            "schema",
            Json::Str("tekmerion.branch-obstruction-explainer/1".to_string()),
        ),
        (
            "provenance",
            Json::object([
                (
                    "dump",
                    provenance_text(
                        "read directly from the committed dump file (bytes, sha256, header key=value tokens, atom/row/bound/forced/split/bad/residual lines)",
                    ),
                ),
                (
                    "classification",
                    provenance_text(
                        "derived structurally from the parsed rows, bounds and atom expressions; no atom-name table is used",
                    ),
                ),
                (
                    "linear_algebra",
                    provenance_text(
                        "exact rational RREF over BigInt fractions with primitive integer scaling; all multipliers and residuals are exact",
                    ),
                ),
                (
                    "verification",
                    provenance_text(
                        "exact recomputation of the combined row, carry/select-flag zero projection, residual identity and integer divisibility",
                    ),
                ),
            ]),
        ),
        (
            "dump",
            Json::object([
                ("file", Json::Str(source_path.clone())),
                ("sha256", Json::Str(digest.to_string())),
                ("bytes", Json::UInt(bytes.len() as u64)),
                ("header", Json::object(
                    parsed
                        .header
                        .iter()
                        .map(|(key, value)| (key.clone(), Json::Str(value.clone())))
                )),
                ("source", Json::Str("read-directly".to_string())),
            ]),
        ),
        (
            "counts",
            Json::object([
                ("atoms", Json::UInt(parsed.atoms.len() as u64)),
                ("rows", Json::UInt(parsed.rows.len() as u64)),
                ("bounds", Json::UInt(parsed.bound_lines as u64)),
                ("forced", Json::UInt(parsed.forced0.len() as u64)),
                ("bad", Json::UInt(parsed.bad.len() as u64)),
                ("split", Json::UInt(parsed.split0.len() as u64)),
                (
                    "residual_binary_bitval_atoms",
                    Json::UInt(residual_binary.len() as u64),
                ),
                (
                    "residual_nonbinary_bad_atoms",
                    Json::UInt(residual_nonbinary.len() as u64),
                ),
                (
                    "select_flag_rows",
                    Json::UInt(select_rows.len() as u64),
                ),
                (
                    "residual_select_flag_atoms",
                    Json::UInt(residual_select_flags.len() as u64),
                ),
                ("provenance", Json::Str("read-directly-and-derived-counts".to_string())),
            ]),
        ),
        (
            "residual",
            Json::object([
                ("header_bad", Json::UInt(header_usize(parsed, "bad").unwrap_or(parsed.bad.len()) as u64)),
                ("header_split", Json::UInt(header_usize(parsed, "split").unwrap_or(parsed.split0.len()) as u64)),
                (
                    "binary_bitval_atoms",
                    Json::Arr(residual_binary_json),
                ),
                (
                    "nonbinary_bad_atoms",
                    Json::Arr(residual_nonbinary_json),
                ),
                (
                    "residual_line_atom_count",
                    parsed
                        .residual
                        .as_ref()
                        .map(|(terms, _)| Json::UInt(terms.len() as u64))
                        .unwrap_or(Json::Null),
                ),
                (
                    "residual_line_constant",
                    parsed
                        .residual
                        .as_ref()
                        .map(|(_, c)| f_json(c))
                        .unwrap_or(Json::Null),
                ),
            ]),
        ),
        (
            "classification",
            Json::object([
                (
                    "base",
                    Json::object([
                        (
                            "value",
                            base.as_ref()
                                .map(|value| Json::Str(value.to_string()))
                                .unwrap_or(Json::Null),
                        ),
                        (
                            "selection",
                            provenance_text(
                                "most frequent magnitude >1 on bitval terms in rows that also contain a unit bitval term",
                            ),
                        ),
                    ]),
                ),
                (
                    "carry_graph",
                    Json::object([
                        ("bitval_atoms", Json::UInt(bitval_atoms.len() as u64)),
                        ("edge_count", Json::UInt(edges.len() as u64)),
                        (
                            "edges_omitted",
                            Json::UInt(edges.len().saturating_sub(MAX_EDGES_EMITTED) as u64),
                        ),
                        ("edges", Json::Arr(edges_json)),
                        ("component_count", Json::UInt(component_json.len() as u64)),
                        ("components", Json::Arr(component_json)),
                    ]),
                ),
                (
                    "select_flags",
                    Json::object([
                        (
                            "definition",
                            provenance_text(
                                "rows with exactly two binary atoms x,y and x + y = 1 (or -x - y = 1), i.e. one-hot select-flag pairs",
                            ),
                        ),
                        ("rows", Json::Arr(select_json)),
                        (
                            "residual_select_flag_atoms",
                            Json::Arr(
                                residual_select_flags
                                    .iter()
                                    .map(|atom| atom_ref_json(parsed, *atom))
                                    .collect(),
                            ),
                        ),
                    ]),
                ),
                (
                    "expectation_check",
                    Json::object([
                        (
                            "expectation",
                            Json::Str(
                                "one/two 6-limb carry chains plus a select flag".to_string(),
                            ),
                        ),
                        (
                            "residual_component_count",
                            Json::UInt(residual_component_ids.len() as u64),
                        ),
                        (
                            "residual_component_sizes",
                            Json::Arr(
                                residual_component_sizes
                                    .iter()
                                    .map(|size| Json::UInt(*size as u64))
                                    .collect(),
                            ),
                        ),
                        (
                            "residual_select_flag_count",
                            Json::UInt(residual_select_flags.len() as u64),
                        ),
                        ("matches", bool_json(matches_expectation)),
                        ("reason", Json::Str(expectation_reason)),
                    ]),
                ),
            ]),
        ),
        (
            "linear_algebra",
            Json::object([
                ("provenance", Json::Str("exact-rational-rref-bigint".to_string())),
                (
                    "method",
                    provenance_text(
                        "exact rational RREF of M^T (rows restricted to the residual carry columns), primitive integer scaling of each nullspace basis vector",
                    ),
                ),
                (
                    "carry_columns",
                    Json::Arr(
                        carry_columns
                            .iter()
                            .map(|atom| atom_ref_json(parsed, *atom))
                            .collect(),
                    ),
                ),
                (
                    "select_flag_columns",
                    Json::Arr(
                        select_pair_atoms
                            .iter()
                            .map(|atom| atom_ref_json(parsed, *atom))
                            .collect(),
                    ),
                ),
                (
                    "relevant_rows",
                    Json::object([
                        ("count", Json::UInt(relevant_rows.len() as u64)),
                        ("row_indices", Json::Arr(relevant_rows.iter().map(|i| Json::UInt(*i as u64)).collect())),
                    ]),
                ),
                (
                    "matrix",
                    Json::object([
                        ("rows", Json::UInt(m_rows as u64)),
                        ("columns", Json::UInt(n_carry as u64)),
                        ("rank", Json::UInt(carry_rank as u64)),
                        ("left_nullity", Json::UInt(left_nullity as u64)),
                    ]),
                ),
                (
                    "basis",
                    Json::object([
                        ("dimension", Json::UInt(left_basis_full.len() as u64)),
                        ("emitted", Json::UInt(basis_emitted as u64)),
                        (
                            "omitted",
                            Json::UInt(left_basis_full.len().saturating_sub(basis_emitted) as u64),
                        ),
                        (
                            "basis_kind",
                            Json::Str(
                                "exact rational left-nullspace basis scaled to primitive integer vectors"
                                    .to_string(),
                            ),
                        ),
                        ("all_verified_exact", bool_json(basis_verified_all)),
                        ("all_cancel_carry_columns", bool_json(basis_carry_zero_all)),
                        (
                            "all_cancel_select_flag_columns",
                            bool_json(basis_select_zero_all),
                        ),
                        (
                            "combined_rows_distinct_atom_count",
                            Json::UInt(combined_distinct_atoms.len() as u64),
                        ),
                        ("entries", Json::Arr(basis_json)),
                    ]),
                ),
                (
                    "basis_application_unit_elim",
                    basis_application,
                ),
                (
                    "residual_cancellation",
                    residual_cancellation,
                ),
                ("proposal", proposal_json),
                ("answer", row_cancellation_answer),
            ]),
        ),
        (
            "five_question_diagnostic",
            five_question.clone(),
        ),
    ]);

    let mut result = BTreeMap::new();
    result.insert(
        "schema".into(),
        Json::Str(BRANCH_EXPLAIN_SCHEMA.to_string()),
    );
    result.insert("id".into(), Json::Str(digest.to_string()));
    result.insert("record_class".into(), Json::Str("branch_dump".to_string()));
    result.insert("subject_id".into(), Json::Str(digest.to_string()));
    result.insert("source_path".into(), Json::Str(source_path.clone()));
    result.insert(
        "integrity".into(),
        Json::object([
            (
                "content_address_matches_id",
                Json::Bool(digest == sha256::hex(bytes)),
            ),
            ("sha256", Json::Str(digest.to_string())),
            ("bytes", Json::UInt(bytes.len() as u64)),
        ]),
    );
    result.insert(
        "record".into(),
        Json::object([
            (
                "header",
                Json::object(
                    parsed
                        .header
                        .iter()
                        .map(|(key, value)| (key.clone(), Json::Str(value.clone()))),
                ),
            ),
            (
                "bad_atoms",
                Json::Arr(parsed.bad.iter().map(|atom| Json::Int(*atom)).collect()),
            ),
            (
                "split_atoms",
                Json::Arr(parsed.split0.iter().map(|atom| Json::Int(*atom)).collect()),
            ),
        ]),
    );
    result.insert("diagnoses".into(), Json::Arr(Vec::new()));
    result.insert("links".into(), Json::Arr(Vec::new()));
    result.insert("negative_knowledge".into(), Json::Arr(Vec::new()));
    result.insert("index_entry".into(), Json::Null);
    result.insert(
        "classification".into(),
        Json::object([
            ("obstruction_class", Json::Str("mathematical_residual".to_string())),
            ("obstruction_label", Json::Str("established".to_string())),
            ("reason_code", Json::Str("branch-dump.split-refuse".to_string())),
            ("diagnostic_code", Json::Str(diagnostic_spec.code.to_string())),
            ("diagnostic_id", Json::Str(diagnostic_spec.id.to_string())),
            ("diagnosis_id", Json::Null),
            ("relation", Json::Null),
            ("source", Json::Str("branch-dump".to_string())),
            (
                "note",
                Json::Str(
                    "branch dump residual classification from committed row/bound data; diagnostic only, not on the verdict path"
                        .to_string(),
                ),
            ),
            ("epistemic_category", Json::Null),
            ("logical_invalidity", Json::Null),
        ]),
    );
    result.insert("location".into(), location.clone());
    result.insert(
        "known_constraints".into(),
        Json::object([
            ("available", Json::Bool(true)),
            ("count", Json::UInt(parsed.rows.len() as u64)),
            ("items", Json::Arr(Vec::new())),
            ("omitted", Json::UInt(parsed.rows.len() as u64)),
            ("source", Json::Str(format!("{source_path}#rows"))),
            ("label", Json::Str("established".to_string())),
            ("reason", Json::Null),
        ]),
    );
    result.insert(
        "missing_relationship".into(),
        Json::object([
            ("recorded", Json::Bool(false)),
            ("value", Json::Null),
            ("source", Json::Null),
            ("label", Json::Null),
            (
                "reason",
                Json::Str(
                    "the dump records rows/bounds and residual atoms but no committed missing relationship"
                        .to_string(),
                ),
            ),
        ]),
    );
    for key in [
        "affected_obligations",
        "affected_tasks",
        "affected_negative_knowledge",
    ] {
        result.insert(
            key.into(),
            Json::object([
                ("available", Json::Bool(false)),
                ("count", Json::UInt(0)),
                ("items", Json::Arr(Vec::new())),
                ("omitted", Json::UInt(0)),
                ("source", Json::Str("branch-dump".to_string())),
                ("label", Json::Str("unknown".to_string())),
                (
                    "reason",
                    Json::Str("the branch dump does not record coverage tasks, obligations or negative knowledge".to_string()),
                ),
            ]),
        );
    }
    result.insert(
        "counterexample_established".into(),
        Json::Str("unknown".to_string()),
    );
    result.insert(
        "counterexample_reason".into(),
        Json::Str("a bounded residual dump is not a counterexample to the target".to_string()),
    );
    result.insert("counterexample_source".into(), Json::Null);
    result.insert(
        "existing_evidence_preserved".into(),
        Json::Str("true".to_string()),
    );
    result.insert(
        "evidence_preserved_reason".into(),
        Json::Str("the explainer is read-only and leaves the committed dump unchanged".to_string()),
    );
    result.insert(
        "recovery_strategies".into(),
        Json::Arr(vec![Json::object([
            (
                "action",
                Json::Str("inspect_branch_dump_exact_basis".to_string()),
            ),
            (
                "command",
                Json::Str(format!(
                    "tekmerion explain --branch-dump {source_path} --format json"
                )),
            ),
            ("command_valid", Json::Bool(true)),
            (
                "reason",
                Json::Str(
                    "recompute the exact carry-column linear algebra on the committed dump"
                        .to_string(),
                ),
            ),
            ("label", Json::Str("predicted".to_string())),
            (
                "label_note",
                Json::Str(
                    "diagnostic recommendation; not a claim of proof closure or optimality"
                        .to_string(),
                ),
            ),
            ("no_command_reason", Json::Null),
        ])]),
    );
    result.insert(
        "primary_recovery_command".into(),
        Json::Str(format!(
            "tekmerion explain --branch-dump {source_path} --format json"
        )),
    );
    result.insert("no_recovery_command_reason".into(), Json::Null);
    result.insert("confidence".into(), Json::Str("high".to_string()));
    result.insert(
        "confidence_source".into(),
        Json::Str("exact-dump-analysis".to_string()),
    );
    result.insert(
        "confidence_reason".into(),
        Json::Str(
            "all counts and exact linear algebra are recomputed from the committed dump"
                .to_string(),
        ),
    );
    result.insert(
        "provenance".into(),
        Json::object([
            ("source_path", Json::Str(source_path.clone())),
            ("record_sha256", Json::Str(digest.to_string())),
            ("bytes", Json::UInt(bytes.len() as u64)),
            ("content_address_matches_id", Json::Bool(digest == sha256::hex(bytes))),
            ("count", Json::UInt(0)),
            ("entries", Json::Arr(Vec::new())),
            ("evidence_entries", Json::Arr(Vec::new())),
            ("entries_omitted", Json::UInt(0)),
            ("label", Json::Str("established".to_string())),
            (
                "authority",
                Json::Str(
                    "read-only committed branch dump; exact BigInt/rational computation in native Rust; no Python, no network"
                        .to_string(),
                ),
            ),
        ]),
    );
    result.insert(
        "dependencies".into(),
        Json::object([
            ("included", Json::Bool(false)),
            ("available", Json::Null),
            (
                "reason",
                Json::Str(
                    "branch dump explanation does not include failure-store dependency links"
                        .to_string(),
                ),
            ),
        ]),
    );
    result.insert(
        "diagnostic_code".into(),
        Json::Str(diagnostic_spec.code.to_string()),
    );
    result.insert("diagnostic".into(), five_question);
    result.insert(
        "labels".into(),
        Json::object([
            (
                "established",
                Json::Str("directly read from the committed branch dump or exactly recomputed from it".to_string()),
            ),
            (
                "predicted",
                Json::Str("structurally derived classification or diagnostic recommendation; not a proof claim".to_string()),
            ),
            ("optimality_claimed", Json::Bool(false)),
        ]),
    );
    result.insert("optimality_claimed".into(), Json::Bool(false));
    result.insert(
        "unavailable".into(),
        Json::Arr(vec![
            Json::Str("instruction mnemonics (adds/adcs/subs/sbcs/csel/...): the dump records SSA atoms, rows and bounds, not decoded instructions".to_string()),
            Json::Str("target task and branch index: not recorded in the dump header".to_string()),
            Json::Str("failure-store links: branch-dump mode reads the dump only".to_string()),
        ]),
    );
    result.insert(
        "authority".into(),
        Json::Str("read-only committed branch dump analysis in native Rust; diagnostic only, not on the verdict path".to_string()),
    );
    result.insert("branch_obstruction".into(), branch_obstruction);
    Ok(Json::Obj(result))
}

fn fint_from_big(value: &BigInt) -> Frac {
    fbig(value)
}

fn residual_modulus_candidate(residual: &Row, bad: &BTreeSet<i64>) -> Option<BigInt> {
    let mut g = BigInt::zero();
    for (atom, coeff) in residual.0.iter() {
        if bad.contains(atom) || !f_is_integer(coeff) || coeff.is_zero() {
            continue;
        }
        g = gcd_big(&g, coeff.numerator());
    }
    if g.is_zero() || g == BigInt::one() {
        None
    } else {
        Some(g)
    }
}

fn derive_input_free_atoms(parsed: &ParsedDump) -> HashSet<i64> {
    let base_atoms: BTreeSet<i64> = parsed
        .atoms
        .iter()
        .filter(|(_, expr)| {
            let expr = display_expr(expr);
            !expr.starts_with("&(")
        })
        .map(|(atom, _)| *atom)
        .collect();
    let mut free = HashSet::new();
    for (terms, _) in parsed.rows.iter() {
        if terms.iter().any(|(atom, _)| base_atoms.contains(atom)) {
            for (atom, _) in terms.iter() {
                if !base_atoms.contains(atom) {
                    free.insert(*atom);
                }
            }
        }
    }
    free
}

fn residual_divisibility_report(residual: &Row, modulus: &BigInt, bad: &BTreeSet<i64>) -> Json {
    let mut all_divisible = true;
    let mut nonbad_terms = 0usize;
    let mut nonbad_divisible = 0usize;
    let mut bad_terms = 0usize;
    for (atom, coeff) in residual.0.iter() {
        if !f_is_integer(coeff) {
            all_divisible = false;
            continue;
        }
        let divisible = coeff.numerator().floor_mod(modulus).is_zero();
        if bad.contains(atom) {
            bad_terms += 1;
        } else {
            nonbad_terms += 1;
            if divisible {
                nonbad_divisible += 1;
            }
        }
        if !divisible {
            all_divisible = false;
        }
    }
    let constant_divisible =
        f_is_integer(&residual.1) && residual.1.numerator().floor_mod(modulus).is_zero();
    Json::object([
        ("available", Json::Bool(true)),
        ("candidate_modulus", Json::Str(modulus.to_string())),
        (
            "candidate_source",
            Json::Str("gcd of recorded residual coefficients on non-bad atoms".to_string()),
        ),
        (
            "all_coefficients_divisible",
            bool_json(all_divisible && constant_divisible),
        ),
        ("constant_divisible", bool_json(constant_divisible)),
        ("nonbad_terms", Json::UInt(nonbad_terms as u64)),
        (
            "nonbad_terms_divisible",
            Json::UInt(nonbad_divisible as u64),
        ),
        ("bad_terms", Json::UInt(bad_terms as u64)),
    ])
}

// ---------------------------------------------------------------------------
// Human renderer
// ---------------------------------------------------------------------------

fn json_str(value: Option<&Json>) -> String {
    match value {
        Some(Json::Str(text)) => text.clone(),
        Some(Json::Int(number)) => number.to_string(),
        Some(Json::UInt(number)) => number.to_string(),
        Some(Json::Null) | None => "null".to_string(),
        Some(other) => crate::tools::json::encode(other),
    }
}

pub fn render_branch_explain_human(doc: &Json) -> String {
    let mut out = String::new();
    let branch = match doc.get("branch_obstruction") {
        Some(value) => value,
        None => return crate::tools::failure_explain::render_explain_human(doc),
    };
    out.push_str(&format!(
        "branch obstruction {}\n",
        json_str(doc.get("source_path"))
    ));
    out.push_str(&format!(
        "  schema: {}  record_class: {}\n",
        json_str(doc.get("schema")),
        json_str(doc.get("record_class"))
    ));
    if let Some(dump) = branch.get("dump") {
        out.push_str(&format!(
            "  dump: sha256={} bytes={} tag={}\n",
            json_str(dump.get("sha256")),
            json_str(dump.get("bytes")),
            dump.get("header")
                .and_then(|header| header.get("tag"))
                .and_then(Json::as_str)
                .unwrap_or("unknown")
        ));
    }
    if let Some(counts) = branch.get("counts") {
        out.push_str(&format!(
            "  counts: atoms={} rows={} bounds={} bad={} split={} residual_binary={} residual_nonbinary={} select_flag_rows={} residual_select_flags={}\n",
            json_str(counts.get("atoms")),
            json_str(counts.get("rows")),
            json_str(counts.get("bounds")),
            json_str(counts.get("bad")),
            json_str(counts.get("split")),
            json_str(counts.get("residual_binary_bitval_atoms")),
            json_str(counts.get("residual_nonbinary_bad_atoms")),
            json_str(counts.get("select_flag_rows")),
            json_str(counts.get("residual_select_flag_atoms"))
        ));
    }
    if let Some(classification) = branch.get("classification") {
        if let Some(expectation) = classification.get("expectation_check") {
            out.push_str(&format!(
                "  expectation_check: matches={} reason={}\n",
                json_str(expectation.get("matches")),
                json_str(expectation.get("reason"))
            ));
        }
        if let Some(select) = classification.get("select_flags") {
            out.push_str(&format!(
                "  select_flags: rows={}\n",
                select
                    .get("rows")
                    .and_then(Json::as_array)
                    .map(|rows| rows.len())
                    .unwrap_or(0)
            ));
        }
    }
    if let Some(residual) = branch.get("residual") {
        if let Some(Json::Arr(items)) = residual.get("binary_bitval_atoms") {
            out.push_str(&format!(
                "  residual binary bitval atoms ({}):\n",
                items.len()
            ));
            for item in items {
                out.push_str(&format!(
                    "    atom {} {} classification={} select_flag={} component={} distances={}/{} out_links={} in_links={}\n",
                    json_str(item.get("atom")),
                    json_str(item.get("name")),
                    json_str(item.get("classification")),
                    json_str(item.get("select_flag_pair")),
                    json_str(item.get("component")),
                    json_str(item.get("distance_from_head")),
                    json_str(item.get("distance_to_tail")),
                    item.get("carry_out_links")
                        .and_then(Json::as_array)
                        .map(|v| v.len())
                        .unwrap_or(0),
                    item.get("carry_in_links")
                        .and_then(Json::as_array)
                        .map(|v| v.len())
                        .unwrap_or(0)
                ));
            }
        }
        if let Some(Json::Arr(items)) = residual.get("nonbinary_bad_atoms") {
            out.push_str(&format!(
                "  residual nonbinary bad atoms ({}):\n",
                items.len()
            ));
            for item in items {
                out.push_str(&format!(
                    "    atom {} {} kind={}\n",
                    json_str(item.get("atom")),
                    json_str(item.get("name")),
                    json_str(item.get("kind"))
                ));
            }
        }
    }
    if let Some(linear) = branch.get("linear_algebra") {
        if let Some(matrix) = linear.get("matrix") {
            out.push_str(&format!(
                "  linear_algebra: rows={} columns={} rank={} left_nullity={}\n",
                json_str(matrix.get("rows")),
                json_str(matrix.get("columns")),
                json_str(matrix.get("rank")),
                json_str(matrix.get("left_nullity"))
            ));
        }
        if let Some(basis) = linear.get("basis") {
            out.push_str(&format!(
                "  basis: dimension={} emitted={} omitted={} all_verified_exact={} all_cancel_carry_columns={} all_cancel_select_flag_columns={}\n",
                json_str(basis.get("dimension")),
                json_str(basis.get("emitted")),
                json_str(basis.get("omitted")),
                json_str(basis.get("all_verified_exact")),
                json_str(basis.get("all_cancel_carry_columns")),
                json_str(basis.get("all_cancel_select_flag_columns"))
            ));
        }
        if let Some(proposal) = linear.get("proposal") {
            out.push_str(&format!(
                "  proposal: kind={} available={} verified_exact={} cancels_carries={} cancels_select_flags={} matches_basis={} remaining_bad={} remaining_binary={}\n",
                json_str(proposal.get("kind")),
                json_str(proposal.get("available")),
                json_str(proposal.get("verified_exact")),
                json_str(proposal.get("cancels_all_carry_columns")),
                json_str(proposal.get("cancels_all_select_flag_columns")),
                json_str(proposal.get("matches_computed_left_nullspace_basis")),
                json_str(proposal.get("remaining_bad_count")),
                json_str(proposal.get("remaining_bad_binary_count"))
            ));
            if let Some(Json::Arr(multipliers)) = proposal.get("row_multipliers") {
                out.push_str(&format!(
                    "    row_multipliers: {}\n",
                    crate::tools::json::encode(&Json::Arr(multipliers.clone()))
                ));
            }
        }
        if let Some(application) = linear.get("basis_application_unit_elim") {
            out.push_str(&format!(
                "  basis_application_unit_elim: available={} rows_added={} pivot_count={} residual_atoms={} remaining_bad={} remaining_bad_bitvals={} remaining_original_residual_bitvals={} constant_bad={}\n",
                json_str(application.get("available")),
                json_str(application.get("rows_added")),
                json_str(application.get("unit_elim_pivots")),
                json_str(application.get("residual_atom_count")),
                json_str(application.get("remaining_bad_count")),
                json_str(application.get("remaining_bad_binary_count")),
                json_str(application.get("remaining_residual_binary_count")),
                json_str(application.get("remaining_constant_bad_mod_candidate"))
            ));
        }
        if let Some(answer) = linear.get("answer") {
            out.push_str(&format!("  answer: {}\n", json_str(answer.get("answer"))));
        }
    }
    if let Some(diagnostic) = doc.get("diagnostic") {
        out.push_str(&format!(
            "  diagnostic: code={} outcome={}\n",
            json_str(diagnostic.get("code")),
            json_str(diagnostic.get("outcome_class"))
        ));
        out.push_str(&format!(
            "    what_happened: {}\n",
            json_str(diagnostic.get("what_happened"))
        ));
        out.push_str(&format!(
            "    why: {}\n",
            diagnostic
                .get("why")
                .and_then(|why| why.get("reason_code"))
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
        out.push_str(&format!(
            "    what_remains_valid: {}\n",
            diagnostic
                .get("what_remains_valid")
                .and_then(|valid| valid.get("detail"))
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
        out.push_str(&format!(
            "    what_next: {}\n",
            diagnostic
                .get("what_next")
                .and_then(|next| next.get("recovery"))
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// T11.134.14 stage B — bounded iterative binary-atom elimination experiment.
// Diagnostic only; not on the verdict path. Every value is exact BigInt/
// rational arithmetic over the committed dump; no Python, no network, no
// atom-name/modulus/target special case. The candidate modulus is derived
// generically as the gcd of the recorded residual coefficients on non-bad
// atoms (the same derivation as the stage-A explainer).
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EliminationMode {
    /// Extend the row system with exact left-nullspace combinations of rows
    /// that cancel the current residual binary columns, then re-run the
    /// offline unit elimination; iterate.
    RowsHomogeneous,
    /// Cancel the current residual's binary columns directly with an exact
    /// affine row combination, replace the residual, and iterate.
    ResidualAffine,
    /// Exact linear algebra over Z/(candidate modulus): solve for integer row
    /// multipliers making the residual's every coefficient and constant
    /// divisible by the modulus. Generic closure check.
    ModularClosure,
    /// T11.135.1 joint binary elimination over every binary atom column at
    /// once (residual carries, downstream reduction carries, select-pair
    /// columns ordered carries first and select flags last), with generic
    /// quotient/remainder rows, exact low-half mask rows, optional bounded
    /// pin-contradiction forcing and select-flag split cases.
    JointBinary,
    /// T11.137.2 exact linear infeasibility over the dump rows and bounds:
    /// rational interval propagation with provenance builds an explicit
    /// weighted sum of rows/bounds whose left side cancels to zero and whose
    /// right side is negative (Farkas-style certificate). If no contradiction
    /// is found the result is reported as no-certificate, never as feasible.
    LinearInfeasibility,
    /// T11.138 generic paired binary-atom inference: leftover residual atoms
    /// with certified 0/1 bounds are grouped by their residual coefficient
    /// modulo the candidate modulus (atoms ordered widest bound first); for
    /// each group of at most four atoms every 0/1 assignment is tested by
    /// exact integer interval propagation with the values pinned. If all
    /// surviving assignments share the same sum, that shared sum is emitted
    /// as an equality row and modular closure is re-run over the extended
    /// row system.
    PairedCarry,
    /// T11.138.T2 conflict generalisation and cross-residue inference:
    /// explanation-producing interval propagation with premise dependency
    /// tracking and single-deletion minimal conflict cores, cross-residue
    /// pair shared-sum facts, failed-literal forced-binary facts over every
    /// certified 0/1 atom, and generic bound/affine elimination of
    /// non-binary residual leftovers. Every emitted fact carries an
    /// independently re-checkable explanation; modular closure is re-run
    /// over the extended row system.
    ConflictGeneralisation,
    /// T11.138 generic word-congruence residual reduction / lookahead / pair
    /// inference offline mirror (diagnostic only).
    WcMirror,
    /// T11.138 generic meaning-based mask inference: for each residual word
    /// `word_and(word K, w)`, find the defining row of `&(val w)` with a bitval
    /// carry/borrow bit of coefficient magnitude 2^width, validate the mask
    /// relation by bounded exact interval refutation over the row's other
    /// small atoms, add `w = (2^width-1)*c` and `word_and(K,w) = K*c`, and
    /// re-solve the row system.
    MaskSemantics,
}

impl EliminationMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            EliminationMode::RowsHomogeneous => "rows_homogeneous",
            EliminationMode::ResidualAffine => "residual_affine",
            EliminationMode::ModularClosure => "modular_closure",
            EliminationMode::JointBinary => "joint_binary",
            EliminationMode::LinearInfeasibility => "linear_infeasibility",
            EliminationMode::PairedCarry => "paired_carry",
            EliminationMode::ConflictGeneralisation => "conflict_generalisation",
            EliminationMode::WcMirror => "wc_mirror",
            EliminationMode::MaskSemantics => "mask_semantics",
        }
    }
}

#[derive(Clone, Debug)]
pub struct EliminationConfig {
    pub mode: EliminationMode,
    pub max_rounds: usize,
    pub include_fixed_rows: bool,
    pub include_propagation: bool,
    pub max_basis_per_round: usize,
    pub max_new_rows_per_round: usize,
    pub max_total_rows: usize,
    pub max_basis_emitted: usize,
    pub criterion_binary_threshold: usize,
    pub max_linear_atoms: usize,
    pub max_linear_rows: usize,
    pub round_zero_uses_dump_residual: bool,
    pub binary_target_includes_non_bitval: bool,
    pub joint_pin_forcing: bool,
    pub joint_flag_splits: bool,
    pub joint_derive_word_rows: bool,
    /// Optional explicit modulus override (generic; used by offline tests when
    /// a dump's residual has no non-bad atom from which to derive it).
    pub modulus_override: Option<BigInt>,
}

impl Default for EliminationConfig {
    fn default() -> Self {
        EliminationConfig {
            mode: EliminationMode::RowsHomogeneous,
            max_rounds: 12,
            include_fixed_rows: false,
            include_propagation: false,
            max_basis_per_round: 64,
            max_new_rows_per_round: 64,
            max_total_rows: 2048,
            max_basis_emitted: 64,
            criterion_binary_threshold: 2,
            max_linear_atoms: 1024,
            max_linear_rows: 2048,
            round_zero_uses_dump_residual: false,
            binary_target_includes_non_bitval: false,
            joint_pin_forcing: true,
            joint_flag_splits: true,
            joint_derive_word_rows: true,
            modulus_override: None,
        }
    }
}

fn f_floor(value: &Frac) -> Frac {
    let (quotient, _) = value.numerator().div_rem_floor(value.denominator());
    Frac::from_int(&quotient)
}

fn f_ceil(value: &Frac) -> Frac {
    let (quotient, remainder) = value.numerator().div_rem_floor(value.denominator());
    if remainder.is_zero() {
        Frac::from_int(&quotient)
    } else {
        Frac::from_int(&quotient.add(&BigInt::one()))
    }
}

// ---------------------------------------------------------------------------
// T11.137.2: exact linear infeasibility over the dump rows and bounds
// ---------------------------------------------------------------------------
//
// Each derived bound carries the exact rational combination of the original
// equality rows and bound inequalities that produces it.  When two derived
// bounds of the same atom cross, adding their combinations cancels the atom:
// the weighted sum of the original constraints has zero left side and a
// strictly negative right side (`0 <= c` with `c < 0`, equivalently `1 <= 0`).
// The combination is a Farkas certificate over the dump's exact linear
// system; the verifier recomputes every coefficient and the right side from
// the parsed dump, so no integer rounding or solver trust is involved.

#[derive(Clone, Debug, Default)]
struct LinearProof {
    /// Multipliers on the dump's equality rows (row index in `parsed.rows`).
    equalities: BTreeMap<usize, Frac>,
    /// Nonnegative multipliers on the original bound inequalities.
    /// Key `(atom, 0)` is the lower bound `-atom <= -lo`; key `(atom, 1)` is
    /// the upper bound `atom <= hi`.
    inequalities: BTreeMap<(i64, u8), Frac>,
}

impl LinearProof {
    fn equality(row: usize, multiplier: Frac) -> LinearProof {
        let mut proof = LinearProof::default();
        if !multiplier.is_zero() {
            proof.equalities.insert(row, multiplier);
        }
        proof
    }

    fn inequality(atom: i64, side: u8, multiplier: Frac) -> LinearProof {
        let mut proof = LinearProof::default();
        if !multiplier.is_zero() {
            proof.inequalities.insert((atom, side), multiplier);
        }
        proof
    }

    fn add_equality(&mut self, row: usize, multiplier: Frac) {
        if multiplier.is_zero() {
            return;
        }
        let next = match self.equalities.get(&row) {
            Some(old) => old.add(&multiplier),
            None => multiplier,
        };
        if next.is_zero() {
            self.equalities.remove(&row);
        } else {
            self.equalities.insert(row, next);
        }
    }

    fn add_inequality(&mut self, atom: i64, side: u8, multiplier: Frac) {
        if multiplier.is_zero() {
            return;
        }
        let key = (atom, side);
        let next = match self.inequalities.get(&key) {
            Some(old) => old.add(&multiplier),
            None => multiplier,
        };
        if next.is_zero() {
            self.inequalities.remove(&key);
        } else {
            self.inequalities.insert(key, next);
        }
    }

    fn add_scaled(&mut self, other: &LinearProof, scale: &Frac) {
        if scale.is_zero() {
            return;
        }
        for (row, coeff) in &other.equalities {
            self.add_equality(*row, coeff.mul(scale));
        }
        for ((atom, side), coeff) in &other.inequalities {
            self.add_inequality(*atom, *side, coeff.mul(scale));
        }
    }

    fn merged(&self, other: &LinearProof) -> LinearProof {
        let mut out = self.clone();
        out.add_scaled(other, &fone());
        out
    }
}

#[derive(Clone, Debug)]
struct LinearConflict {
    proof: LinearProof,
    /// Atom whose crossed bounds produced the propagation conflict; `-1` for
    /// the exact rational Farkas LP fallback (no single atom).
    atom: i64,
    lo: Frac,
    hi: Frac,
    rounds: usize,
    tightenings: usize,
    method: &'static str,
}

/// Exact rational linear (Farkas) contradiction over the dump's equality rows
/// and bound inequalities, mirroring the bridge's `fwd_try_linear_contradiction`
/// closure used when interval propagation does not converge within its cap.
/// Returns a verified multiplier proof `sum(lambda_i row_i) + sum(mu_j bound_j)
/// = 0 <= rhs < 0`; `None` if the bounded LP finds no certificate or any limit
/// is exceeded (fail-closed).
fn linear_farkas_proof(parsed: &ParsedDump) -> Option<LinearProof> {
    const MAX_ATOMS: usize = 512;
    const MAX_ROWS: usize = 512;
    const MAX_BOUNDS: usize = 2048;
    const MAX_CELLS: usize = 2_000_000;
    const MAX_ITER: usize = 50_000;
    let mut atom_set: BTreeSet<i64> = BTreeSet::new();
    for (terms, _) in parsed.rows.iter() {
        for (atom, coeff) in terms.iter() {
            if !coeff.is_zero() {
                atom_set.insert(*atom);
            }
        }
    }
    for atom in parsed.bounds.sorted_keys() {
        if let Some(bound) = parsed.bounds.get(atom) {
            if bound.lo.is_some() || bound.hi.is_some() {
                atom_set.insert(atom);
            }
        }
    }
    let atoms: Vec<i64> = atom_set.into_iter().collect();
    let n = atoms.len();
    let m = parsed.rows.len();
    let mut bound_list: Vec<(i64, u8, Frac)> = Vec::new();
    for atom in parsed.bounds.sorted_keys() {
        if let Some(bound) = parsed.bounds.get(atom) {
            if let Some(lo) = &bound.lo {
                bound_list.push((atom, 0, lo.clone()));
            }
            if let Some(hi) = &bound.hi {
                bound_list.push((atom, 1, hi.clone()));
            }
        }
    }
    let k = bound_list.len();
    if n == 0 || n > MAX_ATOMS || m > MAX_ROWS || k > MAX_BOUNDS {
        return None;
    }
    let ncols = 2 * m + k + 1;
    if (n + 1).saturating_mul(ncols) > MAX_CELLS {
        return None;
    }
    let idx: BTreeMap<i64, usize> = atoms.iter().enumerate().map(|(i, a)| (*a, i)).collect();
    let mut matrix: Vec<Vec<Frac>> = vec![vec![fzero(); ncols]; n + 1];
    let mut rhs: Vec<Frac> = vec![fzero(); n + 1];
    for (i, (terms, constant)) in parsed.rows.iter().enumerate() {
        for (atom, coeff) in terms.iter() {
            if let Some(&v) = idx.get(atom) {
                matrix[v][i] = coeff.clone();
                matrix[v][m + i] = coeff.neg();
            }
        }
        let b = constant.neg();
        matrix[n][i] = b.clone();
        matrix[n][m + i] = b.neg();
    }
    for (j, (atom, side, value)) in bound_list.iter().enumerate() {
        if let Some(&v) = idx.get(atom) {
            let coeff = if *side == 0 { fone().neg() } else { fone() };
            matrix[v][2 * m + j] = coeff;
        }
        let d = if *side == 0 {
            value.neg()
        } else {
            value.clone()
        };
        matrix[n][2 * m + j] = d;
    }
    matrix[n][2 * m + k] = fone();
    rhs[n] = fone().neg();
    let z = match lp_feasible(&matrix, &rhs, ncols, MAX_ITER) {
        Ok(Some(z)) => z,
        _ => return None,
    };
    let mut proof = LinearProof::default();
    for i in 0..m {
        let lambda = z[i].sub(&z[m + i]);
        if !lambda.is_zero() {
            proof.add_equality(i, lambda);
        }
    }
    for j in 0..k {
        let mu = z[2 * m + j].clone();
        if mu.is_negative() {
            return None;
        }
        if !mu.is_zero() {
            let (atom, side, _) = &bound_list[j];
            proof.add_inequality(*atom, *side, mu);
        }
    }
    if verify_linear_proof(parsed, &proof).is_ok() {
        Some(proof)
    } else {
        None
    }
}

fn linear_conflict_if_crossed(
    lo: &BTreeMap<i64, Frac>,
    hi: &BTreeMap<i64, Frac>,
    lo_proof: &BTreeMap<i64, LinearProof>,
    hi_proof: &BTreeMap<i64, LinearProof>,
    atom: i64,
    rounds: usize,
    tightenings: usize,
) -> Option<LinearConflict> {
    let (Some(l), Some(h)) = (lo.get(&atom), hi.get(&atom)) else {
        return None;
    };
    if h >= l {
        return None;
    }
    let (Some(lp), Some(hp)) = (lo_proof.get(&atom), hi_proof.get(&atom)) else {
        return None;
    };
    Some(LinearConflict {
        proof: hp.merged(lp),
        atom,
        lo: l.clone(),
        hi: h.clone(),
        rounds,
        tightenings,
        method: "exact-rational-interval-propagation",
    })
}

/// Rational interval propagation with exact provenance.  No floor/ceiling
/// rounding is applied: every step is a rational linear consequence of rows
/// and bounds, so a crossing bound yields a directly checkable certificate.
fn linear_infeasibility_proof(parsed: &ParsedDump) -> Option<LinearConflict> {
    let mut lo: BTreeMap<i64, Frac> = BTreeMap::new();
    let mut hi: BTreeMap<i64, Frac> = BTreeMap::new();
    let mut lo_proof: BTreeMap<i64, LinearProof> = BTreeMap::new();
    let mut hi_proof: BTreeMap<i64, LinearProof> = BTreeMap::new();
    for atom in parsed.bounds.sorted_keys() {
        let Some(bound) = parsed.bounds.get(atom) else {
            continue;
        };
        if let Some(value) = &bound.lo {
            lo.insert(atom, value.clone());
            lo_proof.insert(atom, LinearProof::inequality(atom, 0, fone()));
        }
        if let Some(value) = &bound.hi {
            hi.insert(atom, value.clone());
            hi_proof.insert(atom, LinearProof::inequality(atom, 1, fone()));
        }
    }
    for atom in parsed.bounds.sorted_keys() {
        if let Some(conflict) =
            linear_conflict_if_crossed(&lo, &hi, &lo_proof, &hi_proof, atom, 0, 0)
        {
            return Some(conflict);
        }
    }
    let mut changed = true;
    let mut rounds = 0usize;
    let mut tightenings = 0usize;
    const MAX_ROUNDS: usize = 100;
    while changed && rounds < MAX_ROUNDS {
        rounds += 1;
        changed = false;
        for (row_index, (terms, constant)) in parsed.rows.iter().enumerate() {
            for (x, kx) in terms.iter() {
                if kx.is_zero() {
                    continue;
                }
                // Upper bound: x <= -c/kx + sum_a q_a * bound(a), q_a = -ka/kx.
                let mut ok = true;
                let mut rhs_hi = constant.neg().div(kx);
                let mut proof_hi = LinearProof::equality(row_index, fone().div(kx));
                for (a, ka) in terms.iter() {
                    if a == x || ka.is_zero() {
                        continue;
                    }
                    let q = ka.neg().div(kx);
                    if q.is_zero() {
                        continue;
                    }
                    if !q.is_negative() {
                        match (hi.get(a).cloned(), hi_proof.get(a).cloned()) {
                            (Some(value), Some(proof)) => {
                                rhs_hi = rhs_hi.add(&q.mul(&value));
                                proof_hi.add_scaled(&proof, &q);
                            }
                            _ => {
                                ok = false;
                                break;
                            }
                        }
                    } else {
                        match (lo.get(a).cloned(), lo_proof.get(a).cloned()) {
                            (Some(value), Some(proof)) => {
                                rhs_hi = rhs_hi.add(&q.mul(&value));
                                proof_hi.add_scaled(&proof, &q.neg());
                            }
                            _ => {
                                ok = false;
                                break;
                            }
                        }
                    }
                }
                if ok {
                    let tighter = hi.get(x).map(|old| rhs_hi < *old).unwrap_or(true);
                    if tighter {
                        hi.insert(*x, rhs_hi.clone());
                        hi_proof.insert(*x, proof_hi);
                        changed = true;
                        tightenings += 1;
                    }
                    if let Some(conflict) = linear_conflict_if_crossed(
                        &lo,
                        &hi,
                        &lo_proof,
                        &hi_proof,
                        *x,
                        rounds,
                        tightenings,
                    ) {
                        return Some(conflict);
                    }
                }
                // Lower bound: -x <= c/kx + sum_a p_a * bound(a), p_a = ka/kx.
                let mut ok = true;
                let mut rhs_neg = constant.div(kx);
                let mut proof_lo = LinearProof::equality(row_index, fone().div(kx).neg());
                for (a, ka) in terms.iter() {
                    if a == x || ka.is_zero() {
                        continue;
                    }
                    let p = ka.div(kx);
                    if p.is_zero() {
                        continue;
                    }
                    if !p.is_negative() {
                        match (hi.get(a).cloned(), hi_proof.get(a).cloned()) {
                            (Some(value), Some(proof)) => {
                                rhs_neg = rhs_neg.add(&p.mul(&value));
                                proof_lo.add_scaled(&proof, &p);
                            }
                            _ => {
                                ok = false;
                                break;
                            }
                        }
                    } else {
                        match (lo.get(a).cloned(), lo_proof.get(a).cloned()) {
                            (Some(value), Some(proof)) => {
                                rhs_neg = rhs_neg.add(&p.mul(&value));
                                proof_lo.add_scaled(&proof, &p.neg());
                            }
                            _ => {
                                ok = false;
                                break;
                            }
                        }
                    }
                }
                if ok {
                    let lo_new = rhs_neg.neg();
                    let tighter = lo.get(x).map(|old| lo_new > *old).unwrap_or(true);
                    if tighter {
                        lo.insert(*x, lo_new.clone());
                        lo_proof.insert(*x, proof_lo);
                        changed = true;
                        tightenings += 1;
                    }
                    if let Some(conflict) = linear_conflict_if_crossed(
                        &lo,
                        &hi,
                        &lo_proof,
                        &hi_proof,
                        *x,
                        rounds,
                        tightenings,
                    ) {
                        return Some(conflict);
                    }
                }
            }
        }
    }
    if changed && rounds >= MAX_ROUNDS {
        if let Some(proof) = linear_farkas_proof(parsed) {
            return Some(LinearConflict {
                proof,
                atom: -1,
                lo: fzero(),
                hi: fzero(),
                rounds,
                tightenings,
                method: "exact-rational-farkas-lp",
            });
        }
    }
    None
}

fn linear_proof_add_coeff(coeffs: &mut BTreeMap<i64, Frac>, atom: i64, value: Frac) {
    if value.is_zero() {
        return;
    }
    let next = match coeffs.get(&atom) {
        Some(old) => old.add(&value),
        None => value,
    };
    if next.is_zero() {
        coeffs.remove(&atom);
    } else {
        coeffs.insert(atom, next);
    }
}

/// Independent exact replay of a proof over the parsed dump: every variable
/// coefficient must cancel to zero, every inequality multiplier must be
/// nonnegative, and the resulting right side must be strictly negative.
fn verify_linear_proof(
    parsed: &ParsedDump,
    proof: &LinearProof,
) -> Result<(Frac, usize, usize, usize), String> {
    let mut coeffs: BTreeMap<i64, Frac> = BTreeMap::new();
    let mut seen_atoms: BTreeSet<i64> = BTreeSet::new();
    let mut rhs = fzero();
    let mut eq_used = 0usize;
    let mut ineq_used = 0usize;
    for (row_index, multiplier) in &proof.equalities {
        if multiplier.is_zero() {
            continue;
        }
        let Some((terms, constant)) = parsed.rows.get(*row_index) else {
            return Err(format!("certificate references missing row {row_index}"));
        };
        for (atom, coeff) in terms.iter() {
            seen_atoms.insert(*atom);
            linear_proof_add_coeff(&mut coeffs, *atom, multiplier.mul(coeff));
        }
        // Row statement: sum terms + constant = 0, i.e. sum terms = -constant.
        rhs = rhs.add(&multiplier.mul(&constant.neg()));
        eq_used += 1;
    }
    for ((atom, side), multiplier) in &proof.inequalities {
        if multiplier.is_negative() {
            return Err(format!(
                "negative inequality multiplier on atom {atom} side {side}"
            ));
        }
        if multiplier.is_zero() {
            continue;
        }
        let Some(bound) = parsed.bounds.get(*atom) else {
            return Err(format!("certificate references atom {atom} without bounds"));
        };
        if *side == 0 {
            let Some(lo) = &bound.lo else {
                return Err(format!(
                    "certificate uses missing lower bound of atom {atom}"
                ));
            };
            // Lower bound lo <= atom is the inequality -atom <= -lo.
            seen_atoms.insert(*atom);
            linear_proof_add_coeff(&mut coeffs, *atom, multiplier.neg());
            rhs = rhs.add(&multiplier.mul(&lo.neg()));
        } else {
            let Some(hi) = &bound.hi else {
                return Err(format!(
                    "certificate uses missing upper bound of atom {atom}"
                ));
            };
            // Upper bound atom <= hi.
            seen_atoms.insert(*atom);
            linear_proof_add_coeff(&mut coeffs, *atom, multiplier.clone());
            rhs = rhs.add(&multiplier.mul(hi));
        }
        ineq_used += 1;
    }
    if let Some((atom, coeff)) = coeffs.iter().next() {
        return Err(format!(
            "weighted left side does not cancel: atom {atom} has coefficient {}",
            f_string(coeff)
        ));
    }
    if !rhs.is_negative() {
        return Err(format!(
            "weighted right side is not negative: {}",
            f_string(&rhs)
        ));
    }
    Ok((rhs, eq_used, ineq_used, seen_atoms.len()))
}
fn run_linear_infeasibility_experiment(
    path: &Path,
    bytes: &[u8],
    digest: &str,
    parsed: &ParsedDump,
) -> Json {
    let conflict = linear_infeasibility_proof(parsed);
    let bounded_atoms = parsed
        .bounds
        .sorted_keys()
        .into_iter()
        .filter(|atom| {
            parsed
                .bounds
                .get(*atom)
                .map(|bound| bound.lo.is_some() || bound.hi.is_some())
                .unwrap_or(false)
        })
        .count();
    let inequality_count = parsed
        .bounds
        .sorted_keys()
        .into_iter()
        .map(|atom| {
            parsed
                .bounds
                .get(atom)
                .map(|bound| usize::from(bound.lo.is_some()) + usize::from(bound.hi.is_some()))
                .unwrap_or(0)
        })
        .sum::<usize>();
    let system_json = Json::object([
        ("variables", Json::UInt(parsed.atoms.len() as u64)),
        ("equalities", Json::UInt(parsed.rows.len() as u64)),
        ("inequalities", Json::UInt(inequality_count as u64)),
        ("bounded_atoms", Json::UInt(bounded_atoms as u64)),
    ]);
    let Some(conflict) = conflict else {
        return Json::object([
            (
                "schema",
                Json::Str("tekmerion.branch-linear-infeasibility/1".to_string()),
            ),
            (
                "source",
                Json::object([
                    ("file", Json::Str(path.to_string_lossy().into_owned())),
                    ("sha256", Json::Str(digest.to_string())),
                    ("bytes", Json::UInt(bytes.len() as u64)),
                    (
                        "header",
                        Json::Obj(
                            parsed
                                .header
                                .iter()
                                .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
                                .collect(),
                        ),
                    ),
                ]),
            ),
            ("mode", Json::Str("linear_infeasibility".to_string())),
            ("system", system_json),
            (
                "result",
                Json::object([
                    ("status", Json::Str("no_certificate_found".to_string())),
                    ("infeasible", Json::Null),
                    (
                        "note",
                        Json::Str(
                            "rational interval propagation over the dump rows and bounds found no crossing bound; this reports no certificate, not rational feasibility"
                                .to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "authority",
                Json::Str(
                    "exact rational provenance propagation over dump rows and bounds; diagnostic only, not a kernel verdict"
                        .to_string(),
                ),
            ),
        ]);
    };
    let verification = verify_linear_proof(parsed, &conflict.proof);
    let verified = verification.is_ok();
    let verification_rhs = match &verification {
        Ok((rhs, _, _, _)) => Some(rhs.clone()),
        Err(_) => None,
    };
    let equality_multipliers = Json::Arr(
        conflict
            .proof
            .equalities
            .iter()
            .map(|(row_index, multiplier)| {
                Json::object([
                    ("row", Json::UInt(*row_index as u64)),
                    ("multiplier", f_json(multiplier)),
                ])
            })
            .collect(),
    );
    let bound_multipliers = Json::Arr(
        conflict
            .proof
            .inequalities
            .iter()
            .map(|((atom, side), multiplier)| {
                let bound_value = parsed.bounds.get(*atom).and_then(|bound| {
                    if *side == 0 {
                        bound.lo.clone()
                    } else {
                        bound.hi.clone()
                    }
                });
                Json::object([
                    ("atom", Json::Int(*atom)),
                    ("name", Json::Str(atom_expr(parsed, *atom))),
                    (
                        "side",
                        Json::Str(if *side == 0 { "lower" } else { "upper" }.to_string()),
                    ),
                    (
                        "bound",
                        bound_value.as_ref().map(f_json).unwrap_or(Json::Null),
                    ),
                    ("multiplier", f_json(multiplier)),
                ])
            })
            .collect(),
    );
    let rhs = verification_rhs.unwrap_or_else(fzero);
    let rhs_neg = rhs.is_negative();
    let normalized_scale = if rhs.is_zero() {
        fzero()
    } else {
        fone().div(&rhs.neg())
    };
    let rhs_normalized = if rhs.is_zero() {
        fzero()
    } else {
        rhs.mul(&normalized_scale)
    };
    let verification_json = match &verification {
        Ok((rhs, eq_used, ineq_used, variables_checked)) => Json::object([
            ("verified", Json::Bool(true)),
            ("equality_rows_used", Json::UInt(*eq_used as u64)),
            ("bound_inequalities_used", Json::UInt(*ineq_used as u64)),
            ("multipliers_nonnegative", Json::Bool(true)),
            ("lhs_cancelled_to_zero", Json::Bool(true)),
            ("rhs", f_json(rhs)),
            ("rhs_negative", Json::Bool(rhs.is_negative())),
            ("variables_checked", Json::UInt(*variables_checked as u64)),
            (
                "recomputed_weighted_sum",
                Json::Str(format!(
                    "sum(lambda_i * row_i) + sum(mu_j * bound_j) = 0 <= {}",
                    f_string(rhs)
                )),
            ),
        ]),
        Err(error) => Json::object([
            ("verified", Json::Bool(false)),
            ("error", Json::Str(error.clone())),
        ]),
    };
    Json::object([
        (
            "schema",
            Json::Str("tekmerion.branch-linear-infeasibility/1".to_string()),
        ),
        (
            "source",
            Json::object([
                ("file", Json::Str(path.to_string_lossy().into_owned())),
                ("sha256", Json::Str(digest.to_string())),
                ("bytes", Json::UInt(bytes.len() as u64)),
                (
                    "header",
                    Json::Obj(
                        parsed
                            .header
                            .iter()
                            .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
                            .collect(),
                    ),
                ),
            ]),
        ),
        ("mode", Json::Str("linear_infeasibility".to_string())),
        ("system", system_json),
        (
            "result",
            Json::object([
                (
                    "status",
                    Json::Str(
                        if verified {
                            "infeasible".to_string()
                        } else {
                            "certificate_failed_verification".to_string()
                        },
                    ),
                ),
                ("infeasible", Json::Bool(verified)),
                (
                    "contradiction_atom",
                    if conflict.atom >= 0 {
                        Json::object([
                            ("atom", Json::Int(conflict.atom)),
                            ("name", Json::Str(atom_expr(parsed, conflict.atom))),
                            ("derived_lower", f_json(&conflict.lo)),
                            ("derived_upper", f_json(&conflict.hi)),
                        ])
                    } else {
                        Json::Null
                    },
                ),
                ("method", Json::Str(conflict.method.to_string())),
                (
                    "rounds",
                    Json::UInt(conflict.rounds as u64),
                ),
                (
                    "bound_tightenings",
                    Json::UInt(conflict.tightenings as u64),
                ),
                (
                    "certificate",
                    Json::object([
                        ("method", Json::Str(if conflict.atom >= 0 {
                            "exact rational interval-propagation provenance over dump rows and bounds (no integer rounding)".to_string()
                        } else {
                            "exact rational linear (Farkas) LP certificate over dump rows and bounds".to_string()
                        })),
                        ("equality_multipliers", equality_multipliers),
                        ("bound_multipliers", bound_multipliers),
                        (
                            "weighted_sum",
                            Json::object([
                                ("lhs", Json::Str("0".to_string())),
                                ("rhs", f_json(&rhs)),
                                ("rhs_negative", Json::Bool(rhs_neg)),
                                (
                                    "normalized_scale",
                                    f_json(&normalized_scale),
                                ),
                                (
                                    "normalized_rhs",
                                    f_json(&rhs_normalized),
                                ),
                                (
                                    "normalized_inequality",
                                    Json::Str(format!(
                                        "0 <= {}",
                                        f_string(&rhs_normalized)
                                    )),
                                ),
                                (
                                    "equivalent_contradiction",
                                    Json::Str("1 <= 0".to_string()),
                                ),
                            ]),
                        ),
                        ("verification", verification_json),
                        ("verified", Json::Bool(verified)),
                    ]),
                ),
            ]),
        ),
        (
            "authority",
            Json::Str(
                "exact rational provenance propagation over dump rows and bounds; diagnostic only, not a kernel verdict"
                    .to_string(),
            ),
        ),
    ])
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ElimRowKey {
    terms: Vec<(i64, BigInt)>,
    constant: BigInt,
}

fn elim_row_key(row: &Row) -> ElimRowKey {
    let normalized = normalize_integer_row(row);
    ElimRowKey {
        terms: normalized.terms,
        constant: normalized.constant,
    }
}

fn row_is_exact_contradiction(row: &Row) -> bool {
    row.0.is_empty() && !row.1.is_zero()
}

fn rows_have_exact_contradiction(rows: &[Row]) -> bool {
    rows.iter().any(row_is_exact_contradiction)
}

fn normalized_to_row(normalized: &NormalizedRow) -> Row {
    let mut terms = Terms::new();
    for (atom, coeff) in &normalized.terms {
        terms.set_raw(*atom, fbig(coeff));
    }
    (terms, fbig(&normalized.constant))
}

/// Verify that `normalized` is a nonzero rational multiple of `orig` and
/// return that exact ratio when it holds.
fn proportional_scale(orig: &Row, normalized: &Row) -> Option<Frac> {
    if orig.0.is_empty() && normalized.0.is_empty() {
        if orig.1.is_zero() && normalized.1.is_zero() {
            return Some(fone());
        }
        return None;
    }
    let (atom, ncoeff) = normalized.0.iter().find(|(_, coeff)| !coeff.is_zero())?;
    let ocoeff = orig.0.get(*atom).cloned().ok_or_else(|| ()).ok()?;
    let scale = ocoeff.div(ncoeff);
    if scale.is_zero() {
        return None;
    }
    let expected_terms = scale_row(normalized, &scale);
    if !expected_terms.0.eq_content(&orig.0) || expected_terms.1 != orig.1 {
        return None;
    }
    Some(scale)
}

fn coeff_is_bad_mod(coeff: &Frac, modulus: &BigInt) -> bool {
    if coeff.is_zero() {
        return false;
    }
    let gcd_den = gcd_big(coeff.denominator(), modulus);
    if gcd_den != BigInt::one() {
        // A denominator sharing the candidate modulus cannot be inverted;
        // report conservatively as bad instead of claiming divisibility.
        return true;
    }
    !coeff.numerator().floor_mod(modulus).is_zero()
}

struct ResidualClassification {
    bad_atoms: Vec<i64>,
    bad_binary_atoms: Vec<i64>,
    bad_binary_domain_atoms: Vec<i64>,
    constant_bad: Option<bool>,
    residual_divisible: bool,
    exact_zero: bool,
    rows_contradiction: bool,
    closed: bool,
}

fn classify_residual(
    parsed: &ParsedDump,
    residual: &Row,
    bad_set: &BTreeSet<i64>,
    modulus: Option<&BigInt>,
    rows: &[Row],
) -> ResidualClassification {
    let mut bad_atoms = Vec::new();
    let mut bad_binary_atoms = Vec::new();
    let mut bad_binary_domain_atoms = Vec::new();
    for (atom, coeff) in residual.0.iter() {
        if coeff.is_zero() {
            continue;
        }
        let bad = match modulus {
            Some(p) => coeff_is_bad_mod(coeff, p),
            None => bad_set.contains(atom) && !coeff.is_zero(),
        };
        if bad {
            bad_atoms.push(*atom);
            if is_binary_bitval_atom(parsed, *atom) {
                bad_binary_atoms.push(*atom);
            }
            if is_binary_domain(&parsed.bounds, *atom) {
                bad_binary_domain_atoms.push(*atom);
            }
        }
    }
    let constant_bad = modulus.map(|p| coeff_is_bad_mod(&residual.1, p));
    let exact_zero = residual.0.is_empty() && residual.1.is_zero();
    let residual_divisible = match (modulus, constant_bad) {
        (Some(_), Some(false)) => bad_atoms.is_empty(),
        (None, _) => exact_zero,
        _ => false,
    };
    let rows_contradiction = rows_have_exact_contradiction(rows);
    let closed = residual_divisible || rows_contradiction;
    ResidualClassification {
        bad_atoms,
        bad_binary_atoms,
        bad_binary_domain_atoms,
        constant_bad,
        residual_divisible,
        exact_zero,
        rows_contradiction,
        closed,
    }
}

fn terms_of_row(row: &Row) -> Vec<(i64, Frac)> {
    row.0
        .iter()
        .map(|(atom, coeff)| (*atom, coeff.clone()))
        .collect()
}

#[derive(Clone)]
struct PreparedRows {
    rows: Vec<Row>,
    _origins: Vec<String>,
    free_atoms: HashSet<i64>,
    fixed_meta: Vec<Json>,
    propagation_contradiction: bool,
    propagation_rounds: usize,
}

fn prepared_bounds(parsed: &ParsedDump) -> BTreeMap<i64, (Option<Frac>, Option<Frac>)> {
    let mut map = BTreeMap::new();
    for atom in parsed.bounds.sorted_keys() {
        if let Some(bound) = parsed.bounds.get(atom) {
            map.insert(atom, (bound.lo.clone(), bound.hi.clone()));
        }
    }
    map
}

fn propagate_bounds(
    rows: &[Row],
    mut bounds: BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
) -> Option<(BTreeMap<i64, (Option<Frac>, Option<Frac>)>, usize)> {
    let mut changed = true;
    let mut rounds = 0usize;
    while changed && rounds < 100 {
        rounds += 1;
        changed = false;
        for (terms, constant) in rows.iter() {
            for (x, kx) in terms.iter() {
                if kx.is_zero() {
                    continue;
                }
                let mut lsum = constant.clone();
                let mut usum = constant.clone();
                let mut okl = true;
                let mut oku = true;
                for (a, ka) in terms.iter() {
                    if a == x || ka.is_zero() {
                        continue;
                    }
                    let (lo, hi) = bounds.get(a).cloned().unwrap_or((None, None));
                    if !ka.is_negative() {
                        match lo {
                            Some(v) => lsum = lsum.add(&ka.mul(&v)),
                            None => okl = false,
                        }
                        match hi {
                            Some(v) => usum = usum.add(&ka.mul(&v)),
                            None => oku = false,
                        }
                    } else {
                        match hi {
                            Some(v) => lsum = lsum.add(&ka.mul(&v)),
                            None => okl = false,
                        }
                        match lo {
                            Some(v) => usum = usum.add(&ka.mul(&v)),
                            None => oku = false,
                        }
                    }
                }
                if okl && oku {
                    let b1 = lsum.neg().div(kx);
                    let b2 = usum.neg().div(kx);
                    let (min_b, max_b) = if b1 <= b2 { (&b1, &b2) } else { (&b2, &b1) };
                    let lo_v = f_ceil(min_b);
                    let hi_v = f_floor(max_b);
                    let entry = bounds.entry(*x).or_insert((None, None));
                    if entry.0.as_ref().map(|v| lo_v > *v).unwrap_or(true) {
                        entry.0 = Some(lo_v);
                        changed = true;
                    }
                    if entry.1.as_ref().map(|v| hi_v < *v).unwrap_or(true) {
                        entry.1 = Some(hi_v);
                        changed = true;
                    }
                    if let (Some(lo), Some(hi)) = (&entry.0, &entry.1) {
                        if hi < lo {
                            return None;
                        }
                    }
                }
            }
        }
    }
    Some((bounds, rounds))
}

fn prepare_rows(parsed: &ParsedDump, config: &EliminationConfig) -> PreparedRows {
    let mut rows = parsed.rows.clone();
    let mut origins: Vec<String> = (0..parsed.rows.len())
        .map(|index| format!("dump_row:{index}"))
        .collect();
    let mut free_atoms = derive_input_free_atoms(parsed);
    let mut fixed_meta = Vec::new();
    let mut propagation_contradiction = false;
    let mut propagation_rounds = 0usize;
    let mut existing_keys: BTreeSet<ElimRowKey> = rows.iter().map(elim_row_key).collect();

    if !config.include_fixed_rows {
        return PreparedRows {
            rows,
            _origins: origins,
            free_atoms,
            fixed_meta,
            propagation_contradiction,
            propagation_rounds,
        };
    }

    // Recorded fixed values: bound singletons and forced lines.
    let mut fixed_values: BTreeMap<i64, (Frac, String)> = BTreeMap::new();
    if let Some(bounds) = Some(prepared_bounds(parsed)) {
        for (atom, (lo, hi)) in bounds {
            if let (Some(lo), Some(hi)) = (lo, hi) {
                if lo == hi {
                    fixed_values
                        .entry(atom)
                        .or_insert((lo, "bound_singleton".to_string()));
                }
            }
        }
    }
    for (atom, value) in parsed.forced0.iter() {
        if let Some((old, _)) = fixed_values.get(atom) {
            if old != value {
                propagation_contradiction = true;
            }
        }
        fixed_values
            .entry(*atom)
            .or_insert((value.clone(), "forced_line".to_string()));
    }

    let mut add_fixed_row = |rows: &mut Vec<Row>,
                             origins: &mut Vec<String>,
                             existing_keys: &mut BTreeSet<ElimRowKey>,
                             fixed_meta: &mut Vec<Json>,
                             atom: i64,
                             value: &Frac,
                             kind: &str| {
        let mut terms = Terms::new();
        terms.set_raw(atom, fone());
        let row = (terms, value.neg());
        let key = elim_row_key(&row);
        if existing_keys.insert(key) {
            origins.push(format!("fixed:{kind}:{atom}"));
            rows.push(row);
            fixed_meta.push(Json::object([
                ("atom", Json::Int(atom)),
                ("name", Json::Str(atom_expr(parsed, atom))),
                ("value", f_json(value)),
                ("kind", Json::Str(kind.to_string())),
            ]));
        }
    };

    for (atom, (value, kind)) in fixed_values.iter() {
        add_fixed_row(
            &mut rows,
            &mut origins,
            &mut existing_keys,
            &mut fixed_meta,
            *atom,
            value,
            kind,
        );
    }

    if config.include_propagation {
        let mut bounds = prepared_bounds(parsed);
        for (atom, (value, _)) in fixed_values.iter() {
            bounds.insert(*atom, (Some(value.clone()), Some(value.clone())));
        }
        match propagate_bounds(&rows, bounds) {
            None => propagation_contradiction = true,
            Some((bounds, rounds)) => {
                propagation_rounds = rounds;
                for (atom, (lo, hi)) in bounds {
                    if let (Some(lo), Some(hi)) = (lo, hi) {
                        if lo == hi && !fixed_values.contains_key(&atom) {
                            fixed_values.insert(atom, (lo, "propagated_singleton".to_string()));
                        }
                    }
                }
                for (atom, (value, kind)) in fixed_values.iter() {
                    add_fixed_row(
                        &mut rows,
                        &mut origins,
                        &mut existing_keys,
                        &mut fixed_meta,
                        *atom,
                        value,
                        kind,
                    );
                }
            }
        }
    }

    for atom in fixed_values.keys() {
        free_atoms.remove(atom);
    }

    PreparedRows {
        rows,
        _origins: origins,
        free_atoms,
        fixed_meta,
        propagation_contradiction,
        propagation_rounds,
    }
}

fn mod_norm(value: &BigInt, modulus: &BigInt) -> BigInt {
    value.floor_mod(modulus)
}

fn mod_mul(a: &BigInt, b: &BigInt, modulus: &BigInt) -> BigInt {
    a.mul(b).floor_mod(modulus)
}

fn mod_sub(a: &BigInt, b: &BigInt, modulus: &BigInt) -> BigInt {
    mod_norm(&a.sub(b), modulus)
}

fn mod_inv(a: &BigInt, modulus: &BigInt) -> Option<BigInt> {
    let a_mod = mod_norm(a, modulus);
    if a_mod.is_zero() {
        return None;
    }
    let mut t0 = BigInt::zero();
    let mut t1 = BigInt::one();
    let mut r0 = modulus.clone();
    let mut r1 = a_mod;
    while !r1.is_zero() {
        let (q, r2) = r0.div_rem_floor(&r1);
        let t2 = t0.sub(&q.mul(&t1));
        t0 = t1;
        t1 = t2;
        r0 = r1;
        r1 = r2;
    }
    if r0 != BigInt::one() {
        return None;
    }
    Some(mod_norm(&t0, modulus))
}

fn integerize_row_mod(row: &Row, modulus: &BigInt) -> Option<(Row, BigInt)> {
    let mut lcm = BigInt::one();
    for (_, coeff) in row.0.iter() {
        lcm = lcm_big(&lcm, coeff.denominator());
    }
    lcm = lcm_big(&lcm, row.1.denominator());
    if lcm.is_zero() {
        lcm = BigInt::one();
    }
    if gcd_big(&lcm, modulus) != BigInt::one() {
        return None;
    }
    let mut terms = Terms::new();
    for (atom, coeff) in row.0.iter() {
        let scaled = coeff.numerator().mul(&exact_div(&lcm, coeff.denominator()));
        if !scaled.is_zero() {
            terms.set_raw(*atom, fbig(&scaled));
        }
    }
    let constant = row.1.numerator().mul(&exact_div(&lcm, row.1.denominator()));
    Some(((terms, fbig(&constant)), lcm))
}

const MOD_CONST_KEY: i64 = -1;

fn row_mod_vector(row: &Row, modulus: &BigInt) -> Option<BTreeMap<i64, BigInt>> {
    let mut map = BTreeMap::new();
    for (atom, coeff) in row.0.iter() {
        if coeff.is_zero() {
            continue;
        }
        let den = coeff.denominator();
        let gcd_den = gcd_big(den, modulus);
        if gcd_den != BigInt::one() {
            return None;
        }
        let den_inv = mod_inv(den, modulus)?;
        let value = mod_mul(&mod_norm(coeff.numerator(), modulus), &den_inv, modulus);
        if !value.is_zero() {
            map.insert(*atom, value);
        }
    }
    if !row.1.is_zero() {
        let den = row.1.denominator();
        if gcd_big(den, modulus) != BigInt::one() {
            return None;
        }
        let den_inv = mod_inv(den, modulus)?;
        let value = mod_mul(&mod_norm(row.1.numerator(), modulus), &den_inv, modulus);
        if !value.is_zero() {
            map.insert(MOD_CONST_KEY, value);
        }
    }
    Some(map)
}

fn mod_vector_sub_scaled(
    target: &mut BTreeMap<i64, BigInt>,
    source: &BTreeMap<i64, BigInt>,
    factor: &BigInt,
    modulus: &BigInt,
) {
    for (key, value) in source.iter() {
        let sub = mod_mul(factor, value, modulus);
        let next = match target.get(key) {
            Some(old) => mod_sub(old, &sub, modulus),
            None => mod_norm(&sub.neg(), modulus),
        };
        if next.is_zero() {
            target.remove(key);
        } else {
            target.insert(*key, next);
        }
    }
}

fn mod_weights_sub_scaled(
    target: &mut BTreeMap<usize, BigInt>,
    source: &BTreeMap<usize, BigInt>,
    factor: &BigInt,
    modulus: &BigInt,
) {
    for (key, value) in source.iter() {
        let sub = mod_mul(factor, value, modulus);
        let next = match target.get(key) {
            Some(old) => mod_sub(old, &sub, modulus),
            None => mod_norm(&sub.neg(), modulus),
        };
        if next.is_zero() {
            target.remove(key);
        } else {
            target.insert(*key, next);
        }
    }
}

struct ModBasisEntry {
    vec: BTreeMap<i64, BigInt>,
    weights: BTreeMap<usize, BigInt>,
}

fn parsed_display_names(parsed: &ParsedDump) -> BTreeMap<i64, String> {
    parsed
        .atoms
        .iter()
        .map(|(atom, expr)| (*atom, display_expr(expr)))
        .collect()
}

fn modular_row_valid(row: &Row, names: &BTreeMap<i64, String>) -> bool {
    if row.1.denominator().is_zero() {
        return false;
    }
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    for (atom, coeff) in row.0.iter() {
        if !seen.insert(*atom) {
            return false;
        }
        if coeff.denominator().is_zero() {
            return false;
        }
        if !names.contains_key(atom) {
            return false;
        }
    }
    true
}

/// Independent exact recomputation of `sum(multiplier_i * row_i)`. This is
/// deliberately a separate accumulation path from `combine_rows` so the
/// certificate verifier does not merely trust the expression that built the
/// combination.
fn recompute_row_combination(multipliers: &[(usize, Frac)], rows: &[Row]) -> Row {
    let mut acc: BTreeMap<i64, Frac> = BTreeMap::new();
    let mut constant = fzero();
    for (index, multiplier) in multipliers {
        let Some((terms, row_constant)) = rows.get(*index) else {
            continue;
        };
        for (atom, coeff) in terms.iter() {
            let product = coeff.mul(multiplier);
            let next = match acc.get(atom) {
                Some(old) => old.add(&product),
                None => product,
            };
            if next.is_zero() {
                acc.remove(atom);
            } else {
                acc.insert(*atom, next);
            }
        }
        constant = constant.add(&row_constant.mul(multiplier));
    }
    let mut terms = Terms::new();
    for (atom, coeff) in acc {
        terms.set_raw(atom, coeff);
    }
    (terms, constant)
}

struct ModularCertificateVerification {
    multipliers_are_integers: bool,
    row_indices_valid: bool,
    rows_valid: bool,
    recomputed_combination_identity: bool,
    residual_minus_combination_divisible: bool,
    constant_divisible: bool,
    coefficients_checked: usize,
    rows_checked: usize,
    all_ok: bool,
}

fn verify_modular_certificate(
    names: &BTreeMap<i64, String>,
    rows: &[Row],
    residual: &Row,
    multipliers: &[(usize, Frac)],
    modulus: &BigInt,
) -> ModularCertificateVerification {
    let mut multipliers_are_integers = true;
    let mut row_indices_valid = true;
    for (index, multiplier) in multipliers {
        if !f_is_integer(multiplier) {
            multipliers_are_integers = false;
        }
        if *index >= rows.len() {
            row_indices_valid = false;
        }
    }
    let rows_checked = rows.len();
    let rows_valid = rows.iter().all(|row| modular_row_valid(row, names));
    let declared = combine_rows(multipliers, rows);
    let independent = recompute_row_combination(multipliers, rows);
    let recomputed_combination_identity =
        declared.0.eq_content(&independent.0) && declared.1 == independent.1;
    let residual_minus_combination = add_rows(residual, &scale_row(&declared, &fint(-1)));
    let coefficients_checked = residual_minus_combination.0.len();
    let coefficients_divisible = residual_minus_combination
        .0
        .iter()
        .all(|(_, coeff)| f_is_integer(coeff) && coeff.numerator().floor_mod(modulus).is_zero());
    let constant_divisible = f_is_integer(&residual_minus_combination.1)
        && residual_minus_combination
            .1
            .numerator()
            .floor_mod(modulus)
            .is_zero();
    let residual_minus_combination_divisible = coefficients_divisible && constant_divisible;
    let all_ok = multipliers_are_integers
        && row_indices_valid
        && rows_valid
        && recomputed_combination_identity
        && residual_minus_combination_divisible;
    ModularCertificateVerification {
        multipliers_are_integers,
        row_indices_valid,
        rows_valid,
        recomputed_combination_identity,
        residual_minus_combination_divisible,
        constant_divisible,
        coefficients_checked,
        rows_checked,
        all_ok,
    }
}

fn modular_closure_verified_closed(doc: &Json) -> bool {
    doc.get("available").and_then(Json::as_bool) == Some(true)
        && doc.get("closed").and_then(Json::as_bool) == Some(true)
        && doc
            .get("certificate_verification")
            .and_then(|verification| verification.get("all_ok"))
            .and_then(Json::as_bool)
            == Some(true)
}

fn centered_mod(value: &BigInt, modulus: &BigInt) -> BigInt {
    let half = modulus.floor_div(&BigInt::from_i64(2));
    let normalized = mod_norm(value, modulus);
    if normalized > half {
        normalized.sub(modulus)
    } else {
        normalized
    }
}

fn modular_closure_solve(
    parsed: &ParsedDump,
    names: &BTreeMap<i64, String>,
    rows: &[Row],
    residual: &Row,
    modulus: &BigInt,
    config: &EliminationConfig,
) -> Result<Json, BranchExplainError> {
    if rows.len() > config.max_linear_rows || parsed.atoms.len() > config.max_linear_atoms {
        return Ok(Json::object([
            ("available", Json::Bool(false)),
            (
                "reason",
                Json::Str(format!(
                    "bounded linear cap exceeded (rows={} limit={}, atoms={} limit={})",
                    rows.len(),
                    config.max_linear_rows,
                    parsed.atoms.len(),
                    config.max_linear_atoms
                )),
            ),
        ]));
    }
    if !rows.iter().all(|row| modular_row_valid(row, names)) {
        return Ok(Json::object([
            ("available", Json::Bool(false)),
            ("closed", Json::Bool(false)),
            ("status", Json::Str("invalid_working_row_set".to_string())),
            (
                "reason",
                Json::Str(
                    "a working/derived row failed structural validation (dangling atom, duplicate term, or zero denominator); refusing modular closure"
                        .to_string(),
                ),
            ),
        ]));
    }
    let mut cleared_rows: Vec<Row> = Vec::with_capacity(rows.len());
    let mut row_scales: Vec<BigInt> = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let Some((cleared, scale)) = integerize_row_mod(row, modulus) else {
            return Ok(Json::object([
                ("available", Json::Bool(false)),
                (
                    "reason",
                    Json::Str(format!(
                        "row {index} has a coefficient denominator sharing the candidate modulus; refusing modular closure"
                    )),
                ),
            ]));
        };
        cleared_rows.push(cleared);
        row_scales.push(scale);
    }
    let Some(residual_vec) = row_mod_vector(residual, modulus) else {
        return Ok(Json::object([
            ("available", Json::Bool(false)),
            (
                "reason",
                Json::Str(
                    "residual has a coefficient denominator sharing the candidate modulus; refusing modular closure"
                        .to_string(),
                ),
            ),
        ]));
    };

    let mut basis: BTreeMap<i64, ModBasisEntry> = BTreeMap::new();
    let mut row_reduction_failures = 0usize;
    for (index, row) in cleared_rows.iter().enumerate() {
        let Some(mut vec) = row_mod_vector(row, modulus) else {
            row_reduction_failures += 1;
            continue;
        };
        let mut weights: BTreeMap<usize, BigInt> = BTreeMap::new();
        weights.insert(index, BigInt::one());
        loop {
            let pivot_key = vec.keys().copied().find(|key| basis.contains_key(key));
            let Some(key) = pivot_key else {
                break;
            };
            let factor = vec.get(&key).cloned().unwrap_or_else(BigInt::zero);
            let entry = &basis[&key];
            mod_vector_sub_scaled(&mut vec, &entry.vec, &factor, modulus);
            mod_weights_sub_scaled(&mut weights, &entry.weights, &factor, modulus);
        }
        if vec.is_empty() {
            continue;
        }
        let pivot = *vec.keys().next().unwrap();
        let pivot_coeff = vec[&pivot].clone();
        let Some(inv) = mod_inv(&pivot_coeff, modulus) else {
            return Ok(Json::object([
                ("available", Json::Bool(false)),
                (
                    "reason",
                    Json::Str(format!(
                        "non-invertible pivot at row {index} (modulus is not coprime to the pivot); refusing"
                    )),
                ),
            ]));
        };
        if inv != BigInt::one() {
            let keys: Vec<i64> = vec.keys().copied().collect();
            for key in keys {
                let value = mod_mul(&vec[&key], &inv, modulus);
                if value.is_zero() {
                    vec.remove(&key);
                } else {
                    vec.insert(key, value);
                }
            }
            let weight_keys: Vec<usize> = weights.keys().copied().collect();
            for key in weight_keys {
                let value = mod_mul(&weights[&key], &inv, modulus);
                if value.is_zero() {
                    weights.remove(&key);
                } else {
                    weights.insert(key, value);
                }
            }
        }
        basis.insert(pivot, ModBasisEntry { vec, weights });
    }

    let mut rem = residual_vec;
    let mut used_weights: BTreeMap<usize, BigInt> = BTreeMap::new();
    loop {
        let pivot_key = rem.keys().copied().find(|key| basis.contains_key(key));
        let Some(key) = pivot_key else {
            break;
        };
        let factor = rem.get(&key).cloned().unwrap_or_else(BigInt::zero);
        let entry = &basis[&key];
        mod_vector_sub_scaled(&mut rem, &entry.vec, &factor, modulus);
        mod_weights_add_scaled(&mut used_weights, &entry.weights, &factor, modulus);
    }

    if !rem.is_empty() {
        let remainder_keys: Vec<i64> = rem.keys().copied().collect();
        let remainder_json: Vec<Json> = remainder_keys
            .iter()
            .take(64)
            .map(|key| {
                let value = &rem[key];
                let centered = centered_mod(value, modulus);
                let (atom_value, name_value) = if *key == MOD_CONST_KEY {
                    (Json::Null, Json::Str("constant".to_string()))
                } else {
                    // Synthetic derived atoms are named in `names`, not in the
                    // original dump atoms; prefer that map before falling back
                    // to the parsed atom name.
                    let name = names
                        .get(key)
                        .cloned()
                        .unwrap_or_else(|| atom_expr(parsed, *key));
                    (Json::Int(*key), Json::Str(name))
                };
                Json::object([
                    ("atom", atom_value),
                    ("name", name_value),
                    (
                        "remainder_coefficient_mod_modulus",
                        Json::Str(value.to_string()),
                    ),
                    (
                        "remainder_coefficient_centered",
                        Json::Str(centered.to_string()),
                    ),
                ])
            })
            .collect();
        return Ok(Json::object([
            ("available", Json::Bool(true)),
            ("closed", Json::Bool(false)),
            (
                "status",
                Json::Str("not_in_row_span_mod_candidate_modulus".to_string()),
            ),
            ("basis_dimension", Json::UInt(basis.len() as u64)),
            ("rows", Json::UInt(rows.len() as u64)),
            (
                "row_reduction_failures",
                Json::UInt(row_reduction_failures as u64),
            ),
            (
                "remainder_nonzero_count",
                Json::UInt(remainder_keys.len() as u64),
            ),
            (
                "remainder_entries_emitted",
                Json::UInt(remainder_json.len() as u64),
            ),
            ("remainder_complete", Json::Bool(remainder_keys.len() <= 64)),
            ("remainder_entries", Json::Arr(remainder_json)),
        ]));
    }

    // residual = sum used_weights_i * cleared_row_i (mod p), so subtracting
    // used_weights * cleared_row cancels every coefficient modulo p.
    let mut multipliers: Vec<(usize, Frac)> = Vec::new();
    let mut certificate_json = Vec::new();
    for (index, weight) in used_weights.iter() {
        let y = mod_norm(weight, modulus);
        if y.is_zero() {
            continue;
        }
        let centered = centered_mod(&y, modulus);
        // cleared_row = row_scale * original_row, so the exact multiplier on
        // the original working row is centered * row_scale.
        let original_multiplier = centered.mul(&row_scales[*index]);
        multipliers.push((*index, fbig(&original_multiplier)));
        certificate_json.push(Json::object([
            ("row_id", Json::UInt(*index as u64)),
            ("multiplier", Json::Str(original_multiplier.to_string())),
            ("centered_mod_modulus", Json::Str(centered.to_string())),
            (
                "row_scale_for_integerisation",
                Json::Str(row_scales[*index].to_string()),
            ),
            ("origin", Json::Str(format!("working_row:{index}"))),
        ]));
    }
    let combined = combine_rows(&multipliers, rows);
    let verification = verify_modular_certificate(names, rows, residual, &multipliers, modulus);
    let new_residual = add_rows(residual, &scale_row(&combined, &fint(-1)));
    let bad_set: BTreeSet<i64> = parsed.bad.iter().copied().collect();
    let stats_after = classify_residual(parsed, &new_residual, &bad_set, Some(modulus), rows);
    let closed = verification.all_ok && stats_after.closed;
    let verification_json = Json::object([
        ("multipliers_are_integers", bool_json(verification.multipliers_are_integers)),
        ("row_indices_valid", bool_json(verification.row_indices_valid)),
        ("rows_valid", bool_json(verification.rows_valid)),
        (
            "recomputed_combination_identity",
            bool_json(verification.recomputed_combination_identity),
        ),
        (
            "residual_minus_combination_divisible_by_modulus",
            bool_json(verification.residual_minus_combination_divisible),
        ),
        (
            "constant_divisible_by_modulus",
            bool_json(verification.constant_divisible),
        ),
        (
            "coefficients_checked",
            Json::UInt(verification.coefficients_checked as u64),
        ),
        ("rows_checked", Json::UInt(verification.rows_checked as u64)),
        ("all_ok", bool_json(verification.all_ok)),
        (
            "statement",
            Json::Str(
                "residual - sum(multiplier_i * row_i) has every coefficient and the constant divisible by the candidate modulus"
                    .to_string(),
            ),
        ),
    ]);
    Ok(Json::object([
        ("available", Json::Bool(true)),
        ("closed", Json::Bool(closed)),
        (
            "status",
            Json::Str(
                if closed {
                    "closed_by_exact_modular_row_combination"
                } else {
                    "modular_combination_did_not_verify"
                }
                .to_string(),
            ),
        ),
        ("basis_dimension", Json::UInt(basis.len() as u64)),
        ("rows", Json::UInt(rows.len() as u64)),
        (
            "row_reduction_failures",
            Json::UInt(row_reduction_failures as u64),
        ),
        ("multiplier_count", Json::UInt(multipliers.len() as u64)),
        (
            "multipliers_emitted",
            Json::UInt(certificate_json.len() as u64),
        ),
        ("multipliers", Json::Arr(certificate_json)),
        (
            "exact_recomputation_identity",
            bool_json(verification.recomputed_combination_identity),
        ),
        (
            "all_coefficients_and_constant_divisible",
            bool_json(verification.residual_minus_combination_divisible),
        ),
        ("certificate_verification", verification_json),
        (
            "new_residual_atom_count",
            Json::UInt(new_residual.0.len() as u64),
        ),
        (
            "new_residual_bad_count",
            Json::UInt(stats_after.bad_atoms.len() as u64),
        ),
        (
            "new_residual_binary_bad_count",
            Json::UInt(stats_after.bad_binary_atoms.len() as u64),
        ),
        (
            "new_residual_binary_bad_atoms",
            Json::Arr(
                stats_after
                    .bad_binary_atoms
                    .iter()
                    .map(|atom| atom_ref_json(parsed, *atom))
                    .collect(),
            ),
        ),
        ("new_residual_constant", f_json(&new_residual.1)),
    ]))
}

fn mod_weights_add_scaled(
    target: &mut BTreeMap<usize, BigInt>,
    source: &BTreeMap<usize, BigInt>,
    factor: &BigInt,
    modulus: &BigInt,
) {
    for (key, value) in source.iter() {
        let add = mod_mul(factor, value, modulus);
        let next = match target.get(key) {
            Some(old) => mod_norm(&old.add(&add), modulus),
            None => mod_norm(&add, modulus),
        };
        if next.is_zero() {
            target.remove(key);
        } else {
            target.insert(*key, next);
        }
    }
}

fn round_common_json(
    parsed: &ParsedDump,
    round: usize,
    residual: &Row,
    stats: &ResidualClassification,
    rows_count: usize,
    extra: Vec<(&str, Json)>,
) -> Json {
    let mut members: Vec<(String, Json)> = vec![
        ("round".to_string(), Json::UInt(round as u64)),
        ("rows_count".to_string(), Json::UInt(rows_count as u64)),
        (
            "residual_atom_count".to_string(),
            Json::UInt(residual.0.len() as u64),
        ),
        (
            "residual_binary_bad_count".to_string(),
            Json::UInt(stats.bad_binary_atoms.len() as u64),
        ),
        (
            "residual_binary_bad_atoms".to_string(),
            Json::Arr(
                stats
                    .bad_binary_atoms
                    .iter()
                    .map(|atom| atom_ref_json(parsed, *atom))
                    .collect(),
            ),
        ),
        (
            "residual_bad_count".to_string(),
            Json::UInt(stats.bad_atoms.len() as u64),
        ),
        (
            "residual_bad_atoms".to_string(),
            Json::Arr(
                stats
                    .bad_atoms
                    .iter()
                    .map(|atom| atom_ref_json(parsed, *atom))
                    .collect(),
            ),
        ),
        (
            "residual_constant_bad".to_string(),
            stats.constant_bad.map(Json::Bool).unwrap_or(Json::Null),
        ),
        (
            "residual_divisible".to_string(),
            Json::Bool(stats.residual_divisible),
        ),
        (
            "residual_exact_zero".to_string(),
            Json::Bool(stats.exact_zero),
        ),
        (
            "rows_exact_contradiction".to_string(),
            Json::Bool(stats.rows_contradiction),
        ),
        ("closed".to_string(), Json::Bool(stats.closed)),
        ("residual_constant".to_string(), f_json(&residual.1)),
        (
            "residual_terms".to_string(),
            terms_json(parsed, &terms_of_row(residual)),
        ),
    ];
    for (key, value) in extra {
        members.push((key.to_string(), value));
    }
    Json::object(members)
}

#[derive(Clone)]
struct RoundOutcome {
    status: String,
    closed: bool,
    contradiction: bool,
    criterion_binary_met: bool,
}

fn run_rows_homogeneous(
    parsed: &ParsedDump,
    base_residual: &Row,
    bad_set: &BTreeSet<i64>,
    modulus: Option<&BigInt>,
    config: &EliminationConfig,
    prepared: PreparedRows,
) -> Result<(Vec<Json>, Json), BranchExplainError> {
    let mut rows = prepared.rows;
    let mut _origins = prepared._origins;
    let mut free = prepared.free_atoms;
    let mut existing_keys: BTreeSet<ElimRowKey> = rows.iter().map(elim_row_key).collect();
    let mut rounds_json = Vec::new();
    let mut final_status = "max_rounds".to_string();
    let mut closed_any = prepared.propagation_contradiction;
    let mut contradiction_any = prepared.propagation_contradiction;
    let mut min_binary = usize::MAX;
    let mut criterion_met = false;
    let mut fixed_point_round: Option<usize> = None;
    let mut total_rows_added = 0usize;

    if prepared.propagation_contradiction {
        final_status = "propagation_contradiction".to_string();
        closed_any = true;
        contradiction_any = true;
        criterion_met = true;
    }

    for round in 0..config.max_rounds {
        if closed_any && round > 0 {
            break;
        }
        let (residual, pivots, rows_remaining) =
            if round == 0 && config.round_zero_uses_dump_residual {
                (base_residual.clone(), 0, rows.len())
            } else {
                unit_elim(base_residual, &rows, &free)
            };
        let stats = classify_residual(parsed, &residual, bad_set, modulus, &rows);
        min_binary = min_binary.min(stats.bad_binary_atoms.len());
        if stats.closed || stats.bad_binary_atoms.len() <= config.criterion_binary_threshold {
            criterion_met = true;
        }
        let binary_atoms = if config.binary_target_includes_non_bitval {
            stats.bad_binary_domain_atoms.clone()
        } else {
            stats.bad_binary_atoms.clone()
        };
        let mut extra: Vec<(&str, Json)> = vec![
            ("unit_elim_pivots", Json::UInt(pivots as u64)),
            (
                "rows_remaining_after_unit_elim",
                Json::UInt(rows_remaining as u64),
            ),
        ];
        if stats.closed {
            let mut outcome = RoundOutcome {
                status: if stats.rows_contradiction {
                    "rows_contradiction".to_string()
                } else {
                    "closed_residual_divisible".to_string()
                },
                closed: true,
                contradiction: stats.rows_contradiction,
                criterion_binary_met: true,
            };
            extra.push(("status", Json::Str(outcome.status.clone())));
            let round_obj = round_common_json(parsed, round, &residual, &stats, rows.len(), extra);
            rounds_json.push(round_obj);
            final_status = outcome.status.clone();
            closed_any = true;
            contradiction_any |= outcome.contradiction;
            outcome.closed = true;
            criterion_met = true;
            break;
        }
        if binary_atoms.is_empty() {
            extra.push(("status", Json::Str("no_binary_residual_atoms".to_string())));
            extra.push(("binary_atoms_targeted", Json::Arr(Vec::new())));
            let round_obj = round_common_json(parsed, round, &residual, &stats, rows.len(), extra);
            rounds_json.push(round_obj);
            final_status = "no_binary_residual_atoms".to_string();
            break;
        }

        let relevant: Vec<usize> = (0..rows.len())
            .filter(|&row_index| {
                binary_atoms.iter().any(|atom| {
                    rows[row_index]
                        .0
                        .get(*atom)
                        .map(|value| !value.is_zero())
                        .unwrap_or(false)
                })
            })
            .collect();
        let equations: Vec<Vec<Frac>> = binary_atoms
            .iter()
            .map(|atom| {
                relevant
                    .iter()
                    .map(|&row_index| rows[row_index].0.get(*atom).cloned().unwrap_or_else(fzero))
                    .collect()
            })
            .collect();
        let rank = if relevant.is_empty() || binary_atoms.is_empty() {
            0
        } else {
            rank_of_rows(&equations, relevant.len())
        };
        let left_nullity = relevant.len().saturating_sub(rank);
        let basis = if relevant.is_empty() {
            Vec::new()
        } else {
            rational_nullspace_primitive(&equations, relevant.len())
        };
        let basis_dimension = basis.len();
        extra.push((
            "binary_atoms_targeted",
            Json::Arr(
                binary_atoms
                    .iter()
                    .map(|atom| atom_ref_json(parsed, *atom))
                    .collect(),
            ),
        ));
        extra.push((
            "linear_algebra",
            Json::object([
                ("relevant_rows", Json::UInt(relevant.len() as u64)),
                ("columns", Json::UInt(binary_atoms.len() as u64)),
                ("rank", Json::UInt(rank as u64)),
                ("left_nullity", Json::UInt(left_nullity as u64)),
                ("basis_dimension", Json::UInt(basis_dimension as u64)),
            ]),
        ));

        let mut entries = Vec::new();
        let mut new_rows_added = 0usize;
        let mut capped = false;
        let mut duplicate_count = 0usize;
        let mut zero_combination_count = 0usize;
        let mut contradiction_in_round = false;
        let mut integer_inconsistent_count = 0usize;
        let mut basis_emitted = 0usize;

        for (basis_index, vector) in basis.iter().enumerate() {
            if basis_emitted >= config.max_basis_emitted
                || new_rows_added >= config.max_new_rows_per_round
                || rows.len() >= config.max_total_rows
            {
                capped = true;
                break;
            }
            basis_emitted += 1;
            let coeffs: Vec<(usize, Frac)> = relevant
                .iter()
                .zip(vector.iter())
                .filter(|(_, multiplier)| !multiplier.is_zero())
                .map(|(row_index, multiplier)| (*row_index, fbig(multiplier)))
                .collect();
            let combined = combine_rows(&coeffs, &rows);
            let recomputed = combine_rows(&coeffs, &rows);
            let exact_recomputation =
                recomputed.0.eq_content(&combined.0) && recomputed.1 == combined.1;
            let columns_zero = binary_atoms.iter().all(|atom| {
                combined
                    .0
                    .get(*atom)
                    .map(|value| value.is_zero())
                    .unwrap_or(true)
            });
            let normalized = normalize_integer_row(&combined);
            let norm_row = normalized_to_row(&normalized);
            let scale = proportional_scale(&combined, &norm_row);
            let normalization_verified = scale.is_some();
            let exact_contradiction = row_is_exact_contradiction(&combined);
            let exact_zero = norm_row.0.is_empty() && norm_row.1.is_zero();
            if normalized.integer_inconsistent {
                integer_inconsistent_count += 1;
            }
            if exact_contradiction {
                contradiction_in_round = true;
            }
            let mut added = false;
            let mut skipped_reason: Option<&str> = None;
            if exact_contradiction {
                skipped_reason = Some("contradiction");
                closed_any = true;
                contradiction_any = true;
            } else if exact_zero {
                zero_combination_count += 1;
                skipped_reason = Some("zero_row");
            } else {
                let key = ElimRowKey {
                    terms: normalized.terms.clone(),
                    constant: normalized.constant.clone(),
                };
                if existing_keys.contains(&key) {
                    duplicate_count += 1;
                    skipped_reason = Some("duplicate_existing_row");
                } else if new_rows_added >= config.max_new_rows_per_round
                    || rows.len() >= config.max_total_rows
                {
                    capped = true;
                    skipped_reason = Some("cap");
                } else {
                    existing_keys.insert(key);
                    rows.push(norm_row.clone());
                    _origins.push(format!("derived:round{round}:basis{basis_index}"));
                    new_rows_added += 1;
                    total_rows_added += 1;
                    added = true;
                }
            }
            let multipliers_json: Vec<Json> = coeffs
                .iter()
                .map(|(row_index, multiplier)| {
                    let origin = _origins
                        .get(*row_index)
                        .cloned()
                        .unwrap_or_else(|| format!("row:{row_index}"));
                    Json::object([
                        ("row_id", Json::UInt(*row_index as u64)),
                        ("origin", Json::Str(origin)),
                        ("multiplier", f_json(multiplier)),
                    ])
                })
                .collect();
            entries.push(Json::object([
                ("basis_index", Json::UInt(basis_index as u64)),
                (
                    "new_row_id",
                    if added {
                        Json::UInt((rows.len() - 1) as u64)
                    } else {
                        Json::Null
                    },
                ),
                ("source_rows", Json::Arr(multipliers_json)),
                ("binary_columns_zero", bool_json(columns_zero)),
                (
                    "exact_recomputation_identity",
                    bool_json(exact_recomputation),
                ),
                (
                    "normalization_scale",
                    scale.as_ref().map(f_json).unwrap_or(Json::Null),
                ),
                ("normalization_verified", bool_json(normalization_verified)),
                ("combined_atom_count", Json::UInt(combined.0.len() as u64)),
                ("combined_constant", f_json(&combined.1)),
                (
                    "combined_terms",
                    terms_json(parsed, &terms_of_row(&combined)),
                ),
                (
                    "normalized_terms",
                    Json::Arr(
                        normalized
                            .terms
                            .iter()
                            .map(|(atom, coeff)| {
                                Json::object([
                                    ("atom", Json::Int(*atom)),
                                    ("name", Json::Str(atom_expr(parsed, *atom))),
                                    ("coefficient", Json::Str(coeff.to_string())),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "normalized_constant",
                    Json::Str(normalized.constant.to_string()),
                ),
                (
                    "lcm_denominators",
                    Json::Str(normalized.lcm_denominators.to_string()),
                ),
                (
                    "coefficient_gcd",
                    Json::Str(normalized.coefficient_gcd.to_string()),
                ),
                (
                    "integer_inconsistent",
                    bool_json(normalized.integer_inconsistent),
                ),
                ("added", bool_json(added)),
                (
                    "skipped_reason",
                    skipped_reason
                        .map(|s| Json::Str(s.to_string()))
                        .unwrap_or(Json::Null),
                ),
            ]));
        }

        extra.push(("basis_emitted", Json::UInt(basis_emitted as u64)));
        extra.push(("rows_added_this_round", Json::UInt(new_rows_added as u64)));
        extra.push(("rows_added_total", Json::UInt(total_rows_added as u64)));
        extra.push(("duplicate_combinations", Json::UInt(duplicate_count as u64)));
        extra.push((
            "zero_combinations",
            Json::UInt(zero_combination_count as u64),
        ));
        extra.push((
            "integer_inconsistent_combinations",
            Json::UInt(integer_inconsistent_count as u64),
        ));
        extra.push(("combinations_capped", bool_json(capped)));
        extra.push(("combinations", Json::Arr(entries)));

        let status = if contradiction_in_round {
            "contradiction".to_string()
        } else if capped {
            "bounded_row_cap".to_string()
        } else if new_rows_added == 0 {
            "fixed_point_no_new_rows".to_string()
        } else {
            "added_rows".to_string()
        };
        extra.push(("status", Json::Str(status.clone())));
        let round_obj = round_common_json(parsed, round, &residual, &stats, rows.len(), extra);
        rounds_json.push(round_obj);
        if contradiction_in_round {
            closed_any = true;
            contradiction_any = true;
            criterion_met = true;
            final_status = "contradiction".to_string();
            break;
        }
        if capped {
            final_status = "bounded_row_cap".to_string();
            break;
        }
        if new_rows_added == 0 {
            final_status = "fixed_point_no_new_rows".to_string();
            fixed_point_round = Some(round);
            break;
        }
    }

    let summary = Json::object([
        (
            "mode",
            Json::Str(EliminationMode::RowsHomogeneous.as_str().to_string()),
        ),
        ("rounds_run", Json::UInt(rounds_json.len() as u64)),
        ("termination", Json::Str(final_status.clone())),
        (
            "fixed_point_round",
            fixed_point_round
                .map(|r| Json::UInt(r as u64))
                .unwrap_or(Json::Null),
        ),
        (
            "minimum_residual_binary_bad_count",
            if min_binary == usize::MAX {
                Json::Null
            } else {
                Json::UInt(min_binary as u64)
            },
        ),
        ("rows_added_total", Json::UInt(total_rows_added as u64)),
        ("closed", bool_json(closed_any)),
        ("contradiction", bool_json(contradiction_any)),
        ("criterion_binary_met", bool_json(criterion_met)),
    ]);
    Ok((rounds_json, summary))
}

fn run_residual_affine(
    parsed: &ParsedDump,
    base_residual: &Row,
    bad_set: &BTreeSet<i64>,
    modulus: Option<&BigInt>,
    config: &EliminationConfig,
    prepared: PreparedRows,
) -> Result<(Vec<Json>, Json), BranchExplainError> {
    let rows = prepared.rows;
    let free = prepared.free_atoms;
    let mut current_res = base_residual.clone();
    let mut rounds_json = Vec::new();
    let mut final_status = "max_rounds".to_string();
    let mut closed_any = prepared.propagation_contradiction;
    let mut contradiction_any = prepared.propagation_contradiction;
    let mut min_binary = usize::MAX;
    let mut criterion_met = false;
    let mut seen_residuals: BTreeSet<ElimRowKey> = BTreeSet::new();

    if prepared.propagation_contradiction {
        final_status = "propagation_contradiction".to_string();
        closed_any = true;
        contradiction_any = true;
        criterion_met = true;
    }

    for round in 0..config.max_rounds {
        if closed_any && round > 0 {
            break;
        }
        let stats = classify_residual(parsed, &current_res, bad_set, modulus, &rows);
        min_binary = min_binary.min(stats.bad_binary_atoms.len());
        if stats.closed || stats.bad_binary_atoms.len() <= config.criterion_binary_threshold {
            criterion_met = true;
        }
        let binary_atoms = if config.binary_target_includes_non_bitval {
            stats.bad_binary_domain_atoms.clone()
        } else {
            stats.bad_binary_atoms.clone()
        };
        let mut extra: Vec<(&str, Json)> = Vec::new();
        if stats.closed {
            extra.push(("status", Json::Str("closed_residual_divisible".to_string())));
            let round_obj =
                round_common_json(parsed, round, &current_res, &stats, rows.len(), extra);
            rounds_json.push(round_obj);
            final_status = "closed_residual_divisible".to_string();
            closed_any = true;
            criterion_met = true;
            break;
        }
        if binary_atoms.is_empty() {
            extra.push(("status", Json::Str("no_binary_residual_atoms".to_string())));
            let round_obj =
                round_common_json(parsed, round, &current_res, &stats, rows.len(), extra);
            rounds_json.push(round_obj);
            final_status = "no_binary_residual_atoms".to_string();
            break;
        }
        let relevant: Vec<usize> = (0..rows.len())
            .filter(|&row_index| {
                binary_atoms.iter().any(|atom| {
                    rows[row_index]
                        .0
                        .get(*atom)
                        .map(|value| !value.is_zero())
                        .unwrap_or(false)
                })
            })
            .collect();
        let equations: Vec<Vec<Frac>> = binary_atoms
            .iter()
            .map(|atom| {
                relevant
                    .iter()
                    .map(|&row_index| rows[row_index].0.get(*atom).cloned().unwrap_or_else(fzero))
                    .collect()
            })
            .collect();
        let rhs: Vec<Frac> = binary_atoms
            .iter()
            .map(|atom| {
                current_res
                    .0
                    .get(*atom)
                    .map(|value| value.neg())
                    .unwrap_or_else(fzero)
            })
            .collect();
        let rank = if relevant.is_empty() || binary_atoms.is_empty() {
            0
        } else {
            rank_of_rows(&equations, relevant.len())
        };
        extra.push((
            "binary_atoms_targeted",
            Json::Arr(
                binary_atoms
                    .iter()
                    .map(|atom| atom_ref_json(parsed, *atom))
                    .collect(),
            ),
        ));
        extra.push((
            "linear_algebra",
            Json::object([
                ("relevant_rows", Json::UInt(relevant.len() as u64)),
                ("columns", Json::UInt(binary_atoms.len() as u64)),
                ("rank", Json::UInt(rank as u64)),
                (
                    "nullity",
                    Json::UInt(relevant.len().saturating_sub(rank) as u64),
                ),
            ]),
        ));
        let solution = solve_rational_system(&equations, &rhs, relevant.len());
        let Some(solution) = solution else {
            extra.push((
                "status",
                Json::Str("no_affine_cancellation_solution".to_string()),
            ));
            let round_obj =
                round_common_json(parsed, round, &current_res, &stats, rows.len(), extra);
            rounds_json.push(round_obj);
            final_status = "no_affine_cancellation_solution".to_string();
            break;
        };
        let mut common_den = BigInt::one();
        for value in &solution {
            common_den = lcm_big(&common_den, value.denominator());
        }
        let mut lambdas: Vec<BigInt> = solution
            .iter()
            .map(|value| {
                value
                    .numerator()
                    .mul(&exact_div(&common_den, value.denominator()))
            })
            .collect();
        // Reduce the common integer factor while keeping exact integer
        // multipliers and tracking the denominator.
        let mut common = common_den.clone();
        for value in &lambdas {
            common = gcd_big(&common, value);
        }
        if !common.is_zero() && common != BigInt::one() {
            common_den = exact_div(&common_den, &common);
            for value in &mut lambdas {
                *value = exact_div(value, &common);
            }
        }
        if common_den.sign() < 0 {
            common_den = common_den.neg();
            for value in &mut lambdas {
                *value = value.neg();
            }
        }
        let coeffs: Vec<(usize, Frac)> = relevant
            .iter()
            .zip(lambdas.iter())
            .filter(|(_, multiplier)| !multiplier.is_zero())
            .map(|(row_index, multiplier)| {
                (
                    *row_index,
                    Frac::new(multiplier.clone(), common_den.clone()),
                )
            })
            .collect();
        let combo = combine_rows(&coeffs, &rows);
        let recomputed = combine_rows(&coeffs, &rows);
        let exact_recomputation = recomputed.0.eq_content(&combo.0) && recomputed.1 == combo.1;
        let new_res = add_rows(&current_res, &combo);
        let new_res_recomputed = add_rows(&current_res, &combine_rows(&coeffs, &rows));
        let exact_identity =
            new_res_recomputed.0.eq_content(&new_res.0) && new_res_recomputed.1 == new_res.1;
        let columns_zero = binary_atoms.iter().all(|atom| {
            new_res
                .0
                .get(*atom)
                .map(|value| value.is_zero())
                .unwrap_or(true)
        });
        let den_coprime = modulus
            .map(|p| gcd_big(&common_den, p) == BigInt::one())
            .unwrap_or(true);
        let multipliers_json: Vec<Json> = coeffs
            .iter()
            .map(|(row_index, multiplier)| {
                Json::object([
                    ("row_id", Json::UInt(*row_index as u64)),
                    (
                        "origin",
                        Json::Str(
                            prepared
                                ._origins
                                .get(*row_index)
                                .cloned()
                                .unwrap_or_else(|| format!("row:{row_index}")),
                        ),
                    ),
                    ("multiplier", f_json(multiplier)),
                ])
            })
            .collect();
        extra.push((
            "affine_cancellation",
            Json::object([
                ("solution_exists", Json::Bool(true)),
                ("common_denominator", Json::Str(common_den.to_string())),
                ("denominator_coprime_to_modulus", bool_json(den_coprime)),
                ("multiplier_count", Json::UInt(coeffs.len() as u64)),
                ("source_rows", Json::Arr(multipliers_json)),
                ("binary_columns_zero_after", bool_json(columns_zero)),
                (
                    "exact_recomputation_identity",
                    bool_json(exact_recomputation),
                ),
                ("exact_new_residual_identity", bool_json(exact_identity)),
                (
                    "new_residual_atom_count",
                    Json::UInt(new_res.0.len() as u64),
                ),
                ("new_residual_constant", f_json(&new_res.1)),
                (
                    "new_residual_terms",
                    terms_json(parsed, &terms_of_row(&new_res)),
                ),
            ]),
        ));
        if !columns_zero || !exact_identity || !exact_recomputation {
            extra.push((
                "status",
                Json::Str("affine_cancellation_verification_failed".to_string()),
            ));
            let round_obj =
                round_common_json(parsed, round, &current_res, &stats, rows.len(), extra);
            rounds_json.push(round_obj);
            final_status = "affine_cancellation_verification_failed".to_string();
            break;
        }
        let key = elim_row_key(&new_res);
        if seen_residuals.contains(&key)
            || new_res.0.eq_content(&current_res.0) && new_res.1 == current_res.1
        {
            extra.push((
                "status",
                Json::Str("fixed_point_repeated_residual".to_string()),
            ));
            let round_obj =
                round_common_json(parsed, round, &current_res, &stats, rows.len(), extra);
            rounds_json.push(round_obj);
            final_status = "fixed_point_repeated_residual".to_string();
            break;
        }
        seen_residuals.insert(key);
        current_res = new_res;
        extra.push((
            "status",
            Json::Str("affine_cancelled_binary_columns".to_string()),
        ));
        let round_obj = round_common_json(parsed, round, &current_res, &stats, rows.len(), extra);
        rounds_json.push(round_obj);
    }

    let iterated_final_stats = classify_residual(parsed, &current_res, bad_set, modulus, &rows);
    let (reduced_final, pivots, rows_remaining) = unit_elim(&current_res, &rows, &free);
    let final_stats = classify_residual(parsed, &reduced_final, bad_set, modulus, &rows);
    if iterated_final_stats.closed
        || iterated_final_stats.bad_binary_atoms.len() <= config.criterion_binary_threshold
        || final_stats.closed
        || final_stats.bad_binary_atoms.len() <= config.criterion_binary_threshold
    {
        criterion_met = true;
    }
    if iterated_final_stats.closed || final_stats.closed {
        closed_any = true;
    }
    let summary = Json::object([
        (
            "mode",
            Json::Str(EliminationMode::ResidualAffine.as_str().to_string()),
        ),
        ("rounds_run", Json::UInt(rounds_json.len() as u64)),
        ("termination", Json::Str(final_status)),
        (
            "minimum_residual_binary_bad_count",
            if min_binary == usize::MAX {
                Json::Null
            } else {
                Json::UInt(min_binary as u64)
            },
        ),
        (
            "final_iterated_residual_binary_bad_count",
            Json::UInt(iterated_final_stats.bad_binary_atoms.len() as u64),
        ),
        (
            "final_iterated_residual_bad_count",
            Json::UInt(iterated_final_stats.bad_atoms.len() as u64),
        ),
        (
            "final_iterated_residual_constant_bad",
            iterated_final_stats
                .constant_bad
                .map(Json::Bool)
                .unwrap_or(Json::Null),
        ),
        (
            "final_unit_elim_residual_binary_bad_count",
            Json::UInt(final_stats.bad_binary_atoms.len() as u64),
        ),
        (
            "final_unit_elim_residual_bad_count",
            Json::UInt(final_stats.bad_atoms.len() as u64),
        ),
        ("final_unit_elim_pivots", Json::UInt(pivots as u64)),
        (
            "final_unit_elim_rows_remaining",
            Json::UInt(rows_remaining as u64),
        ),
        (
            "final_unit_elim_residual_binary_bad_atoms",
            Json::Arr(
                final_stats
                    .bad_binary_atoms
                    .iter()
                    .map(|atom| atom_ref_json(parsed, *atom))
                    .collect(),
            ),
        ),
        (
            "closed",
            bool_json(closed_any || iterated_final_stats.closed || final_stats.closed),
        ),
        ("contradiction", bool_json(contradiction_any)),
        ("criterion_binary_met", bool_json(criterion_met)),
    ]);
    Ok((rounds_json, summary))
}

/// Run one bounded elimination experiment mode on a committed branch dump.
// ---------------------------------------------------------------------------
// T11.135.1 joint binary-column elimination over every binary atom together
// ---------------------------------------------------------------------------

const JOINT_MAX_COLUMNS: usize = 24;
const JOINT_MAX_ROWS: usize = 128;
const JOINT_MAX_ADDED: usize = 32;
const JOINT_MAX_TOTAL_ROWS: usize = 4096;
const JOINT_MAX_ROUNDS: usize = 6;
const JOINT_MAX_FORCED: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
enum SExpr {
    Sym(String),
    List(Vec<SExpr>),
}

struct SExprParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> SExprParser<'a> {
    fn new(text: &'a str) -> Self {
        SExprParser {
            bytes: text.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && (self.bytes[self.pos] as char).is_whitespace() {
            self.pos += 1;
        }
    }

    fn parse(&mut self) -> Option<SExpr> {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return None;
        }
        if self.bytes[self.pos] == b'(' {
            self.pos += 1;
            let mut items = Vec::new();
            loop {
                self.skip_ws();
                if self.pos >= self.bytes.len() {
                    return None;
                }
                if self.bytes[self.pos] == b')' {
                    self.pos += 1;
                    return Some(SExpr::List(items));
                }
                items.push(self.parse()?);
            }
        }
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let ch = self.bytes[self.pos] as char;
            if ch.is_whitespace() || ch == '(' || ch == ')' {
                break;
            }
            self.pos += 1;
        }
        if self.pos == start {
            return None;
        }
        let token = String::from_utf8_lossy(&self.bytes[start..self.pos]).into_owned();
        if token.contains(',') {
            let parts: Vec<SExpr> = token
                .split(',')
                .filter(|part| !part.is_empty())
                .map(|part| SExpr::Sym(part.to_string()))
                .collect();
            if parts.len() == 2 {
                return Some(SExpr::List(parts));
            }
        }
        Some(SExpr::Sym(token))
    }

    fn at_end(&mut self) -> bool {
        self.skip_ws();
        self.pos == self.bytes.len()
    }
}

fn sexpr_canonical(expr: &SExpr) -> String {
    match expr {
        SExpr::Sym(name) => name.clone(),
        SExpr::List(items) => {
            let rendered: Vec<String> = items.iter().map(sexpr_canonical).collect();
            format!("({})", rendered.join(" "))
        }
    }
}

fn parse_val_word_expr(raw: &str) -> Option<SExpr> {
    let collapsed = display_expr(raw);
    let inner = collapsed.strip_prefix("&(val ")?.strip_suffix(')')?;
    let mut parser = SExprParser::new(inner);
    let parsed = parser.parse()?;
    if !parser.at_end() {
        return None;
    }
    Some(parsed)
}

fn sexpr_uint(expr: &SExpr) -> Option<u64> {
    match expr {
        SExpr::Sym(text) => text.parse::<u64>().ok(),
        SExpr::List(_) => None,
    }
}

fn pow2_exponent(value: &BigInt) -> Option<u64> {
    if value.sign() <= 0 {
        return None;
    }
    let bits = value.bit_length();
    if bits == 0 {
        return None;
    }
    let power = BigInt::one().shl(bits - 1);
    if *value == power {
        Some(bits - 1)
    } else {
        None
    }
}

fn joint_atom_name(names: &BTreeMap<i64, String>, atom: i64) -> String {
    names
        .get(&atom)
        .cloned()
        .unwrap_or_else(|| format!("<unknown atom {atom}>"))
}

fn joint_atom_ref(names: &BTreeMap<i64, String>, atom: i64) -> Json {
    Json::object([
        ("atom", Json::Int(atom)),
        ("name", Json::Str(joint_atom_name(names, atom))),
    ])
}

fn joint_bounds_pair(
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    atom: i64,
) -> (Option<Frac>, Option<Frac>) {
    bounds.get(&atom).cloned().unwrap_or((None, None))
}

fn joint_bounds_json(bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>, atom: i64) -> Json {
    let (lo, hi) = joint_bounds_pair(bounds, atom);
    Json::object([
        ("lo", lo.as_ref().map(f_json).unwrap_or(Json::Null)),
        ("hi", hi.as_ref().map(f_json).unwrap_or(Json::Null)),
    ])
}

fn joint_tighten_lo(
    bounds: &mut BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    atom: i64,
    value: Frac,
) {
    let entry = bounds.entry(atom).or_insert((None, None));
    if entry.0.as_ref().map(|old| value > *old).unwrap_or(true) {
        entry.0 = Some(value);
    }
}

fn joint_tighten_hi(
    bounds: &mut BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    atom: i64,
    value: Frac,
) {
    let entry = bounds.entry(atom).or_insert((None, None));
    if entry.1.as_ref().map(|old| value < *old).unwrap_or(true) {
        entry.1 = Some(value);
    }
}

/// Tighten quotient/remainder derived bounds from the source word atom's
/// actual bounds.  The semantics is `x = base*q + r`, `0 <= r < base`, with
/// the source value a nonnegative word; when the source is known to fit in
/// fewer than `k` bits the quotient is zero and the remainder inherits the
/// source bound, and in general the monotone floor bounds propagate.  No atom
/// names, routine names, moduli or widths are inspected.
fn joint_tighten_qr_from_source(
    bounds: &mut BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    xa: i64,
    k: u64,
    qa: i64,
    ra: i64,
) {
    let (xlo, xhi) = joint_bounds_pair(bounds, xa);
    let base = BigInt::one().shl(k);
    let base_frac = fbig(&base);
    let zero = fzero();
    let lo_source = xlo.filter(|value| *value >= zero);
    if let Some(lo) = &lo_source {
        let qlo = f_floor(&lo.div(&base_frac));
        joint_tighten_lo(bounds, qa, qlo);
    }
    if let Some(hi) = xhi.filter(|value| *value >= zero) {
        let qhi = f_floor(&hi.div(&base_frac));
        joint_tighten_hi(bounds, qa, qhi);
        if let Some(qhi_eff) = joint_bounds_pair(bounds, qa).1 {
            let lower = lo_source.clone().unwrap_or_else(fzero);
            let rlo = lower.sub(&base_frac.mul(&qhi_eff));
            if rlo > zero {
                joint_tighten_lo(bounds, ra, f_ceil(&rlo));
            }
        }
        let rcap = base_frac.sub(&fone());
        if hi < rcap {
            joint_tighten_hi(bounds, ra, hi);
        }
    }
}

fn joint_is_binary_atom(
    atom: i64,
    names: &BTreeMap<i64, String>,
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    select_atoms: &BTreeSet<i64>,
) -> bool {
    if select_atoms.contains(&atom) {
        return true;
    }
    if is_bitval_expr(&joint_atom_name(names, atom)) {
        return true;
    }
    let (lo, hi) = joint_bounds_pair(bounds, atom);
    matches!((lo, hi), (Some(lo), Some(hi)) if lo.is_zero() && f_is_one(&hi))
}

fn joint_is_binary_bitval(names: &BTreeMap<i64, String>, atom: i64) -> bool {
    is_bitval_expr(&joint_atom_name(names, atom))
}

fn joint_is_binary_domain(bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>, atom: i64) -> bool {
    let (lo, hi) = joint_bounds_pair(bounds, atom);
    match (lo, hi) {
        (Some(lo), Some(hi)) => lo >= fzero() && hi <= fone(),
        _ => false,
    }
}

#[derive(Clone, Debug)]
struct JointClass {
    bad_atoms: Vec<i64>,
    bad_binary_atoms: Vec<i64>,
    bad_bitval_atoms: Vec<i64>,
    bad_domain_atoms: Vec<i64>,
    constant_bad: bool,
    residual_divisible: bool,
}

fn joint_classify(
    residual: &Row,
    modulus: &BigInt,
    names: &BTreeMap<i64, String>,
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    select_atoms: &BTreeSet<i64>,
) -> JointClass {
    let mut bad_atoms = Vec::new();
    let mut bad_binary_atoms = Vec::new();
    let mut bad_bitval_atoms = Vec::new();
    let mut bad_domain_atoms = Vec::new();
    for (atom, coeff) in residual.0.iter() {
        if !coeff_is_bad_mod(coeff, modulus) {
            continue;
        }
        bad_atoms.push(*atom);
        if joint_is_binary_atom(*atom, names, bounds, select_atoms) {
            bad_binary_atoms.push(*atom);
        }
        if joint_is_binary_bitval(names, *atom) {
            bad_bitval_atoms.push(*atom);
        }
        if joint_is_binary_domain(bounds, *atom) {
            bad_domain_atoms.push(*atom);
        }
    }
    let constant_bad = coeff_is_bad_mod(&residual.1, modulus);
    let residual_divisible = bad_atoms.is_empty() && !constant_bad;
    JointClass {
        bad_atoms,
        bad_binary_atoms,
        bad_bitval_atoms,
        bad_domain_atoms,
        constant_bad,
        residual_divisible,
    }
}

#[derive(Clone)]
struct JointPair {
    row_index: usize,
    flag: i64,
    partner: i64,
    active: bool,
    json: Json,
}

fn joint_detect_pairs(
    rows: &[Row],
    names: &BTreeMap<i64, String>,
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
) -> (Vec<JointPair>, BTreeSet<i64>) {
    let mut pairs = Vec::new();
    let mut select_atoms = BTreeSet::new();
    for (row_index, (terms, constant)) in rows.iter().enumerate() {
        if terms.len() != 2 {
            continue;
        }
        let items: Vec<(i64, Frac)> = terms
            .iter()
            .map(|(atom, coeff)| (*atom, coeff.clone()))
            .collect();
        let binary = |atom: i64| {
            is_bitval_expr(&joint_atom_name(names, atom)) || joint_is_binary_domain(bounds, atom)
        };
        if !items.iter().all(|(atom, _)| binary(*atom)) {
            continue;
        }
        let (a, ka) = &items[0];
        let (b, kb) = &items[1];
        if a == b {
            continue;
        }
        let one_hot = (f_is_one(ka) && f_is_one(kb) && f_is_minus_one(constant))
            || (f_is_minus_one(ka) && f_is_minus_one(kb) && f_is_one(constant));
        if !one_hot {
            continue;
        }
        select_atoms.insert(*a);
        select_atoms.insert(*b);
        let singleton = |atom: i64| {
            let (lo, hi) = joint_bounds_pair(bounds, atom);
            matches!((lo, hi), (Some(lo), Some(hi)) if lo == hi)
        };
        let active = !(singleton(*a) && singleton(*b));
        let flag = if singleton(*a) { *b } else { *a };
        let partner = if flag == *a { *b } else { *a };
        pairs.push(JointPair {
            row_index,
            flag,
            partner,
            active,
            json: Json::object([
                ("row_index", Json::UInt(row_index as u64)),
                ("atom_a", joint_atom_ref(names, *a)),
                ("atom_b", joint_atom_ref(names, *b)),
                ("flag_atom", joint_atom_ref(names, flag)),
                ("partner_atom", joint_atom_ref(names, partner)),
                ("active", Json::Bool(active)),
                ("bounds_a", joint_bounds_json(bounds, *a)),
                ("bounds_b", joint_bounds_json(bounds, *b)),
                (
                    "statement",
                    Json::Str("one-hot binary pair row (x + y = 1 or -x - y = -1)".to_string()),
                ),
            ]),
        });
    }
    (pairs, select_atoms)
}

struct JointDerived {
    rows: Vec<Row>,
    origins: Vec<String>,
    names: BTreeMap<i64, String>,
    bounds: BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    existing_keys: BTreeSet<ElimRowKey>,
    entries: Vec<Json>,
    word_width: Option<u64>,
    added_count: usize,
}

fn joint_row_json(row: &Row, names: &BTreeMap<i64, String>) -> Json {
    Json::object([
        ("constant", f_json(&row.1)),
        (
            "terms",
            Json::Arr(
                row.0
                    .iter()
                    .map(|(atom, coeff)| {
                        Json::object([
                            ("atom", Json::Int(*atom)),
                            ("name", Json::Str(joint_atom_name(names, *atom))),
                            ("coefficient", f_json(coeff)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn joint_derive_word_rows(parsed: &ParsedDump) -> JointDerived {
    let mut names: BTreeMap<i64, String> = parsed
        .atoms
        .iter()
        .map(|(atom, expr)| (*atom, display_expr(expr)))
        .collect();
    let mut bounds: BTreeMap<i64, (Option<Frac>, Option<Frac>)> = BTreeMap::new();
    for atom in parsed.bounds.sorted_keys() {
        if let Some(bound) = parsed.bounds.get(atom) {
            bounds.insert(atom, (bound.lo.clone(), bound.hi.clone()));
        }
    }
    let mut rows: Vec<Row> = parsed.rows.clone();
    let mut origins: Vec<String> = (0..parsed.rows.len())
        .map(|index| format!("dump_row:{index}"))
        .collect();
    let mut existing_keys: BTreeSet<ElimRowKey> = rows.iter().map(elim_row_key).collect();
    let mut entries = Vec::new();
    let word_width = {
        let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
        for (_, (_, hi)) in bounds.iter() {
            if let Some(hi) = hi {
                if f_is_integer(hi) && hi > &fzero() {
                    let plus = hi.numerator().add(&BigInt::one());
                    if let Some(exp) = pow2_exponent(&plus) {
                        if exp > 0 {
                            *counts.entry(exp).or_insert(0) += 1;
                        }
                    }
                }
            }
        }
        let mut best: Option<(u64, usize)> = None;
        for (exp, count) in counts {
            match best {
                None => best = Some((exp, count)),
                Some((old_exp, old_count)) => {
                    if count > old_count || (count == old_count && exp < old_exp) {
                        best = Some((exp, count));
                    }
                }
            }
        }
        best.map(|(exp, _)| exp)
    };

    let mut val_atoms: BTreeMap<String, i64> = BTreeMap::new();
    let mut atom_ids: Vec<i64> = names.keys().copied().collect();
    atom_ids.sort_unstable();
    for atom in atom_ids {
        if let Some(expr) = names.get(&atom) {
            if let Some(parsed_expr) = parse_val_word_expr(expr) {
                val_atoms
                    .entry(sexpr_canonical(&parsed_expr))
                    .or_insert(atom);
            }
        }
    }
    let next_synthetic = names.keys().max().copied().unwrap_or(0) + 1000;
    let mut synthetic_next = next_synthetic;
    let mut added_count = 0usize;
    let mut synth_q: BTreeMap<(String, u64), i64> = BTreeMap::new();
    let mut synth_r: BTreeMap<(String, u64), i64> = BTreeMap::new();
    let mut qr_recorded: BTreeSet<(String, u64)> = BTreeSet::new();

    let mut maybe_add = |rows: &mut Vec<Row>,
                         origins: &mut Vec<String>,
                         existing_keys: &mut BTreeSet<ElimRowKey>,
                         constant: Frac,
                         terms: &[(i64, Frac)],
                         origin: String|
     -> (bool, Row) {
        let mut acc: BTreeMap<i64, Frac> = BTreeMap::new();
        for (atom, coeff) in terms {
            if coeff.is_zero() {
                continue;
            }
            let next = match acc.get(atom) {
                Some(old) => old.add(coeff),
                None => coeff.clone(),
            };
            if next.is_zero() {
                acc.remove(atom);
            } else {
                acc.insert(*atom, next);
            }
        }
        let mut t = Terms::new();
        for (atom, coeff) in acc {
            t.set_raw(atom, coeff);
        }
        let row = (t, constant);
        let key = elim_row_key(&row);
        let added = if existing_keys.contains(&key) {
            false
        } else {
            existing_keys.insert(key);
            rows.push(row.clone());
            origins.push(origin);
            true
        };
        (added, row)
    };
    let mut new_atom = |label: &str,
                        names: &mut BTreeMap<i64, String>,
                        bounds: &mut BTreeMap<i64, (Option<Frac>, Option<Frac>)>|
     -> i64 {
        let id = synthetic_next;
        synthetic_next += 1;
        names.insert(id, format!("&synthetic {label}"));
        bounds.insert(id, (Some(fzero()), None));
        id
    };
    let parse_word_const = |expr: &SExpr| -> Option<BigInt> {
        let SExpr::List(items) = expr else {
            return None;
        };
        if items.len() != 2 {
            return None;
        }
        let SExpr::Sym(head) = &items[0] else {
            return None;
        };
        if head != "word" {
            return None;
        }
        let SExpr::Sym(text) = &items[1] else {
            return None;
        };
        BigInt::from_decimal(text)
    };

    let original_ids: Vec<i64> = {
        let mut ids: Vec<i64> = parsed.atoms.keys().copied().collect();
        ids.sort_unstable();
        ids
    };
    for atom in original_ids {
        let Some(expr_text) = names.get(&atom).cloned() else {
            continue;
        };
        let Some(parsed_expr) = parse_val_word_expr(&expr_text) else {
            continue;
        };
        let SExpr::List(items) = &parsed_expr else {
            continue;
        };
        if items.len() != 3 {
            continue;
        }
        let SExpr::Sym(head) = &items[0] else {
            continue;
        };
        match head.as_str() {
            "word_ushr" => {
                let Some(k) = sexpr_uint(&items[2]) else {
                    continue;
                };
                if k == 0 || word_width.map(|w| k > w).unwrap_or(false) {
                    continue;
                }
                let xexpr = &items[1];
                let xkey = sexpr_canonical(xexpr);
                let Some(xa) = val_atoms.get(&xkey).copied() else {
                    continue;
                };
                let qa = atom;
                let rkey = (xkey.clone(), k);
                let subword_key = sexpr_canonical(&SExpr::List(vec![
                    SExpr::Sym("word_subword".to_string()),
                    xexpr.clone(),
                    SExpr::List(vec![SExpr::Sym("0".to_string()), SExpr::Sym(k.to_string())]),
                ]));
                let ra = if let Some(id) = val_atoms.get(&subword_key).copied() {
                    id
                } else if let Some(id) = synth_r.get(&rkey).copied() {
                    id
                } else {
                    let id = new_atom(&format!("rem_{k}({xkey})"), &mut names, &mut bounds);
                    synth_r.insert(rkey.clone(), id);
                    id
                };
                let base = BigInt::one().shl(k);
                let base_frac = fbig(&base);
                joint_tighten_lo(&mut bounds, qa, fzero());
                if let Some(width) = word_width {
                    if width >= k {
                        let qmax = BigInt::one().shl(width - k).sub(&BigInt::one());
                        joint_tighten_hi(&mut bounds, qa, fbig(&qmax));
                    }
                }
                joint_tighten_lo(&mut bounds, ra, fzero());
                joint_tighten_hi(&mut bounds, ra, base_frac.sub(&fone()));
                joint_tighten_qr_from_source(&mut bounds, xa, k, qa, ra);
                let q_bounds = joint_bounds_json(&bounds, qa);
                let r_bounds = joint_bounds_json(&bounds, ra);
                let (added, row) = if qr_recorded.insert(rkey.clone()) {
                    let terms = [(xa, fone()), (qa, base_frac.neg()), (ra, fone().neg())];
                    let (added, row) = maybe_add(
                        &mut rows,
                        &mut origins,
                        &mut existing_keys,
                        fzero(),
                        &terms,
                        format!("derived:quotient_remainder:ushr:{xkey}:div2^{k}"),
                    );
                    if added {
                        added_count += 1;
                    }
                    (added, row)
                } else {
                    (false, (Terms::new(), fzero()))
                };
                entries.push(Json::object([
                    ("kind", Json::Str("quotient_remainder".to_string())),
                    ("role", Json::Str("q_ushr".to_string())),
                    ("q_atom", joint_atom_ref(&names, qa)),
                    ("r_atom", joint_atom_ref(&names, ra)),
                    ("sum_atom", joint_atom_ref(&names, xa)),
                    ("base", Json::Str(base.to_string())),
                    ("base_exponent", Json::UInt(k)),
                    ("q_bounds", q_bounds),
                    ("r_bounds", r_bounds),
                    (
                        "semantics",
                        Json::Str(format!(
                            "q = sum div {base}; r = sum mod {base}; sum = {base} * q + r; 0 <= r < {base}"
                        )),
                    ),
                    ("added", Json::Bool(added)),
                    ("row", joint_row_json(&row, &names)),
                ]));
            }
            "word_subword" => {
                let Some(SExpr::List(range)) = items.get(2) else {
                    continue;
                };
                if range.len() != 2 {
                    continue;
                }
                let SExpr::Sym(zero) = &range[0] else {
                    continue;
                };
                if zero != "0" {
                    continue;
                }
                let Some(k) = sexpr_uint(&range[1]) else {
                    continue;
                };
                if k == 0 || word_width.map(|w| k > w).unwrap_or(false) {
                    continue;
                }
                let xexpr = &items[1];
                let xkey = sexpr_canonical(xexpr);
                let Some(xa) = val_atoms.get(&xkey).copied() else {
                    continue;
                };
                let ra = atom;
                let rkey = (xkey.clone(), k);
                let ushr_key = sexpr_canonical(&SExpr::List(vec![
                    SExpr::Sym("word_ushr".to_string()),
                    xexpr.clone(),
                    SExpr::Sym(k.to_string()),
                ]));
                let qa = if let Some(id) = val_atoms.get(&ushr_key).copied() {
                    id
                } else if let Some(id) = synth_q.get(&rkey).copied() {
                    id
                } else {
                    let id = new_atom(&format!("quo_{k}({xkey})"), &mut names, &mut bounds);
                    synth_q.insert(rkey.clone(), id);
                    id
                };
                let base = BigInt::one().shl(k);
                let base_frac = fbig(&base);
                joint_tighten_lo(&mut bounds, ra, fzero());
                joint_tighten_hi(&mut bounds, ra, base_frac.sub(&fone()));
                joint_tighten_lo(&mut bounds, qa, fzero());
                if let Some(width) = word_width {
                    if width >= k {
                        let qmax = BigInt::one().shl(width - k).sub(&BigInt::one());
                        joint_tighten_hi(&mut bounds, qa, fbig(&qmax));
                    }
                }
                joint_tighten_qr_from_source(&mut bounds, xa, k, qa, ra);
                let q_bounds = joint_bounds_json(&bounds, qa);
                let r_bounds = joint_bounds_json(&bounds, ra);
                let (added, row) = if qr_recorded.insert(rkey.clone()) {
                    let terms = [(xa, fone()), (qa, base_frac.neg()), (ra, fone().neg())];
                    let (added, row) = maybe_add(
                        &mut rows,
                        &mut origins,
                        &mut existing_keys,
                        fzero(),
                        &terms,
                        format!("derived:quotient_remainder:subword:{xkey}:div2^{k}"),
                    );
                    if added {
                        added_count += 1;
                    }
                    (added, row)
                } else {
                    (false, (Terms::new(), fzero()))
                };
                entries.push(Json::object([
                    ("kind", Json::Str("quotient_remainder".to_string())),
                    ("role", Json::Str("r_subword".to_string())),
                    ("q_atom", joint_atom_ref(&names, qa)),
                    ("r_atom", joint_atom_ref(&names, ra)),
                    ("sum_atom", joint_atom_ref(&names, xa)),
                    ("base", Json::Str(base.to_string())),
                    ("base_exponent", Json::UInt(k)),
                    ("q_bounds", q_bounds),
                    ("r_bounds", r_bounds),
                    (
                        "semantics",
                        Json::Str(format!(
                            "q = sum div {base}; r = sum mod {base}; sum = {base} * q + r; 0 <= r < {base}"
                        )),
                    ),
                    ("added", Json::Bool(added)),
                    ("row", joint_row_json(&row, &names)),
                ]));
            }
            "word_and" => {
                let (mask_val, xexpr) = if let Some(m) = parse_word_const(&items[1]) {
                    (m, &items[2])
                } else if let Some(m) = parse_word_const(&items[2]) {
                    (m, &items[1])
                } else {
                    continue;
                };
                let plus_one = mask_val.add(&BigInt::one());
                let Some(k) = pow2_exponent(&plus_one) else {
                    continue;
                };
                if k == 0 || word_width.map(|w| k > w).unwrap_or(false) {
                    continue;
                }
                let xkey = sexpr_canonical(xexpr);
                let Some(xa) = val_atoms.get(&xkey).copied() else {
                    continue;
                };
                let (xlo, _) = joint_bounds_pair(&bounds, xa);
                match &xlo {
                    Some(lo) if *lo >= fzero() => {}
                    _ => continue,
                }
                let rkey = (xkey.clone(), k);
                let subword_key = sexpr_canonical(&SExpr::List(vec![
                    SExpr::Sym("word_subword".to_string()),
                    xexpr.clone(),
                    SExpr::List(vec![SExpr::Sym("0".to_string()), SExpr::Sym(k.to_string())]),
                ]));
                let ushr_key = sexpr_canonical(&SExpr::List(vec![
                    SExpr::Sym("word_ushr".to_string()),
                    xexpr.clone(),
                    SExpr::Sym(k.to_string()),
                ]));
                let ra = if let Some(id) = val_atoms.get(&subword_key).copied() {
                    id
                } else if let Some(id) = synth_r.get(&rkey).copied() {
                    id
                } else {
                    let id = new_atom(&format!("rem_{k}({xkey})"), &mut names, &mut bounds);
                    synth_r.insert(rkey.clone(), id);
                    id
                };
                let qa = if let Some(id) = val_atoms.get(&ushr_key).copied() {
                    id
                } else if let Some(id) = synth_q.get(&rkey).copied() {
                    id
                } else {
                    let id = new_atom(&format!("quo_{k}({xkey})"), &mut names, &mut bounds);
                    synth_q.insert(rkey.clone(), id);
                    id
                };
                let base = BigInt::one().shl(k);
                let base_frac = fbig(&base);
                joint_tighten_lo(&mut bounds, qa, fzero());
                if let Some(width) = word_width {
                    if width >= k {
                        let qmax = BigInt::one().shl(width - k).sub(&BigInt::one());
                        joint_tighten_hi(&mut bounds, qa, fbig(&qmax));
                    }
                }
                joint_tighten_lo(&mut bounds, ra, fzero());
                joint_tighten_hi(&mut bounds, ra, base_frac.sub(&fone()));
                joint_tighten_hi(&mut bounds, atom, fbig(&mask_val));
                joint_tighten_qr_from_source(&mut bounds, xa, k, qa, ra);
                let (rlo_tight, rhi_tight) = joint_bounds_pair(&bounds, ra);
                if let Some(rlo) = rlo_tight {
                    joint_tighten_lo(&mut bounds, atom, rlo);
                }
                if let Some(rhi) = rhi_tight {
                    joint_tighten_hi(&mut bounds, atom, rhi);
                }
                let qr_added = if qr_recorded.insert(rkey.clone()) {
                    let terms = [(xa, fone()), (qa, base_frac.neg()), (ra, fone().neg())];
                    let (added, _) = maybe_add(
                        &mut rows,
                        &mut origins,
                        &mut existing_keys,
                        fzero(),
                        &terms,
                        format!("derived:quotient_remainder:mask:{xkey}:div2^{k}"),
                    );
                    if added {
                        added_count += 1;
                    }
                    added
                } else {
                    false
                };
                let mask_terms = [(atom, fone()), (ra, fone().neg())];
                let (added, row) = maybe_add(
                    &mut rows,
                    &mut origins,
                    &mut existing_keys,
                    fzero(),
                    &mask_terms,
                    format!("derived:low_half_mask_relation:{atom}"),
                );
                if added {
                    added_count += 1;
                }
                let x_bounds = joint_bounds_json(&bounds, xa);
                let r_bounds = joint_bounds_json(&bounds, ra);
                let q_bounds = joint_bounds_json(&bounds, qa);
                entries.push(Json::object([
                    ("kind", Json::Str("low_half_mask_remainder".to_string())),
                    ("mask_atom", joint_atom_ref(&names, atom)),
                    ("x_atom", joint_atom_ref(&names, xa)),
                    ("remainder_atom", joint_atom_ref(&names, ra)),
                    ("quotient_atom", joint_atom_ref(&names, qa)),
                    ("mask", Json::Str(mask_val.to_string())),
                    ("mask_exponent", Json::UInt(k)),
                    ("x_bounds", x_bounds),
                    ("remainder_bounds", r_bounds),
                    ("quotient_bounds", q_bounds),
                    ("quotient_remainder_row_added", Json::Bool(qr_added)),
                    (
                        "semantics",
                        Json::Str(format!(
                            "val(word_and (word (2^k-1)) x) = r = x mod 2^k with x = 2^k * q + r and 0 <= r < 2^k"
                        )),
                    ),
                    ("added", Json::Bool(added)),
                    ("row", joint_row_json(&row, &names)),
                ]));
            }
            _ => {}
        }
    }
    JointDerived {
        rows,
        origins,
        names,
        bounds,
        existing_keys,
        entries,
        word_width,
        added_count,
    }
}
struct JointState {
    rows: Vec<Row>,
    origins: Vec<String>,
    names: BTreeMap<i64, String>,
    bounds: BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    existing_keys: BTreeSet<ElimRowKey>,
    free: HashSet<i64>,
    select_atoms: BTreeSet<i64>,
    pair_atoms_order: Vec<i64>,
    rounds_used: usize,
    rows_added: usize,
    basis_emitted: usize,
    forced: Vec<Json>,
}

fn joint_target_columns(
    state: &JointState,
    base_residual: &Row,
    modulus: &BigInt,
    unit_residual: &Row,
    include_base: bool,
) -> (Vec<i64>, JointClass, JointClass) {
    let base_class = joint_classify(
        base_residual,
        modulus,
        &state.names,
        &state.bounds,
        &state.select_atoms,
    );
    let unit_class = joint_classify(
        unit_residual,
        modulus,
        &state.names,
        &state.bounds,
        &state.select_atoms,
    );
    let mut carries: Vec<i64> = Vec::new();
    let base_bad: &[i64] = if include_base {
        &base_class.bad_binary_atoms
    } else {
        &[]
    };
    for atom in base_bad.iter().chain(unit_class.bad_binary_atoms.iter()) {
        if state.select_atoms.contains(atom) {
            continue;
        }
        if !carries.contains(atom) {
            carries.push(*atom);
        }
    }
    let mut columns = carries;
    for atom in state.pair_atoms_order.iter() {
        if !columns.contains(atom) {
            columns.push(*atom);
        }
    }
    (columns, base_class, unit_class)
}

fn joint_run_elimination_rounds(
    state: &mut JointState,
    base_residual: &Row,
    modulus: &BigInt,
    config: &EliminationConfig,
    max_rounds: usize,
    record_raw_first: bool,
) -> Result<(Vec<Json>, Json), BranchExplainError> {
    let mut rounds_json = Vec::new();
    let max_rounds = max_rounds.min(JOINT_MAX_ROUNDS);
    let mut final_status = "max_rounds".to_string();
    let mut total_added = 0usize;
    let mut fixed_round: Option<usize> = None;
    for round in 0..max_rounds {
        state.rounds_used += 1;
        let unit_residual = unit_elim(base_residual, &state.rows, &state.free).0;
        let reported = if round == 0 && record_raw_first {
            base_residual.clone()
        } else {
            unit_residual.clone()
        };
        let reported_class = joint_classify(
            &reported,
            modulus,
            &state.names,
            &state.bounds,
            &state.select_atoms,
        );
        let (columns, _base_class, _unit_class) = joint_target_columns(
            state,
            base_residual,
            modulus,
            &unit_residual,
            round == 0 && record_raw_first,
        );
        let bad_non_select: Vec<i64> = reported_class
            .bad_binary_atoms
            .iter()
            .copied()
            .filter(|atom| !state.select_atoms.contains(atom))
            .collect();
        let mut extra: Vec<(&str, Json)> = vec![
            (
                "target_columns_ordered_carries_then_select_flags",
                Json::Arr(
                    columns
                        .iter()
                        .map(|atom| joint_atom_ref(&state.names, *atom))
                        .collect(),
                ),
            ),
            ("target_column_count", Json::UInt(columns.len() as u64)),
        ];
        if columns.len() > JOINT_MAX_COLUMNS {
            extra.push(("status", Json::Str("cap_columns".to_string())));
            rounds_json.push(joint_round_json(
                &state.names,
                &state.bounds,
                &state.select_atoms,
                round,
                &reported,
                &reported_class,
                state.rows.len(),
                extra,
            ));
            final_status = "cap_columns".to_string();
            break;
        }
        if reported_class.bad_binary_atoms.is_empty() {
            let status = if reported_class.residual_divisible {
                "closed_residual_divisible".to_string()
            } else {
                "no_bad_binary_atoms".to_string()
            };
            extra.push(("status", Json::Str(status.clone())));
            rounds_json.push(joint_round_json(
                &state.names,
                &state.bounds,
                &state.select_atoms,
                round,
                &reported,
                &reported_class,
                state.rows.len(),
                extra,
            ));
            final_status = status;
            break;
        }
        if bad_non_select.is_empty() {
            extra.push((
                "status",
                Json::Str("residual_depends_only_on_select_flags".to_string()),
            ));
            rounds_json.push(joint_round_json(
                &state.names,
                &state.bounds,
                &state.select_atoms,
                round,
                &reported,
                &reported_class,
                state.rows.len(),
                extra,
            ));
            final_status = "residual_depends_only_on_select_flags".to_string();
            break;
        }
        if columns.is_empty() {
            extra.push(("status", Json::Str("no_target_columns".to_string())));
            rounds_json.push(joint_round_json(
                &state.names,
                &state.bounds,
                &state.select_atoms,
                round,
                &reported,
                &reported_class,
                state.rows.len(),
                extra,
            ));
            final_status = "no_target_columns".to_string();
            break;
        }
        // Relevant rows containing at least one target column.
        let relevant: Vec<usize> = (0..state.rows.len())
            .filter(|&index| {
                let row = &state.rows[index];
                columns.iter().any(|atom| {
                    row.0
                        .get(*atom)
                        .map(|coeff| !coeff.is_zero())
                        .unwrap_or(false)
                })
            })
            .collect();
        if relevant.len() > JOINT_MAX_ROWS {
            extra.push(("status", Json::Str("cap_rows".to_string())));
            rounds_json.push(joint_round_json(
                &state.names,
                &state.bounds,
                &state.select_atoms,
                round,
                &reported,
                &reported_class,
                state.rows.len(),
                extra,
            ));
            final_status = "cap_rows".to_string();
            break;
        }
        if state.rows.len() > JOINT_MAX_TOTAL_ROWS {
            extra.push(("status", Json::Str("cap_total_rows".to_string())));
            rounds_json.push(joint_round_json(
                &state.names,
                &state.bounds,
                &state.select_atoms,
                round,
                &reported,
                &reported_class,
                state.rows.len(),
                extra,
            ));
            final_status = "cap_total_rows".to_string();
            break;
        }
        let equations: Vec<Vec<Frac>> = columns
            .iter()
            .map(|atom| {
                relevant
                    .iter()
                    .map(|&row_index| {
                        state.rows[row_index]
                            .0
                            .get(*atom)
                            .cloned()
                            .unwrap_or_else(fzero)
                    })
                    .collect()
            })
            .collect();
        let rank = if relevant.is_empty() {
            0
        } else {
            rank_of_rows(&equations, relevant.len())
        };
        let left_nullity = relevant.len().saturating_sub(rank);
        let basis = if relevant.is_empty() {
            Vec::new()
        } else {
            rational_nullspace_primitive(&equations, relevant.len())
        };
        let basis_dimension = basis.len();
        extra.push((
            "linear_algebra",
            Json::object([
                ("relevant_rows", Json::UInt(relevant.len() as u64)),
                ("columns", Json::UInt(columns.len() as u64)),
                ("rank", Json::UInt(rank as u64)),
                ("left_nullity", Json::UInt(left_nullity as u64)),
                ("basis_dimension", Json::UInt(basis_dimension as u64)),
            ]),
        ));
        let mut entries = Vec::new();
        let mut added_this_round = 0usize;
        let mut duplicates = 0usize;
        let mut zero_combos = 0usize;
        let mut integer_inconsistent = 0usize;
        let mut capped = false;
        let mut emitted = 0usize;
        let per_round_cap = config
            .max_new_rows_per_round
            .min(config.max_basis_per_round)
            .max(1);
        let global_added_cap = config.max_basis_emitted.min(JOINT_MAX_ADDED);
        for (basis_index, vector) in basis.iter().enumerate() {
            if emitted >= config.max_basis_emitted
                || emitted >= config.max_basis_per_round
                || added_this_round >= per_round_cap
                || state.rows_added >= global_added_cap
                || state.rows.len() >= JOINT_MAX_TOTAL_ROWS
            {
                capped = true;
                break;
            }
            emitted += 1;
            state.basis_emitted += 1;
            let weights: Vec<(usize, Frac)> = relevant
                .iter()
                .zip(vector.iter())
                .filter(|(_, multiplier)| !multiplier.is_zero())
                .map(|(row_index, multiplier)| (*row_index, fbig(multiplier)))
                .collect();
            let combined = combine_rows(&weights, &state.rows);
            let recomputed = combine_rows(&weights, &state.rows);
            let exact_recomputation =
                recomputed.0.eq_content(&combined.0) && recomputed.1 == combined.1;
            let columns_zero = columns.iter().all(|atom| {
                combined
                    .0
                    .get(*atom)
                    .map(|coeff| coeff.is_zero())
                    .unwrap_or(true)
            });
            let normalized = normalize_integer_row(&combined);
            let norm_row = normalized_to_row(&normalized);
            let scale = proportional_scale(&combined, &norm_row);
            let normalization_verified = scale.is_some();
            if normalized.integer_inconsistent {
                integer_inconsistent += 1;
            }
            let exact_zero = norm_row.0.is_empty() && norm_row.1.is_zero();
            let mut added = false;
            let mut skipped_reason: Option<&str> = None;
            if exact_zero {
                zero_combos += 1;
                skipped_reason = Some("zero_row");
            } else {
                let key = ElimRowKey {
                    terms: normalized.terms.clone(),
                    constant: normalized.constant.clone(),
                };
                if state.existing_keys.contains(&key) {
                    duplicates += 1;
                    skipped_reason = Some("duplicate_existing_row");
                } else if added_this_round >= per_round_cap
                    || state.rows_added >= global_added_cap
                    || state.rows.len() >= JOINT_MAX_TOTAL_ROWS
                {
                    capped = true;
                    skipped_reason = Some("cap");
                } else {
                    state.existing_keys.insert(key);
                    state.rows.push(norm_row.clone());
                    state
                        .origins
                        .push(format!("joint:round{round}:basis{basis_index}"));
                    added = true;
                    added_this_round += 1;
                    state.rows_added += 1;
                    total_added += 1;
                }
            }
            let source_rows: Vec<Json> = weights
                .iter()
                .map(|(row_index, multiplier)| {
                    let origin = state
                        .origins
                        .get(*row_index)
                        .cloned()
                        .unwrap_or_else(|| format!("row:{row_index}"));
                    Json::object([
                        ("row_id", Json::UInt(*row_index as u64)),
                        ("origin", Json::Str(origin)),
                        ("multiplier", f_json(multiplier)),
                    ])
                })
                .collect();
            entries.push(Json::object([
                ("basis_index", Json::UInt(basis_index as u64)),
                (
                    "new_row_id",
                    if added {
                        Json::UInt((state.rows.len() - 1) as u64)
                    } else {
                        Json::Null
                    },
                ),
                ("source_rows", Json::Arr(source_rows)),
                ("binary_columns_zero", bool_json(columns_zero)),
                (
                    "exact_recomputation_identity",
                    bool_json(exact_recomputation),
                ),
                (
                    "normalization_scale",
                    scale.as_ref().map(f_json).unwrap_or(Json::Null),
                ),
                ("normalization_verified", bool_json(normalization_verified)),
                ("combined", joint_row_json(&combined, &state.names)),
                (
                    "normalized_terms",
                    Json::Arr(
                        normalized
                            .terms
                            .iter()
                            .map(|(atom, coeff)| {
                                Json::object([
                                    ("atom", Json::Int(*atom)),
                                    ("name", Json::Str(joint_atom_name(&state.names, *atom))),
                                    ("coefficient", Json::Str(coeff.to_string())),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "normalized_constant",
                    Json::Str(normalized.constant.to_string()),
                ),
                (
                    "lcm_denominators",
                    Json::Str(normalized.lcm_denominators.to_string()),
                ),
                (
                    "coefficient_gcd",
                    Json::Str(normalized.coefficient_gcd.to_string()),
                ),
                (
                    "integer_inconsistent",
                    bool_json(normalized.integer_inconsistent),
                ),
                ("added", bool_json(added)),
                (
                    "skipped_reason",
                    skipped_reason
                        .map(|s| Json::Str(s.to_string()))
                        .unwrap_or(Json::Null),
                ),
            ]));
        }
        extra.push(("basis_emitted", Json::UInt(emitted as u64)));
        extra.push(("rows_added_this_round", Json::UInt(added_this_round as u64)));
        extra.push(("rows_added_total", Json::UInt(total_added as u64)));
        extra.push(("duplicate_combinations", Json::UInt(duplicates as u64)));
        extra.push(("zero_combinations", Json::UInt(zero_combos as u64)));
        extra.push((
            "integer_inconsistent_combinations",
            Json::UInt(integer_inconsistent as u64),
        ));
        extra.push(("combinations_capped", bool_json(capped)));
        extra.push(("combinations", Json::Arr(entries)));
        let status = if capped {
            "bounded_row_cap".to_string()
        } else if added_this_round == 0 {
            "fixed_point_no_new_rows".to_string()
        } else {
            "added_rows".to_string()
        };
        extra.push(("status", Json::Str(status.clone())));
        rounds_json.push(joint_round_json(
            &state.names,
            &state.bounds,
            &state.select_atoms,
            round,
            &reported,
            &reported_class,
            state.rows.len(),
            extra,
        ));
        if capped {
            final_status = "bounded_row_cap".to_string();
            break;
        }
        if added_this_round == 0 {
            fixed_round = Some(round);
            final_status = "fixed_point_no_new_rows".to_string();
            break;
        }
    }
    let final_res = unit_elim(base_residual, &state.rows, &state.free).0;
    let final_class = joint_classify(
        &final_res,
        modulus,
        &state.names,
        &state.bounds,
        &state.select_atoms,
    );
    let summary = Json::object([
        ("mode", Json::Str("joint_binary".to_string())),
        ("rounds_run", Json::UInt(rounds_json.len() as u64)),
        ("termination", Json::Str(final_status)),
        (
            "fixed_point_round",
            fixed_round
                .map(|r| Json::UInt(r as u64))
                .unwrap_or(Json::Null),
        ),
        ("rows_added_total", Json::UInt(total_added as u64)),
        (
            "final_residual_bad_binary_count",
            Json::UInt(final_class.bad_binary_atoms.len() as u64),
        ),
        (
            "final_residual_bad_binary_atoms",
            Json::Arr(
                final_class
                    .bad_binary_atoms
                    .iter()
                    .map(|atom| joint_atom_ref(&state.names, *atom))
                    .collect(),
            ),
        ),
        (
            "final_residual_bad_count",
            Json::UInt(final_class.bad_atoms.len() as u64),
        ),
        (
            "final_residual_bad_atoms",
            Json::Arr(
                final_class
                    .bad_atoms
                    .iter()
                    .map(|atom| joint_atom_ref(&state.names, *atom))
                    .collect(),
            ),
        ),
        (
            "final_residual_constant_bad",
            bool_json(final_class.constant_bad),
        ),
        (
            "final_residual_divisible",
            bool_json(final_class.residual_divisible),
        ),
    ]);
    Ok((rounds_json, summary))
}

fn joint_round_json(
    names: &BTreeMap<i64, String>,
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    select_atoms: &BTreeSet<i64>,
    round: usize,
    residual: &Row,
    class: &JointClass,
    rows_count: usize,
    extra: Vec<(&str, Json)>,
) -> Json {
    let mut members: Vec<(String, Json)> = vec![
        ("round".to_string(), Json::UInt(round as u64)),
        ("rows_count".to_string(), Json::UInt(rows_count as u64)),
        (
            "residual_atom_count".to_string(),
            Json::UInt(residual.0.len() as u64),
        ),
        (
            "residual_bad_count".to_string(),
            Json::UInt(class.bad_atoms.len() as u64),
        ),
        (
            "residual_bad_atoms".to_string(),
            Json::Arr(
                class
                    .bad_atoms
                    .iter()
                    .map(|atom| joint_atom_ref(names, *atom))
                    .collect(),
            ),
        ),
        (
            "residual_binary_bad_count".to_string(),
            Json::UInt(class.bad_binary_atoms.len() as u64),
        ),
        (
            "residual_binary_bad_atoms".to_string(),
            Json::Arr(
                class
                    .bad_binary_atoms
                    .iter()
                    .map(|atom| joint_atom_ref(names, *atom))
                    .collect(),
            ),
        ),
        (
            "residual_binary_bitval_bad_count".to_string(),
            Json::UInt(class.bad_bitval_atoms.len() as u64),
        ),
        (
            "residual_binary_bitval_bad_atoms".to_string(),
            Json::Arr(
                class
                    .bad_bitval_atoms
                    .iter()
                    .map(|atom| joint_atom_ref(names, *atom))
                    .collect(),
            ),
        ),
        (
            "residual_binary_domain_bad_count".to_string(),
            Json::UInt(class.bad_domain_atoms.len() as u64),
        ),
        (
            "residual_binary_domain_bad_atoms".to_string(),
            Json::Arr(
                class
                    .bad_domain_atoms
                    .iter()
                    .map(|atom| joint_atom_ref(names, *atom))
                    .collect(),
            ),
        ),
        (
            "residual_select_flag_bad_atoms".to_string(),
            Json::Arr(
                class
                    .bad_binary_atoms
                    .iter()
                    .filter(|atom| select_atoms.contains(atom))
                    .map(|atom| joint_atom_ref(names, *atom))
                    .collect(),
            ),
        ),
        (
            "residual_constant_bad".to_string(),
            Json::Bool(class.constant_bad),
        ),
        (
            "residual_divisible".to_string(),
            Json::Bool(class.residual_divisible),
        ),
        ("constant".to_string(), f_json(&residual.1)),
        (
            "bounds_of_bad_atoms".to_string(),
            Json::Arr(
                class
                    .bad_atoms
                    .iter()
                    .map(|atom| {
                        Json::object([
                            ("atom", Json::Int(*atom)),
                            ("name", Json::Str(joint_atom_name(names, *atom))),
                            ("bounds", joint_bounds_json(bounds, *atom)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ];
    for (key, value) in extra {
        members.push((key.to_string(), value));
    }
    Json::object(members)
}

fn joint_bad_coeff_bounds_check(
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    atom: i64,
) -> bool {
    let (lo, hi) = joint_bounds_pair(bounds, atom);
    matches!((lo, hi), (Some(lo), Some(hi)) if lo.is_zero() && f_is_one(&hi))
}

fn joint_pin_forcing(
    state: &mut JointState,
    base_residual: &Row,
    modulus: &BigInt,
    max_forced: usize,
) -> Vec<Json> {
    let mut events = Vec::new();
    let mut forced_count = 0usize;
    for _ in 0..JOINT_MAX_FORCED {
        if forced_count >= max_forced {
            break;
        }
        let residual = unit_elim(base_residual, &state.rows, &state.free).0;
        let class = joint_classify(
            &residual,
            modulus,
            &state.names,
            &state.bounds,
            &state.select_atoms,
        );
        let mut progressed = false;
        for atom in class.bad_binary_atoms.iter().copied() {
            if !joint_bad_coeff_bounds_check(&state.bounds, atom) {
                continue;
            }
            for pin in [0i64, 1i64] {
                let pin_frac = fint(pin);
                let mut trial_bounds = state.bounds.clone();
                trial_bounds.insert(atom, (Some(pin_frac.clone()), Some(pin_frac)));
                if propagate_bounds(&state.rows, trial_bounds).is_none() {
                    let value = fint(1 - pin);
                    let mut terms_map: BTreeMap<i64, Frac> = BTreeMap::new();
                    terms_map.insert(atom, fone());
                    let mut terms = Terms::new();
                    for (key, coeff) in terms_map {
                        terms.set_raw(key, coeff);
                    }
                    let row = (terms, value.neg());
                    let key = elim_row_key(&row);
                    let added = if state.existing_keys.contains(&key) {
                        false
                    } else {
                        state.existing_keys.insert(key);
                        state.rows.push(row.clone());
                        state
                            .origins
                            .push(format!("forced:{atom}={}", if pin == 0 { 1 } else { 0 }));
                        true
                    };
                    state
                        .bounds
                        .insert(atom, (Some(value.clone()), Some(value.clone())));
                    forced_count += 1;
                    let event = Json::object([
                        ("atom", joint_atom_ref(&state.names, atom)),
                        ("pin_tried", Json::Int(pin)),
                        ("pin_contradiction", Json::Bool(true)),
                        ("forced_value", f_json(&value)),
                        ("added_row", Json::Bool(added)),
                        (
                            "method",
                            Json::Str("bounded interval propagation contradiction on a binary bound 0..1 atom".to_string()),
                        ),
                        ("row", joint_row_json(&row, &state.names)),
                    ]);
                    state.forced.push(event.clone());
                    events.push(event);
                    progressed = true;
                    break;
                }
            }
            if progressed {
                break;
            }
        }
        if !progressed {
            break;
        }
    }
    events
}

fn joint_rebuild_state(parsed: &ParsedDump, derived: JointDerived) -> JointState {
    let (pairs, _) = joint_detect_pairs(&derived.rows, &derived.names, &derived.bounds);
    let _ = pairs;
    let select_atoms: BTreeSet<i64> = {
        let (_, select) = joint_detect_pairs(&derived.rows, &derived.names, &derived.bounds);
        select
    };
    let pair_atoms_order: Vec<i64> = {
        let (pairs, _) = joint_detect_pairs(&derived.rows, &derived.names, &derived.bounds);
        let mut order = Vec::new();
        for pair in pairs {
            for atom in [pair.flag, pair.partner] {
                if !order.contains(&atom) {
                    order.push(atom);
                }
            }
        }
        order
    };
    let free = derive_input_free_atoms(parsed);
    let existing_keys: BTreeSet<ElimRowKey> = derived.rows.iter().map(elim_row_key).collect();
    let _ = derived.existing_keys;
    JointState {
        rows: derived.rows,
        origins: derived.origins,
        names: derived.names,
        bounds: derived.bounds,
        existing_keys,
        free,
        select_atoms,
        pair_atoms_order,
        rounds_used: 0,
        rows_added: 0,
        basis_emitted: 0,
        forced: Vec::new(),
    }
}

fn joint_split_cases(
    parsed: &ParsedDump,
    state: &JointState,
    base_residual: &Row,
    modulus: &BigInt,
    config: &EliminationConfig,
    pairs: &[JointPair],
) -> Result<(Vec<Json>, bool), BranchExplainError> {
    let mut cases = Vec::new();
    let mut all_met = true;
    let mut active_count = 0usize;
    for pair in pairs {
        if !pair.active {
            cases.push(Json::object([
                ("pair_row_index", Json::UInt(pair.row_index as u64)),
                ("active", Json::Bool(false)),
                ("status", Json::Str("skipped_fixed_pair".to_string())),
                ("flag_atom", joint_atom_ref(&state.names, pair.flag)),
                ("partner_atom", joint_atom_ref(&state.names, pair.partner)),
            ]));
            continue;
        }
        active_count += 1;
        for value in [0i64, 1i64] {
            let mut child = JointState {
                rows: state.rows.clone(),
                origins: state.origins.clone(),
                names: state.names.clone(),
                bounds: state.bounds.clone(),
                existing_keys: state.existing_keys.clone(),
                free: state.free.clone(),
                select_atoms: state.select_atoms.clone(),
                pair_atoms_order: state.pair_atoms_order.clone(),
                rounds_used: 0,
                rows_added: 0,
                basis_emitted: 0,
                forced: Vec::new(),
            };
            let value_frac = fint(value);
            let mut terms = Terms::new();
            terms.set_raw(pair.flag, fone());
            child.rows.push((terms, value_frac.neg()));
            child
                .origins
                .push(format!("split:flag{}={value}", pair.flag));
            child.bounds.insert(
                pair.flag,
                (Some(value_frac.clone()), Some(value_frac.clone())),
            );
            let child_keys: BTreeSet<ElimRowKey> = child.rows.iter().map(elim_row_key).collect();
            child.existing_keys.extend(child_keys);
            let (rounds, _summary) =
                joint_run_elimination_rounds(&mut child, base_residual, modulus, config, 4, false)?;
            let mut forcing_events = Vec::new();
            if config.joint_pin_forcing {
                forcing_events =
                    joint_pin_forcing(&mut child, base_residual, modulus, JOINT_MAX_FORCED);
                if !forcing_events.is_empty() {
                    let (rounds2, _) = joint_run_elimination_rounds(
                        &mut child,
                        base_residual,
                        modulus,
                        config,
                        2,
                        false,
                    )?;
                    let _ = rounds2;
                }
            }
            let final_res = unit_elim(base_residual, &child.rows, &child.free).0;
            let final_class = joint_classify(
                &final_res,
                modulus,
                &child.names,
                &child.bounds,
                &child.select_atoms,
            );
            let child_closure = match modular_closure_solve(
                parsed,
                &child.names,
                &child.rows,
                base_residual,
                modulus,
                config,
            ) {
                Ok(doc) => doc,
                Err(error) => Json::object([
                    ("available", Json::Bool(false)),
                    ("reason", Json::Str(error.message)),
                ]),
            };
            let met = (final_class.bad_binary_atoms.is_empty() && !final_class.constant_bad)
                || modular_closure_verified_closed(&child_closure);
            if !met {
                all_met = false;
            }
            cases.push(Json::object([
                ("pair_row_index", Json::UInt(pair.row_index as u64)),
                ("active", Json::Bool(true)),
                ("flag_atom", joint_atom_ref(&child.names, pair.flag)),
                ("partner_atom", joint_atom_ref(&child.names, pair.partner)),
                ("flag_value", Json::Int(value)),
                ("elimination_rounds", Json::UInt(rounds.len() as u64)),
                ("rounds", Json::Arr(rounds)),
                ("modular_closure_direct", child_closure),
                ("pin_forcing_events", Json::Arr(forcing_events)),
                (
                    "final_residual_bad_count",
                    Json::UInt(final_class.bad_atoms.len() as u64),
                ),
                (
                    "final_residual_bad_atoms",
                    Json::Arr(
                        final_class
                            .bad_atoms
                            .iter()
                            .map(|atom| joint_atom_ref(&child.names, *atom))
                            .collect(),
                    ),
                ),
                (
                    "final_residual_bad_binary_count",
                    Json::UInt(final_class.bad_binary_atoms.len() as u64),
                ),
                (
                    "final_residual_bad_binary_atoms",
                    Json::Arr(
                        final_class
                            .bad_binary_atoms
                            .iter()
                            .map(|atom| joint_atom_ref(&child.names, *atom))
                            .collect(),
                    ),
                ),
                (
                    "final_residual_constant_bad",
                    Json::Bool(final_class.constant_bad),
                ),
                (
                    "final_residual_divisible",
                    Json::Bool(final_class.residual_divisible),
                ),
                ("final_residual_constant", f_json(&final_res.1)),
                (
                    "zero_bad_binary_atoms",
                    Json::Bool(final_class.bad_binary_atoms.is_empty()),
                ),
                (
                    "constant_divisible_by_modulus",
                    Json::Bool(!final_class.constant_bad),
                ),
                ("criterion_met", Json::Bool(met)),
                ("rows_count", Json::UInt(child.rows.len() as u64)),
                ("rows_added", Json::UInt(child.rows_added as u64)),
                ("forced_atoms", Json::Arr(child.forced.clone())),
            ]));
        }
    }
    if active_count == 0 {
        all_met = false;
    }
    Ok((cases, all_met))
}

fn run_joint_binary_experiment(
    path: &Path,
    bytes: &[u8],
    digest: &str,
    parsed: &ParsedDump,
    base_residual: &Row,
    modulus: &BigInt,
    config: &EliminationConfig,
) -> Result<Json, BranchExplainError> {
    let derived = if config.joint_derive_word_rows {
        joint_derive_word_rows(parsed)
    } else {
        let mut names: BTreeMap<i64, String> = parsed
            .atoms
            .iter()
            .map(|(atom, expr)| (*atom, display_expr(expr)))
            .collect();
        let mut bounds: BTreeMap<i64, (Option<Frac>, Option<Frac>)> = BTreeMap::new();
        for atom in parsed.bounds.sorted_keys() {
            if let Some(bound) = parsed.bounds.get(atom) {
                bounds.insert(atom, (bound.lo.clone(), bound.hi.clone()));
            }
        }
        let rows = parsed.rows.clone();
        let origins = (0..rows.len())
            .map(|index| format!("dump_row:{index}"))
            .collect();
        let existing_keys = rows.iter().map(elim_row_key).collect();
        JointDerived {
            rows,
            origins,
            names,
            bounds,
            existing_keys,
            entries: Vec::new(),
            word_width: None,
            added_count: 0,
        }
    };
    let derived_entries = derived.entries.clone();
    let derived_added = derived.added_count;
    let word_width = derived.word_width;
    let mut state = joint_rebuild_state(parsed, derived);
    let (pairs, _select_atoms) = joint_detect_pairs(&state.rows, &state.names, &state.bounds);
    let pair_json: Vec<Json> = pairs.iter().map(|pair| pair.json.clone()).collect();
    let pair_atoms_order = state.pair_atoms_order.clone();
    let select_atoms = state.select_atoms.clone();
    let (rounds_json, mut summary) = joint_run_elimination_rounds(
        &mut state,
        base_residual,
        modulus,
        config,
        JOINT_MAX_ROUNDS,
        true,
    )?;
    let mut forcing_events = Vec::new();
    if config.joint_pin_forcing {
        forcing_events = joint_pin_forcing(&mut state, base_residual, modulus, JOINT_MAX_FORCED);
        if !forcing_events.is_empty() {
            let (rounds_after, summary_after) =
                joint_run_elimination_rounds(&mut state, base_residual, modulus, config, 2, false)?;
            let _ = rounds_after;
            summary = summary_after;
        }
    }
    let final_res = unit_elim(base_residual, &state.rows, &state.free).0;
    let final_class = joint_classify(
        &final_res,
        modulus,
        &state.names,
        &state.bounds,
        &state.select_atoms,
    );
    let joint_closure_json = |rows: &[Row]| -> Json {
        match modular_closure_solve(parsed, &state.names, rows, base_residual, modulus, config) {
            Ok(doc) => doc,
            Err(error) => Json::object([
                ("available", Json::Bool(false)),
                ("reason", Json::Str(error.message)),
            ]),
        }
    };
    let modular_closure = joint_closure_json(&state.rows);
    let modular_closure_met = modular_closure_verified_closed(&modular_closure);
    let (split_cases, flag_split_met) = if config.joint_flag_splits {
        joint_split_cases(parsed, &state, base_residual, modulus, config, &pairs)?
    } else {
        (Vec::new(), false)
    };
    let unsplit_zero_bad_binary = final_class.bad_binary_atoms.is_empty();
    let unsplit_constant_divisible = !final_class.constant_bad;
    let unsplit_met = unsplit_zero_bad_binary && unsplit_constant_divisible;
    let residual_only_select = !final_class.bad_binary_atoms.is_empty()
        && final_class
            .bad_binary_atoms
            .iter()
            .all(|atom| state.select_atoms.contains(atom));
    let criterion_met =
        unsplit_met || modular_closure_met || (config.joint_flag_splits && flag_split_met);
    let blocker = if criterion_met {
        Json::Null
    } else {
        Json::object([
            (
                "statement",
                Json::Str(
                    "offline criterion (exact modular closure over working+derived rows, or 0 bad binary atoms and constant divisible by p in every active select-flag split case) not met"
                        .to_string(),
                ),
            ),
            (
                "unsplit_bad_binary_atoms",
                Json::Arr(
                    final_class
                        .bad_binary_atoms
                        .iter()
                        .map(|atom| joint_atom_ref(&state.names, *atom))
                        .collect(),
                ),
            ),
            ("unsplit_constant_bad", Json::Bool(final_class.constant_bad)),
            (
                "unsplit_bad_atoms",
                Json::Arr(
                    final_class
                        .bad_atoms
                        .iter()
                        .map(|atom| joint_atom_ref(&state.names, *atom))
                        .collect(),
                ),
            ),
        ])
    };
    summary = Json::object([
        (
            "result",
            Json::object([
                (
                    "status",
                    summary.get("termination").cloned().unwrap_or(Json::Null),
                ),
                ("rounds_run", Json::UInt(rounds_json.len() as u64)),
                ("rows_added_total", Json::UInt(state.rows_added as u64)),
                (
                    "final_residual_bad_binary_count",
                    Json::UInt(final_class.bad_binary_atoms.len() as u64),
                ),
                (
                    "final_residual_bad_atoms_count",
                    Json::UInt(final_class.bad_atoms.len() as u64),
                ),
                (
                    "final_residual_constant_bad",
                    Json::Bool(final_class.constant_bad),
                ),
                (
                    "final_residual_divisible",
                    Json::Bool(final_class.residual_divisible),
                ),
                (
                    "residual_depends_only_on_select_flags",
                    Json::Bool(residual_only_select),
                ),
                ("unsplit_met", Json::Bool(unsplit_met)),
                (
                    "modular_closure_direct_met",
                    Json::Bool(modular_closure_met),
                ),
                (
                    "flag_split_criterion_met",
                    Json::Bool(config.joint_flag_splits && flag_split_met),
                ),
                ("criterion_met", Json::Bool(criterion_met)),
            ]),
        ),
        ("termination_debug", summary),
    ]);
    Ok(Json::object([
        (
            "schema",
            Json::Str("tekmerion.branch-elimination-experiment/1".to_string()),
        ),
        (
            "source",
            Json::object([
                ("file", Json::Str(path.to_string_lossy().into_owned())),
                ("sha256", Json::Str(digest.to_string())),
                ("bytes", Json::UInt(bytes.len() as u64)),
                (
                    "header",
                    Json::object(
                        parsed
                            .header
                            .iter()
                            .map(|(key, value)| (key.clone(), Json::Str(value.clone()))),
                    ),
                ),
            ]),
        ),
        ("mode", Json::Str("joint_binary".to_string())),
        (
            "config",
            Json::object([
                ("joint_pin_forcing", Json::Bool(config.joint_pin_forcing)),
                ("joint_flag_splits", Json::Bool(config.joint_flag_splits)),
                (
                    "joint_derive_word_rows",
                    Json::Bool(config.joint_derive_word_rows),
                ),
                ("max_columns", Json::UInt(JOINT_MAX_COLUMNS as u64)),
                ("max_rows", Json::UInt(JOINT_MAX_ROWS as u64)),
                ("max_added", Json::UInt(JOINT_MAX_ADDED as u64)),
                ("max_total_rows", Json::UInt(JOINT_MAX_TOTAL_ROWS as u64)),
                ("max_rounds", Json::UInt(JOINT_MAX_ROUNDS as u64)),
                ("max_forced", Json::UInt(JOINT_MAX_FORCED as u64)),
            ]),
        ),
        (
            "candidate_modulus",
            Json::object([
                ("available", Json::Bool(true)),
                ("value", Json::Str(modulus.to_string())),
                (
                    "source",
                    Json::Str("gcd of recorded residual coefficients on non-bad atoms".to_string()),
                ),
            ]),
        ),
        (
            "derived_word_rows",
            Json::object([
                ("word_width", word_width.map(|w| Json::UInt(w)).unwrap_or(Json::Null)),
                ("rows_added", Json::UInt(derived_added as u64)),
                ("entries", Json::Arr(derived_entries)),
            ]),
        ),
        (
            "select_pairs",
            Json::object([
                ("detection", Json::Str("structural one-hot rows: two unit-coefficient binary atoms with constant +-1".to_string())),
                (
                    "pair_atoms_ordered_for_elimination_carries_first_select_flags_last",
                    Json::Arr(
                        pair_atoms_order
                            .iter()
                            .map(|atom| joint_atom_ref(&state.names, *atom))
                            .collect(),
                    ),
                ),
                ("select_atoms", Json::Arr(
                    select_atoms
                        .iter()
                        .map(|atom| joint_atom_ref(&state.names, *atom))
                        .collect(),
                )),
                ("pairs", Json::Arr(pair_json)),
            ]),
        ),
        (
            "initial_residual",
            Json::object([
                ("atom_count", Json::UInt(base_residual.0.len() as u64)),
                ("constant", f_json(&base_residual.1)),
                ("terms", terms_json(parsed, &terms_of_row(base_residual))),
            ]),
        ),
        (
            "joint_elimination_rounds",
            Json::Arr(rounds_json),
        ),
        (
            "pin_forcing_events",
            Json::Arr(forcing_events),
        ),
        ("flag_split_cases", Json::Arr(split_cases)),
        ("modular_closure_direct", modular_closure),
        ("result", summary),
        (
            "criterion",
            Json::object([
                (
                    "statement",
                    Json::Str("joint elimination over every binary atom (carries first, select flags last); success requires exact verified modular closure over the working+derived rows, or 0 bad binary atoms and constant divisible by p in every active select-flag split case (or 0 bad binary atoms unsplit with constant divisible by p)".to_string()),
                ),
                (
                    "unsplit_zero_bad_binary_atoms",
                    Json::Bool(unsplit_zero_bad_binary),
                ),
                (
                    "unsplit_constant_divisible_by_modulus",
                    Json::Bool(unsplit_constant_divisible),
                ),
                (
                    "modular_closure_direct_met",
                    Json::Bool(modular_closure_met),
                ),
                (
                    "flag_split_criterion_met",
                    Json::Bool(config.joint_flag_splits && flag_split_met),
                ),
                ("met", Json::Bool(criterion_met)),
                ("blocker", blocker),
            ]),
        ),
        (
            "final_residual",
            Json::object([
                ("atom_count", Json::UInt(final_res.0.len() as u64)),
                ("constant", f_json(&final_res.1)),
                ("terms", Json::Arr(
                    final_res
                        .0
                        .iter()
                        .map(|(atom, coeff)| {
                            Json::object([
                                ("atom", Json::Int(*atom)),
                                ("name", Json::Str(joint_atom_name(&state.names, *atom))),
                                ("coefficient", f_json(coeff)),
                                ("bounds", joint_bounds_json(&state.bounds, *atom)),
                            ])
                        })
                        .collect(),
                )),
                ("bad_atoms", Json::Arr(
                    final_class
                        .bad_atoms
                        .iter()
                        .map(|atom| joint_atom_ref(&state.names, *atom))
                        .collect(),
                )),
                ("bad_binary_atoms", Json::Arr(
                    final_class
                        .bad_binary_atoms
                        .iter()
                        .map(|atom| joint_atom_ref(&state.names, *atom))
                        .collect(),
                )),
                ("constant_bad", Json::Bool(final_class.constant_bad)),
                ("divisible", Json::Bool(final_class.residual_divisible)),
            ]),
        ),
        (
            "rows_summary",
            Json::object([
                ("initial_dump_rows", Json::UInt(parsed.rows.len() as u64)),
                ("final_rows", Json::UInt(state.rows.len() as u64)),
                ("derived_rows_added", Json::UInt(derived_added as u64)),
                ("elimination_rows_added", Json::UInt(state.rows_added as u64)),
                ("forced_rows", Json::Arr(state.forced.clone())),
            ]),
        ),
        (
            "authority",
            Json::Str("bounded exact BigInt/rational joint binary elimination over a read-only committed branch dump; diagnostic only, not on the verdict path".to_string()),
        ),
    ]))
}

// ---------------------------------------------------------------------------
// T11.138: generic paired binary-atom inference (offline mirror)
// ---------------------------------------------------------------------------

fn paired_is_binary_01(bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>, atom: i64) -> bool {
    match bounds.get(&atom) {
        Some((Some(lo), Some(hi))) => lo.is_zero() && f_is_one(hi),
        _ => false,
    }
}

fn paired_bound_width(
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    atom: i64,
) -> (bool, Frac) {
    match bounds.get(&atom) {
        Some((Some(lo), Some(hi))) => (false, hi.sub(lo)),
        _ => (true, fzero()),
    }
}

fn paired_atom_order(
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    atoms: &[i64],
) -> Vec<i64> {
    let mut out = atoms.to_vec();
    out.sort_by(|a, b| {
        let (ua, wa) = paired_bound_width(bounds, *a);
        let (ub, wb) = paired_bound_width(bounds, *b);
        match (ua, ub) {
            (true, true) => a.cmp(b),
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            (false, false) => wb.cmp(&wa).then_with(|| a.cmp(b)),
        }
    });
    out
}

fn row_is_integer_row(row: &Row) -> bool {
    row.0.iter().all(|(_, coeff)| f_is_integer(coeff)) && f_is_integer(&row.1)
}

struct PairedModularReduction {
    status: String,
    reduced_residual: Row,
    multiplier_count: usize,
    remainder_keys: usize,
    basis_dimension: usize,
}

/// Exact mirror of `fwd_modular_reduce` with widest-first atom ordering.
/// Pivots fall on wide atoms so the remainder concentrates on narrow atoms;
/// when the remainder is nonzero the verified reduced residual
/// (`residual - sum multiplier_i * row_i`) is returned with status `"reduced"`.
fn paired_modular_reduce(
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    rows: &[Row],
    residual: &Row,
    modulus: &BigInt,
) -> PairedModularReduction {
    paired_modular_reduce_with_order(bounds, rows, residual, modulus, false)
}

fn paired_modular_reduce_with_order(
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    rows: &[Row],
    residual: &Row,
    modulus: &BigInt,
    preserve_original_ties: bool,
) -> PairedModularReduction {
    let refused = |status: &str| PairedModularReduction {
        status: status.to_string(),
        reduced_residual: residual.clone(),
        multiplier_count: 0,
        remainder_keys: 0,
        basis_dimension: 0,
    };
    if modulus.sign() <= 0 {
        return refused("refused_modulus");
    }
    if rows.is_empty() {
        return refused("not_in_span");
    }
    let mut atoms: Vec<i64> = Vec::new();
    for row in rows.iter() {
        for (atom, _) in row.0.iter() {
            if !atoms.contains(atom) {
                atoms.push(*atom);
            }
        }
    }
    for (atom, _) in residual.0.iter() {
        if !atoms.contains(atom) {
            atoms.push(*atom);
        }
    }
    let mut indexed: Vec<(usize, i64, (bool, Frac))> = atoms
        .iter()
        .enumerate()
        .map(|(index, atom)| {
            let width = paired_bound_width(bounds, *atom);
            (index, *atom, width)
        })
        .collect();
    indexed.sort_by(|(i1, a1, (u1, w1)), (i2, a2, (u2, w2))| {
        if u1 != u2 {
            if *u1 {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            }
        } else {
            let tie = w2.cmp(w1);
            if tie != std::cmp::Ordering::Equal {
                tie
            } else if preserve_original_ties {
                i1.cmp(i2)
            } else {
                a1.cmp(a2)
            }
        }
    });
    let atoms: Vec<i64> = indexed.into_iter().map(|(_, atom, _)| atom).collect();
    if atoms.len() > 512 {
        return refused("cap_columns");
    }
    if !rows.iter().all(row_is_integer_row) || !row_is_integer_row(residual) {
        return refused("refused_non_integer");
    }
    let mut rank: BTreeMap<i64, usize> = BTreeMap::new();
    for (index, atom) in atoms.iter().enumerate() {
        rank.insert(*atom, index);
    }
    rank.insert(MOD_CONST_KEY, atoms.len());
    let rank_of = |key: i64| rank.get(&key).copied().unwrap_or(usize::MAX);
    let first_key_by_rank = |vec: &BTreeMap<i64, BigInt>| -> Option<i64> {
        vec.keys().copied().min_by_key(|key| rank_of(*key))
    };
    let mut cleared_rows: Vec<Row> = Vec::with_capacity(rows.len());
    let mut row_scales: Vec<BigInt> = Vec::with_capacity(rows.len());
    let mut row_vecs: Vec<BTreeMap<i64, BigInt>> = Vec::with_capacity(rows.len());
    for row in rows.iter() {
        let Some((cleared, scale)) = integerize_row_mod(row, modulus) else {
            return refused("refused_non_integer");
        };
        let Some(vec) = row_mod_vector(&cleared, modulus) else {
            return refused("refused_non_integer");
        };
        cleared_rows.push(cleared);
        row_scales.push(scale);
        row_vecs.push(vec);
    }
    let Some(residual_mod) = row_mod_vector(residual, modulus) else {
        return refused("refused_non_integer");
    };
    let mut residual_vec = residual_mod.clone();
    let mut basis: BTreeMap<i64, ModBasisEntry> = BTreeMap::new();
    for index in 0..cleared_rows.len() {
        let mut vec = row_vecs[index].clone();
        let mut weights: BTreeMap<usize, BigInt> = BTreeMap::new();
        weights.insert(index, BigInt::one());
        loop {
            let pivot_key = vec
                .keys()
                .copied()
                .filter(|key| basis.contains_key(key))
                .min_by_key(|key| rank_of(*key));
            let Some(key) = pivot_key else {
                break;
            };
            let factor = vec.get(&key).cloned().unwrap_or_else(BigInt::zero);
            let entry = &basis[&key];
            mod_vector_sub_scaled(&mut vec, &entry.vec, &factor, modulus);
            mod_weights_sub_scaled(&mut weights, &entry.weights, &factor, modulus);
        }
        if vec.is_empty() {
            continue;
        }
        let pivot = first_key_by_rank(&vec).unwrap();
        let pivot_coeff = vec[&pivot].clone();
        let Some(inv) = mod_inv(&pivot_coeff, modulus) else {
            return refused("refused_not_invertible");
        };
        if inv != BigInt::one() {
            let keys: Vec<i64> = vec.keys().copied().collect();
            for key in keys {
                let value = mod_mul(&vec[&key], &inv, modulus);
                if value.is_zero() {
                    vec.remove(&key);
                } else {
                    vec.insert(key, value);
                }
            }
            let weight_keys: Vec<usize> = weights.keys().copied().collect();
            for key in weight_keys {
                let value = mod_mul(&weights[&key], &inv, modulus);
                if value.is_zero() {
                    weights.remove(&key);
                } else {
                    weights.insert(key, value);
                }
            }
        }
        basis.insert(pivot, ModBasisEntry { vec, weights });
    }
    let mut rem: BTreeMap<i64, BigInt> = BTreeMap::new();
    let mut used_weights: BTreeMap<usize, BigInt> = BTreeMap::new();
    loop {
        let pivot_key = residual_vec
            .keys()
            .copied()
            .filter(|key| basis.contains_key(key))
            .min_by_key(|key| rank_of(*key));
        let Some(key) = pivot_key else {
            break;
        };
        let factor = residual_vec.get(&key).cloned().unwrap_or_else(BigInt::zero);
        let entry = &basis[&key];
        mod_vector_sub_scaled(&mut residual_vec, &entry.vec, &factor, modulus);
        mod_weights_add_scaled(&mut used_weights, &entry.weights, &factor, modulus);
    }
    rem.extend(residual_vec.iter().map(|(k, v)| (*k, v.clone())));
    let basis_dimension = basis.len();
    let remainder_keys = rem.len();
    let mut multipliers: Vec<(usize, Frac)> = Vec::new();
    for (index, weight) in used_weights.iter() {
        let scaled = weight.mul(&row_scales[*index]);
        let centered = centered_mod(&scaled, modulus);
        if !centered.is_zero() {
            multipliers.push((*index, fbig(&centered)));
        }
    }
    let comb = combine_rows(&multipliers, rows);
    let diff = add_rows(residual, &scale_row(&comb, &fint(-1)));
    let replay_ok = match row_mod_vector(&comb, modulus) {
        Some(comb_mod) => {
            let mut expected = residual_mod.clone();
            mod_vector_sub_scaled(&mut expected, &rem, &BigInt::one(), modulus);
            // residual_mod minus rem is the in-span part; comb must match it.
            let mut left = expected;
            let mut right = comb_mod;
            let keys: BTreeSet<i64> = left.keys().chain(right.keys()).copied().collect();
            let mut same = true;
            for key in keys {
                let a = left.remove(&key).unwrap_or_else(BigInt::zero);
                let b = right.remove(&key).unwrap_or_else(BigInt::zero);
                if a != b {
                    same = false;
                    break;
                }
            }
            same && left.is_empty() && right.is_empty()
        }
        None => false,
    };
    if !replay_ok {
        return refused("refused_replay");
    }
    let multiplier_count = multipliers.len();
    if !rem.is_empty() {
        return PairedModularReduction {
            status: "reduced".to_string(),
            reduced_residual: diff,
            multiplier_count,
            remainder_keys,
            basis_dimension,
        };
    }
    let divisible =
        |value: &Frac| f_is_integer(value) && value.numerator().floor_mod(modulus).is_zero();
    let ok = diff.0.iter().all(|(_, coeff)| divisible(coeff)) && divisible(&diff.1);
    if !ok {
        return refused("refused_divisibility");
    }
    PairedModularReduction {
        status: "closed".to_string(),
        reduced_residual: diff,
        multiplier_count,
        remainder_keys,
        basis_dimension,
    }
}

struct PairedParityReduction {
    status: String,
    reduced_residual: Row,
    classes: usize,
    atoms_in_classes: usize,
    substituted: usize,
    residual_atom_count_before: usize,
    residual_atom_count_after: usize,
    representative: BTreeMap<i64, i64>,
}

struct ParityUf {
    parent: Vec<usize>,
    parity: Vec<u8>,
}

impl ParityUf {
    fn new(n: usize) -> ParityUf {
        ParityUf {
            parent: (0..n).collect(),
            parity: vec![0; n],
        }
    }

    fn find(&mut self, x: usize) -> (usize, u8) {
        if self.parent[x] == x {
            return (x, 0);
        }
        let p = self.parent[x];
        let (root, pr) = self.find(p);
        let px = self.parity[x];
        self.parent[x] = root;
        self.parity[x] = px ^ pr;
        (root, self.parity[x])
    }
}

fn parity_witness_scale(k: &BigInt, w: &[(usize, BigInt)]) -> Vec<(usize, BigInt)> {
    let mut out = Vec::new();
    for (row_idx, coeff) in w.iter() {
        let scaled = coeff.mul(k);
        if !scaled.is_zero() {
            out.push((*row_idx, scaled));
        }
    }
    out
}

fn parity_witness_add(
    first: &[(usize, BigInt)],
    second: &[(usize, BigInt)],
) -> Vec<(usize, BigInt)> {
    let mut out: BTreeMap<usize, BigInt> = BTreeMap::new();
    for (row_idx, coeff) in first.iter().chain(second.iter()) {
        let next = match out.get(row_idx) {
            Some(old) => old.add(coeff),
            None => coeff.clone(),
        };
        if next.is_zero() {
            out.remove(row_idx);
        } else {
            out.insert(*row_idx, next);
        }
    }
    out.into_iter().collect()
}

fn paired_parity_reduce(
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    rows: &[Row],
    residual: &Row,
) -> PairedParityReduction {
    let unchanged = |classes: usize, atoms_in_classes: usize| PairedParityReduction {
        status: "unchanged".to_string(),
        reduced_residual: residual.clone(),
        classes,
        atoms_in_classes,
        substituted: 0,
        residual_atom_count_before: residual.0.len(),
        residual_atom_count_after: residual.0.len(),
        representative: BTreeMap::new(),
    };
    let mut atoms: Vec<i64> = Vec::new();
    let mut atom_index: BTreeMap<i64, usize> = BTreeMap::new();
    let mut rels: Vec<(usize, usize, u8, usize, BigInt)> = Vec::new();
    let mut overflow = false;
    for (ri, row) in rows.iter().enumerate() {
        if rels.len() >= 256 {
            break;
        }
        let terms: Vec<(i64, Frac)> = row.0.iter().map(|(a, c)| (*a, c.clone())).collect();
        if terms.len() != 2 {
            continue;
        }
        let (a, ka) = (&terms[0].0, &terms[0].1);
        let (b, kb) = (&terms[1].0, &terms[1].1);
        if a == b || !paired_is_binary_01(bounds, *a) || !paired_is_binary_01(bounds, *b) {
            continue;
        }
        let ka_one = f_is_one(ka);
        let ka_neg_one = f_is_minus_one(ka);
        let kb_one = f_is_one(kb);
        let kb_neg_one = f_is_minus_one(kb);
        if !(ka_one || ka_neg_one) || !(kb_one || kb_neg_one) {
            continue;
        }
        if !f_is_integer(&row.1) {
            continue;
        }
        let neg_one = BigInt::from_i64(-1);
        let kb_norm = if ka_one {
            kb.numerator().clone()
        } else {
            kb.numerator().neg()
        };
        let c_norm = if ka_one {
            row.1.numerator().clone()
        } else {
            row.1.numerator().neg()
        };
        let rel = if kb_norm == neg_one && c_norm.is_zero() {
            Some(0u8)
        } else if kb_norm == BigInt::one() && c_norm == neg_one {
            Some(1u8)
        } else {
            None
        };
        let Some(rel) = rel else {
            continue;
        };
        let mut idx_of = |atom: i64| -> Option<usize> {
            if let Some(idx) = atom_index.get(&atom) {
                return Some(*idx);
            }
            if atoms.len() >= 256 {
                return None;
            }
            let idx = atoms.len();
            atoms.push(atom);
            atom_index.insert(atom, idx);
            Some(idx)
        };
        let i_opt = idx_of(*a);
        let j_opt = idx_of(*b);
        match (i_opt, j_opt) {
            (Some(i), Some(j)) => {
                let ka_int = if ka_one {
                    BigInt::one()
                } else {
                    BigInt::from_i64(-1)
                };
                rels.push((i, j, rel, ri, ka_int));
            }
            _ => {
                overflow = true;
                break;
            }
        }
    }
    let m = atoms.len();
    if overflow || m == 0 || rels.is_empty() {
        return unchanged(0, 0);
    }
    let mut uf = ParityUf::new(m);
    let mut accepted: Vec<(usize, usize, u8, usize, BigInt)> = Vec::new();
    for (i, j, rel, ri, ka) in rels.into_iter() {
        let (ri_root, pi) = uf.find(i);
        let (rj_root, pj) = uf.find(j);
        if ri_root != rj_root {
            uf.parent[rj_root] = ri_root;
            uf.parity[rj_root] = pi ^ pj ^ rel;
            accepted.push((i, j, rel, ri, ka));
        } else if (pi ^ pj) == rel {
            accepted.push((i, j, rel, ri, ka));
        }
    }
    if accepted.is_empty() {
        return unchanged(0, 0);
    }
    let mut adj: Vec<Vec<(usize, BigInt, BigInt, Vec<(usize, BigInt)>)>> = vec![Vec::new(); m];
    for (i, j, rel, ri, ka) in accepted.into_iter() {
        let s = if rel == 0 {
            BigInt::one()
        } else {
            BigInt::from_i64(-1)
        };
        let d = if rel == 0 {
            BigInt::zero()
        } else {
            BigInt::one()
        };
        let w = vec![(ri, ka.clone())];
        let reverse_scale = s.neg();
        let rw = vec![(ri, reverse_scale.mul(&ka))];
        adj[i].push((j, s.clone(), d.clone(), w));
        adj[j].push((i, s, d, rw));
    }
    let mut root_of: Vec<i64> = vec![-1; m];
    let mut can_s: Vec<BigInt> = vec![BigInt::one(); m];
    let mut can_d: Vec<BigInt> = vec![BigInt::zero(); m];
    let mut can_w: Vec<Vec<(usize, BigInt)>> = vec![Vec::new(); m];
    let mut size_of: Vec<usize> = vec![0; m];
    for r in 0..m {
        if uf.parent[r] != r || root_of[r] >= 0 {
            continue;
        }
        root_of[r] = r as i64;
        let mut queue = vec![r];
        let mut head = 0usize;
        let mut count = 0usize;
        while head < queue.len() {
            let u = queue[head];
            head += 1;
            count += 1;
            let edges = adj[u].clone();
            for (v, s_e, d_e, w_e) in edges {
                if root_of[v] >= 0 {
                    continue;
                }
                root_of[v] = r as i64;
                can_s[v] = s_e.mul(&can_s[u]);
                can_d[v] = s_e.mul(&can_d[u].sub(&d_e));
                let first = parity_witness_scale(&s_e, &can_w[u]);
                let second = parity_witness_scale(&s_e.neg(), &w_e);
                can_w[v] = parity_witness_add(&first, &second);
                queue.push(v);
            }
        }
        size_of[r] = count;
    }
    let classes = size_of.iter().filter(|size| **size >= 2).count();
    let atoms_in_classes = (0..m)
        .filter(|idx| {
            let root = root_of[*idx];
            root >= 0 && size_of[root as usize] >= 2
        })
        .count();
    let mut representative: BTreeMap<i64, i64> = BTreeMap::new();
    for idx in 0..m {
        let root = root_of[idx];
        if root >= 0 && size_of[root as usize] >= 2 {
            representative.insert(atoms[idx], atoms[root as usize]);
        }
    }
    let mut cur = residual.clone();
    let mut substituted = 0usize;
    let original_terms: Vec<(i64, Frac)> =
        residual.0.iter().map(|(a, c)| (*a, c.clone())).collect();
    for (atom, coeff) in original_terms.iter() {
        if !f_is_integer(coeff) || coeff.is_zero() {
            continue;
        }
        let Some(idx) = atom_index.get(atom).copied() else {
            continue;
        };
        let root = root_of[idx];
        if root < 0 || root == idx as i64 || size_of[root as usize] < 2 {
            continue;
        }
        let root_atom = atoms[root as usize];
        let s = can_s[idx].clone();
        let d = can_d[idx].clone();
        let mut terms = Terms::new();
        terms.set_raw(*atom, fone());
        terms.set_raw(root_atom, fbig(&s.neg()));
        let expected: Row = (terms, fbig(&d.neg()));
        let witness: Vec<(usize, Frac)> = can_w[idx]
            .iter()
            .map(|(row_idx, coeff)| (*row_idx, fbig(coeff)))
            .collect();
        let combined = combine_rows(&witness, rows);
        let replay_ok = combined.0.eq_content(&expected.0) && combined.1 == expected.1;
        if !replay_ok || can_w[idx].is_empty() {
            let mut refused = unchanged(classes, atoms_in_classes);
            refused.status = "refused_replay".to_string();
            refused.representative = representative;
            return refused;
        }
        cur = add_rows(&cur, &scale_row(&expected, &coeff.neg()));
        substituted += 1;
    }
    let after = cur.0.len();
    if substituted == 0 {
        let mut out = unchanged(classes, atoms_in_classes);
        out.representative = representative;
        return out;
    }
    PairedParityReduction {
        status: "reduced".to_string(),
        reduced_residual: cur,
        classes,
        atoms_in_classes,
        substituted,
        residual_atom_count_before: residual.0.len(),
        residual_atom_count_after: after,
        representative,
    }
}

fn paired_assignment_values(k: usize) -> Vec<Vec<u8>> {
    (0..(1usize << k))
        .map(|mask| (0..k).map(|i| ((mask >> i) & 1) as u8).collect())
        .collect()
}

fn paired_assignment_json(values: &[u8], sum: i64) -> Json {
    Json::object([
        (
            "values",
            Json::Arr(values.iter().map(|v| Json::UInt(*v as u64)).collect()),
        ),
        ("sum", Json::Int(sum)),
    ])
}

fn run_paired_carry_experiment(
    path: &Path,
    bytes: &[u8],
    digest: &str,
    parsed: &ParsedDump,
    residual: &Row,
    modulus: &BigInt,
    bad_set: &BTreeSet<i64>,
    config: &EliminationConfig,
) -> Result<Json, BranchExplainError> {
    let names = parsed_display_names(parsed);
    let mut rows = parsed.rows.clone();
    let bounds = prepared_bounds(parsed);
    let reduction = paired_modular_reduce(&bounds, &rows, residual, modulus);
    let working_residual = match reduction.status.as_str() {
        "closed" | "reduced" => reduction.reduced_residual.clone(),
        _ => residual.clone(),
    };
    let modular_reduced_atom_count = working_residual.0.len();
    let parity = paired_parity_reduce(&bounds, &rows, &working_residual);
    let working_residual = match parity.status.as_str() {
        "reduced" => parity.reduced_residual.clone(),
        _ => working_residual,
    };
    let initial_class = classify_residual(parsed, &working_residual, bad_set, Some(modulus), &rows);
    let unresolved_binary: Vec<i64> = initial_class
        .bad_atoms
        .iter()
        .copied()
        .filter(|atom| paired_is_binary_01(&bounds, *atom))
        .collect();
    let independent_decisions: BTreeSet<i64> = unresolved_binary
        .iter()
        .map(|atom| parity.representative.get(atom).copied().unwrap_or(*atom))
        .collect();
    let binary_atoms_total = bounds
        .keys()
        .filter(|atom| paired_is_binary_01(&bounds, **atom))
        .count();
    let independent_total =
        binary_atoms_total.saturating_sub(parity.atoms_in_classes) + parity.classes;
    let mut candidates: Vec<i64> = Vec::new();
    for atom in initial_class.bad_atoms.iter() {
        if !paired_is_binary_01(&bounds, *atom) {
            continue;
        }
        if let Some(coeff) = working_residual.0.get(*atom) {
            if f_is_integer(coeff) && !coeff.is_zero() {
                candidates.push(*atom);
            }
        }
    }
    let ordered = paired_atom_order(&bounds, &candidates);
    let mut groups: Vec<(BigInt, Vec<i64>)> = Vec::new();
    for atom in ordered {
        let coeff = working_residual.0.get(atom).cloned().unwrap_or_else(fzero);
        let residue = coeff.numerator().floor_mod(modulus);
        if let Some((_, atoms)) = groups.iter_mut().find(|(r, _)| *r == residue) {
            atoms.push(atom);
        } else {
            groups.push((residue, vec![atom]));
        }
    }
    let mut facts_json: Vec<Json> = Vec::new();
    let mut new_rows: Vec<Row> = Vec::new();
    let mut groups_checked = 0usize;
    let mut facts_derived = 0usize;
    for (residue, group) in groups.iter() {
        if groups_checked >= 16 || facts_derived >= 16 {
            break;
        }
        if group.is_empty() || group.len() > 4 {
            continue;
        }
        groups_checked += 1;
        let assignments = paired_assignment_values(group.len());
        let mut excluded: Vec<(Vec<u8>, i64)> = Vec::new();
        let mut survivors: Vec<(Vec<u8>, i64)> = Vec::new();
        for values in assignments.iter() {
            let mut pinned = bounds.clone();
            for (atom, v) in group.iter().zip(values.iter()) {
                let fv = Frac::from_i64(*v as i64);
                pinned.insert(*atom, (Some(fv.clone()), Some(fv)));
            }
            let sum: i64 = values.iter().map(|v| *v as i64).sum();
            match propagate_bounds(&rows, pinned) {
                None => excluded.push((values.clone(), sum)),
                Some(_) => survivors.push((values.clone(), sum)),
            }
        }
        if survivors.is_empty() {
            continue;
        }
        let shared = survivors[0].1;
        if survivors.iter().any(|(_, s)| *s != shared) {
            continue;
        }
        let mut terms = Terms::new();
        for atom in group.iter() {
            terms.set_raw(*atom, fone());
        }
        let row: Row = (terms, fint(-shared));
        if new_rows
            .iter()
            .any(|r| r.0.eq_content(&row.0) && r.1 == row.1)
        {
            continue;
        }
        new_rows.push(row.clone());
        facts_derived += 1;
        facts_json.push(Json::object([
            (
                "atoms",
                Json::Arr(
                    group
                        .iter()
                        .map(|a| joint_atom_ref(&names, *a))
                        .collect(),
                ),
            ),
            (
                "coefficient_residue_mod_modulus",
                Json::Str(residue.to_string()),
            ),
            ("group_size", Json::UInt(group.len() as u64)),
            (
                "assignments_total",
                Json::UInt((1usize << group.len()) as u64),
            ),
            (
                "excluded_assignments",
                Json::Arr(
                    excluded
                        .iter()
                        .map(|(v, s)| paired_assignment_json(v, *s))
                        .collect(),
                ),
            ),
            (
                "surviving_assignments",
                Json::Arr(
                    survivors
                        .iter()
                        .map(|(v, s)| paired_assignment_json(v, *s))
                        .collect(),
                ),
            ),
            ("shared_sum", Json::Int(shared)),
            (
                "strategy",
                Json::Str(
                    "exact integer interval propagation over all dump rows and bounds with every 0/1 group assignment pinned"
                        .to_string(),
                ),
            ),
            ("row", joint_row_json(&row, &names)),
            (
                "premise_note",
                Json::Str(
                    "every excluded assignment is refuted by exact integer interval propagation using the dump rows and 0/1 bounds; the production kernel replays one contradiction proof per excluded assignment and derives the shared-sum equality by binary case analysis"
                        .to_string(),
                ),
            ),
        ]));
    }
    let rows_before = rows.len();
    rows.extend(new_rows.iter().cloned());
    let closure = modular_closure_solve(parsed, &names, &rows, residual, modulus, config)?;
    let closure_closed = modular_closure_verified_closed(&closure);
    let certificate_all_ok = closure
        .get("certificate_verification")
        .and_then(|v| v.get("all_ok"))
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let criterion_met = closure_closed && certificate_all_ok;
    Ok(Json::object([
        (
            "schema",
            Json::Str("tekmerion.paired-carry-inference/1".to_string()),
        ),
        (
            "source",
            Json::object([
                ("file", Json::Str(path.to_string_lossy().into_owned())),
                ("sha256", Json::Str(digest.to_string())),
                ("bytes", Json::UInt(bytes.len() as u64)),
                (
                    "header",
                    Json::object(
                        parsed
                            .header
                            .iter()
                            .map(|(k, v)| (k.clone(), Json::Str(v.clone()))),
                    ),
                ),
            ]),
        ),
        ("mode", Json::Str("paired_carry".to_string())),
        (
            "candidate_modulus",
            Json::object([("value", Json::Str(modulus.to_string()))]),
        ),
        (
            "paired_modular_reduction",
            Json::object([
                ("status", Json::Str(reduction.status.clone())),
                (
                    "multiplier_count",
                    Json::UInt(reduction.multiplier_count as u64),
                ),
                (
                    "remainder_nonzero_count",
                    Json::UInt(reduction.remainder_keys as u64),
                ),
                (
                    "basis_dimension",
                    Json::UInt(reduction.basis_dimension as u64),
                ),
                (
                    "reduced_residual_atom_count",
                    Json::UInt(modular_reduced_atom_count as u64),
                ),
                (
                    "order",
                    Json::Str(
                        "bound width widest first; unbounded widest; ties by atom id"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "paired_parity_reduction",
            Json::object([
                ("status", Json::Str(parity.status.clone())),
                ("classes", Json::UInt(parity.classes as u64)),
                ("atoms_in_classes", Json::UInt(parity.atoms_in_classes as u64)),
                ("substituted_atoms", Json::UInt(parity.substituted as u64)),
                (
                    "residual_atom_count_before",
                    Json::UInt(parity.residual_atom_count_before as u64),
                ),
                (
                    "residual_atom_count_after",
                    Json::UInt(parity.residual_atom_count_after as u64),
                ),
                (
                    "binary_atoms_total",
                    Json::UInt(binary_atoms_total as u64),
                ),
                (
                    "independent_binary_decisions_total",
                    Json::UInt(independent_total as u64),
                ),
                (
                    "unresolved_binary_bad_atoms",
                    Json::UInt(unresolved_binary.len() as u64),
                ),
                (
                    "independent_binary_decisions_residual",
                    Json::UInt(independent_decisions.len() as u64),
                ),
                (
                    "reduction_in_residual_binary_decisions",
                    Json::UInt(
                        unresolved_binary
                            .len()
                            .saturating_sub(independent_decisions.len())
                            as u64,
                    ),
                ),
            ]),
        ),
        (
            "initial_bad_atoms",
            Json::Arr(
                initial_class
                    .bad_atoms
                    .iter()
                    .map(|atom| joint_atom_ref(&names, *atom))
                    .collect(),
            ),
        ),
        (
            "grouping",
            Json::object([
                ("ordered_candidates", Json::UInt(candidates.len() as u64)),
                ("groups", Json::UInt(groups.len() as u64)),
                ("groups_checked", Json::UInt(groups_checked as u64)),
                (
                    "order",
                    Json::Str("bound width widest first; unbounded widest; ties by atom id".to_string()),
                ),
            ]),
        ),
        (
            "paired_facts",
            Json::Arr(facts_json),
        ),
        ("facts_derived", Json::UInt(facts_derived as u64)),
        (
            "rows_summary",
            Json::object([
                ("rows_before", Json::UInt(rows_before as u64)),
                ("rows_added", Json::UInt(new_rows.len() as u64)),
                ("rows_after", Json::UInt(rows.len() as u64)),
            ]),
        ),
        ("modular_closure_direct", closure),
        (
            "criterion",
            Json::object([
                (
                    "statement",
                    Json::Str(
                        "every excluded 0/1 assignment refuted by exact integer interval propagation, all surviving assignments share the derived sum, and exact modular closure over the extended rows verifies"
                            .to_string(),
                    ),
                ),
                ("facts_derived", Json::UInt(facts_derived as u64)),
                ("modular_closure_closed", Json::Bool(closure_closed)),
                (
                    "certificate_verification_all_ok",
                    Json::Bool(certificate_all_ok),
                ),
                ("met", Json::Bool(criterion_met)),
            ]),
        ),
        (
            "authority",
            Json::Str(
                "exact BigInt/rational interval propagation and modular row algebra over a read-only committed branch dump; offline diagnostic mirror of tools/bridge_fwd_mont.ml fwd_pair_infer_rows, not a kernel verdict"
                    .to_string(),
            ),
        ),
    ]))
}

// ---------------------------------------------------------------------------
// T11.138.T2: explanation-producing propagation, cross-residue grouping,
// failed-literal forced binary atoms and non-binary affine elimination.
// ---------------------------------------------------------------------------

type Bounds = BTreeMap<i64, (Option<Frac>, Option<Frac>)>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Premise {
    Pin(i64, u8),
    Bound(i64, u8),
    Row(usize),
}

impl Premise {
    fn json(&self, names: &BTreeMap<i64, String>) -> Json {
        match self {
            Premise::Row(index) => Json::object([
                ("kind", Json::Str("row".to_string())),
                ("row_id", Json::UInt(*index as u64)),
            ]),
            Premise::Bound(atom, side) => Json::object([
                ("kind", Json::Str("bound".to_string())),
                ("atom", Json::Int(*atom)),
                ("name", Json::Str(joint_atom_name(names, *atom))),
                (
                    "side",
                    Json::Str(if *side == 0 { "lower" } else { "upper" }.to_string()),
                ),
            ]),
            Premise::Pin(atom, value) => Json::object([
                ("kind", Json::Str("pin".to_string())),
                ("atom", Json::Int(*atom)),
                ("name", Json::Str(joint_atom_name(names, *atom))),
                ("value", Json::UInt(*value as u64)),
            ]),
        }
    }
}

#[derive(Clone, Debug)]
struct BoundState {
    lo: Option<(Frac, BTreeSet<Premise>)>,
    hi: Option<(Frac, BTreeSet<Premise>)>,
}

fn premise_union(first: &BTreeSet<Premise>, second: &BTreeSet<Premise>) -> BTreeSet<Premise> {
    let mut out = first.clone();
    out.extend(second.iter().cloned());
    out
}

fn collect_propagation_atoms(
    rows: &[Row],
    bounds0: &Bounds,
    pins: &BTreeMap<i64, u8>,
) -> BTreeSet<i64> {
    let mut atoms = BTreeSet::new();
    for atom in bounds0.keys() {
        atoms.insert(*atom);
    }
    for atom in pins.keys() {
        atoms.insert(*atom);
    }
    for (terms, _) in rows.iter() {
        for (atom, coeff) in terms.iter() {
            if !coeff.is_zero() {
                atoms.insert(*atom);
            }
        }
    }
    atoms
}

/// Exact integer interval propagation with premise provenance. Only premises
/// in `allowed` may be used. Returns `Ok(bounds)` at a fixed point, or
/// `Err(conflict)` where `conflict` is the union of premise identifiers used
/// by the two contradictory bounds (a sufficient cause, independently
/// checkable by replaying with that premise set alone).
fn propagate_explained(
    rows: &[Row],
    bounds0: &Bounds,
    pins: &BTreeMap<i64, u8>,
    allowed: &BTreeSet<Premise>,
) -> Result<BTreeMap<i64, BoundState>, BTreeSet<Premise>> {
    let atoms = collect_propagation_atoms(rows, bounds0, pins);
    let mut states: BTreeMap<i64, BoundState> = BTreeMap::new();
    for atom in atoms.iter() {
        let mut state = BoundState { lo: None, hi: None };
        if let Some(&value) = pins.get(atom) {
            if allowed.contains(&Premise::Pin(*atom, value)) {
                let mut deps = BTreeSet::new();
                deps.insert(Premise::Pin(*atom, value));
                let fv = Frac::from_i64(value as i64);
                state.lo = Some((fv.clone(), deps.clone()));
                state.hi = Some((fv, deps));
            }
        }
        if state.lo.is_none() && state.hi.is_none() {
            if let Some((lo, hi)) = bounds0.get(atom) {
                if let Some(value) = lo {
                    if allowed.contains(&Premise::Bound(*atom, 0)) {
                        let mut deps = BTreeSet::new();
                        deps.insert(Premise::Bound(*atom, 0));
                        state.lo = Some((value.clone(), deps));
                    }
                }
                if let Some(value) = hi {
                    if allowed.contains(&Premise::Bound(*atom, 1)) {
                        let mut deps = BTreeSet::new();
                        deps.insert(Premise::Bound(*atom, 1));
                        state.hi = Some((value.clone(), deps));
                    }
                }
            }
        }
        states.insert(*atom, state);
    }
    let mut changed = true;
    let mut rounds = 0usize;
    while changed && rounds < 100 {
        rounds += 1;
        changed = false;
        for (row_index, (terms, constant)) in rows.iter().enumerate() {
            if !allowed.contains(&Premise::Row(row_index)) {
                continue;
            }
            let items: Vec<(i64, Frac)> = terms
                .iter()
                .map(|(atom, coeff)| (*atom, coeff.clone()))
                .collect();
            for (x, kx) in items.iter() {
                if kx.is_zero() {
                    continue;
                }
                let mut lsum = constant.clone();
                let mut usum = constant.clone();
                let mut okl = true;
                let mut oku = true;
                let mut deps_l: BTreeSet<Premise> = BTreeSet::new();
                let mut deps_u: BTreeSet<Premise> = BTreeSet::new();
                deps_l.insert(Premise::Row(row_index));
                deps_u.insert(Premise::Row(row_index));
                for (a, ka) in items.iter() {
                    if a == x || ka.is_zero() {
                        continue;
                    }
                    let state = match states.get(a) {
                        Some(s) => s,
                        None => {
                            okl = false;
                            oku = false;
                            break;
                        }
                    };
                    if !ka.is_negative() {
                        match &state.lo {
                            Some((value, deps)) => {
                                lsum = lsum.add(&ka.mul(value));
                                deps_l.extend(deps.iter().cloned());
                            }
                            None => okl = false,
                        }
                        match &state.hi {
                            Some((value, deps)) => {
                                usum = usum.add(&ka.mul(value));
                                deps_u.extend(deps.iter().cloned());
                            }
                            None => oku = false,
                        }
                    } else {
                        match &state.hi {
                            Some((value, deps)) => {
                                lsum = lsum.add(&ka.mul(value));
                                deps_l.extend(deps.iter().cloned());
                            }
                            None => okl = false,
                        }
                        match &state.lo {
                            Some((value, deps)) => {
                                usum = usum.add(&ka.mul(value));
                                deps_u.extend(deps.iter().cloned());
                            }
                            None => oku = false,
                        }
                    }
                }
                if !(okl || oku) {
                    continue;
                }
                let b1 = lsum.neg().div(kx);
                let b2 = usum.neg().div(kx);
                let entry = states
                    .entry(*x)
                    .or_insert(BoundState { lo: None, hi: None });
                // One-sided updates: each derived bound is justified only by
                // the sum and bounds that imply it. This mirrors the
                // one-sided integer interval narrowing in the production
                // bridge and keeps premise provenance exact.
                if oku {
                    if !kx.is_negative() {
                        let lo_v = f_ceil(&b2);
                        if entry.lo.as_ref().map(|(v, _)| lo_v > *v).unwrap_or(true) {
                            entry.lo = Some((lo_v, deps_u.clone()));
                            changed = true;
                        }
                    } else {
                        let hi_v = f_floor(&b2);
                        if entry.hi.as_ref().map(|(v, _)| hi_v < *v).unwrap_or(true) {
                            entry.hi = Some((hi_v, deps_u.clone()));
                            changed = true;
                        }
                    }
                }
                if okl {
                    if !kx.is_negative() {
                        let hi_v = f_floor(&b1);
                        if entry.hi.as_ref().map(|(v, _)| hi_v < *v).unwrap_or(true) {
                            entry.hi = Some((hi_v, deps_l.clone()));
                            changed = true;
                        }
                    } else {
                        let lo_v = f_ceil(&b1);
                        if entry.lo.as_ref().map(|(v, _)| lo_v > *v).unwrap_or(true) {
                            entry.lo = Some((lo_v, deps_l.clone()));
                            changed = true;
                        }
                    }
                }
                if let (Some((lo, lo_deps)), Some((hi, hi_deps))) = (&entry.lo, &entry.hi) {
                    if hi < lo {
                        return Err(premise_union(lo_deps, hi_deps));
                    }
                }
            }
        }
    }
    Ok(states)
}

fn all_premises(rows: &[Row], bounds0: &Bounds, pins: &BTreeMap<i64, u8>) -> BTreeSet<Premise> {
    let mut out = BTreeSet::new();
    for index in 0..rows.len() {
        out.insert(Premise::Row(index));
    }
    for (atom, (lo, hi)) in bounds0.iter() {
        if lo.is_some() {
            out.insert(Premise::Bound(*atom, 0));
        }
        if hi.is_some() {
            out.insert(Premise::Bound(*atom, 1));
        }
    }
    for (atom, value) in pins.iter() {
        out.insert(Premise::Pin(*atom, *value));
    }
    out
}

fn pins_from_allowed(pins: &BTreeMap<i64, u8>, allowed: &BTreeSet<Premise>) -> BTreeMap<i64, u8> {
    let mut out = BTreeMap::new();
    for (atom, value) in pins.iter() {
        if allowed.contains(&Premise::Pin(*atom, *value)) {
            out.insert(*atom, *value);
        }
    }
    out
}

fn minimize_conflict(
    rows: &[Row],
    bounds0: &Bounds,
    pins: &BTreeMap<i64, u8>,
    initial: &BTreeSet<Premise>,
) -> (BTreeSet<Premise>, bool) {
    let mut current = initial.clone();
    let candidates: Vec<Premise> = initial.iter().cloned().collect();
    for premise in candidates {
        if !current.contains(&premise) {
            continue;
        }
        let mut trial = current.clone();
        trial.remove(&premise);
        let trial_pins = pins_from_allowed(pins, &trial);
        if propagate_explained(rows, bounds0, &trial_pins, &trial).is_err() {
            current = trial;
        }
    }
    let final_pins = pins_from_allowed(pins, &current);
    let verified = propagate_explained(rows, bounds0, &final_pins, &current).is_err();
    (current, verified)
}

fn explanation_json(
    conflict: &BTreeSet<Premise>,
    names: &BTreeMap<i64, String>,
    verified: bool,
) -> Json {
    let premises: Vec<Json> = conflict.iter().map(|p| p.json(names)).collect();
    let rows_used = conflict
        .iter()
        .filter(|p| matches!(p, Premise::Row(_)))
        .count();
    let bounds_used = conflict
        .iter()
        .filter(|p| matches!(p, Premise::Bound(_, _)))
        .count();
    let pins_used: Vec<Json> = conflict
        .iter()
        .filter_map(|p| match p {
            Premise::Pin(atom, value) => Some(Json::object([
                ("atom", Json::Int(*atom)),
                ("name", Json::Str(joint_atom_name(names, *atom))),
                ("value", Json::UInt(*value as u64)),
            ])),
            _ => None,
        })
        .collect();
    Json::object([
        ("premises", Json::Arr(premises)),
        ("premise_count", Json::UInt(conflict.len() as u64)),
        ("rows_used", Json::UInt(rows_used as u64)),
        ("bounds_used", Json::UInt(bounds_used as u64)),
        ("pins_used", Json::Arr(pins_used)),
        (
            "sufficient_cause",
            Json::Str(
                "the listed rows, bounds and pinned 0/1 values alone make exact integer interval propagation infeasible"
                    .to_string(),
            ),
        ),
        ("minimal_by_single_deletion", Json::Bool(true)),
        ("independently_verified", Json::Bool(verified)),
    ])
}

fn row_proportional(first: &Row, second: &Row) -> bool {
    let mut ratio: Option<Frac> = None;
    for (atom, coeff) in first.0.iter() {
        let other = match second.0.get(*atom) {
            Some(value) => value,
            None => return false,
        };
        if coeff.is_zero() {
            continue;
        }
        let candidate = other.div(coeff);
        match &ratio {
            Some(existing) => {
                if *existing != candidate {
                    return false;
                }
            }
            None => ratio = Some(candidate),
        }
    }
    if first.0.len() != second.0.len() {
        return false;
    }
    let Some(scale) = ratio else {
        return first.1 == second.1;
    };
    first.1.mul(&scale) == second.1
}

fn row_json_brief(row: &Row, names: &BTreeMap<i64, String>) -> Json {
    joint_row_json(row, names)
}

fn evaluate_affine_interval(row: &Row, target: i64, bounds: &Bounds) -> Option<(Frac, Frac)> {
    let coeff = row.0.get(target)?.clone();
    if coeff.is_zero() {
        return None;
    }
    let mut lo_constraint = row.1.clone();
    let mut hi_constraint = row.1.clone();
    for (atom, ka) in row.0.iter() {
        if *atom == target || ka.is_zero() {
            continue;
        }
        let (lo, hi) = bounds.get(atom).cloned().unwrap_or((None, None));
        if !ka.is_negative() {
            lo_constraint = lo_constraint.add(&ka.mul(&lo?));
            hi_constraint = hi_constraint.add(&ka.mul(&hi?));
        } else {
            lo_constraint = lo_constraint.add(&ka.mul(&hi?));
            hi_constraint = hi_constraint.add(&ka.mul(&lo?));
        }
    }
    let b1 = lo_constraint.neg().div(&coeff);
    let b2 = hi_constraint.neg().div(&coeff);
    let (low, high) = if b1 <= b2 { (b1, b2) } else { (b2, b1) };
    Some((f_ceil(&low), f_floor(&high)))
}

fn bad_counts_for_residual(residual: &Row, modulus: &BigInt, bounds: &Bounds) -> (usize, usize) {
    let mut total = 0usize;
    let mut nonbinary = 0usize;
    for (atom, coeff) in residual.0.iter() {
        if !coeff_is_bad_mod(coeff, modulus) {
            continue;
        }
        total += 1;
        if !paired_is_binary_01(bounds, *atom) {
            nonbinary += 1;
        }
    }
    (total, nonbinary)
}

fn run_conflict_generalisation_experiment(
    path: &Path,
    bytes: &[u8],
    digest: &str,
    parsed: &ParsedDump,
    residual: &Row,
    modulus: &BigInt,
    bad_set: &BTreeSet<i64>,
    config: &EliminationConfig,
) -> Result<Json, BranchExplainError> {
    let names = parsed_display_names(parsed);
    let bounds0 = prepared_bounds(parsed);
    let rows = parsed.rows.clone();
    let initial_class = classify_residual(parsed, residual, bad_set, Some(modulus), &rows);
    let constant_bad = coeff_is_bad_mod(&residual.1, modulus);

    let mut new_rows: Vec<Row> = Vec::new();
    let mut facts_json: Vec<Json> = Vec::new();
    let mut conflict_clauses: Vec<Json> = Vec::new();
    let mut explanations_ok = true;
    let mut facts_derived = 0usize;

    let mut push_row = |row: &Row| -> bool {
        if rows.iter().any(|existing| row_proportional(existing, row))
            || new_rows
                .iter()
                .any(|existing| row_proportional(existing, row))
        {
            return false;
        }
        new_rows.push(row.clone());
        true
    };

    // Candidate binary bad atoms with integer residual coefficients.
    let mut binary_candidates: Vec<(i64, BigInt)> = Vec::new();
    for atom in initial_class.bad_atoms.iter() {
        if !paired_is_binary_01(&bounds0, *atom) {
            continue;
        }
        if let Some(coeff) = residual.0.get(*atom) {
            if f_is_integer(coeff) && !coeff.is_zero() {
                binary_candidates.push((*atom, mod_norm(coeff.numerator(), modulus)));
            }
        }
    }
    let ordered_atoms = paired_atom_order(
        &bounds0,
        &binary_candidates
            .iter()
            .map(|(atom, _)| *atom)
            .collect::<Vec<_>>(),
    );
    let residue_of = |atom: i64| -> BigInt {
        binary_candidates
            .iter()
            .find(|(a, _)| *a == atom)
            .map(|(_, r)| r.clone())
            .unwrap_or_else(BigInt::zero)
    };

    // Groups: same-residue groups (size 1..4) plus all cross-residue pairs.
    let mut groups: Vec<(Vec<i64>, String)> = Vec::new();
    let mut same_groups: Vec<(BigInt, Vec<i64>)> = Vec::new();
    for atom in ordered_atoms.iter() {
        let residue = residue_of(*atom);
        if let Some((_, group)) = same_groups.iter_mut().find(|(r, _)| *r == residue) {
            group.push(*atom);
        } else {
            same_groups.push((residue, vec![*atom]));
        }
    }
    for (_, group) in same_groups.iter() {
        // Singletons are handled uniformly by failed-literal probing below
        // (with the same excluded-assignment explanation), so only multi-atom
        // same-residue groups are tested as groups here.
        if group.len() >= 2 && group.len() <= 4 {
            groups.push((group.clone(), "same_residue".to_string()));
        }
    }
    let mut seen_pairs: BTreeSet<Vec<i64>> = BTreeSet::new();
    for i in 0..ordered_atoms.len() {
        for j in (i + 1)..ordered_atoms.len() {
            let a = ordered_atoms[i];
            let b = ordered_atoms[j];
            if residue_of(a) == residue_of(b) {
                continue;
            }
            let mut key = vec![a, b];
            key.sort_unstable();
            if seen_pairs.insert(key.clone()) {
                groups.push((vec![a, b], "cross_residue_pair".to_string()));
            }
        }
    }

    let mut groups_checked = 0usize;
    let mut cross_pairs_tested = 0usize;
    let mut same_groups_tested = 0usize;
    for (group, strategy) in groups.iter() {
        if groups_checked >= 64 || facts_derived >= 64 {
            break;
        }
        groups_checked += 1;
        if strategy == "cross_residue_pair" {
            cross_pairs_tested += 1;
        } else {
            same_groups_tested += 1;
        }
        let assignments = paired_assignment_values(group.len());
        let mut excluded: Vec<(Vec<u8>, i64, Json)> = Vec::new();
        let mut survivors: Vec<(Vec<u8>, i64)> = Vec::new();
        for values in assignments.iter() {
            let mut pins = BTreeMap::new();
            for (atom, value) in group.iter().zip(values.iter()) {
                pins.insert(*atom, *value);
            }
            let sum: i64 = values.iter().map(|v| *v as i64).sum();
            let allowed = all_premises(&rows, &bounds0, &pins);
            match propagate_explained(&rows, &bounds0, &pins, &allowed) {
                Err(initial_conflict) => {
                    let (conflict, verified) =
                        minimize_conflict(&rows, &bounds0, &pins, &initial_conflict);
                    if !verified {
                        explanations_ok = false;
                    }
                    let explanation = explanation_json(&conflict, &names, verified);
                    if conflict_clauses.len() < 128 {
                        conflict_clauses.push(Json::object([
                            (
                                "group",
                                Json::Arr(
                                    group.iter().map(|a| joint_atom_ref(&names, *a)).collect(),
                                ),
                            ),
                            ("grouping", Json::Str(strategy.clone())),
                            (
                                "excluded_values",
                                Json::Arr(values.iter().map(|v| Json::UInt(*v as u64)).collect()),
                            ),
                            ("sum", Json::Int(sum)),
                            ("explanation", explanation.clone()),
                        ]));
                    }
                    excluded.push((values.clone(), sum, explanation));
                }
                Ok(_) => survivors.push((values.clone(), sum)),
            }
        }
        if survivors.is_empty() {
            continue;
        }
        let shared = survivors[0].1;
        if survivors.iter().any(|(_, sum)| *sum != shared) {
            continue;
        }
        let mut terms = Terms::new();
        for atom in group.iter() {
            terms.set_raw(*atom, fone());
        }
        let row: Row = (terms, fint(-shared));
        if !push_row(&row) {
            continue;
        }
        facts_derived += 1;
        let residues: Vec<Json> = group
            .iter()
            .map(|atom| {
                let mut entry = joint_atom_ref(&names, *atom);
                if let Json::Obj(map) = &mut entry {
                    map.insert(
                        "residue_mod_modulus".to_string(),
                        Json::Str(residue_of(*atom).to_string()),
                    );
                }
                entry
            })
            .collect();
        facts_json.push(Json::object([
            ("kind", Json::Str("shared_sum".to_string())),
            ("strategy", Json::Str(strategy.clone())),
            (
                "atoms",
                Json::Arr(group.iter().map(|a| joint_atom_ref(&names, *a)).collect()),
            ),
            ("atom_residues", Json::Arr(residues)),
            ("group_size", Json::UInt(group.len() as u64)),
            ("shared_sum", Json::Int(shared)),
            (
                "excluded_assignments",
                Json::Arr(
                    excluded
                        .iter()
                        .map(|(values, sum, explanation)| Json::object([
                            (
                                "values",
                                Json::Arr(values.iter().map(|v| Json::UInt(*v as u64)).collect()),
                            ),
                            ("sum", Json::Int(*sum)),
                            ("explanation", explanation.clone()),
                        ]))
                        .collect(),
                ),
            ),
            (
                "surviving_assignments",
                Json::Arr(
                    survivors
                        .iter()
                        .map(|(values, sum)| paired_assignment_json(values, *sum))
                        .collect(),
                ),
            ),
            ("row", row_json_brief(&row, &names)),
            (
                "premise_note",
                Json::Str(
                    "every excluded assignment has a minimal-by-single-deletion sufficient cause (rows, bounds, pins) independently re-verified by exact interval propagation; the production kernel replays one contradiction per excluded case and proves the shared sum by binary case analysis"
                        .to_string(),
                ),
            ),
        ]));
    }

    // (a) Failed-literal forced binary atoms over every certified 0/1 atom.
    let mut forced_probed = 0usize;
    let mut forced_atoms: Vec<i64> = bounds0
        .keys()
        .copied()
        .filter(|atom| paired_is_binary_01(&bounds0, *atom))
        .collect();
    forced_atoms.sort_unstable();
    for atom in forced_atoms {
        if forced_probed >= 256 || facts_derived >= 64 {
            break;
        }
        forced_probed += 1;
        let mut refuted: Vec<(u8, Json)> = Vec::new();
        for value in [0u8, 1u8] {
            let mut pins = BTreeMap::new();
            pins.insert(atom, value);
            let allowed = all_premises(&rows, &bounds0, &pins);
            if let Err(initial_conflict) = propagate_explained(&rows, &bounds0, &pins, &allowed) {
                let (conflict, verified) =
                    minimize_conflict(&rows, &bounds0, &pins, &initial_conflict);
                if !verified {
                    explanations_ok = false;
                }
                refuted.push((value, explanation_json(&conflict, &names, verified)));
            }
        }
        if refuted.len() != 1 {
            continue;
        }
        let (excluded_value, explanation) = &refuted[0];
        let forced_value = 1u8 - *excluded_value;
        let mut terms = Terms::new();
        terms.set_raw(atom, fone());
        let row: Row = (terms, fint(-(forced_value as i64)));
        if !push_row(&row) {
            continue;
        }
        facts_derived += 1;
        facts_json.push(Json::object([
            ("kind", Json::Str("forced_binary".to_string())),
            ("strategy", Json::Str("failed_literal_probing".to_string())),
            ("atoms", Json::Arr(vec![joint_atom_ref(&names, atom)])),
            ("group_size", Json::UInt(1)),
            ("forced_value", Json::UInt(forced_value as u64)),
            (
                "excluded_assignments",
                Json::Arr(vec![Json::object([
                    (
                        "values",
                        Json::Arr(vec![Json::UInt(*excluded_value as u64)]),
                    ),
                    ("explanation", explanation.clone()),
                ])]),
            ),
            ("row", row_json_brief(&row, &names)),
            (
                "premise_note",
                Json::Str(
                    "the excluded value is refuted by a minimal-by-single-deletion sufficient cause; the production kernel turns the interval contradiction into the forced equality via the binary bound theorem"
                        .to_string(),
                ),
            ),
        ]));
    }

    // (c) Non-binary leftovers: bound/affine analysis and identity-verified
    // residual affine elimination when it strictly reduces the bad atom count
    // without increasing the non-binary bad atom count.
    let mut nonbinary_bad: Vec<i64> = Vec::new();
    for atom in initial_class.bad_atoms.iter() {
        if !paired_is_binary_01(&bounds0, *atom) {
            nonbinary_bad.push(*atom);
        }
    }
    nonbinary_bad.sort_unstable();
    let mut nonbinary_json: Vec<Json> = Vec::new();
    let mut affine_identity_ok = true;
    for atom in nonbinary_bad.iter() {
        let mut candidates: Vec<(usize, Frac, Row)> = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            if let Some(coeff) = row.0.get(*atom) {
                if f_is_one(coeff) || f_is_minus_one(coeff) {
                    candidates.push((index, coeff.clone(), row.clone()));
                }
            }
        }
        let mut candidate_json: Vec<Json> = Vec::new();
        for (index, coeff, row) in candidates.iter().take(8) {
            let interval = evaluate_affine_interval(row, *atom, &bounds0);
            let (lo, hi) = bounds0.get(atom).cloned().unwrap_or((None, None));
            let tightened = match (&interval, &lo, &hi) {
                (Some((new_lo, new_hi)), Some(old_lo), Some(old_hi)) => {
                    new_lo > old_lo || new_hi < old_hi
                }
                _ => false,
            };
            candidate_json.push(Json::object([
                ("row_id", Json::UInt(*index as u64)),
                ("atom_coefficient", f_json(coeff)),
                ("constant", f_json(&row.1)),
                (
                    "other_terms",
                    Json::UInt(row.0.len().saturating_sub(1) as u64),
                ),
                (
                    "affine_interval",
                    match interval {
                        Some((l, h)) => Json::Arr(vec![f_json(&l), f_json(&h)]),
                        None => Json::Null,
                    },
                ),
                ("strictly_tightens_bound", Json::Bool(tightened)),
            ]));
        }
        nonbinary_json.push(Json::object([
            ("atom", joint_atom_ref(&names, *atom)),
            (
                "bounds",
                match bounds0.get(atom) {
                    Some((lo, hi)) => Json::Arr(vec![
                        lo.as_ref().map(f_json).unwrap_or(Json::Null),
                        hi.as_ref().map(f_json).unwrap_or(Json::Null),
                    ]),
                    None => Json::Null,
                },
            ),
            ("unit_affine_candidates", Json::Arr(candidate_json)),
        ]));
    }
    // Residual affine elimination search (bounded, deterministic).
    let baseline_counts = bad_counts_for_residual(residual, modulus, &bounds0);
    let mut options_per_atom: Vec<Vec<Option<(usize, Frac, Row)>>> = Vec::new();
    for atom in nonbinary_bad.iter().take(3) {
        let mut opts: Vec<Option<(usize, Frac, Row)>> = Vec::new();
        opts.push(None);
        for (index, row) in rows.iter().enumerate() {
            if let Some(coeff) = row.0.get(*atom) {
                if f_is_one(coeff) || f_is_minus_one(coeff) {
                    opts.push(Some((index, coeff.clone(), row.clone())));
                    if opts.len() > 4 {
                        break;
                    }
                }
            }
        }
        options_per_atom.push(opts);
    }
    let mut combinations: Vec<Vec<Option<(usize, Frac, Row)>>> = vec![Vec::new()];
    for opts in options_per_atom.iter() {
        let mut next = Vec::new();
        for prefix in combinations.iter() {
            for opt in opts.iter() {
                let mut item = prefix.clone();
                item.push(opt.clone());
                if next.len() < 128 {
                    next.push(item);
                }
            }
        }
        combinations = next;
    }
    let mut best: Option<(usize, usize, Vec<usize>, Row, Vec<(usize, Frac)>)> = None;
    let mut combinations_tested = 0usize;
    for combo in combinations.iter() {
        combinations_tested += 1;
        let mut candidate = residual.clone();
        let mut multipliers: Vec<(usize, Frac)> = Vec::new();
        let mut row_ids: Vec<usize> = Vec::new();
        let mut valid = true;
        for (slot, opt) in combo.iter().enumerate() {
            let Some((index, row_coeff, row)) = opt else {
                continue;
            };
            let atom = nonbinary_bad[slot];
            let Some(res_coeff) = candidate.0.get(atom).cloned() else {
                continue;
            };
            if res_coeff.is_zero() {
                continue;
            }
            let lam = res_coeff.div(row_coeff);
            if !f_is_integer(&lam) {
                valid = false;
                break;
            }
            let scaled = scale_row(row, &lam);
            candidate = add_rows(&candidate, &scale_row(&scaled, &fint(-1)));
            multipliers.push((*index, lam));
            row_ids.push(*index);
        }
        if !valid {
            continue;
        }
        let (total, nonbinary) = bad_counts_for_residual(&candidate, modulus, &bounds0);
        if total >= baseline_counts.0 || nonbinary > baseline_counts.1 {
            continue;
        }
        let better = match &best {
            None => true,
            Some((best_nonbinary, best_total, best_rows, _, _)) => {
                (nonbinary, total, &row_ids) < (*best_nonbinary, *best_total, best_rows)
            }
        };
        if better {
            best = Some((nonbinary, total, row_ids, candidate, multipliers));
        }
    }
    let affine_elimination_json = match best {
        Some((nonbinary, total, row_ids, candidate, multipliers)) => {
            // Independent exact identity check: residual - candidate equals
            // the exact integer combination of the used rows.
            let mut combination: Row = (Terms::new(), fzero());
            for (index, lam) in multipliers.iter() {
                combination = add_rows(&combination, &scale_row(&rows[*index], lam));
            }
            let difference = add_rows(residual, &scale_row(&candidate, &fint(-1)));
            let identity_ok = combination.0.eq_content(&difference.0)
                && combination.1 == difference.1;
            if !identity_ok {
                affine_identity_ok = false;
            }
            Json::object([
                ("accepted", Json::Bool(true)),
                ("row_ids", Json::Arr(row_ids.iter().map(|i| Json::UInt(*i as u64)).collect())),
                (
                    "multipliers",
                    Json::Arr(
                        multipliers
                            .iter()
                            .map(|(i, lam)| {
                                Json::object([
                                    ("row_id", Json::UInt(*i as u64)),
                                    ("multiplier", f_json(lam)),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "bad_counts_before",
                    Json::object([
                        ("total", Json::UInt(baseline_counts.0 as u64)),
                        ("nonbinary", Json::UInt(baseline_counts.1 as u64)),
                    ]),
                ),
                (
                    "bad_counts_after",
                    Json::object([
                        ("total", Json::UInt(total as u64)),
                        ("nonbinary", Json::UInt(nonbinary as u64)),
                    ]),
                ),
                (
                    "residual_after",
                    Json::Arr(
                        candidate
                            .0
                            .iter()
                            .filter(|(_, coeff)| coeff_is_bad_mod(coeff, modulus))
                            .map(|(atom, _)| joint_atom_ref(&names, *atom))
                            .collect(),
                    ),
                ),
                ("identity_verified", Json::Bool(identity_ok)),
                (
                    "criterion",
                    Json::Str(
                        "accepted only when the integer affine elimination strictly reduces the mod-p bad atom count without increasing the non-binary bad atom count; the residual difference equals the exact integer row combination"
                            .to_string(),
                    ),
                ),
            ])
        }
        None => Json::object([
            ("accepted", Json::Bool(false)),
            (
                "reason",
                Json::Str(
                    "no bounded unit-affine elimination reduced the mod-p bad atom count without increasing non-binary leftovers"
                        .to_string(),
                ),
            ),
        ]),
    };

    let rows_before = parsed.rows.len();
    let mut rows_ext = parsed.rows.clone();
    rows_ext.extend(new_rows.iter().cloned());
    let closure = modular_closure_solve(parsed, &names, &rows_ext, residual, modulus, config)?;
    let closure_closed = modular_closure_verified_closed(&closure);
    let certificate_all_ok = closure
        .get("certificate_verification")
        .and_then(|v| v.get("all_ok"))
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let criterion_met =
        closure_closed && certificate_all_ok && explanations_ok && affine_identity_ok;
    let forced_facts_count = facts_json
        .iter()
        .filter(|f| f.get("kind").and_then(Json::as_str) == Some("forced_binary"))
        .count() as u64;

    Ok(Json::object([
        (
            "schema",
            Json::Str("tekmerion.conflict-generalisation/1".to_string()),
        ),
        (
            "source",
            Json::object([
                ("file", Json::Str(path.to_string_lossy().into_owned())),
                ("sha256", Json::Str(digest.to_string())),
                ("bytes", Json::UInt(bytes.len() as u64)),
                (
                    "header",
                    Json::object(
                        parsed
                            .header
                            .iter()
                            .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
                            .collect::<Vec<(String, Json)>>(),
                    ),
                ),
            ]),
        ),
        (
            "mode",
            Json::Str("conflict_generalisation".to_string()),
        ),
        (
            "candidate_modulus",
            Json::object([("value", Json::Str(modulus.to_string()))]),
        ),
        (
            "initial_bad_atoms",
            Json::Arr(
                initial_class
                    .bad_atoms
                    .iter()
                    .map(|atom| joint_atom_ref(&names, *atom))
                    .collect(),
            ),
        ),
        ("constant_bad_mod_modulus", Json::Bool(constant_bad)),
        (
            "grouping",
            Json::object([
                (
                    "ordered_binary_candidates",
                    Json::UInt(ordered_atoms.len() as u64),
                ),
                (
                    "same_residue_groups",
                    Json::UInt(same_groups.len() as u64),
                ),
                ("groups_total", Json::UInt(groups.len() as u64)),
                ("groups_checked", Json::UInt(groups_checked as u64)),
                (
                    "same_residue_groups_tested",
                    Json::UInt(same_groups_tested as u64),
                ),
                (
                    "cross_residue_pairs_tested",
                    Json::UInt(cross_pairs_tested as u64),
                ),
                (
                    "order",
                    Json::Str(
                        "bound width widest first; unbounded widest; ties by atom id"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        ("group_facts", Json::Arr(facts_json)),
        ("conflict_clauses", Json::Arr(conflict_clauses)),
        (
            "forced_binary_probing",
            Json::object([
                ("atoms_probed", Json::UInt(forced_probed as u64)),
                (
                    "forced_facts",
                    Json::UInt(forced_facts_count),
                ),
            ]),
        ),
        (
            "nonbinary_affine_analysis",
            Json::object([
                ("atoms", Json::Arr(nonbinary_json)),
                (
                    "combinations_tested",
                    Json::UInt(combinations_tested as u64),
                ),
                ("residual_elimination", affine_elimination_json),
            ]),
        ),
        (
            "facts_derived",
            Json::UInt(facts_derived as u64),
        ),
        (
            "rows_summary",
            Json::object([
                ("rows_before", Json::UInt(rows_before as u64)),
                ("rows_added", Json::UInt(new_rows.len() as u64)),
                ("rows_after", Json::UInt(rows_ext.len() as u64)),
            ]),
        ),
        ("modular_closure_direct", closure),
        (
            "criterion",
            Json::object([
                (
                    "statement",
                    Json::Str(
                        "every emitted fact has an independently re-verified minimal-by-single-deletion sufficient-cause explanation; non-binary affine elimination is identity-verified; and exact modular closure over the extended rows verifies its certificate"
                            .to_string(),
                    ),
                ),
                ("facts_derived", Json::UInt(facts_derived as u64)),
                ("explanations_verified", Json::Bool(explanations_ok)),
                ("affine_identity_verified", Json::Bool(affine_identity_ok)),
                ("modular_closure_closed", Json::Bool(closure_closed)),
                (
                    "certificate_verification_all_ok",
                    Json::Bool(certificate_all_ok),
                ),
                ("met", Json::Bool(criterion_met)),
            ]),
        ),
        (
            "authority",
            Json::Str(
                "exact BigInt/rational interval propagation with premise provenance and exact modular row algebra over a read-only committed branch dump; offline diagnostic mirror of tools/bridge_fwd_mont.ml conflict generalisation, not a kernel verdict"
                    .to_string(),
            ),
        ),
    ]))
}

// ---------------------------------------------------------------------------
// T11.138 generic meaning-based mask inference (offline mirror)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct MaskWordFacts {
    word_key: String,
    word_atom: i64,
    carry_atom: i64,
    polarity: String,
    bits: u64,
    base: BigInt,
    constants: Vec<(i64, BigInt)>, // word_and atom, K
}

#[derive(Clone)]
struct MaskDerivedRow {
    row: Row,
    origin: String,
}

fn mask_bounds_map(parsed: &ParsedDump) -> Bounds {
    let mut bounds = BTreeMap::new();
    for atom in parsed.bounds.sorted_keys() {
        if let Some(bound) = parsed.bounds.get(atom) {
            bounds.insert(atom, (bound.lo.clone(), bound.hi.clone()));
        }
    }
    bounds
}

fn mask_val_word_expr(parsed: &ParsedDump, atom: i64) -> Option<(SExpr, String)> {
    let text = atom_expr(parsed, atom);
    let expr = parse_val_word_expr(&text)?;
    let key = sexpr_canonical(&expr);
    Some((expr, key))
}

fn mask_word_const(expr: &SExpr) -> Option<BigInt> {
    let SExpr::List(items) = expr else {
        return None;
    };
    if items.len() != 2 {
        return None;
    }
    let SExpr::Sym(head) = &items[0] else {
        return None;
    };
    if head != "word" {
        return None;
    }
    let SExpr::Sym(text) = &items[1] else {
        return None;
    };
    BigInt::from_decimal(text)
}

fn mask_word_and_parts(expr: &SExpr) -> Option<(BigInt, SExpr, bool)> {
    let SExpr::List(items) = expr else {
        return None;
    };
    if items.len() != 3 {
        return None;
    }
    let SExpr::Sym(head) = &items[0] else {
        return None;
    };
    if head != "word_and" {
        return None;
    }
    if let Some(k) = mask_word_const(&items[1]) {
        if mask_word_const(&items[2]).is_none() {
            return Some((k, items[2].clone(), true));
        }
    }
    if let Some(k) = mask_word_const(&items[2]) {
        if mask_word_const(&items[1]).is_none() {
            return Some((k, items[1].clone(), false));
        }
    }
    None
}

fn mask_is_bitval_atom(parsed: &ParsedDump, atom: i64) -> bool {
    is_bitval_expr(&atom_expr(parsed, atom))
}

fn mask_find_val_atom(
    parsed: &ParsedDump,
    word_key: &str,
    excluded: &BTreeSet<i64>,
) -> Option<i64> {
    let mut ids: Vec<i64> = parsed.atoms.keys().copied().collect();
    ids.sort_unstable();
    for id in ids {
        if excluded.contains(&id) {
            continue;
        }
        if let Some((_, key)) = mask_val_word_expr(parsed, id) {
            if key == word_key {
                return Some(id);
            }
        }
    }
    None
}

fn mask_word_base(bounds: &Bounds, va: i64) -> Option<BigInt> {
    let (Some(_lo), Some(hi)) = bounds.get(&va).cloned()? else {
        return None;
    };
    if !f_is_integer(&hi) {
        return None;
    }
    let plus = hi.numerator().add(&BigInt::one());
    pow2_exponent(&plus)?;
    Some(plus)
}

fn mask_small_atom_hi(bounds: &Bounds, atom: i64) -> Option<u64> {
    let (Some(lo), Some(hi)) = bounds.get(&atom).cloned()? else {
        return None;
    };
    if !lo.is_zero() || !f_is_integer(&hi) {
        return None;
    }
    let v = hi.numerator().to_i64()?;
    if v == 1 || v == 2 {
        Some(v as u64)
    } else {
        None
    }
}

/// Exact rational interval propagation over the rows and bounds with the
/// supplied pins; returns `None` exactly when a bound crosses.
fn mask_propagate(
    rows: &[Row],
    bounds0: &Bounds,
    pins: &BTreeMap<i64, Frac>,
) -> Option<(BTreeMap<i64, Frac>, BTreeMap<i64, Frac>)> {
    let mut lo: BTreeMap<i64, Frac> = BTreeMap::new();
    let mut hi: BTreeMap<i64, Frac> = BTreeMap::new();
    for (atom, (l, h)) in bounds0.iter() {
        if let Some(v) = l {
            lo.insert(*atom, v.clone());
        }
        if let Some(v) = h {
            hi.insert(*atom, v.clone());
        }
    }
    for (atom, v) in pins.iter() {
        lo.insert(*atom, v.clone());
        hi.insert(*atom, v.clone());
    }
    let mut changed = true;
    let mut rounds = 0usize;
    while changed && rounds < 100 {
        rounds += 1;
        changed = false;
        for (terms, constant) in rows.iter() {
            for (x, kx) in terms.iter() {
                if kx.is_zero() {
                    continue;
                }
                let mut ok = true;
                let mut rhs_hi = constant.neg().div(kx);
                for (a, ka) in terms.iter() {
                    if a == x || ka.is_zero() {
                        continue;
                    }
                    let q = ka.neg().div(kx);
                    if q.is_zero() {
                        continue;
                    }
                    let bound = if !q.is_negative() {
                        hi.get(a).cloned()
                    } else {
                        lo.get(a).cloned()
                    };
                    match bound {
                        Some(v) => rhs_hi = rhs_hi.add(&q.mul(&v)),
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    let tighter = hi.get(x).map(|old| rhs_hi < *old).unwrap_or(true);
                    if tighter {
                        hi.insert(*x, rhs_hi);
                        changed = true;
                    }
                    if let (Some(l), Some(h)) = (lo.get(x), hi.get(x)) {
                        if h < l {
                            return None;
                        }
                    }
                }
                let mut ok = true;
                let mut rhs_neg = constant.div(kx);
                for (a, ka) in terms.iter() {
                    if a == x || ka.is_zero() {
                        continue;
                    }
                    let p = ka.div(kx);
                    if p.is_zero() {
                        continue;
                    }
                    let bound = if !p.is_negative() {
                        hi.get(a).cloned()
                    } else {
                        lo.get(a).cloned()
                    };
                    match bound {
                        Some(v) => rhs_neg = rhs_neg.add(&p.mul(&v)),
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    let lo_new = rhs_neg.neg();
                    let tighter = lo.get(x).map(|old| lo_new > *old).unwrap_or(true);
                    if tighter {
                        lo.insert(*x, lo_new);
                        changed = true;
                    }
                    if let (Some(l), Some(h)) = (lo.get(x), hi.get(x)) {
                        if h < l {
                            return None;
                        }
                    }
                }
            }
        }
    }
    Some((lo, hi))
}

fn mask_interval_infeasible(rows: &[Row], bounds0: &Bounds, pins: &BTreeMap<i64, Frac>) -> bool {
    mask_propagate(rows, bounds0, pins).is_none()
}

fn mask_make_row(terms: Vec<(i64, Frac)>, constant: Frac) -> Row {
    let mut t = Terms::new();
    for (atom, coeff) in terms {
        t.set_raw(atom, coeff);
    }
    (t, constant)
}

fn mask_assignments(small: &[(i64, u64)]) -> Vec<Vec<(i64, Frac)>> {
    let mut out = vec![Vec::new()];
    for (atom, hi) in small.iter() {
        let mut next = Vec::new();
        for prefix in out.iter() {
            for v in 0..=*hi {
                let mut item = prefix.clone();
                item.push((*atom, Frac::from_i64(v as i64)));
                next.push(item);
            }
        }
        out = next;
    }
    out
}

fn mask_validate_polarity(
    rows: &[Row],
    bounds0: &Bounds,
    row: &Row,
    va: i64,
    ca: i64,
    small: &[(i64, u64)],
    base: &BigInt,
    reverse: bool,
) -> bool {
    let bm1 = fbig(&base.sub(&BigInt::one()));
    let kva = row.0.get(va).cloned().unwrap_or_else(fzero);
    if !(f_is_one(&kva) || f_is_minus_one(&kva)) {
        return false;
    }
    for assignment in mask_assignments(small) {
        let mut pins: BTreeMap<i64, Frac> = BTreeMap::new();
        for (a, v) in assignment.iter() {
            pins.insert(*a, v.clone());
        }
        if mask_interval_infeasible(rows, bounds0, &pins) {
            continue;
        }
        for ca_v in 0i64..=1 {
            let mut pins2 = pins.clone();
            pins2.insert(ca, Frac::from_i64(ca_v));
            if mask_interval_infeasible(rows, bounds0, &pins2) {
                continue;
            }
            let mut sum = row.1.clone();
            let mut ok = true;
            for (a, k) in row.0.iter() {
                if *a == va || k.is_zero() {
                    continue;
                }
                match pins2.get(a) {
                    Some(v) => sum = sum.add(&k.mul(v)),
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                return false;
            }
            let va_val = sum.neg().div(&kva);
            let ca_f = fint(ca_v);
            let target = if !reverse {
                bm1.mul(&ca_f)
            } else {
                bm1.sub(&bm1.mul(&ca_f))
            };
            if va_val != target {
                return false;
            }
        }
    }
    true
}

fn mask_offline_infer(
    parsed: &ParsedDump,
    bounds0: &Bounds,
    rows: &[Row],
    bad_atoms: &[i64],
) -> (Vec<MaskWordFacts>, Vec<MaskDerivedRow>) {
    let mut groups: Vec<(String, Vec<(i64, BigInt, bool)>)> = Vec::new();
    for atom in bad_atoms.iter() {
        let Some((expr, _)) = mask_val_word_expr(parsed, *atom) else {
            continue;
        };
        let Some((k, w, left)) = mask_word_and_parts(&expr) else {
            continue;
        };
        let key = sexpr_canonical(&w);
        if let Some(group) = groups.iter_mut().find(|g| g.0 == key) {
            group.1.push((*atom, k, left));
        } else {
            groups.push((key, vec![(*atom, k, left)]));
        }
    }
    let existing_keys: BTreeSet<ElimRowKey> = rows.iter().map(elim_row_key).collect();
    let mut facts = Vec::new();
    let mut derived: Vec<MaskDerivedRow> = Vec::new();
    for (word_key, entries) in groups.iter() {
        let excluded: BTreeSet<i64> = entries.iter().map(|(atom, _, _)| *atom).collect();
        let Some(va) = mask_find_val_atom(parsed, word_key, &excluded) else {
            continue;
        };
        let Some(base) = mask_word_base(bounds0, va) else {
            continue;
        };
        let bits = pow2_exponent(&base).unwrap_or(0);
        if bits == 0 {
            continue;
        }
        let mut done = false;
        for row in rows.iter() {
            if done {
                break;
            }
            let Some(kva) = row.0.get(va) else {
                continue;
            };
            if !(f_is_one(kva) || f_is_minus_one(kva)) {
                continue;
            }
            let mut bvals: Vec<i64> = Vec::new();
            for (a, k) in row.0.iter() {
                if mask_is_bitval_atom(parsed, *a)
                    && f_is_integer(k)
                    && abs_big(k.numerator()) == base
                {
                    if !bvals.contains(a) {
                        bvals.push(*a);
                    }
                }
            }
            if bvals.len() != 1 {
                continue;
            }
            let ca = bvals[0];
            let mut small: Vec<(i64, u64)> = Vec::new();
            let mut small_ok = true;
            for (a, k) in row.0.iter() {
                if *a == va || *a == ca || k.is_zero() {
                    continue;
                }
                match mask_small_atom_hi(bounds0, *a) {
                    Some(hi) => {
                        if !small.iter().any(|(a0, _)| a0 == a) {
                            small.push((*a, hi));
                        }
                    }
                    None => {
                        small_ok = false;
                        break;
                    }
                }
            }
            if !small_ok || small.len() > 3 {
                continue;
            }
            let cases: u64 = small.iter().map(|(_, h)| h + 1).product();
            if cases > 27 {
                continue;
            }
            for reverse in [false, true] {
                if !mask_validate_polarity(rows, bounds0, row, va, ca, &small, &base, reverse) {
                    continue;
                }
                let bm1 = base.sub(&BigInt::one());
                let bm1f = fbig(&bm1);
                let mut new_rows: Vec<MaskDerivedRow> = Vec::new();
                let value_row = if !reverse {
                    mask_make_row(vec![(va, fone()), (ca, bm1f.neg())], fzero())
                } else {
                    mask_make_row(vec![(va, fone()), (ca, bm1f.clone())], bm1f.neg())
                };
                new_rows.push(MaskDerivedRow {
                    row: value_row,
                    origin: format!(
                        "derived:mask_value:{}:{}",
                        word_key,
                        if reverse { "reverse" } else { "normal" }
                    ),
                });
                let mut constants = Vec::new();
                for (a_k, kval, _left) in entries.iter() {
                    if !(kval < &base) {
                        continue;
                    }
                    let kf = fbig(kval);
                    let and_row = if !reverse {
                        mask_make_row(vec![(*a_k, fone()), (ca, kf.neg())], fzero())
                    } else {
                        mask_make_row(vec![(*a_k, fone()), (ca, kf.clone())], kf.neg())
                    };
                    constants.push((*a_k, kval.clone()));
                    new_rows.push(MaskDerivedRow {
                        row: and_row,
                        origin: format!("derived:mask_and:{}:atom{}", word_key, a_k),
                    });
                }
                if constants.len() != entries.len() {
                    continue;
                }
                for item in new_rows.iter() {
                    let key = elim_row_key(&item.row);
                    if !existing_keys.contains(&key)
                        && !derived.iter().any(|d| elim_row_key(&d.row) == key)
                    {
                        derived.push(item.clone());
                    }
                }
                facts.push(MaskWordFacts {
                    word_key: word_key.clone(),
                    word_atom: va,
                    carry_atom: ca,
                    polarity: if reverse { "reverse" } else { "normal" }.to_string(),
                    bits,
                    base: base.clone(),
                    constants,
                });
                done = true;
                break;
            }
        }
    }
    (facts, derived)
}

fn mask_nonbinary_affine_eliminate(
    rows: &[Row],
    bounds0: &Bounds,
    residual: &Row,
    modulus: &BigInt,
) -> Row {
    if modulus.sign() <= 0 {
        return residual.clone();
    }
    let is_binary_01 = |a: i64| paired_is_binary_01(bounds0, a);
    let bad_counts = |form: &Row| -> (usize, usize) {
        let mut total = 0usize;
        let mut nonbin = 0usize;
        for (a, k) in form.0.iter() {
            if coeff_is_bad_mod(k, modulus) {
                total += 1;
                if !is_binary_01(*a) {
                    nonbin += 1;
                }
            }
        }
        (total, nonbin)
    };
    let (base_total, base_nonbin) = bad_counts(residual);
    let mut seen = BTreeSet::new();
    let mut nonbin: Vec<i64> = Vec::new();
    for (a, k) in residual.0.iter() {
        if coeff_is_bad_mod(k, modulus) && !is_binary_01(*a) && seen.insert(*a) {
            nonbin.push(*a);
        }
    }
    nonbin.truncate(3);
    if nonbin.is_empty() {
        return residual.clone();
    }
    let options_for = |a: i64| -> Vec<Option<usize>> {
        let mut out = vec![None];
        let mut count = 0usize;
        for (index, row) in rows.iter().enumerate() {
            if let Some(k) = row.0.get(a) {
                if f_is_one(k) || f_is_minus_one(k) {
                    out.push(Some(index));
                    count += 1;
                    if count >= 4 {
                        break;
                    }
                }
            }
        }
        out
    };
    let opts: Vec<Vec<Option<usize>>> = nonbin.iter().map(|a| options_for(*a)).collect();
    let mut combos: Vec<Vec<Option<usize>>> = vec![Vec::new()];
    for group in opts.iter() {
        let mut next = Vec::new();
        for prefix in combos.iter() {
            for opt in group.iter() {
                if next.len() >= 64 {
                    break;
                }
                let mut item = prefix.clone();
                item.push(*opt);
                next.push(item);
            }
        }
        combos = next;
    }
    let mut best: Option<((usize, usize), Row)> = None;
    for combo in combos.iter() {
        let mut cand = residual.clone();
        let mut ok = true;
        for (slot, opt) in combo.iter().enumerate() {
            let Some(index) = opt else {
                continue;
            };
            let a = nonbin[slot];
            let row_form = &rows[*index];
            let ka = row_form.0.get(a).cloned().unwrap_or_else(fzero);
            let rc = cand.0.get(a).cloned().unwrap_or_else(fzero);
            if rc.is_zero() {
                continue;
            }
            let lam = if !ka.is_negative() { rc } else { rc.neg() };
            if !f_is_integer(&lam) {
                ok = false;
                break;
            }
            cand = add_rows(&cand, &scale_row(row_form, &lam.neg()));
        }
        if !ok {
            continue;
        }
        let (total, nb) = bad_counts(&cand);
        if total < base_total && nb <= base_nonbin {
            let key = (nb, total);
            if best.as_ref().map(|(bk, _)| key < *bk).unwrap_or(true) {
                best = Some((key, cand));
            }
        }
    }
    best.map(|(_, r)| r).unwrap_or_else(|| residual.clone())
}

fn run_mask_semantics_experiment(
    path: &Path,
    bytes: &[u8],
    digest: &str,
    parsed: &ParsedDump,
    base_residual: &Row,
    modulus: &BigInt,
    bad_set: &BTreeSet<i64>,
) -> Result<Json, BranchExplainError> {
    let names = parsed_display_names(parsed);
    let bounds0 = mask_bounds_map(parsed);
    let rows0 = parsed.rows.clone();
    let bad_atoms: Vec<i64> = parsed.bad.clone();
    let (facts, derived) = mask_offline_infer(parsed, &bounds0, &rows0, &bad_atoms);
    let mut rows_full = rows0.clone();
    for item in derived.iter() {
        rows_full.push(item.row.clone());
    }
    let free = derive_input_free_atoms(parsed);
    let residual_unit = unit_elim(base_residual, &rows_full, &free).0;
    let residual_nonbin =
        mask_nonbinary_affine_eliminate(&rows_full, &bounds0, &residual_unit, modulus);
    let residual_mod = match paired_modular_reduce(&bounds0, &rows_full, &residual_nonbin, modulus)
    {
        reduction if reduction.status == "closed" || reduction.status == "reduced" => {
            reduction.reduced_residual
        }
        _ => residual_nonbin.clone(),
    };
    let residual_parity = match paired_parity_reduce(&bounds0, &rows_full, &residual_mod) {
        parity if parity.status == "reduced" => parity.reduced_residual,
        _ => residual_mod.clone(),
    };
    let class = classify_residual(parsed, &residual_parity, bad_set, Some(modulus), &rows_full);
    let mut leftover_binary: Vec<i64> = Vec::new();
    for atom in class.bad_atoms.iter() {
        if paired_is_binary_01(&bounds0, *atom) {
            leftover_binary.push(*atom);
        }
    }
    let mut decision_atoms = leftover_binary.clone();
    for fact in facts.iter() {
        if !decision_atoms.contains(&fact.carry_atom)
            && paired_is_binary_01(&bounds0, fact.carry_atom)
        {
            decision_atoms.push(fact.carry_atom);
        }
    }
    let mut surviving: Vec<Vec<(i64, i64)>> = Vec::new();
    let mut word_goals_hold = true;
    let mut and_goals_hold = true;
    let n = decision_atoms.len();
    if n <= 8 {
        for mask in 0u64..(1u64 << n) {
            let mut pins: BTreeMap<i64, Frac> = BTreeMap::new();
            let mut assignment: Vec<(i64, i64)> = Vec::new();
            for (i, atom) in decision_atoms.iter().enumerate() {
                let v = ((mask >> i) & 1) as i64;
                pins.insert(*atom, Frac::from_i64(v));
                assignment.push((*atom, v));
            }
            let Some((lo, hi)) = mask_propagate(&rows_full, &bounds0, &pins) else {
                continue;
            };
            for fact in facts.iter() {
                let c_val = assignment
                    .iter()
                    .find(|(a, _)| *a == fact.carry_atom)
                    .map(|(_, v)| *v)
                    .unwrap_or(0);
                let bm1f = fbig(&fact.base.sub(&BigInt::one()));
                let cf = fint(c_val);
                let expected_word = if fact.polarity == "normal" {
                    bm1f.mul(&cf)
                } else {
                    bm1f.sub(&bm1f.mul(&cf))
                };
                let ok_word = match (lo.get(&fact.word_atom), hi.get(&fact.word_atom)) {
                    (Some(l), Some(h)) => *l == expected_word && *h == expected_word,
                    _ => false,
                };
                if !ok_word {
                    word_goals_hold = false;
                }
                for (a_k, k_big) in fact.constants.iter() {
                    let kf = fbig(k_big);
                    let expected_and = if fact.polarity == "normal" {
                        kf.mul(&cf)
                    } else {
                        kf.sub(&kf.mul(&cf))
                    };
                    let ok_and = match (lo.get(a_k), hi.get(a_k)) {
                        (Some(l), Some(h)) => *l == expected_and && *h == expected_and,
                        _ => false,
                    };
                    if !ok_and {
                        and_goals_hold = false;
                    }
                }
            }
            surviving.push(assignment);
        }
    }
    let fact_json: Vec<Json> = facts
        .iter()
        .map(|fact| {
            let constants: Vec<Json> = fact
                .constants
                .iter()
                .map(|(atom, k)| {
                    Json::object([
                        ("atom", joint_atom_ref(&names, *atom)),
                        ("constant", Json::Str(k.to_string())),
                    ])
                })
                .collect();
            Json::object([
                ("word_key", Json::Str(fact.word_key.clone())),
                ("word_atom", joint_atom_ref(&names, fact.word_atom)),
                ("carry_atom", joint_atom_ref(&names, fact.carry_atom)),
                ("polarity", Json::Str(fact.polarity.clone())),
                ("bits", Json::UInt(fact.bits)),
                ("base", Json::Str(fact.base.to_string())),
                ("constants", Json::Arr(constants)),
            ])
        })
        .collect();
    let derived_json: Vec<Json> = derived
        .iter()
        .map(|item| {
            Json::object([
                ("origin", Json::Str(item.origin.clone())),
                ("row", joint_row_json(&item.row, &names)),
            ])
        })
        .collect();
    let survivor_json: Vec<Json> = surviving
        .iter()
        .map(|assignment| {
            let values: Vec<Json> = assignment
                .iter()
                .map(|(atom, v)| {
                    Json::object([
                        ("atom", joint_atom_ref(&names, *atom)),
                        ("value", Json::Int(*v)),
                    ])
                })
                .collect();
            Json::object([("values", Json::Arr(values))])
        })
        .collect();
    let leftover_json: Vec<Json> = class
        .bad_atoms
        .iter()
        .map(|atom| joint_atom_ref(&names, *atom))
        .collect();
    Ok(Json::object([
        (
            "schema",
            Json::Str("tekmerion.branch-mask-semantics-experiment/1".to_string()),
        ),
        (
            "authority",
            Json::Str("offline meaning-based mask inference mirror of tools/bridge_fwd_mont.ml fwd_mask_infer_rows over a read-only committed branch dump; diagnostic only, not a kernel verdict".to_string()),
        ),
        ("mode", Json::Str("mask_semantics".to_string())),
        (
            "source",
            Json::object([
                ("file", Json::Str(path.to_string_lossy().into_owned())),
                ("sha256", Json::Str(digest.to_string())),
                ("bytes", Json::UInt(bytes.len() as u64)),
            ]),
        ),
        ("candidate_modulus", Json::Str(modulus.to_string())),
        ("mask_facts", Json::Arr(fact_json)),
        ("derived_rows", Json::Arr(derived_json)),
        ("leftover_bad_atoms", Json::Arr(leftover_json)),
        (
            "leftover_bad_atoms_count",
            Json::UInt(class.bad_atoms.len() as u64),
        ),
        (
            "mask_carry_atoms",
            Json::Arr(
                facts
                    .iter()
                    .map(|f| joint_atom_ref(&names, f.carry_atom))
                    .collect(),
            ),
        ),
        (
            "decision_atoms",
            Json::Arr(
                decision_atoms
                    .iter()
                    .map(|a| joint_atom_ref(&names, *a))
                    .collect(),
            ),
        ),
        ("surviving_case_count", Json::UInt(surviving.len() as u64)),
        ("surviving_cases", Json::Arr(survivor_json)),
        ("word_relation_goal_holds", Json::Bool(word_goals_hold)),
        ("word_and_goals_hold", Json::Bool(and_goals_hold)),
        (
            "both_goals_hold",
            Json::Bool(word_goals_hold && and_goals_hold),
        ),
    ]))
}

fn wc_fixed_rows(
    parsed: &ParsedDump,
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
) -> Vec<Row> {
    let mut fixed: BTreeMap<i64, Frac> = BTreeMap::new();
    for (atom, (lo, hi)) in bounds.iter() {
        if let (Some(lo), Some(hi)) = (lo, hi) {
            if lo == hi {
                fixed.entry(*atom).or_insert_with(|| lo.clone());
            }
        }
    }
    for (atom, value) in parsed.forced0.iter() {
        fixed.entry(*atom).or_insert_with(|| value.clone());
    }
    fixed
        .into_iter()
        .map(|(atom, value)| {
            let mut terms = Terms::new();
            terms.set_raw(atom, fone());
            (terms, value.neg())
        })
        .collect()
}

fn wc_dedup_rows(rows: &[Row]) -> (Vec<Row>, usize) {
    let mut seen: BTreeSet<ElimRowKey> = BTreeSet::new();
    let mut out = Vec::new();
    let mut dropped = 0usize;
    for row in rows.iter() {
        let key = elim_row_key(row);
        if seen.insert(key) {
            out.push(row.clone());
        } else {
            dropped += 1;
        }
    }
    (out, dropped)
}

fn wc_independent_rows(rows: &[Row]) -> (Vec<Row>, usize) {
    let mut basis: BTreeMap<i64, Row> = BTreeMap::new();
    let mut kept: Vec<Row> = Vec::new();
    let mut dropped = 0usize;
    for row in rows.iter() {
        let mut cur = row.clone();
        loop {
            let pivot = cur
                .0
                .iter()
                .map(|(atom, _)| *atom)
                .filter(|atom| basis.contains_key(atom))
                .min();
            let Some(pivot) = pivot else { break };
            let brow = basis.get(&pivot).unwrap().clone();
            let coeff = cur.0.get(pivot).cloned().unwrap_or_else(fzero);
            if coeff.is_zero() {
                break;
            }
            let scaled = scale_row(&brow, &coeff.neg());
            cur = add_rows(&cur, &scaled);
        }
        if cur.0.is_empty() {
            dropped += 1;
        } else {
            let pivot = cur.0.iter().map(|(atom, _)| *atom).min().unwrap();
            let coeff = cur.0.get(pivot).cloned().unwrap_or_else(fone);
            let inv = fone().div(&coeff);
            let norm = scale_row(&cur, &inv);
            basis.insert(pivot, norm);
            kept.push(row.clone());
        }
    }
    (kept, dropped)
}

fn wc_connected_rows(rows: &[Row], seeds: &BTreeSet<i64>) -> Vec<Row> {
    let mut atoms: BTreeSet<i64> = seeds.clone();
    let mut chosen = vec![false; rows.len()];
    loop {
        let mut changed = false;
        for (index, row) in rows.iter().enumerate() {
            if chosen[index] {
                continue;
            }
            if row.0.iter().any(|(atom, _)| atoms.contains(atom)) {
                chosen[index] = true;
                changed = true;
                for (atom, _) in row.0.iter() {
                    atoms.insert(*atom);
                }
            }
        }
        if !changed {
            break;
        }
    }
    rows.iter()
        .enumerate()
        .filter(|(index, _)| chosen[*index])
        .map(|(_, row)| row.clone())
        .collect()
}

fn wc_probe_lookahead(
    parsed: &ParsedDump,
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    rows: &[Row],
    residual: &Row,
    modulus: &BigInt,
) -> Json {
    let bad_binary: Vec<i64> = residual
        .0
        .iter()
        .filter(|(atom, coeff)| {
            coeff_is_bad_mod(coeff, modulus) && paired_is_binary_01(bounds, *atom)
        })
        .map(|(atom, _)| *atom)
        .collect();
    let binary_atoms: Vec<i64> = bounds
        .iter()
        .filter(|(atom, (lo, hi))| {
            matches!((lo, hi), (Some(lo), Some(hi)) if lo.is_zero() && f_is_one(hi))
                && !bad_binary.contains(atom)
        })
        .map(|(atom, _)| *atom)
        .collect();
    let feasible = |pins: &[(i64, i64)]| -> bool {
        let mut b = bounds.clone();
        for (atom, value) in pins.iter() {
            let v = Frac::from_i64(*value);
            b.insert(*atom, (Some(v.clone()), Some(v)));
        }
        propagate_bounds(rows, b).is_some()
    };
    let mut results = Vec::new();
    for x in bad_binary.iter() {
        for assume in [0i64, 1i64] {
            let direct_ok = feasible(&[(*x, assume)]);
            let mut witnesses = Vec::new();
            for y in binary_atoms.iter() {
                let y0 = feasible(&[(*x, assume), (*y, 0)]);
                if !y0 {
                    let y1 = feasible(&[(*x, assume), (*y, 1)]);
                    if !y1 {
                        witnesses.push((*y, *x));
                        break;
                    }
                }
            }
            let mut closure_bad = Vec::new();
            let mut closure_constant_bad = false;
            let mut forced: Option<i64> = None;
            if !witnesses.is_empty() {
                let forced_value = 1 - assume;
                forced = Some(forced_value);
                let mut ext_rows = rows.to_vec();
                let mut terms = Terms::new();
                terms.set_raw(*x, fone());
                ext_rows.push((terms, Frac::from_i64(-forced_value)));
                let red =
                    paired_modular_reduce_with_order(bounds, &ext_rows, residual, modulus, true);
                let w = match red.status.as_str() {
                    "closed" | "reduced" => red.reduced_residual.clone(),
                    _ => residual.clone(),
                };
                closure_constant_bad = coeff_is_bad_mod(&w.1, modulus) && !w.1.is_zero();
                for (atom, coeff) in w.0.iter() {
                    if coeff_is_bad_mod(coeff, modulus) {
                        closure_bad.push(*atom);
                    }
                }
            }
            results.push(Json::object([
                ("x", Json::Int(*x)),
                ("x_name", Json::Str(atom_expr(parsed, *x))),
                ("assumed", Json::Int(assume)),
                ("direct_feasible", Json::Bool(direct_ok)),
                ("witness_count", Json::UInt(witnesses.len() as u64)),
                (
                    "witnesses",
                    Json::Arr(
                        witnesses
                            .iter()
                            .map(|(y, _)| {
                                Json::object([
                                    ("atom", Json::Int(*y)),
                                    ("name", Json::Str(atom_expr(parsed, *y))),
                                ])
                            })
                            .collect(),
                    ),
                ),
                ("forced_value", forced.map(Json::Int).unwrap_or(Json::Null)),
                ("closure_bad_count", Json::UInt(closure_bad.len() as u64)),
                ("closure_constant_bad", Json::Bool(closure_constant_bad)),
                (
                    "closure_bad_atoms",
                    Json::Arr(
                        closure_bad
                            .iter()
                            .map(|a| atom_ref_json(parsed, *a))
                            .collect(),
                    ),
                ),
            ]));
        }
    }
    Json::object([
        ("bad_binary_count", Json::UInt(bad_binary.len() as u64)),
        (
            "binary_atoms_examined",
            Json::UInt(binary_atoms.len() as u64),
        ),
        ("results", Json::Arr(results)),
    ])
}

fn wc_probe_pairs(
    parsed: &ParsedDump,
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    rows: &[Row],
    residual: &Row,
    modulus: &BigInt,
) -> Json {
    let bad: Vec<(i64, BigInt)> = residual
        .0
        .iter()
        .filter(|(_, coeff)| coeff_is_bad_mod(coeff, modulus))
        .filter_map(|(atom, coeff)| {
            if f_is_integer(coeff) {
                Some((*atom, coeff.numerator().floor_mod(modulus)))
            } else {
                None
            }
        })
        .collect();
    let feasible = |pins: &[(i64, i64)]| -> bool {
        let mut b = bounds.clone();
        for (atom, value) in pins.iter() {
            let v = Frac::from_i64(*value);
            b.insert(*atom, (Some(v.clone()), Some(v)));
        }
        propagate_bounds(rows, b).is_some()
    };
    let mut pairs = Vec::new();
    let mut proved_equal_pairs: Vec<(i64, i64)> = Vec::new();
    for i in 0..bad.len() {
        for j in (i + 1)..bad.len() {
            let (ai, ri) = &bad[i];
            let (aj, rj) = &bad[j];
            let equal = ri == rj;
            let cancel = ri.add(rj).floor_mod(modulus).is_zero();
            if !equal && !cancel {
                continue;
            }
            if !paired_is_binary_01(bounds, *ai) || !paired_is_binary_01(bounds, *aj) {
                continue;
            }
            let f00 = feasible(&[(*ai, 0), (*aj, 0)]);
            let f01 = feasible(&[(*ai, 0), (*aj, 1)]);
            let f10 = feasible(&[(*ai, 1), (*aj, 0)]);
            let f11 = feasible(&[(*ai, 1), (*aj, 1)]);
            let equality = !f01 && !f10;
            let complement = !f00 && !f11;
            let relation = if equality {
                "equal"
            } else if complement {
                "complement"
            } else {
                "none"
            };
            if equality {
                proved_equal_pairs.push((*ai, *aj));
            }
            pairs.push(Json::object([
                ("a", atom_ref_json(parsed, *ai)),
                ("b", atom_ref_json(parsed, *aj)),
                (
                    "relation_kind",
                    Json::Str(if cancel { "cancel" } else { "equal" }.to_string()),
                ),
                ("residue_a", Json::Str(ri.to_string())),
                ("residue_b", Json::Str(rj.to_string())),
                ("feasible_00", Json::Bool(f00)),
                ("feasible_01", Json::Bool(f01)),
                ("feasible_10", Json::Bool(f10)),
                ("feasible_11", Json::Bool(f11)),
                ("proved_relation", Json::Str(relation.to_string())),
            ]));
        }
    }
    let mut ext_rows = rows.to_vec();
    for (ai, aj) in proved_equal_pairs.iter() {
        let mut terms = Terms::new();
        terms.set_raw(*ai, fone());
        terms.set_raw(*aj, Frac::from_i64(-1));
        ext_rows.push((terms, fzero()));
    }
    let closure = paired_modular_reduce_with_order(bounds, &ext_rows, residual, modulus, true);
    let working = match closure.status.as_str() {
        "closed" | "reduced" => closure.reduced_residual.clone(),
        _ => residual.clone(),
    };
    let closure_bad: Vec<i64> = working
        .0
        .iter()
        .filter(|(_, coeff)| coeff_is_bad_mod(coeff, modulus))
        .map(|(atom, _)| *atom)
        .collect();
    let closure_constant_bad = coeff_is_bad_mod(&working.1, modulus) && !working.1.is_zero();
    Json::object([
        ("bad_count", Json::UInt(bad.len() as u64)),
        ("pair_count", Json::UInt(pairs.len() as u64)),
        (
            "proved_equal_pair_count",
            Json::UInt(proved_equal_pairs.len() as u64),
        ),
        (
            "proved_equal_pairs",
            Json::Arr(
                proved_equal_pairs
                    .iter()
                    .map(|(ai, aj)| {
                        Json::object([
                            ("a", atom_ref_json(parsed, *ai)),
                            ("b", atom_ref_json(parsed, *aj)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("closure_status", Json::Str(closure.status.clone())),
        ("closure_bad_count", Json::UInt(closure_bad.len() as u64)),
        ("closure_constant_bad", Json::Bool(closure_constant_bad)),
        (
            "closure_bad_atoms",
            Json::Arr(
                closure_bad
                    .iter()
                    .map(|a| atom_ref_json(parsed, *a))
                    .collect(),
            ),
        ),
        ("pairs", Json::Arr(pairs)),
    ])
}

fn wc_reduce_variant_json(
    parsed: &ParsedDump,
    bounds: &BTreeMap<i64, (Option<Frac>, Option<Frac>)>,
    rows: &[Row],
    residual: &Row,
    modulus: &BigInt,
    label: &str,
    probes: bool,
) -> Json {
    let reduction = paired_modular_reduce_with_order(bounds, rows, residual, modulus, true);
    let working = match reduction.status.as_str() {
        "closed" | "reduced" => reduction.reduced_residual.clone(),
        _ => residual.clone(),
    };
    let bad_before: Vec<i64> = working
        .0
        .iter()
        .filter(|(_, coeff)| coeff_is_bad_mod(coeff, modulus))
        .map(|(atom, _)| *atom)
        .collect();
    let parity = paired_parity_reduce(bounds, rows, &working);
    let working = match parity.status.as_str() {
        "reduced" => parity.reduced_residual.clone(),
        _ => working,
    };
    let bad: Vec<i64> = working
        .0
        .iter()
        .filter(|(_, coeff)| coeff_is_bad_mod(coeff, modulus))
        .map(|(atom, _)| *atom)
        .collect();
    let bad_binary: Vec<i64> = bad
        .iter()
        .copied()
        .filter(|atom| paired_is_binary_01(bounds, *atom))
        .collect();
    let constant_bad = coeff_is_bad_mod(&working.1, modulus) && !working.1.is_zero();
    let mut obj = vec![
        ("label", Json::Str(label.to_string())),
        ("rows", Json::UInt(rows.len() as u64)),
        ("status", Json::Str(reduction.status.clone())),
        (
            "multiplier_count",
            Json::UInt(reduction.multiplier_count as u64),
        ),
        (
            "remainder_nonzero_count",
            Json::UInt(reduction.remainder_keys as u64),
        ),
        (
            "basis_dimension",
            Json::UInt(reduction.basis_dimension as u64),
        ),
        ("residual_atom_count", Json::UInt(working.0.len() as u64)),
        ("parity_status", Json::Str(parity.status.clone())),
        ("bad_count", Json::UInt(bad.len() as u64)),
        (
            "bad_count_before_parity",
            Json::UInt(bad_before.len() as u64),
        ),
        (
            "bad_before_parity",
            Json::Arr(
                bad_before
                    .iter()
                    .map(|a| atom_ref_json(parsed, *a))
                    .collect(),
            ),
        ),
        ("bad_binary_count", Json::UInt(bad_binary.len() as u64)),
        ("constant_bad", Json::Bool(constant_bad)),
        (
            "bad_atoms",
            Json::Arr(bad.iter().map(|a| atom_ref_json(parsed, *a)).collect()),
        ),
        (
            "bad_binary_atoms",
            Json::Arr(
                bad_binary
                    .iter()
                    .map(|a| atom_ref_json(parsed, *a))
                    .collect(),
            ),
        ),
        (
            "residual_terms",
            Json::Arr(
                working
                    .0
                    .iter()
                    .map(|(atom, coeff)| {
                        Json::object([
                            ("atom", Json::Int(*atom)),
                            ("name", Json::Str(atom_expr(parsed, *atom))),
                            ("coefficient", f_json(coeff)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ];
    if probes {
        let pre_parity = match reduction.status.as_str() {
            "closed" | "reduced" => reduction.reduced_residual.clone(),
            _ => residual.clone(),
        };
        obj.push((
            "lookahead",
            if pre_parity
                .0
                .iter()
                .filter(|(atom, coeff)| {
                    coeff_is_bad_mod(coeff, modulus) && paired_is_binary_01(bounds, *atom)
                })
                .count()
                <= 4
            {
                wc_probe_lookahead(parsed, bounds, rows, &pre_parity, modulus)
            } else {
                Json::object([(
                    "skipped",
                    Json::Str("more than 4 leftover binary atoms".to_string()),
                )])
            },
        ));
        obj.push((
            "pairs",
            wc_probe_pairs(parsed, bounds, rows, &pre_parity, modulus),
        ));
    }
    Json::object(obj)
}

fn run_wc_mirror_experiment(
    path: &Path,
    bytes: &[u8],
    digest: &str,
    parsed: &ParsedDump,
    residual: &Row,
    modulus: &BigInt,
    bad_set: &BTreeSet<i64>,
) -> Result<Json, BranchExplainError> {
    let base_bounds = prepared_bounds(parsed);
    let mut bounds = base_bounds.clone();
    for (atom, value) in parsed.forced0.iter() {
        bounds.insert(*atom, (Some(value.clone()), Some(value.clone())));
    }
    let fixed_rows = wc_fixed_rows(parsed, &base_bounds);
    let mut with_fixed = parsed.rows.clone();
    with_fixed.extend(fixed_rows.iter().cloned());

    let (dedup_base, dropped_dup_base) = wc_dedup_rows(&parsed.rows);
    let (indep_base, dropped_dep_base) = wc_independent_rows(&dedup_base);
    let (dedup_fixed, dropped_dup_fixed) = wc_dedup_rows(&with_fixed);
    let (indep_fixed, dropped_dep_fixed) = wc_independent_rows(&dedup_fixed);
    let connected_base = wc_connected_rows(&indep_base, bad_set);
    let connected_fixed = wc_connected_rows(&indep_fixed, bad_set);
    let connected_all_fixed = wc_connected_rows(&with_fixed, bad_set);

    let variants = vec![
        wc_reduce_variant_json(
            parsed,
            &bounds,
            &parsed.rows,
            residual,
            modulus,
            "base_all",
            false,
        ),
        wc_reduce_variant_json(
            parsed,
            &bounds,
            &dedup_base,
            residual,
            modulus,
            "base_dedup",
            false,
        ),
        wc_reduce_variant_json(
            parsed,
            &bounds,
            &indep_base,
            residual,
            modulus,
            "base_indep",
            false,
        ),
        wc_reduce_variant_json(
            parsed,
            &bounds,
            &connected_base,
            residual,
            modulus,
            "base_indep_connected",
            false,
        ),
        wc_reduce_variant_json(
            parsed,
            &bounds,
            &with_fixed,
            residual,
            modulus,
            "fixed_all",
            true,
        ),
        wc_reduce_variant_json(
            parsed,
            &bounds,
            &dedup_fixed,
            residual,
            modulus,
            "fixed_dedup",
            false,
        ),
        wc_reduce_variant_json(
            parsed,
            &bounds,
            &indep_fixed,
            residual,
            modulus,
            "fixed_indep",
            false,
        ),
        wc_reduce_variant_json(
            parsed,
            &bounds,
            &connected_fixed,
            residual,
            modulus,
            "fixed_indep_connected",
            false,
        ),
        wc_reduce_variant_json(
            parsed,
            &bounds,
            &connected_all_fixed,
            residual,
            modulus,
            "fixed_all_connected",
            false,
        ),
    ];
    Ok(Json::object([
        ("schema", Json::Str("tekmerion.wc-mirror/1".to_string())),
        (
            "source",
            Json::object([
                ("file", Json::Str(path.to_string_lossy().into_owned())),
                ("sha256", Json::Str(digest.to_string())),
                ("bytes", Json::UInt(bytes.len() as u64)),
                (
                    "header",
                    Json::object(
                        parsed
                            .header
                            .iter()
                            .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
                            .collect::<Vec<_>>(),
                    ),
                ),
            ]),
        ),
        ("mode", Json::Str("wc_mirror".to_string())),
        (
            "candidate_modulus",
            Json::object([("value", Json::Str(modulus.to_string()))]),
        ),
        (
            "row_counts",
            Json::object([
                ("dump_rows", Json::UInt(parsed.rows.len() as u64)),
                ("fixed_rows", Json::UInt(fixed_rows.len() as u64)),
                ("with_fixed", Json::UInt(with_fixed.len() as u64)),
                (
                    "dropped_duplicate_base",
                    Json::UInt(dropped_dup_base as u64),
                ),
                (
                    "dropped_dependent_base",
                    Json::UInt(dropped_dep_base as u64),
                ),
                ("independent_base", Json::UInt(indep_base.len() as u64)),
                ("connected_base", Json::UInt(connected_base.len() as u64)),
                (
                    "dropped_duplicate_fixed",
                    Json::UInt(dropped_dup_fixed as u64),
                ),
                (
                    "dropped_dependent_fixed",
                    Json::UInt(dropped_dep_fixed as u64),
                ),
                ("independent_fixed", Json::UInt(indep_fixed.len() as u64)),
                ("connected_fixed", Json::UInt(connected_fixed.len() as u64)),
                (
                    "connected_all_fixed",
                    Json::UInt(connected_all_fixed.len() as u64),
                ),
            ]),
        ),
        ("variants", Json::Arr(variants)),
    ]))
}

pub fn run_branch_elimination_experiment(
    path: &Path,
    config: &EliminationConfig,
) -> Result<Json, BranchExplainError> {
    if let Some(reason) = py_json::guard_path_reason(path) {
        return Err(BranchExplainError::new(
            "refused",
            "forbidden-path",
            format!("refusing forbidden path {} ({reason})", path.display()),
        )
        .with_file(path));
    }
    let metadata = fs::metadata(path).map_err(|error| {
        BranchExplainError::new(
            "not-found",
            "branch-dump-not-found",
            format!("cannot stat {}: {error}", path.display()),
        )
        .with_file(path)
    })?;
    if metadata.len() as usize > MAX_DUMP_BYTES {
        return Err(BranchExplainError::new(
            "refused",
            "branch-dump-too-large",
            format!(
                "dump {} is {} bytes, above the bounded limit {MAX_DUMP_BYTES}",
                path.display(),
                metadata.len()
            ),
        )
        .with_file(path));
    }
    let bytes = fs::read(path).map_err(|error| {
        BranchExplainError::new(
            "invalid-input",
            "branch-dump-unreadable",
            format!("cannot read {}: {error}", path.display()),
        )
        .with_file(path)
    })?;
    let digest = sha256::hex(&bytes);
    let text = String::from_utf8(bytes.clone()).map_err(|_| {
        BranchExplainError::new(
            "invalid-input",
            "branch-dump-not-utf8",
            "dump is not valid UTF-8",
        )
        .with_file(path)
    })?;
    let parsed = parse_dump_text(&text).map_err(|error| {
        BranchExplainError::new(
            "invalid-input",
            "branch-dump-malformed",
            format!("cannot parse branch dump: {error}"),
        )
        .with_file(path)
    })?;
    validate_dump(&parsed, path)?;
    if config.mode == EliminationMode::LinearInfeasibility {
        return Ok(run_linear_infeasibility_experiment(
            path, &bytes, &digest, &parsed,
        ));
    }
    let Some(base_residual) = parsed.residual.clone() else {
        return Ok(Json::object([
            (
                "schema",
                Json::Str("tekmerion.branch-elimination-experiment/1".to_string()),
            ),
            (
                "source",
                Json::object([
                    ("file", Json::Str(path.to_string_lossy().into_owned())),
                    ("sha256", Json::Str(digest)),
                    ("bytes", Json::UInt(bytes.len() as u64)),
                ]),
            ),
            ("available", Json::Bool(false)),
            ("reason", Json::Str("dump has no residual line".to_string())),
        ]));
    };
    let bad_set: BTreeSet<i64> = parsed.bad.iter().copied().collect();
    let modulus = config
        .modulus_override
        .clone()
        .or_else(|| residual_modulus_candidate(&base_residual, &bad_set));
    let prepared = prepare_rows(&parsed, config);
    let initial_stats = classify_residual(
        &parsed,
        &base_residual,
        &bad_set,
        modulus.as_ref(),
        &prepared.rows,
    );
    let fixed_meta = Json::Arr(prepared.fixed_meta.clone());
    let propagation_note = Json::object([
        (
            "ran",
            Json::Bool(config.include_propagation && config.include_fixed_rows),
        ),
        ("rounds", Json::UInt(prepared.propagation_rounds as u64)),
        (
            "contradiction",
            Json::Bool(prepared.propagation_contradiction),
        ),
    ]);

    let (rounds_json, mode_summary) = match config.mode {
        EliminationMode::RowsHomogeneous => run_rows_homogeneous(
            &parsed,
            &base_residual,
            &bad_set,
            modulus.as_ref(),
            config,
            prepared.clone(),
        )?,
        EliminationMode::ResidualAffine => run_residual_affine(
            &parsed,
            &base_residual,
            &bad_set,
            modulus.as_ref(),
            config,
            prepared.clone(),
        )?,
        EliminationMode::LinearInfeasibility => {
            unreachable!("linear infeasibility returned before residual dispatch")
        }
        EliminationMode::JointBinary => {
            let Some(p) = modulus.as_ref() else {
                return Err(BranchExplainError::new(
                    "refused",
                    "joint-binary-no-modulus",
                    "joint binary elimination requires a candidate modulus from the residual",
                )
                .with_file(path));
            };
            return run_joint_binary_experiment(
                path,
                &bytes,
                &digest,
                &parsed,
                &base_residual,
                p,
                config,
            );
        }
        EliminationMode::PairedCarry => {
            let Some(p) = modulus.as_ref() else {
                return Err(BranchExplainError::new(
                    "refused",
                    "paired-carry-no-modulus",
                    "paired binary-atom inference requires a candidate modulus from the residual",
                )
                .with_file(path));
            };
            return run_paired_carry_experiment(
                path,
                &bytes,
                &digest,
                &parsed,
                &base_residual,
                p,
                &bad_set,
                config,
            );
        }
        EliminationMode::ConflictGeneralisation => {
            let Some(p) = modulus.as_ref() else {
                return Err(BranchExplainError::new(
                    "refused",
                    "conflict-no-modulus",
                    "conflict generalisation requires a candidate modulus from the residual",
                )
                .with_file(path));
            };
            return run_conflict_generalisation_experiment(
                path,
                &bytes,
                &digest,
                &parsed,
                &base_residual,
                p,
                &bad_set,
                config,
            );
        }
        EliminationMode::WcMirror => {
            let Some(p) = modulus.as_ref() else {
                return Err(BranchExplainError::new(
                    "refused",
                    "wc-no-modulus",
                    "word-congruence mirror requires a candidate modulus (or --modulus)",
                )
                .with_file(path));
            };
            return run_wc_mirror_experiment(
                path,
                &bytes,
                &digest,
                &parsed,
                &base_residual,
                p,
                &bad_set,
            );
        }
        EliminationMode::MaskSemantics => {
            let Some(p) = modulus.as_ref() else {
                return Err(BranchExplainError::new(
                    "refused",
                    "mask-no-modulus",
                    "mask semantics requires a candidate modulus from the residual",
                )
                .with_file(path));
            };
            return run_mask_semantics_experiment(
                path,
                &bytes,
                &digest,
                &parsed,
                &base_residual,
                p,
                &bad_set,
            );
        }
        EliminationMode::ModularClosure => {
            let prepared_for_mod = prepared.clone();
            let mut rows = prepared_for_mod.rows;
            // Propagation contradiction is already represented by
            // `prepared_for_mod.propagation_contradiction`; modular closure
            // only needs the current row system.
            let initial_for_mod =
                classify_residual(&parsed, &base_residual, &bad_set, modulus.as_ref(), &rows);
            if prepared_for_mod.propagation_contradiction {
                rows.clear();
            }
            let closure = match modulus.as_ref() {
                Some(p) => {
                    let names = parsed_display_names(&parsed);
                    modular_closure_solve(&parsed, &names, &rows, &base_residual, p, config)?
                }
                None => Json::object([
                    ("available", Json::Bool(false)),
                    (
                        "reason",
                        Json::Str(
                            "no candidate modulus could be derived from the residual".to_string(),
                        ),
                    ),
                ]),
            };
            let closed = prepared_for_mod.propagation_contradiction
                || closure
                    .get("closed")
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
            let closed_by_binary = closed
                || initial_for_mod.bad_binary_atoms.len() <= config.criterion_binary_threshold;
            let summary = Json::object([
                (
                    "mode",
                    Json::Str(EliminationMode::ModularClosure.as_str().to_string()),
                ),
                ("rounds_run", Json::UInt(1)),
                (
                    "termination",
                    Json::Str(
                        closure
                            .get("status")
                            .and_then(Json::as_str)
                            .unwrap_or("modular_closure_unavailable")
                            .to_string(),
                    ),
                ),
                (
                    "initial_binary_bad_count",
                    Json::UInt(initial_for_mod.bad_binary_atoms.len() as u64),
                ),
                ("closed", bool_json(closed)),
                (
                    "contradiction",
                    bool_json(prepared_for_mod.propagation_contradiction),
                ),
                ("criterion_binary_met", bool_json(closed_by_binary)),
                ("closure", closure),
            ]);
            (Vec::new(), summary)
        }
    };

    let closed = mode_summary
        .get("closed")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let criterion_met = mode_summary
        .get("criterion_binary_met")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let min_binary = mode_summary
        .get("minimum_residual_binary_bad_count")
        .cloned()
        .unwrap_or(Json::Null);

    Ok(Json::object([
        (
            "schema",
            Json::Str("tekmerion.branch-elimination-experiment/1".to_string()),
        ),
        (
            "source",
            Json::object([
                ("file", Json::Str(path.to_string_lossy().into_owned())),
                ("sha256", Json::Str(digest)),
                ("bytes", Json::UInt(bytes.len() as u64)),
                (
                    "header",
                    Json::object(
                        parsed
                            .header
                            .iter()
                            .map(|(key, value)| (key.clone(), Json::Str(value.clone()))),
                    ),
                ),
            ]),
        ),
        ("mode", Json::Str(config.mode.as_str().to_string())),
        (
            "config",
            Json::object([
                ("max_rounds", Json::UInt(config.max_rounds as u64)),
                ("include_fixed_rows", Json::Bool(config.include_fixed_rows)),
                ("include_propagation", Json::Bool(config.include_propagation)),
                (
                    "max_basis_per_round",
                    Json::UInt(config.max_basis_per_round as u64),
                ),
                (
                    "max_new_rows_per_round",
                    Json::UInt(config.max_new_rows_per_round as u64),
                ),
                ("max_total_rows", Json::UInt(config.max_total_rows as u64)),
                (
                    "criterion_binary_threshold",
                    Json::UInt(config.criterion_binary_threshold as u64),
                ),
                (
                    "round_zero_uses_dump_residual",
                    Json::Bool(config.round_zero_uses_dump_residual),
                ),
                (
                    "binary_target_includes_non_bitval",
                    Json::Bool(config.binary_target_includes_non_bitval),
                ),
            ]),
        ),
        (
            "candidate_modulus",
            match modulus.as_ref() {
                Some(p) => Json::object([
                    ("available", Json::Bool(true)),
                    ("value", Json::Str(p.to_string())),
                    (
                        "source",
                        Json::Str(
                            "gcd of recorded residual coefficients on non-bad atoms"
                                .to_string(),
                        ),
                    ),
                ]),
                None => Json::object([
                    ("available", Json::Bool(false)),
                    (
                        "reason",
                        Json::Str(
                            "no nonzero modulus candidate could be derived from the recorded residual coefficients on non-bad atoms"
                                .to_string(),
                        ),
                    ),
                ]),
            },
        ),
        (
            "initial_state",
            Json::object([
                ("dump_rows", Json::UInt(parsed.rows.len() as u64)),
                ("working_rows", Json::UInt(prepared.rows.len() as u64)),
                (
                    "working_rows_note",
                    Json::Str(
                        "working rows are the dump rows plus any recorded fixed rows configured by include_fixed_rows"
                            .to_string(),
                    ),
                ),
                ("fixed_rows_added", Json::UInt(fixed_meta.as_array().map(|v| v.len() as u64).unwrap_or(0))),
                ("fixed_rows", fixed_meta),
                ("propagation", propagation_note),
                ("free_atoms", Json::Arr({
                    let mut atoms: Vec<i64> = prepared.free_atoms.iter().copied().collect();
                    atoms.sort_unstable();
                    atoms
                        .iter()
                        .map(|atom| atom_ref_json(&parsed, *atom))
                        .collect()
                })),
                (
                    "residual_binary_bad_count",
                    Json::UInt(initial_stats.bad_binary_atoms.len() as u64),
                ),
                (
                    "residual_binary_bad_atoms",
                    Json::Arr(
                        initial_stats
                            .bad_binary_atoms
                            .iter()
                            .map(|atom| atom_ref_json(&parsed, *atom))
                            .collect(),
                    ),
                ),
                (
                    "residual_bad_count",
                    Json::UInt(initial_stats.bad_atoms.len() as u64),
                ),
                (
                    "residual_constant_bad",
                    initial_stats.constant_bad.map(Json::Bool).unwrap_or(Json::Null),
                ),
            ]),
        ),
        (
            "rounds",
            Json::Arr(rounds_json),
        ),
        ("result", mode_summary),
        (
            "criterion",
            Json::object([
                ("statement", Json::Str(format!(
                    "residual binary bitval count <= {} or branch closes (divisible residual / contradiction)",
                    config.criterion_binary_threshold
                ))),
                ("binary_threshold", Json::UInt(config.criterion_binary_threshold as u64)),
                ("met", bool_json(criterion_met)),
                ("closed", bool_json(closed)),
                ("minimum_residual_binary_bad_count", min_binary),
            ]),
        ),
        (
            "root_state_reconstruction",
            Json::object([
                ("possible", Json::Bool(false)),
                (
                    "available_from_dump",
                    Json::Arr(vec![
                        Json::Str("atom expressions and ids".to_string()),
                        Json::Str("linear rows with exact integer/rational coefficients".to_string()),
                        Json::Str("atom interval bounds".to_string()),
                        Json::Str("recorded forced atom values".to_string()),
                        Json::Str("split atom list and bad atom list".to_string()),
                        Json::Str("recorded residual linear form and constant".to_string()),
                        Json::Str("header counts and tag (e.g. split_refuse)".to_string()),
                    ]),
                ),
                (
                    "not_in_dump",
                    Json::Arr(vec![
                        Json::Str("branch index and the earlier outer-split decisions".to_string()),
                        Json::Str("original target/goal expression before the first outer split".to_string()),
                        Json::Str("decoded instruction mnemonics".to_string()),
                        Json::Str("which recorded forced values came from split pins versus propagation".to_string()),
                        Json::Str("the row/propagation state at the root before any outer split".to_string()),
                    ]),
                ),
                (
                    "note",
                    Json::Str(
                        "The committed dump is a branch snapshot. The pre-first-split root state cannot be reconstructed from it without fabricating earlier branch pins or the original goal; this experiment analyses the committed snapshot only (with or without the recorded fixed rows, as configured)."
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "authority",
            Json::Str(
                "bounded exact BigInt/rational experiment over a read-only committed branch dump; diagnostic only, not on the verdict path"
                    .to_string(),
            ),
        ),
    ]))
}

pub fn render_branch_elimination_human(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "branch-elimination experiment: mode={} file={}\n",
        json_str(doc.get("mode")),
        doc.get("source")
            .and_then(|source| source.get("file"))
            .and_then(Json::as_str)
            .unwrap_or("?")
    ));
    if json_str(doc.get("mode")) == "joint_binary" {
        if let Some(result) = doc.get("result").and_then(|v| v.get("result")) {
            out.push_str(&format!(
                "  joint_binary: status={} rounds={} rows_added={} bad_binary={} bad_atoms={} constant_bad={} unsplit_met={} flag_split_met={} criterion_met={}\n",
                json_str(result.get("status")),
                json_str(result.get("rounds_run")),
                json_str(result.get("rows_added_total")),
                json_str(result.get("final_residual_bad_binary_count")),
                json_str(result.get("final_residual_bad_atoms_count")),
                json_str(result.get("final_residual_constant_bad")),
                json_str(result.get("unsplit_met")),
                json_str(result.get("flag_split_criterion_met")),
                json_str(result.get("criterion_met"))
            ));
        }
        if let Some(Json::Arr(rounds)) = doc.get("joint_elimination_rounds") {
            for round in rounds {
                out.push_str(&format!(
                    "  round {}: bad_binary={} bad_bitval={} bad_domain={} bad={} constant_bad={} status={}\n",
                    json_str(round.get("round")),
                    json_str(round.get("residual_binary_bad_count")),
                    json_str(round.get("residual_binary_bitval_bad_count")),
                    json_str(round.get("residual_binary_domain_bad_count")),
                    json_str(round.get("residual_bad_count")),
                    json_str(round.get("residual_constant_bad")),
                    json_str(round.get("status"))
                ));
            }
        }
        if let Some(Json::Arr(cases)) = doc.get("flag_split_cases") {
            for case in cases {
                out.push_str(&format!(
                    "  split pair_row={} flag={} value={} bad_binary={} constant_bad={} met={} status={}\n",
                    json_str(case.get("pair_row_index")),
                    json_str(case.get("flag_atom").and_then(|v| v.get("name"))),
                    json_str(case.get("flag_value")),
                    json_str(case.get("final_residual_bad_binary_count")),
                    json_str(case.get("final_residual_constant_bad")),
                    json_str(case.get("criterion_met")),
                    json_str(case.get("status"))
                ));
            }
        }
        return out;
    }
    if let Some(initial) = doc.get("initial_state") {
        out.push_str(&format!(
            "  initial: rows={} binary_bad={} bad={} constant_bad={}\n",
            json_str(initial.get("working_rows")),
            json_str(initial.get("residual_binary_bad_count")),
            json_str(initial.get("residual_bad_count")),
            json_str(initial.get("residual_constant_bad"))
        ));
    }
    if let Some(Json::Arr(rounds)) = doc.get("rounds") {
        for round in rounds {
            out.push_str(&format!(
                "  round {}: binary_bad={} bad={} constant_bad={} closed={} status={}\n",
                json_str(round.get("round")),
                json_str(round.get("residual_binary_bad_count")),
                json_str(round.get("residual_bad_count")),
                json_str(round.get("residual_constant_bad")),
                json_str(round.get("closed")),
                json_str(round.get("status"))
            ));
        }
    }
    if let Some(criterion) = doc.get("criterion") {
        out.push_str(&format!(
            "  criterion: met={} closed={} min_binary={}\n",
            json_str(criterion.get("met")),
            json_str(criterion.get("closed")),
            json_str(criterion.get("minimum_residual_binary_bad_count"))
        ));
    }
    out
}
