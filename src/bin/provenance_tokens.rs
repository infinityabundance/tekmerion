//! `provenance_tokens` — token-level provenance measurement (XCII.37).
//!
//! **Not on the native verdict path.**
//!
//! Re-emits every accepted answer with the current tree, measures the longest
//! common contiguous token run against the task's own upstream proof using
//! [`tekmerion::tools::provenance`], and writes one CSV row per task.
//!
//! Usage:
//!   provenance_tokens --audit AUDIT_JSON --coverage COVERAGE_CSV \
//!       --bench BENCH_ROOT --emit-dir DIR --extra EXTRA_TASKS --out CSV
//!
//! `--extra` names one task id per line that is not in the audit yet (the 14
//! XCII.36 acceptances); their upstream proof is derived from the id.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::provenance::{classify_coverage, token_overlap, token_span};
use tekmerion::tools::sha256;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn arg(args: &[String], name: &str) -> String {
    let at = args
        .iter()
        .position(|a| a == name)
        .unwrap_or_else(|| panic!("missing {name}"));
    args.get(at + 1)
        .cloned()
        .unwrap_or_else(|| panic!("missing value for {name}"))
}

/// `arm.bignum_mux_4.BIGNUM_MUX_4_CORRECT` -> `arm/bignum_mux_4.ml`.
fn derive_upstream(task: &str) -> String {
    let mut parts = task.split('.');
    let arch = parts.next().unwrap_or("arm");
    let routine = parts.next().unwrap_or(task);
    format!("{arch}/{routine}.ml")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let audit_path = arg(&args, "--audit");
    let coverage_path = arg(&args, "--coverage");
    let bench = PathBuf::from(arg(&args, "--bench"));
    let emit_dir = PathBuf::from(arg(&args, "--emit-dir"));
    let extra_path = arg(&args, "--extra");
    let out_path = arg(&args, "--out");
    let spent_manifest = args
        .iter()
        .position(|a| a == "--spent-manifest")
        .map(|at| args[at + 1].clone());

    fs::create_dir_all(&emit_dir).expect("create emit dir");

    let audit_bytes = fs::read(&audit_path).expect("read audit");
    let audit = json::parse(&audit_bytes).expect("parse audit");
    let mut upstream: BTreeMap<String, String> = BTreeMap::new();
    let mut audit_sha: BTreeMap<String, String> = BTreeMap::new();
    for entry in audit
        .get("tasks")
        .and_then(Json::as_array)
        .expect("audit tasks")
    {
        let task = entry.get("task").and_then(Json::as_str).expect("task");
        let up = entry
            .get("own_upstream")
            .and_then(Json::as_str)
            .expect("own_upstream");
        let sha = entry
            .get("answer_sha256")
            .and_then(Json::as_str)
            .expect("answer_sha256");
        upstream.insert(task.to_string(), up.to_string());
        audit_sha.insert(task.to_string(), sha.to_string());
    }

    let mut ledger: BTreeMap<String, String> = BTreeMap::new();
    for line in fs::read_to_string(&coverage_path)
        .expect("read coverage")
        .lines()
        .skip(1)
    {
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() >= 7 && fields[4].trim_matches('"') == "official_accepted" {
            ledger.insert(
                fields[0].trim_matches('"').to_string(),
                fields[6].trim_matches('"').to_string(),
            );
        }
    }

    for line in fs::read_to_string(&extra_path).expect("read extra").lines() {
        let task = line.trim();
        if !task.is_empty() && !task.starts_with('#') {
            upstream
                .entry(task.to_string())
                .or_insert_with(|| derive_upstream(task));
        }
    }

    let emit = repo().join("target/debug/emit");
    let emit_x86 = repo().join("target/debug/emit_x86");
    let mut tasks: Vec<String> = upstream.keys().cloned().collect();
    tasks.sort();

    let mut csv = String::from(
        "task,arch,ledger,body_tokens,token_run,token_coverage,token_lcs,lcs_coverage,provenance,answer_sha256,audit_sha_match\n",
    );
    let mut mismatches = Vec::new();
    for task in &tasks {
        let arch = task.split('.').next().unwrap_or("arm");
        let bin = if arch == "arm" { &emit } else { &emit_x86 };
        let out = emit_dir.join(format!("{task}.txt"));
        let mut command = Command::new(bin);
        command.args(["--task", task, "--mode", "answer", "--out"]);
        command.arg(&out);
        if let Some(manifest) = &spent_manifest {
            command.args(["--spent", "--spent-manifest", manifest]);
        }
        let status = command.status().expect("run emitter");
        if !status.success() {
            panic!("emit failed for {task}");
        }
        let bytes = fs::read(&out).expect("read emitted answer");
        let answer_sha = sha256::hex(&bytes);
        let answer = String::from_utf8_lossy(&bytes);
        let up_rel = &upstream[task];
        let (up_arch, up_name) = up_rel.split_once('/').expect("own_upstream arch/name");
        let up_path = bench.join(up_arch).join("proofs").join(up_name);
        let up_text = fs::read_to_string(&up_path)
            .unwrap_or_else(|e| panic!("{}: {e}", up_path.display()));
        let span = token_span(&answer, &up_text);
        let overlap = token_overlap(&answer, &up_text);
        let ledger_class = ledger.get(task).cloned().unwrap_or_else(|| "unledgered".into());
        let match_str = match audit_sha.get(task) {
            Some(known) if *known == answer_sha => "match".to_string(),
            Some(_) => {
                mismatches.push(task.clone());
                "mismatch".to_string()
            }
            None => "not-in-audit".to_string(),
        };
        csv.push_str(&format!(
            "{task},{arch},{ledger_class},{},{},{:.6},{},{:.6},{},{answer_sha},{match_str}\n",
            span.body_tokens,
            span.token_run,
            span.coverage(),
            overlap.token_lcs,
            overlap.coverage(),
            classify_coverage(overlap.coverage()).as_str()
        ));
    }

    fs::write(&out_path, csv).expect("write csv");
    println!("tasks={}", tasks.len());
    println!("audit_entries={}", audit_sha.len());
    println!("audit_sha_mismatches={} {:?}", mismatches.len(), mismatches);
}
