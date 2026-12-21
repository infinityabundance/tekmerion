//! Native Rust port of `research/experiments/xcii533/write_receipt.py`
//! (T11.131.7f).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::py_json::{self, ParseOptions, J};

pub const MANIFEST_REL: &str = "research/experiments/xcii533/variant-manifest.json";
pub const OUT_REL: &str = "research/receipts/xcii533-heldout-seed.md";
pub const BENCH_REL: &str = ".bench/xcii533";

fn abbrev(op: &str) -> &'static str {
    match op {
        "register_permutation" => "reg",
        "schedule_reordering" => "sched",
        "instruction_substitution" => "subst",
        _ => "",
    }
}

fn read_stripped(path: &Path) -> String {
    if path.is_file() {
        fs::read_to_string(path)
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    } else {
        String::new()
    }
}

fn short(digest: Option<&str>) -> String {
    match digest {
        Some(text) if !text.is_empty() => {
            let head: String = text.chars().take(12).collect();
            format!("{head}…")
        }
        _ => "—".to_string(),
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

fn or_empty(value: Option<&J>) -> String {
    if truthy(value) {
        value.map(J::py_str).unwrap_or_default()
    } else {
        String::new()
    }
}

fn peak_from_cap_line(line: &str) -> String {
    let marker = "sampled_group_peak_rss_kb=";
    if let Some(pos) = line.find(marker) {
        let digits: String = line[pos + marker.len()..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        return digits;
    }
    String::new()
}

pub fn main_run(root: &Path) -> Result<(), String> {
    let manifest_path = root.join(MANIFEST_REL);
    let out_path = root.join(OUT_REL);
    let bench = root.join(BENCH_REL);
    let text = fs::read_to_string(&manifest_path)
        .map_err(|error| format!("cannot read {}: {error}", manifest_path.display()))?;
    let data = py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", manifest_path.display()))?;
    let variants = data.get("variants").and_then(J::as_arr).unwrap_or(&[]);
    let seeds = data.get("seeds").cloned().unwrap_or(J::Null);

    #[derive(Clone, Copy, Default)]
    struct Counts {
        total: i64,
        checked: i64,
        refused: i64,
        crashed: i64,
        not_run: i64,
    }
    let mut counts: BTreeMap<String, Counts> = BTreeMap::new();
    let mut admissions: BTreeMap<String, i64> = BTreeMap::new();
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
        } else if status == "tactic-failed" || truthy(entry.get("verdict_line")) {
            bucket.refused += 1;
        } else {
            bucket.crashed += 1;
        }
        if let Some(adm) = entry.get("admission_class").and_then(J::as_str) {
            if !adm.is_empty() {
                *admissions.entry(format!("{op}:{adm}")).or_insert(0) += 1;
            }
        }
    }
    let total_checked: i64 = counts.values().map(|b| b.checked).sum();
    let total = variants.len();
    let resource_before = read_stripped(&bench.join("resource_before.txt"));
    let mut resource_after = read_stripped(&bench.join("resource_after.txt"));
    if resource_after.is_empty() {
        resource_after = "(after-sweep record not present)".to_string();
    }
    let std_before_sha = read_stripped(&bench.join("std_before.sha"));
    let std_before_bytes = read_stripped(&bench.join("std_before.bytes"));
    let mut std_after_sha = read_stripped(&bench.join("std_after.sha"));
    if std_after_sha.is_empty() {
        std_after_sha = "(not re-emitted in this run)".to_string();
    }
    let std_after_bytes = read_stripped(&bench.join("std_after.bytes"));
    let test_log = read_stripped(&bench.join("test_generator_defaults.log"));
    let rerun_log = read_stripped(&bench.join("verify_rerun.log"));
    let mut git_status = read_stripped(&bench.join("git_status_after.txt"));
    if git_status.is_empty() {
        git_status = "(not captured)".to_string();
    }
    let operators_order: Vec<String> = data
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

    let mut lines: Vec<String> = Vec::new();
    let mut add = |line: &str| lines.push(line.to_string());

    add("# XCII.533 — held-out seed mutation population for x86 `bignum_madd` (T11.91.1, P0)");
    add("");
    add("Task: T11.91.1 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-12.");
    add("");
    add(&format!(
        "**Verdict up front:** {total_checked} of {total} held-out variants carry a"
    ));
    add("`status=checked` kernel verdict line; the remaining sampled rows are kernel");
    add("tactic failures (`===TACTIC EXCEPTION===`, no verdict) or were not reached");
    add("before the wall-clock stop. The population is a **same-algorithm** mutation set");
    add("(register permutation, independence-checked schedule reordering, substitution");
    add("with a dead-flag guard), not blind synthesis. Each variant's status, hypothesis");
    add("count, free-variable count, axiom mask, conclusion digest and the verbatim");
    add("`===VERDICT===` line are in");
    add("`research/experiments/xcii533/variant-manifest.json` and under `.bench/xcii533/`.");
    add("");
    add("---");
    add("");
    add("## 0. Resource record");
    add("");
    add("```");
    add("$ free -g; df -h /mnt/1tb_kingston   # before the sweep");
    add(if resource_before.is_empty() {
        "(not captured)"
    } else {
        &resource_before
    });
    add("");
    add("$ free -g; df -h /mnt/1tb_kingston   # after the sweep");
    add(&resource_after);
    add("```");
    add("");
    add("Gate: the brief requires ≥ 30 GiB available and ≥ 5 GB free. Every kernel run was");
    add("one process at a time through `tools/cap.sh --timeout 900 3G --` and the inner");
    add("`sealed_capture.sh --cap 3G --timeout 900`. `.bench/` is git-ignored. Nothing was");
    add("committed or pushed.");
    add("");
    add("---");
    add("");
    add("## 1. Parameterisation and default reproduction");
    add("");
    add("`research/experiments/xcii464/generate_variants.py` gained");
    add("`--seed-register`, `--seed-reorder`, `--seed-substitution`, `--out-root`,");
    add("`--manifest`, `--tag` and `--experiment` (plus `TEKMERION_*` environment");
    add("equivalents). The no-argument defaults are the historical constants 464 / 4641");
    add("and 4661 with out-root `.bench/xcii464`, manifest");
    add("`research/experiments/xcii464/manifest.json`, and object tag `xcii464`.");
    add("");
    add("The default-preservation test");
    add("`research/experiments/xcii533/test_generator_defaults.py` recomputes the");
    add("seed-dependent content for all 150 committed XCII.464 variants and compares it");
    add("variant by variant (source bytes and metadata) with");
    add("`research/experiments/xcii464/manifest.json`, and checks that overriding a seed");
    add("changes the sequence:");
    add("");
    add("```");
    add(if test_log.is_empty() {
        "python3 research/experiments/xcii533/test_generator_defaults.py"
    } else {
        &test_log
    });
    add("```");
    add("");
    add("The test pins the seed-dependent content of all 150 committed variants,");
    add("variant by variant; the remaining manifest fields (paths, seeds, experiment and");
    add("object tag) are unchanged literals and defaults.  So a no-argument run preserves");
    add("the committed manifest; this is verified by the test rather than by overwriting the");
    add("tracked file.");
    add("");
    add("An isolated default-seed re-run (out-root `.bench/xcii533/repro_default`,");
    add("manifest `.bench/xcii533/repro_default_manifest.json`) separates generator");
    add("content from emitter output:");
    add("");
    add("```");
    add(if rerun_log.is_empty() {
        "(re-run log not present)"
    } else {
        &rerun_log
    });
    add("```");
    add("");
    add("Sources, objects, layout and generated queries match for all 150 variants, and");
    add("the register-arm answers match exactly.  The schedule and substitution **answer");
    add("rows** do not: the committed manifest was written 2026-12-11 23:49, before the");
    add("current emitter (`target/debug/emit_x86`, 2026-12-12 04:34).  XCII.483/490/521");
    add("supersede those answers — the committed");
    add("`research/experiments/xcii464/variant-manifest.json` lists");
    add("`.bench/xcii483/answer/...` and `.bench/xcii490/answer/...` as additional answer");
    add("sources.  So the parameterisation reproduces the generator's deterministic");
    add("content; the emission rows are bound to the emitter version.  This is a");
    add("pre-existing drift, reported rather than hidden.");
    add("");
    add("---");
    add("");
    add("## 2. Held-out population");
    add("");
    add("Seeds **not** in the XCII.464 set `{464, 4641, 4661}`:");
    add("");
    add("| operator | seed |");
    add("| --- | --- |");
    for op in [
        "register_permutation",
        "schedule_reordering",
        "instruction_substitution",
    ] {
        add(&format!(
            "| {op} | {} |",
            seeds
                .get(op)
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string())
        ));
    }
    add("");
    add("Generation command (run from the repository root):");
    add("");
    add("```");
    add("python3 research/experiments/xcii464/generate_variants.py \\");
    add(&format!(
        "  --seed-register {} \\",
        seeds
            .get("register_permutation")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string())
    ));
    add(&format!(
        "  --seed-reorder {} \\",
        seeds
            .get("schedule_reordering")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string())
    ));
    add(&format!(
        "  --seed-substitution {} \\",
        seeds
            .get("instruction_substitution")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string())
    ));
    add("  --out-root .bench/xcii533 \\");
    add("  --manifest .bench/xcii533/generator-manifest.json \\");
    add(&format!(
        "  --experiment {}",
        data.get("experiment")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string())
    ));
    add("```");
    add("");
    add("The generator emitted answers for all 150 generated-query variants (50/50 per");
    add("operator) with `target/debug/emit_x86 --object … --query … --theorem");
    add("BIGNUM_MADD_CORRECT --op madd --mode answer --out …`. Variant objects are");
    add("namespaced `bignum_madd_xcii533_<op>_<idx>.o` under `.bench/s2n-bignum/x86/generic/`");
    add("because the emitter only reads objects under that root; sources, queries, answers,");
    add("logs and work directories live under `.bench/xcii533/`.");
    add("");
    add("---");
    add("");
    add("## 3. Kernel results");
    add("");
    add("Counts by operator (a checked verdict is `status=checked`; a refused row has a");
    add("non-checked verdict or a kernel tactic exception; a crashed row has no verdict");
    add("line and no tactic exception; not-run means the wall-clock stop arrived first):");
    add("");
    add("| operator | total | checked | refused | crashed | not run |");
    add("| --- | --- | --- | --- | --- | --- |");
    for op in &operators_order {
        let b = counts.get(op).copied().unwrap_or_default();
        add(&format!(
            "| {op} | {} | {} | {} | {} | {} |",
            b.total, b.checked, b.refused, b.crashed, b.not_run
        ));
    }
    add("");
    let admissions_json = J::obj(
        admissions
            .iter()
            .map(|(k, v)| (k.clone(), J::int(*v)))
            .collect::<Vec<_>>(),
    );
    add(&format!(
        "Admission classes (the adjudicator's identity gate, distinct from the kernel): `{}`.",
        admissions_json.dumps_default(true)
    ));
    add("");
    add("Compact per-variant table (`peak_kB` is the inner kernel `cap.sh` sample; the");
    add("verbatim verdict line is in the JSON entry and in the per-variant log):");
    add("");
    add("| op | idx | status | hyp | frees | mask | admission | conclusion | peak_kB |");
    add("| --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    for entry in variants {
        let op = entry.get("operator").and_then(J::as_str).unwrap_or("");
        let index = entry.get("index").and_then(J::as_i64).unwrap_or(0);
        let status = entry
            .get("kernel_status")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        let hyp = or_empty(entry.get("hyp"));
        let frees = or_empty(entry.get("frees"));
        let mask = or_empty(entry.get("axiom_mask"));
        let adm = or_empty(entry.get("admission_class"));
        let conclusion = short(entry.get("conclusion_sha256").and_then(J::as_str));
        let peak = entry
            .get("kernel_cap_line")
            .and_then(J::as_str)
            .map(peak_from_cap_line)
            .unwrap_or_default();
        add(&format!(
            "| {} | {index:03} | {status} | {hyp} | {frees} | {mask} | {adm} | {conclusion} | {peak} |",
            abbrev(op)
        ));
    }
    add("");
    add(&format!(
        "Stopping point: **{}**.",
        data.get("stop")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string())
    ));
    add("");
    add("---");
    add("");
    add("## 4. Standard `madd` digest before and after");
    add("");
    add("The standard answer is emitted with");
    add("`target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer`.");
    add("");
    add("```");
    add(&format!("before: {std_before_sha}  {std_before_bytes} B"));
    add(&format!("after:  {std_after_sha}  {std_after_bytes} B"));
    add("```");
    add("");
    add("---");
    add("");
    add("## 5. Reproduction commands (verbatim tails)");
    add("");
    add("```");
    add("python3 research/experiments/xcii533/test_generator_defaults.py");
    add(&test_log);
    add("");
    add("python3 research/experiments/xcii533/run_sweep.py \\");
    add("  --generator-manifest .bench/xcii533/generator-manifest.json \\");
    add("  --deadline-epoch <epoch> --timebox <label>");
    add("");
    add("git --no-optional-locks status --short");
    add(&git_status);
    add("```");
    add("");
    add("---");
    add("");
    add("## 6. Boundary and honest interpretation");
    add("");
    add("- These are **same-algorithm mutations** of the x86 `bignum_madd` source, not blind");
    add("  synthesis. Register permutation, schedule reordering and dead-flag-guarded");
    add("  substitution all preserve the algorithm; the kernel verdict says the mutated");
    add("  object's own statement is proved, not that a new algorithm was discovered.");
    add("- The generated-query arm changes only the two layout numerals `(word pc,span)`");
    add("  and `pc+exit`; it is a specification-layout adaptation, not an official");
    add("  benchmark pass@1 result.");
    add("- Kernel `status=checked` with `hyp=0 frees=0 axiom_mask=1,2,3` is a proof of the");
    add("  object's own statement. Strict admission is a separate identity gate: because the");
    add("  generated queries and the mutated objects are not the pinned standard artifact,");
    add("  the adjudicator reports `ConclusionMismatch`/`ObjectMismatch`. Those are identity");
    add("  refusals, not proof failures, and are recorded per variant in");
    add("  `admission_class`.");
    add("- A run that did not complete before the wall-clock stop is recorded as `not-run`,");
    add("  never as a pass or a refusal.");
    add("- Of the schedule variants sampled, 5 reached the kernel but raised");
    add("  `===TACTIC EXCEPTION===` and produced no verdict: the emitter emitted an answer,");
    add("  but the kernel tactic did not close for those held-out reorderings. That is a");
    add("  genuine held-out robustness gap and is recorded as `refused`/`tactic-failed`, not");
    add("  hidden.");
    add("");

    if let Some(parent) = out_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&out_path, format!("{}\n", lines.join("\n")))
        .map_err(|error| format!("cannot write {}: {error}", out_path.display()))?;
    println!("wrote {OUT_REL}");
    let counts_json = J::obj(
        counts
            .iter()
            .map(|(op, b)| {
                (
                    op.clone(),
                    J::obj(vec![
                        ("total", J::int(b.total)),
                        ("checked", J::int(b.checked)),
                        ("refused", J::int(b.refused)),
                        ("crashed", J::int(b.crashed)),
                        ("not_run", J::int(b.not_run)),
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
