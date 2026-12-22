//! `coverage_frontier` — coverage frontier, capability dependency graph and
//! leverage scheduling.
//!
//! Native Rust port of `tools/coverage_frontier.py` (T11.131.3). Reads only
//! committed public metadata; never opens proof/answer paths; no Python and no
//! network. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_regex::{Regex, RegexOptions};
use crate::tools::measurement_util::{
    abs_norm, default_root, py_float_repr, read_json_str_py, sha256_bytes, PValue,
};

pub const SCHEMA: &str = "tekmerion.coverage-frontier/v1";
pub const GRAPH_SCHEMA: &str = "tekmerion.capability-dependency-graph/v1";
pub const PORTFOLIO_SCHEMA: &str = "tekmerion.capability-portfolio/v1";
pub const TASK: &str = "T11.116.25";
pub const EXTENSION_TASK: &str = "T11.118.15";
pub const LABEL: &str = "public_metadata_capability_frontier";
pub const GRAPH_LABEL: &str = "declared_heuristic_capability_dependency_graph";
pub const PORTFOLIO_LABEL: &str =
    "declared_and_or_hypergraph_portfolio_with_heuristic_or_partially_calibrated_costs";
pub const DEFAULT_JSON: &str = "research/axis-a/coverage-frontier.json";
pub const DEFAULT_MD: &str = "research/axis-a/coverage-frontier.md";
pub const DEFAULT_GRAPH: &str = "research/axis-a/capability-dependency-graph.json";
pub const DEFAULT_PORTFOLIO: &str = "research/axis-a/capability-portfolio.json";
pub const COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const SUMMARY_REL: &str = "research/axis-a/coverage-summary.json";
pub const EMISSION_REL: &str = "research/axis-a/current-emission.csv";
pub const LATTICE_TOOL_REL: &str = "src/tools/coverage_lattice.rs";
pub const PROOF_LOG_REL: &str = "research/axis-a/proof-consultations.jsonl";
pub const PUBLIC_MODULI_REL: &str = "research/axis-a/public-modulus-definitions.json";
pub const MARGINAL_COST_REL: &str = "research/axis-a/marginal-cost.json";
pub const KERNEL_ATTEMPT_TABLE_REL: &str = "research/axis-a/kernel-attempt-budget-table.json";
pub const OBSERVATIONS_REL: &str = "research/axis-a/observations";
pub const RESERVE3_RESULT_REL: &str = "research/sealed/reserve3/run-result.json";

pub struct CapSpec {
    pub name: &'static str,
    pub order: i64,
    pub cost: i64,
    pub description: &'static str,
}

pub static CAPABILITIES: [CapSpec; 9] = [
    CapSpec { name: "semantic_decoding", order: 1, cost: 2, description: "Parse the public statement / machine semantics and identify the operation, memory/ABI shape and postcondition structure." },
    CapSpec { name: "arithmetic_recognition", order: 2, cost: 5, description: "Recover the arithmetic structure (product lattice, Montgomery/curve/NTT recurrence, lane layout) from decoded semantics." },
    CapSpec { name: "relationship_discovery", order: 3, cost: 4, description: "Derive missing algebraic/arithmetic relationships (carry/borrow conservation, zero-carry, cancellation, quotient/correction relations) from machine semantics." },
    CapSpec { name: "bound_derivation", order: 4, cost: 3, description: "Derive limb, range, overflow, canonicality, padding and guard bounds." },
    CapSpec { name: "modular_reduction", order: 5, cost: 4, description: "Derive and certify reduction modulo a fixed or variable modulus (Montgomery, pseudo-Mersenne, Smith/quotient reduction)." },
    CapSpec { name: "invariant_synthesis", order: 6, cost: 5, description: "Synthesize inductive loop/recursive/scalar-multiplication or iterative-inverse invariants and termination/ranking facts." },
    CapSpec { name: "certificate_construction", order: 7, cost: 4, description: "Construct the kernel-checkable certificate/constructor or existential witness (quotient, inverse, square root, linear residual)." },
    CapSpec { name: "kernel_closure", order: 8, cost: 2, description: "Close the constructed proof through the kernel/HOL checker and record the checked verdict." },
    CapSpec { name: "evidence_admission", order: 9, cost: 2, description: "Complete canonical evidence records, dependency/artifact/statement binding and admission boundaries." },
];

pub static PRIMITIVES: [CapSpec; 8] = [
    CapSpec { name: "affine_inequality_closure", order: 1, cost: 1, description: "Close affine/linear inequalities, comparison/canonicality and conditional-select bounds." },
    CapSpec { name: "weighted_limb_bounds", order: 2, cost: 1, description: "Bound limb/digit/lane widths and positional weights under fixed or symbolic lengths." },
    CapSpec { name: "nonlinear_product_envelopes", order: 3, cost: 2, description: "Bound nonlinear product/square/accumulator envelopes before reduction or combination." },
    CapSpec { name: "carry_chain_invariants", order: 4, cost: 1, description: "Maintain limb-wise carry/borrow propagation and no-overflow invariants across chains." },
    CapSpec { name: "quotient_error_bounds", order: 5, cost: 2, description: "Bound quotient/remainder, inverse, square-root or reduction error terms." },
    CapSpec { name: "nonword_aligned_modulus_folding", order: 6, cost: 2, description: "Fold bounds for moduli whose bit width is not word-aligned (e.g. 255/521-bit public moduli)." },
    CapSpec { name: "conditional_correction_bounds", order: 7, cost: 1, description: "Bound conditional add/subtract/negate correction steps and selection branches." },
    CapSpec { name: "inductive_range_preservation", order: 8, cost: 2, description: "Preserve range bounds across loop/recursive/scalar/variable-length induction." },
];

pub fn capability_order() -> Vec<&'static str> {
    let mut v: Vec<&CapSpec> = CAPABILITIES.iter().collect();
    v.sort_by_key(|c| c.order);
    v.into_iter().map(|c| c.name).collect()
}
pub fn primitive_order() -> Vec<&'static str> {
    let mut v: Vec<&CapSpec> = PRIMITIVES.iter().collect();
    v.sort_by_key(|c| c.order);
    v.into_iter().map(|c| c.name).collect()
}
pub fn cap_spec(name: &str) -> Option<&'static CapSpec> {
    CAPABILITIES.iter().find(|c| c.name == name)
}
pub fn primitive_spec(name: &str) -> Option<&'static CapSpec> {
    PRIMITIVES.iter().find(|c| c.name == name)
}
pub fn cap_index(name: &str) -> Option<usize> {
    capability_order().iter().position(|c| *c == name)
}
pub fn primitive_index(name: &str) -> Option<usize> {
    primitive_order().iter().position(|c| *c == name)
}

pub fn prerequisites(cap: &str) -> &'static [&'static str] {
    match cap {
        "semantic_decoding" => &[],
        "arithmetic_recognition" => &["semantic_decoding"],
        "relationship_discovery" => &["arithmetic_recognition"],
        "bound_derivation" => &["arithmetic_recognition"],
        "modular_reduction" => &["relationship_discovery", "bound_derivation"],
        "invariant_synthesis" => &["relationship_discovery", "bound_derivation"],
        "certificate_construction" => &["modular_reduction", "bound_derivation"],
        "kernel_closure" => &["certificate_construction"],
        "evidence_admission" => &["kernel_closure"],
        _ => &[],
    }
}

pub fn legacy_to_frontier() -> &'static [(&'static str, &'static str)] {
    &[
        ("carry-conservation", "relationship_discovery"),
        ("operand-exhaustion", "invariant_synthesis"),
        ("padding", "bound_derivation"),
        ("product-channel", "arithmetic_recognition"),
        ("positional-weight", "arithmetic_recognition"),
        ("nested-induction", "invariant_synthesis"),
        ("modular-reduction", "modular_reduction"),
        ("quotient-witness", "certificate_construction"),
        ("lane-semantics", "arithmetic_recognition"),
        ("abi-region", "semantic_decoding"),
        ("relational", "semantic_decoding"),
        ("range", "bound_derivation"),
    ]
}

const REFUSAL_JSON_SOURCES: [(&str, i64); 6] = [
    (
        "research/sealed/population2/sealed-refusals-xcii546.json",
        100,
    ),
    ("research/sealed/population2/sealed-refusals-jail2.json", 90),
    (
        "research/sealed/population2/sealed-refusals-xcii534.json",
        89,
    ),
    (
        "research/sealed/population2/sealed-refusals-sealedguard2.json",
        80,
    ),
    ("research/axis-a/sealed-refusals.json", 70),
    (
        "research/sealed/population2/sealed-refusals-sealedguard.json",
        60,
    ),
];
const REFUSAL_CSV_SOURCES: [(&str, i64); 2] = [
    ("research/sealed/population3/sealed-results.csv", 95),
    ("research/sealed/reserve1/sealed-results.csv", 85),
];
pub const POPULATION_FILES: [&str; 15] = [
    "research/axis-a/sealed-reserve.json",
    "research/axis-a/sealed-reserve-spent.json",
    "research/sealed/reserve-populations.json",
    "research/sealed/reserve-populations-v2.json",
    "research/sealed/reserve-populations-v3.json",
    "research/sealed/reserve-populations-v4.json",
    "research/sealed/reserve-populations-v4-eligibility.json",
    "research/sealed/reserve-populations-v4-eligibility-v2.json",
    "research/experiments/xcii678/reserve-classification.json",
    "research/axis-a/reserve-target-contracts-v4.json",
    "research/axis-a/construction-exposure.json",
    "research/axis-a/disclosed-development-allowlist.json",
    "research/axis-a/evidence-refusals.csv",
    "research/axis-a/evidence-record-completeness.json",
    "research/sealed/reserve2/sealed-results.csv",
];
// RESERVE3_RESULT_REL is the 16th POPULATION_FILES entry in Python.
pub static POPULATION_FILES_ALL: [&str; 16] = [
    "research/axis-a/sealed-reserve.json",
    "research/axis-a/sealed-reserve-spent.json",
    "research/sealed/reserve-populations.json",
    "research/sealed/reserve-populations-v2.json",
    "research/sealed/reserve-populations-v3.json",
    "research/sealed/reserve-populations-v4.json",
    "research/sealed/reserve-populations-v4-eligibility.json",
    "research/sealed/reserve-populations-v4-eligibility-v2.json",
    "research/experiments/xcii678/reserve-classification.json",
    "research/axis-a/reserve-target-contracts-v4.json",
    "research/axis-a/construction-exposure.json",
    "research/axis-a/disclosed-development-allowlist.json",
    "research/axis-a/evidence-refusals.csv",
    "research/axis-a/evidence-record-completeness.json",
    "research/sealed/reserve2/sealed-results.csv",
    "research/sealed/reserve3/run-result.json",
];

fn input_files() -> Vec<String> {
    let mut v: Vec<String> = vec![
        COVERAGE_REL,
        SUMMARY_REL,
        EMISSION_REL,
        LATTICE_TOOL_REL,
        PROOF_LOG_REL,
        PUBLIC_MODULI_REL,
        MARGINAL_COST_REL,
        KERNEL_ATTEMPT_TABLE_REL,
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    for (p, _) in REFUSAL_JSON_SOURCES {
        v.push(p.to_string());
    }
    for (p, _) in REFUSAL_CSV_SOURCES {
        v.push(p.to_string());
    }
    for p in POPULATION_FILES_ALL {
        v.push(p.to_string());
    }
    v
}

// ---------------------------------------------------------------------------
// exact fractions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frac {
    pub n: i128,
    pub d: i128,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 {
        1
    } else {
        a
    }
}

impl Frac {
    pub fn new(n: i128, d: i128) -> Frac {
        assert!(d != 0);
        let (mut n, mut d) = if d < 0 { (-n, -d) } else { (n, d) };
        let g = gcd(n, d);
        n /= g;
        d /= g;
        Frac { n, d }
    }
    pub fn int(i: i64) -> Frac {
        Frac { n: i as i128, d: 1 }
    }
    pub fn add(self, o: Frac) -> Frac {
        Frac::new(self.n * o.d + o.n * self.d, self.d * o.d)
    }
    pub fn sub(self, o: Frac) -> Frac {
        Frac::new(self.n * o.d - o.n * self.d, self.d * o.d)
    }
    pub fn mul(self, o: Frac) -> Frac {
        Frac::new(self.n * o.n, self.d * o.d)
    }
    pub fn div(self, o: Frac) -> Frac {
        Frac::new(self.n * o.d, self.d * o.n)
    }
    pub fn cmp_frac(self, o: Frac) -> std::cmp::Ordering {
        (self.n * o.d).cmp(&(o.n * self.d))
    }
    pub fn parse_dec(text: &str) -> Result<Frac, String> {
        let s = text.trim();
        let (sign, body) = if let Some(r) = s.strip_prefix('-') {
            (-1i128, r)
        } else if let Some(r) = s.strip_prefix('+') {
            (1, r)
        } else {
            (1, s)
        };
        if body.is_empty() {
            return Err(format!("not a decimal: '{text}'"));
        }
        // optional exponent
        let (mant, exp) = match body.find(|c| c == 'e' || c == 'E') {
            Some(i) => (
                &body[..i],
                body[i + 1..]
                    .parse::<i32>()
                    .map_err(|_| format!("not a decimal: '{text}'"))?,
            ),
            None => (body, 0),
        };
        let (intp, fracp) = match mant.split_once('.') {
            Some((a, b)) => (a, b),
            None => (mant, ""),
        };
        if intp.chars().any(|c| !c.is_ascii_digit())
            || fracp.chars().any(|c| !c.is_ascii_digit())
            || (intp.is_empty() && fracp.is_empty())
        {
            return Err(format!("not a decimal: '{text}'"));
        }
        let digits = format!("{intp}{fracp}");
        let n: i128 = digits
            .parse::<i128>()
            .map_err(|_| format!("not a decimal: '{text}'"))?
            * sign;
        let scale = fracp.len() as i32 - exp;
        if scale >= 0 {
            let d = 10i128
                .checked_pow(scale as u32)
                .ok_or_else(|| format!("decimal too large: '{text}'"))?;
            Ok(Frac::new(n, d))
        } else {
            Ok(Frac::new(n * 10i128.pow((-scale) as u32), 1))
        }
    }
    pub fn to_string_py(self) -> String {
        if self.d == 1 {
            self.n.to_string()
        } else {
            format!("{}/{}", self.n, self.d)
        }
    }
}

fn round_half_up_scaled(f: Frac, digits: u32) -> i128 {
    let scale = 10i128.pow(digits);
    let num = f.n * scale;
    let sign = if num < 0 { -1 } else { 1 };
    let abs = num.abs();
    let q = abs / f.d;
    let r = abs % f.d;
    let rounded = if r * 2 >= f.d { q + 1 } else { q };
    sign * rounded
}

fn q6_frac(f: Frac) -> f64 {
    let scaled = round_half_up_scaled(f, 6);
    scaled as f64 / 1_000_000.0
}

fn quantize3(f: Frac) -> Frac {
    let scaled = round_half_up_scaled(f, 3);
    Frac::new(scaled, 1000)
}

fn q6_dec(f: Frac) -> PValue {
    PValue::Float(q6_frac(f))
}

fn q6_pv(value: Frac) -> PValue {
    PValue::Float(q6_frac(value))
}

fn frac_from_pv_num(v: &PValue) -> Option<Frac> {
    match v {
        PValue::Int(i) => Some(Frac::int(*i)),
        PValue::UInt(u) => Some(Frac::new(*u as i128, 1)),
        PValue::Float(f) => Frac::parse_dec(&py_float_repr(*f)).ok(),
        PValue::Str(s) => Frac::parse_dec(s).ok(),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// generic helpers and regex
// ---------------------------------------------------------------------------

pub const FORBIDDEN_PROOF_MARKERS: [&str; 4] = [
    "/proofs/",
    "/.bench/s2n-bignum/",
    "/.bench/ml_files/",
    "/.bench/toplevel-thms/",
];

/// Fail-closed proof-path guard mirroring the Python prototype's
/// `_proof_open_hook`. Any `.ml` file or forbidden proof marker is refused
/// before a read is attempted.
pub fn check_proof_path(path: &Path) -> Result<(), String> {
    let normalized = path.to_string_lossy().replace('\\', "/");
    if normalized.ends_with(".ml")
        || FORBIDDEN_PROOF_MARKERS
            .iter()
            .any(|marker| normalized.contains(marker))
    {
        return Err(format!(
            "coverage_frontier: forbidden proof path open: {}",
            path.display()
        ));
    }
    Ok(())
}

/// Read bytes only after the proof-path guard accepts the path.
pub fn guarded_read(path: &Path) -> Result<Vec<u8>, String> {
    check_proof_path(path)?;
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Read text only after the proof-path guard accepts the path.
pub fn guarded_read_to_string(path: &Path) -> Result<String, String> {
    check_proof_path(path)?;
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_json(path: &Path) -> Result<PValue, String> {
    if !path.is_file() {
        return Err(format!("missing input file: {}", path.display()));
    }
    let text = guarded_read_to_string(path)?;
    read_json_str_py(&text).map_err(|e| format!("invalid JSON in {}: {e}", path.display()))
}

fn csv_rows(path: &Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    if !path.is_file() {
        return Err(format!("missing input file: {}", path.display()));
    }
    let text = guarded_read_to_string(path)?;
    let records = crate::tools::csv::parse(&text)?;
    let Some((header, body)) = records.split_first() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for rec in body {
        let mut row = BTreeMap::new();
        for (i, h) in header.iter().enumerate() {
            row.insert(h.clone(), rec.get(i).cloned().unwrap_or_default());
        }
        out.push(row);
    }
    Ok(out)
}

fn csv_rows_with_lines(path: &Path) -> Result<Vec<(BTreeMap<String, String>, i64)>, String> {
    let rows = csv_rows(path)?;
    Ok(rows
        .into_iter()
        .enumerate()
        .map(|(i, r)| (r, (i + 2) as i64))
        .collect())
}

fn json_field_line(path: &Path, task: &str, field_key: &str) -> Result<i64, String> {
    let text = guarded_read_to_string(path)?;
    let lines: Vec<&str> = crate::tools::gov_util::splitlines_py(&text);
    let mut start = None;
    for (i, line) in lines.iter().enumerate() {
        if line.contains(task) {
            start = Some(i + 1);
            break;
        }
    }
    let Some(start) = start else {
        return Err(format!(
            "cannot locate task provenance line in {}",
            path.display()
        ));
    };
    for index in start..=lines.len() {
        if lines[index - 1].contains(&format!("\"{field_key}\"")) {
            return Ok(index as i64);
        }
    }
    for index in (1..start).rev() {
        if lines[index - 1].contains(&format!("\"{field_key}\"")) {
            return Ok(index as i64);
        }
    }
    Ok(start as i64)
}

fn rel_posix(path: &Path, root: &Path) -> String {
    let resolved = abs_norm(path);
    let rr = abs_norm(root);
    match resolved.strip_prefix(&rr) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

fn obj(entries: Vec<(&str, PValue)>) -> PValue {
    PValue::obj(entries)
}
fn pv_str(v: &PValue) -> String {
    match v {
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => py_float_repr(*f),
        PValue::Str(s) => s.clone(),
        other => other.dumps_compact(false, true),
    }
}
fn truthy(v: &PValue) -> bool {
    match v {
        PValue::Null => false,
        PValue::Bool(b) => *b,
        PValue::Int(i) => *i != 0,
        PValue::UInt(u) => *u != 0,
        PValue::Float(f) => *f != 0.0,
        PValue::Str(s) => !s.is_empty(),
        PValue::Arr(a) => !a.is_empty(),
        PValue::Obj(o) => !o.is_empty(),
    }
}
fn counts_obj(counter: &BTreeMap<String, i64>) -> PValue {
    PValue::Obj(
        counter
            .iter()
            .map(|(k, v)| (k.clone(), PValue::Int(*v)))
            .collect(),
    )
}
fn inc(map: &mut BTreeMap<String, i64>, key: &str) {
    *map.entry(key.to_string()).or_insert(0) += 1;
}
fn get_str(row: &BTreeMap<String, String>, key: &str) -> String {
    row.get(key).cloned().unwrap_or_default()
}

// ---------------------------------------------------------------------------
// input discovery, public moduli, structural signatures
// ---------------------------------------------------------------------------

fn observation_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = root.join(OBSERVATIONS_REL);
    if !dir.is_dir() {
        return Err(format!(
            "missing observation refusal source directory: {OBSERVATIONS_REL}"
        ));
    }
    let mut out = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let p = entry.path();
        if p.is_dir() {
            let candidate = p.join("refusal.json");
            if candidate.is_file() {
                out.push(candidate);
            }
        }
    }
    out.sort();
    if out.is_empty() {
        return Err(format!(
            "no observation refusal files in {OBSERVATIONS_REL}"
        ));
    }
    Ok(out)
}

fn construction_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    // research/axis-a/construction-records/*.construction.json
    let dir1 = root.join("research/axis-a/construction-records");
    let mut m1 = Vec::new();
    if dir1.is_dir() {
        for entry in fs::read_dir(&dir1).map_err(|e| e.to_string())? {
            let p = entry.map_err(|e| e.to_string())?.path();
            if p.is_file()
                && p.file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.ends_with(".construction.json"))
                    .unwrap_or(false)
            {
                m1.push(p);
            }
        }
    }
    m1.sort();
    if m1.is_empty() {
        return Err("no construction records matching research/axis-a/construction-records/*.construction.json".to_string());
    }
    out.extend(m1);
    // research/dev-corpus/*/construction-records/*.construction.json
    let base2 = root.join("research/dev-corpus");
    let mut m2 = Vec::new();
    if base2.is_dir() {
        for entry in fs::read_dir(&base2).map_err(|e| e.to_string())? {
            let sub = entry.map_err(|e| e.to_string())?.path();
            if sub.is_dir() {
                let cr = sub.join("construction-records");
                if cr.is_dir() {
                    for f in fs::read_dir(&cr).map_err(|e| e.to_string())? {
                        let p = f.map_err(|e| e.to_string())?.path();
                        if p.is_file()
                            && p.file_name()
                                .and_then(|s| s.to_str())
                                .map(|s| s.ends_with(".construction.json"))
                                .unwrap_or(false)
                        {
                            m2.push(p);
                        }
                    }
                }
            }
        }
    }
    m2.sort();
    if m2.is_empty() {
        return Err("no construction records matching research/dev-corpus/*/construction-records/*.construction.json".to_string());
    }
    out.extend(m2);
    Ok(out)
}

pub fn collect_input_paths(root: &Path) -> Result<Vec<String>, String> {
    let mut paths: BTreeSet<String> = input_files().into_iter().collect();
    for p in observation_files(root)? {
        paths.insert(rel_posix(&p, root));
    }
    for p in construction_files(root)? {
        paths.insert(rel_posix(&p, root));
    }
    let mc_path = root.join(MARGINAL_COST_REL);
    let mc = read_json(&mc_path)?;
    let receipts = mc.get("receipts").and_then(|r| r.get("measured"));
    let receipts = match receipts {
        Some(PValue::Arr(a)) => a.clone(),
        _ => {
            return Err(format!(
                "malformed {MARGINAL_COST_REL}: receipts.measured must be a list"
            ))
        }
    };
    for entry in &receipts {
        if entry.as_obj().is_none() {
            return Err(format!(
                "malformed measured receipt entry in {MARGINAL_COST_REL}"
            ));
        }
        let rel = entry.get("path").and_then(PValue::as_str).unwrap_or("");
        if !rel.starts_with("research/receipts/") {
            return Err(format!(
                "malformed measured receipt path in {MARGINAL_COST_REL}"
            ));
        }
        let rp = root.join(rel);
        if !rp.is_file() {
            return Err(format!("missing referenced measured receipt: {rel}"));
        }
        let expected_sha = entry.get("sha256").and_then(PValue::as_str);
        let Some(expected_sha) = expected_sha else {
            return Err(format!("missing sha256 for measured receipt {rel}"));
        };
        let raw = guarded_read(&rp)?;
        let actual = sha256_bytes(&raw);
        if actual != expected_sha {
            return Err(format!(
                "measured receipt sha256 mismatch for {rel}: expected {expected_sha}, found {actual}"
            ));
        }
        paths.insert(rel.to_string());
    }
    Ok(paths.into_iter().collect())
}

fn decimal_bit_length(text: &str) -> Result<u32, String> {
    let s = text.trim();
    let body = if let Some(r) = s.strip_prefix('-').or_else(|| s.strip_prefix('+')) {
        r
    } else {
        s
    };
    if body.is_empty() || body.chars().any(|c| !c.is_ascii_digit()) {
        return Err(format!("invalid literal for int() with base 10: '{text}'"));
    }
    let mut limbs: Vec<u32> = vec![0];
    for ch in body.chars() {
        let digit = ch as u32 - '0' as u32;
        let mut carry: u64 = digit as u64;
        for limb in limbs.iter_mut() {
            let v = (*limb as u64) * 10 + carry;
            *limb = (v & 0xffff_ffff) as u32;
            carry = v >> 32;
        }
        if carry > 0 {
            limbs.push(carry as u32);
        }
    }
    while limbs.len() > 1 && *limbs.last().unwrap() == 0 {
        limbs.pop();
    }
    let top = *limbs.last().unwrap();
    if top == 0 {
        return Ok(0);
    }
    Ok((limbs.len() as u32 - 1) * 32 + (32 - top.leading_zeros()))
}

fn load_public_moduli(root: &Path) -> Result<PValue, String> {
    let path = root.join(PUBLIC_MODULI_REL);
    let doc = read_json(&path)?;
    let Some(moduli) = doc.get("moduli").and_then(PValue::as_obj) else {
        return Err(format!(
            "malformed {PUBLIC_MODULI_REL}: moduli must be a non-empty object"
        ));
    };
    if moduli.is_empty() {
        return Err(format!(
            "malformed {PUBLIC_MODULI_REL}: moduli must be a non-empty object"
        ));
    }
    let mut sorted: Vec<&(String, PValue)> = moduli.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut symbols: Vec<(String, PValue)> = Vec::new();
    let mut nonword: BTreeSet<String> = BTreeSet::new();
    for (symbol, entry) in sorted {
        if entry.as_obj().is_none() || !entry.get("decimal").is_some() {
            return Err(format!(
                "malformed modulus entry {:?} in {PUBLIC_MODULI_REL}",
                symbol
            ));
        }
        let decimal_val = entry.get("decimal").unwrap();
        let decimal_str = match decimal_val {
            PValue::Str(s) => s.clone(),
            other => pv_str(other),
        };
        let value_str = decimal_str.trim();
        let bits = decimal_bit_length(value_str)
            .map_err(|e| format!("malformed modulus decimal for {symbol:?}: {e}"))?;
        let aligned = bits % 64 == 0;
        if !aligned {
            nonword.insert(symbol.clone());
        }
        symbols.push((
            symbol.clone(),
            obj(vec![
                ("bit_length", PValue::Int(bits as i64)),
                ("word_aligned", PValue::Bool(aligned)),
                (
                    "expression",
                    entry.get("expression").cloned().unwrap_or(PValue::Null),
                ),
            ]),
        ));
    }
    let raw = guarded_read(&path)?;
    Ok(obj(vec![
        ("source", PValue::str(PUBLIC_MODULI_REL)),
        ("sha256", PValue::Str(sha256_bytes(&raw))),
        ("symbols", PValue::Obj(symbols)),
        (
            "nonword_aligned_symbols",
            PValue::Arr(nonword.into_iter().map(PValue::Str).collect()),
        ),
    ]))
}

fn failure_kind(lower: &str) -> &'static str {
    if lower.contains("capture-refused") || lower.contains("unbound value") {
        return "capture_failure";
    }
    if lower.contains("no-audited-answer-identity") {
        return "missing_audited_answer";
    }
    if lower.contains("not a bignum") {
        return "registry_rejection";
    }
    if lower.contains("no constructor is registered") {
        return "missing_constructor";
    }
    if lower.contains("refused by structure") {
        return "structure_rejection";
    }
    if [
        "cannot derive",
        "unrecognised postcondition",
        "cannot find nonoverlapping",
        "whole-body statement",
        "universal quantifier",
    ]
    .iter()
    .any(|t| lower.contains(t))
    {
        return "structure_rejection";
    }
    if lower.contains("refused at close") {
        return "close_refusal";
    }
    if lower.contains("parses as") {
        return "parsed_without_constructor";
    }
    "other"
}

fn requested_tokens(lower: &str) -> Vec<String> {
    let vocab = [
        "modular inverse",
        "montgomery inverse",
        "montgomery reduction",
        "square root",
        "square_root",
        "quotient",
        "witness",
        "recurrence",
        "conditional",
        "carry",
        "variable-length",
        "scalar",
        "group_pow",
        "group_mul",
        "edwards",
        "decode",
        "encode",
        "pow_mod",
        "word_mod",
        "div_exact",
        "linear_minus",
    ];
    vocab
        .iter()
        .filter(|t| lower.contains(**t))
        .map(|t| t.replace(' ', "_"))
        .collect()
}

fn reason_class(reason: &str) -> String {
    let text = reason.to_lowercase();
    let checks = [
        ("not a bignum", "operation_not_registered"),
        (
            "unrecognised postcondition equality shape",
            "unrecognised_postcondition_shape",
        ),
        (
            "cannot find nonoverlapping shape in query",
            "query_shape_not_found",
        ),
        (
            "unknown-operation placeholder",
            "unknown_operation_placeholder",
        ),
        ("cannot derive", "family_not_derived"),
        ("returns at offset", "epilogue_mismatch"),
        ("whole-body statement", "statement_shape"),
        ("does not start with a universal quantifier", "query_form"),
        ("no constructor is registered", "no_constructor_registered"),
        (
            "no structural close is registered",
            "no_structural_close_registered",
        ),
        (
            "sealed id is not in the declared format",
            "sealed_id_format",
        ),
        ("does not match", "shape_mismatch"),
    ];
    for (needle, label) in checks {
        if text.contains(needle) {
            return label.to_string();
        }
    }
    "other".to_string()
}

fn infer_stage(reason: &str) -> String {
    let text = reason.to_lowercase();
    if text.contains("refused at close")
        || text.contains("no structural close")
        || text.contains("no constructor is registered")
    {
        return "close".to_string();
    }
    if [
        "refused by structure",
        "unrecognised postcondition equality shape",
        "cannot find nonoverlapping shape in query",
        "unknown-operation placeholder",
        "cannot derive",
        "returns at offset",
        "whole-body statement",
    ]
    .iter()
    .any(|t| text.contains(t))
    {
        return "structure".to_string();
    }
    if text.contains("universal quantifier") {
        return "parse".to_string();
    }
    if text.contains("not a bignum") {
        return "registry".to_string();
    }
    "unknown".to_string()
}

fn overlay_caps_for_refusal(stage: &str, reason: &str) -> Vec<String> {
    let text = reason.to_lowercase();
    let mut caps: BTreeSet<&'static str> = BTreeSet::new();
    if stage == "close" {
        caps.insert("certificate_construction");
        if [
            "montgomery reduction",
            "montgomery inverse",
            "modular inverse",
            "square-root",
            "square root",
            "negated modular inverse",
            "pow_mod",
            "word_mod",
        ]
        .iter()
        .any(|t| text.contains(t))
        {
            caps.insert("modular_reduction");
        }
        if ["inverse", "pow_mod", "scalar", "group_pow", "group_mul"]
            .iter()
            .any(|t| text.contains(t))
        {
            caps.insert("invariant_synthesis");
        }
        if ["edwards", "group-law", "group law"]
            .iter()
            .any(|t| text.contains(t))
        {
            caps.insert("arithmetic_recognition");
        }
        if text.contains("decode") || text.contains("encode") {
            caps.insert("semantic_decoding");
        }
        if text.contains("decode") || text.contains("range") {
            caps.insert("bound_derivation");
        }
    } else if stage == "registry" {
        caps.insert("arithmetic_recognition");
    } else if stage == "structure" {
        if ["unknown-operation", "kmul", "montredc"]
            .iter()
            .any(|t| text.contains(t))
        {
            caps.insert("arithmetic_recognition");
        }
        if [
            "cannot derive",
            "unrecognised postcondition",
            "cannot find nonoverlapping",
            "whole-body statement",
            "universal quantifier",
        ]
        .iter()
        .any(|t| text.contains(t))
        {
            caps.insert("semantic_decoding");
        }
        if text.contains("no arm constructor") || text.contains("no constructor") {
            caps.insert("certificate_construction");
        }
        if caps.is_empty() {
            caps.insert("semantic_decoding");
        }
    } else if stage == "parse" {
        caps.insert("semantic_decoding");
    } else if stage == "emit" {
        caps.insert("arithmetic_recognition");
    } else {
        caps.insert("semantic_decoding");
    }
    let mut v: Vec<String> = caps.into_iter().map(str::to_string).collect();
    v.sort_by_key(|c| cap_index(c).unwrap_or(usize::MAX));
    v
}

pub struct StructuralSignature {
    pub value: PValue,
    pub failure_kind: String,
    pub parsed_shape: Option<String>,
    pub requested_tokens: Vec<String>,
    pub modulus_symbol: Option<String>,
    pub factor_power_of_two: bool,
    pub symbolic_length: bool,
    pub limb_count: Option<i64>,
    pub byte_count: Option<i64>,
    pub phases: Option<i64>,
    pub source: PValue,
}

pub fn extract_structural_signature(
    stage: &str,
    reason_class_val: &str,
    reason: &str,
    source_path: &str,
    source_field: &str,
    source_line: i64,
    stage_inferred: bool,
) -> Result<StructuralSignature, String> {
    let text = reason;
    let lower = text.to_lowercase();
    let group_of = |pattern: &str, group: usize| -> Option<String> {
        let re = Regex::new(pattern).ok()?;
        let m = re.find(text)?;
        m.group(text, group).map(str::to_string)
    };
    let parsed_shape = group_of(r"parses as ([A-Za-z0-9_]+)", 1);
    let modulus_symbol = group_of(r"modulo\s+([A-Za-z0-9_]+)", 1);
    let limb_count = group_of(r"\((\d+)\s+limbs?\)", 1).and_then(|s| s.parse::<i64>().ok());
    let byte_count = group_of(r"\((\d+)\s+bytes?\)", 1).and_then(|s| s.parse::<i64>().ok());
    let phases = group_of(r"phases=(\d+)", 1).and_then(|s| s.parse::<i64>().ok());
    let factor_re = Regex::new(r"factor\s+2\s*(?:\^|EXP)").map_err(|e| e.to_string())?;
    let factor_power_of_two = factor_re.find(text).is_some();
    let symbolic_length = text.contains("val k");
    let requested = requested_tokens(&lower);
    let fk = failure_kind(&lower).to_string();
    let operand_traits = obj(vec![
        (
            "modulus_symbol",
            modulus_symbol
                .clone()
                .map(PValue::Str)
                .unwrap_or(PValue::Null),
        ),
        ("factor_power_of_two", PValue::Bool(factor_power_of_two)),
        ("symbolic_length", PValue::Bool(symbolic_length)),
        (
            "limb_count",
            limb_count.map(PValue::Int).unwrap_or(PValue::Null),
        ),
        (
            "byte_count",
            byte_count.map(PValue::Int).unwrap_or(PValue::Null),
        ),
        ("phases", phases.map(PValue::Int).unwrap_or(PValue::Null)),
    ]);
    let source = obj(vec![
        ("path", PValue::str(source_path)),
        ("field", PValue::str(source_field)),
        ("line", PValue::Int(source_line)),
    ]);
    let value = obj(vec![
        ("stage", PValue::str(stage)),
        ("reason_class", PValue::str(reason_class_val)),
        ("stage_inferred", PValue::Bool(stage_inferred)),
        ("failure_kind", PValue::Str(fk.clone())),
        (
            "parsed_shape",
            parsed_shape
                .clone()
                .map(PValue::Str)
                .unwrap_or(PValue::Null),
        ),
        ("operand_traits", operand_traits),
        (
            "requested_tokens",
            PValue::Arr(requested.iter().cloned().map(PValue::Str).collect()),
        ),
        ("source", source.clone()),
    ]);
    Ok(StructuralSignature {
        value,
        failure_kind: fk,
        parsed_shape,
        requested_tokens: requested,
        modulus_symbol,
        factor_power_of_two,
        symbolic_length,
        limb_count,
        byte_count,
        phases,
        source,
    })
}

fn signature_text(sig: Option<&StructuralSignature>) -> String {
    let Some(sig) = sig else {
        return String::new();
    };
    let mut parts: Vec<String> = Vec::new();
    parts.push(sig.parsed_shape.clone().unwrap_or_default());
    parts.extend(sig.requested_tokens.iter().cloned());
    if sig.factor_power_of_two {
        parts.push("factor_power_of_two".to_string());
    }
    if sig.symbolic_length {
        parts.push("symbolic_length".to_string());
    }
    if sig.limb_count.is_some() {
        parts.push("limbs".to_string());
    }
    if sig.byte_count.is_some() {
        parts.push("bytes".to_string());
    }
    if let Some(p) = sig.phases {
        if p > 1 {
            parts.push("variable-length phases".to_string());
        }
    }
    if let Some(m) = &sig.modulus_symbol {
        parts.push(format!("modulus {m}"));
    }
    parts.join(" ").to_lowercase()
}

fn signature_keywords(cap: &str) -> &'static [&'static str] {
    match cap {
        "modular_reduction" => &[
            "montgomery",
            "modular",
            "reduction",
            "reduce",
            "quotient",
            "inverse",
            "square_root",
            "square root",
            "sqrt",
            "modulus",
            "mod ",
        ],
        "certificate_construction" => &[
            "no constructor",
            "needs ",
            "witness",
            "quotient",
            "inverse",
            "square root",
            "square_root",
        ],
        "arithmetic_recognition" => &[
            "edwards",
            "group",
            "scalar",
            "point",
            "montgomery",
            "product",
            "mul",
            "square",
            "lane",
        ],
        "invariant_synthesis" => &[
            "variable-length",
            "variable length",
            "phases=",
            "loop",
            "recurrence",
            "pow_mod",
            "scalar",
            "iter",
            "divstep",
        ],
        "relationship_discovery" => &[
            "carry",
            "borrow",
            "conditional",
            "select",
            "cneg",
            "linear_minus",
            "div_exact",
            "quotient",
        ],
        "semantic_decoding" => &[
            "decode",
            "encode",
            "parses as",
            "postcondition",
            "universal quantifier",
            "whole-body",
        ],
        "bound_derivation" => &[
            "range",
            "limbs",
            "bytes",
            "padding",
            "carry",
            "canonical",
            "bound",
        ],
        _ => &[],
    }
}

pub fn diagnostic_parent_additions(sig: Option<&StructuralSignature>) -> Vec<(String, String)> {
    let Some(sig) = sig else {
        return Vec::new();
    };
    let text = signature_text(Some(sig));
    let mut out = Vec::new();
    for cap in capability_order() {
        if signature_keywords(cap).iter().any(|k| text.contains(k)) {
            out.push((cap.to_string(), format!("diagnostic_parent_keyword_{cap}")));
        }
    }
    let _ = sig;
    out
}

fn nonword_modulus_trigger(
    op: &str,
    family: &str,
    sig: Option<&StructuralSignature>,
    nonword_symbols: &[String],
) -> (bool, Vec<String>) {
    let mut evidence: Vec<String> = Vec::new();
    let symbol_set: BTreeSet<String> = nonword_symbols.iter().cloned().collect();
    if let Some(sig) = sig {
        if let Some(m) = &sig.modulus_symbol {
            if symbol_set.contains(m) {
                evidence.push(format!("refusal_operand_symbol:{m}"));
            }
        }
    }
    let combined = format!("{op}_{family}").to_lowercase();
    let mut tokens: BTreeSet<String> = combined
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    tokens.remove("");
    for symbol in &symbol_set {
        let low = symbol.to_lowercase();
        let mut aliases: BTreeSet<String> = BTreeSet::new();
        aliases.insert(low.clone());
        aliases.insert(low.replace('_', ""));
        let digits: String = low.chars().filter(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            aliases.insert(digits);
        }
        for alias in aliases {
            if alias.len() < 3 {
                continue;
            }
            if tokens.contains(&alias)
                || (alias.len() >= 4 && tokens.iter().any(|t| t.contains(&alias)))
            {
                evidence.push(format!("op_or_family_alias:{alias}"));
                break;
            }
        }
        if evidence
            .last()
            .map(|e| e.starts_with("op_or_family"))
            .unwrap_or(false)
        {
            break;
        }
    }
    for marker in ["25519", "521", "m25519", "n25519", "n521", "p25519", "p521"] {
        if combined.contains(marker) {
            evidence.push(format!("family_marker:{marker}"));
            break;
        }
    }
    let present = !evidence.is_empty();
    let mut sorted: Vec<String> = evidence
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    sorted.sort();
    (present, sorted)
}

const PRODUCT_OPS: &[&str] = &[
    "mul",
    "sqr",
    "kmul",
    "ksqr",
    "madd",
    "muladd10",
    "cmul",
    "montmul",
    "montsqr",
    "amontmul",
    "amontsqr",
    "montifier",
    "amontifier",
    "deamont",
    "demont",
    "tomont",
    "montredc",
    "emontredc",
    "amontredc",
    "cmadd",
    "cmnegadd",
    "modexp",
    "inv",
    "invsqrt",
    "sqrt",
    "montinv",
    "modinv",
    "negmodinv",
    "mod",
    "cmod",
    "cdiv",
    "divmod10",
    "word",
    "edwards25519",
    "curve25519",
    "p256",
    "p384",
    "p521",
    "sm2",
    "secp256k1",
    "mlkem",
    "mldsa",
];
const CARRY_OPS: &[&str] = &[
    "cmadd",
    "cmnegadd",
    "cmul",
    "madd",
    "muladd10",
    "mul",
    "sqr",
    "kmul",
    "ksqr",
    "montmul",
    "montsqr",
    "amontmul",
    "amontsqr",
    "montifier",
    "amontifier",
    "deamont",
    "demont",
    "tomont",
    "montredc",
    "emontredc",
    "amontredc",
    "mod",
    "cmod",
    "cdiv",
    "divmod10",
    "inv",
    "montinv",
    "modinv",
    "negmodinv",
    "invsqrt",
    "sqrt",
    "modexp",
    "word",
    "bitfield",
    "normalize",
    "optneg",
    "optsubadd",
    "edwards25519",
    "curve25519",
    "p256",
    "p384",
    "p521",
    "sm2",
    "secp256k1",
    "mlkem",
    "mldsa",
];
const CONDITIONAL_OPS: &[&str] = &[
    "cmadd",
    "cmnegadd",
    "optneg",
    "optsubadd",
    "normalize",
    "modifier",
    "bitfield",
    "mux16",
    "optsub",
    "optadd",
    "cneg",
    "cselect",
];
const CONDITIONAL_FAMILY_TOKENS: &[&str] = &[
    "opt",
    "cneg",
    "select",
    "normalize",
    "modifier",
    "mux",
    "hint",
    "caddq",
    "reduce",
];
const AFFINE_OPS: &[&str] = &[
    "cmadd",
    "cmnegadd",
    "optneg",
    "optsubadd",
    "normalize",
    "modifier",
    "bitfield",
    "mux16",
    "copy",
    "cmneg",
    "cneg",
    "cselect",
    "cdiv",
    "exact",
    "mod",
    "word",
    "add",
    "sub",
    "neg",
    "double",
    "triple",
    "half",
    "eq",
    "cmp",
    "ge",
    "gt",
    "lt",
    "le",
];
const QUOTIENT_OPS: &[&str] = &[
    "mod",
    "cmod",
    "cdiv",
    "divmod10",
    "inv",
    "montinv",
    "modinv",
    "negmodinv",
    "invsqrt",
    "sqrt",
    "modexp",
    "montredc",
    "emontredc",
    "amontredc",
    "demont",
    "deamont",
    "tomont",
    "montifier",
    "amontifier",
    "montmul",
    "montsqr",
    "amontmul",
    "amontsqr",
    "cmul",
    "word",
];
const INDUCTIVE_OPS: &[&str] = &[
    "inv",
    "montinv",
    "modinv",
    "negmodinv",
    "modexp",
    "sqrt",
    "invsqrt",
    "cdiv",
    "divmod10",
    "word",
    "mlkem",
    "mldsa",
    "edwards25519",
    "curve25519",
];
const ITERATIVE_FAMILY_PATTERN: &str = r"(scalarmul|ladderstep|x25519|rej_uniform|ntt|intt|keccak|xts_|divstep|recip|basemul|pointwise|reduce|poly|jadd|jdouble|jmixadd|jscalarmul|scalarmulbase|scalarmuldouble|epadd|epdouble|pdouble|pepadd|montj)";
const LIMB_STRUCTURED_FAMILY_PATTERN: &str =
    r"(?:^|_)(?:\d+_\d+|\d+|n?\d+_\d+|m\d+|p\d+|n\d+|sm\d+)(?:_|$)";

fn metadata_primitive_rules_fired(
    op: &str,
    family: &str,
    caps: &BTreeSet<String>,
    sig: Option<&StructuralSignature>,
    nonword_symbols: &[String],
) -> Result<Vec<(String, String)>, String> {
    let op_l = op.to_lowercase();
    let family_l = family.to_lowercase();
    let sig_text = signature_text(sig);
    let mut fired: Vec<(String, String)> = Vec::new();
    let (nonword_hit, _) = nonword_modulus_trigger(op, family, sig, nonword_symbols);
    if nonword_hit {
        fired.push((
            "rule_nonword_modulus".into(),
            "nonword_aligned_modulus_folding".into(),
        ));
    }
    let add = |f: &mut Vec<(String, String)>, rule: &str, prim: &str| {
        f.push((rule.to_string(), prim.to_string()));
    };
    if CONDITIONAL_OPS.contains(&op_l.as_str())
        || CONDITIONAL_FAMILY_TOKENS
            .iter()
            .any(|t| family_l.contains(t))
        || ["conditional", "select", "cneg", "correction"]
            .iter()
            .any(|t| sig_text.contains(t))
    {
        add(
            &mut fired,
            "rule_conditional_select_ops",
            "conditional_correction_bounds",
        );
    }
    if AFFINE_OPS.contains(&op_l.as_str())
        || ["exact", "decode", "decode_alt", "encode", "row_from_table"]
            .contains(&family_l.as_str())
        || ["affine", "linear_minus", "div_exact"]
            .iter()
            .any(|t| sig_text.contains(t))
    {
        add(&mut fired, "rule_affine_ops", "affine_inequality_closure");
    }
    let limb_re = Regex::new(LIMB_STRUCTURED_FAMILY_PATTERN).map_err(|e| e.to_string())?;
    if PRODUCT_OPS.contains(&op_l.as_str())
        || ["aes", "sha3", "bitfield", "mux16"].contains(&op_l.as_str())
        || limb_re.find(&family_l).is_some()
        || ["limb", "lane", "byte", "word"]
            .iter()
            .any(|t| family_l.contains(t))
    {
        add(
            &mut fired,
            "rule_limb_or_lane_structure",
            "weighted_limb_bounds",
        );
    }
    if PRODUCT_OPS.contains(&op_l.as_str())
        || ["square", "product", "mul"]
            .iter()
            .any(|t| sig_text.contains(t))
    {
        add(
            &mut fired,
            "rule_nonlinear_product_ops",
            "nonlinear_product_envelopes",
        );
    }
    if CARRY_OPS.contains(&op_l.as_str())
        || ["carry", "borrow"].iter().any(|t| sig_text.contains(t))
    {
        add(&mut fired, "rule_carry_chain_ops", "carry_chain_invariants");
    }
    if caps.contains("modular_reduction")
        || QUOTIENT_OPS.contains(&op_l.as_str())
        || [
            "reduction",
            "quotient",
            "inverse",
            "root",
            "division",
            "modular",
            "montgomery",
        ]
        .iter()
        .any(|t| sig_text.contains(t))
    {
        add(
            &mut fired,
            "rule_quotient_reduction",
            "quotient_error_bounds",
        );
    }
    let iter_re = Regex::new(ITERATIVE_FAMILY_PATTERN).map_err(|e| e.to_string())?;
    let phases_gt1 = sig
        .and_then(|s| s.phases)
        .map(|p| if p == 0 { 1 } else { p })
        .unwrap_or(1)
        > 1;
    if caps.contains("invariant_synthesis")
        || INDUCTIVE_OPS.contains(&op_l.as_str())
        || iter_re.find(&family_l).is_some()
        || [
            "variable-length",
            "recurrence",
            "loop",
            "iter",
            "scalar",
            "pow_mod",
            "divstep",
        ]
        .iter()
        .any(|t| sig_text.contains(t))
        || sig.map(|s| s.symbolic_length).unwrap_or(false)
        || phases_gt1
    {
        add(
            &mut fired,
            "rule_inductive_range",
            "inductive_range_preservation",
        );
    }
    Ok(fired)
}

fn diagnostic_primitive_rules_fired(
    sig: Option<&StructuralSignature>,
    nonword_symbols: &[String],
) -> Vec<(String, String)> {
    let Some(sig) = sig else {
        return Vec::new();
    };
    let text = signature_text(Some(sig));
    let mut fired: Vec<(String, String)> = Vec::new();
    let symbol_set: BTreeSet<String> = nonword_symbols.iter().cloned().collect();
    if let Some(m) = &sig.modulus_symbol {
        if symbol_set.contains(m) {
            fired.push((
                "diag_nonword_modulus_symbol".into(),
                "nonword_aligned_modulus_folding".into(),
            ));
        }
    }
    if ["conditional", "select", "cneg", "correction"]
        .iter()
        .any(|t| text.contains(t))
    {
        fired.push((
            "diag_conditional_signature".into(),
            "conditional_correction_bounds".into(),
        ));
    }
    if [
        "reduction",
        "quotient",
        "inverse",
        "root",
        "modular",
        "montgomery",
        "pow_mod",
        "word_mod",
        "div_exact",
    ]
    .iter()
    .any(|t| text.contains(t))
    {
        fired.push((
            "diag_quotient_signature".into(),
            "quotient_error_bounds".into(),
        ));
    }
    let phases = sig.phases.map(|p| if p == 0 { 1 } else { p }).unwrap_or(1);
    if sig.symbolic_length
        || phases > 1
        || [
            "variable-length",
            "recurrence",
            "loop",
            "iter",
            "scalar",
            "pow_mod",
            "divstep",
        ]
        .iter()
        .any(|t| text.contains(t))
    {
        fired.push((
            "diag_inductive_signature".into(),
            "inductive_range_preservation".into(),
        ));
    }
    if ["square", "product", "mul", "montgomery_square"]
        .iter()
        .any(|t| text.contains(t))
    {
        fired.push((
            "diag_nonlinear_signature".into(),
            "nonlinear_product_envelopes".into(),
        ));
    }
    if sig.limb_count.is_some() || sig.byte_count.is_some() {
        fired.push(("diag_width_signature".into(), "weighted_limb_bounds".into()));
    }
    if ["reduction", "montgomery", "carry", "borrow"]
        .iter()
        .any(|t| text.contains(t))
    {
        fired.push((
            "diag_carry_signature".into(),
            "carry_chain_invariants".into(),
        ));
    }
    fired
}

pub struct PrimitiveSelection {
    pub primitives: Vec<String>,
    pub metadata_rules: Vec<(String, String)>,
    pub diagnostic_rules: Vec<(String, String)>,
}

pub fn select_bound_primitives(
    op: &str,
    family: &str,
    caps: &BTreeSet<String>,
    sig: Option<&StructuralSignature>,
    nonword_symbols: &[String],
) -> Result<PrimitiveSelection, String> {
    let mut fired = metadata_primitive_rules_fired(op, family, caps, sig, nonword_symbols)?;
    let diag_fired = diagnostic_primitive_rules_fired(sig, nonword_symbols);
    let mut primitives: BTreeSet<String> = fired.iter().map(|(_, p)| p.clone()).collect();
    let mut diag_rules: Vec<(String, String)> = Vec::new();
    for (rule, prim) in diag_fired {
        primitives.insert(prim.clone());
        diag_rules.push((rule, prim));
    }
    if primitives.is_empty() {
        fired.push((
            "rule_fallback_core_bound".into(),
            "affine_inequality_closure".into(),
        ));
        primitives.insert("affine_inequality_closure".into());
    }
    let mut ordered: Vec<String> = primitives.into_iter().collect();
    ordered.sort_by_key(|p| primitive_index(p).unwrap_or(usize::MAX));
    Ok(PrimitiveSelection {
        primitives: ordered,
        metadata_rules: fired,
        diagnostic_rules: diag_rules,
    })
}

struct ReceiptBlock {
    line: i64,
    label: Option<String>,
    kernel_sessions: i64,
    elapsed: Frac,
    max_session: Frac,
    nonzero: i64,
}

fn parse_receipt_marker_blocks(path: &Path) -> Result<Vec<ReceiptBlock>, String> {
    let text = guarded_read_to_string(path)?;
    let lines = crate::tools::gov_util::splitlines_py(&text);
    let start_marker = "<!-- TEKMERION_HARNESS_SESSIONS -->";
    let end_marker = "<!-- END TEKMERION_HARNESS_SESSIONS -->";
    let re = Regex::new(r"^(?:(\S+)\s+)?kernel_sessions=(\d+)\s+elapsed_s=([0-9]+(?:\.[0-9]+)?)\s+max_session_s=([0-9]+(?:\.[0-9]+)?)\s+nonzero_rc=(\d+)$").map_err(|e| e.to_string())?;
    let mut parsed = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        if lines[index].trim() == start_marker {
            let block_start = index + 2;
            index += 1;
            let mut found = false;
            while index < lines.len() && lines[index].trim() != end_marker {
                let line = lines[index].trim();
                if let Some(m) = re.match_at(line, 0).filter(|m| m.end == line.len()) {
                    found = true;
                    let label = m.group(line, 1).map(str::to_string);
                    let ks: i64 = m.group(line, 2).unwrap_or("0").parse().unwrap_or(0);
                    let elapsed = Frac::parse_dec(m.group(line, 3).unwrap_or("0"))?;
                    let maxs = Frac::parse_dec(m.group(line, 4).unwrap_or("0"))?;
                    let nonzero: i64 = m.group(line, 5).unwrap_or("0").parse().unwrap_or(0);
                    parsed.push(ReceiptBlock {
                        line: (index + 1) as i64,
                        label,
                        kernel_sessions: ks,
                        elapsed,
                        max_session: maxs,
                        nonzero,
                    });
                }
                index += 1;
            }
            if index < lines.len() && lines[index].trim() == end_marker {
                if !found {
                    return Err(format!(
                        "malformed harness-session marker block in {} near line {block_start}",
                        path.display()
                    ));
                }
                index += 1;
                continue;
            }
            return Err(format!(
                "unterminated harness-session marker block in {}",
                path.display()
            ));
        }
        index += 1;
    }
    Ok(parsed)
}

fn median_frac(values: &[Frac]) -> Result<Frac, String> {
    if values.is_empty() {
        return Err("median of empty list".to_string());
    }
    let mut ordered = values.to_vec();
    ordered.sort_by(|a, b| a.cmp_frac(*b));
    let n = ordered.len();
    if n % 2 == 1 {
        Ok(ordered[n / 2])
    } else {
        Ok(ordered[n / 2 - 1].add(ordered[n / 2]).div(Frac::int(2)))
    }
}

fn load_observation_evidence(
    root: &Path,
    unsupported_tasks: &BTreeSet<String>,
) -> Result<PValue, String> {
    let mut source_records: Vec<PValue> = Vec::new();
    let mut failure_kind_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut parsed_shape_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut requested_token_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut failure_kind_counts_obs: BTreeMap<String, i64> = BTreeMap::new();
    let mut parsed_shape_counts_obs: BTreeMap<String, i64> = BTreeMap::new();
    let mut unsupported_affected = 0i64;
    let mut rows = 0i64;
    let mut files: Vec<(String, PathBuf)> = observation_files(root)?
        .into_iter()
        .map(|p| (rel_posix(&p, root), p))
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    for (rel, path) in files {
        let doc = read_json(&path)?;
        let ok_keys = ["task", "status", "reason", "observation"]
            .iter()
            .all(|k| doc.get(k).is_some());
        if doc.as_obj().is_none() || !ok_keys {
            return Err(format!("malformed observation refusal record: {rel}"));
        }
        let task_v = doc.get("task").cloned().unwrap_or(PValue::Null);
        let status_v = doc.get("status").cloned().unwrap_or(PValue::Null);
        let reason_v = doc.get("reason").cloned().unwrap_or(PValue::Null);
        let (task, status, reason) = match (&task_v, &status_v, &reason_v) {
            (PValue::Str(t), PValue::Str(s), PValue::Str(r)) if !t.is_empty() => {
                (t.clone(), s.clone(), r.clone())
            }
            _ => return Err(format!("malformed observation refusal fields: {rel}")),
        };
        rows += 1;
        let line = json_field_line(&path, &task, "reason")?;
        let sig = extract_structural_signature(
            "observation_refusal",
            &reason_class(&reason),
            &reason,
            &rel,
            "reason",
            line,
            true,
        )?;
        inc(&mut failure_kind_counts_obs, &sig.failure_kind);
        if let Some(shape) = &sig.parsed_shape {
            inc(&mut parsed_shape_counts_obs, shape);
        }
        for token in &sig.requested_tokens {
            inc(&mut requested_token_counts, token);
        }
        if unsupported_tasks.contains(&task) {
            unsupported_affected += 1;
            inc(&mut failure_kind_counts, &sig.failure_kind);
            if let Some(shape) = &sig.parsed_shape {
                inc(&mut parsed_shape_counts, shape);
            }
        }
        let raw = guarded_read(&path)?;
        source_records.push(obj(vec![
            ("path", PValue::Str(rel)),
            ("sha256", PValue::Str(sha256_bytes(&raw))),
            ("bytes", PValue::Int(raw.len() as i64)),
            ("kind", PValue::str("observation_refusal_json")),
            ("status", PValue::Str(status)),
            (
                "task_in_unsupported_ledger",
                PValue::Bool(unsupported_tasks.contains(&task)),
            ),
        ]));
    }
    Ok(obj(vec![
        ("sources", PValue::Arr(source_records)),
        ("rows", PValue::Int(rows)),
        (
            "unsupported_tasks_affected",
            PValue::Int(unsupported_affected),
        ),
        (
            "failure_kind_counts_in_observations",
            counts_obj(&failure_kind_counts_obs),
        ),
        (
            "parsed_shape_counts_in_observations",
            counts_obj(&parsed_shape_counts_obs),
        ),
        (
            "requested_token_counts_in_observations",
            counts_obj(&requested_token_counts),
        ),
        (
            "failure_kind_counts_for_unsupported_obligations",
            counts_obj(&failure_kind_counts),
        ),
        (
            "parsed_shape_counts_for_unsupported_obligations",
            counts_obj(&parsed_shape_counts),
        ),
        (
            "label",
            PValue::str("observation_refusals_are_committed_public_metadata_not_proof_access"),
        ),
    ]))
}

struct ConstructionData {
    records: Vec<PValue>,
    sources: Vec<PValue>,
    count: i64,
}

fn load_construction_records(root: &Path) -> Result<ConstructionData, String> {
    let mut records: Vec<PValue> = Vec::new();
    let mut sources: Vec<PValue> = Vec::new();
    for path in construction_files(root)? {
        let doc = read_json(&path)?;
        let rel = rel_posix(&path, root);
        if doc.as_obj().is_none()
            || doc.get_str("schema") != Some("tekmerion.construction-record/1")
        {
            return Err(format!("malformed construction record schema: {rel}"));
        }
        for required in [
            "task",
            "method",
            "emitter_reproduces",
            "sealed_verdict",
            "hand_choices",
        ] {
            if !doc.get(required).is_some() {
                return Err(format!(
                    "malformed construction record missing {required}: {rel}"
                ));
            }
        }
        let task = doc.get("task").cloned().unwrap_or(PValue::Null);
        let sealed_verdict = doc.get("sealed_verdict").cloned().unwrap_or(PValue::Null);
        let hand_choices = doc.get("hand_choices").cloned().unwrap_or(PValue::Null);
        let task_s = match &task {
            PValue::Str(s) if !s.is_empty() => s.clone(),
            _ => return Err(format!("malformed construction record fields: {rel}")),
        };
        if sealed_verdict.as_obj().is_none() || hand_choices.as_obj().is_none() {
            return Err(format!("malformed construction record fields: {rel}"));
        }
        let verdict_status = sealed_verdict
            .get("status")
            .cloned()
            .unwrap_or(PValue::Null);
        let raw_count = hand_choices.get("count").cloned().unwrap_or(PValue::Null);
        let hand_count: PValue = if raw_count.is_null() {
            PValue::Null
        } else {
            match &raw_count {
                PValue::Int(i) => PValue::Int(*i),
                PValue::UInt(u) => PValue::Int(*u as i64),
                PValue::Float(f) => PValue::Int(*f as i64),
                PValue::Str(s) => match s.trim().parse::<i64>() { Ok(i) => PValue::Int(i), Err(_) => return Err(format!("malformed hand_choices.count in construction record: invalid literal for int() with base 10: '{s}'")) },
                PValue::Bool(b) => PValue::Int(if *b { 1 } else { 0 }),
                _ => return Err("malformed hand_choices.count in construction record".to_string()),
            }
        };
        let items = hand_choices.get("items").and_then(PValue::as_arr);
        let items_len = items
            .map(|a| PValue::Int(a.len() as i64))
            .unwrap_or(PValue::Null);
        let line = json_field_line(&path, &task_s, "task")?;
        let raw = guarded_read(&path)?;
        let sha = sha256_bytes(&raw);
        let bytes = raw.len() as i64;
        let method = doc.get("method").cloned().unwrap_or(PValue::Null);
        let emitter = PValue::Bool(doc.get("emitter_reproduces").map(truthy).unwrap_or(false));
        records.push(obj(vec![
            ("path", PValue::Str(rel.clone())),
            ("sha256", PValue::Str(sha.clone())),
            ("bytes", PValue::Int(bytes)),
            ("task", PValue::Str(task_s)),
            ("method", method),
            ("emitter_reproduces", emitter),
            ("sealed_verdict_status", verdict_status),
            ("hand_choices_count", hand_count),
            ("hand_choices_items_len", items_len),
            ("task_line", PValue::Int(line)),
        ]));
        sources.push(obj(vec![
            ("path", PValue::Str(rel)),
            ("sha256", PValue::Str(sha)),
            ("bytes", PValue::Int(bytes)),
            ("kind", PValue::str("construction_record_json")),
            ("task_line", PValue::Int(line)),
        ]));
    }
    Ok(ConstructionData {
        count: records.len() as i64,
        records,
        sources,
    })
}

#[derive(Clone)]
struct Obs {
    receipt_path: String,
    receipt_sha256: String,
    marker_line: i64,
    elapsed: Frac,
    kernel_sessions: i64,
    nonzero: i64,
}

fn load_level4_calibration(
    root: &Path,
    coverage_rows_by_task: &BTreeMap<String, BTreeMap<String, String>>,
    construction: &ConstructionData,
) -> Result<(PValue, BTreeMap<String, Frac>), String> {
    let mc_path = root.join(MARGINAL_COST_REL);
    let mc = read_json(&mc_path)?;
    let measured = match mc.get("receipts").and_then(|r| r.get("measured")) {
        Some(PValue::Arr(a)) => a.clone(),
        _ => {
            return Err(format!(
                "malformed {MARGINAL_COST_REL}: receipts.measured must be a list"
            ))
        }
    };
    let cap_order = capability_order();
    let mut observations_by_cap: BTreeMap<String, Vec<Obs>> = cap_order
        .iter()
        .map(|c| (c.to_string(), Vec::new()))
        .collect();
    let mut measured_receipts_count = 0i64;
    let mut ambiguous_task_receipts: Vec<(String, String)> = Vec::new();
    let mut zero_task_receipts: Vec<(String, String)> = Vec::new();
    let mut non_accepted_task_receipts: Vec<String> = Vec::new();
    let mut unmapped_capability_receipts: Vec<(String, String)> = Vec::new();
    for entry in &measured {
        if entry.as_obj().is_none() {
            return Err(format!(
                "malformed measured receipt entry in {MARGINAL_COST_REL}"
            ));
        }
        if entry.get_str("status") != Some("measured") {
            continue;
        }
        let rel = entry.get_str("path").unwrap_or("").to_string();
        if !rel.starts_with("research/receipts/") {
            return Err(format!(
                "malformed measured receipt path in {MARGINAL_COST_REL}"
            ));
        }
        let path = root.join(&rel);
        if !path.is_file() {
            return Err(format!("missing referenced measured receipt: {rel}"));
        }
        let raw = guarded_read(&path)?;
        let actual_sha = sha256_bytes(&raw);
        let expected_sha = entry.get_str("sha256");
        if expected_sha != Some(actual_sha.as_str()) {
            return Err(format!(
                "measured receipt sha256 mismatch for {rel}: expected {}, found {actual_sha}",
                entry
                    .get("sha256")
                    .map(pv_str)
                    .unwrap_or_else(|| "None".into())
            ));
        }
        measured_receipts_count += 1;
        let blocks = parse_receipt_marker_blocks(&path)?;
        if blocks.is_empty() {
            return Err(format!(
                "measured receipt has no parseable session marker block: {rel}"
            ));
        }
        let mut elapsed_s = Frac::int(0);
        let mut kernel_sessions = 0i64;
        let mut nonzero_rc = 0i64;
        for b in &blocks {
            elapsed_s = elapsed_s.add(b.elapsed);
            kernel_sessions += b.kernel_sessions;
            nonzero_rc += b.nonzero;
        }
        let first_line = blocks[0].line;
        let text = String::from_utf8_lossy(&raw).into_owned();
        let mut mentioned_tasks: Vec<String> = coverage_rows_by_task
            .keys()
            .filter(|t| text.contains(t.as_str()))
            .cloned()
            .collect();
        mentioned_tasks.sort();
        if mentioned_tasks.is_empty() {
            zero_task_receipts.push((rel, actual_sha));
            continue;
        }
        if mentioned_tasks.len() != 1 {
            ambiguous_task_receipts.push((rel, actual_sha));
            continue;
        }
        let task = &mentioned_tasks[0];
        let row = &coverage_rows_by_task[task];
        if get_str(row, "status") != "official_accepted" {
            non_accepted_task_receipts.push(rel.clone());
            continue;
        }
        let legacy_caps = crate::tools::coverage_lattice::capabilities_for(
            &get_str(row, "op"),
            &get_str(row, "family"),
        )
        .map_err(|e| format!("{rel}: {e}"))?;
        let legacy_set: BTreeSet<String> = legacy_caps.into_iter().collect();
        let map = legacy_to_frontier();
        let mut unknown: Vec<String> = legacy_set
            .iter()
            .filter(|c| !map.iter().any(|(k, _)| k == &c.as_str()))
            .cloned()
            .collect();
        unknown.sort();
        if !unknown.is_empty() {
            return Err(format!(
                "unmapped legacy capability in measured receipt task: {unknown:?}"
            ));
        }
        let mut caps: BTreeSet<String> = legacy_set
            .iter()
            .map(|c| {
                map.iter()
                    .find(|(k, _)| *k == c.as_str())
                    .unwrap()
                    .1
                    .to_string()
            })
            .collect();
        let mut caps_vec: Vec<String> = caps.iter().cloned().collect();
        caps_vec.sort_by_key(|c| cap_index(c).unwrap_or(usize::MAX));
        caps.clear();
        if caps_vec.is_empty() {
            unmapped_capability_receipts.push((rel, actual_sha));
            continue;
        }
        for cap in caps_vec {
            observations_by_cap.get_mut(&cap).unwrap().push(Obs {
                receipt_path: rel.clone(),
                receipt_sha256: actual_sha.clone(),
                marker_line: first_line,
                elapsed: elapsed_s,
                kernel_sessions,
                nonzero: nonzero_rc,
            });
        }
    }

    let mut capability_costs: BTreeMap<String, PValue> = BTreeMap::new();
    let mut effective_costs: BTreeMap<String, Frac> = BTreeMap::new();
    let mut calibrated_capabilities: Vec<String> = Vec::new();
    let mut heuristic_only_capabilities: Vec<String> = Vec::new();
    for cap in &cap_order {
        let spec = cap_spec(cap).unwrap();
        let heuristic = Frac::int(spec.cost);
        let observations = observations_by_cap.get(*cap).cloned().unwrap_or_default();
        let n = observations.len();
        let elapsed_values: Vec<Frac> = observations.iter().map(|o| o.elapsed).collect();
        let session_values: Vec<i64> = observations.iter().map(|o| o.kernel_sessions).collect();
        let mut entry = obj(vec![
            ("capability", PValue::str(*cap)),
            ("heuristic_cost", PValue::Int(spec.cost)),
            (
                "heuristic_cost_label",
                PValue::str("heuristic_not_measured"),
            ),
            ("sample_count", PValue::Int(n as i64)),
            (
                "sample_unit",
                PValue::str("unambiguous_single_accepted_task_measured_receipt"),
            ),
            ("observed_elapsed_s", PValue::Null),
            ("observed_kernel_sessions", PValue::Null),
            ("calibrated_cost", PValue::Null),
            ("calibrated_cost_label", PValue::Null),
            ("effective_cost", q6_pv(heuristic)),
            (
                "effective_cost_label",
                PValue::str("heuristic_not_measured"),
            ),
            ("cost_calibrated", PValue::Bool(false)),
            ("observations", PValue::Arr(Vec::new())),
        ]);
        if !observations.is_empty() {
            entry.set(
                "observations",
                PValue::Arr(
                    observations
                        .iter()
                        .map(|o| {
                            obj(vec![
                                ("receipt_path", PValue::str(o.receipt_path.clone())),
                                ("receipt_sha256", PValue::str(o.receipt_sha256.clone())),
                                ("marker_line", PValue::Int(o.marker_line)),
                                ("elapsed_s", q6_pv(o.elapsed)),
                                ("kernel_sessions", PValue::Int(o.kernel_sessions)),
                                ("nonzero_rc", PValue::Int(o.nonzero)),
                            ])
                        })
                        .collect(),
                ),
            );
            let sum_elapsed = elapsed_values
                .iter()
                .fold(Frac::int(0), |acc, v| acc.add(*v));
            let median_elapsed = median_frac(&elapsed_values)?;
            let mean = sum_elapsed.div(Frac::int(n as i64));
            let min_el = elapsed_values
                .iter()
                .copied()
                .min_by(|a, b| a.cmp_frac(*b))
                .unwrap();
            let max_el = elapsed_values
                .iter()
                .copied()
                .max_by(|a, b| a.cmp_frac(*b))
                .unwrap();
            entry.set(
                "observed_elapsed_s",
                obj(vec![
                    ("min", q6_pv(min_el)),
                    ("median", q6_pv(median_elapsed)),
                    ("max", q6_pv(max_el)),
                    ("mean", q6_pv(mean)),
                ]),
            );
            let mut sessions_sorted = session_values.clone();
            sessions_sorted.sort();
            let min_s = *sessions_sorted.first().unwrap();
            let max_s = *sessions_sorted.last().unwrap();
            let median_s = if n % 2 == 1 {
                sessions_sorted[n / 2]
            } else {
                let a = sessions_sorted[n / 2 - 1] as i128;
                let b = sessions_sorted[n / 2] as i128;
                round_half_up_scaled(Frac::new(a + b, 2), 0) as i64
            };
            entry.set(
                "observed_kernel_sessions",
                obj(vec![
                    ("min", PValue::Int(min_s)),
                    ("median", PValue::Int(median_s)),
                    ("max", PValue::Int(max_s)),
                ]),
            );
        }
        if n >= 5 {
            let median_elapsed = median_frac(&elapsed_values)?;
            let scaled_median = median_elapsed.div(Frac::int(600));
            let half = Frac::new(1, 2);
            let calibrated_raw = half.mul(heuristic).add(half.mul(scaled_median));
            let calibrated = quantize3(calibrated_raw);
            let min_scaled = elapsed_values
                .iter()
                .copied()
                .min_by(|a, b| a.cmp_frac(*b))
                .unwrap()
                .div(Frac::int(600));
            let max_scaled = elapsed_values
                .iter()
                .copied()
                .max_by(|a, b| a.cmp_frac(*b))
                .unwrap()
                .div(Frac::int(600));
            let blend_min = quantize3(half.mul(heuristic).add(half.mul(min_scaled)));
            let blend_max = quantize3(half.mul(heuristic).add(half.mul(max_scaled)));
            entry.set("calibrated_cost", q6_pv(calibrated));
            entry.set(
                "calibrated_cost_label",
                PValue::str(
                    "blended_heuristic_and_observed_receipt_elapsed_not_capability_isolated",
                ),
            );
            entry.set(
                "calibrated_cost_uncertainty_range",
                obj(vec![("min", q6_pv(blend_min)), ("max", q6_pv(blend_max))]),
            );
            entry.set("effective_cost", q6_pv(calibrated));
            entry.set(
                "effective_cost_label",
                PValue::str(
                    "blended_heuristic_and_observed_receipt_elapsed_not_capability_isolated",
                ),
            );
            entry.set("cost_calibrated", PValue::Bool(true));
            entry.set(
                "calibration_reason",
                PValue::str("sample_count_at_or_above_threshold"),
            );
            effective_costs.insert((*cap).to_string(), calibrated);
            calibrated_capabilities.push((*cap).to_string());
        } else {
            entry.set(
                "calibration_reason",
                PValue::str(if n == 0 {
                    "no_unambiguous_observed_receipt_observations"
                } else {
                    "insufficient_unambiguous_observed_receipt_observations"
                }),
            );
            effective_costs.insert((*cap).to_string(), heuristic);
            heuristic_only_capabilities.push((*cap).to_string());
            if !observations.is_empty() {
                entry.set(
                    "calibrated_cost_label",
                    PValue::str("heuristic_only_insufficient_samples"),
                );
            }
        }
        capability_costs.insert((*cap).to_string(), entry);
    }
    for prim in primitive_order() {
        let spec = primitive_spec(prim).unwrap();
        effective_costs.insert(prim.to_string(), Frac::int(spec.cost));
    }

    let mut sealed_result_summaries: Vec<PValue> = Vec::new();
    for (rel, _priority) in REFUSAL_CSV_SOURCES {
        let path = root.join(rel);
        let rows = csv_rows(&path)?;
        if !rows.is_empty() {
            let keys: BTreeSet<&str> = rows[0].keys().map(String::as_str).collect();
            if !["task", "observed_outcome", "duration_s"]
                .iter()
                .all(|k| keys.contains(k))
            {
                return Err(format!("malformed sealed-results CSV header: {rel}"));
            }
        }
        let mut outcomes: BTreeMap<String, i64> = BTreeMap::new();
        let mut durations: Vec<Frac> = Vec::new();
        for row in &rows {
            inc(&mut outcomes, &get_str(row, "observed_outcome"));
            let raw_duration = get_str(row, "duration_s");
            let trimmed = raw_duration.trim();
            if !trimmed.is_empty() {
                let d = Frac::parse_dec(trimmed)
                    .map_err(|e| format!("malformed duration_s in {rel}: {e}"))?;
                durations.push(d);
            }
        }
        let measured = if durations.is_empty() {
            PValue::Null
        } else {
            let min_d = durations
                .iter()
                .copied()
                .min_by(|a, b| a.cmp_frac(*b))
                .unwrap();
            let max_d = durations
                .iter()
                .copied()
                .max_by(|a, b| a.cmp_frac(*b))
                .unwrap();
            obj(vec![
                ("count", PValue::Int(durations.len() as i64)),
                ("min", q6_pv(min_d)),
                ("median", q6_pv(median_frac(&durations)?)),
                ("max", q6_pv(max_d)),
            ])
        };
        let raw = guarded_read(&path)?;
        sealed_result_summaries.push(obj(vec![
            ("path", PValue::str(rel)),
            ("sha256", PValue::Str(sha256_bytes(&raw))),
            ("rows", PValue::Int(rows.len() as i64)),
            ("outcome_counts", counts_obj(&outcomes)),
            ("measured_duration_s", measured),
            (
                "label",
                PValue::str(
                    "observed_harness_evaluation_seconds_not_capability_construction_effort",
                ),
            ),
        ]));
    }

    let attempt_path = root.join(KERNEL_ATTEMPT_TABLE_REL);
    let attempt_doc = read_json(&attempt_path)?;
    let attempt_rows = match attempt_doc.get("rows") {
        Some(PValue::Arr(a)) => a.clone(),
        _ => {
            return Err(format!(
                "malformed {KERNEL_ATTEMPT_TABLE_REL}: rows must be a list"
            ))
        }
    };
    let mut kind_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut outcome_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut attempts_recorded_true = 0i64;
    let mut attempts_recorded_false = 0i64;
    let mut excluded_protected_rows = 0i64;
    for row in &attempt_rows {
        if row.as_obj().is_none()
            || !["id", "kind", "task", "outcome"]
                .iter()
                .all(|k| row.get(k).is_some())
        {
            return Err(format!(
                "malformed kernel attempt table row in {KERNEL_ATTEMPT_TABLE_REL}"
            ));
        }
        inc(
            &mut kind_counts,
            &row.get("kind").map(pv_str).unwrap_or_default(),
        );
        inc(
            &mut outcome_counts,
            &row.get("outcome").map(pv_str).unwrap_or_default(),
        );
        match row.get("attempts_recorded") {
            Some(PValue::Bool(true)) => attempts_recorded_true += 1,
            Some(PValue::Bool(false)) => attempts_recorded_false += 1,
            _ => {}
        }
        if row.get_str("kind") == Some("protected-reserve-attempt") {
            excluded_protected_rows += 1;
        }
    }

    let mut verdict_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut method_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut emitter_true = 0i64;
    let mut hand_counts: BTreeMap<String, i64> = BTreeMap::new();
    for item in &construction.records {
        inc(
            &mut verdict_counts,
            &item
                .get("sealed_verdict_status")
                .map(pv_str)
                .unwrap_or_default(),
        );
        inc(
            &mut method_counts,
            &item.get("method").map(pv_str).unwrap_or_default(),
        );
        if item.get("emitter_reproduces").map(truthy).unwrap_or(false) {
            emitter_true += 1;
        }
        if let Some(v) = item.get("hand_choices_count").filter(|v| !v.is_null()) {
            inc(&mut hand_counts, &pv_str(v));
        }
    }
    let construction_summary = obj(vec![
        ("records", PValue::Int(construction.count)),
        ("sealed_verdict_status_counts", counts_obj(&verdict_counts)),
        ("method_counts", counts_obj(&method_counts)),
        ("emitter_reproduces_true", PValue::Int(emitter_true)),
        ("hand_choices_counts", counts_obj(&hand_counts)),
        (
            "label",
            PValue::str("committed_construction_record_outcomes_aggregate_only"),
        ),
    ]);

    let primitive_model: Vec<(String, PValue)> = primitive_order()
        .iter()
        .map(|p| {
            let spec = primitive_spec(p).unwrap();
            (
                (*p).to_string(),
                obj(vec![
                    ("heuristic_cost", PValue::Int(spec.cost)),
                    ("effective_cost", PValue::Int(spec.cost)),
                    (
                        "effective_cost_label",
                        PValue::str("heuristic_not_measured_no_primitive_granularity_observations"),
                    ),
                    ("cost_calibrated", PValue::Bool(false)),
                    ("sample_count", PValue::Int(0)),
                ]),
            )
        })
        .collect();
    let mc_raw = guarded_read(&mc_path)?;
    let attempt_raw = guarded_read(&attempt_path)?;

    let level4 = obj(vec![
        ("label", PValue::str("observed_outcome_evidence_with_heuristic_fallback")),
        ("calibration_rule", obj(vec![
            ("min_unambiguous_samples", PValue::Int(5)),
            ("sample_unit", PValue::str("one receipt citing exactly one coverage task whose status is official_accepted")),
            ("declared_scale", obj(vec![
                ("seconds_per_relative_unit", q6_pv(Frac::int(600))),
                ("label", PValue::str("declared_comparability_scale_not_measured")),
            ])),
            ("blend", obj(vec![
                ("formula", PValue::str("calibrated_cost = 0.5 * heuristic_cost + 0.5 * (median_observed_elapsed_s / 600)")),
                ("weight_heuristic", q6_pv(Frac::new(1, 2))),
                ("weight_observed", q6_pv(Frac::new(1, 2))),
                ("quantum", PValue::Float(0.001)),
            ])),
            ("below_threshold_rule", PValue::str("keep heuristic cost and label heuristic_only_insufficient_samples or no observations")),
        ])),
        ("sources", obj(vec![
            ("marginal_cost_index", obj(vec![
                ("path", PValue::str(MARGINAL_COST_REL)),
                ("sha256", PValue::Str(sha256_bytes(&mc_raw))),
            ])),
            ("measured_receipts_verified", PValue::Int(measured_receipts_count)),
            ("indexed_receipt_entries_total", PValue::Int(measured.len() as i64)),
            ("excluded_non_measured_status_entries", PValue::Int(measured.len() as i64 - measured_receipts_count)),
            ("measured_receipt_paths_sha256_verified", PValue::Bool(true)),
            ("observed_receipt_issuance_note", PValue::str("Only receipts already indexed as measured in committed marginal-cost.json are read; their SHA-256 is verified against the committed index.")),
            ("construction_records", construction_summary),
            ("sealed_results_csv", PValue::Arr(sealed_result_summaries)),
            ("kernel_attempt_budget_table", obj(vec![
                ("path", PValue::str(KERNEL_ATTEMPT_TABLE_REL)),
                ("sha256", PValue::Str(sha256_bytes(&attempt_raw))),
                ("rows", PValue::Int(attempt_rows.len() as i64)),
                ("kind_counts", counts_obj(&kind_counts)),
                ("outcome_counts", counts_obj(&outcome_counts)),
                ("attempts_recorded_true", PValue::Int(attempts_recorded_true)),
                ("attempts_recorded_false", PValue::Int(attempts_recorded_false)),
                ("excluded_protected_outcome_rows_aggregate_only", PValue::Int(excluded_protected_rows)),
                ("label", PValue::str("committed_kernel_attempt_table_aggregate_only")),
            ])),
        ])),
        ("receipt_signature_classification", obj(vec![
            ("zero_task_receipts", obj(vec![
                ("count", PValue::Int(zero_task_receipts.len() as i64)),
                ("paths", PValue::Arr(zero_task_receipts.iter().map(|(p, _)| PValue::str(p.clone())).collect())),
            ])),
            ("ambiguous_task_receipts", obj(vec![
                ("count", PValue::Int(ambiguous_task_receipts.len() as i64)),
                ("paths", PValue::Arr(ambiguous_task_receipts.iter().map(|(p, _)| PValue::str(p.clone())).collect())),
            ])),
            ("non_accepted_task_receipts_excluded", obj(vec![
                ("count", PValue::Int(non_accepted_task_receipts.len() as i64)),
                ("paths", PValue::Arr(non_accepted_task_receipts.iter().map(|p| PValue::str(p.clone())).collect())),
            ])),
            ("unmapped_capability_receipts", PValue::Int(unmapped_capability_receipts.len() as i64)),
        ])),
        ("capability_costs", PValue::Obj(capability_costs.into_iter().collect())),
        ("calibrated_capabilities", PValue::Arr(calibrated_capabilities.into_iter().map(PValue::Str).collect())),
        ("heuristic_only_capabilities", PValue::Arr(heuristic_only_capabilities.into_iter().map(PValue::Str).collect())),
        ("primitive_cost_model", PValue::Obj(primitive_model)),
        ("limitations", PValue::Arr(vec![
            PValue::str("Observed receipt elapsed time is harness/session time for a whole receipt, not an isolated incremental cost of one capability."),
            PValue::str("Receipt observations are attributed equally to every capability derived from the cited accepted task's public op/family mapping; a receipt is not split per capability."),
            PValue::str("Repeated receipts for the same development task are not independent capability measurements; uncertainty ranges span min..max and may be dominated by retries."),
            PValue::str("Capabilities below the sample threshold keep authored heuristic costs; no statistical calibration is claimed."),
            PValue::str("Sealed-results CSV duration_s is short harness evaluation time and is reported for completeness only, not used to calibrate construction effort."),
            PValue::str("Primitive sub-capabilities have no primitive-granularity observations and therefore remain heuristic."),
            PValue::str("Protected reserve outcome rows are excluded from cost calibration and reported only as an aggregate excluded row count."),
        ])),
        ("not_a_claim", PValue::Arr(vec![
            PValue::str("not a measured cost model or probability of success"),
            PValue::str("not a coverage, reserve, admission, kernel or soundness claim"),
        ])),
    ]);
    Ok((level4, effective_costs))
}

fn item_sort_key(item: &str) -> (i64, usize, String) {
    if let Some(i) = cap_index(item) {
        (0, i, item.to_string())
    } else if let Some(i) = primitive_index(item) {
        (1, i, item.to_string())
    } else {
        (2, 0, item.to_string())
    }
}

fn sort_items(items: &mut Vec<String>) {
    items.sort_by(|a, b| item_sort_key(a).cmp(&item_sort_key(b)));
}

pub struct ReqGroup {
    pub requirements: Vec<String>,
    pub routes: Vec<Vec<String>>,
    pub obligation_count: i64,
    pub by_arch: BTreeMap<String, i64>,
    pub by_family: BTreeMap<String, i64>,
}

fn portfolio_requirement_groups(obligations: &[PValue]) -> Result<Vec<ReqGroup>, String> {
    let mut groups: BTreeMap<Vec<String>, ReqGroup> = BTreeMap::new();
    for item in obligations {
        let caps: Vec<String> = item
            .get("refined_parent_capabilities")
            .and_then(PValue::as_arr)
            .map(|a| {
                a.iter()
                    .filter_map(PValue::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let prims: Vec<String> = item
            .get("bound_derivation_primitives")
            .and_then(PValue::as_arr)
            .map(|a| {
                a.iter()
                    .filter_map(PValue::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let mut requirements: Vec<String> = Vec::new();
        for cap in &caps {
            if cap == "bound_derivation" {
                requirements.extend(prims.iter().cloned());
            } else {
                requirements.push(cap.clone());
            }
        }
        let mut dedup: BTreeSet<String> = requirements.into_iter().collect();
        let mut requirements: Vec<String> = dedup.iter().cloned().collect();
        dedup.clear();
        requirements.sort_by(|a, b| {
            let ka = if cap_index(a).is_some() {
                (0, cap_index(a).unwrap())
            } else {
                (1, primitive_index(a).unwrap_or(usize::MAX))
            };
            let kb = if cap_index(b).is_some() {
                (0, cap_index(b).unwrap())
            } else {
                (1, primitive_index(b).unwrap_or(usize::MAX))
            };
            ka.cmp(&kb)
        });
        if requirements.is_empty() {
            return Err(format!(
                "{}: empty hypergraph requirement set",
                item.get("task").map(pv_str).unwrap_or_default()
            ));
        }
        let family_raw = item.get("family").and_then(PValue::as_str).unwrap_or("");
        let family = if family_raw.is_empty() {
            "(unassigned)".to_string()
        } else {
            family_raw.to_string()
        };
        let arch = item
            .get("arch")
            .and_then(PValue::as_str)
            .unwrap_or("")
            .to_string();
        let key = requirements.clone();
        let group = groups.entry(key).or_insert_with(|| ReqGroup {
            routes: vec![requirements.clone()],
            requirements: requirements.clone(),
            obligation_count: 0,
            by_arch: BTreeMap::new(),
            by_family: BTreeMap::new(),
        });
        group.obligation_count += 1;
        *group.by_arch.entry(arch).or_insert(0) += 1;
        *group.by_family.entry(family).or_insert(0) += 1;
    }
    Ok(groups.into_values().collect())
}

fn evaluate_unlocked(mask: u64, compiled: &[(Vec<u64>, i64)]) -> i64 {
    let mut unlocked = 0i64;
    for (routes, count) in compiled {
        if routes.iter().any(|route| (mask & *route) == *route) {
            unlocked += *count;
        }
    }
    unlocked
}

fn search_portfolio(
    index: usize,
    selected_mask: u64,
    cost: Frac,
    selected: &mut Vec<String>,
    ordered_items: &[String],
    total_cost: &[Frac],
    compiled: &[(Vec<u64>, i64)],
    budget: Frac,
    best_unlocked: &mut i64,
    best_cost: &mut Frac,
    best_selection: &mut Vec<String>,
) {
    if cost.cmp_frac(budget) == std::cmp::Ordering::Greater {
        return;
    }
    if index == ordered_items.len() {
        let unlocked = evaluate_unlocked(selected_mask, compiled);
        let mut candidate = selected.clone();
        sort_items(&mut candidate);
        let better = unlocked > *best_unlocked
            || (unlocked == *best_unlocked
                && cost.cmp_frac(*best_cost) == std::cmp::Ordering::Less)
            || (unlocked == *best_unlocked
                && cost.cmp_frac(*best_cost) == std::cmp::Ordering::Equal
                && candidate < *best_selection);
        if better {
            *best_unlocked = unlocked;
            *best_cost = cost;
            *best_selection = candidate;
        }
        return;
    }
    search_portfolio(
        index + 1,
        selected_mask,
        cost,
        selected,
        ordered_items,
        total_cost,
        compiled,
        budget,
        best_unlocked,
        best_cost,
        best_selection,
    );
    let item = &ordered_items[index];
    selected.push(item.clone());
    search_portfolio(
        index + 1,
        selected_mask | (1u64 << index),
        cost.add(total_cost[index]),
        selected,
        ordered_items,
        total_cost,
        compiled,
        budget,
        best_unlocked,
        best_cost,
        best_selection,
    );
    selected.pop();
}

pub fn optimise_portfolio_for_budget(
    items: &[String],
    costs: &BTreeMap<String, Frac>,
    groups: &[ReqGroup],
    budget: Frac,
) -> Result<PValue, String> {
    let mut ordered_items = items.to_vec();
    sort_items(&mut ordered_items);
    let mut item_index: BTreeMap<String, usize> = BTreeMap::new();
    for (i, item) in ordered_items.iter().enumerate() {
        item_index.insert(item.clone(), i);
    }
    let mut compiled: Vec<(Vec<u64>, i64)> = Vec::new();
    for group in groups {
        if group.routes.is_empty() {
            return Err("requirement group has no routes".to_string());
        }
        let mut routes = Vec::new();
        for route in &group.routes {
            let mut mask = 0u64;
            for req in route {
                let Some(idx) = item_index.get(req) else {
                    return Err(format!("requirement item not selectable: {req}"));
                };
                mask |= 1u64 << idx;
            }
            routes.push(mask);
        }
        compiled.push((routes, group.obligation_count));
    }
    let mut total_cost: Vec<Frac> = Vec::new();
    for item in &ordered_items {
        let Some(c) = costs.get(item) else {
            return Err(format!("missing cost for selectable item: {item}"));
        };
        total_cost.push(*c);
    }
    let mut best_unlocked = -1i64;
    let mut best_cost = Frac::int(0);
    let mut best_selection: Vec<String> = Vec::new();
    let mut selected: Vec<String> = Vec::new();
    search_portfolio(
        0,
        0,
        Frac::int(0),
        &mut selected,
        &ordered_items,
        &total_cost,
        &compiled,
        budget,
        &mut best_unlocked,
        &mut best_cost,
        &mut best_selection,
    );
    if best_unlocked < 0 {
        best_unlocked = 0;
    }
    let selected_set: BTreeSet<String> = best_selection.iter().cloned().collect();
    let mut by_arch: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_family: BTreeMap<String, i64> = BTreeMap::new();
    for group in groups {
        let unlocked = group
            .routes
            .iter()
            .any(|route| route.iter().all(|item| selected_set.contains(item)));
        if unlocked {
            for (arch, count) in &group.by_arch {
                *by_arch.entry(arch.clone()).or_insert(0) += *count;
            }
            for (family, count) in &group.by_family {
                *by_family.entry(family.clone()).or_insert(0) += *count;
            }
        }
    }
    let mut family_vec: Vec<(String, i64)> = by_family.into_iter().collect();
    family_vec.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let top_families: Vec<PValue> = family_vec
        .into_iter()
        .take(20)
        .map(|(family, count)| {
            obj(vec![
                ("family", PValue::Str(family)),
                ("obligations", PValue::Int(count)),
            ])
        })
        .collect();
    Ok(obj(vec![
        ("budget", q6_pv(budget)),
        ("budget_exact", PValue::Str(budget.to_string_py())),
        (
            "selected_items",
            PValue::Arr(best_selection.into_iter().map(PValue::Str).collect()),
        ),
        ("total_cost", q6_pv(best_cost)),
        ("total_cost_exact", PValue::Str(best_cost.to_string_py())),
        ("unlocked_obligations", PValue::Int(best_unlocked)),
        ("unlocked_by_arch", counts_obj(&by_arch)),
        ("unlocked_by_family_top", PValue::Arr(top_families)),
    ]))
}

fn build_portfolio_document(
    obligations: &[PValue],
    effective_costs: &BTreeMap<String, Frac>,
    level4: &PValue,
) -> Result<PValue, String> {
    let groups = portfolio_requirement_groups(obligations)?;
    let mut required_items: BTreeSet<String> = BTreeSet::new();
    for g in &groups {
        for route in &g.routes {
            required_items.extend(route.iter().cloned());
        }
    }
    let mut item_costs: BTreeMap<String, Frac> = BTreeMap::new();
    let mut selectable_items: Vec<PValue> = Vec::new();
    let mut ordered_required: Vec<String> = required_items.iter().cloned().collect();
    sort_items(&mut ordered_required);
    for item in &ordered_required {
        let (cost, cost_label, cost_calibrated, kind, parent, order, heuristic_cost, description) =
            if let Some(spec) = cap_spec(item) {
                let cost = *effective_costs
                    .get(item)
                    .ok_or_else(|| format!("missing cost for selectable item: {item}"))?;
                let entry = level4.get("capability_costs").and_then(|c| c.get(item));
                let label = entry
                    .and_then(|e| e.get("effective_cost_label"))
                    .map(pv_str)
                    .unwrap_or_default();
                let calibrated = entry
                    .and_then(|e| e.get("cost_calibrated"))
                    .map(truthy)
                    .unwrap_or(false);
                (
                    cost,
                    label,
                    calibrated,
                    "capability",
                    PValue::Null,
                    spec.order,
                    spec.cost,
                    spec.description,
                )
            } else if let Some(spec) = primitive_spec(item) {
                let cost = *effective_costs
                    .get(item)
                    .ok_or_else(|| format!("missing cost for selectable item: {item}"))?;
                (
                    cost,
                    "heuristic_not_measured_no_primitive_granularity_observations".to_string(),
                    false,
                    "primitive",
                    PValue::str("bound_derivation"),
                    spec.order,
                    spec.cost,
                    spec.description,
                )
            } else {
                return Err(format!("unknown selectable item: {item}"));
            };
        item_costs.insert(item.clone(), cost);
        let mut requiring = 0i64;
        for ob in obligations {
            let caps: Vec<String> = ob
                .get("refined_parent_capabilities")
                .and_then(PValue::as_arr)
                .map(|a| {
                    a.iter()
                        .filter_map(PValue::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let prims: Vec<String> = ob
                .get("bound_derivation_primitives")
                .and_then(PValue::as_arr)
                .map(|a| {
                    a.iter()
                        .filter_map(PValue::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let mut reqs: Vec<String> = caps
                .iter()
                .filter(|c| *c != "bound_derivation")
                .cloned()
                .collect();
            if caps.iter().any(|c| c == "bound_derivation") {
                reqs.extend(prims.iter().cloned());
            }
            if reqs.iter().any(|r| r == item) {
                requiring += 1;
            }
        }
        selectable_items.push(obj(vec![
            ("id", PValue::Str(item.clone())),
            ("kind", PValue::str(kind)),
            ("parent", parent),
            ("order", PValue::Int(order)),
            ("description", PValue::str(description)),
            ("heuristic_cost", PValue::Int(heuristic_cost)),
            ("effective_cost", q6_pv(cost)),
            ("effective_cost_label", PValue::Str(cost_label)),
            ("cost_calibrated", PValue::Bool(cost_calibrated)),
            ("obligations_requiring", PValue::Int(requiring)),
        ]));
    }
    let hypergraph_groups: Vec<PValue> = groups
        .iter()
        .map(|g| {
            obj(vec![
                (
                    "requirement_signature",
                    PValue::Arr(g.requirements.iter().cloned().map(PValue::Str).collect()),
                ),
                (
                    "routes",
                    PValue::Arr(
                        g.routes
                            .iter()
                            .map(|r| PValue::Arr(r.iter().cloned().map(PValue::Str).collect()))
                            .collect(),
                    ),
                ),
                ("model", PValue::str("and_only")),
                ("obligation_count", PValue::Int(g.obligation_count)),
                ("by_arch", counts_obj(&g.by_arch)),
            ])
        })
        .collect();
    let or_group_count = groups.iter().filter(|g| g.routes.len() > 1).count() as i64;
    let mut portfolios: Vec<PValue> = Vec::new();
    for budget_value in [4i64, 8, 12, 16, 20, 24] {
        let mut result = optimise_portfolio_for_budget(
            &ordered_required,
            &item_costs,
            &groups,
            Frac::int(budget_value),
        )?;
        let selected_set: BTreeSet<String> = result
            .get("selected_items")
            .and_then(PValue::as_arr)
            .map(|a| {
                a.iter()
                    .filter_map(PValue::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let mut credit = Frac::int(0);
        for ob in obligations {
            let caps: Vec<String> = ob
                .get("refined_parent_capabilities")
                .and_then(PValue::as_arr)
                .map(|a| {
                    a.iter()
                        .filter_map(PValue::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let prims: Vec<String> = ob
                .get("bound_derivation_primitives")
                .and_then(PValue::as_arr)
                .map(|a| {
                    a.iter()
                        .filter_map(PValue::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let mut reqs: BTreeSet<String> = BTreeSet::new();
            for cap in &caps {
                if cap == "bound_derivation" {
                    reqs.extend(prims.iter().cloned());
                } else {
                    reqs.insert(cap.clone());
                }
            }
            if !reqs.is_empty() {
                let hit = reqs.iter().filter(|r| selected_set.contains(*r)).count() as i128;
                credit = credit.add(Frac::new(hit, reqs.len() as i128));
            }
        }
        result.set(
            "equal_share_single_item_credit_sum_if_ranked_independently",
            q6_pv(credit),
        );
        result.set(
            "credit_label",
            PValue::str("heuristic_equal_share_credit_not_measured"),
        );
        let unlocked = result
            .get("unlocked_obligations")
            .and_then(PValue::as_i64)
            .unwrap_or(0) as i128;
        result.set(
            "unlocked_fraction",
            q6_pv(Frac::new(unlocked, obligations.len() as i128)),
        );
        result.set(
            "optimality",
            PValue::str("exact_exhaustive_search_within_budget_over_requirement_items"),
        );
        result.set(
            "selection_basis",
            PValue::str("max_unlocked_then_min_cost_then_lexicographic_item_order"),
        );
        portfolios.push(result);
    }
    let toy_example = obj(vec![
        ("label", PValue::str("illustrative_synthetic_not_measured")),
        ("items", PValue::Arr(vec![PValue::str("A"), PValue::str("B"), PValue::str("C")])),
        ("costs", obj(vec![("A", PValue::Int(1)), ("B", PValue::Int(1)), ("C", PValue::Int(1))])),
        ("obligations", PValue::Arr(vec![
            obj(vec![("id", PValue::str("t1")), ("requirements", PValue::Arr(vec![PValue::str("A"), PValue::str("B")]))]),
            obj(vec![("id", PValue::str("t2")), ("requirements", PValue::Arr(vec![PValue::str("A"), PValue::str("B")]))]),
            obj(vec![("id", PValue::str("t3")), ("requirements", PValue::Arr(vec![PValue::str("C")]))]),
        ])),
        ("budget", PValue::Int(2)),
        ("single_item_equal_share_reach", obj(vec![("A", PValue::Float(1.0)), ("B", PValue::Float(1.0)), ("C", PValue::Float(1.0))])),
        ("single_item_ranked_pair", PValue::Arr(vec![PValue::str("A"), PValue::str("C")])),
        ("single_item_ranked_pair_credit_sum", PValue::Float(2.0)),
        ("single_item_ranked_pair_unlocked", PValue::Int(1)),
        ("optimal_pair", PValue::Arr(vec![PValue::str("A"), PValue::str("B")])),
        ("optimal_pair_unlocked", PValue::Int(2)),
        ("explanation", PValue::str("Single-capability equal-share reach credits 0.5 per obligation requiring {A,B}, so A and C each have reach 1.0; the top-two independent items {A,C} sum to 2.0 credited reach but jointly unlock only t3 (1 obligation), whereas the combination {A,B} unlocks both t1 and t2 (2 obligations). Partial credit over-counts progress under AND semantics.")),
    ]);
    let budgets: Vec<PValue> = [4i64, 8, 12, 16, 20, 24]
        .iter()
        .map(|b| PValue::Int(*b))
        .collect();
    let mut item_cost_sources: Vec<(String, PValue)> = Vec::new();
    for item in &ordered_required {
        let label = if cap_spec(item).is_some() {
            level4
                .get("capability_costs")
                .and_then(|c| c.get(item))
                .and_then(|e| e.get("effective_cost_label"))
                .map(pv_str)
                .unwrap_or_default()
        } else {
            "heuristic_not_measured_no_primitive_granularity_observations".to_string()
        };
        item_cost_sources.push((
            item.clone(),
            obj(vec![
                ("effective_cost", q6_pv(item_costs[item])),
                ("label", PValue::Str(label)),
            ]),
        ));
    }
    let and_routes: usize = groups.iter().map(|g| g.routes.len()).sum();
    Ok(obj(vec![
        ("schema", PValue::str(PORTFOLIO_SCHEMA)),
        ("task", PValue::str(EXTENSION_TASK)),
        ("label", PValue::str(PORTFOLIO_LABEL)),
        ("generated_by", PValue::str("tools/coverage_frontier.py")),
        ("scope", PValue::str("public_committed_metadata_only")),
        ("not_a_claim", PValue::Arr(vec![
            PValue::str("no coverage change or closability claim"),
            PValue::str("no reserve spend or eligibility/admission claim"),
            PValue::str("portfolio costs are heuristic or partially calibrated, not measured guarantees"),
            PValue::str("no guarantee that selecting a capability or primitive removes a blocker"),
        ])),
        ("definitions", obj(vec![
            ("and_or_semantics", PValue::str("Each obligation has a list of routes. A route is an AND set of selectable items and is complete when all its items are selected. An obligation unlocks when any route is complete (OR across routes). In the committed ledger every obligation has exactly one AND route; no OR alternatives are invented without committed evidence.")),
            ("cost_units", PValue::str("relative effort units; heuristic or partially calibrated from observed receipt elapsed time as labelled per item")),
            ("budgets", PValue::Arr(budgets)),
            ("selectable_items", PValue::Arr(ordered_required.iter().cloned().map(PValue::Str).collect())),
            ("item_cost_sources", PValue::Obj(item_cost_sources)),
            ("or_alternatives_justification", PValue::str("none_found_in_committed_evidence_all_obligations_and_only")),
        ])),
        ("selectable_items", PValue::Arr(selectable_items)),
        ("hypergraph", obj(vec![
            ("obligation_nodes", PValue::Int(obligations.len() as i64)),
            ("requirement_group_count", PValue::Int(groups.len() as i64)),
            ("or_alternative_group_count", PValue::Int(or_group_count)),
            ("requirement_groups", PValue::Arr(hypergraph_groups)),
            ("counts", obj(vec![
                ("obligations", PValue::Int(obligations.len() as i64)),
                ("requirement_groups", PValue::Int(groups.len() as i64)),
                ("or_alternative_groups", PValue::Int(or_group_count)),
                ("selectable_items", PValue::Int(item_costs.len() as i64)),
                ("and_routes", PValue::Int(and_routes as i64)),
            ])),
            ("label", PValue::str("declared_and_or_requirement_hypergraph_from_public_metadata")),
        ])),
        ("portfolios", PValue::Arr(portfolios)),
        ("single_capability_illustration", toy_example),
        ("limitations", PValue::Arr(vec![
            PValue::str("Cost units are relative effort units; calibrated entries blend declared heuristic units with observed receipt elapsed time using a declared 600 s/unit comparability scale and are not capability-isolated measurements."),
            PValue::str("The greedy single-capability leverage formula credits partial shares to capabilities even when an AND requirement is incomplete."),
            PValue::str("The optimiser is exact for the small selectable-item set; if the item set grows this exhaustive search should be replaced by a bounded method."),
        ])),
    ]))
}

fn load_refusal_overlay(root: &Path) -> Result<(BTreeMap<String, PValue>, PValue), String> {
    let mut candidates: BTreeMap<String, Vec<(i64, PValue)>> = BTreeMap::new();
    let mut source_records: Vec<PValue> = Vec::new();
    for (rel, priority) in REFUSAL_JSON_SOURCES {
        let path = root.join(rel);
        let doc = read_json(&path)?;
        let tasks: Vec<PValue> = doc
            .get("tasks")
            .and_then(PValue::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let raw = guarded_read(&path)?;
        source_records.push(obj(vec![
            ("path", PValue::str(rel)),
            ("sha256", PValue::Str(sha256_bytes(&raw))),
            ("rows", PValue::Int(tasks.len() as i64)),
            ("kind", PValue::str("refusal_json_census")),
        ]));
        for (index, row) in tasks.iter().enumerate() {
            if row.as_obj().is_none() {
                return Err(format!("malformed refusal row in {rel}"));
            }
            let task_val = row.get("task").cloned().unwrap_or(PValue::Null);
            if !truthy(&task_val) {
                continue;
            }
            let task = pv_str(&task_val);
            let stage = row
                .get("stage")
                .map(pv_str)
                .unwrap_or_else(|| "unknown".into());
            let reason = row.get("reason").map(pv_str).unwrap_or_default();
            let line = json_field_line(&path, &task, "reason")?;
            let entry = obj(vec![
                ("stage", PValue::new_stage(&stage)),
                ("reason_class", PValue::Str(reason_class(&reason))),
                (
                    "caps",
                    PValue::Arr(
                        overlay_caps_for_refusal(&stage, &reason)
                            .into_iter()
                            .map(PValue::Str)
                            .collect(),
                    ),
                ),
                ("source", PValue::str(rel)),
                ("field", PValue::Str(format!("tasks[{index}].reason"))),
                ("line", PValue::Int(line)),
                ("reason", PValue::Str(reason)),
                ("stage_inferred", PValue::Bool(false)),
            ]);
            candidates.entry(task).or_default().push((priority, entry));
        }
    }
    for (rel, priority) in REFUSAL_CSV_SOURCES {
        let path = root.join(rel);
        let rows_with = csv_rows_with_lines(&path)?;
        let rows: Vec<_> = rows_with.iter().map(|(r, _)| r.clone()).collect();
        let raw = guarded_read(&path)?;
        source_records.push(obj(vec![
            ("path", PValue::str(rel)),
            ("sha256", PValue::Str(sha256_bytes(&raw))),
            ("rows", PValue::Int(rows.len() as i64)),
            ("kind", PValue::str("sealed_results_csv")),
        ]));
        for (index, (row, line)) in rows_with.iter().enumerate() {
            let task = get_str(row, "task");
            let detail = get_str(row, "detail");
            let observed = get_str(row, "observed_outcome");
            if task.is_empty() || observed != "refused" || detail.is_empty() {
                continue;
            }
            if detail.contains("cap.sh:") && detail.contains("rc=") {
                continue;
            }
            let stage = infer_stage(&detail);
            let entry = obj(vec![
                ("stage", PValue::Str(stage.clone())),
                ("reason_class", PValue::Str(reason_class(&detail))),
                (
                    "caps",
                    PValue::Arr(
                        overlay_caps_for_refusal(&stage, &detail)
                            .into_iter()
                            .map(PValue::Str)
                            .collect(),
                    ),
                ),
                ("source", PValue::str(rel)),
                ("field", PValue::Str(format!("rows[{index}].detail"))),
                ("line", PValue::Int(*line)),
                ("reason", PValue::Str(detail.clone())),
                ("stage_inferred", PValue::Bool(true)),
            ]);
            candidates.entry(task).or_default().push((priority, entry));
        }
    }
    let reserve3_path = root.join(RESERVE3_RESULT_REL);
    let doc = read_json(&reserve3_path)?;
    let emission = doc.get("emission").cloned().unwrap_or_else(|| obj(vec![]));
    let refusal_line = emission
        .get("refusal_line")
        .cloned()
        .unwrap_or(PValue::Null);
    let task_val = doc.get("task").cloned().unwrap_or(PValue::Null);
    let raw = guarded_read(&reserve3_path)?;
    source_records.push(obj(vec![
        ("path", PValue::str(RESERVE3_RESULT_REL)),
        ("sha256", PValue::Str(sha256_bytes(&raw))),
        ("rows", PValue::Int(if truthy(&task_val) { 1 } else { 0 })),
        ("kind", PValue::str("reserve_run_result")),
    ]));
    if truthy(&task_val) && truthy(&refusal_line) && doc.get_str("outcome_class") == Some("refused")
    {
        let task = pv_str(&task_val);
        let line_text = pv_str(&refusal_line);
        let stage = infer_stage(&line_text);
        let line = json_field_line(&reserve3_path, &task, "refusal_line")?;
        let entry = obj(vec![
            ("stage", PValue::Str(stage.clone())),
            ("reason_class", PValue::Str(reason_class(&line_text))),
            (
                "caps",
                PValue::Arr(
                    overlay_caps_for_refusal(&stage, &line_text)
                        .into_iter()
                        .map(PValue::Str)
                        .collect(),
                ),
            ),
            ("source", PValue::str(RESERVE3_RESULT_REL)),
            ("field", PValue::str("emission.refusal_line")),
            ("line", PValue::Int(line)),
            ("reason", PValue::Str(line_text)),
            ("stage_inferred", PValue::Bool(true)),
        ]);
        candidates.entry(task).or_default().push((98, entry));
    }
    let mut overlay: BTreeMap<String, PValue> = BTreeMap::new();
    for (task, list) in candidates {
        let mut ranked = list;
        ranked.sort_by(|a, b| {
            b.0.cmp(&a.0).then(
                a.1.get_str("source")
                    .unwrap_or("")
                    .cmp(b.1.get_str("source").unwrap_or("")),
            )
        });
        let chosen = &ranked[0].1;
        overlay.insert(
            task,
            obj(vec![
                (
                    "stage",
                    chosen.get("stage").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "reason_class",
                    chosen.get("reason_class").cloned().unwrap_or(PValue::Null),
                ),
                ("caps", chosen.get("caps").cloned().unwrap_or(PValue::Null)),
                (
                    "source",
                    chosen.get("source").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "field",
                    chosen.get("field").cloned().unwrap_or(PValue::Null),
                ),
                ("line", chosen.get("line").cloned().unwrap_or(PValue::Null)),
                (
                    "reason",
                    chosen.get("reason").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "stage_inferred",
                    chosen
                        .get("stage_inferred")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
            ]),
        );
    }
    Ok((overlay, obj(vec![("sources", PValue::Arr(source_records))])))
}

// Helper trait extension workaround: `PValue::new_stage` is not defined; use a
// local free function wrapper through the object below.
impl PValue {
    fn new_stage(stage: &str) -> PValue {
        PValue::Str(stage.to_string())
    }
}

struct CoverageData {
    rows: Vec<BTreeMap<String, String>>,
    unsupported: Vec<BTreeMap<String, String>>,
    accepted: Vec<BTreeMap<String, String>>,
    summary: PValue,
    emission_rows: Vec<BTreeMap<String, String>>,
}

fn load_coverage(root: &Path) -> Result<CoverageData, String> {
    let rows = csv_rows(&root.join(COVERAGE_REL))?;
    let summary = read_json(&root.join(SUMMARY_REL))?;
    let emission_rows = csv_rows(&root.join(EMISSION_REL))?;
    let mut status_counts: BTreeMap<String, i64> = BTreeMap::new();
    for row in &rows {
        inc(&mut status_counts, &get_str(row, "status"));
    }
    let unsupported: Vec<_> = rows
        .iter()
        .filter(|r| get_str(r, "status") == "unsupported")
        .cloned()
        .collect();
    let accepted: Vec<_> = rows
        .iter()
        .filter(|r| get_str(r, "status") == "official_accepted")
        .cloned()
        .collect();
    let require = |cond: bool, msg: &str| -> Result<(), String> {
        if cond {
            Ok(())
        } else {
            Err(msg.to_string())
        }
    };
    require(
        rows.len() as i64 == summary.get("total").and_then(PValue::as_i64).unwrap_or(-1),
        "coverage-summary.json total disagrees with coverage.csv",
    )?;
    require(
        *status_counts.get("official_accepted").unwrap_or(&0)
            == summary
                .get("official_accepted")
                .and_then(PValue::as_i64)
                .unwrap_or(-1),
        "coverage-summary.json official_accepted disagrees with coverage.csv",
    )?;
    require(
        *status_counts.get("unsupported").unwrap_or(&0)
            == summary
                .get("unsupported")
                .and_then(PValue::as_i64)
                .unwrap_or(-1),
        "coverage-summary.json unsupported disagrees with coverage.csv",
    )?;
    let mut archs: BTreeSet<String> = rows.iter().map(|r| get_str(r, "arch")).collect();
    for arch in std::mem::take(&mut archs) {
        let arch_rows: Vec<_> = rows.iter().filter(|r| get_str(r, "arch") == arch).collect();
        let acc = arch_rows
            .iter()
            .filter(|r| get_str(r, "status") == "official_accepted")
            .count() as i64;
        let uns = arch_rows
            .iter()
            .filter(|r| get_str(r, "status") == "unsupported")
            .count() as i64;
        let entry = summary
            .get("by_arch")
            .and_then(|b| b.get(&arch))
            .cloned()
            .unwrap_or_else(|| obj(vec![]));
        require(
            entry.get("accepted").and_then(PValue::as_i64) == Some(acc),
            &format!("coverage-summary.json by_arch.{arch}.accepted disagrees"),
        )?;
        require(
            entry.get("unsupported").and_then(PValue::as_i64) == Some(uns),
            &format!("coverage-summary.json by_arch.{arch}.unsupported disagrees"),
        )?;
    }
    let emission_tasks: BTreeSet<String> =
        emission_rows.iter().map(|r| get_str(r, "task")).collect();
    let accepted_tasks: BTreeSet<String> = accepted.iter().map(|r| get_str(r, "task")).collect();
    require(
        emission_rows.len() == accepted.len(),
        "current-emission.csv row count disagrees with accepted rows",
    )?;
    require(
        emission_tasks == accepted_tasks,
        "current-emission.csv task set disagrees with accepted rows",
    )?;
    Ok(CoverageData {
        rows,
        unsupported,
        accepted,
        summary,
        emission_rows,
    })
}

fn load_population_metadata(root: &Path) -> Result<BTreeMap<String, PValue>, String> {
    let mut metadata: BTreeMap<String, PValue> = BTreeMap::new();
    for rel in POPULATION_FILES_ALL {
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!("missing input file: {}", path.display()));
        }
        let is_json = rel.ends_with(".json");
        let doc: PValue = if is_json {
            read_json(&path)?
        } else {
            // represent CSV rows as an array of objects
            PValue::Arr(
                csv_rows(&path)?
                    .into_iter()
                    .map(|row| {
                        PValue::Obj(row.into_iter().map(|(k, v)| (k, PValue::Str(v))).collect())
                    })
                    .collect(),
            )
        };
        let raw = guarded_read(&path)?;
        let mut entry = obj(vec![
            ("sha256", PValue::Str(sha256_bytes(&raw))),
            ("kind", PValue::str(if is_json { "json" } else { "csv" })),
        ]);
        let file_name = Path::new(rel)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if rel == "research/axis-a/sealed-reserve.json" {
            let tasks = doc
                .get("tasks")
                .and_then(PValue::as_arr)
                .map(|a| a.len())
                .unwrap_or(0);
            entry.set(
                "summary",
                obj(vec![
                    (
                        "declared_size",
                        doc.get("size").cloned().unwrap_or(PValue::Null),
                    ),
                    ("task_count", PValue::Int(tasks as i64)),
                    ("schema", doc.get("schema").cloned().unwrap_or(PValue::Null)),
                    (
                        "generated_for",
                        doc.get("generated_for").cloned().unwrap_or(PValue::Null),
                    ),
                ]),
            );
        } else if rel == "research/axis-a/sealed-reserve-spent.json" {
            let spent = doc.get("spent").cloned().unwrap_or_else(|| obj(vec![]));
            let spent_count = if spent.as_obj().is_some() {
                PValue::Int(spent.as_obj().unwrap().len() as i64)
            } else {
                doc.get("spent_count").cloned().unwrap_or(PValue::Null)
            };
            entry.set(
                "summary",
                obj(vec![
                    (
                        "active_size",
                        doc.get("active_size").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "original_size",
                        doc.get("original_size").cloned().unwrap_or(PValue::Null),
                    ),
                    ("spent_count", spent_count),
                ]),
            );
        } else if file_name.starts_with("reserve-populations") && is_json {
            let rows: Vec<PValue> = doc
                .get("rows")
                .and_then(PValue::as_arr)
                .map(|a| a.to_vec())
                .unwrap_or_default();
            let mut summary = obj(vec![
                ("schema", doc.get("schema").cloned().unwrap_or(PValue::Null)),
                (
                    "generated_for",
                    doc.get("generated_for").cloned().unwrap_or(PValue::Null),
                ),
                ("counts", doc.get("counts").cloned().unwrap_or(PValue::Null)),
            ]);
            if !rows.is_empty() {
                let mut assigned: BTreeMap<String, i64> = BTreeMap::new();
                let mut shapes: BTreeMap<String, i64> = BTreeMap::new();
                for r in &rows {
                    inc(
                        &mut assigned,
                        &pv_str(r.get("assigned_population").unwrap_or(&PValue::str("")))
                            .if_empty_default(),
                    );
                    // NB: str(r.get("assigned_population", "")) when missing -> "".
                    let _ = r;
                }
                // recompute correctly with row.get default ""
                assigned.clear();
                shapes.clear();
                for r in &rows {
                    let a = r.get("assigned_population").map(pv_str).unwrap_or_default();
                    let s = r.get("query_shape_class").map(pv_str).unwrap_or_default();
                    inc(&mut assigned, &a);
                    inc(&mut shapes, &s);
                }
                summary.set("assigned_population_counts", counts_obj(&assigned));
                summary.set("query_shape_class_counts", counts_obj(&shapes));
            }
            if let Some(v) = doc.get("v4_eligible_ids_sorted") {
                let count = v.as_arr().map(|a| a.len()).unwrap_or(0);
                summary.set("v4_eligible_count", PValue::Int(count as i64));
            }
            if let Some(counts) = doc.get("counts") {
                if let Some(v) = counts.get("v4_eligible") {
                    summary.set("v4_eligible_count", v.clone());
                }
            }
            entry.set("summary", summary);
        } else if rel == "research/experiments/xcii678/reserve-classification.json" {
            entry.set(
                "summary",
                obj(vec![
                    ("schema", doc.get("schema").cloned().unwrap_or(PValue::Null)),
                    (
                        "generated_for",
                        doc.get("generated_for").cloned().unwrap_or(PValue::Null),
                    ),
                    ("counts", doc.get("counts").cloned().unwrap_or(PValue::Null)),
                    (
                        "classes",
                        doc.get("classes").cloned().unwrap_or(PValue::Null),
                    ),
                ]),
            );
        } else if rel == "research/axis-a/reserve-target-contracts-v4.json" {
            entry.set(
                "summary",
                obj(vec![
                    ("schema", doc.get("schema").cloned().unwrap_or(PValue::Null)),
                    (
                        "generated_for",
                        doc.get("generated_for").cloned().unwrap_or(PValue::Null),
                    ),
                    ("counts", doc.get("counts").cloned().unwrap_or(PValue::Null)),
                ]),
            );
        } else if rel == "research/axis-a/construction-exposure.json" {
            entry.set(
                "summary",
                obj(vec![
                    ("schema", doc.get("schema").cloned().unwrap_or(PValue::Null)),
                    (
                        "summary",
                        doc.get("summary").cloned().unwrap_or(PValue::Null),
                    ),
                    ("ruling", doc.get("ruling").cloned().unwrap_or(PValue::Null)),
                ]),
            );
        } else if rel == "research/axis-a/disclosed-development-allowlist.json" {
            let spent = doc.get("spent").cloned().unwrap_or_else(|| obj(vec![]));
            let spent_count = if spent.as_obj().is_some() {
                PValue::Int(spent.as_obj().unwrap().len() as i64)
            } else {
                PValue::Null
            };
            entry.set("summary", obj(vec![("spent_count", spent_count)]));
        } else if rel == "research/axis-a/evidence-refusals.csv" {
            let rows = doc.as_arr().map(|a| a.to_vec()).unwrap_or_default();
            let mut classes: BTreeMap<String, i64> = BTreeMap::new();
            let mut dispositions: BTreeMap<String, i64> = BTreeMap::new();
            for r in &rows {
                inc(
                    &mut classes,
                    &r.get("class").map(pv_str).unwrap_or_default(),
                );
                inc(
                    &mut dispositions,
                    &r.get("disposition").map(pv_str).unwrap_or_default(),
                );
            }
            entry.set(
                "summary",
                obj(vec![
                    ("rows", PValue::Int(rows.len() as i64)),
                    ("class_counts", counts_obj(&classes)),
                    ("disposition_counts", counts_obj(&dispositions)),
                ]),
            );
        } else if rel == "research/axis-a/evidence-record-completeness.json" {
            entry.set(
                "summary",
                obj(vec![
                    ("schema", doc.get("schema").cloned().unwrap_or(PValue::Null)),
                    (
                        "summary",
                        doc.get("summary").cloned().unwrap_or(PValue::Null),
                    ),
                ]),
            );
        } else if rel == "research/sealed/reserve2/sealed-results.csv" {
            let rows = doc.as_arr().map(|a| a.to_vec()).unwrap_or_default();
            let mut outcomes: BTreeMap<String, i64> = BTreeMap::new();
            for r in &rows {
                inc(
                    &mut outcomes,
                    &r.get("observed_outcome").map(pv_str).unwrap_or_default(),
                );
            }
            entry.set(
                "summary",
                obj(vec![
                    ("rows", PValue::Int(rows.len() as i64)),
                    ("outcome_counts", counts_obj(&outcomes)),
                ]),
            );
        } else if rel == RESERVE3_RESULT_REL {
            entry.set(
                "summary",
                obj(vec![
                    ("task", doc.get("task").cloned().unwrap_or(PValue::Null)),
                    (
                        "outcome_class",
                        doc.get("outcome_class").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "admission",
                        doc.get("admission").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "coverage_claim",
                        doc.get("coverage_claim").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "kernel_verdict",
                        doc.get("kernel_verdict").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "proof_exposure_log_lines",
                        doc.get("proof_exposure_log_lines")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                ]),
            );
        }
        metadata.insert(rel.to_string(), entry);
    }
    Ok(metadata)
}

trait IfEmptyDefault {
    fn if_empty_default(self) -> String;
}
impl IfEmptyDefault for String {
    fn if_empty_default(self) -> String {
        self
    }
}

fn auxiliary_blockers(population_metadata: &BTreeMap<String, PValue>) -> Result<PValue, String> {
    let empty = obj(vec![]);
    let ev_ref = population_metadata
        .get("research/axis-a/evidence-refusals.csv")
        .and_then(|v| v.get("summary"))
        .unwrap_or(&empty);
    let completeness_full = population_metadata
        .get("research/axis-a/evidence-record-completeness.json")
        .and_then(|v| v.get("summary"))
        .unwrap_or(&empty);
    let completeness = completeness_full
        .get("summary")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    let gaps = completeness
        .get("gap_counts_by_component")
        .and_then(PValue::as_obj)
        .map(|o| o.to_vec())
        .unwrap_or_default();
    let mut aux_caps: BTreeMap<String, i64> = BTreeMap::new();
    let rows = ev_ref.get("rows").and_then(PValue::as_i64).unwrap_or(0);
    *aux_caps.entry("evidence_admission".into()).or_insert(0) += rows;
    let component_to_cap = |component: &str| -> &'static str {
        match component {
            "certificate" => "certificate_construction",
            "kernel" => "kernel_closure",
            _ => "evidence_admission",
        }
    };
    let mut gap_sorted: Vec<&(String, PValue)> = gaps.iter().collect();
    gap_sorted.sort_by(|a, b| a.0.cmp(&b.0));
    for (component, count) in &gap_sorted {
        let cap = component_to_cap(component);
        *aux_caps.entry(cap.to_string()).or_insert(0) += count.as_i64().unwrap_or(0);
    }
    let mut component_map: Vec<(String, PValue)> = gap_sorted
        .iter()
        .map(|(component, _)| (component.clone(), PValue::str(component_to_cap(component))))
        .collect();
    component_map.sort_by(|a, b| a.0.cmp(&b.0));
    let mut by_cap: Vec<(String, PValue)> = capability_order()
        .iter()
        .map(|cap| {
            (
                (*cap).to_string(),
                PValue::Int(*aux_caps.get(*cap).unwrap_or(&0)),
            )
        })
        .collect();
    Ok(obj(vec![
        (
            "label",
            PValue::str("auxiliary_public_evidence_blockers_not_unsupported_ledger"),
        ),
        (
            "evidence_refusals",
            obj(vec![
                ("rows", PValue::Int(rows)),
                (
                    "class_counts",
                    ev_ref
                        .get("class_counts")
                        .cloned()
                        .unwrap_or_else(|| obj(vec![])),
                ),
                (
                    "disposition_counts",
                    ev_ref
                        .get("disposition_counts")
                        .cloned()
                        .unwrap_or_else(|| obj(vec![])),
                ),
                ("mapped_capability", PValue::str("evidence_admission")),
            ]),
        ),
        (
            "evidence_record_completeness",
            obj(vec![
                (
                    "rows",
                    completeness.get("rows").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "gap_rows",
                    completeness
                        .get("gap_rows")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "gaps",
                    completeness.get("gaps").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "gap_counts_by_component",
                    completeness
                        .get("gap_counts_by_component")
                        .cloned()
                        .unwrap_or_else(|| obj(vec![])),
                ),
                ("component_to_capability", PValue::Obj(component_map)),
            ]),
        ),
        ("auxiliary_blockers_by_capability", PValue::Obj(by_cap)),
    ]))
}

fn primitive_mapping_rules_pv() -> PValue {
    let rules: [(&str, &str, &str, &[&str]); 9] = [
        ("rule_conditional_select_ops", "conditional_correction_bounds", "op/family indicates conditional add/sub/negate, select, normalize, bitfield or mux correction.", &["op", "family", "refusal.reason_signature"]),
        ("rule_affine_ops", "affine_inequality_closure", "op/family indicates affine, exact-division, comparison or table/copy bounds.", &["op", "family", "refusal.reason_signature"]),
        ("rule_nonword_modulus", "nonword_aligned_modulus_folding", "public modulus definition has bit_length % 64 != 0 and its public symbol appears in op/family or refusal operands.", &["op", "family", "public-modulus-definitions.json", "refusal.reason_signature"]),
        ("rule_limb_or_lane_structure", "weighted_limb_bounds", "op/family is product/modular/curve/PQ or family encodes limb/lane/width structure.", &["op", "family"]),
        ("rule_nonlinear_product_ops", "nonlinear_product_envelopes", "op performs multiplication/squaring/composition/reduction with nonlinear product terms.", &["op", "family"]),
        ("rule_carry_chain_ops", "carry_chain_invariants", "op performs multi-limb addition/subtraction/carry-chain arithmetic.", &["op", "family"]),
        ("rule_quotient_reduction", "quotient_error_bounds", "modular_reduction is required or op/refusal signature indicates reduction, quotient, inverse, root or division.", &["missing_capabilities", "op", "family", "refusal.reason_signature"]),
        ("rule_inductive_range", "inductive_range_preservation", "invariant_synthesis is required or op/family/signature indicates loop, scalar, variable-length, recurrence or iterative phases.", &["missing_capabilities", "op", "family", "refusal.reason_signature"]),
        ("rule_fallback_core_bound", "affine_inequality_closure", "fallback core affine/range bound when no more specific primitive rule matched.", &["op", "family"]),
    ];
    PValue::Arr(
        rules
            .iter()
            .map(|(rule, primitive, description, fields)| {
                obj(vec![
                    ("rule", PValue::str(*rule)),
                    ("primitive", PValue::str(*primitive)),
                    ("description", PValue::str(*description)),
                    (
                        "source_fields",
                        PValue::Arr(fields.iter().map(|f| PValue::str(*f)).collect()),
                    ),
                ])
            })
            .collect(),
    )
}

fn heuristic_model_pv() -> PValue {
    let mut values: Vec<(String, PValue)> = Vec::new();
    for cap in capability_order() {
        values.push((cap.to_string(), PValue::Int(cap_spec(cap).unwrap().cost)));
    }
    obj(vec![
        ("formula", PValue::str("leverage(c) = sum_{t in blocked(c)} w_t * DeltaP_t(c) / estimated_cost(c)")),
        ("target_weight", obj(vec![
            ("symbol", PValue::str("w_t")),
            ("label", PValue::str("heuristic_uniform_not_measured")),
            ("value", PValue::Float(1.0)),
            ("rationale", PValue::str("Uniform target weight. No target value is estimated from protected membership, reserve shape class or benchmark outcome.")),
        ])),
        ("probability_delta", obj(vec![
            ("symbol", PValue::str("DeltaP_t(c)")),
            ("label", PValue::str("heuristic_equal_share_not_measured")),
            ("definition", PValue::str("1 / |missing_capabilities(t)| when c is in missing_capabilities(t), else 0")),
            ("rationale", PValue::str("Equal-share placeholder for the share of an obligation attributed to one of its missing capabilities; it is not a measured success probability or guarantee.")),
        ])),
        ("estimated_cost", obj(vec![
            ("label", PValue::str("heuristic_relative_cost_not_measured")),
            ("unit", PValue::str("relative_effort_units")),
            ("values", PValue::Obj(values)),
            ("rationale", PValue::str("Authored relative cost units; not seconds, sessions, memory or a measurement.")),
        ])),
    ])
}

pub fn build_report(root: &Path) -> Result<(PValue, PValue, BTreeMap<String, PValue>), String> {
    let missing_inputs: Vec<String> = input_files()
        .into_iter()
        .filter(|rel| !root.join(rel).is_file())
        .collect();
    if !missing_inputs.is_empty() {
        return Err(format!(
            "missing input files: {}",
            missing_inputs.join(", ")
        ));
    }
    let input_paths = collect_input_paths(root)?;
    let lattice_path = root.join(LATTICE_TOOL_REL);
    if !lattice_path.is_file() {
        return Err(format!("missing input file: {}", lattice_path.display()));
    }
    let coverage = load_coverage(root)?;
    let coverage_rows_by_task: BTreeMap<String, BTreeMap<String, String>> = coverage
        .rows
        .iter()
        .map(|r| (get_str(r, "task"), r.clone()))
        .collect();
    let mut coverage_lines: BTreeMap<String, i64> = BTreeMap::new();
    for (i, row) in coverage.rows.iter().enumerate() {
        let task = get_str(row, "task");
        if !task.is_empty() {
            coverage_lines.insert(task, (i + 2) as i64);
        }
    }
    let (overlay, overlay_meta) = load_refusal_overlay(root)?;
    let population_metadata = load_population_metadata(root)?;
    let auxiliary = auxiliary_blockers(&population_metadata)?;
    let public_moduli = load_public_moduli(root)?;
    let unsupported_tasks: BTreeSet<String> = coverage
        .unsupported
        .iter()
        .map(|r| get_str(r, "task"))
        .collect();
    let observation_evidence = load_observation_evidence(root, &unsupported_tasks)?;
    let construction = load_construction_records(root)?;
    let (level4, effective_costs) =
        load_level4_calibration(root, &coverage_rows_by_task, &construction)?;
    let nonword_symbols: Vec<String> = public_moduli
        .get("nonword_aligned_symbols")
        .and_then(PValue::as_arr)
        .map(|a| {
            a.iter()
                .filter_map(PValue::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    let mut input_digests: BTreeMap<String, PValue> = BTreeMap::new();
    for rel in &input_paths {
        let path = root.join(rel);
        let raw = guarded_read(&path)?;
        input_digests.insert(
            rel.clone(),
            obj(vec![
                ("sha256", PValue::Str(sha256_bytes(&raw))),
                ("bytes", PValue::Int(raw.len() as i64)),
            ]),
        );
    }
    let lattice_raw = guarded_read(&lattice_path)?;
    input_digests.insert(
        LATTICE_TOOL_REL.to_string(),
        obj(vec![
            ("sha256", PValue::Str(sha256_bytes(&lattice_raw))),
            ("bytes", PValue::Int(lattice_raw.len() as i64)),
        ]),
    );

    let cap_order = capability_order();
    let prim_order = primitive_order();
    let mut capability_tasks: BTreeMap<String, Vec<String>> = cap_order
        .iter()
        .map(|c| (c.to_string(), Vec::new()))
        .collect();
    let mut capability_by_arch: BTreeMap<String, BTreeMap<String, i64>> = cap_order
        .iter()
        .map(|c| (c.to_string(), BTreeMap::new()))
        .collect();
    let mut capability_by_family: BTreeMap<String, BTreeMap<String, i64>> = cap_order
        .iter()
        .map(|c| (c.to_string(), BTreeMap::new()))
        .collect();
    let mut capability_by_op: BTreeMap<String, BTreeMap<String, i64>> = cap_order
        .iter()
        .map(|c| (c.to_string(), BTreeMap::new()))
        .collect();
    let mut primitive_tasks: BTreeMap<String, Vec<String>> = prim_order
        .iter()
        .map(|p| (p.to_string(), Vec::new()))
        .collect();
    let mut primitive_by_arch: BTreeMap<String, BTreeMap<String, i64>> = prim_order
        .iter()
        .map(|p| (p.to_string(), BTreeMap::new()))
        .collect();
    let mut primitive_by_family: BTreeMap<String, BTreeMap<String, i64>> = prim_order
        .iter()
        .map(|p| (p.to_string(), BTreeMap::new()))
        .collect();
    let mut primitive_by_op: BTreeMap<String, BTreeMap<String, i64>> = prim_order
        .iter()
        .map(|p| (p.to_string(), BTreeMap::new()))
        .collect();
    let mut family_counts: BTreeMap<String, FamilyEntry> = BTreeMap::new();
    let mut arch_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut refusal_overlay_stage_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut refusal_overlay_rows = 0i64;
    let mut diagnostic_failure_kind_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut diagnostic_parsed_shape_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut diagnostic_requested_token_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut parent_addition_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut diagnostic_rule_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut primitive_rule_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut diagnostic_primitive_rule_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut obligations_with_diagnostic_evidence = 0i64;
    let mut obligations_with_diagnostic_refinement = 0i64;
    let mut obligations_with_parent_additions = 0i64;
    let mut refinement_records_total = 0i64;
    let mut baseline_bound_obligations = 0i64;
    let mut refined_bound_obligations = 0i64;
    let mut fallback_obligations = 0i64;
    let mut obligations: Vec<PValue> = Vec::new();

    let mut unsupported_sorted = coverage.unsupported.clone();
    unsupported_sorted.sort_by(|a, b| get_str(a, "task").cmp(&get_str(b, "task")));
    for row in &unsupported_sorted {
        let task = get_str(row, "task");
        let arch = get_str(row, "arch");
        let op = get_str(row, "op");
        let family = get_str(row, "family");
        let family_key = if family.is_empty() {
            "(unassigned)".to_string()
        } else {
            family.clone()
        };
        let legacy_caps: BTreeSet<String> =
            crate::tools::coverage_lattice::capabilities_for(&op, &family)
                .map_err(|e| format!("{task}: {e}"))?
                .into_iter()
                .collect();
        let map = legacy_to_frontier();
        let mut unknown_legacy: Vec<String> = legacy_caps
            .iter()
            .filter(|c| !map.iter().any(|(k, _)| k == &c.as_str()))
            .cloned()
            .collect();
        unknown_legacy.sort();
        if !unknown_legacy.is_empty() {
            return Err(format!(
                "{task}: unmapped legacy capability {unknown_legacy:?}"
            ));
        }
        if legacy_caps.is_empty() {
            return Err(format!("{task}: empty legacy capability set"));
        }
        let mut derived: Vec<String> = legacy_caps
            .iter()
            .map(|c| {
                map.iter()
                    .find(|(k, _)| *k == c.as_str())
                    .unwrap()
                    .1
                    .to_string()
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        derived.sort_by_key(|c| cap_index(c).unwrap_or(usize::MAX));
        let overlay_entry = overlay.get(&task).cloned();
        let mut overlay_caps: Vec<String> = Vec::new();
        let signature: Option<StructuralSignature>;
        if let Some(entry) = &overlay_entry {
            overlay_caps = entry
                .get("caps")
                .and_then(PValue::as_arr)
                .map(|a| {
                    a.iter()
                        .filter_map(PValue::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            refusal_overlay_rows += 1;
            inc(
                &mut refusal_overlay_stage_counts,
                entry.get_str("stage").unwrap_or("unknown"),
            );
            signature = Some(extract_structural_signature(
                entry.get_str("stage").unwrap_or("unknown"),
                entry.get_str("reason_class").unwrap_or("other"),
                entry.get_str("reason").unwrap_or(""),
                entry.get_str("source").unwrap_or(""),
                entry.get_str("field").unwrap_or(""),
                entry.get("line").and_then(PValue::as_i64).unwrap_or(0),
                entry.get("stage_inferred").map(truthy).unwrap_or(false),
            )?);
        } else {
            signature = None;
        }
        let combined: Vec<String> = derived
            .iter()
            .cloned()
            .chain(overlay_caps.iter().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let mut combined: Vec<String> = combined;
        combined.sort_by_key(|c| cap_index(c).unwrap_or(usize::MAX));
        if combined.is_empty() {
            return Err(format!("{task}: no missing capability classified"));
        }
        let mut unknown_frontier: Vec<String> = combined
            .iter()
            .filter(|c| cap_spec(c).is_none())
            .cloned()
            .collect();
        unknown_frontier.sort();
        if !unknown_frontier.is_empty() {
            return Err(format!(
                "{task}: unknown frontier capability {unknown_frontier:?}"
            ));
        }
        let mut refinement_provenance: Vec<PValue> = Vec::new();
        let additions = diagnostic_parent_additions(signature.as_ref());
        let mut refined_parent: BTreeSet<String> = combined.iter().cloned().collect();
        if let Some(sig) = &signature {
            obligations_with_diagnostic_evidence += 1;
            inc(&mut diagnostic_failure_kind_counts, &sig.failure_kind);
            if let Some(shape) = &sig.parsed_shape {
                inc(&mut diagnostic_parsed_shape_counts, shape);
            }
            for token in &sig.requested_tokens {
                inc(&mut diagnostic_requested_token_counts, token);
            }
            refinement_provenance.push(obj(vec![
                (
                    "target",
                    obj(vec![("kind", PValue::str("diagnostic_signature"))]),
                ),
                ("rule", PValue::str("diagnostic_signature_extraction")),
                ("source", sig.source.clone()),
            ]));
        }
        for (cap, rule) in &additions {
            if !refined_parent.contains(cap) {
                refined_parent.insert(cap.clone());
                *parent_addition_counts.entry(cap.clone()).or_insert(0) += 1;
                *diagnostic_rule_counts.entry(rule.clone()).or_insert(0) += 1;
                obligations_with_parent_additions += 1;
                refinement_provenance.push(obj(vec![
                    (
                        "target",
                        obj(vec![
                            ("kind", PValue::str("parent_capability")),
                            ("capability", PValue::str(cap.clone())),
                        ]),
                    ),
                    ("rule", PValue::str(rule.clone())),
                    ("source", signature.as_ref().unwrap().source.clone()),
                ]));
            }
        }
        let mut refined_parent_sorted: Vec<String> = refined_parent.into_iter().collect();
        refined_parent_sorted.sort_by_key(|c| cap_index(c).unwrap_or(usize::MAX));
        if combined.iter().any(|c| c == "bound_derivation") {
            baseline_bound_obligations += 1;
        }
        if refined_parent_sorted
            .iter()
            .any(|c| c == "bound_derivation")
        {
            refined_bound_obligations += 1;
        }
        let mut primitives: Vec<String> = Vec::new();
        let mut decomposition_rules: Vec<String> = Vec::new();
        if refined_parent_sorted
            .iter()
            .any(|c| c == "bound_derivation")
        {
            let caps_set: BTreeSet<String> = refined_parent_sorted.iter().cloned().collect();
            let selection = select_bound_primitives(
                &op,
                &family,
                &caps_set,
                signature.as_ref(),
                &nonword_symbols,
            )?;
            primitives = selection.primitives;
            let cov_line = coverage_lines
                .get(&task)
                .copied()
                .ok_or_else(|| format!("{task}: missing coverage provenance line"))?;
            let coverage_source = obj(vec![
                ("path", PValue::str(COVERAGE_REL)),
                ("field", PValue::str("op,family")),
                ("line", PValue::Int(cov_line)),
            ]);
            for (rule, prim) in &selection.metadata_rules {
                decomposition_rules.push(rule.clone());
                inc(&mut primitive_rule_counts, rule);
                refinement_provenance.push(obj(vec![
                    (
                        "target",
                        obj(vec![
                            ("kind", PValue::str("primitive")),
                            ("capability", PValue::str("bound_derivation")),
                            ("primitive", PValue::str(prim.clone())),
                        ]),
                    ),
                    ("rule", PValue::str(rule.clone())),
                    ("source", coverage_source.clone()),
                ]));
            }
            for (rule, prim) in &selection.diagnostic_rules {
                decomposition_rules.push(rule.clone());
                inc(&mut diagnostic_primitive_rule_counts, rule);
                let src = signature
                    .as_ref()
                    .ok_or_else(|| format!("{task}: diagnostic rule without signature"))?
                    .source
                    .clone();
                refinement_provenance.push(obj(vec![
                    (
                        "target",
                        obj(vec![
                            ("kind", PValue::str("primitive")),
                            ("capability", PValue::str("bound_derivation")),
                            ("primitive", PValue::str(prim.clone())),
                        ]),
                    ),
                    ("rule", PValue::str(rule.clone())),
                    ("source", src),
                ]));
            }
            if primitives.is_empty() {
                return Err(format!(
                    "{task}: bound_derivation has no primitive sub-capabilities"
                ));
            }
            if decomposition_rules
                .iter()
                .any(|r| r == "rule_fallback_core_bound")
            {
                fallback_obligations += 1;
            }
            for prim in &primitives {
                primitive_tasks.get_mut(prim).unwrap().push(task.clone());
                *primitive_by_arch
                    .get_mut(prim)
                    .unwrap()
                    .entry(arch.clone())
                    .or_insert(0) += 1;
                *primitive_by_family
                    .get_mut(prim)
                    .unwrap()
                    .entry(family_key.clone())
                    .or_insert(0) += 1;
                *primitive_by_op
                    .get_mut(prim)
                    .unwrap()
                    .entry(op.clone())
                    .or_insert(0) += 1;
            }
        }
        if signature.is_some() && !refinement_provenance.is_empty() {
            obligations_with_diagnostic_refinement += 1;
        }
        refinement_records_total += refinement_provenance.len() as i64;
        let share = Frac::new(1, combined.len() as i128);
        for cap in &combined {
            capability_tasks.get_mut(cap).unwrap().push(task.clone());
            *capability_by_arch
                .get_mut(cap)
                .unwrap()
                .entry(arch.clone())
                .or_insert(0) += 1;
            *capability_by_family
                .get_mut(cap)
                .unwrap()
                .entry(family_key.clone())
                .or_insert(0) += 1;
            *capability_by_op
                .get_mut(cap)
                .unwrap()
                .entry(op.clone())
                .or_insert(0) += 1;
        }
        *arch_counts.entry(arch.clone()).or_insert(0) += 1;
        let fe = family_counts
            .entry(family_key.clone())
            .or_insert_with(|| FamilyEntry {
                obligations: 0,
                by_arch: BTreeMap::new(),
                by_capability: BTreeMap::new(),
            });
        fe.obligations += 1;
        *fe.by_arch.entry(arch.clone()).or_insert(0) += 1;
        for cap in &combined {
            *fe.by_capability.entry(cap.clone()).or_insert(0) += 1;
        }
        let refusal_overlay = match &overlay_entry {
            Some(entry) => obj(vec![
                ("stage", entry.get("stage").cloned().unwrap_or(PValue::Null)),
                (
                    "reason_class",
                    entry.get("reason_class").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "capabilities",
                    PValue::Arr(overlay_caps.iter().cloned().map(PValue::Str).collect()),
                ),
                (
                    "source",
                    entry.get("source").cloned().unwrap_or(PValue::Null),
                ),
            ]),
            None => PValue::Null,
        };
        let mut rules_sorted = decomposition_rules.clone();
        rules_sorted.sort();
        rules_sorted.dedup();
        obligations.push(obj(vec![
            ("task", PValue::Str(task)),
            ("arch", PValue::Str(arch)),
            ("op", PValue::Str(op)),
            ("family", PValue::Str(family)),
            (
                "missing_capabilities",
                PValue::Arr(combined.iter().cloned().map(PValue::Str).collect()),
            ),
            (
                "derived_capabilities",
                PValue::Arr(derived.iter().cloned().map(PValue::Str).collect()),
            ),
            ("refusal_overlay", refusal_overlay),
            (
                "refined_parent_capabilities",
                PValue::Arr(
                    refined_parent_sorted
                        .iter()
                        .cloned()
                        .map(PValue::Str)
                        .collect(),
                ),
            ),
            (
                "bound_derivation_primitives",
                PValue::Arr(primitives.iter().cloned().map(PValue::Str).collect()),
            ),
            (
                "decomposition_rules",
                PValue::Arr(rules_sorted.into_iter().map(PValue::Str).collect()),
            ),
            (
                "diagnostic_evidence",
                signature
                    .as_ref()
                    .map(|s| s.value.clone())
                    .unwrap_or(PValue::Null),
            ),
            ("refinement_provenance", PValue::Arr(refinement_provenance)),
            ("heuristic_probability_share", q6_pv(share)),
        ]));
    }

    if obligations
        .iter()
        .map(|o| o.get_str("task").unwrap_or("").to_string())
        .collect::<BTreeSet<_>>()
        .len()
        != obligations.len()
    {
        return Err("duplicate obligation task id in frontier".to_string());
    }
    if coverage.unsupported.len() != obligations.len() {
        return Err("not every unsupported obligation classified".to_string());
    }
    if baseline_bound_obligations != capability_tasks["bound_derivation"].len() as i64 {
        return Err("bound_derivation baseline rollup disagrees".to_string());
    }
    let mut primitive_union: BTreeSet<String> = BTreeSet::new();
    for p in &prim_order {
        for t in &primitive_tasks[*p] {
            primitive_union.insert(t.clone());
        }
    }
    let refined_bound_tasks: BTreeSet<String> = obligations
        .iter()
        .filter(|o| {
            o.get("refined_parent_capabilities")
                .and_then(PValue::as_arr)
                .map(|a| a.iter().any(|c| c.as_str() == Some("bound_derivation")))
                .unwrap_or(false)
        })
        .map(|o| o.get_str("task").unwrap_or("").to_string())
        .collect();
    if primitive_union != refined_bound_tasks {
        return Err(
            "primitive rollup does not match refined bound_derivation obligations".to_string(),
        );
    }
    // The remaining sections are appended below in build_report_rest.
    build_report_rest(
        root,
        coverage,
        input_digests,
        obligations,
        capability_tasks,
        capability_by_arch,
        capability_by_family,
        capability_by_op,
        primitive_tasks,
        primitive_by_arch,
        primitive_by_family,
        primitive_by_op,
        family_counts,
        arch_counts,
        refusal_overlay_rows,
        refusal_overlay_stage_counts,
        diagnostic_failure_kind_counts,
        diagnostic_parsed_shape_counts,
        diagnostic_requested_token_counts,
        parent_addition_counts,
        diagnostic_rule_counts,
        primitive_rule_counts,
        diagnostic_primitive_rule_counts,
        obligations_with_diagnostic_evidence,
        obligations_with_diagnostic_refinement,
        obligations_with_parent_additions,
        refinement_records_total,
        baseline_bound_obligations,
        refined_bound_obligations,
        fallback_obligations,
        primitive_union,
        refined_bound_tasks,
        overlay_meta,
        observation_evidence,
        construction,
        population_metadata,
        auxiliary,
        public_moduli,
        level4,
        effective_costs,
    )
}

struct FamilyEntry {
    obligations: i64,
    by_arch: BTreeMap<String, i64>,
    by_capability: BTreeMap<String, i64>,
}

#[allow(clippy::too_many_arguments)]
fn build_report_rest(
    root: &Path,
    coverage: CoverageData,
    input_digests: BTreeMap<String, PValue>,
    obligations: Vec<PValue>,
    capability_tasks: BTreeMap<String, Vec<String>>,
    capability_by_arch: BTreeMap<String, BTreeMap<String, i64>>,
    capability_by_family: BTreeMap<String, BTreeMap<String, i64>>,
    capability_by_op: BTreeMap<String, BTreeMap<String, i64>>,
    primitive_tasks: BTreeMap<String, Vec<String>>,
    primitive_by_arch: BTreeMap<String, BTreeMap<String, i64>>,
    primitive_by_family: BTreeMap<String, BTreeMap<String, i64>>,
    primitive_by_op: BTreeMap<String, BTreeMap<String, i64>>,
    family_counts: BTreeMap<String, FamilyEntry>,
    arch_counts: BTreeMap<String, i64>,
    refusal_overlay_rows: i64,
    refusal_overlay_stage_counts: BTreeMap<String, i64>,
    diagnostic_failure_kind_counts: BTreeMap<String, i64>,
    diagnostic_parsed_shape_counts: BTreeMap<String, i64>,
    diagnostic_requested_token_counts: BTreeMap<String, i64>,
    parent_addition_counts: BTreeMap<String, i64>,
    diagnostic_rule_counts: BTreeMap<String, i64>,
    primitive_rule_counts: BTreeMap<String, i64>,
    diagnostic_primitive_rule_counts: BTreeMap<String, i64>,
    obligations_with_diagnostic_evidence: i64,
    obligations_with_diagnostic_refinement: i64,
    obligations_with_parent_additions: i64,
    refinement_records_total: i64,
    baseline_bound_obligations: i64,
    refined_bound_obligations: i64,
    fallback_obligations: i64,
    primitive_union: BTreeSet<String>,
    refined_bound_tasks: BTreeSet<String>,
    overlay_meta: PValue,
    observation_evidence: PValue,
    construction: ConstructionData,
    population_metadata: BTreeMap<String, PValue>,
    auxiliary: PValue,
    public_moduli: PValue,
    level4: PValue,
    effective_costs: BTreeMap<String, Frac>,
) -> Result<(PValue, PValue, BTreeMap<String, PValue>), String> {
    let cap_order = capability_order();
    let prim_order = primitive_order();
    let mut transitive_dependents: BTreeMap<String, BTreeSet<String>> = cap_order
        .iter()
        .map(|c| (c.to_string(), BTreeSet::new()))
        .collect();
    for dependent in &cap_order {
        for prereq in prerequisites(dependent) {
            if cap_spec(prereq).is_none() {
                return Err(format!("unknown prerequisite {prereq:?}"));
            }
            transitive_dependents
                .get_mut(*prereq)
                .unwrap()
                .insert((*dependent).to_string());
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for cap in &cap_order {
            let mut current: BTreeSet<String> = transitive_dependents[*cap].clone();
            let snapshot: Vec<String> = current.iter().cloned().collect();
            for dep in snapshot {
                if let Some(extra) = transitive_dependents.get(&dep) {
                    current.extend(extra.iter().cloned());
                }
            }
            if current != transitive_dependents[*cap] {
                transitive_dependents.insert((*cap).to_string(), current);
                changed = true;
            }
        }
    }
    struct LevEntry {
        value: PValue,
        score: Frac,
        direct: i64,
        cap: String,
    }
    let mut leverage_raw: Vec<LevEntry> = Vec::new();
    let aux_by_cap = auxiliary
        .get("auxiliary_blockers_by_capability")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    for cap in &cap_order {
        let direct_tasks = capability_tasks[*cap].clone();
        let direct_count = direct_tasks.len() as i64;
        let mut weighted_reach = Frac::int(0);
        for ob in &obligations {
            let missing: Vec<&str> = ob
                .get("missing_capabilities")
                .and_then(PValue::as_arr)
                .map(|a| a.iter().filter_map(PValue::as_str).collect())
                .unwrap_or_default();
            if missing.iter().any(|m| m == cap) {
                weighted_reach = weighted_reach.add(Frac::new(1, missing.len() as i128));
            }
        }
        let spec = cap_spec(cap).unwrap();
        let cost = spec.cost;
        let score = weighted_reach.div(Frac::int(cost));
        let mut transitive_tasks: BTreeSet<String> = direct_tasks.iter().cloned().collect();
        for dep in &transitive_dependents[*cap] {
            for t in &capability_tasks[dep] {
                transitive_tasks.insert(t.clone());
            }
        }
        let mut by_arch: Vec<(String, PValue)> = Vec::new();
        for arch in arch_counts.keys() {
            let n = capability_by_arch[*cap].get(arch).copied().unwrap_or(0);
            by_arch.push((arch.clone(), PValue::Int(n)));
        }
        let mut deps: Vec<String> = transitive_dependents[*cap].iter().cloned().collect();
        deps.sort_by_key(|c| cap_index(c).unwrap_or(usize::MAX));
        let mut labels = obj(vec![
            (
                "direct_blocked_obligations",
                PValue::str("measured_public_ledger_count"),
            ),
            ("weighted_reach", PValue::str("heuristic_not_measured")),
            ("estimated_cost", PValue::str("heuristic_not_measured")),
            ("leverage_score", PValue::str("heuristic_not_measured")),
            (
                "transitive_shared_obligations",
                PValue::str("declared_prerequisite_closure_not_measured"),
            ),
        ]);
        let _ = &mut labels;
        let entry = obj(vec![
            ("capability", PValue::str(*cap)),
            ("direct_blocked_obligations", PValue::Int(direct_count)),
            ("by_arch", PValue::Obj(by_arch)),
            (
                "distinct_families",
                PValue::Int(capability_by_family[*cap].len() as i64),
            ),
            (
                "distinct_ops",
                PValue::Int(capability_by_op[*cap].len() as i64),
            ),
            ("weighted_reach", q6_pv(weighted_reach)),
            ("estimated_cost", PValue::Int(cost)),
            ("leverage_score", q6_pv(score)),
            (
                "transitive_shared_obligations",
                PValue::Int(transitive_tasks.len() as i64),
            ),
            (
                "transitive_dependent_capabilities",
                PValue::Arr(deps.into_iter().map(PValue::Str).collect()),
            ),
            (
                "auxiliary_evidence_blockers",
                aux_by_cap.get(*cap).cloned().unwrap_or(PValue::Int(0)),
            ),
            ("labels", labels),
        ]);
        leverage_raw.push(LevEntry {
            value: entry,
            score,
            direct: direct_count,
            cap: (*cap).to_string(),
        });
    }
    leverage_raw.sort_by(|a, b| {
        b.score
            .cmp_frac(a.score)
            .then(b.direct.cmp(&a.direct))
            .then(a.cap.cmp(&b.cap))
    });
    let mut leverage_entries: Vec<PValue> = Vec::new();
    for (i, lev) in leverage_raw.into_iter().enumerate() {
        let mut v = lev.value;
        v.set("rank", PValue::Int((i + 1) as i64));
        leverage_entries.push(v);
    }

    let mut by_capability_counts: Vec<(String, PValue)> = Vec::new();
    for cap in &cap_order {
        let mut by_arch: Vec<(String, PValue)> = Vec::new();
        for arch in arch_counts.keys() {
            by_arch.push((
                arch.clone(),
                PValue::Int(capability_by_arch[*cap].get(arch).copied().unwrap_or(0)),
            ));
        }
        let mut fam_sorted: Vec<(String, i64)> = capability_by_family[*cap]
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        fam_sorted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let families_top: Vec<PValue> = fam_sorted
            .into_iter()
            .take(10)
            .map(|(family, count)| {
                obj(vec![
                    ("family", PValue::Str(family)),
                    ("obligations", PValue::Int(count)),
                ])
            })
            .collect();
        by_capability_counts.push((
            cap.to_string(),
            obj(vec![
                (
                    "obligations",
                    PValue::Int(capability_tasks[*cap].len() as i64),
                ),
                ("by_arch", PValue::Obj(by_arch)),
                (
                    "distinct_families",
                    PValue::Int(capability_by_family[*cap].len() as i64),
                ),
                (
                    "distinct_ops",
                    PValue::Int(capability_by_op[*cap].len() as i64),
                ),
                ("families_top", PValue::Arr(families_top)),
            ]),
        ));
    }
    let mut family_counts_out: Vec<(String, PValue)> = Vec::new();
    for (family, entry) in &family_counts {
        let by_cap: Vec<(String, PValue)> = cap_order
            .iter()
            .filter_map(|cap| {
                let n = entry.by_capability.get(*cap).copied().unwrap_or(0);
                if n != 0 {
                    Some(((*cap).to_string(), PValue::Int(n)))
                } else {
                    None
                }
            })
            .collect();
        let by_arch: Vec<(String, PValue)> = entry
            .by_arch
            .iter()
            .map(|(k, v)| (k.clone(), PValue::Int(*v)))
            .collect();
        family_counts_out.push((
            family.clone(),
            obj(vec![
                ("obligations", PValue::Int(entry.obligations)),
                ("by_arch", PValue::Obj(by_arch)),
                ("by_capability", PValue::Obj(by_cap)),
            ]),
        ));
    }
    let mut op_counts: BTreeMap<String, i64> = BTreeMap::new();
    for row in &coverage.unsupported {
        inc(&mut op_counts, &get_str(row, "op"));
    }
    let mut op_sorted: Vec<(String, i64)> = op_counts.into_iter().collect();
    op_sorted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let by_op: Vec<(String, PValue)> = op_sorted
        .into_iter()
        .map(|(k, v)| (k, PValue::Int(v)))
        .collect();
    let by_arch_capability: Vec<(String, PValue)> = arch_counts
        .keys()
        .map(|arch| {
            let caps: Vec<(String, PValue)> = cap_order
                .iter()
                .map(|cap| {
                    (
                        (*cap).to_string(),
                        PValue::Int(capability_by_arch[*cap].get(arch).copied().unwrap_or(0)),
                    )
                })
                .collect();
            (arch.clone(), PValue::Obj(caps))
        })
        .collect();

    let mut graph_edges: Vec<PValue> = Vec::new();
    for dependent in &cap_order {
        let mut prereqs: Vec<String> = prerequisites(dependent)
            .iter()
            .map(|s| s.to_string())
            .collect();
        prereqs.sort_by_key(|c| cap_index(c).unwrap_or(usize::MAX));
        for prereq in prereqs {
            graph_edges.push(obj(vec![
                ("from", PValue::Str(prereq)),
                ("to", PValue::str(*dependent)),
                ("kind", PValue::str("declared_prerequisite")),
                ("measured", PValue::Bool(false)),
                ("label", PValue::str("declared_not_measured")),
            ]));
        }
    }
    let mut capability_to_obligations: Vec<(String, PValue)> = Vec::new();
    let mut cap_ob_edges = 0i64;
    for cap in &cap_order {
        let mut tasks = capability_tasks[*cap].clone();
        tasks.sort();
        cap_ob_edges += tasks.len() as i64;
        capability_to_obligations.push((
            (*cap).to_string(),
            PValue::Arr(tasks.into_iter().map(PValue::Str).collect()),
        ));
    }
    let capability_nodes: Vec<PValue> = cap_order
        .iter()
        .map(|cap| {
            let spec = cap_spec(cap).unwrap();
            let mut prereqs: Vec<String> =
                prerequisites(cap).iter().map(|s| s.to_string()).collect();
            prereqs.sort_by_key(|c| cap_index(c).unwrap_or(usize::MAX));
            obj(vec![
                ("id", PValue::str(*cap)),
                ("kind", PValue::str("capability")),
                ("order", PValue::Int(spec.order)),
                ("description", PValue::str(spec.description)),
                ("heuristic_cost", PValue::Int(spec.cost)),
                (
                    "heuristic_cost_label",
                    PValue::str("heuristic_not_measured"),
                ),
                (
                    "prerequisites",
                    PValue::Arr(prereqs.into_iter().map(PValue::Str).collect()),
                ),
                (
                    "direct_blocked_obligations",
                    PValue::Int(capability_tasks[*cap].len() as i64),
                ),
                (
                    "auxiliary_evidence_blockers",
                    aux_by_cap.get(*cap).cloned().unwrap_or(PValue::Int(0)),
                ),
            ])
        })
        .collect();
    let mut graph_document = obj(vec![
        ("schema", PValue::str(GRAPH_SCHEMA)),
        ("task", PValue::str(TASK)),
        ("label", PValue::str(GRAPH_LABEL)),
        ("measured", PValue::Bool(false)),
        ("note", PValue::str("Declared and heuristic capability dependency graph over public ledger metadata; not a causal graph, not a proof of closability.")),
        ("capability_nodes", PValue::Arr(capability_nodes)),
        ("edges", PValue::Arr(graph_edges.clone())),
        ("capability_to_obligations", PValue::Obj(capability_to_obligations)),
        ("counts", obj(vec![
            ("capability_nodes", PValue::Int(cap_order.len() as i64)),
            ("capability_dependency_edges", PValue::Int(graph_edges.len() as i64)),
            ("obligation_nodes", PValue::Int(obligations.len() as i64)),
            ("capability_obligation_edges", PValue::Int(cap_ob_edges)),
        ])),
    ]);
    let mut primitive_to_obligations: Vec<(String, PValue)> = Vec::new();
    let mut prim_ob_edges = 0i64;
    let mut primitive_counts_by_name: Vec<(String, PValue)> = Vec::new();
    for prim in &prim_order {
        let mut tasks = primitive_tasks[*prim].clone();
        tasks.sort();
        prim_ob_edges += tasks.len() as i64;
        primitive_to_obligations.push((
            (*prim).to_string(),
            PValue::Arr(tasks.into_iter().map(PValue::Str).collect()),
        ));
        let mut by_arch: Vec<(String, PValue)> = Vec::new();
        for arch in arch_counts.keys() {
            by_arch.push((
                arch.clone(),
                PValue::Int(primitive_by_arch[*prim].get(arch).copied().unwrap_or(0)),
            ));
        }
        let mut fam_sorted: Vec<(String, i64)> = primitive_by_family[*prim]
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        fam_sorted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let families_top: Vec<PValue> = fam_sorted
            .into_iter()
            .take(10)
            .map(|(family, count)| {
                obj(vec![
                    ("family", PValue::Str(family)),
                    ("obligations", PValue::Int(count)),
                ])
            })
            .collect();
        primitive_counts_by_name.push((
            (*prim).to_string(),
            obj(vec![
                (
                    "obligations",
                    PValue::Int(primitive_tasks[*prim].len() as i64),
                ),
                ("by_arch", PValue::Obj(by_arch)),
                (
                    "distinct_families",
                    PValue::Int(primitive_by_family[*prim].len() as i64),
                ),
                (
                    "distinct_ops",
                    PValue::Int(primitive_by_op[*prim].len() as i64),
                ),
                ("families_top", PValue::Arr(families_top)),
            ]),
        ));
    }
    let primitive_nodes: Vec<PValue> = prim_order
        .iter()
        .map(|prim| {
            let spec = primitive_spec(prim).unwrap();
            obj(vec![
                ("id", PValue::str(*prim)),
                ("kind", PValue::str("primitive_capability")),
                ("parent", PValue::str("bound_derivation")),
                ("order", PValue::Int(spec.order)),
                ("description", PValue::str(spec.description)),
                ("heuristic_cost", PValue::Int(spec.cost)),
                (
                    "heuristic_cost_label",
                    PValue::str("heuristic_not_measured"),
                ),
                (
                    "direct_blocked_obligations",
                    PValue::Int(primitive_tasks[*prim].len() as i64),
                ),
            ])
        })
        .collect();
    let primitive_edges: Vec<PValue> = prim_order
        .iter()
        .map(|prim| {
            obj(vec![
                ("from", PValue::str("bound_derivation")),
                ("to", PValue::str(*prim)),
                ("kind", PValue::str("declared_and_decomposition")),
                ("measured", PValue::Bool(false)),
                ("label", PValue::str("declared_not_measured")),
            ])
        })
        .collect();
    graph_document.set("primitive_nodes", PValue::Arr(primitive_nodes));
    graph_document.set("primitive_edges", PValue::Arr(primitive_edges));
    graph_document.set(
        "primitive_to_obligations",
        PValue::Obj(primitive_to_obligations),
    );
    if let Some(counts) = graph_document.get_mut("counts") {
        counts.set("primitive_nodes", PValue::Int(prim_order.len() as i64));
        counts.set(
            "primitive_decomposition_edges",
            PValue::Int(prim_order.len() as i64),
        );
        counts.set("primitive_obligation_edges", PValue::Int(prim_ob_edges));
    }

    let primitive_membership_incidences: i64 = obligations
        .iter()
        .map(|o| {
            o.get("bound_derivation_primitives")
                .and_then(PValue::as_arr)
                .map(|a| a.len() as i64)
                .unwrap_or(0)
        })
        .sum();
    let vocabulary: Vec<(String, PValue)> = prim_order
        .iter()
        .map(|prim| {
            let spec = primitive_spec(prim).unwrap();
            (
                (*prim).to_string(),
                obj(vec![
                    ("order", PValue::Int(spec.order)),
                    ("parent", PValue::str("bound_derivation")),
                    ("description", PValue::str(spec.description)),
                    ("heuristic_cost", PValue::Int(spec.cost)),
                    (
                        "heuristic_cost_label",
                        PValue::str("heuristic_not_measured"),
                    ),
                ]),
            )
        })
        .collect();
    let primitive_section = obj(vec![
        ("label", PValue::str("declared_bound_derivation_primitive_decomposition_with_parent_rollup")),
        ("parent_capability", PValue::str("bound_derivation")),
        ("vocabulary", PValue::Obj(vocabulary)),
        ("mapping_rules", primitive_mapping_rules_pv()),
        ("baseline_parent_obligations", PValue::Int(baseline_bound_obligations)),
        ("refined_parent_obligations", PValue::Int(refined_bound_obligations)),
        ("obligations_with_primitives", PValue::Int(primitive_union.len() as i64)),
        ("primitive_membership_incidences", PValue::Int(primitive_membership_incidences)),
        ("rollup", obj(vec![
            ("primitive_parent", PValue::str("bound_derivation")),
            ("union_of_primitive_obligations_equals_refined_parent_obligations", PValue::Bool(primitive_union == refined_bound_tasks)),
            ("baseline_parent_preserved_in_counts_by_capability", PValue::Bool(true)),
            ("baseline_parent_preserved_in_obligation_missing_capabilities", PValue::Bool(true)),
            ("no_double_count_note", PValue::str("counts.by_capability reports the baseline parent capability membership unchanged; primitive memberships are reported separately and roll up to bound_derivation. An obligation's parent bound_derivation incidence is counted once; its primitive incidences are additional detail and are never added to capability_membership_incidences.")),
        ])),
        ("fallback_obligations", PValue::Int(fallback_obligations)),
        ("rule_application_counts", counts_obj(&primitive_rule_counts)),
        ("diagnostic_rule_application_counts", counts_obj(&diagnostic_primitive_rule_counts)),
        ("counts_by_primitive", PValue::Obj(primitive_counts_by_name)),
        ("labels", obj(vec![
            ("primitives", PValue::str("declared_sub_capabilities_derived_from_public_op_family_and_generic_refusal_signatures")),
            ("heuristic_costs", PValue::str("heuristic_not_measured")),
            ("counts", PValue::str("measured_public_ledger_incidence_counts")),
        ])),
    ]);

    let obs_sources = observation_evidence
        .get("sources")
        .and_then(PValue::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let level2_section = obj(vec![
        ("label", PValue::str("diagnostic_refinement_level2_from_committed_refusal_and_construction_evidence")),
        ("sources", obj(vec![
            ("refusal_classification_sources", overlay_meta.get("sources").cloned().unwrap_or_else(|| PValue::Arr(Vec::new()))),
            ("observation_refusal_sources", obj(vec![
                ("count", PValue::Int(obs_sources)),
                ("rows", observation_evidence.get("rows").cloned().unwrap_or(PValue::Null)),
                ("unsupported_tasks_affected", observation_evidence.get("unsupported_tasks_affected").cloned().unwrap_or(PValue::Null)),
                ("failure_kind_counts_in_observations", observation_evidence.get("failure_kind_counts_in_observations").cloned().unwrap_or(PValue::Null)),
                ("parsed_shape_counts_in_observations", observation_evidence.get("parsed_shape_counts_in_observations").cloned().unwrap_or(PValue::Null)),
                ("requested_token_counts_in_observations", observation_evidence.get("requested_token_counts_in_observations").cloned().unwrap_or(PValue::Null)),
                ("records", observation_evidence.get("sources").cloned().unwrap_or(PValue::Null)),
                ("label", observation_evidence.get("label").cloned().unwrap_or(PValue::Null)),
            ])),
            ("construction_record_sources", PValue::Arr(construction.sources.clone())),
        ])),
        ("obligations_with_diagnostic_evidence", PValue::Int(obligations_with_diagnostic_evidence)),
        ("obligations_with_diagnostic_refinement_records", PValue::Int(obligations_with_diagnostic_refinement)),
        ("failure_kind_counts", counts_obj(&diagnostic_failure_kind_counts)),
        ("parsed_shape_counts", counts_obj(&diagnostic_parsed_shape_counts)),
        ("requested_token_counts", counts_obj(&diagnostic_requested_token_counts)),
        ("parent_capability_addition_counts", counts_obj(&parent_addition_counts)),
        ("parent_capability_additions_total", PValue::Int(parent_addition_counts.values().sum())),
        ("obligations_with_parent_additions", PValue::Int(obligations_with_parent_additions)),
        ("diagnostic_parent_rule_counts", counts_obj(&diagnostic_rule_counts)),
        ("refinement_records_total", PValue::Int(refinement_records_total)),
        ("provenance_rule", PValue::str("Every diagnostic refinement record carries source path + field + line; metadata decomposition rules carry the coverage.csv row line and op,family fields. Raw refusal text and target-specific addresses are not emitted; only generic structural signatures are retained.")),
        ("labels", obj(vec![
            ("failure_kind_counts", PValue::str("derived_generic_structural_signature_counts")),
            ("parsed_shape_counts", PValue::str("derived_generic_structural_shape_counts")),
            ("parent_additions", PValue::str("evidence_supported_additions_to_refined_parent_classification")),
            ("baseline_missing_capabilities", PValue::str("unchanged_parent_baseline_for_existing_consumers")),
            ("human_proof_access", PValue::str("none")),
        ])),
    ]);

    let portfolio_document = build_portfolio_document(&obligations, &effective_costs, &level4)?;
    let level3_portfolios: Vec<PValue> = portfolio_document
        .get("portfolios")
        .and_then(PValue::as_arr)
        .unwrap_or(&[])
        .iter()
        .map(|item| {
            obj(vec![
                (
                    "budget",
                    item.get("budget").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "selected_items",
                    item.get("selected_items").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "total_cost",
                    item.get("total_cost").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "unlocked_obligations",
                    item.get("unlocked_obligations")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "unlocked_fraction",
                    item.get("unlocked_fraction")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "equal_share_single_item_credit_sum_if_ranked_independently",
                    item.get("equal_share_single_item_credit_sum_if_ranked_independently")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "optimality",
                    item.get("optimality").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "selection_basis",
                    item.get("selection_basis").cloned().unwrap_or(PValue::Null),
                ),
            ])
        })
        .collect();
    let level3_section = obj(vec![
        (
            "label",
            PValue::str("and_or_hypergraph_and_portfolio_summary_level3"),
        ),
        ("document_path", PValue::str(DEFAULT_PORTFOLIO)),
        ("schema", PValue::str(PORTFOLIO_SCHEMA)),
        (
            "hypergraph_counts",
            portfolio_document
                .get("hypergraph")
                .and_then(|h| h.get("counts"))
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "selectable_item_count",
            PValue::Int(
                portfolio_document
                    .get("selectable_items")
                    .and_then(PValue::as_arr)
                    .map(|a| a.len())
                    .unwrap_or(0) as i64,
            ),
        ),
        (
            "or_alternatives_justification",
            portfolio_document
                .get("definitions")
                .and_then(|d| d.get("or_alternatives_justification"))
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        ("portfolios", PValue::Arr(level3_portfolios)),
        (
            "single_capability_illustration",
            portfolio_document
                .get("single_capability_illustration")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "labels",
            obj(vec![
                (
                    "costs",
                    PValue::str("heuristic_or_partially_calibrated_as_labelled_per_item"),
                ),
                (
                    "and_or_semantics",
                    PValue::str("declared_and_or_hypergraph_from_public_metadata"),
                ),
                (
                    "illustrative_example",
                    PValue::str("illustrative_synthetic_not_measured"),
                ),
                (
                    "portfolio_optimality",
                    PValue::str(
                        "exact_exhaustive_search_over_requirement_items_within_declared_budget",
                    ),
                ),
            ]),
        ),
    ]);

    let proof_log_path = root.join(PROOF_LOG_REL);
    let proof_log_lines: PValue = if proof_log_path.is_file() {
        let text = guarded_read_to_string(&proof_log_path)?;
        PValue::Int(text.lines().count() as i64)
    } else {
        PValue::Null
    };

    let mut def_caps: Vec<(String, PValue)> = Vec::new();
    for cap in &cap_order {
        let spec = cap_spec(cap).unwrap();
        let mut prereqs: Vec<String> = prerequisites(cap).iter().map(|s| s.to_string()).collect();
        prereqs.sort_by_key(|c| cap_index(c).unwrap_or(usize::MAX));
        def_caps.push((
            (*cap).to_string(),
            obj(vec![
                ("order", PValue::Int(spec.order)),
                ("description", PValue::str(spec.description)),
                ("heuristic_cost", PValue::Int(spec.cost)),
                (
                    "heuristic_cost_label",
                    PValue::str("heuristic_not_measured"),
                ),
                (
                    "prerequisites",
                    PValue::Arr(prereqs.into_iter().map(PValue::Str).collect()),
                ),
                ("prerequisite_label", PValue::str("declared_not_measured")),
            ]),
        ));
    }
    let legacy_map: Vec<(String, PValue)> = legacy_to_frontier()
        .iter()
        .map(|(k, v)| ((*k).to_string(), PValue::str(*v)))
        .collect();
    let primitive_caps_def: Vec<(String, PValue)> = prim_order
        .iter()
        .map(|prim| {
            let spec = primitive_spec(prim).unwrap();
            (
                (*prim).to_string(),
                obj(vec![
                    ("order", PValue::Int(spec.order)),
                    ("parent", PValue::str("bound_derivation")),
                    ("description", PValue::str(spec.description)),
                    ("heuristic_cost", PValue::Int(spec.cost)),
                    (
                        "heuristic_cost_label",
                        PValue::str("heuristic_not_measured"),
                    ),
                ]),
            )
        })
        .collect();
    let rule_ids: Vec<PValue> = primitive_mapping_rules_pv()
        .as_arr()
        .unwrap_or(&[])
        .iter()
        .filter_map(|r| r.get_str("rule"))
        .map(PValue::str)
        .collect();

    let coverage_total = coverage.rows.len() as i64;
    let accepted_count = coverage.accepted.len() as i64;
    let unsupported_count = coverage.unsupported.len() as i64;
    let capability_incidences: i64 = obligations
        .iter()
        .map(|o| {
            o.get("missing_capabilities")
                .and_then(PValue::as_arr)
                .map(|a| a.len() as i64)
                .unwrap_or(0)
        })
        .sum();
    let top_shared_blockers: Vec<PValue> = leverage_entries
        .iter()
        .take(std::cmp::min(10, leverage_entries.len()))
        .cloned()
        .collect();
    let lattice_sha_early = input_digests
        .get(LATTICE_TOOL_REL)
        .and_then(|v| v.get("sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let report = obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("task", PValue::str(TASK)),
        ("label", PValue::str(LABEL)),
        ("generated_by", PValue::str("tools/coverage_frontier.py")),
        ("scope", PValue::str("public_committed_metadata_only")),
        ("not_a_claim", PValue::Arr(vec![
            PValue::str("no coverage change or closability claim"),
            PValue::str("no reserve spend or reserve eligibility/admission claim"),
            PValue::str("no kernel/HOL verdict or soundness claim"),
            PValue::str("no guarantee that a capability removes a blocker"),
            PValue::str("no calibrated cost is a measured guarantee or probability of success"),
        ])),
        ("inputs", obj(vec![
            ("files", PValue::Obj(input_digests.clone().into_iter().collect())),
            ("coverage_ledger_rows", PValue::Int(coverage_total)),
            ("coverage_summary_unsupported", coverage.summary.get("unsupported").cloned().unwrap_or(PValue::Null)),
            ("current_emission_rows", PValue::Int(coverage.emission_rows.len() as i64)),
            ("lattice_tool_sha256", lattice_sha_early),
        ])),
        ("definitions", obj(vec![
            ("capabilities", PValue::Obj(def_caps)),
            ("legacy_lattice_capability_map", PValue::Obj(legacy_map)),
            ("legacy_capability_map_label", PValue::str("declared_mapping_from_native_coverage_lattice")),
            ("leverage_model", heuristic_model_pv()),
            ("primitive_capabilities", PValue::Obj(primitive_caps_def)),
            ("primitive_mapping_rule_ids", PValue::Arr(rule_ids)),
            ("public_modulus_structure", public_moduli),
            ("missing_capability_rule", PValue::str("Base set = legacy lattice capabilities derived from coverage.csv op/family via the native coverage_lattice tool (src/tools/coverage_lattice.rs), mapped through legacy_lattice_capability_map; committed per-task refusal classifications (if any) union additional stage-specific capabilities; every unsupported row receives a non-empty set. Level 2 adds refined_parent_capabilities and bound_derivation primitives without changing the baseline missing_capabilities used by existing consumers.")),
        ])),
        ("counts", obj(vec![
            ("coverage_total", PValue::Int(coverage_total)),
            ("accepted", PValue::Int(accepted_count)),
            ("unsupported", PValue::Int(unsupported_count)),
            ("obligations_classified", PValue::Int(obligations.len() as i64)),
            ("unclassified", PValue::Int(unsupported_count - obligations.len() as i64)),
            ("by_arch", counts_obj(&arch_counts)),
            ("capability_membership_incidences", PValue::Int(capability_incidences)),
            ("refusal_overlay_rows", PValue::Int(refusal_overlay_rows)),
            ("refusal_overlay_by_stage", counts_obj(&refusal_overlay_stage_counts)),
            ("by_capability", PValue::Obj(by_capability_counts)),
            ("by_family", PValue::Obj(family_counts_out)),
            ("by_op", PValue::Obj(by_op)),
            ("by_arch_capability", PValue::Obj(by_arch_capability)),
        ])),
        ("leverage", obj(vec![
            ("formula", PValue::str("leverage(c) = sum_{t in blocked(c)} w_t * DeltaP_t(c) / estimated_cost(c)")),
            ("heuristic_only", PValue::Bool(true)),
            ("not_a_guarantee", PValue::Bool(true)),
            ("entries", PValue::Arr(leverage_entries)),
            ("top_shared_blockers", PValue::Arr(top_shared_blockers)),
        ])),
        ("capability_dependency_graph", graph_document.clone()),
        ("capability_portfolio", portfolio_document),
        ("level2_diagnostic_refinement", level2_section),
        ("primitive_decomposition", primitive_section),
        ("level3_hypergraph_portfolio", level3_section),
        ("level4_calibrated_costs", level4),
        ("obligations", PValue::Arr(obligations)),
        ("auxiliary_metadata", obj(vec![
            ("refusal_classifications", overlay_meta),
            ("evidence_and_population_metadata", PValue::Obj(population_metadata.into_iter().collect())),
            ("auxiliary_blockers", auxiliary),
        ])),
        ("protected_population_isolation", obj(vec![
            ("aggregate_only", PValue::Bool(true)),
            ("used_for_capability_assignment", PValue::Bool(false)),
            ("used_for_leverage_weights_or_costs", PValue::Bool(false)),
            ("used_for_ranking_priority", PValue::Bool(false)),
            ("per_target_protected_ids_emitted_in_leverage", PValue::Bool(false)),
            ("per_target_protected_ids_emitted_in_portfolio", PValue::Bool(false)),
            ("used_for_diagnostic_refinement", PValue::Bool(false)),
            ("used_for_calibrated_costs", PValue::Bool(false)),
            ("caveat", PValue::str("Protected reserve populations are reported only as aggregate committed snapshots. Reserve membership and query-shape class are not inputs to the heuristic weights, costs, diagnostic refinements, decomposition, hypergraph requirements, portfolio selection or ranking. The ranking is over aggregate public ledger metadata; any overlap with protected rows is aggregate-level and must not be used as a constructor target hint.")),
        ])),
        ("proof_exposure", obj(vec![
            ("human_proof_files_opened", PValue::Int(0)),
            ("guard", PValue::str("fail_closed_audit_hook")),
            ("forbidden_patterns", PValue::Arr(vec![
                PValue::str("/proofs/"), PValue::str("/.bench/s2n-bignum/"), PValue::str("/.bench/ml_files/"),
                PValue::str("/.bench/toplevel-thms/"), PValue::str("*.ml"),
            ])),
            ("proof_consultations_log_lines", proof_log_lines),
            ("human_proof_access", PValue::Bool(false)),
        ])),
        ("caveats", PValue::Arr(vec![
            PValue::str("Planning/diagnostic artefact only: no coverage, reserve, admission, kernel or soundness claim."),
            PValue::str("Missing-capability classification is declared from public ledger op/family metadata through the native coverage_lattice tool (src/tools/coverage_lattice.rs) plus committed public refusal classifications; it is not a causal model and does not guarantee closability."),
            PValue::str("Leverage scores use authored heuristic parameters (uniform w_t=1.0, equal-share DeltaP_t(c)=1/|missing_capabilities(t)|, relative cost units). None is measured, calibrated or a probability guarantee."),
            PValue::str("Protected targets / indirect hints: reserve and protected-population metadata is reported only in aggregate; protected membership and shape class are not used to set capability weights, costs or ranking priority, and no protected target identity is emitted in the leverage ranking."),
            PValue::str("Refusal classifications come only from committed public census/result files; no human proof file (.bench/s2n-bignum/*/proofs, .bench/ml_files, .bench/toplevel-thms/*.ml) was opened or read; the proof exposure log remains 0 lines."),
            PValue::str("Counts by capability overlap because one obligation can require several capabilities; family counts use '(unassigned)' for an empty family field."),
            PValue::str("Declared capability prerequisite edges are a reviewable hypothesis, not measured dependencies; transitive shared leverage sets overlap and do not sum to a total."),
            PValue::str("Reserve metadata snapshots differ by version (active reserve after spend, v4 registry snapshots and the XCII.678 pre-spend classification); each file is reported as its own snapshot and never summed."),
            PValue::str("Kernel closure and evidence admission have zero direct unsupported-ledger obligations in the current public metadata; their auxiliary blockers come from evidence completeness/refusal metadata and are reported separately."),
            PValue::str("Level 2 diagnostic refinement uses generic structural signatures derived from committed public refusal metadata (census/result files and observation refusal records) plus committed construction records; raw refusal text is not emitted, no protected membership metadata is used, and no human proof file was opened."),
            PValue::str("bound_derivation is decomposed into eight declared primitive sub-capabilities; the baseline parent membership and counts.by_capability are preserved, and primitive incidences roll up to bound_derivation without being added to capability_membership_incidences."),
            PValue::str("Level 3 AND/OR semantics are explicit: in the committed ledger every obligation has one AND route; OR alternatives are supported by the optimiser and tests but are not invented where committed evidence does not justify them. Portfolio costs are heuristic or partially calibrated as labelled per item."),
            PValue::str("Level 4 calibration blends authored heuristic costs with observed committed receipt elapsed time only for capabilities with at least five unambiguous single-accepted-task receipt observations, using a declared 600 s/relative-unit comparability scale; those observations share task-level harness time and are not capability-isolated measurements. All other capabilities and all primitives keep heuristic labels."),
            PValue::str("Protected population membership metadata is aggregate-only and excluded from diagnostic refinement, cost calibration, hypergraph requirements and rankings; the metamorphic noninterference proof is a separate generated artifact research/axis-a/coverage-frontier-metamorphic.json."),
        ])),
    ]);
    Ok((report, graph_document, input_digests))
}

pub fn render_json(document: &PValue) -> String {
    format!("{}\n", document.dumps_pretty(2, true, true))
}

fn arr_items(value: &PValue) -> Vec<PValue> {
    value.as_arr().map(|a| a.to_vec()).unwrap_or_default()
}
fn dict_entries(value: &PValue) -> Vec<(String, PValue)> {
    value.as_obj().map(|o| o.to_vec()).unwrap_or_default()
}
fn py_repr_simple(v: &PValue) -> String {
    match v {
        PValue::Null => "None".into(),
        PValue::Bool(true) => "True".into(),
        PValue::Bool(false) => "False".into(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => py_float_repr(*f),
        PValue::Str(s) => {
            let q = if s.contains('\'') && !s.contains('"') {
                '"'
            } else {
                '\''
            };
            let mut out = String::new();
            out.push(q);
            for ch in s.chars() {
                match ch {
                    '\\' => out.push_str("\\\\"),
                    c if c == q => {
                        out.push('\\');
                        out.push(c);
                    }
                    c => out.push(c),
                }
            }
            out.push(q);
            out
        }
        PValue::Arr(a) => format!(
            "[{}]",
            a.iter().map(py_repr_simple).collect::<Vec<_>>().join(", ")
        ),
        PValue::Obj(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, v)| format!(
                    "{}: {}",
                    py_repr_simple(&PValue::Str(k.clone())),
                    py_repr_simple(v)
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

pub fn render_markdown(report: &PValue) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(
        "# Coverage frontier, capability dependency graph and leverage scheduling (T11.116.25)"
            .to_string(),
    );
    lines.push(String::new());
    lines.push("Generated by `tools/coverage_frontier.py` from public/committed metadata only. This is a planning/diagnostic artefact: it changes no coverage, spends no reserve, admits no proof and makes no kernel or soundness claim.".to_string());
    lines.push(String::new());
    let c = report.get("counts").cloned().unwrap_or_else(|| obj(vec![]));
    lines.push("## Counts".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- Coverage ledger: **{}** rows = **{}** official_accepted + **{}** unsupported.",
        pv_str(c.get("coverage_total").unwrap_or(&PValue::Null)),
        pv_str(c.get("accepted").unwrap_or(&PValue::Null)),
        pv_str(c.get("unsupported").unwrap_or(&PValue::Null))
    ));
    lines.push(format!(
        "- Obligations classified by missing capability: **{}** (unclassified: {}).",
        pv_str(c.get("obligations_classified").unwrap_or(&PValue::Null)),
        pv_str(c.get("unclassified").unwrap_or(&PValue::Null))
    ));
    let by_arch = dict_entries(c.get("by_arch").unwrap_or(&PValue::Null));
    lines.push(format!(
        "- By architecture: {}.",
        by_arch
            .iter()
            .map(|(a, n)| format!("`{a}` {}", pv_str(n)))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    lines.push(format!(
        "- Capability membership incidences (not disjoint): {}.",
        pv_str(
            c.get("capability_membership_incidences")
                .unwrap_or(&PValue::Null)
        )
    ));
    let ov_stage = dict_entries(c.get("refusal_overlay_by_stage").unwrap_or(&PValue::Null));
    let ov_text = if ov_stage.is_empty() {
        "none".to_string()
    } else {
        ov_stage
            .iter()
            .map(|(k, v)| format!("{k}={}", pv_str(v)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    lines.push(format!(
        "- Obligations with a committed refusal overlay: {} ({}).",
        pv_str(c.get("refusal_overlay_rows").unwrap_or(&PValue::Null)),
        ov_text
    ));
    lines.push(String::new());
    lines.push("## Missing capability vocabulary and heuristic costs".to_string());
    lines.push(String::new());
    lines.push("| capability | heuristic cost | description |".to_string());
    lines.push("|---|---:|---|".to_string());
    for cap in capability_order() {
        let entry = report
            .get("definitions")
            .and_then(|d| d.get("capabilities"))
            .and_then(|cp| cp.get(cap))
            .cloned()
            .unwrap_or_else(|| obj(vec![]));
        lines.push(format!(
            "| `{cap}` | {} | {} |",
            pv_str(entry.get("heuristic_cost").unwrap_or(&PValue::Null)),
            pv_str(entry.get("description").unwrap_or(&PValue::Null))
        ));
    }
    lines.push(String::new());
    lines.push("`heuristic_cost` is an authored relative effort unit, not a measurement or clock estimate. The legacy lattice mapping and declared prerequisite edges are recorded in the JSON report.".to_string());
    lines.push(String::new());
    lines.push("## Counts by capability and architecture".to_string());
    lines.push(String::new());
    let mut archs: Vec<String> = dict_entries(c.get("by_arch").unwrap_or(&PValue::Null))
        .into_iter()
        .map(|(a, _)| a)
        .collect();
    archs.sort();
    lines.push(format!(
        "| capability | obligations | {} | distinct families | distinct ops |",
        archs.join(" | ")
    ));
    lines.push(format!(
        "|---|---:|{}---:|---:|",
        "---:|".repeat(archs.len())
    ));
    let by_capability = c
        .get("by_capability")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    for cap in capability_order() {
        let entry = by_capability
            .get(cap)
            .cloned()
            .unwrap_or_else(|| obj(vec![]));
        let arch_vals: Vec<String> = archs
            .iter()
            .map(|a| {
                pv_str(
                    entry
                        .get("by_arch")
                        .and_then(|b| b.get(a))
                        .unwrap_or(&PValue::Int(0)),
                )
            })
            .collect();
        lines.push(format!(
            "| `{cap}` | {} | {} | {} | {} |",
            pv_str(entry.get("obligations").unwrap_or(&PValue::Null)),
            arch_vals.join(" | "),
            pv_str(entry.get("distinct_families").unwrap_or(&PValue::Null)),
            pv_str(entry.get("distinct_ops").unwrap_or(&PValue::Null))
        ));
    }
    lines.push(String::new());
    lines.push("Counts overlap: one obligation may list several missing capabilities.".to_string());
    lines.push(String::new());
    lines.push("## Top families by capability incidence".to_string());
    lines.push(String::new());
    lines.push("| family | obligations | by arch | capabilities |".to_string());
    lines.push("|---|---:|---|---|".to_string());
    let mut families: Vec<(String, PValue)> =
        dict_entries(c.get("by_family").unwrap_or(&PValue::Null));
    families.sort_by(|a, b| {
        let na = a.1.get("obligations").and_then(PValue::as_i64).unwrap_or(0);
        let nb = b.1.get("obligations").and_then(PValue::as_i64).unwrap_or(0);
        nb.cmp(&na).then(a.0.cmp(&b.0))
    });
    for (family, entry) in families.iter().take(40) {
        let caps = dict_entries(entry.get("by_capability").unwrap_or(&PValue::Null))
            .iter()
            .map(|(k, v)| format!("{k}={}", pv_str(v)))
            .collect::<Vec<_>>()
            .join(", ");
        let arch_text = dict_entries(entry.get("by_arch").unwrap_or(&PValue::Null))
            .iter()
            .map(|(k, v)| format!("{k}={}", pv_str(v)))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "| `{family}` | {} | {} | {} |",
            pv_str(entry.get("obligations").unwrap_or(&PValue::Null)),
            arch_text,
            caps
        ));
    }
    if families.len() > 40 {
        lines.push(format!(
            "| *(remaining {} families)* | | | |",
            families.len() - 40
        ));
    }
    lines.push(String::new());
    lines
        .push("Full family × architecture × capability counts are in the JSON report.".to_string());
    lines.push(String::new());
    lines.push("## Leverage prioritisation (heuristic, not a guarantee)".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Formula: `{}`",
        pv_str(
            report
                .get("leverage")
                .and_then(|l| l.get("formula"))
                .unwrap_or(&PValue::Null)
        )
    ));
    lines.push(String::new());
    lines.push("- `w_t = 1.0` — labelled `heuristic_uniform_not_measured`.".to_string());
    lines.push("- `DeltaP_t(c) = 1 / |missing_capabilities(t)|` — labelled `heuristic_equal_share_not_measured`.".to_string());
    lines.push(
        "- `estimated_cost(c)` — labelled `heuristic_relative_cost_not_measured`.".to_string(),
    );
    lines.push(String::new());
    lines.push("| rank | capability | direct obligations | weighted reach | cost | leverage | transitive shared | aux evidence blockers |".to_string());
    lines.push("|---:|---|---:|---:|---:|---:|---:|---:|".to_string());
    for entry in arr_items(
        report
            .get("leverage")
            .and_then(|l| l.get("entries"))
            .unwrap_or(&PValue::Null),
    ) {
        let wr = entry
            .get("weighted_reach")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let ls = entry
            .get("leverage_score")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        lines.push(format!(
            "| {} | `{}` | {} | {:.6} | {} | {:.6} | {} | {} |",
            pv_str(entry.get("rank").unwrap_or(&PValue::Null)),
            pv_str(entry.get("capability").unwrap_or(&PValue::Null)),
            pv_str(
                entry
                    .get("direct_blocked_obligations")
                    .unwrap_or(&PValue::Null)
            ),
            wr,
            pv_str(entry.get("estimated_cost").unwrap_or(&PValue::Null)),
            ls,
            pv_str(
                entry
                    .get("transitive_shared_obligations")
                    .unwrap_or(&PValue::Null)
            ),
            pv_str(
                entry
                    .get("auxiliary_evidence_blockers")
                    .unwrap_or(&PValue::Null)
            )
        ));
    }
    lines.push(String::new());
    lines.push("`transitive shared` is a declared prerequisite closure over the capability graph and overlaps; it is not a measured unlock count. The heuristic score is not a guarantee, not a probability of success, and not tuned to protected targets.".to_string());
    lines.push(String::new());
    let level2 = report
        .get("level2_diagnostic_refinement")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push(
        "## Level 2 diagnostic refinement (from committed refusal/refusal-observation evidence)"
            .to_string(),
    );
    lines.push(String::new());
    lines.push(format!(
        "- Obligations with a generic structural diagnostic signature: **{}**.",
        pv_str(
            level2
                .get("obligations_with_diagnostic_evidence")
                .unwrap_or(&PValue::Null)
        )
    ));
    lines.push(format!("- Commitment-preserving refinement records: {}; obligations with parent-capability additions: {} (total additions: {}).",
        pv_str(level2.get("refinement_records_total").unwrap_or(&PValue::Null)),
        pv_str(level2.get("obligations_with_parent_additions").unwrap_or(&PValue::Null)),
        pv_str(level2.get("parent_capability_additions_total").unwrap_or(&PValue::Null))));
    let fk = dict_entries(level2.get("failure_kind_counts").unwrap_or(&PValue::Null));
    let fk_text = if fk.is_empty() {
        "none".to_string()
    } else {
        fk.iter()
            .map(|(k, v)| format!("`{k}`={}", pv_str(v)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    lines.push(format!("- Failure kinds: {}.", fk_text));
    let ps = dict_entries(level2.get("parsed_shape_counts").unwrap_or(&PValue::Null));
    let ps_text = if ps.is_empty() {
        "none".to_string()
    } else {
        ps.iter()
            .map(|(k, v)| format!("`{k}`={}", pv_str(v)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    lines.push(format!("- Parsed shapes: {}.", ps_text));
    let obs_src = level2
        .get("sources")
        .and_then(|s| s.get("observation_refusal_sources"))
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push(format!("- Observation refusal files discovered and checked: {}; rows: {}; unsupported tasks affected: {}.",
        pv_str(obs_src.get("count").unwrap_or(&PValue::Null)),
        pv_str(obs_src.get("rows").unwrap_or(&PValue::Null)),
        pv_str(obs_src.get("unsupported_tasks_affected").unwrap_or(&PValue::Null))));
    let cr_len = level2
        .get("sources")
        .and_then(|s| s.get("construction_record_sources"))
        .and_then(PValue::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    lines.push(format!(
        "- Construction records checked: {cr_len}; their provenance is in the JSON report."
    ));
    lines.push(String::new());
    lines.push("Every refinement record carries source path, field and line provenance in the JSON report; only generic structural signatures are retained (no raw refusal text or target-specific addresses).".to_string());
    lines.push(String::new());
    let primitive = report
        .get("primitive_decomposition")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push("## Capability decomposition: bound_derivation primitives".to_string());
    lines.push(String::new());
    lines.push(format!("- Baseline parent obligations: **{}**; refined parent obligations: **{}**; obligations with at least one primitive: **{}**.",
        pv_str(primitive.get("baseline_parent_obligations").unwrap_or(&PValue::Null)),
        pv_str(primitive.get("refined_parent_obligations").unwrap_or(&PValue::Null)),
        pv_str(primitive.get("obligations_with_primitives").unwrap_or(&PValue::Null))));
    lines.push(format!(
        "- Primitive membership incidences (not disjoint, separate from parent counts): {}.",
        pv_str(
            primitive
                .get("primitive_membership_incidences")
                .unwrap_or(&PValue::Null)
        )
    ));
    lines.push(format!("- Rollup union matches refined bound_derivation obligations: {}; fallback obligations: {}.",
        pv_str(primitive.get("rollup").and_then(|r| r.get("union_of_primitive_obligations_equals_refined_parent_obligations")).unwrap_or(&PValue::Null)),
        pv_str(primitive.get("fallback_obligations").unwrap_or(&PValue::Null))));
    lines.push(String::new());
    lines.push("| primitive | heuristic cost | obligations | arm | x86 | distinct families | description |".to_string());
    lines.push("|---|---:|---:|---:|---:|---:|---|".to_string());
    for prim_name in primitive_order() {
        let pentry = primitive
            .get("vocabulary")
            .and_then(|v| v.get(prim_name))
            .cloned()
            .unwrap_or_else(|| obj(vec![]));
        let pcount = primitive
            .get("counts_by_primitive")
            .and_then(|v| v.get(prim_name))
            .cloned()
            .unwrap_or_else(|| obj(vec![]));
        let arm = pcount
            .get("by_arch")
            .and_then(|b| b.get("arm"))
            .cloned()
            .unwrap_or(PValue::Int(0));
        let x86 = pcount
            .get("by_arch")
            .and_then(|b| b.get("x86"))
            .cloned()
            .unwrap_or(PValue::Int(0));
        lines.push(format!(
            "| `{prim_name}` | {} | {} | {} | {} | {} | {} |",
            pv_str(pentry.get("heuristic_cost").unwrap_or(&PValue::Null)),
            pv_str(pcount.get("obligations").unwrap_or(&PValue::Null)),
            pv_str(&arm),
            pv_str(&x86),
            pv_str(pcount.get("distinct_families").unwrap_or(&PValue::Null)),
            pv_str(pentry.get("description").unwrap_or(&PValue::Null))
        ));
    }
    lines.push(String::new());
    lines.push("Primitive costs are authored heuristic relative units; the parent rollup is preserved and primitive incidences are not double-counted in `capability_membership_incidences`.".to_string());
    lines.push(String::new());
    let level3 = report
        .get("level3_hypergraph_portfolio")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push("## Level 3 AND/OR hypergraph and portfolio optimiser".to_string());
    lines.push(String::new());
    let hc = level3
        .get("hypergraph_counts")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push(format!("- Obligation nodes: **{}** in {} requirement groups; OR-alternative groups: {}; selectable items: {}.",
        pv_str(hc.get("obligations").unwrap_or(&PValue::Null)),
        pv_str(hc.get("requirement_groups").unwrap_or(&PValue::Null)),
        pv_str(hc.get("or_alternative_groups").unwrap_or(&PValue::Null)),
        pv_str(hc.get("selectable_items").unwrap_or(&PValue::Null))));
    lines.push("- Semantics: each obligation has AND requirement routes; it unlocks only when all items of at least one route are selected. Committed evidence justifies no OR alternatives, so all real obligations are AND-only.".to_string());
    lines.push(String::new());
    lines.push("| budget | cost | selected items | unlocked obligations | unlocked fraction | equal-share credit sum |".to_string());
    lines.push("|---:|---:|---|---:|---:|---:|".to_string());
    for entry in arr_items(level3.get("portfolios").unwrap_or(&PValue::Null)) {
        let cost = entry
            .get("total_cost")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let uf = entry
            .get("unlocked_fraction")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let eq = entry
            .get("equal_share_single_item_credit_sum_if_ranked_independently")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let sel = arr_items(entry.get("selected_items").unwrap_or(&PValue::Null))
            .iter()
            .map(|x| format!("`{}`", pv_str(x)))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "| {} | {:.3} | {} | {} | {:.6} | {:.6} |",
            pv_str(entry.get("budget").unwrap_or(&PValue::Null)),
            cost,
            sel,
            pv_str(entry.get("unlocked_obligations").unwrap_or(&PValue::Null)),
            uf,
            eq
        ));
    }
    lines.push(String::new());
    let toy = level3
        .get("single_capability_illustration")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push(format!(
        "### Illustrative single-capability leverage over-count (`{}`)",
        pv_str(toy.get("label").unwrap_or(&PValue::Null))
    ));
    lines.push(String::new());
    lines.push(format!(
        "- Items/costs: {}; obligations: {}; budget: {}.",
        py_repr_simple(toy.get("costs").unwrap_or(&PValue::Null)),
        py_repr_simple(toy.get("obligations").unwrap_or(&PValue::Null)),
        pv_str(toy.get("budget").unwrap_or(&PValue::Null))
    ));
    lines.push(format!("- Independent equal-share reach: {}; top pair {} sums to credit {} but unlocks {}; optimal pair {} unlocks {}.",
        py_repr_simple(toy.get("single_item_equal_share_reach").unwrap_or(&PValue::Null)),
        py_repr_simple(toy.get("single_item_ranked_pair").unwrap_or(&PValue::Null)),
        pv_str(toy.get("single_item_ranked_pair_credit_sum").unwrap_or(&PValue::Null)),
        pv_str(toy.get("single_item_ranked_pair_unlocked").unwrap_or(&PValue::Null)),
        py_repr_simple(toy.get("optimal_pair").unwrap_or(&PValue::Null)),
        pv_str(toy.get("optimal_pair_unlocked").unwrap_or(&PValue::Null))));
    lines.push(format!(
        "- {}",
        pv_str(toy.get("explanation").unwrap_or(&PValue::Null))
    ));
    lines.push(String::new());
    lines.push("This example is synthetic and illustrative, not a measured ledger result. Portfolio costs are heuristic or partially calibrated as labelled per item, and the optimiser is exhaustive over the small selectable item set.".to_string());
    lines.push(String::new());
    let level4 = report
        .get("level4_calibrated_costs")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push("## Level 4 calibrated costs from committed outcome observations".to_string());
    lines.push(String::new());
    let l4_sources = level4
        .get("sources")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    let l4_rule = level4
        .get("calibration_rule")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push(format!("- Measured receipts indexed and SHA-256 verified: **{}**; calibration threshold: {} unambiguous single accepted-task receipts.",
        pv_str(l4_sources.get("measured_receipts_verified").unwrap_or(&PValue::Null)),
        pv_str(l4_rule.get("min_unambiguous_samples").unwrap_or(&PValue::Null))));
    let cal_caps = arr_items(
        level4
            .get("calibrated_capabilities")
            .unwrap_or(&PValue::Null),
    );
    let heur_caps = arr_items(
        level4
            .get("heuristic_only_capabilities")
            .unwrap_or(&PValue::Null),
    );
    let cal_text = if cal_caps.is_empty() {
        "none".into()
    } else {
        cal_caps
            .iter()
            .map(|x| format!("`{}`", pv_str(x)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let heur_text = if heur_caps.is_empty() {
        "none".into()
    } else {
        heur_caps
            .iter()
            .map(|x| format!("`{}`", pv_str(x)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    lines.push(format!(
        "- Calibrated capabilities: {}; heuristic-only capabilities: {}.",
        cal_text, heur_text
    ));
    let ds = l4_rule
        .get("declared_scale")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push(format!(
        "- Declared comparability scale: {} s per relative unit (`{}`).",
        pv_str(ds.get("seconds_per_relative_unit").unwrap_or(&PValue::Null)),
        pv_str(ds.get("label").unwrap_or(&PValue::Null))
    ));
    lines.push(String::new());
    lines.push("| capability | heuristic | samples | observed median elapsed_s | calibrated | effective | label |".to_string());
    lines.push("|---|---:|---:|---:|---:|---:|---|".to_string());
    for cap in capability_order() {
        let centry = level4
            .get("capability_costs")
            .and_then(|x| x.get(cap))
            .cloned()
            .unwrap_or_else(|| obj(vec![]));
        let median = if centry
            .get("observed_elapsed_s")
            .map(|v| truthy(v))
            .unwrap_or(false)
        {
            centry
                .get("observed_elapsed_s")
                .and_then(|o| o.get("median"))
                .cloned()
                .unwrap_or(PValue::Null)
        } else {
            PValue::Null
        };
        let calibrated = centry
            .get("calibrated_cost")
            .cloned()
            .unwrap_or(PValue::Null);
        let median_text = if median.is_null() {
            "—".to_string()
        } else {
            pv_str(&median)
        };
        let cal_text = if calibrated.is_null() {
            "—".to_string()
        } else {
            pv_str(&calibrated)
        };
        lines.push(format!(
            "| `{cap}` | {} | {} | {} | {} | {} | `{}` |",
            pv_str(centry.get("heuristic_cost").unwrap_or(&PValue::Null)),
            pv_str(centry.get("sample_count").unwrap_or(&PValue::Null)),
            median_text,
            cal_text,
            pv_str(centry.get("effective_cost").unwrap_or(&PValue::Null)),
            pv_str(centry.get("effective_cost_label").unwrap_or(&PValue::Null))
        ));
    }
    lines.push(String::new());
    lines.push("Observed receipt elapsed time is whole-receipt harness time shared across the cited task's capabilities; it is not a capability-isolated measurement. Sparse capabilities and all primitives keep heuristic labels, and no statistical calibration is claimed. Limitations are recorded in the JSON report.".to_string());
    lines.push(String::new());
    lines.push("The metamorphic noninterference proof for protected-population membership is generated as `research/axis-a/coverage-frontier-metamorphic.json`.".to_string());
    lines.push(String::new());
    lines.push("## Auxiliary public evidence blockers".to_string());
    lines.push(String::new());
    let aux = report
        .get("auxiliary_metadata")
        .and_then(|a| a.get("auxiliary_blockers"))
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push(format!("- Evidence refusals (all `forbidden/target-local`, accepted rows): {} -> mapped to `evidence_admission`.",
        pv_str(aux.get("evidence_refusals").and_then(|e| e.get("rows")).unwrap_or(&PValue::Null))));
    let comp = aux
        .get("evidence_record_completeness")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    let gaps_text = dict_entries(comp.get("gap_counts_by_component").unwrap_or(&PValue::Null))
        .iter()
        .map(|(k, v)| format!("`{k}`={}", pv_str(v)))
        .collect::<Vec<_>>()
        .join(", ");
    lines.push(format!(
        "- Evidence record completeness: rows={}, gap_rows={}, gaps={}; gap components: {}.",
        pv_str(comp.get("rows").unwrap_or(&PValue::Null)),
        pv_str(comp.get("gap_rows").unwrap_or(&PValue::Null)),
        pv_str(comp.get("gaps").unwrap_or(&PValue::Null)),
        gaps_text
    ));
    lines.push(String::new());
    lines.push("## Protected population aggregate metadata".to_string());
    lines.push(String::new());
    let protected = report
        .get("protected_population_isolation")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    lines.push(format!("- Aggregate-only: {}; used for capability assignment: {}; used for leverage weights/costs: {}; used for diagnostic refinement: {}; used for calibrated costs: {}; per-target protected ids emitted in leverage: {}; in portfolio: {}.",
        pv_str(protected.get("aggregate_only").unwrap_or(&PValue::Null)),
        pv_str(protected.get("used_for_capability_assignment").unwrap_or(&PValue::Null)),
        pv_str(protected.get("used_for_leverage_weights_or_costs").unwrap_or(&PValue::Null)),
        pv_str(protected.get("used_for_diagnostic_refinement").unwrap_or(&PValue::Null)),
        pv_str(protected.get("used_for_calibrated_costs").unwrap_or(&PValue::Null)),
        pv_str(protected.get("per_target_protected_ids_emitted_in_leverage").unwrap_or(&PValue::Null)),
        pv_str(protected.get("per_target_protected_ids_emitted_in_portfolio").unwrap_or(&PValue::Null))));
    lines.push("- Individual reserve/protected target identities and query-shape classes are not used to tune weights, costs, refinements, hypergraph requirements or priorities and must not be read as constructor-development hints.".to_string());
    lines.push(String::new());
    lines.push("## Caveats".to_string());
    lines.push(String::new());
    for caveat in arr_items(report.get("caveats").unwrap_or(&PValue::Null)) {
        lines.push(format!("- {}", pv_str(&caveat)));
    }
    lines.push(String::new());
    lines.push("## Inputs".to_string());
    lines.push(String::new());
    lines.push("| path | sha256 | bytes |".to_string());
    lines.push("|---|---|---:|".to_string());
    let mut files: Vec<(String, PValue)> = report
        .get("inputs")
        .and_then(|i| i.get("files"))
        .map(dict_entries)
        .unwrap_or_default();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, meta) in files {
        lines.push(format!(
            "| `{path}` | `{}` | {} |",
            pv_str(meta.get("sha256").unwrap_or(&PValue::Null)),
            pv_str(meta.get("bytes").unwrap_or(&PValue::Null))
        ));
    }
    lines.push(String::new());
    lines.join("\n")
}

fn resolve_out(root: &Path, raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        p
    } else {
        root.join(p)
    }
}

fn write_outputs(
    root: &Path,
    report: &PValue,
    graph: &PValue,
    out_json: &str,
    out_md: &str,
    out_graph: &str,
    out_portfolio: &str,
) -> Result<(), String> {
    let targets = [
        (resolve_out(root, out_json), render_json(report)),
        (resolve_out(root, out_md), render_markdown(report)),
        (resolve_out(root, out_graph), render_json(graph)),
        (
            resolve_out(root, out_portfolio),
            render_json(report.get("capability_portfolio").unwrap_or(&PValue::Null)),
        ),
    ];
    for (path, text) in targets {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        let tmp_name = format!(
            ".{}.tmp.{}",
            path.file_name().and_then(|s| s.to_str()).unwrap_or("out"),
            std::process::id()
        );
        let tmp = path.with_file_name(tmp_name);
        fs::write(&tmp, text.as_bytes()).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn check_outputs(
    root: &Path,
    report: &PValue,
    graph: &PValue,
    out_json: &str,
    out_md: &str,
    out_graph: &str,
    out_portfolio: &str,
) -> Result<Vec<String>, String> {
    let mut problems: Vec<String> = Vec::new();
    let expected = [
        (resolve_out(root, out_json), render_json(report)),
        (resolve_out(root, out_md), render_markdown(report)),
        (resolve_out(root, out_graph), render_json(graph)),
        (
            resolve_out(root, out_portfolio),
            render_json(report.get("capability_portfolio").unwrap_or(&PValue::Null)),
        ),
    ];
    for (path, text) in expected {
        if !path.is_file() {
            problems.push(format!("missing output: {}", path.display()));
            continue;
        }
        let actual = guarded_read_to_string(&path)?;
        if actual != text {
            problems.push(format!("stale output: {}", path.display()));
        }
    }
    Ok(problems)
}

pub fn run(argv: &[String]) -> i32 {
    let mut root_raw = default_root().to_string_lossy().into_owned();
    let mut out_json = DEFAULT_JSON.to_string();
    let mut out_md = DEFAULT_MD.to_string();
    let mut out_graph = DEFAULT_GRAPH.to_string();
    let mut out_portfolio = DEFAULT_PORTFOLIO.to_string();
    let mut check = false;
    let mut expect_unsupported: Option<i64> = None;
    let mut i = 0;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--check" {
            check = true;
            i += 1;
            continue;
        }
        if arg == "-h" || arg == "--help" {
            println!("usage: coverage_frontier [--root DIR] [--out-json PATH] [--out-md PATH] [--out-graph PATH] [--out-portfolio PATH] [--check] [--expect-unsupported N]");
            return 0;
        }
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (arg, None),
        };
        let value = if let Some(v) = inline {
            i += 1;
            Some(v)
        } else if i + 1 < argv.len() {
            let v = argv[i + 1].clone();
            i += 2;
            Some(v)
        } else {
            None
        };
        let Some(value) = value else {
            eprintln!("coverage_frontier.py: error: argument {name}: expected one argument");
            return 2;
        };
        match name {
            "--root" => root_raw = value,
            "--out-json" => out_json = value,
            "--out-md" => out_md = value,
            "--out-graph" => out_graph = value,
            "--out-portfolio" => out_portfolio = value,
            "--expect-unsupported" => match value.parse::<i64>() {
                Ok(n) => expect_unsupported = Some(n),
                Err(_) => {
                    eprintln!("coverage_frontier.py: error: argument --expect-unsupported: invalid int value: '{value}'");
                    return 2;
                }
            },
            other => {
                eprintln!("coverage_frontier.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let root = abs_norm(Path::new(&root_raw));
    let result = build_report(&root);
    match result {
        Err(error) => {
            eprintln!("coverage_frontier: refused: {error}");
            2
        }
        Ok((report, graph, _)) => {
            if let Some(expected) = expect_unsupported {
                let actual = report
                    .get("counts")
                    .and_then(|c| c.get("unsupported"))
                    .and_then(PValue::as_i64)
                    .unwrap_or(-1);
                if actual != expected {
                    eprintln!("coverage_frontier: refused: expected {expected} unsupported rows, found {actual}");
                    return 2;
                }
            }
            if check {
                match check_outputs(
                    &root,
                    &report,
                    &graph,
                    &out_json,
                    &out_md,
                    &out_graph,
                    &out_portfolio,
                ) {
                    Err(e) => {
                        eprintln!("coverage_frontier: refused: {e}");
                        2
                    }
                    Ok(problems) if !problems.is_empty() => {
                        for p in problems {
                            eprintln!("coverage_frontier: {p}");
                        }
                        1
                    }
                    Ok(_) => {
                        let c = report.get("counts").cloned().unwrap_or_else(|| obj(vec![]));
                        println!("coverage_frontier: OK (total={} accepted={} unsupported={} classified={} capabilities={})",
                            pv_str(c.get("coverage_total").unwrap_or(&PValue::Null)),
                            pv_str(c.get("accepted").unwrap_or(&PValue::Null)),
                            pv_str(c.get("unsupported").unwrap_or(&PValue::Null)),
                            pv_str(c.get("obligations_classified").unwrap_or(&PValue::Null)),
                            capability_order().len());
                        0
                    }
                }
            } else {
                if let Err(e) = write_outputs(
                    &root,
                    &report,
                    &graph,
                    &out_json,
                    &out_md,
                    &out_graph,
                    &out_portfolio,
                ) {
                    eprintln!("coverage_frontier: refused: {e}");
                    return 2;
                }
                let c = report.get("counts").cloned().unwrap_or_else(|| obj(vec![]));
                println!(
                    "coverage_frontier: wrote {out_json} {out_md} {out_graph} {out_portfolio}"
                );
                println!("coverage_frontier: total={} accepted={} unsupported={} classified={} capabilities={}",
                    pv_str(c.get("coverage_total").unwrap_or(&PValue::Null)),
                    pv_str(c.get("accepted").unwrap_or(&PValue::Null)),
                    pv_str(c.get("unsupported").unwrap_or(&PValue::Null)),
                    pv_str(c.get("obligations_classified").unwrap_or(&PValue::Null)),
                    capability_order().len());
                let entries = report
                    .get("leverage")
                    .and_then(|l| l.get("entries"))
                    .and_then(PValue::as_arr);
                if let Some(top) = entries.and_then(|a| a.first()) {
                    let score = top
                        .get("leverage_score")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    println!(
                        "coverage_frontier: top_leverage={} score={:.6} direct={}",
                        pv_str(top.get("capability").unwrap_or(&PValue::Null)),
                        score,
                        pv_str(
                            top.get("direct_blocked_obligations")
                                .unwrap_or(&PValue::Null)
                        )
                    );
                }
                0
            }
        }
    }
}
