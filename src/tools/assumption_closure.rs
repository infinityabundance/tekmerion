//! Generic relevant-assumption closure prototype (T11.124.4).
//! **Not on the verdict path.**
//!
//! Computes the transitive variable-sharing closure of assumptions relevant to
//! a goal: start from the goal's variables; retain an assumption whenever it
//! shares a variable with the active set and add its variables to the active
//! set; repeat to a fixed point. This is a generic graph reachability over the
//! existing linear-form variable representation and over the committed
//! `tekmerion-linear-bound-system/v1` constraint fixtures.
//!
//! Production wiring into the OCaml bridge is **not** done here: the active
//! T11.135.1 root-elimination/decide-outside work in `tools/bridge_fwd_mont.ml`
//! is protected WIP and must not be touched by this brief. The exact blocker is
//! recorded in the report and receipt.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::arith_derive::LinearForm;
use crate::tools::json::{self, Json};

pub const SCHEMA: &str = "tekmerion.assumption-closure/1";
pub const TASK: &str = "T11.124.4";
pub const DEFAULT_FIXTURE_REL: &str = "research/fixtures/linear-bounds/cases.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureRefusal {
    pub code: &'static str,
    pub message: String,
}

impl ClosureRefusal {
    pub fn new(code: &'static str, message: impl Into<String>) -> ClosureRefusal {
        ClosureRefusal {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for ClosureRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ClosureRefusal {}

fn refusal<T>(code: &'static str, message: impl Into<String>) -> Result<T, ClosureRefusal> {
    Err(ClosureRefusal::new(code, message))
}

/// Result of the relevant-assumption closure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureResult {
    pub goal_vars: Vec<String>,
    pub active_vars: Vec<String>,
    pub retained: Vec<String>,
    pub eliminated: Vec<String>,
    pub initial_assumptions: usize,
    pub retained_assumptions: usize,
    pub eliminated_assumptions: usize,
    pub closure_rounds: usize,
    pub reduction_ppm: u64,
}

impl ClosureResult {
    pub fn to_json(&self) -> Json {
        let strings = |items: &[String]| Json::Arr(items.iter().cloned().map(Json::Str).collect());
        Json::object([
            ("goal_vars", strings(&self.goal_vars)),
            ("active_vars", strings(&self.active_vars)),
            ("retained", strings(&self.retained)),
            ("eliminated", strings(&self.eliminated)),
            (
                "initial_assumptions",
                Json::UInt(self.initial_assumptions as u64),
            ),
            (
                "retained_assumptions",
                Json::UInt(self.retained_assumptions as u64),
            ),
            (
                "eliminated_assumptions",
                Json::UInt(self.eliminated_assumptions as u64),
            ),
            ("closure_rounds", Json::UInt(self.closure_rounds as u64)),
            ("reduction_ppm", Json::UInt(self.reduction_ppm)),
        ])
    }
}

/// Generic transitive variable-sharing closure over named variable sets.
///
/// Assumptions are processed in the supplied order; retention is deterministic
/// and independent of the map/hash iteration order. Assumption identifiers must
/// be unique; duplicates are refused fail-closed.
pub fn relevant_closure(
    goal_vars: &BTreeSet<String>,
    assumptions: &[(String, BTreeSet<String>)],
) -> Result<ClosureResult, ClosureRefusal> {
    let mut seen_ids = BTreeSet::new();
    for (id, _) in assumptions {
        if !seen_ids.insert(id.clone()) {
            return refusal(
                "duplicate-assumption-id",
                format!("assumption id `{id}` appears more than once"),
            );
        }
    }
    let mut active = goal_vars.clone();
    let mut retained_flags = vec![false; assumptions.len()];
    let mut rounds = 0usize;
    let mut changed = true;
    while changed {
        changed = false;
        rounds += 1;
        for (index, (_, vars)) in assumptions.iter().enumerate() {
            if retained_flags[index] {
                continue;
            }
            if vars.is_empty() {
                continue;
            }
            if vars.iter().any(|var| active.contains(var)) {
                retained_flags[index] = true;
                for var in vars {
                    active.insert(var.clone());
                }
                changed = true;
            }
        }
        if rounds > assumptions.len() + 1 {
            return refusal(
                "closure-non-termination",
                "fixed-point iteration exceeded assumption count",
            );
        }
    }
    let mut retained = Vec::new();
    let mut eliminated = Vec::new();
    for (index, (id, _)) in assumptions.iter().enumerate() {
        if retained_flags[index] {
            retained.push(id.clone());
        } else {
            eliminated.push(id.clone());
        }
    }
    let initial_assumptions = assumptions.len();
    let retained_assumptions = retained.len();
    let eliminated_assumptions = eliminated.len();
    let reduction_ppm = if initial_assumptions == 0 {
        0
    } else {
        (eliminated_assumptions as u64).saturating_mul(1_000_000) / initial_assumptions as u64
    };
    Ok(ClosureResult {
        goal_vars: goal_vars.iter().cloned().collect(),
        active_vars: active.into_iter().collect(),
        retained,
        eliminated,
        initial_assumptions,
        retained_assumptions,
        eliminated_assumptions,
        closure_rounds: rounds,
        reduction_ppm,
    })
}

/// Variable set of an existing [`LinearForm`]: all atoms with a nonzero
/// coefficient. The constant term is not a variable.
pub fn linear_form_vars(form: &LinearForm) -> BTreeSet<String> {
    form.atoms().cloned().collect()
}

/// Adapter over existing linear-form structures.
pub fn relevant_assumption_closure_linear(
    goal: &LinearForm,
    assumptions: &[(String, LinearForm)],
) -> Result<ClosureResult, ClosureRefusal> {
    let goal_vars = linear_form_vars(goal);
    let sets: Vec<(String, BTreeSet<String>)> = assumptions
        .iter()
        .map(|(id, form)| (id.clone(), linear_form_vars(form)))
        .collect();
    relevant_closure(&goal_vars, &sets)
}

/// Parsed linear-inequality system constraint closure input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSystem {
    pub goal_vars: BTreeSet<String>,
    pub assumptions: Vec<(String, BTreeSet<String>)>,
}

fn vars_from_left(left: &str) -> Result<BTreeSet<String>, ClosureRefusal> {
    let mut vars = BTreeSet::new();
    for token in left.split_whitespace() {
        let Some((name, coefficient)) = token.split_once('=') else {
            return refusal(
                "malformed-constraint",
                format!("term `{token}` is not `<name>=<coefficient>`"),
            );
        };
        if name.is_empty() || coefficient.is_empty() {
            return refusal(
                "malformed-constraint",
                format!("term `{token}` has an empty name or coefficient"),
            );
        }
        if coefficient != "0/1" && coefficient != "0" {
            vars.insert(name.to_string());
        }
    }
    Ok(vars)
}

/// Parse a committed `tekmerion-linear-bound-system/v1` document into the goal
/// variable set and named assumption variable sets.
pub fn parse_linear_bound_system(text: &str) -> Result<ParsedSystem, ClosureRefusal> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() < 6 {
        return refusal("malformed-system", "document has fewer than six lines");
    }
    if lines[0] != "tekmerion-linear-bound-system/v1" {
        return refusal(
            "unsupported-header",
            format!("unexpected header `{}`", lines[0]),
        );
    }
    if lines[1] != "claim=linear-inequality-system" {
        return refusal(
            "unsupported-claim",
            format!("unexpected claim line `{}`", lines[1]),
        );
    }
    let Some(vars_line) = lines[2].strip_prefix("vars=") else {
        return refusal("malformed-system", "missing vars= line");
    };
    let declared: BTreeSet<String> = vars_line.split_whitespace().map(str::to_string).collect();
    let Some(eq_count_text) = lines[3].strip_prefix("equalities=") else {
        return refusal("malformed-system", "missing equalities= line");
    };
    let eq_count: usize = eq_count_text.parse().map_err(|_| {
        ClosureRefusal::new(
            "malformed-system",
            format!("invalid equality count `{eq_count_text}`"),
        )
    })?;
    let mut cursor = 4usize;
    if lines.len() < cursor + eq_count + 2 {
        return refusal("malformed-system", "truncated equality section");
    }
    let mut assumptions = Vec::new();
    for index in 0..eq_count {
        let line = lines[cursor];
        let Some(rest) = line.strip_prefix("equality=") else {
            return refusal(
                "malformed-system",
                format!("expected equality line at {}", cursor + 1),
            );
        };
        let Some((id, body)) = rest.split_once(' ') else {
            return refusal("malformed-system", "equality line lacks id");
        };
        let Some((left, _right)) = body.split_once(" = ") else {
            return refusal("malformed-system", "equality line lacks ` = `");
        };
        let vars = vars_from_left(left)?;
        assumptions.push((id.to_string(), vars));
        cursor += 1;
    }
    let Some(ineq_count_text) = lines[cursor].strip_prefix("inequalities=") else {
        return refusal("malformed-system", "missing inequalities= line");
    };
    let ineq_count: usize = ineq_count_text.parse().map_err(|_| {
        ClosureRefusal::new(
            "malformed-system",
            format!("invalid inequality count `{ineq_count_text}`"),
        )
    })?;
    cursor += 1;
    if lines.len() < cursor + ineq_count + 1 {
        return refusal("malformed-system", "truncated inequality section");
    }
    for _ in 0..ineq_count {
        let line = lines[cursor];
        let Some(rest) = line.strip_prefix("inequality=") else {
            return refusal(
                "malformed-system",
                format!("expected inequality line at {}", cursor + 1),
            );
        };
        let Some((id, body)) = rest.split_once(' ') else {
            return refusal("malformed-system", "inequality line lacks id");
        };
        let Some((left, _right)) = body.split_once(" <= ") else {
            return refusal("malformed-system", "inequality line lacks ` <= `");
        };
        let vars = vars_from_left(left)?;
        assumptions.push((id.to_string(), vars));
        cursor += 1;
    }
    let target_line = lines[cursor];
    let Some(rest) = target_line.strip_prefix("target ") else {
        return refusal("malformed-system", "missing target line");
    };
    let Some((left, _right)) = rest.split_once(" <= ") else {
        return refusal("malformed-system", "target line lacks ` <= `");
    };
    let goal_vars = vars_from_left(left)?;
    for var in &goal_vars {
        if !declared.contains(var) {
            return refusal(
                "undeclared-variable",
                format!("goal variable `{var}` is not declared in vars="),
            );
        }
    }
    for (id, vars) in &assumptions {
        for var in vars {
            if !declared.contains(var) {
                return refusal(
                    "undeclared-variable",
                    format!("variable `{var}` in assumption `{id}` is not declared"),
                );
            }
        }
    }
    Ok(ParsedSystem {
        goal_vars,
        assumptions,
    })
}

#[derive(Debug, Clone)]
pub struct FixtureClosureMeasurement {
    pub case_id: String,
    pub closure: ClosureResult,
}

impl FixtureClosureMeasurement {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("case_id", Json::Str(self.case_id.clone())),
            ("closure", self.closure.to_json()),
        ])
    }
}

/// Parse every case in a committed linear-bound fixture document and compute
/// the relevant assumption closure for each case (only cases that carry a
/// `system` string are used; refusal cases with no system are skipped and
/// counted).
pub fn measure_fixture_document(
    doc: &Json,
) -> Result<(Vec<FixtureClosureMeasurement>, usize), ClosureRefusal> {
    let Some(cases) = doc.get_array("cases") else {
        return refusal("missing-cases", "fixture document has no cases array");
    };
    let mut out = Vec::new();
    let mut skipped = 0usize;
    for case in cases {
        let Some(system) = case.get_str("system") else {
            skipped += 1;
            continue;
        };
        let Some(case_id) = case.get_str("id") else {
            return refusal("missing-case-id", "fixture case has no id");
        };
        let parsed = parse_linear_bound_system(system)?;
        let closure = relevant_closure(&parsed.goal_vars, &parsed.assumptions)?;
        out.push(FixtureClosureMeasurement {
            case_id: case_id.to_string(),
            closure,
        });
    }
    Ok((out, skipped))
}

fn default_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

/// Build the deterministic closure report over the committed fixture. Missing
/// or malformed inputs fail closed.
pub fn build_report(root: &Path) -> Result<Json, ClosureRefusal> {
    let path = root.join(DEFAULT_FIXTURE_REL);
    let bytes = fs::read(&path).map_err(|error| {
        ClosureRefusal::new(
            "missing-input",
            format!("cannot read {}: {error}", path.display()),
        )
    })?;
    let doc = json::parse_exact(&bytes).map_err(|error| {
        ClosureRefusal::new("invalid-json", format!("{DEFAULT_FIXTURE_REL}: {error}"))
    })?;
    let (measurements, skipped) = measure_fixture_document(&doc)?;
    let total_assumptions: usize = measurements
        .iter()
        .map(|m| m.closure.initial_assumptions)
        .sum();
    let retained_assumptions: usize = measurements
        .iter()
        .map(|m| m.closure.retained_assumptions)
        .sum();
    let eliminated_assumptions: usize = measurements
        .iter()
        .map(|m| m.closure.eliminated_assumptions)
        .sum();
    let reduction_ppm = if total_assumptions == 0 {
        0
    } else {
        (eliminated_assumptions as u64).saturating_mul(1_000_000) / total_assumptions as u64
    };
    let stress = synthetic_46_assumption_stress()?;
    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "scope",
            Json::Str(
                "Rust-native generic variable-sharing relevant-assumption closure over existing linear-form and committed linear-bound-system representations; prototype only, not wired into the OCaml bridge"
                    .to_string(),
            ),
        ),
        ("fixture_path", Json::Str(DEFAULT_FIXTURE_REL.to_string())),
        (
            "fixtures",
            Json::Arr(measurements.iter().map(FixtureClosureMeasurement::to_json).collect()),
        ),
        (
            "totals",
            Json::object([
                ("cases_measured", Json::UInt(measurements.len() as u64)),
                ("cases_without_system_skipped", Json::UInt(skipped as u64)),
                ("assumptions_initial_sum", Json::UInt(total_assumptions as u64)),
                ("assumptions_retained_sum", Json::UInt(retained_assumptions as u64)),
                ("assumptions_eliminated_sum", Json::UInt(eliminated_assumptions as u64)),
                ("assumption_reduction_ppm", Json::UInt(reduction_ppm)),
            ]),
        ),
        ("synthetic_stage0_stress", stress.to_json()),
        (
            "production_blocker",
            Json::Str(
                "OCaml bridge production wiring is blocked by active T11.135.1 root-elimination/decide-outside WIP and the protected tools/bridge_fwd_mont.ml; no HOL/proof build was run and no bridge code was touched"
                    .to_string(),
            ),
        ),
        (
            "limitations",
            Json::Arr(
                [
                    "The closure is a variable-sharing syntactic relevance filter; it does not by itself decide or prove any obligation.",
                    "Fixture measurements are exact counts over committed linear-bound system text; synthetic stress data is labelled synthetic and is not a committed measurement.",
                    "No production bridge integration or memory reduction on an OCaml run is claimed.",
                ]
                .iter()
                .map(|text| Json::Str((*text).to_string()))
                .collect(),
            ),
        ),
    ]))
}

/// Synthetic 46-assumption stress case modelling the Stage-0 closure shape
/// (46 assumptions, a small goal and a short transitive chain). Clearly
/// labelled synthetic in the report.
fn synthetic_46_assumption_stress() -> Result<ClosureResult, ClosureRefusal> {
    let mut goal = BTreeSet::new();
    goal.insert("goal_x".to_string());
    let mut assumptions = Vec::new();
    // Six relevant assumptions forming a chain goal_x -> v1 -> ... -> v6.
    let mut previous = "goal_x".to_string();
    for index in 1..=6 {
        let next = format!("chain_v{index}");
        let mut vars = BTreeSet::new();
        vars.insert(previous.clone());
        vars.insert(next.clone());
        assumptions.push((format!("relevant_{index}"), vars));
        previous = next;
    }
    // Forty unrelated assumptions over disjoint variable pairs.
    for index in 0..40 {
        let mut vars = BTreeSet::new();
        vars.insert(format!("unrelated_a{index}"));
        vars.insert(format!("unrelated_b{index}"));
        assumptions.push((format!("unrelated_{index}"), vars));
    }
    relevant_closure(&goal, &assumptions)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = default_root();
    let mut json_output = true;
    let mut index = 0usize;
    while index < argv.len() {
        match argv[index].as_str() {
            "--root" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("assumption_closure: --root needs a directory");
                    return 2;
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--json" => {
                json_output = true;
                index += 1;
            }
            "--help" | "-h" => {
                println!(
                    "usage: assumption_closure [--json] [--root <dir>]\n\
                     Emits deterministic relevant-assumption closure measurements for T11.124.4.\n\
                     Not on the verdict path; OCaml bridge wiring is blocked by T11.135.1 WIP."
                );
                return 0;
            }
            other => {
                eprintln!("assumption_closure: unknown argument {other}");
                return 2;
            }
        }
    }
    match build_report(&root) {
        Ok(report) => {
            if json_output {
                println!("{}", json::encode(&report));
            }
            0
        }
        Err(error) => {
            eprintln!("assumption_closure: REFUSED {}", error);
            1
        }
    }
}
