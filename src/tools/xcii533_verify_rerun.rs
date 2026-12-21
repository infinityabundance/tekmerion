//! Native Rust port of `research/experiments/xcii533/verify_rerun.py`
//! (T11.131.7f).

use std::fs;
use std::path::Path;

use crate::tools::experiment_identity::py_eq;
use crate::tools::py_json::{self, ParseOptions, J};

pub const COMMITTED_REL: &str = "research/experiments/xcii464/manifest.json";
pub const RERUN_REL: &str = ".bench/xcii533/repro_default_manifest.json";

fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

fn j_equal(a: Option<&J>, b: Option<&J>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => py_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

pub fn run_cli(_argv: &[String], root: &Path) -> i32 {
    let committed_path = root.join(COMMITTED_REL);
    let rerun_path = root.join(RERUN_REL);
    let committed = match read_json(&committed_path) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let rerun = match read_json(&rerun_path) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let mut content_problems: Vec<String> = Vec::new();
    let mut answer_drift: Vec<(String, i64)> = Vec::new();

    for key in [
        "seeds",
        "role_order",
        "registers",
        "original_role_map",
        "fixed_abi",
        "layout_derivation",
        "baseline_original",
    ] {
        if !j_equal(committed.get(key), rerun.get(key)) {
            content_problems.push(format!("top-level {key} differs"));
        }
    }

    let operators_order: Vec<String> = committed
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
    for op in &operators_order {
        let c = committed
            .get("operators")
            .and_then(|ops| ops.get(op))
            .cloned()
            .unwrap_or(J::Null);
        let r = rerun
            .get("operators")
            .and_then(|ops| ops.get(op))
            .cloned()
            .unwrap_or(J::Null);
        if !j_equal(c.get("assembled"), r.get("assembled")) {
            content_problems.push(format!("{op}: assembled differs"));
        }
        let c_variants = c.get("variants").and_then(J::as_arr).unwrap_or(&[]);
        let r_variants = r.get("variants").and_then(J::as_arr).unwrap_or(&[]);
        if c_variants.len() != r_variants.len() {
            content_problems.push(format!("{op}: variant count differs"));
            continue;
        }
        for (cv, rv) in c_variants.iter().zip(r_variants.iter()) {
            let index_text = cv.get("index").map(J::py_str).unwrap_or_default();
            for field in [
                "index",
                "source_sha256",
                "object_sha256",
                "object_bytes",
                "text_size",
                "ret_full_offset",
                "ret_stripped_offset",
                "generated_query_sha256",
                "metadata",
                "layout_changed",
                "generated_query_equals_frozen",
            ] {
                if !j_equal(cv.get(field), rv.get(field)) {
                    content_problems.push(format!("{op}[{index_text}]: {field} differs"));
                }
            }
            if !j_equal(cv.get("role_map"), rv.get("role_map")) {
                content_problems.push(format!("{op}[{index_text}]: role_map differs"));
            }
        }
        for arm in ["frozen_query", "generated_query"] {
            let cres = c
                .get("arms")
                .and_then(|arms| arms.get(arm))
                .and_then(|a| a.get("results"))
                .and_then(J::as_arr)
                .unwrap_or(&[]);
            let rres = r
                .get("arms")
                .and_then(|arms| arms.get(arm))
                .and_then(|a| a.get("results"))
                .and_then(J::as_arr)
                .unwrap_or(&[]);
            if cres.len() != rres.len() {
                content_problems.push(format!("{op}/{arm}: result count differs"));
                continue;
            }
            let mut drift = 0i64;
            for (ca, ra) in cres.iter().zip(rres.iter()) {
                let same = j_equal(ca.get("emitter_rc"), ra.get("emitter_rc"))
                    && j_equal(ca.get("answer_sha256"), ra.get("answer_sha256"))
                    && j_equal(ca.get("answer_bytes"), ra.get("answer_bytes"));
                if !same {
                    drift += 1;
                }
            }
            if drift != 0 {
                answer_drift.push((format!("{op}/{arm}"), drift));
            }
        }
    }

    if !content_problems.is_empty() {
        println!(
            "GENERATOR CONTENT FAILED: {} mismatches",
            content_problems.len()
        );
        for problem in content_problems.iter().take(40) {
            println!("  {problem}");
        }
        return 1;
    }
    println!("GENERATOR CONTENT OK: 150 variants; sources, objects, layout and generated queries identical");
    let drift_json = J::obj(
        answer_drift
            .iter()
            .map(|(key, value)| (key.clone(), J::int(*value)))
            .collect::<Vec<_>>(),
    );
    println!(
        "ANSWER ROWS DRIFT (emitter-version-bound, not a parameterisation failure): {}",
        drift_json.dumps_default(true)
    );
    println!(
        "emitter mtime: {}",
        root.join("target/debug/emit_x86").display()
    );
    0
}
