//! Native Rust port of `research/experiments/xcii533/append_receipt.py`
//! (T11.131.7f).

use std::collections::BTreeMap;
use std::fs;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use crate::tools::py_json::{self, ParseOptions, J};

pub const MANIFEST_REL: &str = "research/experiments/xcii533/variant-manifest.json";
pub const RECEIPT_REL: &str = "research/receipts/xcii533-heldout-seed.md";
pub const BENCH_REL: &str = ".bench/xcii533";

fn abbrev(op: &str) -> &'static str {
    match op {
        "register_permutation" => "reg",
        "schedule_reordering" => "sched",
        "instruction_substitution" => "subst",
        _ => "",
    }
}

fn read_trimmed(path: &Path) -> String {
    if path.is_file() {
        fs::read_to_string(path)
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    } else {
        String::new()
    }
}

fn ranges(indices: &[i64]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut start: Option<i64> = None;
    let mut prev: Option<i64> = None;
    for &i in indices {
        match (start, prev) {
            (None, _) => {
                start = Some(i);
                prev = Some(i);
            }
            (Some(_), Some(p)) if i == p + 1 => {
                prev = Some(i);
            }
            (Some(s), Some(p)) => {
                out.push(if s == p {
                    format!("{s:03}")
                } else {
                    format!("{s:03}–{p:03}")
                });
                start = Some(i);
                prev = Some(i);
            }
            _ => {}
        }
    }
    if let (Some(s), Some(p)) = (start, prev) {
        out.push(if s == p {
            format!("{s:03}")
        } else {
            format!("{s:03}–{p:03}")
        });
    }
    if out.is_empty() {
        "none".to_string()
    } else {
        out.join(", ")
    }
}

pub fn main_run(root: &Path) -> Result<(), String> {
    let manifest_path = root.join(MANIFEST_REL);
    let receipt_path = root.join(RECEIPT_REL);
    let bench = root.join(BENCH_REL);
    let text = fs::read_to_string(&manifest_path)
        .map_err(|error| format!("cannot read {}: {error}", manifest_path.display()))?;
    let data = py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", manifest_path.display()))?;
    let variants = data.get("variants").and_then(J::as_arr).unwrap_or(&[]);
    let ops: Vec<String> = data
        .get("operators_order")
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(J::as_str)
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default();
    #[derive(Clone, Copy, Default)]
    struct Counts {
        checked: i64,
        refused: i64,
        crashed: i64,
        not_run: i64,
        total: i64,
    }
    let mut counts: BTreeMap<String, Counts> = BTreeMap::new();
    for op in &ops {
        counts.insert(op.clone(), Counts::default());
    }
    let mut remaining: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    let mut tactic: Vec<(String, i64)> = Vec::new();
    for entry in variants {
        let op = entry
            .get("operator")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let bucket = counts.entry(op.clone()).or_default();
        bucket.total += 1;
        let status = entry.get("kernel_status").and_then(J::as_str).unwrap_or("");
        if status == "checked" {
            bucket.checked += 1;
        } else if status == "not-run" {
            bucket.not_run += 1;
            remaining
                .entry(op.clone())
                .or_default()
                .push(entry.get("index").and_then(J::as_i64).unwrap_or(0));
        } else if status == "tactic-failed"
            || entry
                .get("verdict_line")
                .map(|v| !matches!(v, J::Null) && !matches!(v, J::Str(s) if s.is_empty()))
                .unwrap_or(false)
        {
            bucket.refused += 1;
            if status == "tactic-failed" {
                tactic.push((
                    op.clone(),
                    entry.get("index").and_then(J::as_i64).unwrap_or(0),
                ));
            }
        } else {
            bucket.crashed += 1;
        }
    }

    let mut lines: Vec<String> = Vec::new();
    let mut add = |line: &str| lines.push(line.to_string());
    add("");
    add("---");
    add("");
    add("## 7. Continuation (same day) — register 50/50; schedule/substitution partial");
    add("");
    add("This section is **appended**; it supersedes the per-operator counts in §3 for the");
    add("rows below. Same rules: one HOL process at a time,");
    add("`tools/cap.sh --timeout 900 3G --`, no commit or push.");
    add("");
    add("Resource record for the continuation:");
    add("");
    add("```");
    let resource = read_trimmed(&bench.join("resource_after_cont.txt"));
    add(if resource.is_empty() {
        "(not captured)"
    } else {
        &resource
    });
    add("```");
    add("");
    add("Updated counts by operator (checked / refused / crashed / not run):");
    add("");
    add("| operator | total | checked | refused | crashed | not run |");
    add("| --- | --- | --- | --- | --- | --- |");
    for op in &ops {
        let b = counts.get(op).copied().unwrap_or_default();
        add(&format!(
            "| {op} | {} | {} | {} | {} | {} |",
            b.total, b.checked, b.refused, b.crashed, b.not_run
        ));
    }
    let total_checked: i64 = counts.values().map(|b| b.checked).sum();
    add("");
    add(&format!(
        "**register_permutation is {}/50 checked.**",
        counts
            .get("register_permutation")
            .map(|b| b.checked)
            .unwrap_or(0)
    ));
    add("");
    add("Remaining `not-run` indices (a clean prefix per operator, so the first undone");
    add("index is the next to run):");
    add("");
    add("| operator | remaining not-run indices | count |");
    add("| --- | --- | --- |");
    for op in &ops {
        let idx = remaining.get(op).cloned().unwrap_or_default();
        add(&format!("| {op} | {} | {} |", ranges(&idx), idx.len()));
    }
    add("");
    if !tactic.is_empty() {
        let list: Vec<String> = tactic
            .iter()
            .map(|(op, idx)| format!("{}_{:03}", abbrev(op), idx))
            .collect();
        add(&format!(
            "Kernel tactic failures (a row, not skipped): {}.",
            list.join(", ")
        ));
        add("");
    }
    let total_refused: i64 = counts.values().map(|b| b.refused).sum();
    let total_crashed: i64 = counts.values().map(|b| b.crashed).sum();
    let total_not_run: i64 = counts.values().map(|b| b.not_run).sum();
    add(&format!(
        "Total rows with a kernel outcome: {total_checked} checked, {total_refused} refused, {total_crashed} crashed, {total_not_run} not run."
    ));
    add("");
    let stop = data
        .get("stop")
        .map(J::py_str)
        .unwrap_or_else(|| "None".to_string());
    add(&format!("Stopping point: **{stop}**."));
    add("");
    add("Standard `madd` digest after the continuation:");
    add("");
    add("```");
    let std_sha = read_trimmed(&bench.join("std_after_cont.sha"));
    let std_bytes = read_trimmed(&bench.join("std_after_cont.bytes"));
    add(&format!("{std_sha}  {std_bytes} B"));
    add("```");
    add("");
    add("`git --no-optional-locks status --short`:");
    add("");
    add("```");
    let git_status = read_trimmed(&bench.join("git_status_after_cont.txt"));
    add(&git_status);
    add("```");
    add("");
    add("Boundary: still **same-algorithm mutations** (register permutation, independence-checked schedule reordering, dead-flag-guarded substitution), not");
    add("blind synthesis. `status=checked hyp=0 frees=0 axiom_mask=1,2,3` proves the");
    add("mutated object's own statement; strict admission remains a separate identity gate");
    add("(`ConclusionMismatch`/`ObjectMismatch`). The schedule tactic failures are a");
    add("held-out robustness gap, recorded as `refused`, not hidden.");

    if let Some(parent) = receipt_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut handle = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&receipt_path)
        .map_err(|error| format!("cannot open {}: {error}", receipt_path.display()))?;
    writeln!(handle, "{}", lines.join("\n"))
        .map_err(|error| format!("cannot write {}: {error}", receipt_path.display()))?;

    println!("appended to {RECEIPT_REL}");
    let counts_json = J::obj(
        counts
            .iter()
            .map(|(op, b)| {
                (
                    op.clone(),
                    J::obj(vec![
                        ("checked", J::int(b.checked)),
                        ("refused", J::int(b.refused)),
                        ("crashed", J::int(b.crashed)),
                        ("not_run", J::int(b.not_run)),
                        ("total", J::int(b.total)),
                    ]),
                )
            })
            .collect::<Vec<_>>(),
    );
    println!("{}", counts_json.dumps_default(true));
    Ok(())
}

pub fn run_cli(_argv: &[String], root: &Path) -> i32 {
    match main_run(root) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}
