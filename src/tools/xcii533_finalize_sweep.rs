//! Native Rust port of `research/experiments/xcii533/finalize_sweep.py`
//! (T11.131.7f).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::tools::experiment_sweep::{self as sweep, CONFIG_533};
use crate::tools::py_json::J;

pub const GENERATOR_MANIFEST_REL: &str = ".bench/xcii533/generator-manifest.json";
pub const RESULTS_REL: &str = ".bench/xcii533/results.jsonl";
pub const MANIFEST_REL: &str = "research/experiments/xcii533/variant-manifest.json";

fn truthy(value: Option<&J>) -> bool {
    match value {
        Some(J::Null) | None => false,
        Some(J::Bool(b)) => *b,
        Some(J::Int(i)) => *i != 0,
        Some(J::UInt(u)) => *u != 0,
        Some(J::Str(s)) => !s.is_empty(),
        Some(J::Arr(a)) => !a.is_empty(),
        Some(J::Obj(o)) => !o.is_empty(),
        Some(J::IntKeyObj(o)) => !o.is_empty(),
        Some(J::BigInt(t)) => t != "0",
        Some(J::Float(f)) => *f != 0.0,
    }
}

pub fn read_rows(results_path: &Path) -> Result<Vec<J>, String> {
    let mut rows = Vec::new();
    if !results_path.is_file() {
        return Ok(rows);
    }
    let text = fs::read_to_string(results_path)
        .map_err(|error| format!("cannot read {}: {error}", results_path.display()))?;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut row = sweep::read_json_line(line)?;
        if row.get("kernel_status").and_then(J::as_str) == Some("no-verdict")
            && truthy(row.get("tactic_exception"))
        {
            row.insert("kernel_status", J::str("tactic-failed"));
        }
        rows.push(row);
    }
    Ok(rows)
}

pub fn finalize(root: &Path) -> Result<J, String> {
    let generator_manifest = root.join(GENERATOR_MANIFEST_REL);
    let results_path = root.join(RESULTS_REL);
    let manifest_path = root.join(MANIFEST_REL);
    let (generator_data, plan) = sweep::load_plan(&generator_manifest, CONFIG_533.operators)?;
    let rows = read_rows(&results_path)?;
    let mut stop = "wall-clock deadline reached".to_string();
    if manifest_path.is_file() {
        if let Ok(old) = sweep::read_json_file(&manifest_path) {
            if let Some(value) = old.get("stop") {
                if !matches!(value, J::Null) {
                    stop = value.py_str();
                }
            }
        }
    }
    let attempted: BTreeSet<(String, i64)> = rows
        .iter()
        .filter(|r| r.get("kernel_status").and_then(J::as_str) != Some("not-run"))
        .map(|r| {
            (
                r.get("operator")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
                r.get("index").and_then(J::as_i64).unwrap_or(0),
            )
        })
        .collect();
    if plan
        .iter()
        .all(|item| attempted.contains(&(item.operator.clone(), item.index)))
    {
        stop = format!("completed all {} variants", plan.len());
    }
    let manifest = sweep::write_manifest(
        &CONFIG_533,
        &manifest_path,
        &generator_manifest,
        &generator_data,
        &plan,
        &rows,
        &stop,
        root,
    )?;
    Ok(J::obj(vec![("manifest", manifest), ("stop", J::str(stop))]))
}

pub fn run_cli(_argv: &[String], root: &Path) -> i32 {
    match finalize(root) {
        Ok(result) => {
            let manifest = result.get("manifest").cloned().unwrap_or(J::Null);
            let counts = manifest.get("counts").cloned().unwrap_or(J::Null);
            println!("counts: {}", counts.dumps_default(true));
            println!(
                "stop: {}",
                result.get("stop").and_then(J::as_str).unwrap_or("")
            );
            0
        }
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}
