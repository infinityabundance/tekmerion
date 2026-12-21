//! Native Rust port of `research/experiments/xcii533/append_receipt_s9.py`
//! (T11.131.7f).
//!
//! Note: the Python prototype references `freeze_run.DIGEST_KEYS`, which is
//! not defined in the current `freeze_run.py`; the three keys are the ones in
//! its `DIGEST_LABEL` (emitter_sha256, pass_close_sha256, git_revision). The
//! Rust port uses those three documented keys.

use std::collections::BTreeMap;
use std::fs;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::process::Command;

use crate::tools::experiment_identity;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::xcii533_freeze;

pub const MANIFEST_REL: &str = "research/experiments/xcii533/variant-manifest.json";
pub const FREEZE_REL: &str = "research/experiments/xcii533/sweep-freeze.json";
pub const RECEIPT_REL: &str = "research/receipts/xcii533-heldout-seed.md";
pub const BENCH_REL: &str = ".bench/xcii533";
pub const DIGEST_KEYS: &[&str] = &["emitter_sha256", "pass_close_sha256", "git_revision"];

fn abbrev(op: &str) -> &'static str {
    match op {
        "register_permutation" => "reg",
        "schedule_reordering" => "sched",
        "instruction_substitution" => "subst",
        _ => "",
    }
}

fn digest_label(key: &str) -> &'static str {
    match key {
        "emitter_sha256" => "`target/debug/emit_x86` sha256",
        "pass_close_sha256" => "`src/tools/arith_derive/pass_close.rs` sha256",
        "git_revision" => "git revision",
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
            (Some(_), Some(p)) if i == p + 1 => prev = Some(i),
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

fn pct(n: i64, d: i64) -> String {
    if d == 0 {
        "—".to_string()
    } else {
        format!("{:.1}%", 100.0 * n as f64 / d as f64)
    }
}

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

fn field_or_null(value: &J, key: &str) -> J {
    value.get(key).cloned().unwrap_or(J::Null)
}

pub fn main_run(root: &Path) -> i32 {
    let manifest_path = root.join(MANIFEST_REL);
    let freeze_path = root.join(FREEZE_REL);
    let receipt_path = root.join(RECEIPT_REL);
    let bench = root.join(BENCH_REL);
    let manifest = match fs::read_to_string(&manifest_path) {
        Ok(text) => match py_json::parse(&text, ParseOptions::relaxed()) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("{error:?}");
                return 1;
            }
        },
        Err(error) => {
            eprintln!("cannot read {}: {error}", manifest_path.display());
            return 1;
        }
    };
    let frozen = match fs::read_to_string(&freeze_path) {
        Ok(text) => match py_json::parse(&text, ParseOptions::relaxed()) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("{error:?}");
                return 1;
            }
        },
        Err(error) => {
            eprintln!("cannot read {}: {error}", freeze_path.display());
            return 1;
        }
    };
    let variants = manifest.get("variants").and_then(J::as_arr).unwrap_or(&[]);

    #[derive(Clone, Copy, Default)]
    struct Counts {
        total: i64,
        checked: i64,
        refused: i64,
        crashed: i64,
        not_run: i64,
        attempted: i64,
    }
    let mut counts: BTreeMap<String, Counts> = BTreeMap::new();
    let mut count_order: Vec<String> = Vec::new();
    for entry in variants {
        let op = entry
            .get("operator")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        if !counts.contains_key(&op) {
            count_order.push(op.clone());
        }
        let bucket = counts.entry(op).or_default();
        bucket.total += 1;
        let status = entry.get("kernel_status").and_then(J::as_str).unwrap_or("");
        if status == "checked" {
            bucket.checked += 1;
        } else if status == "not-run" {
            bucket.not_run += 1;
        } else if status == "tactic-failed" || truthy(entry.get("verdict_line")) {
            bucket.refused += 1;
        } else {
            bucket.crashed += 1;
        }
        if status != "not-run" {
            bucket.attempted += 1;
        }
    }
    let ops: Vec<String> = manifest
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
    for op in &ops {
        if !counts.contains_key(op) {
            counts.insert(op.clone(), Counts::default());
            count_order.push(op.clone());
        }
    }

    let live = match xcii533_freeze::compute_freeze(root) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let changed: Vec<String> = DIGEST_KEYS
        .iter()
        .filter(|key| {
            let f = field_or_null(&frozen, key);
            let l = field_or_null(&live, key);
            !experiment_identity::py_eq(&f, &l)
        })
        .map(|key| (*key).to_string())
        .collect();

    let total_not_run: i64 = counts.values().map(|b| b.not_run).sum();
    let total_checked: i64 = counts.values().map(|b| b.checked).sum();
    let total_attempted: i64 = counts.values().map(|b| b.attempted).sum();
    let total = variants.len() as i64;
    let tactic: Vec<(String, i64)> = variants
        .iter()
        .filter(|e| e.get("kernel_status").and_then(J::as_str) == Some("tactic-failed"))
        .map(|e| {
            (
                e.get("operator")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
                e.get("index").and_then(J::as_i64).unwrap_or(0),
            )
        })
        .collect();
    let mut remaining: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for op in &ops {
        let indices: Vec<i64> = variants
            .iter()
            .filter(|e| {
                e.get("operator").and_then(J::as_str) == Some(op.as_str())
                    && e.get("kernel_status").and_then(J::as_str) == Some("not-run")
            })
            .map(|e| e.get("index").and_then(J::as_i64).unwrap_or(0))
            .collect();
        remaining.insert(op.clone(), indices);
    }

    let git_status = Command::new("git")
        .arg("--no-optional-locks")
        .arg("status")
        .arg("--short")
        .current_dir(root)
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default();

    let mut lines: Vec<String> = Vec::new();
    let mut add = |line: &str| lines.push(line.to_string());
    add("");
    add("---");
    add("");
    add("## 9. Pre-run freeze and completion (T11.92.1 + T11.92.3, 2026-12-12)");
    add("");
    add("The remainder of the held-out sweep ran only after a **pre-run freeze**.");
    add("`research/experiments/xcii533/freeze_run.py --write` recorded");
    add("`research/experiments/xcii533/sweep-freeze.json`; `run_sweep.py` verifies");
    add("it before the first variant and re-verifies it after the last, and");
    add("**refuses to start** when the file is missing or any recorded digest or");
    add("git revision differs from the live tree. The refusal is covered by");
    add("`research/experiments/xcii533/test_freeze_refusal.py` (six cases: missing");
    add("file, emitter digest, `pass_close.rs` digest, git revision, a matching");
    add("freeze, and an end-to-end `run_sweep.py` refusal that exits 2). No source");
    add("was changed before or during the run and the emitter was not rebuilt.");
    add("");
    add("Freeze file: `research/experiments/xcii533/sweep-freeze.json`");
    add("");
    add("| field | frozen value |");
    add("| --- | --- |");
    for key in DIGEST_KEYS {
        add(&format!(
            "| {} | `{}` |",
            digest_label(key),
            frozen
                .get(*key)
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string())
        ));
    }
    let seeds = frozen.get("seeds").cloned().unwrap_or(J::Null);
    add(&format!(
        "| seeds | register {}, schedule {}, substitution {} |",
        seeds
            .get("register_permutation")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string()),
        seeds
            .get("schedule_reordering")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string()),
        seeds
            .get("instruction_substitution")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string())
    ));
    add(&format!(
        "| manifest path | `{}` |",
        frozen
            .get("manifest_path")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string())
    ));
    add("");
    add("Freeze digests re-checked against the live tree after the run:");
    add("");
    add("| key | frozen | live | match |");
    add("| --- | --- | --- | --- |");
    for key in DIGEST_KEYS {
        let f = field_or_null(&frozen, key);
        let l = field_or_null(&live, key);
        let same = experiment_identity::py_eq(&f, &l);
        add(&format!(
            "| `{key}` | `{}` | `{}` | {} |",
            f.py_str(),
            l.py_str(),
            if same { "yes" } else { "**NO**" }
        ));
    }
    add("");
    if !changed.is_empty() {
        add(&format!(
            "**FREEZE CHANGED DURING THE RUN: {} — the run",
            changed.join(", ")
        ));
        add("is not valid as a single frozen sweep.**");
        add("");
    } else {
        add("The freeze is unchanged before and after: the remaining rows were run");
        add("against exactly one emitter and one source revision.");
        add("");
    }
    add("Completed counts by operator (from `variant-manifest.json`):");
    add("");
    add("| operator | total | attempted | checked | refused | crashed | not run |");
    add("| --- | --- | --- | --- | --- | --- | --- |");
    for op in &ops {
        let b = counts.get(op).copied().unwrap_or_default();
        add(&format!(
            "| {op} | {} | {} | {} | {} | {} | {} |",
            b.total, b.attempted, b.checked, b.refused, b.crashed, b.not_run
        ));
    }
    let sum_refused: i64 = counts.values().map(|b| b.refused).sum();
    let sum_crashed: i64 = counts.values().map(|b| b.crashed).sum();
    add(&format!(
        "| **all** | **{total}** | **{total_attempted}** | **{total_checked}** | **{sum_refused}** | **{sum_crashed}** | **{total_not_run}** |"
    ));
    add("");
    add(&format!(
        "**Remaining not-run: {total_not_run}** (asserted; {}",
        if total_not_run == 0 {
            "0 as required)."
        } else {
            "NOT zero — the sweep did not finish)."
        }
    ));
    add("");
    add("Remaining not-run indices:");
    add("");
    add("| operator | remaining not-run indices | count |");
    add("| --- | --- | --- |");
    for op in &ops {
        let idx = remaining.get(op).cloned().unwrap_or_default();
        add(&format!("| {op} | {} | {} |", ranges(&idx), idx.len()));
    }
    add("");
    add("Exact rates (checked / attempted; attempted = checked + refused + crashed):");
    add("");
    add("| operator | attempted | checked | rate |");
    add("| --- | --- | --- | --- |");
    for op in &ops {
        let b = counts.get(op).copied().unwrap_or_default();
        add(&format!(
            "| {op} | {} | {} | **{}/{} ({})** |",
            b.attempted,
            b.checked,
            b.checked,
            b.attempted,
            pct(b.checked, b.attempted)
        ));
    }
    add(&format!(
        "| **all attempted** | **{total_attempted}** | **{total_checked}** | **{total_checked}/{total_attempted} ({})** |",
        pct(total_checked, total_attempted)
    ));
    add("");
    if !tactic.is_empty() {
        let list: Vec<String> = tactic
            .iter()
            .map(|(op, idx)| format!("{}_{:03}", abbrev(op), idx))
            .collect();
        add(&format!(
            "Kernel tactic failures (recorded as rows, not retried): {}.",
            list.join(", ")
        ));
        add("");
    }
    add(&format!(
        "Stopping point: **{}**.",
        manifest
            .get("stop")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string())
    ));
    add("");
    let resource_before = read_trimmed(&bench.join("resource_before_t1192.txt"));
    if !resource_before.is_empty() {
        add("Resource record before this continuation:");
        add("");
        add("```");
        add(&resource_before);
        add("```");
        add("");
    }
    add("`git --no-optional-locks status --short` after the run:");
    add("");
    add("```");
    add(if git_status.is_empty() {
        "(clean)"
    } else {
        &git_status
    });
    add("```");
    add("");
    add("Nothing was committed or pushed. The schedule tactic failures remain a");
    add("held-out robustness gap recorded as `refused`; the substitution rows are");
    add("no longer provisional and the schedule rows are no longer partially run.");
    add("");

    let existing = match fs::read_to_string(&receipt_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("cannot read {}: {error}", receipt_path.display());
            return 1;
        }
    };
    if existing.contains("## 9. Pre-run freeze and completion") {
        eprintln!("receipt already has §9; refusing to append twice");
        return 5;
    }
    let mut handle = match OpenOptions::new().append(true).open(&receipt_path) {
        Ok(handle) => handle,
        Err(error) => {
            eprintln!("cannot open {}: {error}", receipt_path.display());
            return 1;
        }
    };
    let _ = writeln!(handle, "{}", lines.join("\n"));

    println!("appended §9 to {RECEIPT_REL}");
    let counts_json = J::obj(
        count_order
            .iter()
            .filter_map(|op| counts.get(op).map(|b| (op, b)))
            .map(|(op, b)| {
                (
                    op.clone(),
                    J::obj(vec![
                        ("total", J::int(b.total)),
                        ("checked", J::int(b.checked)),
                        ("refused", J::int(b.refused)),
                        ("crashed", J::int(b.crashed)),
                        ("not_run", J::int(b.not_run)),
                        ("attempted", J::int(b.attempted)),
                    ]),
                )
            })
            .collect::<Vec<_>>(),
    );
    println!("counts: {}", counts_json.dumps_default(true));
    println!("not_run: {total_not_run} checked: {total_checked} attempted: {total_attempted}");
    if !changed.is_empty() {
        let rendered: Vec<String> = changed
            .iter()
            .map(|k| crate::tools::gov_util::py_repr(k))
            .collect();
        eprintln!("FREEZE CHANGED: [{}]", rendered.join(", "));
        return 4;
    }
    if total_not_run != 0 {
        eprintln!("INCOMPLETE: {total_not_run} not run");
        return 4;
    }
    0
}

pub fn run_cli(_argv: &[String], root: &Path) -> i32 {
    main_run(root)
}
