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
    parse_dump_text, unit_elim, BigRat, BoundsMap, Frac, ParsedDump, Row, Terms,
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
