//! Native Rust port of `research/experiments/xcii548/validate_manifest.py`
//! (T11.131.7f).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::py_json::{self, ParseOptions, J};

pub const PRE_DRIFT: &str = "pre-drift";
pub const POST_DRIFT: &str = "post-drift";
pub const PHASES: &[&str] = &[PRE_DRIFT, POST_DRIFT];
pub const COUNT_FIELDS: &[&str] = &["total", "checked", "failed", "not_run", "crashed"];
pub const DEFAULT_MANIFEST_REL: &str = "research/experiments/xcii548/variant-manifest.json";

pub const EXPECTED_PRE: &[(&str, i64, i64, i64)] = &[
    ("schedule_reordering", 29, 21, 0),
    ("instruction_substitution", 18, 0, 0),
];
pub const EXPECTED_POST: &[(&str, i64, i64, i64)] = &[
    ("instruction_substitution", 30, 0, 0),
    ("register_permutation", 21, 0, 29),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Counter {
    total: i64,
    checked: i64,
    failed: i64,
    not_run: i64,
    crashed: i64,
}

impl Counter {
    fn field(&self, name: &str) -> i64 {
        match name {
            "total" => self.total,
            "checked" => self.checked,
            "failed" => self.failed,
            "not_run" => self.not_run,
            "crashed" => self.crashed,
            _ => 0,
        }
    }

    fn increment(&mut self, name: &str) {
        match name {
            "checked" => self.checked += 1,
            "failed" => self.failed += 1,
            "not_run" => self.not_run += 1,
            "crashed" => self.crashed += 1,
            _ => {}
        }
    }
}

fn bucket(status: Option<&str>) -> &'static str {
    match status {
        Some("checked") => "checked",
        Some("tactic-failed") | Some("refused") | Some("failed") => "failed",
        Some("not-run") | Some("not_run") => "not_run",
        Some("crashed") => "crashed",
        _ => "other",
    }
}

fn rows_of(doc: &J) -> Option<&Vec<J>> {
    let variants = match doc.get("variants") {
        Some(J::Arr(items)) if !items.is_empty() => Some(items),
        _ => None,
    };
    if variants.is_some() {
        return variants;
    }
    match doc.get("entries") {
        Some(J::Arr(items)) if !items.is_empty() => Some(items),
        _ => None,
    }
}

fn count_rows(doc: &J) -> (BTreeMap<String, Counter>, BTreeMap<String, Counter>) {
    let mut pre: BTreeMap<String, Counter> = BTreeMap::new();
    let mut post: BTreeMap<String, Counter> = BTreeMap::new();
    let rows = rows_of(doc);
    if let Some(rows) = rows {
        for row in rows {
            let phase = row.get("phase").and_then(J::as_str);
            let target = match phase {
                Some(PRE_DRIFT) => &mut pre,
                Some(POST_DRIFT) => &mut post,
                _ => continue,
            };
            let operator = row
                .get("operator")
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string());
            let counter = target.entry(operator).or_default();
            counter.total += 1;
            let status = row.get("kernel_status").and_then(J::as_str);
            counter.increment(bucket(status));
        }
    }
    (pre, post)
}

fn declared_counters(doc: &J, key: &str) -> BTreeMap<String, Counter> {
    let mut out = BTreeMap::new();
    if let Some(J::Obj(members)) = doc.get(key) {
        for (operator, value) in members {
            let counter = Counter {
                total: value.get("total").and_then(J::as_i64).unwrap_or(0),
                checked: value.get("checked").and_then(J::as_i64).unwrap_or(0),
                failed: value.get("failed").and_then(J::as_i64).unwrap_or(0),
                not_run: value.get("not_run").and_then(J::as_i64).unwrap_or(0),
                crashed: value.get("crashed").and_then(J::as_i64).unwrap_or(0),
            };
            out.insert(operator.clone(), counter);
        }
    }
    out
}

fn cmp_declared(
    computed: &BTreeMap<String, Counter>,
    declared: &BTreeMap<String, Counter>,
    label: &str,
    problems: &mut Vec<String>,
) {
    let mut operators: BTreeSet<String> = BTreeSet::new();
    operators.extend(computed.keys().cloned());
    operators.extend(declared.keys().cloned());
    for operator in operators {
        let got = computed.get(&operator).cloned().unwrap_or_default();
        let want = declared.get(&operator).cloned().unwrap_or_default();
        for field in COUNT_FIELDS {
            let g = got.field(field);
            let w = want.field(field);
            if g != w {
                problems.push(format!(
                    "{label}[{operator}].{field}: declared {w} != computed {g}"
                ));
            }
        }
    }
}

fn cmp_expected(
    computed: &BTreeMap<String, Counter>,
    expected: &[(&str, i64, i64, i64)],
    label: &str,
    problems: &mut Vec<String>,
) {
    let mut operators: BTreeSet<String> = BTreeSet::new();
    operators.extend(computed.keys().cloned());
    for (operator, ..) in expected {
        operators.insert((*operator).to_string());
    }
    for operator in operators {
        let got = computed.get(&operator).cloned().unwrap_or_default();
        let want = expected
            .iter()
            .find(|(op, ..)| *op == operator)
            .map(|(_, checked, failed, not_run)| (*checked, *failed, *not_run))
            .unwrap_or((0, 0, 0));
        for (field, w) in [("checked", want.0), ("failed", want.1), ("not_run", want.2)] {
            let g = got.field(field);
            if g != w {
                problems.push(format!(
                    "{label}[{operator}].{field}: receipt {w} != computed {g}"
                ));
            }
        }
    }
}

pub fn validate(doc: &J) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let rows = match rows_of(doc) {
        Some(rows) => rows,
        None => return vec!["manifest has no variants".to_string()],
    };
    for (index, row) in rows.iter().enumerate() {
        let operator = row
            .get("operator")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        let row_index = row
            .get("index")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        let label = format!("row {index} {operator}/{row_index}");
        let phase_value = row.get("phase");
        let phase = phase_value.and_then(J::as_str);
        if !phase.map(|p| PHASES.contains(&p)).unwrap_or(false) {
            let repr = phase_value
                .map(J::py_repr)
                .unwrap_or_else(|| "None".to_string());
            problems.push(format!(
                "{label}: phase {repr} is not one of ('pre-drift', 'post-drift')"
            ));
        }
        let reason_ok = row
            .get("drift_reason")
            .and_then(J::as_str)
            .map(|reason| !reason.trim().is_empty())
            .unwrap_or(false);
        if !reason_ok {
            problems.push(format!("{label}: drift_reason is empty"));
        }
    }
    let (pre, post) = count_rows(doc);
    let declared_pre = declared_counters(doc, "pre_drift_counts");
    let declared_post = declared_counters(doc, "post_drift_counts");
    cmp_declared(&pre, &declared_pre, "pre_drift_counts", &mut problems);
    cmp_declared(&post, &declared_post, "post_drift_counts", &mut problems);
    cmp_expected(&pre, EXPECTED_PRE, "pre_drift_counts", &mut problems);
    cmp_expected(&post, EXPECTED_POST, "post_drift_counts", &mut problems);

    let frozen_checked: i64 = pre.values().map(|c| c.checked).sum();
    let receipted_checked: i64 = EXPECTED_PRE.iter().map(|(_, checked, ..)| *checked).sum();
    if frozen_checked != receipted_checked {
        problems.push(format!(
            "frozen checked total {frozen_checked} != receipted {receipted_checked}"
        ));
    }
    let counted: i64 =
        pre.values().map(|c| c.total).sum::<i64>() + post.values().map(|c| c.total).sum::<i64>();
    if counted != rows.len() as i64 {
        problems.push(format!(
            "pre+post rows counted {counted} != {} variant rows",
            rows.len()
        ));
    }
    problems
}

pub fn load(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    let (read_path, display): (PathBuf, String) = match argv.first() {
        Some(arg) => {
            let path = Path::new(arg);
            let resolved = if path.is_absolute() {
                path.to_path_buf()
            } else {
                root.join(path)
            };
            (resolved, arg.clone())
        }
        None => {
            let path = root.join(DEFAULT_MANIFEST_REL);
            let display = path.to_string_lossy().into_owned();
            (path, display)
        }
    };
    let doc = match load(&read_path) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let problems = validate(&doc);
    if !problems.is_empty() {
        eprintln!("validate_manifest: REFUSED {display}");
        for problem in problems {
            eprintln!("  {problem}");
        }
        return 1;
    }
    println!(
        "validate_manifest: OK {display} (pre-drift + post-drift counts reconcile with the receipt)"
    );
    0
}
